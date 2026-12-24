//! Reads a finished video, and writes parts of it, joined, as a new one.
//!
//! The pictures come from GStreamer one by one and go to the same encoders as a
//! recording, so a cut is exact and not only possible at some frames.

use std::{
    fs::File,
    io::{self, ErrorKind, Read, Seek, Write},
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::{Child, ChildStdout, Command, Stdio},
    sync::Arc,
    time::Duration,
};

use desktop_core::{Area, Frame, Size};

use crate::{
    Control, Encoder, RecordError,
    gif::Gif,
    mp4,
    mp4::{Mp4, Rate},
    unnamed_file,
};

/// Two channels of two bytes, 48000 times a second.
const SOUND_BYTES: f64 = 48_000.0 * 4.0;
/// What the sound in an MP4 takes, with some room.
const SOUND_BITS: f64 = 170_000.0;
/// The longest side of a GIF. Larger ones become huge.
const GIF_SIDE: u32 = 720;

#[derive(Debug, Clone, PartialEq)]
pub struct Video {
    path: PathBuf,
    pub size: Size,
    pub length: Duration,
    pub has_sound: bool,
    /// Pictures a second, when the file says.
    pub frame_rate: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Export {
    /// An MP4 that looks the same.
    Same,
    /// An MP4 of at most this many bytes.
    Small(u64),
    /// No sound, and not larger than 720 pixels.
    Gif,
}

/// What to keep of a video.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cut {
    /// From and to, in order and apart. They are joined in the new file.
    pub parts: Vec<(Duration, Duration)>,
    /// Only this part of the picture, in pixels of the video.
    pub crop: Option<Area>,
    pub mute: bool,
}

impl Cut {
    /// The whole video, as it is.
    pub fn whole(length: Duration) -> Self {
        Self {
            parts: vec![(Duration::ZERO, length)],
            crop: None,
            mute: false,
        }
    }

    /// How long the new file is.
    pub fn length(&self) -> Duration {
        self.parts
            .iter()
            .map(|(from, to)| to.saturating_sub(*from))
            .sum()
    }

    /// Whether a moment is kept.
    fn keeps(&self, at: Duration) -> bool {
        self.parts.iter().any(|(from, to)| at >= *from && at < *to)
    }

    /// Where the last kept moment ends.
    fn end(&self) -> Duration {
        self.parts
            .iter()
            .map(|part| part.1)
            .max()
            .unwrap_or_default()
    }
}

impl Export {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Same | Self::Small(_) => "mp4",
            Self::Gif => "gif",
        }
    }
}

impl Video {
    pub fn open(path: &Path) -> Result<Self, RecordError> {
        let output = Command::new("gst-discoverer-1.0")
            .arg(std::path::absolute(path).map_err(RecordError::Read)?)
            .env("LC_ALL", "C")
            .stdin(Stdio::null())
            .output()
            .map_err(|error| match error.kind() {
                ErrorKind::NotFound => RecordError::NoGStreamer,
                _ => RecordError::Start(error),
            })?;
        let about = String::from_utf8_lossy(&output.stdout);
        let (size, length, has_sound) = parse(&about).ok_or(RecordError::NotAVideo)?;
        Ok(Self {
            path: path.to_path_buf(),
            size,
            length,
            has_sound,
            frame_rate: frame_rate(&about),
        })
    }

    /// Gives `count` pictures, evenly spread, until `each` returns false. No side
    /// is longer than `side`.
    pub fn previews(
        &self,
        count: u32,
        side: u32,
        mut each: impl FnMut(Frame) -> bool,
    ) -> Result<(), RecordError> {
        let size = within(self.size, side);
        let millis = self.length.as_millis().max(1);
        let rate = format!("{}/{millis}", u64::from(count) * 1000);
        let mut pictures = Pictures::read(&self.path, size, &rate, None)?;
        while let Some(frame) = pictures.next()? {
            if !each(frame) {
                break;
            }
        }
        Ok(())
    }

    /// Writes what `cut` keeps. `progress` goes from 0 to 1. When `control`
    /// stops it, no file is left.
    pub fn export(
        &self,
        to: &Path,
        cut: &Cut,
        export: Export,
        control: &Control,
        progress: impl Fn(f32),
    ) -> Result<(), RecordError> {
        if cut.length().is_zero() {
            return Err(RecordError::Empty);
        }
        let result = self.write(to, cut, export, control, progress);
        if result.is_err() || control.is_stopped() {
            let _ = std::fs::remove_file(to);
        }
        result
    }

