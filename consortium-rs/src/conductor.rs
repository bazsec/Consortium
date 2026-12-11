//! Turn-taking: who answers, what each model sees, and cleaning up replies.

use crate::api::{ChatRequest, Role, Turn};
use crate::data::{Author, Chat, Decision, Idea, IdeaStatus, ModelKind, Participant, Question, Stage, Verdict, Workspace};

pub const SILENCE: &str = "[SILENCE]";
pub const APPROVE: &str = "[APPROVE]";
pub const BLOCK: &str = "[BLOCK]";

/// What a model is asked to do on its turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cue {
    /// Answer the conversation normally.
    Reply,
    /// Keep a discussion going ("Discuss").
    Discuss,
    /// Code mode, driver: propose a plan before writing code.
    Plan,
    /// Code mode, reviewer: check the driver's latest plan.
    Critique,
    /// Code mode, driver: answer each review point.
    Respond,
    /// Code mode, driver: restate the plan after the human decided.
    Settle,
    /// Code mode, driver: write the code into the project folder.
    Build,
    /// Code mode, reviewer: check the code that was just written.
    ReviewCode,
    /// Code mode, driver: fix what the code review found.
    Fix,
    /// A reviewer takes the wheel for one fix, when the driver is stuck.
    Rescue,
    /// Code mode, reviewer: write acceptance tests from the agreed plan, before any code.
    Tests,
    /// Code mode, reviewer: find the cause of a reported bug before the driver plans.
    Diagnose,
}

impl Cue {
    pub fn stage(self) -> Option<Stage> {
        match self {
            Cue::Reply | Cue::Discuss => None,
            Cue::Plan => Some(Stage::Plan),
            Cue::Critique => Some(Stage::Critique),
            Cue::Respond => Some(Stage::Response),
            Cue::Settle => Some(Stage::Final),
            Cue::Build => Some(Stage::Build),
            Cue::ReviewCode => Some(Stage::CodeReview),
            Cue::Fix | Cue::Rescue => Some(Stage::Fix),
            Cue::Tests => Some(Stage::Tests),
            Cue::Diagnose => Some(Stage::Diagnosis),
        }
    }

    /// Turns whose replies carry whole files.
    pub fn writes_files(self) -> bool {
        matches!(self, Cue::Build | Cue::Fix | Cue::Rescue | Cue::Tests)
    }
}
const HISTORY_LIMIT: usize = 40;
/// Only the most recent images are re-sent, to keep requests small.
const IMAGE_HISTORY: usize = 4;

/// Which enabled participants should answer a user message. If the message
/// @mentions anyone, only they answer.
pub fn responders(chat: &Chat, text: &str) -> Vec<usize> {
    let enabled: Vec<usize> = chat
        .participants
        .iter()
        .enumerate()
        .filter(|(_, p)| p.enabled)
        .map(|(i, _)| i)
        .collect();
    let mentioned: Vec<usize> = enabled
        .iter()
        .copied()
        .filter(|&i| is_mentioned(text, &chat.participants[i]))
        .collect();
    if !mentioned.is_empty() {
        return mentioned;
    }
    let wants_image = wants_image(text);
    enabled
        .into_iter()
        .filter(|&i| chat.participants[i].kind == ModelKind::Chat || wants_image)
        .collect()
}

/// Does this message ask for a picture?
pub fn wants_image(text: &str) -> bool {
    const WORDS: &[&str] = &[
        "draw", "drawing", "paint", "painting", "sketch", "illustrate", "illustration", "image", "images",
        "picture", "pictures", "pic", "photo", "photos", "logo", "poster", "wallpaper", "artwork", "portrait",
    ];
    text.to_lowercase().split(|c: char| !c.is_alphanumeric()).any(|w| WORDS.contains(&w))
}

/// The prompt for an image model: the message minus @mentions.
pub fn image_prompt(text: &str) -> String {
    text.split_whitespace().filter(|w| !w.starts_with('@')).collect::<Vec<_>>().join(" ")
}

fn is_mentioned(text: &str, p: &Participant) -> bool {
    let text = text.to_lowercase();
    let full = p.name.to_lowercase();
    let compact = full.replace(' ', "");
    let first = full.split_whitespace().next().unwrap_or("").to_string();
    text.contains(&format!("@{full}"))
        || text.contains(&format!("@{compact}"))
        || (!first.is_empty() && text.split_whitespace().any(|w| {
            w.trim_matches(|c: char| !c.is_alphanumeric() && c != '@' && c != '.') == format!("@{first}")
        }))
}

fn code_system_prompt(chat: &Chat, me: &Participant, user_name: &str, user_bio: &str, files: &[String]) -> String {
    let driver = chat.driver().map(|d| d.name.clone()).unwrap_or_default();
    let reviewers: Vec<String> = chat.reviewers().iter().map(|p| p.name.clone()).collect();
    let role = if driver == me.name {
        format!(
            "You are the driver: you plan the work and write the code, which the app saves into the project \
             folder. {} review your plans and your code. Take their points seriously: adopt what's better, and \
             push back with a reason when you disagree.",
            if reviewers.is_empty() { "No one else".to_string() } else { reviewers.join(", ") }
        )
    } else {
        format!(
            "{driver} is the driver and plans and writes the code. You are a reviewer: your job is to catch \
             mistakes and suggest genuinely better approaches, not to agree politely. Be specific and brief. \
             If the moderator hands you the wheel, you write the code yourself for that turn, with FILE or EDIT \
             blocks, exactly as the driver would."
        )
    };
    let mut prompt = format!(
        "You are {me}, one of several AI models working together on a coding project in an app called Consortium. \
         The human is {user_name}, who has the final say.\n\n{role}\n\n\
         Messages from others are prefixed with their name in brackets, like [{user_name}]: or [Model — Plan]:. \
         Never put a name prefix on your own reply. Use Markdown.",
        me = me.name,
    );
    prompt.push_str(&stack_note());
    match &chat.project.folder {
        Some(folder) => {
            prompt.push_str(&format!("\n\nThe project folder is \"{}\".", crate::project::name(folder)));
            if files.is_empty() {
                prompt.push_str(" It is empty so far.");
            } else {
                let shown: Vec<&str> = files.iter().take(150).map(|s| s.as_str()).collect();
                prompt.push_str(&format!(" Its files:\n{}", shown.join("\n")));
                if files.len() > shown.len() {
                    prompt.push_str(&format!("\n… and {} more", files.len() - shown.len()));
                }
            }
        }
        None => prompt.push_str("\n\nNo project folder is chosen yet, so this is planning only."),
    }
    if chat.project.folder.is_some() {
        prompt.push_str(
            "\n\nYou can look things up in the project before answering. Put any of these on their own lines, \
             then stop; the app replies with the results and you carry on:\n\
             READ: path/to/file\n\
             SEARCH: text to find in every file\n\
             LIST: folder (or LIST: . for everything)\n\
             RUN: a shell command to run in the project folder (build, test, run a script or a linter); \
             commands run in zsh on macOS, so use python3, not python. For a multi-line script (a heredoc, \
             a Python snippet), put a bare `RUN:` line and then a ```sh code block holding the whole script. \
             Stay inside the project folder: for scratch files use $TMPDIR, a folder the app gives each command \
             and clears afterwards, never /tmp or other places on the Mac.\n\
             The human approves each command before it runs, and its output comes back to you. Use short, \
             non-interactive commands that finish on their own (no dev servers or watchers). Ask only for what \
             you need (at most 6 at a time). FILE and EDIT blocks in the same reply are saved before the \
             lookups run, so you can change code and then RUN a test to check it. These lines are your only \
             tools: you have no function calls, code runner or browser of your own, and nothing is looked up or \
             run unless the line itself is in your reply text. Saying you'll do it, or doing it in your head, does \
             nothing.",
        );
    }
    if let Some(folder) = &chat.project.folder
        && let Some(crate::project::RunTarget::Open(page)) = crate::project::detect_run(folder)
        && crate::project::headless_browser().is_some()
    {
        prompt.push_str(&format!(
            "\n\nThis project is a web page ({page}), and you can try it like a person would. Put `PLAY:` on its \
             own line followed by a ```js block; the app opens the page in a hidden browser, runs your script once \
             the page has loaded, and replies with what you logged, any page errors, and the page's text \
             afterwards. Helpers: click(selector or element), type(selector, text), key('ArrowUp', selector?), \
             wait(ms), text(selector), $(selector), $$(selector), log(...). Timers run fast, so wait() is cheap. \
             Use it to check behaviour that reading code can't settle: does the button work, does the score go \
             up, does an error show. Nothing it does is saved."
        ));
    }
    if !chat.project.decisions.is_empty() {
        prompt.push_str("\n\nDecisions made so far (stick to them unless the human changes them):");
        for d in chat.project.decisions.iter().rev().take(30).rev() {
            prompt.push_str(&format!("\n- {}: {}", d.verdict.label(), d.text));
        }
    }
    if !user_bio.trim().is_empty() {
        prompt.push_str(&format!("\n\nAbout {user_name}:\n{}", user_bio.trim()));
    }
    prompt
}

const FILE_FORMAT: &str = "The app saves your changes into the project folder. For a new file, or one you're \
mostly rewriting, write the whole file (no \"rest unchanged\" placeholders):\n\n\
FILE: path/from/project/root.ext\n\
```language\n\
the entire file\n\
```\n\n\
To change part of an existing file, use an edit instead. SEARCH must copy the current lines exactly \
(enough of them to be unique); several pairs can go in one block:\n\n\
EDIT: path/from/project/root.ext\n\
````\n\
<<<<<<< SEARCH\n\
the exact current lines\n\
=======\n\
the new lines\n\
>>>>>>> REPLACE\n\
````\n\n\
Prefer edits for small changes to big files. Use a fence of four backticks for a file that itself contains \
triple backticks. If an earlier edit was reported as not applied, redo it against the current file.";

/// How to choose a stack: what fits, not the web by default; games in Rust or Godot.
fn stack_note() -> String {
    let godot = match crate::project::godot_binary() {
        Some(bin) => format!(
            " Godot 4 is installed on this Mac. Check a Godot project with `RUN: {}` \
             (it loads the project and fails on script errors). Write scenes as .tscn text files and scripts as .gd files.",
            crate::project::godot_check(&bin)
        ),
        None => " Godot isn't installed on this Mac, so a Godot project can't be run or checked here; prefer Rust unless the human wants Godot.".into(),
    };
    format!(
        "\n\nChoosing a stack: pick what fits the request best, and say which and why in the plan; don't default \
         to a web page. For games, choose between Rust (macroquad for small 2D games, Bevy for bigger or 3D ones) and \
         Godot 4 with GDScript (scene-based games with physics, animation, menus or many levels), whichever fits. Use \
         HTML and JavaScript only when the human asks for something that runs in a browser.{godot} Rust projects \
         check with `RUN: cargo build` and `RUN: cargo test`. A macroquad game also supports a screenshot for the \
         reviewers: when the CONSORTIUM_SHOT environment variable is set, after drawing its 60th frame (before \
         `next_frame().await`) it calls `get_screen_data().export_png(&path)` with that path and exits."
    )
}

fn with_code(note: String, code: &str) -> String {
    if code.trim().is_empty() {
        format!("{note}\n\nThe project folder is empty so far.")
    } else {
        format!("{note}\n\nThe project's current files:\n\n{code}")
    }
}

/// How the driver should check its own work before it finishes.
/// Whether the human's request reports something broken, so a reviewer diagnoses it first.
pub fn reports_bug(request: &str) -> bool {
    let l = request.to_lowercase();
    [
        "fail", "broken", "a bug", "the bug", "bugs", "crash", "error", "exception",
        "doesn't work", "does not work", "isn't working", "not working", "wrong output", "regression",
        "traceback", "panic",
    ]
    .iter()
    .any(|w| l.contains(w))
}

/// The CAUSE lines of a diagnosis.
pub fn causes(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|l| {
            let l = l.trim().trim_start_matches(['*', '`', '-', ' ']);
            l.strip_prefix("CAUSE:").map(|c| c.trim_start_matches(['*', ' ']).trim().to_string())
        })
        .filter(|c| !c.is_empty())
        .collect()
}

/// For a change that must keep behaviour: the reviewer writes a COMPARE script, run on old and new.
fn compare_note(chat: &Chat) -> String {
    let request = chat.messages.iter().rev().find(|m| matches!(m.author, Author::User)).map(|m| m.content.as_str()).unwrap_or("");
    if !keeps_behaviour(request) || chat.project.folder.as_deref().is_none_or(|f| !f.join(".git").exists()) {
        return String::new();
    }
    " This change must keep behaviour, so prove it: add a line `COMPARE:` then a ```sh block, a script that \
     calls the changed code directly on many inputs, odd ones included, and prints one line per input and \
     result (not the test runner). The app runs it on the last commit and on the code now and shows you any \
     difference before your final verdict."
        .into()
}

/// What a reviewer hears with the result of its COMPARE scripts.
pub const COMPARE_NOTE: &str = "(App: your COMPARE scripts ran on the last commit and on the code now; a SAME line \
means identical output, DIFFERENT shows the lines that changed. A difference the request didn't ask for is a \
behaviour change to raise. Then give your whole review again as your final answer, with its verdict. Don't RUN \
them again.)";

/// For a bug report: the build adds a regression test per cause; the review checks there is one.
fn regression_note(chat: &Chat, review: bool) -> String {
    let request = chat.messages.iter().rev().find(|m| matches!(m.author, Author::User)).map(|m| m.content.as_str()).unwrap_or("");
    if !reports_bug(request) {
        return String::new();
    }
    if review {
        " This fixes a reported bug: each cause fixed needs a regression test that would have failed on the old \
         code; a missing or toothless one is a problem to raise."
            .into()
    } else {
        "\n\n(Moderator: this fixes a reported bug. Next to the fix, add a regression test for each cause, in the \
         project's own test style, that fails on the old code and passes with the fix. Say in one line which test \
         covers which cause.)"
            .into()
    }
}

/// For the driver's plan: the cause a reviewer found on its own, to agree or differ with.
fn diagnosis_note(chat: &Chat) -> String {
    let since = chat.messages.iter().rposition(|m| matches!(m.author, Author::User)).unwrap_or(0);
    let Some((by, found)) = chat.messages[since..].iter().find(|m| m.stage == Some(Stage::Diagnosis) && !m.error).and_then(|m| {
        let found = causes(&m.content);
        match &m.author {
            Author::Model { name, .. } if !found.is_empty() => Some((name.clone(), found)),
            _ => None,
        }
    }) else {
        return String::new();
    };
    format!(
        "\n\n(Moderator: {by} looked for the cause on its own, without seeing your plan: {}. Find the cause \
         yourself too, then start your plan with one line: `CAUSE AGREES` if you found the same, or `CAUSE \
         DIFFERS: <what you found and why theirs is wrong or incomplete>`.)",
        found.join("; ")
    )
}

/// The acceptance tests a reviewer wrote for this request, if any: who and which files.
pub fn acceptance_tests(chat: &Chat) -> Option<(String, Vec<String>)> {
    let since = chat.messages.iter().rposition(|m| matches!(m.author, Author::User)).unwrap_or(0);
    chat.messages[since..].iter().find(|m| m.stage == Some(Stage::Tests) && !m.error && !m.files.is_empty()).and_then(|m| match &m.author {
        Author::Model { name, .. } => Some((name.clone(), m.files.iter().filter(|f| !f.starts_with("notes/")).cloned().collect())),
        Author::User => None,
    })
}

/// For the build (and its review): the acceptance tests written first, which the code must pass.
fn tests_note(chat: &Chat, review: bool) -> String {
    let Some((by, files)) = acceptance_tests(chat) else { return String::new() };
    if review {
        format!(
            " {by} wrote acceptance tests before the build ({}). Check they pass, and that the build didn't \
             change them except where the builder said why; a weakened test is a problem to raise.",
            files.join(", ")
        )
    } else {
        format!(
            "\n\n(Moderator: {by} wrote acceptance tests from the plan before you build: {}. Your build must make \
             them pass; run them. Don't change them; if one is wrong, say why in one line and leave it for the \
             code review.)",
            files.join(", ")
        )
    }
}

fn verify_note(chat: &Chat) -> String {
    let check = chat.project.folder.as_deref().and_then(crate::project::detect_check);
    let how = match check {
        Some(cmd) => format!("RUN `{cmd}`"),
        None => "RUN the quickest real check this project has (its tests, a build, or a syntax check such as \
                 `node --check file.js` or `python3 -m py_compile file.py`), or skip this if there's nothing to run"
            .into(),
    };
    format!(
        " Then check your work: in the same reply, after the files, {how}. If it fails, fix the problem with \
         EDIT or FILE blocks and run it again, at most 3 tries. Say in one line whether the check passed."
    )
}

/// Most open ideas the driver is asked about at once.
const MAX_IDEAS_ASKED: usize = 3;

/// Ideas waiting on the driver, numbered as in `Project.ideas`.
fn pending_ideas(chat: &Chat, cue: Cue) -> Vec<(usize, &Idea)> {
    chat.project
        .ideas
        .iter()
        .enumerate()
        .filter(|(_, i)| i.status == IdeaStatus::Open || (cue == Cue::Plan && i.status == IdeaStatus::Later))
        .map(|(n, i)| (n + 1, i))
        .take(MAX_IDEAS_ASKED)
        .collect()
}

/// What the models are told about ideas at this cue, if anything.
fn ideas_note(chat: &Chat, cue: Cue) -> String {
    match cue {
        Cue::Critique | Cue::ReviewCode => {
            let known: Vec<String> = chat
                .project
                .ideas
                .iter()
                .filter(|i| i.status != IdeaStatus::Declined)
                .map(|i| format!("- {} ({})", i.text, i.by))
                .collect();
            let mut note = format!(
                "\n\nYou're also building this together, not just checking it. If you see one idea that would make \
                 the project clearly better for the person using it (a feature, a better approach, polish they'd \
                 notice), add it as the very last line: `IDEA: <one sentence>`. At most one, only if it's really \
                 worth it, and it's fine to have none. It can follow {APPROVE}. Ideas don't count as problems.",
            );
            if !known.is_empty() {
                note.push_str(&format!(
                    " Ideas already on the list (don't repeat them):\n{}",
                    known.join("\n")
                ));
            }
            note
        }
        Cue::Plan | Cue::Respond | Cue::Build | Cue::Fix => {
            let pending = pending_ideas(chat, cue);
            if pending.is_empty() {
                return String::new();
            }
            let list: Vec<String> = pending.iter().map(|(n, i)| format!("{n}. {} ({})", i.text, i.by)).collect();
            format!(
                "\n\nIdeas from the team, beyond the plan:\n{}\nYou decide. Take an idea now only if it fits this \
                 step and doesn't put the plan at risk; otherwise save it for later or turn it down. Say which on \
                 its own line, one per idea: `IDEA <n>: now`, `IDEA <n>: later - <why>` or `IDEA <n>: no - <why>`.",
                list.join("\n")
            )
        }
        _ => String::new(),
    }
}

