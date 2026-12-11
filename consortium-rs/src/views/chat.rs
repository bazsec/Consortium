//! The conversation: header with participants, messages, composer.

use super::{BOLD, SEMIBOLD, avatar, logo, pill, truncate};
use crate::app::{App, COMPOSER, MESSAGES_SCROLL, Message, PickerTarget};
use crate::conductor::{self, Shown};
use crate::data::{Author, Chat, ChatMessage, ModelKind, ReplyMode, Stage, Workspace};
use crate::style::{self, Icon, Pal};
use iced::keyboard::{self, key};
use iced::widget::{
    button, center, column, container, image, markdown, mouse_area, row, scrollable, space, text, text_editor,
    tooltip,
};
use iced::{Alignment, Color, Element, Font, Length, Padding};

const CONTENT_WIDTH: f32 = 820.0;

pub fn view(app: &App, p: Pal) -> Element<'_, Message> {
    let Some(chat) = app.current_chat() else {
        return center(text("No chat selected").color(p.muted)).into();
    };
    let busy = app.is_busy(&chat.id);

    let code = chat.workspace == Workspace::Code;
    let body: Element<'_, Message> = if chat.messages.is_empty() {
        if code { code_empty_state(chat, p) } else { empty_state(app, chat, p) }
    } else {
        let mut list = column(chat.messages.iter().map(|m| message_view(app, chat, m, p)));
        if let Some(q) = chat.project.question.as_ref().filter(|_| code) {
            list = list.push(question_card(q, busy, p));
        }
        if code && !chat.project.blocked.is_empty() {
            list = list.push(block_card(&chat.project.blocked, busy, p));
        }
        if let Some(offer) = app.commit_offers.get(&chat.id).filter(|_| code) {
            list = list.push(commit_card(offer, busy, p));
        }
        if let Some(keep) = app.keep_offers.get(&chat.id).filter(|_| code) {
            list = list.push(keep_card(keep, busy, p));
        }
        if let Some(run) = app.permission.get(&chat.id).and_then(|q| q.front()) {
            list = list.push(permission_card(run, chat, p));
        }
        scrollable(
            container(list.spacing(22).max_width(CONTENT_WIDTH))
            .center_x(Length::Fill)
            .padding(Padding { top: 28.0, bottom: 28.0, left: 28.0, right: 28.0 }),
        )
        .id(MESSAGES_SCROLL)
        .on_scroll(Message::MessagesScrolled)
        .height(Length::Fill)
        .style(style::scroller(p))
        .into()
    };

    let main = column![header(app, chat, busy, p), body, composer(app, chat, busy, p)]
        .width(Length::Fill)
        .height(Length::Fill);
    if code {
        row![main, super::project::view(app, chat, p)].into()
    } else {
        main.into()
    }
}

/// The driver and a reviewer disagree: the human picks.
fn question_card<'a>(q: &'a crate::data::Question, busy: bool, p: Pal) -> Element<'a, Message> {
    let options = column(q.options.iter().enumerate().map(|(i, (option, who))| {
        let mut line = row![text(option).size(14).color(p.text).width(Length::Fill)].spacing(10).align_y(Alignment::Center);
        if !who.is_empty() {
            line = line.push(text(format!("{who}'s pick")).size(11.5).color(p.muted));
        }
        button(line)
            .width(Length::Fill)
            .padding([10, 14])
            .style(style::secondary(p))
            .on_press_maybe((!busy).then_some(Message::Choose(i)))
            .into()
    }))
    .spacing(8);
    container(
        column![
            row![
                style::icon(Icon::Users, 15.0, p.accent),
                text("Your call").size(12).font(SEMIBOLD).color(p.accent),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            text(&q.text).size(16).font(SEMIBOLD).color(p.text),
            options,
            row![
                text("Or type your own answer below.").size(12).color(p.faint),
                space::horizontal(),
                button(text("Let them argue one more round").size(12.5))
                    .padding([6, 10])
                    .style(style::ghost(p))
                    .on_press_maybe((!busy).then_some(Message::AnotherRound)),
            ]
            .align_y(Alignment::Center),
        ]
        .spacing(12),
    )
    .padding(18)
    .style(move |_| container::Style {
        background: Some(p.surface.into()),
        border: iced::Border { color: p.accent, width: 1.0, radius: 14.0.into() },
        ..Default::default()
    })
    .into()
}

fn code_empty_state<'a>(chat: &'a Chat, p: Pal) -> Element<'a, Message> {
    let driver = chat.driver().map(|d| d.name.as_str()).unwrap_or("The driver");
    let reviewers: Vec<&str> = chat.reviewers().iter().map(|r| r.name.as_str()).collect();
    let how = if reviewers.is_empty() {
        format!("{driver} plans on its own. Switch on more models to have them check its work.")
    } else {
        format!("{driver} proposes a plan, then {} check it on their own and suggest better ideas. {driver} answers each point, and you settle any disagreement.", reviewers.join(", "))
    };
    let suggestions = [
        ("Game", "Let's build a small space shooter that runs in the browser: one HTML file, keyboard controls, waves of enemies and a score."),
        ("Game", "Plan a cozy farming game for the browser. Start with the smallest version that's fun to play."),
        ("Review", "Look at this project and suggest the three most valuable improvements."),
    ];
    let cards = row(suggestions.into_iter().map(|(label, prompt)| {
        button(column![text(label).size(12).font(SEMIBOLD).color(p.accent), text(prompt).size(13).color(p.muted)].spacing(6))
            .width(Length::Fill)
            .padding(14)
            .style(style::secondary(p))
            .on_press(Message::Suggest(prompt.to_string()))
            .into()
    }))
    .spacing(10);
    center(
        column![
            style::icon(Icon::Code, 44.0, p.accent),
            text("Build it together").size(28).font(BOLD).color(p.text),
            text(how).size(14.5).color(p.muted).center(),
            text("Click a model's name in the header to switch it off; the driver button picks who leads.")
                .size(13)
                .color(p.faint)
                .center(),
            space().height(12),
            cards,
        ]
        .spacing(10)
        .max_width(CONTENT_WIDTH)
        .align_x(Alignment::Center),
    )
    .padding(28)
    .into()
}

