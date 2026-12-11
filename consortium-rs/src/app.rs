//! Application state and update logic.

use crate::api::{self, StreamEvent};
use crate::conductor::{self, Cue};
use crate::project;
use crate::update;
use crate::data::{
    self, Author, Chat, ChatMessage, Decision, ModelInfo, ModelKind, NEW_CHAT_TITLE, Provider, ReplyMode, Settings,
    Stage, Store, Verdict, Workspace,
};
use crate::views;
use iced::keyboard::{self, key};
use iced::task::Handle;
use iced::widget::{markdown, operation, text_editor};
use iced::{Element, Event, Subscription, Task, Theme, event, window};
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::path::PathBuf;
use std::time::Duration;

pub const MESSAGES_SCROLL: &str = "messages";
pub const COMPOSER: &str = "composer";
pub const RENAME: &str = "rename-project";

/// The brands Consortium offers: everything else is left out. Chat families
/// in display order, with how many models of each to feature.
const FEATURED_CHAT: &[(&str, usize)] = &[
    ("Claude", 1),
    ("ChatGPT", 1),
    ("Gemini", 1),
    ("Grok", 1),
    ("Muse", 1),
    ("Kimi", 1),
    ("DeepSeek", 1),
    ("Qwen", 1),
    ("GLM", 1),
    ("MiniMax", 1),
];
const FEATURED_IMAGE: &[&str] = &["Nano Banana", "GPT Image", "Grok"];

/// Is this one of the main brands?
fn is_brand(m: &ModelInfo) -> bool {
    match m.kind {
        ModelKind::Chat => FEATURED_CHAT.iter().any(|(f, _)| *f == m.family),
        // Image models aren't participants: each brand draws with its own.
        ModelKind::Image => false,
    }
}

/// Which image model each chat brand draws with, like the ChatGPT app does.
/// Always the brand's own company's technology, never another brand's; the
/// user never sees which model it is.
const ARTISTS: &[(&str, &str)] = &[("ChatGPT", "GPT Image"), ("Gemini", "Nano Banana"), ("Grok", "Grok")];

/// Together's model list is re-checked for availability once a day.
const ACCESS_TTL_SECS: i64 = 24 * 60 * 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnboardingStep {
    Welcome,
    Key,
    Models,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickerTarget {
    Onboarding,
    CurrentChat,
    Defaults,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickerFilter {
    Featured,
    SeesImages,
    MakesImages,
    Reasoning,
    Selected,
}

pub struct Picker {
    pub target: PickerTarget,
    pub search: String,
    pub filter: PickerFilter,
    pub selected: Vec<String>,
}

/// Rendered Markdown for one message, updated incrementally while streaming.
pub struct Rendered {
    pub content: markdown::Content,
    consumed: usize,
}

struct Turn {
    chat_id: String,
    participant: String,
    cue: Cue,
}

/// Where a Code mode chat is in its plan → review → answer loop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Planning,
    Critiquing,
    Responding,
    Settling,
    Building,
    CodeReviewing,
    Fixing,
    /// A reviewer takes the wheel for one fix after the driver got stuck.
    Rescuing,
    /// A reviewer writes acceptance tests from the agreed plan, before the build.
    Testing,
    /// A reviewer finds the cause of a reported bug on its own, before the plan.
    Diagnosing,
}

impl Step {
    /// What the header says while this step runs.
    fn label(self) -> &'static str {
        match self {
            Step::Planning => "Planning",
            Step::Critiquing => "Reviewing the plan",
            Step::Responding | Step::Settling => "Settling the plan",
            Step::Building => "Building",
            Step::CodeReviewing => "Reviewing the code",
            Step::Fixing => "Fixing",
            Step::Rescuing => "Taking over",
            Step::Testing => "Writing acceptance tests",
            Step::Diagnosing => "Finding the cause",
        }
    }
}

/// A Code mode reply that is looking things up before it answers.
struct Lookups {
    cue: Cue,
    /// The reply's earlier rounds and the app's answers, replayed each round.
    turns: Vec<api::Turn>,
    rounds: u8,
    /// Already reminded to write the files it described.
    nudged: bool,
    /// A review already pressed for a verdict after only announcing.
    pressed: bool,
    /// A review already asked to check before approving.
    checked: bool,
    /// A fix already had the reviewers' PROOF scripts run.
    proved: bool,
    /// For a review: the project's files when it started, to catch files its checks leave behind.
    before: Option<Vec<String>>,
}

/// How the open project relates to git.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GitState {
    /// The folder is a repository's top.
    Repo,
    /// Not in any repository: it can start one.
    Untracked,
    /// No folder, or inside another repository.
    #[default]
    Other,
}

/// An approved build's files, ready to commit in the project's git repo.
#[derive(Debug, Clone)]
pub struct CommitOffer {
    pub paths: Vec<String>,
    pub message: String,
}

/// Checks a reviewer ran during an approved review, offered to the driver as tests to keep.
#[derive(Debug, Clone)]
pub struct KeepOffer {
    pub reviewer: String,
    pub checks: Vec<String>,
}

/// Commands a reply asked to run, waiting for the human's OK or running.
#[derive(Debug, Clone)]
pub struct PendingRun {
    pub chat_id: String,
    pub message_id: String,
    key: String,
    /// Who asked.
    pub name: String,
    folder: PathBuf,
    raw: String,
    labels: Vec<String>,
    results: Vec<String>,
    pub commands: Vec<String>,
}

/// One command in a chat's terminal panel.
#[derive(Debug, Clone)]
pub struct RunLog {
    pub cmd: String,
    pub output: String,
    pub code: Option<i32>,
    pub running: bool,
}

/// Progress from running a reply's commands.
#[derive(Debug, Clone)]
enum RunEvent {
    /// Output from the terminal entry at this index.
    Output(usize, String),
    Done(Vec<(String, project::RunResult)>),
}

/// Progress from the human's own run of the project.
#[derive(Debug, Clone)]
pub enum ProjectRun {
    Output(String),
    Ended(Option<i32>),
}

/// What the human can do with an idea.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdeaAction {
    /// Put it in the composer as the next request.
    BuildNext,
    /// Take it off the list.
    Drop,
}

/// What to do about code the reviewers still block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockChoice {
    FixAgain,
    Keep,
    Undo,
}

/// The human's answer to a command request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Allow {
    Once,
    Always,
    Deny,
}

/// What a pending reply is doing right now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Activity {
    Thinking,
    Writing,
    Running(String),
    WaitingForOk,
}

impl Activity {
    /// "Running `node --test` · 12s"
    pub fn label(&self, since: std::time::Instant) -> String {
        let what = match self {
            Activity::Thinking => "Thinking".to_string(),
            Activity::Writing => "Writing".to_string(),
            Activity::Running(cmd) => format!("Running {}", crate::views::truncate(cmd, 48)),
            Activity::WaitingForOk => "Waiting for your OK".to_string(),
        };
        let secs = since.elapsed().as_secs();
        match secs {
            0..5 => what,
            5..60 => format!("{what} · {secs}s"),
            _ => format!("{what} · {}m {:02}s", secs / 60, secs % 60),
        }
    }
}

/// Fix-and-review-again rounds before a blocked step goes to the human.
const MAX_FIX_ROUNDS: u8 = 2;

/// Lookup rounds a single reply may take before it has to answer.
const MAX_LOOKUP_ROUNDS: u8 = 8;

struct Review {
    step: Step,
    /// Replies of the current step still being written.
    waiting: std::collections::HashSet<String>,
    /// Set while a step's turns are being started, so an instant failure
    /// doesn't end the step early.
    starting: bool,
}

