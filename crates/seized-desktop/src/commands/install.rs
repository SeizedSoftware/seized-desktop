//! Puts Seized Desktop on a computer, and takes it off again. Asks before
//! anything that is more than copying a few files to the user's own folders.

use std::{
    env, fs,
    io::{self, IsTerminal, Write},
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command,
};

use desktop_core::{ShellConfig, Target, files, hotkey::HotkeyStore};
use desktop_hotkeys::CosmicShortcuts;
use directories::BaseDirs;

use super::{clipboard, desktop, hotkey, shell};
use crate::{
    autostart,
    error::Error,
    packages::{self, Manager, Piece},
    shell::watch,
};

const ENTRY: &str = include_str!("../../../../packaging/seized-desktop.desktop");
const ICON: &[u8] = include_bytes!("../../../../packaging/seized-desktop.svg");
/// The licences that come beside the program.
const PAPERS: [&str; 3] = ["LICENSE", "THIRD-PARTY.txt", "IBM-Plex-Mono-OFL.txt"];

/// How much works on a desktop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fit {
    Everything,
    /// The tools, without the bar and the home around them.
    Tools,
    /// The windows open, and screenshots likely fail.
    Some,
    Nothing,
}

/// `desktop` and `session` are what `$XDG_CURRENT_DESKTOP` and
/// `$XDG_SESSION_TYPE` say.
fn fit(desktop: &str, session: &str) -> Fit {
    const TOOLS: [&str; 6] = ["sway", "hyprland", "niri", "river", "labwc", "wayfire"];
    if session == "x11" {
        return Fit::Nothing;
    }
    let desktop = desktop.to_lowercase();
    let mut names = desktop.split(':');
    names.find_map(fit_of(&TOOLS)).unwrap_or(Fit::Nothing)
}

fn fit_of<'a>(tools: &'a [&str]) -> impl Fn(&str) -> Option<Fit> + 'a {
    move |name| match name {
        "cosmic" => Some(Fit::Everything),
        "kde" => Some(Fit::Some),
        name if tools.contains(&name) => Some(Fit::Tools),
        _ => None,
    }
}

struct Places {
    program: PathBuf,
    entry: PathBuf,
    icon: PathBuf,
    papers: PathBuf,
}

impl Places {
    fn find() -> Result<Self, Error> {
        let folders =
            BaseDirs::new().ok_or_else(|| Error::Said("there is no home folder".into()))?;
        let data = folders.data_dir();
        Ok(Self {
            program: folders.home_dir().join(".local/bin/seized-desktop"),
            entry: data.join("applications/seized-desktop.desktop"),
            icon: data.join("icons/hicolor/scalable/apps/seized-desktop.svg"),
            papers: data.join("doc/seized-desktop"),
        })
    }
}

pub fn install(yes: bool) -> Result<(), Error> {
    if rustix::process::geteuid().is_root() {
        return Err(Error::Said(
            "install it as yourself, without sudo: it goes in your own folders".into(),
        ));
    }
    let variable = |name| env::var(name).unwrap_or_default();
    let fit = fit(
        &variable("XDG_CURRENT_DESKTOP"),
        &variable("XDG_SESSION_TYPE"),
    );
    match fit {
        Fit::Everything => {}
        Fit::Tools => println!(
            "On this desktop you get the tools. The bar and the home that replace your panel need \
             COSMIC.\nNobody has tried this desktop yet, so something may not work.\n"
        ),
        Fit::Some => println!(
            "On KDE Plasma the windows open, but screenshots likely fail.\n{}\n",
            way_to_cosmic()
        ),
        Fit::Nothing => {
            println!(
                "Seized Desktop does not work on the desktop you use now. It needs COSMIC.\n{}\n",
                way_to_cosmic()
            );
            if !ask("Install it already, for when you use COSMIC?", false, yes) {
                println!("Nothing was installed.");
                return Ok(());
            }
        }
    }
    let places = Places::find()?;
    let was_on = watch::is_running();
    if was_on {
        watch::stop()?;
    }
    copy(&places).map_err(Error::Install)?;
    println!("Installed in {}", places.program.display());
    move_hotkeys(&places.program);
    if clipboard::is_on() {
        // The helper of an older copy goes on until somebody stops it.
        clipboard::stop_helper()?;
        run_installed(&places.program, &["clipboard", "on"]);
    }
    offer_packages(yes);
    let wants_shell = was_on
        || fit == Fit::Everything
            && ask(
                "Put our bar and home in place of COSMIC's panel, dock and launcher?",
                true,
                yes,
            );
    if wants_shell {
        // From its new place, which is the one to start at each login.
        if !run_installed(&places.program, &["shell", "on"]) {
            return Err(Error::Said(
                "it is installed, but the bar did not start; COSMIC's panel is still there".into(),
            ));
        }
        println!("\nReady. Press the Super key to open the home.");
    } else {
        println!("\nReady. Open Seized Desktop from your programs.");
    }
    println!(
        "To take it off again: {} uninstall",
        places.program.display()
    );
    Ok(())
}

