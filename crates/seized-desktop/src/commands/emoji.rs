//! Finds an emoji or a symbol and puts it on the clipboard.

use std::{fs, io, path::PathBuf};

use desktop_core::emoji;
use desktop_ui::toast::{self, Notice};
use directories::ProjectDirs;

use crate::{error::Error, output::clipboard, single::Lock};

/// How many recently used glyphs are kept.
const RECENT: usize = 40;

pub fn run(overlay: Option<Lock>) -> Result<(), Error> {
    let recent = load();
    let shown = emoji::by_text(recent.iter().map(String::as_str));
    let Some(glyph) = desktop_ui::emoji::pick(shown)? else {
        return Ok(());
    };
    drop(overlay);
    clipboard::copy_text(glyph.text)?;
    save(&emoji::remember(&recent, glyph.text, RECENT));
    toast::say(Notice::new(format!("Copied {}", glyph.text), glyph.name))?;
    Ok(())
}

fn path() -> Option<PathBuf> {
    let folders = ProjectDirs::from("software", "seized", "seized-desktop")?;
    let folder = folders.state_dir().unwrap_or_else(|| folders.data_dir());
    Some(folder.join("emoji-recent.txt"))
}

/// One glyph a line, most recent first.
fn load() -> Vec<String> {
    path()
        .and_then(|path| fs::read_to_string(path).ok())
        .map(|text| text.lines().map(str::to_owned).collect())
        .unwrap_or_default()
}

/// Losing the list is not worth an error.
fn save(recent: &[String]) {
    let write = || {
        let path = path().ok_or(io::ErrorKind::NotFound)?;
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        fs::write(path, recent.join("\n"))
    };
    let _: io::Result<()> = write();
}