fn header<'a>(app: &'a App, chat: &'a Chat, busy: bool, p: Pal) -> Element<'a, Message> {
    let chips = row(chat.participants.iter().map(|part| {
        let color = style::avatar(part.color);
        let mut label = row![
            container(text("")).width(8).height(8).style(style::dot(if part.enabled { color } else { p.faint })),
            text(truncate(&part.name, 24)).size(12.5).font(SEMIBOLD),
        ]
        .spacing(7)
        .align_y(Alignment::Center);
        let icon_color = if part.enabled { p.muted } else { p.faint };
        if chat.workspace == Workspace::Code && chat.driver().is_some_and(|d| d.key() == part.key()) {
            label = label.push(style::icon(Icon::Pen, 12.0, p.accent));
        }
        if part.vision {
            label = label.push(style::icon(Icon::Eye, 12.0, icon_color));
        }
        let artist = app.artist_for(part.provider, &part.model_id);
        if part.kind == ModelKind::Image || artist.is_some() {
            label = label.push(style::icon(Icon::Image, 12.0, icon_color));
        }
        let tip = format!(
            "{} · {}{}\n{} — click to {}",
            part.model_id,
            part.provider.label(),
            if artist.is_some() { "\nCan make images" } else { "" },
            if chat.workspace == Workspace::Code && chat.driver().is_some_and(|d| d.key() == part.key()) {
                "Driver: plans and writes the code"
            } else if part.enabled {
                "In the conversation"
            } else {
                "Muted"
            },
            if part.enabled { "mute" } else { "unmute" },
        );
        let chip = tooltip(
            button(label)
                .padding([5, 11])
                .style(style::chip(p, part.enabled))
                .on_press(Message::ToggleParticipant(part.key())),
            container(text(tip).size(11.5).color(p.text)).padding([6, 10]).style(style::panel(p, 8.0)),
            tooltip::Position::Bottom,
        );
        if !crate::data::supports_effort(part.provider, part.kind, &part.model_id) {
            return chip.into();
        }
        let effort = tooltip(
            button(
                row![
                    style::icon(Icon::Sparkles, 11.0, if part.enabled { p.accent } else { p.faint }),
                    text(part.effort.label()).size(11.5).font(SEMIBOLD),
                ]
                .spacing(4)
                .align_y(Alignment::Center),
            )
            .padding([5, 9])
            .style(style::chip(p, part.enabled))
            .on_press(Message::CycleEffort(part.key())),
            container(
                text(format!(
                    "Effort: {} — how hard {} thinks before answering.\nHigher is smarter but slower and costs more. Click to change.",
                    part.effort.label(),
                    part.name
                ))
                .size(11.5)
                .color(p.text),
            )
            .padding([6, 10])
            .style(style::panel(p, 8.0)),
            tooltip::Position::Bottom,
        );
        row![chip, effort].spacing(2).into()
    }))
    .spacing(6)
    .wrap();

    let mode = row([(ReplyMode::AllAtOnce, "All at once"), (ReplyMode::Roundtable, "Roundtable")].map(|(m, label)| {
        let on = chat.mode == m;
        button(text(label).size(12.5).font(SEMIBOLD).color(if on { p.text } else { p.muted }))
            .padding([5, 10])
            .style(style::option(p, on))
            .on_press(Message::SetMode(m))
            .into()
    }))
    .spacing(2);

    let manage = button(
        row![style::icon(Icon::Users, 14.0, p.text), text("Models").size(12.5).font(SEMIBOLD)]
            .spacing(6)
            .align_y(Alignment::Center),
    )
    .padding([6, 11])
    .style(style::secondary(p))
    .on_press(Message::OpenPicker(PickerTarget::CurrentChat));

    let workspace = row([(Workspace::Chat, Icon::Chat, "Chat"), (Workspace::Code, Icon::Code, "Code")].map(
        |(w, icon, label)| {
            let on = app.workspace == w;
            button(
                row![
                    style::icon(icon, 13.0, if on { p.accent } else { p.muted }),
                    text(label).size(12.5).font(SEMIBOLD).color(if on { p.text } else { p.muted }),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([5, 10])
            .style(style::option(p, on))
            .on_press(Message::SetWorkspace(w))
            .into()
        },
    ))
    .spacing(2);

    let mut title_row = row![
        container(workspace).padding(3).style(style::panel(p, 12.0)),
        text(truncate(&chat.title, 60)).size(15).font(SEMIBOLD).color(p.text),
    ]
    .spacing(12)
    .align_y(Alignment::Center);
    if busy {
        let label = if chat.workspace == Workspace::Code { app.step_label(&chat.id).unwrap_or("Live") } else { "Live" };
        title_row = title_row.push(pill(label, p.accent_soft, p.accent));
    }
    if !app.settings.groups.is_empty() {
        title_row = title_row.push(project_menu(app, chat, p));
    }

    container(
        row![
            column![title_row, chips].spacing(10).width(Length::Fill),
            if chat.workspace == Workspace::Code { driver_button(chat, busy, p) } else {
                container(mode).padding(3).style(style::panel(p, 12.0)).into()
            },
            manage,
        ]
        .spacing(12)
        .align_y(Alignment::Center),
    )
    .padding([14, 24])
    .style(move |_| container::Style {
        background: Some(p.bg.into()),
        border: iced::Border { color: p.border, width: 1.0, radius: 0.0.into() },
        ..Default::default()
    })
    .into()
}

fn driver_button<'a>(chat: &'a Chat, busy: bool, p: Pal) -> Element<'a, Message> {
    let name = chat.driver().map(|d| d.name.clone()).unwrap_or_else(|| "nobody".into());
    tooltip(
        button(
            row![
                style::icon(Icon::Pen, 13.0, p.accent),
                text("Driver").size(12.5).color(p.muted),
                text(name).size(12.5).font(SEMIBOLD).color(p.text),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding([6, 11])
        .style(style::secondary(p))
        .on_press_maybe((!busy).then_some(Message::CycleDriver)),
        container(
            text("The driver plans and writes the code; everyone else switched on reviews it.\nClick to pick the next model.")
                .size(11.5)
                .color(p.text),
        )
        .padding([6, 10])
        .style(style::panel(p, 8.0)),
        tooltip::Position::Bottom,
    )
    .into()
}

fn empty_state<'a>(_app: &'a App, chat: &'a Chat, p: Pal) -> Element<'a, Message> {
    let names: Vec<&str> = chat.participants.iter().filter(|x| x.enabled).map(|x| x.name.as_str()).collect();
    let who = match names.len() {
        0 => "No models are enabled yet — add some with the Models button.".to_string(),
        1 => format!("{} is ready.", names[0]),
        n => format!("{} models are ready: {}.", n, names.join(", ")),
    };
    let first = chat
        .participants
        .iter()
        .find(|x| x.enabled && x.kind == ModelKind::Chat)
        .map(|x| x.name.split_whitespace().next().unwrap_or("").to_string())
        .unwrap_or_else(|| "Llama".into());

    let suggestions = [
        ("Debate", "What's the most underrated invention of the last 100 years? Argue your pick.".to_string()),
        ("Compare", "Explain how a transformer works in 3 sentences. Then critique each other's explanations.".to_string()),
        ("Mention", format!("@{first} write a haiku about teamwork, then the rest of you rate it.")),
        ("Brainstorm", "Give me 3 weekend project ideas that combine coding and cooking.".to_string()),
    ];
    let cards = row(suggestions.into_iter().map(|(label, prompt)| {
        button(
            column![
                text(label).size(12).font(SEMIBOLD).color(p.accent),
                text(prompt.clone()).size(13).color(p.muted),
            ]
            .spacing(6),
        )
        .width(Length::Fill)
        .padding(14)
        .style(style::secondary(p))
        .on_press(Message::Suggest(prompt))
        .into()
    }))
    .spacing(10);


    center(
        column![
            logo(64.0),
            text("Ask the consortium").size(28).font(BOLD).color(p.text),
            text(who).size(14.5).color(p.muted).center(),
            text("Every enabled model answers. Mention @name to talk to just one, or hit “Discuss” to let them debate.")
                .size(13)
                .color(p.faint)
                .center(),
            space().height(12),
            cards,
        ]
        .spacing(10)
        .max_width(CONTENT_WIDTH)
        .align_x(Alignment::Center),
    )
    .padding(28)
    .into()
}

fn message_view<'a>(app: &'a App, chat: &'a Chat, m: &'a ChatMessage, p: Pal) -> Element<'a, Message> {
    match &m.author {
        Author::User => {
            let mut body = column![].spacing(8).align_x(Alignment::End);
            if !m.images.is_empty() {
                body = body.push(images(&m.images, 220.0));
            }
            if !m.content.is_empty() {
                body = body.push(
                    container(text(&m.content).size(15).color(p.on_accent))
                        .padding([11, 15])
                        .max_width(600)
                        .style(style::bubble(p)),
                );
            }
            row![space::horizontal(), body].into()
        }
        Author::Model { name, color, .. } if m.stage == Some(Stage::Approve) => {
            let color = style::avatar(*color);
            let mut line = row![
                avatar(name, color, 22.0),
                style::icon(Icon::Check, 14.0, super::project::verdict_color(crate::data::Verdict::Adopted, p)),
                text(format!("{name} signs off")).size(13).font(SEMIBOLD).color(p.muted),
            ]
            .spacing(8)
            .align_y(Alignment::Center);
            let kept = crate::conductor::promises(&m.content);
            if !kept.is_empty() {
                line = line.push(text(format!("— all {} plan promises kept", kept.len())).size(13).color(p.faint));
            } else if !m.content.is_empty() {
                line = line.push(text(truncate(&m.content, 120)).size(13).color(p.faint));
            }
            let mut col = column![line].spacing(6);
            if !kept.is_empty() && app.expanded.contains(&m.id) {
                col = col.push(
                    column(kept.iter().map(|(_, k)| {
                        row![style::icon(Icon::Check, 11.0, p.faint), text(k.clone()).size(12).color(p.muted)]
                            .spacing(6)
                            .align_y(Alignment::Center)
                            .into()
                    }))
                    .spacing(3)
                    .padding(Padding { left: 30.0, ..Default::default() }),
                );
            }
            if !kept.is_empty() {
                col = col.push(
                    container(
                        button(text(if app.expanded.contains(&m.id) { "Hide list" } else { "Show list" }).size(11.5).color(p.faint))
                            .padding([1, 4])
                            .style(style::ghost(p))
                            .on_press(Message::ToggleEarlier(m.id.clone())),
                    )
                    .padding(Padding { left: 26.0, ..Default::default() }),
                );
            }
            if let Some(chip) = idea_chip(chat, m, p) {
                col = col.push(container(chip).padding(Padding { left: 30.0, ..Default::default() }));
            }
            container(col).padding(Padding { left: 5.0, ..Default::default() }).into()
        }
        Author::Model { provider, model_id, name, color } => {
            let color = style::avatar(*color);
            let kind = chat
                .participants
                .iter()
                .find(|x| x.provider == *provider && &x.model_id == model_id)
                .map(|x| x.kind);
            let time = chrono::DateTime::from_timestamp_millis(m.timestamp)
                .map(|t| t.with_timezone(&chrono::Local).format("%-I:%M %p").to_string())
                .unwrap_or_default();

            let mut meta = row![text(name).size(14).font(SEMIBOLD).color(p.text)].spacing(8).align_y(Alignment::Center);
            if let Some(stage) = m.stage {
                let tint = match stage {
                    Stage::Critique | Stage::CodeReview => Color::from_rgb8(0xd9, 0xa4, 0x41),
                    Stage::Block => p.danger,
                    Stage::Final => Color::from_rgb8(0x3f, 0xb9, 0x8a),
                    _ => p.accent,
                };
                meta = meta.push(
                    container(text(stage.label()).size(10.5).font(SEMIBOLD))
                        .padding([1, 7])
                        .style(style::badge(Color { a: 0.16, ..tint }, tint)),
                );
                // How long this step took.
                if let Some(ms) = m.took_ms.filter(|_| !m.pending) {
                    let mut line = crate::data::short_duration(ms);
                    if let Some(t) = m.tokens {
                        line.push_str(&format!(" · {}", crate::data::short_tokens(t[0] + t[1])));
                    }
                    if let Some(c) = m.cost {
                        line.push_str(&format!(" · {}", crate::data::short_cost(c)));
                    }
                    meta = meta.push(text(line).size(11.5).color(p.faint));
                }
            }
            meta = meta.push(text(truncate(model_id, 48)).size(11.5).color(p.faint)).push(space::horizontal());
            if !m.pending && !m.error && !m.content.is_empty() {
                meta = meta.push(
                    button(text("Copy").size(11.5))
                        .padding([2, 8])
                        .style(style::ghost(p))
                        .on_press(Message::Copy(m.content.clone())),
                );
            }
            meta = meta.push(text(time).size(11.5).color(p.faint));

            let content: Element<'a, Message> = if m.error {
                container(text(&m.content).size(13.5)).padding([10, 14]).style(style::error_box(p)).into()
            } else if !m.images.is_empty() {
                images(&m.images, 380.0)
            } else if m.pending && (kind == Some(ModelKind::Image) || app.painting.contains(&m.id)) {
                typing(app, "Painting".into(), p)
            } else {
                let activity = app.activity.get(&m.id).filter(|_| m.pending);
                let label = activity.map(|(since, a)| a.label(*since));
                let body: Element<'a, Message> = match (app.rendered.get(&m.id), conductor::display_text(&m.content)) {
                    (_, Shown::Waiting { thinking }) if m.pending => {
                        let fallback = if thinking { "Thinking" } else { "" };
                        typing(app, label.clone().unwrap_or_else(|| fallback.into()), p)
                    }
                    (Some(r), _) => markdown_view(&r.content, p),
                    (None, Shown::Text(t)) => text(t.into_owned()).size(15).color(p.text).into(),
                    (None, Shown::Waiting { .. }) => text("").into(),
                };
                // While it runs commands or waits for an OK, say so under what it wrote.
                match activity {
                    Some((since, a @ (crate::app::Activity::Running(_) | crate::app::Activity::WaitingForOk)))
                        if !matches!(conductor::display_text(&m.content), Shown::Waiting { .. }) =>
                    {
                        column![body, typing(app, a.label(*since), p)].spacing(4).into()
                    }
                    Some((since, a)) if since.elapsed().as_secs() >= 5
                        && !matches!(conductor::display_text(&m.content), Shown::Waiting { .. }) =>
                    {
                        column![body, text(a.label(*since)).size(11.5).color(p.faint)].spacing(4).into()
                    }
                    _ => body,
                }
            };

            let mut body = column![meta].spacing(6).width(Length::Fill);
            if !m.earlier.is_empty() {
                body = body.push(earlier_rounds(m, app.expanded.contains(&m.id), p));
            }
            if !m.looked.is_empty() {
                body = body.push(
                    row![
                        style::icon(Icon::Eye, 12.0, p.faint),
                        text(truncate(&m.looked.join("  ·  "), 160)).size(12).color(p.faint),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                );
            }
            body = body.push(content);
            if !m.files.is_empty() {
                body = body.push(written_files(m, app.is_busy(&chat.id), p));
            }
            if let Some(shot) = m.shot.as_ref().filter(|s| s.is_file()) {
                body = body.push(
                    column![
                        row![style::icon(Icon::Eye, 12.0, p.faint), text("What it looks like").size(12).color(p.faint)]
                            .spacing(6)
                            .align_y(Alignment::Center),
                        images(std::slice::from_ref(shot), 380.0),
                    ]
                    .spacing(6),
                );
            }
            if let Some(chip) = idea_chip(chat, m, p) {
                body = body.push(chip);
            }
            let decided: Vec<_> = chat.project.decisions.iter().filter(|d| d.source == m.id).collect();
            if !decided.is_empty() {
                body = body.push(
                    column(decided.into_iter().map(|d| {
                        let tint = super::project::verdict_color(d.verdict, p);
                        let mut line = row![
                            container(text(d.verdict.label()).size(10.5).font(SEMIBOLD))
                                .padding([1, 7])
                                .style(style::badge(Color { a: 0.16, ..tint }, tint)),
                            text(&d.text).size(13).color(p.text).width(Length::Fill),
                        ]
                        .spacing(8);
                        if !d.by.is_empty() {
                            line = line.push(text(&d.by).size(12).color(p.muted));
                        }
                        line.into()
                    }))
                    .spacing(6)
                    .padding([10, 12]),
                );
            }
            row![avatar(name, color, 32.0), body]
            .spacing(14)
            .into()
        }
    }
}

