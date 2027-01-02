//! The lock screen. The desktop itself keeps everything else away from the
//! screen and the keyboard until this says that the password was right, also
//! when this program crashes.

mod state;
mod view;

use std::{
    cell::RefCell,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, Sender},
    },
    thread,
    time::{Duration, Instant},
};

use iced::{
    Element, Subscription, Task, event,
    futures::{SinkExt, channel::mpsc, executor::block_on},
    keyboard, stream, time, window as windows,
};
use iced_sessionlock::{application, settings::Settings, to_session_message};

pub use self::state::News;
use self::state::{Effect, Input, Locked};
use crate::{theme, window};

#[derive(Debug, thiserror::Error)]
#[error("could not show the lock screen")]
pub struct LockError(#[from] iced_sessionlock::Error);

#[to_session_message]
#[derive(Debug, Clone)]
enum Message {
    Input(Input),
    /// Nobody can check a password any more.
    Lost,
}

const FRAME: Duration = Duration::from_millis(16);

struct Screen {
    locked: Locked,
    passwords: Sender<String>,
    is_open: Arc<AtomicBool>,
}

/// Locks the screen and waits. Each password goes to `passwords`, and whether
/// it was right comes back in `news`. Returns whether the user got in: if not,
/// the desktop is still locked.
pub fn lock(
    name: String,
    passwords: Sender<String>,
    news: Receiver<News>,
) -> Result<bool, LockError> {
    let is_open = Arc::new(AtomicBool::new(false));
    let screen = RefCell::new(Some(Screen {
        locked: Locked::new(name),
        passwords,
        is_open: Arc::clone(&is_open),
    }));
    let news = Feed(Arc::new(Mutex::new(Some(news))));
    application(
        // Only called once, so it is always there.
        move || (screen.take(), Task::none()),
        |screen: &mut Option<Screen>, message| match screen {
            Some(screen) => screen.update(message),
            None => Task::none(),
        },
        draw,
    )
    .theme(|_: &Option<Screen>| Some(theme::theme()))
    .style(|_, _| window::style())
    .subscription(move |screen| {
        let keys = event::listen_with(|event, _, _| match event {
            iced::Event::Keyboard(keyboard::Event::KeyPressed {
                key,
                modifiers,
                text,
                ..
            }) => Some(Message::Input(Input::Key(
                key,
                modifiers,
                text.map(|text| text.to_string()),
            ))),
            _ => None,
        });
        let is_moving = screen.as_ref().is_some_and(|one| one.locked.is_moving());
        let frames = if is_moving {
            time::every(FRAME).map(|_| Message::Input(Input::Tick))
        } else {
            Subscription::none()
        };
        let news = Subscription::run_with(news.clone(), follow);
        Subscription::batch([keys, frames, news])
    })
    .settings(Settings {
        id: Some("software.seized.desktop".to_owned()),
        fonts: theme::fonts(),
        default_font: theme::FONT,
        default_text_size: theme::size::BODY.into(),
        antialiasing: true,
        ..Settings::default()
    })
    .run()?;
    Ok(is_open.load(Ordering::SeqCst))
}

impl Screen {
    fn update(&mut self, message: Message) -> Task<Message> {
        let input = match message {
            Message::Input(input) => input,
            // Not `iced::exit`, which would unlock the screen. The desktop
            // stays locked, and a new lock screen starts.
            Message::Lost => std::process::exit(1),
            Message::UnLock => return Task::none(),
        };
        match self.locked.update(input, Instant::now()) {
            Effect::None => Task::none(),
            Effect::Check(password) => match self.passwords.send(password) {
                Ok(()) => Task::none(),
                Err(_) => Task::done(Message::Lost),
            },
            Effect::Unlock => {
                self.is_open.store(true, Ordering::SeqCst);
                Task::done(Message::UnLock)
            }
        }
    }
}

fn draw(screen: &Option<Screen>, _: windows::Id) -> Element<'_, Message> {
    match screen {
        Some(screen) => view::view(&screen.locked),
        None => iced::widget::space().into(),
    }
}

/// The news of the one lock screen there is, so all are the same.
#[derive(Clone)]
struct Feed(Arc<Mutex<Option<Receiver<News>>>>);

impl std::hash::Hash for Feed {
    fn hash<H: std::hash::Hasher>(&self, _: &mut H) {}
}

fn follow(feed: &Feed) -> impl iced::futures::Stream<Item = Message> + use<> {
    let news = feed.0.lock().unwrap_or_else(PoisonError::into_inner).take();
    stream::channel(16, move |mut output: mpsc::Sender<Message>| async move {
        let Some(news) = news else {
            return;
        };
        thread::spawn(move || {
            while let Ok(one) = news.recv() {
                if block_on(output.send(Message::Input(Input::News(one)))).is_err() {
                    return;
                }
            }
            let _ = block_on(output.send(Message::Lost));
        });
    })
}
