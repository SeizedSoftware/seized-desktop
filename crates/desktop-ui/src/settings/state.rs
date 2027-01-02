//! What the settings window remembers and how it reacts. Draws nothing.

use std::path::Path;

use desktop_core::{
    Config, Hotkey, Target, ToolId,
    config::{LaserScreens, folder_from, short},
    hotkey::HotkeyStore,
    settings::SettingsStore,
};
use iced::keyboard::{Key, Modifiers, key::Named};

use crate::widgets::{Choice, Pressed, Recording, pressed};

/// How many settings fit in the list.
pub const ROWS: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Screenshots,
    Recordings,
    Text,
    Laser,
    Sync,
    Hotkeys,
}

impl Section {
    pub const ALL: [Self; 6] = [
        Self::Screenshots,
        Self::Recordings,
        Self::Text,
        Self::Laser,
        Self::Sync,
        Self::Hotkeys,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Screenshots => "Screenshots",
            Self::Recordings => "Recordings",
            Self::Text => "Text and clipboard",
            Self::Laser => "Laser pointer",
            Self::Sync => "Sync",
            Self::Hotkeys => "Hotkeys",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Switch {
    Edit,
    Save,
    Copy,
    ComputerSound,
    Microphone,
    Countdown,
    Clipboard,
    /// The laser pointer shows now.
    Laser,
    LaserTrail,
}

/// A laser setting with a few values to go through.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    Screens,
    Color,
    Size,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Item {
    Pick(Pick),
    ScreenshotFolder,
    RecordingFolder,
    /// Shared with the user's other computers.
    SyncFolder,
    Switch(Switch),
    Language(String),
    Hotkey(Target),
}

/// What a setting is now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    Switch(bool),
    Folder(String),
    /// The value of a [`Pick`], as words.
    Pick(String),
    Hotkey(Option<Hotkey>),
}

#[derive(Debug, Clone)]
pub enum Input {
    Open(Section),
    /// The pointer moved onto a row. Counted from the first visible one.
    Point(usize),
    /// The wheel turned: up is negative.
    Scroll(isize),
    /// Change the selected setting.
    Change,
    /// The folder that is being typed.
    Type(String),
    Key(Key, Modifiers),
    Close,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    None,
    /// A folder is going to be typed.
    Type,
    Close,
}

pub struct Settings {
    store: Box<dyn SettingsStore>,
    hotkeys: Box<dyn HotkeyStore>,
    config: Config,
    languages: Vec<String>,
    pub section: Section,
    items: Vec<Item>,
    list: Choice,
    /// The folder that is being typed, for the selected setting.
    pub typing: Option<String>,
    pub recording: Option<Recording>,
    /// Why the last change failed.
    pub problem: Option<String>,
}

impl Settings {
    pub fn new(store: Box<dyn SettingsStore>, hotkeys: Box<dyn HotkeyStore>) -> Self {
        let mut settings = Self {
            config: store.config(),
            languages: store.languages(),
            store,
            hotkeys,
            section: Section::Screenshots,
            items: Vec::new(),
            list: Choice::default(),
            typing: None,
            recording: None,
            problem: None,
        };
        settings.open(Section::Screenshots);
        settings
    }

    pub fn update(&mut self, input: Input) -> Effect {
        match input {
            Input::Open(section) => self.open(section),
            // While something is being typed, the pointer must not move it.
            Input::Point(row) if !self.is_busy() => self.list.point(row, self.items.len()),
            Input::Scroll(rows) if !self.is_busy() => {
                self.select(self.list.selected.saturating_add_signed(rows));
            }
            Input::Point(_) | Input::Scroll(_) => {}
            Input::Change => return self.change(),
            Input::Type(folder) => {
                if let Some(typing) = &mut self.typing {
                    *typing = folder;
                }
            }
            Input::Key(key, modifiers) => return self.key(&key, modifiers),
            Input::Close => return Effect::Close,
        }
        Effect::None
    }

