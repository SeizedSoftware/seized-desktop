//! A window to choose files, for the tools that work on them.

mod state;
mod view;

use std::{
    path::PathBuf,
    sync::{Arc, Mutex, PoisonError},
};

use desktop_core::files::Files;
use iced::{Element, Task, event, widget::operation};
use iced_layershell::{application, to_layer_message};

pub use self::state::Question;
use self::state::{Effect, Input, Picker};
use crate::{theme, window};

#[derive(Debug, thiserror::Error)]
#[error("could not open the window to choose a file")]
pub struct PickerError(#[from] iced_layershell::Error);

#[to_layer_message]
#[derive(Debug, Clone)]
enum Message {
    Input(Input),
}

/// Waits until the user chose. Empty when they closed the window.
pub fn choose(files: Arc<dyn Files>, question: Question) -> Result<Vec<PathBuf>, PickerError> {
    let choice = Arc::new(Mutex::new(Vec::new()));
    let chosen = Arc::clone(&choice);
    application(
        move || {
            let picker = Picker::new(Arc::clone(&files), question.clone());
            (picker, operation::focus(view::PROMPT))
        },
        || String::from("seized-desktop-picker"),
        move |picker: &mut Picker, message| {
            let Message::Input(input) = message else {
                return Task::none();
            };
            // After a click, typing goes to the search again.
            let refocus = !matches!(input, Input::Search(_));
            match picker.update(input) {
                Effect::None if refocus => operation::focus(view::PROMPT),
                Effect::None => Task::none(),
                Effect::Close => iced::exit(),
                Effect::Finish(files) => {
                    *chosen.lock().unwrap_or_else(PoisonError::into_inner) = files;
                    iced::exit()
                }
            }
        },
        draw,
    )
    .theme(theme::theme())
    .style(|_, _| window::style())
    .subscription(|_| {
        event::listen_with(|event, _, _| {
            let (key, modifiers) = window::key(event)?;
            Some(Message::Input(Input::Key(key, modifiers)))
        })
    })
    .settings(window::settings())
    .run()?;
    let files = std::mem::take(&mut *choice.lock().unwrap_or_else(PoisonError::into_inner));
    Ok(files)
}

fn draw(picker: &Picker) -> Element<'_, Message> {
    view::view(picker).map(Message::Input)
}
