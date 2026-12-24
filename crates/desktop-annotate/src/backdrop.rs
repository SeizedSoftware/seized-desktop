//! A colored background around a finished screenshot, with round corners and a
//! shadow.

use desktop_core::{Frame, FrameError, Size};

use crate::Rgba;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Backdrop {
    Ember,
    Ocean,
    Violet,
    Paper,
    Night,
}

impl Backdrop {
    pub const ALL: [Self; 5] = [
        Self::Ember,
        Self::Ocean,
        Self::Violet,
        Self::Paper,
        Self::Night,
    ];

    /// Also how it is written in the settings.
    pub fn name(self) -> &'static str {
        match self {
            Self::Ember => "ember",
            Self::Ocean => "ocean",
            Self::Violet => "violet",
            Self::Paper => "paper",
            Self::Night => "night",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|one| one.name() == name)
    }

    /// The colors at the top left and at the bottom right.
    pub fn colors(self) -> (Rgba, Rgba) {
        match self {
            Self::Ember => (Rgba(0xff, 0x5a, 0x5f, 255), Rgba(0xff, 0xb0, 0x20, 255)),
            Self::Ocean => (Rgba(0x2d, 0x6c, 0xff, 255), Rgba(0x18, 0xc5, 0xb5, 255)),
            Self::Violet => (Rgba(0x7a, 0x4d, 0xff, 255), Rgba(0xff, 0x5a, 0x9e, 255)),
            Self::Paper => (Rgba(0xf6, 0xf1, 0xe6, 255), Rgba(0xd8, 0xce, 0xba, 255)),
            Self::Night => (Rgba(0x2b, 0x30, 0x3d, 255), Rgba(0x10, 0x12, 0x18, 255)),
        }
    }

    /// How far the background goes on around a picture of this size.
    pub fn margin(size: Size) -> u32 {
        (size.width.max(size.height) / 14).clamp(24, 160)
    }

    /// The radius of the corners of a picture of this size.
    pub fn radius(size: Size) -> f32 {
        (size.width.min(size.height) as f32 / 40.0).clamp(6.0, 20.0)
    }

    pub(crate) fn put_behind(self, picture: &Frame) -> Result<Frame, FrameError> {
        let inner = picture.size();
        let margin = Self::margin(inner);
        let size = Size::new(inner.width + 2 * margin, inner.height + 2 * margin);
        let (from, to) = self.colors();
        let blend = |from: u8, to: u8, part: f32| {
            f32::from(from) + (f32::from(to) - f32::from(from)) * part
        };
        // Along the diagonal, as a stylesheet does it.
        let length = (size.width + size.height) as f32;
        let (radius, blur) = (Self::radius(inner), margin as f32 * 0.7);
        let drop = blur * 0.25;

        let mut pixels = Vec::with_capacity(size.width as usize * size.height as usize * 4);
        for y in 0..size.height {
            for x in 0..size.width {
                let part = (x + y) as f32 / length;
                let mut color = [
                    blend(from.0, to.0, part),
                    blend(from.1, to.1, part),
                    blend(from.2, to.2, part),
                ];
                let place = (
                    x as f32 + 0.5 - margin as f32,
                    y as f32 + 0.5 - margin as f32,
                );
                let cover = (0.5 - outside(place, inner, radius)).clamp(0.0, 1.0);
                if cover < 1.0 {
                    let below = outside((place.0, place.1 - drop), inner, radius);
                    let near = 1.0 - ((below + drop) / (blur + drop)).clamp(0.0, 1.0);
                    let light = 1.0 - 0.45 * near * near;
                    color = color.map(|side| side * light);
                }
                if cover > 0.0
                    && let (Some(x), Some(y)) = (x.checked_sub(margin), y.checked_sub(margin))
                    && let Some([red, green, blue, alpha]) = picture.pixel(x, y)
                {
                    let cover = cover * f32::from(alpha) / 255.0;
                    for (side, over) in color.iter_mut().zip([red, green, blue]) {
                        *side += (f32::from(over) - *side) * cover;
                    }
                }
                pixels.extend(color.map(|side| side.round() as u8));
                pixels.push(255);
            }
        }
        Frame::from_rgba(size, pixels)
    }
}

/// How far a place is outside a box with round corners. Negative inside it.
fn outside((x, y): (f32, f32), size: Size, radius: f32) -> f32 {
    let (wide, high) = (size.width as f32 / 2.0, size.height as f32 / 2.0);
    let across = (x - wide).abs() - wide + radius;
    let down = (y - high).abs() - high + radius;
    across.max(0.0).hypot(down.max(0.0)) + across.max(down).min(0.0) - radius
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_picture_is_whole_in_the_middle_with_round_corners() {
        let size = Size::new(60, 40);
        let white = Frame::from_rgba(size, vec![255; 60 * 40 * 4]).unwrap();
        let framed = Backdrop::Night.put_behind(&white).unwrap();
        let margin = Backdrop::margin(size);
        assert_eq!(framed.size(), Size::new(60 + 2 * margin, 40 + 2 * margin));
        let pixel = |x, y| framed.pixel(margin + x, margin + y).unwrap();
        assert_eq!(pixel(30, 0), [255; 4]);
        assert_eq!(pixel(59, 20), [255; 4]);
        assert!(pixel(0, 0)[0] < 100);
        // The shadow is darker right below the picture than further on.
        let below = framed.pixel(margin + 30, margin + 41).unwrap();
        let far = framed.pixel(margin + 30, 2 * margin + 39).unwrap();
        assert!(below[0] < far[0]);
    }

    #[test]
    fn names_are_read_back() {
        for backdrop in Backdrop::ALL {
            assert_eq!(Backdrop::from_name(backdrop.name()), Some(backdrop));
        }
    }
}
