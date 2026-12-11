//! How each model has done in a Code mode project, from the chat itself.

use crate::data::{Author, Chat, IdeaStatus, Stage};

/// One model's record in a project.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Score {
    pub name: String,
    /// Build steps it drove (its first Build reply in each).
    pub builds: u32,
    /// Of those, approved by every reviewer without a fix round.
    pub approved_first: u32,
    /// Blocks its code received.
    pub blocked: u32,
    /// Times a reviewer had to take over from it.
    pub rescued: u32,
    /// Times it took over and fixed someone else's code.
    pub rescues: u32,
    /// Code reviews it wrote that found problems (points or a block).
    pub catches: u32,
    /// Its ideas the driver took.
    pub ideas_taken: u32,
}

fn author(m: &crate::data::ChatMessage) -> Option<&str> {
    match &m.author {
        Author::Model { name, .. } => Some(name),
        Author::User => None,
    }
}

/// Every model's record, best builders first. Undone and failed replies don't count.
pub fn scores(chat: &Chat) -> Vec<Score> {
    let mut out: Vec<Score> = Vec::new();
    fn entry<'a>(out: &'a mut Vec<Score>, name: &str) -> &'a mut Score {
        if let Some(i) = out.iter().position(|s| s.name == name) {
            return &mut out[i];
        }
        out.push(Score { name: name.to_string(), ..Default::default() });
        out.last_mut().expect("just pushed")
    }
    let msgs: Vec<&crate::data::ChatMessage> = chat.messages.iter().filter(|m| !m.error && !m.undone).collect();
    // The builder of the current step, and whether its code has been through a fix round yet.
    let mut builder: Option<String> = None;
    let mut i = 0;
    while i < msgs.len() {
        let m = msgs[i];
        let who = author(m);
        match (m.stage, who) {
            (Some(Stage::Build), Some(who)) => {
                // Several Build replies in a row (Keep building) count as one step each.
                builder = Some(who.to_string());
                entry(&mut out, who).builds += 1;
                // The code review round right after.
                let round: Vec<_> = msgs[i + 1..]
                    .iter()
                    .take_while(|r| matches!(r.stage, Some(Stage::CodeReview | Stage::Approve | Stage::Block)))
                    .collect();
                if !round.is_empty() && round.iter().all(|r| r.stage == Some(Stage::Approve)) {
                    entry(&mut out, who).approved_first += 1;
                }
            }
            (Some(Stage::Fix), Some(who)) => match &builder {
                Some(b) if b != who => {
                    let b = b.clone();
                    entry(&mut out, &b).rescued += 1;
                    entry(&mut out, who).rescues += 1;
                }
                _ => {}
            },
            (Some(Stage::Block), Some(who)) => {
                entry(&mut out, who).catches += 1;
                if let Some(b) = builder.clone() {
                    entry(&mut out, &b).blocked += 1;
                }
            }
            (Some(Stage::CodeReview), Some(who)) => entry(&mut out, who).catches += 1,
            _ => {}
        }
        i += 1;
    }
    for idea in chat.project.ideas.iter().filter(|i| i.status == IdeaStatus::Taken && !i.by.is_empty()) {
        entry(&mut out, &idea.by).ideas_taken += 1;
    }
    out.sort_by_key(|s| std::cmp::Reverse((s.builds > 0, rating(s))));
    out
}

/// A builder's rating out of 100: approved first time counts for, blocks and
/// rescues count against. None until it has built.
pub fn rating_of(s: &Score) -> Option<u32> {
    (s.builds > 0).then(|| rating(s))
}

fn rating(s: &Score) -> u32 {
    if s.builds == 0 {
        return 0;
    }
    let good = s.approved_first as f32 / s.builds as f32;
    let bad = (s.blocked + 2 * s.rescued) as f32 / s.builds as f32;
    ((good - 0.25 * bad).clamp(0.0, 1.0) * 100.0).round() as u32
}

