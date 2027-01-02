//! What the menu remembers and how it reacts. Draws nothing, so it can be
//! tested without a screen.

use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

use desktop_core::{
    Hotkey, Module, ShellConfig, Target, Tool, ToolId,
    desk::{Clock, Icon, Leave},
    search::{self, App, Entry, Open},
    shell::{Accent, Density},
};
use iced::keyboard::{self, key::Named};

use super::{
    Picked,
    pages::{self, Spot},
};
use crate::{
    covers::{Covers, Subject},
    widgets::{Pressed, Recording, motion::Spring, pressed},
};

/// A frame at 60 a second, so the highlight glides smoothly.
pub const FRAME: Duration = Duration::from_millis(16);
/// How fast a tile lights up when the keys go to it, and the pointer: the
/// angular speeds of its spring. 70 settles in about 70 ms, 30 in about 160 ms.
const KEYS: (f32, f32) = (70.0, 40.0);
const POINTER: (f32, f32) = (30.0, 20.0);
/// The light that goes over a tile once it is selected.
pub const SHINE: Duration = Duration::from_millis(700);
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
    /// For each result how much it is lit, from 0 to 1.
    pub lit: Vec<Spring>,
    /// The page that is in view, as a fraction while it slides.
    pub slide: Spring,
    /// The same for the tab.
    pub tab: Spring,
    /// From 0 to 1 while the backdrop changes from `before` to the one of the
    /// selected tile.
    pub wash: Spring,
    pub before: Option<Subject>,
    /// Whether the last move came from the keys, rather than the pointer.
    by_keys: bool,
    last: Option<Instant>,
}

impl Motion {
    fn new() -> Self {
        Self {
            lit: Vec::new(),
            slide: Spring::new(0.0, 20.0, 20.0),
            tab: Spring::glide(0.0),
            wash: Spring::new(1.0, 12.0, 12.0),
            before: None,
            by_keys: false,
            last: None,
        }
    }

    fn step(&mut self, now: Instant) {
        // After a rest the menu stops ticking, so a long gap means the first
        // frame of a new movement: count it as one frame, not as the rest.
        let elapsed = self.last.map_or(Duration::ZERO, |last| {
            now.saturating_duration_since(last).min(FRAME * 2)
        });
        self.last = Some(now);
        let more = [&mut self.slide, &mut self.tab, &mut self.wash];
        for spring in self.lit.iter_mut().chain(more) {
            spring.step(elapsed);
        }
        if self.wash.is_settled() {
            self.before = None;
        }
    }

    /// Whether everything has come to rest, so nothing needs drawing.
    pub fn is_settled(&self) -> bool {
        let more = [&self.slide, &self.tab, &self.wash];
        self.lit.iter().chain(more).all(Spring::is_settled)
    }

    fn snap(&mut self) {
        let more = [&mut self.slide, &mut self.tab, &mut self.wash];
        for spring in self.lit.iter_mut().chain(more) {
            spring.snap();
        }
        self.before = None;
    }

    /// How lit a result is.
    pub fn lit(&self, place: usize) -> f32 {
        let lit = self.lit.get(place).map_or(0.0, |spring| spring.value);
        lit.clamp(0.0, 1.0)
    }
}

/// A name at the top, for one or more pages.
pub struct Tab {
    pub name: &'static str,
    pub page: usize,
}

