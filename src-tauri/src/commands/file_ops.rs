//! Command thao tac file: xoa (Recycle Bin / vinh vien), clipboard file
//! that, dan file, doi ten, copy duong dan text.

use dup_core::models::{DeleteResult, PasteResult};

use crate::core::clipboard;

/// Xoa cac file: permanent=false dua vao Windows Recycle Bin (crate
/// `trash`), permanent=true xoa vinh vien. Ket qua tung file.
#[tauri::command]
pub async fn delete_files(paths: Vec<String>, permanent: bool) -> Result<DeleteResult, String> {
    tauri::async_runtime::handle()
        .spawn_blocking(move || dup_core::file_ops::delete_files(&paths, permanent))
        .await
        .map_err(|e| format!("Tác vụ xóa bị gián đoạn: {e}"))
}

/// Ctrl+C / Ctrl+X: ghi file that vao clipboard Windows (CF_HDROP).
#[tauri::command]
pub fn clipboard_set_files(paths: Vec<String>, is_cut: bool) -> Result<(), String> {
    clipboard::set_files(&paths, is_cut)
}

/// Ctrl+V: doc file tu clipboard Windows va dan vao thu muc dich.
/// Cut thi move; chi khi move thanh cong toan bo moi xoa clipboard
/// (coi nhu hoan tat cut). Trung ten tu them " - Copy", khong ghi de.
#[tauri::command]
pub async fn clipboard_paste(target_dir: String) -> Result<PasteResult, String> {
    tauri::async_runtime::handle()
        .spawn_blocking(move || {
            let clip = clipboard::get_files()?;
            let result = dup_core::file_ops::paste_files(&clip.paths, &target_dir, clip.is_cut)?;
            if clip.is_cut && result.errors.is_empty() {
                // Cut da hoan tat: xoa clipboard de khong dan lai lan nua.
                let _ = clipboard::clear();
            }
            Ok::<PasteResult, String>(result)
        })
        .await
        .map_err(|e| format!("Tác vụ dán bị gián đoạn: {e}"))?
}

/// F2: doi ten file, tra ve duong dan moi.
#[tauri::command]
pub fn rename_file(old_path: String, new_name: String) -> Result<String, String> {
    dup_core::file_ops::rename_file(&old_path, &new_name)
}

/// Ctrl+Shift+C: copy duong dan day du (text, moi dong mot duong dan).
#[tauri::command]
pub fn copy_paths_text(paths: Vec<String>) -> Result<(), String> {
    if paths.is_empty() {
        return Err("Chưa chọn file nào.".to_string());
    }
    clipboard::set_text(&paths.join("\r\n"))
}
