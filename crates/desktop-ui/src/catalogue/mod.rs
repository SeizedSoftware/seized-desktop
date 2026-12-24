//! The catalogue: every saved screenshot, to find, sort and use again.

mod state;
mod view;

use std::{
    sync::{Arc, Mutex, PoisonError},
    thread,
};

use desktop_core::{Frame, catalogue};
use iced::{
    Element, Task, event,
    futures::channel::oneshot,
    keyboard,
    widget::{image, operation, scrollable::AbsoluteOffset},
};
use iced_layershell::{
    application,
    reexport::{Anchor, KeyboardInteractivity, Layer},
    settings::{LayerShellSettings, Settings},
    to_layer_message,
};

pub use self::state::Choice;
use self::state::{Catalogue, Effect, Input, Work};
use crate::theme;

/// Pictures in the sidebar are loaded this large.
const SMALL: u32 = 480;

/// The chosen one is loaded at most this large: enough to read what is in it.
const LARGE: u32 = 2560;

#[derive(Debug, thiserror::Error)]
#[error("could not open the screenshot catalogue")]
pub struct CatalogueError(#[from] iced_layershell::Error);

#[to_layer_message]
#[derive(Debug, Clone)]
enum Message {
    Input(Input),
}

type Store = Arc<dyn catalogue::Catalogue>;

/// Shows the screenshots and waits. Returns the one the user chose and what to
/// do with it, or `None`. Other changes are made right away.
pub fn open(store: Store) -> Result<Option<(Choice, String)>, CatalogueError> {
    let items = store.items();
    let choice = Arc::new(Mutex::new(None));
    let chosen = Arc::clone(&choice);
    let first = Arc::clone(&store);

    application(
        move || {
            let mut catalogue = Catalogue::new(items.clone());
            let work = work(&mut catalogue, &first);
            (
                catalogue,
                Task::batch([operation::focus(view::PROMPT), work]),
            )
        },
        || String::from("seized-desktop-catalogue"),
        move |catalogue: &mut Catalogue, message| {
            let Message::Input(input) = message else {
                return Task::none();
            };
            // After a click, typing goes to the search again.
            let refocus = !matches!(
                input,
                Input::Search(_)
                    | Input::Labels(_)
                    | Input::Loaded(..)
                    | Input::Enlarged(..)
                    | Input::Scrolled(..)
                    | Input::Read(..)
                    | Input::Held(_)
            );
            let result = match catalogue.update(input) {
                Effect::None => Ok(()),
                Effect::Close => return iced::exit(),
                Effect::Finish(action, id) => {
                    *chosen.lock().unwrap_or_else(PoisonError::into_inner) = Some((action, id));
                    return iced::exit();
                }
                Effect::Save(items) => store.save(&items),
                Effect::Delete(ids) => ids.iter().try_for_each(|id| store.delete(id)),
                Effect::Restore(ids) => ids.iter().try_for_each(|id| store.restore(id)),
            };
            if let Err(reason) = result {
                // The window must not show what is not so.
                *catalogue = Catalogue::new(store.items());
                catalogue.update(Input::Failed(reason));
            }
            let focus = if refocus {
                operation::focus(if catalogue.labels.is_some() {
                    view::LABELS
                } else {
                    view::PROMPT
                })
            } else {
                Task::none()
            };
            let jump = catalogue.take_jump().map_or_else(Task::none, |top| {
                operation::scroll_to(view::SIDEBAR, AbsoluteOffset { x: 0.0, y: top })
            });
            Task::batch([focus, jump, work(catalogue, &store)])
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
            iced::Event::Keyboard(keyboard::Event::ModifiersChanged(modifiers)) => {
                Some(Message::Input(Input::Held(modifiers)))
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

    let choice = choice.lock().unwrap_or_else(PoisonError::into_inner).take();
    Ok(choice)
}

fn draw(catalogue: &Catalogue) -> Element<'_, Message> {
    view::view(catalogue).map(Message::Input)
}

/// Starts all the slow work that can be done now. Each part comes back as an
/// [`Input`], after which there may be more.
fn work(catalogue: &mut Catalogue, store: &Store) -> Task<Message> {
    let next = std::iter::from_fn(|| catalogue.next_work());
    Task::batch(next.map(|work| {
        let store = Arc::clone(store);
        let (done, result) = oneshot::channel();
        let lost = match &work {
            Work::Load(id) => Input::Loaded(id.clone(), None),
            Work::Enlarge(id) => Input::Enlarged(id.clone(), None),
            Work::Read(id) => Input::Read(id.clone(), Err("reading stopped".to_owned())),
        };
        thread::spawn(move || {
            // When the window is closed nobody waits for this.
            let _ = done.send(match work {
                Work::Load(id) => {
                    let picture = store.picture(&id, SMALL).map(handle);
                    Input::Loaded(id, picture)
                }
                Work::Enlarge(id) => {
                    let picture = store.picture(&id, LARGE).map(handle);
                    Input::Enlarged(id, picture)
                }
                Work::Read(id) => {
                    let text = store.read(&id);
                    Input::Read(id, text)
                }
            });
        });
        Task::perform(result, move |input| {
            Message::Input(input.unwrap_or_else(|_| lost.clone()))
        })
    }))
}

fn handle(frame: Frame) -> image::Handle {
    let size = frame.size();
    image::Handle::from_rgba(size.width, size.height, frame.pixels().to_vec())
}
