//! OS-standard launcher folders.
//!
//! | | Linux | Windows |
//! |---|---|---|
//! | settings (`config.json`) | `$XDG_CONFIG_HOME/zelauncher_v2` or `~/.config/zelauncher_v2` | `%APPDATA%\Zelauncher_v2` |
//! | data (backups, robes) | `$XDG_DATA_HOME/zelauncher_v2` or `~/.local/share/zelauncher_v2` | `%LOCALAPPDATA%\Zelauncher_v2` |
//!
//! Data is kept apart from settings because the vanilla robe backup is ~80 MB per game build and
//! must not end up in roaming profiles.

use std::path::{Path, PathBuf};

/// Launcher folders.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppDirs {
    /// Settings folder.
    pub config: PathBuf,
    /// Data folder.
    pub data: PathBuf,
}

/// Environment values the folders are derived from (separate for tests).
#[derive(Debug, Clone, Default)]
pub struct DirEnv {
    /// Running on Windows.
    pub windows: bool,
    /// `$HOME` / `%USERPROFILE%`.
    pub home: Option<PathBuf>,
    /// `%APPDATA%`.
    pub app_data: Option<PathBuf>,
    /// `%LOCALAPPDATA%`.
    pub local_app_data: Option<PathBuf>,
    /// `$XDG_CONFIG_HOME`.
    pub xdg_config_home: Option<PathBuf>,
    /// `$XDG_DATA_HOME`.
    pub xdg_data_home: Option<PathBuf>,
}

impl DirEnv {
    /// Read from the process environment. Relative values are ignored, as the XDG spec requires.
    pub fn from_process() -> DirEnv {
        let abs = |k: &str| {
            std::env::var_os(k)
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
        };
        DirEnv {
            windows: cfg!(windows),
            home: abs(if cfg!(windows) { "USERPROFILE" } else { "HOME" }),
            app_data: abs("APPDATA"),
            local_app_data: abs("LOCALAPPDATA"),
            xdg_config_home: abs("XDG_CONFIG_HOME"),
            xdg_data_home: abs("XDG_DATA_HOME"),
        }
    }
}

impl AppDirs {
    /// Resolve the folders, or `None` if the environment gives no usable base.
    pub fn resolve(env: &DirEnv) -> Option<AppDirs> {
        if env.windows {
            let roaming = env
                .app_data
                .clone()
                .or_else(|| env.home.as_ref().map(|h| h.join("AppData/Roaming")))?;
            let local = env
                .local_app_data
                .clone()
                .or_else(|| env.home.as_ref().map(|h| h.join("AppData/Local")))?;
            Some(AppDirs {
                config: roaming.join("Zelauncher_v2"),
                data: local.join("Zelauncher_v2"),
            })
        } else {
            let config = env
                .xdg_config_home
                .clone()
                .or_else(|| env.home.as_ref().map(|h| h.join(".config")))?;
            let data = env
                .xdg_data_home
                .clone()
                .or_else(|| env.home.as_ref().map(|h| h.join(".local/share")))?;
            Some(AppDirs {
                config: config.join("zelauncher_v2"),
                data: data.join("zelauncher_v2"),
            })
        }
    }

    /// `config.json`.
    pub fn config_file(&self) -> PathBuf {
        self.config.join("config.json")
    }

    /// Vanilla robe backups (one folder per game build).
    pub fn vanilla(&self) -> PathBuf {
        self.data.join("vanilla")
    }

    /// User-added robes.
    pub fn user_robes(&self) -> PathBuf {
        self.data.join("robes")
    }

    /// Record of the installed robe.
    pub fn robe_state(&self) -> PathBuf {
        self.data.join("robe_state.json")
    }

    /// Rolling `SAVE.BIN` backups.
    pub fn save_backups(&self) -> PathBuf {
        self.data.join("save_backups")
    }

    /// The user's background picture.
    pub fn background(&self) -> PathBuf {
        self.data.join("background")
    }

    /// Whether `p` is inside one of the launcher's own folders.
    pub fn contains(&self, p: &Path) -> bool {
        p.starts_with(&self.config) || p.starts_with(&self.data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linux() {
        let env = DirEnv {
            home: Some("/home/u".into()),
            ..Default::default()
        };
        let d = AppDirs::resolve(&env).unwrap();
        assert_eq!(d.config, PathBuf::from("/home/u/.config/zelauncher_v2"));
        assert_eq!(d.data, PathBuf::from("/home/u/.local/share/zelauncher_v2"));
        let env = DirEnv {
            home: Some("/home/u".into()),
            xdg_config_home: Some("/cfg".into()),
            xdg_data_home: Some("/dat".into()),
            ..Default::default()
        };
        let d = AppDirs::resolve(&env).unwrap();
        assert_eq!(
            (d.config, d.data),
            ("/cfg/zelauncher_v2".into(), "/dat/zelauncher_v2".into())
        );
        assert!(AppDirs::resolve(&DirEnv::default()).is_none());
    }

    #[test]
    fn windows() {
        let env = DirEnv {
            windows: true,
            app_data: Some(r"C:\Users\u\AppData\Roaming".into()),
            local_app_data: Some(r"C:\Users\u\AppData\Local".into()),
            ..Default::default()
        };
        let d = AppDirs::resolve(&env).unwrap();
        assert_eq!(
            d.config,
            PathBuf::from(r"C:\Users\u\AppData\Roaming").join("Zelauncher_v2")
        );
        assert_eq!(
            d.data,
            PathBuf::from(r"C:\Users\u\AppData\Local").join("Zelauncher_v2")
        );
        assert_eq!(d.vanilla(), d.data.join("vanilla"));
    }
}
