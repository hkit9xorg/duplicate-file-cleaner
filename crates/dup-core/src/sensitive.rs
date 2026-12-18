//! Sensitive-file marking: a SEPARATE scan from the duplicate scan.
//! `run_scan` never reads file contents looking for sensitive data; only
//! [`run_sensitive_scan`] does, and only when explicitly called.
//!
//! Findings carry counts, line numbers and masked hints only — the real
//! password/email/phone values never leave this module.

use crate::long_path::io_path;
use crate::models::{
    ScanConfig, SensitiveConfig, SensitiveCounts, SensitiveFinding, SensitiveFinished,
    SensitiveOutcome, SensitiveProgress,
};
use crate::pipeline::{build_pool, walk_collect, RawFile, ScanControl, SkipCollector};
use rayon::prelude::*;
use regex::Regex;
use std::io::{BufRead, BufReader, Read};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

pub enum SensitiveEvent {
    Progress(SensitiveProgress),
    Found(SensitiveFinding),
    Finished(SensitiveFinished),
}

const TEXT_EXTENSIONS: [&str; 33] = [
    "txt",
    "md",
    "csv",
    "tsv",
    "json",
    "xml",
    "ini",
    "cfg",
    "conf",
    "env",
    "log",
    "html",
    "htm",
    "js",
    "ts",
    "py",
    "php",
    "java",
    "cs",
    "cpp",
    "c",
    "h",
    "rs",
    "go",
    "rb",
    "sh",
    "bat",
    "ps1",
    "yml",
    "yaml",
    "toml",
    "properties",
    "sql",
];

/// Whether `ext` (no dot, any case) is a text-like extension whose content
/// may be checked. Extension-less files are handled separately by callers.
pub fn is_text_extension(ext: &str) -> bool {
    let ext = ext.trim().trim_start_matches('.').to_lowercase();
    TEXT_EXTENSIONS.contains(&ext.as_str())
}

/// Whether the file NAME alone marks the file as sensitive:
/// `.env` / `.env.*`, names containing credentials/password/passwd/secret,
/// `id_rsa`, and `.pem` / `.key` files.
pub fn is_sensitive_filename(name: &str) -> bool {
    let lower = name.to_lowercase();
    lower == ".env"
        || lower.starts_with(".env.")
        || lower.contains("credentials")
        || lower.contains("password")
        || lower.contains("passwd")
        || lower.contains("secret")
        || lower.contains("id_rsa")
        || lower.ends_with(".pem")
        || lower.ends_with(".key")
}

// ---------------------------------------------------------------------------
// Regexes (compiled once). The regex crate has no lookaround, so digit/word
// boundaries are checked manually around each match.
// ---------------------------------------------------------------------------

fn password_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        // Group 1: key + separator. Groups 3/4/5: double-quoted, single-quoted
        // or bare value. Group 2: the whole value token.
        // The pattern is a compile-time constant, so compilation cannot fail.
        Regex::new(
            r#"(?i)((?:password|passwd|pwd|mật\s*khẩu|mat\s*khau|mk)["']?\s*[:=]\s*)("([^"]*)"|'([^']*)'|([^\s,;}\]]+))"#,
        )
        .expect("static password regex must compile")
    })
}

fn email_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"[A-Za-z0-9._%+\-]+@[A-Za-z0-9.\-]+\.[A-Za-z]{2,}")
            .expect("static email regex must compile")
    })
}

fn phone_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        // Vietnamese mobile: 0[3-9] + 8 digits, or +84/84 + [3-9] + 8 digits,
        // with optional space/dot/dash separators between digit groups.
        Regex::new(r"(?:\+84|84|0)[\s.\-]?[3-9](?:[\s.\-]?\d){8}")
            .expect("static phone regex must compile")
    })
}

fn char_before(text: &str, byte_idx: usize) -> Option<char> {
    text[..byte_idx].chars().next_back()
}

fn char_after(text: &str, byte_idx: usize) -> Option<char> {
    text[byte_idx..].chars().next()
}

fn next_char_boundary(text: &str, byte_idx: usize) -> usize {
    let mut idx = byte_idx + 1;
    while idx < text.len() && !text.is_char_boundary(idx) {
        idx += 1;
    }
    idx
}