fn markdown_view<'a>(content: &'a markdown::Content, p: Pal) -> Element<'a, Message> {
    let mut md_style = markdown::Style::from_palette(iced::theme::Palette {
        background: p.bg,
        text: p.text,
        primary: p.accent,
        success: p.accent,
        warning: p.accent,
        danger: p.danger,
    });
    md_style.inline_code_highlight.background = p.raised.into();
    md_style.inline_code_color = if p.dark { Color::from_rgb8(0xf0, 0xb4, 0x8a) } else { Color::from_rgb8(0xb0, 0x4a, 0x1a) };
    md_style.inline_code_padding = Padding::from([1, 4]);
    md_style.link_color = p.accent;
    let mut settings = markdown::Settings::with_text_size(15, md_style);
    settings.code_size = 13.0.into();
    settings.h1_size = 22.0.into();
    settings.h2_size = 19.0.into();
    settings.h3_size = 17.0.into();
    settings.spacing = 12.0.into();
    container(markdown::view(content.items(), settings).map(Message::Link))
        .style(move |_| container::Style { text_color: Some(p.text), ..Default::default() })
        .into()
}

fn typing<'a>(app: &App, label: String, p: Pal) -> Element<'a, Message> {
    let dots = row((0..3).map(|i| {
        let active = app.tick % 3 == i;
        container(text(""))
            .width(7)
            .height(7)
            .style(style::dot(Color { a: if active { 0.95 } else { 0.3 }, ..p.muted }))
            .into()
    }))
    .spacing(5);
    let mut r = row![dots].spacing(10).align_y(Alignment::Center).padding([8, 0]);
    if !label.is_empty() {
        r = r.push(text(format!("{label}…")).size(13).color(p.faint));
    }
    r.into()
}

