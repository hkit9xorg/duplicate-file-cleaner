use dup_core::file_ops::{
    delete_files, file_preview, groups_fully_selected, paste_files, rename_file,
};
use dup_core::hasher::{full_hash, partial_hash};
use dup_core::long_path::{strip_extended_length_prefix, to_extended_length_path};
use dup_core::models::{DuplicateGroup, FileItem, ScanConfig};
use dup_core::pipeline::{run_scan, ScanControl, ScanEvent};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Instant;

fn write_file(dir: &Path, name: &str, content: &[u8]) -> PathBuf {
    let path = dir.join(name);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(&path, content).unwrap();
    path
}

fn config_for(dir: &Path) -> ScanConfig {
    ScanConfig {
        include_dirs: vec![dir.to_string_lossy().into_owned()],
        min_size_bytes: 1,
        use_cache: false,
        thread_count: 2,
        ..ScanConfig::default()
    }
}

fn scan(config: &ScanConfig) -> dup_core::models::ScanOutcome {
    let control = ScanControl::new();
    run_scan(config, &control, &|_| {}).unwrap()
}

#[test]
fn duplicates_grouped_same_size_different_content_not() {
    let dir = tempfile::tempdir().unwrap();
    let content = vec![b'A'; 2048];
    write_file(dir.path(), "a.txt", &content);
    write_file(dir.path(), "sub/b.txt", &content);
    write_file(dir.path(), "c.txt", &vec![b'B'; 2048]); // same size, different content
    write_file(dir.path(), "d.txt", &vec![b'C'; 1024]); // unique size

    let events: Mutex<Vec<String>> = Mutex::new(Vec::new());
    let control = ScanControl::new();
    let outcome = run_scan(&config_for(dir.path()), &control, &|event| {
        let kind = match event {
            ScanEvent::Progress(_) => "progress",
            ScanEvent::GroupFound(_) => "group",
            ScanEvent::Finished(_) => "finished",
        };
        events.lock().unwrap().push(kind.to_string());
    })
    .unwrap();

    assert_eq!(outcome.groups.len(), 1);
    let group = &outcome.groups[0];
    assert_eq!(group.files.len(), 2);
    assert_eq!(group.size, 2048);
    assert_eq!(group.reclaimable_bytes, 2048);
    assert_eq!(group.id, group.hash);
    assert!(
        group.files[0].path < group.files[1].path,
        "files sorted by path"
    );
    assert_eq!(outcome.finished.duplicate_groups_count, 1);
    assert_eq!(outcome.finished.total_files_in_groups, 2);
    assert_eq!(outcome.finished.total_reclaimable_bytes, 2048);
    assert!(!outcome.finished.cancelled);

    let events = events.lock().unwrap();
    assert_eq!(events.iter().filter(|e| *e == "group").count(), 1);
    assert_eq!(events.last().map(|s| s.as_str()), Some("finished"));
}

#[test]
fn large_files_same_head_tail_different_middle_not_grouped() {
    let dir = tempfile::tempdir().unwrap();
    let head = vec![b'H'; 64 * 1024];
    let tail = vec![b'T'; 64 * 1024];
    let mut content_x = head.clone();
    content_x.extend(vec![b'X'; 72 * 1024]);
    content_x.extend(&tail);
    let mut content_y = head;
    content_y.extend(vec![b'Y'; 72 * 1024]);
    content_y.extend(&tail);
    let x = write_file(dir.path(), "x.bin", &content_x);
    let y = write_file(dir.path(), "y.bin", &content_y);

    let control = ScanControl::new();
    let size = content_x.len() as u64;
    let (partial_x, is_full_x) = partial_hash(&x, size, &control).unwrap();
    let (partial_y, _) = partial_hash(&y, size, &control).unwrap();
    assert!(!is_full_x);
    assert_eq!(partial_x, partial_y, "partial hashes collide by design");
    assert_ne!(
        full_hash(&x, &control).unwrap(),
        full_hash(&y, &control).unwrap()
    );

    let outcome = scan(&config_for(dir.path()));
    assert_eq!(outcome.groups.len(), 0, "full hash must separate them");
}

