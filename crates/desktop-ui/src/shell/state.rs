//! What the shell remembers and how it reacts. Draws nothing and calls
//! nothing, so all of it is tested without a screen.

use std::{
    collections::HashMap,
    time::{Duration, Instant, SystemTime},
};

use desktop_core::{
    ShellConfig, ToolId,
    desk::{
        self, AccessPoint, Clock, DEFAULT_ACTION, Desk, Gone, Leave, Network, Notice, Program,
        TrayEntry, TrayItem, Urgency, Vitals, Window, WindowAction,
    },
    search::Open,
    shell::{Corner, Edge, Part, Screens, WidgetKind},
    timer::Timer,
};
use iced::Point;
use iced_layershell::reexport::{Anchor, KeyboardInteractivity, Layer};

use super::surface::{Spec, Surface, along, corner, margin_from};
use crate::{icons::Picture, menu::Picked, widgets::motion::Spring};

/// How long a notice shows when its program does not say.
const READ: Duration = Duration::from_secs(6);
/// A program can ask for less or more, within reason.
const LONGEST: Duration = Duration::from_secs(30);
/// More at once would cover the screen. The rest waits in the list.
pub const TOASTS: usize = 4;
/// How many notices are kept.
const KEPT: usize = 100;
/// Before the bar hides again, once the pointer has left it.
const LINGER: Duration = Duration::from_millis(450);
/// What stays on screen of a hidden bar, to find it back with.
const PEEK: u32 = 2;
/// How long the menu waits for a tool's window before it closes anyway.
const PATIENCE: Duration = Duration::from_millis(1500);
/// Between the first picture of that window and the moment it is surely on
/// the screen.
const COVERED: Duration = Duration::from_millis(80);
pub const TOAST_SIZE: (u32, u32) = (420, 112);
pub const WIDGET_WIDTH: u32 = 300;
pub const FRAME: Duration = Duration::from_millis(16);

/// What the system and the user's files tell.
#[derive(Debug, Clone)]
pub enum News {
    Monitors(Vec<String>),
    Desk(Desk),
    Programs(Vec<Program>),
    Tray(Vec<TrayItem>),
    TrayMenu(String, Vec<TrayEntry>),
    Notice(Box<Notice>),
    TakenBack(u32),
    Vitals(Box<Vitals>),
    /// Whether the wireless card is on, when there is one, and what is in reach.
    Wireless(Option<bool>, Vec<AccessPoint>),
    Clock(Clock),
    Timers(Vec<Timer>),
    /// The first lines of the latest notes.
    Notes(Vec<String>),
    Config(Box<ShellConfig>),
    /// Somebody asked for the menu, or to go back to it at a tool.
    OpenMenu(Option<ToolId>),
    /// The user may go back from this tool. The menu gets ready behind its
    /// window.
    MenuBehind(ToolId),
    /// The user did not go back.
    ForgetMenu,
    /// The window of a tool is on the screen.
    ToolShown,
    /// A tray icon that does nothing but open its menu.
    OnlyMenu(String),
    /// Something the user asked for did not work.
    Problem(String),
}

/// What the user wants from the system.
#[derive(Debug, Clone, PartialEq)]
pub enum Order {
    Window(u64, WindowAction),
    Workspace(u64),
    TrayClick(String),
    TraySecond(String),
    TrayMenu(String),
    TrayChoose(String, i32),
    Answer(u32, String),
    Gone(u32, Gone),
    Speaker(f32),
    MuteSpeaker(bool),
    Microphone(f32),
    MuteMicrophone(bool),
    Brightness(f32),
    Wireless(bool),
    LookAround,
    Join(String, Option<String>),
    StopTimer(String),
    Save(Box<ShellConfig>),
    Start { picked: Picked, from_menu: bool },
    Leave(Leave),
}

/// What can open from the bar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Panel {
    Calendar,
    Controls,
    Notices,
    Tray(String),
    Window(u64),
    Pinned(String),
}

#[derive(Debug, Clone)]
pub enum Input {
    News(News),
    Tick(Instant),
    /// The pointer moved on the bar of this monitor, or left it.
    OnBar(String, Point),
    OffBar(String),
    OnToasts(bool),
    Open(Panel, String),
    ClosePanel,
    Window(u64),
    WindowDo(u64, WindowAction),
    PinWindow(u64),
    Unpin(String),
    Workspace(u64),
    /// The wheel over the workspaces: back is negative.
    NextWorkspace(String, isize),
    Pinned(String),
    TrayClick(String, String),
    TraySecond(String),
    TrayChoose(String, i32),
    Notice(u32),
    Answer(u32, String),
    Dismiss(u32),
    DismissAll,
    Quiet,
    Speaker(f32),
    MuteSpeaker,
    Microphone(f32),
    MuteMicrophone,
    Brightness(f32),
    Wireless,
    /// A network was picked.
    Network(String),
    Password(String),
    Join,
    StopTimer(String),
    Month(i32),
    Leave(Leave),
    Start(Picked),
    OpenMenu,
}

pub struct Kept {
    pub notice: Notice,
    pub picture: Picture,
    /// Until when it shows by itself. `None` once it only is in the list.
    until: Option<Instant>,
}

/// Where the pointer is on a bar, and how far the bar is out of sight.
struct Hiding {
    /// From 0 for visible to 1 for hidden.
    away: Spring,
    left: Option<Instant>,
}

