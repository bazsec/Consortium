//! Code mode's right-hand panel: the project's files and the decision log.

use super::{SEMIBOLD, truncate};
use crate::app::{App, Message, PanelTab};
use crate::data::{Chat, Decision, Verdict};
use crate::style::{self, Icon, Pal};
use iced::widget::{button, center, column, container, row, scrollable, space, text};
use iced::{Alignment, Color, Element, Font, Length};

pub const WIDTH: f32 = 320.0;

pub fn view<'a>(app: &'a App, chat: &'a Chat, p: Pal) -> Element<'a, Message> {
    let body: Element<'a, Message> = match &chat.project.folder {
        None => no_folder(p),
        Some(folder) => {
            let head = row![
                style::icon(Icon::Folder, 15.0, p.accent),
                column![
                    text(truncate(&crate::project::name(folder), 28)).size(14).font(SEMIBOLD).color(p.text),
                    text(truncate(&folder.display().to_string(), 40)).size(11).color(p.faint),
                ]
                .spacing(1)
                .width(Length::Fill),
                small_button(Icon::Folder, "Open", Message::OpenFolder, p),
                small_button(Icon::Pen, "Change", Message::PickFolder, p),
            ]
            .spacing(8)
            .align_y(Alignment::Center);

            let tabs = row([
                (PanelTab::Files, "Files", app.files.len()),
                (PanelTab::Decisions, "Decisions", chat.project.decisions.len()),
            ]
            .map(|(tab, label, n)| {
                let on = app.panel_tab == tab;
                button(
                    row![
                        text(label).size(12.5).font(SEMIBOLD).color(if on { p.text } else { p.muted }),
                        text(n.to_string()).size(11.5).color(p.faint),
                    ]
                    .spacing(6),
                )
                .padding([5, 10])
                .style(style::option(p, on))
                .on_press(Message::PanelTab(tab))
                .into()
            }))
            .spacing(2);

            let content = match (app.panel_tab, &app.preview) {
                (PanelTab::Files, Some((rel, contents))) => preview(rel, contents, p),
                (PanelTab::Files, None) => files(app, p),
                (PanelTab::Decisions, _) => decisions(chat, p),
            };

            let mut bar = row![container(tabs).padding(3).style(style::panel(p, 12.0)), space::horizontal()]
                .align_y(Alignment::Center);
            if app.panel_tab == PanelTab::Files && app.preview.is_none() {
                bar = bar.push(
                    button(style::icon(Icon::Refresh, 13.0, p.muted))
                        .padding(6)
                        .style(style::ghost(p))
                        .on_press(Message::RefreshFiles),
                );
            }
            column![head, bar, content]
            .spacing(14)
            .into()
        }
    };

    container(body)
        .width(WIDTH)
        .height(Length::Fill)
        .padding([18, 16])
        .style(move |_| container::Style {
            background: Some(p.sidebar.into()),
            border: iced::Border { color: p.border, width: 1.0, radius: 0.0.into() },
            ..Default::default()
        })
        .into()
}

fn small_button<'a>(icon: Icon, label: &'a str, on: Message, p: Pal) -> Element<'a, Message> {
    button(row![style::icon(icon, 12.0, p.muted), text(label).size(11.5)].spacing(5).align_y(Alignment::Center))
        .padding([4, 8])
        .style(style::secondary(p))
        .on_press(on)
        .into()
}

fn no_folder<'a>(p: Pal) -> Element<'a, Message> {
    center(
        column![
            style::icon(Icon::Folder, 34.0, p.accent),
            text("Choose a project folder").size(16).font(SEMIBOLD).color(p.text),
            text("Pick an empty folder for a new game, or an existing project. You can plan without one.")
                .size(12.5)
                .color(p.muted)
                .center(),
            button(text("Choose folder…").size(13).font(SEMIBOLD))
                .padding([8, 14])
                .style(style::primary(p))
                .on_press(Message::PickFolder),
        ]
        .spacing(10)
        .align_x(Alignment::Center),
    )
    .into()
}

