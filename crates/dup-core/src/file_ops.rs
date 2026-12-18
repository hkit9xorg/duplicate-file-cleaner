use crate::long_path::io_path;
use crate::models::{DeleteResult, DuplicateGroup, FileOpError, FilePreview, PasteResult};
use crate::pipeline::{extension_of, modified_ms};
use crate::sensitive::{is_text_extension, mask_sensitive_text};
use std::collections::HashSet;
use std::io::Read;
use std::path::{Path, PathBuf};

fn op_error(path: &str, message: String) -> FileOpError {
    FileOpError {
        path: path.to_string(),
        message,
    }
}

/// Delete files one by one; a failure on one file never blocks the others.
/// `permanent = false` sends files to the Recycle Bin / Trash.
pub fn delete_files(paths: &[String], permanent: bool) -> DeleteResult {
    let mut result = DeleteResult {
        deleted: Vec::new(),
        errors: Vec::new(),
    };
    for path in paths {
        let metadata = match std::fs::symlink_metadata(io_path(path)) {
            Ok(metadata) => metadata,
            Err(_) => {
                result
                    .errors
                    .push(op_error(path, "File không tồn tại".to_string()));
                continue;
            }
        };
        if metadata.is_dir() {
            result.errors.push(op_error(
                path,
                "Đây là thư mục, không phải file".to_string(),
            ));
            continue;
        }
        let outcome = if permanent {
            std::fs::remove_file(io_path(path)).map_err(|e| e.to_string())
        } else {
            // The trash crate works with the plain path.
            trash::delete(Path::new(path)).map_err(|e| e.to_string())
        };
        match outcome {
            Ok(()) => result.deleted.push(path.clone()),
            Err(message) => result.errors.push(op_error(path, message)),
        }
    }
    result
}

/// Delete directories one by one (library folders, empty folders).
/// `permanent = false` sends them to the Recycle Bin / Trash. Only ever
/// called after the user confirms in the UI with sizes shown.
pub fn delete_directories(paths: &[String], permanent: bool) -> DeleteResult {
    let mut result = DeleteResult {
        deleted: Vec::new(),
        errors: Vec::new(),
    };
    for path in paths {
        let metadata = match std::fs::symlink_metadata(io_path(path)) {
            Ok(metadata) => metadata,
            Err(_) => {
                result
                    .errors
                    .push(op_error(path, "Thư mục không tồn tại".to_string()));
                continue;
            }
        };
        if !metadata.is_dir() {
            result.errors.push(op_error(
                path,
                "Đây là file, không phải thư mục".to_string(),
            ));
            continue;
        }
        let outcome = if permanent {
            std::fs::remove_dir_all(io_path(path)).map_err(|e| e.to_string())
        } else {
            trash::delete(Path::new(path)).map_err(|e| e.to_string())
        };
        match outcome {
            Ok(()) => result.deleted.push(path.clone()),
            Err(message) => result.errors.push(op_error(path, message)),
        }
    }
    result
}

const RESERVED_NAMES: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

fn validate_new_name(new_name: &str) -> Result<(), String> {
    if new_name.trim().is_empty() {
        return Err("Tên file không được để trống".to_string());
    }
    if new_name == "." || new_name == ".." {
        return Err("Tên file không hợp lệ".to_string());
    }
    if new_name.chars().any(|c| {
        matches!(c, '/' | '\\' | '<' | '>' | ':' | '"' | '|' | '?' | '*') || (c as u32) < 0x20
    }) {
        return Err("Tên file chứa ký tự không hợp lệ: / \\ < > : \" | ? *".to_string());
    }
    if new_name.ends_with('.') || new_name.ends_with(' ') {
        return Err("Tên file không được kết thúc bằng dấu chấm hoặc khoảng trắng".to_string());
    }
    let stem = new_name.split('.').next().unwrap_or(new_name);
    if RESERVED_NAMES.contains(&stem.to_uppercase().as_str()) {
        return Err(format!("\"{stem}\" là tên dành riêng của Windows"));
    }
    Ok(())
}

