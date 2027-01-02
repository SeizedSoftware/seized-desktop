//! The covers of the home: a large picture for everything that can be
//! selected. They are drawn once, at the size they show at, so moving and
//! growing them costs no more than moving a picture.

use std::{
    collections::{HashMap, VecDeque},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    thread,
};

use desktop_core::{
    Module, ToolId,
    desk::{Icon, Leave},
    tools,
};
use iced::{Color, color, widget::image::Handle};
use resvg::{
    tiny_skia::{FilterQuality, Pixmap, PixmapPaint, Transform},
    usvg::{Options, Tree},
};

use crate::icons::Glyph;

/// The drawings are made on a canvas of this size.
const WIDTH: f32 = 640.0;
const HEIGHT: f32 = 400.0;
/// The size of a backdrop before it is stretched over the screen.
const WASH: (u32, u32) = (160, 100);

/// What a cover is of.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Subject {
    Tool(ToolId),
    Leave(Leave),
    /// By its id. One without a picture only has the colors.
    Program(String),
    Answer,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Key {
    subject: Subject,
    /// In pixels of the screen.
    size: (u32, u32),
    is_wash: bool,
}

/// A cover to draw. The soft one is a third of the size, so it is there at
/// once; the sharp one goes over it as soon as it can.
pub struct Cover {
    pub soft: Handle,
    pub sharp: Option<Handle>,
}

/// The covers, drawn when they are needed and kept while the home is open.
/// Sharp ones are drawn on threads, so the home never waits for them.
pub struct Covers {
    icons: Arc<HashMap<String, Icon>>,
    work: Arc<Mutex<Work>>,
    /// Pixels of the screen for each one of ours.
    scale: f32,
}

#[derive(Default)]
struct Work {
    done: HashMap<Key, Handle>,
    /// What is in view, and is drawn first.
    now: VecDeque<Key>,
    /// What may come into view.
    later: VecDeque<Key>,
    /// On which the threads are, and whether it is in view.
    busy: HashMap<Key, bool>,
    threads: usize,
}

impl Work {
    fn next(&mut self) -> Option<Key> {
        loop {
            let (key, is_now) = match self.now.pop_front() {
                Some(key) => (key, true),
                None => (self.later.pop_front()?, false),
            };
            if !self.done.contains_key(&key) && !self.busy.contains_key(&key) {
                self.busy.insert(key.clone(), is_now);
                return Some(key);
            }
        }
    }
}

impl Covers {
    /// `icons` are the pictures of programs, by id.
    pub fn new(icons: HashMap<String, Icon>, scale: f32) -> Self {
        Self {
            icons: Arc::new(icons),
            work: Arc::default(),
            scale,
        }
    }

    pub fn has_icon(&self, program: &str) -> bool {
        matches!(
            self.icons.get(program),
            Some(Icon::Drawing(_) | Icon::Pixels { .. })
        )
    }

    /// Makes sure that there is something to draw for each of these, and has
    /// the sharp ones drawn before all others.
    pub fn show(&self, wanted: impl IntoIterator<Item = (Subject, (f32, f32))>) {
        let sharp = wanted
            .into_iter()
            .map(|(subject, size)| self.key(subject, size));
        let sharp: Vec<_> = sharp.collect();
        let soft: Vec<_> = {
            let work = self.work();
            let soft = sharp.iter().map(soft);
            soft.filter(|key| !work.done.contains_key(key)).collect()
        };
        let share = soft.len().div_ceil(threads()).max(1);
        thread::scope(|scope| {
            for share in soft.chunks(share) {
                scope.spawn(move || {
                    for key in share {
                        let drawn = handle(key, &self.icons);
                        self.work().done.insert(key.clone(), drawn);
                    }
                });
            }
        });
        let mut work = self.work();
        let missing = sharp.into_iter().filter(|key| {
            let is_busy = work.busy.contains_key(key);
            !work.done.contains_key(key) && !is_busy
        });
        // What was in view before, and was not drawn yet, is not needed now.
        work.now = missing.collect();
        self.start(&mut work);
    }

