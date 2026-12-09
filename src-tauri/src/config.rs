//! Persisted settings (`config.json`).
//!
//! Loading never fails: unknown fields are ignored, missing ones take defaults, out-of-range values
//! are reset, and an unreadable file is kept aside as `config.json.bad-<time>` instead of being lost.
//! Saving is atomic.

use std::path::{Path, PathBuf};

use save_engine::{Level, PatchMode, Robe, RobeColor, SaveConfig, Scarf, Symbol};
use serde::{Deserialize, Serialize};

/// Current config schema version.
pub const CONFIG_VERSION: u32 = 1;
/// Most accounts kept.
pub const MAX_ACCOUNTS: usize = 64;
/// Most save folders per account.
pub const MAX_SAVE_DIRS: usize = 4;
/// Longest account label.
pub const MAX_LABEL: usize = 64;

/// How generated saves are written (see `save_engine::PatchMode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SaveMode {
    /// Editable fields plus the mirrors real saves keep in step (recommended).
    #[default]
    Full,
    /// Exactly the four bytes Arckoor's editor writes.
    Arckoor,
}

impl From<SaveMode> for PatchMode {
    fn from(m: SaveMode) -> PatchMode {
        match m {
            SaveMode::Full => PatchMode::Full,
            SaveMode::Arckoor => PatchMode::Arckoor,
        }
    }
}

/// Which background art is shown (and whether the UI uses its light or dark styling).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    /// Follow the system's light/dark setting.
    #[default]
    System,
    /// Always the sunny desert.
    Day,
    /// Always the night desert.
    Night,
}

/// The save the user is building, as raw values (validated by [`SaveChoice::to_config`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveChoice {
    /// Level 1..=11.
    pub level: u8,
    /// Robe 0..=6 (0–3 red tiers 1–4, 4–6 white tiers 2–4).
    pub robe: u8,
    /// Scarf 0..=30.
    pub scarf: u8,
    /// Symbol 0..=20.
    pub symbol: u8,
}

impl Default for SaveChoice {
    fn default() -> SaveChoice {
        // Broken Bridge, red tier 1, the longest scarf possible there, first symbol.
        let level = Level::new(1).expect("valid");
        SaveChoice {
            level: 1,
            robe: 0,
            scarf: save_engine::max_scarf(level, RobeColor::Red).get(),
            symbol: 0,
        }
    }
}

impl SaveChoice {
    /// Validate into a [`SaveConfig`].
    pub fn to_config(self) -> Result<SaveConfig, save_engine::ValueError> {
        Ok(SaveConfig {
            level: Level::new(self.level)?,
            robe: Robe::from_raw(u32::from(self.robe))?,
            scarf: Scarf::new(self.scarf)?,
            symbol: Symbol::new(self.symbol)?,
        })
    }
}

/// A save target the user can pick before launching.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Account {
    /// Stable id: `steam-<account id>` for discovered accounts, `custom-<n>` for manual ones.
    pub id: String,
    /// Display label (user-editable).
    pub label: String,
    /// Steam account id (32-bit), if a Steam account.
    #[serde(default)]
    pub steam_account_id: Option<u32>,
    /// Folders that receive `SAVE.BIN`.
    #[serde(default)]
    pub save_dirs: Vec<PathBuf>,
    /// The user changed `save_dirs` by hand; detection then leaves them alone.
    #[serde(default)]
    pub paths_edited: bool,
}

/// All settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// [`CONFIG_VERSION`].
    pub version: u32,
    /// First-run setup finished.
    pub setup_complete: bool,
    /// Journey installation folder.
    pub game_dir: Option<PathBuf>,
    /// Save targets.
    pub accounts: Vec<Account>,
    /// Selected account id.
    pub active_account: Option<String>,
    /// Save being built.
    pub save: SaveChoice,
    /// How saves are written.
    #[serde(deserialize_with = "or_default")]
    pub save_mode: SaveMode,
    /// Custom robe chosen for the red robe; `None` = the original robe.
    pub robe_red: Option<String>,
    /// Custom robe chosen for the white robe; `None` = the original robe.
    pub robe_white: Option<String>,
    /// Day/night art and UI styling.
    #[serde(deserialize_with = "or_default")]
    pub theme: Theme,
    /// Show the user's own picture (`<data>/background`) instead of the Journey art.
    pub custom_background: bool,
}

