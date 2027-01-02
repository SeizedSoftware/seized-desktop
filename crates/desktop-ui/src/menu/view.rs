//! Draws the menu: every tool in its section, or the search results, with the
//! selected one large at the right.

mod arrange;

use desktop_core::{
    Module, Target, Tool,
    search::{App, Entry, Open},
    shell::{Density, Home},
};
use iced::{
    Alignment::Center,
    Color, Element,
    Length::{Fill, FillPortion, Fixed},
    Padding, mouse,
    widget::{
        button, canvas, column, container, mouse_area, responsive, row, space, stack, text,
        text::Wrapping, text_input,
    },
};

use super::state::{Grabbed, Input, Menu, PINNED};
use crate::{
    theme::{BOLD, INK, MUTED, PENDING, faded, signal, size, styles},
    widgets::{
        RECORDER_HEIGHT, Scope,
        panel::{framed_open, hint, rule, vertical_rule},
        recorder,
    },
};

/// The search field's id, to give it focus.
pub const PROMPT: &str = "prompt";

const COLUMNS: usize = 3;
const GAP: f32 = 18.0;
/// Below this height a tool shows only its name.
const ROOMY: f32 = 48.0;
const ROW_GAP: f32 = 2.0;
const CARD_PADDING: f32 = 22.0;
/// Where the words of a row start, right of the highlight's bar.
const INDENT: f32 = 20.0;
const RESULT_HEIGHT: f32 = 56.0;

pub fn view(menu: &Menu) -> Element<'_, Input> {
    let opened = menu.since_opened();
    if menu.is_arranging {
        let panel = column![
            top(menu),
            rule(),
            arrange::bar(menu),
            sections(menu),
            rule(),
            arrange::footer(),
        ];
        // What is dragged is let go wherever the pointer is.
        let panel = mouse_area(panel).on_release(Input::Drop);
        return framed_open(panel, opened, Input::Close);
    }
    let body: Element<_> = if menu.is_browsing() {
        sections(menu)
    } else {
        results(menu)
    };
    let panel = column![
        top(menu),
        rule(),
        row![body, vertical_rule(), details(menu)].height(Fill),
        rule(),
        footer(menu),
    ];
    framed_open(panel, opened, Input::Close)
}

fn top(menu: &Menu) -> Element<'_, Input> {
    let brand = column![
        text("SEIZED DESKTOP")
            .font(BOLD)
            .size(size::ITEM)
            .color(signal()),
        text(concat!("v", env!("CARGO_PKG_VERSION")))
            .size(size::SMALL)
            .color(MUTED),
    ]
    .spacing(2)
    .width(Fixed(170.0));
    let field: Element<_> = match &menu.recording {
        Some(recording) => recorder(recording),
        None if menu.is_arranging => text("Arrange your home")
            .size(size::PROMPT)
            .height(RECORDER_HEIGHT)
            .align_y(Center)
            .into(),
        None => row![
            text(">").font(BOLD).size(size::PROMPT).color(signal()),
            text_input("Search tools, programs and windows", &menu.query)
                .id(PROMPT)
                .on_input(Input::Search)
                .on_submit(Input::StartSelected)
                .size(size::PROMPT)
                .padding(0)
                .style(styles::prompt),
        ]
        .spacing(16)
        .align_y(Center)
        .height(RECORDER_HEIGHT)
        .into(),
    };
    let arrange =
        button(text(if menu.is_arranging { "Done" } else { "Arrange" }).size(size::SMALL))
            .on_press(Input::Arrange)
            .padding([8, 14])
            .style(styles::tool(menu.is_arranging));
    row![
        brand,
        container(field).width(Fill),
        arrange,
        text("Open with").size(size::SMALL).color(MUTED),
        hotkey_button(menu, Target::Menu),
    ]
    .spacing(28)
    .align_y(Center)
    .padding([10, 32])
    .into()
}

