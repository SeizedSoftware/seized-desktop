//! Small pictures: those the shell draws itself, and those of programs.

use desktop_core::desk::{Battery, Icon, Network, Volume};
use iced::{
    Color, ContentFit, Element,
    widget::{container, image, svg, text},
};

use crate::theme::{BOLD, INK, faded};

/// One of the shell's own, drawn with lines on a grid of 16 by 16.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Glyph {
    Home,
    Bell,
    BellOff,
    Microphone,
    Sun,
    Lock,
    Moon,
    LogOut,
    Restart,
    Power,
    Close,
    Minimize,
    Maximize,
    Pin,
    Move,
    Gear,
    Back,
    Forward,
    Key,
}

impl Glyph {
    fn lines(self) -> &'static str {
        match self {
            Self::Home => r#"<path d="M2.5 2.5h4v4h-4zM9.5 2.5h4v4h-4zM2.5 9.5h4v4h-4zM9.5 9.5h4v4h-4z"/>"#,
            Self::Bell => {
                r#"<path d="M4 11V7a4 4 0 0 1 8 0v4l1.3 1.5H2.7zM6.5 14.3h3"/>"#
            }
            Self::BellOff => {
                r#"<path d="M4 11V7a4 4 0 0 1 6-3.4M12 7v4l1.3 1.5H5M6.5 14.3h3M2 14 14 2"/>"#
            }
            Self::Microphone => {
                r#"<rect x="6" y="1.8" width="4" height="7.4" rx="2"/><path d="M3.5 7.5a4.5 4.5 0 0 0 9 0M8 12v2.5"/>"#
            }
            Self::Sun => {
                r#"<circle cx="8" cy="8" r="2.8"/><path d="M8 1.5v1.7M8 12.8v1.7M1.5 8h1.7M12.8 8h1.7M3.4 3.4l1.2 1.2M11.4 11.4l1.2 1.2M12.6 3.4l-1.2 1.2M4.6 11.4l-1.2 1.2"/>"#
            }
            Self::Lock => {
                r#"<rect x="3" y="7" width="10" height="7"/><path d="M5 7V5a3 3 0 0 1 6 0v2"/>"#
            }
            Self::Moon => r#"<path d="M13 9.6A5.6 5.6 0 1 1 6.4 3 4.6 4.6 0 0 0 13 9.6z"/>"#,
            Self::LogOut => r#"<path d="M9 2.5H3v11h6M6.5 8H14M11.3 5.3 14 8l-2.7 2.7"/>"#,
            Self::Restart => r#"<path d="M13 8a5 5 0 1 1-1.6-3.7M13 2v3h-3"/>"#,
            Self::Power => r#"<path d="M5 3.9a5 5 0 1 0 6 0M8 1.8v6"/>"#,
            Self::Close => r#"<path d="M4 4l8 8M12 4l-8 8"/>"#,
            Self::Minimize => r#"<path d="M3.5 11.5h9"/>"#,
            Self::Maximize => r#"<path d="M3.5 3.5h9v9h-9z"/>"#,
            Self::Pin => r#"<path d="M5.5 2.5h5M6.3 2.5v4.7L4.5 9.5h7L9.7 7.2V2.5M8 9.5v4.5"/>"#,
            Self::Move => r#"<path d="M2.5 3.5h5v9h-5zM10 8h4M12.2 6 14 8l-1.8 2"/>"#,
            Self::Gear => {
                r#"<circle cx="8" cy="8" r="2"/><path d="M2 4.5h5M11 4.5h3M9 3v3M2 11.5h3M9 11.5h5M7 10v3" stroke-opacity="0.9"/>"#
            }
            Self::Back => r#"<path d="M9.8 3.5 5.3 8l4.5 4.5"/>"#,
            Self::Forward => r#"<path d="M6.2 3.5 10.7 8l-4.5 4.5"/>"#,
            Self::Key => {
                r#"<circle cx="5" cy="8" r="2.6"/><path d="M7.6 8H14M11.5 8v2.5"/>"#
            }
        }
    }
}

pub fn glyph<'a, Message: 'a>(glyph: Glyph, size: f32, color: Color) -> Element<'a, Message> {
    draw(glyph.lines(), size, color)
}

fn draw<'a, Message: 'a>(lines: &str, size: f32, color: Color) -> Element<'a, Message> {
    let drawing = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><g fill="none" stroke="#fff" stroke-width="1.3" stroke-linecap="square">{lines}</g></svg>"##
    );
    // The same drawing gets the same handle, so it is only read once.
    svg(svg::Handle::from_memory(drawing.into_bytes()))
        .width(size)
        .height(size)
        .style(move |_: &iced::Theme, _| svg::Style { color: Some(color) })
        .into()
}

