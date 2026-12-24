use std::{sync::Arc, time::Duration};

use desktop_core::meter::{Awake, Controls};
use desktop_ui::{
    monitor,
    toast::{self, Notice},
};

use crate::{
    awake,
    cli::AwakeArgs,
    error::Error,
    meters::{self, Meters},
};

pub fn run() -> Result<(), Error> {
    Ok(monitor::open(Meters::new(), Arc::new(Switches))?)
}

/// Keeps the screen on, or lets it go off again.
pub fn awake(args: &AwakeArgs) -> Result<(), Error> {
    let notice = if args.off || args.minutes.is_none() && awake::left().is_some() {
        awake::stop()?;
        Notice::new("The screen may go off again", "")
    } else {
        let minutes = args.minutes.unwrap_or(60);
        awake::start(Duration::from_secs(minutes.saturating_mul(60)))?;
        Notice::new(format!("The screen stays on for {minutes} minutes"), "")
    };
    println!("{}", notice.title);
    Ok(toast::say(notice)?)
}

struct Switches;

impl Controls for Switches {
    fn stop(&self, name: &str, force: bool) -> Result<(), String> {
        meters::stop(name, force)
    }

    fn awake(&self) -> Awake {
        awake::left()
    }

    fn keep_awake(&self, time: Awake) -> Result<(), String> {
        let result = match time {
            Some(time) => awake::start(time),
            None => awake::stop(),
        };
        result.map_err(|error| error.to_string())
    }
}
