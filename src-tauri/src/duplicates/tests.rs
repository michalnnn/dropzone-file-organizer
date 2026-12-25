use super::*;
use std::{fs, sync::atomic::AtomicBool};
use tempfile::TempDir;

fn fixture(files: &[(&str, &[u8])]) -> (TempDir, SelectedFolder) {
    let temp = tempfile::tempdir().expect("temporary directory");
    for (name, contents) in files {
        let path = temp.path().join(name);
        fs::create_dir_all(path.parent().expect("parent")).expect("create parent");
        fs::write(path, contents).expect("write fixture");
    }
    let root = SelectedFolder::open(temp.path().to_path_buf()).expect("open fixture");
    (temp, root)
}

fn run(root: &SelectedFolder) -> (DuplicateResult, Vec<DuplicateProgress>) {
    let mut progress = Vec::new();
    let result = find(root, &AtomicBool::new(false), |p| progress.push(p));
    (result, progress)
}

#[test]
fn different_names_identical_content() {
    let (_temp, root) = fixture(&[("a.txt", b"hello"), ("b.txt", b"hello")]);
    let (result, _) = run(&root);
    assert_eq!(result.groups.len(), 1);
    let group = &result.groups[0];
    assert_eq!(group.copy_count, 2);
    assert_eq!(
        group.sha256,
        "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"
    );
    assert_eq!(group.potential_duplicate_bytes, 5);
    assert_eq!(result.potential_duplicate_bytes, 5);
    assert_eq!(result.duplicate_files, 2);
}

#[test]
fn same_names_different_content_are_not_duplicates() {
    let (_temp, root) = fixture(&[("a/same.txt", b"abc"), ("b/same.txt", b"xyz")]);
    let (result, progress) = run(&root);
    assert!(result.groups.is_empty());
    assert_eq!(progress.last().expect("progress").files_hashed, 2);
}

#[test]
fn unique_sizes_are_not_hashed() {
    let (_temp, root) = fixture(&[("a", b"a"), ("b", b"bb"), ("c", b"ccc")]);
    let (result, progress) = run(&root);
    assert!(result.groups.is_empty());
    let last = progress.last().expect("progress");
    assert_eq!(last.files_discovered, 3);
    assert_eq!(last.candidate_files, 0);
    assert_eq!(last.bytes_hashed, 0);
}

#[test]
fn three_copies_count_only_extra_bytes() {
    let (_temp, root) = fixture(&[("a", b"1234"), ("b", b"1234"), ("c", b"1234")]);
    let (result, _) = run(&root);
    assert_eq!(result.groups[0].copy_count, 3);
    assert_eq!(result.groups[0].potential_duplicate_bytes, 8);
    assert_eq!(result.potential_duplicate_bytes, 8);
}

