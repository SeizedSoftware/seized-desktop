//! What the window to choose files remembers and how it reacts. Draws nothing.

use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use desktop_core::files::{Entry, FileKind, Files};
use iced::keyboard::{Key, Modifiers, key::Named};

use crate::widgets::Choice;

/// How many files are visible.
pub const ROWS: usize = 12;

/// What is asked.
#[derive(Debug, Clone)]
pub struct Question {
    /// Such as `Choose a video to trim`.
    pub title: &'static str,
    pub kind: FileKind,
    /// Whether more than one file can be chosen.
    pub many: bool,
    /// The folder to begin in.
    pub folder: PathBuf,
}

#[derive(Debug, Clone)]
pub enum Input {
    Search(String),
    Go(PathBuf),
    /// A click on a row, counted from the first visible one.
    Click(usize),
    Open(usize),
    Scroll(isize),
    Key(Key, Modifiers),
    Finish,
    Close,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    None,
    Close,
    Finish(Vec<PathBuf>),
}

pub struct Picker {
    files: Arc<dyn Files>,
    pub question: Question,
    pub places: Vec<(String, PathBuf)>,
    pub folder: PathBuf,
    pub query: String,
    entries: Vec<Entry>,
    /// Which entries match the search.
    found: Vec<usize>,
    list: Choice,
    /// In the order they were chosen.
    pub marked: Vec<PathBuf>,
    pub problem: Option<String>,
}

impl Picker {
    pub fn new(files: Arc<dyn Files>, question: Question) -> Self {
        let mut picker = Self {
            places: files.places(),
            files,
            folder: PathBuf::new(),
            query: String::new(),
            entries: Vec::new(),
            found: Vec::new(),
            list: Choice::default(),
            marked: Vec::new(),
            problem: None,
            question: question.clone(),
        };
        picker.go(&question.folder);
        picker
    }

    pub fn update(&mut self, input: Input) -> Effect {
        match input {
            Input::Search(query) => {
                self.query = query;
                self.search();
            }
            Input::Go(folder) => self.go(&folder),
            Input::Click(row) => {
                self.list.point(row, self.found.len());
                if self.question.many {
                    self.mark();
                }
            }
            Input::Open(row) => {
                self.list.point(row, self.found.len());
                // The first of the two clicks marked it, the second not any more.
                return self.open();
            }
            Input::Scroll(rows) => self.select(self.list.selected.saturating_add_signed(rows)),
            Input::Key(key, modifiers) => return self.key(&key, modifiers),
            Input::Finish => return self.finish(),
            Input::Close => return Effect::Close,
        }
        Effect::None
    }

    /// What is visible, and whether each is selected and marked.
    pub fn rows(&self) -> impl Iterator<Item = (&Entry, bool, bool)> {
        let visible = self.found.iter().enumerate();
        let visible = visible.skip(self.list.first()).take(ROWS);
        visible.map(|(row, index)| {
            let entry = &self.entries[*index];
            let marked = self.marked.contains(&entry.path);
            (entry, row == self.list.selected, marked)
        })
    }

    pub fn is_empty(&self) -> bool {
        self.found.is_empty()
    }

    fn current(&self) -> Option<&Entry> {
        self.entries.get(*self.found.get(self.list.selected)?)
    }

    fn go(&mut self, folder: &Path) {
        match self.files.list(folder, self.question.kind) {
            Ok(entries) => {
                let before = std::mem::replace(&mut self.folder, folder.to_path_buf());
                self.entries = entries;
                self.query.clear();
                self.problem = None;
                self.search();
                // Going up, the folder that was left is the current one.
                let left = self.entries.iter().position(|entry| entry.path == before);
                self.select(left.unwrap_or_default());
            }
            Err(problem) => self.problem = Some(problem),
        }
    }

    fn search(&mut self) {
        let words = self.query.to_lowercase();
        let matches = |entry: &Entry| {
            let name = entry.name.to_lowercase();
            words.split_whitespace().all(|word| name.contains(word))
        };
        let entries = self.entries.iter().enumerate();
        self.found = entries
            .filter(|(_, entry)| matches(entry))
            .map(|(index, _)| index)
            .collect();
        self.list = Choice::default();
    }

    fn select(&mut self, row: usize) {
        self.list.select(row, self.found.len(), ROWS);
    }

    fn mark(&mut self) {
        let Some(entry) = self.current().filter(|entry| !entry.is_folder) else {
            return;
        };
        let path = entry.path.clone();
        match self.marked.iter().position(|one| *one == path) {
            Some(index) => {
                self.marked.remove(index);
            }
            None => self.marked.push(path),
        }
    }

    fn open(&mut self) -> Effect {
        match self.current().cloned() {
            Some(entry) if entry.is_folder => {
                self.go(&entry.path);
                Effect::None
            }
            _ => self.finish(),
        }
    }

