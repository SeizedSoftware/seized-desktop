//! What the user arranged: the bar, the home, the look and the widgets, read
//! from `~/.config/seized-desktop/shell.toml`.
//!
//! One file holds all of it, so a whole setup can be copied, kept under a name
//! or synced. A setup may come from a newer version on another computer, so
//! what this version does not know is skipped instead of refused.

use std::{
    fmt, fs,
    io::{self, ErrorKind},
    path::{Path, PathBuf},
    str::FromStr,
};

use directories::ProjectDirs;
use serde::{Deserialize, Deserializer, Serialize, Serializer, de::IntoDeserializer};

use crate::{
    Module,
    files::replace,
    tools::{self, Tool},
};

#[derive(Debug, thiserror::Error)]
pub enum ShellConfigError {
    #[error("could not read {path}")]
    Read { path: PathBuf, source: io::Error },
    #[error("{path} is not valid: {source}")]
    Parse {
        path: PathBuf,
        source: Box<toml::de::Error>,
    },
    #[error("could not change {path}")]
    Write { path: PathBuf, source: io::Error },
    #[error("there is no home folder to keep the setup in")]
    NoHome,
    #[error("there is no setup called {0}")]
    NoSetup(String),
    #[error("a name needs a letter or a digit")]
    Name,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShellConfig {
    pub look: Look,
    pub bar: Bar,
    pub home: Home,
    pub notices: NoticeRules,
    #[serde(deserialize_with = "known")]
    pub widgets: Vec<Widget>,
    pub desktop: Desktop,
}

/// How COSMIC itself should look and act. What is not set here stays as the
/// user has it in COSMIC's settings.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Desktop {
    pub theme: Option<Mode>,
    /// A picture.
    pub wallpaper: Option<PathBuf>,
    /// Goes through the pictures beside the wallpaper.
    pub rotate: Rotate,
    /// Whether windows share the screen instead of lying over each other.
    pub tiles: Option<bool>,
    /// Gives COSMIC the accent of [`Look`].
    pub accent: bool,
    /// Locking shows our lock screen instead of COSMIC's.
    pub lock: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Dark,
    Light,
    /// By the time of day.
    Auto,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Rotate {
    #[default]
    Never,
    Often,
    Hourly,
}

impl Rotate {
    /// How many seconds a picture stays.
    pub fn seconds(self) -> Option<u32> {
        match self {
            Self::Never => None,
            Self::Often => Some(300),
            Self::Hourly => Some(3600),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub accent: Accent,
    pub density: Density,
    /// Whether things glide, or are where they should be at once.
    pub motion: bool,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            accent: Accent::SIGNAL,
            density: Density::default(),
            motion: true,
        }
    }
}

/// The one colour that says what is selected or live, such as `#ff5a5f`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Accent(pub [u8; 3]);

impl Accent {
    pub const SIGNAL: Self = Self([0xff, 0x5a, 0x5f]);
    /// What the windows offer. The file takes any colour.
    pub const ALL: [(&'static str, Self); 5] = [
        ("Signal", Self::SIGNAL),
        ("Teal", Self([0x4f, 0xb3, 0xa9])),
        ("Amber", Self([0xe0, 0xb0, 0x4a])),
        ("Violet", Self([0x9a, 0x8c, 0xff])),
        ("Bone", Self([0xb8, 0xb0, 0xa0])),
    ];
}

impl fmt::Display for Accent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [red, green, blue] = self.0;
        write!(f, "#{red:02x}{green:02x}{blue:02x}")
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("a colour looks like #ff5a5f")]
pub struct AccentError;

impl FromStr for Accent {
    type Err = AccentError;

    fn from_str(text: &str) -> Result<Self, AccentError> {
        let digits = text.trim().trim_start_matches('#');
        if digits.len() != 6 || !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(AccentError);
        }
        let all = u32::from_str_radix(digits, 16).map_err(|_| AccentError)?;
        let [_, red, green, blue] = all.to_be_bytes();
        Ok(Self([red, green, blue]))
    }
}

