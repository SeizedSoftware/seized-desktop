//! The moving pictures of the tools that work on files and on the computer.

use iced::{
    Point, Size, Vector,
    widget::canvas::{Frame, Path, Stroke},
};

use super::{Scope, draw, ease};
use crate::theme::{INK, MUTED, PANEL, SIGNAL, faded};

impl Scope<'_> {
    /// A strip of film of which two handles keep a part.
    pub(super) fn film(&self, frame: &mut Frame) {
        const PICTURES: usize = 9;
        let area = frame.size();
        let strip = Size::new(area.width * 0.8, area.height * 0.3);
        let corner = Point::new(area.width * 0.1, area.height * 0.35);
        let turn = self.cycle(6.0) * std::f32::consts::TAU;
        let (start, end) = (0.2 + 0.14 * turn.sin(), 0.78 + 0.12 * turn.cos());
        let step = strip.width / PICTURES as f32;
        for picture in 0..PICTURES {
            let at = corner + Vector::new(step * picture as f32 + 2.0, 0.0);
            let place = (picture as f32 + 0.5) / PICTURES as f32;
            let kept = place > start && place < end;
            let alpha = if kept { 0.22 } else { 0.06 };
            let size = Size::new(step - 4.0, strip.height);
            frame.fill_rectangle(at, size, faded(INK, alpha));
            let hill = strip.height * (0.3 + 0.25 * (picture as f32 * 0.9).sin());
            let at = at + Vector::new(0.0, strip.height - hill);
            frame.fill_rectangle(at, Size::new(step - 4.0, hill), faded(INK, alpha));
        }
        let left = corner + Vector::new(strip.width * start, 0.0);
        let width = strip.width * (end - start);
        draw::outline(frame, left, Size::new(width, strip.height), SIGNAL, 2.5);
        for x in [0.0, width] {
            let handle = left + Vector::new(x - 4.0, -6.0);
            frame.fill_rectangle(handle, Size::new(8.0, strip.height + 12.0), SIGNAL);
        }
        let shown = left + Vector::new(width * self.cycle(2.0), 0.0);
        let below = shown + Vector::new(0.0, strip.height);
        draw::line(frame, shown, below, INK, 2.0);
    }

    /// A large picture that becomes a small one, again and again.
    pub(super) fn converter(&self, frame: &mut Frame) {
        let area = frame.size();
        let progress = ease((self.cycle(3.0) * 1.4).min(1.0));
        let large = Size::new(area.width * 0.34, area.height * 0.52);
        let from = Point::new(area.width * 0.08, area.height * 0.24);
        let to = Point::new(area.width * 0.7, area.height * 0.38);
        let photo = |frame: &mut Frame, corner: Point, size: Size, alpha: f32| {
            frame.fill_rectangle(corner, size, faded(INK, 0.1 * alpha));
            draw::outline(frame, corner, size, faded(INK, 0.6 * alpha), 1.5);
            let sun = corner + Vector::new(size.width * 0.75, size.height * 0.28);
            frame.fill(&Path::circle(sun, size.height * 0.09), faded(SIGNAL, alpha));
            let hill = Path::new(|path| {
                path.move_to(corner + Vector::new(0.0, size.height));
                path.line_to(corner + Vector::new(size.width * 0.38, size.height * 0.45));
                path.line_to(corner + Vector::new(size.width * 0.6, size.height * 0.72));
                path.line_to(corner + Vector::new(size.width * 0.76, size.height * 0.58));
                path.line_to(corner + Vector::new(size.width, size.height));
            });
            frame.fill(&hill, faded(INK, 0.4 * alpha));
        };
        photo(frame, from, large, 1.0);
        let scale = 1.0 - 0.45 * progress;
        let size = Size::new(large.width * scale, large.height * scale);
        photo(frame, from + (to - from) * progress, size, progress);
        let below = Vector::new(0.0, 10.0);
        let start = from + Vector::new(0.0, large.height) + below;
        draw::label(frame, "4.8 MB", start, MUTED);
        if progress > 0.95 {
            let end = to + Vector::new(0.0, size.height) + below;
            draw::label(frame, "0.6 MB", end, INK);
        }
    }

    /// Bars of different lengths, of which the longest go.
    pub(super) fn bars(&self, frame: &mut Frame) {
        let area = frame.size();
        let left = area.width * 0.14;
        let width = area.width * 0.72;
        let progress = self.cycle(4.0);
        for (row, length) in [1.0, 0.72, 0.5, 0.31, 0.2, 0.12].into_iter().enumerate() {
            let y = area.height * (0.17 + 0.115 * row as f32);
            let grown = ease((progress * 5.0 - row as f32 * 0.15).clamp(0.0, 1.0));
            let gone = if row < 2 {
                ease(((progress - 0.55) * 6.0 - row as f32 * 0.5).clamp(0.0, 1.0))
            } else {
                0.0
            };
            let size = Size::new(width * length * grown * (1.0 - gone), 14.0);
            let color = if row < 2 { SIGNAL } else { faded(INK, 0.5) };
            frame.fill_rectangle(
                Point::new(left, y),
                Size::new(width, 14.0),
                faded(INK, 0.05),
            );
            frame.fill_rectangle(Point::new(left, y), size, color);
        }
    }

    /// A line that follows how busy the computer is.
    pub(super) fn pulse(&self, frame: &mut Frame) {
        const POINTS: usize = 70;
        let area = frame.size();
        let time = self.elapsed.as_secs_f32();
        let corner = Point::new(area.width * 0.1, area.height * 0.16);
        let size = Size::new(area.width * 0.8, area.height * 0.64);
        draw::outline(frame, corner, size, faded(INK, 0.35), 1.0);
        let level = |x: f32| {
            let calm = 0.22 + 0.1 * (x * 1.9).sin() + 0.06 * (x * 5.3).sin();
            let peak = (x * 0.8).sin().max(0.0).powi(6) * 0.5;
            calm + peak
        };
        let place = |point: usize| {
            let part = point as f32 / (POINTS - 1) as f32;
            let high = level(part * 6.0 + time * 1.4);
            corner + Vector::new(part * size.width, size.height * (1.0 - high))
        };
        let below = Path::new(|path| {
            path.move_to(corner + Vector::new(0.0, size.height));
            (0..POINTS).for_each(|point| path.line_to(place(point)));
            path.line_to(corner + Vector::new(size.width, size.height));
        });
        frame.fill(&below, faded(SIGNAL, 0.14));
        let line = Path::new(|path| {
            path.move_to(place(0));
            (1..POINTS).for_each(|point| path.line_to(place(point)));
        });
        let stroke = Stroke::default().with_color(SIGNAL).with_width(2.0);
        frame.stroke(&line, stroke);
        frame.fill(&Path::circle(place(POINTS - 1), 4.5), INK);
    }

    /// Files that fly from a computer to a phone.
    pub(super) fn sending(&self, frame: &mut Frame) {
        let area = frame.size();
        let screen = Size::new(area.width * 0.3, area.height * 0.4);
        let left = Point::new(area.width * 0.1, area.height * 0.26);
        draw::outline(frame, left, screen, faded(INK, 0.7), 2.0);
        let foot = left + Vector::new(-10.0, screen.height + 6.0);
        frame.fill_rectangle(foot, Size::new(screen.width + 20.0, 6.0), faded(INK, 0.7));
        let phone = Size::new(area.width * 0.13, area.height * 0.48);
        let right = Point::new(area.width * 0.74, area.height * 0.24);
        draw::outline(frame, right, phone, faded(INK, 0.7), 2.0);
        let start = left + Vector::new(screen.width + 12.0, screen.height / 2.0);
        let end = right + Vector::new(-12.0, phone.height / 2.0);
        for file in 0..4 {
            let part = (self.cycle(2.4) + file as f32 / 4.0).fract();
            let lift = (part * std::f32::consts::PI).sin() * area.height * 0.16;
            let at = start + (end - start) * part - Vector::new(7.0, lift + 9.0);
            let alpha = (part * 6.0).min((1.0 - part) * 6.0).min(1.0);
            frame.fill_rectangle(at, Size::new(14.0, 18.0), faded(SIGNAL, alpha));
        }
    }

    /// Pages that change places.
    pub(super) fn pages(&self, frame: &mut Frame) {
        let area = frame.size();
        let page = Size::new(area.width * 0.17, area.height * 0.5);
        let step = area.width * 0.21;
        let first = Point::new(area.width * 0.1, area.height * 0.25);
        let progress = ease((self.cycle(3.2) * 2.0 - 0.4).clamp(0.0, 1.0));
        // The second and the third change places, one over the other.
        let places = [0.0, 1.0 + progress, 2.0 - progress, 3.0];
        for (index, place) in [
            (0, places[0]),
            (3, places[3]),
            (2, places[2]),
            (1, places[1]),
        ] {
            let moving = index == 1;
            let lift = if moving {
                (progress * std::f32::consts::PI).sin() * area.height * 0.12
            } else {
                0.0
            };
            let corner = first + Vector::new(step * place, -lift);
            frame.fill_rectangle(corner, page, PANEL);
            frame.fill_rectangle(corner, page, faded(INK, 0.06));
            let edge = if moving { SIGNAL } else { faded(INK, 0.5) };
            draw::outline(frame, corner, page, edge, if moving { 2.5 } else { 1.0 });
            for line in 0..5 {
                let width = [0.7, 0.55, 0.75, 0.4, 0.6][(line + index) % 5] * page.width;
                let at = corner + Vector::new(10.0, 14.0 + 13.0 * line as f32);
                frame.fill_rectangle(at, Size::new(width, 5.0), faded(INK, 0.5));
            }
            let number = corner + Vector::new(page.width / 2.0 - 4.0, page.height - 24.0);
            draw::label(frame, (index + 1).to_string(), number, MUTED);
        }
    }
}
