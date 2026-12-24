//! What the catalogue remembers and how it reacts. Draws nothing.

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    ops::Range,
};

use desktop_core::catalogue::{Item, labels};
use iced::{
    keyboard::{Key, Modifiers, key::Named},
    mouse::ScrollDelta,
    widget::image,
};

/// How high a picture in the sidebar is, with the room below it.
pub const STEP: f32 = 168.0;

/// How high the sidebar is until it says so itself.
const HEIGHT: f32 = 900.0;

/// How far a touchpad moves for the next picture.
const TURN: f32 = 60.0;

/// How many pictures are read from disk at the same time.
const LOADERS: usize = 4;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Filter {
    All,
    Starred,
    Label(String),
    Month(String),
}

#[derive(Debug, Clone)]
pub enum Input {
    Search(String),
    /// What is typed in the field for labels.
    Labels(String),
    Filter(Filter),
    /// A click on a picture, counted from the first one.
    Click(usize),
    /// Two clicks.
    Open(usize),
    /// The sidebar shows this part: where it starts, and how high it is.
    Scrolled(f32, f32),
    /// The wheel turned over the large picture.
    Turn(ScrollDelta),
    Key(Key, Modifiers),
    /// Which keys are held.
    Held(Modifiers),
    Finish(Choice),
    Star,
    EditLabels,
    Delete,
    Close,
    /// A picture was loaded, or could not be.
    Loaded(String, Option<image::Handle>),
    /// The same for the large one.
    Enlarged(String, Option<image::Handle>),
    /// The text in a picture was read, or why not.
    Read(String, Result<String, String>),
    /// Something could not be done.
    Failed(String),
}

/// What to do with the chosen picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    Edit,
    Copy,
    Pin,
}

/// What the window has to do after an [`Input`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    None,
    Close,
    Finish(Choice, String),
    Save(Vec<Item>),
    Delete(Vec<String>),
    Restore(Vec<String>),
}

/// Something slow to do beside the window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Work {
    Load(String),
    Enlarge(String),
    Read(String),
}

pub struct Catalogue {
    pub query: String,
    pub filter: Filter,
    /// The labels while they are being changed.
    pub labels: Option<String>,
    pub notice: Option<String>,
    items: Vec<Item>,
    /// Indexes of the items to show.
    results: Vec<usize>,
    /// The place of the chosen one in `results`.
    selected: usize,
    /// The part of the sidebar that is visible.
    top: f32,
    height: f32,
    /// Where the sidebar has to go.
    jump: Option<f32>,
    /// What is left of the last turn of the wheel.
    turned: f32,
    /// Chosen together, to label or delete at once.
    marked: HashSet<String>,
    pictures: HashMap<String, Option<image::Handle>>,
    loading: HashSet<String>,
    /// Large ones, of the chosen picture and those beside it.
    large: HashMap<String, Option<image::Handle>>,
    enlarging: Option<String>,
    reading: bool,
    can_read: bool,
    held: Modifiers,
    /// The last ones that were deleted.
    deleted: Vec<(usize, Item)>,
}

impl Catalogue {
    pub fn new(items: Vec<Item>) -> Self {
        Self {
            query: String::new(),
            filter: Filter::All,
            labels: None,
            notice: None,
            results: (0..items.len()).collect(),
            items,
            selected: 0,
            top: 0.0,
            height: HEIGHT,
            jump: None,
            turned: 0.0,
            marked: HashSet::new(),
            pictures: HashMap::new(),
            loading: HashSet::new(),
            large: HashMap::new(),
            enlarging: None,
            reading: false,
            can_read: true,
            held: Modifiers::empty(),
            deleted: Vec::new(),
        }
    }

