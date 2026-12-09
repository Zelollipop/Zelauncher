//! Robe library for the UI: bundled and user robes, icons, the import wizard and the vanilla
//! backup. Free of Tauri (dialogs are opened by `commands.rs`), so it can be unit-tested.
//!
//! Folders (all under the data folder unless noted):
//! - `vanilla/<build>/`: the verified backup of the original textures (`robe_manager::vanilla`);
//! - `robes/`: robes the user imported; `robes/.icons/<id>/` holds custom icons for bundled robes;
//! - `bundled_robes/`: bundled robes unpacked from the app's resources (`<resources>/robes`, read-only);
//!   `bundled_robes_removed.json`: ids of the bundled robes the user removed (not unpacked or listed);
//! - `robe_state.json`: what Zelauncher last wrote to the game (`robe_manager::apply`);
//! - `adopt/<build>/`: a robe mod that was installed by hand, saved from the game until the original
//!   files are back (`robe_manager::adopt`);
//! - `cache/previews/`: rendered robe icons, banners and scarves (see [`RobeLib::preview`]);
//!   `cache/texture_hashes.json`: texture hashes checked while listing (`robe_manager::hash_memo`).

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
    /// Shipped with the launcher (cannot be renamed; removing it hides it until restored).
    pub bundled: bool,
    /// Shown with the red robe (it changes a red-robe texture, or only shared ones).
    pub red: bool,
    /// Shown with the white robe.
    pub white: bool,
    /// Icon for the robe value the list was asked for: a preview name (the user's picture, or
    /// rendered from the textures for that colour and tier). See [`RobeLib::preview`].
    pub icon: String,
    /// The icon is the user's own picture.
    pub custom_icon: bool,
    /// Preview name of the robe's banner for that colour and tier, when it replaces that tier's
    /// robe; otherwise the UI shows the original banner.
    pub banner: Option<String>,
    /// Preview name of the robe's scarf for that colour, when it changes the scarf.
    pub scarf: Option<String>,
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
    /// Problems unpacking the bundled robes.
    pub warnings: Vec<String>,
    /// Bundled robes the user removed (Settings can bring them back).
    pub removed_bundled: Vec<RemovedView>,
}

/// A bundled robe the user removed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RemovedView {
    /// Package id.
    pub id: String,
    /// Display name.
    pub name: String,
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
    /// Keeping a robe mod installed by hand: `none`; `possible` (no backup yet and the game's robe
    /// files are not the originals); `saved` (its files are saved, waiting for the originals).
    pub adopt: &'static str,
}

/// A hand-installed robe turned into a custom robe.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AdoptResult {
    /// The new robe's id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Made for the red robe.
    pub red: bool,
    /// Made for the white robe.
    pub white: bool,
    /// Files that were not used, with the reason.
    pub warnings: Vec<String>,
    /// What installing it in the game did.
    pub installed: Option<String>,
    /// Why installing it in the game failed (the robe is added all the same).
    pub install_error: Option<String>,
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
    adopt_root: PathBuf,
    resources: Option<PathBuf>,
    cache: PathBuf,
    /// Ids of the bundled robes the user removed (JSON list).
    removed_file: PathBuf,
    state_file: PathBuf,
    bundled: Mutex<Option<Vec<String>>>,
    previews: PathBuf,
    /// What the last listing showed, for drawing its previews on request.
    listed: Mutex<Listed>,
    vanilla_look: Mutex<Option<(String, Arc<VanillaLook>)>>,
    pending: Mutex<Option<Pending>>,
}

/// The robes of the last listing and where the original textures came from.
#[derive(Default)]
struct Listed {
    robes: HashMap<String, Robe>,
    game_dir: Option<PathBuf>,
    build_id: Option<String>,
    pruned: bool,
}

/// Bump to draw all cached previews again (after a change to the renderers).
const PREVIEW_VERSION: &str = "3";

/// The kinds of rendered preview.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Preview {
    Icon,
    Banner,
    Scarf,
}