#[derive(Debug, Clone)]
pub enum Input {
    Search(String),
    Next,
    Previous,
    /// The pointer moved onto an entry, by its place in the results.
    Select(usize),
    /// The pointer pressed an entry, by its place in the results.
    Press(usize),
    /// An arrow key: how far right and down.
    Go(i32, i32),
    /// So many pages on: back is negative.
    Turn(isize),
    /// To this page.
    Open(usize),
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

/// What the menu shows, besides the tools.
pub struct Content {
    pub windows: Vec<Open>,
    pub apps: Vec<App>,
    /// The programs of [`Self::apps`] the user keeps on the bar, by id.
    pub kept: Vec<String>,
    /// The pictures of programs, by id.
    pub icons: HashMap<String, Icon>,
    pub clock: Clock,
    /// Pixels of the screen for each one of ours.
    pub scale: f32,
}

pub struct Menu {
    pub query: String,
    pub results: Vec<Entry>,
    /// Where each result stands. Empty while the home is arranged.
    pub spots: Vec<Spot>,
    pub tabs: Vec<Tab>,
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
    kept: Vec<String>,
    pub clock: Clock,
    pub covers: Covers,
    /// What the colors behind everything come from: the selected entry, or the
    /// last one while nothing is found.
    pub backdrop: Option<Subject>,
    pub selected: usize,
    /// Which of the ways to leave the keys are at, below the tiles.
    pub leaving: Option<usize>,
    pub recording: Option<Recording>,
    /// What the user has to ask for once more.
    pub sure: Option<Leave>,
    hotkeys: Vec<(Target, Hotkey)>,
    pub motion: Motion,
    selected_at: Instant,
    now: Instant,
}

impl Menu {
    pub fn new(config: ShellConfig, hotkeys: Vec<(Target, Hotkey)>, content: Content) -> Self {
        let now = Instant::now();
        let mut menu = Self {
            query: String::new(),
            results: Vec::new(),
            spots: Vec::new(),
            tabs: Vec::new(),
            config,
            groups: Vec::new(),
            is_arranging: false,
            grabbed: None,
            over_pins: false,
            undo: Vec::new(),
            windows: content.windows,
            apps: content.apps,
            kept: content.kept,
            clock: content.clock,
            covers: Covers::new(content.icons, content.scale),
            backdrop: None,
            selected: 0,
            leaving: None,
            recording: None,
            sure: None,
            hotkeys,
            motion: Motion::new(),
            selected_at: now,
            now,
        };
        menu.lay_out();
        menu.select(0);
        menu.motion.snap();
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
                self.lay_out();
                self.select(0);
                // What was found is simply there: letters follow each other
                // too fast for movement.
                self.motion.slide.snap();
                self.motion.tab.snap();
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
                if index < self.results.len() && (index != self.selected || self.leaving.is_some())
                {
                    self.motion.by_keys = false;
                    self.select(index);
                }
            }
            Input::Press(index) if index < self.results.len() => {
                // One at the edge of the screen comes into view first.
                let is_in_view = self.page_of(index) == self.page();
                self.select(index);
                if is_in_view {
                    self.sure = sure;
                    return self.update(Input::StartSelected);
                }
                return Effect::Focus;
            }
            Input::Press(_) => {}
            Input::Go(right, down) => {
                self.motion.by_keys = true;
                self.go(right, down);
            }
            Input::Turn(by) => {
                self.motion.by_keys = true;
                let last = self.spots.iter().map(|spot| spot.page).max().unwrap_or(0);
                let page = self.page().saturating_add_signed(by).min(last);
                if page != self.page() {
                    self.open(page);
                }
            }
            Input::Open(page) => {
                self.open(page);
                return Effect::Focus;
            }
            Input::StartSelected if self.is_arranging => return self.arrange(false),
            Input::StartSelected => {
                if let Some(at) = self.leaving {
                    self.sure = sure;
                    return self.update(Input::Leave(Leave::ALL[at]));
                }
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

    /// Without a search, every tool is shown in its section.
    pub fn is_browsing(&self) -> bool {
        self.query.trim().is_empty()
    }

    /// Puts what there is to show in the results, each in its place.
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
        self.tabs.clear();
        self.spots.clear();
        if self.is_arranging {
            let tools = self.groups.iter().flat_map(|group| &group.tools);
            self.results = tools.map(|tool| Entry::Tool(tool)).collect();
        } else if self.is_browsing() {
            self.lay_pages();
        } else {
            self.results = search::find(&self.query, &self.windows, &self.apps);
            self.spots = pages::found(self.results.len());
        }
        let count = self.results.len();
        self.motion.lit = vec![Spring::hover(0.0); count];
        self.selected = self.selected.min(count.saturating_sub(1));
    }

