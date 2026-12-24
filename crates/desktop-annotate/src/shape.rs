use std::{
    f32::consts::{FRAC_PI_4, PI},
    sync::Arc,
};

use desktop_core::{Frame, Size};

use crate::{
    Rgba,
    figure::{self, Figure, Paint, Segment},
    geometry::{Bounds, Point},
    text,
};

pub(crate) const BLACK: Rgba = Rgba(0, 0, 0, 255);
/// How opaque the inside of a box is.
const FILLING: u8 = 56;
const WHITE: Rgba = Rgba(255, 255, 255, 255);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    pub color: Rgba,
    /// The thickness of lines, in pixels. Text and numbers scale along.
    pub width: f32,
    pub dash: Dash,
    /// Gives a box or an oval a see-through inside.
    pub filled: bool,
}

impl Style {
    pub fn text_size(&self) -> f32 {
        12.0 + self.width * 4.0
    }

    /// How high a text becomes.
    pub fn text_height(&self, content: &str) -> f32 {
        text::height(content, self.text_size())
    }
}

/// How a line is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Dash {
    #[default]
    Solid,
    Dashed,
    Dotted,
}

/// Something drawn on a screenshot.
#[derive(Debug, Clone, PartialEq)]
pub struct Shape {
    pub kind: ShapeKind,
    pub style: Style,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ShapeKind {
    Pen(Vec<Point>),
    /// A see-through marker.
    Highlight(Vec<Point>),
    Line(Point, Point),
    Arrow(Point, Point),
    Box(Point, Point),
    Oval(Point, Point),
    Text(Point, String),
    /// A numbered dot, to point out steps.
    Number(Point, u32),
    /// Blacks out everything under it. Always solid: blurred text can be read
    /// back.
    Redact(Point, Point),
    /// A see-through color over lines of text, and the box that was dragged.
    Mark(Point, Point, Vec<Bounds>),
    /// Stays light while everything else is dimmed. [`layers`](crate::layers)
    /// draws all of these together.
    Spotlight(Point, Point),
    /// Another picture, between two corners.
    Picture(Point, Point, Arc<Frame>),
    /// A part of the screenshot, and between which corners it is shown larger.
    Magnify {
        from: Point,
        to: Point,
        lens: (Point, Point),
    },
}

impl Shape {
    /// Follows the pointer while the shape is being drawn. With `straight`,
    /// lines snap to eighths of a turn, and boxes and ovals become regular.
    pub fn drag(&mut self, to: Point, straight: bool) {
        match &mut self.kind {
            ShapeKind::Pen(points) | ShapeKind::Highlight(points) => {
                if straight {
                    points.truncate(1);
                    let end = points.first().map_or(to, |from| snap_line(*from, to));
                    points.push(end);
                } else if points.last().is_none_or(|last| last.distance(to) >= 1.0) {
                    points.push(to);
                }
            }
            ShapeKind::Line(from, end) | ShapeKind::Arrow(from, end) => {
                *end = if straight { snap_line(*from, to) } else { to };
            }
            ShapeKind::Box(from, end) | ShapeKind::Oval(from, end) => {
                *end = if straight { snap_square(*from, to) } else { to };
            }
            ShapeKind::Redact(_, end)
            | ShapeKind::Mark(_, end, _)
            | ShapeKind::Spotlight(_, end)
            | ShapeKind::Picture(_, end, _) => *end = to,
            ShapeKind::Magnify { to: end, .. } => *end = to,
            ShapeKind::Text(at, _) | ShapeKind::Number(at, _) => *at = to,
        }
    }

