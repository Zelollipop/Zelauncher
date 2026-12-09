# Credits & third-party notices

Zelauncher_v2 by **Zelollipop** — GPL-3.0 (see `LICENSE`).

## Save editor, styling & format research
- **arckoor** — [JourneySaveParserHtml](https://github.com/arckoor/JourneySaveParserHtml) (GPL-3.0): `SAVE.BIN`
  offsets and editor logic ported to `crates/save_engine`; editor UI, styling, animations and assets ported to `ui/`.
- **Coldknife2** — original JourneySaveParserHtml.
- **zackmichaels5** — Journey-Save-Editor (offsets the editor drew from).
- **nathanj** — scarf-length recommendation tables.
- Further JourneySaveParserHtml contributors: Peksa, Banj, Lovely Flight, Paleologos, aravshetikolava.

## Original launcher
- **Zelauncher** by Zelollipop (MIT) — the save used to derive the clean template.
- **Sleepymothhh** — the hand-drawn level and robe tier icons of the original Zelauncher, reused on the editor overview; the Pink Desert icon is also the app icon (`src-tauri/icons/`).

## Robes (bundled, `resources/robes/`)
Community robe mods shared freely by their authors; shipped with credit and without other licence terms.
- **Zelo Nebula** — made by **Alastor**, re-edited by **TofuRabbit**.
- **Zelo Pink** — made by **Purplemist4**, re-edited by **TofuRabbit**.

## Bundled assets (`ui/src/assets/`, copied unmodified, each folder has its README and LICENSE)
- `arckoor/` — from JourneySaveParserHtml (GPL-3.0): level art, robe and scarf images, hand-drawn arrows,
  *Chasing Mother Across The World* backgrounds, the Journey glyph font, and the robe cloth shaders.
  The vertex shader is loaded with `highp` instead of `mediump` at runtime (see `RobeCloth.vue`).
- Eyeglass Condensed Bold font — as shipped by JourneySaveParserHtml (obtained from fontsgeek.com, which lists it
  as a free font; no further licence terms are included).
- `zelauncher/` — level (chapters 1–6) and robe tier icons from the original Zelauncher (MIT), hand-drawn by
  **Sleepymothhh**, used on the
  editor overview, and its `red.png` and `white.png`, used for the original robe tile until a vanilla backup exists.

## Libraries
- Vue (MIT), Vite (MIT), Tauri (MIT/Apache-2.0).
- lzma-rust2 (Apache-2.0): unpacks the bundled robes.
- curtains.js — Martin Laxenaire (MIT): WebGL robe cloth animation.
- Simplex noise GLSL — Ashima Arts / Stefan Gustavson (MIT).

_Journey is © thatgamecompany / Annapurna Interactive. This project is unofficial and not affiliated with them._
