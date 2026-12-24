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
use crate::widgets::{Choice, Pressed, Recording, motion::Spring, pressed};

/// A frame at 60 a second, so the highlight glides smoothly.
pub const FRAME: Duration = Duration::from_millis(16);
/// How fast the highlight follows the keys, and the pointer: the angular
/// speeds of its spring. 70 settles in about 70 ms, 30 in about 160 ms.
/// How long a preview's drawing plays after a tool is selected.
const PREVIEW_PLAYS: Duration = Duration::from_secs(8);
const KEYS: (f32, f32) = (70.0, 70.0);
const POINTER: (f32, f32) = (30.0, 30.0);

/// Everything in the menu that moves towards where it should be.
pub struct Motion {
    /// Per section: which of its rows the highlight is at, as a fraction
    /// while it glides.
    pub glide: [Spring; Module::ALL.len()],
    /// Per section: how much it is lit, from 0 to 1.
    pub presence: [Spring; Module::ALL.len()],
    /// The highlight in the list of search results, by visible row.
    pub list: Spring,
    pub list_presence: Spring,
    /// From 0 to 1 while the preview changes from `previous` to the current entry.
    pub preview: Spring,
    pub previous: Option<Entry>,
    /// Whether the last move came from the keys, rather than the pointer.
    by_keys: bool,
    last: Option<Instant>,
}

impl Motion {
    fn new() -> Self {
        Self {
            glide: [Spring::glide(0.0); Module::ALL.len()],
            presence: [Spring::hover(0.0); Module::ALL.len()],
            list: Spring::glide(0.0),
            list_presence: Spring::hover(0.0),
            preview: Spring::new(1.0, 28.0, 28.0),
            previous: None,
            by_keys: false,
            last: None,
        }
    }

    fn springs(&mut self) -> impl Iterator<Item = &mut Spring> {
        self.glide
            .iter_mut()
            .chain(self.presence.iter_mut())
            .chain([&mut self.list, &mut self.list_presence, &mut self.preview])
    }

    fn step(&mut self, now: Instant) {
        // After a rest the menu stops ticking, so a long gap means the first
        // frame of a new movement: count it as one frame, not as the rest.
        let elapsed = self.last.map_or(Duration::ZERO, |last| {
            now.saturating_duration_since(last).min(FRAME * 2)
        });
        self.last = Some(now);
        for spring in self.springs() {
            spring.step(elapsed);
        }
        if self.preview.is_settled() {
            self.previous = None;
        }
    }

    /// Whether everything has come to rest, so nothing needs drawing.
    pub fn is_settled(&self) -> bool {
        self.glide
            .iter()
            .chain(self.presence.iter())
            .chain([&self.list, &self.list_presence, &self.preview])
            .all(Spring::is_settled)
    }

    fn snap(&mut self) {
        for spring in self.springs() {
            spring.snap();
        }
        self.previous = None;
    }

    /// How lit row `row` of section `section` is: by how lit the section is
    /// and how near the highlight is.
    pub fn lit(&self, section: usize, row: usize) -> f32 {
        let near = 1.0 - (self.glide[section].value - row as f32).abs().min(1.0);
        self.presence[section].value.clamp(0.0, 1.0) * near
    }

    /// The same for a visible row of the search results.
    pub fn lit_result(&self, row: usize) -> f32 {
        let near = 1.0 - (self.list.value - row as f32).abs().min(1.0);
        self.list_presence.value.clamp(0.0, 1.0) * near
    }
}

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
    pub motion: Motion,
    frames: u32,
    selected_at: Instant,
    now: Instant,
}

impl Menu {
    pub fn new(monitors: Vec<Monitor>, hotkeys: Vec<(Target, Hotkey)>, apps: Vec<App>) -> Self {
        let now = Instant::now();
        let mut menu = Self {
            monitors,
            query: String::new(),
            results: search::find("", &apps),
            apps,
            list: Choice::default(),
            recording: None,
            hotkeys,
            motion: Motion::new(),
            frames: 0,
            selected_at: now,
            now,
        };
        menu.aim(None);
        menu.motion.snap();
        menu
    }

