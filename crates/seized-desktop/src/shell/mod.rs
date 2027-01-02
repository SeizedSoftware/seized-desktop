//! The shell that stays: brings the window the news from the system, and does
//! what the user asks of it.

mod icons;
pub mod news;
pub mod watch;

use std::{
    collections::VecDeque,
    mem::discriminant,
    process::Child,
    sync::{
        Arc, Mutex, PoisonError,
        mpsc::{self, Receiver, Sender},
    },
    thread,
    time::Duration,
};

use desktop_capture::Capturer;
use desktop_core::{
    ShellConfig, ToolId,
    desk::Leave,
    timer::TimerStore,
    tools::{self, Tool},
};
use desktop_shell::{
    desk::DeskControl,
    network,
    notices::Notices,
    power,
    sound::{self, Device},
    tray::Tray,
};
use desktop_ui::{
    menu::Picked,
    shell::{self, Drawn, MenuContent, News, Order},
    toast::{self, Notice},
};

use crate::{
    apps,
    commands::{hotkey, menu},
    control::{self, Asker, Listener},
    error::Error,
    helper, lock,
    output::clipboard,
    single::{Lock, OVERLAY},
    timers::Timers,
};

/// Names the socket and the lock of the shell itself.
pub const SHELL: &str = "seized-desktop-shell";

/// What others can ask the shell. Each is a line on its socket.
pub mod says {
    /// Opens the menu, or closes it again. With a tool after it, at that tool.
    pub const MENU: &str = "menu";
    /// Puts the menu behind the window of the tool after it, so it is there
    /// when that window closes.
    pub const BEHIND: &str = "behind";
    /// The user did not go back after all.
    pub const FORGET: &str = "forget";
    /// The window of a tool is on the screen.
    pub const SHOWN: &str = "shown";
}

/// Shows the shell until it is stopped. `up` is called once the bar is there.
pub fn serve(up: impl Fn() + 'static) -> Result<(), Error> {
    let Some(_lock) = Lock::claim(SHELL)? else {
        return Ok(());
    };
    // A file that cannot be read must not leave the user without a bar.
    let config = ShellConfig::load().unwrap_or_else(|error| {
        eprintln!("seized-desktop: {error}");
        ShellConfig::default()
    });
    let (tell, news) = mpsc::channel();
    let askers = Askers::default();
    let _listener = Listener::start(SHELL, {
        let (tell, askers) = (tell.clone(), askers.clone());
        move |words, asker| {
            let Some(news) = heard(words) else {
                return;
            };
            if matches!(news, News::OpenMenu(_) | News::MenuBehind(_)) {
                askers.lock().push(asker);
            }
            let _ = tell.send(news);
        }
    })?;
    let sources = news::start(&config, &tell)?;
    let worker = work(tell, sources.tray, sources.look);
    let host = Host {
        desk: sources.desk,
        notices: sources.notices,
        worker,
        overlay: None,
        askers,
        up: Box::new(up),
    };
    Ok(shell::run(config, news, host)?)
}

fn heard(words: &str) -> Option<News> {
    let (word, rest) = words.split_once(' ').unwrap_or((words, ""));
    let tool = || by_slug(rest).map(|tool| tool.id);
    match word {
        says::MENU => Some(News::OpenMenu(tool())),
        says::BEHIND => Some(News::MenuBehind(tool()?)),
        says::FORGET => Some(News::ForgetMenu),
        says::SHOWN => Some(News::ToolShown),
        _ => None,
    }
}

fn by_slug(slug: &str) -> Option<&'static Tool> {
    tools::ALL.iter().find(|tool| tool.slug() == slug)
}

/// Those who wait until the menu is on the screen.
#[derive(Clone, Default)]
struct Askers(Arc<Mutex<Vec<Asker>>>);

impl Askers {
    fn lock(&self) -> std::sync::MutexGuard<'_, Vec<Asker>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

struct Host {
    desk: DeskControl,
    notices: Option<Notices>,
    worker: Sender<Order>,
    /// Held while the menu is open, so a hotkey does not open a tool over it.
    overlay: Option<Lock>,
    askers: Askers,
    up: Box<dyn Fn()>,
}

impl shell::Host for Host {
    fn act(&mut self, order: Order) {
        match order {
            Order::Window(id, action) => self.desk.window(id, action),
            Order::Workspace(id) => self.desk.open_workspace(id),
            Order::Answer(id, key) => {
                if let Some(notices) = &self.notices {
                    notices.answer(id, &key);
                }
            }
            Order::Gone(id, why) => {
                if let Some(notices) = &self.notices {
                    notices.gone(id, why);
                }
            }
            order => {
                // The worker only ends with the program.
                let _ = self.worker.send(order);
            }
        }
    }

