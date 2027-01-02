//! The parts that Seized Desktop's panels have in common.

use iced::{
    Alignment::Center,
    Element,
    Length::Fill,
    Padding,
    widget::{canvas, column, container, mouse_area, row, space, stack, text},
};

use std::time::Duration;

use super::{
    Brackets, back,
    motion::{self, Curtain, Field, Locking},
    solid::solid,
};
use crate::theme::{BOLD, MUTED, signal, size, styles};

/// How long a window takes to open.
pub const OPENING: Duration = Duration::ZERO;

/// How far every panel stays from the edges of the screen, once open: not at
/// all, so Seized Desktop covers the whole screen, the desktop's bars included.
const EDGE: f32 = 0.0;

/// Puts `content` in a panel that fills the screen up to a small edge, as all
/// of Seized Desktop's windows do. As it opens, the brackets lock on, a line sweeps
/// down over a faint grid and the content appears from the top down, by
/// itself. A click beside the panel gives `close`.
pub fn framed<'a, Message: Clone + 'a>(
    content: impl Into<Element<'a, Message>>,
    close: Message,
) -> Element<'a, Message> {
    let content = with_back(content, &close);
    let panel = stack![opening(content), canvas(Locking).width(Fill).height(Fill),];
    around(panel, EDGE, close)
}

/// The same panel, for a window that redraws while it opens and so can also
/// let the panel grow out of the middle. `opened` is how long ago it opened.
pub fn framed_open<'a, Message: Clone + 'a>(
    content: impl Into<Element<'a, Message>>,
    opened: Duration,
    close: Message,
) -> Element<'a, Message> {
    let settled = motion::progress(opened, Duration::ZERO, OPENING);
    let content = with_back(content, &close);
    let field = canvas(Field).width(Fill).height(Fill);
    let panel = stack![
        container(stack![field, content]).style(styles::panel),
        canvas(Brackets { progress: settled })
            .width(Fill)
            .height(Fill),
    ];
    around(panel, EDGE + 30.0 * (1.0 - settled), close)
}

/// `content` under the way back to the menu, when the menu opened it.
fn with_back<'a, Message: Clone + 'a>(
    content: impl Into<Element<'a, Message>>,
    close: &Message,
) -> Element<'a, Message> {
    if back::is_offered() {
        column![back::bar(close.clone()), rule(), content.into()].into()
    } else {
        content.into()
    }
}

/// The dimmed screen around a panel, `inset` from the edges.
fn around<'a, Message: Clone + 'a>(
    panel: impl Into<Element<'a, Message>>,
    inset: f32,
    close: Message,
) -> Element<'a, Message> {
    // `solid` keeps clicks inside the panel from counting.
    mouse_area(
        container(solid(panel))
            .padding(inset)
            .width(Fill)
            .height(Fill)
            .style(styles::backdrop),
    )
    .on_press(close)
    .into()
}

/// The panel, with the grid behind the content and the curtain over it.
fn opening<'a, Message: 'a>(content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    container(stack![
        canvas(Field).width(Fill).height(Fill),
        content.into(),
        canvas(Curtain).width(Fill).height(Fill),
    ])
    .style(styles::panel)
    .into()
}

pub fn header<'a, Message: 'a>() -> Element<'a, Message> {
    row![
        text("SEIZED DESKTOP")
            .font(BOLD)
            .size(size::BODY)
            .color(signal()),
        space::horizontal(),
        text(concat!("v", env!("CARGO_PKG_VERSION")))
            .size(size::SMALL)
            .color(MUTED),
    ]
    .align_y(Center)
    .padding(Padding::from([20, 28]).bottom(0))
    .into()
}

/// A key and what it does.
pub fn hint<'a, Message: 'a>(key: &'a str, action: &'a str) -> Element<'a, Message> {
    // In a window the menu opened, Esc goes back to the menu.
    let action = if key == "Esc" && back::is_offered() {
        "menu"
    } else {
        action
    };
    row![
        text(key).font(BOLD).size(size::SMALL),
        text(action).size(size::SMALL).color(MUTED),
    ]
    .spacing(8)
    .into()
}

pub fn rule<'a, Message: 'a>() -> Element<'a, Message> {
    container(space())
        .width(Fill)
        .height(1)
        .style(styles::rule)
        .into()
}

pub fn vertical_rule<'a, Message: 'a>() -> Element<'a, Message> {
    container(space())
        .width(1)
        .height(Fill)
        .style(styles::rule)
        .into()
}

/// The first line with something on it, no longer than a row can show.
pub fn first_line(text: &str) -> &str {
    let line = text
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or_default();
    let end = line.char_indices().nth(80);
    end.map_or(line, |(end, _)| &line[..end])
}
