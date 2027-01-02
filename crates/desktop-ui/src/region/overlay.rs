//! What is drawn over a frozen monitor, and how it follows the pointer.

use desktop_core::desktop::Monitor;
use iced::{
    Color, Event, Point, Rectangle, Renderer, Size, Theme, Vector,
    advanced::mouse::{Click, click},
    keyboard::{Key, Modifiers, key::Named},
    mouse,
    widget::canvas::{self, Action, Frame, Geometry},
};

use super::{
    Input, Purpose,
    bar::{self, Button},
    picker::{self, Grip, Handle, Picker},
};
use crate::{
    theme::{INK, MUTED, PANEL, faded, signal},
    widgets::draw,
};

/// Darkens what is not selected.
const SHADE: Color = faded(Color::BLACK, 0.5);

pub struct Overlay<'a> {
    pub picker: &'a Picker,
    /// The position in the list of monitors.
    pub index: usize,
    pub monitor: &'a Monitor,
    pub purpose: Purpose,
}

#[derive(Default)]
pub struct Pointer {
    last_click: Option<Click>,
}

impl canvas::Program<Input> for Overlay<'_> {
    type State = Pointer;

    fn update(
        &self,
        pointer: &mut Pointer,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<Action<Input>> {
        let Event::Mouse(event) = event else {
            return None;
        };
        let input = match event {
            mouse::Event::ButtonPressed(mouse::Button::Left) => {
                let at = cursor.position_in(bounds)?;
                if let Some(button) = self.button_at(at, bounds.size()) {
                    return Some(Action::publish(
                        button.next.map_or(Input::Cancel, Input::Next),
                    ));
                }
                let click = Click::new(at, mouse::Button::Left, pointer.last_click);
                pointer.last_click = Some(click);
                let is_double = click.kind() == click::Kind::Double;
                if is_double && self.picker.is_inside(self.index, at) {
                    Input::Key(Key::Named(Named::Enter), Modifiers::empty())
                } else {
                    Input::Press(self.index, at)
                }
            }
            // The event, not the cursor: it keeps coming while the pointer is
            // dragged off this monitor.
            mouse::Event::CursorMoved { position } if self.picker.is_dragging() => {
                Input::Drag(*position)
            }
            mouse::Event::ButtonReleased(mouse::Button::Left) if self.picker.is_dragging() => {
                Input::Release
            }
            mouse::Event::CursorMoved { .. } | mouse::Event::CursorLeft => {
                return Some(Action::request_redraw());
            }
            _ => return None,
        };
        Some(Action::publish(input))
    }

    fn draw(
        &self,
        _: &Pointer,
        renderer: &Renderer,
        _: &Theme,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let pointer = cursor.position_in(bounds);
        if let Some(area) = self.area() {
            self.selection(&mut frame, area, pointer);
        } else {
            frame.fill_rectangle(Point::ORIGIN, bounds.size(), SHADE);
            if let Some(pointer) = pointer.filter(|_| self.picker.selected().is_none()) {
                crosshair(&mut frame, pointer);
                tag(
                    &mut frame,
                    self.purpose.hint(),
                    pointer + Vector::new(16.0, 16.0),
                );
            }
        }
        vec![frame.into_geometry()]
    }

    fn mouse_interaction(
        &self,
        _: &Pointer,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        let Some(at) = cursor.position_in(bounds) else {
            return mouse::Interaction::Crosshair;
        };
        if self.button_at(at, bounds.size()).is_some() {
            return mouse::Interaction::Pointer;
        }
        match self.picker.grip(self.index, at) {
            Grip::New => mouse::Interaction::Crosshair,
            Grip::Move => mouse::Interaction::Move,
            Grip::Resize(Handle { x: 0, .. }) => mouse::Interaction::ResizingVertically,
            Grip::Resize(Handle { y: 0, .. }) => mouse::Interaction::ResizingHorizontally,
            Grip::Resize(Handle { x, y }) if x == y => mouse::Interaction::ResizingDiagonallyDown,
            Grip::Resize(_) => mouse::Interaction::ResizingDiagonallyUp,
        }
    }
}