    /// Draws these when there is nothing better to do.
    pub fn show_later(&self, wanted: impl IntoIterator<Item = (Subject, (f32, f32))>) {
        let keys = wanted
            .into_iter()
            .map(|(subject, size)| self.key(subject, size));
        let mut work = self.work();
        work.later = keys.collect();
        self.start(&mut work);
    }

    fn start(&self, work: &mut Work) {
        let left = work.now.len() + work.later.len();
        // One core stays free, for what moves.
        let most = (threads() - 1).clamp(1, 6).min(left);
        for _ in work.threads..most {
            work.threads += 1;
            let (icons, work) = (Arc::clone(&self.icons), Arc::clone(&self.work));
            thread::spawn(move || {
                let lock = || work.lock().unwrap_or_else(PoisonError::into_inner);
                loop {
                    let mut now = lock();
                    let Some(key) = now.next() else {
                        now.threads -= 1;
                        return;
                    };
                    drop(now);
                    let drawn = handle(&key, &icons);
                    let mut now = lock();
                    now.busy.remove(&key);
                    now.done.insert(key, drawn);
                }
            });
        }
    }

    /// Whether something in view is still to become sharp.
    pub fn is_busy(&self) -> bool {
        let work = self.work();
        !work.now.is_empty() || work.busy.values().any(|is_now| *is_now)
    }

    pub fn get(&self, subject: &Subject, size: (f32, f32)) -> Cover {
        let key = self.key(subject.clone(), size);
        let sharp = self.work().done.get(&key).cloned();
        Cover {
            soft: self.drawn(soft(&key)),
            sharp,
        }
    }

    /// The cover without its details, to fill the screen with.
    pub fn wash(&self, subject: &Subject) -> Handle {
        self.drawn(Key {
            subject: subject.clone(),
            size: WASH,
            is_wash: true,
        })
    }

    fn key(&self, subject: Subject, (width, height): (f32, f32)) -> Key {
        let pixels = |length: f32| (length * self.scale).round().max(1.0) as u32;
        Key {
            subject,
            size: (pixels(width), pixels(height)),
            is_wash: false,
        }
    }

    /// A small one, which takes no time to draw.
    fn drawn(&self, key: Key) -> Handle {
        let mut work = self.work();
        let drawn = work.done.entry(key);
        drawn
            .or_insert_with_key(|key| handle(key, &self.icons))
            .clone()
    }

