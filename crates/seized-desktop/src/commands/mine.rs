//! Tools people make themselves, from a small file. See `desktop_core::mine`.

use std::{
    fs,
    io::{Read, Write},
    process::{Command, Stdio},
    thread,
};

use desktop_capture::Capturer;
use desktop_core::mine::{self, Input, MyTool, Output};
use desktop_ui::{
    region::{self, Purpose, Selection},
    toast::{self, Notice},
};

use crate::{
    error::Error,
    input,
    output::{clipboard, png},
    single::Lock,
};

/// What a command may print before the rest is cut off.
const MOST: u64 = 64 * 1024 * 1024;

/// Every tool there is, and why some files are not tools.
pub fn load() -> Vec<MyTool> {
    mine::folder().map_or_else(Vec::new, |folder| mine::load(&folder).0)
}

/// `seized-desktop tool`: lists the tools, writes the example, or starts one.
pub fn run(name: Option<&str>, example: bool, overlay: Option<Lock>) -> Result<(), Error> {
    let folder = mine::folder().ok_or_else(|| Error::Said("there is no home folder".into()))?;
    if example {
        let path = folder.join("shout.toml");
        if path.exists() {
            return Err(Error::Said(format!("{} is there already", path.display())));
        }
        fs::create_dir_all(&folder).map_err(|source| Error::Save {
            path: folder.clone(),
            source,
        })?;
        fs::write(&path, mine::EXAMPLE).map_err(|source| Error::Save {
            path: path.clone(),
            source,
        })?;
        println!(
            "Wrote {}. Try it: copy some text, then run `seized-desktop tool shout`.",
            path.display()
        );
        return Ok(());
    }
    let (tools, problems) = mine::load(&folder);
    let Some(name) = name else {
        println!("Your tools, from {}:", folder.display());
        for tool in &tools {
            println!("  {:<20} {}", tool.slug(), tool.summary);
        }
        if tools.is_empty() {
            println!("  none yet; `seized-desktop tool --example` writes one to start from");
        }
        for problem in problems {
            eprintln!("Not a tool: {problem}");
        }
        return Ok(());
    };
    let wanted = mine::slug(name);
    let tool = tools.into_iter().find(|tool| tool.slug() == wanted);
    let tool = tool.ok_or_else(|| Error::Said(format!("there is no tool called {name}")))?;
    start(&tool, overlay)
}

/// Gets the input, runs the command and delivers what it printed.
pub fn start(tool: &MyTool, overlay: Option<Lock>) -> Result<(), Error> {
    let given = match tool.input {
        Input::Nothing => Vec::new(),
        Input::Clipboard => input::copied_text().into_bytes(),
        Input::Screen => png::encode(&Capturer::connect()?.capture_all()?)?,
        Input::Region => {
            let mut frozen = Capturer::connect()?.freeze()?;
            let monitors = frozen.monitors();
            let Some(Selection { monitor, area, .. }) =
                region::select(&monitors, Purpose::Run, None)?
            else {
                return Ok(());
            };
            let frame = frozen.frame(monitor)?.crop(area)?;
            png::encode(&frame)?
        }
    };
    drop(overlay);
    let ran = execute(&tool.command, given);
    let (printed, problem) = match ran {
        Ok(ran) => ran,
        Err(error) => (Vec::new(), Some(error.to_string())),
    };
    if let Some(problem) = problem {
        return Ok(toast::say(Notice::new(
            format!("{} failed", tool.name),
            &problem,
        ))?);
    }
    match tool.output {
        Output::Nothing => Ok(()),
        Output::Clipboard if printed.starts_with(b"\x89PNG") => {
            clipboard::copy_png(&printed)?;
            Ok(toast::say(Notice::new(
                format!("{}: picture copied", tool.name),
                "",
            ))?)
        }
        Output::Clipboard => {
            let text = String::from_utf8_lossy(&printed);
            clipboard::copy_text(text.trim_end_matches('\n'))?;
            Ok(toast::say(Notice::new(
                format!("{}: copied", tool.name),
                &text,
            ))?)
        }
        Output::Notice => {
            let text = String::from_utf8_lossy(&printed);
            Ok(toast::say(Notice::new(tool.name.clone(), &text))?)
        }
    }
}

/// What it printed, and what went wrong if it failed.
fn execute(command: &str, given: Vec<u8>) -> std::io::Result<(Vec<u8>, Option<String>)> {
    let home = directories::BaseDirs::new().map(|dirs| dirs.home_dir().to_owned());
    let mut child = Command::new("sh")
        .args(["-c", command])
        .current_dir(home.unwrap_or_else(|| "/".into()))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    // Written on the side, so a command that prints before it reads cannot hang.
    let stdin = child.stdin.take();
    let writer = thread::spawn(move || {
        if let Some(mut stdin) = stdin {
            let _ = stdin.write_all(&given);
        }
    });
    // Read on the side too, so a command that complains a lot cannot hang.
    let stderr = child.stderr.take();
    let complaints = thread::spawn(move || {
        let mut complaint = String::new();
        if let Some(stderr) = stderr {
            let _ = stderr.take(64 * 1024).read_to_string(&mut complaint);
        }
        complaint
    });
    let mut printed = Vec::new();
    if let Some(stdout) = child.stdout.take() {
        stdout.take(MOST).read_to_end(&mut printed)?;
    }
    let status = child.wait()?;
    let _ = writer.join();
    let complaint = complaints.join().unwrap_or_default();
    if status.success() {
        return Ok((printed, None));
    }
    let reason = complaint.lines().find(|line| !line.trim().is_empty());
    let reason = reason.map_or_else(|| status.to_string(), str::to_owned);
    Ok((printed, Some(reason)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_gets_its_input_and_its_output_comes_back() {
        let (printed, problem) = execute("tr a-z A-Z", b"hello".to_vec()).unwrap();
        assert_eq!((printed.as_slice(), problem), (b"HELLO".as_slice(), None));
    }

    #[test]
    fn a_failing_command_says_why() {
        let (_, problem) = execute("echo 'no such file' >&2; exit 3", Vec::new()).unwrap();
        assert_eq!(problem.as_deref(), Some("no such file"));
        let (_, problem) = execute("exit 4", Vec::new()).unwrap();
        assert!(problem.unwrap().contains('4'));
    }
}
