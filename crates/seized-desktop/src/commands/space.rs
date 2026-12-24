use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicU64, Ordering},
    },
};

use desktop_core::space::Folder;
use desktop_ui::space::{self, About, Disk};
use directories::{BaseDirs, UserDirs};
use jiff::Timestamp;

use crate::{
    error::Error,
    scan,
    trash::{self, Trashed},
};

/// Shows what takes the space in a folder, or else in the home folder.
pub fn run(folder: Option<PathBuf>) -> Result<(), Error> {
    let home = BaseDirs::new().ok_or(Error::NoDirectory)?;
    let home = home.home_dir().to_path_buf();
    let root = folder.unwrap_or_else(|| home.clone());
    let root = root.canonicalize().map_err(|source| Error::Open {
        path: root.clone(),
        source,
    })?;
    Ok(space::open(Arc::new(Drive {
        root,
        home,
        found: AtomicU64::new(0),
        trashed: Mutex::default(),
    }))?)
}

struct Drive {
    root: PathBuf,
    home: PathBuf,
    found: AtomicU64,
    trashed: Mutex<HashMap<PathBuf, Trashed>>,
}

impl Disk for Drive {
    fn about(&self) -> About {
        let disk = rustix::fs::statvfs(&self.root).ok();
        let (used, size) = disk.map_or((0, 0), |disk| {
            let used = disk.f_blocks.saturating_sub(disk.f_bfree);
            (used * disk.f_frsize, disk.f_blocks * disk.f_frsize)
        });
        About {
            folder: desktop_core::config::short(&self.root),
            used,
            size,
            now: Timestamp::now().as_second(),
        }
    }

    fn scan(&self) -> Result<Folder, String> {
        scan::scan(&self.root, &self.found).map_err(|error| error.to_string())
    }

    fn found(&self) -> u64 {
        self.found.load(Ordering::Relaxed)
    }

    fn trash(&self, path: &Path) -> Result<(), String> {
        let name = path.display();
        let full = self.root.join(path);
        if !may_go(&full, &self.home) {
            return Err(format!("{name} is needed by your desktop, so it stays"));
        }
        let trashed = trash::put(&full).map_err(|error| format!("{name} stays: {error}"))?;
        let mut all = self.trashed.lock().unwrap_or_else(PoisonError::into_inner);
        all.insert(path.to_path_buf(), trashed);
        Ok(())
    }

    fn restore(&self, path: &Path) -> Result<(), String> {
        let mut all = self.trashed.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(trashed) = all.get(path) else {
            return Ok(());
        };
        let name = path.display();
        let result = trashed.restore();
        result.map_err(|error| format!("{name} stays in the trash: {error}"))?;
        all.remove(path);
        Ok(())
    }
}

/// Whether the computer still works without it. Only things in the home folder,
/// and not the folders that hold settings and programs, or the usual ones.
fn may_go(path: &Path, home: &Path) -> bool {
    let Ok(inside) = path.strip_prefix(home) else {
        return false;
    };
    let names: Vec<_> = inside.iter().map(|name| name.to_string_lossy()).collect();
    let usual = UserDirs::new().is_some_and(|user| {
        let folders = [
            user.desktop_dir(),
            user.document_dir(),
            user.download_dir(),
            user.audio_dir(),
            user.picture_dir(),
            user.video_dir(),
        ];
        folders.contains(&Some(path))
    });
    if usual {
        return false;
    }
    match &names[..] {
        [] => false,
        [first] => !first.starts_with('.'),
        // Programs keep their data here, each in a folder of its own.
        [first, _] => first != ".local" && first != ".config" && first != ".ssh",
        [first, second, rest @ ..] => {
            first != ".ssh" && !(first == ".local" && second == "share" && rest[0] == "Trash")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_desktop_needs_stays() {
        let home = Path::new("/home/me");
        let may = |path: &str| may_go(Path::new(path), home);
        for path in [
            "/home/me",
            "/home/other/film",
            "/etc",
            "/home/me/.config",
            "/home/me/.local/share",
            "/home/me/.config/cosmic",
            "/home/me/.ssh/id",
            "/home/me/.local/share/Trash/files",
        ] {
            assert!(!may(path), "{path}");
        }
        for path in [
            "/home/me/film.mp4",
            "/home/me/work/target",
            "/home/me/.cache/thumbnails",
            "/home/me/.local/share/game",
        ] {
            assert!(may(path), "{path}");
        }
    }
}
