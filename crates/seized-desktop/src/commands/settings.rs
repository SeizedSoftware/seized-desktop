use desktop_core::{Config, settings::SettingsStore};
use desktop_ui::settings;

use super::{clipboard, hotkey};
use crate::{error::Error, ocr};

pub fn run() -> Result<(), Error> {
    // With a file that cannot be read there is nothing to show or to change.
    let config = Config::load()?;
    Ok(settings::open(Box::new(File(config)), hotkey::store())?)
}

struct File(Config);

impl SettingsStore for File {
    fn config(&self) -> Config {
        self.0.clone()
    }

    fn save(&mut self, config: &Config) -> Result<(), String> {
        config.save().map_err(|error| error.to_string())?;
        self.0 = config.clone();
        Ok(())
    }

    fn languages(&self) -> Vec<String> {
        // Without Tesseract there is nothing to choose.
        ocr::installed().unwrap_or_default()
    }

    fn keeps_clipboard(&self) -> bool {
        clipboard::is_on()
    }

    fn keep_clipboard(&mut self, keep: bool) -> Result<(), String> {
        let result = if keep {
            clipboard::turn_on()
        } else {
            clipboard::turn_off()
        };
        result.map_err(|error| error.to_string())
    }

    fn shows_laser(&self) -> bool {
        super::laser::is_on()
    }

    fn show_laser(&mut self, show: bool) -> Result<(), String> {
        super::laser::switch(show)
    }
}
