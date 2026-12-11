//! Colors, component styles and icons.

use iced::widget::{button, container, overlay::menu, pick_list, scrollable, svg, text_editor, text_input};
use iced::{Background, Border, Color, Shadow, Theme, Vector, border, color};

#[derive(Debug, Clone, Copy)]
pub struct Pal {
    pub dark: bool,
    pub bg: Color,
    pub sidebar: Color,
    pub surface: Color,
    pub raised: Color,
    pub hover: Color,
    pub border: Color,
    pub text: Color,
    pub muted: Color,
    pub faint: Color,
    pub accent: Color,
    pub accent_hover: Color,
    pub accent_soft: Color,
    pub on_accent: Color,
    pub danger: Color,
    pub danger_soft: Color,
    pub scrim: Color,
}

pub fn pal(dark: bool) -> Pal {
    if dark {
        Pal {
            dark,
            bg: color!(0x0e1016),
            sidebar: color!(0x0a0c11),
            surface: color!(0x151821),
            raised: color!(0x1b1f2b),
            hover: color!(0x222736),
            border: color!(0x262b3a),
            text: color!(0xe7e9f0),
            muted: color!(0x9095a6),
            faint: color!(0x5d6274),
            accent: color!(0x7c6cf6),
            accent_hover: color!(0x8e80ff),
            accent_soft: color!(0x7c6cf6, 0.16),
            on_accent: Color::WHITE,
            danger: color!(0xf26b6b),
            danger_soft: color!(0xf26b6b, 0.12),
            scrim: color!(0x000000, 0.6),
        }
    } else {
        Pal {
            dark,
            bg: color!(0xfbfbfd),
            sidebar: color!(0xf2f3f7),
            surface: color!(0xffffff),
            raised: color!(0xf4f5f9),
            hover: color!(0xe9ebf2),
            border: color!(0xe1e3ea),
            text: color!(0x171923),
            muted: color!(0x5f6475),
            faint: color!(0x9a9fae),
            accent: color!(0x6352e8),
            accent_hover: color!(0x5141d6),
            accent_soft: color!(0x6352e8, 0.10),
            on_accent: Color::WHITE,
            danger: color!(0xd64545),
            danger_soft: color!(0xd64545, 0.08),
            scrim: color!(0x10121a, 0.35),
        }
    }
}

/// Participant colors, assigned in order.
pub const AVATARS: [Color; 10] = [
    color!(0x7c6cf6),
    color!(0x2fb7a3),
    color!(0xf08a4b),
    color!(0x4c9cf0),
    color!(0xe0629a),
    color!(0xc7a43a),
    color!(0x57b05f),
    color!(0xb36ce0),
    color!(0xe86464),
    color!(0x5ab4cf),
];

pub fn avatar(i: usize) -> Color {
    AVATARS[i % AVATARS.len()]
}

pub fn theme(dark: bool) -> Theme {
    let p = pal(dark);
    Theme::custom(
        if dark { "Consortium Dark" } else { "Consortium Light" },
        iced::theme::Palette {
            background: p.bg,
            text: p.text,
            primary: p.accent,
            success: color!(0x3fb950),
            warning: color!(0xd29922),
            danger: p.danger,
        },
    )
}

fn alpha(c: Color, a: f32) -> Color {
    Color { a, ..c }
}

// ---------- Containers ----------

pub fn fill(bg: Color) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style { background: Some(bg.into()), ..Default::default() }
}

pub fn card(p: Pal) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(p.surface.into()),
        border: Border { color: p.border, width: 1.0, radius: 16.0.into() },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, if p.dark { 0.45 } else { 0.10 }),
            offset: Vector::new(0.0, 12.0),
            blur_radius: 40.0,
        },
        ..Default::default()
    }
}

pub fn panel(p: Pal, radius: f32) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(p.surface.into()),
        border: Border { color: p.border, width: 1.0, radius: radius.into() },
        ..Default::default()
    }
}

pub fn bubble(p: Pal) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(p.accent.into()),
        text_color: Some(p.on_accent),
        border: border::rounded(border::Radius::new(18.0).bottom_right(6.0)),
        ..Default::default()
    }
}

