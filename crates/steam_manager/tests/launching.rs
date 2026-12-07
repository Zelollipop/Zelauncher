//! Launch plans, actual (fake) process spawning, and running-game detection.

mod common;

use common::Fake;
use steam_manager::launch::journey_in_proc;
use steam_manager::{Error, LaunchMethod, find_installs, launch, launch_plan, steam_uri};

const NATIVE: &str = "home/.local/share/Steam";
#[cfg(unix)]
const FLATPAK: &str = "home/.var/app/com.valvesoftware.Steam/.local/share/Steam";

#[test]
fn uri() {
    assert_eq!(steam_uri(), "steam://rungameid/638230");
}

#[cfg(unix)]
#[test]
fn linux_native_plan_order() {
    let f = Fake::new();
    f.steam_root(NATIVE);
    let steam = f.executable("bin/steam", "#!/bin/sh\n");
    let open = f.executable("bin/xdg-open", "#!/bin/sh\n");
    let env = f.linux_env();
    let install = &find_installs(&env)[0];
    let shortcut = f.write(
        "home/Desktop/Journey.url",
        "[InternetShortcut]\nURL=steam://rungameid/638230\n",
    );

    let plan = launch_plan(&env, install, Some(&shortcut));
    let methods: Vec<_> = plan.iter().map(|c| c.method).collect();
    assert_eq!(
        methods,
        [
            LaunchMethod::SteamClient,
            LaunchMethod::UriHandler,
            LaunchMethod::Shortcut
        ]
    );
    assert_eq!(plan[0].program, steam);
    assert_eq!(plan[0].args, ["steam://rungameid/638230"]);
    assert_eq!(plan[1].program, open);
    assert_eq!(plan[2].args, [shortcut.as_os_str()]);
}

#[cfg(unix)]
#[test]
fn flatpak_plan_targets_the_flatpak() {
    let f = Fake::new();
    f.steam_root(FLATPAK);
    f.executable("bin/steam", "#!/bin/sh\n"); // a native client must NOT be used for a Flatpak install
    let flatpak = f.executable("bin/flatpak", "#!/bin/sh\n");
    let env = f.linux_env();
    let plan = launch_plan(&env, &find_installs(&env)[0], None);
    assert_eq!(plan[0].method, LaunchMethod::Flatpak);
    assert_eq!(plan[0].program, flatpak);
    assert_eq!(
        plan[0].args,
        ["run", "com.valvesoftware.Steam", "steam://rungameid/638230"]
    );
    assert_eq!(plan.len(), 1, "no xdg-open on PATH");
}

#[test]
fn windows_plan_uses_steam_exe_then_explorer() {
    let f = Fake::new();
    f.steam_root("win/Steam");
    let exe = f.write("win/Steam/steam.exe", "MZ");
    let env = f.windows_env("win/Steam");
    let plan = launch_plan(&env, &find_installs(&env)[0], None);
    assert_eq!(plan[0].method, LaunchMethod::SteamClient);
    assert_eq!(plan[0].program, exe.canonicalize().unwrap());
    assert_eq!(plan[1].method, LaunchMethod::UriHandler);
    assert_eq!(plan[1].program.as_os_str(), "explorer.exe");
}

#[test]
fn empty_plan_fails_cleanly() {
    let f = Fake::new();
    f.steam_root(NATIVE);
    let env = f.linux_env(); // nothing on PATH
    let plan = launch_plan(&env, &find_installs(&env)[0], None);
    assert!(plan.is_empty());
    assert!(matches!(launch(&plan), Err(Error::LaunchFailed(_))));
}

/// Really spawns: a missing program is skipped, the fake `steam` runs with the exact URI argument
/// (no shell involved, so the argument arrives intact as a single value).
#[cfg(unix)]
#[test]
fn launch_falls_through_to_first_working_command() {
    let f = Fake::new();
    f.steam_root(NATIVE);
    let marker = f.p("launched.txt");
    let steam = f.executable(
        "bin/steam",
        &format!("#!/bin/sh\nprintf '%s|' \"$@\" > '{}'\n", marker.display()),
    );
    let env = f.linux_env();
    let mut plan = launch_plan(&env, &find_installs(&env)[0], None);
    let mut broken = plan[0].clone();
    broken.program = f.p("bin/definitely-missing");
    plan.insert(0, broken);

    let used = launch(&plan).unwrap();
    assert_eq!(used.program, steam);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while !marker.exists() && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    std::thread::sleep(std::time::Duration::from_millis(50));
    assert_eq!(
        std::fs::read_to_string(&marker).unwrap(),
        "steam://rungameid/638230|"
    );
}

#[test]
fn running_detection_from_proc() {
    let f = Fake::new();
    let proc_root = f.mkdir("proc");
    assert!(!journey_in_proc(&proc_root));
    f.write("proc/100/cmdline", "/usr/bin/bash\0-l\0");
    f.write(
        "proc/101/cmdline",
        "/home/x/journey-tools/run\0--Journey.exe.bak\0",
    );
    f.write("proc/self/cmdline", "Journey.exe\0"); // non-numeric entries are ignored
    assert!(!journey_in_proc(&proc_root));
    f.write(
        "proc/4242/cmdline",
        "Z:\\home\\x\\steamapps\\common\\Journey\\JOURNEY.EXE\0",
    );
    assert!(journey_in_proc(&proc_root));
}
