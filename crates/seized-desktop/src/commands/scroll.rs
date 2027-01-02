use std::{
    sync::{Arc, Mutex, PoisonError},
    thread,
    time::{Duration, Instant},
};

use desktop_capture::{CaptureError, Capturer};
use desktop_core::{Area, Frame, desktop::Monitor};
use desktop_record::Control;
use desktop_ui::{
    recording::{self, Remote},
    region::{self, Purpose, Selection},
};

use super::{delivery::Delivery, shot};
use crate::{
    cli::RegionArgs,
    control as signal,
    error::Error,
    single::Lock,
    stitch::{HIGHEST, Step, Stitcher},
};

/// Names the socket that ends it.
const SCROLLING: &str = "seized-desktop-scroll";

/// Follows a region while the user scrolls, and makes one tall picture of it.
/// Running it again ends that, as the button does.
pub fn run(args: RegionArgs, overlay: Option<Lock>) -> Result<(), Error> {
    if signal::send(SCROLLING, "stop") {
        return Ok(());
    }
    let delivery = Delivery::plan(args.destination)?;
    let frozen = Capturer::connect()?.freeze()?;
    let monitors = frozen.monitors();
    let Some(Selection { monitor, area, .. }) = region::select(&monitors, Purpose::Scroll, None)?
    else {
        return Ok(());
    };
    drop(frozen);
    let Some(monitor) = monitors.get(monitor) else {
        return Ok(());
    };
    let frame = follow(monitor, area)?;
    shot::finish(frame, monitor, None, delivery, !args.no_edit, overlay)
}

fn follow(monitor: &Monitor, area: Area) -> Result<Frame, Error> {
    let control = Control::default();
    let _listener = signal::Listener::start(SCROLLING, {
        let control = control.clone();
        move |_, _| control.stop()
    })?;
    let status = Arc::new(Mutex::new("scroll down".to_owned()));
    let mut stream = Capturer::connect()?.stream(&monitor.name, area, false)?;
    let joiner = {
        let (control, status) = (control.clone(), Arc::clone(&status));
        thread::spawn(move || {
            let tell = |message: String| {
                *status.lock().unwrap_or_else(PoisonError::into_inner) = message;
            };
            let result = join(
                || stream.next(Instant::now() + Duration::from_millis(100)),
                &control,
                tell,
            );
            // Also after an error: the window must not stay.
            control.stop();
            result
        })
    };
    let remote = Follower {
        control: control.clone(),
        status,
    };
    let shown = recording::show(monitor, area, "Done", Duration::ZERO, remote);
    control.stop();
    let stitcher = match joiner.join() {
        Ok(result) => result?.ok_or(Error::NothingToJoin)?,
        Err(panic) => std::panic::resume_unwind(panic),
    };
    shown?;
    Ok(stitcher.finish()?)
}

struct Follower {
    control: Control,
    status: Arc<Mutex<String>>,
}

impl Remote for Follower {
    fn note(&self) -> String {
        self.status
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn is_done(&self) -> bool {
        self.control.is_stopped()
    }
}

fn join(
    mut next: impl FnMut() -> Result<Option<Frame>, CaptureError>,
    control: &Control,
    tell: impl Fn(String),
) -> Result<Option<Stitcher>, CaptureError> {
    let mut stitcher: Option<Stitcher> = None;
    while !control.is_stopped() {
        let Some(frame) = next()? else { continue };
        let Some(stitcher) = &mut stitcher else {
            stitcher = Some(Stitcher::new(&frame));
            continue;
        };
        match stitcher.add(&frame) {
            Step::Joined => tell(format!("{} px", stitcher.height())),
            Step::Lost => tell("scroll back a bit".to_owned()),
            Step::Full => {
                tell(format!("{HIGHEST} px is the most"));
                break;
            }
        }
    }
    Ok(stitcher)
}
