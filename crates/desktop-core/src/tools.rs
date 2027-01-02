//! The registry of tools: the one list the menu and the command line share.
//!
//! To add a tool, add a [`ToolId`], describe it in [`ALL`], and handle the id
//! in the `seized-desktop` binary. The compiler points out the places that need it.

use serde::{Deserialize, Serialize};

/// Names a tool. The binary turns an id into an action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ToolId {
    CaptureScreen,
    CaptureWindow,
    CaptureLater,
    CaptureRegion,
    CopyText,
    PickColor,
    EditPicture,
    Catalogue,
    RecordRegion,
    ClipboardHistory,
    QuickNotes,
    ReadCode,
    Timer,
    Snippets,
    Emoji,
    Laser,
    CaptureScroll,
    Ruler,
    EditVideo,
    ConvertPictures,
    DiskSpace,
    SystemMonitor,
    SendFiles,
    Desktop,
    Settings,
}

impl ToolId {
    /// Whether it opens a window over the whole screen. The others work with
    /// what is on the screen, so nothing of ours may be in the way.
    pub fn covers_the_screen(self) -> bool {
        matches!(
            self,
            Self::Catalogue
                | Self::ClipboardHistory
                | Self::ConvertPictures
                | Self::Desktop
                | Self::DiskSpace
                | Self::EditVideo
                | Self::Emoji
                | Self::QuickNotes
                | Self::SendFiles
                | Self::Settings
                | Self::Snippets
                | Self::SystemMonitor
                | Self::Timer
        )
    }
}

/// The part of the toolbox a tool belongs to, by what it does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Module {
    Screenshots,
    Screen,
    Video,
    Files,
    Write,
    Assist,
}

impl Module {
    /// In the order the menu shows them.
    pub const ALL: [Self; 6] = [
        Self::Screenshots,
        Self::Screen,
        Self::Video,
        Self::Files,
        Self::Write,
        Self::Assist,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Screenshots => "Screenshots",
            Self::Screen => "Read the screen",
            Self::Video => "Video",
            Self::Files => "Files",
            Self::Write => "Notes and text",
            Self::Assist => "This computer",
        }
    }

    /// The same in one word, for where there is little room.
    pub const fn short(self) -> &'static str {
        match self {
            Self::Screen => "Screen",
            Self::Write => "Notes",
            Self::Assist => "Computer",
            _ => self.label(),
        }
    }

    /// One line on what its tools are for.
    pub const fn about(self) -> &'static str {
        match self {
            Self::Screenshots => "Capture, mark up and find back what was on screen",
            Self::Screen => "Text, codes, colors and sizes, straight from the pixels",
            Self::Video => "Record part of the screen, then cut and export it",
            Self::Files => "Convert pictures, send them to a phone, free up space",
            Self::Write => "Notes, snippets, the clipboard and timers",
            Self::Assist => "Presenting, the system, and settings",
        }
    }

    /// The tools in it, in order.
    pub fn tools(self) -> impl Iterator<Item = &'static Tool> {
        ALL.iter().filter(move |tool| tool.module == self)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// Works, and can be started.
    Ready,
    /// On the roadmap. Shown, but cannot be started.
    Planned,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tool {
    pub id: ToolId,
    pub module: Module,
    pub name: &'static str,
    /// What it does in a few words, for beside its name.
    pub hint: &'static str,
    pub summary: &'static str,
    /// The command to bind to a shortcut in COSMIC's settings.
    pub command: &'static str,
    /// Other words people may search for.
    pub keywords: &'static [&'static str],
    pub status: Status,
}

impl Tool {
    /// Names the tool in files: what follows `seized-desktop` in its command.
    pub fn slug(&self) -> &'static str {
        let arguments = self.command.strip_prefix("seized-desktop ");
        arguments.unwrap_or_default()
    }

    pub fn is_ready(&self) -> bool {
        self.status == Status::Ready
    }
}

