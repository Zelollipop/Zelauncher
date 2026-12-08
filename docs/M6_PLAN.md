# M6 plan — robe grid, custom robe import, bundled robes

Agreed with the user on 2026-12-08; M5 = commit `2328999`. Launching and applying robes to the game stays in M7.
Read `docs/ROBES.md` (the robe_manager design from M3) and `docs/APP.md` first.

## Decisions
- **Bundled robes**, credit-only (community mods shared freely; no licence). Credit goes in the manifest `author`
  and in `NOTICE.md`. Not in About (the user removed the Galaxy line).
  | id | Name | Source folder (read-only) | Author field |
  |---|---|---|---|
  | `zelo-nebula` | Zelo Nebula | `../Zelo_Nebula/` (was `Galaxy/`) | Alastor, re-edited by TofuRabbit |
  | `zelo-pink` | Zelo Pink | `../Zelo_Pink/` | Purplemist4, re-edited by TofuRabbit |
- **Users must be able to import their own robes** (the wizard is required, not optional).
- **Size:** lighter is better, bigger is acceptable. Ship the bundled robes compressed. Measured: a raw package
  is 43–44 MB, `tar | zstd -19` gives 6.6 MB (Nebula) and 5.4 MB (Pink).
- **Picker = a grid of robe icons.** Each robe has a square icon: rendered from its textures by default, and the
  user can replace it with their own picture (formatting guidelines below).
- UI style rules from M5 still apply (see the memory note `ui-style-preferences`): minimal Journey styling,
  no bulky form controls on the main screen, no privacy-marketing wording.

## Facts found (2026-12-08)
- `Zelo_Nebula/`: `Wads/*.gz` (4) + `Textures-bin/*.dds` (15), the same layout as the old Galaxy (16 textures).
- `Zelo_Pink/`: `Wads/*.gz` (4) + **`Textures/Bin/*.dds` (16, includes `NinjaMaskClothNinjaMask.dds`)**.
  The importer (`robe.rs` `pixels_from_mod_folder`, ~line 328) only knows `Textures-bin` and `Data/Textures/Bin`,
  so Pink's loose textures were most likely **ignored**: its package came out as 17 textures, all from the wads.
  Fix first: add `Textures/Bin` (and `Data/Wads` as is), then confirm Pink's package includes its loose `.dds`.
  Check whether the loose and wad copies agree, as the Galaxy parity test does (`tests/real_data.rs`, ignored test).
- The two cloth wads differ between the robes, as expected.
- Texture formats: `ClothPlayerAtlasWhite{1,2,3}` 1024×256 and `ClothPlayerScarf*` 512×2048 are **uncompressed
  RGBA** (no FourCC); `NinjaCloth*` 2048×1024 is **DXT1**. A pure-Rust DXT1 decoder is about 60 lines, so no new crate
  is needed.
- Dev tool `cargo run --release -p robe_manager --example build_galaxy -- <game dir> <build id> <mod folder> <out>
  <id> <name> [author]` packages a mod. It needs the game installed (it takes a temporary vanilla backup, read-only).
  Rename it to `build_robe`. Game build here: 5289039.
- `Galaxy` is still named in: README.md, NOTICE.md, docs/PHASE1.md, docs/ROBES.md, robe_manager `store.rs`,
  `robe.rs`, `wad.rs`, `tests/robes.rs`, `tests/real_data.rs` and `examples/build_galaxy.rs`. Rename to the
  "Galaxy-layout"/mod-folder wording or to Zelo_Nebula, as appropriate. `real_data.rs` should point at `../Zelo_Nebula`
  (and add Zelo_Pink).

## Work items
1. **robe_manager**
   - Recognise the `Textures/Bin` layout and add a test fixture for it (synthetic, small).
   - **Icon rendering:** `render_icon(&Robe) -> PNG bytes`, 256×256.
     - Suggestion: crop the most characteristic region of `ClothPlayerAtlasWhite1` (the robe pattern), scale it to
       fit, and mask it with a robe silhouette, like the original Zelauncher's `red.png` and `rtier*.png` style.
     - Look at the decoded atlases first and pick the region that reads best at 96 px.
     - Deterministic output, so it can be tested.
     - The PNG encoder must be small: stored/deflate via `miniz_oxide` (already in tree?) or a tiny writer.
       Check `cargo tree` before adding anything.
   - **Custom icon:** `set_icon(robe_id, bytes)` and `reset_icon(robe_id)`.
     - Validate the magic bytes (PNG/JPEG/WebP; never SVG), size ≤ 2 MB, dimensions 64–1024 px, square
       (±2 %, otherwise refused with a message).
     - Stored next to the manifest. Also allowed for bundled robes: the override goes in the user data dir, never in
       the resource dir.
   - Rename robes: name and author for user robes only.
