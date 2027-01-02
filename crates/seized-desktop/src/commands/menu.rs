use std::time::Duration;

use desktop_capture::Capturer;
use desktop_core::{ShellConfig, ToolId, note::NoteKind, search::App};
use desktop_ui::{
    back,
    menu::{self, Content, Picked},
    toast::{self, Notice},
};
use jiff::Zoned;

use super::{
    catalogue, clipboard, color, convert, desktop, edit, emoji, hotkey, laser, mine, monitor, note,
    qr, record, ruler, scroll, send, settings, shot, space, text, timer, video, welcome,
};

/// How the menu tells a tool of the user's from a program.
pub const MINE: &str = "seized-desktop-tool:";
use crate::{
    apps::{self, Installed},
    cli::{CopyArgs, RecordArgs, RegionArgs, ScreenArgs},
    control,
    error::Error,
    output::clipboard as clipboard_output,
    shell::{self, SHELL, icons::Icons, news::read_clock, says},
    single::{Lock, OVERLAY},
};

/// Opens the menu of the shell, when that runs. The first start
/// has its welcome in a window of its own.
pub fn open_in_shell() -> bool {
    !welcome::is_first_start() && control::ask(SHELL, says::MENU, Duration::from_millis(500))
}

/// The installed programs and the user's own tools, as the menu lists them.
pub fn listed(installed: &[Installed]) -> Vec<App> {
    let mut listed = apps::list(installed);
    listed.extend(mine::load().iter().map(|tool| App {
        id: format!("{MINE}{}", tool.slug()),
        name: tool.name.clone(),
        comment: tool.summary.clone(),
        keywords: tool.keywords.clone(),
    }));
    listed
}

/// Pixels of the sharpest screen for each one of ours, so covers are sharp on
/// all of them. One where that cannot be asked.
pub fn scale() -> f32 {
    let monitors = Capturer::connect().map_or_else(|_| Vec::new(), |one| one.monitors());
    let scales = monitors.iter().map(|monitor| monitor.scale() as f32);
    scales.fold(1.0, f32::max)
}

/// Opens the toolbox, then starts or copies what the user picked. A window
/// that the menu opened can go back to it, with the same tool selected.
pub fn run(overlay: Option<Lock>) -> Result<(), Error> {
    if welcome::is_first_start() {
        return welcome::run(overlay);
    }
    again(overlay, once, || Lock::claim(OVERLAY))
}

/// Runs the menu and what it starts until the user does not go back to it.
fn again<L>(
    overlay: Option<L>,
    mut once: impl FnMut(Option<L>, Option<ToolId>) -> Result<Option<ToolId>, Error>,
    mut claim: impl FnMut() -> Result<Option<L>, Error>,
) -> Result<(), Error> {
    let mut overlay = overlay;
    let mut start_at = None;
    loop {
        let started = once(overlay.take(), start_at);
        back::offer(false);
        match started? {
            Some(tool) if back::take() => {
                overlay = claim()?;
                if overlay.is_none() {
                    return Ok(());
                }
                start_at = Some(tool);
            }
            _ => return Ok(()),
        }
    }
}

