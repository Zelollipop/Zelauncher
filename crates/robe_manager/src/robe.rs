//! Robe packages: loading, validation and import.
//!
//! Layout of a package (bundled or user-added):
//! ```text
//! <robes dir>/<id>/robe.json
//! <robes dir>/<id>/textures/<slot id>.dds     (one per replaced slot)
//! <robes dir>/<id>/preview.<png|jpg|webp>     (optional)
//! ```
//! Texture file names are derived from the slot table, never taken from JSON, so a package cannot
//! point outside its own folder. Stored textures are normalised: vanilla DDS header + new pixels.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::Error;
use crate::dds::DdsInfo;
use crate::slots::{SLOTS, Slot, Wad, slot, slot_by_file, slot_by_member};
use crate::vanilla::VanillaData;
use crate::wad;

/// Package format version.
pub const ROBE_FORMAT: u32 = 1;
/// Largest accepted texture / wad input file.
pub const MAX_INPUT_FILE: u64 = 128 * 1024 * 1024;
/// Largest accepted preview image.
pub const MAX_PREVIEW: u64 = 8 * 1024 * 1024;

/// One texture of a package.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextureRecord {
    /// SHA-256 of `textures/<slot>.dds`.
    pub sha256: String,
}

/// `robe.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RobeManifest {
    /// [`ROBE_FORMAT`].
    pub format: u32,
    /// Folder name; `[a-z0-9-]`, 1–48 chars.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Optional author credit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    /// Optional description.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Preview file name (`preview.png|jpg|webp`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preview: Option<String>,
    /// Replaced textures by slot id.
    pub textures: BTreeMap<String, TextureRecord>,
}

/// A validated robe package.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Robe {
    /// Package folder.
    pub dir: PathBuf,
    /// Manifest.
    pub manifest: RobeManifest,
    /// Shipped with the launcher (cannot be deleted).
    pub builtin: bool,
}

/// `[a-z0-9-]`, 1–48 chars, no leading/trailing dash.
pub fn valid_id(id: &str) -> bool {
    (1..=48).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !id.starts_with('-')
        && !id.ends_with('-')
}

/// Turn a display name into an id candidate.
pub fn slugify(name: &str) -> String {
    let mut s = String::new();
    for c in name.chars().flat_map(char::to_lowercase) {
        if c.is_ascii_alphanumeric() {
            s.push(c);
        } else if !s.ends_with('-') && !s.is_empty() {
            s.push('-');
        }
    }
    let s: String = s.trim_end_matches('-').chars().take(40).collect();
    let s = s.trim_end_matches('-').to_owned();
    if s.is_empty() { "robe".into() } else { s }
}

pub(crate) fn clean_text(
    field: &'static str,
    s: &str,
    max: usize,
    required: bool,
) -> Result<Option<String>, Error> {
    let t = s.trim();
    if t.is_empty() {
        return if required {
            Err(Error::InvalidRobe(format!("{field} is required")))
        } else {
            Ok(None)
        };
    }
    if t.chars().count() > max || t.chars().any(|c| c.is_control() && c != '\n') {
        return Err(Error::InvalidRobe(format!(
            "{field} must be at most {max} characters, without control characters"
        )));
    }
    Ok(Some(t.to_owned()))
}

impl Robe {
    /// Load and validate a package folder: manifest, id, slot ids and texture hashes.
    pub fn load(dir: &Path, builtin: bool) -> Result<Robe, Error> {
        Robe::load_with(dir, builtin, &|p| safe_fs::sha256_file(p))
    }

