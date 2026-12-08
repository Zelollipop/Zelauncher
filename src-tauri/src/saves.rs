//! Writing `SAVE.BIN` into an account's save folders, with rolling backups.
//!
//! Before a save folder's `SAVE.BIN` is replaced, the current file is copied to
//! `<data dir>/save_backups/<account id>/<unix ms>-<steam|local>.BIN` (unless it is identical to the
//! new save or to the newest backup). The newest [`KEEP`] backups per account are kept. Every write is
//! atomic and read back.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;

use crate::service::{AppError, AppResult};

/// Backups kept per account.
pub const KEEP: usize = 20;
/// Largest file treated as a save (Journey saves are 32 KiB).
const MAX_SAVE: u64 = 1 << 20;

/// A backed-up save, as Settings lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BackupView {
    /// File name (the restore key).
    pub name: String,
    /// When it was taken (Unix milliseconds).
    pub time_ms: u64,
    /// Folder it came from: `steam` or `local`.
    pub kind: String,
    /// What the save holds, e.g. "Level 3 · White robe, tier 2 · scarf 12", if it parses.
    pub summary: Option<String>,
}

/// Outcome of writing one save folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Written {
    /// Folder.
    pub dir: PathBuf,
    /// A previous save was backed up.
    pub backed_up: bool,
}

fn kind_of(dir: &Path) -> &'static str {
    match steam_manager::validate_save_dir(dir) {
        Ok(v) if matches!(v.kind, steam_manager::SaveDirKind::Local) => "local",
        _ => "steam",
    }
}

