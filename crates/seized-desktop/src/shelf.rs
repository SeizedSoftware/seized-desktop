//! The screenshots folder as a catalogue. The pictures stay ordinary files;
//! labels, stars and the text in them are in one file beside Seized Desktop's other
//! data, that only the user can read.

use std::{
    collections::{BTreeMap, HashMap},
    fs::{self, OpenOptions},
    io::{self, ErrorKind, Write},
    os::unix::fs::OpenOptionsExt,
    path::PathBuf,
    sync::{Mutex, MutexGuard, PoisonError},
    time::SystemTime,
};

use desktop_core::{
    Config, Frame,
    catalogue::{Catalogue, Item},
};
use directories::ProjectDirs;
use jiff::{Timestamp, Zoned, civil::Date, tz::TimeZone};
use serde::{Deserialize, Serialize};

use crate::{
    error::Error,
    input, ocr,
    trash::{self, Trashed},
};

const KINDS: [&str; 4] = ["png", "jpg", "jpeg", "webp"];

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Known {
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    labels: Vec<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    starred: bool,
}

/// By the name of the file.
type Index = BTreeMap<String, Known>;

pub struct Shelf {
    folder: PathBuf,
    index_path: PathBuf,
    index: Mutex<Index>,
    trashed: Mutex<HashMap<String, Trashed>>,
    languages: Vec<String>,
}

impl Shelf {
    pub fn open() -> Result<Self, Error> {
        let config = Config::load()?;
        let folder = config.screenshot.resolved_directory();
        let folders = ProjectDirs::from("software", "seized", "seized-desktop");
        let data = folders.ok_or(Error::NoDirectory)?.data_dir().to_path_buf();
        Self::at(
            folder.ok_or(Error::NoDirectory)?,
            data.join("catalogue.toml"),
            config.text.languages,
        )
        .map_err(Error::Catalogue)
    }

    fn at(folder: PathBuf, index_path: PathBuf, languages: Vec<String>) -> io::Result<Self> {
        let mut index: Index = match fs::read_to_string(&index_path) {
            Ok(text) => toml::from_str(&text).map_err(io::Error::other)?,
            Err(error) if error.kind() == ErrorKind::NotFound => Index::new(),
            Err(error) => return Err(error),
        };
        // Forget the text of pictures that are gone. Labels and stars stay, or a
        // disk that is not connected would cost the user their work.
        for (name, known) in &mut index {
            if !folder.join(name).exists() {
                known.text = None;
            }
        }
        index.retain(|_, known| known.text.is_some() || known.starred || !known.labels.is_empty());
        Ok(Self {
            folder,
            index_path,
            index: Mutex::new(index),
            trashed: Mutex::default(),
            languages,
        })
    }

    pub fn path(&self, id: &str) -> PathBuf {
        self.folder.join(id)
    }

    fn index(&self) -> MutexGuard<'_, Index> {
        self.index.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn write(&self, index: &Index) -> Result<(), String> {
        let write = || {
            let text = toml::to_string(index).map_err(io::Error::other)?;
            if let Some(folder) = self.index_path.parent() {
                fs::create_dir_all(folder)?;
            }
            // Renamed when complete, so a crash cannot leave half a file.
            let unfinished = self.index_path.with_extension("unfinished");
            let mut file = OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .mode(0o600)
                .open(&unfinished)?;
            file.write_all(text.as_bytes())?;
            fs::rename(&unfinished, &self.index_path)
        };
        write().map_err(|error| format!("Could not save the catalogue: {error}"))
    }
}

impl Catalogue for Shelf {
    fn items(&self) -> Vec<Item> {
        let today = Zoned::now().date();
        let index = self.index();
        let mut items: Vec<_> = fs::read_dir(&self.folder)
            .into_iter()
            .flatten()
            .filter_map(|file| {
                let file = file.ok()?;
                let path = file.path();
                let kind = path.extension()?.to_str()?.to_lowercase();
                let modified = file.metadata().ok().filter(fs::Metadata::is_file)?;
                let id = file.file_name().into_string().ok()?;
                let known = index.get(&id).cloned().unwrap_or_default();
                let modified = modified.modified().ok()?;
                let (when, month) = dates(modified, today)?;
                let item = Item {
                    id,
                    when,
                    month,
                    labels: known.labels,
                    starred: known.starred,
                    text: known.text,
                };
                KINDS.contains(&kind.as_str()).then_some((modified, item))
            })
            .collect();
        items.sort_by_key(|(modified, _)| std::cmp::Reverse(*modified));
        items.into_iter().map(|(_, item)| item).collect()
    }