2. **Bundled robe resources**
   - Build `zelo-nebula` and `zelo-pink` packages, compressed (`.tar.zst`, or zstd per file).
   - Shipped as Tauri `resources`, not embedded in the binary.
   - Decide where they come from at build time: committing ~12 MB of binaries to git vs a build script that needs
     the game. Recommendation: commit the compressed packages under `resources/robes/` (Git LFS is not set up).
     **Ask the user before committing binaries.**
   - Decompress on first use into the data dir cache, verified by the manifest hashes.
   - Bundled robes cannot be deleted. The manifest `author` carries the credit. Add both to `NOTICE.md`.
3. **Commands** (each added to `build.rs` COMMANDS + capabilities; the `command_lists_agree` test enforces this):
   - `robes_list` → `{id, name, author, bundled, icon (data URL or asset path), textures}`.
   - `robe_select` (stored in `config.robe`).
   - `robe_import_pick` (Rust-side folder/file dialog) → validation report.
   - `robe_import_commit` (name, author) → new robe id.
   - `robe_set_icon` (Rust-side file dialog), `robe_reset_icon`, `robe_rename`, `robe_delete` (user robes only).
   - `vanilla_status` (backup present, build id, verified) and `vanilla_restore` (Settings: restore original
     textures now).
4. **UI**
   - Robe screen: the existing cloth view (tier/colour) plus a **grid of robe icons** under it.
     - "Original Robe" first, then the bundled robes, then the user's robes, and a final **"+" tile** that opens the
       import wizard.
     - The selected tile is outlined (dashed white, like the level picture). Name on hover or under the tile, small.
   - The overview robe block gets a small mark when a custom robe is active.
   - **Import wizard** (modal, Journey-styled, 3 steps):
     1. Pick a mod folder or `.dds` files.
     2. Validation results: per texture OK or the reason (wrong size/format/unknown file), and a clear refusal if
        nothing usable is found.
     3. Name, author, icon (auto-rendered preview, with "Use my own picture…").
   - Robe tile context: rename, change or reset icon, delete (two-step, as with accounts).
   - **Icon guidelines** shown in the wizard and in the change-icon dialog:
     - Square PNG, JPEG or WebP, 256×256 recommended (64–1024 px accepted), ≤ 2 MB.
     - Transparent background works best (PNG/WebP), with the robe centred and about 10 % margin.
     - Shown at about 96 px, so avoid fine detail and text.
   - Settings: vanilla backup panel (status, folder, "Restore original textures now", with two-step confirm).
5. **Docs/tests**
   - Update ROBES.md, APP.md, NOTICE.md and README (with the icon guidelines).
   - Unit tests for icon validation, render determinism, the Pink layout and the commands list.
   - Screenshots via `target/screens/shot.sh` (see below).

## Working notes for the next session
- Toolchain: `export PATH=$HOME/.cargo/bin:$PATH`. Use `< /dev/null` on cargo/deno commands. UI: `cd ui && deno task
  check && deno task build`. App: `deno run -A ui/node_modules/@tauri-apps/cli/tauri.js build --no-bundle` from the
  repo root.
- Deno refuses npm versions younger than 24 h. Pin an older one instead of overriding.
- Screenshots: `target/screens/shot.sh <none|level|robe|scarf|symbol|settings|about> <out.png>` runs the Vite dev
  server and the debug app with `XDG_CONFIG_HOME=target/screens/cfg`, a copy of the user's config that holds a fake
  second account. Run `cargo build -p zelauncher` first. Never use `pkill -f` with a pattern that appears in the
  command itself (it kills the shell); use `pkill -x zelauncher`.
- Never write to the user's game folder in M6 (applying is M7). Never touch the real `~/.config/zelauncher_v2`.
- Commit only after the user approves. End commit messages with the attribution line given in the session.
- Packaged test output from 2026-12-08 is in `target/robe_out/` (not committed; rebuild after the layout fix).
