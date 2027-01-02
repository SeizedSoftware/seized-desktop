//! Draws the menu: every tool in its section, or the search results, with the
//! selected one large at the right, and the ways to leave at the bottom.

mod arrange;

use desktop_core::{
    Hotkey, Module, Target, Tool,
    desk::Leave,
    search::Entry,
    shell::{Density, Home},
};
use iced::{
    Alignment::Center,
    Color, Element,
    Length::{Fill, FillPortion, Fixed},
    Padding, color, mouse,
    widget::{
        button, canvas, column, container, mouse_area, responsive, row, space, stack, text,
        text::Wrapping, text_input,
    },
};

use super::state::{Grabbed, Input, Menu, PINNED};
use crate::{
    icons::{Glyph, glyph},
    theme::{BOLD, FONT, INK, MUTED, PANEL, PENDING, faded, signal, size, styles, text_width},
    widgets::{Scope, panel::framed, recorder},
};

/// The search field's id, to give it focus.
pub const PROMPT: &str = "prompt";

const COLUMNS: usize = 3;
const GAP: f32 = 16.0;
/// Around everything.
const EDGE: f32 = 24.0;
/// Below this height a tool shows only its name.
const ROOMY: f32 = 46.0;
const ROW_GAP: f32 = 2.0;
const CARD_PADDING: f32 = 12.0;
/// Where the words of a row start, and of the title above it.
const INDENT: f32 = 12.0;
const RESULT_HEIGHT: f32 = 60.0;

pub fn view(menu: &Menu) -> Element<'_, Input> {
    // A large screen without scaling gets larger words, not only more room.
    let panel = responsive(move |space| {
        let zoom = (space.height / 1000.0).min(space.width / 1600.0);
        panel(menu, zoom.clamp(1.0, 1.5))
    });
    framed(panel, Input::Close)
}

fn panel(menu: &Menu, zoom: f32) -> Element<'_, Input> {
    if menu.is_arranging {
        let panel = column![
            top(menu, zoom),
            arrange::bar(menu, zoom),
            sections(menu, zoom),
            arrange::footer(),
        ];
        // What is dragged is let go wherever the pointer is.
        return mouse_area(panel).on_release(Input::Drop).into();
    }
    let body: Element<_> = if menu.is_browsing() {
        sections(menu, zoom)
    } else {
        results(menu, zoom)
    };
    column![
        top(menu, zoom),
        row![body, details(menu, zoom)].height(Fill),
        footer(menu, zoom),
    ]
    .into()
}

/// What the picture of a section's tools is drawn in, so the eye finds a
/// section back.
fn tint(module: Module) -> Color {
    match module {
        Module::Screenshots => color!(0xf2_8b_82),
        Module::Screen => color!(0x6f_c7_c0),
        Module::Video => color!(0xb7_9c_f2),
        Module::Files => color!(0xe8_b8_6d),
        Module::Write => color!(0x8f_c9_86),
        Module::Assist => color!(0x82_b1_ee),
    }
}

/// A glyph on a plate of its own colour.
fn plate<'a>(which: Glyph, color: Color, side: f32) -> Element<'a, Input> {
    container(glyph(which, side * 0.54, color))
        .center(side)
        .style(styles::plate(color))
        .into()
}