impl Serialize for Accent {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Accent {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        text.parse().map_err(serde::de::Error::custom)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Density {
    #[default]
    Roomy,
    Compact,
}

/// The side of the screen the bar is on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Edge {
    Top,
    #[default]
    Bottom,
    Left,
    Right,
}

impl Edge {
    pub const ALL: [Self; 4] = [Self::Top, Self::Bottom, Self::Left, Self::Right];

    pub fn name(self) -> &'static str {
        match self {
            Self::Top => "Top",
            Self::Bottom => "Bottom",
            Self::Left => "Left",
            Self::Right => "Right",
        }
    }

    pub fn is_upright(self) -> bool {
        matches!(self, Self::Left | Self::Right)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Screens {
    Main,
    #[default]
    All,
}

/// Something the bar can show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Part {
    /// Opens the home.
    Home,
    Workspaces,
    /// The programs and tools in [`Bar::pinned`].
    Pinned,
    Windows,
    Clock,
    Timers,
    Load,
    Tray,
    Sound,
    Network,
    Battery,
    Notices,
}

impl Part {
    pub const ALL: [Self; 12] = [
        Self::Home,
        Self::Workspaces,
        Self::Pinned,
        Self::Windows,
        Self::Clock,
        Self::Timers,
        Self::Load,
        Self::Tray,
        Self::Sound,
        Self::Network,
        Self::Battery,
        Self::Notices,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Home => "Home button",
            Self::Workspaces => "Workspaces",
            Self::Pinned => "Pinned programs",
            Self::Windows => "Open windows",
            Self::Clock => "Clock",
            Self::Timers => "Timers",
            Self::Load => "Processor and memory",
            Self::Tray => "Tray icons",
            Self::Sound => "Sound",
            Self::Network => "Network",
            Self::Battery => "Battery",
            Self::Notices => "Notifications",
        }
    }
}

/// A stretch of the bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Start,
    Center,
    End,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bar {
    pub edge: Edge,
    /// How thick it is, in logical pixels.
    pub size: u32,
    /// Out of sight until the pointer reaches the edge.
    pub autohide: bool,
    pub screens: Screens,
    /// Whether open windows show their title, or only their icon.
    pub titles: bool,
    pub seconds: bool,
    #[serde(deserialize_with = "known")]
    pub start: Vec<Part>,
    #[serde(deserialize_with = "known")]
    pub center: Vec<Part>,
    #[serde(deserialize_with = "known")]
    pub end: Vec<Part>,
    /// Programs by the name of their desktop entry, such as
    /// `firefox.desktop`, and tools as `tool:shot region`.
    pub pinned: Vec<String>,
}

impl Default for Bar {
    fn default() -> Self {
        Self {
            edge: Edge::Bottom,
            size: 44,
            autohide: false,
            screens: Screens::All,
            titles: true,
            seconds: false,
            start: vec![Part::Home, Part::Workspaces, Part::Pinned, Part::Windows],
            center: Vec::new(),
            end: vec![
                Part::Timers,
                Part::Load,
                Part::Tray,
                Part::Network,
                Part::Sound,
                Part::Battery,
                Part::Clock,
                Part::Notices,
            ],
            pinned: Vec::new(),
        }
    }
}

impl Bar {
    pub const SIZES: std::ops::RangeInclusive<u32> = 32..=72;

    /// A size that can be drawn, whatever the file says.
    pub fn thickness(&self) -> u32 {
        self.size.clamp(*Self::SIZES.start(), *Self::SIZES.end())
    }

    pub fn place(&self, part: Part) -> Option<Place> {
        [Place::Start, Place::Center, Place::End]
            .into_iter()
            .find(|place| self.parts(*place).contains(&part))
    }

    pub fn parts(&self, place: Place) -> &Vec<Part> {
        match place {
            Place::Start => &self.start,
            Place::Center => &self.center,
            Place::End => &self.end,
        }
    }

    fn parts_mut(&mut self, place: Place) -> &mut Vec<Part> {
        match place {
            Place::Start => &mut self.start,
            Place::Center => &mut self.center,
            Place::End => &mut self.end,
        }
    }

    /// Takes the part from where it is and puts it at the end of `place`.
    /// `None` takes it off the bar.
    pub fn put(&mut self, part: Part, place: Option<Place>) {
        for parts in [&mut self.start, &mut self.center, &mut self.end] {
            parts.retain(|other| *other != part);
        }
        if let Some(place) = place {
            self.parts_mut(place).push(part);
        }
    }