/// The pinned tools, and every section in three columns.
fn sections(menu: &Menu) -> Element<'_, Input> {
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
        let pin = if space.height >= 650.0 { 84.0 } else { 60.0 };
        let pins = if has_pins { pin + GAP } else { 0.0 };
        let lines = sections.len().div_ceil(COLUMNS).max(1) as f32;
        // The tools grow with the room, so a large screen is not half empty.
        let card = (space.height - pins - GAP * (lines - 1.0)) / lines;
        // On a small screen the line under the title goes first.
        let has_about = !is_compact && card >= 300.0;
        let top = if has_about { 114.0 } else { 61.0 };
        let largest = if is_compact { 44.0 } else { 96.0 };
        let shape = Shape {
            // What is left under the title.
            tile: ((card - top - ROW_GAP * (most - 1.0)) / most).clamp(21.0, largest),
            width: (space.width - 2.0 * GAP) / COLUMNS as f32,
            has_about,
        };
        let pins = has_pins.then(|| {
            // All places show while arranging. A few pins are wider, so their
            // names fit, but one alone does not take the whole width.
            let count = match menu.groups[PINNED].tools.len() {
                _ if menu.is_arranging => Home::PINS,
                count => count.max(2),
            } as f32;
            pins_row(menu, pin, (space.width - (count - 1.0) * GAP) / count)
        });
        column![pins, grid(menu, &sections, shape)]
            .spacing(GAP)
            .into()
    });
    container(content)
        .padding(24)
        .width(FillPortion(13))
        .height(Fill)
        .into()
}

