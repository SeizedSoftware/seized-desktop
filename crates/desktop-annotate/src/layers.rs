//! Puts all shapes together in the order in which they are painted.

use std::sync::Arc;

use desktop_core::{Area, Frame, Size};

use crate::{
    Rgba,
    figure::{Figure, Paint, Segment},
    geometry::{Bounds, Point},
    shape::{BLACK, Shape, ShapeKind, rectangle},
};

/// Something to paint at once.
#[derive(Debug, Clone, PartialEq)]
pub enum Layer {
    Figures(Vec<Figure>),
    /// Another picture, stretched to fit.
    Picture(Arc<Frame>, Bounds),
    /// A part of the screenshot itself, stretched to fit.
    Zoom(Area, Bounds),
}

/// What to paint for these shapes, bottom first. `size` is that of the
/// screenshot.
pub fn layers<'a>(shapes: impl IntoIterator<Item = &'a Shape>, size: Size) -> Vec<Layer> {
    let shapes: Vec<_> = shapes.into_iter().collect();
    let spots: Vec<_> = shapes
        .iter()
        .filter_map(|shape| match shape.kind {
            ShapeKind::Spotlight(from, to) => Bounds::between(from, to).pixels(size),
            _ => None,
        })
        .collect();
    let mut layers = Vec::new();
    if !spots.is_empty() {
        // Below the rest: an arrow to a spot stays light.
        layers.push(Layer::Figures(vec![Figure {
            outline: around(&spots, size),
            paint: Paint::Fill,
            color: Rgba(0, 0, 0, 150),
        }]));
    }
    for shape in &shapes {
        let mut figures = Vec::new();
        match &shape.kind {
            ShapeKind::Picture(from, to, picture) => {
                let place = Bounds::between(*from, *to);
                layers.push(Layer::Picture(Arc::clone(picture), place));
            }
            ShapeKind::Magnify { from, to, lens } => {
                let Some(source) = Bounds::between(*from, *to).pixels(size) else {
                    continue;
                };
                let lens = Bounds::between(lens.0, lens.1);
                layers.push(Layer::Zoom(source, lens));
                // What is erased anywhere must not come back in a lens.
                figures
                    .extend(erased(&shapes, size).filter_map(|area| enlarged(area, source, lens)));
            }
            _ => {}
        }
        figures.extend(shape.figures());
        match layers.last_mut() {
            _ if figures.is_empty() => {}
            Some(Layer::Figures(last)) => last.append(&mut figures),
            _ => layers.push(Layer::Figures(figures)),
        }
    }
    layers
}

/// Every part of the screenshot that nobody may see.
pub(crate) fn erased<'a>(shapes: &'a [&Shape], size: Size) -> impl Iterator<Item = Area> + 'a {
    shapes.iter().filter_map(move |shape| match shape.kind {
        ShapeKind::Redact(from, to) => Bounds::between(from, to).pixels(size),
        _ => None,
    })
}

/// A black box where a lens would show `area`.
fn enlarged(area: Area, source: Area, lens: Bounds) -> Option<Figure> {
    let left = area.x.max(source.x);
    let top = area.y.max(source.y);
    let right = (area.x + area.width).min(source.x + source.width);
    let bottom = (area.y + area.height).min(source.y + source.height);
    if left >= right || top >= bottom {
        return None;
    }
    let across = (lens.right - lens.left) / source.width as f32;
    let down = (lens.bottom - lens.top) / source.height as f32;
    let place = |x: u32, y: u32| {
        Point::new(
            lens.left + (x - source.x) as f32 * across,
            lens.top + (y - source.y) as f32 * down,
        )
    };
    Some(Figure {
        outline: rectangle(Bounds::between(place(left, top), place(right, bottom))),
        paint: Paint::Fill,
        color: BLACK,
    })
}

/// Everything except the spots, as boxes that do not overlap.
fn around(spots: &[Area], size: Size) -> Vec<Segment> {
    let mut rows: Vec<u32> = spots
        .iter()
        .flat_map(|spot| [spot.y, spot.y + spot.height])
        .chain([0, size.height])
        .collect();
    rows.sort_unstable();
    rows.dedup();
    let mut outline = Vec::new();
    for pair in rows.windows(2) {
        let (top, bottom) = (pair[0], pair[1]);
        let mut here: Vec<_> = spots
            .iter()
            .filter(|spot| spot.y <= top && spot.y + spot.height >= bottom)
            .map(|spot| (spot.x, spot.x + spot.width))
            .chain([(size.width, size.width)])
            .collect();
        here.sort_unstable();
        let mut left = 0;
        for (start, end) in here {
            if start > left {
                outline.extend(rectangle(Bounds {
                    left: left as f32,
                    top: top as f32,
                    right: start as f32,
                    bottom: bottom as f32,
                }));
            }
            left = left.max(end);
        }
    }
    outline
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Dash, Style, figure};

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
    fn spotlights_that_overlap_stay_light() {
        let spot = |x: f32| {
            let from = Point::new(x, 10.0);
            shape(ShapeKind::Spotlight(from, Point::new(x + 20.0, 30.0)))
        };
        let spots = [spot(10.0), spot(20.0)];
        let [Layer::Figures(shade)] = &layers(&spots, Size::new(100, 50))[..] else {
            panic!("one layer");
        };
        let parts = figure::flatten(&shade[0].outline);
        let is_dim = |x: f32, y: f32| {
            parts.iter().any(|part| {
                let bounds = Bounds::between(part[0], part[2]);
                bounds.contains(Point::new(x, y))
            })
        };
        assert!(!is_dim(25.0, 20.0) && !is_dim(35.0, 20.0) && !is_dim(12.0, 12.0));
        assert!(is_dim(5.0, 20.0) && is_dim(50.0, 20.0) && is_dim(25.0, 40.0));
    }

    #[test]
    fn pictures_stay_between_the_shapes_around_them() {
        let (a, b) = (Point::new(1.0, 1.0), Point::new(30.0, 20.0));
        let picture = Arc::new(Frame::from_rgba(Size::new(1, 1), vec![0; 4]).unwrap());
        let line = || shape(ShapeKind::Line(a, b));
        let shapes = [
            line(),
            line(),
            shape(ShapeKind::Picture(a, b, picture)),
            line(),
        ];
        let layers = layers(&shapes, Size::new(100, 50));
        assert!(matches!(&layers[..],
            [Layer::Figures(below), Layer::Picture(..), Layer::Figures(above)]
                if below.len() == 2 && above.len() == 1));
    }
}