/// Opens the menu once and starts what was picked. Gives the tool it started.
fn once(overlay: Option<Lock>, start_at: Option<ToolId>) -> Result<Option<ToolId>, Error> {
    let installed = apps::installed();
    // A file that cannot be read is no reason to have no menu. It is only
    // written again when the user arranges something.
    let config = ShellConfig::load().unwrap_or_default();
    let save = |config: &ShellConfig| {
        if let Err(error) = config.save() {
            eprintln!("seized-desktop: {error}");
        }
    };
    let icons = Icons::read();
    let programs = apps::programs(&installed, |icon| icons.find(icon)).into_iter();
    let content = Content {
        // Only the shell follows the windows.
        windows: Vec::new(),
        apps: listed(&installed),
        kept: config.bar.pinned.clone(),
        icons: programs.map(|program| (program.id, program.icon)).collect(),
        clock: read_clock(&Zoned::now(), false),
        scale: scale(),
    };
    let picked = menu::open(config, save, hotkey::store(), content, start_at)?;
    let tool = match picked {
        Some(Picked::Tool(tool)) => tool,
        Some(Picked::App(id)) => {
            if let Some(slug) = id.strip_prefix(MINE) {
                let mine = mine::load();
                let tool = mine.iter().find(|tool| tool.slug() == slug);
                tool.map_or(Ok(()), |tool| mine::start(tool, overlay))?;
                return Ok(None);
            }
            apps::start(&installed, &id).map_err(Error::OpenApp)?;
            return Ok(None);
        }
        Some(Picked::Answer(answer)) => {
            drop(overlay);
            clipboard_output::copy_text(&answer)?;
            toast::say(Notice::new(format!("Copied {answer}"), ""))?;
            return Ok(None);
        }
        Some(Picked::Leave(how)) => {
            drop(overlay);
            shell::leave(how)?;
            return Ok(None);
        }
        // This menu has no windows to pick: only the shell follows them.
        Some(Picked::Window(_)) | None => return Ok(None),
    };
    back::offer(true);
    start(tool, overlay)?;
    Ok(Some(tool))
}

fn start(tool: ToolId, overlay: Option<Lock>) -> Result<(), Error> {
    match tool {
        ToolId::CaptureScreen => shot::screen(ScreenArgs::default()),
        ToolId::CaptureRegion => shot::region(RegionArgs::default(), overlay),
        ToolId::CaptureWindow => shot::window(RegionArgs::default(), overlay),
        ToolId::CaptureLater => shot::region(
            RegionArgs {
                delay: 3,
                ..RegionArgs::default()
            },
            overlay,
        ),
        ToolId::CaptureScroll => scroll::run(RegionArgs::default(), overlay),
        ToolId::Catalogue => catalogue::run(overlay),
        ToolId::Ruler => ruler::run(&CopyArgs::default(), overlay),
        ToolId::CopyText => text::run(&CopyArgs::default(), overlay),
        ToolId::PickColor => color::run(&CopyArgs::default(), overlay),
        ToolId::QuickNotes => note::run(NoteKind::Note, overlay),
        ToolId::Snippets => note::run(NoteKind::Snippet, overlay),
        ToolId::Emoji => emoji::run(overlay),
        // Other overlays may open while the laser shows.
        ToolId::Laser => {
            drop(overlay);
            laser::run(None)
        }
        ToolId::ClipboardHistory => clipboard::open(),
        ToolId::RecordRegion => record::run(RecordArgs::default(), overlay),
        ToolId::EditPicture => edit::run(None, overlay),
        ToolId::ReadCode => qr::run(&CopyArgs::default(), overlay),
        ToolId::EditVideo => video::run(None, overlay),
        ToolId::ConvertPictures => convert::run(Vec::new()),
        ToolId::DiskSpace => space::run(None),
        ToolId::SystemMonitor => monitor::run(),
        ToolId::SendFiles => send::run(Vec::new()),
        ToolId::Desktop => desktop::run(),
        ToolId::Settings => settings::run(),
        ToolId::Timer => timer::run(&[], overlay),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn going_back_opens_the_menu_again_at_the_same_tool() {
        let mut opened = Vec::new();
        let result = again(
            Some(()),
            |_, start_at| {
                opened.push(start_at);
                if opened.len() == 3 {
                    return Ok(None);
                }
                // The tool's window was opened from the menu and went back.
                back::offer(true);
                back::ask();
                Ok(Some(ToolId::Settings))
            },
            || Ok(Some(())),
        );
        assert!(result.is_ok());
        assert_eq!(
            opened,
            [None, Some(ToolId::Settings), Some(ToolId::Settings)]
        );
    }
}
