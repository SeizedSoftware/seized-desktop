//! Small helpers for drawing on a canvas.

use iced::{
    Color, Point, Rectangle, Size,
    widget::canvas::{Frame, Path, Stroke, Text},
};

use crate::theme::{FONT, size};

pub fn line(frame: &mut Frame, from: Point, to: Point, color: Color, width: f32) {
    frame.stroke(&Path::line(from, to), stroke(color, width));
}

pub fn outline(frame: &mut Frame, top_left: Point, size: Size, color: Color, width: f32) {
    frame.stroke(&Path::rectangle(top_left, size), stroke(color, width));
}

/// Four L-shaped corners around an area.
pub fn corners(frame: &mut Frame, top_left: Point, size: Size, arm: f32, color: Color, width: f32) {
    let (left, top) = (top_left.x, top_left.y);
    let (right, bottom) = (left + size.width, top + size.height);
    for (x, y, across, down) in [
        (left, top, arm, arm),
        (right, top, -arm, arm),
        (left, bottom, arm, -arm),
        (right, bottom, -arm, -arm),
    ] {
        let corner = Path::new(|path| {
            path.move_to(Point::new(x + across, y));
            path.line_to(Point::new(x, y));
            path.line_to(Point::new(x, y + down));
        });
        frame.stroke(&corner, stroke(color, width));
    }
}

/// Darkens `whole` except for `hole`, which stays untouched.
pub fn shade_around(frame: &mut Frame, whole: Rectangle, hole: Rectangle, shade: Color) {
    let (right, bottom) = (whole.x + whole.width, whole.y + whole.height);
    let (hole_right, hole_bottom) = (hole.x + hole.width, hole.y + hole.height);
    for (x, y, width, height) in [
        (whole.x, whole.y, whole.width, hole.y - whole.y),
        (whole.x, hole_bottom, whole.width, bottom - hole_bottom),
        (whole.x, hole.y, hole.x - whole.x, hole.height),
        (hole_right, hole.y, right - hole_right, hole.height),
    ] {
        frame.fill_rectangle(Point::new(x, y), Size::new(width, height), shade);
    }
}

pub fn label(frame: &mut Frame, content: impl Into<String>, position: Point, color: Color) {
    frame.fill_text(Text {
        content: content.into(),
        position,
        color,
        size: size::SMALL.into(),
        font: FONT,
        ..Text::default()
    });
}

fn stroke(color: Color, width: f32) -> Stroke<'static> {
    Stroke::default().with_color(color).with_width(width)
}
