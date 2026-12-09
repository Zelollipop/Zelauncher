//! Template-based generation, patching and parsing.

use std::fmt;

use crate::fields::{Level, Robe, RobeColor, Scarf, Symbol, ValueError};
use crate::scarf::max_scarf_at_level_start;
use crate::{MAGIC, SAVE_SIZE, offsets as o};

static TEMPLATE: &[u8; SAVE_SIZE] = include_bytes!("../assets/template.bin");

/// The embedded clean template (see `tools/make_clean_template.py`).
pub fn template() -> &'static [u8; SAVE_SIZE] {
    TEMPLATE
}

/// Errors from validating, patching or parsing a save buffer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveError {
    /// Buffer is not exactly [`SAVE_SIZE`] bytes.
    WrongSize(usize),
    /// Offset 0 does not hold [`MAGIC`].
    BadMagic(u32),
    /// A field holds a value the editor would not produce.
    Value(ValueError),
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SaveError::WrongSize(n) => {
                write!(f, "SAVE.BIN must be {SAVE_SIZE} bytes, got {n}")
            }
            SaveError::BadMagic(m) => {
                write!(
                    f,
                    "not a Journey SAVE.BIN (magic {m:#010x}, expected {MAGIC:#010x})"
                )
            }
            SaveError::Value(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for SaveError {}

impl From<ValueError> for SaveError {
    fn from(e: ValueError) -> Self {
        SaveError::Value(e)
    }
}

/// The user-selectable part of a save.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SaveConfig {
    /// Starting level.
    pub level: Level,
    /// Robe color and tier.
    pub robe: Robe,
    /// Scarf length.
    pub scarf: Scarf,
    /// Wayfarer symbol.
    pub symbol: Symbol,
}

/// Which fields [`patch`] writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PatchMode {
    /// Exactly what Arckoor's editor writes: one byte each at robe, symbol, scarf and level.
    /// Byte-for-byte identical to JourneySaveParserHtml's output.
    Arckoor,
    /// [`PatchMode::Arckoor`] plus keeping the fields that real game saves keep in step:
    /// both scarf mirrors (`0x14`, `0x19A0`) get the scarf length, and the furthest-level
    /// field (`0x04`) becomes `max(current, min(level, 6))`, never decreasing. When generating
    /// from a template ([`generate_with`]) the lifetime symbol counter is also advanced.
    #[default]
    Full,
}

/// Highest value observed at [`o::FURTHEST_LEVEL`] in game-produced saves.
const FURTHEST_LEVEL_CAP: u8 = 6;

/// Check size and magic.
pub fn validate(bytes: &[u8]) -> Result<(), SaveError> {
    if bytes.len() != SAVE_SIZE {
        return Err(SaveError::WrongSize(bytes.len()));
    }
    let magic = read_u32(bytes, o::MAGIC);
    if magic != MAGIC {
        return Err(SaveError::BadMagic(magic));
    }
    Ok(())
}

/// Patch `cfg` into an existing save buffer in place. All other bytes are preserved.
///
/// Like Arckoor's `writeData(saves, "u8", offset, value)`, each field is written as a single
/// byte; every accepted value fits in one byte, and the upper bytes of these `u32` slots are
/// zero in every known save.
pub fn patch(buf: &mut [u8], cfg: &SaveConfig, mode: PatchMode) -> Result<(), SaveError> {
    validate(buf)?;
    buf[o::LEVEL] = cfg.level.get();
    buf[o::ROBE] = cfg.robe.raw() as u8;
    buf[o::SCARF] = cfg.scarf.get();
    buf[o::SYMBOL] = cfg.symbol.get();
    if mode == PatchMode::Full {
        buf[o::SCARF_MIRROR_A] = cfg.scarf.get();
        buf[o::SCARF_MIRROR_B] = cfg.scarf.get();
        let reached = cfg.level.get().min(FURTHEST_LEVEL_CAP);
        buf[o::FURTHEST_LEVEL] = buf[o::FURTHEST_LEVEL].max(reached);
    }
    Ok(())
}

/// Generate a save from an explicit template.
///
/// The template must describe the start of Broken Bridge (like the embedded one). In
/// [`PatchMode::Full`] the lifetime symbol counter (`0x20`) is then advanced by the symbols
/// collected on the way to `cfg.level`, exactly as in real saves (25, 28, 32, 35, 39, 43 on a
/// first journey). Its parity decides the scarf maximum, see [`crate::max_scarf_at_level_start`].
/// The completed-journeys counter (`0x4C`) is set to match the robe tier ([`journeys_for`]), so
/// the chosen tier survives a return to chapter select.
/// [`patch`] never does either: an existing save already has its own counters.
pub fn generate_with(
    template: &[u8],
    cfg: &SaveConfig,
    mode: PatchMode,
) -> Result<Vec<u8>, SaveError> {
    let mut buf = template.to_vec();
    patch(&mut buf, cfg, mode)?;
    if mode == PatchMode::Full {
        let count = lifetime_symbols_for(template, cfg.level);
        buf[o::SYMBOL_AMOUNT..o::SYMBOL_AMOUNT + 4].copy_from_slice(&count.to_le_bytes());
        let journeys = journeys_for(cfg.robe);
        buf[o::JOURNEY_AMOUNT..o::JOURNEY_AMOUNT + 4].copy_from_slice(&journeys.to_le_bytes());
    }
    Ok(buf)
}