fn images<'a>(paths: &'a [std::path::PathBuf], width: f32) -> Element<'a, Message> {
    row(paths.iter().map(|path| {
        mouse_area(
            image(image::Handle::from_path(path))
                .width(if paths.len() > 1 { width * 0.6 } else { width })
                .border_radius(12),
        )
        .interaction(iced::mouse::Interaction::Pointer)
        .on_press(Message::OpenImage(path.clone()))
        .into()
    }))
    .spacing(8)
    .wrap()
    .into()
}

fn composer<'a>(app: &'a App, chat: &'a Chat, busy: bool, p: Pal) -> Element<'a, Message> {
    let enabled = chat.participants.iter().filter(|x| x.enabled).count();
    let code = chat.workspace == Workspace::Code;
    let placeholder = match enabled {
        0 => "Add a model to start chatting…".to_string(),
        _ if code => match (chat.driver(), chat.reviewers().len()) {
            (Some(d), 0) => format!("Describe what to build — {} plans it…", d.name),
            (Some(d), n) => format!("Describe what to build — {} plans, {n} review…", d.name),
            (None, _) => "Switch on a chat model to drive…".to_string(),
        },
        1 => "Message the model…".to_string(),
        n => format!("Message all {n} models — or @mention one…"),
    };

    let editor = text_editor(&app.composer)
        .id(COMPOSER)
        .placeholder(placeholder)
        .on_action(Message::Composer)
        .size(15)
        .padding([6, 4])
        .height(Length::Shrink)
        .min_height(28)
        .max_height(220)
        .style(style::editor(p))
        .key_binding(|press| {
            let focused = matches!(press.status, text_editor::Status::Focused { .. });
            if focused
                && matches!(press.key, keyboard::Key::Named(key::Named::Enter))
                && !press.modifiers.shift()
                && !press.modifiers.alt()
            {
                return Some(text_editor::Binding::Custom(Message::Send));
            }
            text_editor::Binding::from_key_press(press)
        });

    let mut attachments = row![].spacing(8);
    for (i, path) in app.attachments.iter().enumerate() {
        attachments = attachments.push(iced::widget::stack![
            image(image::Handle::from_path(path)).width(64).height(64).content_fit(iced::ContentFit::Cover).border_radius(10),
            container(
                button(style::icon(Icon::X, 10.0, Color::WHITE))
                    .padding(3)
                    .style(move |_, _| button::Style {
                        background: Some(Color::from_rgba(0.0, 0.0, 0.0, 0.65).into()),
                        border: iced::border::rounded(999),
                        ..Default::default()
                    })
                    .on_press(Message::RemoveAttachment(i)),
            )
            .width(64)
            .align_x(Alignment::End)
            .padding(4),
        ]);
    }

    let can_send = !busy && enabled > 0 && (!app.composer.text().trim().is_empty() || !app.attachments.is_empty());
    let send: Element<'a, Message> = if busy {
        button(
            row![style::icon(Icon::Stop, 12.0, p.text), text("Stop").size(13).font(SEMIBOLD)]
                .spacing(6)
                .align_y(Alignment::Center),
        )
        .padding([8, 12])
        .style(style::stop(p))
        .on_press(Message::Stop)
        .into()
    } else {
        button(style::icon(Icon::Send, 16.0, p.on_accent))
            .padding(9)
            .style(style::primary(p))
            .on_press_maybe(can_send.then_some(Message::Send))
            .into()
    };

    let chat_models = chat.participants.iter().filter(|x| x.enabled && x.kind == ModelKind::Chat).count();
    let has_plan = chat.messages.iter().any(|m| m.stage.is_some());
    let built = chat.messages.iter().any(|m| !m.files.is_empty());
    let (label, tip, action) = if code {
        (
            if built { "Keep building" } else { "Build it" },
            if built {
                "The driver builds the next part of the plan into the folder, then the others review the code"
            } else {
                "The driver writes the agreed plan into the project folder, then the others review the code"
            },
            (!busy && has_plan).then_some(Message::Build),
        )
    } else {
        (
            "Discuss",
            "Let the models respond to each other for a round",
            (!busy && chat_models >= 2 && !chat.messages.is_empty()).then_some(Message::Discuss),
        )
    };
    let discuss = tooltip(
        button(
            row![style::icon(Icon::Sparkles, 14.0, p.text), text(label).size(13).font(SEMIBOLD)]
                .spacing(6)
                .align_y(Alignment::Center),
        )
        .padding([8, 12])
        .style(style::secondary(p))
        .on_press_maybe(action),
        container(text(tip).size(12).color(p.text))
            .padding([5, 9])
            .style(style::panel(p, 8.0)),
        tooltip::Position::Top,
    );

    let attach = tooltip(
        button(style::icon(Icon::Paperclip, 17.0, p.muted))
            .padding(8)
            .style(style::ghost(p))
            .on_press(Message::PickAttachments),
        container(text("Attach images (or drop them here)").size(12).color(p.text))
            .padding([5, 9])
            .style(style::panel(p, 8.0)),
        tooltip::Position::Top,
    );

    let mut inner = column![].spacing(10);
    // Notes sent mid-step, waiting for the model working to see them.
    if let Some(notes) = app.notes.get(&chat.id).filter(|n| !n.is_empty()) {
        inner = inner.push(
            column(notes.iter().enumerate().map(|(i, n)| {
                row![
                    container(text("Queued").size(10.5).font(SEMIBOLD))
                        .padding([1, 7])
                        .style(style::badge(p.accent_soft, p.accent)),
                    text(truncate(n, 140)).size(13).color(p.muted).width(Length::Fill),
                    button(style::icon(Icon::X, 10.0, p.faint))
                        .padding(3)
                        .style(style::ghost(p))
                        .on_press(Message::DropNote(i)),
                ]
                .spacing(8)
                .align_y(Alignment::Center)
                .into()
            }))
            .spacing(4),
        );
    }
    if !app.attachments.is_empty() {
        inner = inner.push(attachments);
    }
    let steering = busy && code && app.is_reviewing(&chat.id);
    let hint = if steering {
        "Enter to add a note — the model working sees it at its next step"
    } else {
        "Enter to send · Shift+Enter for a new line"
    };
    let queue: Element<'a, Message> = if steering {
        button(text("Add note").size(13).font(SEMIBOLD))
            .padding([8, 12])
            .style(style::secondary(p))
            .on_press_maybe((!app.composer.text().trim().is_empty()).then_some(Message::Send))
            .into()
    } else {
        space::horizontal().width(0).into()
    };
    inner = inner.push(editor).push(
        row![
            attach,
            text(hint).size(11.5).color(p.faint),
            space::horizontal(),
            discuss,
            queue,
            send,
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    );

    container(
        container(inner)
            .padding(Padding { top: 12.0, bottom: 10.0, left: 14.0, right: 10.0 })
            .max_width(CONTENT_WIDTH)
            .style(move |_| container::Style {
                background: Some(p.surface.into()),
                border: iced::Border { color: p.border, width: 1.0, radius: 18.0.into() },
                shadow: iced::Shadow {
                    color: Color::from_rgba(0.0, 0.0, 0.0, if p.dark { 0.35 } else { 0.08 }),
                    offset: iced::Vector::new(0.0, 6.0),
                    blur_radius: 24.0,
                },
                ..Default::default()
            }),
    )
    .center_x(Length::Fill)
    .padding(Padding { top: 4.0, bottom: 20.0, left: 24.0, right: 24.0 })
    .into()
}

