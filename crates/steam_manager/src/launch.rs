//! Launching Journey and detecting whether it is running.
//!
//! Every launch goes through Steam (required for Steam Cloud saves, and for Proton on Linux).
//! Commands are executed directly with fixed arguments — never through a shell — so no user
//! value can be interpreted as shell syntax.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::env::{HostEnv, Os};
use crate::install::{FLATPAK_ID, InstallKind, SteamInstall};
use crate::{APP_ID, Error};

/// The Steam URI that starts Journey.
pub fn steam_uri() -> String {
    format!("steam://rungameid/{APP_ID}")
}

/// Which mechanism a [`LaunchCommand`] uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaunchMethod {
    /// The Steam client executable itself, given the `steam://` URI.
    SteamClient,
    /// `flatpak run com.valvesoftware.Steam <uri>`.
    Flatpak,
    /// `snap run steam <uri>`.
    Snap,
    /// The desktop's URI handler (`xdg-open` / `explorer.exe`).
    UriHandler,
    /// The user's `Journey.url` shortcut, as the original Zelauncher did.
    Shortcut,
}

/// A program and its exact arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchCommand {
    /// Mechanism.
    pub method: LaunchMethod,
    /// Executable (absolute when found on `$PATH`).
    pub program: PathBuf,
    /// Arguments, passed verbatim.
    pub args: Vec<OsString>,
}

/// Ordered launch attempts for this host: the install-specific client first, the desktop URI
/// handler next, and the user's `.url` shortcut (if configured) last.
pub fn launch_plan(
    env: &HostEnv,
    install: &SteamInstall,
    shortcut: Option<&Path>,
) -> Vec<LaunchCommand> {
    let uri = OsString::from(steam_uri());
    let cmd = |method, program: PathBuf, args: Vec<OsString>| LaunchCommand {
        method,
        program,
        args,
    };
    let mut plan = Vec::new();
    match env.os {
        Os::Windows => {
            let exe = install.root.join("steam.exe");
            if exe.is_file() {
                plan.push(cmd(LaunchMethod::SteamClient, exe, vec![uri.clone()]));
            }
            plan.push(cmd(
                LaunchMethod::UriHandler,
                PathBuf::from("explorer.exe"),
                vec![uri.clone()],
            ));
            if let Some(s) = shortcut {
                plan.push(cmd(
                    LaunchMethod::Shortcut,
                    PathBuf::from("explorer.exe"),
                    vec![s.into()],
                ));
            }
        }
        Os::Linux => {
            match install.kind {
                InstallKind::Native => {
                    if let Some(steam) = env.which("steam") {
                        plan.push(cmd(LaunchMethod::SteamClient, steam, vec![uri.clone()]));
                    }
                }
                InstallKind::Flatpak => {
                    if let Some(fp) = env.which("flatpak") {
                        plan.push(cmd(
                            LaunchMethod::Flatpak,
                            fp,
                            vec!["run".into(), FLATPAK_ID.into(), uri.clone()],
                        ));
                    }
                }
                InstallKind::Snap => {
                    if let Some(snap) = env.which("snap") {
                        plan.push(cmd(
                            LaunchMethod::Snap,
                            snap,
                            vec!["run".into(), "steam".into(), uri.clone()],
                        ));
                    }
                }
            }
            if let Some(open) = env.which("xdg-open") {
                plan.push(cmd(
                    LaunchMethod::UriHandler,
                    open.clone(),
                    vec![uri.clone()],
                ));
                if let Some(s) = shortcut {
                    plan.push(cmd(LaunchMethod::Shortcut, open, vec![s.into()]));
                }
            }
        }
    }
    plan
}

/// Try each command of the plan until one starts. Returns the one used. The process is detached
/// (no inherited stdio, not waited for); Steam then starts the game.
pub fn launch(plan: &[LaunchCommand]) -> Result<&LaunchCommand, Error> {
    let mut errors = Vec::new();
    for c in plan {
        let spawned = Command::new(&c.program)
            .args(&c.args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        match spawned {
            Ok(_) => return Ok(c),
            Err(e) => errors.push(format!("{}: {e}", c.program.display())),
        }
    }
    Err(Error::LaunchFailed(if errors.is_empty() {
        "no launch method available".into()
    } else {
        errors.join("; ")
    }))
}

/// Whether `Journey.exe` is running (natively or under Proton/Wine).
pub fn is_journey_running(env: &HostEnv) -> bool {
    match env.os {
        Os::Linux => journey_in_proc(Path::new("/proc")),
        Os::Windows => journey_in_tasklist(),
    }
}

/// Scan a Linux `/proc`-style directory for a process whose command line names `Journey.exe`.
/// Split out with an injectable root for testing.
pub fn journey_in_proc(proc_root: &Path) -> bool {
    let Ok(entries) = std::fs::read_dir(proc_root) else {
        return false;
    };
    entries.flatten().any(|e| {
        let is_pid = e
            .file_name()
            .to_str()
            .is_some_and(|n| n.bytes().all(|b| b.is_ascii_digit()));
        is_pid
            && std::fs::read(e.path().join("cmdline")).is_ok_and(|cmd| {
                cmd.split(|&b| b == 0).any(|arg| {
                    let arg = String::from_utf8_lossy(arg);
                    let name = arg.rsplit(['/', '\\']).next().unwrap_or("");
                    name.eq_ignore_ascii_case("Journey.exe")
                })
            })
    })
}

fn journey_in_tasklist() -> bool {
    // Fixed arguments, no shell.
    Command::new("tasklist")
        .args(["/FI", "IMAGENAME eq Journey.exe", "/NH", "/FO", "CSV"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .is_ok_and(|o| {
            String::from_utf8_lossy(&o.stdout)
                .to_ascii_lowercase()
                .contains("\"journey.exe\"")
        })
}
