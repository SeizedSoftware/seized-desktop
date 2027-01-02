//! The home while the user arranges it.

use desktop_core::{
    Module, Tool,
    shell::{Accent, Density, Home},
};
use iced::{
    Alignment::Center,
    Border, Color, Element,
    Length::{Fill, Fixed},
    Padding, Theme, mouse,
    widget::{button, column, container, mouse_area, responsive, row, space, text, text::Wrapping},
};

use crate::{
    covers,
    icons::{Glyph, glyph},
    menu::state::{Grabbed, Input, Menu, PINNED},
    theme::{BOLD, INK, PANEL, ROUND, ROUNDER, faded, signal, size, styles},
    widgets::panel::vertical_rule,
};

const COLUMNS: usize = 3;
const GAP: f32 = 16.0;
/// Around everything.
const EDGE: f32 = 24.0;
const ROW_GAP: f32 = 2.0;
const CARD_PADDING: f32 = 12.0;
/// Where the words of a row start, and of the title above it.
const INDENT: f32 = 12.0;
/// Words that matter less, on any color.
const SOFT: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.72);

/// Every section as a list, so all tools are in view at once.
pub fn view(menu: &Menu, zoom: f32) -> Element<'_, Input> {
    let done = button(text("Done").size(size::BODY * zoom))
        .on_press(Input::Arrange)
        .padding([10.0 * zoom, 18.0 * zoom])
        .style(styles::tool(true));
    let top = row![
        text("Arrange your home")
            .font(BOLD)
            .size(24.0 * zoom)
            .width(Fill),
        done,
    ]
    .align_y(Center)
    .height(90.0 * zoom)
    .padding([0.0, EDGE + 4.0]);
    // What is dragged is let go wherever the pointer is.
    mouse_area(column![
        top,
        bar(menu, zoom),
        sections(menu, zoom),
        footer(zoom),
    ])
    .on_release(Input::Drop)
    .into()
}

/// A glyph on a plate of its own colour.
fn plate<'a>(tool: &Tool, strength: f32, side: f32) -> Element<'a, Input> {
    let [color, ..] = covers::tint(tool.module);
    let color = faded(color, strength);
    container(glyph(Glyph::Tool(tool.id), side * 0.54, color))
        .center(side)
        .style(styles::plate(color))
        .into()
}

/// The pinned tools, and every section in three columns.
fn sections(menu: &Menu, zoom: f32) -> Element<'_, Input> {
    let sections: Vec<usize> = (1..menu.groups.len())
        .filter(|index| !menu.groups[*index].tools.is_empty())
        .collect();
    let counts = sections.iter().map(|index| menu.groups[*index].tools.len());
    let most = counts.max().unwrap_or(1) as f32;
    let content = responsive(move |space| {
        let pin = if space.height >= 650.0 { 76.0 } else { 58.0 } * zoom;
        let lines = sections.len().div_ceil(COLUMNS).max(1) as f32;
        let card = (space.height - pin - GAP * lines) / lines;
        let title = 40.0 * zoom;
        let room = card - title - 2.0 * CARD_PADDING - ROW_GAP * (most - 1.0);
        let shape = Shape {
            // What is left under the title.
            tile: (room / most).clamp(21.0, 64.0 * zoom),
            title,
            zoom,
        };
        let width = (space.width - (Home::PINS - 1) as f32 * GAP) / Home::PINS as f32;
        column![pins(menu, pin, width, zoom), grid(menu, &sections, shape)]
            .spacing(GAP)
            .into()
    });
    container(content)
        .padding([8.0, EDGE])
        .width(Fill)
        .height(Fill)
        .into()
}

/// How large the sections are on this screen.
#[derive(Clone, Copy)]
struct Shape {
    /// The height of a tool.
    tile: f32,
    /// The height of the title of a section.
    title: f32,
    zoom: f32,
}

