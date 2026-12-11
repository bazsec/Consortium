//! Model picker: choose participants from every connected provider.

use super::{SEMIBOLD, truncate};
use crate::app::{App, Message, Picker, PickerFilter, PickerTarget};
use crate::data::{self, Capability, ModelInfo, ModelKind};
use crate::style::{self, Icon, Pal};
use iced::widget::{button, center, column, container, row, scrollable, space, text, text_input, tooltip};
use iced::{Alignment, Element, Length};

pub fn view<'a>(app: &'a App, picker: &'a Picker, p: Pal) -> Element<'a, Message> {
    let (title, subtitle) = match picker.target {
        PickerTarget::Onboarding => ("Pick your consortium", "Choose the models that join your chats. You can change this anytime."),
        PickerTarget::CurrentChat => ("Models in this chat", "Choose who takes part in this conversation."),
        PickerTarget::Defaults => ("Default models", "These models join every new chat."),
    };

    let header = column![
        text(title).size(20).font(SEMIBOLD).color(p.text),
        text(subtitle).size(13.5).color(p.muted),
    ]
    .spacing(4);

    let search = text_input("Search models — e.g. claude, gemini, kimi, deepseek", &picker.search)
        .id("picker-search")
        .on_input(Message::PickerSearch)
        .padding([10, 12])
        .size(14)
        .style(style::input(p));

    let source = |f: PickerFilter| -> Vec<&'a ModelInfo> {
        match f {
            PickerFilter::Featured => one_per_family(app.available().collect(), picker),
            PickerFilter::Selected => {
                picker.selected.iter().filter_map(|k| app.model(k)).collect()
            }
            PickerFilter::MakesImages => one_per_family(
                app.available().filter(|m| app.artist_for(m.provider, &m.id).is_some()).collect(),
                picker,
            ),
            _ => one_per_family(app.available().filter(|m| matches(m, picker, f)).collect(), picker),
        }
    };
    let count = |f: PickerFilter| source(f).len();
    let filters = row(
        [
            (PickerFilter::Featured, "All"),
            (PickerFilter::SeesImages, "Sees images"),
            (PickerFilter::MakesImages, "Makes images"),
            (PickerFilter::Reasoning, "Thinks deeply"),
            (PickerFilter::Selected, "Selected"),
        ]
        .into_iter()
        .map(|(f, label)| {
            let n = if f == PickerFilter::Selected { picker.selected.len() } else { count(f) };
            button(
                row![
                    text(label).size(13).font(SEMIBOLD),
                    text(n.to_string()).size(12).color(p.faint),
                ]
                .spacing(6),
            )
            .padding([6, 12])
            .style(style::option(p, picker.filter == f))
            .on_press(Message::PickerFilter(f))
            .into()
        }),
    )
    .spacing(4);

    let query = picker.search.trim().to_lowercase();
    // A search looks through every model, by exact name; otherwise the list
    // is one plain entry per family.
    let searching = !query.is_empty();
    let shown: Vec<&'a ModelInfo> = if searching {
        app.available().filter(|m| matches(m, picker, picker.filter) && search_hit(m, &query)).collect()
    } else {
        source(picker.filter)
    };
    let errors = app
        .models_errors
        .iter()
        .map(|(provider, e)| format!("{}: {e}", provider.label()))
        .collect::<Vec<_>>()
        .join("\n");
    let list: Element<'a, Message> = if app.is_loading_models() && shown.is_empty() {
        center(text("Finding the models your keys can use…").color(p.muted)).into()
    } else if !errors.is_empty() && shown.is_empty() {
        center(
            column![
                text(errors).color(p.danger).size(14),
                button(text("Try again").size(13)).padding([8, 14]).style(style::secondary(p)).on_press(Message::LoadModels),
            ]
            .spacing(12)
            .align_x(Alignment::Center),
        )
        .into()
    } else {
        let rows: Vec<Element<'a, Message>> = shown
            .into_iter()
            .take(400)
            .map(|m| {
                let draws = app.artist_for(m.provider, &m.id).is_some();
                model_row(m, picker.selected.contains(&m.key()), !searching, draws, p)
            })
            .collect();
        if rows.is_empty() {
            center(text(if query.is_empty() { "Nothing here yet" } else { "No models match" }).color(p.muted)).into()
        } else {
            scrollable(column(rows).spacing(2).padding(iced::Padding { right: 12.0, ..Default::default() }))
                .height(Length::Fill)
                .style(style::scroller(p))
                .into()
        }
    };

    let chats = picker
        .selected
        .iter()
        .filter(|id| app.model(id).is_none_or(|m| m.kind == ModelKind::Chat))
        .count();
    let images = picker.selected.len() - chats;
    let summary = match (chats, images) {
        (0, 0) => "Nothing selected".to_string(),
        (c, 0) => format!("{c} chat model{}", if c == 1 { "" } else { "s" }),
        (c, i) => format!("{c} chat · {i} image model{}", if i == 1 { "" } else { "s" }),
    };

    let done_label = match picker.target {
        PickerTarget::Onboarding => "Start chatting",
        _ => "Done",
    };
    let mut footer = row![
        text(summary).size(13).color(p.muted),
        button(text("Uncheck all").size(13))
            .padding([6, 10])
            .style(style::ghost(p))
            .on_press_maybe((!picker.selected.is_empty()).then_some(Message::PickerClear)),
        space::horizontal()
    ]
        .spacing(8)
        .align_y(Alignment::Center);
    if picker.target == PickerTarget::Onboarding {
        footer = footer.push(
            button(text("Back").size(14)).padding([9, 16]).style(style::secondary(p)).on_press(Message::OnboardingBack),
        );
    } else {
        footer = footer.push(
            button(text("Cancel").size(14)).padding([9, 16]).style(style::secondary(p)).on_press(Message::PickerCancel),
        );
    }
    footer = footer.push(
        button(text(done_label).size(14).font(SEMIBOLD))
            .padding([9, 18])
            .style(style::primary(p))
            .on_press_maybe((!picker.selected.is_empty()).then_some(Message::PickerDone)),
    );

    column![header, search, filters, container(list).height(Length::Fill), footer]
        .spacing(14)
        .padding(24)
        .into()
}

