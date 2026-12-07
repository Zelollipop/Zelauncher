//! Installing a robe into the game folder, or restoring the original robe.
//!
//! Safety rules enforced here:
//! - nothing is written without a loaded [`VanillaData`], i.e. a backup verified to reproduce every
//!   original file exactly, taken from the same game build;
//! - every target path is a fixed relative path from the slot table, checked with
//!   [`safe_fs::contained_path`] to stay inside the game folder;
//! - every write is atomic and re-verified by hash afterwards;
//! - files already holding the wanted bytes are not rewritten;
//! - if the game files were changed by something else since our last write, nothing is written
//!   unless the caller explicitly forces it.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::Error;
use crate::robe::Robe;
use crate::slots::{SLOTS, Wad};
use crate::vanilla::VanillaData;

/// What to install.
#[derive(Debug, Clone, Copy)]
pub enum Selection<'a> {
    /// The original robe.
    Original,
    /// A robe package.
    Robe(&'a Robe),
}

impl Selection<'_> {
    /// Stable key of the selection's content.
    pub fn key(&self) -> String {
        match self {
            Selection::Original => "original".into(),
            Selection::Robe(r) => format!("robe:{}", r.content_key()),
        }
    }
}

/// Record of the last successful apply (`robe_state.json` in the launcher data folder).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    /// [`Selection::key`].
    pub key: String,
    /// Robe id, if a robe.
    pub robe_id: Option<String>,
    /// Game build the files belong to.
    pub build_id: String,
    /// SHA-256 of all managed files after the apply.
    pub files: BTreeMap<String, String>,
    /// Files that differ from vanilla.
    pub modified: BTreeSet<String>,
}

impl State {
    /// Read a state file; `None` if absent or unreadable.
    pub fn read(path: &Path) -> Option<State> {
        let bytes = safe_fs::read_capped(path, 1 << 20).ok()?;
        serde_json::from_slice(&bytes).ok()
    }
}

/// Outcome of [`apply`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    /// Files written (relative paths).
    pub written: Vec<String>,
    /// Files that already had the right content.
    pub unchanged: Vec<String>,
}

/// What is currently installed, judged from file hashes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Installed {
    /// All managed files are vanilla.
    Original,
    /// Exactly what our last apply wrote (robe id, if any).
    LastApplied(Option<String>),
    /// Something else changed these files (e.g. a manual mod or a game update).
    Unknown(Vec<String>),
}

fn current_hashes(
    game_dir: &Path,
    rels: impl Iterator<Item = String>,
) -> Result<BTreeMap<String, Option<String>>, Error> {
    rels.map(|rel| {
        let p = safe_fs::contained_path(game_dir, Path::new(&rel))
            .map_err(|e| Error::Path(e.to_string()))?;
        let h = if p.is_file() {
            Some(safe_fs::sha256_file(&p).map_err(|e| Error::io(&p, e))?)
        } else {
            None
        };
        Ok((rel, h))
    })
    .collect()
}

/// Inspect the game folder against the vanilla manifest and the last state.
pub fn installed(
    game_dir: &Path,
    vanilla: &VanillaData,
    state: Option<&State>,
) -> Result<Installed, Error> {
    let cur = current_hashes(game_dir, vanilla.manifest.files.keys().cloned())?;
    let is_vanilla = vanilla
        .manifest
        .files
        .iter()
        .all(|(rel, rec)| cur[rel].as_deref() == Some(rec.sha256.as_str()));
    if is_vanilla {
        return Ok(Installed::Original);
    }
    if let Some(s) = state
        && s.build_id == vanilla.manifest.build_id
        && s.files
            .iter()
            .all(|(rel, h)| cur.get(rel).and_then(Option::as_deref) == Some(h.as_str()))
    {
        return Ok(Installed::LastApplied(s.robe_id.clone()));
    }
    let foreign = vanilla
        .manifest
        .files
        .iter()
        .filter(|(rel, rec)| {
            let now = cur[*rel].as_deref();
            now != Some(rec.sha256.as_str())
                && state.and_then(|s| s.files.get(*rel)).map(String::as_str) != now
        })
        .map(|(rel, _)| rel.clone())
        .collect();
    Ok(Installed::Unknown(foreign))
}