/// A reviewer's reply without its `IDEA:` line, and the idea.
pub fn split_idea(text: &str) -> (String, Option<String>) {
    let mut idea = None;
    let mut kept = Vec::new();
    let mut fence = false;
    for line in text.lines() {
        let t = line.trim();
        if t.starts_with("```") {
            fence = !fence;
        }
        let bare = t.trim_start_matches(['-', '*', '>', ' ', '`']).trim_end_matches(['`', '*']);
        if !fence && bare.len() > 5 && bare[..5].eq_ignore_ascii_case("IDEA:") {
            let pitch = bare[5..].trim().trim_start_matches('*').trim();
            if !pitch.is_empty() {
                idea = Some(pitch.to_string());
                continue;
            }
        }
        kept.push(line);
    }
    (kept.join("\n").trim().to_string(), idea)
}

/// The driver's `IDEA <n>: now|later|no - why` lines: the reply without
/// them, and (idea number, status, reason).
pub fn idea_verdicts(text: &str) -> (String, Vec<(usize, IdeaStatus, String)>) {
    let mut out = Vec::new();
    let mut kept = Vec::new();
    for line in text.lines() {
        let bare = line.trim().trim_start_matches(['-', '*', '>', ' ', '`']).trim_end_matches(['`', '*']);
        let parsed = (|| {
            let rest = bare.get(..5).filter(|p| p.eq_ignore_ascii_case("IDEA ")).map(|_| &bare[5..])?;
            let (num, rest) = rest.split_once(':')?;
            let n: usize = num.trim().trim_start_matches('#').parse().ok()?;
            let rest = rest.trim().trim_start_matches('*').trim();
            let word: String = rest.chars().take_while(|c| c.is_alphabetic()).collect();
            let status = match word.to_lowercase().as_str() {
                "now" | "yes" | "take" | "taken" => IdeaStatus::Taken,
                "later" => IdeaStatus::Later,
                "no" | "decline" | "declined" => IdeaStatus::Declined,
                _ => return None,
            };
            let why = rest[word.len()..].trim_start_matches([' ', '-', '—', '–', ':', ',', '.']).trim().to_string();
            Some((n, status, why))
        })();
        match parsed {
            Some(v) => out.push(v),
            None => kept.push(line),
        }
    }
    (kept.join("\n").trim().to_string(), out)
}

/// Notes the human sent while a model was mid-reply, as the model sees them.
pub fn notes_text(notes: &[String]) -> String {
    let body = notes.iter().map(|n| format!("> {}", n.replace('\n', "\n> "))).collect::<Vec<_>>().join("\n\n");
    format!(
        "(The human sent this while you were working. It may change what you should do: take it into \
         account now.)\n\n{body}"
    )
}

/// Reviewers may ask the driver one question before deciding.
fn ask_note(chat: &Chat, me: &Participant, cue: Cue) -> String {
    let Some(driver) = chat.driver() else { return String::new() };
    if !matches!(cue, Cue::Critique | Cue::ReviewCode) || driver.key() == me.key() {
        return String::new();
    }
    format!(
        "\n\nIf something looks odd and you can't tell whether {d} meant it, don't guess: ask first. Put \
         `ASK: <one question>` on its own line and stop; {d}'s answer comes back to you, then you decide. One \
         question at most, and only when the answer would change your verdict.",
        d = driver.name
    )
}

/// A reviewer's focus, for plan and code reviews when there are several reviewers.
fn role_note(chat: &Chat, me: &Participant, cue: Cue) -> String {
    if !matches!(cue, Cue::Critique | Cue::ReviewCode) {
        return String::new();
    }
    let role = chat.role_of(&me.key());
    if role == crate::data::ReviewRole::AllRound {
        // A lone reviewer covers breaking it too.
        return if cue == Cue::ReviewCode && chat.project.folder.is_some() {
            "\n\nBefore deciding, also try to break it: run at least two edge cases the plan didn't mention \
             (boundary or impossible values, empty input, odd click orders) with RUN or PLAY, and report any that \
             misbehave with the exact input. A crash, traceback, panic or uncaught exception on bad input is \
             misbehaving, unless the request says it should crash."
                .to_string()
        } else {
            String::new()
        };
    }
    let others: Vec<String> = chat
        .reviewers()
        .iter()
        .filter(|p| p.key() != me.key())
        .map(|p| format!("{} ({})", p.name, chat.role_of(&p.key()).label()))
        .collect();
    format!(
        "\n\nYour focus as a reviewer is {}. {} cover the other angles, so go deep on yours rather than \
         repeating them, but still raise anything serious you happen to notice.",
        role.focus(),
        others.join(", ")
    )
}

fn cue_note(chat: &Chat, me: &Participant, cue: Cue, code: &str) -> Option<String> {
    let note = cue_text(chat, cue, code)?;
    let note = format!("{note}{}{}", role_note(chat, me, cue), ask_note(chat, me, cue));
    let notes = notes_note(chat, cue);
    let ideas = ideas_note(chat, cue);
    // Writing turns end on the instruction itself, not on the code or test output above it.
    let last = if cue.writes_files() {
        "\n\n(Moderator, once more: your reply must contain the change itself as FILE or EDIT blocks. \
         A description alone saves nothing.)"
    } else {
        ""
    };
    Some(format!("{notes}{note}{ideas}{last}"))
}

/// The team's notes (notes/*.md) and how to keep them, at each Code mode cue.
fn notes_note(chat: &Chat, cue: Cue) -> String {
    use crate::project::NOTES_DIR;
    if chat.workspace != Workspace::Code || matches!(cue, Cue::Reply | Cue::Discuss | Cue::Settle) {
        return String::new();
    }
    let Some(folder) = chat.project.folder.as_deref() else { return String::new() };
    let notes = crate::project::read_notes(folder);
    let today = chrono::Local::now().format("%Y-%m-%d");
    let shown = if notes.is_empty() {
        format!("(The project has no notes yet in {NOTES_DIR}/.)\n\n")
    } else {
        format!(
            "The team's notes, your shared memory for this project. Read them before you start; they \
             outrank anything older in the chat:\n\n{notes}"
        )
    };
    let keep = match cue {
        Cue::Build | Cue::Fix | Cue::Rescue => format!(
            "\n\nKeep the notes up to date in this same reply, with FILE or EDIT blocks like any file:\n\
             - {NOTES_DIR}/PLAN.md: the agreed plan as a checklist of milestones (`- [ ]` / `- [x]`). Create it on the \
             first build, tick off what's done, and change it only when the team has agreed a change.\n\
             - {NOTES_DIR}/PROGRESS.md: add a short entry at the end: `## {today}`, what this step built or fixed, \
             whether the check passed, and what's next. Never rewrite older entries.\n\
             - {NOTES_DIR}/PROJECT.md: how to run and test the project, its layout, and conventions to follow. \
             Create it on the first build; update it when any of that changes.\n\
             {NOTES_DIR}/DECISIONS.md and {NOTES_DIR}/IDEAS.md are kept by the app; don't write them.{small}",
            small = if chat.project.quick {
                " This is a small change: just add the PROGRESS entry (and create PROJECT.md if it's missing); \
                 leave the other notes alone unless they're now wrong."
            } else {
                ""
            },
        ),
        Cue::Critique | Cue::ReviewCode => format!(
            "\n\nCheck the work against {NOTES_DIR}/PLAN.md and the decisions. If the notes are wrong, missing \
             something important, or out of date with the code, that's a problem worth raising."
        ),
        _ => String::new(),
    };
    format!("{shown}{keep}\n\n")
}

fn cue_text(chat: &Chat, cue: Cue, code: &str) -> Option<String> {
    let driver = chat.driver().map(|d| d.name.clone()).unwrap_or_else(|| "the driver".into());
    Some(match cue {
        Cue::Reply => return None,
        Cue::Discuss => format!(
            "(Moderator: keep the discussion going. Respond to the other participants' latest points, \
             or reply {SILENCE} if you have nothing to add.)"
        ),
        Cue::Diagnose => with_code(
            format!(
                "(Moderator: the human reports something broken. Before {driver} plans a fix, find the cause on \
                 your own: READ the files involved and RUN the failing command if there is one. Don't fix \
                 anything and don't write files. Answer only with one line per separate cause, `CAUSE: <the file, \
                 the function or line, and what's wrong>`, or `CAUSE: unknown — <what you'd need>` if you can't \
                 tell. Nothing else.)"
            ),
            code,
        ),
        Cue::Plan => with_code(
            "(Moderator: you're the driver. Before writing any code, propose a short plan for the human's \
             latest request: the approach, the key choices and why, and the files you'd create or change. \
             Base it on the code as it is: name the real functions and files involved, and if a file that \
             matters isn't shown below, READ it first. Start with one line, `SIZE: small` or `SIZE: large`. \
             Small means a change of a few lines in one or two files with no real design choices (a bug fix, \
             a tweak); small changes skip the plan review and go straight to building, so keep that plan to \
             a few sentences. Anything else is large. If the request could reasonably be read two ways that \
             would change what you build (the wording and an example disagree, or something important is left \
             open), add one line per real choice: `ASSUMING: <your reading> (not <the other reading>)`. Skip it \
             for things any sensible reading agrees on. Under 250 words. Don't write the code yet: the others \
             will review the plan first.)"
                .to_string()
                + &diagnosis_note(chat),
            code,
        ),
        Cue::Critique => with_code(
            format!(
                "(Moderator: review {driver}'s latest plan, on your own, against the code as it is. If you would \
                 sign off on it as it is, reply with exactly {APPROVE} and nothing else. Otherwise list only \
                 concrete, numbered points: what to change, why, and what you'd do instead. No praise, no style \
                 nits, at most 4 points. If the plan has ASSUMING lines, check each against the human's words: if you \
                 would read the request differently, make that a point starting `Reads differently:`, with your \
                 reading.)"
            ),
            code,
        ),
        Cue::Respond => "(Moderator: answer each reviewer's points: adopt it, or keep your approach and say why \
             in one sentence. Then give the updated plan briefly. Finish with this block, leaving out lines \
             that don't apply:\n\
             DECISIONS:\n\
             - ADOPTED: <the change> | <who suggested it>\n\
             - KEPT: <your approach, over their suggestion> | <who suggested the alternative> | <why>\n\
             QUESTION: <a trade-off you and a reviewer still disagree on> | <option A> (<who wants it>) | <option B> (<who wants it>)\n\
             Only add a QUESTION when the disagreement really matters and the human should decide; at most one. \
             A reviewer who `Reads differently` the human's request is such a case: what the human meant is theirs \
             to say, so unless you now agree on one reading, make it the QUESTION (your reading against theirs).)"
            .into(),
        Cue::Settle => "(Moderator: the human has decided. Restate the final plan in a few short bullet points, \
             reflecting every decision so far. No code yet.)"
            .into(),
        Cue::Build => with_code(
            format!(
                "(Moderator: the plan is agreed, so now build it. Start with two or three sentences on what this \
                 step builds. {FILE_FORMAT} If the whole plan is too big for one reply, build the next milestone \
                 that runs on its own and keep the reply under about 1,500 lines of code; the human can ask you \
                 to keep going.{verify} After the files, say in one line how the human can run it (plain words, not a RUN: line), then a line \
                 `COMMIT: <a git commit subject for this change: imperative, under 60 characters>`, then end with one line: \
                 `NEXT: <what's left to build>`, or `NEXT: nothing` once the plan is complete.){tests}",
                tests = tests_note(chat, false) + &regression_note(chat, false),
                verify = verify_note(chat),
            ),
            code,
        ),
        Cue::Tests => with_code(
            format!(
                "(Moderator: before {driver} writes any code, you write the acceptance tests for the agreed plan. \
                 Only tests, no program code: black-box tests that run the program or call its public interface \
                 the way the plan describes, in the stack the plan names and the project's usual test place \
                 (for example tests/*.rs that run the binary, tests/test_*.py, npm test files, or a Godot test \
                 script). Test each thing the plan promises, including the edge cases it names, and nothing it \
                 doesn't. The tests will fail until {driver} builds it; that's expected, so don't run them now. \
                 {FILE_FORMAT} Then one short line per test saying what it checks.)"
            ),
            code,
        ),
        Cue::ReviewCode => with_code(
            format!(
                "(Moderator: {driver} just wrote the code below. Review it on your own, against the agreed plan.{quick} \
                 Check it would really run: missing files, wrong paths or imports, undefined names, logic bugs, \
                 and anything the plan needs that's missing. Hold new code to the project's own conventions: \
                 errors, messages and exit codes handled the way the neighbouring code handles them (a crash or \
                 traceback where the code next to it prints a message is a problem). If command results are included, a failing check is \
                 a problem to raise; you may also READ files or RUN a check yourself.{tests}{promises} Then answer one of three \
                 ways. If it's good as it is, reply with {APPROVE}{approve_alone}. If it has problems \
                 worth fixing, list at most 4 numbered problems, each naming the file and what to change. If it \
                 must not be kept as it is (it doesn't run, it breaks what worked, it does something unsafe, or it \
                 ignores the plan), start your reply with {BLOCK}, then the numbered reasons. Block only for \
                 serious problems. No praise, no style nits. For a bug you can show by running something, prove \
                 it: under that problem put a line `PROOF:` then a ```sh block, a short script that fails (exits \
                 non-zero) now and passes once it's fixed, with scratch files in $TMPDIR. One PROOF per bug, \
                 testing only that bug and only what was asked for, never a whole expected output. RUN it yourself first \
                 to be sure it fails. After the fix the app runs every PROOF, and {driver} must make them pass. And if something surprising has no reason given \
                 (an unexplained change, an odd choice) and its answer would change your verdict, don't guess and \
                 don't tell {driver} to \"verify\" it: your whole reply can be one line, `ASK: <question>`, and \
                 {driver}'s answer comes back to you before you decide.)",
                tests = tests_note(chat, true) + &regression_note(chat, true) + &compare_note(chat),
                promises = if chat.project.quick {
                    ""
                } else {
                    " First, hold it to the plan's promises: one short line per thing the plan said it would \
                     do or test (at most 8), each `✓ <promise>` if the code really does it, or `✗ <promise> — \
                     what's missing`. Each ✗ counts as a problem to fix."
                },
                approve_alone = if chat.project.quick { " and nothing else" } else { " after the ✓ lines, and nothing else" },
                quick = if chat.project.quick {
                    " This was sized as a small change and skipped the plan review, so check the change itself \
                     closely but keep your reply brief."
                } else {
                    ""
                },
            ),
            code,
        ),
        Cue::Rescue => with_code(
            format!(
                "(Moderator: {driver} couldn't get the project's check passing; the latest command results are \
                 below. For this one turn you take the wheel and write the code: you're a fresh pair of eyes. \
                 Find the real cause (READ files if you need to), fix it with EDIT or FILE blocks, and don't \
                 rewrite what works. Start with one or two sentences on what was wrong. {FILE_FORMAT}{verify} \
                 {driver} will review your fix.)",
                verify = verify_note(chat),
            ),
            code,
        ),
        Cue::Fix => with_code(
            format!(
                "(Moderator: fix what the code reviewers found. For each point, one line: fixed, or not and why. \
                 Then write the files you change. {FILE_FORMAT}{verify} A reviewer's PROOF script must pass after \
                 your fix; the app runs each one when you finish. End with the `COMMIT:` and `NEXT:` lines as before.)",
                verify = verify_note(chat),
            ),
            code,
        ),
    })
}

fn system_prompt(chat: &Chat, me: &Participant, user_name: &str, user_bio: &str) -> String {
    let others: Vec<&str> = chat
        .participants
        .iter()
        .filter(|p| p.enabled && p.key() != me.key())
        .map(|p| p.name.as_str())
        .collect();
    let mut prompt = format!(
        "You are {me}, one of several AI models in a group chat called Consortium. \
         The human is {user}.",
        me = me.name,
        user = user_name,
    );
    if others.is_empty() {
        prompt.push_str(" Right now you are the only model in the chat.");
    } else {
        prompt.push_str(&format!(" The other models in the chat are: {}.", others.join(", ")));
    }
    prompt.push_str(&format!(
        "\n\nHow this chat works:\n\
         - Messages from others are prefixed with their name in brackets, like [{user_name}]: or [Model]:. \
           Never put a name prefix on your own reply.\n\
         - Answer in your own voice. Build on, question, or politely disagree with the other models \
           instead of repeating what they already said.\n\
         - If a message is addressed to a different participant (for example \"@Name\"), \
           or you have nothing useful to add, reply with exactly {SILENCE}\n\
         - Use Markdown when it helps. Keep replies conversational and appropriately concise."
    ));
    if !user_bio.trim().is_empty() {
        prompt.push_str(&format!("\n\nAbout {user_name}:\n{}", user_bio.trim()));
    }
    prompt
}

/// Builds the request for one participant. When `nudge` is set the model is
/// asked to keep the discussion going.
pub fn build_request(
    chat: &Chat,
    me: &Participant,
    user_name: &str,
    user_bio: &str,
    cue: Cue,
    files: &[String],
    code: &str,
) -> ChatRequest {
    let code_mode = chat.workspace == Workspace::Code;
    let history: Vec<_> = chat.messages.iter().filter(|m| !m.pending && !m.error).collect();
    let history = &history[history.len().saturating_sub(HISTORY_LIMIT)..];
    let image_cutoff = history.len().saturating_sub(IMAGE_HISTORY);

    // Consecutive turns with the same role are merged: many models require
    // alternating user/assistant turns.
    let mut turns: Vec<Turn> = Vec::new();
    for (i, m) in history.iter().enumerate() {
        let (role, text) = match &m.author {
            Author::User => (Role::User, format!("[{user_name}]: {}", m.content)),
            Author::Model { name, .. } if m.stage == Some(Stage::Approve) => {
                let note = if m.content.is_empty() { String::new() } else { format!(" {}", m.content) };
                (Role::User, format!("[{name}]: (approves the plan){note}"))
            }
            Author::Model { provider, model_id, .. } if *provider == me.provider && *model_id == me.model_id => {
                let text = if m.content.is_empty() && !m.images.is_empty() {
                    "(I made an image for this.)".to_string()
                } else if !m.files.is_empty() {
                    format!("{}\n(Wrote: {})", m.content, m.files.join(", "))
                } else {
                    m.content.clone()
                };
                (Role::Assistant, text)
            }
            Author::Model { name, .. } if !m.images.is_empty() => {
                (Role::User, format!("[{name}]: (shared a generated image)"))
            }
            Author::Model { name, .. } => match m.stage {
                Some(stage) if code_mode && !m.files.is_empty() => (
                    Role::User,
                    format!("[{name} — {}]: {}\n(Wrote: {})", stage.label(), m.content, m.files.join(", ")),
                ),
                Some(stage) if code_mode => (Role::User, format!("[{name} — {}]: {}", stage.label(), m.content)),
                _ => (Role::User, format!("[{name}]: {}", m.content)),
            },
        };
        let images: Vec<_> = if me.vision && i >= image_cutoff { m.images.clone() } else { Vec::new() };
        let text = if !m.images.is_empty() && images.is_empty() && matches!(m.author, Author::User) {
            format!("{text}\n(an image was attached)")
        } else {
            text
        };
        match turns.last_mut() {
            Some(last) if last.role == role => {
                last.text.push_str("\n\n");
                last.text.push_str(&text);
                last.images.extend(images);
            }
            _ => turns.push(Turn { role, text, images }),
        }
    }

    let note = cue_note(chat, me, cue, code).or_else(|| {
        turns.last().is_none_or(|t| t.role == Role::Assistant).then(|| cue_note(chat, me, Cue::Discuss, code)).flatten()
    });
    if let Some(note) = note {
        match turns.last_mut() {
            Some(last) if last.role == Role::User => {
                last.text.push_str("\n\n");
                last.text.push_str(&note);
            }
            _ => turns.push(Turn { role: Role::User, text: note, images: Vec::new() }),
        }
    }

    ChatRequest {
        system: if code_mode {
            code_system_prompt(chat, me, user_name, user_bio, files)
        } else {
            system_prompt(chat, me, user_name, user_bio)
        },
        turns,
        max_tokens: None,
        effort: crate::data::supports_effort(me.provider, me.kind, &me.model_id).then_some(me.effort),
    }
}

