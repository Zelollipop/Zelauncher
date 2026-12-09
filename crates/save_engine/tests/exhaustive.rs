//! Exhaustive properties of the default (`Full`) generator over all 50 127 combinations.

mod common;

use common::{all_configs, hex};
use save_engine::{
    MAGIC, PatchMode, SAVE_SIZE, TEMPLATE_SHA256, generate, generate_with, offsets as o, parse,
    template,
};
use sha2::{Digest, Sha256};

/// Offsets `Full` mode may write in addition to Arckoor's four.
const FULL_ONLY: [usize; 5] = [
    o::FURTHEST_LEVEL,
    o::JOURNEY_AMOUNT,
    o::SCARF_MIRROR_A,
    o::SCARF_MIRROR_B,
    o::SYMBOL_AMOUNT,
];

#[test]
fn embedded_template_is_the_pinned_clean_template() {
    assert_eq!(hex(&Sha256::digest(template())), TEMPLATE_SHA256);
    let info = parse(template()).unwrap();
    assert_eq!(info.companions_current, 0);
    assert_eq!(info.companions_total, 0);
    assert_eq!(
        info.unique_symbol_amount, 21,
        "template keeps all glyphs collected"
    );
}

#[test]
fn template_has_no_companion_or_account_data() {
    let t = template();
    let regions = [
        (o::CURRENT_COMPANIONS, 8 * o::CURRENT_COMPANION_STRIDE),
        (o::COMPANION_AMOUNT, 0x15F8 - o::COMPANION_AMOUNT),
        (o::COMPANION_NAME, 8 * o::COMPANION_STRIDE),
    ];
    for (start, len) in regions {
        assert!(
            t[start..start + len].iter().all(|&b| b == 0),
            "region {start:#x} not scrubbed"
        );
    }
    assert_eq!(t[o::COMPANION_AMOUNT_TOTAL], 0);
}

#[test]
fn every_combination_is_valid_round_trips_and_only_touches_known_fields() {
    let t = template();
    for cfg in all_configs() {
        let save = generate(&cfg);
        assert_eq!(save.len(), SAVE_SIZE);
        assert_eq!(u32::from_le_bytes(save[0..4].try_into().unwrap()), MAGIC);

        // Parser round-trip.
        let info = parse(&save).unwrap();
        assert_eq!(info.config().unwrap(), cfg);
        assert_eq!(info.scarf_mirrors, (cfg.scarf.get(), cfg.scarf.get()));
        assert_eq!(
            info.furthest_level,
            cfg.level.get().min(6).max(t[o::FURTHEST_LEVEL])
        );

        // Lifetime symbol counter advanced like a real journey; scarf max follows from it.
        let base = u32::from(t[o::SYMBOL_AMOUNT]);
        let expected = base + u32::from(cfg.level.symbols_since_broken_bridge());
        assert_eq!(info.symbol_amount_full, expected);
        assert_eq!(info.max_scarf(), Some(cfg.max_scarf()));
        assert_eq!(u32::from(info.journeys), u32::from(cfg.robe.tier()) - 1);
        assert_eq!(cfg.scarf_is_reachable(), cfg.scarf <= cfg.max_scarf());

        // Full == Arckoor except at the three documented mirror offsets.
        let arckoor = generate_with(t, &cfg, PatchMode::Arckoor).unwrap();
        for (i, (a, b)) in save.iter().zip(&arckoor).enumerate() {
            if a != b {
                assert!(FULL_ONLY.contains(&i), "{cfg:?}: unexpected diff at {i:#x}");
            }
        }

        // Nothing outside the 7 patched bytes differs from the template.
        let touched = [o::LEVEL, o::ROBE, o::SCARF, o::SYMBOL];
        for (i, (a, b)) in save.iter().zip(t.iter()).enumerate() {
            if a != b {
                assert!(
                    touched.contains(&i) || FULL_ONLY.contains(&i),
                    "{cfg:?}: template byte {i:#x} changed"
                );
            }
        }
    }
}

#[test]
fn generation_is_deterministic() {
    let cfg = all_configs().nth(12_345).unwrap();
    assert_eq!(generate(&cfg), generate(&cfg));
}

#[test]
fn generated_saves_follow_a_real_first_journey() {
    use save_engine::{Level, RobeColor, max_scarf};
    // Lifetime counters and maximum scarf lengths of the real red/tier_1 and white saves.
    let counts = [25, 28, 32, 35, 39, 43];
    let red = [7, 12, 18, 22, 28, 30];
    let white = [13, 18, 24, 28, 30, 30];
    for l in 1..=6u8 {
        let level = Level::new(l).unwrap();
        let cfg = all_configs().find(|c| c.level == level).unwrap();
        let info = parse(&generate(&cfg)).unwrap();
        let i = usize::from(l - 1);
        assert_eq!(info.symbol_amount_full, counts[i], "level {l}");
        assert_eq!(
            max_scarf(level, RobeColor::Red).get(),
            red[i],
            "red level {l}"
        );
        assert_eq!(
            max_scarf(level, RobeColor::White).get(),
            white[i],
            "white level {l}"
        );
    }
}
