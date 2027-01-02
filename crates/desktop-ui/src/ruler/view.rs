//! Draws the measuring lines and the size.

use iced::{
    Event, Point, Rectangle, Renderer, Size, Theme, Vector, mouse,
    widget::canvas::{self, Action, Frame, Geometry},
};

use super::state::{Input, Measured, Ruler, write};
use crate::{
    eyedropper::Still,
    theme::{INK, MUTED, PANEL, faded, signal, size},
    widgets::draw,
};

const HINT: &str = "Click copies    Drag around something    Esc";

pub struct View<'a> {
    pub ruler: &'a Ruler,
    pub stills: &'a [Still],
    /// The monitor this is drawn on.
    pub index: usize,
}

impl canvas::Program<Input> for View<'_> {
    type State = ();

    fn update(
        &self,
        (): &mut (),
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<Action<Input>> {
        let Event::Mouse(event) = event else {
            return None;
        };
        let input = match event {
            mouse::Event::ButtonReleased(mouse::Button::Left) => Input::Release,
            mouse::Event::ButtonPressed(mouse::Button::Left) => {
                cursor.position_in(bounds)?;
                Input::Press
            }
            mouse::Event::CursorMoved { .. } | mouse::Event::CursorEntered => {
                Input::Move(self.index, cursor.position_in(bounds)?)
            }
            _ => return None,
        };
        Some(Action::publish(input))
    }

    fn draw(
        &self,
        (): &(),
        renderer: &Renderer,
        _: &Theme,
        bounds: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let on_this = |monitor: usize| monitor == self.index;
        if let Some((_, x, y)) = self.ruler.pointer.filter(|at| on_this(at.0))
            && let Some(measured) = self.ruler.measured.filter(|found| on_this(found.monitor))
            && let Some(still) = self.stills.get(self.index)
        {
            let scale = still.scale();
            let pointer = Point::new((x as f32 + 0.5) / scale, (y as f32 + 0.5) / scale);
            lines(&mut frame, measured, pointer, scale);
            label(&mut frame, measured, pointer, scale);
        }
        vec![frame.into_geometry()]
    }

    fn mouse_interaction(&self, (): &(), _: Rectangle, _: mouse::Cursor) -> mouse::Interaction {
        mouse::Interaction::Crosshair
    }
}

fn lines(frame: &mut Frame, measured: Measured, pointer: Point, scale: f32) {
    let area = measured.area;
    let corner = Point::new(area.x as f32 / scale, area.y as f32 / scale);
    let size = Size::new(area.width as f32 / scale, area.height as f32 / scale);
    if measured.is_box {
        frame.fill_rectangle(corner, size, faded(signal(), 0.12));
        draw::outline(frame, corner, size, signal(), 1.0);
        return;
    }
    let (right, bottom) = (corner.x + size.width, corner.y + size.height);
    let across = [
        Point::new(corner.x, pointer.y),
        Point::new(right, pointer.y),
    ];
    let down = [
        Point::new(pointer.x, corner.y),
        Point::new(pointer.x, bottom),
    ];
    for (ends, mark) in [
        (across, Vector::new(0.0, 5.0)),
        (down, Vector::new(5.0, 0.0)),
    ] {
        let parts = [
            (ends[0], ends[1]),
            (ends[0] - mark, ends[0] + mark),
            (ends[1] - mark, ends[1] + mark),
        ];
        // The dark edge keeps it visible on red.
        for (color, width) in [(faded(PANEL, 0.6), 3.0), (signal(), 1.0)] {
            for (from, to) in parts {
                draw::line(frame, from, to, color, width);
            }
        }
    }
}

fn label(frame: &mut Frame, measured: Measured, pointer: Point, scale: f32) {
    let area = measured.area;
    let mut content = write(area);
    if scale != 1.0 {
        let (width, height) = (area.width as f32 / scale, area.height as f32 / scale);
        content += &format!("   ({width:.0} × {height:.0} at {:.0}%)", scale * 100.0);
    }
    // IBM Plex Mono is 0.6 em wide.
    let width = |text: &str| text.chars().count() as f32 * size::SMALL * 0.6;
    let plate = Size::new(width(&content).max(width(HINT)) + 20.0, 52.0);
    let screen = frame.size();
    let side = |pointer: f32, length: f32, limit: f32| {
        if pointer + 18.0 + length <= limit {
            pointer + 18.0
        } else {
            (pointer - 18.0 - length).max(0.0)
        }
    };
    let corner = Point::new(
        side(pointer.x, plate.width, screen.width),
        side(pointer.y, plate.height, screen.height),
    );
    frame.fill_rectangle(corner, plate, faded(PANEL, 0.94));
    draw::label(frame, content, corner + Vector::new(10.0, 6.0), INK);
    draw::label(frame, HINT, corner + Vector::new(10.0, 28.0), MUTED);
}