    fn write(
        &self,
        to: &Path,
        cut: &Cut,
        export: Export,
        control: &Control,
        progress: impl Fn(f32),
    ) -> Result<(), RecordError> {
        let length = cut.length();
        let sound = if export == Export::Gif || !self.has_sound || cut.mute {
            None
        } else {
            Some(self.sound(&cut.parts)?)
        };
        let Export::Small(limit) = export else {
            return self.encode(to, cut, export, None, sound.as_ref(), |part| {
                progress(part);
                !control.is_stopped()
            });
        };
        let taken = if sound.is_some() { SOUND_BITS } else { 0.0 };
        let mut aim = limit as f64 * 8.0 * 0.92;
        // The encoder does not hit the size exactly.
        loop {
            let bitrate = (aim / length.as_secs_f64().max(0.1) - taken).max(60_000.0);
            let bitrate = bitrate.min(20_000_000.0) as u32;
            self.encode(to, cut, export, Some(bitrate), sound.as_ref(), |part| {
                progress(part);
                !control.is_stopped()
            })?;
            if control.is_stopped() {
                return Ok(());
            }
            let size = std::fs::metadata(to).map_err(RecordError::Write)?.len();
            if size <= limit {
                return Ok(());
            }
            if bitrate <= 60_000 {
                return Err(RecordError::TooLong);
            }
            aim *= limit as f64 / size as f64 * 0.95;
        }
    }

    /// `each` is told how far it is, and returns false to stop.
    fn encode(
        &self,
        to: &Path,
        cut: &Cut,
        export: Export,
        bitrate: Option<u32>,
        sound: Option<&File>,
        each: impl Fn(f32) -> bool,
    ) -> Result<(), RecordError> {
        let crop = cut.crop.map(|area| inside(area, self.size));
        let shown = crop.map_or(self.size, |area| Size::new(area.width, area.height));
        let (size, per_second, rate) = match export {
            Export::Gif => (within(shown, GIF_SIDE), 12.5, "25/2".to_owned()),
            _ => {
                // As smooth as the original, and as the encoder can be.
                let most = mp4::frame_rate();
                let rate = self
                    .frame_rate
                    .map_or(most, |rate| (rate.round() as u32).clamp(1, most));
                let size = bitrate.map_or(shown, |bits| sharp(shown, bits, rate));
                (size, f64::from(rate), format!("{rate}/1"))
            }
        };
        let size = even(size);
        let mut encoder: Box<dyn Encoder> = match export {
            Export::Gif => Box::new(Gif::start(to, size)?),
            _ => Box::new(Mp4::start(
                to,
                size,
                bitrate.map_or(Rate::Screen, Rate::Limit),
                per_second as u32,
            )?),
        };
        let last = ((cut.end().as_secs_f64() * per_second).round() as u64).max(1);
        let crop = crop.map(|area| (area, self.size));
        let mut pictures = Pictures::read(&self.path, size, &rate, crop)?;
        let mut before: Option<Arc<Frame>> = None;
        for number in 0..last {
            // A video may end a little before its stated length.
            let Some(frame) = pictures.next()? else { break };
            if !each(number as f32 / last as f32) {
                return Ok(());
            }
            let at = Duration::from_secs_f64((number as f64 + 0.5) / per_second);
            if !cut.keeps(at) {
                continue;
            }
            let is_new = before.as_deref() != Some(&frame);
            let frame = Arc::new(frame);
            encoder.tick(&frame, is_new)?;
            before = Some(frame);
        }
        drop(pictures);
        if before.is_none() {
            return Err(RecordError::Empty);
        }
        encoder.finish()?;
        if let Some(sound) = sound {
            let mut sound = sound.try_clone().map_err(RecordError::Read)?;
            sound.rewind().map_err(RecordError::Read)?;
            mp4::add_sound(to, sound)?;
        }
        Ok(())
    }

