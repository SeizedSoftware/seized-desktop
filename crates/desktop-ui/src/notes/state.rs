//! What the notes window remembers and how it reacts. Notes are saved by
//! themselves: while typing, and before anything else happens to them.

use std::time::SystemTime;

use desktop_core::note::{Note, NoteKind, NoteStore};
use iced::{
    keyboard::{Key, Modifiers, key::Named},
    widget::text_editor::{Action, Content},
};

use crate::widgets::Choice;

/// How many rows fit in the list.
pub const ROWS: usize = 8;

#[derive(Debug, Clone)]
pub enum Input {
    Search(String),
    Edit(Action),
    /// Counted from the first visible row.
    Open(usize),
    Delete(usize),
    DeleteCurrent,
    Scroll(isize),
    New,
    Undo,
    /// Take the text of the open snippet.
    Copy,
    Pin,
    Key(Key, Modifiers),
    /// Saves what was typed.
    Tick,
    Close,
}

/// What the window has to do after an [`Input`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    None,
    /// The keyboard goes to the note.
    Write,
    /// The keyboard goes to the search field.
    Search,
    Pin(String),
    Copy(String),
    Close,
}

pub struct Notes {
    pub kind: NoteKind,
    pub query: String,
    pub content: Content,
    /// What went wrong last.
    pub problem: Option<String>,
    store: Box<dyn NoteStore>,
    notes: Vec<Note>,
    /// Indexes of the notes that match the search.
    results: Vec<usize>,
    list: Choice,
    /// The note in the editor. `None` for a new one.
    current: Option<String>,
    is_changed: bool,
    is_searching: bool,
    /// The last deleted note is last.
    deleted: Vec<Note>,
}

impl Notes {
    pub fn new(kind: NoteKind, store: Box<dyn NoteStore>) -> Self {
        let notes = store.notes();
        let mut window = Self {
            kind,
            query: String::new(),
            content: Content::new(),
            problem: None,
            store,
            results: (0..notes.len()).collect(),
            notes,
            list: Choice::default(),
            current: None,
            is_changed: false,
            // A note is to write, a snippet to find.
            is_searching: kind == NoteKind::Snippet,
            deleted: Vec::new(),
        };
        if kind == NoteKind::Snippet {
            window.show(0);
        }
        window
    }

    pub fn update(&mut self, input: Input) -> Effect {
        match input {
            Input::Edit(action) => {
                self.is_searching = false;
                self.is_changed |= action.is_edit();
                self.content.perform(action);
            }
            Input::Tick => self.save(),
            Input::Search(query) => {
                self.save();
                self.is_searching = true;
                self.query = query;
                self.search();
                if let Some(first) = self.results.first() {
                    self.show(*first);
                }
            }
            Input::Open(row) => {
                self.leave();
                if let Some(note) = self.results.get(self.list.first() + row) {
                    self.show(*note);
                }
                return self.focus(false);
            }
            Input::Scroll(rows) => self.move_by(rows),
            Input::Delete(row) => {
                let note = self.results.get(self.list.first() + row);
                let id = note.map(|note| self.notes[*note].id.clone());
                if let Some(id) = id {
                    self.delete(&id);
                }
            }
            Input::DeleteCurrent => {
                self.save();
                match self.current.clone() {
                    Some(id) => self.delete(&id),
                    None => self.start(),
                }
            }
            Input::New => {
                self.leave();
                self.start();
                return self.focus(false);
            }
            Input::Undo => self.undo(),
            Input::Copy => {
                self.save();
                let text = self.text();
                let is_listed = self.place().is_some();
                if self.kind == NoteKind::Snippet && is_listed && !text.is_empty() {
                    return Effect::Copy(text);
                }
            }
            Input::Pin => {
                self.save();
                let text = self.text();
                if !text.is_empty() {
                    return Effect::Pin(text);
                }
            }
            Input::Key(key, modifiers) => return self.key(&key, modifiers),
            Input::Close => {
                self.leave();
                // Better an open window than a lost note.
                if self.problem.is_none() {
                    return Effect::Close;
                }
            }
        }
        Effect::None
    }

