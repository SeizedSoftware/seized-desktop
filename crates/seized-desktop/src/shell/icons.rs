//! Finds the pictures of programs in the icon themes.
//! See <https://specifications.freedesktop.org/icon-theme-spec/latest/>.

use std::{
    collections::HashMap,
    env, fs,
    path::{Path, PathBuf},
};

use desktop_core::desk::Icon;
use desktop_shell::cosmic::{self, Cosmic};
use directories::BaseDirs;

/// Every theme has this one behind it.
const LAST: &str = "hicolor";
/// Large enough to look sharp on the bar of a screen with small pixels.
const SIZE: u32 = 64;
/// Larger files are not icons, and would take long to read.
const MOST: u64 = 2 << 20;

/// Where the icons are, by name. Made once, as it reads many folders.
#[derive(Default)]
pub struct Icons(HashMap<String, PathBuf>);

impl Icons {
    pub fn read() -> Self {
        let wanted = Cosmic::open().and_then(|cosmic| cosmic.get(cosmic::ICONS));
        let wanted = wanted.map_or_else(
            || "Cosmic".to_owned(),
            |name| name.trim().trim_matches('"').to_owned(),
        );
        Self::from(&folders(), &wanted)
    }

    fn from(folders: &[PathBuf], theme: &str) -> Self {
        let mut found = HashMap::new();
        for theme in family(folders, theme) {
            let mut best: HashMap<String, (u32, PathBuf)> = HashMap::new();
            for folder in folders {
                collect(&folder.join(&theme), 0, &mut best);
            }
            // A theme wins from those behind it, whatever the sizes.
            for (name, (_, path)) in best {
                found.entry(name).or_insert(path);
            }
        }
        for folder in folders {
            // Loose pictures, from before there were themes.
            let mut best = HashMap::new();
            collect_files(folder, 0, &mut best);
            for (name, (_, path)) in best {
                found.entry(name).or_insert(path);
            }
        }
        Self(found)
    }

    /// The picture itself, for a name or a path.
    pub fn find(&self, icon: Icon) -> Icon {
        let Icon::Named(name) = icon else {
            return icon;
        };
        let path = name.strip_prefix("file://").unwrap_or(&name);
        let path = if path.starts_with('/') {
            Some(PathBuf::from(path))
        } else {
            self.by_name(path).cloned()
        };
        path.and_then(|path| load(&path)).unwrap_or(Icon::None)
    }

    fn by_name(&self, name: &str) -> Option<&PathBuf> {
        let name = Path::new(name);
        let bare = match name.extension().and_then(|one| one.to_str()) {
            Some("png" | "svg" | "xpm") => name.file_stem()?.to_str()?,
            _ => name.to_str()?,
        };
        // `network-wired-symbolic` also goes by `network-wired`.
        self.0
            .get(bare)
            .or_else(|| self.0.get(bare.strip_suffix("-symbolic")?))
            .or_else(|| self.0.get(&format!("{bare}-symbolic")))
    }
}

fn folders() -> Vec<PathBuf> {
    let home = BaseDirs::new();
    let own = home.iter().flat_map(|home| {
        [
            home.home_dir().join(".icons"),
            home.data_dir().join("icons"),
        ]
    });
    let shared = env::var_os("XDG_DATA_DIRS").filter(|folders| !folders.is_empty());
    let shared = shared.unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    let shared = env::split_paths(&shared).map(|folder| folder.join("icons"));
    let pixmaps = PathBuf::from("/usr/share/pixmaps");
    own.chain(shared).chain([pixmaps]).collect()
}

/// The theme and those behind it, nearest first.
fn family(folders: &[PathBuf], theme: &str) -> Vec<String> {
    let mut family = vec![theme.to_owned()];
    let mut at = 0;
    while let Some(theme) = family.get(at).cloned() {
        at += 1;
        let mut files = folders
            .iter()
            .map(|folder| folder.join(&theme).join("index.theme"));
        let index = files.find_map(|file| fs::read_to_string(file).ok());
        let index = index.unwrap_or_default();
        let behind = index
            .lines()
            .find_map(|line| line.strip_prefix("Inherits="));
        for name in behind.unwrap_or_default().split(',').map(str::trim) {
            if !name.is_empty() && !family.iter().any(|one| one == name) {
                family.push(name.to_owned());
            }
        }
    }
    family.retain(|one| one != LAST);
    family.push(LAST.to_owned());
    family
}

fn collect(folder: &Path, depth: u8, best: &mut HashMap<String, (u32, PathBuf)>) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    let name = folder.file_name().unwrap_or_default().to_string_lossy();
    let parent = folder.parent().and_then(Path::file_name);
    let parent = parent.unwrap_or_default().to_string_lossy();
    // `48x48/apps`, `apps/48` or `scalable/apps`.
    let size = [&name, &parent].into_iter().find_map(|name| size(name));
    for entry in entries.flatten() {
        let path = entry.path();
        if depth < 3 && path.is_dir() {
            collect(&path, depth + 1, best);
        } else {
            consider(path, size.unwrap_or(0), best);
        }
    }
}

