//! Robe icons: a 256×256 PNG rendered from a robe's textures, and validation of the pictures users
//! choose instead.
//!
//! The rendered icon is a hooded robe silhouette (like the original Zelauncher's robe icons) dressed
//! in the left half of the robe atlas: plain cloth at the top and the hem pattern (triangles and
//! bands, atlas x ≈ 360–512) at the bottom, running across the robe as in the game. Robes that do
//! not replace an atlas get the silhouette in the average colour of their first texture.
//! The output is a pure function of the texture bytes, so it can be tested and cached.

use std::io::Write;

use crate::Error;
use crate::dds::DdsInfo;
use crate::robe::{MAX_INPUT_FILE, Robe};
use crate::slots::slot;
use crate::vanilla::VanillaData;

/// Icon edge in pixels.
pub const ICON_SIZE: u32 = 256;
/// Largest accepted custom icon file.
pub const MAX_ICON_BYTES: usize = 2 * 1024 * 1024;
/// Smallest / largest accepted custom icon edge.
pub const ICON_MIN_EDGE: u32 = 64;
/// See [`ICON_MIN_EDGE`].
pub const ICON_MAX_EDGE: u32 = 1024;

/// A decoded RGBA image (top mip only).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    /// Width.
    pub width: u32,
    /// Height.
    pub height: u32,
    /// `width * height * 4` bytes, RGBA.
    pub rgba: Vec<u8>,
}

impl Image {
    fn px(&self, x: u32, y: u32) -> [u8; 4] {
        let i = ((y.min(self.height - 1) * self.width + x.min(self.width - 1)) * 4) as usize;
        self.rgba[i..i + 4].try_into().expect("4 bytes")
    }
}

fn mask_channel(v: u32, mask: u32) -> u8 {
    if mask == 0 {
        return 255;
    }
    let shift = mask.trailing_zeros();
    let max = mask >> shift;
    (((v & mask) >> shift) * 255 / max) as u8
}

fn rgb565(c: u16) -> [u32; 3] {
    let r = u32::from(c >> 11) & 31;
    let g = u32::from(c >> 5) & 63;
    let b = u32::from(c) & 31;
    [
        (r * 527 + 23) >> 6,
        (g * 259 + 33) >> 6,
        (b * 527 + 23) >> 6,
    ]
}

/// Decode the top mip of a DDS file: uncompressed 32-bit (any channel masks) or DXT1.
/// Other formats return `None`.
pub fn decode_dds(bytes: &[u8]) -> Option<Image> {
    let info = DdsInfo::parse(bytes).ok()?;
    let (w, h) = (info.width, info.height);
    let data = &bytes[info.header_len..];
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    if info.fourcc == [0; 4] && info.bit_count == 32 {
        let n = (w * h) as usize;
        if data.len() < n * 4 {
            return None;
        }
        for (i, px) in data[..n * 4].as_chunks::<4>().0.iter().enumerate() {
            let v = u32::from_le_bytes(*px);
            for c in 0..4 {
                rgba[i * 4 + c] = mask_channel(v, info.masks[c]);
            }
        }
    } else if &info.fourcc == b"DXT1" {
        let (bw, bh) = (w.div_ceil(4), h.div_ceil(4));
        if data.len() < (bw * bh * 8) as usize {
            return None;
        }
        for by in 0..bh {
            for bx in 0..bw {
                let b = &data[((by * bw + bx) * 8) as usize..][..8];
                let c0 = u16::from_le_bytes([b[0], b[1]]);
                let c1 = u16::from_le_bytes([b[2], b[3]]);
                let (p0, p1) = (rgb565(c0), rgb565(c1));
                let mix = |a: u32, b: u32, wa: u32, wb: u32| (a * wa + b * wb) / (wa + wb);
                let mut pal = [[0u32; 4]; 4];
                pal[0] = [p0[0], p0[1], p0[2], 255];
                pal[1] = [p1[0], p1[1], p1[2], 255];
                if c0 > c1 {
                    pal[2] = [0, 1, 2].map(|k| mix(p0[k], p1[k], 2, 1)).into_rgba();
                    pal[3] = [0, 1, 2].map(|k| mix(p0[k], p1[k], 1, 2)).into_rgba();
                } else {
                    pal[2] = [0, 1, 2].map(|k| mix(p0[k], p1[k], 1, 1)).into_rgba();
                    pal[3] = [0, 0, 0, 0];
                }
                let bits = u32::from_le_bytes([b[4], b[5], b[6], b[7]]);
                for py in 0..4 {
                    for px in 0..4 {
                        let (x, y) = (bx * 4 + px, by * 4 + py);
                        if x >= w || y >= h {
                            continue;
                        }
                        let c = pal[((bits >> (2 * (py * 4 + px))) & 3) as usize];
                        let i = ((y * w + x) * 4) as usize;
                        for k in 0..4 {
                            rgba[i + k] = c[k] as u8;
                        }
                    }
                }
            }
        }
    } else {
        return None;
    }
    Some(Image {
        width: w,
        height: h,
        rgba,
    })
}