/// Placeholder values that must not be flagged as real passwords.
fn is_placeholder(value: &str) -> bool {
    let v = value.trim();
    if v.is_empty() {
        return true;
    }
    if v.chars().all(|c| c == '*' || c == '•') {
        return true;
    }
    let lower = v.to_lowercase();
    if lower.starts_with("xxx") || lower.starts_with("example") {
        return true;
    }
    if matches!(
        lower.as_str(),
        "your_password"
            | "your-password"
            | "yourpassword"
            | "null"
            | "none"
            | "changeme"
            | "change_me"
            | "change-me"
            | "password"
    ) {
        return true;
    }
    (v.starts_with('<') && v.ends_with('>')) || v.starts_with("${") || v.starts_with("{{")
}

fn mask_email(email: &str) -> String {
    match email.split_once('@') {
        Some((local, domain)) => {
            let first = local.chars().next().unwrap_or('*');
            format!("{first}***@{domain}")
        }
        None => "***".to_string(),
    }
}

fn mask_phone(matched: &str) -> String {
    let digits: String = matched.chars().filter(|c| c.is_ascii_digit()).collect();
    // Normalize +84xxxxxxxxx to 0xxxxxxxxx for display.
    let normalized = if digits.len() == 11 && digits.starts_with("84") {
        format!("0{}", &digits[2..])
    } else {
        digits
    };
    if normalized.len() >= 4 {
        format!(
            "{}••••••{}",
            &normalized[..2],
            &normalized[normalized.len() - 2..]
        )
    } else {
        "••••••".to_string()
    }
}

/// Mask password values, emails and Vietnamese phone numbers in `text`.
/// Keys and surrounding text are preserved; placeholder values are left alone.
pub fn mask_sensitive_text(text: &str) -> String {
    // 1) Password values.
    let masked = password_regex().replace_all(text, |caps: &regex::Captures| {
        let whole = match caps.get(0) {
            Some(m) => m,
            None => return String::new(),
        };
        if let Some(before) = char_before(text, whole.start()) {
            if before.is_alphanumeric() {
                return whole.as_str().to_string();
            }
        }
        let prefix = caps.get(1).map(|m| m.as_str()).unwrap_or("");
        let (value, quote) = if let Some(m) = caps.get(3) {
            (m.as_str(), "\"")
        } else if let Some(m) = caps.get(4) {
            (m.as_str(), "'")
        } else if let Some(m) = caps.get(5) {
            (m.as_str(), "")
        } else {
            ("", "")
        };
        if is_placeholder(value) {
            return whole.as_str().to_string();
        }
        format!("{prefix}{quote}••••{quote}")
    });

    // 2) Emails.
    let masked = email_regex().replace_all(&masked, |caps: &regex::Captures| {
        let whole = match caps.get(0) {
            Some(m) => m,
            None => return String::new(),
        };
        if let Some(before) = char_before(&masked, whole.start()) {
            if before.is_alphanumeric() || matches!(before, '.' | '_' | '%' | '+' | '-') {
                return whole.as_str().to_string();
            }
        }
        mask_email(whole.as_str())
    });

    // 3) Phone numbers.
    let masked = phone_regex().replace_all(&masked, |caps: &regex::Captures| {
        let whole = match caps.get(0) {
            Some(m) => m,
            None => return String::new(),
        };
        let before_ok = match char_before(&masked, whole.start()) {
            Some(c) => !c.is_ascii_digit() && c != '+',
            None => true,
        };
        let after_ok = match char_after(&masked, whole.end()) {
            Some(c) => !c.is_ascii_digit(),
            None => true,
        };
        if before_ok && after_ok {
            mask_phone(whole.as_str())
        } else {
            whole.as_str().to_string()
        }
    });

    masked.into_owned()
}

// ---------------------------------------------------------------------------
// Per-file content detector.
// ---------------------------------------------------------------------------

#[derive(Default)]
struct Detector {
    counts: SensitiveCounts,
    password_lines: Vec<usize>,
    email_lines: Vec<usize>,
    phone_lines: Vec<usize>,
    masked_hints: Vec<String>,
}

impl Detector {
    fn add_hint(&mut self, hint: String) {
        if self.masked_hints.len() < 20 && !self.masked_hints.contains(&hint) {
            self.masked_hints.push(hint);
        }
    }

    fn push_line(lines: &mut Vec<usize>, line_no: usize) {
        if lines.len() < 20 && lines.last() != Some(&line_no) {
            lines.push(line_no);
        }
    }

    fn process_line(&mut self, line: &str, line_no: usize, config: &SensitiveConfig) {
        if config.detect_password {
            self.detect_passwords(line, line_no);
        }
        if config.detect_email {
            self.detect_emails(line, line_no);
        }
        if config.detect_phone {
            self.detect_phones(line, line_no);
        }
    }