#[test]
fn empty_files_are_duplicates() {
    let (_temp, root) = fixture(&[("a", b""), ("b", b"")]);
    let (result, _) = run(&root);
    assert_eq!(result.groups.len(), 1);
    assert_eq!(
        result.groups[0].sha256,
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(result.potential_duplicate_bytes, 0);
}

#[test]
fn nested_unicode_paths_are_preserved() {
    let (_temp, root) = fixture(&[("資料/žluťoučký.txt", b"x"), ("é/猫.txt", b"x")]);
    let (result, _) = run(&root);
    assert_eq!(result.groups.len(), 1);
    assert!(result.groups[0]
        .files
        .iter()
        .any(|f| f.name == "žluťoučký.txt" && f.path.contains("資料")));
    assert!(result.groups[0].files.iter().any(|f| f.name == "猫.txt"));
}

#[test]
fn independent_groups_are_aggregated() {
    let (_temp, root) = fixture(&[
        ("a", b"abc"),
        ("b", b"abc"),
        ("c", b"xyz"),
        ("d", b"xyz"),
        ("e", b"xyz"),
    ]);
    let (result, _) = run(&root);
    assert_eq!(result.groups.len(), 2);
    assert_eq!(result.duplicate_files, 5);
    assert_eq!(result.potential_duplicate_bytes, 9);
}

#[test]
fn cancellation_before_hashing_returns_no_partial_results() {
    let (_temp, root) = fixture(&[("a", b"abc"), ("b", b"abc")]);
    let cancel = AtomicBool::new(false);
    let mut stages = Vec::new();
    let result = find(&root, &cancel, |p| {
        stages.push(p.stage);
        if p.stage == Stage::Grouping {
            cancel.store(true, Ordering::SeqCst);
        }
    });
    assert!(result.cancelled);
    assert!(result.groups.is_empty());
    assert_eq!(stages.last(), Some(&Stage::Cancelled));
    assert!(!stages.contains(&Stage::Hashing));
}

#[test]
fn cancellation_is_checked_between_large_file_reads() {
    let (temp, root) = fixture(&[("large", b"")]);
    fs::File::options()
        .write(true)
        .open(temp.path().join("large"))
        .expect("open")
        .set_len((BUFFER_SIZE * 4) as u64)
        .expect("resize");
    let candidate = Candidate {
        relative: "large".into(),
        snapshot: Snapshot::from_metadata(&root.dir.symlink_metadata("large").expect("metadata")),
    };
    let cancel = AtomicBool::new(false);
    let mut buffer = vec![0; BUFFER_SIZE];
    let mut reads = 0;
    let result = hash_file(&root.dir, &candidate, &cancel, &mut buffer, |_| {
        reads += 1;
        cancel.store(true, Ordering::SeqCst);
    });
    assert!(matches!(result, HashResult::Cancelled));
    assert_eq!(reads, 1);
}

#[test]
fn disappeared_file_is_reported_as_skipped() {
    let (temp, root) = fixture(&[("a", b"abc"), ("b", b"abc")]);
    let result = find(&root, &AtomicBool::new(false), |p| {
        if p.stage == Stage::Grouping {
            fs::remove_file(temp.path().join("a")).expect("remove fixture");
        }
    });
    assert!(!result.cancelled);
    assert_eq!(result.files_skipped, 1);
    assert!(result.groups.is_empty());
}

#[test]
fn file_changed_during_hash_is_skipped() {
    let (temp, root) = fixture(&[("large", b"")]);
    let writer = fs::File::options()
        .write(true)
        .open(temp.path().join("large"))
        .expect("open writer");
    writer.set_len((BUFFER_SIZE * 2) as u64).expect("resize");
    let candidate = Candidate {
        relative: "large".into(),
        snapshot: Snapshot::from_metadata(&root.dir.symlink_metadata("large").expect("metadata")),
    };
    let mut changed = false;
    let mut buffer = vec![0; BUFFER_SIZE];
    let result = hash_file(
        &root.dir,
        &candidate,
        &AtomicBool::new(false),
        &mut buffer,
        |_| {
            if !changed {
                writer
                    .set_len((BUFFER_SIZE * 3) as u64)
                    .expect("modify fixture");
                changed = true;
            }
        },
    );
    assert!(changed);
    assert!(matches!(result, HashResult::Skipped));
}

#[cfg(windows)]
#[test]
fn unreadable_locked_file_is_skipped() {
    use std::os::windows::fs::OpenOptionsExt;
    let (temp, root) = fixture(&[("a", b"abc"), ("b", b"abc")]);
    let mut lock = None;
    let result = find(&root, &AtomicBool::new(false), |p| {
        if p.stage == Stage::Grouping {
            lock = Some(
                fs::OpenOptions::new()
                    .read(true)
                    .share_mode(0)
                    .open(temp.path().join("a"))
                    .expect("lock fixture"),
            );
        }
    });
    assert_eq!(result.files_skipped, 1);
    assert!(result.groups.is_empty());
    drop(lock);
}

#[cfg(unix)]
#[test]
fn links_and_replaced_directories_cannot_escape_root() {
    use std::os::unix::fs::symlink;
    let (temp, root) = fixture(&[("nested/a", b"abc"), ("b", b"abc")]);
    let outside = tempfile::tempdir().expect("outside fixture");
    fs::write(outside.path().join("a"), b"abc").expect("write outside");
    symlink(outside.path(), temp.path().join("link")).expect("directory link");
    symlink(outside.path().join("a"), temp.path().join("file-link")).expect("file link");
    let result = find(&root, &AtomicBool::new(false), |p| {
        if p.stage == Stage::Grouping {
            fs::remove_file(temp.path().join("nested/a")).expect("remove fixture");
            fs::remove_dir(temp.path().join("nested")).expect("remove directory");
            symlink(outside.path(), temp.path().join("nested")).expect("replace with link");
        }
    });
    assert!(result.groups.is_empty());
    assert!(result.files_skipped >= 3);
}

#[test]
fn running_guard_releases_state_and_rejects_overlap() {
    let running = std::sync::Arc::new(AtomicBool::new(false));
    let cancel = AtomicBool::new(true);
    let guard = crate::RunningGuard::start(&running, &cancel).expect("start");
    assert!(!cancel.load(Ordering::SeqCst));
    assert!(crate::RunningGuard::start(&running, &cancel).is_err());
    drop(guard);
    assert!(!running.load(Ordering::SeqCst));
}

#[test]
fn cancellation_during_comparison_discards_partial_results() {
    let temp = tempfile::tempdir().expect("temporary directory");
    let mut hashes = BTreeMap::new();
    hashes.insert((3, "hash".to_string()), vec!["a".into(), "b".into()]);
    let cancel = AtomicBool::new(false);
    let groups = aggregate(temp.path(), hashes, &cancel, || {
        cancel.store(true, Ordering::SeqCst);
    });
    assert!(groups.is_none());
}