/// `<unix ms>-<steam|local>.BIN`, nothing else (so a name from the UI cannot leave the folder).
fn parse_name(name: &str) -> Option<(u64, &str)> {
    let stem = name.strip_suffix(".BIN")?;
    let (ms, kind) = stem.split_once('-')?;
    if ms.is_empty() || ms.len() > 20 || !ms.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if kind != "steam" && kind != "local" {
        return None;
    }
    Some((ms.parse().ok()?, kind))
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// A summary line of a save, if it parses.
pub fn summary(bytes: &[u8]) -> Option<String> {
    let c = save_engine::parse(bytes).ok()?.config().ok()?;
    let robe = match c.robe.color() {
        save_engine::RobeColor::Red => "Red",
        save_engine::RobeColor::White => "White",
    };
    Some(format!(
        "{} · {robe} robe, tier {} · scarf {}",
        c.level.name(),
        c.robe.tier(),
        c.scarf.get()
    ))
}

/// Rolling backups of one account.
pub struct Backups {
    dir: PathBuf,
}

impl Backups {
    /// Backups of `account_id` under `root` (the id is checked: letters, digits, dashes).
    pub fn new(root: &Path, account_id: &str) -> AppResult<Backups> {
        let ok = (1..=40).contains(&account_id.len())
            && account_id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-');
        if !ok {
            return Err(AppError(format!("invalid account id {account_id:?}")));
        }
        Ok(Backups {
            dir: root.join(account_id),
        })
    }

    /// Backups, newest first.
    pub fn list(&self) -> Vec<(String, u64, String)> {
        let mut v: Vec<(String, u64, String)> = std::fs::read_dir(&self.dir)
            .map(|rd| {
                rd.flatten()
                    .filter_map(|e| {
                        let name = e.file_name().into_string().ok()?;
                        let (ms, kind) = parse_name(&name)?;
                        let kind = kind.to_owned();
                        e.path().is_file().then_some((name, ms, kind))
                    })
                    .collect()
            })
            .unwrap_or_default();
        v.sort_by(|a, b| b.1.cmp(&a.1).then(b.0.cmp(&a.0)));
        v
    }

    /// Listing for the UI.
    pub fn views(&self) -> Vec<BackupView> {
        self.list()
            .into_iter()
            .map(|(name, time_ms, kind)| BackupView {
                summary: safe_fs::read_capped(&self.dir.join(&name), MAX_SAVE)
                    .ok()
                    .and_then(|b| summary(&b)),
                name,
                time_ms,
                kind,
            })
            .collect()
    }

    /// Read a backup by name.
    pub fn read(&self, name: &str) -> AppResult<Vec<u8>> {
        if parse_name(name).is_none() {
            return Err(AppError(format!("no backup {name:?}")));
        }
        let p = self.dir.join(name);
        safe_fs::read_capped(&p, MAX_SAVE).map_err(|e| AppError(format!("{}: {e}", p.display())))
    }

    /// Keep a copy of `current` (taken from a `kind` folder). Skipped when identical to the newest
    /// backup. Returns whether a file was written.
    fn keep(&self, current: &[u8], kind: &str) -> AppResult<bool> {
        let list = self.list();
        if let Some((newest, _, _)) = list.first()
            && self.read(newest).ok().as_deref() == Some(current)
        {
            return Ok(false);
        }
        std::fs::create_dir_all(&self.dir)
            .map_err(|e| AppError(format!("{}: {e}", self.dir.display())))?;
        let mut ms = now_ms();
        // Never overwrite: a later name if two backups land in the same millisecond.
        let path = loop {
            let p = self.dir.join(format!("{ms}-{kind}.BIN"));
            if !p.exists() {
                break p;
            }
            ms += 1;
        };
        safe_fs::atomic_write(&path, current)
            .map_err(|e| AppError(format!("{}: {e}", path.display())))?;
        for (old, _, _) in self.list().into_iter().skip(KEEP) {
            let _ = std::fs::remove_file(self.dir.join(old));
        }
        Ok(true)
    }

    /// Write `bytes` as `SAVE.BIN` into each folder, backing up what was there. Every folder is
    /// re-validated as a real save folder first; nothing is written if any of them is not.
    pub fn write_save(&self, dirs: &[PathBuf], bytes: &[u8]) -> AppResult<Vec<Written>> {
        if dirs.is_empty() {
            return Err(AppError("this account has no save folder".into()));
        }
        let mut valid = Vec::new();
        for d in dirs {
            let v = steam_manager::validate_save_dir(d)
                .map_err(|e| AppError(format!("{}: {e}", d.display())))?;
            valid.push(v.dir);
        }
        let mut out = Vec::new();
        for dir in valid {
            let file = dir.join("SAVE.BIN");
            let current = match safe_fs::read_capped(&file, MAX_SAVE) {
                Ok(b) => Some(b),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
                Err(e) => return Err(AppError(format!("{}: {e}", file.display()))),
            };
            let backed_up = match &current {
                Some(c) if c.as_slice() != bytes => self.keep(c, kind_of(&dir))?,
                _ => false,
            };
            safe_fs::atomic_write(&file, bytes)
                .map_err(|e| AppError(format!("{}: {e}", file.display())))?;
            if safe_fs::read_capped(&file, MAX_SAVE).ok().as_deref() != Some(bytes) {
                return Err(AppError(format!(
                    "{} did not read back correctly",
                    file.display()
                )));
            }
            out.push(Written { dir, backed_up });
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dirs(tmp: &Path) -> Vec<PathBuf> {
        let remote = tmp.join("Steam/userdata/42/638230/remote");
        let local = tmp.join("pfx/AppData/Local/Annapurna Interactive/Journey/Steam");
        std::fs::create_dir_all(&remote).unwrap();
        std::fs::create_dir_all(&local).unwrap();
        vec![remote, local]
    }

    fn save(level: u8) -> Vec<u8> {
        let c = crate::config::SaveChoice {
            level,
            robe: 4,
            scarf: 10,
            symbol: 3,
        }
        .to_config()
        .unwrap();
        save_engine::generate(&c)
    }

    #[test]
    fn writes_backs_up_and_rotates() {
        let tmp = tempfile::TempDir::new().unwrap();
        let d = dirs(tmp.path());
        let b = Backups::new(&tmp.path().join("backups"), "steam-42").unwrap();
        // First write: nothing to back up.
        let w = b.write_save(&d, &save(1)).unwrap();
        assert!(w.iter().all(|x| !x.backed_up));
        assert_eq!(std::fs::read(d[0].join("SAVE.BIN")).unwrap(), save(1));
        // Same save again: no backup.
        assert!(
            b.write_save(&d, &save(1))
                .unwrap()
                .iter()
                .all(|x| !x.backed_up)
        );
        assert!(b.list().is_empty());
        // New save: the old one is kept once (both folders held the same bytes).
        let w = b.write_save(&d, &save(2)).unwrap();
        assert!(w[0].backed_up && !w[1].backed_up);
        let l = b.views();
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].kind, "steam");
        assert!(
            l[0].summary
                .as_deref()
                .unwrap()
                .starts_with("Broken Bridge · White robe, tier 2")
        );
        assert_eq!(b.read(&l[0].name).unwrap(), save(1));
        // Rotation keeps the newest KEEP.
        for i in 0..(KEEP + 5) {
            let mut bytes = save(3);
            bytes[0x19A0] = i as u8;
            b.write_save(&d, &bytes).unwrap();
        }
        assert_eq!(b.list().len(), KEEP);
    }

    #[test]
    fn refuses_bad_targets_and_names() {
        let tmp = tempfile::TempDir::new().unwrap();
        let b = Backups::new(tmp.path(), "custom-1").unwrap();
        assert!(Backups::new(tmp.path(), "../x").is_err());
        assert!(b.write_save(&[], b"x").is_err());
        let not_a_save_dir = tmp.path().join("somewhere");
        std::fs::create_dir_all(&not_a_save_dir).unwrap();
        assert!(
            b.write_save(std::slice::from_ref(&not_a_save_dir), &save(1))
                .is_err()
        );
        assert!(!not_a_save_dir.join("SAVE.BIN").exists());
        for bad in [
            "../SAVE.BIN",
            "1-steam.bin",
            "x-steam.BIN",
            "1-other.BIN",
            "1-steam.BIN/..",
        ] {
            assert!(b.read(bad).is_err(), "{bad}");
        }
    }
}
