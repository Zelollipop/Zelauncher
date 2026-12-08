//! Robe library for the UI: bundled and user robes, icons, the import wizard and the vanilla
//! backup. Free of Tauri (dialogs are opened by `commands.rs`), so it can be unit-tested.
//!
//! Folders (all under the data folder unless noted):
//! - `vanilla/<build>/`: the verified backup of the original textures (`robe_manager::vanilla`);
//! - `robes/`: robes the user imported; `robes/.icons/<id>/` holds custom icons for bundled robes;
//! - `bundled_robes/`: bundled robes unpacked from the app's resources (`<resources>/robes`, read-only);
//! - `robe_state.json`: what Zelauncher last wrote to the game (`robe_manager::apply`).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use robe_manager::icon::{self, IconKind, VanillaLook};
use robe_manager::robe::{Inspection, Verdict};
use robe_manager::{Robe, RobeDraft, RobeStore, TrustPolicy, VanillaBackup, VanillaData};
use serde::Serialize;

use crate::service::{AppError, AppResult};

/// Data URL of an image.
pub fn data_url(kind: IconKind, bytes: &[u8]) -> String {
    use base64::Engine as _;
    format!(
        "data:{};base64,{}",
        kind.mime(),
        base64::engine::general_purpose::STANDARD.encode(bytes)
    )
}

/// A robe as the UI lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RobeView {
    /// Package id.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Author credit.
    pub author: Option<String>,
    /// Shipped with the launcher (cannot be renamed or deleted).
    pub bundled: bool,
    /// Shown with the red robe (it changes a red-robe texture, or only shared ones).
    pub red: bool,
    /// Shown with the white robe.
    pub white: bool,
    /// Icon for the red robe as a data URL (the user's picture, or rendered from the textures).
    pub icon_red: String,
    /// Icon for the white robe.
    pub icon_white: String,
    /// The icon is the user's own picture.
    pub custom_icon: bool,
    /// Number of replaced textures.
    pub textures: usize,
}

/// A package that could not be loaded.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BrokenView {
    /// Folder name.
    pub folder: String,
    /// Why.
    pub error: String,
}

/// Everything the robe grid needs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RobeList {
    /// Bundled robes first, then the user's.
    pub robes: Vec<RobeView>,
    /// Damaged packages.
    pub broken: Vec<BrokenView>,
    /// Icons of the original robe (red, white), rendered from the vanilla backup when there is one.
    pub original_icons: Option<OriginalIcons>,
    /// Problems unpacking the bundled robes.
    pub warnings: Vec<String>,
}

/// The original robe's icon in each colour.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OriginalIcons {
    /// From `ClothPlayerAtlasRed0`.
    pub red: String,
    /// From `ClothPlayerAtlasWhite1`.
    pub white: String,
}

/// State of the vanilla texture backup.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct VanillaStatus {
    /// Installed game build, if known.
    pub build_id: Option<String>,
    /// A backup exists for that build.
    pub present: bool,
    /// The backup was fully re-verified against its hashes.
    pub verified: bool,
    /// Backup folder (for that build).
    pub dir: Option<PathBuf>,
    /// The build has embedded known-vanilla hashes.
    pub known_build: bool,
    /// Readable summary.
    pub message: String,
}

/// One line of the import report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FindingView {
    /// File name.
    pub file: String,
    /// Texture label (e.g. "White robe, tier 2"), if the file maps to one.
    pub texture: Option<String>,
    /// `used`, `unchanged`, `ignored` or `error`.
    pub status: &'static str,
    /// Reason for `ignored` / `error`.
    pub note: Option<String>,
}

/// Result of step 1 of the import wizard.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ImportReport {
    /// What was chosen.
    pub source: PathBuf,
    /// Per-file outcome.
    pub findings: Vec<FindingView>,
    /// Number of textures the robe would replace.
    pub usable: usize,
    /// A name to start from (the folder name).
    pub suggested_name: String,
    /// Rendered icon preview (data URL), when something is usable.
    pub icon: Option<String>,
    /// The robe would be shown with the red robe.
    pub red: bool,
    /// The robe would be shown with the white robe.
    pub white: bool,
}

