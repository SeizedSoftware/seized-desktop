//! The programs that are installed, from their desktop entries.
//! See <https://specifications.freedesktop.org/desktop-entry-spec/latest/>.

use std::{
    collections::HashSet,
    env, fs, io,
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::SystemTime,
};

use desktop_core::{
    desk::{Icon, Program},
    search::App,
};
use directories::BaseDirs;

use crate::helper;

/// For programs without a window of their own.
const TERMINAL: [&str; 2] = ["x-terminal-emulator", "-e"];

pub struct Installed {
    app: App,
    icon: Option<String>,
    /// What its windows call themselves.
    window: Option<String>,
    command: Vec<String>,
    folder: Option<PathBuf>,
    needs_terminal: bool,
}

/// Sorted by name.
pub fn installed() -> Vec<Installed> {
    let mut seen = HashSet::new();
    let mut apps = Vec::new();
    for folder in folders() {
        for path in entries(&folder, 0) {
            let id = path.strip_prefix(&folder).unwrap_or(&path);
            let id = id.to_string_lossy().replace('/', "-");
            // An earlier folder wins, also to hide what a later one has.
            if !seen.insert(id.clone()) {
                continue;
            }
            let content = fs::read_to_string(&path).unwrap_or_default();
            apps.extend(read(&id, &content));
        }
    }
    apps.sort_by_key(|installed| installed.app.name.to_lowercase());
    apps
}

pub fn list(installed: &[Installed]) -> Vec<App> {
    let apps = installed.iter();
    apps.map(|installed| installed.app.clone()).collect()
}

pub fn start(installed: &[Installed], id: &str) -> io::Result<()> {
    let found = installed.iter().find(|installed| installed.app.id == id);
    let found = found.ok_or(io::ErrorKind::NotFound)?;
    let mut words: Vec<&str> = found.command.iter().map(String::as_str).collect();
    if found.needs_terminal {
        words.splice(0..0, TERMINAL);
    }
    let (program, arguments) = words.split_first().ok_or(io::ErrorKind::InvalidInput)?;
    let mut command = Command::new(program);
    command
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        // Closing a terminal that Seized Desktop was started in must not close it.
        .process_group(0);
    if let Some(folder) = found.folder.clone().or_else(home) {
        command.current_dir(folder);
    }
    // The shell that starts it stays.
    command.spawn().map(helper::forget)
}

/// As the shell shows them, each with the picture that `find` finds.
pub fn programs(installed: &[Installed], find: impl Fn(Icon) -> Icon) -> Vec<Program> {
    let programs = installed.iter().map(|one| Program {
        id: one.app.id.clone(),
        name: one.app.name.clone(),
        icon: one
            .icon
            .clone()
            .map_or(Icon::None, |name| find(Icon::Named(name))),
        window: one.window.clone(),
    });
    programs.collect()
}

/// When the folders with programs last changed: another answer means that
/// programs came or went.
pub fn changed() -> Vec<Option<SystemTime>> {
    let changed = |folder: PathBuf| fs::metadata(folder).ok()?.modified().ok();
    folders().into_iter().map(changed).collect()
}

fn home() -> Option<PathBuf> {
    BaseDirs::new().map(|folders| folders.home_dir().to_path_buf())
}

/// The user's own first.
fn folders() -> Vec<PathBuf> {
    let own = BaseDirs::new().map(|folders| folders.data_dir().to_path_buf());
    let shared = env::var_os("XDG_DATA_DIRS").filter(|folders| !folders.is_empty());
    let shared = shared.unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    own.into_iter()
        .chain(env::split_paths(&shared))
        .map(|folder| folder.join("applications"))
        .collect()
}

fn entries(folder: &Path, depth: u8) -> Vec<PathBuf> {
    let Ok(files) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for path in files.flatten().map(|file| file.path()) {
        // Some programs keep theirs in a folder, but not in a deep one.
        if path.is_dir() && depth < 3 {
            found.extend(entries(&path, depth + 1));
        } else if path
            .extension()
            .is_some_and(|extension| extension == "desktop")
        {
            found.push(path);
        }
    }
    found
}

