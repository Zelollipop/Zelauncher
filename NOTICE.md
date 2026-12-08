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
- **Zelauncher** by Zelollipop (MIT) — level/robe artwork and the save used to derive the clean template.

## Robes
- **Galaxy** robe mod — bundled sample robe.

## Bundled assets (`ui/src/assets/`, copied unmodified, each folder has its README and LICENSE)
- `arckoor/` — from JourneySaveParserHtml (GPL-3.0): level art, robe and scarf images, hand-drawn arrows,
  *Chasing Mother Across The World* backgrounds, the Journey glyph font, and the robe cloth shaders.
  The vertex shader is loaded with `highp` instead of `mediump` at runtime (see `RobeCloth.vue`).
- Eyeglass Condensed Bold font — as shipped by JourneySaveParserHtml (obtained from fontsgeek.com, which lists it
  as a free font; no further licence terms are included).
- `zelauncher/` — level (chapters 1–6) and robe tier icons from the original Zelauncher (MIT), used on the
  editor overview.

## Libraries
- Vue (MIT), Vite (MIT), Tauri (MIT/Apache-2.0).
- curtains.js — Martin Laxenaire (MIT): WebGL robe cloth animation.
- Simplex noise GLSL — Ashima Arts / Stefan Gustavson (MIT).

_Journey is © thatgamecompany / Annapurna Interactive. This project is unofficial and not affiliated with them._
