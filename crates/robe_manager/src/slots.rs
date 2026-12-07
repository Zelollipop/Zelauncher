//! The player-robe textures that robes may replace, and where each lives in the game folder.
//!
//! Every texture exists three times in a Journey install (all verified equal in vanilla):
//! 1. inside a wad: `Data/Wads/<wad>.Phyre.D3D11x64.gz` → tar member `x64/Data/Textures/Bin/<file>.D3D11x64`
//!    (PhyreEngine header + raw DDS pixel data),
//! 2. loose: `Data/Textures/Bin/<file>.D3D11x64` (same bytes as the wad member),
//! 3. loose source DDS: `Data/Textures/Bin/<file>` (DDS header + the same pixel data).
//!
//! A robe keeps all three consistent. Only these 28 player textures are managed; world cloth
//! textures sharing the wads (ClothAtlas, ClothPainting, ...) are never modified.

use serde::{Deserialize, Serialize};

/// The four wads holding player cloth textures.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Wad {
    /// Robe and scarf colour atlases.
    Cloth,
    /// Glow (embroidery light) atlases.
    ClothGlow,
    /// Robe and scarf masks.
    ClothMask,
    /// "Ninja" cloth textures.
    Ninja,
}

impl Wad {
    /// All managed wads.
    pub const ALL: [Wad; 4] = [Wad::Cloth, Wad::ClothGlow, Wad::ClothMask, Wad::Ninja];

    /// File stem inside `Data/Wads/`.
    pub fn stem(self) -> &'static str {
        match self {
            Wad::Cloth => "Cloth_45151",
            Wad::ClothGlow => "ClothGlow_54149",
            Wad::ClothMask => "ClothMask_35391",
            Wad::Ninja => "Ninja_13775",
        }
    }

    /// File name inside `Data/Wads/`.
    pub fn file_name(self) -> String {
        format!("{}.Phyre.D3D11x64.gz", self.stem())
    }

    /// Path relative to the game directory.
    pub fn rel_path(self) -> String {
        format!("Data/Wads/{}", self.file_name())
    }
}

/// UI grouping of slots.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Group {
    /// Red robe, tiers 1–4.
    RedRobe,
    /// White robe, tiers 2–4.
    WhiteRobe,
    /// Scarf.
    Scarf,
    /// Robe masks.
    RobeMask,
    /// Ninja cloth.
    Ninja,
}

/// One replaceable texture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Slot {
    /// Stable id used in robe packages (the in-game asset name).
    pub id: &'static str,
    /// Texture file name in `Data/Textures/Bin/` (`<asset><source>.dds`).
    pub file: &'static str,
    /// Wad containing it.
    pub wad: Wad,
    /// UI group.
    pub group: Group,
    /// Human-readable label.
    pub label: &'static str,
}

impl Slot {
    /// Loose DDS path relative to the game dir.
    pub fn dds_rel(&self) -> String {
        format!("Data/Textures/Bin/{}", self.file)
    }

    /// Loose platform-wrapped texture path relative to the game dir.
    pub fn wrapped_rel(&self) -> String {
        format!("Data/Textures/Bin/{}.D3D11x64", self.file)
    }

    /// Tar member name inside the wad.
    pub fn member(&self) -> String {
        format!("x64/Data/Textures/Bin/{}.D3D11x64", self.file)
    }
}

macro_rules! slot {
    ($id:literal, $file:literal, $wad:ident, $group:ident, $label:literal) => {
        Slot {
            id: $id,
            file: $file,
            wad: Wad::$wad,
            group: Group::$group,
            label: $label,
        }
    };
}