    /// Whether there is anything to see. A click without a drag is not a line.
    pub fn is_visible(&self) -> bool {
        match &self.kind {
            ShapeKind::Pen(points) => !points.is_empty(),
            ShapeKind::Highlight(points) => points.len() > 1,
            ShapeKind::Line(from, to)
            | ShapeKind::Arrow(from, to)
            | ShapeKind::Box(from, to)
            | ShapeKind::Oval(from, to)
            | ShapeKind::Mark(from, to, _)
            | ShapeKind::Spotlight(from, to)
            | ShapeKind::Picture(from, to, _)
            | ShapeKind::Magnify { from, to, .. }
            | ShapeKind::Redact(from, to) => from.distance(*to) >= 3.0,
            ShapeKind::Text(_, content) => !content.trim().is_empty(),
            ShapeKind::Number(..) => true,
        }
    }

    pub fn shift(&mut self, across: f32, down: f32) {
        let shift = |point: &mut Point| *point = point.moved(across, down);
        match &mut self.kind {
            ShapeKind::Pen(points) | ShapeKind::Highlight(points) => {
                points.iter_mut().for_each(shift);
            }
            ShapeKind::Line(from, to)
            | ShapeKind::Arrow(from, to)
            | ShapeKind::Box(from, to)
            | ShapeKind::Oval(from, to)
            | ShapeKind::Spotlight(from, to)
            | ShapeKind::Picture(from, to, _)
            // The lens moves, and keeps showing the same.
            | ShapeKind::Magnify { lens: (from, to), .. }
            | ShapeKind::Redact(from, to) => [from, to].into_iter().for_each(shift),
            ShapeKind::Text(at, _) | ShapeKind::Number(at, _) => shift(at),
            ShapeKind::Mark(from, to, lines) => {
                [from, to].into_iter().for_each(shift);
                for line in lines {
                    line.left += across;
                    line.right += across;
                    line.top += down;
                    line.bottom += down;
                }
            }
        }
    }

    /// The box around everything that is drawn.
    pub fn bounds(&self) -> Option<Bounds> {
        if let ShapeKind::Spotlight(from, to)
        | ShapeKind::Picture(from, to, _)
        | ShapeKind::Magnify {
            lens: (from, to), ..
        } = &self.kind
        {
            return Some(Bounds::between(*from, *to));
        }
        let figures = self.figures();
        let boxes = figures.iter().flat_map(|figure| {
            let points = figure::flatten(&figure.outline).into_iter().flatten();
            points.map(|point| Bounds::between(point, point).grown(figure.paint.reach()))
        });
        boxes.reduce(Bounds::with)
    }

    /// Whether the shape itself is at most `reach` from `point`. The empty
    /// inside of a box is not part of it.
    pub fn is_near(&self, point: Point, reach: f32) -> bool {
        if let ShapeKind::Picture(from, to, _)
        | ShapeKind::Magnify {
            lens: (from, to), ..
        } = &self.kind
            && Bounds::between(*from, *to).grown(reach).contains(point)
        {
            return true;
        }
        self.figures().iter().any(|figure| {
            let parts = figure::flatten(&figure.outline);
            let reach = reach + figure.paint.reach();
            match figure.paint {
                Paint::Fill | Paint::Erase => parts.iter().any(|part| {
                    let boxes = part.iter().map(|point| Bounds::between(*point, *point));
                    let around = boxes.reduce(Bounds::with);
                    around.is_some_and(|around| around.grown(reach).contains(point))
                }),
                Paint::Stroke(_) | Paint::Marker(_) => parts
                    .iter()
                    .flat_map(|part| part.windows(2))
                    .any(|pair| to_line(point, pair[0], pair[1]) <= reach),
            }
        })
    }

    /// Where the user can take hold of it to change its size.
    pub fn handles(&self) -> Vec<Point> {
        match &self.kind {
            ShapeKind::Line(from, to) | ShapeKind::Arrow(from, to) => vec![*from, *to],
            ShapeKind::Box(from, to)
            | ShapeKind::Oval(from, to)
            | ShapeKind::Redact(from, to)
            | ShapeKind::Spotlight(from, to)
            | ShapeKind::Picture(from, to, _)
            | ShapeKind::Magnify {
                lens: (from, to), ..
            } => vec![
                *from,
                Point::new(to.x, from.y),
                *to,
                Point::new(from.x, to.y),
            ],
            ShapeKind::Pen(_)
            | ShapeKind::Highlight(_)
            | ShapeKind::Text(..)
            | ShapeKind::Number(..)
            | ShapeKind::Mark(..) => Vec::new(),
        }
    }

