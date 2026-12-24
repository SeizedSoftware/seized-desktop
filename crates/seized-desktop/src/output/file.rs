use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

use jiff::Zoned;

use crate::error::Error;

/// A name for a new file, from the local time, that is not taken yet.
pub fn unused_path(directory: &Path, kind: &str, extension: &str) -> PathBuf {
    let time = Zoned::now().strftime("%Y-%m-%d %H.%M.%S");
    first_unused(directory, &format!("{kind} {time}"), extension)
}

/// `stem`, with a number when that is taken.
pub fn first_unused(directory: &Path, stem: &str, extension: &str) -> PathBuf {
    std::iter::once(format!("{stem}.{extension}"))
        .chain((2..).map(|number| format!("{stem} ({number}).{extension}")))
        .map(|name| directory.join(name))
        .find(|path| !path.exists())
        .unwrap_or_else(|| directory.join(stem))
}

pub fn save(path: &Path, image: &[u8]) -> Result<(), Error> {
    write(path, image).map_err(|source| Error::Save {
        path: path.to_path_buf(),
        source,
    })
}

/// Makes the folder a file will be in.
pub fn make_directory(path: &Path) -> Result<(), Error> {
    path.parent()
        .map_or(Ok(()), fs::create_dir_all)
        .map_err(|source| Error::Save {
            path: path.to_path_buf(),
            source,
        })
}

fn write(path: &Path, image: &[u8]) -> std::io::Result<()> {
    if let Some(directory) = path.parent() {
        fs::create_dir_all(directory)?;
    }
    fs::File::create(path)?.write_all(image)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_screenshot_in_the_same_second_gets_its_own_name() {
        let directory = std::env::temp_dir().join(format!("seized-desktop-{}", std::process::id()));
        let first = first_unused(&directory, "shot", "png");
        assert_eq!(first, directory.join("shot.png"));
        save(&first, b"one").unwrap();
        assert_eq!(
            first_unused(&directory, "shot", "png"),
            directory.join("shot (2).png")
        );
        fs::remove_dir_all(directory).unwrap();
    }
}
