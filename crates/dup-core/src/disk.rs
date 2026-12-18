//! Disk cleanup scan: largest files, old files, zero-byte files, empty
//! directories and broken Windows shortcuts (.lnk). Metadata only —
//! file contents are never read (except the small .lnk header itself).
//! Nothing is deleted here; the UI confirms every deletion.

use crate::long_path::io_path;
use crate::models::{
    DiskEntry, DiskFinished, DiskOptions, DiskOutcome, DiskProgress, ScanConfig,
};
use crate::pipeline::{
    extension_of, is_excluded, is_excluded_extension, modified_ms,
    normalize_exclude_dir_names, normalize_exclude_extensions, ScanControl,
};
use std::path::{Path, PathBuf};
use std::time::Instant;

pub enum DiskEvent {
    Progress(DiskProgress),
    Found(DiskEntry),
    Finished(DiskFinished),
}

const SYSTEM_DIR_NAMES: [&str; 3] = ["$recycle.bin", "system volume information", "recycler"];
const MAX_ENTRIES: usize = 200_000;

fn is_hidden_name(name: &str) -> bool {
    name.len() > 1 && name.starts_with('.')
}

// ---------------------------------------------------------------------------
// Minimal .lnk (MS-SHLLINK) target parser.
// ---------------------------------------------------------------------------

fn read_u16(data: &[u8], offset: usize) -> Option<u16> {
    data.get(offset..offset + 2)
        .map(|b| u16::from_le_bytes([b[0], b[1]]))
}

