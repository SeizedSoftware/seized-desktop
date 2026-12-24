//! What the menu remembers and how it reacts. Draws nothing, so it can be
//! tested without a screen.

use std::time::{Duration, Instant};

use desktop_core::{
    Hotkey, Module, Target, Tool, ToolId,
    desktop::Monitor,
    search::{self, App, Entry},
};
use iced::keyboard::{self, key::Named};

use super::Picked;
use crate::widgets::{Choice, Pressed, Recording, pressed};

/// The drawings move, but nothing here needs a full 60 frames a second.
pub const FRAME: Duration = Duration::from_millis(33);

/// How many search results fit in the list.
pub const ROWS: usize = 12;

#[derive(Debug, Clone)]
pub enum Input {
    Search(String),
    Next,
    Previous,
    /// The pointer moved onto an entry, by its place in the results.
    Select(usize),
    /// The section beside this one: left is negative.
    Section(isize),
    /// The wheel turned: up is negative.
    Scroll(isize),
    StartSelected,
    Close,
    Tick(Instant),
    /// Wait for a key combination to use as the target's hotkey.
    Record(Target),
    /// Any key press. The search field gets its keys by itself.
    Key(keyboard::Key, keyboard::Modifiers),
    /// The desktop's answer to [`Effect::Assign`] or [`Effect::Clear`].
    Stored(Target, Result<Option<Hotkey>, String>),
}

/// What the window has to do after an [`Input`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    None,
    Close,
    Pick(Picked),
    Assign(Target, Hotkey),
    Clear(Target),
    /// Give the search field focus again.
    Focus,
}

pub struct Menu {
    pub monitors: Vec<Monitor>,
    pub query: String,
    pub results: Vec<Entry>,
    apps: Vec<App>,
    list: Choice,
    pub recording: Option<Recording>,
    hotkeys: Vec<(Target, Hotkey)>,
    frames: u32,
    selected_at: Instant,
    now: Instant,
}

impl Menu {
    pub fn new(monitors: Vec<Monitor>, hotkeys: Vec<(Target, Hotkey)>, apps: Vec<App>) -> Self {
        let now = Instant::now();
        Self {
            monitors,
            query: String::new(),
            results: search::find("", &apps),
            apps,
            list: Choice::default(),
            recording: None,
            hotkeys,
            frames: 0,
            selected_at: now,
            now,
        }
    }

    pub fn update(&mut self, input: Input) -> Effect {
        match input {
            Input::Search(query) => {
                self.results = search::find(&query, &self.apps);
                self.query = query;
                self.select(0);
            }
            Input::Next => self.step(1),
            Input::Previous => self.step(self.results.len().saturating_sub(1)),
            Input::Select(index) => {
                if index != self.list.selected && index < self.results.len() {
                    self.select(index);
                }
            }
            Input::Section(by) => self.section(by),
            Input::Scroll(rows) => self.select(self.list.selected.saturating_add_signed(rows)),
            Input::StartSelected => {
                let picked = match self.current() {
                    Some(Entry::Tool(tool)) if tool.is_ready() => Picked::Tool(tool.id),
                    Some(Entry::App(app)) => Picked::App(app.id.clone()),
                    Some(Entry::Answer(answer)) => Picked::Answer(answer.clone()),
                    _ => return Effect::None,
                };
                return Effect::Pick(picked);
            }
            Input::Close => return Effect::Close,
            Input::Record(target) => {
                self.recording = Some(Recording {
                    target,
                    problem: None,
                });
            }
            Input::Key(key, modifiers) => return self.key(&key, modifiers),
            Input::Stored(target, Ok(hotkey)) => {
                self.hotkeys.retain(|(other, _)| *other != target);
                self.hotkeys.extend(hotkey.map(|hotkey| (target, hotkey)));
                self.recording = None;
                return Effect::Focus;
            }
            Input::Stored(target, Err(problem)) => {
                self.recording = Some(Recording {
                    target,
                    problem: Some(problem),
                });
            }
            Input::Tick(now) => {
                self.now = now;
                self.frames = self.frames.saturating_add(1);
            }
        }
        Effect::None
    }

    /// The search results that are visible, by their place.
    pub fn rows(&self) -> impl Iterator<Item = (usize, &Entry)> {
        let visible = self.results.iter().enumerate();
        visible.skip(self.list.first()).take(ROWS)
    }

    /// Without a search, every tool is shown in its section.
    pub fn is_browsing(&self) -> bool {
        self.query.trim().is_empty()
    }

