//! Zelauncher_v2 desktop shell (Tauri v2).
//!
//! Logic lives in the `save_engine`, `steam_manager` and `robe_manager` crates and in
//! [`service`]; [`commands`] only adapts it to the UI.
//!
//! Save editor UI, styling and save-format research: arckoor's JourneySaveParserHtml (GPL-3.0).

#![forbid(unsafe_code)]

pub mod commands;
pub mod config;
pub mod dirs;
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
    "levels",
    "export_save",
];

/// Start the app.
pub fn run() {
    let Some(dirs) = dirs::AppDirs::resolve(&dirs::DirEnv::from_process()) else {
        eprintln!("Zelauncher: cannot determine the settings folder (HOME / APPDATA not set)");
        std::process::exit(1);
    };
    let (config, warning) = config::Config::load(&dirs.config_file());
    let state = commands::AppState::new(dirs, config, warning.into_iter().collect());

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(state)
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
            commands::levels,
            commands::export_save,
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