/// How large the sections are on this screen.
#[derive(Clone, Copy)]
struct Shape {
    /// The height of a tool.
    tile: f32,
    /// Of a section.
    width: f32,
    /// Whether a section says what it is for.
    has_about: bool,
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
fn pins_row(menu: &Menu, height: f32, width: f32) -> Element<'_, Input> {
    let pins = menu.groups[PINNED].tools.iter().enumerate();
    let pins = pins.map(|(row, tool)| pin(menu, tool, row, height, width));
    let free = Home::PINS - menu.groups[PINNED].tools.len();
    let places = (0..if menu.is_arranging { free } else { 0 }).map(|_| {
        let is_target = menu.over_pins && matches!(menu.grabbed, Some(Grabbed::Tool(_)));
        let color = if is_target { signal() } else { MUTED };
        container(text("Drop a tool here").size(size::SMALL).color(color))
            .center(Fill)
            .width(Fixed(width))
            .style(move |_: &iced::Theme| {
                container::background(faded(color, if is_target { 0.12 } else { 0.0 })).border(
                    iced::Border {
                        color: faded(color, 0.4),
                        width: 1.0,
                        radius: 0.0.into(),
                    },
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
) -> Element<'a, Input> {
    let lit = menu.motion.lit(PINNED, place);
    let grabbed = Grabbed::Pin(tool);
    let is_grabbed = menu.grabbed == Some(grabbed);
    let hotkey = menu.hotkey(Target::Tool(tool.id));
    let words = column![
        text(tool.module.label())
            .size(size::SMALL)
            .color(MUTED)
            .wrapping(Wrapping::None),
        text(tool.name)
            .size(21)
            .color(mix(faded(INK, 0.86), INK, lit))
            .wrapping(Wrapping::None),
    ]
    .spacing(2);
    let end: Element<_> = if menu.is_arranging {
        arrange::chip("unpin", false, Input::Pin(tool))
    } else {
        hotkey_chip(hotkey)
    };
    let bar = container(space())
        .width(3)
        .height(Fill)
        .style(move |_: &iced::Theme| container::background(faded(signal(), lit)));
    let content = row![bar, container(words).clip(true).width(Fill), end]
        .spacing(16)
        .align_y(Center)
        .height(Fill)
        .padding(Padding::ZERO.right(16));
    let content =
        container(content)
            .width(Fixed(width))
            .height(Fill)
            .style(move |theme: &iced::Theme| {
                if is_grabbed {
                    arrange::held(theme)
                } else {
                    styles::card_lit(lit)(theme)
                }
            });
    if menu.is_arranging {
        return arrange::handle(menu, content, grabbed);
    }
    pick_by_pointer(menu, content.into(), place, height)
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
            .height(height)
            .style(styles::pressable),
    )
    .on_enter(Input::Select(place))
    .interaction(mouse::Interaction::Pointer)
    .into()
}

fn hotkey_chip<'a>(hotkey: Option<&desktop_core::Hotkey>) -> Element<'a, Input> {
    match hotkey {
        Some(hotkey) => container(text(hotkey.to_string()).size(size::SMALL).color(INK))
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
    let title = row![
        text(format!("{index:02}"))
            .font(BOLD)
            .size(size::SMALL)
            .color(mix(faded(MUTED, 0.7), signal(), presence)),
        text(module.label().to_uppercase())
            .font(BOLD)
            .size(size::BODY)
            .color(mix(MUTED, INK, presence)),
        space::horizontal(),
        text(group.tools.len().to_string())
            .size(size::SMALL)
            .color(MUTED),
    ]
    .spacing(12)
    .align_y(Center);
    let title: Element<_> = if menu.is_arranging {
        arrange::handle(menu, container(title), Grabbed::Section(module))
    } else {
        title.into()
    };
    // Red only where you are: the accent grows and lights up under the
    // section that holds the highlight, and stays a quiet grey elsewhere.
    let accent_color = mix(faded(INK, 0.16), signal(), presence);
    let accent = row![
        container(space())
            .width(Fixed(28.0 + 92.0 * presence))
            .height(2)
            .style(move |_: &iced::Theme| container::background(accent_color)),
        rule(),
    ]
    .align_y(Center);
    let start = menu.start(index);
    let tools = column(group.tools.iter().enumerate().map(|(row, tool)| {
        let lit = menu.motion.lit(index, row);
        if menu.is_arranging {
            arrange::tile(menu, tool, shape.tile, lit)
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
    let about = shape.has_about.then(|| {
        container(
            text(module.about())
                .size(size::SMALL)
                .color(MUTED)
                .wrapping(Wrapping::None),
        )
        .clip(true)
    });
    let is_grabbed = menu.grabbed == Some(Grabbed::Section(module));
    let (spacing, above) = if shape.has_about {
        (12, 20.0)
    } else {
        (8, 12.0)
    };
    container(column![title, about, accent, stack![highlight, tools]].spacing(spacing))
        .padding([above, CARD_PADDING])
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
    let bar = container(space())
        .width(Fixed(3.0))
        .height(Fill)
        .style(move |_: &iced::Theme| container::background(faded(signal(), presence)));
    let plate = container(bar)
        .width(Fill)
        .height(Fixed(height))
        .style(move |_: &iced::Theme| container::background(faded(INK, 0.075 * presence)));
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

fn tile<'a>(
    menu: &'a Menu,
    tool: &'static Tool,
    place: usize,
    shape: Shape,
    lit: f32,
) -> Element<'a, Input> {
    let Shape {
        tile: height,
        width,
        ..
    } = shape;
    let large = height >= 76.0;
    let about_size = if large { size::BODY } else { size::SMALL };
    let hotkey = menu.hotkey(Target::Tool(tool.id));
    // Room for the words: the card, less its padding, the indent and a hotkey.
    let chip = hotkey.map_or(0.0, |hotkey| hotkey.to_string().len() as f32 * 7.8 + 16.0);
    let gap = if hotkey.is_some() { 16.0 } else { 0.0 };
    let all = width - 2.0 * CARD_PADDING - INDENT - 4.0;
    let room = all - gap - chip;
    let name = text(tool.name)
        .size(name_size(height).min(all / LONGEST_NAME))
        .color(mix(faded(INK, 0.86), INK, lit))
        .wrapping(Wrapping::None);
    let lines = if height >= 84.0 { 2 } else { 1 };
    let about = (height >= ROOMY).then(|| {
        text(fit(first_sentence(tool.summary), room, about_size, lines))
            .size(about_size)
            .color(mix(MUTED, faded(INK, 0.8), lit))
            .line_height(1.3)
            .wrapping(Wrapping::None)
    });
    // The words never move: the highlight moves behind them.
    let content = row![
        container(column![name, about].spacing(4))
            .clip(true)
            .width(Fill),
        hotkey_chip(hotkey),
    ]
    .spacing(gap)
    .align_y(Center)
    .height(Fill)
    .padding(Padding::ZERO.left(INDENT).right(4));
    pick_by_pointer(menu, content.into(), place, height)
}

/// How wide the longest name of a tool is, for each pixel of its size. Every
/// name gets the same size, so that one decides.
const LONGEST_NAME: f32 = 22.0 * 0.6;

/// Smaller in a low row.
fn name_size(height: f32) -> f32 {
    if height >= 76.0 {
        21.0
    } else {
        size::ITEM.min(height * 0.56)
    }
}

/// `words` cut to what fits in `lines` lines of `room` pixels, with an
/// ellipsis when it is cut. The font is monospaced: a letter is 0.6 of its
/// size, and one letter is kept spare so a line never wraps by itself.
fn fit(words: &str, room: f32, size: f32, lines: usize) -> String {
    let per_line = ((room / (size * 0.6)).floor() as usize)
        .saturating_sub(1)
        .max(8);
    let mut kept: Vec<String> = vec![String::new()];
    for word in words.split_whitespace() {
        let line = kept.last_mut().map_or(0, |line| line.chars().count());
        let needed = line + usize::from(line > 0) + word.chars().count();
        if needed > per_line {
            if kept.len() == lines {
                let last = kept.last_mut();
                if let Some(last) = last {
                    while last.chars().count() + 1 > per_line {
                        last.pop();
                    }
                    let trimmed = last.trim_end_matches([',', ';', ':', ' ']).to_owned();
                    *last = format!("{trimmed}…");
                }
                return kept.join("\n");
            }
            kept.push(String::new());
        }
        if let Some(line) = kept.last_mut() {
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
    }
    kept.join("\n")
}

/// What a summary says first, short enough for one line.
fn first_sentence(summary: &str) -> &str {
    summary
        .split(". ")
        .next()
        .unwrap_or(summary)
        .trim_end_matches('.')
}

/// The search results, in one long list.
fn results(menu: &Menu) -> Element<'_, Input> {
    let list: Element<_> = if menu.results.is_empty() {
        column![
            text("Nothing matches that.").size(size::ITEM),
            text("Try a tool, a program, or a sum like 18% of 250.").color(MUTED),
        ]
        .spacing(8)
        .padding([16, 28])
        .into()
    } else {
        let rows = menu.rows().enumerate();
        let list = column(rows.map(|(row, (place, entry))| result(menu, place, entry, row)));
        let count = menu.rows().count();
        let presence = menu.motion.list_presence.value.clamp(0.0, 1.0);
        let highlight = glider(menu.motion.list.value, presence, RESULT_HEIGHT, count);
        stack![highlight, list].into()
    };
    mouse_area(
        container(list)
            .padding([16, 24])
            .width(FillPortion(13))
            .height(Fill),
    )
    .on_scroll(|delta| {
        let (mouse::ScrollDelta::Lines { y, .. } | mouse::ScrollDelta::Pixels { y, .. }) = delta;
        Input::Scroll(if y < 0.0 { 1 } else { -1 })
    })
    .into()
}

fn result<'a>(menu: &'a Menu, place: usize, entry: &'a Entry, row: usize) -> Element<'a, Input> {
    let selected = menu.selected() == place;
    let lit = menu.motion.lit_result(row);
    let (name, kind, state) = match entry {
        Entry::Tool(tool) => (tool.name, tool.module.label(), availability(tool)),
        Entry::Window(window) => (
            window.title.as_str(),
            window.app.as_str(),
            text("Open now").size(size::SMALL).color(signal()).into(),
        ),
        Entry::App(app) => (app.name.as_str(), "Program", space().into()),
        Entry::Answer(answer) => (answer.as_str(), "Answer", space().into()),
    };
    let content = row![
        container(
            column![
                text(name)
                    .size(size::ITEM)
                    .color(mix(faded(INK, 0.86), INK, lit))
                    .wrapping(Wrapping::None),
                text(kind).size(size::SMALL).color(MUTED),
            ]
            .spacing(2),
        )
        .clip(true)
        .width(Fill),
        state,
    ]
    .spacing(22)
    .align_y(Center)
    .height(Fill)
    .padding(Padding::ZERO.left(INDENT).right(24));
    mouse_area(
        button(content)
            .on_press(if selected {
                Input::StartSelected
            } else {
                Input::Select(place)
            })
            .padding(0)
            .width(Fill)
            .height(RESULT_HEIGHT)
            .style(styles::pressable),
    )
    .on_enter(Input::Select(place))
    .interaction(mouse::Interaction::Pointer)
    .into()
}

fn availability(tool: &Tool) -> Element<'static, Input> {
    let (label, color) = if tool.is_ready() {
        ("Ready", MUTED)
    } else {
        ("Planned", PENDING)
    };
    text(label).size(size::SMALL).color(color).into()
}

/// The selected entry, large. When the selection changes, the old one fades
/// out quickly and the new one comes in, so the change reads as one movement.
fn details(menu: &Menu) -> Element<'_, Input> {
    const OUT: f32 = 0.35;
    let change = menu.motion.preview.value.clamp(0.0, 1.0);
    let content = match &menu.motion.previous {
        Some(previous) if change < OUT => {
            fade(entry_details(menu, Some(previous)), change / OUT, 0.0)
        }
        _ => {
            let shown = ((change - OUT) / (1.0 - OUT)).clamp(0.0, 1.0);
            let shown = if menu.motion.previous.is_some() {
                shown
            } else {
                1.0
            };
            fade(
                entry_details(menu, menu.current()),
                1.0 - shown,
                8.0 * (1.0 - shown),
            )
        }
    };
    container(content)
        .padding(28)
        .width(FillPortion(7))
        .height(Fill)
        .into()
}

fn entry_details<'a>(menu: &'a Menu, entry: Option<&'a Entry>) -> Element<'a, Input> {
    match entry {
        Some(Entry::Tool(tool)) => tool_details(menu, tool),
        Some(Entry::Window(window)) => window_details(window),
        Some(Entry::App(app)) => app_details(app),
        Some(Entry::Answer(answer)) => answer_details(answer),
        None => space().into(),
    }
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
        .style(move |_: &iced::Theme| container::background(faded(crate::theme::PANEL, hidden)));
    container(stack![content, cover])
        .padding(Padding::ZERO.top(drop))
        .into()
}

fn hotkey_button<'a>(menu: &Menu, target: Target) -> Element<'a, Input> {
    let (label, color) = match menu.hotkey(target) {
        Some(hotkey) => (hotkey.to_string(), INK),
        None => ("Set a hotkey".to_owned(), MUTED),
    };
    button(text(label).size(size::SMALL).color(color))
        .on_press(Input::Record(target))
        .padding([8, 14])
        .style(styles::key)
        .into()
}

fn start_button<'a>(label: &'a str, enabled: bool) -> Element<'a, Input> {
    button(text(label).font(BOLD).center().width(Fill))
        .on_press_maybe(enabled.then_some(Input::StartSelected))
        .padding([12, 18])
        .width(Fixed(190.0))
        .style(styles::run_button)
        .into()
}

fn tool_details<'a>(menu: &'a Menu, tool: &'static Tool) -> Element<'a, Input> {
    let scope = canvas(Scope {
        tool: tool.id,
        monitors: &menu.monitors,
        elapsed: menu.since_selected(),
    })
    .width(Fill)
    .height(Fill);
    let number = Module::ALL
        .iter()
        .position(|module| *module == tool.module)
        .map_or(0, |place| place + 1);
    let words = column![
        text(format!(
            "{number:02}  {}",
            tool.module.label().to_uppercase()
        ))
        .font(BOLD)
        .size(size::SMALL)
        .color(signal()),
        text(tool.name).font(BOLD).size(34),
        text(tool.summary).color(MUTED).line_height(1.5),
        text(tool.command).size(size::SMALL).color(faded(INK, 0.55)),
        row![
            start_button(
                if tool.is_ready() {
                    "Start"
                } else {
                    "Not built yet"
                },
                tool.is_ready()
            ),
            tool.is_ready()
                .then(|| hotkey_button(menu, Target::Tool(tool.id))),
        ]
        .spacing(16)
        .align_y(Center),
    ]
    .spacing(12);
    column![
        container(scope)
            .height(FillPortion(5))
            .style(styles::screen),
        container(words).height(FillPortion(3)),
    ]
    .spacing(26)
    .into()
}

fn app_details(app: &App) -> Element<'_, Input> {
    let comment = if app.comment.is_empty() {
        "An installed program."
    } else {
        &app.comment
    };
    pick(initial(&app.name), app.name.clone(), comment, "Open")
}

fn window_details(window: &Open) -> Element<'_, Input> {
    // A title can be a whole sentence, and the button below it has to stay.
    let title = fit(&window.title, 520.0, 34.0, 2);
    pick(initial(&window.app), title, &window.app, "Go to it")
}

fn initial<'a>(name: &str) -> container::Container<'a, Input> {
    let initial = name.chars().next().unwrap_or(' ').to_uppercase();
    let letter = text(initial.to_string()).font(BOLD).size(160);
    container(letter.color(signal()))
}

fn answer_details(answer: &str) -> Element<'_, Input> {
    // Smaller when it is long, so it stays on one line.
    let size = (900.0 / answer.chars().count().max(1) as f32).clamp(24.0, 96.0);
    let large = text(answer).font(BOLD).size(size).color(signal());
    pick(
        container(large),
        "Answer".to_owned(),
        "It also knows units, such as 12 km in miles.",
        "Copy",
    )
}

