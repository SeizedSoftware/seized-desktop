//! The moving picture beside the tool list, which shows what a tool does.

mod files;

use std::time::Duration;

use desktop_core::{Rect, ToolId, desktop::Monitor};
use iced::{
    Color, Point, Rectangle, Renderer, Size, Theme, Vector, mouse,
    widget::canvas::{self, Frame, Geometry, Path, Stroke},
};

use super::draw;
use crate::theme::{INK, MUTED, PANEL, faded, signal};

pub struct Scope<'a> {
    pub tool: ToolId,
    /// The real monitors, drawn to scale.
    pub monitors: &'a [Monitor],
    /// Time since the tool was selected.
    pub elapsed: Duration,
}

impl<Message> canvas::Program<Message> for Scope<'_> {
    type State = ();

    fn draw(
        &self,
        (): &(),
        renderer: &Renderer,
        _: &Theme,
        bounds: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        grid(&mut frame);
        match self.tool {
            ToolId::CaptureScreen => self.screens(&mut frame),
            ToolId::CaptureRegion => self.region(&mut frame),
            ToolId::CaptureWindow => self.windows(&mut frame),
            ToolId::CaptureLater => self.later(&mut frame),
            ToolId::EditPicture => self.annotation(&mut frame),
            ToolId::EditVideo => self.film(&mut frame),
            ToolId::ConvertPictures => self.converter(&mut frame),
            ToolId::DiskSpace => self.bars(&mut frame),
            ToolId::SystemMonitor => self.pulse(&mut frame),
            ToolId::SendFiles => self.sending(&mut frame),
            ToolId::Catalogue => self.shelf(&mut frame),
            ToolId::CopyText => self.reading(&mut frame),
            ToolId::ClipboardHistory => self.clips(&mut frame),
            ToolId::PickColor => self.eyedropper(&mut frame),
            ToolId::QuickNotes => self.writing(&mut frame),
            ToolId::ReadCode => self.code(&mut frame),
            ToolId::CaptureScroll => self.scrolling(&mut frame),
            ToolId::Ruler => self.ruler(&mut frame),
            ToolId::Desktop => self.desk(&mut frame),
            ToolId::Settings => self.sliders(&mut frame),
            ToolId::Snippets => self.typing(&mut frame),
            ToolId::Emoji => self.glyphs(&mut frame),
            ToolId::Laser => self.laser(&mut frame),
            ToolId::Timer => self.countdown(&mut frame),
            ToolId::RecordRegion => self.recording(&mut frame),
        }
        vec![frame.into_geometry()]
    }
}

