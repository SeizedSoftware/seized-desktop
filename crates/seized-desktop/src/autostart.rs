//! Starts a command when the user logs in, the way every desktop supports: a
//! file in `~/.config/autostart`.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use desktop_core::files;
use directories::BaseDirs;

/// Something that can start when the user logs in.
pub struct Entry {
    file: &'static str,
    name: &'static str,
}

pub const CLIPBOARD: Entry = Entry {
    file: "seized-desktop-clipboard.desktop",
    name: "Seized Desktop clipboard history",
};

pub const SHELL: Entry = Entry {
    file: "seized-desktop-shell.desktop",
    name: "Seized Desktop shell",
};

/// Gives COSMIC its panel back when the computer stopped before we could.
pub const PANEL: Entry = Entry {
    file: "seized-desktop-panel.desktop",
    name: "Seized Desktop gives the panel back",
};

impl Entry {
    pub fn is_enabled(&self) -> bool {
        self.path().is_ok_and(|path| path.exists())
    }

    /// Whether it is enabled for another copy of this program.
    pub fn is_of_another(&self, arguments: &str) -> io::Result<bool> {
        let program = std::env::current_exe()?;
        match fs::read_to_string(self.path()?) {
            Ok(now) => Ok(now != content(self.name, &program, arguments)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(error),
        }
    }

    /// Starts this program with `arguments` from the next time on.
    pub fn enable(&self, arguments: &str) -> io::Result<()> {
        let program = std::env::current_exe()?;
        files::replace(
            &self.path()?,
            content(self.name, &program, arguments).as_bytes(),
        )
    }

    pub fn disable(&self) -> io::Result<()> {
        match fs::remove_file(self.path()?) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }

    fn path(&self) -> io::Result<PathBuf> {
        let folders = BaseDirs::new().ok_or(io::ErrorKind::NotFound)?;
        Ok(folders.config_dir().join("autostart").join(self.file))
    }
}

/// A program as an `Exec=` line names it.
pub fn quoted(program: &Path) -> String {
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
    format!("\"{quoted}\"")
}

fn content(name: &str, program: &Path, arguments: &str) -> String {
    format!(
        "[Desktop Entry]\nType=Application\nName={name}\n\
         Exec={} {arguments}\nNoDisplay=true\n",
        quoted(program)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strange_paths_are_quoted() {
        let entry = content("It", Path::new("/a b/100%/$x"), "clipboard watch");
        assert!(entry.contains("\nExec=\"/a b/100%%/\\\\$x\" clipboard watch\n"));
    }
}
