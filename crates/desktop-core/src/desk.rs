//! What goes on around the windows: which are open, on which workspace, what
//! programs want to say, and how the laptop is doing. The shell draws this;
//! the platform reports it.

use std::time::{Duration, SystemTime};

use crate::meter::Filled;

/// An open window of any program.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Window {
    /// Stays the same while the window is open.
    pub id: u64,
    /// The name its program goes by, such as `org.mozilla.firefox`.
    pub app: String,
    pub title: String,
    pub is_active: bool,
    pub is_minimized: bool,
    pub is_maximized: bool,
    /// The names of the monitors it is on.
    pub monitors: Vec<String>,
    pub workspaces: Vec<u64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Workspace {
    pub id: u64,
    pub name: String,
    pub is_active: bool,
    pub is_urgent: bool,
    pub monitors: Vec<String>,
}

/// Every open window and every workspace.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Desk {
    /// In the order they were opened.
    pub windows: Vec<Window>,
    /// In the order the desktop has them.
    pub workspaces: Vec<Workspace>,
}

impl Desk {
    /// The workspaces of one monitor.
    pub fn workspaces_on<'a>(&'a self, monitor: &'a str) -> impl Iterator<Item = &'a Workspace> {
        let all = self.workspaces.iter();
        all.filter(move |one| {
            one.monitors.is_empty() || one.monitors.iter().any(|name| name == monitor)
        })
    }

    /// The windows the bar on one monitor shows: those on its visible
    /// workspace. What the desktop does not say counts as visible.
    pub fn windows_on<'a>(&'a self, monitor: &'a str) -> impl Iterator<Item = &'a Window> {
        let active: Vec<u64> = self
            .workspaces_on(monitor)
            .filter(|one| one.is_active)
            .map(|one| one.id)
            .collect();
        self.windows.iter().filter(move |window| {
            let here =
                window.monitors.is_empty() || window.monitors.iter().any(|name| name == monitor);
            let visible = window.workspaces.is_empty()
                || active.is_empty()
                || window.workspaces.iter().any(|id| active.contains(id));
            here && visible
        })
    }
}

/// What can be done with a window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowAction {
    Activate,
    Minimize,
    /// Fill the screen, or not any more.
    Maximize(bool),
    Close,
    /// To the workspace with this id.
    Move(u64),
}

/// An icon that a program put in the tray.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrayItem {
    /// Its address on the session bus.
    pub id: String,
    pub title: String,
    pub icon: Icon,
    /// Wants to be looked at.
    pub needs_attention: bool,
    /// A click opens its menu, as it has nothing else to do.
    pub only_menu: bool,
}

/// A small picture of a program, before or after it was looked up.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Icon {
    #[default]
    None,
    /// The content of an SVG file.
    Drawing(Vec<u8>),
    /// A name in the icon theme, or a path.
    Named(String),
    Pixels {
        width: u32,
        height: u32,
        rgba: Vec<u8>,
    },
}

/// A line in the menu of a tray icon.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrayEntry {
    pub id: i32,
    /// Empty for a line between groups.
    pub label: String,
    pub is_enabled: bool,
    /// On or off, for what can be switched.
    pub is_checked: Option<bool>,
    /// How deep it is in the menus inside the menu.
    pub depth: u8,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Urgency {
    Low,
    #[default]
    Normal,
    Critical,
}

/// An installed program, as the shell shows it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Program {
    /// The name of its desktop entry, such as `firefox.desktop`.
    pub id: String,
    pub name: String,
    pub icon: Icon,
    /// What its windows call themselves, when its entry says so.
    pub window: Option<String>,
}

/// The program a window belongs to, by the name the window gives.
pub fn program<'a>(programs: &'a [Program], app: &str) -> Option<&'a Program> {
    if app.is_empty() {
        return None;
    }
    let find = |is_it: &dyn Fn(&Program) -> bool| programs.iter().find(|one| is_it(one));
    find(&|one| stem(one).eq_ignore_ascii_case(app))
        .or_else(|| {
            find(&|one| {
                let window = one.window.as_deref();
                window.is_some_and(|name| name.eq_ignore_ascii_case(app))
            })
        })
        // `org.mozilla.firefox` is `firefox.desktop` on some systems, and the
        // other way around.
        .or_else(|| find(&|one| last(stem(one)).eq_ignore_ascii_case(last(app))))
}

fn stem(program: &Program) -> &str {
    program.id.trim_end_matches(".desktop")
}

fn last(name: &str) -> &str {
    name.rsplit('.').next().unwrap_or(name)
}

/// The time as people read it, in their own time zone.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Clock {
    pub hour: String,
    pub minute: String,
    pub second: String,
    /// Such as `Fri 27 Dec`.
    pub date: String,
    /// Such as `Friday 27 December`.
    pub long_date: String,
    pub year: i32,
    pub month: u32,
    pub day: u32,
}

