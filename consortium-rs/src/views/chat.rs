//! The conversation: header with participants, messages, composer.

use super::{BOLD, SEMIBOLD, avatar, logo, pill, truncate};
use crate::app::{App, COMPOSER, MESSAGES_SCROLL, Message, PickerTarget};
use crate::conductor::{self, Shown};
use crate::data::{Author, Chat, ChatMessage, ModelKind, ReplyMode};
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

    let body: Element<'_, Message> = if chat.messages.is_empty() {
        empty_state(app, chat, p)
    } else {
        scrollable(
            container(
                column(chat.messages.iter().map(|m| message_view(app, chat, m, p)))
                    .spacing(22)
                    .max_width(CONTENT_WIDTH),
            )
            .center_x(Length::Fill)
            .padding(Padding { top: 28.0, bottom: 28.0, left: 28.0, right: 28.0 }),
        )
        .id(MESSAGES_SCROLL)
        .anchor_bottom()
        .height(Length::Fill)
        .style(style::scroller(p))
        .into()
    };

    column![header(app, chat, busy, p), body, composer(app, chat, busy, p)]
        .width(Length::Fill)
        .height(Length::Fill)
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
            if part.enabled { "In the conversation" } else { "Muted" },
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

    let mut title_row = row![text(truncate(&chat.title, 60)).size(15).font(SEMIBOLD).color(p.text)]
        .spacing(10)
        .align_y(Alignment::Center);
    if busy {
        title_row = title_row.push(pill("Live", p.accent_soft, p.accent));
    }

    container(
        row![
            column![title_row, chips].spacing(10).width(Length::Fill),
            container(mode).padding(3).style(style::panel(p, 12.0)),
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

            let mut meta = row![
                text(name).size(14).font(SEMIBOLD).color(p.text),
                text(truncate(model_id, 48)).size(11.5).color(p.faint),
                space::horizontal(),
            ]
            .spacing(8)
            .align_y(Alignment::Center);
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
                typing(app, "Painting", p)
            } else {
                match (app.rendered.get(&m.id), conductor::display_text(&m.content)) {
                    (_, Shown::Waiting { thinking }) if m.pending => {
                        typing(app, if thinking { "Thinking" } else { "" }, p)
                    }
                    (Some(r), _) => markdown_view(&r.content, p),
                    (None, Shown::Text(t)) => text(t.into_owned()).size(15).color(p.text).into(),
                    (None, Shown::Waiting { .. }) => text("").into(),
                }
            };

            row![
                avatar(name, color, 32.0),
                column![meta, content].spacing(6).width(Length::Fill),
            ]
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

fn typing<'a>(app: &App, label: &'a str, p: Pal) -> Element<'a, Message> {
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
    let placeholder = match enabled {
        0 => "Add a model to start chatting…".to_string(),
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
    let discuss = tooltip(
        button(
            row![style::icon(Icon::Sparkles, 14.0, p.text), text("Discuss").size(13).font(SEMIBOLD)]
                .spacing(6)
                .align_y(Alignment::Center),
        )
        .padding([8, 12])
        .style(style::secondary(p))
        .on_press_maybe((!busy && chat_models >= 2 && !chat.messages.is_empty()).then_some(Message::Discuss)),
        container(text("Let the models respond to each other for a round").size(12).color(p.text))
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
    if !app.attachments.is_empty() {
        inner = inner.push(attachments);
    }
    inner = inner.push(editor).push(
        row![
            attach,
            text("Enter to send · Shift+Enter for a new line").size(11.5).color(p.faint),
            space::horizontal(),
            discuss,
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
