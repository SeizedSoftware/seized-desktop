//! Makes COSMIC look and act as the setup says, and puts back what the setup
//! leaves alone.

use std::{
    io,
    path::{Path, PathBuf},
};

use desktop_core::shell::{Mode, ShellConfig};

use super::{
    ACTIONS, BY_DAYLIGHT, Cosmic, DARK, Key, ONE_WALLPAPER, TILES, TILES_WHERE, WALLPAPERS, theme,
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

/// Goes on after a failure, so one setting that cannot change does not keep
/// the others from it. Returns the first failure. `menu` is the command that
/// opens the home.
pub fn wear(cosmic: &Cosmic, config: &ShellConfig, menu: &str) -> Result<(), WearError> {
    let desktop = &config.desktop;
    let mode = desktop.theme;
    let results = [
        named("theme", set_mode(cosmic, mode)),
        // After the theme, as the accent belongs to the one in use.
        theme::wear(cosmic, desktop.accent.then_some(config.look.accent)),
        wallpaper(cosmic, config),
        named("tiling", tiles(cosmic, desktop.tiles)),
        named(
            "shortcuts",
            super_key(cosmic, desktop.super_key.then_some(menu)),
        ),
    ];
    results.into_iter().collect()
}

/// Everything as it was before the first change of ours, but for the panel,
/// which goes with the shell.
pub fn put_back_all(cosmic: &Cosmic) -> Result<(), WearError> {
    wear(cosmic, &ShellConfig::default(), "")
}

/// Whether there is something to put back.
pub fn is_worn(cosmic: &Cosmic) -> bool {
    let keys = [DARK, BY_DAYLIGHT, TILES, TILES_WHERE, ACTIONS];
    let mut keys = keys.iter().chain(&WALLPAPERS).chain(&ONE_WALLPAPER);
    keys.any(|key| cosmic.is_changed(*key)) || theme::is_worn(cosmic)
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

/// Only touches its own line: the other actions in the file are the user's,
/// also those they change after this.
fn super_key(cosmic: &Cosmic, menu: Option<&str>) -> io::Result<()> {
    if let Some(menu) = menu {
        let now = cosmic.own(ACTIONS)?.unwrap_or_default();
        let wanted = with_action(&now, Some(&quoted(menu)));
        return want(cosmic, ACTIONS, Some(&wanted));
    }
    let Some(before) = cosmic.kept(ACTIONS)? else {
        return Ok(());
    };
    let now = cosmic.own(ACTIONS)?.unwrap_or_default();
    let before = before.unwrap_or_default();
    let rest = with_action(&now, action(&before));
    if before.is_empty() && entries(&rest).is_empty() {
        return cosmic.put_back(ACTIONS);
    }
    cosmic.set(ACTIONS, &rest)?;
    cosmic.forget(ACTIONS)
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

/// The command of [`SUPER`] in an entry, in quotes.
fn command(entry: &str) -> Option<&str> {
    let mut lines = entry.trim().lines().map(str::trim);
    let line = lines.find(|line| !line.is_empty() && !line.starts_with("//"))?;
    let command = line.strip_prefix(SUPER)?.trim_start().strip_prefix(':')?;
    Some(command.trim())
}

fn action(text: &str) -> Option<&str> {
    entries(text).into_iter().find_map(command)
}

fn with_action(text: &str, command_now: Option<&str>) -> String {
    let others = entries(text)
        .into_iter()
        .filter(|entry| command(entry).is_none())
        .map(|entry| format!("    {},\n", entry.trim()));
    let ours = command_now.map(|command| format!("    {SUPER}: {command},\n"));
    format!("{{\n{}}}", others.chain(ours).collect::<String>())
}

#[cfg(test)]
mod tests {
    use desktop_core::{files, shell::Desktop};

    use super::*;
    use crate::cosmic::tests::cosmic;

    const USERS: &str = "{\n    /// Mine, with a \"comma\", in it\n    Terminal: \"foot -e \\\"a, b\\\"\",\n    \
                         Launcher: \"rofi\",\n}";

    #[test]
    fn only_the_super_key_changes_in_the_users_actions() {
        let changed = with_action(USERS, Some("\"home\""));
        assert!(changed.contains("foot -e \\\"a, b\\\""));
        assert!(changed.contains("/// Mine, with a \"comma\", in it"));
        assert_eq!(action(&changed), Some("\"home\""));
        assert_eq!(entries(&changed).len(), 2);
        assert_eq!(action(&with_action(USERS, None)), None);
        assert_eq!(
            with_action("", Some("\"home\"")),
            "{\n    Launcher: \"home\",\n}"
        );
    }

    #[test]
    fn the_super_key_goes_back_and_later_choices_stay() {
        let cosmic = cosmic("super");
        cosmic.set(ACTIONS, USERS).unwrap();
        cosmic.forget(ACTIONS).unwrap();
        super_key(&cosmic, Some("home")).unwrap();
        // The user picks another terminal while ours is in use.
        let now = cosmic.get(ACTIONS).unwrap().replace("foot", "kitty");
        files::replace(&cosmic.own.join(ACTIONS.path()), now.as_bytes()).unwrap();
        super_key(&cosmic, None).unwrap();
        let after = cosmic.get(ACTIONS).unwrap();
        assert!(after.contains("kitty") && after.contains("\"rofi\""));
        assert!(!cosmic.is_changed(ACTIONS));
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
                super_key: true,
                ..Desktop::default()
            },
            ..ShellConfig::default()
        };
        wear(&cosmic, &config, "home").unwrap();
        assert_eq!(cosmic.get(DARK).as_deref(), Some("true"));
        assert_eq!(cosmic.get(TILES).as_deref(), Some("true"));
        let wallpaper = cosmic.get(WALLPAPERS[0]).unwrap();
        assert!(wallpaper.contains("moon \\\"1\\\".png"), "{wallpaper}");
        // COSMIC has no separate one for each theme here.
        assert_eq!(cosmic.get(WALLPAPERS[1]), None);
        assert!(is_worn(&cosmic));

        config.desktop.wallpaper = Some("/nowhere/at/all.png".into());
        config.desktop.tiles = None;
        // One that fails does not stop the rest.
        assert!(wear(&cosmic, &config, "home").is_err());
        assert_eq!(cosmic.get(TILES), None);

        put_back_all(&cosmic).unwrap();
        assert!(!is_worn(&cosmic));
        assert_eq!(cosmic.get(DARK).as_deref(), Some("false"));
        assert_eq!(cosmic.get(WALLPAPERS[0]).as_deref(), Some("()"));
        assert_eq!(cosmic.get(ACTIONS), None);
    }
}