    pub fn selected(&self) -> usize {
        self.list.selected
    }

    /// The place of a tool among the results.
    pub fn place(&self, id: ToolId) -> Option<usize> {
        let found = |entry: &Entry| matches!(entry, Entry::Tool(tool) if tool.id == id);
        self.results.iter().position(found)
    }

    /// Goes to the section beside the selected tool, at the same height as far
    /// as it has tools.
    fn section(&mut self, by: isize) {
        let Some(tool) = self.tool().filter(|_| self.is_browsing()) else {
            return;
        };
        let modules = Module::ALL;
        let Some(now) = modules.iter().position(|module| *module == tool.module) else {
            return;
        };
        let height = tool.module.tools().position(|one| one.id == tool.id);
        let next = modules[(now as isize + by).rem_euclid(modules.len() as isize) as usize];
        let tools: Vec<_> = next.tools().collect();
        let target = tools.get(height.unwrap_or(0).min(tools.len().saturating_sub(1)));
        if let Some(place) = target.and_then(|tool| self.place(tool.id)) {
            self.select(place);
        }
    }

    pub fn current(&self) -> Option<&Entry> {
        self.results.get(self.list.selected)
    }

    /// The selected entry, when it is a tool.
    fn tool(&self) -> Option<&'static Tool> {
        match self.current()? {
            Entry::Tool(tool) => Some(tool),
            _ => None,
        }
    }

    /// How long the menu has been on screen. Counted in frames, because the
    /// graphics driver takes a moment to start and would swallow the opening
    /// movement if the clock ran meanwhile.
    pub fn hotkey(&self, target: Target) -> Option<&Hotkey> {
        self.hotkeys
            .iter()
            .find(|(other, _)| *other == target)
            .map(|(_, hotkey)| hotkey)
    }

    fn key(&mut self, key: &keyboard::Key, modifiers: keyboard::Modifiers) -> Effect {
        if let Some(recording) = &mut self.recording {
            let target = recording.target;
            match pressed(key, modifiers) {
                Pressed::Nothing => {}
                Pressed::Cancel => {
                    self.recording = None;
                    return Effect::Focus;
                }
                Pressed::Clear => return Effect::Clear(target),
                Pressed::Hotkey(hotkey) => return Effect::Assign(target, hotkey),
                Pressed::Refused(problem) => recording.problem = Some(problem.to_string()),
            }
            return Effect::None;
        }
        let input = match key.as_ref() {
            keyboard::Key::Named(Named::Escape) => Input::Close,
            keyboard::Key::Named(Named::ArrowDown) => Input::Next,
            keyboard::Key::Named(Named::ArrowUp) => Input::Previous,
            keyboard::Key::Named(Named::Tab) if modifiers.shift() => Input::Previous,
            keyboard::Key::Named(Named::Tab) => Input::Next,
            keyboard::Key::Named(Named::ArrowRight) if self.is_browsing() => Input::Section(1),
            keyboard::Key::Named(Named::ArrowLeft) if self.is_browsing() => Input::Section(-1),
            keyboard::Key::Character("h" | "H") if modifiers.control() && modifiers.shift() => {
                Input::Record(Target::Menu)
            }
            keyboard::Key::Character(",") if modifiers.control() => {
                return Effect::Pick(Picked::Tool(ToolId::Settings));
            }
            keyboard::Key::Character("h") if modifiers.control() => match self.tool() {
                Some(tool) if tool.is_ready() => Input::Record(Target::Tool(tool.id)),
                _ => return Effect::None,
            },
            _ => return Effect::None,
        };
        self.update(input)
    }

    pub fn since_opened(&self) -> Duration {
        FRAME * self.frames
    }

    pub fn since_selected(&self) -> Duration {
        self.now.saturating_duration_since(self.selected_at)
    }

    /// Moves down by `rows`, and from the last row on to the first.
    fn step(&mut self, rows: usize) {
        if !self.results.is_empty() {
            self.select((self.list.selected + rows) % self.results.len());
        }
    }

    fn select(&mut self, index: usize) {
        self.list.select(index, self.results.len(), ROWS);
        self.selected_at = self.now;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn menu() -> Menu {
        Menu::new(Vec::new(), Vec::new(), Vec::new())
    }

    #[test]
    fn the_selection_wraps_around_both_ends() {
        let mut menu = menu();
        menu.update(Input::Previous);
        assert_eq!(menu.list.selected, menu.results.len() - 1);
        menu.update(Input::Next);
        assert_eq!(menu.list.selected, 0);
    }

    #[test]
    fn left_and_right_go_to_the_section_beside() {
        let mut menu = menu();
        let key = |named| Input::Key(keyboard::Key::Named(named), keyboard::Modifiers::empty());
        menu.update(Input::Next);
        menu.update(key(Named::ArrowRight));
        assert_eq!(menu.tool().unwrap().id, ToolId::ReadCode);
        menu.update(key(Named::ArrowRight));
        // Video has two tools, so the last of them.
        assert_eq!(menu.tool().unwrap().id, ToolId::EditVideo);
        menu.update(key(Named::ArrowLeft));
        menu.update(key(Named::ArrowLeft));
        menu.update(key(Named::ArrowLeft));
        assert_eq!(menu.tool().unwrap().module, Module::Assist);
        menu.update(Input::Search("note".into()));
        menu.update(key(Named::ArrowRight));
        assert_eq!(menu.tool().unwrap().id, ToolId::QuickNotes);
    }

    #[test]
    fn searching_selects_the_best_match() {
        let mut menu = menu();
        menu.update(Input::Next);
        menu.update(Input::Search("record".into()));
        assert_eq!(menu.tool().unwrap().id, ToolId::RecordRegion);
    }

    #[test]
    fn enter_starts_the_selected_tool() {
        let mut menu = menu();
        assert_eq!(
            menu.update(Input::StartSelected),
            Effect::Pick(Picked::Tool(ToolId::CaptureRegion))
        );
        menu.update(Input::Search("6*7".into()));
        let answer = Picked::Answer("42".into());
        assert_eq!(menu.update(Input::StartSelected), Effect::Pick(answer));
    }

    fn press(menu: &mut Menu, key: &str, modifiers: keyboard::Modifiers) -> Effect {
        menu.update(Input::Key(keyboard::Key::Character(key.into()), modifiers))
    }

    #[test]
    fn a_pressed_combination_becomes_the_hotkey() {
        use keyboard::Modifiers as Held;
        let mut menu = menu();
        press(&mut menu, "h", Held::CTRL | Held::SHIFT);
        assert_eq!(menu.recording.as_ref().unwrap().target, Target::Menu);

        menu.update(Input::Key(keyboard::Key::Named(Named::Super), Held::LOGO));
        assert_eq!(press(&mut menu, "i", Held::empty()), Effect::None);
        assert!(menu.recording.as_ref().unwrap().problem.is_some());

        let hotkey: Hotkey = "Super+Shift+I".parse().unwrap();
        assert_eq!(
            press(&mut menu, "i", Held::LOGO | Held::SHIFT),
            Effect::Assign(Target::Menu, hotkey.clone())
        );
        menu.update(Input::Stored(Target::Menu, Ok(Some(hotkey.clone()))));
        assert_eq!(menu.recording, None);
        assert_eq!(menu.hotkey(Target::Menu), Some(&hotkey));
    }

    #[test]
    fn escape_stops_recording_before_it_closes_the_menu() {
        let mut menu = menu();
        let escape = Input::Key(
            keyboard::Key::Named(Named::Escape),
            keyboard::Modifiers::empty(),
        );
        menu.update(Input::Record(Target::Menu));
        assert_eq!(menu.update(escape.clone()), Effect::Focus);
        assert_eq!(menu.update(escape), Effect::Close);
    }

    #[test]
    fn every_named_key_the_menu_can_record_is_known() {
        let held = keyboard::Modifiers::LOGO;
        for named in [
            Named::Space,
            Named::PrintScreen,
            Named::Pause,
            Named::Insert,
            Named::Delete,
            Named::Home,
            Named::End,
            Named::PageUp,
            Named::PageDown,
            Named::ArrowLeft,
            Named::ArrowRight,
            Named::ArrowUp,
            Named::ArrowDown,
            Named::Enter,
            Named::Tab,
            Named::Backspace,
            Named::F1,
            Named::F24,
        ] {
            let result = pressed(&keyboard::Key::Named(named), held);
            assert!(matches!(result, Pressed::Hotkey(_)), "{named:?}");
        }
    }

    #[test]
    fn no_results_is_harmless() {
        let mut menu = menu();
        menu.update(Input::Search("zzz".into()));
        menu.update(Input::Next);
        menu.update(Input::Previous);
        assert_eq!(menu.current(), None);
        assert_eq!(menu.update(Input::StartSelected), Effect::None);
    }
}