/// Rename a file within its directory. Returns the new path.
pub fn rename_file(old_path: &str, new_name: &str) -> Result<String, String> {
    validate_new_name(new_name)?;
    if std::fs::symlink_metadata(io_path(old_path)).is_err() {
        return Err("File không tồn tại".to_string());
    }
    let old = Path::new(old_path);
    let parent = old.parent().unwrap_or_else(|| Path::new(""));
    let new_path_buf = parent.join(new_name);
    let new_path = new_path_buf.to_string_lossy().into_owned();
    if new_path == old_path {
        return Ok(new_path);
    }
    if std::fs::symlink_metadata(io_path(&new_path)).is_ok() {
        // Allow a case-only rename of the same file (Windows).
        let same_file = match (
            std::fs::canonicalize(io_path(old_path)),
            std::fs::canonicalize(io_path(&new_path)),
        ) {
            (Ok(a), Ok(b)) => a == b,
            _ => false,
        };
        if !same_file {
            return Err(format!("Đã có file tên \"{new_name}\" trong thư mục này"));
        }
    }
    std::fs::rename(io_path(old_path), io_path(&new_path))
        .map_err(|e| format!("Không đổi tên được: {e}"))?;
    Ok(new_path)
}

/// First free destination for `file_name` in `dir`, appending
/// " - Copy", " - Copy (2)", ... on name clashes. Never overwrites.
pub fn unique_destination(dir: &Path, file_name: &str) -> PathBuf {
    let candidate = dir.join(file_name);
    if std::fs::symlink_metadata(io_path(&candidate.to_string_lossy())).is_err() {
        return candidate;
    }
    let (stem, extension) = match file_name.rfind('.') {
        Some(idx) if idx > 0 => (&file_name[..idx], &file_name[idx + 1..]),
        _ => (file_name, ""),
    };
    let mut counter = 1usize;
    loop {
        let suffix = if counter == 1 {
            " - Copy".to_string()
        } else {
            format!(" - Copy ({counter})")
        };
        let name = if extension.is_empty() {
            format!("{stem}{suffix}")
        } else {
            format!("{stem}{suffix}.{extension}")
        };
        let candidate = dir.join(name);
        if std::fs::symlink_metadata(io_path(&candidate.to_string_lossy())).is_err() {
            return candidate;
        }
        counter += 1;
    }
}

fn same_dir(a: &Path, b: &Path) -> bool {
    match (
        std::fs::canonicalize(io_path(&a.to_string_lossy())),
        std::fs::canonicalize(io_path(&b.to_string_lossy())),
    ) {
        (Ok(x), Ok(y)) => x == y,
        _ => {
            let normalize = |p: &Path| {
                let s = p.to_string_lossy().replace('\\', "/");
                let s = s.trim_end_matches('/').to_string();
                if cfg!(windows) {
                    s.to_lowercase()
                } else {
                    s
                }
            };
            normalize(a) == normalize(b)
        }
    }
}

fn copy_preserving_mtime(
    source: &str,
    destination: &Path,
    metadata: &std::fs::Metadata,
) -> Result<(), String> {
    std::fs::copy(io_path(source), io_path(&destination.to_string_lossy()))
        .map_err(|e| e.to_string())?;
    if let Ok(modified) = metadata.modified() {
        let mtime = filetime::FileTime::from_system_time(modified);
        // filetime is the contracted crate for preserving mtime; its
        // set_file_mtime is deprecated in favour of std::fs::set_times but
        // remains functional.
        #[allow(deprecated)]
        let _ = filetime::set_file_mtime(io_path(&destination.to_string_lossy()), mtime);
    }
    Ok(())
}

