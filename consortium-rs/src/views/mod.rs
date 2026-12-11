//! Screens and shared view helpers.

mod chat;
mod onboarding;
mod picker;
mod project;
mod settings;
mod sidebar;

use crate::app::{App, Message, PickerTarget};
use crate::style::{self, Icon, Pal};
use iced::font::Weight;
use iced::widget::{center, container, mouse_area, opaque, row, stack, text};
use iced::{Color, Element, Font, Length};

pub const SEMIBOLD: Font = Font { weight: Weight::Semibold, ..Font::DEFAULT };
pub const BOLD: Font = Font { weight: Weight::Bold, ..Font::DEFAULT };

pub fn root(app: &App) -> Element<'_, Message> {
    let p = style::pal(app.settings.dark);

    if let Some(step) = app.onboarding {
        return onboarding::view(app, step, p);
    }

    let main = row![sidebar::view(app, p), chat::view(app, p)];
    let mut layers: Vec<Element<'_, Message>> = vec![container(main).style(style::fill(p.bg)).into()];

    if app.settings_open {
        layers.push(modal(settings::view(app, p), Message::CloseSettings, p));
    }
    if let Some(picker) = &app.picker
        && picker.target != PickerTarget::Onboarding
    {
        layers.push(modal(
            container(picker::view(app, picker, p)).width(720).height(640).style(style::card(p)).into(),
            Message::PickerCancel,
            p,
        ));
    }
    if app.drop_hover {
        layers.push(drop_overlay(p));
    }
    if let Some(toast) = &app.toast {
        layers.push(toast_view(toast, p));
    }
    stack(layers).into()
}

/// A centered dialog over a dimmed backdrop; clicking the backdrop closes it.
fn modal<'a>(content: Element<'a, Message>, on_close: Message, p: Pal) -> Element<'a, Message> {
    opaque(stack![
        mouse_area(container(text("")).width(Length::Fill).height(Length::Fill).style(style::scrim(p)))
            .on_press(on_close),
        center(opaque(content)).padding(32),
    ])
}

fn drop_overlay<'a>(p: Pal) -> Element<'a, Message> {
    container(
        center(
            container(
                iced::widget::column![
                    style::icon(Icon::Image, 36.0, p.accent),
                    text("Drop images to attach").size(18).font(SEMIBOLD).color(p.text),
                ]
                .spacing(12)
                .align_x(iced::Alignment::Center),
            )
            .padding(32)
            .style(style::card(p)),
        )
        .padding(24),
    )
    .style(style::scrim(p))
    .into()
}

fn toast_view<'a>(toast: &'a str, p: Pal) -> Element<'a, Message> {
    container(
        mouse_area(
            container(text(toast).size(13.5).color(p.text))
                .padding([10, 16])
                .style(style::panel(p, 12.0)),
        )
        .on_press(Message::DismissToast),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .align_x(iced::Alignment::Center)
    .align_y(iced::Alignment::End)
    .padding(iced::Padding { bottom: 120.0, ..Default::default() })
    .into()
}

/// A round avatar showing the first letter of a name.
pub fn avatar<'a>(name: &str, color: Color, size: f32) -> Element<'a, Message> {
    let letter = name.chars().find(|c| c.is_alphanumeric()).unwrap_or('?').to_uppercase().to_string();
    container(text(letter).size(size * 0.44).font(BOLD).color(color))
        .width(size)
        .height(size)
        .center_x(size)
        .center_y(size)
        .style(style::avatar_circle(color))
        .into()
}

pub fn pill<'a>(label: impl text::IntoFragment<'a>, bg: Color, fg: Color) -> Element<'a, Message> {
    container(text(label).size(11).font(SEMIBOLD))
        .padding([2, 8])
        .style(style::badge(bg, fg))
        .into()
}

pub fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(max - 1).collect::<String>().trim_end())
    }
}

pub fn logo<'a>(size: f32) -> Element<'a, Message> {
    iced::widget::svg(iced::widget::svg::Handle::from_memory(style::LOGO_SVG))
        .width(size)
        .height(size)
        .into()
}
