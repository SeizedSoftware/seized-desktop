//! COSMIC's own settings. Each is a small file in `~/.config/cosmic`, and what
//! has no file there has its value in `/usr/share/cosmic`. COSMIC follows the
//! files while it runs.
//!
//! Before the first change of a setting, what the user had is kept, so it can
//! always be put back.

mod theme;
mod wear;

pub use self::wear::{WearError, is_worn, put_back_all, wear};

use std::{
    env, fs, io,
    path::{Path, PathBuf},
};

use desktop_core::files;
use directories::BaseDirs;

/// A setting of a part of COSMIC.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Key {
    pub component: &'static str,
    pub name: &'static str,
}

impl Key {
    const fn new(component: &'static str, name: &'static str) -> Self {
        Self { component, name }
    }

    fn path(self) -> PathBuf {
        Path::new(self.component).join("v1").join(self.name)
    }
}

/// Which panels COSMIC shows: its bar and its dock.
pub const PANELS: Key = Key::new("com.system76.CosmicPanel", "entries");

/// The name of the icon theme, in quotes.
pub const ICONS: Key = Key::new("com.system76.CosmicTk", "icon_theme");

const DARK: Key = Key::new("com.system76.CosmicTheme.Mode", "is_dark");
/// Whether the time of day picks the theme.
const BY_DAYLIGHT: Key = Key::new("com.system76.CosmicTheme.Mode", "auto_switch");
const TILES: Key = Key::new("com.system76.CosmicComp", "autotile");
/// Whether tiling is a choice for all workspaces or for each.
const TILES_WHERE: Key = Key::new("com.system76.CosmicComp", "autotile_behavior");
/// The commands behind keys such as Super.
const ACTIONS: Key = Key::new("com.system76.CosmicSettings.Shortcuts", "system_actions");
/// Newer versions of COSMIC have a wallpaper for each theme. Older ones only
/// know the first.
const WALLPAPERS: [Key; 3] = [
    Key::new("com.system76.CosmicBackground", "all"),
    Key::new("com.system76.CosmicBackground.Dark", "all"),
    Key::new("com.system76.CosmicBackground.Light", "all"),
];
const ONE_WALLPAPER: [Key; 3] = [
    Key::new("com.system76.CosmicBackground", "same-on-all"),
    Key::new("com.system76.CosmicBackground.Dark", "same-on-all"),
    Key::new("com.system76.CosmicBackground.Light", "same-on-all"),
];

/// What stands in the place of a setting that had no file.
const ABSENT: &str = "default";

pub struct Cosmic {
    own: PathBuf,
    shared: Vec<PathBuf>,
    /// What the user had before.
    kept: PathBuf,
}

impl Cosmic {
    /// `None` without a home folder.
    pub fn open() -> Option<Self> {
        let folders = BaseDirs::new()?;
        let shared = env::var_os("XDG_DATA_DIRS").filter(|folders| !folders.is_empty());
        let shared = shared.unwrap_or_else(|| "/usr/local/share:/usr/share".into());
        let state = folders
            .state_dir()
            .unwrap_or_else(|| folders.data_local_dir());
        Some(Self {
            own: folders.config_dir().join("cosmic"),
            shared: env::split_paths(&shared)
                .map(|folder| folder.join("cosmic"))
                .collect(),
            kept: state.join("seized-desktop/cosmic"),
        })
    }

    /// Whether COSMIC's settings are on this computer.
    pub fn is_here(&self) -> bool {
        self.get(PANELS).is_some()
    }

    /// As it is now: the user's own, or else what it is by default.
    pub fn get(&self, key: Key) -> Option<String> {
        let folders = [&self.own].into_iter().chain(&self.shared);
        let mut files = folders.map(|folder| folder.join(key.path()));
        files.find_map(|file| fs::read_to_string(file).ok())
    }

    /// The picture behind the windows, when there is one.
    pub fn wallpaper(&self) -> Option<PathBuf> {
        let is_dark = self.get(DARK).is_none_or(|dark| dark.trim() == "true");
        let [any, dark, light] = WALLPAPERS;
        let entry = self
            .get(if is_dark { dark } else { light })
            .or_else(|| self.get(any))?;
        let (_, rest) = entry.split_once("Path(\"")?;
        let (path, _) = rest.split_once('"')?;
        Some(path.into())
    }

