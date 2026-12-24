//! What is being measured. Draws nothing.

use desktop_core::Area;
use iced::{
    Point,
    keyboard::{Key, Modifiers, key::Named},
};

use super::measure;
use crate::eyedropper::Still;

#[derive(Debug, Clone)]
pub enum Input {
    /// The pointer is at this place on this monitor, in logical pixels.
    Move(usize, Point),
    Press,
    Release,
    Key(Key, Modifiers),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    None,
    Cancel,
    Copy(String),
}

/// A part of one of the monitors, in its own pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Measured {
    pub monitor: usize,
    pub area: Area,
    /// Drawn as a box. Otherwise as two lines through the pointer.
    pub is_box: bool,
}

#[derive(Default)]
pub struct Ruler {
    /// The monitor and the pixel.
    pub pointer: Option<(usize, u32, u32)>,
    pub measured: Option<Measured>,
    /// Where the button was pressed.
    from: Option<(usize, u32, u32)>,
}

impl Ruler {
    pub fn update(&mut self, input: Input, stills: &[Still]) -> Effect {
        match input {
            Input::Move(monitor, at) => {
                self.pointer = stills
                    .get(monitor)
                    .and_then(|still| still.pixel_at(at))
                    .map(|(x, y)| (monitor, x, y));
                self.follow(stills);
            }
            Input::Press => self.from = self.pointer,
            Input::Release => {
                let from = self.from.take();
                // A box that was dragged closes around what is in it. A click
                // copies what is shown.
                if from.is_some() && from == self.pointer {
                    self.follow(stills);
                    return self.copy();
                }
                if let Some(measured) = &mut self.measured
                    && let Some(still) = stills.get(measured.monitor)
                {
                    measured.area = measure::shrink(&still.frame, measured.area);
                }
            }
            Input::Key(key, modifiers) => match key.as_ref() {
                Key::Named(Named::Escape) => return Effect::Cancel,
                Key::Named(Named::Enter) => return self.copy(),
                Key::Character("c") if modifiers.control() => return self.copy(),
                _ => {}
            },
        }
        Effect::None
    }

    fn follow(&mut self, stills: &[Still]) {
        let Some((monitor, x, y)) = self.pointer else {
            return;
        };
        if let Some((start, from_x, from_y)) = self.from {
            if start == monitor && (from_x, from_y) != (x, y) {
                self.measured = Some(Measured {
                    monitor,
                    area: Area {
                        x: from_x.min(x),
                        y: from_y.min(y),
                        width: from_x.abs_diff(x) + 1,
                        height: from_y.abs_diff(y) + 1,
                    },
                    is_box: true,
                });
            }
        } else if !self.keeps(monitor, x, y) {
            let frame = stills.get(monitor).map(|still| &still.frame);
            let area = frame.and_then(|frame| measure::around(frame, x, y));
            self.measured = area.map(|area| Measured {
                monitor,
                area,
                is_box: false,
            });
        }
    }

    /// A finished box stays while the pointer is near it, to read its size.
    fn keeps(&self, monitor: usize, x: u32, y: u32) -> bool {
        const NEAR: u32 = 40;
        self.measured.is_some_and(
            |Measured {
                 monitor: on,
                 area,
                 is_box,
             }| {
                is_box
                    && on == monitor
                    && (area.x.saturating_sub(NEAR)..=area.x + area.width + NEAR).contains(&x)
                    && (area.y.saturating_sub(NEAR)..=area.y + area.height + NEAR).contains(&y)
            },
        )
    }

    fn copy(&self) -> Effect {
        match self.measured {
            Some(measured) => Effect::Copy(write(measured.area)),
            None => Effect::None,
        }
    }
}

pub fn write(area: Area) -> String {
    format!("{} × {}", area.width, area.height)
}

#[cfg(test)]
mod tests {
    use desktop_core::{Frame, Rect, Size, desktop::Monitor};

    use super::*;

    /// Black, with a white box of 20 by 10 at 100, 50.
    fn stills() -> [Still; 1] {
        let size = Size::new(400, 300);
        let pixels = (0..size.width * size.height).flat_map(|n| {
            let (x, y) = (n % 400, n / 400);
            let is_white = (100..120).contains(&x) && (50..60).contains(&y);
            [if is_white { 255 } else { 0 }; 4]
        });
        [Still {
            monitor: Monitor {
                name: "test".into(),
                area: Rect::new(0, 0, 400, 300),
                resolution: size,
            },
            frame: Frame::from_rgba(size, pixels.collect()).unwrap(),
        }]
    }

    #[test]
    fn a_click_copies_the_size_under_the_pointer() {
        let stills = stills();
        let mut ruler = Ruler::default();
        ruler.update(Input::Move(0, Point::new(110.0, 55.0)), &stills);
        assert_eq!(ruler.update(Input::Press, &stills), Effect::None);
        let copied = Effect::Copy("20 × 10".into());
        assert_eq!(ruler.update(Input::Release, &stills), copied);
    }

    #[test]
    fn a_dragged_box_closes_and_stays_while_the_pointer_is_near() {
        let stills = stills();
        let mut ruler = Ruler::default();
        ruler.update(Input::Move(0, Point::new(90.0, 40.0)), &stills);
        ruler.update(Input::Press, &stills);
        ruler.update(Input::Move(0, Point::new(140.0, 80.0)), &stills);
        assert_eq!(ruler.update(Input::Release, &stills), Effect::None);
        ruler.update(Input::Move(0, Point::new(141.0, 80.0)), &stills);
        assert_eq!(write(ruler.measured.unwrap().area), "20 × 10");
        ruler.update(Input::Move(0, Point::new(300.0, 200.0)), &stills);
        assert!(!ruler.measured.unwrap().is_box);
    }
}
