//! Tauri commands: thin wrappers around [`crate::service`].
//!
//! Every file and folder dialog is opened here, on the Rust side, so the UI never supplies a path
//! that is written to. Paths typed by the user are only *checked* (read-only) until a command
//! re-validates and stores them.

use std::path::PathBuf;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

use crate::config::{Config, SaveChoice, SaveMode, Theme};
use crate::dirs::AppDirs;
use crate::service::{self, AppError, AppResult, DetectionView, DirCheck, LevelInfo};

/// Shared state.
pub struct AppState {
    dirs: AppDirs,
    config: Mutex<Config>,
    warnings: Mutex<Vec<String>>,
}

impl AppState {
    /// Create with a loaded config and load warnings.
    pub fn new(dirs: AppDirs, config: Config, warnings: Vec<String>) -> AppState {
        AppState {
            dirs,
            config: Mutex::new(config),
            warnings: Mutex::new(warnings),
        }
    }

    fn config(&self) -> Config {
        self.config.lock().expect("config lock").clone()
    }

    /// Apply `f` to a copy, persist it atomically, then publish it. On error nothing changes.
    fn update<T>(&self, f: impl FnOnce(&mut Config) -> AppResult<T>) -> AppResult<(T, Config)> {
        let mut guard = self.config.lock().expect("config lock");
        let mut next = guard.clone();
        let out = f(&mut next)?;
        if next != *guard {
            next.save(&self.dirs.config_file())
                .map_err(|e| AppError(format!("could not save settings: {e}")))?;
            *guard = next.clone();
        }
        Ok((out, next))
    }
}

/// Startup snapshot for the UI.
#[derive(Serialize)]
pub struct StateView {
    config: Config,
    warnings: Vec<String>,
    setup_needed: bool,
}

/// Static app information for About / Settings.
#[derive(Serialize)]
pub struct AppInfo {
    name: &'static str,
    version: &'static str,
    license: &'static str,
    config_dir: PathBuf,
    data_dir: PathBuf,
    /// The UI draws the title bar (the native one is turned off).
    custom_titlebar: bool,
}

/// Result of detection.
#[derive(Serialize)]
pub struct DetectResult {
    detection: DetectionView,
    config: Config,
}

/// Result of an export.
#[derive(Serialize)]
pub struct ExportResult {
    path: PathBuf,
    scarf_reachable: bool,
}

/// Changes to simple preferences (absent fields are left as they are).
#[derive(Deserialize)]
pub struct Preferences {
    save_mode: Option<SaveMode>,
    save: Option<SaveChoice>,
    theme: Option<Theme>,
    /// Turning the user's picture back on only works while it exists.
    custom_background: Option<bool>,
}

#[tauri::command]
pub fn app_info(state: State<'_, AppState>) -> AppInfo {
    AppInfo {
        name: "Zelauncher 2.0",
        version: env!("CARGO_PKG_VERSION"),
        license: env!("CARGO_PKG_LICENSE"),
        config_dir: state.dirs.config.clone(),
        data_dir: state.dirs.data.clone(),
        custom_titlebar: CUSTOM_TITLEBAR,
    }
}

#[tauri::command]
pub fn get_state(state: State<'_, AppState>) -> StateView {
    let config = state.config();
    let warnings = std::mem::take(&mut *state.warnings.lock().expect("warnings lock"));
    StateView {
        setup_needed: !config.setup_complete,
        config,
        warnings,
    }
}

#[tauri::command]
pub async fn detect(state: State<'_, AppState>) -> AppResult<DetectResult> {
    let env = steam_manager::HostEnv::detect();
    let detection = service::detection_view(&steam_manager::detect(&env));
    let (_, config) = state.update(|c| {
        service::sync_accounts(c, &detection);
        Ok(())
    })?;
    Ok(DetectResult { detection, config })
}

#[tauri::command]
pub fn check_game_dir(path: PathBuf) -> DirCheck {
    service::check_game_dir(&path)
}

#[tauri::command]
pub fn check_save_dir(path: PathBuf) -> DirCheck {
    service::check_save_dir(&path)
}

