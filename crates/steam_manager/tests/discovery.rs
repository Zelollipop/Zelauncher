//! Steam / game / library discovery against fake directory trees.

mod common;

use common::Fake;
use steam_manager::{InstallKind, detect, find_game, find_installs, libraries, validate_game_dir};

const NATIVE: &str = "home/.local/share/Steam";
const FLATPAK: &str = "home/.var/app/com.valvesoftware.Steam/.local/share/Steam";

#[cfg(unix)]
#[test]
fn native_install_is_deduplicated_through_symlinks() {
    let f = Fake::new();
    let root = f.steam_root(NATIVE);
    f.mkdir("home/.steam");
    std::os::unix::fs::symlink(&root, f.p("home/.steam/steam")).unwrap();
    std::os::unix::fs::symlink(&root, f.p("home/.steam/root")).unwrap();
    let installs = find_installs(&f.linux_env());
    assert_eq!(installs.len(), 1);
    assert_eq!(installs[0].kind, InstallKind::Native);
    assert_eq!(installs[0].root, root.canonicalize().unwrap());
}

#[test]
fn xdg_data_home_is_honoured() {
    let f = Fake::new();
    f.steam_root("xdg/Steam");
    let mut env = f.linux_env();
    env.xdg_data_home = Some(f.p("xdg"));
    assert_eq!(find_installs(&env).len(), 1);
}

#[test]
fn flatpak_and_snap_are_detected_with_their_kind() {
    let f = Fake::new();
    f.steam_root(FLATPAK);
    f.steam_root("home/snap/steam/common/.local/share/Steam");
    let kinds: Vec<_> = find_installs(&f.linux_env())
        .iter()
        .map(|i| i.kind)
        .collect();
    assert_eq!(kinds, [InstallKind::Flatpak, InstallKind::Snap]);
}

#[test]
fn directories_that_are_not_steam_roots_are_ignored() {
    let f = Fake::new();
    f.mkdir(&format!("{NATIVE}/steamapps")); // no userdata/ or config/
    assert!(find_installs(&f.linux_env()).is_empty());
}

#[test]
fn game_in_secondary_library_is_found_even_if_missing_from_apps_list() {
    let f = Fake::new();
    f.steam_root(NATIVE);
    let lib2 = f
        .mkdir("games/SteamLibrary/steamapps")
        .parent()
        .unwrap()
        .to_path_buf();
    f.game("games/SteamLibrary", "Journey", "5289039");
    f.library_folders(NATIVE, &[&lib2, &f.p("does/not/exist")]);

    let install = &find_installs(&f.linux_env())[0];
    let libs = libraries(install);
    assert_eq!(libs.len(), 2, "missing library is skipped: {libs:?}");
    let game = find_game(install).expect("game found");
    assert_eq!(game.library, lib2.canonicalize().unwrap());
    assert_eq!(game.build_id.as_deref(), Some("5289039"));
    assert!(game.dir.ends_with("steamapps/common/Journey"));
}

#[test]
fn legacy_libraryfolders_format() {
    let f = Fake::new();
    f.steam_root(NATIVE);
    let lib = f.mkdir("old/lib/steamapps").parent().unwrap().to_path_buf();
    f.game("old/lib", "Journey", "1");
    f.write(
        &format!("{NATIVE}/steamapps/libraryfolders.vdf"),
        &format!("\"LibraryFolders\"\n{{\n\t\"TimeNextStatsReport\"\t\t\"123\"\n\t\"ContentStatsID\"\t\t\"-4\"\n\t\"1\"\t\t\"{}\"\n}}\n", lib.display()),
    );
    let install = &find_installs(&f.linux_env())[0];
    assert_eq!(libraries(install).len(), 2);
    assert!(find_game(install).is_some());
}

#[test]
fn malicious_installdir_is_never_followed() {
    let f = Fake::new();
    f.steam_root(NATIVE);
    // A real-looking game exists two levels up; the manifest tries to point there.
    f.game(NATIVE, "Journey", "1");
    for evil in ["../../escape", "/etc", "a/b"] {
        f.write(
            &format!("{NATIVE}/steamapps/appmanifest_638230.acf"),
            &format!("\"AppState\" {{ \"installdir\" \"{evil}\" }}"),
        );
        assert!(
            find_game(&find_installs(&f.linux_env())[0]).is_none(),
            "{evil}"
        );
    }
}

#[test]
fn manifest_without_game_files_is_not_a_game() {
    let f = Fake::new();
    f.steam_root(NATIVE);
    f.write(
        &format!("{NATIVE}/steamapps/appmanifest_638230.acf"),
        "\"AppState\" { \"installdir\" \"Journey\" }",
    );
    f.mkdir(&format!("{NATIVE}/steamapps/common/Journey"));
    assert!(find_game(&find_installs(&f.linux_env())[0]).is_none());
}

#[test]
fn validate_game_dir_reports_what_is_missing() {
    let f = Fake::new();
    let dir = f.mkdir("g");
    let err = validate_game_dir(&dir).unwrap_err().to_string();
    assert!(
        err.contains("Journey.exe")
            && err.contains("Data/Wads")
            && err.contains("Data/Textures/Bin"),
        "{err}"
    );
    f.game("lib", "Journey", "1");
    assert!(validate_game_dir(&f.p("lib/steamapps/common/Journey")).is_ok());
    assert!(validate_game_dir(&f.p("nope")).is_err());
}

#[test]
fn detect_prefers_the_install_that_has_the_game() {
    let f = Fake::new();
    f.steam_root(NATIVE);
    f.steam_root(FLATPAK);
    f.game(FLATPAK, "Journey", "7");
    let d = detect(&f.linux_env());
    assert_eq!(d.installs.len(), 2);
    assert_eq!(d.install.unwrap().kind, InstallKind::Flatpak);
    assert_eq!(d.game.unwrap().build_id.as_deref(), Some("7"));
}

#[test]
fn detect_on_empty_machine() {
    let f = Fake::new();
    let d = detect(&f.linux_env());
    assert!(
        d.installs.is_empty() && d.install.is_none() && d.game.is_none() && d.accounts.is_empty()
    );
}

#[test]
fn windows_registry_path_and_local_appdata() {
    let f = Fake::new();
    f.steam_root("win/Steam");
    f.game("win/Steam", "Journey", "3");
    f.mkdir("home/AppData/Local/Annapurna Interactive/Journey/Steam");
    let d = detect(&f.windows_env("win/Steam"));
    assert_eq!(d.installs.len(), 1);
    assert!(d.game.is_some());
    let local = d.local_save.unwrap();
    assert!(local.exists);
    assert!(
        local
            .path
            .ends_with("AppData/Local/Annapurna Interactive/Journey/Steam")
    );
}

#[test]
fn build_id_of_a_hand_picked_game_folder() {
    let f = Fake::new();
    f.game("lib", "Journey", "5289039");
    let dir = f.p("lib/steamapps/common/Journey");
    assert_eq!(
        steam_manager::game_build_id(&dir).as_deref(),
        Some("5289039")
    );
    // A copy outside a library, or a folder the manifest does not name, has no build id.
    f.mkdir("elsewhere/Journey");
    assert_eq!(
        steam_manager::game_build_id(&f.p("elsewhere/Journey")),
        None
    );
    f.mkdir("lib/steamapps/common/Other");
    assert_eq!(
        steam_manager::game_build_id(&f.p("lib/steamapps/common/Other")),
        None
    );
}
