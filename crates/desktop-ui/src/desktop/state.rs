//! What the "Your desktop" window shows and changes, without a screen.

use std::path::PathBuf;

use desktop_core::{
    Frame, ShellConfig,
    shell::{
        Accent, Corner, Density, Edge, Mode, Part, Place, Rotate, Screens, Widget, WidgetKind,
    },
};
use iced::{
    keyboard::{Key, Modifiers, key::Named},
    widget::image,
};

use crate::window::handle;

/// What the window asks of the program, in order.
#[derive(Debug, Clone, PartialEq)]
pub enum Job {
    /// Keep this, and make the desktop match it.
    Wear(Box<ShellConfig>),
    /// The bar and everything around it, now and at each login.
    Shell(bool),
    SaveSetup(String, Box<ShellConfig>),
    RemoveSetup(String),
}

/// What the program tells the window.
#[derive(Debug, Clone)]
pub enum News {
    Setups(Vec<(String, ShellConfig)>),
    /// The wallpaper that COSMIC shows when the setup names none.
    Behind(PathBuf),
    /// A small copy of a wallpaper.
    Picture(PathBuf, Frame),
    /// The bar did not start or stop, and is still this.
    Shell(bool),
    Problem(String),
}

/// What is there when the window opens.
#[derive(Debug, Clone, Default)]
pub struct Facts {
    pub config: ShellConfig,
    /// Whether the shell runs.
    pub is_on: bool,
    /// Whether COSMIC's own settings are here to change.
    pub has_cosmic: bool,
    /// Pictures to choose from.
    pub wallpapers: Vec<PathBuf>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Look,
    Bar,
    Parts,
    Widgets,
    Setups,
}

