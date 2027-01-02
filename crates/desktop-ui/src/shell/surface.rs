//! Which surfaces the shell has on the screens. It is worked out from the
//! state each time, and the window code makes the screens match.

use desktop_core::shell::{Corner, Edge};
use iced_layershell::reexport::{
    Anchor, KeyboardInteractivity, Layer, NewLayerShellSettings, OutputOption,
};

/// What a surface is for. There is never more than one of each.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Surface {
    /// On this monitor.
    Bar(String),
    Widgets(String, Corner),
    /// What opens from the bar: the calendar, the controls, a menu.
    Panel,
    /// New notices.
    Toasts,
    Menu,
}

/// How a surface sits on its screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spec {
    /// `None` lets the desktop pick the one in use.
    pub monitor: Option<String>,
    pub layer: Layer,
    pub anchor: Anchor,
    /// Zero stretches it between the edges it is anchored to.
    pub size: (u32, u32),
    /// Top, right, bottom, left.
    pub margin: (i32, i32, i32, i32),
    /// The room that windows leave for it. Negative covers everything.
    pub zone: i32,
    pub keyboard: KeyboardInteractivity,
    /// Clicks go to what is under it.
    pub is_glass: bool,
}

impl Spec {
    /// Whether the change from `before` needs a new surface.
    pub fn needs_new(&self, before: &Self) -> bool {
        (&self.monitor, self.anchor, self.is_glass)
            != (
                &before.monitor,
                before.anchor,
                before.is_glass,
            )
    }

    pub fn settings(&self, surface: &Surface) -> NewLayerShellSettings {
        let name = match surface {
            Surface::Bar(_) => "bar",
            Surface::Widgets(..) => "widgets",
            Surface::Panel => "panel",
            Surface::Toasts => "notices",
            Surface::Menu => "menu",
        };
        NewLayerShellSettings {
            size: Some(self.size),
            layer: self.layer,
            anchor: self.anchor,
            exclusive_zone: Some(self.zone),
            margin: Some(self.margin),
            keyboard_interactivity: self.keyboard,
            output_option: match &self.monitor {
                Some(name) => OutputOption::OutputName(name.clone()),
                None => OutputOption::Active,
            },
            events_transparent: self.is_glass,
            namespace: Some(format!("seized-desktop-{name}")),
        }
    }
}

/// Along `edge`, from corner to corner.
pub fn along(edge: Edge) -> Anchor {
    match edge {
        Edge::Top => Anchor::Top | Anchor::Left | Anchor::Right,
        Edge::Bottom => Anchor::Bottom | Anchor::Left | Anchor::Right,
        Edge::Left => Anchor::Left | Anchor::Top | Anchor::Bottom,
        Edge::Right => Anchor::Right | Anchor::Top | Anchor::Bottom,
    }
}

/// `distance` from `edge`, and nothing from the others.
pub fn margin_from(edge: Edge, distance: i32) -> (i32, i32, i32, i32) {
    match edge {
        Edge::Top => (distance, 0, 0, 0),
        Edge::Right => (0, distance, 0, 0),
        Edge::Bottom => (0, 0, distance, 0),
        Edge::Left => (0, 0, 0, distance),
    }
}

pub fn corner(corner: Corner) -> Anchor {
    match corner {
        Corner::TopLeft => Anchor::Top | Anchor::Left,
        Corner::TopRight => Anchor::Top | Anchor::Right,
        Corner::BottomLeft => Anchor::Bottom | Anchor::Left,
        Corner::BottomRight => Anchor::Bottom | Anchor::Right,
    }
}