    /// [`Robe::load`] with the texture hashes taken from `sha256_file` (e.g. a [`crate::hash_memo::HashMemo`]).
    pub fn load_with(
        dir: &Path,
        builtin: bool,
        sha256_file: &dyn Fn(&Path) -> std::io::Result<String>,
    ) -> Result<Robe, Error> {
        let p = dir.join("robe.json");
        let bytes = safe_fs::read_capped(&p, 1 << 20).map_err(|e| Error::io(&p, e))?;
        let manifest: RobeManifest = serde_json::from_slice(&bytes)
            .map_err(|e| Error::InvalidRobe(format!("{}: {e}", p.display())))?;
        if manifest.format != ROBE_FORMAT {
            return Err(Error::InvalidRobe(format!(
                "unsupported robe format {}",
                manifest.format
            )));
        }
        let folder = dir.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if !valid_id(&manifest.id) || manifest.id != folder {
            return Err(Error::InvalidRobe(format!(
                "robe id {:?} must match its folder {folder:?}",
                manifest.id
            )));
        }
        clean_text("name", &manifest.name, 64, true)?;
        if manifest.textures.is_empty() {
            return Err(Error::InvalidRobe("robe replaces no textures".into()));
        }
        if let Some(pv) = &manifest.preview
            && !["preview.png", "preview.jpg", "preview.webp"].contains(&pv.as_str())
        {
            return Err(Error::InvalidRobe(format!("invalid preview name {pv:?}")));
        }
        let robe = Robe {
            dir: dir.to_path_buf(),
            manifest,
            builtin,
        };
        for (id, rec) in &robe.manifest.textures {
            let s = slot(id)
                .ok_or_else(|| Error::InvalidRobe(format!("unknown texture slot {id:?}")))?;
            let p = robe.texture_path(s);
            let h = sha256_file(&p).map_err(|e| Error::io(&p, e))?;
            if h != rec.sha256 {
                return Err(Error::InvalidRobe(format!(
                    "{} is damaged (hash mismatch)",
                    p.display()
                )));
            }
        }
        Ok(robe)
    }

    /// Package id.
    pub fn id(&self) -> &str {
        &self.manifest.id
    }

    /// Path of a slot's texture inside the package.
    pub fn texture_path(&self, slot: &Slot) -> PathBuf {
        self.dir.join("textures").join(format!("{}.dds", slot.id))
    }

    /// Preview image path, if any.
    pub fn preview_path(&self) -> Option<PathBuf> {
        self.manifest.preview.as_ref().map(|p| self.dir.join(p))
    }

    /// Robe colours this robe is for: see [`colors_of`].
    pub fn colors(&self) -> Colors {
        colors_of(self.manifest.textures.keys().map(String::as_str))
    }

    /// Slots this robe replaces.
    pub fn slots(&self) -> impl Iterator<Item = &'static Slot> + '_ {
        self.manifest.textures.keys().filter_map(|id| slot(id))
    }

    /// Identity of the robe's content (independent of name/author).
    pub fn content_key(&self) -> String {
        let mut s = String::from("robe-v1");
        for (id, rec) in &self.manifest.textures {
            s.push('\n');
            s.push_str(id);
            s.push(' ');
            s.push_str(&rec.sha256);
        }
        safe_fs::sha256_hex(s.as_bytes())
    }

    /// Pixel data for every replaced slot, re-verified against hashes and the vanilla shapes.
    pub fn pixels(&self, vanilla: &VanillaData) -> Result<Pixels, Error> {
        let mut out = BTreeMap::new();
        for (id, rec) in &self.manifest.textures {
            let s = slot(id)
                .ok_or_else(|| Error::InvalidRobe(format!("unknown texture slot {id:?}")))?;
            let p = self.texture_path(s);
            let bytes = safe_fs::read_capped(&p, MAX_INPUT_FILE).map_err(|e| Error::io(&p, e))?;
            if safe_fs::sha256_hex(&bytes) != rec.sha256 {
                return Err(Error::InvalidRobe(format!(
                    "{} is damaged (hash mismatch)",
                    p.display()
                )));
            }
            let info = DdsInfo::parse(&bytes).map_err(|e| Error::texture(s, e))?;
            info.check_compatible(&vanilla.dds_info(s))
                .map_err(|e| Error::texture(s, e))?;
            out.insert(s.id, bytes[info.header_len..].to_vec());
        }
        Ok(out)
    }
}

/// Robe colours a robe is meant for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Colors {
    /// Red robe (tiers 1–4).
    pub red: bool,
    /// White robe (tiers 2–4).
    pub white: bool,
}

/// Which robe colours a set of replaced slots is for: red if it changes a red-robe atlas or the red
/// character's body and face (`Ninja`, `NinjaGlow`), white if it changes a white-robe atlas or the white
/// character (`NinjaWhite`, `NinjaWhiteGlow`). Robes that only change textures both colours share (scarf,
/// robe masks, `NinjaMask`) are for both.
pub fn colors_of<'a>(slot_ids: impl Iterator<Item = &'a str>) -> Colors {
    use crate::slots::Group;
    let (mut red, mut white) = (false, false);
    for s in slot_ids.filter_map(slot) {
        match (s.group, s.id) {
            (Group::RedRobe, _) | (Group::Ninja, "Ninja" | "NinjaGlow") => red = true,
            (Group::WhiteRobe, _) | (Group::Ninja, "NinjaWhite" | "NinjaWhiteGlow") => white = true,
            _ => {}
        }
    }
    if !red && !white {
        (red, white) = (true, true);
    }
    Colors { red, white }
}