#[allow(dead_code)]
const MONO: Font = Font::MONOSPACE;

/// One entry in the "move to project" dropdown.
#[derive(Debug, Clone, PartialEq, Eq)]
struct GroupChoice {
    id: Option<String>,
    name: String,
}

impl std::fmt::Display for GroupChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.name)
    }
}

fn project_menu<'a>(app: &'a App, chat: &'a Chat, p: Pal) -> Element<'a, Message> {
    let mut choices = vec![GroupChoice { id: None, name: "No project".into() }];
    choices.extend(app.settings.groups.iter().map(|g| GroupChoice { id: Some(g.id.clone()), name: g.name.clone() }));
    let selected = choices.iter().find(|c| c.id == chat.group).cloned();
    row![
        style::icon(Icon::Folder, 13.0, if chat.group.is_some() { p.accent } else { p.faint }),
        iced::widget::pick_list(choices, selected, |c: GroupChoice| Message::MoveChat(c.id))
            .text_size(12.5)
            .padding([4, 8])
            .style(style::dropdown(p))
            .menu_style(style::dropdown_menu(p)),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .into()
}

/// The files a build reply saved, each opening in the side panel.
fn written_files<'a>(m: &'a ChatMessage, busy: bool, p: Pal) -> Element<'a, Message> {
    let files = &m.files;
    let green = super::project::verdict_color(crate::data::Verdict::Adopted, p);
    let list = column(files.iter().map(|f| {
        let mut line = row![style::icon(Icon::File, 13.0, p.muted), text(f).size(13).font(Font::MONOSPACE).color(p.text)]
            .spacing(8)
            .align_y(Alignment::Center);
        if let Some(c) = m.changes.iter().find(|c| &c.path == f) {
            if c.backup.is_none() {
                line = line.push(text("new").size(11.5).color(p.faint));
            }
            if c.added > 0 {
                line = line.push(text(format!("+{}", c.added)).size(11.5).font(Font::MONOSPACE).color(green));
            }
            if c.removed > 0 {
                line = line.push(text(format!("−{}", c.removed)).size(11.5).font(Font::MONOSPACE).color(p.danger));
            }
        }
        button(line)
            .padding([4, 8])
            .style(style::ghost(p))
            .on_press(Message::OpenDiff { message_id: m.id.clone(), path: f.clone() })
            .into()
    }))
    .spacing(1);
    container(
        column![
            {
                let n = files.len();
                let plural = if n == 1 { "" } else { "s" };
                let mut head = row![
                    if m.undone {
                        style::icon(Icon::Back, 13.0, p.faint)
                    } else {
                        style::icon(Icon::Check, 13.0, super::project::verdict_color(crate::data::Verdict::Adopted, p))
                    },
                    text(if m.undone { format!("Undone: {n} file{plural} put back") } else { format!("Saved {n} file{plural} to the project") })
                        .size(12)
                        .font(SEMIBOLD)
                        .color(p.muted),
                    space::horizontal(),
                ]
                .spacing(8)
                .align_y(Alignment::Center);
                if !m.undone && !m.changes.is_empty() {
                    head = head.push(tooltip(
                        button(
                            row![style::icon(Icon::Back, 12.0, p.muted), text("Undo").size(12)]
                                .spacing(5)
                                .align_y(Alignment::Center),
                        )
                        .padding([3, 9])
                        .style(style::ghost(p))
                        .on_press_maybe((!busy).then(|| Message::Undo(m.id.clone()))),
                        container(text("Put these files back as they were before this step (later steps are undone too)").size(12).color(p.text))
                            .padding([5, 9])
                            .style(style::panel(p, 8.0)),
                        tooltip::Position::Top,
                    ));
                }
                head
            },
            list,
        ]
        .spacing(6),
    )
    .padding([10, 10])
    .width(Length::Fill)
    .style(style::panel(p, 12.0))
    .into()
}

