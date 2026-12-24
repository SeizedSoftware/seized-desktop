//! Every setting and every hotkey in one window.

mod state;
mod view;

use std::cell::RefCell;

use desktop_core::{hotkey::HotkeyStore, settings::SettingsStore};
use iced::{
    Element, Task, event, keyboard,
    widget::{operation, space},
};
use iced_layershell::{
    application,
    reexport::{Anchor, KeyboardInteractivity, Layer},
    settings::{LayerShellSettings, Settings as WindowSettings},
    to_layer_message,
};

use self::state::{Effect, Input, Settings};
use crate::theme;

#[derive(Debug, thiserror::Error)]
#[error("could not open the settings")]
pub struct SettingsError(#[from] iced_layershell::Error);

#[to_layer_message]
#[derive(Debug, Clone)]
enum Message {
    Input(Input),
}

/// Shows the settings until the user closes them. Changes go to `store` and
/// `hotkeys` right away.
pub fn open(
    store: Box<dyn SettingsStore>,
    hotkeys: Box<dyn HotkeyStore>,
) -> Result<(), SettingsError> {
    let settings = RefCell::new(Some(Settings::new(store, hotkeys)));
    application(
        // Only called once, so it is always there.
        move || (settings.take(), Task::none()),
        || String::from("seized-desktop-settings"),
        |settings: &mut Option<Settings>, message| {
            let (Message::Input(input), Some(settings)) = (message, settings) else {
                return Task::none();
            };
            match settings.update(input) {
                Effect::None => Task::none(),
                Effect::Type => Task::batch([
                    operation::focus(view::FOLDER),
                    operation::move_cursor_to_end(view::FOLDER),
                ]),
                Effect::Close => iced::exit(),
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
        event::listen_with(|event, _, _| match event {
            iced::Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) => {
                Some(Input::Key(key, modifiers))
            }
            _ => None,
        })
        .map(Message::Input)
    })
    .settings(WindowSettings {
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
        ..WindowSettings::default()
    })
    .run()?;
    Ok(())
}

fn draw(settings: &Option<Settings>) -> Element<'_, Message> {
    match settings {
        Some(settings) => view::view(settings).map(Message::Input),
        None => space().into(),
    }
}
