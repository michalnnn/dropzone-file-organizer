mod discovery;
mod duplicates;

use cap_std::{ambient_authority, fs::Dir};
use serde::Serialize;
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::Instant,
};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_dialog::DialogExt;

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
    selected: Arc<Mutex<Option<Arc<SelectedFolder>>>>,
}

struct SelectedFolder {
    path: PathBuf,
    dir: Dir,
}

impl SelectedFolder {
    fn open(path: PathBuf) -> Result<Self, String> {
        if !path.is_absolute() {
            return Err("The selected folder must have an absolute path.".into());
        }
        let dir = Dir::open_ambient_dir(&path, ambient_authority())
            .map_err(|e| format!("Cannot open the selected folder: {e}"))?;
        Ok(Self { path, dir })
    }
}

#[derive(Default)]
struct DuplicateState {
    running: Arc<AtomicBool>,
    cancel: Arc<AtomicBool>,
}

// The worker owns this guard, including if it panics or its caller disconnects.
struct RunningGuard(Arc<AtomicBool>);
impl RunningGuard {
    fn start(running: &Arc<AtomicBool>, cancel: &AtomicBool) -> Result<Self, String> {
        running
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .map_err(|_| "A scan is already running.".to_string())?;
        cancel.store(false, Ordering::SeqCst);
        Ok(Self(Arc::clone(running)))
    }
}
impl Drop for RunningGuard {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

fn category(path: &Path) -> &'static str {
    let extension = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match extension.as_str() {
        "pdf" | "doc" | "docx" | "txt" | "md" | "rtf" | "odt" | "xls" | "xlsx" | "ppt" | "pptx"
        | "csv" | "ods" => "Documents",
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "svg" | "bmp" | "tiff" | "heic" => "Images",
        "mp4" | "mov" | "mkv" | "avi" | "webm" | "wmv" => "Videos",
        "mp3" | "wav" | "flac" | "ogg" | "m4a" | "aac" => "Audio",
        "zip" | "rar" | "7z" | "tar" | "gz" | "bz2" | "xz" => "Archives",
        "exe" | "msi" | "msix" | "dmg" | "deb" | "rpm" | "appimage" => "Installers",
        _ => "Other",
    }
}

fn scan(
    root: &SelectedFolder,
    cancel: &AtomicBool,
    mut report: impl FnMut(ScanProgress),
) -> ScanResult {
    let start = Instant::now();
    let mut files = Vec::new();
    let mut bytes = 0u64;
    let mut skipped = 0;
    let mut last_report = Instant::now();
    let cancelled = discovery::discover(&root.dir, cancel, |entry| {
        let (relative, metadata) = match entry {
            discovery::Entry::File(path, metadata) => (path, metadata),
            discovery::Entry::Skipped => {
                skipped += 1;
                return;
            }
            discovery::Entry::Tick => return,
        };
        let path = root.path.join(relative);
        let size = metadata.len();
        let modified = metadata
            .modified()
            .ok()
            .and_then(|t| t.into_std().duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as u64);
        bytes = bytes.saturating_add(size);
        files.push(ScannedFile {
            name: path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            path: path.to_string_lossy().into_owned(),
            size,
            modified,
            category: category(&path),
        });
        if last_report.elapsed().as_millis() >= 100 {
            report(ScanProgress {
                count: files.len(),
                bytes,
            });
            last_report = Instant::now();
        }
    });
    report(ScanProgress {
        count: files.len(),
        bytes,
    });
    ScanResult {
        root: root.path.to_string_lossy().into_owned(),
        files,
        total_bytes: bytes,
        skipped,
        cancelled,
        elapsed_ms: start.elapsed().as_millis(),
    }
}

