//! Draws the timer window.

use desktop_core::ToolId;
use desktop_core::timer::Timer;
use iced::{
    Alignment::Center,
    Element,
    Length::{Fill, FillPortion},
    Padding, mouse,
    widget::{button, column, container, mouse_area, row, space, text, text::Wrapping, text_input},
};

use super::state::{Input, Timers};
use crate::{
    icons::{Glyph, glyph},
    theme::{BOLD, FONT, MUTED, PENDING, signal, size, styles},
    widgets::panel::{framed, header, hint, rule, vertical_rule},
};

pub const PROMPT: &str = "prompt";

pub fn view(timers: &Timers) -> Element<'_, Input> {
    let prompt = row![
        glyph(Glyph::Tool(ToolId::Timer), 24.0, MUTED),
        text_input("10m tea", &timers.query)
            .id(PROMPT)
            .on_input(Input::Type)
            .on_submit(Input::Start)
            .size(size::PROMPT)
            .padding(0)
            .style(styles::prompt),
    ]
    .spacing(16)
    .align_y(Center)
    .height(76)
    .padding([0, 28]);

    let footer = row![
        hint("Enter", "start"),
        hint("↑↓", "choose"),
        hint("Del", "stop a timer"),
        hint("Esc", "close"),
        space::horizontal(),
        text(timers.problem.as_deref().unwrap_or_default())
            .size(size::SMALL)
            .color(PENDING),
    ]
    .spacing(22)
    .align_y(Center)
    .height(46)
    .padding([0, 28]);

    let panel = column![
        header(),
        prompt,
        rule(),
        row![list(timers), vertical_rule(), next(timers)].height(Fill),
        rule(),
        footer,
    ];
    framed(panel, Input::Close)
}

/// What Enter would start, or what can be typed.
fn next(timers: &Timers) -> Element<'_, Input> {
    let content = if let Some((left, clock)) = timers.preview() {
        column![
            text(left).font(BOLD).size(72).color(signal()),
            text(format!("Rings at {clock}")).size(size::ITEM),
            button(text("Start").font(BOLD).center().width(Fill))
                .on_press(Input::Start)
                .padding([10, 18])
                .width(170)
                .style(styles::run_button),
        ]
        .spacing(22)
    } else {
        let example = |written, meaning| {
            row![
                text(written).font(BOLD).width(150),
                text(meaning).color(MUTED)
            ]
        };
        column![
            text("Type a time").font(BOLD).size(size::TITLE),
            example("10m tea", "in ten minutes"),
            example("1h30", "in an hour and a half"),
            example("45s", "in 45 seconds"),
            example("14:30 call", "when the clock says so"),
        ]
        .spacing(14)
    };
    container(content)
        .center_y(Fill)
        .width(FillPortion(10))
        .padding([0, 48])
        .into()
}

fn list(timers: &Timers) -> Element<'_, Input> {
    let list: Element<_> = if timers.is_empty() {
        container(text("No timers are running.").color(MUTED))
            .padding([16, 28])
            .into()
    } else {
        let rows = timers.rows().enumerate();
        column(rows.map(|(row, (timer, left, selected))| timer_row(row, timer, left, selected)))
            .into()
    };
    mouse_area(
        container(list)
            .padding([8, 0])
            .width(FillPortion(11))
            .height(Fill),
    )
    .on_scroll(|delta| {
        let (mouse::ScrollDelta::Lines { y, .. } | mouse::ScrollDelta::Pixels { y, .. }) = delta;
        Input::Scroll(if y < 0.0 { 1 } else { -1 })
    })
    .into()
}

fn timer_row(row: usize, timer: &Timer, left: String, selected: bool) -> Element<'_, Input> {
    let name = if timer.text.is_empty() {
        "Timer"
    } else {
        &timer.text
    };
    let content = row![
        container(space())
            .width(3)
            .height(Fill)
            .style(styles::marker(selected)),
        container(
            text(name)
                .size(size::ITEM)
                .font(if selected { BOLD } else { FONT })
                .wrapping(Wrapping::None),
        )
        .clip(true)
        .width(Fill),
        text(left).size(size::ITEM).font(BOLD),
        button(text("×").size(size::ITEM).line_height(1.0))
            .on_press(Input::Cancel(row))
            .padding([6, 10])
            .style(styles::quiet),
    ]
    .spacing(25)
    .align_y(Center)
    .height(50)
    .padding(Padding::ZERO.right(14));
    container(content).into()
}
