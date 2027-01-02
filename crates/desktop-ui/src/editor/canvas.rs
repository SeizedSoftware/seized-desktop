//! The screenshot's surface: shows the drawing and follows the pointer.

use desktop_annotate::{Bounds, Figure, Paint, Rgba, Segment, Shape, ShapeKind, text_width};
use desktop_core::Area;
use iced::{
    Color, Event, Point, Rectangle, Renderer, Size, Theme, Vector, keyboard, mouse,
    widget::canvas::{self, Frame, Geometry, LineCap, LineJoin, Path, Stroke},
};

use super::{
    palette::Tool,
    state::{Action, Editor, Input},
    viewport::Viewport,
};
use crate::{
    theme::{INK, PANEL, faded, signal},
    widgets::draw,
};

pub struct Paper<'a> {
    pub editor: &'a Editor,
    pub viewport: Viewport,
}

/// What the canvas itself has to remember between events.
#[derive(Default)]
pub struct Pointer {
    pressed: bool,
    shift: bool,
}

impl canvas::Program<Input> for Paper<'_> {
    type State = Pointer;

    fn update(
        &self,
        pointer: &mut Pointer,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<canvas::Action<Input>> {
        let input = match event {
            Event::Keyboard(keyboard::Event::ModifiersChanged(modifiers)) => {
                pointer.shift = modifiers.shift();
                return None;
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let place = cursor.position_in(bounds)?;
                if !self.viewport.area().contains(place) {
                    return None;
                }
                pointer.pressed = true;
                Input::Press(self.viewport.to_pixel(place))
            }
            Event::Mouse(mouse::Event::CursorMoved { position }) if pointer.pressed => {
                let place = *position - Vector::new(bounds.x, bounds.y);
                Input::Drag {
                    to: self.viewport.to_pixel(place),
                    straight: pointer.shift,
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if pointer.pressed => {
                pointer.pressed = false;
                Input::Release
            }
            _ => return None,
        };
        Some(canvas::Action::publish(input))
    }

    fn draw(
        &self,
        _: &Pointer,
        renderer: &Renderer,
        _: &Theme,
        bounds: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let area = self.viewport.area();
        frame.with_clip(area, |frame| {
            if let Action::Typing(shape) = self.editor.action()
                && let ShapeKind::Text(at, content) = &shape.kind
            {
                self.caret(frame, *at, content, shape.style.text_size());
            }
            if let Some(crop) = self.crop() {
                self.shade_outside(frame, crop);
            }
        });
        if let Some(bounds) = self.editor.selected().and_then(Shape::bounds) {
            let pixel = |x, y| self.viewport.to_screen(desktop_annotate::Point::new(x, y));
            let corner = pixel(bounds.left, bounds.top) - Vector::new(6.0, 6.0);
            let end = pixel(bounds.right, bounds.bottom) + Vector::new(6.0, 6.0);
            let size = Size::new(end.x - corner.x, end.y - corner.y);
            draw::outline(&mut frame, corner, size, faded(PANEL, 0.7), 3.0);
            draw::outline(&mut frame, corner, size, INK, 1.0);
            let handles = self.editor.selected().map(Shape::handles);
            for handle in handles.unwrap_or_default() {
                let corner = self.viewport.to_screen(handle) - Vector::new(5.0, 5.0);
                let size = Size::new(10.0, 10.0);
                frame.fill_rectangle(corner, size, signal());
                draw::outline(&mut frame, corner, size, PANEL, 1.5);
            }
        }
        draw::outline(
            &mut frame,
            area.position(),
            area.size(),
            faded(INK, 0.3),
            1.0,
        );
        vec![frame.into_geometry()]
    }

    fn mouse_interaction(
        &self,
        pointer: &Pointer,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        let over = cursor
            .position_in(bounds)
            .is_some_and(|place| self.viewport.area().contains(place));
        match self.editor.tool() {
            _ if !over && !pointer.pressed => mouse::Interaction::default(),
            Tool::Text | Tool::MarkText => mouse::Interaction::Text,
            Tool::Select => mouse::Interaction::Grab,
            _ => mouse::Interaction::Crosshair,
        }
    }
}

impl Paper<'_> {
    fn caret(&self, frame: &mut Frame, at: desktop_annotate::Point, content: &str, size: f32) {
        let lines = content.split('\n');
        let last = lines.clone().next_back().unwrap_or_default();
        let row = lines.count().saturating_sub(1) as f32;
        let top = self.viewport.to_screen(desktop_annotate::Point::new(
            at.x + text_width(last, size),
            at.y + (row * 1.3 + 0.1) * size,
        ));
        let height = size * 1.1 * self.viewport.zoom();
        // Light on dark on light, to show on any background.
        frame.fill_rectangle(
            top - Vector::new(1.0, 0.0),
            Size::new(4.0, height),
            faded(Color::BLACK, 0.7),
        );
        frame.fill_rectangle(top, Size::new(2.0, height), INK);
    }

    /// The part that is kept, also while it is being dragged.
    fn crop(&self) -> Option<Area> {
        match self.editor.action() {
            Action::Cropping(from, to) => Bounds::between(*from, *to).pixels(self.editor.size()),
            _ => self.editor.drawing().crop,
        }
    }

    fn shade_outside(&self, frame: &mut Frame, crop: Area) {
        let pixel = |x: u32, y: u32| {
            self.viewport
                .to_screen(desktop_annotate::Point::new(x as f32, y as f32))
        };
        let corner = pixel(crop.x, crop.y);
        let end = pixel(crop.x + crop.width, crop.y + crop.height);
        let size = Size::new(end.x - corner.x, end.y - corner.y);
        draw::shade_around(
            frame,
            self.viewport.area(),
            Rectangle::new(corner, size),
            faded(PANEL, 0.82),
        );
        let arm = (size.width.min(size.height) / 3.0).min(18.0);
        draw::corners(frame, corner, size, arm, signal(), 3.0);
    }
}

/// Figures on the screenshot, below what the user is doing.
pub struct Sheet {
    pub figures: Vec<Figure>,
    pub viewport: Viewport,
}

impl<Message> canvas::Program<Message> for Sheet {
    type State = ();

    fn draw(
        &self,
        (): &(),
        renderer: &Renderer,
        _: &Theme,
        bounds: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        // Shapes may stick out of the screenshot. The file cuts them off there,
        // so the preview does too.
        frame.with_clip(self.viewport.area(), |frame| {
            let place = |pixel| self.viewport.to_screen(pixel);
            paint(frame, &self.figures, place, self.viewport.zoom());
        });
        vec![frame.into_geometry()]
    }
}

/// Paints figures on any canvas, such as a screenshot or a toolbar icon.
pub fn paint(
    frame: &mut Frame,
    figures: &[Figure],
    place: impl Fn(desktop_annotate::Point) -> Point,
    zoom: f32,
) {
    for figure in figures {
        let path = Path::new(|path| {
            for segment in &figure.outline {
                match *segment {
                    Segment::Move(p) => path.move_to(place(p)),
                    Segment::Line(p) => path.line_to(place(p)),
                    Segment::Quad(a, p) => path.quadratic_curve_to(place(a), place(p)),
                    Segment::Cubic(a, b, p) => path.bezier_curve_to(place(a), place(b), place(p)),
                    Segment::Close => path.close(),
                }
            }
        });
        let color = color(figure.color);
        let (width, line_cap) = match figure.paint {
            Paint::Fill | Paint::Erase => {
                frame.fill(&path, color);
                continue;
            }
            Paint::Stroke(width) => (width, LineCap::Round),
            Paint::Marker(width) => (width, LineCap::Butt),
        };
        let stroke = Stroke {
            line_cap,
            line_join: LineJoin::Round,
            ..Stroke::default().with_color(color).with_width(width * zoom)
        };
        frame.stroke(&path, stroke);
    }
}

pub fn color(Rgba(red, green, blue, alpha): Rgba) -> Color {
    Color::from_rgba8(red, green, blue, f32::from(alpha) / 255.0)
}