pub fn error_box(p: Pal) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(p.danger_soft.into()),
        text_color: Some(p.danger),
        border: Border { color: alpha(p.danger, 0.35), width: 1.0, radius: 10.0.into() },
        ..Default::default()
    }
}

pub fn badge(bg: Color, fg: Color) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(bg.into()),
        text_color: Some(fg),
        border: border::rounded(999),
        ..Default::default()
    }
}

pub fn avatar_circle(c: Color) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(alpha(c, 0.18))),
        text_color: Some(c),
        border: Border { color: alpha(c, 0.45), width: 1.0, radius: 999.0.into() },
        ..Default::default()
    }
}

pub fn dot(c: Color) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(c.into()),
        border: border::rounded(999),
        ..Default::default()
    }
}

pub fn scrim(p: Pal) -> impl Fn(&Theme) -> container::Style {
    fill(p.scrim)
}

// ---------- Buttons ----------

pub fn primary(p: Pal) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let bg = match status {
            button::Status::Hovered | button::Status::Pressed => p.accent_hover,
            button::Status::Disabled => alpha(p.accent, 0.35),
            button::Status::Active => p.accent,
        };
        button::Style {
            background: Some(bg.into()),
            text_color: if status == button::Status::Disabled { alpha(p.on_accent, 0.6) } else { p.on_accent },
            border: border::rounded(10),
            shadow: Shadow::default(),
            snap: true,
        }
    }
}

pub fn secondary(p: Pal) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| button::Style {
        background: Some(
            match status {
                button::Status::Hovered | button::Status::Pressed => p.hover,
                _ => p.raised,
            }
            .into(),
        ),
        text_color: if status == button::Status::Disabled { p.faint } else { p.text },
        border: Border { color: p.border, width: 1.0, radius: 10.0.into() },
        shadow: Shadow::default(),
        snap: true,
    }
}

pub fn ghost(p: Pal) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| button::Style {
        background: match status {
            button::Status::Hovered | button::Status::Pressed => Some(p.hover.into()),
            _ => None,
        },
        text_color: match status {
            button::Status::Hovered | button::Status::Pressed => p.text,
            button::Status::Disabled => p.faint,
            button::Status::Active => p.muted,
        },
        border: border::rounded(8),
        shadow: Shadow::default(),
        snap: true,
    }
}

pub fn danger_ghost(p: Pal) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| button::Style {
        background: match status {
            button::Status::Hovered | button::Status::Pressed => Some(p.danger_soft.into()),
            _ => None,
        },
        text_color: match status {
            button::Status::Hovered | button::Status::Pressed => p.danger,
            _ => p.faint,
        },
        border: border::rounded(8),
        shadow: Shadow::default(),
        snap: true,
    }
}

pub fn stop(p: Pal) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| button::Style {
        background: Some(
            match status {
                button::Status::Hovered | button::Status::Pressed => p.hover,
                _ => p.raised,
            }
            .into(),
        ),
        text_color: p.text,
        border: Border { color: p.border, width: 1.0, radius: 10.0.into() },
        shadow: Shadow::default(),
        snap: true,
    }
}

pub fn sidebar_item(p: Pal, selected: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| button::Style {
        background: if selected {
            Some(p.hover.into())
        } else {
            match status {
                button::Status::Hovered | button::Status::Pressed => Some(alpha(p.hover, 0.6).into()),
                _ => None,
            }
        },
        text_color: if selected { p.text } else { p.muted },
        border: border::rounded(10),
        shadow: Shadow::default(),
        snap: true,
    }
}

/// A participant chip; `on` = enabled in this chat.
pub fn chip(p: Pal, on: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: Some(
                if on {
                    if hovered { p.hover } else { p.raised }
                } else if hovered {
                    alpha(p.hover, 0.5)
                } else {
                    Color::TRANSPARENT
                }
                .into(),
            ),
            text_color: if on { p.text } else { p.faint },
            border: Border {
                color: if on { p.border } else { alpha(p.border, 0.7) },
                width: 1.0,
                radius: 999.0.into(),
            },
            shadow: Shadow::default(),
            snap: true,
        }
    }
}