/// An import between "pick" and "commit".
struct Pending {
    vanilla: VanillaData,
    inspection: Inspection,
    source: PathBuf,
    icon: Option<Vec<u8>>,
}

/// What the import wizard picks.
#[derive(Debug, Clone)]
pub enum ImportSource {
    /// A mod folder.
    Folder(PathBuf),
    /// Loose `.dds` files.
    Files(Vec<PathBuf>),
}

/// The robe library service.
pub struct RobeLib {
    store: RobeStore,
    vanilla_root: PathBuf,
    resources: Option<PathBuf>,
    cache: PathBuf,
    state_file: PathBuf,
    bundled: Mutex<Option<Vec<String>>>,
    icons: Mutex<HashMap<String, String>>,
    vanilla_look: Mutex<Option<(String, Arc<VanillaLook>)>>,
    pending: Mutex<Option<Pending>>,
}

fn label_of(slot_id: &str) -> Option<String> {
    robe_manager::slots::slot(slot_id).map(|s| s.label.to_owned())
}

impl RobeLib {
    /// Open the library. `resources` is the app's bundled robe folder (absent in some dev runs).
    pub fn new(data_dir: &Path, resources: Option<PathBuf>) -> AppResult<RobeLib> {
        let vanilla_root = data_dir.join("vanilla");
        let cache = data_dir.join("bundled_robes");
        let store = RobeStore::new(&cache, &data_dir.join("robes"), &vanilla_root)?;
        Ok(RobeLib {
            store,
            vanilla_root,
            resources,
            cache,
            state_file: data_dir.join("robe_state.json"),
            bundled: Mutex::new(None),
            icons: Mutex::new(HashMap::new()),
            vanilla_look: Mutex::new(None),
            pending: Mutex::new(None),
        })
    }

    /// Unpack the bundled robes once per run; returns the problems found.
    pub fn ensure_bundled(&self) -> Vec<String> {
        let mut done = self.bundled.lock().expect("bundled lock");
        if let Some(w) = &*done {
            return w.clone();
        }
        let warnings = match &self.resources {
            Some(res) if res.is_dir() => match robe_manager::bundled::install(res, &self.cache) {
                Ok((_, errors)) => errors,
                Err(e) => vec![format!("bundled robes: {e}")],
            },
            _ => Vec::new(),
        };
        *done = Some(warnings.clone());
        warnings
    }

    /// Icons for (red, white) and whether they are the user's picture.
    /// The original robes and faces from the backup of `build` (cached; empty without a backup),
    /// with a key that changes when the backup appears.
    fn vanilla_look(&self, build_id: Option<&str>) -> (String, Arc<VanillaLook>) {
        let backup = build_id.and_then(|b| VanillaBackup::open(&self.vanilla_root, b).ok());
        let key = format!("{}:{}", build_id.unwrap_or(""), backup.is_some());
        let mut cache = self.vanilla_look.lock().expect("vanilla look lock");
        if let Some((k, b)) = &*cache
            && *k == key
        {
            return (key, b.clone());
        }
        let base = backup
            .map(|backup| {
                // The pixels the game uses (from the wads), not the loose source files.
                let read = |id: &str| {
                    let s = robe_manager::slots::slot(id)?;
                    backup.game_texture(s).ok()
                };
                let t = [
                    "ClothPlayerAtlasRed0",
                    "Ninja",
                    "ClothPlayerAtlasWhite1",
                    "NinjaWhite",
                ]
                .map(read);
                VanillaLook::from_dds([0, 1, 2, 3].map(|i| t[i].as_deref()))
            })
            .unwrap_or_default();
        let base = Arc::new(base);
        *cache = Some((key.clone(), base.clone()));
        (key, base)
    }