trait IntoRgba {
    fn into_rgba(self) -> [u32; 4];
}
impl IntoRgba for [u32; 3] {
    fn into_rgba(self) -> [u32; 4] {
        [self[0], self[1], self[2], 255]
    }
}

/// Robe silhouette: half-width (in figure heights) at height `v` ∈ [0, 1], top to bottom.
fn half_width(v: f32) -> f32 {
    const PTS: [(f32, f32); 10] = [
        (0.0, 0.0),
        (0.05, 0.04),
        (0.12, 0.09),
        (0.19, 0.112),
        (0.27, 0.11),
        (0.33, 0.15),
        (0.45, 0.195),
        (0.7, 0.29),
        (0.9, 0.37),
        (1.0, 0.41),
    ];
    for pair in PTS.windows(2) {
        let ((v0, w0), (v1, w1)) = (pair[0], pair[1]);
        if v <= v1 {
            return w0 + (w1 - w0) * (v - v0) / (v1 - v0);
        }
    }
    0.0
}

/// The red character's face in the `Ninja` texture (2048×1024 in vanilla), in fractions of the
/// texture: centre x, and the y at the top and bottom of the icon's face. The texture holds the face
/// upside down (eyes below the mouth), so the top of the icon's face reads further down the texture.
const FACE_X: f32 = 509.0 / 2048.0;
const FACE_HALF_W: f32 = 125.0 / 2048.0;
const FACE_TOP_Y: f32 = 870.0 / 1024.0;
const FACE_BOTTOM_Y: f32 = 680.0 / 1024.0;
/// Base colour of the original red robe, for red icons when its atlas is not available.
pub const RED_CLOTH: [u8; 3] = [106, 43, 26];
/// Base colour of the original white robe.
pub const WHITE_CLOTH: [u8; 3] = [233, 218, 189];

/// Face ellipse of the icon, in figure units.
const FACE_V: (f32, f32) = (0.13, 0.24);

/// Colour of the figure at a point (u: horizontal, v: vertical, in figure heights), or `None`
/// outside it, as straight RGBA. `cloth(along, across)` samples the robe at `along` ∈ [0, 1]
/// (top → hem) and `across` ∈ [0, 1]; its alpha is kept, so see-through parts of a texture stay
/// see-through. With `face`, the face is taken from a `Ninja` texture instead of drawn.
fn figure(
    u: f32,
    v: f32,
    cloth: &dyn Fn(f32, f32) -> [f32; 4],
    face: Option<&Image>,
) -> Option<[f32; 4]> {
    // Bottom edge: a gentle curve, lower in the middle like a swaying robe.
    let w = half_width(v.clamp(0.0, 1.0));
    if !(0.0..=1.0).contains(&v) || u.abs() > w || w <= 0.0 {
        return None;
    }
    let across = (u / w).clamp(-1.0, 1.0);
    if v > 0.965 + 0.035 * (1.0 - across * across) {
        return None;
    }
    // Face: a dark opening under the hood, with two light eyes (or the robe's own face texture).
    let face_c = (FACE_V.0 + FACE_V.1) / 2.0;
    let face_r = (FACE_V.1 - FACE_V.0) / 2.0;
    let in_face = ((u / 0.068).powi(2) + ((v - face_c) / face_r).powi(2)) <= 1.0;
    if in_face {
        if let Some(f) = face {
            let tx = FACE_X + FACE_HALF_W * (u / 0.068);
            let ty = FACE_TOP_Y + (FACE_BOTTOM_Y - FACE_TOP_Y) * (v - FACE_V.0) / (2.0 * face_r);
            let p = f.px((tx * f.width as f32) as u32, (ty * f.height as f32) as u32);
            return Some([
                f32::from(p[0]) / 255.0,
                f32::from(p[1]) / 255.0,
                f32::from(p[2]) / 255.0,
                1.0,
            ]);
        }
        let eye = |cu: f32| ((u - cu) / 0.019).powi(2) + ((v - 0.19) / 0.009).powi(2) <= 1.0;
        return Some(if eye(-0.03) || eye(0.03) {
            [0.96, 0.93, 0.86, 1.0]
        } else {
            [0.09, 0.07, 0.06, 1.0]
        });
    }
    let c = cloth(v, across * 0.5 + 0.5);
    // Rounded shading: darker towards the sides.
    let shade = 1.0 - 0.28 * across.abs().powi(3);
    Some([c[0] * shade, c[1] * shade, c[2] * shade, c[3]])
}

fn lin(c: u8) -> f32 {
    f32::from(c) / 255.0
}

/// Robe colour at `along` ∈ [0, 1] (top → hem) and `across` ∈ [0, 1] of a robe atlas (1024×256
/// layout), or `flat` without one. Left half of the atlas: plain cloth for the upper 72 %, the hem
/// pattern below.
fn cloth_at(atlas: Option<&Image>, flat: [u8; 3], along: f32, across: f32) -> [f32; 4] {
    let Some(a) = atlas else {
        return [lin(flat[0]), lin(flat[1]), lin(flat[2]), 1.0];
    };
    let x = if along < 0.72 {
        0.04 + (0.347 - 0.04) * along / 0.72
    } else {
        0.347 + (0.496 - 0.347) * (along - 0.72) / 0.28
    };
    let p = a.px(
        (x * a.width as f32) as u32,
        (across * (a.height - 1) as f32) as u32,
    );
    [lin(p[0]), lin(p[1]), lin(p[2]), lin(p[3])]
}