#[test]
fn small_files_partial_equals_full_and_grouped() {
    let dir = tempfile::tempdir().unwrap();
    let content = vec![b's'; 100];
    let a = write_file(dir.path(), "a.txt", &content);
    write_file(dir.path(), "b.txt", &content);

    let control = ScanControl::new();
    let (partial, is_full) = partial_hash(&a, 100, &control).unwrap();
    assert!(is_full);
    assert_eq!(partial, full_hash(&a, &control).unwrap());
    assert_eq!(partial.len(), 32);

    let outcome = scan(&config_for(dir.path()));
    assert_eq!(outcome.groups.len(), 1);
    assert_eq!(outcome.groups[0].files.len(), 2);
}

#[test]
fn filters_extension_min_max_exclude_hidden() {
    let dir = tempfile::tempdir().unwrap();
    let content = vec![b'F'; 500];
    write_file(dir.path(), "a.txt", &content);
    write_file(dir.path(), "b.txt", &content);
    write_file(dir.path(), "a.log", &content);
    write_file(dir.path(), "b.log", &content);
    write_file(dir.path(), "excluded/c.txt", &vec![b'G'; 500]);
    write_file(dir.path(), "excluded/d.txt", &vec![b'G'; 500]);
    write_file(dir.path(), ".hidden1.txt", &vec![b'H'; 500]);
    write_file(dir.path(), ".hidden2.txt", &vec![b'H'; 500]);

    // Extension filter (with dot + uppercase must normalize).
    let mut config = config_for(dir.path());
    config.extensions = vec![".TXT".to_string()];
    config.exclude_dirs = vec![dir.path().join("excluded").to_string_lossy().into_owned()];
    let outcome = scan(&config);
    assert_eq!(outcome.groups.len(), 1);
    assert!(outcome.groups[0].files.iter().all(|f| f.extension == "txt"));

    // Without exclude, the excluded pair forms its own group too.
    let mut config = config_for(dir.path());
    config.extensions = vec!["txt".to_string()];
    let outcome = scan(&config);
    assert_eq!(outcome.groups.len(), 2, "root pair + excluded-dir pair");

    // Hidden files: skipped by default, included when skip_hidden = false.
    let mut config = config_for(dir.path());
    config.extensions = vec!["txt".to_string()];
    config.exclude_dirs = vec![dir.path().join("excluded").to_string_lossy().into_owned()];
    config.skip_hidden = false;
    let outcome = scan(&config);
    assert_eq!(outcome.groups.len(), 2, "visible pair + hidden pair");

    // Min size filter.
    let mut config = config_for(dir.path());
    config.min_size_bytes = 501;
    assert_eq!(scan(&config).groups.len(), 0);

    // Max size filter.
    let mut config = config_for(dir.path());
    config.max_size_bytes = Some(499);
    assert_eq!(scan(&config).groups.len(), 0);
}

#[test]
#[allow(deprecated)] // filetime::set_file_mtime, see file_ops
fn cache_reused_until_mtime_changes_and_not_created_when_disabled() {
    let dir = tempfile::tempdir().unwrap();
    let cache_dir = tempfile::tempdir().unwrap();
    let cache_path = cache_dir.path().join("cache.sqlite3");
    let content_a = vec![b'A'; 4096];
    write_file(dir.path(), "a.bin", &content_a);
    let b = write_file(dir.path(), "b.bin", &content_a);
    let original_mtime =
        filetime::FileTime::from_system_time(std::fs::metadata(&b).unwrap().modified().unwrap());

    let mut config = config_for(dir.path());
    config.use_cache = true;
    config.cache_path = Some(cache_path.to_string_lossy().into_owned());
    assert_eq!(scan(&config).groups.len(), 1);
    assert!(cache_path.exists(), "cache file created");

    // Change content but keep size and mtime: cached hash must be reused,
    // so the pair is still reported as duplicates.
    std::fs::write(&b, vec![b'B'; 4096]).unwrap();
    filetime::set_file_mtime(&b, original_mtime).unwrap();
    assert_eq!(
        scan(&config).groups.len(),
        1,
        "same size+mtime must hit the cache"
    );

    // Change mtime: cache misses, file is rehashed, group disappears.
    let later = filetime::FileTime::from_unix_time(original_mtime.unix_seconds() + 60, 0);
    filetime::set_file_mtime(&b, later).unwrap();
    assert_eq!(scan(&config).groups.len(), 0);

    // use_cache = false must not create the cache file.
    let unused_cache = cache_dir.path().join("never-created.sqlite3");
    let mut config = config_for(dir.path());
    config.use_cache = false;
    config.cache_path = Some(unused_cache.to_string_lossy().into_owned());
    let _ = scan(&config);
    assert!(!unused_cache.exists());
}