    /// Moves one of the [`handles`](Self::handles). `straight` is as in
    /// [`drag`](Self::drag). Pictures always keep their shape.
    pub fn resize(&mut self, handle: usize, to: Point, straight: bool) {
        let keeps_shape = matches!(
            self.kind,
            ShapeKind::Picture(..) | ShapeKind::Magnify { .. }
        );
        match &mut self.kind {
            ShapeKind::Line(from, end) | ShapeKind::Arrow(from, end) => {
                let (moved, other) = if handle == 0 {
                    (from, end)
                } else {
                    (end, from)
                };
                *moved = if straight { snap_line(*other, to) } else { to };
            }
            ShapeKind::Box(from, end)
            | ShapeKind::Oval(from, end)
            | ShapeKind::Redact(from, end)
            | ShapeKind::Spotlight(from, end)
            | ShapeKind::Picture(from, end, _)
            | ShapeKind::Magnify {
                lens: (from, end), ..
            } => {
                let is_left = matches!(handle, 0 | 3);
                let is_top = matches!(handle, 0 | 1);
                let opposite = Point::new(
                    if is_left { end.x } else { from.x },
                    if is_top { end.y } else { from.y },
                );
                let to = if keeps_shape {
                    let size = ((end.x - from.x).abs(), (end.y - from.y).abs());
                    snap_shape(opposite, to, size)
                } else if straight {
                    snap_square(opposite, to)
                } else {
                    to
                };
                *(if is_left { &mut from.x } else { &mut end.x }) = to.x;
                *(if is_top { &mut from.y } else { &mut end.y }) = to.y;
            }
            _ => {}
        }
    }

