//! Draws the tiles of the home and of a search: covers of several sizes that
//! grow when they are selected, on pages that slide sideways.
//!
//! One widget instead of one for each tile, so all covers are drawn in one go.

use std::{
    cell::{Cell as Shared, RefCell},
    collections::HashMap,
    time::{Duration, Instant},
};

use desktop_core::search::Entry;
use iced::{
    Color, Element, Event, Font, Length, Pixels, Point, Radians, Rectangle, Renderer, Shadow, Size,
    Theme, Vector,
    advanced::{
        Clipboard, Layout, Shell, Widget,
        image::{Image, Renderer as _},
        layout, mouse,
        renderer::{self, Quad, Renderer as _},
        text::{Alignment, LineHeight, Renderer as _, Shaping, Text, Wrapping},
        widget::{Tree, tree},
    },
    alignment::Vertical,
    border, gradient,
    widget::image::Handle,
};

use super::{
    pages::{ACROSS, DOWN, Spot},
    state::{Input, Menu, SHINE, subject},
    view::leave_hint,
};
use crate::{
    covers::Subject,
    theme::{BOLD, FONT, fit},
    widgets::motion::reduced,
};
use desktop_core::shell::Density;

/// At the left and the right of a page.
pub const EDGE: f32 = 60.0;
const ROUND: f32 = 12.0;
/// How much a selected tile grows at each side.
const GROWTH: f32 = 6.0;
const RING: f32 = 4.0;
/// Tiles of other pages, at the edge of the screen.
const FAR: f32 = 0.35;
/// One turn of a wheel, or so many pixels on a touchpad, is a page.
const TURN: f32 = 60.0;
/// A touchpad goes on for a while after the fingers left it.
const REST: Duration = Duration::from_millis(350);

pub struct Wall<'a> {
    menu: &'a Menu,
    zoom: f32,
}

pub fn wall(menu: &Menu, zoom: f32) -> Element<'_, Input> {
    Element::new(Wall { menu, zoom })
}

#[derive(Default)]
struct State {
    /// Names that were cut to fit, by room and size.
    fitted: RefCell<HashMap<(String, u32, u32), String>>,
    /// The size for which the other pages were drawn ahead.
    drawn_for: Shared<Size>,
    scrolled: f32,
    turned: Option<Instant>,
}

/// How large a place is on this screen.
#[derive(Clone, Copy)]
struct Grid {
    start: Point,
    place: Size,
    gap: f32,
    /// From one page to the next.
    page: f32,
}

impl Grid {
    fn area(self, spot: &Spot, slide: f32) -> Rectangle {
        let cell = spot.cell;
        let length = |places: i32, one: f32| places as f32 * (one + self.gap) - self.gap;
        Rectangle {
            x: self.start.x
                + (spot.page as f32 - slide) * self.page
                + cell.x as f32 * (self.place.width + self.gap),
            y: self.start.y + cell.y as f32 * (self.place.height + self.gap),
            width: length(cell.width, self.place.width),
            height: length(cell.height, self.place.height),
        }
    }
}

