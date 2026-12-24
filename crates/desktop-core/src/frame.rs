//! Captured pixels.

use crate::geometry::{Area, Rect, Size, Transform};

const CHANNELS: usize = 4;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum FrameError {
    #[error("a {width}x{height} frame needs {expected} bytes, got {actual}")]
    WrongLength {
        width: u32,
        height: u32,
        expected: usize,
        actual: usize,
    },
    #[error("the frame is too large for this machine's memory")]
    TooLarge,
    #[error("the selected area has no pixels")]
    Empty,
}

/// An upright image: 8-bit RGBA, rows top to bottom, no padding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    size: Size,
    pixels: Vec<u8>,
}

impl Frame {
    pub fn from_rgba(size: Size, pixels: Vec<u8>) -> Result<Self, FrameError> {
        let expected = byte_len(size)?;
        if pixels.len() != expected {
            return Err(FrameError::WrongLength {
                width: size.width,
                height: size.height,
                expected,
                actual: pixels.len(),
            });
        }
        Ok(Self { size, pixels })
    }

    pub fn size(&self) -> Size {
        self.size
    }

    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    pub fn pixel(&self, x: u32, y: u32) -> Option<[u8; CHANNELS]> {
        if x >= self.size.width || y >= self.size.height {
            return None;
        }
        let start = (y as usize * self.size.width as usize + x as usize) * CHANNELS;
        self.pixels.get(start..start + CHANNELS)?.try_into().ok()
    }

    /// Copies one part out. The part is cut off where it leaves the frame, and
    /// nothing outside it ends up in the result.
    pub fn crop(&self, area: Area) -> Result<Self, FrameError> {
        let left = area.x.min(self.size.width);
        let top = area.y.min(self.size.height);
        let size = Size::new(
            area.width.min(self.size.width - left),
            area.height.min(self.size.height - top),
        );
        if size.width == 0 || size.height == 0 {
            return Err(FrameError::Empty);
        }
        let stride = self.size.width as usize * CHANNELS;
        let mut pixels = Vec::with_capacity(byte_len(size)?);
        for y in top..top + size.height {
            let start = y as usize * stride + left as usize * CHANNELS;
            pixels.extend_from_slice(&self.pixels[start..start + size.width as usize * CHANNELS]);
        }
        Self::from_rgba(size, pixels)
    }

    /// Turns a raw monitor buffer into the picture the user sees.
    pub fn upright(self, transform: Transform) -> Result<Self, FrameError> {
        if transform == Transform::Normal {
            return Ok(self);
        }
        let size = if transform.swaps_axes() {
            Size::new(self.size.height, self.size.width)
        } else {
            self.size
        };
        Self::from_fn(size, |x, y| {
            let (x, y) = transform.source_of(x, y, self.size);
            self.pixel(x, y)
        })
    }

    /// Joins several monitors into one picture, laid out as on the desk.
    ///
    /// Monitors with a lower scale are enlarged to the highest scale, so no
    /// captured detail is lost. Gaps between monitors stay transparent.
    pub fn compose(parts: &[(Rect, Self)]) -> Result<Option<Self>, FrameError> {
        let Some(bounds) = parts
            .iter()
            .map(|(rect, _)| *rect)
            .reduce(|all, rect| all.union(&rect))
        else {
            return Ok(None);
        };
        let scale = parts
            .iter()
            .filter(|(rect, _)| rect.width > 0)
            .map(|(rect, frame)| f64::from(frame.size.width) / f64::from(rect.width))
            .fold(1.0, f64::max);
        let to_pixels = |logical: u32| (f64::from(logical) * scale).round() as u32;

        let size = Size::new(to_pixels(bounds.width), to_pixels(bounds.height));
        let mut canvas = vec![0; byte_len(size)?];
        for (rect, frame) in parts {
            let left = to_pixels(rect.x.abs_diff(bounds.x));
            let top = to_pixels(rect.y.abs_diff(bounds.y));
            let width = to_pixels(rect.width).min(size.width.saturating_sub(left));
            let height = to_pixels(rect.height).min(size.height.saturating_sub(top));
            for y in 0..height {
                let source_y = rescale(y, height, frame.size.height);
                let row = ((top + y) as usize * size.width as usize + left as usize) * CHANNELS;
                let target = &mut canvas[row..row + width as usize * CHANNELS];
                for (x, pixel) in (0..width).zip(target.as_chunks_mut::<CHANNELS>().0) {
                    let source_x = rescale(x, width, frame.size.width);
                    if let Some(source) = frame.pixel(source_x, source_y) {
                        *pixel = source;
                    }
                }
            }
        }
        Self::from_rgba(size, canvas).map(Some)
    }

