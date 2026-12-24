use desktop_core::Area;

use crate::backdrop::Backdrop;
use crate::shape::{Shape, ShapeKind};

/// Everything the user did to a screenshot.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Drawing {
    /// Bottom first.
    pub shapes: Vec<Shape>,
    /// The part to keep. `None` keeps everything.
    pub crop: Option<Area>,
    /// Goes around what is kept.
    pub backdrop: Option<Backdrop>,
}

impl Drawing {
    /// The number for the next numbered dot.
    pub fn next_number(&self) -> u32 {
        let numbers = self.shapes.iter().filter_map(|shape| match shape.kind {
            ShapeKind::Number(_, number) => Some(number),
            _ => None,
        });
        numbers.max().unwrap_or(0) + 1
    }
}

/// A drawing with undo and redo.
#[derive(Debug, Clone, Default)]
pub struct History {
    current: Drawing,
    /// Oldest first.
    past: Vec<Drawing>,
    /// The last undone change is last.
    undone: Vec<Drawing>,
}

impl History {
    pub fn current(&self) -> &Drawing {
        &self.current
    }

    pub fn into_current(self) -> Drawing {
        self.current
    }

    pub fn add(&mut self, shape: Shape) {
        self.change(|drawing| drawing.shapes.push(shape));
    }

    /// Adds several at once, which are undone at once too.
    pub fn add_all(&mut self, shapes: Vec<Shape>) {
        self.change(|drawing| drawing.shapes.extend(shapes));
    }

    /// Puts another shape in the place of one.
    pub fn set(&mut self, index: usize, shape: Shape) {
        self.change(|drawing| {
            if let Some(old) = drawing.shapes.get_mut(index) {
                *old = shape;
            }
        });
    }

    pub fn remove(&mut self, index: usize) {
        self.change(|drawing| {
            if index < drawing.shapes.len() {
                drawing.shapes.remove(index);
            }
        });
    }

    pub fn crop(&mut self, area: Area) {
        self.change(|drawing| drawing.crop = Some(area));
    }

    pub fn set_backdrop(&mut self, backdrop: Option<Backdrop>) {
        self.change(|drawing| drawing.backdrop = backdrop);
    }

    pub fn undo(&mut self) {
        if let Some(previous) = self.past.pop() {
            self.undone
                .push(std::mem::replace(&mut self.current, previous));
        }
    }

    pub fn redo(&mut self) {
        if let Some(next) = self.undone.pop() {
            self.past.push(std::mem::replace(&mut self.current, next));
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.undone.is_empty()
    }

    fn change(&mut self, change: impl FnOnce(&mut Drawing)) {
        self.past.push(self.current.clone());
        self.undone.clear();
        change(&mut self.current);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Dash, Point, Rgba, Style};

    fn number(number: u32) -> Shape {
        Shape {
            kind: ShapeKind::Number(Point::default(), number),
            style: Style {
                color: Rgba(0, 0, 0, 255),
                width: 4.0,
                dash: Dash::Solid,
                filled: false,
            },
        }
    }

    #[test]
    fn undo_and_redo_walk_through_every_change() {
        let mut history = History::default();
        let area = Area {
            x: 0,
            y: 0,
            width: 1,
            height: 1,
        };
        history.add(number(1));
        history.crop(area);
        history.undo();
        assert_eq!(history.current().crop, None);
        history.undo();
        history.undo();
        assert!(history.current().shapes.is_empty() && !history.can_undo());
        history.redo();
        history.redo();
        assert_eq!(history.current().crop, Some(area));
    }

    #[test]
    fn a_new_change_forgets_what_was_undone() {
        let mut history = History::default();
        history.add(number(1));
        history.undo();
        history.add(number(5));
        assert!(!history.can_redo());
        assert_eq!(history.current().next_number(), 6);
    }
}