impl Wall<'_> {
    fn grid(&self, bounds: Rectangle) -> Grid {
        let gap = match self.menu.config.look.density {
            Density::Roomy => 16.0,
            Density::Compact => 8.0,
        } * self.zoom;
        let edge = EDGE * self.zoom;
        let width = bounds.width - 2.0 * edge;
        Grid {
            start: Point::new(bounds.x + edge, bounds.y),
            place: Size::new(
                (width - gap * (ACROSS - 1) as f32) / ACROSS as f32,
                (bounds.height - gap * (DOWN - 1) as f32) / DOWN as f32,
            ),
            gap,
            page: width + 2.0 * gap,
        }
    }

    /// The result under the pointer.
    fn at(&self, grid: Grid, pointer: Point) -> Option<usize> {
        let slide = self.menu.motion.slide.value;
        let mut spots = self.menu.spots.iter();
        spots.position(|spot| grid.area(spot, slide).contains(pointer))
    }

    /// Has the covers in view drawn, and then those on the other pages.
    fn prepare(&self, state: &State, bounds: Rectangle, areas: &[(usize, Rectangle)], grid: Grid) {
        let menu = self.menu;
        let wanted = |place: usize| {
            let area = grid.area(&menu.spots[place], 0.0);
            (subject(&menu.results[place]), (area.width, area.height))
        };
        menu.covers
            .show(areas.iter().map(|(place, _)| wanted(*place)));
        if menu.is_browsing() && state.drawn_for.replace(bounds.size()) != bounds.size() {
            menu.covers.show_later((0..menu.spots.len()).map(wanted));
        }
    }

    fn tile(
        &self,
        renderer: &mut Renderer,
        state: &State,
        place: usize,
        area: Rectangle,
        alpha: f32,
    ) {
        let menu = self.menu;
        let lit = menu.motion.lit(place);
        let entry = &menu.results[place];
        let subject = subject(entry);
        let drawn = area.expand(GROWTH * self.zoom * lit);
        let round = border::radius(ROUND * self.zoom);
        if lit > 0.0 {
            renderer.fill_quad(
                Quad {
                    bounds: drawn.expand(RING * self.zoom * lit),
                    border: border::rounded((ROUND + RING) * self.zoom),
                    shadow: Shadow {
                        color: Color::BLACK.scale_alpha(0.6 * lit),
                        offset: Vector::new(0.0, 18.0 * self.zoom * lit),
                        blur_radius: 44.0 * self.zoom,
                    },
                    ..Quad::default()
                },
                Color::WHITE.scale_alpha(lit),
            );
        } else {
            renderer.fill_quad(
                Quad {
                    bounds: drawn,
                    border: border::rounded(round),
                    shadow: Shadow {
                        color: Color::BLACK.scale_alpha(0.3 * alpha),
                        offset: Vector::new(0.0, 5.0 * self.zoom),
                        blur_radius: 14.0 * self.zoom,
                    },
                    ..Quad::default()
                },
                Color::BLACK.scale_alpha(0.3 * alpha),
            );
        }
        // The drawing comes a little closer than its frame.
        let inside = Rectangle {
            x: drawn.x - 0.03 * lit * drawn.width,
            y: drawn.y - 0.03 * lit * drawn.height,
            width: drawn.width * (1.0 + 0.06 * lit),
            height: drawn.height * (1.0 + 0.06 * lit),
        };
        let cover = menu.covers.get(&subject, (area.width, area.height));
        for handle in [Some(cover.soft), cover.sharp].into_iter().flatten() {
            picture(renderer, handle, inside, drawn, round, alpha);
        }
        self.words(renderer, state, entry, &subject, place, area, alpha);
    }

    #[expect(clippy::too_many_arguments, reason = "all of them are one tile")]
    fn words(
        &self,
        renderer: &mut Renderer,
        state: &State,
        entry: &Entry,
        subject: &Subject,
        place: usize,
        area: Rectangle,
        alpha: f32,
    ) {
        let zoom = self.zoom;
        let cell = self.menu.spots[place].cell;
        let is_large = cell.width * cell.height >= 12;
        let (size, hint_size, edge) = match (is_large, cell.width, cell.height) {
            (true, ..) => (42.0, Some(21.0), 30.0),
            (_, _, 2..) => (20.0, Some(16.0), 18.0),
            (_, 1, _) => (16.0, None, 13.0),
            _ => (19.0, None, 17.0),
        };
        let (size, edge) = (size * zoom, edge * zoom);
        let hint_size = hint_size.map(|size| size * zoom);
        let (name, hint) = self.names(entry);
        let room = area.width - 2.0 * edge;
        let mut bottom = area.y + area.height - edge * 0.8;
        let white = Color::WHITE.scale_alpha(alpha);
        let mut write = |words: &str, size: f32, font: Font, color: Color| {
            let key = (words.to_owned(), room.to_bits(), size.to_bits());
            let mut fitted = state.fitted.borrow_mut();
            let words = fitted
                .entry(key)
                .or_insert_with(|| fit(words, room, size, font));
            let at = Point::new(area.x + edge, bottom);
            line(
                renderer,
                words.clone(),
                at,
                size,
                font,
                color,
                (Alignment::Left, Vertical::Bottom),
            );
            bottom -= size * 1.3;
        };
        if let Some(size) = hint_size.filter(|_| !hint.is_empty()) {
            write(hint, size, FONT, white.scale_alpha(0.85));
        }
        write(name, size, BOLD, white);

        let middle = Point::new(area.center_x(), area.y + area.height * 0.42);
        let center = (Alignment::Center, Vertical::Center);
        match subject {
            Subject::Program(id) if !self.menu.covers.has_icon(id) => {
                let of = match entry {
                    Entry::Window(window) => &window.app,
                    _ => name,
                };
                let first = of.chars().find(|one| one.is_alphanumeric()).unwrap_or('·');
                let size = area.width.min(area.height) * 0.42;
                let letter = first.to_uppercase().to_string();
                line(renderer, letter, middle, size, BOLD, white, center);
            }
            Subject::Answer => {
                // Smaller when it is long, so it stays on one line.
                let count = name.chars().count().max(1) as f32;
                let size = (1.5 * area.width / count).min(area.height * 0.25);
                line(renderer, name.to_owned(), middle, size, BOLD, white, center);
            }
            _ => {}
        }
        let badge = match entry {
            Entry::Window(_) if cell.width > 1 => "Open",
            Entry::Tool(tool) if !tool.is_ready() => "Planned",
            _ => return,
        };
        let (wide, high) = (
            if badge.len() > 4 { 84.0 } else { 62.0 } * zoom,
            27.0 * zoom,
        );
        let corner = Point::new(
            area.x + area.width - wide - 14.0 * zoom,
            area.y + 14.0 * zoom,
        );
        let bounds = Rectangle::new(corner, Size::new(wide, high));
        // On top of the cover, which a layer of its own takes care of.
        renderer.with_layer(bounds, |renderer| {
            renderer.fill_quad(
                Quad {
                    bounds,
                    border: border::rounded(high / 2.0),
                    ..Quad::default()
                },
                Color::BLACK.scale_alpha(0.62 * alpha),
            );
            line(
                renderer,
                badge.to_owned(),
                bounds.center(),
                14.0 * zoom,
                FONT,
                white,
                center,
            );
        });
    }

    /// The name of an entry and a few words about it.
    fn names<'b>(&self, entry: &'b Entry) -> (&'b str, &'b str) {
        match entry {
            Entry::Tool(tool) => (tool.name, tool.hint),
            Entry::Window(window) if window.title == window.app => (&window.title, ""),
            Entry::Window(window) => (&window.title, &window.app),
            Entry::App(app) => (&app.name, "Program"),
            Entry::Leave(how) if self.menu.sure == Some(*how) => {
                (how.name(), "Press Enter again to do it")
            }
            Entry::Leave(how) => (how.name(), leave_hint(*how)),
            Entry::Answer(answer) => (answer, "Press Enter to copy it"),
        }
    }

    /// Light that goes over a tile once it is selected.
    fn shine(&self, renderer: &mut Renderer, area: Rectangle) {
        let at = self.menu.since_selected().as_secs_f32() / SHINE.as_secs_f32();
        if at >= 1.0 || reduced() {
            return;
        }
        let bounds = area.expand(GROWTH * self.zoom);
        // Fast at first, from before the left edge to past the right one.
        let middle = -0.3 + 1.6 * (1.0 - (1.0 - at).powi(3));
        let light = |alpha| Color::WHITE.scale_alpha(alpha * (1.0 - at));
        let stops = [(-0.2, 0.0), (0.0, 0.34), (0.2, 0.0)];
        let band = stops.into_iter().fold(
            gradient::Linear::new(Radians(1.9)),
            |band, (from, alpha)| {
                // The ends of the gradient keep their color, so a stop beyond
                // one has to be at it.
                band.add_stop((middle + from).clamp(0.0, 1.0), light(alpha))
            },
        );
        if !(0.0..=1.0).contains(&middle) {
            return;
        }
        renderer.with_layer(bounds, |renderer| {
            renderer.fill_quad(
                Quad {
                    bounds,
                    border: border::rounded(ROUND * self.zoom),
                    ..Quad::default()
                },
                band,
            );
        });
    }
}

