//! The command line.

use std::path::PathBuf;

use clap::{Args, Parser, Subcommand, ValueEnum};
use desktop_core::{Hotkey, Target, ToolId};

/// A desktop toolbox for Wayland. Run it without a command to open the menu.
#[derive(Debug, Parser)]
#[command(version)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Command>,
    /// The tool that the menu of the shell started, to go back to it
    #[arg(long, global = true, hide = true, value_name = "TOOL")]
    pub from_menu: Option<String>,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Open the toolbox (the default)
    Menu,
    /// Replace COSMIC's panel and dock for now. `on` also does so at each login
    Shell {
        #[arg(value_enum)]
        switch: Option<ShellSwitch>,
    },
    /// Arrange the bar, the wallpaper, the theme and the widgets
    Desktop,
    /// Install this program for yourself, and offer what it can use
    Install {
        /// Answer every question with yes
        #[arg(long)]
        yes: bool,
    },
    #[command(name = crate::commands::ADOPT_COMMAND, hide = true)]
    Adopt,
    /// Take it off this computer, and give COSMIC back what was changed
    Uninstall,
    /// Lock the screen with our own lock screen
    #[command(name = crate::lock::LOCK_COMMAND)]
    Lock,
    #[command(name = crate::lock::SCREEN_COMMAND, hide = true)]
    LockScreen,
    /// Bring notes, snippets, tools and setups to your other computers now
    Sync,
    /// Keep the whole arrangement under a name, or use one you kept
    Setup {
        #[command(subcommand)]
        action: Option<SetupAction>,
    },
    #[command(name = crate::shell::watch::WATCH_COMMAND, hide = true)]
    WatchShell,
    #[command(name = crate::shell::watch::SERVE_COMMAND, hide = true)]
    ServeShell,
    #[command(name = crate::shell::watch::PANEL_COMMAND, hide = true)]
    GivePanelBack,
    /// Start a whole desktop session, as the login screen does
    Session {
        /// Print the entry for the login screen instead
        #[arg(long)]
        entry: bool,
    },
    /// Show a short message
    #[command(hide = true)]
    Say { words: String },
    /// Take a screenshot
    Shot {
        #[command(subcommand)]
        target: ShotTarget,
    },
    /// Record a part of the screen, or stop the recording that is running
    Record(RecordArgs),
    /// Copy the text in a part of the screen
    Text(CopyArgs),
    /// Copy the color of a pixel on the screen
    Color(CopyArgs),
    /// Change folders, sound, languages and hotkeys
    Settings,
    /// Measure something on the screen
    Ruler(CopyArgs),
    /// Copy what a QR code on the screen says
    Qr(CopyArgs),
    /// Find, label and reuse the screenshots you saved
    #[command(alias = "catalog")]
    Catalogue,
    /// Edit a video: split it, leave parts out, crop, mute, make it smaller or a GIF
    #[command(alias = "trim")]
    Video {
        /// The video. Without one, you choose it
        video: Option<PathBuf>,
    },
    /// Make pictures smaller, or turn them into another kind of file
    Convert {
        /// The pictures. Without any, you choose them
        pictures: Vec<PathBuf>,
    },
    /// Find out what takes the space on your disk
    Space {
        /// The folder to look in. Without one, your home folder
        folder: Option<PathBuf>,
    },
    /// See what keeps the computer busy, and stop a program that hangs
    Monitor,
    /// Keep the screen on for an hour. Again to stop that
    Awake(AwakeArgs),
    /// Keep the screen on until the time is over
    #[command(name = crate::awake::HELPER_COMMAND, hide = true)]
    StayAwake { seconds: u64 },
    /// Send files to your phone, over your own network
    Send {
        /// Else the files you copied, or a window to choose them
        files: Vec<PathBuf>,
    },
    /// Start one of your own tools, or list them
    Tool {
        /// Its name. Without one, the tools are listed
        name: Option<String>,
        /// Write an example tool to start from
        #[arg(long)]
        example: bool,
    },
    /// Show what works on this computer, and set a hotkey
    Welcome,
    /// Draw on a picture you already have
    Edit {
        /// The picture. Without one, it takes what is on the clipboard
        file: Option<PathBuf>,
    },
    /// Start a timer, or see the ones that run
    Timer {
        /// When it rings and what for, such as `10m tea` or `14:30 call`
        words: Vec<String>,
    },
    /// Write something down, or find it back
    Note,
    /// Copy a text you need often, or write one
    Snippet,
    /// Find an emoji or a symbol by its name and copy it
    Emoji,
    /// Show a laser pointer for presenting, or hide it again
    Laser {
        /// Without it, a second start turns it off
        switch: Option<LaserSwitch>,
    },
    /// Find back what you copied
    Clipboard {
        #[command(subcommand)]
        action: Option<ClipboardAction>,
    },
    /// Show or change the hotkeys (COSMIC only)
    Hotkey {
        #[command(subcommand)]
        action: Option<HotkeyAction>,
    },
    /// List the connected monitors
    Monitors,
    /// Wait until a timer ends, and ring
    #[command(name = crate::timers::RING_COMMAND, hide = true)]
    RingTimer { id: String },
    /// Keep standard input on the clipboard until it is replaced
    #[command(name = crate::output::clipboard::SERVE_COMMAND, hide = true)]
    ServeClipboard {
        /// The MIME type
        kind: String,
    },
}