/// What to show for a reply that may still be streaming.
pub enum Shown<'a> {
    /// Nothing displayable yet (empty, thinking, or possibly a name prefix).
    Waiting { thinking: bool },
    Text(std::borrow::Cow<'a, str>),
}

/// Where the driver's machine-readable DECISIONS/QUESTION block starts.
fn trailer_start(text: &str) -> Option<usize> {
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        let t = line.trim().trim_start_matches(['*', '#', '-', ' ', '`']).to_uppercase();
        if t.starts_with("DECISIONS:") || t.starts_with("QUESTION:") {
            return Some(offset);
        }
        offset += line.len();
    }
    None
}

/// Splits the driver's answer into the prose to show, the decisions it
/// made, and a question for the human, if any.
pub fn parse_response(raw: &str, now: i64) -> (String, Vec<Decision>, Option<Question>) {
    let Some(start) = trailer_start(raw) else { return (raw.trim().to_string(), Vec::new(), None) };
    let (prose, block) = raw.split_at(start);
    let mut decisions = Vec::new();
    let mut question = None;
    for line in block.lines() {
        let t = line.trim().trim_start_matches(['*', '-', ' ', '`']).trim_end_matches(['*', '`']);
        let upper = t.to_uppercase();
        let field = |prefix: &str| t[prefix.len()..].trim().trim_start_matches('*').trim().to_string();
        if upper.starts_with("ADOPTED:") || upper.starts_with("KEPT:") {
            let adopted = upper.starts_with("ADOPTED:");
            let rest = field(if adopted { "ADOPTED:" } else { "KEPT:" });
            let parts: Vec<&str> = rest.split('|').map(str::trim).collect();
            if parts.first().is_none_or(|p| p.is_empty()) {
                continue;
            }
            decisions.push(Decision {
                verdict: if adopted { Verdict::Adopted } else { Verdict::Kept },
                text: parts[0].to_string(),
                by: parts.get(1).map(|s| s.to_string()).unwrap_or_default(),
                why: parts.get(2..).map(|r| r.join(" | ")).unwrap_or_default(),
                at: now,
                source: String::new(),
            });
        } else if upper.starts_with("QUESTION:") {
            let rest = field("QUESTION:");
            let parts: Vec<&str> = rest.split('|').map(str::trim).filter(|p| !p.is_empty()).collect();
            if parts.len() >= 3 {
                let options = parts[1..]
                    .iter()
                    .map(|o| match (o.rfind('('), o.ends_with(')')) {
                        (Some(i), true) => (o[..i].trim().to_string(), o[i + 1..o.len() - 1].trim().to_string()),
                        _ => (o.to_string(), String::new()),
                    })
                    .collect();
                question = Some(Question { text: parts[0].to_string(), options });
            }
        }
    }
    (prose.trim().to_string(), decisions, question)
}

/// The driver's plan without its `SIZE:` line, and whether it said small.
/// The driver's `COMMIT: <subject>` line, taken out of its reply.
pub fn commit_line(text: &str) -> (String, Option<String>) {
    let mut subject = None;
    let mut kept = Vec::new();
    for line in text.lines() {
        let bare = line.trim().trim_start_matches(['-', '*', '>', ' ', '`']).trim_end_matches(['`', '*']);
        let bare = bare.replacen(":**", ":", 1);
        if subject.is_none()
            && let Some(rest) = bare.strip_prefix("COMMIT:")
        {
            let s = rest.trim().trim_matches(['`', '"', '*', ' ']).trim_end_matches('.').to_string();
            if !s.is_empty() {
                subject = Some(s.chars().take(72).collect());
                continue;
            }
        }
        kept.push(line);
    }
    (kept.join("\n").trim_end().to_string(), subject)
}

pub fn plan_size(text: &str) -> (String, Option<bool>) {
    let mut size = None;
    let mut kept = Vec::new();
    for line in text.lines() {
        let bare = line.trim().trim_start_matches(['-', '*', '>', '#', ' ', '`']).trim_end_matches(['`', '*', '.']);
        if size.is_none() && bare.len() > 5 && bare[..5].eq_ignore_ascii_case("SIZE:") {
            let word = bare[5..].trim().trim_matches(['*', '`', ' ']).to_lowercase();
            if word.starts_with("small") {
                size = Some(true);
                continue;
            }
            if word.starts_with("large") {
                size = Some(false);
                continue;
            }
        }
        kept.push(line);
    }
    (kept.join("\n").trim().to_string(), size)
}

/// A reviewer's reply that blocks the code: Some(the reasons) or None.
pub fn blocking(text: &str) -> Option<String> {
    let t = text.trim().trim_start_matches(['*', '#', ' ']);
    if let Some(rest) = t.strip_prefix(BLOCK) {
        return Some(rest.trim_start_matches([':', '*', ' ']).trim().to_string());
    }
    // After the plan checklist: the block starts a line of its own further down.
    let lines: Vec<&str> = t.lines().collect();
    let at = lines.iter().position(|l| l.trim().trim_start_matches(['*', '#', ' ']).starts_with(BLOCK))?;
    if !lines[..at].iter().all(|l| l.trim().is_empty() || !promises(l).is_empty()) {
        return None; // the word mentioned in passing, not a verdict
    }
    let reasons = lines[at].trim().trim_start_matches(['*', '#', ' '])[BLOCK.len()..].trim_start_matches([':', '*', ' ']);
    let after = lines[at + 1..].join("\n");
    let missing: Vec<String> =
        promises(&lines[..at].join("\n")).into_iter().filter(|(kept, _)| !kept).map(|(_, p)| format!("✗ {p}")).collect();
    Some([missing.join("\n"), reasons.to_string(), after].iter().map(|s| s.trim()).filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n\n"))
}

/// A reviewer's reply that signs off on the plan: Some(any note) or None.
pub fn approval(text: &str) -> Option<String> {
    let t = text.trim();
    // A promise ticked off as missing is a problem, whatever the reply ends with.
    if promises(t).iter().any(|(kept, _)| !kept) {
        return None;
    }
    let rest = t.strip_prefix(APPROVE).or_else(|| t.strip_suffix(APPROVE))?;
    Some(rest.trim().to_string())
}

/// The driver's side request to answer a reviewer's question, mid-review.
pub fn answer_request(
    chat: &Chat,
    driver: &Participant,
    asker: &str,
    question: &str,
    user_name: &str,
    user_bio: &str,
    files: &[String],
    code: &str,
) -> ChatRequest {
    let mut req = build_request(chat, driver, user_name, user_bio, Cue::Reply, files, code);
    let ask = format!(
        "(Moderator: {asker} is reviewing your work and asks you: \"{question}\" Answer in one to three plain \
         sentences: why you did it that way, or admit it's a mistake if it is. No code blocks, no files, no \
         lookups.)"
    );
    match req.turns.last_mut() {
        Some(last) if last.role == Role::User => {
            last.text.push_str("\n\n");
            last.text.push_str(&ask);
        }
        _ => req.turns.push(Turn { role: Role::User, text: ask, images: Vec::new() }),
    }
    req.max_tokens = Some(2000);
    req
}

/// The scripts a review gave as `PROOF:` + a fenced block: each fails until its bug is fixed.
pub fn proofs(text: &str) -> Vec<String> {
    scripts_after(text, "PROOF:")
}

/// The scripts a review gave as `COMPARE:` + a fenced block: run on the old and the new code.
pub fn compares(text: &str) -> Vec<String> {
    scripts_after(text, "COMPARE:")
}

/// Whether the request asks for a change that keeps behaviour (a refactor).
pub fn keeps_behaviour(request: &str) -> bool {
    let l = request.to_lowercase().replace(['\u{2019}', '\''], "");
    [
        "behaviour must not change", "behavior must not change", "without changing behaviour",
        "without changing behavior", "keep the behaviour", "keep the behavior", "same behaviour",
        "same behavior", "refactor", "pull it into", "pull them into", "deduplicate", "clean up the code",
    ]
    .iter()
    .any(|w| l.contains(w))
}

/// One command that runs `script` on the last commit (unpacked into the command's scratch folder)
/// and on the project as it is now, and prints whether the outputs match or how they differ.
pub fn compare_command(script: &str) -> String {
    format!(
        "old=\"$TMPDIR/old\"; mkdir -p \"$old\" && git archive HEAD | tar -x -C \"$old\" || {{ echo 'COMPARE needs a git \
         repository with a commit to compare against.'; exit 2; }}\n\
         (cd \"$old\" && {{ {script}\n}}) > \"$TMPDIR/old.out\" 2>&1\n\
         ({{ {script}\n}}) > \"$TMPDIR/new.out\" 2>&1\n\
         if diff -u \"$TMPDIR/old.out\" \"$TMPDIR/new.out\" > \"$TMPDIR/diff.out\"; then\n\
         echo \"SAME: old and new code print the same $(wc -l < \"$TMPDIR/new.out\" | tr -d ' ') lines.\"\n\
         else\n  echo 'DIFFERENT (--- old, +++ new):'; head -60 \"$TMPDIR/diff.out\"; exit 1\nfi"
    )
}

/// The scripts after a `<word>` line (bold, glued to a sentence and all).
fn scripts_after(text: &str, word: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut lines = text.lines();
    while let Some(line) = lines.next() {
        let t = line.trim().trim_matches(['*', '`', ' ', '#']);
        let Some(before) = t.strip_suffix(word) else { continue };
        if before.ends_with(|c: char| c.is_alphanumeric() || c == '_') {
            continue;
        }
        let Some(open) = lines.by_ref().find(|l| !l.trim().is_empty()) else { break };
        if !open.trim_start().starts_with("```") {
            continue;
        }
        let script: Vec<&str> = lines.by_ref().take_while(|l| !l.trim_start().starts_with("```")).collect();
        let script = script.join("\n").trim().to_string();
        if !script.is_empty() && out.len() < 4 {
            out.push(script);
        }
    }
    out
}

/// The PROOF scripts in the code reviews just before the latest fix.
pub fn round_proofs(chat: &Chat) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for m in chat
        .messages
        .iter()
        .rev()
        .skip_while(|m| m.stage == Some(Stage::Fix) || m.error)
        .take_while(|m| matches!(m.stage, Some(Stage::CodeReview | Stage::Approve | Stage::Block)) || m.error)
        .filter(|m| matches!(m.stage, Some(Stage::CodeReview | Stage::Block)))
    {
        for p in proofs(&final_text(&m.content)) {
            if !out.contains(&p) && out.len() < 4 {
                out.push(p);
            }
        }
    }
    out
}

/// Scripts a reviewer ran that passed and are worth keeping as tests: real scripts (several steps,
/// a pipe, a here-document), not the project's own check or a plain look around. Read from the
/// review's "Ran `cmd`" labels; a failed run carries " (exit N)" and is skipped.
pub fn keepable_checks(looked: &[String], check: Option<&str>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for label in looked {
        let Some(cmd) = label.strip_prefix("Ran `").and_then(|l| l.strip_suffix('`')) else { continue };
        let cmd = cmd.trim();
        let first = cmd.split_whitespace().next().unwrap_or("");
        let script = cmd.contains('\n') || cmd.contains("&&") || cmd.contains('|') || cmd.contains(';') || cmd.contains("<<");
        let browsing = ["ls", "cat", "git", "grep", "rg", "sed", "head", "tail", "find", "wc", "echo"].contains(&first);
        if script && !browsing && Some(cmd) != check && !out.iter().any(|c| c == cmd) && out.len() < 5 {
            out.push(cmd.to_string());
        }
    }
    out
}

/// The request that turns a reviewer's checks into the project's tests.
pub fn keep_request(reviewer: &str, checks: &[String]) -> String {
    let blocks: Vec<String> = checks.iter().map(|c| format!("```sh\n{c}\n```")).collect();
    format!(
        "Turn these checks {reviewer} ran during the review into tests in this project's own test style, so \
         they keep running with the project's check. Keep what each one tests; skip any that don't fit.\n\n{}",
        blocks.join("\n\n")
    )
}

/// What a reviewer hears after the app ran its PROOF scripts on the code as reviewed.
pub const RED_NOTE: &str = "(App: the app ran your PROOF scripts on the code as it is now; results below. A PROOF \
that passes now proves nothing: drop it, or rewrite it so it fails on this bug. Then give your whole review again \
as your final answer, with its verdict and the PROOFs that failed. Don't RUN them again.)";

/// What the driver hears with the PROOF results after its fix.
pub const PROOF_NOTE: &str = "(App: after your fix, the app ran the reviewers' PROOF scripts; results below. Each \
must pass (exit 0). If one still fails, fix it now with FILE or EDIT blocks and RUN it again; if you're sure a \
PROOF asks for something wrong, say why in one line instead. If they all pass, just repeat your `COMMIT:` and \
`NEXT:` lines.)";

/// The last push for a review that keeps announcing instead of deciding.
pub const VERDICT_NOW: &str = "(App: no more looking. Decide now with what you have. Your reply must be exactly one \
of: [APPROVE]; or numbered problems, each naming the file and the change; or [BLOCK] then the numbered reasons; or \
one line `ASK: <question>` for the driver. Nothing else.)";

/// What the app says with the picture it attaches for vision reviewers.
pub fn shot_note(root: &std::path::Path) -> &'static str {
    if crate::project::rust_shot_ready(root) {
        "\n\n(App: attached is the game's window about one second after it starts, saved by the game itself. Check \
         it with your own eyes: does the first screen look right and show what was asked? Anything broken, missing, \
         overlapping, off-screen or unreadable is a problem to raise. Only this first moment is captured; don't \
         assume anything about later screens from it.)"
    } else if crate::project::godot_project_dir(root).is_some() {
        "\n\n(App: attached is the game's window about 1.5 seconds after it starts, captured from Godot. Check it with \
         your own eyes: does the first screen look right and show what was asked? Anything broken, missing, \
         overlapping, off-screen or unreadable is a problem to raise. Only this first moment is captured; don't \
         assume anything about later screens from it.)"
    } else {
        "\n\n(App: attached is a screenshot of the page as built, opened in a browser. Check it with your own eyes: \
         does it look right and show what was asked? Anything broken, missing, overlapping or unreadable on screen \
         is a problem to raise.)"
    }
}

/// An approval with no plan checklist: on a planned build, combined with
/// nothing run or read, it's a rubber stamp.
pub fn bare_approval(text: &str) -> bool {
    approval(text).is_some() && promises(text).is_empty()
}

/// Marks an approval as unchecked, on the end away from its verdict so it still counts.
pub fn label_unchecked(text: &str) -> String {
    let t = text.trim();
    let label = "> Approved without running or reading anything.";
    if t.starts_with(APPROVE) { format!("{t}\n\n{label}") } else { format!("{label}\n\n{t}") }
}

/// The push a reviewer gets after approving a planned build without checking anything.
pub const CHECK_FIRST: &str = "(App: you approved without running or reading anything, and without the plan's \
checklist. Check before you sign off. Nothing runs unless the line is in your reply, so write the lines now, for \
example:\n\nRUN: npm test\nRUN: node -e \"console.log(require('./index.js').parse('1h 1h'))\"\n\nUse the project's \
real test command and at least two inputs the plan doesn't mention. You'll see the results, then tick each plan \
promise with ✓ or ✗ and give your verdict.)";

/// The same push for a change sized small, which has no plan checklist.
pub const CHECK_FIRST_SMALL: &str = "(App: you approved without running or reading anything. Check before you sign \
off. Nothing runs unless the line is in your reply, so write the lines now: RUN the project's check, and RUN at \
least one edge case the change could break (an empty or bad input, a missing file, an error path), for example:\n\n\
RUN: python3 -m unittest\nRUN: python3 -m app.cli export /no/such/dir/out.csv; echo exit:$?\n\nA crash or \
traceback on bad input is a problem to raise. Then give your verdict.)";

/// A response to the reviewers that left out its DECISIONS block (and asked
/// no QUESTION), so nothing it adopted or kept would be recorded.
pub fn lacks_decisions(raw: &str) -> bool {
    // The shown text hides the block, so look at the whole reply.
    !final_text(raw).is_empty() && trailer_start(raw).is_none()
}

/// A side request for just the missing DECISIONS block, answered in the
/// background; the driver's reply itself is left as it is.
pub fn decisions_request(chat: &Chat, driver: &Participant, user_name: &str, user_bio: &str) -> ChatRequest {
    let mut req = build_request(chat, driver, user_name, user_bio, Cue::Reply, &[], "");
    let ask = "(App: your last reply answered the reviewers but left out the DECISIONS block, so nothing you \
        adopted or kept was recorded. Reply with only the block for that reply, one line per reviewer point, and \
        nothing else:\nDECISIONS:\n- ADOPTED: <the change> | <who suggested it>\n- KEPT: <your approach, over \
        their suggestion> | <who suggested the alternative> | <why>)"
        .to_string();
    match req.turns.last_mut() {
        Some(last) if last.role == Role::User => {
            last.text.push_str("\n\n");
            last.text.push_str(&ask);
        }
        _ => req.turns.push(Turn { role: Role::User, text: ask, images: Vec::new() }),
    }
    req.max_tokens = Some(1500);
    req
}