/// Replacement pixel data per slot id.
pub type Pixels = BTreeMap<&'static str, Vec<u8>>;

/// What the "Add Custom Robe" wizard collects.
#[derive(Debug, Clone, Default)]
pub struct RobeDraft {
    /// Display name (required, ≤ 64 chars).
    pub name: String,
    /// Author credit (≤ 64 chars).
    pub author: String,
    /// Description (≤ 500 chars).
    pub description: String,
    /// Preview image (PNG/JPEG/WebP, ≤ 8 MB).
    pub preview: Option<PathBuf>,
    /// One `.dds` per slot id to replace.
    pub textures: BTreeMap<String, PathBuf>,
}

/// Validate user DDS files against the vanilla textures and return normalised pixel data.
pub fn pixels_from_dds_files(
    vanilla: &VanillaData,
    files: &BTreeMap<String, PathBuf>,
) -> Result<Pixels, Error> {
    let mut out = BTreeMap::new();
    for (id, path) in files {
        let s =
            slot(id).ok_or_else(|| Error::InvalidRobe(format!("unknown texture slot {id:?}")))?;
        let ext_ok = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("dds"));
        if !ext_ok {
            return Err(Error::InvalidRobe(format!(
                "{} must be a .dds file",
                path.display()
            )));
        }
        let bytes = safe_fs::read_capped(path, MAX_INPUT_FILE).map_err(|e| Error::io(path, e))?;
        let info = DdsInfo::parse(&bytes).map_err(|e| Error::texture(s, e))?;
        info.check_compatible(&vanilla.dds_info(s))
            .map_err(|e| Error::texture(s, e))?;
        out.insert(s.id, bytes[info.header_len..].to_vec());
    }
    Ok(out)
}

/// What the importer decided about one input file or texture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// Taken into the robe.
    Used,
    /// Same as the original texture: nothing to replace.
    Unchanged,
    /// Skipped, with the reason (not fatal).
    Ignored(String),
    /// Refused, with the reason.
    Error(String),
}

/// One line of an import report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    /// File (or wad member) name as found in the input.
    pub file: String,
    /// Slot it maps to, if any.
    pub slot: Option<&'static str>,
    /// Outcome.
    pub verdict: Verdict,
}

/// Result of inspecting import input: usable pixels and a line per file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Inspection {
    /// Usable replacement pixels per slot.
    pub pixels: Pixels,
    /// Per-file outcomes, in input order.
    pub findings: Vec<Finding>,
}

impl Inspection {
    fn push(&mut self, file: impl Into<String>, slot: Option<&'static str>, verdict: Verdict) {
        self.findings.push(Finding {
            file: file.into(),
            slot,
            verdict,
        });
    }

    /// Non-fatal notes (ignored files and conflicts).
    pub fn warnings(&self) -> Vec<String> {
        self.findings
            .iter()
            .filter_map(|f| match &f.verdict {
                Verdict::Ignored(why) => Some(format!("{}: {why}", f.file)),
                _ => None,
            })
            .collect()
    }

    /// Refusals.
    pub fn errors(&self) -> Vec<String> {
        self.findings
            .iter()
            .filter_map(|f| match &f.verdict {
                Verdict::Error(why) => Some(format!("{}: {why}", f.file)),
                _ => None,
            })
            .collect()
    }

    /// The pixels if there is something usable (refusals in other files are skipped).
    pub fn usable(self, source: &Path) -> Result<Pixels, Error> {
        if self.pixels.is_empty() {
            return Err(Error::InvalidRobe(match self.errors().first() {
                Some(e) => e.clone(),
                None => format!(
                    "no changed player robe textures found in {}",
                    source.display()
                ),
            }));
        }
        Ok(self.pixels)
    }

    /// The pixels and warnings only if nothing was refused.
    pub fn strict(self, source: &Path) -> Result<(Pixels, Vec<String>), Error> {
        if let Some(e) = self.errors().into_iter().next() {
            return Err(Error::InvalidRobe(e));
        }
        let warnings = self.warnings();
        Ok((self.usable(source)?, warnings))
    }
}

