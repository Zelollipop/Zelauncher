//! Application logic behind the commands, free of Tauri so it can be unit-tested.
//!
//! Every path that arrives from the UI is re-validated here before it is stored or used.

use std::path::{Path, PathBuf};

use save_engine::{Level, RobeColor};
use serde::Serialize;
use steam_manager::{ActiveSource, Detection, InstallKind, SaveDirKind};

use crate::config::{Account, Config, MAX_ACCOUNTS, MAX_SAVE_DIRS, SaveChoice, clean_label};

/// Error shown to the user (serialized as a plain string).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppError(pub String);

impl Serialize for AppError {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.0)
    }
}

impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

macro_rules! impl_from {
    ($($t:ty),*) => {$(
        impl From<$t> for AppError {
            fn from(e: $t) -> AppError { AppError(e.to_string()) }
        }
    )*};
}
impl_from!(
    steam_manager::Error,
    robe_manager::Error,
    save_engine::ValueError,
    save_engine::SaveError,
    std::io::Error,
    String
);

/// Result alias.
pub type AppResult<T> = Result<T, AppError>;

/// Detected Steam install.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SteamView {
    /// Steam root.
    pub root: PathBuf,
    /// `native`, `flatpak` or `snap`.
    pub kind: &'static str,
}

/// Detected game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GameView {
    /// Game folder.
    pub dir: PathBuf,
    /// Steam build id.
    pub build_id: Option<String>,
}

/// Detected Steam account.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DetectedAccount {
    /// 32-bit account id.
    pub account_id: u32,
    /// Persona name or id.
    pub name: String,
    /// A Journey save exists in its Steam folder.
    pub has_save: bool,
    /// Where saves would be written.
    pub save_dirs: Vec<PathBuf>,
    /// Steam's current / most recent user.
    pub active: bool,
}

/// What auto-detection found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DetectionView {
    /// Steam install used.
    pub steam: Option<SteamView>,
    /// Journey install.
    pub game: Option<GameView>,
    /// Accounts that played Steam games on this machine.
    pub accounts: Vec<DetectedAccount>,
    /// How the active account was found.
    pub active_source: Option<&'static str>,
    /// Local (non-Steam-Cloud) save folder.
    pub local_save_dir: Option<PathBuf>,
}

/// Turn a detection into the UI view.
pub fn detection_view(d: &Detection) -> DetectionView {
    let local = d.local_save.as_ref();
    DetectionView {
        steam: d.install.as_ref().map(|i| SteamView {
            root: i.root.clone(),
            kind: match i.kind {
                InstallKind::Native => "native",
                InstallKind::Flatpak => "flatpak",
                InstallKind::Snap => "snap",
            },
        }),
        game: d.game.as_ref().map(|g| GameView {
            dir: g.dir.clone(),
            build_id: g.build_id.clone(),
        }),
        accounts: d
            .accounts
            .iter()
            .map(|a| DetectedAccount {
                account_id: a.account_id,
                name: a.display_name(),
                has_save: a.has_save,
                save_dirs: steam_manager::save_targets(a, local)
                    .into_iter()
                    .map(|t| t.dir)
                    .collect(),
                active: d.active.is_some_and(|(id, _)| id == a.account_id),
            })
            .collect(),
        active_source: d.active.map(|(_, s)| match s {
            ActiveSource::RunningSteam => "running-steam",
            ActiveSource::AutoLogin => "auto-login",
            ActiveSource::MostRecent => "most-recent",
            ActiveSource::LatestLogin => "latest-login",
        }),
        local_save_dir: local.map(|l| l.path.clone()),
    }
}

/// Add newly detected Steam accounts and refresh the folders of those the user did not edit.
/// Accounts that are no longer detected are kept (the user removes them explicitly).
pub fn sync_accounts(cfg: &mut Config, view: &DetectionView) {
    for d in &view.accounts {
        let id = format!("steam-{}", d.account_id);
        let room = cfg.accounts.len() < MAX_ACCOUNTS;
        match cfg.accounts.iter_mut().find(|a| a.id == id) {
            Some(a) if !a.paths_edited => a.save_dirs.clone_from(&d.save_dirs),
            Some(_) => {}
            None if room => cfg.accounts.push(Account {
                id,
                label: clean_label(&d.name).unwrap_or_else(|_| d.account_id.to_string()),
                steam_account_id: Some(d.account_id),
                save_dirs: d.save_dirs.clone(),
                paths_edited: false,
            }),
            None => {}
        }
    }
    if cfg.active().is_none() {
        let detected_active = view
            .accounts
            .iter()
            .find(|a| a.active)
            .map(|a| format!("steam-{}", a.account_id));
        cfg.active_account = detected_active
            .filter(|id| cfg.accounts.iter().any(|a| &a.id == id))
            .or_else(|| cfg.accounts.first().map(|a| a.id.clone()));
    }
}

