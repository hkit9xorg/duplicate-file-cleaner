//! Command cong cu bo sung: kiem tra Git cho file nhay cam (read-only),
//! them vao .gitignore sau khi nguoi dung xac nhan, quet thu vien ngốn
//! dia, xoa thu muc vao Recycle Bin.

use std::sync::atomic::Ordering;

use dup_core::advanced::{run_compare, run_similar_scan, CompareEvent, SimilarEvent};
use dup_core::disk::{run_disk_scan, DiskEvent};
use dup_core::library::{run_library_scan, LibraryEvent};
use dup_core::models::{
    CompareFinished, DeleteResult, DiskFinished, DiskOptions, GitFileStatus,
    GitignoreAddResult, HardlinkPair, HardlinkResult, LibraryFinished, ScanConfig,
    SimilarFinished, SimilarImageOptions,
};
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_dialog::DialogExt;

use crate::AppState;

/// Kiem tra trang thai Git cua cac file nhay cam (chi doc, khong sua gi).
#[tauri::command]
pub async fn git_check_files(paths: Vec<String>) -> Result<Vec<GitFileStatus>, String> {
    tauri::async_runtime::handle()
        .spawn_blocking(move || dup_core::git::check_files(&paths))
        .await
        .map_err(|e| format!("Tác vụ kiểm tra Git bị gián đoạn: {e}"))
}

/// Them mot file vao .gitignore cua repo. Frontend chi goi sau khi nguoi
/// dung xac nhan trong modal neu ro file se sua.
#[tauri::command]
pub async fn add_to_gitignore(
    repo_root: String,
    relative_path: String,
) -> Result<GitignoreAddResult, String> {
    tauri::async_runtime::handle()
        .spawn_blocking(move || dup_core::git::add_to_gitignore(&repo_root, &relative_path))
        .await
        .map_err(|e| format!("Tác vụ sửa .gitignore bị gián đoạn: {e}"))?
}

/// Xoa thu muc (thu vien/build, thu muc rong) vao Recycle Bin / vinh vien.
#[tauri::command]
pub async fn delete_directories(
    paths: Vec<String>,
    permanent: bool,
) -> Result<DeleteResult, String> {
    tauri::async_runtime::handle()
        .spawn_blocking(move || dup_core::file_ops::delete_directories(&paths, permanent))
        .await
        .map_err(|e| format!("Tác vụ xóa thư mục bị gián đoạn: {e}"))
}

fn empty_library_finished() -> LibraryFinished {
    LibraryFinished {
        total_time_ms: 0,
        found_dirs: 0,
        total_bytes: 0,
        total_files: 0,
        skipped_files_count: 0,
        cancelled: false,
    }
}

/// Quet thu vien ngốn dia: chi stat dung luong, khong doc noi dung.
/// Events: library:progress / library:found / library:finished / library:error
#[tauri::command]
pub async fn start_library_scan(
    app: AppHandle,
    state: State<'_, AppState>,
    config: ScanConfig,
) -> Result<(), String> {
    if config.include_dirs.is_empty() {
        return Err("Chưa chọn thư mục nào để quét.".to_string());
    }
    if state.running.swap(true, Ordering::SeqCst) {
        return Err("Đang có một lượt quét chạy. Hãy chờ xong hoặc bấm Hủy.".to_string());
    }
    state.control.reset();
    let control = state.control.clone();
    let running = state.running.clone();
    let app_for_task = app.clone();
    tauri::async_runtime::handle().spawn_blocking(move || {
        let emit_app = app_for_task.clone();
        let result = run_library_scan(&config, &control, &move |event| match event {
            LibraryEvent::Progress(progress) => {
                let _ = emit_app.emit("library:progress", progress);
            }
            LibraryEvent::Found(entry) => {
                let _ = emit_app.emit("library:found", entry);
            }
            LibraryEvent::Finished(finished) => {
                let _ = emit_app.emit("library:finished", finished);
            }
        });
        if let Err(message) = result {
            let _ = app_for_task.emit("library:error", message);
            let _ = app_for_task.emit("library:finished", empty_library_finished());
        }
        running.store(false, Ordering::SeqCst);
    });
    Ok(())
}

fn empty_disk_finished() -> DiskFinished {
    DiskFinished {
        total_time_ms: 0,
        scanned_files: 0,
        found_items: 0,
        total_bytes: 0,
        skipped_files_count: 0,
        truncated: false,
        cancelled: false,
    }
}