    fn claim_screen(&mut self) -> bool {
        // When it cannot be known, the menu opens.
        let Ok(lock) = Lock::claim(OVERLAY) else {
            return true;
        };
        self.overlay = lock;
        self.overlay.is_some()
    }

    fn free_screen(&mut self) {
        self.overlay = None;
    }

    fn menu(&mut self) -> MenuContent {
        MenuContent {
            monitors: Capturer::connect().map_or_else(|_| Vec::new(), |one| one.monitors()),
            hotkeys: hotkey::store(),
            apps: menu::listed(&apps::installed()),
        }
    }

    fn drawn(&self, what: Drawn) {
        match what {
            Drawn::Bar => (self.up)(),
            Drawn::Menu => self.askers.lock().clear(),
        }
    }
}

/// Does, in order and away from the window, what may take a moment.
fn work(tell: Sender<News>, tray: Option<Arc<Tray>>, look: Sender<()>) -> Sender<Order> {
    let (orders, from) = mpsc::channel();
    let to_do = Orders {
        from,
        waiting: VecDeque::new(),
    };
    thread::spawn(move || {
        for order in to_do {
            let result = act(order, &tell, tray.as_deref(), &look);
            if let Err(problem) = result {
                let _ = tell.send(News::Problem(problem));
            }
        }
    });
    orders
}

/// The orders, in turn.
struct Orders {
    from: Receiver<Order>,
    waiting: VecDeque<Order>,
}

impl Iterator for Orders {
    type Item = Order;

