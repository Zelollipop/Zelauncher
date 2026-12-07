# Phase 1 — Discovery & Architecture

_Audit date: 2026-12-07. Sources: `../Zelauncher/`, `../JourneySaveParserHtml/`, `../Galaxy/` (read-only references),
plus a read-only inspection of a real Proton install of Journey (Steam build 5289039)._

## Decisions (agreed 2026-12-07)

| Topic | Decision |
|---|---|
| App folder | `Zelauncher_v2/Zelauncher_v2/` (this repo) |
| Stack | Tauri v2 (Rust) + Vue 3 / Vite frontend built with Deno (no Nuxt, no Node required) |
| License | GPL-3.0 (derivative of Arckoor's GPL-3.0 parser; original Zelauncher is the author's own MIT code) |
| Save template | One clean, scrubbed template generated from Zelauncher's own saves (see `docs/SAVE_FORMAT.md`) |
| Toolchain | rustup (stable) installed under `~/.cargo`; Deno 2.x for frontend + oracle tests |

---

## 1. `Zelauncher/` (original Python/Tk launcher)

**Path handling** — nothing is auto-detected. First run prompts (Tk dialogs) for three folders, stored in
`~/Documents/Zelauncher/config.json`:

| Key | Meaning | Real value on Linux/Proton |
|---|---|---|
| `local_save` | `%LOCALAPPDATA%\Annapurna Interactive\Journey\Steam` | `<steam>/steamapps/compatdata/638230/pfx/drive_c/users/steamuser/AppData/Local/Annapurna Interactive/Journey/Steam` |
| `steam_save` | `<steam>/userdata/<accountid>/638230/remote` | same layout on Linux |
| `steam_shortcut` | folder containing `journey.url` | — |
| `second_account` | optional second `remote` folder | — |
| `bin_path` | bundled save tree, copied to `~/Documents/Zelauncher/game_saves` | — |

**Save write** (`main.py:168-180`) — `shutil.copy` of a pre-generated `SAVE.BIN` into *both* `local_save` and
`steam_save` (and `second_account`). No backup, not atomic, no validation.

**Launch** — `os.startfile(<steam_shortcut>/journey.url)` → Windows-only; depends on exact lowercase filename.

**Reusable art** (`Zelauncher/data/`):
- Levels (100×100 RGB): `bb.png`, `pd.png`, `sc.png`, `ug.png`, `tower.png`, `snow.png` — **levels 1–6 only**.
- Robes: `red.png`, `white.png`, `rtier1-4.png`, `wtier2-4.png`. Branding: `icon.png` (60×60), `banner.png` (800×330).

**Pre-generated save anomalies** (43 files):
- `red/tier_2/SAVE.BIN` is a stray duplicate of `red/tier_2/bb`.
- `white/tier_2/ug` actually contains robe 5 (White tier 3).
- `red/tier_1/ug` has scarf length 1 (all other UG saves: 22).
- Every save contains real companions' names + SteamIDs → generated saves must scrub them.

## 2. `JourneySaveParserHtml/` (Arckoor, GPL-3.0)

Full binary format is documented in [`SAVE_FORMAT.md`](SAVE_FORMAT.md). Key points:
- 32 768 bytes, little-endian, u32-aligned slots, magic `0x80000016` at `0x00`.
- **No checksum.** Proven: `red/tier_1/bb` vs `red/tier_2/bb` differ in exactly one byte (`0x08`); the editor
  never recomputes anything.
- Editor writes only 4 fields (u8): robe `0x08` (0–6), symbol `0x0C` (0–20), scarf `0x10` (0–30), level `0x18` (1–11).

**UI to port** (into `ui/`):
- Components: `editor/Layout.vue` (random arrow pair, 1.15× hover), `LevelSelect.vue`, `RobeSelect.vue`,
  `ScarfSelect.vue` (two-layer scarf + greyscale underlay, 6 px thumb, nathanj recommendation tables),
  `SymbolSelect.vue` (glyph font, 0.3 s fade, random), `Overview.vue`, `Checkbox.vue`.
