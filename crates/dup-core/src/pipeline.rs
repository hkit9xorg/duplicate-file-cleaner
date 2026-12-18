use crate::cache::HashCache;
use crate::hasher;
use crate::long_path::{io_path, strip_extended_length_prefix};
use crate::models::{
    DuplicateGroup, FileItem, ScanConfig, ScanFinished, ScanOutcome, ScanProgress, SkippedFile,
};
use rayon::prelude::*;
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use walkdir::WalkDir;

// ---------------------------------------------------------------------------
// Scan control (pause / cancel), shared by duplicate and sensitive scans.
// ---------------------------------------------------------------------------

#[derive(Debug, Default)]
pub struct ScanControl {
    paused: AtomicBool,
    cancelled: AtomicBool,
}

impl ScanControl {
    pub fn new() -> Self {
        ScanControl {
            paused: AtomicBool::new(false),
            cancelled: AtomicBool::new(false),
        }
    }

    pub fn pause(&self) {
        self.paused.store(true, Ordering::SeqCst);
    }

    pub fn resume(&self) {
        self.paused.store(false, Ordering::SeqCst);
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
        // Wake any waiter so it can observe the cancellation.
        self.paused.store(false, Ordering::SeqCst);
    }

    pub fn reset(&self) {
        self.paused.store(false, Ordering::SeqCst);
        self.cancelled.store(false, Ordering::SeqCst);
    }

    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::SeqCst)
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }

    /// Block while paused. Returns `false` if the scan was cancelled.
    pub fn wait_if_paused(&self) -> bool {
        loop {
            if self.is_cancelled() {
                return false;
            }
            if !self.is_paused() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
    }
}

pub enum ScanEvent {
    Progress(ScanProgress),
    GroupFound(DuplicateGroup),
    Finished(ScanFinished),
}

// ---------------------------------------------------------------------------
// Shared walking helpers (also used by the sensitive scan).
// ---------------------------------------------------------------------------

const SYSTEM_DIR_NAMES: [&str; 3] = ["$recycle.bin", "system volume information", "recycler"];
const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
const FILE_ATTRIBUTE_SYSTEM: u32 = 0x4;
pub(crate) const SKIPPED_SAMPLES_CAP: usize = 100;

#[derive(Debug, Clone)]
pub(crate) struct RawFile {
    pub path: String,
    pub name: String,
    pub parent_dir: String,
    pub size: u64,
    pub modified_ms: i64,
    pub extension: String,
}

#[derive(Debug, Default)]
pub(crate) struct SkipCollector {
    count: AtomicUsize,
    samples: Mutex<Vec<SkippedFile>>,
}

impl SkipCollector {
    pub(crate) fn new() -> Self {
        SkipCollector::default()
    }

    pub(crate) fn add(&self, path: &str, reason: String) {
        self.count.fetch_add(1, Ordering::Relaxed);
        if let Ok(mut samples) = self.samples.lock() {
            if samples.len() < SKIPPED_SAMPLES_CAP {
                samples.push(SkippedFile {
                    path: path.to_string(),
                    reason,
                });
            }
        }
    }

    pub(crate) fn count(&self) -> usize {
        self.count.load(Ordering::Relaxed)
    }

    pub(crate) fn samples(&self) -> Vec<SkippedFile> {
        match self.samples.lock() {
            Ok(samples) => samples.clone(),
            Err(poisoned) => poisoned.into_inner().clone(),
        }
    }
}

pub(crate) struct WalkOutcome {
    pub files: Vec<RawFile>,
    /// Regular files encountered in non-pruned directories (before
    /// size/extension filtering).
    pub scanned_files: usize,
    pub cancelled: bool,
}

pub(crate) fn modified_ms(metadata: &std::fs::Metadata) -> i64 {
    match metadata.modified() {
        Ok(time) => match time.duration_since(UNIX_EPOCH) {
            Ok(d) => d.as_millis() as i64,
            Err(e) => -(e.duration().as_millis() as i64),
        },
        Err(_) => 0,
    }
}

