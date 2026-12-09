//! SHA-256 of texture files, remembered by path, size and modification time.
//!
//! Listing the robe library checks every texture against its manifest hash. Without a memo that
//! hashes every byte of every robe each time the list is shown (tens of MB per robe). The memo is
//! only a shortcut for listing: installing a robe in the game re-hashes the bytes it writes
//! ([`crate::Robe::pixels`]).

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Entry {
    len: u64,
    /// Modification time, nanoseconds since the Unix epoch.
    mtime: u128,
    sha256: String,
}

/// Remembered file hashes, optionally kept in a JSON file between runs.
#[derive(Debug, Default)]
pub struct HashMemo {
    file: Option<PathBuf>,
    map: Mutex<(HashMap<String, Entry>, bool)>,
}

/// Largest memo file read (a few hundred bytes per texture).
const MAX_MEMO: u64 = 16 * 1024 * 1024;

impl HashMemo {
    /// A memo kept in `file` (read now if it exists; a damaged file is ignored), or only in memory.
    pub fn new(file: Option<PathBuf>) -> HashMemo {
        let map = file
            .as_deref()
            .and_then(|f| safe_fs::read_capped(f, MAX_MEMO).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        HashMemo {
            file,
            map: Mutex::new((map, false)),
        }
    }

    /// SHA-256 of a file, from the memo when its size and modification time are unchanged.
    pub fn sha256_file(&self, path: &Path) -> io::Result<String> {
        let meta = std::fs::metadata(path)?;
        let mtime = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_nanos());
        let key = path.to_string_lossy().into_owned();
        if let Some(mtime) = mtime {
            let guard = self.map.lock().expect("hash memo lock");
            if let Some(e) = guard.0.get(&key)
                && e.len == meta.len()
                && e.mtime == mtime
            {
                return Ok(e.sha256.clone());
            }
        }
        let sha256 = safe_fs::sha256_file(path)?;
        if let Some(mtime) = mtime {
            let mut guard = self.map.lock().expect("hash memo lock");
            guard.0.insert(
                key,
                Entry {
                    len: meta.len(),
                    mtime,
                    sha256: sha256.clone(),
                },
            );
            guard.1 = true;
        }
        Ok(sha256)
    }

    /// Forget files that no longer exist, and write the memo file if anything changed.
    pub fn save(&self) {
        let Some(file) = &self.file else { return };
        let mut guard = self.map.lock().expect("hash memo lock");
        if !guard.1 {
            return;
        }
        guard.0.retain(|k, _| Path::new(k).is_file());
        if let Ok(json) = serde_json::to_vec(&guard.0)
            && safe_fs::atomic_write(file, &json).is_ok()
        {
            guard.1 = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remembers_until_the_file_changes() {
        let dir = tempfile::TempDir::new().unwrap();
        let f = dir.path().join("t.dds");
        std::fs::write(&f, b"one").unwrap();
        let memo_file = dir.path().join("memo.json");
        let memo = HashMemo::new(Some(memo_file.clone()));
        let h1 = memo.sha256_file(&f).unwrap();
        assert_eq!(h1, safe_fs::sha256_hex(b"one"));
        memo.save();

        // A new memo reads the file back.
        let memo = HashMemo::new(Some(memo_file.clone()));
        assert_eq!(memo.sha256_file(&f).unwrap(), h1);

        // Changing the content (and so the size) is noticed.
        std::fs::write(&f, b"three").unwrap();
        assert_eq!(memo.sha256_file(&f).unwrap(), safe_fs::sha256_hex(b"three"));

        // A damaged memo file is ignored.
        std::fs::write(&memo_file, b"{not json").unwrap();
        let memo = HashMemo::new(Some(memo_file));
        assert_eq!(memo.sha256_file(&f).unwrap(), safe_fs::sha256_hex(b"three"));
    }
}
