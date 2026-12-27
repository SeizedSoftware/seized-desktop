//! Key combinations, and what they can start.

use std::{fmt, str::FromStr};

use crate::tools::{self, Tool, ToolId};

/// Something a hotkey can start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Menu,
    Tool(ToolId),
}

impl Target {
    /// The menu, and every tool that works.
    pub fn all() -> impl Iterator<Item = Self> {
        let ready = tools::ALL.iter().filter(|tool| tool.is_ready());
        std::iter::once(Self::Menu).chain(ready.map(|tool| Self::Tool(tool.id)))
    }

    pub fn name(self) -> &'static str {
        self.tool().map_or("Open Seized Desktop", |tool| tool.name)
    }

    /// What follows `seized-desktop` on the command line. Empty for the menu.
    pub fn arguments(self) -> &'static str {
        let arguments = self.command().strip_prefix("seized-desktop ");
        arguments.unwrap_or_default()
    }

    pub fn command(self) -> &'static str {
        self.tool().map_or("seized-desktop", |tool| tool.command)
    }

    fn tool(self) -> Option<&'static Tool> {
        match self {
            Self::Menu => None,
            Self::Tool(id) => tools::ALL.iter().find(|tool| tool.id == id),
        }
    }
}

/// Where hotkeys are kept. The desktop owns them, not Seized Desktop.
pub trait HotkeyStore {
    fn get(&self, target: Target) -> Option<Hotkey>;
    /// Gives `target` this hotkey instead of the one it had. Fails, with a
    /// message for the user, when something else already uses it.
    fn set(&mut self, target: Target, hotkey: &Hotkey) -> Result<(), String>;
    fn clear(&mut self, target: Target) -> Result<(), String>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Modifiers {
    pub logo: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}

/// A key combination that is safe to register: it names a known key, and
/// cannot get in the way of typing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hotkey {
    modifiers: Modifiers,
    key: String,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum HotkeyError {
    #[error("there is no key called {0:?}")]
    UnknownKey(String),
    #[error("a hotkey needs one key besides Super, Ctrl, Alt and Shift")]
    NotOneKey,
    #[error("{0} is needed for typing; add Super, Ctrl or Alt")]
    Typing(String),
}

/// Keys besides letters, digits and F-keys: the X keysym name that desktops
/// use, then other names people may type.
const NAMED_KEYS: &[(&str, &[&str])] = &[
    ("space", &[]),
    ("Print", &["PrintScreen", "PrtSc"]),
    ("Pause", &[]),
    ("Insert", &["Ins"]),
    ("Delete", &["Del"]),
    ("Home", &[]),
    ("End", &[]),
    ("Page_Up", &["PageUp", "PgUp", "Prior"]),
    ("Page_Down", &["PageDown", "PgDn", "Next"]),
    ("Left", &["ArrowLeft"]),
    ("Right", &["ArrowRight"]),
    ("Up", &["ArrowUp"]),
    ("Down", &["ArrowDown"]),
    ("Return", &["Enter"]),
    ("Tab", &[]),
    ("BackSpace", &[]),
    ("minus", &["-"]),
    ("equal", &["="]),
    ("comma", &[","]),
    ("period", &["."]),
    ("slash", &["/"]),
    ("backslash", &["\\"]),
    ("semicolon", &[";"]),
    ("apostrophe", &["'"]),
    ("grave", &["`"]),
    ("bracketleft", &["["]),
    ("bracketright", &["]"]),
];

/// Keys that nobody types text with, so they work without a modifier.
const FREE_KEYS: &[&str] = &["Print", "Pause"];

impl Hotkey {
    pub fn new(modifiers: Modifiers, key: &str) -> Result<Self, HotkeyError> {
        let key = canonical(key).ok_or_else(|| HotkeyError::UnknownKey(key.to_owned()))?;
        let hotkey = Self { modifiers, key };
        let held = modifiers.logo || modifiers.ctrl || modifiers.alt;
        if held || is_function_key(&hotkey.key) || FREE_KEYS.contains(&hotkey.key.as_str()) {
            Ok(hotkey)
        } else {
            Err(HotkeyError::Typing(hotkey.to_string()))
        }
    }

    pub fn modifiers(&self) -> Modifiers {
        self.modifiers
    }

