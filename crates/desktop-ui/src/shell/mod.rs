//! The shell: the bar, the panels that open from it, notices, widgets and the
//! menu, all in one program that stays. It draws and decides; the caller's
//! [`Host`] acts.

mod state;
mod surface;
mod view;

use std::{
    cell::Cell,
    collections::HashMap,
    hash::{Hash, Hasher},
    sync::{Arc, Mutex, PoisonError, mpsc::Receiver},
    thread,
    time::Instant,
};

use desktop_core::{
    ShellConfig, ToolId, desk::WindowAction, hotkey::HotkeyStore, search::App, shell::Look,
};
use iced::{
    Element, Subscription, Task, event,
    futures::{SinkExt, executor::block_on},
    keyboard::{self, key::Named},
    stream, time,
    widget::{operation, space},
    window,
};
use iced_layershell::{
    daemon,
    settings::{LayerShellSettings, Settings, StartMode},
    to_layer_message,
};

pub use self::state::{News, Order};
use self::{
    state::{FRAME, Input, Shell},
    surface::{Spec, Surface},
};
use crate::{
    menu::{self, Content, Picked, Session},
    theme,
};

#[derive(Debug, thiserror::Error)]
#[error("could not show the shell")]
pub struct ShellError(#[from] iced_layershell::Error);

/// What the menu needs each time it opens.
pub struct MenuContent {
    pub hotkeys: Box<dyn HotkeyStore>,
    pub apps: Vec<App>,
    /// Pixels of the screen for each one of ours.
    pub scale: f32,
}

/// What came on the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Drawn {
    /// The first bar.
    Bar,
    /// The menu, each time it opens.
    Menu,
}

/// Acts for the shell. Nothing here may take long: the screen waits for it.
pub trait Host {
    fn act(&mut self, order: Order);
    fn menu(&mut self) -> MenuContent;
    /// Makes sure that no tool covers the screen, and keeps them from it until
    /// [`Self::free_screen`]. `false` when one does.
    fn claim_screen(&mut self) -> bool;
    fn free_screen(&mut self);
    fn drawn(&self, what: Drawn);
}

#[to_layer_message(multi)]
#[derive(Debug, Clone)]
enum Message {
    Input(Input),
    Menu(menu::Input),
    Key(window::Id, keyboard::Key, keyboard::Modifiers),
    /// Nothing tells how the system is doing any more.
    Lost,
}

struct Windows {
    shell: Shell,
    menu: Option<Session>,
    /// Whether the host heard that the bar is on the screen.
    bar_drawn: Cell<bool>,
    menu_drawn: Cell<bool>,
    /// Whether the host heard that the menu is on the screen.
    menu_told: bool,
    /// The search field gets focus as soon as it can.
    wants_focus: bool,
    host: Box<dyn Host>,
    open: HashMap<Surface, (window::Id, Spec)>,
}

/// The news, handed to the subscription once.
#[derive(Clone)]
struct Feed(Arc<Mutex<Option<Receiver<News>>>>);

impl Hash for Feed {
    fn hash<H: Hasher>(&self, state: &mut H) {
        // There is only ever one.
        "shell-feed".hash(state);
    }
}

/// Shows the shell until the program ends or `news` does.
pub fn run(
    config: ShellConfig,
    news: Receiver<News>,
    host: impl Host + 'static,
) -> Result<(), ShellError> {
    wear(&config.look);
    let feed = Feed(Arc::new(Mutex::new(Some(news))));
    // The window code calls this once, but cannot promise it.
    let windows = Mutex::new(Some(Windows {
        shell: Shell::new(config),
        menu: None,
        bar_drawn: Cell::new(false),
        menu_drawn: Cell::new(false),
        menu_told: false,
        wants_focus: false,
        host: Box::new(host),
        open: HashMap::new(),
    }));
    daemon(
        move || {
            windows
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .take()
        },
        || String::from("seized-desktop-shell"),
        |windows: &mut Option<Windows>, message| match windows {
            Some(windows) => windows.update(message),
            None => Task::none(),
        },
        draw,
    )
    .theme(|_: &Option<Windows>, _| Some(theme::theme()))
    .style(|_, _| crate::window::style())
    .subscription(move |windows: &Option<Windows>| {
        let Some(windows) = windows else {
            return Subscription::none();
        };
        let news = Subscription::run_with(feed.clone(), follow);
        let keys = event::listen_with(|event, _, id| {
            let (key, modifiers) = crate::window::key(event)?;
            Some(Message::Key(id, key, modifiers))
        });
        let ticks = windows
            .shell
            .next_tick()
            .map(|next| time::every(next).map(|now| Message::Input(Input::Tick(now))));
        // Only while something moves: a shell at rest draws nothing.
        let menu = windows.menu.as_ref().is_some_and(Session::is_moving);
        let menu =
            menu.then(|| time::every(FRAME).map(|now| Message::Menu(menu::Input::Tick(now))));
        let more = [ticks, menu].into_iter().flatten();
        Subscription::batch([news, keys].into_iter().chain(more))
    })
    .settings(Settings {
        layer_settings: LayerShellSettings {
            start_mode: StartMode::Background,
            ..LayerShellSettings::default()
        },
        ..crate::window::settings()
    })
    .run()?;
    Ok(())
}

