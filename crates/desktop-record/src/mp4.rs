//! MP4 with H.264, made by a separate GStreamer process.
//!
//! The video card encodes when it can: an NVIDIA card through NVENC, other
//! cards through VA-API. Otherwise the processor does, with x264 or OpenH264.

use std::{
    ffi::OsString,
    fs::File,
    io::{ErrorKind, Read, Seek, Write},
    os::unix::process::CommandExt,
    path::Path,
    process::{Child, ChildStdin, Command, Stdio},
    sync::{Arc, OnceLock},
};

use desktop_core::{Frame, Size};

use crate::{Encoder, RecordError, unnamed_file};

/// What GStreamer must have besides an encoder.
const ELEMENTS: [&str; 3] = ["h264parse", "mp4mux", "rawvideoparse"];

/// What turns pictures into H.264.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Engine {
    /// NVENC on an NVIDIA card.
    Nvidia,
    /// VA-API, on Intel and AMD.
    VaApi,
    /// x264 on the processor.
    X264,
    /// OpenH264 on the processor: slow and the least sharp.
    OpenH264,
}

impl Engine {
    /// Best first.
    const ALL: [Self; 4] = [Self::Nvidia, Self::VaApi, Self::X264, Self::OpenH264];

    /// The best one that works on this machine. Found once: each is tried on a
    /// few tiny pictures, since an element can exist without its driver.
    pub fn find() -> Option<Self> {
        static FOUND: OnceLock<Option<Engine>> = OnceLock::new();
        *FOUND.get_or_init(|| {
            if !ELEMENTS.iter().all(|element| exists(element)) {
                return None;
            }
            Self::ALL
                .into_iter()
                .find(|engine| exists(engine.element()) && engine.works())
        })
    }

    fn element(self) -> &'static str {
        match self {
            Self::Nvidia => "nvcudah264enc",
            Self::VaApi => "vaapih264enc",
            Self::X264 => "x264enc",
            Self::OpenH264 => "openh264enc",
        }
    }

    pub fn is_video_card(self) -> bool {
        matches!(self, Self::Nvidia | Self::VaApi)
    }

    /// For people.
    pub fn name(self) -> &'static str {
        match self {
            Self::Nvidia => "NVIDIA video card",
            Self::VaApi => "video card",
            Self::X264 | Self::OpenH264 => "processor",
        }
    }

    /// Pictures a second: a video card keeps up with 60 on a large screen.
    pub fn frame_rate(self) -> u32 {
        if self.is_video_card() { 60 } else { 30 }
    }

    fn works(self) -> bool {
        let test = format!(
            "-q videotestsrc num-buffers=3 ! video/x-raw,format=RGBA,width=320,height=240,framerate=30/1 ! {} ! fakesink",
            self.elements(Rate::Screen, 30)
        );
        Command::new("gst-launch-1.0")
            .args(test.split_whitespace())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|status| status.success())
    }

    /// From RGBA pictures to H.264.
    fn elements(self, rate: Rate, frame_rate: u32) -> String {
        let gop = frame_rate * 2;
        let convert = |format: &str| {
            format!("videoconvert n-threads=8 ! video/x-raw,format={format},colorimetry=bt709")
        };
        // Bits a second, in kilobits for the encoders that want those.
        let limit = match rate {
            Rate::Screen => None,
            Rate::Limit(bits) => Some(bits / 1000),
        };
        match (self, limit) {
            // Constant quality: sharp text when something moves, and almost
            // nothing for a screen that stands still.
            (Self::Nvidia, None) => format!(
                "{} ! nvcudah264enc preset=p5 tune=high-quality rate-control=vbr const-quality=20 \
                 bitrate=0 max-bitrate=80000 spatial-aq=true gop-size={gop} ! video/x-h264,profile=high",
                convert("NV12")
            ),
            (Self::Nvidia, Some(kilobits)) => format!(
                "{} ! nvcudah264enc preset=p5 tune=high-quality rate-control=vbr bitrate={kilobits} \
                 max-bitrate={} multi-pass=two-pass-quarter spatial-aq=true gop-size={gop} \
                 ! video/x-h264,profile=high",
                convert("NV12"),
                kilobits / 4 * 5
            ),
            (Self::VaApi, None) => format!(
                "{} ! vaapih264enc rate-control=cqp init-qp=20 keyframe-period={gop} \
                 ! video/x-h264,profile=high",
                convert("NV12")
            ),
            (Self::VaApi, Some(kilobits)) => format!(
                "{} ! vaapih264enc rate-control=vbr bitrate={kilobits} keyframe-period={gop} \
                 ! video/x-h264,profile=high",
                convert("NV12")
            ),
            (Self::X264, None) => format!(
                "{} ! x264enc speed-preset=veryfast tune=stillimage pass=quant quantizer=20 \
                 key-int-max={gop} ! video/x-h264,profile=high",
                convert("I420")
            ),
            (Self::X264, Some(kilobits)) => format!(
                "{} ! x264enc speed-preset=faster bitrate={kilobits} key-int-max={gop} \
                 ! video/x-h264,profile=high",
                convert("I420")
            ),
            (Self::OpenH264, _) => {
                let quality = match rate {
                    Rate::Screen => "rate-control=quality bitrate=20000000".to_owned(),
                    Rate::Limit(bits) => format!(
                        "rate-control=bitrate bitrate={bits} max-bitrate={}",
                        bits / 4 * 5
                    ),
                };
                format!(
                    "{} ! openh264enc usage-type=screen {quality} gop-size={gop}",
                    convert("I420")
                )
            }
        }
    }
}