fn run_installed(program: &Path, arguments: &[&str]) -> bool {
    let status = Command::new(program).args(arguments).status();
    status.is_ok_and(|status| status.success())
}

fn copy(places: &Places) -> io::Result<()> {
    let program = env::current_exe()?;
    if program != places.program {
        files::replace(&places.program, &fs::read(&program)?)?;
        fs::set_permissions(&places.program, fs::Permissions::from_mode(0o755))?;
    }
    files::replace(&places.entry, entry(&places.program).as_bytes())?;
    files::replace(&places.icon, ICON)?;
    let beside = program.parent().unwrap_or(Path::new("."));
    for paper in PAPERS {
        // A build of your own has none beside it.
        if let Ok(words) = fs::read(beside.join(paper)) {
            files::replace(&places.papers.join(paper), &words)?;
        }
    }
    Ok(())
}

/// Those that the user has start the program that is installed now. They may
/// name an older copy somewhere else.
fn move_hotkeys(program: &Path) {
    // Only COSMIC keeps hotkeys for us.
    let Ok(mut hotkeys) = CosmicShortcuts::open(program) else {
        return;
    };
    for target in Target::all() {
        if let Some(hotkey) = hotkeys.get(target)
            && let Err(problem) = hotkeys.set(target, &hotkey)
        {
            println!("{hotkey} still starts the older version: {problem}");
        }
    }
}

/// With the whole path, as `~/.local/bin` is not where every desktop looks.
fn entry(program: &Path) -> String {
    let start = format!("Exec={}", autostart::quoted(program));
    ENTRY.replace("Exec=seized-desktop", &start)
}

/// Goes on without them when that fails: each only adds something.
fn offer_packages(yes: bool) {
    let has_video = desktop_record::check(desktop_record::Format::Mp4).is_ok();
    let wanted = [
        (Piece::Video, has_video, "recording the screen as MP4"),
        (
            Piece::Text,
            packages::is_there("tesseract"),
            "copying text from the screen",
        ),
    ];
    let missing = || wanted.iter().filter(|(_, is_there, _)| !is_there);
    if missing().next().is_none() {
        return;
    }
    let adds = |pieces: &[&(Piece, bool, &'static str)]| {
        let adds: Vec<_> = pieces.iter().map(|(.., adds)| *adds).collect();
        adds.join(" and ")
    };
    let manager = Manager::find();
    let has_packages = |piece| manager.is_some_and(|manager| !manager.packages(piece).is_empty());
    let (known, unknown): (Vec<_>, Vec<_>) =
        missing().partition(|(piece, ..)| has_packages(*piece));
    if !unknown.is_empty() {
        println!("Does not work here yet: {}.", adds(&unknown));
    }
    let Some(manager) = manager.filter(|_| !known.is_empty()) else {
        return;
    };
    let names = known
        .iter()
        .flat_map(|(piece, ..)| manager.packages(*piece));
    let names: Vec<_> = names.copied().collect();
    let command = format!("{} {}", manager.install(), names.join(" "));
    println!("\nFor {}:\n  {command}", adds(&known));
    // It asks for a password, so there has to be somebody.
    let can_ask = io::stdin().is_terminal() || yes;
    if !can_ask || !ask("Run that now?", true, yes) {
        return;
    }
    let mut words = command.split_whitespace();
    let done = words
        .next()
        .and_then(|program| Command::new(program).args(words).status().ok());
    if !done.is_some_and(|status| status.success()) {
        println!("That did not work. Everything else does; run the command above to try again.");
    }
}

/// Without somebody to answer, it is `usual`.
fn ask(question: &str, usual: bool, yes: bool) -> bool {
    if yes || !io::stdin().is_terminal() {
        return yes || usual;
    }
    print!("{question} [{}] ", if usual { "Y/n" } else { "y/N" });
    let _ = io::stdout().flush();
    let mut answer = String::new();
    match io::stdin().read_line(&mut answer) {
        // The end of the input is no answer.
        Ok(0) | Err(_) => false,
        Ok(_) => means(&answer, usual),
    }
}

fn means(answer: &str, usual: bool) -> bool {
    match answer.trim().to_lowercase().as_str() {
        "" => usual,
        answer => ["y", "yes"].contains(&answer),
    }
}

fn way_to_cosmic() -> String {
    if packages::is_there("cosmic-session") {
        return "COSMIC is on this computer: log out, and pick COSMIC on the login screen.".into();
    }
    let about = fs::read_to_string("/etc/os-release").unwrap_or_default();
    way_from(&about).into()
}

/// By what the system says it is, in `/etc/os-release`.
fn way_from(about: &str) -> &'static str {
    let mut names = about
        .lines()
        .filter_map(|line| line.strip_prefix("ID=").or(line.strip_prefix("ID_LIKE=")))
        .flat_map(|names| names.trim_matches('"').split_whitespace());
    names
        .find_map(|name| match name {
            "pop" => Some("Pop!_OS has it from version 24.04 on: https://system76.com/cosmic"),
            "fedora" => Some(
                "Get it with: sudo dnf install @cosmic-desktop-environment\nThen log out, and pick \
                 COSMIC on the login screen.",
            ),
            "arch" => Some(
                "Get it with: sudo pacman -S cosmic\nThen log out, and pick COSMIC on the login \
                 screen.",
            ),
            _ => None,
        })
        .unwrap_or("The easiest way to get it is Pop!_OS 24.04: https://system76.com/cosmic")
}