/// A selectable row (model picker) or segmented option.
pub fn option(p: Pal, selected: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: Some(
                if selected {
                    p.accent_soft
                } else if hovered {
                    p.hover
                } else {
                    Color::TRANSPARENT
                }
                .into(),
            ),
            text_color: p.text,
            border: Border {
                color: if selected { alpha(p.accent, 0.55) } else { Color::TRANSPARENT },
                width: 1.0,
                radius: 10.0.into(),
            },
            shadow: Shadow::default(),
            snap: true,
        }
    }
}

// ---------- Inputs ----------

pub fn input(p: Pal) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    move |_, status| text_input::Style {
        background: p.raised.into(),
        border: Border {
            color: match status {
                text_input::Status::Focused { .. } => alpha(p.accent, 0.8),
                _ => p.border,
            },
            width: 1.0,
            radius: 10.0.into(),
        },
        icon: p.muted,
        placeholder: p.faint,
        value: p.text,
        selection: alpha(p.accent, 0.35),
    }
}

pub fn dropdown(p: Pal) -> impl Fn(&Theme, pick_list::Status) -> pick_list::Style {
    move |_, status| pick_list::Style {
        text_color: p.text,
        placeholder_color: p.muted,
        handle_color: p.faint,
        background: match status {
            pick_list::Status::Hovered | pick_list::Status::Opened { .. } => p.hover.into(),
            _ => Color::TRANSPARENT.into(),
        },
        border: Border { color: p.border, width: 1.0, radius: 9.0.into() },
    }
}

pub fn dropdown_menu(p: Pal) -> impl Fn(&Theme) -> menu::Style {
    move |_| menu::Style {
        background: p.raised.into(),
        border: Border { color: p.border, width: 1.0, radius: 10.0.into() },
        text_color: p.text,
        selected_text_color: p.text,
        selected_background: p.hover.into(),
        shadow: Shadow { color: Color::from_rgba(0.0, 0.0, 0.0, 0.35), offset: Vector::new(0.0, 6.0), blur_radius: 18.0 },
    }
}

pub fn editor(p: Pal) -> impl Fn(&Theme, text_editor::Status) -> text_editor::Style {
    move |_, _| text_editor::Style {
        background: Color::TRANSPARENT.into(),
        border: Border { color: Color::TRANSPARENT, width: 0.0, radius: 0.0.into() },
        placeholder: p.faint,
        value: p.text,
        selection: alpha(p.accent, 0.35),
    }
}

pub fn boxed_editor(p: Pal) -> impl Fn(&Theme, text_editor::Status) -> text_editor::Style {
    move |_, status| text_editor::Style {
        background: p.raised.into(),
        border: Border {
            color: match status {
                text_editor::Status::Focused { .. } => alpha(p.accent, 0.8),
                _ => p.border,
            },
            width: 1.0,
            radius: 10.0.into(),
        },
        placeholder: p.faint,
        value: p.text,
        selection: alpha(p.accent, 0.35),
    }
}

pub fn scroller(p: Pal) -> impl Fn(&Theme, scrollable::Status) -> scrollable::Style {
    move |theme, status| {
        let mut style = scrollable::default(theme, status);
        let active = matches!(
            status,
            scrollable::Status::Hovered { is_vertical_scrollbar_hovered: true, .. }
                | scrollable::Status::Dragged { is_vertical_scrollbar_dragged: true, .. }
        );
        style.vertical_rail.background = None;
        style.vertical_rail.border = border::rounded(4);
        style.vertical_rail.scroller.background =
            (if active { alpha(p.muted, 0.6) } else { alpha(p.muted, 0.25) }).into();
        style.vertical_rail.scroller.border = border::rounded(4);
        style
    }
}

// ---------- Icons ----------

pub enum Icon {
    Plus,
    Send,
    Stop,
    Play,
    Paperclip,
    Settings,
    Trash,
    X,
    Pin,
    Users,
    Sparkles,
    Image,
    Eye,
    Chat,
    Moon,
    Sun,
    Key,
    Check,
    Code,
    Folder,
    File,
    Pen,
    Back,
    Refresh,
    ChevronRight,
    ChevronDown,
    FolderPlus,
}

