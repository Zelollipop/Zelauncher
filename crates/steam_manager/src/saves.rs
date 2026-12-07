//! Where Journey keeps `SAVE.BIN`.
//!
//! Like the original Zelauncher, a save is written to two places for the chosen account:
//! - **Steam remote**: `<steam>/userdata/<account>/638230/remote/SAVE.BIN` (Steam Cloud cache), and
//! - **local**: `%LOCALAPPDATA%\Annapurna Interactive\Journey\Steam\SAVE.BIN` on Windows, or the same
//!   folder inside the Proton prefix on Linux:
//!   `<library>/steamapps/compatdata/638230/pfx/drive_c/users/steamuser/AppData/Local/...`.

use std::path::{Component, Path, PathBuf};

use crate::accounts::SteamAccount;
use crate::env::{HostEnv, Os};
use crate::install::{GameInstall, SteamInstall, steamapps_dir};
use crate::vdf::Vdf;
use crate::{APP_ID, Error};

/// Path of the local save folder below `AppData/Local`.
pub const LOCAL_SAVE_SUBDIR: [&str; 3] = ["Annapurna Interactive", "Journey", "Steam"];

/// The local (non-Steam-Cloud) save folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalSaveDir {
    /// Folder path.
    pub path: PathBuf,
    /// Whether it exists yet (it is created by the game's first run).
    pub exists: bool,
    /// Account recorded by Steam Auto-Cloud in `steam_autocloud.vdf`, if any.
    pub autocloud_account: Option<u32>,
}

/// Locate the local save folder.
pub fn local_save_dir(
    env: &HostEnv,
    install: &SteamInstall,
    game: Option<&GameInstall>,
) -> Option<LocalSaveDir> {
    let candidates: Vec<PathBuf> = match env.os {
        Os::Windows => env
            .local_app_data
            .iter()
            .map(|d| join_all(d, &LOCAL_SAVE_SUBDIR))
            .collect(),
        Os::Linux => {
            // The Proton prefix normally sits in the game's library, else in the Steam root.
            let mut libs: Vec<&Path> = game.map(|g| g.library.as_path()).into_iter().collect();
            libs.push(&install.root);
            libs.iter()
                .filter_map(|l| steamapps_dir(l))
                .map(|s| {
                    let base = s
                        .join("compatdata")
                        .join(APP_ID.to_string())
                        .join("pfx/drive_c/users/steamuser/AppData/Local");
                    join_all(&base, &LOCAL_SAVE_SUBDIR)
                })
                .collect()
        }
    };
    // Prefer one that exists, else one whose prefix exists (game not run yet), else nothing.
    let pick = candidates.iter().find(|p| p.is_dir()).or_else(|| {
        candidates
            .iter()
            .find(|p| prefix_root(p).is_some_and(|r| r.is_dir()))
    })?;
    Some(LocalSaveDir {
        exists: pick.is_dir(),
        autocloud_account: Vdf::read_file(&pick.join("steam_autocloud.vdf"))
            .ok()
            .and_then(|v| {
                v.str_at(&["steam_autocloud.vdf", "accountid"])
                    .and_then(|s| s.parse().ok())
            }),
        path: pick.clone(),
    })
}

/// For a Linux candidate, the `pfx` folder; for Windows, the `AppData/Local` folder.
fn prefix_root(p: &Path) -> Option<&Path> {
    p.ancestors().nth(LOCAL_SAVE_SUBDIR.len())
}

fn join_all(base: &Path, parts: &[&str]) -> PathBuf {
    parts.iter().fold(base.to_path_buf(), |p, c| p.join(c))
}

/// Kind of a save folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveDirKind {
    /// `userdata/<account>/638230/remote`.
    SteamRemote {
        /// Account id taken from the path.
        account_id: u32,
    },
    /// `.../AppData/Local/Annapurna Interactive/Journey/Steam`.
    Local,
}

/// One place a generated save will be written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveTarget {
    /// Folder that receives `SAVE.BIN`.
    pub dir: PathBuf,
    /// What kind of folder it is.
    pub kind: SaveDirKind,
}

impl SaveTarget {
    /// Full path of the save file.
    pub fn file(&self) -> PathBuf {
        self.dir.join("SAVE.BIN")
    }
}

/// All folders to write for `account`: its Steam remote folder, plus the local folder.
pub fn save_targets(account: &SteamAccount, local: Option<&LocalSaveDir>) -> Vec<SaveTarget> {
    let mut v = vec![SaveTarget {
        dir: account.remote_dir.clone(),
        kind: SaveDirKind::SteamRemote {
            account_id: account.account_id,
        },
    }];
    if let Some(l) = local {
        v.push(SaveTarget {
            dir: l.path.clone(),
            kind: SaveDirKind::Local,
        });
    }
    v
}

/// Result of validating a save folder chosen by hand.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidSaveDir {
    /// Canonical folder.
    pub dir: PathBuf,
    /// Recognised kind.
    pub kind: SaveDirKind,
    /// `SAVE.BIN` is present.
    pub has_save: bool,
}

/// Validate a folder picked in the guided setup. Only the two real save locations are accepted,
/// so a mistyped path can never make the launcher write into an unrelated directory.
pub fn validate_save_dir(dir: &Path) -> Result<ValidSaveDir, Error> {
    if !dir.is_dir() {
        return Err(Error::NotADirectory(dir.to_path_buf()));
    }
    let canon = dir
        .canonicalize()
        .map_err(|e| Error::Io(dir.to_path_buf(), e.to_string()))?;
    let names: Vec<String> = canon
        .components()
        .filter_map(|c| match c {
            Component::Normal(s) => Some(s.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect();
    let tail = |n: usize| names.len().checked_sub(n).map(|i| &names[i..]);

    let kind = if let Some([user, app, remote]) = tail(3)
        && app == &APP_ID.to_string()
        && remote.eq_ignore_ascii_case("remote")
        && let Ok(account_id) = user.parse::<u32>()
        && tail(4).is_some_and(|t| t[0].eq_ignore_ascii_case("userdata"))
    {
        SaveDirKind::SteamRemote { account_id }
    } else if tail(3).is_some_and(|t| {
        t.iter()
            .zip(LOCAL_SAVE_SUBDIR)
            .all(|(a, b)| a.eq_ignore_ascii_case(b))
    }) {
        SaveDirKind::Local
    } else {
        return Err(Error::NotASaveDir(canon));
    };
    Ok(ValidSaveDir {
        has_save: canon.join("SAVE.BIN").is_file(),
        dir: canon,
        kind,
    })
}
