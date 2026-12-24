//! Writes pictures again, as another kind of file or smaller.
//!
//! Only the pixels and their colour profile go into the new file. Whatever else
//! the old one told, such as where a photo was taken, is left out.

use std::{
    fs,
    io::{Cursor, Write},
    path::Path,
    process::{Command, Stdio},
    thread,
};

use desktop_ui::convert::{Format, Options, Quality, Scale};
use image::{
    DynamicImage, ExtendedColorType, ImageDecoder, ImageEncoder, ImageError, ImageFormat,
    ImageReader, RgbImage, RgbaImage,
    codecs::{jpeg::JpegEncoder, png::PngEncoder, webp::WebPEncoder},
    imageops::{self, FilterType},
};

/// A picture and how its colours are meant.
pub struct Photo {
    pixels: RgbaImage,
    profile: Option<Vec<u8>>,
    kind: ImageFormat,
}

pub fn open(path: &Path) -> Result<Photo, ImageError> {
    let bytes = fs::read(path)?;
    let reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format()?;
    let kind = reader.format().unwrap_or(ImageFormat::Png);
    let mut decoder = reader.into_decoder()?;
    // Phones store photos on their side, with a note to turn them.
    let orientation = decoder.orientation()?;
    let profile = decoder.icc_profile()?;
    let mut picture = DynamicImage::from_decoder(decoder)?;
    picture.apply_orientation(orientation);
    Ok(Photo {
        pixels: picture.into_rgba8(),
        profile,
        kind,
    })
}

impl Photo {
    pub fn size(&self) -> (u32, u32) {
        self.pixels.dimensions()
    }

    pub fn small(&self, side: u32) -> RgbaImage {
        let (width, height) = fit(self.size(), Scale::Longest(side));
        imageops::thumbnail(&self.pixels, width, height)
    }

    /// The new file and what its name has to end with.
    pub fn convert(&self, options: Options) -> Result<(Vec<u8>, &'static str), ImageError> {
        let (width, height) = fit(self.size(), options.scale);
        let resized;
        let pixels = if (width, height) == self.size() {
            &self.pixels
        } else {
            resized = imageops::resize(&self.pixels, width, height, FilterType::Lanczos3);
            &resized
        };
        let quality = match options.quality {
            Quality::Best => 92,
            Quality::Good => 80,
            Quality::Small => 60,
        };
        let format = match (options.format, self.kind) {
            (Format::Keep, ImageFormat::Jpeg) => Format::Jpeg,
            (Format::Keep, ImageFormat::WebP) => Format::Webp,
            (Format::Keep, _) => Format::Png,
            (format, _) => format,
        };
        let mut file = Vec::new();
        let extension = match format {
            Format::Jpeg => {
                let encoder = JpegEncoder::new_with_quality(&mut file, quality);
                let flat = on_white(pixels);
                self.write(encoder, &flat, (width, height), ExtendedColorType::Rgb8)?;
                "jpg"
            }
            Format::Webp => {
                match webp(pixels, quality) {
                    Some(small) => file = small,
                    // Without loss, so larger.
                    None => self.write(
                        WebPEncoder::new_lossless(&mut file),
                        pixels,
                        (width, height),
                        ExtendedColorType::Rgba8,
                    )?,
                }
                "webp"
            }
            Format::Png | Format::Keep => {
                let encoder = PngEncoder::new_with_quality(
                    &mut file,
                    image::codecs::png::CompressionType::Best,
                    image::codecs::png::FilterType::Adaptive,
                );
                if pixels.pixels().all(|pixel| pixel.0[3] == 255) {
                    let flat = on_white(pixels);
                    self.write(encoder, &flat, (width, height), ExtendedColorType::Rgb8)?;
                } else {
                    self.write(encoder, pixels, (width, height), ExtendedColorType::Rgba8)?;
                }
                "png"
            }
        };
        Ok((file, extension))
    }