    fn work(&self) -> MutexGuard<'_, Work> {
        self.work.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Drop for Covers {
    fn drop(&mut self) {
        let mut work = self.work();
        work.now.clear();
        work.later.clear();
    }
}

fn threads() -> usize {
    thread::available_parallelism().map_or(1, usize::from)
}

fn soft(key: &Key) -> Key {
    let (width, height) = key.size;
    Key {
        size: ((width / 3).max(1), (height / 3).max(1)),
        ..key.clone()
    }
}

fn handle(key: &Key, icons: &HashMap<String, Icon>) -> Handle {
    Handle::from_rgba(key.size.0, key.size.1, paint(key, icons))
}

/// From the light corner to the dark one.
type Colors = [Color; 3];

/// What a section is drawn in, so the eye finds it back.
pub const fn tint(module: Module) -> Colors {
    match module {
        Module::Screenshots => [color!(0xff_7a_59), color!(0xc2_18_5b), color!(0x7a_0f_45)],
        Module::Screen => [color!(0x1f_d1_b2), color!(0x0a_8a_91), color!(0x06_4a_5e)],
        Module::Video => [color!(0xb0_7b_ff), color!(0x6a_35_d9), color!(0x2f_15_79)],
        Module::Files => [color!(0xff_c2_4d), color!(0xf0_83_1f), color!(0xa8_43_0c)],
        Module::Write => [color!(0x8f_dc_5a), color!(0x2f_9e_54), color!(0x0f_5a_3f)],
        Module::Assist => [color!(0x5a_b4_ff), color!(0x24_66_e0), color!(0x12_2f_8a)],
    }
}

const SLATE: Colors = [color!(0x8e_a0_b8), color!(0x4b_5b_78), color!(0x23_2c_42)];
const NIGHT: Colors = [color!(0x6c_7f_d8), color!(0x34_40_8a), color!(0x17_1c_48)];
const ALARM: Colors = [color!(0xff_7a_6b), color!(0xc4_2b_34), color!(0x6b_0f_22)];

fn module(tool: ToolId) -> Module {
    let found = tools::ALL.iter().find(|one| one.id == tool);
    found.map_or(Module::Assist, |tool| tool.module)
}

fn paint(key: &Key, icons: &HashMap<String, Icon>) -> Vec<u8> {
    let (width, height) = key.size;
    let Some(mut canvas) = Pixmap::new(width, height) else {
        return vec![0; 4 * (width * height) as usize];
    };
    let icon = match &key.subject {
        Subject::Program(id) => icons.get(id),
        _ => None,
    };
    let colors = match &key.subject {
        Subject::Tool(tool) => tint(module(*tool)),
        Subject::Leave(how) if how.is_final() => ALARM,
        Subject::Leave(_) => NIGHT,
        Subject::Program(_) => icon.and_then(main_color).map_or(SLATE, shades),
        Subject::Answer => tint(Module::Screen),
    };
    render(&mut canvas, &ground(key, colors), Transform::default());
    if let Some(icon) = icon {
        place(&mut canvas, icon);
    }
    if key.is_wash {
        blur(&mut canvas);
    } else {
        render(&mut canvas, &shade(key.size), Transform::default());
    }
    canvas.take()
}

fn render(canvas: &mut Pixmap, drawing: &str, place: Transform) {
    // Ours always can be read, which a test checks. A program's own drawing
    // that cannot leaves the colors.
    if let Ok(tree) = Tree::from_str(drawing, &Options::default()) {
        resvg::render(&tree, place, &mut canvas.as_mut());
    }
}

/// The colors, large shapes for depth, and the drawing of a tool.
fn ground(key: &Key, colors: Colors) -> String {
    let (width, height) = (key.size.0 as f32, key.size.1 as f32);
    let [light, middle, dark] = colors.map(hex);
    // Neighbours get another shape.
    let (kind, drawing) = match &key.subject {
        Subject::Tool(tool) => (*tool as usize, object(*tool, width, height)),
        Subject::Leave(how) => (*how as usize, sign((*how).into(), width, height)),
        Subject::Program(id) => (id.bytes().map(usize::from).sum(), String::new()),
        Subject::Answer => (1, String::new()),
    };
    let depth = match kind % 4 {
        0 => format!(
            r##"<path d="M-20 420 250-20h170L150 420z" fill="#fff" opacity=".1"/><path d="M330 420 600-20h90v440z" fill="{dark}" opacity=".35"/>"##
        ),
        1 => format!(
            r##"<circle cx="120" cy="60" r="190" fill="#fff" opacity=".1"/><circle cx="560" cy="380" r="210" fill="{dark}" opacity=".4"/>"##
        ),
        2 => format!(
            r##"<path d="M0 270q160-90 330-10t310-50v190H0z" fill="{dark}" opacity=".45"/><path d="M0 330q180-60 340 0t300-30v100H0z" fill="{dark}" opacity=".5"/><circle cx="520" cy="70" r="110" fill="#fff" opacity=".1"/>"##
        ),
        _ => format!(
            r##"<path d="M640 0v260L380 0zM0 400V180l230 220z" fill="{dark}" opacity=".4"/><path d="M0 0h200L0 190z" fill="#fff" opacity=".12"/>"##
        ),
    };
    let fill = (width / WIDTH).max(height / HEIGHT);
    let (x, y) = ((width - fill * WIDTH) / 2.0, (height - fill * HEIGHT) / 2.0);
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}"><defs><linearGradient id="bg" x1="0" y1="0" x2=".8" y2="1"><stop stop-color="{light}"/><stop offset=".62" stop-color="{middle}"/><stop offset="1" stop-color="{dark}"/></linearGradient></defs><rect width="{width}" height="{height}" fill="url(#bg)"/><g transform="translate({x} {y}) scale({fill})">{depth}</g>{drawing}</svg>"##
    )
}