#[test]
fn cancel_before_scan_returns_quickly_with_cancelled_flag() {
    let dir = tempfile::tempdir().unwrap();
    for i in 0..100 {
        write_file(dir.path(), &format!("f{i}.bin"), &vec![b'Z'; 4096]);
    }
    let control = ScanControl::new();
    control.cancel();
    let started = Instant::now();
    let outcome = run_scan(&config_for(dir.path()), &control, &|_| {}).unwrap();
    assert!(outcome.finished.cancelled);
    assert!(started.elapsed().as_secs() < 5);
}

#[test]
fn rename_validation_and_success() {
    let dir = tempfile::tempdir().unwrap();
    let a = write_file(dir.path(), "a.txt", b"hello");
    write_file(dir.path(), "b.txt", b"world");

    // Clash with existing file.
    assert!(rename_file(&a.to_string_lossy(), "b.txt").is_err());
    // Invalid names.
    for bad in [
        "", "   ", "x/y.txt", "x\\y.txt", "x:y.txt", "x*y.txt", "x?y.txt", ".", "..", "name.",
        "name ", "CON.txt", "nul", "COM1.log", "lpt9",
    ] {
        assert!(
            rename_file(&a.to_string_lossy(), bad).is_err(),
            "name {bad:?} must be rejected"
        );
    }
    // Success.
    let new_path = rename_file(&a.to_string_lossy(), "renamed.txt").unwrap();
    assert!(Path::new(&new_path).exists());
    assert!(!a.exists());
    assert!(new_path.ends_with("renamed.txt"));
}

#[test]
fn paste_copy_clash_cut_move_and_same_dir() {
    let src_dir = tempfile::tempdir().unwrap();
    let dst_dir = tempfile::tempdir().unwrap();
    let source = write_file(src_dir.path(), "f.txt", b"data");
    write_file(dst_dir.path(), "f.txt", b"existing");

    let dst = dst_dir.path().to_string_lossy().into_owned();
    let src = source.to_string_lossy().into_owned();

    // Copy with clash -> " - Copy", then " - Copy (2)"; source stays.
    let result = paste_files(std::slice::from_ref(&src), &dst, false).unwrap();
    assert_eq!(result.created.len(), 1);
    assert!(
        result.created[0].ends_with("f - Copy.txt"),
        "{}",
        result.created[0]
    );
    assert!(source.exists(), "copy keeps the source");
    let result = paste_files(std::slice::from_ref(&src), &dst, false).unwrap();
    assert!(
        result.created[0].ends_with("f - Copy (2).txt"),
        "{}",
        result.created[0]
    );
    // Existing file untouched.
    assert_eq!(
        std::fs::read(dst_dir.path().join("f.txt")).unwrap(),
        b"existing"
    );

    // Cut moves for real.
    let movable = write_file(src_dir.path(), "move-me.txt", b"move");
    let result = paste_files(&[movable.to_string_lossy().into_owned()], &dst, true).unwrap();
    assert_eq!(result.created.len(), 1);
    assert!(result.is_cut);
    assert!(!movable.exists());
    assert!(dst_dir.path().join("move-me.txt").exists());

    // Cut within the same directory is a no-op success.
    let same = dst_dir.path().join("move-me.txt");
    let result = paste_files(&[same.to_string_lossy().into_owned()], &dst, true).unwrap();
    assert_eq!(result.created, vec![same.to_string_lossy().into_owned()]);
    assert!(same.exists());

    // Copy within the same directory creates a " - Copy".
    let result = paste_files(&[same.to_string_lossy().into_owned()], &dst, false).unwrap();
    assert!(result.created[0].ends_with("move-me - Copy.txt"));

    // Missing target dir is a hard error; missing source is a per-file error.
    assert!(paste_files(std::slice::from_ref(&src), "/nonexistent-dir-xyz", false).is_err());
    let result = paste_files(&["/nonexistent-file-xyz.txt".to_string()], &dst, false).unwrap();
    assert_eq!(result.created.len(), 0);
    assert_eq!(result.errors.len(), 1);
}

