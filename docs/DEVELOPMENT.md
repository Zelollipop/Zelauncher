# Development

How the program is organised is described in [`ARCHITECTURE.md`](ARCHITECTURE.md).

## Requirements
- Rust (stable, via rustup)
- Deno 2.x (builds the frontend and runs the oracle test)
- Linux: the WebKitGTK 4.1 development packages

Some tests compare against the original reference projects (`Zelauncher/`, `JourneySaveParserHtml/`, `Zelo_Nebula/`,
`Zelo_Pink/`) when they are checked out next to this repository. Without them, those tests are skipped.

## Build and run
```sh
(cd ui && deno install)                                      # frontend dependencies, once
deno run -A ui/node_modules/@tauri-apps/cli/tauri.js dev     # run with hot reload
deno run -A ui/node_modules/@tauri-apps/cli/tauri.js build --no-bundle   # release binary: target/release/zelauncher
```
To run the app without touching your own settings and data, set `XDG_CONFIG_HOME` and `XDG_DATA_HOME` to empty
folders (Linux).

## Tests and checks
```sh
cargo test                                             # all tests, including every save combination (50 127)
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy --workspace --exclude zelauncher --target x86_64-pc-windows-gnu -- -D warnings   # Windows build of the crates
(cd ui && deno task check)                             # strict type-check of the UI (vue-tsc)
```
CI runs the same checks on Linux and Windows (`.github/workflows/build.yml`).

Tests that read a real Journey installation are opt-in and read-only:
```sh
cargo run -p steam_manager --example detect                  # what detection finds on this computer
cargo test -p robe_manager --test real_data -- --ignored     # real texture backup, bundled-robe parity
```

## Reference data
- **Save template:** `crates/save_engine/assets/template.bin` is generated deterministically (the source file's hash
  is pinned):
  `python3 -I tools/make_clean_template.py ../Zelauncher/data/game_saves/red/tier_1/bb/SAVE.BIN`
- **Oracle digests:** `tests/oracle/arckoor_digests.txt` comes from running arckoor's own editor code over every
  combination; the Rust tests must match it byte for byte:
  `deno run --allow-read=.,.. --allow-write=tests/oracle tests/oracle/arckoor_oracle.ts`
