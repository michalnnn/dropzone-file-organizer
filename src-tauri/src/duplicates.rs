use crate::{discovery, SelectedFolder};
use cap_fs_ext::{FollowSymlinks, MetadataExt, OpenOptionsFollowExt};
use cap_std::fs::{Dir, File, Metadata, OpenOptions};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    io::{self, Read},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::{Instant, SystemTime},
};

const BUFFER_SIZE: usize = 1024 * 1024;
const REPORT_INTERVAL_MS: u128 = 150;

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Stage {
    Discovering,
    Grouping,
    Hashing,
    Comparing,
    Completed,
    Cancelled,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateProgress {
    pub files_discovered: usize,
    pub candidate_files: usize,
    pub files_hashed: usize,
    pub files_skipped: usize,
    pub bytes_hashed: u64,
    pub total_bytes_to_hash: u64,
    pub current_file: Option<String>,
    pub stage: Stage,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateFile {
    pub name: String,
    pub path: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateGroup {
    pub sha256: String,
    pub size: u64,
    pub copy_count: usize,
    pub files: Vec<DuplicateFile>,
    pub potential_duplicate_bytes: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateResult {
    pub groups: Vec<DuplicateGroup>,
    pub duplicate_files: usize,
    pub potential_duplicate_bytes: u64,
    pub files_skipped: usize,
    pub cancelled: bool,
}

struct Reporter<F> {
    progress: DuplicateProgress,
    last: Instant,
    emit: F,
}

impl<F: FnMut(DuplicateProgress)> Reporter<F> {
    fn new(emit: F) -> Self {
        Self {
            progress: DuplicateProgress {
                files_discovered: 0,
                candidate_files: 0,
                files_hashed: 0,
                files_skipped: 0,
                bytes_hashed: 0,
                total_bytes_to_hash: 0,
                current_file: None,
                stage: Stage::Discovering,
            },
            last: Instant::now(),
            emit,
        }
    }

    fn send(&mut self, force: bool) {
        if force || self.last.elapsed().as_millis() >= REPORT_INTERVAL_MS {
            (self.emit)(self.progress.clone());
            self.last = Instant::now();
        }
    }

    fn stage(&mut self, stage: Stage) {
        self.progress.stage = stage;
        self.progress.current_file = None;
        self.send(true);
    }
}

#[derive(Clone, PartialEq)]
struct Snapshot {
    size: u64,
    modified: Option<SystemTime>,
}

impl Snapshot {
    fn from_metadata(metadata: &Metadata) -> Self {
        Self {
            size: metadata.len(),
            modified: metadata.modified().ok().map(|t| t.into_std()),
        }
    }
}

struct Candidate {
    relative: PathBuf,
    snapshot: Snapshot,
}

fn open_file(root: &Dir, relative: &Path) -> io::Result<File> {
    let name = relative
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "Missing file name"))?;
    let parent = relative
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "Missing parent"))?;
    let dir = discovery::open_directory(root, parent)?;
    let mut options = OpenOptions::new();
    options.read(true).follow(FollowSymlinks::No);
    // A regular file replaced by a FIFO must not block the worker on Unix.
    #[cfg(unix)]
    {
        use cap_fs_ext::OpenOptionsExt;
        options.custom_flags(libc::O_NONBLOCK);
    }
    dir.open_with(name, &options)
}

enum HashResult {
    Hashed(String),
    Skipped,
    Cancelled,
}

// Hash a bounded stream and recheck both the open handle and the path. This
// catches common replacements, truncations and modifications during analysis.
fn hash_file(
    root: &Dir,
    candidate: &Candidate,
    cancel: &AtomicBool,
    buffer: &mut [u8],
    mut on_chunk: impl FnMut(usize),
) -> HashResult {
    if cancel.load(Ordering::Relaxed) {
        return HashResult::Cancelled;
    }
    let mut file = match open_file(root, &candidate.relative) {
        Ok(file) => file,
        Err(_) => return HashResult::Skipped,
    };
    let before = match file.metadata() {
        Ok(m) if m.is_file() && Snapshot::from_metadata(&m) == candidate.snapshot => m,
        _ => return HashResult::Skipped,
    };
    let mut hash = Sha256::new();
    let mut read_bytes = 0u64;
    loop {
        if cancel.load(Ordering::Relaxed) {
            return HashResult::Cancelled;
        }
        let count = match file.read(buffer) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(_) => return HashResult::Skipped,
        };
        read_bytes = read_bytes.saturating_add(count as u64);
        on_chunk(count);
        if read_bytes > candidate.snapshot.size {
            return HashResult::Skipped;
        }
        hash.update(&buffer[..count]);
    }
    if cancel.load(Ordering::Relaxed) {
        return HashResult::Cancelled;
    }
    let after = match file.metadata() {
        Ok(m) => m,
        Err(_) => return HashResult::Skipped,
    };
    let path_metadata = match open_file(root, &candidate.relative).and_then(|f| f.metadata()) {
        Ok(m) => m,
        Err(_) => return HashResult::Skipped,
    };
    if read_bytes != candidate.snapshot.size
        || Snapshot::from_metadata(&after) != candidate.snapshot
        || Snapshot::from_metadata(&path_metadata) != candidate.snapshot
        || before.dev() != after.dev()
        || before.ino() != after.ino()
        || before.dev() != path_metadata.dev()
        || before.ino() != path_metadata.ino()
    {
        return HashResult::Skipped;
    }
    HashResult::Hashed(format!("{:x}", hash.finalize()))
}