/// Completed journeys that go with a robe tier: the game rebuilds the robe from this counter
/// (tier = journeys + 1, at most 4) whenever the player returns to chapter select. Real saves:
/// a fresh first journey holds 0, tiers 2/3/4 hold 1/2/3, for red and white alike.
pub fn journeys_for(robe: Robe) -> u32 {
    u32::from(robe.tier()) - 1
}

fn lifetime_symbols_for(template: &[u8], level: Level) -> u32 {
    read_u32(template, o::SYMBOL_AMOUNT) + u32::from(level.symbols_since_broken_bridge())
}

/// Maximum scarf length possible when entering `level` in a save produced by [`generate`].
pub fn max_scarf(level: Level, color: RobeColor) -> Scarf {
    max_scarf_at_level_start(level, color, lifetime_symbols_for(TEMPLATE, level))
}

impl SaveConfig {
    /// Maximum scarf length reachable at this level start for this robe color (for [`generate`]).
    pub fn max_scarf(&self) -> Scarf {
        max_scarf(self.level, self.robe.color())
    }

    /// `true` if the chosen scarf length could exist when entering this level legitimately.
    pub fn scarf_is_reachable(&self) -> bool {
        self.scarf <= self.max_scarf()
    }
}

/// Generate a save from the embedded clean template with [`PatchMode::Full`].
pub fn generate(cfg: &SaveConfig) -> Vec<u8> {
    generate_with(TEMPLATE, cfg, PatchMode::Full).expect("embedded template is valid")
}

/// Everything known about a save. Editable fields are kept raw so that unusual saves
/// (e.g. level 0 = chapter select) can still be inspected; use [`SaveInfo::config`] to validate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveInfo {
    /// Raw level (0 = chapter select).
    pub level: u8,
    /// Raw robe value.
    pub robe: u8,
    /// Raw scarf length.
    pub scarf: u8,
    /// Raw symbol.
    pub symbol: u8,
    /// Furthest level field (`0x04`).
    pub furthest_level: u8,
    /// Scarf mirrors (`0x14`, `0x19A0`).
    pub scarf_mirrors: (u8, u8),
    /// Lifetime symbols collected (low byte, as the web editor reads it).
    pub symbol_amount: u8,
    /// Lifetime symbols collected (full `u32`).
    pub symbol_amount_full: u32,
    /// Unique symbols collected (21 = all).
    pub unique_symbol_amount: u8,
    /// Mural bitmask.
    pub murals: u8,
    /// Snow mural bitmask.
    pub murals_snow: u8,
    /// Completed journeys.
    pub journeys: u8,
    /// Companions in the current journey.
    pub companions_current: u8,
    /// Lifetime companions met.
    pub companions_total: u8,
    /// Last played, Windows FILETIME (100 ns ticks since 1601-01-01).
    pub last_played_filetime: u64,
}

impl SaveInfo {
    /// Validate the editable fields as a [`SaveConfig`]. Level 0 (chapter select) is mapped to 1,
    /// matching the editor's `checkLevel()`.
    pub fn config(&self) -> Result<SaveConfig, SaveError> {
        Ok(SaveConfig {
            level: Level::new(self.level.max(1))?,
            robe: Robe::from_raw(self.robe.into())?,
            scarf: Scarf::new(self.scarf)?,
            symbol: Symbol::new(self.symbol)?,
        })
    }

    /// Maximum scarf length possible at the start of this save's level, from its own lifetime
    /// symbol counter. `None` if level or robe are outside the editable ranges.
    pub fn max_scarf(&self) -> Option<Scarf> {
        let level = Level::new(self.level.max(1)).ok()?;
        let robe = Robe::from_raw(self.robe.into()).ok()?;
        Some(max_scarf_at_level_start(
            level,
            robe.color(),
            self.symbol_amount_full,
        ))
    }
}

/// Parse a save. Reads fields the way Arckoor's editor/statistics pages do.
pub fn parse(bytes: &[u8]) -> Result<SaveInfo, SaveError> {
    validate(bytes)?;
    Ok(SaveInfo {
        level: bytes[o::LEVEL],
        robe: bytes[o::ROBE],
        scarf: bytes[o::SCARF],
        symbol: bytes[o::SYMBOL],
        furthest_level: bytes[o::FURTHEST_LEVEL],
        scarf_mirrors: (bytes[o::SCARF_MIRROR_A], bytes[o::SCARF_MIRROR_B]),
        symbol_amount: bytes[o::SYMBOL_AMOUNT],
        symbol_amount_full: read_u32(bytes, o::SYMBOL_AMOUNT),
        unique_symbol_amount: bytes[o::UNIQUE_SYMBOL_AMOUNT],
        murals: bytes[o::MURAL],
        murals_snow: bytes[o::MURAL_SNOW],
        journeys: bytes[o::JOURNEY_AMOUNT],
        companions_current: bytes[o::COMPANION_AMOUNT],
        companions_total: bytes[o::COMPANION_AMOUNT_TOTAL],
        last_played_filetime: u64::from_le_bytes(
            bytes[o::LAST_PLAYED..o::LAST_PLAYED + 8]
                .try_into()
                .expect("8 bytes"),
        ),
    })
}

fn read_u32(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().expect("4 bytes"))
}
