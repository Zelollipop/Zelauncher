//! Steam installations, their libraries, and the Journey game folder.

use std::path::{Path, PathBuf};

use crate::env::{HostEnv, Os};
use crate::vdf::Vdf;
use crate::{APP_ID, Error};

/// How Steam is installed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallKind {
    /// Native package / Windows installer.
    Native,
    /// Flatpak `com.valvesoftware.Steam` (Linux).
    Flatpak,
    /// Snap `steam` (Linux).
    Snap,
}

/// A Steam installation (its root holds `steamapps/`, `userdata/`, `config/`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SteamInstall {
    /// Canonical Steam root.
    pub root: PathBuf,
    /// Installation flavour.
    pub kind: InstallKind,
    /// Linux `registry.vdf` (Steam's emulated registry), if present.
    pub registry_vdf: Option<PathBuf>,
}

/// Flatpak application id of Steam.
pub const FLATPAK_ID: &str = "com.valvesoftware.Steam";

/// Every Steam installation found on the host, without duplicates (symlinks resolved),
/// in preference order: registry/native first, then Flatpak, then Snap.
pub fn find_installs(env: &HostEnv) -> Vec<SteamInstall> {
    let mut candidates: Vec<(PathBuf, InstallKind, Option<PathBuf>)> = Vec::new();
    match env.os {
        Os::Windows => {
            for p in [&env.registry.steam_path, &env.registry.install_path]
                .into_iter()
                .flatten()
            {
                candidates.push((p.clone(), InstallKind::Native, None));
            }
            candidates.push((
                PathBuf::from(r"C:\Program Files (x86)\Steam"),
                InstallKind::Native,
                None,
            ));
            candidates.push((
                PathBuf::from(r"C:\Program Files\Steam"),
                InstallKind::Native,
                None,
            ));
        }
        Os::Linux => {
            if let Some(home) = &env.home {
                let reg = Some(home.join(".steam/registry.vdf"));
                let data = env
                    .xdg_data_home
                    .clone()
                    .unwrap_or_else(|| home.join(".local/share"));
                for p in [
                    data.join("Steam"),
                    home.join(".steam/steam"),
                    home.join(".steam/root"),
                    home.join(".steam/debian-installation"),
                ] {
                    candidates.push((p, InstallKind::Native, reg.clone()));
                }
                let fp = home.join(".var/app").join(FLATPAK_ID);
                let fp_reg = Some(fp.join(".steam/registry.vdf"));
                for p in [
                    fp.join(".local/share/Steam"),
                    fp.join("data/Steam"),
                    fp.join(".steam/steam"),
                ] {
                    candidates.push((p, InstallKind::Flatpak, fp_reg.clone()));
                }
                let snap = home.join("snap/steam/common");
                candidates.push((
                    snap.join(".local/share/Steam"),
                    InstallKind::Snap,
                    Some(snap.join(".steam/registry.vdf")),
                ));
            }
        }
    }

    let mut out: Vec<SteamInstall> = Vec::new();
    for (path, kind, reg) in candidates {
        let Ok(root) = path.canonicalize() else {
            continue;
        };
        if !is_steam_root(&root) || out.iter().any(|i| i.root == root) {
            continue;
        }
        out.push(SteamInstall {
            root,
            kind,
            registry_vdf: reg.filter(|r| r.is_file()),
        });
    }
    out
}

/// A directory looks like a Steam root.
pub fn is_steam_root(p: &Path) -> bool {
    steamapps_dir(p).is_some() && (p.join("userdata").is_dir() || p.join("config").is_dir())
}

/// `steamapps` (or legacy `SteamApps`) inside a library or Steam root.
pub fn steamapps_dir(library: &Path) -> Option<PathBuf> {
    ["steamapps", "SteamApps"]
        .iter()
        .map(|n| library.join(n))
        .find(|p| p.is_dir())
}

/// All library folders of an installation: the root first, then `libraryfolders.vdf` entries
/// that exist on disk. Handles both the current and the legacy (pre-2021) file layout.
pub fn libraries(install: &SteamInstall) -> Vec<PathBuf> {
    let mut libs = vec![install.root.clone()];
    let vdf = steamapps_dir(&install.root)
        .map(|s| s.join("libraryfolders.vdf"))
        .and_then(|f| Vdf::read_file(&f).ok());
    if let Some(vdf) = vdf {
        let root = vdf.get("libraryfolders").unwrap_or(&vdf);
        for (key, value) in root.entries() {
            if !key.chars().all(|c| c.is_ascii_digit()) {
                continue; // e.g. "TimeNextStatsReport", "ContentStatsID"
            }
            let path = match value {
                Vdf::Str(p) => p.as_str(), // legacy: "1" "D:\\Lib"
                Vdf::Obj(_) => value.str_at(&["path"]).unwrap_or(""), // current: "1" { "path" ... }
            };
            if path.is_empty() {
                continue;
            }
            if let Ok(p) = PathBuf::from(path).canonicalize()
                && steamapps_dir(&p).is_some()
                && !libs.contains(&p)
            {
                libs.push(p);
            }
        }
    }
    libs
}

