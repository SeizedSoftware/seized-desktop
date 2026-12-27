//! The user's settings, read from `~/.config/seized-desktop/config.toml`.

use std::{
    fs,
    io::{self, ErrorKind},
    path::{Path, PathBuf},
};

use directories::{BaseDirs, ProjectDirs, UserDirs};
use serde::Deserialize;
use toml_edit::{DocumentMut, Item, Table, TableLike, Value};

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("could not read {path}")]
    Read { path: PathBuf, source: io::Error },
    #[error("{path} is not valid: {source}")]
    Parse {
        path: PathBuf,
        source: Box<toml::de::Error>,
    },
    #[error("could not change {path}")]
    Write { path: PathBuf, source: io::Error },
    #[error("there is no home folder to keep the settings in")]
    NoHome,
}

/// What was typed is not a folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("type the whole path of the folder, starting with / or ~/")]
pub struct FolderError;

/// Every setting has a default, so the file may be missing or partial.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub screenshot: ScreenshotConfig,
    pub recording: RecordingConfig,
    pub text: TextConfig,
    pub laser: LaserConfig,
    /// Earlier versions had research here. Read so those files still load,
    /// and not used.
    #[serde(rename = "research")]
    pub earlier_research: Unused,
}

/// A part of the file that is read and left alone.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Unused;

impl<'de> Deserialize<'de> for Unused {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        serde::de::IgnoredAny::deserialize(deserializer).map(|_| Self)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ScreenshotConfig {
    /// Where screenshots are saved. Defaults to `Screenshots` in the pictures
    /// folder.
    pub directory: Option<PathBuf>,
    /// Put every screenshot on the clipboard.
    pub copy: bool,
    /// Save every screenshot as a file.
    pub save: bool,
    /// Open the editor after selecting a region.
    pub edit: bool,
    /// The background that was last put around a screenshot.
    pub background: Option<String>,
}

/// The laser pointer: a bright dot that follows the pointer, for presenting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LaserConfig {
    pub screens: LaserScreens,
    pub color: LaserColor,
    /// The width of the dot, in logical pixels.
    pub size: u32,
    /// A short fading line behind the dot.
    pub trail: bool,
}

impl Default for LaserConfig {
    fn default() -> Self {
        Self {
            screens: LaserScreens::Main,
            color: LaserColor::Red,
            size: 16,
            trail: true,
        }
    }
}

/// Where the laser pointer shows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LaserScreens {
    /// The built-in screen of a laptop, else the first monitor.
    #[default]
    Main,
    All,
}

