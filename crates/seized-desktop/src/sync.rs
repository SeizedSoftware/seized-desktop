//! Keeps what the user made the same on all their computers, through a folder
//! that another program syncs, such as Syncthing or Nextcloud. There is no
//! account and no server of ours.
//!
//! Each computer keeps a copy of what the two sides last agreed on. Comparing
//! both with that tells who changed a file, also after days apart. When both
//! did, both versions stay.

use std::{
    collections::BTreeSet,
    fmt, fs,
    io::{self, Read},
    path::{Path, PathBuf},
    time::SystemTime,
};

use desktop_core::{Config, ShellConfig, files, mine, note::NoteKind, shell::Setups};
use directories::ProjectDirs;

use crate::{commands::desktop, error::Error, notes::Folder, single::Lock};

/// Without this file the folder is not ours, or not there: a drive that is not
/// connected looks like a folder where everything was deleted.
const MARKER: &str = "seized-desktop-sync.txt";
const ABOUT: &str = "Seized Desktop keeps notes, snippets, setups and your own tools in this folder.\n\
                     Without this file it stops syncing, so a drive that is away does not delete anything.\n";

/// Nothing that people write by hand is larger.
const LARGEST: u64 = 1024 * 1024;

/// The file with the setup in use, which is alone in its group.
const SHELL: &str = "shell.toml";

/// Files of one kind.
struct Group {
    /// The folder in the shared folder.
    name: &'static str,
    here: PathBuf,
    ending: &'static str,
    /// Only this file.
    only: Option<&'static str>,
    /// Where the other version goes when both sides changed a file, if not
    /// beside it.
    others: Option<PathBuf>,
}

/// What a pass did.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Done {
    pub sent: usize,
    pub received: usize,
    /// Files that changed on both sides.
    pub both: usize,
    /// The setup in use came from elsewhere.
    setup: bool,
}

impl fmt::Display for Done {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} sent, {} received", self.sent, self.received)?;
        if self.both > 0 {
            write!(f, ", {} changed on both sides and kept twice", self.both)?;
        }
        Ok(())
    }
}

#[derive(Debug, thiserror::Error)]
pub enum SyncError {
    #[error("{0} is not there, or is no longer a folder that Seized Desktop syncs with")]
    Away(PathBuf),
    #[error("could not use the folder {path}")]
    Folder { path: PathBuf, source: io::Error },
    #[error("could not sync {file}")]
    File { file: String, source: io::Error },
}

/// One pass, when the user picked a folder.
pub fn now() -> Result<Option<Done>, Error> {
    let Some(shared) = Config::load()?.sync.directory else {
        return Ok(None);
    };
    // The shell and the command line can both be at it.
    let Some(_lock) = Lock::claim("sync")? else {
        return Ok(Some(Done::default()));
    };
    let folders = ProjectDirs::from("software", "seized", "seized-desktop");
    let folders = folders.ok_or(Error::NoDirectory)?;
    let state = folders
        .state_dir()
        .unwrap_or_else(|| folders.data_dir())
        .join("sync");
    let setup = ShellConfig::path().ok_or(Error::NoDirectory)?;
    let config = setup.parent().ok_or(Error::NoDirectory)?;
    let setups = Setups::open()?.folder().to_owned();
    let group = |name, here, ending| Group {
        name,
        here,
        ending,
        only: None,
        others: None,
    };
    let groups = [
        group(
            "notes",
            Folder::open(NoteKind::Note)?.path().to_owned(),
            "txt",
        ),
        group(
            "snippets",
            Folder::open(NoteKind::Snippet)?.path().to_owned(),
            "txt",
        ),
        group("tools", mine::folder().ok_or(Error::NoDirectory)?, "toml"),
        group("setups", setups.clone(), "toml"),
        Group {
            only: Some(SHELL),
            others: Some(setups),
            ..group("desktop", config.to_owned(), "toml")
        },
    ];
    let done = pass(&shared, &state, &groups)?;
    if done.setup {
        // A wallpaper that only the other computer has is no reason to stop.
        if let Err(problem) = desktop::follow(&ShellConfig::load()?) {
            eprintln!("seized-desktop: {problem}");
        }
    }
    Ok(Some(done))
}

