mod commands;
mod core;
mod models;

use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use dup_core::pipeline::ScanControl;

/// Trang thai dung chung cua ung dung: mot co dieu khien pause/cancel dung
/// cho ca luot quet trung va luot quet nhay cam (khong chay hai luot cung luc).
pub struct AppState {
    pub control: Arc<ScanControl>,
    pub running: Arc<AtomicBool>,
}

impl AppState {
    fn new() -> Self {
        Self {
            control: Arc::new(ScanControl::new()),
            running: Arc::new(AtomicBool::new(false)),
        }
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState::new())
        .invoke_handler(tauri::generate_handler![
            commands::scanner::start_scan,
            commands::scanner::start_sensitive_scan,
            commands::scanner::pause_scan,
            commands::scanner::resume_scan,
            commands::scanner::cancel_scan,
            commands::file_ops::delete_files,
            commands::file_ops::clipboard_set_files,
            commands::file_ops::clipboard_paste,
            commands::file_ops::rename_file,
            commands::file_ops::copy_paths_text,
            commands::system::reveal_in_explorer,
            commands::system::open_file,
            commands::system::open_properties,
            commands::system::pick_folders,
            commands::system::get_preview,
            commands::tools::git_check_files,
            commands::tools::add_to_gitignore,
            commands::tools::delete_directories,
            commands::tools::start_library_scan,
            commands::tools::start_disk_scan,
            commands::tools::pick_save_path,
            commands::tools::pick_open_path,
            commands::tools::write_text_file,
            commands::tools::read_text_file,
            commands::tools::start_similar_scan,
            commands::tools::start_compare,
            commands::tools::replace_hardlinks,
        ])
        .run(tauri::generate_context!())
        .expect("khong khoi dong duoc Duplicate File Cleaner");
}
