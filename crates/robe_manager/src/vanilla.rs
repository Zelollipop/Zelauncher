//! Verified backup of the vanilla robe textures.
//!
//! Stored per game build in `<backup_root>/<build_id>/` (~80 MB):
//! - `wads/<wad>.Phyre.D3D11x64.gz` — the four vanilla wads, verbatim;
//! - `dds/<slot>.dds` — the 28 vanilla loose `.dds` files, verbatim;
//! - `manifest.json` — size + SHA-256 of all 60 original files (4 wads, 28 loose `.dds`,
//!   28 loose `.dds.D3D11x64`) and the per-slot layout.
//!
//! The loose `.dds.D3D11x64` files are byte-identical to the wad members in vanilla, so they are
//! rebuilt from the wads. (The loose `.dds` files are **not** derivable: in vanilla they hold
//! different pixels than the wads — apparently source art — so they are stored as they are.)
//! Every file is checked against the recorded SHA-256 when the backup is created and every time it
//! is loaded, so a restore can only ever write the exact original bytes.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::Error;
use crate::dds::DdsInfo;
use crate::slots::{SLOTS, Slot, Wad};
use crate::wad;

/// Backup format version.
pub const BACKUP_FORMAT: u32 = 1;
/// Largest game file read (vanilla max ≈ 8.4 MB for a wad, 11 MB loose).
pub(crate) const MAX_GAME_FILE: u64 = 128 * 1024 * 1024;

/// Size and hash of one file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileRecord {
    /// Length in bytes.
    pub size: u64,
    /// Lowercase hex SHA-256.
    pub sha256: String,
}

/// Byte layout of one slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlotLayout {
    /// PhyreEngine header length in front of the pixel data (wad member / `.D3D11x64`).
    pub wrapper_header_len: usize,
    /// DDS header length (128 or 148).
    pub dds_header_len: usize,
    /// Pixel data length.
    pub data_len: usize,
}

/// `manifest.json` of a backup.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    /// [`BACKUP_FORMAT`].
    pub format: u32,
    /// Steam build id of the game the backup was taken from.
    pub build_id: String,
    /// Unix seconds.
    pub created_unix: u64,
    /// Every original file, by path relative to the game directory.
    pub files: BTreeMap<String, FileRecord>,
    /// Layout per slot id.
    pub slots: BTreeMap<String, SlotLayout>,
}

/// Whether a backup may be taken from a game build with no known-vanilla hashes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrustPolicy {
    /// Only builds listed in [`known_vanilla`] (hash-verified).
    KnownBuildsOnly,
    /// Also unknown builds, after the internal consistency checks (trust on first use).
    AllowUnknownBuild,
}

/// Known vanilla hashes for a build id (embedded), if any.
pub fn known_vanilla(build_id: &str) -> Option<BTreeMap<String, FileRecord>> {
    let json = match build_id {
        "5289039" => include_str!("../known_vanilla/5289039.json"),
        _ => return None,
    };
    Some(serde_json::from_str(json).expect("embedded manifest is valid"))
}

/// One texture as the game uses it, read straight from the game folder (read-only), but only if
/// both its loose `.dds` and its `.D3D11x64` match `known` (the original files of that build): the
/// vanilla DDS header with the pixels of the `.D3D11x64` (byte-identical to the wad member). For
/// previews before a backup exists; `None` when anything differs or is missing.
pub fn texture_from_game(
    game_dir: &Path,
    slot: &Slot,
    known: &BTreeMap<String, FileRecord>,
) -> Option<Vec<u8>> {
    let read = |rel: String| -> Option<Vec<u8>> {
        let rec = known.get(&rel)?;
        let p = safe_fs::contained_path(game_dir, Path::new(&rel)).ok()?;
        let bytes = safe_fs::read_capped(&p, MAX_GAME_FILE).ok()?;
        (bytes.len() as u64 == rec.size && safe_fs::sha256_hex(&bytes) == rec.sha256)
            .then_some(bytes)
    };
    let dds = read(slot.dds_rel())?;
    let wrapped = read(slot.wrapped_rel())?;
    let info = DdsInfo::parse(&dds).ok()?;
    let start = wrapped.len().checked_sub(info.data_len)?;
    Some([&dds[..info.header_len], &wrapped[start..]].concat())
}