pub struct Shell {
    pub config: ShellConfig,
    monitors: Vec<String>,
    pub desk: Desk,
    programs: Vec<Program>,
    pictures: HashMap<String, Picture>,
    pub tray: Vec<(TrayItem, Picture)>,
    pub tray_menu: Vec<TrayEntry>,
    notices: Vec<Kept>,
    /// Since the list was last opened.
    pub unread: usize,
    pub vitals: Vitals,
    pub wireless: Option<bool>,
    pub networks: Vec<AccessPoint>,
    /// The network that is being joined, and its password so far.
    pub joining: Option<(String, String)>,
    pub clock: Clock,
    /// The month the calendar shows, in months from this one.
    pub month: i32,
    pub timers: Vec<Timer>,
    pub notes: Vec<String>,
    pub panel: Option<(Panel, String)>,
    /// Along the bar, where the panel was asked for.
    pub panel_at: f32,
    /// A final step, waiting for a second click.
    pub sure: Option<Leave>,
    pub problem: Option<String>,
    hiding: HashMap<String, Hiding>,
    pointer: Point,
    reads_toasts: bool,
    last: Option<Instant>,
    menu: MenuState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MenuState {
    Closed,
    Open,
    /// Shown until the window of the tool it started covers it, but no longer
    /// than this.
    Leaving(Instant),
    /// Behind the window of a tool, which may go back to it.
    Behind,
}

impl Shell {
    pub fn new(config: ShellConfig) -> Self {
        Self {
            config,
            monitors: Vec::new(),
            desk: Desk::default(),
            programs: Vec::new(),
            pictures: HashMap::new(),
            tray: Vec::new(),
            tray_menu: Vec::new(),
            notices: Vec::new(),
            unread: 0,
            vitals: Vitals::default(),
            wireless: None,
            networks: Vec::new(),
            joining: None,
            clock: Clock::default(),
            month: 0,
            timers: Vec::new(),
            notes: Vec::new(),
            panel: None,
            panel_at: 0.0,
            sure: None,
            problem: None,
            hiding: HashMap::new(),
            pointer: Point::ORIGIN,
            reads_toasts: false,
            last: None,
            menu: MenuState::Closed,
        }
    }

