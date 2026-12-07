# Custom robes (`robe_manager`)

## Managed files
28 player texture slots (see `crates/robe_manager/src/slots.rs`), each present three times in the game folder:

| File | Content |
|---|---|
| `Data/Wads/{Cloth_45151,ClothGlow_54149,ClothMask_35391,Ninja_13775}.Phyre.D3D11x64.gz` | gzip of a v7 tar; member `x64/Data/Textures/Bin/<file>.D3D11x64` = Phyre header + raw pixels |
| `Data/Textures/Bin/<file>.D3D11x64` | byte-identical to the wad member (verified for all 28 in build 5289039) |
| `Data/Textures/Bin/<file>` (`.dds`) | 128-byte DDS header + pixels of the **same shape** |

**Finding (M3):** in vanilla, the loose `.dds` pixels are *not* the same as the wad pixels
(25–50 % of bytes differ for every slot). They look like source art next to the cooked textures. So the backup
stores the loose `.dds` files as they are and does not try to derive them. In Galaxy, all three copies agree.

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
   Otherwise the user is told to run Steam's *Verify integrity of game files*.
   **Unknown build:** refused unless the caller passes `TrustPolicy::AllowUnknownBuild` (the UI asks the user first).
3. Refused if `robe_state.json` shows a Zelauncher robe still installed.
4. Writes to `.incoming-*`, re-loads and verifies that copy, then renames it into place. An existing backup is never
   overwritten.

To regenerate known hashes for a new build, run this read-only command:
`cargo run -p robe_manager --example known_vanilla -- <Journey dir> <build> > crates/robe_manager/known_vanilla/<build>.json`
(then add the build to `known_vanilla()`).

## Robe packages
```
<robes>/<id>/robe.json            {format: 1, id, name, author?, description?, preview?, textures{slot: {sha256}}}
<robes>/<id>/textures/<slot>.dds  vanilla DDS header + new pixels
<robes>/<id>/preview.(png|jpg|webp)
```
- `id`: `[a-z0-9-]{1,48}`. It must equal the folder name and is derived from the display name (`slugify`, made unique).
- Texture paths come from the slot table, never from JSON. Unknown slot ids and hash mismatches mark the package as
  broken; the UI lists it as an error.
- The preview is checked by magic bytes (PNG, JPEG, WebP; ≤ 8 MB). SVG is refused.
- Bundled robes live in the app's resource folder and cannot be deleted. User robes are in `<data dir>/robes`.
  The store refuses folder setups where the two overlap each other or the backup.

### Import
- **DDS files** (wizard): one `.dds` per chosen slot. Each must match the vanilla shape exactly: width, height,
  depth, mips, cube flags, FourCC/DX10 format, bit count and masks, data size. The header is normalised to vanilla.
- **Mod folder** (Galaxy layout: `Wads/` + `Textures-bin/`, or `Data/Wads` + `Data/Textures/Bin`):
  - Wads must have exactly the same members and sizes as vanilla.
  - Only changed player-robe members are taken. Changes to other members are ignored with a warning.
  - A modified Phyre header is refused.
  - Loose `.dds` files fill slots that the wads don't change. If a loose file and a wad disagree, the wad version is
    used and a warning is shown.

## Apply / restore (`apply`)
1. The game build (from `appmanifest`) must equal the backup build. Otherwise the user must take a new backup.
2. Fast path: if `robe_state.json` has the same selection and every file still has the hash we wrote, nothing is
   done.
3. If files were changed by something else (not vanilla, not our last write), the apply fails with
   `GameFilesChanged` unless forced. A forced *Original* restore repairs the files.
4. The engine builds all 60 target files in memory:
   - wads with overrides are re-tarred in place (same order, same headers) and gzipped with the original FNAME and mtime;
   - other wads are copied verbatim from the backup;
   - for *Original*, every target is checked against the manifest before anything is written.
5. Each file is written atomically only if its hash differs, then read back and verified. The state file is written last.

**Galaxy parity (real data):** the tars rebuilt from the Galaxy import are byte-identical to Galaxy's own wads after
decompression. The gzip bytes differ only because of compression settings. Run:
`cargo test -p robe_manager --test real_data -- --ignored` (read-only; uses a temp dir).

## Bundled Galaxy
`cargo run -p robe_manager --example build_galaxy -- <Journey dir> 5289039 ../Galaxy <out dir> galaxy Galaxy [author]`
produces a 43 MB package (16 textures, including `NinjaMask`, which only the wad changes). It is **not committed**
until Galaxy's licence and author are confirmed.