    fn from_fn(
        size: Size,
        pixel: impl Fn(u32, u32) -> Option<[u8; CHANNELS]>,
    ) -> Result<Self, FrameError> {
        let mut pixels = Vec::with_capacity(byte_len(size)?);
        for y in 0..size.height {
            for x in 0..size.width {
                pixels.extend_from_slice(&pixel(x, y).unwrap_or_default());
            }
        }
        Self::from_rgba(size, pixels)
    }
}

fn byte_len(size: Size) -> Result<usize, FrameError> {
    (size.width as usize)
        .checked_mul(size.height as usize)
        .and_then(|pixels| pixels.checked_mul(CHANNELS))
        .ok_or(FrameError::TooLarge)
}

fn rescale(position: u32, from: u32, to: u32) -> u32 {
    (u64::from(position) * u64::from(to) / u64::from(from.max(1))) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A frame whose red channel numbers its pixels, one digit per pixel.
    fn numbered(width: u32, height: u32, values: &[u8]) -> Frame {
        let pixels = values.iter().flat_map(|&v| [v, 0, 0, 255]).collect();
        Frame::from_rgba(Size::new(width, height), pixels).unwrap()
    }

    fn reds(frame: &Frame) -> Vec<u8> {
        frame.pixels().iter().step_by(CHANNELS).copied().collect()
    }

    #[test]
    fn rejects_a_buffer_of_the_wrong_length() {
        let result = Frame::from_rgba(Size::new(2, 2), vec![0; 15]);
        assert!(matches!(result, Err(FrameError::WrongLength { .. })));
    }

    #[test]
    fn crop_copies_exactly_the_area() {
        let frame = numbered(3, 3, &[1, 2, 3, 4, 5, 6, 7, 8, 9]);
        let area = |x, y, width, height| Area {
            x,
            y,
            width,
            height,
        };
        let middle = frame.crop(area(1, 1, 2, 1)).unwrap();
        assert_eq!(
            (middle.size(), reds(&middle)),
            (Size::new(2, 1), vec![5, 6])
        );

        let cut_off = frame.crop(area(2, 1, 9, 9)).unwrap();
        assert_eq!(reds(&cut_off), [6, 9]);
        assert_eq!(frame.crop(area(3, 0, 1, 1)), Err(FrameError::Empty));
    }

    #[test]
    fn upright_swaps_the_sides_of_a_turned_monitor() {
        // 1 2 3
        // 4 5 6
        let buffer = numbered(3, 2, &[1, 2, 3, 4, 5, 6]);
        let turned = buffer.clone().upright(Transform::Rotated90).unwrap();
        assert_eq!(turned.size(), Size::new(2, 3));
        assert_eq!(reds(&turned), [4, 1, 5, 2, 6, 3]);

        let back = buffer.clone().upright(Transform::Rotated270).unwrap();
        assert_eq!(reds(&back), [3, 6, 2, 5, 1, 4]);

        let flipped = buffer.upright(Transform::Flipped).unwrap();
        assert_eq!(reds(&flipped), [3, 2, 1, 6, 5, 4]);
    }

    #[test]
    fn opposite_turns_cancel_out() {
        let frame = numbered(3, 2, &[1, 2, 3, 4, 5, 6]);
        let round_trip = frame
            .clone()
            .upright(Transform::Rotated90)
            .and_then(|f| f.upright(Transform::Rotated270))
            .unwrap();
        assert_eq!(round_trip, frame);
    }

    #[test]
    fn compose_enlarges_the_low_dpi_monitor_and_keeps_gaps_transparent() {
        // A 2x monitor of 1x2 logical pixels beside a 1x monitor of 1x1.
        let sharp = numbered(2, 4, &[1, 2, 3, 4, 5, 6, 7, 8]);
        let coarse = numbered(1, 1, &[9]);
        let joined = Frame::compose(&[
            (Rect::new(0, 0, 1, 2), sharp),
            (Rect::new(-1, 0, 1, 1), coarse),
        ])
        .unwrap()
        .unwrap();
        assert_eq!(joined.size(), Size::new(4, 4));
        assert_eq!(
            reds(&joined),
            [9, 9, 1, 2, 9, 9, 3, 4, 0, 0, 5, 6, 0, 0, 7, 8]
        );
        assert_eq!(joined.pixel(0, 3), Some([0, 0, 0, 0]));
    }

    #[test]
    fn composing_nothing_gives_nothing() {
        assert_eq!(Frame::compose(&[]), Ok(None));
    }
}
