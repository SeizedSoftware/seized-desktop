//! What the disk space finder remembers and how it reacts. Draws nothing.

use std::path::{Path, PathBuf};

use desktop_core::space::{Folder, Item, Taken};
use iced::keyboard::{Key, Modifiers, key::Named};

use crate::widgets::Choice;

/// How many rows are visible.
pub const ROWS: usize = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Folders,
    Files,
    /// What a program can make again.
    Builds,
}

impl Tab {
    pub const ALL: [Self; 3] = [Self::Folders, Self::Files, Self::Builds];
}

#[derive(Debug, Clone)]
pub enum Input {
    /// How many bytes were found until now.
    Found(u64),
    Scanned(Result<Folder, String>),
    Tab(Tab),
    Click(usize),
    Open(usize),
    Scroll(isize),
    /// To a folder above, by how many are left.
    Up(usize),
    Trash,
    Undo,
    Key(Key, Modifiers),
    Close,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    None,
    Close,
    /// Move these to the trash, then call [`Space::trashed`].
    Trash(Vec<PathBuf>),
    /// Bring these back, then call [`Space::restored`].
    Restore(Vec<PathBuf>),
}

#[derive(Default)]
pub struct Space {
    /// `None` while it is being measured.
    pub tree: Option<Folder>,
    pub found: u64,
    pub tab: Option<Tab>,
    /// The folder that is open, from the one that was searched.
    pub folder: PathBuf,
    items: Vec<Item>,
    list: Choice,
    marked: Vec<PathBuf>,
    /// What went to the trash, by the time it did.
    gone: Vec<Vec<Taken>>,
    pub problem: Option<String>,
}

impl Space {
    pub fn update(&mut self, input: Input) -> Effect {
        match input {
            Input::Found(bytes) => self.found = bytes,
            Input::Scanned(Ok(tree)) => {
                self.tree = Some(tree);
                self.open_tab(Tab::Folders);
            }
            Input::Scanned(Err(problem)) => self.problem = Some(problem),
            Input::Tab(tab) => self.open_tab(tab),
            Input::Click(row) => {
                self.list.point(row, self.items.len());
                self.mark();
            }
            Input::Open(row) => {
                self.list.point(row, self.items.len());
                self.open();
            }
            Input::Scroll(rows) => self.select(self.list.selected.saturating_add_signed(rows)),
            Input::Up(left) => self.up(left),
            Input::Trash => return self.trash(),
            Input::Undo => return self.undo(),
            Input::Key(key, modifiers) => return self.key(&key, modifiers),
            Input::Close => return Effect::Close,
        }
        Effect::None
    }

    /// What is visible, and whether each is selected and marked.
    pub fn rows(&self) -> impl Iterator<Item = (&Item, bool, bool)> {
        let visible = self.items.iter().enumerate();
        let visible = visible.skip(self.list.first()).take(ROWS);
        visible.map(|(index, item)| {
            let marked = self.marked.contains(&item.path);
            (item, index == self.list.selected, marked)
        })
    }

    /// The size of the first row, to compare the others with.
    pub fn largest(&self) -> u64 {
        self.items.first().map_or(1, |item| item.bytes.max(1))
    }

    /// Everything in this list together.
    pub fn total(&self) -> u64 {
        match self.tab {
            Some(Tab::Folders) => {
                let tree = self.tree.as_ref();
                tree.and_then(|tree| tree.at(&self.folder))
                    .map_or(0, |folder| folder.bytes)
            }
            _ => self.items.iter().map(|item| item.bytes).sum(),
        }
    }

    /// How many are marked, and how much that is.
    pub fn marked(&self) -> (usize, u64) {
        let marked = self.items.iter();
        let marked = marked.filter(|item| self.marked.contains(&item.path));
        (self.marked.len(), marked.map(|item| item.bytes).sum())
    }

    /// How much went to the trash.
    pub fn gone(&self) -> u64 {
        self.gone.iter().flatten().map(Taken::bytes).sum()
    }

    /// After [`Effect::Trash`], with what really went.
    pub fn trashed(&mut self, paths: &[PathBuf], problem: Option<String>) {
        if let Some(tree) = &mut self.tree {
            let taken: Vec<_> = paths.iter().filter_map(|path| tree.take(path)).collect();
            if !taken.is_empty() {
                self.gone.push(taken);
            }
        }
        self.marked.clear();
        self.refresh();
        self.problem = problem;
    }

    /// After [`Effect::Restore`].
    pub fn restored(&mut self, problem: Option<String>) {
        if problem.is_none()
            && let (Some(tree), Some(taken)) = (&mut self.tree, self.gone.pop())
        {
            taken.into_iter().for_each(|one| tree.put_back(one));
        }
        self.refresh();
        self.problem = problem;
    }

    fn open_tab(&mut self, tab: Tab) {
        self.tab = Some(tab);
        self.marked.clear();
        self.list = Choice::default();
        self.refresh();
    }

    /// Makes the list again, and stays on the same row.
    fn refresh(&mut self) {
        /// More than anyone looks through.
        const FILES: usize = 300;
        self.problem = None;
        if let (Some(tree), Some(tab)) = (&self.tree, self.tab) {
            self.items = match tab {
                Tab::Folders => tree.items(&self.folder),
                Tab::Files => tree.largest_files(FILES),
                Tab::Builds => tree.remakeable(),
            };
        }
        self.select(self.list.selected);
    }

    fn select(&mut self, row: usize) {
        self.list.select(row, self.items.len(), ROWS);
    }

