//! Turns frames into a video file.
//!
//! [`record`] asks for a new frame on every tick of a steady clock and hands it
//! to an encoder: [`Format::Mp4`] through GStreamer, [`Format::Gif`] in Rust.
//! See `docs/adr/0008-recording.md`.

mod clock;
mod gif;
mod mp4;
mod sound;
pub mod video;

use std::{
    fs::File,
    io,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use desktop_core::{Area, Frame, Size, Sound};

use self::{clock::Clock, sound::Recorder};

pub use mp4::Engine;
pub use sound::can_record as can_record_sound;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Mp4,
    Gif,
}

impl Format {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Mp4 => "mp4",
            Self::Gif => "gif",
        }
    }

    /// The time between two frames.
    fn interval(self) -> Duration {
        match self {
            Self::Mp4 => Duration::from_nanos(1_000_000_000 / u64::from(mp4::frame_rate())),
            Self::Gif => Duration::from_millis(u64::from(gif::HUNDREDTHS) * 10),
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum RecordError {
    #[error(
        "recording MP4 needs GStreamer; install gstreamer1.0-tools and gstreamer1.0-plugins-bad, or record a GIF"
    )]
    NoGStreamer,
    #[error("could not start GStreamer")]
    Start(#[source] io::Error),
    #[error("GStreamer stopped: {0}")]
    Encoder(String),
    #[error("the recording is saved, but without sound: {0}")]
    AddSound(String),
    #[error("could not write the recording")]
    Write(#[source] io::Error),
    #[error("could not write the GIF")]
    Gif(#[from] ::gif::EncodingError),
    #[error("a GIF can be at most 65535 pixels wide and high")]
    TooLarge,
    #[error("could not read the video")]
    Read(#[source] io::Error),
    #[error("this is not a video that GStreamer can read")]
    NotAVideo,
    #[error("this part is too long to become that small")]
    TooLong,
    #[error("there was nothing to record")]
    Empty,
    #[error("lost the picture of the screen")]
    Source(#[source] Box<dyn std::error::Error + Send + Sync>),
}

/// Pauses and ends a recording, from any thread.
#[derive(Debug, Clone, Default)]
pub struct Control(Arc<Switches>);

#[derive(Debug, Default)]
struct Switches {
    stopped: AtomicBool,
    paused: AtomicBool,
}

impl Control {
    /// For a recording that waits before it starts.
    pub fn paused() -> Self {
        let control = Self::default();
        control.pause(true);
        control
    }

    pub fn stop(&self) {
        self.0.stopped.store(true, Ordering::Relaxed);
    }

    pub fn is_stopped(&self) -> bool {
        self.0.stopped.load(Ordering::Relaxed)
    }

    pub fn pause(&self, pause: bool) {
        self.0.paused.store(pause, Ordering::Relaxed);
    }

    pub fn is_paused(&self) -> bool {
        self.0.paused.load(Ordering::Relaxed)
    }
}

trait Encoder {
    /// Adds one tick of the clock. `is_new` is false while nothing moves.
    fn tick(&mut self, frame: &Arc<Frame>, is_new: bool) -> Result<(), RecordError>;
    fn finish(self: Box<Self>) -> Result<(), RecordError>;
}

/// Whether this machine can make the format. Asked before the user selects a
/// region, so they do not do that for nothing.
pub fn check(format: Format) -> Result<(), RecordError> {
    match format {
        Format::Mp4 => mp4::check(),
        Format::Gif => Ok(()),
    }
}

/// Records into `path` until `control` stops it. Nothing of a pause is kept,
/// and one that was stopped before it started leaves no file.
///
/// `next` waits for a new frame until the given moment, and returns `None` when
/// the screen did not change. `sound` only goes into an MP4. Every frame must have the size `size`. When it
/// fails halfway, what was recorded until then is kept and the error returned.
pub fn record<E>(
    format: Format,
    size: Size,
    path: &Path,
    sound: Sound,
    control: &Control,
    mut next: impl FnMut(Instant) -> Result<Option<Frame>, E>,
) -> Result<(), RecordError>
where
    E: std::error::Error + Send + Sync + 'static,
{
    let mut encoder: Box<dyn Encoder> = match format {
        Format::Mp4 => Box::new(mp4::Mp4::start(
            path,
            size,
            mp4::Rate::Screen,
            mp4::frame_rate(),
        )?),
        Format::Gif => Box::new(gif::Gif::start(path, size)?),
    };
    let listener = match format {
        Format::Mp4 if sound != Sound::NONE => Some(Recorder::listen(sound)?),
        _ => None,
    };
    let mut ticks = 0;
    let mut latest: Option<Arc<Frame>> = None;
    let mut clock: Option<Clock> = None;
    let mut failed = None;

    let mut paused: Option<Instant> = None;

    while !control.is_stopped() {
        let is_paused = control.is_paused();
        if is_paused && paused.is_none() {
            let now = Instant::now();
            paused = Some(now);
            if let Some(listener) = &listener {
                listener.pause(now);
            }
        } else if !is_paused && let Some(since) = paused.take() {
            let now = Instant::now();
            if let Some(clock) = &mut clock {
                clock.skip(now.saturating_duration_since(since));
            }
            if let Some(listener) = &listener {
                listener.resume(now);
            }
        }
        // During a pause the screen is still followed, so the recording goes on
        // with what is there then, and not with something from the pause.
        let deadline = match &clock {
            Some(clock) if !is_paused => clock.next(),
            _ => Instant::now() + Duration::from_millis(50),
        };
        let frame = match next(deadline) {
            Ok(frame) => frame,
            Err(error) => {
                failed = Some(RecordError::Source(Box::new(error)));
                break;
            }
        };
        let mut is_new = frame.is_some();
        if let Some(frame) = frame {
            latest = Some(Arc::new(frame));
        }
        // The recording starts with its first picture.
        let Some(latest) = &latest else { continue };
        if is_paused {
            continue;
        }
        let clock = clock.get_or_insert_with(|| {
            let now = Instant::now();
            if let Some(listener) = &listener {
                listener.begin(now);
            }
            Clock::start(now, format.interval())
        });
        std::thread::sleep(clock.next().saturating_duration_since(Instant::now()));
        // More than one when the encoder could not keep up: the picture then
        // stutters, but the recording keeps its length.
        for _ in 0..clock.due(Instant::now()) {
            encoder.tick(latest, is_new)?;
            is_new = false;
            ticks += 1;
        }
    }

    if latest.is_none() {
        return Err(failed.unwrap_or(RecordError::Empty));
    }
    if ticks == 0 {
        drop(encoder);
        std::fs::remove_file(path).map_err(RecordError::Write)?;
        return failed.map_or(Ok(()), Err);
    }
    // The microphone goes off before the rest is written.
    let sound = listener.map(|listener| listener.finish(format.interval() * ticks));
    encoder.finish()?;
    match sound.transpose()? {
        Some(Some(sound)) => mp4::add_sound(path, sound)?,
        Some(None) => {
            let reason = "nothing could be heard".to_owned();
            return Err(failed.unwrap_or(RecordError::AddSound(reason)));
        }
        None => {}
    }
    failed.map_or(Ok(()), Err)
}

/// The closest area that can be encoded: H.264 wants an even number of pixels
/// each way, and at least 16.
pub fn fit(area: Area, limit: Size) -> Area {
    let side = |start: u32, length: u32, limit: u32| {
        let length = (length.max(16) & !1).min(limit & !1);
        (start.min(limit - length), length)
    };
    let (x, width) = side(area.x, area.width, limit.width);
    let (y, height) = side(area.y, area.height, limit.height);
    Area {
        x,
        y,
        width,
        height,
    }
}

/// A file that disappears by itself once nobody has it open.
pub(crate) fn unnamed_file(purpose: &str) -> io::Result<File> {
    let path =
        std::env::temp_dir().join(format!("seized-desktop-{purpose}-{}", std::process::id()));
    let file = File::options()
        .read(true)
        .write(true)
        .create_new(true)
        .open(&path)?;
    std::fs::remove_file(path)?;
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(x: u32, y: u32, width: u32, height: u32) -> Area {
        Area {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn an_area_becomes_even_and_stays_on_the_monitor() {
        let limit = Size::new(1001, 800);
        assert_eq!(fit(area(5, 6, 101, 100), limit), area(5, 6, 100, 100));
        assert_eq!(fit(area(999, 799, 1, 1), limit), area(985, 784, 16, 16));
        assert_eq!(fit(area(0, 0, 1001, 800), limit), area(0, 0, 1000, 800));
    }

    #[test]
    fn a_recording_lasts_as_long_as_it_took() {
        let path =
            std::env::temp_dir().join(format!("seized-desktop-length-{}.gif", std::process::id()));
        let size = Size::new(16, 16);
        let control = Control::default();
        let started = Instant::now();
        let mut shade = 0_u8;
        record(Format::Gif, size, &path, Sound::default(), &control, |_| {
            if started.elapsed() > Duration::from_millis(500) {
                control.stop();
            }
            shade = shade.wrapping_add(60);
            let frame = Frame::from_rgba(size, vec![shade; 16 * 16 * 4]);
            frame.map(Some)
        })
        .unwrap();
        let length = gif::tests::length(&path);
        std::fs::remove_file(path).unwrap();
        assert!((40..=72).contains(&length), "{length} hundredths");
    }

    #[test]
    fn a_pause_is_left_out() {
        let path =
            std::env::temp_dir().join(format!("seized-desktop-pause-{}.gif", std::process::id()));
        let size = Size::new(16, 16);
        let control = Control::default();
        let started = Instant::now();
        record(Format::Gif, size, &path, Sound::NONE, &control, |until| {
            let now = started.elapsed().as_millis();
            control.pause((200..700).contains(&now));
            if now > 1000 {
                control.stop();
            }
            std::thread::sleep(until.saturating_duration_since(Instant::now()));
            Frame::from_rgba(size, vec![now as u8; 16 * 16 * 4]).map(Some)
        })
        .unwrap();
        let length = gif::tests::length(&path);
        std::fs::remove_file(path).unwrap();
        assert!((40..=72).contains(&length), "{length} hundredths");
    }

    #[test]
    fn stopping_before_the_start_leaves_nothing() {
        let path =
            std::env::temp_dir().join(format!("seized-desktop-early-{}.gif", std::process::id()));
        let size = Size::new(16, 16);
        let control = Control::paused();
        record(Format::Gif, size, &path, Sound::NONE, &control, |_| {
            control.stop();
            Frame::from_rgba(size, vec![9; 16 * 16 * 4]).map(Some)
        })
        .unwrap();
        assert!(!path.exists());
    }

    #[test]
    fn a_source_that_fails_at_once_is_reported() {
        let path =
            std::env::temp_dir().join(format!("seized-desktop-fails-{}.gif", std::process::id()));
        let result = record(
            Format::Gif,
            Size::new(16, 16),
            &path,
            Sound::NONE,
            &Control::default(),
            |_| Err(io::Error::other("gone")),
        );
        let _ = std::fs::remove_file(path);
        assert!(matches!(result, Err(RecordError::Source(_))));
    }
}
