//! Picks the colour of one pixel of the frozen screen.

mod format;
mod loupe;
mod state;

use std::sync::{Arc, Mutex, PoisonError};

use iced::{
    Element,
    Length::Fill,
    Task, event, keyboard,
    widget::{canvas, space},
    window,
};
use iced_layershell::{
    daemon,
    reexport::{Anchor, KeyboardInteractivity, Layer, NewLayerShellSettings, OutputOption},
    settings::{LayerShellSettings, Settings, StartMode},
    to_layer_message,
};

use self::{
    loupe::Loupe,
    state::{Effect, Eyedropper, Input},
};
use crate::theme;

pub use state::Still;

#[derive(Debug, thiserror::Error)]
#[error("could not open the color picker")]
pub struct EyedropperError(#[from] iced_layershell::Error);

#[to_layer_message(multi)]
#[derive(Debug, Clone)]
enum Message {
    Input(Input),
}

struct Windows {
    eyedropper: Eyedropper,
    stills: Arc<Vec<Still>>,
    /// One for each still.
    ids: Vec<window::Id>,
}

/// Waits for the user to pick a pixel. Returns its colour, written the way they
/// chose, or `None` when they cancel. The monitors must show `stills`.
pub fn pick(stills: Vec<Still>) -> Result<Option<String>, EyedropperError> {
    let stills = Arc::new(stills);
    let choice = Arc::new(Mutex::new(None));
    let chosen = Arc::clone(&choice);

    daemon(
        move || {
            let ids: Vec<_> = stills.iter().map(|_| window::Id::unique()).collect();
            let open = stills.iter().zip(&ids).map(|(still, id)| {
                Task::done(Message::NewLayerShell {
                    settings: cover(&still.monitor.name),
                    id: *id,
                })
            });
            let open = Task::batch(open);
            let windows = Windows {
                eyedropper: Eyedropper::default(),
                stills: Arc::clone(&stills),
                ids,
            };
            (windows, open)
        },
        || String::from("seized-desktop-eyedropper"),
        move |windows: &mut Windows, message| {
            let Message::Input(input) = message else {
                return Task::none();
            };
            match windows.eyedropper.update(input, &windows.stills) {
                Effect::None => Task::none(),
                Effect::Cancel => iced::exit(),
                Effect::Pick(color) => {
                    *chosen.lock().unwrap_or_else(PoisonError::into_inner) = Some(color);
                    iced::exit()
                }
            }
        },
        draw,
    )
    .theme(|_: &Windows, _| Some(theme::theme()))
    .style(|_, _| iced::theme::Style {
        // The frozen screen shows through.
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
        antialiasing: true,
        layer_settings: LayerShellSettings {
            start_mode: StartMode::Background,
            ..LayerShellSettings::default()
        },
        ..Settings::default()
    })
    .run()?;

    let choice = choice.lock().unwrap_or_else(PoisonError::into_inner).take();
    Ok(choice)
}

fn cover(monitor: &str) -> NewLayerShellSettings {
    NewLayerShellSettings {
        size: None,
        layer: Layer::Overlay,
        anchor: Anchor::all(),
        exclusive_zone: Some(-1),
        margin: None,
        keyboard_interactivity: KeyboardInteractivity::Exclusive,
        output_option: OutputOption::OutputName(monitor.to_owned()),
        events_transparent: false,
        namespace: None,
    }
}

fn draw(windows: &Windows, window: window::Id) -> Element<'_, Message> {
    let Some(index) = windows.ids.iter().position(|id| *id == window) else {
        return space().into();
    };
    let loupe = canvas(Loupe {
        eyedropper: &windows.eyedropper,
        stills: &windows.stills,
        index,
    });
    Element::from(loupe.width(Fill).height(Fill)).map(Message::Input)
}
