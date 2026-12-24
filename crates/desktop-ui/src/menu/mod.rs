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
    start_at: Option<ToolId>,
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
                {
                    let mut menu = Menu::new(monitors.clone(), assigned.clone(), apps.clone());
                    if let Some(tool) = start_at {
                        menu.start_at(tool);
                    }
                    menu
                },
                operation::focus(view::PROMPT),
            )
        },
        || String::from("seized-desktop"),
        move |menu: &mut Menu, message| {
            let Message::Input(input) = message else {
                return Task::none();
            };
            if let Input::Tick(now) = &input {
                frame_gaps::note(*now);
            }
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
    .subscription(|menu: &Menu| {
        let keys = event::listen_with(|event, _, _| match event {
            iced::Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) => {
                Some(Input::Key(key, modifiers))
            }
            _ => None,
        });
        // Only tick while something moves: an open menu at rest draws nothing.
        let frames = if menu.is_moving() {
            time::every(FRAME).map(Input::Tick)
        } else {
            Subscription::none()
        };
        Subscription::batch([keys, frames]).map(Message::Input)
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

/// With `SEIZED_DESKTOP_FRAMES` set, prints how long each frame took to come, so a
/// stutter can be measured on a real screen.
mod frame_gaps {
    use std::{
        sync::{Mutex, OnceLock, PoisonError},
        time::Instant,
    };

    pub fn note(now: Instant) {
        static ON: OnceLock<bool> = OnceLock::new();
        static LAST: Mutex<Option<Instant>> = Mutex::new(None);
        if !*ON.get_or_init(|| std::env::var_os("SEIZED_DESKTOP_FRAMES").is_some()) {
            return;
        }
        let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(before) = last.replace(now) {
            let gap = now.saturating_duration_since(before);
            eprintln!("frame {:.1} ms", gap.as_secs_f64() * 1000.0);
        }
    }
}