impl Scope<'_> {
    /// How far a repeating movement of `seconds` has come, from 0 to 1.
    fn cycle(&self, seconds: f32) -> f32 {
        (self.elapsed.as_secs_f32() / seconds).fract()
    }

    /// The monitors as they stand on the desk, with a scan line across them.
    fn screens(&self, frame: &mut Frame) {
        let Some(desk) = self
            .monitors
            .iter()
            .map(|monitor| monitor.area)
            .reduce(|all, area| all.union(&area))
        else {
            return;
        };
        let fit = Fit::new(desk, frame.size(), 30.0);
        for monitor in self.monitors {
            let (corner, size) = fit.place(monitor.area);
            // Monitors touch each other; a gap keeps their outlines apart.
            let corner = corner + Vector::new(3.0, 3.0);
            let size = Size::new(size.width - 6.0, size.height - 6.0);
            frame.fill_rectangle(corner, size, faded(INK, 0.05));
            draw::outline(frame, corner, size, faded(INK, 0.55), 1.0);
            draw::corners(frame, corner, size, 10.0, INK, 2.0);
            draw::label(frame, &*monitor.name, corner + Vector::new(12.0, 10.0), INK);
            let resolution = monitor.resolution;
            draw::label(
                frame,
                format!("{}×{}", resolution.width, resolution.height),
                corner + Vector::new(12.0, 28.0),
                MUTED,
            );
        }
        let (corner, size) = fit.place(desk);
        let x = corner.x + size.width * ease(self.cycle(3.2));
        for (trail, alpha) in [(0.0, 1.0), (4.0, 0.35), (9.0, 0.15)] {
            let top = Point::new((x - trail).max(corner.x), corner.y - 8.0);
            let bottom = Point::new(top.x, corner.y + size.height + 8.0);
            draw::line(frame, top, bottom, faded(signal(), alpha), 1.5);
        }
    }

    /// A crosshair that drags open a selection.
    fn region(&self, frame: &mut Frame) {
        let area = frame.size();
        let drag = ease((self.cycle(3.6) * 1.6).min(1.0));
        let start = Point::new(area.width * 0.2, area.height * 0.22);
        let size = Size::new(area.width * 0.56 * drag, area.height * 0.52 * drag);
        let end = start + Vector::new(size.width, size.height);

        let guide = faded(INK, 0.28);
        draw::line(
            frame,
            Point::new(0.0, end.y),
            Point::new(area.width, end.y),
            guide,
            1.0,
        );
        draw::line(
            frame,
            Point::new(end.x, 0.0),
            Point::new(end.x, area.height),
            guide,
            1.0,
        );
        frame.fill_rectangle(start, size, faded(signal(), 0.1));
        draw::outline(frame, start, size, signal(), 1.5);
        draw::label(
            frame,
            format!("{:.0} × {:.0}", size.width * 4.0, size.height * 4.0),
            end + Vector::new(8.0, 8.0),
            INK,
        );
    }

    /// An arrow and a box that draw themselves, and text being blacked out.
    fn annotation(&self, frame: &mut Frame) {
        let area = frame.size();
        let time = self.cycle(4.5) * 4.5;
        let step = |start: f32| ease(((time - start) / 0.7).clamp(0.0, 1.0));
        let left = area.width * 0.14;

        for (row, width) in [0.46, 0.34, 0.42].into_iter().enumerate() {
            let y = area.height * 0.24 + row as f32 * 26.0;
            frame.fill_rectangle(
                Point::new(left, y),
                Size::new(area.width * width, 8.0),
                faded(INK, 0.22),
            );
        }
        frame.fill_rectangle(
            Point::new(left - 4.0, area.height * 0.24 + 20.0),
            Size::new((area.width * 0.34 + 8.0) * step(1.7), 20.0),
            INK,
        );

        let target = Size::new(area.width * 0.24, area.height * 0.24);
        let corner = Point::new(area.width * 0.62, area.height * 0.56);
        let boxed = step(0.9);
        if boxed > 0.0 {
            draw::corners(
                frame,
                corner,
                target,
                target.height * 0.5 * boxed,
                signal(),
                2.5,
            );
        }

        let tail = Point::new(area.width * 0.2, area.height * 0.84);
        let head = Point::new(corner.x - 12.0, corner.y + target.height * 0.5);
        let reach = step(0.1);
        let tip = tail + (head - tail) * reach;
        draw::line(frame, tail, tip, signal(), 2.5);
        if reach > 0.1 {
            let angle = (head.y - tail.y).atan2(head.x - tail.x);
            for side in [-0.5_f32, 0.5] {
                let wing = angle + std::f32::consts::PI + side;
                let end = tip + Vector::new(wing.cos(), wing.sin()) * 14.0;
                draw::line(frame, tip, end, signal(), 2.5);
            }
        }
    }

    /// A beam that reads lines of text: what it has passed lights up.
    fn reading(&self, frame: &mut Frame) {
        let area = frame.size();
        let left = area.width * 0.14;
        let width = area.width * 0.72;
        let (top, bottom) = (area.height * 0.18, area.height * 0.8);
        let beam = top + (bottom - top) * ease((self.cycle(3.4) * 1.25).min(1.0));

        let rows = 7;
        for row in 0..rows {
            let y = top + (bottom - top) * (row as f32 + 0.5) / rows as f32;
            let color = if y < beam { INK } else { faded(INK, 0.2) };
            // Words of uneven length, the same on every pass.
            let mut x = left;
            for word in 0.. {
                let length = 18.0 + ((row * 37 + word * 53) % 47) as f32;
                if x + length > left + width {
                    break;
                }
                frame.fill_rectangle(Point::new(x, y - 4.0), Size::new(length, 8.0), color);
                x += length + 9.0;
            }
        }
        let (start, end) = (left - 12.0, left + width + 12.0);
        for (trail, alpha) in [(0.0, 1.0), (4.0, 0.35), (9.0, 0.15)] {
            let y = (beam - trail).max(top);
            let (start, end) = (Point::new(start, y), Point::new(end, y));
            draw::line(frame, start, end, faded(signal(), alpha), 1.5);
        }
    }

    /// A magnifier that wanders over a field of colours.
    fn eyedropper(&self, frame: &mut Frame) {
        let area = frame.size();
        let time = self.elapsed.as_secs_f32();
        let cell = 22.0;
        let (columns, rows) = (13_i32, 7_i32);
        let corner = Point::new(
            (area.width - columns as f32 * cell) / 2.0,
            (area.height - rows as f32 * cell) / 2.0,
        );
        // Whole cells, as the real one goes by whole pixels.
        let column = ((time * 0.9).sin() * 4.4).round() as i32 + columns / 2;
        let row = ((time * 0.63).cos() * 2.2).round() as i32 + rows / 2;
        for y in 0..rows {
            for x in 0..columns {
                let place = corner + Vector::new(x as f32 * cell, y as f32 * cell);
                let wave = (x as f32 * 0.55 + y as f32 * 0.8 + time * 0.4).sin() * 0.5 + 0.5;
                let color = if (x + y * 2) % 5 == 0 { signal() } else { INK };
                let near = (x - column).abs() <= 1 && (y - row).abs() <= 1;
                let alpha = if near {
                    0.35 + wave * 0.6
                } else {
                    0.04 + wave * 0.2
                };
                let size = Size::new(cell - 2.0, cell - 2.0);
                frame.fill_rectangle(place, size, faded(color, alpha));
            }
        }
        let middle = corner + Vector::new(column as f32 * cell, row as f32 * cell);
        draw::outline(
            frame,
            middle - Vector::new(1.0, 1.0),
            Size::new(cell, cell),
            INK,
            2.0,
        );
        let lens = middle - Vector::new(cell + 5.0, cell + 5.0);
        let size = Size::new(cell * 3.0 + 8.0, cell * 3.0 + 8.0);
        draw::corners(frame, lens, size, 14.0, signal(), 2.5);
    }

    /// A note that writes itself, line by line.
    fn writing(&self, frame: &mut Frame) {
        let area = frame.size();
        let page = Size::new(area.width * 0.52, area.height * 0.7);
        let corner = Point::new(area.width * 0.24, area.height * 0.15);
        frame.fill_rectangle(corner, page, faded(INK, 0.05));
        draw::outline(frame, corner, page, faded(INK, 0.5), 1.0);
        draw::corners(frame, corner, page, 14.0, signal(), 2.5);

        let lines = [0.6, 0.78, 0.45, 0.7, 0.3];
        let gap = page.height / (lines.len() as f32 + 1.0);
        let written = self.cycle(5.0) * (lines.len() as f32 + 1.2);
        for (line, length) in lines.into_iter().enumerate() {
            let part = (written - line as f32).clamp(0.0, 1.0);
            if part == 0.0 {
                break;
            }
            let start = corner + Vector::new(20.0, gap * (line as f32 + 1.0) - 4.0);
            let width = (page.width - 40.0) * length * part;
            frame.fill_rectangle(start, Size::new(width, 8.0), faded(INK, 0.65));
            if part < 1.0 {
                let caret = start + Vector::new(width + 4.0, -5.0);
                frame.fill_rectangle(caret, Size::new(2.5, 18.0), signal());
            }
        }
    }

    /// A page that moves behind a window, and grows beside it.
    fn scrolling(&self, frame: &mut Frame) {
        let area = frame.size();
        let progress = ease((self.cycle(4.5) * 1.3).min(1.0));
        let window = Size::new(area.width * 0.36, area.height * 0.4);
        let corner = Point::new(area.width * 0.14, area.height * 0.3);
        let gap = window.height / 5.0;
        let widths = [
            0.8, 0.5, 0.9, 0.65, 0.75, 0.4, 0.85, 0.6, 0.7, 0.55, 0.8, 0.45,
        ];
        let moved = progress * gap * (widths.len() - 5) as f32;
        for (line, width) in widths.into_iter().enumerate() {
            let y = gap * (line as f32 + 0.4) - moved;
            if y >= 0.0 && y + 8.0 <= window.height {
                let size = Size::new((window.width - 32.0) * width, 8.0);
                frame.fill_rectangle(corner + Vector::new(16.0, y), size, faded(INK, 0.65));
            }
        }
        draw::corners(frame, corner, window, 14.0, signal(), 2.5);

        let small = Point::new(area.width * 0.66, area.height * 0.12);
        let line = area.height * 0.76 / widths.len() as f32;
        let seen = 5.0 + progress * (widths.len() - 5) as f32;
        let page = Size::new(area.width * 0.18, line * seen + 4.0);
        draw::outline(frame, small, page, faded(INK, 0.5), 1.0);
        for (index, width) in widths.into_iter().enumerate().take(seen as usize) {
            let at = small + Vector::new(8.0, line * (index as f32 + 0.35));
            let size = Size::new((page.width - 16.0) * width, 4.0);
            frame.fill_rectangle(at, size, faded(INK, 0.65));
        }
    }

    /// Two lines that find the edges of a box.
    fn ruler(&self, frame: &mut Frame) {
        let area = frame.size();
        let box_ = Size::new(area.width * 0.44, area.height * 0.42);
        let corner = Point::new(area.width * 0.28, area.height * 0.29);
        frame.fill_rectangle(corner, box_, faded(INK, 0.08));
        draw::outline(frame, corner, box_, faded(INK, 0.6), 1.0);

        let turn = self.cycle(6.0) * std::f32::consts::TAU;
        let at = Point::new(
            corner.x + box_.width * (0.5 + 0.3 * turn.cos()),
            corner.y + box_.height * (0.5 + 0.3 * turn.sin()),
        );
        let grown = ease((self.elapsed.as_secs_f32() * 2.0).min(1.0));
        let reach = |from: f32, to: f32| from + (to - from) * grown;
        let (right, bottom) = (corner.x + box_.width, corner.y + box_.height);
        for (from, to) in [
            (
                Point::new(reach(at.x, corner.x), at.y),
                Point::new(reach(at.x, right), at.y),
            ),
            (
                Point::new(at.x, reach(at.y, corner.y)),
                Point::new(at.x, reach(at.y, bottom)),
            ),
        ] {
            draw::line(frame, from, to, signal(), 1.5);
        }
        draw::label(frame, "320 × 124", at + Vector::new(10.0, 8.0), INK);
    }

    /// Sliders that find their place.
    fn sliders(&self, frame: &mut Frame) {
        let area = frame.size();
        let time = self.elapsed.as_secs_f32();
        let (left, width) = (area.width * 0.2, area.width * 0.6);
        for (line, speed) in [0.9_f32, 0.6, 1.1, 0.75].into_iter().enumerate() {
            let y = area.height * (0.26 + 0.16 * line as f32);
            let place = 0.5 + 0.38 * (time * speed + line as f32 * 1.7).sin();
            let knob = Point::new(left + width * place, y);
            let end = Point::new(left + width, y);
            draw::line(frame, knob, end, faded(INK, 0.35), 2.0);
            draw::line(frame, Point::new(left, y), knob, INK, 2.0);
            let size = Size::new(12.0, 22.0);
            frame.fill_rectangle(knob - Vector::new(6.0, 11.0), size, signal());
        }
    }

    /// A bar that goes round the edges of a screen, with two windows that make
    /// room for it.
    fn desk(&self, frame: &mut Frame) {
        let area = frame.size();
        let screen = Size::new(area.width * 0.68, area.height * 0.62);
        let corner = Point::new(area.width * 0.16, area.height * 0.19);
        draw::outline(frame, corner, screen, faded(INK, 0.55), 1.0);

        let turn = self.cycle(8.0) * 4.0;
        // It rests at each edge, and then slides out and in at the next one.
        let (edge, moved) = (turn as usize, turn.fract());
        let out = 1.0 - ease(((moved * 6.0).min(1.0)).min(((1.0 - moved) * 6.0).min(1.0)));
        let thick = 15.0 * (1.0 - out);
        let (at, size) = match edge {
            0 => (
                Vector::new(0.0, screen.height - thick),
                Size::new(screen.width, thick),
            ),
            1 => (Vector::ZERO, Size::new(thick, screen.height)),
            2 => (Vector::ZERO, Size::new(screen.width, thick)),
            _ => (
                Vector::new(screen.width - thick, 0.0),
                Size::new(thick, screen.height),
            ),
        };
        frame.fill_rectangle(corner + at, size, signal());

        let gap = 9.0;
        let (mut free, mut room) = (Vector::new(gap, gap), screen);
        match edge {
            0 => room.height -= thick,
            1 => {
                free.x += thick;
                room.width -= thick;
            }
            2 => {
                free.y += thick;
                room.height -= thick;
            }
            _ => room.width -= thick,
        }
        let (width, height) = (room.width - 3.0 * gap, room.height - 2.0 * gap);
        let wide = width * 0.6;
        for (x, width) in [(0.0, wide), (wide + gap, width - wide)] {
            let at = corner + free + Vector::new(x, 0.0);
            let size = Size::new(width, height);
            frame.fill_rectangle(at, size, faded(INK, 0.07));
            draw::outline(frame, at, size, faded(INK, 0.4), 1.0);
        }
    }

    /// One short line that becomes a whole text.
    fn typing(&self, frame: &mut Frame) {
        let area = frame.size();
        let progress = self.cycle(4.0);
        let page = Size::new(area.width * 0.6, area.height * 0.62);
        let corner = Point::new(area.width * 0.2, area.height * 0.19);
        let short = Size::new(page.width * 0.3 * (progress * 5.0).min(1.0), 10.0);
        let grown = ease(((progress - 0.3) * 4.0).clamp(0.0, 1.0));
        draw::outline(frame, corner, page, faded(INK, 0.35), 1.0);
        for (line, length) in [0.88, 0.95, 0.7, 0.9, 0.42].into_iter().enumerate() {
            let at = corner + Vector::new(20.0, 22.0 + line as f32 * (page.height - 34.0) / 5.0);
            let width = (page.width - 40.0) * length * grown;
            frame.fill_rectangle(at, Size::new(width, 8.0), faded(INK, 0.65));
        }
        if grown == 0.0 {
            let at = corner + Vector::new(20.0, 21.0);
            frame.fill_rectangle(at, short, signal());
            frame.fill_rectangle(
                at + Vector::new(short.width + 4.0, -5.0),
                Size::new(2.5, 20.0),
                INK,
            );
        } else {
            draw::corners(frame, corner, page, 14.0, signal(), 2.5);
        }
    }

    /// A QR code with a scan line over it.
    fn code(&self, frame: &mut Frame) {
        const CELLS: usize = 21;
        let area = frame.size();
        let cell = area.height * 0.66 / CELLS as f32;
        let side = cell * CELLS as f32;
        let corner = Point::new((area.width - side) / 2.0, (area.height - side) / 2.0);
        let scanned = ease((self.cycle(3.2) * 1.5).min(1.0)) * side;
        let eye = |x: usize, y: usize| {
            let distance = x.abs_diff(3).max(y.abs_diff(3));
            distance == 3 || distance < 2
        };
        for (y, x) in (0..CELLS).flat_map(|y| (0..CELLS).map(move |x| (y, x))) {
            let last = CELLS - 1;
            let dark = match (x < 8, x > CELLS - 9, y < 8, y > CELLS - 9) {
                (true, _, true, _) => eye(x, y),
                (_, true, true, _) => eye(last - x, y),
                (true, _, _, true) => eye(x, last - y),
                // Any pattern without an obvious rhythm.
                _ => (x * 7 + y * 11 + x * y * 5) % 13 < 6,
            };
            if dark {
                let at = Vector::new(x as f32 * cell, y as f32 * cell);
                let alpha = if at.y < scanned { 0.9 } else { 0.25 };
                let size = Size::new(cell - 0.5, cell - 0.5);
                frame.fill_rectangle(corner + at, size, faded(INK, alpha));
            }
        }
        let line = corner + Vector::new(-14.0, scanned - 1.0);
        frame.fill_rectangle(line, Size::new(side + 28.0, 2.0), signal());
        let around = corner - Vector::new(14.0, 14.0);
        let size = Size::new(side + 28.0, side + 28.0);
        draw::corners(frame, around, size, 14.0, signal(), 2.5);
    }

    /// A dial that runs empty.
    fn countdown(&self, frame: &mut Frame) {
        const MARKS: usize = 60;
        let area = frame.size();
        let center = Point::new(area.width / 2.0, area.height / 2.0);
        let radius = area.height * 0.34;
        let left = 1.0 - self.cycle(6.0);
        let toward = |part: f32, length: f32| {
            let (sin, cos) = (part * std::f32::consts::TAU).sin_cos();
            center + Vector::new(sin * length, -cos * length)
        };
        for mark in 0..MARKS {
            let part = mark as f32 / MARKS as f32;
            let inner = if mark % 5 == 0 { 0.82 } else { 0.9 };
            let line = Path::line(toward(part, radius * inner), toward(part, radius));
            let color = if part < left { INK } else { faded(MUTED, 0.3) };
            frame.stroke(&line, Stroke::default().with_color(color).with_width(2.0));
        }
        let hand = Path::line(center, toward(left, radius * 0.72));
        frame.stroke(
            &hand,
            Stroke::default().with_color(signal()).with_width(3.0),
        );
        frame.fill(&Path::circle(center, 5.0), signal());
    }

    /// Windows overlapping on a desk; one after the other is picked out,
    /// whole, even where another covers it.
    fn windows(&self, frame: &mut Frame) {
        let area = frame.size();
        let unit = Size::new(area.width * 0.42, area.height * 0.42);
        let places = [
            Point::new(area.width * 0.12, area.height * 0.16),
            Point::new(area.width * 0.36, area.height * 0.28),
            Point::new(area.width * 0.24, area.height * 0.44),
        ];
        let chosen = (self.cycle(6.0) * 3.0) as usize % 3;
        for corner in &places {
            frame.fill_rectangle(*corner, unit, PANEL);
            frame.fill_rectangle(*corner, unit, faded(INK, 0.05));
            draw::outline(frame, *corner, unit, faded(INK, 0.4), 1.0);
            // A title bar with its three dots.
            let bar = Size::new(unit.width, 18.0);
            frame.fill_rectangle(*corner, bar, faded(INK, 0.08));
            for dot in 0..3 {
                let at = *corner + Vector::new(12.0 + 10.0 * dot as f32, 9.0);
                frame.fill(&Path::circle(at, 2.5), faded(INK, 0.35));
            }
        }
        // The chosen one is drawn again on top, as Seized Desktop takes it.
        if let Some(corner) = places.get(chosen) {
            let lift = Vector::new(0.0, -6.0 * ease((self.cycle(2.0) * 3.0).min(1.0)));
            draw::outline(frame, *corner + lift, unit, faded(signal(), 0.9), 2.0);
            draw::corners(
                frame,
                *corner + lift + Vector::new(-8.0, -8.0),
                Size::new(unit.width + 16.0, unit.height + 16.0),
                14.0,
                signal(),
                2.0,
            );
        }
    }

    /// A slide with a red dot that circles over it, a fading trail behind.
    fn laser(&self, frame: &mut Frame) {
        let area = frame.size();
        let slide = Size::new(area.width * 0.62, area.height * 0.5);
        let corner = Point::new((area.width - slide.width) / 2.0, area.height * 0.22);
        frame.fill_rectangle(corner, slide, faded(INK, 0.06));
        draw::outline(frame, corner, slide, faded(INK, 0.3), 1.0);
        for (line, width) in [(0.0, 0.7), (1.0, 0.5), (2.0, 0.6)] {
            let at = corner + Vector::new(slide.width * 0.08, slide.height * (0.22 + line * 0.2));
            frame.fill_rectangle(at, Size::new(slide.width * width, 6.0), faded(INK, 0.35));
        }
        let center = corner + Vector::new(slide.width / 2.0, slide.height / 2.0);
        let place = |turn: f32| {
            let angle = turn * std::f32::consts::TAU;
            center
                + Vector::new(
                    angle.cos() * slide.width * 0.3,
                    (angle * 2.0).sin() * slide.height * 0.25,
                )
        };
        let now = self.cycle(4.0);
        let red = iced::Color::from_rgb8(255, 45, 45);
        for step in 1..14 {
            let ago = step as f32 * 0.008;
            let from = place(now - ago);
            let to = place(now - ago + 0.008);
            let left = 1.0 - step as f32 / 14.0;
            frame.stroke(
                &canvas::Path::line(from, to),
                canvas::Stroke::default()
                    .with_color(iced::Color {
                        a: 0.6 * left,
                        ..red
                    })
                    .with_width(7.0 * left.max(0.2))
                    .with_line_cap(canvas::LineCap::Round),
            );
        }
        let dot = place(now);
        frame.fill(
            &canvas::Path::circle(dot, 18.0),
            iced::Color { a: 0.18, ..red },
        );
        frame.fill(&canvas::Path::circle(dot, 8.0), red);
        frame.fill(
            &canvas::Path::circle(dot, 3.0),
            iced::Color::from_rgba(1.0, 1.0, 1.0, 0.85),
        );
    }

    /// A grid of glyphs; one after the other is picked and grows.
    fn glyphs(&self, frame: &mut Frame) {
        const GLYPHS: [&str; 12] = ["→", "✓", "€", "★", "♥", "…", "°", "±", "©", "∞", "½", "⌘"];
        let area = frame.size();
        let step = Vector::new(area.width * 0.16, area.height * 0.2);
        let corner = Point::new(area.width * 0.18, area.height * 0.22);
        let chosen = (self.cycle(7.0) * GLYPHS.len() as f32) as usize % GLYPHS.len();
        for (place, glyph) in GLYPHS.iter().enumerate() {
            let (column, row) = ((place % 4) as f32, (place / 4) as f32);
            let center =
                corner + Vector::new(step.x * column + step.x / 2.0, step.y * row + step.y / 2.0);
            let is_chosen = place == chosen;
            let size = Size::new(step.x * 0.8, step.y * 0.8);
            let top_left = center - Vector::new(size.width / 2.0, size.height / 2.0);
            if is_chosen {
                frame.fill_rectangle(top_left, size, faded(INK, 0.1));
                draw::outline(frame, top_left, size, faded(signal(), 0.9), 1.5);
            }
            frame.fill_text(canvas::Text {
                content: (*glyph).to_owned(),
                position: center,
                color: if is_chosen { INK } else { faded(INK, 0.55) },
                size: (if is_chosen { 34.0 } else { 26.0 }).into(),
                align_x: iced::alignment::Horizontal::Center.into(),
                align_y: iced::alignment::Vertical::Center,
                ..canvas::Text::default()
            });
        }
    }

    /// A countdown of three, then the screen freezes.
    fn later(&self, frame: &mut Frame) {
        let area = frame.size();
        let center = Point::new(area.width / 2.0, area.height / 2.0);
        let time = self.cycle(4.0) * 4.0;
        let radius = area.height * 0.26;
        if time < 3.0 {
            let left = 3 - time as u32;
            let part = time.fract();
            let ring = Path::circle(center, radius);
            frame.stroke(
                &ring,
                Stroke::default()
                    .with_color(faded(INK, 0.15))
                    .with_width(2.0),
            );
            // The arc that runs out within each second.
            let arc = Path::new(|path| {
                let steps = 48;
                for step in 0..=steps {
                    let turn = (1.0 - part) * step as f32 / steps as f32;
                    let (sin, cos) = (turn * std::f32::consts::TAU).sin_cos();
                    let point = center + Vector::new(sin * radius, -cos * radius);
                    if step == 0 {
                        path.move_to(point);
                    } else {
                        path.line_to(point);
                    }
                }
            });
            frame.stroke(&arc, Stroke::default().with_color(signal()).with_width(3.0));
            draw::label(
                frame,
                left.to_string(),
                center + Vector::new(-5.0, -8.0),
                INK,
            );
        } else {
            // Frozen: brackets lock on around the whole desk.
            let corner = Point::new(area.width * 0.12, area.height * 0.14);
            let size = Size::new(area.width * 0.76, area.height * 0.72);
            frame.fill_rectangle(corner, size, faded(INK, 0.05));
            draw::corners(frame, corner, size, 18.0, signal(), 2.0);
            draw::label(frame, "frozen", corner + Vector::new(14.0, 12.0), MUTED);
        }
    }

    /// Pictures side by side, chosen one after the other.
    fn shelf(&self, frame: &mut Frame) {
        const COLUMNS: usize = 3;
        const ROWS: usize = 3;
        let area = frame.size();
        let step = Vector::new(area.width * 0.27, area.height * 0.27);
        let tile = Size::new(step.x * 0.86, step.y * 0.8);
        let corner = Point::new(area.width * 0.115, area.height * 0.115);
        // Not in order, as when searching.
        let chosen = [4, 2, 6, 1, 8][(self.cycle(5.0) * 5.0) as usize % 5];
        for place in 0..COLUMNS * ROWS {
            let (column, row) = ((place % COLUMNS) as f32, (place / COLUMNS) as f32);
            let at = corner + Vector::new(step.x * column, step.y * row);
            let is_chosen = place == chosen;
            let ink = if is_chosen { signal() } else { INK };
            frame.fill_rectangle(at, tile, faded(ink, if is_chosen { 0.22 } else { 0.07 }));
            draw::outline(
                frame,
                at,
                tile,
                faded(ink, if is_chosen { 1.0 } else { 0.4 }),
                1.5,
            );
            for line in 0..=place % 3 {
                frame.fill_rectangle(
                    at + Vector::new(10.0, 10.0 + line as f32 * 12.0),
                    Size::new(tile.width * (0.65 - line as f32 * 0.15), 5.0),
                    faded(ink, 0.5),
                );
            }
        }
    }

    /// Cards that slide in on top of a growing stack.
    fn clips(&self, frame: &mut Frame) {
        let area = frame.size();
        let card = Size::new(area.width * 0.5, area.height * 0.3);
        let place = Point::new(area.width * 0.16, area.height * 0.54);
        let behind = Vector::new(area.width * 0.06, area.height * -0.11);
        let arrival = ease((self.cycle(2.2) * 2.0).min(1.0));

        // From the back to the front. Everything moves back one place while the
        // new card arrives.
        for depth in (0..4).rev() {
            let position = depth as f32 + arrival - 1.0;
            let (corner, alpha) = if depth == 0 {
                let below = Vector::new(0.0, area.height * 0.2 * (1.0 - arrival));
                (place + below, arrival)
            } else {
                (place + behind * position, 1.0 - position / 3.0)
            };
            let alpha = alpha.clamp(0.0, 1.0);
            frame.fill_rectangle(corner, card, faded(PANEL, alpha));
            let edge = if depth == 0 { signal() } else { INK };
            draw::outline(frame, corner, card, faded(edge, 0.75 * alpha), 1.5);
            for (line, width) in [0.62, 0.4].into_iter().enumerate() {
                frame.fill_rectangle(
                    corner + Vector::new(14.0, 16.0 + line as f32 * 18.0),
                    Size::new(card.width * width, 7.0),
                    faded(INK, 0.5 * alpha),
                );
            }
        }
    }

    /// A framed region with a running clock and a level meter.
    fn recording(&self, frame: &mut Frame) {
        let area = frame.size();
        let corner = Point::new(area.width * 0.14, area.height * 0.18);
        let size = Size::new(area.width * 0.72, area.height * 0.62);
        draw::corners(frame, corner, size, 18.0, INK, 2.0);

        let lit = self.cycle(1.0) < 0.6;
        let light = if lit { signal() } else { faded(signal(), 0.25) };
        let dot = corner + Vector::new(22.0, 22.0);
        frame.fill(&Path::circle(dot, 5.0), light);
        let seconds = self.elapsed.as_secs();
        draw::label(
            frame,
            format!(
                "{:02}:{:02}.{:02}",
                seconds / 60,
                seconds % 60,
                self.elapsed.subsec_millis() / 10
            ),
            dot + Vector::new(14.0, -9.0),
            INK,
        );

        let bars = 28;
        let gap = (size.width - 44.0) / bars as f32;
        let time = self.elapsed.as_secs_f32();
        for bar in 0..bars {
            let at = bar as f32;
            let level = (at * 0.9 + time * 5.0).sin() * (at * 0.37 - time * 2.3).cos();
            let height = 4.0 + level.abs() * size.height * 0.38;
            let x = corner.x + 22.0 + at * gap;
            let color = if bar == bars - 1 {
                signal()
            } else {
                faded(INK, 0.5)
            };
            frame.fill_rectangle(
                Point::new(x, corner.y + size.height * 0.62 - height / 2.0),
                Size::new(gap * 0.45, height),
                color,
            );
        }
    }
}

