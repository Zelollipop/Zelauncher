# Desktop shell (`src-tauri/` + `ui/`)

Tauri v2 (Rust) with a Vue 3 + Vite frontend built by Deno. Logic lives in the crates. `src-tauri/src/service.rs`
holds the app-level logic (unit-tested, no Tauri), and `commands.rs` only adapts it.

## Folders
| | Linux | Windows |
|---|---|---|
| settings `config.json` | `$XDG_CONFIG_HOME/zelauncher_v2` (`~/.config/zelauncher_v2`) | `%APPDATA%\Zelauncher_v2` |
| data: `vanilla/`, `robes/`, `robe_state.json`, `save_backups/` | `$XDG_DATA_HOME/zelauncher_v2` (`~/.local/share/zelauncher_v2`) | `%LOCALAPPDATA%\Zelauncher_v2` |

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

## Accounts
Detected Steam accounts get the id `steam-<account id>` and the persona name as their label. Their save folders are
the account's Steam `remote` folder plus the local (Proton prefix) folder. Detection refreshes those folders unless
the user edited them. Accounts that are no longer found are kept. Manual accounts get the id `custom-<n>`.
Removing an account only changes the settings; no file is deleted.

## Development
```sh
cd ui && deno install                                    # once
deno run -A ui/node_modules/@tauri-apps/cli/tauri.js dev     # from the repo root: Vite + app with HMR
deno run -A ui/node_modules/@tauri-apps/cli/tauri.js build --no-bundle   # release binary (target/release/zelauncher)
```
To try the app without touching your real settings, run it with `XDG_CONFIG_HOME=<some temp dir>`.

## Measurements (M4, Linux, KDE Wayland)
- Release binary: 4.9 MB. UI bundle: 83 KB JS + 3 KB CSS.
- Memory (PSS) is dominated by WebKitGTK: about 160 MB in the app process plus about 315 MB in the web process,
  even for this small page. `WEBKIT_DISABLE_DMABUF_RENDERER=1` moves memory between processes without lowering the
  total. To revisit in M8. Windows uses WebView2 instead.
