//! The volume, through the tools of PipeWire.

use std::{
    io::{BufRead, BufReader},
    process::{Command, Stdio},
    thread,
};

use desktop_core::desk::Volume;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Device {
    Speaker,
    Microphone,
}

impl Device {
    fn name(self) -> &'static str {
        match self {
            Self::Speaker => "@DEFAULT_AUDIO_SINK@",
            Self::Microphone => "@DEFAULT_AUDIO_SOURCE@",
        }
    }
}

/// `None` without PipeWire, or without such a device.
pub fn volume(device: Device) -> Option<Volume> {
    let output = Command::new("wpctl")
        .args(["get-volume", device.name()])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    parse(&String::from_utf8_lossy(&output.stdout))
}

/// Such as `Volume: 0.45 [MUTED]`.
fn parse(line: &str) -> Option<Volume> {
    let rest = line.trim().strip_prefix("Volume:")?;
    Some(Volume {
        level: rest.split_whitespace().next()?.parse().ok()?,
        is_muted: rest.contains("[MUTED]"),
    })
}

pub fn set_volume(device: Device, level: f32) {
    let level = format!("{:.2}", level.clamp(0.0, 1.0));
    wpctl(&["set-volume", device.name(), &level]);
}

pub fn mute(device: Device, muted: bool) {
    let muted = if muted { "1" } else { "0" };
    wpctl(&["set-mute", device.name(), muted]);
}

fn wpctl(arguments: &[&str]) {
    // What it is after this is read again, so a failure shows there.
    let _ = Command::new("wpctl")
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

/// Tells when another program changes the volume, such as a key on the
/// keyboard. Without `pactl` nobody tells, and a change shows a little later.
pub fn follow(changed: impl Fn() + Send + 'static) {
    thread::spawn(move || {
        let child = Command::new("pactl")
            .arg("subscribe")
            .env("LC_ALL", "C")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn();
        let Ok(mut child) = child else {
            return;
        };
        if let Some(output) = child.stdout.take() {
            for line in BufReader::new(output).lines().map_while(Result::ok) {
                // Programs that start and stop playing change nothing here.
                if line.contains("on sink #")
                    || line.contains("on source #")
                    || line.contains("on server")
                {
                    changed();
                }
            }
        }
        let _ = child.wait();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_volume_is_read_as_wpctl_writes_it() {
        let volume = |level, is_muted| Some(Volume { level, is_muted });
        assert_eq!(parse("Volume: 0.45\n"), volume(0.45, false));
        assert_eq!(parse("Volume: 1.20 [MUTED]\n"), volume(1.2, true));
        assert_eq!(parse(""), None);
    }
}