fn pick_folder(app: &AppHandle, title: &str) -> Option<PathBuf> {
    app.dialog()
        .file()
        .set_title(title)
        .blocking_pick_folder()
        .and_then(|p| p.into_path().ok())
}

#[tauri::command]
pub async fn pick_game_dir(app: AppHandle) -> Option<DirCheck> {
    pick_folder(&app, "Choose the Journey folder").map(|p| service::check_game_dir(&p))
}

#[tauri::command]
pub async fn pick_save_dir(app: AppHandle) -> Option<DirCheck> {
    pick_folder(&app, "Choose a Journey save folder").map(|p| service::check_save_dir(&p))
}

#[tauri::command]
pub fn complete_setup(state: State<'_, AppState>, game_dir: PathBuf) -> AppResult<Config> {
    state
        .update(|c| service::complete_setup(c, &game_dir))
        .map(|(_, c)| c)
}

#[tauri::command]
pub fn set_game_dir(state: State<'_, AppState>, game_dir: PathBuf) -> AppResult<Config> {
    state
        .update(|c| {
            let check = service::check_game_dir(&game_dir);
            if !check.ok {
                return Err(AppError(check.message));
            }
            c.game_dir = Some(check.path);
            Ok(())
        })
        .map(|(_, c)| c)
}

#[tauri::command]
pub fn account_add(
    state: State<'_, AppState>,
    label: String,
    save_dirs: Vec<PathBuf>,
) -> AppResult<Config> {
    state
        .update(|c| service::add_account(c, &label, &save_dirs))
        .map(|(_, c)| c)
}

#[tauri::command]
pub fn account_update(
    state: State<'_, AppState>,
    id: String,
    label: Option<String>,
    save_dirs: Option<Vec<PathBuf>>,
) -> AppResult<Config> {
    state
        .update(|c| service::update_account(c, &id, label.as_deref(), save_dirs.as_deref()))
        .map(|(_, c)| c)
}

#[tauri::command]
pub fn account_remove(state: State<'_, AppState>, id: String) -> AppResult<Config> {
    state
        .update(|c| service::remove_account(c, &id))
        .map(|(_, c)| c)
}

#[tauri::command]
pub fn account_select(state: State<'_, AppState>, id: String) -> AppResult<Config> {
    state
        .update(|c| service::set_active_account(c, &id))
        .map(|(_, c)| c)
}

#[tauri::command]
pub fn set_preferences(state: State<'_, AppState>, prefs: Preferences) -> AppResult<Config> {
    state
        .update(|c| {
            if let Some(s) = prefs.save {
                s.to_config()?;
                c.save = s;
            }
            if let Some(m) = prefs.save_mode {
                c.save_mode = m;
            }
            if let Some(t) = prefs.theme {
                c.theme = t;
            }
            if let Some(b) = prefs.custom_background {
                if b && !state.dirs.background().is_file() {
                    return Err(AppError("choose a picture first".into()));
                }
                c.custom_background = b;
            }
            Ok(())
        })
        .map(|(_, c)| c)
}

/// The user's background picture as a data URL, if one is stored.
#[tauri::command]
pub async fn background_get(state: State<'_, AppState>) -> AppResult<Option<String>> {
    Ok(crate::background::load(&state.dirs.background()))
}

