//! Zelauncher_v2 desktop shell (Tauri v2).
//!
//! Logic lives in the `save_engine`, `steam_manager` and `robe_manager` crates and in
//! [`service`]; [`commands`] only adapts it to the UI.
//!
//! Save editor UI, styling and save-format research: arckoor's JourneySaveParserHtml (GPL-3.0).

#![forbid(unsafe_code)]

pub mod background;
pub mod commands;
pub mod config;
pub mod dirs;
pub mod launch;
pub mod robes;
pub mod saves;
pub mod service;

/// Names of all commands, shared by `build.rs` (permissions) and the handler.
pub const COMMANDS: &[&str] = &[
    "app_info",
    "get_state",
    "detect",
    "check_game_dir",
    "check_save_dir",
    "pick_game_dir",
    "pick_save_dir",
    "complete_setup",
    "set_game_dir",
    "account_add",
    "account_update",
    "account_remove",
    "account_select",
    "set_preferences",
    "background_get",
    "background_pick",
    "background_clear",
    "levels",
    "export_save",
    "robes_list",
    "robe_select",
    "robe_import_pick",
    "robe_import_icon",
    "robe_import_commit",
    "robe_import_cancel",
    "robe_set_icon",
    "robe_reset_icon",
    "robe_rename",
    "robe_delete",
    "robes_restore_bundled",
    "vanilla_status",
    "adopt_capture",
    "adopt_finish",
    "adopt_discard",
    "vanilla_backup",
    "vanilla_restore",
    "window_minimize",
    "window_toggle_maximize",
    "window_close",
    "window_drag",
    "launch_check",
    "launch_robe",
    "launch_save",
    "launch_start",
    "save_backups_list",
    "save_backup_restore",
];

/// `<repo>/resources/robes` when running from `<repo>/target/<profile>/`.
fn dev_resources() -> Option<std::path::PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let profile_dir = exe.parent()?;
    let target = profile_dir.parent()?;
    (target.file_name()? == "target").then(|| target.parent().map(|r| r.join("resources/robes")))?
}

