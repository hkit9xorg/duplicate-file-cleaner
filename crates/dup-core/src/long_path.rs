use std::path::PathBuf;

/// Convert a Windows path to extended-length form (`\\?\...`) so paths
/// longer than MAX_PATH (260 chars) work with Win32 APIs.
///
/// - Already extended (`\\?\...`) or device (`\\.\...`) paths are returned as-is.
/// - UNC `\\server\share\...` becomes `\\?\UNC\server\share\...`.
/// - Drive paths `C:\...` / `C:/...` become `\\?\C:\...`.
/// - Relative paths are returned unchanged.
pub fn to_extended_length_path(path: &str) -> String {
    if path.starts_with(r"\\?\") || path.starts_with(r"\\.\") {
        return path.to_string();
    }
    // UNC: \\server\share or //server/share
    if let Some(rest) = path.strip_prefix(r"\\").or_else(|| path.strip_prefix("//")) {
        if !rest.is_empty() {
            return format!(r"\\?\UNC\{}", rest.replace('/', "\\"));
        }
        return path.to_string();
    }
    let bytes = path.as_bytes();
    if bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'\\' || bytes[2] == b'/')
    {
        return format!(r"\\?\{}", path.replace('/', "\\"));
    }
    path.to_string()
}

/// Inverse of [`to_extended_length_path`]: strip the `\\?\` / `\\?\UNC\` prefix.
pub fn strip_extended_length_prefix(path: &str) -> String {
    if let Some(rest) = path.strip_prefix(r"\\?\") {
        // \\?\UNC\server\share -> \\server\share (UNC marker is case-insensitive)
        if rest.len() >= 4 && rest[..4].eq_ignore_ascii_case(r"UNC\") {
            return format!(r"\\{}", &rest[4..]);
        }
        return rest.to_string();
    }
    path.to_string()
}

/// Path to use for actual filesystem I/O: extended-length on Windows,
/// plain path elsewhere.
pub fn io_path(path: &str) -> PathBuf {
    #[cfg(windows)]
    {
        PathBuf::from(to_extended_length_path(path))
    }
    #[cfg(not(windows))]
    {
        PathBuf::from(path)
    }
}
