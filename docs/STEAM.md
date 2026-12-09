# Steam & game detection (`crates/steam_manager`)

Read-only: nothing in this crate writes to disk. All host inputs go through `HostEnv`, so every
rule below is covered by tests on fake directory trees (`crates/steam_manager/tests/`).

## Steam installations (in preference order)
| OS | Candidates |
|---|---|
| Windows | registry `HKCU\Software\Valve\Steam\SteamPath`, `HKLM\SOFTWARE\WOW6432Node\Valve\Steam\InstallPath`, `C:\Program Files (x86)\Steam`, `C:\Program Files\Steam` |
| Linux native | `$XDG_DATA_HOME/Steam` (default `~/.local/share/Steam`), `~/.steam/steam`, `~/.steam/root`, `~/.steam/debian-installation` |
| Linux Flatpak | `~/.var/app/com.valvesoftware.Steam/{.local/share/Steam, data/Steam, .steam/steam}` |
| Linux Snap | `~/snap/steam/common/.local/share/Steam` |

Candidates are canonicalized (symlinks like `~/.steam/steam` collapse into one) and must contain
`steamapps/` plus `userdata/` or `config/`. When several installs exist, the one that has Journey wins.

## Libraries and the game
- Libraries = Steam root + every existing `path` in `steamapps/libraryfolders.vdf` (current format) or the
  numeric entries of the legacy `LibraryFolders` format.
- Journey is found through `steamapps/appmanifest_638230.acf` in each library. The `apps` list in
  `libraryfolders.vdf` is **not** used — it does not reliably list Journey.
- `installdir` must be a single plain path component (no `..`, separators, drive letters); the folder must
  contain `Journey.exe`, `Data/Wads/`, `Data/Textures/Bin/`. `buildid` is kept to detect game updates.

## Accounts
- Union of numeric `userdata/<id>/` folders (`0` = anonymous, ignored) and `config/loginusers.vdf` users
  (SteamID64 − 76561197960265728 = account id).
- Display name: `PersonaName` from `loginusers.vdf`, else `userdata/<id>/config/localconfig.vdf`
  (`UserLocalConfigStore/friends/PersonaName`), else the numeric id. The login name (`AccountName`) is kept
  only for matching `AutoLoginUser` and must never be shown by default.
- Save folder of an account: `userdata/<id>/638230/remote/`.

## Active account (whose save Journey will load)
1. Steam running: `ActiveProcess/ActiveUser` (Windows registry, or `registry.vdf` on Linux), non-zero and known.
2. `AutoLoginUser` login name (registry / `registry.vdf`), case-insensitive.
3. `MostRecent = 1` in `loginusers.vdf` (older Steam).
4. Latest `Timestamp` in `loginusers.vdf` (newer Steam has no `MostRecent`).

The launch check stops when the save's account differs from the active one (see `ARCHITECTURE.md`).

## Save locations
For the selected account, `SAVE.BIN` goes to (like the original Zelauncher):
1. Steam remote: `userdata/<id>/638230/remote/SAVE.BIN`;
2. Local: `%LOCALAPPDATA%\Annapurna Interactive\Journey\Steam` on Windows, or on Linux the same path inside the
   Proton prefix `<library>/steamapps/compatdata/638230/pfx/drive_c/users/steamuser/AppData/Local/` (the game's
   library first, then the Steam root). `steam_autocloud.vdf` there records the owning account.

Folders picked manually are accepted **only** if, after resolving symlinks, they are one of these two shapes
(`.../userdata/<numeric id>/638230/remote` or `.../Annapurna Interactive/Journey/Steam`).

## Launching
Always through Steam, executed directly with fixed arguments (never a shell), first that spawns wins:

| Install | Order |
|---|---|
| Windows | `<steam root>\steam.exe steam://rungameid/638230` → `explorer.exe <uri>` → `explorer.exe <Journey.url>` |
| Linux native | `steam <uri>` → `xdg-open <uri>` → `xdg-open <Journey.url>` |
| Linux Flatpak | `flatpak run com.valvesoftware.Steam <uri>` → `xdg-open` … |
| Linux Snap | `snap run steam <uri>` → `xdg-open` … |

`is_journey_running()` checks `/proc/*/cmdline` for `Journey.exe` on Linux (Proton/Wine) and
`tasklist /FI "IMAGENAME eq Journey.exe"` on Windows, so saves and textures are never written while the game runs.

`cargo run -p steam_manager --example detect` prints what detection finds on the current machine, read-only (ids
and names masked; `--show` reveals them).
