//! The `seized-desktop` command: without arguments it opens the toolbox, and every
//! tool also has a command of its own to bind to a shortcut.

mod apps;
mod autostart;
mod awake;
mod bell;
mod bus;
mod cli;
mod commands;
mod control;
mod convert;
mod disk;
mod error;
mod helper;
mod input;
mod lock;
mod meters;
mod notes;
mod ocr;
mod output;
mod packages;
mod private;
mod qr;
mod recall;
mod scan;
mod secret;
mod send;
mod session;
mod shelf;
mod shell;
mod single;
mod stitch;
mod sync;
mod timers;
mod trash;

use std::{error::Error as _, io::IsTerminal, process::ExitCode};

use clap::Parser;
use desktop_ui::toast::{self, Notice};

use crate::cli::{Cli, ClipboardAction, Command};

fn main() -> ExitCode {
    let cli = Cli::parse();
    let is_helper = matches!(
        cli.command,
        Some(
            Command::ServeClipboard { .. }
                | Command::Clipboard {
                    action: Some(ClipboardAction::Watch)
                }
                | Command::ServeShell
                | Command::Session { .. }
                | Command::LockScreen
        )
    );
    match commands::run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            let top = error.to_string();
            eprintln!("seized-desktop: {top}");
            let mut cause = error.source();
            while let Some(error) = cause {
                eprintln!("  because: {error}");
                cause = error.source();
            }
            // Started with a hotkey, nobody sees the messages above.
            if !is_helper && !std::io::stderr().is_terminal() {
                show(&top);
            }
            ExitCode::FAILURE
        }
    }
}

fn show(message: &str) {
    // There is no other place left to report that this failed too.
    let _ = toast::say(Notice::new("That did not work", message));
}
