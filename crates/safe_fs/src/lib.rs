//! # safe_fs
//!
//! Small, well-tested filesystem primitives used wherever Zelauncher_v2 touches user or game files:
//! - [`atomic_write`]: write to a temporary file in the same directory, flush it to disk, then
//!   rename over the target, so a crash never leaves a half-written `SAVE.BIN` or texture.
//! - [`contained_path`]: join a *relative* path onto a base directory and prove the result stays
//!   inside it (no `..`, no absolute parts, no symlinked parent escaping the base).
//! - SHA-256 helpers.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};

use sha2::{Digest, Sha256};

/// Lowercase hex SHA-256 of a byte slice.
pub fn sha256_hex(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

/// Lowercase hex SHA-256 of a file, streamed.
pub fn sha256_file(path: &Path) -> io::Result<String> {
    let mut f = File::open(path)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(hex(&h.finalize()))
}

/// Lowercase hex encoding.
pub fn hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push(HEX[usize::from(b >> 4)] as char);
        s.push(HEX[usize::from(b & 15)] as char);
    }
    s
}

/// Read a whole file, refusing anything larger than `max` bytes.
pub fn read_capped(path: &Path, max: u64) -> io::Result<Vec<u8>> {
    let len = fs::metadata(path)?.len();
    if len > max {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("{} is too large ({len} bytes, limit {max})", path.display()),
        ));
    }
    let mut out = Vec::with_capacity(len as usize);
    File::open(path)?.take(max + 1).read_to_end(&mut out)?;
    if out.len() as u64 > max {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "file grew while reading",
        ));
    }
    Ok(out)
}

/// Atomically replace (or create) `path` with `bytes`.
///
/// The data goes to a uniquely named temporary file in the same directory, is synced to disk,
/// and is then renamed over the target (an atomic replace on the same filesystem, on both Linux
/// and Windows). If `path` is a symlink, the link itself is replaced, never its target.
/// On any error the temporary file is removed and the original file is left untouched.
pub fn atomic_write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "path has no parent directory")
        })?;
    let name = path
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "path has no file name"))?;
    let tmp = (0u32..1000)
        .map(|i| {
            let mut n = std::ffi::OsString::from(".");
            n.push(name);
            n.push(format!(".zl-tmp-{}-{i}", std::process::id()));
            dir.join(n)
        })
        .find(|p| !p.exists())
        .ok_or_else(|| {
            io::Error::new(io::ErrorKind::AlreadyExists, "no free temporary file name")
        })?;

    let result = (|| {
        let mut f = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        fs::rename(&tmp, path)?;
        sync_dir(dir);
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

#[cfg(unix)]
fn sync_dir(dir: &Path) {
    // Persist the rename itself; best effort.
    if let Ok(d) = File::open(dir) {
        let _ = d.sync_all();
    }
}

#[cfg(not(unix))]
fn sync_dir(_dir: &Path) {}

/// Error from [`contained_path`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EscapeError {
    /// The rejected relative path.
    pub rel: PathBuf,
    /// Why it was rejected.
    pub reason: &'static str,
}

impl std::fmt::Display for EscapeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "refusing path {:?}: {}", self.rel, self.reason)
    }
}

impl std::error::Error for EscapeError {}

/// Absolute form of `path` for comparing folders, also when it does not exist yet.
///
/// The deepest existing ancestor is canonicalized (symlinks resolved; on Windows this gives the
/// `\\?\` verbatim form) and the missing components are appended, with `.` and `..` resolved
/// lexically (they cannot be symlinks, since they do not exist). Two paths resolved this way can
/// be compared with `starts_with` whether or not they exist, which a plain `canonicalize` with a
/// fallback cannot guarantee on Windows. Returns `None` if no ancestor can be resolved.
pub fn resolve(path: &Path) -> Option<PathBuf> {
    let parts: Vec<Component> = path.components().collect();
    // Longest prefix that exists (and so can be canonicalized); the rest is applied lexically.
    let (mut out, rest) = (1..=parts.len()).rev().find_map(|n| {
        let prefix: PathBuf = parts[..n].iter().collect();
        prefix.canonicalize().ok().map(|c| (c, &parts[n..]))
    })?;
    for c in rest {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            Component::Normal(name) => out.push(name),
            _ => {}
        }
    }
    Some(out)
}

