//! First-run flow: name → API keys → pick models.

use super::{SEMIBOLD, logo, picker};
use crate::app::{App, Message, OnboardingStep};
use crate::style::{self, Icon, Pal};
use iced::widget::{button, center, column, container, row, scrollable, space, text, text_input};
use iced::{Alignment, Element, Length};

pub fn view(app: &App, step: OnboardingStep, p: Pal) -> Element<'_, Message> {
    let card: Element<'_, Message> = match step {
        OnboardingStep::Welcome => welcome(app, p),
        OnboardingStep::Key => key(app, p),
        OnboardingStep::Models => match &app.picker {
            Some(picker) => container(picker::view(app, picker, p))
                .width(760)
                .height(Length::Fill)
                .max_height(700)
                .style(style::card(p))
                .into(),
            None => key(app, p),
        },
    };

    let dots = row([OnboardingStep::Welcome, OnboardingStep::Key, OnboardingStep::Models].map(|s| {
        let on = s == step;
        container(text(""))
            .width(if on { 22 } else { 8 })
            .height(8)
            .style(style::dot(if on { p.accent } else { p.border }))
            .into()
    }))
    .spacing(6);

    container(
        column![center(card).padding(32), dots]
            .align_x(Alignment::Center)
            .padding(iced::Padding { bottom: 28.0, ..Default::default() }),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .style(style::fill(p.bg))
    .into()
}

fn shell<'a>(body: Element<'a, Message>, p: Pal) -> Element<'a, Message> {
    container(body).width(480).padding(36).style(style::card(p)).into()
}

fn welcome(app: &App, p: Pal) -> Element<'_, Message> {
    let name = text_input("Your name", &app.settings.user_name)
        .on_input(Message::SetName)
        .on_submit(Message::OnboardingNext)
        .padding([12, 14])
        .size(15)
        .style(style::input(p));

    shell(
        column![
            logo(72.0),
            column![
                text("Welcome to Consortium").size(26).font(super::BOLD).color(p.text),
                text("One conversation, many minds. Chat with a whole panel of AI models at once — they answer you and each other.")
                    .size(14.5)
                    .color(p.muted)
                    .center(),
            ]
            .spacing(8)
            .align_x(Alignment::Center),
            column![text("What should the models call you?").size(13).font(SEMIBOLD).color(p.muted), name].spacing(8),
            button(text("Continue").size(15).font(SEMIBOLD).center().width(Length::Fill))
                .width(Length::Fill)
                .padding(12)
                .style(style::primary(p))
                .on_press(Message::OnboardingNext),
        ]
        .spacing(24)
        .align_x(Alignment::Center)
        .into(),
        p,
    )
}

fn key(app: &App, p: Pal) -> Element<'_, Message> {
    let connecting = app.connecting;
    let can_connect = !connecting && !app.settings.connected().is_empty();
    container(
        column![
            row![
                container(style::icon(Icon::Key, 22.0, p.accent))
                    .width(46)
                    .height(46)
                    .center_x(46)
                    .center_y(46)
                    .style(style::avatar_circle(p.accent)),
                column![
                    text("Connect your AI services").size(22).font(super::BOLD).color(p.text),
                    text("Add at least one key. Each key adds that service's models to your consortium.")
                        .size(13.5)
                        .color(p.muted),
                ]
                .spacing(4),
            ]
            .spacing(16)
            .align_y(Alignment::Center),
            scrollable(container(super::settings::keys(app, p, false)).padding(iced::Padding { right: 14.0, ..Default::default() }))
                .height(Length::Fill)
                .style(style::scroller(p)),
            row![
                button(text("Back").size(15)).padding([12, 18]).style(style::secondary(p)).on_press(Message::OnboardingBack),
                space::horizontal(),
                button(text(if connecting { "Connecting…" } else { "Continue" }).size(15).font(SEMIBOLD))
                    .padding([12, 22])
                    .style(style::primary(p))
                    .on_press_maybe(can_connect.then_some(Message::OnboardingNext)),
            ]
            .width(Length::Fill),
        ]
        .spacing(20),
    )
    .width(600)
    .height(Length::Fill)
    .max_height(680)
    .padding(32)
    .style(style::card(p))
    .into()
}