    fn detect_passwords(&mut self, line: &str, line_no: usize) {
        let re = password_regex();
        let mut pos = 0usize;
        while pos < line.len() {
            let caps = match re.captures_at(line, pos) {
                Some(caps) => caps,
                None => break,
            };
            let whole = match caps.get(0) {
                Some(m) => m,
                None => break,
            };
            let boundary_ok = match char_before(line, whole.start()) {
                Some(c) => !c.is_alphanumeric(),
                None => true,
            };
            if !boundary_ok {
                pos = next_char_boundary(line, whole.start());
                continue;
            }
            let value = caps
                .get(3)
                .or_else(|| caps.get(4))
                .or_else(|| caps.get(5))
                .map(|m| m.as_str())
                .unwrap_or("");
            if !is_placeholder(value) {
                self.counts.password += 1;
                Self::push_line(&mut self.password_lines, line_no);
                self.add_hint(format!("Mật khẩu dòng {line_no}: ••••"));
            }
            pos = whole.end().max(next_char_boundary(line, whole.start()));
        }
    }

    fn detect_emails(&mut self, line: &str, line_no: usize) {
        let re = email_regex();
        let mut pos = 0usize;
        while pos < line.len() {
            let m = match re.find_at(line, pos) {
                Some(m) => m,
                None => break,
            };
            let boundary_ok = match char_before(line, m.start()) {
                Some(c) => !(c.is_alphanumeric() || matches!(c, '.' | '_' | '%' | '+' | '-')),
                None => true,
            };
            if boundary_ok {
                self.counts.email += 1;
                Self::push_line(&mut self.email_lines, line_no);
                self.add_hint(mask_email(m.as_str()));
                pos = m.end();
            } else {
                pos = next_char_boundary(line, m.start());
            }
        }
    }

    fn detect_phones(&mut self, line: &str, line_no: usize) {
        let re = phone_regex();
        let mut pos = 0usize;
        while pos < line.len() {
            let m = match re.find_at(line, pos) {
                Some(m) => m,
                None => break,
            };
            let before_ok = match char_before(line, m.start()) {
                Some(c) => !c.is_ascii_digit() && c != '+',
                None => true,
            };
            let after_ok = match char_after(line, m.end()) {
                Some(c) => !c.is_ascii_digit(),
                None => true,
            };
            if before_ok && after_ok {
                self.counts.phone += 1;
                Self::push_line(&mut self.phone_lines, line_no);
                self.add_hint(mask_phone(m.as_str()));
                pos = m.end();
            } else {
                // Not a standalone number (part of a longer digit string);
                // retry from the next character so a real number later in
                // the line is still found.
                pos = next_char_boundary(line, m.start());
            }
        }
    }
}

enum ContentOutcome {
    Checked(Box<Detector>),
    Binary,
    Cancelled,
    Error(String),
}

#[derive(PartialEq)]
enum Encoding {
    Utf8,
    Utf16Le,
    Utf16Be,
}