    pub fn update(&mut self, input: Input) -> Effect {
        match input {
            Input::Search(query) => {
                self.results = search::find(&query, &self.apps);
                self.query = query;
                self.select(0);
            }
            Input::Next => {
                self.motion.by_keys = true;
                self.step(1);
            }
            Input::Previous => {
                self.motion.by_keys = true;
                self.step(self.results.len().saturating_sub(1));
            }
            Input::Select(index) => {
                if index != self.list.selected && index < self.results.len() {
                    self.motion.by_keys = false;
                    self.select(index);
                }
            }
            Input::Section(by) => {
                self.motion.by_keys = true;
                self.section(by);
            }
            Input::Scroll(rows) => {
                self.motion.by_keys = true;
                self.select(self.list.selected.saturating_add_signed(rows));
            }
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
                // The menu rests between movements; a selection made during a
                // rest starts its clock at the first frame after it.
                if now.saturating_duration_since(self.now) > FRAME * 2
                    && self.selected_at == self.now
                {
                    self.selected_at = now;
                }
                self.now = now;
                self.motion.step(now);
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

    /// Whether something on screen still moves: the highlight, the fade of
    /// the preview, or the first loops of the preview's drawing, which then
    /// rest so an open menu costs nothing.
    pub fn is_moving(&self) -> bool {
        !self.motion.is_settled() || self.since_selected() < PREVIEW_PLAYS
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

    /// Selects `tool` at once, as when coming back to the menu from it.
    pub fn start_at(&mut self, tool: ToolId) {
        let place = self
            .results
            .iter()
            .position(|entry| matches!(entry, Entry::Tool(one) if one.id == tool));
        if let Some(place) = place {
            self.select(place);
            self.motion.previous = None;
            self.motion.snap();
        }
    }

    fn select(&mut self, index: usize) {
        let before = self.current().cloned();
        self.list.select(index, self.results.len(), ROWS);
        self.selected_at = self.now;
        self.aim(before);
    }

    /// Sends the highlights and the preview towards the selected entry.
    fn aim(&mut self, before: Option<Entry>) {
        let at = match self.tool().filter(|_| self.is_browsing()) {
            Some(tool) => {
                let section = Module::ALL.iter().position(|module| *module == tool.module);
                let row = tool.module.tools().position(|one| one.id == tool.id);
                section.zip(row)
            }
            None => None,
        };
        for (section, presence) in self.motion.presence.iter_mut().enumerate() {
            presence.target = if at.is_some_and(|(lit, _)| lit == section) {
                1.0
            } else {
                0.0
            };
        }
        // Keys are pressed many times in a row and want an answer at once; the
        // pointer gets a short glide that the eye can follow.
        let (rise, fall) = if self.motion.by_keys { KEYS } else { POINTER };
        for glide in self.motion.glide.iter_mut().chain([&mut self.motion.list]) {
            glide.speed(rise, fall);
        }
        if let Some((section, row)) = at {
            let glide = &mut self.motion.glide[section];
            glide.target = row as f32;
            // Coming from another section, it starts where it is going.
            if self.motion.presence[section].value < 0.05 {
                glide.snap();
            }
        }
        let shown = self.list.selected.saturating_sub(self.list.first()) as f32;
        let browsing = self.is_browsing();
        self.motion.list.target = shown;
        self.motion.list_presence.target = if browsing || self.results.is_empty() {
            0.0
        } else {
            1.0
        };
        if self.motion.list_presence.value < 0.05 {
            self.motion.list.snap();
        }
        if before.as_ref() != self.current() {
            self.motion.previous = before;
            self.motion.preview.value = 0.0;
            self.motion.preview.target = 1.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn menu() -> Menu {
        Menu::new(Vec::new(), Vec::new(), Vec::new())
    }

    #[test]
    fn the_menu_rests_once_nothing_moves_and_wakes_on_a_key() {
        let mut menu = menu();
        let start = Instant::now();
        let at = |frames: u32| start + FRAME * frames;
        for frame in 0..700 {
            menu.update(Input::Tick(at(frame)));
        }
        assert!(!menu.is_moving(), "an open menu at rest should not tick");
        menu.update(Input::Next);
        assert!(menu.is_moving());
        // Keys are quick: the highlight is there within about 100 ms.
        for frame in 0..7 {
            menu.update(Input::Tick(at(2000 + frame)));
        }
        assert!(menu.motion.is_settled() || menu.since_selected() < FRAME * 8);
        let section = menu
            .motion
            .glide
            .iter()
            .position(|glide| glide.target > 0.5);
        let glide = section.map(|place| menu.motion.glide[place]);
        assert!(glide.is_some_and(|glide| (glide.value - glide.target).abs() < 0.05));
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
