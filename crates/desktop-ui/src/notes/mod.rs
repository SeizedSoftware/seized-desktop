//! Quick notes: opens on an empty one, ready to type.

mod state;
mod view;

use std::{
    cell::RefCell,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use desktop_core::note::{Note, NoteKind, NoteStore};
use iced::{Element, Subscription, Task, event, keyboard, time, widget::operation};
use iced_layershell::{
    application,
    reexport::{Anchor, KeyboardInteractivity, Layer},
    settings::{LayerShellSettings, Settings},
    to_layer_message,
};

use self::state::{Effect, Input, Notes};
use crate::theme;

#[derive(Debug, thiserror::Error)]
#[error("could not open the notes")]
pub struct NotesError(#[from] iced_layershell::Error);

/// What the user wants with a text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Taken {
    Pin(String),
    Copy(String),
}

#[to_layer_message]
#[derive(Debug, Clone)]
enum Message {
    Input(Input),
}

/// Shows the notes and waits. Changes go to `store` right away. Returns the
/// text the user wants to pin or copy.
pub fn open(kind: NoteKind, store: Box<dyn NoteStore>) -> Result<Option<Taken>, NotesError> {
    let store = RefCell::new(Some(store));
    let taken = Arc::new(Mutex::new(None));
    let takes = Arc::clone(&taken);

    application(
        move || {
            // Only called once.
            let store = store.take().unwrap_or_else(|| Box::new(Nowhere));
            let field = match kind {
                NoteKind::Note => view::EDITOR,
                NoteKind::Snippet => view::PROMPT,
            };
            (Notes::new(kind, store), operation::focus(field))
        },
        || String::from("seized-desktop-notes"),
        move |notes: &mut Notes, message| {
            let Message::Input(input) = message else {
                return Task::none();
            };
            let take = |text| {
                *takes.lock().unwrap_or_else(PoisonError::into_inner) = Some(text);
                iced::exit()
            };
            match notes.update(input) {
                Effect::None => Task::none(),
                Effect::Write => operation::focus(view::EDITOR),
                Effect::Search => operation::focus(view::PROMPT),
                Effect::Close => iced::exit(),
                Effect::Pin(text) => take(Taken::Pin(text)),
                Effect::Copy(text) => take(Taken::Copy(text)),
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
                iced::Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) => {
                    Some(Input::Key(key, modifiers))
                }
                _ => None,
            }),
            time::every(Duration::from_millis(700)).map(|_| Input::Tick),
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

    let taken = taken.lock().unwrap_or_else(PoisonError::into_inner).take();
    Ok(taken)
}

fn draw(notes: &Notes) -> Element<'_, Message> {
    view::view(notes).map(Message::Input)
}

/// Says that nothing is saved, instead of losing it silently.
struct Nowhere;

impl NoteStore for Nowhere {
    fn notes(&self) -> Vec<Note> {
        Vec::new()
    }

    fn save(&mut self, _: Option<&str>, _: &str) -> Result<String, String> {
        Err("There is no place to save notes".to_owned())
    }

    fn delete(&mut self, _: &str) -> Result<(), String> {
        Ok(())
    }

    fn restore(&mut self, _: &str) -> Result<(), String> {
        Ok(())
    }
}
