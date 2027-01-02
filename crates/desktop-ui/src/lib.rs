//! Everything Seized Desktop draws.
//!
//! Windows report what the user chose and leave acting on it to the caller, so
//! this crate never captures, saves or copies anything itself.

pub mod catalogue;
pub mod convert;
mod covers;
pub mod desktop;
pub mod editor;
pub mod emoji;
pub mod eyedropper;
pub mod history;
mod icons;
pub mod laser;
pub mod lock;
pub mod menu;
pub mod monitor;
pub mod notes;
pub mod picker;
pub mod pinned;
pub mod recording;
pub mod region;
pub mod ruler;
pub mod send;
pub mod settings;
pub mod shell;
pub mod space;
mod theme;
pub mod timer;
pub mod toast;
pub mod video;
pub mod welcome;
mod widgets;
pub mod window;
pub mod windows;

/// How the user wants to keep a screenshot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Finish {
    /// Only to the clipboard.
    Copy,
    /// Only to a file.
    Save,
    Both,
    /// On the screen, on top of the other windows.
    Pin,
}

/// The way back to the menu, for the windows the menu opens.
pub mod back {
    pub use crate::widgets::back::{ask, offer, take, when_asked};
}