/// `None` for an entry that should not be in a menu.
fn read(id: &str, content: &str) -> Option<Installed> {
    let lines = content
        .lines()
        .skip_while(|line| line.trim() != "[Desktop Entry]")
        .skip(1)
        .take_while(|line| !line.starts_with('['));
    let pairs: Vec<_> = lines
        .filter_map(|line| line.split_once('='))
        .map(|(key, value)| (key.trim(), value.trim()))
        .collect();
    let get = |wanted: &str| {
        let found = pairs.iter().find(|(key, _)| *key == wanted);
        found
            .map(|(_, value)| *value)
            .filter(|value| !value.is_empty())
    };
    let is_true = |key| get(key) == Some("true");
    if get("Type") != Some("Application") || is_true("NoDisplay") || is_true("Hidden") {
        return None;
    }
    let desktops = env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    let is_here = |list: &str| {
        list.split(';')
            .any(|name| !name.is_empty() && desktops.split(':').any(|desktop| desktop == name))
    };
    if get("OnlyShowIn").is_some_and(|list| !is_here(list)) || get("NotShowIn").is_some_and(is_here)
    {
        return None;
    }
    let words = |key| {
        let words = get(key).unwrap_or_default().split([';', ' ']);
        words.filter(|word| !word.is_empty()).map(str::to_lowercase)
    };
    let name = unescape(get("Name")?);
    let command = command(&unescape(get("Exec")?), &name);
    if command.is_empty() {
        return None;
    }
    Some(Installed {
        app: App {
            id: id.to_owned(),
            name,
            comment: unescape(get("Comment").or(get("GenericName")).unwrap_or_default()),
            keywords: words("Keywords").chain(words("GenericName")).collect(),
        },
        icon: get("Icon").map(unescape),
        window: get("StartupWMClass").map(unescape),
        command,
        folder: get("Path").map(PathBuf::from),
        needs_terminal: is_true("Terminal"),
    })
}

fn unescape(value: &str) -> String {
    let mut text = String::new();
    let mut rest = value.chars();
    while let Some(next) = rest.next() {
        if next != '\\' {
            text.push(next);
            continue;
        }
        match rest.next() {
            Some('s') => text.push(' '),
            Some('n') => text.push('\n'),
            Some('t') => text.push('\t'),
            Some('r') => text.push('\r'),
            Some('\\') => text.push('\\'),
            // Only means something inside the quotes of a command.
            Some(other) => text.extend(['\\', other]),
            None => {}
        }
    }
    text
}

/// Splits a command into words, without the places for files to open.
fn command(line: &str, name: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word: Option<String> = None;
    let mut is_quoted = false;
    let mut rest = line.chars();
    while let Some(next) = rest.next() {
        match next {
            '"' => {
                is_quoted = !is_quoted;
                word.get_or_insert_default();
            }
            '\\' if is_quoted => word.get_or_insert_default().extend(rest.next()),
            ' ' if !is_quoted => words.extend(word.take()),
            '%' if !is_quoted => match rest.next() {
                Some('%') => word.get_or_insert_default().push('%'),
                Some('c') => word.get_or_insert_default().push_str(name),
                _ => {}
            },
            _ => word.get_or_insert_default().push(next),
        }
    }
    words.extend(word);
    words
}

#[cfg(test)]
mod tests {
    use super::*;

    const ENTRY: &str = "# comment\n[Desktop Entry]\nType=Application\nName=Files\nName[nl]=Bestanden\nGenericName=File Manager\nKeywords=folder;disk;\nExec=files --new \"a \\\\$b\" %U\n\n[Desktop Action x]\nName=Other\nExec=other\n";

    #[test]
    fn an_entry_becomes_a_program() {
        let files = read("files.desktop", ENTRY).unwrap();
        assert_eq!(files.app.name, "Files");
        assert_eq!(files.app.comment, "File Manager");
        assert_eq!(files.app.keywords, ["folder", "disk", "file", "manager"]);
        assert_eq!(files.command, ["files", "--new", "a $b"]);
        assert!(!files.needs_terminal);
    }

    #[test]
    fn hidden_entries_and_links_are_left_out() {
        let with = |line| ENTRY.replace("Name=Files", &format!("Name=Files\n{line}"));
        for line in ["NoDisplay=true", "Hidden=true", "OnlyShowIn=Nowhere;"] {
            assert!(read("x", &with(line)).is_none(), "{line}");
        }
        assert!(read("x", &ENTRY.replace("Application", "Link")).is_none());
        assert!(read("x", "no entry").is_none());
    }

    #[test]
    fn a_command_keeps_its_words() {
        assert_eq!(
            command("env A=1 app  -n %c 100%% %f", "My App"),
            ["env", "A=1", "app", "-n", "My App", "100%"]
        );
    }
}