/// Uses the colors and the movement the user picked, in every window from now
/// on.
pub fn wear(look: &Look) {
    theme::set_accent(look.accent.0);
    crate::widgets::motion::allow(look.motion);
}

impl Windows {
    fn update(&mut self, message: Message) -> Task<Message> {
        let now = Instant::now();
        let input = match message {
            Message::Input(input) => input,
            Message::Menu(input) => {
                if self.menu_drawn.get() && !self.menu_told {
                    self.menu_told = true;
                    self.host.drawn(Drawn::Menu);
                }
                // Only a window that was drawn has a field to give focus to.
                let focus = self.wants_focus && self.menu_drawn.get();
                let task = self.menu(input, now);
                if focus && self.shell.is_menu_open() {
                    self.wants_focus = false;
                    return Task::batch([operation::focus(menu::PROMPT), task]);
                }
                return task;
            }
            Message::Key(id, key, modifiers) => {
                let is = |surface| self.open.get(&surface).is_some_and(|(open, _)| *open == id);
                if is(Surface::Menu) {
                    return self.menu(menu::Input::Key(key, modifiers), now);
                }
                if !is(Surface::Panel) || key != keyboard::Key::Named(Named::Escape) {
                    return Task::none();
                }
                Input::ClosePanel
            }
            Message::Lost => return iced::exit(),
            _ => return Task::none(),
        };
        let start_at = match &input {
            Input::News(News::OpenMenu(tool)) => *tool,
            Input::News(News::MenuBehind(tool)) => Some(*tool),
            _ => None,
        };
        let was_open = self.shell.is_menu_open();
        let was_joining = self.shell.joining.is_some();
        for order in self.shell.update(input, now) {
            self.host.act(order);
        }
        wear(&self.shell.config.look);
        let mut tasks = Vec::new();
        // One that waited behind a tool opens now that the tool is gone, so
        // the screen is free or is so in a moment.
        let waited = self.menu.is_some();
        if self.shell.is_menu_open() && !was_open && !self.host.claim_screen() && !waited {
            self.shell.close_menu();
        }
        if let Some(menu) = &mut self.menu {
            menu.tell(&self.shell.clock);
        }
        if self.shell.has_menu() {
            if self.menu.is_none() {
                self.menu_drawn.set(false);
                self.menu_told = false;
                let MenuContent {
                    hotkeys,
                    apps,
                    scale,
                } = self.host.menu();
                let content = Content {
                    windows: self.shell.open_windows(),
                    apps,
                    kept: self.shell.config.bar.pinned.clone(),
                    icons: self.shell.icons(),
                    clock: self.shell.clock.clone(),
                    scale,
                };
                self.menu = Some(Session::new(
                    self.shell.config.clone(),
                    hotkeys,
                    content,
                    start_at,
                ));
            }
            if self.shell.is_menu_open() && !was_open {
                self.wants_focus = true;
            }
        } else if self.menu.take().is_some() {
            self.host.free_screen();
        }
        if self.shell.joining.is_some() && !was_joining {
            tasks.push(operation::focus(view::PASSWORD));
        }
        tasks.insert(0, self.fit_screens());
        Task::batch(tasks)
    }

