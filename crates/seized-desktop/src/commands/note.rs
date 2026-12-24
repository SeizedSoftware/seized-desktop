use desktop_annotate::{Dash, Drawing, Point, Rgba, Shape, ShapeKind, Style, text_width};
use desktop_capture::Capturer;
use desktop_core::{
    Frame, Size,
    note::{self, NoteKind},
};
use desktop_ui::{
    notes::{self, Taken},
    pinned,
    toast::{self, Notice},
};
use jiff::Zoned;

use crate::{error::Error, notes::Folder, output::clipboard, single::Lock};

/// How many letters fit on a line of a pinned note.
const COLUMNS: usize = 44;

/// Opens the notes or the snippets. A note can be pinned: it stays on the screen
/// until the user closes it. A snippet is copied.
pub fn run(kind: NoteKind, overlay: Option<Lock>) -> Result<(), Error> {
    let text = match notes::open(kind, Box::new(Folder::open(kind)?))? {
        Some(Taken::Pin(text)) => text,
        Some(Taken::Copy(text)) => {
            drop(overlay);
            let now = Zoned::now();
            let date = now.strftime("%-d %B %Y").to_string();
            let text = note::fill(&text, &date, &now.strftime("%H:%M").to_string());
            clipboard::copy_text(&text)?;
            return Ok(toast::say(Notice::new("Copied the snippet", &text))?);
        }
        None => return Ok(()),
    };
    drop(overlay);
    let monitors = Capturer::connect()?.monitors();
    let Some(monitor) = monitors.first() else {
        return Ok(());
    };
    let picture = paint(&text, monitor.scale() as f32)?;
    pinned::show(&picture, monitor, None)?;
    Ok(())
}

/// The text on a dark card.
fn paint(text: &str, scale: f32) -> Result<Frame, Error> {
    let style = Style {
        color: Rgba(0xec, 0xe6, 0xd8, 255),
        // Gives letters of 16 pixels.
        width: 1.0,
        dash: Dash::Solid,
        filled: false,
    };
    let style = Style {
        width: (16.0 * scale - 12.0) / 4.0 * style.width,
        ..style
    };
    let margin = 18.0 * scale;
    let text = wrap(text, COLUMNS);
    let widths = text
        .split('\n')
        .map(|line| text_width(line, style.text_size()));
    let width = widths.fold(80.0 * scale, f32::max) + 2.0 * margin;
    let height = style.text_height(&text) + 2.0 * margin;
    let size = Size::new(width.ceil() as u32, height.ceil() as u32);
    let background = [0x12, 0x10, 0x0d, 255].repeat(size.width as usize * size.height as usize);
    let drawing = Drawing {
        shapes: vec![Shape {
            kind: ShapeKind::Text(Point::new(margin, margin), text),
            style,
        }],
        crop: None,
        backdrop: None,
    };
    Ok(desktop_annotate::render(
        &Frame::from_rgba(size, background)?,
        &drawing,
    )?)
}

/// Breaks lines at spaces, and inside words that are longer than a line.
fn wrap(text: &str, columns: usize) -> String {
    let mut lines = Vec::new();
    for line in text.lines() {
        let mut rest: Vec<char> = line.replace('\t', "    ").chars().collect();
        while rest.len() > columns {
            let space = rest[..=columns].iter().rposition(|c| *c == ' ');
            // A break at the very start would not make the line shorter.
            let end = space.filter(|place| *place > 0).unwrap_or(columns);
            let next = rest.split_off(end);
            lines.push(rest.into_iter().collect::<String>());
            rest = next.into_iter().skip_while(|c| *c == ' ').collect();
        }
        lines.push(rest.into_iter().collect());
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_lines_break_at_a_space_or_anywhere() {
        assert_eq!(wrap("one two three", 7), "one two\nthree");
        assert_eq!(wrap("abcdefgh ij", 3), "abc\ndef\ngh\nij");
        assert_eq!(wrap("a\n\nb", 3), "a\n\nb");
        assert_eq!(wrap("    abcdef", 3).replace('\n', "").trim(), "abcdef");
    }

    #[test]
    fn a_card_is_as_large_as_its_text() {
        let small = paint("a", 1.0).unwrap().size();
        let tall = paint("a\nb\nc", 1.0).unwrap().size();
        assert_eq!(small.width, tall.width);
        assert!(tall.height > small.height);
        assert!(paint("a", 2.0).unwrap().size().width > small.width);
    }
}