impl Preview {
    fn name(self) -> &'static str {
        match self {
            Preview::Icon => "icon",
            Preview::Banner => "banner",
            Preview::Scarf => "scarf",
        }
    }

    fn parse(s: &str) -> Option<Preview> {
        [Preview::Icon, Preview::Banner, Preview::Scarf]
            .into_iter()
            .find(|k| k.name() == s)
    }

    /// The robe value a preview depends on: scarves only on the colour.
    fn value(self, robe_value: u8) -> u8 {
        match self {
            Preview::Scarf if robe_value >= 4 => 4,
            Preview::Scarf => 0,
            _ => robe_value.min(6),
        }
    }

    /// Whether the robe has this preview for a robe value (icons always do).
    fn exists(self, robe: &Robe, value: u8) -> bool {
        let has = |id: &str| robe.manifest.textures.contains_key(id);
        match self {
            Preview::Icon => true,
            Preview::Banner => has(icon::ROBE_ATLASES[usize::from(value.min(6))]),
            Preview::Scarf => has(icon::SCARF_SLOT),
        }
    }

    /// File name: `<kind>-<robe id>-<value>-<hash>.png`, the hash covering everything the
    /// picture depends on, so a name always means the same picture.
    fn file_name(self, robe: &Robe, value: u8, base_key: &str) -> String {
        let value = self.value(value);
        let base = if self != Preview::Icon { "" } else { base_key };
        let h = robe_manager::icon::content_hash(&[
            PREVIEW_VERSION,
            self.name(),
            &value.to_string(),
            &robe.content_key(),
            base,
        ]);
        format!("{}-{}-{value}-{h}.png", self.name(), robe.id())
    }

    fn render(self, robe: &Robe, value: u8, base: &VanillaLook) -> Option<Vec<u8>> {
        match self {
            Preview::Icon => Some(icon::render_robe_icon_for(robe, value, base)),
            Preview::Banner => icon::render_robe_banner_for(robe, value),
            Preview::Scarf => icon::render_robe_scarf_for(robe, value >= 4),
        }
    }
}

fn label_of(slot_id: &str) -> Option<String> {
    robe_manager::slots::slot(slot_id).map(|s| s.label.to_owned())
}

