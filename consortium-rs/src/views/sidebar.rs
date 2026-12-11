//! Left sidebar: new chat, chat history, profile and settings.

use super::{SEMIBOLD, avatar, logo, truncate};
use crate::app::{App, Message};
use crate::data::Chat;
use crate::style::{self, Icon, Pal};
use iced::widget::{button, column, container, row, scrollable, space, text, tooltip};
use iced::{Alignment, Element, Length};

pub fn view(app: &App, p: Pal) -> Element<'_, Message> {
    let header = row![logo(26.0), text("Consortium").size(16).font(super::BOLD).color(p.text)]
        .spacing(10)
        .align_y(Alignment::Center)
        .padding([4, 6]);

    let new_chat = button(
        row![
            style::icon(Icon::Plus, 15.0, p.text),
            text("New chat").size(13.5).font(SEMIBOLD),
            space::horizontal(),
            text("⌘N").size(11.5).color(p.faint),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([9, 12])
    .style(style::secondary(p))
    .on_press(Message::NewChat);

    let mut pinned: Vec<&Chat> = app.chats.iter().filter(|c| c.pinned).collect();
    let mut recent: Vec<&Chat> = app.chats.iter().filter(|c| !c.pinned).collect();
    pinned.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    recent.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));

    let mut list = column![].spacing(2);
    if !pinned.is_empty() {
        list = list.push(section("Pinned", p));
        for chat in pinned {
            list = list.push(chat_row(app, chat, p));
        }
        list = list.push(space().height(10));
    }
    if !recent.is_empty() {
        list = list.push(section("Recent", p));
        for chat in recent {
            list = list.push(chat_row(app, chat, p));
        }
    }

    let name = if app.settings.user_name.trim().is_empty() { "You" } else { app.settings.user_name.trim() };
    let footer = row![
        avatar(name, p.accent, 30.0),
        text(truncate(name, 18)).size(13.5).font(SEMIBOLD).color(p.text).width(Length::Fill),
        icon_button(if p.dark { Icon::Sun } else { Icon::Moon }, "Toggle theme", Message::ToggleTheme, p),
        icon_button(Icon::Settings, "Settings", Message::OpenSettings, p),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .padding([4, 4]);

    let mut bottom = column![].spacing(10);
    if let Some(banner) = update_banner(app, p) {
        bottom = bottom.push(banner);
    }
    bottom = bottom.push(footer);

    container(
        column![
            header,
            new_chat,
            scrollable(list).height(Length::Fill).style(style::scroller(p)),
            bottom,
        ]
        .spacing(14)
        .padding([16, 12]),
    )
    .width(264)
    .height(Length::Fill)
    .style(move |_| container::Style {
        background: Some(p.sidebar.into()),
        border: iced::Border { color: p.border, width: 0.0, radius: 0.0.into() },
        ..Default::default()
    })
    .into()
}

fn section<'a>(label: &'a str, p: Pal) -> Element<'a, Message> {
    text(label.to_uppercase()).size(10.5).font(SEMIBOLD).color(p.faint).into()
}

fn update_banner<'a>(app: &'a App, p: Pal) -> Option<Element<'a, Message>> {
    use crate::app::Updater;
    let (title, detail, action): (String, String, Option<Message>) = match &app.updater {
        Updater::Available(r) => (
            format!("{} is available", r.version),
            format!("You have {}. Installs and restarts in a few seconds.", crate::update::current()),
            Some(Message::InstallUpdate),
        ),
        Updater::Downloading(v) => (format!("Updating to {v}…"), "Consortium will restart by itself.".into(), None),
        Updater::Failed(e) => ("Update failed".into(), truncate(e, 120), Some(Message::CheckUpdates { manual: true })),
        _ => return None,
    };
    let mut col = column![
        text(title).size(13).font(SEMIBOLD).color(p.text),
        text(detail).size(11.5).color(p.muted),
    ]
    .spacing(4);
    if let Some(action) = action {
        let label = if matches!(app.updater, Updater::Failed(_)) { "Try again" } else { "Update now" };
        col = col.push(
            button(text(label).size(12.5).font(SEMIBOLD))
                .padding([6, 12])
                .style(style::primary(p))
                .on_press(action),
        );
    }
    Some(
        container(col)
            .width(Length::Fill)
            .padding(12)
            .style(move |_| container::Style {
                background: Some(p.surface.into()),
                border: iced::Border { color: p.accent, width: 1.0, radius: 12.0.into() },
                ..Default::default()
            })
            .into(),
    )
}

fn chat_row<'a>(app: &'a App, chat: &'a Chat, p: Pal) -> Element<'a, Message> {
    let selected = app.current.as_deref() == Some(chat.id.as_str());
    let busy = app.is_busy(&chat.id);
    let mut line = row![].spacing(6).align_y(Alignment::Center);
    if busy {
        line = line.push(container(text("")).width(7).height(7).style(style::dot(p.accent)));
    }
    if chat.workspace == crate::data::Workspace::Code {
        line = line.push(style::icon(Icon::Code, 12.0, if selected { p.accent } else { p.faint }));
    }
    line = line.push(
        text(truncate(&chat.title, if selected { 21 } else { 26 }))
            .size(13.5)
            .wrapping(iced::widget::text::Wrapping::None)
            .width(Length::Fill),
    );
    if selected {
        line = line
            .push(
                button(style::icon(Icon::Pin, 13.0, if chat.pinned { p.accent } else { p.faint }))
                    .padding(4)
                    .style(style::ghost(p))
                    .on_press(Message::TogglePin(chat.id.clone())),
            )
            .push(
                button(style::icon(Icon::Trash, 13.0, p.faint))
                    .padding(4)
                    .style(style::danger_ghost(p))
                    .on_press(Message::DeleteChat(chat.id.clone())),
            );
    }
    button(line)
        .width(Length::Fill)
        .padding([if selected { 5 } else { 9 }, 10])
        .style(style::sidebar_item(p, selected))
        .on_press(Message::SelectChat(chat.id.clone()))
        .into()
}

pub fn icon_button<'a>(icon: Icon, tip: &'a str, msg: Message, p: Pal) -> Element<'a, Message> {
    tooltip(
        button(style::icon(icon, 16.0, p.muted)).padding(7).style(style::ghost(p)).on_press(msg),
        container(text(tip).size(12).color(p.text)).padding([4, 8]).style(style::panel(p, 6.0)),
        tooltip::Position::Top,
    )
    .into()
}
