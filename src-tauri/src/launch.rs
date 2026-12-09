//! The Launch pipeline, step by step (the UI runs the steps in order and shows each result):
//! 1. `check`: game folder, Steam, Journey not running, Steam's account = the save's account;
//! 2. robe: the robe chosen for the save's colour, or the original (`RobeLib::apply_for_launch`);
//! 3. save: `SAVE.BIN` into the account's folders, with backups (`saves.rs`);
//! 4. start: Journey through Steam.
//!
//! A step that needs the user's consent is `blocked` with an `action` the UI offers as a button;
//! running the step again with that option continues.

use std::path::PathBuf;

use serde::Serialize;
use steam_manager::{ActiveSource, Detection};

use crate::config::{Account, Config};

/// Result of one step.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StepResult {
    /// `ok`, `blocked` (needs the user's consent: see `action`) or `failed`.
    pub status: &'static str,
    /// What happened, for the user.
    pub detail: String,
    /// For `blocked`: `ignore_account`, `force_robe`, `allow_unknown` or `adopt_robe`.
    pub action: Option<&'static str>,
}

impl StepResult {
    /// Success.
    pub fn ok(detail: impl Into<String>) -> StepResult {
        StepResult {
            status: "ok",
            detail: detail.into(),
            action: None,
        }
    }

    /// Failure.
    pub fn failed(detail: impl Into<String>) -> StepResult {
        StepResult {
            status: "failed",
            detail: detail.into(),
            action: None,
        }
    }

    /// Needs consent.
    pub fn blocked(detail: impl Into<String>, action: &'static str) -> StepResult {
        StepResult {
            status: "blocked",
            detail: detail.into(),
            action: Some(action),
        }
    }
}

/// The Steam account a save target belongs to: its own id, or the id in a
/// `userdata/<id>/638230/remote` save folder.
pub fn steam_id_of(account: &Account) -> Option<u32> {
    account.steam_account_id.or_else(|| {
        account.save_dirs.iter().find_map(|d| {
            let parts: Vec<_> = d.components().collect();
            parts.windows(4).find_map(|w| {
                let name = |i: usize| w[i].as_os_str().to_str();
                (name(0) == Some("userdata")
                    && name(2) == Some("638230")
                    && name(3) == Some("remote"))
                .then(|| name(1)?.parse().ok())
                .flatten()
            })
        })
    })
}

/// Step 1. `running` = Journey is running; `ignore_account` = the user chose "Launch anyway".
pub fn check(cfg: &Config, d: &Detection, running: bool, ignore_account: bool) -> StepResult {
    let Some(game) = &cfg.game_dir else {
        return StepResult::failed("Choose the Journey folder in Settings first.");
    };
    if !crate::service::check_game_dir(game).ok {
        return StepResult::failed(format!(
            "Journey was not found in {} (Settings → Journey folder).",
            game.display()
        ));
    }
    if d.install.is_none() {
        return StepResult::failed("Steam was not found: Journey is started through Steam.");
    }
    if running {
        return StepResult::failed(
            "Journey is already running. Close it first: the save and robe cannot be changed while it runs.",
        );
    }
    let Some(account) = cfg.active() else {
        return StepResult::failed("Choose the account to play on first.");
    };
    if !ignore_account
        && let (Some(target), Some((active, source))) = (steam_id_of(account), d.active)
        && target != active
    {
        let name = d
            .accounts
            .iter()
            .find(|a| a.account_id == active)
            .map_or_else(|| active.to_string(), |a| a.display_name());
        let verb = if source == ActiveSource::RunningSteam {
            "is logged in as"
        } else {
            "will probably start as"
        };
        return StepResult::blocked(
            format!(
                "Steam {verb} {name}, but the save is for {}. Journey would load {name}'s save. \
                 Switch accounts in Steam, or launch anyway.",
                account.label
            ),
            "ignore_account",
        );
    }
    StepResult::ok(format!("Ready to play on {}", account.label))
}

