//! Turn-taking: who answers, what each model sees, and cleaning up replies.

use crate::api::{ChatRequest, Role, Turn};
use crate::data::{Author, Chat, ModelKind, Participant};

pub const SILENCE: &str = "[SILENCE]";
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
pub fn build_request(chat: &Chat, me: &Participant, user_name: &str, user_bio: &str, nudge: bool) -> ChatRequest {
    let history: Vec<_> = chat.messages.iter().filter(|m| !m.pending && !m.error).collect();
    let history = &history[history.len().saturating_sub(HISTORY_LIMIT)..];
    let image_cutoff = history.len().saturating_sub(IMAGE_HISTORY);

    // Consecutive turns with the same role are merged: many models require
    // alternating user/assistant turns.
    let mut turns: Vec<Turn> = Vec::new();
    for (i, m) in history.iter().enumerate() {
        let (role, text) = match &m.author {
            Author::User => (Role::User, format!("[{user_name}]: {}", m.content)),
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
            Author::Model { name, .. } => (Role::User, format!("[{name}]: {}", m.content)),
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

    if nudge || turns.last().is_none_or(|t| t.role == Role::Assistant) {
        let note = format!(
            "(Moderator: keep the discussion going. Respond to the other participants' latest points, \
             or reply {SILENCE} if you have nothing to add.)"
        );
        match turns.last_mut() {
            Some(last) if last.role == Role::User => {
                last.text.push_str("\n\n");
                last.text.push_str(&note);
            }
            _ => turns.push(Turn { role: Role::User, text: note, images: Vec::new() }),
        }
    }

    ChatRequest {
        system: system_prompt(chat, me, user_name, user_bio),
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

/// Strips `<think>` blocks and a leading "[Name]:" echo from a reply.
pub fn display_text(raw: &str) -> Shown<'_> {
    let mut text = std::borrow::Cow::Borrowed(raw);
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
