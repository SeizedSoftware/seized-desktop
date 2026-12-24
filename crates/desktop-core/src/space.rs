//! What takes the space on a disk.

use std::path::{Path, PathBuf};

/// Smaller files only count for their folder.
pub const SHOWN_FROM: u64 = 1_000_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct File {
    pub name: String,
    pub bytes: u64,
    /// When it last changed, in seconds since 1970.
    pub changed: i64,
}

/// A folder with everything in it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Folder {
    pub name: String,
    pub bytes: u64,
    /// When something in it last changed.
    pub changed: i64,
    pub folders: Vec<Folder>,
    /// The ones from [`SHOWN_FROM`].
    pub files: Vec<File>,
    /// Made by a program that can make it again, such as a build.
    pub can_be_remade: bool,
}

/// Something that takes space, for in a list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    /// From the folder that was searched.
    pub path: PathBuf,
    pub bytes: u64,
    pub changed: i64,
    pub is_folder: bool,
}

/// Something that was taken out of a [`Folder`], to put back later.
#[derive(Debug, Clone)]
pub enum Taken {
    Folder(PathBuf, Folder),
    File(PathBuf, File),
}

impl Taken {
    pub fn bytes(&self) -> u64 {
        match self {
            Self::Folder(_, folder) => folder.bytes,
            Self::File(_, file) => file.bytes,
        }
    }

    pub fn path(&self) -> &Path {
        match self {
            Self::Folder(path, _) | Self::File(path, _) => path,
        }
    }
}

impl Folder {
    pub fn at(&self, path: &Path) -> Option<&Self> {
        path.iter().try_fold(self, |folder, name| {
            folder.folders.iter().find(|one| *one.name == *name)
        })
    }

    /// What is in the folder at `path`, the largest first.
    pub fn items(&self, path: &Path) -> Vec<Item> {
        let Some(folder) = self.at(path) else {
            return Vec::new();
        };
        let folders = folder.folders.iter().map(|one| Item {
            path: path.join(&one.name),
            bytes: one.bytes,
            changed: one.changed,
            is_folder: true,
        });
        let files = folder.files.iter().map(|one| one.item(path));
        largest(folders.chain(files).collect())
    }

    /// The `count` largest files in all of it.
    pub fn largest_files(&self, count: usize) -> Vec<Item> {
        let mut found = Vec::new();
        self.walk(Path::new(""), &mut |path, folder| {
            found.extend(folder.files.iter().map(|file| file.item(path)));
            true
        });
        let mut found = largest(found);
        found.truncate(count);
        found
    }

    /// The folders that a program can make again.
    pub fn remakeable(&self) -> Vec<Item> {
        let mut found = Vec::new();
        self.walk(Path::new(""), &mut |path, folder| {
            if folder.can_be_remade {
                found.push(Item {
                    path: path.to_path_buf(),
                    bytes: folder.bytes,
                    changed: folder.changed,
                    is_folder: true,
                });
            }
            // One inside another goes with it.
            !folder.can_be_remade
        });
        largest(found)
    }

    /// `visit` returns whether to look inside.
    fn walk(&self, path: &Path, visit: &mut impl FnMut(&Path, &Self) -> bool) {
        if visit(path, self) {
            for folder in &self.folders {
                folder.walk(&path.join(&folder.name), visit);
            }
        }
    }

    pub fn take(&mut self, path: &Path) -> Option<Taken> {
        let (parent, name) = (path.parent()?, path.file_name()?);
        let folder = self.at_mut(parent)?;
        let taken = if let Some(index) = folder.folders.iter().position(|one| *one.name == *name) {
            Taken::Folder(path.to_path_buf(), folder.folders.remove(index))
        } else {
            let index = folder.files.iter().position(|one| *one.name == *name)?;
            Taken::File(path.to_path_buf(), folder.files.remove(index))
        };
        let bytes = taken.bytes();
        self.resize(parent, |size| size.saturating_sub(bytes));
        Some(taken)
    }