impl LaserScreens {
    pub fn name(self) -> &'static str {
        match self {
            Self::Main => "main",
            Self::All => "all",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Main => Self::All,
            Self::All => Self::Main,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LaserColor {
    #[default]
    Red,
    Green,
    Blue,
    Yellow,
}

impl LaserColor {
    pub const ALL: [Self; 4] = [Self::Red, Self::Green, Self::Blue, Self::Yellow];

    pub fn name(self) -> &'static str {
        match self {
            Self::Red => "red",
            Self::Green => "green",
            Self::Blue => "blue",
            Self::Yellow => "yellow",
        }
    }

    /// As 8-bit red, green and blue.
    pub fn rgb(self) -> [u8; 3] {
        match self {
            Self::Red => [255, 45, 45],
            Self::Green => [40, 230, 90],
            Self::Blue => [50, 150, 255],
            Self::Yellow => [255, 215, 0],
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Red => Self::Green,
            Self::Green => Self::Blue,
            Self::Blue => Self::Yellow,
            Self::Yellow => Self::Red,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TextConfig {
    /// The languages to read, such as `eng` and `nld`. Empty means every one
    /// that is installed.
    pub languages: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RecordingConfig {
    /// Where recordings are saved. Defaults to `Recordings` in the videos
    /// folder.
    pub directory: Option<PathBuf>,
    /// What is heard in a recording, unless the user chooses otherwise.
    pub sound: Sound,
    /// How many seconds to wait before it starts.
    pub countdown: u32,
}

/// What is heard in a recording.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Sound {
    pub microphone: bool,
    /// Everything the computer plays.
    pub computer: bool,
}

impl Sound {
    pub const NONE: Self = Self {
        microphone: false,
        computer: false,
    };
}

impl Default for Sound {
    fn default() -> Self {
        Self {
            // Nobody should be recorded without having asked for it.
            microphone: false,
            computer: true,
        }
    }
}

impl RecordingConfig {
    /// The configured folder, or the default when there is one.
    pub fn resolved_directory(&self) -> Option<PathBuf> {
        self.directory.clone().or_else(|| {
            let user = UserDirs::new()?;
            let videos = user
                .video_dir()
                .map_or_else(|| user.home_dir().join("Videos"), Path::to_path_buf);
            Some(videos.join("Recordings"))
        })
    }
}

impl Default for ScreenshotConfig {
    fn default() -> Self {
        Self {
            directory: None,
            copy: true,
            save: true,
            edit: true,
            background: None,
        }
    }
}

impl ScreenshotConfig {
    /// The configured folder, or the default when there is one.
    pub fn resolved_directory(&self) -> Option<PathBuf> {
        self.directory.clone().or_else(|| {
            let user = UserDirs::new()?;
            let pictures = user
                .picture_dir()
                .map_or_else(|| user.home_dir().join("Pictures"), Path::to_path_buf);
            Some(pictures.join("Screenshots"))
        })
    }
}

impl Config {
    /// Where the settings live, or `None` when there is no home folder.
    pub fn path() -> Option<PathBuf> {
        ProjectDirs::from("software", "seized", "seized-desktop")
            .map(|dirs| dirs.config_dir().join("config.toml"))
    }

    /// Reads the user's settings. A missing file means the defaults.
    pub fn load() -> Result<Self, ConfigError> {
        Self::path().map_or_else(|| Ok(Self::default()), |path| Self::load_from(&path))
    }

    /// Writes what is different from the file, and leaves the rest of it alone.
    pub fn save(&self) -> Result<(), ConfigError> {
        self.save_to(&Self::path().ok_or(ConfigError::NoHome)?)
    }

    pub fn save_to(&self, path: &Path) -> Result<(), ConfigError> {
        let before = Self::load_from(path)?;
        let failed = |source| ConfigError::Write {
            path: path.to_path_buf(),
            source,
        };
        // Writes to the file itself when this is a link to it.
        let path = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        let text = match fs::read_to_string(&path) {
            Err(error) if error.kind() == ErrorKind::NotFound => String::new(),
            result => result.map_err(failed)?,
        };
        let text = self.change(&before, &text).map_err(failed)?;
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder).map_err(failed)?;
        }
        // Renamed when complete, so a crash cannot leave half a file.
        let unfinished = path.with_extension("unfinished");
        fs::write(&unfinished, text).map_err(failed)?;
        if let Ok(old) = fs::metadata(&path) {
            fs::set_permissions(&unfinished, old.permissions()).map_err(failed)?;
        }
        fs::rename(unfinished, path).map_err(failed)
    }

    /// The text of the file with the settings that differ from `before`.
    fn change(&self, before: &Self, text: &str) -> io::Result<String> {
        let mut document: DocumentMut = text.parse().map_err(io::Error::other)?;
        let folder = |folder: &Option<PathBuf>| {
            let folder = folder.as_ref()?.to_str()?;
            Some(Value::from(folder))
        };
        let languages = |config: &Self| {
            let languages = &config.text.languages;
            (!languages.is_empty()).then(|| Value::from_iter(languages))
        };
        let (shot, old_shot) = (&self.screenshot, &before.screenshot);
        let (record, old_record) = (&self.recording, &before.recording);
        let (laser, old_laser) = (&self.laser, &before.laser);
        for (is_changed, place, value) in [
            (
                shot.directory != old_shot.directory,
                &["screenshot", "directory"][..],
                folder(&shot.directory),
            ),
            (
                shot.copy != old_shot.copy,
                &["screenshot", "copy"],
                Some(shot.copy.into()),
            ),
            (
                shot.save != old_shot.save,
                &["screenshot", "save"],
                Some(shot.save.into()),
            ),
            (
                shot.edit != old_shot.edit,
                &["screenshot", "edit"],
                Some(shot.edit.into()),
            ),
            (
                shot.background != old_shot.background,
                &["screenshot", "background"],
                shot.background.as_deref().map(Value::from),
            ),
            (
                record.directory != old_record.directory,
                &["recording", "directory"],
                folder(&record.directory),
            ),
            (
                record.sound.microphone != old_record.sound.microphone,
                &["recording", "sound", "microphone"],
                Some(record.sound.microphone.into()),
            ),
            (
                record.sound.computer != old_record.sound.computer,
                &["recording", "sound", "computer"],
                Some(record.sound.computer.into()),
            ),
            (
                record.countdown != old_record.countdown,
                &["recording", "countdown"],
                Some(i64::from(record.countdown).into()),
            ),
            (
                laser.screens != old_laser.screens,
                &["laser", "screens"],
                Some(laser.screens.name().into()),
            ),
            (
                laser.color != old_laser.color,
                &["laser", "color"],
                Some(laser.color.name().into()),
            ),
            (
                laser.size != old_laser.size,
                &["laser", "size"],
                Some(i64::from(laser.size).into()),
            ),
            (
                laser.trail != old_laser.trail,
                &["laser", "trail"],
                Some(laser.trail.into()),
            ),
            (
                self.text.languages != before.text.languages,
                &["text", "languages"],
                languages(self),
            ),
        ] {
            if is_changed {
                put(document.as_table_mut(), place, value);
            }
        }
        Ok(document.to_string())
    }

    pub fn load_from(path: &Path) -> Result<Self, ConfigError> {
        let text = match fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Self::default()),
            Err(source) => {
                return Err(ConfigError::Read {
                    path: path.to_path_buf(),
                    source,
                });
            }
        };
        toml::from_str(&text).map_err(|source| ConfigError::Parse {
            path: path.to_path_buf(),
            source: Box::new(source),
        })
    }
}