    /// Icons for (red, white) and whether they are the user's picture.
    fn icons_of(&self, robe: &Robe, base: &VanillaLook, base_key: &str) -> (String, String, bool) {
        if let Some((kind, bytes)) = self.store.custom_icon(robe) {
            let url = data_url(kind, &bytes);
            return (url.clone(), url, true);
        }
        let mut cache = self.icons.lock().expect("icon lock");
        let mut get = |white: bool| {
            // Red icons may use the original red robe, so they depend on the backup too.
            // Icons may use the original textures, so they depend on the backup too.
            let key = format!("{}:{white}:{base_key}", robe.content_key());
            cache
                .entry(key)
                .or_insert_with(|| {
                    data_url(
                        IconKind::Png,
                        &icon::render_robe_icon_for(robe, white, base),
                    )
                })
                .clone()
        };
        (get(false), get(true), false)
    }

    /// The original robe's icons, once a backup exists (the UI shows the old pictures before).
    fn original_icons(&self, base_key: &str, base: &VanillaLook) -> Option<OriginalIcons> {
        base.red_atlas.as_ref()?;
        let mut cache = self.icons.lock().expect("icon lock");
        let mut get = |white: bool| {
            cache
                .entry(format!("original:{white}:{base_key}"))
                .or_insert_with(|| data_url(IconKind::Png, &icon::render_original(base, white)))
                .clone()
        };
        Some(OriginalIcons {
            red: get(false),
            white: get(true),
        })
    }

    /// All robes for the grid.
    pub fn list(&self, build_id: Option<&str>) -> RobeList {
        let warnings = self.ensure_bundled();
        let (ok, broken) = self.store.list();
        let (base_key, base) = self.vanilla_look(build_id);
        RobeList {
            robes: ok
                .iter()
                .map(|r| {
                    let (icon_red, icon_white, custom_icon) = self.icons_of(r, &base, &base_key);
                    let colors = r.colors();
                    RobeView {
                        id: r.id().to_owned(),
                        name: r.manifest.name.clone(),
                        author: r.manifest.author.clone(),
                        bundled: r.builtin,
                        red: colors.red,
                        white: colors.white,
                        icon_red,
                        icon_white,
                        custom_icon,
                        textures: r.manifest.textures.len(),
                    }
                })
                .collect(),
            broken: broken
                .into_iter()
                .map(|b| BrokenView {
                    folder: b
                        .dir
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default(),
                    error: b.error,
                })
                .collect(),
            original_icons: self.original_icons(&base_key, &base),
            warnings,
        }
    }

    /// Whether a robe id exists.
    pub fn exists(&self, id: &str) -> bool {
        self.ensure_bundled();
        self.store.get(id).is_ok()
    }

    /// A robe can be chosen for a colour only if it is meant for it.
    pub fn check_selectable(&self, id: &str, white: bool) -> AppResult<()> {
        self.ensure_bundled();
        let robe = self.store.get(id)?;
        let c = robe.colors();
        if (white && !c.white) || (!white && !c.red) {
            return Err(AppError(format!(
                "{} only changes the {} robe",
                robe.manifest.name,
                if white { "red" } else { "white" }
            )));
        }
        Ok(())
    }

    /// Backup status for a game build; `verify` re-checks every file (slower).
    pub fn vanilla_status(&self, build_id: Option<&str>, verify: bool) -> VanillaStatus {
        let Some(build) = build_id else {
            return VanillaStatus {
                build_id: None,
                present: false,
                verified: false,
                dir: None,
                known_build: false,
                message: "The game build is unknown (Journey is not inside a Steam library)."
                    .into(),
            };
        };
        let known_build = robe_manager::vanilla::known_vanilla(build).is_some();
        let dir = self.vanilla_root.join(build);
        let base = VanillaStatus {
            build_id: Some(build.to_owned()),
            present: false,
            verified: false,
            dir: Some(dir.clone()),
            known_build,
            message: String::new(),
        };
        match VanillaBackup::open(&self.vanilla_root, build) {
            Err(_) if !dir.exists() => VanillaStatus {
                message: format!(
                    "No backup yet for build {build}. It is made automatically before the first custom robe."
                ),
                ..base
            },
            Err(e) => VanillaStatus {
                present: true,
                message: e.to_string(),
                ..base
            },
            Ok(b) if verify => match b.load() {
                Ok(_) => VanillaStatus {
                    present: true,
                    verified: true,
                    message: format!(
                        "Original textures of build {build} are backed up and verified."
                    ),
                    ..base
                },
                Err(e) => VanillaStatus {
                    present: true,
                    message: e.to_string(),
                    ..base
                },
            },
            Ok(_) => VanillaStatus {
                present: true,
                message: format!("Original textures of build {build} are backed up."),
                ..base
            },
        }
    }