impl Icon {
    fn path(&self) -> &'static str {
        match self {
            Icon::Plus => r#"<path d="M12 5v14M5 12h14"/>"#,
            Icon::Send => r#"<path d="M12 19V5M5 12l7-7 7 7"/>"#,
            Icon::Stop => r#"<rect x="6" y="6" width="12" height="12" rx="2" fill="currentColor"/>"#,
            Icon::Play => r#"<path d="M7 4.5v15l12.5-7.5z" fill="currentColor"/>"#,
            Icon::Paperclip => r#"<path d="M21.4 11.1l-9.2 9.2a6 6 0 0 1-8.5-8.5l9.2-9.2a4 4 0 0 1 5.7 5.7l-9.2 9.2a2 2 0 0 1-2.8-2.8l8.5-8.5"/>"#,
            Icon::Settings => r#"<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 0 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 0 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 0 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 0 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z"/>"#,
            Icon::Trash => r#"<path d="M3 6h18M8 6V4h8v2M19 6l-1 14H6L5 6"/>"#,
            Icon::X => r#"<path d="M18 6L6 18M6 6l12 12"/>"#,
            Icon::Pin => r#"<path d="M12 17v5M9 10.8V4h6v6.8l3 3.2H6z"/>"#,
            Icon::Users => r#"<path d="M17 21v-2a4 4 0 0 0-4-4H5a4 4 0 0 0-4 4v2"/><circle cx="9" cy="7" r="4"/><path d="M23 21v-2a4 4 0 0 0-3-3.9M16 3.1a4 4 0 0 1 0 7.8"/>"#,
            Icon::Sparkles => r#"<path d="M12 3l1.9 5.1L19 10l-5.1 1.9L12 17l-1.9-5.1L5 10l5.1-1.9z"/><path d="M19 15l.8 2.2L22 18l-2.2.8L19 21l-.8-2.2L16 18l2.2-.8z"/>"#,
            Icon::Image => r#"<rect x="3" y="3" width="18" height="18" rx="2"/><circle cx="8.5" cy="8.5" r="1.5"/><path d="M21 15l-5-5L5 21"/>"#,
            Icon::Eye => r#"<path d="M1 12s4-8 11-8 11 8 11 8-4 8-11 8-11-8-11-8z"/><circle cx="12" cy="12" r="3"/>"#,
            Icon::Chat => r#"<path d="M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z"/>"#,
            Icon::Moon => r#"<path d="M21 12.8A9 9 0 1 1 11.2 3a7 7 0 0 0 9.8 9.8z"/>"#,
            Icon::Sun => r#"<circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4"/>"#,
            Icon::Key => r#"<circle cx="7.5" cy="15.5" r="4.5"/><path d="M10.7 12.3L21 2M17 6l3 3M14 9l2 2"/>"#,
            Icon::Check => r#"<path d="M20 6L9 17l-5-5"/>"#,
            Icon::Code => r#"<path d="M16 18l6-6-6-6M8 6l-6 6 6 6"/>"#,
            Icon::ChevronRight => r#"<path d="M9 6l6 6-6 6"/>"#,
            Icon::ChevronDown => r#"<path d="M6 9l6 6 6-6"/>"#,
            Icon::FolderPlus => r#"<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/><path d="M12 11v5M9.5 13.5h5"/>"#,
            Icon::Folder => r#"<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>"#,
            Icon::File => r#"<path d="M14 3H6a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V9z"/><path d="M14 3v6h6"/>"#,
            Icon::Pen => r#"<path d="M12 20h9"/><path d="M16.5 3.5a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4z"/>"#,
            Icon::Back => r#"<path d="M19 12H5M12 19l-7-7 7-7"/>"#,
            Icon::Refresh => r#"<path d="M21 12a9 9 0 1 1-3-6.7L21 8"/><path d="M21 3v5h-5"/>"#,
        }
    }

    pub fn handle(&self) -> svg::Handle {
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" color="black">{}</svg>"#,
            self.path()
        );
        svg::Handle::from_memory(svg.into_bytes())
    }
}

/// An icon tinted with `color` at `size` px.
pub fn icon<'a, M: 'a>(which: Icon, size: f32, color: Color) -> iced::Element<'a, M> {
    svg(which.handle())
        .width(size)
        .height(size)
        .style(move |_, _| svg::Style { color: Some(color) })
        .into()
}

pub const LOGO_SVG: &[u8] = include_bytes!("../assets/consortium.svg");
pub const ICON_PNG: &[u8] = include_bytes!("../assets/icon.png");