fn top(menu: &Menu, zoom: f32) -> Element<'_, Input> {
    let height = 54.0 * zoom;
    let field: Element<_> = match &menu.recording {
        Some(recording) => recorder(recording),
        None if menu.is_arranging => text("Arrange your home")
            .font(BOLD)
            .size(24.0 * zoom)
            .into(),
        None => container(
            row![
                glyph(Glyph::Search, 20.0 * zoom, MUTED),
                text_input("Search for anything, or type “sleep”", &menu.query)
                    .id(PROMPT)
                    .on_input(Input::Search)
                    .on_submit(Input::StartSelected)
                    .size(19.0 * zoom)
                    .padding(0)
                    .style(styles::prompt),
            ]
            .spacing(14)
            .align_y(Center),
        )
        .center_y(height)
        .padding([0, 20])
        .style(move |_: &iced::Theme| {
            container::background(faded(INK, 0.06)).border(iced::border::rounded(height / 2.0))
        })
        .into(),
    };
    let arrange: Element<_> = if menu.is_arranging {
        text("Done").size(size::BODY * zoom).into()
    } else {
        row![
            glyph(Glyph::Arrange, 16.0 * zoom, MUTED),
            text("Arrange").size(size::BODY * zoom),
        ]
        .spacing(10)
        .align_y(Center)
        .into()
    };
    let arrange = button(arrange)
        .on_press(Input::Arrange)
        .padding([10, 16])
        .style(styles::tool(menu.is_arranging));
    row![
        text("Seized Desktop").font(BOLD).size(20.0 * zoom),
        container(field).width(Fill),
        arrange,
    ]
    .spacing(28)
    .align_y(Center)
    .height(height.max(76.0) + 20.0)
    .padding(Padding::from([0.0, EDGE + 4.0]).top(4))
    .into()
}

/// The pinned tools, and every section in three columns.
fn sections(menu: &Menu, zoom: f32) -> Element<'_, Input> {
    let sections: Vec<usize> = (1..menu.groups.len())
        .filter(|index| !menu.groups[*index].tools.is_empty())
        .collect();
    let most = sections
        .iter()
        .map(|index| menu.groups[*index].tools.len())
        .max()
        .unwrap_or(1) as f32;
    let has_pins = menu.is_arranging || !menu.groups[PINNED].tools.is_empty();
    let is_compact = menu.config.look.density == Density::Compact;
    let content = responsive(move |space| {
        let pin = if space.height >= 650.0 { 76.0 } else { 58.0 } * zoom;
        let pins = if has_pins { pin + GAP } else { 0.0 };
        let lines = sections.len().div_ceil(COLUMNS).max(1) as f32;
        // The tools grow with the room, so a large screen is not half empty.
        let card = (space.height - pins - GAP * (lines - 1.0)) / lines;
        let title = 40.0 * zoom;
        let largest = if is_compact { 42.0 } else { 64.0 } * zoom;
        let room = card - title - 2.0 * CARD_PADDING - ROW_GAP * (most - 1.0);
        let shape = Shape {
            // What is left under the title.
            tile: (room / most).clamp(21.0, largest),
            title,
            width: (space.width - GAP * (COLUMNS - 1) as f32) / COLUMNS as f32,
            zoom,
        };
        let pins = has_pins.then(|| {
            // All places show while arranging. A few pins are wider, so their
            // names fit, but one alone does not take the whole width.
            let count = match menu.groups[PINNED].tools.len() {
                _ if menu.is_arranging => Home::PINS,
                count => count.max(3),
            } as f32;
            pins_row(menu, pin, (space.width - (count - 1.0) * GAP) / count, zoom)
        });
        column![pins, grid(menu, &sections, shape)]
            .spacing(GAP)
            .into()
    });
    container(content)
        .padding(Padding::from([8.0, EDGE]))
        .width(FillPortion(13))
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
    /// The width of a section.
    width: f32,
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

/// The pinned tools, large and beside each other.
fn pins_row(menu: &Menu, height: f32, width: f32, zoom: f32) -> Element<'_, Input> {
    let pins = menu.groups[PINNED].tools.iter().enumerate();
    let pins = pins.map(|(row, tool)| pin(menu, tool, row, height, width, zoom));
    let free = Home::PINS - menu.groups[PINNED].tools.len();
    let places = (0..if menu.is_arranging { free } else { 0 }).map(|_| {
        let is_target = menu.over_pins && matches!(menu.grabbed, Some(Grabbed::Tool(_)));
        let color = if is_target { signal() } else { MUTED };
        container(text("Drop a tool here").size(size::SMALL).color(color))
            .center(Fill)
            .width(Fixed(width))
            .style(move |_: &iced::Theme| {
                container::background(faded(color, if is_target { 0.12 } else { 0.0 })).border(
                    iced::border::rounded(crate::theme::ROUNDER)
                        .width(1)
                        .color(faded(color, 0.4)),
                )
            })
            .into()
    });
    let line = row(pins.chain(places)).spacing(GAP).height(height);
    let line = container(line).width(Fill);
    if !menu.is_arranging {
        return line.into();
    }
    mouse_area(line)
        .on_enter(Input::OverPins(true))
        .on_exit(Input::OverPins(false))
        .into()
}

