//! Validated value types for the editable save fields.
//!
//! Ranges match what Arckoor's editor components allow (`wrap(...)` bounds in
//! `LevelSelect.vue`, `RobeSelect.vue`, `ScarfSelect.vue`, `SymbolSelect.vue`).

use std::fmt;

/// A value outside the range the game/editor accepts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValueError {
    /// Which field was rejected.
    pub field: &'static str,
    /// The rejected raw value.
    pub value: u32,
    /// Human-readable accepted range.
    pub expected: &'static str,
}

impl fmt::Display for ValueError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "invalid {}: {} (expected {})",
            self.field, self.value, self.expected
        )
    }
}

impl std::error::Error for ValueError {}

/// Robe color.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RobeColor {
    /// Red robe, tiers 1..=4.
    Red,
    /// White robe, tiers 2..=4 (there is no white tier 1).
    White,
}

/// Robe color + embroidery tier. Encoded as one byte: 0..=3 red tiers 1..=4, 4..=6 white tiers 2..=4.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Robe {
    color: RobeColor,
    tier: u8,
}

impl Robe {
    /// Every valid robe, in raw-value order (0..=6).
    pub const ALL: [Robe; 7] = [
        Robe {
            color: RobeColor::Red,
            tier: 1,
        },
        Robe {
            color: RobeColor::Red,
            tier: 2,
        },
        Robe {
            color: RobeColor::Red,
            tier: 3,
        },
        Robe {
            color: RobeColor::Red,
            tier: 4,
        },
        Robe {
            color: RobeColor::White,
            tier: 2,
        },
        Robe {
            color: RobeColor::White,
            tier: 3,
        },
        Robe {
            color: RobeColor::White,
            tier: 4,
        },
    ];

    /// Build a robe; red accepts tiers 1..=4, white 2..=4.
    pub fn new(color: RobeColor, tier: u8) -> Result<Self, ValueError> {
        let ok = match color {
            RobeColor::Red => (1..=4).contains(&tier),
            RobeColor::White => (2..=4).contains(&tier),
        };
        if ok {
            Ok(Robe { color, tier })
        } else {
            Err(ValueError {
                field: "robe tier",
                value: tier.into(),
                expected: match color {
                    RobeColor::Red => "1..=4 for red",
                    RobeColor::White => "2..=4 for white",
                },
            })
        }
    }

    /// Decode the raw save value (0..=6).
    pub fn from_raw(raw: u32) -> Result<Self, ValueError> {
        usize::try_from(raw)
            .ok()
            .and_then(|i| Self::ALL.get(i).copied())
            .ok_or(ValueError {
                field: "robe",
                value: raw,
                expected: "0..=6",
            })
    }

    /// Raw save value (0..=6).
    pub fn raw(self) -> u32 {
        match self.color {
            RobeColor::Red => u32::from(self.tier) - 1,
            RobeColor::White => u32::from(self.tier) + 2,
        }
    }

    /// Robe color.
    pub fn color(self) -> RobeColor {
        self.color
    }

    /// Embroidery tier (red 1..=4, white 2..=4).
    pub fn tier(self) -> u8 {
        self.tier
    }
}