    /// Moves the part past its neighbour: backward is negative. At the end of
    /// a stretch it goes on into the next one.
    pub fn shift(&mut self, part: Part, by: isize) {
        let Some(place) = self.place(part) else {
            return;
        };
        let parts = self.parts_mut(place);
        let Some(at) = parts.iter().position(|other| *other == part) else {
            return;
        };
        let to = at as isize + by.signum();
        if to >= 0 && (to as usize) < parts.len() {
            parts.swap(at, to as usize);
            return;
        }
        let next = match (place, by > 0) {
            (Place::Start, true) | (Place::End, false) => Place::Center,
            (Place::Center, true) => Place::End,
            (Place::Center, false) => Place::Start,
            _ => return,
        };
        self.put(part, None);
        let parts = self.parts_mut(next);
        let at = if by > 0 { 0 } else { parts.len() };
        parts.insert(at, part);
    }

    pub fn pin(&mut self, id: &str, pinned: bool) {
        self.pinned.retain(|other| other != id);
        if pinned {
            self.pinned.push(id.to_owned());
        }
    }
}

/// How the home is arranged. Tools are named by their command, as in
/// `shot region`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Home {
    /// Large at the top.
    pub pinned: Vec<String>,
    /// Not in a section. Search still finds them.
    pub hidden: Vec<String>,
    /// The sections in the user's order. Those that are missing come last.
    #[serde(deserialize_with = "known")]
    pub sections: Vec<Module>,
    /// Tools in the user's order. Those that are missing keep their own.
    pub tools: Vec<String>,
    /// The Super key opens the home instead of COSMIC's launcher, for as long
    /// as the shell is on.
    pub super_key: bool,
}

impl Default for Home {
    fn default() -> Self {
        Self {
            pinned: Vec::new(),
            hidden: Vec::new(),
            sections: Vec::new(),
            tools: Vec::new(),
            super_key: true,
        }
    }
}

impl Home {
    /// How many fit in the row of pinned tools.
    pub const PINS: usize = 4;

    pub fn sections(&self) -> Vec<Module> {
        let mut sections = Vec::new();
        for section in self.sections.iter().chain(&Module::ALL) {
            if !sections.contains(section) {
                sections.push(*section);
            }
        }
        sections
    }

    /// The tools of a section in the user's order, hidden ones included.
    pub fn tools(&self, section: Module) -> Vec<&'static Tool> {
        let mut found: Vec<_> = section.tools().collect();
        let place = |tool: &Tool| self.tools.iter().position(|name| name == tool.slug());
        // Sorting is stable, so the rest stays as it was, at the end.
        found.sort_by_key(|tool| place(tool).unwrap_or(usize::MAX));
        found
    }

    pub fn is_hidden(&self, tool: &Tool) -> bool {
        self.hidden.iter().any(|name| name == tool.slug())
    }

    pub fn is_pinned(&self, tool: &Tool) -> bool {
        self.pinned.iter().any(|name| name == tool.slug())
    }

    pub fn pinned(&self) -> Vec<&'static Tool> {
        let pinned = self.pinned.iter();
        let found = pinned.filter_map(|name| tools::ALL.iter().find(|tool| tool.slug() == name));
        found.take(Self::PINS).collect()
    }

    pub fn toggle_hidden(&mut self, tool: &Tool) {
        toggle(&mut self.hidden, tool.slug());
    }

    /// Returns whether there was room.
    pub fn toggle_pinned(&mut self, tool: &Tool) -> bool {
        if !self.is_pinned(tool) && self.pinned().len() >= Self::PINS {
            return false;
        }
        toggle(&mut self.pinned, tool.slug());
        true
    }

    /// Moves a tool past its neighbour in its section.
    pub fn shift_tool(&mut self, tool: &Tool, by: isize) {
        let mut order = self.tools(tool.module);
        let Some(at) = order.iter().position(|one| one.id == tool.id) else {
            return;
        };
        let to = at as isize + by.signum();
        if to < 0 || to as usize >= order.len() {
            return;
        }
        order.swap(at, to as usize);
        self.tools
            .retain(|name| !order.iter().any(|one| one.slug() == name));
        self.tools
            .extend(order.iter().map(|one| one.slug().to_owned()));
    }

    /// Moves a pinned tool past the one beside it.
    pub fn shift_pinned(&mut self, tool: &Tool, by: isize) {
        // Without the names of tools that are gone, which have no place.
        let mut order: Vec<_> = self
            .pinned()
            .iter()
            .map(|one| one.slug().to_owned())
            .collect();
        let at = order.iter().position(|name| name == tool.slug());
        let to = at.and_then(|at| at.checked_add_signed(by.signum()));
        if let (Some(at), Some(to)) = (at, to)
            && to < order.len()
        {
            order.swap(at, to);
            self.pinned = order;
        }
    }

    pub fn shift_section(&mut self, section: Module, by: isize) {
        let mut order = self.sections();
        let Some(at) = order.iter().position(|one| *one == section) else {
            return;
        };
        let to = at as isize + by.signum();
        if to >= 0 && (to as usize) < order.len() {
            order.swap(at, to as usize);
            self.sections = order;
        }
    }
}