/// [`texture_from_game`] for a build with embedded known-vanilla hashes.
pub fn known_texture_from_game(game_dir: &Path, build_id: &str, slot: &Slot) -> Option<Vec<u8>> {
    texture_from_game(game_dir, slot, &known_vanilla(build_id)?)
}

/// A build id usable as a directory name.
pub fn valid_build_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 32
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-' || b == b'_')
        && id != "."
        && id != ".."
}

/// The vanilla files fully loaded and verified in memory.
#[derive(Debug, Clone)]
pub struct VanillaData {
    /// Manifest.
    pub manifest: Manifest,
    /// Vanilla wad bytes (`.gz`) and parsed form.
    pub wads: BTreeMap<Wad, (Vec<u8>, wad::Wad)>,
    /// Vanilla loose `.dds` file per slot id.
    pub dds_files: BTreeMap<&'static str, Vec<u8>>,
}

impl VanillaData {
    /// Vanilla wrapped texture (`.D3D11x64` / wad member) of a slot.
    pub fn wrapped(&self, slot: &Slot) -> &[u8] {
        self.wads[&slot.wad]
            .1
            .data(&slot.member())
            .expect("verified at load")
    }

    /// Pixel data the game uses (from the wad).
    pub fn pixels(&self, slot: &Slot) -> &[u8] {
        &self.wrapped(slot)[self.layout(slot).wrapper_header_len..]
    }

    /// Vanilla loose `.dds` file.
    pub fn dds_file(&self, slot: &Slot) -> &[u8] {
        &self.dds_files[slot.id]
    }

    /// Vanilla DDS header bytes of a slot.
    pub fn dds_header(&self, slot: &Slot) -> &[u8] {
        &self.dds_file(slot)[..self.layout(slot).dds_header_len]
    }

    /// Parsed vanilla DDS info of a slot.
    pub fn dds_info(&self, slot: &Slot) -> DdsInfo {
        DdsInfo::parse(self.dds_file(slot)).expect("verified at load")
    }

    /// Layout of a slot.
    pub fn layout(&self, slot: &Slot) -> SlotLayout {
        self.manifest.slots[slot.id]
    }
}

/// Read and cross-check the 60 managed files of a game directory.
fn analyze(game_dir: &Path, build_id: &str) -> Result<VanillaData, Error> {
    let read = |rel: &str| -> Result<Vec<u8>, Error> {
        let p = safe_fs::contained_path(game_dir, Path::new(rel))
            .map_err(|e| Error::Path(e.to_string()))?;
        safe_fs::read_capped(&p, MAX_GAME_FILE).map_err(|e| Error::io(&p, e))
    };
    let mut files = BTreeMap::new();
    let mut record = |rel: String, bytes: &[u8]| {
        files.insert(
            rel,
            FileRecord {
                size: bytes.len() as u64,
                sha256: safe_fs::sha256_hex(bytes),
            },
        );
    };

    let mut wads = BTreeMap::new();
    for w in Wad::ALL {
        let gz = read(&w.rel_path())?;
        record(w.rel_path(), &gz);
        let parsed = wad::Wad::from_gz(&gz)
            .map_err(|e| Error::NotVanilla(format!("{}: {e}", w.file_name())))?;
        wads.insert(w, (gz, parsed));
    }

    let mut slots = BTreeMap::new();
    let mut dds_files = BTreeMap::new();
    for s in &SLOTS {
        let member = wads[&s.wad].1.data(&s.member()).ok_or_else(|| {
            Error::NotVanilla(format!("{} is missing {}", s.wad.file_name(), s.member()))
        })?;
        let wrapped = read(&s.wrapped_rel())?;
        if wrapped != member {
            return Err(Error::NotVanilla(format!(
                "{} differs from its copy in {}",
                s.wrapped_rel(),
                s.wad.file_name()
            )));
        }
        let dds = read(&s.dds_rel())?;
        let info =
            DdsInfo::parse(&dds).map_err(|e| Error::NotVanilla(format!("{}: {e}", s.dds_rel())))?;
        if member.len() <= info.data_len {
            return Err(Error::NotVanilla(format!(
                "{} is smaller than {}",
                s.member(),
                s.dds_rel()
            )));
        }
        slots.insert(
            s.id.to_owned(),
            SlotLayout {
                wrapper_header_len: member.len() - info.data_len,
                dds_header_len: info.header_len,
                data_len: info.data_len,
            },
        );
        record(s.wrapped_rel(), &wrapped);
        record(s.dds_rel(), &dds);
        dds_files.insert(s.id, dds);
    }
    let created_unix = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    Ok(VanillaData {
        manifest: Manifest {
            format: BACKUP_FORMAT,
            build_id: build_id.to_owned(),
            created_unix,
            files,
            slots,
        },
        wads,
        dds_files,
    })
}

