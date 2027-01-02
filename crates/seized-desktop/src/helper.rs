//! Seized Desktop starting itself as a program in the background.

use std::{
    io,
    os::unix::process::CommandExt,
    process::{Child, Command, Stdio},
    thread,
};

/// Starts this same program with other arguments, on its own: closing the
/// terminal it came from does not close it.
pub fn command(arguments: &[&str]) -> io::Result<Command> {
    let mut command = Command::new(std::env::current_exe()?);
    command
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        // Ctrl+C in the terminal that started it is not for the helper.
        .process_group(0);
    Ok(command)
}

pub fn start(arguments: &[&str]) -> io::Result<()> {
    command(arguments)?.spawn().map(drop)
}

/// Waits for a program in the background. Without this, one that ended stays
/// in the list of processes for as long as we run.
pub fn forget(mut child: Child) {
    thread::spawn(move || {
        let _ = child.wait();
    });
}
