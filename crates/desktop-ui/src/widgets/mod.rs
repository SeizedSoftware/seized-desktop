//! Drawings shared by Seized Desktop's windows.

pub mod back;
mod choice;
pub mod draw;
pub mod motion;
pub mod panel;
mod recorder;
mod redraws;
pub mod solid;

pub use choice::Choice;
pub use recorder::{HEIGHT as RECORDER_HEIGHT, Pressed, Recording, pressed, recorder};
pub use redraws::Redraws;
