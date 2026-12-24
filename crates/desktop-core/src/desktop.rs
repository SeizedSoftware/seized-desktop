//! What Seized Desktop knows about the connected monitors.

use crate::geometry::{Rect, Size};

/// One connected monitor.
#[derive(Debug, Clone, PartialEq)]
pub struct Monitor {
    /// The connector, such as `eDP-1`. Unique, and what `--output` takes.
    pub name: String,
    /// Where the monitor sits on the desktop, in logical pixels.
    pub area: Rect,
    /// The resolution in physical pixels, as the user sees it.
    pub resolution: Size,
}

impl Monitor {
    /// Physical pixels per logical pixel. Fractional on fractional scaling.
    pub fn scale(&self) -> f64 {
        f64::from(self.resolution.width) / f64::from(self.area.width.max(1))
    }
}
