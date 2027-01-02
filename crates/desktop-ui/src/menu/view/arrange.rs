//! The home while the user arranges it.

use desktop_core::{
    Tool,
    shell::{Accent, Density},
};
use iced::{
    Alignment::Center,
    Border, Color, Element,
    Length::Fill,
    Padding, Theme, mouse,
    widget::{button, container, mouse_area, row, space, text, text::Wrapping},
};

use super::{INDENT, Shape, plate, row_sizes, tint};
use crate::icons::Glyph;
use crate::{
    menu::state::{Grabbed, Input, Menu},
    theme::{INK, MUTED, PANEL, faded, signal, size, styles},
    widgets::panel::{hint, vertical_rule},
};

/// What there is to do, and how everything looks.
pub fn bar(menu: &Menu, zoom: f32) -> Element<'_, Input> {
    let look = &menu.config.look;
    let accents = Accent::ALL.map(|(_, accent)| {
        let [red, green, blue] = accent.0;
        button(space())
            .on_press(Input::Accent(accent))
            .width(26)
            .height(26)
            .style(styles::swatch(
                Color::from_rgb8(red, green, blue),
                look.accent == accent,
            ))
            .into()
    });
    let densities = [(Density::Roomy, "Roomy"), (Density::Compact, "Compact")];
    let densities = densities.map(|(density, name)| {
        button(text(name).size(size::SMALL))
            .on_press(Input::Density(density))
            .padding([6, 12])
            .style(styles::tool(look.density == density))
            .into()
    });
    let content = row![
        text("Drag tools and sections to where you want them, or a tool to the top to pin it.")
            .size(size::SMALL * zoom)
            .wrapping(Wrapping::None),
        space::horizontal(),
        text("Accent").size(size::SMALL).color(MUTED),
        row(accents).spacing(8),
        vertical_rule(),
        row(densities).spacing(6),
    ]
    .spacing(16)
    .align_y(Center)
    .padding([0, 24]);
    container(content)
        .center_y(56)
        .width(Fill)
        .style(|_: &Theme| container::background(faded(signal(), 0.07)))
        .into()
}

pub fn footer<'a>() -> Element<'a, Input> {
    row![
        hint("↑↓←→", "choose"),
        hint("Shift+↑↓", "move the tool"),
        hint("Shift+←→", "move the section"),
        hint("H", "hide"),
        hint("P", "pin"),
        hint("Ctrl+Z", "undo"),
        space::horizontal(),
        hint("Esc", "done"),
    ]
    .spacing(22)
    .align_y(Center)
    .height(44)
    .padding([0, 32])
    .into()
}

pub fn tile<'a>(menu: &'a Menu, tool: &'static Tool, shape: Shape, lit: f32) -> Element<'a, Input> {
    let (side, size) = row_sizes(shape);
    let home = &menu.config.home;
    let is_hidden = home.is_hidden(tool);
    let is_grabbed = menu.grabbed == Some(Grabbed::Tool(tool));
    let color = match (is_hidden, lit > 0.5) {
        (true, _) => faded(MUTED, 0.55),
        (_, true) => INK,
        _ => faded(INK, 0.86),
    };
    let name = text(tool.name)
        .size(size)
        .color(color)
        .wrapping(Wrapping::None);
    let pin = if home.is_pinned(tool) {
        "pinned"
    } else {
        "pin"
    };
    let shown = if is_hidden { "hidden" } else { "shown" };
    let content = row![
        plate(
            Glyph::Tool(tool.id),
            faded(tint(tool.module), if is_hidden { 0.4 } else { 1.0 }),
            side
        ),
        container(name).clip(true).width(Fill),
        chip(pin, home.is_pinned(tool), Input::Pin(tool)),
        chip(shown, is_hidden, Input::Hide(tool)),
    ]
    .spacing(8)
    .align_y(Center)
    .height(shape.tile)
    .padding(Padding::ZERO.left(INDENT).right(8));
    let content = container(content).style(move |theme: &Theme| {
        if is_grabbed {
            held(theme)
        } else {
            container::Style::default()
        }
    });
    handle(menu, content, Grabbed::Tool(tool))
}

/// A small switch. What is not as usual has the accent.
pub fn chip<'a>(words: &'a str, is_on: bool, message: Input) -> Element<'a, Input> {
    let color = if is_on { signal() } else { MUTED };
    button(text(words).size(size::SMALL).color(color))
        .on_press(message)
        .padding([0, 8])
        .style(move |_: &Theme, status| {
            let light = match status {
                button::Status::Hovered | button::Status::Pressed => 0.12,
                _ => 0.0,
            };
            button::Style {
                background: Some(faded(INK, light).into()),
                border: Border {
                    color: faded(color, 0.5),
                    width: 1.0,
                    radius: crate::theme::ROUND.into(),
                },
                ..button::Style::default()
            }
        })
        .into()
}

/// Lets the pointer drag `content`, and drop others on its place.
pub fn handle<'a>(
    menu: &Menu,
    content: container::Container<'a, Input>,
    what: Grabbed,
) -> Element<'a, Input> {
    let drags = menu.grabbed.is_some();
    mouse_area(content)
        .on_press(Input::Grab(what))
        .on_enter(Input::Over(what))
        .interaction(if drags {
            mouse::Interaction::Grabbing
        } else {
            mouse::Interaction::Grab
        })
        .into()
}

/// What the pointer holds stands out from where it goes.
pub fn held(_: &Theme) -> container::Style {
    container::background(super::mix(PANEL, INK, 0.12)).border(Border {
        color: signal(),
        width: 1.0,
        radius: crate::theme::ROUND.into(),
    })
}