/// Choose a background picture (copied into the data folder) and show it. `None` = cancelled.
#[tauri::command]
pub async fn background_pick(
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<Option<Config>> {
    let Some(path) = app
        .dialog()
        .file()
        .set_title("Choose a background picture (PNG, JPEG or WebP)")
        .add_filter(
            "Pictures",
            &["png", "jpg", "jpeg", "webp", "PNG", "JPG", "JPEG", "WEBP"],
        )
        .blocking_pick_file()
        .and_then(|p| p.into_path().ok())
    else {
        return Ok(None);
    };
    crate::background::import(&path, &state.dirs.background())?;
    state
        .update(|c| {
            c.custom_background = true;
            Ok(())
        })
        .map(|(_, c)| Some(c))
}

/// Delete the background picture and go back to the Journey art.
#[tauri::command]
pub fn background_clear(state: State<'_, AppState>) -> AppResult<Config> {
    let (_, c) = state.update(|c| {
        c.custom_background = false;
        Ok(())
    })?;
    crate::background::remove(&state.dirs.background())?;
    Ok(c)
}

#[tauri::command]
pub fn levels() -> Vec<LevelInfo> {
    service::levels()
}

#[tauri::command]
pub async fn export_save(
    app: AppHandle,
    state: State<'_, AppState>,
    save: SaveChoice,
) -> AppResult<Option<ExportResult>> {
    let generated = service::generate(save, &state.config())?;
    let Some(path) = app
        .dialog()
        .file()
        .set_title("Export SAVE.BIN")
        .set_file_name("SAVE.BIN")
        .add_filter("Journey save", &["BIN", "bin"])
        .blocking_save_file()
        .and_then(|p| p.into_path().ok())
    else {
        return Ok(None);
    };
    if path.is_dir() {
        return Err(AppError(format!("{} is a folder", path.display())));
    }
    safe_fs::atomic_write(&path, &generated.bytes)
        .map_err(|e| AppError(format!("{}: {e}", path.display())))?;
    Ok(Some(ExportResult {
        path,
        scarf_reachable: generated.scarf_reachable,
    }))
}

// ---- Robes ----

use crate::robes::{AdoptResult, ImportReport, ImportSource, RobeLib, RobeList, VanillaStatus};

/// The robe library, or why it could not be opened.
pub struct Robes(pub Result<RobeLib, String>);

impl Robes {
    fn lib(&self) -> AppResult<&RobeLib> {
        self.0.as_ref().map_err(|e| AppError(e.clone()))
    }
}

fn game(config: &Config) -> AppResult<(PathBuf, Option<String>)> {
    let dir = config
        .game_dir
        .clone()
        .ok_or_else(|| AppError("choose the Journey folder in Settings first".into()))?;
    let build = steam_manager::game_build_id(&dir);
    Ok((dir, build))
}

#[tauri::command]
pub async fn robes_list(
    state: State<'_, AppState>,
    robes: State<'_, Robes>,
    robe: u8,
) -> AppResult<RobeList> {
    let game_dir = state.config().game_dir;
    let build = game_dir.as_deref().and_then(steam_manager::game_build_id);
    Ok(robes
        .lib()?
        .list(game_dir.as_deref(), build.as_deref(), robe))
}

/// Choose the robe used with the red (`color == "red"`) or white robe; `None` = the original.
#[tauri::command]
pub fn robe_select(
    state: State<'_, AppState>,
    robes: State<'_, Robes>,
    color: String,
    id: Option<String>,
) -> AppResult<Config> {
    let white = match color.as_str() {
        "red" => false,
        "white" => true,
        _ => return Err(AppError(format!("unknown robe colour {color:?}"))),
    };
    if let Some(id) = &id {
        robes.lib()?.check_selectable(id)?;
    }
    state
        .update(|c| {
            *if white {
                &mut c.robe_white
            } else {
                &mut c.robe_red
            } = id;
            Ok(())
        })
        .map(|(_, c)| c)
}

/// `kind`: `folder` (a mod folder) or `files` (loose .dds textures).
#[tauri::command]
pub async fn robe_import_pick(
    app: AppHandle,
    state: State<'_, AppState>,
    robes: State<'_, Robes>,
    kind: String,
    robe: u8,
    allow_unknown: bool,
) -> AppResult<Option<ImportReport>> {
    let lib = robes.lib()?;
    let (game_dir, build) = game(&state.config())?;
    let dialog = app.dialog().file();
    let source = match kind.as_str() {
        "folder" => dialog
            .set_title("Choose a robe mod folder")
            .blocking_pick_folder()
            .and_then(|p| p.into_path().ok())
            .map(ImportSource::Folder),
        "files" => dialog
            .set_title("Choose robe textures (.dds)")
            .add_filter("DDS textures", &["dds", "DDS"])
            .blocking_pick_files()
            .map(|v| {
                v.into_iter()
                    .filter_map(|p| p.into_path().ok())
                    .collect::<Vec<_>>()
            })
            .filter(|v| !v.is_empty())
            .map(ImportSource::Files),
        _ => return Err(AppError(format!("unknown import kind {kind:?}"))),
    };
    let Some(source) = source else {
        return Ok(None);
    };
    let vanilla = lib.vanilla(&game_dir, build.as_deref(), allow_unknown)?;
    Ok(Some(lib.import_inspect(vanilla, source, robe)))
}

fn pick_picture(app: &AppHandle) -> Option<PathBuf> {
    app.dialog()
        .file()
        .set_title("Choose a square picture (PNG, JPEG or WebP)")
        .add_filter(
            "Pictures",
            &["png", "jpg", "jpeg", "webp", "PNG", "JPG", "JPEG", "WEBP"],
        )
        .blocking_pick_file()
        .and_then(|p| p.into_path().ok())
}

/// Choose (or with `clear`, drop) the picture for the robe being imported. Returns its data URL,
/// or `None` when cleared or cancelled.
#[tauri::command]
pub async fn robe_import_icon(
    app: AppHandle,
    robes: State<'_, Robes>,
    clear: bool,
) -> AppResult<Option<String>> {
    let lib = robes.lib()?;
    if clear {
        return lib.import_set_icon(None);
    }
    let Some(path) = pick_picture(&app) else {
        return Ok(None);
    };
    lib.import_set_icon(Some(crate::robes::read_picture(&path)?))
}

#[tauri::command]
pub async fn robe_import_commit(
    robes: State<'_, Robes>,
    name: String,
    author: String,
) -> AppResult<String> {
    robes.lib()?.import_commit(&name, &author)
}

#[tauri::command]
pub fn robe_import_cancel(robes: State<'_, Robes>) -> AppResult<()> {
    robes.lib()?.import_cancel();
    Ok(())
}

/// Returns `false` when the dialog was cancelled.
#[tauri::command]
pub async fn robe_set_icon(app: AppHandle, robes: State<'_, Robes>, id: String) -> AppResult<bool> {
    let lib = robes.lib()?;
    let Some(path) = pick_picture(&app) else {
        return Ok(false);
    };
    lib.set_icon(&id, &crate::robes::read_picture(&path)?)?;
    Ok(true)
}

#[tauri::command]
pub fn robe_reset_icon(robes: State<'_, Robes>, id: String) -> AppResult<()> {
    robes.lib()?.reset_icon(&id)
}

#[tauri::command]
pub fn robe_rename(
    robes: State<'_, Robes>,
    id: String,
    name: String,
    author: String,
) -> AppResult<()> {
    robes.lib()?.rename(&id, &name, &author)
}

#[tauri::command]
pub fn robe_delete(
    state: State<'_, AppState>,
    robes: State<'_, Robes>,
    id: String,
) -> AppResult<Config> {
    robes.lib()?.delete(&id)?;
    state
        .update(|c| {
            for r in [&mut c.robe_red, &mut c.robe_white] {
                if r.as_deref() == Some(id.as_str()) {
                    *r = None;
                }
            }
            Ok(())
        })
        .map(|(_, c)| c)
}

#[tauri::command]
pub fn robes_restore_bundled(robes: State<'_, Robes>) -> AppResult<()> {
    robes.lib()?.restore_bundled()
}

#[tauri::command]
pub async fn vanilla_status(
    state: State<'_, AppState>,
    robes: State<'_, Robes>,
    verify: bool,
) -> AppResult<VanillaStatus> {
    let game_dir = state.config().game_dir;
    let build = game_dir.as_deref().and_then(steam_manager::game_build_id);
    Ok(robes
        .lib()?
        .vanilla_status(game_dir.as_deref(), build.as_deref(), verify))
}

/// Back up the original textures now (read-only on the game). Unknown builds need `allow_unknown`.
#[tauri::command]
pub async fn vanilla_backup(
    state: State<'_, AppState>,
    robes: State<'_, Robes>,
    allow_unknown: bool,
) -> AppResult<VanillaStatus> {
    let lib = robes.lib()?;
    let (game_dir, build) = game(&state.config())?;
    lib.vanilla(&game_dir, build.as_deref(), allow_unknown)?;
    Ok(lib.vanilla_status(Some(&game_dir), build.as_deref(), false))
}

/// Keeping a robe mod installed by hand, step 1: save its files (read-only on the game).
#[tauri::command]
pub async fn adopt_capture(
    state: State<'_, AppState>,
    robes: State<'_, Robes>,
) -> AppResult<VanillaStatus> {
    let lib = robes.lib()?;
    let (game_dir, build) = game(&state.config())?;
    lib.adopt_capture(&game_dir, build.as_deref())?;
    Ok(lib.vanilla_status(Some(&game_dir), build.as_deref(), false))
}

/// Step 2, after Steam's "Verify integrity of game files": back up the originals, add the saved
/// robe and install it again (the robe chosen for launching is not changed).
#[tauri::command]
pub async fn adopt_finish(
    state: State<'_, AppState>,
    robes: State<'_, Robes>,
    name: String,
    allow_unknown: bool,
) -> AppResult<AdoptResult> {
    if running() {
        return Err(AppError("Journey is running: close it first.".into()));
    }
    let lib = robes.lib()?;
    let (game_dir, build) = game(&state.config())?;
    lib.adopt_finish(&game_dir, build.as_deref(), &name, allow_unknown)
}

/// Delete the saved robe files.
#[tauri::command]
pub async fn adopt_discard(
    state: State<'_, AppState>,
    robes: State<'_, Robes>,
) -> AppResult<VanillaStatus> {
    let lib = robes.lib()?;
    let (game_dir, build) = game(&state.config())?;
    lib.adopt_discard(build.as_deref())?;
    Ok(lib.vanilla_status(Some(&game_dir), build.as_deref(), false))
}

/// Put the original textures back into the game folder. Returns the number of files written.
#[tauri::command]
pub async fn vanilla_restore(
    state: State<'_, AppState>,
    robes: State<'_, Robes>,
    force: bool,
) -> AppResult<usize> {
    let (game_dir, build) = game(&state.config())?;
    robes
        .lib()?
        .restore_original(&game_dir, build.as_deref(), force)
}

// ---- Window (the slim title bar drawn by the UI on Linux) ----

/// Linux draws its own slim title bar: the GTK one is tall and does not match the app.
pub const CUSTOM_TITLEBAR: bool = cfg!(target_os = "linux");

#[tauri::command]
pub fn window_minimize(window: tauri::WebviewWindow) -> AppResult<()> {
    window.minimize().map_err(|e| AppError(e.to_string()))
}

#[tauri::command]
pub fn window_toggle_maximize(window: tauri::WebviewWindow) -> AppResult<()> {
    let r = if window.is_maximized().unwrap_or(false) {
        window.unmaximize()
    } else {
        window.maximize()
    };
    r.map_err(|e| AppError(e.to_string()))
}

#[tauri::command]
pub fn window_close(window: tauri::WebviewWindow) -> AppResult<()> {
    window.close().map_err(|e| AppError(e.to_string()))
}

/// Start moving the window (called on mouse-down in the title bar).
#[tauri::command]
pub fn window_drag(window: tauri::WebviewWindow) -> AppResult<()> {
    window.start_dragging().map_err(|e| AppError(e.to_string()))
}

// ---- Launch: the UI runs these in order and shows each result ----

use crate::launch::{self as pipeline, StepResult};

fn running() -> bool {
    steam_manager::is_journey_running(&steam_manager::HostEnv::detect())
}

/// Step 1: game folder, Steam, Journey not running, Steam's account.
#[tauri::command]
pub async fn launch_check(
    state: State<'_, AppState>,
    ignore_account: bool,
) -> AppResult<StepResult> {
    let env = steam_manager::HostEnv::detect();
    let d = steam_manager::detect(&env);
    let running = steam_manager::is_journey_running(&env);
    Ok(pipeline::check(
        &state.config(),
        &d,
        running,
        ignore_account,
    ))
}

/// Step 2: the robe chosen for the colour of `save`, or the original.
#[tauri::command]
pub async fn launch_robe(
    state: State<'_, AppState>,
    robes: State<'_, Robes>,
    save: SaveChoice,
    force: bool,
    allow_unknown: bool,
) -> AppResult<StepResult> {
    if running() {
        return Ok(StepResult::failed("Journey is running: close it first."));
    }
    let lib = robes.lib()?;
    let cfg = state.config();
    let (game_dir, build) = game(&cfg)?;
    let white = save.to_config()?.robe.color() == save_engine::RobeColor::White;
    let robe = if white {
        &cfg.robe_white
    } else {
        &cfg.robe_red
    };
    Ok(
        match lib.apply_for_launch(
            &game_dir,
            build.as_deref(),
            robe.as_deref(),
            force,
            allow_unknown,
        ) {
            Ok(text) => StepResult::ok(text),
            Err(e) => pipeline::robe_error(&e),
        },
    )
}

/// Step 3: write `save` into the account's save folders (backing up what was there).
#[tauri::command]
pub async fn launch_save(state: State<'_, AppState>, save: SaveChoice) -> AppResult<StepResult> {
    if running() {
        return Ok(StepResult::failed("Journey is running: close it first."));
    }
    let cfg = state.config();
    let Some((id, dirs)) = pipeline::save_target(&cfg) else {
        return Ok(StepResult::failed("Choose the account to play on first."));
    };
    let label = cfg.active().map(|a| a.label.clone()).unwrap_or_default();
    let generated = service::generate(save, &cfg)?;
    let backups = crate::saves::Backups::new(&state.dirs.save_backups(), &id)?;
    Ok(match backups.write_save(&dirs, &generated.bytes) {
        Ok(w) => {
            let mut detail = pipeline::saved_detail(&label, &w);
            if !generated.scarf_reachable {
                detail.push_str(" (scarf longer than possible at this level start)");
            }
            StepResult::ok(detail)
        }
        Err(e) => StepResult::failed(e.0),
    })
}

/// Step 4: start Journey through Steam.
#[tauri::command]
pub async fn launch_start() -> AppResult<StepResult> {
    let env = steam_manager::HostEnv::detect();
    let d = steam_manager::detect(&env);
    let Some(install) = d.install else {
        return Ok(StepResult::failed("Steam was not found."));
    };
    let plan = steam_manager::launch_plan(&env, &install, None);
    Ok(match steam_manager::launch(&plan) {
        Ok(c) => StepResult::ok(format!("Started through {}", c.program.display())),
        Err(e) => StepResult::failed(e.to_string()),
    })
}

/// One account's save backups.
#[derive(Serialize)]
pub struct AccountBackups {
    account_id: String,
    label: String,
    backups: Vec<crate::saves::BackupView>,
}

#[tauri::command]
pub fn save_backups_list(state: State<'_, AppState>) -> AppResult<Vec<AccountBackups>> {
    let cfg = state.config();
    cfg.accounts
        .iter()
        .map(|a| {
            Ok(AccountBackups {
                account_id: a.id.clone(),
                label: a.label.clone(),
                backups: crate::saves::Backups::new(&state.dirs.save_backups(), &a.id)?.views(),
            })
        })
        .collect()
}

/// Put a backed-up save back into the account's save folders (the current save is backed up first).
#[tauri::command]
pub async fn save_backup_restore(
    state: State<'_, AppState>,
    account_id: String,
    name: String,
) -> AppResult<String> {
    if running() {
        return Err(AppError("Journey is running: close it first.".into()));
    }
    let cfg = state.config();
    let account = cfg
        .accounts
        .iter()
        .find(|a| a.id == account_id)
        .ok_or_else(|| AppError(format!("no account {account_id:?}")))?;
    let backups = crate::saves::Backups::new(&state.dirs.save_backups(), &account.id)?;
    let bytes = backups.read(&name)?;
    save_engine::validate(&bytes)
        .map_err(|e| AppError(format!("the backup is not a valid save: {e}")))?;
    let w = backups.write_save(&account.save_dirs, &bytes)?;
    Ok(pipeline::saved_detail(&account.label, &w))
}