/// The drawing of a tool: as large as it can be, with what matters in view.
fn object(tool: ToolId, width: f32, height: f32) -> String {
    // How wide the thing itself is on its canvas.
    let wide = match tool {
        ToolId::Ruler | ToolId::Laser => 520.0,
        ToolId::CaptureScreen | ToolId::ConvertPictures | ToolId::Catalogue => 470.0,
        ToolId::CaptureWindow | ToolId::RecordRegion | ToolId::SystemMonitor => 440.0,
        _ => 410.0,
    };
    let scale = (width / WIDTH).max(height / HEIGHT).min(width / wide);
    // In a tall one the name needs more room below it.
    let middle = if width >= height * 1.2 { 0.5 } else { 0.44 };
    let (x, y) = (width / 2.0 - 320.0 * scale, height * middle - 192.0 * scale);
    format!(
        r#"<g transform="translate({x} {y}) scale({scale})">{}</g>"#,
        drawing(tool)
    )
}

/// One of the line drawings, large.
fn sign(glyph: Glyph, width: f32, height: f32) -> String {
    let side = width.min(height) * 0.42;
    let (x, y) = ((width - side) / 2.0, height * 0.42 - side / 2.0);
    let scale = side / 24.0;
    format!(
        r##"<g transform="translate({x} {y}) scale({scale})" fill="none" stroke="#fff" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">{}</g>"##,
        glyph.lines()
    )
}

/// Darker at the bottom, where the name is.
fn shade((width, height): (u32, u32)) -> String {
    // The name takes a smaller part of a high one.
    let from = if 2 * width > 3 * height { 0.42 } else { 0.58 };
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}"><defs><linearGradient id="s" x1="0" y1="{from}" x2="0" y2="1"><stop stop-opacity="0"/><stop offset=".55" stop-opacity=".5"/><stop offset="1" stop-opacity=".85"/></linearGradient></defs><rect width="{width}" height="{height}" fill="url(#s)"/></svg>"##
    )
}

/// The picture of a program, a little above the middle.
fn place(canvas: &mut Pixmap, icon: &Icon) {
    let (width, height) = (canvas.width() as f32, canvas.height() as f32);
    // A wide tile has little height, which it uses for the picture.
    let side = height * if width > 1.5 * height { 0.58 } else { 0.5 };
    let side = side.min(width * 0.6);
    let (x, y) = ((width - side) / 2.0, height * 0.42 - side / 2.0);
    let Some(picture) = draw_icon(icon, side.ceil() as u32) else {
        return;
    };
    let scale = side / picture.width().max(picture.height()) as f32;
    let paint = PixmapPaint {
        quality: FilterQuality::Bicubic,
        ..PixmapPaint::default()
    };
    let to = Transform::from_row(scale, 0.0, 0.0, scale, x, y);
    canvas.draw_pixmap(0, 0, picture.as_ref(), &paint, to, None);
}

/// A drawing at the size that is asked for, pixels at the size they have.
fn draw_icon(icon: &Icon, side: u32) -> Option<Pixmap> {
    match icon {
        Icon::Drawing(content) => {
            let tree = Tree::from_data(content, &Options::default()).ok()?;
            let size = tree.size();
            let scale = side as f32 / size.width().max(size.height());
            let mut canvas = Pixmap::new(side, side)?;
            let middle = Transform::from_translate(
                (side as f32 - scale * size.width()) / 2.0,
                (side as f32 - scale * size.height()) / 2.0,
            );
            resvg::render(&tree, middle.pre_scale(scale, scale), &mut canvas.as_mut());
            Some(canvas)
        }
        Icon::Pixels {
            width,
            height,
            rgba,
        } => {
            let mut canvas = Pixmap::new(*width, *height)?;
            if canvas.data().len() != rgba.len() {
                return None;
            }
            let (pixels, _) = canvas.data_mut().as_chunks_mut::<4>();
            for (to, from) in pixels.iter_mut().zip(rgba.as_chunks::<4>().0) {
                let alpha = u16::from(from[3]);
                for (to, from) in to.iter_mut().zip(&from[..3]) {
                    *to = (u16::from(*from) * alpha / 255) as u8;
                }
                to[3] = from[3];
            }
            Some(canvas)
        }
        Icon::None | Icon::Named(_) => None,
    }
}

