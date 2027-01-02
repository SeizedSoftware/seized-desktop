//! How standard widgets look in Seized Desktop.

use iced::{
    Background, Border, Color, Theme,
    widget::{button, container, text_editor, text_input},
};

use super::{INK, MUTED, PANEL, ROUND, ROUNDER, faded, signal};

/// Around a picture in a catalogue.
pub fn tile(chosen: bool, marked: bool) -> impl Fn(&Theme) -> container::Style {
    let edge = match (chosen, marked) {
        (true, _) => signal(),
        (_, true) => faded(signal(), 0.5),
        _ => Color::TRANSPARENT,
    };
    move |_| {
        let light = if chosen || marked { 0.08 } else { 0.0 };
        container::background(faded(INK, light)).border(Border {
            color: edge,
            ..hairline()
        })
    }
}

/// On a picture that is chosen together with others.
pub fn badge(_: &Theme) -> container::Style {
    container::background(signal()).border(Border {
        color: PANEL,
        width: 2.0,
        radius: ROUND.into(),
    })
}

pub fn panel(_: &Theme) -> container::Style {
    container::background(PANEL)
}

/// The recessed screen that drawings appear on.
pub fn screen(_: &Theme) -> container::Style {
    container::background(faded(Color::BLACK, 0.28)).border(iced::border::rounded(ROUNDER))
}

pub fn rule(_: &Theme) -> container::Style {
    container::background(faded(INK, 0.16))
}

/// The bar beside a list row. Only the selected row's is visible.
pub fn marker(selected: bool) -> impl Fn(&Theme) -> container::Style {
    move |_| {
        container::background(if selected {
            signal()
        } else {
            Color::TRANSPARENT
        })
        .border(iced::border::rounded(2))
    }
}

pub fn row(selected: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, _| button::Style {
        background: selected.then(|| Background::Color(faded(INK, 0.08))),
        text_color: INK,
        border: iced::border::rounded(ROUND),
        ..button::Style::default()
    }
}

pub fn run_button(_: &Theme, status: button::Status) -> button::Style {
    let (background, text_color) = match status {
        button::Status::Active => (signal(), PANEL),
        button::Status::Hovered | button::Status::Pressed => (INK, PANEL),
        button::Status::Disabled => (faded(INK, 0.08), MUTED),
    };
    button::Style {
        background: Some(Background::Color(background)),
        text_color,
        border: iced::border::rounded(ROUND),
        ..button::Style::default()
    }
}

/// Around a screenshot that is being edited.
pub fn studio(_: &Theme) -> container::Style {
    container::background(faded(Color::BLACK, 0.9))
}

pub fn line(_: &Theme) -> container::Style {
    container::background(INK)
}

pub fn tool(selected: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let background = match (selected, hovered) {
            (true, _) => Some(0.14),
            (false, true) => Some(0.07),
            (false, false) => None,
        };
        button::Style {
            background: background.map(|alpha| Background::Color(faded(INK, alpha))),
            text_color: INK,
            border: Border {
                color: if selected {
                    signal()
                } else {
                    Color::TRANSPARENT
                },
                width: 1.0,
                radius: ROUND.into(),
            },
            ..button::Style::default()
        }
    }
}

/// A colour to draw with.
pub fn swatch(color: Color, selected: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, _| button::Style {
        background: Some(Background::Color(color)),
        border: Border {
            color: if selected { INK } else { faded(INK, 0.25) },
            width: if selected { 3.0 } else { 1.0 },
            radius: ROUND.into(),
        },
        ..button::Style::default()
    }
}

/// A button that shows a key combination.
pub fn key(_: &Theme, status: button::Status) -> button::Style {
    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
    let disabled = matches!(status, button::Status::Disabled);
    button::Style {
        background: hovered.then(|| Background::Color(faded(INK, 0.1))),
        text_color: if disabled { faded(MUTED, 0.5) } else { INK },
        border: Border {
            color: faded(INK, 0.35),
            ..hairline()
        },
        ..button::Style::default()
    }
}

