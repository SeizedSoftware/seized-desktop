//! What Seized Desktop uses but does not bring along, under the name that each
//! family of Linux gives it.

use std::{env, path::Path};

/// Something that comes from packages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Piece {
    /// MP4 recordings and the video editor.
    Video,
    /// Copying text from the screen.
    Text,
}

/// The program that installs packages here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Manager {
    Apt,
    Dnf,
    Pacman,
    Zypper,
}

impl Manager {
    const ALL: [Self; 4] = [Self::Apt, Self::Dnf, Self::Pacman, Self::Zypper];

    /// `None` where none of these can install anything.
    pub fn find() -> Option<Self> {
        // The system of an image such as Fedora Atomic cannot be written to.
        if Path::new("/run/ostree-booted").exists() {
            return None;
        }
        Self::ALL.into_iter().find(|one| is_there(one.program()))
    }

    fn program(self) -> &'static str {
        match self {
            Self::Apt => "apt",
            Self::Dnf => "dnf",
            Self::Pacman => "pacman",
            Self::Zypper => "zypper",
        }
    }

    /// What goes before the names of the packages.
    pub fn install(self) -> &'static str {
        match self {
            Self::Apt => "sudo apt install",
            Self::Dnf => "sudo dnf install",
            Self::Pacman => "sudo pacman -S --needed",
            Self::Zypper => "sudo zypper install",
        }
    }

    /// Empty when this family has none that will do.
    pub fn packages(self, piece: Piece) -> &'static [&'static str] {
        match (self, piece) {
            (Self::Apt, Piece::Video) => &[
                "gstreamer1.0-tools",
                "gstreamer1.0-plugins-good",
                "gstreamer1.0-plugins-bad",
                "gstreamer1.0-plugins-ugly",
            ],
            (Self::Apt, Piece::Text) => &["tesseract-ocr"],
            (Self::Dnf, Piece::Video) => &[
                "gstreamer1-plugins-base-tools",
                "gstreamer1-plugins-good",
                "gstreamer1-plugins-bad-free",
                "gstreamer1-plugin-openh264",
            ],
            (Self::Dnf, Piece::Text) => &["tesseract"],
            (Self::Pacman, Piece::Video) => {
                &["gst-plugins-good", "gst-plugins-bad", "gst-plugins-ugly"]
            }
            (Self::Pacman, Piece::Text) => &["tesseract", "tesseract-data-eng"],
            // Nothing that openSUSE has by itself makes H.264 on every computer.
            (Self::Zypper, Piece::Video) => &[],
            (Self::Zypper, Piece::Text) => &["tesseract-ocr", "tesseract-ocr-traineddata-eng"],
        }
    }
}

/// Whether a program with this name can be started.
pub fn is_there(program: &str) -> bool {
    let folders = env::var_os("PATH").unwrap_or_default();
    env::split_paths(&folders).any(|folder| folder.join(program).is_file())
}
