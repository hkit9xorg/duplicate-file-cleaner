//! Advanced duplicate tools (package 3):
//! - perceptually similar images via 64-bit dHash,
//! - two-folder A/B comparison by content hash,
//! - replacing exact duplicates with hardlinks (same volume only).
//!
//! Nothing here deletes or rewrites user files on its own: the similar and
//! compare scans are read-only, and hardlink replacement only runs for the
//! explicit pairs the UI sends after a confirmation modal, after re-hashing
//! both files to prove they are byte-identical.

use crate::hasher;
use crate::long_path::io_path;
#[cfg(windows)]
use crate::long_path::strip_extended_length_prefix;
use crate::models::{
    CompareEntry, CompareFinished, CompareOutcome, CompareProgress, FileOpError, HardlinkPair,
    HardlinkResult, ScanConfig, SimilarFinished, SimilarGroup, SimilarImage, SimilarImageOptions,
    SimilarOutcome, SimilarProgress,
};
use crate::pipeline::{build_pool, walk_collect, RawFile, ScanControl, SkipCollector};
use rayon::prelude::*;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

pub const IMAGE_EXTENSIONS: [&str; 6] = ["jpg", "jpeg", "png", "bmp", "webp", "gif"];
const DEFAULT_MAX_IMAGES: usize = 20_000;
const MAX_COMPARE_ENTRIES: usize = 200_000;

// ---------------------------------------------------------------------------
// Similar images (dHash)
// ---------------------------------------------------------------------------

pub enum SimilarEvent {
    Progress(SimilarProgress),
    GroupFound(SimilarGroup),
    Finished(SimilarFinished),
}

/// 64-bit difference hash from a 9x8 grayscale grid: each bit says whether
/// a pixel is brighter than its right neighbour.
pub fn dhash_from_grid(grid: &[[u8; 9]; 8]) -> u64 {
    let mut hash: u64 = 0;
    for row in grid.iter() {
        for x in 0..8 {
            hash = (hash << 1) | u64::from(row[x] > row[x + 1]);
        }
    }
    hash
}

pub fn hamming_distance(a: u64, b: u64) -> u32 {
    (a ^ b).count_ones()
}

/// Box-average a grayscale image down to the 9x8 grid dHash needs.
/// Implemented by hand so the result is deterministic and cheap.
fn gray_grid(gray: &image::GrayImage) -> [[u8; 9]; 8] {
    let (w, h) = gray.dimensions();
    let mut grid = [[0u8; 9]; 8];
    for (gy, row) in grid.iter_mut().enumerate() {
        let y0 = (gy as u32 * h / 8).min(h.saturating_sub(1));
        let y1 = (((gy as u32 + 1) * h / 8).max(y0 + 1)).min(h);
        for (gx, cell) in row.iter_mut().enumerate() {
            let x0 = (gx as u32 * w / 9).min(w.saturating_sub(1));
            let x1 = (((gx as u32 + 1) * w / 9).max(x0 + 1)).min(w);
            let mut sum: u64 = 0;
            let mut count: u64 = 0;
            for y in y0..y1 {
                for x in x0..x1 {
                    sum += u64::from(gray.get_pixel(x, y).0[0]);
                    count += 1;
                }
            }
            *cell = if count == 0 { 0 } else { (sum / count) as u8 };
        }
    }
    grid
}

fn decode_dhash(path: &str) -> Result<(u32, u32, u64), String> {
    let mut reader = image::ImageReader::open(io_path(path))
        .map_err(|e| format!("Không mở được ảnh: {e}"))?;
    reader = reader
        .with_guessed_format()
        .map_err(|e| format!("Không nhận diện được định dạng ảnh: {e}"))?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(30_000);
    limits.max_image_height = Some(30_000);
    limits.max_alloc = Some(512 * 1024 * 1024);
    reader.limits(limits);
    let img = reader.decode().map_err(|e| format!("Không giải mã được ảnh: {e}"))?;
    let (width, height) = (img.width(), img.height());
    if width == 0 || height == 0 {
        return Err("Ảnh có kích thước 0".to_string());
    }
    let gray = img.to_luma8();
    Ok((width, height, dhash_from_grid(&gray_grid(&gray))))
}

struct DecodedImage {
    file: RawFile,
    width: u32,
    height: u32,
    hash: u64,
}

