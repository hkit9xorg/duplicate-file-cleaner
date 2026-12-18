//! All fixture values below are fake, invented for tests.
use dup_core::models::{ScanConfig, SensitiveConfig, SensitiveOutcome};
use dup_core::pipeline::{run_scan, ScanControl};
use dup_core::sensitive::{mask_sensitive_text, run_sensitive_scan};
use std::path::{Path, PathBuf};

fn write_file(dir: &Path, name: &str, content: &[u8]) -> PathBuf {
    let path = dir.join(name);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(&path, content).unwrap();
    path
}

fn scan_config(dir: &Path) -> ScanConfig {
    ScanConfig {
        include_dirs: vec![dir.to_string_lossy().into_owned()],
        use_cache: false,
        thread_count: 2,
        ..ScanConfig::default()
    }
}

fn sensitive_scan(dir: &Path, sensitive: &SensitiveConfig) -> SensitiveOutcome {
    let control = ScanControl::new();
    run_sensitive_scan(&scan_config(dir), sensitive, &control, &|_| {}).unwrap()
}

#[test]
fn detects_password_email_vietnamese_phone_with_counts_and_lines() {
    let dir = tempfile::tempdir().unwrap();
    write_file(
        dir.path(),
        "notes.txt",
        "hello\n\
         password: FakePass123!\n\
         email: nguyen.van.a@example.com\n\
         SĐT: 0912 345 678\n\
         Quốc tế: +84 912 345 679\n\
         Mật khẩu = MatKhauGia456\n"
            .as_bytes(),
    );
    write_file(
        dir.path(),
        "config.json",
        br#"{"user": "demo", "password": "JsonFake789"}"#,
    );

    // Duplicate-scan filters must NOT apply to the sensitive scan.
    let mut config = scan_config(dir.path());
    config.min_size_bytes = 10_000_000;
    config.extensions = vec!["png".to_string()];
    let control = ScanControl::new();
    let outcome =
        run_sensitive_scan(&config, &SensitiveConfig::default(), &control, &|_| {}).unwrap();

    assert_eq!(outcome.findings.len(), 2);
    let notes = outcome
        .findings
        .iter()
        .find(|f| f.name == "notes.txt")
        .expect("notes.txt finding");
    assert_eq!(notes.counts.password, 2);
    assert_eq!(notes.counts.email, 1);
    assert_eq!(notes.counts.phone, 2);
    assert_eq!(notes.password_lines, vec![2, 6]);
    assert_eq!(notes.email_lines, vec![3]);
    assert_eq!(notes.phone_lines, vec![4, 5]);
    assert!(!notes.filename_flag);
    assert!(notes
        .masked_hints
        .contains(&"Mật khẩu dòng 2: ••••".to_string()));
    assert!(notes.masked_hints.contains(&"n***@example.com".to_string()));
    assert!(notes.masked_hints.contains(&"09••••••78".to_string()));
    assert!(notes.masked_hints.contains(&"09••••••79".to_string()));

    let json = outcome
        .findings
        .iter()
        .find(|f| f.name == "config.json")
        .expect("config.json finding");
    assert_eq!(json.counts.password, 1);

    // Serialized findings must never contain the real values.
    let serialized = serde_json::to_string(&outcome.findings).unwrap();
    for secret in [
        "FakePass123",
        "MatKhauGia456",
        "JsonFake789",
        "nguyen.van.a@example.com",
        "0912 345 678",
        "0912345678",
        "+84 912 345 679",
        "84912345679",
    ] {
        assert!(
            !serialized.contains(secret),
            "serialized finding leaked {secret}"
        );
    }
}

#[test]
fn placeholder_passwords_and_other_keys_not_flagged() {
    let dir = tempfile::tempdir().unwrap();
    write_file(
        dir.path(),
        "sample.txt",
        "password: ***\n\
         password=changeme\n\
         \"password\": \"your_password\"\n\
         password: <dien-mat-khau>\n\
         password: ${DB_PASSWORD}\n\
         password: {{ vault_password }}\n\
         password: xxx123456\n\
         password: example-password\n\
         api_key = FakeApiKey123456\n\
         token: FakeToken123456\n\
         secret = FakeSecret123456\n"
            .as_bytes(),
    );
    let outcome = sensitive_scan(dir.path(), &SensitiveConfig::default());
    assert_eq!(
        outcome.findings.len(),
        0,
        "placeholders / api_key / token / secret must not be flagged: {:?}",
        outcome.findings
    );
    assert_eq!(outcome.finished.checked_files, 1);
}