/// Every tool, by module, in the order the menu shows them.
pub const ALL: &[Tool] = &[
    Tool {
        id: ToolId::CaptureRegion,
        module: Module::Screenshots,
        name: "Capture region",
        hint: "Drag a box and mark it up",
        summary: "Drag a box on the frozen screen. Then draw on it in the editor, and copy, save or pin it.",
        command: "seized-desktop shot region",
        keywords: &[
            "screenshot",
            "select",
            "area",
            "crop",
            "snip",
            "annotate",
            "draw",
            "arrow",
            "redact",
            "pin",
        ],
        status: Status::Ready,
    },
    Tool {
        id: ToolId::CaptureScreen,
        module: Module::Screenshots,
        name: "Capture screen",
        hint: "Every monitor at once",
        summary: "Takes every monitor at full resolution, to the clipboard and a PNG file.",
        command: "seized-desktop shot screen",
        keywords: &["screenshot", "fullscreen", "monitor", "print"],
        status: Status::Ready,
    },
    Tool {
        id: ToolId::CaptureWindow,
        module: Module::Screenshots,
        name: "Capture window",
        hint: "Only the window you pick",
        summary: "Choose one of the open windows from pictures of them. Only that window is taken, also when something covers it.",
        command: "seized-desktop shot window",
        keywords: &["screenshot", "window", "app", "program", "application"],
        status: Status::Ready,
    },
    Tool {
        id: ToolId::CaptureLater,
        module: Module::Screenshots,
        name: "Capture in 3 seconds",
        hint: "Time to open a menu first",
        summary: "Time to open a menu or hover something first, then the screen freezes and you select a region.",
        command: "seized-desktop shot region --delay 3",
        keywords: &[
            "screenshot",
            "delay",
            "timer",
            "wait",
            "later",
            "menu",
            "tooltip",
        ],
        status: Status::Ready,
    },
    Tool {
        id: ToolId::CaptureScroll,
        module: Module::Screenshots,
        name: "Capture scrolling page",
        hint: "One tall picture of a page",
        summary: "Select the part that scrolls, then scroll down slowly. It becomes one tall picture.",
        command: "seized-desktop shot scroll",
        keywords: &["screenshot", "long", "tall", "whole", "website", "chat"],
        status: Status::Ready,
    },
    Tool {
        id: ToolId::EditPicture,
        module: Module::Screenshots,
        name: "Edit picture",
        hint: "Draw on it or hide parts",
        summary: "Copy a picture or a picture file first. This opens it in the editor, to draw on it or redact it.",
        command: "seized-desktop edit",
        keywords: &[
            "annotate", "draw", "arrow", "blur", "redact", "text", "markup", "image", "photo",
            "open",
        ],
        status: Status::Ready,
    },
    Tool {
        id: ToolId::Catalogue,
        module: Module::Screenshots,
        name: "Screenshot catalogue",
        hint: "All your screenshots",
        summary: "Every screenshot you saved, by label and month. Search for the text in a picture to find it.",
        command: "seized-desktop catalogue",
        keywords: &[
            "catalog", "history", "gallery", "album", "library", "find", "label", "saved",
        ],
        status: Status::Ready,
    },
    Tool {
        id: ToolId::CopyText,
        module: Module::Screen,
        name: "Copy text",
        hint: "Read text from the screen",
        summary: "Reads the text in a part of the screen and copies it. Nothing leaves your computer.",
        command: "seized-desktop text",
        keywords: &["ocr", "read", "recognize", "words", "extract", "select"],
        status: Status::Ready,
    },
    Tool {
        id: ToolId::ReadCode,
        module: Module::Screen,
        name: "Read QR code",
        hint: "Get the link out of it",
        summary: "Copies the link or text in a QR code on your screen. It never opens a link by itself.",
        command: "seized-desktop qr",
        keywords: &["scan", "barcode", "link", "url", "qrcode"],
        status: Status::Ready,
    },
    Tool {
        id: ToolId::PickColor,
        module: Module::Screen,
        name: "Pick color",
        hint: "Copy any color you see",
        summary: "Magnifies the screen and copies the color you click, as HEX, RGB or HSL.",
        command: "seized-desktop color",
        keywords: &["colour", "eyedropper", "hex", "rgb", "magnifier", "loupe"],
        status: Status::Ready,
    },
    Tool {
        id: ToolId::Ruler,
        module: Module::Screen,
        name: "Screen ruler",
        hint: "Measure in pixels",
        summary: "Point at something to see its size in pixels, or drag around it. Click to copy.",
        command: "seized-desktop ruler",
        keywords: &["measure", "distance", "width", "height", "pixels", "size"],
        status: Status::Ready,
    },
    Tool {
        id: ToolId::RecordRegion,
        module: Module::Video,
        name: "Record region",
        hint: "Film part of the screen",
        summary: "Records part of the screen to MP4 or GIF. The same hotkey starts and stops it.",
        command: "seized-desktop record",
        keywords: &["video", "screencast", "mp4", "gif", "film"],
        status: Status::Ready,
    },
    Tool {
        id: ToolId::EditVideo,
        module: Module::Video,
        name: "Video editor",
        hint: "Cut, crop and share",
        summary: "Split a recording, leave parts out, crop and mute it. Saves it small enough for a chat, or as a GIF.",
        command: "seized-desktop video",
        keywords: &[
            "trim",
            "edit",
            "split",
            "crop",
            "mute",
            "cut",
            "recording",
            "mp4",
            "gif",
            "shorten",
            "compress",
            "discord",
            "clip",
        ],
        status: Status::Ready,
    },
    Tool {
        id: ToolId::ConvertPictures,
        module: Module::Files,
        name: "Convert pictures",
        hint: "Resize or change the type",
        summary: "Makes many pictures smaller at once, or turns them into JPG, PNG or WebP. Leaves out hidden details.",
        command: "seized-desktop convert",
        keywords: &[
            "resize", "compress", "jpg", "png", "webp", "image", "photo", "exif", "location",
            "smaller",
        ],
        status: Status::Ready,
    },
    Tool {
        id: ToolId::SendFiles,
        module: Module::Files,
        name: "Send files",
        hint: "To your phone, by Wi-Fi",
        summary: "Sends files to your phone over your own network, with the LocalSend app or a QR code. No account, no cloud.",
        command: "seized-desktop send",
        keywords: &[
            "phone",
            "share",
            "localsend",
            "airdrop",
            "transfer",
            "android",
            "iphone",
            "wifi",
        ],
        status: Status::Ready,
    },
    Tool {
        id: ToolId::DiskSpace,
        module: Module::Files,
        name: "Disk space",
        hint: "Find what takes up room",
        summary: "Finds large files and builds that can be made again. What you remove goes to the trash first.",
        command: "seized-desktop space",
        keywords: &[
            "storage", "clean", "cleanup", "large", "full", "usage", "trash", "folder",
        ],
        status: Status::Ready,
    },
    Tool {
        id: ToolId::QuickNotes,
        module: Module::Write,
        name: "Quick notes",
        hint: "Write something down",
        summary: "Opens ready to type and saves by itself. One click deletes a note, and undo brings it back.",
        command: "seized-desktop note",
        keywords: &["write", "memo", "sticky", "todo", "text"],
        status: Status::Ready,
    },
    Tool {
        id: ToolId::Snippets,
        module: Module::Write,
        name: "Text snippets",
        hint: "Text you use often",
        summary: "Keeps text you type often. Search, press Enter, and it is on your clipboard.",
        command: "seized-desktop snippet",
        keywords: &["template", "reply", "address", "paste", "canned", "phrase"],
        status: Status::Ready,
    },
    Tool {
        id: ToolId::Emoji,
        module: Module::Write,
        name: "Emoji and symbols",
        hint: "Find one by its name",
        summary: "Find an emoji, an arrow, a currency or another symbol by its name, and copy it.",
        command: "seized-desktop emoji",
        keywords: &[
            "emoji",
            "smiley",
            "symbol",
            "arrow",
            "character",
            "unicode",
            "euro",
            "special",
        ],
        status: Status::Ready,
    },
    Tool {
        id: ToolId::ClipboardHistory,
        module: Module::Write,
        name: "Clipboard history",
        hint: "What you copied before",
        summary: "Finds back what you copied earlier. Off until you turn it on, and forgotten when you log out.",
        command: "seized-desktop clipboard",
        keywords: &["paste", "copied", "clips", "manager"],
        status: Status::Ready,
    },
    Tool {
        id: ToolId::Timer,
        module: Module::Write,
        name: "Timer",
        hint: "Remind me in 10 minutes",
        summary: "Type 10m tea or 14:30 call. The window closes, and a message rings when it is time.",
        command: "seized-desktop timer",
        keywords: &["alarm", "countdown", "remind", "reminder", "clock", "time"],
        status: Status::Ready,
    },
    Tool {
        id: ToolId::Laser,
        module: Module::Assist,
        name: "Laser pointer",
        hint: "Point at things on screen",
        summary: "A bright dot follows your pointer over everything, for presenting. Clicks still work. Again to turn it off.",
        command: "seized-desktop laser",
        keywords: &[
            "present",
            "presentation",
            "pointer",
            "highlight",
            "cursor",
            "spotlight",
            "demo",
        ],
        status: Status::Ready,
    },
    Tool {
        id: ToolId::SystemMonitor,
        module: Module::Assist,
        name: "System monitor",
        hint: "What keeps it busy",
        summary: "Shows what keeps your computer busy, and stops a program that hangs. Can keep the screen on for an hour.",
        command: "seized-desktop monitor",
        keywords: &[
            "cpu", "memory", "ram", "gpu", "network", "process", "kill", "task", "manager",
            "awake", "caffeine",
        ],
        status: Status::Ready,
    },
    Tool {
        id: ToolId::Desktop,
        module: Module::Assist,
        name: "Your desktop",
        hint: "Bar, wallpaper and colors",
        summary: "The bar, wallpaper, theme, accent, tiling and widgets, with a preview. Keeps whole setups by name.",
        command: "seized-desktop desktop",
        keywords: &[
            "shell",
            "bar",
            "panel",
            "dock",
            "taskbar",
            "wallpaper",
            "theme",
            "accent",
            "tiling",
            "widgets",
            "setup",
            "customize",
        ],
        status: Status::Ready,
    },
    Tool {
        id: ToolId::Settings,
        module: Module::Assist,
        name: "Settings",
        hint: "Folders, sound and hotkeys",
        summary: "Folders, sound, languages and every hotkey in one place.",
        command: "seized-desktop settings",
        keywords: &["preferences", "options", "configure", "shortcut", "folder"],
        status: Status::Ready,
    },
];

