# Custom robes (`robe_manager`)

## Managed files
28 player texture slots (see `crates/robe_manager/src/slots.rs`), each present three times in the game folder:

| File | Content |
|---|---|
| `Data/Wads/{Cloth_45151,ClothGlow_54149,ClothMask_35391,Ninja_13775}.Phyre.D3D11x64.gz` | gzip of a v7 tar; member `x64/Data/Textures/Bin/<file>.D3D11x64` = Phyre header + raw pixels |
| `Data/Textures/Bin/<file>.D3D11x64` | byte-identical to the wad member (verified for all 28 in build 5289039) |
| `Data/Textures/Bin/<file>` (`.dds`) | 128-byte DDS header + pixels of the **same shape** |

**Note:** in vanilla, the loose `.dds` pixels are *not* the same as the wad pixels
(25–50 % of bytes differ for every slot). They look like source art next to the cooked textures. So the backup
stores the loose `.dds` files as they are and does not try to derive them. In the bundled robe mods (Zelo Nebula,
Zelo Pink), all three copies agree.

Total: 60 files (4 wads + 28 + 28), about 139 MB.

## Vanilla backup
`<data dir>/vanilla/<build id>/`:
```
manifest.json        format, build_id, created_unix, files{rel: {size, sha256}}, slots{id: layout}
wads/*.gz            the 4 vanilla wads, verbatim
dds/<slot>.dds       the 28 vanilla loose .dds, verbatim
```
`.D3D11x64` files are rebuilt from the wads. Every one of the 60 files is checked against its recorded SHA-256
when the backup is created and on every load. If any check fails, the backup is refused.

Creating a backup:
1. Reads the game read-only, checks that each loose `.D3D11x64` equals its wad member, and that each DDS parses and has
   the same pixel size as its wad member.
2. **Known build** (hashes embedded from `known_vanilla/<build>.json`; 5289039 today): all 60 hashes must match.
   Otherwise the backup is refused with `ForeignRobe` (see *Robe mods installed by hand* below).
   **Unknown build:** refused unless the caller passes `TrustPolicy::AllowUnknownBuild` (the UI asks for confirmation first).
3. Refused if `robe_state.json` shows a Zelauncher robe still installed.
4. Writes to `.incoming-*`, re-loads and verifies that copy, then renames it into place. An existing backup is never
   overwritten.

### Robe mods installed by hand (`adopt.rs`)
Robe mods ship their wads and loose `.dds` files, never the loose `.dds.D3D11x64` copies, so a mod installed by hand
leaves those copies vanilla while the wads change (the game reads the wads). Such a game fails step 1 or 2 with
`Error::ForeignRobe`, and the originals are no longer on disk. To keep that robe:
1. `adopt::capture` copies the installed robe files out of the game (read-only on the game) into
   `<data dir>/adopt/<build>/`, laid out like a mod folder (`Data/Wads/*.gz`, `Data/Textures/Bin/*.dds`), with the size
   and SHA-256 of each file in `capture.json`. For a known build only the files that differ from the original are
   copied. A capture is never overwritten; it stays until it is finished or discarded.
2. The user runs Steam's *Verify integrity of game files*.
3. Finishing takes the backup as usual (still refused while the files are not the originals), verifies the copy
   against `capture.json`, reads it with the mod-folder import, adds it as a user robe, deletes the copy and installs
   the robe. The robe chosen for launching is not changed.

The UI offers this from Settings (*Original robe textures*), from the robe step of Launch (`adopt_robe`) and from
*Add robe*.

To regenerate known hashes for a new build, run this read-only command:
`cargo run -p robe_manager --example known_vanilla -- <Journey dir> <build> > crates/robe_manager/known_vanilla/<build>.json`
(then add the build to `known_vanilla()`).

## Robe packages
```
<robes>/<id>/robe.json            {format: 1, id, name, author?, description?, preview?, textures{slot: {sha256}}}
<robes>/<id>/textures/<slot>.dds  vanilla DDS header + new pixels
<robes>/<id>/preview.(png|jpg|webp)   optional, shipped with the package
<robes>/<id>/icon.(png|jpg|webp)      optional, the user's own icon (not hashed, not part of the content)
```
- `id`: `[a-z0-9-]{1,48}`. It must equal the folder name and is derived from the display name (`slugify`, made unique).
  Renaming a robe changes its name and author only, never its id.
- Texture paths come from the slot table, never from JSON. Unknown slot ids and hash mismatches mark the package as
  broken; the UI lists it as an error.
- The preview is checked by magic bytes (PNG, JPEG, WebP; ≤ 8 MB). SVG is refused.
- Bundled robes are unpacked into their own cache folder and cannot be renamed; they can be removed (see
  *Bundled robes* below). User robes are in
  `<data dir>/robes`. The store refuses folder setups where the two overlap each other or the backup.

