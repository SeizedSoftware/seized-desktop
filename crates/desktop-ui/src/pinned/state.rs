//! Where a pinned picture is, and how it moves. Draws nothing.

use iced::{Point, Rectangle, Size, Vector};

/// How much of the picture always stays on the screen, so it can be grabbed.
const VISIBLE: f32 = 40.0;

/// One step of the wheel. A notch gives two on the first test machine.
const STEP: f32 = 1.05;

/// The shortest side may not get smaller than this, unless it was.
const SMALLEST: f32 = 32.0;
/// How many times its own size it can become.
const LARGEST: f32 = 4.0;

pub const CLOSE_BUTTON: f32 = 28.0;

#[derive(Debug, Clone, Copy)]
pub enum Input {
    Press(Point),
    Drag(Point),
    Release,
    /// The wheel turned at this place.
    Zoom(Point, bool),
    Close,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    None,
    /// The picture now covers another part of the screen.
    Moved,
    Close,
}

#[derive(Debug, Clone)]
pub struct Pinned {
    screen: Size,
    natural: Size,
    area: Rectangle,
    /// Where the pointer holds the picture, from its corner.
    grab: Option<Vector>,
}

impl Pinned {
    /// All in logical pixels. `area` is where the picture starts.
    pub fn new(screen: Size, area: Rectangle) -> Self {
        Self {
            screen,
            natural: area.size(),
            area,
            grab: None,
        }
    }

    pub fn area(&self) -> Rectangle {
        self.area
    }

    pub fn is_dragging(&self) -> bool {
        self.grab.is_some()
    }

    /// In the top right corner of the picture.
    pub fn close_button(&self) -> Rectangle {
        let size = Size::new(CLOSE_BUTTON, CLOSE_BUTTON);
        let right = self.area.x + self.area.width - size.width;
        Rectangle::new(Point::new(right, self.area.y), size)
    }

    pub fn update(&mut self, input: Input) -> Effect {
        match input {
            Input::Press(at) if self.close_button().contains(at) => return Effect::Close,
            Input::Press(at) => self.grab = Some(at - self.area.position()),
            Input::Drag(to) => {
                if let Some(grab) = self.grab {
                    self.put(to - grab);
                }
            }
            Input::Release => {
                self.grab = None;
                return Effect::Moved;
            }
            Input::Zoom(at, larger) => {
                self.zoom(at, if larger { STEP } else { 1.0 / STEP });
                return Effect::Moved;
            }
            Input::Close => return Effect::Close,
        }
        Effect::None
    }

    /// Resizes around `at`, which stays in place.
    fn zoom(&mut self, at: Point, factor: f32) {
        let natural = self.natural.width.min(self.natural.height);
        let smallest = (SMALLEST / natural).min(1.0);
        let before = self.area.width / self.natural.width;
        let after = (before * factor).clamp(smallest, LARGEST);
        let from_corner = (at - self.area.position()) * (after / before);
        self.area.width = self.natural.width * after;
        self.area.height = self.natural.height * after;
        self.put(at - from_corner);
    }

    fn put(&mut self, corner: Point) {
        let keep = |place: f32, length: f32, screen: f32| {
            let visible = VISIBLE.min(length);
            place.clamp(visible - length, screen - visible)
        };
        self.area.x = keep(corner.x, self.area.width, self.screen.width);
        self.area.y = keep(corner.y, self.area.height, self.screen.height);
    }
}

/// The middle of the screen, with some room around it.
pub fn middle(size: Size, screen: Size) -> Rectangle {
    const PART: f32 = 0.8;
    let fits = (screen.width * PART / size.width)
        .min(screen.height * PART / size.height)
        .min(1.0);
    let size = Size::new(size.width * fits, size.height * fits);
    let corner = Point::new(
        (screen.width - size.width) / 2.0,
        (screen.height - size.height) / 2.0,
    );
    Rectangle::new(corner, size)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pinned() -> Pinned {
        let area = Rectangle::new(Point::new(100.0, 100.0), Size::new(200.0, 100.0));
        Pinned::new(Size::new(1000.0, 800.0), area)
    }

    #[test]
    fn it_follows_the_pointer_but_never_leaves_the_screen() {
        let mut pinned = pinned();
        pinned.update(Input::Press(Point::new(150.0, 150.0)));
        pinned.update(Input::Drag(Point::new(160.0, 170.0)));
        assert_eq!(pinned.area().position(), Point::new(110.0, 120.0));
        pinned.update(Input::Drag(Point::new(5000.0, -5000.0)));
        assert_eq!(pinned.area().position(), Point::new(960.0, -60.0));
        assert_eq!(pinned.update(Input::Release), Effect::Moved);
        pinned.update(Input::Drag(Point::ORIGIN));
        assert_eq!(pinned.area().position(), Point::new(960.0, -60.0));
    }

    #[test]
    fn zooming_keeps_the_place_under_the_pointer_and_has_limits() {
        let mut pinned = pinned();
        let at = Point::new(200.0, 150.0);
        pinned.update(Input::Zoom(at, true));
        assert!((pinned.area().width - 210.0).abs() < 0.01);
        assert!((pinned.area().center().x - at.x).abs() < 0.01);
        for _ in 0..100 {
            pinned.update(Input::Zoom(at, true));
        }
        assert!((pinned.area().width - 800.0).abs() < 0.1);
        for _ in 0..100 {
            pinned.update(Input::Zoom(at, false));
        }
        assert!((pinned.area().height - SMALLEST).abs() < 0.1);
    }

    #[test]
    fn a_picture_without_a_place_fits_in_the_middle() {
        let screen = Size::new(1000.0, 800.0);
        let small = middle(Size::new(200.0, 100.0), screen);
        assert_eq!(small.position(), Point::new(400.0, 350.0));
        let large = middle(Size::new(4000.0, 1000.0), screen);
        assert_eq!(large.size(), Size::new(800.0, 200.0));
    }

    #[test]
    fn the_corner_closes_it() {
        let mut pinned = pinned();
        assert_eq!(
            pinned.update(Input::Press(Point::new(290.0, 110.0))),
            Effect::Close
        );
        assert_eq!(
            pinned.update(Input::Press(Point::new(250.0, 150.0))),
            Effect::None
        );
    }
}