    /// Load the backup for `build`, creating it from the game first if needed (read-only on the
    /// game). Unknown builds need `allow_unknown`.
    pub fn vanilla(
        &self,
        game_dir: &Path,
        build_id: Option<&str>,
        allow_unknown: bool,
    ) -> AppResult<VanillaData> {
        let build = build_id.ok_or_else(|| {
            AppError(
                "the game build is unknown (Journey is not inside a Steam library), so the original textures cannot be backed up"
                    .into(),
            )
        })?;
        let backup = match VanillaBackup::open(&self.vanilla_root, build) {
            Ok(b) => b,
            Err(_) if !self.vanilla_root.join(build).exists() => {
                let policy = if allow_unknown {
                    TrustPolicy::AllowUnknownBuild
                } else {
                    TrustPolicy::KnownBuildsOnly
                };
                let state = robe_manager::State::read(&self.state_file);
                VanillaBackup::create(game_dir, &self.vanilla_root, build, policy, state.as_ref())?
            }
            Err(e) => return Err(e.into()),
        };
        Ok(backup.load()?)
    }

    /// Restore the original textures in the game folder.
    pub fn restore_original(
        &self,
        game_dir: &Path,
        build_id: Option<&str>,
        force: bool,
    ) -> AppResult<usize> {
        let build = build_id.ok_or_else(|| AppError("the game build is unknown".into()))?;
        let backup = VanillaBackup::open(&self.vanilla_root, build).map_err(|_| {
            AppError(format!(
                "there is no backup for build {build}: Zelauncher has not changed this game's textures"
            ))
        })?;
        let v = backup.load()?;
        let report = robe_manager::apply(
            game_dir,
            build,
            &v,
            robe_manager::Selection::Original,
            &self.state_file,
            force,
        )?;
        Ok(report.written.len())
    }

    /// Step 1 of the wizard: inspect a mod folder or DDS files and keep the result for commit.
    pub fn import_inspect(&self, vanilla: VanillaData, source: ImportSource) -> ImportReport {
        let (inspection, path, suggested) = match &source {
            ImportSource::Folder(p) => (
                robe_manager::robe::inspect_mod_folder(&vanilla, p),
                p.clone(),
                p.file_name()
                    .map(|n| n.to_string_lossy().replace(['_', '-'], " "))
                    .unwrap_or_default(),
            ),
            ImportSource::Files(files) => (
                robe_manager::robe::inspect_dds_files(&vanilla, files),
                files
                    .first()
                    .and_then(|f| f.parent())
                    .map(Path::to_path_buf)
                    .unwrap_or_default(),
                String::new(),
            ),
        };
        let findings = inspection
            .findings
            .iter()
            .map(|f| {
                let (status, note) = match &f.verdict {
                    Verdict::Used => ("used", None),
                    Verdict::Unchanged => ("unchanged", None),
                    Verdict::Ignored(n) => ("ignored", Some(n.clone())),
                    Verdict::Error(n) => ("error", Some(n.clone())),
                };
                FindingView {
                    file: f.file.clone(),
                    texture: f.slot.and_then(label_of),
                    status,
                    note,
                }
            })
            .collect();
        let usable = inspection.pixels.len();
        let colors = robe_manager::robe::colors_of(inspection.pixels.keys().copied());
        let icon = (usable > 0).then(|| {
            data_url(
                IconKind::Png,
                &icon::render_pixels_icon(&vanilla, &inspection.pixels),
            )
        });
        let suggested_name: String = suggested.trim().chars().take(64).collect();
        *self.pending.lock().expect("pending lock") = Some(Pending {
            vanilla,
            inspection,
            source: path.clone(),
            icon: None,
        });
        ImportReport {
            source: path,
            findings,
            usable,
            suggested_name,
            icon,
            red: colors.red,
            white: colors.white,
        }
    }