/// Stream a text file line by line (UTF-8 / UTF-8 BOM / UTF-16LE/BE BOM),
/// never loading it whole. Binary files (NUL in the first 8 KiB, except
/// UTF-16 BOM) are reported as `Binary`.
fn scan_content(path: &str, config: &SensitiveConfig, control: &ScanControl) -> ContentOutcome {
    let file = match std::fs::File::open(io_path(path)) {
        Ok(file) => file,
        Err(err) => return ContentOutcome::Error(format!("Không mở được file: {err}")),
    };
    let mut reader = BufReader::with_capacity(16 * 1024, file);
    let encoding = {
        let head = match reader.fill_buf() {
            Ok(head) => head,
            Err(err) => return ContentOutcome::Error(format!("Không đọc được file: {err}")),
        };
        if head.starts_with(&[0xFF, 0xFE]) {
            Encoding::Utf16Le
        } else if head.starts_with(&[0xFE, 0xFF]) {
            Encoding::Utf16Be
        } else {
            let probe = &head[..head.len().min(8 * 1024)];
            if probe.contains(&0) {
                return ContentOutcome::Binary;
            }
            Encoding::Utf8
        }
    };

    let mut detector = Detector::default();
    match encoding {
        Encoding::Utf8 => {
            let mut line_no = 0usize;
            let mut buf: Vec<u8> = Vec::new();
            loop {
                if line_no % 64 == 0 && !control.wait_if_paused() {
                    return ContentOutcome::Cancelled;
                }
                buf.clear();
                match reader.read_until(b'\n', &mut buf) {
                    Ok(0) => break,
                    Ok(_) => {
                        line_no += 1;
                        let text = String::from_utf8_lossy(&buf);
                        let text = text.trim_end_matches(['\n', '\r']);
                        let text = if line_no == 1 {
                            text.strip_prefix('\u{feff}').unwrap_or(text)
                        } else {
                            text
                        };
                        detector.process_line(text, line_no, config);
                    }
                    Err(err) => {
                        return ContentOutcome::Error(format!("Không đọc được file: {err}"))
                    }
                }
            }
        }
        Encoding::Utf16Le | Encoding::Utf16Be => {
            let little_endian = encoding == Encoding::Utf16Le;
            // Consume the 2-byte BOM.
            let mut bom = [0u8; 2];
            if reader.read_exact(&mut bom).is_err() {
                return ContentOutcome::Checked(Box::new(detector));
            }
            let mut leftover_byte: Option<u8> = None;
            let mut pending_units: Vec<u16> = Vec::new();
            let mut line_buf = String::new();
            let mut line_no = 1usize;
            let mut chunk = [0u8; 8 * 1024];
            loop {
                if !control.wait_if_paused() {
                    return ContentOutcome::Cancelled;
                }
                let n = match reader.read(&mut chunk) {
                    Ok(0) => break,
                    Ok(n) => n,
                    Err(err) => {
                        return ContentOutcome::Error(format!("Không đọc được file: {err}"))
                    }
                };
                let mut bytes: Vec<u8> = Vec::with_capacity(n + 1);
                if let Some(b) = leftover_byte.take() {
                    bytes.push(b);
                }
                bytes.extend_from_slice(&chunk[..n]);
                if bytes.len() % 2 == 1 {
                    leftover_byte = bytes.pop();
                }
                for pair in bytes.chunks_exact(2) {
                    let unit = if little_endian {
                        u16::from_le_bytes([pair[0], pair[1]])
                    } else {
                        u16::from_be_bytes([pair[0], pair[1]])
                    };
                    pending_units.push(unit);
                }
                // Hold back a trailing high surrogate so a pair split across
                // chunks still decodes correctly.
                let hold = match pending_units.last() {
                    Some(&u) if (0xD800..0xDC00).contains(&u) => pending_units.pop(),
                    _ => None,
                };
                for ch in char::decode_utf16(pending_units.drain(..)) {
                    let ch = ch.unwrap_or(char::REPLACEMENT_CHARACTER);
                    if ch == '\n' {
                        let line = line_buf.trim_end_matches('\r').to_string();
                        detector.process_line(&line, line_no, config);
                        line_buf.clear();
                        line_no += 1;
                    } else {
                        line_buf.push(ch);
                    }
                }
                if let Some(u) = hold {
                    pending_units.push(u);
                }
            }
            if !line_buf.is_empty() {
                let line = line_buf.trim_end_matches('\r').to_string();
                detector.process_line(&line, line_no, config);
            }
        }
    }
    ContentOutcome::Checked(Box::new(detector))
}

// ---------------------------------------------------------------------------
// The sensitive scan itself.
// ---------------------------------------------------------------------------