    /// What is visible, and whether each is selected.
    pub fn rows(&self) -> impl Iterator<Item = (&Item, bool)> {
        let visible = self.items.iter().enumerate();
        let visible = visible.skip(self.list.first()).take(ROWS);
        visible.map(|(index, item)| (item, index == self.list.selected))
    }

    pub fn value(&self, item: &Item) -> Value {
        let folder = |folder: Option<_>| {
            let folder: Option<std::path::PathBuf> = folder;
            Value::Folder(folder.as_deref().map_or_else(String::new, short))
        };
        match item {
            Item::ScreenshotFolder => folder(self.config.screenshot.resolved_directory()),
            Item::RecordingFolder => folder(self.config.recording.resolved_directory()),
            Item::SyncFolder => folder(self.config.sync.directory.clone()),
            Item::Switch(Switch::Edit) => Value::Switch(self.config.screenshot.edit),
            Item::Switch(Switch::Save) => Value::Switch(self.config.screenshot.save),
            Item::Switch(Switch::Copy) => Value::Switch(self.config.screenshot.copy),
            Item::Switch(Switch::ComputerSound) => {
                Value::Switch(self.config.recording.sound.computer)
            }
            Item::Switch(Switch::Microphone) => {
                Value::Switch(self.config.recording.sound.microphone)
            }
            Item::Switch(Switch::Countdown) => Value::Switch(self.config.recording.countdown > 0),
            Item::Switch(Switch::Clipboard) => Value::Switch(self.store.keeps_clipboard()),
            Item::Switch(Switch::Laser) => Value::Switch(self.store.shows_laser()),
            Item::Switch(Switch::LaserTrail) => Value::Switch(self.config.laser.trail),
            Item::Pick(Pick::Screens) => Value::Pick(
                match self.config.laser.screens {
                    LaserScreens::Main => "Main screen",
                    LaserScreens::All => "Every screen",
                }
                .to_owned(),
            ),
            Item::Pick(Pick::Color) => {
                let name = self.config.laser.color.name();
                let mut letters = name.chars();
                let first = letters.next().map(|letter| letter.to_ascii_uppercase());
                Value::Pick(first.into_iter().chain(letters).collect())
            }
            Item::Pick(Pick::Size) => Value::Pick(
                match self.config.laser.size {
                    0..=12 => "Small",
                    13..=20 => "Medium",
                    _ => "Large",
                }
                .to_owned(),
            ),
            Item::Language(language) => {
                let chosen = &self.config.text.languages;
                Value::Switch(chosen.is_empty() || chosen.contains(language))
            }
            Item::Hotkey(target) => Value::Hotkey(self.hotkeys.get(*target)),
        }
    }

    fn is_busy(&self) -> bool {
        self.typing.is_some() || self.recording.is_some()
    }

    fn open(&mut self, section: Section) {
        self.section = section;
        self.list = Choice::default();
        self.typing = None;
        self.recording = None;
        self.problem = None;
        self.items = match section {
            Section::Screenshots => vec![
                Item::ScreenshotFolder,
                Item::Switch(Switch::Save),
                Item::Switch(Switch::Copy),
                Item::Switch(Switch::Edit),
            ],
            Section::Recordings => vec![
                Item::RecordingFolder,
                Item::Switch(Switch::ComputerSound),
                Item::Switch(Switch::Microphone),
                Item::Switch(Switch::Countdown),
            ],
            Section::Text => {
                let languages = self.languages.iter().cloned().map(Item::Language);
                std::iter::once(Item::Switch(Switch::Clipboard))
                    .chain(languages)
                    .collect()
            }
            Section::Laser => vec![
                Item::Switch(Switch::Laser),
                Item::Pick(Pick::Screens),
                Item::Pick(Pick::Color),
                Item::Pick(Pick::Size),
                Item::Switch(Switch::LaserTrail),
                Item::Hotkey(Target::Tool(ToolId::Laser)),
            ],
            Section::Sync => vec![Item::SyncFolder],
            Section::Hotkeys => Target::all().map(Item::Hotkey).collect(),
        };
    }

    fn select(&mut self, row: usize) {
        self.list.select(row, self.items.len(), ROWS);
    }

