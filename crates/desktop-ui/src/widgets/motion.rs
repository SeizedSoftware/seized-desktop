//! Movement shared by the windows: how things ease, and how a part of a window
//! comes in.

use std::{
    sync::OnceLock,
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
use crate::theme::{INK, PANEL, SIGNAL, faded};

/// How long the opening takes, all of it.
const SETTLING: Duration = Duration::from_millis(1100);
/// How long the line takes to sweep down.
const SWEEP: Duration = Duration::from_millis(900);
/// How long the brackets take to lock on.
const LOCKING: Duration = Duration::from_millis(260);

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

/// The background of a window: a faint grid of dots, and a line that sweeps
/// down once when the window opens.
pub struct Field;

impl<Message> canvas::Program<Message> for Field {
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
        const GAP: f32 = 28.0;
        let mut frame = Frame::new(renderer, bounds.size());
        let sweep = progress(since_open(), Duration::ZERO, SWEEP);
        let line = bounds.height * sweep;
        let mut y = GAP / 2.0;
        while y < bounds.height {
            // Brighter just behind the line, as if it lit them up.
            let lit = if sweep < 1.0 {
                (1.0 - (line - y).abs() / 160.0).max(0.0) * 0.35
            } else {
                0.0
            };
            let color = faded(INK, 0.05 + lit);
            let mut x = GAP / 2.0;
            while x < bounds.width {
                frame.fill_rectangle(Point::new(x, y), Size::new(1.5, 1.5), color);
                x += GAP;
            }
            y += GAP;
        }
        if sweep < 1.0 {
            let color = faded(SIGNAL, 0.5 * (1.0 - sweep));
            draw::line(
                &mut frame,
                Point::new(0.0, line),
                Point::new(bounds.width, line),
                color,
                1.0,
            );
        }
        vec![frame.into_geometry()]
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
        let glow = faded(SIGNAL, 0.8 * (1.0 - sweep));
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
