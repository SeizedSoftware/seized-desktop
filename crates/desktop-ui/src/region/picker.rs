//! The box the user selects: dragging it out, moving it and resizing it.
//!
//! Everything is in logical pixels on one monitor. Draws nothing, so it can be
//! tested without a screen.

use desktop_core::{Area, desktop::Monitor};
use iced::{Point, Rectangle, Size, Vector};

/// A drag shorter than this, in both directions, is a stray click.
const SMALLEST: f32 = 3.0;

/// How close to an edge the pointer grabs it.
const REACH: f32 = 10.0;

/// Which edges of the box the pointer holds: -1 for left or top, 1 for right or
/// bottom, 0 for neither.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Handle {
    pub x: i8,
    pub y: i8,
}

/// What pressing the mouse button at a place would do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grip {
    /// Start a new box.
    New,
    Move,
    Resize(Handle),
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Drag {
    grip: Grip,
    from: Point,
    /// The box when the drag started.
    before: Option<Selected>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Selected {
    pub monitor: usize,
    pub area: Rectangle,
}

#[derive(Debug, Clone, Default)]
pub struct Picker {
    /// The size of every monitor.
    screens: Vec<Size>,
    selected: Option<Selected>,
    drag: Option<Drag>,
    /// The box is the one of last time, and nobody touched it yet.
    is_recalled: bool,
}

impl Picker {
    pub fn new(screens: Vec<Size>) -> Self {
        Self {
            screens,
            ..Self::default()
        }
    }

    /// Starts with the box of last time, unless it is no longer on the monitor.
    pub fn recall(&mut self, monitor: usize, area: Rectangle) {
        let screen = self.screens.get(monitor).copied().unwrap_or_default();
        // Rounding may put an edge just past that of the monitor.
        let fits = Rectangle::with_size(screen).expand(0.5);
        if area.is_within(&fits) {
            self.selected = Some(Selected { monitor, area });
            self.is_recalled = true;
        }
    }

    pub fn is_recalled(&self) -> bool {
        self.is_recalled && self.drag.is_none()
    }

    /// Whether this place is in the box.
    pub fn is_inside(&self, monitor: usize, at: Point) -> bool {
        let on_this = self.selected.filter(|selected| selected.monitor == monitor);
        on_this.is_some_and(|selected| grip(selected.area, at) == Grip::Move)
    }

    pub fn selected(&self) -> Option<Selected> {
        self.selected
    }

    pub fn is_dragging(&self) -> bool {
        self.drag.is_some()
    }

    pub fn grip(&self, monitor: usize, at: Point) -> Grip {
        if let Some(drag) = self.drag {
            return drag.grip;
        }
        match self.selected {
            Some(selected) if selected.monitor == monitor => match grip(selected.area, at) {
                // A large box of last time must not be in the way of a new one.
                Grip::Move if self.is_recalled => Grip::New,
                grip => grip,
            },
            _ => Grip::New,
        }
    }

    pub fn press(&mut self, monitor: usize, at: Point) {
        let grip = self.grip(monitor, at);
        self.drag = Some(Drag {
            grip,
            from: at,
            before: self.selected,
        });
        if grip == Grip::New {
            self.selected = Some(Selected {
                monitor,
                area: Rectangle::new(at, Size::ZERO),
            });
        }
    }

    /// Follows the pointer, which may be dragged off the monitor.
    pub fn follow(&mut self, to: Point) {
        let (Some(drag), Some(selected)) = (self.drag, &mut self.selected) else {
            return;
        };
        let Some(screen) = self.screens.get(selected.monitor).copied() else {
            return;
        };
        let start = drag.before.map_or(selected.area, |before| before.area);
        let moved = to - drag.from;
        selected.area = match drag.grip {
            Grip::New => between(drag.from, inside(to, screen)),
            Grip::Move => shift(start, moved, screen),
            Grip::Resize(handle) => resize(start, handle, moved, screen),
        };
    }

    pub fn release(&mut self) {
        let Some(drag) = self.drag.take() else {
            return;
        };
        // A click next to the box is no reason to lose it.
        let is_click = self.selected.is_some_and(|selected| {
            selected.area.width < SMALLEST && selected.area.height < SMALLEST
        });
        if drag.grip == Grip::New && is_click {
            self.selected = drag.before;
        }
        if self.selected != drag.before {
            self.is_recalled = false;
        }
    }

    /// Moves the box with the arrow keys, or with `resize` its lower right
    /// corner.
    pub fn nudge(&mut self, by: Vector, resizes: bool) {
        let Some(selected) = self.selected.as_mut().filter(|_| self.drag.is_none()) else {
            return;
        };
        let Some(screen) = self.screens.get(selected.monitor).copied() else {
            return;
        };
        selected.area = if resizes {
            let area = selected.area;
            let by = Vector::new(by.x.max(1.0 - area.width), by.y.max(1.0 - area.height));
            resize(area, Handle { x: 1, y: 1 }, by, screen)
        } else {
            shift(selected.area, by, screen)
        };
        self.is_recalled = false;
    }
}

fn grip(area: Rectangle, at: Point) -> Grip {
    let near = area.expand(REACH);
    if !near.contains(at) {
        return Grip::New;
    }
    // On a small box the zones would leave no room to move it, so they shrink.
    let side = |position: f32, start: f32, length: f32| {
        let reach = REACH.min(length / 4.0);
        if position < start + reach {
            -1
        } else if position > start + length - reach {
            1
        } else {
            0
        }
    };
    match (
        side(at.x, area.x, area.width),
        side(at.y, area.y, area.height),
    ) {
        (0, 0) => Grip::Move,
        (x, y) => Grip::Resize(Handle { x, y }),
    }
}

fn inside(point: Point, screen: Size) -> Point {
    Point::new(
        point.x.clamp(0.0, screen.width),
        point.y.clamp(0.0, screen.height),
    )
}

/// The box between two corners, whichever way it was dragged.
fn between(a: Point, b: Point) -> Rectangle {
    let corner = Point::new(a.x.min(b.x), a.y.min(b.y));
    Rectangle::new(corner, Size::new((a.x - b.x).abs(), (a.y - b.y).abs()))
}

/// Keeps its size, and stops at the edges of the monitor.
fn shift(area: Rectangle, by: Vector, screen: Size) -> Rectangle {
    let corner = Point::new(
        (area.x + by.x).clamp(0.0, (screen.width - area.width).max(0.0)),
        (area.y + by.y).clamp(0.0, (screen.height - area.height).max(0.0)),
    );
    Rectangle::new(corner, area.size())
}

/// Moves the held edges. Dragged past the opposite edge, the box turns over.
fn resize(area: Rectangle, handle: Handle, by: Vector, screen: Size) -> Rectangle {
    let edges = |start: f32, length: f32, side: i8, by: f32, limit: f32| {
        let (mut first, mut last) = (start, start + length);
        match side {
            -1 => first = (first + by).clamp(0.0, limit),
            1 => last = (last + by).clamp(0.0, limit),
            _ => {}
        }
        (first, last)
    };
    let (left, right) = edges(area.x, area.width, handle.x, by.x, screen.width);
    let (top, bottom) = edges(area.y, area.height, handle.y, by.y, screen.height);
    between(Point::new(left, top), Point::new(right, bottom))
}

/// The box around physical pixels.
pub fn from_pixels(area: Area, monitor: &Monitor) -> Rectangle {
    let logical = |pixels: u32| (f64::from(pixels) / monitor.scale()) as f32;
    Rectangle::new(
        Point::new(logical(area.x), logical(area.y)),
        Size::new(logical(area.width), logical(area.height)),
    )
}

/// The physical pixels under a box. At least one, and never off the monitor.
pub fn to_pixels(area: Rectangle, monitor: &Monitor) -> Area {
    let scale = monitor.scale();
    let edges = |start: f32, length: f32, limit: u32| {
        let pixel = |position: f32| ((f64::from(position) * scale).round() as u32).min(limit);
        let first = pixel(start).min(limit.saturating_sub(1));
        (first, pixel(start + length).saturating_sub(first).max(1))
    };
    let (x, width) = edges(area.x, area.width, monitor.resolution.width);
    let (y, height) = edges(area.y, area.height, monitor.resolution.height);
    Area {
        x,
        y,
        width,
        height,
    }
}

#[cfg(test)]
mod tests {
    use desktop_core::{Rect, Size as Pixels};

    use super::*;

    fn picker() -> Picker {
        Picker::new(vec![Size::new(400.0, 300.0), Size::new(100.0, 80.0)])
    }

    fn drag(picker: &mut Picker, from: (f32, f32), to: (f32, f32)) -> Rectangle {
        picker.press(0, from.into());
        picker.follow(to.into());
        picker.release();
        picker.selected().unwrap().area
    }

    fn area(x: f32, y: f32, width: f32, height: f32) -> Rectangle {
        Rectangle::new(Point::new(x, y), Size::new(width, height))
    }

    #[test]
    fn dragging_up_and_left_gives_the_same_box() {
        let box_ = drag(&mut picker(), (130.0, 140.0), (30.0, 40.0));
        assert_eq!(box_, area(30.0, 40.0, 100.0, 100.0));
    }

    #[test]
    fn a_drag_stops_at_the_edge_of_the_monitor() {
        let box_ = drag(&mut picker(), (300.0, 200.0), (900.0, -50.0));
        assert_eq!(box_, area(300.0, 0.0, 100.0, 200.0));
    }

    #[test]
    fn dragging_the_inside_moves_the_box_and_stops_at_the_edge() {
        let mut picker = picker();
        drag(&mut picker, (100.0, 100.0), (200.0, 200.0));
        let moved = drag(&mut picker, (150.0, 150.0), (170.0, 140.0));
        assert_eq!(moved, area(120.0, 90.0, 100.0, 100.0));
        let moved = drag(&mut picker, (150.0, 150.0), (999.0, 999.0));
        assert_eq!(moved, area(300.0, 200.0, 100.0, 100.0));
    }

    #[test]
    fn dragging_an_edge_or_a_corner_resizes() {
        let mut picker = picker();
        drag(&mut picker, (100.0, 100.0), (200.0, 200.0));
        // An edge moves in one direction only.
        let resized = drag(&mut picker, (202.0, 150.0), (222.0, 190.0));
        assert_eq!(resized, area(100.0, 100.0, 120.0, 100.0));
        let resized = drag(&mut picker, (98.0, 98.0), (88.0, 108.0));
        assert_eq!(resized, area(90.0, 110.0, 130.0, 90.0));
        // Past the opposite edge it turns over.
        let resized = drag(&mut picker, (220.0, 150.0), (50.0, 150.0));
        assert_eq!(resized, area(50.0, 110.0, 40.0, 90.0));
    }

    #[test]
    fn a_click_elsewhere_keeps_the_box_and_a_drag_replaces_it() {
        let mut picker = picker();
        let first = drag(&mut picker, (100.0, 100.0), (200.0, 200.0));
        assert_eq!(drag(&mut picker, (20.0, 20.0), (21.0, 21.0)), first);

        picker.press(1, Point::new(10.0, 10.0));
        picker.follow(Point::new(60.0, 60.0));
        picker.release();
        let selected = picker.selected().unwrap();
        assert_eq!((selected.monitor, selected.area.width), (1, 50.0));
    }

    #[test]
    fn a_first_click_selects_nothing() {
        let mut picker = picker();
        picker.press(0, Point::new(10.0, 10.0));
        picker.release();
        assert_eq!(picker.selected(), None);
    }

    #[test]
    fn a_small_box_can_still_be_moved() {
        let small = area(100.0, 100.0, 12.0, 12.0);
        assert_eq!(grip(small, Point::new(106.0, 106.0)), Grip::Move);
        let corner = Grip::Resize(Handle { x: 1, y: 1 });
        assert_eq!(grip(small, Point::new(112.0, 113.0)), corner);
    }

    #[test]
    fn arrow_keys_move_and_resize_without_losing_the_box() {
        let mut picker = picker();
        drag(&mut picker, (0.0, 100.0), (5.0, 200.0));
        picker.nudge(Vector::new(-10.0, 1.0), false);
        assert_eq!(
            picker.selected().unwrap().area,
            area(0.0, 101.0, 5.0, 100.0)
        );
        picker.nudge(Vector::new(-10.0, 0.0), true);
        assert_eq!(
            picker.selected().unwrap().area,
            area(0.0, 101.0, 1.0, 100.0)
        );
    }

    #[test]
    fn the_box_of_last_time_is_kept_until_another_is_drawn() {
        let mut picker = picker();
        let last = area(100.0, 100.0, 200.0, 150.0);
        picker.recall(0, last);
        assert!(picker.is_recalled() && picker.is_inside(0, Point::new(200.0, 200.0)));
        // A click does nothing, and a drag inside it starts again.
        assert_eq!(drag(&mut picker, (200.0, 200.0), (201.0, 201.0)), last);
        assert!(picker.is_recalled());
        let new = drag(&mut picker, (150.0, 150.0), (250.0, 200.0));
        assert_eq!(new, area(150.0, 150.0, 100.0, 50.0));
        assert!(!picker.is_recalled());
        // From then on it is a box like any other.
        let moved = drag(&mut picker, (200.0, 175.0), (210.0, 175.0));
        assert_eq!(moved, area(160.0, 150.0, 100.0, 50.0));
    }

    #[test]
    fn the_box_of_last_time_can_be_adjusted() {
        let mut picker = picker();
        picker.recall(0, area(100.0, 100.0, 100.0, 100.0));
        let resized = drag(&mut picker, (200.0, 150.0), (220.0, 150.0));
        assert_eq!(resized, area(100.0, 100.0, 120.0, 100.0));
        picker.recall(0, area(100.0, 100.0, 100.0, 100.0));
        picker.nudge(Vector::new(5.0, 0.0), false);
        assert_eq!(picker.selected().unwrap().area.x, 105.0);
        assert_eq!(picker.grip(0, Point::new(150.0, 150.0)), Grip::Move);
    }

    #[test]
    fn a_box_that_is_no_longer_on_a_monitor_is_forgotten() {
        for (monitor, place) in [
            (1, area(50.0, 50.0, 100.0, 20.0)),
            (2, area(0.0, 0.0, 10.0, 10.0)),
        ] {
            let mut picker = picker();
            picker.recall(monitor, place);
            assert_eq!(picker.selected(), None);
        }
    }

    #[test]
    fn pixels_survive_becoming_a_box() {
        let pixels = Area {
            x: 7,
            y: 11,
            width: 143,
            height: 109,
        };
        for scale in [1.0, 1.25, 1.5, 2.0] {
            let monitor = monitor(scale);
            let pixels = Area {
                width: pixels.width.min(monitor.resolution.width - pixels.x),
                height: pixels.height.min(monitor.resolution.height - pixels.y),
                ..pixels
            };
            assert_eq!(to_pixels(from_pixels(pixels, &monitor), &monitor), pixels);
        }
    }

    fn monitor(scale: f64) -> Monitor {
        let physical = |logical: f64| (logical * scale) as u32;
        Monitor {
            name: "test".into(),
            area: Rect::new(-50, 0, 100, 80),
            resolution: Pixels::new(physical(100.0), physical(80.0)),
        }
    }

    #[test]
    fn a_fractional_scale_selects_physical_pixels() {
        let area = Rectangle::new(Point::new(10.0, 20.0), Size::new(50.0, 60.0));
        assert_eq!(
            to_pixels(area, &monitor(1.5)),
            Area {
                x: 15,
                y: 30,
                width: 75,
                height: 90
            }
        );
    }

    #[test]
    fn a_line_along_the_far_edge_still_has_a_pixel() {
        let area = Rectangle::new(Point::new(100.0, 0.0), Size::new(0.0, 80.0));
        assert_eq!(
            to_pixels(area, &monitor(1.0)),
            Area {
                x: 99,
                y: 0,
                width: 1,
                height: 80
            }
        );
    }
}
