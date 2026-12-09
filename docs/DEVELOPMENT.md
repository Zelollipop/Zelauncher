# Development

Zelauncher 2.0 is a Tauri v2 app: a Rust backend split into small crates, and a Vue 3 + Vite frontend built with Deno.
Version **2.0.0**. The architecture and the reasoning behind it are in [`PHASE1.md`](PHASE1.md); the app itself in
[`APP.md`](APP.md).

## Layout
```
crates/save_engine/   pure SAVE.BIN generator/parser (+ embedded clean template)
crates/steam_manager/ Steam/game/account/save-folder detection, launching (read-only)
crates/robe_manager/  vanilla backup (sha256-verified), robe packages/import, atomic apply & exact restore
crates/safe_fs/       atomic writes, path containment, capped reads, hashing
src-tauri/            Tauri v2 shell: commands, config, capabilities, CSP
ui/                   Vue 3 + Vite frontend (built with Deno)
tests/oracle/         Deno oracle running Arckoor's own TypeScript editor logic
tools/                reproducible generators (clean template)
packaging/            Arch PKGBUILD, desktop entry
.github/workflows/    CI: tests on Linux and Windows, AppImage and Windows installer, draft releases
docs/                 SAVE_FORMAT.md, STEAM.md, ROBES.md, APP.md, PACKAGING.md, TESTING.md, PHASE1.md
```

## Requirements
Rust stable (rustup), Deno 2.x, and on Linux the WebKitGTK 4.1 development packages. The read-only reference
checkouts (`Zelauncher/`, `JourneySaveParserHtml/`, `Zelo_Nebula/`, `Zelo_Pink/`) are expected next to this folder;
tests that need them skip when they are absent.

## Commands
```sh
(cd ui && deno install)        # frontend dependencies, once
(cd ui && deno task check)     # type-check the UI (vue-tsc, strict)
deno run -A ui/node_modules/@tauri-apps/cli/tauri.js dev   # run the app (see docs/APP.md)
cargo test                     # all tests (exhaustive: 50 127 combinations)
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy --workspace --exclude zelauncher --target x86_64-pc-windows-gnu -- -D warnings   # Windows parity check
cargo run -p steam_manager --example detect   # read-only detection on this machine
cargo test -p robe_manager --test real_data -- --ignored   # read-only: real backup + Zelo robe parity

# regenerate the clean template (deterministic; source hash is pinned)
python3 -I tools/make_clean_template.py ../Zelauncher/data/game_saves/red/tier_1/bb/SAVE.BIN

# regenerate the Arckoor oracle digests
deno run --allow-read=.,.. --allow-write=tests/oracle tests/oracle/arckoor_oracle.ts
```

Packaging and releases: [`PACKAGING.md`](PACKAGING.md). Manual test checklist: [`TESTING.md`](TESTING.md).