/// Live validation result for a folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DirCheck {
    /// Folder is acceptable.
    pub ok: bool,
    /// Canonical folder when valid, else the input.
    pub path: PathBuf,
    /// What was found / what is wrong.
    pub message: String,
    /// Game build id (game folders inside a Steam library).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub build_id: Option<String>,
    /// `steam` or `local` (save folders).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub save_kind: Option<&'static str>,
    /// A `SAVE.BIN` exists (save folders).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub has_save: Option<bool>,
}

fn require_absolute(p: &Path) -> Result<(), DirCheck> {
    if p.as_os_str().is_empty() || !p.is_absolute() {
        return Err(DirCheck {
            ok: false,
            path: p.to_path_buf(),
            message: "enter a full folder path".into(),
            build_id: None,
            save_kind: None,
            has_save: None,
        });
    }
    Ok(())
}

/// Validate a Journey folder.
pub fn check_game_dir(p: &Path) -> DirCheck {
    if let Err(c) = require_absolute(p) {
        return c;
    }
    match steam_manager::validate_game_dir(p) {
        Ok(dir) => {
            let build_id = steam_manager::game_build_id(&dir);
            let message = match &build_id {
                Some(b) => format!("Journey found (build {b})"),
                None => "Journey found (not inside a Steam library: build unknown)".into(),
            };
            DirCheck {
                ok: true,
                path: dir,
                message,
                build_id,
                save_kind: None,
                has_save: None,
            }
        }
        Err(e) => DirCheck {
            ok: false,
            path: p.to_path_buf(),
            message: e.to_string(),
            build_id: None,
            save_kind: None,
            has_save: None,
        },
    }
}

/// Validate a save folder.
pub fn check_save_dir(p: &Path) -> DirCheck {
    if let Err(c) = require_absolute(p) {
        return c;
    }
    match steam_manager::validate_save_dir(p) {
        Ok(v) => {
            let kind = match v.kind {
                SaveDirKind::SteamRemote { .. } => "steam",
                SaveDirKind::Local => "local",
            };
            let message = format!(
                "{} save folder{}",
                if kind == "steam" { "Steam" } else { "Local" },
                if v.has_save {
                    ", contains a SAVE.BIN"
                } else {
                    ", no save yet"
                }
            );
            DirCheck {
                ok: true,
                path: v.dir,
                message,
                build_id: None,
                save_kind: Some(kind),
                has_save: Some(v.has_save),
            }
        }
        Err(e) => DirCheck {
            ok: false,
            path: p.to_path_buf(),
            message: e.to_string(),
            build_id: None,
            save_kind: None,
            has_save: None,
        },
    }
}

fn validated_save_dirs(dirs: &[PathBuf]) -> AppResult<Vec<PathBuf>> {
    if dirs.is_empty() || dirs.len() > MAX_SAVE_DIRS {
        return Err(AppError(format!(
            "choose 1 to {MAX_SAVE_DIRS} save folders"
        )));
    }
    let mut out: Vec<PathBuf> = Vec::new();
    for d in dirs {
        let c = check_save_dir(d);
        if !c.ok {
            return Err(AppError(c.message));
        }
        if !out.contains(&c.path) {
            out.push(c.path);
        }
    }
    Ok(out)
}

/// Finish first-run setup with a game folder (re-validated here).
pub fn complete_setup(cfg: &mut Config, game_dir: &Path) -> AppResult<()> {
    let c = check_game_dir(game_dir);
    if !c.ok {
        return Err(AppError(c.message));
    }
    if cfg.accounts.is_empty() {
        return Err(AppError(
            "add at least one save target (Steam account or save folder)".into(),
        ));
    }
    cfg.game_dir = Some(c.path);
    cfg.setup_complete = true;
    if cfg.active().is_none() {
        cfg.active_account = cfg.accounts.first().map(|a| a.id.clone());
    }
    Ok(())
}

/// Add a manual account. Returns its id.
pub fn add_account(cfg: &mut Config, label: &str, save_dirs: &[PathBuf]) -> AppResult<String> {
    if cfg.accounts.len() >= MAX_ACCOUNTS {
        return Err(AppError(format!("at most {MAX_ACCOUNTS} accounts")));
    }
    let label = clean_label(label)?;
    let save_dirs = validated_save_dirs(save_dirs)?;
    let id = cfg.next_custom_id();
    cfg.accounts.push(Account {
        id: id.clone(),
        label,
        steam_account_id: None,
        save_dirs,
        paths_edited: true,
    });
    if cfg.active().is_none() {
        cfg.active_account = Some(id.clone());
    }
    Ok(id)
}