/// The built-in updater's state.
#[derive(Debug, Clone, Default)]
pub enum Updater {
    #[default]
    Idle,
    Checking,
    UpToDate,
    Available(update::Release),
    Downloading(String),
    Failed(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PanelTab {
    #[default]
    Files,
    Decisions,
    Terminal,
}

pub struct App {
    pub store: Store,
    pub settings: Settings,
    pub onboarding: Option<OnboardingStep>,

    pub chats: Vec<Chat>,
    pub current: Option<String>,
    /// Chat or Code: each has its own list of chats.
    pub workspace: Workspace,
    /// (project id, name being typed) while a project is renamed.
    pub renaming: Option<(String, String)>,

    /// Every chat/image model listed by the connected providers.
    pub models: Vec<ModelInfo>,
    pub models_loading: BTreeSet<Provider>,
    pub models_errors: BTreeMap<Provider, String>,
    pub access_checking: bool,
    /// Onboarding is waiting for catalogs to load.
    pub connecting: bool,

    pub composer: text_editor::Content,
    /// The message list keeps scrolling to new replies only while it's at the bottom.
    follow: bool,
    pub attachments: Vec<PathBuf>,
    pub rendered: HashMap<String, Rendered>,
    running: HashMap<String, (String, Handle)>, // message id -> (chat id, task)
    /// Replies that are images being drawn.
    pub painting: std::collections::HashSet<String>,
    queue: VecDeque<Turn>,
    titling: Vec<String>,
    reviews: HashMap<String, Review>, // chat id -> review loop
    lookups: HashMap<String, Lookups>, // message id -> lookups so far
    /// Notes the human sent while the team was working, not yet seen by a model.
    pub notes: HashMap<String, Vec<String>>,
    /// Set while Stop finishes the replies it cut short.
    stopping: bool,
    /// Approved builds waiting to be committed (chat id).
    pub commit_offers: HashMap<String, CommitOffer>,
    /// Per chat: a reviewer's passing checks, offered as tests after an approval.
    pub keep_offers: HashMap<String, KeepOffer>,
    /// What each reply's PLAY scripts found (message id → script and report), for its reviewers.
    play_reports: HashMap<String, Vec<String>>,
    /// Replies whose PLAY scripts are running (message id → chat id).
    playing: HashMap<String, String>,
    /// Screenshots being taken before a code review (chat id).
    shooting: std::collections::HashSet<String>,
    /// The human's own run of each chat's project, while it runs.
    runs: HashMap<String, iced::task::Handle>,
    /// Replies whose earlier rounds are shown in full.
    pub expanded: std::collections::HashSet<String>,
    /// When each pending reply started, and what it's doing now.
    pub activity: HashMap<String, (std::time::Instant, Activity)>,
    /// Whether each reply's last command failed (by message id).
    last_failed: HashMap<String, bool>,
    /// Chats whose current build step already had a reviewer take over.
    rescued: std::collections::HashSet<String>,
    /// Fix rounds so far in a chat's current build step.
    fix_rounds: HashMap<String, u8>,
    /// Commands waiting for the human's OK, by chat.
    pub permission: HashMap<String, VecDeque<PendingRun>>,
    /// Commands running for a chat, so Stop can end them.
    commands: HashMap<String, (String, Handle)>, // message id -> (chat id, task)
    /// Each chat's command history, for the Terminal panel.
    pub terminal: HashMap<String, Vec<RunLog>>,

    /// Code mode panel for the current chat.
    pub files: Vec<String>,
    /// The project's latest git commits (short id, subject, when), if it's a repo.
    pub commits: Vec<(String, String, String)>,
    /// Files changed since the last commit.
    pub changed: Vec<String>,
    /// Whether the project folder uses git.
    pub git: GitState,
    files_for: Option<PathBuf>,
    pub panel_tab: PanelTab,
    pub updater: Updater,
    /// (relative path, contents) of the file being previewed.
    pub preview: Option<(String, String)>,
    /// (file, rows) of the diff being shown; no rows if it's too large.
    pub diff_view: Option<(String, Option<Vec<crate::diff::Row>>)>,

    pub picker: Option<Picker>,
    pub settings_open: bool,
    pub bio_editor: text_editor::Content,
    pub show_keys: bool,
    pub key_check: BTreeMap<Provider, Result<String, String>>,
    pub toast: Option<String>,
    pub drop_hover: bool,
    pub tick: usize,
}

#[derive(Debug, Clone)]
pub enum Message {
    /// The DECISIONS block a driver's response left out, asked for on the side.
    DecisionsFilled { chat_id: String, message_id: String, text: Option<String> },
    /// The message list moved (by the user or by new content).
    MessagesScrolled(iced::widget::scrollable::Viewport),
    // Onboarding
    OnboardingNext,
    OnboardingBack,
    OnboardingFinish,
    // Models
    LoadModels,
    ModelsLoaded(Provider, Result<Vec<ModelInfo>, String>),
    AccessChecked(Vec<(String, bool)>),
    // Sidebar
    NewChat,
    SelectChat(String),
    DeleteChat(String),
    TogglePin(String),
    // Projects
    NewGroup,
    NewChatIn(String),
    ToggleGroup(String),
    RenameGroup(String),
    RenameInput(String),
    RenameDone,
    DeleteGroup(String),
    MoveChat(Option<String>),
    // Chat
    Composer(text_editor::Action),
    Suggest(String),
    Send,
    Stop,
    Discuss,
    PickAttachments,
    AttachmentsPicked(Vec<PathBuf>),
    AttachmentReady(Result<PathBuf, String>),
    RemoveAttachment(usize),
    ToggleParticipant(String),
    SetMode(ReplyMode),
    // Code mode
    SetWorkspace(Workspace),
    PickFolder,
    FolderPicked(Option<PathBuf>),
    OpenFolder,
    CycleDriver,
    Choose(usize),
    AnotherRound,
    Build,
    AllowRun(Allow),
    /// Roll back this reply's file changes and every later reply's.
    Undo(String),
    /// The human acts on a reviewer's idea (its index in the project's list).
    Idea(usize, IdeaAction),
    /// A screenshot of the built page is ready (or couldn't be taken): review the code.
    Shot { chat_id: String, message_id: String, path: Option<std::path::PathBuf> },
    /// Start a git repository in the project folder.
    TrackWithGit,
    /// Commit the approved build's files to git.
    Commit,
    /// Leave the approved build uncommitted.
    SkipCommit,
    KeepChecks,
    SkipKeep,
    /// Take back a note queued for the team.
    DropNote(usize),
    /// Give a reviewer (participant key) a focus.
    SetRole(String, data::ReviewRole),
    /// Make this model (by name) the driver.
    MakeDriver(String),
    /// Run the project the way it's meant to be run (open the page, start the app).
    RunProject,
    /// Stop the project's run.
    StopProject,
    /// Output from, or the end of, the human's own run of the project.
    ProjectRun { chat_id: String, index: usize, event: ProjectRun },
    /// Show or fold a reply's earlier rounds.
    ToggleEarlier(String),
    /// The human's answer when reviewers still block the code.
    ResolveBlock(BlockChoice),
    /// Forget an "always allow" rule.
    RemoveRule(String),
    CommandsRan { run: PendingRun, outcomes: Vec<(String, project::RunResult)> },
    /// PLAY scripts finished in the hidden browser; commands may follow.
    Played { run: PendingRun, outcomes: Vec<(String, String)> },
    CommandOutput { chat_id: String, index: usize, chunk: String },
    PanelTab(PanelTab),
    RefreshFiles,
    OpenFile(String),
    /// Show what a reply changed in one file.
    OpenDiff { message_id: String, path: String },
    CloseFile,
    // Updates
    CheckUpdates { manual: bool },
    UpdateChecked { manual: bool, result: Result<Option<update::Release>, String> },
    InstallUpdate,
    UpdateDownloaded(Result<PathBuf, String>),
    Link(markdown::Uri),
    OpenImage(PathBuf),
    Copy(String),
    Stream { message_id: String, event: StreamEvent },
    ImageDone { message_id: String, result: Result<PathBuf, String> },
    TitleDone { chat_id: String, title: Option<String> },
    // Picker
    OpenPicker(PickerTarget),
    PickerSearch(String),
    PickerFilter(PickerFilter),
    PickerToggle(String),
    PickerClear,
    CycleEffort(String),
    PickerDone,
    PickerCancel,
    // Settings
    OpenSettings,
    CloseSettings,
    SetName(String),
    SetKey(Provider, String),
    Bio(text_editor::Action),
    ToggleShowKey,
    ToggleTheme,
    CheckKey(Provider),
    KeyChecked(Provider, Result<Vec<ModelInfo>, String>),
    // Window
    FileHovered,
    FileDropped(PathBuf),
    FileHoverLeft,
    Escape,
    Tick,
    DismissToast,
}

impl App {
    pub fn new() -> (Self, Task<Message>) {
        let store = Store::open();
        let settings = store.load_settings();
        let chats = store.load_chats();
        let onboarding = (!settings.onboarded || settings.connected().is_empty()).then_some(OnboardingStep::Welcome);
        let mut app = Self {
            bio_editor: text_editor::Content::with_text(&settings.user_bio),
            current: chats.first().map(|c| c.id.clone()),
            workspace: chats.first().map(|c| c.workspace).unwrap_or_default(),
            renaming: None,
            store,
            settings,
            onboarding,
            chats,
            models: Vec::new(),
            models_loading: BTreeSet::new(),
            models_errors: BTreeMap::new(),
            access_checking: false,
            connecting: false,
            composer: text_editor::Content::new(),
            follow: true,
            attachments: Vec::new(),
            rendered: HashMap::new(),
            running: HashMap::new(),
            painting: Default::default(),
            queue: VecDeque::new(),
            titling: Vec::new(),
            reviews: HashMap::new(),
            lookups: HashMap::new(),
            fix_rounds: HashMap::new(),
            last_failed: HashMap::new(),
            rescued: std::collections::HashSet::new(),
            activity: HashMap::new(),
            expanded: std::collections::HashSet::new(),
            runs: HashMap::new(),
            shooting: std::collections::HashSet::new(),
            notes: HashMap::new(),
            playing: HashMap::new(),
            play_reports: HashMap::new(),
            commit_offers: HashMap::new(),
            keep_offers: HashMap::new(),
            stopping: false,
            permission: HashMap::new(),
            commands: HashMap::new(),
            terminal: HashMap::new(),
            files: Vec::new(),
            commits: Vec::new(),
            changed: Vec::new(),
            git: GitState::Other,
            files_for: None,
            panel_tab: PanelTab::default(),
            updater: Updater::Idle,
            preview: None,
            diff_view: None,
            picker: None,
            settings_open: false,
            show_keys: false,
            key_check: BTreeMap::new(),
            toast: None,
            drop_hover: false,
            tick: 0,
        };
        app.render_current();
        let task = if app.onboarding.is_none() {
            if app.current.is_none() {
                app.new_chat();
            }
            Task::batch([
                app.load_models(),
                operation::focus(COMPOSER),
                Task::done(Message::CheckUpdates { manual: false }),
            ])
        } else {
            Task::none()
        };
        // Open on the latest messages.
        (app, Task::batch([task, operation::snap_to_end(MESSAGES_SCROLL)]))
    }

    pub fn title(&self) -> String {
        match self.current_chat() {
            Some(c) if c.title != NEW_CHAT_TITLE => format!("{} — Consortium", c.title),
            _ => "Consortium".into(),
        }
    }

    pub fn theme(&self) -> Theme {
        crate::style::theme(self.settings.dark)
    }

    pub fn current_chat(&self) -> Option<&Chat> {
        let id = self.current.as_ref()?;
        self.chats.iter().find(|c| &c.id == id)
    }

    fn chat_mut(&mut self, id: &str) -> Option<&mut Chat> {
        self.chats.iter_mut().find(|c| c.id == id)
    }

    pub fn is_busy(&self, chat_id: &str) -> bool {
        self.running.values().any(|(c, _)| c == chat_id)
            || self.queue.iter().any(|t| t.chat_id == chat_id)
            || self.reviews.contains_key(chat_id)
            || self.permission.get(chat_id).is_some_and(|q| !q.is_empty())
            || self.commands.values().any(|(c, _)| c == chat_id)
            || self.shooting.contains(chat_id)
            || self.playing.values().any(|c| c == chat_id)
    }

    /// Keeps the file list in step with the current chat's project folder.
    fn sync_files(&mut self) {
        let folder = self
            .current_chat()
            .filter(|c| c.workspace == Workspace::Code)
            .and_then(|c| c.project.folder.clone());
        if folder != self.files_for {
            self.files = folder.as_deref().map(project::list_files).unwrap_or_default();
            self.files_for = folder;
            self.preview = None;
            self.diff_view = None;
            self.refresh_commits();
        }
    }

    fn refresh_files(&mut self) {
        self.files = self.files_for.as_deref().map(project::list_files).unwrap_or_default();
        if self.git == GitState::Repo
            && let Some(f) = self.files_for.as_deref()
        {
            self.changed = project::changed_since_commit(f);
        }
    }

    fn refresh_commits(&mut self) {
        let folder = self.files_for.as_deref();
        self.git = match folder {
            Some(f) if project::is_git_repo(f) => GitState::Repo,
            Some(f) if !project::in_git_tree(f) => GitState::Untracked,
            _ => GitState::Other,
        };
        (self.commits, self.changed) = match (folder, &self.git) {
            (Some(f), GitState::Repo) => (project::git_log(f, 5), project::changed_since_commit(f)),
            _ => (Vec::new(), Vec::new()),
        };
    }

    /// Looks a model up by its "provider:id" key.
    pub fn model(&self, key: &str) -> Option<&ModelInfo> {
        let (provider, id) = data::split_key(key);
        self.models.iter().find(|m| m.provider == provider && m.id == id)
    }

    /// Can this model be used with the current keys?
    pub fn usable(&self, m: &ModelInfo) -> bool {
        is_brand(m)
            && !self.settings.key(m.provider).is_empty()
            && !self.settings.hidden_models.contains(&m.key())
            && (m.provider != Provider::Together || self.settings.together_access.get(&m.id) == Some(&true))
    }

    /// Models that work with the current keys, one per name: when two share
    /// a name (a dated copy, or the same model via Together and directly),
    /// the direct one with the plainest id wins.
    pub fn available(&self) -> std::vec::IntoIter<&ModelInfo> {
        let mut list: Vec<&ModelInfo> = self.models.iter().filter(|m| self.usable(m)).collect();
        let better = |a: &ModelInfo, b: &ModelInfo| {
            ((a.provider == Provider::Together), a.id.len()) < ((b.provider == Provider::Together), b.id.len())
        };
        let mut best: HashMap<(bool, String), &ModelInfo> = HashMap::new();
        for m in &list {
            let k = (m.kind == ModelKind::Image, m.full_name());
            match best.get(&k) {
                Some(cur) if !better(m, cur) => {}
                _ => {
                    best.insert(k, m);
                }
            }
        }
        list.retain(|m| best.get(&(m.kind == ModelKind::Image, m.full_name())).is_some_and(|b| std::ptr::eq(*b, *m)));
        list.into_iter()
    }

    /// The image model a chat brand uses to draw, if it can.
    pub fn artist_for(&self, provider: Provider, model_id: &str) -> Option<&ModelInfo> {
        let family = self.models.iter().find(|m| m.provider == provider && m.id == model_id).map(|m| m.family.clone())
            .unwrap_or_else(|| data::simple_name(provider, model_id, None).0);
        let target = ARTISTS.iter().find(|(f, _)| *f == family)?.1;
        let mut list: Vec<&ModelInfo> = self
            .models
            .iter()
            .filter(|m| {
                m.kind == ModelKind::Image
                    && m.family == target
                    && !self.settings.key(m.provider).is_empty()
                    && !self.settings.hidden_models.contains(&m.key())
                    && (m.provider != Provider::Together || self.settings.together_access.get(&m.id) == Some(&true))
                    && !data::is_niche(&m.id)
            })
            .collect();
        list.sort_by(|a, b| {
            (b.provider == provider)
                .cmp(&(a.provider == provider))
                .then(data::rank(b).total_cmp(&data::rank(a)))
                .then(b.created.cmp(&a.created))
        });
        list.first().copied()
    }

    pub fn is_loading_models(&self) -> bool {
        !self.models_loading.is_empty() || self.access_checking
    }

    /// The frontier picks: the best couple of models from each major family,
    /// preferring a direct key over Together when both offer a model.
    pub fn featured(&self) -> Vec<&ModelInfo> {
        let best = |family: &str, kind: ModelKind| {
            let mut list: Vec<&ModelInfo> = self
                .available()
                .filter(|m| m.kind == kind && m.family == family && !data::is_niche(&m.id))
                .collect();
            list.sort_by(|a, b| {
                data::rank(b)
                    .total_cmp(&data::rank(a))
                    .then((a.provider == Provider::Together).cmp(&(b.provider == Provider::Together)))
                    .then(b.created.cmp(&a.created))
                    .then(a.id.len().cmp(&b.id.len()))
            });
            let mut seen = BTreeSet::new();
            list.retain(|m| seen.insert(m.full_name()));
            list
        };
        let mut out = Vec::new();
        for (family, n) in FEATURED_CHAT {
            out.extend(best(family, ModelKind::Chat).into_iter().take(*n));
        }
        for family in FEATURED_IMAGE {
            out.extend(best(family, ModelKind::Image).into_iter().take(1));
        }
        out
    }

    fn user_name(&self) -> String {
        let n = self.settings.user_name.trim();
        if n.is_empty() { "User".into() } else { n.to_string() }
    }

    fn save_chat(&self, id: &str) {
        if let Some(chat) = self.chats.iter().find(|c| c.id == id) {
            self.store.save_chat(chat);
        }
    }

    fn notify(&mut self, text: impl Into<String>) -> Task<Message> {
        self.toast = Some(text.into());
        Task::perform(tokio::time::sleep(Duration::from_secs(4)), |_| Message::DismissToast)
    }

    /// Reloads every connected provider's catalog.
    fn load_models(&mut self) -> Task<Message> {
        let connected = self.settings.connected();
        self.models.retain(|m| connected.contains(&m.provider));
        self.models_errors.retain(|p, _| connected.contains(p));
        let tasks: Vec<_> = connected
            .into_iter()
            .filter(|p| self.models_loading.insert(*p))
            .map(|p| {
                let key = self.settings.key(p).to_string();
                Task::perform(api::list_models(p, key), move |r| Message::ModelsLoaded(p, r))
            })
            .collect();
        Task::batch(tasks)
    }

    /// Replaces one provider's models with a fresh list.
    fn set_models(&mut self, provider: Provider, mut list: Vec<ModelInfo>) -> Task<Message> {
        self.models.retain(|m| m.provider != provider);
        self.models.append(&mut list);
        self.models.sort_by(|a, b| {
            (a.kind == ModelKind::Image)
                .cmp(&(b.kind == ModelKind::Image))
                .then(a.family.cmp(&b.family))
                .then(data::rank(b).total_cmp(&data::rank(a)))
                .then(a.id.cmp(&b.id))
        });
        // Start the access check first so nothing is judged before it's known.
        let check = if provider == Provider::Together { self.check_access() } else { Task::none() };
        self.refresh_participants();
        check
    }

    /// Finds out which Together models this account can actually run.
    fn check_access(&mut self) -> Task<Message> {
        if self.access_checking || self.settings.together_key.is_empty() {
            return Task::none();
        }
        let stale = chrono::Utc::now().timestamp() - self.settings.together_checked_at > ACCESS_TTL_SECS;
        let todo: Vec<(String, ModelKind)> = self
            .models
            .iter()
            .filter(|m| m.provider == Provider::Together)
            .filter(|m| stale || !self.settings.together_access.contains_key(&m.id))
            .map(|m| (m.id.clone(), m.kind))
            .collect();
        if todo.is_empty() {
            return Task::none();
        }
        self.access_checking = true;
        Task::perform(api::check_together_access(self.settings.together_key.clone(), todo), Message::AccessChecked)
    }

    /// During onboarding: once everything has loaded, move on to model picking.
    fn maybe_advance_onboarding(&mut self) {
        if !self.connecting || self.onboarding != Some(OnboardingStep::Key) || self.is_loading_models() {
            return;
        }
        self.connecting = false;
        if self.available().next().is_none() {
            if self.models_errors.is_empty() {
                self.models_errors
                    .insert(Provider::Together, "No usable models were found for these keys.".into());
            }
            return;
        }
        self.store.save_settings(&self.settings);
        self.onboarding = Some(OnboardingStep::Models);
        let mut selected: Vec<String> =
            self.settings.default_models.iter().filter(|k| self.model(k).is_some_and(|m| self.usable(m))).cloned().collect();
        if selected.is_empty() {
            selected = self.recommended();
        }
        self.picker = Some(Picker {
            target: PickerTarget::Onboarding,
            search: String::new(),
            filter: PickerFilter::Featured,
            selected,
        });
    }

    /// (Re)builds the Markdown cache for the open chat.
    fn render_current(&mut self) {
        self.rendered.clear();
        let Some(chat) = self.current_chat() else { return };
        let parsed: Vec<_> = chat
            .messages
            .iter()
            .filter(|m| !matches!(m.author, Author::User) && !m.error)
            .map(|m| (m.id.clone(), m.content.clone()))
            .collect();
        for (id, text) in parsed {
            self.rendered.insert(id, Rendered { consumed: text.len(), content: markdown::Content::parse(&text) });
        }
    }

    fn update_rendered(&mut self, message_id: &str, raw: &str) {
        let conductor::Shown::Text(shown) = conductor::display_text(raw) else { return };
        // A build still streaming shows each file as one line, not its code.
        let writing = self.find_message_ref(message_id).is_some_and(|m| {
            m.pending && matches!(m.stage, Some(Stage::Build | Stage::Fix))
        });
        if writing {
            let compact = project::compact_stream(&project::strip_lookups(&shown));
            self.rendered.insert(
                message_id.to_string(),
                Rendered { content: markdown::Content::parse(&compact), consumed: usize::MAX },
            );
            return;
        }
        match self.rendered.get_mut(message_id) {
            Some(r) if shown.len() >= r.consumed && shown.is_char_boundary(r.consumed) => {
                r.content.push_str(&shown[r.consumed..]);
                r.consumed = shown.len();
            }
            _ => {
                self.rendered.insert(
                    message_id.to_string(),
                    Rendered { content: markdown::Content::parse(&shown), consumed: shown.len() },
                );
            }
        }
    }

    /// Participants for a new chat, from the default models.
    fn default_participants(&self) -> Vec<data::Participant> {
        let mut participants = Vec::new();
        for key in &self.settings.default_models {
            if let Some(m) = self.model(key) {
                if !self.usable(m) {
                    continue;
                }
                let color = pick_color(&participants, &m.family);
                participants.push(data::participant_for(m, color));
            } else {
                // Catalog not loaded yet: fill in what we can from the key.
                let (provider, id) = data::split_key(key);
                let (family, _) = data::simple_name(provider, &id, None);
                let color = pick_color(&participants, &family);
                participants.push(data::Participant {
                    effort: data::Effort::default(),
                    provider,
                    vision: data::is_vision_model(provider, &id),
                    model_id: id,
                    name: family,
                    kind: ModelKind::Chat,
                    enabled: true,
                    color,
                });
            }
        }
        data::assign_names(&mut participants, &self.models);
        participants
    }

    fn new_chat(&mut self) {
        self.new_chat_in(None);
    }

    fn new_chat_in(&mut self, group: Option<String>) {
        // Reuse an empty chat instead of piling them up.
        let workspace = self.workspace;
        if let Some(empty) = self
            .chats
            .iter()
            .find(|c| c.messages.is_empty() && c.workspace == workspace && c.group == group)
        {
            self.current = Some(empty.id.clone());
            self.render_current();
            return;
        }
        let participants = self.default_participants();
        let mut chat = Chat::new(participants);
        chat.workspace = workspace;
        // A new code chat in a project starts in the folder its last code chat used.
        if workspace == Workspace::Code && group.is_some() {
            chat.project.folder = self
                .chats
                .iter()
                .filter(|c| c.group == group && c.workspace == Workspace::Code)
                .max_by_key(|c| c.updated_at)
                .and_then(|c| c.project.folder.clone());
        }
        chat.group = group;
        self.current = Some(chat.id.clone());
        self.store.save_chat(&chat);
        self.chats.insert(0, chat);
        self.render_current();
    }

    fn touch(&mut self, chat_id: &str) {
        if let Some(pos) = self.chats.iter().position(|c| c.id == chat_id) {
            let mut chat = self.chats.remove(pos);
            chat.updated_at = data::now();
            self.chats.insert(0, chat);
        }
    }

    // ---------- Conversation flow ----------

    /// Keeps up with new replies, unless the user has scrolled up to read.
    fn scroll_end(&self) -> Task<Message> {
        if self.follow { operation::snap_to_end(MESSAGES_SCROLL) } else { Task::none() }
    }

    fn send(&mut self) -> Task<Message> {
        self.follow = true;
        let Some(chat_id) = self.current.clone() else { return Task::none() };
        let code = self.current_chat().is_some_and(|c| c.workspace == Workspace::Code);
        if self.is_busy(&chat_id) {
            // In Code mode, a message sent mid-step waits for the model working to see it.
            let text = self.composer.text().trim().to_string();
            if code && !text.is_empty() && self.is_reviewing(&chat_id) {
                self.composer = text_editor::Content::new();
                self.notes.entry(chat_id).or_default().push(text);
            }
            return Task::none();
        }
        let text = self.composer.text().trim().to_string();
        if text.is_empty() && self.attachments.is_empty() {
            return Task::none();
        }
        let enabled = self.current_chat().map(|c| c.participants.iter().filter(|p| p.enabled).count()).unwrap_or(0);
        if enabled == 0 {
            return self.notify("Add or enable at least one model to start chatting.");
        }

        let mentions = self.current_chat().is_some_and(|c| {
            c.participants.iter().any(|p| p.enabled && text.to_lowercase().contains(&format!("@{}", p.name.to_lowercase())))
        });

        let images = std::mem::take(&mut self.attachments);
        self.composer = text_editor::Content::new();
        // A new message supersedes an open question or block (and an offer to commit).
        self.commit_offers.remove(&chat_id);
        self.keep_offers.remove(&chat_id);
        let Some(chat) = self.chat_mut(&chat_id) else { return Task::none() };
        chat.project.question = None;
        chat.project.blocked.clear();
        chat.project.commit_message = None;
        chat.project.quick = false;
        chat.messages.push(ChatMessage {
            id: data::new_id(),
            author: Author::User,
            content: text.clone(),
            images,
            timestamp: data::now(),
            error: false,
            pending: false,
            stage: None,
            files: Vec::new(),
            looked: Vec::new(),
            earlier: Vec::new(),
            shot: None,
            changes: Vec::new(),
            undone: false, took_ms: None, tokens: None, cost: None,
        });
        let responders: Vec<(String, ModelKind)> = conductor::responders(chat, &text)
            .into_iter()
            .filter(|i| chat.participants[*i].kind == ModelKind::Chat)
            .map(|i| (chat.participants[i].key(), chat.participants[i].kind))
            .collect();
        let mode = chat.mode;
        // A bug report: a reviewer looks for the cause on its own first.
        let diagnose = conductor::reports_bug(&text) && !chat.reviewers().is_empty() && chat.project.folder.is_some();
        self.touch(&chat_id);
        self.save_chat(&chat_id);

        // Code mode: the driver plans first and the others review it.
        if code && !mentions {
            let first = if diagnose { Step::Diagnosing } else { Step::Planning };
            return Task::batch([self.scroll_end(), self.begin_step(&chat_id, first)]);
        }

        let mut tasks = vec![self.scroll_end()];
        // Asked for a picture: brands that can draw answer with one; the
        // rest reply in words as usual.
        let prompt = conductor::image_prompt(&text);
        let mut talkers: Vec<String> = Vec::new();
        for (key, _) in responders {
            let (provider, model_id) = data::split_key(&key);
            let artist = self.artist_for(provider, &model_id).map(|m| (m.provider, m.id.clone()));
            match artist {
                Some(artist) if conductor::wants_image(&text) && !prompt.is_empty() => {
                    tasks.push(self.start_image(&chat_id, &key, artist, prompt.clone()));
                }
                _ => talkers.push(key),
            }
        }
        match mode {
            ReplyMode::AllAtOnce => {
                for key in talkers {
                    tasks.push(self.start_turn(&chat_id, &key, Cue::Reply));
                }
            }
            ReplyMode::Roundtable => {
                self.queue.extend(talkers.into_iter().map(|participant| Turn {
                    chat_id: chat_id.clone(),
                    participant,
                    cue: Cue::Reply,
                }));
                tasks.push(self.next_turn());
            }
        }
        Task::batch(tasks)
    }

    /// One more round where the models respond to each other, in turn.
    fn discuss(&mut self) -> Task<Message> {
        let Some(chat) = self.current_chat() else { return Task::none() };
        if self.is_busy(&chat.id) || chat.messages.is_empty() {
            return Task::none();
        }
        let talkers: Vec<String> = chat
            .participants
            .iter()
            .filter(|p| p.enabled && p.kind == ModelKind::Chat)
            .map(|p| p.key())
            .collect();
        if talkers.len() < 2 {
            return self.notify("Discussion needs at least two chat models enabled.");
        }
        let chat_id = chat.id.clone();
        self.queue.extend(talkers.into_iter().map(|participant| Turn {
            chat_id: chat_id.clone(),
            participant,
            cue: Cue::Discuss,
        }));
        Task::batch([self.next_turn(), self.scroll_end()])
    }

    fn next_turn(&mut self) -> Task<Message> {
        while let Some(turn) = self.queue.pop_front() {
            if self.chats.iter().any(|c| c.id == turn.chat_id) {
                return self.start_turn(&turn.chat_id, &turn.participant, turn.cue);
            }
        }
        Task::none()
    }

    // ---------- Code mode review loop ----------

    /// Starts one step of the loop: the driver plans / answers / settles, or
    /// every reviewer critiques at once (so none sees another's take first).
    fn begin_step(&mut self, chat_id: &str, step: Step) -> Task<Message> {
        let Some(chat) = self.chats.iter().find(|c| c.id == chat_id) else { return Task::none() };
        let Some(driver) = chat.driver().map(|d| d.key()) else {
            self.reviews.remove(chat_id);
            return self.notify("Switch on at least one chat model to drive the project.");
        };
        let (keys, cue) = match step {
            Step::Planning => (vec![driver], Cue::Plan),
            Step::Responding => (vec![driver], Cue::Respond),
            Step::Settling => (vec![driver], Cue::Settle),
            Step::Critiquing => (chat.reviewers().iter().map(|p| p.key()).collect(), Cue::Critique),
            Step::Building => (vec![driver], Cue::Build),
            Step::Fixing => (vec![driver], Cue::Fix),
            // One reviewer writes them: tests from a model that won't write the code.
            Step::Testing => (chat.reviewers().iter().take(1).map(|p| p.key()).collect(), Cue::Tests),
            Step::Diagnosing => (chat.reviewers().iter().take(1).map(|p| p.key()).collect(), Cue::Diagnose),
            Step::CodeReviewing => {
                // After a rescue, the one who wrote the fix doesn't review it; the driver does.
                let rescuer = self
                    .rescued
                    .contains(chat_id)
                    .then(|| chat.messages.iter().rev().find(|m| m.stage == Some(Stage::Fix) && !m.error))
                    .flatten()
                    .and_then(|m| match &m.author {
                        Author::Model { provider, model_id, .. } => chat
                            .participants
                            .iter()
                            .find(|p| p.provider == *provider && p.model_id == *model_id)
                            .map(|p| p.key()),
                        Author::User => None,
                    })
                    .filter(|k| *k != driver);
                let keys = match rescuer {
                    Some(r) => std::iter::once(driver.clone())
                        .chain(chat.reviewers().iter().map(|p| p.key()))
                        .filter(|k| *k != r)
                        .collect(),
                    None => chat.reviewers().iter().map(|p| p.key()).collect(),
                };
                (keys, Cue::ReviewCode)
            }
            Step::Rescuing => (chat.reviewers().first().map(|p| p.key()).into_iter().collect(), Cue::Rescue),
        };
        if matches!(step, Step::Building) {
            self.fix_rounds.remove(chat_id);
            self.rescued.remove(chat_id);
        }
        if matches!(step, Step::Building) && chat.project.folder.is_none() {
            let name = chat.driver().map(|d| d.name.clone()).unwrap_or_default();
            self.reviews.remove(chat_id);
            self.save_chat(chat_id);
            return self.notify(format!("Choose a project folder so {name} can write the code."));
        }
        if keys.is_empty() {
            self.reviews.remove(chat_id);
            self.save_chat(chat_id);
            return Task::none();
        }
        self.reviews.insert(chat_id.to_string(), Review { step, waiting: Default::default(), starting: true });
        let tasks: Vec<Task<Message>> = keys.iter().map(|k| self.start_turn(chat_id, k, cue)).collect();
        let mut tasks = tasks;
        if let Some(r) = self.reviews.get_mut(chat_id) {
            r.starting = false;
            if r.waiting.is_empty() {
                tasks.push(self.advance(chat_id));
            }
        }
        Task::batch(tasks)
    }

    /// A step finished: decide what happens next.
    fn advance(&mut self, chat_id: &str) -> Task<Message> {
        let Some(review) = self.reviews.remove(chat_id) else { return Task::none() };
        let Some(chat) = self.chats.iter().find(|c| c.id == chat_id) else { return Task::none() };
        let driver_name = chat.driver().map(|d| d.name.clone()).unwrap_or_default();
        // The step's own replies: everything after the last message from
        // someone in another role.
        let last = |stages: &[Stage]| {
            chat.messages
                .iter()
                .rev()
                .take_while(|m| m.stage.is_some_and(|s| stages.contains(&s)))
                .filter(|m| !m.error)
                .count()
        };
        match review.step {
            Step::Planning => {
                let ok = chat.messages.last().is_some_and(|m| m.stage == Some(Stage::Plan) && !m.error);
                match (ok, chat.project.quick) {
                    // A small change goes straight to building; the code review still checks it.
                    (true, true) => self.begin_step(chat_id, Step::Building),
                    (true, false) => self.begin_step(chat_id, Step::Critiquing),
                    (false, _) => self.end_review(chat_id),
                }
            }
            Step::Critiquing => {
                let round: Vec<&ChatMessage> = chat
                    .messages
                    .iter()
                    .rev()
                    .take_while(|m| matches!(m.stage, Some(Stage::Critique | Stage::Approve)) || m.error)
                    .collect();
                let objections = round.iter().filter(|m| m.stage == Some(Stage::Critique) && !m.error).count();
                if objections > 0 {
                    return self.begin_step(chat_id, Step::Responding);
                }
                let approved = last(&[Stage::Approve]) > 0;
                if approved {
                    let names: Vec<String> = round
                        .iter()
                        .rev()
                        .filter_map(|m| match &m.author {
                            Author::Model { name, .. } if m.stage == Some(Stage::Approve) => Some(name.clone()),
                            _ => None,
                        })
                        .collect();
                    let plan = chat
                        .messages
                        .iter()
                        .rev()
                        .find(|m| matches!(m.stage, Some(Stage::Plan | Stage::Response | Stage::Final)))
                        .map(|m| summary(&m.content))
                        .unwrap_or_default();
                    let decision = Decision {
                        verdict: Verdict::Agreed,
                        text: if plan.is_empty() { format!("{driver_name}'s plan") } else { plan },
                        by: names.join(", "),
                        why: String::new(),
                        at: data::now(),
                        source: String::new(),
                    };
                    if let Some(c) = self.chat_mut(chat_id) {
                        c.project.decisions.push(decision);
                    }
                    return self.build_or_test(chat_id);
                }
                self.end_review(chat_id)
            }
            Step::Responding | Step::Settling => {
                // A question for the human waits for their answer; otherwise
                // the plan is settled and the driver builds it.
                let ok = chat.messages.last().is_some_and(|m| m.stage.is_some() && !m.error);
                if !ok || chat.project.question.is_some() {
                    return self.end_review(chat_id);
                }
                self.build_or_test(chat_id)
            }
            // Whatever the tests turn came to, the driver builds next.
            Step::Testing => self.begin_step(chat_id, Step::Building),
            // Whatever the diagnosis found, the driver plans next, seeing it.
            Step::Diagnosing => self.begin_step(chat_id, Step::Planning),
            Step::Building => {
                let wrote = chat
                    .messages
                    .last()
                    .is_some_and(|m| m.stage == Some(Stage::Build) && !m.error && !m.files.is_empty());
                if !wrote {
                    return self.end_review(chat_id);
                }
                if self.needs_rescue(chat_id) {
                    return self.begin_step(chat_id, Step::Rescuing);
                }
                self.review_code(chat_id)
            }
            Step::Rescuing => {
                let fixed = chat.messages.last().is_some_and(|m| m.stage == Some(Stage::Fix) && !m.error);
                if fixed { self.review_code(chat_id) } else { self.end_review(chat_id) }
            }
            Step::CodeReviewing => {
                let round: Vec<&ChatMessage> = chat
                    .messages
                    .iter()
                    .rev()
                    .take_while(|m| matches!(m.stage, Some(Stage::CodeReview | Stage::Approve | Stage::Block)) || m.error)
                    .filter(|m| !m.error)
                    .collect();
                let objections = round.iter().filter(|m| matches!(m.stage, Some(Stage::CodeReview | Stage::Block))).count();
                let blocks: Vec<(String, String)> = round
                    .iter()
                    .filter(|m| m.stage == Some(Stage::Block))
                    .filter_map(|m| match &m.author {
                        Author::Model { name, .. } => Some((name.clone(), m.content.clone())),
                        Author::User => None,
                    })
                    .collect();
                let rounds = self.fix_rounds.get(chat_id).copied().unwrap_or(0);
                if !blocks.is_empty() && rounds >= MAX_FIX_ROUNDS {
                    // Still blocked after the fixes: the human decides.
                    if let Some(c) = self.chat_mut(chat_id) {
                        c.project.blocked = blocks;
                    }
                    return self.end_review(chat_id);
                }
                if objections > 0 {
                    *self.fix_rounds.entry(chat_id.to_string()).or_default() += 1;
                    self.begin_step(chat_id, Step::Fixing)
                } else {
                    // Approved: in a git project, offer to commit what the team wrote.
                    if let Some(offer) = commit_offer(chat) {
                        self.commit_offers.insert(chat_id.to_string(), offer);
                    }
                    // The checks a reviewer ran and passed: offered as tests to keep.
                    let check = chat.project.folder.as_deref().and_then(project::detect_check);
                    let keep = round.iter().find_map(|m| {
                        let checks = conductor::keepable_checks(&m.looked, check.as_deref());
                        match &m.author {
                            Author::Model { name, .. } if !checks.is_empty() => {
                                Some(KeepOffer { reviewer: name.clone(), checks })
                            }
                            _ => None,
                        }
                    });
                    if let Some(keep) = keep {
                        self.keep_offers.insert(chat_id.to_string(), keep);
                    }
                    self.end_review(chat_id)
                }
            }
            Step::Fixing => {
                // Blocked code gets reviewed again after the fix.
                let blocked = chat
                    .messages
                    .iter()
                    .rev()
                    .skip_while(|m| matches!(m.stage, Some(Stage::Fix)) || m.error)
                    .take_while(|m| matches!(m.stage, Some(Stage::CodeReview | Stage::Approve | Stage::Block)) || m.error)
                    .any(|m| m.stage == Some(Stage::Block));
                let fixed = chat.messages.last().is_some_and(|m| m.stage == Some(Stage::Fix) && !m.error);
                if fixed && self.needs_rescue(chat_id) {
                    return self.begin_step(chat_id, Step::Rescuing);
                }
                if blocked && fixed { self.review_code(chat_id) } else { self.end_review(chat_id) }
            }
        }
    }

    /// After an agreed plan: a reviewer writes acceptance tests first, unless the change is small,
    /// there's no reviewer, or this request already has them. Then the driver builds.
    fn build_or_test(&mut self, chat_id: &str) -> Task<Message> {
        let Some(chat) = self.chats.iter().find(|c| c.id == chat_id) else { return Task::none() };
        let test_first = !chat.project.quick && !chat.reviewers().is_empty() && conductor::acceptance_tests(chat).is_none();
        self.begin_step(chat_id, if test_first { Step::Testing } else { Step::Building })
    }

    fn end_review(&mut self, chat_id: &str) -> Task<Message> {
        self.reviews.remove(chat_id);
        // Notes that came too late for any model go back to the composer to send.
        if let Some(notes) = self.notes.remove(chat_id) {
            if self.current.as_deref() == Some(chat_id) && self.composer.text().trim().is_empty() {
                self.composer = text_editor::Content::with_text(&notes.join("\n\n"));
            }
            self.save_chat(chat_id);
            return Task::batch([
                self.notify("Your note came after the team finished, so it's back in the message box to send."),
                self.maybe_title(chat_id),
            ]);
        }
        if self.is_busy(chat_id) {
            return Task::none();
        }
        self.save_chat(chat_id);
        self.maybe_title(chat_id)
    }

    fn placeholder(&mut self, chat_id: &str, key: &str, stage: Option<Stage>) -> Option<String> {
        let chat = self.chat_mut(chat_id)?;
        let p = chat.participants.iter().find(|p| p.key() == key)?;
        let id = data::new_id();
        let author = Author::Model {
            provider: p.provider,
            model_id: p.model_id.clone(),
            name: p.name.clone(),
            color: p.color,
        };
        chat.messages.push(ChatMessage {
            id: id.clone(),
            author,
            content: String::new(),
            images: Vec::new(),
            timestamp: data::now(),
            error: false,
            pending: true,
            stage,
            files: Vec::new(),
            looked: Vec::new(),
            earlier: Vec::new(),
            shot: None,
            changes: Vec::new(),
            undone: false, took_ms: None, tokens: None, cost: None,
        });
        Some(id)
    }

    /// The API key for a participant, or a ready-made error message.
    fn key_for(&self, provider: Provider) -> Result<String, String> {
        let key = self.settings.key(provider);
        if key.is_empty() {
            Err(format!("Add your {} key in Settings to use this model.", provider.label()))
        } else {
            Ok(key.to_string())
        }
    }

    fn start_turn(&mut self, chat_id: &str, key: &str, cue: Cue) -> Task<Message> {
        // Notes sent mid-step join the chat now, so this turn (and later ones) see them.
        if let Some(notes) = self.notes.remove(chat_id)
            && let Some(chat) = self.chat_mut(chat_id)
        {
            for text in notes {
                chat.messages.push(user_note(text));
            }
        }
        self.stream_turn(chat_id, key, cue, None)
    }

    /// Hands notes sent mid-reply to that reply at its next round: they go into
    /// the chat just before it, and their text is returned for the model.
    fn deliver_notes(&mut self, chat_id: &str, message_id: &str) -> Option<String> {
        let notes = self.notes.remove(chat_id)?;
        let chat = self.chat_mut(chat_id)?;
        let at = chat.messages.iter().position(|m| m.id == message_id)?;
        for (i, text) in notes.iter().enumerate() {
            chat.messages.insert(at + i, user_note(text.clone()));
        }
        Some(conductor::notes_text(&notes))
    }

    /// Streams a reply. `reuse` continues an existing reply after its lookups.
    fn stream_turn(&mut self, chat_id: &str, key: &str, cue: Cue, reuse: Option<String>) -> Task<Message> {
        let user_name = self.user_name();
        let Some(chat) = self.chats.iter().find(|c| c.id == chat_id) else { return Task::none() };
        let Some(me) = chat.participants.iter().find(|p| p.key() == key) else { return Task::none() };
        let files = match (&chat.workspace, &chat.project.folder) {
            (Workspace::Code, Some(folder)) => project::list_files(folder),
            _ => Vec::new(),
        };
        let needs_code = matches!(cue, Cue::Plan | Cue::Critique | Cue::Build | Cue::ReviewCode | Cue::Fix | Cue::Rescue | Cue::Tests | Cue::Diagnose);
        let mut code = match (&chat.project.folder, needs_code) {
            (Some(folder), true) => {
                let (changed, focus) = focus_of(chat);
                project::snapshot_focused(folder, &changed, &focus)
            }
            _ => String::new(),
        };
        // Reviewers that can see images get the latest screenshot of the page.
        let shot = (cue == Cue::ReviewCode && me.vision)
            .then(|| chat.messages.iter().rev().find_map(|m| m.shot.clone()))
            .flatten()
            .filter(|p| p.is_file());
        // Reviewers also see how the latest commands went.
        if matches!(cue, Cue::ReviewCode | Cue::Rescue)
            && let Some(log) = self.terminal.get(chat_id)
        {
            let recent: Vec<String> = log
                .iter()
                .filter(|e| !e.running)
                .rev()
                .take(3)
                .map(|e| {
                    let r = project::RunResult { code: e.code, output: e.output.clone(), timed_out: false };
                    project::run_report(&e.cmd, &r)
                })
                .collect();
            if !recent.is_empty() {
                code.push_str("\n\nLatest command results (newest first):\n\n");
                code.push_str(&recent.join("\n\n"));
            }
        }
        // And what the latest build's own browser checks found.
        if matches!(cue, Cue::ReviewCode | Cue::Rescue)
            && let Some(build) = chat.messages.iter().rev().find(|m| matches!(m.stage, Some(Stage::Build | Stage::Fix)) && !m.error)
            && let Some(reports) = self.play_reports.get(&build.id)
        {
            let who = match &build.author {
                Author::Model { name, .. } => name.clone(),
                Author::User => "The driver".into(),
            };
            code.push_str(&conductor::play_evidence(&who, reports));
        }
        let mut request =
            conductor::build_request(chat, me, &user_name, &self.settings.user_bio, cue, &files, &code);
        if let Some(shot) = shot
            && let Some(folder) = &chat.project.folder
            && let Some(last) = request.turns.last_mut()
        {
            last.text.push_str(conductor::shot_note(folder));
            last.images.push(shot);
        }
        let (provider, model_id) = (me.provider, me.model_id.clone());
        let cap = self.model(key).and_then(|m| m.max_output);
        request.max_tokens = if cue.writes_files() {
            // Whole files need room.
            Some(cap.unwrap_or(32_000).min(64_000))
        } else {
            cap.map(|t| t.min(16000))
        };
        let looks_up = chat.workspace == Workspace::Code && chat.project.folder.is_some();
        let api_key = self.key_for(provider);
        let message_id = match reuse {
            Some(id) => {
                if let Some(l) = self.lookups.get(&id) {
                    request.turns.extend(l.turns.iter().cloned());
                }
                id
            }
            None => {
                let Some(id) = self.placeholder(chat_id, key, cue.stage()) else { return Task::none() };
                if cue.stage().is_some()
                    && let Some(r) = self.reviews.get_mut(chat_id)
                {
                    r.waiting.insert(id.clone());
                }
                if looks_up {
                    let before = (matches!(cue, Cue::Critique | Cue::ReviewCode) && !files.is_empty() && project::complete_list(&files))
                        .then(|| files.clone());
                    self.lookups.insert(id.clone(), Lookups { cue, turns: Vec::new(), rounds: 0, nudged: false, pressed: false, checked: false, proved: false, before });
                }
                self.activity.insert(id.clone(), (std::time::Instant::now(), Activity::Thinking));
                id
            }
        };
        self.set_activity(&message_id, Activity::Thinking);
        let api_key = match api_key {
            Ok(k) => k,
            Err(e) => {
                self.running.insert(message_id.clone(), (chat_id.to_string(), Task::<Message>::none().abortable().1));
                return self.finish(&message_id, Some(e));
            }
        };

        let id = message_id.clone();
        let (task, handle) = Task::run(api::stream_chat(provider, api_key, model_id, request), move |event| {
            Message::Stream { message_id: id.clone(), event }
        })
        .abortable();
        self.running.insert(message_id, (chat_id.to_string(), handle));
        task
    }

    /// `key` is the participant who answers; `artist` the image model it uses.
    fn start_image(&mut self, chat_id: &str, key: &str, artist: (Provider, String), prompt: String) -> Task<Message> {
        let (provider, model) = artist;
        let api_key = self.key_for(provider);
        let Some(message_id) = self.placeholder(chat_id, key, None) else { return Task::none() };
        let api_key = match api_key {
            Ok(k) => k,
            Err(e) => {
                self.running.insert(message_id.clone(), (chat_id.to_string(), Task::<Message>::none().abortable().1));
                return self.finish(&message_id, Some(e));
            }
        };
        let dir = self.store.images_dir();
        self.painting.insert(message_id.clone());
        let id = message_id.clone();
        let (task, handle) = Task::perform(
            async move {
                let bytes = api::generate_image(provider, api_key, model, prompt).await?;
                data::save_generated_image(&dir, &bytes)
            },
            move |result| Message::ImageDone { message_id: id.clone(), result },
        )
        .abortable();
        self.running.insert(message_id, (chat_id.to_string(), handle));
        task
    }

    fn find_message_ref(&self, message_id: &str) -> Option<&ChatMessage> {
        self.chats.iter().flat_map(|c| c.messages.iter()).find(|m| m.id == message_id)
    }

    fn find_message(&mut self, message_id: &str) -> Option<(String, &mut ChatMessage)> {
        let (chat_id, _) = self.running.get(message_id)?;
        let chat_id = chat_id.clone();
        let chat = self.chats.iter_mut().find(|c| c.id == chat_id)?;
        let message = chat.messages.iter_mut().find(|m| m.id == message_id)?;
        Some((chat_id, message))
    }

    /// Finishes a reply: drops silent/empty ones, then starts the next queued turn.
    fn finish(&mut self, message_id: &str, error: Option<String>) -> Task<Message> {
        // A reply cut short by Stop runs nothing it asked for.
        if error.is_none()
            && !self.stopping
            && let Some(task) = self.answer_lookups(message_id)
        {
            return task;
        }
        let before = self.lookups.remove(message_id).and_then(|l| l.before);
        self.activity.remove(message_id);
        let was_painting = self.painting.remove(message_id);
        if let Some(e) = &error
            && api::is_access_error(e)
            && !was_painting
        {
            return self.drop_unavailable(message_id);
        }
        let mut decisions = Vec::new();
        let mut question = None;
        let mut fill_decisions = false;
        let mut pitched: Option<String> = None;
        let mut commit_subject: Option<String> = None;
        let mut quick: Option<bool> = None;
        let mut idea_calls: Vec<(usize, data::IdeaStatus, String)> = Vec::new();
        let folder = self
            .running
            .get(message_id)
            .and_then(|(c, _)| self.chats.iter().find(|x| &x.id == c))
            .and_then(|c| c.project.folder.clone());
        let mut wrote_files = false;
        let stopped = self.stopping;
        let quick_now = self
            .running
            .get(message_id)
            .and_then(|(c, _)| self.chats.iter().find(|x| &x.id == c))
            .is_none_or(|c| c.project.quick || c.project.folder.is_none());
        let prices: Option<(f64, f64)> = self.find_message(message_id).and_then(|(_, m)| match &m.author {
            Author::Model { provider, model_id, .. } => Some((*provider, model_id.clone())),
            Author::User => None,
        }).and_then(|(provider, id)| {
            self.models.iter().find(|m| m.provider == provider && m.id == id).and_then(|m| m.price_in.zip(m.price_out))
        });
        // A review writes no files, so anything new came from its checks: set it aside.
        let cleared = match (&before, &folder) {
            (Some(before), Some(folder)) => {
                let now = project::list_files(folder);
                if project::complete_list(&now) { project::set_aside(folder, &project::leftovers(before, &now)) } else { Vec::new() }
            }
            _ => Vec::new(),
        };
        if !cleared.is_empty() {
            self.refresh_files();
        }
        let Some((chat_id, message)) = self.find_message(message_id) else { return Task::none() };
        message.pending = false;
        if message.timestamp > 0 && message.author != Author::User {
            message.took_ms = Some((data::now() - message.timestamp).max(0) as u64);
        }
        message.cost = message.tokens.zip(prices).map(|(t, (i, o))| data::cost_of(t, i, o));
        let remove = match error {
            Some(e) => {
                message.error = true;
                message.content = e;
                false
            }
            None if message.images.is_empty() => {
                let raw = std::mem::take(&mut message.content);
                if message.stage == Some(Stage::Response) {
                    let (_, found, q) = conductor::parse_response(&raw, data::now());
                    fill_decisions = found.is_empty() && q.is_none() && conductor::lacks_decisions(&raw);
                    decisions = found;
                    question = q;
                }
                message.content = conductor::final_text(&raw);
                // The driver's calls on the team's ideas (they may sit after its decisions block).
                if matches!(message.stage, Some(Stage::Plan | Stage::Response | Stage::Build | Stage::Fix)) {
                    idea_calls = conductor::idea_verdicts(&raw).1;
                    message.content = conductor::idea_verdicts(&message.content).0;
                }
                // The driver's commit subject, kept for the commit offer.
                if matches!(message.stage, Some(Stage::Build | Stage::Fix)) {
                    let (rest, subject) = conductor::commit_line(&message.content);
                    message.content = rest;
                    if subject.is_some() {
                        commit_subject = subject;
                    }
                }
                // The driver's sizing: small changes skip the plan review.
                if message.stage == Some(Stage::Plan) {
                    let (rest, size) = conductor::plan_size(&message.content);
                    // Disagreeing with the reviewer's diagnosis: the plan review settles it, however small.
                    let disputed = rest.contains("CAUSE DIFFERS");
                    message.content = rest;
                    quick = Some(size == Some(true) && !disputed);
                }
                // A reviewer's idea, kept apart from its verdict.
                if matches!(message.stage, Some(Stage::Critique | Stage::CodeReview)) {
                    let (rest, idea) = conductor::split_idea(&message.content);
                    message.content = rest;
                    pitched = idea;
                    // Still a rubber stamp after the push: it counts, but says so.
                    if message.stage == Some(Stage::CodeReview)
                        && !quick_now
                        && message.looked.is_empty()
                        && conductor::bare_approval(&message.content)
                    {
                        message.content = conductor::label_unchecked(&message.content);
                    }
                    // Still no verdict: it doesn't count as problems, nor as an approval.
                    if conductor::only_announces(&message.content) {
                        message.content = format!(
                            "No verdict: this review only said it would look (\u{201c}{}\u{201d}) and never decided, so it doesn't count.",
                            crate::views::truncate(message.content.trim(), 160)
                        );
                        message.error = true;
                    }
                }
                if matches!(message.stage, Some(Stage::Build | Stage::Fix)) {
                    let (prose, files, cut) = project::parse_files_writing(&message.content);
                    let mut notes = Vec::new();
                    match &folder {
                        // Stopped mid-reply: save none of it, so the project isn't left half-changed.
                        Some(_) if stopped && (!files.is_empty() || !cut.is_empty()) => {
                            let names: Vec<String> =
                                files.iter().map(|f| f.path.clone()).chain(cut.iter().cloned()).collect();
                            notes.push(format!("Stopped before saving, so nothing from this reply was written ({}).", names.join(", ")));
                        }
                        Some(folder) if !files.is_empty() => {
                            let (written, refused, changes) = project::write_files_tracked(folder, &files);
                            for c in changes {
                                match message.changes.iter_mut().find(|x| x.path == c.path) {
                                    Some(first) => project::merge_change(folder, first, c),
                                    None => message.changes.push(c),
                                }
                            }
                            if !refused.is_empty() {
                                notes.push(format!("Not written: {}.", refused.join(", ")));
                            }
                            wrote_files = !written.is_empty();
                            for f in written {
                                if !message.files.contains(&f) {
                                    message.files.push(f);
                                }
                            }
                        }
                        None if !files.is_empty() => notes.push("No project folder is chosen, so nothing was saved.".into()),
                        _ => {}
                    }
                    if !cut.is_empty() && !stopped {
                        notes.push(format!(
                            "The reply was cut off while writing {}, so that file wasn't saved.",
                            cut.join(", ")
                        ));
                    }
                    if files.is_empty() && cut.is_empty() && message.files.is_empty() {
                        notes.push("No files came back in this reply.".into());
                    }
                    message.content = if notes.is_empty() {
                        prose
                    } else {
                        format!("{prose}\n\n> {}", notes.join(" "))
                    };
                }
                if message.stage == Some(Stage::CodeReview)
                    && let Some(reasons) = conductor::blocking(&message.content)
                {
                    message.stage = Some(Stage::Block);
                    message.content = reasons;
                }
                if matches!(message.stage, Some(Stage::Critique | Stage::CodeReview))
                    && let Some(note) = conductor::approval(&message.content)
                {
                    message.stage = Some(Stage::Approve);
                    message.content = note;
                    false
                } else {
                    conductor::is_silence(&message.content)
                }
            }
            None => false,
        };
        let final_content = message.content.clone();
        let author = match &message.author {
            Author::Model { name, .. } => name.clone(),
            Author::User => String::new(),
        };
        self.running.remove(message_id);
        // Said after the verdict was read, so the note can't change it.
        if !cleared.is_empty()
            && let Some((_, message)) = self.find_message(message_id)
        {
            let n = cleared.len();
            message.content.push_str(&format!(
                "\n\n> Moved {} the checks left in the project ({}) to .consortium/leftovers.",
                if n == 1 { "1 file".to_string() } else { format!("{n} files") },
                cleared.join(", ")
            ));
        }
        if (pitched.is_some() || !idea_calls.is_empty())
            && let Some(chat) = self.chat_mut(&chat_id)
        {
            if let Some(text) = pitched {
                chat.project.ideas.push(data::Idea {
                    text,
                    by: author.clone(),
                    status: data::IdeaStatus::Open,
                    why: String::new(),
                    source: message_id.to_string(),
                    at: data::now(),
                });
            }
            for (n, status, why) in idea_calls {
                let Some(idea) = chat.project.ideas.get_mut(n.wrapping_sub(1)) else { continue };
                // Only ideas still waiting on the driver (or saved for later) can be decided.
                if !matches!(idea.status, data::IdeaStatus::Open | data::IdeaStatus::Later) {
                    continue;
                }
                idea.status = status;
                idea.why = why.clone();
                if status == data::IdeaStatus::Taken {
                    chat.project.decisions.push(Decision {
                        verdict: Verdict::Adopted,
                        text: idea.text.clone(),
                        by: idea.by.clone(),
                        why,
                        at: data::now(),
                        source: message_id.to_string(),
                    });
                }
            }
        }
        if wrote_files {
            self.refresh_files();
        }
        if (!decisions.is_empty() || question.is_some())
            && let Some(chat) = self.chat_mut(&chat_id)
        {
            chat.project.decisions.extend(decisions.into_iter().map(|d| Decision { source: message_id.to_string(), ..d }));
            chat.project.question = question;
        }
        if let Some(q) = quick
            && let Some(chat) = self.chat_mut(&chat_id)
        {
            chat.project.quick = q;
        }
        if let Some(subject) = commit_subject
            && let Some(chat) = self.chat_mut(&chat_id)
        {
            chat.project.commit_message = Some(subject);
        }
        self.sync_notes(&chat_id);
        if remove {
            if let Some(chat) = self.chat_mut(&chat_id) {
                chat.messages.retain(|m| m.id != message_id);
            }
            self.rendered.remove(message_id);
        } else if self.current.as_deref() == Some(chat_id.as_str()) {
            self.rendered.remove(message_id);
            self.update_rendered(message_id, &final_content);
        }

        // A response with no DECISIONS block: ask for just the block, on the side.
        let fill = if fill_decisions { self.fill_decisions(&chat_id, message_id) } else { Task::none() };

        // The review loop moves on once every reply of its step is in.
        if let Some(r) = self.reviews.get_mut(&chat_id)
            && r.waiting.remove(message_id)
        {
            if r.waiting.is_empty() && !r.starting {
                return Task::batch([fill, self.advance(&chat_id)]);
            }
            return fill;
        }

        let next = self.next_turn();
        if self.is_busy(&chat_id) {
            return Task::batch([fill, next]);
        }
        self.save_chat(&chat_id);
        Task::batch([fill, next, self.maybe_title(&chat_id)])
    }

    /// Asks the driver, in the background, for the DECISIONS block its
    /// response left out; DecisionsFilled records it.
    fn fill_decisions(&self, chat_id: &str, message_id: &str) -> Task<Message> {
        let Some(chat) = self.chats.iter().find(|c| c.id == chat_id) else { return Task::none() };
        let Some(driver) = chat.driver() else { return Task::none() };
        let req = conductor::decisions_request(chat, driver, &self.user_name(), &self.settings.user_bio);
        let key = self.settings.key(driver.provider).to_string();
        let (provider, model) = (driver.provider, driver.model_id.clone());
        let (chat_id, message_id) = (chat_id.to_string(), message_id.to_string());
        Task::perform(api::complete(provider, key, model, req), move |r| Message::DecisionsFilled {
            chat_id: chat_id.clone(),
            message_id: message_id.clone(),
            text: r.ok(),
        })
    }

    /// If a reply asked to read, search or run things in the project,
    /// answers it and lets the same reply carry on. None when there's
    /// nothing to look up.
    fn answer_lookups(&mut self, message_id: &str) -> Option<Task<Message>> {
        let rounds = self.lookups.get(message_id)?.rounds;
        let (chat_id, _) = self.running.get(message_id)?.clone();
        let chat = self.chats.iter().find(|c| c.id == chat_id)?;
        let folder = chat.project.folder.clone()?;
        let allowed = chat.project.allowed.clone();
        let message = chat.messages.iter().find(|m| m.id == message_id)?;
        let Author::Model { provider, model_id, name, .. } = &message.author else { return None };
        let (key, name) = (data::model_key(*provider, model_id), name.clone());
        let raw = conductor::final_text(&message.content);
        let asked = project::parse_lookups(&raw);
        if asked.is_empty() {
            // A writing turn that described a change but sent no files gets one reminder.
            let l = self.lookups.get(message_id)?;
            let (_, blocks, cut) = if l.cue.writes_files() { project::parse_files_writing(&raw) } else { project::parse_files(&raw) };
            let wrote = message.files.len() + blocks.len() + cut.len() > 0;
            if l.cue.writes_files() && !l.nudged && !wrote && !raw.trim().is_empty() {
                self.lookups.get_mut(message_id)?.nudged = true;
                self.running.remove(message_id);
                let nudge = "(App: your reply has no FILE or EDIT blocks, so nothing was saved. Write the change \
                             now as FILE or EDIT blocks, then run the check.)"
                    .to_string();
                return Some(self.carry_on(&chat_id, message_id, &key, raw, Vec::new(), vec![nudge]));
            }
            // Approving without checking anything: one push to check first (small changes too).
            if l.cue == Cue::ReviewCode && !l.checked && message.looked.is_empty() && conductor::bare_approval(&raw) {
                let push = if chat.project.quick { conductor::CHECK_FIRST_SMALL } else { conductor::CHECK_FIRST };
                self.lookups.get_mut(message_id)?.checked = true;
                self.running.remove(message_id);
                return Some(self.carry_on(&chat_id, message_id, &key, raw, Vec::new(), vec![push.into()]));
            }
            // A fix is done: run the reviewers' PROOF scripts once; any that fail go back to the driver.
            // A review with PROOFs: run them once on the code as reviewed, so each is seen to fail.
            if matches!(l.cue, Cue::Fix | Cue::ReviewCode) && !l.proved {
                let review = l.cue == Cue::ReviewCode;
                let mut proofs = if review { conductor::proofs(&raw) } else { conductor::round_proofs(chat) };
                // A refactor's review: old-versus-new comparisons run with the proofs.
                let compared = if review { conductor::compares(&raw) } else { Vec::new() };
                proofs.extend(compared.iter().map(|c| conductor::compare_command(c)));
                if !proofs.is_empty() {
                    self.lookups.get_mut(message_id)?.proved = true;
                    self.running.remove(message_id);
                    let run = PendingRun {
                        chat_id: chat_id.clone(),
                        message_id: message_id.to_string(),
                        key,
                        name,
                        folder,
                        raw,
                        labels: Vec::new(),
                        results: if review {
                            [
                                (proofs.len() > compared.len()).then_some(conductor::RED_NOTE),
                                (!compared.is_empty()).then_some(conductor::COMPARE_NOTE),
                            ]
                            .into_iter()
                            .flatten()
                            .map(String::from)
                            .collect()
                        } else {
                            vec![conductor::PROOF_NOTE.to_string()]
                        },
                        commands: proofs,
                    };
                    return Some(self.dispatch_run(run, &allowed));
                }
            }
            // A review that still only announces after the reminder: press once for a verdict.
            if l.nudged && !l.pressed && matches!(l.cue, Cue::Critique | Cue::ReviewCode) && conductor::only_announces(&raw) {
                let push = conductor::press(message.looked.is_empty(), project::detect_check(&folder).as_deref());
                self.lookups.get_mut(message_id)?.pressed = true;
                self.running.remove(message_id);
                return Some(self.carry_on(&chat_id, message_id, &key, raw, Vec::new(), vec![push]));
            }
            // "I'll check X first" with nothing asked: one reminder to actually ask, or answer.
            if !l.nudged && conductor::only_announces(&raw) {
                self.lookups.get_mut(message_id)?.nudged = true;
                self.running.remove(message_id);
                let nudge = conductor::LOOK_NUDGE.to_string();
                return Some(self.carry_on(&chat_id, message_id, &key, raw, Vec::new(), vec![nudge]));
            }
            return None;
        }
        self.running.remove(message_id);
        // Files come first, so a reply can change code and then test it.
        let mut saved_note = Vec::new();
        let writing = self.lookups.get(message_id).is_some_and(|l| l.cue.writes_files());
        let (_, blocks, _) = if writing { project::parse_files_writing(&raw) } else { project::parse_files(&raw) };
        if !blocks.is_empty() {
            let (written, refused, changes) = project::write_files_tracked(&folder, &blocks);
            if !written.is_empty() {
                saved_note.push(format!("Saved: {}.", written.join(", ")));
            }
            if !refused.is_empty() {
                saved_note.push(format!("Not saved: {}.", refused.join(", ")));
            }
            if let Some(m) = self.chat_mut(&chat_id).and_then(|c| c.messages.iter_mut().find(|m| m.id == message_id)) {
                for c in changes {
                    match m.changes.iter_mut().find(|x| x.path == c.path) {
                        Some(first) => project::merge_change(&folder, first, c),
                        None => m.changes.push(c),
                    }
                }
                for f in written {
                    if !m.files.contains(&f) {
                        m.files.push(f);
                    }
                }
            }
            self.refresh_files();
        }
        if rounds >= MAX_LOOKUP_ROUNDS {
            let note = "(App: that's the limit on lookups for this reply. Answer now with what you have.)";
            return Some(self.carry_on(&chat_id, message_id, &key, raw, Vec::new(), vec![note.into()]));
        }
        let mut labels = Vec::new();
        let mut results = saved_note;
        let mut commands = Vec::new();
        let mut plays = Vec::new();
        let mut asks = Vec::new();
        for l in &asked {
            match l {
                project::Lookup::Run(cmd) => commands.push(cmd.clone()),
                project::Lookup::Play(script) => plays.push(script.clone()),
                project::Lookup::Ask(q) => asks.push(q.clone()),
                other => {
                    let (label, result) = project::run_lookup(&folder, other);
                    labels.push(label);
                    results.push(result);
                }
            }
        }
        // A reviewer's question goes to the driver as a short side request.
        let mut questions = Vec::new();
        if let Some(chat) = self.chats.iter().find(|c| c.id == chat_id)
            && let Some(driver) = chat.driver()
        {
            for q in asks.into_iter().take(1) {
                if driver.key() == key {
                    labels.push(format!("asked: {q}"));
                    results.push(format!("ASK {q} -> you are the driver; decide this yourself."));
                    continue;
                }
                let files = project::list_files(&folder);
                let (changed, focus) = focus_of(chat);
                let code = project::snapshot_focused(&folder, &changed, &focus);
                let req = conductor::answer_request(
                    chat, driver, &name, &q, &self.user_name(), &self.settings.user_bio, &files, &code,
                );
                match self.key_for(driver.provider) {
                    Ok(api_key) => questions.push((q, driver.name.clone(), driver.provider, driver.model_id.clone(), api_key, req)),
                    Err(_) => results.push(format!("ASK {q} -> {} can't be reached (no API key).", driver.name)),
                }
            }
        }
        if commands.is_empty() && plays.is_empty() && questions.is_empty() {
            return Some(self.carry_on(&chat_id, message_id, &key, raw, labels, results));
        }
        let run = PendingRun {
            chat_id: chat_id.clone(),
            message_id: message_id.to_string(),
            key,
            name,
            folder,
            raw,
            labels,
            results,
            commands,
        };
        if !plays.is_empty() || !questions.is_empty() {
            // The hidden browser only reads the project's files, so it needs no OK.
            let doing = match questions.first() {
                Some((_, driver, ..)) if plays.is_empty() => format!("a question by {driver}"),
                _ => "the page in a hidden browser".into(),
            };
            self.set_activity(message_id, Activity::Running(doing));
            self.playing.insert(message_id.to_string(), chat_id);
            let folder = run.folder.clone();
            return Some(Task::perform(
                async move {
                    let mut outs = Vec::new();
                    for script in plays {
                        let (label, report) = project::play(folder.clone(), script.clone()).await;
                        outs.push((label, format!("Script:\n```js\n{}\n```\n{report}", script.trim())));
                    }
                    for (q, driver, provider, model, api_key, req) in questions {
                        let answer = api::complete(provider, api_key, model, req).await;
                        let answer = match answer {
                            Ok(a) => conductor::final_text(&a).trim().to_string(),
                            Err(e) => format!("(no answer: {e})"),
                        };
                        outs.push((
                            format!("asked {driver}: {q} — {}", crate::views::truncate(&answer, 240)),
                            format!("ASK {driver}: {q}\n{driver} answers: {answer}"),
                        ));
                    }
                    outs
                },
                move |outcomes| Message::Played { run: run.clone(), outcomes },
            ));
        }
        Some(self.dispatch_run(run, &allowed))
    }

    /// Runs a reply's commands, or waits for the human's OK first.
    fn dispatch_run(&mut self, run: PendingRun, allowed: &[String]) -> Task<Message> {
        let (chat_id, message_id) = (run.chat_id.clone(), run.message_id.clone());
        if run.commands.is_empty() {
            return self.carry_on(&chat_id, &message_id, &run.key, run.raw, run.labels, run.results);
        }
        if run.commands.iter().all(|c| project::is_allowed(allowed, c)) {
            self.run_commands(run)
        } else {
            self.set_activity(&message_id, Activity::WaitingForOk);
            self.permission.entry(chat_id).or_default().push_back(run);
            self.scroll_end()
        }
    }

    /// Rewrites the notes the app keeps (notes/DECISIONS.md, notes/IDEAS.md)
    /// in a Code mode chat's project folder.
    fn sync_notes(&self, chat_id: &str) {
        let Some(chat) = self.chats.iter().find(|c| c.id == chat_id) else { return };
        if chat.workspace != Workspace::Code {
            return;
        }
        if let Some(folder) = &chat.project.folder {
            project::write_kept_notes(folder, &chat.project.decisions, &chat.project.ideas);
        }
    }

    /// Starts the code review, first taking a screenshot of a web page when a
    /// reviewer can look at it.
    fn review_code(&mut self, chat_id: &str) -> Task<Message> {
        let Some(chat) = self.chats.iter().find(|c| c.id == chat_id) else { return Task::none() };
        let someone_sees = chat.reviewers().iter().any(|p| p.vision) || chat.driver().is_some_and(|d| d.vision);
        let latest = chat
            .messages
            .iter()
            .rev()
            .find(|m| matches!(m.stage, Some(Stage::Build | Stage::Fix)) && !m.error)
            .map(|m| m.id.clone());
        let (Some(folder), Some(message_id), true) = (chat.project.folder.clone(), latest, someone_sees) else {
            return self.begin_step(chat_id, Step::CodeReviewing);
        };
        if !project::can_screenshot(&folder) {
            return self.begin_step(chat_id, Step::CodeReviewing);
        }
        // The review step waits on the screenshot; Stop clears it.
        self.reviews.remove(chat_id);
        self.shooting.insert(chat_id.to_string());
        let chat_id = chat_id.to_string();
        Task::perform(project::screenshot(folder), move |path| Message::Shot {
            chat_id: chat_id.clone(),
            message_id: message_id.clone(),
            path,
        })
    }

    /// The driver's latest Build or Fix reply ended with a failing command, and
    /// no reviewer has taken over in this step yet: time for fresh eyes.
    /// Marks the step as rescued when it says yes.
    fn needs_rescue(&mut self, chat_id: &str) -> bool {
        let Some(chat) = self.chats.iter().find(|c| c.id == chat_id) else { return false };
        if self.rescued.contains(chat_id) || chat.reviewers().is_empty() {
            return false;
        }
        let failed = chat
            .messages
            .last()
            .filter(|m| matches!(m.stage, Some(Stage::Build | Stage::Fix)) && !m.error)
            .is_some_and(|m| self.last_failed.get(&m.id).copied().unwrap_or(false));
        if failed {
            self.rescued.insert(chat_id.to_string());
        }
        failed
    }

    /// Whether the human's own run of this chat's project is going.
    pub fn project_running(&self, chat_id: &str) -> bool {
        self.runs.contains_key(chat_id)
    }

    /// Whether a Code mode review loop is running in this chat (notes can be queued).
    pub fn is_reviewing(&self, chat_id: &str) -> bool {
        self.reviews.contains_key(chat_id) || self.shooting.contains(chat_id)
    }

    /// The Code mode step a chat is in, for the header.
    pub fn step_label(&self, chat_id: &str) -> Option<&'static str> {
        let quick = self.chats.iter().find(|c| c.id == chat_id).is_some_and(|c| c.project.quick);
        self.reviews.get(chat_id).map(|r| match r.step {
            Step::Building if quick => "Quick fix",
            step => step.label(),
        })
    }

    /// Updates what a pending reply is doing, keeping when it started.
    fn set_activity(&mut self, message_id: &str, activity: Activity) {
        if let Some((_, current)) = self.activity.get_mut(message_id) {
            *current = activity;
        }
    }

    /// Runs the commands a reply asked for, then lets it carry on.
    fn run_commands(&mut self, run: PendingRun) -> Task<Message> {
        let log = self.terminal.entry(run.chat_id.clone()).or_default();
        let base = log.len();
        for cmd in &run.commands {
            log.push(RunLog { cmd: cmd.clone(), output: String::new(), code: None, running: true });
        }
        if self.current.as_deref() == Some(run.chat_id.as_str()) {
            self.panel_tab = PanelTab::Terminal;
            self.preview = None;
        }
        self.set_activity(&run.message_id, Activity::Running(run.commands.join(" · ")));
        let (folder, commands) = (run.folder.clone(), run.commands.clone());
        let (chat_id, message_id) = (run.chat_id.clone(), run.message_id.clone());
        let stream = iced::stream::channel(64, async move |mut tx: futures::channel::mpsc::Sender<RunEvent>| {
            let mut out = Vec::new();
            for (i, cmd) in commands.into_iter().enumerate() {
                let mut live = tx.clone();
                let r = project::run_command_live(folder.clone(), cmd.clone(), move |chunk| {
                    let _ = live.try_send(RunEvent::Output(base + i, chunk));
                })
                .await;
                out.push((cmd, r));
            }
            let _ = futures::SinkExt::send(&mut tx, RunEvent::Done(out)).await;
        });
        let output_chat = chat_id.clone();
        let (task, handle) = Task::run(stream, move |event| match event {
            RunEvent::Output(index, chunk) => Message::CommandOutput { chat_id: output_chat.clone(), index, chunk },
            RunEvent::Done(outcomes) => Message::CommandsRan { run: run.clone(), outcomes },
        })
        .abortable();
        self.commands.insert(message_id, (chat_id, handle));
        task
    }

    /// Feeds lookup results back to a reply and streams the rest of it.
    fn carry_on(
        &mut self,
        chat_id: &str,
        message_id: &str,
        key: &str,
        raw: String,
        labels: Vec<String>,
        results: Vec<String>,
    ) -> Task<Message> {
        if !self.lookups.contains_key(message_id) {
            return Task::none();
        }
        // Anything the human sent meanwhile goes in with the results.
        let mut results = results;
        if let Some(notes) = self.deliver_notes(chat_id, message_id) {
            results.push(notes);
        }
        let Some(l) = self.lookups.get_mut(message_id) else { return Task::none() };
        l.rounds += 1;
        let cue = l.cue;
        l.turns.push(api::Turn { role: api::Role::Assistant, text: raw, images: Vec::new() });
        l.turns.push(api::Turn {
            role: api::Role::User,
            text: format!(
                "(App: here's what you asked for. Carry on with your reply.)\n\n{}",
                results.join("\n\n")
            ),
            images: Vec::new(),
        });
        let Some(chat) = self.chat_mut(chat_id) else { return Task::none() };
        let Some(message) = chat.messages.iter_mut().find(|m| m.id == message_id) else { return Task::none() };
        let text = conductor::final_text(&message.content);
        let (prose, _, _) = if matches!(message.stage, Some(Stage::Build | Stage::Fix)) {
            project::parse_files_writing(&text)
        } else {
            project::parse_files(&text)
        };
        let said = project::strip_lookups(&prose);
        if !said.is_empty() {
            message.earlier.push(said);
        }
        message.content.clear();
        message.looked.extend(labels);
        self.rendered.remove(message_id);
        self.stream_turn(chat_id, key, cue, Some(message_id.to_string()))
    }

    /// A model turned out not to work with this key: hide it everywhere and
    /// take it out of the chat instead of leaving an error behind.
    fn drop_unavailable(&mut self, message_id: &str) -> Task<Message> {
        let Some((chat_id, message)) = self.find_message(message_id) else { return Task::none() };
        let Author::Model { provider, model_id, name, .. } = message.author.clone() else { return Task::none() };
        self.running.remove(message_id);
        self.rendered.remove(message_id);
        let key = data::model_key(provider, &model_id);
        if !self.settings.hidden_models.contains(&key) {
            self.settings.hidden_models.push(key.clone());
        }
        if provider == Provider::Together {
            self.settings.together_access.insert(model_id.clone(), false);
        }
        self.settings.default_models.retain(|k| *k != key);
        self.store.save_settings(&self.settings);
        let models = self.models.clone();
        if let Some(chat) = self.chat_mut(&chat_id) {
            chat.messages.retain(|m| m.id != message_id);
            chat.participants.retain(|p| p.key() != key);
            data::assign_names(&mut chat.participants, &models);
        }
        self.queue.retain(|t| t.participant != key);
        let toast = self.notify(format!("{name} isn't available with your {} key, so it was removed.", provider.label()));
        let next = self.next_turn();
        if !self.is_busy(&chat_id) {
            self.save_chat(&chat_id);
        }
        Task::batch([toast, next])
    }

    fn maybe_title(&mut self, chat_id: &str) -> Task<Message> {
        let Some(chat) = self.chats.iter().find(|c| c.id == chat_id) else { return Task::none() };
        if chat.title != NEW_CHAT_TITLE || self.titling.iter().any(|c| c == chat_id) {
            return Task::none();
        }
        let has_reply = chat.messages.iter().any(|m| !matches!(m.author, Author::User) && !m.error);
        let Some(model) = chat.participants.iter().find(|p| p.kind == ModelKind::Chat) else { return Task::none() };
        if !has_reply {
            return Task::none();
        }
        let mut request = conductor::title_request(chat, &self.user_name());
        if model.provider == Provider::Anthropic {
            request.max_tokens = Some(2000); // leaves room for thinking
        }
        let (provider, model) = (model.provider, model.model_id.clone());
        let Ok(key) = self.key_for(provider) else { return Task::none() };
        let id = chat_id.to_string();
        self.titling.push(id.clone());
        Task::perform(api::complete(provider, key, model, request), move |r| Message::TitleDone {
            chat_id: id.clone(),
            title: r.ok().and_then(|t| conductor::clean_title(&t)),
        })
    }

    fn stop(&mut self) -> Task<Message> {
        let Some(chat_id) = self.current.clone() else { return Task::none() };
        self.queue.retain(|t| t.chat_id != chat_id);
        self.reviews.remove(&chat_id);
        self.shooting.remove(&chat_id);
        self.playing.retain(|_, c| c != &chat_id);
        // Notes no model saw yet go back to the message box.
        if let Some(notes) = self.notes.remove(&chat_id)
            && self.composer.text().trim().is_empty()
        {
            self.composer = text_editor::Content::with_text(&notes.join("\n\n"));
        }
        self.permission.remove(&chat_id);
        self.commands.retain(|_, (c, handle)| {
            if *c == chat_id {
                handle.abort();
            }
            *c != chat_id
        });
        if let Some(log) = self.terminal.get_mut(&chat_id) {
            for e in log.iter_mut().filter(|e| e.running) {
                e.running = false;
                e.output = "stopped".into();
            }
        }
        let ids: Vec<String> =
            self.running.iter().filter(|(_, (c, _))| *c == chat_id).map(|(id, _)| id.clone()).collect();
        self.stopping = true;
        for id in &ids {
            if let Some((_, handle)) = self.running.get(id) {
                handle.abort();
            }
            // Keep whatever was written so far.
            let keep = self
                .find_message(id)
                .map(|(_, m)| !conductor::final_text(&m.content).is_empty())
                .unwrap_or(false);
            if keep {
                let _ = self.finish(id, None);
            } else {
                self.running.remove(id);
                if let Some(chat) = self.chat_mut(&chat_id) {
                    chat.messages.retain(|m| &m.id != id);
                }
            }
        }
        self.stopping = false;
        // Replies paused for lookups or commands: keep what they said.
        let running = &self.running;
        if let Some(chat) = self.chats.iter_mut().find(|c| c.id == chat_id) {
            chat.messages.retain(|m| !(m.pending && !running.contains_key(&m.id) && m.content.trim().is_empty() && m.looked.is_empty()));
            for m in chat.messages.iter_mut().filter(|m| m.pending && !running.contains_key(&m.id)) {
                m.pending = false;
                if m.content.trim().is_empty() {
                    m.content = "(Stopped.)".into();
                }
            }
        }
        self.save_chat(&chat_id);
        Task::none()
    }

    // ---------- Update ----------

    pub fn update(&mut self, message: Message) -> Task<Message> {
        let task = self.handle(message);
        self.sync_files();
        task
    }

    fn handle(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::OnboardingNext => match self.onboarding {
                Some(OnboardingStep::Welcome) => {
                    self.onboarding = Some(OnboardingStep::Key);
                    self.store.save_settings(&self.settings);
                    Task::none()
                }
                Some(OnboardingStep::Key) => {
                    if self.settings.connected().is_empty() || self.connecting {
                        return Task::none();
                    }
                    self.store.save_settings(&self.settings);
                    self.connecting = true;
                    self.models_errors.clear();
                    let task = self.load_models();
                    self.maybe_advance_onboarding();
                    task
                }
                _ => Task::none(),
            },
            Message::OnboardingBack => {
                self.onboarding = match self.onboarding {
                    Some(OnboardingStep::Models) => Some(OnboardingStep::Key),
                    _ => Some(OnboardingStep::Welcome),
                };
                self.picker = None;
                Task::none()
            }
            Message::OnboardingFinish => {
                let Some(picker) = self.picker.take() else { return Task::none() };
                if picker.selected.is_empty() {
                    self.picker = Some(picker);
                    return Task::none();
                }
                self.settings.default_models = picker.selected;
                self.settings.onboarded = true;
                self.store.save_settings(&self.settings);
                self.onboarding = None;
                self.new_chat();
                operation::focus(COMPOSER)
            }

            Message::LoadModels => self.load_models(),
            Message::ModelsLoaded(provider, result) => {
                self.models_loading.remove(&provider);
                let task = match result {
                    Ok(models) => {
                        self.models_errors.remove(&provider);
                        self.set_models(provider, models)
                    }
                    Err(e) => {
                        self.models_errors.insert(provider, e);
                        Task::none()
                    }
                };
                self.maybe_advance_onboarding();
                task
            }
            Message::AccessChecked(results) => {
                self.access_checking = false;
                let full = results.len() >= self.models.iter().filter(|m| m.provider == Provider::Together).count() / 2;
                self.settings.together_access.extend(results);
                if full {
                    self.settings.together_checked_at = chrono::Utc::now().timestamp();
                }
                self.store.save_settings(&self.settings);
                self.refresh_participants();
                self.maybe_advance_onboarding();
                Task::none()
            }

            Message::NewChat => {
                if self.onboarding.is_some() {
                    return Task::none();
                }
                self.new_chat();
                self.attachments.clear();
                operation::focus(COMPOSER)
            }
            Message::DecisionsFilled { chat_id, message_id, text } => {
                let Some(text) = text else { return Task::none() };
                let (_, found, _) = conductor::parse_response(&text, data::now());
                if found.is_empty() {
                    return Task::none();
                }
                if let Some(chat) = self.chat_mut(&chat_id) {
                    chat.project.decisions.extend(found.into_iter().map(|d| Decision { source: message_id.clone(), ..d }));
                }
                self.sync_notes(&chat_id);
                self.save_chat(&chat_id);
                Task::none()
            }
            Message::MessagesScrolled(view) => {
                let bottom = at_bottom(view.absolute_offset().y, view.content_bounds().height, view.bounds().height);
                // Back at the bottom by hand: snap, so the list follows new content again.
                let task = if bottom && !self.follow { operation::snap_to_end(MESSAGES_SCROLL) } else { Task::none() };
                self.follow = bottom;
                task
            }
            Message::SelectChat(id) => {
                self.follow = true;
                if self.current.as_ref() != Some(&id) {
                    if let Some(c) = self.chats.iter().find(|c| c.id == id) {
                        self.workspace = c.workspace;
                    }
                    self.current = Some(id);
                    self.render_current();
                    self.attachments.clear();
                }
                Task::batch([self.scroll_end(), operation::focus(COMPOSER)])
            }
            Message::DeleteChat(id) => {
                let running: Vec<String> =
                    self.running.iter().filter(|(_, (c, _))| *c == id).map(|(m, _)| m.clone()).collect();
                for m in running {
                    if let Some((_, h)) = self.running.remove(&m) {
                        h.abort();
                    }
                }
                self.queue.retain(|t| t.chat_id != id);
                if let Some(pos) = self.chats.iter().position(|c| c.id == id) {
                    let chat = self.chats.remove(pos);
                    self.store.delete_chat(&chat);
                }
                if self.current.as_ref() == Some(&id) {
                    let workspace = self.workspace;
                    self.current =
                        self.chats.iter().find(|c| c.workspace == workspace).map(|c| c.id.clone());
                    if self.current.is_none() {
                        self.new_chat();
                    }
                    self.render_current();
                }
                Task::none()
            }
            Message::NewGroup => {
                let group = data::Group { id: data::new_id(), name: "New project".into(), open: true };
                self.renaming = Some((group.id.clone(), String::new()));
                self.settings.groups.insert(0, group);
                self.store.save_settings(&self.settings);
                operation::focus(RENAME)
            }
            Message::NewChatIn(id) => {
                if self.onboarding.is_some() {
                    return Task::none();
                }
                if let Some(g) = self.settings.groups.iter_mut().find(|g| g.id == id) {
                    g.open = true;
                }
                self.store.save_settings(&self.settings);
                self.new_chat_in(Some(id));
                self.attachments.clear();
                operation::focus(COMPOSER)
            }
            Message::ToggleGroup(id) => {
                if let Some(g) = self.settings.groups.iter_mut().find(|g| g.id == id) {
                    g.open = !g.open;
                }
                self.store.save_settings(&self.settings);
                Task::none()
            }
            Message::RenameGroup(id) => {
                let name = self.settings.groups.iter().find(|g| g.id == id).map(|g| g.name.clone());
                let Some(name) = name else { return Task::none() };
                self.renaming = Some((id, name));
                operation::focus(RENAME)
            }
            Message::RenameInput(text) => {
                if let Some((_, name)) = &mut self.renaming {
                    *name = text;
                }
                Task::none()
            }
            Message::RenameDone => {
                if let Some((id, name)) = self.renaming.take() {
                    let name = name.trim();
                    if let Some(g) = self.settings.groups.iter_mut().find(|g| g.id == id)
                        && !name.is_empty()
                    {
                        g.name = name.to_string();
                    }
                    self.store.save_settings(&self.settings);
                }
                Task::none()
            }
            Message::DeleteGroup(id) => {
                // The chats stay; they just leave the project.
                self.settings.groups.retain(|g| g.id != id);
                self.store.save_settings(&self.settings);
                let moved: Vec<String> =
                    self.chats.iter().filter(|c| c.group.as_ref() == Some(&id)).map(|c| c.id.clone()).collect();
                for chat_id in moved {
                    if let Some(c) = self.chat_mut(&chat_id) {
                        c.group = None;
                    }
                    self.save_chat(&chat_id);
                }
                if self.renaming.as_ref().is_some_and(|(r, _)| r == &id) {
                    self.renaming = None;
                }
                Task::none()
            }
            Message::MoveChat(group) => {
                let Some(id) = self.current.clone() else { return Task::none() };
                if let Some(g) = group.as_ref().and_then(|g| self.settings.groups.iter_mut().find(|x| &x.id == g)) {
                    g.open = true;
                    self.store.save_settings(&self.settings);
                }
                if let Some(c) = self.chat_mut(&id) {
                    c.group = group;
                }
                self.save_chat(&id);
                Task::none()
            }
            Message::TogglePin(id) => {
                if let Some(chat) = self.chat_mut(&id) {
                    chat.pinned = !chat.pinned;
                }
                self.save_chat(&id);
                Task::none()
            }

            Message::Composer(action) => {
                self.composer.perform(action);
                Task::none()
            }
            Message::Suggest(prompt) => {
                self.composer = text_editor::Content::with_text(&prompt);
                self.composer.perform(text_editor::Action::Move(text_editor::Motion::DocumentEnd));
                operation::focus(COMPOSER)
            }
            Message::Send => self.send(),
            Message::Stop => self.stop(),
            Message::Discuss => self.discuss(),
            Message::PickAttachments => Task::perform(
                async {
                    rfd::AsyncFileDialog::new()
                        .set_title("Attach images")
                        .add_filter("Images", &["png", "jpg", "jpeg", "webp", "gif"])
                        .pick_files()
                        .await
                        .map(|files| files.iter().map(|f| f.path().to_path_buf()).collect())
                        .unwrap_or_default()
                },
                Message::AttachmentsPicked,
            ),
            Message::AttachmentsPicked(paths) => {
                Task::batch(paths.into_iter().map(|p| self.import(p)))
            }
            Message::AttachmentReady(result) => match result {
                Ok(path) => {
                    self.attachments.push(path);
                    let vision = self
                        .current_chat()
                        .is_some_and(|c| c.participants.iter().any(|p| p.enabled && p.vision));
                    if vision {
                        Task::none()
                    } else {
                        self.notify("None of the enabled models can see images. Add a vision model to discuss it.")
                    }
                }
                Err(e) => self.notify(e),
            },
            Message::RemoveAttachment(i) => {
                if i < self.attachments.len() {
                    self.attachments.remove(i);
                }
                Task::none()
            }
            Message::ToggleParticipant(key) => {
                let Some(id) = self.current.clone() else { return Task::none() };
                if let Some(p) = self.chat_mut(&id).and_then(|c| c.participants.iter_mut().find(|p| p.key() == key))
                {
                    p.enabled = !p.enabled;
                }
                self.save_chat(&id);
                Task::none()
            }
            Message::SetWorkspace(workspace) => {
                if self.workspace == workspace || self.onboarding.is_some() {
                    return Task::none();
                }
                // Each side keeps its own chats: go back to the latest one there,
                // or start a fresh one.
                self.workspace = workspace;
                self.attachments.clear();
                self.preview = None;
                match self.chats.iter().filter(|c| c.workspace == workspace).max_by_key(|c| c.updated_at) {
                    Some(c) => {
                        self.current = Some(c.id.clone());
                        self.render_current();
                    }
                    None => self.new_chat(),
                }
                Task::batch([self.scroll_end(), operation::focus(COMPOSER)])
            }
            Message::PickFolder => Task::perform(
                async {
                    rfd::AsyncFileDialog::new()
                        .set_title("Choose a project folder")
                        .pick_folder()
                        .await
                        .map(|f| f.path().to_path_buf())
                },
                Message::FolderPicked,
            ),
            Message::FolderPicked(folder) => {
                let (Some(folder), Some(id)) = (folder, self.current.clone()) else { return Task::none() };
                // A new, empty project starts with version history.
                let empty = std::fs::read_dir(&folder).map(|mut d| d.next().is_none()).unwrap_or(false);
                if empty {
                    let _ = project::git_init(&folder);
                }
                if let Some(c) = self.chat_mut(&id) {
                    c.project.folder = Some(folder);
                }
                self.save_chat(&id);
                Task::none()
            }
            Message::OpenFolder => {
                if let Some(folder) = self.current_chat().and_then(|c| c.project.folder.clone()) {
                    let _ = open::that_detached(folder);
                }
                Task::none()
            }
            Message::CycleDriver => {
                let Some(id) = self.current.clone() else { return Task::none() };
                if self.is_busy(&id) {
                    return Task::none();
                }
                let Some(c) = self.chat_mut(&id) else { return Task::none() };
                let on: Vec<String> = c
                    .participants
                    .iter()
                    .filter(|p| p.enabled && p.kind == ModelKind::Chat)
                    .map(|p| p.key())
                    .collect();
                let current = c.driver().map(|d| d.key());
                let i = current.and_then(|k| on.iter().position(|x| *x == k)).map_or(0, |i| (i + 1) % on.len().max(1));
                c.project.driver = on.get(i).cloned();
                self.save_chat(&id);
                Task::none()
            }
            Message::Choose(i) => {
                let Some(id) = self.current.clone() else { return Task::none() };
                if self.is_busy(&id) {
                    return Task::none();
                }
                let Some(c) = self.chat_mut(&id) else { return Task::none() };
                let Some(q) = c.project.question.take() else { return Task::none() };
                let Some((option, who)) = q.options.get(i).cloned() else { return Task::none() };
                c.project.decisions.push(Decision {
                    verdict: Verdict::Chosen,
                    text: format!("{} → {option}", q.text.trim_end_matches('?')),
                    by: who,
                    why: String::new(),
                    at: data::now(),
                    source: String::new(),
                });
                c.messages.push(ChatMessage {
                    id: data::new_id(),
                    author: Author::User,
                    content: format!("{} Let's go with: {option}.", q.text),
                    images: Vec::new(),
                    timestamp: data::now(),
                    error: false,
                    pending: false,
                    stage: None,
                    files: Vec::new(),
            looked: Vec::new(),
            earlier: Vec::new(),
            shot: None,
            changes: Vec::new(),
            undone: false, took_ms: None, tokens: None, cost: None,
                });
                self.save_chat(&id);
                Task::batch([self.scroll_end(), self.begin_step(&id, Step::Settling)])
            }
            Message::AnotherRound => {
                let Some(id) = self.current.clone() else { return Task::none() };
                if self.is_busy(&id) {
                    return Task::none();
                }
                if let Some(c) = self.chat_mut(&id) {
                    c.project.question = None;
                }
                Task::batch([self.scroll_end(), self.begin_step(&id, Step::Critiquing)])
            }
            Message::Idea(index, action) => {
                let Some(id) = self.current.clone() else { return Task::none() };
                let Some(c) = self.chat_mut(&id) else { return Task::none() };
                let Some(idea) = c.project.ideas.get_mut(index) else { return Task::none() };
                match action {
                    IdeaAction::BuildNext => {
                        let request = format!("Let's build {}'s idea next: {}", idea.by, idea.text);
                        // Sending it is the human's call; the driver decides nothing more about it.
                        idea.status = data::IdeaStatus::Taken;
                        idea.why = "You asked for it".into();
                        self.save_chat(&id);
                        self.sync_notes(&id);
                        self.composer = text_editor::Content::with_text(&request);
                        operation::focus(COMPOSER)
                    }
                    IdeaAction::Drop => {
                        idea.status = data::IdeaStatus::Declined;
                        idea.why = "You dropped it".into();
                        self.save_chat(&id);
                        self.sync_notes(&id);
                        Task::none()
                    }
                }
            }
            Message::Shot { chat_id, message_id, path } => {
                if !self.shooting.remove(&chat_id) {
                    return Task::none(); // stopped meanwhile
                }
                if let Some(m) = self.chat_mut(&chat_id).and_then(|c| c.messages.iter_mut().find(|m| m.id == message_id)) {
                    m.shot = path;
                }
                self.save_chat(&chat_id);
                self.begin_step(&chat_id, Step::CodeReviewing)
            }
            Message::Commit => {
                let Some(id) = self.current.clone() else { return Task::none() };
                let Some(offer) = self.commit_offers.remove(&id) else { return Task::none() };
                let Some(folder) = self.current_chat().and_then(|c| c.project.folder.clone()) else { return Task::none() };
                match project::commit_paths(&folder, &offer.paths, &offer.message) {
                    Ok(hash) => {
                        self.refresh_commits();
                        self.notify(format!("Committed {hash}: {}", crate::views::truncate(&offer.message, 60)))
                    }
                    Err(e) => self.notify(format!("Couldn't commit: {e}")),
                }
            }
            Message::TrackWithGit => {
                let Some(folder) = self.files_for.clone() else { return Task::none() };
                match project::git_init(&folder) {
                    Ok(()) => {
                        self.refresh_commits();
                        self.notify("Changes in this project are now tracked with git.")
                    }
                    Err(e) => self.notify(format!("Couldn't start git: {e}")),
                }
            }
            Message::SkipCommit => {
                if let Some(id) = self.current.clone() {
                    self.commit_offers.remove(&id);
                }
                Task::none()
            }
            Message::KeepChecks => {
                let Some(id) = self.current.clone() else { return Task::none() };
                let Some(offer) = self.keep_offers.remove(&id) else { return Task::none() };
                if self.is_busy(&id) {
                    return Task::none();
                }
                self.composer = text_editor::Content::with_text(&conductor::keep_request(&offer.reviewer, &offer.checks));
                self.send()
            }
            Message::SkipKeep => {
                if let Some(id) = self.current.clone() {
                    self.keep_offers.remove(&id);
                }
                Task::none()
            }
            Message::DropNote(i) => {
                if let Some(id) = self.current.clone()
                    && let Some(notes) = self.notes.get_mut(&id)
                    && i < notes.len()
                {
                    let text = notes.remove(i);
                    if self.composer.text().trim().is_empty() {
                        self.composer = text_editor::Content::with_text(&text);
                    }
                }
                Task::none()
            }
            Message::SetRole(key, role) => {
                let Some(id) = self.current.clone() else { return Task::none() };
                let Some(c) = self.chat_mut(&id) else { return Task::none() };
                c.project.roles.insert(key, role);
                self.save_chat(&id);
                Task::none()
            }
            Message::MakeDriver(name) => {
                let Some(id) = self.current.clone() else { return Task::none() };
                if self.is_busy(&id) {
                    return Task::none();
                }
                let Some(c) = self.chat_mut(&id) else { return Task::none() };
                let Some(key) = c.participants.iter().find(|p| p.enabled && p.name == name).map(|p| p.key()) else {
                    return Task::none();
                };
                c.project.driver = Some(key);
                self.save_chat(&id);
                Task::none()
            }
            Message::RunProject => {
                let Some(chat) = self.current_chat() else { return Task::none() };
                let chat_id = chat.id.clone();
                let Some(folder) = chat.project.folder.clone() else { return Task::none() };
                match project::detect_run(&folder) {
                    None => self.notify("Not sure how to run this project yet. Ask the models to add a README or a start script."),
                    Some(project::RunTarget::Open(rel)) => {
                        let path = folder.join(&rel);
                        // Only a file inside the project, never a link out of it.
                        let inside = path.canonicalize().ok().zip(folder.canonicalize().ok()).is_some_and(|(p, f)| p.starts_with(f));
                        if !inside || path.is_symlink() {
                            return self.notify("That page isn't inside the project folder.");
                        }
                        let _ = std::process::Command::new("/usr/bin/open").arg(&path).spawn();
                        Task::none()
                    }
                    Some(project::RunTarget::Command(cmd)) => {
                        // Running again replaces the last run.
                        if let Some(old) = self.runs.remove(&chat_id) {
                            old.abort();
                        }
                        let log = self.terminal.entry(chat_id.clone()).or_default();
                        for entry in log.iter_mut().filter(|e| e.running && e.cmd.starts_with("▶ ")) {
                            entry.running = false;
                            entry.output.push_str("\n(stopped)");
                        }
                        log.push(RunLog { cmd: format!("▶ {cmd}"), output: String::new(), code: None, running: true });
                        let index = log.len() - 1;
                        self.panel_tab = PanelTab::Terminal;
                        let stream = iced::stream::channel(64, async move |mut tx: futures::channel::mpsc::Sender<ProjectRun>| {
                            let mut live = tx.clone();
                            let r = project::run_command_for(folder, cmd, None, false, move |chunk| {
                                let _ = live.try_send(ProjectRun::Output(chunk));
                            })
                            .await;
                            let _ = futures::SinkExt::send(&mut tx, ProjectRun::Ended(r.code)).await;
                        });
                        let id = chat_id.clone();
                        let (task, handle) = Task::run(stream, move |event| Message::ProjectRun { chat_id: id.clone(), index, event }).abortable();
                        self.runs.insert(chat_id, handle);
                        task
                    }
                }
            }
            Message::StopProject => {
                let Some(id) = self.current.clone() else { return Task::none() };
                if let Some(handle) = self.runs.remove(&id) {
                    // Dropping the run kills everything it started.
                    handle.abort();
                }
                if let Some(log) = self.terminal.get_mut(&id) {
                    for entry in log.iter_mut().filter(|e| e.running && e.cmd.starts_with("▶ ")) {
                        entry.running = false;
                        entry.output.push_str("\n(stopped)");
                    }
                }
                Task::none()
            }
            Message::ProjectRun { chat_id, index, event } => {
                let Some(entry) = self.terminal.get_mut(&chat_id).and_then(|log| log.get_mut(index)) else { return Task::none() };
                if !entry.running {
                    return Task::none();
                }
                match event {
                    ProjectRun::Output(chunk) => {
                        entry.output.push_str(&chunk);
                        if entry.output.len() > 24_000 {
                            let mut cut = entry.output.len() - 12_000;
                            while !entry.output.is_char_boundary(cut) {
                                cut += 1;
                            }
                            entry.output.drain(..cut);
                        }
                    }
                    ProjectRun::Ended(code) => {
                        entry.running = false;
                        entry.code = code;
                        self.runs.remove(&chat_id);
                    }
                }
                Task::none()
            }
            Message::ToggleEarlier(id) => {
                if !self.expanded.remove(&id) {
                    self.expanded.insert(id);
                }
                Task::none()
            }
            Message::ResolveBlock(choice) => {
                let Some(id) = self.current.clone() else { return Task::none() };
                if self.is_busy(&id) {
                    return Task::none();
                }
                let Some(c) = self.chat_mut(&id) else { return Task::none() };
                let blocked = std::mem::take(&mut c.project.blocked);
                if blocked.is_empty() {
                    return Task::none();
                }
                let who = blocked.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>().join(", ");
                match choice {
                    BlockChoice::FixAgain => {
                        self.fix_rounds.remove(&id);
                        self.save_chat(&id);
                        Task::batch([self.scroll_end(), self.begin_step(&id, Step::Fixing)])
                    }
                    BlockChoice::Keep => {
                        c.project.decisions.push(Decision {
                            verdict: Verdict::Chosen,
                            text: "Kept the code despite the block".into(),
                            by: who,
                            why: String::new(),
                            at: data::now(),
                            source: String::new(),
                        });
                        self.save_chat(&id);
                        self.sync_notes(&id);
                        Task::none()
                    }
                    BlockChoice::Undo => {
                        // The step began with its build reply.
                        let build = c
                            .messages
                            .iter()
                            .rev()
                            .find(|m| m.stage == Some(Stage::Build) && !m.undone && !m.changes.is_empty())
                            .map(|m| m.id.clone());
                        self.save_chat(&id);
                        match build {
                            Some(mid) => self.update(Message::Undo(mid)),
                            None => self.notify("There's nothing from this step to undo."),
                        }
                    }
                }
            }
            Message::RemoveRule(rule) => {
                let Some(id) = self.current.clone() else { return Task::none() };
                if let Some(c) = self.chat_mut(&id) {
                    c.project.allowed.retain(|r| *r != rule);
                }
                self.save_chat(&id);
                Task::none()
            }
            Message::Undo(message_id) => {
                let Some(id) = self.current.clone() else { return Task::none() };
                if self.is_busy(&id) {
                    return Task::none();
                }
                let Some(chat) = self.chat_mut(&id) else { return Task::none() };
                let Some(folder) = chat.project.folder.clone() else { return Task::none() };
                let Some(start) = chat.messages.iter().position(|m| m.id == message_id) else { return Task::none() };
                // Newest first, so each file ends up as it was before this reply.
                let mut changes = Vec::new();
                let mut undone = Vec::new();
                for m in chat.messages[start..].iter_mut().rev() {
                    if m.undone || m.changes.is_empty() {
                        continue;
                    }
                    changes.extend(m.changes.iter().rev().cloned());
                    undone.extend(m.files.iter().cloned());
                    m.undone = true;
                }
                if changes.is_empty() {
                    return Task::none();
                }
                let problems = project::undo_changes(&folder, &changes);
                undone.sort();
                undone.dedup();
                // The models need to know the files went back.
                chat.messages.push(ChatMessage {
                    id: data::new_id(),
                    author: Author::User,
                    content: format!(
                        "(I undid the changes to {}: those files are back to how they were before that step.)",
                        undone.join(", ")
                    ),
                    images: Vec::new(),
                    timestamp: data::now(),
                    error: false,
                    pending: false,
                    stage: None,
                    files: Vec::new(),
                    looked: Vec::new(),
                    earlier: Vec::new(),
                    shot: None,
                    changes: Vec::new(),
                    undone: false, took_ms: None, tokens: None, cost: None,
                });
                self.save_chat(&id);
                self.refresh_files();
                self.preview = None;
                let note = if problems.is_empty() {
                    format!("Undid changes to {} file{}.", undone.len(), if undone.len() == 1 { "" } else { "s" })
                } else {
                    format!("Undid most changes, but not: {}", problems.join(", "))
                };
                Task::batch([self.notify(note), self.scroll_end()])
            }
            Message::AllowRun(choice) => {
                let Some(id) = self.current.clone() else { return Task::none() };
                let Some(mut run) = self.permission.get_mut(&id).and_then(VecDeque::pop_front) else {
                    return Task::none();
                };
                match choice {
                    Allow::Deny => {
                        for cmd in run.commands.drain(..) {
                            run.results.push(format!("RUN `{cmd}`: the human chose not to run this."));
                        }
                        let PendingRun { chat_id, message_id, key, raw, labels, results, .. } = run;
                        self.carry_on(&chat_id, &message_id, &key, raw, labels, results)
                    }
                    Allow::Once | Allow::Always => {
                        if choice == Allow::Always
                            && let Some(c) = self.chat_mut(&id)
                        {
                            for rule in run.commands.iter().filter_map(|cmd| project::allow_rule(cmd)) {
                                if !c.project.allowed.contains(&rule) {
                                    c.project.allowed.push(rule);
                                }
                            }
                            self.save_chat(&id);
                        }
                        let mut tasks = vec![self.run_commands(run)];
                        // Other waiting requests the new rule now covers run too.
                        let allowed = self.chats.iter().find(|c| c.id == id).map(|c| c.project.allowed.clone());
                        if let (Some(allowed), Some(queue)) = (allowed, self.permission.get_mut(&id)) {
                            let (ready, wait): (Vec<_>, Vec<_>) = queue
                                .drain(..)
                                .partition(|r| r.commands.iter().all(|c| project::is_allowed(&allowed, c)));
                            queue.extend(wait);
                            for r in ready {
                                tasks.push(self.run_commands(r));
                            }
                        }
                        Task::batch(tasks)
                    }
                }
            }
            Message::CommandOutput { chat_id, index, chunk } => {
                if let Some(entry) = self.terminal.get_mut(&chat_id).and_then(|log| log.get_mut(index))
                    && entry.running
                {
                    entry.output.push_str(&chunk);
                    if entry.output.len() > 24_000 {
                        let mut cut = entry.output.len() - 12_000;
                        while !entry.output.is_char_boundary(cut) {
                            cut += 1;
                        }
                        entry.output.drain(..cut);
                    }
                }
                Task::none()
            }
            Message::Played { mut run, outcomes } => {
                if self.playing.remove(&run.message_id).is_none() {
                    return Task::none(); // stopped meanwhile
                }
                for (label, result) in outcomes {
                    if result.starts_with("Script:") {
                        self.play_reports.entry(run.message_id.clone()).or_default().push(result.clone());
                    }
                    run.labels.push(label);
                    run.results.push(result);
                }
                let allowed = self.chats.iter().find(|c| c.id == run.chat_id).map(|c| c.project.allowed.clone()).unwrap_or_default();
                self.dispatch_run(run, &allowed)
            }
            Message::CommandsRan { mut run, outcomes } => {
                self.commands.remove(&run.message_id);
                if let Some(log) = self.terminal.get_mut(&run.chat_id) {
                    for (cmd, r) in &outcomes {
                        if let Some(entry) = log.iter_mut().rev().find(|e| e.running && &e.cmd == cmd) {
                            entry.running = false;
                            entry.code = r.code;
                            entry.output = r.output.clone();
                        }
                    }
                }
                // Stopped while the commands ran: the reply is gone.
                let alive = self
                    .chats
                    .iter()
                    .find(|c| c.id == run.chat_id)
                    .and_then(|c| c.messages.iter().find(|m| m.id == run.message_id))
                    .is_some_and(|m| m.pending);
                if !alive {
                    return Task::none();
                }
                if let Some((_, last)) = outcomes.last() {
                    self.last_failed.insert(run.message_id.clone(), last.code != Some(0));
                }
                for (cmd, r) in &outcomes {
                    run.labels.push(match r.code {
                        Some(0) => format!("Ran `{cmd}`"),
                        Some(c) => format!("Ran `{cmd}` (exit {c})"),
                        None => format!("Ran `{cmd}` (didn't finish)"),
                    });
                    run.results.push(project::run_report(cmd, r));
                }
                let PendingRun { chat_id, message_id, key, raw, labels, results, .. } = run;
                self.carry_on(&chat_id, &message_id, &key, raw, labels, results)
            }
            Message::Build => {
                let Some(id) = self.current.clone() else { return Task::none() };
                if self.is_busy(&id) {
                    return Task::none();
                }
                if let Some(c) = self.chat_mut(&id) {
                    c.project.question = None;
                }
                Task::batch([self.scroll_end(), self.build_or_test(&id)])
            }
            Message::CheckUpdates { manual } => {
                if matches!(self.updater, Updater::Downloading(_)) {
                    return Task::none();
                }
                self.updater = Updater::Checking;
                Task::perform(update::check(), move |result| Message::UpdateChecked { manual, result })
            }
            Message::UpdateChecked { manual, result } => {
                self.updater = match result {
                    Ok(Some(release)) => Updater::Available(release),
                    Ok(None) => Updater::UpToDate,
                    Err(e) if manual => Updater::Failed(e),
                    Err(_) => Updater::Idle,
                };
                Task::none()
            }
            Message::InstallUpdate => {
                let Updater::Available(release) = self.updater.clone() else { return Task::none() };
                if update::current_bundle().is_none() {
                    return self.notify("Updates install into Consortium.app. This copy isn't running from an app bundle.");
                }
                self.updater = Updater::Downloading(release.version.clone());
                Task::perform(update::download(release), Message::UpdateDownloaded)
            }
            Message::UpdateDownloaded(result) => {
                let installed = result.and_then(|new_app| {
                    let bundle = update::current_bundle().ok_or("Not running from Consortium.app")?;
                    update::install_and_relaunch(&new_app, &bundle)
                });
                match installed {
                    Ok(()) => {
                        // Finish anything in flight is not possible; save what we have.
                        for chat in &self.chats {
                            self.store.save_chat(chat);
                        }
                        self.store.save_settings(&self.settings);
                        iced::exit()
                    }
                    Err(e) => {
                        self.updater = Updater::Failed(e);
                        Task::none()
                    }
                }
            }
            Message::PanelTab(tab) => {
                self.panel_tab = tab;
                Task::none()
            }
            Message::RefreshFiles => {
                self.refresh_files();
                Task::none()
            }
            Message::OpenFile(rel) => {
                self.panel_tab = PanelTab::Files;
                self.diff_view = None;
                if let Some(folder) = &self.files_for {
                    self.preview = Some((rel.clone(), project::preview(folder, &rel)));
                }
                Task::none()
            }
            Message::OpenDiff { message_id, path } => {
                let Some(chat) = self.current_chat() else { return Task::none() };
                let Some(folder) = chat.project.folder.clone() else { return Task::none() };
                let change = chat
                    .messages
                    .iter()
                    .find(|m| m.id == message_id)
                    .and_then(|m| m.changes.iter().find(|c| c.path == path))
                    .cloned();
                match change {
                    Some(c) => {
                        let rows = project::change_diff(&folder, &c).map(|(rows, _)| rows);
                        self.diff_view = Some((path, rows));
                        self.preview = None;
                    }
                    // Older replies have no recorded versions: show the file.
                    None => return self.update(Message::OpenFile(path)),
                }
                self.panel_tab = PanelTab::Files;
                Task::none()
            }
            Message::CloseFile => {
                self.preview = None;
                self.diff_view = None;
                Task::none()
            }
            Message::SetMode(mode) => {
                let Some(id) = self.current.clone() else { return Task::none() };
                if let Some(c) = self.chat_mut(&id) {
                    c.mode = mode;
                }
                self.save_chat(&id);
                Task::none()
            }
            Message::Link(uri) => {
                let _ = open::that_detached(uri.as_str());
                Task::none()
            }
            Message::OpenImage(path) => {
                let _ = open::that_detached(&path);
                Task::none()
            }
            Message::Copy(text) => Task::batch([iced::clipboard::write(text), self.notify("Copied to clipboard")]),
            Message::Stream { message_id, event } => match event {
                StreamEvent::Delta(delta) => {
                    let is_current = self.running.get(&message_id).is_some_and(|(c, _)| self.current.as_ref() == Some(c));
                    let Some((_, message)) = self.find_message(&message_id) else { return Task::none() };
                    message.content.push_str(&delta);
                    let raw = message.content.clone();
                    if matches!(conductor::display_text(&raw), conductor::Shown::Text(_)) {
                        self.set_activity(&message_id, Activity::Writing);
                    }
                    if is_current {
                        self.update_rendered(&message_id, &raw);
                    }
                    Task::none()
                }
                StreamEvent::Usage(input, output) => {
                    // A reply with lookups streams several rounds; they add up.
                    if let Some((_, message)) = self.find_message(&message_id) {
                        let t = message.tokens.get_or_insert([0, 0]);
                        t[0] += input;
                        t[1] += output;
                    }
                    Task::none()
                }
                StreamEvent::Done => self.finish(&message_id, None),
                StreamEvent::Failed(e) => self.finish(&message_id, Some(e)),
            },
            Message::ImageDone { message_id, result } => match result {
                Ok(path) => {
                    if let Some((_, message)) = self.find_message(&message_id) {
                        message.images.push(path);
                    }
                    self.finish(&message_id, None)
                }
                Err(e) => self.finish(&message_id, Some(format!("Couldn't make the image: {e}"))),
            },
            Message::TitleDone { chat_id, title } => {
                self.titling.retain(|c| c != &chat_id);
                if let Some(title) = title
                    && let Some(chat) = self.chat_mut(&chat_id)
                {
                    chat.title = title;
                    self.save_chat(&chat_id);
                }
                Task::none()
            }

            Message::OpenPicker(target) => {
                let selected = match target {
                    PickerTarget::CurrentChat => self
                        .current_chat()
                        .map(|c| c.participants.iter().map(|p| p.key()).collect())
                        .unwrap_or_default(),
                    _ => self.settings.default_models.clone(),
                };
                self.picker =
                    Some(Picker {
                    target,
                    search: String::new(),
                    filter: PickerFilter::Featured,
                    selected,
                });
                let load = if self.models.is_empty() && self.models_loading.is_empty() {
                    self.load_models()
                } else {
                    Task::none()
                };
                Task::batch([load, operation::focus("picker-search")])
            }
            Message::PickerSearch(s) => {
                if let Some(p) = &mut self.picker {
                    p.search = s;
                }
                Task::none()
            }
            Message::PickerFilter(f) => {
                if let Some(p) = &mut self.picker {
                    p.filter = f;
                }
                Task::none()
            }
            Message::PickerToggle(id) => {
                if let Some(p) = &mut self.picker {
                    if let Some(i) = p.selected.iter().position(|s| s == &id) {
                        p.selected.remove(i);
                    } else {
                        p.selected.push(id);
                    }
                }
                Task::none()
            }
            Message::CycleEffort(key) => {
                let Some(id) = self.current.clone() else { return Task::none() };
                if let Some(p) = self.chat_mut(&id).and_then(|c| c.participants.iter_mut().find(|p| p.key() == key)) {
                    p.effort = p.effort.next();
                }
                self.save_chat(&id);
                Task::none()
            }
            Message::PickerClear => {
                if let Some(p) = &mut self.picker {
                    p.selected.clear();
                }
                Task::none()
            }
            Message::PickerCancel => {
                if self.onboarding.is_none() {
                    self.picker = None;
                }
                Task::none()
            }
            Message::PickerDone => {
                let Some(picker) = self.picker.take() else { return Task::none() };
                match picker.target {
                    PickerTarget::Onboarding => {
                        self.picker = Some(picker);
                        return self.update(Message::OnboardingFinish);
                    }
                    PickerTarget::Defaults => {
                        self.settings.default_models = picker.selected;
                        self.store.save_settings(&self.settings);
                    }
                    PickerTarget::CurrentChat => self.apply_participants(picker.selected),
                }
                Task::none()
            }

            Message::OpenSettings => {
                self.settings_open = true;
                self.key_check.clear();
                self.bio_editor = text_editor::Content::with_text(&self.settings.user_bio);
                Task::none()
            }
            Message::CloseSettings => {
                self.settings_open = false;
                self.show_keys = false;
                self.store.save_settings(&self.settings);
                self.load_models()
            }
            Message::SetName(name) => {
                self.settings.user_name = name;
                Task::none()
            }
            Message::SetKey(provider, key) => {
                let key: String = key.chars().filter(|c| !c.is_whitespace()).collect();
                if self.settings.key(provider) != key {
                    if provider == Provider::Together {
                        self.settings.together_access.clear();
                        self.settings.together_checked_at = 0;
                    }
                    let prefix = format!("{}:", provider.slug());
                    self.settings.hidden_models.retain(|k| !k.starts_with(&prefix));
                }
                *self.settings.key_mut(provider) = key;
                self.key_check.remove(&provider);
                self.models_errors.remove(&provider);
                Task::none()
            }
            Message::Bio(action) => {
                self.bio_editor.perform(action);
                self.settings.user_bio = self.bio_editor.text().trim_end().to_string();
                Task::none()
            }
            Message::ToggleShowKey => {
                self.show_keys = !self.show_keys;
                Task::none()
            }
            Message::ToggleTheme => {
                self.settings.dark = !self.settings.dark;
                self.store.save_settings(&self.settings);
                Task::none()
            }
            Message::CheckKey(provider) => {
                self.key_check.insert(provider, Ok("Checking…".into()));
                let key = self.settings.key(provider).to_string();
                Task::perform(api::list_models(provider, key), move |r| Message::KeyChecked(provider, r))
            }
            Message::KeyChecked(provider, result) => match result {
                Ok(models) => {
                    let chat = models.iter().filter(|m| m.kind == ModelKind::Chat).count();
                    let status = if provider == Provider::Together {
                        "Connected".to_string()
                    } else {
                        format!("Connected · {chat} chat models")
                    };
                    self.key_check.insert(provider, Ok(status));
                    self.models_errors.remove(&provider);
                    self.store.save_settings(&self.settings);
                    self.set_models(provider, models)
                }
                Err(e) => {
                    self.key_check.insert(provider, Err(e));
                    Task::none()
                }
            },

            Message::FileHovered => {
                self.drop_hover = self.onboarding.is_none();
                Task::none()
            }
            Message::FileHoverLeft => {
                self.drop_hover = false;
                Task::none()
            }
            Message::FileDropped(path) => {
                self.drop_hover = false;
                if self.onboarding.is_some() || self.current.is_none() {
                    return Task::none();
                }
                self.import(path)
            }
            Message::Escape => {
                if self.renaming.is_some() {
                    self.renaming = None;
                } else if self.picker.is_some() && self.onboarding.is_none() {
                    self.picker = None;
                } else if self.settings_open {
                    return self.update(Message::CloseSettings);
                }
                Task::none()
            }
            Message::Tick => {
                self.tick = self.tick.wrapping_add(1);
                Task::none()
            }
            Message::DismissToast => {
                self.toast = None;
                Task::none()
            }
        }
    }

