use std::path::{Path, PathBuf};

use desktop_core::{Config, Frame, ScreenshotConfig};
use desktop_ui::Finish;

use crate::{
    cli::Destination,
    error::Error,
    output::{clipboard, file, png},
};

/// Where a picture will go. Decided before capturing, so a mistake in the
/// settings does not cost the user their screenshot.
pub struct Delivery {
    path: Option<PathBuf>,
    copy: bool,
    pub edit: bool,
    /// The user named a file, so it is written whatever they choose.
    named: bool,
    /// The picture this one was made from. The result is saved next to it.
    original: Option<PathBuf>,
}

impl Delivery {
    pub fn plan(destination: Destination) -> Result<Self, Error> {
        let settings = Config::load()?.screenshot;
        let copy = settings.copy && !destination.no_copy;
        let named = destination.file.is_some();
        let path = match destination.file {
            Some(path) => Some(path),
            None if settings.save => Some(default_path(&settings)?),
            None => None,
        };
        if path.is_none() && !copy {
            return Err(Error::NowhereToGo);
        }
        Ok(Self {
            path,
            copy,
            edit: settings.edit,
            named,
            original: None,
        })
    }

    /// For a picture that goes nowhere until the user has edited it.
    pub fn after_editing(original: Option<PathBuf>) -> Self {
        Self {
            path: None,
            copy: false,
            edit: true,
            named: false,
            original,
        }
    }

    /// Does what the user chose on screen, whatever the settings say.
    pub fn follow(&mut self, finish: Finish) -> Result<(), Error> {
        self.copy = matches!(finish, Finish::Copy | Finish::Both);
        if matches!(finish, Finish::Save | Finish::Both) {
            if self.path.is_none() {
                self.path = Some(match &self.original {
                    Some(original) => edited_path(original),
                    None => default_path(&Config::load()?.screenshot)?,
                });
            }
        } else if !self.named {
            self.path = None;
        }
        Ok(())
    }

    pub fn deliver(self, frame: &Frame) -> Result<(), Error> {
        let image = png::encode(frame)?;
        // Save first: if the clipboard fails, the picture is still there.
        if let Some(path) = self.path {
            file::save(&path, &image)?;
            println!("{}", path.display());
        }
        if self.copy {
            clipboard::copy_png(&image)?;
        }
        Ok(())
    }
}

/// A new file in the screenshots folder.
fn default_path(settings: &ScreenshotConfig) -> Result<PathBuf, Error> {
    let directory = settings.resolved_directory().ok_or(Error::NoDirectory)?;
    Ok(file::unused_path(&directory, "Screenshot", "png"))
}

/// A new file next to the original, which stays as it is.
fn edited_path(original: &Path) -> PathBuf {
    let name = original.file_stem().unwrap_or_default().to_string_lossy();
    let folder = original.parent().unwrap_or(Path::new(""));
    file::first_unused(folder, &format!("{name} edited"), "png")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_edited_picture_is_saved_next_to_the_original() {
        let path = |original| edited_path(Path::new(original));
        assert_eq!(path("/no/cat.v2.jpg"), Path::new("/no/cat.v2 edited.png"));
        assert_eq!(path("cat.png"), Path::new("cat edited.png"));
    }
}