fn picture(
    renderer: &mut Renderer,
    handle: Handle,
    bounds: Rectangle,
    clip: Rectangle,
    round: border::Radius,
    alpha: f32,
) {
    let image = Image {
        border_radius: round,
        ..Image::new(handle).opacity(alpha)
    };
    renderer.draw_image(image, bounds, clip);
}

fn line(
    renderer: &mut Renderer,
    content: String,
    at: Point,
    size: f32,
    font: Font,
    color: Color,
    (align_x, align_y): (Alignment, Vertical),
) {
    let text = Text {
        content,
        // The words were cut to fit already. Without an end, they would wrap
        // at every letter.
        bounds: Size::new(1e4, 1e4),
        size: Pixels(size),
        line_height: LineHeight::default(),
        font,
        align_x,
        align_y,
        shaping: Shaping::Advanced,
        wrapping: Wrapping::None,
    };
    renderer.fill_text(text, at, color, Rectangle::INFINITE);
}

impl Widget<Input, Theme, Renderer> for Wall<'_> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::Node::new(limits.max())
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        _: &Theme,
        _: &renderer::Style,
        layout: Layout<'_>,
        _: mouse::Cursor,
        _: &Rectangle,
    ) {
        let state = tree.state.downcast_ref::<State>();
        let bounds = layout.bounds();
        let grid = self.grid(bounds);
        let slide = self.menu.motion.slide.value;
        let areas = self.menu.spots.iter().map(|spot| grid.area(spot, slide));
        let areas: Vec<_> = areas
            .enumerate()
            .filter(|(_, area)| area.x < bounds.x + bounds.width && area.x + area.width > bounds.x)
            .collect();
        self.prepare(state, bounds, &areas, grid);
        let alpha = |place: usize| {
            let away = (self.menu.spots[place].page as f32 - slide).abs().min(1.0);
            1.0 + (FAR - 1.0) * away
        };
        let (lit, others): (Vec<_>, Vec<_>) = areas
            .into_iter()
            .partition(|(place, _)| self.menu.motion.lit(*place) > 0.0);
        for (place, area) in others {
            self.tile(renderer, state, place, area, alpha(place));
        }
        // What grows goes over its neighbours, the brightest on top.
        let mut lit = lit;
        lit.sort_by(|(a, _), (b, _)| {
            let motion = &self.menu.motion;
            motion.lit(*a).total_cmp(&motion.lit(*b))
        });
        for (place, area) in lit {
            let around = area.expand(80.0 * self.zoom);
            renderer.with_layer(around, |renderer| {
                self.tile(renderer, state, place, area, alpha(place));
            });
            if place == self.menu.selected {
                self.shine(renderer, area);
            }
        }
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _: &Renderer,
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, Input>,
        _: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let Some(pointer) = cursor.position_over(bounds) else {
            return;
        };
        let under = || self.at(self.grid(bounds), pointer);
        match event {
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                let menu = self.menu;
                // What slides under the pointer, or is on the next page, is
                // not what it points at.
                if let Some(place) = under()
                    && (place != menu.selected || menu.leaving.is_some())
                    && menu.spots[place].page == menu.page()
                    && menu.motion.slide.is_settled()
                {
                    shell.publish(Input::Select(place));
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let Some(place) = under() {
                    shell.publish(Input::Press(place));
                    shell.capture_event();
                }
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                let state = tree.state.downcast_mut::<State>();
                let more = |x: f32, y: f32| if x.abs() > y.abs() { -x } else { -y };
                let now = Instant::now();
                if state.turned.is_some_and(|last| now - last < REST) {
                    state.scrolled = 0.0;
                    return;
                }
                state.scrolled += match *delta {
                    mouse::ScrollDelta::Lines { x, y } => more(x, y) * TURN,
                    mouse::ScrollDelta::Pixels { x, y } => more(x, y),
                };
                if state.scrolled.abs() >= TURN {
                    let by = if state.scrolled > 0.0 { 1 } else { -1 };
                    state.scrolled = 0.0;
                    state.turned = Some(now);
                    shell.publish(Input::Turn(by));
                }
                shell.capture_event();
            }
            _ => {}
        }
    }

    fn mouse_interaction(
        &self,
        _: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _: &Rectangle,
        _: &Renderer,
    ) -> mouse::Interaction {
        let bounds = layout.bounds();
        let pointer = cursor.position_over(bounds);
        match pointer.and_then(|pointer| self.at(self.grid(bounds), pointer)) {
            Some(_) => mouse::Interaction::Pointer,
            None => mouse::Interaction::default(),
        }
    }
}