/// Folders searched for wads inside a mod folder.
pub const WAD_DIRS: [&str; 2] = ["Wads", "Data/Wads"];
/// Folders searched for loose `.dds` files inside a mod folder.
pub const TEXTURE_DIRS: [&str; 4] = ["Textures-bin", "Textures/Bin", "Data/Textures/Bin", "Bin"];

fn check_dds(vanilla: &VanillaData, s: &Slot, bytes: &[u8]) -> Result<usize, String> {
    let info = DdsInfo::parse(bytes).map_err(|e| e.to_string())?;
    info.check_compatible(&vanilla.dds_info(s))
        .map_err(|e| e.to_string())?;
    Ok(info.header_len)
}

/// Inspect a mod folder. Layouts: `Wads/` or `Data/Wads/` (`*.Phyre.D3D11x64.gz`) and/or
/// `Textures-bin/`, `Textures/Bin/`, `Data/Textures/Bin/` or `Bin/` (`*.dds`).
///
/// Wad members are compared with vanilla: only managed slots whose pixels differ are taken, the
/// Phyre header must be unchanged, and the archive structure must match vanilla exactly. Loose DDS
/// files fill slots not changed in a wad; if both disagree, the wad version is used.
pub fn inspect_mod_folder(vanilla: &VanillaData, folder: &Path) -> Inspection {
    let mut ins = Inspection::default();
    let first_dir = |cands: &[&str]| cands.iter().map(|c| folder.join(c)).find(|p| p.is_dir());

    if let Some(wads_dir) = first_dir(&WAD_DIRS) {
        for w in Wad::ALL {
            let p = wads_dir.join(w.file_name());
            if !p.is_file() {
                continue;
            }
            let modded = safe_fs::read_capped(&p, MAX_INPUT_FILE)
                .map_err(|e| e.to_string())
                .and_then(|gz| wad::Wad::from_gz(&gz).map_err(|e| e.to_string()));
            let modded = match modded {
                Ok(m) => m,
                Err(e) => {
                    ins.push(w.file_name(), None, Verdict::Error(e));
                    continue;
                }
            };
            let vanilla_wad = &vanilla.wads[&w].1;
            let same_shape = modded.members.len() == vanilla_wad.members.len()
                && modded
                    .members
                    .iter()
                    .zip(&vanilla_wad.members)
                    .all(|(a, b)| a.name == b.name && a.size == b.size);
            if !same_shape {
                ins.push(
                    w.file_name(),
                    None,
                    Verdict::Error(
                        "does not have the same structure as the original (different files or sizes)"
                            .into(),
                    ),
                );
                continue;
            }
            for m in &modded.members {
                let data = &modded.tar[m.offset..m.offset + m.size];
                if data == vanilla_wad.data(&m.name).expect("same shape") {
                    continue;
                }
                let short = m.name.rsplit('/').next().unwrap_or(&m.name).to_owned();
                let Some(s) = slot_by_member(&m.name) else {
                    ins.push(
                        short,
                        None,
                        Verdict::Ignored("not a player robe texture".into()),
                    );
                    continue;
                };
                let hdr = vanilla.layout(s).wrapper_header_len;
                if data[..hdr] != vanilla.wrapped(s)[..hdr] {
                    ins.push(
                        short,
                        Some(s.id),
                        Verdict::Error(
                            "texture header was modified; only pixel changes are supported".into(),
                        ),
                    );
                    continue;
                }
                ins.pixels.insert(s.id, data[hdr..].to_vec());
                ins.push(short, Some(s.id), Verdict::Used);
            }
        }
    }

    if let Some(tex_dir) = first_dir(&TEXTURE_DIRS) {
        let mut entries: Vec<PathBuf> = match fs::read_dir(&tex_dir) {
            Ok(rd) => rd.flatten().map(|e| e.path()).collect(),
            Err(e) => {
                ins.push(
                    tex_dir.display().to_string(),
                    None,
                    Verdict::Error(e.to_string()),
                );
                Vec::new()
            }
        };
        entries.sort();
        for p in entries {
            let Some(name) = p.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if !p.is_file() || !name.to_ascii_lowercase().ends_with(".dds") {
                continue;
            }
            let Some(s) = slot_by_file(name) else {
                ins.push(
                    name,
                    None,
                    Verdict::Ignored("not a player robe texture".into()),
                );
                continue;
            };
            let bytes = match safe_fs::read_capped(&p, MAX_INPUT_FILE) {
                Ok(b) => b,
                Err(e) => {
                    ins.push(name, Some(s.id), Verdict::Error(e.to_string()));
                    continue;
                }
            };
            let hdr = match check_dds(vanilla, s, &bytes) {
                Ok(h) => h,
                Err(e) => {
                    ins.push(name, Some(s.id), Verdict::Error(e));
                    continue;
                }
            };
            let pixels = &bytes[hdr..];
            match ins.pixels.get(s.id) {
                Some(from_wad) if from_wad.as_slice() != pixels => ins.push(
                    name,
                    Some(s.id),
                    Verdict::Ignored("differs from the wad version; using the wad version".into()),
                ),
                // Same as the wad member: listed too, so the report shows it was read.
                Some(_) => ins.push(name, Some(s.id), Verdict::Used),
                // Unchanged (either the pixels the game uses, or the original loose source file).
                None if pixels == vanilla.pixels(s) || pixels == &vanilla.dds_file(s)[hdr..] => {
                    ins.push(name, Some(s.id), Verdict::Unchanged);
                }
                None => {
                    ins.pixels.insert(s.id, pixels.to_vec());
                    ins.push(name, Some(s.id), Verdict::Used);
                }
            }
        }
    }
    ins
}

