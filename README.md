# Zelauncher_v2

Lightweight, local, cross-platform (Windows + Linux/Proton) launcher for *Journey* (2012, Steam):
generates `SAVE.BIN` on the fly (level, robe color/tier, scarf length, wayfarer symbol), swaps custom robe
textures with verified vanilla backups, and supports multiple Steam accounts.

Status: **M3 complete** — `save_engine`, `steam_manager`, `robe_manager`. See [`docs/PHASE1.md`](docs/PHASE1.md) for the architecture and roadmap.

## Layout
```
crates/save_engine/   pure SAVE.BIN generator/parser (+ embedded clean template)
crates/steam_manager/ Steam/game/account/save-folder detection, launching (read-only)
crates/robe_manager/  vanilla backup (sha256-verified), robe packages/import, atomic apply & exact restore
crates/safe_fs/       atomic writes, path containment, capped reads, hashing
tests/oracle/         Deno oracle running Arckoor's own TypeScript editor logic
tools/                reproducible generators (clean template)
docs/                 PHASE1.md (discovery & plan), SAVE_FORMAT.md, STEAM.md, ROBES.md
```

## Development
Requirements: Rust stable (rustup), Deno 2.x. The read-only reference checkouts (`Zelauncher/`,
`JourneySaveParserHtml/`, `Galaxy/`) are expected next to this folder; tests that need them skip when absent.

```sh
cargo test                     # all tests (exhaustive: 50 127 combinations)
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy --workspace --target x86_64-pc-windows-gnu -- -D warnings   # Windows parity check
cargo run -p steam_manager --example detect   # read-only detection on this machine
cargo test -p robe_manager --test real_data -- --ignored   # read-only: real backup + Galaxy parity

# regenerate the clean template (deterministic; source hash is pinned)
python3 -I tools/make_clean_template.py ../Zelauncher/data/game_saves/red/tier_1/bb/SAVE.BIN

# regenerate the Arckoor oracle digests
deno run --allow-read=.,.. --allow-write=tests/oracle tests/oracle/arckoor_oracle.ts
```

## Credits
Save format research, editor UI and styling: **arckoor**'s JourneySaveParserHtml — see [`NOTICE.md`](NOTICE.md).