/// A model wants to run commands: the human allows or denies them.
fn permission_card<'a>(run: &'a crate::app::PendingRun, chat: &'a Chat, p: Pal) -> Element<'a, Message> {
    use crate::app::Allow;
    let rules: Option<Vec<String>> = run.commands.iter().map(|c| crate::project::allow_rule(c)).collect();
    let folder = chat.project.folder.as_deref().map(crate::project::name).unwrap_or_default();
    let commands = column(run.commands.iter().map(|c| {
        container(text(format!("$ {c}")).size(13).font(Font::MONOSPACE).color(p.text))
            .padding([8, 10])
            .width(Length::Fill)
            .style(style::panel(p, 8.0))
            .into()
    }))
    .spacing(6);
    let mut buttons = row![
        button(text("Allow once").size(13).font(SEMIBOLD))
            .padding([7, 14])
            .style(style::primary(p))
            .on_press(Message::AllowRun(Allow::Once)),
    ]
    .spacing(8)
    .align_y(Alignment::Center);
    if let Some(rules) = rules {
        buttons = buttons.push(
            button(text(format!("Always allow {}", rules.join(", "))).size(13))
                .padding([7, 14])
                .style(style::secondary(p))
                .on_press(Message::AllowRun(Allow::Always)),
        );
    }
    buttons = buttons.push(space::horizontal()).push(
        button(text("Don't run").size(13))
            .padding([7, 14])
            .style(style::danger_ghost(p))
            .on_press(Message::AllowRun(Allow::Deny)),
    );
    container(
        column![
            row![
                style::icon(Icon::Code, 15.0, p.accent),
                text(format!(
                    "{} wants to run {} in {folder}",
                    run.name,
                    if run.commands.len() == 1 { "a command" } else { "some commands" }
                ))
                .size(14)
                .font(SEMIBOLD)
                .color(p.text),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            commands,
            buttons,
        ]
        .spacing(12),
    )
    .padding(18)
    .style(move |_| container::Style {
        background: Some(p.surface.into()),
        border: iced::Border { color: p.accent, width: 1.0, radius: 14.0.into() },
        ..Default::default()
    })
    .into()
}

/// Reviewers still block the code after the fix rounds: the human decides.
/// After an approved build in a git project: commit the team's files.
/// Offers to turn the checks a reviewer ran into the project's tests.
fn keep_card<'a>(keep: &'a crate::app::KeepOffer, busy: bool, p: Pal) -> Element<'a, Message> {
    let n = keep.checks.len();
    let title = format!("Keep {}'s {} as tests", keep.reviewer, if n == 1 { "check".to_string() } else { format!("{n} checks") });
    let first = keep.checks[0].lines().next().unwrap_or("");
    container(
        row![
            style::icon(Icon::Check, 15.0, p.accent),
            column![
                text(title).size(13.5).font(SEMIBOLD).color(p.text),
                text(format!("Edge cases {} tried during review, e.g. {}", keep.reviewer, truncate(first, 70))).size(12).color(p.faint),
            ]
            .spacing(2)
            .width(Length::Fill),
            button(text("Keep as tests").size(13).font(SEMIBOLD))
                .padding([7, 14])
                .style(style::primary(p))
                .on_press_maybe((!busy).then_some(Message::KeepChecks)),
            button(text("Not now").size(13)).padding([7, 12]).style(style::ghost(p)).on_press(Message::SkipKeep),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    )
    .padding([12, 16])
    .style(move |_| container::Style {
        background: Some(p.surface.into()),
        border: iced::Border { color: p.border, width: 1.0, radius: 14.0.into() },
        ..Default::default()
    })
    .into()
}