/// Read-only: hash and cross-check the managed files of a game folder (developer tooling, and the
/// source of the embedded known-vanilla manifests).
pub fn manifest_of(game_dir: &Path, build_id: &str) -> Result<Manifest, Error> {
    analyze(game_dir, build_id).map(|d| d.manifest)
}

/// Read-only: read the managed files of a game folder and check they are the originals, as a backup
/// requires: consistent with each other and, for a known build, equal to its known hashes.
/// [`Error::ForeignRobe`] when they are not (almost always another robe mod installed by hand).
pub fn check_game(
    game_dir: &Path,
    build_id: &str,
    policy: TrustPolicy,
) -> Result<VanillaData, Error> {
    let data = analyze(game_dir, build_id).map_err(|e| match e {
        Error::NotVanilla(m) => Error::ForeignRobe(m),
        e => e,
    })?;
    match known_vanilla(build_id) {
        Some(known) => {
            let bad = differing(&data.manifest.files, &known);
            if !bad.is_empty() || known.len() != data.manifest.files.len() {
                return Err(Error::ForeignRobe(format!(
                    "{} file(s) differ from the original game, e.g. {}",
                    bad.len(),
                    bad.first().map_or("?", |s| s.as_str())
                )));
            }
        }
        None if policy == TrustPolicy::KnownBuildsOnly => {
            return Err(Error::UnknownBuild(build_id.to_owned()));
        }
        None => {}
    }
    Ok(data)
}

/// Paths in `files` whose record is not the one in `known`.
pub(crate) fn differing<'a>(
    files: &'a BTreeMap<String, FileRecord>,
    known: &BTreeMap<String, FileRecord>,
) -> Vec<&'a String> {
    files
        .iter()
        .filter(|(k, v)| known.get(*k) != Some(*v))
        .map(|(k, _)| k)
        .collect()
}

/// Files our last apply modified that are still in place (so the game is not vanilla).
fn ours_in_place(data: &VanillaData, state: Option<&crate::apply::State>) -> Vec<String> {
    let Some(state) = state else {
        return Vec::new();
    };
    data.manifest
        .files
        .iter()
        .filter(|(rel, rec)| {
            state.modified.contains(*rel) && state.files.get(*rel) == Some(&rec.sha256)
        })
        .map(|(rel, _)| rel.clone())
        .collect()
}

/// A backup on disk.
#[derive(Debug, Clone)]
pub struct VanillaBackup {
    /// Backup directory (`<root>/<build_id>`).
    pub dir: PathBuf,
    /// Its manifest.
    pub manifest: Manifest,
}

