use std::time::Instant;

use iced::{
    Center, Element,
    Length::Fill,
    Padding, Theme,
    widget::{canvas, column, container, image, row, space, stack, text},
};

use super::state::Locked;
use crate::{
    theme::{BOLD, INK, MUTED, PANEL, PENDING, ROUNDER, faded, signal, size},
    widgets::{motion::Floor, panel::hint},
};

/// How many dots fit on the line.
const DOTS: usize = 24;

pub fn view<Message: 'static>(locked: &Locked) -> Element<'_, Message> {
    let picture: Element<_> = match &locked.picture {
        Some(picture) => image(picture.clone())
            .width(Fill)
            .height(Fill)
            .content_fit(iced::ContentFit::Cover)
            .into(),
        None => space().into(),
    };
    let shade = container(canvas(Floor).width(Fill).height(Fill))
        .style(|_: &Theme| container::background(faded(PANEL, 0.62)));
    stack![
        container(picture)
            .width(Fill)
            .height(Fill)
            .style(|_: &Theme| container::background(PANEL)),
        shade,
        column![
            space::vertical().height(iced::Length::FillPortion(3)),
            clock(locked),
            space::vertical().height(iced::Length::FillPortion(2)),
            login(locked),
            space::vertical().height(iced::Length::FillPortion(2)),
            row![hint("Enter", "unlock"), hint("Esc", "start over")].spacing(28),
        ]
        .align_x(Center)
        .width(Fill)
        .height(Fill)
        .padding(Padding::from(36)),
    ]
    .into()
}

fn clock<Message: 'static>(locked: &Locked) -> Element<'_, Message> {
    let clock = &locked.clock;
    let large = |words: &'_ str| text(words.to_owned()).font(BOLD).size(168).line_height(1.0);
    column![
        row![
            large(&clock.hour),
            large(":").color(signal()),
            large(&clock.minute),
        ],
        text(clock.long_date.clone())
            .size(size::ITEM)
            .color(faded(INK, 0.8)),
    ]
    .spacing(14)
    .align_x(Center)
    .into()
}

fn login<Message: 'static>(locked: &Locked) -> Element<'_, Message> {
    let count = locked.typed.chars().count();
    let line: Element<_> = if locked.is_checking {
        text("Checking…").size(size::BODY).color(MUTED).into()
    } else if count == 0 {
        text("Password").size(size::BODY).color(MUTED).into()
    } else {
        let dot = |_| {
            container(space())
                .width(9)
                .height(9)
                .style(|_: &Theme| container::background(INK).border(iced::border::rounded(5)))
                .into()
        };
        row((0..count.min(DOTS)).map(dot)).spacing(7).into()
    };
    let is_wrong = locked.is_moving();
    let field = container(line)
        .center_x(460)
        .center_y(58)
        .style(move |_: &Theme| container::Style {
            border: iced::border::rounded(ROUNDER)
                .width(1.5)
                .color(if is_wrong || count > 0 {
                    signal()
                } else {
                    faded(INK, 0.3)
                }),
            ..container::background(faded(PANEL, 0.82))
        });
    let shift = locked.shake(Instant::now());
    // Room on both sides, so moving the field moves nothing else.
    let field = container(field).padding(Padding {
        left: 16.0 + shift,
        right: 16.0 - shift,
        ..Padding::ZERO
    });
    let (words, color) = match &locked.said {
        Some(words) => (words.as_str(), signal()),
        None if locked.caps_lock => ("Caps Lock is on", PENDING),
        None => ("", MUTED),
    };
    column![
        text(locked.name.clone()).size(size::TITLE).font(BOLD),
        field,
        container(text(words.to_owned()).size(size::BODY).color(color)).height(24),
    ]
    .spacing(18)
    .align_x(Center)
    .into()
}