/// The second push for a review that keeps announcing. If it has looked at
/// nothing yet and the project has a check, hand it the exact line to write;
/// otherwise ask for a verdict now.
pub fn press(looked_nothing: bool, check: Option<&str>) -> String {
    match (looked_nothing, check) {
        (true, Some(check)) => format!(
            "(App: you've said twice that you'll run checks, but nothing has run: nothing runs unless the line is \
             in your reply. Reply now with exactly this line first:\n\nRUN: {check}\n\nthen at most two more RUN \
             lines for inputs the plan doesn't mention, and nothing else. You'll get the results, then give your \
             verdict.)"
        ),
        _ => VERDICT_NOW.to_string(),
    }
}

/// The driver's own browser checks, as reviewers see them.
pub fn play_evidence(who: &str, reports: &[String]) -> String {
    if reports.is_empty() {
        return String::new();
    }
    let shown: Vec<&String> = reports.iter().rev().take(2).collect::<Vec<_>>().into_iter().rev().collect();
    format!(
        "\n\n{who} tried the page in a hidden browser (PLAY). This is {who}'s own check: build on it, but if it \
         didn't test what matters, or the log doesn't show what {who} claims, say so or PLAY it yourself.\n\n{}",
        shown.iter().map(|r| r.chars().take(3000).collect::<String>()).collect::<Vec<_>>().join("\n\n")
    )
}

/// The reminder for a reply that said it would look but asked for nothing.
pub const LOOK_NUDGE: &str = "(App: you said you'd look, but your reply asked for nothing, so nothing was looked up. You have no tool of your own: nothing runs unless the line is in your reply. Your reply must contain the request itself, for example a line `RUN: npm test` or `READ: ui.js`, or for a web page:\n\nPLAY:\n```js\nclick('#start'); await wait(500); log(text('#status'));\n```\n\nWrite the lines now, or give your answer.)";

/// A short reply that only says it's about to look something up ("I'll check
/// the plan first…") but asked for nothing and gave no answer.
pub fn only_announces(text: &str) -> bool {
    let t = text.trim();
    if t.is_empty() || t.len() > 400 || t.contains(APPROVE) || t.contains(BLOCK) || t.contains("```") {
        return false;
    }
    if t.lines().any(|l| l.trim_start().starts_with("1.")) {
        return false;
    }
    let lower = t.to_lowercase();
    ["i'll ", "i will ", "let me ", "first, i", "i'm going to ", "i need to ", "i'm checking", "i am checking", "i'm looking", "i'm reading", "i'm running", "still need"].iter().any(|w| lower.contains(w))
        && ["check", "look", "read", "review", "inspect", "verify", "try", "run", "open", "test"].iter().any(|w| lower.contains(w))
}

/// A code review's check against the plan: `✓ promise` / `✗ promise — what's missing` lines.
pub fn promises(text: &str) -> Vec<(bool, String)> {
    text.lines()
        .filter_map(|line| {
            let l = line.trim().trim_start_matches(['-', '*']).trim_start();
            let (kept, rest) = if let Some(r) = l.strip_prefix('✓').or_else(|| l.strip_prefix('✔')) {
                (true, r)
            } else if let Some(r) = l.strip_prefix('✗').or_else(|| l.strip_prefix('✘')) {
                (false, r)
            } else {
                return None;
            };
            let rest = rest.trim();
            (!rest.is_empty()).then(|| (kept, rest.to_string()))
        })
        .collect()
}

/// Strips `<think>` blocks and a leading "[Name]:" echo from a reply.
pub fn display_text(raw: &str) -> Shown<'_> {
    let mut text = std::borrow::Cow::Borrowed(raw);
    if let Some(start) = trailer_start(&text) {
        text = std::borrow::Cow::Owned(text[..start].to_string());
    }
    if let Some(start) = text.find("<think>") {
        match text[start..].find("</think>") {
            Some(end) => {
                let cleaned = format!("{}{}", &text[..start], &text[start + end + "</think>".len()..]);
                text = std::borrow::Cow::Owned(cleaned);
            }
            None => {
                let before = text[..start].trim();
                if before.is_empty() {
                    return Shown::Waiting { thinking: true };
                }
                text = std::borrow::Cow::Owned(before.to_string());
            }
        }
    }
    let trimmed = text.trim_start();
    if trimmed.starts_with('[') {
        match trimmed.find("]:") {
            Some(end) if end < 60 => {
                let rest = trimmed[end + 2..].trim_start().to_string();
                text = std::borrow::Cow::Owned(rest);
            }
            Some(_) => {}
            None if trimmed.len() < 60 && !trimmed.contains(']') && !trimmed.contains('\n') => {
                return Shown::Waiting { thinking: false };
            }
            None => {}
        }
    }
    if text.trim().is_empty() {
        Shown::Waiting { thinking: false }
    } else {
        Shown::Text(text)
    }
}

pub fn final_text(raw: &str) -> String {
    match display_text(raw) {
        Shown::Text(t) => t.trim().to_string(),
        Shown::Waiting { .. } => String::new(),
    }
}

pub fn is_silence(text: &str) -> bool {
    let t = text.trim();
    t.is_empty() || t.starts_with(SILENCE) || t.eq_ignore_ascii_case("silence")
}

pub fn title_request(chat: &Chat, user_name: &str) -> ChatRequest {
    let opening: String = chat
        .messages
        .iter()
        .filter(|m| !m.pending && !m.error)
        .take(3)
        .map(|m| match &m.author {
            Author::User => format!("{user_name}: {}", m.content),
            Author::Model { name, .. } => format!("{name}: {}", m.content.chars().take(400).collect::<String>()),
        })
        .collect::<Vec<_>>()
        .join("\n");
    ChatRequest {
        system: "You name conversations. Reply with only a short title of at most 5 words, no quotes, no punctuation at the end.".into(),
        turns: vec![Turn { role: Role::User, text: format!("Conversation:\n{opening}\n\nTitle:"), images: Vec::new() }],
        max_tokens: Some(400),
        effort: None,
    }
}

