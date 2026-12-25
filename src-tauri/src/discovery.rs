use cap_fs_ext::DirExt;
use cap_std::fs::{Dir, Metadata};
use std::{
    io,
    path::{Component, Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

pub enum Entry {
    File(PathBuf, Metadata),
    Skipped,
    Tick,
}

// Resolve one component at a time from the pinned root. Never follow links,
// including when a directory is replaced while a scan is in progress.
pub fn open_directory(root: &Dir, relative: &Path) -> io::Result<Dir> {
    let mut dir = root.try_clone()?;
    for component in relative.components() {
        let Component::Normal(name) = component else {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Invalid relative path",
            ));
        };
        dir = dir.open_dir_nofollow(name)?;
    }
    Ok(dir)
}

// Only paths obtained from directory entries are retained. The stack holds
// paths rather than open handles, so descriptor usage does not grow with depth.
pub fn discover(root: &Dir, cancel: &AtomicBool, mut visit: impl FnMut(Entry)) -> bool {
    let mut pending = vec![PathBuf::new()];
    while let Some(relative) = pending.pop() {
        if cancel.load(Ordering::Relaxed) {
            return true;
        }
        let dir = match open_directory(root, &relative) {
            Ok(dir) => dir,
            Err(_) => {
                visit(Entry::Skipped);
                continue;
            }
        };
        let entries = match dir.entries() {
            Ok(entries) => entries,
            Err(_) => {
                visit(Entry::Skipped);
                continue;
            }
        };
        for entry in entries {
            if cancel.load(Ordering::Relaxed) {
                return true;
            }
            let name = match entry {
                Ok(entry) => entry.file_name(),
                Err(_) => {
                    visit(Entry::Skipped);
                    continue;
                }
            };
            let metadata = match dir.symlink_metadata(&name) {
                Ok(metadata) => metadata,
                Err(_) => {
                    visit(Entry::Skipped);
                    continue;
                }
            };
            let path = relative.join(name);
            if metadata.is_symlink() {
                visit(Entry::Skipped);
            } else if metadata.is_dir() {
                pending.push(path);
                visit(Entry::Tick);
            } else if metadata.is_file() {
                visit(Entry::File(path, metadata));
            } else {
                visit(Entry::Skipped);
            }
        }
    }
    cancel.load(Ordering::Relaxed)
}
