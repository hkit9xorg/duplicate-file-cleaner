use dup_core::advanced::{
    dhash_from_grid, hamming_distance, replace_with_hardlinks, run_compare, run_similar_scan,
};
use dup_core::models::{HardlinkPair, ScanConfig, SimilarImageOptions};
use dup_core::pipeline::ScanControl;
use std::path::{Path, PathBuf};

fn write_file(root: &Path, rel: &str, bytes: &[u8]) -> PathBuf {
    let path = root.join(rel);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(&path, bytes).unwrap();
    path
}

/// Minimal uncompressed 24-bit BMP from a grayscale pixel function.
fn make_bmp(width: u32, height: u32, pixel: impl Fn(u32, u32) -> u8) -> Vec<u8> {
    let row_bytes = ((width * 3 + 3) / 4) * 4;
    let image_size = row_bytes * height;
    let file_size = 54 + image_size;
    let mut data = Vec::with_capacity(file_size as usize);
    data.extend_from_slice(b"BM");
    data.extend_from_slice(&file_size.to_le_bytes());
    data.extend_from_slice(&[0; 4]);
    data.extend_from_slice(&54u32.to_le_bytes());
    data.extend_from_slice(&40u32.to_le_bytes());
    data.extend_from_slice(&(width as i32).to_le_bytes());
    data.extend_from_slice(&(height as i32).to_le_bytes());
    data.extend_from_slice(&1u16.to_le_bytes());
    data.extend_from_slice(&24u16.to_le_bytes());
    data.extend_from_slice(&0u32.to_le_bytes());
    data.extend_from_slice(&image_size.to_le_bytes());
    data.extend_from_slice(&[0; 16]);
    // BMP rows are bottom-up.
    for y in (0..height).rev() {
        let mut row = Vec::new();
        for x in 0..width {
            let v = pixel(x, y);
            row.extend_from_slice(&[v, v, v]);
        }
        row.resize(row_bytes as usize, 0);
        data.extend_from_slice(&row);
    }
    data
}

fn base_config(root: &Path) -> ScanConfig {
    ScanConfig {
        include_dirs: vec![root.to_string_lossy().into_owned()],
        min_size_bytes: 0,
        use_cache: false,
        thread_count: 2,
        ..ScanConfig::default()
    }
}

#[test]
fn dhash_grid_and_hamming() {
    let mut descending = [[0u8; 9]; 8];
    let mut ascending = [[0u8; 9]; 8];
    for y in 0..8 {
        for x in 0..9 {
            descending[y][x] = (255 - x * 20) as u8;
            ascending[y][x] = (x * 20) as u8;
        }
    }
    assert_eq!(dhash_from_grid(&descending), u64::MAX);
    assert_eq!(dhash_from_grid(&ascending), 0);
    assert_eq!(hamming_distance(u64::MAX, 0), 64);
    assert_eq!(hamming_distance(0b1010, 0b1000), 1);
}

#[test]
fn similar_scan_groups_near_images_and_ignores_inverse() {
    let dir = tempfile::tempdir().unwrap();
    // Horizontal gradient, a slightly noisy copy, a smaller copy, and the
    // inverse gradient (maximally different dHash).
    write_file(dir.path(), "a.bmp", &make_bmp(90, 80, |x, _| (255 - x * 2) as u8));
    write_file(
        dir.path(),
        "sub/b.bmp",
        &make_bmp(90, 80, |x, y| (255 - x * 2 + (y % 3)) as u8),
    );
    write_file(dir.path(), "c.bmp", &make_bmp(45, 40, |x, _| (255 - x * 4) as u8));
    write_file(dir.path(), "inverse.bmp", &make_bmp(90, 80, |x, _| (x * 2) as u8));
    write_file(dir.path(), "note.txt", b"not an image");
    // Library folders stay pruned for the similar scan too.
    write_file(
        dir.path(),
        "node_modules/pkg.bmp",
        &make_bmp(90, 80, |x, _| (255 - x * 2) as u8),
    );

    let outcome = run_similar_scan(
        &base_config(dir.path()),
        &SimilarImageOptions { threshold: 10, max_images: 0 },
        &ScanControl::new(),
        &|_| {},
    )
    .unwrap();
    assert_eq!(outcome.finished.decoded_images, 4);
    assert_eq!(outcome.groups.len(), 1, "groups: {:?}", outcome.groups.len());
    let names: Vec<&str> = outcome.groups[0]
        .files
        .iter()
        .map(|f| f.name.as_str())
        .collect();
    assert!(names.contains(&"a.bmp"));
    assert!(names.contains(&"b.bmp"));
    assert!(names.contains(&"c.bmp"));
    assert!(!names.contains(&"inverse.bmp"));
    assert!(outcome.groups[0].files.iter().all(|f| f.similarity >= 85));
    assert!(outcome.groups[0].files.iter().all(|f| f.dhash.len() == 16));
}

