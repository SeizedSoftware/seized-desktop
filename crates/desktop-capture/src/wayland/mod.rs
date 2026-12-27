//! Capture through `ext-image-copy-capture-v1`.

mod freeze;
mod pixels;
pub mod pointer;
mod state;
mod stream;

use desktop_core::{Area, Frame, FrameError, Rect, Size, desktop::Monitor};
use smithay_client_toolkit::{
    foreign_toplevel_list::ForeignToplevelList,
    output::{OutputInfo, OutputState},
    registry::RegistryState,
    shm::{Shm, raw::RawPool},
};
use wayland_client::{
    Connection, EventQueue, Proxy,
    globals::{BindError, GlobalList, registry_queue_init},
    protocol::{wl_buffer::WlBuffer, wl_output, wl_output::WlOutput},
};
use wayland_protocols::ext::{
    image_capture_source::v1::client::ext_foreign_toplevel_image_capture_source_manager_v1::ExtForeignToplevelImageCaptureSourceManagerV1 as WindowSources,
    image_capture_source::v1::client::ext_image_capture_source_v1::ExtImageCaptureSourceV1,
    image_capture_source::v1::client::ext_output_image_capture_source_manager_v1::ExtOutputImageCaptureSourceManagerV1 as SourceManager,
    image_copy_capture::v1::client::ext_image_copy_capture_manager_v1::{
        ExtImageCopyCaptureManagerV1 as CaptureManager, Options,
    },
};

use self::{
    freeze::{Cover, Display},
    pixels::PixelFormat,
    state::{Capture, CaptureFrame, Outcome, State},
};
use crate::CaptureError;

pub use self::stream::Stream;

pub struct Session {
    queue: EventQueue<State>,
    state: State,
    sources: SourceManager,
    /// Pictures of single windows, when the compositor offers them.
    window_sources: Option<WindowSources>,
    captures: CaptureManager,
    globals: GlobalList,
}

/// An open window, as the compositor describes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Window {
    /// Stays the same while the window is open.
    pub id: String,
    pub title: String,
    /// Which program it belongs to, such as `firefox`.
    pub app: String,
}

impl Session {
    pub fn connect() -> Result<Self, CaptureError> {
        let connection = Connection::connect_to_env()?;
        let (globals, mut queue) = registry_queue_init(&connection)?;
        let handle = queue.handle();

        let sources = globals
            .bind(&handle, 1..=1, Capture)
            .map_err(unsupported(SourceManager::interface().name))?;
        let captures = globals
            .bind(&handle, 1..=1, Capture)
            .map_err(unsupported(CaptureManager::interface().name))?;
        let window_sources = globals.bind(&handle, 1..=1, Capture).ok();
        let shm = Shm::bind(&globals, &handle).map_err(unsupported("wl_shm"))?;
        let mut state = State::new(
            RegistryState::new(&globals),
            OutputState::new(&globals, &handle),
            ForeignToplevelList::new(&globals, &handle),
            shm,
        );
        // The monitors describe themselves in reply to being bound.
        queue.roundtrip(&mut state)?;

        Ok(Self {
            queue,
            state,
            sources,
            window_sources,
            captures,
            globals,
        })
    }

    /// The open windows, in the order the compositor lists them.
    pub fn windows(&mut self) -> Result<Vec<Window>, CaptureError> {
        // The windows describe themselves after the list is bound.
        self.queue.roundtrip(&mut self.state)?;
        let list = &self.state.windows;
        Ok(list
            .toplevels()
            .iter()
            .filter_map(|handle| list.info(handle))
            .map(|info| Window {
                id: info.identifier,
                title: info.title,
                app: info.app_id,
            })
            .collect())
    }

    /// Takes one window, at its full resolution, also when it is covered.
    pub fn capture_window(&mut self, id: &str) -> Result<Frame, CaptureError> {
        let sources = self.window_sources.clone().ok_or(CaptureError::NoWindows)?;
        let list = &self.state.windows;
        let handle = list
            .toplevels()
            .iter()
            .find(|handle| list.info(handle).is_some_and(|info| info.identifier == id))
            .cloned()
            .ok_or(CaptureError::WindowGone)?;
        let source = sources.create_source(&handle, &self.queue.handle(), Capture);
        self.shoot_source(source)?.into_frame()
    }

