//! Starts a command when the user logs in, the way every desktop supports: a
//! file in `~/.config/autostart`.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use directories::BaseDirs;

const FILE: &str = "seized-desktop-clipboard.desktop";

pub fn is_enabled() -> bool {
    path().is_ok_and(|path| path.exists())
}

pub fn enable(program: &Path, arguments: &str) -> io::Result<()> {
    let path = path()?;
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(path, entry(program, arguments))
}

pub fn disable() -> io::Result<()> {
    match fs::remove_file(path()?) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

fn path() -> io::Result<PathBuf> {
    let folders = BaseDirs::new().ok_or(io::ErrorKind::NotFound)?;
    Ok(folders.config_dir().join("autostart").join(FILE))
}

fn entry(program: &Path, arguments: &str) -> String {
    let mut quoted = String::new();
    for character in program.to_string_lossy().chars() {
        match character {
            // Quoted once for the command, and once for the file itself.
            '"' | '`' | '$' => quoted.push_str("\\\\"),
            '\\' => quoted.push_str("\\\\\\"),
            '%' => quoted.push('%'),
            _ => {}
        }
        quoted.push(character);
    }
    format!(
        "[Desktop Entry]\nType=Application\nName=Seized Desktop clipboard history\n\
         Exec=\"{quoted}\" {arguments}\nNoDisplay=true\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strange_paths_are_quoted() {
        let entry = entry(Path::new("/a b/100%/$x"), "clipboard watch");
        assert!(entry.contains("\nExec=\"/a b/100%%/\\\\$x\" clipboard watch\n"));
    }
}