fn pin<'a>(
    menu: &'a Menu,
    tool: &'static Tool,
    place: usize,
    height: f32,
    width: f32,
    zoom: f32,
) -> Element<'a, Input> {
    let lit = menu.motion.lit(PINNED, place);
    let grabbed = Grabbed::Pin(tool);
    let is_grabbed = menu.grabbed == Some(grabbed);
    let end: Element<_> = if menu.is_arranging {
        arrange::chip("unpin", false, Input::Pin(tool))
    } else {
        hotkey_chip(menu.hotkey(Target::Tool(tool.id)), zoom)
    };
    let content = row![
        plate(Glyph::Tool(tool.id), tint(tool.module), 40.0 * zoom),
        container(names(tool, 17.0 * zoom, true, lit))
            .clip(true)
            .width(Fill),
        end
    ]
    .spacing(14)
    .align_y(Center)
    .height(Fill)
    .padding([0, 16]);
    let content =
        container(content)
            .width(Fixed(width))
            .height(Fill)
            .style(move |theme: &iced::Theme| {
                if is_grabbed {
                    arrange::held(theme)
                } else {
                    styles::card_lit(3.0 * lit)(theme)
                }
            });
    if menu.is_arranging {
        return arrange::handle(menu, content, grabbed);
    }
    pick_by_pointer(menu, content.into(), place, height)
}

/// The name of a tool, and below it what it does when there is room.
fn names<'a>(tool: &'static Tool, size: f32, has_hint: bool, lit: f32) -> Element<'a, Input> {
    let name = text(tool.name)
        .size(size)
        .color(mix(faded(INK, 0.9), INK, lit))
        .wrapping(Wrapping::None);
    let hint = has_hint.then(|| {
        text(tool.hint)
            .size(size * 0.8)
            .color(mix(MUTED, faded(INK, 0.8), lit))
            .wrapping(Wrapping::None)
    });
    column![name, hint].spacing(1).into()
}

/// Selects its entry when the pointer comes, and starts it on a click.
fn pick_by_pointer<'a>(
    menu: &Menu,
    content: Element<'a, Input>,
    place: usize,
    height: f32,
) -> Element<'a, Input> {
    let message = if menu.selected() == place {
        Input::StartSelected
    } else {
        Input::Select(place)
    };
    mouse_area(
        button(content)
            .on_press(message)
            .padding(0)
            .width(Fill)
            .height(height)
            .style(styles::pressable),
    )
    .on_enter(Input::Select(place))
    .interaction(mouse::Interaction::Pointer)
    .into()
}

fn hotkey_chip<'a>(hotkey: Option<&Hotkey>, zoom: f32) -> Element<'a, Input> {
    match hotkey {
        Some(hotkey) => container(
            text(hotkey.to_string())
                .size(12.0 * zoom)
                .color(MUTED)
                .wrapping(Wrapping::None),
        )
        .padding([3, 8])
        .style(styles::chip)
        .into(),
        None => space().into(),
    }
}