/// Render the icon from a robe atlas (1024×256 layout), or a flat colour when `atlas` is `None`.
/// `face` is a `Ninja` texture whose red face replaces the drawn one.
pub fn render(atlas: Option<&Image>, flat: [u8; 3], face: Option<&Image>) -> Vec<u8> {
    encode_png(ICON_SIZE, ICON_SIZE, &render_rgba(atlas, flat, face))
}

fn render_rgba(atlas: Option<&Image>, flat: [u8; 3], face: Option<&Image>) -> Vec<u8> {
    let n = ICON_SIZE as usize;
    let cloth = |along: f32, across: f32| cloth_at(atlas, flat, along, across);
    const SS: usize = 4; // 4×4 supersampling for smooth edges.
    let margin = 0.1 * n as f32;
    let fig_h = n as f32 - 2.0 * margin;
    let mut rgba = vec![0u8; n * n * 4];
    for y in 0..n {
        for x in 0..n {
            let mut acc = [0f32; 4];
            for sy in 0..SS {
                for sx in 0..SS {
                    let fx = x as f32 + (sx as f32 + 0.5) / SS as f32;
                    let fy = y as f32 + (sy as f32 + 0.5) / SS as f32;
                    let u = (fx - n as f32 / 2.0) / fig_h;
                    let v = (fy - margin) / fig_h;
                    // Premultiplied, so the colour of see-through texels never shows.
                    if let Some(c) = figure(u, v, &cloth, face) {
                        for k in 0..3 {
                            acc[k] += c[k] * c[3];
                        }
                        acc[3] += c[3];
                    }
                }
            }
            if acc[3] > 0.0 {
                let i = (y * n + x) * 4;
                for k in 0..3 {
                    rgba[i + k] = (acc[k] / acc[3] * 255.0).round().clamp(0.0, 255.0) as u8;
                }
                rgba[i + 3] = (acc[3] / (SS * SS) as f32 * 255.0).round() as u8;
            }
        }
    }
    rgba
}

/// The robe atlas of each robe value (save `robe` 0–6: red tiers 1–4, white tiers 2–4).
pub const ROBE_ATLASES: [&str; 7] = [
    "ClothPlayerAtlasRed0",
    "ClothPlayerAtlasRed1",
    "ClothPlayerAtlasRed2",
    "ClothPlayerAtlasRed3",
    "ClothPlayerAtlasWhite1",
    "ClothPlayerAtlasWhite2",
    "ClothPlayerAtlasWhite3",
];

/// Original textures that icons fall back on (from the vanilla backup or the verified game).
#[derive(Debug, Clone, Default)]
pub struct VanillaLook {
    /// Atlas per robe value ([`ROBE_ATLASES`]).
    pub atlases: [Option<Image>; 7],
    /// `Ninja` (the red character's face).
    pub red_face: Option<Image>,
    /// `NinjaWhite` (the white character's face).
    pub white_face: Option<Image>,
    /// `ClothPlayerScarf` (the scarf's colours).
    pub scarf: Option<Image>,
    /// `ClothPlayerScarfMask` (its glyphs).
    pub scarf_mask: Option<Image>,
}

impl VanillaLook {
    /// The slots to read, in the order [`VanillaLook::from_dds`] takes them: the seven atlases,
    /// `Ninja` and `NinjaWhite`, then the scarf and its mask.
    pub const SLOTS: [&'static str; 11] = [
        "ClothPlayerAtlasRed0",
        "ClothPlayerAtlasRed1",
        "ClothPlayerAtlasRed2",
        "ClothPlayerAtlasRed3",
        "ClothPlayerAtlasWhite1",
        "ClothPlayerAtlasWhite2",
        "ClothPlayerAtlasWhite3",
        "Ninja",
        "NinjaWhite",
        "ClothPlayerScarf",
        "ClothPlayerScarfMask",
    ];

    /// Decode from DDS files in [`VanillaLook::SLOTS`] order (any may be missing or unreadable).
    pub fn from_dds(dds: [Option<&[u8]>; 11]) -> VanillaLook {
        let img = dds.map(|d| d.and_then(decode_dds));
        let [a0, a1, a2, a3, a4, a5, a6, rf, wf, sc, sm] = img;
        VanillaLook {
            atlases: [a0, a1, a2, a3, a4, a5, a6],
            red_face: rf,
            white_face: wf,
            scarf: sc,
            scarf_mask: sm,
        }
    }
}

/// Render a robe package's icon (see the module docs) as a white tier-2 robe, without vanilla
/// textures. Unreadable textures fall back to a neutral colour, so a listing never fails.
pub fn render_robe_icon(robe: &Robe) -> Vec<u8> {
    render_robe_icon_for(robe, 4, &VanillaLook::default())
}