    /// Of a slider that is dragged, only the last place counts.
    fn next(&mut self) -> Option<Order> {
        if self.waiting.is_empty() {
            self.waiting.push_back(self.from.recv().ok()?);
        }
        self.waiting.extend(self.from.try_iter());
        let mut order = self.waiting.pop_front()?;
        let slides = matches!(
            order,
            Order::Speaker(_) | Order::Microphone(_) | Order::Brightness(_)
        );
        while slides
            && let Some(later) = self.waiting.front()
            && discriminant(later) == discriminant(&order)
        {
            order = self.waiting.pop_front()?;
        }
        Some(order)
    }
}

fn act(
    order: Order,
    tell: &Sender<News>,
    tray: Option<&Tray>,
    look: &Sender<()>,
) -> Result<(), String> {
    let text = |error: Error| error.to_string();
    match order {
        // Done already, without waiting.
        Order::Window(..) | Order::Workspace(_) | Order::Answer(..) | Order::Gone(..) => {}
        Order::TrayClick(id) => {
            if let Some(tray) = tray
                && !tray.activate(&id)
            {
                let _ = tell.send(News::OnlyMenu(id));
            }
        }
        Order::TraySecond(id) => {
            if let Some(tray) = tray {
                tray.activate_second(&id);
            }
        }
        Order::TrayMenu(id) => {
            let entries = tray.map_or_else(Vec::new, |tray| tray.menu(&id));
            let _ = tell.send(News::TrayMenu(id, entries));
        }
        Order::TrayChoose(id, entry) => {
            if let Some(tray) = tray {
                tray.choose(&id, entry);
            }
        }
        Order::Speaker(level) => sound::set_volume(Device::Speaker, level),
        Order::MuteSpeaker(muted) => sound::mute(Device::Speaker, muted),
        Order::Microphone(level) => sound::set_volume(Device::Microphone, level),
        Order::MuteMicrophone(muted) => sound::mute(Device::Microphone, muted),
        Order::Brightness(level) => power::set_brightness(level),
        Order::Wireless(on) => {
            network::turn_wireless(on)?;
            let _ = look.send(());
        }
        Order::LookAround => {
            let _ = look.send(());
        }
        Order::Join(name, password) => {
            network::join(&name, password.as_deref())?;
            let _ = look.send(());
        }
        Order::StopTimer(id) => {
            let timers = Timers::open().map_err(Error::Timers).map_err(text)?;
            timers.cancel(&id)?;
        }
        Order::Save(config) => config.save().map_err(|error| error.to_string())?,
        Order::Start { picked, from_menu } => start(picked, from_menu).map_err(text)?,
        Order::Leave(how) => leave(how).map_err(text)?,
    }
    Ok(())
}

/// Starts what was picked as a program of its own: what goes wrong there does
/// not touch the shell, and its memory is free again when it closes.
fn start(picked: Picked, from_menu: bool) -> Result<(), Error> {
    match picked {
        Picked::Tool(id) => start_tool(id, from_menu).map_err(Error::OpenApp),
        Picked::App(id) => match id.strip_prefix(menu::MINE) {
            Some(slug) => own(&["tool", slug]).map_err(Error::OpenApp),
            None => apps::start(&apps::installed(), &id).map_err(Error::OpenApp),
        },
        Picked::Leave(how) => leave(how),
        // Comes as an order for the window itself.
        Picked::Window(_) => Ok(()),
        Picked::Answer(answer) => {
            clipboard::copy_text(&answer)?;
            own(&["say", &format!("Copied {answer}")]).map_err(Error::OpenApp)
        }
    }
}

/// Lock, sleep or end the session. Locking is ours when the user chose that.
pub fn leave(how: Leave) -> Result<(), Error> {
    if how == Leave::Lock && ShellConfig::load().is_ok_and(|one| one.desktop.lock) {
        return own(&[lock::LOCK_COMMAND]).map_err(Error::LockScreen);
    }
    power::leave(how).map_err(Error::Said)
}

fn start_tool(id: ToolId, from_menu: bool) -> std::io::Result<()> {
    let Some(tool) = tools::ALL.iter().find(|tool| tool.id == id) else {
        return Ok(());
    };
    let mut arguments: Vec<&str> = tool.slug().split(' ').collect();
    if from_menu {
        arguments.extend(["--from-menu", tool.slug()]);
    }
    own(&arguments)
}

fn own(arguments: &[&str]) -> std::io::Result<()> {
    let child: Child = helper::command(arguments)?.spawn()?;
    helper::forget(child);
    Ok(())
}

/// Shows a message that came from the shell, in a window of its own.
pub fn say(words: &str) -> Result<(), Error> {
    Ok(toast::say(Notice::new(words, ""))?)
}

/// For a tool that the shell's menu started: tells the shell when its window
/// is there, and when the user goes back.
pub fn belong_to_menu(slug: &'static str) {
    desktop_ui::window::when_shown(|| {
        control::send(SHELL, says::SHOWN);
    });
    desktop_ui::back::offer(true);
    desktop_ui::back::when_asked(move || {
        // This window stays until the menu is there, so nothing flashes.
        let words = format!("{} {slug}", says::BEHIND);
        control::ask(SHELL, &words, Duration::from_millis(400));
    });
}

/// The same tool ended.
pub fn left_tool(slug: &str) {
    let words = if desktop_ui::back::take() {
        format!("{} {slug}", says::MENU)
    } else {
        says::FORGET.to_owned()
    };
    control::send(SHELL, &words);
}

/// The name of a tool as in `--from-menu`, when there is such a tool.
pub fn slug(words: &str) -> Option<&'static str> {
    by_slug(words).map(Tool::slug)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_socket_understands_what_tools_say() {
        assert!(matches!(heard("menu"), Some(News::OpenMenu(None))));
        assert!(matches!(
            heard("menu settings"),
            Some(News::OpenMenu(Some(ToolId::Settings)))
        ));
        assert!(matches!(
            heard("behind shot region"),
            Some(News::MenuBehind(ToolId::CaptureRegion))
        ));
        assert!(heard("behind nothing").is_none());
        assert!(heard("").is_none());
    }

    #[test]
    fn of_a_dragged_slider_only_the_last_place_counts() {
        let (orders, from) = mpsc::channel();
        for order in [
            Order::Speaker(0.1),
            Order::Speaker(0.2),
            Order::MuteSpeaker(true),
            Order::Speaker(0.3),
        ] {
            orders.send(order).unwrap();
        }
        drop(orders);
        let to_do = Orders {
            from,
            waiting: VecDeque::new(),
        };
        let all: Vec<_> = to_do.collect();
        assert_eq!(
            all,
            [
                Order::Speaker(0.2),
                Order::MuteSpeaker(true),
                Order::Speaker(0.3)
            ]
        );
    }
}
