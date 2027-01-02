//! A line that shows how something went.

use std::collections::VecDeque;

use iced::{
    Point, Rectangle, Renderer, Theme, mouse,
    widget::canvas::{self, Frame, Geometry, Path, Stroke},
};

use super::state::HISTORY;
use crate::theme::{faded, signal};

pub struct Graph<'a>(pub &'a VecDeque<f32>);

impl<Message> canvas::Program<Message> for Graph<'_> {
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
        let step = bounds.width / (HISTORY - 1) as f32;
        let first = HISTORY - self.0.len().min(HISTORY);
        let places: Vec<_> = self
            .0
            .iter()
            .enumerate()
            .map(|(index, value)| {
                let high = 1.0 + value.clamp(0.0, 1.0) * (bounds.height - 3.0);
                Point::new((first + index) as f32 * step, bounds.height - high)
            })
            .collect();
        if let (Some(start), Some(end)) = (places.first(), places.last()) {
            let below = Path::new(|path| {
                path.move_to(Point::new(start.x, bounds.height));
                places.iter().for_each(|place| path.line_to(*place));
                path.line_to(Point::new(end.x, bounds.height));
            });
            frame.fill(&below, faded(signal(), 0.14));
            let line = Path::new(|path| {
                path.move_to(*start);
                places.iter().for_each(|place| path.line_to(*place));
            });
            let stroke = Stroke::default().with_color(signal()).with_width(1.5);
            frame.stroke(&line, stroke);
        }
        vec![frame.into_geometry()]
    }
}