/// Quet don dia: file lon / cu / 0 byte / thu muc rong / shortcut hong.
/// Events: disk:progress / disk:found / disk:finished / disk:error
#[tauri::command]
pub async fn start_disk_scan(
    app: AppHandle,
    state: State<'_, AppState>,
    config: ScanConfig,
    options: DiskOptions,
) -> Result<(), String> {
    if config.include_dirs.is_empty() {
        return Err("Chưa chọn thư mục nào để quét.".to_string());
    }
    if state.running.swap(true, Ordering::SeqCst) {
        return Err("Đang có một lượt quét chạy. Hãy chờ xong hoặc bấm Hủy.".to_string());
    }
    state.control.reset();
    let control = state.control.clone();
    let running = state.running.clone();
    let app_for_task = app.clone();
    tauri::async_runtime::handle().spawn_blocking(move || {
        let emit_app = app_for_task.clone();
        let result = run_disk_scan(&config, &options, &control, &move |event| match event {
            DiskEvent::Progress(progress) => {
                let _ = emit_app.emit("disk:progress", progress);
            }
            DiskEvent::Found(entry) => {
                let _ = emit_app.emit("disk:found", entry);
            }
            DiskEvent::Finished(finished) => {
                let _ = emit_app.emit("disk:finished", finished);
            }
        });
        if let Err(message) = result {
            let _ = app_for_task.emit("disk:error", message);
            let _ = app_for_task.emit("disk:finished", empty_disk_finished());
        }
        running.store(false, Ordering::SeqCst);
    });
    Ok(())
}

/// Dialog chon noi luu file bao cao/phien quet. Tra ve duong dan hoac rong.
#[tauri::command]
pub async fn pick_save_path(
    app: AppHandle,
    default_name: String,
    extensions: Vec<String>,
) -> Result<String, String> {
    tauri::async_runtime::handle()
        .spawn_blocking(move || {
            let ext_refs: Vec<&str> = extensions.iter().map(|e| e.as_str()).collect();
            let picked = app
                .dialog()
                .file()
                .set_title("Lưu file")
                .set_file_name(&default_name)
                .add_filter("File", &ext_refs)
                .blocking_save_file();
            match picked {
                Some(path) => path
                    .into_path()
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                None => String::new(),
            }
        })
        .await
        .map_err(|e| format!("Dialog lưu file bị gián đoạn: {e}"))
}

/// Dialog chon file phien quet JSON de mo lai.
#[tauri::command]
pub async fn pick_open_path(
    app: AppHandle,
    extensions: Vec<String>,
) -> Result<String, String> {
    tauri::async_runtime::handle()
        .spawn_blocking(move || {
            let ext_refs: Vec<&str> = extensions.iter().map(|e| e.as_str()).collect();
            let picked = app
                .dialog()
                .file()
                .set_title("Mở file")
                .add_filter("File", &ext_refs)
                .blocking_pick_file();
            match picked {
                Some(path) => path
                    .into_path()
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                None => String::new(),
            }
        })
        .await
        .map_err(|e| format!("Dialog mở file bị gián đoạn: {e}"))
}

/// Ghi file text (bao cao CSV/HTML, phien quet JSON) vao duong dan
/// nguoi dung da chon trong dialog.
#[tauri::command]
pub async fn write_text_file(path: String, content: String) -> Result<(), String> {
    tauri::async_runtime::handle()
        .spawn_blocking(move || {
            std::fs::write(&path, content)
                .map_err(|e| format!("Không ghi được file {path}: {e}"))
        })
        .await
        .map_err(|e| format!("Tác vụ ghi file bị gián đoạn: {e}"))?
}

/// Doc file text (phien quet JSON).
#[tauri::command]
pub async fn read_text_file(path: String) -> Result<String, String> {
    tauri::async_runtime::handle()
        .spawn_blocking(move || {
            std::fs::read_to_string(&path)
                .map_err(|e| format!("Không đọc được file {path}: {e}"))
        })
        .await
        .map_err(|e| format!("Tác vụ đọc file bị gián đoạn: {e}"))?
}