impl VanillaBackup {
    /// Take the backup. Refuses if one already exists for this build, if the files are not
    /// internally consistent, if they do not match known vanilla hashes for a known build, if an
    /// unknown build is not allowed by `policy`, or if the apply state shows our robe in place.
    pub fn create(
        game_dir: &Path,
        backup_root: &Path,
        build_id: &str,
        policy: TrustPolicy,
        state: Option<&crate::apply::State>,
    ) -> Result<VanillaBackup, Error> {
        if !valid_build_id(build_id) {
            return Err(Error::Path(format!("invalid build id {build_id:?}")));
        }
        let final_dir = backup_root.join(build_id);
        if final_dir.exists() {
            return Err(Error::BackupExists(final_dir));
        }
        let data = check_game(game_dir, build_id, policy)?;
        let ours = ours_in_place(&data, state);
        if !ours.is_empty() {
            return Err(Error::NotVanilla(format!(
                "a robe applied by Zelauncher is still installed ({} files); restore the original robe first",
                ours.len()
            )));
        }

        fs::create_dir_all(backup_root).map_err(|e| Error::io(backup_root, e))?;
        let tmp = backup_root.join(format!(".incoming-{build_id}-{}", std::process::id()));
        if tmp.exists() {
            fs::remove_dir_all(&tmp).map_err(|e| Error::io(&tmp, e))?;
        }
        let result = (|| {
            for sub in ["wads", "dds"] {
                fs::create_dir_all(tmp.join(sub)).map_err(|e| Error::io(&tmp, e))?;
            }
            for (w, (gz, _)) in &data.wads {
                let p = tmp.join("wads").join(w.file_name());
                safe_fs::atomic_write(&p, gz).map_err(|e| Error::io(&p, e))?;
            }
            for (id, dds) in &data.dds_files {
                let p = tmp.join("dds").join(format!("{id}.dds"));
                safe_fs::atomic_write(&p, dds).map_err(|e| Error::io(&p, e))?;
            }
            let json = serde_json::to_vec_pretty(&data.manifest).expect("serializable");
            let p = tmp.join("manifest.json");
            safe_fs::atomic_write(&p, &json).map_err(|e| Error::io(&p, e))?;
            // Prove the stored copy is complete and reproduces every original file.
            VanillaBackup::open_dir(&tmp)?.load()?;
            fs::rename(&tmp, &final_dir).map_err(|e| Error::io(&final_dir, e))
        })();
        if result.is_err() {
            let _ = fs::remove_dir_all(&tmp);
        }
        result?;
        VanillaBackup::open_dir(&final_dir)
    }

    /// Open the backup for `build_id` under `backup_root`.
    pub fn open(backup_root: &Path, build_id: &str) -> Result<VanillaBackup, Error> {
        if !valid_build_id(build_id) {
            return Err(Error::Path(format!("invalid build id {build_id:?}")));
        }
        Self::open_dir(&backup_root.join(build_id))
    }

    fn open_dir(dir: &Path) -> Result<VanillaBackup, Error> {
        let p = dir.join("manifest.json");
        let bytes = safe_fs::read_capped(&p, 1 << 20).map_err(|e| Error::io(&p, e))?;
        let manifest: Manifest = serde_json::from_slice(&bytes)
            .map_err(|e| Error::BackupCorrupt(format!("manifest: {e}")))?;
        if manifest.format != BACKUP_FORMAT {
            return Err(Error::BackupCorrupt(format!(
                "unsupported backup format {}",
                manifest.format
            )));
        }
        Ok(VanillaBackup {
            dir: dir.to_path_buf(),
            manifest,
        })
    }

    /// One texture as the game uses it: the vanilla DDS header with the pixels from its wad (not
    /// the loose `.dds`, whose pixels differ). Reads only that wad and that header, each checked
    /// against the manifest, so it is much lighter than [`VanillaBackup::load`].
    pub fn game_texture(&self, slot: &Slot) -> Result<Vec<u8>, Error> {
        Ok(self.game_textures(&[slot])?.remove(0))
    }

