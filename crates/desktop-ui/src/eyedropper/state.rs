//! Which pixel the pointer is on, and what its colour is. Draws nothing.

use desktop_core::{Frame, desktop::Monitor};
use iced::{
    Point, Size,
    keyboard::{Key, Modifiers, key::Named},
};

use super::format::Format;

/// A monitor and the picture it shows.
pub struct Still {
    pub monitor: Monitor,
    pub frame: Frame,
}

impl Still {
    /// Pixels per logical pixel.
    pub fn scale(&self) -> f32 {
        self.frame.size().width as f32 / self.monitor.area.width.max(1) as f32
    }

    /// The pixel at a place on the monitor, or the nearest one.
    pub fn pixel_at(&self, at: Point) -> Option<(u32, u32)> {
        let Size { width, height } = size(self);
        if width < 1.0 || height < 1.0 {
            return None;
        }
        let pixel =
            |place: f32, length: f32| (place * self.scale()).clamp(0.0, length - 1.0) as u32;
        Some((pixel(at.x, width), pixel(at.y, height)))
    }
}

#[derive(Debug, Clone)]
pub enum Input {
    /// The pointer is at this place on this monitor, in logical pixels.
    Move(usize, Point),
    Key(Key, Modifiers),
    Pick,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    None,
    Cancel,
    Pick(String),
}

/// A pixel of one of the monitors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spot {
    pub monitor: usize,
    pub x: u32,
    pub y: u32,
}

#[derive(Default)]
pub struct Eyedropper {
    pub spot: Option<Spot>,
    pub format: Format,
}

impl Eyedropper {
    pub fn update(&mut self, input: Input, stills: &[Still]) -> Effect {
        match input {
            Input::Move(monitor, at) => {
                self.spot = stills
                    .get(monitor)
                    .and_then(|still| still.pixel_at(at))
                    .map(|(x, y)| Spot { monitor, x, y });
            }
            Input::Pick => {
                if let Some(color) = self.color(stills) {
                    return Effect::Pick(self.format.write(color));
                }
            }
            Input::Key(key, modifiers) => {
                let step = if modifiers.control() { 10 } else { 1 };
                match key {
                    Key::Named(Named::Escape) => return Effect::Cancel,
                    Key::Named(Named::Enter) => return self.update(Input::Pick, stills),
                    Key::Named(Named::Tab) => self.format = self.format.next(),
                    Key::Named(Named::ArrowLeft) => self.nudge(-step, 0, stills),
                    Key::Named(Named::ArrowRight) => self.nudge(step, 0, stills),
                    Key::Named(Named::ArrowUp) => self.nudge(0, -step, stills),
                    Key::Named(Named::ArrowDown) => self.nudge(0, step, stills),
                    _ => {}
                }
            }
        }
        Effect::None
    }

    pub fn color(&self, stills: &[Still]) -> Option<[u8; 3]> {
        let spot = self.spot?;
        let pixel = stills.get(spot.monitor)?.frame.pixel(spot.x, spot.y)?;
        Some([pixel[0], pixel[1], pixel[2]])
    }

    fn nudge(&mut self, x: i32, y: i32, stills: &[Still]) {
        let Some(spot) = &mut self.spot else { return };
        let Some(still) = stills.get(spot.monitor) else {
            return;
        };
        let size = still.frame.size();
        spot.x = spot.x.saturating_add_signed(x).min(size.width - 1);
        spot.y = spot.y.saturating_add_signed(y).min(size.height - 1);
    }
}

fn size(still: &Still) -> Size {
    let size = still.frame.size();
    Size::new(size.width as f32, size.height as f32)
}

#[cfg(test)]
mod tests {
    use desktop_core::{Rect, Size as Pixels};

    use super::*;

    /// Four pixels on a monitor that is two logical pixels wide and high, each
    /// with its own number as its red.
    fn stills() -> [Still; 1] {
        let resolution = Pixels::new(4, 4);
        let pixels = (0..16).flat_map(|red| [red, 0, 0, 255]).collect();
        [Still {
            monitor: Monitor {
                name: "test".into(),
                area: Rect::new(0, 0, 2, 2),
                resolution,
            },
            frame: Frame::from_rgba(resolution, pixels).unwrap(),
        }]
    }

    #[test]
    fn a_dense_screen_is_picked_by_the_pixel() {
        let stills = stills();
        let mut eyedropper = Eyedropper::default();
        assert_eq!(eyedropper.update(Input::Pick, &stills), Effect::None);
        eyedropper.update(Input::Move(0, Point::new(1.6, 0.5)), &stills);
        assert_eq!(eyedropper.color(&stills), Some([7, 0, 0]));
        eyedropper.update(Input::Move(0, Point::new(2.0, 9.0)), &stills);
        assert_eq!(eyedropper.color(&stills), Some([15, 0, 0]));
    }

    #[test]
    fn keys_move_one_pixel_and_change_the_format() {
        let stills = stills();
        let mut eyedropper = Eyedropper::default();
        let mut press = |key| {
            let key = Key::Named(key);
            eyedropper.update(Input::Key(key, Modifiers::empty()), &stills)
        };
        assert_eq!(press(Named::ArrowRight), Effect::None);
        assert_eq!(press(Named::Tab), Effect::None);
        eyedropper.update(Input::Move(0, Point::ORIGIN), &stills);
        let mut press = |key| {
            let key = Key::Named(key);
            eyedropper.update(Input::Key(key, Modifiers::empty()), &stills)
        };
        press(Named::ArrowUp);
        press(Named::ArrowRight);
        press(Named::ArrowDown);
        assert_eq!(press(Named::Enter), Effect::Pick("rgb(5, 0, 0)".into()));
    }
}