    /// The home, every section, and all programs, page after page.
    fn lay_pages(&mut self) {
        let home = &self.config.home;
        let windows = self.windows.iter().cloned().map(Entry::Window);
        let app = |id: &String| self.apps.iter().find(|app| app.id == *id);
        let kept = self.kept.iter().filter_map(app).cloned().map(Entry::App);
        let is_hidden = |tool: &Tool| home.is_hidden(tool);
        let first = pages::first(&home.pinned(), is_hidden, windows, kept);
        let (mut results, mut spots): (Vec<_>, Vec<_>) = first.into_iter().unzip();
        self.tabs.push(Tab {
            name: "Home",
            page: 0,
        });
        let sections = self.groups.iter().filter_map(|group| {
            let tools = group.tools.iter().map(|tool| Entry::Tool(tool));
            Some((group.module?.short(), tools.collect::<Vec<_>>()))
        });
        let programs = self.apps.iter().cloned().map(Entry::App).collect();
        for (name, entries) in sections.chain([("Programs", programs)]) {
            if entries.is_empty() {
                continue;
            }
            let start = spots.last().map_or(0, |spot: &Spot| spot.page + 1);
            self.tabs.push(Tab { name, page: start });
            let places = pages::section(entries.len()).into_iter();
            spots.extend(places.map(|spot| Spot {
                page: start + spot.page,
                ..spot
            }));
            results.extend(entries);
        }
        (self.results, self.spots) = (results, spots);
    }

    fn page_of(&self, place: usize) -> usize {
        self.spots.get(place).map_or(0, |spot| spot.page)
    }

    /// The page that is in view, or comes into view.
    pub fn page(&self) -> usize {
        self.page_of(self.selected)
    }

    /// The tab of the page in view.
    pub fn tab(&self) -> usize {
        let page = self.page();
        let after = self.tabs.partition_point(|tab| tab.page <= page);
        after.saturating_sub(1)
    }

    /// Goes to the first tile of a page.
    fn open(&mut self, page: usize) {
        if let Some(first) = self.spots.iter().position(|spot| spot.page == page) {
            self.select(first);
        }
    }

    /// To the tile beside the selected one, or to the ways to leave, which are
    /// below the last tiles.
    fn go(&mut self, right: i32, down: i32) {
        if self.is_arranging {
            if down != 0 {
                let back = self.results.len().saturating_sub(1);
                self.step(if down > 0 { 1 } else { back });
            } else {
                self.section(right);
            }
            return;
        }
        if let Some(at) = self.leaving {
            let last = Leave::ALL.len() - 1;
            self.leaving = (down >= 0).then(|| at.saturating_add_signed(right as isize).min(last));
            self.aim();
            return;
        }
        match pages::beside(&self.spots, self.selected, right, down) {
            Some(next) => self.select(next),
            None if down > 0 => {
                self.leaving = Some(0);
                self.aim();
            }
            None => {}
        }
    }

    /// The place among the results of the first tool of a group, while the
    /// home is arranged.
    pub fn start(&self, group: usize) -> usize {
        let before = self.groups.iter().take(group);
        before.map(|group| group.tools.len()).sum()
    }

    /// The group of the selected tool, and its place in that.
    fn spot(&self) -> Option<(usize, usize)> {
        if !self.is_arranging {
            return None;
        }
        let mut left = self.selected;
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
    fn section(&mut self, by: i32) {
        let Some((group, row)) = self.spot() else {
            return;
        };
        if group == PINNED {
            let count = self.groups[PINNED].tools.len() as i32;
            self.select((row as i32 + by).rem_euclid(count) as usize);
            return;
        }
        let with_tools = |group: &usize| !self.groups[*group].tools.is_empty();
        let sections: Vec<usize> = (1..self.groups.len()).filter(with_tools).collect();
        let Some(now) = sections.iter().position(|one| *one == group) else {
            return;
        };
        let next = sections[(now as i32 + by).rem_euclid(sections.len() as i32) as usize];
        let last = self.groups[next].tools.len() - 1;
        self.select(self.start(next) + row.min(last));
    }

    fn arrange(&mut self, on: bool) -> Effect {
        let tool = self.tool();
        self.is_arranging = on;
        self.grabbed = None;
        self.query.clear();
        self.lay_out();
        self.select(0);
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
        let place = place.unwrap_or(self.selected);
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
            (keyboard::Key::Named(Named::ArrowDown), _) => Input::Go(0, 1),
            (keyboard::Key::Named(Named::ArrowUp), _) => Input::Go(0, -1),
            (keyboard::Key::Named(Named::ArrowRight), _) => Input::Go(1, 0),
            (keyboard::Key::Named(Named::ArrowLeft), _) => Input::Go(-1, 0),
            (keyboard::Key::Named(Named::Enter), _) => Input::Arrange,
            _ => return Effect::None,
        };
        self.update(input)
    }