    fn import(&self, path: PathBuf) -> Task<Message> {
        let dir = self.store.images_dir();
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || data::import_image(&dir, &path))
                    .await
                    .unwrap_or_else(|e| Err(e.to_string()))
            },
            Message::AttachmentReady,
        )
    }

    /// Starter picks: up to four frontier chat models from different
    /// families, plus one image model.
    fn recommended(&self) -> Vec<String> {
        let featured = self.featured();
        let mut picks: Vec<String> = Vec::new();
        let mut families = BTreeSet::new();
        for m in featured.iter().filter(|m| m.kind == ModelKind::Chat) {
            if picks.len() < 4 && families.insert(m.family.clone()) {
                picks.push(m.key());
            }
        }
        if picks.is_empty() {
            picks.extend(self.available().filter(|m| m.kind == ModelKind::Chat).take(3).map(|m| m.key()));
        }
        if let Some(img) = featured.iter().find(|m| m.kind == ModelKind::Image) {
            picks.push(img.key());
        }
        picks
    }

    /// Syncs chat participants with the catalog: fills in kinds and names,
    /// and drops models that can't run with the current keys.
    fn refresh_participants(&mut self) {
        let known: BTreeSet<String> = self.models.iter().map(|m| m.key()).collect();
        // Not `available()`: a model hidden only as a duplicate still works.
        let usable: BTreeSet<String> = self.models.iter().filter(|m| self.usable(m)).map(|m| m.key()).collect();
        let settled = |p: &data::Participant| {
            !self.models_loading.contains(&p.provider)
                && (p.provider != Provider::Together || !self.access_checking)
                && self.models.iter().any(|m| m.provider == p.provider)
        };
        let drop: BTreeSet<String> = self
            .chats
            .iter()
            .flat_map(|c| c.participants.iter())
            .filter(|p| settled(p) && !usable.contains(&p.key()))
            .map(|p| p.key())
            .collect();
        // Defaults that turned out not to work are replaced by featured picks.
        if !self.is_loading_models() && !self.models.is_empty() && self.onboarding.is_none() {
            let before = self.settings.default_models.len();
            let loaded: BTreeSet<Provider> = self.models.iter().map(|m| m.provider).collect();
            self.settings.default_models.retain(|k| {
                let (provider, _) = data::split_key(k);
                !loaded.contains(&provider) || usable.contains(k)
            });
            if self.settings.default_models.is_empty() {
                self.settings.default_models = self.recommended();
            }
            if self.settings.default_models.len() != before || before == 0 {
                self.store.save_settings(&self.settings);
            }
        }
        let fresh = self.default_participants();
        let models = &self.models;
        for chat in &mut self.chats {
            // Models that can't run leave every chat; past replies stay.
            let before = chat.participants.len();
            chat.participants.retain(|p| !drop.contains(&p.key()));
            if chat.participants.len() != before && !chat.messages.is_empty() {
                self.store.save_chat(chat);
            }
            if chat.messages.is_empty() {
                if chat.participants.is_empty() {
                    chat.participants = fresh.clone();
                }
            }
            for p in &mut chat.participants {
                if let Some(m) = models.iter().find(|m| m.provider == p.provider && m.id == p.model_id) {
                    p.kind = m.kind;
                    p.vision = m.vision;
                }
            }
            let before = chat.participants.len();
            one_per_brand(&mut chat.participants, models);
            if chat.participants.len() != before && !chat.messages.is_empty() {
                self.store.save_chat(chat);
            }
            if chat.participants.iter().all(|p| known.contains(&p.key())) {
                data::assign_names(&mut chat.participants, models);
            }
        }
    }

    fn apply_participants(&mut self, selected: Vec<String>) {
        let Some(id) = self.current.clone() else { return };
        let models = self.models.clone();
        let Some(chat) = self.chat_mut(&id) else { return };
        chat.participants.retain(|p| selected.contains(&p.key()));
        for key in selected {
            if chat.participants.iter().any(|p| p.key() == key) {
                continue;
            }
            let (provider, model_id) = data::split_key(&key);
            if let Some(m) = models.iter().find(|m| m.provider == provider && m.id == model_id) {
                let color = pick_color(&chat.participants, &m.family);
                chat.participants.push(data::participant_for(m, color));
            }
        }
        one_per_brand(&mut chat.participants, &models);
        data::assign_names(&mut chat.participants, &models);
        self.save_chat(&id);
    }

    // ---------- View & subscriptions ----------

    pub fn view(&self) -> Element<'_, Message> {
        views::root(self)
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let events = event::listen_with(|event, status, _window| match event {
            Event::Window(window::Event::FileHovered(_)) => Some(Message::FileHovered),
            Event::Window(window::Event::FilesHoveredLeft) => Some(Message::FileHoverLeft),
            Event::Window(window::Event::FileDropped(path)) => Some(Message::FileDropped(path)),
            Event::Keyboard(keyboard::Event::KeyPressed { key: keyboard::Key::Named(key::Named::Escape), .. }) => {
                Some(Message::Escape)
            }
            Event::Keyboard(keyboard::Event::KeyPressed { key: keyboard::Key::Character(c), modifiers, .. })
                if modifiers.command() && c.as_str() == "n" && status == event::Status::Ignored =>
            {
                Some(Message::NewChat)
            }
            _ => None,
        });
        if self.running.is_empty() {
            events
        } else {
            Subscription::batch([events, iced::time::every(Duration::from_millis(300)).map(|_| Message::Tick)])
        }
    }
}