    pub fn update(&mut self, input: Input) -> Effect {
        let happens_alone = matches!(
            input,
            Input::Loaded(..)
                | Input::Enlarged(..)
                | Input::Read(..)
                | Input::Scrolled(..)
                | Input::Held(_)
                | Input::Failed(_)
        );
        if !happens_alone {
            self.notice = None;
        }
        match input {
            Input::Search(query) => {
                self.query = query;
                self.search();
                self.select(0);
            }
            Input::Labels(typed) => self.labels = Some(typed),
            Input::Filter(filter) => {
                self.filter = filter;
                self.labels = None;
                self.marked.clear();
                self.search();
                self.select(0);
            }
            Input::Click(place) => self.click(place),
            Input::Open(place) => {
                self.click(place);
                return self.finish(Choice::Edit);
            }
            Input::Scrolled(top, height) => (self.top, self.height) = (top, height),
            Input::Turn(delta) => self.turn(delta),
            Input::Key(key, modifiers) => return self.key(&key, modifiers),
            Input::Held(modifiers) => self.held = modifiers,
            Input::Finish(choice) => return self.finish(choice),
            Input::Star => return self.star(),
            Input::EditLabels => self.labels = self.current().map(|item| item.labels.join(", ")),
            Input::Delete => return self.delete(),
            Input::Close => return Effect::Close,
            Input::Loaded(id, picture) => {
                self.loading.remove(&id);
                self.pictures.insert(id, picture);
            }
            Input::Enlarged(id, picture) => {
                self.enlarging = None;
                self.large.insert(id, picture);
                self.forget_far();
            }
            Input::Read(id, text) => self.know(&id, text),
            Input::Failed(reason) => self.notice = Some(reason),
        }
        Effect::None
    }

    fn key(&mut self, key: &Key, modifiers: Modifiers) -> Effect {
        if self.labels.is_some() {
            match key {
                Key::Named(Named::Escape) => self.labels = None,
                Key::Named(Named::Enter) => return self.save_labels(),
                _ => {}
            }
            return Effect::None;
        }
        let page = ((self.height / STEP) as isize).max(1);
        match key.as_ref() {
            Key::Named(Named::Escape) if !self.marked.is_empty() => self.marked.clear(),
            Key::Named(Named::Escape) => return Effect::Close,
            Key::Named(Named::Enter) => return self.finish(Choice::Edit),
            Key::Named(Named::ArrowDown | Named::ArrowRight) => self.step(1, modifiers),
            Key::Named(Named::ArrowUp | Named::ArrowLeft) => self.step(-1, modifiers),
            Key::Named(Named::PageDown) => self.step(page, modifiers),
            Key::Named(Named::PageUp) => self.step(-page, modifiers),
            // Delete alone edits the search.
            Key::Named(Named::Delete) if modifiers.shift() => return self.delete(),
            Key::Character(key) if modifiers.control() => match key {
                "c" => return self.finish(Choice::Copy),
                "p" => return self.finish(Choice::Pin),
                "s" => return self.star(),
                "l" => return self.update(Input::EditLabels),
                "z" => return self.undo(),
                _ => {}
            },
            _ => {}
        }
        Effect::None
    }

    fn finish(&self, choice: Choice) -> Effect {
        self.current()
            .map_or(Effect::None, |item| Effect::Finish(choice, item.id.clone()))
    }

    /// With Ctrl, a click adds a picture to the marked ones or takes it out.
    fn click(&mut self, place: usize) {
        if place >= self.results.len() {
            return;
        }
        if self.held.control() {
            if self.marked.is_empty() {
                self.mark();
            }
            self.select(place);
            if let Some(id) = self.current().map(|item| item.id.clone())
                && !self.marked.remove(&id)
            {
                self.marked.insert(id);
            }
        } else {
            self.marked.clear();
            self.select(place);
        }
    }

    /// With Shift, the pictures on the way are marked.
    fn step(&mut self, places: isize, modifiers: Modifiers) {
        let target = self.selected.saturating_add_signed(places);
        if !modifiers.shift() {
            self.marked.clear();
            self.select(target);
            return;
        }
        self.mark();
        let target = target.min(self.results.len().saturating_sub(1));
        while self.selected != target {
            let next = if self.selected < target {
                self.selected + 1
            } else {
                self.selected - 1
            };
            self.select(next);
            self.mark();
        }
    }

    fn mark(&mut self) {
        if let Some(id) = self.current().map(|item| item.id.clone()) {
            self.marked.insert(id);
        }
    }

