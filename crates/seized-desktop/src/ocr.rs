//! Reads the text in a picture, with Tesseract as a separate program. The
//! picture never leaves the computer.

use std::{
    io::{self, ErrorKind, Write},
    process::{Command, Stdio},
    thread,
};

use desktop_core::{Area, Frame, private::Word};

const PROGRAM: &str = "tesseract";

/// Tesseract reads small letters badly, and text on a screen is small. Larger
/// pictures come from a dense screen, or have text enough to be slow already.
const ENLARGE_BELOW: usize = 3_000_000;

/// Empty space around the text. Letters against the edge are often missed.
const MARGIN: usize = 12;

#[derive(Debug, thiserror::Error)]
pub enum OcrError {
    #[error("reading text needs Tesseract; `seized-desktop install` offers it")]
    Missing,
    #[error(
        "Tesseract has no language files; install its package for English, such as tesseract-ocr-eng"
    )]
    NoLanguages,
    #[error("could not run Tesseract")]
    Run(#[source] io::Error),
    #[error("Tesseract failed: {0}")]
    Failed(String),
}

/// The languages to read, in the form Tesseract wants. Asked before the user
/// selects a region, so they do not do that for nothing.
pub fn languages(wanted: &[String]) -> Result<String, OcrError> {
    if !wanted.is_empty() {
        return Ok(wanted.join("+"));
    }
    let installed = installed()?;
    if installed.is_empty() {
        return Err(OcrError::NoLanguages);
    }
    Ok(installed.join("+"))
}

/// Every language it has files for.
pub fn installed() -> Result<Vec<String>, OcrError> {
    let output = Command::new(PROGRAM)
        .arg("--list-langs")
        .output()
        .map_err(failed_to_run)?;
    let installed = String::from_utf8_lossy(&output.stdout);
    Ok(names(&installed))
}

fn names(list: &str) -> Vec<String> {
    list.lines()
        // The first line is a title.
        .skip(1)
        .map(str::trim)
        // These two are about layout and formulas, not about a language.
        .filter(|name| !name.is_empty() && !["osd", "equ"].contains(name))
        .map(str::to_owned)
        .collect()
}

/// The text in the picture, which may be none.
pub fn read(frame: &Frame, languages: &str) -> Result<String, OcrError> {
    let (picture, _) = picture(frame);
    // First as a page with paragraphs. That misses a lone word, which the
    // second way finds: one block of text.
    for layout in ["3", "6"] {
        let text = run(&picture, languages, layout, "txt")?;
        if !text.is_empty() {
            return Ok(text);
        }
    }
    Ok(String::new())
}

/// Every word with its place in the picture. Reads it in two ways, because each
/// misses words that the other finds, so a word can be there twice.
pub fn words(frame: &Frame, languages: &str) -> Result<Vec<Word>, OcrError> {
    let (picture, scale) = picture(frame);
    let read = |layout| run(&picture, languages, layout, "tsv");
    let (page, loose) = thread::scope(|scope| {
        let page = scope.spawn(|| read("3"));
        let loose = read("11");
        let page = page.join();
        (
            page.unwrap_or_else(|panic| std::panic::resume_unwind(panic)),
            loose,
        )
    });
    let mut words = table(&page?, scale);
    let lines = words.last().map_or(0, |word| word.line + 1);
    words.extend(table(&loose?, scale).into_iter().map(|word| Word {
        line: word.line + lines,
        ..word
    }));
    Ok(words)
}

/// Reads Tesseract's table. `scale` is how much the picture was enlarged.
fn table(table: &str, scale: usize) -> Vec<Word> {
    const WORD: &str = "5";
    let mut lines = 0;
    let mut last = None;
    let rows = table.lines().filter_map(|row| {
        let columns: Vec<_> = row.splitn(12, '\t').collect();
        let [
            WORD,
            page,
            block,
            paragraph,
            line,
            _,
            left,
            top,
            width,
            height,
            _,
            text,
        ] = columns[..]
        else {
            return None;
        };
        if text.trim().is_empty() {
            return None;
        }
        let place = Some([page, block, paragraph, line]);
        if place != last {
            lines += 1;
            last = place;
        }
        let number = |text: &str| text.parse::<usize>().ok();
        let (left, top) = (number(left)?, number(top)?);
        let start = |at: usize| at.saturating_sub(MARGIN) / scale;
        let end = |at: usize| at.saturating_sub(MARGIN).div_ceil(scale);
        let (x, y) = (start(left), start(top));
        Some(Word {
            text: text.to_owned(),
            area: Area {
                x: x as u32,
                y: y as u32,
                width: (end(left + number(width)?) - x) as u32,
                height: (end(top + number(height)?) - y) as u32,
            },
            line: lines - 1,
        })
    });
    rows.collect()
}