    /// Attach the user's picture to the pending import; returns its data URL.
    pub fn import_set_icon(&self, bytes: Option<Vec<u8>>) -> AppResult<Option<String>> {
        let mut guard = self.pending.lock().expect("pending lock");
        let p = guard
            .as_mut()
            .ok_or_else(|| AppError("no import in progress".into()))?;
        let Some(bytes) = bytes else {
            p.icon = None;
            return Ok(None);
        };
        let (kind, _, _) = icon::validate_icon(&bytes)?;
        let url = data_url(kind, &bytes);
        p.icon = Some(bytes);
        Ok(Some(url))
    }

    /// Step 3: write the package. Returns the new robe id.
    pub fn import_commit(&self, name: &str, author: &str) -> AppResult<String> {
        let mut guard = self.pending.lock().expect("pending lock");
        let p = guard
            .as_ref()
            .ok_or_else(|| AppError("no import in progress".into()))?;
        let pixels = p.inspection.clone().usable(&p.source)?;
        let draft = RobeDraft {
            name: name.to_owned(),
            author: author.to_owned(),
            ..Default::default()
        };
        let robe = self.store.add_from_pixels(&p.vanilla, &draft, &pixels)?;
        if let Some(bytes) = &p.icon {
            self.store.set_icon(robe.id(), bytes)?;
        }
        *guard = None;
        Ok(robe.id().to_owned())
    }

    /// Drop the pending import (frees the vanilla data held in memory).
    pub fn import_cancel(&self) {
        *self.pending.lock().expect("pending lock") = None;
    }

    /// Set a robe's icon from the user's picture.
    pub fn set_icon(&self, id: &str, bytes: &[u8]) -> AppResult<()> {
        self.store.set_icon(id, bytes)?;
        Ok(())
    }

    /// Go back to the rendered icon.
    pub fn reset_icon(&self, id: &str) -> AppResult<()> {
        Ok(self.store.reset_icon(id)?)
    }

    /// Rename a user robe.
    pub fn rename(&self, id: &str, name: &str, author: &str) -> AppResult<()> {
        self.store.update_meta(id, name, author)?;
        Ok(())
    }

    /// Delete a user robe.
    pub fn delete(&self, id: &str) -> AppResult<()> {
        Ok(self.store.delete(id)?)
    }
}