/// A chat has at most one model per brand: the picker shows one per brand,
/// so a second would be a pill with no checkbox. Keeps the better one.
fn one_per_brand(participants: &mut Vec<data::Participant>, models: &[ModelInfo]) {
    let info = |p: &data::Participant| models.iter().find(|m| m.provider == p.provider && m.id == p.model_id);
    let family = |p: &data::Participant| info(p).map(|m| m.family.clone()).unwrap_or_else(|| data::simple_name(p.provider, &p.model_id, None).0);
    let score = |p: &data::Participant| {
        let m = info(p);
        (m.is_some(), p.enabled, !data::is_niche(&p.model_id), m.map_or(0.0, data::rank))
    };
    let mut keep: Vec<data::Participant> = Vec::new();
    for p in participants.drain(..) {
        let f = family(&p);
        match keep.iter().position(|k| family(k) == f) {
            Some(i) => {
                let (a, b) = (score(&p), score(&keep[i]));
                if (a.0, a.1, a.2).cmp(&(b.0, b.1, b.2)).then(a.3.total_cmp(&b.3)).is_gt() {
                    keep[i] = p;
                }
            }
            None => keep.push(p),
        }
    }
    *participants = keep;
}

/// The first line of a plan, short enough for the decision log.
fn summary(text: &str) -> String {
    let line = text
        .lines()
        .map(|l| l.trim().trim_start_matches(['#', '*', '-', ' ']).trim_end_matches('*').trim())
        .find(|l| l.len() > 3)
        .unwrap_or("");
    crate::views::truncate(line, 140)
}