/// The installed Journey game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameInstall {
    /// Library folder holding the game.
    pub library: PathBuf,
    /// Game directory (`<library>/steamapps/common/<installdir>`).
    pub dir: PathBuf,
    /// Steam build id from the app manifest (changes on game updates).
    pub build_id: Option<String>,
}

/// Locate Journey through `appmanifest_638230.acf` in every library. The `apps` list of
/// `libraryfolders.vdf` is not trusted: it is often stale.
pub fn find_game(install: &SteamInstall) -> Option<GameInstall> {
    libraries(install)
        .into_iter()
        .find_map(|lib| game_in_library(&lib))
}

fn game_in_library(library: &Path) -> Option<GameInstall> {
    let steamapps = steamapps_dir(library)?;
    let manifest = Vdf::read_file(&steamapps.join(format!("appmanifest_{APP_ID}.acf"))).ok()?;
    let state = manifest.get("AppState")?;
    let installdir = state.str_at(&["installdir"]).unwrap_or("Journey");
    if !is_plain_component(installdir) {
        return None; // never follow "..", separators or absolute paths from a manifest
    }
    let dir = steamapps.join("common").join(installdir);
    validate_game_dir(&dir).ok()?;
    Some(GameInstall {
        library: library.to_path_buf(),
        dir,
        build_id: state.str_at(&["buildid"]).map(str::to_owned),
    })
}

/// Build id of the Journey installed at `game_dir`, read from its library's app manifest
/// (`<steamapps>/common/<installdir>` → `<steamapps>/appmanifest_638230.acf`). `None` when the
/// folder is not in a Steam library or the manifest names another folder.
pub fn game_build_id(game_dir: &Path) -> Option<String> {
    let steamapps = game_dir.parent()?.parent()?;
    let manifest = Vdf::read_file(&steamapps.join(format!("appmanifest_{APP_ID}.acf"))).ok()?;
    let state = manifest.get("AppState")?;
    let installdir = state.str_at(&["installdir"]).unwrap_or("Journey");
    let name = game_dir.file_name()?.to_str()?;
    if !name.eq_ignore_ascii_case(installdir) {
        return None;
    }
    state.str_at(&["buildid"]).map(str::to_owned)
}

/// A single, normal path component (no separators, `.`/`..`, drive or root).
pub(crate) fn is_plain_component(s: &str) -> bool {
    let mut comps = Path::new(s).components();
    matches!(
        (comps.next(), comps.next()),
        (Some(std::path::Component::Normal(_)), None)
    ) && !s.contains(['/', '\\', ':'])
}

/// Check that `dir` is a Journey installation: `Journey.exe`, `Data/Wads/`, `Data/Textures/Bin/`.
/// Used for auto-detection and for validating a folder the user picked by hand.
pub fn validate_game_dir(dir: &Path) -> Result<PathBuf, Error> {
    if !dir.is_dir() {
        return Err(Error::NotADirectory(dir.to_path_buf()));
    }
    let missing: Vec<&str> = [
        ("Journey.exe", true),
        ("Data/Wads", false),
        ("Data/Textures/Bin", false),
    ]
    .into_iter()
    .filter(|(rel, file)| {
        let p = dir.join(rel);
        if *file { !p.is_file() } else { !p.is_dir() }
    })
    .map(|(rel, _)| rel)
    .collect();
    if !missing.is_empty() {
        return Err(Error::NotAGameDir {
            dir: dir.to_path_buf(),
            missing: missing.join(", "),
        });
    }
    dir.canonicalize()
        .map_err(|e| Error::Io(dir.to_path_buf(), e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_component() {
        assert!(is_plain_component("Journey"));
        assert!(is_plain_component("Journey Collector's Edition"));
        for bad in ["", ".", "..", "../x", "a/b", r"a\b", "/abs", r"C:\x", "C:"] {
            assert!(!is_plain_component(bad), "{bad:?}");
        }
    }
}
