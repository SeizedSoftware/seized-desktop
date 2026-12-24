//! A timer that has ended. It stays until the user answers, and leaves the
//! keyboard alone, so a word being typed cannot stop it by accident.

use std::sync::{Arc, Mutex, PoisonError};

use iced::{
    Alignment::Center,
    Element,
    Length::Fill,
    Task,
    widget::{button, column, container, row, space, text, text::Wrapping},
};
use iced_layershell::{
    application,
    reexport::{Anchor, KeyboardInteractivity, Layer},
    settings::{LayerShellSettings, Settings},
    to_layer_message,
};

use super::TimerError;
use crate::theme::{self, BOLD, INK, MUTED, size, styles};

const SIZE: (u32, u32) = (620, 92);
const FROM_TOP: i32 = 72;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Stop,
    /// Ring again a little later.
    Later,
}

#[to_layer_message]
#[derive(Debug, Clone)]
enum Message {
    Answer(Answer),
}

/// Waits for the user to answer. `later` is the label of that button.
pub fn ring(title: &str, detail: &str, later: &str) -> Result<Answer, TimerError> {
    let answer = Arc::new(Mutex::new(Answer::Stop));
    let given = Arc::clone(&answer);
    let labels = [title, detail, later].map(str::to_owned);
    application(
        move || labels.clone(),
        || String::from("seized-desktop-timer"),
        move |_: &mut [String; 3], message| {
            let Message::Answer(answer) = message else {
                return Task::none();
            };
            *given.lock().unwrap_or_else(PoisonError::into_inner) = answer;
            iced::exit()
        },
        draw,
    )
    .theme(theme::theme())
    .style(|_, _| iced::theme::Style {
        background_color: iced::Color::TRANSPARENT,
        text_color: INK,
    })
    .settings(Settings {
        id: Some("software.seized.desktop".to_owned()),
        fonts: theme::fonts(),
        default_font: theme::FONT,
        antialiasing: true,
        layer_settings: LayerShellSettings {
            size: Some(SIZE),
            anchor: Anchor::Top,
            layer: Layer::Overlay,
            exclusive_zone: -1,
            // Top, right, bottom, left.
            margin: (FROM_TOP, 0, 0, 0),
            keyboard_interactivity: KeyboardInteractivity::None,
            ..LayerShellSettings::default()
        },
        ..Settings::default()
    })
    .run()?;
    let answer = *answer.lock().unwrap_or_else(PoisonError::into_inner);
    Ok(answer)
}

fn draw([title, detail, later]: &[String; 3]) -> Element<'_, Message> {
    let dot = container(space())
        .width(10)
        .height(10)
        .style(styles::signal_dot);
    let lines = column![
        text(title)
            .font(BOLD)
            .size(size::ITEM)
            .wrapping(Wrapping::None),
        text(detail).size(size::SMALL).color(MUTED),
    ]
    .spacing(4);
    let content = row![
        dot,
        container(lines).clip(true).width(Fill),
        button(text(later).size(size::SMALL))
            .on_press(Message::Answer(Answer::Later))
            .padding([9, 14])
            .style(styles::key),
        button(text("Stop").font(BOLD))
            .on_press(Message::Answer(Answer::Stop))
            .padding([8, 22])
            .style(styles::run_button),
    ];
    container(content.spacing(16).align_y(Center))
        .padding([0, 20])
        .center_y(Fill)
        .width(Fill)
        .style(styles::panel)
        .into()
}