pub fn prompt(_: &Theme, _: text_input::Status) -> text_input::Style {
    text_input::Style {
        background: Background::Color(Color::TRANSPARENT),
        border: Border::default(),
        icon: MUTED,
        placeholder: faded(MUTED, 0.75),
        value: INK,
        selection: faded(signal(), 0.4),
    }
}

/// A field in a row.
pub fn field(theme: &Theme, status: text_input::Status) -> text_input::Style {
    text_input::Style {
        background: Background::Color(faded(Color::BLACK, 0.28)),
        border: Border {
            color: signal(),
            ..hairline()
        },
        ..prompt(theme, status)
    }
}

/// What the part of a switch moves in.
pub fn groove(_: &Theme) -> container::Style {
    container::background(faded(INK, 0.1)).border(iced::border::rounded(11))
}

/// The part of a switch that moves.
pub fn knob(on: bool) -> impl Fn(&Theme) -> container::Style {
    move |_| {
        container::background(if on { signal() } else { faded(INK, 0.35) })
            .border(iced::border::rounded(ROUND))
    }
}

fn hairline() -> Border {
    Border {
        color: faded(INK, 0.16),
        width: 1.0,
        radius: ROUND.into(),
    }
}

/// The light that says something is live.
pub fn signal_dot(_: &Theme) -> container::Style {
    container::background(signal()).border(iced::border::rounded(5))
}

/// A button that only shows itself when the pointer is on it.
pub fn quiet(_: &Theme, status: button::Status) -> button::Style {
    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
    button::Style {
        background: hovered.then_some(Background::Color(signal())),
        text_color: if hovered { PANEL } else { MUTED },
        border: iced::border::rounded(ROUND),
        ..button::Style::default()
    }
}

/// Where a note is written.
pub fn page(_: &Theme, _: text_editor::Status) -> text_editor::Style {
    text_editor::Style {
        background: Background::Color(faded(Color::BLACK, 0.28)),
        border: hairline(),
        placeholder: faded(MUTED, 0.75),
        value: INK,
        selection: faded(signal(), 0.4),
    }
}

/// A section of tools. The one that holds the selection stands out a little.
pub fn card(active: bool) -> impl Fn(&Theme) -> container::Style {
    move |_| {
        let edge = if active {
            faded(INK, 0.22)
        } else {
            faded(INK, 0.09)
        };
        container::background(faded(INK, if active { 0.035 } else { 0.015 })).border(Border {
            color: edge,
            ..hairline()
        })
    }
}

/// A row that lights up as it is selected: `lit` goes from 0 to 1.
pub fn lit_row(lit: f32) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hover = if matches!(status, button::Status::Hovered) {
            0.03
        } else {
            0.0
        };
        button::Style {
            background: Some(Background::Color(faded(INK, (0.08 * lit).max(hover)))),
            text_color: INK,
            border: iced::border::rounded(ROUND),
            ..button::Style::default()
        }
    }
}

/// A row whose highlight is drawn behind it: only a press shows on the row
/// itself, as a brief warm flash.
pub fn pressable(_: &Theme, status: button::Status) -> button::Style {
    let pressed = matches!(status, button::Status::Pressed);
    button::Style {
        background: pressed.then(|| Background::Color(faded(signal(), 0.14))),
        text_color: INK,
        border: iced::border::rounded(ROUND),
        ..button::Style::default()
    }
}

/// A card that is lit by `amount`, from 0 to 1, so it can fade in and out.
pub fn card_lit(amount: f32) -> impl Fn(&Theme) -> container::Style {
    move |_| {
        let light = 0.035 + 0.02 * amount.clamp(0.0, 1.0);
        container::background(faded(INK, light)).border(iced::border::rounded(ROUNDER))
    }
}

/// A small picture on a plate of its own colour.
pub fn plate(color: Color) -> impl Fn(&Theme) -> container::Style {
    move |_| container::background(faded(color, 0.15)).border(iced::border::rounded(ROUND))
}

/// A small label, such as a hotkey.
pub fn chip(_: &Theme) -> container::Style {
    container::background(faded(INK, 0.08)).border(iced::border::rounded(6))
}
