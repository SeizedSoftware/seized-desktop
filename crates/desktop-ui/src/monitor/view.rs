//! Draws the system monitor.

use std::collections::VecDeque;

use desktop_core::{
    files,
    meter::{Graphics, Program, Reading},
};
use iced::{
    Alignment::Center,
    Element,
    Length::Fill,
    Padding,
    alignment::Horizontal::Right,
    mouse,
    widget::{
        button, canvas, column, container, mouse_area, row, space, text, text::Wrapping, text_input,
    },
};

use super::{
    graph::Graph,
    state::{Input, Monitor, Order},
};
use crate::{
    icons::{Glyph, glyph},
    theme::{BOLD, FONT, INK, MUTED, PENDING, faded, signal, size, styles},
    widgets::panel::{framed, header, hint, rule, vertical_rule},
};

/// The field's id, to give it focus.
pub const PROMPT: &str = "prompt";

pub fn view(monitor: &Monitor) -> Element<'_, Input> {
    let Some(reading) = &monitor.reading else {
        let wait = container(text("Looking").color(MUTED)).center(Fill);
        return framed(column![header(), wait], Input::Close);
    };
    let panel = column![
        header(),
        space().height(16),
        rule(),
        meters(monitor, reading),
        rule(),
        search(monitor),
        programs(monitor),
        rule(),
        footer(monitor),
    ];
    framed(panel, Input::Close)
}

fn meters<'a>(monitor: &'a Monitor, reading: &Reading) -> Element<'a, Input> {
    let percent = |part: f32| format!("{:.0}%", part * 100.0);
    let heat = |heat: Option<f32>| heat.map_or(String::new(), |heat| format!("{heat:.0} °C"));
    let memory = reading.memory;
    let history = &monitor.history;
    let mut parts = vec![
        meter(
            "Processor",
            percent(reading.processor),
            heat(reading.heat),
            &history.processor,
        ),
        vertical_rule(),
        meter(
            "Memory",
            percent(memory.part()),
            format!(
                "{} of {}",
                files::size(memory.used),
                files::size(memory.size)
            ),
            &history.memory,
        ),
        vertical_rule(),
    ];
    if let Some(graphics) = reading.graphics {
        let (value, detail) = match graphics {
            Graphics::Asleep => ("Off".to_owned(), "to save power".to_owned()),
            Graphics::Awake {
                busy,
                memory,
                heat: degrees,
            } => {
                let memory = memory.map(|memory| files::size(memory.used));
                let details = [memory.unwrap_or_default(), heat(degrees)];
                (percent(busy), details.join("  "))
            }
        };
        parts.push(meter("Graphics", value, detail, &history.graphics));
        parts.push(vertical_rule());
    }
    parts.push(meter(
        "Network",
        format!("{}/s", files::size(reading.received)),
        format!("{}/s sent", files::size(reading.sent)),
        &history.network,
    ));
    row(parts).height(146).into()
}

fn meter<'a>(
    name: &'a str,
    value: String,
    detail: String,
    history: &'a VecDeque<f32>,
) -> Element<'a, Input> {
    column![
        row![
            text(name).size(size::SMALL).color(MUTED),
            space::horizontal(),
            text(detail)
                .size(size::SMALL)
                .color(MUTED)
                .wrapping(Wrapping::None),
        ],
        text(value)
            .font(BOLD)
            .size(size::TITLE)
            .wrapping(Wrapping::None),
        canvas(Graph(history)).width(Fill).height(Fill),
    ]
    .spacing(6)
    .padding([14, 20])
    .width(Fill)
    .into()
}

fn search(monitor: &Monitor) -> Element<'_, Input> {
    let field = text_input("Find a program", &monitor.query)
        .id(PROMPT)
        .on_input(Input::Search)
        .size(size::ITEM)
        .padding(0)
        .style(styles::prompt);
    let order = |label, order| {
        button(text(label).size(size::SMALL))
            .on_press(Input::Order(order))
            .padding([5, 12])
            .style(styles::tool(monitor.order == order))
    };
    row![
        glyph(Glyph::Search, 18.0, MUTED),
        field,
        order("Processor", Order::Processor),
        order("Memory", Order::Memory),
    ]
    .spacing(12)
    .align_y(Center)
    .height(50)
    .padding([0, 28])
    .into()
}

