// Every command must be explicitly allowed in `capabilities/default.json`.
// Keep this list in sync with `COMMANDS` in src/lib.rs (checked by a unit test).
const COMMANDS: &[&str] = &[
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

fn main() {
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(COMMANDS)),
    )
    .expect("tauri build script");
}