pub fn run_sensitive_scan(
    scan: &ScanConfig,
    sensitive: &SensitiveConfig,
    control: &ScanControl,
    on_event: &(dyn Fn(SensitiveEvent) + Sync),
) -> Result<SensitiveOutcome, String> {
    if !sensitive.enabled {
        return Err("Tính năng đánh dấu file nhạy cảm đang tắt (enabled = false)".to_string());
    }
    if scan.include_dirs.is_empty() {
        return Err("Chưa chọn thư mục cần quét".to_string());
    }
    let started = Instant::now();
    let skipped = SkipCollector::new();
    let checked_files = AtomicUsize::new(0);
    let found_files = AtomicUsize::new(0);
    let skipped_too_large = AtomicUsize::new(0);
    let skipped_binary = AtomicUsize::new(0);
    let skipped_excluded_extension = AtomicUsize::new(0);
    let skipped_excluded_dir = AtomicUsize::new(0);
    let completed = AtomicUsize::new(0);

    let emit_progress = |phase: &str, scanned: usize, current: &str| {
        on_event(SensitiveEvent::Progress(SensitiveProgress {
            phase: phase.to_string(),
            scanned_files: scanned,
            checked_files: checked_files.load(Ordering::Relaxed),
            found_files: found_files.load(Ordering::Relaxed),
            skipped_too_large: skipped_too_large.load(Ordering::Relaxed),
            skipped_binary: skipped_binary.load(Ordering::Relaxed),
            skipped_files_count: skipped.count(),
            skipped_excluded_extension: skipped_excluded_extension.load(Ordering::Relaxed),
            skipped_excluded_dir: skipped_excluded_dir.load(Ordering::Relaxed),
            current_path: current.to_string(),
        }));
    };

    emit_progress("walking", 0, "");
    // Uses include/exclude dirs, skip_hidden, skip_system and
    // exclude_extensions from ScanConfig, but deliberately NOT its
    // min/max size or include-extension filters.
    let walk = walk_collect(
        scan,
        control,
        true,
        &skipped,
        &skipped_excluded_extension,
        &skipped_excluded_dir,
        &|scanned, current| {
            emit_progress("walking", scanned, current);
        },
    );
    let scanned_files = walk.scanned_files;
    emit_progress("checking", scanned_files, "");

    let pool = build_pool(scan.thread_count)?;
    let findings: Mutex<Vec<SensitiveFinding>> = Mutex::new(Vec::new());

    pool.install(|| {
        walk.files.par_iter().for_each(|file: &RawFile| {
            if control.is_cancelled() {
                return;
            }
            let filename_flag = is_sensitive_filename(&file.name);
            let text_eligible = file.extension.is_empty() || is_text_extension(&file.extension);
            let mut detector = Detector::default();

            if text_eligible {
                if file.size > sensitive.max_file_size_bytes {
                    skipped_too_large.fetch_add(1, Ordering::Relaxed);
                } else {
                    match scan_content(&file.path, sensitive, control) {
                        ContentOutcome::Checked(found) => {
                            checked_files.fetch_add(1, Ordering::Relaxed);
                            detector = *found;
                        }
                        ContentOutcome::Binary => {
                            skipped_binary.fetch_add(1, Ordering::Relaxed);
                        }
                        ContentOutcome::Cancelled => return,
                        ContentOutcome::Error(message) => {
                            skipped.add(&file.path, message);
                        }
                    }
                }
            }

            let total = detector.counts.password + detector.counts.email + detector.counts.phone;
            if filename_flag || total > 0 {
                let finding = SensitiveFinding {
                    id: file.path.clone(),
                    path: file.path.clone(),
                    name: file.name.clone(),
                    parent_dir: file.parent_dir.clone(),
                    size: file.size,
                    modified_ms: file.modified_ms,
                    extension: file.extension.clone(),
                    counts: detector.counts,
                    filename_flag,
                    password_lines: detector.password_lines,
                    email_lines: detector.email_lines,
                    phone_lines: detector.phone_lines,
                    masked_hints: detector.masked_hints,
                };
                found_files.fetch_add(1, Ordering::Relaxed);
                on_event(SensitiveEvent::Found(finding.clone()));
                if let Ok(mut all) = findings.lock() {
                    all.push(finding);
                }
            }

            let done = completed.fetch_add(1, Ordering::Relaxed) + 1;
            if done % 50 == 0 {
                emit_progress("checking", scanned_files, &file.path);
            }
        });
    });

    let mut findings = match findings.into_inner() {
        Ok(findings) => findings,
        Err(poisoned) => poisoned.into_inner(),
    };
    findings.sort_by(|a, b| a.path.cmp(&b.path));

    emit_progress("checking", scanned_files, "");
    let finished = SensitiveFinished {
        total_time_ms: started.elapsed().as_millis() as u64,
        scanned_files,
        checked_files: checked_files.load(Ordering::Relaxed),
        found_files: findings.len(),
        skipped_too_large: skipped_too_large.load(Ordering::Relaxed),
        skipped_binary: skipped_binary.load(Ordering::Relaxed),
        skipped_files_count: skipped.count(),
        skipped_excluded_extension: skipped_excluded_extension.load(Ordering::Relaxed),
        skipped_excluded_dir: skipped_excluded_dir.load(Ordering::Relaxed),
        skipped_samples: skipped.samples(),
        cancelled: walk.cancelled || control.is_cancelled(),
    };
    on_event(SensitiveEvent::Finished(finished.clone()));
    Ok(SensitiveOutcome { findings, finished })
}