/// Rename an account and/or replace its save folders.
pub fn update_account(
    cfg: &mut Config,
    id: &str,
    label: Option<&str>,
    save_dirs: Option<&[PathBuf]>,
) -> AppResult<()> {
    let label = label.map(clean_label).transpose()?;
    let dirs = save_dirs.map(validated_save_dirs).transpose()?;
    let a = cfg
        .accounts
        .iter_mut()
        .find(|a| a.id == id)
        .ok_or_else(|| AppError(format!("no account {id:?}")))?;
    if let Some(l) = label {
        a.label = l;
    }
    if let Some(d) = dirs {
        a.save_dirs = d;
        a.paths_edited = true;
    }
    Ok(())
}

/// Remove an account (configuration only: no file is touched).
pub fn remove_account(cfg: &mut Config, id: &str) -> AppResult<()> {
    let before = cfg.accounts.len();
    cfg.accounts.retain(|a| a.id != id);
    if cfg.accounts.len() == before {
        return Err(AppError(format!("no account {id:?}")));
    }
    if cfg.active_account.as_deref() == Some(id) {
        cfg.active_account = cfg.accounts.first().map(|a| a.id.clone());
    }
    Ok(())
}

/// Select the account to write saves for.
pub fn set_active_account(cfg: &mut Config, id: &str) -> AppResult<()> {
    if !cfg.accounts.iter().any(|a| a.id == id) {
        return Err(AppError(format!("no account {id:?}")));
    }
    cfg.active_account = Some(id.to_owned());
    Ok(())
}

/// One row of the scarf-limit table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LevelInfo {
    /// Level value 1..=11.
    pub level: u8,
    /// Display name.
    pub name: &'static str,
    /// A regular chapter (1–6).
    pub standard: bool,
    /// Longest scarf possible when entering the level in a red robe.
    pub max_scarf_red: u8,
    /// Same in a white robe.
    pub max_scarf_white: u8,
}

/// Levels with their scarf limits (for the scarf slider).
pub fn levels() -> Vec<LevelInfo> {
    Level::all()
        .map(|l| LevelInfo {
            level: l.get(),
            name: l.name(),
            standard: l.is_standard(),
            max_scarf_red: save_engine::max_scarf(l, RobeColor::Red).get(),
            max_scarf_white: save_engine::max_scarf(l, RobeColor::White).get(),
        })
        .collect()
}

/// A generated save, ready to write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Generated {
    /// `SAVE.BIN` bytes.
    pub bytes: Vec<u8>,
    /// The scarf is within what the game allows at that level.
    pub scarf_reachable: bool,
}