macro_rules! ranged {
    ($(#[$doc:meta])* $name:ident, $field:literal, $min:literal ..= $max:literal, $expected:literal) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name(u8);

        impl $name {
            /// Smallest accepted value.
            pub const MIN: u8 = $min;
            /// Largest accepted value.
            pub const MAX: u8 = $max;

            /// Validate and wrap a value.
            pub fn new(value: u8) -> Result<Self, ValueError> {
                Self::from_raw(value.into())
            }

            /// Validate a raw `u32` read from or destined for the save.
            pub fn from_raw(raw: u32) -> Result<Self, ValueError> {
                if (u32::from(Self::MIN)..=u32::from(Self::MAX)).contains(&raw) {
                    Ok(Self(raw as u8))
                } else {
                    Err(ValueError { field: $field, value: raw, expected: $expected })
                }
            }

            /// The wrapped value.
            pub fn get(self) -> u8 {
                self.0
            }

            /// Every accepted value, ascending.
            pub fn all() -> impl Iterator<Item = Self> {
                (Self::MIN..=Self::MAX).map(Self)
            }
        }
    };
}

ranged!(
    /// Scarf length, 0..=30.
    Scarf,
    "scarf length",
    0..=30,
    "0..=30"
);
ranged!(
    /// Wayfarer symbol index, 0..=20 (glyph font codepoint `0xF101 + n`).
    Symbol,
    "symbol",
    0..=20,
    "0..=20"
);
ranged!(
    /// Level, 1..=11. 1–6 are the regular chapters; 7 Paradise, 8 Credits, 9–11 developer levels.
    Level,
    "level",
    1..=11,
    "1..=11"
);

impl Level {
    /// Level names indexed by raw value, as in Arckoor's `levelNames`.
    pub const NAMES: [&'static str; 12] = [
        "Chapter Select",
        "Broken Bridge",
        "Pink Desert",
        "Sunken City",
        "Underground",
        "Tower",
        "Snow",
        "Paradise",
        "Credits",
        "Level Bryan",
        "Level Matt",
        "Level Chris",
    ];

    /// Display name.
    pub fn name(self) -> &'static str {
        Self::NAMES[usize::from(self.0)]
    }

    /// `true` for the six regular chapters offered by default (Broken Bridge..=Snow).
    pub fn is_standard(self) -> bool {
        self.0 <= 6
    }

    /// Glowing symbols that can be collected inside this level (Arckoor's `sectionLength`):
    /// Broken Bridge 3, Pink Desert 4, Sunken City 3, Underground 4, Tower 4, others 0.
    /// (The 3 symbols of the opening desert precede Broken Bridge; 3+3+4+3+4+4 = 21.)
    pub fn symbols_inside(self) -> u8 {
        match self.0 {
            1 | 3 => 3,
            2 | 4 | 5 => 4,
            _ => 0,
        }
    }

    /// Symbols collected between the start of Broken Bridge and the start of this level,
    /// assuming every symbol on the way was collected.
    pub fn symbols_since_broken_bridge(self) -> u8 {
        (1..self.0).map(|l| Level(l).symbols_inside()).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn robe_raw_mapping_matches_arckoor() {
        // RobeSelect.vue: color = raw > 3 ? white : red; tier index = raw > 3 ? raw - 4 : raw,
        // where white index 0 is tier 2 (robe images white2..white4).
        let expected = [
            (RobeColor::Red, 1),
            (RobeColor::Red, 2),
            (RobeColor::Red, 3),
            (RobeColor::Red, 4),
            (RobeColor::White, 2),
            (RobeColor::White, 3),
            (RobeColor::White, 4),
        ];
        for (raw, (color, tier)) in expected.into_iter().enumerate() {
            let r = Robe::from_raw(raw as u32).unwrap();
            assert_eq!((r.color(), r.tier()), (color, tier));
            assert_eq!(r.raw(), raw as u32);
            assert_eq!(Robe::new(color, tier).unwrap(), r);
        }
    }

    #[test]
    fn robe_rejects_invalid() {
        assert!(Robe::new(RobeColor::White, 1).is_err());
        assert!(Robe::new(RobeColor::Red, 0).is_err());
        assert!(Robe::new(RobeColor::Red, 5).is_err());
        assert!(Robe::from_raw(7).is_err());
        assert!(Robe::from_raw(u32::MAX).is_err());
    }

    #[test]
    fn ranges() {
        assert_eq!(Scarf::all().count(), 31);
        assert_eq!(Symbol::all().count(), 21);
        assert_eq!(Level::all().count(), 11);
        assert!(Scarf::new(31).is_err());
        assert!(Symbol::new(21).is_err());
        assert!(Level::new(0).is_err());
        assert!(Level::new(12).is_err());
        assert!(
            Scarf::from_raw(256).is_err(),
            "no truncation of wide raw values"
        );
    }

    #[test]
    fn level_names() {
        assert_eq!(Level::new(1).unwrap().name(), "Broken Bridge");
        assert_eq!(Level::new(6).unwrap().name(), "Snow");
        assert!(Level::new(6).unwrap().is_standard());
        assert!(!Level::new(7).unwrap().is_standard());
        assert_eq!(Level::new(11).unwrap().name(), "Level Chris");
    }

    #[test]
    fn error_message() {
        let e = Scarf::new(40).unwrap_err();
        assert_eq!(e.to_string(), "invalid scarf length: 40 (expected 0..=30)");
    }
}
