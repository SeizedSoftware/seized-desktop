//! Collects the compositor's answers while a capture runs.

use desktop_core::{Size, Transform};
use smithay_client_toolkit::{
    delegate_dispatch2, delegate_registry,
    dispatch2::Dispatch2,
    foreign_toplevel_list::{ForeignToplevelList, ForeignToplevelListHandler},
    output::{OutputHandler, OutputState},
    reexports::protocols_wlr::layer_shell::v1::client::{
        zwlr_layer_shell_v1::ZwlrLayerShellV1,
        zwlr_layer_surface_v1::{Event as LayerEvent, ZwlrLayerSurfaceV1},
    },
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    shm::{Shm, ShmHandler},
};
use wayland_client::{
    Connection, Proxy, QueueHandle, WEnum,
    protocol::{
        wl_buffer::WlBuffer,
        wl_compositor::WlCompositor,
        wl_output::{self, WlOutput},
        wl_shm,
        wl_surface::WlSurface,
    },
};
use wayland_protocols::ext::foreign_toplevel_list::v1::client::ext_foreign_toplevel_handle_v1::ExtForeignToplevelHandleV1 as WindowHandle;
use wayland_protocols::ext::{
    image_capture_source::v1::client::{
        ext_foreign_toplevel_image_capture_source_manager_v1::ExtForeignToplevelImageCaptureSourceManagerV1,
        ext_image_capture_source_v1::ExtImageCaptureSourceV1,
        ext_output_image_capture_source_manager_v1::ExtOutputImageCaptureSourceManagerV1,
    },
    image_copy_capture::v1::client::{
        ext_image_copy_capture_frame_v1::{
            Event as FrameEvent, ExtImageCopyCaptureFrameV1, FailureReason,
        },
        ext_image_copy_capture_manager_v1::ExtImageCopyCaptureManagerV1,
        ext_image_copy_capture_session_v1::Event as SessionEvent,
    },
};
use wayland_protocols::wp::viewporter::client::{
    wp_viewport::WpViewport, wp_viewporter::WpViewporter,
};

pub use wayland_protocols::ext::image_copy_capture::v1::client::ext_image_copy_capture_session_v1::ExtImageCopyCaptureSessionV1 as CaptureSession;

pub use wayland_protocols::ext::image_copy_capture::v1::client::ext_image_copy_capture_frame_v1::ExtImageCopyCaptureFrameV1 as CaptureFrame;

/// Marks the Wayland objects that belong to a capture.
pub struct Capture;

#[derive(Debug, Clone, Copy)]
pub enum Outcome {
    Ready,
    Failed(&'static str),
}

pub struct State {
    registry: RegistryState,
    pub outputs: OutputState,
    /// The open windows, when the compositor lists them.
    pub windows: ForeignToplevelList,
    pub shm: Shm,
    pub size: Size,
    pub formats: Vec<wl_shm::Format>,
    pub constraints_known: bool,
    /// How the compositor turned the picture.
    pub transform: wl_output::Transform,
    pub outcome: Option<Outcome>,
    pub stopped: bool,
    /// How many covers may show their picture.
    pub covers_ready: usize,
}

impl State {
    pub fn new(
        registry: RegistryState,
        outputs: OutputState,
        windows: ForeignToplevelList,
        shm: Shm,
    ) -> Self {
        Self {
            registry,
            outputs,
            windows,
            shm,
            size: Size::new(0, 0),
            formats: Vec::new(),
            constraints_known: false,
            transform: wl_output::Transform::Normal,
            outcome: None,
            stopped: false,
            covers_ready: 0,
        }
    }

