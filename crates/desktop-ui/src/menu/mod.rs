//! The toolbox: a full-screen overlay to find and start a tool.

mod state;
mod view;

use std::{
    cell::RefCell,
    sync::{Arc, Mutex, PoisonError},
};

use desktop_core::{Target, ToolId, desktop::Monitor, hotkey::HotkeyStore, search::App};
use iced::{Element, Subscription, Task, event, keyboard, time, widget::operation};
use iced_layershell::{
    application,
    reexport::{Anchor, KeyboardInteractivity, Layer},
    settings::{LayerShellSettings, Settings},
    to_layer_message,
};

use self::state::{Effect, FRAME, Input, Menu};
use crate::theme;

#[derive(Debug, thiserror::Error)]
#[error("could not open the menu")]
pub struct MenuError(#[from] iced_layershell::Error);

/// What the user chose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Picked {
    Tool(ToolId),
    /// By its id.
    App(String),
    /// The answer to a sum, to copy.
    Answer(String),
}

#[to_layer_message]
#[derive(Debug, Clone)]
enum Message {
    Input(Input),
}

/// Shows the toolbox on the active monitor and waits. Hotkeys the user changes
/// go to `hotkeys` right away.
///
/// Returns what the user picked, or `None` when they closed it. The
/// overlay is gone by then, so a capture does not show it.
pub fn open(
    monitors: Vec<Monitor>,
    hotkeys: Box<dyn HotkeyStore>,
    apps: Vec<App>,
) -> Result<Option<Picked>, MenuError> {
    let assigned: Vec<_> = Target::all()
        .filter_map(|target| Some((target, hotkeys.get(target)?)))
        .collect();
    let choice = Arc::new(Mutex::new(None));
    let chosen = Arc::clone(&choice);
    let hotkeys = RefCell::new(hotkeys);

    application(
        move || {
            (
                Menu::new(monitors.clone(), assigned.clone(), apps.clone()),
                operation::focus(view::PROMPT),
            )
        },
        || String::from("seized-desktop"),
        move |menu: &mut Menu, message| {
            let Message::Input(input) = message else {
                return Task::none();
            };
            let mut effect = menu.update(input);
            loop {
                effect = match effect {
                    Effect::None => return Task::none(),
                    Effect::Focus => return operation::focus(view::PROMPT),
                    Effect::Close => return iced::exit(),
                    Effect::Pick(picked) => {
                        *chosen.lock().unwrap_or_else(PoisonError::into_inner) = Some(picked);
                        return iced::exit();
                    }
                    Effect::Assign(target, hotkey) => {
                        let result = hotkeys.borrow_mut().set(target, &hotkey);
                        menu.update(Input::Stored(target, result.map(|()| Some(hotkey))))
                    }
                    Effect::Clear(target) => {
                        let result = hotkeys.borrow_mut().clear(target);
                        menu.update(Input::Stored(target, result.map(|()| None)))
                    }
                };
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
            time::every(FRAME).map(Input::Tick),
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
            // Cover panels and docks instead of making room for them.
            exclusive_zone: -1,
            keyboard_interactivity: KeyboardInteractivity::Exclusive,
            ..LayerShellSettings::default()
        },
        ..Settings::default()
    })
    .run()?;

    let choice = choice.lock().unwrap_or_else(PoisonError::into_inner).take();
    Ok(choice)
}

fn draw(menu: &Menu) -> Element<'_, Message> {
    view::view(menu).map(Message::Input)
}
