//! Draws the research window.

use desktop_core::research::{Mode, Source};
use iced::{
    Alignment::Center,
    Element,
    Length::Fill,
    Padding, mouse,
    widget::{
        button, column, container, mouse_area, rich_text, row, scrollable, space, span, text,
        text::{Span, Wrapping},
        text_input,
    },
};

use super::{
    prose::{Block, Piece},
    state::{Engine, Exchange, Input, Phase, Research},
};
use crate::{
    theme::{BOLD, INK, MUTED, PENDING, SIGNAL, faded, size, styles},
    widgets::panel::{framed, header, hint, rule, vertical_rule},
};

/// The id of the field for the question, to give it focus.
pub const PROMPT: &str = "prompt";
/// The id of the answer, to scroll it.
pub const ANSWER: &str = "answer";

pub fn view(research: &Research) -> Element<'_, Input> {
    let middle: Element<_> = match research.visible() {
        Some(one) => row![answer(one), vertical_rule(), sources(one)]
            .height(Fill)
            .into(),
        None => welcome(research),
    };
    let panel = column![
        header(),
        prompt(research),
        rule(),
        middle,
        rule(),
        footer(research),
    ];
    framed(panel, Input::Close)
}

fn prompt(research: &Research) -> Element<'_, Input> {
    let words = if research.exchanges.is_empty() {
        "Ask anything"
    } else {
        "Ask more about it"
    };
    let field = text_input(words, &research.question)
        .id(PROMPT)
        .on_input(Input::Type)
        .size(size::ITEM)
        .padding(0)
        .style(styles::prompt);
    let modes = Mode::ALL.map(|mode| {
        let name = match mode {
            Mode::Quick => "Quick",
            Mode::Deep => "Deep",
            Mode::Offline => "No web",
        };
        button(text(name).size(size::SMALL))
            .on_press(Input::Mode(mode))
            .padding([5, 12])
            .style(styles::tool(mode == research.mode))
            .into()
    });
    row![
        text(">").font(BOLD).size(size::ITEM).color(SIGNAL),
        field,
        row(modes).spacing(4),
    ]
    .spacing(12)
    .align_y(Center)
    .height(62)
    .padding([0, 28])
    .into()
}

fn welcome(research: &Research) -> Element<'_, Input> {
    let about =
        |name, about| row![text(name).font(BOLD).width(90), text(about).color(MUTED)].spacing(12);
    let state: Element<_> = match (&research.engine, &research.message) {
        (Engine::Broken, Some(problem)) => text(problem).color(PENDING).into(),
        _ => text("The model runs on this computer. Only searches and page visits go online.")
            .size(size::SMALL)
            .color(MUTED)
            .into(),
    };
    let content = column![
        about("Quick", "one search, a short answer"),
        about("Deep", "several searches, more pages, a longer answer"),
        about(
            "No web",
            "only what the model knows, and nothing goes online"
        ),
        space().height(10),
        state,
    ]
    .spacing(12)
    .max_width(680);
    container(content).center(Fill).into()
}

fn answer(one: &Exchange) -> Element<'_, Input> {
    let mut content = column![text(&one.question).font(BOLD).size(size::ITEM)].spacing(13);
    if let Some(state) = state(one) {
        content = content.push(state);
    }
    for block in &one.blocks {
        content = content.push(draw(block));
    }
    let content = container(content.width(Fill)).padding([22, 28]);
    scrollable(content)
        .id(ANSWER)
        .width(Fill)
        .height(Fill)
        .into()
}

/// What happens until the first word.
fn state(one: &Exchange) -> Option<Element<'_, Input>> {
    let (words, color) = match &one.phase {
        Phase::Thinking => ("Thinking".to_owned(), MUTED),
        Phase::Searching(words) => (format!("Searching for {}", words.join(", ")), MUTED),
        Phase::Reading(1) => ("Read 1 page".to_owned(), MUTED),
        Phase::Reading(count) => (format!("Read {count} pages"), MUTED),
        Phase::Writing if one.text.is_empty() => ("Writing".to_owned(), MUTED),
        Phase::Stopped => ("Stopped".to_owned(), PENDING),
        Phase::Failed(problem) => (problem.clone(), PENDING),
        Phase::Writing | Phase::Done(_) => return None,
    };
    Some(text(words).color(color).into())
}

