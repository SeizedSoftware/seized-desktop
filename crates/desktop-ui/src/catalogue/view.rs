//! Draws the catalogue.

use desktop_core::catalogue::Item;
use iced::{
    Alignment::Center,
    ContentFit, Element,
    Length::Fill,
    Padding, mouse,
    widget::{
        button, column, container, image, mouse_area, row, scrollable, space, stack, text,
        text::Wrapping, text_input,
    },
};

use super::{
    SMALL,
    state::{Catalogue, Choice, Filter, Input, STEP},
};
use crate::{
    theme::{BOLD, FONT, INK, MUTED, PENDING, signal, size, styles},
    widgets::panel::{framed, hint, rule, vertical_rule},
};

/// The fields' ids, to give them focus.
pub const PROMPT: &str = "prompt";
pub const LABELS: &str = "labels";

/// The list of pictures, to move it.
pub const SIDEBAR: &str = "sidebar";

const SIDEBAR_WIDTH: u32 = 264;

pub fn view(catalogue: &Catalogue) -> Element<'_, Input> {
    let panel = column![
        prompt(catalogue),
        filters(catalogue),
        rule(),
        row![sidebar(catalogue), vertical_rule(), preview(catalogue)].height(Fill),
        rule(),
        footer(catalogue),
    ];
    framed(panel, Input::Close)
}

fn prompt(catalogue: &Catalogue) -> Element<'_, Input> {
    let field = match &catalogue.labels {
        Some(labels) => text_input("Labels, with commas between them", labels)
            .id(LABELS)
            .on_input(Input::Labels),
        None => text_input(
            "Search by text in the picture, label or date",
            &catalogue.query,
        )
        .id(PROMPT)
        .on_input(Input::Search),
    };
    let sign = if catalogue.labels.is_some() { "#" } else { ">" };
    row![
        text(sign).font(BOLD).size(size::PROMPT).color(signal()),
        field.size(size::PROMPT).padding(0).style(styles::prompt),
    ]
    .spacing(16)
    .align_y(Center)
    .height(68)
    .padding([0, 28])
    .into()
}

fn footer(catalogue: &Catalogue) -> Element<'_, Input> {
    let hints = if catalogue.labels.is_some() {
        row![hint("Enter", "save labels"), hint("Esc", "cancel")]
    } else {
        row![
            hint("Enter", "edit"),
            hint("Ctrl+C", "copy"),
            hint("Ctrl+S", "star"),
            hint("Ctrl+L", "label"),
            hint("Shift+arrows", "choose more"),
            hint("Shift+Del", "trash"),
            hint("Esc", "close"),
        ]
    };
    let (message, color) = if let Some(notice) = &catalogue.notice {
        (notice.clone(), INK)
    } else if let Some((read, all)) = catalogue.progress() {
        (format!("Reading text {read} of {all}"), MUTED)
    } else {
        match (catalogue.marked(), catalogue.count()) {
            (_, 0) => (String::new(), MUTED),
            (0, count) => (format!("{} of {count}", catalogue.selected() + 1), MUTED),
            (marked, _) => (format!("{marked} chosen"), INK),
        }
    };
    row![
        hints.spacing(22),
        space::horizontal(),
        text(message).size(size::SMALL).color(color),
    ]
    .align_y(Center)
    .height(46)
    .padding([0, 28])
    .into()
}

fn filters(catalogue: &Catalogue) -> Element<'_, Input> {
    let groups = catalogue.filters().into_iter().flatten();
    let filters = groups.map(|(filter, count)| filter_button(filter, count, &catalogue.filter));
    container(row(filters).spacing(6).wrap().vertical_spacing(6))
        .padding(Padding::from([0, 28]).bottom(14))
        .into()
}

fn filter_button<'a>(filter: Filter, count: usize, chosen: &Filter) -> Element<'a, Input> {
    let is_chosen = filter == *chosen;
    let name = match &filter {
        Filter::All => "All".to_owned(),
        Filter::Starred => "★ Starred".to_owned(),
        Filter::Label(name) => format!("# {name}"),
        Filter::Month(name) => name.clone(),
    };
    let content = row![
        text(name)
            .size(size::SMALL)
            .font(if is_chosen { BOLD } else { FONT })
            .wrapping(Wrapping::None),
        text(count.to_string()).size(size::SMALL).color(MUTED),
    ]
    .spacing(8);
    button(content)
        .on_press(Input::Filter(filter))
        .padding([5, 10])
        .style(styles::tool(is_chosen))
        .into()
}

/// All pictures below each other. Only the ones that can be seen are drawn.
fn sidebar(catalogue: &Catalogue) -> Element<'_, Input> {
    let shown = catalogue.shown();
    let room = |places: usize| space().height(places as f32 * STEP);
    let mut list = column![room(shown.start)];
    for place in shown.clone() {
        if let Some((item, chosen)) = catalogue.at(place) {
            list = list.push(tile(catalogue, place, item, chosen));
        }
    }
    let list = list.push(room(catalogue.count() - shown.end));
    scrollable(list)
        .id(SIDEBAR)
        .on_scroll(|view| Input::Scrolled(view.absolute_offset().y, view.bounds().height))
        .width(SIDEBAR_WIDTH)
        .height(Fill)
        .into()
}

