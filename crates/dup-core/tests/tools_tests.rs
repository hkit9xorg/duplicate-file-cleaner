//! Tests for the IT package: Git tracking check, .gitignore append and
//! library directory statistics. All fixture values are fake.
use dup_core::git::{add_to_gitignore, check_files, find_repo_root, gitignore_line};
use dup_core::library::{run_library_scan, LibraryEvent};
use dup_core::models::ScanConfig;
use dup_core::pipeline::ScanControl;
use std::path::{Path, PathBuf};
use std::process::Command;

fn write_file(dir: &Path, name: &str, content: &[u8]) -> PathBuf {
    let path = dir.join(name);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(&path, content).unwrap();
    path
}

fn git(dir: &Path, args: &[&str]) {
    let output = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .expect("git must be available for this test");
    assert!(
        output.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn git_status_tracked_ignored_untracked_and_no_repo() {
    let dir = tempfile::tempdir().unwrap();
    let repo = dir.path().join("project");
    std::fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "-q"]);
    git(&repo, &["config", "user.email", "test@example.com"]);
    git(&repo, &["config", "user.name", "Test"]);

    let tracked = write_file(&repo, "src/config.txt", b"password: Fake123!\n");
    write_file(&repo, ".gitignore", b"ignored-secret.txt\n");
    let ignored = write_file(&repo, "ignored-secret.txt", b"api_key=Fake123456\n");
    let untracked = write_file(&repo, "new-secret.txt", b"api_key=Fake123456\n");
    git(&repo, &["add", "src/config.txt", ".gitignore"]);
    git(&repo, &["commit", "-q", "-m", "init"]);

    let outside = write_file(dir.path(), "outside.txt", b"password: Fake123!\n");

    assert_eq!(
        find_repo_root(&tracked.to_string_lossy()).as_deref(),
        Some(repo.as_path())
    );
    let statuses = check_files(&[
        tracked.to_string_lossy().into_owned(),
        ignored.to_string_lossy().into_owned(),
        untracked.to_string_lossy().into_owned(),
        outside.to_string_lossy().into_owned(),
    ]);
    assert_eq!(statuses[0].status, "tracked");
    assert_eq!(statuses[0].relative_path.as_deref(), Some("src/config.txt"));
    assert_eq!(statuses[1].status, "ignored");
    assert_eq!(statuses[2].status, "untracked");
    assert_eq!(statuses[3].status, "no_repo");
    assert!(statuses[3].repo_root.is_none());
}

#[test]
fn add_to_gitignore_appends_once_and_escapes() {
    let dir = tempfile::tempdir().unwrap();
    let repo = dir.path().join("project");
    std::fs::create_dir_all(repo.join(".git")).unwrap();

    let result = add_to_gitignore(&repo.to_string_lossy(), "config/secret file.txt").unwrap();
    assert!(!result.already_present);
    assert_eq!(result.added_line, "/config/secret file.txt");
    let content = std::fs::read_to_string(repo.join(".gitignore")).unwrap();
    assert!(content.contains("/config/secret file.txt\n"), "{content}");

    // Second call does not duplicate the line.
    let again = add_to_gitignore(&repo.to_string_lossy(), "config/secret file.txt").unwrap();
    assert!(again.already_present);
    let content2 = std::fs::read_to_string(repo.join(".gitignore")).unwrap();
    assert_eq!(content, content2);

    assert_eq!(gitignore_line("#weird[name].txt"), "/\\#weird\\[name\\].txt");
    assert!(add_to_gitignore(&repo.to_string_lossy(), "../escape.txt").is_err());
    assert!(add_to_gitignore(&dir.path().to_string_lossy(), "x.txt").is_err());
}

#[test]
fn library_scan_sizes_and_counts_without_descending_twice() {
    let dir = tempfile::tempdir().unwrap();
    // Project A: node_modules with a nested node_modules inside.
    write_file(dir.path(), "app-a/node_modules/pkg/index.js", &vec![b'a'; 1000]);
    write_file(
        dir.path(),
        "app-a/node_modules/pkg/node_modules/dep.js",
        &vec![b'b'; 500],
    );
    write_file(dir.path(), "app-a/src/main.js", &vec![b'c'; 100]);
    // Project B: python venv + rust target.
    write_file(dir.path(), "app-b/.venv/lib/site.py", &vec![b'd'; 2000]);
    write_file(dir.path(), "app-b/target/debug/app", &vec![b'e'; 3000]);
    write_file(dir.path(), "app-b/build/keep.bin", &vec![b'f'; 4000]);

    let config = ScanConfig {
        include_dirs: vec![dir.path().to_string_lossy().into_owned()],
        use_cache: false,
        thread_count: 2,
        ..ScanConfig::default()
    };
    let outcome = run_library_scan(&config, &ScanControl::new(), &|_| {}).unwrap();
    assert_eq!(outcome.entries.len(), 3, "{:?}", outcome.entries);
    // Sorted by size descending: target 3000, .venv 2000, node_modules 1500.
    assert_eq!(outcome.entries[0].kind, "target");
    assert_eq!(outcome.entries[0].size, 3000);
    assert_eq!(outcome.entries[1].kind, ".venv");
    assert_eq!(outcome.entries[2].kind, "node_modules");
    assert_eq!(outcome.entries[2].size, 1500);
    assert_eq!(outcome.entries[2].file_count, 2);
    assert!(outcome.entries[2].parent_dir.ends_with("app-a"));
    assert_eq!(outcome.finished.total_bytes, 6500);
    assert_eq!(outcome.finished.total_files, 4);
    assert!(!outcome.finished.cancelled);

    // Events stream found entries.
    let found = std::sync::Mutex::new(0usize);
    run_library_scan(&config, &ScanControl::new(), &|event| {
        if let LibraryEvent::Found(_) = event {
            *found.lock().unwrap() += 1;
        }
    })
    .unwrap();
    assert_eq!(*found.lock().unwrap(), 3);

    // Root that is itself a library dir counts as one entry.
    let root_config = ScanConfig {
        include_dirs: vec![dir
            .path()
            .join("app-a/node_modules")
            .to_string_lossy()
            .into_owned()],
        ..config.clone()
    };
    let outcome = run_library_scan(&root_config, &ScanControl::new(), &|_| {}).unwrap();
    assert_eq!(outcome.entries.len(), 1);
    assert_eq!(outcome.entries[0].size, 1500);
}