#[test]
fn long_path_conversions() {
    assert_eq!(
        to_extended_length_path(r"C:\Users\a\file.txt"),
        r"\\?\C:\Users\a\file.txt"
    );
    assert_eq!(
        to_extended_length_path("C:/Users/a/file.txt"),
        r"\\?\C:\Users\a\file.txt"
    );
    assert_eq!(
        to_extended_length_path(r"\\server\share\file.txt"),
        r"\\?\UNC\server\share\file.txt"
    );
    assert_eq!(
        to_extended_length_path(r"\\?\C:\already.txt"),
        r"\\?\C:\already.txt"
    );
    assert_eq!(
        to_extended_length_path(r"folder\file.txt"),
        r"folder\file.txt"
    );
    assert_eq!(to_extended_length_path("file.txt"), "file.txt");

    assert_eq!(strip_extended_length_prefix(r"\\?\C:\a.txt"), r"C:\a.txt");
    assert_eq!(
        strip_extended_length_prefix(r"\\?\UNC\server\share\a.txt"),
        r"\\server\share\a.txt"
    );
    assert_eq!(strip_extended_length_prefix(r"C:\a.txt"), r"C:\a.txt");
    assert_eq!(
        strip_extended_length_prefix(&to_extended_length_path(r"\\server\share\a.txt")),
        r"\\server\share\a.txt"
    );
}

#[test]
fn groups_fully_selected_detection() {
    let item = |id: &str| FileItem {
        id: id.to_string(),
        path: id.to_string(),
        name: id.to_string(),
        parent_dir: String::new(),
        size: 10,
        modified_ms: 0,
        extension: "txt".to_string(),
        partial_hash: None,
        full_hash: None,
    };
    let groups = vec![
        DuplicateGroup {
            id: "g1".to_string(),
            hash: "g1".to_string(),
            size: 10,
            files: vec![item("a"), item("b")],
            reclaimable_bytes: 10,
        },
        DuplicateGroup {
            id: "g2".to_string(),
            hash: "g2".to_string(),
            size: 10,
            files: vec![item("c"), item("d")],
            reclaimable_bytes: 10,
        },
    ];
    let selected: HashSet<String> = ["a", "b", "c"].iter().map(|s| s.to_string()).collect();
    assert_eq!(
        groups_fully_selected(&groups, &selected),
        vec!["g1".to_string()]
    );
    let none: HashSet<String> = HashSet::new();
    assert!(groups_fully_selected(&groups, &none).is_empty());
}

#[test]
fn delete_permanent_per_file_errors_do_not_block() {
    let dir = tempfile::tempdir().unwrap();
    let a = write_file(dir.path(), "a.txt", b"a");
    let b = write_file(dir.path(), "b.txt", b"b");
    let missing = dir.path().join("missing.txt");
    let paths = vec![
        a.to_string_lossy().into_owned(),
        missing.to_string_lossy().into_owned(),
        b.to_string_lossy().into_owned(),
        dir.path().to_string_lossy().into_owned(), // directory -> error
    ];
    let result = delete_files(&paths, true);
    assert_eq!(result.deleted.len(), 2);
    assert_eq!(result.errors.len(), 2);
    assert!(!a.exists() && !b.exists());
}

#[test]
fn file_preview_masks_sensitive_and_flags_images() {
    let dir = tempfile::tempdir().unwrap();
    let txt = write_file(
        dir.path(),
        "note.txt",
        b"password: FakePass123!\nemail: a.b@example.com\n",
    );
    let preview = file_preview(&txt.to_string_lossy()).unwrap();
    assert!(!preview.is_image);
    let text = preview.text_preview.expect("text preview");
    assert!(
        !text.contains("FakePass123"),
        "preview must be masked: {text}"
    );
    assert!(!text.contains("a.b@example.com"));
    assert!(text.contains("••••"));

    let png = write_file(dir.path(), "pic.png", &[0x89, b'P', b'N', b'G']);
    let preview = file_preview(&png.to_string_lossy()).unwrap();
    assert!(preview.is_image);
    assert!(preview.text_preview.is_none());
}

