//! Checks against real game-produced saves from the read-only reference checkouts.
//! Skipped (with a message) when `../Zelauncher` / `../JourneySaveParserHtml` are absent.

mod common;

use common::references_dir;
use save_engine::{PatchMode, SaveError, journeys_for, offsets as o, parse, patch, validate};
use std::path::{Path, PathBuf};

fn zelauncher_saves() -> Option<Vec<(String, Vec<u8>)>> {
    let root = references_dir().join("Zelauncher/data/game_saves");
    if !root.is_dir() {
        eprintln!("skipping: {} not found", root.display());
        return None;
    }
    let mut out = Vec::new();
    collect(&root, &root, &mut out);
    out.sort();
    Some(out)
}

fn collect(root: &Path, dir: &Path, out: &mut Vec<(String, Vec<u8>)>) {
    for e in std::fs::read_dir(dir).unwrap() {
        let p: PathBuf = e.unwrap().path();
        if p.is_dir() {
            collect(root, &p, out);
        } else if p.file_name().is_some_and(|n| n == "SAVE.BIN") {
            let key = p
                .parent()
                .unwrap()
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .into_owned();
            out.push((key, std::fs::read(&p).unwrap()));
        }
    }
}

#[test]
fn all_reference_saves_validate_and_parse() {
    let Some(saves) = zelauncher_saves() else {
        return;
    };
    assert_eq!(saves.len(), 43);
    for (name, bytes) in &saves {
        validate(bytes).unwrap_or_else(|e| panic!("{name}: {e}"));
        let info = parse(bytes).unwrap();
        info.config().unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(info.unique_symbol_amount, 21, "{name}");
    }
}

#[test]
fn reference_save_labels_match_parsed_robe() {
    let Some(saves) = zelauncher_saves() else {
        return;
    };
    for (name, bytes) in &saves {
        let info = parse(bytes).unwrap();
        let cfg = info.config().unwrap();
        let color = if name.starts_with("red") {
            "red"
        } else {
            "white"
        };
        let tier: u8 = name.split("tier_").nth(1).unwrap()[..1].parse().unwrap();
        let expected = (color, tier);
        let got = (
            if matches!(cfg.robe.color(), save_engine::RobeColor::Red) {
                "red"
            } else {
                "white"
            },
            cfg.robe.tier(),
        );
        if name == "white/tier_2/ug" {
            // Known error in the original Zelauncher's data: this save holds White tier 3.
            assert_eq!(got, ("white", 3));
        } else {
            assert_eq!(got, expected, "{name}");
        }
    }
}

/// For every pair of real saves that differ only in editor-writable fields, patching one with
/// the other's values in Arckoor mode must reproduce the other byte-for-byte.
#[test]
fn arckoor_patch_reproduces_real_save_pairs() {
    let Some(saves) = zelauncher_saves() else {
        return;
    };
    let editable = [o::ROBE, o::SYMBOL, o::SCARF, o::LEVEL];
    let mut pairs = 0;
    for (an, a) in &saves {
        for (bn, b) in &saves {
            if an == bn {
                continue;
            }
            let only_editable = a
                .iter()
                .zip(b)
                .enumerate()
                .all(|(i, (x, y))| x == y || editable.contains(&i));
            if !only_editable {
                continue;
            }
            let target = parse(b).unwrap().config().unwrap();
            let mut buf = a.clone();
            patch(&mut buf, &target, PatchMode::Arckoor).unwrap();
            assert_eq!(&buf, b, "patching {an} -> {bn}");
            pairs += 1;
        }
    }
    // red/tier_1 <-> red/tier_2 for all six levels (+ stray red/tier_2 copy), both directions.
    assert!(
        pairs >= 12,
        "expected real pairs to exercise, found {pairs}"
    );
    eprintln!("verified {pairs} real save pairs");
}

#[test]
fn arckoor_placeholder_parses() {
    let p = references_dir().join("JourneySaveParserHtml/docs/PLACEHOLDER.BIN");
    let Ok(bytes) = std::fs::read(&p) else {
        eprintln!("skipping: {} not found", p.display());
        return;
    };
    let info = parse(&bytes).unwrap();
    assert_eq!(
        (info.robe, info.scarf, info.level, info.symbol),
        (6, 30, 1, 0)
    );
    assert_eq!((info.journeys, info.unique_symbol_amount), (255, 21));
}