    fn write(
        &self,
        mut encoder: impl ImageEncoder,
        pixels: &[u8],
        (width, height): (u32, u32),
        color: ExtendedColorType,
    ) -> Result<(), ImageError> {
        if let Some(profile) = &self.profile {
            // A kind of file without a place for it is still a good picture.
            let _ = encoder.set_icc_profile(profile.clone());
        }
        encoder.write_image(pixels, width, height, color)
    }
}

/// Never larger, and never nothing.
fn fit((width, height): (u32, u32), scale: Scale) -> (u32, u32) {
    let longest = width.max(height).max(1);
    let side = match scale {
        Scale::Original => longest,
        Scale::Longest(side) => side.min(longest),
        Scale::Half => longest.div_ceil(2),
    };
    let shrink = |length: u32| {
        let length = f64::from(length) * f64::from(side) / f64::from(longest);
        (length.round() as u32).max(1)
    };
    (shrink(width), shrink(height))
}

/// What can be seen through becomes white, as on paper.
fn on_white(pixels: &RgbaImage) -> RgbImage {
    let (width, height) = pixels.dimensions();
    RgbImage::from_fn(width, height, |x, y| {
        let [red, green, blue, alpha] = pixels.get_pixel(x, y).0;
        let over = |side: u8| {
            let (side, alpha) = (u32::from(side), u32::from(alpha));
            ((side * alpha + 255 * (255 - alpha) + 127) / 255) as u8
        };
        image::Rgb([over(red), over(green), over(blue)])
    })
}

/// A small WebP, when GStreamer can make one.
fn webp(pixels: &RgbaImage, quality: u8) -> Option<Vec<u8>> {
    let (width, height) = pixels.dimensions();
    let pipeline = format!(
        "-q fdsrc fd=0 blocksize={} ! rawvideoparse format=rgba width={width} height={height} \
         ! videoconvert ! webpenc quality={quality} ! fdsink fd=1",
        u64::from(width) * u64::from(height) * 4
    );
    let mut process = Command::new("gst-launch-1.0")
        .args(pipeline.split_whitespace())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut pipe = process.stdin.take()?;
    let output = thread::scope(|scope| {
        scope.spawn(move || {
            // It says itself when it got too little.
            let _ = pipe.write_all(pixels);
        });
        process.wait_with_output()
    });
    let file = output.ok().filter(|output| output.status.success())?.stdout;
    (image::guess_format(&file).ok() == Some(ImageFormat::WebP)).then_some(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn photo() -> Photo {
        let pixels = RgbaImage::from_fn(400, 200, |x, y| {
            image::Rgba([
                x as u8,
                y as u8,
                (x * y) as u8,
                if x < 10 { 0 } else { 255 },
            ])
        });
        Photo {
            pixels,
            profile: None,
            kind: ImageFormat::Jpeg,
        }
    }

    #[test]
    fn every_kind_opens_again_at_its_new_size() {
        for (format, extension) in [
            (Format::Keep, "jpg"),
            (Format::Jpeg, "jpg"),
            (Format::Webp, "webp"),
            (Format::Png, "png"),
        ] {
            let options = Options {
                format,
                scale: Scale::Longest(100),
                quality: Quality::Good,
            };
            let (file, ending) = photo().convert(options).unwrap();
            assert_eq!(ending, extension);
            let picture = image::load_from_memory(&file).unwrap();
            assert_eq!((picture.width(), picture.height()), (100, 50));
        }
    }

    #[test]
    fn a_picture_never_grows_or_disappears() {
        assert_eq!(fit((300, 200), Scale::Longest(800)), (300, 200));
        assert_eq!(fit((301, 1), Scale::Half), (151, 1));
        assert_eq!(fit((4000, 3000), Scale::Longest(1920)), (1920, 1440));
    }

    #[test]
    fn transparent_becomes_white_in_a_jpeg() {
        assert_eq!(on_white(&photo().pixels).get_pixel(3, 3).0, [255; 3]);
        assert_eq!(on_white(&photo().pixels).get_pixel(20, 3).0, [20, 3, 60]);
    }
}