fn pass(shared: &Path, state: &Path, groups: &[Group]) -> Result<Done, SyncError> {
    join(shared, state)?;
    let mut done = Done::default();
    let mut problem = None;
    for group in groups {
        let side = Sides {
            group,
            there: shared.join(group.name),
            before: state.join("before").join(group.name),
        };
        for name in side.names() {
            // One file that cannot be synced does not keep the others.
            if let Err(source) = side.settle(&name, &mut done) {
                let file = format!("{}/{name}", group.name);
                problem.get_or_insert(SyncError::File { file, source });
            }
        }
    }
    problem.map_or(Ok(done), Err)
}

/// Starts with a folder that is new, and refuses one that went away.
fn join(shared: &Path, state: &Path) -> Result<(), SyncError> {
    let failed = |source| SyncError::Folder {
        path: shared.to_owned(),
        source,
    };
    let known = state.join("folder");
    let marker = shared.join(MARKER);
    let is_known = fs::read(&known).is_ok_and(|path| path == shared.as_os_str().as_encoded_bytes());
    if is_known {
        return if marker.is_file() {
            Ok(())
        } else {
            Err(SyncError::Away(shared.to_owned()))
        };
    }
    // What another folder agreed on says nothing about this one: a file that
    // is not here yet would look deleted.
    match fs::remove_dir_all(state.join("before")) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(failed(error)),
        _ => {}
    }
    if !marker.is_file() {
        files::replace(&marker, ABOUT.as_bytes()).map_err(failed)?;
    }
    files::replace(&known, shared.as_os_str().as_encoded_bytes()).map_err(failed)
}

/// The three places a file can be: here, in the shared folder, and as it was
/// when those two were last the same.
struct Sides<'a> {
    group: &'a Group,
    there: PathBuf,
    before: PathBuf,
}

impl Sides<'_> {
    /// Every file that is in one of the places.
    fn names(&self) -> BTreeSet<String> {
        let folders = [&self.group.here, &self.there, &self.before];
        let files = folders
            .into_iter()
            .flat_map(|folder| fs::read_dir(folder).into_iter().flatten().flatten());
        let names = files.filter_map(|file| file.file_name().into_string().ok());
        names.filter(|name| self.is_ours(name)).collect()
    }

    fn is_ours(&self, name: &str) -> bool {
        let ending = Path::new(name).extension();
        // Names with a dot first are files that a sync program still writes.
        !name.starts_with('.')
            && ending.is_some_and(|ending| ending == self.group.ending)
            && self.group.only.is_none_or(|only| only == name)
    }

    fn settle(&self, name: &str, done: &mut Done) -> io::Result<()> {
        let here_path = self.group.here.join(name);
        let there_path = self.there.join(name);
        let before_path = self.before.join(name);
        let here = read(&here_path)?;
        let there = read(&there_path)?;
        let before = read(&before_path)?;
        if here == there {
            return write(&before_path, here.as_ref());
        }
        // A setup that is half written would be read as an empty one.
        if self.group.only.is_some()
            && there
                .as_ref()
                .is_some_and(|there| !is_setup(&there.content))
        {
            return Ok(());
        }
        let winner = match (&here, &there) {
            // Only one side changed it.
            _ if here == before => &there,
            _ if there == before => &here,
            // A change wins from a deletion, as that loses nothing.
            (None, _) => &there,
            (_, None) => &here,
            // Both changed it.
            (Some(one), Some(other)) => {
                done.both += 1;
                let (winner, other) = if other.changed > one.changed {
                    (&there, &here)
                } else {
                    (&here, &there)
                };
                self.keep_other(name, other.as_ref())?;
                winner
            }
        };
        if *winner == there {
            if there.is_none() {
                set_aside(&here_path)?;
            } else {
                write(&here_path, there.as_ref())?;
            }
            done.received += 1;
            done.setup |= self.group.only.is_some();
        } else {
            write(&there_path, here.as_ref())?;
            done.sent += 1;
        }
        write(&before_path, winner.as_ref())
    }

    /// Saves the version that did not win under a name that is free. The next
    /// pass takes it to the other computers.
    fn keep_other(&self, name: &str, other: Option<&Version>) -> io::Result<()> {
        let folder = self.group.others.as_ref().unwrap_or(&self.group.here);
        let stem = match self.group.only {
            Some(_) => "Before syncing",
            None => name
                .strip_suffix(&format!(".{}", self.group.ending))
                .unwrap_or(name),
        };
        let ending = self.group.ending;
        let free = (1..).map(|number| {
            let number = if number == 1 {
                String::new()
            } else {
                format!(" {number}")
            };
            folder.join(format!("{stem} - other version{number}.{ending}"))
        });
        let free = free.into_iter().find(|path| !path.exists());
        free.map_or(Ok(()), |path| write(&path, other))
    }
}

