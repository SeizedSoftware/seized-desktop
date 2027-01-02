//! Records sound next to the picture. A GStreamer process reads it, and a thread
//! here writes it down in step with the clock of the picture: what is missing
//! becomes silence, so the two never drift apart.

use std::{
    fs::File,
    io::{self, Read, Seek, Write},
    process::{Child, ChildStdout, Command, Stdio},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use desktop_core::Sound;

use crate::{RecordError, unnamed_file};

const RATE: u64 = 48_000;
/// Two channels of two bytes.
const SAMPLE: u64 = 4;
/// A hundredth of a second, in bytes.
const CHUNK: usize = (RATE * SAMPLE / 100) as usize;
/// Sound arrives in bursts; only a longer gap than this is filled up.
const SLACK: u64 = RATE / 10;

/// How GStreamer calls the raw sound here.
pub const FORMAT: &str = "format=S16LE,rate=48000,channels=2";

const ELEMENTS: [&str; 5] = [
    "pulsesrc",
    "audiomixer",
    "audioresample",
    "rawaudioparse",
    "aacparse",
];

/// Whether this machine can record sound.
pub fn can_record() -> bool {
    ELEMENTS.iter().all(|element| crate::mp4::exists(element)) && encoder().is_some()
}

/// What turns sound into AAC. Each family of Linux has another one: Ubuntu the
/// first, Fedora and Arch the second.
pub fn encoder() -> Option<&'static str> {
    const ENCODERS: [&str; 3] = ["voaacenc", "fdkaacenc", "avenc_aac"];
    ENCODERS.into_iter().find(|one| crate::mp4::exists(one))
}

/// Where the picture is, so the sound can keep up with it.
#[derive(Default)]
struct Timeline {
    /// When the picture started, moved along by every pause.
    start: Option<Instant>,
    paused: Option<Instant>,
}

impl Timeline {
    fn resume(&mut self, at: Instant) {
        if let (Some(since), Some(start)) = (self.paused.take(), &mut self.start) {
            *start += at.saturating_duration_since(since);
        }
    }

    /// How far the picture is. `None` while nothing is recorded.
    fn at(&self, now: Instant) -> Option<Duration> {
        let start = self.start.filter(|_| self.paused.is_none())?;
        Some(now.saturating_duration_since(start))
    }
}

fn lock(timeline: &Mutex<Timeline>) -> MutexGuard<'_, Timeline> {
    timeline.lock().unwrap_or_else(PoisonError::into_inner)
}

pub struct Recorder {
    process: Child,
    writer: Option<JoinHandle<io::Result<(File, u64)>>>,
    timeline: Arc<Mutex<Timeline>>,
}

impl Recorder {
    /// Listens right away, because that takes a moment to begin. Nothing is kept
    /// before [`Self::begin`].
    pub fn listen(sound: Sound) -> Result<Self, RecordError> {
        let file = unnamed_file("sound").map_err(RecordError::Start)?;
        let mut process = Command::new("gst-launch-1.0")
            .args(pipeline(sound).split_whitespace())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(RecordError::Start)?;
        let timeline = Arc::new(Mutex::new(Timeline::default()));
        let writer = process.stdout.take().map(|source| {
            let timeline = Arc::clone(&timeline);
            thread::spawn(move || write(source, file, &timeline))
        });
        Ok(Self {
            process,
            writer,
            timeline,
        })
    }

    pub fn begin(&self, at: Instant) {
        lock(&self.timeline).start.get_or_insert(at);
    }

    pub fn pause(&self, at: Instant) {
        lock(&self.timeline).paused.get_or_insert(at);
    }

    pub fn resume(&self, at: Instant) {
        lock(&self.timeline).resume(at);
    }