impl Default for Config {
    fn default() -> Config {
        Config {
            version: CONFIG_VERSION,
            setup_complete: false,
            game_dir: None,
            accounts: Vec::new(),
            active_account: None,
            save: SaveChoice::default(),
            save_mode: SaveMode::default(),
            robe_red: None,
            robe_white: None,
            theme: Theme::default(),
            custom_background: false,
        }
    }
}

/// An unknown value (hand-edited, or from a newer version) falls back to the default instead of
/// making the whole file unreadable.
fn or_default<'de, D, T>(d: D) -> Result<T, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::de::DeserializeOwned + Default,
{
    let v = serde_json::Value::deserialize(d)?;
    Ok(T::deserialize(v).unwrap_or_default())
}

/// Check a user-entered label.
pub fn clean_label(label: &str) -> Result<String, String> {
    let t = label.trim();
    if t.is_empty() {
        return Err("the name cannot be empty".into());
    }
    if t.chars().count() > MAX_LABEL || t.chars().any(char::is_control) {
        return Err(format!(
            "the name must be at most {MAX_LABEL} characters, without control characters"
        ));
    }
    Ok(t.to_owned())
}

fn valid_account_id(id: &str) -> bool {
    (1..=40).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

impl Config {
    /// Repair anything out of range (after loading a file that may have been hand-edited).
    pub fn sanitize(&mut self) {
        self.version = CONFIG_VERSION;
        if self.save.to_config().is_err() {
            self.save = SaveChoice::default();
        }
        for r in [&mut self.robe_red, &mut self.robe_white] {
            if r.as_deref()
                .is_some_and(|r| !robe_manager::robe::valid_id(r))
            {
                *r = None;
            }
        }
        if self.game_dir.as_deref().is_some_and(|p| !p.is_absolute()) {
            self.game_dir = None;
        }
        let mut seen = std::collections::BTreeSet::new();
        self.accounts
            .retain(|a| valid_account_id(&a.id) && seen.insert(a.id.clone()));
        self.accounts.truncate(MAX_ACCOUNTS);
        for a in &mut self.accounts {
            a.label = clean_label(&a.label).unwrap_or_else(|_| a.id.clone());
            a.save_dirs.retain(|p| p.is_absolute());
            a.save_dirs.dedup();
            a.save_dirs.truncate(MAX_SAVE_DIRS);
        }
        if self
            .active_account
            .as_ref()
            .is_some_and(|id| !self.accounts.iter().any(|a| &a.id == id))
        {
            self.active_account = self.accounts.first().map(|a| a.id.clone());
        }
    }

    /// Load from `path`. Returns the config and a warning when the file had to be set aside.
    pub fn load(path: &Path) -> (Config, Option<String>) {
        let bytes = match safe_fs::read_capped(path, 1 << 20) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return (Config::default(), None),
            Err(e) => {
                return (
                    Config::default(),
                    Some(format!("could not read settings ({e}); using defaults")),
                );
            }
        };
        match serde_json::from_slice::<Config>(&bytes) {
            Ok(mut c) => {
                c.sanitize();
                (c, None)
            }
            Err(e) => {
                let stamp = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.as_secs());
                let aside = path.with_file_name(format!("config.json.bad-{stamp}"));
                let kept = std::fs::rename(path, &aside).is_ok();
                let msg = if kept {
                    format!(
                        "settings were unreadable ({e}); kept as {} and reset",
                        aside.display()
                    )
                } else {
                    format!("settings were unreadable ({e}); using defaults")
                };
                (Config::default(), Some(msg))
            }
        }
    }

    /// Save atomically.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        safe_fs::atomic_write(
            path,
            &serde_json::to_vec_pretty(self).expect("serializable"),
        )
    }

    /// The selected account.
    pub fn active(&self) -> Option<&Account> {
        let id = self.active_account.as_ref()?;
        self.accounts.iter().find(|a| &a.id == id)
    }

    /// Next free `custom-<n>` id.
    pub fn next_custom_id(&self) -> String {
        (1..)
            .map(|n| format!("custom-{n}"))
            .find(|id| !self.accounts.iter().any(|a| &a.id == id))
            .expect("unbounded")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_round_trip() {
        let tmp = tempfile::TempDir::new().unwrap();
        let p = tmp.path().join("sub/config.json");
        let (c, warn) = Config::load(&p);
        assert_eq!((c.clone(), warn), (Config::default(), None));
        assert_eq!(
            c.save,
            SaveChoice {
                level: 1,
                robe: 0,
                scarf: 7,
                symbol: 0
            }
        );
        let mut c = c;
        c.save_mode = SaveMode::Arckoor;
        c.accounts.push(Account {
            id: "steam-123".into(),
            label: "Main".into(),
            steam_account_id: Some(123),
            save_dirs: vec![tmp.path().join("remote")],
            paths_edited: false,
        });
        c.active_account = Some("steam-123".into());
        c.save(&p).unwrap();
        assert_eq!(Config::load(&p), (c, None));
    }

    #[test]
    fn hand_edited_values_are_repaired() {
        let tmp = tempfile::TempDir::new().unwrap();
        let p = tmp.path().join("config.json");
        // An absolute path on this OS (`/abs` alone is not absolute on Windows), JSON-escaped.
        let abs = serde_json::to_string(&tmp.path().join("abs")).unwrap();
        std::fs::write(
            &p,
            r#"{"save":{"level":12,"robe":0,"scarf":7,"symbol":0},"robe_red":"../x","robe_white":"ok-id","game_dir":"rel/dir",
               "accounts":[{"id":"a/b","label":"x"},{"id":"ok","label":"  ","save_dirs":["rel",ABS,ABS]},
                           {"id":"ok","label":"dup"}],
               "active_account":"gone","unknown_field":true,"level_art":"original",
               "save_mode":"bogus","theme":"sepia","custom_background":true}"#
                .replace("ABS", &abs),
        )
        .unwrap();
        let (c, warn) = Config::load(&p);
        assert!(warn.is_none());
        assert_eq!(c.save, SaveChoice::default());
        assert_eq!(c.robe_red, None);
        assert_eq!(c.robe_white.as_deref(), Some("ok-id"));
        assert_eq!(c.game_dir, None);
        assert_eq!(c.accounts.len(), 1);
        assert_eq!(c.accounts[0].label, "ok");
        assert_eq!(c.accounts[0].save_dirs.len(), 1);
        assert_eq!(c.active_account.as_deref(), Some("ok"));
        assert_eq!(
            c.save_mode,
            SaveMode::Full,
            "settings from older versions (level_art) are ignored"
        );
        assert_eq!(
            c.theme,
            Theme::System,
            "unknown theme falls back, the rest is kept"
        );
        assert!(c.custom_background);
    }

    #[test]
    fn corrupt_file_is_kept_aside() {
        let tmp = tempfile::TempDir::new().unwrap();
        let p = tmp.path().join("config.json");
        std::fs::write(&p, b"{ not json").unwrap();
        let (c, warn) = Config::load(&p);
        assert_eq!(c, Config::default());
        assert!(warn.unwrap().contains("bad-"));
        assert!(!p.exists());
        let aside: Vec<_> = std::fs::read_dir(tmp.path()).unwrap().collect();
        assert_eq!(aside.len(), 1);
    }

    #[test]
    fn labels() {
        assert_eq!(clean_label("  Alt 1 ").unwrap(), "Alt 1");
        assert!(clean_label("").is_err());
        assert!(clean_label("a\nb").is_err());
        assert!(clean_label(&"x".repeat(65)).is_err());
    }
}