- CSS: `assets/css/style.css` (clamp() type scale, `.hov`/`.hovLight`, time-of-day random light/dark theme from
  `useTheme.ts` selecting `cmatw_*` backgrounds).
- Fonts: `EyeglassCondensedBold.ttf`, `glyphsFont.ttf` (fantasticon from `images/symbols/0-20.svg`, codepoint `0xF101+n`).
- Images: `arrows/arrow{1-4}{L,R}.svg`, `robes/red1-4.png` + `white2-4.png` (256×512), `scarf/{red,white}.png`
  (2040×94), `levels/1-11.{avif,webp}` (1920×1080), `cmatw_{sunny,dark}{,_wide}.webp`.
- Cloth animation: curtainsjs (WebGL) + `shaders/{vertex,fragment}.glsl` (MIT, Ashima/Gustavson), with the
  existing static-PNG fallback when WebGL is unavailable.
- Not needed: Nuxt routing, drop-zone, parser/stats pages, `locations/*`.

**Credits to preserve:** arckoor, Coldknife2 (original parser), Peksa, Banj, Lovely Flight, Paleologos, nathanj
(scarf tables), aravshetikolava; offsets originally from zackmichaels5/Journey-Save-Editor.

## 3. `Galaxy/` (sample robe mod)

| Galaxy file | Game target | Format |
|---|---|---|
| `Wads/Cloth_45151.Phyre.D3D11x64.gz` | `<Journey>/Data/Wads/` | gzip → tar of `x64/Data/Textures/Bin/*.dds.D3D11x64` + `Data/Wads/*.lst` |
| `Wads/ClothGlow_54149…`, `ClothMask_35391…`, `Ninja_13775…` | same | same |
| `Textures-bin/*.dds` (15) | `<Journey>/Data/Textures/Bin/` | 11× ARGB8888 uncompressed, 4× Ninja DXT1 |

**Key finding:** each wad entry `*.dds.D3D11x64` = **unchanged vanilla Phyre header + raw DDS pixel bytes**
(DDS minus its 128-byte header). Verified byte-for-byte for all 15 textures; tar member lists match vanilla.
→ Custom robes need no Phyre encoder: validate user `.dds` (exact dimensions/format/mips/size as vanilla), splice
pixels after the vanilla wrapper header, repack the tar in the original member order, gzip, atomic write.

> **M3 correction:** this holds for Galaxy's files. In *vanilla*, the loose `.dds` pixels differ from the wad pixels, so the
> backup stores loose `.dds` verbatim (see `docs/ROBES.md`).

**Galaxy only modifies:** `ClothPlayerAtlasWhite1-3` + `…WhiteGlow1-3` (White tiers 2–4), `ClothPlayerScarf*` (5),
`Ninja*` (5, incl. `NinjaMask` which has *no* loose `.dds` in Galaxy). Red robe atlases are untouched vanilla.

**Texture slots** for the "Add Custom Robe" wizard (all optional, vanilla fallback):

| Group | Wad | Textures |
|---|---|---|
| Red robe tiers 1–4 | Cloth / ClothGlow | `ClothPlayerAtlasRed{0-3}`, `ClothPlayerAtlasRedGlow{0-3}` |
| White robe tiers 2–4 | Cloth / ClothGlow | `ClothPlayerAtlasWhite{1-3}`, `ClothPlayerAtlasWhiteGlow{1-3}` |
| Scarf | Cloth / ClothGlow / ClothMask | `ClothPlayerScarf`, `…ScarfFilled`, `…ScarfGlow`, `…ScarfGlowFilled`, `…ScarfMask` |
| Ninja | Ninja | `NinjaCloth…`, `NinjaGlow`, `NinjaMask`, `NinjaWhite`, `NinjaWhiteGlow` |

Robe value → texture mapping: robe 0–3 = `Red0-3`, robe 4–6 = `White1-3`.

## 4. Toolchain & stack

Machine (CachyOS, KDE Wayland): Python 3.14 + uv, Deno 2.9, gcc/clang, webkit2gtk-4.1 2.54, Qt6 WebEngine;
no Node, no Rust (rustup installed during Phase 2 / M0).

