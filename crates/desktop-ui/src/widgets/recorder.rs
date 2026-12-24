//! Waits for the user to press a new hotkey.

use desktop_core::{
    Hotkey, Target,
    hotkey::{self, HotkeyError},
};
use iced::{
    Element,
    keyboard::{Key, Modifiers, key::Named},
    widget::{column, text},
};

use crate::theme::{MUTED, PENDING, size};

/// A row that holds either this or something else is this tall.
pub const HEIGHT: f32 = 76.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recording {
    pub target: Target,
    /// Why the last combination was not accepted.
    pub problem: Option<String>,
}

/// What a key press means while recording.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pressed {
    /// Only a modifier, so there is more to come.
    Nothing,
    Cancel,
    Clear,
    Hotkey(Hotkey),
    Refused(HotkeyError),
}

pub fn pressed(key: &Key, modifiers: Modifiers) -> Pressed {
    let name = match key {
        Key::Named(Named::Escape) => return Pressed::Cancel,
        Key::Named(Named::Backspace) if modifiers.is_empty() => return Pressed::Clear,
        Key::Character(character) => character.to_string(),
        Key::Named(
            Named::Super
            | Named::Meta
            | Named::Control
            | Named::Alt
            | Named::AltGraph
            | Named::Shift
            | Named::CapsLock,
        )
        | Key::Unidentified => return Pressed::Nothing,
        // iced names keys as browsers do, and `Hotkey` knows those names.
        Key::Named(named) => format!("{named:?}"),
    };
    let modifiers = hotkey::Modifiers {
        logo: modifiers.logo(),
        ctrl: modifiers.control(),
        alt: modifiers.alt(),
        shift: modifiers.shift(),
    };
    Hotkey::new(modifiers, &name).map_or_else(Pressed::Refused, Pressed::Hotkey)
}

/// Takes the place of a search field while a hotkey is being chosen, so the keys
/// are not typed into it.
pub fn recorder<Message: 'static>(recording: &Recording) -> Element<'_, Message> {
    let (message, color) = match &recording.problem {
        Some(problem) => (problem.as_str(), PENDING),
        None => ("Backspace removes it, Esc cancels", MUTED),
    };
    column![
        text(format!("Press a hotkey for “{}”", recording.target.name()))
            .size(size::RECORDER)
            .line_height(1.0),
        text(message).size(size::SMALL).color(color),
    ]
    .spacing(6)
    .height(HEIGHT)
    .padding([18, 28])
    .into()
}
