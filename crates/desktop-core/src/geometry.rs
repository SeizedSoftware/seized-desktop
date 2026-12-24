//! Sizes, rectangles and monitor transforms.

/// A size in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Size {
    pub width: u32,
    pub height: u32,
}

impl Size {
    pub const fn new(width: u32, height: u32) -> Self {
        Self { width, height }
    }
}

/// A rectangle in the compositor's logical coordinates, where monitors sit
/// side by side and may have negative positions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, width: u32, height: u32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn right(&self) -> i32 {
        self.x.saturating_add_unsigned(self.width)
    }

    pub fn bottom(&self) -> i32 {
        self.y.saturating_add_unsigned(self.height)
    }

    /// The smallest rectangle that contains both.
    pub fn union(&self, other: &Self) -> Self {
        let x = self.x.min(other.x);
        let y = self.y.min(other.y);
        Self {
            x,
            y,
            width: self.right().max(other.right()).abs_diff(x),
            height: self.bottom().max(other.bottom()).abs_diff(y),
        }
    }
}

/// Part of a [`Frame`](crate::Frame), in its own physical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Area {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// How a monitor's buffer is turned relative to what the user sees, as defined
/// by `wl_output.transform`: rotate counter-clockwise, after an optional flip
/// around the vertical axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Transform {
    #[default]
    Normal,
    Rotated90,
    Rotated180,
    Rotated270,
    Flipped,
    Flipped90,
    Flipped180,
    Flipped270,
}

impl Transform {
    pub const fn swaps_axes(self) -> bool {
        matches!(
            self,
            Self::Rotated90 | Self::Rotated270 | Self::Flipped90 | Self::Flipped270
        )
    }

    /// Where the upright pixel `(x, y)` is stored in a buffer of size `buffer`.
    pub const fn source_of(self, x: u32, y: u32, buffer: Size) -> (u32, u32) {
        let right = buffer.width.saturating_sub(1);
        let bottom = buffer.height.saturating_sub(1);
        match self {
            Self::Normal => (x, y),
            Self::Rotated90 => (y, bottom.saturating_sub(x)),
            Self::Rotated180 => (right.saturating_sub(x), bottom.saturating_sub(y)),
            Self::Rotated270 => (right.saturating_sub(y), x),
            Self::Flipped => (right.saturating_sub(x), y),
            Self::Flipped90 => (y, x),
            Self::Flipped180 => (x, bottom.saturating_sub(y)),
            Self::Flipped270 => (right.saturating_sub(y), bottom.saturating_sub(x)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn union_spans_monitors_left_of_the_origin() {
        let left = Rect::new(-1920, 100, 1920, 1080);
        let right = Rect::new(0, 0, 2560, 1600);
        assert_eq!(left.union(&right), Rect::new(-1920, 0, 4480, 1600));
    }
}