/// How well a tool matches what the user typed. Lower is better, and `None` means
/// no match.
///
/// Each word must start a word in the name, the module or the keywords, or
/// appear in the name with letters left out: `cptrg` finds "Capture region".
pub(crate) fn score(tool: &Tool, query: &str) -> Option<u32> {
    let name = tool.name.to_lowercase();
    query
        .split_whitespace()
        .map(|word| {
            if name.split_whitespace().any(|part| part.starts_with(word)) {
                Some(0)
            } else if tool.module.label().to_lowercase().starts_with(word)
                || tool
                    .keywords
                    .iter()
                    .any(|keyword| keyword.starts_with(word))
            {
                Some(1)
            } else if is_subsequence(word, &name) {
                Some(3)
            } else {
                None
            }
        })
        .sum()
}

fn is_subsequence(needle: &str, haystack: &str) -> bool {
    let mut letters = haystack.chars();
    needle
        .chars()
        .all(|wanted| letters.any(|letter| letter == wanted))
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    fn ids(query: &str) -> Vec<ToolId> {
        let mut found: Vec<_> = ALL
            .iter()
            .filter_map(|tool| Some((score(tool, query)?, tool.id)))
            .collect();
        found.sort_by_key(|(score, _)| *score);
        found.into_iter().map(|(_, id)| id).collect()
    }

    #[test]
    fn hints_fit_beside_a_name() {
        for tool in ALL {
            assert!(tool.hint.chars().count() <= 26, "{}", tool.hint);
        }
    }

    #[test]
    fn an_empty_search_shows_everything_in_order() {
        assert_eq!(ids("  ").len(), ALL.len());
        assert_eq!(ids("")[0], ToolId::CaptureRegion);
    }

    #[test]
    fn a_name_beats_a_keyword() {
        // "Record region" has it in the name, "Capture region" too; "Capture
        // screen" only has "screenshot" as a keyword.
        assert_eq!(ids("region"), [ToolId::CaptureRegion, ToolId::RecordRegion]);
        assert_eq!(ids("screen")[0], ToolId::CaptureScreen);
    }

    #[test]
    fn keywords_and_abbreviations_match() {
        assert_eq!(ids("markup"), [ToolId::EditPicture]);
        assert_eq!(ids("cps")[0], ToolId::CaptureScreen);
        assert_eq!(ids("video region"), [ToolId::RecordRegion]);
    }

    #[test]
    fn nonsense_matches_nothing() {
        assert!(ids("zzz").is_empty());
    }

    #[test]
    fn tools_of_a_module_stand_together() {
        let order: Vec<_> = Module::ALL
            .iter()
            .flat_map(|module| module.tools())
            .collect();
        assert_eq!(order.len(), ALL.len());
        assert!(order.iter().zip(ALL).all(|(one, other)| one.id == other.id));
    }

    #[test]
    fn ids_and_commands_are_unique() {
        let ids: HashSet<_> = ALL.iter().map(|tool| tool.id).collect();
        let commands: HashSet<_> = ALL.iter().map(|tool| tool.command).collect();
        assert_eq!(ids.len(), ALL.len());
        assert_eq!(commands.len(), ALL.len());
    }
}