    /// What to paint, bottom first. [`layers`](crate::layers) adds the pictures.
    pub fn figures(&self) -> Vec<Figure> {
        let Style {
            color,
            width,
            dash,
            filled,
        } = self.style;
        let stroke = |outline: Vec<Segment>| Figure {
            outline: match dash {
                Dash::Solid => outline,
                // The round ends add one width to each dash.
                Dash::Dashed => figure::dashed(&outline, width * 2.5, width * 3.0),
                Dash::Dotted => figure::dashed(&outline, width * 0.1, width * 2.0),
            },
            paint: Paint::Stroke(width),
            color,
        };
        let see_through = |alpha| Rgba(color.0, color.1, color.2, alpha);
        let fill = |outline, color| Figure {
            outline,
            paint: Paint::Fill,
            color,
        };
        match &self.kind {
            ShapeKind::Pen(points) if points.len() == 1 => {
                vec![fill(
                    figure::oval(points[0], width / 2.0, width / 2.0),
                    color,
                )]
            }
            ShapeKind::Pen(points) => vec![stroke(figure::smooth(points))],
            ShapeKind::Highlight(points) => vec![Figure {
                outline: figure::smooth(points),
                paint: Paint::Marker(width * 4.0),
                color: see_through(96),
            }],
            ShapeKind::Line(from, to) => vec![stroke(figure::polyline(&[*from, *to], false))],
            ShapeKind::Arrow(from, to) => arrow(*from, *to, width)
                .into_iter()
                .map(|(outline, filled)| {
                    if filled {
                        fill(outline, color)
                    } else {
                        stroke(outline)
                    }
                })
                .collect(),
            ShapeKind::Box(from, to) => {
                let outline = rectangle(Bounds::between(*from, *to));
                let inside = filled.then(|| fill(outline.clone(), see_through(FILLING)));
                inside.into_iter().chain([stroke(outline)]).collect()
            }
            ShapeKind::Oval(from, to) => {
                let bounds = Bounds::between(*from, *to);
                let outline = figure::oval(
                    from.middle(*to),
                    (bounds.right - bounds.left) / 2.0,
                    (bounds.bottom - bounds.top) / 2.0,
                );
                let inside = filled.then(|| fill(outline.clone(), see_through(FILLING)));
                inside.into_iter().chain([stroke(outline)]).collect()
            }
            ShapeKind::Text(at, content) => {
                vec![fill(
                    text::outline(content, *at, self.style.text_size()),
                    color,
                )]
            }
            ShapeKind::Number(at, number) => {
                let size = self.style.text_size();
                let content = number.to_string();
                let corner = Point::new(
                    at.x - text::width(&content, size) / 2.0,
                    at.y - text::height(&content, size) / 2.0,
                );
                let ink = if is_light(color) { BLACK } else { WHITE };
                vec![
                    fill(figure::oval(*at, size * 0.85, size * 0.85), color),
                    fill(text::outline(&content, corner, size), ink),
                ]
            }
            ShapeKind::Mark(_, _, lines) => {
                // One outline, so lines that touch are not darker there.
                let outline = lines.iter().flat_map(|line| rectangle(*line)).collect();
                vec![fill(outline, see_through(96))]
            }
            ShapeKind::Spotlight(..) | ShapeKind::Picture(..) => Vec::new(),
            ShapeKind::Magnify { from, to, lens } => {
                let source = Bounds::between(*from, *to);
                let lens = Bounds::between(lens.0, lens.1);
                let outlines = [rectangle(source), rectangle(lens)];
                let beams = beams(source, lens);
                let beams = beams.map(|(a, b)| figure::polyline(&[a, b], false));
                outlines.into_iter().chain(beams).map(stroke).collect()
            }
            ShapeKind::Redact(from, to) => {
                // Whole pixels, as `render` does it.
                let exact = Bounds::between(*from, *to);
                let outer = Bounds {
                    left: exact.left.floor(),
                    top: exact.top.floor(),
                    right: exact.right.ceil(),
                    bottom: exact.bottom.ceil(),
                };
                vec![Figure {
                    outline: rectangle(outer),
                    paint: Paint::Erase,
                    color: BLACK,
                }]
            }
        }
    }
}

/// How far `point` is from the line between `a` and `b`.
fn to_line(point: Point, a: Point, b: Point) -> f32 {
    let (across, down) = (b.x - a.x, b.y - a.y);
    let length = across * across + down * down;
    let part = if length == 0.0 {
        0.0
    } else {
        ((point.x - a.x) * across + (point.y - a.y) * down) / length
    };
    point.distance(a.between(b, part.clamp(0.0, 1.0)))
}

pub(crate) fn rectangle(bounds: Bounds) -> Vec<Segment> {
    figure::polyline(
        &[
            Point::new(bounds.left, bounds.top),
            Point::new(bounds.right, bounds.top),
            Point::new(bounds.right, bounds.bottom),
            Point::new(bounds.left, bounds.bottom),
        ],
        true,
    )
}

/// The shaft, then the filled head.
fn arrow(from: Point, to: Point, width: f32) -> [(Vec<Segment>, bool); 2] {
    let length = from.distance(to);
    let angle = (to.y - from.y).atan2(to.x - from.x);
    let head = (width * 3.0 + 8.0).min(length);
    let wing = |side: f32| to.toward(angle + PI + side * 0.48, head / 0.48_f32.cos());
    // The shaft stops inside the head, so its round end does not stick out.
    let neck = to.toward(angle + PI, head * 0.7);
    [
        (figure::polyline(&[from, neck], false), false),
        (figure::polyline(&[to, wing(1.0), wing(-1.0)], true), true),
    ]
}

fn snap_line(from: Point, to: Point) -> Point {
    let angle = (to.y - from.y).atan2(to.x - from.x);
    from.toward((angle / FRAC_PI_4).round() * FRAC_PI_4, from.distance(to))
}

fn snap_square(from: Point, to: Point) -> Point {
    let side = (to.x - from.x).abs().max((to.y - from.y).abs());
    Point::new(
        from.x + side.copysign(to.x - from.x),
        from.y + side.copysign(to.y - from.y),
    )
}

/// The corner that gives a box the proportions of `size`.
fn snap_shape(from: Point, to: Point, size: (f32, f32)) -> Point {
    const SMALLEST: f32 = 12.0;
    let (width, height) = (size.0.max(1.0), size.1.max(1.0));
    let zoom = ((to.x - from.x).abs() / width).max((to.y - from.y).abs() / height);
    let zoom = zoom.max(SMALLEST / width.min(height));
    Point::new(
        from.x + (width * zoom).copysign(to.x - from.x),
        from.y + (height * zoom).copysign(to.y - from.y),
    )
}

/// A good place to show the box between two corners larger: beside it, in a
/// picture of this size.
pub fn lens(from: Point, to: Point, size: Size) -> (Point, Point) {
    const ZOOM: f32 = 2.5;
    const GAP: f32 = 28.0;
    /// The most of the picture that it may cover, in each direction.
    const PART: f32 = 0.6;
    let source = Bounds::between(from, to);
    let (wide, high) = (size.width as f32, size.height as f32);
    let width = (source.right - source.left).max(1.0);
    let height = (source.bottom - source.top).max(1.0);
    let zoom = ZOOM
        .min(wide * PART / width)
        .min(high * PART / height)
        .max(1.0);
    let (width, height) = (width * zoom, height * zoom);
    let middle = from.middle(to);
    let (across, down) = (middle.x - width / 2.0, middle.y - height / 2.0);
    let inside = |value: f32, most: f32| value.min(most).max(0.0);
    let (left, top) = if source.right + GAP + width <= wide {
        (source.right + GAP, inside(down, high - height))
    } else if source.left - GAP - width >= 0.0 {
        (source.left - GAP - width, inside(down, high - height))
    } else if source.bottom + GAP + height <= high {
        (inside(across, wide - width), source.bottom + GAP)
    } else {
        let top = source.top - GAP - height;
        (inside(across, wide - width), inside(top, high - height))
    };
    (
        Point::new(left, top),
        Point::new(left + width, top + height),
    )
}

/// Two lines from a source to its lens, along the sides that face each other.
fn beams(source: Bounds, lens: Bounds) -> [(Point, Point); 2] {
    let p = Point::new;
    if lens.left >= source.right {
        [
            (p(source.right, source.top), p(lens.left, lens.top)),
            (p(source.right, source.bottom), p(lens.left, lens.bottom)),
        ]
    } else if lens.right <= source.left {
        [
            (p(source.left, source.top), p(lens.right, lens.top)),
            (p(source.left, source.bottom), p(lens.right, lens.bottom)),
        ]
    } else if lens.top >= source.bottom {
        [
            (p(source.left, source.bottom), p(lens.left, lens.top)),
            (p(source.right, source.bottom), p(lens.right, lens.top)),
        ]
    } else if lens.bottom <= source.top {
        [
            (p(source.left, source.top), p(lens.left, lens.bottom)),
            (p(source.right, source.top), p(lens.right, lens.bottom)),
        ]
    } else {
        // They overlap, so there is nothing between them.
        let corner = p(source.left, source.top);
        [(corner, corner); 2]
    }
}

fn is_light(Rgba(red, green, blue, _): Rgba) -> bool {
    u32::from(red) * 299 + u32::from(green) * 587 + u32::from(blue) * 114 > 150_000
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dragged(kind: ShapeKind, to: Point, straight: bool) -> ShapeKind {
        let style = Style {
            color: BLACK,
            width: 4.0,
            dash: Dash::Solid,
            filled: false,
        };
        let mut shape = Shape { kind, style };
        shape.drag(to, straight);
        shape.kind
    }

    #[test]
    fn holding_shift_straightens() {
        let start = Point::new(10.0, 10.0);
        let ShapeKind::Line(_, end) =
            dragged(ShapeKind::Line(start, start), Point::new(50.0, 13.0), true)
        else {
            panic!("a line stays a line");
        };
        assert!((end.y - 10.0).abs() < 0.01 && end.x > 49.0);

        let square = dragged(ShapeKind::Box(start, start), Point::new(30.0, 5.0), true);
        assert_eq!(square, ShapeKind::Box(start, Point::new(30.0, -10.0)));
    }

    #[test]
    fn a_click_draws_a_dot_but_no_line() {
        let at = Point::new(5.0, 5.0);
        let style = Style {
            color: BLACK,
            width: 4.0,
            dash: Dash::Solid,
            filled: false,
        };
        let visible = |kind| Shape { kind, style }.is_visible();
        assert!(visible(ShapeKind::Pen(vec![at])));
        assert!(!visible(ShapeKind::Arrow(at, at)));
        assert!(!visible(ShapeKind::Text(at, " \n".into())));
    }

    fn shape(kind: ShapeKind) -> Shape {
        let style = Style {
            color: BLACK,
            width: 4.0,
            dash: Dash::Solid,
            filled: false,
        };
        Shape { kind, style }
    }

    #[test]
    fn a_shape_is_found_where_it_is_drawn_and_moves_whole() {
        let mut frame = shape(ShapeKind::Box(
            Point::new(10.0, 10.0),
            Point::new(90.0, 60.0),
        ));
        assert!(frame.is_near(Point::new(50.0, 13.0), 2.0));
        assert!(!frame.is_near(Point::new(50.0, 35.0), 2.0));
        assert!(frame.bounds().unwrap().contains(Point::new(50.0, 35.0)));
        frame.shift(100.0, 5.0);
        assert_eq!(
            frame.kind,
            ShapeKind::Box(Point::new(110.0, 15.0), Point::new(190.0, 65.0))
        );
    }

    #[test]
    fn a_corner_moves_while_the_opposite_one_stays() {
        let mut frame = shape(ShapeKind::Box(
            Point::new(10.0, 10.0),
            Point::new(90.0, 60.0),
        ));
        assert_eq!(frame.handles()[1], Point::new(90.0, 10.0));
        frame.resize(1, Point::new(50.0, 20.0), false);
        assert_eq!(
            frame.kind,
            ShapeKind::Box(Point::new(10.0, 20.0), Point::new(50.0, 60.0))
        );
        // With Shift it becomes a square.
        frame.resize(2, Point::new(40.0, 25.0), true);
        assert_eq!(
            frame.kind,
            ShapeKind::Box(Point::new(10.0, 20.0), Point::new(40.0, 50.0))
        );
    }

    #[test]
    fn a_picture_keeps_its_shape() {
        let picture = Frame::from_rgba(Size::new(2, 1), vec![0; 8]).unwrap();
        let (from, to) = (Point::new(0.0, 0.0), Point::new(100.0, 50.0));
        let mut picture = shape(ShapeKind::Picture(from, to, Arc::new(picture)));
        picture.resize(2, Point::new(60.0, 100.0), false);
        assert!(
            matches!(picture.kind, ShapeKind::Picture(_, to, _) if to == Point::new(200.0, 100.0))
        );
        assert!(picture.is_near(Point::new(100.0, 50.0), 0.0));
    }

    #[test]
    fn a_lens_stays_in_the_picture_beside_its_source() {
        let size = Size::new(400, 300);
        for (from, to) in [
            ((10.0, 10.0), (60.0, 40.0)),
            ((340.0, 250.0), (390.0, 290.0)),
        ] {
            let (from, to) = (Point::new(from.0, from.1), Point::new(to.0, to.1));
            let (a, b) = lens(from, to, size);
            assert!(a.x >= 0.0 && a.y >= 0.0 && b.x <= 400.0 && b.y <= 300.0);
            assert!(b.x < from.x || a.x > to.x);
            assert!(((b.x - a.x) / (to.x - from.x) - 2.5).abs() < 0.01);
        }
    }
}
