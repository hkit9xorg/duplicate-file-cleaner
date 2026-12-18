//! Command cong cu bo sung: kiem tra Git cho file nhay cam (read-only),
//! them vao .gitignore sau khi nguoi dung xac nhan, quet thu vien ngốn
//! dia, xoa thu muc vao Recycle Bin.

use std::sync::atomic::Ordering;

use dup_core::disk::{run_disk_scan, DiskEvent};
use dup_core::library::{run_library_scan, LibraryEvent};
use dup_core::models::{
    DeleteResult, DiskFinished, DiskOptions, GitFileStatus, GitignoreAddResult,
    LibraryFinished, ScanConfig,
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