fn commit_card<'a>(offer: &'a crate::app::CommitOffer, busy: bool, p: Pal) -> Element<'a, Message> {
    let files = if offer.paths.len() <= 4 {
        offer.paths.join(", ")
    } else {
        format!("{}, and {} more", offer.paths[..3].join(", "), offer.paths.len() - 3)
    };
    container(
        row![
            style::icon(Icon::Check, 15.0, p.accent),
            column![
                text(format!("Commit to git: \u{201c}{}\u{201d}", truncate(&offer.message, 80))).size(13.5).font(SEMIBOLD).color(p.text),
                text(files).size(12).color(p.faint),
            ]
            .spacing(2)
            .width(Length::Fill),
            button(text("Commit").size(13).font(SEMIBOLD))
                .padding([7, 14])
                .style(style::primary(p))
                .on_press_maybe((!busy).then_some(Message::Commit)),
            button(text("Not now").size(13)).padding([7, 12]).style(style::ghost(p)).on_press(Message::SkipCommit),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    )
    .padding([12, 16])
    .style(move |_| container::Style {
        background: Some(p.surface.into()),
        border: iced::Border { color: p.border, width: 1.0, radius: 14.0.into() },
        ..Default::default()
    })
    .into()
}

fn block_card<'a>(blocked: &'a [(String, String)], busy: bool, p: Pal) -> Element<'a, Message> {
    use crate::app::BlockChoice;
    let reasons = column(blocked.iter().map(|(who, why)| {
        column![
            text(format!("{who} blocks")).size(12.5).font(SEMIBOLD).color(p.danger),
            text(truncate(why, 600)).size(13.5).color(p.text),
        ]
        .spacing(4)
        .into()
    }))
    .spacing(10);
    container(
        column![
            row![
                style::icon(Icon::X, 15.0, p.danger),
                text("Still blocked after two rounds of fixes").size(14).font(SEMIBOLD).color(p.text),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            reasons,
            row![
                button(text("Fix again").size(13).font(SEMIBOLD))
                    .padding([7, 14])
                    .style(style::primary(p))
                    .on_press_maybe((!busy).then_some(Message::ResolveBlock(BlockChoice::FixAgain))),
                button(text("Keep it anyway").size(13))
                    .padding([7, 14])
                    .style(style::secondary(p))
                    .on_press_maybe((!busy).then_some(Message::ResolveBlock(BlockChoice::Keep))),
                space::horizontal(),
                button(text("Undo this step").size(13))
                    .padding([7, 14])
                    .style(style::danger_ghost(p))
                    .on_press_maybe((!busy).then_some(Message::ResolveBlock(BlockChoice::Undo))),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            text("Or type what you want instead below.").size(12).color(p.faint),
        ]
        .spacing(12),
    )
    .padding(18)
    .style(move |_| container::Style {
        background: Some(p.surface.into()),
        border: iced::Border { color: p.danger, width: 1.0, radius: 14.0.into() },
        ..Default::default()
    })
    .into()
}

/// What a reply said before it looked things up and carried on, in a muted
/// column above its latest text. Long ones are folded.
fn earlier_rounds<'a>(m: &'a ChatMessage, open: bool, p: Pal) -> Element<'a, Message> {
    const FOLD: usize = 280;
    let long = m.earlier.iter().map(|t| t.chars().count()).sum::<usize>() > FOLD;
    let rounds = column(m.earlier.iter().map(|t| {
        let shown = if long && !open { truncate(t, FOLD / m.earlier.len().max(1)) } else { t.clone() };
        text(shown).size(13.5).color(p.muted).into()
    }))
    .spacing(8);
    let mut col = column![rounds].spacing(4);
    if long {
        col = col.push(
            button(text(if open { "Show less" } else { "Show more" }).size(12).color(p.faint))
                .padding([2, 0])
                .style(style::ghost(p))
                .on_press(Message::ToggleEarlier(m.id.clone())),
        );
    }
    container(col)
        .padding(iced::Padding { left: 12.0, ..Default::default() })
        .into()
}

