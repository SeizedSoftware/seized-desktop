use std::{path::Path, thread, time::Duration};

use desktop_capture::Capturer;
use desktop_core::{Area, Config, Sound, desktop::Monitor};
use desktop_record::{Control, Format, RecordError};
use desktop_ui::{
    recording,
    region::{self, Next, Purpose, Recorder, Selection},
};

use crate::{
    cli::RecordArgs,
    control as signal,
    error::Error,
    output::{clipboard, file},
    single::Lock,
};

/// Names the socket that stops a recording.
const RECORDING: &str = "seized-desktop-record";
/// Names the socket that pauses it, or goes on.
const PAUSE: &str = "seized-desktop-record-pause";

/// Lets the user select a region and records it, or stops the recording that is
/// already running. `overlay` is let go once the recording starts, so the menu
/// can be opened meanwhile.
pub fn run(args: RecordArgs, overlay: Option<Lock>) -> Result<(), Error> {
    if args.pause {
        return if signal::send(PAUSE, "pause") {
            Ok(())
        } else {
            Err(Error::NotRecording)
        };
    }
    if signal::send(RECORDING, "stop") {
        return Ok(());
    }
    // Trying the encoders takes most of a second, which goes by while the user
    // selects a region.
    thread::spawn(desktop_record::Engine::find);
    let settings = Config::load()?.recording;
    let purpose = Purpose::Record(Recorder {
        mp4: desktop_record::check(Format::Mp4).is_ok(),
        sound: desktop_record::can_record_sound().then_some(settings.sound),
        countdown: settings.countdown,
    });

    let mut frozen = Capturer::connect()?.freeze()?;
    let monitors = frozen.monitors();
    let Some(Selection {
        monitor,
        area,
        next,
        purpose,
    }) = region::select(&monitors, purpose, None)?
    else {
        return Ok(());
    };
    let size = frozen.frame(monitor)?.size();
    drop(frozen);
    drop(overlay);

    let format = match next {
        Next::Gif => Format::Gif,
        _ => Format::Mp4,
    };
    let sound = match purpose {
        Purpose::Record(Recorder {
            sound: Some(sound), ..
        }) if format == Format::Mp4 => sound,
        _ => Sound::NONE,
    };
    let countdown = match purpose {
        Purpose::Record(recorder) => Duration::from_secs(recorder.countdown.into()),
        _ => Duration::ZERO,
    };
    let path = match args.file {
        Some(path) => path,
        None => {
            let directory = settings.resolved_directory().ok_or(Error::NoDirectory)?;
            file::unused_path(&directory, "Recording", format.extension())
        }
    };
    file::make_directory(&path)?;

    let Some(monitor) = monitors.get(monitor) else {
        return Ok(());
    };
    let area = desktop_record::fit(area, size);
    record(monitor, area, (format, sound), countdown, &path)?;
    // Stopped during the countdown.
    if !path.exists() {
        return Ok(());
    }
    println!("{}", path.display());
    if !args.no_copy {
        clipboard::copy_file(&path)?;
    }
    Ok(())
}

fn record(
    monitor: &Monitor,
    area: Area,
    (format, sound): (Format, Sound),
    countdown: Duration,
    path: &Path,
) -> Result<(), Error> {
    let control = if countdown.is_zero() {
        Control::default()
    } else {
        Control::paused()
    };
    let _listener = signal::Listener::start(RECORDING, {
        let control = control.clone();
        move |_, _| control.stop()
    })?;
    let _pauser = signal::Listener::start(PAUSE, {
        let control = control.clone();
        move |_, _| control.pause(!control.is_paused())
    })?;
    // Unlike in a screenshot, the pointer is part of the story.
    let mut stream = Capturer::connect()?.stream(&monitor.name, area, true)?;

    let recorder = {
        let (control, path) = (control.clone(), path.to_path_buf());
        let size = desktop_core::Size::new(area.width, area.height);
        thread::spawn(move || -> Result<(), RecordError> {
            let result = desktop_record::record(format, size, &path, sound, &control, |until| {
                stream.next(until)
            });
            // Also after an error: the window must not stay.
            control.stop();
            result
        })
    };
    let remote = Remote {
        control: control.clone(),
        note: note(format, sound),
    };
    let shown = recording::show(monitor, area, "Stop", countdown, remote);
    control.stop();
    match recorder.join() {
        Ok(result) => result?,
        Err(panic) => std::panic::resume_unwind(panic),
    }
    Ok(shown?)
}

struct Remote {
    control: Control,
    note: String,
}

/// What the recording bar says beside the time: what is heard, and for an
/// MP4 how smooth it is and what encodes it.
fn note(format: Format, sound: Sound) -> String {
    let heard = match (sound.microphone, sound.computer) {
        (true, true) => "mic + sound",
        (true, false) => "mic",
        (false, true) => "sound",
        (false, false) => "silent",
    };
    match (format, desktop_record::Engine::find()) {
        (Format::Mp4, Some(engine)) if engine.is_video_card() => {
            format!("{heard} · {} fps · GPU", engine.frame_rate())
        }
        (Format::Mp4, Some(engine)) => format!("{heard} · {} fps", engine.frame_rate()),
        _ => heard.to_owned(),
    }
}

impl recording::Remote for Remote {
    fn note(&self) -> String {
        self.note.clone()
    }

    fn is_done(&self) -> bool {
        self.control.is_stopped()
    }

    fn is_paused(&self) -> Option<bool> {
        Some(self.control.is_paused())
    }

    fn pause(&self, pause: bool) {
        self.control.pause(pause);
    }
}