pub(crate) fn extension_of(path: &Path) -> String {
    path.extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

fn file_attributes(metadata: &std::fs::Metadata) -> u32 {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        metadata.file_attributes()
    }
    #[cfg(not(windows))]
    {
        let _ = metadata;
        0
    }
}

fn is_hidden_name(name: &str) -> bool {
    name.len() > 1 && name.starts_with('.')
}

fn normalize_path_str(path: &str) -> String {
    let stripped = strip_extended_length_prefix(path);
    let mut normalized = stripped.replace('\\', "/");
    while normalized.len() > 1 && normalized.ends_with('/') {
        normalized.pop();
    }
    if cfg!(windows) {
        normalized = normalized.to_lowercase();
    }
    normalized
}

/// All normalized forms (as given + canonicalized) of the exclude dirs.
pub(crate) fn exclude_forms(exclude_dirs: &[String]) -> Vec<String> {
    let mut forms = Vec::new();
    for dir in exclude_dirs {
        if dir.trim().is_empty() {
            continue;
        }
        forms.push(normalize_path_str(dir));
        if let Ok(canonical) = std::fs::canonicalize(io_path(dir)) {
            forms.push(normalize_path_str(&canonical.to_string_lossy()));
        }
    }
    forms
}

pub(crate) fn is_excluded(path: &Path, forms: &[String]) -> bool {
    if forms.is_empty() {
        return false;
    }
    let mut candidates = vec![normalize_path_str(&path.to_string_lossy())];
    if let Ok(canonical) = std::fs::canonicalize(io_path(&path.to_string_lossy())) {
        candidates.push(normalize_path_str(&canonical.to_string_lossy()));
    }
    forms.iter().any(|form| {
        candidates
            .iter()
            .any(|cand| cand == form || cand.starts_with(&format!("{form}/")))
    })
}

/// Normalize user-entered exclude extensions: trim, drop a leading
/// "*." or ".", lowercase, dedupe. "d.ts" stays "d.ts" (compound).
pub(crate) fn normalize_exclude_extensions(list: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for raw in list {
        let mut e = raw.trim().to_lowercase();
        if let Some(rest) = e.strip_prefix("*.") {
            e = rest.to_string();
        }
        while let Some(rest) = e.strip_prefix('.') {
            e = rest.to_string();
        }
        if !e.is_empty() && !out.contains(&e) {
            out.push(e);
        }
    }
    out
}

/// True when the file name ends with ".<ext>" for an excluded extension
/// (case-insensitive). Files without an extension never match.
pub(crate) fn is_excluded_extension(name: &str, exclude_extensions: &[String]) -> bool {
    if exclude_extensions.is_empty() {
        return false;
    }
    let lower = name.to_lowercase();
    exclude_extensions
        .iter()
        .any(|ext| lower.ends_with(&format!(".{ext}")))
}

/// Normalize user-entered exclude dir names: trim, take the last path
/// segment if a path was pasted, lowercase, dedupe. ".next" keeps its dot.
pub(crate) fn normalize_exclude_dir_names(list: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for raw in list {
        let trimmed = raw.trim().trim_end_matches(['/', '\\']);
        let last = trimmed
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or("")
            .trim()
            .to_lowercase();
        if !last.is_empty() && last != "." && last != ".." && !out.contains(&last) {
            out.push(last);
        }
    }
    out
}