fn grid<'a>(menu: &'a Menu, sections: &[usize], shape: Shape) -> Element<'a, Input> {
    let lines = sections.chunks(COLUMNS).map(|line| {
        let cards = (0..COLUMNS).map(|column| match line.get(column) {
            Some(index) => section(menu, *index, shape),
            None => space().width(Fill).into(),
        });
        row(cards).spacing(GAP).height(Fill).into()
    });
    column(lines).spacing(GAP).into()
}

/// The pinned tools beside each other, and the places for more.
fn pins(menu: &Menu, height: f32, width: f32, zoom: f32) -> Element<'_, Input> {
    let tools = &menu.groups[PINNED].tools;
    let pins = tools.iter().map(|tool| pin(menu, tool, width, zoom));
    let places = (tools.len()..Home::PINS).map(|_| {
        let is_target = menu.over_pins && matches!(menu.grabbed, Some(Grabbed::Tool(_)));
        let color = if is_target { signal() } else { SOFT };
        container(
            text("Drop a tool here")
                .size(size::SMALL * zoom)
                .color(color),
        )
        .center(Fill)
        .width(Fixed(width))
        .style(move |_: &Theme| {
            container::background(faded(color, if is_target { 0.12 } else { 0.0 })).border(
                iced::border::rounded(ROUNDER)
                    .width(1)
                    .color(faded(color, 0.4)),
            )
        })
        .into()
    });
    let line = row(pins.chain(places)).spacing(GAP).height(height);
    mouse_area(container(line).width(Fill))
        .on_enter(Input::OverPins(true))
        .on_exit(Input::OverPins(false))
        .into()
}

fn pin<'a>(menu: &'a Menu, tool: &'static Tool, width: f32, zoom: f32) -> Element<'a, Input> {
    let grabbed = Grabbed::Pin(tool);
    let is_grabbed = menu.grabbed == Some(grabbed);
    let name = text(tool.name).size(17.0 * zoom).wrapping(Wrapping::None);
    let content = row![
        plate(tool, 1.0, 40.0 * zoom),
        container(name).clip(true).width(Fill),
        chip("unpin", false, Input::Pin(tool), zoom),
    ]
    .spacing(14)
    .align_y(Center)
    .height(Fill)
    .padding([0, 16]);
    let content = container(content)
        .width(Fixed(width))
        .height(Fill)
        .style(move |theme| {
            if is_grabbed {
                held(theme)
            } else {
                glass(theme)
            }
        });
    handle(menu, content, grabbed)
}

fn section(menu: &Menu, index: usize, shape: Shape) -> Element<'_, Input> {
    let group = &menu.groups[index];
    let Some(module) = group.module else {
        return space().into();
    };
    let title = text(Module::label(module))
        .font(BOLD)
        .size(size::BODY * shape.zoom);
    let title = container(title)
        .width(Fill)
        .center_y(shape.title)
        .padding([0.0, INDENT]);
    let grabbed = Grabbed::Section(module);
    let start = menu.start(index);
    let tools = group.tools.iter().enumerate();
    let tools = tools.map(|(row, tool)| tile(menu, tool, shape, menu.motion.lit(start + row)));
    let is_grabbed = menu.grabbed == Some(grabbed);
    container(column![
        handle(menu, title, grabbed),
        column(tools).spacing(ROW_GAP)
    ])
    .padding(CARD_PADDING)
    .width(Fill)
    .height(Fill)
    .style(move |theme| {
        if is_grabbed {
            held(theme)
        } else {
            glass(theme)
        }
    })
    .into()
}

