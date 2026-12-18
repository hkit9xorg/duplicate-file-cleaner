use serde::{Deserialize, Serialize};

/// Default directory NAMES pruned at any depth in BOTH scans: library,
/// cache and build-output folders that package managers / toolchains
/// recreate. Deliberately excludes generic names that may hold real user
/// files (bin, obj, packages, dist, build, out, coverage, env, lib, deps,
/// tmp, temp, release, debug) — users can add those themselves.
/// Mirrored by DEFAULT_EXCLUDE_DIR_NAMES in src/js/format.js.
pub const DEFAULT_EXCLUDE_DIR_NAMES: &[&str] = &[
    // JS/TS
    "node_modules", "bower_components", ".next", ".nuxt", ".angular",
    ".svelte-kit", ".turbo", ".parcel-cache", ".vite",
    // Python
    "__pycache__", ".venv", "venv", ".tox", ".mypy_cache", ".pytest_cache",
    ".ruff_cache", ".eggs", "site-packages",
    // Rust / Java / Kotlin / Scala, PHP / Go
    "target", ".gradle", "vendor",
    // VCS / IDE / infra caches
    ".git", ".svn", ".hg", ".idea", ".vs", ".cache", ".terraform",
    ".serverless",
    // iOS / Flutter
    "Pods", "DerivedData", ".dart_tool", ".pub-cache",
    // C/C++
    "cmake-build-debug", "cmake-build-release", "CMakeFiles",
    "vcpkg_installed",
    // Swift / Elixir / Haskell
    ".build", "_build", ".stack-work",
];