#[derive(Debug, Subcommand)]
pub enum ClipboardAction {
    /// Remember what is copied, now and after every login
    On,
    /// Stop remembering, and forget everything
    Off,
    /// Forget everything, but go on remembering
    Clear,
    /// The helper in the background
    #[command(hide = true)]
    Watch,
}

#[derive(Debug, Subcommand)]
pub enum HotkeyAction {
    /// Set a hotkey, such as Super+Shift+I
    Set {
        hotkey: Hotkey,
        /// What it starts
        #[arg(value_enum, default_value_t)]
        target: HotkeyTarget,
        /// Take the combination from whatever uses it now
        #[arg(long)]
        replace: bool,
    },
    /// Remove a hotkey
    Clear {
        #[arg(value_enum, default_value_t)]
        target: HotkeyTarget,
    },
}

#[derive(Debug, Clone, Copy, Default, ValueEnum)]
pub enum HotkeyTarget {
    #[default]
    Menu,
    Region,
    Screen,
    Window,
    #[value(name = "later")]
    Later,
    Scroll,
    Ruler,
    Text,
    Color,
    Record,
    Clipboard,
    Note,
    Snippet,
    Emoji,
    Laser,
    Edit,
    Catalogue,
    Qr,
    #[value(alias = "trim-video")]
    Video,
    ConvertPictures,
    DiskSpace,
    SystemMonitor,
    SendFiles,
    Timer,
    Desktop,
    Settings,
}

impl From<HotkeyTarget> for Target {
    fn from(target: HotkeyTarget) -> Self {
        match target {
            HotkeyTarget::Menu => Self::Menu,
            HotkeyTarget::Region => Self::Tool(ToolId::CaptureRegion),
            HotkeyTarget::Window => Self::Tool(ToolId::CaptureWindow),
            HotkeyTarget::Later => Self::Tool(ToolId::CaptureLater),
            HotkeyTarget::Scroll => Self::Tool(ToolId::CaptureScroll),
            HotkeyTarget::Ruler => Self::Tool(ToolId::Ruler),
            HotkeyTarget::Text => Self::Tool(ToolId::CopyText),
            HotkeyTarget::Color => Self::Tool(ToolId::PickColor),
            HotkeyTarget::Snippet => Self::Tool(ToolId::Snippets),
            HotkeyTarget::Emoji => Self::Tool(ToolId::Emoji),
            HotkeyTarget::Laser => Self::Tool(ToolId::Laser),
            HotkeyTarget::Note => Self::Tool(ToolId::QuickNotes),
            HotkeyTarget::Edit => Self::Tool(ToolId::EditPicture),
            HotkeyTarget::Catalogue => Self::Tool(ToolId::Catalogue),
            HotkeyTarget::Qr => Self::Tool(ToolId::ReadCode),
            HotkeyTarget::Video => Self::Tool(ToolId::EditVideo),
            HotkeyTarget::ConvertPictures => Self::Tool(ToolId::ConvertPictures),
            HotkeyTarget::DiskSpace => Self::Tool(ToolId::DiskSpace),
            HotkeyTarget::SystemMonitor => Self::Tool(ToolId::SystemMonitor),
            HotkeyTarget::SendFiles => Self::Tool(ToolId::SendFiles),
            HotkeyTarget::Desktop => Self::Tool(ToolId::Desktop),
            HotkeyTarget::Settings => Self::Tool(ToolId::Settings),
            HotkeyTarget::Timer => Self::Tool(ToolId::Timer),
            HotkeyTarget::Clipboard => Self::Tool(ToolId::ClipboardHistory),
            HotkeyTarget::Record => Self::Tool(ToolId::RecordRegion),
            HotkeyTarget::Screen => Self::Tool(ToolId::CaptureScreen),
        }
    }
}

