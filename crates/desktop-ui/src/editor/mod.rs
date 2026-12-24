//! The preview after a screenshot, where the user draws on it and decides what
//! happens to it.

mod canvas;
mod palette;
mod state;
mod surface;
mod toolbar;
mod viewport;

use std::{
    sync::{Arc, Mutex, PoisonError},
    thread,
};

use desktop_annotate::{Backdrop, Drawing};
use desktop_core::{Area, Frame, desktop::Monitor};
use iced::{
    Element,
    Length::Fill,
    Subscription, Task, event,
    futures::channel::oneshot,
    keyboard,
    widget::{column, container, image},
};
use iced_layershell::{
    application,
    reexport::{Anchor, KeyboardInteractivity, Layer},
    settings::{LayerShellSettings, Settings, StartMode},
    to_layer_message,
};

use self::{
    state::{Editor, Effect, Input},
    surface::{Pictures, surface},
};
use crate::{
    Finish,
    theme::{self, styles},
    widgets::Redraws,
};

#[derive(Debug, thiserror::Error)]
#[error("could not open the editor")]
pub struct EditorError(#[from] iced_layershell::Error);

#[to_layer_message]
#[derive(Debug, Clone)]
enum Message {
    Input(Input),
    Redraw,
}

struct Window {
    editor: Editor,
    still: image::Handle,
    pictures: Pictures,
    redraws: Redraws,
}

/// What the editor cannot do itself. Both may take seconds, and say why when they
/// fail.
#[derive(Debug, Clone, Copy)]
pub struct Helpers {
    /// Where private details are in the screenshot.
    pub find_private: fn(&Frame) -> Result<Vec<Area>, String>,
    /// The picture on the clipboard.
    pub copied_picture: fn() -> Result<Frame, String>,
}

/// Shows a screenshot and waits. Returns what was drawn on it and what to do
/// with it, or `None` when the user throws it away.
///
/// Opens on `monitor`, or on the active one. `favorite` is
/// the first background to offer.
pub fn edit(
    frame: &Frame,
    monitor: Option<&Monitor>,
    favorite: Option<Backdrop>,
    helpers: Helpers,
) -> Result<Option<(Drawing, Finish)>, EditorError> {
    let favorite = favorite.unwrap_or(Backdrop::Ember);
    let size = frame.size();
    let pixels = Arc::new(frame.clone());
    let searched = Arc::clone(&pixels);
    let still = image::Handle::from_rgba(size.width, size.height, frame.pixels().to_vec());
    let scale = monitor.map_or(1.0, |monitor| monitor.scale() as f32);
    let start_mode = monitor.map_or(StartMode::Active, |monitor| {
        StartMode::TargetScreen(monitor.name.clone())
    });
    let outcome = Arc::new(Mutex::new(None));
    let finished = Arc::clone(&outcome);

    application(
        move || Window {
            editor: Editor::new(Arc::clone(&pixels), scale, favorite),
            still: still.clone(),
            pictures: Pictures::default(),
            redraws: Redraws::default(),
        },
        || String::from("seized-desktop-editor"),
        move |window: &mut Window, message| {
            let input = match message {
                Message::Input(input) => input,
                Message::Redraw => {
                    window.redraws.count();
                    return Task::none();
                }
                _ => return Task::none(),
            };
            match window.editor.update(input) {
                Effect::None => Task::none(),
                Effect::FindPrivate => {
                    let frame = Arc::clone(&searched);
                    beside(
                        move || (helpers.find_private)(&frame),
                        |found| Input::Private(found.unwrap_or_else(|| Err(STOPPED.to_owned()))),
                    )
                }
                Effect::ReadClipboard => beside(helpers.copied_picture, |picture| {
                    let picture = picture.unwrap_or_else(|| Err(STOPPED.to_owned()));
                    Input::Picture(picture.map(Arc::new))
                }),
                Effect::Discard => iced::exit(),
                Effect::Finish(finish) => {
                    let drawing = window.editor.drawing().clone();
                    *finished.lock().unwrap_or_else(PoisonError::into_inner) =
                        Some((drawing, finish));
                    iced::exit()
                }
            }
        },
        draw,
    )
    .theme(theme::theme())
    .style(|_, _| iced::theme::Style {
        background_color: iced::Color::TRANSPARENT,
        text_color: theme::INK,
    })
    .subscription(|window: &Window| {
        Subscription::batch([
            event::listen_with(|event, _, _| key_press(event).map(Message::Input)),
            window.redraws.subscription().map(|()| Message::Redraw),
        ])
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
            start_mode,
            ..LayerShellSettings::default()
        },
        ..Settings::default()
    })
    .run()?;

    let outcome = outcome
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take();
    Ok(outcome)
}

const STOPPED: &str = "that stopped halfway";

/// Does slow work beside the window. `None` is for work that crashed.
fn beside<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
    then: impl Fn(Option<T>) -> Input + Send + 'static,
) -> Task<Message> {
    let (done, answer) = oneshot::channel();
    thread::spawn(move || done.send(work()));
    Task::perform(answer, move |answer| Message::Input(then(answer.ok())))
}

fn draw(window: &Window) -> Element<'_, Message> {
    let editor = &window.editor;
    let screenshot = surface(editor, &window.still, &window.pictures);
    container(column![screenshot, toolbar::toolbar(editor)].spacing(16))
        .padding(24)
        .width(Fill)
        .height(Fill)
        .style(styles::studio)
        .into_element()
        .map(Message::Input)
}

/// `container(..).into()` cannot tell which element to become before `map`.
trait IntoElement<'a> {
    fn into_element(self) -> Element<'a, Input>;
}

impl<'a, T: Into<Element<'a, Input>>> IntoElement<'a> for T {
    fn into_element(self) -> Element<'a, Input> {
        self.into()
    }
}

fn key_press(event: iced::Event) -> Option<Input> {
    let iced::Event::Keyboard(keyboard::Event::KeyPressed {
        key,
        modifiers,
        text,
        ..
    }) = event
    else {
        return None;
    };
    Some(Input::Key {
        key,
        modifiers,
        text: text.map(|text| text.to_string()),
    })
}