/// Quick: whether GStreamer has what an MP4 needs. Which encoder works is
/// found out later, by [`Engine::find`].
pub fn check() -> Result<(), RecordError> {
    let has_encoder = Engine::ALL.iter().any(|engine| exists(engine.element()));
    if has_encoder && ELEMENTS.iter().all(|element| exists(element)) {
        Ok(())
    } else {
        Err(RecordError::NoGStreamer)
    }
}

/// Pictures a second in a new MP4.
pub fn frame_rate() -> u32 {
    Engine::find().map_or(30, Engine::frame_rate)
}

/// Settings for a GStreamer process that decodes, so that it decodes on the
/// video card that also encodes.
pub fn decode_on_card(command: &mut Command) -> &mut Command {
    match Engine::find() {
        Some(Engine::Nvidia) => {
            command.env("GST_PLUGIN_FEATURE_RANK", "nvh264dec:MAX,nvh265dec:MAX")
        }
        _ => command,
    }
}

/// Whether GStreamer has this element.
pub fn exists(element: &str) -> bool {
    Command::new("gst-inspect-1.0")
        .args(["--exists", element])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

/// Puts raw sound into a finished recording. When that fails, the recording stays
/// as it was.
pub fn add_sound(path: &Path, sound: File) -> Result<(), RecordError> {
    let mut unfinished = OsString::from(".");
    unfinished.push(path.file_name().unwrap_or_default());
    let unfinished = path.with_file_name(unfinished);
    let encoder = crate::sound::encoder()
        .ok_or_else(|| RecordError::AddSound("GStreamer cannot make AAC".into()))?;
    let text = format!(
        "-q filesrc name=picture ! qtdemux ! h264parse ! queue ! mux. \
         fdsrc fd=0 ! rawaudioparse use-sink-caps=false format=pcm pcm-format=s16le \
         sample-rate=48000 num-channels=2 ! audioconvert ! {encoder} bitrate=160000 ! aacparse \
         ! queue ! mux. mp4mux name=mux faststart=true ! filesink"
    );
    let location = |path: &Path| {
        let mut location = OsString::from("location=");
        location.push(path);
        location
    };
    let mut arguments: Vec<_> = text.split_whitespace().map(OsString::from).collect();
    arguments.insert(2, location(path));
    arguments.push(location(&unfinished));
    let output = Command::new("gst-launch-1.0")
        .args(arguments)
        .stdin(sound)
        .stdout(Stdio::null())
        .process_group(0)
        .output()
        .map_err(RecordError::Start)?;
    if !output.status.success() {
        let _ = std::fs::remove_file(unfinished);
        let messages = String::from_utf8_lossy(&output.stderr).into_owned();
        return Err(RecordError::AddSound(reason(&messages)));
    }
    std::fs::rename(unfinished, path).map_err(RecordError::Write)
}

/// The line that tells what went wrong.
fn reason(messages: &str) -> String {
    let error = messages.lines().find(|line| line.starts_with("ERROR"));
    error.unwrap_or("it gave no reason").to_owned()
}

/// How much the picture may take.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rate {
    /// Enough for a sharp screen.
    Screen,
    /// About this many bits a second.
    Limit(u32),
}