    fn key(&mut self, key: &Key, modifiers: Modifiers) -> Effect {
        let input = match key.as_ref() {
            Key::Named(Named::Escape) => {
                // A second time closes it whatever is wrong.
                let failed = self.problem.is_some();
                let effect = self.update(Input::Close);
                return if failed { Effect::Close } else { effect };
            }
            Key::Named(Named::Tab) => return self.focus(!self.is_searching),
            Key::Named(Named::Enter)
                if self.kind == NoteKind::Snippet && (self.is_searching || modifiers.control()) =>
            {
                Input::Copy
            }
            Key::Named(Named::Enter) if self.is_searching => return self.focus(false),
            Key::Named(Named::Delete) if self.is_searching => Input::DeleteCurrent,
            Key::Named(Named::ArrowUp) if self.is_searching || modifiers.alt() => Input::Scroll(-1),
            Key::Named(Named::ArrowDown) if self.is_searching || modifiers.alt() => {
                Input::Scroll(1)
            }
            Key::Character("n") if modifiers.control() => Input::New,
            Key::Character("d") if modifiers.control() => Input::DeleteCurrent,
            Key::Character("z") if modifiers.control() => Input::Undo,
            Key::Character("p") if modifiers.control() => Input::Pin,
            Key::Character("f") if modifiers.control() => return self.focus(true),
            _ => return Effect::None,
        };
        self.update(input)
    }

    /// The visible notes, and whether each is open.
    pub fn rows(&self) -> impl Iterator<Item = (&Note, bool)> {
        let visible = self.results.iter().skip(self.list.first()).take(ROWS);
        visible.map(|index| {
            let note = &self.notes[*index];
            (note, self.current.as_ref() == Some(&note.id))
        })
    }

    pub fn count(&self) -> usize {
        self.results.len()
    }

    pub fn is_empty(&self) -> bool {
        self.notes.is_empty()
    }

    /// The note that [`Input::Undo`] would bring back.
    pub fn last_deleted(&self) -> Option<&Note> {
        self.deleted.last()
    }

    fn text(&self) -> String {
        self.content.text().trim_end().to_owned()
    }

    fn focus(&mut self, on_search: bool) -> Effect {
        self.is_searching = on_search;
        if on_search {
            Effect::Search
        } else {
            Effect::Write
        }
    }

    /// An empty note is not saved: it may only be empty for a moment.
    fn save(&mut self) {
        let text = self.text();
        if !self.is_changed || text.is_empty() {
            return;
        }
        match self.store.save(self.current.as_deref(), &text) {
            Ok(id) => {
                self.is_changed = false;
                self.problem = None;
                self.notes.retain(|note| note.id != id);
                self.notes.insert(
                    0,
                    Note {
                        id: id.clone(),
                        text,
                        changed: SystemTime::now(),
                    },
                );
                self.current = Some(id);
                self.search();
            }
            Err(problem) => self.problem = Some(problem),
        }
    }

    /// Before another note takes its place. One that was emptied is deleted.
    fn leave(&mut self) {
        self.save();
        if let Some(id) = self.current.clone().filter(|_| self.text().is_empty()) {
            self.delete(&id);
        }
    }

    fn start(&mut self) {
        self.current = None;
        self.is_changed = false;
        self.content = Content::new();
    }

    fn show(&mut self, index: usize) {
        let Some(note) = self.notes.get(index) else {
            return;
        };
        self.current = Some(note.id.clone());
        self.is_changed = false;
        self.content = Content::with_text(&note.text);
        self.scroll();
    }

    fn delete(&mut self, id: &str) {
        let Some(index) = self.notes.iter().position(|note| note.id == id) else {
            return;
        };
        if let Err(problem) = self.store.delete(id) {
            self.problem = Some(problem);
            return;
        }
        self.problem = None;
        self.deleted.push(self.notes.remove(index));
        let place = self.results.iter().position(|result| *result == index);
        self.search();
        if self.current.as_deref() != Some(id) {
            return;
        }
        // On to the one that took its place in the list.
        let last = self.results.len().saturating_sub(1);
        match self.results.get(place.unwrap_or(0).min(last)) {
            Some(next) => self.show(*next),
            None => self.start(),
        }
    }