/// The icon a robe shows for a robe value (0–6: red tiers 1–4, white tiers 2–4): the robe's own
/// atlas for that tier, else the original one from `base`, else another of the robe's atlases of the
/// same colour, else (robes that change no atlas of that colour) one of the other colour or a plain
/// colour; wearing the robe's own face for that colour (`Ninja` / `NinjaWhite`) or the original one.
pub fn render_robe_icon_for(robe: &Robe, robe_value: u8, base: &VanillaLook) -> Vec<u8> {
    let read = |id: &str| -> Option<Image> {
        if !robe.manifest.textures.contains_key(id) {
            return None;
        }
        let s = slot(id)?;
        let bytes = safe_fs::read_capped(&robe.texture_path(s), MAX_INPUT_FILE).ok()?;
        decode_dds(&bytes)
    };
    let ids: Vec<&str> = robe.manifest.textures.keys().map(String::as_str).collect();
    render_textures(&read, &ids, robe_value, base)
}

/// The rendering behind [`render_robe_icon_for`]: `read` gives the robe's decoded texture for a
/// slot id (if it replaces it), `replaced` lists those slot ids.
fn render_textures(
    read: &dyn Fn(&str) -> Option<Image>,
    replaced: &[&str],
    robe_value: u8,
    base: &VanillaLook,
) -> Vec<u8> {
    let v = usize::from(robe_value.min(6));
    let white = v >= 4;
    let (same, other) = if white {
        (&ROBE_ATLASES[4..], &ROBE_ATLASES[..4])
    } else {
        (&ROBE_ATLASES[..4], &ROBE_ATLASES[4..])
    };
    let (face_id, base_face, plain) = if white {
        ("NinjaWhite", &base.white_face, WHITE_CLOTH)
    } else {
        ("Ninja", &base.red_face, RED_CLOTH)
    };
    let face = read(face_id);
    let face = face.as_ref().or(base_face.as_ref());
    if let Some(img) = read(ROBE_ATLASES[v]) {
        return render(Some(&img), plain, face);
    }
    if let Some(a) = &base.atlases[v] {
        return render(Some(a), plain, face);
    }
    if let Some(img) = same.iter().chain(other).find_map(|id| read(id)) {
        return render(Some(&img), plain, face);
    }
    let flat = if face.is_some() {
        plain
    } else {
        replaced
            .iter()
            .find_map(|id| read(id))
            .map_or(plain, |img| average(&img))
    };
    render(None, flat, face)
}

/// The original look from a loaded vanilla backup (the pixels the game uses).
pub fn vanilla_look(vanilla: &VanillaData) -> VanillaLook {
    let dds = VanillaLook::SLOTS.map(|id| {
        let s = slot(id).expect("known slot");
        [vanilla.dds_header(s), vanilla.pixels(s)].concat()
    });
    VanillaLook::from_dds(std::array::from_fn(|i| Some(dds[i].as_slice())))
}

/// The icon of pixels about to be imported (vanilla headers added), exactly as the grid will show
/// the robe for `robe_value` once it is added.
pub fn render_pixels_icon(
    vanilla: &VanillaData,
    pixels: &crate::robe::Pixels,
    robe_value: u8,
) -> Vec<u8> {
    let read = |id: &str| -> Option<Image> {
        let s = slot(id)?;
        decode_dds(&[vanilla.dds_header(s), pixels.get(s.id)?.as_slice()].concat())
    };
    let ids: Vec<&str> = pixels.keys().copied().collect();
    render_textures(&read, &ids, robe_value, &vanilla_look(vanilla))
}

/// Size of a robe banner: Arckoor's robe pictures are the left half of the robe atlas turned on
/// its side (atlas x → banner y, atlas y → banner x), so the cloth hangs with the hem at the bottom.
pub const BANNER_SIZE: (u32, u32) = (256, 512);

/// The banner of a robe atlas (see [`BANNER_SIZE`]), as PNG.
pub fn render_banner(atlas: &Image) -> Vec<u8> {
    encode_png(BANNER_SIZE.0, BANNER_SIZE.1, &banner_rgba(atlas))
}

fn banner_rgba(atlas: &Image) -> Vec<u8> {
    let (w, h) = BANNER_SIZE;
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            // Nearest texel, so a 1024×256 atlas maps 1:1.
            let ax = (u64::from(y) * u64::from(atlas.width) / u64::from(2 * h)) as u32;
            let ay = (u64::from(x) * u64::from(atlas.height) / u64::from(w)) as u32;
            rgba.extend_from_slice(&atlas.px(ax, ay));
        }
    }
    fill_hidden_colours(w as usize, h as usize, &mut rgba);
    rgba
}

