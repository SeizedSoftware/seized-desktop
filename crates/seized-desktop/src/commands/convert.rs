use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
};

use desktop_core::{Config, Frame, Size, files::FileKind};
use desktop_ui::convert::{self, Options, Preview, Source};

use crate::{
    convert as pictures, disk,
    error::Error,
    output::{clipboard, file},
};

/// Converts pictures. The new files come beside the old ones, which stay.
pub fn run(files: Vec<PathBuf>) -> Result<(), Error> {
    let folder = Config::load()?.screenshot.resolved_directory();
    let title = "Choose pictures to convert";
    let files = disk::choose(files, title, FileKind::Picture, true, folder)?;
    if files.is_empty() {
        return Ok(());
    }
    let pile = Arc::new(Pile {
        files,
        written: Mutex::default(),
    });
    convert::open(pile.clone())?;
    let mut written = pile.written.lock().unwrap_or_else(PoisonError::into_inner);
    if written.is_empty() {
        return Ok(());
    }
    written.sort();
    for (_, path) in written.iter() {
        println!("{}", path.display());
    }
    let paths: Vec<_> = written.iter().map(|(_, path)| path).collect();
    clipboard::copy_files(&paths)
}

struct Pile {
    files: Vec<PathBuf>,
    written: Mutex<Vec<(usize, PathBuf)>>,
}

impl Source for Pile {
    fn names(&self) -> Vec<String> {
        let name = |path: &PathBuf| {
            let name = path.file_name().unwrap_or_default();
            name.to_string_lossy().into_owned()
        };
        self.files.iter().map(name).collect()
    }

    fn look(&self, index: usize) -> Option<Preview> {
        let path = self.files.get(index)?;
        let photo = pictures::open(path).ok()?;
        let (width, height) = photo.size();
        let small = photo.small(160);
        let size = Size::new(small.width(), small.height());
        Some(Preview {
            picture: Frame::from_rgba(size, small.into_raw()).ok(),
            width,
            height,
            bytes: fs::metadata(path).ok()?.len(),
        })
    }

    fn convert(&self, index: usize, options: Options) -> Result<u64, String> {
        let path = self.files.get(index).ok_or("It is gone")?;
        let photo = pictures::open(path).map_err(|error| error.to_string())?;
        let converted = photo.convert(options).map_err(|error| error.to_string())?;
        let (content, extension) = converted;
        let stem = path.file_stem().unwrap_or_default().to_string_lossy();
        let folder = path.parent().unwrap_or(Path::new("."));
        // Held meanwhile, so that two pictures never take the same name.
        let mut written = self.written.lock().unwrap_or_else(PoisonError::into_inner);
        let to = file::first_unused(folder, &stem, extension);
        file::save(&to, &content).map_err(|error| error.to_string())?;
        written.push((index, to));
        Ok(content.len() as u64)
    }
}
