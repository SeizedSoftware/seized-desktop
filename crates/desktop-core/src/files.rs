//! Files on the computer, for a window to choose from.

use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

/// What a window lets the user choose.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileKind {
    Any,
    Picture,
    Video,
    Pdf,
}

impl FileKind {
    /// In a sentence.
    pub fn name(self) -> &'static str {
        match self {
            Self::Any => "files",
            Self::Picture => "pictures",
            Self::Video => "videos",
            Self::Pdf => "PDF files",
        }
    }

    /// Judged by the name only.
    pub fn accepts(self, path: &Path) -> bool {
        let kinds: &[&str] = match self {
            Self::Any => return true,
            Self::Picture => &["png", "jpg", "jpeg", "webp", "bmp", "gif"],
            Self::Video => &["mp4", "mkv", "webm", "mov"],
            Self::Pdf => &["pdf"],
        };
        let extension = path.extension().and_then(|extension| extension.to_str());
        extension.is_some_and(|one| kinds.contains(&one.to_lowercase().as_str()))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub path: PathBuf,
    pub name: String,
    pub is_folder: bool,
    /// The size and the date, such as `2.4 MB  Today 14:30`.
    pub detail: String,
}

/// Looks into folders.
pub trait Files: Send + Sync {
    /// The folders to start from, with their names.
    fn places(&self) -> Vec<(String, PathBuf)>;
    /// The folders in a folder and the files that are accepted, in the order to
    /// show them. Or why it cannot be read.
    fn list(&self, folder: &Path, kind: FileKind) -> Result<Vec<Entry>, String>;
}

/// Writes a whole file in one step, so nobody reads half of it and a crash
/// cannot lose what was there. Keeps its permissions, and writes to the file
/// itself when `path` is a link to it.
pub fn replace(path: &Path, content: &[u8]) -> io::Result<()> {
    let path = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let folder = path.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(folder)?;
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    // COSMIC skips files with this name while it watches a folder.
    let unfinished = folder.join(format!(".atomicwrite-{name}-{}", std::process::id()));
    let result = (|| {
        let mut file = fs::File::create(&unfinished)?;
        if let Ok(existing) = fs::metadata(&path) {
            file.set_permissions(existing.permissions())?;
        }
        file.write_all(content)?;
        file.sync_all()?;
        fs::rename(&unfinished, &path)
    })();
    if result.is_err() {
        // Best effort: the error that matters is the first one.
        let _ = fs::remove_file(&unfinished);
    }
    result
}

/// A size as people read it, such as `2.4 MB`.
pub fn size(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];
    if bytes < 1000 {
        return format!("{bytes} bytes");
    }
    let mut value = bytes as f64 / 1000.0;
    let mut unit = 0;
    while value >= 999.5 && unit + 1 < UNITS.len() {
        value /= 1000.0;
        unit += 1;
    }
    let digits = usize::from(value < 9.95);
    format!("{value:.digits$} {}", UNITS[unit])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_are_short() {
        for (bytes, text) in [
            (0, "0 bytes"),
            (1_000, "1.0 KB"),
            (9_960, "10 KB"),
            (2_440_000, "2.4 MB"),
            (999_900, "1.0 MB"),
            (64_000_000_000, "64 GB"),
        ] {
            assert_eq!(size(bytes), text);
        }
    }

    #[test]
    fn kinds_go_by_the_name() {
        assert!(FileKind::Picture.accepts(Path::new("/a/Photo.JPG")));
        assert!(!FileKind::Pdf.accepts(Path::new("/a/pdf")));
        assert!(FileKind::Any.accepts(Path::new("/a/pdf")));
    }
}