/// Give fully transparent pixels the colour of their nearest visible neighbour (alpha stays 0).
/// The banner is drawn with texture filtering and mipmaps, which mix neighbouring texels: the
/// colour a texture keeps under its transparent parts would otherwise show as a fringe.
fn fill_hidden_colours(w: usize, h: usize, rgba: &mut [u8]) {
    let mut queue: std::collections::VecDeque<usize> =
        (0..w * h).filter(|&i| rgba[i * 4 + 3] > 0).collect();
    let mut done: Vec<bool> = (0..w * h).map(|i| rgba[i * 4 + 3] > 0).collect();
    while let Some(i) = queue.pop_front() {
        let (x, y) = (i % w, i / w);
        let near = [
            (x > 0).then(|| i - 1),
            (x + 1 < w).then(|| i + 1),
            (y > 0).then(|| i - w),
            (y + 1 < h).then(|| i + w),
        ];
        for j in near.into_iter().flatten() {
            if !done[j] {
                done[j] = true;
                rgba.copy_within(i * 4..i * 4 + 3, j * 4);
                queue.push_back(j);
            }
        }
    }
}

/// The banner a robe shows for a robe value (0–6), if it replaces that tier's atlas (otherwise the
/// game keeps its own robe for that tier, and so does the banner).
pub fn render_robe_banner_for(robe: &Robe, robe_value: u8) -> Option<Vec<u8>> {
    let id = ROBE_ATLASES[usize::from(robe_value.min(6))];
    if !robe.manifest.textures.contains_key(id) {
        return None;
    }
    let bytes = safe_fs::read_capped(&robe.texture_path(slot(id)?), MAX_INPUT_FILE).ok()?;
    Some(render_banner(&decode_dds(&bytes)?))
}

/// Size of a scarf preview: one colour strip of `ClothPlayerScarf` laid on its side, like Arckoor's
/// scarf pictures (the scarf's root on the left).
pub const SCARF_SIZE: (u32, u32) = (2048, 96);

/// A scarf preview, as PNG: the strip of `scarf` for the robe colour (red: x 32–128, white: x 416–512
/// of 512), with the glyphs of `mask` (its green channel, same coordinates as the red strip):
/// the glyph windows in the strip's border colour and the strokes in its body colour. An
/// approximation of the look in game, close to Arckoor's pictures for the original textures.
pub fn render_scarf(scarf: &Image, mask: Option<&Image>, white: bool) -> Vec<u8> {
    encode_png(SCARF_SIZE.0, SCARF_SIZE.1, &scarf_rgba(scarf, mask, white))
}

fn scarf_rgba(scarf: &Image, mask: Option<&Image>, white: bool) -> Vec<u8> {
    let (len, across) = SCARF_SIZE;
    let sx = |x: u32| x * scarf.width / 512;
    let x0 = if white { 416 } else { 32 };
    let mut rgba = Vec::with_capacity((len * across * 4) as usize);
    for i in 0..across {
        for l in 0..len {
            let ty = (len - 1 - l) * scarf.height / len;
            let mut p = scarf.px(sx(x0 + i), ty);
            if p[3] > 0
                && let Some(m) = mask
            {
                let g = m.px((32 + i) * m.width / 256, ty * m.height / scarf.height)[1];
                let from = if g < 64 && (20..76).contains(&i) {
                    Some(sx(x0 + 6))
                } else if g > 192 {
                    Some(sx(x0 + 48))
                } else {
                    None
                };
                if let Some(x) = from {
                    let c = scarf.px(x, ty);
                    p = [c[0], c[1], c[2], p[3]];
                }
            }
            rgba.extend_from_slice(&p);
        }
    }
    fill_hidden_colours(len as usize, across as usize, &mut rgba);
    rgba
}

/// The scarf preview of a robe for a colour, if it replaces the scarf or its glyph mask (the other
/// one comes from `base`).
pub fn render_robe_scarf_for(robe: &Robe, white: bool, base: &VanillaLook) -> Option<Vec<u8>> {
    let read = |id: &str| -> Option<Image> {
        if !robe.manifest.textures.contains_key(id) {
            return None;
        }
        let bytes = safe_fs::read_capped(&robe.texture_path(slot(id)?), MAX_INPUT_FILE).ok()?;
        decode_dds(&bytes)
    };
    let scarf = read("ClothPlayerScarf");
    let mask = read("ClothPlayerScarfMask");
    if scarf.is_none() && mask.is_none() {
        return None;
    }
    let scarf = scarf.as_ref().or(base.scarf.as_ref())?;
    let mask = mask.as_ref().or(base.scarf_mask.as_ref());
    Some(render_scarf(scarf, mask, white))
}

/// A short hash (16 hex digits) of some strings, for naming cached pictures.
pub fn content_hash(parts: &[&str]) -> String {
    let mut s = String::new();
    for p in parts {
        s.push_str(p);
        s.push('\n');
    }
    safe_fs::sha256_hex(s.as_bytes())[..16].to_owned()
}

/// Average colour of an image (alpha ignored).
pub fn average(img: &Image) -> [u8; 3] {
    let mut s = [0u64; 3];
    for p in img.rgba.as_chunks::<4>().0 {
        for k in 0..3 {
            s[k] += u64::from(p[k]);
        }
    }
    let n = (img.rgba.len() / 4).max(1) as u64;
    s.map(|v| (v / n) as u8)
}