/// What there is to do, and how everything looks.
fn bar(menu: &Menu, zoom: f32) -> Element<'_, Input> {
    let look = &menu.config.look;
    let accents = Accent::ALL.map(|(_, accent)| {
        let [red, green, blue] = accent.0;
        button(space())
            .on_press(Input::Accent(accent))
            .width(26.0 * zoom)
            .height(26.0 * zoom)
            .style(styles::swatch(
                Color::from_rgb8(red, green, blue),
                look.accent == accent,
            ))
            .into()
    });
    let densities = [(Density::Roomy, "Roomy"), (Density::Compact, "Compact")];
    let densities = densities.map(|(density, name)| {
        button(text(name).size(size::SMALL * zoom))
            .on_press(Input::Density(density))
            .padding([6.0 * zoom, 12.0 * zoom])
            .style(styles::tool(look.density == density))
            .into()
    });
    let content = row![
        text("Drag tools and sections to where you want them, or a tool to the top to pin it.")
            .size(size::SMALL * zoom)
            .wrapping(Wrapping::None),
        space::horizontal(),
        text("Accent").size(size::SMALL * zoom).color(SOFT),
        row(accents).spacing(8),
        vertical_rule(),
        row(densities).spacing(6),
    ]
    .spacing(16)
    .align_y(Center)
    .padding([0, 24]);
    container(content)
        .center_y(56.0 * zoom)
        .width(Fill)
        .style(|_: &Theme| container::background(faded(Color::BLACK, 0.2)))
        .into()
}

/// A key, and what it does.
fn hint<'a>(key: &'a str, what: &'a str, zoom: f32) -> Element<'a, Input> {
    let size = size::SMALL * zoom;
    row![
        text(key).font(BOLD).size(size),
        text(what).size(size).color(SOFT)
    ]
    .spacing(8.0 * zoom)
    .into()
}

fn footer<'a>(zoom: f32) -> Element<'a, Input> {
    row![
        hint("↑↓←→", "choose", zoom),
        hint("Shift+↑↓", "move the tool", zoom),
        hint("Shift+←→", "move the section", zoom),
        hint("H", "hide", zoom),
        hint("P", "pin", zoom),
        hint("Ctrl+Z", "undo", zoom),
        space::horizontal(),
        hint("Esc", "done", zoom),
    ]
    .spacing(22.0 * zoom)
    .align_y(Center)
    .height(44.0 * zoom)
    .padding([0, 32])
    .into()
}

fn tile<'a>(menu: &'a Menu, tool: &'static Tool, shape: Shape, lit: f32) -> Element<'a, Input> {
    let side = (shape.tile * 0.68).min(36.0 * shape.zoom);
    let size = (shape.tile * 0.5).min(16.0 * shape.zoom);
    let home = &menu.config.home;
    let is_hidden = home.is_hidden(tool);
    let is_grabbed = menu.grabbed == Some(Grabbed::Tool(tool));
    let color = match (is_hidden, lit > 0.5) {
        (true, _) => faded(SOFT, 0.7),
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
        plate(tool, if is_hidden { 0.4 } else { 1.0 }, side),
        container(name).clip(true).width(Fill),
        chip(pin, home.is_pinned(tool), Input::Pin(tool), shape.zoom),
        chip(shown, is_hidden, Input::Hide(tool), shape.zoom),
    ]
    .spacing(8)
    .align_y(Center)
    .height(shape.tile)
    .padding(Padding::ZERO.left(INDENT).right(8));
    let content = container(content).style(move |theme: &Theme| {
        if is_grabbed {
            held(theme)
        } else {
            container::background(faded(INK, 0.1 * lit)).border(iced::border::rounded(ROUND))
        }
    });
    handle(menu, content, Grabbed::Tool(tool))
}

/// A small switch. What is not as usual has the accent.
fn chip<'a>(words: &'a str, is_on: bool, message: Input, zoom: f32) -> Element<'a, Input> {
    let color = if is_on { signal() } else { SOFT };
    button(text(words).size(size::SMALL * zoom).color(color))
        .on_press(message)
        .padding([2.0 * zoom, 9.0 * zoom])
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
                    radius: ROUND.into(),
                },
                ..button::Style::default()
            }
        })
        .into()
}

/// Shows the colors behind it.
fn glass(_: &Theme) -> container::Style {
    container::background(faded(Color::BLACK, 0.34)).border(iced::border::rounded(ROUNDER))
}

/// Lets the pointer drag `content`, and drop others on its place.
fn handle<'a>(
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
fn held(_: &Theme) -> container::Style {
    container::background(super::mix(PANEL, INK, 0.12)).border(Border {
        color: signal(),
        width: 1.0,
        radius: ROUND.into(),
    })
}