fn matches(m: &ModelInfo, picker: &Picker, filter: PickerFilter) -> bool {
    let caps = data::capabilities(m);
    match filter {
        PickerFilter::Featured => true,
        PickerFilter::SeesImages => caps.contains(&Capability::SeesImages),
        PickerFilter::MakesImages => caps.contains(&Capability::MakesImages),
        PickerFilter::Reasoning => caps.contains(&Capability::Reasoning),
        PickerFilter::Selected => picker.selected.contains(&m.key()),
    }
}

/// Families in the order people look for them; everything else alphabetical.
const FAMILY_ORDER: &[&str] = &[
    "Claude", "ChatGPT", "Gemini", "Grok", "Muse", "Kimi", "DeepSeek", "Qwen", "GLM", "MiniMax", "Llama", "Mistral",
    "Gemma", "GPT-OSS", "Nano Banana", "GPT Image", "FLUX",
];
/// The list name for a model's family; image makers that share a family with
/// a chat model get "Image" added ("Qwen Image").
fn group_name(m: &ModelInfo) -> String {
    if m.kind == ModelKind::Image
        && !m.family.contains("Image")
        && !["Nano Banana", "FLUX", "DALL·E", "Seedream", "Ideogram", "Stable Diffusion", "Imagen"].contains(&m.family.as_str())
    {
        format!("{} Image", m.family)
    } else {
        m.family.clone()
    }
}

/// One model per family: the one already chosen, else the family's best
/// (newest flagship, reached directly rather than via Together when possible).
fn one_per_family<'a>(models: Vec<&'a ModelInfo>, picker: &Picker) -> Vec<&'a ModelInfo> {
    let mut best: Vec<(String, &'a ModelInfo)> = Vec::new();
    let score = |m: &ModelInfo| {
        (
            picker.selected.contains(&m.key()),
            !data::is_niche(&m.id),
            m.provider != crate::data::Provider::Together,
            data::rank(m),
            m.created,
        )
    };
    for m in models {
        let name = group_name(m);
        match best.iter_mut().find(|(g, _)| *g == name) {
            Some((_, cur)) => {
                let (a, b) = (score(m), score(cur));
                if (a.0, a.1, a.2).cmp(&(b.0, b.1, b.2)).then(a.3.total_cmp(&b.3)).then(a.4.cmp(&b.4)).is_gt() {
                    *cur = m;
                }
            }
            None => best.push((name, m)),
        }
    }
    let order = |g: &str| FAMILY_ORDER.iter().position(|f| *f == g).unwrap_or(FAMILY_ORDER.len());
    best.sort_by(|(a, ma), (b, mb)| {
        (ma.kind == ModelKind::Image)
            .cmp(&(mb.kind == ModelKind::Image))
            .then(order(a).cmp(&order(b)))
            .then(a.to_lowercase().cmp(&b.to_lowercase()))
    });
    best.into_iter().map(|(_, m)| m).collect()
}

