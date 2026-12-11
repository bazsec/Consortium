//! Consortium — a multi-model, multi-modal AI group chat, powered by Together AI.

mod api;
mod app;
mod conductor;
mod data;
mod diff;
mod project;
mod score;
mod update;
mod style;
mod views;

use app::App;

fn main() -> iced::Result {
    let icon = iced::window::icon::from_file_data(style::ICON_PNG, None).ok();

    iced::application(App::new, App::update, App::view)
        .title(App::title)
        .theme(App::theme)
        .subscription(App::subscription)
        .window(iced::window::Settings {
            size: iced::Size::new(1280.0, 840.0),
            min_size: Some(iced::Size::new(860.0, 560.0)),
            icon,
            ..Default::default()
        })
        .antialiasing(true)
        .run()
}
