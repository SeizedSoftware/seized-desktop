//! The toolbox: a full-screen overlay to find and start a tool.

mod pages;
mod state;
mod view;
mod wall;

use std::sync::{Arc, Mutex, PoisonError};

use desktop_core::{
    ShellConfig, Target, ToolId,
    desk::{Clock, Leave},
    hotkey::HotkeyStore,
};
use iced::{
    Element, Subscription, Task, event, time,
    widget::{operation, space},
};
use iced_layershell::{application, to_layer_message};

pub use self::state::Content;
use self::state::{Effect, FRAME, Menu};
pub(crate) use self::{state::Input, view::PROMPT};
use crate::theme;

#[derive(Debug, thiserror::Error)]
#[error("could not open the menu")]
pub struct MenuError(#[from] iced_layershell::Error);

/// What the user chose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Picked {
    Tool(ToolId),
    /// An open window, by its id.
    Window(u64),
    /// By its id.
    App(String),
    /// The answer to a sum, to copy.
    Answer(String),
    /// Lock, sleep or end the session.
    Leave(Leave),
}

/// What the window around the menu has to do.
pub(crate) enum Outcome {
    Nothing,
    /// Give the search field focus, at [`PROMPT`].
    Focus,
    Close,
    Pick(Picked),
    /// The user arranged the home in another way.
    Save(Box<ShellConfig>),
}

/// An open menu, in a window of its own or in the shell. Hotkeys the user
/// changes are stored right away.
pub(crate) struct Session {
    menu: Menu,
    hotkeys: Box<dyn HotkeyStore>,
}

impl Session {
    pub fn new(
        config: ShellConfig,
        hotkeys: Box<dyn HotkeyStore>,
        content: Content,
        start_at: Option<ToolId>,
    ) -> Self {
        let assigned = Target::all().filter_map(|target| Some((target, hotkeys.get(target)?)));
        let mut menu = Menu::new(config, assigned.collect(), content);
        if let Some(tool) = start_at {
            menu.start_at(tool);
        }
        Self { menu, hotkeys }
    }

    pub fn update(&mut self, input: Input) -> Outcome {
        if let Input::Tick(now) = &input {
            frame_gaps::note(*now);
        }
        let mut effect = self.menu.update(input);
        loop {
            effect = match effect {
                Effect::None => return Outcome::Nothing,
                Effect::Focus => return Outcome::Focus,
                Effect::Close => return Outcome::Close,
                Effect::Save(config) => return Outcome::Save(config),
                Effect::Pick(picked) => return Outcome::Pick(picked),
                Effect::Assign(target, hotkey) => {
                    let result = self.hotkeys.set(target, &hotkey);
                    let stored = Input::Stored(target, result.map(|()| Some(hotkey)));
                    self.menu.update(stored)
                }
                Effect::Clear(target) => {
                    let result = self.hotkeys.clear(target);
                    self.menu
                        .update(Input::Stored(target, result.map(|()| None)))
                }
            };
        }
    }

    /// The time, when that may have changed.
    pub fn tell(&mut self, clock: &Clock) {
        if self.menu.clock != *clock {
            self.menu.clock.clone_from(clock);
        }
    }

    pub fn view(&self) -> Element<'_, Input> {
        view::view(&self.menu)
    }

    pub fn is_moving(&self) -> bool {
        self.menu.is_moving()
    }
}

#[to_layer_message]
#[derive(Debug, Clone)]
enum Message {
    Input(Input),
}

/// Shows the toolbox on the active monitor and waits. `save` keeps how the
/// user arranged it.
///
/// Returns what the user picked, or `None` when they closed it. The
/// overlay is gone by then, so a capture does not show it.
pub fn open(
    config: ShellConfig,
    save: impl Fn(&ShellConfig) + 'static,
    hotkeys: Box<dyn HotkeyStore>,
    content: Content,
    start_at: Option<ToolId>,
) -> Result<Option<Picked>, MenuError> {
    let choice = Arc::new(Mutex::new(None));
    let chosen = Arc::clone(&choice);
    let session = Session::new(config, hotkeys, content, start_at);
    // The window code calls this once, but cannot promise it.
    let session = Mutex::new(Some(session));
    application(
        move || {
            let session = session
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .take();
            (session, operation::focus(PROMPT))
        },
        || String::from("seized-desktop"),
        move |session: &mut Option<Session>, message| {
            let (Some(session), Message::Input(input)) = (session, message) else {
                return Task::none();
            };
            match session.update(input) {
                Outcome::Nothing => Task::none(),
                Outcome::Focus => operation::focus(PROMPT),
                Outcome::Close => iced::exit(),
                Outcome::Save(config) => {
                    crate::shell::wear(&config.look);
                    save(&config);
                    Task::none()
                }
                Outcome::Pick(picked) => {
                    *chosen.lock().unwrap_or_else(PoisonError::into_inner) = Some(picked);
                    iced::exit()
                }
            }
        },
        draw,
    )
    .theme(theme::theme())
    .style(|_, _| crate::window::style())
    .subscription(|session: &Option<Session>| {
        let keys = event::listen_with(|event, _, _| {
            let (key, modifiers) = crate::window::key(event)?;
            Some(Input::Key(key, modifiers))
        });
        // Only tick while something moves: an open menu at rest draws nothing.
        let frames = if session.as_ref().is_some_and(Session::is_moving) {
            time::every(FRAME).map(Input::Tick)
        } else {
            Subscription::none()
        };
        Subscription::batch([keys, frames]).map(Message::Input)
    })
    .settings(crate::window::settings())
    .run()?;

    let choice = choice.lock().unwrap_or_else(PoisonError::into_inner).take();
    Ok(choice)
}

fn draw(session: &Option<Session>) -> Element<'_, Message> {
    match session {
        Some(session) => session.view().map(Message::Input),
        None => space().into(),
    }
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
