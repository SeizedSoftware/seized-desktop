use desktop_core::{Hotkey, Target, hotkey::HotkeyStore};
use desktop_hotkeys::CosmicShortcuts;

use crate::{cli::HotkeyAction, error::Error};

pub fn run(action: Option<HotkeyAction>) -> Result<(), Error> {
    let shortcuts = open()?;
    match action {
        None => {
            for target in Target::all() {
                let hotkey = shortcuts.find(target)?;
                let hotkey = hotkey.map_or("not set".to_owned(), |hotkey| hotkey.to_string());
                println!("{:<16} {hotkey}", target.name());
            }
        }
        Some(HotkeyAction::Set {
            hotkey,
            target,
            replace,
        }) => {
            let target = Target::from(target);
            if replace {
                if let Some(previous) = shortcuts.take_over(target, &hotkey)? {
                    println!("{hotkey} no longer starts {previous}");
                }
            } else {
                shortcuts.assign(target, &hotkey)?;
            }
            println!("{}: {hotkey}", target.name());
        }
        Some(HotkeyAction::Clear { target }) => shortcuts.remove(target.into())?,
    }
    Ok(())
}

/// The hotkeys for the menu, which must also open on other desktops.
pub fn store() -> Box<dyn HotkeyStore> {
    match open() {
        Ok(shortcuts) => Box::new(shortcuts),
        Err(error) => Box::new(Unavailable(error.to_string())),
    }
}

fn open() -> Result<CosmicShortcuts, Error> {
    let program = std::env::current_exe().map_err(Error::OwnPath)?;
    Ok(CosmicShortcuts::open(&program)?)
}

/// Has no hotkeys, and says why when asked to set one.
struct Unavailable(String);

impl HotkeyStore for Unavailable {
    fn get(&self, _: Target) -> Option<Hotkey> {
        None
    }

    fn set(&mut self, _: Target, _: &Hotkey) -> Result<(), String> {
        Err(self.0.clone())
    }

    fn clear(&mut self, _: Target) -> Result<(), String> {
        Err(self.0.clone())
    }
}