pub fn default_exclude_dir_names() -> Vec<String> {
    DEFAULT_EXCLUDE_DIR_NAMES.iter().map(|s| s.to_string()).collect()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanConfig {
    pub include_dirs: Vec<String>,
    pub exclude_dirs: Vec<String>,
    pub min_size_bytes: u64,
    pub max_size_bytes: Option<u64>,
    pub extensions: Vec<String>,
    /// Extensions to exclude in BOTH scans, e.g. ["d.ts", "map", "log"].
    /// Matched as a case-insensitive ".<ext>" filename suffix, so compound
    /// extensions like "d.ts" work. Empty = exclude nothing.
    #[serde(default)]
    pub exclude_extensions: Vec<String>,
    /// Directory names pruned at any depth in BOTH scans (library/build
    /// folders like "node_modules"). Case-insensitive. Empty = prune
    /// nothing by name (the UI toggle sends [] when switched off). The
    /// scan root itself is never pruned by name, only nested dirs.
    #[serde(default = "default_exclude_dir_names")]
    pub exclude_dir_names: Vec<String>,
    pub skip_hidden: bool,
    pub skip_system: bool,
    pub use_cache: bool,
    pub thread_count: usize,
    #[serde(default)]
    pub cache_path: Option<String>,
}

impl Default for ScanConfig {
    fn default() -> Self {
        ScanConfig {
            include_dirs: Vec::new(),
            exclude_dirs: Vec::new(),
            min_size_bytes: 1024,
            max_size_bytes: None,
            extensions: Vec::new(),
            exclude_extensions: Vec::new(),
            exclude_dir_names: default_exclude_dir_names(),
            skip_hidden: true,
            skip_system: true,
            use_cache: true,
            thread_count: 4,
            cache_path: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileItem {
    pub id: String,
    pub path: String,
    pub name: String,
    pub parent_dir: String,
    pub size: u64,
    pub modified_ms: i64,
    pub extension: String,
    pub partial_hash: Option<String>,
    pub full_hash: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DuplicateGroup {
    pub id: String,
    pub hash: String,
    pub size: u64,
    pub files: Vec<FileItem>,
    pub reclaimable_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanProgress {
    pub phase: String,
    pub scanned_files: usize,
    pub candidate_files: usize,
    pub hashed_files: usize,
    pub current_path: String,
    pub duplicate_groups_count: usize,
    pub reclaimable_bytes: u64,
    pub skipped_files_count: usize,
    pub skipped_excluded_extension: usize,
    /// Directories pruned by the exclude-dir-names list.
    pub skipped_excluded_dir: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkippedFile {
    pub path: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanFinished {
    pub total_time_ms: u64,
    pub scanned_files: usize,
    pub candidate_files: usize,
    pub duplicate_groups_count: usize,
    pub total_files_in_groups: usize,
    pub total_reclaimable_bytes: u64,
    pub skipped_files_count: usize,
    pub skipped_excluded_extension: usize,
    pub skipped_excluded_dir: usize,
    pub skipped_samples: Vec<SkippedFile>,
    pub cancelled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanOutcome {
    pub groups: Vec<DuplicateGroup>,
    pub finished: ScanFinished,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileOpError {
    pub path: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeleteResult {
    pub deleted: Vec<String>,
    pub errors: Vec<FileOpError>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PasteResult {
    pub created: Vec<String>,
    pub errors: Vec<FileOpError>,
    pub is_cut: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FilePreview {
    pub path: String,
    pub name: String,
    pub parent_dir: String,
    pub size: u64,
    pub modified_ms: i64,
    pub extension: String,
    pub is_image: bool,
    pub text_preview: Option<String>,
}

// ----- Sensitive-file marking (separate scan, never part of run_scan) -----

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SensitiveConfig {
    pub enabled: bool,
    pub detect_password: bool,
    pub detect_email: bool,
    pub detect_phone: bool,
    /// api_key / access_token / auth_token / client_secret / Bearer token.
    #[serde(default = "default_true")]
    pub detect_api_key: bool,
    /// -----BEGIN ... PRIVATE KEY----- blocks.
    #[serde(default = "default_true")]
    pub detect_private_key: bool,
    /// Database connection strings / URLs carrying a password.
    #[serde(default = "default_true")]
    pub detect_db_connection: bool,
    /// JSON Web Tokens (eyJ... . ... . ...).
    #[serde(default = "default_true")]
    pub detect_jwt: bool,
    pub max_file_size_bytes: u64,
}

impl Default for SensitiveConfig {
    fn default() -> Self {
        SensitiveConfig {
            enabled: true,
            detect_password: true,
            detect_email: true,
            detect_phone: true,
            detect_api_key: true,
            detect_private_key: true,
            detect_db_connection: true,
            detect_jwt: true,
            max_file_size_bytes: 10 * 1024 * 1024,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SensitiveCounts {
    pub password: usize,
    pub email: usize,
    pub phone: usize,
    #[serde(default)]
    pub api_key: usize,
    #[serde(default)]
    pub private_key: usize,
    #[serde(default)]
    pub db_connection: usize,
    #[serde(default)]
    pub jwt: usize,
}

impl SensitiveCounts {
    pub fn total(&self) -> usize {
        self.password
            + self.email
            + self.phone
            + self.api_key
            + self.private_key
            + self.db_connection
            + self.jwt
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SensitiveFinding {
    pub id: String,
    pub path: String,
    pub name: String,
    pub parent_dir: String,
    pub size: u64,
    pub modified_ms: i64,
    pub extension: String,
    pub counts: SensitiveCounts,
    pub filename_flag: bool,
    pub password_lines: Vec<usize>,
    pub email_lines: Vec<usize>,
    pub phone_lines: Vec<usize>,
    #[serde(default)]
    pub api_key_lines: Vec<usize>,
    #[serde(default)]
    pub private_key_lines: Vec<usize>,
    #[serde(default)]
    pub db_connection_lines: Vec<usize>,
    #[serde(default)]
    pub jwt_lines: Vec<usize>,
    pub masked_hints: Vec<String>,
    /// Git tracking status filled in after the scan:
    /// tracked | ignored | untracked | no_repo | unknown.
    #[serde(default)]
    pub git_status: Option<String>,
    #[serde(default)]
    pub git_root: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SensitiveProgress {
    pub phase: String,
    pub scanned_files: usize,
    pub checked_files: usize,
    pub found_files: usize,
    pub skipped_too_large: usize,
    pub skipped_binary: usize,
    pub skipped_files_count: usize,
    pub skipped_excluded_extension: usize,
    pub skipped_excluded_dir: usize,
    pub current_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SensitiveFinished {
    pub total_time_ms: u64,
    pub scanned_files: usize,
    pub checked_files: usize,
    pub found_files: usize,
    pub skipped_too_large: usize,
    pub skipped_binary: usize,
    pub skipped_files_count: usize,
    pub skipped_excluded_extension: usize,
    pub skipped_excluded_dir: usize,
    pub skipped_samples: Vec<SkippedFile>,
    pub cancelled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SensitiveOutcome {
    pub findings: Vec<SensitiveFinding>,
    pub finished: SensitiveFinished,
}

// ----- Git tracking check for sensitive files (read-only) -----

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitFileStatus {
    pub path: String,
    /// tracked | ignored | untracked | no_repo | unknown (git unavailable)
    pub status: String,
    pub repo_root: Option<String>,
    pub relative_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitignoreAddResult {
    pub gitignore_path: String,
    pub added_line: String,
    pub already_present: bool,
}

// ----- Library/build directory size statistics -----

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryEntry {
    pub id: String,
    pub path: String,
    pub name: String,
    /// Project folder containing the library directory.
    pub parent_dir: String,
    /// Directory name kind, e.g. "node_modules".
    pub kind: String,
    pub size: u64,
    pub file_count: usize,
    pub modified_ms: i64,
    pub extension: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryProgress {
    pub phase: String,
    pub scanned_dirs: usize,
    pub found_dirs: usize,
    pub total_bytes: u64,
    pub current_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryFinished {
    pub total_time_ms: u64,
    pub found_dirs: usize,
    pub total_bytes: u64,
    pub total_files: usize,
    pub skipped_files_count: usize,
    pub cancelled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryOutcome {
    pub entries: Vec<LibraryEntry>,
    pub finished: LibraryFinished,
}

// ----- Disk cleanup scan (large / old / zero-byte / empty / broken link) -----

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiskOptions {
    /// Files at least this large are reported as "large".
    pub large_min_bytes: u64,
    /// Files modified at or before this epoch-ms are reported as "old".
    /// 0 disables the old-file check.
    pub old_before_ms: i64,
}

impl Default for DiskOptions {
    fn default() -> Self {
        DiskOptions {
            large_min_bytes: 500 * 1024 * 1024,
            old_before_ms: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiskEntry {
    pub id: String,
    pub path: String,
    pub name: String,
    pub parent_dir: String,
    /// Primary kind: large | old | zero | empty_dir | broken_link
    pub kind: String,
    /// Every kind this entry matches (a file can be large AND old).
    pub kinds: Vec<String>,
    pub size: u64,
    pub modified_ms: i64,
    pub extension: String,
    /// Extra detail, e.g. the missing shortcut target.
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiskProgress {
    pub phase: String,
    pub scanned_files: usize,
    pub found_items: usize,
    pub total_bytes: u64,
    pub current_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiskFinished {
    pub total_time_ms: u64,
    pub scanned_files: usize,
    pub found_items: usize,
    pub total_bytes: u64,
    pub skipped_files_count: usize,
    pub truncated: bool,
    pub cancelled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiskOutcome {
    pub entries: Vec<DiskEntry>,
    pub finished: DiskFinished,
}


// ----- Advanced duplicates: similar images, A/B compare, hardlinks -----

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SimilarImageOptions {
    /// Maximum Hamming distance (0..=64) for two dHashes to be grouped.
    pub threshold: u32,
    /// Safety cap on decoded images; 0 uses the built-in cap.
    #[serde(default)]
    pub max_images: usize,
}

impl Default for SimilarImageOptions {
    fn default() -> Self {
        SimilarImageOptions { threshold: 10, max_images: 0 }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SimilarImage {
    pub id: String,
    pub path: String,
    pub name: String,
    pub parent_dir: String,
    pub size: u64,
    pub modified_ms: i64,
    pub extension: String,
    pub width: u32,
    pub height: u32,
    /// 64-bit difference hash, 16 lowercase hex chars.
    pub dhash: String,
    /// Similarity to the closest other image in the group, 0..=100.
    pub similarity: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SimilarGroup {
    pub id: String,
    pub files: Vec<SimilarImage>,
    /// Largest pairwise Hamming distance inside the group.
    pub max_distance: u32,
    /// Bytes that would be freed by keeping only the largest file.
    /// Similar images are NOT byte-identical, so this is only a guide.
    pub reclaimable_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SimilarProgress {
    pub phase: String,
    pub scanned_files: usize,
    pub decoded_images: usize,
    pub found_groups: usize,
    pub skipped_files_count: usize,
    pub current_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SimilarFinished {
    pub total_time_ms: u64,
    pub scanned_files: usize,
    pub decoded_images: usize,
    pub found_groups: usize,
    pub grouped_images: usize,
    pub skipped_files_count: usize,
    pub truncated: bool,
    pub cancelled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SimilarOutcome {
    pub groups: Vec<SimilarGroup>,
    pub finished: SimilarFinished,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompareEntry {
    pub id: String,
    pub path: String,
    pub name: String,
    pub parent_dir: String,
    pub size: u64,
    pub modified_ms: i64,
    pub extension: String,
    /// "a" or "b".
    pub side: String,
    /// duplicate_in_b | only_a | only_b
    pub status: String,
    /// For duplicate_in_b: one matching path in B. Empty otherwise.
    pub counterpart: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompareProgress {
    pub phase: String,
    pub scanned_a: usize,
    pub scanned_b: usize,
    pub hashed_files: usize,
    pub found_items: usize,
    pub current_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompareFinished {
    pub total_time_ms: u64,
    pub scanned_a: usize,
    pub scanned_b: usize,
    pub duplicate_in_b: usize,
    pub only_a: usize,
    pub only_b: usize,
    pub duplicate_bytes: u64,
    pub skipped_files_count: usize,
    pub truncated: bool,
    pub cancelled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompareOutcome {
    pub entries: Vec<CompareEntry>,
    pub finished: CompareFinished,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HardlinkPair {
    pub keep_path: String,
    pub replace_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HardlinkResult {
    /// Replace-paths successfully turned into hardlinks of the keeper.
    pub replaced: Vec<String>,
    pub saved_bytes: u64,
    pub errors: Vec<FileOpError>,
}