fn tile<'a>(
    catalogue: &'a Catalogue,
    place: usize,
    item: &'a Item,
    chosen: bool,
) -> Element<'a, Input> {
    let star = if item.starred { "★" } else { "" };
    let caption = row![
        container(
            text(&item.when)
                .size(size::SMALL)
                .color(if chosen { INK } else { MUTED })
                .wrapping(Wrapping::None),
        )
        .clip(true)
        .width(Fill),
        text(star).size(size::SMALL).color(PENDING),
    ];
    let picture = match catalogue.picture(&item.id) {
        Some(picture) => container(
            image(picture.clone())
                .content_fit(ContentFit::ScaleDown)
                .width(Fill)
                .height(Fill),
        )
        .padding(1)
        .into(),
        None => missing(catalogue, item),
    };
    let mut face = stack![picture];
    if catalogue.is_marked(item) {
        let mark = container(space()).width(14).height(14).style(styles::badge);
        face = face.push(container(mark).padding(6));
    }
    let content = column![
        container(face)
            .width(Fill)
            .height(Fill)
            .style(styles::screen),
        caption,
    ]
    .spacing(6);
    let tile = container(content)
        .padding(8)
        .width(Fill)
        .height(Fill)
        .style(styles::tile(chosen, catalogue.is_marked(item)));
    mouse_area(container(tile).padding(Padding::from([4, 14])).height(STEP))
        .on_press(Input::Click(place))
        .on_double_click(Input::Open(place))
        .interaction(mouse::Interaction::Pointer)
        .into()
}

fn missing<'a>(catalogue: &Catalogue, item: &Item) -> Element<'a, Input> {
    if catalogue.is_broken(&item.id) {
        let message = text("Cannot be shown").size(size::SMALL).color(MUTED);
        return container(message).center(Fill).into();
    }
    space().width(Fill).height(Fill).into()
}

/// The chosen picture, as large as fits, and what can be done with it.
fn preview(catalogue: &Catalogue) -> Element<'_, Input> {
    let Some((item, _)) = catalogue.at(catalogue.selected()) else {
        let message = if catalogue.is_empty() {
            "No screenshots yet. Save one, and it shows up here."
        } else {
            "No screenshot matches that."
        };
        return container(text(message)).center(Fill).into();
    };
    // The small one is there sooner.
    let picture = match (catalogue.large(&item.id), catalogue.picture(&item.id)) {
        (Some(picture), _) => large(picture, false),
        (None, Some(picture)) => large(picture, true),
        (None, None) => missing(catalogue, item),
    };
    let picture = mouse_area(container(picture).center(Fill).style(styles::screen))
        .on_scroll(Input::Turn)
        .on_double_click(Input::Finish(Choice::Edit));
    column![picture, about(item)]
        .spacing(14)
        .padding(18)
        .width(Fill)
        .into()
}

/// Fills the room, but a small picture grows to twice its size at most: larger
/// is only blurry. The one from the sidebar may be smaller than the real one.
fn large<'a>(picture: &image::Handle, from_sidebar: bool) -> Element<'a, Input> {
    let (width, height) = match picture {
        image::Handle::Rgba { width, height, .. } => (*width, *height),
        _ => (SMALL, SMALL),
    };
    let is_shrunk = from_sidebar && width.max(height) >= SMALL;
    let most = |length: u32| {
        if is_shrunk {
            f32::INFINITY
        } else {
            length as f32 * 2.0
        }
    };
    let picture = image(picture.clone())
        .content_fit(ContentFit::Contain)
        .width(Fill)
        .height(Fill);
    container(picture)
        .padding(1)
        .max_width(most(width))
        .max_height(most(height))
        .into()
}

fn about(item: &Item) -> Element<'_, Input> {
    let act = |label, input| {
        button(text(label).size(size::SMALL))
            .on_press(input)
            .padding([8, 14])
            .style(styles::key)
    };
    let mut known = vec![item.id.clone()];
    known.extend(item.labels.iter().map(|label| format!("# {label}")));
    let title = row![
        text(&item.when).font(BOLD).size(size::ITEM),
        text(if item.starred { "★" } else { "" }).color(PENDING),
    ]
    .spacing(10)
    .align_y(Center);
    let known = text(known.join("   "))
        .size(size::SMALL)
        .color(MUTED)
        .wrapping(Wrapping::None);
    row![
        container(column![title, known].spacing(4))
            .clip(true)
            .width(Fill),
        act("Copy", Input::Finish(Choice::Copy)),
        act("Pin", Input::Finish(Choice::Pin)),
        act(if item.starred { "Unstar" } else { "Star" }, Input::Star),
        act("Labels", Input::EditLabels),
        act("Trash", Input::Delete),
        button(text("Edit").font(BOLD).size(size::SMALL))
            .on_press(Input::Finish(Choice::Edit))
            .padding([8, 24])
            .style(styles::run_button),
    ]
    .spacing(8)
    .align_y(Center)
    .into()
}
