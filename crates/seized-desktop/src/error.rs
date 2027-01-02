use std::{io, path::PathBuf};

use desktop_annotate::RenderError;
use desktop_capture::CaptureError;
use desktop_core::{ConfigError, FrameError};
use desktop_hotkeys::HotkeyStoreError;
use desktop_record::RecordError;
use desktop_ui::{
    catalogue::CatalogueError, editor::EditorError, eyedropper::EyedropperError, menu::MenuError,
    notes::NotesError, pinned::PinnedError, recording::RecordingError, region::RegionError,
    ruler::RulerError, settings::SettingsError, timer::TimerError, toast::ToastError,
};

use crate::ocr::OcrError;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Capture(#[from] CaptureError),
    #[error(transparent)]
    Config(#[from] ConfigError),
    #[error(transparent)]
    Menu(#[from] MenuError),
    #[error(transparent)]
    Region(#[from] RegionError),
    #[error(transparent)]
    Editor(#[from] EditorError),
    #[error(transparent)]
    Recording(#[from] RecordingError),
    #[error(transparent)]
    Record(#[from] RecordError),
    #[error("could not open that program")]
    OpenApp(#[source] io::Error),
    #[error("could not listen for the command to stop")]
    Control(#[source] io::Error),
    #[error(transparent)]
    Ocr(#[from] OcrError),
    #[error(transparent)]
    Toast(#[from] ToastError),
    #[error(transparent)]
    Emoji(#[from] desktop_ui::emoji::EmojiError),
    #[error(transparent)]
    Windows(#[from] desktop_ui::windows::WindowsError),
    #[error(transparent)]
    HistoryWindow(#[from] desktop_ui::history::HistoryError),
    #[error(transparent)]
    History(#[from] desktop_history::HistoryError),
    #[error("could not read or change the clipboard history")]
    Clips(#[source] io::Error),
    #[error("XDG_RUNTIME_DIR is not set, so there is no safe place for a clipboard history")]
    NoRuntimeFolder,
    #[error("could not change what starts when you log in")]
    Autostart(#[source] io::Error),
    #[error("the clipboard helper does not stop")]
    HelperStays,
    #[error(transparent)]
    Picker(#[from] desktop_ui::picker::PickerError),
    #[error(transparent)]
    Video(#[from] desktop_ui::video::VideoError),
    #[error(transparent)]
    Convert(#[from] desktop_ui::convert::ConvertError),
    #[error(transparent)]
    Space(#[from] desktop_ui::space::SpaceError),
    #[error("could not keep the screen on")]
    Awake(#[source] io::Error),
    #[error("your desktop did not agree to keep the screen on")]
    NotAwake,
    #[error(transparent)]
    Monitor(#[from] desktop_ui::monitor::MonitorError),
    #[error(transparent)]
    SendWindow(#[from] desktop_ui::send::SendError),
    #[error("could not offer the files on the network")]
    Post(#[source] io::Error),
    #[error("could not read {0}")]
    Unreadable(String, #[source] io::Error),
    #[error(transparent)]
    CatalogueWindow(#[from] CatalogueError),
    #[error("could not open the screenshot catalogue")]
    Catalogue(#[source] io::Error),
    #[error(transparent)]
    Eyedropper(#[from] EyedropperError),
    #[error(transparent)]
    Settings(#[from] SettingsError),
    #[error(transparent)]
    Ruler(#[from] RulerError),
    #[error("nothing is being recorded")]
    NotRecording,
    #[error("there was nothing to make a picture of")]
    NothingToJoin,
    #[error(transparent)]
    Pinned(#[from] PinnedError),
    #[error(transparent)]
    NotesWindow(#[from] NotesError),
    #[error("could not open the folder with notes")]
    Notes(#[source] io::Error),
    #[error(transparent)]
    TimerWindow(#[from] TimerError),
    #[error("could not open the folder with timers")]
    Timers(#[source] io::Error),
    #[error("{0}")]
    TimerStore(String),
    #[error("a timer starts with a time, such as 10m or 14:30")]
    NoTime,
    #[error("there is no picture on the clipboard; copy a picture or a picture file first")]
    NoPicture,
    #[error("could not read the clipboard")]
    ReadClipboard(#[from] wl_clipboard_rs::paste::Error),
    #[error("could not read the picture on the clipboard")]
    Paste(#[source] io::Error),
    #[error("could not open {path}")]
    Open { path: PathBuf, source: io::Error },
    #[error("cannot read {name} as a picture")]
    NotAPicture {
        name: String,
        source: image::ImageError,
    },
    #[error(transparent)]
    Render(#[from] RenderError),
    #[error(transparent)]
    Frame(#[from] FrameError),
    #[error(transparent)]
    Hotkey(#[from] HotkeyStoreError),
    #[error("could not find the seized-desktop program itself")]
    OwnPath(#[source] io::Error),
    #[error("could not check whether Seized Desktop is already open")]
    Lock(#[source] io::Error),
    #[error("could not turn the screenshot into a PNG")]
    Encode(#[from] png::EncodingError),
    #[error("could not save {path}")]
    Save { path: PathBuf, source: io::Error },
    #[error("there is no home folder to save in; pass --file or set a directory in the settings")]
    NoDirectory,
    #[error("could not start the clipboard helper")]
    ClipboardHelper(#[source] io::Error),
    #[error("could not fill the clipboard")]
    Clipboard(#[from] wl_clipboard_rs::copy::Error),
    #[error("the settings turn off both saving and copying, so the screenshot would be lost")]
    NowhereToGo,
    #[error(transparent)]
    ShellWindow(#[from] desktop_ui::shell::ShellError),
    #[error(transparent)]
    Desk(#[from] desktop_shell::ShellError),
    #[error("could not keep the shell running")]
    Shell(#[source] io::Error),
    #[error("could not start COSMIC")]
    Session(#[source] io::Error),
    #[error("could not change a setting of COSMIC")]
    Cosmic(#[source] io::Error),
    #[error(transparent)]
    ShellConfig(#[from] desktop_core::shell::ShellConfigError),
    #[error(transparent)]
    Sync(#[from] crate::sync::SyncError),
    #[error(transparent)]
    Wear(#[from] desktop_shell::cosmic::WearError),
    #[error(transparent)]
    Desktop(#[from] desktop_ui::desktop::DesktopError),
    #[error(transparent)]
    LockWindow(#[from] desktop_ui::lock::LockError),
    #[error("could not start the lock screen")]
    LockScreen(#[source] io::Error),
    /// A message that says it all.
    #[error("could not change the installed files")]
    Install(#[source] io::Error),
    #[error("{0}")]
    Said(String),
    #[error(transparent)]
    Laser(#[from] desktop_ui::laser::LaserError),
    #[error(transparent)]
    Welcome(#[from] desktop_ui::welcome::WelcomeError),
}