/// The family's signature colour if it's free in this chat, else the next free one.
fn pick_color(participants: &[data::Participant], family: &str) -> usize {
    let used: Vec<usize> = participants.iter().map(|p| p.color).collect();
    match data::family_color(family) {
        Some(c) if !used.contains(&c) => c,
        _ => (0..crate::style::AVATARS.len()).find(|c| !used.contains(c)).unwrap_or(participants.len()),
    }
}

#[cfg(test)]
mod live {
    use super::*;

    /// cargo test live_models -- --ignored --nocapture
    #[tokio::test]
    #[ignore]
    async fn live_models() {
        let (mut app, _) = App::new();
        for p in app.settings.connected() {
            match api::list_models(p, app.settings.key(p).to_string()).await {
                Ok(list) => {
                    let _ = app.set_models(p, list);
                }
                Err(e) => println!("!! {}: {e}", p.label()),
            }
        }
        app.access_checking = false;
        println!("CONNECTED: {:?}", app.settings.connected().iter().map(|p| p.label()).collect::<Vec<_>>());
        println!("\nFEATURED:");
        for m in app.featured() {
            let caps: Vec<_> = data::capabilities(m).iter().map(|c| c.label()).collect();
            println!("  {:<26} {:<12} {}", m.full_name(), m.provider.label(), caps.join(", "));
        }
        let mut chat = BTreeSet::new();
        let mut img = BTreeSet::new();
        for m in app.available() {
            if m.kind == ModelKind::Image { img.insert(m.family.clone()); } else { chat.insert(m.family.clone()); }
        }
        println!("\nCHAT FAMILIES ({}): {}", chat.len(), chat.into_iter().collect::<Vec<_>>().join(", "));
        println!("IMAGE FAMILIES ({}): {}", img.len(), img.into_iter().collect::<Vec<_>>().join(", "));
        println!("\nDRAWS WITH:");
        for m in app.featured() {
            let a = app.artist_for(m.provider, &m.id).map(|a| format!("{} ({}, {})", a.full_name(), a.id, a.provider.label()));
            println!("  {:<10} -> {}", m.family, a.unwrap_or("-".into()));
        }
        println!("\nFINAL (one per family):");
        let mut best: BTreeMap<(bool, String), &ModelInfo> = BTreeMap::new();
        for m in app.available() {
            let k = (m.kind == ModelKind::Image, m.family.clone());
            let sc = |x: &ModelInfo| (!data::is_niche(&x.id), x.provider != Provider::Together);
            match best.get(&k) {
                Some(cur) if (sc(m), data::rank(m)) <= (sc(cur), data::rank(cur)) => {}
                _ => { best.insert(k, m); }
            }
        }
        for ((img, fam), m) in &best {
            let caps: Vec<_> = data::capabilities(m).iter().map(|c| c.label()).collect();
            println!("  {}|{fam}|{}|{}|{}|{}", if *img {"IMG"} else {"CHAT"}, m.variant, m.id, m.provider.label(), caps.join(", "));
        }
        let avail: Vec<_> = app.available().collect();
        println!("\nALL USABLE: {}", avail.len());
        let mut fams: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for m in &avail {
            let tag = if m.kind == ModelKind::Image { " [image]" } else { "" };
            fams.entry(format!("{} ({})", m.family, m.provider.label())).or_default().push(format!("{}{tag}", m.full_name()));
        }
        for (f, list) in fams {
            println!("  {f}: {}", list.join(" | "));
        }
    }
}

