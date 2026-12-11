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
                run_button(app, chat, folder, p),
                small_button(Icon::Folder, "Open", Message::OpenFolder, p),
                small_button(Icon::Pen, "Change", Message::PickFolder, p),
            ]
            .spacing(8)
            .align_y(Alignment::Center);

            let tabs = row([
                (PanelTab::Files, "Files", app.files.len()),
                (PanelTab::Decisions, "Decisions", chat.project.decisions.len() + chat.project.ideas.len()),
                (PanelTab::Terminal, "Terminal", app.terminal.get(&chat.id).map_or(0, Vec::len)),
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
                (PanelTab::Files, _) if app.diff_view.is_some() => {
                    let (rel, rows) = app.diff_view.as_ref().expect("checked");
                    diff_view(rel, rows.as_deref(), p)
                }
                (PanelTab::Files, Some((rel, contents))) => preview(rel, contents, p),
                (PanelTab::Files, None) => files(app, p),
                (PanelTab::Decisions, _) => decisions(chat, p),
                (PanelTab::Terminal, _) => terminal(app, chat, p),
            };

            let mut bar = row![container(tabs).padding(3).style(style::panel(p, 12.0)), space::horizontal()]
                .align_y(Alignment::Center);
            if app.panel_tab == PanelTab::Files && app.preview.is_none() && app.diff_view.is_none() {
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

/// ▶ Run, or ■ Stop while the project runs; the tooltip names what runs.
fn run_button<'a>(app: &App, chat: &Chat, folder: &std::path::Path, p: Pal) -> Element<'a, Message> {
    if app.project_running(&chat.id) {
        return small_button(Icon::Stop, "Stop", Message::StopProject, p);
    }
    let target = crate::project::detect_run(folder);
    let tip = target.as_ref().map_or("Not sure how to run this yet".to_string(), |t| t.label());
    let ok = verdict_color(Verdict::Adopted, p);
    let b = button(row![style::icon(Icon::Play, 12.0, ok), text("Run").size(11.5)].spacing(5).align_y(Alignment::Center))
        .padding([4, 8])
        .style(style::secondary(p))
        .on_press_maybe(target.map(|_| Message::RunProject));
    iced::widget::tooltip(b, container(text(tip).size(11.5).font(Font::MONOSPACE)).padding([4, 8]).style(style::panel(p, 8.0)), iced::widget::tooltip::Position::Bottom).into()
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
                    space::horizontal(),
                    // Changed since the last commit.
                    text(if app.changed.contains(rel) { "●" } else { "" }).size(9).color(p.accent),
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
        .spacing(1)
        .push(match app.git {
            crate::app::GitState::Repo if !app.commits.is_empty() => commits(app, p),
            crate::app::GitState::Repo => container(
                text("Git: no commits yet. Approved builds will offer one.").size(11.5).color(p.faint),
            )
            .padding(iced::Padding { top: 18.0, left: 8.0, right: 8.0, bottom: 4.0 })
            .into(),
            crate::app::GitState::Untracked => container(
                button(text("Track changes with git").size(12).color(p.muted))
                    .padding([4, 8])
                    .style(style::ghost(p))
                    .on_press(Message::TrackWithGit),
            )
            .padding(iced::Padding { top: 14.0, left: 4.0, right: 4.0, bottom: 4.0 })
            .into(),
            crate::app::GitState::Other => Element::from(space::vertical().height(0)),
        }),
    )
    .height(Length::Fill)
    .style(style::scroller(p))
    .into()
}

/// The project's latest git commits, under its files.
fn commits<'a>(app: &'a App, p: Pal) -> Element<'a, Message> {
    column(
        std::iter::once(text("Recent commits").size(12).font(SEMIBOLD).color(p.muted).into()).chain(app.commits.iter().map(
            |(id, subject, when)| {
                row![
                    text(id).size(11.5).font(Font::MONOSPACE).color(p.faint),
                    text(truncate(subject, 44)).size(12.5).color(p.text).width(Length::Fill).wrapping(text::Wrapping::None),
                    text(when).size(11).color(p.faint),
                ]
                .spacing(8)
                .align_y(Alignment::Center)
                .into()
            },
        )),
    )
    .spacing(5)
    .padding(iced::Padding { top: 18.0, left: 8.0, right: 8.0, bottom: 4.0 })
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