    /// The raw sound of the parts, joined, with silence where there is none.
    fn sound(&self, parts: &[(Duration, Duration)]) -> Result<File, RecordError> {
        let caps = format!(
            "audioconvert ! audioresample ! audio/x-raw,{}",
            crate::sound::FORMAT
        );
        let mut process = Process::start(&self.path, &caps)?;
        let bytes = |time: Duration| (time.as_secs_f64() * SOUND_BYTES) as u64 / 4 * 4;
        let mut file = unnamed_file("cut").map_err(RecordError::Write)?;
        let (mut read, mut written) = (0, 0);
        for (from, to) in parts {
            let (from, to) = (bytes(*from).max(read), bytes(*to).max(read));
            let source = process.output();
            io::copy(&mut source.take(from - read), &mut io::sink()).map_err(RecordError::Read)?;
            let source = process.output();
            let copied = io::copy(&mut source.take(to - from), &mut file);
            copied.map_err(RecordError::Read)?;
            read = to;
            written += to - from;
            // What the file lacks at its end is silence.
            file.set_len(written).map_err(RecordError::Write)?;
            file.seek(io::SeekFrom::End(0))
                .map_err(RecordError::Write)?;
        }
        file.flush().map_err(RecordError::Write)?;
        Ok(file)
    }
}

/// GStreamer reading a file, until this is dropped.
struct Process(Child, ChildStdout);

