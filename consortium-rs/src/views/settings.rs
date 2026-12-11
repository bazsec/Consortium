//! Settings dialog.

use super::{SEMIBOLD, pill};
use crate::app::{App, Message, PickerTarget};
use crate::data::{ModelKind, Provider};
use crate::style::{self, Icon, Pal};
use iced::widget::{button, column, container, row, scrollable, space, text, text_editor, text_input, toggler};
use iced::{Alignment, Element, Length};

pub fn view(app: &App, p: Pal) -> Element<'_, Message> {
    let label = |s: &'static str| text(s).size(13).font(SEMIBOLD).color(p.text);
    let hint = |s: &'static str| text(s).size(12).color(p.faint);

    let name = text_input("Your name", &app.settings.user_name)
        .on_input(Message::SetName)
        .padding([10, 12])
        .size(14)
        .style(style::input(p));

    let bio = text_editor(&app.bio_editor)
        .placeholder("Anything the models should know about you (optional)")
        .on_action(Message::Bio)
        .height(88)
        .padding(10)
        .size(14)
        .style(style::boxed_editor(p));

    let defaults = row(app.settings.default_models.iter().map(|key| {
        let name = app.model(key).map(|m| m.full_name()).unwrap_or_else(|| {
            let (provider, id) = crate::data::split_key(key);
            let (family, variant) = crate::data::simple_name(provider, &id, None);
            format!("{family} {variant}").trim().to_string()
        });
        pill(name, p.raised, p.muted)
    }))
    .spacing(6)
    .wrap();

    let theme = toggler(app.settings.dark)
        .label("Dark mode")
        .text_size(14)
        .size(20)
        .on_toggle(|_| Message::ToggleTheme);

    let body = column![
        column![label("Your name"), name].spacing(8),
        column![label("About you"), bio, hint("Shared with every model as context.")].spacing(8),
        column![
            label("API keys"),
            hint("Add a key for each service you use. Keys stay on this computer and go only to that service."),
            keys(app, p, true),
        ]
        .spacing(8),
        column![
            row![
                label("Default models for new chats"),
                space::horizontal(),
                button(text("Choose…").size(12.5).font(SEMIBOLD))
                    .padding([5, 10])
                    .style(style::secondary(p))
                    .on_press(Message::OpenPicker(PickerTarget::Defaults)),
            ]
            .align_y(Alignment::Center),
            defaults,
        ]
        .spacing(10),
        column![label("Appearance"), theme].spacing(10),
        column![
            label("Updates"),
            row![
                text(match &app.updater {
                    crate::app::Updater::Checking => "Checking GitHub…".to_string(),
                    crate::app::Updater::UpToDate => format!("Consortium {} — you're up to date.", crate::update::current()),
                    crate::app::Updater::Available(r) => format!("{} is available (you have {}).", r.version, crate::update::current()),
                    crate::app::Updater::Downloading(v) => format!("Updating to {v}…"),
                    crate::app::Updater::Failed(e) => format!("Couldn't update: {e}"),
                    crate::app::Updater::Idle => format!("Consortium {}", crate::update::current()),
                })
                .size(13)
                .color(p.muted)
                .width(Length::Fill),
                if let crate::app::Updater::Available(_) = app.updater {
                    button(text("Update now").size(12.5).font(SEMIBOLD))
                        .padding([5, 10])
                        .style(style::primary(p))
                        .on_press(Message::InstallUpdate)
                } else {
                    button(text("Check for updates").size(12.5).font(SEMIBOLD))
                        .padding([5, 10])
                        .style(style::secondary(p))
                        .on_press_maybe((!matches!(app.updater, crate::app::Updater::Checking | crate::app::Updater::Downloading(_)))
                            .then_some(Message::CheckUpdates { manual: true }))
                },
            ]
            .spacing(10)
            .align_y(Alignment::Center),
            hint("Consortium checks GitHub for new releases each time it starts."),
        ]
        .spacing(8),
    ]
    .spacing(22);

    container(
        column![
            row![
                text("Settings").size(20).font(super::BOLD).color(p.text),
                space::horizontal(),
                button(style::icon(Icon::X, 16.0, p.muted)).padding(6).style(style::ghost(p)).on_press(Message::CloseSettings),
            ]
            .align_y(Alignment::Center),
            scrollable(body).height(Length::Shrink).style(style::scroller(p)),
            row![
                space::horizontal(),
                button(text("Done").size(14).font(SEMIBOLD)).padding([9, 20]).style(style::primary(p)).on_press(Message::CloseSettings),
            ],
        ]
        .spacing(22),
    )
    .width(540)
    .max_height(720)
    .padding(28)
    .style(style::card(p))
    .into()
}

/// One row per provider: name, what it unlocks, the key field and its status.
/// Shared by Settings and onboarding (`with_test` adds a Test button).
pub fn keys(app: &App, p: Pal, with_test: bool) -> Element<'_, Message> {
    column(Provider::ALL.into_iter().map(|provider| {
        let key = app.settings.key(provider);
        let loaded = app.models.iter().filter(|m| m.provider == provider).count();
        let usable = app.available().filter(|m| m.provider == provider && m.kind == ModelKind::Chat).count();
        let status: Element<'_, Message> = if let Some(check) = app.key_check.get(&provider) {
            match check {
                Ok(msg) => text(msg.clone()).size(12).color(p.accent).into(),
                Err(err) => text(err.clone()).size(12).color(p.danger).into(),
            }
        } else if let Some(err) = app.models_errors.get(&provider) {
            text(err.clone()).size(12).color(p.danger).into()
        } else if app.models_loading.contains(&provider)
            || (provider == Provider::Together && app.access_checking && !key.is_empty())
        {
            text("Connecting…").size(12).color(p.muted).into()
        } else if !key.is_empty() && loaded > 0 {
            row![
                style::icon(Icon::Check, 12.0, p.accent),
                text(format!("Connected · {usable} chat model{}", if usable == 1 { "" } else { "s" })).size(12).color(p.accent),
            ]
            .spacing(5)
            .align_y(Alignment::Center)
            .into()
        } else {
            text(provider.models_hint()).size(12).color(p.faint).into()
        };

        let mut field = row![
            text_input(&format!("{} API key", provider.label()), key)
                .on_input(move |k| Message::SetKey(provider, k))
                .secure(!app.show_keys)
                .padding([9, 12])
                .size(13.5)
                .style(style::input(p)),
        ]
        .spacing(8)
        .align_y(Alignment::Center);
        if with_test {
            field = field.push(
                button(text("Test").size(12.5).font(SEMIBOLD))
                    .padding([8, 12])
                    .style(style::secondary(p))
                    .on_press_maybe((!key.is_empty()).then_some(Message::CheckKey(provider))),
            );
        }

        column![
            row![
                text(provider.label()).size(13.5).font(SEMIBOLD).color(p.text),
                text(provider.models_hint()).size(12).color(p.faint),
                space::horizontal(),
                button(text("Get a key ↗").size(12))
                    .padding([2, 6])
                    .style(style::ghost(p))
                    .on_press(Message::Link(provider.key_url().into())),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            field,
            status,
        ]
        .spacing(6)
        .into()
    }))
    .push(
        button(
            row![
                style::icon(Icon::Eye, 14.0, if app.show_keys { p.accent } else { p.muted }),
                text(if app.show_keys { "Hide keys" } else { "Show keys" }).size(12.5),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding([4, 8])
        .style(style::ghost(p))
        .on_press(Message::ToggleShowKey),
    )
    .spacing(16)
    .into()
}
