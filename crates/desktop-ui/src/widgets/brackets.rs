use iced::{
    Point, Rectangle, Renderer, Size, Theme, mouse,
    widget::canvas::{self, Frame, Geometry},
};

use super::draw;
use crate::theme::signal;

/// Corner brackets that lock on around a window as it opens.
pub struct Brackets {
    /// From 0, just opened, to 1, settled.
    pub progress: f32,
}

impl<Message> canvas::Program<Message> for Brackets {
    type State = ();

    fn draw(
        &self,
        (): &(),
        renderer: &Renderer,
        _: &Theme,
        bounds: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<Geometry> {
        const MARGIN: f32 = 1.5;
        let mut frame = Frame::new(renderer, bounds.size());
        let remaining = 1.0 - self.progress;
        let inset = MARGIN + 28.0 * remaining;
        draw::corners(
            &mut frame,
            Point::new(inset, inset),
            Size::new(bounds.width - 2.0 * inset, bounds.height - 2.0 * inset),
            26.0 + 60.0 * remaining,
            signal(),
            2.0,
        );
        vec![frame.into_geometry()]
    }
}