    pub fn update(&mut self, input: Input, now: Instant) -> Vec<Order> {
        let mut orders = Vec::new();
        match input {
            Input::News(news) => return self.news(news, now),
            Input::Tick(now) => return self.tick(now),
            Input::OnBar(monitor, at) => {
                self.pointer = at;
                let hiding = self.hiding(&monitor);
                hiding.left = None;
                hiding.away.target = 0.0;
            }
            Input::OffBar(monitor) => self.hiding(&monitor).left = Some(now),
            Input::OnToasts(on) => {
                self.reads_toasts = on;
                // Time to read the rest starts again when the pointer leaves.
                for kept in &mut self.notices {
                    if let Some(until) = &mut kept.until {
                        *until = (*until).max(now + Duration::from_secs(2));
                    }
                }
            }
            Input::Open(panel, monitor) => {
                let wanted = (panel, monitor);
                if self.panel.as_ref() == Some(&wanted) {
                    self.close();
                    return orders;
                }
                self.close();
                self.panel_at = if self.config.bar.edge.is_upright() {
                    self.pointer.y
                } else {
                    self.pointer.x
                };
                match &wanted.0 {
                    Panel::Notices => {
                        self.unread = 0;
                        for kept in &mut self.notices {
                            kept.until = None;
                        }
                    }
                    Panel::Controls => orders.push(Order::LookAround),
                    Panel::Tray(id) => orders.push(Order::TrayMenu(id.clone())),
                    _ => {}
                }
                self.panel = Some(wanted);
            }
            Input::ClosePanel => self.close(),
            Input::Window(id) => {
                self.close();
                let window = self.window(id);
                let action = match window {
                    // A click on the one in front puts it away, and brings it
                    // back.
                    Some(window) if window.is_active && !window.is_minimized => {
                        WindowAction::Minimize
                    }
                    _ => WindowAction::Activate,
                };
                orders.push(Order::Window(id, action));
            }
            Input::WindowDo(id, action) => {
                self.close();
                orders.push(Order::Window(id, action));
            }
            Input::PinWindow(id) => {
                let program = self.window(id).and_then(|window| self.program(&window.app));
                if let Some(id) = program.map(|program| program.id.clone()) {
                    let pinned = !self.config.bar.pinned.contains(&id);
                    self.config.bar.pin(&id, pinned);
                    orders.push(self.save());
                }
                self.close();
            }
            Input::Unpin(id) => {
                self.config.bar.pin(&id, false);
                self.close();
                orders.push(self.save());
            }
            Input::Workspace(id) => {
                self.close();
                orders.push(Order::Workspace(id));
            }
            Input::NextWorkspace(monitor, by) => {
                let all: Vec<_> = self.desk.workspaces_on(&monitor).collect();
                let now = all.iter().position(|one| one.is_active);
                let next = now.and_then(|now| all.get(now.checked_add_signed(by)?));
                orders.extend(next.map(|one| Order::Workspace(one.id)));
            }
            Input::Pinned(id) => {
                self.close();
                orders.push(start(pinned(&id)));
            }
            Input::TrayClick(id, monitor) => {
                let item = self.tray.iter().find(|(item, _)| item.id == id);
                if item.is_some_and(|(item, _)| item.only_menu) {
                    return self.update(Input::Open(Panel::Tray(id), monitor), now);
                }
                self.close();
                orders.push(Order::TrayClick(id));
            }
            Input::TraySecond(id) => orders.push(Order::TraySecond(id)),
            Input::TrayChoose(id, entry) => {
                self.close();
                orders.push(Order::TrayChoose(id, entry));
            }
            Input::Notice(id) => {
                let found = self.notices.iter().find(|kept| kept.notice.id == id);
                let has_default = found.is_some_and(|kept| {
                    let mut actions = kept.notice.actions.iter();
                    actions.any(|(key, _)| key == DEFAULT_ACTION)
                });
                if has_default {
                    orders.push(Order::Answer(id, DEFAULT_ACTION.to_owned()));
                }
                self.drop_notice(id, Gone::Dismissed, &mut orders);
                self.close();
            }
            Input::Answer(id, key) => {
                orders.push(Order::Answer(id, key));
                self.drop_notice(id, Gone::Dismissed, &mut orders);
            }
            Input::Dismiss(id) => self.drop_notice(id, Gone::Dismissed, &mut orders),
            Input::DismissAll => {
                for id in self
                    .notices
                    .iter()
                    .map(|kept| kept.notice.id)
                    .collect::<Vec<_>>()
                {
                    self.drop_notice(id, Gone::Dismissed, &mut orders);
                }
            }
            Input::Quiet => {
                self.config.notices.quiet ^= true;
                orders.push(self.save());
            }
            // Shown at once; the system confirms it a moment later.
            Input::Speaker(level) => {
                let muted = self.vitals.speaker.is_some_and(|one| one.is_muted);
                if let Some(speaker) = &mut self.vitals.speaker {
                    speaker.level = level;
                    speaker.is_muted = false;
                }
                if muted {
                    orders.push(Order::MuteSpeaker(false));
                }
                orders.push(Order::Speaker(level));
            }
            Input::MuteSpeaker => {
                if let Some(speaker) = &mut self.vitals.speaker {
                    speaker.is_muted ^= true;
                    orders.push(Order::MuteSpeaker(speaker.is_muted));
                }
            }
            Input::Microphone(level) => {
                if let Some(microphone) = &mut self.vitals.microphone {
                    microphone.level = level;
                }
                orders.push(Order::Microphone(level));
            }
            Input::MuteMicrophone => {
                if let Some(microphone) = &mut self.vitals.microphone {
                    microphone.is_muted ^= true;
                    orders.push(Order::MuteMicrophone(microphone.is_muted));
                }
            }
            Input::Brightness(level) => {
                self.vitals.brightness = Some(level);
                orders.push(Order::Brightness(level));
            }
            Input::Wireless => {
                let on = !self.wireless.unwrap_or(false);
                self.wireless = Some(on);
                orders.push(Order::Wireless(on));
            }
            Input::Network(name) => {
                self.problem = None;
                let point = self.networks.iter().find(|one| one.name == name);
                match point {
                    Some(one) if one.is_connected => {}
                    Some(one) if one.is_known || one.is_open => {
                        orders.push(Order::Join(name, None));
                    }
                    _ => self.joining = Some((name, String::new())),
                }
            }
            Input::Password(password) => {
                if let Some((_, typed)) = &mut self.joining {
                    *typed = password;
                }
            }
            Input::Join => {
                // The shortest password such a network can have.
                let is_long = |(_, password): &mut (String, String)| password.len() >= 8;
                if let Some((name, password)) = self.joining.take_if(is_long) {
                    orders.push(Order::Join(name, Some(password)));
                } else if self.joining.is_some() {
                    self.problem = Some("The password has at least 8 letters".to_owned());
                }
            }
            Input::StopTimer(id) => {
                self.timers.retain(|timer| timer.id != id);
                orders.push(Order::StopTimer(id));
            }
            Input::Month(by) => {
                self.month = if by == 0 { 0 } else { self.month + by };
            }
            Input::Leave(how) => {
                if how.is_final() && self.sure != Some(how) {
                    self.sure = Some(how);
                } else {
                    self.close();
                    orders.push(Order::Leave(how));
                }
            }
            Input::Start(picked) => {
                self.close();
                orders.push(start(picked));
            }
            Input::OpenMenu => {
                self.close();
                self.toggle_menu();
            }
        }
        orders
    }

