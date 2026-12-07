//! Accounts, active-account detection and save folders against fake trees.

mod common;

use common::{ALICE, BOB, Fake};
use steam_manager::{
    ActiveSource, Error, SaveDirKind, active_account, find_accounts, find_installs, local_save_dir,
    save_targets, validate_save_dir,
};

const ROOT: &str = "home/.local/share/Steam";
const PFX_LOCAL: &str = "steamapps/compatdata/638230/pfx/drive_c/users/steamuser/AppData/Local";

fn two_accounts(f: &Fake) {
    f.steam_root(ROOT);
    f.write(
        &format!("{ROOT}/userdata/{ALICE}/638230/remote/SAVE.BIN"),
        "x",
    );
    f.mkdir(&format!("{ROOT}/userdata/{BOB}/config"));
    f.mkdir(&format!("{ROOT}/userdata/0")); // anonymous, ignored
    f.mkdir(&format!("{ROOT}/userdata/ac")); // not numeric, ignored
    f.write(
        &format!("{ROOT}/userdata/{BOB}/config/localconfig.vdf"),
        "\"UserLocalConfigStore\" { \"friends\" { \"PersonaName\" \"Bob from localconfig\" } }",
    );
    f.login_users(ROOT, &[(ALICE, "alice_login", "Alice", None, 100)]);
}

#[test]
fn accounts_merge_userdata_and_loginusers() {
    let f = Fake::new();
    two_accounts(&f);
    let install = &find_installs(&f.linux_env())[0];
    let accts = find_accounts(install);
    assert_eq!(
        accts.iter().map(|a| a.account_id).collect::<Vec<_>>(),
        [ALICE, BOB]
    );
    let (a, b) = (&accts[0], &accts[1]);
    assert_eq!(a.persona_name.as_deref(), Some("Alice"));
    assert_eq!(a.account_name.as_deref(), Some("alice_login"));
    assert!(a.has_save);
    assert!(
        a.remote_dir
            .ends_with(format!("userdata/{ALICE}/638230/remote"))
    );
    assert_eq!(b.persona_name.as_deref(), Some("Bob from localconfig"));
    assert_eq!(b.account_name, None);
    assert!(!b.has_save);
    assert_eq!(b.display_name(), "Bob from localconfig");
}

#[test]
fn account_known_only_from_loginusers_is_listed() {
    let f = Fake::new();
    f.steam_root(ROOT);
    f.login_users(ROOT, &[(BOB, "bob", "Bob", Some("1"), 5)]);
    let accts = find_accounts(&find_installs(&f.linux_env())[0]);
    assert_eq!(accts.len(), 1);
    assert_eq!(accts[0].account_id, BOB);
    assert!(accts[0].most_recent);
    assert_eq!(accts[0].display_name(), "Bob");
}

fn active_with(
    f: &Fake,
    active_user: Option<&str>,
    auto_login: Option<&str>,
) -> Option<(u32, ActiveSource)> {
    f.registry_vdf("home/.steam/registry.vdf", active_user, auto_login);
    let install = &find_installs(&f.linux_env())[0];
    active_account(&f.linux_env(), install, &find_accounts(install))
}

#[test]
fn active_account_priority() {
    let f = Fake::new();
    f.steam_root(ROOT);
    f.login_users(
        ROOT,
        &[
            (ALICE, "alice", "Alice", Some("0"), 900),
            (BOB, "bob", "Bob", Some("1"), 100),
        ],
    );

    assert_eq!(
        active_with(&f, Some(&ALICE.to_string()), Some("bob")),
        Some((ALICE, ActiveSource::RunningSteam))
    );
    assert_eq!(
        active_with(&f, Some(&format!("{ALICE:#x}")), None),
        Some((ALICE, ActiveSource::RunningSteam))
    );
    // Steam not running (ActiveUser 0) -> auto-login name, case-insensitive.
    assert_eq!(
        active_with(&f, Some("0"), Some("ALICE")),
        Some((ALICE, ActiveSource::AutoLogin))
    );
    // Unknown active id and unknown auto-login -> MostRecent flag.
    assert_eq!(
        active_with(&f, Some("999"), Some("carol")),
        Some((BOB, ActiveSource::MostRecent))
    );
}

#[test]
fn active_account_falls_back_to_latest_login() {
    let f = Fake::new();
    f.steam_root(ROOT);
    // Newer Steam: no MostRecent key at all.
    f.login_users(
        ROOT,
        &[
            (ALICE, "alice", "Alice", None, 900),
            (BOB, "bob", "Bob", None, 100),
        ],
    );
    assert_eq!(
        active_with(&f, None, None),
        Some((ALICE, ActiveSource::LatestLogin))
    );
}

#[test]
fn windows_registry_active_user_wins() {
    let f = Fake::new();
    f.steam_root("win/Steam");
    f.login_users(
        "win/Steam",
        &[
            (ALICE, "alice", "Alice", Some("1"), 1),
            (BOB, "bob", "Bob", None, 2),
        ],
    );
    let mut env = f.windows_env("win/Steam");
    env.registry.active_user = Some(BOB);
    let install = &find_installs(&env)[0];
    assert_eq!(
        active_account(&env, install, &find_accounts(install)),
        Some((BOB, ActiveSource::RunningSteam))
    );
}

