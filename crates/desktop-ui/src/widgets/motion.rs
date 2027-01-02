//! Movement shared by the windows. They open without any, as a window you open
//! many times a day feels fastest when it is simply there. What answers the
//! pointer and the keys moves.

use std::{
    sync::{
        OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use iced::{
    Rectangle, Renderer, Theme, mouse,
    widget::canvas::{self, Geometry},
};

/// The first layer of every window. It draws nothing, and notices when the
/// window is there.
pub struct Floor;

impl<Message> canvas::Program<Message> for Floor {
    type State = ();

    fn draw(
        &self,
        (): &(),
        _: &Renderer,
        _: &Theme,
        _: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<Geometry> {
        crate::window::note_drawn();
        Vec::new()
    }
}

/// A value that follows its target like a light, damped spring: it can be sent
/// somewhere else halfway and bends towards the new target without a jump.
/// `rise` and `fall` are how quickly it moves up and down, so something can
/// light up at once and fade out more softly.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spring {
    pub value: f32,
    pub target: f32,
    velocity: f32,
    rise: f32,
    fall: f32,
}

impl Spring {
    /// Hover: in quickly, out softly.
    pub const fn hover(value: f32) -> Self {
        Self::new(value, 34.0, 16.0)
    }

    /// Something that slides from place to place.
    pub const fn glide(value: f32) -> Self {
        Self::new(value, 26.0, 26.0)
    }

    /// Moves at another speed from now on, keeping where it is and how fast.
    pub fn speed(&mut self, rise: f32, fall: f32) {
        self.rise = rise;
        self.fall = fall;
    }

    /// `rise` and `fall` are the angular speeds of the spring, in radians a second.
    pub const fn new(value: f32, rise: f32, fall: f32) -> Self {
        Self {
            value,
            target: value,
            velocity: 0.0,
            rise,
            fall,
        }
    }

    /// Moves `elapsed` further. Critically damped, so it never overshoots.
    pub fn step(&mut self, elapsed: Duration) {
        if reduced() {
            self.snap();
            return;
        }
        let speed = if self.target >= self.value {
            self.rise
        } else {
            self.fall
        };
        // Small steps keep it stable when a frame comes late.
        let mut left = elapsed.as_secs_f32().min(0.1);
        while left > 0.0 {
            let dt = left.min(1.0 / 240.0);
            let pull = speed * speed * (self.target - self.value) - 2.0 * speed * self.velocity;
            self.velocity += pull * dt;
            self.value += self.velocity * dt;
            left -= dt;
        }
        if self.is_settled() {
            self.snap();
        }
    }

    pub fn snap(&mut self) {
        self.value = self.target;
        self.velocity = 0.0;
    }

    pub fn is_settled(&self) -> bool {
        (self.target - self.value).abs() < 0.001 && self.velocity.abs() < 0.01
    }
}

static ALLOWED: AtomicBool = AtomicBool::new(true);

/// Whether things may move, by the user's own look.
pub fn allow(movement: bool) {
    ALLOWED.store(movement, Ordering::Relaxed);
}

/// Whether the user asked for less movement: in their look, with
/// `SEIZED_DESKTOP_REDUCED_MOTION=1`, or by turning animations off in the
/// desktop's interface settings.
pub fn reduced() -> bool {
    if !ALLOWED.load(Ordering::Relaxed) {
        return true;
    }
    static REDUCED: OnceLock<bool> = OnceLock::new();
    *REDUCED.get_or_init(|| {
        if let Ok(value) = std::env::var("SEIZED_DESKTOP_REDUCED_MOTION") {
            return !matches!(value.as_str(), "" | "0" | "false");
        }
        if cfg!(test) {
            return false;
        }
        let asked = std::process::Command::new("gsettings")
            .args(["get", "org.gnome.desktop.interface", "enable-animations"])
            .stderr(std::process::Stdio::null())
            .output();
        asked.is_ok_and(|output| String::from_utf8_lossy(&output.stdout).trim() == "false")
    })
}

#[cfg(test)]
mod spring_tests {
    use super::*;

    #[test]
    fn a_spring_arrives_without_overshooting_and_can_turn_halfway() {
        let mut spring = Spring::glide(0.0);
        spring.target = 3.0;
        let mut highest: f32 = 0.0;
        for _ in 0..8 {
            spring.step(Duration::from_millis(16));
            highest = highest.max(spring.value);
        }
        assert!(spring.value > 1.0 && spring.value < 3.0, "{}", spring.value);
        let halfway = spring.value;
        spring.target = 0.0;
        spring.step(Duration::from_millis(16));
        // Still moving on a little, then back: no jump.
        assert!((spring.value - halfway).abs() < 0.3);
        for _ in 0..120 {
            spring.step(Duration::from_millis(16));
            highest = highest.max(spring.value);
        }
        assert!(spring.is_settled());
        assert!(highest <= 3.0);
        assert_eq!(spring.value, 0.0);
    }

    #[test]
    fn hover_lights_up_faster_than_it_fades() {
        let mut up = Spring::hover(0.0);
        up.target = 1.0;
        let mut down = Spring::hover(1.0);
        down.target = 0.0;
        up.step(Duration::from_millis(60));
        down.step(Duration::from_millis(60));
        assert!(up.value > 1.0 - down.value);
    }
}
