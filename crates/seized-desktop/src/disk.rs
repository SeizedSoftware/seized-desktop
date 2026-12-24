//! Lets the user choose files that are on the computer.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
    time::SystemTime,
};

use desktop_core::{
    Config,
    files::{Entry, FileKind, Files, size},
};
use desktop_ui::picker::{self, Question};
use directories::UserDirs;
use jiff::Zoned;

use crate::{error::Error, input, shelf::dates};

struct Disk;

impl Files for Disk {
    fn places(&self) -> Vec<(String, PathBuf)> {
        let Some(user) = UserDirs::new() else {
            return Vec::new();
        };
        let config = Config::load().unwrap_or_default();
        let place = |name: &str, folder: Option<PathBuf>| Some((name.to_owned(), folder?));
        let known = |folder: Option<&Path>| folder.map(Path::to_path_buf);
        let places = [
            place("Home", Some(user.home_dir().to_path_buf())),
            place("Desktop", known(user.desktop_dir())),
            place("Downloads", known(user.download_dir())),
            place("Documents", known(user.document_dir())),
            place("Pictures", known(user.picture_dir())),
            place("Videos", known(user.video_dir())),
            place("Screenshots", config.screenshot.resolved_directory()),
            place("Recordings", config.recording.resolved_directory()),
        ];
        let places = places.into_iter().flatten();
        places.filter(|(_, folder)| folder.is_dir()).collect()
    }

    fn list(&self, folder: &Path, kind: FileKind) -> Result<Vec<Entry>, String> {
        let today = Zoned::now().date();
        let mut found = Vec::new();
        for entry in fs::read_dir(folder).map_err(|error| error.to_string())? {
            let Ok(entry) = entry else { continue };
            let (path, name) = (entry.path(), entry.file_name());
            let name = name.to_string_lossy().into_owned();
            // Also follows a link to where it goes.
            let Ok(about) = fs::metadata(&path) else {
                continue;
            };
            let is_folder = about.is_dir();
            if name.starts_with('.') || !(is_folder || about.is_file() && kind.accepts(&path)) {
                continue;
            }
            let time = about.modified().unwrap_or(SystemTime::UNIX_EPOCH);
            let detail = if is_folder {
                String::new()
            } else {
                let when = dates(time, today).map(|(when, _)| when).unwrap_or_default();
                format!("{}  {when:>15}", size(about.len()))
            };
            let entry = Entry {
                path,
                name,
                is_folder,
                detail,
            };
            found.push((time, entry));
        }
        // Folders by name, then files with the newest first.
        found.sort_by(|(time, one), (other_time, other)| {
            let by_kind = other.is_folder.cmp(&one.is_folder);
            by_kind.then_with(|| {
                if one.is_folder {
                    one.name.to_lowercase().cmp(&other.name.to_lowercase())
                } else {
                    other_time.cmp(time)
                }
            })
        });
        Ok(found.into_iter().map(|(_, entry)| entry).collect())
    }
}

/// The files to work on: the ones that were given, or else copied in a file
/// manager, or else chosen in a window. Empty when the user closed that.
pub fn choose(
    given: Vec<PathBuf>,
    title: &'static str,
    kind: FileKind,
    many: bool,
    folder: Option<PathBuf>,
) -> Result<Vec<PathBuf>, Error> {
    if !given.is_empty() {
        return Ok(given);
    }
    let mut copied = input::copied_files();
    copied.retain(|path| path.is_file() && kind.accepts(path));
    copied.truncate(if many { usize::MAX } else { 1 });
    if !copied.is_empty() {
        return Ok(copied);
    }
    let home = || UserDirs::new().map(|user| user.home_dir().to_path_buf());
    let folder = folder.filter(|folder| folder.is_dir()).or_else(home);
    let question = Question {
        title,
        kind,
        many,
        folder: folder.ok_or(Error::NoDirectory)?,
    };
    Ok(picker::choose(Arc::new(Disk), question)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_come_first_and_other_files_are_left_out() {
        let folder =
            std::env::temp_dir().join(format!("seized-desktop-disk-{}", std::process::id()));
        fs::create_dir_all(folder.join("Zoo")).unwrap();
        fs::create_dir_all(folder.join("art")).unwrap();
        for name in ["a.png", "b.txt", ".hidden.png"] {
            fs::write(folder.join(name), "12345").unwrap();
        }
        let names = |kind| -> Vec<String> {
            let entries = Disk.list(&folder, kind).unwrap();
            entries.into_iter().map(|entry| entry.name).collect()
        };
        assert_eq!(names(FileKind::Picture), ["art", "Zoo", "a.png"]);
        assert_eq!(names(FileKind::Any).len(), 4);
        fs::remove_dir_all(folder).unwrap();
    }
}