#[test]
fn proton_local_save_dir_states() {
    let f = Fake::new();
    f.steam_root(ROOT);
    let env = f.linux_env();
    let install = &find_installs(&env)[0];
    assert_eq!(local_save_dir(&env, install, None), None, "no prefix yet");

    f.mkdir(&format!("{ROOT}/{PFX_LOCAL}"));
    let l = local_save_dir(&env, install, None).unwrap();
    assert!(!l.exists, "prefix exists but game never saved locally");
    assert!(l.path.ends_with("Annapurna Interactive/Journey/Steam"));

    f.write(
        &format!("{ROOT}/{PFX_LOCAL}/Annapurna Interactive/Journey/Steam/steam_autocloud.vdf"),
        &format!("\"steam_autocloud.vdf\"\n{{\n\t\"accountid\"\t\t\"{ALICE}\"\n}}\n"),
    );
    let l = local_save_dir(&env, install, None).unwrap();
    assert!(l.exists);
    assert_eq!(l.autocloud_account, Some(ALICE));
}

#[test]
fn proton_prefix_in_game_library_is_preferred() {
    let f = Fake::new();
    f.steam_root(ROOT);
    let lib = f.mkdir("lib/steamapps").parent().unwrap().to_path_buf();
    f.game("lib", "Journey", "1");
    f.library_folders(ROOT, &[&lib]);
    f.mkdir(&format!(
        "{ROOT}/{PFX_LOCAL}/Annapurna Interactive/Journey/Steam"
    ));
    f.mkdir(&format!(
        "lib/{PFX_LOCAL}/Annapurna Interactive/Journey/Steam"
    ));
    let env = f.linux_env();
    let install = &find_installs(&env)[0];
    let game = steam_manager::find_game(install).unwrap();
    let l = local_save_dir(&env, install, Some(&game)).unwrap();
    assert!(
        l.path.starts_with(lib.canonicalize().unwrap()),
        "{:?}",
        l.path
    );
}

#[test]
fn save_targets_are_remote_then_local() {
    let f = Fake::new();
    two_accounts(&f);
    f.mkdir(&format!(
        "{ROOT}/{PFX_LOCAL}/Annapurna Interactive/Journey/Steam"
    ));
    let env = f.linux_env();
    let install = &find_installs(&env)[0];
    let accts = find_accounts(install);
    let local = local_save_dir(&env, install, None);
    let t = save_targets(&accts[0], local.as_ref());
    assert_eq!(t.len(), 2);
    assert_eq!(t[0].kind, SaveDirKind::SteamRemote { account_id: ALICE });
    assert_eq!(t[1].kind, SaveDirKind::Local);
    assert!(t[0].file().ends_with("remote/SAVE.BIN"));
    assert_eq!(save_targets(&accts[1], None).len(), 1);
}

#[test]
fn validate_save_dir_accepts_only_real_save_locations() {
    let f = Fake::new();
    two_accounts(&f);
    let remote = f.p(&format!("{ROOT}/userdata/{ALICE}/638230/remote"));
    let v = validate_save_dir(&remote).unwrap();
    assert_eq!(v.kind, SaveDirKind::SteamRemote { account_id: ALICE });
    assert!(v.has_save);

    let local = f.mkdir("home/AppData/Local/Annapurna Interactive/Journey/Steam");
    assert_eq!(validate_save_dir(&local).unwrap().kind, SaveDirKind::Local);

    let bad = [
        f.mkdir("home/Documents"),
        f.mkdir(&format!("{ROOT}/userdata/abc/638230/remote")),
        f.mkdir(&format!("{ROOT}/userdata/{ALICE}/123/remote")),
        f.mkdir(&format!("{ROOT}/notuserdata/{ALICE}/638230/remote")),
    ];
    for b in bad {
        assert!(
            matches!(validate_save_dir(&b), Err(Error::NotASaveDir(_))),
            "{}",
            b.display()
        );
    }
    assert!(matches!(
        validate_save_dir(&f.p("missing")),
        Err(Error::NotADirectory(_))
    ));
    let file = f.write("file.txt", "");
    assert!(matches!(
        validate_save_dir(&file),
        Err(Error::NotADirectory(_))
    ));
}

#[cfg(unix)]
#[test]
fn validate_save_dir_resolves_symlinks_before_classifying() {
    let f = Fake::new();
    let elsewhere = f.mkdir("elsewhere");
    f.mkdir(&format!("{ROOT}/userdata/{ALICE}/638230"));
    let link = f.p(&format!("{ROOT}/userdata/{ALICE}/638230/remote"));
    std::os::unix::fs::symlink(&elsewhere, &link).unwrap();
    assert!(matches!(
        validate_save_dir(&link),
        Err(Error::NotASaveDir(_))
    ));
}
