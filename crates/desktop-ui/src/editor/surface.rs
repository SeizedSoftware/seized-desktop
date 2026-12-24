//! Puts the screenshot, the drawing and added pictures on top of each other.

use std::{cell::RefCell, sync::Arc};

use desktop_annotate::{Backdrop, Bounds, Layer, layers};
use desktop_core::{Area, Frame};
use iced::{
    Color, ContentFit, Degrees, Element, Gradient,
    Length::Fill,
    Point, Rectangle, Shadow, Size, Vector, border, gradient,
    widget::{canvas as drawing_area, container, image, pin, responsive, space, stack},
};

use super::{
    canvas::{Paper, Sheet, color},
    state::{Editor, Input},
    viewport::Viewport,
};
use crate::theme::faded;

pub fn surface<'a>(
    editor: &'a Editor,
    still: &'a image::Handle,
    pictures: &'a Pictures,
) -> Element<'a, Input> {
    responsive(move |space| {
        let viewport = Viewport::fit(editor.size(), editor.margin(), editor.scale(), space);
        let area = viewport.area();
        let whole = Rectangle::new(Point::ORIGIN, area.size());
        let backdrop = editor.drawing().backdrop;
        let radius = match backdrop {
            Some(_) => Backdrop::radius(editor.size()) * viewport.zoom(),
            None => 0.0,
        };
        let bottom = on_paper(image(still.clone()).border_radius(radius), whole, area);
        let behind = backdrop.map(|backdrop| behind(backdrop, editor, viewport, radius));
        let drawn = layers(editor.shapes(), editor.size());
        let drawn = drawn.into_iter().map(|layer| match layer {
            Layer::Figures(figures) => drawing_area(Sheet { figures, viewport })
                .width(Fill)
                .height(Fill)
                .into(),
            Layer::Picture(picture, place) => {
                let picture = image(pictures.added(&picture));
                on_paper(picture, on_screen(viewport, place), area)
            }
            Layer::Zoom(source, place) => {
                let picture = image(pictures.part(editor.frame(), source));
                on_paper(picture, on_screen(viewport, place), area)
            }
        });
        let paper = drawing_area(Paper { editor, viewport })
            .width(Fill)
            .height(Fill);
        // Each part is a layer of its own: pictures on one canvas would always
        // be on top of its lines.
        let below = stack(behind.into_iter().chain([bottom]).chain(drawn))
            .width(Fill)
            .height(Fill);
        // The number of layers below changes while the user draws. The paper has
        // to keep its place, or it forgets that the button is down.
        stack![below, paper].into()
    })
    .into()
}

/// The background, with the shadow of the screenshot on it.
fn behind<'a>(
    backdrop: Backdrop,
    editor: &Editor,
    viewport: Viewport,
    radius: f32,
) -> Element<'a, Input> {
    let (from, to) = backdrop.colors();
    let margin = editor.margin() as f32 * viewport.zoom();
    let area = viewport.area();
    let shadow = Shadow {
        color: faded(Color::BLACK, 0.45),
        offset: Vector::new(0.0, margin * 0.17),
        blur_radius: margin * 0.7,
    };
    let sheet = container(space())
        .width(area.width)
        .height(area.height)
        .style(move |_| container::Style {
            shadow,
            border: border::rounded(radius),
            // A shadow only shows around something.
            background: Some(Color::BLACK.into()),
            ..container::Style::default()
        });
    let colors = gradient::Linear::new(Degrees(135.0))
        .add_stop(0.0, color(from))
        .add_stop(1.0, color(to));
    let paper = container(sheet)
        .width(area.width + 2.0 * margin)
        .height(area.height + 2.0 * margin)
        .padding(margin)
        .clip(true)
        .style(move |_| container::background(Gradient::Linear(colors)));
    pin(paper)
        .position(Point::new(area.x - margin, area.y - margin))
        .into()
}

/// Where a part of the screenshot is, from the corner of the screenshot.
fn on_screen(viewport: Viewport, place: Bounds) -> Rectangle {
    let corner = viewport.area().position();
    let from = viewport.to_screen(desktop_annotate::Point::new(place.left, place.top));
    let to = viewport.to_screen(desktop_annotate::Point::new(place.right, place.bottom));
    Rectangle::new(
        Point::new(from.x - corner.x, from.y - corner.y),
        Size::new(to.x - from.x, to.y - from.y),
    )
}

/// A picture at `place` on the screenshot, which is at `area`. What sticks out
/// is cut off.
fn on_paper<'a>(
    picture: image::Image<image::Handle>,
    place: Rectangle,
    area: Rectangle,
) -> Element<'a, Input> {
    let picture = picture
        .width(place.width)
        .height(place.height)
        .content_fit(ContentFit::Fill)
        .filter_method(image::FilterMethod::Linear);
    let paper = container(pin(picture).position(place.position()))
        .width(area.width)
        .height(area.height)
        .clip(true);
    pin(paper).position(area.position()).into()
}

/// The pictures on top of the screenshot, ready to show. Making them again for
/// every redraw would be slow.
#[derive(Default)]
pub struct Pictures {
    added: RefCell<Vec<(Arc<Frame>, image::Handle)>>,
    /// Parts of the screenshot under a magnifying glass.
    parts: RefCell<Vec<(Area, image::Handle)>>,
}

impl Pictures {
    fn added(&self, picture: &Arc<Frame>) -> image::Handle {
        let mut known = self.added.borrow_mut();
        if let Some((_, handle)) = known.iter().find(|(one, _)| Arc::ptr_eq(one, picture)) {
            return handle.clone();
        }
        let handle = handle(picture);
        known.push((Arc::clone(picture), handle.clone()));
        handle
    }

