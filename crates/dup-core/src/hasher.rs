use crate::long_path::io_path;
use crate::pipeline::ScanControl;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;
use xxhash_rust::xxh3::Xxh3;

/// Size of the head/tail chunk read for a partial hash.
pub const PARTIAL_CHUNK: u64 = 64 * 1024;

fn cancelled_err() -> io::Error {
    io::Error::new(io::ErrorKind::Interrupted, "cancelled")
}

fn check_control(control: &ScanControl) -> io::Result<()> {
    if control.wait_if_paused() {
        Ok(())
    } else {
        Err(cancelled_err())
    }
}

fn digest_hex(hasher: &Xxh3) -> String {
    format!("{:032x}", hasher.digest128())
}

/// Stream the whole file through XXH3-128 with a 1 MiB buffer.
/// Pause/cancel are checked on every chunk.
fn hash_stream(file: &mut File, control: &ScanControl) -> io::Result<String> {
    let mut hasher = Xxh3::new();
    let mut buf = vec![0u8; 1024 * 1024];
    loop {
        check_control(control)?;
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(digest_hex(&hasher))
}

/// Full XXH3-128 hash of the file, as 32 hex chars.
pub fn full_hash(path: &Path, control: &ScanControl) -> io::Result<String> {
    let mut file = File::open(io_path(&path.to_string_lossy()))?;
    hash_stream(&mut file, control)
}

/// Partial hash: returns `(hash, is_full)`.
///
/// Files of at most 128 KiB are hashed whole, so `is_full` is true and the
/// hash equals [`full_hash`] of the same file. Larger files hash the first
/// 64 KiB, the last 64 KiB and the file size.
pub fn partial_hash(path: &Path, size: u64, control: &ScanControl) -> io::Result<(String, bool)> {
    let mut file = File::open(io_path(&path.to_string_lossy()))?;
    if size <= PARTIAL_CHUNK * 2 {
        let hash = hash_stream(&mut file, control)?;
        return Ok((hash, true));
    }
    let mut hasher = Xxh3::new();
    let mut buf = vec![0u8; PARTIAL_CHUNK as usize];

    check_control(control)?;
    file.read_exact(&mut buf)?;
    hasher.update(&buf);

    file.seek(SeekFrom::Start(size - PARTIAL_CHUNK))?;
    check_control(control)?;
    file.read_exact(&mut buf)?;
    hasher.update(&buf);

    hasher.update(&size.to_le_bytes());
    Ok((digest_hex(&hasher), false))
}