    fn news(&mut self, news: News, now: Instant) -> Vec<Order> {
        let mut orders = Vec::new();
        match news {
            News::Monitors(monitors) => {
                self.hiding.retain(|name, _| monitors.contains(name));
                let gone = |(_, monitor): &mut (Panel, String)| !monitors.contains(monitor);
                self.panel.take_if(gone);
                self.monitors = monitors;
            }
            News::Desk(desk) => {
                self.desk = desk;
                if let Some((Panel::Window(id), _)) = self.panel
                    && self.window(id).is_none()
                {
                    self.close();
                }
            }
            News::Programs(programs) => {
                self.pictures = programs
                    .iter()
                    .map(|one| (one.id.clone(), Picture::new(&one.icon, &one.name)))
                    .collect();
                self.programs = programs;
            }
            News::Tray(items) => {
                self.tray = items
                    .into_iter()
                    .map(|item| {
                        let old = self.tray.iter().find(|(old, _)| old.icon == item.icon);
                        let picture = old
                            .filter(|(old, _)| old.title == item.title)
                            .map(|(_, picture)| picture.clone());
                        let picture =
                            picture.unwrap_or_else(|| Picture::new(&item.icon, &item.title));
                        (item, picture)
                    })
                    .collect();
            }
            News::TrayMenu(id, entries) => {
                if matches!(&self.panel, Some((Panel::Tray(open), _)) if *open == id) {
                    self.tray_menu = entries;
                }
            }
            News::Notice(notice) => self.notice(*notice, now, &mut orders),
            News::TakenBack(id) => self.drop_notice(id, Gone::TakenBack, &mut orders),
            News::Vitals(vitals) => self.vitals = *vitals,
            News::Wireless(on, networks) => {
                self.wireless = on;
                self.networks = networks;
            }
            News::Clock(clock) => self.clock = clock,
            News::Timers(timers) => self.timers = timers,
            News::Notes(notes) => self.notes = notes,
            News::Config(config) => self.config = *config,
            News::OpenMenu(Some(_)) => {
                self.close();
                self.menu = MenuState::Open;
            }
            News::OpenMenu(None) => {
                self.close();
                self.toggle_menu();
            }
            News::MenuBehind(_) => {
                if self.menu == MenuState::Closed {
                    self.menu = MenuState::Behind;
                }
            }
            // Also from a tool that ended before it had a window.
            News::ForgetMenu => {
                if matches!(self.menu, MenuState::Behind | MenuState::Leaving(_)) {
                    self.menu = MenuState::Closed;
                }
            }
            News::ToolShown => {
                if matches!(self.menu, MenuState::Leaving(_)) {
                    self.menu = MenuState::Leaving(now + COVERED);
                }
            }
            News::OnlyMenu(id) => {
                if let Some((item, _)) = self.tray.iter_mut().find(|(item, _)| item.id == id) {
                    item.only_menu = true;
                    if let Some(monitor) = main(&self.monitors).cloned() {
                        return self.update(Input::Open(Panel::Tray(id), monitor), now);
                    }
                }
            }
            News::Problem(problem) => self.problem = Some(problem),
        }
        orders
    }

    fn notice(&mut self, notice: Notice, now: Instant, orders: &mut Vec<Order>) {
        let muted = &self.config.notices.muted;
        if muted
            .iter()
            .any(|app| app.eq_ignore_ascii_case(&notice.app))
        {
            orders.push(Order::Gone(notice.id, Gone::Dismissed));
            return;
        }
        let is_critical = notice.urgency == Urgency::Critical;
        let list_is_open = matches!(self.panel, Some((Panel::Notices, _)));
        let shows = is_critical || (!self.config.notices.quiet && !list_is_open);
        let time = match notice.time {
            _ if is_critical => None,
            Some(Duration::MAX) => None,
            time => Some(time.map_or(READ, |time| time.clamp(READ / 3, LONGEST))),
        };
        // Without an end it shows for as long as a session can last.
        let forever = Duration::from_secs(365 * 24 * 3600);
        let until = shows.then(|| now + time.unwrap_or(forever));
        let entry = notice.entry.as_deref().unwrap_or(&notice.app);
        let picture = match &notice.icon {
            desk::Icon::None | desk::Icon::Named(_) => self
                .program(entry)
                .and_then(|program| self.pictures.get(&program.id))
                .cloned(),
            _ => None,
        };
        let picture = picture.unwrap_or_else(|| Picture::new(&notice.icon, &notice.app));
        let kept = Kept {
            notice,
            picture,
            until,
        };
        let mut all = self.notices.iter_mut();
        match all.find(|one| one.notice.id == kept.notice.id) {
            // Other words for the same one, such as a download that goes on.
            Some(old) => *old = kept,
            None => {
                self.notices.insert(0, kept);
                if !list_is_open {
                    self.unread += 1;
                }
            }
        }
        if let Some(oldest) = self.notices.get(KEPT) {
            self.drop_notice(oldest.notice.id, Gone::Expired, orders);
        }
    }

    fn drop_notice(&mut self, id: u32, why: Gone, orders: &mut Vec<Order>) {
        let before = self.notices.len();
        self.notices.retain(|kept| kept.notice.id != id);
        if self.notices.len() < before {
            self.unread = self.unread.min(self.notices.len());
            orders.push(Order::Gone(id, why));
        }
    }

    fn tick(&mut self, now: Instant) -> Vec<Order> {
        let mut orders = Vec::new();
        // After a rest, a long gap is the first frame of a new movement.
        let elapsed = self.last.map_or(FRAME, |last| {
            now.saturating_duration_since(last).min(FRAME * 2)
        });
        self.last = Some(now);
        let moves = self.config.look.motion;
        let busy = self.panel.as_ref().map(|(_, monitor)| monitor.clone());
        for (monitor, hiding) in &mut self.hiding {
            let is_over = hiding.left.is_some_and(|left| now >= left + LINGER);
            if is_over && busy.as_ref() != Some(monitor) {
                hiding.left = None;
                hiding.away.target = 1.0;
            }
            if moves {
                hiding.away.step(elapsed);
            } else {
                hiding.away.snap();
            }
        }
        if !self.reads_toasts {
            let over = |kept: &Kept| kept.until.is_some_and(|until| now >= until);
            let mut passing = Vec::new();
            for kept in &mut self.notices {
                if over(kept) {
                    kept.until = None;
                    if kept.notice.is_transient {
                        passing.push(kept.notice.id);
                    }
                }
            }
            for id in passing {
                self.drop_notice(id, Gone::Expired, &mut orders);
            }
        }
        if matches!(self.menu, MenuState::Leaving(until) if now >= until) {
            self.menu = MenuState::Closed;
        }
        orders
    }

