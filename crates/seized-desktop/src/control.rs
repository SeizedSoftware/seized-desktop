//! Lets one Seized Desktop tell another to do something. With this, one hotkey starts
//! and stops a recording.

use std::{
    io,
    os::unix::net::{UnixListener, UnixStream},
    path::PathBuf,
};

use crate::error::Error;

/// Tells it to the Seized Desktop that listens under this name. Returns whether there
/// was one.
pub fn send(name: &str) -> bool {
    // Connecting is the whole message.
    UnixStream::connect(path(name)).is_ok()
}

/// Waits for [`send`] while this is alive.
pub struct Listener(PathBuf);

impl Listener {
    /// Only for who is sure to be the only one with this name.
    pub fn start(name: &str, heard: impl Fn() + Send + 'static) -> Result<Self, Error> {
        let path = path(name);
        // What a crash left behind.
        match std::fs::remove_file(&path) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => {
                return Err(Error::Control(error));
            }
            _ => {}
        }
        let listener = UnixListener::bind(&path).map_err(Error::Control)?;
        std::thread::spawn(move || {
            while listener.accept().is_ok() {
                heard();
            }
        });
        Ok(Self(path))
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        // Left behind, it is cleaned up the next time.
        let _ = std::fs::remove_file(&self.0);
    }
}

fn path(name: &str) -> PathBuf {
    crate::single::runtime_folder()
        .join(name)
        .with_extension("sock")
}
