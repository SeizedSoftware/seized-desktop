//! One picture after another of the same part of a monitor.

use std::time::{Duration, Instant};

use desktop_core::{Area, Frame};
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use wayland_client::{DispatchError, backend::WaylandError};
use wayland_protocols::ext::{
    image_capture_source::v1::client::ext_image_capture_source_v1::ExtImageCaptureSourceV1,
    image_copy_capture::v1::client::ext_image_copy_capture_manager_v1::Options,
};

use super::{
    Session, Shot,
    state::{Capture, CaptureFrame, CaptureSession, Outcome, State},
};
use crate::CaptureError;

pub struct Stream {
    session: Session,
    source: ExtImageCaptureSourceV1,
    capture: CaptureSession,
    shot: Shot,
    area: Area,
    /// A picture that was asked for and has not come yet.
    pending: Option<CaptureFrame>,
}

impl Stream {
    pub fn start(
        mut session: Session,
        name: &str,
        area: Area,
        has_pointer: bool,
    ) -> Result<Self, CaptureError> {
        let output = session.output(name)?;
        let handle = session.queue.handle();
        let source = session.sources.create_source(&output, &handle, Capture);
        let options = if has_pointer {
            Options::PaintCursors
        } else {
            Options::empty()
        };
        let capture = session
            .captures
            .create_session(&source, options, &handle, Capture);
        session.state.begin();
        let shot = session.prepare()?;
        Ok(Self {
            session,
            source,
            capture,
            shot,
            area,
            pending: None,
        })
    }

    /// Waits for a new picture, but no longer than `until`. The compositor only
    /// sends one when something changed, so `None` means nothing did.
    pub fn next(&mut self, until: Instant) -> Result<Option<Frame>, CaptureError> {
        if self.pending.is_none() {
            self.session.state.outcome = None;
            self.pending = Some(self.session.request(&self.capture, &self.shot));
        }
        if !self
            .session
            .wait_for(until, |state| state.outcome.is_some())?
        {
            return Ok(None);
        }
        if let Some(frame) = self.pending.take() {
            frame.destroy();
        }
        match self.session.state.outcome {
            Some(Outcome::Failed(reason)) => Err(CaptureError::Refused(reason)),
            _ => {
                self.shot.wayland_transform = self.session.state.transform;
                self.shot.part(self.area).map(Some)
            }
        }
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        if let Some(frame) = self.pending.take() {
            frame.destroy();
        }
        self.capture.destroy();
        self.source.destroy();
        self.session.flush();
    }
}

impl Session {
    /// Like `wait_until`, with a deadline. Returns whether it is `done`.
    fn wait_for(
        &mut self,
        until: Instant,
        done: impl Fn(&State) -> bool,
    ) -> Result<bool, CaptureError> {
        loop {
            self.queue.dispatch_pending(&mut self.state)?;
            if done(&self.state) {
                return Ok(true);
            }
            if self.state.stopped {
                return Err(CaptureError::Refused("it stopped the capture"));
            }
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Ok(false);
            }
            self.queue.flush().map_err(lost)?;
            // `None` when events came in meanwhile, which the next round handles.
            if let Some(reading) = self.queue.prepare_read() {
                let ready = {
                    let socket = reading.connection_fd();
                    let mut sockets = [PollFd::new(&socket, PollFlags::IN)];
                    poll(&mut sockets, Some(&timeout(left)))
                };
                // An interrupted wait is just a short one.
                if ready.is_ok_and(|count| count > 0) {
                    reading.read().map_err(lost)?;
                }
            }
        }
    }
}

fn lost(error: WaylandError) -> CaptureError {
    DispatchError::Backend(error).into()
}

fn timeout(left: Duration) -> Timespec {
    Timespec {
        tv_sec: left.as_secs().cast_signed(),
        tv_nsec: left.subsec_nanos().into(),
    }
}