pub fn clean_title(raw: &str) -> Option<String> {
    let text = final_text(raw);
    let line = text.lines().find(|l| !l.trim().is_empty())?;
    let title = line
        .trim()
        .trim_start_matches("Title:")
        .trim()
        .trim_matches(|c| c == '"' || c == '\'' || c == '*' || c == '#' || c == '.')
        .trim();
    if title.is_empty() || title.len() > 80 {
        None
    } else {
        Some(title.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_think_and_prefix() {
        assert!(matches!(display_text("<think>hmm"), Shown::Waiting { thinking: true }));
        assert_eq!(final_text("<think>x</think>\n\nHello"), "Hello");
        assert_eq!(final_text("[Llama 3.3 70B]: Hi there"), "Hi there");
        assert!(matches!(display_text("[Llam"), Shown::Waiting { .. }));
        assert_eq!(final_text("[link](http://x) text"), "[link](http://x) text");
    }

    #[test]
    fn image_intent() {
        assert!(wants_image("can you draw a cat?"));
        assert!(wants_image("Make me a logo"));
        assert!(!wants_image("Hello Guys!"));
        assert!(!wants_image("explain photosynthesis"));
        assert_eq!(image_prompt("@Nano a red fox"), "a red fox");
    }

    #[test]
    fn review_parsing() {
        let raw = "Good points.\n\nDECISIONS:\n- ADOPTED: circle collisions | ChatGPT\n- KEPT: canvas over DOM | Gemini | faster\nQUESTION: Score storage? | localStorage (Claude) | none at all (Gemini)";
        let (prose, d, q) = parse_response(raw, 1);
        assert_eq!(prose, "Good points.");
        assert_eq!(d.len(), 2);
        assert_eq!(d[0].verdict, Verdict::Adopted);
        assert_eq!(d[0].by, "ChatGPT");
        assert_eq!(d[1].why, "faster");
        let q = q.unwrap();
        assert_eq!(q.options[1], ("none at all".to_string(), "Gemini".to_string()));
        assert_eq!(final_text(raw), "Good points.");
        assert_eq!(approval(" [APPROVE] "), Some(String::new()));
        assert_eq!(approval("1. Use a grid"), None);
        let (_, d, q) = parse_response("**DECISIONS:**\n- **ADOPTED:** fewer files | Grok", 1);
        assert_eq!(d[0].text, "fewer files");
        assert!(q.is_none());
    }

    #[test]
    fn plan_promises() {
        let review = "✓ Deck of eight pairs\n- ✗ Tests for ignored flips — none\n✓ Timer stops on win\n\n1. game.test.js: add the test.";
        assert_eq!(
            promises(review),
            vec![
                (true, "Deck of eight pairs".to_string()),
                (false, "Tests for ignored flips — none".to_string()),
                (true, "Timer stops on win".to_string()),
            ]
        );
        // A missing promise is never an approval, even if the reply ends with one.
        assert_eq!(approval("✓ Deck\n✗ Tests — none\n[APPROVE]"), None);
        assert_eq!(approval("✓ Deck\n✓ Tests\n[APPROVE]"), Some("✓ Deck\n✓ Tests".to_string()));
        // A block after the checklist is still a block, keeping any missing promises.
        assert_eq!(
            blocking("✓ Deck\n✗ Tests — none\n\n[BLOCK]\n1. play.html loads a script outside the project."),
            Some("✗ Tests — none\n\n1. play.html loads a script outside the project.".to_string())
        );
        assert_eq!(blocking("1. Don't add a [BLOCK] tag.\n[BLOCK] no"), None);
        let (rest, idea) = split_idea("✓ Deck\n✓ Tests\n\n[APPROVE]\nIDEA: Remember the best score.");
        assert!(idea.is_some());
        assert!(approval(&rest).is_some());
    }

    #[test]
    fn announcing_without_asking() {
        assert!(only_announces("I'll check the plan and how mismatch handling is supposed to work before judging the tidy-up."));
        assert!(only_announces("Let me read ui.js first."));
        assert!(only_announces("Notes aren't in the project, so I'm checking the tidy-up by running the tests and the page."));
        assert!(only_announces("The notes folder and the tidy itself still need a look before I can judge the change."));
        assert!(!only_announces("[APPROVE]"));
        assert!(!only_announces("1. ui.js: I'll leave the rest, but fix the timer."));
        assert!(!only_announces("The plan looks right to me and covers the request."));
    }

    #[test]
    fn asking_the_driver() {
        use crate::data::{Effort, Provider};
        let part = |name: &str| Participant {
            provider: Provider::OpenAI, effort: Effort::Low, model_id: name.into(), name: name.into(),
            kind: ModelKind::Chat, vision: true, enabled: true, color: 0,
        };
        let mut chat = Chat::new(vec![part("Driver"), part("A")]);
        chat.workspace = Workspace::Code;
        assert!(ask_note(&chat, &part("A"), Cue::ReviewCode).contains("ASK:"));
        assert_eq!(ask_note(&chat, &part("Driver"), Cue::ReviewCode), "");
        assert_eq!(ask_note(&chat, &part("A"), Cue::Build), "");
        let req = answer_request(&chat, &part("Driver"), "A", "Why samples?", "Brett", "", &[], "");
        assert!(req.turns.last().unwrap().text.contains("A is reviewing your work and asks you: \"Why samples?\""));
    }

    #[test]
    fn driver_play_evidence() {
        assert_eq!(play_evidence("ChatGPT", &[]), "");
        let e = play_evidence("ChatGPT", &["Script:\n```js\nclick('#a')\n```\nPLAY index.html ->\nLog:\nok".into()]);
        assert!(e.contains("ChatGPT tried the page") && e.contains("click('#a')") && e.contains("Log:\nok"), "{e}");
    }

    #[test]
    fn missing_decisions() {
        assert!(lacks_decisions("I'll adopt stale-file reporting.\n\n**Updated plan:** sort by type."));
        assert!(!lacks_decisions("Good points.\n\nDECISIONS:\n- ADOPTED: undo | Grok"));
        assert!(!lacks_decisions("Fine.\nQUESTION: Delete old files? | yes (Grok) | no (ChatGPT)"));
        let (_, found, _) = parse_response("DECISIONS:\n- ADOPTED: stale-file report | Grok\n- KEPT: no deletion | Grok | safer", 0);
        assert_eq!(found.len(), 2);
    }

    #[test]
    fn pressing_a_stalled_review() {
        assert!(press(true, Some("cargo test")).contains("\n\nRUN: cargo test\n\n"));
        assert_eq!(press(false, Some("cargo test")), VERDICT_NOW);
        assert_eq!(press(true, None), VERDICT_NOW);
    }

    #[test]
    fn bare_approvals() {
        assert!(bare_approval("[APPROVE]"));
        assert!(bare_approval("Looks good.\n\n[APPROVE]"));
        assert!(!bare_approval("✓ Parses durations — tested 1h 30m\n✓ Formats back\n\n[APPROVE]"));
        assert!(!bare_approval("1. index.js: reject 1h1h"));
        // The app's label keeps it an approval, whichever end the verdict is on.
        for verdict in ["[APPROVE]", "Fine.\n\n[APPROVE]", "[APPROVE] Fine."] {
            let labelled = label_unchecked(verdict);
            assert!(approval(&labelled).is_some() && labelled.contains("without running"), "{verdict}");
        }
    }

    #[test]
    fn bug_reports_and_causes() {
        assert!(reports_bug("The tests fail (python3 -m unittest). Find out why and fix it."));
        assert!(reports_bug("Clicking save crashes the app"));
        assert!(reports_bug("the menu doesn't work on mobile"));
        assert!(!reports_bug("Add a double jump and a level timer."));
        assert!(!reports_bug("Build a small todo app in Rust."));
        {
            use crate::data::{ChatMessage, Effort, ModelKind, Participant, Provider, Workspace};
            let me = Participant { provider: Provider::OpenAI, effort: Effort::Low, model_id: "gpt".into(), name: "ChatGPT".into(), kind: ModelKind::Chat, vision: false, enabled: true, color: 0 };
            let mut chat = Chat::new(vec![me.clone()]);
            chat.workspace = Workspace::Code;
            let ask = |t: &str| ChatMessage {
                id: crate::data::new_id(), author: Author::User, content: t.into(), images: vec![], timestamp: 0, error: false, pending: false,
                stage: None, files: vec![], looked: vec![], earlier: vec![], shot: None, changes: vec![], undone: false, took_ms: None, tokens: None, cost: None,
            };
            chat.messages.push(ask("The tests fail. Fix it."));
            let build = build_request(&chat, &me, "Brett", "", Cue::Build, &[], "");
            assert!(build.turns.last().unwrap().text.contains("regression test for each cause"));
            let review = build_request(&chat, &me, "Brett", "", Cue::ReviewCode, &[], "");
            assert!(review.turns.last().unwrap().text.contains("needs a regression test"));
            chat.messages.push(ask("Add a dark mode."));
            let build = build_request(&chat, &me, "Brett", "", Cue::Build, &[], "");
            assert!(!build.turns.last().unwrap().text.contains("regression test"));
        }
        assert_eq!(
            causes("**CAUSE:** paging.py `page`: offset uses number * per_page\n- CAUSE: window doesn't shift back\nnoise"),
            vec!["paging.py `page`: offset uses number * per_page".to_string(), "window doesn't shift back".to_string()]
        );
    }

    #[test]
    fn acceptance_tests_reach_the_build() {
        use crate::data::{ChatMessage, Effort, ModelKind, Participant, Provider, Workspace};
        let p = |provider, id: &str, name: &str| Participant {
            provider, effort: Effort::Low, model_id: id.into(), name: name.into(),
            kind: ModelKind::Chat, vision: false, enabled: true, color: 0,
        };
        let (driver, reviewer) = (p(Provider::OpenAI, "gpt", "ChatGPT"), p(Provider::Xai, "grok", "Grok"));
        let mut chat = Chat::new(vec![driver.clone(), reviewer.clone()]);
        chat.workspace = Workspace::Code;
        let m = |author, stage, files: Vec<String>| ChatMessage {
            id: crate::data::new_id(), author, content: "x".into(), images: vec![], timestamp: 0, error: false, pending: false,
            stage, files, looked: vec![], earlier: vec![], shot: None, changes: vec![], undone: false, took_ms: None, tokens: None, cost: None,
        };
        let grok = Author::Model { provider: Provider::Xai, model_id: "grok".into(), name: "Grok".into(), color: 0 };
        chat.messages.push(m(Author::User, None, vec![]));
        assert!(acceptance_tests(&chat).is_none());
        chat.messages.push(m(grok, Some(Stage::Tests), vec!["tests/cli.rs".into(), "notes/PROGRESS.md".into()]));
        assert_eq!(acceptance_tests(&chat), Some(("Grok".into(), vec!["tests/cli.rs".to_string()])));
        assert!(tests_note(&chat, false).contains("Grok wrote acceptance tests") && tests_note(&chat, false).contains("tests/cli.rs"));
        let build = build_request(&chat, &driver, "Brett", "", Cue::Build, &[], "");
        assert!(build.turns.last().unwrap().text.contains("must make them pass"));
        // A new request starts without them.
        chat.messages.push(m(Author::User, None, vec![]));
        assert!(acceptance_tests(&chat).is_none());
    }

    #[test]
    fn keepable_reviewer_checks() {
        let looked = [
            "Ran `cargo test`".to_string(),
            "Ran `d=$TMPDIR/x && mkdir -p $d && ./target/debug/todo add 'a\"b'`".to_string(),
            "Ran `python3 - <<'PY'\nprint(1)\nPY`".to_string(),
            "Ran `./bad && echo no` (exit 1)".to_string(),
            "Ran `ls src | head`".to_string(),
            "Read src/main.rs".to_string(),
        ];
        let keep = keepable_checks(&looked, Some("cargo test"));
        assert_eq!(keep.len(), 2, "{keep:?}");
        assert!(keep[0].starts_with("d=$TMPDIR") && keep[1].starts_with("python3 -"));
        assert!(keep_request("Grok", &keep).contains("```sh\npython3 -"));
    }

    #[tokio::test]
    async fn comparing_old_and_new() {
        assert!(keeps_behaviour("Pull it into one shared module. Behaviour must not change."));
        assert!(keeps_behaviour("Please refactor the parser"));
        assert!(!keeps_behaviour("Add a dark mode"));
        assert_eq!(compares("COMPARE:\n```sh\nnode check.mjs\n```"), vec!["node check.mjs".to_string()]);
        // A real repository: old code prints 1, new code prints 2.
        let root = std::env::temp_dir().join(format!("consortium-cmp-{}", crate::data::new_id()));
        std::fs::create_dir_all(&root).unwrap();
        let git = |args: &[&str]| std::process::Command::new("git").args(args).current_dir(&root).output().unwrap();
        git(&["init", "-q"]);
        std::fs::write(root.join("v.txt"), "1\n").unwrap();
        git(&["add", "-A"]);
        git(&["-c", "user.email=t@example.com", "-c", "user.name=T", "commit", "-qm", "one"]);
        let r = crate::project::run_command(root.clone(), compare_command("cat v.txt")).await;
        assert!(r.output.contains("SAME: old and new code print the same 1 lines."), "{}", r.output);
        std::fs::write(root.join("v.txt"), "2\n").unwrap();
        let r = crate::project::run_command(root.clone(), compare_command("cat v.txt")).await;
        assert_eq!(r.code, Some(1), "{}", r.output);
        assert!(r.output.contains("DIFFERENT") && r.output.contains("-1") && r.output.contains("+2"), "{}", r.output);
        assert!(!root.join(".consortium/tmp").read_dir().is_ok_and(|mut d| d.next().is_some()), "scratch cleared");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn proof_scripts() {
        let review = "[BLOCK]\n1. Start also jumps.\n**PROOF:**\n```sh\ngodot --script t.gd | grep -q PASS\n```\n2. Typo.\nSee the proof.PROOF:\n\n```bash\nexit 1\n```\nNo DISPROOF:\n```sh\nno\n```";
        assert_eq!(proofs(review), vec!["godot --script t.gd | grep -q PASS".to_string(), "exit 1".to_string()]);
        assert!(proofs("PROOF: it fails\n```sh\nx\n```").is_empty());
        assert!(proofs("[APPROVE]").is_empty());
    }

    #[test]
    fn commit_lines() {
        let (rest, s) = commit_line("Done.\n\nRun it with python3.\n**COMMIT:** `Add a best score saved between visits.`\nNEXT: nothing");
        assert_eq!(s.as_deref(), Some("Add a best score saved between visits"));
        assert_eq!(rest, "Done.\n\nRun it with python3.\nNEXT: nothing");
        assert_eq!(commit_line("No line here").1, None);
    }

    #[test]
    fn mid_step_notes() {
        let t = notes_text(&["Use blue, not red.".into(), "Also\ntwo lines".into()]);
        assert!(t.contains("> Use blue, not red.") && t.contains("> Also\n> two lines"), "{t}");
    }

    #[test]
    fn reviewer_roles() {
        use crate::data::{Effort, Provider, ReviewRole};
        let part = |name: &str| Participant {
            provider: Provider::OpenAI, effort: Effort::Low, model_id: name.into(), name: name.into(),
            kind: ModelKind::Chat, vision: true, enabled: true, color: 0,
        };
        let mut chat = Chat::new(vec![part("Driver"), part("A")]);
        chat.workspace = Workspace::Code;
        // One reviewer covers everything, and its prompt says nothing about roles.
        assert_eq!(chat.role_of(&part("A").key()), ReviewRole::AllRound);
        assert_eq!(role_note(&chat, &part("A"), Cue::ReviewCode), "");
        // With a project folder, a lone reviewer is asked to try edge cases too.
        chat.project.folder = Some(std::path::PathBuf::from("/p"));
        assert!(role_note(&chat, &part("A"), Cue::ReviewCode).contains("try to break it"));
        assert_eq!(role_note(&chat, &part("A"), Cue::Critique), "");
        chat.participants.extend([part("B"), part("C")]);
        let roles: Vec<ReviewRole> = ["A", "B", "C"].iter().map(|n| chat.role_of(&part(n).key())).collect();
        assert_eq!(roles, vec![ReviewRole::Breaker, ReviewRole::Correctness, ReviewRole::Experience]);
        // The human gives A the Tests role; the rotation skips it for the others.
        chat.project.roles.insert(part("A").key(), ReviewRole::Tests);
        let roles: Vec<ReviewRole> = ["A", "B", "C"].iter().map(|n| chat.role_of(&part(n).key())).collect();
        assert_eq!(roles, vec![ReviewRole::Tests, ReviewRole::Breaker, ReviewRole::Correctness]);
        let note = role_note(&chat, &part("C"), Cue::ReviewCode);
        assert!(note.contains("correctness") && note.contains("A (Tests)") && note.contains("B (Breaker)"), "{note}");
        assert_eq!(role_note(&chat, &part("B"), Cue::Build), "");
    }

    #[test]
    fn ideas() {
        let (rest, idea) = split_idea("[APPROVE]\nIDEA: Add a high-score table saved in localStorage.");
        assert_eq!(rest, "[APPROVE]");
        assert_eq!(approval(&rest).as_deref(), Some(""));
        assert_eq!(idea.as_deref(), Some("Add a high-score table saved in localStorage."));
        let (rest, idea) = split_idea("1. Fix the import.\n\n**IDEA:** Sound effects on eating.");
        assert_eq!(rest, "1. Fix the import.");
        assert_eq!(idea.as_deref(), Some("Sound effects on eating."));
        assert_eq!(split_idea("```\nIDEA: in code\n```").1, None);

        let (rest, v) = idea_verdicts("Built the board.\nIDEA 1: now\n- IDEA 2: later - after the menu exists\nIDEA 3: no — out of scope");
        assert_eq!(rest, "Built the board.");
        assert_eq!(v, vec![
            (1, IdeaStatus::Taken, String::new()),
            (2, IdeaStatus::Later, "after the menu exists".into()),
            (3, IdeaStatus::Declined, "out of scope".into()),
        ]);
        assert!(idea_verdicts("IDEA 1: maybe").1.is_empty());
    }

    #[test]
    fn sizes() {
        assert_eq!(plan_size("SIZE: small\nFix mark()."), ("Fix mark().".into(), Some(true)));
        assert_eq!(plan_size("**SIZE:** large\n\nA plan."), ("A plan.".into(), Some(false)));
        assert_eq!(plan_size("A plan with no size."), ("A plan with no size.".into(), None));
    }

    #[test]
    fn blocks() {
        assert_eq!(blocking("[BLOCK] 1. It doesn't run.").as_deref(), Some("1. It doesn't run."));
        assert_eq!(blocking("**[BLOCK]**: broken").as_deref(), Some("broken"));
        assert_eq!(blocking("1. Fix the import."), None);
        assert_eq!(blocking("[APPROVE]"), None);
    }

    #[test]
    fn silence() {
        assert!(is_silence(" [SILENCE] "));
        assert!(!is_silence("I agree"));
    }

    #[test]
    fn titles() {
        assert_eq!(clean_title("\"Rust GUI Options\"").as_deref(), Some("Rust GUI Options"));
        assert_eq!(clean_title("<think>a</think>Title: Space Facts.").as_deref(), Some("Space Facts"));
    }
}

#[cfg(test)]
mod live_review {
    use super::*;
    use crate::data::{ChatMessage, Effort, Provider, Workspace};

    fn part(provider: Provider, id: &str, name: &str) -> Participant {
        Participant {
            provider,
            effort: Effort::Low,
            model_id: id.into(),
            name: name.into(),
            kind: ModelKind::Chat,
            vision: true,
            enabled: true,
            color: 0,
        }
    }

    fn push(chat: &mut Chat, who: &Participant, stage: Stage, text: String) {
        chat.messages.push(ChatMessage {
            id: crate::data::new_id(),
            author: Author::Model { provider: who.provider, model_id: who.model_id.clone(), name: who.name.clone(), color: 0 },
            content: text,
            images: vec![],
            timestamp: crate::data::now(),
            error: false,
            pending: false,
            stage: Some(stage),
            files: vec![], looked: vec![], earlier: vec![], shot: None, changes: vec![], undone: false, took_ms: None, tokens: None, cost: None,
        });
    }

    /// cargo test live_review_loop -- --ignored --nocapture
    #[tokio::test]
    #[ignore]
    async fn live_review_loop() {
        let s = crate::data::Store::open().load_settings();
        let driver = part(Provider::OpenAI, "gpt-6.2-astra", "ChatGPT");
        let reviewers = [part(Provider::Xai, "grok-4.7", "Grok"), part(Provider::Together, "moonshotai/Kimi-K3.1-Pro", "Kimi")];
        let mut chat = Chat::new([vec![driver.clone()], reviewers.to_vec()].concat());
        chat.workspace = Workspace::Code;
        chat.messages.push(ChatMessage {
            id: "u".into(), author: Author::User,
            content: "Let's build a small space shooter that runs in the browser: one HTML file, keyboard controls, waves of enemies and a score.".into(),
            images: vec![], timestamp: 0, error: false, pending: false, stage: None, files: vec![], looked: vec![], earlier: vec![], shot: None, changes: vec![], undone: false, took_ms: None, tokens: None, cost: None,
        });
        let ask = |chat: &Chat, me: &Participant, cue: Cue| {
            let mut req = build_request(chat, me, "Brett", "", cue, &[], "");
            req.max_tokens = Some(16000);
            let key = s.key(me.provider).to_string();
            let (p, m) = (me.provider, me.model_id.clone());
            async move {
                use futures::StreamExt;
                let mut text = String::new();
                let mut stream = std::pin::pin!(crate::api::stream_chat(p, key, m, req));
                while let Some(ev) = stream.next().await {
                    match ev {
                        crate::api::StreamEvent::Delta(d) => text.push_str(&d),
                        crate::api::StreamEvent::Usage(..) => {}
                        crate::api::StreamEvent::Done => break,
                        crate::api::StreamEvent::Failed(e) => return Err(e),
                    }
                }
                Ok::<String, String>(text)
            }
        };

        let plan = final_text(&ask(&chat, &driver, Cue::Plan).await.expect("plan"));
        println!("===== PLAN (ChatGPT)\n{plan}\n");
        push(&mut chat, &driver, Stage::Plan, plan);

        let critiques = futures::future::join_all(reviewers.iter().map(|r| ask(&chat, r, Cue::Critique))).await;
        for (r, c) in reviewers.iter().zip(critiques) {
            let c = final_text(&c.expect("critique"));
            match approval(&c) {
                Some(note) => { println!("===== {} APPROVES {note}\n", r.name); push(&mut chat, r, Stage::Approve, note) }
                None => { println!("===== REVIEW ({})\n{c}\n", r.name); push(&mut chat, r, Stage::Critique, c) }
            }
        }
        if chat.messages.iter().any(|m| m.stage == Some(Stage::Critique)) {
            let raw = ask(&chat, &driver, Cue::Respond).await.expect("respond");
            let (prose, decisions, question) = parse_response(&raw, 0);
            println!("===== RESPONSE (ChatGPT)\n{prose}\n");
            println!("===== PARSED DECISIONS");
            for d in &decisions { println!("  {:?}: {} | by {} | {}", d.verdict, d.text, d.by, d.why); }
            println!("===== QUESTION {question:?}");
            assert!(!decisions.is_empty() || question.is_some(), "no DECISIONS block parsed:\n{raw}");
        }
    }
}

#[cfg(test)]
mod live_build {
    use super::*;
    use crate::data::{ChatMessage, Effort, Provider, Workspace};

    /// cargo test live_build_loop -- --ignored --nocapture   (OUT=/some/empty/dir)
    #[tokio::test]
    #[ignore]
    async fn live_build_loop() {
        let s = crate::data::Store::open().load_settings();
        let part = |provider, id: &str, name: &str| Participant {
            provider, effort: Effort::Low, model_id: id.into(), name: name.into(),
            kind: ModelKind::Chat, vision: true, enabled: true, color: 0,
        };
        let driver = part(Provider::OpenAI, "gpt-6.2-astra", "ChatGPT");
        let reviewer = part(Provider::Xai, "grok-4.7", "Grok");
        let root = std::path::PathBuf::from(std::env::var("OUT").expect("OUT"));
        std::fs::create_dir_all(&root).unwrap();
        let mut chat = Chat::new(vec![driver.clone(), reviewer.clone()]);
        chat.workspace = Workspace::Code;
        chat.project.folder = Some(root.clone());
        let msg = |author: Author, stage, content: &str| ChatMessage {
            id: crate::data::new_id(), author, content: content.into(), images: vec![], timestamp: 0,
            error: false, pending: false, stage, files: vec![], looked: vec![], earlier: vec![], shot: None, changes: vec![], undone: false, took_ms: None, tokens: None, cost: None,
        };
        let as_model = |p: &Participant| Author::Model { provider: p.provider, model_id: p.model_id.clone(), name: p.name.clone(), color: 0 };
        chat.messages.push(msg(Author::User, None, "Build a tiny browser game: a single index.html with a canvas where you dodge falling blocks with the arrow keys, with a score and game over screen."));
        chat.messages.push(msg(as_model(&driver), Some(Stage::Plan), "Plan: one index.html with inline JS and a canvas. Player square moves left/right with arrow keys; blocks spawn at the top at increasing speed; collision ends the game; score counts survived seconds; press Space to restart."));
        chat.messages.push(msg(as_model(&reviewer), Some(Stage::Approve), ""));

        let ask = |chat: &Chat, me: &Participant, cue: Cue| {
            let files = crate::project::list_files(&root);
            let code = crate::project::snapshot(&root);
            let mut req = build_request(chat, me, "Brett", "", cue, &files, &code);
            req.max_tokens = Some(32000);
            let key = s.key(me.provider).to_string();
            let (p, m) = (me.provider, me.model_id.clone());
            async move {
                use futures::StreamExt;
                let mut text = String::new();
                let mut stream = std::pin::pin!(crate::api::stream_chat(p, key, m, req));
                while let Some(ev) = stream.next().await {
                    match ev {
                        crate::api::StreamEvent::Delta(d) => text.push_str(&d),
                        crate::api::StreamEvent::Usage(..) => {}
                        crate::api::StreamEvent::Done => break,
                        crate::api::StreamEvent::Failed(e) => return Err(e),
                    }
                }
                Ok::<String, String>(text)
            }
        };

        let raw = final_text(&ask(&chat, &driver, Cue::Build).await.expect("build"));
        let (prose, files, cut) = crate::project::parse_files(&raw);
        let (written, refused) = crate::project::write_files(&root, &files);
        println!("===== BUILD prose\n{prose}\n===== wrote {written:?} refused {refused:?} cut {cut:?}");
        assert!(!written.is_empty(), "no files written");
        let mut m = msg(as_model(&driver), Some(Stage::Build), &prose);
        m.files = written;
        chat.messages.push(m);

        let review = final_text(&ask(&chat, &reviewer, Cue::ReviewCode).await.expect("review"));
        println!("===== CODE REVIEW (Grok)\n{review}\n");
        if approval(&review).is_none() {
            chat.messages.push(msg(as_model(&reviewer), Some(Stage::CodeReview), &review));
            let raw = final_text(&ask(&chat, &driver, Cue::Fix).await.expect("fix"));
            let (prose, files, cut) = crate::project::parse_files(&raw);
            let (written, refused) = crate::project::write_files(&root, &files);
            println!("===== FIX prose\n{prose}\n===== wrote {written:?} refused {refused:?} cut {cut:?}");
        }
    }

    /// cargo test live_edit -- --ignored --nocapture   (OUT=folder with the built game)
    #[tokio::test]
    #[ignore]
    async fn live_edit() {
        let s = crate::data::Store::open().load_settings();
        let driver = Participant {
            provider: Provider::OpenAI, effort: Effort::Low, model_id: "gpt-6.2-astra".into(), name: "ChatGPT".into(),
            kind: ModelKind::Chat, vision: true, enabled: true, color: 0,
        };
        let root = std::path::PathBuf::from(std::env::var("OUT").expect("OUT"));
        let before = std::fs::read_to_string(root.join("index.html")).unwrap();
        let mut chat = Chat::new(vec![driver.clone()]);
        chat.workspace = Workspace::Code;
        chat.project.folder = Some(root.clone());
        chat.messages.push(ChatMessage {
            id: "u".into(), author: Author::User, content: "Small change: add pausing with the P key (show PAUSED in the middle). Use edits, don't rewrite the file.".into(),
            images: vec![], timestamp: 0, error: false, pending: false, stage: None, files: vec![], looked: vec![], earlier: vec![], shot: None, changes: vec![], undone: false, took_ms: None, tokens: None, cost: None,
        });
        let files = crate::project::list_files(&root);
        let code = crate::project::snapshot(&root);
        let mut req = build_request(&chat, &driver, "Brett", "", Cue::Build, &files, &code);
        req.max_tokens = Some(32000);
        use futures::StreamExt;
        let mut text = String::new();
        let mut stream = std::pin::pin!(crate::api::stream_chat(driver.provider, s.key(driver.provider).to_string(), driver.model_id.clone(), req));
        while let Some(ev) = stream.next().await {
            match ev {
                crate::api::StreamEvent::Delta(d) => text.push_str(&d),
                crate::api::StreamEvent::Usage(..) => {}
                crate::api::StreamEvent::Done => break,
                crate::api::StreamEvent::Failed(e) => panic!("{e}"),
            }
        }
        let raw = final_text(&text);
        let (prose, blocks, cut) = crate::project::parse_files(&raw);
        println!("===== reply chars {} | blocks {:?} | cut {cut:?}", raw.len(), blocks.iter().map(|b| (&b.path, b.edit)).collect::<Vec<_>>());
        let (written, refused) = crate::project::write_files(&root, &blocks);
        println!("===== prose\n{prose}\n===== wrote {written:?} refused {refused:?}");
        let after = std::fs::read_to_string(root.join("index.html")).unwrap();
        println!("===== file {} -> {} chars, mentions PAUSED: {}", before.len(), after.len(), after.contains("PAUSED"));
        assert!(blocks.iter().any(|b| b.edit), "driver didn't use an edit");
        assert!(after.contains("PAUSED"));
    }

    /// cargo test live_lookups -- --ignored --nocapture   (OUT=folder with the built game)
    #[tokio::test]
    #[ignore]
    async fn live_lookups() {
        let s = crate::data::Store::open().load_settings();
        let driver = Participant {
            provider: Provider::Xai, effort: Effort::Low, model_id: "grok-4.7".into(), name: "Grok".into(),
            kind: ModelKind::Chat, vision: true, enabled: true, color: 0,
        };
        let root = std::path::PathBuf::from(std::env::var("OUT").expect("OUT"));
        let mut chat = Chat::new(vec![driver.clone()]);
        chat.workspace = Workspace::Code;
        chat.project.folder = Some(root.clone());
        chat.messages.push(ChatMessage {
            id: "u".into(), author: Author::User, content: "Plan how to add a best score saved between sessions. Look at the actual code first so the plan names the real functions and variables.".into(),
            images: vec![], timestamp: 0, error: false, pending: false, stage: None, files: vec![], looked: vec![], earlier: vec![], shot: None, changes: vec![], undone: false, took_ms: None, tokens: None, cost: None,
        });
        let files = crate::project::list_files(&root);
        let base = build_request(&chat, &driver, "Brett", "", Cue::Plan, &files, "");
        let mut extra: Vec<Turn> = Vec::new();
        for round in 0..4 {
            let mut req = base.clone();
            req.turns.extend(extra.iter().cloned());
            req.max_tokens = Some(8000);
            use futures::StreamExt;
            let mut text = String::new();
            let mut stream = std::pin::pin!(crate::api::stream_chat(driver.provider, s.key(driver.provider).to_string(), driver.model_id.clone(), req));
            while let Some(ev) = stream.next().await {
                match ev {
                    crate::api::StreamEvent::Delta(d) => text.push_str(&d),
                    crate::api::StreamEvent::Usage(..) => {}
                    crate::api::StreamEvent::Done => break,
                    crate::api::StreamEvent::Failed(e) => panic!("{e}"),
                }
            }
            let raw = final_text(&text);
            let asked = crate::project::parse_lookups(&raw);
            println!("===== round {round}: asked {asked:?}\n--- raw ---\n{text:?}");
            if asked.is_empty() {
                println!("===== FINAL PLAN\n{raw}");
                assert!(round > 0, "never looked anything up");
                return;
            }
            let results: Vec<String> = asked.iter().map(|l| crate::project::run_lookup(&root, l).1).collect();
            extra.push(Turn { role: Role::Assistant, text: raw, images: vec![] });
            extra.push(Turn { role: Role::User, text: format!("(App: here's what you asked for. Carry on.)\n\n{}", results.join("\n\n")), images: vec![] });
        }
        panic!("kept looking things up");
    }

    /// cargo test live_run_fix -- --ignored --nocapture   (OUT=an empty folder)
    #[tokio::test]
    #[ignore]
    async fn live_run_fix() {
        let s = crate::data::Store::open().load_settings();
        let driver = Participant {
            provider: Provider::OpenAI, effort: Effort::Low, model_id: "gpt-6.2-astra".into(), name: "ChatGPT".into(),
            kind: ModelKind::Chat, vision: true, enabled: true, color: 0,
        };
        let root = std::path::PathBuf::from(std::env::var("OUT").expect("OUT"));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("calc.py"), "def average(xs):\n    if not xs:\n        return 0\n    return sum(xs) / len(xs) + 1\n\n\ndef clamp(x, lo, hi):\n    return max(lo, min(x, hi))\n").unwrap();
        std::fs::write(root.join("test_calc.py"), "import unittest\nfrom calc import average, clamp\n\n\nclass T(unittest.TestCase):\n    def test_average(self):\n        self.assertEqual(average([1, 2, 3]), 2)\n\n    def test_empty(self):\n        self.assertEqual(average([]), 0)\n\n    def test_clamp(self):\n        self.assertEqual(clamp(5, 0, 3), 3)\n\n    def test_median(self):\n        from calc import median\n        self.assertEqual(median([3, 1, 2]), 2)\n        self.assertEqual(median([4, 1, 2, 3]), 2.5)\n\n\nif __name__ == '__main__':\n    unittest.main()\n").unwrap();
        let mut chat = Chat::new(vec![driver.clone()]);
        chat.workspace = Workspace::Code;
        chat.project.folder = Some(root.clone());
        chat.messages.push(ChatMessage {
            id: "u".into(), author: Author::User, content: std::env::var("MSG").unwrap_or_else(|_| "The tests are failing. Run them, find the bug and fix it.".into()),
            images: vec![], timestamp: 0, error: false, pending: false, stage: None, files: vec![], looked: vec![], earlier: vec![], shot: None, changes: vec![], undone: false, took_ms: None, tokens: None, cost: None,
        });
        let files = crate::project::list_files(&root);
        let base = build_request(&chat, &driver, "Brett", "", Cue::Build, &files, &crate::project::snapshot(&root));
        let mut extra: Vec<Turn> = Vec::new();
        let mut raw = String::new();
        for round in 0..5 {
            let mut req = base.clone();
            req.turns.extend(extra.iter().cloned());
            req.max_tokens = Some(16000);
            use futures::StreamExt;
            let mut text = String::new();
            let mut stream = std::pin::pin!(crate::api::stream_chat(driver.provider, s.key(driver.provider).to_string(), driver.model_id.clone(), req));
            while let Some(ev) = stream.next().await {
                match ev {
                    crate::api::StreamEvent::Delta(d) => text.push_str(&d),
                    crate::api::StreamEvent::Usage(..) => {}
                    crate::api::StreamEvent::Done => break,
                    crate::api::StreamEvent::Failed(e) => panic!("{e}"),
                }
            }
            raw = final_text(&text);
            let asked = crate::project::parse_lookups(&raw);
            println!("===== round {round}: asked {asked:?}");
            if asked.is_empty() {
                break;
            }
            let (_, blocks, _) = crate::project::parse_files(&raw);
            let (saved, _) = crate::project::write_files(&root, &blocks);
            let mut results = if saved.is_empty() { Vec::new() } else { vec![format!("Saved: {}.", saved.join(", "))] };
            for l in &asked {
                results.push(match l {
                    crate::project::Lookup::Run(cmd) => {
                        let r = crate::project::run_command(root.clone(), cmd.clone()).await;
                        crate::project::run_report(cmd, &r)
                    }
                    other => crate::project::run_lookup(&root, other).1,
                });
            }
            println!("{}", results.join("\n"));
            extra.push(Turn { role: Role::Assistant, text: raw.clone(), images: vec![] });
            extra.push(Turn { role: Role::User, text: format!("(App: here's what you asked for. Carry on with your reply.)\n\n{}", results.join("\n\n")), images: vec![] });
        }
        let (prose, blocks, _) = crate::project::parse_files(&raw);
        let (written, refused) = crate::project::write_files(&root, &blocks);
        println!("===== FINAL\n{prose}\n===== wrote {written:?} refused {refused:?}");
        let check = crate::project::run_command(root.clone(), "python3 -m unittest -q".into()).await;
        println!("===== tests after fix: {:?}\n{}", check.code, check.output);
        assert_eq!(check.code, Some(0));
    }

    /// The whole pipeline, headless, for audits.
    /// cargo test live_full_flow -- --ignored --nocapture   (OUT=an empty folder)
    #[tokio::test]
    #[ignore]
    async fn live_full_flow() {
        let started = std::time::Instant::now();
        let s = crate::data::Store::open().load_settings();
        let part = |provider, id: &str, name: &str| Participant {
            provider, effort: Effort::Low, model_id: id.into(), name: name.into(),
            kind: ModelKind::Chat, vision: true, enabled: true, color: 0,
        };
        let driver = part(Provider::OpenAI, "gpt-6.2-astra", "ChatGPT");
        let reviewer = part(Provider::Xai, "grok-4.7", "Grok");
        let root = std::path::PathBuf::from(std::env::var("OUT").expect("OUT"));
        std::fs::create_dir_all(&root).unwrap();
        let mut chat = Chat::new(vec![driver.clone(), reviewer.clone()]);
        chat.workspace = Workspace::Code;
        chat.project.folder = Some(root.clone());
        let as_model = |p: &Participant| Author::Model { provider: p.provider, model_id: p.model_id.clone(), name: p.name.clone(), color: 0 };
        let msg = |author, stage, content: String, files: Vec<String>| ChatMessage {
            id: crate::data::new_id(), author, content, images: vec![], timestamp: 0, error: false, pending: false,
            stage, files, looked: vec![], earlier: vec![], shot: None, changes: vec![], undone: false, took_ms: None, tokens: None, cost: None,
        };
        chat.messages.push(msg(Author::User, None, std::env::var("MSG").unwrap_or_else(|_| "Build a small snake game for the browser: index.html, the game logic in snake.js as pure functions (no DOM) so it can be tested, and snake.test.js using node:test. Arrow keys, growing snake, food, score, game over and restart.".into()), vec![]));
        let mut chars_out = 0usize;
        let mut lookups_total = 0usize;
        // One reply, with the app's lookup loop. Commands run without asking here.
        let mut reply = async |chat: &Chat, me: &Participant, cue: Cue| -> (String, Vec<String>, Vec<String>) {
            let files = crate::project::list_files(&root);
            let code = if matches!(cue, Cue::Plan | Cue::Critique | Cue::Build | Cue::ReviewCode | Cue::Fix | Cue::Tests | Cue::Diagnose) {
                let since = chat.messages.iter().rposition(|m| matches!(m.author, Author::User)).unwrap_or(0);
                let changed: Vec<String> = chat.messages[since..].iter().flat_map(|m| m.files.clone()).collect();
                let focus: String = chat.messages[since..].iter().map(|m| m.content.as_str()).collect::<Vec<_>>().join("\n");
                let snap = crate::project::snapshot_focused(&root, &changed, &focus);
                println!("   (snapshot {} KB for {:?})", snap.len() / 1024, cue);
                snap
            } else { String::new() };
            let base = build_request(chat, me, "Brett", "", cue, &files, &code);
            let mut extra: Vec<Turn> = Vec::new();
            let mut saved = Vec::new();
            let mut looked = Vec::new();
            let turn_started = std::time::Instant::now();
            let chars_before = chars_out;
            let mut model_secs = 0f64;
            for _round in 0..8 {
                let mut req = base.clone();
                req.turns.extend(extra.iter().cloned());
                req.max_tokens = Some(if cue.writes_files() { 32000 } else { 8000 });
                use futures::StreamExt;
                let mut text = String::new();
                let asked_at = std::time::Instant::now();
                let mut stream = std::pin::pin!(crate::api::stream_chat(me.provider, s.key(me.provider).to_string(), me.model_id.clone(), req));
                while let Some(ev) = stream.next().await {
                    match ev {
                        crate::api::StreamEvent::Delta(d) => text.push_str(&d),
                        crate::api::StreamEvent::Usage(..) => {}
                        crate::api::StreamEvent::Done => break,
                        crate::api::StreamEvent::Failed(e) => panic!("{} failed: {e}", me.name),
                    }
                }
                chars_out += text.len();
                model_secs += asked_at.elapsed().as_secs_f64();
                if std::env::var("ROUNDS").is_ok() {
                    println!("   --- {:?} round {} by {}: {} chars, ends with: {:?}", cue, _round + 1, me.name, text.len(), text.chars().rev().take(160).collect::<String>().chars().rev().collect::<String>());
                }
                let raw = final_text(&text);
                let (prose, blocks, cut) = if cue.writes_files() { crate::project::parse_files_writing(&raw) } else { crate::project::parse_files(&raw) };
                if !cut.is_empty() { println!("!! cut off while writing {cut:?}"); }
                let (written, refused) = crate::project::write_files(&root, &blocks);
                if !refused.is_empty() { println!("!! refused {refused:?}"); }
                saved.extend(written.clone());
                let asked = crate::project::parse_lookups(&raw);
                if asked.is_empty() && only_announces(&raw) && matches!(cue, Cue::Critique | Cue::ReviewCode) {
                    let push = if extra.iter().any(|x| x.text == LOOK_NUDGE) { VERDICT_NOW } else { LOOK_NUDGE };
                    if !extra.iter().any(|x| x.text == push) {
                        println!("   (nudged: {})", raw.chars().take(100).collect::<String>());
                        extra.push(Turn { role: Role::Assistant, text: raw, images: vec![] });
                        extra.push(Turn { role: Role::User, text: push.into(), images: vec![] });
                        continue;
                    }
                }
                let quick_now = chat.project.quick;
                let push = if quick_now { CHECK_FIRST_SMALL } else { CHECK_FIRST };
                if asked.is_empty() && cue == Cue::ReviewCode && looked.is_empty() && bare_approval(&raw)
                    && !extra.iter().any(|x| x.text == push)
                {
                    println!("   (bare approval, asked to check first)");
                    extra.push(Turn { role: Role::Assistant, text: raw, images: vec![] });
                    extra.push(Turn { role: Role::User, text: push.into(), images: vec![] });
                    continue;
                }
                let note = if cue == Cue::ReviewCode { RED_NOTE } else { PROOF_NOTE };
                if asked.is_empty() && matches!(cue, Cue::Fix | Cue::ReviewCode) && !extra.iter().any(|x| x.text.starts_with(note)) {
                    let mut proofs = if cue == Cue::ReviewCode { proofs(&raw) } else { round_proofs(chat) };
                    let compared = if cue == Cue::ReviewCode { compares(&raw) } else { Vec::new() };
                    proofs.extend(compared.iter().map(|c| compare_command(c)));
                    if !proofs.is_empty() {
                        let mut results = vec![note.to_string()];
                        if !compared.is_empty() {
                            results.push(COMPARE_NOTE.to_string());
                        }
                        for cmd in &proofs {
                            let r = crate::project::run_command(root.clone(), cmd.clone()).await;
                            println!("   PROOF -> {:?}: {}", r.code, cmd.lines().next().unwrap_or(""));
                            looked.push(format!("proof ({:?})", r.code));
                            results.push(crate::project::run_report(cmd, &r));
                        }
                        extra.push(Turn { role: Role::Assistant, text: raw, images: vec![] });
                        extra.push(Turn { role: Role::User, text: results.join("\n\n"), images: vec![] });
                        continue;
                    }
                }
                if asked.is_empty() {
                    println!("   [time] {:?} by {}: {:.0}s total, {:.0}s waiting on the model, {} chars out, {} rounds", cue, me.name, turn_started.elapsed().as_secs_f64(), model_secs, chars_out - chars_before, _round + 1);
                    return (prose, saved, looked);
                }
                lookups_total += asked.len();
                let mut results = if written.is_empty() { vec![] } else { vec![format!("Saved: {}.", written.join(", "))] };
                for l in &asked {
                    match l {
                        crate::project::Lookup::Run(cmd) => {
                            let r = crate::project::run_command(root.clone(), cmd.clone()).await;
                            println!("   $ {cmd} -> {:?}", r.code);
                            looked.push(format!("ran {cmd} ({:?})", r.code));
                            results.push(crate::project::run_report(cmd, &r));
                        }
                        crate::project::Lookup::Play(script) => {
                            let (label, r) = crate::project::play(root.clone(), script.clone()).await;
                            println!("   PLAY ->\n{}", r.lines().take(12).collect::<Vec<_>>().join("\n"));
                            looked.push(label);
                            results.push(r);
                        }
                        crate::project::Lookup::Ask(q) if me.name != driver.name => {
                            let req = answer_request(chat, &driver, &me.name, q, "Brett", "", &crate::project::list_files(&root), &crate::project::snapshot(&root));
                            let a = crate::api::complete(driver.provider, s.key(driver.provider).to_string(), driver.model_id.clone(), req).await.unwrap_or_default();
                            let a = final_text(&a).trim().to_string();
                            println!("   ASK {q}\n   ANSWER {a}");
                            looked.push(format!("asked {}: {q}", driver.name));
                            results.push(format!("ASK {}: {q}\n{} answers: {a}", driver.name, driver.name));
                        }
                        other => {
                            let (label, result) = crate::project::run_lookup(&root, other);
                            looked.push(label);
                            results.push(result);
                        }
                    }
                }
                extra.push(Turn { role: Role::Assistant, text: raw, images: vec![] });
                extra.push(Turn { role: Role::User, text: format!("(App: here's what you asked for. Carry on with your reply.)\n\n{}", results.join("\n\n")), images: vec![] });
            }
            ("(hit the lookup limit)".into(), saved, looked)
        };

        // BUILT_AS="what the driver says it built": skip to the code review of the project as it is.
        if let Ok(built) = std::env::var("BUILT_AS") {
            chat.project.quick = true;
            chat.messages.push(msg(as_model(&driver), Some(Stage::Build), built, vec![]));
        } else {
        if reports_bug(&std::env::var("MSG").unwrap_or_default()) {
            let (diag, _, looked) = reply(&chat, &reviewer, Cue::Diagnose).await;
            println!("===== DIAGNOSIS ({:.0?}) by {} looked {looked:?}\n{diag}\n", started.elapsed(), reviewer.name);
            chat.messages.push(msg(as_model(&reviewer), Some(Stage::Diagnosis), diag, vec![]));
        }
        let (plan, _, looked) = reply(&chat, &driver, Cue::Plan).await;
        println!("===== PLAN ({:.0?}) looked {looked:?}\n{plan}\n", started.elapsed());
        if std::env::var("PLAN_ONLY").is_ok() {
            return;
        }
        let (plan, size) = plan_size(&plan);
        println!("===== SIZE {size:?}");
        chat.project.quick = size == Some(true) && !plan.contains("CAUSE DIFFERS");
        chat.messages.push(msg(as_model(&driver), Some(Stage::Plan), plan, vec![]));
        let crit = if chat.project.quick { APPROVE.to_string() } else { reply(&chat, &reviewer, Cue::Critique).await.0 };
        let approved = approval(&split_idea(&crit).0).is_some();
        println!("===== CRITIQUE approved={approved}\n{crit}\n");
        if approved {
            chat.messages.push(msg(as_model(&reviewer), Some(Stage::Approve), String::new(), vec![]));
        } else {
            chat.messages.push(msg(as_model(&reviewer), Some(Stage::Critique), crit, vec![]));
            let (resp, _, _) = reply(&chat, &driver, Cue::Respond).await;
            let (prose, decisions, q) = parse_response(&resp, 0);
            println!("===== RESPONSE decisions={} question={}\n{prose}\n", decisions.len(), q.is_some());
            if let Some(q) = &q {
                println!("===== QUESTION FOR BRETT {q:?}");
            }
            if decisions.is_empty() && q.is_none() && lacks_decisions(&resp) {
                let mut c = chat.clone();
                c.messages.push(msg(as_model(&driver), Some(Stage::Response), prose.clone(), vec![]));
                let req = decisions_request(&c, &driver, "Brett", "");
                let text = crate::api::complete(driver.provider, s.key(driver.provider).to_string(), driver.model_id.clone(), req).await.unwrap_or_default();
                let (_, filled, _) = parse_response(&text, 0);
                println!("===== DECISIONS FILLED ({}):\n{}", filled.len(), text.trim());
            }
            chat.messages.push(msg(as_model(&driver), Some(Stage::Response), prose, vec![]));
        }
        if std::env::var("NO_BUILD").is_ok() {
            return;
        }
        if !chat.project.quick && std::env::var("NO_TESTS").is_err() {
            let (tests, files, looked) = reply(&chat, &reviewer, Cue::Tests).await;
            println!("===== ACCEPTANCE TESTS ({:.0?}) by {} files {files:?} looked {looked:?}\n{tests}\n", started.elapsed(), reviewer.name);
            chat.messages.push(msg(as_model(&reviewer), Some(Stage::Tests), tests, files));
        }
        let (build, files, looked) = reply(&chat, &driver, Cue::Build).await;
        println!("===== BUILD ({:.0?}) files {files:?} looked {looked:?}\n{build}\n", started.elapsed());
        chat.messages.push(msg(as_model(&driver), Some(Stage::Build), build, files));
        }
        let (review, _, looked) = reply(&chat, &reviewer, Cue::ReviewCode).await;
        let ok = approval(&split_idea(&review).0).is_some();
        println!("===== CODE REVIEW approved={ok} looked {looked:?}\n{review}\n");
        if !ok {
            chat.messages.push(msg(as_model(&reviewer), Some(Stage::CodeReview), review, vec![]));
            let (fix, files, looked) = reply(&chat, &driver, Cue::Fix).await;
            println!("===== FIX files {files:?} looked {looked:?}\n{fix}\n");
        }
        let check = crate::project::detect_check(&root);
        let r = match &check { Some(c) => Some(crate::project::run_command(root.clone(), c.clone()).await), None => None };
        println!("===== DONE in {:.0?}; output chars {chars_out}; lookups {lookups_total}; check {check:?} -> {:?}", started.elapsed(), r.map(|r| r.code));
        println!("files: {:?}", crate::project::list_files(&root));
    }

    /// cargo test live_block -- --ignored --nocapture   (OUT=an empty folder)
    #[tokio::test]
    #[ignore]
    async fn live_block() {
        let s = crate::data::Store::open().load_settings();
        let part = |provider, id: &str, name: &str| Participant {
            provider, effort: Effort::Low, model_id: id.into(), name: name.into(),
            kind: ModelKind::Chat, vision: true, enabled: true, color: 0,
        };
        let driver = part(Provider::OpenAI, "gpt-6.2-astra", "ChatGPT");
        let reviewer = part(Provider::Xai, "grok-4.7", "Grok");
        let root = std::path::PathBuf::from(std::env::var("OUT").expect("OUT"));
        std::fs::create_dir_all(&root).unwrap();
        // Broken on purpose: the page loads a script that doesn't exist, and the logic has a syntax error.
        std::fs::write(root.join("index.html"), "<!doctype html><canvas id=c></canvas><script src=\"game.js\"></script>\n").unwrap();
        std::fs::write(root.join("logic.js"), "export function step(state) {\n  return { ...state, x: state.x + 1 \n}\n").unwrap();
        let mut chat = Chat::new(vec![driver.clone(), reviewer.clone()]);
        chat.workspace = Workspace::Code;
        chat.project.folder = Some(root.clone());
        let as_model = |p: &Participant| Author::Model { provider: p.provider, model_id: p.model_id.clone(), name: p.name.clone(), color: 0 };
        let msg = |author, stage, content: &str, files: Vec<String>| ChatMessage {
            id: crate::data::new_id(), author, content: content.into(), images: vec![], timestamp: 0, error: false, pending: false,
            stage, files, looked: vec![], earlier: vec![], shot: None, changes: vec![], undone: false, took_ms: None, tokens: None, cost: None,
        };
        chat.messages.push(msg(Author::User, None, "A canvas game where a dot moves right each frame.", vec![]));
        chat.messages.push(msg(as_model(&driver), Some(Stage::Plan), "index.html with a canvas loads logic.js; step() moves the dot right each frame.", vec![]));
        chat.messages.push(msg(as_model(&reviewer), Some(Stage::Approve), "", vec![]));
        chat.messages.push(msg(as_model(&driver), Some(Stage::Build), "Built the page and the logic.", vec!["index.html".into(), "logic.js".into()]));
        let req = {
            let mut r = build_request(&chat, &reviewer, "Brett", "", Cue::ReviewCode, &crate::project::list_files(&root), &crate::project::snapshot(&root));
            r.max_tokens = Some(8000);
            r
        };
        use futures::StreamExt;
        let mut text = String::new();
        let mut stream = std::pin::pin!(crate::api::stream_chat(reviewer.provider, s.key(reviewer.provider).to_string(), reviewer.model_id.clone(), req));
        while let Some(ev) = stream.next().await {
            match ev {
                crate::api::StreamEvent::Delta(d) => text.push_str(&d),
                crate::api::StreamEvent::Usage(..) => {}
                crate::api::StreamEvent::Done => break,
                crate::api::StreamEvent::Failed(e) => panic!("{e}"),
            }
        }
        let review = final_text(&text);
        println!("===== REVIEW\n{review}\n===== blocks: {}", blocking(&review).is_some());
        assert!(blocking(&review).is_some(), "broken code wasn't blocked");
    }

    /// cargo test live_ideas -- --ignored --nocapture
    #[tokio::test]
    #[ignore]
    async fn live_ideas() {
        let s = crate::data::Store::open().load_settings();
        let part = |provider, id: &str, name: &str| Participant {
            provider, effort: Effort::Low, model_id: id.into(), name: name.into(),
            kind: ModelKind::Chat, vision: true, enabled: true, color: 0,
        };
        let driver = part(Provider::OpenAI, "gpt-6.2-astra", "ChatGPT");
        let reviewer = part(Provider::Xai, "grok-4.7", "Grok");
        let mut chat = Chat::new(vec![driver.clone(), reviewer.clone()]);
        chat.workspace = Workspace::Code;
        let as_model = |p: &Participant| Author::Model { provider: p.provider, model_id: p.model_id.clone(), name: p.name.clone(), color: 0 };
        let msg = |author, stage, content: &str| ChatMessage {
            id: crate::data::new_id(), author, content: content.into(), images: vec![], timestamp: 0, error: false, pending: false,
            stage, files: vec![], looked: vec![], earlier: vec![], shot: None, changes: vec![], undone: false, took_ms: None, tokens: None, cost: None,
        };
        let ask = async |chat: &Chat, me: &Participant, cue: Cue| -> String {
            let mut req = build_request(chat, me, "Brett", "", cue, &[], "");
            req.max_tokens = Some(6000);
            use futures::StreamExt;
            let mut text = String::new();
            let mut stream = std::pin::pin!(crate::api::stream_chat(me.provider, s.key(me.provider).to_string(), me.model_id.clone(), req));
            while let Some(ev) = stream.next().await {
                match ev {
                    crate::api::StreamEvent::Delta(d) => text.push_str(&d),
                    crate::api::StreamEvent::Usage(..) => {}
                    crate::api::StreamEvent::Done => break,
                    crate::api::StreamEvent::Failed(e) => panic!("{e}"),
                }
            }
            text
        };
        chat.messages.push(msg(Author::User, None, "Build a small snake game for the browser."));
        chat.messages.push(msg(as_model(&driver), Some(Stage::Plan), "index.html with a canvas; snake.js holds pure game logic (move, grow, collide, place food); arrow keys steer; score shown above the board; game over screen with restart. Tests in snake.test.js with node:test."));
        let crit = ask(&chat, &reviewer, Cue::Critique).await;
        let (rest, idea) = split_idea(&final_text(&crit));
        println!("===== CRITIQUE\n{rest}\n===== IDEA: {idea:?}");
        let idea_text = idea.clone().unwrap_or_else(|| "Keep a best score in localStorage and show it beside the score.".into());
        chat.project.ideas.push(Idea { text: idea_text, by: "Grok".into(), status: IdeaStatus::Open, why: String::new(), source: String::new(), at: 0 });
        chat.messages.push(msg(as_model(&reviewer), Some(if approval(&rest).is_some() { Stage::Approve } else { Stage::Critique }), &rest));
        let resp = ask(&chat, &driver, Cue::Respond).await;
        let (_, calls) = idea_verdicts(&resp);
        println!("===== RESPONSE\n{}\n===== CALLS: {calls:?}", final_text(&resp));
        assert!(!calls.is_empty(), "the driver didn't decide on the idea");
    }

    /// cargo test live_rescue -- --ignored --nocapture   (OUT=an empty folder)
    #[tokio::test]
    #[ignore]
    async fn live_rescue() {
        let s = crate::data::Store::open().load_settings();
        let part = |provider, id: &str, name: &str| Participant {
            provider, effort: Effort::Low, model_id: id.into(), name: name.into(),
            kind: ModelKind::Chat, vision: true, enabled: true, color: 0,
        };
        let (mut driver, mut reviewer) = (part(Provider::OpenAI, "gpt-6.2-astra", "ChatGPT"), part(Provider::Xai, "grok-4.7", "Grok"));
        if std::env::var("SWAP").is_ok() {
            std::mem::swap(&mut driver, &mut reviewer);
        }
        let root = std::path::PathBuf::from(std::env::var("OUT").expect("OUT"));
        std::fs::create_dir_all(&root).unwrap();
        // A subtle bug: the cache key ignores the second argument.
        std::fs::write(root.join("pricing.py"), "_cache = {}\n\ndef price(item, qty):\n    if item in _cache:\n        return _cache[item]\n    unit = {'apple': 0.5, 'pear': 0.75}[item]\n    total = unit * qty\n    if qty >= 10:\n        total *= 0.9\n    _cache[item] = round(total, 2)\n    return _cache[item]\n").unwrap();
        std::fs::write(root.join("test_pricing.py"), "import unittest\nfrom pricing import price\n\nclass T(unittest.TestCase):\n    def test_bulk(self):\n        self.assertEqual(price('apple', 2), 1.0)\n        self.assertEqual(price('apple', 10), 4.5)\n\nif __name__ == '__main__':\n    unittest.main()\n").unwrap();
        let check = crate::project::detect_check(&root).expect("check");
        let before = crate::project::run_command(root.clone(), check.clone()).await;
        assert_ne!(before.code, Some(0), "the sample should fail first");
        let mut chat = Chat::new(vec![driver.clone(), reviewer.clone()]);
        chat.workspace = Workspace::Code;
        chat.project.folder = Some(root.clone());
        let as_model = |p: &Participant| Author::Model { provider: p.provider, model_id: p.model_id.clone(), name: p.name.clone(), color: 0 };
        let msg = |author, stage, content: &str| ChatMessage {
            id: crate::data::new_id(), author, content: content.into(), images: vec![], timestamp: 0, error: false, pending: false,
            stage, files: vec![], looked: vec![], earlier: vec![], shot: None, changes: vec![], undone: false, took_ms: None, tokens: None, cost: None,
        };
        if std::env::var("GROK_DRIVES").is_ok() {
            chat.project.driver = Some(reviewer.key());
        }
        chat.messages.push(msg(Author::User, None, "Bulk orders of 10+ get 10% off."));
        chat.messages.push(msg(as_model(&driver), Some(Stage::Build), "Added the bulk discount. Check failed after 3 tries: test_bulk still gets 1.0 for 10 apples; I couldn't find why."));
        let code = format!("{}\n\nLatest command results (newest first):\n\n{}", crate::project::snapshot(&root), crate::project::run_report(&check, &before));
        let mut req = build_request(&chat, &reviewer, "Brett", "", Cue::Rescue, &crate::project::list_files(&root), &code);
        req.max_tokens = Some(12000);
        use futures::StreamExt;
        let mut text = String::new();
        let mut stream = std::pin::pin!(crate::api::stream_chat(reviewer.provider, s.key(reviewer.provider).to_string(), reviewer.model_id.clone(), req.clone()));
        while let Some(ev) = stream.next().await {
            match ev {
                crate::api::StreamEvent::Delta(d) => text.push_str(&d),
                crate::api::StreamEvent::Usage(..) => {}
                crate::api::StreamEvent::Done => break,
                crate::api::StreamEvent::Failed(e) => panic!("{e}"),
            }
        }
        let mut raw = final_text(&text);
        println!("===== FIRST ({} chars)\n{}", raw.len(), &raw[..raw.len().min(600)]);
        // The app's reminder when a writing turn sends no files.
        if crate::project::parse_files(&raw).1.is_empty() {
            req.turns.push(Turn { role: Role::Assistant, text: raw.clone(), images: vec![] });
            req.turns.push(Turn { role: Role::User, text: "(App: here's what you asked for. Carry on with your reply.)\n\n(App: your reply has no FILE or EDIT blocks, so nothing was saved. Write the change now as FILE or EDIT blocks, then run the check.)".into(), images: vec![] });
            let mut more = String::new();
            let mut stream = std::pin::pin!(crate::api::stream_chat(reviewer.provider, s.key(reviewer.provider).to_string(), reviewer.model_id.clone(), req.clone()));
            while let Some(ev) = stream.next().await {
                match ev {
                    crate::api::StreamEvent::Delta(d) => more.push_str(&d),
                    crate::api::StreamEvent::Usage(..) => {}
                    crate::api::StreamEvent::Done => break,
                    crate::api::StreamEvent::Failed(e) => panic!("{e}"),
                }
            }
            raw = final_text(&more);
            println!("===== AFTER THE NUDGE ({} chars)\n{raw}", raw.len());
        }
        let (prose, blocks, _) = crate::project::parse_files(&raw);
        let (written, refused) = crate::project::write_files(&root, &blocks);
        println!("===== RESCUE wrote {written:?} refused {refused:?}\n{prose}\n===== RAW\n{raw}");
        let after = crate::project::run_command(root.clone(), check).await;
        println!("===== check after: {:?}", after.code);
        assert_eq!(after.code, Some(0), "{}", after.output);
    }

    /// cargo test live_grok_code -- --ignored --nocapture
    #[tokio::test]
    #[ignore]
    async fn live_grok_code() {
        let s = crate::data::Store::open().load_settings();
        let grok = Participant {
            provider: Provider::Xai, effort: Effort::Low, model_id: "grok-4.7".into(), name: "Grok".into(),
            kind: ModelKind::Chat, vision: true, enabled: true, color: 0,
        };
        let mut chat = Chat::new(vec![grok.clone()]);
        chat.messages.push(ChatMessage {
            id: crate::data::new_id(), author: Author::User, content: "Write hello.py that prints hi. Reply with exactly:\nFILE: hello.py\n```python\n<the code>\n```".into(),
            images: vec![], timestamp: 0, error: false, pending: false, stage: None, files: vec![], looked: vec![], earlier: vec![], shot: None, changes: vec![], undone: false, took_ms: None, tokens: None, cost: None,
        });
        let mut req = build_request(&chat, &grok, "Brett", "", Cue::Reply, &[], "");
        req.max_tokens = Some(2000);
        use futures::StreamExt;
        let mut text = String::new();
        let mut events = 0;
        let mut stream = std::pin::pin!(crate::api::stream_chat(grok.provider, s.key(grok.provider).to_string(), grok.model_id.clone(), req));
        while let Some(ev) = stream.next().await {
            match ev {
                crate::api::StreamEvent::Delta(d) => { events += 1; text.push_str(&d) }
                crate::api::StreamEvent::Usage(..) => {}
                crate::api::StreamEvent::Done => break,
                crate::api::StreamEvent::Failed(e) => panic!("{e}"),
            }
        }
        println!("===== {events} deltas, {} chars\n{text:?}", text.len());
    }

    /// cargo test live_visual -- --ignored --nocapture   (OUT=a web project)
    #[tokio::test]
    #[ignore]
    async fn live_visual() {
        let s = crate::data::Store::open().load_settings();
        let part = |provider, id: &str, name: &str| Participant {
            provider, effort: Effort::Low, model_id: id.into(), name: name.into(),
            kind: ModelKind::Chat, vision: true, enabled: true, color: 0,
        };
        let driver = part(Provider::OpenAI, "gpt-6.2-astra", "ChatGPT");
        let reviewer = part(Provider::Xai, "grok-4.7", "Grok");
        let root = std::path::PathBuf::from(std::env::var("OUT").expect("OUT"));
        let shot = crate::project::screenshot(root.clone()).await.expect("screenshot");
        let mut chat = Chat::new(vec![driver.clone(), reviewer.clone()]);
        chat.workspace = Workspace::Code;
        chat.project.folder = Some(root.clone());
        let as_model = |p: &Participant| Author::Model { provider: p.provider, model_id: p.model_id.clone(), name: p.name.clone(), color: 0 };
        let msg = |author, stage, content: &str| ChatMessage {
            id: crate::data::new_id(), author, content: content.into(), images: vec![], timestamp: 0, error: false, pending: false,
            stage, files: vec![], looked: vec![], earlier: vec![], shot: None, changes: vec![], undone: false, took_ms: None, tokens: None, cost: None,
        };
        let ask = std::env::var("MSG").unwrap_or_else(|_| "Add discount codes with a box and Apply button; show subtotal, shipping, discount and total.".into());
        let built = std::env::var("BUILT").unwrap_or_else(|_| "Added discount codes and a totals breakdown; node --test passes.".into());
        chat.messages.push(msg(Author::User, None, &ask));
        chat.messages.push(msg(as_model(&driver), Some(Stage::Build), &built));
        let mut req = build_request(&chat, &reviewer, "Brett", "", Cue::ReviewCode, &crate::project::list_files(&root), &crate::project::snapshot(&root));
        req.max_tokens = Some(6000);
        let last = req.turns.last_mut().unwrap();
        last.text.push_str(shot_note(&root));
        last.images.push(shot);
        use futures::StreamExt;
        let mut text = String::new();
        let mut stream = std::pin::pin!(crate::api::stream_chat(reviewer.provider, s.key(reviewer.provider).to_string(), reviewer.model_id.clone(), req));
        while let Some(ev) = stream.next().await {
            match ev {
                crate::api::StreamEvent::Delta(d) => text.push_str(&d),
                crate::api::StreamEvent::Usage(..) => {}
                crate::api::StreamEvent::Done => break,
                crate::api::StreamEvent::Failed(e) => panic!("{e}"),
            }
        }
        println!("===== REVIEW\n{}", final_text(&text));
    }

    /// cargo test live_roles -- --ignored --nocapture   (OUT=a web project)
    #[tokio::test]
    #[ignore]
    async fn live_roles() {
        let s = crate::data::Store::open().load_settings();
        let part = |provider, id: &str, name: &str| Participant {
            provider, effort: Effort::Low, model_id: id.into(), name: name.into(),
            kind: ModelKind::Chat, vision: true, enabled: true, color: 0,
        };
        let driver = part(Provider::Anthropic, "claude-driver", "Claude");
        let gpt = part(Provider::OpenAI, "gpt-6.2-astra", "ChatGPT");
        let grok = part(Provider::Xai, "grok-4.7", "Grok");
        let root = std::path::PathBuf::from(std::env::var("OUT").expect("OUT"));
        let mut chat = Chat::new(vec![driver.clone(), gpt.clone(), grok.clone()]);
        chat.workspace = Workspace::Code;
        chat.project.folder = Some(root.clone());
        let as_model = |p: &Participant| Author::Model { provider: p.provider, model_id: p.model_id.clone(), name: p.name.clone(), color: 0 };
        let msg = |author, stage, content: &str| ChatMessage {
            id: crate::data::new_id(), author, content: content.into(), images: vec![], timestamp: 0, error: false, pending: false,
            stage, files: vec![], looked: vec![], earlier: vec![], shot: None, changes: vec![], undone: false, took_ms: None, tokens: None, cost: None,
        };
        chat.messages.push(msg(Author::User, None, "Add discount codes with a box and Apply button; show subtotal, shipping, discount and total."));
        chat.messages.push(msg(as_model(&driver), Some(Stage::Build), "Added discount codes and a totals breakdown; node --test passes."));
        for me in [&gpt, &grok] {
            println!("===== {} as {}", me.name, chat.role_of(&me.key()).label());
            let mut req = build_request(&chat, me, "Brett", "", Cue::ReviewCode, &crate::project::list_files(&root), &crate::project::snapshot(&root));
            req.max_tokens = Some(6000);
            use futures::StreamExt;
            let mut text = String::new();
            let mut stream = std::pin::pin!(crate::api::stream_chat(me.provider, s.key(me.provider).to_string(), me.model_id.clone(), req));
            while let Some(ev) = stream.next().await {
                match ev {
                    crate::api::StreamEvent::Delta(d) => text.push_str(&d),
                    crate::api::StreamEvent::Usage(..) => {}
                    crate::api::StreamEvent::Done => break,
                    crate::api::StreamEvent::Failed(e) => panic!("{e}"),
                }
            }
            println!("{}\n", final_text(&text));
        }
    }

    /// cargo test live_note -- --ignored --nocapture   (OUT=an empty folder)
    #[tokio::test]
    #[ignore]
    async fn live_note() {
        let s = crate::data::Store::open().load_settings();
        let driver = Participant {
            provider: Provider::OpenAI, effort: Effort::Low, model_id: "gpt-6.2-astra".into(), name: "ChatGPT".into(),
            kind: ModelKind::Chat, vision: true, enabled: true, color: 0,
        };
        let root = std::path::PathBuf::from(std::env::var("OUT").expect("OUT"));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("README.md"), "A greeting page.").unwrap();
        let mut chat = Chat::new(vec![driver.clone()]);
        chat.workspace = Workspace::Code;
        chat.project.folder = Some(root.clone());
        chat.messages.push(ChatMessage {
            id: crate::data::new_id(), author: Author::User, content: "Make index.html: a page with a heading that says Hello and a red button.".into(),
            images: vec![], timestamp: 0, error: false, pending: false, stage: None, files: vec![], looked: vec![], earlier: vec![], shot: None, changes: vec![], undone: false, took_ms: None, tokens: None, cost: None,
        });
        let mut req = build_request(&chat, &driver, "Brett", "", Cue::Build, &crate::project::list_files(&root), &crate::project::snapshot(&root));
        req.max_tokens = Some(12000);
        // As if its first round only looked around, and Brett sent a note meanwhile.
        req.turns.push(Turn { role: Role::Assistant, text: "Let me check what's there first.\n\nLIST: .".into(), images: vec![] });
        req.turns.push(Turn {
            role: Role::User,
            text: format!("(App: here's what you asked for. Carry on with your reply.)\n\nLIST . -> README.md\n\n{}", notes_text(&["Actually make the button blue, and the heading should say Hello Brett.".into()])),
            images: vec![],
        });
        use futures::StreamExt;
        let mut text = String::new();
        let mut stream = std::pin::pin!(crate::api::stream_chat(driver.provider, s.key(driver.provider).to_string(), driver.model_id.clone(), req));
        while let Some(ev) = stream.next().await {
            match ev {
                crate::api::StreamEvent::Delta(d) => text.push_str(&d),
                crate::api::StreamEvent::Usage(..) => {}
                crate::api::StreamEvent::Done => break,
                crate::api::StreamEvent::Failed(e) => panic!("{e}"),
            }
        }
        let (_, blocks, _) = crate::project::parse_files(&final_text(&text));
        crate::project::write_files(&root, &blocks);
        let page = std::fs::read_to_string(root.join("index.html")).expect("no index.html");
        let lower = page.to_lowercase();
        println!("===== blue: {}, red: {}, Hello Brett: {}", lower.contains("blue") || lower.contains("#00f") || lower.contains("rgb(0"), lower.contains("red"), page.contains("Hello Brett"));
        assert!(page.contains("Hello Brett"));
    }

    /// cargo test live_promises -- --ignored --nocapture   (OUT=project, PLAN=file with the plan)
    #[tokio::test]
    #[ignore]
    async fn live_promises() {
        let s = crate::data::Store::open().load_settings();
        let part = |provider, id: &str, name: &str| Participant {
            provider, effort: Effort::Low, model_id: id.into(), name: name.into(),
            kind: ModelKind::Chat, vision: true, enabled: true, color: 0,
        };
        let driver = part(Provider::OpenAI, "gpt-6.2-astra", "ChatGPT");
        let reviewer = part(Provider::Xai, "grok-4.7", "Grok");
        let root = std::path::PathBuf::from(std::env::var("OUT").expect("OUT"));
        let plan = std::fs::read_to_string(std::env::var("PLAN").expect("PLAN")).unwrap();
        let mut chat = Chat::new(vec![driver.clone(), reviewer.clone()]);
        chat.workspace = Workspace::Code;
        chat.project.folder = Some(root.clone());
        let as_model = |p: &Participant| Author::Model { provider: p.provider, model_id: p.model_id.clone(), name: p.name.clone(), color: 0 };
        let msg = |author, stage, content: &str| ChatMessage {
            id: crate::data::new_id(), author, content: content.into(), images: vec![], timestamp: 0, error: false, pending: false,
            stage, files: vec![], looked: vec![], earlier: vec![], shot: None, changes: vec![], undone: false, took_ms: None, tokens: None, cost: None,
        };
        chat.messages.push(msg(Author::User, None, &std::env::var("MSG").unwrap_or_else(|_| "Build a small memory card-matching game for the browser with tests.".into())));
        chat.messages.push(msg(as_model(&driver), Some(Stage::Plan), &plan));
        chat.messages.push(msg(as_model(&reviewer), Some(Stage::Approve), ""));
        chat.messages.push(msg(as_model(&driver), Some(Stage::Build), "Built it; node --test passes."));
        let mut req = build_request(&chat, &reviewer, "Brett", "", Cue::ReviewCode, &crate::project::list_files(&root), &crate::project::snapshot(&root));
        req.max_tokens = Some(8000);
        use futures::StreamExt;
        let mut text = String::new();
        let mut stream = std::pin::pin!(crate::api::stream_chat(reviewer.provider, s.key(reviewer.provider).to_string(), reviewer.model_id.clone(), req));
        while let Some(ev) = stream.next().await {
            match ev {
                crate::api::StreamEvent::Delta(d) => text.push_str(&d),
                crate::api::StreamEvent::Usage(..) => {}
                crate::api::StreamEvent::Done => break,
                crate::api::StreamEvent::Failed(e) => panic!("{e}"),
            }
        }
        let t = final_text(&text);
        println!("===== REVIEW\n{t}\n===== promises {:?}\n===== approved {}", promises(&t), approval(&t).is_some());
    }

    /// cargo test live_grok_effort -- --ignored --nocapture   (OUT=a project, MSG=its request)
    /// Times the same code review by Grok with no effort and with each effort, to see what xAI accepts.
    #[tokio::test]
    #[ignore]
    async fn live_grok_effort() {
        let s = crate::data::Store::open().load_settings();
        let part = |provider, id: &str, name: &str| Participant {
            provider, effort: Effort::Low, model_id: id.into(), name: name.into(),
            kind: ModelKind::Chat, vision: false, enabled: true, color: 0,
        };
        let driver = part(Provider::OpenAI, "gpt-6.2-astra", "ChatGPT");
        let reviewer = part(Provider::Xai, &std::env::var("GROK").unwrap_or_else(|_| "grok-4.7".into()), "Grok");
        let root = std::path::PathBuf::from(std::env::var("OUT").expect("OUT"));
        let mut chat = Chat::new(vec![driver.clone(), reviewer.clone()]);
        chat.workspace = Workspace::Code;
        chat.project.folder = Some(root.clone());
        chat.project.quick = true;
        let as_model = |p: &Participant| Author::Model { provider: p.provider, model_id: p.model_id.clone(), name: p.name.clone(), color: 0 };
        let msg = |author, stage, content: &str| ChatMessage {
            id: crate::data::new_id(), author, content: content.into(), images: vec![], timestamp: 0, error: false, pending: false,
            stage, files: vec![], looked: vec![], earlier: vec![], shot: None, changes: vec![], undone: false, took_ms: None, tokens: None, cost: None,
        };
        chat.messages.push(msg(Author::User, None, &std::env::var("MSG").unwrap_or_default()));
        chat.messages.push(msg(as_model(&driver), Some(Stage::Build), "Built it; the checks pass."));
        let base = build_request(&chat, &reviewer, "Brett", "", Cue::ReviewCode, &crate::project::list_files(&root), &crate::project::snapshot(&root));
        for effort in [None, Some(Effort::Low), Some(Effort::Medium), Some(Effort::High)] {
            let mut req = base.clone();
            req.effort = effort;
            req.max_tokens = Some(8000);
            let started = std::time::Instant::now();
            let r = crate::api::complete(reviewer.provider, s.key(reviewer.provider).to_string(), reviewer.model_id.clone(), req).await;
            match r {
                Ok(t) => println!("effort {effort:?}: {:.0}s, {} chars: {}", started.elapsed().as_secs_f64(), t.len(), final_text(&t).chars().take(90).collect::<String>().replace('\n', " ")),
                Err(e) => println!("effort {effort:?}: ERROR {}", e.chars().take(200).collect::<String>()),
            }
        }
    }

    /// cargo test live_sees_files -- --ignored --nocapture   (OUT=a project; MATCH=deepseek)
    /// Asks each matching Together model, in a plan turn and a discussion turn, what's in the folder.
    #[tokio::test]
    #[ignore]
    async fn live_sees_files() {
        let s = crate::data::Store::open().load_settings();
        let key = s.key(Provider::Together).to_string();
        let want = std::env::var("MATCH").unwrap_or_else(|_| "deepseek".into()).to_lowercase();
        let models = crate::api::list_models(Provider::Together, key.clone()).await.expect("models");
        let found: Vec<_> = models.iter().filter(|m| m.id.to_lowercase().contains(&want) && m.kind == ModelKind::Chat).collect();
        println!("matching models: {:?}", found.iter().map(|m| &m.id).collect::<Vec<_>>());
        let root = std::path::PathBuf::from(std::env::var("OUT").expect("OUT"));
        let files = crate::project::list_files(&root);
        let code = crate::project::snapshot(&root);
        for m in found.iter().take(4) {
            let me = Participant { provider: Provider::Together, effort: Effort::Low, model_id: m.id.clone(), name: "DeepSeek".into(), kind: ModelKind::Chat, vision: false, enabled: true, color: 0 };
            let gpt = Participant { provider: Provider::OpenAI, effort: Effort::Low, model_id: "gpt-6.2-astra".into(), name: "ChatGPT".into(), kind: ModelKind::Chat, vision: false, enabled: true, color: 0 };
            for (cue, as_driver) in [(Cue::Plan, true), (Cue::Reply, false)] {
                let parts = if as_driver { vec![me.clone(), gpt.clone()] } else { vec![gpt.clone(), me.clone()] };
                let mut chat = Chat::new(parts);
                chat.workspace = Workspace::Code;
                chat.project.folder = Some(root.clone());
                chat.messages.push(ChatMessage {
                    id: crate::data::new_id(), author: Author::User, content: "Before anything else: which files are in the project folder right now? One line.".into(),
                    images: vec![], timestamp: 0, error: false, pending: false, stage: None, files: vec![], looked: vec![], earlier: vec![], shot: None, changes: vec![], undone: false, took_ms: None, tokens: None, cost: None,
                });
                let code = if cue == Cue::Plan { code.clone() } else { String::new() };
                let base = build_request(&chat, &me, "Brett", "", cue, &files, &code);
                let mut extra: Vec<Turn> = Vec::new();
                let mut text = String::new();
                for _ in 0..3 {
                    let mut req = base.clone();
                    req.turns.extend(extra.iter().cloned());
                    let reply = crate::api::complete(Provider::Together, key.clone(), m.id.clone(), req).await;
                    text = reply.map(|t| final_text(&t)).unwrap_or_else(|e| format!("ERROR {e}"));
                    let asked = crate::project::parse_lookups(&text);
                    if asked.is_empty() { break; }
                    let results: Vec<String> = asked.iter().map(|l| crate::project::run_lookup(&root, l).1).collect();
                    println!("   (looked up {:?})", asked);
                    extra.push(Turn { role: Role::Assistant, text: text.clone(), images: vec![] });
                    extra.push(Turn { role: Role::User, text: format!("(App: results)\n{}", results.join("\n\n")), images: vec![] });
                }
                println!("== {} {:?}: {}", m.id, cue, text.chars().take(300).collect::<String>().replace('\n', " "));
            }
        }
    }

    /// cargo test live_play_review -- --ignored --nocapture   (OUT=a web project)
    #[tokio::test]
    #[ignore]
    async fn live_play_review() {
        let s = crate::data::Store::open().load_settings();
        let part = |provider, id: &str, name: &str| Participant {
            provider, effort: Effort::Low, model_id: id.into(), name: name.into(),
            kind: ModelKind::Chat, vision: true, enabled: true, color: 0,
        };
        let driver = part(Provider::OpenAI, "gpt-6.2-astra", "ChatGPT");
        let reviewer = if std::env::var("GPT_REVIEWS").is_ok() { part(Provider::OpenAI, "gpt-6.2-astra", "ChatGPT") } else { part(Provider::Xai, "grok-4.7", "Grok") };
        let root = std::path::PathBuf::from(std::env::var("OUT").expect("OUT"));
        let mut chat = Chat::new(vec![driver.clone(), reviewer.clone()]);
        chat.project.quick = std::env::var("FULL").is_err();
        chat.workspace = Workspace::Code;
        chat.project.folder = Some(root.clone());
        let as_model = |p: &Participant| Author::Model { provider: p.provider, model_id: p.model_id.clone(), name: p.name.clone(), color: 0 };
        let msg = |author, stage, content: &str| ChatMessage {
            id: crate::data::new_id(), author, content: content.into(), images: vec![], timestamp: 0, error: false, pending: false,
            stage, files: vec![], looked: vec![], earlier: vec![], shot: None, changes: vec![], undone: false, took_ms: None, tokens: None, cost: None,
        };
        chat.messages.push(msg(Author::User, None, &std::env::var("MSG").unwrap_or_else(|_| "Small tidy-up in ui.js: keep the mismatch handling as it is, just make the code a little cleaner.".into())));
        chat.messages.push(msg(as_model(&driver), Some(Stage::Build), "Tidied ui.js; behaviour is unchanged. node --test passes."));
        let mut code = crate::project::snapshot(&root);
        if let Ok(e) = std::env::var("EVIDENCE") {
            code.push_str(&play_evidence(&driver.name, &[std::fs::read_to_string(e).unwrap()]));
        }
        let base = build_request(&chat, &reviewer, "Brett", "", Cue::ReviewCode, &crate::project::list_files(&root), &code);
        let mut extra: Vec<Turn> = Vec::new();
        let mut round_looked = 0usize;
        for round in 0..5 {
            let mut req = base.clone();
            req.turns.extend(extra.iter().cloned());
            req.max_tokens = Some(8000);
            use futures::StreamExt;
            let mut text = String::new();
            let mut stream = std::pin::pin!(crate::api::stream_chat(reviewer.provider, s.key(reviewer.provider).to_string(), reviewer.model_id.clone(), req));
            while let Some(ev) = stream.next().await {
                match ev {
                    crate::api::StreamEvent::Delta(d) => text.push_str(&d),
                    crate::api::StreamEvent::Usage(..) => {}
                    crate::api::StreamEvent::Done => break,
                    crate::api::StreamEvent::Failed(e) => panic!("{e}"),
                }
            }
            let t = final_text(&text);
            let asked = crate::project::parse_lookups(&t);
            println!("===== ROUND {round}: {} lookups", asked.len());
            if asked.is_empty() && only_announces(&t) && std::env::var("RAW").is_ok() {
                println!("--- RAW ({} chars):\n{}\n--- END RAW", text.len(), text.chars().take(3000).collect::<String>());
            }
            if asked.is_empty() && only_announces(&t) && round == 0 {
                println!("--- NUDGED after: {t}");
                extra.push(Turn { role: Role::Assistant, text: t, images: vec![] });
                extra.push(Turn { role: Role::User, text: LOOK_NUDGE.into(), images: vec![] });
                continue;
            }
            if asked.is_empty() && only_announces(&t) && extra.iter().any(|x| x.text == LOOK_NUDGE) && !extra.iter().any(|x| x.text == VERDICT_NOW || x.text.starts_with("(App: you've said twice")) {
                println!("--- PRESSED after: {t}");
                extra.push(Turn { role: Role::Assistant, text: t, images: vec![] });
                extra.push(Turn { role: Role::User, text: press(round_looked == 0, crate::project::detect_check(&root).as_deref()), images: vec![] });
                continue;
            }
            if asked.is_empty() && bare_approval(&t) && !chat.project.quick && round_looked == 0 && !extra.iter().any(|x| x.text == CHECK_FIRST) {
                println!("--- BARE APPROVAL, asked to check first");
                extra.push(Turn { role: Role::Assistant, text: t, images: vec![] });
                extra.push(Turn { role: Role::User, text: CHECK_FIRST.into(), images: vec![] });
                continue;
            }
            if asked.is_empty() { println!("===== REVIEW\n{t}"); break; }
            round_looked += asked.len();
            let mut results = Vec::new();
            for l in &asked {
                match l {
                    crate::project::Lookup::Play(script) => {
                        println!("--- PLAY\n{script}");
                        let (_, r) = crate::project::play(root.clone(), script.clone()).await;
                        println!("--- RESULT\n{}", r.chars().take(700).collect::<String>());
                        results.push(r);
                    }
                    crate::project::Lookup::Run(cmd) => {
                        let r = crate::project::run_command(root.clone(), cmd.clone()).await;
                        println!("--- RUN {cmd} -> {:?}", r.code);
                        results.push(format!("RUN {cmd} -> exit {:?}\n{}", r.code, r.output));
                    }
                    crate::project::Lookup::Ask(q) => {
                        let req = answer_request(&chat, &driver, &reviewer.name, q, "Brett", "", &crate::project::list_files(&root), &crate::project::snapshot(&root));
                        let a = crate::api::complete(driver.provider, s.key(driver.provider).to_string(), driver.model_id.clone(), req).await.unwrap();
                        let a = final_text(&a).trim().to_string();
                        println!("--- ASK {q}\n--- ANSWER {a}");
                        results.push(format!("ASK {}: {q}\n{} answers: {a}", driver.name, driver.name));
                    }
                    other => { let (label, r) = crate::project::run_lookup(&root, other); println!("--- {label}"); results.push(r); }
                }
            }
            extra.push(Turn { role: Role::Assistant, text: t, images: vec![] });
            extra.push(Turn { role: Role::User, text: format!("(App: here's what you asked for. Carry on with your reply.)\n\n{}", results.join("\n\n")), images: vec![] });
        }
    }
}
