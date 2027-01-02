//! Reads pixels from the screen.
//!
//! This is the boundary around the platform: callers get [`Monitor`]s and
//! upright RGBA [`Frame`]s, and never see a Wayland type. See
//! `docs/adr/0001-direct-wayland-capture.md` for why it talks to the
//! compositor directly.

mod error;
mod wayland;

pub use error::CaptureError;
use std::time::Instant;
pub use wayland::Window;

/// Where the pointer is, in the physical pixels of a monitor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pointer {
    /// The cursor's hotspot. It may lie outside the monitor's pixels.
    At { monitor: String, x: i32, y: i32 },
    /// The cursor left this monitor.
    Left { monitor: String },
}

/// Follows the pointer on these monitors, by name, without taking it: clicks
/// still reach the windows under it. Ends when the receiver is dropped.
pub fn follow_pointer(
    monitors: &[String],
) -> Result<std::sync::mpsc::Receiver<Pointer>, CaptureError> {
    wayland::pointer::follow(monitors)
}

use desktop_core::Area;
pub use desktop_core::{Frame, desktop::Monitor};

/// A connection to the compositor that can take pictures.
pub struct Capturer {
    session: wayland::Session,
}

impl Capturer {
    pub fn connect() -> Result<Self, CaptureError> {
        wayland::Session::connect().map(|session| Self { session })
    }

    /// The connected monitors, from left to right.
    pub fn monitors(&self) -> Vec<Monitor> {
        self.session.monitors()
    }

    /// Takes one monitor, at its full physical resolution.
    pub fn capture(&mut self, name: &str) -> Result<Frame, CaptureError> {
        self.session.capture(name)
    }

    /// Freezes every monitor: takes its picture and shows that over the monitor
    /// right away, until the result is dropped.
    pub fn freeze(mut self) -> Result<Frozen, CaptureError> {
        let stills = self.session.freeze()?;
        Ok(Frozen {
            stills,
            session: self.session,
        })
    }

    /// Follows one part of a monitor, with or without the pointer.
    pub fn stream(self, name: &str, area: Area, has_pointer: bool) -> Result<Stream, CaptureError> {
        wayland::Stream::start(self.session, name, area, has_pointer).map(Stream)
    }

    /// The open windows.
    pub fn windows(&mut self) -> Result<Vec<Window>, CaptureError> {
        self.session.windows()
    }

    /// Takes one window by its id, as [`Capturer::windows`] gives it.
    pub fn capture_window(&mut self, id: &str) -> Result<Frame, CaptureError> {
        self.session.capture_window(id)
    }

    /// Takes every monitor and joins them as they stand on the desk.
    pub fn capture_all(&mut self) -> Result<Frame, CaptureError> {
        let parts = self
            .monitors()
            .into_iter()
            .map(|monitor| Ok((monitor.area, self.capture(&monitor.name)?)))
            .collect::<Result<Vec<_>, CaptureError>>()?;
        Frame::compose(&parts)?.ok_or(CaptureError::NoMonitors)
    }
}

/// The monitors, held still. They come back to life when this is dropped.
pub struct Frozen {
    stills: Vec<wayland::Still>,
    session: wayland::Session,
}

impl Frozen {
    /// From left to right.
    pub fn monitors(&self) -> Vec<Monitor> {
        self.stills
            .iter()
            .map(|still| still.monitor.clone())
            .collect()
    }

    /// The picture of one monitor, by its position in [`Self::monitors`].
    pub fn frame(&mut self, monitor: usize) -> Result<Frame, CaptureError> {
        self.stills
            .get_mut(monitor)
            .ok_or(CaptureError::NoMonitors)?
            .frame()
    }
}

impl Drop for Frozen {
    fn drop(&mut self) {
        self.stills.clear();
        self.session.flush();
    }
}

/// Pictures of one part of a monitor, one after another.
pub struct Stream(wayland::Stream);

impl Stream {
    /// The next picture, or `None` when nothing changed until then.
    pub fn next(&mut self, until: Instant) -> Result<Option<Frame>, CaptureError> {
        self.0.next(until)
    }
}
