//! What is drawn over the pictures: the timeline with its parts and the
//! playhead, and the crop over the large picture.

use iced::{
    Color, Point, Rectangle, Renderer, Size, Theme, Vector, mouse,
    widget::canvas::{self, Action, Event, Frame, Geometry, Path},
};

use super::state::{Crop, Editor, Input, clock};
use crate::{
    theme::{INK, MUTED, PANEL, faded, signal},
    widgets::draw,
};

/// The height of the times above the pictures.
pub const RULER: f32 = 26.0;
/// The height of the pictures.
pub const TILES: f32 = 84.0;
/// Below the pictures, room for the playhead's time.
pub const BELOW: f32 = 12.0;
/// How far the pictures are from the sides, so the playhead fits at the ends.
pub const SIDE: f32 = 8.0;

#[derive(Default)]
pub struct Pointer {
    held: bool,
    /// Where the pointer is, along the timeline from 0 to 1.
    over: Option<f32>,
}

pub struct Timeline<'a>(pub &'a Editor);

impl canvas::Program<Input> for Timeline<'_> {
    type State = Pointer;

    fn update(
        &self,
        pointer: &mut Pointer,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<Action<Input>> {
        let along = |point: Point| {
            ((point.x - bounds.x - SIDE) / (bounds.width - 2.0 * SIDE)).clamp(0.0, 1.0)
        };
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let point = cursor.position_over(bounds)?;
                pointer.held = true;
                Some(Action::publish(Input::Seek(along(point))).and_capture())
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                pointer.over = cursor.position_over(bounds).map(along);
                match cursor.position() {
                    Some(point) if pointer.held => Some(Action::publish(Input::Seek(along(point)))),
                    _ => Some(Action::request_redraw()),
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                pointer.held = false;
                None
            }
            Event::Mouse(mouse::Event::CursorLeft) => {
                pointer.over = None;
                Some(Action::request_redraw())
            }
            _ => None,
        }
    }

    fn mouse_interaction(
        &self,
        pointer: &Pointer,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if pointer.held || cursor.is_over(bounds) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }

    fn draw(
        &self,
        pointer: &Pointer,
        renderer: &Renderer,
        _: &Theme,
        bounds: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<Geometry> {
        let editor = self.0;
        let mut frame = Frame::new(renderer, bounds.size());
        let width = bounds.width - 2.0 * SIDE;
        let x = |seconds: f32| SIDE + seconds / editor.length() * width;
        let top = RULER;
        ruler(&mut frame, editor.length(), width);

        let current = editor.current();
        for (index, part) in editor.parts().iter().enumerate() {
            let (left, right) = (x(part.from), x(part.to));
            let size = Size::new(right - left, TILES);
            if !part.kept {
                left_out(&mut frame, Point::new(left, top), size);
            }
            if index == current {
                // The part that is shown has a bright line on top.
                let line = Size::new(right - left, 3.0);
                let color = if part.kept { INK } else { faded(INK, 0.5) };
                frame.fill_rectangle(Point::new(left, top - 5.0), line, color);
            }
        }
        draw::outline(
            &mut frame,
            Point::new(SIDE, top),
            Size::new(width, TILES),
            faded(INK, 0.18),
            1.0,
        );
        for part in editor.parts().iter().skip(1) {
            split(&mut frame, x(part.from), top);
        }
        if let Some(over) = pointer.over.filter(|_| !pointer.held) {
            let at = SIDE + over * width;
            let from = Point::new(at, top);
            draw::line(
                &mut frame,
                from,
                from + Vector::new(0.0, TILES),
                faded(INK, 0.45),
                1.0,
            );
        }
        playhead(&mut frame, x(editor.place() * editor.length()));
        vec![frame.into_geometry()]
    }
}

/// Ticks and times, far enough apart to read.
fn ruler(frame: &mut Frame, length: f32, width: f32) {
    const STEPS: [f32; 10] = [0.5, 1.0, 2.0, 5.0, 10.0, 15.0, 30.0, 60.0, 120.0, 300.0];
    let per_second = width / length;
    let step = STEPS
        .into_iter()
        .find(|step| step * per_second >= 110.0)
        .unwrap_or(600.0);
    let small = step / 5.0;
    let mut tick = 0;
    loop {
        let seconds = tick as f32 * small;
        if seconds > length + 0.001 {
            break;
        }
        let x = SIDE + seconds * per_second;
        let large = tick % 5 == 0;
        let high = if large { 9.0 } else { 4.0 };
        let color = if large {
            faded(INK, 0.5)
        } else {
            faded(INK, 0.2)
        };
        draw::line(
            frame,
            Point::new(x, RULER - 8.0 - high),
            Point::new(x, RULER - 8.0),
            color,
            1.0,
        );
        if large && x + 60.0 < SIDE + width + 8.0 {
            draw::label(frame, short_clock(seconds), Point::new(x + 5.0, 0.0), MUTED);
        }
        tick += 1;
    }
}

/// Darkened, with red stripes, so it is clear it will not be in the file.
fn left_out(frame: &mut Frame, corner: Point, size: Size) {
    frame.fill_rectangle(corner, size, faded(PANEL, 0.78));
    let stripes = Path::new(|path| {
        let mut x = -size.height;
        while x < size.width {
            let (from, to) = (x.max(0.0), (x + size.height).min(size.width));
            path.move_to(corner + Vector::new(from, size.height - (from - x)));
            path.line_to(corner + Vector::new(to, size.height - (to - x)));
            x += 12.0;
        }
    });
    frame.stroke(
        &stripes,
        canvas::Stroke::default()
            .with_color(faded(signal(), 0.45))
            .with_width(1.5),
    );
    draw::outline(frame, corner, size, faded(signal(), 0.5), 1.0);
}

