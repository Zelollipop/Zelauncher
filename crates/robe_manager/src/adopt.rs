//! Keeping a robe mod that was installed by hand before Zelauncher.
//!
//! A vanilla backup can only be taken from the game's original files, and a robe mod installed by
//! hand has overwritten them. To keep that robe:
//! 1. [`capture`] copies the installed robe files out of the game (read-only on the game) into
//!    `<root>/<build>/`, laid out like a mod folder (`Data/Wads/*.gz`, `Data/Textures/Bin/*.dds`),
//!    with the size and SHA-256 of each file in `capture.json`;
//! 2. the user restores the original files with Steam's *Verify integrity of game files*;
//! 3. the backup is taken as usual, and [`Captured::inspect`] reads the copy back with the
//!    mod-folder import ([`crate::robe::inspect_mod_folder`]), so it becomes an ordinary robe.
//!
//! A capture is never overwritten: it stays until it is turned into a robe or discarded.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::Error;
use crate::robe::{Inspection, inspect_mod_folder};
use crate::slots::{SLOTS, Wad};
use crate::vanilla::{FileRecord, MAX_GAME_FILE, VanillaData, known_vanilla, valid_build_id};

/// `capture.json` format version.
pub const CAPTURE_FORMAT: u32 = 1;
const MANIFEST: &str = "capture.json";

/// `capture.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaptureManifest {
    /// [`CAPTURE_FORMAT`].
    pub format: u32,
    /// Steam build id of the game the files were copied from.
    pub build_id: String,
    /// Unix seconds.
    pub created_unix: u64,
    /// Every copied file, by path relative to the game directory (and to the capture).
    pub files: BTreeMap<String, FileRecord>,
}

/// A capture on disk.
#[derive(Debug, Clone)]
pub struct Captured {
    /// Capture directory (`<root>/<build_id>`).
    pub dir: PathBuf,
    /// Its manifest.
    pub manifest: CaptureManifest,
}

/// The game files a robe mod replaces: the four wads and the 28 loose `.dds`. (Mods never ship
/// the loose `.dds.D3D11x64` copies; the game reads the wads.)
fn robe_files() -> Vec<String> {
    Wad::ALL
        .iter()
        .map(|w| w.rel_path())
        .chain(SLOTS.iter().map(|s| s.dds_rel()))
        .collect()
}

/// Copy the installed robe files out of the game (read-only on the game). For a build with known
/// original hashes only the files that differ are copied; otherwise all of them. Refuses if a
/// capture for this build already exists, or if there is nothing but original files to keep.
pub fn capture(game_dir: &Path, root: &Path, build_id: &str) -> Result<Captured, Error> {
    if !valid_build_id(build_id) {
        return Err(Error::Path(format!("invalid build id {build_id:?}")));
    }
    let final_dir = root.join(build_id);
    if final_dir.exists() {
        return Err(Error::CaptureExists(final_dir));
    }
    let known = known_vanilla(build_id);
    let mut kept: Vec<(String, Vec<u8>, FileRecord)> = Vec::new();
    for rel in robe_files() {
        let p = safe_fs::contained_path(game_dir, Path::new(&rel))
            .map_err(|e| Error::Path(e.to_string()))?;
        let bytes = safe_fs::read_capped(&p, MAX_GAME_FILE).map_err(|e| Error::io(&p, e))?;
        let rec = FileRecord {
            size: bytes.len() as u64,
            sha256: safe_fs::sha256_hex(&bytes),
        };
        if known.as_ref().and_then(|k| k.get(&rel)) == Some(&rec) {
            continue;
        }
        kept.push((rel, bytes, rec));
    }
    if kept.is_empty() {
        return Err(Error::InvalidRobe(
            "the game's robe files are the original ones: there is no other robe to keep".into(),
        ));
    }

    fs::create_dir_all(root).map_err(|e| Error::io(root, e))?;
    let tmp = root.join(format!(".incoming-{build_id}-{}", std::process::id()));
    if tmp.exists() {
        fs::remove_dir_all(&tmp).map_err(|e| Error::io(&tmp, e))?;
    }
    let manifest = CaptureManifest {
        format: CAPTURE_FORMAT,
        build_id: build_id.to_owned(),
        created_unix: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs()),
        files: kept
            .iter()
            .map(|(rel, _, rec)| (rel.clone(), rec.clone()))
            .collect(),
    };
    let result = (|| {
        fs::create_dir_all(&tmp).map_err(|e| Error::io(&tmp, e))?;
        for (rel, bytes, _) in &kept {
            let p = safe_fs::contained_path(&tmp, Path::new(rel))
                .map_err(|e| Error::Path(e.to_string()))?;
            if let Some(parent) = p.parent() {
                fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
            }
            safe_fs::atomic_write(&p, bytes).map_err(|e| Error::io(&p, e))?;
        }
        let json = serde_json::to_vec_pretty(&manifest).expect("serializable");
        let p = tmp.join(MANIFEST);
        safe_fs::atomic_write(&p, &json).map_err(|e| Error::io(&p, e))?;
        // Prove the copy reads back exactly before it replaces nothing.
        open_dir(&tmp)?.verify()?;
        fs::rename(&tmp, &final_dir).map_err(|e| Error::io(&final_dir, e))
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(&tmp);
    }
    result?;
    open_dir(&final_dir)
}