/// Recursively collect regular files under `config.include_dirs`.
///
/// Never follows symlinks/junctions. Applies exclude dirs, `skip_hidden`
/// and `skip_system` from the config, but NOT size/extension filters
/// (callers apply their own). When `keep_sensitive_hidden` is true, hidden
/// files with a sensitive-looking name (e.g. `.env`) are kept even if
/// `skip_hidden` is on — they are exactly what the sensitive scan hunts.
pub(crate) fn walk_collect(
    config: &ScanConfig,
    control: &ScanControl,
    keep_sensitive_hidden: bool,
    skipped: &SkipCollector,
    skipped_excluded_extension: &AtomicUsize,
    skipped_excluded_dir: &AtomicUsize,
    on_progress: &(dyn Fn(usize, &str) + Sync),
) -> WalkOutcome {
    let forms = exclude_forms(&config.exclude_dirs);
    let exclude_extensions = normalize_exclude_extensions(&config.exclude_extensions);
    let exclude_dir_names = normalize_exclude_dir_names(&config.exclude_dir_names);
    let skip_hidden = config.skip_hidden;
    let skip_system = config.skip_system;
    let mut files: Vec<RawFile> = Vec::new();
    let mut scanned_files: usize = 0;
    let mut cancelled = false;

    'roots: for root in &config.include_dirs {
        if control.is_cancelled() {
            cancelled = true;
            break;
        }
        let walker = WalkDir::new(io_path(root)).follow_links(false).into_iter();
        let mut iter = walker.filter_entry(|entry| {
            if entry.depth() == 0 {
                return true;
            }
            if !entry.file_type().is_dir() {
                return true;
            }
            let name = entry.file_name().to_string_lossy();
            // Library/build dir names are pruned at any depth. Depth 0
            // (the root the user picked) already returned true above, so
            // pointing the scan straight at a node_modules still scans it.
            if exclude_dir_names.contains(&name.to_lowercase()) {
                skipped_excluded_dir.fetch_add(1, Ordering::Relaxed);
                return false;
            }
            if skip_system && SYSTEM_DIR_NAMES.contains(&name.to_lowercase().as_str()) {
                return false;
            }
            if skip_hidden && is_hidden_name(&name) {
                return false;
            }
            if is_excluded(entry.path(), &forms) {
                return false;
            }
            if skip_hidden || skip_system {
                if let Ok(metadata) = entry.metadata() {
                    let attrs = file_attributes(&metadata);
                    if skip_hidden && attrs & FILE_ATTRIBUTE_HIDDEN != 0 {
                        return false;
                    }
                    if skip_system && attrs & FILE_ATTRIBUTE_SYSTEM != 0 {
                        return false;
                    }
                }
            }
            true
        });

        for entry in &mut iter {
            if !control.wait_if_paused() {
                cancelled = true;
                break 'roots;
            }
            let entry = match entry {
                Ok(entry) => entry,
                Err(err) => {
                    let path = err
                        .path()
                        .map(|p| p.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    skipped.add(&path, format!("Không đọc được: {err}"));
                    continue;
                }
            };
            let file_type = entry.file_type();
            let path_str = entry.path().to_string_lossy().into_owned();
            if file_type.is_symlink() {
                skipped.add(
                    &path_str,
                    "Bỏ qua liên kết tượng trưng (symlink/junction)".to_string(),
                );
                continue;
            }
            if !file_type.is_file() {
                continue;
            }
            scanned_files += 1;
            if scanned_files % 256 == 0 {
                on_progress(scanned_files, &path_str);
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            // Exclude by extension right at walk time, before metadata
            // reads / hashing / content checks, so it really saves time
            // on trees like node_modules.
            if is_excluded_extension(&name, &exclude_extensions) {
                skipped_excluded_extension.fetch_add(1, Ordering::Relaxed);
                continue;
            }
            let metadata = match entry.metadata() {
                Ok(metadata) => metadata,
                Err(err) => {
                    skipped.add(&path_str, format!("Không đọc được thông tin file: {err}"));
                    continue;
                }
            };
            let attrs = file_attributes(&metadata);
            if skip_hidden
                && (is_hidden_name(&name) || attrs & FILE_ATTRIBUTE_HIDDEN != 0)
                && !(keep_sensitive_hidden && crate::sensitive::is_sensitive_filename(&name))
            {
                continue;
            }
            if skip_system && attrs & FILE_ATTRIBUTE_SYSTEM != 0 {
                continue;
            }
            let parent_dir = entry
                .path()
                .parent()
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default();
            files.push(RawFile {
                extension: extension_of(entry.path()),
                path: path_str,
                name,
                parent_dir,
                size: metadata.len(),
                modified_ms: modified_ms(&metadata),
            });
        }
    }

    WalkOutcome {
        files,
        scanned_files,
        cancelled: cancelled || control.is_cancelled(),
    }
}

pub(crate) fn build_pool(thread_count: usize) -> Result<rayon::ThreadPool, String> {
    rayon::ThreadPoolBuilder::new()
        .num_threads(thread_count.clamp(1, 64))
        .build()
        .map_err(|e| format!("Không tạo được nhóm luồng xử lý: {e}"))
}

// ---------------------------------------------------------------------------
// Duplicate scan.
// ---------------------------------------------------------------------------

struct PartialDone {
    file: RawFile,
    partial_hash: String,
    is_full: bool,
    cached_full: Option<String>,
}

struct FullDone {
    file: RawFile,
    partial_hash: String,
    full_hash: String,
}

/// Verify the file still has the size/mtime seen while walking.
fn verify_unchanged(file: &RawFile, skipped: &SkipCollector) -> bool {
    match std::fs::metadata(io_path(&file.path)) {
        Ok(metadata) => {
            if metadata.len() != file.size || modified_ms(&metadata) != file.modified_ms {
                skipped.add(&file.path, "File đã thay đổi trong lúc quét".to_string());
                false
            } else {
                true
            }
        }
        Err(err) => {
            skipped.add(&file.path, format!("Không đọc được file: {err}"));
            false
        }
    }
}

pub fn run_scan(
    config: &ScanConfig,
    control: &ScanControl,
    on_event: &(dyn Fn(ScanEvent) + Sync),
) -> Result<ScanOutcome, String> {
    if config.include_dirs.is_empty() {
        return Err("Chưa chọn thư mục cần quét".to_string());
    }
    let started = Instant::now();
    let skipped = SkipCollector::new();
    let hashed_files = AtomicUsize::new(0);
    let skipped_excluded_extension = AtomicUsize::new(0);
    let skipped_excluded_dir = AtomicUsize::new(0);
    let groups_found = AtomicUsize::new(0);
    let reclaimable = AtomicU64::new(0);

    let emit_progress = |phase: &str, scanned: usize, candidate: usize, current: &str| {
        on_event(ScanEvent::Progress(ScanProgress {
            phase: phase.to_string(),
            scanned_files: scanned,
            candidate_files: candidate,
            hashed_files: hashed_files.load(Ordering::Relaxed),
            current_path: current.to_string(),
            duplicate_groups_count: groups_found.load(Ordering::Relaxed),
            reclaimable_bytes: reclaimable.load(Ordering::Relaxed),
            skipped_files_count: skipped.count(),
            skipped_excluded_extension: skipped_excluded_extension.load(Ordering::Relaxed),
            skipped_excluded_dir: skipped_excluded_dir.load(Ordering::Relaxed),
        }));
    };

    emit_progress("walking", 0, 0, "");
    let walk = walk_collect(
        config,
        control,
        false,
        &skipped,
        &skipped_excluded_extension,
        &skipped_excluded_dir,
        &|scanned, current| {
            emit_progress("walking", scanned, 0, current);
        },
    );
    let scanned_files = walk.scanned_files;

    // Size / extension filters, then group by size.
    let wanted_extensions: Vec<String> = config
        .extensions
        .iter()
        .map(|e| e.trim().trim_start_matches('.').to_lowercase())
        .filter(|e| !e.is_empty())
        .collect();
    let mut by_size: HashMap<u64, Vec<RawFile>> = HashMap::new();
    for file in walk.files {
        if file.size < config.min_size_bytes {
            continue;
        }
        if let Some(max) = config.max_size_bytes {
            if file.size > max {
                continue;
            }
        }
        if !wanted_extensions.is_empty() && !wanted_extensions.contains(&file.extension) {
            continue;
        }
        by_size.entry(file.size).or_default().push(file);
    }
    let mut buckets: Vec<(u64, Vec<RawFile>)> = by_size
        .into_iter()
        .filter(|(_, files)| files.len() >= 2)
        .collect();
    let candidate_files: usize = buckets.iter().map(|(_, files)| files.len()).sum();
    // Biggest potential saving first, so groups stream in usefully.
    buckets.sort_by(|a, b| {
        let saving_a = a.0.saturating_mul((a.1.len() - 1) as u64);
        let saving_b = b.0.saturating_mul((b.1.len() - 1) as u64);
        saving_b.cmp(&saving_a).then_with(|| b.0.cmp(&a.0))
    });

    let cache: Option<HashCache> = if config.use_cache {
        let cache_path = match &config.cache_path {
            Some(path) => std::path::PathBuf::from(path),
            None => std::env::temp_dir().join("duplicate-file-cleaner-cache.sqlite3"),
        };
        Some(HashCache::open(&cache_path)?)
    } else {
        None
    };

    let pool = build_pool(config.thread_count)?;
    let mut groups: Vec<DuplicateGroup> = Vec::new();
    let mut total_files_in_groups: usize = 0;
    let mut total_reclaimable: u64 = 0;

    pool.install(|| {
        for (size, bucket) in &buckets {
            if control.is_cancelled() {
                break;
            }
            let current = bucket.first().map(|f| f.path.as_str()).unwrap_or("");
            emit_progress("partial_hash", scanned_files, candidate_files, current);

            // Stage 1: partial hash in parallel.
            let partials: Vec<PartialDone> = bucket
                .par_iter()
                .filter_map(|file| {
                    if control.is_cancelled() {
                        return None;
                    }
                    if !verify_unchanged(file, &skipped) {
                        return None;
                    }
                    let (cached_partial, cached_full) = match &cache {
                        Some(cache) => cache.get(&file.path, file.size, file.modified_ms),
                        None => (None, None),
                    };
                    let is_full = file.size <= hasher::PARTIAL_CHUNK * 2;
                    let partial_hash = match cached_partial {
                        Some(hash) => hash,
                        None => {
                            match hasher::partial_hash(Path::new(&file.path), file.size, control) {
                                Ok((hash, _)) => {
                                    if let Some(cache) = &cache {
                                        cache.put_partial(
                                            &file.path,
                                            file.size,
                                            file.modified_ms,
                                            &hash,
                                        );
                                        if is_full {
                                            cache.put_full(
                                                &file.path,
                                                file.size,
                                                file.modified_ms,
                                                &hash,
                                            );
                                        }
                                    }
                                    hash
                                }
                                Err(err) => {
                                    if !control.is_cancelled() {
                                        skipped.add(
                                            &file.path,
                                            format!("Không đọc được file để băm: {err}"),
                                        );
                                    }
                                    return None;
                                }
                            }
                        }
                    };
                    hashed_files.fetch_add(1, Ordering::Relaxed);
                    Some(PartialDone {
                        file: file.clone(),
                        partial_hash,
                        is_full,
                        cached_full,
                    })
                })
                .collect();

            // Stage 2: group by partial hash, full-hash the survivors.
            let mut by_partial: HashMap<String, Vec<PartialDone>> = HashMap::new();
            for done in partials {
                by_partial
                    .entry(done.partial_hash.clone())
                    .or_default()
                    .push(done);
            }
            for (_, same_partial) in by_partial.into_iter().filter(|(_, v)| v.len() >= 2) {
                if control.is_cancelled() {
                    break;
                }
                let current = same_partial
                    .first()
                    .map(|d| d.file.path.as_str())
                    .unwrap_or("");
                emit_progress("full_hash", scanned_files, candidate_files, current);

                let fulls: Vec<FullDone> = same_partial
                    .par_iter()
                    .filter_map(|done| {
                        if control.is_cancelled() {
                            return None;
                        }
                        let full_hash = if done.is_full {
                            done.partial_hash.clone()
                        } else if let Some(hash) = &done.cached_full {
                            hash.clone()
                        } else {
                            match hasher::full_hash(Path::new(&done.file.path), control) {
                                Ok(hash) => {
                                    if let Some(cache) = &cache {
                                        cache.put_full(
                                            &done.file.path,
                                            done.file.size,
                                            done.file.modified_ms,
                                            &hash,
                                        );
                                    }
                                    hash
                                }
                                Err(err) => {
                                    if !control.is_cancelled() {
                                        skipped.add(
                                            &done.file.path,
                                            format!("Không đọc được file để băm: {err}"),
                                        );
                                    }
                                    return None;
                                }
                            }
                        };
                        Some(FullDone {
                            file: done.file.clone(),
                            partial_hash: done.partial_hash.clone(),
                            full_hash,
                        })
                    })
                    .collect();

                let mut by_full: HashMap<String, Vec<FullDone>> = HashMap::new();
                for done in fulls {
                    by_full
                        .entry(done.full_hash.clone())
                        .or_default()
                        .push(done);
                }
                let mut full_groups: Vec<(String, Vec<FullDone>)> =
                    by_full.into_iter().filter(|(_, v)| v.len() >= 2).collect();
                full_groups.sort_by(|a, b| a.0.cmp(&b.0));
                for (hash, members) in full_groups {
                    let mut files: Vec<FileItem> = members
                        .into_iter()
                        .map(|done| FileItem {
                            id: done.file.path.clone(),
                            path: done.file.path,
                            name: done.file.name,
                            parent_dir: done.file.parent_dir,
                            size: done.file.size,
                            modified_ms: done.file.modified_ms,
                            extension: done.file.extension,
                            partial_hash: Some(done.partial_hash),
                            full_hash: Some(done.full_hash),
                        })
                        .collect();
                    files.sort_by(|a, b| a.path.cmp(&b.path));
                    let reclaimable_bytes = size.saturating_mul((files.len() - 1) as u64);
                    total_files_in_groups += files.len();
                    total_reclaimable += reclaimable_bytes;
                    groups_found.fetch_add(1, Ordering::Relaxed);
                    reclaimable.fetch_add(reclaimable_bytes, Ordering::Relaxed);
                    let group = DuplicateGroup {
                        id: hash.clone(),
                        hash,
                        size: *size,
                        files,
                        reclaimable_bytes,
                    };
                    on_event(ScanEvent::GroupFound(group.clone()));
                    groups.push(group);
                }
            }
        }
    });

    emit_progress("full_hash", scanned_files, candidate_files, "");
    let finished = ScanFinished {
        total_time_ms: started.elapsed().as_millis() as u64,
        scanned_files,
        candidate_files,
        duplicate_groups_count: groups.len(),
        total_files_in_groups,
        total_reclaimable_bytes: total_reclaimable,
        skipped_files_count: skipped.count(),
        skipped_excluded_extension: skipped_excluded_extension.load(Ordering::Relaxed),
        skipped_excluded_dir: skipped_excluded_dir.load(Ordering::Relaxed),
        skipped_samples: skipped.samples(),
        cancelled: walk.cancelled || control.is_cancelled(),
    };
    on_event(ScanEvent::Finished(finished.clone()));
    Ok(ScanOutcome { groups, finished })
}

/// Current time in epoch milliseconds (helper for callers/tests).
pub fn now_ms() -> i64 {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(d) => d.as_millis() as i64,
        Err(_) => 0,
    }
}