    /// Whether something changes by itself soon, and how soon to look.
    pub fn next_tick(&self) -> Option<Duration> {
        if self.hiding.values().any(|one| !one.away.is_settled()) {
            return Some(FRAME);
        }
        let waits = self.hiding.values().any(|one| one.left.is_some())
            || matches!(self.menu, MenuState::Leaving(_))
            || self.toasts().next().is_some();
        waits.then_some(Duration::from_millis(100))
    }

    fn close(&mut self) {
        self.panel = None;
        self.sure = None;
        self.joining = None;
        self.problem = None;
        self.month = 0;
        self.tray_menu.clear();
    }

    fn save(&self) -> Order {
        Order::Save(Box::new(self.config.clone()))
    }

    fn hiding(&mut self, monitor: &str) -> &mut Hiding {
        self.hiding
            .entry(monitor.to_owned())
            .or_insert_with(|| Hiding {
                away: Spring::new(1.0, 26.0, 20.0),
                left: None,
            })
    }

    pub fn window(&self, id: u64) -> Option<&Window> {
        self.desk.windows.iter().find(|window| window.id == id)
    }

    pub fn program(&self, app: &str) -> Option<&Program> {
        desk::program(&self.programs, app)
    }

    /// As the menu lists them.
    pub fn open_windows(&self) -> Vec<Open> {
        let windows = self.desk.windows.iter();
        windows
            .map(|window| {
                let program = self.program(&window.app);
                let app = program.map_or(&window.app, |program| &program.name).clone();
                let has_title = !window.title.trim().is_empty();
                let title = if has_title { &window.title } else { &app }.clone();
                Open {
                    id: window.id,
                    title,
                    app,
                    program: program.map_or_else(String::new, |program| program.id.clone()),
                }
            })
            .collect()
    }

    /// The pictures of all programs, by id.
    pub fn icons(&self) -> HashMap<String, desk::Icon> {
        let programs = self.programs.iter();
        programs
            .map(|program| (program.id.clone(), program.icon.clone()))
            .collect()
    }

    pub fn program_by_id(&self, id: &str) -> Option<&Program> {
        self.programs.iter().find(|program| program.id == id)
    }

    /// The picture of the program a window belongs to.
    pub fn picture(&self, window: &Window) -> Picture {
        let program = self.program(&window.app);
        let picture = program.and_then(|program| self.pictures.get(&program.id));
        let name = if window.app.is_empty() {
            &window.title
        } else {
            window.app.rsplit('.').next().unwrap_or(&window.app)
        };
        picture
            .cloned()
            .unwrap_or_else(|| Picture::new(&desk::Icon::None, name))
    }

    pub fn picture_of(&self, program: &str) -> Option<&Picture> {
        self.pictures.get(program)
    }

    pub fn notices(&self) -> &[Kept] {
        &self.notices
    }

    /// The notices that show by themselves, newest first.
    pub fn toasts(&self) -> impl Iterator<Item = &Kept> {
        let shown = self.notices.iter().filter(|kept| kept.until.is_some());
        shown.take(TOASTS)
    }

    fn toggle_menu(&mut self) {
        self.menu = match self.menu {
            MenuState::Open => MenuState::Closed,
            _ => MenuState::Open,
        };
    }

    /// Whether the user can pick something from it.
    pub fn is_menu_open(&self) -> bool {
        self.menu == MenuState::Open
    }

    /// Whether the menu is on a screen, also when it only waits there.
    pub fn has_menu(&self) -> bool {
        self.menu != MenuState::Closed
    }

    pub fn close_menu(&mut self) {
        self.menu = MenuState::Closed;
    }

    /// Keeps the menu on screen until the tool's own window covers it, so the
    /// desktop does not flash between the two.
    pub fn leave_menu(&mut self, now: Instant) {
        self.menu = MenuState::Leaving(now + PATIENCE);
    }

    /// The bars show on these monitors.
    fn bar_monitors(&self) -> Vec<&String> {
        match self.config.bar.screens {
            Screens::All => self.monitors.iter().collect(),
            Screens::Main => main(&self.monitors).into_iter().collect(),
        }
    }