/// Join `rel` onto `base` and prove the result lies inside `base`.
///
/// `rel` must be relative and contain only normal components. The deepest existing ancestor of
/// the result is canonicalized and must stay under the canonicalized `base`, so a symlinked
/// directory cannot redirect writes elsewhere.
pub fn contained_path(base: &Path, rel: &Path) -> Result<PathBuf, EscapeError> {
    let err = |reason| EscapeError {
        rel: rel.to_path_buf(),
        reason,
    };
    if rel.as_os_str().is_empty() {
        return Err(err("empty path"));
    }
    if !rel.components().all(|c| matches!(c, Component::Normal(_))) {
        return Err(err("only plain relative components are allowed"));
    }
    let base_c = base
        .canonicalize()
        .map_err(|_| err("base directory does not exist"))?;
    let joined = base_c.join(rel);
    let existing = joined
        .ancestors()
        .find(|a| a.exists())
        .ok_or_else(|| err("no existing ancestor"))?;
    let existing_c = existing
        .canonicalize()
        .map_err(|_| err("cannot resolve path"))?;
    if !existing_c.starts_with(&base_c) {
        return Err(err("resolves outside the base directory"));
    }
    Ok(joined)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_compares_existing_and_missing_paths() {
        let d = tempfile::tempdir().unwrap();
        let root = resolve(d.path()).unwrap();
        assert_eq!(root, d.path().canonicalize().unwrap());
        // A missing folder resolves under its existing parent, in the same form (the Windows
        // verbatim prefix included), so containment checks work before it is created.
        let missing = resolve(&d.path().join("data/vanilla")).unwrap();
        assert!(missing.starts_with(&root));
        assert_eq!(missing, root.join("data").join("vanilla"));
        fs::create_dir_all(d.path().join("data")).unwrap();
        assert!(missing.starts_with(resolve(&d.path().join("data")).unwrap()));
        // `..` in the missing part is applied, not kept.
        assert_eq!(resolve(&d.path().join("a/../b")).unwrap(), root.join("b"));
    }

    #[test]
    fn hashing() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("f");
        fs::write(&p, vec![7u8; 3 << 20]).unwrap();
        assert_eq!(sha256_file(&p).unwrap(), sha256_hex(&vec![7u8; 3 << 20]));
    }

    #[test]
    fn atomic_write_creates_and_replaces_without_leftovers() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("SAVE.BIN");
        atomic_write(&p, b"one").unwrap();
        atomic_write(&p, b"two").unwrap();
        assert_eq!(fs::read(&p).unwrap(), b"two");
        let names: Vec<_> = fs::read_dir(d.path())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names, ["SAVE.BIN"], "no temp files left behind");
    }

    #[test]
    fn atomic_write_failure_leaves_original() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("target");
        fs::write(&p, b"original").unwrap();
        // Renaming a file over a non-empty directory fails: simulate with a dir target.
        let dir_target = d.path().join("adir");
        fs::create_dir(&dir_target).unwrap();
        fs::write(dir_target.join("x"), b"x").unwrap();
        assert!(atomic_write(&dir_target, b"new").is_err());
        assert_eq!(fs::read(&p).unwrap(), b"original");
        assert_eq!(
            fs::read_dir(d.path()).unwrap().count(),
            2,
            "temp file cleaned up"
        );
        assert!(atomic_write(&d.path().join("missing/dir/f"), b"x").is_err());
    }

    #[cfg(unix)]
    #[test]
    fn atomic_write_replaces_symlink_not_its_target() {
        let d = tempfile::tempdir().unwrap();
        let outside = d.path().join("outside");
        fs::write(&outside, b"keep").unwrap();
        let link = d.path().join("link");
        std::os::unix::fs::symlink(&outside, &link).unwrap();
        atomic_write(&link, b"new").unwrap();
        assert_eq!(fs::read(&outside).unwrap(), b"keep");
        assert_eq!(fs::read(&link).unwrap(), b"new");
    }

    #[test]
    fn read_capped_limits() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("f");
        fs::write(&p, [1u8; 10]).unwrap();
        assert_eq!(read_capped(&p, 10).unwrap().len(), 10);
        assert!(read_capped(&p, 9).is_err());
    }

    #[test]
    fn containment() {
        let d = tempfile::tempdir().unwrap();
        let base = d.path().join("game");
        fs::create_dir_all(base.join("Data/Wads")).unwrap();
        assert!(contained_path(&base, Path::new("Data/Wads/x.gz")).is_ok());
        assert!(
            contained_path(&base, Path::new("Data/New/deeper/file")).is_ok(),
            "non-existing tail is fine"
        );
        for bad in ["", "../x", "Data/../../x", "/etc/passwd", "./x"] {
            assert!(contained_path(&base, Path::new(bad)).is_err(), "{bad:?}");
        }
        assert!(contained_path(&d.path().join("nope"), Path::new("x")).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn containment_rejects_symlinked_escape() {
        let d = tempfile::tempdir().unwrap();
        let base = d.path().join("game");
        fs::create_dir_all(&base).unwrap();
        fs::create_dir_all(d.path().join("elsewhere")).unwrap();
        std::os::unix::fs::symlink(d.path().join("elsewhere"), base.join("Data")).unwrap();
        assert!(contained_path(&base, Path::new("Data/Wads/x.gz")).is_err());
    }
}