    /// The raw sound, exactly as long as the picture. `None` when nothing could
    /// be heard at all.
    pub fn finish(mut self, length: Duration) -> Result<Option<File>, RecordError> {
        self.stop();
        let Some(writer) = self.writer.take() else {
            return Ok(None);
        };
        let written = match writer.join() {
            Ok(written) => written.map_err(RecordError::Write)?,
            Err(panic) => std::panic::resume_unwind(panic),
        };
        let (mut file, samples) = written;
        if samples == 0 {
            return Ok(None);
        }
        // Growing a file fills it with zeros, which is silence.
        file.set_len(samples_in(length) * SAMPLE)
            .and_then(|()| file.rewind())
            .map_err(RecordError::Write)?;
        Ok(Some(file))
    }

    fn stop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        // The microphone must never stay on.
        self.stop();
    }
}

fn pipeline(sound: Sound) -> String {
    let raw = "audioconvert ! audioresample ! audio/x-raw,rate=48000,channels=2";
    let source = |device: &str| {
        format!(
            "pulsesrc {device} client-name=Seized Desktop latency-time=10000 ! {raw} ! queue ! mix."
        )
    };
    let mut pipeline =
        format!("-q audiomixer name=mix ! audioconvert ! audio/x-raw,{FORMAT} ! fdsink fd=1");
    if sound.computer {
        pipeline = format!("{pipeline} {}", source("device=@DEFAULT_MONITOR@"));
    }
    if sound.microphone {
        pipeline = format!("{pipeline} {}", source(""));
    }
    pipeline
}

fn samples_in(time: Duration) -> u64 {
    (time.as_nanos() * u128::from(RATE) / 1_000_000_000) as u64
}

/// Returns how many samples it wrote.
fn write(
    mut source: ChildStdout,
    file: File,
    timeline: &Mutex<Timeline>,
) -> io::Result<(File, u64)> {
    let mut file = io::BufWriter::new(file);
    let mut chunk = [0; CHUNK];
    let mut written = 0;
    while source.read_exact(&mut chunk).is_ok() {
        let Some(time) = lock(timeline).at(Instant::now()) else {
            continue;
        };
        let silence = gap(written, samples_in(time));
        io::copy(&mut io::repeat(0).take(silence * SAMPLE), &mut file)?;
        file.write_all(&chunk)?;
        written += silence + CHUNK as u64 / SAMPLE;
    }
    Ok((file.into_inner()?, written))
}

/// How much silence belongs before a chunk that just came in.
fn gap(written: u64, now: u64) -> u64 {
    let missing = now.saturating_sub(written + CHUNK as u64 / SAMPLE);
    if missing > SLACK { missing } else { 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_real_gap_becomes_silence() {
        assert_eq!(gap(0, 480), 0);
        assert_eq!(gap(48_000, 49_000), 0);
        assert_eq!(gap(48_000, 96_000), 47_520);
        assert_eq!(gap(96_000, 48_000), 0);
        assert_eq!(samples_in(Duration::from_millis(1500)), 72_000);
    }

    #[test]
    fn a_pause_takes_no_time() {
        let zero = Instant::now();
        let after = |seconds| zero + Duration::from_secs(seconds);
        let mut timeline = Timeline::default();
        assert_eq!(timeline.at(after(1)), None);
        timeline.start = Some(after(1));
        timeline.paused = Some(after(3));
        assert_eq!(timeline.at(after(4)), None);
        timeline.resume(after(8));
        assert_eq!(timeline.at(after(9)), Some(Duration::from_secs(3)));
    }

    #[test]
    fn only_the_chosen_sources_are_opened() {
        let sound = |microphone, computer| Sound {
            microphone,
            computer,
        };
        let count = |sound| pipeline(sound).matches("pulsesrc").count();
        assert_eq!(count(sound(true, true)), 2);
        assert!(!pipeline(sound(true, false)).contains("MONITOR"));
        assert_eq!(count(sound(false, true)), 1);
        assert!(pipeline(sound(false, true)).contains("MONITOR"));
    }
}
