use desktop_core::FrameError;
use smithay_client_toolkit::shm::CreatePoolError;
use wayland_client::{
    ConnectError, DispatchError,
    globals::{BindError, GlobalError},
};

#[derive(Debug, thiserror::Error)]
pub enum CaptureError {
    #[error("could not connect to Wayland; Seized Desktop needs a running Wayland session")]
    Connect(#[from] ConnectError),
    #[error("could not read what the compositor supports")]
    Globals(#[from] GlobalError),
    #[error(
        "this compositor does not support {protocol}, which Seized Desktop needs to take screenshots"
    )]
    Unsupported {
        protocol: &'static str,
        source: BindError,
    },
    #[error("lost the connection to the compositor")]
    Dispatch(#[from] DispatchError),
    #[error("could not allocate memory to share with the compositor")]
    Memory(#[from] CreatePoolError),
    #[error("no monitor is connected")]
    NoMonitors,
    #[error("there is no monitor called {name:?}; connected: {}", .available.join(", "))]
    UnknownMonitor {
        name: String,
        available: Vec<String>,
    },
    #[error("this desktop does not let programs take a picture of one window")]
    NoWindows,
    #[error("the window was closed")]
    WindowGone,
    #[error("the compositor offers no pixel format Seized Desktop can read")]
    NoUsableFormat,
    #[error("the compositor refused to capture the screen: {0}")]
    Refused(&'static str),
    #[error(transparent)]
    Frame(#[from] FrameError),
}
