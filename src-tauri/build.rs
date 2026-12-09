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

fn main() {
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(COMMANDS)),
    )
    .expect("tauri build script");
}
