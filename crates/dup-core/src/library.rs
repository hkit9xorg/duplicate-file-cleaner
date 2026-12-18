//! Library/build directory statistics ("Thư viện ngốn đĩa").
//!
//! Walks the chosen roots looking for directories whose name is in the
//! exclude-dir-names list (node_modules, target, .venv, vendor, ...),
//! then stats each one recursively — sizes and file counts only, file
//! contents are never read.

use crate::long_path::io_path;
use crate::models::{
    LibraryEntry, LibraryFinished, LibraryOutcome, LibraryProgress, ScanConfig,
};
use crate::pipeline::{
    build_pool, is_excluded, modified_ms, normalize_exclude_dir_names, ScanControl,
};
use rayon::prelude::*;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::Instant;
use walkdir::WalkDir;

pub enum LibraryEvent {
    Progress(LibraryProgress),
    Found(LibraryEntry),
    Finished(LibraryFinished),
}

const SYSTEM_DIR_NAMES: [&str; 3] = ["$recycle.bin", "system volume information", "recycler"];

struct Candidate {
    path: PathBuf,
    name: String,
    parent_dir: String,
}

fn is_hidden_name(name: &str) -> bool {
    name.len() > 1 && name.starts_with('.')
}

/// Collect library directories under one root without descending into
/// them (a node_modules inside node_modules is counted as part of the
/// outer one). The root itself counts when its own name matches.
fn collect_candidates(
    root: &str,
    exclude_names: &[String],
    exclude_forms: &[String],
    skip_hidden: bool,
    skip_system: bool,
    control: &ScanControl,
    scanned_dirs: &AtomicUsize,
    candidates: &mut Vec<Candidate>,
) {
    let root_path = PathBuf::from(io_path(root));
    let root_name = root_path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    if exclude_names.contains(&root_name.to_lowercase()) && root_path.is_dir() {
        candidates.push(Candidate {
            parent_dir: root_path
                .parent()
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default(),
            name: root_name,
            path: root_path,
        });
        return;
    }

    let mut stack: Vec<PathBuf> = vec![root_path];
    while let Some(dir) = stack.pop() {
        if control.is_cancelled() {
            return;
        }
        scanned_dirs.fetch_add(1, Ordering::Relaxed);
        let entries = match std::fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(_) => continue,
        };
        for entry in entries.flatten() {
            let file_type = match entry.file_type() {
                Ok(file_type) => file_type,
                Err(_) => continue,
            };
            if !file_type.is_dir() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            let lower = name.to_lowercase();
            let path = entry.path();
            if exclude_names.contains(&lower) {
                candidates.push(Candidate {
                    parent_dir: dir.to_string_lossy().into_owned(),
                    name,
                    path,
                });
                continue;
            }
            if skip_system && SYSTEM_DIR_NAMES.contains(&lower.as_str()) {
                continue;
            }
            if skip_hidden && is_hidden_name(&name) {
                continue;
            }
            if is_excluded(&path, exclude_forms) {
                continue;
            }
            stack.push(path);
        }
    }
}

fn stat_tree(path: &Path, control: &ScanControl, skipped: &AtomicUsize) -> (u64, usize) {
    let mut total_bytes: u64 = 0;
    let mut file_count: usize = 0;
    for entry in WalkDir::new(path).follow_links(false) {
        if control.is_cancelled() {
            break;
        }
        match entry {
            Ok(entry) => {
                if entry.file_type().is_file() {
                    match entry.metadata() {
                        Ok(metadata) => {
                            total_bytes += metadata.len();
                            file_count += 1;
                        }
                        Err(_) => {
                            skipped.fetch_add(1, Ordering::Relaxed);
                        }
                    }
                }
            }
            Err(_) => {
                skipped.fetch_add(1, Ordering::Relaxed);
            }
        }
    }
    (total_bytes, file_count)
}

pub fn run_library_scan(
    config: &ScanConfig,
    control: &ScanControl,
    on_event: &(dyn Fn(LibraryEvent) + Sync),
) -> Result<LibraryOutcome, String> {
    if config.include_dirs.is_empty() {
        return Err("Chưa chọn thư mục cần quét".to_string());
    }
    let started = Instant::now();
    let exclude_names = normalize_exclude_dir_names(&config.exclude_dir_names);
    if exclude_names.is_empty() {
        return Err(
            "Danh sách loại trừ thư mục đang trống — bật \"Bỏ qua thư mục thư viện/build\" hoặc thêm tên thư mục trước."
                .to_string(),
        );
    }
    let exclude_forms = crate::pipeline::exclude_forms(&config.exclude_dirs);
    let scanned_dirs = AtomicUsize::new(0);
    let found_dirs = AtomicUsize::new(0);
    let total_bytes = AtomicU64::new(0);
    let total_files = AtomicUsize::new(0);
    let skipped = AtomicUsize::new(0);

    let emit_progress = |phase: &str, current: &str| {
        on_event(LibraryEvent::Progress(LibraryProgress {
            phase: phase.to_string(),
            scanned_dirs: scanned_dirs.load(Ordering::Relaxed),
            found_dirs: found_dirs.load(Ordering::Relaxed),
            total_bytes: total_bytes.load(Ordering::Relaxed),
            current_path: current.to_string(),
        }));
    };

    emit_progress("walking", "");
    let mut candidates: Vec<Candidate> = Vec::new();
    for root in &config.include_dirs {
        if control.is_cancelled() {
            break;
        }
        collect_candidates(
            root,
            &exclude_names,
            &exclude_forms,
            config.skip_hidden,
            config.skip_system,
            control,
            &scanned_dirs,
            &mut candidates,
        );
        emit_progress("walking", root);
    }

    emit_progress("sizing", "");
    let pool = build_pool(config.thread_count)?;
    let entries: Vec<LibraryEntry> = pool.install(|| {
        candidates
            .par_iter()
            .filter_map(|candidate| {
                if control.is_cancelled() {
                    return None;
                }
                let (size, file_count) = stat_tree(&candidate.path, control, &skipped);
                let modified = std::fs::metadata(&candidate.path)
                    .map(|m| modified_ms(&m))
                    .unwrap_or(0);
                let entry = LibraryEntry {
                    id: candidate.path.to_string_lossy().into_owned(),
                    path: candidate.path.to_string_lossy().into_owned(),
                    name: candidate.name.clone(),
                    parent_dir: candidate.parent_dir.clone(),
                    kind: candidate.name.to_lowercase(),
                    size,
                    file_count,
                    modified_ms: modified,
                    extension: String::new(),
                };
                found_dirs.fetch_add(1, Ordering::Relaxed);
                total_bytes.fetch_add(size, Ordering::Relaxed);
                total_files.fetch_add(file_count, Ordering::Relaxed);
                on_event(LibraryEvent::Found(entry.clone()));
                emit_progress("sizing", &entry.path);
                Some(entry)
            })
            .collect()
    });

    let mut entries = entries;
    entries.sort_by(|a, b| b.size.cmp(&a.size).then_with(|| a.path.cmp(&b.path)));
    let finished = LibraryFinished {
        total_time_ms: started.elapsed().as_millis() as u64,
        found_dirs: entries.len(),
        total_bytes: entries.iter().map(|e| e.size).sum(),
        total_files: entries.iter().map(|e| e.file_count).sum(),
        skipped_files_count: skipped.load(Ordering::Relaxed),
        cancelled: control.is_cancelled(),
    };
    on_event(LibraryEvent::Finished(finished.clone()));
    Ok(LibraryOutcome { entries, finished })
}
