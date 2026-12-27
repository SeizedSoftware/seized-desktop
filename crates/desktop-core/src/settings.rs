//! Everything the settings window can change.

use crate::Config;

/// Where settings are kept. Failures come with a message for the user.
pub trait SettingsStore {
    fn config(&self) -> Config;
    fn save(&mut self, config: &Config) -> Result<(), String>;
    /// The languages that text can be read in, such as `eng`.
    fn languages(&self) -> Vec<String>;
    fn keeps_clipboard(&self) -> bool;
    /// Turning it off also forgets what was copied.
    fn keep_clipboard(&mut self, keep: bool) -> Result<(), String>;
    /// Whether the laser pointer shows now.
    fn shows_laser(&self) -> bool {
        false
    }
    fn show_laser(&mut self, _show: bool) -> Result<(), String> {
        Err("The laser pointer cannot be turned on from here".into())
    }
}
