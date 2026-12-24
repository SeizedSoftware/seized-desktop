//! The clipboard.
//!
//! On Wayland the program that copied something has to stay alive to hand it
//! over. Seized Desktop starts itself again in the background for that, so the
//! command you ran can finish; the helper ends when something else is copied.

use std::{
    io::Write,
    os::unix::ffi::OsStrExt,
    path::Path,
    process::{Command, Stdio},
};

use wl_clipboard_rs::copy::{MimeType, Options, Source};

use crate::error::Error;

/// Offered under every name that programs use for text.
const TEXT: &str = "text/plain";

pub const SERVE_COMMAND: &str = "serve-clipboard";

pub fn copy_png(image: &[u8]) -> Result<(), Error> {
    copy(image, "image/png")
}

pub fn copy_text(text: &str) -> Result<(), Error> {
    copy(text.as_bytes(), TEXT)
}

/// Copies a file itself, as a file manager does, so it can be pasted into a
/// chat or a folder.
pub fn copy_file(path: &Path) -> Result<(), Error> {
    copy_files(&[path])
}

pub fn copy_files(paths: &[impl AsRef<Path>]) -> Result<(), Error> {
    let mut list = String::new();
    for path in paths {
        let path = std::path::absolute(path).map_err(Error::ClipboardHelper)?;
        list.push_str(&file_uri(&path));
    }
    copy(list.as_bytes(), "text/uri-list")
}

fn file_uri(path: &Path) -> String {
    let mut uri = String::from("file://");
    for byte in path.as_os_str().as_bytes() {
        if byte.is_ascii_alphanumeric() || b"/-._~".contains(byte) {
            uri.push(char::from(*byte));
        } else {
            uri.push_str(&format!("%{byte:02X}"));
        }
    }
    uri + "\r\n"
}

fn copy(content: &[u8], kind: &str) -> Result<(), Error> {
    let program = std::env::current_exe().map_err(Error::ClipboardHelper)?;
    let mut helper = Command::new(program)
        .args([SERVE_COMMAND, kind])
        .stdin(Stdio::piped())
        // Without this, a pipe around `seized-desktop shot` would wait for the helper.
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(Error::ClipboardHelper)?;
    // Dropping the pipe afterwards tells the helper the content is complete.
    helper
        .stdin
        .take()
        .map_or(Ok(()), |mut pipe| pipe.write_all(content))
        .map_err(Error::ClipboardHelper)
}

/// Runs in the helper: offers standard input until it is replaced.
pub fn serve(kind: String) -> Result<(), Error> {
    let mut options = Options::new();
    options.foreground(true);
    let kind = match kind.as_str() {
        TEXT => MimeType::Text,
        _ => MimeType::Specific(kind),
    };
    options.copy(Source::StdIn, kind)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_becomes_a_valid_uri() {
        let uri = file_uri(Path::new("/home/me/Vidéos/a b.mp4"));
        assert_eq!(uri, "file:///home/me/Vid%C3%A9os/a%20b.mp4\r\n");
    }
}
