//! Bundled robes: shipped compressed in the app's resource folder, unpacked into a cache in the data
//! folder on first use.
//!
//! Resource layout (read-only):
//! ```text
//! <resources>/<id>/robe.json
//! <resources>/<id>/textures/<slot id>.dds.lzma     (.lzma = LZMA "alone" format)
//! ```
//! The cache holds ordinary packages (`<cache>/<id>/robe.json`, `textures/<slot id>.dds`). Every
//! unpacked texture is checked against the SHA-256 in `robe.json` before the package is moved into
//! place; a cache entry that no longer matches its resource is rebuilt.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::Error;
use crate::robe::{MAX_INPUT_FILE, Robe, RobeManifest, valid_id};
use crate::slots::slot;

/// Extension of a packed texture.
pub const PACKED_EXT: &str = "dds.lzma";
/// Memory the decoder may use (KiB). Packages are written with a 64 MiB dictionary at most.
const MEM_LIMIT_KB: u32 = 96 * 1024;

/// Path of a packed texture inside a resource package.
pub fn packed_texture(dir: &Path, slot_id: &str) -> PathBuf {
    dir.join("textures").join(format!("{slot_id}.{PACKED_EXT}"))
}

/// Decompress one `.lzma` stream (at most [`MAX_INPUT_FILE`] bytes of output).
pub fn unpack(packed: &[u8]) -> Result<Vec<u8>, String> {
    let r = lzma_rust2::LzmaReader::new_mem_limit(packed, MEM_LIMIT_KB, None)
        .map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    r.take(MAX_INPUT_FILE + 1)
        .read_to_end(&mut out)
        .map_err(|e| e.to_string())?;
    if out.len() as u64 > MAX_INPUT_FILE {
        return Err("texture too large".into());
    }
    Ok(out)
}

fn read_manifest(dir: &Path) -> Result<(Vec<u8>, RobeManifest), Error> {
    let p = dir.join("robe.json");
    let bytes = safe_fs::read_capped(&p, 1 << 20).map_err(|e| Error::io(&p, e))?;
    let m: RobeManifest = serde_json::from_slice(&bytes)
        .map_err(|e| Error::InvalidRobe(format!("{}: {e}", p.display())))?;
    let folder = dir.file_name().and_then(|n| n.to_str()).unwrap_or("");
    if !valid_id(&m.id) || m.id != folder {
        return Err(Error::InvalidRobe(format!(
            "bundled robe id {:?} must match its folder {folder:?}",
            m.id
        )));
    }
    Ok((bytes, m))
}

fn subdirs(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.path())
                .filter(|p| {
                    p.is_dir()
                        && p.file_name()
                            .and_then(|n| n.to_str())
                            .is_some_and(|n| !n.starts_with('.'))
                })
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

/// Unpack one resource package into `cache/<id>` (staged, verified, then renamed).
fn install_one(
    res: &Path,
    cache: &Path,
    sha256_file: &dyn Fn(&Path) -> std::io::Result<String>,
) -> Result<bool, Error> {
    let (json, m) = read_manifest(res)?;
    let target = cache.join(&m.id);
    let current = fs::read(target.join("robe.json")).ok();
    if current.as_deref() == Some(json.as_slice())
        && Robe::load_with(&target, true, sha256_file).is_ok()
    {
        return Ok(false);
    }
    let tmp = cache.join(format!(".incoming-{}-{}", m.id, std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    let result = (|| {
        fs::create_dir_all(tmp.join("textures")).map_err(|e| Error::io(&tmp, e))?;
        for (id, rec) in &m.textures {
            let s = slot(id)
                .ok_or_else(|| Error::InvalidRobe(format!("unknown texture slot {id:?}")))?;
            let src = packed_texture(res, s.id);
            let packed =
                safe_fs::read_capped(&src, MAX_INPUT_FILE).map_err(|e| Error::io(&src, e))?;
            let dds = unpack(&packed)
                .map_err(|e| Error::InvalidRobe(format!("{}: {e}", src.display())))?;
            if safe_fs::sha256_hex(&dds) != rec.sha256 {
                return Err(Error::InvalidRobe(format!(
                    "{} is damaged (hash mismatch)",
                    src.display()
                )));
            }
            let p = tmp.join("textures").join(format!("{}.dds", s.id));
            safe_fs::atomic_write(&p, &dds).map_err(|e| Error::io(&p, e))?;
        }
        if let Some(pv) = &m.preview {
            let src = res.join(pv);
            let bytes = safe_fs::read_capped(&src, crate::robe::MAX_PREVIEW)
                .map_err(|e| Error::io(&src, e))?;
            safe_fs::atomic_write(&tmp.join(pv), &bytes).map_err(|e| Error::io(&tmp, e))?;
        }
        let p = tmp.join("robe.json");
        safe_fs::atomic_write(&p, &json).map_err(|e| Error::io(&p, e))?;
        if target.exists() {
            fs::remove_dir_all(&target).map_err(|e| Error::io(&target, e))?;
        }
        fs::rename(&tmp, &target).map_err(|e| Error::io(&target, e))
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(&tmp);
    }
    result?;
    Robe::load_with(&target, true, sha256_file)?;
    Ok(true)
}

/// The packages shipped in `resources`, as (id, display name), sorted by id. Unreadable ones are
/// left out.
pub fn shipped(resources: &Path) -> Vec<(String, String)> {
    subdirs(resources)
        .iter()
        .filter_map(|d| read_manifest(d).ok())
        .map(|(_, m)| (m.id, m.name))
        .collect()
}

/// Bring the cache in line with the resources: unpack new or changed packages and remove cache
/// entries that are no longer shipped. Returns the ids unpacked now and one message per failure
/// (a damaged resource is skipped, the others still install).
pub fn install(resources: &Path, cache: &Path) -> Result<(Vec<String>, Vec<String>), Error> {
    install_with(resources, cache, &|p| safe_fs::sha256_file(p))
}

/// [`install`] with the hashes of the unpacked textures taken from `sha256_file` (e.g.
/// [`crate::RobeStore::sha256_file`], which remembers them between runs).
pub fn install_with(
    resources: &Path,
    cache: &Path,
    sha256_file: &dyn Fn(&Path) -> std::io::Result<String>,
) -> Result<(Vec<String>, Vec<String>), Error> {
    install_except(resources, cache, &[], sha256_file)
}

/// [`install_with`], leaving out the packages the user removed (`removed`, by id): they are not
/// unpacked, and their cache entries are deleted as if they were no longer shipped.
pub fn install_except(
    resources: &Path,
    cache: &Path,
    removed: &[String],
    sha256_file: &dyn Fn(&Path) -> std::io::Result<String>,
) -> Result<(Vec<String>, Vec<String>), Error> {
    fs::create_dir_all(cache).map_err(|e| Error::io(cache, e))?;
    let mut unpacked = Vec::new();
    let mut errors = Vec::new();
    let mut shipped = Vec::new();
    for res in subdirs(resources) {
        let name = res
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_owned();
        if removed.contains(&name) {
            continue;
        }
        shipped.push(name.clone());
        match install_one(&res, cache, sha256_file) {
            Ok(true) => unpacked.push(name),
            Ok(false) => {}
            Err(e) => errors.push(format!("bundled robe {name}: {e}")),
        }
    }
    for old in subdirs(cache) {
        let name = old.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if !shipped.iter().any(|s| s == name) {
            fs::remove_dir_all(&old).map_err(|e| Error::io(&old, e))?;
        }
    }
    Ok((unpacked, errors))
}
