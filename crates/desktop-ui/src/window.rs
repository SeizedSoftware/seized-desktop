//! What every window that covers the screen has in common.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use iced::{Event, keyboard, widget::image};
use iced_layershell::{
    reexport::{Anchor, KeyboardInteractivity, Layer},
    settings::{LayerShellSettings, Settings},
};

use desktop_core::Frame;

use crate::theme;

/// Brings what threads found out to the window, which looks for it regularly.
pub struct Inbox<T>(Arc<Mutex<Vec<T>>>);

impl<T> Clone for Inbox<T> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

impl<T> Default for Inbox<T> {
    fn default() -> Self {
        Self(Arc::default())
    }
}

impl<T> Inbox<T> {
    pub fn put(&self, news: T) {
        self.lock().push(news);
    }

    pub fn take(&self) -> Vec<T> {
        std::mem::take(&mut *self.lock())
    }

    fn lock(&self) -> MutexGuard<'_, Vec<T>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

static SHOWN: Mutex<Option<Box<dyn FnOnce() + Send>>> = Mutex::new(None);

/// Runs `told` once, when the first window of this program is drawn.
pub fn when_shown(told: impl FnOnce() + Send + 'static) {
    *SHOWN.lock().unwrap_or_else(PoisonError::into_inner) = Some(Box::new(told));
}

/// The background of a window calls this each time it is drawn.
pub(crate) fn note_drawn() {
    let told = SHOWN.lock().unwrap_or_else(PoisonError::into_inner).take();
    if let Some(told) = told {
        told();
    }
}

pub fn handle(frame: &Frame) -> image::Handle {
    let size = frame.size();
    image::Handle::from_rgba(size.width, size.height, frame.pixels().to_vec())
}

pub fn settings() -> Settings {
    Settings {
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
    }
}

pub fn style() -> iced::theme::Style {
    iced::theme::Style {
        background_color: iced::Color::TRANSPARENT,
        text_color: theme::INK,
    }
}

/// The key that was pressed, if that is what happened.
pub fn key(event: Event) -> Option<(keyboard::Key, keyboard::Modifiers)> {
    match event {
        Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) => {
            Some((key, modifiers))
        }
        _ => None,
    }
}