fn section(menu: &Menu, index: usize, shape: Shape) -> Element<'_, Input> {
    let group = &menu.groups[index];
    let Some(module) = group.module else {
        return space().into();
    };
    let presence = menu.motion.presence[index].value.clamp(0.0, 1.0);
    let title = container(
        text(module.label())
            .font(BOLD)
            .size(size::BODY * shape.zoom)
            .color(mix(MUTED, INK, presence)),
    )
    .width(Fill)
    .center_y(shape.title)
    .padding([0.0, INDENT]);
    let title: Element<_> = if menu.is_arranging {
        arrange::handle(menu, title, Grabbed::Section(module))
    } else {
        title.into()
    };
    let start = menu.start(index);
    let tools = column(group.tools.iter().enumerate().map(|(row, tool)| {
        let lit = menu.motion.lit(index, row);
        if menu.is_arranging {
            arrange::tile(menu, tool, shape, lit)
        } else {
            tile(menu, tool, start + row, shape, lit)
        }
    }))
    .spacing(ROW_GAP);
    let highlight = glider(
        menu.motion.glide[index].value,
        presence,
        shape.tile,
        group.tools.len(),
    );
    let is_grabbed = menu.grabbed == Some(Grabbed::Section(module));
    container(column![title, stack![highlight, tools]])
        .padding(CARD_PADDING)
        .width(Fill)
        .height(Fill)
        .style(move |theme: &iced::Theme| {
            if is_grabbed {
                arrange::held(theme)
            } else {
                styles::card_lit(presence)(theme)
            }
        })
        .into()
}

/// The highlight behind the rows: it glides to the row at `at` (a fraction
/// while moving) and is as visible as `presence`. It fills the room, because
/// the first layer of a stack decides how large the stack is.
fn glider<'a>(at: f32, presence: f32, height: f32, rows: usize) -> Element<'a, Input> {
    if presence <= 0.001 || rows == 0 {
        return space().width(Fill).height(Fill).into();
    }
    let at = at.clamp(0.0, (rows - 1) as f32);
    let plate =
        container(space())
            .width(Fill)
            .height(Fixed(height))
            .style(move |_: &iced::Theme| {
                container::background(faded(INK, 0.1 * presence))
                    .border(iced::border::rounded(crate::theme::ROUND + 2.0))
            });
    column![space().height(Fixed(at * (height + ROW_GAP))), plate]
        .width(Fill)
        .height(Fill)
        .into()
}

/// From `from` to `to` by `amount`.
fn mix(from: Color, to: Color, amount: f32) -> Color {
    let amount = amount.clamp(0.0, 1.0);
    let step = |a: f32, b: f32| a + (b - a) * amount;
    Color::from_rgba(
        step(from.r, to.r),
        step(from.g, to.g),
        step(from.b, to.b),
        step(from.a, to.a),
    )
}

/// The plate and the size of a tool's name in a row of this height.
fn row_sizes(shape: Shape) -> (f32, f32) {
    let plate = (shape.tile * 0.68).min(36.0 * shape.zoom);
    let name = (shape.tile * 0.5).min(16.0 * shape.zoom);
    (plate, name)
}

fn tile<'a>(
    menu: &'a Menu,
    tool: &'static Tool,
    place: usize,
    shape: Shape,
    lit: f32,
) -> Element<'a, Input> {
    let (side, name) = row_sizes(shape);
    // The name goes before the hotkey, which the details show as well.
    let hotkey = menu.hotkey(Target::Tool(tool.id)).filter(|hotkey| {
        let words = text_width(tool.name, name, FONT)
            + text_width(&hotkey.to_string(), 12.0 * shape.zoom, FONT);
        let around = 2.0 * (CARD_PADDING + INDENT) + side + 2.0 * 12.0 + 16.0;
        words + around <= shape.width
    });
    // The words never move: the highlight moves behind them.
    let content = row![
        plate(Glyph::Tool(tool.id), tint(tool.module), side),
        container(names(tool, name, shape.tile >= ROOMY * shape.zoom, lit))
            .clip(true)
            .width(Fill),
        hotkey_chip(hotkey, shape.zoom),
    ]
    .spacing(12)
    .align_y(Center)
    .height(Fill)
    .padding([0.0, INDENT]);
    pick_by_pointer(menu, content.into(), place, shape.tile)
}