impl Tab {
    pub const ALL: [Self; 5] = [
        Self::Look,
        Self::Bar,
        Self::Parts,
        Self::Widgets,
        Self::Setups,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Look => "Look",
            Self::Bar => "Bar",
            Self::Parts => "On the bar",
            Self::Widgets => "Widgets",
            Self::Setups => "Setups",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Row {
    Wallpaper,
    Rotate,
    Theme,
    Accent,
    CosmicAccent,
    Tiles,
    SuperKey,
    Lock,
    Motion,
    Density,
    Edge,
    Hides,
    Size,
    Screens,
    Titles,
    Seconds,
    Part(Part),
    Widget(WidgetKind),
    /// Keeps what there is now under a new name.
    Keep,
    Setup(String),
    PutBack,
}

const SWITCH: [&str; 2] = ["Off", "On"];
/// The first leaves it to COSMIC's own settings.
const MODES: [(&str, Option<Mode>); 4] = [
    ("As it is", None),
    ("Dark", Some(Mode::Dark)),
    ("Light", Some(Mode::Light)),
    ("Auto", Some(Mode::Auto)),
];
const TILES: [(&str, Option<bool>); 3] = [
    ("As it is", None),
    ("Overlap", Some(false)),
    ("Side by side", Some(true)),
];
const ROTATE: [(&str, Rotate); 3] = [
    ("Never", Rotate::Never),
    ("Every 5 minutes", Rotate::Often),
    ("Every hour", Rotate::Hourly),
];
const SIZES: [(&str, u32); 3] = [("Slim", 36), ("Normal", 44), ("Large", 56)];
const DENSITIES: [(&str, Density); 2] = [("Roomy", Density::Roomy), ("Compact", Density::Compact)];
const SCREENS: [(&str, Screens); 2] = [("Main", Screens::Main), ("All", Screens::All)];
const PLACES: [(&str, Option<Place>); 4] = [
    ("Off", None),
    ("Start", Some(Place::Start)),
    ("Middle", Some(Place::Center)),
    ("End", Some(Place::End)),
];

#[derive(Debug, Clone)]
pub enum Input {
    Open(Tab),
    Point(usize),
    Choose(usize, usize),
    Key(Key, Modifiers),
    Type(String),
    /// Asks for a name first, and keeps the setup under it after that.
    Keep,
    Use(String),
    Remove(String),
    PutBack,
    Undo,
    News(Vec<News>),
    Close,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    None,
    Do(Vec<Job>),
    /// Give the field for a name the keyboard.
    Type,
    Close,
}

pub struct Page {
    pub facts: Facts,
    pub tab: Tab,
    pub selected: usize,
    pub setups: Vec<(String, ShellConfig)>,
    pub pictures: Vec<(PathBuf, image::Handle)>,
    /// What COSMIC shows when the setup has no wallpaper.
    pub behind: Option<PathBuf>,
    /// The name for a new setup while the user types it.
    pub typing: Option<String>,
    /// A setup that goes at the second press.
    pub doubted: Option<String>,
    pub problem: Option<String>,
    before: Vec<ShellConfig>,
}

impl Page {
    pub fn new(facts: Facts) -> Self {
        Self {
            facts,
            tab: Tab::Look,
            selected: 0,
            setups: Vec::new(),
            pictures: Vec::new(),
            behind: None,
            typing: None,
            doubted: None,
            problem: None,
            before: Vec::new(),
        }
    }

    pub fn config(&self) -> &ShellConfig {
        &self.facts.config
    }

    pub fn can_undo(&self) -> bool {
        !self.before.is_empty()
    }

    pub fn rows(&self) -> Vec<Row> {
        match self.tab {
            Tab::Look => {
                let ours = [Row::Accent, Row::Density, Row::Motion];
                if !self.facts.has_cosmic {
                    return ours.to_vec();
                }
                vec![
                    Row::Wallpaper,
                    Row::Rotate,
                    Row::Theme,
                    Row::Accent,
                    Row::CosmicAccent,
                    Row::Tiles,
                    Row::SuperKey,
                    Row::Lock,
                    Row::Density,
                    Row::Motion,
                ]
            }
            Tab::Bar => vec![
                Row::Edge,
                Row::Hides,
                Row::Size,
                Row::Screens,
                Row::Titles,
                Row::Seconds,
            ],
            Tab::Parts => {
                let bar = &self.config().bar;
                let on = [&bar.start, &bar.center, &bar.end].into_iter().flatten();
                let off = Part::ALL.iter().filter(|part| bar.place(**part).is_none());
                on.chain(off).copied().map(Row::Part).collect()
            }
            Tab::Widgets => WidgetKind::ALL.map(Row::Widget).to_vec(),
            Tab::Setups => {
                let setups = self.setups.iter().map(|(name, _)| Row::Setup(name.clone()));
                let mut rows = vec![Row::Keep];
                rows.extend(setups);
                rows.push(Row::PutBack);
                rows
            }
        }
    }

    /// The words of the choices in a row, and which is taken. Rows that do
    /// something have none. Wallpapers and accents show as pictures.
    pub fn choices(&self, row: &Row) -> (Vec<&'static str>, Option<usize>) {
        fn among<T: PartialEq, const N: usize>(
            all: [(&'static str, T); N],
            now: &T,
        ) -> (Vec<&'static str>, Option<usize>) {
            let at = all.iter().position(|(_, value)| value == now);
            (all.iter().map(|(name, _)| *name).collect(), at)
        }
        let switch = |on: bool| (SWITCH.to_vec(), Some(usize::from(on)));
        let config = self.config();
        let (look, bar, desktop) = (&config.look, &config.bar, &config.desktop);
        match row {
            Row::Wallpaper => {
                let now = desktop.wallpaper.as_ref();
                let at =
                    now.and_then(|now| self.facts.wallpapers.iter().position(|one| one == now));
                // The first place is for what COSMIC has itself.
                let at = at.map_or(usize::MAX, |at| at + 1);
                let at = if now.is_none() { 0 } else { at };
                (vec![""; self.facts.wallpapers.len() + 1], Some(at))
            }
            Row::Rotate => among(ROTATE, &desktop.rotate),
            Row::Theme => among(MODES, &desktop.theme),
            Row::Accent => among(Accent::ALL, &look.accent),
            Row::CosmicAccent => switch(desktop.accent),
            Row::Tiles => among(TILES, &desktop.tiles),
            Row::SuperKey => switch(self.config().home.super_key),
            Row::Lock => switch(desktop.lock),
            Row::Motion => switch(look.motion),
            Row::Density => among(DENSITIES, &look.density),
            Row::Edge => {
                let at = Edge::ALL.iter().position(|edge| *edge == bar.edge);
                let at = if self.facts.is_on {
                    at.map(|at| at + 1)
                } else {
                    Some(0)
                };
                let names = Edge::ALL.iter().map(|edge| edge.name());
                (["Off"].into_iter().chain(names).collect(), at)
            }
            Row::Hides => switch(bar.autohide),
            Row::Size => among(SIZES, &bar.thickness()),
            Row::Screens => among(SCREENS, &bar.screens),
            Row::Titles => switch(bar.titles),
            Row::Seconds => switch(bar.seconds),
            Row::Part(part) => among(PLACES, &bar.place(*part)),
            Row::Widget(kind) => {
                let now = config.widgets.iter().find(|widget| widget.kind == *kind);
                let at = now.and_then(|now| {
                    let at = Corner::ALL.iter().position(|corner| *corner == now.corner);
                    at.map(|at| at + 1)
                });
                let names = Corner::ALL.iter().map(|corner| corner.name());
                (
                    ["Off"].into_iter().chain(names).collect(),
                    Some(at.unwrap_or(0)),
                )
            }
            Row::Keep | Row::Setup(_) | Row::PutBack => (Vec::new(), None),
        }
    }

    pub fn update(&mut self, input: Input) -> Effect {
        if !matches!(input, Input::News(_) | Input::Point(_)) {
            self.problem = None;
        }
        if !matches!(
            input,
            Input::News(_) | Input::Point(_) | Input::Remove(_) | Input::Key(..)
        ) {
            self.doubted = None;
        }
        match input {
            Input::Open(tab) => {
                self.tab = tab;
                self.selected = 0;
                self.typing = None;
                Effect::None
            }
            Input::Point(row) => {
                self.selected = row;
                Effect::None
            }
            Input::Choose(row, choice) => {
                self.selected = row;
                match self.rows().get(row) {
                    Some(row) => self.choose(&row.clone(), choice),
                    None => Effect::None,
                }
            }
            Input::Key(key, modifiers) => self.key(&key, modifiers),
            Input::Type(name) => {
                self.typing = Some(name);
                Effect::None
            }
            Input::Keep => self.keep(),
            Input::Use(name) => {
                let setup = self.setups.iter().find(|(one, _)| *one == name);
                match setup.map(|(_, setup)| setup.clone()) {
                    Some(setup) => self.change(|config| *config = setup),
                    None => Effect::None,
                }
            }
            Input::Remove(name) => {
                if self.doubted.as_ref() != Some(&name) {
                    self.doubted = Some(name);
                    return Effect::None;
                }
                self.doubted = None;
                Effect::Do(vec![Job::RemoveSetup(name)])
            }
            Input::PutBack => self.change(|config| config.desktop = Default::default()),
            Input::Undo => match self.before.pop() {
                Some(before) => {
                    self.facts.config = before;
                    self.wear()
                }
                None => Effect::None,
            },
            Input::News(news) => {
                for one in news {
                    self.hear(one);
                }
                Effect::None
            }
            Input::Close if self.typing.is_some() => {
                self.typing = None;
                Effect::None
            }
            Input::Close => Effect::Close,
        }
    }

    fn hear(&mut self, news: News) {
        match news {
            News::Setups(setups) => {
                self.setups = setups;
                self.selected = self.selected.min(self.rows().len() - 1);
            }
            News::Behind(path) => self.behind = Some(path),
            News::Picture(path, picture) => self.pictures.push((path, handle(&picture))),
            News::Shell(on) => self.facts.is_on = on,
            News::Problem(problem) => self.problem = Some(problem),
        }
    }

    fn wear(&self) -> Effect {
        Effect::Do(vec![Job::Wear(Box::new(self.config().clone()))])
    }

    /// Changes the setup, so that it can be undone.
    fn change(&mut self, change: impl FnOnce(&mut ShellConfig)) -> Effect {
        let before = self.config().clone();
        change(&mut self.facts.config);
        if *self.config() == before {
            return Effect::None;
        }
        self.before.push(before);
        self.wear()
    }

    fn keep(&mut self) -> Effect {
        let Some(name) = self.typing.take() else {
            self.typing = Some(String::new());
            return Effect::Type;
        };
        if name.trim().is_empty() {
            return Effect::None;
        }
        let config = Box::new(self.config().clone());
        Effect::Do(vec![Job::SaveSetup(name.trim().to_owned(), config)])
    }

    fn choose(&mut self, row: &Row, choice: usize) -> Effect {
        let on = choice == 1;
        match row {
            Row::Edge => return self.choose_edge(choice),
            Row::Keep => return self.update(Input::Keep),
            Row::Setup(name) => return self.update(Input::Use(name.clone())),
            Row::PutBack => return self.update(Input::PutBack),
            _ => {}
        }
        let wallpaper = choice
            .checked_sub(1)
            .and_then(|at| self.facts.wallpapers.get(at).cloned());
        self.change(|config| {
            let (look, bar, desktop) = (&mut config.look, &mut config.bar, &mut config.desktop);
            let home = &mut config.home;
            match row {
                Row::Wallpaper => desktop.wallpaper = wallpaper,
                Row::Rotate => pick(&mut desktop.rotate, ROTATE, choice),
                Row::Theme => pick(&mut desktop.theme, MODES, choice),
                Row::Accent => pick(&mut look.accent, Accent::ALL, choice),
                Row::CosmicAccent => desktop.accent = on,
                Row::Tiles => pick(&mut desktop.tiles, TILES, choice),
                Row::SuperKey => home.super_key = on,
                Row::Lock => desktop.lock = on,
                Row::Motion => look.motion = on,
                Row::Density => pick(&mut look.density, DENSITIES, choice),
                Row::Hides => bar.autohide = on,
                Row::Size => pick(&mut bar.size, SIZES, choice),
                Row::Screens => pick(&mut bar.screens, SCREENS, choice),
                Row::Titles => bar.titles = on,
                Row::Seconds => bar.seconds = on,
                Row::Part(part) => {
                    let mut place = bar.place(*part);
                    pick(&mut place, PLACES, choice);
                    if place != bar.place(*part) {
                        bar.put(*part, place);
                    }
                }
                Row::Widget(kind) => {
                    let corner = choice.checked_sub(1).and_then(|at| Corner::ALL.get(at));
                    config.widgets.retain(|widget| widget.kind != *kind);
                    config.widgets.extend(corner.map(|corner| Widget {
                        kind: *kind,
                        corner: *corner,
                    }));
                    // In one order, so a setup stays the same one when a
                    // widget goes and comes back.
                    config.widgets.sort_by_key(|widget| {
                        WidgetKind::ALL.iter().position(|kind| *kind == widget.kind)
                    });
                }
                Row::Edge | Row::Keep | Row::Setup(_) | Row::PutBack => {}
            }
        })
    }

    /// Off is not in the setup: it is the shell itself.
    fn choose_edge(&mut self, choice: usize) -> Effect {
        let edge = choice.checked_sub(1).and_then(|at| Edge::ALL.get(at));
        let Some(edge) = edge else {
            let was_on = std::mem::take(&mut self.facts.is_on);
            return match was_on {
                true => Effect::Do(vec![Job::Shell(false)]),
                false => Effect::None,
            };
        };
        let changed = self.change(|config| config.bar.edge = *edge);
        let Effect::Do(mut jobs) = changed else {
            return self.turn_on(Vec::new());
        };
        if !self.facts.is_on {
            jobs = match self.turn_on(jobs) {
                Effect::Do(jobs) => jobs,
                _ => Vec::new(),
            };
        }
        Effect::Do(jobs)
    }

    fn turn_on(&mut self, mut jobs: Vec<Job>) -> Effect {
        if self.facts.is_on {
            return Effect::None;
        }
        self.facts.is_on = true;
        jobs.push(Job::Shell(true));
        Effect::Do(jobs)
    }

    fn key(&mut self, key: &Key, modifiers: Modifiers) -> Effect {
        let was_doubted = self.doubted.take();
        let rows = self.rows();
        let row = rows.get(self.selected).cloned();
        if self.typing.is_some() {
            // The field has the other keys.
            return match key.as_ref() {
                Key::Named(Named::Escape) => self.update(Input::Close),
                Key::Named(Named::Enter) => self.keep(),
                _ => Effect::None,
            };
        }
        match (key.as_ref(), row) {
            (Key::Named(Named::Escape), _) => return Effect::Close,
            (Key::Character("z"), _) if modifiers.control() => return self.update(Input::Undo),
            (Key::Named(Named::Tab), _) => {
                let at = Tab::ALL.iter().position(|tab| *tab == self.tab);
                let step = if modifiers.shift() {
                    Tab::ALL.len() - 1
                } else {
                    1
                };
                let next = (at.unwrap_or(0) + step) % Tab::ALL.len();
                return self.update(Input::Open(Tab::ALL[next]));
            }
            (Key::Named(Named::ArrowUp | Named::ArrowDown), Some(Row::Part(part)))
                if modifiers.shift() =>
            {
                let by = if *key == Key::Named(Named::ArrowUp) {
                    -1
                } else {
                    1
                };
                let effect = self.change(|config| config.bar.shift(part, by));
                let rows = self.rows();
                let at = rows.iter().position(|row| *row == Row::Part(part));
                self.selected = at.unwrap_or(self.selected);
                return effect;
            }
            (Key::Named(Named::ArrowDown), _) => self.selected = (self.selected + 1) % rows.len(),
            (Key::Named(Named::ArrowUp), _) => {
                self.selected = (self.selected + rows.len() - 1) % rows.len();
            }
            (Key::Named(Named::Delete), Some(Row::Setup(name))) => {
                self.doubted = was_doubted;
                return self.update(Input::Remove(name));
            }
            (Key::Named(Named::ArrowRight | Named::ArrowLeft | Named::Enter), Some(row)) => {
                let (choices, now) = self.choices(&row);
                let is_enter = *key == Key::Named(Named::Enter);
                if choices.is_empty() {
                    // Only Enter does something that is more than a choice.
                    return if is_enter {
                        self.choose(&row, 0)
                    } else {
                        Effect::None
                    };
                }
                let count = choices.len();
                let next = match (key.as_ref(), now.filter(|now| *now < count)) {
                    (_, None) => 0,
                    (Key::Named(Named::ArrowLeft), Some(now)) => now.saturating_sub(1),
                    (Key::Named(Named::ArrowRight), Some(now)) => (now + 1).min(count - 1),
                    (_, Some(now)) => (now + 1) % count,
                };
                return self.choose(&row, next);
            }
            _ => {}
        }
        Effect::None
    }
}

fn pick<T, const N: usize>(value: &mut T, all: [(&'static str, T); N], at: usize) {
    if let Some((_, one)) = all.into_iter().nth(at) {
        *value = one;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page() -> Page {
        Page::new(Facts {
            has_cosmic: true,
            wallpapers: vec!["/a.png".into(), "/b.png".into()],
            ..Facts::default()
        })
    }

    fn press(page: &mut Page, key: Named) -> Effect {
        page.update(Input::Key(Key::Named(key), Modifiers::empty()))
    }

    fn worn(effect: &Effect) -> &ShellConfig {
        match effect {
            Effect::Do(jobs) => match &jobs[0] {
                Job::Wear(config) => config,
                other => panic!("{other:?}"),
            },
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn every_choice_of_every_row_is_kept_and_undone() {
        for tab in Tab::ALL {
            let mut page = page();
            page.update(Input::Open(tab));
            for row in page.rows() {
                let (choices, _) = page.choices(&row);
                for choice in (0..choices.len()).rev() {
                    if matches!((&row, choice), (Row::Edge, 0)) {
                        continue;
                    }
                    page.choose(&row, choice);
                    assert_eq!(page.choices(&row).1, Some(choice), "{row:?}");
                }
            }
            while page.can_undo() {
                page.update(Input::Undo);
            }
            assert_eq!(*page.config(), ShellConfig::default());
        }
    }

    #[test]
    fn arrows_change_the_selected_row_and_stop_at_the_ends() {
        let mut page = page();
        assert_eq!(press(&mut page, Named::ArrowLeft), Effect::None);
        let effect = press(&mut page, Named::ArrowRight);
        assert_eq!(
            worn(&effect).desktop.wallpaper,
            Some(PathBuf::from("/a.png"))
        );
        press(&mut page, Named::ArrowRight);
        assert_eq!(press(&mut page, Named::ArrowRight), Effect::None);
        // Enter goes round.
        let effect = press(&mut page, Named::Enter);
        assert_eq!(worn(&effect).desktop.wallpaper, None);
    }

    #[test]
    fn a_side_turns_the_bar_on_and_off_turns_it_off() {
        let mut page = page();
        page.update(Input::Open(Tab::Bar));
        let effect = page.update(Input::Choose(0, 1));
        let Effect::Do(jobs) = effect else { panic!() };
        // First what it looks like, so it does not start in the wrong place.
        assert!(matches!(&jobs[..], [Job::Wear(_), Job::Shell(true)]));
        assert_eq!(
            page.update(Input::Choose(0, 0)),
            Effect::Do(vec![Job::Shell(false)])
        );
        // The same side as before only turns it on.
        assert_eq!(
            page.update(Input::Choose(0, 1)),
            Effect::Do(vec![Job::Shell(true)])
        );
    }

    #[test]
    fn a_part_keeps_the_selection_while_it_moves() {
        let mut page = page();
        page.update(Input::Open(Tab::Parts));
        let down = Input::Key(Key::Named(Named::ArrowDown), Modifiers::SHIFT);
        page.update(down);
        assert_eq!(page.rows()[page.selected], Row::Part(Part::Home));
        assert_eq!(page.selected, 1);
    }

    #[test]
    fn a_setup_gets_a_name_and_goes_at_the_second_press() {
        let mut page = page();
        page.update(Input::Open(Tab::Setups));
        assert_eq!(press(&mut page, Named::Enter), Effect::Type);
        page.update(Input::Type(" Work ".into()));
        let Effect::Do(jobs) = page.update(Input::Keep) else {
            panic!()
        };
        assert!(matches!(&jobs[0], Job::SaveSetup(name, _) if name == "Work"));
        let mut other = ShellConfig::default();
        other.bar.autohide = true;
        page.update(Input::News(vec![News::Setups(vec![(
            "Work".into(),
            other,
        )])]));
        page.update(Input::Point(1));
        assert!(worn(&press(&mut page, Named::Enter)).bar.autohide);
        assert_eq!(press(&mut page, Named::Delete), Effect::None);
        assert_eq!(
            press(&mut page, Named::Delete),
            Effect::Do(vec![Job::RemoveSetup("Work".into())])
        );
        // Another key in between is no second press.
        press(&mut page, Named::Delete);
        press(&mut page, Named::ArrowDown);
        press(&mut page, Named::ArrowUp);
        assert_eq!(press(&mut page, Named::Delete), Effect::None);
    }

    #[test]
    fn escape_first_leaves_the_field() {
        let mut page = page();
        page.update(Input::Keep);
        assert_eq!(press(&mut page, Named::Escape), Effect::None);
        assert_eq!(press(&mut page, Named::Escape), Effect::Close);
    }

    #[test]
    fn putting_cosmic_back_leaves_our_own_bar_alone() {
        let mut page = page();
        page.change(|config| {
            config.desktop.tiles = Some(true);
            config.bar.seconds = true;
        });
        let effect = page.update(Input::PutBack);
        assert_eq!(worn(&effect).desktop, Default::default());
        assert!(worn(&effect).bar.seconds);
    }
}
