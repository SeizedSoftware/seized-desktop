//! A window to find an emoji or a symbol by its name and copy it.

mod state;
mod view;

use std::sync::{Arc, Mutex, PoisonError};

use desktop_core::emoji::Glyph;
use iced::{Element, Task, event, widget::operation};
use iced_layershell::{application, to_layer_message};

use self::state::{Effect, Input, Picker};
use crate::{theme, window};

#[derive(Debug, thiserror::Error)]
#[error("could not open the emoji window")]
pub struct EmojiError(#[from] iced_layershell::Error);

#[to_layer_message]
#[derive(Debug, Clone)]
enum Message {
    Input(Input),
}

/// Waits until the user picked a glyph. `recent` are the glyphs they used
/// last, most recent first. `None` when they closed the window.
pub fn pick(recent: Vec<&'static Glyph>) -> Result<Option<&'static Glyph>, EmojiError> {
    let choice = Arc::new(Mutex::new(None));
    let chosen = Arc::clone(&choice);
    application(
        move || (Picker::new(recent.clone()), operation::focus(view::PROMPT)),
        || String::from("seized-desktop-emoji"),
        move |picker: &mut Picker, message| {
            let Message::Input(input) = message else {
                return Task::none();
            };
            match picker.update(input) {
                Effect::None => Task::none(),
                Effect::Focus => operation::focus(view::PROMPT),
                Effect::Close => iced::exit(),
                Effect::Pick(glyph) => {
                    *chosen.lock().unwrap_or_else(PoisonError::into_inner) = Some(glyph);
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
    let glyph = *choice.lock().unwrap_or_else(PoisonError::into_inner);
    Ok(glyph)
}

fn draw(picker: &Picker) -> Element<'_, Message> {
    view::view(picker).map(Message::Input)
}