    /// The marked files, or else the current one.
    fn finish(&mut self) -> Effect {
        if !self.marked.is_empty() {
            return Effect::Finish(std::mem::take(&mut self.marked));
        }
        match self.current() {
            Some(entry) if !entry.is_folder => Effect::Finish(vec![entry.path.clone()]),
            _ => Effect::None,
        }
    }

    fn key(&mut self, key: &Key, modifiers: Modifiers) -> Effect {
        let count = self.found.len().max(1);
        let row = self.list.selected;
        match key.as_ref() {
            Key::Named(Named::Escape) => return Effect::Close,
            Key::Named(Named::Enter) if modifiers.control() => return self.finish(),
            Key::Named(Named::Enter) => return self.open(),
            Key::Named(Named::ArrowDown) => self.select((row + 1) % count),
            Key::Named(Named::ArrowUp) => self.select((row + count - 1) % count),
            Key::Named(Named::PageDown) => self.select(row + ROWS),
            Key::Named(Named::PageUp) => self.select(row.saturating_sub(ROWS)),
            Key::Named(Named::ArrowLeft) if modifiers.alt() => self.up(),
            // In a field with text, it removes a letter.
            Key::Named(Named::Backspace) if self.query.is_empty() => self.up(),
            Key::Named(Named::Tab) if self.question.many => {
                self.mark();
                self.select(row + 1);
            }
            Key::Character("a") if modifiers.control() && self.question.many => self.mark_all(),
            _ => {}
        }
        Effect::None
    }

    fn up(&mut self) {
        if let Some(parent) = self.folder.parent().map(Path::to_path_buf) {
            self.go(&parent);
        }
    }

    fn mark_all(&mut self) {
        let files = self.found.iter().map(|index| &self.entries[*index]);
        let files = files.filter(|entry| !entry.is_folder);
        let files: Vec<_> = files.map(|entry| entry.path.clone()).collect();
        if files.iter().all(|file| self.marked.contains(file)) {
            self.marked.retain(|file| !files.contains(file));
        } else {
            for file in files {
                if !self.marked.contains(&file) {
                    self.marked.push(file);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Tree;

    impl Files for Tree {
        fn places(&self) -> Vec<(String, PathBuf)> {
            vec![("Home".into(), "/home".into())]
        }

        fn list(&self, folder: &Path, _: FileKind) -> Result<Vec<Entry>, String> {
            let entry = |name: &str, is_folder| Entry {
                path: folder.join(name),
                name: name.into(),
                is_folder,
                detail: String::new(),
            };
            match folder.to_str() {
                Some("/home") => Ok(vec![entry("old", true), entry("work", true)]),
                Some("/home/work") => Ok(vec![entry("a.png", false), entry("b.png", false)]),
                _ => Err("not allowed".into()),
            }
        }
    }

    fn picker(many: bool) -> Picker {
        let question = Question {
            title: "Choose",
            kind: FileKind::Picture,
            many,
            folder: "/home".into(),
        };
        Picker::new(Arc::new(Tree), question)
    }

    fn press(picker: &mut Picker, key: Named) -> Effect {
        picker.update(Input::Key(Key::Named(key), Modifiers::empty()))
    }

    #[test]
    fn folders_open_and_files_are_chosen() {
        let mut picker = picker(false);
        press(&mut picker, Named::ArrowDown);
        assert_eq!(press(&mut picker, Named::Enter), Effect::None);
        assert_eq!(picker.folder, Path::new("/home/work"));
        picker.update(Input::Search("B".into()));
        let chosen = Effect::Finish(vec!["/home/work/b.png".into()]);
        assert_eq!(press(&mut picker, Named::Enter), chosen);
    }

    #[test]
    fn going_up_keeps_the_place_and_a_refusal_changes_nothing() {
        let mut picker = picker(false);
        picker.update(Input::Go("/home/work".into()));
        press(&mut picker, Named::Backspace);
        assert_eq!(picker.current().unwrap().name, "work");
        picker.update(Input::Go("/root".into()));
        assert_eq!(picker.folder, Path::new("/home"));
        assert!(picker.problem.is_some());
    }

    #[test]
    fn more_files_keep_their_order() {
        let mut picker = picker(true);
        picker.update(Input::Go("/home/work".into()));
        picker.update(Input::Click(1));
        picker.update(Input::Click(0));
        let files = vec!["/home/work/b.png".into(), "/home/work/a.png".into()];
        assert_eq!(picker.update(Input::Finish), Effect::Finish(files));
        picker.mark_all();
        assert_eq!(picker.marked.len(), 2);
        picker.mark_all();
        assert!(picker.marked.is_empty());
    }
}
