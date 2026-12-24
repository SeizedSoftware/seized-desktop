//! Timers: a window to start and stop them, and what shows when one ends.

mod ring;
mod state;
mod view;

use std::{
    rc::Rc,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use desktop_core::timer::{Timer, TimerStore};
use iced::{Element, Subscription, Task, event, keyboard, time, widget::operation};
use iced_layershell::{
    application,
    reexport::{Anchor, KeyboardInteractivity, Layer},
    settings::{LayerShellSettings, Settings},
    to_layer_message,
};

use self::state::{Effect, Input, Timers};
use crate::theme;

pub use ring::{Answer, ring};

#[derive(Debug, thiserror::Error)]
#[error("could not open the timers")]
pub struct TimerError(#[from] iced_layershell::Error);

#[to_layer_message]
#[derive(Debug, Clone)]
enum Message {
    Input(Input),
}

/// Shows the timers and waits. Returns the one the user started, if any.
pub fn open(store: Rc<dyn TimerStore>) -> Result<Option<Timer>, TimerError> {
    let started = Arc::new(Mutex::new(None));
    let starts = Arc::clone(&started);

    application(
        move || {
            (
                Timers::new(Rc::clone(&store)),
                operation::focus(view::PROMPT),
            )
        },
        || String::from("seized-desktop-timers"),
        move |timers: &mut Timers, message| {
            let Message::Input(input) = message else {
                return Task::none();
            };
            match timers.update(input) {
                Effect::None => Task::none(),
                Effect::Close => iced::exit(),
                Effect::Started(timer) => {
                    *starts.lock().unwrap_or_else(PoisonError::into_inner) = Some(timer);
                    iced::exit()
                }
            }
        },
        draw,
    )
    .theme(theme::theme())
    .style(|_, _| iced::theme::Style {
        background_color: iced::Color::TRANSPARENT,
        text_color: theme::INK,
    })
    .subscription(|_| {
        Subscription::batch([
            event::listen_with(|event, _, _| match event {
                iced::Event::Keyboard(keyboard::Event::KeyPressed { key, .. }) => {
                    Some(Input::Key(key))
                }
                _ => None,
            }),
            time::every(Duration::from_millis(200)).map(|_| Input::Tick),
        ])
        .map(Message::Input)
    })
    .settings(Settings {
        id: Some("software.seized.desktop".to_owned()),
        fonts: theme::fonts(),
        default_font: theme::FONT,
        default_text_size: theme::size::BODY.into(),
        antialiasing: true,
        layer_settings: LayerShellSettings {
            anchor: Anchor::all(),
            layer: Layer::Overlay,
            exclusive_zone: -1,
            keyboard_interactivity: KeyboardInteractivity::Exclusive,
            ..LayerShellSettings::default()
        },
        ..Settings::default()
    })
    .run()?;

    let started = started
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take();
    Ok(started)
}

fn draw(timers: &Timers) -> Element<'_, Message> {
    view::view(timers).map(Message::Input)
}