/// `words` cut to what fits on one line of `room` pixels, with an ellipsis
/// when it is cut.
fn fit(words: &str, room: f32, size: f32) -> String {
    let fits = |words: &str| text_width(words, size, FONT) <= room;
    if fits(words) {
        return words.to_owned();
    }
    let ends: Vec<usize> = words.char_indices().map(|(at, _)| at).collect();
    let cut = |end: usize| format!("{}…", words[..end].trim_end_matches([',', ';', ':', ' ']));
    let count = ends.partition_point(|end| fits(&cut(*end)));
    cut(count.checked_sub(1).map_or(0, |last| ends[last]))
}

/// The search results, in one long list.
fn results(menu: &Menu, zoom: f32) -> Element<'_, Input> {
    let height = RESULT_HEIGHT * zoom;
    let list: Element<_> = if menu.results.is_empty() {
        column![
            text("Nothing found").font(BOLD).size(size::ITEM * zoom),
            text("Try a tool, a program, “sleep”, or a sum like 18% of 250.")
                .size(size::BODY * zoom)
                .color(MUTED),
        ]
        .spacing(8)
        .padding([16, 12])
        .into()
    } else {
        let rows = menu.rows().enumerate();
        let list = column(rows.map(|(row, (place, entry))| {
            result(menu, place, entry, menu.motion.lit_result(row), zoom)
        }))
        .spacing(ROW_GAP);
        let count = menu.rows().count();
        let presence = menu.motion.list_presence.value.clamp(0.0, 1.0);
        let highlight = glider(menu.motion.list.value, presence, height, count);
        stack![highlight, list].into()
    };
    mouse_area(
        container(list)
            .padding(Padding::from([8.0, EDGE]))
            .width(FillPortion(13))
            .height(Fill),
    )
    .on_scroll(|delta| {
        let (mouse::ScrollDelta::Lines { y, .. } | mouse::ScrollDelta::Pixels { y, .. }) = delta;
        Input::Scroll(if y < 0.0 { 1 } else { -1 })
    })
    .into()
}

fn result<'a>(
    menu: &'a Menu,
    place: usize,
    entry: &'a Entry,
    lit: f32,
    zoom: f32,
) -> Element<'a, Input> {
    let side = 38.0 * zoom;
    let (picture, name, kind) = match entry {
        Entry::Tool(tool) => (
            plate(Glyph::Tool(tool.id), tint(tool.module), side),
            tool.name,
            tool.hint,
        ),
        Entry::Window(window) => (
            letter(&window.app, side),
            window.title.as_str(),
            window.app.as_str(),
        ),
        Entry::App(app) => (letter(&app.name, side), app.name.as_str(), "Program"),
        Entry::Leave(how) => (
            plate((*how).into(), signal(), side),
            how.name(),
            leave_hint(*how),
        ),
        Entry::Answer(answer) => (letter("=", side), answer.as_str(), "Answer"),
    };
    let (state, color) = match entry {
        Entry::Leave(how) if menu.sure == Some(*how) => ("Press Enter again", signal()),
        Entry::Window(_) => ("Open now", MUTED),
        Entry::Tool(tool) if !tool.is_ready() => ("Planned", PENDING),
        _ => ("", MUTED),
    };
    let content = row![
        picture,
        container(
            column![
                text(name)
                    .size(17.0 * zoom)
                    .color(mix(faded(INK, 0.9), INK, lit))
                    .wrapping(Wrapping::None),
                text(kind)
                    .size(size::SMALL * zoom)
                    .color(MUTED)
                    .wrapping(Wrapping::None),
            ]
            .spacing(1),
        )
        .clip(true)
        .width(Fill),
        text(state).size(size::SMALL * zoom).color(color),
    ]
    .spacing(14)
    .align_y(Center)
    .height(Fill)
    .padding([0, 14]);
    pick_by_pointer(menu, content.into(), place, RESULT_HEIGHT * zoom)
}

fn leave_hint(how: Leave) -> &'static str {
    match how {
        Leave::Lock => "Asks for your password to go on",
        Leave::Suspend => "Keeps everything open and uses little power",
        Leave::LogOut => "Closes your programs and ends the session",
        Leave::Restart => "Closes your programs and starts again",
        Leave::PowerOff => "Closes your programs and turns the computer off",
    }
}