/// Goes on after a failure, so one thing that stays does not keep the rest.
/// Gives the first one.
pub fn uninstall() -> Result<(), Error> {
    let places = Places::find()?;
    let mut results = vec![shell::turn_off(), clipboard::turn_off()];
    // COSMIC gets everything back that a setup changed. What the user arranged
    // stays in its file.
    results.push(desktop::follow(&ShellConfig::default()));
    let mut hotkeys = hotkey::store();
    for target in Target::all() {
        if hotkeys.get(target).is_some() {
            results.push(hotkeys.clear(target).map_err(Error::Said));
        }
    }
    for file in [&places.entry, &places.icon, &places.program] {
        results.push(gone(fs::remove_file(file)));
    }
    results.push(gone(fs::remove_dir_all(&places.papers)));
    results.into_iter().collect::<Result<(), _>>()?;
    println!(
        "Seized Desktop is gone, and COSMIC is as it was. Your notes and settings are still in\n\
         ~/.local/share/seized-desktop and ~/.config/seized-desktop."
    );
    Ok(())
}

fn gone(result: io::Result<()>) -> Result<(), Error> {
    match result {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(Error::Install(error)),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_knows_where_it_works() {
        for (desktop, session, expected) in [
            ("COSMIC", "wayland", Fit::Everything),
            ("pop:COSMIC", "wayland", Fit::Everything),
            ("sway", "wayland", Fit::Tools),
            ("Hyprland", "wayland", Fit::Tools),
            ("KDE", "wayland", Fit::Some),
            ("KDE", "x11", Fit::Nothing),
            ("ubuntu:GNOME", "wayland", Fit::Nothing),
            ("", "tty", Fit::Nothing),
        ] {
            assert_eq!(fit(desktop, session), expected, "{desktop} {session}");
        }
    }

    #[test]
    fn it_knows_how_to_get_cosmic() {
        assert!(way_from("ID=fedora\n").contains("dnf"));
        assert!(way_from("NAME=x\nID=endeavouros\nID_LIKE=arch\n").contains("pacman"));
        // Ubuntu has none of its own, and Pop!_OS says it is like Ubuntu.
        assert!(way_from("ID=pop\nID_LIKE=\"ubuntu debian\"\n").contains("from version"));
        assert!(way_from("ID=ubuntu\nID_LIKE=debian\n").contains("easiest"));
    }

    #[test]
    fn only_a_clear_yes_is_one() {
        assert!(means("\n", true) && !means("\n", false));
        assert!(means("Y\n", false) && means("yes", false));
        assert!(!means("n\n", true) && !means("what?\n", true));
    }

    #[test]
    fn the_entry_starts_the_program_that_was_installed() {
        let entry = entry(Path::new("/home/kim/.local/bin/seized-desktop"));
        assert!(entry.contains("\nExec=\"/home/kim/.local/bin/seized-desktop\"\n"));
    }
}