    /// What should be on the screens now.
    pub fn surfaces(&self) -> Vec<(Surface, Spec)> {
        let mut all = Vec::new();
        let bar = &self.config.bar;
        let size = bar.thickness();
        for monitor in self.bar_monitors() {
            let away = match self.hiding.get(monitor) {
                _ if !bar.autohide => 0.0,
                Some(hiding) => hiding.away.value.clamp(0.0, 1.0),
                None => 1.0,
            };
            let hidden = (away * (size - PEEK) as f32).round() as i32;
            all.push((
                Surface::Bar(monitor.clone()),
                Spec {
                    monitor: Some(monitor.clone()),
                    layer: Layer::Top,
                    anchor: along(bar.edge),
                    size: if bar.edge.is_upright() {
                        (size, 0)
                    } else {
                        (0, size)
                    },
                    margin: margin_from(bar.edge, -hidden),
                    zone: if bar.autohide { 0 } else { size as i32 },
                    keyboard: KeyboardInteractivity::None,
                    is_glass: false,
                },
            ));
        }
        for place in Corner::ALL {
            let height = self
                .widgets(place)
                .map(|kind| self.widget_height(kind))
                .sum();
            let Some(monitor) = main(&self.monitors).filter(|_| height > 0) else {
                continue;
            };
            all.push((
                Surface::Widgets(monitor.clone(), place),
                Spec {
                    monitor: Some(monitor.clone()),
                    layer: Layer::Bottom,
                    anchor: corner(place),
                    size: (WIDGET_WIDTH, height),
                    margin: (24, 24, 24, 24),
                    zone: 0,
                    keyboard: KeyboardInteractivity::None,
                    is_glass: false,
                },
            ));
        }
        if let Some((_, monitor)) = &self.panel {
            all.push((
                Surface::Panel,
                Spec {
                    monitor: Some(monitor.clone()),
                    layer: Layer::Overlay,
                    anchor: Anchor::all(),
                    size: (0, 0),
                    margin: (0, 0, 0, 0),
                    // Beside the bar, so that stays within reach.
                    zone: 0,
                    keyboard: KeyboardInteractivity::Exclusive,
                    is_glass: false,
                },
            ));
        }
        let toasts = self.toasts().count() as u32;
        if toasts > 0 {
            all.push((
                Surface::Toasts,
                Spec {
                    monitor: main(&self.monitors).cloned(),
                    layer: Layer::Overlay,
                    // Away from the bar, unless that is at the top.
                    anchor: Anchor::Top | Anchor::Right,
                    size: (TOAST_SIZE.0, toasts * TOAST_SIZE.1),
                    margin: (12, 12, 12, 12),
                    zone: 0,
                    keyboard: KeyboardInteractivity::None,
                    is_glass: false,
                },
            ));
        }
        if self.has_menu() {
            all.push((
                Surface::Menu,
                Spec {
                    monitor: None,
                    // The windows of tools are overlays, and cover this.
                    layer: if self.menu == MenuState::Behind {
                        Layer::Top
                    } else {
                        Layer::Overlay
                    },
                    anchor: Anchor::all(),
                    size: (0, 0),
                    margin: (0, 0, 0, 0),
                    zone: -1,
                    // COSMIC picks who gets the keys when a window comes or
                    // goes, and not when one asks later. So behind a tool
                    // that is about to close it asks already.
                    keyboard: if matches!(self.menu, MenuState::Leaving(_)) {
                        KeyboardInteractivity::None
                    } else {
                        KeyboardInteractivity::Exclusive
                    },
                    is_glass: false,
                },
            ));
        }
        all
    }

    /// The widgets in a corner, from the top down.
    pub fn widgets(&self, corner: Corner) -> impl Iterator<Item = WidgetKind> {
        let all = self.config.widgets.iter();
        let here = all.filter(move |widget| widget.corner == corner);
        here.map(|widget| widget.kind)
    }

    /// With the room below it.
    pub fn widget_height(&self, kind: WidgetKind) -> u32 {
        match kind {
            WidgetKind::Clock => 142,
            WidgetKind::Load => 124,
            WidgetKind::Timers => 76 + 30 * self.timers.len().clamp(1, 4) as u32,
            WidgetKind::Notes => 76 + 30 * self.notes.len().clamp(1, 4) as u32,
        }
    }

    /// The parts of the bar that have something to show: a computer without a
    /// battery has no use for one.
    pub fn shows(&self, part: Part) -> bool {
        match part {
            Part::Sound => self.vitals.speaker.is_some(),
            Part::Battery => self.vitals.battery.is_some(),
            Part::Network => self.wireless.is_some() || self.vitals.network != Network::Offline,
            Part::Timers => !self.timers.is_empty(),
            Part::Tray => !self.tray.is_empty(),
            Part::Pinned => !self.config.bar.pinned.is_empty(),
            Part::Workspaces => !self.desk.workspaces.is_empty(),
            _ => true,
        }
    }

