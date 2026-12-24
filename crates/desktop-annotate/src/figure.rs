use crate::{Rgba, geometry::Point};

/// One step of an outline.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Segment {
    Move(Point),
    Line(Point),
    /// A curve: its control point, then its end.
    Quad(Point, Point),
    /// A curve: its two control points, then its end.
    Cubic(Point, Point, Point),
    Close,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Paint {
    Fill,
    /// A box that leaves nothing of what is under it.
    Erase,
    /// A line with round ends and corners.
    Stroke(f32),
    /// A line with flat ends.
    Marker(f32),
}

impl Paint {
    /// How far it sticks out beside the outline.
    pub(crate) fn reach(self) -> f32 {
        match self {
            Self::Fill | Self::Erase => 0.0,
            Self::Stroke(width) | Self::Marker(width) => width / 2.0,
        }
    }
}

/// An outline and how to paint it. Every shape is made of these.
#[derive(Debug, Clone, PartialEq)]
pub struct Figure {
    pub outline: Vec<Segment>,
    pub paint: Paint,
    pub color: Rgba,
}

/// Straight lines from point to point.
pub(crate) fn polyline(points: &[Point], closed: bool) -> Vec<Segment> {
    let mut outline = Vec::with_capacity(points.len() + 1);
    for (index, point) in points.iter().enumerate() {
        outline.push(if index == 0 {
            Segment::Move(*point)
        } else {
            Segment::Line(*point)
        });
    }
    if closed {
        outline.push(Segment::Close);
    }
    outline
}

/// A flowing line through hand-drawn points.
pub(crate) fn smooth(points: &[Point]) -> Vec<Segment> {
    let (Some(first), Some(last)) = (points.first(), points.last()) else {
        return Vec::new();
    };
    let mut outline = vec![Segment::Move(*first)];
    if points.len() > 2 {
        // Curve to the middle of each pair, so the line has no corners.
        for pair in points[1..].windows(2) {
            outline.push(Segment::Quad(pair[0], pair[0].middle(pair[1])));
        }
    }
    outline.push(Segment::Line(*last));
    outline
}

pub(crate) fn oval(center: Point, across: f32, down: f32) -> Vec<Segment> {
    // The usual constant for drawing a quarter circle with a cubic curve.
    const K: f32 = 0.552_284_8;
    let at = |x: f32, y: f32| Point::new(center.x + x * across, center.y + y * down);
    vec![
        Segment::Move(at(1.0, 0.0)),
        Segment::Cubic(at(1.0, K), at(K, 1.0), at(0.0, 1.0)),
        Segment::Cubic(at(-K, 1.0), at(-1.0, K), at(-1.0, 0.0)),
        Segment::Cubic(at(-1.0, -K), at(-K, -1.0), at(0.0, -1.0)),
        Segment::Cubic(at(K, -1.0), at(1.0, -K), at(1.0, 0.0)),
        Segment::Close,
    ]
}

/// The outline as straight lines. Each part is a list of points.
pub(crate) fn flatten(outline: &[Segment]) -> Vec<Vec<Point>> {
    const STEPS: u16 = 16;
    let mut parts: Vec<Vec<Point>> = Vec::new();
    for segment in outline {
        if let Segment::Move(point) = segment {
            parts.push(vec![*point]);
            continue;
        }
        let Some(part) = parts.last_mut() else {
            continue;
        };
        let (Some(first), Some(last)) = (part.first().copied(), part.last().copied()) else {
            continue;
        };
        let mut curve = |at: &dyn Fn(f32) -> Point| {
            part.extend((1..=STEPS).map(|step| at(f32::from(step) / f32::from(STEPS))));
        };
        match *segment {
            Segment::Move(_) => {}
            Segment::Line(point) => part.push(point),
            Segment::Quad(a, end) => curve(&|t| {
                let (from, to) = (last.between(a, t), a.between(end, t));
                from.between(to, t)
            }),
            Segment::Cubic(a, b, end) => curve(&|t| {
                let (one, two, three) = (last.between(a, t), a.between(b, t), b.between(end, t));
                one.between(two, t).between(two.between(three, t), t)
            }),
            Segment::Close => part.push(first),
        }
    }
    parts
}

/// Cuts an outline into dashes. They are stretched a little to fit: an open line
/// ends with a whole dash, and a closed one has no seam.
pub(crate) fn dashed(outline: &[Segment], dash: f32, gap: f32) -> Vec<Segment> {
    let is_closed = matches!(outline.last(), Some(Segment::Close));
    let mut pieces = Vec::new();
    for part in flatten(outline) {
        let length: f32 = part.windows(2).map(|pair| pair[0].distance(pair[1])).sum();
        let extra = if is_closed { 0.0 } else { gap };
        let count = ((length + extra) / (dash + gap)).round().max(1.0);
        let stretch = length / (count * (dash + gap) - extra);
        let (dash, gap) = (dash * stretch, gap * stretch);
        if !stretch.is_finite() || dash + gap < 0.1 {
            continue;
        }
        let mut is_drawn = true;
        let mut left = dash;
        pieces.extend(part.first().map(|start| Segment::Move(*start)));
        for pair in part.windows(2) {
            let (mut at, end) = (pair[0], pair[1]);
            loop {
                let rest = at.distance(end);
                if rest <= left {
                    left -= rest;
                    if is_drawn {
                        pieces.push(Segment::Line(end));
                    }
                    break;
                }
                at = at.between(end, left / rest);
                pieces.push(if is_drawn {
                    Segment::Line(at)
                } else {
                    Segment::Move(at)
                });
                is_drawn = !is_drawn;
                left = if is_drawn { dash } else { gap };
            }
        }
    }
    pieces
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dashes_fit_the_line_and_go_around_corners() {
        let points = [(0.0, 0.0), (50.0, 0.0), (50.0, 40.0), (0.0, 40.0)];
        let points = points.map(|(x, y)| Point::new(x, y));
        let count = |pieces: &[Segment]| {
            let starts = pieces.iter().filter(|one| matches!(one, Segment::Move(_)));
            starts.count()
        };
        let line = dashed(&polyline(&points[..2], false), 10.0, 10.0);
        assert_eq!(count(&line), 3);
        assert!(matches!(line.last(), Some(Segment::Line(end)) if end.distance(points[1]) < 0.01));
        // 180 long, so nine of 20. The last one may leave an empty start.
        let closed = dashed(&polyline(&points, true), 12.0, 8.0);
        assert!((9..=10).contains(&count(&closed)));
        assert!(closed.contains(&Segment::Line(points[1])) || closed.len() > 18);
        assert!(dashed(&polyline(&[points[0]], false), 5.0, 5.0).len() < 2);
    }
}
