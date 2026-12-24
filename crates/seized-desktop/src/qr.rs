//! Reads QR codes.

use desktop_core::Frame;

/// Scanners expect some empty space around a code; a tight selection has none.
const MARGIN: usize = 24;

/// What the codes in a picture say.
pub fn read(frame: &Frame) -> Vec<String> {
    let (width, height) = (frame.size().width as usize, frame.size().height as usize);
    let (pixels, _) = frame.pixels().as_chunks::<4>();
    let grey: Vec<u8> = pixels
        .iter()
        .map(|&[red, green, blue, _]| {
            // The usual weights for brightness, in 256ths.
            ((u16::from(red) * 54 + u16::from(green) * 183 + u16::from(blue) * 19) >> 8) as u8
        })
        .collect();

    // Dark pages often show light codes, which only read the other way around.
    // Small ones read better enlarged.
    for (scale, inverted) in [(1, false), (1, true), (2, false), (2, true)] {
        let shade = |x: usize, y: usize| {
            let inside = x >= MARGIN && y >= MARGIN;
            let (x, y) = (
                x.wrapping_sub(MARGIN) / scale,
                y.wrapping_sub(MARGIN) / scale,
            );
            if !inside || x >= width || y >= height {
                255
            } else if inverted {
                255 - grey[y * width + x]
            } else {
                grey[y * width + x]
            }
        };
        let size = (width * scale + 2 * MARGIN, height * scale + 2 * MARGIN);
        let mut picture = rqrr::PreparedImage::prepare_from_greyscale(size.0, size.1, shade);
        let codes = picture.detect_grids().into_iter();
        let texts: Vec<_> = codes
            .filter_map(|code| Some(code.decode().ok()?.1))
            .filter(|text| !text.is_empty())
            .collect();
        if !texts.is_empty() {
            return texts;
        }
    }
    Vec::new()
}

#[cfg(test)]
mod tests {
    use desktop_core::Size;
    use qrcode::{Color, QrCode};

    use super::*;

    const LINK: &str = "https://seized.software/desktop?a=1";

    /// Without any space around it.
    fn picture(module: usize, dark: u8, light: u8) -> Frame {
        let code = QrCode::new(LINK).unwrap();
        let (width, colors) = (code.width(), code.to_colors());
        let side = width * module;
        let pixels = (0..side * side).flat_map(|pixel| {
            let (x, y) = (pixel % side / module, pixel / side / module);
            let shade = match colors[y * width + x] {
                Color::Dark => dark,
                Color::Light => light,
            };
            [shade, shade, shade, 255]
        });
        let size = Size::new(side as u32, side as u32);
        Frame::from_rgba(size, pixels.collect()).unwrap()
    }

    #[test]
    fn codes_read_in_every_size_and_on_dark_pages() {
        for module in [2, 3, 8] {
            assert_eq!(read(&picture(module, 0, 255)), [LINK], "{module}");
            assert_eq!(read(&picture(module, 230, 20)), [LINK], "{module} inverted");
        }
    }

    #[test]
    fn a_picture_without_a_code_gives_nothing() {
        let plain = Frame::from_rgba(Size::new(50, 40), vec![90; 50 * 40 * 4]).unwrap();
        assert!(read(&plain).is_empty());
    }
}
