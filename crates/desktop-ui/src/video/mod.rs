//! The video editor: cut a video into parts, leave some out, crop it, mute
//! it, and write what is left as a new file.

mod state;
mod timeline;
mod view;

use std::{
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    thread,
    time::{Duration, Instant},
};

use desktop_core::Frame;
use iced::{Element, Subscription, Task, event, time, widget::image};
use iced_layershell::{application, to_layer_message};

pub use self::state::{Crop, Format, Plan};
use self::state::{Editor, Effect, Input, Picture};
use crate::{theme, window};

#[derive(Debug, thiserror::Error)]
#[error("could not open the video editor")]
pub struct VideoError(#[from] iced_layershell::Error);

/// The video, and how to write a part of it.
pub trait Source: Send + Sync + 'static {
    fn name(&self) -> String;
    /// The width and height, in pixels.
    fn size(&self) -> (u32, u32);
    fn length(&self) -> Duration;
    /// Gives about `count` pictures, evenly spread and no side longer than
    /// `side`, until `each` returns false.
    fn previews(&self, count: u32, side: u32, each: &mut dyn FnMut(Frame) -> bool);
    /// Writes what the plan keeps. `progress` goes from 0 to 1, and returns
    /// false when the user gave up.
    fn export(&self, plan: &Plan, progress: &dyn Fn(f32) -> bool) -> Result<(), String>;
}

#[to_layer_message]
#[derive(Debug, Clone)]
enum Message {
    Input(Input),
    Poll,
}

/// What the threads beside the window have done.
#[derive(Default)]
struct Work {
    pictures: Vec<Picture>,
    /// How many pictures went to `pictures` so far.
    delivered: usize,
    all_loaded: bool,
    progress: Option<f32>,
    result: Option<Result<(), String>>,
    closed: bool,
}

type Shared = Arc<Mutex<Work>>;

fn lock(work: &Shared) -> MutexGuard<'_, Work> {
    work.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Waits until the user wrote a part, or closed the window. Returns whether
/// something was written.
pub fn open(source: Arc<dyn Source>) -> Result<bool, VideoError> {
    let count = preview_count(source.length());
    let work = Shared::default();
    let loader = {
        let (work, source) = (Arc::clone(&work), Arc::clone(&source));
        thread::spawn(move || load(source.as_ref(), count, &work))
    };
    let saver = Arc::new(Mutex::new(None));
    let saving = Arc::clone(&saver);
    let shared = Arc::clone(&work);
    application(
        {
            let (name, size, length) = (source.name(), source.size(), source.length());
            move || Editor::new(name.clone(), size, length, count as usize)
        },
        || String::from("seized-desktop-video"),
        move |editor: &mut Editor, message| {
            let effect = match message {
                Message::Input(input) => editor.update(input),
                Message::Poll => {
                    let inputs = news(&mut lock(&shared));
                    let Some(inputs) = inputs else {
                        return iced::exit();
                    };
                    for input in inputs {
                        editor.update(input);
                    }
                    editor.update(Input::Tick(Instant::now()))
                }
                _ => Effect::None,
            };
            match effect {
                Effect::None => Task::none(),
                Effect::Close => iced::exit(),
                Effect::Save(plan) => {
                    let (work, source) = (Arc::clone(&shared), Arc::clone(&source));
                    let thread = thread::spawn(move || {
                        let result = source.export(&plan, &|part| {
                            let mut work = lock(&work);
                            work.progress = Some(part);
                            !work.closed
                        });
                        lock(&work).result = Some(result);
                    });
                    *saving.lock().unwrap_or_else(PoisonError::into_inner) = Some(thread);
                    Task::none()
                }
            }
        },
        draw,
    )
    .theme(theme::theme())
    .style(|_, _| window::style())
    .subscription(|editor: &Editor| {
        // Smooth while something moves, and calm otherwise.
        let moving = editor.is_playing() || editor.since_opened() < Duration::from_millis(1200);
        let every = Duration::from_millis(if moving { 16 } else { 40 });
        Subscription::batch([
            event::listen_with(|event, _, _| {
                let (key, modifiers) = window::key(event)?;
                Some(Message::Input(Input::Key(key, modifiers)))
            }),
            time::every(every).map(|_| Message::Poll),
        ])
    })
    .settings(window::settings())
    .run()?;

    let is_written = {
        let mut work = lock(&work);
        work.closed = true;
        matches!(work.result, Some(Ok(())))
    };
    // A file that is not complete is removed before the program ends.
    let saver = saver.lock().unwrap_or_else(PoisonError::into_inner).take();
    for thread in saver.into_iter().chain([loader]) {
        let _ = thread.join();
    }
    Ok(is_written)
}