    fn change(&mut self) -> Effect {
        self.problem = None;
        if self.is_busy() {
            return Effect::None;
        }
        let Some(item) = self.items.get(self.list.selected).cloned() else {
            return Effect::None;
        };
        let mut config = self.config.clone();
        match &item {
            Item::ScreenshotFolder | Item::RecordingFolder | Item::SyncFolder => {
                let Value::Folder(folder) = self.value(&item) else {
                    return Effect::None;
                };
                self.typing = Some(folder);
                return Effect::Type;
            }
            Item::Hotkey(target) => {
                self.recording = Some(Recording {
                    target: *target,
                    problem: None,
                });
                return Effect::None;
            }
            Item::Switch(Switch::Clipboard) => {
                let keep = !self.store.keeps_clipboard();
                self.problem = self.store.keep_clipboard(keep).err();
                return Effect::None;
            }
            Item::Switch(Switch::Laser) => {
                let show = !self.store.shows_laser();
                self.problem = self.store.show_laser(show).err();
                return Effect::None;
            }
            Item::Switch(Switch::LaserTrail) => config.laser.trail ^= true,
            Item::Pick(Pick::Screens) => config.laser.screens = config.laser.screens.next(),
            Item::Pick(Pick::Color) => config.laser.color = config.laser.color.next(),
            Item::Pick(Pick::Size) => {
                config.laser.size = match config.laser.size {
                    0..=12 => 16,
                    13..=20 => 24,
                    _ => 10,
                };
            }
            Item::Switch(Switch::Edit) => config.screenshot.edit ^= true,
            Item::Switch(Switch::Save) => config.screenshot.save ^= true,
            Item::Switch(Switch::Copy) => config.screenshot.copy ^= true,
            Item::Switch(Switch::ComputerSound) => config.recording.sound.computer ^= true,
            Item::Switch(Switch::Microphone) => config.recording.sound.microphone ^= true,
            Item::Switch(Switch::Countdown) => {
                let countdown = &mut config.recording.countdown;
                *countdown = if *countdown == 0 { 3 } else { 0 };
            }
            Item::Language(language) => {
                let chosen = &mut config.text.languages;
                if chosen.is_empty() {
                    chosen.clone_from(&self.languages);
                }
                match chosen.iter().position(|other| other == language) {
                    Some(_) if chosen.len() == 1 => {
                        self.problem = Some("One language has to stay on".to_owned());
                        return Effect::None;
                    }
                    Some(index) => {
                        chosen.remove(index);
                    }
                    None => chosen.push(language.clone()),
                }
                // Every language is the default, also for one that is installed
                // later.
                let is_same = |other: &Vec<String>| {
                    other.len() == self.languages.len()
                        && self.languages.iter().all(|one| other.contains(one))
                };
                if is_same(chosen) {
                    chosen.clear();
                }
            }
        }
        self.save(config);
        Effect::None
    }

    fn submit(&mut self) {
        let Some(typed) = self.typing.clone() else {
            return;
        };
        let folder = match folder_from(&typed) {
            Ok(folder) => folder,
            Err(problem) => {
                self.problem = Some(problem.to_string());
                return;
            }
        };
        let mut config = self.config.clone();
        // The default stays the default, so it follows the user's folders.
        let chosen = |default: Option<std::path::PathBuf>| {
            folder.filter(|folder| default.as_deref() != Some(Path::new(folder)))
        };
        match self.items.get(self.list.selected) {
            Some(Item::ScreenshotFolder) => {
                config.screenshot.directory = None;
                config.screenshot.directory = chosen(config.screenshot.resolved_directory());
            }
            Some(Item::RecordingFolder) => {
                config.recording.directory = None;
                config.recording.directory = chosen(config.recording.resolved_directory());
            }
            Some(Item::SyncFolder) => config.sync.directory = chosen(None),
            _ => return,
        }
        if self.save(config) {
            self.typing = None;
        }
    }

    fn save(&mut self, config: Config) -> bool {
        self.problem = None;
        if config != self.config {
            match self.store.save(&config) {
                Ok(()) => self.config = config,
                Err(problem) => self.problem = Some(problem),
            }
        }
        self.problem.is_none()
    }

