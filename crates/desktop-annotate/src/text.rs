//! Writes text as outlines, so the window and the file draw the same letters.

use std::sync::LazyLock;

use ttf_parser::{Face, GlyphId, OutlineBuilder};

use crate::{figure::Segment, geometry::Point};

static FONT: LazyLock<Option<Face<'static>>> = LazyLock::new(|| {
    let bytes = include_bytes!("../../../assets/fonts/IBMPlexMono-Bold.ttf");
    Face::parse(bytes, 0).ok()
});

/// The height of a line, relative to the size of the text.
const LINE_HEIGHT: f32 = 1.3;

/// Whether the font has this character.
pub fn can_write(character: char) -> bool {
    glyph(character).is_some()
}

/// The width of one line.
pub fn width(line: &str, size: f32) -> f32 {
    let Some(font) = &*FONT else { return 0.0 };
    let scale = size / f32::from(font.units_per_em());
    line.chars()
        .filter_map(glyph)
        .map(|glyph| f32::from(font.glyph_hor_advance(glyph).unwrap_or(0)) * scale)
        .sum()
}

pub(crate) fn height(content: &str, size: f32) -> f32 {
    content.split('\n').count() as f32 * size * LINE_HEIGHT
}

/// The outlines of `content`, with its top left corner at `at`.
pub(crate) fn outline(content: &str, at: Point, size: f32) -> Vec<Segment> {
    let Some(font) = &*FONT else {
        return Vec::new();
    };
    let scale = size / f32::from(font.units_per_em());
    let ascent = f32::from(font.ascender()) * scale;
    let descent = f32::from(font.descender()) * scale;
    let first_baseline = at.y + (size * LINE_HEIGHT - (ascent - descent)) / 2.0 + ascent;

    let mut pen = Pen {
        outline: Vec::new(),
        origin: at,
        scale,
    };
    for (number, line) in content.split('\n').enumerate() {
        pen.origin = Point::new(at.x, first_baseline + number as f32 * size * LINE_HEIGHT);
        for glyph in line.chars().filter_map(glyph) {
            // `None` for characters without an outline, such as a space.
            let _ = font.outline_glyph(glyph, &mut pen);
            pen.origin.x += f32::from(font.glyph_hor_advance(glyph).unwrap_or(0)) * scale;
        }
    }
    pen.outline
}

fn glyph(character: char) -> Option<GlyphId> {
    FONT.as_ref()?.glyph_index(character)
}

struct Pen {
    outline: Vec<Segment>,
    /// Where the current letter's baseline starts.
    origin: Point,
    scale: f32,
}

impl Pen {
    /// Fonts measure upwards, pictures downwards.
    fn at(&self, x: f32, y: f32) -> Point {
        Point::new(
            self.origin.x + x * self.scale,
            self.origin.y - y * self.scale,
        )
    }
}

impl OutlineBuilder for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.outline.push(Segment::Move(self.at(x, y)));
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.outline.push(Segment::Line(self.at(x, y)));
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.outline
            .push(Segment::Quad(self.at(x1, y1), self.at(x, y)));
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.outline.push(Segment::Cubic(
            self.at(x1, y1),
            self.at(x2, y2),
            self.at(x, y),
        ));
    }

    fn close(&mut self) {
        self.outline.push(Segment::Close);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_font_is_there_and_every_letter_is_equally_wide() {
        assert!(can_write('A') && can_write('é') && can_write('€'));
        assert!(!can_write('😀') && !can_write('\n'));
        assert_eq!(width("iiii", 10.0), width("WWWW", 10.0));
    }

    #[test]
    fn letters_stay_inside_their_line() {
        let at = Point::new(10.0, 20.0);
        let inside = |point: &Point| point.x >= 9.0 && point.y >= 20.0 && point.y <= 46.0;
        let outline = outline("Ágj|", at, 20.0);
        assert!(!outline.is_empty());
        assert!(outline.iter().all(|segment| match segment {
            Segment::Move(p) | Segment::Line(p) => inside(p),
            Segment::Quad(_, p) | Segment::Cubic(_, _, p) => inside(p),
            Segment::Close => true,
        }));
    }
}
