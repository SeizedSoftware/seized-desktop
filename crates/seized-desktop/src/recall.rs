//! Remembers which region the last screenshot was of, to offer it again.

use std::{fs, io, path::PathBuf};

use desktop_core::{Area, desktop::Monitor};
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};

/// In the monitor's own pixels.
#[derive(Debug, Serialize, Deserialize)]
struct Region {
    monitor: String,
    x: u32,
    y: u32,
    width: u32,
    height: u32,
}

/// The last region, with the position of its monitor. `None` when there is
/// none, or when that monitor is not connected.
pub fn last(monitors: &[Monitor]) -> Option<(usize, Area)> {
    find(&fs::read_to_string(path()?).ok()?, monitors)
}

/// Failing is not worth losing a screenshot for, so it goes unnoticed.
pub fn remember(monitor: &Monitor, area: Area) {
    let write = || {
        let path = path().ok_or(io::ErrorKind::NotFound)?;
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        fs::write(path, describe(monitor, area)?)
    };
    let _: io::Result<()> = write();
}

fn path() -> Option<PathBuf> {
    let folders = ProjectDirs::from("software", "seized", "seized-desktop")?;
    let folder = folders.state_dir().unwrap_or_else(|| folders.data_dir());
    Some(folder.join("region.toml"))
}

fn find(text: &str, monitors: &[Monitor]) -> Option<(usize, Area)> {
    let region: Region = toml::from_str(text).ok()?;
    let index = monitors
        .iter()
        .position(|monitor| monitor.name == region.monitor)?;
    let Region {
        x,
        y,
        width,
        height,
        ..
    } = region;
    let area = Area {
        x,
        y,
        width,
        height,
    };
    (width > 0 && height > 0).then_some((index, area))
}

fn describe(monitor: &Monitor, area: Area) -> io::Result<String> {
    let region = Region {
        monitor: monitor.name.clone(),
        x: area.x,
        y: area.y,
        width: area.width,
        height: area.height,
    };
    toml::to_string(&region).map_err(io::Error::other)
}

#[cfg(test)]
mod tests {
    use desktop_core::{Rect, Size};

    use super::*;

    #[test]
    fn a_region_is_found_back_on_its_own_monitor() {
        let monitor = |name: &str| Monitor {
            name: name.into(),
            area: Rect::new(0, 0, 100, 80),
            resolution: Size::new(100, 80),
        };
        let area = Area {
            x: 1,
            y: 2,
            width: 30,
            height: 40,
        };
        let text = describe(&monitor("DP-1"), area).unwrap();
        let both = [monitor("eDP-1"), monitor("DP-1")];
        assert_eq!(find(&text, &both), Some((1, area)));
        assert_eq!(find(&text, &both[..1]), None);
        assert_eq!(find("not a region", &both), None);
    }
}
