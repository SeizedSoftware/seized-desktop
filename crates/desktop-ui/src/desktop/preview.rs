//! A small picture of the desktop, as the setup makes it.

use desktop_core::shell::{Bar, Corner, Edge, Mode, Part, Place, ShellConfig, WidgetKind};
use iced::{
    Color, Point, Rectangle, Renderer, Size, Theme, Vector, mouse,
    widget::canvas::{self, Frame, Geometry},
};

use crate::{
    theme::{INK, MUTED, PANEL, faded, signal},
    widgets::draw,
};

/// Everything on the desktop but the wallpaper, which lies under this.
pub struct Preview<'a> {
    pub config: &'a ShellConfig,
    /// Whether the bar is there at all.
    pub is_on: bool,
}

/// How wide a real screen is that this stands for, in logical pixels.
const SCREEN: f32 = 1500.0;

impl<Message> canvas::Program<Message> for Preview<'_> {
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
        let scale = bounds.width / SCREEN;
        let whole = Rectangle::with_size(bounds.size());
        let bar = &self.config.bar;
        // Thicker than life, so it can be seen what is on it.
        let thick = (bar.thickness() as f32 * scale * 1.7).max(14.0);
        let (strip, free) = split(whole, bar.edge, thick);
        let free = if self.is_on && !bar.autohide {
            free
        } else {
            whole
        };
        windows(&mut frame, free, self.config);
        if self.is_on {
            for widget in &self.config.widgets {
                let corner = widget.corner;
                let of_corner = self.config.widgets.iter();
                let above = of_corner
                    .take_while(|one| one.kind != widget.kind)
                    .filter(|one| one.corner == corner)
                    .map(|one| height(one.kind) + 6.0)
                    .sum();
                draw_widget(&mut frame, free, widget.kind, corner, above);
            }
            strip_of(&mut frame, strip, bar);
        }
        vec![frame.into_geometry()]
    }
}

/// The strip along an edge, and what is left.
fn split(all: Rectangle, edge: Edge, thick: f32) -> (Rectangle, Rectangle) {
    let (mut strip, mut free) = (all, all);
    match edge {
        Edge::Top | Edge::Bottom => {
            strip.height = thick;
            free.height -= thick;
        }
        Edge::Left | Edge::Right => {
            strip.width = thick;
            free.width -= thick;
        }
    }
    match edge {
        Edge::Top => free.y += thick,
        Edge::Left => free.x += thick,
        Edge::Bottom => strip.y = free.height,
        Edge::Right => strip.x = free.width,
    }
    (strip, free)
}

fn windows(frame: &mut Frame, free: Rectangle, config: &ShellConfig) {
    let paper = match config.desktop.theme {
        Some(Mode::Light) => Color::from_rgb8(0xe9, 0xe5, 0xdd),
        _ => Color::from_rgb8(0x24, 0x22, 0x20),
    };
    let accent = if config.desktop.accent {
        signal()
    } else {
        Color::from_rgb8(0x63, 0xd0, 0xdf)
    };
    let (width, height) = (free.width, free.height);
    let places = if config.desktop.tiles == Some(true) {
        let gap = 7.0;
        let half = (width - 3.0 * gap) / 2.0;
        let tall = height - 2.0 * gap;
        [(gap, gap, half, tall), (2.0 * gap + half, gap, half, tall)]
    } else {
        [
            (width * 0.3, height * 0.34, width * 0.42, height * 0.5),
            (width * 0.12, height * 0.16, width * 0.44, height * 0.5),
        ]
    };
    for (at, (x, y, width, height)) in places.into_iter().enumerate() {
        let corner = Point::new(free.x + x, free.y + y);
        let size = Size::new(width, height);
        // The last one is in front and has the keyboard.
        let in_front = at == 1;
        frame.fill_rectangle(
            corner + Vector::new(3.0, 4.0),
            size,
            faded(Color::BLACK, 0.3),
        );
        frame.fill_rectangle(corner, size, paper);
        let title = Size::new(width, 11.0);
        frame.fill_rectangle(corner, title, faded(Color::BLACK, 0.18));
        for (line, long) in [0.5, 0.72, 0.6].into_iter().enumerate() {
            let at = corner + Vector::new(10.0, 22.0 + 11.0 * line as f32);
            let ink = match config.desktop.theme {
                Some(Mode::Light) => faded(Color::BLACK, 0.25),
                _ => faded(INK, 0.25),
            };
            frame.fill_rectangle(at, Size::new((width - 20.0) * long, 3.0), ink);
        }
        if in_front {
            draw::outline(frame, corner, size, accent, 1.5);
        }
    }
}