impl RobeLib {
    /// Open the library. `resources` is the app's bundled robe folder (absent in some dev runs).
    pub fn new(data_dir: &Path, resources: Option<PathBuf>) -> AppResult<RobeLib> {
        let vanilla_root = data_dir.join("vanilla");
        let cache = data_dir.join("bundled_robes");
        let store = RobeStore::new(&cache, &data_dir.join("robes"), &vanilla_root)?
            .with_hash_memo(data_dir.join("cache").join("texture_hashes.json"));
        Ok(RobeLib {
            store,
            vanilla_root,
            adopt_root: data_dir.join("adopt"),
            resources,
            cache,
            removed_file: data_dir.join("bundled_robes_removed.json"),
            state_file: data_dir.join("robe_state.json"),
            bundled: Mutex::new(None),
            previews: data_dir.join("cache").join("previews"),
            listed: Mutex::new(Listed::default()),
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
        let removed = self.removed_bundled();
        let warnings = match &self.resources {
            Some(res) if res.is_dir() => {
                match robe_manager::bundled::install_except(res, &self.cache, &removed, &|p| {
                    self.store.sha256_file(p)
                }) {
                    Ok((_, errors)) => errors,
                    Err(e) => vec![format!("bundled robes: {e}")],
                }
            }
            _ => Vec::new(),
        };
        *done = Some(warnings.clone());
        warnings
    }

    /// Ids of the bundled robes the user removed (a missing or unreadable file: none).
    fn removed_bundled(&self) -> Vec<String> {
        safe_fs::read_capped(&self.removed_file, 64 << 10)
            .ok()
            .and_then(|b| serde_json::from_slice::<Vec<String>>(&b).ok())
            .unwrap_or_default()
            .into_iter()
            .filter(|id| robe_manager::robe::valid_id(id))
            .collect()
    }

    fn save_removed_bundled(&self, ids: &[String]) -> AppResult<()> {
        let json = serde_json::to_vec_pretty(ids).expect("a list of strings serialises");
        safe_fs::atomic_write(&self.removed_file, &json)
            .map_err(|e| AppError(format!("{}: {e}", self.removed_file.display())))
    }

    /// Remove a bundled robe: remembered as removed, so it is no longer unpacked or listed, and its
    /// unpacked copy is deleted. The app's resources are not touched; [`RobeLib::restore_bundled`]
    /// brings it back.
    fn remove_bundled(&self, id: &str) -> AppResult<()> {
        let _guard = self.bundled.lock().expect("bundled lock");
        let mut ids = self.removed_bundled();
        if !ids.iter().any(|r| r == id) {
            ids.push(id.to_owned());
            ids.sort();
            self.save_removed_bundled(&ids)?;
        }
        let dir = self.cache.join(id);
        if dir.exists() {
            std::fs::remove_dir_all(&dir)
                .map_err(|e| AppError(format!("{}: {e}", dir.display())))?;
        }
        Ok(())
    }

    /// Bring back every bundled robe the user removed (unpacked again on the next listing).
    pub fn restore_bundled(&self) -> AppResult<()> {
        let mut done = self.bundled.lock().expect("bundled lock");
        match std::fs::remove_file(&self.removed_file) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(AppError(format!("{}: {e}", self.removed_file.display()))),
        }
        *done = None;
        Ok(())
    }

    /// The bundled robes the user removed that the app still ships, with their names.
    fn removed_views(&self) -> Vec<RemovedView> {
        let removed = self.removed_bundled();
        if removed.is_empty() {
            return Vec::new();
        }
        let Some(res) = self.resources.as_deref() else {
            return Vec::new();
        };
        robe_manager::bundled::shipped(res)
            .into_iter()
            .filter(|(id, _)| removed.contains(id))
            .map(|(id, name)| RemovedView { id, name })
            .collect()
    }

    /// The original robes and faces icons fall back on, with a key that changes with their source:
    /// the backup of `build` when there is one, else the game folder itself if its files are the
    /// known originals of that build (read-only), else nothing. Cached.
    fn vanilla_look(
        &self,
        game_dir: Option<&Path>,
        build_id: Option<&str>,
    ) -> (String, Arc<VanillaLook>) {
        let backup = build_id.and_then(|b| VanillaBackup::open(&self.vanilla_root, b).ok());
        let from_game = backup.is_none()
            && build_id.is_some_and(|b| robe_manager::vanilla::known_vanilla(b).is_some())
            && game_dir.is_some();
        let source = if backup.is_some() {
            "backup"
        } else if from_game {
            "game"
        } else {
            "none"
        };
        let key = format!("{}:{source}", build_id.unwrap_or(""));
        let mut cache = self.vanilla_look.lock().expect("vanilla look lock");
        if let Some((k, b)) = &*cache
            && *k == key
        {
            return (key, b.clone());
        }
        // The pixels the game uses (from the wads), never the loose source files.
        let slots = VanillaLook::SLOTS.map(|id| robe_manager::slots::slot(id).expect("known slot"));
        let t: [Option<Vec<u8>>; VanillaLook::SLOTS.len()] = match (&backup, game_dir, build_id) {
            (Some(b), _, _) => match b.game_textures(&slots) {
                Ok(v) => {
                    let mut it = v.into_iter();
                    std::array::from_fn(|_| it.next())
                }
                Err(_) => Default::default(),
            },
            (None, Some(g), Some(build)) if from_game => {
                slots.map(|s| robe_manager::vanilla::known_texture_from_game(g, build, s))
            }
            _ => Default::default(),
        };
        let base = VanillaLook::from_dds(std::array::from_fn(|i| t[i].as_deref()));
        let base = Arc::new(base);
        *cache = Some((key.clone(), base.clone()));
        (key, base)
    }

    /// The icon's preview name for a robe value (0–6) and whether it is the user's picture.
    fn icon_of(&self, robe: &Robe, value: u8, base_key: &str) -> (String, bool) {
        if let Some(f) = self.store.custom_icon_file(robe) {
            // Named by size and modification time, so a new picture gets a new name.
            let meta = std::fs::metadata(&f).ok();
            let stamp = meta
                .as_ref()
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_nanos());
            let ext = f.extension().and_then(|e| e.to_str()).unwrap_or("png");
            let len = meta.map_or(0, |m| m.len());
            return (format!("custom-{}-{len}x{stamp}.{ext}", robe.id()), true);
        }
        (Preview::Icon.file_name(robe, value, base_key), false)
    }

