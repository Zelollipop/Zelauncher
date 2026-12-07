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

use crate::config::{Config, LevelArt, SaveChoice, SaveMode};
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
    level_art: Option<LevelArt>,
    save_mode: Option<SaveMode>,
    save: Option<SaveChoice>,
}

#[tauri::command]
pub fn app_info(state: State<'_, AppState>) -> AppInfo {
    AppInfo {
        name: "Zelauncher",
        version: env!("CARGO_PKG_VERSION"),
        license: env!("CARGO_PKG_LICENSE"),
        config_dir: state.dirs.config.clone(),
        data_dir: state.dirs.data.clone(),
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
            if let Some(a) = prefs.level_art {
                c.level_art = a;
            }
            if let Some(m) = prefs.save_mode {
                c.save_mode = m;
            }
            Ok(())
        })
        .map(|(_, c)| c)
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