/// Minimal PNG encoder (8-bit RGBA, no filtering, zlib via flate2).
pub fn encode_png(w: u32, h: u32, rgba: &[u8]) -> Vec<u8> {
    fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
        out.extend((data.len() as u32).to_be_bytes());
        let mut crc = flate2::Crc::new();
        crc.update(kind);
        crc.update(data);
        out.extend(kind);
        out.extend(data);
        out.extend(crc.sum().to_be_bytes());
    }
    let mut raw = Vec::with_capacity(rgba.len() + h as usize);
    for row in rgba.chunks_exact(w as usize * 4) {
        raw.push(0);
        raw.extend_from_slice(row);
    }
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
    z.write_all(&raw).expect("in memory");
    let idat = z.finish().expect("in memory");
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend(w.to_be_bytes());
    ihdr.extend(h.to_be_bytes());
    ihdr.extend([8, 6, 0, 0, 0]);
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &idat);
    chunk(&mut out, b"IEND", &[]);
    out
}

/// Image formats accepted for custom icons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconKind {
    /// PNG.
    Png,
    /// JPEG.
    Jpeg,
    /// WebP.
    Webp,
}

impl IconKind {
    /// File extension.
    pub fn ext(self) -> &'static str {
        match self {
            IconKind::Png => "png",
            IconKind::Jpeg => "jpg",
            IconKind::Webp => "webp",
        }
    }

    /// MIME type.
    pub fn mime(self) -> &'static str {
        match self {
            IconKind::Png => "image/png",
            IconKind::Jpeg => "image/jpeg",
            IconKind::Webp => "image/webp",
        }
    }

    /// From a file extension.
    pub fn from_ext(ext: &str) -> Option<IconKind> {
        match ext {
            "png" => Some(IconKind::Png),
            "jpg" => Some(IconKind::Jpeg),
            "webp" => Some(IconKind::Webp),
            _ => None,
        }
    }
}

fn be16(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from(u16::from_be_bytes(
        b.get(at..at + 2)?.try_into().ok()?,
    )))
}

fn jpeg_size(b: &[u8]) -> Option<(u32, u32)> {
    let mut i = 2;
    while i + 4 <= b.len() {
        if b[i] != 0xFF {
            return None;
        }
        let m = b[i + 1];
        if m == 0xFF {
            i += 1;
            continue;
        }
        if matches!(m, 0xD8 | 0x01 | 0xD0..=0xD7) {
            i += 2;
            continue;
        }
        let len = be16(b, i + 2)? as usize;
        let sof = matches!(m, 0xC0..=0xCF) && !matches!(m, 0xC4 | 0xC8 | 0xCC);
        if sof {
            return Some((be16(b, i + 7)?, be16(b, i + 5)?));
        }
        i += 2 + len;
    }
    None
}

fn webp_size(b: &[u8]) -> Option<(u32, u32)> {
    let kind = b.get(12..16)?;
    let d = b.get(20..)?;
    let le24 = |at: usize| -> Option<u32> {
        let s = d.get(at..at + 3)?;
        Some(u32::from(s[0]) | u32::from(s[1]) << 8 | u32::from(s[2]) << 16)
    };
    match kind {
        b"VP8X" => Some((le24(4)? + 1, le24(7)? + 1)),
        b"VP8 " => {
            if d.get(3..6)? != [0x9D, 0x01, 0x2A] {
                return None;
            }
            let w = u32::from(u16::from_le_bytes(d.get(6..8)?.try_into().ok()?)) & 0x3FFF;
            let h = u32::from(u16::from_le_bytes(d.get(8..10)?.try_into().ok()?)) & 0x3FFF;
            Some((w, h))
        }
        b"VP8L" => {
            if *d.first()? != 0x2F {
                return None;
            }
            let v = u32::from_le_bytes(d.get(1..5)?.try_into().ok()?);
            Some(((v & 0x3FFF) + 1, ((v >> 14) & 0x3FFF) + 1))
        }
        _ => None,
    }
}

/// Format and pixel size of a PNG, JPEG or WebP picture, recognised by its magic bytes (never SVG).
/// Only the header is read; the error is a sentence for the user.
pub fn picture_info(bytes: &[u8]) -> Result<(IconKind, u32, u32), String> {
    let (kind, size) = if bytes.starts_with(b"\x89PNG\r\n\x1a\n")
        && bytes.get(12..16) == Some(b"IHDR")
    {
        let be32 = |at: usize| Some(u32::from_be_bytes(bytes.get(at..at + 4)?.try_into().ok()?));
        (IconKind::Png, be32(16).zip(be32(20)))
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        (IconKind::Jpeg, jpeg_size(bytes))
    } else if bytes.len() > 16 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        (IconKind::Webp, webp_size(bytes))
    } else {
        return Err("the picture must be a PNG, JPEG or WebP image".into());
    };
    match size {
        Some((w, h)) if w > 0 && h > 0 => Ok((kind, w, h)),
        _ => Err("the picture could not be read (damaged or unsupported file)".into()),
    }
}

