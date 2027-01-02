//! Where the dot is on each screen, and the trail behind it.

use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

use iced::Point;

/// How long a point of the trail stays visible.
pub const TRAIL: Duration = Duration::from_millis(280);

/// A screen the laser shows on.
#[derive(Debug, Clone, PartialEq)]
pub struct Screen {
    /// The monitor's name, such as `eDP-1`.
    pub name: String,
    /// Physical pixels per logical pixel.
    pub scale: f32,
}

/// Where the pointer is, in the physical pixels of a monitor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Spot {
    At { monitor: String, x: i32, y: i32 },
    Left { monitor: String },
}

/// How the laser looks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    /// Red, green and blue.
    pub rgb: [u8; 3],
    /// The width of the dot, in logical pixels.
    pub size: f32,
    pub trail: bool,
}

#[derive(Debug, Default)]
pub struct Trace {
    /// `None` while the pointer is on another screen.
    pub dot: Option<Point>,
    /// Oldest first.
    pub trail: VecDeque<(Point, Instant)>,
}

pub struct Laser {
    pub screens: Vec<Screen>,
    pub look: Look,
    pub traces: Vec<Trace>,
}

impl Laser {
    pub fn new(screens: Vec<Screen>, look: Look) -> Self {
        let traces = screens.iter().map(|_| Trace::default()).collect();
        Self {
            screens,
            look,
            traces,
        }
    }

    /// Returns whether a screen changed.
    pub fn spot(&mut self, spot: &Spot, now: Instant) -> bool {
        let (monitor, at) = match spot {
            Spot::At { monitor, x, y } => (monitor, Some((*x, *y))),
            Spot::Left { monitor } => (monitor, None),
        };
        let Some(index) = self
            .screens
            .iter()
            .position(|screen| &screen.name == monitor)
        else {
            return false;
        };
        let scale = self
            .screens
            .get(index)
            .map_or(1.0, |screen| screen.scale.max(0.1));
        let Some(trace) = self.traces.get_mut(index) else {
            return false;
        };
        trace.dot = at.map(|(x, y)| Point::new(x as f32 / scale, y as f32 / scale));
        if let (Some(dot), true) = (trace.dot, self.look.trail) {
            trace.trail.push_back((dot, now));
        }
        true
    }

    /// Forgets the trail that has faded.
    pub fn tick(&mut self, now: Instant) {
        for trace in &mut self.traces {
            while trace
                .trail
                .front()
                .is_some_and(|(_, when)| now.saturating_duration_since(*when) > TRAIL)
            {
                trace.trail.pop_front();
            }
        }
    }

    /// Whether a trail is still fading, so the screens need frames.
    pub fn is_fading(&self) -> bool {
        self.traces.iter().any(|trace| trace.trail.len() > 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn laser() -> Laser {
        let screens = vec![
            Screen {
                name: "eDP-1".into(),
                scale: 2.0,
            },
            Screen {
                name: "HDMI-A-1".into(),
                scale: 1.0,
            },
        ];
        let look = Look {
            rgb: [255, 255, 255],
            size: 16.0,
            trail: true,
        };
        Laser::new(screens, look)
    }

    #[test]
    fn the_dot_is_placed_in_logical_pixels_on_its_own_screen() {
        let mut laser = laser();
        let now = Instant::now();
        let at = Spot::At {
            monitor: "eDP-1".into(),
            x: 400,
            y: 300,
        };
        assert!(laser.spot(&at, now));
        assert_eq!(laser.traces[0].dot, Some(Point::new(200.0, 150.0)));
        assert_eq!(laser.traces[1].dot, None);
        let gone = Spot::Left {
            monitor: "eDP-1".into(),
        };
        assert!(laser.spot(&gone, now));
        assert_eq!(laser.traces[0].dot, None);
        let elsewhere = Spot::At {
            monitor: "DP-9".into(),
            x: 1,
            y: 1,
        };
        assert!(!laser.spot(&elsewhere, now));
    }

    #[test]
    fn the_trail_fades_and_then_nothing_needs_drawing() {
        let mut laser = laser();
        let start = Instant::now();
        for step in 0..5 {
            let at = Spot::At {
                monitor: "HDMI-A-1".into(),
                x: step * 10,
                y: 0,
            };
            laser.spot(&at, start + Duration::from_millis(step as u64 * 10));
        }
        assert!(laser.is_fading());
        laser.tick(start + TRAIL + Duration::from_millis(100));
        assert!(!laser.is_fading());
        assert!(laser.traces[1].dot.is_some());
    }
}