    pub fn monitors(&self) -> Vec<Monitor> {
        let mut monitors: Vec<_> = self
            .outputs()
            .filter_map(|(_, info)| describe(&info))
            .collect();
        monitors.sort_by_key(|monitor| (monitor.area.x, monitor.area.y));
        monitors
    }

    pub fn capture(&mut self, name: &str) -> Result<Frame, CaptureError> {
        let output = self.output(name)?;
        self.shoot(&output)?.into_frame()
    }

    fn output(&self, name: &str) -> Result<WlOutput, CaptureError> {
        self.outputs()
            .find(|(_, info)| info.name.as_deref() == Some(name))
            .map(|(output, _)| output)
            .ok_or_else(|| CaptureError::UnknownMonitor {
                name: name.to_owned(),
                available: self.monitors().into_iter().map(|m| m.name).collect(),
            })
    }

    /// Takes every monitor and shows the pictures in place, from left to right.
    pub fn freeze(&mut self) -> Result<Vec<Still>, CaptureError> {
        let handle = self.queue.handle();
        let display = Display::bind(&self.globals, &handle)?;
        let mut outputs: Vec<_> = self
            .outputs()
            .filter_map(|(output, info)| Some((output, describe(&info)?)))
            .collect();
        outputs.sort_by_key(|(_, monitor)| (monitor.area.x, monitor.area.y));

        // First every picture, then every cover, or a cover could end up in
        // the picture of a mirrored monitor.
        let mut stills = Vec::with_capacity(outputs.len());
        for (output, monitor) in outputs {
            let shot = self.shoot(&output)?;
            stills.push((output, monitor, shot));
        }
        self.state.covers_ready = 0;
        let stills: Vec<_> = stills
            .into_iter()
            .map(|(output, monitor, shot)| Still {
                cover: display.cover(&output, &handle),
                monitor,
                shot,
            })
            .collect();
        let count = stills.len();
        self.wait_until(|state| state.covers_ready >= count)?;
        for still in &stills {
            still.cover.show(&still.shot, &still.monitor);
        }
        self.flush();
        Ok(stills)
    }

    /// Sends what is still waiting, such as covers that were dropped.
    pub fn flush(&self) {
        // When the connection is gone, so is everything that was on screen.
        let _ = self.queue.flush();
    }

    fn shoot(&mut self, output: &WlOutput) -> Result<Shot, CaptureError> {
        let source = self
            .sources
            .create_source(output, &self.queue.handle(), Capture);
        self.shoot_source(source)
    }

    fn shoot_source(&mut self, source: ExtImageCaptureSourceV1) -> Result<Shot, CaptureError> {
        let handle = self.queue.handle();
        let session = self
            .captures
            .create_session(&source, Options::empty(), &handle, Capture);

        let result = self.copy(&session);

        session.destroy();
        source.destroy();
        result
    }

    /// Makes a buffer that fits what the capture session offers.
    fn prepare(&mut self) -> Result<Shot, CaptureError> {
        self.wait_until(|state| state.constraints_known)?;
        let size = self.state.size;
        let format =
            PixelFormat::choose(&self.state.formats).ok_or(CaptureError::NoUsableFormat)?;

        let stride = size.width as usize * PixelFormat::BYTES;
        let mut pool = RawPool::new(stride * size.height as usize, &self.state.shm)?;
        let handle = self.queue.handle();
        let buffer = pool.create_buffer(
            0,
            size.width.cast_signed(),
            size.height.cast_signed(),
            stride as i32,
            format.wayland(),
            Capture,
            &handle,
        );
        Ok(Shot {
            pool,
            buffer,
            size,
            format,
            wayland_transform: wl_output::Transform::Normal,
        })
    }

    /// Asks for a picture in `shot`. The answer ends up in the state.
    fn request(&self, session: &state::CaptureSession, shot: &Shot) -> CaptureFrame {
        let frame = session.create_frame(&self.queue.handle(), Capture);
        frame.attach_buffer(&shot.buffer);
        let Size { width, height } = shot.size;
        frame.damage_buffer(0, 0, width.cast_signed(), height.cast_signed());
        frame.capture();
        frame
    }

