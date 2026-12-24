//! Reads pictures that Seized Desktop did not make itself.

use std::{
    ffi::OsString,
    fs,
    io::{Cursor, Read},
    os::unix::ffi::OsStringExt,
    path::PathBuf,
};

use desktop_core::{Frame, Size};
use image::{DynamicImage, ImageDecoder, ImageReader, RgbaImage, imageops};
use wl_clipboard_rs::paste::{self, ClipboardType, MimeType, Seat};

use crate::error::Error;

/// What a file manager puts on the clipboard for a copied file.
const FILES: &str = "text/uri-list";

/// Best first.
const PICTURES: [&str; 5] = [
    "image/png",
    "image/webp",
    "image/jpeg",
    "image/bmp",
    "image/gif",
];

pub struct Picture {
    pub frame: Frame,
    /// Where it came from. `None` for a picture that was never a file.
    pub file: Option<PathBuf>,
}

pub fn open(file: PathBuf) -> Result<Picture, Error> {
    let bytes = fs::read(&file).map_err(|source| Error::Open {
        path: file.clone(),
        source,
    })?;
    let frame = decode(&bytes).map_err(|source| Error::NotAPicture {
        name: file.display().to_string(),
        source,
    })?;
    Ok(Picture {
        frame,
        file: Some(file),
    })
}

/// A copied picture, or a copied file with a picture in it.
pub fn from_clipboard() -> Result<Picture, Error> {
    let kinds = match paste::get_mime_types(ClipboardType::Regular, Seat::Unspecified) {
        Ok(kinds) => kinds,
        Err(paste::Error::ClipboardEmpty | paste::Error::NoSeats) => return Err(Error::NoPicture),
        Err(error) => return Err(error.into()),
    };
    if kinds.contains(FILES) {
        let list = String::from_utf8_lossy(&paste(FILES)?).into_owned();
        if let Some(file) = first_file(&list) {
            return open(file);
        }
    }
    let kind = PICTURES.into_iter().find(|kind| kinds.contains(*kind));
    let frame =
        decode(&paste(kind.ok_or(Error::NoPicture)?)?).map_err(|source| Error::NotAPicture {
            name: "the picture on the clipboard".to_owned(),
            source,
        })?;
    Ok(Picture { frame, file: None })
}

/// The files that were copied in a file manager, if any.
pub fn copied_files() -> Vec<PathBuf> {
    let kinds = paste::get_mime_types(ClipboardType::Regular, Seat::Unspecified);
    if !kinds.is_ok_and(|kinds| kinds.contains(FILES)) {
        return Vec::new();
    }
    paste(FILES).map_or_else(
        |_| Vec::new(),
        |list| files(&String::from_utf8_lossy(&list)).collect(),
    )
}

/// The copied text, empty when there is none.
pub fn copied_text() -> String {
    paste("text/plain;charset=utf-8")
        .or_else(|_| paste("text/plain"))
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .unwrap_or_default()
}

fn paste(kind: &str) -> Result<Vec<u8>, Error> {
    let kind = MimeType::Specific(kind);
    let (mut pipe, _) = paste::get_contents(ClipboardType::Regular, Seat::Unspecified, kind)?;
    let mut bytes = Vec::new();
    pipe.read_to_end(&mut bytes).map_err(Error::Paste)?;
    Ok(bytes)
}

fn decode(bytes: &[u8]) -> image::ImageResult<Frame> {
    let reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format()?;
    let mut decoder = reader.into_decoder()?;
    // Phones store photos on their side, with a note to turn them.
    let orientation = decoder.orientation()?;
    let mut picture = DynamicImage::from_decoder(decoder)?;
    picture.apply_orientation(orientation);
    let picture = picture.into_rgba8();
    let size = Size::new(picture.width(), picture.height());
    Frame::from_rgba(size, picture.into_raw())
        .map_err(|error| image::ImageError::IoError(std::io::Error::other(error)))
}

/// The picture, made smaller when a side is longer than `side`.
pub fn small(frame: Frame, side: u32) -> Option<Frame> {
    let Size { width, height } = frame.size();
    if width.max(height) <= side {
        return Some(frame);
    }
    let shrink = |length: u32| {
        let length = u64::from(length) * u64::from(side) / u64::from(width.max(height));
        (length as u32).max(1)
    };
    let picture = RgbaImage::from_raw(width, height, frame.pixels().to_vec())?;
    let picture = imageops::thumbnail(&picture, shrink(width), shrink(height));
    let size = Size::new(picture.width(), picture.height());
    Frame::from_rgba(size, picture.into_raw()).ok()
}

fn first_file(list: &str) -> Option<PathBuf> {
    files(list).next()
}

fn files(list: &str) -> impl Iterator<Item = PathBuf> {
    list.lines().filter_map(file)
}

/// The path in one line of such a list.
fn file(line: &str) -> Option<PathBuf> {
    let uri = line.trim().strip_prefix("file://")?;
    // Some programs put the name of the computer before the path.
    let path = &uri[uri.find('/')?..];
    let mut bytes = Vec::with_capacity(path.len());
    let mut rest = path.bytes();
    while let Some(byte) = rest.next() {
        if byte != b'%' {
            bytes.push(byte);
            continue;
        }
        let mut digit = || char::from(rest.next()?).to_digit(16);
        bytes.push((digit()? * 16 + digit()?) as u8);
    }
    Some(OsString::from_vec(bytes).into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copied_file_is_found() {
        let list = "# copied\r\nfile:///home/me/Vid%C3%A9os/a%20b.png\r\nfile:///other\r\n";
        assert_eq!(first_file(list), Some("/home/me/Vidéos/a b.png".into()));
        assert_eq!(first_file("file://laptop/a"), Some("/a".into()));
        assert_eq!(first_file("https://example.com/a.png"), None);
        assert_eq!(first_file("file:///a%2"), None);
    }

    #[test]
    fn a_small_picture_keeps_its_shape() {
        let frame = |width, height| {
            let pixels = vec![9; width as usize * height as usize * 4];
            Frame::from_rgba(Size::new(width, height), pixels).unwrap()
        };
        let size = |width, height| small(frame(width, height), 100).unwrap().size();
        assert_eq!(size(400, 200), Size::new(100, 50));
        assert_eq!(size(30, 40), Size::new(30, 40));
        assert_eq!(size(900, 2), Size::new(100, 1));
    }

    #[test]
    fn common_pictures_open() {
        use image::ImageFormat::{Bmp, Gif, Jpeg, Png, WebP};
        for format in [Png, Jpeg, WebP, Bmp, Gif] {
            let mut bytes = Cursor::new(Vec::new());
            let picture = DynamicImage::new_rgb8(7, 5);
            picture.write_to(&mut bytes, format).unwrap();
            let frame = decode(bytes.get_ref()).unwrap();
            assert_eq!(frame.size(), Size::new(7, 5), "{format:?}");
            assert_eq!(frame.pixels()[..4], [0, 0, 0, 255]);
        }
        assert!(decode(b"no picture").is_err());
    }
}
