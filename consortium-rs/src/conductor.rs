//! Turn-taking: who answers, what each model sees, and cleaning up replies.

use crate::api::{ChatRequest, Role, Turn};
use crate::data::{Author, Chat, Decision, ModelKind, Participant, Question, Stage, Verdict, Workspace};

pub const SILENCE: &str = "[SILENCE]";
pub const APPROVE: &str = "[APPROVE]";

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
}

impl Cue {
    pub fn stage(self) -> Option<Stage> {
        match self {
            Cue::Reply | Cue::Discuss => None,
            Cue::Plan => Some(Stage::Plan),
            Cue::Critique => Some(Stage::Critique),
            Cue::Respond => Some(Stage::Response),
            Cue::Settle => Some(Stage::Final),
        }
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
            "You are the driver: you plan the work and (later) write the code. {} review your plans. \
             Take their points seriously: adopt what's better, and push back with a reason when you disagree.",
            if reviewers.is_empty() { "No one else".to_string() } else { reviewers.join(", ") }
        )
    } else {
        format!(
            "{driver} is the driver and plans and writes the code. You are a reviewer: your job is to catch \
             mistakes and suggest genuinely better approaches, not to agree politely. Be specific and brief."
        )
    };
    let mut prompt = format!(
        "You are {me}, one of several AI models working together on a coding project in an app called Consortium. \
         The human is {user_name}, who has the final say.\n\n{role}\n\n\
         Messages from others are prefixed with their name in brackets, like [{user_name}]: or [Model — Plan]:. \
         Never put a name prefix on your own reply. Use Markdown.",
        me = me.name,
    );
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

fn cue_note(chat: &Chat, cue: Cue) -> Option<String> {
    let driver = chat.driver().map(|d| d.name.clone()).unwrap_or_else(|| "the driver".into());
    Some(match cue {
        Cue::Reply => return None,
        Cue::Discuss => format!(
            "(Moderator: keep the discussion going. Respond to the other participants' latest points, \
             or reply {SILENCE} if you have nothing to add.)"
        ),
        Cue::Plan => "(Moderator: you're the driver. Before writing any code, propose a short plan for the human's \
             latest request: the approach, the key choices and why, and the files you'd create or change. \
             Under 250 words. Don't write the code yet: the others will review the plan first.)"
            .into(),
        Cue::Critique => format!(
            "(Moderator: review {driver}'s latest plan, on your own. If you would sign off on it as it is, \
             reply with exactly {APPROVE} and nothing else. Otherwise list only concrete, numbered points: \
             what to change, why, and what you'd do instead. No praise, no style nits, at most 4 points.)"
        ),
        Cue::Respond => "(Moderator: answer each reviewer's points: adopt it, or keep your approach and say why \
             in one sentence. Then give the updated plan briefly. Finish with this block, leaving out lines \
             that don't apply:\n\
             DECISIONS:\n\
             - ADOPTED: <the change> | <who suggested it>\n\
             - KEPT: <your approach, over their suggestion> | <who suggested the alternative> | <why>\n\
             QUESTION: <a trade-off you and a reviewer still disagree on> | <option A> (<who wants it>) | <option B> (<who wants it>)\n\
             Only add a QUESTION when the disagreement really matters and the human should decide; at most one.)"
            .into(),
        Cue::Settle => "(Moderator: the human has decided. Restate the final plan in a few short bullet points, \
             reflecting every decision so far. No code yet.)"
            .into(),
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
) -> ChatRequest {
    let code = chat.workspace == Workspace::Code;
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
                } else {
                    m.content.clone()
                };
                (Role::Assistant, text)
            }
            Author::Model { name, .. } if !m.images.is_empty() => {
                (Role::User, format!("[{name}]: (shared a generated image)"))
            }
            Author::Model { name, .. } => match m.stage {
                Some(stage) if code => (Role::User, format!("[{name} — {}]: {}", stage.label(), m.content)),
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

    let note = cue_note(chat, cue).or_else(|| {
        turns.last().is_none_or(|t| t.role == Role::Assistant).then(|| cue_note(chat, Cue::Discuss)).flatten()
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
        system: if code {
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

/// A reviewer's reply that signs off on the plan: Some(any note) or None.
pub fn approval(text: &str) -> Option<String> {
    let t = text.trim();
    let rest = t.strip_prefix(APPROVE).or_else(|| t.strip_suffix(APPROVE))?;
    Some(rest.trim().to_string())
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
            images: vec![], timestamp: 0, error: false, pending: false, stage: None,
        });
        let ask = |chat: &Chat, me: &Participant, cue: Cue| {
            let mut req = build_request(chat, me, "Brett", "", cue, &[]);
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