fn strip_of(frame: &mut Frame, strip: Rectangle, bar: &Bar) {
    let solid = if bar.autohide { 0.5 } else { 0.96 };
    frame.fill_rectangle(strip.position(), strip.size(), faded(PANEL, solid));
    if bar.autohide {
        draw::outline(frame, strip.position(), strip.size(), faded(INK, 0.5), 1.0);
    }
    let upright = bar.edge.is_upright();
    let (long, thick) = if upright {
        (strip.height, strip.width)
    } else {
        (strip.width, strip.height)
    };
    let gap = 7.0;
    for place in [Place::Start, Place::Center, Place::End] {
        let parts = bar.parts(place);
        let lengths = parts.iter().map(|part| length(*part, upright, bar));
        let total: f32 = lengths.clone().map(|length| length + gap).sum();
        let mut at = match place {
            Place::Start => gap,
            Place::Center => (long - total) / 2.0,
            Place::End => long - total,
        };
        for (part, length) in parts.iter().zip(lengths) {
            let (corner, size) = if upright {
                let corner = Point::new(strip.x + thick * 0.28, strip.y + at);
                (corner, Size::new(thick * 0.44, length))
            } else {
                let corner = Point::new(strip.x + at, strip.y + thick * 0.28);
                (corner, Size::new(length, thick * 0.44))
            };
            let color = match part {
                Part::Home | Part::Workspaces => signal(),
                Part::Clock => INK,
                _ => faded(INK, 0.45),
            };
            frame.fill_rectangle(corner, size, color);
            at += length + gap;
        }
    }
}

fn length(part: Part, upright: bool, bar: &Bar) -> f32 {
    match part {
        Part::Windows if bar.titles && !upright => 92.0,
        Part::Windows => 30.0,
        Part::Clock if upright => 16.0,
        Part::Clock if bar.seconds => 54.0,
        Part::Clock => 40.0,
        Part::Load | Part::Tray | Part::Pinned if !upright => 24.0,
        _ => 9.0,
    }
}

fn height(kind: WidgetKind) -> f32 {
    match kind {
        WidgetKind::Clock => 36.0,
        WidgetKind::Notes => 40.0,
        WidgetKind::Timers | WidgetKind::Load => 28.0,
    }
}

fn draw_widget(frame: &mut Frame, free: Rectangle, kind: WidgetKind, corner: Corner, past: f32) {
    let size = Size::new(84.0, height(kind));
    let gap = 9.0;
    let left = free.x + gap;
    let right = free.x + free.width - size.width - gap;
    let top = free.y + gap + past;
    let bottom = free.y + free.height - size.height - gap - past;
    let at = match corner {
        Corner::TopLeft => Point::new(left, top),
        Corner::TopRight => Point::new(right, top),
        Corner::BottomLeft => Point::new(left, bottom),
        Corner::BottomRight => Point::new(right, bottom),
    };
    frame.fill_rectangle(at, size, faded(PANEL, 0.85));
    draw::outline(frame, at, size, faded(INK, 0.25), 1.0);
    let inside = at + Vector::new(8.0, 8.0);
    let wide = size.width - 16.0;
    match kind {
        WidgetKind::Clock => draw::label(frame, "15:42", inside + Vector::new(0.0, 1.0), INK),
        WidgetKind::Timers => {
            frame.fill_rectangle(inside, Size::new(wide, 3.0), faded(INK, 0.3));
            frame.fill_rectangle(inside, Size::new(wide * 0.6, 3.0), signal());
            let words = inside + Vector::new(0.0, 8.0);
            frame.fill_rectangle(words, Size::new(wide * 0.5, 3.0), MUTED);
        }
        WidgetKind::Load => {
            for (line, full) in [0.35, 0.6].into_iter().enumerate() {
                let at = inside + Vector::new(0.0, 8.0 * line as f32);
                frame.fill_rectangle(at, Size::new(wide, 3.0), faded(INK, 0.25));
                frame.fill_rectangle(at, Size::new(wide * full, 3.0), INK);
            }
        }
        WidgetKind::Notes => {
            for (line, long) in [0.8, 1.0, 0.55].into_iter().enumerate() {
                let at = inside + Vector::new(0.0, 9.0 * line as f32);
                frame.fill_rectangle(at, Size::new(wide * long, 3.0), faded(INK, 0.6));
            }
        }
    }
}
