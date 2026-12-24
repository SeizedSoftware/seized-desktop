//! The clipboard history: a full-screen overlay to find something back.

mod state;
mod view;

use std::{
    cell::RefCell,
    sync::{Arc, Mutex, PoisonError},
};

use desktop_core::clip::{self, ClipContent};
use iced::{
    Element, Task, event, keyboard,
    widget::{image, operation},
};
use iced_layershell::{
    application,
    reexport::{Anchor, KeyboardInteractivity, Layer},
    settings::{LayerShellSettings, Settings},
    to_layer_message,
};

use self::state::{Effect, History, Input};
use crate::theme;

#[derive(Debug, thiserror::Error)]
#[error("could not open the clipboard history")]
pub struct HistoryError(#[from] iced_layershell::Error);

#[to_layer_message]
#[derive(Debug, Clone)]
enum Message {
    Input(Input),
}

/// What the window shows.
enum Screen {
    History(History),
    /// The history is off.
    Offer,
}

/// Shows the clips and waits. Returns the id of the one to copy again, or
/// `None`. Clips the user deletes are deleted right away.
pub fn open(history: Box<dyn clip::History>) -> Result<Option<u64>, HistoryError> {
    run(Some(history))
}

/// Explains the history and asks to turn it on. Returns whether to.
pub fn offer() -> Result<bool, HistoryError> {
    Ok(run(None)?.is_some())
}

fn run(history: Option<Box<dyn clip::History>>) -> Result<Option<u64>, HistoryError> {
    let clips = history.as_ref().map(|history| history.clips());
    let choice = Arc::new(Mutex::new(None));
    let chosen = Arc::clone(&choice);
    let history = RefCell::new(history);

    application(
        move || {
            let screen = clips
                .clone()
                .map_or(Screen::Offer, |clips| Screen::History(History::new(clips)));
            (screen, operation::focus(view::PROMPT))
        },
        || String::from("seized-desktop-history"),
        move |screen: &mut Screen, message| {
            let Message::Input(input) = message else {
                return Task::none();
            };
            let effect = match screen {
                Screen::History(state) => state.update(input),
                Screen::Offer => accept(&input),
            };
            match effect {
                Effect::Copy(id) => {
                    *chosen.lock().unwrap_or_else(PoisonError::into_inner) = Some(id);
                    return iced::exit();
                }
                Effect::Close => return iced::exit(),
                Effect::Delete(id) => {
                    if let Some(history) = history.borrow_mut().as_mut() {
                        history.delete(id);
                    }
                }
                Effect::None => {}
            }
            if let (Screen::History(state), Some(history)) = (screen, history.borrow().as_ref()) {
                load_picture(state, history.as_ref());
            }
            Task::none()
        },
        draw,
    )
    .theme(theme::theme())
    .style(|_, _| iced::theme::Style {
        background_color: iced::Color::TRANSPARENT,
        text_color: theme::INK,
    })
    .subscription(|_| {
        event::listen_with(|event, _, _| match event {
            iced::Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) => {
                Some(Message::Input(Input::Key(key, modifiers)))
            }
            _ => None,
        })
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

    let choice = *choice.lock().unwrap_or_else(PoisonError::into_inner);
    Ok(choice)
}

/// There is no search field here to turn Enter into a message.
fn accept(input: &Input) -> Effect {
    use keyboard::{Key, key::Named};
    match input {
        Input::Copy | Input::Key(Key::Named(Named::Enter), _) => Effect::Copy(0),
        Input::Close | Input::Key(Key::Named(Named::Escape), _) => Effect::Close,
        _ => Effect::None,
    }
}

fn load_picture(state: &mut History, history: &dyn clip::History) {
    let wanted = state
        .current()
        .filter(|clip| clip.content == ClipContent::Picture)
        .map(|clip| clip.id);
    let Some(id) = wanted else { return };
    if state
        .picture
        .as_ref()
        .is_some_and(|(shown, _)| *shown == id)
    {
        return;
    }
    state.picture = history.picture(id).map(|frame| {
        let size = frame.size();
        let pixels = frame.pixels().to_vec();
        (
            id,
            image::Handle::from_rgba(size.width, size.height, pixels),
        )
    });
}

fn draw(screen: &Screen) -> Element<'_, Message> {
    match screen {
        Screen::History(history) => view::view(history),
        Screen::Offer => view::offer(),
    }
    .map(Message::Input)
}