/// The details of something other than a tool.
fn pick<'a>(
    drawing: container::Container<'a, Input>,
    name: String,
    about: &'a str,
    action: &'a str,
) -> Element<'a, Input> {
    column![
        drawing
            .center(Fill)
            .height(FillPortion(5))
            .style(styles::screen),
        container(
            column![
                text(name).font(BOLD).size(34),
                text(about).color(MUTED).line_height(1.5),
                start_button(action, true),
            ]
            .spacing(12)
        )
        .height(FillPortion(3)),
    ]
    .spacing(26)
    .into()
}

/// The action bar: what is selected on the left, what the keys do with it
/// on the right, the main action brightest.
fn footer(menu: &Menu) -> Element<'_, Input> {
    let (name, kind) = match menu.current() {
        Some(Entry::Tool(tool)) => (tool.name, tool.module.label()),
        Some(Entry::Window(window)) => (window.title.as_str(), window.app.as_str()),
        Some(Entry::App(app)) => (app.name.as_str(), "Program"),
        Some(Entry::Answer(answer)) => (answer.as_str(), "Answer"),
        None => ("Nothing found", ""),
    };
    let selected = row![
        container(space())
            .width(Fixed(3.0))
            .height(Fixed(14.0))
            .style(styles::marker(true)),
        // The title of a window may be long, and the keys need their place.
        text(fit(name, 420.0, size::SMALL, 1))
            .size(size::SMALL)
            .color(INK)
            .wrapping(Wrapping::None),
        text(kind).size(size::SMALL).color(MUTED),
    ]
    .spacing(10)
    .align_y(Center);
    let moves = if menu.is_browsing() {
        row![
            hint("↑↓", "tool"),
            hint("←→", "section"),
            hint("Type", "search")
        ]
    } else {
        row![hint("↑↓", "choose")]
    };
    let start = row![
        text("Start").size(size::SMALL).color(INK),
        container(text("Enter").font(BOLD).size(size::SMALL).color(INK))
            .padding([2, 8])
            .style(styles::chip),
    ]
    .spacing(8)
    .align_y(Center);
    row![
        selected,
        space::horizontal(),
        moves.spacing(22),
        vertical_rule(),
        hint("Ctrl+E", "arrange"),
        hint("Ctrl+H", "hotkey"),
        hint("Ctrl+,", "settings"),
        hint("Esc", "close"),
        start,
    ]
    .spacing(22)
    .align_y(Center)
    .height(Fixed(44.0))
    .padding([0, 32])
    .into()
}

#[cfg(test)]
mod tests {
    use desktop_core::tools;

    use super::{LONGEST_NAME, fit};

    #[test]
    fn no_name_is_longer_than_the_rows_reckon_with() {
        for tool in tools::ALL {
            assert!(
                tool.name.len() as f32 * 0.6 <= LONGEST_NAME,
                "{}",
                tool.name
            );
        }
    }

    #[test]
    fn long_words_get_two_lines_and_an_ellipsis() {
        let words = "Takes every monitor at full resolution, to the clipboard and a PNG file";
        // 20 letters a line at size 10 is 120 pixels, less one spare.
        let fitted = fit(words, 120.0, 10.0, 2);
        let lines: Vec<_> = fitted.lines().collect();
        assert_eq!(lines.len(), 2);
        assert!(
            lines.iter().all(|line| line.chars().count() <= 19),
            "{fitted}"
        );
        assert!(fitted.ends_with('…'));
        assert_eq!(fit("Short", 120.0, 10.0, 2), "Short");
    }
}