fn empty_similar_finished() -> SimilarFinished {
    SimilarFinished {
        total_time_ms: 0,
        scanned_files: 0,
        decoded_images: 0,
        found_groups: 0,
        grouped_images: 0,
        skipped_files_count: 0,
        truncated: false,
        cancelled: false,
    }
}

/// Quet anh gan giong nhau bang dHash.
/// Events: similar:progress / similar:group_found / similar:finished / similar:error
#[tauri::command]
pub async fn start_similar_scan(
    app: AppHandle,
    state: State<'_, AppState>,
    config: ScanConfig,
    options: SimilarImageOptions,
) -> Result<(), String> {
    if config.include_dirs.is_empty() {
        return Err("Chưa chọn thư mục nào để quét.".to_string());
    }
    if state.running.swap(true, Ordering::SeqCst) {
        return Err("Đang có một lượt quét chạy. Hãy chờ xong hoặc bấm Hủy.".to_string());
    }
    state.control.reset();
    let control = state.control.clone();
    let running = state.running.clone();
    let app_for_task = app.clone();
    tauri::async_runtime::handle().spawn_blocking(move || {
        let emit_app = app_for_task.clone();
        let result = run_similar_scan(&config, &options, &control, &move |event| match event {
            SimilarEvent::Progress(progress) => {
                let _ = emit_app.emit("similar:progress", progress);
            }
            SimilarEvent::GroupFound(group) => {
                let _ = emit_app.emit("similar:group_found", group);
            }
            SimilarEvent::Finished(finished) => {
                let _ = emit_app.emit("similar:finished", finished);
            }
        });
        if let Err(message) = result {
            let _ = app_for_task.emit("similar:error", message);
            let _ = app_for_task.emit("similar:finished", empty_similar_finished());
        }
        running.store(false, Ordering::SeqCst);
    });
    Ok(())
}

fn empty_compare_finished() -> CompareFinished {
    CompareFinished {
        total_time_ms: 0,
        scanned_a: 0,
        scanned_b: 0,
        duplicate_in_b: 0,
        only_a: 0,
        only_b: 0,
        duplicate_bytes: 0,
        skipped_files_count: 0,
        truncated: false,
        cancelled: false,
    }
}

/// So sanh hai thu muc A/B theo noi dung.
/// Events: compare:progress / compare:found / compare:finished / compare:error
#[tauri::command]
pub async fn start_compare(
    app: AppHandle,
    state: State<'_, AppState>,
    config: ScanConfig,
    dir_a: String,
    dir_b: String,
) -> Result<(), String> {
    if dir_a.trim().is_empty() || dir_b.trim().is_empty() {
        return Err("Hãy chọn cả thư mục A và thư mục B.".to_string());
    }
    if state.running.swap(true, Ordering::SeqCst) {
        return Err("Đang có một lượt quét chạy. Hãy chờ xong hoặc bấm Hủy.".to_string());
    }
    state.control.reset();
    let control = state.control.clone();
    let running = state.running.clone();
    let app_for_task = app.clone();
    tauri::async_runtime::handle().spawn_blocking(move || {
        let emit_app = app_for_task.clone();
        let result = run_compare(&config, &dir_a, &dir_b, &control, &move |event| match event {
            CompareEvent::Progress(progress) => {
                let _ = emit_app.emit("compare:progress", progress);
            }
            CompareEvent::Found(entry) => {
                let _ = emit_app.emit("compare:found", entry);
            }
            CompareEvent::Finished(finished) => {
                let _ = emit_app.emit("compare:finished", finished);
            }
        });
        if let Err(message) = result {
            let _ = app_for_task.emit("compare:error", message);
            let _ = app_for_task.emit("compare:finished", empty_compare_finished());
        }
        running.store(false, Ordering::SeqCst);
    });
    Ok(())
}

/// Thay cac file trung da tick bang hardlink toi file giu lai. Frontend chi
/// goi sau modal xac nhan; backend bam lai toan bo de chung minh giong het
/// truoc khi thay, tao hardlink tam roi doi ten de len.
#[tauri::command]
pub async fn replace_hardlinks(pairs: Vec<HardlinkPair>) -> Result<HardlinkResult, String> {
    tauri::async_runtime::handle()
        .spawn_blocking(move || dup_core::advanced::replace_with_hardlinks(&pairs))
        .await
        .map_err(|e| format!("Tác vụ thay hardlink bị gián đoạn: {e}"))
}
