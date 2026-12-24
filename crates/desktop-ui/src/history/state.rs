//! What the history window remembers and how it reacts. Draws nothing.

use std::time::{Duration, SystemTime};

use desktop_core::clip::{Clip, ClipContent};
use iced::{
    keyboard::{self, key::Named},
    widget::image,
};

use crate::widgets::Choice;

/// How many rows fit in the list.
pub const ROWS: usize = 8;

#[derive(Debug, Clone)]
pub enum Input {
    Search(String),
    /// The pointer moved onto a row. Counted from the first visible one.
    Point(usize),
    /// The wheel turned: up is negative.
    Scroll(isize),
    Key(keyboard::Key, keyboard::Modifiers),
    Copy,
    Close,
}

/// What the window has to do after an [`Input`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    None,
    Close,
    Copy(u64),
    Delete(u64),
}

pub struct History {
    pub query: String,
    list: Choice,
    /// The picture of the selected clip, once loaded.
    pub picture: Option<(u64, image::Handle)>,
    clips: Vec<Clip>,
    /// Indexes of the clips that match the search.
    results: Vec<usize>,
    opened: SystemTime,
}

impl History {
    pub fn new(clips: Vec<Clip>) -> Self {
        Self {
            query: String::new(),
            list: Choice::default(),
            picture: None,
            results: (0..clips.len()).collect(),
            clips,
            opened: SystemTime::now(),
        }
    }

    pub fn update(&mut self, input: Input) -> Effect {
        match input {
            Input::Search(query) => {
                self.query = query;
                self.search();
                self.select(0);
            }
            Input::Point(row) => self.list.point(row, self.results.len()),
            Input::Scroll(rows) => self.move_by(rows),
            Input::Key(key, modifiers) => return self.key(&key, modifiers),
            Input::Copy => {
                if let Some(clip) = self.current() {
                    return Effect::Copy(clip.id);
                }
            }
            Input::Close => return Effect::Close,
        }
        Effect::None
    }

    fn key(&mut self, key: &keyboard::Key, modifiers: keyboard::Modifiers) -> Effect {
        match key {
            keyboard::Key::Named(Named::Escape) => return Effect::Close,
            keyboard::Key::Named(Named::ArrowDown) => self.move_by(1),
            keyboard::Key::Named(Named::ArrowUp) => self.move_by(-1),
            keyboard::Key::Named(Named::PageDown) => self.move_by(ROWS as isize),
            keyboard::Key::Named(Named::PageUp) => self.move_by(-(ROWS as isize)),
            // Delete alone edits the search.
            keyboard::Key::Named(Named::Delete) if modifiers.shift() => {
                if let Some(id) = self.current().map(|clip| clip.id) {
                    self.clips.retain(|clip| clip.id != id);
                    self.search();
                    self.select(self.list.selected);
                    return Effect::Delete(id);
                }
            }
            _ => {}
        }
        Effect::None
    }

    pub fn current(&self) -> Option<&Clip> {
        self.clips.get(*self.results.get(self.list.selected)?)
    }

    /// The place of the selected clip among those that match.
    pub fn selected(&self) -> usize {
        self.list.selected
    }

    pub fn is_empty(&self) -> bool {
        self.clips.is_empty()
    }

    /// How many clips match.
    pub fn count(&self) -> usize {
        self.results.len()
    }

    /// The visible clips, and whether each is selected.
    pub fn rows(&self) -> impl Iterator<Item = (&Clip, bool)> {
        let visible = self
            .results
            .iter()
            .enumerate()
            .skip(self.list.first())
            .take(ROWS);
        visible.filter_map(|(place, index)| {
            let clip = self.clips.get(*index)?;
            Some((clip, place == self.list.selected))
        })
    }

    pub fn age(&self, clip: &Clip) -> String {
        age(self.opened.duration_since(clip.copied).unwrap_or_default())
    }

    fn search(&mut self) {
        let query = self.query.to_lowercase();
        let words: Vec<_> = query.split_whitespace().collect();
        let matches = |clip: &Clip| {
            let text = match &clip.content {
                ClipContent::Text(text) => text.to_lowercase(),
                ClipContent::Picture => "picture image screenshot".to_owned(),
            };
            words.iter().all(|word| text.contains(word))
        };
        let clips = self.clips.iter().enumerate();
        self.results = clips
            .filter(|(_, clip)| matches(clip))
            .map(|(index, _)| index)
            .collect();
    }

    fn move_by(&mut self, rows: isize) {
        self.select(self.list.selected.saturating_add_signed(rows));
    }

    fn select(&mut self, place: usize) {
        self.list.select(place, self.results.len(), ROWS);
    }
}

fn age(age: Duration) -> String {
    match age.as_secs() / 60 {
        0 => "just now".to_owned(),
        minutes @ 1..60 => format!("{minutes} min ago"),
        minutes @ 60..1440 => format!("{} h ago", minutes / 60),
        minutes => format!("{} d ago", minutes / 1440),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn history(count: u64) -> History {
        let clip = |id: u64| Clip {
            id,
            copied: SystemTime::now(),
            content: ClipContent::Text(format!("Clip {id}")),
        };
        History::new((0..count).rev().map(clip).collect())
    }

    fn press(history: &mut History, key: Named, modifiers: keyboard::Modifiers) -> Effect {
        history.update(Input::Key(keyboard::Key::Named(key), modifiers))
    }

    #[test]
    fn the_selected_clip_stays_visible() {
        let mut history = history(30);
        let none = keyboard::Modifiers::empty();
        for key in [Named::PageDown, Named::ArrowDown, Named::PageUp] {
            press(&mut history, key, none);
            assert_eq!(history.rows().filter(|(_, selected)| *selected).count(), 1);
            assert_eq!(history.rows().count(), ROWS);
        }
        assert_eq!(history.selected(), 1);
        for _ in 0..9 {
            press(&mut history, Named::PageDown, none);
        }
        assert_eq!(history.current().unwrap().id, 0);
    }

    #[test]
    fn searching_needs_every_word_in_any_case() {
        let mut history = history(30);
        history.update(Input::Search("29 cLIP".into()));
        assert_eq!(history.count(), 1);
        assert_eq!(history.update(Input::Copy), Effect::Copy(29));
        history.update(Input::Search("nothing like it".into()));
        assert_eq!(history.update(Input::Copy), Effect::None);
    }

    #[test]
    fn deleting_goes_on_to_the_next_clip() {
        let mut history = history(2);
        let shift = keyboard::Modifiers::SHIFT;
        let delete = |history: &mut History, held| press(history, Named::Delete, held);
        assert_eq!(
            delete(&mut history, keyboard::Modifiers::empty()),
            Effect::None
        );
        assert_eq!(delete(&mut history, shift), Effect::Delete(1));
        assert_eq!(delete(&mut history, shift), Effect::Delete(0));
        assert_eq!(delete(&mut history, shift), Effect::None);
        assert!(history.is_empty());
    }

    #[test]
    fn ages_are_short() {
        let minutes = |count: u64| age(Duration::from_secs(count * 60));
        assert_eq!(minutes(0), "just now");
        assert_eq!(minutes(59), "59 min ago");
        assert_eq!(minutes(125), "2 h ago");
        assert_eq!(minutes(3000), "2 d ago");
    }
}
