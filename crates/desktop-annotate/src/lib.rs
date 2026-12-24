//! Draws on screenshots.
//!
//! A [`Drawing`] is a list of [`Shape`]s and a crop, on top of an untouched
//! [`Frame`](desktop_core::Frame). Both the editor window and [`render`] draw
//! the [`Layer`]s that [`layers()`] gives, so what the user sees is what
//! ends up in the file.

mod backdrop;
mod drawing;
mod figure;
mod geometry;
mod layers;
mod lines;
mod render;
mod shape;
mod text;

pub use backdrop::Backdrop;
pub use drawing::{Drawing, History};
pub use figure::{Figure, Paint, Segment};
pub use geometry::{Bounds, Point};
pub use layers::{Layer, layers};
pub use lines::text_lines;
pub use render::{RenderError, render};
pub use shape::{Dash, Shape, ShapeKind, Style, lens};
pub use text::{can_write, width as text_width};

/// Red, green and blue, with how opaque it is, from 0 to 255.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgba(pub u8, pub u8, pub u8, pub u8);