/// Stands for something without a picture of its own.
fn letter<'a>(name: &str, side: f32) -> Element<'a, Input> {
    let first = name.chars().next().unwrap_or(' ').to_uppercase();
    container(text(first.to_string()).font(BOLD).size(side * 0.5))
        .center(side)
        .style(styles::plate(INK))
        .into()
}

/// The selected entry, large. When the selection changes, the old one fades
/// out quickly and the new one comes in, so the change reads as one movement.
fn details(menu: &Menu, zoom: f32) -> Element<'_, Input> {
    const OUT: f32 = 0.35;
    let change = menu.motion.preview.value.clamp(0.0, 1.0);
    let content = match &menu.motion.previous {
        Some(previous) if change < OUT => {
            fade(entry_details(menu, previous, zoom), change / OUT, 0.0)
        }
        previous => {
            let shown = if previous.is_some() {
                ((change - OUT) / (1.0 - OUT)).clamp(0.0, 1.0)
            } else {
                1.0
            };
            let content = menu
                .current()
                .map_or_else(|| space().into(), |entry| entry_details(menu, entry, zoom));
            fade(content, 1.0 - shown, 8.0 * (1.0 - shown))
        }
    };
    container(content)
        .padding(Padding::from([8.0, EDGE]).left(0))
        .width(FillPortion(6))
        .height(Fill)
        .into()
}

fn entry_details<'a>(menu: &'a Menu, entry: &'a Entry, zoom: f32) -> Element<'a, Input> {
    let side = 120.0 * zoom;
    match entry {
        Entry::Tool(tool) => {
            let scope = canvas(Scope {
                tool: tool.id,
                monitors: &menu.monitors,
                elapsed: menu.since_selected(),
            })
            .width(Fill)
            .height(Fill);
            let (action, ready) = if tool.is_ready() {
                ("Open", true)
            } else {
                ("Not built yet", false)
            };
            let hotkey = ready.then(|| hotkey_button(menu, tool, zoom));
            let buttons = row![start_button(action, ready, zoom), hotkey]
                .spacing(12)
                .align_y(Center);
            about(
                scope.into(),
                tool.name.to_owned(),
                tool.summary,
                buttons,
                zoom,
            )
        }
        Entry::Window(window) => about(
            letter(&window.app, side),
            // A title can be a whole sentence, and the button below it has to
            // stay.
            fit(&window.title, 440.0 * zoom, 28.0 * zoom),
            &window.app,
            row![start_button("Go to it", true, zoom)],
            zoom,
        ),
        Entry::App(app) => about(
            letter(&app.name, side),
            app.name.clone(),
            if app.comment.is_empty() {
                "An installed program."
            } else {
                &app.comment
            },
            row![start_button("Open", true, zoom)],
            zoom,
        ),
        Entry::Leave(how) => {
            let is_sure = menu.sure == Some(*how);
            let action = if is_sure { "Yes, do it" } else { how.name() };
            let hint = if is_sure {
                "Save your work first. Press Enter again to go on, or Esc to stay."
            } else {
                leave_hint(*how)
            };
            about(
                plate((*how).into(), signal(), side),
                how.name().to_owned(),
                hint,
                row![start_button(action, true, zoom)],
                zoom,
            )
        }
        Entry::Answer(answer) => {
            // Smaller when it is long, so it stays on one line.
            let size = (900.0 / answer.chars().count().max(1) as f32).clamp(24.0, 84.0);
            about(
                text(answer).font(BOLD).size(size).color(signal()).into(),
                "Answer".to_owned(),
                "It also knows units, such as 12 km in miles.",
                row![start_button("Copy", true, zoom)],
                zoom,
            )
        }
    }
}