/// Check a custom icon: PNG, JPEG or WebP by magic bytes (never SVG), at most 2 MB, square
/// (±2 %), 64–1024 px. Returns the format and size.
pub fn validate_icon(bytes: &[u8]) -> Result<(IconKind, u32, u32), Error> {
    let bad = |m: String| Err(Error::InvalidRobe(m));
    if bytes.len() > MAX_ICON_BYTES {
        return bad(format!(
            "the picture is {:.1} MB; at most 2 MB is accepted",
            bytes.len() as f64 / 1_048_576.0
        ));
    }
    let (kind, w, h) = picture_info(bytes).map_err(Error::InvalidRobe)?;
    if w.max(h) > ICON_MAX_EDGE || w.min(h) < ICON_MIN_EDGE {
        return bad(format!(
            "the picture is {w}×{h} px; use {ICON_MIN_EDGE} to {ICON_MAX_EDGE} px (256×256 recommended)"
        ));
    }
    if w.abs_diff(h) * 50 > w.max(h) {
        return bad(format!(
            "the picture is {w}×{h} px; it must be square (crop it to the same width and height)"
        ));
    }
    Ok((kind, w, h))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dds::tests::make_dds;

    #[test]
    fn decodes_uncompressed_and_dxt1() {
        // make_dds: ARGB masks, filled with one byte value.
        let img = decode_dds(&make_dds(8, 4, 1, 0x80)).unwrap();
        assert_eq!((img.width, img.height), (8, 4));
        assert_eq!(&img.rgba[..4], &[0x80, 0x80, 0x80, 0x80]);

        let mut d = make_dds(8, 4, 1, 0);
        d[84..88].copy_from_slice(b"DXT1");
        d[88..108].fill(0);
        d.truncate(128);
        // Two blocks: c0 = pure red (0xF800), c1 = pure blue (0x001F), all texels index 0 / 1.
        d.extend([0x00, 0xF8, 0x1F, 0x00, 0, 0, 0, 0]);
        d.extend([0x00, 0xF8, 0x1F, 0x00, 0x55, 0x55, 0x55, 0x55]);
        let img = decode_dds(&d).unwrap();
        assert_eq!(&img.rgba[..4], &[255, 0, 0, 255]);
        assert_eq!(&img.rgba[4 * 4..4 * 4 + 4], &[0, 0, 255, 255]);
    }

    #[test]
    fn png_is_valid_and_render_is_deterministic() {
        let png = render(None, [200, 40, 40], None);
        assert_eq!(validate_icon(&png).unwrap(), (IconKind::Png, 256, 256));
        assert_eq!(png, render(None, [200, 40, 40], None));
        assert_ne!(png, render(None, [40, 40, 200], None));
        // Round-trip through a decoder-free check: IHDR says RGBA 8-bit.
        assert_eq!(&png[24..26], &[8, 6]);
    }

    fn solid(width: u32, height: u32, px: impl Fn(u32, u32) -> [u8; 4]) -> Image {
        let mut rgba = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for x in 0..width {
                rgba.extend_from_slice(&px(x, y));
            }
        }
        Image {
            width,
            height,
            rgba,
        }
    }

    #[test]
    fn see_through_cloth_stays_see_through_in_icons() {
        // Fully transparent magenta atlas: the figure's cloth is invisible, never magenta.
        let clear = solid(1024, 256, |_, _| [255, 0, 255, 0]);
        let icon = render_rgba(Some(&clear), RED_CLOTH, None);
        let px: Vec<&[u8]> = icon.chunks(4).collect();
        assert!(px.iter().all(|p| p[3] == 0 || p[..3] != [255, 0, 255]));
        // Only the drawn face (not cloth) is left visible.
        let visible = px.iter().filter(|p| p[3] > 0).count();
        let opaque = solid(1024, 256, |_, _| [10, 20, 30, 255]);
        let full = render_rgba(Some(&opaque), RED_CLOTH, None);
        assert!(visible * 10 < full.chunks(4).filter(|p| p[3] > 0).count());
    }

    #[test]
    fn hidden_colours_take_their_visible_neighbours() {
        // 3×1: visible red, hidden magenta, hidden magenta.
        let mut rgba = vec![200, 0, 0, 255, 255, 0, 255, 0, 255, 0, 255, 0];
        fill_hidden_colours(3, 1, &mut rgba);
        assert_eq!(rgba, vec![200, 0, 0, 255, 200, 0, 0, 0, 200, 0, 0, 0]);
        // Nothing visible: left alone.
        let mut none = vec![1, 2, 3, 0];
        fill_hidden_colours(1, 1, &mut none);
        assert_eq!(none, vec![1, 2, 3, 0]);
    }

    #[test]
    fn scarf_takes_the_strip_of_its_colour_and_the_mask_glyphs() {
        // Strips: red x 32–128 (border 36..42 orange, body brown), white x 416–512 (cream).
        let scarf = solid(512, 2048, |x, _| match x {
            32..=42 => [200, 100, 10, 255],
            43..=127 => [100, 40, 20, 255],
            416..=511 => [230, 220, 190, 255],
            _ => [0, 0, 0, 0],
        });
        // Glyph window (G = 0) across x 60..70 of the red strip in the mask, rows 100..110.
        let mask = solid(256, 2048, |x, y| {
            let g = if (60..70).contains(&x) && (100..110).contains(&y) {
                0
            } else {
                128
            };
            [0, g, 255, 255]
        });
        let (len, across) = SCARF_SIZE;
        let at = |rgba: &[u8], l: u32, i: u32| {
            let k = ((i * len + l) * 4) as usize;
            [rgba[k], rgba[k + 1], rgba[k + 2], rgba[k + 3]]
        };
        let red = scarf_rgba(&scarf, Some(&mask), false);
        // Laid on its side, root on the left: texture row y is at l = len - 1 - y.
        assert_eq!(at(&red, len - 1 - 500, 50), [100, 40, 20, 255]);
        assert_eq!(
            at(&red, len - 1 - 105, 32),
            [200, 100, 10, 255],
            "window in border colour"
        );
        let white = scarf_rgba(&scarf, None, true);
        assert_eq!(at(&white, 10, 40), [230, 220, 190, 255]);
        assert_eq!(white.len(), (len * across * 4) as usize);
    }

    #[test]
    fn banner_is_the_atlas_left_half_on_its_side() {
        let (w, h) = (1024u32, 256u32);
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let i = ((y * w + x) * 4) as usize;
                rgba[i..i + 4].copy_from_slice(&[(x / 4) as u8, y as u8, 7, 255]);
            }
        }
        let atlas = Image {
            width: w,
            height: h,
            rgba,
        };
        let (bw, bh) = BANNER_SIZE;
        let b = banner_rgba(&atlas);
        assert_eq!(b.len(), (bw * bh * 4) as usize);
        // Banner (x, y) is atlas (y, x): the hem (atlas right of the left half) ends up at the bottom.
        for (x, y) in [(0u32, 0u32), (255, 0), (0, 511), (100, 300), (255, 511)] {
            let i = ((y * bw + x) * 4) as usize;
            assert_eq!(b[i..i + 4], [(y / 4) as u8, x as u8, 7, 255], "({x}, {y})");
        }
        let png = render_banner(&atlas);
        assert_eq!(picture_info(&png).unwrap().1, bw);
        assert_eq!(picture_info(&png).unwrap().2, bh);
    }

    fn png_header(w: u32, h: u32) -> Vec<u8> {
        let mut b = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        b.extend(w.to_be_bytes());
        b.extend(h.to_be_bytes());
        b.extend([8, 6, 0, 0, 0]);
        b
    }

    #[test]
    fn picture_info_rejects_truncated_and_unknown() {
        assert_eq!(
            picture_info(&png_header(1920, 1080)).unwrap(),
            (IconKind::Png, 1920, 1080)
        );
        assert!(
            picture_info(&png_header(10, 10)[..20]).is_err(),
            "truncated header, no panic"
        );
        assert!(picture_info(&png_header(0, 10)).is_err());
        assert!(picture_info(b"<svg xmlns='http://www.w3.org/2000/svg'/>").is_err());
    }

    #[test]
    fn icon_validation() {
        assert_eq!(
            validate_icon(&png_header(256, 256)).unwrap().0,
            IconKind::Png
        );
        assert!(validate_icon(&png_header(256, 254)).is_ok(), "within 2 %");
        assert!(
            validate_icon(&png_header(256, 200))
                .unwrap_err()
                .to_string()
                .contains("square")
        );
        assert!(validate_icon(&png_header(32, 32)).is_err());
        assert!(validate_icon(&png_header(2048, 2048)).is_err());
        assert!(validate_icon(b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>").is_err());
        let mut big = png_header(256, 256);
        big.resize(MAX_ICON_BYTES + 1, 0);
        assert!(validate_icon(&big).is_err());

        // JPEG: SOI, APP0, SOF0 with 300×300.
        let mut j = vec![0xFF, 0xD8, 0xFF, 0xE0, 0, 4, 0, 0];
        j.extend([0xFF, 0xC0, 0, 11, 8, 0x01, 0x2C, 0x01, 0x2C, 3, 0, 0, 0]);
        assert_eq!(validate_icon(&j).unwrap(), (IconKind::Jpeg, 300, 300));

        // WebP lossless 128×128 and extended 512×512.
        let mut w = b"RIFF\0\0\0\0WEBPVP8L\0\0\0\0".to_vec();
        w.push(0x2F);
        w.extend((127u32 | 127 << 14).to_le_bytes());
        assert_eq!(validate_icon(&w).unwrap(), (IconKind::Webp, 128, 128));
        let mut x = b"RIFF\0\0\0\0WEBPVP8X\0\0\0\0".to_vec();
        x.extend([0, 0, 0, 0, 0xFF, 0x01, 0, 0xFF, 0x01, 0]);
        assert_eq!(validate_icon(&x).unwrap(), (IconKind::Webp, 512, 512));
        assert!(validate_icon(b"RIFF\0\0\0\0WEBPJUNK0000000").is_err());
    }
}
