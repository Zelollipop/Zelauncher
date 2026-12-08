# Desktop shell (`src-tauri/` + `ui/`)

Tauri v2 (Rust) with a Vue 3 + Vite frontend built by Deno. Logic lives in the crates. `src-tauri/src/service.rs`
holds the app-level logic (unit-tested, no Tauri), and `commands.rs` only adapts it.

## Folders
| | Linux | Windows |
|---|---|---|
| settings `config.json` | `$XDG_CONFIG_HOME/zelauncher_v2` (`~/.config/zelauncher_v2`) | `%APPDATA%\Zelauncher_v2` |
| data: `vanilla/`, `robes/`, `bundled_robes/`, `robe_state.json`, `save_backups/` | `$XDG_DATA_HOME/zelauncher_v2` (`~/.local/share/zelauncher_v2`) | `%LOCALAPPDATA%\Zelauncher_v2` |

Data is separate from settings because the vanilla robe backup is about 80 MB and doesn't belong in a roaming profile.
`config.json` is written atomically. On load, out-of-range or hand-edited values are repaired. An unreadable file is
renamed to `config.json.bad-<time>` and never silently lost.

## Security model
- **Commands:**
  - every command must be listed in `build.rs` (`AppManifest::commands`) and granted in `capabilities/default.json`;
  - a unit test checks that `build.rs`, the handler list and the capability file name the same commands;
  - no core or plugin permission is granted to the UI.
- **Dialogs run in Rust:**
  - folder pickers and the *Export SAVE.BIN* dialog are opened by the command itself, so the UI never supplies a
    path that gets written to;
  - paths typed by the user are only *checked*, read-only, and are re-validated by the command that stores them;
  - save folders must be a real Steam `remote` folder or the local Journey save folder.
- **CSP (production)** — enforced by a unit test (no `unsafe-inline`, `unsafe-eval` or remote origins):
  ```
  default-src 'self'; script-src 'self'; style-src 'self'; img-src 'self' data:; font-src 'self';
  connect-src ipc: http://ipc.localhost; object-src 'none'; base-uri 'none'; form-action 'none'; frame-src 'none'
  ```
  `devCsp` adds `'unsafe-inline'` styles and the Vite HMR socket for development only. `freezePrototype` is on and
  `withGlobalTauri` is off.
- **No network and no `eval`:** the build has no `eval`/`new Function` and no remote assets. Vue templates are
  compiled ahead of time.

## Commands
`app_info`, `get_state`, `detect` (read-only scan; adds newly found Steam accounts to the settings),
`check_game_dir`, `check_save_dir`, `pick_game_dir`, `pick_save_dir`, `complete_setup`, `set_game_dir`,
`account_add`, `account_update`, `account_remove`, `account_select`, `set_preferences`, `levels` (scarf limits per
level and robe colour), `export_save`.

