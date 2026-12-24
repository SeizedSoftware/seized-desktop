//! Measures everything in a folder, without leaving its disk.

use std::{
    collections::{HashSet, VecDeque},
    fs, io,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
    sync::{
        Condvar, Mutex, PoisonError,
        atomic::{AtomicU64, Ordering},
    },
    thread,
};

use desktop_core::space::{File, Folder, SHOWN_FROM};

/// Waiting for the disk takes most of the time.
const WORKERS: usize = 12;

struct Raw {
    parent: usize,
    folder: Folder,
}

#[derive(Default)]
struct Queue {
    waiting: VecDeque<(usize, PathBuf)>,
    /// Folders that are waiting or being read.
    open: usize,
}

/// Counts the bytes it has found in `found` meanwhile. What cannot be read is
/// left out.
pub fn scan(root: &Path, found: &AtomicU64) -> io::Result<Folder> {
    let disk = fs::metadata(root)?.dev();
    let raws = Mutex::new(vec![Raw {
        parent: 0,
        folder: Folder::default(),
    }]);
    let queue = Mutex::new(Queue {
        waiting: VecDeque::from([(0, root.to_path_buf())]),
        open: 1,
    });
    let changed = Condvar::new();
    // Files with more than one name count once.
    let linked = Mutex::new(HashSet::new());

    thread::scope(|scope| {
        for _ in 0..WORKERS {
            scope.spawn(|| {
                while let Some((id, path)) = next(&queue, &changed) {
                    let (folder, inside) = read(&path, disk, &linked);
                    found.fetch_add(folder.bytes, Ordering::Relaxed);
                    let mut raws = raws.lock().unwrap_or_else(PoisonError::into_inner);
                    let name = std::mem::take(&mut raws[id].folder.name);
                    raws[id].folder = Folder { name, ..folder };
                    let first = raws.len();
                    raws.extend(inside.iter().map(|(name, _)| Raw {
                        parent: id,
                        folder: Folder {
                            name: name.clone(),
                            ..Folder::default()
                        },
                    }));
                    drop(raws);
                    let mut queue = queue.lock().unwrap_or_else(PoisonError::into_inner);
                    queue.open += inside.len();
                    queue.open -= 1;
                    let paths = inside.into_iter().map(|(_, path)| path);
                    queue.waiting.extend((first..).zip(paths));
                    changed.notify_all();
                }
            });
        }
    });

    // A folder always comes after the one it is in.
    let mut raws = raws.into_inner().unwrap_or_else(PoisonError::into_inner);
    while let Some(Raw { parent, folder }) = raws.pop() {
        let Some(above) = raws.get_mut(parent) else {
            return Ok(folder);
        };
        above.folder.bytes += folder.bytes;
        above.folder.changed = above.folder.changed.max(folder.changed);
        above.folder.folders.push(folder);
    }
    Ok(Folder::default())
}

fn next(queue: &Mutex<Queue>, changed: &Condvar) -> Option<(usize, PathBuf)> {
    let mut queue = queue.lock().unwrap_or_else(PoisonError::into_inner);
    loop {
        // The last one first, which keeps the queue short.
        if let Some(next) = queue.waiting.pop_back() {
            return Some(next);
        }
        if queue.open == 0 {
            return None;
        }
        queue = changed.wait(queue).unwrap_or_else(PoisonError::into_inner);
    }
}

type Inside = Vec<(String, PathBuf)>;

fn read(path: &Path, disk: u64, linked: &Mutex<HashSet<u64>>) -> (Folder, Inside) {
    let mut folder = Folder {
        can_be_remade: can_be_remade(path),
        ..Folder::default()
    };
    let mut inside = Vec::new();
    let Ok(entries) = fs::read_dir(path) else {
        return (folder, inside);
    };
    for entry in entries.flatten() {
        // Links are not followed.
        let Ok(about) = entry.metadata() else {
            continue;
        };
        let name = entry.file_name();
        // Names that are not text cannot be shown or found again; they count.
        let name = name.to_str();
        if about.is_dir() {
            if about.dev() == disk
                && let Some(name) = name
            {
                inside.push((name.to_owned(), entry.path()));
            }
            continue;
        }
        if about.nlink() > 1
            && !linked
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(about.ino())
        {
            continue;
        }
        // What it takes on the disk, not how long it is.
        let bytes = about.blocks() * 512;
        folder.bytes += bytes;
        folder.changed = folder.changed.max(about.mtime());
        if bytes >= SHOWN_FROM
            && let Some(name) = name
        {
            folder.files.push(File {
                name: name.to_owned(),
                bytes,
                changed: about.mtime(),
            });
        }
    }
    (folder, inside)
}

/// Only what is certainly the work of a program: the name alone is not enough.
fn can_be_remade(path: &Path) -> bool {
    let beside = |name: &str| path.with_file_name(name).is_file();
    match path.file_name().and_then(|name| name.to_str()) {
        Some("target") => beside("Cargo.toml") && path.join("CACHEDIR.TAG").is_file(),
        Some("node_modules" | ".next") => beside("package.json"),
        Some(".venv" | "venv") => path.join("pyvenv.cfg").is_file(),
        Some(".gradle") => beside("build.gradle") || beside("build.gradle.kts"),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_counts_once() {
        let root = std::env::temp_dir().join(format!("seized-desktop-scan-{}", std::process::id()));
        fs::create_dir_all(root.join("app/target/deep")).unwrap();
        fs::create_dir_all(root.join("target")).unwrap();
        fs::write(root.join("app/Cargo.toml"), "x").unwrap();
        fs::write(root.join("app/target/CACHEDIR.TAG"), "x").unwrap();
        let large = root.join("app/target/deep/large");
        fs::write(&large, vec![7; 2_000_000]).unwrap();
        fs::hard_link(&large, root.join("again")).unwrap();
        std::os::unix::fs::symlink(&root, root.join("loop")).unwrap();

        let found = AtomicU64::new(0);
        let tree = scan(&root, &found).unwrap();
        fs::remove_dir_all(&root).unwrap();
        assert!(
            (2_000_000..2_100_000).contains(&tree.bytes),
            "{}",
            tree.bytes
        );
        assert_eq!(found.into_inner(), tree.bytes);
        assert_eq!(tree.largest_files(9).len(), 1);
        let remakeable = tree.remakeable();
        assert_eq!(remakeable.len(), 1);
        assert_eq!(remakeable[0].path, Path::new("app/target"));
        assert_eq!(tree.folders.len(), 2);
    }
}
