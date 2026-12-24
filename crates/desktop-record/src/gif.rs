//! Animated GIF. Only what changed is written, which keeps files small.

use std::{
    fs::File,
    io::BufWriter,
    path::Path,
    sync::{
        Arc,
        mpsc::{SyncSender, sync_channel},
    },
    thread::JoinHandle,
};

use desktop_core::{Area, Frame, Size};
use gif::{DisposalMethod, EncodingError, Repeat};

use crate::{Encoder, RecordError};

/// The time between two frames, in the unit GIF uses. Viewers slow down
/// anything much faster.
pub const HUNDREDTHS: u16 = 8;

/// How many frames may wait for the encoder. It is slower than the screen when
/// much changes, and frames are large.
const QUEUE: usize = 8;

struct Step {
    frame: Arc<Frame>,
    /// How long it stays, in hundredths of a second.
    delay: u16,
}

/// Choosing colours takes longer than a tick, so it happens on its own thread.
pub struct Gif {
    steps: Option<SyncSender<Step>>,
    writer: Option<JoinHandle<Result<(), EncodingError>>>,
    current: Option<Step>,
}

impl Gif {
    pub fn start(path: &Path, size: Size) -> Result<Self, RecordError> {
        let side = |length: u32| u16::try_from(length).map_err(|_| RecordError::TooLarge);
        let (width, height) = (side(size.width)?, side(size.height)?);
        let file = BufWriter::new(File::create(path).map_err(RecordError::Write)?);
        let mut encoder = gif::Encoder::new(file, width, height, &[])?;
        encoder.set_repeat(Repeat::Infinite)?;

        let (steps, queue) = sync_channel::<Step>(QUEUE);
        let writer = std::thread::spawn(move || {
            let mut before: Option<Arc<Frame>> = None;
            for Step { frame, delay } in queue {
                let area = before
                    .as_ref()
                    .map_or(Some(whole(size)), |before| changed(before, &frame));
                encoder.write_frame(&encode(&frame, area, delay))?;
                before = Some(frame);
            }
            Ok(())
        });
        Ok(Self {
            steps: Some(steps),
            writer: Some(writer),
            current: None,
        })
    }

    fn send(&mut self, step: Step) -> Result<(), RecordError> {
        let sent = self
            .steps
            .as_ref()
            .is_some_and(|steps| steps.send(step).is_ok());
        // The writer only hangs up after an error.
        if sent { Ok(()) } else { self.close() }
    }

    fn close(&mut self) -> Result<(), RecordError> {
        drop(self.steps.take());
        match self.writer.take().map(JoinHandle::join) {
            Some(Ok(result)) => Ok(result?),
            Some(Err(panic)) => std::panic::resume_unwind(panic),
            None => Ok(()),
        }
    }
}

impl Encoder for Gif {
    fn tick(&mut self, frame: &Arc<Frame>, is_new: bool) -> Result<(), RecordError> {
        if !is_new
            && let Some(current) = &mut self.current
            && let Some(delay) = current.delay.checked_add(HUNDREDTHS)
        {
            current.delay = delay;
            return Ok(());
        }
        let next = Step {
            frame: Arc::clone(frame),
            delay: HUNDREDTHS,
        };
        match self.current.replace(next) {
            Some(shown) => self.send(shown),
            None => Ok(()),
        }
    }

    fn finish(mut self: Box<Self>) -> Result<(), RecordError> {
        if let Some(last) = self.current.take() {
            self.send(last)?;
        }
        self.close()
    }
}

fn whole(size: Size) -> Area {
    Area {
        x: 0,
        y: 0,
        width: size.width,
        height: size.height,
    }
}

