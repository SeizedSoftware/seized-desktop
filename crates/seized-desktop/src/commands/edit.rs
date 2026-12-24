use std::path::PathBuf;

use desktop_annotate::{Backdrop, Drawing};
use desktop_capture::Capturer;
use desktop_core::{Config, Frame, desktop::Monitor};
use desktop_ui::{Finish, editor, pinned};

use super::delivery::Delivery;
use crate::{
    error::Error,
    input::{self, Picture},
    private,
    single::Lock,
};

const HELPERS: editor::Helpers = editor::Helpers {
    find_private: private::find,
    copied_picture: || {
        let picture = input::from_clipboard().map_err(|error| error.to_string())?;
        Ok(picture.frame)
    },
};

/// Opens the editor, and remembers the background that was chosen.
pub fn draw_on(
    frame: &Frame,
    monitor: Option<&Monitor>,
) -> Result<Option<(Drawing, Finish)>, Error> {
    let mut config = Config::load()?;
    let favorite = config.screenshot.background.as_deref();
    let favorite = favorite.and_then(Backdrop::from_name);
    let result = editor::edit(frame, monitor, favorite, HELPERS)?;
    if let Some((drawing, _)) = &result
        && drawing.backdrop.is_some()
        && drawing.backdrop != favorite
    {
        config.screenshot.background = drawing.backdrop.map(|one| one.name().to_owned());
        // Not worth losing the screenshot for.
        let _ = config.save();
    }
    Ok(result)
}

/// Opens a picture in the editor: the file, or what is on the clipboard.
pub fn run(file: Option<PathBuf>, overlay: Option<Lock>) -> Result<(), Error> {
    let Picture { frame, file } = match file {
        Some(file) => input::open(file)?,
        None => input::from_clipboard()?,
    };
    let Some((drawing, finish)) = draw_on(&frame, None)? else {
        return Ok(());
    };
    let frame = desktop_annotate::render(&frame, &drawing)?;
    if finish != Finish::Pin {
        let mut delivery = Delivery::after_editing(file);
        delivery.follow(finish)?;
        return delivery.deliver(&frame);
    }
    pin(&frame, overlay)
}

/// Keeps the picture on top of the other windows.
pub fn pin(frame: &Frame, overlay: Option<Lock>) -> Result<(), Error> {
    // Or a pinned picture would keep the menu from opening.
    drop(overlay);
    let monitors = Capturer::connect()?.monitors();
    if let Some(monitor) = monitors.first() {
        pinned::show(frame, monitor, None)?;
    }
    Ok(())
}
