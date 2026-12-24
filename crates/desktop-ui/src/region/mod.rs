//! Lets the user select part of the screen: drag a box, adjust it, and choose
//! what happens next.
//!
//! The windows here are see-through. The caller freezes the screen under them
//! first, so that the user does not have to wait for a window to open. A
//! selection stays on the monitor it was started on.

mod bar;
mod overlay;
mod picker;
mod purpose;

use std::sync::{Arc, Mutex, PoisonError};

use desktop_core::{Area, desktop::Monitor};
use iced::{
    Element,
    Length::Fill,
    Point, Size, Task, Vector, event,
    keyboard::{self, Key, Modifiers, key::Named},
    widget::{canvas, space},
    window,
};
use iced_layershell::{
    daemon,
    reexport::{Anchor, KeyboardInteractivity, Layer, NewLayerShellSettings, OutputOption},
    settings::{LayerShellSettings, Settings, StartMode},
    to_layer_message,
};

pub use self::purpose::{Next, Purpose, Recorder};
use self::{overlay::Overlay, picker::Picker};
use crate::theme;

#[derive(Debug, thiserror::Error)]
#[error("could not open the region selector")]
pub struct RegionError(#[from] iced_layershell::Error);

/// What the user selected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Selection {
    /// The position in the list of monitors.
    pub monitor: usize,
    /// The part of that monitor, in its own pixels.
    pub area: Area,
    pub next: Next,
    /// As it was given, with what the user turned on or off.
    pub purpose: Purpose,
}

#[derive(Debug, Clone)]
enum Input {
    /// On which monitor, and where.
    Press(usize, Point),
    Drag(Point),
    Release,
    /// An arrow key: how far, and whether it resizes instead of moves.
    Nudge(Vector, bool),
    Key(Key, Modifiers),
    Next(Next),
    Cancel,
}

#[to_layer_message(multi)]
#[derive(Debug, Clone)]
enum Message {
    Input(Input),
}

struct Selector {
    /// Every covered monitor, in the order they were given.
    covers: Vec<Cover>,
    picker: Picker,
    purpose: Purpose,
}

/// One covered monitor.
#[derive(Clone)]
struct Cover {
    window: window::Id,
    monitor: Monitor,
}

