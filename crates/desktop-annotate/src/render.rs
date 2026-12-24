//! Puts a drawing into the pixels of a screenshot.

use desktop_core::{Frame, FrameError, Size};
use tiny_skia::{
    Color, ColorU8, FillRule, FilterQuality, LineCap, LineJoin, Paint as Ink, PathBuilder, Pixmap,
    PixmapPaint, PremultipliedColorU8, Stroke, Transform,
};

use crate::{
    Rgba,
    drawing::Drawing,
    figure::{Figure, Paint, Segment},
    geometry::{Bounds, Point},
    layers::{self, Layer, layers},
    shape::Shape,
};

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum RenderError {
    #[error("the screenshot is too large to draw on")]
    TooLarge,
    #[error(transparent)]
    Frame(#[from] FrameError),
}

/// The finished picture. The result holds nothing of what was redacted or cut
/// off.
pub fn render(frame: &Frame, drawing: &Drawing) -> Result<Frame, RenderError> {
    let drawn = if drawing.shapes.is_empty() {
        frame.clone()
    } else {
        draw(frame, drawing)?
    };
    let kept = match drawing.crop {
        Some(area) => drawn.crop(area)?,
        None => drawn,
    };
    Ok(match drawing.backdrop {
        Some(backdrop) => backdrop.put_behind(&kept)?,
        None => kept,
    })
}

fn draw(frame: &Frame, drawing: &Drawing) -> Result<Frame, RenderError> {
    let size = frame.size();
    let mut canvas = pixmap(frame)?;

    let shapes: Vec<_> = drawing.shapes.iter().collect();
    let mut clean = None;
    for layer in layers(&drawing.shapes, size) {
        match layer {
            Layer::Figures(figures) => {
                for figure in &figures {
                    paint(&mut canvas, figure, size);
                }
            }
            Layer::Picture(picture, place) => {
                stretch(&mut canvas, &pixmap(&picture)?, place);
            }
            Layer::Zoom(source, place) => {
                // Without what is erased, or it would shine through at the edge
                // when the pixels are blended.
                let clean = match &mut clean {
                    Some(clean) => clean,
                    none => none.insert(erase(frame, &shapes)?),
                };
                stretch(&mut canvas, &pixmap(&clean.crop(source)?)?, place);
            }
        }
    }

    let pixels = canvas
        .pixels()
        .iter()
        .flat_map(|pixel| {
            let color = pixel.demultiply();
            [color.red(), color.green(), color.blue(), color.alpha()]
        })
        .collect();
    Ok(Frame::from_rgba(size, pixels)?)
}

fn pixmap(frame: &Frame) -> Result<Pixmap, RenderError> {
    let size = frame.size();
    let mut pixmap = Pixmap::new(size.width, size.height).ok_or(RenderError::TooLarge)?;
    let (source, _) = frame.pixels().as_chunks::<4>();
    for (pixel, [red, green, blue, alpha]) in pixmap.pixels_mut().iter_mut().zip(source) {
        *pixel = ColorU8::from_rgba(*red, *green, *blue, *alpha).premultiply();
    }
    Ok(pixmap)
}

/// The screenshot with black where the shapes erase it.
fn erase(frame: &Frame, shapes: &[&Shape]) -> Result<Frame, FrameError> {
    let size = frame.size();
    let mut pixels = frame.pixels().to_vec();
    for area in layers::erased(shapes, size) {
        let rows = pixels.chunks_exact_mut(size.width as usize * 4);
        for row in rows.skip(area.y as usize).take(area.height as usize) {
            let row = &mut row[area.x as usize * 4..(area.x + area.width) as usize * 4];
            for pixel in row.as_chunks_mut::<4>().0 {
                *pixel = [0, 0, 0, 255];
            }
        }
    }
    Frame::from_rgba(size, pixels)
}

/// Draws a picture in a box.
fn stretch(canvas: &mut Pixmap, picture: &Pixmap, place: Bounds) {
    let (width, height) = (place.right - place.left, place.bottom - place.top);
    if width < 1.0 || height < 1.0 {
        return;
    }
    // Blending looks at four pixels, so more than that have to be joined first.
    let mut smaller = None;
    loop {
        let picture = smaller.as_ref().unwrap_or(picture);
        let is_large =
            picture.width() as f32 > width * 2.0 && picture.height() as f32 > height * 2.0;
        match halved(picture).filter(|_| is_large) {
            Some(half) => smaller = Some(half),
            None => break,
        }
    }
    let picture = smaller.as_ref().unwrap_or(picture);
    let transform = Transform::from_row(
        width / picture.width() as f32,
        0.0,
        0.0,
        height / picture.height() as f32,
        place.left,
        place.top,
    );
    let ink = PixmapPaint {
        quality: FilterQuality::Bilinear,
        ..PixmapPaint::default()
    };
    canvas.draw_pixmap(0, 0, picture.as_ref(), &ink, transform, None);
}

/// Every four pixels become one.
fn halved(picture: &Pixmap) -> Option<Pixmap> {
    let mut half = Pixmap::new(picture.width() / 2, picture.height() / 2)?;
    let (width, source) = (picture.width() as usize, picture.data());
    let row = half.width() as usize;
    for (place, pixel) in half
        .data_mut()
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .enumerate()
    {
        let at = (place / row * 2 * width + place % row * 2) * 4;
        for (side, value) in pixel.iter_mut().enumerate() {
            let four = [at, at + 4, at + width * 4, at + width * 4 + 4];
            let sum: u16 = four.iter().map(|at| u16::from(source[at + side])).sum();
            *value = (sum / 4) as u8;
        }
    }
    Some(half)
}

/// Overwrites pixels instead of painting over them, so not a trace of them is
/// left, not even along a soft edge.
fn redact(canvas: &mut Pixmap, bounds: Bounds, size: Size) {
    let Some(area) = bounds.pixels(size) else {
        return;
    };
    let black: PremultipliedColorU8 = ColorU8::from_rgba(0, 0, 0, 255).premultiply();
    for row in canvas
        .pixels_mut()
        .chunks_exact_mut(size.width as usize)
        .skip(area.y as usize)
        .take(area.height as usize)
    {
        row[area.x as usize..(area.x + area.width) as usize].fill(black);
    }
}

fn paint(canvas: &mut Pixmap, figure: &Figure, size: Size) {
    let mut builder = PathBuilder::new();
    for segment in &figure.outline {
        match *segment {
            Segment::Move(p) => builder.move_to(p.x, p.y),
            Segment::Line(p) => builder.line_to(p.x, p.y),
            Segment::Quad(a, p) => builder.quad_to(a.x, a.y, p.x, p.y),
            Segment::Cubic(a, b, p) => builder.cubic_to(a.x, a.y, b.x, b.y, p.x, p.y),
            Segment::Close => builder.close(),
        }
    }
    // `None` for an outline without any length, which shows nothing.
    let Some(path) = builder.finish() else {
        return;
    };
    if figure.paint == Paint::Erase {
        let bounds = path.bounds();
        let corner = |x, y| Point::new(x, y);
        let (from, to) = (
            corner(bounds.left(), bounds.top()),
            corner(bounds.right(), bounds.bottom()),
        );
        redact(canvas, Bounds::between(from, to), size);
        return;
    }
    let Rgba(red, green, blue, alpha) = figure.color;
    let mut ink = Ink::default();
    ink.set_color(Color::from_rgba8(red, green, blue, alpha));
    ink.anti_alias = true;

    let (width, line_cap) = match figure.paint {
        Paint::Fill | Paint::Erase => {
            canvas.fill_path(&path, &ink, FillRule::Winding, Transform::identity(), None);
            return;
        }
        Paint::Stroke(width) => (width, LineCap::Round),
        Paint::Marker(width) => (width, LineCap::Butt),
    };
    let stroke = Stroke {
        width,
        line_cap,
        line_join: LineJoin::Round,
        ..Stroke::default()
    };
    canvas.stroke_path(&path, &ink, &stroke, Transform::identity(), None);
}

#[cfg(test)]
mod tests {
    use desktop_core::Area;

    use super::*;
    use std::sync::Arc;

    use crate::{Dash, ShapeKind, Style};

    const RED: Rgba = Rgba(255, 0, 0, 255);

    /// Noise, so that any trace of the original is recognisable.
    fn noise(seed: u8) -> Frame {
        let pixels = (0..40 * 30_u32)
            .flat_map(|n| {
                let value = (n.wrapping_mul(97) >> 2) as u8 ^ seed;
                [value, value.wrapping_add(50), value.wrapping_mul(3), 255]
            })
            .collect();
        Frame::from_rgba(Size::new(40, 30), pixels).unwrap()
    }

    fn drawing(kinds: impl IntoIterator<Item = ShapeKind>) -> Drawing {
        let style = Style {
            color: RED,
            width: 3.0,
            dash: Dash::Solid,
            filled: false,
        };
        Drawing {
            shapes: kinds
                .into_iter()
                .map(|kind| Shape { kind, style })
                .collect(),
            crop: None,
            backdrop: None,
        }
    }

    #[test]
    fn redaction_leaves_nothing_of_the_original() {
        let redact = ShapeKind::Redact(Point::new(20.6, 18.2), Point::new(5.4, 7.9));
        let drawing = Drawing {
            // Exactly the pixels the box touches.
            crop: Some(Area {
                x: 5,
                y: 7,
                width: 16,
                height: 12,
            }),
            ..drawing([redact])
        };
        let one = render(&noise(0), &drawing).unwrap();
        let other = render(&noise(201), &drawing).unwrap();
        assert_eq!(one, other);
        assert!(
            one.pixels()
                .as_chunks::<4>()
                .0
                .iter()
                .all(|p| *p == [0, 0, 0, 255])
        );
    }

    #[test]
    fn redaction_leaves_the_rest_alone() {
        let before = noise(0);
        let redact = ShapeKind::Redact(Point::new(5.0, 7.0), Point::new(21.0, 19.0));
        let after = render(&before, &drawing([redact])).unwrap();
        for (x, y) in [(4, 7), (5, 6), (21, 18), (20, 19)] {
            assert_eq!(after.pixel(x, y), before.pixel(x, y));
        }
    }

    #[test]
    fn shapes_are_drawn_in_order() {
        let across = |y| (Point::new(0.0, y), Point::new(40.0, y));
        let (from, to) = across(10.0);
        let line = ShapeKind::Line(from, to);
        let redact = ShapeKind::Redact(Point::new(0.0, 0.0), Point::new(40.0, 30.0));
        let pixel = |kinds: [ShapeKind; 2]| {
            let frame = render(&noise(0), &drawing(kinds)).unwrap();
            frame.pixel(20, 10).unwrap()
        };
        assert_eq!(pixel([redact.clone(), line.clone()]), [255, 0, 0, 255]);
        assert_eq!(pixel([line, redact]), [0, 0, 0, 255]);
    }

    #[test]
    fn every_kind_of_shape_leaves_a_mark() {
        let (a, b) = (Point::new(8.0, 8.0), Point::new(30.0, 22.0));
        let before = noise(0);
        for kind in [
            ShapeKind::Pen(vec![a]),
            ShapeKind::Pen(vec![a, Point::new(15.0, 20.0), b]),
            ShapeKind::Highlight(vec![a, b]),
            ShapeKind::Line(a, b),
            ShapeKind::Arrow(a, b),
            ShapeKind::Box(a, b),
            ShapeKind::Oval(a, b),
            ShapeKind::Text(a, "Hi".into()),
            ShapeKind::Number(a, 12),
            ShapeKind::Redact(a, b),
            ShapeKind::Mark(a, b, vec![Bounds::between(a, b)]),
            ShapeKind::Spotlight(a, b),
            ShapeKind::Picture(a, b, Arc::new(noise(9))),
            ShapeKind::Magnify {
                from: a,
                to: b,
                lens: (Point::new(20.0, 2.0), Point::new(38.0, 20.0)),
            },
        ] {
            let after = render(&before, &drawing([kind.clone()])).unwrap();
            assert_ne!(after, before, "{kind:?}");
        }
    }

    #[test]
    fn dashes_leave_gaps_and_a_filled_box_has_an_inside() {
        let (a, b) = (Point::new(2.0, 15.0), Point::new(38.0, 15.0));
        let mut dashes = drawing([ShapeKind::Line(a, b)]);
        dashes.shapes[0].style.dash = Dash::Dashed;
        let before = noise(0);
        let after = render(&before, &dashes).unwrap();
        let drawn = (4..36).filter(|x| after.pixel(*x, 15) != before.pixel(*x, 15));
        assert!((8..28).contains(&drawn.count()));

        let mut filled = drawing([ShapeKind::Box(Point::new(5.0, 5.0), Point::new(35.0, 25.0))]);
        assert_eq!(
            render(&before, &filled).unwrap().pixel(20, 15),
            before.pixel(20, 15)
        );
        filled.shapes[0].style.filled = true;
        assert_ne!(
            render(&before, &filled).unwrap().pixel(20, 15),
            before.pixel(20, 15)
        );
    }

    #[test]
    fn a_lens_shows_nothing_of_what_is_erased() {
        let (from, to) = (Point::new(2.0, 2.0), Point::new(10.0, 10.0));
        let lens = (Point::new(15.0, 2.0), Point::new(39.0, 26.0));
        let secret = ShapeKind::Redact(Point::new(5.0, 2.0), Point::new(10.0, 10.0));
        // Also when the lens is there first.
        let drawing = drawing([ShapeKind::Magnify { from, to, lens }, secret]);
        let part = |frame: Frame| {
            let area = Area {
                x: 24,
                y: 4,
                width: 13,
                height: 20,
            };
            frame.crop(area).unwrap()
        };
        let one = part(render(&noise(1), &drawing).unwrap());
        assert_eq!(one, part(render(&noise(2), &drawing).unwrap()));
        assert_eq!(one.pixel(5, 5), Some([0, 0, 0, 255]));
    }

    #[test]
    fn an_empty_drawing_changes_nothing() {
        assert_eq!(render(&noise(0), &Drawing::default()).unwrap(), noise(0));
    }
}