    fn undo(&mut self) {
        let Some(note) = self.deleted.pop() else {
            return;
        };
        self.leave();
        if let Err(problem) = self.store.restore(&note.id) {
            self.problem = Some(problem);
            return;
        }
        self.problem = None;
        let newer = |other: &Note| other.changed > note.changed;
        let index = self.notes.iter().take_while(|other| newer(other)).count();
        self.notes.insert(index, note);
        self.query.clear();
        self.search();
        self.show(index);
    }

    fn search(&mut self) {
        let query = self.query.to_lowercase();
        let words: Vec<_> = query.split_whitespace().collect();
        let notes = self.notes.iter().enumerate();
        self.results = notes
            .filter(|(_, note)| {
                let text = note.text.to_lowercase();
                words.iter().all(|word| text.contains(word))
            })
            .map(|(index, _)| index)
            .collect();
        self.scroll();
    }

    /// Where the open note is in the list.
    fn place(&self) -> Option<usize> {
        let current = self.current.as_ref()?;
        let mut results = self.results.iter();
        results.position(|index| self.notes[*index].id == *current)
    }

    fn scroll(&mut self) {
        let place = self.place().unwrap_or(0);
        self.list.select(place, self.results.len(), ROWS);
    }

    fn move_by(&mut self, rows: isize) {
        self.leave();
        let place = match self.place() {
            Some(place) => place.saturating_add_signed(rows),
            None => 0,
        };
        let last = self.results.len().saturating_sub(1);
        if let Some(index) = self.results.get(place.min(last)) {
            self.show(*index);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, rc::Rc, time::Duration};

    use iced::widget::text_editor::Edit;

    use super::*;

    /// Notes and deleted notes, as ids and texts.
    #[derive(Default)]
    struct Kept {
        notes: Vec<(String, String)>,
        deleted: Vec<(String, String)>,
        is_full: bool,
    }

    #[derive(Clone, Default)]
    struct Memory(Rc<RefCell<Kept>>);

    impl Memory {
        fn texts(&self) -> Vec<String> {
            let kept = self.0.borrow();
            kept.notes.iter().map(|(_, text)| text.clone()).collect()
        }
    }

    impl NoteStore for Memory {
        fn notes(&self) -> Vec<Note> {
            let kept = self.0.borrow();
            let notes = kept.notes.iter().zip(0..);
            notes
                .map(|((id, text), age)| Note {
                    id: id.clone(),
                    text: text.clone(),
                    changed: SystemTime::now() - Duration::from_secs(age * 60 + 60),
                })
                .collect()
        }

        fn save(&mut self, id: Option<&str>, text: &str) -> Result<String, String> {
            let mut kept = self.0.borrow_mut();
            if kept.is_full {
                return Err("full".into());
            }
            let id = id.map_or_else(|| format!("new {text}"), str::to_owned);
            kept.notes.retain(|(other, _)| *other != id);
            kept.notes.push((id.clone(), text.to_owned()));
            Ok(id)
        }

        fn delete(&mut self, id: &str) -> Result<(), String> {
            let mut kept = self.0.borrow_mut();
            let index = kept.notes.iter().position(|(other, _)| other == id);
            let note = kept.notes.remove(index.unwrap());
            kept.deleted.push(note);
            Ok(())
        }

        fn restore(&mut self, id: &str) -> Result<(), String> {
            let mut kept = self.0.borrow_mut();
            let index = kept.deleted.iter().position(|(other, _)| other == id);
            let note = kept.deleted.remove(index.unwrap());
            kept.notes.push(note);
            Ok(())
        }
    }

    fn notes(texts: &[&str]) -> (Notes, Memory) {
        let memory = Memory::default();
        let given = texts
            .iter()
            .map(|text| (format!("id {text}"), (*text).to_owned()));
        memory.0.borrow_mut().notes.extend(given);
        let store = Box::new(memory.clone());
        (Notes::new(NoteKind::Note, store), memory)
    }

    fn write(notes: &mut Notes, text: &str) {
        for character in text.chars() {
            notes.update(Input::Edit(Action::Edit(Edit::Insert(character))));
        }
    }

    fn clear(notes: &mut Notes) {
        notes.update(Input::Edit(Action::SelectAll));
        notes.update(Input::Edit(Action::Edit(Edit::Delete)));
    }

    #[test]
    fn closing_saves_and_an_empty_note_leaves_nothing() {
        let (mut window, memory) = notes(&[]);
        assert_eq!(window.update(Input::Close), Effect::Close);
        assert!(memory.texts().is_empty());
        write(&mut window, "call back");
        assert_eq!(window.update(Input::Close), Effect::Close);
        assert_eq!(memory.texts(), ["call back"]);
    }

    #[test]
    fn typing_goes_on_in_the_same_note() {
        let (mut window, memory) = notes(&["old"]);
        write(&mut window, "a");
        window.update(Input::Tick);
        write(&mut window, "b");
        window.update(Input::Tick);
        assert_eq!(memory.texts(), ["old", "ab"]);
        assert_eq!(window.count(), 2);
    }

    #[test]
    fn deleting_goes_to_the_next_note_and_undo_brings_it_back() {
        let (mut window, memory) = notes(&["one", "two", "three"]);
        window.update(Input::Open(1));
        window.update(Input::DeleteCurrent);
        assert_eq!(window.text(), "three");
        window.update(Input::DeleteCurrent);
        assert_eq!(memory.texts(), ["one"]);
        window.update(Input::Undo);
        window.update(Input::Undo);
        assert_eq!(window.text(), "two");
        let order: Vec<_> = window.rows().map(|(note, _)| note.text.clone()).collect();
        assert_eq!(order, ["one", "two", "three"]);
        assert_eq!(window.last_deleted(), None);
    }

    #[test]
    fn what_was_just_typed_survives_deleting_and_undo() {
        let (mut window, memory) = notes(&[]);
        write(&mut window, "typed");
        window.update(Input::DeleteCurrent);
        assert!(memory.texts().is_empty() && window.text().is_empty());
        window.update(Input::Undo);
        assert_eq!(window.text(), "typed");
    }

    #[test]
    fn an_emptied_note_is_deleted_with_its_old_text() {
        let (mut window, memory) = notes(&["old"]);
        window.update(Input::Open(0));
        clear(&mut window);
        window.update(Input::Tick);
        assert_eq!(memory.texts(), ["old"]);
        window.update(Input::New);
        assert!(memory.texts().is_empty());
        window.update(Input::Undo);
        assert_eq!(window.text(), "old");
    }

    #[test]
    fn a_note_that_cannot_be_saved_keeps_the_window_open_once() {
        let (mut window, memory) = notes(&[]);
        memory.0.borrow_mut().is_full = true;
        write(&mut window, "important");
        let escape = Input::Key(Key::Named(Named::Escape), Modifiers::empty());
        assert_eq!(window.update(escape.clone()), Effect::None);
        assert_eq!(window.text(), "important");
        assert_eq!(window.update(escape), Effect::Close);
    }

    #[test]
    fn enter_copies_the_snippet_that_was_found() {
        let (_, memory) = notes(&["hello", "best regards"]);
        let mut window = Notes::new(NoteKind::Snippet, Box::new(memory));
        let enter = |modifiers| Input::Key(Key::Named(Named::Enter), modifiers);
        let copied = |text: &str| Effect::Copy(text.into());
        assert_eq!(window.update(enter(Modifiers::empty())), copied("hello"));
        window.update(Input::Search("reg".into()));
        let effect = window.update(enter(Modifiers::empty()));
        assert_eq!(effect, copied("best regards"));
        window.update(Input::Search("nothing like it".into()));
        assert_eq!(window.update(enter(Modifiers::empty())), Effect::None);
        // While writing, Enter alone starts a new line.
        window.update(Input::Search(String::new()));
        window.update(Input::Open(0));
        assert_eq!(window.update(enter(Modifiers::empty())), Effect::None);
        assert_eq!(window.update(enter(Modifiers::CTRL)), copied("hello"));
    }

    #[test]
    fn delete_alone_only_deletes_from_the_list() {
        let (mut window, memory) = notes(&["one", "two"]);
        let delete = Input::Key(Key::Named(Named::Delete), Modifiers::empty());
        window.update(Input::Open(0));
        window.update(delete.clone());
        assert_eq!(memory.texts().len(), 2);
        window.update(Input::Search("tw".into()));
        assert_eq!(window.text(), "two");
        window.update(delete);
        assert_eq!(memory.texts(), ["one"]);
    }
}