fn toggle(names: &mut Vec<String>, name: &str) {
    match names.iter().position(|other| other == name) {
        Some(at) => {
            names.remove(at);
        }
        None => names.push(name.to_owned()),
    }
}

/// Which notifications show themselves.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct NoticeRules {
    /// Keep them, but show only the urgent ones.
    pub quiet: bool,
    /// Never from these programs, not even in the list.
    pub muted: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WidgetKind {
    Clock,
    Timers,
    Load,
    Notes,
}

impl WidgetKind {
    pub const ALL: [Self; 4] = [Self::Clock, Self::Timers, Self::Load, Self::Notes];

    pub fn name(self) -> &'static str {
        match self {
            Self::Clock => "Clock",
            Self::Timers => "Timers",
            Self::Load => "Processor and memory",
            Self::Notes => "Latest notes",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Corner {
    TopLeft,
    #[default]
    TopRight,
    BottomLeft,
    BottomRight,
}

impl Corner {
    pub const ALL: [Self; 4] = [
        Self::TopLeft,
        Self::TopRight,
        Self::BottomLeft,
        Self::BottomRight,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::TopLeft => "Top left",
            Self::TopRight => "Top right",
            Self::BottomLeft => "Bottom left",
            Self::BottomRight => "Bottom right",
        }
    }
}

/// Something on the desktop, under the windows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Widget {
    pub kind: WidgetKind,
    #[serde(default)]
    pub corner: Corner,
}

/// Reads a list and skips what this version does not know.
fn known<'de, T, D>(deserializer: D) -> Result<Vec<T>, D::Error>
where
    T: Deserialize<'de>,
    D: Deserializer<'de>,
{
    let all = Vec::<toml::Value>::deserialize(deserializer)?;
    let read = |value: toml::Value| T::deserialize(value.into_deserializer()).ok();
    Ok(all.into_iter().filter_map(read).collect())
}

const HEADER: &str = "# How your desktop is arranged. Seized Desktop rewrites this file when you change\n# something in its windows, and picks up what you change here.\n\n";

impl ShellConfig {
    /// `None` when there is no home folder.
    pub fn path() -> Option<PathBuf> {
        folder().map(|folder| folder.join("shell.toml"))
    }

    pub fn load() -> Result<Self, ShellConfigError> {
        Self::path().map_or_else(|| Ok(Self::default()), |path| Self::load_from(&path))
    }

    pub fn save(&self) -> Result<(), ShellConfigError> {
        self.save_to(&Self::path().ok_or(ShellConfigError::NoHome)?)
    }

