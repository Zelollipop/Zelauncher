//! Steam accounts on this machine and their Journey save folders.

use std::path::PathBuf;

use crate::APP_ID;
use crate::env::HostEnv;
use crate::install::SteamInstall;
use crate::vdf::Vdf;

/// Offset between a 64-bit individual SteamID and its 32-bit account id.
pub const STEAM_ID64_BASE: u64 = 76_561_197_960_265_728;

/// A Steam account known to this installation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SteamAccount {
    /// 32-bit account id (the `userdata/<id>` folder name).
    pub account_id: u32,
    /// 64-bit SteamID.
    pub steam_id64: u64,
    /// Public display name (from `loginusers.vdf` or `localconfig.vdf`).
    pub persona_name: Option<String>,
    /// Login name. Private: never display it by default.
    pub account_name: Option<String>,
    /// `MostRecent` flag of `loginusers.vdf` (absent in newer Steam).
    pub most_recent: bool,
    /// Last login, Unix seconds.
    pub timestamp: Option<u64>,
    /// `userdata/<id>/638230/remote` — where Steam keeps this account's `SAVE.BIN`.
    /// May not exist yet if the account never launched Journey.
    pub remote_dir: PathBuf,
    /// Whether `remote_dir/SAVE.BIN` exists.
    pub has_save: bool,
}

impl SteamAccount {
    /// A label safe to show: persona name, else the numeric id.
    pub fn display_name(&self) -> String {
        self.persona_name
            .clone()
            .unwrap_or_else(|| self.account_id.to_string())
    }
}

/// Convert a 64-bit SteamID to its account id.
pub fn account_id_from_steam_id64(id: u64) -> Option<u32> {
    id.checked_sub(STEAM_ID64_BASE)
        .and_then(|d| u32::try_from(d).ok())
}

/// Accounts of an installation: the union of numeric `userdata/` folders and `loginusers.vdf`
/// entries, sorted by account id.
pub fn find_accounts(install: &SteamInstall) -> Vec<SteamAccount> {
    let userdata = install.root.join("userdata");
    let mut ids: Vec<u32> = std::fs::read_dir(&userdata)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_dir())
        .filter_map(|e| e.file_name().to_str()?.parse::<u32>().ok())
        .filter(|&id| id != 0) // userdata/0 is the anonymous profile
        .collect();

    let login = Vdf::read_file(&install.root.join("config/loginusers.vdf")).ok();
    let users = login.as_ref().and_then(|v| v.get("users"));
    if let Some(users) = users {
        for (sid, _) in users.entries() {
            if let Some(id) = sid.parse().ok().and_then(account_id_from_steam_id64) {
                ids.push(id);
            }
        }
    }
    ids.sort_unstable();
    ids.dedup();

    ids.into_iter()
        .map(|account_id| {
            let steam_id64 = STEAM_ID64_BASE + u64::from(account_id);
            let entry = users.and_then(|u| u.get(&steam_id64.to_string()));
            let s = |k: &str| {
                entry
                    .and_then(|e| e.str_at(&[k]))
                    .filter(|v| !v.is_empty())
                    .map(str::to_owned)
            };
            let persona_name =
                s("PersonaName").or_else(|| persona_from_localconfig(install, account_id));
            let remote_dir = userdata
                .join(account_id.to_string())
                .join(APP_ID.to_string())
                .join("remote");
            SteamAccount {
                account_id,
                steam_id64,
                persona_name,
                account_name: s("AccountName"),
                most_recent: s("MostRecent").as_deref() == Some("1"),
                timestamp: s("Timestamp").and_then(|t| t.parse().ok()),
                has_save: remote_dir.join("SAVE.BIN").is_file(),
                remote_dir,
            }
        })
        .collect()
}

fn persona_from_localconfig(install: &SteamInstall, id: u32) -> Option<String> {
    let path = install
        .root
        .join("userdata")
        .join(id.to_string())
        .join("config/localconfig.vdf");
    let vdf = Vdf::read_file(&path).ok()?;
    vdf.str_at(&["UserLocalConfigStore", "friends", "PersonaName"])
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

/// How the active account was determined, most reliable first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveSource {
    /// Steam is running and reports this user (`ActiveProcess/ActiveUser`).
    RunningSteam,
    /// The account Steam logs into automatically (`AutoLoginUser`).
    AutoLogin,
    /// `MostRecent` flag in `loginusers.vdf`.
    MostRecent,
    /// Latest login timestamp in `loginusers.vdf`.
    LatestLogin,
}

/// The account Journey will most likely run under, i.e. whose save Steam will load.
pub fn active_account(
    env: &HostEnv,
    install: &SteamInstall,
    accounts: &[SteamAccount],
) -> Option<(u32, ActiveSource)> {
    let known = |id: u32| accounts.iter().any(|a| a.account_id == id);
    let reg = install
        .registry_vdf
        .as_ref()
        .and_then(|p| Vdf::read_file(p).ok());
    let hkcu_steam = reg
        .as_ref()
        .and_then(|r| r.at(&["Registry", "HKCU", "Software", "Valve", "Steam"]));

    let running = env.registry.active_user.or_else(|| {
        hkcu_steam
            .and_then(|s| s.str_at(&["ActiveProcess", "ActiveUser"]))
            .and_then(parse_u32)
    });
    if let Some(id) = running.filter(|&id| id != 0 && known(id)) {
        return Some((id, ActiveSource::RunningSteam));
    }

    let auto = env.registry.auto_login_user.clone().or_else(|| {
        hkcu_steam
            .and_then(|s| s.str_at(&["AutoLoginUser"]))
            .map(str::to_owned)
    });
    if let Some(name) = auto.filter(|n| !n.is_empty()) {
        let hit = accounts.iter().find(|a| {
            a.account_name
                .as_deref()
                .is_some_and(|n| n.eq_ignore_ascii_case(&name))
        });
        if let Some(a) = hit {
            return Some((a.account_id, ActiveSource::AutoLogin));
        }
    }

    if let Some(a) = accounts.iter().find(|a| a.most_recent) {
        return Some((a.account_id, ActiveSource::MostRecent));
    }
    accounts
        .iter()
        .filter(|a| a.timestamp.is_some())
        .max_by_key(|a| a.timestamp)
        .map(|a| (a.account_id, ActiveSource::LatestLogin))
}

/// Registry DWORDs appear as decimal or `0x` hex strings in `registry.vdf`.
fn parse_u32(v: &str) -> Option<u32> {
    match v.strip_prefix("0x").or_else(|| v.strip_prefix("0X")) {
        Some(hex) => u32::from_str_radix(hex, 16).ok(),
        None => v.parse().ok(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steam_id_conversion() {
        assert_eq!(
            account_id_from_steam_id64(76_561_198_083_722_517),
            Some(123_456_789)
        );
        assert_eq!(account_id_from_steam_id64(5), None);
        assert_eq!(
            account_id_from_steam_id64(STEAM_ID64_BASE + u64::from(u32::MAX) + 1),
            None
        );
    }

    #[test]
    fn dword_parsing() {
        assert_eq!(parse_u32("123456789"), Some(123_456_789));
        assert_eq!(parse_u32("0x0882645a"), Some(0x0882_645a));
        assert_eq!(parse_u32("nope"), None);
    }
}
