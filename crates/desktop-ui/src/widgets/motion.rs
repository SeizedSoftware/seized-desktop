//! Movement shared by the windows: how things ease, and how a part of a window
//! comes in.

use std::{
    sync::{
        OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use iced::{
    Element,
    Length::Fill,
    Point, Rectangle, Renderer, Size, Theme, mouse,
    widget::{
        canvas::{self, Action, Event, Frame, Geometry},
        container, stack,
    },
};

use super::{Brackets, draw};
use crate::theme::{INK, PANEL, faded, signal};

// A window you open many times a day feels fastest when it is simply there,
// so windows open without any movement: these are all zero. Movement is kept
// for what answers the pointer and the keys.
/// How long the opening takes, all of it.
const SETTLING: Duration = Duration::ZERO;
/// How long the line takes to sweep down.
const SWEEP: Duration = Duration::ZERO;
/// How long the brackets take to lock on.
const LOCKING: Duration = Duration::ZERO;

/// How long ago this program first drew a window. Each window is its own
/// program, so this is when the window opened.
pub fn since_open() -> Duration {
    static OPENED: OnceLock<Instant> = OnceLock::new();
    OPENED.get_or_init(Instant::now).elapsed()
}

/// Keeps a canvas drawing every frame until the opening is over, so it moves
/// without the window doing anything.
fn keep_moving<Message>(event: &Event) -> Option<Action<Message>> {
    let is_redraw = matches!(
        event,
        Event::Window(iced::window::Event::RedrawRequested(_))
    );
    (is_redraw && since_open() < SETTLING).then(Action::request_redraw)
}

/// Fast at first, then slowing down, as something that lands.
pub fn ease_out(progress: f32) -> f32 {
    1.0 - (1.0 - progress.clamp(0.0, 1.0)).powi(3)
}

/// How far a movement of `length` has come after `elapsed`, when it starts
/// after `delay`. Eased, from 0 to 1.
pub fn progress(elapsed: Duration, delay: Duration, length: Duration) -> f32 {
    if length.is_zero() {
        return if elapsed >= delay { 1.0 } else { 0.0 };
    }
    let started = elapsed.saturating_sub(delay).as_secs_f32();
    ease_out(started / length.as_secs_f32().max(f32::EPSILON))
}

/// Lets `content` come in: it rises a little, and a cover of the panel's color
/// fades away. At `progress` 1 it is simply there.
///
/// It never changes which widgets there are, so a canvas inside keeps a drag.
pub fn reveal<'a, Message: 'a>(
    content: impl Into<Element<'a, Message>>,
    progress: f32,
) -> Element<'a, Message> {
    // The same widgets at every step, so what they remember is kept.
    let progress = progress.clamp(0.0, 1.0);
    let rise = (1.0 - progress) * 18.0;
    let cover = container(iced::widget::space())
        .width(Fill)
        .height(Fill)
        .style(move |_| container::background(faded(PANEL, 1.0 - progress)));
    container(stack![content.into(), cover])
        .padding(iced::Padding::ZERO.top(rise))
        .into()
}

/// The background of a window: a faint grid of dots. It is drawn once and
/// kept, so a window that moves something else does not draw it again.
pub struct Field;

impl<Message> canvas::Program<Message> for Field {
    type State = canvas::Cache;

    fn draw(
        &self,
        cache: &canvas::Cache,
        renderer: &Renderer,
        _: &Theme,
        bounds: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<Geometry> {
        crate::window::note_drawn();
        const GAP: f32 = 28.0;
        let dots = cache.draw(renderer, bounds.size(), |frame| {
            let color = faded(INK, 0.05);
            let mut y = GAP / 2.0;
            while y < bounds.height {
                let mut x = GAP / 2.0;
                while x < bounds.width {
                    frame.fill_rectangle(Point::new(x, y), Size::new(1.5, 1.5), color);
                    x += GAP;
                }
                y += GAP;
            }
        });
        vec![dots]
    }
}

/// Over the content of a window as it opens: hides what the sweeping line has
/// not passed yet, so the content appears from the top down.
pub struct Curtain;

impl<Message> canvas::Program<Message> for Curtain {
    type State = ();

    fn update(
        &self,
        (): &mut (),
        event: &Event,
        _: Rectangle,
        _: mouse::Cursor,
    ) -> Option<Action<Message>> {
        keep_moving(event)
    }

    fn draw(
        &self,
        (): &(),
        renderer: &Renderer,
        _: &Theme,
        bounds: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<Geometry> {
        let sweep = progress(since_open(), Duration::ZERO, SWEEP);
        if sweep >= 1.0 {
            return Vec::new();
        }
        let mut frame = Frame::new(renderer, bounds.size());
        let line = bounds.height * sweep;
        // A soft edge above the line, so it does not look cut.
        const EDGE: f32 = 60.0;
        for step in 0..6 {
            let y = line - EDGE + EDGE * step as f32 / 6.0;
            let alpha = 0.94 * (step as f32 + 1.0) / 7.0;
            let size = Size::new(bounds.width, EDGE / 6.0);
            frame.fill_rectangle(Point::new(0.0, y), size, faded(PANEL, alpha));
        }
        let rest = Size::new(bounds.width, bounds.height - line);
        frame.fill_rectangle(Point::new(0.0, line), rest, faded(PANEL, 0.94));
        let glow = faded(signal(), 0.8 * (1.0 - sweep));
        draw::line(
            &mut frame,
            Point::new(0.0, line),
            Point::new(bounds.width, line),
            glow,
            1.5,
        );
        vec![frame.into_geometry()]
    }
}

/// Brackets that lock on around a window as it opens, by themselves.
pub struct Locking;

impl<Message> canvas::Program<Message> for Locking {
    type State = ();

    fn update(
        &self,
        (): &mut (),
        event: &Event,
        _: Rectangle,
        _: mouse::Cursor,
    ) -> Option<Action<Message>> {
        keep_moving(event)
    }

    fn draw(
        &self,
        state: &(),
        renderer: &Renderer,
        theme: &Theme,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let brackets = Brackets {
            progress: progress(since_open(), Duration::ZERO, LOCKING),
        };
        canvas::Program::<Message>::draw(&brackets, state, renderer, theme, bounds, cursor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn movements_start_late_and_end_at_one() {
        let length = Duration::from_millis(200);
        let delay = Duration::from_millis(100);
        assert_eq!(progress(Duration::from_millis(50), delay, length), 0.0);
        let halfway = progress(Duration::from_millis(200), delay, length);
        assert!(halfway > 0.5 && halfway < 1.0);
        assert_eq!(progress(Duration::from_secs(9), delay, length), 1.0);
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