    /// A missing file means the defaults.
    pub fn load_from(path: &Path) -> Result<Self, ShellConfigError> {
        let text = match fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Self::default()),
            Err(source) => {
                let path = path.to_path_buf();
                return Err(ShellConfigError::Read { path, source });
            }
        };
        toml::from_str(&text).map_err(|source| ShellConfigError::Parse {
            path: path.to_path_buf(),
            source: Box::new(source),
        })
    }

    pub fn save_to(&self, path: &Path) -> Result<(), ShellConfigError> {
        let failed = |source| ShellConfigError::Write {
            path: path.to_path_buf(),
            source,
        };
        let text = toml::to_string(self).map_err(|error| failed(io::Error::other(error)))?;
        // One that the user made a mistake in was read as the defaults. It
        // stays beside the new one, as there may be much in it.
        if matches!(Self::load_from(path), Err(ShellConfigError::Parse { .. })) {
            fs::rename(path, path.with_extension("toml.broken")).map_err(failed)?;
        }
        replace(path, format!("{HEADER}{text}").as_bytes()).map_err(failed)
    }
}

fn folder() -> Option<PathBuf> {
    ProjectDirs::from("software", "seized", "seized-desktop")
        .map(|folders| folders.config_dir().to_path_buf())
}

/// Whole arrangements kept under a name, such as Work and Gaming.
pub struct Setups(PathBuf);

impl Setups {
    pub fn open() -> Result<Self, ShellConfigError> {
        let folder = folder().ok_or(ShellConfigError::NoHome)?;
        Ok(Self::at(folder.join("setups")))
    }

    pub fn at(folder: PathBuf) -> Self {
        Self(folder)
    }

    pub fn folder(&self) -> &Path {
        &self.0
    }

    /// Their names, sorted.
    pub fn names(&self) -> Vec<String> {
        let files = fs::read_dir(&self.0).into_iter().flatten().flatten();
        let mut names: Vec<_> = files
            .filter_map(|file| {
                let path = file.path();
                let is_setup = path.extension().is_some_and(|ending| ending == "toml");
                is_setup.then(|| path.file_stem()?.to_str().map(str::to_owned))?
            })
            .collect();
        names.sort_by_key(|name| name.to_lowercase());
        names
    }

    pub fn save(&self, name: &str, config: &ShellConfig) -> Result<(), ShellConfigError> {
        config.save_to(&self.file(name)?)
    }

    pub fn load(&self, name: &str) -> Result<ShellConfig, ShellConfigError> {
        let file = self.file(name)?;
        if !file.exists() {
            return Err(ShellConfigError::NoSetup(name.to_owned()));
        }
        ShellConfig::load_from(&file)
    }

    pub fn remove(&self, name: &str) -> Result<(), ShellConfigError> {
        let path = self.file(name)?;
        fs::remove_file(&path).map_err(|source| match source.kind() {
            ErrorKind::NotFound => ShellConfigError::NoSetup(name.to_owned()),
            _ => ShellConfigError::Write { path, source },
        })
    }

