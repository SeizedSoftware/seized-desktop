//! Gives COSMIC an accent.
//!
//! COSMIC works out about forty colours from it, and keeps those in files. Its
//! own settings program can export the theme and import it again, and does
//! that work, so this only changes the one line in between.

use std::{fs, io, path::PathBuf, process::Command};

use desktop_core::{files, shell::Accent};

use super::{Cosmic, DARK, wear::WearError};

const PROGRAM: &str = "cosmic-settings";

/// The dark and the light theme have their own accent.
const MODES: [&str; 2] = ["Dark", "Light"];

pub fn is_worn(cosmic: &Cosmic) -> bool {
    MODES.iter().any(|mode| kept(cosmic, mode).exists())
}

/// The theme in use gets the accent. `None` is the one the user had.
pub fn wear(cosmic: &Cosmic, accent: Option<Accent>) -> Result<(), WearError> {
    if accent.is_none() && !is_worn(cosmic) {
        return Ok(());
    }
    let now = export(cosmic)?;
    let mode = mode(&now);
    let Some(accent) = accent else {
        return put_back(cosmic, &now, mode);
    };
    let wanted = written(accent, &now);
    if value(&now).is_some_and(|value| value == wanted) {
        return Ok(());
    }
    if !kept(cosmic, mode).exists() {
        files::replace(&kept(cosmic, mode), now.as_bytes()).map_err(file)?;
    }
    import(cosmic, &with(&now, &wanted)?)
}

/// Only the accent goes back in the theme in use, as the user may have changed
/// other things since. The other theme can only go back whole.
fn put_back(cosmic: &Cosmic, now: &str, mode: &str) -> Result<(), WearError> {
    for other in MODES.iter().filter(|other| **other != mode) {
        if let Some(before) = before(cosmic, other)? {
            // COSMIC changes to a theme that it imports.
            let is_dark = cosmic.own(DARK).map_err(file)?;
            import(cosmic, &before)?;
            cosmic.restore(DARK, is_dark.as_deref()).map_err(file)?;
            fs::remove_file(kept(cosmic, other)).map_err(file)?;
        }
    }
    if let Some(before) = before(cosmic, mode)? {
        let accent = value(&before).unwrap_or("None");
        import(cosmic, &with(now, accent)?)?;
        fs::remove_file(kept(cosmic, mode)).map_err(file)?;
    }
    Ok(())
}

/// The theme before the first change, as COSMIC exported it.
fn kept(cosmic: &Cosmic, mode: &str) -> PathBuf {
    cosmic
        .kept
        .join(format!("theme-{}.ron", mode.to_lowercase()))
}

fn before(cosmic: &Cosmic, mode: &str) -> Result<Option<String>, WearError> {
    match fs::read_to_string(kept(cosmic, mode)) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(file(error)),
    }
}

fn export(cosmic: &Cosmic) -> Result<String, WearError> {
    let path = cosmic.kept.join("now.ron");
    fs::create_dir_all(&cosmic.kept).map_err(file)?;
    run("export", &path)?;
    let text = fs::read_to_string(&path).map_err(file)?;
    fs::remove_file(path).map_err(file)?;
    Ok(text)
}

fn import(cosmic: &Cosmic, theme: &str) -> Result<(), WearError> {
    let path = cosmic.kept.join("next.ron");
    files::replace(&path, theme.as_bytes()).map_err(file)?;
    let result = run("import", &path);
    fs::remove_file(path).map_err(file)?;
    result
}

fn run(what: &str, path: &std::path::Path) -> Result<(), WearError> {
    let output = Command::new(PROGRAM)
        .args(["appearance", what])
        .arg(path)
        .output()
        .map_err(|error| WearError::Accent(format!("{PROGRAM} did not start ({error})")))?;
    if output.status.success() {
        return Ok(());
    }
    let said = String::from_utf8_lossy(&output.stderr);
    let said = said.lines().next().unwrap_or("no reason given");
    Err(WearError::Accent(said.to_owned()))
}

fn file(source: io::Error) -> WearError {
    WearError::Change {
        what: "theme",
        source,
    }
}

fn mode(theme: &str) -> &'static str {
    let is_light = theme.contains("palette: Light") || theme.contains("palette: HighContrastLight");
    MODES[usize::from(is_light)]
}

/// Before the accent of the theme, and not one of the palette's, which are
/// named `accent_blue` and lie deeper.
const FIELD: &str = "\n    accent: ";

/// Where the accent is, up to the comma.
fn place(theme: &str) -> Option<std::ops::Range<usize>> {
    let start = theme.find(FIELD)? + FIELD.len();
    let mut depth = 0;
    let end = theme[start..].find(|letter| {
        match letter {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ => {}
        }
        letter == ',' && depth == 0
    })?;
    Some(start..start + end)
}

fn value(theme: &str) -> Option<&str> {
    place(theme).map(|place| &theme[place])
}

fn with(theme: &str, accent: &str) -> Result<String, WearError> {
    let place = place(theme)
        .ok_or_else(|| WearError::Accent("this version writes themes in another way".into()))?;
    Ok(format!(
        "{}{accent}{}",
        &theme[..place.start],
        &theme[place.end..]
    ))
}

/// As this version of COSMIC writes a colour. Older ones use fractions.
fn written(accent: Accent, theme: &str) -> String {
    let [red, green, blue] = accent.0;
    if theme.contains("\"#") {
        return format!("Some(\"#{red:02X}{green:02X}{blue:02X}FF\")");
    }
    let [red, green, blue] = accent.0.map(|part| f32::from(part) / 255.0);
    format!("Some((\n        red: {red},\n        green: {green},\n        blue: {blue},\n    ))")
}

#[cfg(test)]
mod tests {
    use super::*;

    const NEW: &str = "(\n    palette: Light((\n        accent_blue: \"#00525AFF\",\n    )),\n    \
                       accent: Some(\"#00525AFF\"),\n    success: None,\n)";
    const OLD: &str = "(\n    palette: Dark((\n        accent_blue: (red: 0.1, green: 0.2, blue: 0.3),\n    \
                       )),\n    accent: Some((\n        red: 0.1,\n        green: 0.2,\n        blue: 0.3,\n    \
                       )),\n    success: None,\n)";

    #[test]
    fn only_the_accent_of_the_theme_changes() {
        for (theme, mode_name) in [(NEW, "Light"), (OLD, "Dark")] {
            assert_eq!(mode(theme), mode_name);
            let wanted = written(Accent::SIGNAL, theme);
            let changed = with(theme, &wanted).unwrap();
            assert_eq!(value(&changed), Some(wanted.as_str()));
            assert!(changed.contains("accent_blue") && changed.contains("success: None"));
            assert_eq!(with(&changed, value(theme).unwrap()).unwrap(), theme);
        }
        assert!(written(Accent::SIGNAL, OLD).contains("red: 1"));
        assert!(with("()", "None").is_err());
    }
}