    fn copy(&mut self, session: &state::CaptureSession) -> Result<Shot, CaptureError> {
        self.state.begin();
        let mut shot = self.prepare()?;
        let frame = self.request(session, &shot);
        let waited = self.wait_until(|state| state.outcome.is_some());
        frame.destroy();
        waited?;

        match self.state.outcome {
            Some(Outcome::Ready) => {
                shot.wayland_transform = self.state.transform;
                Ok(shot)
            }
            Some(Outcome::Failed(reason)) => Err(CaptureError::Refused(reason)),
            None => Err(CaptureError::Refused("it gave no answer")),
        }
    }

    /// Handles events until `done`, or until the compositor ends the capture.
    fn wait_until(&mut self, done: impl Fn(&State) -> bool) -> Result<(), CaptureError> {
        while !done(&self.state) {
            if self.state.stopped {
                return Err(CaptureError::Refused("it stopped the capture"));
            }
            self.queue.blocking_dispatch(&mut self.state)?;
        }
        Ok(())
    }

    fn outputs(&self) -> impl Iterator<Item = (WlOutput, OutputInfo)> {
        let outputs = &self.state.outputs;
        outputs
            .outputs()
            .filter_map(|output| Some((output.clone(), outputs.info(&output)?)))
    }
}

/// A picture as the compositor delivered it.
pub struct Shot {
    pool: RawPool,
    buffer: WlBuffer,
    size: Size,
    format: PixelFormat,
    wayland_transform: wl_output::Transform,
}

impl Shot {
    fn into_frame(mut self) -> Result<Frame, CaptureError> {
        self.frame()
    }

    /// One part of the picture. `area` is as the user sees the monitor.
    fn part(&mut self, area: Area) -> Result<Frame, CaptureError> {
        if self.wayland_transform != wl_output::Transform::Normal {
            return Ok(self.frame()?.crop(area)?);
        }
        // Convert only what is needed: this runs for every frame of a video.
        let stride = self.size.width as usize * PixelFormat::BYTES;
        let left = area.x as usize * PixelFormat::BYTES;
        let right = left + area.width as usize * PixelFormat::BYTES;
        let mut rgba = Vec::with_capacity((right - left) * area.height as usize);
        for row in self
            .pool
            .mmap()
            .chunks_exact(stride)
            .skip(area.y as usize)
            .take(area.height as usize)
        {
            let row = row.get(left..right).ok_or(FrameError::Empty)?;
            rgba.extend(self.format.to_rgba(row));
        }
        Ok(Frame::from_rgba(Size::new(area.width, area.height), rgba)?)
    }

    fn frame(&mut self) -> Result<Frame, CaptureError> {
        let rgba = self.format.to_rgba(self.pool.mmap());
        let transform = state::from_wayland(self.wayland_transform);
        Ok(Frame::from_rgba(self.size, rgba)?.upright(transform)?)
    }
}

impl Drop for Shot {
    fn drop(&mut self) {
        self.buffer.destroy();
    }
}

/// A monitor that shows a picture of itself.
pub struct Still {
    // Dropped before the picture it shows.
    cover: Cover,
    pub monitor: Monitor,
    shot: Shot,
}

impl Still {
    pub fn frame(&mut self) -> Result<Frame, CaptureError> {
        self.shot.frame()
    }
}

fn unsupported(protocol: &'static str) -> impl FnOnce(BindError) -> CaptureError {
    move |source| CaptureError::Unsupported { protocol, source }
}

/// `None` while the compositor has not fully described the monitor.
fn describe(info: &OutputInfo) -> Option<Monitor> {
    let (x, y) = info.logical_position?;
    let (width, height) = info.logical_size?;
    let mode = info.modes.iter().find(|mode| mode.current)?;
    let (mut across, mut down) = mode.dimensions;
    // Modes describe the panel itself, so a turned monitor swaps its sides.
    if matches!(
        info.transform,
        wl_output::Transform::_90
            | wl_output::Transform::_270
            | wl_output::Transform::Flipped90
            | wl_output::Transform::Flipped270
    ) {
        std::mem::swap(&mut across, &mut down);
    }
    Some(Monitor {
        name: info.name.clone()?,
        area: Rect::new(x, y, width.try_into().ok()?, height.try_into().ok()?),
        resolution: Size::new(across.try_into().ok()?, down.try_into().ok()?),
    })
}
