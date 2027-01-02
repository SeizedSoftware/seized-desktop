//! The parts that Seized Desktop's panels have in common.

use iced::{
    Alignment::Center,
    Element,
    Length::Fill,
    Padding,
    widget::{canvas, column, container, row, space, stack, text},
};

use super::{back, motion::Floor};
use crate::theme::{BOLD, MUTED, size, styles};

/// Puts `content` in a panel that covers the whole screen, the desktop's bars
/// included, as all of Seized Desktop's windows do.
pub fn framed<'a, Message: Clone + 'a>(
    content: impl Into<Element<'a, Message>>,
    close: Message,
) -> Element<'a, Message> {
    let floor = canvas(Floor).width(Fill).height(Fill);
    container(stack![floor, with_back(content, &close)])
        .width(Fill)
        .height(Fill)
        .style(styles::panel)
        .into()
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

pub fn header<'a, Message: 'a>() -> Element<'a, Message> {
    row![
        text("Seized Desktop").font(BOLD).size(size::BODY),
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
