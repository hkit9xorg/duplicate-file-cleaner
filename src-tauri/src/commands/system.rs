//! Command he thong: mo file, mo Explorer tai file, Properties,
//! chon thu muc bang dialog, xem truoc file.

use std::path::Path;

use dup_core::models::FilePreview;
use tauri::AppHandle;
use tauri_plugin_dialog::DialogExt;

/// Mo file bang ung dung mac dinh.
#[tauri::command]
pub fn open_file(path: String) -> Result<(), String> {
    let clean = dup_core::long_path::strip_extended_length_prefix(&path);
    if !Path::new(&clean).exists() {
        return Err(format!("File không còn tồn tại: {clean}"));
    }
    open::that(&clean).map_err(|e| format!("Không mở được file: {e}"))
}

/// Mo thu muc chua file va chon san file do.
/// Windows: explorer /select,"path".
#[tauri::command]
pub fn reveal_in_explorer(path: String) -> Result<(), String> {
    let clean = dup_core::long_path::strip_extended_length_prefix(&path);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        std::process::Command::new("explorer.exe")
            .raw_arg(format!("/select,\"{clean}\""))
            .spawn()
            .map_err(|e| format!("Không mở được Explorer: {e}"))?;
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .args(["-R", &clean])
            .spawn()
            .map_err(|e| format!("Không mở được Finder: {e}"))?;
        Ok(())
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        let parent = Path::new(&clean)
            .parent()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| ".".to_string());
        open::that(&parent).map_err(|e| format!("Không mở được thư mục chứa file: {e}"))
    }
}

/// Alt+Enter: mo cua so Properties cua Windows (ShellExecute verb
/// "properties"). He dieu hanh khac tra loi ro rang.
#[tauri::command]
pub fn open_properties(path: String) -> Result<(), String> {
    let clean = dup_core::long_path::strip_extended_length_prefix(&path);
    #[cfg(windows)]
    {
        use windows::core::PCWSTR;
        use windows::Win32::UI::Shell::ShellExecuteW;
        use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

        let verb: Vec<u16> = "properties".encode_utf16().chain([0]).collect();
        let file: Vec<u16> = clean.encode_utf16().chain([0]).collect();
        // SAFETY: verb/file la chuoi UTF-16 ket thuc bang NUL, song den
        // het loi goi; HWND None nghia la khong co cua so cha.
        let result = unsafe {
            ShellExecuteW(
                None,
                PCWSTR(verb.as_ptr()),
                PCWSTR(file.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            )
        };
        // ShellExecuteW tra HINSTANCE; gia tri > 32 la thanh cong.
        if result.0 as isize > 32 {
            Ok(())
        } else {
            Err(format!(
                "Không mở được Properties cho file (mã {}).",
                result.0 as isize
            ))
        }
    }
    #[cfg(not(windows))]
    {
        let _ = clean;
        Err("Properties (Alt+Enter) chỉ hỗ trợ trên Windows.".to_string())
    }
}

/// Mo dialog chon mot hoac nhieu thu muc.
#[tauri::command]
pub async fn pick_folders(app: AppHandle) -> Result<Vec<String>, String> {
    tauri::async_runtime::handle()
        .spawn_blocking(move || {
            let picked = app
                .dialog()
                .file()
                .set_title("Chọn thư mục")
                .blocking_pick_folders();
            let mut folders = Vec::new();
            if let Some(paths) = picked {
                for path in paths {
                    if let Ok(path_buf) = path.into_path() {
                        folders.push(path_buf.to_string_lossy().into_owned());
                    }
                }
            }
            folders
        })
        .await
        .map_err(|e| format!("Dialog chọn thư mục bị gián đoạn: {e}"))
}

/// Metadata + text preview (da che thong tin nhay cam o crate loi).
#[tauri::command]
pub async fn get_preview(path: String) -> Result<FilePreview, String> {
    tauri::async_runtime::handle()
        .spawn_blocking(move || dup_core::file_ops::file_preview(&path))
        .await
        .map_err(|e| format!("Tác vụ xem trước bị gián đoạn: {e}"))?
}