#[test]
fn rejects_wrong_size_and_magic() {
    assert_eq!(validate(&[0u8; 100]), Err(SaveError::WrongSize(100)));
    let mut bad = save_engine::template().to_vec();
    bad[0] = 0;
    assert!(matches!(validate(&bad), Err(SaveError::BadMagic(_))));
    let cfg = parse(save_engine::template()).unwrap().config().unwrap();
    assert!(
        patch(&mut bad, &cfg, PatchMode::Full).is_err(),
        "must not patch invalid buffers"
    );
}

/// No real save has a scarf longer than the computed level-start maximum.
#[test]
fn real_scarf_lengths_never_exceed_level_start_maximum() {
    let Some(saves) = zelauncher_saves() else {
        return;
    };
    let mut at_max = 0;
    for (name, bytes) in &saves {
        let info = parse(bytes).unwrap();
        let max = info.max_scarf().unwrap().get();
        assert!(
            info.scarf <= max,
            "{name}: scarf {} > max {max}",
            info.scarf
        );
        at_max += usize::from(info.scarf == max);
    }
    assert!(at_max >= 39, "only {at_max} saves at the maximum");
}

/// The engine advances the lifetime symbol counter exactly like the real first-journey saves.
#[test]
fn generated_symbol_counter_matches_real_first_journey() {
    let Some(saves) = zelauncher_saves() else {
        return;
    };
    for (name, bytes) in saves.iter().filter(|(n, _)| n.starts_with("red/tier_1/")) {
        let real = parse(bytes).unwrap();
        let generated = parse(&save_engine::generate(&real.config().unwrap())).unwrap();
        assert_eq!(
            generated.symbol_amount_full, real.symbol_amount_full,
            "{name}"
        );
        assert_eq!(generated.max_scarf(), real.max_scarf(), "{name}");
    }
}

/// Real saves tie the robe tier to the completed-journeys counter, and the engine writes the same.
/// (`red/tier_1` saves are excluded: v1 made them by editing a tier 2 save's robe byte.)
#[test]
fn journeys_counter_matches_robe_tier_like_real_saves() {
    let Some(saves) = zelauncher_saves() else {
        return;
    };
    for (name, bytes) in saves.iter().filter(|(n, _)| !n.starts_with("red/tier_1/")) {
        let real = parse(bytes).unwrap();
        let robe = real.config().unwrap().robe;
        assert_eq!(u32::from(real.journeys), journeys_for(robe), "{name}");
        let generated = parse(&save_engine::generate(&real.config().unwrap())).unwrap();
        assert_eq!(generated.journeys, real.journeys, "{name}");
    }
}

/// Patching an existing save (e.g. one carrying companions met online) never alters its
/// companion data or lifetime counters, in either mode.
#[test]
fn patch_preserves_companions_of_existing_saves() {
    let Some(saves) = zelauncher_saves() else {
        return;
    };
    let companion_regions = [
        (o::CURRENT_COMPANIONS, 8 * o::CURRENT_COMPANION_STRIDE),
        (o::COMPANION_AMOUNT, 0x15F8 - o::COMPANION_AMOUNT),
        (o::COMPANION_AMOUNT_TOTAL, 4),
        (o::COMPANION_NAME, 8 * o::COMPANION_STRIDE),
        (o::SYMBOL_AMOUNT, 4),
    ];
    let target = parse(save_engine::template()).unwrap().config().unwrap();
    let mut with_companions = 0;
    for (name, bytes) in &saves {
        with_companions += usize::from(parse(bytes).unwrap().companions_total > 0);
        for mode in [PatchMode::Arckoor, PatchMode::Full] {
            let mut buf = bytes.clone();
            patch(&mut buf, &target, mode).unwrap();
            for (start, len) in companion_regions {
                assert_eq!(
                    buf[start..start + len],
                    bytes[start..start + len],
                    "{name} {mode:?} {start:#x}"
                );
            }
        }
    }
    assert_eq!(
        with_companions,
        saves.len(),
        "every reference save has met companions"
    );
}