fn run(picture: &[u8], languages: &str, layout: &str, format: &str) -> Result<String, OcrError> {
    let mut process = Command::new(PROGRAM)
        .args(["stdin", "stdout", "-l", languages, "--psm", layout])
        .args(["--dpi", "300", format])
        // Its threads get in each other's way: with one it took 0.8 seconds
        // instead of 1.3 on the first test machine.
        .env("OMP_THREAD_LIMIT", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(failed_to_run)?;
    // It reads the whole picture before it writes anything, so this cannot
    // block. When it stops early, its own message says more than this error.
    let sent = process
        .stdin
        .take()
        .map_or(Ok(()), |mut pipe| pipe.write_all(picture));
    let output = process.wait_with_output().map_err(OcrError::Run)?;
    if !output.status.success() {
        let messages = String::from_utf8_lossy(&output.stderr);
        let reason = messages.lines().next().unwrap_or("it gave no reason");
        return Err(OcrError::Failed(reason.to_owned()));
    }
    sent.map_err(OcrError::Run)?;
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

fn failed_to_run(error: io::Error) -> OcrError {
    match error.kind() {
        ErrorKind::NotFound => OcrError::Missing,
        _ => OcrError::Run(error),
    }
}

/// A grey PGM picture with a margin, and how much it was enlarged.
fn picture(frame: &Frame) -> (Vec<u8>, usize) {
    let (width, height) = (frame.size().width as usize, frame.size().height as usize);
    let grey: Vec<u16> = frame
        .pixels()
        .as_chunks::<4>()
        .0
        .iter()
        .map(|&[red, green, blue, _]| {
            // The usual weights for brightness, in 256ths.
            (u16::from(red) * 54 + u16::from(green) * 183 + u16::from(blue) * 19) >> 8
        })
        .collect();
    let scale = if width * height < ENLARGE_BELOW { 2 } else { 1 };
    let (inner_width, inner_height) = (width * scale, height * scale);
    let (outer_width, outer_height) = (inner_width + 2 * MARGIN, inner_height + 2 * MARGIN);

    let mut picture = format!("P5 {outer_width} {outer_height} 255\n").into_bytes();
    // The corner is most likely background.
    let background = grey.first().map_or(255, |&grey| grey as u8);
    picture.resize(picture.len() + outer_width * MARGIN, background);
    for y in 0..inner_height {
        picture.resize(picture.len() + MARGIN, background);
        let top = y / scale;
        let bottom = (y.div_ceil(scale)).min(height - 1);
        let rows = [
            &grey[top * width..][..width],
            &grey[bottom * width..][..width],
        ];
        picture.extend((0..inner_width).map(|x| {
            let (left, right) = (x / scale, x.div_ceil(scale).min(width - 1));
            // In between two pixels, their average.
            let sum: u16 = rows.iter().map(|row| row[left] + row[right]).sum();
            (sum / 4) as u8
        }));
        picture.resize(picture.len() + MARGIN, background);
    }
    picture.resize(picture.len() + outer_width * MARGIN, background);
    (picture, scale)
}

#[cfg(test)]
mod tests {
    use desktop_core::Size;

    use super::*;

    #[test]
    fn every_installed_language_is_read() {
        let list = "List of available languages (3):\neng\nnld\nosd\n";
        assert_eq!(names(list), ["eng", "nld"]);
        assert!(names("List (1):\nosd\n").is_empty());
    }

    #[test]
    fn words_get_their_place_in_the_original_picture() {
        let rows = "level\tpage_num\n\
            4\t1\t1\t1\t1\t0\t32\t52\t90\t20\t-1\t\n\
            5\t1\t1\t1\t1\t1\t32\t52\t41\t20\t96.5\tHello\n\
            5\t1\t1\t1\t2\t1\t32\t92\t40\t20\t96.5\tthere\n";
        let words = table(rows, 2);
        assert_eq!(words.len(), 2);
        let area = Area {
            x: 10,
            y: 20,
            width: 21,
            height: 10,
        };
        assert_eq!((words[0].text.as_str(), words[0].area), ("Hello", area));
        assert_eq!((words[0].line, words[1].line), (0, 1));
    }

    #[test]
    fn the_picture_is_doubled_and_gets_a_margin() {
        let black_white = [0, 0, 0, 255, 255, 255, 255, 255].to_vec();
        let frame = Frame::from_rgba(Size::new(2, 1), black_white).unwrap();
        let (picture, scale) = picture(&frame);
        assert_eq!(scale, 2);
        let header = b"P5 28 26 255\n";
        assert_eq!(&picture[..header.len()], header);
        let pixels = &picture[header.len()..];
        assert_eq!(pixels.len(), 28 * 26);
        assert_eq!(&pixels[28 * MARGIN + MARGIN..][..4], [0, 127, 255, 255]);
    }
}