/// `plain` shows just the family ("ChatGPT") with the exact model underneath.
fn model_row<'a>(m: &'a ModelInfo, selected: bool, plain: bool, draws: bool, p: Pal) -> Element<'a, Message> {
    let (title, subtitle) = if plain {
        let model = if m.variant.is_empty() { m.id.clone() } else { m.variant.clone() };
        (group_name(m), format!("{model} · {}", m.provider.label()))
    } else {
        (m.full_name(), format!("{} · {}", m.provider.label(), truncate(&m.id, 56)))
    };
    let kind_icon = match m.kind {
        ModelKind::Image => Icon::Image,
        ModelKind::Chat if m.vision => Icon::Eye,
        ModelKind::Chat => Icon::Chat,
    };
    let mut badges = row![].spacing(6).align_y(Alignment::Center);
    let mut caps = data::capabilities(m);
    if draws && !caps.contains(&Capability::MakesImages) {
        caps.insert(0, Capability::MakesImages);
    }
    for cap in caps {
        let (bg, fg, icon) = match cap {
            Capability::MakesImages => (p.accent_soft, p.accent, Some(Icon::Image)),
            Capability::SeesImages => (p.accent_soft, p.accent, Some(Icon::Eye)),
            Capability::Reasoning => (p.accent_soft, p.accent, Some(Icon::Sparkles)),
            _ => (p.raised, p.muted, None),
        };
        let mut content = row![].spacing(4).align_y(Alignment::Center);
        if let Some(icon) = icon {
            content = content.push(style::icon(icon, 11.0, fg));
        }
        content = content.push(text(cap.label()).size(11).font(SEMIBOLD));
        badges = badges.push(tooltip(
            container(content).padding([2, 8]).style(style::badge(bg, fg)),
            container(
                text(cap.hint())
                .size(11.5)
                .color(p.text),
            )
            .padding([6, 10])
            .style(style::panel(p, 8.0)),
            tooltip::Position::Top,
        ));
    }
    if m.kind == ModelKind::Chat
        && let (Some(i), Some(o)) = (m.price_in, m.price_out)
    {
        let price = if (i - o).abs() < 1e-9 { format!("${}/M", fmt_price(i)) } else { format!("${} · ${}/M", fmt_price(i), fmt_price(o)) };
        badges = badges.push(text(price).size(11.5).color(p.faint));
    }

    let check: Element<'a, Message> = if selected {
        container(style::icon(Icon::Check, 13.0, p.on_accent))
            .width(22)
            .height(22)
            .center_x(22)
            .center_y(22)
            .style(style::dot(p.accent))
            .into()
    } else {
        container(text(""))
            .width(22)
            .height(22)
            .style(move |_| container::Style {
                border: iced::Border { color: p.border, width: 1.5, radius: 999.0.into() },
                ..Default::default()
            })
            .into()
    };

    button(
        row![
            container(style::icon(kind_icon, 16.0, if selected { p.accent } else { p.muted }))
                .width(34)
                .height(34)
                .center_x(34)
                .center_y(34)
                .style(style::panel(p, 9.0)),
            column![
                text(truncate(&title, 44)).size(14).font(SEMIBOLD).color(p.text),
                text(subtitle).size(11.5).color(p.faint),
            ]
            .spacing(2)
            .width(Length::Fill),
            badges,
            check,
        ]
        .spacing(12)
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([8, 10])
    .style(style::option(p, selected))
    .on_press(Message::PickerToggle(m.key()))
    .into()
}

fn fmt_price(v: f64) -> String {
    if v >= 10.0 { format!("{v:.0}") } else if v >= 1.0 { format!("{v:.2}") } else { format!("{v:.2}") }
}

fn search_hit(m: &ModelInfo, query: &str) -> bool {
    query.is_empty()
        || query.split_whitespace().all(|q| {
            m.full_name().to_lowercase().contains(q)
                || m.id.to_lowercase().contains(q)
                || m.provider.label().to_lowercase().contains(q)
        })
}
