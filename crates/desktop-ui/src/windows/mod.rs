//! A window to choose one of the open windows, shown as pictures, for a
//! screenshot of that window alone.

mod state;
mod view;

use std::sync::{Arc, Mutex, PoisonError};

use desktop_core::Frame;
use iced::{Element, Subscription, Task, event, time};
use iced_layershell::{application, to_layer_message};

pub use self::state::Shown;
use self::state::{Chooser, Effect, FRAME, Input};
use crate::{theme, window};

#[derive(Debug, thiserror::Error)]
#[error("could not open the window to choose a window")]
pub struct WindowsError(#[from] iced_layershell::Error);

#[to_layer_message]
#[derive(Debug, Clone)]
enum Message {
    Input(Input),
}

/// One open window and its picture.
pub struct Offered {
    pub title: String,
    pub app: String,
    pub picture: Frame,
}

/// Waits until the user chose a window. `None` when they closed the chooser.
pub fn choose(offered: &[Offered]) -> Result<Option<usize>, WindowsError> {
    let shown: Vec<Shown> = offered.iter().map(Shown::new).collect();
    let choice = Arc::new(Mutex::new(None));
    let chosen = Arc::clone(&choice);
    application(
        move || (Chooser::new(shown.clone()), Task::none()),
        || String::from("seized-desktop-windows"),
        move |chooser: &mut Chooser, message| {
            let Message::Input(input) = message else {
                return Task::none();
            };
            match chooser.update(input) {
                Effect::None => Task::none(),
                Effect::Close => iced::exit(),
                Effect::Pick(index) => {
                    *chosen.lock().unwrap_or_else(PoisonError::into_inner) = Some(index);
                    iced::exit()
                }
            }
        },
        draw,
    )
    .theme(theme::theme())
    .style(|_, _| window::style())
    .subscription(|chooser: &Chooser| {
        let keys = event::listen_with(|event, _, _| {
            let (key, _) = window::key(event)?;
            Some(Message::Input(Input::Key(key)))
        });
        let frames = if chooser.is_moving() {
            time::every(FRAME).map(|now| Message::Input(Input::Tick(now)))
        } else {
            Subscription::none()
        };
        Subscription::batch([keys, frames])
    })
    .settings(window::settings())
    .run()?;
    let index = *choice.lock().unwrap_or_else(PoisonError::into_inner);
    Ok(index)
}

fn draw(chooser: &Chooser) -> Element<'_, Message> {
    view::view(chooser).map(Message::Input)
}
