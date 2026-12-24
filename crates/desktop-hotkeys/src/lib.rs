//! Registers Seized Desktop's hotkeys with the desktop.
//!
//! Wayland programs cannot listen for keys while another window has focus,
//! and COSMIC does not offer the portal for it. So Seized Desktop adds itself to the
//! user's custom shortcuts, the same list COSMIC Settings edits. See
//! `docs/adr/0005-hotkeys-in-cosmic.md`.

mod document;
mod error;

use std::{
    fs,
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
};

use desktop_core::hotkey::{Hotkey, HotkeyStore, Target};
use directories::BaseDirs;

use self::document::Document;
pub use self::error::HotkeyStoreError;

const FOLDER: &str = "cosmic/com.system76.CosmicSettings.Shortcuts/v1";

/// The shortcuts of the COSMIC desktop.
pub struct CosmicShortcuts {
    /// The user's own shortcuts, which Seized Desktop edits.
    custom: PathBuf,
    /// COSMIC's built-in shortcuts, which Seized Desktop only reads.
    defaults: PathBuf,
    /// The program a hotkey starts.
    program: String,
}

impl CosmicShortcuts {
    /// `program` is the path of the `seized-desktop` binary that hotkeys will start.
    pub fn open(program: &Path) -> Result<Self, HotkeyStoreError> {
        let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
        if !desktop.split(':').any(|name| name == "COSMIC") {
            return Err(HotkeyStoreError::NotCosmic);
        }
        let user = BaseDirs::new()
            .ok_or(HotkeyStoreError::NoHome)?
            .config_dir()
            .join(FOLDER);
        let own_defaults = user.join("defaults");
        Ok(Self {
            custom: user.join("custom"),
            defaults: if own_defaults.exists() {
                own_defaults
            } else {
                Path::new("/usr/share").join(FOLDER).join("defaults")
            },
            program: program
                .to_str()
                .ok_or(HotkeyStoreError::ProgramPath)?
                .to_owned(),
        })
    }

    pub fn find(&self, target: Target) -> Result<Option<Hotkey>, HotkeyStoreError> {
        Ok(read(&self.custom)?.find(target))
    }

    /// Refuses a combination that something else uses.
    pub fn assign(&self, target: Target, hotkey: &Hotkey) -> Result<(), HotkeyStoreError> {
        let custom = read(&self.custom)?.remove(target);
        if let Some(user) = custom.user_of(hotkey) {
            return Err(taken(hotkey, user));
        }
        // A built-in shortcut counts, unless the user turned it off.
        if !custom.turns_off(hotkey)
            && let Some(user) = read(&self.defaults)?.user_of(hotkey)
        {
            return Err(taken(hotkey, user));
        }
        self.add(&custom, target, hotkey)
    }

    /// Like [`Self::assign`], but takes the combination away from whatever uses
    /// it now, and returns what that was.
    pub fn take_over(
        &self,
        target: Target,
        hotkey: &Hotkey,
    ) -> Result<Option<String>, HotkeyStoreError> {
        let custom = read(&self.custom)?.remove(target);
        let previous = match custom.user_of(hotkey) {
            None if !custom.turns_off(hotkey) => read(&self.defaults)?.user_of(hotkey),
            user => user,
        };
        self.add(&custom, target, hotkey)?;
        Ok(previous)
    }

    fn add(
        &self,
        custom: &Document,
        target: Target,
        hotkey: &Hotkey,
    ) -> Result<(), HotkeyStoreError> {
        let command = command(&self.program, target);
        write(&self.custom, &custom.add(hotkey, &command, target.name()))
    }

    pub fn remove(&self, target: Target) -> Result<(), HotkeyStoreError> {
        let custom = read(&self.custom)?;
        if custom.find(target).is_none() {
            return Ok(());
        }
        write(&self.custom, &custom.remove(target))
    }
}

impl HotkeyStore for CosmicShortcuts {
    fn get(&self, target: Target) -> Option<Hotkey> {
        self.find(target).ok().flatten()
    }

    fn set(&mut self, target: Target, hotkey: &Hotkey) -> Result<(), String> {
        self.assign(target, hotkey).map_err(|e| e.to_string())
    }

    fn clear(&mut self, target: Target) -> Result<(), String> {
        self.remove(target).map_err(|e| e.to_string())
    }
}

fn taken(hotkey: &Hotkey, user: String) -> HotkeyStoreError {
    HotkeyStoreError::Taken {
        hotkey: hotkey.to_string(),
        user,
    }
}

/// COSMIC runs the command in a shell, so an unusual path is quoted.
fn command(program: &str, target: Target) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || "/._-".contains(c);
    let program = if program.chars().all(plain) {
        program.to_owned()
    } else {
        format!("'{}'", program.replace('\'', r"'\''"))
    };
    format!("{program} {}", target.arguments())
        .trim_end()
        .to_owned()
}

/// A missing file means no shortcuts.
fn read(path: &Path) -> Result<Document, HotkeyStoreError> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => String::new(),
        Err(source) => {
            return Err(HotkeyStoreError::Read {
                path: path.to_path_buf(),
                source,
            });
        }
    };
    Document::parse(text).ok_or_else(|| HotkeyStoreError::Format {
        path: path.to_path_buf(),
    })
}

