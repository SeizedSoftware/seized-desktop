//! What the window chooser remembers, and how it answers keys and the pointer.

use std::time::{Duration, Instant};

use iced::{keyboard, keyboard::key::Named, widget::image};

use super::Offered;
use crate::widgets::motion::Spring;

pub const FRAME: Duration = Duration::from_millis(16);

/// A window as the chooser shows it.
#[derive(Debug, Clone)]
pub struct Shown {
    pub title: String,
    pub app: String,
    pub picture: image::Handle,
    /// Width over height, so the picture keeps its shape.
    pub shape: f32,
}

impl Shown {
    pub fn new(offered: &Offered) -> Self {
        let size = offered.picture.size();
        Self {
            title: offered.title.clone(),
            app: offered.app.clone(),
            picture: crate::window::handle(&offered.picture),
            shape: size.width as f32 / size.height.max(1) as f32,
        }
    }
}

#[derive(Debug, Clone)]
pub enum Input {
    Key(keyboard::Key),
    Hover(usize),
    Pick(usize),
    Tick(Instant),
    Close,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    None,
    Close,
    Pick(usize),
}

pub struct Chooser {
    pub windows: Vec<Shown>,
    pub selected: usize,
    /// How lit each window is, from 0 to 1.
    pub lit: Vec<Spring>,
    last: Option<Instant>,
}

impl Chooser {
    pub fn new(windows: Vec<Shown>) -> Self {
        let mut lit: Vec<Spring> = windows.iter().map(|_| Spring::hover(0.0)).collect();
        if let Some(first) = lit.first_mut() {
            *first = Spring::hover(1.0);
        }
        Self {
            windows,
            selected: 0,
            lit,
            last: None,
        }
    }

    /// How many windows stand in a row: a square-ish grid, at most four wide.
    pub fn columns(&self) -> usize {
        let count = self.windows.len().max(1);
        let mut columns = 1;
        while columns * columns < count && columns < 4 {
            columns += 1;
        }
        columns
    }

    pub fn is_moving(&self) -> bool {
        !self.lit.iter().all(Spring::is_settled)
    }

    pub fn update(&mut self, input: Input) -> Effect {
        match input {
            Input::Key(key) => return self.key(&key),
            Input::Hover(index) => self.select(index),
            Input::Pick(index) if index < self.windows.len() => return Effect::Pick(index),
            Input::Pick(_) => {}
            Input::Tick(now) => {
                let elapsed = self.last.map_or(Duration::ZERO, |last| {
                    now.saturating_duration_since(last).min(FRAME * 2)
                });
                self.last = Some(now);
                for spring in &mut self.lit {
                    spring.step(elapsed);
                }
            }
            Input::Close => return Effect::Close,
        }
        Effect::None
    }

    fn key(&mut self, key: &keyboard::Key) -> Effect {
        let count = self.windows.len();
        if count == 0 {
            return Effect::Close;
        }
        let columns = self.columns();
        let at = self.selected;
        let to = match key.as_ref() {
            keyboard::Key::Named(Named::Escape) => return Effect::Close,
            keyboard::Key::Named(Named::Enter | Named::Space) => return Effect::Pick(at),
            keyboard::Key::Named(Named::ArrowRight | Named::Tab) => (at + 1) % count,
            keyboard::Key::Named(Named::ArrowLeft) => (at + count - 1) % count,
            keyboard::Key::Named(Named::ArrowDown) => (at + columns).min(count - 1),
            keyboard::Key::Named(Named::ArrowUp) => at.saturating_sub(columns),
            // 1 to 9 pick a window at once.
            keyboard::Key::Character(digit) => match digit.parse::<usize>() {
                Ok(number) if (1..=count).contains(&number) => return Effect::Pick(number - 1),
                _ => return Effect::None,
            },
            _ => return Effect::None,
        };
        self.select(to);
        Effect::None
    }

    fn select(&mut self, index: usize) {
        if index >= self.windows.len() {
            return;
        }
        self.selected = index;
        for (place, spring) in self.lit.iter_mut().enumerate() {
            spring.target = if place == index { 1.0 } else { 0.0 };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chooser(count: usize) -> Chooser {
        let shown = (0..count)
            .map(|number| Shown {
                title: format!("Window {number}"),
                app: "app".into(),
                picture: image::Handle::from_rgba(1, 1, vec![0; 4]),
                shape: 1.6,
            })
            .collect();
        Chooser::new(shown)
    }

    fn press(chooser: &mut Chooser, key: Named) -> Effect {
        chooser.update(Input::Key(keyboard::Key::Named(key)))
    }

    #[test]
    fn arrows_move_through_the_grid_and_enter_picks() {
        let mut chooser = chooser(5);
        assert_eq!(chooser.columns(), 3);
        press(&mut chooser, Named::ArrowDown);
        assert_eq!(chooser.selected, 3);
        press(&mut chooser, Named::ArrowRight);
        assert_eq!(chooser.selected, 4);
        press(&mut chooser, Named::ArrowDown);
        assert_eq!(chooser.selected, 4, "stays in the last row");
        press(&mut chooser, Named::ArrowUp);
        assert_eq!(chooser.selected, 1);
        assert_eq!(press(&mut chooser, Named::Enter), Effect::Pick(1));
        assert_eq!(press(&mut chooser, Named::Escape), Effect::Close);
    }

    #[test]
    fn a_number_picks_that_window_and_hover_selects() {
        let mut chooser = chooser(3);
        chooser.update(Input::Hover(2));
        assert_eq!(chooser.selected, 2);
        let two = keyboard::Key::Character("2".into());
        assert_eq!(chooser.update(Input::Key(two)), Effect::Pick(1));
    }
}