/// What the current request is about: files the team changed for it, and the
/// words of the request and everything said since (to spot files by name).
fn focus_of(chat: &Chat) -> (Vec<String>, String) {
    let since = chat.messages.iter().rposition(|m| matches!(m.author, Author::User)).unwrap_or(0);
    let mut changed: Vec<String> = Vec::new();
    let mut focus = String::new();
    for m in &chat.messages[since..] {
        if m.error {
            continue;
        }
        for f in &m.files {
            if !changed.contains(f) {
                changed.push(f.clone());
            }
        }
        if focus.len() < 40_000 {
            focus.push_str(&m.content);
            focus.push('\n');
        }
    }
    (changed, focus)
}

/// What an approved build would commit: the files the team wrote since the
/// human's last message, if the project is a git repository.
fn commit_offer(chat: &Chat) -> Option<CommitOffer> {
    let folder = chat.project.folder.as_ref()?;
    let since = chat.messages.iter().rposition(|m| matches!(m.author, Author::User))?;
    let request = chat.messages[since].content.lines().find(|l| !l.trim().is_empty())?.trim().to_string();
    let mut paths: Vec<String> = Vec::new();
    for m in &chat.messages[since..] {
        if matches!(m.stage, Some(Stage::Build | Stage::Fix | Stage::Tests)) && !m.error && !m.undone {
            for f in &m.files {
                if !paths.contains(f) {
                    paths.push(f.clone());
                }
            }
        }
    }
    if paths.is_empty() || !project::is_git_repo(folder) {
        return None;
    }
    let message = match &chat.project.commit_message {
        Some(subject) => subject.clone(),
        None if request.chars().count() > 72 => format!("{}…", request.chars().take(72).collect::<String>().trim_end()),
        None => request,
    };
    Some(CommitOffer { paths, message })
}

