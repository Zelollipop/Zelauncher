//! # robe_manager
//!
//! Custom robe support for *Journey*: a verified vanilla backup, robe packages (bundled and
//! user-added), validation of imported textures, and atomic installation / exact restoration of
//! the 28 player-robe textures in the game folder.
//!
//! See `docs/ROBES.md` for the on-disk formats and the safety rules.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use std::fmt;
use std::path::{Path, PathBuf};

pub mod adopt;
pub mod apply;
pub mod bundled;
pub mod dds;
pub mod hash_memo;
pub mod icon;
pub mod robe;
pub mod slots;
pub mod store;
#[cfg(feature = "testkit")]
pub mod testkit;
pub mod vanilla;
pub mod wad;

pub use apply::{Installed, Report, Selection, State, apply, installed};
pub use robe::{Robe, RobeDraft};
pub use slots::{Group, SLOTS, Slot};
pub use store::{BrokenRobe, RobeStore};
pub use vanilla::{TrustPolicy, VanillaBackup, VanillaData};

/// Errors, with messages meant for the user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// Filesystem error on a path.
    Io(PathBuf, String),
    /// A path was refused.
    Path(String),
    /// Game files are not the original ones (or inconsistent).
    NotVanilla(String),
    /// No backup yet and the game's robe files are not the originals: another robe mod is
    /// installed (see [`adopt`] to keep it).
    ForeignRobe(String),
    /// No known-vanilla hashes for this build and the policy forbids trusting it.
    UnknownBuild(String),
    /// A backup for this build already exists.
    BackupExists(PathBuf),
    /// Robe files saved from the game ([`adopt`]) are already waiting for this build.
    CaptureExists(PathBuf),
    /// The backup cannot reproduce the original files.
    BackupCorrupt(String),
    /// Backup and installed game are different builds.
    BuildMismatch {
        /// Build of the backup.
        backup: String,
        /// Build installed now.
        game: String,
    },
    /// Game files changed outside Zelauncher since the last apply.
    GameFilesChanged(Vec<String>),
    /// A written file did not read back with the expected hash.
    VerifyFailed(String),
    /// Robe package / import problem.
    InvalidRobe(String),
    /// A robe with that id already exists.
    RobeExists(String),
    /// No robe with that id.
    NoSuchRobe(String),
    /// Bundled robes cannot be deleted.
    Builtin(String),
}

impl Error {
    pub(crate) fn io(path: &Path, e: std::io::Error) -> Error {
        Error::Io(path.to_path_buf(), e.to_string())
    }

    pub(crate) fn texture(slot: &Slot, e: dds::DdsError) -> Error {
        Error::InvalidRobe(format!("{} ({}): {e}", slot.label, slot.file))
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io(p, e) => write!(f, "{}: {e}", p.display()),
            Error::Path(e) => write!(f, "{e}"),
            Error::NotVanilla(e) => {
                write!(f, "the game's robe files are not the original ones: {e}")
            }
            Error::ForeignRobe(e) => write!(
                f,
                "the game's robe files are not the original ones ({e}): another robe mod seems to be installed"
            ),
            Error::UnknownBuild(b) => write!(
                f,
                "game build {b} is not known to this version of Zelauncher; confirm the game files are unmodified \
                 (Steam: Verify integrity of game files) and allow backing up this build"
            ),
            Error::BackupExists(p) => {
                write!(f, "a vanilla backup already exists at {}", p.display())
            }
            Error::CaptureExists(p) => write!(
                f,
                "a robe saved from the game is already waiting at {}; finish or discard it first",
                p.display()
            ),
            Error::BackupCorrupt(e) => write!(f, "the vanilla backup is damaged: {e}"),
            Error::BuildMismatch { backup, game } => write!(
                f,
                "the game was updated (backup is for build {backup}, installed build is {game}); a new backup is needed"
            ),
            Error::GameFilesChanged(files) => write!(
                f,
                "{} robe file(s) were changed outside Zelauncher (e.g. {}); nothing was written",
                files.len(),
                files.first().map_or("?", String::as_str)
            ),
            Error::VerifyFailed(rel) => write!(f, "{rel} did not verify after writing"),
            Error::InvalidRobe(e) => write!(f, "{e}"),
            Error::RobeExists(id) => write!(f, "a robe named {id:?} already exists"),
            Error::NoSuchRobe(id) => write!(f, "no robe {id:?}"),
            Error::Builtin(id) => write!(f, "{id:?} is a bundled robe and cannot be deleted"),
        }
    }
}

impl std::error::Error for Error {}
