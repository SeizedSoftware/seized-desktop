//! A window to make pictures smaller or another kind, many at once.

mod state;
mod view;

use std::{
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::Duration,
};

use desktop_core::Frame;
use iced::{Element, Subscription, Task, event, time};
use iced_layershell::{application, to_layer_message};

use self::state::{Converter, Effect, Input, Look};
pub use self::state::{Format, Options, Quality, Scale};
use crate::{
    theme,
    window::{self, Inbox},
};

/// How many pictures are worked on at the same time.
const WORKERS: usize = 4;

#[derive(Debug, thiserror::Error)]
#[error("could not open the image converter")]
pub struct ConvertError(#[from] iced_layershell::Error);

/// A small version of a picture, its size in pixels and that of its file.
pub struct Preview {
    pub picture: Option<Frame>,
    pub width: u32,
    pub height: u32,
    pub bytes: u64,
}

/// The pictures, by number.
pub trait Source: Send + Sync + 'static {
    fn names(&self) -> Vec<String>;
    fn look(&self, index: usize) -> Option<Preview>;
    /// Writes a new file and gives its size.
    fn convert(&self, index: usize, options: Options) -> Result<u64, String>;
}

#[to_layer_message]
#[derive(Debug, Clone)]
enum Message {
    Input(Input),
    Poll,
}

/// Waits until the user closes the window. What was converted stays.
pub fn open(source: Arc<dyn Source>) -> Result<(), ConvertError> {
    let names = source.names();
    let count = names.len();
    let inbox = Inbox::default();
    let closed = Arc::new(AtomicBool::new(false));
    // Nobody waits for these.
    let _ = each(count, &closed, {
        let (source, inbox) = (Arc::clone(&source), inbox.clone());
        move |index| {
            let look = source.look(index).map(|look| Look {
                picture: look.picture.as_ref().map(window::handle),
                width: look.width,
                height: look.height,
                bytes: look.bytes,
            });
            inbox.put(Input::Looked(index, look));
        }
    });
    let stop = Arc::clone(&closed);
    let workers = Arc::new(Mutex::new(Vec::new()));
    let working = Arc::clone(&workers);
    application(
        move || Converter::new(names.clone()),
        || String::from("seized-desktop-convert"),
        move |converter: &mut Converter, message| {
            let effect = match message {
                Message::Input(input) => converter.update(input),
                Message::Poll => {
                    for input in inbox.take() {
                        converter.update(input);
                    }
                    Effect::None
                }
                _ => Effect::None,
            };
            match effect {
                Effect::None => Task::none(),
                Effect::Close => iced::exit(),
                Effect::Convert(options) => {
                    let threads = each(count, &stop, {
                        let (source, inbox) = (Arc::clone(&source), inbox.clone());
                        let tried = AtomicUsize::new(0);
                        move |index| {
                            let result = source.convert(index, options);
                            inbox.put(Input::Converted(index, result));
                            if tried.fetch_add(1, Ordering::Relaxed) + 1 == count {
                                inbox.put(Input::Finished);
                            }
                        }
                    });
                    *working.lock().unwrap_or_else(PoisonError::into_inner) = threads;
                    Task::none()
                }
            }
        },
        draw,
    )
    .theme(theme::theme())
    .style(|_, _| window::style())
    .subscription(|_| {
        Subscription::batch([
            event::listen_with(|event, _, _| {
                let (key, _) = window::key(event)?;
                Some(Message::Input(Input::Key(key)))
            }),
            time::every(Duration::from_millis(80)).map(|_| Message::Poll),
        ])
    })
    .settings(window::settings())
    .run()?;
    // A picture that is being written gets finished, and no other is started.
    closed.store(true, Ordering::Relaxed);
    let workers = std::mem::take(&mut *workers.lock().unwrap_or_else(PoisonError::into_inner));
    for worker in workers {
        let _ = worker.join();
    }
    Ok(())
}

/// Does something for every number below `count`, a few at a time.
fn each(
    count: usize,
    closed: &Arc<AtomicBool>,
    work: impl Fn(usize) + Send + Sync + 'static,
) -> Vec<thread::JoinHandle<()>> {
    let work = Arc::new(work);
    let next = Arc::new(AtomicUsize::new(0));
    let workers = (0..WORKERS.min(count)).map(|_| {
        let (work, next, closed) = (Arc::clone(&work), Arc::clone(&next), Arc::clone(closed));
        thread::spawn(move || {
            while !closed.load(Ordering::Relaxed) {
                let index = next.fetch_add(1, Ordering::Relaxed);
                if index >= count {
                    break;
                }
                work(index);
            }
        })
    });
    workers.collect()
}

fn draw(converter: &Converter) -> Element<'_, Message> {
    view::view(converter).map(Message::Input)
}