#[cfg(test)]
impl ChatMessage {
    fn with_author(mut self, author: Author) -> Self {
        self.author = author;
        self
    }
    fn with_content(mut self, content: &str) -> Self {
        self.content = content.into();
        self
    }
}

/// A message from the human, as sent mid-step.
fn user_note(text: String) -> ChatMessage {
    ChatMessage {
        id: data::new_id(),
        author: Author::User,
        content: text,
        images: Vec::new(),
        timestamp: data::now(),
        error: false,
        pending: false,
        stage: None,
        files: Vec::new(),
        looked: Vec::new(),
        earlier: Vec::new(),
        shot: None,
        changes: Vec::new(),
        undone: false, took_ms: None, tokens: None, cost: None,
    }
}

/// Whether a scrolled list is at (or within a few pixels of) its end.
fn at_bottom(offset: f32, content: f32, visible: f32) -> bool {
    content <= visible + 1.0 || offset >= content - visible - 24.0
}

#[cfg(test)]
mod following {
    use super::at_bottom;

    #[test]
    fn follows_only_at_the_bottom() {
        assert!(at_bottom(0.0, 300.0, 600.0), "short chats always follow");
        assert!(at_bottom(1400.0, 2000.0, 600.0));
        assert!(at_bottom(1390.0, 2000.0, 600.0), "a few pixels off still counts");
        assert!(!at_bottom(900.0, 2000.0, 600.0), "scrolled up to read");
    }
}