#[test]
fn compare_ab_classifies_duplicates_and_uniques() {
    let dir = tempfile::tempdir().unwrap();
    let a = dir.path().join("A");
    let b = dir.path().join("B");
    write_file(&a, "shared.bin", &vec![b's'; 5000]);
    write_file(&b, "backup/shared-copy.bin", &vec![b's'; 5000]);
    write_file(&a, "only-a.txt", b"only in a, unique size");
    write_file(&b, "only-b.txt", b"only in b, another unique size!!");
    // Same size, different content: must not be called a duplicate.
    write_file(&a, "same-size-a.bin", &vec![b'1'; 3000]);
    write_file(&b, "same-size-b.bin", &vec![b'2'; 3000]);

    let outcome = run_compare(
        &base_config(dir.path()),
        &a.to_string_lossy(),
        &b.to_string_lossy(),
        &ScanControl::new(),
        &|_| {},
    )
    .unwrap();
    assert_eq!(outcome.finished.duplicate_in_b, 1);
    assert_eq!(outcome.finished.only_a, 2);
    assert_eq!(outcome.finished.only_b, 2);
    assert_eq!(outcome.finished.duplicate_bytes, 5000);
    let dup = outcome
        .entries
        .iter()
        .find(|e| e.status == "duplicate_in_b")
        .unwrap();
    assert_eq!(dup.name, "shared.bin");
    assert!(dup.counterpart.ends_with("shared-copy.bin"));
    assert!(outcome
        .entries
        .iter()
        .any(|e| e.name == "same-size-a.bin" && e.status == "only_a"));
    assert!(outcome
        .entries
        .iter()
        .any(|e| e.name == "same-size-b.bin" && e.status == "only_b"));
}

#[test]
fn hardlink_replaces_identical_and_preserves_mismatch() {
    let dir = tempfile::tempdir().unwrap();
    let keep = write_file(dir.path(), "keep/data.bin", &vec![b'k'; 4096]);
    let replace = write_file(dir.path(), "copy/data.bin", &vec![b'k'; 4096]);
    let different = write_file(dir.path(), "copy/other.bin", &vec![b'x'; 4096]);

    let result = replace_with_hardlinks(&[
        HardlinkPair {
            keep_path: keep.to_string_lossy().into_owned(),
            replace_path: replace.to_string_lossy().into_owned(),
        },
        HardlinkPair {
            keep_path: keep.to_string_lossy().into_owned(),
            replace_path: different.to_string_lossy().into_owned(),
        },
        HardlinkPair {
            keep_path: keep.to_string_lossy().into_owned(),
            replace_path: keep.to_string_lossy().into_owned(),
        },
    ]);
    assert_eq!(result.replaced.len(), 1);
    assert_eq!(result.saved_bytes, 4096);
    assert_eq!(result.errors.len(), 2);
    // Replaced path still exists with the same content, now sharing the
    // keeper's inode; the mismatched file is untouched.
    assert_eq!(std::fs::read(&replace).unwrap(), vec![b'k'; 4096]);
    assert_eq!(std::fs::read(&different).unwrap(), vec![b'x'; 4096]);
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let keep_meta = std::fs::metadata(&keep).unwrap();
        let replace_meta = std::fs::metadata(&replace).unwrap();
        assert_eq!(keep_meta.ino(), replace_meta.ino());
        assert!(keep_meta.nlink() >= 2);
    }
    // No temporary link left behind.
    let leftovers: Vec<String> = std::fs::read_dir(dir.path().join("copy"))
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|name| name.contains("dfc-hardlink"))
        .collect();
    assert!(leftovers.is_empty(), "leftovers: {leftovers:?}");
}