#[test]
fn long_digit_strings_are_not_phone_numbers() {
    let dir = tempfile::tempdir().unwrap();
    write_file(
        dir.path(),
        "numbers.txt",
        "order 1234567890123456\n\
         timestamp 1735689600000\n\
         id 0901234567890123\n\
         code 849123456789\n\
         year 2026\n"
            .as_bytes(),
    );
    let outcome = sensitive_scan(dir.path(), &SensitiveConfig::default());
    assert_eq!(outcome.findings.len(), 0, "{:?}", outcome.findings);
}

#[test]
fn too_large_text_file_skipped_and_counted() {
    let dir = tempfile::tempdir().unwrap();
    let mut content = b"password: FakePass123!\n".to_vec();
    content.extend(vec![b'x'; 500]);
    write_file(dir.path(), "big.txt", &content);

    let sensitive = SensitiveConfig {
        max_file_size_bytes: 100,
        ..SensitiveConfig::default()
    };
    let outcome = sensitive_scan(dir.path(), &sensitive);
    assert_eq!(outcome.findings.len(), 0);
    assert_eq!(outcome.finished.skipped_too_large, 1);
    assert_eq!(outcome.finished.checked_files, 0);
}

#[test]
fn binary_file_skipped_and_counted() {
    let dir = tempfile::tempdir().unwrap();
    let mut content = vec![0u8, 1, 2, 3];
    content.extend_from_slice(b"password: FakePass123!\n");
    write_file(dir.path(), "bin.txt", &content);

    let outcome = sensitive_scan(dir.path(), &SensitiveConfig::default());
    assert_eq!(outcome.findings.len(), 0);
    assert_eq!(outcome.finished.skipped_binary, 1);
    assert_eq!(outcome.finished.checked_files, 0);
}