#[derive(Debug, Clone)]
struct Version {
    content: Vec<u8>,
    changed: SystemTime,
}

impl PartialEq for Version {
    /// Syncing programs do not all keep the time.
    fn eq(&self, other: &Self) -> bool {
        self.content == other.content
    }
}

/// `None` when it is not there. A link could lead out of the folder, so it
/// counts as something that cannot be synced.
fn read(path: &Path) -> io::Result<Option<Version>> {
    let about = match fs::symlink_metadata(path) {
        Ok(about) => about,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    if !about.is_file() || about.len() > LARGEST {
        return Err(io::Error::other("it is not a small text file"));
    }
    let mut content = Vec::new();
    fs::File::open(path)?
        .take(LARGEST)
        .read_to_end(&mut content)?;
    Ok(Some(Version {
        content,
        changed: about.modified()?,
    }))
}

/// Makes the file this version, with its time, as notes are sorted by that.
fn write(path: &Path, version: Option<&Version>) -> io::Result<()> {
    let Some(version) = version else {
        return match fs::remove_file(path) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        };
    };
    if read(path)?.as_ref() == Some(version) {
        return Ok(());
    }
    files::replace(path, &version.content)?;
    fs::File::options()
        .write(true)
        .open(path)?
        .set_modified(version.changed)
}

/// Another computer deleted it. Here it goes where deleted notes go, and can
/// still be found for a week.
fn set_aside(path: &Path) -> io::Result<()> {
    let (Some(folder), Some(name)) = (path.parent(), path.file_name()) else {
        return Ok(());
    };
    let deleted = folder.join("deleted");
    fs::create_dir_all(&deleted)?;
    fs::rename(path, deleted.join(name))
}