| | Tauri v2 | PyWebView |
|---|---|---|
| Size / cold start | ~5–10 MB, <1 s | PyInstaller onefile unpack ~1.5–3 s |
| Windows | WebView2 (preinstalled Win10/11) | WebView2 via pythonnet |
| Linux packaging | AppImage / .deb / .rpm via bundler | needs system GTK/WebKit bindings |
| Security | capability allowlist, CSP, dialog + opener plugins | every exposed function callable |

→ **Tauri v2**, Vue 3 + Vite via Deno. Deno also runs Arckoor's TS directly as a byte-for-byte **test oracle**.

### Layout
```
Zelauncher_v2/
  Cargo.toml                 # workspace
  crates/save_engine/        # pure: template + patch, parse; exhaustive + oracle tests
  crates/robe_manager/       # vanilla backup + sha256 manifest, DDS validation, wad repack, apply/restore
  crates/steam_manager/      # VDF, libraries, accounts, Proton/Flatpak paths, launch
  src-tauri/                 # thin Tauri commands, config (~/.config/zelauncher_v2 | %APPDATA%/Zelauncher_v2)
  ui/                        # Vue 3 + Vite; ported Arckoor components; About/Credits
  robes/galaxy/              # bundled robe
  tests/oracle/              # Deno script driving Arckoor's TS
  tools/                     # one-off generators (clean template)
  docs/
```

### Milestones
- **M0** Toolchain, workspace skeleton, git, docs.
- **M1** `save_engine` — clean template, patch/parse, exhaustive tests (1–11 × 7 × 31 × 21), Deno oracle parity.
- **M2** `steam_manager` — VDF/libraries/accounts, Win/Linux/Flatpak/Proton paths, fixture-tree tests.
- **M3** `robe_manager` — vanilla backup + hashes, DDS validation, wad rebuild, apply/restore, containment checks.
- **M4** Tauri shell — commands, capabilities, CSP, config, first-run setup.
- **M5** UI port — Arckoor editor, level-art toggle, account switcher, export via native Save dialog.
  Scarf slider shows the **maximum scarf for the chosen level start** (`SaveConfig::max_scarf`), defaults to it,
  and marks/limits values above it.
- **M6** Add-Custom-Robe wizard + bundled Galaxy.
- **M7** Apply & Launch pipeline with per-step status.
- **M8** Packaging (AppImage, Windows exe/NSIS) + manual in-game verification.

## 5. Open questions / edge cases (track until verified in-game)

1. **Licensing of assets** — EyeglassCondensedBold (fontsgeek, no license text) and level screenshots (TGC IP): confirm redistribution.
2. **Unknown fields** `0x04`, `0x14`, `0x19A0` and `0x158C` — see `SAVE_FORMAT.md` patch policy; verify in-game.
3. **Level range** — Zelauncher art covers 1–6; levels 7–11 behind an "advanced" switch with Arckoor-art fallback.
4. **Authoritative save location** — on this Proton install only `userdata/<id>/638230/remote/SAVE.BIN` exists
   (Steam Cloud `remotecache.vdf` tracks its sha1). Keep Zelauncher's write-both behaviour; test for cloud conflicts.
5. **Multi-account** — game uses the logged-in Steam account; detect active user and warn on mismatch.
6. **Launch** — `steam://rungameid/638230` via system opener (no shell); Flatpak: `flatpak run com.valvesoftware.Steam`;
   direct `Journey.exe` only on Windows; `.url` as last fallback.
7. **Which textures the game loads** — wads vs loose `.dds` vs loose `.dds.D3D11x64`; back up all three sets.
8. **Galaxy quirks** — `NinjaMask` modified without loose `.dds`; white-only robe; ship it as a robe package (M3: rebuilt tars are byte-identical to Galaxy's).
9. **Game updates / verify files** — detect via stored hashes + `appmanifest` buildid; re-capture vanilla backup.
10. **Running game** — detect `Journey.exe` before writing saves/textures.
