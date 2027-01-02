//! Small pictures: those we draw ourselves, and those of programs.

use ::image::{DynamicImage, RgbaImage};
use desktop_core::{
    ToolId,
    desk::{Battery, Icon, Leave, Network, Volume},
};
use iced::{
    Color, ContentFit, Element,
    widget::{container, image, svg, text},
};

use crate::theme::{BOLD, INK, faded};

/// A drawing in lines. They are from Lucide, and lie in `assets/icons`.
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
    Back,
    Forward,
    Search,
    Arrange,
    Tool(ToolId),
}

impl Glyph {
    pub fn lines(self) -> &'static str {
        match self {
            Self::Home => include_str!("../../../assets/icons/layout-dashboard.svg"),
            Self::Bell => include_str!("../../../assets/icons/bell.svg"),
            Self::BellOff => include_str!("../../../assets/icons/bell-off.svg"),
            Self::Microphone => include_str!("../../../assets/icons/mic.svg"),
            Self::Sun => include_str!("../../../assets/icons/sun.svg"),
            Self::Lock => include_str!("../../../assets/icons/lock.svg"),
            Self::Moon => include_str!("../../../assets/icons/moon.svg"),
            Self::LogOut => include_str!("../../../assets/icons/log-out.svg"),
            Self::Restart => include_str!("../../../assets/icons/rotate-cw.svg"),
            Self::Power => include_str!("../../../assets/icons/power.svg"),
            Self::Close => include_str!("../../../assets/icons/x.svg"),
            Self::Minimize => include_str!("../../../assets/icons/minus.svg"),
            Self::Maximize => include_str!("../../../assets/icons/square.svg"),
            Self::Pin => include_str!("../../../assets/icons/pin.svg"),
            Self::Move => include_str!("../../../assets/icons/panel-right-open.svg"),
            Self::Back => include_str!("../../../assets/icons/chevron-left.svg"),
            Self::Forward => include_str!("../../../assets/icons/chevron-right.svg"),
            Self::Search => include_str!("../../../assets/icons/search.svg"),
            Self::Arrange => include_str!("../../../assets/icons/sliders-horizontal.svg"),
            Self::Tool(tool) => match tool {
                ToolId::CaptureRegion => include_str!("../../../assets/icons/crop.svg"),
                ToolId::CaptureScreen => include_str!("../../../assets/icons/monitor.svg"),
                ToolId::CaptureWindow => include_str!("../../../assets/icons/app-window.svg"),
                ToolId::CaptureLater => include_str!("../../../assets/icons/timer.svg"),
                ToolId::CaptureScroll => include_str!("../../../assets/icons/scroll-text.svg"),
                ToolId::EditPicture => include_str!("../../../assets/icons/pencil.svg"),
                ToolId::Catalogue => include_str!("../../../assets/icons/images.svg"),
                ToolId::CopyText => include_str!("../../../assets/icons/text-select.svg"),
                ToolId::ReadCode => include_str!("../../../assets/icons/qr-code.svg"),
                ToolId::PickColor => include_str!("../../../assets/icons/pipette.svg"),
                ToolId::Ruler => include_str!("../../../assets/icons/ruler.svg"),
                ToolId::RecordRegion => include_str!("../../../assets/icons/video.svg"),
                ToolId::EditVideo => include_str!("../../../assets/icons/clapperboard.svg"),
                ToolId::ConvertPictures => include_str!("../../../assets/icons/file-image.svg"),
                ToolId::SendFiles => include_str!("../../../assets/icons/smartphone.svg"),
                ToolId::DiskSpace => include_str!("../../../assets/icons/hard-drive.svg"),
                ToolId::QuickNotes => include_str!("../../../assets/icons/notebook-pen.svg"),
                ToolId::Snippets => include_str!("../../../assets/icons/quote.svg"),
                ToolId::Emoji => include_str!("../../../assets/icons/smile.svg"),
                ToolId::ClipboardHistory => {
                    include_str!("../../../assets/icons/clipboard-list.svg")
                }
                ToolId::Timer => include_str!("../../../assets/icons/alarm-clock.svg"),
                ToolId::Laser => include_str!("../../../assets/icons/mouse-pointer-2.svg"),
                ToolId::SystemMonitor => include_str!("../../../assets/icons/activity.svg"),
                ToolId::Desktop => include_str!("../../../assets/icons/palette.svg"),
                ToolId::Settings => include_str!("../../../assets/icons/settings.svg"),
            },
        }
    }
}

impl From<Leave> for Glyph {
    fn from(how: Leave) -> Self {
        match how {
            Leave::Lock => Self::Lock,
            Leave::Suspend => Self::Moon,
            Leave::LogOut => Self::LogOut,
            Leave::Restart => Self::Restart,
            Leave::PowerOff => Self::Power,
        }
    }
}

pub fn glyph<'a, Message: 'a>(glyph: Glyph, size: f32, color: Color) -> Element<'a, Message> {
    // Lucide draws on a grid of 24 by 24, with lines of 2.
    draw_on(24.0, 1.8, glyph.lines(), size, color)
}

/// One of ours, on a grid of 16 by 16.
fn draw<'a, Message: 'a>(lines: &str, size: f32, color: Color) -> Element<'a, Message> {
    draw_on(16.0, 1.3, lines, size, color)
}

fn draw_on<'a, Message: 'a>(
    grid: f32,
    width: f32,
    lines: &str,
    size: f32,
    color: Color,
) -> Element<'a, Message> {
    let drawing = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {grid} {grid}"><g fill="none" stroke="#fff" stroke-width="{width}" stroke-linecap="round" stroke-linejoin="round">{lines}</g></svg>"##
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

pub fn network<'a, Message: 'a>(
    network: &Network,
    size: f32,
    color: Color,
) -> Element<'a, Message> {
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

/// The bar shows pictures at a third of their size or less. The graphics card
/// would skip pixels of a large one, so that is made smaller first.
fn small(width: u32, height: u32, rgba: Vec<u8>) -> image::Handle {
    const LARGEST: u32 = 64;
    if width.max(height) > LARGEST
        && let Some(large) = RgbaImage::from_raw(width, height, rgba.clone())
    {
        let small = DynamicImage::from(large)
            .thumbnail(LARGEST, LARGEST)
            .into_rgba8();
        return image::Handle::from_rgba(small.width(), small.height(), small.into_raw());
    }
    image::Handle::from_rgba(width, height, rgba)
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
            } => Self::Pixels(small(*width, *height, rgba.clone())),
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
