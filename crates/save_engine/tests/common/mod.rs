#![allow(dead_code)]

use save_engine::{Level, Robe, SaveConfig, Scarf, Symbol};
use std::path::PathBuf;

/// Every config in the oracle's canonical order: level, robe, scarf, symbol (innermost).
pub fn all_configs() -> impl Iterator<Item = SaveConfig> {
    Level::all().flat_map(|level| {
        Robe::ALL.into_iter().flat_map(move |robe| {
            Scarf::all().flat_map(move |scarf| {
                Symbol::all().map(move |symbol| SaveConfig {
                    level,
                    robe,
                    scarf,
                    symbol,
                })
            })
        })
    })
}

/// Directory holding the read-only reference checkouts (parent of this repo).
pub fn references_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
