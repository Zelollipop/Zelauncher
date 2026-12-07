//! Everything discovery needs from the host, gathered in one injectable struct so the logic can
//! be tested against fake directory trees for both Windows and Linux.

use std::ffi::OsString;
use std::path::PathBuf;

/// Host operating-system family.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Os {
    /// Windows: native Journey.exe.
    Windows,
    /// Linux: Journey runs through Proton.
    Linux,
}

/// Steam values read from the Windows registry (`HKCU\Software\Valve\Steam`, ...).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WindowsRegistry {
    /// `HKCU\Software\Valve\Steam\SteamPath`.
    pub steam_path: Option<PathBuf>,
    /// `HKLM\SOFTWARE\WOW6432Node\Valve\Steam\InstallPath`.
    pub install_path: Option<PathBuf>,
    /// `HKCU\Software\Valve\Steam\ActiveProcess\ActiveUser` (0 when Steam is not running).
    pub active_user: Option<u32>,
    /// `HKCU\Software\Valve\Steam\AutoLoginUser` (login name).
    pub auto_login_user: Option<String>,
}

/// Snapshot of the host environment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostEnv {
    /// OS family.
    pub os: Os,
    /// User home directory.
    pub home: Option<PathBuf>,
    /// `%LOCALAPPDATA%` (Windows).
    pub local_app_data: Option<PathBuf>,
    /// `$XDG_DATA_HOME` (Linux), if set.
    pub xdg_data_home: Option<PathBuf>,
    /// `$PATH`, for locating the `steam` / `flatpak` / `xdg-open` executables.
    pub path_var: Option<OsString>,
    /// Windows registry values (empty on Linux).
    pub registry: WindowsRegistry,
}

impl HostEnv {
    /// Read the real environment of this process.
    pub fn detect() -> HostEnv {
        let var = |k: &str| {
            std::env::var_os(k)
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
        };
        HostEnv {
            os: if cfg!(windows) {
                Os::Windows
            } else {
                Os::Linux
            },
            home: std::env::home_dir(),
            local_app_data: var("LOCALAPPDATA"),
            xdg_data_home: var("XDG_DATA_HOME"),
            path_var: std::env::var_os("PATH"),
            registry: read_registry(),
        }
    }

    /// Find an executable on `$PATH` (with `.exe` on Windows).
    pub fn which(&self, name: &str) -> Option<PathBuf> {
        let paths = self.path_var.as_ref()?;
        let file = match self.os {
            Os::Windows if !name.ends_with(".exe") => format!("{name}.exe"),
            _ => name.to_owned(),
        };
        std::env::split_paths(paths)
            .map(|d| d.join(&file))
            .find(|p| p.is_file())
    }
}

#[cfg(windows)]
fn read_registry() -> WindowsRegistry {
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let steam = hkcu.open_subkey(r"Software\Valve\Steam").ok();
    let s = |k: &RegKey, name: &str| {
        k.get_value::<String, _>(name)
            .ok()
            .filter(|v| !v.is_empty())
    };
    WindowsRegistry {
        steam_path: steam
            .as_ref()
            .and_then(|k| s(k, "SteamPath"))
            .map(PathBuf::from),
        install_path: hklm
            .open_subkey(r"SOFTWARE\WOW6432Node\Valve\Steam")
            .or_else(|_| hklm.open_subkey(r"SOFTWARE\Valve\Steam"))
            .ok()
            .and_then(|k| s(&k, "InstallPath"))
            .map(PathBuf::from),
        active_user: hkcu
            .open_subkey(r"Software\Valve\Steam\ActiveProcess")
            .ok()
            .and_then(|k| k.get_value::<u32, _>("ActiveUser").ok()),
        auto_login_user: steam.as_ref().and_then(|k| s(k, "AutoLoginUser")),
    }
}

#[cfg(not(windows))]
fn read_registry() -> WindowsRegistry {
    WindowsRegistry::default()
}