fn diff_view<'a>(rel: &'a str, rows: Option<&'a [crate::diff::Row]>, p: Pal) -> Element<'a, Message> {
    use crate::diff::Row;
    let green = verdict_color(Verdict::Adopted, p);
    let head = row![
        button(style::icon(Icon::Back, 13.0, p.muted)).padding(5).style(style::ghost(p)).on_press(Message::CloseFile),
        text(truncate(rel, 26)).size(12.5).font(SEMIBOLD).color(p.text).width(Length::Fill),
        button(text("Open file").size(11.5))
            .padding([3, 8])
            .style(style::ghost(p))
            .on_press(Message::OpenFile(rel.to_string())),
    ]
    .spacing(6)
    .align_y(Alignment::Center);
    let Some(rows) = rows else {
        return column![head, text("This file is too large to show a diff.").size(12.5).color(p.faint)]
            .spacing(8)
            .into();
    };
    if rows.iter().all(|r| matches!(r, Row::Same(_) | Row::Gap(_))) {
        return column![head, text("No changes in this file.").size(12.5).color(p.faint)].spacing(8).into();
    }
    let line = |sign: &'a str, body: &'a str, fg: Color, bg: Option<Color>| -> Element<'a, Message> {
        container(
            row![
                text(sign).size(11).font(Font::MONOSPACE).color(fg).width(12),
                text(body).size(11).font(Font::MONOSPACE).color(fg).wrapping(text::Wrapping::None),
            ]
            .spacing(4),
        )
        .padding([1, 6])
        .width(Length::Fill)
        .style(move |_| container::Style { background: bg.map(Into::into), ..Default::default() })
        .into()
    };
    let body = column(rows.iter().map(|r| match r {
        Row::Same(t) => line(" ", t, p.muted, None),
        Row::Added(t) => line("+", t, green, Some(Color { a: 0.12, ..green })),
        Row::Removed(t) => line("−", t, p.danger, Some(Color { a: 0.12, ..p.danger })),
        Row::Gap(n) => container(text(format!("⋯ {n} unchanged line{}", if *n == 1 { "" } else { "s" })).size(11).color(p.faint))
            .padding([4, 8])
            .into(),
    }));
    column![
        head,
        container(
            scrollable(container(body).padding([6, 0]))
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

fn terminal<'a>(app: &'a App, chat: &'a Chat, p: Pal) -> Element<'a, Message> {
    let log = app.terminal.get(&chat.id).map(Vec::as_slice).unwrap_or(&[]);
    let ok = verdict_color(Verdict::Adopted, p);

    // Rules the human saved with "Always allow", removable.
    let mut rules = column![
        text("Always allowed here").size(11).font(SEMIBOLD).color(p.faint),
    ]
    .spacing(6);
    if chat.project.allowed.is_empty() {
        rules = rules.push(
            text("Only read-only commands (ls, cat, grep, git diff, syntax checks). Anything else asks first.")
                .size(12)
                .color(p.faint),
        );
    } else {
        rules = rules.push(
            row(chat.project.allowed.iter().map(|r| {
                container(
                    row![
                        text(r).size(12).font(Font::MONOSPACE).color(p.text),
                        button(style::icon(Icon::X, 10.0, p.muted))
                            .padding(2)
                            .style(style::ghost(p))
                            .on_press(Message::RemoveRule(r.clone())),
                    ]
                    .spacing(4)
                    .align_y(Alignment::Center),
                )
                .padding([3, 4])
                .style(style::panel(p, 8.0))
                .into()
            }))
            .spacing(6)
            .wrap(),
        );
    }

    let body: Element<'a, Message> = if log.is_empty() {
        container(
            text("Commands the models run show up here, with their output.").size(12.5).color(p.faint),
        )
        .padding([8, 4])
        .into()
    } else {
        let entries = column(log.iter().map(|e| {
            let (status, tint) = match (e.running, e.code) {
                (true, _) => ("running…".to_string(), p.accent),
                (false, Some(0)) => ("ok".to_string(), ok),
                (false, Some(c)) => (format!("exit {c}"), p.danger),
                (false, None) => ("stopped".to_string(), p.danger),
            };
            let tail: Vec<&str> = e.output.lines().rev().take(80).collect();
            let tail: String = tail.into_iter().rev().collect::<Vec<_>>().join("\n");
            let mut col = column![
                row![
                    text(format!("$ {}", e.cmd)).size(12).font(Font::MONOSPACE).color(p.text).width(Length::Fill),
                    container(text(status).size(10.5).font(SEMIBOLD))
                        .padding([1, 7])
                        .style(style::badge(Color { a: 0.16, ..tint }, tint)),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            ]
            .spacing(6);
            if !tail.trim().is_empty() {
                col = col.push(text(tail).size(11).font(Font::MONOSPACE).color(p.muted));
            }
            container(col).padding(10).width(Length::Fill).style(style::panel(p, 10.0)).into()
        }))
        .spacing(8);
        scrollable(entries).anchor_bottom().height(Length::Fill).style(style::scroller(p)).into()
    };
    column![rules, body].spacing(12).into()
}

fn decisions<'a>(chat: &'a Chat, p: Pal) -> Element<'a, Message> {
    let team = team(chat, p);
    let inner = decisions_and_ideas(chat, p);
    match team {
        Some(team) => column![team, inner].spacing(12).height(Length::Fill).into(),
        None => inner,
    }
}