impl Overlay<'_> {
    /// The selected box, when it is on this monitor.
    fn area(&self) -> Option<Rectangle> {
        self.picker
            .selected()
            .filter(|selected| selected.monitor == self.index)
            .map(|selected| selected.area)
    }

    /// The buttons, which wait until the box is let go.
    fn buttons(&self, screen: Size) -> Vec<Button> {
        match self.area() {
            Some(area) if !self.picker.is_dragging() => bar::buttons(area, screen, self.purpose),
            _ => Vec::new(),
        }
    }

    fn button_at(&self, at: Point, screen: Size) -> Option<Button> {
        self.buttons(screen)
            .into_iter()
            .find(|button| button.area.contains(at))
    }

    fn selection(&self, frame: &mut Frame, area: Rectangle, pointer: Option<Point>) {
        draw::shade_around(frame, Rectangle::with_size(frame.size()), area, SHADE);
        draw::outline(frame, area.position(), area.size(), faded(INK, 0.7), 1.0);
        let arm = (area.width.min(area.height) / 3.0).min(18.0);
        draw::corners(frame, area.position(), area.size(), arm, signal(), 3.0);

        let pixels = picker::to_pixels(area, self.monitor);
        let mut size = format!("{} × {}", pixels.width, pixels.height);
        if self.picker.is_recalled() {
            size.push_str("    Same as last time, or drag a new one");
        }
        let buttons = self.buttons(frame.size());
        // Above the box; the buttons are usually below it.
        let above = area.y - 38.0;
        let top = match buttons.first() {
            Some(button) if button.area.y < area.y => area.y + 10.0,
            _ if above < 0.0 => area.y + 10.0,
            _ => above,
        };
        tag(frame, &size, Point::new(area.x, top));

        if !buttons.is_empty() {
            edge_grips(frame, area);
        }
        for button in &buttons {
            draw_button(frame, button, pointer);
        }
    }
}

/// Marks in the middle of each edge, when there is room for them.
fn edge_grips(frame: &mut Frame, area: Rectangle) {
    const LENGTH: f32 = 18.0;
    let (middle, right, bottom) = (area.center(), area.x + area.width, area.y + area.height);
    if area.width >= LENGTH * 4.0 {
        for y in [area.y, bottom] {
            let from = Point::new(middle.x - LENGTH / 2.0, y);
            draw::line(frame, from, from + Vector::new(LENGTH, 0.0), signal(), 3.0);
        }
    }
    if area.height >= LENGTH * 4.0 {
        for x in [area.x, right] {
            let from = Point::new(x, middle.y - LENGTH / 2.0);
            draw::line(frame, from, from + Vector::new(0.0, LENGTH), signal(), 3.0);
        }
    }
}

fn draw_button(frame: &mut Frame, button: &Button, pointer: Option<Point>) {
    let area = button.area;
    let is_main = button.key == "Enter";
    let hovered = pointer.is_some_and(|pointer| area.contains(pointer));
    let (fill, label, key) = match (is_main, hovered) {
        (true, _) => (signal(), Color::BLACK, faded(Color::BLACK, 0.65)),
        (false, true) => (Color::from_rgb8(0x2c, 0x2b, 0x27), INK, MUTED),
        (false, false) => (PANEL, INK, MUTED),
    };
    frame.fill_rectangle(area.position(), area.size(), fill);
    let text = |offset: f32| area.position() + Vector::new(offset, 8.0);
    draw::label(frame, button.label, text(Button::label_offset()), label);
    draw::label(frame, button.key, text(button.key_offset()), key);
}

fn crosshair(frame: &mut Frame, pointer: Point) {
    let size = frame.size();
    let color = faded(INK, 0.45);
    let (across, down) = (
        Point::new(size.width, pointer.y),
        Point::new(pointer.x, size.height),
    );
    draw::line(frame, Point::new(0.0, pointer.y), across, color, 1.0);
    draw::line(frame, Point::new(pointer.x, 0.0), down, color, 1.0);
}

/// Text on a dark plate, moved as needed to stay on the screen.
fn tag(frame: &mut Frame, content: &str, corner: Point) {
    const HEIGHT: f32 = 28.0;
    let width = bar::text_width(content) + 20.0;
    let screen = frame.size();
    let corner = Point::new(
        corner.x.min(screen.width - width).max(0.0),
        corner.y.min(screen.height - HEIGHT).max(0.0),
    );
    frame.fill_rectangle(corner, Size::new(width, HEIGHT), faded(PANEL, 0.92));
    draw::label(frame, content, corner + Vector::new(10.0, 5.0), INK);
}
