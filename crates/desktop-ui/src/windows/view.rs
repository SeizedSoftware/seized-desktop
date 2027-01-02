//! Draws the open windows as a grid of pictures, the chosen one lit.

use iced::{
    Alignment::Center,
    Color, ContentFit, Element,
    Length::{Fill, FillPortion},
    Padding, mouse,
    widget::{button, column, container, image, mouse_area, row, space, text, text::Wrapping},
};

use super::state::{Chooser, Input, Shown};
use crate::{
    theme::{BOLD, INK, MUTED, faded, signal, size, styles},
    widgets::panel::{framed, hint, rule},
};

pub fn view(chooser: &Chooser) -> Element<'_, Input> {
    let title = row![
        text("Capture window")
            .font(BOLD)
            .size(size::BODY)
            .color(signal()),
        text("Choose the window for the screenshot")
            .size(size::SMALL)
            .color(MUTED),
    ]
    .spacing(18)
    .align_y(Center)
    .padding([18, 32]);
    let body: Element<_> = if chooser.windows.is_empty() {
        container(text("No windows are open").color(MUTED))
            .center(Fill)
            .into()
    } else {
        grid(chooser)
    };
    let footer = row![
        hint("←→↑↓", "choose"),
        hint("1–9", "pick at once"),
        space::horizontal(),
        hint("Esc", "close"),
        hint("Enter", "capture"),
    ]
    .spacing(22)
    .align_y(Center)
    .padding([12, 32]);
    framed(column![title, rule(), body, rule(), footer], Input::Close)
}

fn grid(chooser: &Chooser) -> Element<'_, Input> {
    let columns = chooser.columns();
    let mut lines = column![].spacing(20).height(Fill);
    for (line, windows) in chooser.windows.chunks(columns).enumerate() {
        let mut cards = row![].spacing(20).height(Fill);
        for (column, shown) in windows.iter().enumerate() {
            let index = line * columns + column;
            let lit = chooser.lit.get(index).map_or(0.0, |spring| spring.value);
            cards = cards.push(card(shown, index, lit.clamp(0.0, 1.0)));
        }
        // Keep the last row's windows as wide as the others.
        for _ in windows.len()..columns {
            cards = cards.push(space().width(FillPortion(1)));
        }
        lines = lines.push(cards);
    }
    container(lines).padding(28).height(Fill).into()
}

fn card(shown: &Shown, index: usize, lit: f32) -> Element<'_, Input> {
    let picture = container(
        image(shown.picture.clone())
            .content_fit(ContentFit::Contain)
            .width(Fill)
            .height(Fill),
    )
    .padding(14)
    .width(Fill)
    .height(Fill);
    let number = text(format!("{}", index + 1))
        .font(BOLD)
        .size(size::SMALL)
        .color(mix(MUTED, signal(), lit));
    let label = row![
        number,
        column![
            text(&shown.title)
                .size(size::BODY)
                .color(mix(faded(INK, 0.8), INK, lit))
                .wrapping(Wrapping::None),
            text(&shown.app)
                .size(size::SMALL)
                .color(MUTED)
                .wrapping(Wrapping::None),
        ]
        .spacing(2)
        .width(Fill),
    ]
    .spacing(12)
    .align_y(Center)
    .padding(Padding::from([10, 16]));
    let inside = column![picture, container(label).clip(true)];
    let content = container(inside)
        .width(Fill)
        .height(Fill)
        .style(styles::card_lit(lit));
    let bar = container(space())
        .width(Fill)
        .height(2)
        .style(move |_: &iced::Theme| container::background(faded(signal(), lit)));
    mouse_area(
        button(column![content, bar])
            .on_press(Input::Pick(index))
            .padding(0)
            .width(FillPortion(1))
            .height(Fill)
            .style(styles::pressable),
    )
    .on_enter(Input::Hover(index))
    .interaction(mouse::Interaction::Pointer)
    .into()
}

fn mix(from: Color, to: Color, amount: f32) -> Color {
    let step = |a: f32, b: f32| a + (b - a) * amount;
    Color::from_rgba(
        step(from.r, to.r),
        step(from.g, to.g),
        step(from.b, to.b),
        step(from.a, to.a),
    )
}
