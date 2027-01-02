//! Makes COSMIC look and act as the setup says, and puts back what the setup
//! leaves alone.

use std::{
    io,
    path::{Path, PathBuf},
};

use desktop_core::shell::{Mode, ShellConfig};

use super::{
    ACTIONS, BY_DAYLIGHT, Cosmic, DARK, Key, ONE_WALLPAPER, PANELS, TILES, TILES_WHERE, WALLPAPERS,
    theme,
};

#[derive(Debug, thiserror::Error)]
pub enum WearError {
    #[error("could not change COSMIC's {what}")]
    Change {
        what: &'static str,
        source: io::Error,
    },
    #[error("the picture {0} is not there")]
    Picture(PathBuf),
    #[error("COSMIC did not take the accent: {0}")]
    Accent(String),
}

/// The commands that COSMIC's shortcuts can start instead of its own.
pub struct Commands {
    /// Opens the home.
    pub menu: String,
    pub lock: String,
}

impl Commands {
    /// The actions these are for, and whether the setup wants them.
    fn wanted<'a>(
        &'a self,
        cosmic: &Cosmic,
        config: &ShellConfig,
    ) -> [(&'a str, &'a str, bool); 2] {
        // Without our bar the home is not there either, and the user has the
        // launcher that belongs to COSMIC's panel.
        let has_home = cosmic.is_changed(PANELS);
        [
            (SUPER, &self.menu, has_home && config.home.super_key),
            (LOCK, &self.lock, config.desktop.lock),
        ]
    }
}

/// Goes on after a failure, so one setting that cannot change does not keep
/// the others from it. Returns the first failure.
pub fn wear(cosmic: &Cosmic, config: &ShellConfig, commands: &Commands) -> Result<(), WearError> {
    let desktop = &config.desktop;
    let mode = desktop.theme;
    let results = [
        named("theme", set_mode(cosmic, mode)),
        // After the theme, as the accent belongs to the one in use.
        theme::wear(cosmic, desktop.accent.then_some(config.look.accent)),
        wallpaper(cosmic, config),
        named("tiling", tiles(cosmic, desktop.tiles)),
        shortcuts(cosmic, config, commands),
    ];
    results.into_iter().collect()
}

/// Only the shortcuts, for when our bar takes the place of COSMIC's panel or
/// gives it back.
pub fn shortcuts(
    cosmic: &Cosmic,
    config: &ShellConfig,
    commands: &Commands,
) -> Result<(), WearError> {
    let wanted = commands.wanted(cosmic, config);
    named("shortcuts", actions(cosmic, &wanted))
}

fn named(what: &'static str, result: io::Result<()>) -> Result<(), WearError> {
    result.map_err(|source| WearError::Change { what, source })
}

/// `None` is what the user had.
fn want(cosmic: &Cosmic, key: Key, value: Option<&str>) -> io::Result<()> {
    match value {
        Some(value) if cosmic.get(key).is_some_and(|now| now.trim() == value) => Ok(()),
        Some(value) => cosmic.set(key, value),
        None => cosmic.put_back(key),
    }
}

fn set_mode(cosmic: &Cosmic, mode: Option<Mode>) -> io::Result<()> {
    let (dark, by_daylight) = match mode {
        None => (None, None),
        Some(Mode::Dark) => (Some("true"), Some("false")),
        Some(Mode::Light) => (Some("false"), Some("false")),
        // COSMIC picks the theme from here on.
        Some(Mode::Auto) => return want(cosmic, BY_DAYLIGHT, Some("true")),
    };
    want(cosmic, BY_DAYLIGHT, by_daylight)?;
    want(cosmic, DARK, dark)
}

fn tiles(cosmic: &Cosmic, tiles: Option<bool>) -> io::Result<()> {
    // First: a change of the other one then reaches the workspaces that are
    // there already, and not only new ones.
    want(cosmic, TILES_WHERE, tiles.map(|_| "Global"))?;
    want(
        cosmic,
        TILES,
        tiles.map(|on| if on { "true" } else { "false" }),
    )
}

fn wallpaper(cosmic: &Cosmic, config: &ShellConfig) -> Result<(), WearError> {
    let desktop = &config.desktop;
    let entry = match &desktop.wallpaper {
        None => None,
        // A setup from another computer can name a picture that is not here.
        Some(picture) if !picture.exists() => return Err(WearError::Picture(picture.clone())),
        Some(picture) => {
            let (source, seconds) = match (desktop.rotate.seconds(), picture.parent()) {
                (Some(seconds), Some(folder)) => (folder, seconds),
                // Without a folder there is nothing to rotate through.
                _ => (picture.as_path(), 3600),
            };
            Some(background(source, seconds))
        }
    };
    let result = WALLPAPERS
        .iter()
        .zip(&ONE_WALLPAPER)
        .filter(|(all, _)| entry.is_none() || cosmic.get(**all).is_some())
        .try_for_each(|(all, same)| {
            want(cosmic, *same, entry.as_ref().map(|_| "true"))?;
            want(cosmic, *all, entry.as_deref())
        });
    named("wallpaper", result)
}