    /// The marked ones, or else the chosen one.
    fn targets(&self) -> Vec<usize> {
        if self.marked.is_empty() {
            return self
                .results
                .get(self.selected)
                .copied()
                .into_iter()
                .collect();
        }
        let items = self.items.iter().enumerate();
        items
            .filter(|(_, item)| self.marked.contains(&item.id))
            .map(|(index, _)| index)
            .collect()
    }

    fn change(&mut self, change: impl Fn(&mut Item)) -> Effect {
        let targets = self.targets();
        let mut changed = Vec::new();
        for index in targets {
            if let Some(item) = self.items.get_mut(index) {
                change(item);
                changed.push(item.clone());
            }
        }
        self.refresh();
        if changed.is_empty() {
            return Effect::None;
        }
        Effect::Save(changed)
    }

    fn star(&mut self) -> Effect {
        let starred = !self.current().is_some_and(|item| item.starred);
        self.change(|item| item.starred = starred)
    }

    fn save_labels(&mut self) -> Effect {
        let labels = labels(&self.labels.take().unwrap_or_default());
        self.change(|item| item.labels.clone_from(&labels))
    }

    fn delete(&mut self) -> Effect {
        let targets = self.targets();
        if targets.is_empty() {
            return Effect::None;
        }
        self.deleted.clear();
        // From the end, so the places before it stay right.
        for index in targets.into_iter().rev() {
            self.deleted.push((index, self.items.remove(index)));
        }
        self.marked.clear();
        self.refresh();
        self.notice = Some(match self.deleted.len() {
            1 => "Moved to the trash    Ctrl+Z brings it back".to_owned(),
            count => format!("Moved {count} pictures to the trash    Ctrl+Z brings them back"),
        });
        Effect::Delete(self.deleted_ids())
    }

    fn undo(&mut self) -> Effect {
        let ids = self.deleted_ids();
        while let Some((index, item)) = self.deleted.pop() {
            self.items.insert(index.min(self.items.len()), item);
        }
        self.refresh();
        if ids.is_empty() {
            return Effect::None;
        }
        Effect::Restore(ids)
    }

    fn deleted_ids(&self) -> Vec<String> {
        let deleted = self.deleted.iter();
        deleted.map(|(_, item)| item.id.clone()).collect()
    }

    fn know(&mut self, id: &str, text: Result<String, String>) {
        self.reading = false;
        match text {
            Ok(text) => {
                if let Some(item) = self.items.iter_mut().find(|item| item.id == id) {
                    item.text = Some(text);
                }
                if !self.query.is_empty() {
                    self.refresh();
                }
            }
            Err(reason) => {
                // It would fail again for the next picture.
                self.can_read = false;
                self.notice = Some(format!("Cannot search the text in pictures: {reason}"));
            }
        }
    }

    /// What to do next beside the window. Visible pictures go first, and text is
    /// read when there is nothing else to do.
    pub fn next_work(&mut self) -> Option<Work> {
        if self.enlarging.is_none() {
            let mut near = self.near();
            let wanted = near.find(|id| !self.large.contains_key(*id)).cloned();
            drop(near);
            if let Some(id) = wanted {
                self.enlarging = Some(id.clone());
                return Some(Work::Enlarge(id));
            }
        }
        if self.loading.len() < LOADERS {
            // The next page too, so scrolling does not show empty places.
            let near = self.results.iter().skip(self.shown().start);
            let wanted = near
                .take(self.shown().len() * 2)
                .filter_map(|index| self.items.get(*index))
                .map(|item| &item.id)
                .find(|id| !self.pictures.contains_key(*id) && !self.loading.contains(*id))
                .cloned();
            if let Some(id) = wanted {
                self.loading.insert(id.clone());
                return Some(Work::Load(id));
            }
        }
        if !self.loading.is_empty() || self.enlarging.is_some() || self.reading || !self.can_read {
            return None;
        }
        let id = self
            .items
            .iter()
            .find(|item| item.text.is_none())?
            .id
            .clone();
        self.reading = true;
        Some(Work::Read(id))
    }

    /// How many pictures were read, while that is not all of them.
    pub fn progress(&self) -> Option<(usize, usize)> {
        let read = self.items.iter().filter(|item| item.text.is_some()).count();
        (self.reading && read < self.items.len()).then_some((read, self.items.len()))
    }

