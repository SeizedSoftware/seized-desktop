//! Seized Desktop starting itself as a program in the background.

use std::{
    fs, io,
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

/// Whether a helper with these arguments runs from another copy of this
/// program, or from a version that was replaced since.
pub fn is_of_another(arguments: &[&str]) -> io::Result<bool> {
    let program = std::env::current_exe()?;
    for process in fs::read_dir("/proc")?.flatten() {
        let folder = process.path();
        // Not a process, one of somebody else, or one that just ended.
        let (Ok(line), Ok(its)) = (
            fs::read_to_string(folder.join("cmdline")),
            fs::read_link(folder.join("exe")),
        ) else {
            continue;
        };
        let is_ours = its
            .file_name()
            .is_some_and(|name| name.to_string_lossy().starts_with("seized-desktop"));
        let mut words = line.trim_end_matches('\0').split('\0').skip(1);
        // A replaced program has " (deleted)" after its name.
        if is_ours && its != program && words.by_ref().eq(arguments.iter().copied()) {
            return Ok(true);
        }
    }
    Ok(false)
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