    fn part(&self, frame: &Frame, area: Area) -> image::Handle {
        /// While the user drags, every step is another part.
        const KEPT: usize = 12;
        let mut known = self.parts.borrow_mut();
        if let Some((_, handle)) = known.iter().find(|(one, _)| *one == area) {
            return handle.clone();
        }
        let handle = frame.crop(area).map_or_else(
            |_| image::Handle::from_rgba(0, 0, Vec::new()),
            |part| handle(&part),
        );
        if known.len() == KEPT {
            known.remove(0);
        }
        known.push((area, handle.clone()));
        handle
    }
}

fn handle(picture: &Frame) -> image::Handle {
    let size = picture.size();
    image::Handle::from_rgba(size.width, size.height, picture.pixels().to_vec())
}

#[cfg(test)]
mod tests {
    use iced::{
        Event, Pixels, Renderer,
        advanced::{clipboard, renderer::Headless},
        futures::executor::block_on,
        mouse::{self, Button::Left, Cursor},
    };
    use iced_runtime::user_interface::{Cache, UserInterface};

    use desktop_annotate::ShapeKind;

    use super::*;
    use crate::{editor::palette::Tool, theme};

    /// Sends one event at a time and draws anew after each, as the window does.
    fn drag(editor: &mut Editor, renderer: &mut Renderer, cache: Cache, path: &[Point]) -> Cache {
        let size = editor.size();
        let pixels = editor.frame().pixels().to_vec();
        let still = image::Handle::from_rgba(size.width, size.height, pixels);
        let pictures = Pictures::default();
        let moves = path
            .iter()
            .map(|place| (*place, mouse::Event::CursorMoved { position: *place }));
        let mut events: Vec<_> = moves.collect();
        events.insert(1, (path[0], mouse::Event::ButtonPressed(Left)));
        events.push((path[path.len() - 1], mouse::Event::ButtonReleased(Left)));
        let mut cache = cache;
        for (place, event) in events {
            let mut inputs = Vec::new();
            let view = surface(editor, &still, &pictures);
            let mut window = UserInterface::build(view, Size::new(1000.0, 800.0), cache, renderer);
            let _ = window.update(
                &[Event::Mouse(event)],
                Cursor::Available(place),
                renderer,
                &mut clipboard::Null,
                &mut inputs,
            );
            cache = window.into_cache();
            for input in inputs {
                editor.update(input);
            }
        }
        cache
    }

    fn setup() -> (Editor, Renderer) {
        let size = desktop_core::Size::new(600, 400);
        let frame = Frame::from_rgba(size, vec![200; 600 * 400 * 4]).unwrap();
        let backend = Some("tiny-skia");
        let renderer = block_on(<Renderer as Headless>::new(
            theme::FONT,
            Pixels(16.0),
            backend,
        ))
        .unwrap();
        (Editor::new(Arc::new(frame), 1.0, Backdrop::Ember), renderer)
    }

    #[test]
    fn a_new_shape_moves_and_a_crop_works_the_first_time() {
        let (mut editor, mut renderer) = setup();
        let path = |points: [(f32, f32); 3]| points.map(|(x, y)| Point::new(x, y));
        let mut cache = Cache::new();
        for (tool, points) in [
            (Tool::Box, [(300.0, 300.0), (350.0, 330.0), (450.0, 400.0)]),
            (
                Tool::Select,
                [(350.0, 350.0), (360.0, 350.0), (400.0, 380.0)],
            ),
        ] {
            editor.update(Input::Pick(tool));
            cache = drag(&mut editor, &mut renderer, cache, &path(points));
        }
        let shapes = &editor.drawing().shapes;
        assert_eq!(shapes.len(), 1);
        // The screenshot starts at (200, 200).
        let ShapeKind::Box(from, to) = &shapes[0].kind else {
            panic!("a box was drawn");
        };
        assert_eq!((from.x, from.y, to.x, to.y), (150.0, 130.0, 300.0, 230.0));

        editor.update(Input::Pick(Tool::Crop));
        let points = [(300.0, 300.0), (350.0, 330.0), (450.0, 400.0)];
        drag(&mut editor, &mut renderer, cache, &path(points));
        assert_eq!(
            editor.drawing().crop,
            Some(Area {
                x: 100,
                y: 100,
                width: 150,
                height: 100
            })
        );
    }

    #[test]
    fn every_drag_draws_the_first_time() {
        let (_, mut renderer) = setup();
        let mut missed = Vec::new();
        for tool in Tool::ALL {
            if matches!(tool, Tool::Select | Tool::Text | Tool::Crop) {
                continue;
            }
            let (mut editor, _) = setup();
            let mut cache = Cache::new();
            editor.update(Input::Pick(tool));
            for round in 1..=3 {
                let from = 250.0 + 40.0 * round as f32;
                let path = [
                    Point::new(from, from),
                    Point::new(from + 30.0, from + 20.0),
                    Point::new(from + 120.0, from + 80.0),
                ];
                let before = editor.drawing().shapes.len();
                cache = drag(&mut editor, &mut renderer, cache, &path);
                let shapes = &editor.drawing().shapes;
                let bounds = shapes.last().and_then(|shape| shape.bounds());
                let is_whole = tool == Tool::Number
                    || tool == Tool::MarkText
                    || bounds.is_some_and(|bounds| bounds.right - bounds.left > 100.0);
                if shapes.len() != before + 1 || !is_whole {
                    missed.push((tool, round));
                }
            }
        }
        assert_eq!(missed, []);
    }
}
