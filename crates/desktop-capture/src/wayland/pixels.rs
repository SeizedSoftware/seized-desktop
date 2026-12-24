//! Turns the compositor's pixel formats into RGBA.

use wayland_client::protocol::wl_shm::Format;

/// The 32-bit formats Seized Desktop can read. Wayland names them by value, so on
/// little-endian machines the bytes are stored in reverse order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PixelFormat {
    wayland: Format,
    /// Where red, green and blue are within a pixel's four bytes.
    rgb: [usize; 3],
    has_alpha: bool,
}

impl PixelFormat {
    pub const BYTES: usize = 4;

    /// Best first. Opaque formats win, because a screen has no transparency.
    const SUPPORTED: [Self; 4] = [
        Self::new(Format::Xbgr8888, [0, 1, 2], false),
        Self::new(Format::Xrgb8888, [2, 1, 0], false),
        Self::new(Format::Abgr8888, [0, 1, 2], true),
        Self::new(Format::Argb8888, [2, 1, 0], true),
    ];

    const fn new(wayland: Format, rgb: [usize; 3], has_alpha: bool) -> Self {
        Self {
            wayland,
            rgb,
            has_alpha,
        }
    }

    pub fn choose(offered: &[Format]) -> Option<Self> {
        Self::SUPPORTED
            .into_iter()
            .find(|format| offered.contains(&format.wayland))
    }

    pub fn wayland(self) -> Format {
        self.wayland
    }

    pub fn to_rgba(self, bytes: &[u8]) -> Vec<u8> {
        let [red, green, blue] = self.rgb;
        bytes
            .as_chunks::<{ Self::BYTES }>()
            .0
            .iter()
            .flat_map(|pixel| {
                let alpha = if self.has_alpha { pixel[3] } else { u8::MAX };
                [pixel[red], pixel[green], pixel[blue], alpha]
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefers_an_opaque_format() {
        let chosen = PixelFormat::choose(&[Format::Argb8888, Format::Xrgb8888]).unwrap();
        assert_eq!(chosen.wayland(), Format::Xrgb8888);
        assert_eq!(PixelFormat::choose(&[Format::Rgb565]), None);
    }

    #[test]
    fn reorders_channels_and_ignores_the_unused_byte() {
        // Xrgb8888 is stored as blue, green, red, unused.
        let format = PixelFormat::choose(&[Format::Xrgb8888]).unwrap();
        assert_eq!(format.to_rgba(&[3, 2, 1, 0]), [1, 2, 3, 255]);

        let format = PixelFormat::choose(&[Format::Abgr8888]).unwrap();
        assert_eq!(format.to_rgba(&[1, 2, 3, 4]), [1, 2, 3, 4]);
    }
}
