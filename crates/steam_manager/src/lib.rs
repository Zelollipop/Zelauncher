//! # steam_manager
//!
//! Finds Steam (native, Flatpak, Snap on Linux; registry and default paths on Windows), its
//! library folders, the Journey installation, the Steam accounts with their save folders and the
//! active account, and launches the game through Steam without ever invoking a shell.
//!
//! All host-specific inputs come from [`HostEnv`], so every function can be tested against fake
//! directory trees. Nothing in this crate writes to disk.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use std::fmt;
use std::path::PathBuf;

pub mod accounts;
pub mod env;
pub mod install;
pub mod launch;
pub mod saves;
pub mod vdf;

pub use accounts::{ActiveSource, SteamAccount, active_account, find_accounts};
pub use env::{HostEnv, Os, WindowsRegistry};
pub use install::{
    GameInstall, InstallKind, SteamInstall, find_game, find_installs, game_build_id, libraries,
    validate_game_dir,
};
pub use launch::{LaunchCommand, LaunchMethod, is_journey_running, launch, launch_plan, steam_uri};
pub use saves::{
    LocalSaveDir, SaveDirKind, SaveTarget, ValidSaveDir, local_save_dir, save_targets,
    validate_save_dir,
};

/// Journey's Steam application id.
pub const APP_ID: u32 = 638_230;

/// Errors with a message suitable for showing to the user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// Path is not an existing directory.
    NotADirectory(PathBuf),
    /// Directory lacks Journey's files.
    NotAGameDir {
        /// Checked directory.
        dir: PathBuf,
        /// Comma-separated missing entries.
        missing: String,
    },
    /// Directory is neither a Steam `remote` save folder nor the local save folder.
    NotASaveDir(PathBuf),
    /// Filesystem error.
    Io(PathBuf, String),
    /// No launch method worked.
    LaunchFailed(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NotADirectory(p) => write!(f, "{} is not a folder", p.display()),
            Error::NotAGameDir { dir, missing } => {
                write!(
                    f,
                    "{} is not a Journey installation (missing: {missing})",
                    dir.display()
                )
            }
            Error::NotASaveDir(p) => write!(
                f,
                "{} is not a Journey save folder (expected Steam\\userdata\\<id>\\{APP_ID}\\remote or \
                 AppData\\Local\\Annapurna Interactive\\Journey\\Steam)",
                p.display()
            ),
            Error::Io(p, e) => write!(f, "{}: {e}", p.display()),
            Error::LaunchFailed(e) => write!(f, "could not start Journey through Steam: {e}"),
        }
    }
}

impl std::error::Error for Error {}

/// Everything auto-detection found, for the first-run setup screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Detection {
    /// Steam installations found (preferred first).
    pub installs: Vec<SteamInstall>,
    /// The installation that has Journey, with the game (else the first installation, no game).
    pub install: Option<SteamInstall>,
    /// The Journey installation.
    pub game: Option<GameInstall>,
    /// Accounts of [`Detection::install`].
    pub accounts: Vec<SteamAccount>,
    /// Likely active account.
    pub active: Option<(u32, ActiveSource)>,
    /// Local save folder.
    pub local_save: Option<LocalSaveDir>,
}

/// Run full auto-detection.
pub fn detect(env: &HostEnv) -> Detection {
    let installs = find_installs(env);
    let with_game = installs
        .iter()
        .find_map(|i| find_game(i).map(|g| (i.clone(), g)));
    let (install, game) = match with_game {
        Some((i, g)) => (Some(i), Some(g)),
        None => (installs.first().cloned(), None),
    };
    let accounts = install.as_ref().map(find_accounts).unwrap_or_default();
    let active = install
        .as_ref()
        .and_then(|i| active_account(env, i, &accounts));
    let local_save = install
        .as_ref()
        .and_then(|i| local_save_dir(env, i, game.as_ref()));
    Detection {
        installs,
        install,
        game,
        accounts,
        active,
        local_save,
    }
}
