#![allow(dead_code)]

use std::path::{Path, PathBuf};

use steam_manager::{HostEnv, Os, WindowsRegistry};
use tempfile::TempDir;

/// Synthetic account ids / SteamIDs used in fixtures (not real accounts).
pub const ALICE: u32 = 11_111_111;
pub const BOB: u32 = 22_222_222;
pub const BASE: u64 = 76_561_197_960_265_728;

/// A fake filesystem rooted in a temp dir.
pub struct Fake {
    pub tmp: TempDir,
}

impl Fake {
    pub fn new() -> Self {
        Fake {
            tmp: TempDir::new().unwrap(),
        }
    }

    pub fn p(&self, rel: &str) -> PathBuf {
        self.tmp.path().join(rel)
    }

    pub fn home(&self) -> PathBuf {
        self.p("home")
    }

    pub fn mkdir(&self, rel: &str) -> PathBuf {
        let p = self.p(rel);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    pub fn write(&self, rel: &str, content: &str) -> PathBuf {
        let p = self.p(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, content).unwrap();
        p
    }

    /// A Steam root with steamapps/, config/, userdata/.
    pub fn steam_root(&self, rel: &str) -> PathBuf {
        for sub in ["steamapps", "config", "userdata"] {
            self.mkdir(&format!("{rel}/{sub}"));
        }
        self.p(rel)
    }

    /// A library with Journey installed (manifest + game files).
    pub fn game(&self, lib: &str, installdir: &str, buildid: &str) {
        self.write(
            &format!("{lib}/steamapps/appmanifest_638230.acf"),
            &format!("\"AppState\"\n{{\n\t\"appid\"\t\t\"638230\"\n\t\"installdir\"\t\t\"{installdir}\"\n\t\"buildid\"\t\t\"{buildid}\"\n}}\n"),
        );
        let dir = format!("{lib}/steamapps/common/{installdir}");
        self.write(&format!("{dir}/Journey.exe"), "MZ");
        self.mkdir(&format!("{dir}/Data/Wads"));
        self.mkdir(&format!("{dir}/Data/Textures/Bin"));
    }

    pub fn library_folders(&self, root: &str, libs: &[&Path]) {
        let mut s = String::from("\"libraryfolders\"\n{\n");
        s += &format!(
            "\t\"0\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t\t\"apps\"\n\t\t{{\n\t\t\t\"228980\"\t\t\"1\"\n\t\t}}\n\t}}\n",
            self.p(root).display()
        );
        for (i, l) in libs.iter().enumerate() {
            s += &format!(
                "\t\"{}\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t}}\n",
                i + 1,
                l.display()
            );
        }
        s += "}\n";
        self.write(&format!("{root}/steamapps/libraryfolders.vdf"), &s);
    }

    pub fn login_users(&self, root: &str, users: &[(u32, &str, &str, Option<&str>, u64)]) {
        let mut s = String::from("\"users\"\n{\n");
        for (id, acct, persona, most_recent, ts) in users {
            s += &format!(
                "\t\"{}\"\n\t{{\n\t\t\"AccountName\"\t\t\"{acct}\"\n\t\t\"PersonaName\"\t\t\"{persona}\"\n",
                BASE + u64::from(*id)
            );
            if let Some(m) = most_recent {
                s += &format!("\t\t\"MostRecent\"\t\t\"{m}\"\n");
            }
            s += &format!("\t\t\"Timestamp\"\t\t\"{ts}\"\n\t}}\n");
        }
        s += "}\n";
        self.write(&format!("{root}/config/loginusers.vdf"), &s);
    }

    pub fn registry_vdf(&self, rel: &str, active_user: Option<&str>, auto_login: Option<&str>) {
        let mut steam = String::new();
        if let Some(a) = auto_login {
            steam += &format!("\t\t\t\t\t\"AutoLoginUser\"\t\t\"{a}\"\n");
        }
        if let Some(u) = active_user {
            steam += &format!(
                "\t\t\t\t\t\"ActiveProcess\"\n\t\t\t\t\t{{\n\t\t\t\t\t\t\"ActiveUser\"\t\t\"{u}\"\n\t\t\t\t\t}}\n"
            );
        }
        self.write(
            rel,
            &format!("\"Registry\"\n{{\n\t\"HKCU\"\n\t{{\n\t\t\"Software\"\n\t\t{{\n\t\t\t\"Valve\"\n\t\t\t{{\n\t\t\t\t\"Steam\"\n\t\t\t\t{{\n{steam}\t\t\t\t}}\n\t\t\t}}\n\t\t}}\n\t}}\n}}\n"),
        );
    }

    #[cfg(unix)]
    pub fn executable(&self, rel: &str, script: &str) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let p = self.write(rel, script);
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        p
    }

    pub fn linux_env(&self) -> HostEnv {
        HostEnv {
            os: Os::Linux,
            home: Some(self.home()),
            local_app_data: None,
            xdg_data_home: None,
            path_var: Some(self.p("bin").into_os_string()),
            registry: WindowsRegistry::default(),
        }
    }

    pub fn windows_env(&self, steam_path: &str) -> HostEnv {
        HostEnv {
            os: Os::Windows,
            home: Some(self.home()),
            local_app_data: Some(self.p("home/AppData/Local")),
            xdg_data_home: None,
            path_var: None,
            registry: WindowsRegistry {
                steam_path: Some(self.p(steam_path)),
                ..Default::default()
            },
        }
    }
}