/// The color a picture is remembered by: its average, where bright colors
/// count more. `None` for one in black, white and grey.
fn main_color(icon: &Icon) -> Option<Color> {
    let picture = draw_icon(icon, 24)?;
    let (mut sum, mut weight) = ([0.0_f32; 3], 0.0);
    for pixel in picture.pixels() {
        let color = pixel.demultiply();
        let parts = [color.red(), color.green(), color.blue()].map(|one| f32::from(one) / 255.0);
        let most = parts.iter().copied().fold(0.0, f32::max);
        let least = parts.iter().copied().fold(1.0, f32::min);
        let much = (most - least).powi(2) * f32::from(pixel.alpha()) / 255.0;
        for (sum, part) in sum.iter_mut().zip(parts) {
            *sum += part * much;
        }
        weight += much;
    }
    let few = 0.02 * (picture.width() * picture.height()) as f32;
    (weight > few).then(|| Color::from_rgb(sum[0] / weight, sum[1] / weight, sum[2] / weight))
}

/// Dark enough that the picture itself and white words stand out.
fn shades(color: Color) -> Colors {
    let light = 0.3 * color.r + 0.59 * color.g + 0.11 * color.b;
    let to = |wanted: f32| {
        let times = wanted / light.max(0.05);
        Color::from_rgb(
            (color.r * times).min(1.0),
            (color.g * times).min(1.0),
            (color.b * times).min(1.0),
        )
    };
    [to(0.5), to(0.27), to(0.11)]
}

fn hex(color: Color) -> String {
    let [red, green, blue, _] = color.into_rgba8();
    format!("#{red:02x}{green:02x}{blue:02x}")
}

/// Takes the details out and darkens it, so what is on top can be read. Three
/// times an average of the neighbours is close to a real blur.
fn blur(canvas: &mut Pixmap) {
    const REACH: usize = 7;
    const LIGHT: f32 = 0.5;
    let (width, height) = (canvas.width() as usize, canvas.height() as usize);
    let mut light: Vec<[f32; 3]> = canvas
        .pixels()
        .iter()
        .map(|one| [one.red(), one.green(), one.blue()].map(|part| f32::from(part) * LIGHT))
        .collect();
    for _ in 0..3 {
        for row in light.chunks_exact_mut(width) {
            average(row, REACH);
        }
        for x in 0..width {
            let mut column: Vec<_> = (0..height).map(|y| light[y * width + x]).collect();
            average(&mut column, REACH);
            for (y, one) in column.into_iter().enumerate() {
                light[y * width + x] = one;
            }
        }
    }
    let (pixels, _) = canvas.data_mut().as_chunks_mut::<4>();
    for (to, from) in pixels.iter_mut().zip(light) {
        to[..3].copy_from_slice(&from.map(|part| part.round() as u8));
    }
}

/// Each becomes the average of those within `reach`.
fn average(line: &mut [[f32; 3]], reach: usize) {
    let before = line.to_vec();
    for (at, one) in line.iter_mut().enumerate() {
        let near = &before[at.saturating_sub(reach)..(at + reach + 1).min(before.len())];
        *one = [0, 1, 2]
            .map(|part| near.iter().map(|other| other[part]).sum::<f32>() / near.len() as f32);
    }
}