    fn key(&mut self, key: &Key, modifiers: Modifiers) -> Effect {
        if let Some(recording) = &mut self.recording {
            let target = recording.target;
            let result = match pressed(key, modifiers) {
                Pressed::Nothing => return Effect::None,
                Pressed::Cancel => Ok(()),
                Pressed::Clear => self.hotkeys.clear(target),
                Pressed::Hotkey(hotkey) => self.hotkeys.set(target, &hotkey),
                Pressed::Refused(problem) => Err(problem.to_string()),
            };
            match result {
                Ok(()) => self.recording = None,
                Err(problem) => recording.problem = Some(problem),
            }
            return Effect::None;
        }
        if self.typing.is_some() {
            match key {
                Key::Named(Named::Enter) => self.submit(),
                Key::Named(Named::Escape) => {
                    self.typing = None;
                    self.problem = None;
                }
                // The field gets every other key by itself.
                _ => {}
            }
            return Effect::None;
        }
        let count = self.items.len().max(1);
        let sections = Section::ALL.len();
        let section = Section::ALL.iter().position(|one| *one == self.section);
        let section = section.unwrap_or_default();
        match key {
            Key::Named(Named::Escape) => return Effect::Close,
            Key::Named(Named::ArrowDown) => self.select((self.list.selected + 1) % count),
            Key::Named(Named::ArrowUp) => self.select((self.list.selected + count - 1) % count),
            Key::Named(Named::Tab) if modifiers.shift() => {
                self.open(Section::ALL[(section + sections - 1) % sections]);
            }
            Key::Named(Named::ArrowLeft) => {
                self.open(Section::ALL[(section + sections - 1) % sections]);
            }
            Key::Named(Named::Tab | Named::ArrowRight) => {
                self.open(Section::ALL[(section + 1) % sections]);
            }
            Key::Named(Named::Enter | Named::Space) => return self.change(),
            _ => {}
        }
        Effect::None
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, path::PathBuf, rc::Rc};

    use super::*;

    #[derive(Clone, Default)]
    struct Memory(Rc<RefCell<Kept>>);

    #[derive(Default)]
    struct Kept {
        config: Config,
        clips: bool,
        hotkeys: Vec<(Target, Hotkey)>,
    }

    impl SettingsStore for Memory {
        fn config(&self) -> Config {
            self.0.borrow().config.clone()
        }

        fn save(&mut self, config: &Config) -> Result<(), String> {
            self.0.borrow_mut().config = config.clone();
            Ok(())
        }

        fn languages(&self) -> Vec<String> {
            vec!["eng".into(), "nld".into()]
        }

        fn keeps_clipboard(&self) -> bool {
            self.0.borrow().clips
        }

        fn keep_clipboard(&mut self, keep: bool) -> Result<(), String> {
            self.0.borrow_mut().clips = keep;
            Ok(())
        }
    }

    impl HotkeyStore for Memory {
        fn get(&self, target: Target) -> Option<Hotkey> {
            let hotkeys = &self.0.borrow().hotkeys;
            let found = hotkeys.iter().find(|(other, _)| *other == target);
            found.map(|(_, hotkey)| hotkey.clone())
        }

        fn set(&mut self, target: Target, hotkey: &Hotkey) -> Result<(), String> {
            let is_used = self
                .0
                .borrow()
                .hotkeys
                .iter()
                .any(|(_, other)| other == hotkey);
            if is_used {
                return Err("in use".into());
            }
            self.0.borrow_mut().hotkeys.push((target, hotkey.clone()));
            Ok(())
        }

        fn clear(&mut self, target: Target) -> Result<(), String> {
            self.0
                .borrow_mut()
                .hotkeys
                .retain(|(other, _)| *other != target);
            Ok(())
        }
    }

    fn window() -> (Settings, Memory) {
        let memory = Memory::default();
        let store = Box::new(memory.clone());
        (Settings::new(store, Box::new(memory.clone())), memory)
    }

