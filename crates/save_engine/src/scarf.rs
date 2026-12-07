//! Maximum reachable scarf length when *entering* a level.
//!
//! Not every scarf length is possible at a level start: the scarf only grows by collecting the
//! glowing symbols of the previous levels. The values are **nathanj**'s tables, as used by
//! Arckoor's `ScarfSelect.vue` ("Recommended scarf length"), which assume every earlier symbol
//! was collected. Every one of the 43 game-produced Zelauncher saves is at or below this
//! maximum (39 exactly at it).
//!
//! The growth per symbol alternates, so the table row depends on the parity of the lifetime
//! symbol counter (`0x20`): even → row 1, odd → row 2. White robes start 6 longer. Capped at 30.

use crate::fields::{Level, RobeColor, Scarf};

/// nathanj's red-robe row used when the lifetime symbol count is even (`redScarfRecommendations1`).
pub const RED_EVEN: [u8; 10] = [7, 12, 18, 22, 28, 30, 30, 30, 12, 30];
/// nathanj's red-robe row used when the lifetime symbol count is odd (`redScarfRecommendations2`).
pub const RED_ODD: [u8; 10] = [7, 11, 17, 22, 28, 30, 30, 30, 11, 30];
/// Extra scarf length of the white robe.
pub const WHITE_BONUS: u8 = 6;

/// Maximum scarf length possible when entering `level` with `color` robe, given the save's
/// lifetime symbol counter (`0x20`). Same computation as `ScarfSelect.vue`'s recommendation.
pub fn max_scarf_at_level_start(level: Level, color: RobeColor, lifetime_symbols: u32) -> Scarf {
    let row = if lifetime_symbols.is_multiple_of(2) {
        &RED_EVEN
    } else {
        &RED_ODD
    };
    // ScarfSelect.vue: lvl = levelValue >= len ? len - 1 : levelValue, levelValue = level - 1.
    let idx = usize::from(level.get() - 1).min(row.len() - 1);
    let bonus = match color {
        RobeColor::Red => 0,
        RobeColor::White => WHITE_BONUS,
    };
    Scarf::new((row[idx] + bonus).min(Scarf::MAX)).expect("clamped to range")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lv(n: u8) -> Level {
        Level::new(n).unwrap()
    }

    #[test]
    fn first_journey_progression() {
        // Lifetime counters of a real first journey (red/tier_1 saves): 25, 28, 32, 35, 39, 43.
        let counts = [25, 28, 32, 35, 39, 43];
        let red: Vec<u8> = (1..=6)
            .map(|l| {
                max_scarf_at_level_start(lv(l), RobeColor::Red, counts[usize::from(l) - 1]).get()
            })
            .collect();
        assert_eq!(red, [7, 12, 18, 22, 28, 30]);
        let white: Vec<u8> = (1..=6)
            .map(|l| {
                max_scarf_at_level_start(lv(l), RobeColor::White, counts[usize::from(l) - 1]).get()
            })
            .collect();
        assert_eq!(white, [13, 18, 24, 28, 30, 30]);
    }

    #[test]
    fn parity_and_clamping() {
        assert_eq!(max_scarf_at_level_start(lv(2), RobeColor::Red, 1).get(), 11);
        assert_eq!(max_scarf_at_level_start(lv(2), RobeColor::Red, 2).get(), 12);
        assert_eq!(
            max_scarf_at_level_start(lv(5), RobeColor::White, 0).get(),
            30,
            "28+6 capped"
        );
        // Levels past the table length use its last entry, like the web editor.
        assert_eq!(
            max_scarf_at_level_start(lv(11), RobeColor::Red, 0).get(),
            30
        );
        assert_eq!(max_scarf_at_level_start(lv(9), RobeColor::Red, 1).get(), 11);
    }
}