/// The capture waiting for `build_id`, if any (`Err` if it exists but cannot be read).
pub fn pending(root: &Path, build_id: &str) -> Option<Result<Captured, Error>> {
    if !valid_build_id(build_id) || !root.join(build_id).join(MANIFEST).exists() {
        return None;
    }
    Some(open_dir(&root.join(build_id)))
}

fn open_dir(dir: &Path) -> Result<Captured, Error> {
    let p = dir.join(MANIFEST);
    let bytes = safe_fs::read_capped(&p, 1 << 20).map_err(|e| Error::io(&p, e))?;
    let manifest: CaptureManifest = serde_json::from_slice(&bytes)
        .map_err(|e| Error::InvalidRobe(format!("the saved robe is damaged: {e}")))?;
    if manifest.format != CAPTURE_FORMAT {
        return Err(Error::InvalidRobe(format!(
            "the saved robe has an unsupported format {}",
            manifest.format
        )));
    }
    let allowed = robe_files();
    if let Some(bad) = manifest.files.keys().find(|k| !allowed.contains(k)) {
        return Err(Error::InvalidRobe(format!(
            "the saved robe lists an unexpected file {bad}"
        )));
    }
    Ok(Captured {
        dir: dir.to_path_buf(),
        manifest,
    })
}

impl Captured {
    /// Check every copied file against its recorded hash.
    pub fn verify(&self) -> Result<(), Error> {
        for (rel, rec) in &self.manifest.files {
            let p = safe_fs::contained_path(&self.dir, Path::new(rel))
                .map_err(|e| Error::Path(e.to_string()))?;
            let bytes = safe_fs::read_capped(&p, MAX_GAME_FILE).map_err(|e| Error::io(&p, e))?;
            if bytes.len() as u64 != rec.size || safe_fs::sha256_hex(&bytes) != rec.sha256 {
                return Err(Error::InvalidRobe(format!(
                    "the saved robe is damaged: {rel} does not match its recorded hash"
                )));
            }
        }
        Ok(())
    }

    /// Verify the copy, then read it like a mod folder against the original textures.
    pub fn inspect(&self, vanilla: &VanillaData) -> Result<Inspection, Error> {
        self.verify()?;
        Ok(inspect_mod_folder(vanilla, &self.dir))
    }

    /// Delete the capture.
    pub fn discard(self) -> Result<(), Error> {
        fs::remove_dir_all(&self.dir).map_err(|e| Error::io(&self.dir, e))
    }
}
