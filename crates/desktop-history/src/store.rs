//! Keeps the clips as files in a folder that only lives in memory.

use std::{
    fs::{self, DirBuilder, File},
    io::{self, Write},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::PathBuf,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use desktop_core::clip::{Clip, ClipContent};

/// How many clips are kept, and how many bytes they may take together.
const MOST_CLIPS: usize = 200;
const MOST_BYTES: u64 = 100_000_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Content {
    Text(String),
    /// The bytes of a PNG file.
    Png(Vec<u8>),
}

impl Content {
    fn extension(&self) -> &'static str {
        match self {
            Self::Text(_) => TEXT,
            Self::Png(_) => PNG,
        }
    }

    fn bytes(&self) -> &[u8] {
        match self {
            Self::Text(text) => text.as_bytes(),
            Self::Png(png) => png,
        }
    }
}

const TEXT: &str = "txt";
const PNG: &str = "png";

/// A clip on disk. Its name is the moment it was copied, in microseconds, so no
/// index is needed.
struct Entry {
    id: u64,
    path: PathBuf,
    is_text: bool,
    length: u64,
}

#[derive(Debug, Clone)]
pub struct Store {
    folder: PathBuf,
}

impl Store {
    /// `folder` is made when it is missing, and only this user can read it.
    pub fn open(folder: PathBuf) -> io::Result<Self> {
        DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&folder)?;
        Ok(Self { folder })
    }

    /// Adds a clip. One with the same content moves to the top instead.
    pub fn add(&self, content: &Content) -> io::Result<()> {
        let entries = self.entries();
        for entry in &entries {
            if self.holds(entry, content) {
                fs::remove_file(&entry.path)?;
            }
        }
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        let newest = entries.first().map_or(0, |entry| entry.id);
        let id = (now.as_micros() as u64).max(newest + 1);

        // Renamed when complete, so nobody reads half a clip.
        let unfinished = self.folder.join("unfinished");
        File::options()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&unfinished)?
            .write_all(content.bytes())?;
        let name = format!("{id:020}.{}", content.extension());
        fs::rename(unfinished, self.folder.join(name))?;
        self.trim()
    }

    pub fn clips(&self) -> Vec<Clip> {
        let clip = |entry: Entry| {
            let content = if entry.is_text {
                ClipContent::Text(fs::read_to_string(&entry.path).ok()?)
            } else {
                ClipContent::Picture
            };
            Some(Clip {
                id: entry.id,
                copied: UNIX_EPOCH + Duration::from_micros(entry.id),
                content,
            })
        };
        self.entries().into_iter().filter_map(clip).collect()
    }

    pub fn get(&self, id: u64) -> Option<Content> {
        let entry = self.entries().into_iter().find(|entry| entry.id == id)?;
        let bytes = fs::read(entry.path).ok()?;
        Some(if entry.is_text {
            Content::Text(String::from_utf8(bytes).ok()?)
        } else {
            Content::Png(bytes)
        })
    }

    pub fn delete(&self, id: u64) -> io::Result<()> {
        self.entries()
            .into_iter()
            .filter(|entry| entry.id == id)
            .try_for_each(|entry| fs::remove_file(entry.path))
    }

    /// Forgets everything.
    pub fn clear(&self) -> io::Result<()> {
        self.entries()
            .into_iter()
            .try_for_each(|entry| fs::remove_file(entry.path))
    }

    fn holds(&self, entry: &Entry, content: &Content) -> bool {
        entry.is_text == matches!(content, Content::Text(_))
            && entry.length == content.bytes().len() as u64
            && fs::read(&entry.path).is_ok_and(|bytes| bytes == content.bytes())
    }

    fn trim(&self) -> io::Result<()> {
        let mut bytes = 0;
        for (index, entry) in self.entries().into_iter().enumerate() {
            bytes += entry.length;
            // The newest always stays.
            if index > 0 && (index >= MOST_CLIPS || bytes > MOST_BYTES) {
                fs::remove_file(entry.path)?;
            }
        }
        Ok(())
    }

    /// Newest first. Files that are not clips are skipped.
    fn entries(&self) -> Vec<Entry> {
        let Ok(files) = fs::read_dir(&self.folder) else {
            return Vec::new();
        };
        let mut entries: Vec<_> = files
            .filter_map(|file| {
                let file = file.ok()?;
                let path = file.path();
                let extension = path.extension()?.to_str()?;
                let is_text = extension == TEXT;
                if !is_text && extension != PNG {
                    return None;
                }
                Some(Entry {
                    id: path.file_stem()?.to_str()?.parse().ok()?,
                    is_text,
                    length: file.metadata().ok()?.len(),
                    path,
                })
            })
            .collect();
        entries.sort_by_key(|entry| std::cmp::Reverse(entry.id));
        entries
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    fn store(name: &str) -> Store {
        let folder = format!("seized-desktop-history-{name}-{}", std::process::id());
        Store::open(std::env::temp_dir().join(folder)).unwrap()
    }

    fn texts(store: &Store) -> Vec<String> {
        let text = |clip: Clip| match clip.content {
            ClipContent::Text(text) => text,
            ClipContent::Picture => "picture".to_owned(),
        };
        store.clips().into_iter().map(text).collect()
    }

    fn copy(store: &Store, text: &str) {
        store.add(&Content::Text(text.to_owned())).unwrap();
    }

    #[test]
    fn copying_the_same_again_moves_it_to_the_top() {
        let store = store("again");
        for text in ["one", "two", "one"] {
            copy(&store, text);
        }
        store.add(&Content::Png(b"one".to_vec())).unwrap();
        assert_eq!(texts(&store), ["picture", "one", "two"]);
        fs::remove_dir_all(store.folder).unwrap();
    }

    #[test]
    fn the_oldest_clips_make_room() {
        let store = store("room");
        for number in 0..MOST_CLIPS + 5 {
            copy(&store, &number.to_string());
        }
        let texts = texts(&store);
        assert_eq!(texts.len(), MOST_CLIPS);
        assert_eq!(texts.last().unwrap(), "5");
        fs::remove_dir_all(store.folder).unwrap();
    }

    #[test]
    fn a_deleted_clip_is_gone_and_clearing_leaves_nothing() {
        let store = store("gone");
        copy(&store, "secret");
        copy(&store, "other");
        let id = store.clips()[1].id;
        store.delete(id).unwrap();
        assert_eq!(store.get(id), None);
        assert_eq!(texts(&store), ["other"]);
        store.clear().unwrap();
        assert_eq!(fs::read_dir(&store.folder).unwrap().count(), 0);
        fs::remove_dir_all(store.folder).unwrap();
    }

    #[test]
    fn only_this_user_can_read_the_clips() {
        let store = store("private");
        copy(&store, "mine");
        let mode = |path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(store.folder.clone()), 0o700);
        assert_eq!(mode(store.entries().remove(0).path), 0o600);
        fs::remove_dir_all(store.folder).unwrap();
    }
}
