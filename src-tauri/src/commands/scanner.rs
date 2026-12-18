//! Command quet: start/pause/resume/cancel cho luot quet trung va luot
//! quet nhay cam rieng. Ca hai chay tren thread nen (spawn_blocking) va
//! stream ket qua ve frontend bang Tauri event, khong chan UI.
//!
//! Events:
//! - "scan:progress" / "scan:group_found" / "scan:finished" / "scan:error"
//! - "sensitive:progress" / "sensitive:found" / "sensitive:finished" /
//!   "sensitive:error"

use std::sync::atomic::Ordering;

use dup_core::models::{ScanConfig, ScanFinished, SensitiveConfig, SensitiveFinished};
use dup_core::pipeline::{run_scan, ScanEvent};
use dup_core::sensitive::{run_sensitive_scan, SensitiveEvent};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::AppState;

/// Giu cho "dang quet"; tra Err neu da co mot luot quet dang chay.
fn claim_running(state: &AppState) -> Result<(), String> {
    if state.running.swap(true, Ordering::SeqCst) {
        return Err("Đang có một lượt quét chạy. Hãy chờ xong hoặc bấm Hủy.".to_string());
    }
    state.control.reset();
    Ok(())
}

fn empty_scan_finished() -> ScanFinished {
    ScanFinished {
        total_time_ms: 0,
        scanned_files: 0,
        candidate_files: 0,
        duplicate_groups_count: 0,
        total_files_in_groups: 0,
        total_reclaimable_bytes: 0,
        skipped_files_count: 0,
        skipped_excluded_extension: 0,
        skipped_excluded_dir: 0,
        skipped_samples: Vec::new(),
        cancelled: false,
    }
}

fn empty_sensitive_finished() -> SensitiveFinished {
    SensitiveFinished {
        total_time_ms: 0,
        scanned_files: 0,
        checked_files: 0,
        found_files: 0,
        skipped_too_large: 0,
        skipped_binary: 0,
        skipped_files_count: 0,
        skipped_excluded_extension: 0,
        skipped_excluded_dir: 0,
        skipped_samples: Vec::new(),
        cancelled: false,
    }
}

/// Bat dau quet file trung. Chi quet trung; KHONG doc noi dung tim nhay cam.
#[tauri::command]
pub async fn start_scan(
    app: AppHandle,
    state: State<'_, AppState>,
    mut config: ScanConfig,
) -> Result<(), String> {
    if config.include_dirs.is_empty() {
        return Err("Chưa chọn thư mục nào để quét.".to_string());
    }
    claim_running(&state)?;

    // Cache hash nam trong thu muc du lieu cua ung dung.
    if config.use_cache && config.cache_path.is_none() {
        if let Ok(dir) = app.path().app_data_dir() {
            let _ = std::fs::create_dir_all(&dir);
            config.cache_path = Some(
                dir.join("hash-cache.sqlite3")
                    .to_string_lossy()
                    .into_owned(),
            );
        }
    }

    let control = state.control.clone();
    let running = state.running.clone();
    let app_for_task = app.clone();
    tauri::async_runtime::handle().spawn_blocking(move || {
        let emit_app = app_for_task.clone();
        let result = run_scan(&config, &control, &move |event| match event {
            ScanEvent::Progress(progress) => {
                let _ = emit_app.emit("scan:progress", progress);
            }
            ScanEvent::GroupFound(group) => {
                let _ = emit_app.emit("scan:group_found", group);
            }
            ScanEvent::Finished(finished) => {
                let _ = emit_app.emit("scan:finished", finished);
            }
        });
        if let Err(message) = result {
            let _ = app_for_task.emit("scan:error", message);
            // Van gui finished de frontend mo khoa nut bam.
            let _ = app_for_task.emit("scan:finished", empty_scan_finished());
        }
        running.store(false, Ordering::SeqCst);
    });
    Ok(())
}

/// Bat dau luot quet nhay cam RIENG (password/email/SDT). Chi chay khi
/// nguoi dung bam nut "Quet nhay cam"; khong chay kem start_scan.
#[tauri::command]
pub async fn start_sensitive_scan(
    app: AppHandle,
    state: State<'_, AppState>,
    config: ScanConfig,
    sensitive: SensitiveConfig,
) -> Result<(), String> {
    if config.include_dirs.is_empty() {
        return Err("Chưa chọn thư mục nào để quét.".to_string());
    }
    if !sensitive.enabled {
        return Err("Tính năng đánh dấu file nhạy cảm đang tắt.".to_string());
    }
    claim_running(&state)?;

    let control = state.control.clone();
    let running = state.running.clone();
    let app_for_task = app.clone();
    tauri::async_runtime::handle().spawn_blocking(move || {
        let emit_app = app_for_task.clone();
        let result = run_sensitive_scan(&config, &sensitive, &control, &move |event| match event {
            SensitiveEvent::Progress(progress) => {
                let _ = emit_app.emit("sensitive:progress", progress);
            }
            SensitiveEvent::Found(finding) => {
                let _ = emit_app.emit("sensitive:found", finding);
            }
            SensitiveEvent::Finished(finished) => {
                let _ = emit_app.emit("sensitive:finished", finished);
            }
        });
        if let Err(message) = result {
            let _ = app_for_task.emit("sensitive:error", message);
            let _ = app_for_task.emit("sensitive:finished", empty_sensitive_finished());
        }
        running.store(false, Ordering::SeqCst);
    });
    Ok(())
}

#[tauri::command]
pub fn pause_scan(state: State<'_, AppState>) -> Result<(), String> {
    state.control.pause();
    Ok(())
}

#[tauri::command]
pub fn resume_scan(state: State<'_, AppState>) -> Result<(), String> {
    state.control.resume();
    Ok(())
}

#[tauri::command]
pub fn cancel_scan(state: State<'_, AppState>) -> Result<(), String> {
    state.control.cancel();
    Ok(())
}