### Robe colours
A robe is *for the red robe* if it replaces a red-robe atlas (`ClothPlayerAtlasRed0–3` or their glows) or the red
character's body and face (`Ninja`, `NinjaGlow`); *for the white robe* if it replaces a white-robe atlas
(`ClothPlayerAtlasWhite1–3` or glows) or the white character (`NinjaWhite`, `NinjaWhiteGlow`); and for both if it only
replaces textures both colours share (scarf, robe masks, `NinjaMask`) (`Robe::colors`). The app keeps one choice per colour
(`robe_red`, `robe_white`), so a white-robe mod's scarf is never installed for a red-robe run: launching applies
the robe chosen for the colour of the save being played. The grid lists every robe for both colours: a robe that
leaves this colour's robe as it is can still be chosen for it, for its scarf, face or masks (the icon then shows the
original robe with the robe's own face, and the tile's tooltip says so).
Zelo Nebula and Zelo Pink are for both colours. Both restyle the white robe, and both also draw a grin on the red
character's face in `Ninja` (Pink: a toothy smile; Nebula: a grin and white eyes). Pink also changes the alpha of
`ClothPlayerAtlasMask6` very slightly (most pixels by less than 16/255); Nebula replaces all four robe masks
(`ClothPlayerAtlasMask1/3/5/6`).

### Icons (`icon.rs`)
- **Rendered:** a 256×256 PNG of a hooded robe silhouette (like the original Zelauncher's robe icons) dressed in the
  left half of a robe atlas: plain cloth at the top, the hem pattern (atlas x ≈ 360–512: triangles and bands) at the
  bottom, running across the robe. The icon follows the selected colour and tier (save `robe` value 0–6: red tiers
  1–4 = `ClothPlayerAtlasRed0–3`, white tiers 2–4 = `ClothPlayerAtlasWhite1–3`), so the grid shows each robe as it
  will look in that tier:
  - cloth: the robe's own atlas for that tier, else the original one (the robe leaves that tier as it is), else
    another of its atlases of that colour, else one of the other colour or a plain colour;
  - face: the robe's own `Ninja` / `NinjaWhite`, else the original one. The face sits at the same place in both
    textures (x ≈ 384–634, y ≈ 680–870 of 2048×1024) and is stored upside down (eyes below the mouth).
  The original textures come from the vanilla backup (`VanillaBackup::game_texture`: wad pixels with the DDS header,
  each file checked against the manifest; the loose `.dds` files have different pixels and even a different layout).
  Before a backup exists they are read from the game folder itself (read-only, `texture_from_game`), only when those
  files match the embedded original hashes of the build; otherwise plain robe colours and a drawn face are used.
  The Original tile always shows the old Zelauncher pictures (`red.png`, mirrored `white.png`). Uncompressed 32-bit and DXT1 textures are decoded (top mip only). The output depends only on
  the textures (tested). Transparent cloth stays transparent: the figure is drawn with the atlas alpha
  (premultiplied), so hidden pixel colours never show.
- **Banner:** Arckoor's robe pictures (256×512) are the left half of the robe atlas turned on its side (atlas x → banner
  y, atlas y → banner x; checked against all seven). When a custom robe replaces the atlas of the selected tier, the
  robe selector shows that atlas the same way (`render_robe_banner_for`); otherwise the original picture, as the game
  keeps its own robe for that tier. Fully transparent pixels take the colour of their nearest visible neighbour
  (`fill_hidden_colours`), so texture filtering on the waving cloth cannot bleed hidden colours into its edges.
- **Scarf:** when a robe replaces `ClothPlayerScarfFilled`, the scarf slider shows its scarf
  (`render_robe_scarf_for`, 2048×96). That texture is the full scarf at rest with its glyphs already drawn, and none
  of the effects the game adds on top (`ClothPlayerScarf`, the glow textures and `ClothPlayerScarfMask` feed those).
  It (512×2048) holds four vertical strips: x 32–128 red, 160–256 a red variant, 288–384 icy, 416–512 white. The
  preview lays the strip of the save's colour on its side (root on the left), pixels and transparency as they are.
- **Serving and caching:** the robe list names previews (`icon-<id>-<value>-<hash>.png`, `banner-…`, `scarf-…`,
  `custom-<id>-<size>x<mtime>.<ext>`) instead of embedding them. The webview loads them from the app's own
  `zlpreview:` scheme (`RobeLib::preview`), which only serves names of the current listing, draws a picture on its
  first request (on a worker thread) and keeps it in `<data dir>/cache/previews/`. The hash covers everything the
  picture depends on (renderer version, robe content key, value, source of the originals), so a name always means
  the same picture and the webview may cache it for good; files no listing names any more are deleted once per run.
- **Listing:** checking a robe hashes its textures (tens of MB a robe). `RobeStore::with_hash_memo` remembers each
  texture's SHA-256 by path, size and modification time in `<data dir>/cache/texture_hashes.json`, so listing only
  re-hashes changed files; the start-up check of the unpacked bundled robes uses it too (`bundled::install_with`).
  Installing a robe in the game still hashes every byte it writes (`Robe::pixels`).
- **Custom:** `RobeStore::set_icon` / `reset_icon`. Accepted: PNG, JPEG or WebP by magic bytes (never SVG), ≤ 2 MB,
  64–1024 px, square within 2 %. User robes keep it next to the manifest; bundled robes keep it in
  `<data dir>/robes/.icons/<id>/` (dot folders are not listed as robes), never in the app's resources.
