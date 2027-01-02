//! What each command does.

mod adopt;
mod catalogue;
mod clipboard;
mod color;
mod convert;
mod delivery;
pub mod desktop;
mod edit;
mod emoji;
pub mod hotkey;
mod install;
mod laser;
pub mod menu;
mod mine;
mod monitor;
mod monitors;
mod note;
mod qr;
mod record;
mod ruler;
mod scroll;
mod send;
mod settings;
mod shell;
mod shot;
mod space;
mod text;
mod timer;
mod video;
mod welcome;

pub use adopt::ADOPT_COMMAND;
use desktop_core::{note::NoteKind, shell::ShellConfig};

use crate::{
    cli::{Cli, Command, ShotTarget},
    error::Error,
    output,
    single::{Lock, OVERLAY},
};

pub fn run(cli: Cli) -> Result<(), Error> {
    let command = cli.command.unwrap_or(Command::Menu);
    // The menu of the shell started it, and gets to hear how it goes.
    if let Some(slug) = cli.from_menu.as_deref().and_then(crate::shell::slug) {
        crate::shell::belong_to_menu(slug);
        let result = start(command);
        crate::shell::left_tool(slug);
        return result;
    }
    // The shell has a menu of its own, which is there sooner.
    if matches!(command, Command::Menu) && menu::open_in_shell() {
        return Ok(());
    }
    start(command)
}

fn sync() -> Result<(), Error> {
    match crate::sync::now()? {
        Some(done) => println!("{done}"),
        None => println!("Pick a folder under Sync in the settings first"),
    }
    Ok(())
}

fn start(command: Command) -> Result<(), Error> {
    // A file with a mistake in it is no reason not to start.
    desktop_ui::shell::wear(&ShellConfig::load().unwrap_or_default().look);
    let opens_overlay = matches!(
        &command,
        Command::Menu
            | Command::Record(_)
            | Command::Text(_)
            | Command::Color(_)
            | Command::Note
            | Command::Snippet
            | Command::Emoji
            | Command::Qr(_)
            | Command::Ruler(_)
            | Command::Settings
            | Command::Desktop
            | Command::Catalogue
            | Command::Video { .. }
            | Command::Convert { .. }
            | Command::Space { .. }
            | Command::Monitor
            | Command::Send { .. }
            | Command::Edit { .. }
            | Command::Clipboard { action: None }
            | Command::Welcome
            | Command::Shot {
                target: ShotTarget::Region(_) | ShotTarget::Window(_) | ShotTarget::Scroll(_)
            }
    ) || matches!(&command, Command::Timer { words } if words.is_empty());
    let mut overlay = None;
    if opens_overlay {
        overlay = Lock::claim(OVERLAY)?;
        if overlay.is_none() {
            return Ok(());
        }
    }
    match command {
        Command::Menu => menu::run(overlay),
        Command::Shell { switch } => shell::run(switch),
        Command::WatchShell => crate::shell::watch::run(),
        Command::ServeShell => crate::shell::watch::serve_watched(),
        Command::GivePanelBack => crate::shell::watch::give_panel_back(),
        Command::Session { entry: false } => crate::session::run(),
        Command::Session { entry: true } => {
            print!("{}", crate::session::entry()?);
            Ok(())
        }
        Command::Say { words } => crate::shell::say(&words),
        Command::Record(args) => record::run(args, overlay),
        Command::Shot { target } => match target {
            ShotTarget::Screen(args) => shot::screen(args),
            ShotTarget::Region(args) => shot::region(args, overlay),
            ShotTarget::Window(args) => shot::window(args, overlay),
            ShotTarget::Scroll(args) => scroll::run(args, overlay),
        },
        Command::Color(args) => color::run(&args, overlay),
        Command::Text(args) => text::run(&args, overlay),
        Command::Note => note::run(NoteKind::Note, overlay),
        Command::Snippet => note::run(NoteKind::Snippet, overlay),
        Command::Emoji => emoji::run(overlay),
        Command::Laser { switch } => laser::run(switch),
        Command::Settings => settings::run(),
        Command::Desktop => desktop::run(),
        Command::Install { yes } => install::install(yes),
        Command::Adopt => adopt::run(),
        Command::Uninstall => install::uninstall(),
        Command::Lock => crate::lock::run(),
        Command::LockScreen => crate::lock::show(),
        Command::Sync => sync(),
        Command::Setup { action } => desktop::setup(action),
        Command::Catalogue => catalogue::run(overlay),
        Command::Ruler(args) => ruler::run(&args, overlay),
        Command::Qr(args) => qr::run(&args, overlay),
        Command::Video { video } => video::run(video, overlay),
        Command::Convert { pictures } => convert::run(pictures),
        Command::Space { folder } => space::run(folder),
        Command::Monitor => monitor::run(),
        Command::Awake(args) => monitor::awake(&args),
        Command::StayAwake { seconds } => crate::awake::stay(seconds),
        Command::Send { files } => send::run(files),
        Command::Tool { name, example } => mine::run(name.as_deref(), example, overlay),
        Command::Welcome => welcome::run(overlay),
        Command::Edit { file } => edit::run(file, overlay),
        Command::Timer { words } => timer::run(&words, overlay),
        Command::RingTimer { id } => timer::wait(&id),
        Command::Clipboard { action: None } => clipboard::open(),
        Command::Clipboard {
            action: Some(action),
        } => clipboard::run(action),
        Command::Hotkey { action } => hotkey::run(action),
        Command::Monitors => monitors::run(),
        Command::ServeClipboard { kind } => output::clipboard::serve(kind),
    }
}
