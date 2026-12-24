use std::io::Cursor;

use desktop_core::{Frame, Size};
use png::{BitDepth, ColorType, Compression, Decoder, Encoder, EncodingError, Transformations};

pub fn encode(frame: &Frame) -> Result<Vec<u8>, EncodingError> {
    let size = frame.size();
    let mut bytes = Vec::new();
    let mut encoder = Encoder::new(&mut bytes, size.width, size.height);
    encoder.set_color(ColorType::Rgba);
    encoder.set_depth(BitDepth::Eight);
    // A screenshot should feel instant; smaller files are not worth a wait.
    encoder.set_compression(Compression::Fast);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(frame.pixels())?;
    writer.finish()?;
    Ok(bytes)
}

/// `None` when this is not a PNG that can be shown.
pub fn decode(bytes: &[u8]) -> Option<Frame> {
    let mut decoder = Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(Transformations::normalize_to_color8() | Transformations::ALPHA);
    let mut reader = decoder.read_info().ok()?;
    let mut pixels = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut pixels).ok()?;
    pixels.truncate(info.buffer_size());
    if info.color_type == ColorType::GrayscaleAlpha {
        let (grey, _) = pixels.as_chunks::<2>();
        pixels = grey.iter().flat_map(|&[g, a]| [g, g, g, a]).collect();
    }
    Frame::from_rgba(Size::new(info.width, info.height), pixels).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_decoded_picture_has_the_same_pixels() {
        let pixels = (0..24).collect();
        let frame = Frame::from_rgba(Size::new(3, 2), pixels).unwrap();
        let encoded = encode(&frame).unwrap();

        assert_eq!(decode(&encoded), Some(frame));
        assert_eq!(decode(b"no picture"), None);
    }
}