fn draw(block: &Block) -> Element<'_, Input> {
    let prose = |pieces: &'_ [Piece], large: bool| {
        let spans: Vec<Span<'_, usize>> = pieces
            .iter()
            .map(|piece| match piece {
                Piece::Plain(words) if large => span(words.clone()).font(BOLD),
                Piece::Plain(words) => span(words.clone()),
                Piece::Strong(words) => span(words.clone()).font(BOLD),
                Piece::Code(words) => span(words.clone())
                    .color(SIGNAL)
                    .background(faded(INK, 0.08))
                    .padding([0, 3]),
                Piece::Source(number) => span(format!("[{number}]"))
                    .size(size::SMALL)
                    .color(SIGNAL)
                    .link(*number),
            })
            .collect();
        rich_text(spans)
            .on_link_click(Input::Open)
            .size(if large { size::ITEM } else { size::BODY })
            .line_height(1.5)
            .width(Fill)
    };
    match block {
        Block::Heading(pieces) => container(prose(pieces, true))
            .padding(Padding::ZERO.top(8))
            .into(),
        Block::Text(pieces) => prose(pieces, false).into(),
        Block::Point(mark, depth, pieces) => row![
            text(mark).color(SIGNAL).line_height(1.5).width(26),
            prose(pieces, false)
        ]
        .padding(Padding::ZERO.left(*depth as f32 * 20.0))
        .into(),
        Block::Code(code) => container(text(code).size(size::SMALL).line_height(1.45))
            .padding([12, 16])
            .width(Fill)
            .style(styles::screen)
            .into(),
    }
}

fn sources(one: &Exchange) -> Element<'_, Input> {
    let content: Element<_> = if one.sources.is_empty() {
        let words = match (one.mode, &one.phase) {
            (Mode::Offline, _) => "No sources: this is what the model knows by itself. Check it.",
            (_, Phase::Done(_)) => "No page could be read for this.",
            _ => "",
        };
        text(words).size(size::SMALL).color(MUTED).into()
    } else {
        let rows = one.sources.iter().enumerate();
        let rows = rows.map(|(place, one)| source(place + 1, one));
        scrollable(column(rows).spacing(14)).height(Fill).into()
    };
    container(content).padding([22, 22]).width(330).into()
}

fn source(number: usize, source: &Source) -> Element<'_, Input> {
    let about = column![
        container(text(&source.title).wrapping(Wrapping::None))
            .clip(true)
            .width(Fill),
        text(&source.site).size(size::SMALL).color(MUTED),
    ]
    .spacing(2);
    let number_of = text(number).font(BOLD).color(SIGNAL).width(26);
    mouse_area(row![number_of, about])
        .on_press(Input::Open(number))
        .interaction(mouse::Interaction::Pointer)
        .into()
}

fn footer(research: &Research) -> Element<'_, Input> {
    let count = research.exchanges.len();
    let left: Element<_> = match (&research.message, research.engine) {
        (Some(message), engine) if count > 0 => text(message)
            .size(size::SMALL)
            .color(if engine == Engine::Broken {
                PENDING
            } else {
                INK
            })
            .into(),
        _ => {
            let press = |key, name, input| {
                mouse_area(hint(key, name))
                    .on_press(input)
                    .interaction(mouse::Interaction::Pointer)
            };
            let mut hints = row![hint("Tab", "kind")].spacing(20);
            if count > 0 {
                hints = hints.push(hint("Ctrl+1", "open source"));
                hints = hints.push(press("Ctrl+Y", "copy", Input::Copy));
                hints = hints.push(press("Ctrl+N", "new", Input::New));
            }
            if count > 1 {
                hints = hints.push(press("Alt+↑", "earlier", Input::Turn(-1)));
            }
            let end = if research.is_busy() { "stop" } else { "close" };
            hints.push(hint("Esc", end)).into()
        }
    };
    let speed = match (research.visible().map(|one| &one.phase), research.engine) {
        (_, Engine::Starting) => "Loading the model".to_owned(),
        (Some(Phase::Done(speed)), _) => {
            format!("{:.1} s, {:.0} tokens per second", speed.all, speed.pace)
        }
        _ => String::new(),
    };
    let (label, input) = if research.is_busy() {
        ("Stop", Some(Input::Stop))
    } else {
        let can = !research.question.trim().is_empty() && research.engine != Engine::Broken;
        ("Ask", can.then_some(Input::Ask))
    };
    row![
        left,
        space::horizontal(),
        text(speed).size(size::SMALL).color(MUTED),
        button(text(label).font(BOLD).size(size::SMALL))
            .on_press_maybe(input)
            .padding([8, 18])
            .style(styles::run_button),
    ]
    .spacing(16)
    .align_y(Center)
    .height(50)
    .padding([0, 28])
    .into()
}