fn drawing(tool: ToolId) -> &'static str {
    match tool {
        ToolId::CaptureRegion => include_str!("../../../assets/covers/capture-region.svg"),
        ToolId::CaptureScreen => include_str!("../../../assets/covers/capture-screen.svg"),
        ToolId::CaptureWindow => include_str!("../../../assets/covers/capture-window.svg"),
        ToolId::CaptureLater => include_str!("../../../assets/covers/capture-later.svg"),
        ToolId::CaptureScroll => include_str!("../../../assets/covers/capture-scroll.svg"),
        ToolId::EditPicture => include_str!("../../../assets/covers/edit-picture.svg"),
        ToolId::Catalogue => include_str!("../../../assets/covers/catalogue.svg"),
        ToolId::CopyText => include_str!("../../../assets/covers/copy-text.svg"),
        ToolId::ReadCode => include_str!("../../../assets/covers/read-code.svg"),
        ToolId::PickColor => include_str!("../../../assets/covers/pick-color.svg"),
        ToolId::Ruler => include_str!("../../../assets/covers/ruler.svg"),
        ToolId::RecordRegion => include_str!("../../../assets/covers/record-region.svg"),
        ToolId::EditVideo => include_str!("../../../assets/covers/edit-video.svg"),
        ToolId::ConvertPictures => include_str!("../../../assets/covers/convert-pictures.svg"),
        ToolId::SendFiles => include_str!("../../../assets/covers/send-files.svg"),
        ToolId::DiskSpace => include_str!("../../../assets/covers/disk-space.svg"),
        ToolId::QuickNotes => include_str!("../../../assets/covers/quick-notes.svg"),
        ToolId::Snippets => include_str!("../../../assets/covers/snippets.svg"),
        ToolId::Emoji => include_str!("../../../assets/covers/emoji.svg"),
        ToolId::ClipboardHistory => include_str!("../../../assets/covers/clipboard-history.svg"),
        ToolId::Timer => include_str!("../../../assets/covers/timer.svg"),
        ToolId::Laser => include_str!("../../../assets/covers/laser.svg"),
        ToolId::SystemMonitor => include_str!("../../../assets/covers/system-monitor.svg"),
        ToolId::Desktop => include_str!("../../../assets/covers/desktop.svg"),
        ToolId::Settings => include_str!("../../../assets/covers/settings.svg"),
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;

    fn key(subject: Subject) -> Key {
        Key {
            subject,
            size: (160, 100),
            is_wash: false,
        }
    }

    #[test]
    fn every_cover_can_be_drawn_and_differs_from_its_ground() {
        for tool in tools::ALL {
            let key = key(Subject::Tool(tool.id));
            let drawing = ground(&key, tint(tool.module));
            assert!(Tree::from_str(&drawing, &Options::default()).is_ok());
            let covered = paint(&key, &HashMap::new());
            let mut bare = Pixmap::new(160, 100).unwrap();
            let without = drawing.replace(super::drawing(tool.id), "");
            render(&mut bare, &without, Transform::default());
            render(&mut bare, &shade(key.size), Transform::default());
            let pixels = covered.chunks(4).zip(bare.data().chunks(4));
            let changed = pixels.filter(|(one, other)| one != other).count();
            assert!(changed > 1000, "{} shows {changed} pixels", tool.name);
        }
        for how in Leave::ALL {
            let drawing = ground(&key(Subject::Leave(how)), NIGHT);
            assert!(Tree::from_str(&drawing, &Options::default()).is_ok());
        }
    }

    #[test]
    fn a_program_gets_the_color_of_its_picture() {
        let icon = |pixel: [u8; 4]| Icon::Pixels {
            width: 8,
            height: 8,
            rgba: pixel.repeat(64),
        };
        let orange = main_color(&icon([240, 120, 20, 255])).unwrap();
        assert!(orange.r > orange.g && orange.g > orange.b);
        assert!(main_color(&icon([90, 90, 90, 255])).is_none());
        assert!(main_color(&icon([240, 120, 20, 0])).is_none());
    }

    #[test]
    fn a_cover_is_soft_first_and_then_sharp() {
        let covers = Covers::new(HashMap::new(), 1.0);
        let wanted = (Subject::Tool(ToolId::Laser), (160.0, 100.0));
        covers.show([wanted.clone()]);
        let start = Instant::now();
        while covers.is_busy() {
            assert!(start.elapsed() < Duration::from_secs(20));
            thread::sleep(Duration::from_millis(5));
        }
        assert!(covers.get(&wanted.0, wanted.1).sharp.is_some());
        // Nothing is drawn twice.
        let count = covers.work().done.len();
        covers.show([wanted]);
        assert!(!covers.is_busy());
        assert_eq!(covers.work().done.len(), count);
    }
}