#[test]
fn utf16le_bom_content_is_read() {
    let dir = tempfile::tempdir().unwrap();
    let text = "email: a.b@example.com\npassword: Utf16Fake1\n";
    let mut bytes = vec![0xFF, 0xFE];
    for unit in text.encode_utf16() {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    write_file(dir.path(), "utf16.txt", &bytes);

    let outcome = sensitive_scan(dir.path(), &SensitiveConfig::default());
    assert_eq!(outcome.findings.len(), 1);
    let finding = &outcome.findings[0];
    assert_eq!(finding.counts.email, 1);
    assert_eq!(finding.counts.password, 1);
    assert_eq!(finding.email_lines, vec![1]);
    assert_eq!(finding.password_lines, vec![2]);
    assert_eq!(outcome.finished.skipped_binary, 0);
}

#[test]
fn sensitive_filenames_flagged_even_without_content_match() {
    let dir = tempfile::tempdir().unwrap();
    write_file(dir.path(), ".env", b"FOO=bar\n");
    write_file(dir.path(), ".env.production", b"FOO=bar\n");
    write_file(dir.path(), "credentials.json", b"{}\n");
    write_file(dir.path(), "server.key", b"not-a-real-key\n");
    write_file(dir.path(), "id_rsa", b"not-a-real-key\n");
    write_file(dir.path(), "normal.txt", b"hello world\n");

    // skip_hidden defaults to true; .env must still be found.
    let outcome = sensitive_scan(dir.path(), &SensitiveConfig::default());
    let flagged: Vec<&str> = outcome
        .findings
        .iter()
        .filter(|f| f.filename_flag)
        .map(|f| f.name.as_str())
        .collect();
    for expected in [
        ".env",
        ".env.production",
        "credentials.json",
        "server.key",
        "id_rsa",
    ] {
        assert!(
            flagged.contains(&expected),
            "{expected} not flagged: {flagged:?}"
        );
    }
    assert!(
        outcome.findings.iter().all(|f| f.name != "normal.txt"),
        "clean file must not be a finding"
    );
    let env = outcome.findings.iter().find(|f| f.name == ".env").unwrap();
    assert_eq!(env.counts.password, 0);
}

#[test]
fn duplicate_scan_never_reports_sensitive_data() {
    let dir = tempfile::tempdir().unwrap();
    let content = b"password: FakePass123!\nemail: a.b@example.com\n".repeat(40);
    write_file(dir.path(), "one.txt", &content);
    write_file(dir.path(), "two.txt", &content);

    // Duplicate scan groups them and carries no sensitive fields/values.
    let control = ScanControl::new();
    let mut config = scan_config(dir.path());
    config.min_size_bytes = 1;
    let outcome = run_scan(&config, &control, &|_| {}).unwrap();
    assert_eq!(outcome.groups.len(), 1);
    let serialized = serde_json::to_string(&outcome).unwrap();
    assert!(!serialized.contains("FakePass123"));
    assert!(!serialized.contains("masked_hints"));
    assert!(!serialized.contains("filename_flag"));

    // The separate sensitive scan does find them.
    let sensitive = sensitive_scan(dir.path(), &SensitiveConfig::default());
    assert_eq!(sensitive.findings.len(), 2);

    // Disabled toggle -> clear error, no scan.
    let disabled = SensitiveConfig {
        enabled: false,
        ..SensitiveConfig::default()
    };
    let control = ScanControl::new();
    assert!(run_sensitive_scan(&scan_config(dir.path()), &disabled, &control, &|_| {}).is_err());
}

#[test]
fn detect_toggles_gate_each_kind() {
    let dir = tempfile::tempdir().unwrap();
    write_file(
        dir.path(),
        "mix.txt",
        b"password: FakePass123!\nemail: a.b@example.com\nphone 0912 345 678\n",
    );
    let sensitive = SensitiveConfig {
        detect_password: false,
        detect_phone: false,
        ..SensitiveConfig::default()
    };
    let outcome = sensitive_scan(dir.path(), &sensitive);
    assert_eq!(outcome.findings.len(), 1);
    assert_eq!(outcome.findings[0].counts.password, 0);
    assert_eq!(outcome.findings[0].counts.phone, 0);
    assert_eq!(outcome.findings[0].counts.email, 1);
}

#[test]
fn mask_sensitive_text_masks_all_kinds() {
    let masked =
        mask_sensitive_text("password: FakePass123! email a.b@example.com phone 0912 345 678 end");
    assert!(!masked.contains("FakePass123"), "{masked}");
    assert!(!masked.contains("a.b@example.com"), "{masked}");
    assert!(!masked.contains("0912"), "{masked}");
    assert!(masked.contains("password: ••••"), "{masked}");
    assert!(masked.contains("a***@example.com"), "{masked}");
    assert!(masked.contains("09••••••78"), "{masked}");

    let masked = mask_sensitive_text(r#"{"password": "JsonFake789"}"#);
    assert_eq!(masked, r#"{"password": "••••"}"#);

    // Placeholders stay untouched; long digit strings stay untouched.
    assert_eq!(
        mask_sensitive_text("password: changeme"),
        "password: changeme"
    );
    assert_eq!(
        mask_sensitive_text("order 0901234567890123"),
        "order 0901234567890123"
    );
}

#[test]
fn exclude_extensions_apply_to_sensitive_scan() {
    let dir = tempfile::tempdir().unwrap();
    let secret = "password: <redacted>\nemail: a@example.com\n";
    write_file(dir.path(), "notes.txt", secret.as_bytes());
    write_file(dir.path(), "types/index.d.ts", secret.as_bytes());
    write_file(dir.path(), "debug.LOG", secret.as_bytes());

    let mut config = scan_config(dir.path());
    config.exclude_extensions = vec!["d.ts".to_string(), ".log".to_string()];
    let outcome = run_sensitive_scan(
        &config,
        &SensitiveConfig::default(),
        &ScanControl::new(),
        &|_| {},
    )
    .unwrap();
    assert_eq!(outcome.finished.skipped_excluded_extension, 2);
    assert_eq!(outcome.findings.len(), 1);
    assert_eq!(outcome.findings[0].name, "notes.txt");
}

#[test]
fn exclude_dir_names_apply_to_sensitive_scan() {
    let dir = tempfile::tempdir().unwrap();
    let secret = "password: FakePass123!\nemail: a@example.com\n";
    write_file(dir.path(), "notes.txt", secret.as_bytes());
    write_file(dir.path(), "build/keep.txt", secret.as_bytes());
    write_file(dir.path(), "node_modules/pkg/config.txt", secret.as_bytes());
    write_file(dir.path(), "proj/vendor/lib.txt", secret.as_bytes());
    write_file(dir.path(), "app/__pycache__/mod.txt", secret.as_bytes());

    // Default list prunes library dirs in the sensitive scan too.
    let outcome = sensitive_scan(dir.path(), &SensitiveConfig::default());
    assert_eq!(outcome.finished.skipped_excluded_dir, 3);
    let mut names: Vec<String> = outcome.findings.iter().map(|f| f.name.clone()).collect();
    names.sort();
    assert_eq!(names, vec!["keep.txt", "notes.txt"]);

    // Empty list (toggle off) checks inside library dirs as well.
    let mut config = scan_config(dir.path());
    config.exclude_dir_names = Vec::new();
    let outcome = run_sensitive_scan(
        &config,
        &SensitiveConfig::default(),
        &ScanControl::new(),
        &|_| {},
    )
    .unwrap();
    assert_eq!(outcome.finished.skipped_excluded_dir, 0);
    assert_eq!(outcome.findings.len(), 5);
}