/// Scan the configured folders for perceptually similar images.
/// Respects exclude dirs / exclude dir names / exclude extensions / hidden /
/// system settings and the min/max size filter; the file-type extension
/// filter is ignored here (only image extensions are ever decoded).
pub fn run_similar_scan(
    config: &ScanConfig,
    options: &SimilarImageOptions,
    control: &ScanControl,
    on_event: &(dyn Fn(SimilarEvent) + Sync),
) -> Result<SimilarOutcome, String> {
    if config.include_dirs.is_empty() {
        return Err("Chưa chọn thư mục cần quét".to_string());
    }
    let started = Instant::now();
    let threshold = options.threshold.min(64);
    let max_images = if options.max_images == 0 {
        DEFAULT_MAX_IMAGES
    } else {
        options.max_images
    };
    let skipped = SkipCollector::new();
    let skipped_ext = AtomicUsize::new(0);
    let skipped_dir = AtomicUsize::new(0);

    let walk = walk_collect(
        config,
        control,
        false,
        &skipped,
        &skipped_ext,
        &skipped_dir,
        &|scanned, path| {
            on_event(SimilarEvent::Progress(SimilarProgress {
                phase: "walking".to_string(),
                scanned_files: scanned,
                decoded_images: 0,
                found_groups: 0,
                skipped_files_count: skipped.count(),
                current_path: path.to_string(),
            }));
        },
    );

    let mut candidates: Vec<RawFile> = walk
        .files
        .into_iter()
        .filter(|f| IMAGE_EXTENSIONS.contains(&f.extension.as_str()))
        .filter(|f| f.size >= config.min_size_bytes)
        .filter(|f| config.max_size_bytes.map_or(true, |max| f.size <= max))
        .collect();
    candidates.sort_by(|a, b| b.size.cmp(&a.size).then_with(|| a.path.cmp(&b.path)));
    let truncated = candidates.len() > max_images;
    candidates.truncate(max_images);

    let decoded_count = AtomicUsize::new(0);
    let pool = build_pool(config.thread_count)?;
    let mut decoded: Vec<DecodedImage> = pool.install(|| {
        candidates
            .par_iter()
            .filter_map(|file| {
                if !control.wait_if_paused() {
                    return None;
                }
                let result = decode_dhash(&file.path);
                let done = decoded_count.fetch_add(1, Ordering::Relaxed) + 1;
                if done % 32 == 0 || done == candidates.len() {
                    on_event(SimilarEvent::Progress(SimilarProgress {
                        phase: "decoding".to_string(),
                        scanned_files: walk.scanned_files,
                        decoded_images: done,
                        found_groups: 0,
                        skipped_files_count: skipped.count(),
                        current_path: file.path.clone(),
                    }));
                }
                match result {
                    Ok((width, height, hash)) => Some(DecodedImage {
                        file: file.clone(),
                        width,
                        height,
                        hash,
                    }),
                    Err(message) => {
                        skipped.add(&file.path, message);
                        None
                    }
                }
            })
            .collect()
    });
    // Stable order regardless of decode completion order.
    decoded.sort_by(|a, b| a.file.path.cmp(&b.file.path));

    // Union-find grouping by Hamming distance. O(n^2) on hashes only,
    // bounded by max_images; exact-hash buckets short-circuit the common
    // case but the pairwise pass also links near-identical variants.
    let n = decoded.len();
    let mut parent: Vec<usize> = (0..n).collect();
    fn find(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    if !control.is_cancelled() {
        for i in 0..n {
            if i % 256 == 0 && control.is_cancelled() {
                break;
            }
            for j in (i + 1)..n {
                if hamming_distance(decoded[i].hash, decoded[j].hash) <= threshold {
                    let (ri, rj) = (find(&mut parent, i), find(&mut parent, j));
                    if ri != rj {
                        parent[rj] = ri;
                    }
                }
            }
        }
    }
    let mut by_root: HashMap<usize, Vec<usize>> = HashMap::new();
    for i in 0..n {
        let root = find(&mut parent, i);
        by_root.entry(root).or_default().push(i);
    }
    let mut member_lists: Vec<Vec<usize>> = by_root
        .into_values()
        .filter(|members| members.len() >= 2)
        .collect();
    // Biggest potential saving first.
    let reclaim_of = |members: &[usize]| -> u64 {
        let total: u64 = members.iter().map(|&i| decoded[i].file.size).sum();
        let largest = members.iter().map(|&i| decoded[i].file.size).max().unwrap_or(0);
        total.saturating_sub(largest)
    };
    member_lists.sort_by(|a, b| reclaim_of(b).cmp(&reclaim_of(a)));

    let mut groups: Vec<SimilarGroup> = Vec::new();
    for (gi, members) in member_lists.iter().enumerate() {
        let mut max_distance = 0u32;
        let mut closest: Vec<u32> = vec![64; members.len()];
        for (a, &i) in members.iter().enumerate() {
            for (b, &j) in members.iter().enumerate() {
                if a == b {
                    continue;
                }
                let d = hamming_distance(decoded[i].hash, decoded[j].hash);
                if d < closest[a] {
                    closest[a] = d;
                }
                if d > max_distance {
                    max_distance = d;
                }
            }
        }
        let mut files: Vec<SimilarImage> = members
            .iter()
            .enumerate()
            .map(|(a, &i)| {
                let d = &decoded[i];
                SimilarImage {
                    id: d.file.path.clone(),
                    path: d.file.path.clone(),
                    name: d.file.name.clone(),
                    parent_dir: d.file.parent_dir.clone(),
                    size: d.file.size,
                    modified_ms: d.file.modified_ms,
                    extension: d.file.extension.clone(),
                    width: d.width,
                    height: d.height,
                    dhash: format!("{:016x}", d.hash),
                    similarity: ((64 - closest[a].min(64)) * 100 + 32) / 64,
                }
            })
            .collect();
        files.sort_by(|a, b| b.size.cmp(&a.size).then_with(|| a.path.cmp(&b.path)));
        let group = SimilarGroup {
            id: format!("similar-{gi}"),
            reclaimable_bytes: reclaim_of(members),
            files,
            max_distance,
        };
        on_event(SimilarEvent::GroupFound(group.clone()));
        groups.push(group);
    }

    let finished = SimilarFinished {
        total_time_ms: started.elapsed().as_millis() as u64,
        scanned_files: walk.scanned_files,
        decoded_images: decoded.len(),
        found_groups: groups.len(),
        grouped_images: groups.iter().map(|g| g.files.len()).sum(),
        skipped_files_count: skipped.count(),
        truncated,
        cancelled: walk.cancelled || control.is_cancelled(),
    };
    on_event(SimilarEvent::Finished(finished.clone()));
    Ok(SimilarOutcome { groups, finished })
}

// ---------------------------------------------------------------------------
// Two-folder A/B comparison
// ---------------------------------------------------------------------------

pub enum CompareEvent {
    Progress(CompareProgress),
    Found(CompareEntry),
    Finished(CompareFinished),
}

fn collect_side(
    config: &ScanConfig,
    dir: &str,
    control: &ScanControl,
    skipped: &SkipCollector,
) -> (Vec<RawFile>, usize, bool) {
    let mut side_config = config.clone();
    side_config.include_dirs = vec![dir.to_string()];
    let skipped_ext = AtomicUsize::new(0);
    let skipped_dir = AtomicUsize::new(0);
    let walk = walk_collect(
        &side_config,
        control,
        false,
        skipped,
        &skipped_ext,
        &skipped_dir,
        &|_, _| {},
    );
    (walk.files, walk.scanned_files, walk.cancelled)
}

/// Hash the files whose size exists on the other side: partial hash first,
/// full hash only when the partial hash also exists on the other side.
/// Returns full-hash -> file indexes for this side.
fn full_hashes_for(
    files: &[RawFile],
    other_sizes: &HashSet<u64>,
    other_partials: &HashSet<String>,
    control: &ScanControl,
    skipped: &SkipCollector,
    hashed: &AtomicUsize,
) -> (HashMap<String, Vec<usize>>, Vec<Option<String>>) {
    // Pass 1: partial hashes for size candidates.
    let mut partials: Vec<Option<String>> = vec![None; files.len()];
    let mut partial_is_full: Vec<bool> = vec![false; files.len()];
    for (i, file) in files.iter().enumerate() {
        if !other_sizes.contains(&file.size) {
            continue;
        }
        if !control.wait_if_paused() {
            break;
        }
        match hasher::partial_hash(Path::new(&file.path), file.size, control) {
            Ok((hash, is_full)) => {
                partials[i] = Some(hash);
                partial_is_full[i] = is_full;
                hashed.fetch_add(1, Ordering::Relaxed);
            }
            Err(err) => skipped.add(&file.path, format!("Không băm được file: {err}")),
        }
    }
    // Pass 2: full hash where the partial hash might match the other side.
    // When `other_partials` is empty this is the first side: full-hash every
    // partial candidate so the second side can compare against it.
    let mut by_full: HashMap<String, Vec<usize>> = HashMap::new();
    let mut full_of: Vec<Option<String>> = vec![None; files.len()];
    for (i, file) in files.iter().enumerate() {
        let Some(partial) = &partials[i] else { continue };
        if !other_partials.is_empty() && !other_partials.contains(partial) {
            continue;
        }
        if !control.wait_if_paused() {
            break;
        }
        let full = if partial_is_full[i] {
            Ok(partial.clone())
        } else {
            hasher::full_hash(Path::new(&file.path), control)
        };
        match full {
            Ok(hash) => {
                by_full.entry(hash.clone()).or_default().push(i);
                full_of[i] = Some(hash);
            }
            Err(err) => skipped.add(&file.path, format!("Không băm được file: {err}")),
        }
    }
    (by_full, full_of)
}

fn partial_set(
    files: &[RawFile],
    other_sizes: &HashSet<u64>,
    control: &ScanControl,
    skipped: &SkipCollector,
) -> HashSet<String> {
    let mut set = HashSet::new();
    for file in files {
        if !other_sizes.contains(&file.size) || !control.wait_if_paused() {
            continue;
        }
        match hasher::partial_hash(Path::new(&file.path), file.size, control) {
            Ok((hash, _)) => {
                set.insert(hash);
            }
            Err(err) => skipped.add(&file.path, format!("Không băm được file: {err}")),
        }
    }
    set
}

/// Compare folder A against folder B by content:
/// A files that already have an identical copy in B, A-only, B-only.
/// Read-only; respects the same exclusion settings as the other scans.
pub fn run_compare(
    config: &ScanConfig,
    dir_a: &str,
    dir_b: &str,
    control: &ScanControl,
    on_event: &(dyn Fn(CompareEvent) + Sync),
) -> Result<CompareOutcome, String> {
    if dir_a.trim().is_empty() || dir_b.trim().is_empty() {
        return Err("Hãy chọn cả thư mục A và thư mục B".to_string());
    }
    let started = Instant::now();
    let skipped = SkipCollector::new();
    let (files_a, scanned_a, cancelled_a) = collect_side(config, dir_a, control, &skipped);
    on_event(CompareEvent::Progress(CompareProgress {
        phase: "walking".to_string(),
        scanned_a,
        scanned_b: 0,
        hashed_files: 0,
        found_items: 0,
        current_path: dir_b.to_string(),
    }));
    let (files_b, scanned_b, cancelled_b) = collect_side(config, dir_b, control, &skipped);

    let sizes_a: HashSet<u64> = files_a.iter().map(|f| f.size).collect();
    let sizes_b: HashSet<u64> = files_b.iter().map(|f| f.size).collect();
    let hashed = AtomicUsize::new(0);

    // B partials first so A only full-hashes plausible matches, then the
    // symmetric pass for B-only detection.
    let partials_b = partial_set(&files_b, &sizes_a, control, &skipped);
    let (full_b, full_of_b) =
        full_hashes_for(&files_b, &sizes_a, &HashSet::new(), control, &skipped, &hashed);
    on_event(CompareEvent::Progress(CompareProgress {
        phase: "hashing".to_string(),
        scanned_a,
        scanned_b,
        hashed_files: hashed.load(Ordering::Relaxed),
        found_items: 0,
        current_path: dir_a.to_string(),
    }));
    let (full_a, full_of_a) =
        full_hashes_for(&files_a, &sizes_b, &partials_b, control, &skipped, &hashed);

    let mut entries: Vec<CompareEntry> = Vec::new();
    let mut duplicate_in_b = 0usize;
    let mut only_a = 0usize;
    let mut only_b = 0usize;
    let mut duplicate_bytes = 0u64;
    let mut truncated = false;

    let push_entry = |entry: CompareEntry,
                          entries: &mut Vec<CompareEntry>,
                          truncated: &mut bool| {
        if entries.len() >= MAX_COMPARE_ENTRIES {
            *truncated = true;
            return;
        }
        on_event(CompareEvent::Found(entry.clone()));
        entries.push(entry);
    };

    for (i, file) in files_a.iter().enumerate() {
        let counterpart = full_of_a[i]
            .as_ref()
            .and_then(|hash| full_b.get(hash))
            .and_then(|idxs| idxs.first())
            .map(|&j| files_b[j].path.clone());
        let (status, counterpart) = match counterpart {
            Some(path) => {
                duplicate_in_b += 1;
                duplicate_bytes += file.size;
                ("duplicate_in_b", path)
            }
            None => {
                only_a += 1;
                ("only_a", String::new())
            }
        };
        push_entry(
            CompareEntry {
                id: file.path.clone(),
                path: file.path.clone(),
                name: file.name.clone(),
                parent_dir: file.parent_dir.clone(),
                size: file.size,
                modified_ms: file.modified_ms,
                extension: file.extension.clone(),
                side: "a".to_string(),
                status: status.to_string(),
                counterpart,
            },
            &mut entries,
            &mut truncated,
        );
    }
    for (j, file) in files_b.iter().enumerate() {
        let in_a = full_of_b[j]
            .as_ref()
            .map_or(false, |hash| full_a.contains_key(hash));
        if in_a {
            continue;
        }
        only_b += 1;
        push_entry(
            CompareEntry {
                id: file.path.clone(),
                path: file.path.clone(),
                name: file.name.clone(),
                parent_dir: file.parent_dir.clone(),
                size: file.size,
                modified_ms: file.modified_ms,
                extension: file.extension.clone(),
                side: "b".to_string(),
                status: "only_b".to_string(),
                counterpart: String::new(),
            },
            &mut entries,
            &mut truncated,
        );
    }
    // Duplicates first (the cleanup candidates), then A-only, then B-only;
    // largest first inside each status.
    let rank = |status: &str| match status {
        "duplicate_in_b" => 0,
        "only_a" => 1,
        _ => 2,
    };
    entries.sort_by(|a, b| {
        rank(&a.status)
            .cmp(&rank(&b.status))
            .then_with(|| b.size.cmp(&a.size))
            .then_with(|| a.path.cmp(&b.path))
    });

    let finished = CompareFinished {
        total_time_ms: started.elapsed().as_millis() as u64,
        scanned_a,
        scanned_b,
        duplicate_in_b,
        only_a,
        only_b,
        duplicate_bytes,
        skipped_files_count: skipped.count(),
        truncated,
        cancelled: cancelled_a || cancelled_b || control.is_cancelled(),
    };
    on_event(CompareEvent::Finished(finished.clone()));
    Ok(CompareOutcome { entries, finished })
}

// ---------------------------------------------------------------------------
// Hardlink replacement
// ---------------------------------------------------------------------------

fn op_error(path: &str, message: String) -> FileOpError {
    FileOpError { path: path.to_string(), message }
}

/// Volume identity for the same-volume check. Windows: drive letter or UNC
/// share root (hardlinks cannot cross volumes; NTFS is required, which the
/// hard_link call itself enforces with an error). Unix: device id.
fn volume_key(path: &Path, metadata: &std::fs::Metadata) -> String {
    #[cfg(windows)]
    {
        let _ = metadata;
        let text = strip_extended_length_prefix(&path.to_string_lossy())
            .replace('/', "\\")
            .to_lowercase();
        if let Some(rest) = text.strip_prefix("\\\\") {
            // UNC: \\server\share\...
            let mut parts = rest.split('\\').filter(|p| !p.is_empty());
            let server = parts.next().unwrap_or("");
            let share = parts.next().unwrap_or("");
            format!("unc:{server}\\{share}")
        } else if text.len() >= 2 && text.as_bytes()[1] == b':' {
            format!("drive:{}", &text[..2])
        } else {
            format!("path:{text}")
        }
    }
    #[cfg(not(windows))]
    {
        use std::os::unix::fs::MetadataExt;
        let _ = path;
        format!("dev:{}", metadata.dev())
    }
}

fn same_file(a: &Path, b: &Path, ma: &std::fs::Metadata, mb: &std::fs::Metadata) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let _ = (a, b);
        ma.dev() == mb.dev() && ma.ino() == mb.ino()
    }
    #[cfg(not(unix))]
    {
        let _ = (ma, mb);
        match (
            std::fs::canonicalize(io_path(&a.to_string_lossy())),
            std::fs::canonicalize(io_path(&b.to_string_lossy())),
        ) {
            (Ok(x), Ok(y)) => x == y,
            _ => false,
        }
    }
}