#[cfg(test)]
mod stopping {
    use super::*;

    #[test]
    fn stop_mid_build_saves_nothing_and_runs_nothing() {
        let data = std::env::temp_dir().join(format!("consortium-data-{}", data::new_id()));
        let folder = std::env::temp_dir().join(format!("consortium-stop-{}", data::new_id()));
        std::fs::create_dir_all(&folder).unwrap();
        // SAFETY: only this test reads the variable, before any thread uses the store.
        unsafe { std::env::set_var("CONSORTIUM_DATA_DIR", &data) };
        let (mut app, _) = App::new();
        let mut chat = Chat::new(Vec::new());
        chat.workspace = Workspace::Code;
        chat.project.folder = Some(folder.clone());
        let chat_id = chat.id.clone();
        let model = Author::Model { provider: data::Provider::OpenAI, model_id: "m".into(), name: "M".into(), color: 0 };
        let mut m = user_note(String::new()).with_author(model);
        m.stage = Some(Stage::Build);
        m.pending = true;
        // One file finished, one cut off mid-stream, and a command asked for.
        m.content = "Building it.\n\nFILE: index.html\n```html\n<p>new</p>\n```\n\nRUN: touch ran.txt\n\nFILE: app.js\n```js\nconst a =".into();
        let id = m.id.clone();
        chat.messages.push(m);
        app.chats.insert(0, chat);
        app.current = Some(chat_id.clone());
        app.running.insert(id.clone(), (chat_id.clone(), Task::<Message>::none().abortable().1));
        let _ = app.stop();
        assert!(!folder.join("index.html").exists(), "a finished file from a stopped reply was saved");
        assert!(!folder.join("ran.txt").exists());
        assert!(app.running.is_empty() && !app.is_busy(&chat_id) && !app.stopping);
        let m = &app.chats.iter().find(|c| c.id == chat_id).unwrap().messages[0];
        assert!(!m.pending && m.files.is_empty());
        assert!(m.content.contains("Stopped before saving") && m.content.contains("index.html, app.js"), "{}", m.content);
        let _ = std::fs::remove_dir_all(&folder);
        let _ = std::fs::remove_dir_all(&data);
    }
}

#[cfg(test)]
mod commit_offers {
    use super::*;

    #[test]
    fn offers_the_approved_builds_files() {
        let root = std::env::temp_dir().join(format!("consortium-offer-{}", data::new_id()));
        std::fs::create_dir_all(&root).unwrap();
        let mut chat = Chat::new(Vec::new());
        chat.workspace = Workspace::Code;
        chat.project.folder = Some(root.clone());
        let msg = |author, stage, files: Vec<&str>| ChatMessage { files: files.into_iter().map(String::from).collect(), stage, ..user_note(String::new()) }
            .with_author(author);
        let model = Author::Model { provider: data::Provider::OpenAI, model_id: "m".into(), name: "M".into(), color: 0 };
        chat.messages.push(msg(Author::User, None, vec![]).with_content("Old request"));
        chat.messages.push(msg(model.clone(), Some(Stage::Build), vec!["old.js"]));
        chat.messages.push(msg(Author::User, None, vec![]).with_content("Add a best score: remember the best result between visits, and show it under the board please"));
        chat.messages.push(msg(model.clone(), Some(Stage::Build), vec!["game.js", "ui.js"]));
        chat.messages.push(msg(model.clone(), Some(Stage::Fix), vec!["ui.js", "index.html"]));
        // Not a repo: no offer.
        assert!(commit_offer(&chat).is_none());
        std::process::Command::new("git").arg("-C").arg(&root).args(["init", "-q"]).status().unwrap();
        let offer = commit_offer(&chat).unwrap();
        assert_eq!(offer.paths, vec!["game.js", "ui.js", "index.html"]);
        assert!(offer.message.starts_with("Add a best score") && offer.message.ends_with('…') && offer.message.chars().count() <= 73);
        let _ = std::fs::remove_dir_all(&root);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn activity_labels() {
        let now = std::time::Instant::now();
        assert_eq!(Activity::Thinking.label(now), "Thinking");
        let earlier = now - std::time::Duration::from_secs(12);
        assert_eq!(Activity::Running("node --test".into()).label(earlier), "Running node --test · 12s");
        let long_ago = now - std::time::Duration::from_secs(135);
        assert_eq!(Activity::WaitingForOk.label(long_ago), "Waiting for your OK · 2m 15s");
        assert_eq!(Step::CodeReviewing.label(), "Reviewing the code");
    }
}
