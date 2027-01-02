//! Lets one Seized Desktop tell another to do something. With this, one hotkey starts
//! and stops a recording.

use std::{
    io::{self, BufRead, BufReader, Read, Write},
    os::unix::net::{UnixListener, UnixStream},
    path::PathBuf,
    time::Duration,
};

use crate::error::Error;

/// Longer messages are not ours.
const LONGEST: u64 = 256;
/// Whoever connects says its line at once.
const PATIENCE: Duration = Duration::from_millis(200);

/// Tells it to the Seized Desktop that listens under this name. Returns whether there
/// was one.
pub fn send(name: &str, words: &str) -> bool {
    connect(name, words).is_ok()
}

/// The same, and waits until the other has done it, but no longer than
/// `patience`.
pub fn ask(name: &str, words: &str, patience: Duration) -> bool {
    let Ok(mut stream) = connect(name, words) else {
        return false;
    };
    // It answers by closing its end.
    let _ = stream.set_read_timeout(Some(patience));
    let _ = stream.read(&mut [0]);
    true
}

fn connect(name: &str, words: &str) -> io::Result<UnixStream> {
    let mut stream = UnixStream::connect(path(name))?;
    // It was heard already if the other does not wait for words.
    let _ = writeln!(stream, "{words}");
    Ok(stream)
}

/// The one who asked waits until this is dropped.
pub struct Asker(#[expect(dead_code, reason = "only open or closed")] UnixStream);

/// Waits for [`send`] and [`ask`] while this is alive.
pub struct Listener(PathBuf);

impl Listener {
    /// Only for who is sure to be the only one with this name.
    pub fn start(name: &str, heard: impl Fn(&str, Asker) + Send + 'static) -> Result<Self, Error> {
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
            while let Ok((stream, _)) = listener.accept() {
                let mut line = String::new();
                let _ = stream.set_read_timeout(Some(PATIENCE));
                // One that says nothing still wants something: what, its
                // connecting tells.
                let _ = BufReader::new((&stream).take(LONGEST)).read_line(&mut line);
                heard(line.trim(), Asker(stream));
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