/// Covers the monitors and waits. Returns `None` when the user cancels.
///
/// `last` is what to start with: the position of a monitor, and a part of it.
pub fn select(
    monitors: &[Monitor],
    purpose: Purpose,
    last: Option<(usize, Area)>,
) -> Result<Option<Selection>, RegionError> {
    let covers: Vec<_> = monitors
        .iter()
        .map(|monitor| Cover {
            window: window::Id::unique(),
            monitor: monitor.clone(),
        })
        .collect();
    let selection = Arc::new(Mutex::new(None));
    let selected = Arc::clone(&selection);

    daemon(
        move || {
            let open = covers.iter().map(|cover| {
                Task::done(Message::NewLayerShell {
                    settings: cover_settings(&cover.monitor),
                    id: cover.window,
                })
            });
            let open = Task::batch(open);
            let screens = covers.iter().map(|cover| {
                let area = cover.monitor.area;
                Size::new(area.width as f32, area.height as f32)
            });
            let mut picker = Picker::new(screens.collect());
            if let Some((monitor, area)) = last
                && let Some(cover) = covers.get(monitor)
            {
                picker.recall(monitor, picker::from_pixels(area, &cover.monitor));
            }
            let selector = Selector {
                picker,
                covers: covers.clone(),
                purpose,
            };
            (selector, open)
        },
        || String::from("seized-desktop-region"),
        move |selector: &mut Selector, message| {
            let Message::Input(input) = message else {
                return Task::none();
            };
            // A key stands for a button.
            let input = match input {
                Input::Key(key, modifiers) => match selector.purpose.choice(&key, modifiers) {
                    Some(choice) => choice.next.map_or(Input::Cancel, Input::Next),
                    None => return Task::none(),
                },
                input => input,
            };
            let picker = &mut selector.picker;
            match input {
                Input::Press(monitor, at) => picker.press(monitor, at),
                Input::Drag(to) => picker.follow(to),
                Input::Release => picker.release(),
                Input::Nudge(by, resizes) => picker.nudge(by, resizes),
                Input::Next(next) => {
                    if let Some(purpose) = selector.purpose.toggled(next) {
                        selector.purpose = purpose;
                        return Task::none();
                    }
                    // Nothing to continue with before there is a box.
                    if let Some(selection) = selector.selection(next) {
                        *selected.lock().unwrap_or_else(PoisonError::into_inner) = Some(selection);
                        return iced::exit();
                    }
                }
                Input::Cancel => return iced::exit(),
                Input::Key(..) => {}
            }
            Task::none()
        },
        draw,
    )
    .theme(|_: &Selector, _| Some(theme::theme()))
    .style(|_, _| iced::theme::Style {
        // The frozen screen shows through.
        background_color: iced::Color::TRANSPARENT,
        text_color: theme::INK,
    })
    .subscription(|_| event::listen_with(|event, _, _| key_press(&event).map(Message::Input)))
    .settings(Settings {
        id: Some("software.seized.desktop".to_owned()),
        fonts: theme::fonts(),
        default_font: theme::FONT,
        antialiasing: true,
        layer_settings: LayerShellSettings {
            // Open nothing by itself: the covers are opened one per monitor.
            start_mode: StartMode::Background,
            ..LayerShellSettings::default()
        },
        ..Settings::default()
    })
    .run()?;

    let selection = *selection.lock().unwrap_or_else(PoisonError::into_inner);
    Ok(selection)
}

fn cover_settings(monitor: &Monitor) -> NewLayerShellSettings {
    NewLayerShellSettings {
        size: None,
        layer: Layer::Overlay,
        anchor: Anchor::all(),
        exclusive_zone: Some(-1),
        margin: None,
        keyboard_interactivity: KeyboardInteractivity::Exclusive,
        output_option: OutputOption::OutputName(monitor.name.clone()),
        events_transparent: false,
        namespace: None,
    }
}

impl Selector {
    fn selection(&self, next: Next) -> Option<Selection> {
        if self.picker.is_dragging() {
            return None;
        }
        let selected = self.picker.selected()?;
        let cover = self.covers.get(selected.monitor)?;
        Some(Selection {
            monitor: selected.monitor,
            area: picker::to_pixels(selected.area, &cover.monitor),
            next,
            purpose: self.purpose,
        })
    }
}

fn draw(selector: &Selector, window: window::Id) -> Element<'_, Message> {
    let found = selector
        .covers
        .iter()
        .enumerate()
        .find(|(_, cover)| cover.window == window);
    let Some((index, cover)) = found else {
        return space().into();
    };
    let overlay = canvas(Overlay {
        picker: &selector.picker,
        index,
        monitor: &cover.monitor,
        purpose: selector.purpose,
    });
    Element::from(overlay.width(Fill).height(Fill)).map(Message::Input)
}

/// Keys go to one of the windows, whichever monitor the box is on.
fn key_press(event: &iced::Event) -> Option<Input> {
    let iced::Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) = event else {
        return None;
    };
    let step = if modifiers.control() { 10.0 } else { 1.0 };
    let nudge = |x: f32, y: f32| Input::Nudge(Vector::new(x, y) * step, modifiers.shift());
    Some(match key.as_ref() {
        Key::Named(Named::ArrowLeft) => nudge(-1.0, 0.0),
        Key::Named(Named::ArrowRight) => nudge(1.0, 0.0),
        Key::Named(Named::ArrowUp) => nudge(0.0, -1.0),
        Key::Named(Named::ArrowDown) => nudge(0.0, 1.0),
        _ => Input::Key(key.clone(), *modifiers),
    })
}