#[test]
fn exclude_extensions_single_compound_and_case_insensitive() {
    let dir = tempfile::tempdir().unwrap();
    let content = vec![b'A'; 2048];
    // Kept duplicates.
    write_file(dir.path(), "keep1.txt", &content);
    write_file(dir.path(), "sub/keep2.txt", &content);
    // Excluded duplicates: single ext, compound ext, upper case.
    write_file(dir.path(), "a.log", &content);
    write_file(dir.path(), "b.LOG", &content);
    write_file(dir.path(), "types/index.d.ts", &content);
    write_file(dir.path(), "types/other.D.TS", &content);
    write_file(dir.path(), "bundle.js.map", &content);
    write_file(dir.path(), "bundle2.js.map", &content);
    // No extension: never excluded.
    write_file(dir.path(), "README", &content);
    write_file(dir.path(), "sub/README", &content);

    let mut config = config_for(dir.path());
    config.exclude_extensions = vec![
        ".log".to_string(),
        "*.d.ts".to_string(),
        " MAP ".to_string(),
    ];
    let outcome = scan(&config);
    assert_eq!(outcome.finished.skipped_excluded_extension, 6);
    let mut names: Vec<String> = outcome
        .groups
        .iter()
        .flat_map(|g| g.files.iter().map(|f| f.name.clone()))
        .collect();
    names.sort();
    assert_eq!(names, vec!["README", "README", "keep1.txt", "keep2.txt"]);
}

#[test]
fn exclude_dir_names_prune_library_dirs_at_any_depth() {
    let dir = tempfile::tempdir().unwrap();
    let content = vec![b'A'; 2048];
    // Kept duplicates, including generic build/dist names that must NOT
    // be pruned by default.
    write_file(dir.path(), "a.txt", &content);
    write_file(dir.path(), "sub/b.txt", &content);
    write_file(dir.path(), "build/o.bin", &content);
    write_file(dir.path(), "dist/o.bin", &content);
    // Library dirs at several depths + a case variant: pruned by default.
    write_file(dir.path(), "node_modules/x.js", &content);
    write_file(dir.path(), "proj/node_modules/y.js", &content);
    write_file(dir.path(), "other/Node_Modules/z.js", &content);
    write_file(dir.path(), "proj/vendor/lib.php", &content);

    // Default config carries the default list: pruning is ON.
    let outcome = scan(&config_for(dir.path()));
    assert_eq!(outcome.finished.skipped_excluded_dir, 4);
    assert_eq!(outcome.groups.len(), 1);
    let mut names: Vec<String> = outcome.groups[0]
        .files
        .iter()
        .map(|f| f.name.clone())
        .collect();
    names.sort();
    assert_eq!(names, vec!["a.txt", "b.txt", "o.bin", "o.bin"]);

    // Empty list (toggle off) scans everything, library dirs included.
    let mut config = config_for(dir.path());
    config.exclude_dir_names = Vec::new();
    let outcome = scan(&config);
    assert_eq!(outcome.finished.skipped_excluded_dir, 0);
    assert_eq!(outcome.groups.len(), 1);
    assert_eq!(outcome.groups[0].files.len(), 8);

    // Custom list entries are trimmed / case-insensitive, and a pasted
    // path keeps only its last segment.
    let mut config = config_for(dir.path());
    config.exclude_dir_names = vec![" NODE_MODULES ".to_string(), "some/path/vendor/".to_string()];
    let outcome = scan(&config);
    assert_eq!(outcome.finished.skipped_excluded_dir, 4);
    assert_eq!(outcome.groups[0].files.len(), 4);
}

#[test]
fn exclude_dir_names_never_prune_the_scan_root() {
    let dir = tempfile::tempdir().unwrap();
    let content = vec![b'B'; 1024];
    // The user points the scan straight at a node_modules folder.
    let root = dir.path().join("proj").join("node_modules");
    write_file(&root, "a.js", &content);
    write_file(&root, "pkg/b.js", &content);
    // A nested node_modules inside it is still pruned.
    write_file(&root, "pkg/node_modules/c.js", &content);

    let outcome = scan(&config_for(&root));
    assert_eq!(outcome.finished.skipped_excluded_dir, 1);
    assert_eq!(outcome.groups.len(), 1);
    assert_eq!(outcome.groups[0].files.len(), 2);
}