/// Who should drive, if the record says someone other than the current driver
/// would do better: needs at least 2 build steps from each, and a clear lead.
pub fn suggested_driver(chat: &Chat) -> Option<String> {
    let current = chat.driver()?.name.clone();
    let scores = scores(chat);
    let mine = scores.iter().find(|s| s.name == current)?;
    if mine.builds < 2 {
        return None;
    }
    scores
        .iter()
        .filter(|s| s.name != current && s.builds >= 2)
        .filter(|s| chat.participants.iter().any(|p| p.enabled && p.name == s.name))
        .find(|s| rating(s) >= rating(mine) + 25)
        .map(|s| s.name.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::{ChatMessage, Idea, Provider};

    fn msg(name: &str, stage: Stage) -> ChatMessage {
        ChatMessage {
            id: crate::data::new_id(),
            author: Author::Model { provider: Provider::OpenAI, model_id: name.into(), name: name.into(), color: 0 },
            content: String::new(), images: vec![], timestamp: 0, error: false, pending: false,
            stage: Some(stage), files: vec![], looked: vec![], earlier: vec![], shot: None, changes: vec![], undone: false, took_ms: None, tokens: None, cost: None,
        }
    }

    #[test]
    fn scores_from_a_chat() {
        let mut chat = Chat::new(vec![]);
        chat.messages = vec![
            // Step 1: ChatGPT builds, Grok approves first time.
            msg("ChatGPT", Stage::Build),
            msg("Grok", Stage::Approve),
            // Step 2: ChatGPT builds, Grok blocks, ChatGPT fixes, Grok approves.
            msg("ChatGPT", Stage::Build),
            msg("Grok", Stage::Block),
            msg("ChatGPT", Stage::Fix),
            msg("Grok", Stage::Approve),
            // Step 3: ChatGPT gets stuck and Grok takes over.
            msg("ChatGPT", Stage::Build),
            msg("Grok", Stage::Fix),
            msg("ChatGPT", Stage::CodeReview),
        ];
        chat.project.ideas.push(Idea {
            text: "Sound".into(), by: "Grok".into(), status: IdeaStatus::Taken, why: String::new(), source: String::new(), at: 0,
        });
        let s = scores(&chat);
        let gpt = s.iter().find(|x| x.name == "ChatGPT").unwrap();
        let grok = s.iter().find(|x| x.name == "Grok").unwrap();
        assert_eq!((gpt.builds, gpt.approved_first, gpt.blocked, gpt.rescued, gpt.catches), (3, 1, 1, 1, 1));
        assert_eq!((grok.builds, grok.rescues, grok.catches, grok.ideas_taken), (0, 1, 1, 1));
        assert_eq!(rating_of(grok), None);
        // 1/3 approved, minus a quarter of (1 block + 2 for the rescue)/3.
        assert_eq!(rating_of(gpt), Some(8));
    }

    #[test]
    fn suggests_a_better_driver() {
        let part = |name: &str| crate::data::Participant {
            provider: Provider::OpenAI, effort: crate::data::Effort::Low, model_id: name.into(), name: name.into(),
            kind: crate::data::ModelKind::Chat, vision: true, enabled: true, color: 0,
        };
        let mut chat = Chat::new(vec![part("ChatGPT"), part("Grok")]);
        // ChatGPT drives twice and needs rescuing both times; Grok drove twice cleanly earlier.
        chat.messages = vec![
            msg("Grok", Stage::Build), msg("ChatGPT", Stage::Approve),
            msg("Grok", Stage::Build), msg("ChatGPT", Stage::Approve),
            msg("ChatGPT", Stage::Build), msg("Grok", Stage::Fix), msg("ChatGPT", Stage::Approve),
        ];
        assert_eq!(suggested_driver(&chat), None, "ChatGPT has only one build step so far");
        chat.messages.extend([msg("ChatGPT", Stage::Build), msg("Grok", Stage::Fix), msg("ChatGPT", Stage::Approve)]);
        assert_eq!(suggested_driver(&chat).as_deref(), Some("Grok"));
    }
}