/// Start the app.
pub fn run() {
    let Some(dirs) = dirs::AppDirs::resolve(&dirs::DirEnv::from_process()) else {
        eprintln!("Zelauncher: cannot determine the settings folder (HOME / APPDATA not set)");
        std::process::exit(1);
    };
    let (config, warning) = config::Config::load(&dirs.config_file());
    let data_dir = dirs.data.clone();
    let state = commands::AppState::new(dirs, config, warning.into_iter().collect());

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(state)
        // Robe previews (`RobeLib::preview`), drawn on first request on a worker thread. Their names
        // change with their content, so the webview may keep them for good.
        .register_asynchronous_uri_scheme_protocol("zlpreview", |ctx, request, responder| {
            use tauri::Manager;
            let handle = ctx.app_handle().clone();
            let name = request.uri().path().trim_start_matches('/').to_owned();
            std::thread::spawn(move || {
                let found = handle
                    .state::<commands::Robes>()
                    .0
                    .as_ref()
                    .ok()
                    .and_then(|lib| lib.preview(&name));
                let response = match found {
                    Some((mime, bytes)) => tauri::http::Response::builder()
                        .header("Content-Type", mime)
                        .header("Cache-Control", "max-age=31536000, immutable")
                        // The robe banner is a WebGL texture, which needs CORS from this origin.
                        .header("Access-Control-Allow-Origin", "*")
                        .body(bytes),
                    None => tauri::http::Response::builder()
                        .status(404)
                        .body(Vec::new()),
                };
                if let Ok(r) = response {
                    responder.respond(r);
                }
            });
        })
        .setup(move |app| {
            use tauri::Manager;
            // Installed apps: the bundle's resource folder. Development builds run from
            // `<repo>/target/<profile>/`, where Tauri's resource copy is not reliable, so they read
            // `<repo>/resources/robes` (worked out from the executable, so no build path is embedded).
            let dev = dev_resources().unwrap_or_default();
            let resources = app
                .path()
                .resource_dir()
                .ok()
                .map(|d| d.join("robes"))
                .filter(|d| d.is_dir())
                .or_else(|| (!dev.as_os_str().is_empty() && dev.is_dir()).then_some(dev));
            let lib = robes::RobeLib::new(&data_dir, resources).map_err(|e| e.0);
            app.manage(commands::Robes(lib));
            // On Linux the window is created without the native title bar (`tauri.linux.conf.json`);
            // the UI draws its own. Turning it off here as well covers window managers that
            // restore decorations.
            if commands::CUSTOM_TITLEBAR
                && let Some(w) = app.get_webview_window("main")
            {
                let _ = w.set_decorations(false);
            }
            // Unpack the bundled robes in the background so the robe screen opens quickly.
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                if let Ok(lib) = &handle.state::<commands::Robes>().0 {
                    lib.ensure_bundled();
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_info,
            commands::get_state,
            commands::detect,
            commands::check_game_dir,
            commands::check_save_dir,
            commands::pick_game_dir,
            commands::pick_save_dir,
            commands::complete_setup,
            commands::set_game_dir,
            commands::account_add,
            commands::account_update,
            commands::account_remove,
            commands::account_select,
            commands::set_preferences,
            commands::background_get,
            commands::background_pick,
            commands::background_clear,
            commands::levels,
            commands::export_save,
            commands::robes_list,
            commands::robe_select,
            commands::robe_import_pick,
            commands::robe_import_icon,
            commands::robe_import_commit,
            commands::robe_import_cancel,
            commands::robe_set_icon,
            commands::robe_reset_icon,
            commands::robe_rename,
            commands::robe_delete,
            commands::robes_restore_bundled,
            commands::vanilla_status,
            commands::adopt_capture,
            commands::adopt_finish,
            commands::adopt_discard,
            commands::vanilla_backup,
            commands::vanilla_restore,
            commands::window_minimize,
            commands::window_toggle_maximize,
            commands::window_close,
            commands::window_drag,
            commands::launch_check,
            commands::launch_robe,
            commands::launch_save,
            commands::launch_start,
            commands::save_backups_list,
            commands::save_backup_restore,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Zelauncher");
}

#[cfg(test)]
mod tests {
    use super::COMMANDS;

    /// `build.rs`, the handler list, and the capability file must name the same commands, and the
    /// capability must grant nothing else (no core or plugin APIs).
    #[test]
    fn command_lists_agree() {
        let build_rs = include_str!("../build.rs");
        let lib_rs = include_str!("lib.rs");
        let cap: serde_json::Value =
            serde_json::from_str(include_str!("../capabilities/default.json")).unwrap();
        let perms: Vec<String> = cap["permissions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p.as_str().unwrap().to_owned())
            .collect();
        let expected: Vec<String> = COMMANDS
            .iter()
            .map(|c| format!("allow-{}", c.replace('_', "-")))
            .collect();
        assert_eq!(perms, expected);
        assert_eq!(cap["windows"], serde_json::json!(["main"]));
        for c in COMMANDS {
            assert!(build_rs.contains(&format!("\"{c}\"")), "build.rs lacks {c}");
            assert!(
                lib_rs.contains(&format!("commands::{c},")),
                "handler lacks {c}"
            );
        }
        // Same names, same order, nothing extra.
        let listed = |src: &str, open: &str| -> Vec<String> {
            let body = &src[src.find(open).unwrap() + open.len()..];
            body[..body.find(']').unwrap()]
                .split(',')
                .map(|t| {
                    t.trim()
                        .trim_matches('"')
                        .trim_start_matches("commands::")
                        .to_owned()
                })
                .filter(|t| !t.is_empty())
                .collect()
        };
        let names: Vec<String> = COMMANDS.iter().map(|c| (*c).to_owned()).collect();
        assert_eq!(listed(build_rs, "const COMMANDS: &[&str] = &["), names);
        assert_eq!(listed(lib_rs, "generate_handler!["), names);
    }

    #[test]
    fn csp_is_strict() {
        let conf: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let sec = &conf["app"]["security"];
        let csp = sec["csp"].as_str().unwrap();
        for bad in ["unsafe-inline", "unsafe-eval", "http:", "https:", "*"] {
            let found = csp
                .split([';', ' '])
                .any(|t| t.trim_matches('\'') == bad.trim_matches('\'') || t == bad);
            assert!(!found, "production CSP allows {bad}");
        }
        assert!(csp.contains("script-src 'self'"));
        assert_eq!(sec["freezePrototype"], true);
        assert_eq!(conf["app"]["withGlobalTauri"], false);
    }
}