/// Every managed slot, in wad member order.
pub const SLOTS: [Slot; 28] = [
    slot!(
        "ClothPlayerAtlasRed0",
        "ClothPlayerAtlasRed0ClothPlayerAtlasRed0.dds",
        Cloth,
        RedRobe,
        "Red robe tier 1"
    ),
    slot!(
        "ClothPlayerAtlasRed1",
        "ClothPlayerAtlasRed1ClothPlayerAtlasRed1.dds",
        Cloth,
        RedRobe,
        "Red robe tier 2"
    ),
    slot!(
        "ClothPlayerAtlasRed2",
        "ClothPlayerAtlasRed2ClothPlayerAtlasRed2.dds",
        Cloth,
        RedRobe,
        "Red robe tier 3"
    ),
    slot!(
        "ClothPlayerAtlasRed3",
        "ClothPlayerAtlasRed3ClothPlayerAtlasRed3.dds",
        Cloth,
        RedRobe,
        "Red robe tier 4"
    ),
    slot!(
        "ClothPlayerAtlasWhite1",
        "ClothPlayerAtlasWhite1ClothPlayerAtlasWhite1.dds",
        Cloth,
        WhiteRobe,
        "White robe tier 2"
    ),
    slot!(
        "ClothPlayerAtlasWhite2",
        "ClothPlayerAtlasWhite2ClothPlayerAtlasWhite2.dds",
        Cloth,
        WhiteRobe,
        "White robe tier 3"
    ),
    slot!(
        "ClothPlayerAtlasWhite3",
        "ClothPlayerAtlasWhite3ClothPlayerAtlasWhite3.dds",
        Cloth,
        WhiteRobe,
        "White robe tier 4"
    ),
    slot!(
        "ClothPlayerScarf",
        "ClothPlayerScarfClothPlayerScarf.dds",
        Cloth,
        Scarf,
        "Scarf"
    ),
    slot!(
        "ClothPlayerScarfFilled",
        "ClothPlayerScarfFilledClothPlayerScarfFilled.dds",
        Cloth,
        Scarf,
        "Scarf (filled)"
    ),
    slot!(
        "ClothPlayerAtlasRedGlow0",
        "ClothPlayerAtlasRedGlow0ClothPlayerAtlasRedGlow0.dds",
        ClothGlow,
        RedRobe,
        "Red robe tier 1 glow"
    ),
    slot!(
        "ClothPlayerAtlasRedGlow1",
        "ClothPlayerAtlasRedGlow1ClothPlayerAtlasRedGlow1.dds",
        ClothGlow,
        RedRobe,
        "Red robe tier 2 glow"
    ),
    slot!(
        "ClothPlayerAtlasRedGlow2",
        "ClothPlayerAtlasRedGlow2ClothPlayerAtlasRedGlow2.dds",
        ClothGlow,
        RedRobe,
        "Red robe tier 3 glow"
    ),
    slot!(
        "ClothPlayerAtlasRedGlow3",
        "ClothPlayerAtlasRedGlow3ClothPlayerAtlasRedGlow3.dds",
        ClothGlow,
        RedRobe,
        "Red robe tier 4 glow"
    ),
    slot!(
        "ClothPlayerAtlasWhiteGlow1",
        "ClothPlayerAtlasWhiteGlow1ClothPlayerAtlasWhiteGlow1.dds",
        ClothGlow,
        WhiteRobe,
        "White robe tier 2 glow"
    ),
    slot!(
        "ClothPlayerAtlasWhiteGlow2",
        "ClothPlayerAtlasWhiteGlow2ClothPlayerAtlasWhiteGlow2.dds",
        ClothGlow,
        WhiteRobe,
        "White robe tier 3 glow"
    ),
    slot!(
        "ClothPlayerAtlasWhiteGlow3",
        "ClothPlayerAtlasWhiteGlow3ClothPlayerAtlasWhiteGlow3.dds",
        ClothGlow,
        WhiteRobe,
        "White robe tier 4 glow"
    ),
    slot!(
        "ClothPlayerScarfGlow",
        "ClothPlayerScarfGlowClothPlayerScarfGlow.dds",
        ClothGlow,
        Scarf,
        "Scarf glow"
    ),
    slot!(
        "ClothPlayerScarfGlowFilled",
        "ClothPlayerScarfGlowFilledClothPlayerScarfGlowFilled.dds",
        ClothGlow,
        Scarf,
        "Scarf glow (filled)"
    ),
    slot!(
        "ClothPlayerAtlasMask1",
        "ClothPlayerAtlasMask1ClothPlayerAtlasMask1.dds",
        ClothMask,
        RobeMask,
        "Robe mask 1"
    ),
    slot!(
        "ClothPlayerAtlasMask3",
        "ClothPlayerAtlasMask3ClothPlayerAtlasMask3.dds",
        ClothMask,
        RobeMask,
        "Robe mask 3"
    ),
    slot!(
        "ClothPlayerAtlasMask5",
        "ClothPlayerAtlasMask5ClothPlayerAtlasMask5.dds",
        ClothMask,
        RobeMask,
        "Robe mask 5"
    ),
    slot!(
        "ClothPlayerAtlasMask6",
        "ClothPlayerAtlasMask6ClothPlayerAtlasMask6.dds",
        ClothMask,
        RobeMask,
        "Robe mask 6"
    ),
    slot!(
        "ClothPlayerScarfMask",
        "ClothPlayerScarfMaskClothPlayerScarfMask.dds",
        ClothMask,
        Scarf,
        "Scarf mask"
    ),
    slot!("Ninja", "NinjaClothNinja.dds", Ninja, Ninja, "Ninja"),
    slot!(
        "NinjaGlow",
        "NinjaGlowClothNinjaGlow.dds",
        Ninja,
        Ninja,
        "Ninja glow"
    ),
    slot!(
        "NinjaMask",
        "NinjaMaskClothNinjaMask.dds",
        Ninja,
        Ninja,
        "Ninja mask"
    ),
    slot!(
        "NinjaWhite",
        "NinjaWhiteClothNinjaWhite.dds",
        Ninja,
        Ninja,
        "Ninja white"
    ),
    slot!(
        "NinjaWhiteGlow",
        "NinjaWhiteGlowClothNinjaWhiteGlow.dds",
        Ninja,
        Ninja,
        "Ninja white glow"
    ),
];

