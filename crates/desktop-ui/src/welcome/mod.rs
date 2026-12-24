//! The first thing a new user sees: what works on this computer, what each
//! missing piece adds, and a hotkey to open Seized Desktop.

mod state;
mod view;

use std::sync::{Arc, Mutex, PoisonError};

use iced::{Element, Task, event};
use iced_layershell::{application, to_layer_message};

use crate::{theme, window};

pub use state::{Check, Choice, Effect, Input, Welcome};

#[derive(Debug, thiserror::Error)]
#[error("could not open the welcome screen")]
pub struct WelcomeError(#[from] iced_layershell::Error);

#[to_layer_message]
#[derive(Debug, Clone)]
enum Message {
    Input(Input),
}

/// Shows the checks and waits. Returns what the user chose.
pub fn open(welcome: Welcome) -> Result<Choice, WelcomeError> {
    let chosen = Arc::new(Mutex::new(Choice::Close));
    let chooses = Arc::clone(&chosen);
    let start = Mutex::new(Some(welcome));
    application(
        move || {
            let welcome = start.lock().unwrap_or_else(PoisonError::into_inner).take();
            (welcome.unwrap_or_default(), Task::none())
        },
        || String::from("seized-desktop-welcome"),
        move |welcome: &mut Welcome, message| {
            let Message::Input(input) = message else {
                return Task::none();
            };
            match welcome.update(input) {
                Effect::None => Task::none(),
                Effect::Done(choice) => {
                    *chooses.lock().unwrap_or_else(PoisonError::into_inner) = choice;
                    iced::exit()
                }
            }
        },
        draw,
    )
    .theme(theme::theme())
    .style(|_, _| window::style())
    .subscription(|_| {
        event::listen_with(|event, _, _| window::key(event).map(|(key, _)| Input::Key(key)))
            .map(Message::Input)
    })
    .settings(window::settings())
    .run()?;
    let chosen = chosen
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    Ok(chosen)
}

fn draw(welcome: &Welcome) -> Element<'_, Message> {
    view::view(welcome).map(Message::Input)
}