fn temp_link_path(replace: &Path) -> PathBuf {
    let parent = replace.parent().unwrap_or_else(|| Path::new(""));
    let pid = std::process::id();
    for counter in 0..1000u32 {
        let candidate = parent.join(format!(".dfc-hardlink-{pid}-{counter}.tmp"));
        if std::fs::symlink_metadata(io_path(&candidate.to_string_lossy())).is_err() {
            return candidate;
        }
    }
    parent.join(format!(".dfc-hardlink-{pid}-fallback.tmp"))
}

/// Replace each `replace_path` with a hardlink to `keep_path`.
///
/// Safety contract, per pair:
/// - both must be existing regular files on the same volume,
/// - sizes must match and a fresh full XXH3 hash must prove the contents
///   are byte-identical right now (scan results are never trusted),
/// - the hardlink is created under a temporary name in the destination
///   folder first, then renamed over the destination; any failure before
///   the rename removes the temporary link and leaves the original file
///   untouched. The destination path keeps existing throughout.
pub fn replace_with_hardlinks(pairs: &[HardlinkPair]) -> HardlinkResult {
    let control = ScanControl::new();
    let mut result = HardlinkResult {
        replaced: Vec::new(),
        saved_bytes: 0,
        errors: Vec::new(),
    };
    for pair in pairs {
        match replace_one(pair, &control) {
            Ok(saved) => {
                result.saved_bytes += saved;
                result.replaced.push(pair.replace_path.clone());
            }
            Err(message) => result.errors.push(op_error(&pair.replace_path, message)),
        }
    }
    result
}