    pub fn current(&self) -> Option<&Entry> {
        self.results.get(self.selected)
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
            keyboard::Key::Named(Named::ArrowDown) => Input::Go(0, 1),
            keyboard::Key::Named(Named::ArrowUp) => Input::Go(0, -1),
            keyboard::Key::Named(Named::ArrowRight) => Input::Go(1, 0),
            keyboard::Key::Named(Named::ArrowLeft) => Input::Go(-1, 0),
            keyboard::Key::Named(Named::PageDown) => Input::Turn(1),
            keyboard::Key::Named(Named::PageUp) => Input::Turn(-1),
            keyboard::Key::Named(Named::Tab) if modifiers.shift() => Input::Previous,
            keyboard::Key::Named(Named::Tab) => Input::Next,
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

    /// Whether something on screen still moves. At rest an open menu costs
    /// nothing.
    pub fn is_moving(&self) -> bool {
        !self.motion.is_settled() || self.since_selected() < SHINE || self.covers.is_busy()
    }

    pub fn since_selected(&self) -> Duration {
        self.now.saturating_duration_since(self.selected_at)
    }

    /// Goes `by` results on, and from the last on to the first.
    fn step(&mut self, by: usize) {
        if !self.results.is_empty() {
            self.select((self.selected + by) % self.results.len());
        }
    }

    /// Selects `tool` at once, as when coming back to the menu from it.
    pub fn start_at(&mut self, tool: ToolId) {
        let is_it = |entry: &Entry| matches!(entry, Entry::Tool(one) if one.id == tool);
        if let Some(place) = self.results.iter().position(is_it) {
            self.select(place);
            self.motion.snap();
        }
    }

    fn select(&mut self, index: usize) {
        self.selected = index.min(self.results.len().saturating_sub(1));
        self.leaving = None;
        self.selected_at = self.now;
        let shown = self.current().map(subject);
        if shown.is_some() && shown != self.backdrop {
            self.motion.before = std::mem::replace(&mut self.backdrop, shown);
            self.motion.wash.value = 0.0;
            self.motion.wash.target = 1.0;
        }
        self.aim();
    }

    /// Sends everything that moves towards the selected entry.
    fn aim(&mut self) {
        // Keys are pressed many times in a row and want an answer at once; the
        // pointer gets a short glide that the eye can follow.
        let (rise, fall) = if self.motion.by_keys { KEYS } else { POINTER };
        for (place, lit) in self.motion.lit.iter_mut().enumerate() {
            let is_lit = place == self.selected && self.leaving.is_none();
            lit.speed(rise, fall);
            lit.target = if is_lit { 1.0 } else { 0.0 };
        }
        self.motion.slide.target = self.page() as f32;
        self.motion.tab.target = self.tab() as f32;
    }
}

/// The cover that belongs to an entry.
pub fn subject(entry: &Entry) -> Subject {
    match entry {
        Entry::Tool(tool) => Subject::Tool(tool.id),
        Entry::Window(window) => Subject::Program(window.program.clone()),
        Entry::App(app) => Subject::Program(app.id.clone()),
        Entry::Leave(how) => Subject::Leave(*how),
        Entry::Answer(_) => Subject::Answer,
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
        let content = Content {
            windows: vec![Open {
                id: 7,
                title: "Trains to Ghent".into(),
                app: "Firefox".into(),
                program: "firefox".into(),
            }],
            apps: Vec::new(),
            kept: Vec::new(),
            icons: HashMap::new(),
            clock: Clock::default(),
            scale: 1.0,
        };
        Menu::new(ShellConfig::default(), Vec::new(), content)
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
        assert!(menu.motion.lit(1) > 0.95, "{}", menu.motion.lit(1));
        assert!(menu.motion.lit(0) < 0.2, "{}", menu.motion.lit(0));
    }

    #[test]
    fn the_selection_wraps_around_both_ends() {
        let mut menu = menu();
        menu.update(Input::Previous);
        assert_eq!(menu.selected, menu.results.len() - 1);
        menu.update(Input::Next);
        assert_eq!(menu.selected, 0);
    }

    fn arrow(menu: &mut Menu, named: Named) -> Effect {
        let key = keyboard::Key::Named(named);
        menu.update(Input::Key(key, keyboard::Modifiers::empty()))
    }

    #[test]
    fn the_arrows_go_over_the_tiles_and_on_to_the_next_page() {
        let mut menu = menu();
        arrow(&mut menu, Named::ArrowRight);
        assert!(matches!(menu.current(), Some(Entry::Window(one)) if one.id == 7));
        for _ in 0..2 {
            arrow(&mut menu, Named::ArrowRight);
        }
        assert_eq!((menu.page(), menu.tab()), (1, 1));
        assert_eq!(menu.tool().unwrap().module, Module::Screenshots);
        menu.update(Input::Turn(1));
        assert_eq!(menu.tool().unwrap().id, ToolId::CopyText);
        menu.update(Input::Turn(99));
        assert_eq!(menu.tool().unwrap().module, Module::Assist);
        assert_eq!(menu.update(Input::Open(0)), Effect::Focus);
        assert_eq!(menu.selected, 0);
    }

    #[test]
    fn the_ways_to_leave_are_below_the_tiles() {
        let mut menu = menu();
        for _ in 0..3 {
            arrow(&mut menu, Named::ArrowDown);
        }
        assert_eq!(menu.leaving, Some(0));
        for _ in 0..9 {
            arrow(&mut menu, Named::ArrowRight);
        }
        assert_eq!(menu.update(Input::StartSelected), Effect::None);
        assert_eq!(menu.sure, Some(Leave::PowerOff));
        arrow(&mut menu, Named::ArrowLeft);
        assert_eq!(menu.sure, None);
        for _ in 0..2 {
            arrow(&mut menu, Named::ArrowLeft);
        }
        assert_eq!(
            menu.update(Input::StartSelected),
            Effect::Pick(Picked::Leave(Leave::Suspend))
        );
        arrow(&mut menu, Named::ArrowUp);
        assert_eq!(menu.leaving, None);
        assert!(menu.current().is_some());
    }

    #[test]
    fn a_press_starts_what_is_in_view_and_brings_what_is_not() {
        let mut menu = menu();
        let far = menu.spots.iter().position(|spot| spot.page == 1).unwrap();
        assert_eq!(menu.update(Input::Press(far)), Effect::Focus);
        assert_eq!(menu.page(), 1);
        assert!(matches!(menu.update(Input::Press(far)), Effect::Pick(_)));
        assert_eq!(menu.update(Input::Press(9999)), Effect::None);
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
        menu.update(Input::Arrange);
        let count = menu.results.len();
        let effect = menu.update(Input::Hide(tool(ToolId::CaptureRegion)));
        assert!(matches!(effect, Effect::Save(config) if config.home.hidden == ["shot region"]));
        assert_eq!(menu.results.len(), count, "still there to bring back");
        menu.update(Input::Arrange);
        let is_it =
            |entry: &Entry| matches!(entry, Entry::Tool(one) if one.id == ToolId::CaptureRegion);
        assert!(!menu.results.iter().any(is_it));
        menu.update(Input::Search("capture region".into()));
        assert_eq!(menu.tool().unwrap().id, ToolId::CaptureRegion);
    }

    #[test]
    fn pinned_tools_go_first_on_the_home() {
        let mut menu = menu();
        for id in [ToolId::Emoji, ToolId::Timer] {
            menu.update(Input::Pin(tool(id)));
        }
        menu.update(Input::Search(String::new()));
        assert_eq!(
            menu.update(Input::StartSelected),
            Effect::Pick(Picked::Tool(ToolId::Emoji))
        );
        menu.update(Input::Arrange);
        menu.update(Input::Select(0));
        menu.update(Input::Go(1, 0));
        assert_eq!(menu.spot(), Some((PINNED, 1)));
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
