//! Draws the menu: every tool in its section, or the search results, with the
//! selected one large at the right.

use std::time::Duration;

use desktop_core::{
    Module, Target, Tool,
    search::{App, Entry},
};
use iced::{
    Alignment::Center,
    Element,
    Length::{Fill, FillPortion, Fixed},
    Padding, mouse,
    widget::{
        button, canvas, column, container, mouse_area, responsive, row, space, text,
        text::Wrapping, text_input,
    },
};

use super::state::{Input, Menu};
use crate::{
    theme::{BOLD, FONT, INK, MUTED, PENDING, SIGNAL, faded, size, styles},
    widgets::{
        RECORDER_HEIGHT, Scope, motion,
        panel::{OPENING, framed_open, hint, rule, vertical_rule},
        recorder,
    },
};

/// The search field's id, to give it focus.
pub const PROMPT: &str = "prompt";

/// Between one section coming in and the next.
const STAGGER: Duration = Duration::from_millis(55);
const SECTION_IN: Duration = Duration::from_millis(380);
const SELECTION_IN: Duration = Duration::from_millis(200);
/// What a section takes besides its tools: its title, line and margins.
const SECTION_TOP: f32 = 114.0;
const GAP: f32 = 18.0;
/// Below this height a tool shows only its name.
const ROOMY: f32 = 48.0;

pub fn view(menu: &Menu) -> Element<'_, Input> {
    let opened = menu.since_opened();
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
            .color(SIGNAL),
        text(concat!("v", env!("CARGO_PKG_VERSION")))
            .size(size::SMALL)
            .color(MUTED),
    ]
    .spacing(2)
    .width(Fixed(170.0));
    let field: Element<_> = match &menu.recording {
        Some(recording) => recorder(recording),
        None => row![
            text(">").font(BOLD).size(size::PROMPT).color(SIGNAL),
            text_input("Search tools and programs, or type a sum", &menu.query)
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
    let count = desktop_core::tools::ALL.len();
    row![
        brand,
        container(field).width(Fill),
        text(format!("{count} tools in {} sections", Module::ALL.len()))
            .size(size::SMALL)
            .color(MUTED),
    ]
    .spacing(28)
    .align_y(Center)
    .padding([10, 32])
    .into()
}

/// Every tool, in three columns of sections.
fn sections(menu: &Menu) -> Element<'_, Input> {
    let most = Module::ALL
        .iter()
        .map(|module| module.tools().count())
        .max()
        .unwrap_or(1) as f32;
    let content = responsive(move |space| {
        // The tools grow with the room, so a large screen is not half empty.
        let card = (space.height - GAP) / 2.0;
        let tile = ((card - SECTION_TOP - 2.0 * (most - 1.0)) / most).clamp(36.0, 96.0);
        grid(menu, tile)
    });
    container(content)
        .padding(24)
        .width(FillPortion(13))
        .height(Fill)
        .into()
}

fn grid(menu: &Menu, tile: f32) -> Element<'_, Input> {
    let opened = menu.since_opened();
    let mut lines = column![].spacing(18);
    for (line, modules) in Module::ALL.chunks(3).enumerate() {
        let mut cards = row![].spacing(18).height(Fill);
        for (column, module) in modules.iter().enumerate() {
            let number = line * 3 + column;
            let delay = OPENING / 2 + STAGGER * number as u32;
            let progress = motion::progress(opened, delay, SECTION_IN);
            let card = container(section(menu, *module, number + 1, tile))
                .width(Fill)
                .height(Fill);
            cards = cards.push(motion::reveal(card, progress));
        }
        lines = lines.push(cards);
    }
    lines.into()
}

fn section(menu: &Menu, module: Module, number: usize, height: f32) -> Element<'_, Input> {
    let current = match menu.current() {
        Some(Entry::Tool(tool)) => Some(tool.module),
        _ => None,
    };
    let is_active = current == Some(module);
    let title = row![
        text(format!("{number:02}"))
            .font(BOLD)
            .size(size::SMALL)
            .color(SIGNAL),
        text(module.label().to_uppercase())
            .font(BOLD)
            .size(size::BODY)
            .color(if is_active { INK } else { MUTED }),
        space::horizontal(),
        text(module.tools().count().to_string())
            .size(size::SMALL)
            .color(MUTED),
    ]
    .spacing(12)
    .align_y(Center);
    // The accent grows under the section that holds the selected tool.
    let grown = if is_active {
        motion::progress(menu.since_selected(), Duration::ZERO, SELECTION_IN)
    } else {
        0.0
    };
    let accent = row![
        container(space())
            .width(Fixed(28.0 + 92.0 * grown))
            .height(2)
            .style(styles::marker(true)),
        rule(),
    ]
    .align_y(Center);
    let mut tools = column![].spacing(2);
    for tool in module.tools() {
        if let Some(place) = menu.place(tool.id) {
            tools = tools.push(tile(menu, tool, place, height));
        }
    }
    container(
        column![
            title,
            container(
                text(module.about())
                    .size(size::SMALL)
                    .color(MUTED)
                    .wrapping(Wrapping::None)
            )
            .clip(true),
            accent,
            tools,
        ]
        .spacing(12),
    )
    .padding([20, 22])
    .width(Fill)
    .height(Fill)
    .style(styles::card(is_active))
    .into()
}