fn background(source: &Path, seconds: u32) -> String {
    let source = quoted(&source.to_string_lossy());
    format!(
        "(\n    output: \"all\",\n    source: Path({source}),\n    filter_by_theme: false,\n    \
         rotation_frequency: {seconds},\n    filter_method: Lanczos,\n    scaling_mode: Zoom,\n    \
         sampling_method: Alphanumeric,\n)"
    )
}

/// A string as COSMIC's files write it.
fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

/// The action behind the Super key.
const SUPER: &str = "Launcher";
const LOCK: &str = "LockScreen";

/// Gives each action our command, or back what the user had.
///
/// Only touches those lines: the other actions in the file are the user's,
/// also those they change after this.
fn actions(cosmic: &Cosmic, wanted: &[(&str, &str, bool)]) -> io::Result<()> {
    let kept = cosmic.kept(ACTIONS)?;
    let uses_ours = wanted.iter().any(|(.., on)| *on);
    if !uses_ours && kept.is_none() {
        return Ok(());
    }
    let now = cosmic.own(ACTIONS)?.unwrap_or_default();
    let before = kept.flatten().unwrap_or_default();
    let mut next = now.clone();
    for (name, ours, on) in wanted {
        if *on {
            next = with_action(&next, name, Some(&quoted(ours)));
        } else if action(&next, name).is_some_and(|now| is_same(now, ours)) {
            next = with_action(&next, name, action(&before, name));
        }
    }
    if uses_ours {
        return want(cosmic, ACTIONS, Some(&next));
    }
    if before.is_empty() && entries(&next).is_empty() {
        return cosmic.put_back(ACTIONS);
    }
    cosmic.set(ACTIONS, &next)?;
    cosmic.forget(ACTIONS)
}

/// Whether the command in the file is this one of ours, also when the program
/// was somewhere else at the time.
fn is_same(in_file: &str, ours: &str) -> bool {
    let last = |command: &str| command.rsplit('/').next().map(str::to_owned);
    last(in_file.trim_matches('"')) == last(ours)
}

/// The entries of a map such as `{ Launcher: "x", Terminal: "y" }`, each with
/// its comments.
fn entries(text: &str) -> Vec<&str> {
    let text = text.trim();
    let text = text.strip_prefix('{').unwrap_or(text);
    let text = text.strip_suffix('}').unwrap_or(text);
    let (mut entries, mut start) = (Vec::new(), 0);
    let (mut in_string, mut escaped, mut in_comment) = (false, false, false);
    let mut last = ' ';
    for (at, letter) in text.char_indices() {
        match letter {
            '\n' => in_comment = false,
            _ if in_comment => {}
            _ if escaped => escaped = false,
            '\\' if in_string => escaped = true,
            '"' => in_string = !in_string,
            _ if in_string => {}
            '/' if last == '/' => in_comment = true,
            ',' => {
                entries.push(&text[start..at]);
                start = at + 1;
            }
            _ => {}
        }
        last = letter;
    }
    entries.push(&text[start..]);
    entries.retain(|entry| !entry.trim().is_empty());
    entries
}

/// The command of the action `name` in an entry, in quotes.
fn command<'a>(entry: &'a str, name: &str) -> Option<&'a str> {
    let mut lines = entry.trim().lines().map(str::trim);
    let line = lines.find(|line| !line.is_empty() && !line.starts_with("//"))?;
    let command = line.strip_prefix(name)?.trim_start().strip_prefix(':')?;
    Some(command.trim())
}

fn action<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    entries(text)
        .into_iter()
        .find_map(|entry| command(entry, name))
}

fn with_action(text: &str, name: &str, command_now: Option<&str>) -> String {
    let others = entries(text)
        .into_iter()
        .filter(|entry| command(entry, name).is_none())
        .map(|entry| format!("    {},\n", entry.trim()));
    let ours = command_now.map(|command| format!("    {name}: {command},\n"));
    format!("{{\n{}}}", others.chain(ours).collect::<String>())
}

#[cfg(test)]
mod tests {
    use desktop_core::{files, shell::Desktop};

    use super::*;
    use crate::cosmic::tests::cosmic;

    const USERS: &str = "{\n    /// Mine, with a \"comma\", in it\n    Terminal: \"foot -e \\\"a, b\\\"\",\n    \
                         Launcher: \"rofi\",\n}";

    fn commands(folder: &str) -> Commands {
        Commands {
            menu: format!("{folder}/it menu"),
            lock: format!("{folder}/it lock"),
        }
    }

