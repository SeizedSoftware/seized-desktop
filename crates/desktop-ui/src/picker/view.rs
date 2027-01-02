//! Draws the window to choose files.

use desktop_core::files::Entry;
use iced::{
    Alignment::Center,
    Element,
    Length::Fill,
    Padding, mouse,
    widget::{button, column, container, mouse_area, row, space, text, text::Wrapping, text_input},
};

use super::state::{Input, Picker};
use crate::{
    theme::{BOLD, FONT, INK, MUTED, signal, size, styles},
    widgets::panel::{framed, header, hint, rule, vertical_rule},
};

/// The field's id, to give it focus.
pub const PROMPT: &str = "prompt";

pub fn view(picker: &Picker) -> Element<'_, Input> {
    let field = text_input(picker.question.title, &picker.query)
        .id(PROMPT)
        .on_input(Input::Search)
        .size(size::PROMPT)
        .padding(0)
        .style(styles::prompt);
    let prompt = row![
        text(">").font(BOLD).size(size::PROMPT).color(signal()),
        field
    ]
    .spacing(16)
    .align_y(Center)
    .height(76)
    .padding([0, 28]);
    let panel = column![
        header(),
        prompt,
        rule(),
        row![places(picker), vertical_rule(), files(picker)].height(Fill),
        rule(),
        footer(picker),
    ];
    framed(panel, Input::Close)
}

fn places(picker: &Picker) -> Element<'_, Input> {
    let rows = picker.places.iter().map(|(name, path)| {
        let chosen = *path == picker.folder;
        let content = row![
            container(space())
                .width(3)
                .height(Fill)
                .style(styles::marker(chosen)),
            text(name)
                .font(if chosen { BOLD } else { FONT })
                .wrapping(Wrapping::None),
        ]
        .spacing(17)
        .align_y(Center);
        button(content)
            .on_press(Input::Go(path.clone()))
            .padding(0)
            .width(Fill)
            .height(34)
            .style(styles::row(chosen))
            .into()
    });
    column(rows).spacing(2).padding([14, 0]).width(210).into()
}

fn files(picker: &Picker) -> Element<'_, Input> {
    let folder = text(picker.folder.display().to_string())
        .size(size::SMALL)
        .color(MUTED)
        .wrapping(Wrapping::None);
    let title = container(folder)
        .clip(true)
        .width(Fill)
        .padding(Padding::from([12, 20]));
    let list: Element<_> = if let Some(problem) = &picker.problem {
        container(text(problem)).center(Fill).into()
    } else if picker.is_empty() {
        let message = format!("No {} here.", picker.question.kind.name());
        container(text(message).color(MUTED)).center(Fill).into()
    } else {
        let rows = picker.rows().enumerate();
        let rows = rows.map(|(place, (entry, selected, marked))| {
            file(picker.question.many, place, entry, selected, marked)
        });
        mouse_area(container(column(rows).spacing(1)).width(Fill).height(Fill))
            .on_scroll(|delta| {
                let (mouse::ScrollDelta::Lines { y, .. } | mouse::ScrollDelta::Pixels { y, .. }) =
                    delta;
                Input::Scroll(if y < 0.0 { 1 } else { -1 })
            })
            .into()
    };
    column![title, list].width(Fill).into()
}

fn file(
    many: bool,
    place: usize,
    entry: &Entry,
    selected: bool,
    marked: bool,
) -> Element<'_, Input> {
    let sign = match (entry.is_folder, marked) {
        (true, _) => "/",
        (false, true) => "x",
        (false, false) if many => "-",
        (false, false) => " ",
    };
    let content = row![
        container(space())
            .width(3)
            .height(Fill)
            .style(styles::marker(selected)),
        text(sign)
            .font(BOLD)
            .color(if marked { signal() } else { MUTED })
            .width(12),
        container(
            text(&entry.name)
                .font(if entry.is_folder { BOLD } else { FONT })
                .wrapping(Wrapping::None),
        )
        .clip(true)
        .width(Fill),
        text(&entry.detail).size(size::SMALL).color(MUTED),
    ]
    .spacing(14)
    .align_y(Center)
    .padding(Padding::ZERO.right(20))
    .height(34);
    let content = container(content).width(Fill).style(move |_| {
        if selected {
            container::background(crate::theme::faded(INK, 0.08))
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

fn footer(picker: &Picker) -> Element<'_, Input> {
    let mut hints = row![hint("Enter", "open"), hint("Backspace", "folder up")].spacing(22);
    if picker.question.many {
        hints = hints.push(hint("Tab", "choose more"));
        hints = hints.push(hint("Ctrl+A", "all"));
    }
    hints = hints.push(hint("Esc", "close"));
    let count = picker.marked.len();
    let label = match count {
        0 => "Continue".to_owned(),
        _ => format!("Continue with {count}"),
    };
    row![
        hints,
        space::horizontal(),
        button(text(label).font(BOLD).size(size::SMALL))
            .on_press(Input::Finish)
            .padding([7, 16])
            .style(styles::run_button),
    ]
    .align_y(Center)
    .height(50)
    .padding([0, 28])
    .into()
}
