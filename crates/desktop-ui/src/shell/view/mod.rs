//! Draws the shell's surfaces.

mod bar;
mod panel;
mod toasts;
mod widgets;

pub use self::{
    bar::bar,
    panel::{PASSWORD, panel},
    toasts::toasts,
    widgets::widgets,
};

use iced::{
    Background, Border, Color, Element, Length, Theme,
    widget::{button, container, progress_bar, slider, text},
};

use crate::icons::{Glyph, glyph};
use crate::theme::{BOLD, INK, MUTED, PANEL, faded, signal, size};

/// A button on the bar or in a panel: nothing but its content, until the
/// pointer is on it.
fn quiet(lit: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let light = match (status, lit) {
            (button::Status::Pressed, _) => 0.18,
            (button::Status::Hovered, _) => 0.11,
            (_, true) => 0.08,
            _ => 0.0,
        };
        button::Style {
            background: (light > 0.0).then(|| Background::Color(faded(INK, light))),
            text_color: INK,
            border: iced::border::rounded(crate::theme::ROUND),
            ..button::Style::default()
        }
    }
}

/// A plate with a thin edge, over whatever is behind it.
fn plate(_: &Theme) -> container::Style {
    container::background(faded(PANEL, 0.97)).border(Border {
        color: faded(INK, 0.18),
        width: 1.0,
        radius: crate::theme::ROUND.into(),
    })
}

fn heading<'a, Message: 'a>(words: impl ToString) -> Element<'a, Message> {
    text(words.to_string())
        .font(BOLD)
        .size(size::SMALL)
        .color(MUTED)
        .into()
}

fn glyph_button<'a, Message: Clone + 'a>(
    which: Glyph,
    message: Message,
    lit: bool,
) -> Element<'a, Message> {
    let color = if lit { signal() } else { INK };
    button(container(glyph(which, 16.0, color)).center(Length::Fill))
        .on_press(message)
        .padding(0)
        .width(34)
        .height(34)
        .style(quiet(lit))
        .into()
}

fn bar_style(color: Color) -> impl Fn(&Theme) -> progress_bar::Style {
    move |_| progress_bar::Style {
        background: Background::Color(faded(INK, 0.14)),
        bar: Background::Color(color),
        border: Border::default(),
    }
}

fn slider_style(_: &Theme, status: slider::Status) -> slider::Style {
    let held = matches!(status, slider::Status::Hovered | slider::Status::Dragged);
    slider::Style {
        rail: slider::Rail {
            backgrounds: (
                Background::Color(signal()),
                Background::Color(faded(INK, 0.16)),
            ),
            width: 4.0,
            border: Border::default(),
        },
        handle: slider::Handle {
            shape: slider::HandleShape::Rectangle {
                width: 8,
                border_radius: 4.0.into(),
            },
            background: Background::Color(if held { signal() } else { INK }),
            border_width: 0.0,
            border_color: Color::TRANSPARENT,
        },
    }
}

/// `words`, cut to `most` letters.
fn cut(words: &str, most: usize) -> String {
    if words.chars().count() <= most {
        return words.to_owned();
    }
    let mut short: String = words.chars().take(most.saturating_sub(1)).collect();
    short.truncate(short.trim_end().len());
    short.push('…');
    short
}
