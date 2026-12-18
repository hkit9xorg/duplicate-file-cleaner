//! Git tracking check for sensitive files. Read-only: this module only
//! runs `git ls-files` / `git check-ignore` and, on explicit user
//! confirmation from the UI, appends one line to a repo's `.gitignore`.
//! It never runs `git rm`, `git commit` or `git push`.

use crate::long_path::{io_path, strip_extended_length_prefix};
use crate::models::{GitFileStatus, GitignoreAddResult};
use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Walk up from `path` (file or directory) looking for a `.git` entry.
/// Returns the repository root, if any.
pub fn find_repo_root(path: &str) -> Option<PathBuf> {
    let clean = strip_extended_length_prefix(path);
    let start = Path::new(&clean);
    let mut dir: Option<&Path> = if start.is_dir() {
        Some(start)
    } else {
        start.parent()
    };
    while let Some(current) = dir {
        if current.join(".git").exists() {
            return Some(current.to_path_buf());
        }
        dir = current.parent();
    }
    None
}

fn relative_slash(root: &Path, path: &str) -> Option<String> {
    let clean = strip_extended_length_prefix(path);
    let rel = Path::new(&clean).strip_prefix(root).ok()?;
    let parts: Vec<String> = rel
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    if parts.is_empty() {
        None
    } else {
        Some(parts.join("/"))
    }
}

fn run_git(root: &Path, args: &[&str], stdin_data: Option<&[u8]>) -> Option<(bool, Vec<u8>)> {
    let mut command = Command::new("git");
    command
        .arg("-C")
        .arg(root)
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    if stdin_data.is_some() {
        command.stdin(Stdio::piped());
    }
    let mut child = command.spawn().ok()?;
    if let Some(data) = stdin_data {
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(data);
        }
    }
    let output = child.wait_with_output().ok()?;
    Some((output.status.success(), output.stdout))
}

fn split_nul(bytes: &[u8]) -> HashSet<String> {
    bytes
        .split(|b| *b == 0)
        .filter(|chunk| !chunk.is_empty())
        .map(|chunk| String::from_utf8_lossy(chunk).into_owned())
        .collect()
}

/// Classify each path: tracked / ignored / untracked / no_repo / unknown.
/// `unknown` means the file sits in a repo but git is not available.
pub fn check_files(paths: &[String]) -> Vec<GitFileStatus> {
    let mut results: Vec<GitFileStatus> = Vec::with_capacity(paths.len());
    // Group indices by repo root so git runs once per repo per check.
    let mut by_root: HashMap<PathBuf, Vec<usize>> = HashMap::new();
    let mut roots: Vec<Option<PathBuf>> = Vec::with_capacity(paths.len());
    let mut relatives: Vec<Option<String>> = Vec::with_capacity(paths.len());
    for (index, path) in paths.iter().enumerate() {
        let root = find_repo_root(path);
        let relative = root
            .as_ref()
            .and_then(|root| relative_slash(root, path));
        if let (Some(root), Some(_)) = (&root, &relative) {
            by_root.entry(root.clone()).or_default().push(index);
        }
        roots.push(root);
        relatives.push(relative);
        results.push(GitFileStatus {
            path: path.clone(),
            status: "no_repo".to_string(),
            repo_root: None,
            relative_path: None,
        });
    }

    for (root, indices) in by_root {
        let rels: Vec<String> = indices
            .iter()
            .filter_map(|i| relatives[*i].clone())
            .collect();
        // Tracked files, in chunks to keep the command line bounded.
        let mut tracked: HashSet<String> = HashSet::new();
        let mut git_ok = true;
        for chunk in rels.chunks(100) {
            let mut args: Vec<&str> = vec!["ls-files", "-z", "--"];
            args.extend(chunk.iter().map(|s| s.as_str()));
            match run_git(&root, &args, None) {
                Some((_, stdout)) => tracked.extend(split_nul(&stdout)),
                None => {
                    git_ok = false;
                    break;
                }
            }
        }
        // Ignored files via check-ignore --stdin (exit 1 = none ignored).
        let mut ignored: HashSet<String> = HashSet::new();
        if git_ok {
            let mut input = Vec::new();
            for rel in &rels {
                input.extend_from_slice(rel.as_bytes());
                input.push(0);
            }
            match run_git(&root, &["check-ignore", "-z", "--stdin"], Some(&input)) {
                Some((_, stdout)) => ignored = split_nul(&stdout),
                None => git_ok = false,
            }
        }
        for index in indices {
            let relative = relatives[index].clone().unwrap_or_default();
            results[index].repo_root = Some(root.to_string_lossy().into_owned());
            results[index].relative_path = Some(relative.clone());
            results[index].status = if !git_ok {
                "unknown".to_string()
            } else if tracked.contains(&relative) {
                "tracked".to_string()
            } else if ignored.contains(&relative) {
                "ignored".to_string()
            } else {
                "untracked".to_string()
            };
        }
    }
    results
}

/// Escape a relative path for one .gitignore line, anchored at repo root.
pub fn gitignore_line(relative_path: &str) -> String {
    let mut out = String::from("/");
    for ch in relative_path.chars() {
        if matches!(ch, '#' | '!' | '[' | ']') {
            out.push('\\');
        }
        out.push(ch);
    }
    // Trailing spaces are stripped by git unless escaped.
    while out.ends_with(' ') {
        out.pop();
        out.push_str("\\ ");
    }
    out
}

/// Append `relative_path` to `<repo_root>/.gitignore`. Only ever called
/// after the user confirms in the UI. Creates the file when missing and
/// does not duplicate an existing line.
pub fn add_to_gitignore(
    repo_root: &str,
    relative_path: &str,
) -> Result<GitignoreAddResult, String> {
    let root_clean = strip_extended_length_prefix(repo_root);
    let root = Path::new(&root_clean);
    if !root.join(".git").exists() {
        return Err(format!("{root_clean} không phải thư mục gốc của repo Git"));
    }
    let relative = relative_path.trim().trim_start_matches('/');
    if relative.is_empty()
        || relative.split('/').any(|part| part == ".." || part.is_empty())
        || Path::new(relative).is_absolute()
    {
        return Err("Đường dẫn tương đối không hợp lệ".to_string());
    }
    let line = gitignore_line(relative);
    let gitignore_path = root.join(".gitignore");
    let existing = std::fs::read_to_string(io_path(&gitignore_path.to_string_lossy()))
        .unwrap_or_default();
    let already_present = existing
        .lines()
        .any(|existing_line| existing_line.trim() == line);
    if !already_present {
        let mut content = existing.clone();
        if !content.is_empty() && !content.ends_with('\n') {
            content.push('\n');
        }
        content.push_str("# Duplicate File Cleaner: file nhạy cảm, không đưa lên Git\n");
        content.push_str(&line);
        content.push('\n');
        std::fs::write(io_path(&gitignore_path.to_string_lossy()), content)
            .map_err(|e| format!("Không ghi được .gitignore: {e}"))?;
    }
    Ok(GitignoreAddResult {
        gitignore_path: gitignore_path.to_string_lossy().into_owned(),
        added_line: line,
        already_present,
    })
}