    /// A preview named by a listing, as (MIME type, bytes): a rendered picture (drawn on the first
    /// request, then kept in `cache/previews/`) or the user's own icon. `None` for names that do not
    /// belong to the current robes.
    pub fn preview(&self, name: &str) -> Option<(&'static str, Vec<u8>)> {
        if name.is_empty()
            || name.len() > 160
            || !name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.')
        {
            return None;
        }
        let (stem, ext) = name.rsplit_once('.')?;
        let (kind, rest) = stem.split_once('-')?;
        let (robe, game_dir, build_id) = {
            let l = self.listed.lock().expect("listed lock");
            let id = if kind == "custom" {
                rest.rsplit_once('-')?.0
            } else {
                rest.rsplitn(3, '-').nth(2)?
            };
            (
                l.robes.get(id)?.clone(),
                l.game_dir.clone(),
                l.build_id.clone(),
            )
        };
        if kind == "custom" {
            let (k, bytes) = self.store.custom_icon(&robe)?;
            return (k.ext() == ext).then_some((k.mime(), bytes));
        }
        let kind = Preview::parse(kind)?;
        let value: u8 = rest.rsplit('-').nth(1)?.parse().ok()?;
        if ext != "png" || value > 6 || !kind.exists(&robe, value) {
            return None;
        }
        let (base_key, base) = self.vanilla_look(game_dir.as_deref(), build_id.as_deref());
        if kind.file_name(&robe, value, &base_key) != name {
            return None;
        }
        let path = self.previews.join(name);
        if let Ok(bytes) = safe_fs::read_capped(&path, 16 << 20) {
            return Some(("image/png", bytes));
        }
        let png = kind.render(&robe, value, &base)?;
        // A cache: failing to keep it only costs drawing it again.
        let _ = std::fs::create_dir_all(&self.previews)
            .and_then(|()| safe_fs::atomic_write(&path, &png));
        Some(("image/png", png))
    }