    fn press(window: &mut Settings, key: Named) -> Effect {
        window.update(Input::Key(Key::Named(key), Modifiers::empty()))
    }

    #[test]
    fn enter_turns_a_setting_around_and_saves_it() {
        let (mut window, memory) = window();
        press(&mut window, Named::ArrowDown);
        press(&mut window, Named::Enter);
        assert!(!memory.config().screenshot.save);
        press(&mut window, Named::Enter);
        assert_eq!(memory.config(), Config::default());
        window.update(Input::Open(Section::Text));
        press(&mut window, Named::Space);
        assert!(memory.keeps_clipboard());
    }

    #[test]
    fn the_laser_goes_to_every_screen_in_another_colour() {
        let (mut window, memory) = window();
        window.update(Input::Open(Section::Laser));
        press(&mut window, Named::ArrowDown);
        assert_eq!(
            window.value(&Item::Pick(Pick::Screens)),
            Value::Pick("Main screen".into())
        );
        press(&mut window, Named::Enter);
        press(&mut window, Named::ArrowDown);
        press(&mut window, Named::Enter);
        let laser = memory.config().laser;
        assert_eq!(laser.screens, LaserScreens::All);
        assert_eq!(laser.color, desktop_core::config::LaserColor::Green);
        // The test store cannot start it, and says so.
        press(&mut window, Named::ArrowUp);
        press(&mut window, Named::ArrowUp);
        press(&mut window, Named::Enter);
        assert!(window.problem.is_some());
    }

    #[test]
    fn a_folder_has_to_be_a_whole_path() {
        let (mut window, memory) = window();
        assert_eq!(press(&mut window, Named::Enter), Effect::Type);
        let default = window.typing.clone().unwrap();
        window.update(Input::Type("somewhere".into()));
        press(&mut window, Named::Enter);
        assert!(window.problem.is_some() && window.typing.is_some());
        window.update(Input::Type("/tmp/shots".into()));
        press(&mut window, Named::Enter);
        assert_eq!(window.typing, None);
        let folder = memory.config().screenshot.directory;
        assert_eq!(folder, Some(PathBuf::from("/tmp/shots")));
        for typed in [default, String::new()] {
            press(&mut window, Named::Enter);
            window.update(Input::Type(typed));
            press(&mut window, Named::Enter);
            assert_eq!(memory.config().screenshot.directory, None);
        }
        // Escape only leaves the field.
        press(&mut window, Named::Enter);
        assert_eq!(press(&mut window, Named::Escape), Effect::None);
        assert_eq!(press(&mut window, Named::Escape), Effect::Close);
    }

    #[test]
    fn one_language_stays_on() {
        let (mut window, memory) = window();
        window.update(Input::Open(Section::Text));
        press(&mut window, Named::ArrowDown);
        press(&mut window, Named::Enter);
        assert_eq!(memory.config().text.languages, ["nld"]);
        press(&mut window, Named::ArrowDown);
        press(&mut window, Named::Enter);
        assert_eq!(memory.config().text.languages, ["nld"]);
        assert!(window.problem.is_some());
        press(&mut window, Named::ArrowUp);
        press(&mut window, Named::Enter);
        assert!(memory.config().text.languages.is_empty());
    }

    #[test]
    fn hotkeys_are_recorded_and_removed() {
        let (mut window, memory) = window();
        window.update(Input::Open(Section::Hotkeys));
        let combination = Input::Key(Key::Character("i".into()), Modifiers::LOGO);
        press(&mut window, Named::Enter);
        window.update(combination.clone());
        assert_eq!(window.recording, None);
        assert_eq!(memory.get(Target::Menu), "Super+I".parse().ok());
        // Another one cannot have the same.
        press(&mut window, Named::ArrowDown);
        press(&mut window, Named::Enter);
        window.update(combination);
        assert!(window.recording.as_ref().unwrap().problem.is_some());
        press(&mut window, Named::Escape);
        press(&mut window, Named::ArrowUp);
        press(&mut window, Named::Enter);
        press(&mut window, Named::Backspace);
        assert_eq!(memory.get(Target::Menu), None);
    }
}
