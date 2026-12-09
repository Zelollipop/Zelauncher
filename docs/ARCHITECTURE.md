# Architecture

Zelauncher 2.0 is a [Tauri v2](https://tauri.app) desktop app: a Rust backend and a Vue 3 + Vite frontend rendered by
the system web view (WebKitGTK on Linux, WebView2 on Windows). All logic lives in Rust; the frontend only displays
state and calls commands.

## Components
```
crates/save_engine/    SAVE.BIN generation and parsing. Pure: no I/O.            → docs/SAVE_FORMAT.md
crates/steam_manager/  Steam, game, account and save-folder detection; launching. Read-only. → docs/STEAM.md
crates/robe_manager/   Vanilla texture backup, robe packages and import, applying and restoring robes. → docs/ROBES.md
crates/safe_fs/        Atomic writes, capped reads, path containment, SHA-256.
src-tauri/             The app: settings, commands, launch pipeline, save backups, permissions and CSP.
ui/                    Vue 3 frontend, adapted from arckoor's JourneySaveParserHtml.
tests/oracle/          Runs arckoor's own TypeScript editor logic (Deno) to produce reference digests.
tools/                 Generator for the clean save template.
packaging/             Arch PKGBUILD and the Linux desktop entry.
```
The crates do not depend on Tauri, and each is tested on its own. In `src-tauri/`, `service.rs` holds the app logic
(unit-tested without Tauri) and `commands.rs` adapts it to the UI.

## Files the app keeps
| | Linux | Windows |
|---|---|---|
| Settings: `config.json` | `$XDG_CONFIG_HOME/zelauncher_v2` (`~/.config/zelauncher_v2`) | `%APPDATA%\Zelauncher_v2` |
| Data: `vanilla/`, `robes/`, `bundled_robes/`, `bundled_robes_removed.json`, `robe_state.json`, `save_backups/`, `background` | `$XDG_DATA_HOME/zelauncher_v2` (`~/.local/share/zelauncher_v2`) | `%LOCALAPPDATA%\Zelauncher_v2` |

Data is kept apart from settings because the vanilla texture backup is about 80 MB per game build and does not
belong in a roaming profile.

`config.json` is written atomically. On load, out-of-range values and unrecognised option values are reset to their
defaults; the rest of the file is kept. A file that cannot be parsed at all is renamed to `config.json.bad-<time>` rather than overwritten.

## Security model
- **Commands:** every command is listed in `build.rs` and granted in `capabilities/default.json`. A unit test checks
  that `build.rs`, the handler list and the capability file name the same commands. No core or plugin API is exposed
  to the UI.
- **Dialogs run in Rust:** file and folder pickers (game folder, save folders, robe import, pictures, *Export*) are
  opened by the command that uses the result, so the UI never supplies a path that gets written to. Paths typed into
  the UI are only checked, read-only, and are validated again by the command that stores them. Save folders must be a
  real Steam `remote` folder or the local Journey save folder.
- **Content Security Policy (production),** enforced by a unit test (no `unsafe-inline`, `unsafe-eval` or remote
  origins):
  ```
  default-src 'self'; script-src 'self'; style-src 'self'; img-src 'self' data:; font-src 'self';
  connect-src ipc: http://ipc.localhost; object-src 'none'; base-uri 'none'; form-action 'none'; frame-src 'none'
  ```
  `devCsp` additionally allows inline styles and the Vite hot-reload socket during development. `freezePrototype` is
  on and `withGlobalTauri` is off. Vue templates are compiled ahead of time; nothing uses `eval`. All assets are
  bundled.
- **Pictures** chosen by the user (robe icons, background) are recognised by their magic bytes (PNG, JPEG, WebP; never
  SVG), size-checked, copied into the data folder and served to the UI as data URLs.
- **Writes** to the game and save folders go through `safe_fs::atomic_write` (temporary file, sync, rename) and are
  read back and verified.

## Commands
| Area | Commands |
|---|---|
| Setup and settings | `app_info`, `get_state`, `detect`, `check_game_dir`, `check_save_dir`, `pick_game_dir`, `pick_save_dir`, `complete_setup`, `set_game_dir`, `set_preferences` |
| Accounts | `account_add`, `account_update`, `account_remove`, `account_select` |
| Saves | `levels` (scarf limits per level and robe colour), `export_save`, `save_backups_list`, `save_backup_restore` |
| Background | `background_get`, `background_pick`, `background_clear` |
| Robes | `robes_list`, `robe_select`, `robe_import_pick`, `robe_import_icon`, `robe_import_commit`, `robe_import_cancel`, `robe_set_icon`, `robe_reset_icon`, `robe_rename`, `robe_delete` |
| Original textures | `vanilla_status`, `vanilla_backup`, `vanilla_restore` |
| Launch | `launch_check`, `launch_robe`, `launch_save`, `launch_start` |
| Window (Linux) | `window_minimize`, `window_toggle_maximize`, `window_close`, `window_drag` |

## Accounts
Detected Steam accounts get the id `steam-<account id>` and their persona name as label. Their save folders are the
account's Steam `remote` folder plus the local save folder (inside the Proton prefix on Linux). Detection refreshes
those folders unless they were edited by hand. Accounts that are no longer found are kept. Manually added accounts get
the id `custom-<n>`. Removing an account only changes the settings; no file is deleted.

## Launch pipeline
**Launch** runs four steps (`src-tauri/src/launch.rs`). The UI calls one command per step and shows each result as it
arrives: done, needs consent (with a button), or failed (with the reason and *Try again*).
1. **Check:** a valid Journey folder, Steam found, Journey not running, and the account Steam uses (logged in, or most
   likely to start with) matches the save's account. The save's account is its Steam id, or the id in its
   `userdata/<id>/638230/remote` folder. On a mismatch nothing is written and the UI offers *Launch anyway*.
2. **Robe:** installs the robe chosen for the save's colour (`robe_red` / `robe_white`), or restores the original
   robe. If the launcher has never changed this game, the original robe needs no backup and nothing is read or
   written. Otherwise the vanilla backup is created the first time, then only files whose content changes are
   written, verified, and recorded in `robe_state.json`. If another tool changed the robe files the step asks before
   replacing them; an unknown game build asks before it is backed up.
3. **Save:** `SAVE.BIN` for the current choice is written to each of the account's save folders (each validated
   again), atomically, and read back. The file it replaces is backed up first.