/// How each model has done in this project, and who the record says should drive.
fn team<'a>(chat: &'a Chat, p: Pal) -> Option<Element<'a, Message>> {
    let scores = crate::score::scores(chat);
    let reviewers = chat.reviewers();
    let built = scores.iter().any(|s| s.builds > 0);
    if !built && reviewers.len() < 2 {
        return None;
    }
    let driver = chat.driver().map(|d| d.name.clone()).unwrap_or_default();
    let rows = column(scores.into_iter().map(|s| {
        let mut facts = Vec::new();
        if s.builds > 0 {
            facts.push(format!("{}/{} approved first time", s.approved_first, s.builds));
        }
        if s.blocked > 0 {
            facts.push(format!("{} blocked", s.blocked));
        }
        if s.rescued > 0 {
            facts.push(format!("needed help {}×", s.rescued));
        }
        if s.rescues > 0 {
            facts.push(format!("took over {}×", s.rescues));
        }
        if s.catches > 0 {
            facts.push(format!("{} catches", s.catches));
        }
        if s.ideas_taken > 0 {
            facts.push(format!("{} ideas taken", s.ideas_taken));
        }
        let mut name = row![text(s.name.clone()).size(12.5).font(SEMIBOLD).color(p.text)].spacing(6).align_y(Alignment::Center);
        if s.name == driver {
            name = name.push(text("driving").size(10.5).color(p.faint));
        }
        if let Some(r) = crate::score::rating_of(&s) {
            name = name.push(space::horizontal()).push(text(format!("{r}")).size(12).font(Font::MONOSPACE).color(p.muted));
        }
        column![name, text(facts.join(" · ")).size(11.5).color(p.faint)].spacing(2).into()
    }))
    .spacing(8);
    let mut col = column![text("Team").size(12).font(SEMIBOLD).color(p.muted)].spacing(8);
    if built {
        col = col.push(rows);
    }
    // Each reviewer's focus, when there are several.
    if reviewers.len() >= 2 {
        let roles = column(reviewers.iter().map(|r| {
            let key = r.key();
            row![
                text(r.name.clone()).size(12).color(p.text).width(Length::Fill),
                iced::widget::pick_list(crate::data::ReviewRole::ALL, Some(chat.role_of(&key)), move |role| {
                    Message::SetRole(key.clone(), role)
                })
                .text_size(11.5)
                .padding([3, 8])
                .style(style::dropdown(p))
                .menu_style(style::dropdown_menu(p)),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .into()
        }))
        .spacing(4);
        col = col.push(text("Review focus").size(11).color(p.faint)).push(roles);
    }
    if let Some(better) = crate::score::suggested_driver(chat) {
        col = col.push(
            row![
                text(format!("{better} has the better record here.")).size(12).color(p.text).width(Length::Fill),
                button(text(format!("Let {better} drive")).size(11.5))
                    .padding([3, 8])
                    .style(style::secondary(p))
                    .on_press(Message::MakeDriver(better.clone())),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );
    }
    Some(container(col).padding([10, 12]).width(Length::Fill).style(style::panel(p, 10.0)).into())
}

fn decisions_and_ideas<'a>(chat: &'a Chat, p: Pal) -> Element<'a, Message> {
    if !chat.project.ideas.is_empty() {
        let ideas = column(chat.project.ideas.iter().enumerate().rev().map(|(i, idea)| idea_row(i, idea, p))).spacing(6);
        let mut col = column![
            text("Ideas").size(12).font(SEMIBOLD).color(p.muted),
            ideas,
        ]
        .spacing(8);
        if !chat.project.decisions.is_empty() {
            col = col
                .push(text("Decisions").size(12).font(SEMIBOLD).color(p.muted))
                .push(column(chat.project.decisions.iter().rev().map(|d| decision(d, p))).spacing(8));
        }
        return scrollable(col).height(Length::Fill).style(style::scroller(p)).into();
    }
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

fn idea_row<'a>(index: usize, idea: &'a crate::data::Idea, p: Pal) -> Element<'a, Message> {
    use crate::app::IdeaAction;
    use crate::data::IdeaStatus;
    let tint = super::chat::idea_color(idea.status, p);
    let mut head = row![
        container(text(idea.status.label()).size(10.5).font(SEMIBOLD))
            .padding([1, 7])
            .style(style::badge(Color { a: 0.16, ..tint }, tint)),
        text(&idea.by).size(11.5).color(p.faint),
        space::horizontal(),
    ]
    .spacing(8)
    .align_y(Alignment::Center);
    if idea.status != IdeaStatus::Taken {
        head = head.push(
            button(text("Build next").size(11.5))
                .padding([2, 8])
                .style(style::ghost(p))
                .on_press(Message::Idea(index, IdeaAction::BuildNext)),
        );
    }
    if matches!(idea.status, IdeaStatus::Open | IdeaStatus::Later) {
        head = head.push(
            button(style::icon(Icon::X, 11.0, p.faint))
                .padding(4)
                .style(style::ghost(p))
                .on_press(Message::Idea(index, IdeaAction::Drop)),
        );
    }
    let mut col = column![head, text(&idea.text).size(13).color(p.text)].spacing(4);
    if !idea.why.is_empty() {
        col = col.push(text(&idea.why).size(12).color(p.faint));
    }
    container(col).padding([8, 10]).width(Length::Fill).style(style::panel(p, 10.0)).into()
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