    /// [`VanillaBackup::game_texture`] for several slots, reading each wad once.
    pub fn game_textures(&self, slots: &[&Slot]) -> Result<Vec<Vec<u8>>, Error> {
        let m = &self.manifest;
        let check = |rel: &str, bytes: &[u8]| -> Result<(), Error> {
            match m.files.get(rel) {
                Some(rec)
                    if rec.size == bytes.len() as u64
                        && rec.sha256 == safe_fs::sha256_hex(bytes) =>
                {
                    Ok(())
                }
                _ => Err(Error::BackupCorrupt(format!(
                    "{rel} does not match its recorded hash"
                ))),
            }
        };
        let mut wads: BTreeMap<Wad, wad::Wad> = BTreeMap::new();
        let mut out = Vec::with_capacity(slots.len());
        for slot in slots {
            let layout = m
                .slots
                .get(slot.id)
                .ok_or_else(|| Error::BackupCorrupt(format!("manifest lacks slot {}", slot.id)))?;
            let w = match wads.entry(slot.wad) {
                std::collections::btree_map::Entry::Occupied(e) => e.into_mut(),
                std::collections::btree_map::Entry::Vacant(e) => {
                    let p = self.dir.join("wads").join(slot.wad.file_name());
                    let gz =
                        safe_fs::read_capped(&p, MAX_GAME_FILE).map_err(|e| Error::io(&p, e))?;
                    check(&slot.wad.rel_path(), &gz)?;
                    e.insert(
                        wad::Wad::from_gz(&gz).map_err(|e| Error::BackupCorrupt(e.to_string()))?,
                    )
                }
            };
            let wrapped = w
                .data(&slot.member())
                .ok_or_else(|| Error::BackupCorrupt(format!("missing {}", slot.member())))?;
            let p = self.dir.join("dds").join(format!("{}.dds", slot.id));
            let dds = safe_fs::read_capped(&p, MAX_GAME_FILE).map_err(|e| Error::io(&p, e))?;
            check(&slot.dds_rel(), &dds)?;
            if wrapped.len() != layout.wrapper_header_len + layout.data_len
                || dds.len() < layout.dds_header_len
            {
                return Err(Error::BackupCorrupt(format!(
                    "layout mismatch for {}",
                    slot.id
                )));
            }
            out.push(
                [
                    &dds[..layout.dds_header_len],
                    &wrapped[layout.wrapper_header_len..],
                ]
                .concat(),
            );
        }
        Ok(out)
    }

    /// Load into memory and verify **every** original file can be reproduced exactly.
    pub fn load(&self) -> Result<VanillaData, Error> {
        let m = &self.manifest;
        let check = |rel: &str, bytes: &[u8]| -> Result<(), Error> {
            let rec = m
                .files
                .get(rel)
                .ok_or_else(|| Error::BackupCorrupt(format!("manifest lacks {rel}")))?;
            if rec.size != bytes.len() as u64 || rec.sha256 != safe_fs::sha256_hex(bytes) {
                return Err(Error::BackupCorrupt(format!(
                    "{rel} does not match its recorded hash"
                )));
            }
            Ok(())
        };
        if m.files.len() != Wad::ALL.len() + 2 * SLOTS.len() {
            return Err(Error::BackupCorrupt(
                "manifest has the wrong number of files".into(),
            ));
        }
        let mut wads = BTreeMap::new();
        for w in Wad::ALL {
            let p = self.dir.join("wads").join(w.file_name());
            let gz = safe_fs::read_capped(&p, MAX_GAME_FILE).map_err(|e| Error::io(&p, e))?;
            check(&w.rel_path(), &gz)?;
            let parsed = wad::Wad::from_gz(&gz).map_err(|e| Error::BackupCorrupt(e.to_string()))?;
            wads.insert(w, (gz, parsed));
        }
        let mut dds_files = BTreeMap::new();
        for s in &SLOTS {
            let p = self.dir.join("dds").join(format!("{}.dds", s.id));
            let dds = safe_fs::read_capped(&p, MAX_GAME_FILE).map_err(|e| Error::io(&p, e))?;
            check(&s.dds_rel(), &dds)?;
            dds_files.insert(s.id, dds);
        }
        let data = VanillaData {
            manifest: m.clone(),
            wads,
            dds_files,
        };
        for s in &SLOTS {
            let layout = m
                .slots
                .get(s.id)
                .ok_or_else(|| Error::BackupCorrupt(format!("manifest lacks slot {}", s.id)))?;
            let wrapped = data.wads[&s.wad]
                .1
                .data(&s.member())
                .ok_or_else(|| Error::BackupCorrupt(format!("missing {}", s.member())))?;
            let info = DdsInfo::parse(&data.dds_files[s.id])
                .map_err(|e| Error::BackupCorrupt(e.to_string()))?;
            if info.header_len != layout.dds_header_len
                || info.data_len != layout.data_len
                || wrapped.len() != layout.wrapper_header_len + layout.data_len
            {
                return Err(Error::BackupCorrupt(format!(
                    "layout mismatch for {}",
                    s.id
                )));
            }
            check(&s.wrapped_rel(), wrapped)?;
        }
        Ok(data)
    }
}
