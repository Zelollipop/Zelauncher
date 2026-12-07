//! Read-only: runs auto-detection on this machine and prints what it found.
//! Account ids and names are masked unless `--show` is passed.
use steam_manager::{HostEnv, detect, is_journey_running, launch_plan, save_targets};

fn mask(s: &str, show: bool) -> String {
    if show {
        s.to_owned()
    } else {
        format!("{}…", s.chars().next().unwrap_or('?'))
    }
}

fn main() {
    let show = std::env::args().any(|a| a == "--show");
    let env = HostEnv::detect();
    let d = detect(&env);
    for i in &d.installs {
        println!("steam install  {:?}  {}", i.kind, i.root.display());
    }
    match &d.game {
        Some(g) => println!(
            "journey        {}  (build {})",
            g.dir.display(),
            g.build_id.as_deref().unwrap_or("?")
        ),
        None => println!("journey        NOT FOUND"),
    }
    for a in &d.accounts {
        let active = d
            .active
            .filter(|(id, _)| *id == a.account_id)
            .map(|(_, s)| format!("  <- active ({s:?})"));
        println!(
            "account        {}  name {}  save {}{}",
            mask(&a.account_id.to_string(), show),
            mask(&a.display_name(), show),
            if a.has_save { "yes" } else { "no" },
            active.unwrap_or_default()
        );
    }
    match &d.local_save {
        Some(l) => println!(
            "local save     exists={} autocloud={}  {}",
            l.exists,
            l.autocloud_account.is_some(),
            l.path.display()
        ),
        None => println!("local save     none"),
    }
    if let Some(a) = d
        .active
        .and_then(|(id, _)| d.accounts.iter().find(|a| a.account_id == id))
    {
        for t in save_targets(a, d.local_save.as_ref()) {
            println!(
                "write target   {:?}",
                match t.kind {
                    steam_manager::SaveDirKind::Local => "local",
                    _ => "steam remote",
                }
            );
        }
    }
    if let Some(i) = &d.install {
        for c in launch_plan(&env, i, None) {
            println!(
                "launch option  {:?}: {} {:?}",
                c.method,
                c.program.display(),
                c.args
            );
        }
    }
    println!("journey running: {}", is_journey_running(&env));
}
