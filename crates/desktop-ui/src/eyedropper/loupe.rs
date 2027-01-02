//! Draws the magnifier next to the pointer.

use iced::{
    Color, Event, Point, Rectangle, Renderer, Size, Theme, Vector, mouse,
    widget::canvas::{self, Action, Frame, Geometry},
};

use super::state::{Eyedropper, Input, Still};
use crate::{
    theme::{INK, MUTED, PANEL, faded, signal},
    widgets::draw,
};

/// How many pixels are shown each way. Odd, so one is in the middle.
const PIXELS: i32 = 13;
/// How large each is drawn.
const CELL: f32 = 14.0;
const SIDE: f32 = PIXELS as f32 * CELL;
/// Below the pixels: the colour, and what the keys do.
const CAPTION: f32 = 64.0;
/// From the pointer.
const DISTANCE: f32 = 24.0;

pub struct Loupe<'a> {
    pub eyedropper: &'a Eyedropper,
    pub stills: &'a [Still],
    /// The monitor this is drawn on.
    pub index: usize,
}

impl canvas::Program<Input> for Loupe<'_> {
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
        let at = cursor.position_in(bounds)?;
        match event {
            mouse::Event::CursorMoved { .. } | mouse::Event::CursorEntered => {
                Some(Action::publish(Input::Move(self.index, at)))
            }
            mouse::Event::ButtonPressed(mouse::Button::Left) => Some(Action::publish(Input::Pick)),
            _ => None,
        }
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
        let spot = self.eyedropper.spot;
        if let Some(spot) = spot.filter(|spot| spot.monitor == self.index)
            && let Some(still) = self.stills.get(spot.monitor)
            && let Some(color) = self.eyedropper.color(self.stills)
        {
            let pointer = Point::new(spot.x as f32, spot.y as f32);
            let pointer = Point::new(pointer.x / still.scale(), pointer.y / still.scale());
            let corner = place(pointer, bounds.size());
            pixels(&mut frame, corner, still, (spot.x, spot.y));
            caption(
                &mut frame,
                corner + Vector::new(0.0, SIDE),
                color,
                &self.eyedropper.format.write(color),
            );
            let size = Size::new(SIDE, SIDE + CAPTION);
            draw::outline(&mut frame, corner, size, faded(INK, 0.4), 1.0);
            draw::corners(&mut frame, corner, size, 14.0, signal(), 3.0);
        }
        vec![frame.into_geometry()]
    }

    fn mouse_interaction(&self, (): &(), _: Rectangle, _: mouse::Cursor) -> mouse::Interaction {
        mouse::Interaction::Crosshair
    }
}

/// Right below the pointer, or on another side of it where there is room.
fn place(pointer: Point, screen: Size) -> Point {
    let side = |pointer: f32, length: f32, limit: f32| {
        if pointer + DISTANCE + length <= limit {
            pointer + DISTANCE
        } else {
            (pointer - DISTANCE - length).max(0.0)
        }
    };
    Point::new(
        side(pointer.x, SIDE, screen.width),
        side(pointer.y, SIDE + CAPTION, screen.height),
    )
}

fn pixels(frame: &mut Frame, corner: Point, still: &Still, (x, y): (u32, u32)) {
    frame.fill_rectangle(corner, Size::new(SIDE, SIDE), PANEL);
    let reach = PIXELS / 2;
    for row in 0..PIXELS {
        for column in 0..PIXELS {
            let pixel = x
                .checked_add_signed(column - reach)
                .zip(y.checked_add_signed(row - reach))
                .and_then(|(x, y)| still.frame.pixel(x, y));
            // Nothing beyond the edge of the screen.
            let Some([red, green, blue, _]) = pixel else {
                continue;
            };
            frame.fill_rectangle(
                corner + Vector::new(column as f32 * CELL, row as f32 * CELL),
                Size::new(CELL, CELL),
                Color::from_rgb8(red, green, blue),
            );
        }
    }
    // Dark and light, so it shows on every colour.
    let middle = corner + Vector::new(reach as f32 * CELL, reach as f32 * CELL);
    let cell = Size::new(CELL, CELL);
    draw::outline(frame, middle, cell, Color::BLACK, 4.0);
    draw::outline(frame, middle, cell, Color::WHITE, 2.0);
}

fn caption(frame: &mut Frame, corner: Point, [red, green, blue]: [u8; 3], written: &str) {
    frame.fill_rectangle(corner, Size::new(SIDE, CAPTION), PANEL);
    frame.fill_rectangle(
        corner,
        Size::new(SIDE, 6.0),
        Color::from_rgb8(red, green, blue),
    );
    draw::label(frame, written, corner + Vector::new(10.0, 14.0), INK);
    draw::label(
        frame,
        "Tab other format",
        corner + Vector::new(10.0, 36.0),
        MUTED,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_magnifier_stays_on_the_screen_and_off_the_pointer() {
        let screen = Size::new(1000.0, 800.0);
        for pointer in [(0.0, 0.0), (999.0, 0.0), (0.0, 799.0), (999.0, 799.0)] {
            let pointer = Point::new(pointer.0, pointer.1);
            let loupe = Rectangle::new(place(pointer, screen), Size::new(SIDE, SIDE + CAPTION));
            assert!(loupe.is_within(&Rectangle::with_size(screen)));
            assert!(!loupe.contains(pointer));
        }
    }
}