/// Read a picture chosen by the user (capped just above the icon limit, so the size error is clear).
pub fn read_picture(path: &Path) -> AppResult<Vec<u8>> {
    safe_fs::read_capped(path, icon::MAX_ICON_BYTES as u64 + 1).map_err(|e| {
        if e.kind() == std::io::ErrorKind::InvalidData {
            AppError("the picture is larger than 2 MB".into())
        } else {
            AppError(format!("{}: {e}", path.display()))
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use robe_manager::testkit::{BUILD, Env, make_dds, slot};

    fn lib(env: &Env, resources: Option<PathBuf>) -> RobeLib {
        RobeLib::new(&env.p("data"), resources).unwrap()
    }

    #[test]
    fn import_wizard_round_trip() {
        let env = Env::new();
        let lib = lib(&env, None);
        let empty = lib.list(Some(BUILD));
        assert!(empty.robes.is_empty() && empty.original_icons.is_none());
        let st = lib.vanilla_status(Some(BUILD), true);
        assert!(!st.present && !st.known_build, "{st:?}");

        // Unknown build: refused until the user allows it; the game is never written.
        let before = env.game_hashes();
        assert!(lib.vanilla(&env.game(), Some(BUILD), false).is_err());
        assert!(lib.vanilla(&env.game(), None, true).is_err());
        let v = lib.vanilla(&env.game(), Some(BUILD), true).unwrap();
        assert!(lib.vanilla_status(Some(BUILD), true).verified);

        let white1 = slot("ClothPlayerAtlasWhite1");
        env.write(
            &format!("My_Robe/Textures/Bin/{}", white1.file),
            &make_dds(42),
        );
        env.write("My_Robe/Textures/Bin/Other.dds", &make_dds(1));
        let report = lib.import_inspect(v, ImportSource::Folder(env.p("My_Robe")));
        assert_eq!(report.usable, 1);
        assert_eq!(report.suggested_name, "My Robe");
        assert!(
            report
                .icon
                .as_deref()
                .unwrap()
                .starts_with("data:image/png;base64,")
        );
        let statuses: Vec<_> = report.findings.iter().map(|f| f.status).collect();
        assert_eq!(statuses, vec!["used", "ignored"]);
        assert_eq!(report.findings[0].texture.as_deref(), Some(white1.label));
        assert!(
            report.white && !report.red,
            "a white-atlas robe is for the white robe"
        );

        assert!(lib.import_set_icon(Some(b"<svg/>".to_vec())).is_err());
        let pic = icon::encode_png(128, 128, &[9u8; 128 * 128 * 4]);
        assert!(lib.import_set_icon(Some(pic)).unwrap().is_some());
        assert!(lib.import_commit("", "").is_err(), "name is required");
        let id = lib.import_commit("My Robe", "Me").unwrap();
        assert_eq!(id, "my-robe");
        assert!(
            lib.import_commit("Again", "").is_err(),
            "pending import is consumed"
        );

        let list = lib.list(Some(BUILD));
        assert_eq!(list.robes.len(), 1);
        let r = &list.robes[0];
        assert!(r.custom_icon && !r.bundled && r.textures == 1);
        assert!(r.white && !r.red);
        assert_eq!(
            r.icon_red, r.icon_white,
            "the user's picture is used for both"
        );
        assert!(lib.check_selectable(&id, true).is_ok());
        assert!(lib.check_selectable(&id, false).is_err());
        assert_eq!(r.author.as_deref(), Some("Me"));
        let orig = list.original_icons.expect("rendered from the new backup");
        assert_ne!(orig.red, orig.white);
        lib.reset_icon(&id).unwrap();
        let r = &lib.list(Some(BUILD)).robes[0];
        assert!(!r.custom_icon);
        // Only a white atlas: the red icon is the original red robe (same as the Original tile).
        assert_ne!(r.icon_red, r.icon_white);
        assert_eq!(
            r.icon_red,
            lib.list(Some(BUILD)).original_icons.unwrap().red,
            "no face of its own either"
        );
        lib.rename(&id, "Renamed", "").unwrap();
        assert_eq!(lib.list(Some(BUILD)).robes[0].name, "Renamed");
        lib.delete(&id).unwrap();
        assert!(!lib.exists(&id));
        assert_eq!(
            env.game_hashes(),
            before,
            "nothing in the game folder changed"
        );
    }

    #[test]
    fn restore_needs_a_backup_and_puts_back_vanilla() {
        let env = Env::new();
        let lib = lib(&env, None);
        assert!(
            lib.restore_original(&env.game(), Some(BUILD), false)
                .is_err()
        );
        let before = env.game_hashes();
        lib.vanilla(&env.game(), Some(BUILD), true).unwrap();
        // Something else modded a texture: refused unless forced, then repaired.
        let s = slot("ClothPlayerAtlasWhite1");
        env.write(&format!("game/{}", s.dds_rel()), &make_dds(5));
        assert!(
            lib.restore_original(&env.game(), Some(BUILD), false)
                .is_err()
        );
        assert_eq!(
            lib.restore_original(&env.game(), Some(BUILD), true)
                .unwrap(),
            1
        );
        assert_eq!(env.game_hashes(), before);
    }

    #[test]
    fn missing_resources_are_fine() {
        let env = Env::new();
        let lib = lib(&env, Some(env.p("nowhere")));
        assert!(lib.ensure_bundled().is_empty());
        assert!(lib.list(None).robes.is_empty());
        assert!(!lib.vanilla_status(None, false).present);
    }
}
