use desktop_capture::Capturer;
use desktop_core::{ToolId, note::NoteKind};
use desktop_ui::{
    menu::{self, Picked},
    toast::{self, Notice},
};

use super::{
    catalogue, clipboard, color, convert, edit, hotkey, monitor, note, qr, record, research, ruler,
    scroll, send, settings, shot, space, text, timer, video,
};
use crate::{
    apps,
    cli::{CopyArgs, RecordArgs, RegionArgs, ResearchArgs, ScreenArgs},
    error::Error,
    output::clipboard as clipboard_output,
    single::Lock,
};

/// Opens the toolbox, then starts or copies what the user picked.
pub fn run(overlay: Option<Lock>) -> Result<(), Error> {
    let monitors = Capturer::connect()?.monitors();
    let installed = apps::installed();
    let picked = menu::open(monitors, hotkey::store(), apps::list(&installed))?;
    let tool = match picked {
        Some(Picked::Tool(tool)) => tool,
        Some(Picked::App(id)) => return apps::start(&installed, &id).map_err(Error::OpenApp),
        Some(Picked::Answer(answer)) => {
            drop(overlay);
            clipboard_output::copy_text(&answer)?;
            return Ok(toast::say(Notice::new(format!("Copied {answer}"), ""))?);
        }
        None => return Ok(()),
    };
    match tool {
        ToolId::CaptureScreen => shot::screen(ScreenArgs::default()),
        ToolId::CaptureRegion => shot::region(RegionArgs::default(), overlay),
        ToolId::CaptureScroll => scroll::run(RegionArgs::default(), overlay),
        ToolId::Catalogue => catalogue::run(overlay),
        ToolId::Ruler => ruler::run(&CopyArgs::default(), overlay),
        ToolId::CopyText => text::run(&CopyArgs::default(), overlay),
        ToolId::PickColor => color::run(&CopyArgs::default(), overlay),
        ToolId::QuickNotes => note::run(NoteKind::Note, overlay),
        ToolId::Snippets => note::run(NoteKind::Snippet, overlay),
        ToolId::ClipboardHistory => clipboard::open(),
        ToolId::RecordRegion => record::run(RecordArgs::default(), overlay),
        ToolId::EditPicture => edit::run(None, overlay),
        ToolId::ReadCode => qr::run(&CopyArgs::default(), overlay),
        ToolId::EditVideo => video::run(None, overlay),
        ToolId::ConvertPictures => convert::run(Vec::new()),
        ToolId::DiskSpace => space::run(None),
        ToolId::SystemMonitor => monitor::run(),
        ToolId::SendFiles => send::run(Vec::new()),
        ToolId::Research => research::run(&ResearchArgs::default()),
        ToolId::Settings => settings::run(),
        ToolId::Timer => timer::run(&[], overlay),
    }
}