    pub fn put_back(&mut self, taken: Taken) {
        let (path, bytes) = (taken.path().to_path_buf(), taken.bytes());
        let Some(parent) = path.parent() else { return };
        let Some(folder) = self.at_mut(parent) else {
            return;
        };
        match taken {
            Taken::Folder(_, one) => folder.folders.push(one),
            Taken::File(_, one) => folder.files.push(one),
        }
        self.resize(parent, |size| size + bytes);
    }

    fn at_mut(&mut self, path: &Path) -> Option<&mut Self> {
        path.iter().try_fold(self, |folder, name| {
            folder.folders.iter_mut().find(|one| *one.name == *name)
        })
    }

    /// Changes the size of every folder down to `path`.
    fn resize(&mut self, path: &Path, change: impl Fn(u64) -> u64) {
        let mut folder = self;
        folder.bytes = change(folder.bytes);
        for name in path {
            let Some(next) = folder.folders.iter_mut().find(|one| *one.name == *name) else {
                return;
            };
            folder = next;
            folder.bytes = change(folder.bytes);
        }
    }
}

impl File {
    fn item(&self, folder: &Path) -> Item {
        Item {
            path: folder.join(&self.name),
            bytes: self.bytes,
            changed: self.changed,
            is_folder: false,
        }
    }
}

fn largest(mut items: Vec<Item>) -> Vec<Item> {
    items.sort_by_key(|item| std::cmp::Reverse(item.bytes));
    items
}

/// How long ago, as people say it.
pub fn age(seconds: i64) -> String {
    let days = seconds.max(0) / 86_400;
    let count = |number: i64, unit: &str| {
        let end = if number == 1 { "" } else { "s" };
        format!("{number} {unit}{end} ago")
    };
    match days {
        0 => "today".to_owned(),
        1..=13 => count(days, "day"),
        14..=60 => count(days / 7, "week"),
        61..=729 => count(days / 30, "month"),
        _ => count(days / 365, "year"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree() -> Folder {
        let file = |name: &str, bytes| File {
            name: name.into(),
            bytes,
            changed: 0,
        };
        let target = Folder {
            name: "target".into(),
            bytes: 50,
            files: vec![file("lib", 50)],
            can_be_remade: true,
            ..Folder::default()
        };
        let work = Folder {
            name: "work".into(),
            bytes: 60,
            folders: vec![target],
            files: vec![file("film", 10)],
            ..Folder::default()
        };
        Folder {
            bytes: 90,
            folders: vec![work],
            files: vec![file("backup", 30)],
            ..Folder::default()
        }
    }

    #[test]
    fn the_largest_comes_first() {
        let tree = tree();
        let names = |items: Vec<Item>| -> Vec<String> {
            let paths = items.into_iter().map(|item| item.path);
            paths.map(|path| path.display().to_string()).collect()
        };
        assert_eq!(names(tree.items(Path::new(""))), ["work", "backup"]);
        assert_eq!(names(tree.largest_files(2)), ["work/target/lib", "backup"]);
        assert_eq!(names(tree.remakeable()), ["work/target"]);
    }

    #[test]
    fn what_is_taken_can_be_put_back() {
        let mut tree = tree();
        let taken = tree.take(Path::new("work/target")).unwrap();
        assert_eq!(
            (tree.bytes, tree.at(Path::new("work")).unwrap().bytes),
            (40, 10)
        );
        assert!(tree.take(Path::new("work/target")).is_none());
        tree.put_back(taken);
        assert_eq!(tree, self::tree());
    }

    #[test]
    fn ages_are_rounded_down() {
        for (days, text) in [
            (0, "today"),
            (1, "1 day ago"),
            (20, "2 weeks ago"),
            (90, "3 months ago"),
            (800, "2 years ago"),
        ] {
            assert_eq!(age(days * 86_400 + 5), text);
        }
    }
}
