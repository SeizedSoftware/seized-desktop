//! Draws the disk space finder.

use desktop_core::{
    files,
    space::{Item, age},
};
use iced::{
    Alignment::Center,
    Element,
    Length::{Fill, FillPortion},
    Padding, mouse,
    widget::{button, column, container, mouse_area, row, space, text, text::Wrapping},
};

use super::{
    About,
    state::{Input, Space, Tab},
};
use crate::{
    theme::{BOLD, FONT, INK, MUTED, PENDING, faded, signal, size, styles},
    widgets::panel::{framed, header, hint, rule},
};

pub fn view<'a>(state: &'a Space, about: &'a About) -> Element<'a, Input> {
    let body = match (&state.tree, &state.problem) {
        (Some(_), _) => list(state, about),
        (None, Some(problem)) => container(text(problem)).center(Fill).into(),
        (None, None) => container(
            column![
                text("Measuring").color(MUTED),
                text(files::size(state.found)).font(BOLD).size(44),
            ]
            .spacing(10)
            .align_x(Center),
        )
        .center(Fill)
        .into(),
    };
    let panel = column![
        header(),
        top(state, about),
        rule(),
        container(body).height(Fill),
        rule(),
        footer(state),
    ];
    framed(panel, Input::Close)
}

fn top<'a>(state: &'a Space, about: &'a About) -> Element<'a, Input> {
    let tabs = Tab::ALL.map(|tab| {
        let (name, chosen) = match tab {
            Tab::Folders => ("Folders", state.tab == Some(tab)),
            Tab::Files => ("Large files", state.tab == Some(tab)),
            Tab::Builds => ("Can be made again", state.tab == Some(tab)),
        };
        button(text(name).font(if chosen { BOLD } else { FONT }))
            .on_press_maybe(state.tab.map(|_| Input::Tab(tab)))
            .padding([8, 16])
            .style(styles::tool(chosen))
            .into()
    });
    let disk = (about.size > 0).then(|| {
        let full = about.used as f32 / about.size as f32;
        let part = (full * 1000.0) as u16;
        let bar = row![
            container(space())
                .width(FillPortion(part.max(1)))
                .height(6)
                .style(styles::knob(true)),
            container(space())
                .width(FillPortion(1000_u16.saturating_sub(part).max(1)))
                .height(6)
                .style(styles::knob(false)),
        ];
        let words = format!(
            "{} of {} used",
            files::size(about.used),
            files::size(about.size)
        );
        column![text(words).size(size::SMALL).color(MUTED), bar]
            .spacing(7)
            .width(250)
    });
    row![row(tabs).spacing(6), space::horizontal(), disk]
        .align_y(Center)
        .height(72)
        .padding([0, 28])
        .into()
}

fn list<'a>(state: &'a Space, about: &'a About) -> Element<'a, Input> {
    let title: Element<_> = match state.tab {
        Some(Tab::Files) => note("The largest files in all folders"),
        Some(Tab::Builds) => {
            note("Builds and downloaded packages. The program that made them makes them again")
        }
        _ => path(state, about),
    };
    let title = row![
        container(title).clip(true).width(Fill),
        text(files::size(state.total())).font(BOLD)
    ]
    .align_y(Center)
    .height(44)
    .padding([0, 28]);
    let largest = state.largest();
    let rows = state.rows().enumerate();
    let rows: Vec<_> = rows
        .map(|(place, (item, selected, marked))| {
            line(place, item, selected, marked, largest, state.tab, about.now)
        })
        .collect();
    let rows: Element<_> = if rows.is_empty() {
        container(text("Nothing of at least 1 MB here.").color(MUTED))
            .center(Fill)
            .into()
    } else {
        mouse_area(container(column(rows).spacing(1)).width(Fill).height(Fill))
            .on_scroll(|delta| {
                let (mouse::ScrollDelta::Lines { y, .. } | mouse::ScrollDelta::Pixels { y, .. }) =
                    delta;
                Input::Scroll(if y < 0.0 { 1 } else { -1 })
            })
            .into()
    };
    column![title, rows].into()
}

