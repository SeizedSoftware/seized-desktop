use desktop_core::{Area, Size};

/// A position on the screenshot, in its own pixels.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

impl Point {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    pub fn distance(self, other: Self) -> f32 {
        (self.x - other.x).hypot(self.y - other.y)
    }

    pub(crate) fn middle(self, other: Self) -> Self {
        self.between(other, 0.5)
    }

    /// The point at `part` of the way to `other`.
    pub(crate) fn between(self, other: Self, part: f32) -> Self {
        Self::new(
            self.x + (other.x - self.x) * part,
            self.y + (other.y - self.y) * part,
        )
    }

    pub(crate) fn moved(self, across: f32, down: f32) -> Self {
        Self::new(self.x + across, self.y + down)
    }

    /// The point at `length` from here in the direction `angle`.
    pub(crate) fn toward(self, angle: f32, length: f32) -> Self {
        Self::new(self.x + angle.cos() * length, self.y + angle.sin() * length)
    }
}

/// The box between two corners, whichever way it was dragged.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bounds {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Bounds {
    pub fn between(a: Point, b: Point) -> Self {
        Self {
            left: a.x.min(b.x),
            top: a.y.min(b.y),
            right: a.x.max(b.x),
            bottom: a.y.max(b.y),
        }
    }

    pub fn contains(&self, point: Point) -> bool {
        (self.left..=self.right).contains(&point.x) && (self.top..=self.bottom).contains(&point.y)
    }

    /// The smallest box around both.
    pub(crate) fn with(self, other: Self) -> Self {
        Self {
            left: self.left.min(other.left),
            top: self.top.min(other.top),
            right: self.right.max(other.right),
            bottom: self.bottom.max(other.bottom),
        }
    }

    /// The same box, this much larger on every side.
    pub(crate) fn grown(self, by: f32) -> Self {
        Self {
            left: self.left - by,
            top: self.top - by,
            right: self.right + by,
            bottom: self.bottom + by,
        }
    }

    /// Every pixel the box touches, even partly. `None` when that is nothing.
    pub fn pixels(&self, limit: Size) -> Option<Area> {
        let clamp = |value: f32, limit: u32| value.clamp(0.0, limit as f32);
        let x = clamp(self.left.floor(), limit.width) as u32;
        let y = clamp(self.top.floor(), limit.height) as u32;
        let width = clamp(self.right.ceil(), limit.width) as u32 - x;
        let height = clamp(self.bottom.ceil(), limit.height) as u32 - y;
        (width > 0 && height > 0).then_some(Area {
            x,
            y,
            width,
            height,
        })
    }
}