/// Look up a slot by id (exact match).
pub fn slot(id: &str) -> Option<&'static Slot> {
    SLOTS.iter().find(|s| s.id == id)
}

/// Look up a slot by loose texture file name (case-insensitive), e.g. from a mod's `Textures-bin/`.
pub fn slot_by_file(name: &str) -> Option<&'static Slot> {
    SLOTS.iter().find(|s| s.file.eq_ignore_ascii_case(name))
}

/// Look up a slot by wad member name.
pub fn slot_by_member(member: &str) -> Option<&'static Slot> {
    SLOTS.iter().find(|s| s.member() == member)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_is_consistent() {
        let mut ids: Vec<_> = SLOTS.iter().map(|s| s.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), SLOTS.len(), "unique ids");
        for s in &SLOTS {
            assert!(
                s.file.starts_with(s.id) && s.file.ends_with(".dds"),
                "{}",
                s.id
            );
            assert!(!s.file.contains(['/', '\\']));
            assert_eq!(slot(s.id), Some(s));
            assert_eq!(slot_by_file(&s.file.to_lowercase()), Some(s));
            assert_eq!(slot_by_member(&s.member()), Some(s));
        }
        assert_eq!(SLOTS.iter().filter(|s| s.wad == Wad::Cloth).count(), 9);
        assert_eq!(SLOTS.iter().filter(|s| s.wad == Wad::ClothGlow).count(), 9);
        assert_eq!(SLOTS.iter().filter(|s| s.wad == Wad::ClothMask).count(), 5);
        assert_eq!(SLOTS.iter().filter(|s| s.wad == Wad::Ninja).count(), 5);
        assert_eq!(
            Wad::Cloth.rel_path(),
            "Data/Wads/Cloth_45151.Phyre.D3D11x64.gz"
        );
    }
}