/// Changes one value, or removes it. Comments beside it stay.
fn put(table: &mut dyn TableLike, place: &[&str], value: Option<Value>) {
    let Some((name, inside)) = place.split_first() else {
        return;
    };
    if inside.is_empty() {
        match (value, table.get_mut(name).and_then(Item::as_value_mut)) {
            (Some(mut value), Some(old)) => {
                *value.decor_mut() = old.decor().clone();
                *old = value;
            }
            (Some(value), None) => {
                table.insert(name, Item::Value(value));
            }
            (None, _) => {
                table.remove(name);
            }
        }
        return;
    }
    let group = table.entry(name).or_insert_with(|| {
        let mut group = Table::new();
        // No empty `[recording]` above `[recording.sound]`.
        group.set_implicit(true);
        Item::Table(group)
    });
    // The file was read before, so a group is always a table.
    if let Some(group) = group.as_table_like_mut() {
        put(group, inside, value);
    }
}

/// Reads a folder as the user types it. Nothing means the default one.
pub fn folder_from(typed: &str) -> Result<Option<PathBuf>, FolderError> {
    let typed = typed.trim();
    if typed.is_empty() {
        return Ok(None);
    }
    let folder = match (typed.strip_prefix('~'), BaseDirs::new()) {
        (Some(rest), Some(base)) if rest.is_empty() || rest.starts_with('/') => {
            base.home_dir().join(rest.trim_start_matches('/'))
        }
        _ => PathBuf::from(typed),
    };
    if folder.is_absolute() {
        Ok(Some(folder))
    } else {
        Err(FolderError)
    }
}

