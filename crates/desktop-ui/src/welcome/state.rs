//! What the welcome screen knows and how it reacts. Draws nothing.

use iced::keyboard::{Key, key::Named};

/// One thing Seized Desktop can use, and whether this computer has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    pub name: String,
    pub present: bool,
    /// What it is or what was found, such as `NVENC on the video card`.
    pub found: String,
    /// What it adds, for one that is missing.
    pub adds: String,
    /// The packages it comes in, when that is known here.
    pub packages: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choice {
    Close,
    /// Bind Super+D to the menu.
    Hotkey,
    OpenMenu,
    /// Put these words on the clipboard.
    Copy(String),
}

#[derive(Debug, Clone)]
pub enum Input {
    Key(Key),
    Pick(Choice),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    None,
    Done(Choice),
}

#[derive(Debug, Clone, Default)]
pub struct Welcome {
    pub checks: Vec<Check>,
    /// What installs packages here, such as `sudo apt install`.
    pub install_with: Option<String>,
    /// Hotkeys can be set here, so offer Super+D.
    pub can_bind: bool,
    /// What opens the menu now, if anything.
    pub hotkey: Option<String>,
}

impl Welcome {
    pub fn update(&mut self, input: Input) -> Effect {
        match input {
            Input::Pick(choice) => Effect::Done(choice),
            Input::Key(Key::Named(Named::Escape)) => Effect::Done(Choice::Close),
            Input::Key(Key::Named(Named::Enter)) => Effect::Done(Choice::OpenMenu),
            Input::Key(Key::Character(key)) if key.as_str() == "d" && self.offers_hotkey() => {
                Effect::Done(Choice::Hotkey)
            }
            Input::Key(Key::Character(key)) if key.as_str() == "c" => self
                .install_all()
                .map_or(Effect::None, |all| Effect::Done(Choice::Copy(all))),
            Input::Key(_) => Effect::None,
        }
    }

    pub fn offers_hotkey(&self) -> bool {
        self.can_bind && self.hotkey.is_none()
    }

    pub fn ready(&self) -> usize {
        self.checks.iter().filter(|check| check.present).count()
    }

    /// One command that installs every missing piece that has packages.
    pub fn install_all(&self) -> Option<String> {
        let missing = self.checks.iter().filter(|check| !check.present);
        let packages: Vec<_> = missing.flat_map(|check| &check.packages).collect();
        self.install(&packages)
    }

    pub fn install(&self, packages: &[&String]) -> Option<String> {
        let mut command = self.install_with.clone().filter(|_| !packages.is_empty())?;
        for package in packages {
            command.push(' ');
            command.push_str(package);
        }
        Some(command)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(name: &str, present: bool, packages: &[&str]) -> Check {
        Check {
            name: name.into(),
            present,
            found: String::new(),
            adds: String::new(),
            packages: packages.iter().map(|&name| name.into()).collect(),
        }
    }

    #[test]
    fn missing_packages_are_installed_with_one_command() {
        let welcome = Welcome {
            checks: vec![
                check("Video", false, &["gstreamer1.0-tools"]),
                check("Text", false, &["tesseract-ocr"]),
                check("Here", true, &["here"]),
                check("Model", false, &[]),
            ],
            install_with: Some("sudo apt install".into()),
            can_bind: true,
            hotkey: None,
        };
        assert_eq!(
            welcome.install_all().as_deref(),
            Some("sudo apt install gstreamer1.0-tools tesseract-ocr")
        );
        assert_eq!(welcome.ready(), 1);
    }

    #[test]
    fn keys_choose() {
        let mut welcome = Welcome {
            can_bind: true,
            ..Welcome::default()
        };
        let press = |welcome: &mut Welcome, key: &str| {
            welcome.update(Input::Key(Key::Character(key.into())))
        };
        assert_eq!(press(&mut welcome, "d"), Effect::Done(Choice::Hotkey));
        assert_eq!(press(&mut welcome, "c"), Effect::None);
        welcome.hotkey = Some("Super+D".into());
        assert_eq!(press(&mut welcome, "d"), Effect::None);
        let enter = welcome.update(Input::Key(Key::Named(Named::Enter)));
        assert_eq!(enter, Effect::Done(Choice::OpenMenu));
    }
}
