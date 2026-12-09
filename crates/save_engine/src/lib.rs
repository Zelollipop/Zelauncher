//! # save_engine
//!
//! Pure, I/O-free generator and parser for *Journey* (2012, PC/Steam) `SAVE.BIN` files.
//!
//! The field offsets, value ranges and write semantics are ported from Arckoor's
//! [JourneySaveParserHtml](https://github.com/arckoor/JourneySaveParserHtml) editor
//! (`app/utils/offsets.ts`, `app/utils/dataManager.ts`, `app/components/editor/*`), itself
//! building on Coldknife2's parser and zackmichaels5's Journey-Save-Editor. All credit for the
//! format research goes to them. See `docs/SAVE_FORMAT.md` for the full layout.
//!
//! A save is produced by taking a clean, scrubbed template (a real game-produced save with all
//! glyphs/murals collected and every companion/account identifier zeroed) and patching the
//! editable fields. The format has **no checksum**.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod fields;
mod save;
mod scarf;

pub use fields::{Level, Robe, RobeColor, Scarf, Symbol, ValueError};
pub use save::{
    PatchMode, SaveConfig, SaveError, SaveInfo, generate, generate_with, journeys_for, max_scarf,
    parse, patch, template, validate,
};
pub use scarf::{RED_EVEN, RED_ODD, WHITE_BONUS, max_scarf_at_level_start};

/// Exact size of every `SAVE.BIN`, in bytes.
pub const SAVE_SIZE: usize = 0x8000;

/// Little-endian `u32` at offset `0x00` of every known save.
pub const MAGIC: u32 = 0x8000_0016;

/// SHA-256 of the embedded clean template (`assets/template.bin`), produced by
/// `tools/make_clean_template.py`. Guarded by a unit test.
pub const TEMPLATE_SHA256: &str =
    "4a547c9e5a7ddcd5090d11bffeb2011eb9c8b2fdcd1781788cf84f5f851071f5";

/// Byte offsets inside `SAVE.BIN`.
///
/// Names and values mirror `offsets.ts` from JourneySaveParserHtml; the `*_MIRROR` and
/// `FURTHEST_LEVEL` entries are additional observations from real game saves.
pub mod offsets {
    /// Magic / version (`u32`, always [`crate::MAGIC`]).
    pub const MAGIC: usize = 0x00;
    /// Observed to track the furthest level reached (`u32`). Not written by Arckoor's editor.
    pub const FURTHEST_LEVEL: usize = 0x04;
    /// Robe color + tier (`u32`, 0..=6). Arckoor: `robeValue`.
    pub const ROBE: usize = 0x08;
    /// Wayfarer symbol (`u32`, 0..=20). Arckoor: `symbolValue`.
    pub const SYMBOL: usize = 0x0C;
    /// Scarf length (`u32`, 0..=30). Arckoor: `scarfValue`.
    pub const SCARF: usize = 0x10;
    /// Second scarf value, equal to [`SCARF`] in most real saves. Not written by Arckoor's editor.
    pub const SCARF_MIRROR_A: usize = 0x14;
    /// Current level (`u32`, 1..=11; 0 = chapter select). Arckoor: `levelValue`.
    pub const LEVEL: usize = 0x18;
    /// Lifetime symbols collected (`u32`). Arckoor: `symbolAmount`.
    pub const SYMBOL_AMOUNT: usize = 0x20;
    /// Unique symbols collected (`u32`, 21 = all). Arckoor: `uniqueSymbolAmount`.
    pub const UNIQUE_SYMBOL_AMOUNT: usize = 0x24;
    /// Mural bitmask (`u8`). Arckoor: `muralValue`.
    pub const MURAL: usize = 0x28;
    /// Snow mural bitmask (`u8`, 2 bits). Arckoor: `muralValueSnow`.
    pub const MURAL_SNOW: usize = 0x29;
    /// Last played, Windows FILETIME (`u64`). Arckoor: `lastPlayedValue`.
    pub const LAST_PLAYED: usize = 0x40;
    /// Completed journeys (`u32`). Arckoor: `journeyAmount`.
    pub const JOURNEY_AMOUNT: usize = 0x4C;
    /// Per-level glyph bitmask, level `i` at `GLYPH + GLYPH_STRIDE * i`. Arckoor: `glyphValue`.
    pub const GLYPH: usize = 0x54;
    /// Stride between per-level blocks. Arckoor: `glyphOffset`.
    pub const GLYPH_STRIDE: usize = 0x158;
    /// Current-journey companion records (8 x [`CURRENT_COMPANION_STRIDE`]).
    pub const CURRENT_COMPANIONS: usize = 0x11C8;
    /// Stride of a current-journey companion record. Arckoor: `companionSymbolOffset`.
    pub const CURRENT_COMPANION_STRIDE: usize = 0x3C;
    /// Companion count for the current journey (`u8`). Arckoor: `companionAmount`.
    pub const COMPANION_AMOUNT: usize = 0x1588;
    /// Lifetime companions met (`u8`). Arckoor: `companionAmountTotal`.
    pub const COMPANION_AMOUNT_TOTAL: usize = 0x198C;
    /// Third scarf value, equal to [`SCARF`] in 41 of 43 reference saves. Not written by Arckoor's editor.
    pub const SCARF_MIRROR_B: usize = 0x19A0;
    /// CMATW companion names (24 bytes each, stride [`COMPANION_STRIDE`]). Arckoor: `companionName`.
    pub const COMPANION_NAME: usize = 0x19A8;
    /// CMATW companion account IDs (`u32`). Arckoor: `companionID`.
    pub const COMPANION_ID: usize = 0x19C0;
    /// Stride of a CMATW companion record. Arckoor: `companionOffset`.
    pub const COMPANION_STRIDE: usize = 0x20;
}