/// Scales the desk to fit a drawing, centred.
struct Fit {
    desk: Rect,
    scale: f32,
    offset: Vector,
}

impl Fit {
    fn new(desk: Rect, area: Size, margin: f32) -> Self {
        let (width, height) = (desk.width.max(1) as f32, desk.height.max(1) as f32);
        let scale =
            ((area.width - 2.0 * margin) / width).min((area.height - 2.0 * margin) / height);
        Self {
            desk,
            scale,
            offset: Vector::new(
                (area.width - width * scale) / 2.0,
                (area.height - height * scale) / 2.0,
            ),
        }
    }

    fn place(&self, area: Rect) -> (Point, Size) {
        let corner = Point::new(
            (area.x - self.desk.x) as f32 * self.scale,
            (area.y - self.desk.y) as f32 * self.scale,
        );
        (
            corner + self.offset,
            Size::new(
                area.width as f32 * self.scale,
                area.height as f32 * self.scale,
            ),
        )
    }
}

fn grid(frame: &mut Frame) {
    const STEP: f32 = 22.0;
    let dot: Color = faded(INK, 0.1);
    let size = frame.size();
    let mut y = STEP / 2.0;
    while y < size.height {
        let mut x = STEP / 2.0;
        while x < size.width {
            frame.fill_rectangle(Point::new(x, y), Size::new(1.0, 1.0), dot);
            x += STEP;
        }
        y += STEP;
    }
}

/// Starts and stops gently.
fn ease(progress: f32) -> f32 {
    progress * progress * (3.0 - 2.0 * progress)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_desk_is_centred_and_keeps_its_shape() {
        let desk = Rect::new(-100, 0, 200, 100);
        let fit = Fit::new(desk, Size::new(420.0, 420.0), 10.0);
        let (corner, size) = fit.place(desk);
        assert_eq!(size, Size::new(400.0, 200.0));
        assert_eq!(corner, Point::new(10.0, 110.0));
    }
}
