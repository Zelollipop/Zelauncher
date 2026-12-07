# Zelauncher_v2

Lightweight, local, cross-platform (Windows + Linux/Proton) launcher for *Journey* (2012, Steam):
generates `SAVE.BIN` on the fly (level, robe color/tier, scarf length, wayfarer symbol), swaps custom robe
textures with verified vanilla backups, and supports multiple Steam accounts.

Status: **M1 complete** — `save_engine`. See [`docs/PHASE1.md`](docs/PHASE1.md) for the architecture and roadmap.

## Layout
```
crates/save_engine/   pure SAVE.BIN generator/parser (+ embedded clean template)
tests/oracle/         Deno oracle running Arckoor's own TypeScript editor logic
tools/                reproducible generators (clean template)
docs/                 PHASE1.md (discovery & plan), SAVE_FORMAT.md
```

## Development
Requirements: Rust stable (rustup), Deno 2.x. The read-only reference checkouts (`Zelauncher/`,
`JourneySaveParserHtml/`, `Galaxy/`) are expected next to this folder; tests that need them skip when absent.

```sh
cargo test                     # all tests (exhaustive: 50 127 combinations)
cargo clippy --all-targets -- -D warnings

# regenerate the clean template (deterministic; source hash is pinned)
python3 -I tools/make_clean_template.py ../Zelauncher/data/game_saves/red/tier_1/bb/SAVE.BIN

# regenerate the Arckoor oracle digests
deno run --allow-read=.,.. --allow-write=tests/oracle tests/oracle/arckoor_oracle.ts
```

## Credits
Save format research, editor UI and styling: **arckoor**'s JourneySaveParserHtml — see [`NOTICE.md`](NOTICE.md).