/// Louder has more waves.
pub fn speaker<'a, Message: 'a>(volume: Volume, size: f32, color: Color) -> Element<'a, Message> {
    let body = r#"<path d="M2 6h2.5L8 3v10L4.5 10H2z"/>"#;
    let waves = if volume.is_muted || volume.level <= 0.0 {
        r#"<path d="M10.5 6l4 4M14.5 6l-4 4"/>"#
    } else if volume.level < 0.5 {
        r#"<path d="M10.5 6.2a2.6 2.6 0 0 1 0 3.6"/>"#
    } else {
        r#"<path d="M10.5 6.2a2.6 2.6 0 0 1 0 3.6M12.3 4.3a5.2 5.2 0 0 1 0 7.4"/>"#
    };
    draw(&format!("{body}{waves}"), size, color)
}

pub fn network<'a, Message: 'a>(network: &Network, size: f32, color: Color) -> Element<'a, Message> {
    let lines = match network {
        Network::Offline => {
            r#"<path d="M8 13v.2M5.5 10.3a3.6 3.6 0 0 1 5 0" stroke-opacity="0.35"/><path d="M3 3l10 10"/>"#.to_owned()
        }
        Network::Wired => {
            r#"<path d="M5.5 2.5h5v4h-5zM8 6.5v3M3.5 13.5v-4h9v4"/>"#.to_owned()
        }
        Network::Wireless { strength, .. } => strength_lines(*strength),
    };
    draw(&lines, size, color)
}

pub fn strength<'a, Message: 'a>(strength: u8, size: f32, color: Color) -> Element<'a, Message> {
    draw(&strength_lines(strength), size, color)
}

fn strength_lines(strength: u8) -> String {
    let arcs = [
        ("M5.5 10.3a3.6 3.6 0 0 1 5 0", 20),
        ("M3.4 7.8a6.6 6.6 0 0 1 9.2 0", 45),
        ("M1.3 5.4a9.6 9.6 0 0 1 13.4 0", 70),
    ];
    let arcs = arcs.map(|(arc, needed)| {
        let light = if strength >= needed { 1.0 } else { 0.25 };
        format!(r#"<path d="{arc}" stroke-opacity="{light}"/>"#)
    });
    format!(r#"<path d="M8 13v.2"/>{}"#, arcs.concat())
}

pub fn battery<'a, Message: 'a>(battery: Battery, size: f32, color: Color) -> Element<'a, Message> {
    let width = 9.0 * battery.level.clamp(0.0, 1.0);
    let bolt = if battery.is_charging {
        r##"<path d="M8.2 3 5.5 8.3h3.4L6.8 13" stroke="#fff" stroke-width="1.1"/>"##
    } else {
        ""
    };
    let light = if battery.is_charging { 0.4 } else { 1.0 };
    let lines = format!(
        r##"<path d="M1.5 4.5h11.5v7H1.5zM15 7v2"/><rect x="2.8" y="5.8" width="{width:.1}" height="4.4" fill="#fff" fill-opacity="{light}" stroke="none"/>{bolt}"##
    );
    draw(&lines, size, color)
}

/// The picture of a program, ready to draw.
#[derive(Debug, Clone)]
pub enum Picture {
    Drawing(svg::Handle),
    Pixels(image::Handle),
    /// There is none, so the first letter of its name.
    Letter(String),
}

impl Picture {
    pub fn new(icon: &Icon, name: &str) -> Self {
        match icon {
            Icon::Drawing(content) => Self::Drawing(svg::Handle::from_memory(content.clone())),
            Icon::Pixels {
                width,
                height,
                rgba,
            } => Self::Pixels(image::Handle::from_rgba(*width, *height, rgba.clone())),
            Icon::None | Icon::Named(_) => Self::Letter(
                name.chars()
                    .find(|letter| letter.is_alphanumeric())
                    .map(|letter| letter.to_uppercase().to_string())
                    .unwrap_or_else(|| "·".to_owned()),
            ),
        }
    }

    pub fn view<'a, Message: 'a>(&self, size: f32) -> Element<'a, Message> {
        match self {
            Self::Drawing(handle) => svg(handle.clone()).width(size).height(size).into(),
            Self::Pixels(handle) => image(handle.clone())
                .width(size)
                .height(size)
                .content_fit(ContentFit::Contain)
                .into(),
            Self::Letter(letter) => container(text(letter.clone()).font(BOLD).size(size * 0.62))
                .center(size)
                .style(|_: &iced::Theme| container::background(faded(INK, 0.12)))
                .into(),
        }
    }
}