    /// Changes it, and reads it back to be sure.
    pub fn set(&self, key: Key, value: &str) -> io::Result<()> {
        let path = self.own.join(key.path());
        self.keep(key)?;
        files::replace(&path, value.as_bytes())?;
        if fs::read_to_string(&path)? == value {
            Ok(())
        } else {
            Err(io::Error::other("the setting did not stay"))
        }
    }

    /// Keeps what the user has, unless something is kept already: then that
    /// is from before our first change.
    fn keep(&self, key: Key) -> io::Result<()> {
        if self.is_changed(key) {
            return Ok(());
        }
        // A first letter tells a value from the lack of one.
        let kept = self.own(key)?.map(|value| format!("={value}"));
        let kept = kept.as_deref().unwrap_or(ABSENT);
        files::replace(&self.kept.join(key.path()), kept.as_bytes())
    }

    /// Whether it was changed and can be put back.
    pub fn is_changed(&self, key: Key) -> bool {
        self.kept.join(key.path()).exists()
    }

    /// Makes it what the user had before our first change. Without a change,
    /// it does nothing.
    pub fn put_back(&self, key: Key) -> io::Result<()> {
        let Some(before) = self.kept(key)? else {
            return Ok(());
        };
        self.restore(key, before.as_deref())?;
        self.forget(key)
    }

    /// The user's own file, if they have one.
    fn own(&self, key: Key) -> io::Result<Option<String>> {
        match fs::read_to_string(self.own.join(key.path())) {
            Ok(value) => Ok(Some(value)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }

    /// What the user had: `None` when nothing was changed, and `Some(None)`
    /// when there was no file.
    fn kept(&self, key: Key) -> io::Result<Option<Option<String>>> {
        match fs::read_to_string(self.kept.join(key.path())) {
            Ok(value) => Ok(Some(value.strip_prefix('=').map(str::to_owned))),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }

    /// Writes the file without keeping what was there, or takes it away.
    fn restore(&self, key: Key, value: Option<&str>) -> io::Result<()> {
        let path = self.own.join(key.path());
        let Some(value) = value else {
            return match fs::remove_file(&path) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
                _ => Ok(()),
            };
        };
        files::replace(&path, value.as_bytes())
    }

    /// What is there now is the user's again.
    fn forget(&self, key: Key) -> io::Result<()> {
        fs::remove_file(self.kept.join(key.path()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub fn cosmic(name: &str) -> Cosmic {
        let folder = env::temp_dir().join(format!("desktop-shell-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let shared = folder.join("shared");
        files::replace(&shared.join(PANELS.path()), b"[\"Panel\",\"Dock\"]").unwrap();
        Cosmic {
            own: folder.join("own"),
            shared: vec![shared],
            kept: folder.join("kept"),
        }
    }

    #[test]
    fn a_setting_without_a_file_goes_back_to_having_none() {
        let cosmic = cosmic("none");
        cosmic.set(PANELS, "[]").unwrap();
        cosmic.set(PANELS, "[\"Dock\"]").unwrap();
        assert_eq!(cosmic.get(PANELS).as_deref(), Some("[\"Dock\"]"));
        assert!(cosmic.is_changed(PANELS));
        cosmic.put_back(PANELS).unwrap();
        assert!(!cosmic.own.join(PANELS.path()).exists());
        assert_eq!(cosmic.get(PANELS).as_deref(), Some("[\"Panel\",\"Dock\"]"));
        assert!(!cosmic.is_changed(PANELS));
    }

    #[test]
    fn the_users_own_value_comes_back_also_after_two_changes() {
        let cosmic = cosmic("own");
        let path = cosmic.own.join(PANELS.path());
        files::replace(&path, b"[\"Panel\"]").unwrap();
        cosmic.set(PANELS, "[]").unwrap();
        cosmic.set(PANELS, "[]").unwrap();
        cosmic.put_back(PANELS).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "[\"Panel\"]");
        // With nothing left to put back, a later choice of the user stays.
        files::replace(&path, b"[\"Dock\"]").unwrap();
        cosmic.put_back(PANELS).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "[\"Dock\"]");
    }
}
