//! Keeps notes as plain text files, so any other program can read them too.

use std::{
    fs, io,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use desktop_core::note::{Note, NoteKind, NoteStore};
use directories::ProjectDirs;

use crate::{error::Error, output::file};

const EXTENSION: &str = "txt";

/// How long a deleted note can still be found in the folder `deleted`.
const KEPT: Duration = Duration::from_secs(7 * 24 * 3600);

pub struct Folder(PathBuf);

impl Folder {
    /// `notes` or `snippets` in `~/.local/share/seized-desktop`.
    pub fn open(kind: NoteKind) -> Result<Self, Error> {
        let name = match kind {
            NoteKind::Note => "notes",
            NoteKind::Snippet => "snippets",
        };
        let folders = ProjectDirs::from("software", "seized", "seized-desktop");
        let folder = folders.ok_or(Error::NoDirectory)?.data_dir().join(name);
        Self::at(folder).map_err(Error::Notes)
    }

    fn at(folder: PathBuf) -> io::Result<Self> {
        let folder = Self(folder);
        fs::create_dir_all(folder.deleted())?;
        folder.empty_old()?;
        Ok(folder)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    fn deleted(&self) -> PathBuf {
        self.0.join("deleted")
    }

    fn note(&self, id: &str) -> PathBuf {
        self.0.join(format!("{id}.{EXTENSION}"))
    }

    fn deleted_path(&self, id: &str) -> PathBuf {
        self.deleted().join(format!("{id}.{EXTENSION}"))
    }

    /// Removes what was deleted long ago.
    fn empty_old(&self) -> io::Result<()> {
        for file in fs::read_dir(self.deleted())? {
            let file = file?;
            // Moving a file does not change when it was written, only this.
            let moved = file.metadata()?.ctime().try_into().unwrap_or(0);
            let moved = UNIX_EPOCH + Duration::from_secs(moved);
            let age = SystemTime::now().duration_since(moved).unwrap_or_default();
            if age > KEPT && is_note(&file.path()) {
                fs::remove_file(file.path())?;
            }
        }
        Ok(())
    }

    fn write(&self, id: Option<&str>, text: &str) -> io::Result<String> {
        let path = match id {
            Some(id) => self.note(id),
            None => file::unused_path(&self.0, "Note", EXTENSION),
        };
        // Renamed when complete, so a crash cannot leave half a note.
        let unfinished = self.0.join("unfinished");
        fs::write(&unfinished, format!("{text}\n"))?;
        fs::rename(unfinished, &path)?;
        Ok(name(&path).unwrap_or_default())
    }
}

impl NoteStore for Folder {
    fn notes(&self) -> Vec<Note> {
        let Ok(files) = fs::read_dir(&self.0) else {
            return Vec::new();
        };
        let mut notes: Vec<_> = files
            .filter_map(|file| {
                let file = file.ok()?;
                let path = file.path();
                if !is_note(&path) {
                    return None;
                }
                Some(Note {
                    id: name(&path)?,
                    text: fs::read_to_string(&path).ok()?.trim_end().to_owned(),
                    changed: file.metadata().ok()?.modified().ok()?,
                })
            })
            .collect();
        notes.sort_by_key(|note| std::cmp::Reverse(note.changed));
        notes
    }

    fn save(&mut self, id: Option<&str>, text: &str) -> Result<String, String> {
        self.write(id, text)
            .map_err(|error| format!("This note could not be saved: {error}"))
    }

    fn delete(&mut self, id: &str) -> Result<(), String> {
        fs::rename(self.note(id), self.deleted_path(id))
            .map_err(|error| format!("This note could not be deleted: {error}"))
    }

    fn restore(&mut self, id: &str) -> Result<(), String> {
        fs::rename(self.deleted_path(id), self.note(id))
            .map_err(|error| format!("This note could not be brought back: {error}"))
    }
}

fn is_note(path: &Path) -> bool {
    path.extension().is_some_and(|found| found == EXTENSION)
}

fn name(path: &Path) -> Option<String> {
    Some(path.file_stem()?.to_str()?.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_can_be_changed_deleted_and_brought_back() {
        let path =
            std::env::temp_dir().join(format!("seized-desktop-notes-{}", std::process::id()));
        let mut folder = Folder::at(path.clone()).unwrap();
        let id = folder.save(None, "milk").unwrap();
        let other = folder.save(None, "bread").unwrap();
        assert_ne!(id, other);
        assert_eq!(folder.save(Some(&id), "milk\neggs").unwrap(), id);

        let texts = |folder: &Folder| -> Vec<_> {
            let notes = folder.notes().into_iter();
            notes.map(|note| note.text).collect()
        };
        assert!(texts(&folder).contains(&"milk\neggs".to_owned()));
        folder.delete(&id).unwrap();
        assert_eq!(texts(&folder), ["bread"]);
        // A new window does not throw it away at once.
        let mut folder = Folder::at(path.clone()).unwrap();
        folder.restore(&id).unwrap();
        assert_eq!(texts(&folder).len(), 2);
        fs::remove_dir_all(path).unwrap();
    }
}