fn programs(monitor: &Monitor) -> Element<'_, Input> {
    let rows = monitor.rows().enumerate();
    let rows: Vec<_> = rows
        .map(|(place, (program, selected))| line(place, program, selected))
        .collect();
    if rows.is_empty() {
        let message = text("No program has that name.").color(MUTED);
        return container(message).center(Fill).into();
    }
    mouse_area(container(column(rows)).width(Fill).height(Fill))
        .on_scroll(|delta| {
            let (mouse::ScrollDelta::Lines { y, .. } | mouse::ScrollDelta::Pixels { y, .. }) =
                delta;
            Input::Scroll(if y < 0.0 { 1 } else { -1 })
        })
        .into()
}

fn line(place: usize, program: &Program, selected: bool) -> Element<'_, Input> {
    let count = match program.processes {
        1 => String::new(),
        count => format!("{count} processes"),
    };
    // As a part of the whole computer, like the meter above.
    let processor = program.processor * 100.0;
    let busy = processor >= 5.0;
    let content = row![
        container(space())
            .width(3)
            .height(Fill)
            .style(styles::marker(selected)),
        container(
            text(&program.name)
                .font(if selected { BOLD } else { FONT })
                .wrapping(Wrapping::None)
        )
        .clip(true)
        .width(Fill),
        text(count).size(size::SMALL).color(MUTED),
        text(format!("{processor:.1}%"))
            .font(if busy { BOLD } else { FONT })
            .color(if busy { signal() } else { INK })
            .width(90)
            .align_x(Right),
        text(files::size(program.memory)).width(100).align_x(Right),
    ]
    .spacing(17)
    .align_y(Center)
    .padding(Padding::ZERO.right(28).left(8))
    .height(29);
    let content = container(content).width(Fill).style(move |_| {
        if selected {
            container::background(faded(INK, 0.08))
        } else {
            container::Style::default()
        }
    });
    mouse_area(content)
        .on_press(Input::Click(place))
        .interaction(mouse::Interaction::Pointer)
        .into()
}

fn footer(monitor: &Monitor) -> Element<'_, Input> {
    let plain = |label: String, input| {
        button(text(label).size(size::SMALL))
            .on_press(input)
            .padding([7, 14])
            .style(styles::key)
    };
    let strong = |label, input| {
        button(text(label).font(BOLD).size(size::SMALL))
            .on_press_maybe(input)
            .padding([8, 16])
            .style(styles::run_button)
    };
    let content = if let Some(question) = &monitor.question {
        let name = &question.name;
        let (ask, label) = if question.force {
            (format!("{name} is still there. End it at once?"), "End it")
        } else {
            let question = match question.processes {
                1 => format!("Stop {name}?"),
                count => format!("Stop {name}, with {count} processes?"),
            };
            (question, "Stop")
        };
        row![
            text(ask).font(BOLD),
            text("You may lose what is not saved")
                .size(size::SMALL)
                .color(PENDING),
            space::horizontal(),
            plain("Keep it".to_owned(), Input::Keep),
            strong(label, Some(Input::Confirm)),
        ]
    } else {
        let awake = match monitor.awake {
            Some(left) => format!("Screen stays on, {} min left", left.as_secs().div_ceil(60)),
            None => "Keep the screen on for an hour".to_owned(),
        };
        let light = container(space())
            .width(10)
            .height(10)
            .style(styles::knob(monitor.awake.is_some()));
        let left: Element<_> = match &monitor.problem {
            Some(problem) => text(problem).size(size::SMALL).color(PENDING).into(),
            None => row![
                hint("Tab", "order"),
                hint("Ctrl+K", "screen on"),
                hint("Esc", "close")
            ]
            .spacing(20)
            .into(),
        };
        let stop = monitor.can_stop().then_some(Input::Stop);
        row![
            left,
            space::horizontal(),
            light,
            plain(awake, Input::Awake),
            strong("Stop program", stop),
        ]
    };
    content
        .spacing(14)
        .align_y(Center)
        .height(50)
        .padding([0, 28])
        .into()
}
