//! What the menu remembers and how it reacts. Draws nothing, so it can be
//! tested without a screen.

use std::time::{Duration, Instant};

use desktop_core::{
    Hotkey, Module, ShellConfig, Target, Tool, ToolId,
    desk::Leave,
    desktop::Monitor,
    search::{self, App, Entry, Open},
    shell::{Accent, Density},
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
/// The pinned tools and every section.
const GROUPS: usize = Module::ALL.len() + 1;
/// The place of the pinned tools among the groups.
pub const PINNED: usize = 0;
/// How many changes can be undone.
const UNDO: usize = 50;

/// Tools that stand together: those that are pinned, or a section.
pub struct Group {
    /// `None` for the pinned ones.
    pub module: Option<Module>,
    pub tools: Vec<&'static Tool>,
}

/// What the pointer drags while the home is arranged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grabbed {
    Tool(&'static Tool),
    /// One of the pinned tools, in its row.
    Pin(&'static Tool),
    Section(Module),
}

/// Everything in the menu that moves towards where it should be.
pub struct Motion {
    /// Per section: which of its rows the highlight is at, as a fraction
    /// while it glides.
    pub glide: [Spring; GROUPS],
    /// Per section: how much it is lit, from 0 to 1.
    pub presence: [Spring; GROUPS],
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
            glide: [Spring::glide(0.0); GROUPS],
            presence: [Spring::hover(0.0); GROUPS],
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
    /// Puts the computer away. What closes programs has to come twice.
    Leave(Leave),
    Close,
    Tick(Instant),
    /// Wait for a key combination to use as the target's hotkey.
    Record(Target),
    /// Any key press. The search field gets its keys by itself.
    Key(keyboard::Key, keyboard::Modifiers),
    /// Starts arranging the home, or is done with it.
    Arrange,
    /// The pointer took hold of something, went over something with it, or let
    /// go.
    Grab(Grabbed),
    Over(Grabbed),
    /// With this it is over the row of pinned tools, or no longer.
    OverPins(bool),
    Drop,
    Hide(&'static Tool),
    Pin(&'static Tool),
    Accent(Accent),
    Density(Density),
    Undo,
    /// The desktop's answer to [`Effect::Assign`] or [`Effect::Clear`].
    Stored(Target, Result<Option<Hotkey>, String>),
}

/// What the window has to do after an [`Input`].
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    None,
    Close,
    Pick(Picked),
    Assign(Target, Hotkey),
    Clear(Target),
    /// Give the search field focus again.
    Focus,
    /// The home was arranged in another way.
    Save(Box<ShellConfig>),
}

pub struct Menu {
    pub monitors: Vec<Monitor>,
    pub query: String,
    pub results: Vec<Entry>,
    pub config: ShellConfig,
    /// The pinned tools, and then the sections in the user's order.
    pub groups: Vec<Group>,
    pub is_arranging: bool,
    pub grabbed: Option<Grabbed>,
    /// Whether what is dragged is over the pinned tools.
    pub over_pins: bool,
    /// How the home was before each change.
    undo: Vec<ShellConfig>,
    windows: Vec<Open>,
    apps: Vec<App>,
    list: Choice,
    pub recording: Option<Recording>,
    /// What the user has to ask for once more.
    pub sure: Option<Leave>,
    hotkeys: Vec<(Target, Hotkey)>,
    pub motion: Motion,
    selected_at: Instant,
    now: Instant,
}

impl Menu {
    pub fn new(
        config: ShellConfig,
        monitors: Vec<Monitor>,
        hotkeys: Vec<(Target, Hotkey)>,
        windows: Vec<Open>,
        apps: Vec<App>,
    ) -> Self {
        let now = Instant::now();
        let mut menu = Self {
            monitors,
            query: String::new(),
            results: Vec::new(),
            config,
            groups: Vec::new(),
            is_arranging: false,
            grabbed: None,
            over_pins: false,
            undo: Vec::new(),
            windows,
            apps,
            list: Choice::default(),
            recording: None,
            sure: None,
            hotkeys,
            motion: Motion::new(),
            selected_at: now,
            now,
        };
        menu.lay_out();
        menu.select(menu.start(1));
        menu.motion.snap();
        menu.motion.previous = None;
        menu
    }

    pub fn update(&mut self, input: Input) -> Effect {
        let sure = self.sure;
        // Anything else the user does means no.
        if !matches!(input, Input::Tick(_) | Input::Key(..)) {
            self.sure = None;
        }
        match input {
            Input::Leave(how) => {
                if how.is_final() && sure != Some(how) {
                    self.sure = Some(how);
                    return Effect::None;
                }
                return Effect::Pick(Picked::Leave(how));
            }
            // The first time it only takes the question away.
            Input::Close if sure.is_some() => {}
            Input::Search(query) => {
                self.query = query;
                if self.is_browsing() {
                    self.lay_out();
                    self.select(self.start(1));
                } else {
                    self.results = search::find(&self.query, &self.windows, &self.apps);
                    self.select(0);
                }
            }
            Input::Next => {
                self.motion.by_keys = true;
                // The pinned tools are beside each other, so down leaves them.
                match self.spot() {
                    Some((PINNED, _)) => self.select(self.start(1)),
                    _ => self.step(1),
                }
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
            Input::StartSelected if self.is_arranging => return self.arrange(false),
            Input::StartSelected => {
                let picked = match self.current() {
                    Some(Entry::Leave(how)) => {
                        let how = *how;
                        self.sure = sure;
                        return self.update(Input::Leave(how));
                    }
                    Some(Entry::Tool(tool)) if tool.is_ready() => Picked::Tool(tool.id),
                    Some(Entry::Window(window)) => Picked::Window(window.id),
                    Some(Entry::App(app)) => Picked::App(app.id.clone()),
                    Some(Entry::Answer(answer)) => Picked::Answer(answer.clone()),
                    _ => return Effect::None,
                };
                return Effect::Pick(picked);
            }
            Input::Close => return Effect::Close,
            Input::Arrange => return self.arrange(!self.is_arranging),
            Input::Grab(grabbed) => {
                self.grabbed = Some(grabbed);
                if let Grabbed::Tool(tool) | Grabbed::Pin(tool) = grabbed {
                    self.find(tool, matches!(grabbed, Grabbed::Pin(_)));
                }
            }
            Input::Over(over) => return self.drag_over(over),
            Input::OverPins(over) => self.over_pins = over,
            Input::Drop => {
                let grabbed = self.grabbed.take();
                let over_pins = std::mem::take(&mut self.over_pins);
                match grabbed {
                    Some(Grabbed::Tool(tool)) if over_pins => {
                        if !self.config.home.is_pinned(tool) {
                            return self.change(|config| {
                                config.home.toggle_pinned(tool);
                            });
                        }
                    }
                    // Out of the row is out of the pins.
                    Some(Grabbed::Pin(tool)) if !over_pins => {
                        return self.change(|config| {
                            config.home.toggle_pinned(tool);
                        });
                    }
                    _ => {}
                }
            }
            Input::Hide(tool) => return self.change(|config| config.home.toggle_hidden(tool)),
            Input::Pin(tool) => {
                return self.change(|config| {
                    config.home.toggle_pinned(tool);
                });
            }
            Input::Accent(accent) => return self.change(|config| config.look.accent = accent),
            Input::Density(density) => return self.change(|config| config.look.density = density),
            Input::Undo => {
                if let Some(before) = self.undo.pop() {
                    self.config = before;
                    return self.changed();
                }
            }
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

    /// Puts the tools in the groups the user made, and in the results.
    fn lay_out(&mut self) {
        let home = &self.config.home;
        let pinned = Group {
            module: None,
            tools: home.pinned(),
        };
        let sections = home.sections().into_iter().map(|module| {
            let mut tools = home.tools(module);
            tools.retain(|tool| self.is_arranging || !home.is_hidden(tool));
            Group {
                module: Some(module),
                tools,
            }
        });
        self.groups = [pinned].into_iter().chain(sections).collect();
        let tools = self.groups.iter().flat_map(|group| &group.tools);
        self.results = tools.map(|tool| Entry::Tool(tool)).collect();
    }

    /// The place among the results of the first tool of a group.
    pub fn start(&self, group: usize) -> usize {
        let before = self.groups.iter().take(group);
        before.map(|group| group.tools.len()).sum()
    }

    /// The group of the selected tool, and its place in that.
    fn spot(&self) -> Option<(usize, usize)> {
        if !self.is_browsing() {
            return None;
        }
        let mut left = self.list.selected;
        for (index, group) in self.groups.iter().enumerate() {
            if left < group.tools.len() {
                return Some((index, left));
            }
            left -= group.tools.len();
        }
        None
    }

    /// Goes to the section beside the selected tool, at the same height as far
    /// as it has tools. Among the pinned tools, to the next one.
    fn section(&mut self, by: isize) {
        let Some((group, row)) = self.spot() else {
            return;
        };
        if group == PINNED {
            let count = self.groups[PINNED].tools.len() as isize;
            self.select((row as isize + by).rem_euclid(count) as usize);
            return;
        }
        let with_tools = |group: &usize| !self.groups[*group].tools.is_empty();
        let sections: Vec<usize> = (1..self.groups.len()).filter(with_tools).collect();
        let Some(now) = sections.iter().position(|one| *one == group) else {
            return;
        };
        let next = sections[(now as isize + by).rem_euclid(sections.len() as isize) as usize];
        let last = self.groups[next].tools.len() - 1;
        self.select(self.start(next) + row.min(last));
    }

    fn arrange(&mut self, on: bool) -> Effect {
        let tool = self.tool();
        self.is_arranging = on;
        self.grabbed = None;
        self.query.clear();
        self.lay_out();
        if let Some(tool) = tool {
            self.find(tool, false);
        }
        self.motion.snap();
        if on { Effect::None } else { Effect::Focus }
    }

    /// Selects a tool where it is now: in its section, or among the pinned
    /// ones.
    fn find(&mut self, tool: &Tool, among_pins: bool) {
        let groups = self.groups.iter().enumerate();
        let mut groups = groups.filter(|(index, _)| (*index == PINNED) == among_pins);
        let place = groups.find_map(|(index, group)| {
            let row = group.tools.iter().position(|one| one.id == tool.id)?;
            Some(self.start(index) + row)
        });
        let place = place.unwrap_or(self.list.selected);
        self.select(place);
    }

    /// Changes how the home is arranged, in a way that can be undone.
    fn change(&mut self, change: impl FnOnce(&mut ShellConfig)) -> Effect {
        let before = self.config.clone();
        change(&mut self.config);
        if self.config == before {
            return Effect::None;
        }
        self.undo.push(before);
        if self.undo.len() > UNDO {
            self.undo.remove(0);
        }
        self.changed()
    }

    fn changed(&mut self) -> Effect {
        let among_pins = matches!(self.spot(), Some((PINNED, _)));
        let tool = self.tool();
        self.lay_out();
        if let Some(tool) = tool {
            let stays = among_pins && self.config.home.is_pinned(tool);
            self.find(tool, stays);
        }
        Effect::Save(Box::new(self.config.clone()))
    }

    /// What is dragged takes the place of what it is over.
    fn drag_over(&mut self, over: Grabbed) -> Effect {
        match (self.grabbed, over) {
            (Some(Grabbed::Tool(tool)), Grabbed::Tool(other)) if tool.module == other.module => {
                let order = self.config.home.tools(tool.module);
                self.change(|config| {
                    for by in steps(&order, &tool, &other) {
                        config.home.shift_tool(tool, by);
                    }
                })
            }
            (Some(Grabbed::Pin(tool)), Grabbed::Pin(other)) => {
                let order = self.config.home.pinned();
                self.change(|config| {
                    for by in steps(&order, &tool, &other) {
                        config.home.shift_pinned(tool, by);
                    }
                })
            }
            (Some(Grabbed::Section(module)), Grabbed::Section(other)) => {
                let order = self.config.home.sections();
                self.change(|config| {
                    for by in steps(&order, &module, &other) {
                        config.home.shift_section(module, by);
                    }
                })
            }
            _ => Effect::None,
        }
    }

    /// Keys while the home is arranged, where letters do not search.
    fn arranging_key(&mut self, key: &keyboard::Key, modifiers: keyboard::Modifiers) -> Effect {
        let by = match key.as_ref() {
            keyboard::Key::Named(Named::ArrowUp | Named::ArrowLeft) => -1,
            _ => 1,
        };
        let among_pins = matches!(self.spot(), Some((PINNED, _)));
        let input = match (key.as_ref(), self.tool()) {
            (keyboard::Key::Named(Named::Escape), _) => Input::Arrange,
            (keyboard::Key::Character("e"), _) if modifiers.control() => Input::Arrange,
            (keyboard::Key::Character("z"), _) if modifiers.control() => Input::Undo,
            (keyboard::Key::Character("h"), Some(tool)) => Input::Hide(tool),
            (keyboard::Key::Character("p"), Some(tool)) => Input::Pin(tool),
            (
                keyboard::Key::Named(
                    Named::ArrowUp | Named::ArrowDown | Named::ArrowLeft | Named::ArrowRight,
                ),
                Some(tool),
            ) if modifiers.shift() => {
                let is_beside = matches!(
                    key,
                    keyboard::Key::Named(Named::ArrowLeft | Named::ArrowRight)
                );
                return self.change(|config| match (among_pins, is_beside) {
                    (true, _) => config.home.shift_pinned(tool, by),
                    (false, true) => config.home.shift_section(tool.module, by),
                    (false, false) => config.home.shift_tool(tool, by),
                });
            }
            (keyboard::Key::Named(Named::ArrowDown), _) => Input::Next,
            (keyboard::Key::Named(Named::ArrowUp), _) => Input::Previous,
            (keyboard::Key::Named(Named::ArrowRight), _) => Input::Section(1),
            (keyboard::Key::Named(Named::ArrowLeft), _) => Input::Section(-1),
            (keyboard::Key::Named(Named::Enter), _) => Input::Arrange,
            _ => return Effect::None,
        };
        self.update(input)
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
        if self.is_arranging {
            return self.arranging_key(key, modifiers);
        }
        let input = match key.as_ref() {
            keyboard::Key::Named(Named::Escape) => Input::Close,
            keyboard::Key::Character("e") if modifiers.control() => Input::Arrange,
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
        if let Some(tool) = self.results.iter().find_map(|entry| match entry {
            Entry::Tool(one) if one.id == tool => Some(*one),
            _ => None,
        }) {
            self.find(tool, false);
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
        let at = self.spot();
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

/// The single steps that bring `from` to the place of `to` in `order`.
fn steps<T: PartialEq>(order: &[T], from: &T, to: &T) -> Vec<isize> {
    let place = |one: &T| order.iter().position(|other| other == one);
    let (Some(from), Some(to)) = (place(from), place(to)) else {
        return Vec::new();
    };
    vec![(to as isize - from as isize).signum(); from.abs_diff(to)]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn menu() -> Menu {
        Menu::new(
            ShellConfig::default(),
            Vec::new(),
            Vec::new(),
            vec![Open {
                id: 7,
                title: "Trains to Ghent".into(),
                app: "Firefox".into(),
            }],
            Vec::new(),
        )
    }

    #[test]
    fn what_closes_programs_is_asked_twice() {
        let mut menu = menu();
        assert_eq!(
            menu.update(Input::Leave(Leave::Suspend)),
            Effect::Pick(Picked::Leave(Leave::Suspend))
        );
        menu.update(Input::Search("poweroff".into()));
        assert_eq!(menu.update(Input::StartSelected), Effect::None);
        assert_eq!(menu.sure, Some(Leave::PowerOff));
        // Time may pass, but another key means no.
        menu.update(Input::Tick(Instant::now()));
        menu.update(Input::Search("power off".into()));
        assert_eq!(menu.update(Input::StartSelected), Effect::None);
        assert_eq!(menu.update(Input::Close), Effect::None);
        assert_eq!(menu.update(Input::StartSelected), Effect::None);
        assert_eq!(
            menu.update(Input::StartSelected),
            Effect::Pick(Picked::Leave(Leave::PowerOff))
        );
        assert_eq!(menu.update(Input::Close), Effect::Close);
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
        menu.update(Input::Search("ghent".into()));
        assert_eq!(
            menu.update(Input::StartSelected),
            Effect::Pick(Picked::Window(7))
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

    fn tool(id: ToolId) -> &'static Tool {
        let mut all = desktop_core::tools::ALL.iter();
        all.find(|tool| tool.id == id).unwrap()
    }

    #[test]
    fn hidden_tools_leave_the_home_but_not_the_search() {
        let mut menu = menu();
        let count = menu.results.len();
        menu.update(Input::Arrange);
        let effect = menu.update(Input::Hide(tool(ToolId::CaptureRegion)));
        assert!(matches!(effect, Effect::Save(config) if config.home.hidden == ["shot region"]));
        assert_eq!(menu.results.len(), count, "still there to bring back");
        menu.update(Input::Arrange);
        assert_eq!(menu.results.len(), count - 1);
        menu.update(Input::Search("capture region".into()));
        assert_eq!(menu.tool().unwrap().id, ToolId::CaptureRegion);
    }

    #[test]
    fn pinned_tools_stand_in_a_row_above_the_sections() {
        let mut menu = menu();
        for id in [ToolId::QuickNotes, ToolId::Timer] {
            menu.update(Input::Pin(tool(id)));
        }
        menu.start_at(ToolId::CaptureRegion);
        menu.update(Input::Previous);
        assert_eq!(menu.spot(), Some((PINNED, 1)));
        menu.update(Input::Section(1));
        assert_eq!(menu.spot(), Some((PINNED, 0)));
        assert_eq!(
            menu.update(Input::StartSelected),
            Effect::Pick(Picked::Tool(ToolId::QuickNotes))
        );
        menu.update(Input::Next);
        assert_eq!(menu.spot(), Some((1, 0)));
    }

    #[test]
    fn dragging_moves_pins_and_undo_takes_it_back() {
        let mut menu = menu();
        menu.update(Input::Arrange);
        let (region, last) = {
            let tools = &menu.groups[1].tools;
            (tools[0], tools[tools.len() - 1])
        };
        menu.update(Input::Grab(Grabbed::Tool(region)));
        menu.update(Input::Over(Grabbed::Tool(last)));
        assert_eq!(menu.groups[1].tools.last().unwrap().id, region.id);
        assert_eq!(menu.tool().unwrap().id, region.id, "the selection follows");
        menu.update(Input::OverPins(true));
        menu.update(Input::Drop);
        assert_eq!(menu.groups[PINNED].tools[0].id, region.id);
        menu.update(Input::Grab(Grabbed::Section(Module::Assist)));
        menu.update(Input::Over(Grabbed::Section(Module::Screenshots)));
        assert_eq!(menu.groups[1].module, Some(Module::Assist));
        for _ in 0..3 {
            menu.update(Input::Undo);
        }
        assert_eq!(menu.config, ShellConfig::default());
        assert_eq!(menu.groups[1].tools[0].id, region.id);
    }

    #[test]
    fn keys_arrange_the_home_too() {
        let mut menu = menu();
        menu.update(Input::Arrange);
        let first = menu.tool().unwrap();
        let down = keyboard::Key::Named(Named::ArrowDown);
        menu.update(Input::Key(down, keyboard::Modifiers::SHIFT));
        assert_eq!(menu.groups[1].tools[1].id, first.id);
        assert_eq!(menu.spot(), Some((1, 1)));
        assert!(matches!(
            press(&mut menu, "p", keyboard::Modifiers::empty()),
            Effect::Save(_)
        ));
        assert_eq!(menu.groups[PINNED].tools[0].id, first.id);
        let escape = keyboard::Key::Named(Named::Escape);
        menu.update(Input::Key(escape, keyboard::Modifiers::empty()));
        assert!(!menu.is_arranging);
    }
}