/// Map a robe step error to a step result.
pub fn robe_error(e: &robe_manager::Error) -> StepResult {
    match e {
        robe_manager::Error::GameFilesChanged(_) => StepResult::blocked(
            format!(
                "{e}. Another tool may have installed a robe; continuing replaces those files with the chosen robe."
            ),
            "force_robe",
        ),
        robe_manager::Error::UnknownBuild(_) => StepResult::blocked(e.to_string(), "allow_unknown"),
        robe_manager::Error::ForeignRobe(_) => StepResult::blocked(
            format!(
                "{e}. Zelauncher needs the original files once, to be able to put them back. It can keep your robe and install it again afterwards"
            ),
            "adopt_robe",
        ),
        _ => StepResult::failed(e.to_string()),
    }
}

/// The account's save folders, and its id (for backups).
pub fn save_target(cfg: &Config) -> Option<(String, Vec<PathBuf>)> {
    cfg.active().map(|a| (a.id.clone(), a.save_dirs.clone()))
}

/// Summarise the written save folders.
pub fn saved_detail(label: &str, written: &[crate::saves::Written]) -> String {
    let backed = written.iter().filter(|w| w.backed_up).count();
    let mut s = format!(
        "SAVE.BIN written for {label} ({} folder{})",
        written.len(),
        if written.len() == 1 { "" } else { "s" }
    );
    if backed > 0 {
        s.push_str("; the previous save was backed up");
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;
    use steam_manager::{InstallKind, SteamInstall};

    fn detection(active: Option<(u32, ActiveSource)>) -> Detection {
        Detection {
            installs: vec![],
            install: Some(SteamInstall {
                root: PathBuf::from("/steam"),
                kind: InstallKind::Native,
                registry_vdf: None,
            }),
            game: None,
            accounts: vec![],
            active,
            local_save: None,
        }
    }

    fn config(tmp: &Path) -> Config {
        let game = tmp.join("lib/steamapps/common/Journey");
        std::fs::create_dir_all(game.join("Data/Wads")).unwrap();
        std::fs::create_dir_all(game.join("Data/Textures/Bin")).unwrap();
        std::fs::write(game.join("Journey.exe"), b"MZ").unwrap();
        Config {
            game_dir: Some(game),
            accounts: vec![Account {
                id: "custom-1".into(),
                label: "Main".into(),
                steam_account_id: None,
                save_dirs: vec![PathBuf::from("/s/Steam/userdata/42/638230/remote")],
                paths_edited: true,
            }],
            active_account: Some("custom-1".into()),
            ..Config::default()
        }
    }

    #[test]
    fn checks_in_order() {
        let tmp = tempfile::TempDir::new().unwrap();
        let cfg = config(tmp.path());
        assert_eq!(steam_id_of(cfg.active().unwrap()), Some(42));
        let ok = check(
            &cfg,
            &detection(Some((42, ActiveSource::RunningSteam))),
            false,
            false,
        );
        assert_eq!(ok.status, "ok", "{ok:?}");
        assert_eq!(check(&cfg, &detection(None), true, false).status, "failed");
        let mut no_steam = detection(None);
        no_steam.install = None;
        assert_eq!(check(&cfg, &no_steam, false, false).status, "failed");
        let mut no_game = cfg.clone();
        no_game.game_dir = None;
        assert_eq!(
            check(&no_game, &detection(None), false, false).status,
            "failed"
        );

        // Another account in Steam: blocked until the user says to launch anyway.
        let other = detection(Some((7, ActiveSource::RunningSteam)));
        let b = check(&cfg, &other, false, false);
        assert_eq!((b.status, b.action), ("blocked", Some("ignore_account")));
        assert!(b.detail.contains("is logged in as 7"), "{}", b.detail);
        assert_eq!(check(&cfg, &other, false, true).status, "ok");
        let guess = check(
            &cfg,
            &detection(Some((7, ActiveSource::AutoLogin))),
            false,
            false,
        );
        assert!(guess.detail.contains("will probably start as"));
    }

    #[test]
    fn robe_errors_offer_the_right_action() {
        let changed = robe_error(&robe_manager::Error::GameFilesChanged(vec!["x".into()]));
        assert_eq!(changed.action, Some("force_robe"));
        let unknown = robe_error(&robe_manager::Error::UnknownBuild("1".into()));
        assert_eq!(unknown.action, Some("allow_unknown"));
        let foreign = robe_error(&robe_manager::Error::ForeignRobe("x".into()));
        assert_eq!(foreign.action, Some("adopt_robe"));
        assert_eq!(
            robe_error(&robe_manager::Error::Path("x".into())).status,
            "failed"
        );
    }
}