fn group_by_size(
    files: Vec<Candidate>,
    cancel: &AtomicBool,
    mut tick: impl FnMut(),
) -> BTreeMap<u64, Vec<Candidate>> {
    let mut sizes: BTreeMap<u64, Vec<Candidate>> = BTreeMap::new();
    for file in files {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        sizes.entry(file.snapshot.size).or_default().push(file);
        tick();
    }
    sizes.retain(|_, files| files.len() > 1);
    sizes
}

fn aggregate(
    root: &Path,
    hashes: BTreeMap<(u64, String), Vec<PathBuf>>,
    cancel: &AtomicBool,
    mut tick: impl FnMut(),
) -> Option<Vec<DuplicateGroup>> {
    let mut groups = Vec::new();
    for ((size, sha256), paths) in hashes {
        if cancel.load(Ordering::Relaxed) {
            return None;
        }
        if paths.len() < 2 {
            continue;
        }
        let copy_count = paths.len();
        let mut files = Vec::with_capacity(copy_count);
        for relative in paths {
            if cancel.load(Ordering::Relaxed) {
                return None;
            }
            files.push(DuplicateFile {
                name: relative
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned(),
                path: root.join(relative).to_string_lossy().into_owned(),
            });
            tick();
        }
        files.sort_by(|a, b| a.path.cmp(&b.path));
        groups.push(DuplicateGroup {
            sha256,
            size,
            copy_count,
            files,
            potential_duplicate_bytes: size.saturating_mul((copy_count - 1) as u64),
        });
    }
    groups.sort_by(|a, b| {
        b.potential_duplicate_bytes
            .cmp(&a.potential_duplicate_bytes)
            .then_with(|| a.sha256.cmp(&b.sha256))
    });
    if cancel.load(Ordering::Relaxed) {
        None
    } else {
        Some(groups)
    }
}

pub fn find(
    root: &SelectedFolder,
    cancel: &AtomicBool,
    emit: impl FnMut(DuplicateProgress),
) -> DuplicateResult {
    let mut reporter = Reporter::new(emit);
    reporter.stage(Stage::Discovering);
    let mut files = Vec::new();
    let cancelled = discovery::discover(&root.dir, cancel, |entry| {
        match entry {
            discovery::Entry::File(relative, metadata) => {
                reporter.progress.files_discovered += 1;
                if reporter.last.elapsed().as_millis() >= REPORT_INTERVAL_MS {
                    reporter.progress.current_file = Some(relative.to_string_lossy().into_owned());
                }
                files.push(Candidate {
                    relative,
                    snapshot: Snapshot::from_metadata(&metadata),
                });
            }
            discovery::Entry::Skipped => reporter.progress.files_skipped += 1,
            discovery::Entry::Tick => {}
        }
        reporter.send(false);
    });
    let cancelled_result = |reporter: &mut Reporter<_>| {
        reporter.stage(Stage::Cancelled);
        DuplicateResult {
            groups: Vec::new(),
            duplicate_files: 0,
            potential_duplicate_bytes: 0,
            files_skipped: reporter.progress.files_skipped,
            cancelled: true,
        }
    };
    if cancelled || cancel.load(Ordering::Relaxed) {
        return cancelled_result(&mut reporter);
    }
    reporter.stage(Stage::Grouping);
    let sizes = group_by_size(files, cancel, || reporter.send(false));
    if cancel.load(Ordering::Relaxed) {
        return cancelled_result(&mut reporter);
    }
    for (size, candidates) in &sizes {
        if cancel.load(Ordering::Relaxed) {
            return cancelled_result(&mut reporter);
        }
        reporter.progress.candidate_files += candidates.len();
        reporter.progress.total_bytes_to_hash = reporter
            .progress
            .total_bytes_to_hash
            .saturating_add(size.saturating_mul(candidates.len() as u64));
        reporter.send(false);
    }
    reporter.stage(Stage::Hashing);
    let mut buffer = vec![0; BUFFER_SIZE];
    let mut hashes: BTreeMap<(u64, String), Vec<PathBuf>> = BTreeMap::new();
    for candidates in sizes.into_values() {
        for candidate in candidates {
            if cancel.load(Ordering::Relaxed) {
                return cancelled_result(&mut reporter);
            }
            reporter.progress.current_file =
                Some(candidate.relative.to_string_lossy().into_owned());
            let result = hash_file(&root.dir, &candidate, cancel, &mut buffer, |count| {
                reporter.progress.bytes_hashed =
                    reporter.progress.bytes_hashed.saturating_add(count as u64);
                reporter.send(false);
            });
            match result {
                HashResult::Hashed(hash) => {
                    reporter.progress.files_hashed += 1;
                    hashes
                        .entry((candidate.snapshot.size, hash))
                        .or_default()
                        .push(candidate.relative);
                }
                HashResult::Skipped => reporter.progress.files_skipped += 1,
                HashResult::Cancelled => return cancelled_result(&mut reporter),
            }
            reporter.send(false);
        }
    }
    reporter.stage(Stage::Comparing);
    if cancel.load(Ordering::Relaxed) {
        return cancelled_result(&mut reporter);
    }
    let Some(groups) = aggregate(&root.path, hashes, cancel, || reporter.send(false)) else {
        return cancelled_result(&mut reporter);
    };
    let duplicate_files = groups.iter().map(|g| g.copy_count).sum();
    let potential_duplicate_bytes = groups.iter().fold(0u64, |sum, g| {
        sum.saturating_add(g.potential_duplicate_bytes)
    });
    reporter.stage(Stage::Completed);
    DuplicateResult {
        groups,
        duplicate_files,
        potential_duplicate_bytes,
        files_skipped: reporter.progress.files_skipped,
        cancelled: false,
    }
}

#[cfg(test)]
mod tests;