fn read_u32(data: &[u8], offset: usize) -> Option<u32> {
    data.get(offset..offset + 4)
        .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn read_ansi_z(data: &[u8], offset: usize) -> Option<String> {
    let slice = data.get(offset..)?;
    let end = slice.iter().position(|b| *b == 0)?;
    let text: String = slice[..end].iter().map(|b| *b as char).collect();
    if text.is_empty() {
        None
    } else {
        Some(text)
    }
}

fn read_utf16_z(data: &[u8], offset: usize) -> Option<String> {
    let mut units = Vec::new();
    let mut pos = offset;
    loop {
        let unit = read_u16(data, pos)?;
        if unit == 0 {
            break;
        }
        units.push(unit);
        pos += 2;
        if units.len() > 4096 {
            return None;
        }
    }
    let text = String::from_utf16_lossy(&units);
    if text.is_empty() {
        None
    } else {
        Some(text)
    }
}

fn expand_env_vars(path: &str) -> String {
    let mut out = String::new();
    let mut rest = path;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        match after.find('%') {
            Some(end) => {
                let name = &after[..end];
                match std::env::var(name) {
                    Ok(value) => out.push_str(&value),
                    Err(_) => {
                        out.push('%');
                        out.push_str(name);
                        out.push('%');
                    }
                }
                rest = &after[end + 1..];
            }
            None => {
                out.push_str(&rest[start..]);
                rest = "";
                break;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Extract the target path from .lnk file bytes. Returns None when the
/// shortcut carries no usable local target (e.g. network-only links we
/// cannot resolve, or a corrupt file).
pub fn parse_lnk_target(data: &[u8]) -> Option<String> {
    if data.len() < 76 {
        return None;
    }
    // HeaderSize must be 0x4C.
    if read_u32(data, 0)? != 0x4C {
        return None;
    }
    let flags = read_u32(data, 20)?;
    let unicode = flags & 0x80 != 0;
    let mut offset = 76usize;
    if flags & 0x01 != 0 {
        // LinkTargetIDList: u16 size + that many bytes.
        let size = read_u16(data, offset)? as usize;
        offset += 2 + size;
    }
    if flags & 0x02 != 0 {
        // LinkInfo.
        let link_info_start = offset;
        let link_info_size = read_u32(data, offset)? as usize;
        let header_size = read_u32(data, offset + 4)? as usize;
        let local_base_offset = read_u32(data, offset + 16)? as usize;
        let suffix_offset = read_u32(data, offset + 24)? as usize;
        let mut target: Option<String> = None;
        if header_size >= 0x24 {
            let local_base_unicode = read_u32(data, offset + 28)? as usize;
            let suffix_unicode = read_u32(data, offset + 32)? as usize;
            if local_base_unicode > 0 {
                target = read_utf16_z(data, link_info_start + local_base_unicode);
            }
            if let Some(base) = &target {
                if suffix_unicode > 0 {
                    if let Some(suffix) = read_utf16_z(data, link_info_start + suffix_unicode) {
                        target = Some(join_lnk_parts(base, &suffix));
                    }
                }
            }
        }
        if target.is_none() && local_base_offset > 0 {
            target = read_ansi_z(data, link_info_start + local_base_offset);
            if let Some(base) = &target {
                if suffix_offset > 0 {
                    if let Some(suffix) = read_ansi_z(data, link_info_start + suffix_offset) {
                        target = Some(join_lnk_parts(base, &suffix));
                    }
                }
            }
        }
        if let Some(target) = target {
            return Some(expand_env_vars(&target));
        }
        offset += link_info_size;
    }
    // StringData fallback: Name, RelativePath, WorkingDir, Arguments,
    // IconLocation — each u16 count + characters.
    let fields = [
        (0x04u32, false), // NAME_STRING
        (0x08, true),     // RELATIVE_PATH
        (0x10, false),    // WORKING_DIR
        (0x20, false),    // COMMAND_LINE_ARGUMENTS
        (0x40, false),    // ICON_LOCATION
    ];
    for (flag, is_relative) in fields {
        if flags & flag == 0 {
            continue;
        }
        let count = read_u16(data, offset)? as usize;
        offset += 2;
        let byte_len = if unicode { count * 2 } else { count };
        let raw = data.get(offset..offset + byte_len)?;
        if is_relative {
            let text = if unicode {
                let units: Vec<u16> = raw
                    .chunks_exact(2)
                    .map(|b| u16::from_le_bytes([b[0], b[1]]))
                    .collect();
                String::from_utf16_lossy(&units)
            } else {
                raw.iter().map(|b| *b as char).collect()
            };
            if !text.is_empty() {
                return Some(expand_env_vars(&text));
            }
        }
        offset += byte_len;
    }
    None
}

fn join_lnk_parts(base: &str, suffix: &str) -> String {
    if suffix.is_empty() || base.to_lowercase().ends_with(&suffix.to_lowercase()) {
        return base.to_string();
    }
    let separator = if base.ends_with('\\') || base.ends_with('/') {
        ""
    } else {
        "\\"
    };
    format!("{base}{separator}{suffix}")
}

fn lnk_target_exists(target: &str, lnk_parent: &Path) -> bool {
    let path = Path::new(target);
    if path.is_absolute() {
        Path::new(&io_path(target)).exists()
    } else {
        lnk_parent.join(path).exists()
    }
}

// ---------------------------------------------------------------------------
// The scan itself.
// ---------------------------------------------------------------------------

pub fn run_disk_scan(
    config: &ScanConfig,
    options: &DiskOptions,
    control: &ScanControl,
    on_event: &(dyn Fn(DiskEvent) + Sync),
) -> Result<DiskOutcome, String> {
    if config.include_dirs.is_empty() {
        return Err("Chưa chọn thư mục cần quét".to_string());
    }
    let started = Instant::now();
    let exclude_names = normalize_exclude_dir_names(&config.exclude_dir_names);
    let exclude_extensions = normalize_exclude_extensions(&config.exclude_extensions);
    let exclude_forms = crate::pipeline::exclude_forms(&config.exclude_dirs);

    let mut entries: Vec<DiskEntry> = Vec::new();
    let mut scanned_files: usize = 0;
    let mut skipped_files_count: usize = 0;
    let mut truncated = false;

    let emit_progress = |entries: &[DiskEntry], scanned: usize, current: &str| {
        on_event(DiskEvent::Progress(DiskProgress {
            phase: "walking".to_string(),
            scanned_files: scanned,
            found_items: entries.len(),
            total_bytes: entries.iter().map(|e| e.size).sum(),
            current_path: current.to_string(),
        }));
    };
    emit_progress(&entries, 0, "");

    'roots: for root in &config.include_dirs {
        let root_path = PathBuf::from(io_path(root));
        // Stack of (dir, is_root).
        let mut stack: Vec<(PathBuf, bool)> = vec![(root_path, true)];
        while let Some((dir, is_root)) = stack.pop() {
            if control.is_cancelled() {
                break 'roots;
            }
            if !control.wait_if_paused() {
                break 'roots;
            }
            let read = match std::fs::read_dir(&dir) {
                Ok(read) => read,
                Err(_) => {
                    skipped_files_count += 1;
                    continue;
                }
            };
            let mut child_count = 0usize;
            let mut subdirs: Vec<PathBuf> = Vec::new();
            for entry in read.flatten() {
                child_count += 1;
                let file_type = match entry.file_type() {
                    Ok(file_type) => file_type,
                    Err(_) => continue,
                };
                let name = entry.file_name().to_string_lossy().into_owned();
                let path = entry.path();
                if file_type.is_dir() {
                    let lower = name.to_lowercase();
                    if exclude_names.contains(&lower) {
                        continue;
                    }
                    if config.skip_system && SYSTEM_DIR_NAMES.contains(&lower.as_str()) {
                        continue;
                    }
                    if config.skip_hidden && is_hidden_name(&name) {
                        continue;
                    }
                    if is_excluded(&path, &exclude_forms) {
                        continue;
                    }
                    subdirs.push(path);
                    continue;
                }
                if !file_type.is_file() {
                    continue;
                }
                scanned_files += 1;
                if scanned_files % 512 == 0 {
                    emit_progress(&entries, scanned_files, &path.to_string_lossy());
                }
                if is_excluded_extension(&name, &exclude_extensions) {
                    continue;
                }
                let metadata = match entry.metadata() {
                    Ok(metadata) => metadata,
                    Err(_) => {
                        skipped_files_count += 1;
                        continue;
                    }
                };
                if config.skip_hidden && is_hidden_name(&name) {
                    continue;
                }
                let size = metadata.len();
                let modified = modified_ms(&metadata);
                let extension = extension_of(&path);
                let mut kinds: Vec<String> = Vec::new();
                let mut detail = String::new();
                if size == 0 {
                    kinds.push("zero".to_string());
                }
                if options.large_min_bytes > 0 && size >= options.large_min_bytes {
                    kinds.push("large".to_string());
                }
                if options.old_before_ms > 0
                    && modified > 0
                    && modified <= options.old_before_ms
                {
                    kinds.push("old".to_string());
                }
                if extension == "lnk" {
                    if let Ok(bytes) = std::fs::read(&path) {
                        if let Some(target) = parse_lnk_target(&bytes) {
                            if !lnk_target_exists(&target, &dir) {
                                kinds.push("broken_link".to_string());
                                detail = target;
                            }
                        }
                    }
                }
                if kinds.is_empty() {
                    continue;
                }
                if entries.len() >= MAX_ENTRIES {
                    truncated = true;
                    continue;
                }
                let entry = DiskEntry {
                    id: path.to_string_lossy().into_owned(),
                    path: path.to_string_lossy().into_owned(),
                    name: name.clone(),
                    parent_dir: dir.to_string_lossy().into_owned(),
                    kind: kinds[0].clone(),
                    kinds,
                    size,
                    modified_ms: modified,
                    extension,
                    detail,
                };
                on_event(DiskEvent::Found(entry.clone()));
                entries.push(entry);
            }
            if child_count == 0 && !is_root {
                // Truly empty directory (no files, no subdirectories).
                if entries.len() < MAX_ENTRIES {
                    let name = dir
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    let modified = std::fs::metadata(&dir)
                        .map(|m| modified_ms(&m))
                        .unwrap_or(0);
                    let entry = DiskEntry {
                        id: dir.to_string_lossy().into_owned(),
                        path: dir.to_string_lossy().into_owned(),
                        name,
                        parent_dir: dir
                            .parent()
                            .map(|p| p.to_string_lossy().into_owned())
                            .unwrap_or_default(),
                        kind: "empty_dir".to_string(),
                        kinds: vec!["empty_dir".to_string()],
                        size: 0,
                        modified_ms: modified,
                        extension: String::new(),
                        detail: String::new(),
                    };
                    on_event(DiskEvent::Found(entry.clone()));
                    entries.push(entry);
                } else {
                    truncated = true;
                }
            }
            stack.extend(subdirs.into_iter().map(|d| (d, false)));
        }
    }

    entries.sort_by(|a, b| {
        b.size
            .cmp(&a.size)
            .then_with(|| a.modified_ms.cmp(&b.modified_ms))
            .then_with(|| a.path.cmp(&b.path))
    });
    let finished = DiskFinished {
        total_time_ms: started.elapsed().as_millis() as u64,
        scanned_files,
        found_items: entries.len(),
        total_bytes: entries.iter().map(|e| e.size).sum(),
        skipped_files_count,
        truncated,
        cancelled: control.is_cancelled(),
    };
    on_event(DiskEvent::Finished(finished.clone()));
    Ok(DiskOutcome { entries, finished })
}