/// Something a program wants to say.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub id: u32,
    pub app: String,
    /// The name of its desktop entry, when it gave one.
    pub entry: Option<String>,
    pub icon: Icon,
    pub title: String,
    /// Plain text.
    pub body: String,
    pub urgency: Urgency,
    /// What the user can answer: a key for the program, and words.
    pub actions: Vec<(String, String)>,
    /// How long the program wants it shown. `None` leaves it to the shell.
    pub time: Option<Duration>,
    /// Shown once and not kept in the list.
    pub is_transient: bool,
    pub came: SystemTime,
}

/// The key of the action that a click on the notice itself stands for.
pub const DEFAULT_ACTION: &str = "default";

/// Why a notice went away, as the program is told.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gone {
    Expired,
    Dismissed,
    /// The program took it back itself.
    TakenBack,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Volume {
    /// From 0 to 1, or more when it is amplified.
    pub level: f32,
    pub is_muted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Battery {
    /// From 0 to 1.
    pub level: f32,
    pub is_charging: bool,
    /// Until it is empty, or full when it charges.
    pub left: Option<Duration>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Network {
    #[default]
    Offline,
    Wired,
    Wireless {
        name: String,
        /// From 0 to 100.
        strength: u8,
    },
}

/// A wireless network in reach.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccessPoint {
    pub name: String,
    pub strength: u8,
    pub is_open: bool,
    pub is_connected: bool,
    /// The computer has its password.
    pub is_known: bool,
}

/// How the computer is doing. What it does not have is `None`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Vitals {
    pub speaker: Option<Volume>,
    pub microphone: Option<Volume>,
    pub battery: Option<Battery>,
    pub network: Network,
    /// Of the screen, from 0 to 1.
    pub brightness: Option<f32>,
    /// From 0 to 1.
    pub processor: f32,
    pub memory: Filled,
}

/// Ends or pauses the session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Leave {
    Lock,
    Suspend,
    LogOut,
    Restart,
    PowerOff,
}

impl Leave {
    pub const ALL: [Self; 5] = [
        Self::Lock,
        Self::Suspend,
        Self::LogOut,
        Self::Restart,
        Self::PowerOff,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Lock => "Lock",
            Self::Suspend => "Sleep",
            Self::LogOut => "Log out",
            Self::Restart => "Restart",
            Self::PowerOff => "Power off",
        }
    }

    /// Other words people look for it with, in English and in Dutch.
    pub fn words(self) -> &'static [&'static str] {
        match self {
            Self::Lock => &["lock screen", "vergrendelen"],
            Self::Suspend => &["suspend", "standby", "slaapstand"],
            Self::LogOut => &["logoff", "sign out", "afmelden", "uitloggen"],
            Self::Restart => &["reboot", "herstarten", "opnieuw opstarten"],
            Self::PowerOff => &[
                "shut down",
                "turn off",
                "switch off",
                "halt",
                "afsluiten",
                "uitzetten",
                "uitschakelen",
            ],
        }
    }

    /// Whether programs close, so unsaved work could be lost.
    pub fn is_final(self) -> bool {
        matches!(self, Self::LogOut | Self::Restart | Self::PowerOff)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_finds_its_program() {
        let program = |id: &str, window: Option<&str>| Program {
            id: format!("{id}.desktop"),
            window: window.map(Into::into),
            ..Program::default()
        };
        let all = [
            program("firefox", None),
            program("com.example.Code", Some("code-oss")),
            program("foot", None),
        ];
        let id = |app| super::program(&all, app).map(|one| one.id.as_str());
        assert_eq!(id("Foot"), Some("foot.desktop"));
        assert_eq!(id("code-oss"), Some("com.example.Code.desktop"));
        assert_eq!(id("org.mozilla.firefox"), Some("firefox.desktop"));
        assert_eq!(id("nobody"), None);
        assert_eq!(id(""), None);
    }

    #[test]
    fn a_bar_shows_the_windows_of_its_own_monitor_and_workspace() {
        let workspace = |id, is_active, monitor: &str| Workspace {
            id,
            is_active,
            monitors: vec![monitor.into()],
            ..Workspace::default()
        };
        let window = |id, workspace, monitor: &str| Window {
            id,
            workspaces: vec![workspace],
            monitors: vec![monitor.into()],
            ..Window::default()
        };
        let desk = Desk {
            workspaces: vec![
                workspace(1, true, "a"),
                workspace(2, false, "a"),
                workspace(3, true, "b"),
            ],
            windows: vec![
                window(10, 1, "a"),
                window(11, 2, "a"),
                window(12, 3, "b"),
                Window {
                    id: 13,
                    ..Window::default()
                },
            ],
        };
        let ids = |monitor| -> Vec<_> { desk.windows_on(monitor).map(|one| one.id).collect() };
        assert_eq!(ids("a"), [10, 13]);
        assert_eq!(ids("b"), [12, 13]);
        assert_eq!(desk.workspaces_on("a").count(), 2);
    }
}
