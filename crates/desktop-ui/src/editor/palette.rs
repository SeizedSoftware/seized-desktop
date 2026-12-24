//! What the user can draw with.

use desktop_annotate::{Dash, Point, Rgba, ShapeKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Select,
    Arrow,
    Box,
    Pen,
    Line,
    Text,
    Highlight,
    Number,
    Oval,
    Redact,
    Crop,
    MarkText,
    Spotlight,
    Magnify,
}

impl Tool {
    /// The number keys in order, most used first, so those are under the left
    /// hand. The letters are there too.
    pub const ALL: [Self; 14] = [
        Self::Select,
        Self::Arrow,
        Self::Box,
        Self::Pen,
        Self::Line,
        Self::Text,
        Self::Highlight,
        Self::Number,
        Self::Oval,
        Self::Redact,
        Self::Crop,
        Self::MarkText,
        Self::Spotlight,
        Self::Magnify,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::Select => "V",
            Self::Arrow => "1",
            Self::Box => "2",
            Self::Pen => "3",
            Self::Line => "4",
            Self::Text => "5",
            Self::Highlight => "6",
            Self::Number => "7",
            Self::Oval => "8",
            Self::Redact => "9",
            Self::Crop => "0",
            Self::MarkText => "T",
            Self::Spotlight => "F",
            Self::Magnify => "G",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|tool| tool.key().eq_ignore_ascii_case(key))
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Select => "Select",
            Self::Arrow => "Arrow",
            Self::Box => "Box",
            Self::Pen => "Pen",
            Self::Line => "Line",
            Self::Text => "Text",
            Self::Highlight => "Marker",
            Self::Number => "Number",
            Self::Oval => "Oval",
            Self::Redact => "Redact",
            Self::Crop => "Crop",
            Self::MarkText => "Mark",
            Self::Spotlight => "Spot",
            Self::Magnify => "Zoom",
        }
    }

    /// Whether it lays a color over something, as a highlighter does.
    pub fn is_marker(self) -> bool {
        matches!(self, Self::Highlight | Self::MarkText)
    }

    /// The shape a drag starts. `None` for text, which is typed, and for
    /// selecting and cropping, which draw nothing.
    pub fn shape(self, at: Point, next_number: u32) -> Option<ShapeKind> {
        Some(match self {
            Self::Arrow => ShapeKind::Arrow(at, at),
            Self::Box => ShapeKind::Box(at, at),
            Self::Pen => ShapeKind::Pen(vec![at]),
            Self::Line => ShapeKind::Line(at, at),
            Self::Highlight => ShapeKind::Highlight(vec![at]),
            Self::Number => ShapeKind::Number(at, next_number),
            Self::Oval => ShapeKind::Oval(at, at),
            Self::Redact => ShapeKind::Redact(at, at),
            Self::MarkText => ShapeKind::Mark(at, at, Vec::new()),
            Self::Spotlight => ShapeKind::Spotlight(at, at),
            Self::Magnify => ShapeKind::Magnify {
                from: at,
                to: at,
                lens: (at, at),
            },
            Self::Select | Self::Text | Self::Crop => return None,
        })
    }
}

/// Chosen to stand out on light and dark screenshots alike.
pub const COLORS: [Rgba; 8] = [
    Rgba(0xff, 0x3b, 0x41, 0xff),
    Rgba(0xff, 0xb0, 0x20, 0xff),
    Rgba(0xff, 0xe6, 0x00, 0xff),
    Rgba(0x2f, 0xbf, 0x71, 0xff),
    Rgba(0x2d, 0x8c, 0xff, 0xff),
    Rgba(0xb0, 0x5c, 0xff, 0xff),
    Rgba(0xff, 0xff, 0xff, 0xff),
    Rgba(0x10, 0x10, 0x10, 0xff),
];

/// Line thicknesses, in logical pixels.
pub const WIDTHS: [f32; 3] = [2.0, 4.0, 8.0];

/// The yellow of a highlighter.
pub const MARKER: usize = 2;

pub const DASHES: [Dash; 3] = [Dash::Solid, Dash::Dashed, Dash::Dotted];