/// Generate a save from the current choice and mode.
pub fn generate(choice: SaveChoice, cfg: &Config) -> AppResult<Generated> {
    let sc = choice.to_config()?;
    let bytes = save_engine::generate_with(save_engine::template(), &sc, cfg.save_mode.into())?;
    Ok(Generated {
        bytes,
        scarf_reachable: sc.scarf_is_reachable(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    fn save_dirs(tmp: &Path, id: u32) -> (PathBuf, PathBuf) {
        let remote = tmp.join(format!("Steam/userdata/{id}/638230/remote"));
        let local = tmp.join("pfx/AppData/Local/Annapurna Interactive/Journey/Steam");
        std::fs::create_dir_all(&remote).unwrap();
        std::fs::create_dir_all(&local).unwrap();
        (remote, local)
    }

    fn view(accounts: Vec<DetectedAccount>) -> DetectionView {
        DetectionView {
            steam: None,
            game: None,
            accounts,
            active_source: None,
            local_save_dir: None,
        }
    }

    fn det(id: u32, name: &str, active: bool, dirs: Vec<PathBuf>) -> DetectedAccount {
        DetectedAccount {
            account_id: id,
            name: name.into(),
            has_save: false,
            save_dirs: dirs,
            active,
        }
    }

    #[test]
    fn sync_adds_refreshes_and_respects_edits() {
        let mut cfg = Config::default();
        sync_accounts(
            &mut cfg,
            &view(vec![
                det(1, "Main", false, vec!["/a".into()]),
                det(2, "Alt", true, vec!["/b".into()]),
            ]),
        );
        assert_eq!(cfg.accounts.len(), 2);
        assert_eq!(cfg.active_account.as_deref(), Some("steam-2"));
        cfg.accounts[0].label = "Renamed".into();
        cfg.accounts[1].paths_edited = true;
        cfg.accounts[1].save_dirs = vec!["/mine".into()];
        sync_accounts(
            &mut cfg,
            &view(vec![
                det(1, "Main", false, vec!["/a2".into()]),
                det(2, "Alt", true, vec!["/b2".into()]),
            ]),
        );
        assert_eq!(cfg.accounts[0].label, "Renamed");
        assert_eq!(cfg.accounts[0].save_dirs, vec![PathBuf::from("/a2")]);
        assert_eq!(cfg.accounts[1].save_dirs, vec![PathBuf::from("/mine")]);
        // Undetected accounts are kept.
        sync_accounts(&mut cfg, &view(vec![]));
        assert_eq!(cfg.accounts.len(), 2);
    }

    #[test]
    fn manual_accounts_are_validated() {
        let tmp = tempfile::TempDir::new().unwrap();
        let (remote, local) = save_dirs(tmp.path(), 42);
        let mut cfg = Config::default();
        let id = add_account(
            &mut cfg,
            " Alt 1 ",
            &[remote.clone(), local.clone(), remote.clone()],
        )
        .unwrap();
        assert_eq!(id, "custom-1");
        let a = cfg.active().unwrap();
        assert_eq!(a.label, "Alt 1");
        assert_eq!(a.save_dirs.len(), 2, "duplicates removed");
        // Arbitrary folders are refused: saves can only go to real save locations.
        for bad in [
            tmp.path().to_path_buf(),
            PathBuf::from("relative/dir"),
            tmp.path().join("missing"),
        ] {
            assert!(
                add_account(&mut cfg, "x", std::slice::from_ref(&bad)).is_err(),
                "{bad:?}"
            );
        }
        assert!(add_account(&mut cfg, "", std::slice::from_ref(&remote)).is_err());
        assert!(add_account(&mut cfg, "x", &[]).is_err());
        update_account(&mut cfg, &id, Some("Alt one"), None).unwrap();
        assert!(update_account(&mut cfg, &id, None, Some(&[tmp.path().to_path_buf()])).is_err());
        assert_eq!(cfg.accounts[0].label, "Alt one");
        let id2 = add_account(&mut cfg, "Second", &[local]).unwrap();
        set_active_account(&mut cfg, &id2).unwrap();
        remove_account(&mut cfg, &id2).unwrap();
        assert_eq!(cfg.active_account.as_deref(), Some("custom-1"));
        assert!(set_active_account(&mut cfg, "nope").is_err());
        assert!(remove_account(&mut cfg, "nope").is_err());
    }

    #[test]
    fn game_dir_checks_and_setup() {
        let tmp = tempfile::TempDir::new().unwrap();
        let lib = tmp.path().join("lib/steamapps");
        let game = lib.join("common/Journey");
        assert!(!check_game_dir(&game).ok);
        assert!(!check_game_dir(Path::new("relative")).ok);
        std::fs::create_dir_all(game.join("Data/Wads")).unwrap();
        std::fs::create_dir_all(game.join("Data/Textures/Bin")).unwrap();
        std::fs::write(game.join("Journey.exe"), b"MZ").unwrap();
        let c = check_game_dir(&game);
        assert!(c.ok && c.build_id.is_none(), "{c:?}");
        std::fs::write(
            lib.join("appmanifest_638230.acf"),
            "\"AppState\"\n{\n\"installdir\" \"Journey\"\n\"buildid\" \"5289039\"\n}\n",
        )
        .unwrap();
        assert_eq!(check_game_dir(&game).build_id.as_deref(), Some("5289039"));

        let mut cfg = Config::default();
        assert!(complete_setup(&mut cfg, &game).is_err(), "needs an account");
        let (remote, _) = save_dirs(tmp.path(), 7);
        add_account(&mut cfg, "Main", &[remote]).unwrap();
        assert!(complete_setup(&mut cfg, &tmp.path().join("nope")).is_err());
        complete_setup(&mut cfg, &game).unwrap();
        assert!(cfg.setup_complete);
        assert_eq!(cfg.game_dir, Some(game.canonicalize().unwrap()));
    }

    #[test]
    fn levels_and_generation() {
        let l = levels();
        assert_eq!(l.len(), 11);
        assert_eq!(
            (l[0].name, l[0].max_scarf_red, l[0].max_scarf_white),
            ("Broken Bridge", 7, 13)
        );
        assert_eq!(
            (l[8].level, l[8].max_scarf_red, l[8].max_scarf_white),
            (9, 11, 17)
        );
        let cfg = Config::default();
        let g = generate(
            SaveChoice {
                level: 3,
                robe: 5,
                scarf: 24,
                symbol: 20,
            },
            &cfg,
        )
        .unwrap();
        assert!(g.scarf_reachable);
        let info = save_engine::parse(&g.bytes).unwrap();
        assert_eq!(info.config().unwrap().scarf.get(), 24);
        assert!(
            !generate(
                SaveChoice {
                    level: 3,
                    robe: 0,
                    scarf: 30,
                    symbol: 0
                },
                &cfg
            )
            .unwrap()
            .scarf_reachable
        );
        assert!(
            generate(
                SaveChoice {
                    level: 0,
                    robe: 0,
                    scarf: 0,
                    symbol: 0
                },
                &cfg
            )
            .is_err()
        );
    }
}