/// The idea a reviewer pitched in this message, and where it stands.
fn idea_chip<'a>(chat: &'a Chat, m: &ChatMessage, p: Pal) -> Option<Element<'a, Message>> {
    let (index, idea) = chat.project.ideas.iter().enumerate().find(|(_, i)| i.source == m.id)?;
    let tint = idea_color(idea.status, p);
    let mut line = row![
        style::icon(Icon::Sparkles, 13.0, tint),
        text("Idea").size(12).font(SEMIBOLD).color(tint),
        text(&idea.text).size(13).color(p.text).width(Length::Fill),
    ]
    .spacing(7)
    .align_y(Alignment::Center);
    if idea.status != crate::data::IdeaStatus::Open {
        line = line.push(
            container(text(idea.status.label()).size(10.5).font(SEMIBOLD))
                .padding([1, 7])
                .style(style::badge(Color { a: 0.16, ..tint }, tint)),
        );
    } else if !m.pending {
        // One click from where it was said: build it next, or drop it.
        use crate::app::IdeaAction;
        line = line
            .push(
                button(text("Build next").size(11.5))
                    .padding([2, 8])
                    .style(style::secondary(p))
                    .on_press(Message::Idea(index, IdeaAction::BuildNext)),
            )
            .push(
                button(style::icon(Icon::X, 11.0, p.faint))
                    .padding([3, 5])
                    .style(style::ghost(p))
                    .on_press(Message::Idea(index, IdeaAction::Drop)),
            );
    }
    Some(container(line).padding([6, 10]).style(style::panel(p, 10.0)).into())
}

pub fn idea_color(status: crate::data::IdeaStatus, p: Pal) -> Color {
    use crate::data::IdeaStatus;
    match status {
        IdeaStatus::Open => Color::from_rgb8(0xb0, 0x8c, 0xf0),
        IdeaStatus::Taken => super::project::verdict_color(crate::data::Verdict::Adopted, p),
        IdeaStatus::Later => Color::from_rgb8(0x4f, 0x9d, 0xe8),
        IdeaStatus::Declined => p.faint,
    }
}