/// Inspect loose `.dds` files picked by the user; each is matched to a slot by its file name.
pub fn inspect_dds_files(vanilla: &VanillaData, files: &[PathBuf]) -> Inspection {
    let mut ins = Inspection::default();
    for p in files {
        let name = p.file_name().map_or_else(
            || p.display().to_string(),
            |n| n.to_string_lossy().into_owned(),
        );
        let Some(s) = slot_by_file(&name) else {
            ins.push(
                name,
                None,
                Verdict::Ignored("not a player robe texture (unknown file name)".into()),
            );
            continue;
        };
        if ins.pixels.contains_key(s.id) {
            ins.push(name, Some(s.id), Verdict::Ignored("chosen twice".into()));
            continue;
        }
        let bytes = match safe_fs::read_capped(p, MAX_INPUT_FILE) {
            Ok(b) => b,
            Err(e) => {
                ins.push(name, Some(s.id), Verdict::Error(e.to_string()));
                continue;
            }
        };
        match check_dds(vanilla, s, &bytes) {
            Err(e) => ins.push(name, Some(s.id), Verdict::Error(e)),
            Ok(hdr)
                if bytes[hdr..] == *vanilla.pixels(s)
                    || bytes[hdr..] == vanilla.dds_file(s)[hdr..] =>
            {
                ins.push(name, Some(s.id), Verdict::Unchanged);
            }
            Ok(hdr) => {
                ins.pixels.insert(s.id, bytes[hdr..].to_vec());
                ins.push(name, Some(s.id), Verdict::Used);
            }
        }
    }
    ins
}

/// Strict form of [`inspect_mod_folder`]: any refused file fails the whole import.
pub fn pixels_from_mod_folder(
    vanilla: &VanillaData,
    folder: &Path,
) -> Result<(Pixels, Vec<String>), Error> {
    inspect_mod_folder(vanilla, folder).strict(folder)
}

fn preview_kind(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("png")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("jpg")
    } else if bytes.len() > 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("webp")
    } else {
        None
    }
}

