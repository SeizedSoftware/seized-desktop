//! What stands on the desktop, under the windows.

use desktop_core::{
    files,
    shell::{Corner, WidgetKind},
    timer::countdown,
};
use iced::{
    Alignment::Center,
    Element,
    Length::{Fill, Fixed},
    Theme,
    widget::{column, container, progress_bar, row, space, text, text::Wrapping},
};
use std::time::SystemTime;

use super::{bar_style, cut, heading};
use crate::{
    shell::state::{Input, Shell},
    theme::{BOLD, INK, MUTED, PANEL, faded, signal, size},
};

pub fn widgets(shell: &Shell, corner: Corner) -> Element<'_, Input> {
    column(shell.widgets(corner).map(|kind| {
        let content = match kind {
            WidgetKind::Clock => clock(shell),
            WidgetKind::Load => load(shell),
            WidgetKind::Timers => timers(shell),
            WidgetKind::Notes => notes(shell),
        };
        let card = container(content)
            .padding([14, 18])
            .width(Fill)
            .height(Fill)
            .style(|_: &Theme| {
                container::background(faded(PANEL, 0.78)).border(iced::Border {
                    color: faded(INK, 0.14),
                    width: 1.0,
                    radius: 0.0.into(),
                })
            });
        container(card)
            .height(Fixed(shell.widget_height(kind) as f32))
            .padding(iced::Padding::ZERO.bottom(12))
            .into()
    }))
    .into()
}

fn clock(shell: &Shell) -> Element<'_, Input> {
    let clock = &shell.clock;
    column![
        row![
            text(clock.hour.clone()).font(BOLD).size(64),
            text(":").font(BOLD).size(64).color(signal()),
            text(clock.minute.clone()).font(BOLD).size(64),
        ],
        text(clock.long_date.clone())
            .size(size::SMALL)
            .color(MUTED),
    ]
    .into()
}

fn load(shell: &Shell) -> Element<'_, Input> {
    let vitals = &shell.vitals;
    let line = |name: &'static str, part: f32, words: String| {
        let color = if part > 0.9 { signal() } else { INK };
        column![
            row![
                text(name).size(size::SMALL).color(MUTED),
                space::horizontal(),
                text(words).size(size::SMALL)
            ],
            progress_bar(0.0..=1.0, part)
                .girth(4)
                .style(bar_style(color)),
        ]
        .spacing(6)
    };
    column![
        line(
            "Processor",
            vitals.processor,
            format!("{:.0}%", vitals.processor * 100.0)
        ),
        line(
            "Memory",
            vitals.memory.part(),
            files::size(vitals.memory.used)
        ),
    ]
    .spacing(12)
    .into()
}

fn timers(shell: &Shell) -> Element<'_, Input> {
    let now = SystemTime::now();
    let rows = shell.timers.iter().take(4).map(|timer| {
        let left = timer.due.duration_since(now).unwrap_or_default();
        let name = if timer.text.is_empty() {
            "Timer"
        } else {
            &timer.text
        };
        line(
            cut(name, 18),
            Some(text(countdown(left)).font(BOLD).color(signal())),
        )
    });
    list("Timers", rows.collect(), "Nothing is running")
}

fn notes(shell: &Shell) -> Element<'_, Input> {
    let rows = shell.notes.iter().take(4);
    let rows = rows.map(|note| line(cut(note, 30), None));
    list("Notes", rows.collect(), "No notes yet")
}

fn line<'a>(words: String, end: Option<iced::widget::Text<'a>>) -> Element<'a, Input> {
    row![
        text(words).size(size::SMALL).wrapping(Wrapping::None),
        space::horizontal(),
        end.map(|end| end.size(size::SMALL)),
    ]
    .height(30)
    .align_y(Center)
    .into()
}

fn list<'a>(
    name: &'static str,
    rows: Vec<Element<'a, Input>>,
    empty: &'static str,
) -> Element<'a, Input> {
    let content: Element<_> = if rows.is_empty() {
        container(text(empty).size(size::SMALL).color(MUTED))
            .center_y(30)
            .into()
    } else {
        column(rows).into()
    };
    column![heading(name), content].spacing(6).into()
}