    fn menu(&mut self, input: menu::Input, now: Instant) -> Task<Message> {
        // While it only waits for a tool, a second Enter must not start two.
        if !self.shell.is_menu_open() && !matches!(input, menu::Input::Tick(_)) {
            return Task::none();
        }
        let Some(menu) = &mut self.menu else {
            return Task::none();
        };
        match menu.update(input) {
            menu::Outcome::Nothing => return Task::none(),
            menu::Outcome::Focus => return operation::focus(menu::PROMPT),
            menu::Outcome::Save(config) => {
                wear(&config.look);
                self.shell.config.clone_from(&config);
                self.host.act(Order::Save(config));
            }
            menu::Outcome::Close => {
                self.shell.close_menu();
                self.menu = None;
                self.host.free_screen();
            }
            menu::Outcome::Pick(picked) => {
                let covers = |tool: &ToolId| tool.covers_the_screen();
                if matches!(&picked, Picked::Tool(tool) if covers(tool)) {
                    self.shell.leave_menu(now);
                } else {
                    self.shell.close_menu();
                    self.menu = None;
                }
                let gone = self.fit_screens();
                // For the tool, which would not start otherwise.
                self.host.free_screen();
                self.host.act(match picked {
                    Picked::Window(id) => Order::Window(id, WindowAction::Activate),
                    Picked::Leave(how) => Order::Leave(how),
                    picked => Order::Start {
                        picked,
                        from_menu: true,
                    },
                });
                return gone;
            }
        }
        self.fit_screens()
    }

    /// Makes what is on the screens match what should be.
    fn fit_screens(&mut self) -> Task<Message> {
        let wanted = self.shell.surfaces();
        let mut tasks = Vec::new();
        self.open.retain(|surface, (id, spec)| {
            let stays = wanted
                .iter()
                .any(|(one, new)| one == surface && !new.needs_new(spec));
            if !stays {
                tasks.push(Message::RemoveWindow(*id));
            }
            stays
        });
        for (surface, new) in wanted {
            let Some((id, old)) = self.open.get_mut(&surface) else {
                let id = window::Id::unique();
                tasks.push(Message::NewLayerShell {
                    settings: new.settings(&surface),
                    id,
                });
                self.open.insert(surface, (id, new));
                continue;
            };
            let id = *id;
            if new.layer != old.layer {
                let layer = new.layer;
                tasks.push(Message::LayerChange { id, layer });
            }
            if new.size != old.size {
                let size = new.size;
                tasks.push(Message::SizeChange { id, size });
            }
            if new.margin != old.margin {
                let margin = new.margin;
                tasks.push(Message::MarginChange { id, margin });
            }
            if new.zone != old.zone {
                let zone_size = new.zone;
                tasks.push(Message::ExclusiveZoneChange { id, zone_size });
            }
            if new.keyboard != old.keyboard {
                let keyboard_interactivity = new.keyboard;
                tasks.push(Message::KeyboardInteractivityChange {
                    id,
                    keyboard_interactivity,
                });
            }
            *old = new;
        }
        Task::batch(tasks.into_iter().map(Task::done))
    }

    fn draw(&self, id: window::Id) -> Element<'_, Message> {
        let mut open = self.open.iter();
        let Some((surface, _)) = open.find(|(_, (open, _))| *open == id) else {
            return space().into();
        };
        match surface {
            Surface::Bar(monitor) => {
                if !self.bar_drawn.replace(true) {
                    self.host.drawn(Drawn::Bar);
                }
                view::bar(&self.shell, monitor).map(Message::Input)
            }
            Surface::Widgets(_, corner) => view::widgets(&self.shell, *corner).map(Message::Input),
            Surface::Panel => view::panel(&self.shell).map(Message::Input),
            Surface::Toasts => view::toasts(&self.shell).map(Message::Input),
            Surface::Menu => match &self.menu {
                Some(menu) => {
                    self.menu_drawn.set(true);
                    menu.view().map(Message::Menu)
                }
                None => space().into(),
            },
        }
    }
}

fn draw(windows: &Option<Windows>, id: window::Id) -> Element<'_, Message> {
    match windows {
        Some(windows) => windows.draw(id),
        None => space().into(),
    }
}

/// Passes on the news from the threads that bring it.
fn follow(feed: &Feed) -> impl iced::futures::Stream<Item = Message> + use<> {
    let news = feed.0.lock().unwrap_or_else(PoisonError::into_inner).take();
    stream::channel(
        64,
        move |mut output: iced::futures::channel::mpsc::Sender<Message>| async move {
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
        },
    )
}