fn is_setup(content: &[u8]) -> bool {
    std::str::from_utf8(content).is_ok_and(|text| toml::from_str::<ShellConfig>(text).is_ok())
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    /// A shared folder and the computers that use it.
    struct Desk(PathBuf);

    impl Desk {
        fn new(name: &str) -> Self {
            let root =
                std::env::temp_dir().join(format!("desktop-sync-{}-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            fs::create_dir_all(&root).unwrap();
            Self(root)
        }

        fn shared(&self) -> PathBuf {
            self.0.join("shared")
        }

        fn note(&self, computer: &str, name: &str) -> PathBuf {
            self.0.join(computer).join("notes").join(name)
        }

        fn put(&self, computer: &str, name: &str, text: &str, age: u64) {
            let path = self.note(computer, name);
            files::replace(&path, text.as_bytes()).unwrap();
            let time = SystemTime::now() - Duration::from_secs(age);
            let file = fs::File::options().write(true).open(path).unwrap();
            file.set_modified(time).unwrap();
        }

        fn sync(&self, computer: &str) -> Result<Done, SyncError> {
            let home = self.0.join(computer);
            let groups = [
                Group {
                    name: "notes",
                    here: home.join("notes"),
                    ending: "txt",
                    only: None,
                    others: None,
                },
                Group {
                    name: "desktop",
                    here: home.join("config"),
                    ending: "toml",
                    only: Some(SHELL),
                    others: Some(home.join("setups")),
                },
            ];
            pass(&self.shared(), &home.join("state"), &groups)
        }

        fn all(&self, computer: &str) -> Vec<(String, String)> {
            let files = fs::read_dir(self.0.join(computer).join("notes")).unwrap();
            let files = files.flatten().filter(|file| file.path().is_file());
            let mut all: Vec<_> = files
                .map(|file| {
                    let text = fs::read_to_string(file.path()).unwrap();
                    (file.file_name().into_string().unwrap(), text)
                })
                .collect();
            all.sort();
            all
        }
    }

    impl Drop for Desk {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn what_changes_on_one_computer_comes_to_the_other() {
        let desk = Desk::new("plain");
        desk.put("laptop", "a.txt", "one", 50);
        desk.put("desktop", "b.txt", "two", 50);
        desk.sync("laptop").unwrap();
        desk.sync("desktop").unwrap();
        desk.sync("laptop").unwrap();
        assert_eq!(desk.all("laptop"), desk.all("desktop"));
        assert_eq!(desk.all("laptop").len(), 2);

        desk.put("desktop", "a.txt", "one more", 10);
        fs::remove_file(desk.note("desktop", "b.txt")).unwrap();
        desk.sync("desktop").unwrap();
        let done = desk.sync("laptop").unwrap();
        assert_eq!((done.sent, done.received, done.both), (0, 2, 0));
        assert_eq!(desk.all("laptop"), [("a.txt".into(), "one more".into())]);
        // What went away elsewhere can still be found here.
        assert!(desk.note("laptop", "deleted/b.txt").exists());
        // And then there is nothing left to do.
        assert_eq!(desk.sync("laptop").unwrap(), Done::default());
        assert_eq!(desk.sync("desktop").unwrap(), Done::default());
    }

    #[test]
    fn a_change_on_both_sides_keeps_both() {
        let desk = Desk::new("both");
        desk.put("laptop", "a.txt", "start", 100);
        desk.sync("laptop").unwrap();
        desk.sync("desktop").unwrap();
        desk.put("laptop", "a.txt", "older", 50);
        desk.put("desktop", "a.txt", "newer", 10);
        desk.sync("laptop").unwrap();
        assert_eq!(desk.sync("desktop").unwrap().both, 1);
        desk.sync("desktop").unwrap();
        desk.sync("laptop").unwrap();
        let expected = [
            ("a - other version.txt".to_owned(), "older".to_owned()),
            ("a.txt".to_owned(), "newer".to_owned()),
        ];
        assert_eq!(desk.all("laptop"), expected);
        assert_eq!(desk.all("desktop"), expected);
    }

    #[test]
    fn a_change_wins_from_a_deletion() {
        let desk = Desk::new("deleted");
        desk.put("laptop", "a.txt", "start", 100);
        desk.sync("laptop").unwrap();
        desk.sync("desktop").unwrap();
        fs::remove_file(desk.note("laptop", "a.txt")).unwrap();
        desk.put("desktop", "a.txt", "still needed", 10);
        desk.sync("laptop").unwrap();
        desk.sync("desktop").unwrap();
        desk.sync("laptop").unwrap();
        assert_eq!(
            desk.all("laptop"),
            [("a.txt".into(), "still needed".into())]
        );
    }

    #[test]
    fn a_folder_that_went_away_deletes_nothing() {
        let desk = Desk::new("away");
        desk.put("laptop", "a.txt", "mine", 100);
        desk.sync("laptop").unwrap();
        fs::remove_dir_all(desk.shared()).unwrap();
        assert!(matches!(desk.sync("laptop"), Err(SyncError::Away(_))));
        // An empty folder in its place, as with a drive that is not connected.
        fs::create_dir_all(desk.shared()).unwrap();
        assert!(matches!(desk.sync("laptop"), Err(SyncError::Away(_))));
        assert_eq!(desk.all("laptop").len(), 1);
    }

    #[test]
    fn a_link_in_the_shared_folder_is_not_followed() {
        let desk = Desk::new("link");
        desk.sync("laptop").unwrap();
        let secret = desk.0.join("secret");
        fs::write(&secret, "key").unwrap();
        let there = desk.shared().join("notes");
        fs::create_dir_all(&there).unwrap();
        std::os::unix::fs::symlink(&secret, there.join("a.txt")).unwrap();
        assert!(matches!(desk.sync("laptop"), Err(SyncError::File { .. })));
        assert!(!desk.note("laptop", "a.txt").exists());
    }

    #[test]
    fn the_other_arrangement_becomes_a_setup_and_half_a_file_waits() {
        let desk = Desk::new("setup");
        let config = |computer: &str| desk.0.join(computer).join("config").join(SHELL);
        files::replace(&config("laptop"), b"[bar]\nsize = 40\n").unwrap();
        desk.sync("laptop").unwrap();
        std::thread::sleep(Duration::from_millis(20));
        files::replace(&config("desktop"), b"[bar]\nsize = 60\n").unwrap();
        let done = desk.sync("desktop").unwrap();
        assert_eq!((done.both, done.setup), (1, false));
        let other = desk
            .0
            .join("desktop/setups/Before syncing - other version.toml");
        assert!(fs::read_to_string(other).unwrap().contains("40"));
        assert!(desk.sync("laptop").unwrap().setup);

        fs::write(desk.shared().join("desktop").join(SHELL), "[bar").unwrap();
        desk.sync("laptop").unwrap();
        assert!(fs::read_to_string(config("laptop")).unwrap().contains("60"));
    }
}