    /// A name cannot lead out of the folder.
    fn file(&self, name: &str) -> Result<PathBuf, ShellConfigError> {
        let name = name.trim();
        let is_plain = |letter: char| letter.is_alphanumeric() || " -_".contains(letter);
        if !name.contains(char::is_alphanumeric) || !name.chars().all(is_plain) {
            return Err(ShellConfigError::Name);
        }
        Ok(self.0.join(format!("{name}.toml")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ToolId;

    fn tool(id: ToolId) -> &'static Tool {
        tools::ALL.iter().find(|tool| tool.id == id).unwrap()
    }

    #[test]
    fn a_setup_survives_being_written_and_read() {
        let mut config = ShellConfig::default();
        config.look.accent = Accent([1, 2, 255]);
        config.bar.edge = Edge::Left;
        config.bar.pin("firefox.desktop", true);
        config.home.shift_section(Module::Files, -1);
        config.desktop.wallpaper = Some("/pictures/moon.png".into());
        config.desktop.rotate = Rotate::Hourly;
        config.widgets.push(Widget {
            kind: WidgetKind::Clock,
            corner: Corner::BottomLeft,
        });
        let text = toml::to_string(&config).unwrap();
        assert_eq!(toml::from_str::<ShellConfig>(&text).unwrap(), config);
        assert_eq!(
            toml::from_str::<ShellConfig>("").unwrap(),
            ShellConfig::default()
        );
    }

    #[test]
    fn what_a_newer_version_added_is_skipped() {
        let text = "future = 1\n[bar]\nstart = [\"home\", \"weather\", \"clock\"]\nsize = 900\n\
                    [[widgets]]\nkind = \"moon\"\n[[widgets]]\nkind = \"load\"\n";
        let config: ShellConfig = toml::from_str(text).unwrap();
        assert_eq!(config.bar.start, [Part::Home, Part::Clock]);
        assert_eq!(config.bar.thickness(), 72);
        assert_eq!(config.widgets.len(), 1);
    }

    #[test]
    fn a_part_moves_along_the_whole_bar() {
        let mut bar = Bar {
            start: vec![Part::Home, Part::Windows],
            center: vec![Part::Clock],
            end: vec![Part::Sound],
            ..Bar::default()
        };
        for expected in [
            Place::Start,
            Place::Center,
            Place::Center,
            Place::End,
            Place::End,
            Place::End,
        ] {
            bar.shift(Part::Home, 1);
            assert_eq!(bar.place(Part::Home), Some(expected));
        }
        assert_eq!(bar.end, [Part::Sound, Part::Home]);
        bar.shift(Part::Sound, -1);
        assert_eq!(bar.center, [Part::Clock, Part::Sound]);
        bar.put(Part::Sound, None);
        assert_eq!(bar.place(Part::Sound), None);
    }

    #[test]
    fn the_home_keeps_the_order_and_forgets_nothing() {
        let mut home = Home::default();
        let (first, second) = (tool(ToolId::CaptureRegion), tool(ToolId::CaptureScreen));
        home.shift_tool(first, 1);
        let order = home.tools(Module::Screenshots);
        assert_eq!([order[0].id, order[1].id], [second.id, first.id]);
        assert_eq!(order.len(), Module::Screenshots.tools().count());
        home.shift_section(Module::Assist, -1);
        assert_eq!(home.sections()[4], Module::Assist);
        assert_eq!(home.sections().len(), Module::ALL.len());
        for one in Module::Screenshots.tools().take(Home::PINS) {
            assert!(home.toggle_pinned(one));
        }
        assert!(!home.toggle_pinned(tool(ToolId::Timer)));
        assert!(home.toggle_pinned(first));
        assert!(!home.is_pinned(first));
    }

    #[test]
    fn setups_stay_in_their_folder() {
        let folder = std::env::temp_dir().join(format!("desktop-setups-{}", std::process::id()));
        let setups = Setups::at(folder.clone());
        let mut config = ShellConfig::default();
        config.bar.autohide = true;
        setups.save("Work", &config).unwrap();
        assert_eq!(setups.names(), ["Work"]);
        assert_eq!(setups.load("Work").unwrap(), config);
        for name in ["../x", "", "a/b", " - "] {
            assert!(setups.save(name, &config).is_err(), "{name}");
        }
        setups.remove("Work").unwrap();
        assert!(setups.load("Work").is_err());
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_colour_is_written_as_people_know_it() {
        assert_eq!("#FF5a5f".parse(), Ok(Accent::SIGNAL));
        assert_eq!(Accent::SIGNAL.to_string(), "#ff5a5f");
        for wrong in ["", "#ff", "#gg5a5f", "red"] {
            assert!(wrong.parse::<Accent>().is_err());
        }
    }

    #[test]
    fn a_file_with_a_mistake_is_kept_beside_the_new_one() {
        let path = std::env::temp_dir()
            .join(format!("desktop-core-broken-{}", std::process::id()))
            .join("shell.toml");
        replace(&path, b"this is not toml").unwrap();
        assert!(ShellConfig::load_from(&path).is_err());
        ShellConfig::default().save_to(&path).unwrap();
        assert_eq!(
            ShellConfig::load_from(&path).unwrap(),
            ShellConfig::default()
        );
        let kept = fs::read_to_string(path.with_extension("toml.broken")).unwrap();
        assert_eq!(kept, "this is not toml");
    }

    #[test]
    fn a_pinned_tool_moves_past_the_one_beside_it() {
        let mut home = Home {
            pinned: vec!["gone".into(), "note".into(), "timer".into()],
            ..Home::default()
        };
        let timer = *home.pinned().last().unwrap();
        home.shift_pinned(timer, -1);
        assert_eq!(home.pinned, ["timer", "note"]);
        home.shift_pinned(timer, -1);
        assert_eq!(home.pinned, ["timer", "note"]);
    }
}