#[derive(Debug, Subcommand)]
pub enum ShotTarget {
    /// Every monitor, or one of them
    Screen(ScreenArgs),
    /// A part of the screen that you select by dragging
    Region(RegionArgs),
    /// One window, chosen from pictures of the open windows
    Window(RegionArgs),
    /// A page that is longer than the screen. Again to finish
    Scroll(RegionArgs),
}

#[derive(Debug, Default, Args)]
pub struct ScreenArgs {
    /// Only this monitor, such as eDP-1 (see `seized-desktop monitors`)
    #[arg(long, value_name = "MONITOR")]
    pub output: Option<String>,
    /// Wait this many seconds first
    #[arg(long, value_name = "SECONDS", default_value_t = 0)]
    pub delay: u64,
    #[command(flatten)]
    pub destination: Destination,
}

#[derive(Debug, Default, Args)]
pub struct RegionArgs {
    /// Skip the editor
    #[arg(long)]
    pub no_edit: bool,
    /// Wait this many seconds first, to open a menu or hover something
    #[arg(long, value_name = "SECONDS", default_value_t = 0)]
    pub delay: u64,
    #[command(flatten)]
    pub destination: Destination,
}

#[derive(Debug, Default, Args)]
pub struct RecordArgs {
    /// Save to this file instead of the recordings folder
    #[arg(long, value_name = "FILE")]
    pub file: Option<PathBuf>,
    /// Leave the clipboard alone
    #[arg(long)]
    pub no_copy: bool,
    /// Pause the recording that is running, or go on with it
    #[arg(long, conflicts_with_all = ["file", "no_copy"])]
    pub pause: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum LaserSwitch {
    On,
    Off,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ShellSwitch {
    /// Now and at each login
    On,
    /// Stop it, and put COSMIC's panel and dock back
    Off,
}

#[derive(Debug, Subcommand)]
pub enum SetupAction {
    /// The names (the default)
    List,
    /// Change to this one
    Use { name: String },
    /// Keep what there is now under this name
    Save { name: String },
    /// Delete this one
    Remove { name: String },
}

#[derive(Debug, Args)]
pub struct AwakeArgs {
    /// For how long
    pub minutes: Option<u64>,
    /// Let the screen go off again
    #[arg(long, conflicts_with = "minutes")]
    pub off: bool,
}

#[derive(Debug, Default, Args)]
pub struct CopyArgs {
    /// Only print the result, and leave the clipboard alone
    #[arg(long)]
    pub no_copy: bool,
}

/// Where a screenshot goes, when that differs from the settings.
#[derive(Debug, Default, Args)]
pub struct Destination {
    /// Save to this file instead of the screenshots folder
    #[arg(long, value_name = "PNG")]
    pub file: Option<PathBuf>,
    /// Leave the clipboard alone
    #[arg(long)]
    pub no_copy: bool,
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory;
    use desktop_core::tools;

    use super::*;

    #[test]
    fn the_command_line_is_consistent() {
        Cli::command().debug_assert();
    }

    #[test]
    fn every_ready_tool_has_the_command_the_menu_shows() {
        for tool in tools::ALL.iter().filter(|tool| tool.is_ready()) {
            let parsed = Cli::try_parse_from(tool.command.split_whitespace());
            assert!(parsed.is_ok(), "{} does not parse", tool.command);
        }
    }
}
