//! What the shell needs from the system. Everything is reported as the plain
//! types of `desktop_core::desk`; nothing here draws.

mod bus;
pub mod cosmic;
pub mod desk;
pub mod login;
pub mod network;
pub mod notices;
pub mod power;
mod protocol;
pub mod sound;
pub mod tray;

#[derive(Debug, thiserror::Error)]
pub enum ShellError {
    #[error("there is no Wayland desktop here")]
    Connect(#[from] wayland_client::ConnectError),
    #[error("the desktop did not say what it can do")]
    Globals(#[from] wayland_client::globals::GlobalError),
    #[error("the connection to the desktop broke")]
    Dispatch(#[from] wayland_client::DispatchError),
    #[error("the session bus did not work")]
    Bus(#[from] zbus::Error),
    #[error("the session bus refused")]
    Refused(#[from] zbus::fdo::Error),
}
