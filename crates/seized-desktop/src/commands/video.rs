use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use desktop_core::{Area, Config, Frame, files::FileKind};
use desktop_record::{
    Control,
    video::{Cut, Export, Video},
};
use desktop_ui::{
    toast::{self, Notice},
    video::{self, Crop, Format, Plan, Source},
};

use crate::{
    disk,
    error::Error,
    output::{clipboard, file},
    single::Lock,
};

/// What chats accept without paying.
const SMALL: u64 = 10_000_000;

/// Opens the video editor. The original is never changed.
pub fn run(video: Option<PathBuf>, overlay: Option<Lock>) -> Result<(), Error> {
    let folder = Config::load()?.recording.resolved_directory();
    let title = "Choose a video to edit";
    let given = video.into_iter().collect();
    let chosen = disk::choose(given, title, FileKind::Video, false, folder)?;
    let Some(path) = chosen.into_iter().next() else {
        return Ok(());
    };
    let film = Arc::new(Film {
        video: Video::open(&path)?,
        path,
        written: Mutex::new(None),
    });
    if !video::open(film.clone())? {
        return Ok(());
    }
    drop(overlay);
    let written = film.written.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(path) = written.as_deref() else {
        return Ok(());
    };
    println!("{}", path.display());
    clipboard::copy_file(path)?;
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    Ok(toast::say(Notice::new("Saved and copied", &name))?)
}

struct Film {
    video: Video,
    path: PathBuf,
    /// The new file.
    written: Mutex<Option<PathBuf>>,
}

impl Source for Film {
    fn name(&self) -> String {
        let name = self.path.file_name().unwrap_or_default();
        name.to_string_lossy().into_owned()
    }

    fn size(&self) -> (u32, u32) {
        (self.video.size.width, self.video.size.height)
    }

    fn length(&self) -> Duration {
        self.video.length
    }

    fn previews(&self, count: u32, side: u32, each: &mut dyn FnMut(Frame) -> bool) {
        // Without pictures the times still show what is kept.
        let _ = self.video.previews(count, side, each);
    }

    fn export(&self, plan: &Plan, progress: &dyn Fn(f32) -> bool) -> Result<(), String> {
        let export = match plan.format {
            Format::Same => Export::Same,
            Format::Small => Export::Small(SMALL),
            Format::Gif => Export::Gif,
        };
        let stem = self.path.file_stem().unwrap_or_default().to_string_lossy();
        let stem = format!("{stem} edited");
        let folder = self.path.parent().unwrap_or(Path::new("."));
        let to = file::first_unused(folder, &stem, export.extension());
        let control = Control::default();
        let cut = Cut {
            parts: plan.parts.clone(),
            crop: plan.crop.map(|crop| pixels(crop, self.size())),
            mute: plan.mute,
        };
        let result = self.video.export(&to, &cut, export, &control, |part| {
            if !progress(part) {
                control.stop();
            }
        });
        result.map_err(|error| error.to_string())?;
        if control.is_stopped() {
            return Err("stopped".to_owned());
        }
        *self.written.lock().unwrap_or_else(PoisonError::into_inner) = Some(to);
        Ok(())
    }
}

/// A crop in pixels of the video, from one in parts of it.
fn pixels(crop: Crop, (width, height): (u32, u32)) -> Area {
    let (width, height) = (width as f32, height as f32);
    let x = (crop.left * width).round() as u32;
    let y = (crop.top * height).round() as u32;
    Area {
        x,
        y,
        width: ((crop.right * width).round() as u32).saturating_sub(x),
        height: ((crop.bottom * height).round() as u32).saturating_sub(y),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crop_becomes_pixels() {
        let crop = Crop {
            left: 0.25,
            top: 0.5,
            right: 0.75,
            bottom: 1.0,
        };
        let area = pixels(crop, (1920, 1080));
        assert_eq!(
            (area.x, area.y, area.width, area.height),
            (480, 540, 960, 540)
        );
    }
}