    pub fn edge(&self) -> Edge {
        self.config.bar.edge
    }
}

fn start(picked: Picked) -> Order {
    Order::Start {
        picked,
        from_menu: false,
    }
}

/// What a pinned program or tool starts.
fn pinned(id: &str) -> Picked {
    let tools = desktop_core::tools::ALL;
    let tool = id.strip_prefix("tool:");
    match tool.and_then(|slug| tools.iter().find(|tool| tool.slug() == slug)) {
        Some(tool) => Picked::Tool(tool.id),
        None => Picked::App(id.to_owned()),
    }
}

/// The built-in screen of a laptop, else the first.
fn main(monitors: &[String]) -> Option<&String> {
    let is_built_in = |name: &&String| {
        ["eDP", "LVDS", "DSI"]
            .iter()
            .any(|kind| name.starts_with(kind))
    };
    monitors
        .iter()
        .find(is_built_in)
        .or_else(|| monitors.first())
}

/// How long ago something came, in a word.
pub fn ago(came: SystemTime, now: SystemTime) -> String {
    let minutes = now.duration_since(came).unwrap_or_default().as_secs() / 60;
    match minutes {
        0 => "now".to_owned(),
        1..60 => format!("{minutes} min"),
        60..1440 => format!("{} h", minutes / 60),
        _ => format!("{} d", minutes / 1440),
    }
}

/// The days of a month for a calendar: the year, the month, on which weekday
/// it starts (Monday is 0) and how many days it has. `by` counts months from
/// the given one.
pub fn month(year: i32, month: u32, by: i32) -> (i32, u32, u32, u32) {
    let months = year * 12 + month as i32 - 1 + by;
    let (year, month) = (months.div_euclid(12), months.rem_euclid(12) as u32 + 1);
    let is_leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let days = match month {
        2 if is_leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    // Zeller's rule, which counts January and February with the year before.
    let (y, m) = if month < 3 {
        (year - 1, month as i32 + 12)
    } else {
        (year, month as i32)
    };
    let saturday =
        1 + 13 * (m + 1) / 5 + y + y.div_euclid(4) - y.div_euclid(100) + y.div_euclid(400);
    let starts = (saturday + 5).rem_euclid(7) as u32;
    (year, month, starts, days)
}

#[cfg(test)]
mod tests {
    use desktop_core::desk::{Icon, Workspace};

    use super::*;

    fn shell() -> (Shell, Instant) {
        let mut shell = Shell::new(ShellConfig::default());
        let now = Instant::now();
        let monitors = vec!["HDMI-A-1".to_owned(), "eDP-1".to_owned()];
        shell.update(Input::News(News::Monitors(monitors)), now);
        (shell, now)
    }

    fn notice(id: u32) -> Notice {
        Notice {
            id,
            app: "Mail".into(),
            entry: None,
            icon: Icon::None,
            title: "Hi".into(),
            body: String::new(),
            urgency: Urgency::Normal,
            actions: vec![(DEFAULT_ACTION.into(), "Open".into())],
            time: None,
            is_transient: false,
            came: SystemTime::UNIX_EPOCH,
        }
    }

    fn come(shell: &mut Shell, notice: Notice, now: Instant) -> Vec<Order> {
        shell.update(Input::News(News::Notice(Box::new(notice))), now)
    }

    fn has(shell: &Shell, surface: &Surface) -> bool {
        shell.surfaces().iter().any(|(one, _)| one == surface)
    }

    #[test]
    fn every_monitor_has_a_bar_unless_the_user_wants_one() {
        let (mut shell, _) = shell();
        assert!(has(&shell, &Surface::Bar("HDMI-A-1".into())));
        shell.config.bar.screens = Screens::Main;
        assert!(!has(&shell, &Surface::Bar("HDMI-A-1".into())));
        assert!(has(&shell, &Surface::Bar("eDP-1".into())));
    }

    #[test]
    fn a_hidden_bar_comes_back_for_the_pointer_and_leaves_windows_alone() {
        let (mut shell, now) = shell();
        shell.config.bar.autohide = true;
        let margin = |shell: &Shell| {
            let mut all = shell.surfaces().into_iter();
            let found = all.find(|(one, _)| *one == Surface::Bar("eDP-1".into()));
            let spec = found.unwrap().1;
            assert_eq!(spec.zone, 0);
            spec.margin.2
        };
        assert_eq!(margin(&shell), -42);
        assert_eq!(shell.next_tick(), None);
        shell.update(Input::OnBar("eDP-1".into(), Point::ORIGIN), now);
        let mut at = now;
        let mut run = |shell: &mut Shell, frames: u32| {
            for _ in 0..frames {
                at += FRAME;
                shell.update(Input::Tick(at), at);
            }
            at
        };
        let later = run(&mut shell, 60);
        assert_eq!(margin(&shell), 0);
        assert_eq!(shell.next_tick(), None);
        shell.update(Input::OffBar("eDP-1".into()), later);
        run(&mut shell, 10);
        assert_eq!(margin(&shell), 0, "it lingers");
        run(&mut shell, 120);
        assert_eq!(margin(&shell), -42);
    }

    #[test]
    fn a_notice_shows_for_a_while_and_then_stays_in_the_list() {
        let (mut shell, now) = shell();
        come(&mut shell, notice(1), now);
        assert!(has(&shell, &Surface::Toasts));
        // Not while the pointer is on it.
        shell.update(Input::OnToasts(true), now);
        let late = now + Duration::from_secs(20);
        shell.update(Input::Tick(late), late);
        assert!(has(&shell, &Surface::Toasts));
        shell.update(Input::OnToasts(false), late);
        let later = late + Duration::from_secs(3);
        assert_eq!(shell.update(Input::Tick(later), later), []);
        assert!(!has(&shell, &Surface::Toasts));
        assert_eq!((shell.notices().len(), shell.unread), (1, 1));
        let orders = shell.update(Input::Notice(1), later);
        let expected = [
            Order::Answer(1, DEFAULT_ACTION.into()),
            Order::Gone(1, Gone::Dismissed),
        ];
        assert_eq!(orders, expected);
        assert_eq!(shell.unread, 0);
    }

    #[test]
    fn quiet_keeps_notices_but_lets_urgent_ones_through() {
        let (mut shell, now) = shell();
        shell.config.notices.quiet = true;
        shell.config.notices.muted.push("spam".into());
        come(&mut shell, notice(1), now);
        assert_eq!(shell.toasts().count(), 0);
        assert_eq!(shell.notices().len(), 1);
        let urgent = Notice {
            urgency: Urgency::Critical,
            time: Some(Duration::from_secs(1)),
            ..notice(2)
        };
        come(&mut shell, urgent, now);
        let later = now + Duration::from_secs(600);
        shell.update(Input::Tick(later), later);
        assert_eq!(shell.toasts().count(), 1, "until it is dismissed");
        let spam = Notice {
            app: "Spam".into(),
            ..notice(3)
        };
        assert_eq!(
            come(&mut shell, spam, now),
            [Order::Gone(3, Gone::Dismissed)]
        );
        assert_eq!(shell.notices().len(), 2);
    }

    #[test]
    fn new_words_for_a_notice_replace_the_old_ones() {
        let (mut shell, now) = shell();
        for title in ["10%", "20%"] {
            let notice = Notice {
                title: title.into(),
                ..notice(5)
            };
            come(&mut shell, notice, now);
        }
        assert_eq!(shell.notices().len(), 1);
        assert_eq!(shell.notices()[0].notice.title, "20%");
        for id in 10..200 {
            come(&mut shell, notice(id), now);
        }
        assert_eq!(shell.notices().len(), KEPT);
        assert_eq!(shell.toasts().count(), TOASTS);
    }

    #[test]
    fn ending_the_session_takes_two_clicks() {
        let (mut shell, now) = shell();
        shell.update(Input::Open(Panel::Controls, "eDP-1".into()), now);
        assert_eq!(shell.update(Input::Leave(Leave::PowerOff), now), []);
        assert_eq!(shell.update(Input::Leave(Leave::Restart), now), []);
        assert_eq!(
            shell.update(Input::Leave(Leave::Restart), now),
            [Order::Leave(Leave::Restart)]
        );
        assert_eq!(
            shell.update(Input::Leave(Leave::Lock), now),
            [Order::Leave(Leave::Lock)]
        );
    }

    #[test]
    fn a_click_on_the_window_in_front_puts_it_away() {
        let (mut shell, now) = shell();
        let window = |id, is_active| Window {
            id,
            is_active,
            ..Window::default()
        };
        let desk = Desk {
            windows: vec![window(1, true), window(2, false)],
            workspaces: [7, 8]
                .map(|id| Workspace {
                    id,
                    is_active: id == 7,
                    ..Workspace::default()
                })
                .into(),
        };
        shell.update(Input::News(News::Desk(desk)), now);
        assert_eq!(
            shell.update(Input::Window(1), now),
            [Order::Window(1, WindowAction::Minimize)]
        );
        assert_eq!(
            shell.update(Input::Window(2), now),
            [Order::Window(2, WindowAction::Activate)]
        );
        let wheel = |by| Input::NextWorkspace("eDP-1".into(), by);
        assert_eq!(shell.update(wheel(1), now), [Order::Workspace(8)]);
        assert_eq!(shell.update(wheel(-1), now), []);
    }

    #[test]
    fn the_menu_waits_for_the_tool_it_started() {
        let (mut shell, now) = shell();
        shell.update(Input::News(News::OpenMenu(None)), now);
        shell.update(Input::News(News::ToolShown), now);
        assert!(shell.is_menu_open(), "that was about another window");
        shell.leave_menu(now);
        assert!(!shell.is_menu_open() && has(&shell, &Surface::Menu));
        shell.update(Input::News(News::ToolShown), now);
        assert!(shell.has_menu(), "until it is surely covered");
        let later = now + COVERED;
        shell.update(Input::Tick(later), later);
        assert!(!shell.has_menu());
        shell.leave_menu(now);
        shell.update(Input::News(News::ForgetMenu), now);
        assert!(!shell.has_menu(), "the tool failed before it had a window");
        // A tool that never shows a window does not keep the menu open.
        shell.leave_menu(now);
        let later = now + PATIENCE;
        shell.update(Input::Tick(later), later);
        assert!(!shell.has_menu());
    }

    #[test]
    fn the_menu_waits_behind_a_tool_that_goes_back() {
        let (mut shell, now) = shell();
        let behind = || Input::News(News::MenuBehind(ToolId::Settings));
        shell.update(behind(), now);
        assert!(shell.has_menu() && !shell.is_menu_open());
        shell.update(Input::News(News::ForgetMenu), now);
        assert!(!shell.has_menu(), "the tool closed without going back");
        shell.update(behind(), now);
        shell.update(Input::News(News::OpenMenu(Some(ToolId::Settings))), now);
        assert!(shell.is_menu_open());
        shell.update(Input::News(News::ForgetMenu), now);
        assert!(shell.is_menu_open());
    }

    #[test]
    fn a_network_asks_for_its_password_only_when_it_has_to() {
        let (mut shell, now) = shell();
        let point = |name: &str, is_known| AccessPoint {
            name: name.into(),
            strength: 50,
            is_open: false,
            is_connected: false,
            is_known,
        };
        let networks = vec![point("home", true), point("cafe", false)];
        shell.update(Input::News(News::Wireless(Some(true), networks)), now);
        assert_eq!(
            shell.update(Input::Network("home".into()), now),
            [Order::Join("home".into(), None)]
        );
        assert_eq!(shell.update(Input::Network("cafe".into()), now), []);
        shell.update(Input::Password("short".into()), now);
        assert_eq!(shell.update(Input::Join, now), []);
        assert!(shell.problem.is_some());
        shell.update(Input::Password("long enough".into()), now);
        assert_eq!(
            shell.update(Input::Join, now),
            [Order::Join("cafe".into(), Some("long enough".into()))]
        );
    }

    #[test]
    fn a_month_starts_on_the_right_day() {
        // January 2027 starts on a Friday.
        assert_eq!(month(2027, 1, 0), (2027, 1, 4, 31));
        assert_eq!(month(2027, 1, -1), (2026, 12, 1, 31));
        assert_eq!(month(2027, 1, 13), (2028, 2, 1, 29));
        assert_eq!(month(2000, 2, 0).3, 29);
        assert_eq!(month(2100, 2, 0).3, 28);
    }
}