fn note<'a>(words: &'a str) -> Element<'a, Input> {
    text(words).size(size::SMALL).color(MUTED).into()
}

/// The folders down to this one, to go back to.
fn path<'a>(state: &'a Space, about: &'a About) -> Element<'a, Input> {
    let folder = about.folder.as_str();
    let inside = state.folder.iter().filter_map(|name| name.to_str());
    let names = std::iter::once(folder).chain(inside).enumerate();
    let steps = names.map(|(depth, name)| {
        let name = if depth == 0 {
            name.to_owned()
        } else {
            format!("/ {name}")
        };
        button(text(name).size(size::SMALL).wrapping(Wrapping::None))
            .on_press(Input::Up(depth))
            .padding([4, 6])
            .style(styles::quiet)
            .into()
    });
    row(steps).into()
}

fn line<'a>(
    place: usize,
    item: &'a Item,
    selected: bool,
    marked: bool,
    largest: u64,
    tab: Option<Tab>,
    now: i64,
) -> Element<'a, Input> {
    // In its own folder the name is enough.
    let name = if tab == Some(Tab::Folders) {
        item.path.file_name().unwrap_or_default().to_string_lossy()
    } else {
        item.path.to_string_lossy()
    };
    let name = if item.is_folder {
        format!("{name}/")
    } else {
        name.into_owned()
    };
    let part = (item.bytes as f64 / largest as f64 * 1000.0) as u16;
    let bar = row![
        container(space())
            .width(FillPortion(part.max(4)))
            .height(8)
            .style(styles::knob(selected || marked)),
        space().width(FillPortion(1000_u16.saturating_sub(part).max(1))),
    ]
    .width(190);
    let content = row![
        container(space())
            .width(3)
            .height(Fill)
            .style(styles::marker(selected)),
        text(if marked { "x" } else { "-" })
            .font(BOLD)
            .color(if marked { signal() } else { MUTED }),
        container(
            text(name)
                .font(if item.is_folder { BOLD } else { FONT })
                .wrapping(Wrapping::None)
        )
        .clip(true)
        .width(Fill),
        text(age(now - item.changed)).size(size::SMALL).color(MUTED),
        bar,
        text(files::size(item.bytes))
            .width(76)
            .align_x(iced::alignment::Horizontal::Right),
    ]
    .spacing(16)
    .align_y(Center)
    .padding(Padding::ZERO.right(28).left(8))
    .height(33);
    let content = container(content).width(Fill).style(move |_| {
        if selected {
            container::background(faded(INK, 0.08))
        } else {
            container::Style::default()
        }
    });
    mouse_area(content)
        .on_press(Input::Click(place))
        .on_double_click(Input::Open(place))
        .interaction(mouse::Interaction::Pointer)
        .into()
}

fn footer(state: &Space) -> Element<'_, Input> {
    let (marked, bytes) = state.marked();
    let gone = state.gone();
    let message: Element<_> = if let Some(problem) = &state.problem {
        text(problem).size(size::SMALL).color(PENDING).into()
    } else if gone > 0 {
        let message = format!(
            "{} is in the trash. Empty the trash to get the space.",
            files::size(gone)
        );
        row![
            text(message).size(size::SMALL),
            button(hint("Ctrl+Z", "undo"))
                .on_press(Input::Undo)
                .padding([6, 10])
                .style(styles::key),
        ]
        .align_y(Center)
        .spacing(18)
        .into()
    } else {
        row![
            hint("Enter", "open"),
            hint("Backspace", "folder up"),
            hint("Space", "choose"),
            hint("Tab", "next list"),
            hint("Del", "trash"),
            hint("Esc", "close"),
        ]
        .spacing(20)
        .into()
    };
    let label = if marked > 0 {
        format!("Move {} to the trash", files::size(bytes))
    } else {
        "Move to the trash".to_owned()
    };
    row![
        message,
        space::horizontal(),
        button(text(label).font(BOLD).size(size::SMALL))
            .on_press_maybe((marked > 0).then_some(Input::Trash))
            .padding([7, 16])
            .style(styles::run_button),
    ]
    .align_y(Center)
    .height(50)
    .padding([0, 28])
    .into()
}