/// Write a validated package into `robes_dir/<id>` atomically (staged in a temp folder, renamed).
/// Textures are normalised to vanilla header + pixels.
pub(crate) fn write_package(
    robes_dir: &Path,
    id: &str,
    draft: &RobeDraft,
    vanilla: &VanillaData,
    pixels: &Pixels,
    builtin: bool,
) -> Result<Robe, Error> {
    let name = clean_text("name", &draft.name, 64, true)?.expect("required");
    let author = clean_text("author", &draft.author, 64, false)?;
    let description = clean_text("description", &draft.description, 500, false)?;
    if !valid_id(id) {
        return Err(Error::InvalidRobe(format!("invalid robe id {id:?}")));
    }
    let preview = match &draft.preview {
        None => None,
        Some(p) => {
            let bytes = safe_fs::read_capped(p, MAX_PREVIEW).map_err(|e| Error::io(p, e))?;
            let kind = preview_kind(&bytes).ok_or_else(|| {
                Error::InvalidRobe("preview must be a PNG, JPEG or WebP image".into())
            })?;
            Some((format!("preview.{kind}"), bytes))
        }
    };

    let final_dir = robes_dir.join(id);
    if final_dir.exists() {
        return Err(Error::RobeExists(id.to_owned()));
    }
    fs::create_dir_all(robes_dir).map_err(|e| Error::io(robes_dir, e))?;
    let tmp = robes_dir.join(format!(".incoming-{id}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    let result = (|| {
        fs::create_dir_all(tmp.join("textures")).map_err(|e| Error::io(&tmp, e))?;
        let mut textures = BTreeMap::new();
        for s in &SLOTS {
            let Some(px) = pixels.get(s.id) else { continue };
            if px.len() != vanilla.layout(s).data_len {
                return Err(Error::InvalidRobe(format!(
                    "{}: wrong pixel data size",
                    s.id
                )));
            }
            let file = [vanilla.dds_header(s), px.as_slice()].concat();
            let p = tmp.join("textures").join(format!("{}.dds", s.id));
            safe_fs::atomic_write(&p, &file).map_err(|e| Error::io(&p, e))?;
            textures.insert(
                s.id.to_owned(),
                TextureRecord {
                    sha256: safe_fs::sha256_hex(&file),
                },
            );
        }
        if let Some((name, bytes)) = &preview {
            let p = tmp.join(name);
            safe_fs::atomic_write(&p, bytes).map_err(|e| Error::io(&p, e))?;
        }
        let manifest = RobeManifest {
            format: ROBE_FORMAT,
            id: id.to_owned(),
            name,
            author,
            description,
            preview: preview.map(|(n, _)| n),
            textures,
        };
        let p = tmp.join("robe.json");
        safe_fs::atomic_write(
            &p,
            &serde_json::to_vec_pretty(&manifest).expect("serializable"),
        )
        .map_err(|e| Error::io(&p, e))?;
        fs::rename(&tmp, &final_dir).map_err(|e| Error::io(&final_dir, e))
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(&tmp);
    }
    result?;
    Robe::load(&final_dir, builtin)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_and_slugs() {
        assert!(valid_id("zelo-nebula") && valid_id("my-robe-2"));
        for bad in ["", "-a", "a-", "A", "a_b", "a/b", "..", &"a".repeat(49)] {
            assert!(!valid_id(bad), "{bad:?}");
        }
        assert_eq!(slugify("Zelo Nebula"), "zelo-nebula");
        assert_eq!(slugify("  Étoile du Nord!! v2 "), "toile-du-nord-v2");
        assert_eq!(slugify("../../etc"), "etc");
        assert_eq!(slugify("***"), "robe");
        assert!(valid_id(&slugify(&"x".repeat(200))));
    }

    #[test]
    fn colors() {
        let c = |ids: &[&str]| {
            let c = colors_of(ids.iter().copied());
            (c.red, c.white)
        };
        // Zelo Pink / Nebula: white atlases plus the red character's face (`Ninja`).
        assert_eq!(
            c(&["ClothPlayerAtlasWhite1", "ClothPlayerScarf", "Ninja"]),
            (true, true)
        );
        assert_eq!(
            c(&["ClothPlayerAtlasWhite1", "NinjaWhite", "NinjaMask"]),
            (false, true)
        );
        assert_eq!(c(&["NinjaGlow"]), (true, false));
        assert_eq!(c(&["ClothPlayerAtlasRedGlow2"]), (true, false));
        assert_eq!(
            c(&["ClothPlayerAtlasRed0", "ClothPlayerAtlasWhite3"]),
            (true, true)
        );
        assert_eq!(
            c(&["ClothPlayerScarf", "ClothPlayerAtlasMask1"]),
            (true, true)
        );
    }

    #[test]
    fn preview_magic() {
        assert_eq!(preview_kind(b"\x89PNG\r\n\x1a\nrest"), Some("png"));
        assert_eq!(preview_kind(&[0xFF, 0xD8, 0xFF, 0xE0]), Some("jpg"));
        assert_eq!(preview_kind(b"RIFF\0\0\0\0WEBPVP8 "), Some("webp"));
        assert_eq!(preview_kind(b"<svg"), None);
    }

    #[test]
    fn text_fields() {
        assert!(clean_text("name", "  ", 64, true).is_err());
        assert_eq!(clean_text("author", "", 64, false).unwrap(), None);
        assert!(clean_text("name", "a\u{7}b", 64, true).is_err());
        assert!(clean_text("name", &"x".repeat(65), 64, true).is_err());
    }
}