fn write(path: &Path, document: &Document) -> Result<(), HotkeyStoreError> {
    replace(path, document.text()).map_err(|source| HotkeyStoreError::Write {
        path: path.to_path_buf(),
        source,
    })
}

/// Swaps the file in one step, so COSMIC never reads half of it and a crash
/// cannot lose the user's shortcuts.
fn replace(path: &Path, text: &str) -> std::io::Result<()> {
    let folder = path.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(folder)?;
    // COSMIC skips files with this name while watching the folder.
    let temporary = folder.join(format!(
        ".atomicwrite-seized-desktop-{}",
        std::process::id()
    ));
    let result = (|| {
        let mut file = fs::File::create(&temporary)?;
        if let Ok(existing) = fs::metadata(path) {
            file.set_permissions(existing.permissions())?;
        }
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        fs::rename(&temporary, path)
    })();
    if result.is_err() {
        // Best effort: the error that matters is the first one.
        let _ = fs::remove_file(&temporary);
    }
    result
}

#[cfg(test)]
mod tests {
    use desktop_core::ToolId;

    use super::*;

    const REGION: Target = Target::Tool(ToolId::CaptureRegion);

    #[test]
    fn taking_over_replaces_only_that_combination() {
        let folder = Folder::new("take-over");
        let shortcuts = folder.shortcuts(
            r#"{ (modifiers: [Ctrl, Alt], key: "s"): System(Screenshot), (modifiers: [Alt], key: "s"): Close, }"#,
        );
        let hotkey = "Ctrl+Alt+S".parse().unwrap();
        assert!(shortcuts.assign(REGION, &hotkey).is_err());
        let previous = shortcuts.take_over(REGION, &hotkey).unwrap();
        assert_eq!(previous.as_deref(), Some("System(Screenshot)"));
        assert_eq!(shortcuts.find(REGION).unwrap(), Some(hotkey));
        let text = fs::read_to_string(&shortcuts.custom).unwrap();
        assert!(
            !text.contains("Screenshot)")
                && text.contains(r#"(modifiers: [Alt], key: "s"): Close"#)
        );

        // A built-in shortcut is overruled, not edited.
        let previous = shortcuts.take_over(Target::Menu, &"Super+I".parse().unwrap());
        assert_eq!(previous.unwrap().as_deref(), Some("Focus(In)"));
    }

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let path =
                std::env::temp_dir().join(format!("seized-desktop-{name}-{}", std::process::id()));
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        fn shortcuts(&self, custom: &str) -> CosmicShortcuts {
            fs::write(self.0.join("custom"), custom).unwrap();
            let defaults = r#"{ (modifiers: [Super], key: "i"): Focus(In), }"#;
            fs::write(self.0.join("defaults"), defaults).unwrap();
            CosmicShortcuts {
                custom: self.0.join("custom"),
                defaults: self.0.join("defaults"),
                program: "/opt/my tools/seized-desktop".into(),
            }
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn key(text: &str) -> Hotkey {
        text.parse().unwrap()
    }

    #[test]
    fn setting_changing_and_clearing_leaves_other_shortcuts_alone() {
        let folder = Folder::new("round-trip");
        let before =
            "{\n    (\n        modifiers: [Alt],\n        key: \"q\",\n    ): Close, // mine\n}\n";
        let shortcuts = folder.shortcuts(before);
        shortcuts.assign(Target::Menu, &key("Super+F1")).unwrap();
        shortcuts.assign(REGION, &key("Super+F2")).unwrap();
        shortcuts.assign(Target::Menu, &key("Super+F3")).unwrap();
        assert_eq!(shortcuts.find(Target::Menu).unwrap(), Some(key("Super+F3")));
        assert_eq!(shortcuts.find(REGION).unwrap(), Some(key("Super+F2")));

        shortcuts.remove(Target::Menu).unwrap();
        shortcuts.remove(REGION).unwrap();
        let after = fs::read_to_string(&shortcuts.custom).unwrap();
        assert_eq!(after, before);
    }

    #[test]
    fn refuses_a_combination_that_is_in_use() {
        let folder = Folder::new("taken");
        let custom = r#"{ (modifiers: [Shift, Super], key: "S"): Spawn("deck ssh") }"#;
        let shortcuts = folder.shortcuts(custom);
        for (hotkey, user) in [("Super+Shift+S", "deck ssh"), ("Super+I", "Focus(In)")] {
            let error = shortcuts.assign(Target::Menu, &key(hotkey)).unwrap_err();
            assert!(error.to_string().contains(user), "{error}");
        }
        assert_eq!(fs::read_to_string(&shortcuts.custom).unwrap(), custom);
    }

    #[test]
    fn a_built_in_shortcut_that_was_turned_off_is_free() {
        let folder = Folder::new("disabled");
        let shortcuts = folder.shortcuts(r#"{ (modifiers: [Super], key: "i"): Disable }"#);
        shortcuts.assign(Target::Menu, &key("Super+I")).unwrap();
        assert_eq!(shortcuts.find(Target::Menu).unwrap(), Some(key("Super+I")));
    }

    #[test]
    fn a_path_with_spaces_is_quoted_for_the_shell() {
        assert_eq!(
            command("/opt/my tools/seized-desktop", REGION),
            "'/opt/my tools/seized-desktop' shot region"
        );
        assert_eq!(
            command("/bin/seized-desktop", Target::Menu),
            "/bin/seized-desktop"
        );
    }
}