fn collect_files(folder: &Path, size: u32, best: &mut HashMap<String, (u32, PathBuf)>) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        consider(entry.path(), size, best);
    }
}

/// The size a folder's name stands for.
fn size(name: &str) -> Option<u32> {
    if name == "scalable" {
        return Some(u32::MAX);
    }
    name.split(['x', '@']).next()?.parse().ok()
}

/// Keeps the better of two files for one name.
fn consider(path: PathBuf, size: u32, best: &mut HashMap<String, (u32, PathBuf)>) {
    let extension = path.extension().and_then(|one| one.to_str());
    // A drawing is sharp at any size.
    let mark = match extension {
        Some("svg") => 1_000_000,
        // The nearest that is large enough, or else the largest.
        Some("png") if size >= SIZE => 500_000 - size.min(400_000),
        Some("png") => size,
        _ => return,
    };
    let Some(name) = path.file_stem().and_then(|name| name.to_str()) else {
        return;
    };
    match best.get(name) {
        Some((better, _)) if *better >= mark => {}
        _ => {
            best.insert(name.to_owned(), (mark, path));
        }
    }
}

fn load(path: &Path) -> Option<Icon> {
    if fs::metadata(path).ok()?.len() > MOST {
        return None;
    }
    let content = fs::read(path).ok()?;
    let extension = path.extension().and_then(|one| one.to_str());
    if extension == Some("svg") {
        let is_symbolic = path.to_string_lossy().contains("-symbolic");
        let drawing = if is_symbolic {
            light(&content)
        } else {
            content
        };
        return Some(Icon::Drawing(drawing));
    }
    let picture = image::load_from_memory(&content).ok()?;
    let picture = if picture.width().max(picture.height()) > 2 * SIZE {
        picture.thumbnail(2 * SIZE, 2 * SIZE)
    } else {
        picture
    };
    let picture = picture.into_rgba8();
    Some(Icon::Pixels {
        width: picture.width(),
        height: picture.height(),
        rgba: picture.into_raw(),
    })
}

/// A drawing of one dark color, which desktops paint in the color of their
/// text, in the color of ours.
fn light(drawing: &[u8]) -> Vec<u8> {
    let mut words = String::from_utf8_lossy(drawing).into_owned();
    for dark in [
        "#232323", "#2e3436", "#2e3434", "#222222", "#bebebe", "#000000", "#474747", "#241f31",
    ] {
        words = words.replace(dark, "#ededed");
    }
    // What has no color of its own is black.
    words
        .replacen(
            "<svg",
            "<svg fill=\"#ededed\"",
            usize::from(!has_fill(&words)),
        )
        .into_bytes()
}

fn has_fill(words: &str) -> bool {
    let start = words.find("<svg").unwrap_or(0);
    let end = words[start..]
        .find('>')
        .map_or(words.len(), |end| start + end);
    words[start..end].contains(" fill=")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_theme_wins_from_those_behind_it_and_drawings_from_pixels() {
        let folder = env::temp_dir().join(format!("seized-icons-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let put = |path: &str, content: &str| {
            let path = folder.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, content).unwrap();
        };
        put("Mine/index.theme", "[Icon Theme]\nInherits=Other,hicolor\n");
        put("Mine/48x48/apps/files.png", "");
        put("hicolor/scalable/apps/files.svg", "<svg/>");
        put("Other/16x16/apps/web.png", "");
        put("Other/apps/64/web.png", "");
        put("Other/256x256/apps/web.png", "");
        put("hicolor/scalable/apps/term.svg", "<svg/>");
        put("hicolor/512x512/apps/term.png", "");
        put("loose.svg", "<svg/>");
        let icons = Icons::from(std::slice::from_ref(&folder), "Mine");
        let path = |name| {
            let path = icons.by_name(name)?.strip_prefix(&folder).ok()?;
            Some(path.to_string_lossy().into_owned())
        };
        assert_eq!(path("files").as_deref(), Some("Mine/48x48/apps/files.png"));
        assert_eq!(path("web.png").as_deref(), Some("Other/apps/64/web.png"));
        assert_eq!(
            path("term-symbolic").as_deref(),
            Some("hicolor/scalable/apps/term.svg")
        );
        assert_eq!(path("loose").as_deref(), Some("loose.svg"));
        assert_eq!(path("nothing"), None);
        assert_eq!(icons.find(Icon::Named("files".into())), Icon::None);
        assert!(matches!(
            icons.find(Icon::Named("term".into())),
            Icon::Drawing(_)
        ));
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn dark_drawings_become_light() {
        let light = |words: &str| String::from_utf8(light(words.as_bytes())).unwrap();
        assert_eq!(
            light("<svg><path fill=\"#232323\"/></svg>"),
            "<svg fill=\"#ededed\"><path fill=\"#ededed\"/></svg>"
        );
        assert_eq!(light("<svg fill=\"none\">"), "<svg fill=\"none\">");
    }
}