fn replace_one(pair: &HardlinkPair, control: &ScanControl) -> Result<u64, String> {
    let keep = Path::new(&pair.keep_path);
    let replace = Path::new(&pair.replace_path);
    let keep_meta = std::fs::metadata(io_path(&pair.keep_path))
        .map_err(|_| "File giữ lại không tồn tại".to_string())?;
    let replace_meta = std::fs::metadata(io_path(&pair.replace_path))
        .map_err(|_| "File cần thay không tồn tại".to_string())?;
    if !keep_meta.is_file() || !replace_meta.is_file() {
        return Err("Chỉ thay được file thường, không thay thư mục".to_string());
    }
    if same_file(keep, replace, &keep_meta, &replace_meta) {
        return Err("Hai đường dẫn đã là cùng một file (đã là hardlink)".to_string());
    }
    if volume_key(keep, &keep_meta) != volume_key(replace, &replace_meta) {
        return Err(
            "Khác ổ/volume — hardlink chỉ dùng được trong cùng một ổ NTFS".to_string(),
        );
    }
    if keep_meta.len() != replace_meta.len() {
        return Err("Dung lượng hai file khác nhau, không thay".to_string());
    }
    let keep_hash = hasher::full_hash(keep, control)
        .map_err(|e| format!("Không băm được file giữ lại: {e}"))?;
    let replace_hash = hasher::full_hash(replace, control)
        .map_err(|e| format!("Không băm được file cần thay: {e}"))?;
    if keep_hash != replace_hash {
        return Err("Nội dung hai file không còn giống hệt nhau, không thay".to_string());
    }

    let temp = temp_link_path(replace);
    let temp_str = temp.to_string_lossy().into_owned();
    std::fs::hard_link(io_path(&pair.keep_path), io_path(&temp_str)).map_err(|e| {
        format!("Không tạo được hardlink tạm (ổ có thể không phải NTFS): {e}")
    })?;
    // Verify the temporary link really carries the keeper's content/size
    // before it replaces anything.
    let verified = std::fs::metadata(io_path(&temp_str))
        .map(|m| m.len() == keep_meta.len())
        .unwrap_or(false);
    if !verified {
        let _ = std::fs::remove_file(io_path(&temp_str));
        return Err("Hardlink tạm không hợp lệ, đã hủy và giữ nguyên file gốc".to_string());
    }
    match std::fs::rename(io_path(&temp_str), io_path(&pair.replace_path)) {
        Ok(()) => Ok(replace_meta.len()),
        Err(err) => {
            let _ = std::fs::remove_file(io_path(&temp_str));
            Err(format!(
                "Không đổi tên hardlink đè lên file đích (file gốc vẫn nguyên vẹn): {err}"
            ))
        }
    }
}