    #[test]
    fn only_one_line_changes_in_the_users_actions() {
        let changed = with_action(USERS, SUPER, Some("\"home\""));
        assert!(changed.contains("foot -e \\\"a, b\\\""));
        assert!(changed.contains("/// Mine, with a \"comma\", in it"));
        assert_eq!(action(&changed, SUPER), Some("\"home\""));
        assert_eq!(entries(&changed).len(), 2);
        assert_eq!(action(&with_action(USERS, SUPER, None), SUPER), None);
        assert_eq!(
            with_action("", SUPER, Some("\"home\"")),
            "{\n    Launcher: \"home\",\n}"
        );
    }

    #[test]
    fn actions_go_back_one_by_one_and_later_choices_stay() {
        let cosmic = cosmic("super");
        cosmic.set(ACTIONS, USERS).unwrap();
        cosmic.forget(ACTIONS).unwrap();
        let mut config = ShellConfig::default();
        let now = |name| {
            let all = cosmic.get(ACTIONS).unwrap();
            action(&all, name).map(str::to_owned)
        };
        cosmic.set(PANELS, "[]").unwrap();
        config.desktop.lock = true;
        wear(&cosmic, &config, &commands("/old")).unwrap();
        assert_eq!(now(LOCK).as_deref(), Some("\"/old/it lock\""));
        // The user picks another terminal while ours is in use.
        let changed = cosmic.get(ACTIONS).unwrap().replace("foot", "kitty");
        files::replace(&cosmic.own.join(ACTIONS.path()), changed.as_bytes()).unwrap();

        // The program moved meanwhile.
        config.home.super_key = false;
        wear(&cosmic, &config, &commands("/new")).unwrap();
        assert_eq!(now(SUPER).as_deref(), Some("\"rofi\""));
        assert_eq!(now(LOCK).as_deref(), Some("\"/new/it lock\""));

        config.desktop.lock = false;
        wear(&cosmic, &config, &commands("/new")).unwrap();
        assert_eq!(now(LOCK), None);
        assert!(now("Terminal").unwrap().contains("kitty"));
        assert!(!cosmic.is_changed(ACTIONS));
    }

    #[test]
    fn super_is_ours_only_while_our_bar_is_there() {
        let cosmic = cosmic("bar");
        let config = ShellConfig::default();
        shortcuts(&cosmic, &config, &commands("/a")).unwrap();
        assert!(!cosmic.is_changed(ACTIONS));
        cosmic.set(PANELS, "[]").unwrap();
        shortcuts(&cosmic, &config, &commands("/a")).unwrap();
        let all = cosmic.get(ACTIONS).unwrap();
        assert_eq!(action(&all, SUPER), Some("\"/a/it menu\""));
        cosmic.put_back(PANELS).unwrap();
        shortcuts(&cosmic, &config, &commands("/a")).unwrap();
        assert!(!cosmic.is_changed(ACTIONS));
        assert_eq!(cosmic.get(ACTIONS), None);
    }

    #[test]
    fn what_a_setup_no_longer_says_is_put_back() {
        let cosmic = cosmic("wear");
        files::replace(&cosmic.own.join(DARK.path()), b"false").unwrap();
        let picture = cosmic.own.join("moon \"1\".png");
        files::replace(&picture, b"").unwrap();
        files::replace(&cosmic.shared[0].join(WALLPAPERS[0].path()), b"()").unwrap();
        let mut config = ShellConfig {
            desktop: Desktop {
                theme: Some(Mode::Dark),
                wallpaper: Some(picture),
                tiles: Some(true),
                ..Desktop::default()
            },
            ..ShellConfig::default()
        };
        cosmic.set(PANELS, "[]").unwrap();
        wear(&cosmic, &config, &commands("/old")).unwrap();
        assert_eq!(cosmic.get(DARK).as_deref(), Some("true"));
        assert_eq!(cosmic.get(TILES).as_deref(), Some("true"));
        let wallpaper = cosmic.get(WALLPAPERS[0]).unwrap();
        assert!(wallpaper.contains("moon \\\"1\\\".png"), "{wallpaper}");
        // COSMIC has no separate one for each theme here.
        assert_eq!(cosmic.get(WALLPAPERS[1]), None);
        assert!(cosmic.is_changed(DARK) && cosmic.is_changed(ACTIONS));

        config.desktop.wallpaper = Some("/nowhere/at/all.png".into());
        config.desktop.tiles = None;
        // One that fails does not stop the rest.
        assert!(wear(&cosmic, &config, &commands("/old")).is_err());
        assert_eq!(cosmic.get(TILES), None);

        cosmic.put_back(PANELS).unwrap();
        wear(&cosmic, &ShellConfig::default(), &commands("/old")).unwrap();
        assert!(!cosmic.is_changed(DARK) && !cosmic.is_changed(ACTIONS));
        assert_eq!(cosmic.get(DARK).as_deref(), Some("false"));
        assert_eq!(cosmic.get(WALLPAPERS[0]).as_deref(), Some("()"));
        assert_eq!(cosmic.get(ACTIONS), None);
    }
}