    /// Delete cached previews that no listing names any more (once per run).
    fn prune_previews(&self, robes: &[Robe], base_key: &str) {
        let mut keep = std::collections::HashSet::new();
        for r in robes {
            for v in 0..7 {
                for k in [Preview::Icon, Preview::Banner, Preview::Scarf] {
                    keep.insert(k.file_name(r, v, base_key));
                }
            }
        }
        let Ok(entries) = std::fs::read_dir(&self.previews) else {
            return;
        };
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.ends_with(".png") && !keep.contains(&name) {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }

    /// All robes for the grid.
    /// `robe_value` (0–6) picks the colour and tier the icons show.
    pub fn list(
        &self,
        game_dir: Option<&Path>,
        build_id: Option<&str>,
        robe_value: u8,
    ) -> RobeList {
        let warnings = self.ensure_bundled();
        let (ok, broken) = self.store.list();
        let (base_key, _) = self.vanilla_look(game_dir, build_id);
        let value = robe_value.min(6);
        {
            let mut l = self.listed.lock().expect("listed lock");
            l.robes = ok.iter().map(|r| (r.id().to_owned(), r.clone())).collect();
            l.game_dir = game_dir.map(Path::to_path_buf);
            l.build_id = build_id.map(str::to_owned);
            if !l.pruned {
                l.pruned = true;
                self.prune_previews(&ok, &base_key);
            }
        }
        let named =
            |k: Preview, r: &Robe| k.exists(r, value).then(|| k.file_name(r, value, &base_key));
        RobeList {
            robes: ok
                .iter()
                .map(|r| {
                    let (icon, custom_icon) = self.icon_of(r, value, &base_key);
                    let colors = r.colors();
                    RobeView {
                        id: r.id().to_owned(),
                        name: r.manifest.name.clone(),
                        author: r.manifest.author.clone(),
                        bundled: r.builtin,
                        red: colors.red,
                        white: colors.white,
                        icon,
                        custom_icon,
                        banner: named(Preview::Banner, r),
                        scarf: named(Preview::Scarf, r),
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
            warnings,
            removed_bundled: self.removed_views(),
        }
    }

    /// Whether a robe id exists.
    pub fn exists(&self, id: &str) -> bool {
        self.ensure_bundled();
        self.store.get(id).is_ok()
    }

    /// Any robe can be chosen for either colour (one that changes only the other colour still
    /// brings its scarf, masks and the rest); it only has to exist.
    pub fn check_selectable(&self, id: &str) -> AppResult<()> {
        self.ensure_bundled();
        self.store.get(id)?;
        Ok(())
    }

    /// Backup status for a game build; `verify` re-checks every file (slower). With `game_dir`
    /// and no backup yet, the game's robe files are read to tell whether another robe mod is
    /// installed.
    pub fn vanilla_status(
        &self,
        game_dir: Option<&Path>,
        build_id: Option<&str>,
        verify: bool,
    ) -> VanillaStatus {
        let mut st = self.vanilla_status_only(build_id, verify);
        if let Some(build) = build_id {
            st.adopt = if robe_manager::adopt::pending(&self.adopt_root, build).is_some() {
                "saved"
            } else if !st.present
                && game_dir.is_some_and(|g| {
                    matches!(
                        robe_manager::vanilla::check_game(g, build, TrustPolicy::AllowUnknownBuild),
                        Err(robe_manager::Error::ForeignRobe(_))
                    )
                })
            {
                "possible"
            } else {
                "none"
            };
        }
        st
    }

    fn vanilla_status_only(&self, build_id: Option<&str>, verify: bool) -> VanillaStatus {
        let Some(build) = build_id else {
            return VanillaStatus {
                build_id: None,
                present: false,
                verified: false,
                dir: None,
                known_build: false,
                message: "The game build is unknown (Journey is not inside a Steam library)."
                    .into(),
                adopt: "none",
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
            adopt: "none",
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
        Ok(self.vanilla_raw(game_dir, build_id, allow_unknown)?)
    }

    fn vanilla_raw(
        &self,
        game_dir: &Path,
        build_id: Option<&str>,
        allow_unknown: bool,
    ) -> Result<VanillaData, robe_manager::Error> {
        let build = build_id.ok_or_else(|| {
            robe_manager::Error::Path(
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
            Err(e) => return Err(e),
        };
        backup.load()
    }

    /// Put the robe chosen for a colour into the game before launching (`None` = the original
    /// robe). Returns a short description of what was done.
    ///
    /// The original robe needs no backup when Zelauncher never changed this game: then nothing is
    /// read or written. Otherwise the backup is made (custom robe, first time) or used.
    pub fn apply_for_launch(
        &self,
        game_dir: &Path,
        build_id: Option<&str>,
        robe_id: Option<&str>,
        force: bool,
        allow_unknown: bool,
    ) -> Result<String, robe_manager::Error> {
        let state = robe_manager::State::read(&self.state_file);
        let robe = match robe_id {
            Some(id) => {
                self.ensure_bundled();
                Some(self.store.get(id)?)
            }
            None => None,
        };
        let has_backup = build_id.is_some_and(|b| self.vanilla_root.join(b).exists());
        if robe.is_none() && !has_backup {
            return match &state {
                None => Ok("Original robe (Zelauncher has not changed the game's textures)".into()),
                Some(s) => Err(robe_manager::Error::NotVanilla(format!(
                    "the game was updated (build {}) while a custom robe from build {} was installed; use Steam's \"Verify integrity of game files\", then launch again",
                    build_id.unwrap_or("?"),
                    s.build_id
                ))),
            };
        }
        let build = build_id.ok_or_else(|| {
            robe_manager::Error::Path(
                "the game build is unknown (Journey is not inside a Steam library)".into(),
            )
        })?;
        let v = self.vanilla_raw(game_dir, Some(build), allow_unknown)?;
        let selection = match &robe {
            Some(r) => robe_manager::Selection::Robe(r),
            None => robe_manager::Selection::Original,
        };
        let report = robe_manager::apply(game_dir, build, &v, selection, &self.state_file, force)?;
        let name = robe
            .as_ref()
            .map_or("Original robe", |r| r.manifest.name.as_str());
        Ok(if report.written.is_empty() {
            format!("{name} (already in place)")
        } else {
            format!("{name} installed ({} files written)", report.written.len())
        })
    }

    /// Keeping a hand-installed robe, step 1: save its files from the game (read-only on the game).
    /// Returns how many files were saved.
    pub fn adopt_capture(&self, game_dir: &Path, build_id: Option<&str>) -> AppResult<usize> {
        let build = build_id.ok_or_else(|| AppError("the game build is unknown".into()))?;
        if VanillaBackup::open(&self.vanilla_root, build).is_ok() {
            return Err(AppError(
                "the original textures are already backed up: add the robe with \"Add robe\" instead"
                    .into(),
            ));
        }
        let cap = robe_manager::adopt::capture(game_dir, &self.adopt_root, build)?;
        Ok(cap.manifest.files.len())
    }

    /// Step 2, once Steam has put the original files back: back them up, add the saved files as a
    /// robe and install it again. Unknown builds need `allow_unknown`.
    pub fn adopt_finish(
        &self,
        game_dir: &Path,
        build_id: Option<&str>,
        name: &str,
        allow_unknown: bool,
    ) -> AppResult<AdoptResult> {
        let build = build_id.ok_or_else(|| AppError("the game build is unknown".into()))?;
        let cap = robe_manager::adopt::pending(&self.adopt_root, build)
            .ok_or_else(|| AppError("no saved robe is waiting".into()))??;
        let vanilla = match self.vanilla_raw(game_dir, Some(build), allow_unknown) {
            Err(robe_manager::Error::ForeignRobe(e)) => {
                return Err(AppError(format!(
                    "the game's robe files are still not the original ones ({e}). In Steam: Journey → Properties → Installed Files → Verify integrity of game files, then try again"
                )));
            }
            r => r?,
        };
        let inspection = cap.inspect(&vanilla)?;
        let warnings = inspection
            .warnings()
            .into_iter()
            .chain(inspection.errors())
            .collect();
        let pixels = inspection.usable(&cap.dir)?;
        let draft = RobeDraft {
            name: name.to_owned(),
            ..Default::default()
        };
        let robe = self.store.add_from_pixels(&vanilla, &draft, &pixels)?;
        // The robe now holds the saved textures.
        cap.discard()?;
        let installed = robe_manager::apply(
            game_dir,
            build,
            &vanilla,
            robe_manager::Selection::Robe(&robe),
            &self.state_file,
            false,
        )
        .map(|r| {
            format!(
                "{} installed ({} files written)",
                robe.manifest.name,
                r.written.len()
            )
        });
        let colors = robe.colors();
        Ok(AdoptResult {
            id: robe.id().to_owned(),
            name: robe.manifest.name.clone(),
            red: colors.red,
            white: colors.white,
            warnings,
            install_error: installed.as_ref().err().map(ToString::to_string),
            installed: installed.ok(),
        })
    }

    /// Delete the saved robe files.
    pub fn adopt_discard(&self, build_id: Option<&str>) -> AppResult<()> {
        let build = build_id.ok_or_else(|| AppError("the game build is unknown".into()))?;
        if let Some(cap) = robe_manager::adopt::pending(&self.adopt_root, build) {
            match cap {
                Ok(c) => c.discard()?,
                Err(_) => std::fs::remove_dir_all(self.adopt_root.join(build))
                    .map_err(|e| AppError(e.to_string()))?,
            }
        }
        Ok(())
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
    /// `robe_value` (0–6) is the colour and tier the icon preview shows.
    pub fn import_inspect(
        &self,
        vanilla: VanillaData,
        source: ImportSource,
        robe_value: u8,
    ) -> ImportReport {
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
                &icon::render_pixels_icon(&vanilla, &inspection.pixels, robe_value),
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

    /// Delete a user robe, or remove a bundled one (see [`RobeLib::remove_bundled`]).
    pub fn delete(&self, id: &str) -> AppResult<()> {
        self.ensure_bundled();
        if self.store.get(id)?.builtin {
            return self.remove_bundled(id);
        }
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
    use robe_manager::testkit::{BUILD, Env, make_dds, phyre_header, slot, vanilla_wad};

    fn lib(env: &Env, resources: Option<PathBuf>) -> RobeLib {
        RobeLib::new(&env.p("data"), resources).unwrap()
    }

    #[test]
    fn a_hand_installed_robe_is_kept() {
        let env = Env::new();
        let lib = lib(&env, None);
        let atlas = slot("ClothPlayerAtlasRed0");
        let pristine = env.game_hashes();
        let modded = [phyre_header(atlas), make_dds(43)[128..].to_vec()].concat();
        let wad_rel = format!("game/{}", atlas.wad.rel_path());
        let vanilla_wad_bytes = std::fs::read(env.p(&wad_rel)).unwrap();
        env.write(
            &wad_rel,
            &vanilla_wad(atlas.wad, |s| (s == atlas).then(|| modded.clone())),
        );
        let status = || {
            lib.vanilla_status(Some(&env.game()), Some(BUILD), false)
                .adopt
        };
        assert_eq!(status(), "possible");
        assert!(matches!(
            lib.vanilla(&env.game(), Some(BUILD), true),
            Err(AppError(e)) if e.contains("another robe mod")
        ));

        let installed_mod = env.game_hashes();
        assert_eq!(lib.adopt_capture(&env.game(), Some(BUILD)).unwrap(), 32);
        assert_eq!(env.game_hashes(), installed_mod, "read-only on the game");
        assert_eq!(status(), "saved");
        assert!(lib.adopt_capture(&env.game(), Some(BUILD)).is_err());
        // Not verified yet: explained, and nothing is lost.
        let e = lib
            .adopt_finish(&env.game(), Some(BUILD), "My robe", true)
            .unwrap_err();
        assert!(e.0.contains("Verify integrity"), "{e}");
        assert_eq!(status(), "saved");

        // Steam puts the original wad back.
        env.write(&wad_rel, &vanilla_wad_bytes);
        assert_eq!(env.game_hashes(), pristine);
        let r = lib
            .adopt_finish(&env.game(), Some(BUILD), "My robe", true)
            .unwrap();
        assert!(r.red && !r.white, "{r:?}");
        assert!(r.installed.is_some() && r.install_error.is_none(), "{r:?}");
        // The robe is back where the game reads it (Zelauncher also updates the loose copies).
        let gz = std::fs::read(env.p(&wad_rel)).unwrap();
        let w = robe_manager::wad::Wad::from_gz(&gz).unwrap();
        assert_eq!(w.data(&atlas.member()).unwrap(), modded.as_slice());
        assert_eq!(status(), "none");
        assert!(lib.exists(&r.id));
        // "Original" still means the real original files.
        lib.restore_original(&env.game(), Some(BUILD), false)
            .unwrap();
        assert_eq!(env.game_hashes(), pristine);
    }

    #[test]
    fn import_wizard_round_trip() {
        let env = Env::new();
        let lib = lib(&env, None);
        let empty = lib.list(None, Some(BUILD), 4);
        assert!(empty.robes.is_empty());
        let st = lib.vanilla_status(None, Some(BUILD), true);
        assert!(!st.present && !st.known_build, "{st:?}");

        // Unknown build: refused until the user allows it; the game is never written.
        let before = env.game_hashes();
        assert!(lib.vanilla(&env.game(), Some(BUILD), false).is_err());
        assert!(lib.vanilla(&env.game(), None, true).is_err());
        let v = lib.vanilla(&env.game(), Some(BUILD), true).unwrap();
        assert!(lib.vanilla_status(None, Some(BUILD), true).verified);

        let white1 = slot("ClothPlayerAtlasWhite1");
        env.write(
            &format!("My_Robe/Textures/Bin/{}", white1.file),
            // 43: not a fill the fake game uses (7 × slot index), so it differs from every original.
            &make_dds(43),
        );
        env.write("My_Robe/Textures/Bin/Other.dds", &make_dds(1));
        let report = lib.import_inspect(v, ImportSource::Folder(env.p("My_Robe")), 4);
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

        let list = lib.list(None, Some(BUILD), 4);
        assert_eq!(list.robes.len(), 1);
        let r = &list.robes[0];
        assert!(r.custom_icon && !r.bundled && r.textures == 1);
        assert!(r.white && !r.red);
        // The user's picture is served as it is; names of other robes or kinds are refused.
        assert_eq!(lib.preview(&r.icon).unwrap().0, "image/png");
        for bad in [
            "",
            "../x.png",
            "icon-nope-4-0123456789abcdef.png",
            "custom-nope-1x2.png",
        ] {
            assert!(lib.preview(bad).is_none(), "{bad}");
        }
        assert_eq!(
            r.icon,
            lib.list(None, Some(BUILD), 0).robes[0].icon,
            "the user's picture is used for every tier"
        );
        // Any robe can be chosen for either colour.
        assert!(lib.check_selectable(&id).is_ok());
        assert!(lib.check_selectable("no-such-robe").is_err());
        assert_eq!(r.author.as_deref(), Some("Me"));
        lib.reset_icon(&id).unwrap();
        let icon = |v: u8| {
            let name = lib.list(None, Some(BUILD), v).robes[0].icon.clone();
            lib.preview(&name).unwrap().1
        };
        assert!(!lib.list(None, Some(BUILD), 4).robes[0].custom_icon);
        // It only replaces the white tier-2 atlas: other tiers show their original atlas, and the
        // red ones the original red robe (from the backup), so all differ.
        let all: std::collections::BTreeSet<Vec<u8>> = (0..7).map(icon).collect();
        assert_eq!(all.len(), 7);
        // Drawn once, then served from the cache folder.
        let cached = std::fs::read_dir(env.p("data/cache/previews"))
            .unwrap()
            .count();
        assert_eq!(icon(4), icon(4), "deterministic");
        assert_eq!(
            std::fs::read_dir(env.p("data/cache/previews"))
                .unwrap()
                .count(),
            cached
        );
        // The banner shows its own atlas for white tier 2 only; other tiers keep the original.
        let banner = |v: u8| lib.list(None, Some(BUILD), v).robes[0].banner.clone();
        assert!(lib.preview(&banner(4).unwrap()).is_some());
        assert!((0..7).filter(|&v| v != 4).all(|v| banner(v).is_none()));
        assert!(
            lib.list(None, Some(BUILD), 4).robes[0].scarf.is_none(),
            "no scarf change"
        );
        lib.rename(&id, "Renamed", "").unwrap();
        assert_eq!(lib.list(None, Some(BUILD), 4).robes[0].name, "Renamed");
        lib.delete(&id).unwrap();
        assert!(!lib.exists(&id));
        assert_eq!(
            env.game_hashes(),
            before,
            "nothing in the game folder changed"
        );
    }

    #[test]
    fn launch_installs_the_robe_for_the_colour() {
        let env = Env::new();
        let lib = lib(&env, None);
        let before = env.game_hashes();
        // Original robe on a game Zelauncher never touched: no backup, nothing read or written.
        let t = lib
            .apply_for_launch(&env.game(), Some(BUILD), None, false, false)
            .unwrap();
        assert!(t.contains("has not changed"), "{t}");
        assert!(!env.p("data/vanilla").exists());

        // A white robe: unknown test build needs consent, then the backup is made and it installs.
        let v = lib.vanilla(&env.game(), Some(BUILD), true).unwrap();
        let white1 = slot("ClothPlayerAtlasWhite1");
        env.write(&format!("w/Textures/Bin/{}", white1.file), &make_dds(42));
        lib.import_inspect(v, ImportSource::Folder(env.p("w")), 4);
        let id = lib.import_commit("White Only", "").unwrap();
        let t = lib
            .apply_for_launch(&env.game(), Some(BUILD), Some(&id), false, false)
            .unwrap();
        assert!(t.starts_with("White Only installed"), "{t}");
        assert_ne!(env.game_hashes(), before);
        let t = lib
            .apply_for_launch(&env.game(), Some(BUILD), Some(&id), false, false)
            .unwrap();
        assert!(t.contains("already in place"), "{t}");
        // Back to the original robe: exact vanilla files.
        lib.apply_for_launch(&env.game(), Some(BUILD), None, false, false)
            .unwrap();
        assert_eq!(env.game_hashes(), before);
    }

    #[test]
    fn update_while_a_robe_was_installed_is_explained() {
        let env = Env::new();
        let lib = lib(&env, None);
        std::fs::create_dir_all(env.p("data")).unwrap();
        let state = robe_manager::State {
            key: "robe:x".into(),
            robe_id: Some("x".into()),
            build_id: "old".into(),
            files: Default::default(),
            modified: Default::default(),
        };
        std::fs::write(
            env.p("data/robe_state.json"),
            serde_json::to_vec(&state).unwrap(),
        )
        .unwrap();
        let e = lib
            .apply_for_launch(&env.game(), Some(BUILD), None, false, false)
            .unwrap_err();
        assert!(e.to_string().contains("Verify integrity"), "{e}");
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
    fn bundled_robes_can_be_removed_and_restored() {
        let env = Env::new();
        let lib = lib(&env, Some(env.p("nowhere")));
        // A bundled robe as unpacked in the cache.
        let v = lib.vanilla(&env.game(), Some(BUILD), true).unwrap();
        let white1 = slot("ClothPlayerAtlasWhite1");
        env.write(&format!("w/Textures/Bin/{}", white1.file), &make_dds(42));
        let src = RobeStore::new(&env.p("src-b"), &env.p("src-u"), &env.p("data/vanilla")).unwrap();
        let (robe, _) = src
            .add_from_mod_folder(
                &v,
                &env.p("w"),
                &RobeDraft {
                    name: "Shipped".into(),
                    ..Default::default()
                },
            )
            .unwrap();
        std::fs::create_dir_all(env.p("data/bundled_robes")).unwrap();
        std::fs::rename(&robe.dir, env.p("data/bundled_robes/shipped")).unwrap();
        let listed = lib.list(None, Some(BUILD), 4);
        assert!(listed.robes[0].bundled && listed.removed_bundled.is_empty());

        lib.delete("shipped").unwrap();
        assert!(!env.p("data/bundled_robes/shipped").exists());
        assert!(lib.list(None, Some(BUILD), 4).robes.is_empty());
        assert!(!lib.exists("shipped"));
        assert_eq!(lib.removed_bundled(), vec!["shipped".to_owned()]);
        lib.restore_bundled().unwrap();
        assert!(lib.removed_bundled().is_empty());
        assert!(!env.p("data/bundled_robes_removed.json").exists());
    }

    #[test]
    fn missing_resources_are_fine() {
        let env = Env::new();
        let lib = lib(&env, Some(env.p("nowhere")));
        assert!(lib.ensure_bundled().is_empty());
        assert!(lib.list(None, None, 0).robes.is_empty());
        assert!(!lib.vanilla_status(None, None, false).present);
    }
}