impl Process {
    fn start(path: &Path, rest: &str) -> Result<Self, RecordError> {
        let mut location = std::ffi::OsString::from("location=");
        location.push(path);
        let mut command = Command::new("gst-launch-1.0");
        let mut process = mp4::decode_on_card(&mut command)
            .args(["-q", "filesrc"])
            .arg(location)
            .args(["!", "decodebin", "!"])
            .args(rest.split_whitespace())
            .args(["!", "fdsink", "fd=1"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            // Ctrl+C in a terminal is for Seized Desktop only.
            .process_group(0)
            .spawn()
            .map_err(RecordError::Start)?;
        let Some(output) = process.stdout.take() else {
            return Err(RecordError::NotAVideo);
        };
        Ok(Self(process, output))
    }

    fn output(&mut self) -> &mut ChildStdout {
        &mut self.1
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

struct Pictures {
    process: Process,
    size: Size,
}

impl Pictures {
    /// `crop` is the part to keep, and the size of the whole picture.
    fn read(
        path: &Path,
        size: Size,
        rate: &str,
        crop: Option<(Area, Size)>,
    ) -> Result<Self, RecordError> {
        let Size { width, height } = size;
        let crop = crop.map_or_else(String::new, |(area, whole)| {
            let right = whole.width - area.x - area.width;
            let bottom = whole.height - area.y - area.height;
            format!(
                "videocrop left={} top={} right={right} bottom={bottom} ! ",
                area.x, area.y
            )
        });
        let process = Process::start(
            path,
            &format!(
                "videorate ! videoconvert n-threads=4 ! {crop}videoscale ! \
                 video/x-raw,format=RGBA,width={width},height={height},framerate={rate},\
                 pixel-aspect-ratio=1/1"
            ),
        )?;
        Ok(Self { process, size })
    }

    fn next(&mut self) -> Result<Option<Frame>, RecordError> {
        let length = self.size.width as usize * self.size.height as usize * 4;
        let mut pixels = vec![0; length];
        match self.process.output().read_exact(&mut pixels) {
            Err(error) if error.kind() == ErrorKind::UnexpectedEof => return Ok(None),
            result => result.map_err(RecordError::Read)?,
        }
        let frame = Frame::from_rgba(self.size, pixels);
        frame
            .map(Some)
            .map_err(|error| RecordError::Source(Box::new(error)))
    }
}

/// Within the picture, and at least 16 pixels each way.
fn inside(area: Area, whole: Size) -> Area {
    let width = area.width.clamp(16.min(whole.width), whole.width);
    let height = area.height.clamp(16.min(whole.height), whole.height);
    Area {
        x: area.x.min(whole.width - width),
        y: area.y.min(whole.height - height),
        width,
        height,
    }
}

/// Made smaller until no side is longer than `side`.
fn within(size: Size, side: u32) -> Size {
    scaled(
        size,
        f64::from(side) / f64::from(size.width.max(size.height).max(1)),
    )
}

/// Small enough to look good with this many bits a second.
fn sharp(size: Size, bitrate: u32, frame_rate: u32) -> Size {
    let pixels = f64::from(size.width) * f64::from(size.height);
    let enough = f64::from(bitrate) / f64::from(frame_rate) / 0.05;
    // Text cannot be read in anything smaller.
    let least = 480.0 / f64::from(size.width.max(size.height).max(1));
    scaled(size, (enough / pixels.max(1.0)).sqrt().max(least))
}

/// Never larger.
fn scaled(size: Size, factor: f64) -> Size {
    if factor >= 1.0 {
        return size;
    }
    let side = |length: u32| (f64::from(length) * factor).round() as u32;
    Size::new(side(size.width).max(16), side(size.height).max(16))
}

/// H.264 wants an even number of pixels each way.
fn even(size: Size) -> Size {
    Size::new((size.width & !1).max(16), (size.height & !1).max(16))
}

/// Pictures a second, as `gst-discoverer-1.0` tells it: `Frame rate: 60/1`.
fn frame_rate(about: &str) -> Option<f64> {
    let value = about
        .lines()
        .find_map(|line| line.trim().strip_prefix("Frame rate:"))?;
    let (top, bottom) = value.trim().split_once('/')?;
    let rate = top.parse::<f64>().ok()? / bottom.parse::<f64>().ok()?;
    (rate.is_finite() && rate > 0.0).then_some(rate)
}

/// Reads what `gst-discoverer-1.0` tells about a file.
fn parse(about: &str) -> Option<(Size, Duration, bool)> {
    let value = |name: &str| {
        let line = about
            .lines()
            .find_map(|line| line.trim().strip_prefix(name))?;
        Some(line.trim())
    };
    let mut clock = value("Duration:")?.split(':');
    let hours: f64 = clock.next()?.parse().ok()?;
    let minutes: f64 = clock.next()?.parse().ok()?;
    let seconds: f64 = clock.next()?.parse().ok()?;
    let length = Duration::try_from_secs_f64(hours * 3600.0 + minutes * 60.0 + seconds).ok()?;
    let size = Size::new(
        value("Width:")?.parse().ok()?,
        value("Height:")?.parse().ok()?,
    );
    let has_sound = about
        .lines()
        .any(|line| line.trim_start().starts_with("audio #"));
    (!length.is_zero()).then_some((size, length, has_sound))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_gstreamer_tells_is_understood() {
        let about = "Properties:\n  Duration: 0:01:20.500000000\n  container #0: Quicktime\n    \
                     video #1: H.264\n      Width: 1920\n      Height: 1080\n    audio #2: AAC\n";
        let expected = (Size::new(1920, 1080), Duration::from_millis(80_500), true);
        assert_eq!(parse(about), Some(expected));
        assert_eq!(parse("Done discovering\nAn error was encountered"), None);
        assert_eq!(
            frame_rate("      Frame rate: 60000/1001\n").map(f64::round),
            Some(60.0)
        );
        assert_eq!(frame_rate("      Frame rate: 0/1\n"), None);
    }

    #[test]
    fn a_cut_keeps_its_parts_and_a_crop_stays_inside() {
        let second = Duration::from_secs;
        let cut = Cut {
            parts: vec![(second(1), second(3)), (second(5), second(6))],
            crop: None,
            mute: false,
        };
        assert_eq!(cut.length(), second(3));
        assert_eq!(cut.end(), second(6));
        assert!(cut.keeps(second(2)) && cut.keeps(second(5)));
        assert!(!cut.keeps(second(4)) && !cut.keeps(second(6)));
        let whole = Size::new(100, 50);
        let wide = Area {
            x: 90,
            y: 0,
            width: 500,
            height: 4,
        };
        assert_eq!(
            inside(wide, whole),
            Area {
                x: 0,
                y: 0,
                width: 100,
                height: 16
            }
        );
    }

    #[test]
    fn a_small_file_gets_a_smaller_picture() {
        let full = Size::new(1920, 1080);
        assert_eq!(sharp(full, 20_000_000, 30), full);
        let small = sharp(full, 600_000, 30);
        assert!(small.width < 1000 && small.width >= 480);
        assert_eq!(sharp(full, 1, 30).width, 480);
        assert_eq!(within(full, 720), Size::new(720, 405));
        assert_eq!(even(Size::new(720, 405)), Size::new(720, 404));
    }
}
