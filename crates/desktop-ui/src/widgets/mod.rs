//! Drawings shared by Seized Desktop's windows.

pub mod back;
mod brackets;
mod choice;
pub mod draw;
pub mod motion;
pub mod panel;
mod recorder;
mod redraws;
mod scope;
pub mod solid;

pub use brackets::Brackets;
pub use choice::Choice;
pub use recorder::{HEIGHT as RECORDER_HEIGHT, Pressed, Recording, pressed, recorder};
pub use redraws::Redraws;
pub use scope::Scope;