    fn mark(&mut self) {
        let Some(item) = self.items.get(self.list.selected) else {
            return;
        };
        match self.marked.iter().position(|path| *path == item.path) {
            Some(index) => {
                self.marked.remove(index);
            }
            None => self.marked.push(item.path.clone()),
        }
    }

    fn open(&mut self) {
        let Some(item) = self.items.get(self.list.selected) else {
            return;
        };
        if item.is_folder {
            self.folder = item.path.clone();
            self.open_tab(Tab::Folders);
        }
    }

    fn up(&mut self, left: usize) {
        let before: Option<PathBuf> = {
            let names = self.folder.iter().take(left + 1);
            Some(names.collect()).filter(|path: &PathBuf| path.iter().count() > left)
        };
        self.folder = self.folder.iter().take(left).collect();
        self.open_tab(Tab::Folders);
        // The folder that was left is the current one.
        let row = self
            .items
            .iter()
            .position(|item| Some(&item.path) == before.as_ref());
        self.select(row.unwrap_or_default());
    }

    fn trash(&mut self) -> Effect {
        let mut paths = self.marked.clone();
        if paths.is_empty() {
            let current = self.items.get(self.list.selected);
            paths.extend(current.map(|item| item.path.clone()));
        }
        if paths.is_empty() {
            return Effect::None;
        }
        Effect::Trash(paths)
    }

    fn undo(&mut self) -> Effect {
        match self.gone.last() {
            Some(taken) => {
                let paths = taken.iter().map(Taken::path).map(Path::to_path_buf);
                Effect::Restore(paths.collect())
            }
            None => Effect::None,
        }
    }

    fn key(&mut self, key: &Key, modifiers: Modifiers) -> Effect {
        let count = self.items.len().max(1);
        let row = self.list.selected;
        let tabs = Tab::ALL;
        let tab = tabs.iter().position(|tab| Some(*tab) == self.tab);
        match key.as_ref() {
            Key::Named(Named::Escape) => return Effect::Close,
            Key::Named(Named::ArrowDown) => self.select((row + 1) % count),
            Key::Named(Named::ArrowUp) => self.select((row + count - 1) % count),
            Key::Named(Named::PageDown) => self.select(row + ROWS),
            Key::Named(Named::PageUp) => self.select(row.saturating_sub(ROWS)),
            Key::Named(Named::Enter | Named::ArrowRight) => self.open(),
            Key::Named(Named::Backspace | Named::ArrowLeft) if self.tab == Some(Tab::Folders) => {
                self.up(self.folder.iter().count().saturating_sub(1));
            }
            Key::Named(Named::Tab) => {
                if let Some(tab) = tab {
                    self.open_tab(tabs[(tab + 1) % tabs.len()]);
                }
            }
            Key::Named(Named::Space) => {
                self.mark();
                self.select(row + 1);
            }
            Key::Named(Named::Delete) => return self.trash(),
            Key::Character("z") if modifiers.control() => return self.undo(),
            Key::Character("a") if modifiers.control() => {
                let all = self.marked.len() == self.items.len();
                let items = self.items.iter().filter(|_| !all);
                self.marked = items.map(|item| item.path.clone()).collect();
            }
            _ => {}
        }
        Effect::None
    }
}

#[cfg(test)]
mod tests {
    use desktop_core::space::File;

    use super::*;

    fn space() -> Space {
        let file = |name: &str, bytes| File {
            name: name.into(),
            bytes,
            changed: 0,
        };
        let work = Folder {
            name: "work".into(),
            bytes: 60,
            files: vec![file("a", 50), file("b", 10)],
            ..Folder::default()
        };
        let root = Folder {
            bytes: 90,
            folders: vec![work],
            files: vec![file("c", 30)],
            ..Folder::default()
        };
        let mut space = Space::default();
        space.update(Input::Scanned(Ok(root)));
        space
    }

    fn press(space: &mut Space, key: Named) -> Effect {
        space.update(Input::Key(Key::Named(key), Modifiers::empty()))
    }

    #[test]
    fn what_goes_to_the_trash_comes_back() {
        let mut space = space();
        press(&mut space, Named::Enter);
        press(&mut space, Named::Space);
        let paths = vec![PathBuf::from("work/a")];
        assert_eq!(
            press(&mut space, Named::Delete),
            Effect::Trash(paths.clone())
        );
        space.trashed(&paths, None);
        assert_eq!((space.total(), space.gone()), (10, 50));
        let undo = space.update(Input::Undo);
        assert_eq!(undo, Effect::Restore(paths));
        space.restored(None);
        assert_eq!((space.total(), space.gone()), (60, 0));
    }

    #[test]
    fn what_was_refused_stays_in_the_list() {
        let mut space = space();
        space.trashed(&[], Some("no".into()));
        assert_eq!((space.total(), space.gone()), (90, 0));
        assert!(space.problem.is_some());
        assert_eq!(space.update(Input::Undo), Effect::None);
    }

    #[test]
    fn going_up_keeps_the_place() {
        let mut space = space();
        press(&mut space, Named::Enter);
        assert_eq!(space.folder, Path::new("work"));
        press(&mut space, Named::Backspace);
        assert_eq!(space.folder, Path::new(""));
        assert_eq!(space.rows().next().map(|row| row.1), Some(true));
        // There is nothing above the first folder.
        press(&mut space, Named::Backspace);
        assert_eq!(space.items.len(), 2);
    }
}
