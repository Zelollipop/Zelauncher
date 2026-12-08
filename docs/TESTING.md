# Manual test checklist (release)

Automated tests cover the save format, Steam detection, robe backup/apply/restore and the launch steps on synthetic
data. These checks need a real machine, a real Steam and Journey. Tick each on Linux and on Windows.

Before starting: note where your current `SAVE.BIN` is (Settings → Save targets). Zelauncher backs it up before
replacing it, and Settings → Save backups can put it back.

## Install
- [ ] Installs and starts (Windows: per-user install, Start menu entry *Zelauncher 2.0*; SmartScreen warning is
      expected, as the installer is not signed).
- [ ] Window title bar: Linux slim bar (drag, double-click, minimize/maximize/close, edge resize); Windows native bar.
- [ ] First run finds Steam, Journey and your Steam account(s) without typing a path.

## Editor
- [ ] Level, robe, scarf and symbol choices are kept after restarting.
- [ ] Everything fits the default window without scrolling.
- [ ] Export writes a SAVE.BIN where you choose.

## Robes
- [ ] The robe screen lists Zelo Nebula and Zelo Pink under both colours, with previews for the selected tier
      (red: original fabric with the mod's face; white: the mod's robe).
- [ ] Import a robe folder (e.g. a copy of `Zelo_Pink`): the report, name, icon; it appears in the grid.
- [ ] Rename, change icon (PNG/JPEG/WebP), reset icon, delete.
- [ ] Settings → Original robe textures: Back up now / Check the backup report the build and "verified".

## Launch
- [ ] Original robe, Launch: the four steps pass, Journey starts at the chosen level with the chosen robe, scarf and
      symbol, and the launcher closes.
- [ ] A custom robe for the colour played: it shows in game (e.g. Zelo Pink red: the smile; white: the pink robe).
- [ ] Back to Original, Launch: the original robe is back in game.
- [ ] With Steam logged into another account: Launch stops at Check and offers *Launch anyway*.
- [ ] With Journey already running: Launch refuses at Check.
- [ ] Settings → Save backups lists the replaced saves; Restore puts one back (check in game).

## Windows specifics
- [ ] Steam in a non-default folder or a second library drive is found.
- [ ] Saves go to `%LOCALAPPDATA%\Annapurna Interactive\Journey\Steam` and Steam's `userdata\<id>\638230\remote`.
- [ ] Data lives in `%LOCALAPPDATA%\Zelauncher_v2`, settings in `%APPDATA%\Zelauncher_v2`.
- [ ] Uninstall (Settings → Apps) removes the app. Before uninstalling, restore the original robe in Settings:
      uninstalling does not touch the game's files.
