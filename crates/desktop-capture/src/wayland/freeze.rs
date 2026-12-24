//! Covers each monitor with the picture that was just taken of it.
//!
//! The compositor gets the very buffer it copied the screen into, so there is
//! nothing to convert, upload or start: the freeze follows the capture within a
//! frame or two. Starting a window toolkit takes several times longer.

use desktop_core::{Rect, desktop::Monitor};
use smithay_client_toolkit::reexports::protocols_wlr::layer_shell::v1::client::{
    zwlr_layer_shell_v1::{Layer, ZwlrLayerShellV1},
    zwlr_layer_surface_v1::{Anchor, ZwlrLayerSurfaceV1},
};
use wayland_client::{
    Proxy, QueueHandle,
    globals::GlobalList,
    protocol::{wl_compositor::WlCompositor, wl_output::WlOutput, wl_surface::WlSurface},
};
use wayland_protocols::wp::viewporter::client::{
    wp_viewport::WpViewport, wp_viewporter::WpViewporter,
};

use super::{
    Shot,
    state::{Capture, State},
    unsupported,
};
use crate::CaptureError;

/// What it takes to put a picture on a monitor.
pub struct Display {
    compositor: WlCompositor,
    layers: ZwlrLayerShellV1,
    viewporter: WpViewporter,
}

impl Display {
    pub fn bind(globals: &GlobalList, handle: &QueueHandle<State>) -> Result<Self, CaptureError> {
        Ok(Self {
            compositor: globals
                .bind(handle, 4..=6, Capture)
                .map_err(unsupported(WlCompositor::interface().name))?,
            layers: globals
                .bind(handle, 1..=4, Capture)
                .map_err(unsupported(ZwlrLayerShellV1::interface().name))?,
            viewporter: globals
                .bind(handle, 1..=1, Capture)
                .map_err(unsupported(WpViewporter::interface().name))?,
        })
    }

    /// Asks for a place over everything on `output`. The compositor answers
    /// with a configure event, and only then may a picture be shown.
    pub fn cover(&self, output: &WlOutput, handle: &QueueHandle<State>) -> Cover {
        let surface = self.compositor.create_surface(handle, Capture);
        let viewport = self.viewporter.get_viewport(&surface, handle, Capture);
        let layer = self.layers.get_layer_surface(
            &surface,
            Some(output),
            Layer::Overlay,
            "seized-desktop-freeze".to_owned(),
            handle,
            Capture,
        );
        layer.set_anchor(Anchor::all());
        // Cover panels and docks instead of making room for them.
        layer.set_exclusive_zone(-1);
        surface.commit();
        Cover {
            surface,
            viewport,
            layer,
        }
    }
}

/// A picture over a monitor. It goes away when this is dropped and the
/// connection is flushed.
pub struct Cover {
    surface: WlSurface,
    viewport: WpViewport,
    layer: ZwlrLayerSurfaceV1,
}

impl Cover {
    pub fn show(&self, shot: &Shot, monitor: &Monitor) {
        let Rect { width, height, .. } = monitor.area;
        self.surface.attach(Some(&shot.buffer), 0, 0);
        self.surface.set_buffer_transform(shot.wayland_transform);
        self.viewport
            .set_destination(width.cast_signed(), height.cast_signed());
        self.surface.damage_buffer(0, 0, i32::MAX, i32::MAX);
        self.surface.commit();
    }
}

impl Drop for Cover {
    fn drop(&mut self) {
        self.viewport.destroy();
        self.layer.destroy();
        self.surface.destroy();
    }
}