/// The smallest area with every pixel that differs. `None` when none do.
fn changed(before: &Frame, after: &Frame) -> Option<Area> {
    let size = after.size();
    let stride = size.width as usize * 4;
    let rows = || {
        before
            .pixels()
            .chunks_exact(stride)
            .zip(after.pixels().chunks_exact(stride))
    };
    let top = rows().position(|(a, b)| a != b)?;
    let bottom = rows().rposition(|(a, b)| a != b)?;
    let (mut left, mut right) = (stride, 0);
    for (a, b) in rows().skip(top).take(bottom + 1 - top) {
        let differs = |(a, b): (&u8, &u8)| a != b;
        if let Some(first) = a.iter().zip(b).position(differs) {
            left = left.min(first);
        }
        if let Some(last) = a.iter().zip(b).rposition(differs) {
            right = right.max(last);
        }
    }
    let (left, right) = (left / 4, right / 4);
    Some(Area {
        x: left as u32,
        y: top as u32,
        width: (right + 1 - left) as u32,
        height: (bottom + 1 - top) as u32,
    })
}

/// `area` is `None` when only time passed.
fn encode(frame: &Frame, area: Option<Area>, delay: u16) -> gif::Frame<'static> {
    // A GIF frame cannot be empty, so one pixel is repeated.
    let area = area.unwrap_or(Area {
        x: 0,
        y: 0,
        width: 1,
        height: 1,
    });
    let stride = frame.size().width as usize * 4;
    let (left, width) = (area.x as usize * 4, area.width as usize * 4);
    let mut pixels: Vec<u8> = frame
        .pixels()
        .chunks_exact(stride)
        .skip(area.y as usize)
        .take(area.height as usize)
        .flat_map(|row| &row[left..left + width])
        .copied()
        .collect();
    // Checked to fit when the recording started.
    let side = |length: u32| length as u16;
    // 10 is the crate's advice for speed: good colours at a sixth of the time.
    let mut encoded =
        gif::Frame::from_rgba_speed(side(area.width), side(area.height), &mut pixels, 10);
    (encoded.left, encoded.top) = (side(area.x), side(area.y));
    encoded.delay = delay;
    encoded.dispose = DisposalMethod::Keep;
    encoded
}

#[cfg(test)]
pub mod tests {
    use super::*;

    const SIZE: Size = Size::new(20, 10);

    /// A dark picture with one bright pixel.
    fn dot(x: usize, y: usize) -> Arc<Frame> {
        let mut pixels = [0, 0, 0, 255].repeat(200);
        pixels[(y * 20 + x) * 4..][..3].fill(250);
        Arc::new(Frame::from_rgba(SIZE, pixels).unwrap())
    }

    fn frames(path: &Path) -> Vec<gif::Frame<'static>> {
        let mut decoder = gif::DecodeOptions::new()
            .read_info(File::open(path).unwrap())
            .unwrap();
        std::iter::from_fn(|| decoder.read_next_frame().unwrap().cloned()).collect()
    }

    /// How long a GIF takes, in hundredths of a second.
    pub fn length(path: &Path) -> u32 {
        frames(path)
            .iter()
            .map(|frame| u32::from(frame.delay))
            .sum()
    }

    #[test]
    fn only_the_changed_part_is_written_and_stillness_costs_nothing() {
        let path =
            std::env::temp_dir().join(format!("seized-desktop-diff-{}.gif", std::process::id()));
        let mut gif = Box::new(Gif::start(&path, SIZE).unwrap());
        let (first, second) = (dot(3, 4), dot(8, 6));
        for (frame, is_new) in [
            (&first, true),
            (&first, false),
            (&first, false),
            (&second, true),
        ] {
            gif.tick(frame, is_new).unwrap();
        }
        gif.finish().unwrap();

        let frames = frames(&path);
        std::fs::remove_file(path).unwrap();
        let [whole, part] = &frames[..] else {
            panic!("two frames, not {}", frames.len());
        };
        assert_eq!((whole.width, whole.height, whole.delay), (20, 10, 24));
        assert_eq!((part.left, part.top), (3, 4));
        assert_eq!((part.width, part.height, part.delay), (6, 3, 8));
    }

    #[test]
    fn the_same_picture_twice_has_no_changed_area() {
        assert_eq!(changed(&dot(1, 1), &dot(1, 1)), None);
    }
}