/// Where the video was split: a line with a small diamond above it.
fn split(frame: &mut Frame, x: f32, top: f32) {
    draw::line(
        frame,
        Point::new(x, top),
        Point::new(x, top + TILES),
        signal(),
        2.0,
    );
    let diamond = Path::new(|path| {
        path.move_to(Point::new(x, top - 9.0));
        path.line_to(Point::new(x + 5.0, top - 4.0));
        path.line_to(Point::new(x, top + 1.0));
        path.line_to(Point::new(x - 5.0, top - 4.0));
        path.close();
    });
    frame.fill(&diamond, signal());
}

fn playhead(frame: &mut Frame, x: f32) {
    let top = RULER - 6.0;
    let bottom = RULER + TILES + 4.0;
    frame.fill_rectangle(Point::new(x - 1.0, top), Size::new(2.0, bottom - top), INK);
    let head = Path::new(|path| {
        path.move_to(Point::new(x - 6.0, top - 2.0));
        path.line_to(Point::new(x + 6.0, top - 2.0));
        path.line_to(Point::new(x, top + 6.0));
        path.close();
    });
    frame.fill(&head, INK);
}

/// Minutes and seconds, without tenths when there are none.
fn short_clock(seconds: f32) -> String {
    let full = clock(seconds);
    full.strip_suffix(".0").map_or(full.clone(), str::to_owned)
}

/// The crop over the large picture.
pub struct Cropper<'a>(pub &'a Editor);

impl Cropper<'_> {
    /// Where the picture is drawn, as an image that fits.
    fn picture(&self, bounds: Size) -> Rectangle {
        let (width, height) = self.0.size;
        let (width, height) = (width.max(1) as f32, height.max(1) as f32);
        let scale = (bounds.width / width).min(bounds.height / height);
        let size = Size::new(width * scale, height * scale);
        let corner = Point::new(
            (bounds.width - size.width) / 2.0,
            (bounds.height - size.height) / 2.0,
        );
        Rectangle::new(corner, size)
    }
}

impl canvas::Program<Input> for Cropper<'_> {
    type State = bool;

    fn update(
        &self,
        held: &mut bool,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<Action<Input>> {
        if !self.0.cropping {
            *held = false;
            return None;
        }
        let picture = self.picture(bounds.size());
        let place = |point: Point| {
            let x = (point.x - bounds.x - picture.x) / picture.width;
            let y = (point.y - bounds.y - picture.y) / picture.height;
            (x.clamp(0.0, 1.0), y.clamp(0.0, 1.0))
        };
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let (x, y) = place(cursor.position_over(bounds)?);
                *held = true;
                Some(Action::publish(Input::CropFrom(x, y)).and_capture())
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) if *held => {
                let (x, y) = place(cursor.position()?);
                Some(Action::publish(Input::CropTo(x, y)))
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                *held = false;
                None
            }
            _ => None,
        }
    }

    fn mouse_interaction(
        &self,
        held: &bool,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if self.0.cropping && (*held || cursor.is_over(bounds)) {
            mouse::Interaction::Crosshair
        } else {
            mouse::Interaction::default()
        }
    }

    fn draw(
        &self,
        _: &bool,
        renderer: &Renderer,
        _: &Theme,
        bounds: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let picture = self.picture(bounds.size());
        let color = if self.0.cropping {
            signal()
        } else {
            faded(INK, 0.35)
        };
        draw::corners(
            &mut frame,
            picture.position(),
            picture.size(),
            18.0,
            color,
            2.0,
        );
        if let Some(crop) = self.0.crop() {
            let hole = area(picture, crop);
            draw::shade_around(
                &mut frame,
                picture,
                hole,
                Color {
                    a: 0.62,
                    ..Color::BLACK
                },
            );
            draw::outline(&mut frame, hole.position(), hole.size(), signal(), 2.0);
            if self.0.cropping {
                // Thirds, to help place it.
                for third in [1.0 / 3.0, 2.0 / 3.0] {
                    let x = hole.x + hole.width * third;
                    let y = hole.y + hole.height * third;
                    let faint = faded(INK, 0.25);
                    draw::line(
                        &mut frame,
                        Point::new(x, hole.y),
                        Point::new(x, hole.y + hole.height),
                        faint,
                        1.0,
                    );
                    draw::line(
                        &mut frame,
                        Point::new(hole.x, y),
                        Point::new(hole.x + hole.width, y),
                        faint,
                        1.0,
                    );
                }
            }
            let (width, height) = self.0.size;
            let pixels = format!(
                "{} × {}",
                ((crop.right - crop.left) * width as f32).round(),
                ((crop.bottom - crop.top) * height as f32).round()
            );
            let below = Point::new(
                hole.x,
                (hole.y + hole.height + 8.0).min(bounds.height - 18.0),
            );
            draw::label(&mut frame, pixels, below, INK);
        } else if self.0.cropping {
            let shade = Color {
                a: 0.35,
                ..Color::BLACK
            };
            frame.fill_rectangle(picture.position(), picture.size(), shade);
            let middle = Point::new(picture.x + 18.0, picture.y + 16.0);
            draw::label(
                &mut frame,
                "Drag over the picture to keep only that part",
                middle,
                INK,
            );
        }
        vec![frame.into_geometry()]
    }
}

fn area(picture: Rectangle, crop: Crop) -> Rectangle {
    Rectangle {
        x: picture.x + crop.left * picture.width,
        y: picture.y + crop.top * picture.height,
        width: (crop.right - crop.left) * picture.width,
        height: (crop.bottom - crop.top) * picture.height,
    }
}
