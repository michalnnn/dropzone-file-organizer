use serde::Serialize;
use std::{
    path::{Path, PathBuf},
    sync::{atomic::{AtomicBool, Ordering}, Arc},
    time::{Instant, UNIX_EPOCH},
};
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_dialog::DialogExt;
use walkdir::WalkDir;

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ScannedFile {
    name: String,
    path: String,
    size: u64,
    modified: Option<u64>,
    category: &'static str,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ScanProgress {
    count: usize,
    bytes: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ScanResult {
    root: String,
    files: Vec<ScannedFile>,
    total_bytes: u64,
    skipped: usize,
    cancelled: bool,
    elapsed_ms: u128,
}

#[derive(Default)]
struct ScanState {
    running: Arc<AtomicBool>,
    cancel: Arc<AtomicBool>,
}

fn category(path: &Path) -> &'static str {
    let extension = path.extension().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
    match extension.as_str() {
        "pdf" | "doc" | "docx" | "txt" | "md" | "rtf" | "odt" | "xls" | "xlsx" |
        "ppt" | "pptx" | "csv" | "ods" => "Documents",
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "svg" | "bmp" | "tiff" | "heic" => "Images",
        "mp4" | "mov" | "mkv" | "avi" | "webm" | "wmv" => "Videos",
        "mp3" | "wav" | "flac" | "ogg" | "m4a" | "aac" => "Audio",
        "zip" | "rar" | "7z" | "tar" | "gz" | "bz2" | "xz" => "Archives",
        "exe" | "msi" | "msix" | "dmg" | "deb" | "rpm" | "appimage" => "Installers",
        _ => "Other",
    }
}

fn scan(root: PathBuf, cancel: &AtomicBool, mut report: impl FnMut(ScanProgress)) -> ScanResult {
    let start = Instant::now();
    let mut files = Vec::new();
    let mut bytes = 0u64;
    let mut skipped = 0;
    let mut last_report = Instant::now();
    let mut cancelled = false;
    // The chosen root may itself be a link. Do not follow links within it.
    for entry in WalkDir::new(&root).follow_root_links(true).follow_links(false) {
        if cancel.load(Ordering::Relaxed) {
            cancelled = true;
            break;
        }
        let entry = match entry {
            Ok(entry) => entry,
            Err(_) => { skipped += 1; continue; }
        };
        if !entry.file_type().is_file() { continue; }
        let metadata = match entry.metadata() {
            Ok(metadata) => metadata,
            Err(_) => { skipped += 1; continue; }
        };
        let size = metadata.len();
        let modified = metadata.modified().ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as u64);
        bytes = bytes.saturating_add(size);
        files.push(ScannedFile {
            name: entry.file_name().to_string_lossy().into_owned(),
            path: entry.path().to_string_lossy().into_owned(),
            size,
            modified,
            category: category(entry.path()),
        });
        if last_report.elapsed().as_millis() >= 100 {
            report(ScanProgress { count: files.len(), bytes });
            last_report = Instant::now();
        }
    }
    report(ScanProgress { count: files.len(), bytes });
    ScanResult {
        root: root.to_string_lossy().into_owned(), files, total_bytes: bytes, skipped,
        cancelled, elapsed_ms: start.elapsed().as_millis(),
    }
}

#[tauri::command]
async fn scan_selected_folder(app: AppHandle, state: State<'_, ScanState>) -> Result<Option<ScanResult>, String> {
    if state.running.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst).is_err() {
        return Err("A scan is already running.".into());
    }
    state.cancel.store(false, Ordering::SeqCst);
    let cancel = Arc::clone(&state.cancel);
    let running = Arc::clone(&state.running);
    let task = tauri::async_runtime::spawn_blocking(move || {
        let Some(selected) = app.dialog().file().set_title("Choose a folder to analyze").blocking_pick_folder() else {
            return Ok(None);
        };
        let root: PathBuf = selected.into_path().map_err(|e| e.to_string())?;
        if !root.is_dir() { return Err("The selected folder is unavailable.".to_string()); }
        Ok(Some(scan(root, &cancel, |progress| { let _ = app.emit("scan-progress", progress); })))
    }).await;
    running.store(false, Ordering::SeqCst);
    task.map_err(|e| e.to_string())?
}

#[tauri::command]
fn cancel_scan(state: State<'_, ScanState>) {
    state.cancel.store(true, Ordering::SeqCst);
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(ScanState::default())
        .invoke_handler(tauri::generate_handler![scan_selected_folder, cancel_scan])
        .run(tauri::generate_context!())
        .expect("error while running DROPZONE");
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn classifies_extensions() {
        assert_eq!(category(Path::new("Photo.JPG")), "Images");
        assert_eq!(category(Path::new("report.pdf")), "Documents");
        assert_eq!(category(Path::new("README")), "Other");
    }
    #[test]
    fn scans_only_files_and_can_cancel() {
        let nonce = std::time::SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("dropzone-test-{}-{nonce}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        std::fs::write(root.join("a.txt"), b"hello").unwrap();
        std::fs::write(root.join("b.png"), b"abc").unwrap();
        let nested = root.join("資料");
        std::fs::create_dir(&nested).unwrap();
        std::fs::write(nested.join("žluťoučký.txt"), b"12345").unwrap();
        let result = scan(root.clone(), &AtomicBool::new(false), |_| {});
        assert_eq!(result.files.len(), 3);
        assert_eq!(result.total_bytes, 13);
        assert!(result.files.iter().any(|file| file.name == "žluťoučký.txt"));
        let cancelled = scan(root.clone(), &AtomicBool::new(true), |_| {});
        assert!(cancelled.cancelled);
        std::fs::remove_file(root.join("a.txt")).unwrap();
        std::fs::remove_file(root.join("b.png")).unwrap();
        std::fs::remove_file(nested.join("žluťoučký.txt")).unwrap();
        std::fs::remove_dir(nested).unwrap();
        std::fs::remove_dir(root).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn does_not_follow_links_inside_selected_folder() {
        use std::os::unix::fs::symlink;
        let nonce = std::time::SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("dropzone-links-{}-{nonce}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let nested = root.join("nested");
        std::fs::create_dir(&nested).unwrap();
        std::fs::write(nested.join("file.txt"), b"data").unwrap();
        symlink(&nested, root.join("alias")).unwrap();
        let result = scan(root.clone(), &AtomicBool::new(false), |_| {});
        assert_eq!(result.files.len(), 1);
        std::fs::remove_file(root.join("alias")).unwrap();
        std::fs::remove_file(nested.join("file.txt")).unwrap();
        std::fs::remove_dir(nested).unwrap();
        std::fs::remove_dir(root).unwrap();
    }
}