    pub fn current(&self) -> Option<&Item> {
        self.items.get(*self.results.get(self.selected)?)
    }

    pub fn picture(&self, id: &str) -> Option<&image::Handle> {
        self.pictures.get(id)?.as_ref()
    }

    /// Whether it was tried and cannot be shown.
    pub fn is_broken(&self, id: &str) -> bool {
        matches!(self.pictures.get(id), Some(None))
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn count(&self) -> usize {
        self.results.len()
    }

    pub fn selected(&self) -> usize {
        self.selected
    }

    pub fn marked(&self) -> usize {
        self.marked.len()
    }

    pub fn is_marked(&self, item: &Item) -> bool {
        self.marked.contains(&item.id)
    }

    /// The places in the sidebar that can be seen, also partly.
    pub fn shown(&self) -> Range<usize> {
        let count = self.results.len();
        let first = ((self.top / STEP) as usize).min(count);
        let end = ((self.top + self.height) / STEP).ceil() as usize;
        first..end.clamp(first, count)
    }

    /// The picture at this place, and whether it is the chosen one.
    pub fn at(&self, place: usize) -> Option<(&Item, bool)> {
        let item = self.items.get(*self.results.get(place)?)?;
        Some((item, place == self.selected))
    }

    /// The large picture, once it is there.
    pub fn large(&self, id: &str) -> Option<&image::Handle> {
        self.large.get(id)?.as_ref()
    }

    /// Where the sidebar has to go, once.
    pub fn take_jump(&mut self) -> Option<f32> {
        self.jump.take()
    }

    /// The chosen picture and those beside it, in the order to load them.
    fn near(&self) -> impl Iterator<Item = &String> {
        let places = [
            Some(self.selected),
            Some(self.selected + 1),
            self.selected.checked_sub(1),
        ];
        let places = places.into_iter().flatten();
        places.filter_map(|place| Some(&self.at(place)?.0.id))
    }

    /// Large pictures take a lot of memory.
    fn forget_far(&mut self) {
        let near: HashSet<_> = self.near().cloned().collect();
        self.large.retain(|id, _| near.contains(id));
    }

    /// The choices at the side, with how many pictures each has. Months are in
    /// the order of the pictures.
    pub fn filters(&self) -> [Vec<(Filter, usize)>; 3] {
        let starred = self.items.iter().filter(|item| item.starred).count();
        let mut labels = BTreeMap::new();
        let mut months: Vec<(Filter, usize)> = Vec::new();
        for item in &self.items {
            for label in &item.labels {
                *labels.entry(label.clone()).or_insert(0) += 1;
            }
            match months.last_mut() {
                Some((Filter::Month(month), count)) if *month == item.month => *count += 1,
                _ => months.push((Filter::Month(item.month.clone()), 1)),
            }
        }
        let labels = labels.into_iter();
        [
            vec![(Filter::All, self.items.len()), (Filter::Starred, starred)],
            labels
                .map(|(label, count)| (Filter::Label(label), count))
                .collect(),
            months,
        ]
    }

    /// After a change: the same place, as far as it is still there.
    fn refresh(&mut self) {
        let gone = match &self.filter {
            Filter::Label(label) => !self.items.iter().any(|item| item.labels.contains(label)),
            Filter::Month(month) => !self.items.iter().any(|item| item.month == *month),
            Filter::All | Filter::Starred => false,
        };
        if gone {
            self.filter = Filter::All;
        }
        self.search();
        self.select(self.selected);
    }

    fn search(&mut self) {
        let query = self.query.to_lowercase();
        let is_shown = |item: &Item| {
            let passes = match &self.filter {
                Filter::All => true,
                Filter::Starred => item.starred,
                Filter::Label(label) => item.labels.contains(label),
                Filter::Month(month) => item.month == *month,
            };
            passes && item.matches(&query)
        };
        let items = self.items.iter().enumerate();
        self.results = items
            .filter(|(_, item)| is_shown(item))
            .map(|(index, _)| index)
            .collect();
    }

    fn select(&mut self, place: usize) {
        self.selected = place.min(self.results.len().saturating_sub(1));
        let above = self.selected as f32 * STEP;
        let lowest = (self.results.len() as f32 * STEP - self.height).max(0.0);
        // In a very low window the start of the picture counts.
        let top = self.top.max(above + STEP - self.height).min(above);
        self.top = top.min(lowest);
        self.jump = Some(self.top);
        self.forget_far();
    }

    /// Goes to the next picture or the one before it.
    fn turn(&mut self, delta: ScrollDelta) {
        self.turned -= match delta {
            ScrollDelta::Lines { y, .. } => y,
            ScrollDelta::Pixels { y, .. } => y / TURN,
        };
        let steps = self.turned.trunc();
        if steps != 0.0 {
            self.turned -= steps;
            self.step(steps as isize, Modifiers::empty());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn catalogue(count: usize) -> Catalogue {
        let item = |n: usize| Item {
            id: format!("{n}.png"),
            month: if n < 5 {
                "December 2026"
            } else {
                "November 2026"
            }
            .into(),
            text: Some(format!("text {n}")),
            ..Item::default()
        };
        Catalogue::new((0..count).map(item).collect())
    }

    fn press(catalogue: &mut Catalogue, key: Named, modifiers: Modifiers) -> Effect {
        catalogue.update(Input::Key(Key::Named(key), modifiers))
    }

    fn control(catalogue: &mut Catalogue, key: &str) -> Effect {
        catalogue.update(Input::Key(Key::Character(key.into()), Modifiers::CTRL))
    }

    fn current(catalogue: &Catalogue) -> &str {
        &catalogue.current().unwrap().id
    }

    #[test]
    fn the_sidebar_follows_the_chosen_picture() {
        let mut catalogue = catalogue(50);
        let none = Modifiers::empty();
        catalogue.update(Input::Scrolled(0.0, STEP * 4.5));
        for (key, place) in [
            (Named::ArrowDown, 1),
            (Named::PageDown, 5),
            (Named::PageDown, 9),
            (Named::ArrowUp, 8),
        ] {
            press(&mut catalogue, key, none);
            assert_eq!(catalogue.selected(), place);
            let top = catalogue.take_jump().unwrap();
            assert!(top <= place as f32 * STEP);
            assert!(top + STEP * 4.5 >= (place + 1) as f32 * STEP);
        }
        assert_eq!(catalogue.take_jump(), None);

        // Scrolling only looks around.
        catalogue.update(Input::Scrolled(STEP * 20.5, STEP * 4.5));
        assert_eq!(catalogue.shown(), 20..25);
        assert_eq!((catalogue.selected(), catalogue.take_jump()), (8, None));

        catalogue.update(Input::Search("text 3".into()));
        assert_eq!((catalogue.count(), catalogue.selected()), (14, 0));
        assert_eq!(catalogue.shown(), 0..5);
        catalogue.update(Input::Search("nothing".into()));
        assert_eq!(catalogue.shown(), 0..0);
    }

    #[test]
    fn the_wheel_goes_through_the_large_pictures() {
        let mut catalogue = catalogue(9);
        let lines = |y| Input::Turn(ScrollDelta::Lines { x: 0.0, y });
        let pixels = |y| Input::Turn(ScrollDelta::Pixels { x: 0.0, y });
        catalogue.update(lines(-1.0));
        catalogue.update(lines(-2.0));
        assert_eq!(current(&catalogue), "3.png");
        catalogue.update(pixels(40.0));
        assert_eq!(current(&catalogue), "3.png");
        catalogue.update(pixels(40.0));
        assert_eq!(current(&catalogue), "2.png");
    }

    #[test]
    fn only_large_pictures_nearby_are_kept() {
        let mut catalogue = catalogue(9);
        let mut order = Vec::new();
        for _ in 0..2 {
            while let Some(work) = catalogue.next_work() {
                match work {
                    Work::Enlarge(id) => {
                        order.push(id[..1].to_owned());
                        catalogue.update(Input::Enlarged(id, None));
                    }
                    Work::Load(id) => {
                        catalogue.update(Input::Loaded(id, None));
                    }
                    Work::Read(_) => {}
                }
            }
            catalogue.update(Input::Click(5));
        }
        assert_eq!(order.concat(), "01564");
        assert_eq!(catalogue.large.len(), 3);
    }

    #[test]
    fn several_are_labelled_at_once() {
        let mut catalogue = catalogue(10);
        press(&mut catalogue, Named::ArrowRight, Modifiers::SHIFT);
        press(&mut catalogue, Named::ArrowRight, Modifiers::SHIFT);
        assert_eq!(catalogue.marked(), 3);
        control(&mut catalogue, "l");
        catalogue.update(Input::Labels("work, bug".into()));
        let Effect::Save(saved) = press(&mut catalogue, Named::Enter, Modifiers::empty()) else {
            panic!("labels are saved");
        };
        assert_eq!(saved.len(), 3);
        assert_eq!(saved[0].labels, ["bug", "work"]);
        assert!(catalogue.labels.is_none());

        catalogue.update(Input::Filter(Filter::Label("bug".into())));
        assert_eq!(catalogue.count(), 3);
        let [_, labels, months] = catalogue.filters();
        assert_eq!(labels[0], (Filter::Label("bug".into()), 3));
        assert_eq!(months[0], (Filter::Month("December 2026".into()), 5));
    }

    #[test]
    fn deleting_can_be_undone_in_place() {
        let mut catalogue = catalogue(6);
        catalogue.update(Input::Click(1));
        catalogue.update(Input::Held(Modifiers::CTRL));
        catalogue.update(Input::Click(3));
        let Effect::Delete(ids) = press(&mut catalogue, Named::Delete, Modifiers::SHIFT) else {
            panic!("two are deleted");
        };
        assert_eq!(ids, ["3.png", "1.png"]);
        assert_eq!(catalogue.count(), 4);
        assert!(matches!(control(&mut catalogue, "z"), Effect::Restore(ids) if ids.len() == 2));
        let order: Vec<_> = catalogue
            .shown()
            .filter_map(|place| Some(&catalogue.at(place)?.0.id[..1]))
            .collect();
        assert_eq!(order.concat(), "012345");
        assert_eq!(control(&mut catalogue, "z"), Effect::None);
    }

    #[test]
    fn removing_the_last_label_leaves_its_filter() {
        let mut catalogue = catalogue(3);
        catalogue.update(Input::Labels("one".into()));
        press(&mut catalogue, Named::Enter, Modifiers::empty());
        catalogue.update(Input::Filter(Filter::Label("one".into())));
        catalogue.update(Input::Labels(String::new()));
        press(&mut catalogue, Named::Enter, Modifiers::empty());
        assert_eq!((&catalogue.filter, catalogue.count()), (&Filter::All, 3));
    }

    #[test]
    fn pictures_load_before_text_is_read() {
        let mut catalogue = catalogue(2);
        catalogue.items[1].text = None;
        assert_eq!(catalogue.next_work(), Some(Work::Enlarge("0.png".into())));
        assert_eq!(catalogue.next_work(), Some(Work::Load("0.png".into())));
        assert_eq!(catalogue.next_work(), Some(Work::Load("1.png".into())));
        assert_eq!(catalogue.next_work(), None);
        catalogue.update(Input::Enlarged("0.png".into(), None));
        assert_eq!(catalogue.next_work(), Some(Work::Enlarge("1.png".into())));
        catalogue.update(Input::Enlarged("1.png".into(), None));
        catalogue.update(Input::Loaded("0.png".into(), None));
        catalogue.update(Input::Loaded("1.png".into(), None));
        assert!(catalogue.is_broken("1.png"));
        assert_eq!(catalogue.next_work(), Some(Work::Read("1.png".into())));
        assert_eq!(
            (catalogue.next_work(), catalogue.progress()),
            (None, Some((1, 2)))
        );
        catalogue.update(Input::Search("hello".into()));
        assert_eq!(catalogue.count(), 0);
        catalogue.update(Input::Read("1.png".into(), Ok("Hello there".into())));
        assert_eq!(current(&catalogue), "1.png");
        // It was not near anything while it was not shown.
        assert_eq!(catalogue.next_work(), Some(Work::Enlarge("1.png".into())));
        assert_eq!(catalogue.next_work(), None);
    }
}