    fn picture(&self, id: &str, side: u32) -> Option<Frame> {
        let picture = input::open(self.path(id)).ok()?;
        input::small(picture.frame, side)
    }

    fn read(&self, id: &str) -> Result<String, String> {
        let languages = ocr::languages(&self.languages).map_err(|error| error.to_string())?;
        // A file that is no picture has no text, and must not stop the others.
        let text = match input::open(self.path(id)) {
            Ok(picture) => {
                ocr::read(&picture.frame, &languages).map_err(|error| error.to_string())?
            }
            Err(_) => String::new(),
        };
        let mut index = self.index();
        index.entry(id.to_owned()).or_default().text = Some(text.clone());
        self.write(&index)?;
        Ok(text)
    }

    fn save(&self, items: &[Item]) -> Result<(), String> {
        let mut index = self.index();
        for item in items {
            let known = index.entry(item.id.clone()).or_default();
            known.labels.clone_from(&item.labels);
            known.starred = item.starred;
        }
        self.write(&index)
    }

    fn delete(&self, id: &str) -> Result<(), String> {
        let trashed = trash::put(&self.path(id))
            .map_err(|error| format!("Could not move {id} to the trash: {error}"))?;
        let mut all = self.trashed.lock().unwrap_or_else(PoisonError::into_inner);
        all.insert(id.to_owned(), trashed);
        Ok(())
    }

    fn restore(&self, id: &str) -> Result<(), String> {
        let mut all = self.trashed.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(trashed) = all.remove(id) else {
            return Ok(());
        };
        trashed
            .restore()
            .map_err(|error| format!("Could not bring back {id}: {error}"))
    }
}

/// For the file itself, and the month to find it under.
pub fn dates(modified: SystemTime, today: Date) -> Option<(String, String)> {
    let time = Timestamp::try_from(modified).ok()?;
    let time = time.to_zoned(TimeZone::system());
    let date = time.date();
    let clock = time.strftime("%H:%M");
    let when = if date == today {
        format!("Today {clock}")
    } else if Some(date) == today.yesterday().ok() {
        format!("Yesterday {clock}")
    } else if date.year() == today.year() {
        format!("{} {clock}", time.strftime("%-d %b"))
    } else {
        format!("{} {clock}", time.strftime("%-d %b %Y"))
    };
    Some((when, time.strftime("%B %Y").to_string()))
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn labels_and_text_are_remembered() {
        let folder =
            std::env::temp_dir().join(format!("seized-desktop-shelf-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        for name in ["one.png", "two.JPG", "notes.txt"] {
            fs::write(folder.join(name), "no picture").unwrap();
        }
        let open = || {
            Shelf::at(
                folder.clone(),
                folder.join("index/c.toml"),
                vec!["eng".into()],
            )
        };
        let shelf = open().unwrap();
        let mut items = shelf.items();
        assert_eq!(items.len(), 2);
        assert!(items[0].when.starts_with("Today "));
        assert!(shelf.picture("one.png", 100).is_none());
        // It cannot be read, so it has no text.
        assert_eq!(shelf.read("one.png"), Ok(String::new()));

        items.retain(|item| item.id == "one.png");
        items[0].labels = vec!["work".into()];
        shelf.save(&items).unwrap();
        let find = |shelf: &Shelf| shelf.items().into_iter().find(|item| item.id == "one.png");
        let known = find(&open().unwrap()).unwrap();
        assert_eq!(
            (known.labels, known.text),
            (items[0].labels.clone(), Some(String::new()))
        );

        // While the file is gone its text is forgotten, but not its labels.
        fs::remove_file(folder.join("one.png")).unwrap();
        let shelf = open().unwrap();
        fs::write(folder.join("one.png"), "").unwrap();
        let known = find(&shelf).unwrap();
        assert_eq!((known.labels.len(), known.text), (1, None));
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn old_dates_have_a_year() {
        let time = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        let (when, month) = dates(time, jiff::civil::date(2026, 12, 17)).unwrap();
        assert!(when.contains("Nov 2023"), "{when}");
        assert_eq!(month, "November 2023");
    }
}