    /// The X keysym name, with letters in lower case.
    pub fn key(&self) -> &str {
        &self.key
    }
}

fn canonical(name: &str) -> Option<String> {
    let lower = name.to_ascii_lowercase();
    if matches!(lower.as_bytes(), [key] if key.is_ascii_alphanumeric()) {
        return Some(lower);
    }
    if is_function_key(&name.to_ascii_uppercase()) {
        return Some(name.to_ascii_uppercase());
    }
    NAMED_KEYS
        .iter()
        .find(|(key, others)| {
            key.eq_ignore_ascii_case(name)
                || others.iter().any(|other| other.eq_ignore_ascii_case(name))
        })
        .map(|(key, _)| (*key).to_owned())
}

fn is_function_key(key: &str) -> bool {
    key.strip_prefix('F')
        .filter(|number| !number.starts_with(['0', '+']))
        .and_then(|number| number.parse::<u8>().ok())
        .is_some_and(|number| (1..=24).contains(&number))
}

impl FromStr for Hotkey {
    type Err = HotkeyError;

    fn from_str(text: &str) -> Result<Self, HotkeyError> {
        let mut modifiers = Modifiers::default();
        let mut key = None;
        for part in text.split('+').map(str::trim) {
            match part.to_ascii_lowercase().as_str() {
                "super" | "win" | "meta" => modifiers.logo = true,
                "ctrl" | "control" => modifiers.ctrl = true,
                "alt" => modifiers.alt = true,
                "shift" => modifiers.shift = true,
                "" => return Err(HotkeyError::NotOneKey),
                _ if key.is_some() => return Err(HotkeyError::NotOneKey),
                _ => key = Some(part),
            }
        }
        Self::new(modifiers, key.ok_or(HotkeyError::NotOneKey)?)
    }
}

impl fmt::Display for Hotkey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Modifiers {
            logo,
            ctrl,
            alt,
            shift,
        } = self.modifiers;
        for (held, name) in [
            (logo, "Super+"),
            (ctrl, "Ctrl+"),
            (alt, "Alt+"),
            (shift, "Shift+"),
        ] {
            if held {
                f.write_str(name)?;
            }
        }
        if self.key.len() == 1 {
            f.write_str(&self.key.to_ascii_uppercase())
        } else {
            f.write_str(&self.key)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Result<String, HotkeyError> {
        text.parse::<Hotkey>().map(|hotkey| hotkey.to_string())
    }

    #[test]
    fn reads_what_people_type_and_writes_one_form() {
        assert_eq!(parse("shift + super + i").unwrap(), "Super+Shift+I");
        assert_eq!(parse("ctrl+alt+pgup").unwrap(), "Ctrl+Alt+Page_Up");
        assert_eq!(parse("super+f5").unwrap(), "Super+F5");
        assert_eq!(parse("PrtSc").unwrap(), "Print");
    }

    #[test]
    fn refuses_keys_that_would_break_typing() {
        assert!(matches!(parse("a"), Err(HotkeyError::Typing(_))));
        assert!(matches!(parse("Shift+space"), Err(HotkeyError::Typing(_))));
        assert_eq!(parse("F9").unwrap(), "F9");
    }

    #[test]
    fn refuses_incomplete_and_unknown_combinations() {
        for text in ["Super", "Super+", "Super+a+b", ""] {
            assert_eq!(parse(text), Err(HotkeyError::NotOneKey), "{text:?}");
        }
        for text in ["Super+F25", "Super+F01", "Super+\"", "Super+banana"] {
            assert!(
                matches!(parse(text), Err(HotkeyError::UnknownKey(_))),
                "{text:?}"
            );
        }
    }

    #[test]
    fn targets_are_the_menu_and_the_ready_tools() {
        let arguments: Vec<_> = Target::all().map(Target::arguments).collect();
        assert_eq!(
            arguments,
            [
                "",
                "shot region",
                "shot screen",
                "shot window",
                "shot region --delay 3",
                "shot scroll",
                "edit",
                "catalogue",
                "text",
                "qr",
                "color",
                "ruler",
                "record",
                "video",
                "convert",
                "send",
                "space",
                "note",
                "snippet",
                "emoji",
                "clipboard",
                "timer",
                "laser",
                "monitor",
                "settings",
            ]
        );
    }
}
