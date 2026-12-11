//! Application state and update logic.

use crate::api::{self, StreamEvent};
use crate::conductor;
use crate::data::{
    self, Author, Chat, ChatMessage, ModelInfo, ModelKind, NEW_CHAT_TITLE, Provider, ReplyMode, Settings, Store,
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
    nudge: bool,
}

pub struct App {
    pub store: Store,
    pub settings: Settings,
    pub onboarding: Option<OnboardingStep>,

    pub chats: Vec<Chat>,
    pub current: Option<String>,

    /// Every chat/image model listed by the connected providers.
    pub models: Vec<ModelInfo>,
    pub models_loading: BTreeSet<Provider>,
    pub models_errors: BTreeMap<Provider, String>,
    pub access_checking: bool,
    /// Onboarding is waiting for catalogs to load.
    pub connecting: bool,

    pub composer: text_editor::Content,
    pub attachments: Vec<PathBuf>,
    pub rendered: HashMap<String, Rendered>,
    running: HashMap<String, (String, Handle)>, // message id -> (chat id, task)
    /// Replies that are images being drawn.
    pub painting: std::collections::HashSet<String>,
    queue: VecDeque<Turn>,
    titling: Vec<String>,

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
            attachments: Vec::new(),
            rendered: HashMap::new(),
            running: HashMap::new(),
            painting: Default::default(),
            queue: VecDeque::new(),
            titling: Vec::new(),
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
            Task::batch([app.load_models(), operation::focus(COMPOSER)])
        } else {
            Task::none()
        };
        (app, task)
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
        self.running.values().any(|(c, _)| c == chat_id) || self.queue.iter().any(|t| t.chat_id == chat_id)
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
        // Reuse an empty chat instead of piling them up.
        if let Some(empty) = self.chats.iter().find(|c| c.messages.is_empty()) {
            self.current = Some(empty.id.clone());
            self.render_current();
            return;
        }
        let participants = self.default_participants();
        let chat = Chat::new(participants);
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

    fn send(&mut self) -> Task<Message> {
        let Some(chat_id) = self.current.clone() else { return Task::none() };
        if self.is_busy(&chat_id) {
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

        let images = std::mem::take(&mut self.attachments);
        self.composer = text_editor::Content::new();
        let Some(chat) = self.chat_mut(&chat_id) else { return Task::none() };
        chat.messages.push(ChatMessage {
            id: data::new_id(),
            author: Author::User,
            content: text.clone(),
            images,
            timestamp: data::now(),
            error: false,
            pending: false,
        });
        let responders: Vec<(String, ModelKind)> = conductor::responders(chat, &text)
            .into_iter()
            .filter(|i| chat.participants[*i].kind == ModelKind::Chat)
            .map(|i| (chat.participants[i].key(), chat.participants[i].kind))
            .collect();
        let mode = chat.mode;
        self.touch(&chat_id);
        self.save_chat(&chat_id);

        let mut tasks = vec![operation::snap_to_end(MESSAGES_SCROLL)];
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
                    tasks.push(self.start_turn(&chat_id, &key, false));
                }
            }
            ReplyMode::Roundtable => {
                self.queue.extend(talkers.into_iter().map(|participant| Turn {
                    chat_id: chat_id.clone(),
                    participant,
                    nudge: false,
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
            nudge: true,
        }));
        Task::batch([self.next_turn(), operation::snap_to_end(MESSAGES_SCROLL)])
    }

    fn next_turn(&mut self) -> Task<Message> {
        while let Some(turn) = self.queue.pop_front() {
            if self.chats.iter().any(|c| c.id == turn.chat_id) {
                return self.start_turn(&turn.chat_id, &turn.participant, turn.nudge);
            }
        }
        Task::none()
    }

    fn placeholder(&mut self, chat_id: &str, key: &str) -> Option<String> {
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

    fn start_turn(&mut self, chat_id: &str, key: &str, nudge: bool) -> Task<Message> {
        let user_name = self.user_name();
        let Some(chat) = self.chats.iter().find(|c| c.id == chat_id) else { return Task::none() };
        let Some(me) = chat.participants.iter().find(|p| p.key() == key) else { return Task::none() };
        let mut request = conductor::build_request(chat, me, &user_name, &self.settings.user_bio, nudge);
        let (provider, model_id) = (me.provider, me.model_id.clone());
        request.max_tokens = self.model(key).and_then(|m| m.max_output).map(|t| t.min(16000));
        let api_key = self.key_for(provider);
        let Some(message_id) = self.placeholder(chat_id, key) else { return Task::none() };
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
        let Some(message_id) = self.placeholder(chat_id, key) else { return Task::none() };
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

    fn find_message(&mut self, message_id: &str) -> Option<(String, &mut ChatMessage)> {
        let (chat_id, _) = self.running.get(message_id)?;
        let chat_id = chat_id.clone();
        let chat = self.chats.iter_mut().find(|c| c.id == chat_id)?;
        let message = chat.messages.iter_mut().find(|m| m.id == message_id)?;
        Some((chat_id, message))
    }

    /// Finishes a reply: drops silent/empty ones, then starts the next queued turn.
    fn finish(&mut self, message_id: &str, error: Option<String>) -> Task<Message> {
        let was_painting = self.painting.remove(message_id);
        if let Some(e) = &error
            && api::is_access_error(e)
            && !was_painting
        {
            return self.drop_unavailable(message_id);
        }
        let Some((chat_id, message)) = self.find_message(message_id) else { return Task::none() };
        message.pending = false;
        let remove = match error {
            Some(e) => {
                message.error = true;
                message.content = e;
                false
            }
            None if message.images.is_empty() => {
                message.content = conductor::final_text(&message.content);
                conductor::is_silence(&message.content)
            }
            None => false,
        };
        let final_content = message.content.clone();
        self.running.remove(message_id);
        if remove {
            if let Some(chat) = self.chat_mut(&chat_id) {
                chat.messages.retain(|m| m.id != message_id);
            }
            self.rendered.remove(message_id);
        } else if self.current.as_deref() == Some(chat_id.as_str()) {
            self.rendered.remove(message_id);
            self.update_rendered(message_id, &final_content);
        }

        let next = self.next_turn();
        if self.is_busy(&chat_id) {
            return next;
        }
        self.save_chat(&chat_id);
        Task::batch([next, self.maybe_title(&chat_id)])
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
        let ids: Vec<String> =
            self.running.iter().filter(|(_, (c, _))| *c == chat_id).map(|(id, _)| id.clone()).collect();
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
        self.save_chat(&chat_id);
        Task::none()
    }

    // ---------- Update ----------

    pub fn update(&mut self, message: Message) -> Task<Message> {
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
            Message::SelectChat(id) => {
                if self.current.as_ref() != Some(&id) {
                    self.current = Some(id);
                    self.render_current();
                    self.attachments.clear();
                }
                Task::batch([operation::snap_to_end(MESSAGES_SCROLL), operation::focus(COMPOSER)])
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
                    self.current = self.chats.first().map(|c| c.id.clone());
                    if self.current.is_none() {
                        self.new_chat();
                    }
                    self.render_current();
                }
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
                    if is_current {
                        self.update_rendered(&message_id, &raw);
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
                if self.picker.is_some() && self.onboarding.is_none() {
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
