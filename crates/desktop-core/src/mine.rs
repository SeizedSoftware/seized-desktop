//! Tools that people make themselves: a small TOML file that names a command.
//! No Rust needed. They show in the menu, and `seized-desktop tool <name>` starts one,
//! so a desktop shortcut can too.
//!
//! ```toml
//! name = "Shout"
//! summary = "Makes the copied text upper case"
//! command = "tr a-z A-Z"
//! input = "clipboard"
//! output = "clipboard"
//! keywords = ["upper", "case"]
//! ```

use std::{
    fs,
    path::{Path, PathBuf},
};

use directories::ProjectDirs;
use serde::Deserialize;

/// What the command gets on its standard input.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Input {
    /// Nothing.
    #[default]
    Nothing,
    /// The copied text.
    Clipboard,
    /// The user drags a box on the frozen screen; the command gets it as PNG.
    Region,
    /// Every monitor, as PNG.
    Screen,
}

/// Where the command's standard output goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Output {
    /// A notice on the screen with its first lines.
    #[default]
    Notice,
    /// The clipboard: a picture when it is PNG, text otherwise.
    Clipboard,
    /// Nowhere.
    Nothing,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MyTool {
    pub name: String,
    #[serde(default)]
    pub summary: String,
    /// Run with `sh -c`.
    pub command: String,
    #[serde(default)]
    pub input: Input,
    #[serde(default)]
    pub output: Output,
    #[serde(default)]
    pub keywords: Vec<String>,
}

impl MyTool {
    /// The words for `seized-desktop tool …`: the name in lower case, spaces as dashes.
    pub fn slug(&self) -> String {
        slug(&self.name)
    }
}

pub fn slug(name: &str) -> String {
    let lower = name.trim().to_lowercase();
    let words = lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty());
    words.collect::<Vec<_>>().join("-")
}

#[derive(Debug, thiserror::Error)]
#[error("{}: {reason}", path.display())]
pub struct MineError {
    pub path: PathBuf,
    pub reason: String,
}

/// `~/.config/seized-desktop/tools`.
pub fn folder() -> Option<PathBuf> {
    ProjectDirs::from("software", "seized", "seized-desktop")
        .map(|dirs| dirs.config_dir().join("tools"))
}

pub fn parse(path: &Path, text: &str) -> Result<MyTool, MineError> {
    let fail = |reason: String| MineError {
        path: path.to_owned(),
        reason,
    };
    let tool: MyTool = toml::from_str(text).map_err(|error| fail(error.message().to_owned()))?;
    if tool.slug().is_empty() {
        return Err(fail("the name needs a letter or a digit".into()));
    }
    if tool.command.trim().is_empty() {
        return Err(fail("the command is empty".into()));
    }
    Ok(tool)
}

/// Every tool in the folder, sorted by name, and the files that could not be read.
pub fn load(folder: &Path) -> (Vec<MyTool>, Vec<MineError>) {
    let mut tools = Vec::new();
    let mut problems = Vec::new();
    let Ok(entries) = fs::read_dir(folder) else {
        return (tools, problems);
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().is_none_or(|extension| extension != "toml") {
            continue;
        }
        let read = fs::read_to_string(&path).map_err(|error| MineError {
            path: path.clone(),
            reason: error.to_string(),
        });
        match read.and_then(|text| parse(&path, &text)) {
            Ok(tool) => tools.push(tool),
            Err(problem) => problems.push(problem),
        }
    }
    tools.sort_by_key(|tool| tool.name.to_lowercase());
    tools.dedup_by_key(|tool| tool.slug());
    (tools, problems)
}

/// The example written by `seized-desktop tool --example`.
pub const EXAMPLE: &str = r#"# A tool of your own. Save files like this in ~/.config/seized-desktop/tools
# and they show in the menu. `seized-desktop tool shout` starts this one.
name = "Shout"
summary = "Makes the copied text upper case"
# Run with sh -c. It gets the input on standard input.
command = "tr '[:lower:]' '[:upper:]'"
# nothing, clipboard (the copied text), region (a box you drag, as PNG) or screen (as PNG)
input = "clipboard"
# notice (shows what it printed), clipboard (copies it) or nothing
output = "clipboard"
keywords = ["upper", "case", "capitals"]
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tool_needs_only_a_name_and_a_command() {
        let tool = parse(
            Path::new("a.toml"),
            "name = \"Say hi\"\ncommand = \"echo hi\"",
        )
        .unwrap();
        assert_eq!(tool.slug(), "say-hi");
        assert_eq!(tool.input, Input::Nothing);
        assert_eq!(tool.output, Output::Notice);
    }

    #[test]
    fn mistakes_name_the_file() {
        let path = Path::new("bad.toml");
        let unknown = parse(path, "name = \"A\"\ncommand = \"x\"\ninput = \"camera\"");
        assert!(unknown.unwrap_err().to_string().starts_with("bad.toml: "));
        assert!(parse(path, "name = \"!!\"\ncommand = \"x\"").is_err());
        assert!(parse(path, "name = \"A\"\ncommand = \" \"").is_err());
        assert!(parse(path, "name = \"A\"\ncommand = \"x\"\ncolour = 1").is_err());
    }

    #[test]
    fn the_example_is_a_working_tool() {
        let tool = parse(Path::new("shout.toml"), EXAMPLE).unwrap();
        assert_eq!(tool.slug(), "shout");
        assert_eq!(
            (tool.input, tool.output),
            (Input::Clipboard, Output::Clipboard)
        );
    }

    #[test]
    fn slugs_keep_letters_and_digits() {
        assert_eq!(slug("  Resize to 50% "), "resize-to-50");
        assert_eq!(slug("Été"), "été");
    }
}