/// Paste (copy or cut/move) files into `target_dir`. Name clashes get a
/// " - Copy" suffix; cutting within the same directory is a no-op success;
/// cross-device moves fall back to copy + remove. Per-file errors are
/// collected, never abort the whole batch.
pub fn paste_files(
    sources: &[String],
    target_dir: &str,
    is_cut: bool,
) -> Result<PasteResult, String> {
    let target = Path::new(target_dir);
    match std::fs::metadata(io_path(target_dir)) {
        Ok(metadata) if metadata.is_dir() => {}
        Ok(_) => return Err("Thư mục đích không phải là thư mục".to_string()),
        Err(_) => return Err("Thư mục đích không tồn tại".to_string()),
    }

    let mut result = PasteResult {
        created: Vec::new(),
        errors: Vec::new(),
        is_cut,
    };

    for source in sources {
        let metadata = match std::fs::metadata(io_path(source)) {
            Ok(metadata) => metadata,
            Err(_) => {
                result
                    .errors
                    .push(op_error(source, "File nguồn không tồn tại".to_string()));
                continue;
            }
        };
        if metadata.is_dir() {
            result
                .errors
                .push(op_error(source, "Không hỗ trợ dán thư mục".to_string()));
            continue;
        }
        let source_path = Path::new(source);
        let file_name = match source_path.file_name() {
            Some(name) => name.to_string_lossy().into_owned(),
            None => {
                result
                    .errors
                    .push(op_error(source, "Đường dẫn nguồn không hợp lệ".to_string()));
                continue;
            }
        };
        let source_parent = source_path.parent().unwrap_or_else(|| Path::new(""));
        if is_cut && same_dir(source_parent, target) {
            result.created.push(source.clone());
            continue;
        }
        let destination = unique_destination(target, &file_name);
        let destination_str = destination.to_string_lossy().into_owned();

        if is_cut {
            match std::fs::rename(io_path(source), io_path(&destination_str)) {
                Ok(()) => result.created.push(destination_str),
                Err(_) => {
                    // Cross-device (or other) rename failure: copy + remove.
                    // Re-check the destination so copy never overwrites.
                    let destination =
                        if std::fs::symlink_metadata(io_path(&destination_str)).is_ok() {
                            unique_destination(target, &file_name)
                        } else {
                            destination
                        };
                    let destination_str = destination.to_string_lossy().into_owned();
                    match copy_preserving_mtime(source, &destination, &metadata) {
                        Ok(()) => {
                            result.created.push(destination_str);
                            if let Err(err) = std::fs::remove_file(io_path(source)) {
                                result.errors.push(op_error(
                                    source,
                                    format!("Đã sao chép nhưng không xóa được file nguồn: {err}"),
                                ));
                            }
                        }
                        Err(message) => result.errors.push(op_error(source, message)),
                    }
                }
            }
        } else {
            match copy_preserving_mtime(source, &destination, &metadata) {
                Ok(()) => result.created.push(destination_str),
                Err(message) => result.errors.push(op_error(source, message)),
            }
        }
    }
    Ok(result)
}

const IMAGE_EXTENSIONS: [&str; 11] = [
    "jpg", "jpeg", "png", "gif", "bmp", "webp", "svg", "ico", "tif", "tiff", "avif",
];

/// Metadata + a masked text preview (first 64 KiB) for text-like files.
/// Sensitive values in the preview are always masked.
pub fn file_preview(path: &str) -> Result<FilePreview, String> {
    let metadata =
        std::fs::metadata(io_path(path)).map_err(|_| "File không tồn tại".to_string())?;
    let path_buf = Path::new(path);
    let name = path_buf
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let parent_dir = path_buf
        .parent()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();
    let extension = extension_of(path_buf);
    let is_image = IMAGE_EXTENSIONS.contains(&extension.as_str());

    let text_preview = if extension.is_empty() || is_text_extension(&extension) {
        read_text_preview(path)
    } else {
        None
    };

    Ok(FilePreview {
        path: path.to_string(),
        name,
        parent_dir,
        size: metadata.len(),
        modified_ms: modified_ms(&metadata),
        extension,
        is_image,
        text_preview,
    })
}

fn read_text_preview(path: &str) -> Option<String> {
    let file = std::fs::File::open(io_path(path)).ok()?;
    let mut bytes = Vec::new();
    file.take(64 * 1024).read_to_end(&mut bytes).ok()?;
    let text = if bytes.starts_with(&[0xFF, 0xFE]) {
        decode_utf16(&bytes[2..], true)
    } else if bytes.starts_with(&[0xFE, 0xFF]) {
        decode_utf16(&bytes[2..], false)
    } else {
        if bytes.contains(&0) {
            return None;
        }
        let text = String::from_utf8_lossy(&bytes).into_owned();
        text.strip_prefix('\u{feff}')
            .map(|s| s.to_string())
            .unwrap_or(text)
    };
    Some(mask_sensitive_text(&text))
}

fn decode_utf16(bytes: &[u8], little_endian: bool) -> String {
    let units: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|pair| {
            if little_endian {
                u16::from_le_bytes([pair[0], pair[1]])
            } else {
                u16::from_be_bytes([pair[0], pair[1]])
            }
        })
        .collect();
    char::decode_utf16(units)
        .map(|r| r.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect()
}

/// Ids of groups where every file is selected (deleting them all would
/// remove every copy) — used for the whole-group deletion warning.
pub fn groups_fully_selected(groups: &[DuplicateGroup], selected: &HashSet<String>) -> Vec<String> {
    groups
        .iter()
        .filter(|group| {
            !group.files.is_empty() && group.files.iter().all(|file| selected.contains(&file.id))
        })
        .map(|group| group.id.clone())
        .collect()
}