/// The folder as [`folder_from`] reads it, with `~` for the home folder.
pub fn short(folder: &Path) -> String {
    let base = BaseDirs::new();
    let inside = base.and_then(|base| Some(folder.strip_prefix(base.home_dir()).ok()?.to_owned()));
    match inside {
        Some(inside) => format!("~/{}", inside.display()),
        None => folder.display().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_file_means_the_defaults() {
        let config = Config::load_from(Path::new("/nonexistent/seized-desktop.toml")).unwrap();
        assert_eq!(config, Config::default());
    }

    #[test]
    fn a_partial_file_keeps_the_other_defaults() {
        let config: Config = toml::from_str("[screenshot]\nsave = false").unwrap();
        assert!(!config.screenshot.save);
        assert!(config.screenshot.copy && config.screenshot.edit);
    }

    #[test]
    fn a_misspelled_setting_is_an_error() {
        assert!(toml::from_str::<Config>("[screenshot]\nsaev = false").is_err());
    }

    #[test]
    fn saving_only_touches_what_changed() {
        let before =
            "# mine\n[screenshot]\nsave = false # no files\n\n[text]\nlanguages = [\"eng\"]\n";
        let old: Config = toml::from_str(before).unwrap();
        assert_eq!(old.change(&old, before).unwrap(), before);

        let mut new = old.clone();
        new.screenshot.save = true;
        new.screenshot.directory = Some("/tmp/a \"b\"".into());
        new.recording.sound.microphone = true;
        new.text.languages.clear();
        let after = new.change(&old, before).unwrap();
        assert_eq!(toml::from_str::<Config>(&after).unwrap(), new);
        assert!(after.starts_with("# mine\n[screenshot]\nsave = true # no files\n"));
        assert!(!after.contains("[recording]\n"));
        // From nothing, and back to the defaults.
        let after = new.change(&Config::default(), "").unwrap();
        assert_eq!(toml::from_str::<Config>(&after).unwrap(), new);
        let after = Config::default().change(&new, &after).unwrap();
        assert_eq!(toml::from_str::<Config>(&after).unwrap(), Config::default());
    }

    #[test]
    fn a_file_is_made_and_a_link_stays_a_link() {
        let folder =
            std::env::temp_dir().join(format!("seized-desktop-config-{}", std::process::id()));
        let (path, link) = (folder.join("new/config.toml"), folder.join("link.toml"));
        let mut config = Config::default();
        config.screenshot.copy = false;
        config.save_to(&path).unwrap();
        std::os::unix::fs::symlink(&path, &link).unwrap();
        config.screenshot.edit = false;
        config.save_to(&link).unwrap();
        assert!(link.is_symlink());
        assert_eq!(Config::load_from(&path).unwrap(), config);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_folder_is_typed_as_a_whole_path() {
        assert_eq!(folder_from(" "), Ok(None));
        assert_eq!(folder_from("/a b/c"), Ok(Some("/a b/c".into())));
        assert_eq!(folder_from("pictures"), Err(FolderError));
        let home = folder_from("~/x").unwrap().unwrap();
        assert!(home.is_absolute());
        assert_eq!(short(&home), "~/x");
    }

    #[test]
    fn the_laser_settings_are_saved_and_read_back() {
        let folder = std::env::temp_dir().join(format!("laser-config-{}", std::process::id()));
        let path = folder.join("config.toml");
        let mut config = Config::default();
        config.laser.screens = LaserScreens::All;
        config.laser.color = LaserColor::Blue;
        config.laser.size = 24;
        config.laser.trail = false;
        assert!(config.save_to(&path).is_ok());
        let read = Config::load_from(&path).ok();
        let _ = fs::remove_dir_all(&folder);
        assert_eq!(read.map(|read| read.laser), Some(config.laser));
    }
}
