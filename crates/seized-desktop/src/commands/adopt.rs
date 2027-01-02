//! Two copies of Seized Desktop on one computer, such as an installed one and a
//! newer build. The one that was installed last or shows the bar takes over what
//! starts by itself, so a key never starts the other one.

use desktop_hotkeys::CosmicShortcuts;
use desktop_ui::toast::{self, Notice};

use super::{clipboard, shell};
use crate::error::Error;

/// Hidden: the installer and the shell run it.
pub const ADOPT_COMMAND: &str = "adopt";

/// Goes on after a failure, and gives the first one.
pub fn run() -> Result<(), Error> {
    let program = std::env::current_exe().map_err(Error::OwnPath)?;
    // Only COSMIC keeps hotkeys for us.
    let hotkeys = match CosmicShortcuts::open(&program) {
        Ok(shortcuts) => shortcuts.adopt().map_err(Error::from),
        Err(_) => Ok(false),
    };
    let history = clipboard::adopt();
    let login = shell::adopt();
    let moved = match (matches!(hotkeys, Ok(true)), matches!(history, Ok(true))) {
        (true, true) => Some("Hotkeys and clipboard use this copy now"),
        (true, false) => Some("Hotkeys use this copy now"),
        (false, true) => Some("The clipboard history uses this copy now"),
        (false, false) => None,
    };
    if let Some(moved) = moved {
        println!("{moved}");
        toast::say(Notice::new(
            moved,
            "Another copy or version had them until now",
        ))?;
    }
    hotkeys.and(history).and(login)
}