#[tauri::command]
async fn scan_selected_folder(
    app: AppHandle,
    state: State<'_, ScanState>,
) -> Result<Option<ScanResult>, String> {
    let guard = RunningGuard::start(&state.running, &state.cancel)?;
    let cancel = Arc::clone(&state.cancel);
    let selected = Arc::clone(&state.selected);
    let task = tauri::async_runtime::spawn_blocking(move || {
        let _guard = guard;
        let mut dialog = app.dialog().file().set_title("Choose a folder to analyze");
        if let Some(window) = app.get_webview_window("main") {
            dialog = dialog.set_parent(&window);
        }
        let Some(selection) = dialog.blocking_pick_folder() else {
            return Ok(None);
        };
        let path: PathBuf = selection.into_path().map_err(|e| e.to_string())?;
        let root = Arc::new(SelectedFolder::open(path)?);
        let result = scan(&root, &cancel, |progress| {
            let _ = app.emit("scan-progress", progress);
        });
        *selected
            .lock()
            .map_err(|_| "Folder state is unavailable.".to_string())? =
            if result.cancelled { None } else { Some(root) };
        Ok(Some(result))
    })
    .await;
    task.map_err(|e| e.to_string())?
}

#[tauri::command]
fn cancel_scan(state: State<'_, ScanState>) {
    state.cancel.store(true, Ordering::SeqCst);
}

#[tauri::command]
async fn find_duplicates(
    app: AppHandle,
    scan_state: State<'_, ScanState>,
    state: State<'_, DuplicateState>,
) -> Result<duplicates::DuplicateResult, String> {
    if scan_state.running.load(Ordering::SeqCst) {
        return Err("Wait for the folder analysis to finish.".into());
    }
    let root = scan_state
        .selected
        .lock()
        .map_err(|_| "Folder state is unavailable.".to_string())?
        .clone()
        .ok_or_else(|| "Analyze a folder in Overview first.".to_string())?;
    let guard = RunningGuard::start(&state.running, &state.cancel)?;
    let cancel = Arc::clone(&state.cancel);
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = guard;
        duplicates::find(&root, &cancel, |progress| {
            let _ = app.emit("duplicate-progress", progress);
        })
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn cancel_duplicate_scan(state: State<'_, DuplicateState>) {
    state.cancel.store(true, Ordering::SeqCst);
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(ScanState::default())
        .manage(DuplicateState::default())
        .invoke_handler(tauri::generate_handler![
            scan_selected_folder,
            cancel_scan,
            find_duplicates,
            cancel_duplicate_scan
        ])
        .run(tauri::generate_context!())
        .expect("error while running DROPZONE");
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::UNIX_EPOCH;
    #[test]
    fn classifies_extensions() {
        assert_eq!(category(Path::new("Photo.JPG")), "Images");
        assert_eq!(category(Path::new("report.pdf")), "Documents");
        assert_eq!(category(Path::new("README")), "Other");
    }
    #[test]
    fn scans_only_files_and_can_cancel() {
        let nonce = std::time::SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root =
            std::env::temp_dir().join(format!("dropzone-test-{}-{nonce}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        std::fs::write(root.join("a.txt"), b"hello").unwrap();
        std::fs::write(root.join("b.png"), b"abc").unwrap();
        let nested = root.join("資料");
        std::fs::create_dir(&nested).unwrap();
        std::fs::write(nested.join("žluťoučký.txt"), b"12345").unwrap();
        let selected = SelectedFolder::open(root.clone()).unwrap();
        let result = scan(&selected, &AtomicBool::new(false), |_| {});
        assert_eq!(result.files.len(), 3);
        assert_eq!(result.total_bytes, 13);
        assert!(result.files.iter().any(|file| file.name == "žluťoučký.txt"));
        let cancelled = scan(&selected, &AtomicBool::new(true), |_| {});
        assert!(cancelled.cancelled);
        drop(selected);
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
        let nonce = std::time::SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root =
            std::env::temp_dir().join(format!("dropzone-links-{}-{nonce}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let nested = root.join("nested");
        std::fs::create_dir(&nested).unwrap();
        std::fs::write(nested.join("file.txt"), b"data").unwrap();
        symlink(&nested, root.join("alias")).unwrap();
        let selected = SelectedFolder::open(root.clone()).unwrap();
        let result = scan(&selected, &AtomicBool::new(false), |_| {});
        assert_eq!(result.files.len(), 1);
        drop(selected);
        std::fs::remove_file(root.join("alias")).unwrap();
        std::fs::remove_file(nested.join("file.txt")).unwrap();
        std::fs::remove_dir(nested).unwrap();
        std::fs::remove_dir(root).unwrap();
    }
}
