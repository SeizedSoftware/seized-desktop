//! Types every part of Seized Desktop shares.
//!
//! This crate knows nothing about Wayland or the user interface, so everything
//! in it can be tested without a desktop session.

pub mod calc;
pub mod catalogue;
pub mod clip;
pub mod config;
pub mod desk;
pub mod desktop;
pub mod emoji;
pub mod files;
pub mod frame;
pub mod geometry;
pub mod hotkey;
pub mod meter;
pub mod mine;
pub mod note;
pub mod private;
pub mod search;
pub mod send;
pub mod settings;
pub mod shell;
pub mod space;
pub mod timer;
pub mod tools;

pub use config::{Config, ConfigError, ScreenshotConfig, Sound};
pub use frame::{Frame, FrameError};
pub use geometry::{Area, Rect, Size, Transform};
pub use hotkey::{Hotkey, Target};
pub use shell::ShellConfig;
pub use tools::{Module, Tool, ToolId};