/// How many pictures are kept: smooth enough to play a short video, and at
/// most a few hundred megabytes for a long one.
fn preview_count(length: Duration) -> u32 {
    /// Pictures a second for a short video.
    const SMOOTH: f32 = 30.0;
    const MOST: f32 = 900.0;
    (length.as_secs_f32() * SMOOTH).clamp(10.0, MOST) as u32
}

/// Reads the pictures and makes them small enough to keep. A few threads
/// compress them, as that takes longer than decoding on the video card.
fn load(source: &dyn Source, count: u32, work: &Shared) {
    /// As sharp as the large picture on a large screen.
    const SIDE: u32 = 1920;
    let workers = thread::available_parallelism().map_or(4, |count| count.get().clamp(2, 6));
    let (sender, receiver) = std::sync::mpsc::sync_channel::<(usize, Frame)>(workers * 2);
    let receiver = Arc::new(Mutex::new(receiver));
    let ready: Arc<Mutex<std::collections::BTreeMap<usize, Picture>>> = Arc::default();
    let threads: Vec<_> = (0..workers)
        .map(|_| {
            let (receiver, ready, work) =
                (Arc::clone(&receiver), Arc::clone(&ready), Arc::clone(work));
            thread::spawn(move || {
                loop {
                    let next = receiver
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .recv();
                    let Ok((index, frame)) = next else { break };
                    let picture = Picture {
                        whole: compressed(&frame),
                        small: small(&frame),
                    };
                    let mut ready = ready.lock().unwrap_or_else(PoisonError::into_inner);
                    ready.insert(index, picture);
                    // Only in order, as the editor counts them from the start.
                    let mut work = lock(&work);
                    let mut next = work.delivered;
                    while let Some(picture) = ready.remove(&next) {
                        work.pictures.push(picture);
                        next += 1;
                    }
                    work.delivered = next;
                }
            })
        })
        .collect();
    let mut index = 0;
    source.previews(count, SIDE, &mut |frame| {
        let sent = sender.send((index, frame)).is_ok();
        index += 1;
        sent && !lock(work).closed
    });
    drop(sender);
    for thread in threads {
        let _ = thread.join();
    }
    lock(work).all_loaded = true;
}

/// A JPEG of the picture: a tenth of the memory, and still sharp.
fn compressed(frame: &Frame) -> image::Handle {
    let size = frame.size();
    let rgb: Vec<u8> = frame
        .pixels()
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|&[red, green, blue, _]| [red, green, blue])
        .collect();
    let mut bytes = Vec::new();
    let encoder = ::image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, 90);
    let written = ::image::ImageEncoder::write_image(
        encoder,
        &rgb,
        size.width,
        size.height,
        ::image::ExtendedColorType::Rgb8,
    );
    match written {
        Ok(()) => image::Handle::from_bytes(bytes),
        // Never expected; then it takes more memory.
        Err(_) => image::Handle::from_rgba(size.width, size.height, frame.pixels().to_vec()),
    }
}

/// The middle of a picture, in the shape and about the size it has on the strip.
fn small(frame: &Frame) -> image::Handle {
    const WIDTH: u32 = 128;
    const HEIGHT: u32 = 80;
    let size = frame.size();
    let step = (size.width as f32 / WIDTH as f32).min(size.height as f32 / HEIGHT as f32);
    let place = |at: u32, count: u32, length: u32| {
        let skipped = (length as f32 - count as f32 * step) / 2.0;
        (skipped + (at as f32 + 0.5) * step) as u32
    };
    let pixels = (0..HEIGHT).flat_map(|y| {
        (0..WIDTH).flat_map(move |x| {
            let (x, y) = (place(x, WIDTH, size.width), place(y, HEIGHT, size.height));
            frame.pixel(x, y).unwrap_or_default()
        })
    });
    image::Handle::from_rgba(WIDTH, HEIGHT, pixels.collect::<Vec<_>>())
}

/// What happened since the last time. `None` when the file is complete.
fn news(work: &mut Work) -> Option<Vec<Input>> {
    let mut inputs = Vec::new();
    if !work.pictures.is_empty() {
        inputs.push(Input::Loaded(std::mem::take(&mut work.pictures)));
    }
    if std::mem::take(&mut work.all_loaded) {
        inputs.push(Input::AllLoaded);
    }
    inputs.extend(work.progress.take().map(Input::Progress));
    match &work.result {
        Some(Ok(())) => return None,
        Some(Err(problem)) => {
            inputs.push(Input::Failed(problem.clone()));
            work.result = None;
        }
        None => {}
    }
    Some(inputs)
}

fn draw(editor: &Editor) -> Element<'_, Message> {
    view::view(editor).map(Message::Input)
}