    /// Forgets the previous capture.
    pub fn begin(&mut self) {
        self.size = Size::new(0, 0);
        self.formats.clear();
        self.constraints_known = false;
        self.transform = wl_output::Transform::Normal;
        self.outcome = None;
        self.stopped = false;
    }
}

impl Dispatch2<CaptureSession, State> for Capture {
    fn event(
        &self,
        state: &mut State,
        _: &CaptureSession,
        event: SessionEvent,
        _: &Connection,
        _: &QueueHandle<State>,
    ) {
        match event {
            SessionEvent::BufferSize { width, height } => state.size = Size::new(width, height),
            SessionEvent::ShmFormat {
                format: WEnum::Value(format),
            } => state.formats.push(format),
            SessionEvent::Done => state.constraints_known = true,
            SessionEvent::Stopped => state.stopped = true,
            // Formats this version does not know, and GPU buffers.
            _ => {}
        }
    }
}

impl Dispatch2<ExtImageCopyCaptureFrameV1, State> for Capture {
    fn event(
        &self,
        state: &mut State,
        _: &ExtImageCopyCaptureFrameV1,
        event: FrameEvent,
        _: &Connection,
        _: &QueueHandle<State>,
    ) {
        match event {
            FrameEvent::Transform {
                transform: WEnum::Value(transform),
            } => state.transform = transform,
            FrameEvent::Ready => state.outcome = Some(Outcome::Ready),
            FrameEvent::Failed { reason } => {
                state.outcome = Some(Outcome::Failed(match reason {
                    WEnum::Value(FailureReason::BufferConstraints) => {
                        "the monitor changed during the capture"
                    }
                    WEnum::Value(FailureReason::Stopped) => "it stopped the capture",
                    _ => "it gave no reason",
                }));
            }
            // Damage and timing matter for recording, not for a still.
            _ => {}
        }
    }
}

impl Dispatch2<ZwlrLayerSurfaceV1, State> for Capture {
    fn event(
        &self,
        state: &mut State,
        cover: &ZwlrLayerSurfaceV1,
        event: LayerEvent,
        _: &Connection,
        _: &QueueHandle<State>,
    ) {
        match event {
            LayerEvent::Configure { serial, .. } => {
                cover.ack_configure(serial);
                state.covers_ready += 1;
            }
            // The monitor was unplugged.
            LayerEvent::Closed => state.stopped = true,
            _ => {}
        }
    }
}

pub fn from_wayland(transform: wl_output::Transform) -> Transform {
    match transform {
        wl_output::Transform::_90 => Transform::Rotated90,
        wl_output::Transform::_180 => Transform::Rotated180,
        wl_output::Transform::_270 => Transform::Rotated270,
        wl_output::Transform::Flipped => Transform::Flipped,
        wl_output::Transform::Flipped90 => Transform::Flipped90,
        wl_output::Transform::Flipped180 => Transform::Flipped180,
        wl_output::Transform::Flipped270 => Transform::Flipped270,
        _ => Transform::Normal,
    }
}

/// Objects whose events Seized Desktop has no use for.
macro_rules! ignore_events {
    ($($object:ty),+ $(,)?) => {$(
        impl Dispatch2<$object, State> for Capture {
            fn event(
                &self,
                _: &mut State,
                _: &$object,
                _: <$object as Proxy>::Event,
                _: &Connection,
                _: &QueueHandle<State>,
            ) {
            }
        }
    )+};
}

ignore_events!(
    ExtImageCaptureSourceV1,
    ExtOutputImageCaptureSourceManagerV1,
    ExtForeignToplevelImageCaptureSourceManagerV1,
    ExtImageCopyCaptureManagerV1,
    // Released buffers: every capture uses a fresh one.
    WlBuffer,
    WlCompositor,
    WlSurface,
    ZwlrLayerShellV1,
    WpViewporter,
    WpViewport,
);

impl OutputHandler for State {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }

    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlOutput) {}
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlOutput) {}
}

impl ForeignToplevelListHandler for State {
    fn foreign_toplevel_list_state(&mut self) -> &mut ForeignToplevelList {
        &mut self.windows
    }

    // The list keeps itself up to date; nothing else needs to know.
    fn new_toplevel(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WindowHandle) {}
    fn update_toplevel(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WindowHandle) {}
    fn toplevel_closed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WindowHandle) {}
}

impl ShmHandler for State {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

impl ProvidesRegistryState for State {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }

    registry_handlers![OutputState];
}

delegate_registry!(State);
delegate_dispatch2!(State);
