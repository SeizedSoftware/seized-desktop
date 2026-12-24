//! Moves files to the trash of the desktop, so its file manager can bring them
//! back too. Follows the freedesktop.org trash specification, for files on the
//! same disk as the home folder.

use std::{
    fs::{self, OpenOptions},
    io::{self, ErrorKind, Write},
    os::unix::ffi::OsStrExt,
    path::{Path, PathBuf},
};

use directories::BaseDirs;
use jiff::Zoned;

/// A file in the trash.
#[derive(Debug)]
pub struct Trashed {
    original: PathBuf,
    file: PathBuf,
    info: PathBuf,
}

impl Trashed {
    /// Puts the file back where it was.
    pub fn restore(&self) -> io::Result<()> {
        if self.original.exists() {
            return Err(io::Error::new(
                ErrorKind::AlreadyExists,
                "there is another file with that name now",
            ));
        }
        fs::rename(&self.file, &self.original)?;
        fs::remove_file(&self.info)
    }
}

pub fn put(path: &Path) -> io::Result<Trashed> {
    let folders = BaseDirs::new()
        .ok_or_else(|| io::Error::new(ErrorKind::NotFound, "there is no home folder"))?;
    put_in(&folders.data_dir().join("Trash"), path)
}

fn put_in(trash: &Path, path: &Path) -> io::Result<Trashed> {
    let original = std::path::absolute(path)?;
    let (files, infos) = (trash.join("files"), trash.join("info"));
    fs::create_dir_all(&files)?;
    fs::create_dir_all(&infos)?;
    let name = original.file_name().unwrap_or_default().to_string_lossy();
    let time = Zoned::now().strftime("%Y-%m-%dT%H:%M:%S");
    let note = format!(
        "[Trash Info]\nPath={}\nDeletionDate={time}\n",
        escaped(&original)
    );
    let names = std::iter::once(name.to_string()).chain((2..).map(|n| format!("{name}.{n}")));
    for name in names {
        let (file, info) = (files.join(&name), infos.join(format!("{name}.trashinfo")));
        if file.symlink_metadata().is_ok() {
            continue;
        }
        // Making the note first claims the name.
        match OpenOptions::new().write(true).create_new(true).open(&info) {
            Ok(mut claimed) => claimed.write_all(note.as_bytes())?,
            Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
        if let Err(error) = fs::rename(&original, &file) {
            fs::remove_file(&info)?;
            return Err(match error.kind() {
                ErrorKind::CrossesDevices => {
                    io::Error::other("it is on another disk than your home folder")
                }
                _ => error,
            });
        }
        return Ok(Trashed {
            original,
            file,
            info,
        });
    }
    unreachable!("there is always another name")
}

fn escaped(path: &Path) -> String {
    let bytes = path.as_os_str().as_bytes().iter();
    bytes
        .map(|byte| match byte {
            b'/' | b'-' | b'.' | b'_' | b'~' => char::from(*byte).to_string(),
            byte if byte.is_ascii_alphanumeric() => char::from(*byte).to_string(),
            byte => format!("%{byte:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_with_the_same_name_both_come_back() {
        let folder =
            std::env::temp_dir().join(format!("seized-desktop-trash-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let (trash, path) = (folder.join("Trash"), folder.join("a b.png"));
        fs::write(&path, "one").unwrap();
        let one = put_in(&trash, &path).unwrap();
        fs::write(&path, "two").unwrap();
        let two = put_in(&trash, &path).unwrap();
        assert!(!path.exists());
        let info = fs::read_to_string(trash.join("info/a b.png.trashinfo")).unwrap();
        assert!(info.contains("a%20b.png\n"), "{info}");

        two.restore().unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "two");
        // Never over a file that is there.
        assert!(one.restore().is_err());
        fs::remove_file(&path).unwrap();
        one.restore().unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "one");
        assert_eq!(fs::read_dir(trash.join("info")).unwrap().count(), 0);
        fs::remove_dir_all(folder).unwrap();
    }
}