/// Build the full content of all 60 managed files for a selection.
pub fn build(
    vanilla: &VanillaData,
    selection: Selection<'_>,
) -> Result<BTreeMap<String, Vec<u8>>, Error> {
    let pixels = match selection {
        Selection::Original => BTreeMap::new(),
        Selection::Robe(r) => r.pixels(vanilla)?,
    };
    let mut out = BTreeMap::new();
    for w in Wad::ALL {
        let (gz, parsed) = &vanilla.wads[&w];
        let touched: Vec<_> = SLOTS
            .iter()
            .filter(|s| s.wad == w && pixels.contains_key(s.id))
            .collect();
        let bytes = if touched.is_empty() {
            gz.clone()
        } else {
            let mut tar = parsed.clone();
            for s in touched {
                let hdr = vanilla.layout(s).wrapper_header_len;
                let member = [&vanilla.wrapped(s)[..hdr], pixels[s.id].as_slice()].concat();
                tar.replace(&s.member(), &member)
                    .map_err(|e| Error::InvalidRobe(e.to_string()))?;
            }
            tar.to_gz()
        };
        out.insert(w.rel_path(), bytes);
    }
    for s in &SLOTS {
        let (wrapped, dds) = match pixels.get(s.id) {
            None => (vanilla.wrapped(s).to_vec(), vanilla.dds_file(s).to_vec()),
            Some(px) => {
                let hdr = vanilla.layout(s).wrapper_header_len;
                (
                    [&vanilla.wrapped(s)[..hdr], px.as_slice()].concat(),
                    [vanilla.dds_header(s), px.as_slice()].concat(),
                )
            }
        };
        out.insert(s.wrapped_rel(), wrapped);
        out.insert(s.dds_rel(), dds);
    }
    if matches!(selection, Selection::Original) {
        for (rel, bytes) in &out {
            if safe_fs::sha256_hex(bytes) != vanilla.manifest.files[rel].sha256 {
                return Err(Error::BackupCorrupt(format!(
                    "restoring {rel} would not reproduce the original"
                )));
            }
        }
    }
    Ok(out)
}

/// Install `selection` into `game_dir`.
///
/// `game_build_id` is the build currently installed (from the Steam app manifest); it must match
/// the backup. With `force == false`, refuses when files were changed by something other than
/// Zelauncher since the last apply. Writes `state_path` on success.
pub fn apply(
    game_dir: &Path,
    game_build_id: &str,
    vanilla: &VanillaData,
    selection: Selection<'_>,
    state_path: &Path,
    force: bool,
) -> Result<Report, Error> {
    if game_build_id != vanilla.manifest.build_id {
        return Err(Error::BuildMismatch {
            backup: vanilla.manifest.build_id.clone(),
            game: game_build_id.to_owned(),
        });
    }
    let state = State::read(state_path);
    let key = selection.key();
    let rels: Vec<String> = vanilla.manifest.files.keys().cloned().collect();

    // Fast path: our last apply of the same content is still intact.
    if let Some(s) = &state
        && s.key == key
        && s.build_id == game_build_id
    {
        let cur = current_hashes(game_dir, rels.iter().cloned())?;
        if s.files
            .iter()
            .all(|(rel, h)| cur.get(rel).and_then(Option::as_deref) == Some(h.as_str()))
        {
            return Ok(Report {
                written: Vec::new(),
                unchanged: rels,
            });
        }
    }
    if !force && let Installed::Unknown(files) = installed(game_dir, vanilla, state.as_ref())? {
        return Err(Error::GameFilesChanged(files));
    }

    let targets = build(vanilla, selection)?;
    let mut report = Report::default();
    let mut hashes = BTreeMap::new();
    let mut modified = BTreeSet::new();
    for (rel, bytes) in &targets {
        let want = safe_fs::sha256_hex(bytes);
        let path = safe_fs::contained_path(game_dir, Path::new(rel))
            .map_err(|e| Error::Path(e.to_string()))?;
        let have = if path.is_file() {
            Some(safe_fs::sha256_file(&path).map_err(|e| Error::io(&path, e))?)
        } else {
            None
        };
        if have.as_deref() == Some(want.as_str()) {
            report.unchanged.push(rel.clone());
        } else {
            safe_fs::atomic_write(&path, bytes).map_err(|e| Error::io(&path, e))?;
            let after = safe_fs::sha256_file(&path).map_err(|e| Error::io(&path, e))?;
            if after != want {
                return Err(Error::VerifyFailed(rel.clone()));
            }
            report.written.push(rel.clone());
        }
        if want != vanilla.manifest.files[rel].sha256 {
            modified.insert(rel.clone());
        }
        hashes.insert(rel.clone(), want);
    }
    let new_state = State {
        key,
        robe_id: match selection {
            Selection::Original => None,
            Selection::Robe(r) => Some(r.id().to_owned()),
        },
        build_id: game_build_id.to_owned(),
        files: hashes,
        modified,
    };
    if let Some(parent) = state_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
    }
    safe_fs::atomic_write(
        state_path,
        &serde_json::to_vec_pretty(&new_state).expect("serializable"),
    )
    .map_err(|e| Error::io(state_path, e))?;
    Ok(report)
}