fn tile<'a>(menu: &'a Menu, tool: &'static Tool, place: usize, height: f32) -> Element<'a, Input> {
    let selected = menu.selected() == place;
    let lit = if selected {
        motion::progress(menu.since_selected(), Duration::ZERO, SELECTION_IN)
    } else {
        0.0
    };
    let large = height >= 76.0;
    let name = text(tool.name)
        .size(if large { 21.0 } else { size::ITEM })
        .font(if selected { BOLD } else { FONT })
        .wrapping(Wrapping::None);
    let about = (height >= ROOMY).then(|| {
        text(first_sentence(tool.summary))
            .size(if large { size::BODY } else { size::SMALL })
            .color(MUTED)
            .wrapping(Wrapping::None)
    });
    let key: Element<_> = match menu.hotkey(Target::Tool(tool.id)) {
        Some(hotkey) => container(text(hotkey.to_string()).size(size::SMALL).color(INK))
            .padding([3, 8])
            .style(styles::chip)
            .into(),
        None => space().into(),
    };
    let content = row![
        container(space())
            .width(Fixed(3.0))
            .height(Fixed(height * lit))
            .style(styles::marker(true)),
        container(column![name, about].spacing(4))
            .clip(true)
            .width(Fill),
        key,
    ]
    .spacing(16)
    .align_y(Center)
    .padding(Padding::ZERO.right(12));
    mouse_area(
        button(content)
            .on_press(if selected {
                Input::StartSelected
            } else {
                Input::Select(place)
            })
            .padding(0)
            .width(Fill)
            .height(height)
            .style(styles::lit_row(lit)),
    )
    .on_enter(Input::Select(place))
    .interaction(mouse::Interaction::Pointer)
    .into()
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
        column(menu.rows().map(|(place, entry)| result(menu, place, entry))).into()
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

fn result<'a>(menu: &'a Menu, place: usize, entry: &'a Entry) -> Element<'a, Input> {
    let selected = menu.selected() == place;
    let lit = if selected {
        motion::progress(menu.since_selected(), Duration::ZERO, SELECTION_IN)
    } else {
        0.0
    };
    let (name, kind, state) = match entry {
        Entry::Tool(tool) => (tool.name, tool.module.label(), availability(tool)),
        Entry::App(app) => (app.name.as_str(), "Program", space().into()),
        Entry::Answer(answer) => (answer.as_str(), "Answer", space().into()),
    };
    let content = row![
        container(space())
            .width(3)
            .height(Fixed(56.0 * lit))
            .style(styles::marker(true)),
        container(
            column![
                text(name)
                    .size(size::ITEM)
                    .font(if selected { BOLD } else { FONT })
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
    .padding(Padding::ZERO.right(24));
    mouse_area(
        button(content)
            .on_press(if selected {
                Input::StartSelected
            } else {
                Input::Select(place)
            })
            .padding(0)
            .width(Fill)
            .height(56)
            .style(styles::lit_row(lit)),
    )
    .on_enter(Input::Select(place))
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

fn details(menu: &Menu) -> Element<'_, Input> {
    let content = match menu.current() {
        Some(Entry::Tool(tool)) => tool_details(menu, tool),
        Some(Entry::App(app)) => app_details(app),
        Some(Entry::Answer(answer)) => answer_details(answer),
        None => space().into(),
    };
    container(content)
        .padding(28)
        .width(FillPortion(7))
        .height(Fill)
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
        .color(SIGNAL),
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
    let shown = motion::progress(menu.since_selected(), Duration::ZERO, SELECTION_IN);
    column![
        container(scope)
            .height(FillPortion(5))
            .style(styles::screen),
        container(motion::reveal(words, shown)).height(FillPortion(3)),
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
    let initial = app.name.chars().next().unwrap_or(' ').to_uppercase();
    pick(
        container(text(initial.to_string()).font(BOLD).size(160).color(SIGNAL)),
        &app.name,
        comment,
        "Open",
    )
}

fn answer_details(answer: &str) -> Element<'_, Input> {
    // Smaller when it is long, so it stays on one line.
    let size = (900.0 / answer.chars().count().max(1) as f32).clamp(24.0, 96.0);
    let large = text(answer).font(BOLD).size(size).color(SIGNAL);
    pick(
        container(large),
        "Answer",
        "It also knows units, such as 12 km in miles.",
        "Copy",
    )
}

/// The details of something other than a tool.
fn pick<'a>(
    drawing: container::Container<'a, Input>,
    name: &'a str,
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

fn footer(menu: &Menu) -> Element<'_, Input> {
    let hints = if menu.is_browsing() {
        row![
            hint("↑↓", "tool"),
            hint("←→", "section"),
            hint("Enter", "start"),
            hint("Type", "search"),
        ]
    } else {
        row![
            hint("↑↓", "choose"),
            hint("Enter", "start"),
            hint("Esc", "close"),
            space(),
        ]
    };
    row![
        hints.spacing(22),
        hint("Ctrl+H", "set hotkey"),
        hint("Ctrl+,", "settings"),
        hint("Esc", "close"),
        space::horizontal(),
        text("Open Seized Desktop with")
            .size(size::SMALL)
            .color(MUTED),
        hotkey_button(menu, Target::Menu),
    ]
    .spacing(22)
    .align_y(Center)
    .padding([10, 32])
    .into()
}
