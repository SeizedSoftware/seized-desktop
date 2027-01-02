//! Draws the emoji window: the search, the groups, a grid of glyphs and the
//! selected one large beside it.

use iced::{
    Alignment::Center,
    Background, Element,
    Length::{Fill, FillPortion, Fixed},
    mouse,
    widget::{
        button, column, container, mouse_area, row, scrollable, space, text, text::Wrapping,
        text_input,
    },
};

use super::state::{COLUMNS, Input, Picker};
use crate::{
    icons::{Glyph, glyph},
    theme::{BOLD, INK, MUTED, faded, signal, size, styles},
    widgets::panel::{framed, hint, rule, vertical_rule},
};

pub const PROMPT: &str = "prompt";
const CELL: f32 = 64.0;
/// The colour emoji font, asked for by name so a plainer one is not used first.
const EMOJI: iced::Font = iced::Font::with_name("Noto Color Emoji");

pub fn view(picker: &Picker) -> Element<'_, Input> {
    let search = row![
        glyph(Glyph::Search, 24.0, MUTED),
        text_input(
            "Find an emoji or a symbol, such as thumbs, arrow or euro",
            &picker.query
        )
        .id(PROMPT)
        .on_input(Input::Search)
        .on_submit(Input::Key(
            iced::keyboard::Key::Named(iced::keyboard::key::Named::Enter),
            iced::keyboard::Modifiers::empty(),
        ))
        .size(size::PROMPT)
        .padding(0)
        .style(styles::prompt),
    ]
    .spacing(16)
    .align_y(Center)
    .padding([18, 32]);
    let footer = row![
        hint("Type", "find"),
        hint("←→↑↓", "choose"),
        hint("Tab", "group"),
        space::horizontal(),
        hint("Esc", "close"),
        hint("Enter", "copy"),
    ]
    .spacing(22)
    .align_y(Center)
    .padding([12, 32]);
    framed(
        column![
            search,
            rule(),
            tabs(picker),
            rule(),
            row![grid(picker), vertical_rule(), details(picker)].height(Fill),
            rule(),
            footer,
        ],
        Input::Close,
    )
}

fn tabs(picker: &Picker) -> Element<'_, Input> {
    let mut tabs = row![].spacing(6).align_y(Center);
    for tab in &picker.tabs {
        let active = !picker.is_searching() && *tab == picker.tab;
        let label = text(tab.label())
            .size(size::SMALL)
            .font(if active { BOLD } else { crate::theme::FONT })
            .color(if active { INK } else { MUTED });
        let underline = container(space())
            .width(Fill)
            .height(2)
            .style(move |_: &iced::Theme| {
                container::background(if active {
                    signal()
                } else {
                    iced::Color::TRANSPARENT
                })
            });
        tabs = tabs.push(
            button(column![container(label).padding([10, 14]), underline].width(iced::Shrink))
                .on_press(Input::Tab(*tab))
                .padding(0)
                .style(styles::pressable),
        );
    }
    if picker.is_searching() {
        tabs = tabs.push(space::horizontal()).push(
            text(format!("{} found", picker.shown.len()))
                .size(size::SMALL)
                .color(MUTED),
        );
    }
    container(tabs).padding([4, 24]).width(Fill).into()
}

fn grid(picker: &Picker) -> Element<'_, Input> {
    if picker.shown.is_empty() {
        return container(text("Nothing by that name").color(MUTED))
            .center(Fill)
            .width(FillPortion(3))
            .into();
    }
    let mut lines = column![].spacing(4);
    for (line, glyphs) in picker.shown.chunks(COLUMNS).enumerate() {
        let mut cells = row![].spacing(4);
        for (column, glyph) in glyphs.iter().enumerate() {
            let index = line * COLUMNS + column;
            let selected = index == picker.selected;
            let cell = button(container(glyph_text(glyph, 30.0)).center(Fill))
                .on_press(Input::Pick(index))
                .padding(0)
                .width(Fill)
                .height(Fixed(CELL))
                .style(move |theme, status| {
                    let mut style = styles::pressable(theme, status);
                    if selected && style.background.is_none() {
                        style.background = Some(Background::Color(faded(INK, 0.1)));
                    }
                    if selected {
                        style.border = iced::Border {
                            color: faded(signal(), 0.8),
                            width: 1.0,
                            radius: crate::theme::ROUND.into(),
                        };
                    }
                    style
                });
            cells = cells.push(
                mouse_area(cell)
                    .on_enter(Input::Hover(index))
                    .interaction(mouse::Interaction::Pointer),
            );
        }
        for _ in glyphs.len()..COLUMNS {
            cells = cells.push(space().width(Fill));
        }
        lines = lines.push(cells);
    }
    container(scrollable(container(lines).padding([20, 28])).height(Fill))
        .width(FillPortion(3))
        .into()
}

fn details(picker: &Picker) -> Element<'_, Input> {
    let Some(glyph) = picker.current() else {
        return space().width(FillPortion(1)).into();
    };
    let codes: Vec<String> = glyph
        .text
        .chars()
        .filter(|letter| *letter != '\u{fe0f}')
        .map(|letter| format!("U+{:04X}", u32::from(letter)))
        .collect();
    let big = container(glyph_text(glyph, 160.0))
        .center(Fill)
        .height(FillPortion(3))
        .style(styles::screen);
    let words = column![
        text(glyph.group.label())
            .font(BOLD)
            .size(size::SMALL)
            .color(signal()),
        text(capitalised(glyph.name)).size(30).font(BOLD).color(INK),
        text(codes.join(" ")).size(size::SMALL).color(MUTED),
        text(glyph.keywords.replace(' ', " · "))
            .size(size::SMALL)
            .color(MUTED)
            .wrapping(Wrapping::Word),
    ]
    .spacing(10);
    column![big, container(words).height(FillPortion(2))]
        .spacing(24)
        .padding(28)
        .width(FillPortion(1))
        .into()
}

fn capitalised(name: &str) -> String {
    let mut letters = name.chars();
    letters
        .next()
        .map(|first| first.to_uppercase().chain(letters).collect())
        .unwrap_or_default()
}

/// Emoji in the colour font; symbols in Seized Desktop's own font, which has them.
fn glyph_text<'a>(glyph: &'a desktop_core::emoji::Glyph, size: f32) -> iced::widget::Text<'a> {
    let font = if glyph.group == desktop_core::emoji::Group::Symbols {
        crate::theme::FONT
    } else {
        EMOJI
    };
    text(glyph.text)
        .size(size)
        .font(font)
        .shaping(text::Shaping::Advanced)
}