pub struct Mp4 {
    process: Child,
    frames: Option<ChildStdin>,
    /// What GStreamer says, for when it fails.
    messages: File,
}

impl Mp4 {
    /// `frame_rate` is how many pictures a second will come.
    pub fn start(
        path: &Path,
        size: Size,
        rate: Rate,
        frame_rate: u32,
    ) -> Result<Self, RecordError> {
        let engine = Engine::find().ok_or(RecordError::NoGStreamer)?;
        let messages = unnamed_file("gstreamer").map_err(RecordError::Start)?;
        let mut process = Command::new("gst-launch-1.0")
            .args(pipeline(
                path,
                size,
                engine.elements(rate, frame_rate),
                frame_rate,
            ))
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            // Not a pipe: if Seized Desktop is killed, GStreamer must be able to go on
            // and complete the file, and writing to a closed pipe would end it.
            .stderr(messages.try_clone().map_err(RecordError::Start)?)
            // Ctrl+C in a terminal is for Seized Desktop only, for the same reason.
            .process_group(0)
            .spawn()
            .map_err(|error| match error.kind() {
                ErrorKind::NotFound => RecordError::NoGStreamer,
                _ => RecordError::Start(error),
            })?;
        Ok(Self {
            frames: process.stdin.take(),
            process,
            messages,
        })
    }

    /// Waits for GStreamer, and tells why it stopped if that was an error.
    fn wait(&mut self) -> Result<(), RecordError> {
        // The end of its input tells GStreamer to complete the file.
        drop(self.frames.take());
        let status = self.process.wait().map_err(RecordError::Write)?;
        if status.success() {
            return Ok(());
        }
        let mut messages = Vec::new();
        // What could be read is worth more than why the rest could not.
        let _ = self
            .messages
            .rewind()
            .and_then(|()| self.messages.read_to_end(&mut messages));
        let messages = String::from_utf8_lossy(&messages);
        Err(RecordError::Encoder(reason(&messages)))
    }
}

impl Encoder for Mp4 {
    fn tick(&mut self, frame: &Arc<Frame>, _: bool) -> Result<(), RecordError> {
        let written = self
            .frames
            .as_mut()
            .map_or(Ok(()), |pipe| pipe.write_all(frame.pixels()));
        match written {
            // GStreamer is gone; its own message says more.
            Err(error) if error.kind() == ErrorKind::BrokenPipe => {
                self.wait()?;
                Err(RecordError::Write(error))
            }
            result => result.map_err(RecordError::Write),
        }
    }

    fn finish(mut self: Box<Self>) -> Result<(), RecordError> {
        self.wait()
    }
}

impl Drop for Mp4 {
    fn drop(&mut self) {
        // Only still running after an error.
        drop(self.frames.take());
        let _ = self.process.wait();
    }
}

fn pipeline(path: &Path, size: Size, encoder: String, frame_rate: u32) -> Vec<OsString> {
    let Size { width, height } = size;
    let frame_bytes = u64::from(width) * u64::from(height) * 4;
    let text = format!(
        "-q fdsrc fd=0 blocksize={frame_bytes} \
         ! rawvideoparse format=rgba width={width} height={height} framerate={frame_rate}/1 \
         ! queue max-size-buffers=8 ! {encoder} \
         ! h264parse ! mp4mux faststart=true ! filesink"
    );
    let mut location = OsString::from("location=");
    location.push(path);
    text.split_whitespace()
        .map(OsString::from)
        .chain([location])
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_path_stays_in_one_piece() {
        let encoder = Engine::OpenH264.elements(Rate::Screen, 30);
        let arguments = pipeline(Path::new("/a b/c.mp4"), Size::new(16, 16), encoder, 30);
        assert_eq!(arguments.last().unwrap(), "location=/a b/c.mp4");
        assert!(arguments.contains(&OsString::from("width=16")));
    }

    #[test]
    fn a_limit_is_given_in_the_unit_each_encoder_wants() {
        let nvidia = Engine::Nvidia.elements(Rate::Limit(2_000_000), 60);
        assert!(nvidia.contains("bitrate=2000 ") && nvidia.contains("gop-size=120"));
        let open = Engine::OpenH264.elements(Rate::Limit(2_000_000), 30);
        assert!(open.contains("bitrate=2000000 "));
        assert!(Engine::Nvidia.frame_rate() > Engine::X264.frame_rate());
    }
}
