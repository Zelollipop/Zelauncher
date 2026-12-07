//! Byte-for-byte parity with Arckoor's own editor code.
//!
//! `tests/oracle/arckoor_digests.txt` is produced by `tests/oracle/arckoor_oracle.ts`, which imports
//! JourneySaveParserHtml's `offsets.ts` + `dataManager.ts` unmodified and applies the same writes
//! the editor components perform. Every one of the 50 127 combinations must match.

mod common;

use common::{all_configs, hex};
use save_engine::{PatchMode, TEMPLATE_SHA256, generate_with, template};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

const DIGESTS: &str = include_str!("../../../tests/oracle/arckoor_digests.txt");

fn expected() -> (String, BTreeMap<(u8, u32), String>, usize) {
    let mut tpl = String::new();
    let mut groups = BTreeMap::new();
    let mut count = 0;
    for line in DIGESTS
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
    {
        let parts: Vec<&str> = line.split_whitespace().collect();
        match parts.as_slice() {
            ["template", h] => tpl = (*h).to_owned(),
            ["count", n] => count = n.parse().unwrap(),
            [l, r, h] => {
                groups.insert((l.parse().unwrap(), r.parse().unwrap()), (*h).to_owned());
            }
            _ => panic!("bad oracle line: {line}"),
        }
    }
    (tpl, groups, count)
}

#[test]
fn oracle_used_the_same_template() {
    let (tpl, _, _) = expected();
    assert_eq!(tpl, TEMPLATE_SHA256);
}

#[test]
fn arckoor_mode_matches_oracle_for_every_combination() {
    let (_, groups, count) = expected();
    assert_eq!(groups.len(), 11 * 7);

    let mut actual: BTreeMap<(u8, u32), Sha256> = BTreeMap::new();
    let mut n = 0;
    for cfg in all_configs() {
        let save = generate_with(template(), &cfg, PatchMode::Arckoor).unwrap();
        actual
            .entry((cfg.level.get(), cfg.robe.raw()))
            .or_default()
            .update(&save);
        n += 1;
    }
    assert_eq!(n, count, "combination count differs from oracle");

    let mut mismatches = Vec::new();
    for (key, hasher) in actual {
        let got = hex(&hasher.finalize());
        if groups[&key] != got {
            mismatches.push(key);
        }
    }
    assert!(
        mismatches.is_empty(),
        "(level, robe) groups differing from Arckoor: {mismatches:?}"
    );
}