fn files<'a>(app: &'a App, p: Pal) -> Element<'a, Message> {
    if app.files.is_empty() {
        return container(text("No files yet. They'll appear here as the project grows.").size(12.5).color(p.faint))
            .padding([8, 4])
            .into();
    }
    scrollable(
        column(app.files.iter().map(|rel| {
            let (dir, file) = match rel.rfind('/') {
                Some(i) => (&rel[..=i], &rel[i + 1..]),
                None => ("", rel.as_str()),
            };
            button(
                row![
                    style::icon(Icon::File, 13.0, p.faint),
                    text(dir).size(12.5).color(p.faint).wrapping(text::Wrapping::None),
                    text(file).size(12.5).color(p.text).wrapping(text::Wrapping::None),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([5, 8])
            .style(style::ghost(p))
            .on_press(Message::OpenFile(rel.clone()))
            .into()
        }))
        .spacing(1),
    )
    .height(Length::Fill)
    .style(style::scroller(p))
    .into()
}

fn preview<'a>(rel: &'a str, contents: &'a str, p: Pal) -> Element<'a, Message> {
    column![
        row![
            button(style::icon(Icon::Back, 13.0, p.muted)).padding(5).style(style::ghost(p)).on_press(Message::CloseFile),
            text(truncate(rel, 34)).size(12.5).font(SEMIBOLD).color(p.text),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
        container(
            scrollable(
                container(text(contents).size(11.5).font(Font::MONOSPACE).color(p.text)).padding(10),
            )
            .direction(scrollable::Direction::Both {
                vertical: scrollable::Scrollbar::default(),
                horizontal: scrollable::Scrollbar::default(),
            })
            .height(Length::Fill)
            .style(style::scroller(p)),
        )
        .style(style::panel(p, 10.0)),
    ]
    .spacing(8)
    .into()
}

fn decisions<'a>(chat: &'a Chat, p: Pal) -> Element<'a, Message> {
    if chat.project.decisions.is_empty() {
        return container(
            text("Nothing decided yet. When the models settle a point, or you pick between two options, it's logged here.")
                .size(12.5)
                .color(p.faint),
        )
        .padding([8, 4])
        .into();
    }
    scrollable(column(chat.project.decisions.iter().rev().map(|d| decision(d, p))).spacing(8))
        .height(Length::Fill)
        .style(style::scroller(p))
        .into()
}

pub fn verdict_color(v: Verdict, p: Pal) -> Color {
    match v {
        Verdict::Adopted => Color::from_rgb8(0x3f, 0xb9, 0x8a),
        Verdict::Kept => Color::from_rgb8(0xd9, 0xa4, 0x41),
        Verdict::Chosen => p.accent,
        Verdict::Agreed => Color::from_rgb8(0x4f, 0x9d, 0xe8),
    }
}

fn decision<'a>(d: &'a Decision, p: Pal) -> Element<'a, Message> {
    let color = verdict_color(d.verdict, p);
    let mut col = column![
        row![
            container(text(d.verdict.label()).size(10.5).font(SEMIBOLD))
                .padding([1, 7])
                .style(style::badge(Color { a: 0.16, ..color }, color)),
            space::horizontal(),
            text(
                chrono::DateTime::from_timestamp_millis(d.at)
                    .map(|t| t.with_timezone(&chrono::Local).format("%b %-d, %-I:%M %p").to_string())
                    .unwrap_or_default()
            )
            .size(10.5)
            .color(p.faint),
        ]
        .align_y(Alignment::Center),
        text(&d.text).size(12.5).color(p.text),
    ]
    .spacing(5);
    if !d.by.is_empty() {
        let who = match d.verdict {
            Verdict::Agreed => format!("Approved by {}", d.by),
            Verdict::Kept => format!("Over {}'s suggestion", d.by),
            Verdict::Chosen => format!("{}'s option", d.by),
            Verdict::Adopted => format!("Suggested by {}", d.by),
        };
        col = col.push(text(who).size(11.5).color(p.muted));
    }
    if !d.why.is_empty() {
        col = col.push(text(&d.why).size(11.5).color(p.faint));
    }
    container(col).width(Length::Fill).padding([10, 12]).style(style::panel(p, 10.0)).into()
}
