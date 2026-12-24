//! Looks for private details in a screenshot, for the editor.

use desktop_core::{Area, Config, Frame, private};

use crate::{error::Error, ocr};

/// Space around a word, so nothing of its letters shows.
const MARGIN: u32 = 3;

/// Where the details are, or what to tell the user.
pub fn find(frame: &Frame) -> Result<Vec<Area>, String> {
    places(frame).map_err(|error| error.to_string())
}

fn places(frame: &Frame) -> Result<Vec<Area>, Error> {
    let languages = ocr::languages(&Config::load()?.text.languages)?;
    let words = ocr::words(frame, &languages)?;
    let size = frame.size();
    let mut areas: Vec<Area> = Vec::new();
    for area in private::find(&words) {
        let (x, y) = (area.x.saturating_sub(MARGIN), area.y.saturating_sub(MARGIN));
        let area = Area {
            x,
            y,
            width: (area.x + area.width + MARGIN).min(size.width) - x,
            height: (area.y + area.height + MARGIN).min(size.height) - y,
        };
        // The text is read twice, so most details are found twice.
        match areas.iter_mut().find(|other| overlaps(other, &area)) {
            Some(other) => *other = around(*other, area),
            None => areas.push(area),
        }
    }
    Ok(areas)
}

fn overlaps(a: &Area, b: &Area) -> bool {
    a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height
}

fn around(a: Area, b: Area) -> Area {
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    Area {
        x,
        y,
        width: (a.x + a.width).max(b.x + b.width) - x,
        height: (a.y + a.height).max(b.y + b.height) - y,
    }
}
