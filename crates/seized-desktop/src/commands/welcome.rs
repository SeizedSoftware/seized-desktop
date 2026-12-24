//! The first start: what works here, what each missing piece adds, and a hotkey.

use std::{fs, path::PathBuf, process::Command, process::Stdio};

use desktop_core::{Hotkey, Target};
use desktop_ui::{
    toast::{self, Notice},
    welcome::{self, Check, Choice, Welcome},
};
use directories::ProjectDirs;

use super::{hotkey, menu};
use crate::{error::Error, output::clipboard, single::Lock};

/// Shows the welcome screen, then does what the user chose.
pub fn run(overlay: Option<Lock>) -> Result<(), Error> {
    mark_seen();
    let store = hotkey::store();
    let welcome = Welcome {
        checks: checks(),
        can_bind: is_cosmic(),
        hotkey: store.get(Target::Menu).map(|hotkey| hotkey.to_string()),
    };
    match welcome::open(welcome)? {
        Choice::Close => Ok(()),
        Choice::OpenMenu => menu::run(overlay),
        Choice::Copy(command) => {
            drop(overlay);
            clipboard::copy_text(&command)?;
            Ok(toast::say(Notice::new(
                "Copied the install command",
                &command,
            ))?)
        }
        Choice::Hotkey => {
            let mut store = store;
            let said = match "Super+D".parse::<Hotkey>() {
                Ok(super_d) => match store.set(Target::Menu, &super_d) {
                    Ok(()) => "Super+D now opens Seized Desktop".to_owned(),
                    Err(problem) => problem,
                },
                Err(error) => error.to_string(),
            };
            toast::say(Notice::new(said, ""))?;
            menu::run(overlay)
        }
    }
}

fn seen_file() -> Option<PathBuf> {
    ProjectDirs::from("software", "seized", "seized-desktop")
        .map(|dirs| dirs.data_local_dir().join("welcomed"))
}

/// True until the welcome screen was shown once.
pub fn is_first_start() -> bool {
    seen_file().is_some_and(|file| !file.exists())
}

fn mark_seen() {
    if let Some(file) = seen_file() {
        if let Some(folder) = file.parent() {
            let _ = fs::create_dir_all(folder);
        }
        let _ = fs::write(file, concat!(env!("CARGO_PKG_VERSION"), "\n"));
    }
}

fn is_cosmic() -> bool {
    std::env::var("XDG_CURRENT_DESKTOP")
        .is_ok_and(|desktop| desktop.to_uppercase().contains("COSMIC"))
}

fn has(program: &str) -> bool {
    Command::new("sh")
        .args(["-c", "command -v \"$1\"", "sh", program])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

fn check(name: &str, present: bool, found: &str, adds: &str, install: Option<&str>) -> Check {
    Check {
        name: name.into(),
        present,
        found: found.into(),
        adds: adds.into(),
        install: install.map(str::to_owned),
    }
}

fn checks() -> Vec<Check> {
    let mut checks = vec![check(
        "Screenshots",
        true,
        "your desktop shares the screen",
        "",
        None,
    )];

    let mp4 = desktop_record::check(desktop_record::Format::Mp4).is_ok();
    let engine = mp4.then(desktop_record::Engine::find).flatten();
    let found = match engine {
        Some(engine) if engine.is_video_card() => format!("MP4 at 60 fps, {}", engine.name()),
        Some(engine) => format!("MP4 at 30 fps, {}", engine.name()),
        None => "GIF only".to_owned(),
    };
    checks.push(check(
        "Screen recording",
        mp4,
        &found,
        "Small, sharp MP4 videos instead of only GIFs, and the video editor.",
        Some("sudo apt install gstreamer1.0-tools gstreamer1.0-plugins-bad gstreamer1.0-plugins-ugly"),
    ));

    let ocr = has("tesseract");
    checks.push(check(
        "Copy text from the screen",
        ocr,
        if ocr { "Tesseract" } else { "missing" },
        "Reads the text in any part of the screen and copies it.",
        Some("sudo apt install tesseract-ocr"),
    ));

    let cosmic = is_cosmic();
    checks.push(check(
        "Hotkeys",
        cosmic,
        if cosmic { "set in COSMIC's keyboard settings" } else { "set them in your desktop" },
        "On COSMIC, Seized Desktop sets its hotkeys itself. Elsewhere, bind `seized-desktop` in your desktop's shortcut settings.",
        None,
    ));

    let tools = super::mine::load().len();
    checks.push(check(
        "Your own tools",
        tools > 0,
        &format!("{tools} in ~/.config/seized-desktop/tools"),
        "Any command can become a tool in the menu, with its own hotkey. `seized-desktop tool --example` writes one to start from.",
        None,
    ));
    checks
}
