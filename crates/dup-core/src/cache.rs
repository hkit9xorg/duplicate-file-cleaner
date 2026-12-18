use rusqlite::{params, Connection};
use std::path::Path;
use std::sync::{Mutex, MutexGuard};

/// SQLite-backed cache of partial/full hashes keyed by (path, size, mtime_ms).
/// All operations are best-effort: a cache failure never fails a scan.
pub struct HashCache {
    conn: Mutex<Connection>,
}

impl HashCache {
    pub fn open(path: &Path) -> Result<Self, String> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("Không tạo được thư mục cache: {e}"))?;
            }
        }
        let conn = Connection::open(path)
            .map_err(|e| format!("Không mở được file cache {}: {e}", path.display()))?;
        conn.execute_batch(
            "PRAGMA journal_mode=WAL;
             CREATE TABLE IF NOT EXISTS hash_cache (
                 path TEXT NOT NULL,
                 size INTEGER NOT NULL,
                 mtime_ms INTEGER NOT NULL,
                 partial_hash TEXT,
                 full_hash TEXT,
                 PRIMARY KEY (path, size, mtime_ms)
             );",
        )
        .map_err(|e| format!("Không khởi tạo được bảng cache: {e}"))?;
        Ok(HashCache {
            conn: Mutex::new(conn),
        })
    }

    fn lock(&self) -> MutexGuard<'_, Connection> {
        match self.conn.lock() {
            Ok(guard) => guard,
            // A poisoned mutex only means another thread panicked while
            // holding it; the connection itself is still usable.
            Err(poisoned) => poisoned.into_inner(),
        }
    }

    /// Returns `(partial_hash, full_hash)`; either may be `None`.
    pub fn get(&self, path: &str, size: u64, mtime_ms: i64) -> (Option<String>, Option<String>) {
        let conn = self.lock();
        let row = conn.query_row(
            "SELECT partial_hash, full_hash FROM hash_cache
             WHERE path = ?1 AND size = ?2 AND mtime_ms = ?3",
            params![path, size as i64, mtime_ms],
            |row| {
                Ok((
                    row.get::<_, Option<String>>(0)?,
                    row.get::<_, Option<String>>(1)?,
                ))
            },
        );
        match row {
            Ok(pair) => pair,
            Err(_) => (None, None),
        }
    }

    pub fn put_partial(&self, path: &str, size: u64, mtime_ms: i64, hash: &str) {
        let conn = self.lock();
        let _ = conn.execute(
            "INSERT INTO hash_cache (path, size, mtime_ms, partial_hash)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(path, size, mtime_ms)
             DO UPDATE SET partial_hash = excluded.partial_hash",
            params![path, size as i64, mtime_ms, hash],
        );
    }

    pub fn put_full(&self, path: &str, size: u64, mtime_ms: i64, hash: &str) {
        let conn = self.lock();
        let _ = conn.execute(
            "INSERT INTO hash_cache (path, size, mtime_ms, full_hash)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(path, size, mtime_ms)
             DO UPDATE SET full_hash = excluded.full_hash",
            params![path, size as i64, mtime_ms, hash],
        );
    }
}
