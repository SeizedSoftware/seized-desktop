//! New notices, in a corner of the screen.

use desktop_core::desk::{DEFAULT_ACTION, Urgency};
use iced::{
    Alignment::Center,
    Element,
    Length::{Fill, Fixed},
    Theme,
    widget::{button, column, container, mouse_area, row, space, text, text::Wrapping},
};

use super::{cut, glyph_button, plate, quiet};
use crate::{
    shell::{
        icons::Glyph,
        state::{Input, Kept, Shell, TOAST_SIZE},
    },
    theme::{BOLD, INK, MUTED, faded, signal, size},
};

pub fn toasts(shell: &Shell) -> Element<'_, Input> {
    let all = shell.toasts().map(|kept| {
        container(notice(kept, 42))
            .height(Fixed(TOAST_SIZE.1 as f32))
            .padding(iced::Padding::ZERO.bottom(10))
            .into()
    });
    mouse_area(column(all).width(Fill))
        .on_enter(Input::OnToasts(true))
        .on_exit(Input::OnToasts(false))
        .into()
}

/// One notice. `letters` fit on a line of it.
pub fn notice(kept: &Kept, letters: usize) -> Element<'_, Input> {
    let notice = &kept.notice;
    let id = notice.id;
    let is_critical = notice.urgency == Urgency::Critical;
    let bar = container(space())
        .width(3)
        .height(Fill)
        .style(move |_: &Theme| {
            let light = if is_critical { 1.0 } else { 0.55 };
            container::background(faded(signal(), light))
        });
    let answers = notice.actions.iter();
    let answers = answers.filter(|(key, _)| key != DEFAULT_ACTION).take(3);
    let answers: Vec<Element<_>> = answers
        .map(|(key, words)| {
            button(text(cut(words, 14)).size(size::SMALL))
                .on_press(Input::Answer(id, key.clone()))
                .padding([3, 10])
                .style(quiet(true))
                .into()
        })
        .collect();
    let has_answers = !answers.is_empty();
    // Two lines, or one above the answers.
    let most = letters * if has_answers { 1 } else { 2 };
    let body = notice.body.replace('\n', " ");
    let words = column![
        row![
            text(cut(&notice.title, letters - 10))
                .font(BOLD)
                .size(size::BODY)
                .wrapping(Wrapping::None),
            text(cut(&notice.app, 10)).size(11).color(MUTED),
        ]
        .spacing(10)
        .align_y(Center),
        (!body.is_empty()).then(|| {
            text(cut(&body, most))
                .size(size::SMALL)
                .line_height(1.35)
                .color(faded(INK, 0.78))
        }),
        has_answers.then(|| row(answers).spacing(6)),
    ]
    .spacing(5)
    .width(Fill);
    let content = button(
        row![
            kept.picture.view(34.0),
            container(words).clip(true).width(Fill)
        ]
        .spacing(14)
        .align_y(Center)
        .height(Fill),
    )
    .on_press(Input::Notice(id))
    .padding([0, 14])
    .width(Fill)
    .height(Fill)
    .style(quiet(false));
    let close = container(glyph_button(Glyph::Close, Input::Dismiss(id), false)).padding(4);
    container(row![bar, content, close])
        .width(Fill)
        .height(Fill)
        .style(plate)
        .into()
}