Robes (M6, logic in `src-tauri/src/robes.rs`):
- `robes_list` (bundled + user robes with icons as data URLs, broken packages, the original robe's icon),
  `robe_select(color, id)` (stored in `config.robe_red` / `config.robe_white`; `null` = the original robe; refused
  for a colour the robe is not made for);
- the import wizard: `robe_import_pick` (`folder` or `files`; opens the dialog, makes the vanilla backup if needed,
  returns the per-file report and keeps the result in memory), `robe_import_icon`, `robe_import_commit`,
  `robe_import_cancel`;
- `robe_set_icon` (file dialog in Rust), `robe_reset_icon`, `robe_rename` and `robe_delete` (user robes only; deleting
  the selected robe selects the original one);
- `vanilla_status` (optionally re-verifying every file), `vanilla_backup` (reads the game only; unknown builds need
  the user's consent), `vanilla_restore` (writes the original textures back; refused if another tool changed robe
  files, unless forced).

Window (Linux only, see below): `window_minimize`, `window_toggle_maximize`, `window_close`, `window_drag`.

Bundled robes come from the bundle's resource folder (`<resources>/robes`). Development builds run from `target/`,
where Tauri's resource copy lands in the wrong folder with current cargo, so they read `resources/robes` from the
source tree instead. They are unpacked in a background thread at start (see `docs/ROBES.md`).

## Accounts
Detected Steam accounts get the id `steam-<account id>` and the persona name as their label. Their save folders are
the account's Steam `remote` folder plus the local (Proton prefix) folder. Detection refreshes those folders unless
the user edited them. Accounts that are no longer found are kept. Manual accounts get the id `custom-<n>`.
Removing an account only changes the settings; no file is deleted.

## UI (M5)
The main view is a port of Arckoor's editor (`ui/src/components/editor/`, adapted from JourneySaveParserHtml):
- an overview of four blocks, each showing the current choice large with its category (Level Select, Robe Select,
  Scarf Length, Symbol Select) in small type underneath. Level and robe use the original Zelauncher's 100×100
  icons at the glyph's size; levels without one (7 and up) show a square crop of Arckoor's art; one selector at a time
  with a random pair of hand-drawn arrows, and *Back*;
- the day/night background, chosen at random with the sunny theme most likely around noon (Arckoor's `useTheme`);
- a collapsible navbar with the bouncing arrow;
- *Export* and *Launch* (Launch arrives in M7) replace *Download*. When more than one account is registered, a small
  "✦ account" marker centred under the buttons opens the list of accounts to play on; with one account it is hidden.

Changes from Arckoor's behaviour:
- **Fits the window:** Arckoor's sizes follow the window width only. Here fonts, art, arrows and spacing are also
  limited by the height, so a launcher-sized window (default 1180×760) needs no scrolling.
- **Choices are remembered:** level, robe, scarf and symbol are saved to the settings file as soon as they change.
  Scarf dragging is batched (150 ms), and anything pending is saved when the window closes.
- **Scarf:** the recommendation is the longest scarf possible when *entering* the level. It uses nathanj's tables,
  with the row chosen by the generated save's symbol count. A dashed mark shows it on the scarf. Changing the level
  or robe moves the scarf with that maximum when it was at the maximum, and lowers it when it would exceed the new
  one. A longer scarf is allowed, with a note: other players can share glyphs during the level.
- **Robe cloth:** uses curtains.js directly instead of vue-curtains. If WebGL is unavailable, too slow, or not ready
  within 4 s, the static robe image is shown instead. Arckoor's vertex shader is loaded with `highp`, because some
  WebKitGTK/ANGLE + driver setups (seen on an NVIDIA RTX 5080) run vertex `mediump` at 16 bits. There the noise
  overflows to NaN and the cloth is not drawn at all.
- There is no consent gate and no companions page: generated saves have no companions.

## Title bar
On Linux the native GTK title bar is tall and out of place, so the app turns it off at start and the UI draws a slim
one (28 px: name, minimize, maximize, close; drag to move, double-click to maximize). Edge resizing of the
undecorated window is handled by tao. `app_info.custom_titlebar` tells the UI; the `--titlebar` CSS variable shifts the
layout. Windows keeps its native title bar (already slim, with snapping).

## UI (M6): robes
- **Robe screen:** the cloth view (30vh instead of Arckoor's 40vh) with tier and colour, and under it a grid of robe
  tiles for the chosen colour only (see *Robe colours* in `docs/ROBES.md`); each colour remembers its own choice: *Original*, the bundled robes, the user's robes, and a final **+** tile for the import wizard. The selected
  tile has the dashed white outline; names are shown small under the tiles, with the author in the tooltip.
  Right-click or ⋯ opens a tile menu: Rename…, Change icon…, Delete (two clicks); bundled robes only offer Change icon…
  and show their credit.
- The *Original* tile follows the robe colour (red or white). It is rendered from the vanilla backup like the other
  robes once a backup exists; before that it shows the original Zelauncher's `red.png` or `white.png` (mirrored, so both face the same way).
- **Overview:** when a custom robe is active, its icon sits as a small mark on the robe block.
- **Import wizard** (modal, 3 named steps: Choose the files, Check them, Name and icon): choose a mod folder or `.dds` files; the report (✓ used, = unchanged, – ignored,
  ✗ refused, each with its reason, and a clear refusal when nothing is usable); name, author and icon (rendered
  preview, or "Use my own picture…"), with the icon guidelines.
- **Settings → Original robe textures:** backup status and folder, "Check the backup" (full verification), "Back up
  now", and "Restore original textures now" (two clicks; "Restore anyway" if another tool changed the files).

`deno task check` (in `ui/`) runs `vue-tsc` in strict mode.

Screenshot aid: build or serve the UI with `VITE_ZL_START_VIEW=level|robe|scarf|symbol|settings|about|import` to
open that view at start (`import` opens the robe screen with the import wizard). When unset, as in normal builds, it has no effect.

## Development
```sh
cd ui && deno install                                    # once
deno run -A ui/node_modules/@tauri-apps/cli/tauri.js dev     # from the repo root: Vite + app with HMR
deno run -A ui/node_modules/@tauri-apps/cli/tauri.js build --no-bundle   # release binary (target/release/zelauncher)
```
To try the app without touching your real settings and data, run it with `XDG_CONFIG_HOME=<temp dir>` and
`XDG_DATA_HOME=<temp dir>`.

## Measurements (M4, Linux, KDE Wayland)
- Release binary: 4.9 MB at M4, 6.6 MB at M5 with all art embedded (UI: 192 KB JS, 10 KB CSS, about 1.8 MB images and fonts).
- Memory (PSS) is dominated by WebKitGTK: about 160 MB in the app process plus about 315 MB in the web process,
  even for this small page. `WEBKIT_DISABLE_DMABUF_RENDERER=1` moves memory between processes without lowering the
  total. To revisit in M8. Windows uses WebView2 instead.