- Guidelines shown to users: square PNG, JPEG or WebP, 256×256 recommended, ≤ 2 MB; transparent background with the
  robe centred and about 10 % margin; shown at about 96 px, so no fine detail or text.

### Import
The wizard *inspects* its input first (`inspect_mod_folder`, `inspect_dds_files`) and shows one line per file:
used, unchanged (same as the original), ignored (with the reason) or refused (with the reason). It keeps whatever is
usable; if nothing is, the import is refused with the first reason. The strict API (`add_from_mod_folder`,
`add_from_dds`) refuses the whole input if any file is refused.
- **DDS files:** each must match the vanilla shape exactly: width, height, depth, mips, cube flags, FourCC/DX10
  format, bit count and masks, data size. The header is normalised to vanilla. Picked files are matched to slots by
  file name (`ClothPlayerAtlasWhite1ClothPlayerAtlasWhite1.dds`).
- **Mod folder:** wads in `Wads/` or `Data/Wads/`; loose textures in `Textures-bin/`, `Textures/Bin/` (Zelo Pink), `Bin/` (Zelo Nebula) or
  `Data/Textures/Bin/`.
  - Wads must have exactly the same members and sizes as vanilla.
  - Only changed player-robe members are taken. Changes to other members are ignored with a warning.
  - A modified Phyre header is refused.
  - Loose `.dds` files fill slots that the wads don't change. If a loose file and a wad disagree, the wad version is
    used and a warning is shown.

## Apply / restore (`apply`)
1. The game build (from `appmanifest`) must equal the backup build. Otherwise a new backup is required.
2. Fast path: if `robe_state.json` has the same selection and every file still has the hash we wrote, nothing is
   done.
3. If files were changed by something else (not vanilla, not our last write), the apply fails with
   `GameFilesChanged` unless forced. A forced *Original* restore repairs the files.
4. The engine builds all 60 target files in memory:
   - wads with overrides are re-tarred in place (same order, same headers) and gzipped with the original FNAME and mtime;
   - other wads are copied verbatim from the backup;
   - for *Original*, every target is checked against the manifest before anything is written.
5. Each file is written atomically only if its hash differs, then read back and verified. The state file is written last.

**Mod parity (real data):** for both Zelo Nebula and Zelo Pink, every loose texture is read and agrees with the
mod's wads, and the tars rebuilt from the import are byte-identical to the mod's own wads after decompression (the
gzip bytes differ only because of compression settings). Run:
`cargo test -p robe_manager --test real_data -- --ignored` (read-only; uses a temp dir).

## Bundled robes (`bundled.rs`)
| id | Name | Source folder | Author (manifest) | Textures | Packed |
|---|---|---|---|---|---|
| `zelo-nebula` | Zelo Nebula | `../Zelo_Nebula/` | Alastor, re-edited by TofuRabbit | 20 | 5.9 MB |
| `zelo-pink` | Zelo Pink | `../Zelo_Pink/` | Purplemist4, re-edited by TofuRabbit | 17 | 4.6 MB |

Shipped as Tauri resources (`resources/robes/` → `<resources>/robes/`), not in the binary:
```
<resources>/robes/<id>/robe.json                    the package manifest, unchanged
<resources>/robes/<id>/textures/<slot>.dds.lzma     LZMA "alone" stream of textures/<slot>.dds
```
A raw package is 43–44 MB. LZMA (preset 9, decoded by `lzma-rust2` with no extra dependencies) packs both robes into
10.5 MB, against 12 MB with zstd -19 and 15.6 MB with gzip -9. Unpacking runs at about 250 MB/s.

On start, the app unpacks them into `<data dir>/bundled_robes/<id>/` in the background: staged in a dot folder, every
texture checked against the SHA-256 in `robe.json`, then renamed into place. A cache entry whose `robe.json` differs
from the resource, or that no longer loads, is rebuilt; entries no longer shipped are removed. A damaged resource is
reported and skipped.

The user can remove a bundled robe from its tile menu: its id is added to `<data dir>/bundled_robes_removed.json`,
its cache entry is deleted, and it is no longer unpacked or listed (`bundled::install_except`). The app's resources
are not touched. A robe chosen for a colour goes back to *Original*. Settings → *Bundled robes* deletes the file, and
the next listing unpacks them again.

The packages are produced with these developer tools (they read the game to take a temporary vanilla backup and
never write to it; when a robe is installed, pass the launcher's backup root, e.g. `~/.local/share/zelauncher_v2/vanilla`,
in place of the Journey dir):
```sh
cargo run --release -p robe_manager --example build_robe -- <Journey dir> 5289039 ../Zelo_Nebula resources/robes zelo-nebula "Zelo Nebula" "Alastor, re-edited by TofuRabbit"
cargo run --release -p robe_manager --example build_robe -- <Journey dir> 5289039 ../Zelo_Pink resources/robes zelo-pink "Zelo Pink" "Purplemist4, re-edited by TofuRabbit"
cargo run -p robe_manager --example render_icons -- <unpacked robes dir> <out dir>   # preview the rendered icons
```