4. **Journey:** started through Steam (`steam_manager::launch_plan`). Once it is running, the launcher closes.

Whether Journey is running is checked again before the robe and save steps, which refuse to write while it runs.

### Save backups
`<data>/save_backups/<account id>/<unix ms>-<steam|local>.BIN` holds each replaced `SAVE.BIN`, unless it is
identical to the new save or to the newest backup. The newest 20 per account are kept. *Settings → Save backups*
lists them with what they contain (level, robe, scarf) and restores one into all of the account's save folders,
backing up the save it replaces. Backup names coming from the UI are accepted only in exactly that form.

## User interface
The main view is a port of arckoor's editor (`ui/src/components/editor/`):
- an overview of four blocks (Level, Robe, Scarf, Symbol). Each shows the current choice, using the original
  Zelauncher's hand-drawn icons (by Sleepymothhh) for levels 1–6 and the robe tiers, and arckoor's level art for
  later levels. One selector is open at a time, framed by a random pair of hand-drawn arrows;
- the waving robe cloth (curtains.js and arckoor's shaders), a collapsible navbar with the bouncing arrow, and the
  glyph font for wayfarer symbols;
- *Export* and *Launch* in place of the web editor's *Download*, and an account marker when several accounts exist.

Differences from the web editor:
- **Fits the window:** sizes are limited by the window height as well as its width, so the default 1180×760 window
  needs no scrolling.
- **Choices are remembered** in the settings as soon as they change (scarf dragging is batched).
- **Scarf limit:** the slider marks the longest scarf possible when *entering* the chosen level (nathanj's tables;
  see `SAVE_FORMAT.md`). Changing level or robe keeps the scarf at the maximum if it was there and lowers it if it
  would exceed the new one. Longer scarves remain possible, with a note, as they break the vanilla experience.
- **Robe cloth fallback:** if WebGL is unavailable, too slow or not ready within 4 s, the static robe image is shown.
  The vertex shader is compiled with `highp` instead of `mediump`, because some WebKitGTK/ANGLE and driver
  combinations run `mediump` at 16 bits, where the noise overflows and the cloth is not drawn.
- **Background:** *Settings → Appearance* chooses Day, Night, or following the system light/dark setting (live,
  through `prefers-color-scheme`). A user picture can replace the art; Day/Night then still selects the light or dark
  styling of the controls.
- No companions page: generated saves start with empty companion lists.

**Robe screen:** below the cloth, a grid of the robes available for the current colour: *Original*, the bundled
robes, the user's robes and a **+** tile that opens the import wizard (choose files → check them → name and icon).
Each colour remembers its own choice. A tile's menu offers rename and delete for user robes, remove for bundled
robes (Settings → *Bundled robes* brings them back), and change icon for all.

**Title bar:** on Linux the window is created without the native GTK title bar (`tauri.linux.conf.json`) and the
UI draws a slim one (move, minimise, maximise, close); edge resizing is handled by the windowing library. Windows keeps its native title bar.