fn about<'a>(
    drawing: Element<'a, Input>,
    name: String,
    about: &'a str,
    buttons: iced::widget::Row<'a, Input>,
    zoom: f32,
) -> Element<'a, Input> {
    column![
        container(drawing)
            .center(Fill)
            .height(FillPortion(4))
            .style(styles::screen),
        container(
            column![
                text(name).font(BOLD).size(28.0 * zoom),
                text(about).size(16.0 * zoom).color(MUTED).line_height(1.45),
                space().height(6),
                buttons,
            ]
            .spacing(8)
        )
        .padding([0, 4])
        .height(FillPortion(4)),
    ]
    .spacing(24)
    .into()
}

/// `content` under a cover of the panel's colour, `hidden` from 0 to 1, and
/// lowered by `drop` pixels.
fn fade(content: Element<'_, Input>, hidden: f32, drop: f32) -> Element<'_, Input> {
    let hidden = hidden.clamp(0.0, 1.0);
    if hidden <= 0.001 {
        return content;
    }
    let cover = container(space())
        .width(Fill)
        .height(Fill)
        .style(move |_: &iced::Theme| container::background(faded(PANEL, hidden)));
    container(stack![content, cover])
        .padding(Padding::ZERO.top(drop))
        .into()
}

fn hotkey_button<'a>(menu: &Menu, tool: &Tool, zoom: f32) -> Element<'a, Input> {
    let target = Target::Tool(tool.id);
    let (label, color) = match menu.hotkey(target) {
        Some(hotkey) => (hotkey.to_string(), INK),
        None => ("Set a hotkey".to_owned(), MUTED),
    };
    button(text(label).size(size::BODY * zoom).color(color))
        .on_press(Input::Record(target))
        .padding([12, 18])
        .style(styles::key)
        .into()
}

fn start_button<'a>(label: &'a str, enabled: bool, zoom: f32) -> Element<'a, Input> {
    button(
        text(label)
            .font(BOLD)
            .size(size::BODY * zoom)
            .center()
            .width(Fill),
    )
    .on_press_maybe(enabled.then_some(Input::StartSelected))
    .padding([12, 18])
    .width(Fixed(150.0 * zoom))
    .style(styles::run_button)
    .into()
}

/// What the keys do on the left, and the ways to leave on the right, where
/// other desktops have them too.
fn footer(menu: &Menu, zoom: f32) -> Element<'_, Input> {
    let leave = Leave::ALL.map(|how| {
        let is_sure = menu.sure == Some(how);
        let (words, color) = if is_sure {
            (format!("{}?", how.name()), PANEL)
        } else {
            (how.name().to_owned(), faded(INK, 0.85))
        };
        let content = row![
            glyph(how.into(), 17.0 * zoom, color),
            text(words)
                .size(14.0 * zoom)
                .color(color)
                .wrapping(Wrapping::None),
        ]
        .spacing(9)
        .align_y(Center);
        button(content)
            .on_press(Input::Leave(how))
            .padding([9, 14])
            .style(move |theme, status| {
                if is_sure {
                    styles::run_button(theme, button::Status::Active)
                } else {
                    styles::tool(false)(theme, status)
                }
            })
            .into()
    });
    let keys: Element<_> = match menu.sure {
        Some(how) => text(format!(
            "{} closes your programs. Click it again to go on.",
            how.name()
        ))
        .size(14.0 * zoom)
        .into(),
        None => text("Enter opens it, Esc closes this")
            .size(14.0 * zoom)
            .color(MUTED)
            .into(),
    };
    row![keys, space::horizontal(), row(leave).spacing(4)]
        .align_y(Center)
        .height(Fixed(58.0 * zoom))
        .padding(Padding::from([0.0, EDGE]).left(EDGE + 4.0))
        .into()
}

#[cfg(test)]
mod tests {
    use super::{FONT, fit, text_width};

    #[test]
    fn a_long_title_is_cut_to_its_room() {
        let title = "Trains from Ghent to Antwerp, and back again on a Sunday";
        let fitted = fit(title, 120.0, 14.0);
        assert!(fitted.ends_with('…'), "{fitted}");
        assert!(text_width(&fitted, 14.0, FONT) <= 120.0);
        assert!(fitted.len() > 8);
        assert_eq!(fit("Short", 120.0, 14.0), "Short");
    }
}
