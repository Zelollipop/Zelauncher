//! DDS header parsing and compatibility checks.
//!
//! A replacement texture must have exactly the same shape as the vanilla one: dimensions, mip
//! count, depth, cube-map flags, pixel format (incl. DX10 format) and therefore pixel-data size.
//! Fields tools fill in differently (reserved bytes, pitch/linear-size hints) are ignored, and the
//! vanilla header is always written back, so the game only ever sees vanilla headers.

/// Parsed DDS header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DdsInfo {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Depth (volume textures), 0/1 otherwise.
    pub depth: u32,
    /// Mip count (0 is normalised to 1).
    pub mips: u32,
    /// `DDS_PIXELFORMAT` flags.
    pub pf_flags: u32,
    /// FourCC (`DXT1`, `DX10`, or zero for uncompressed).
    pub fourcc: [u8; 4],
    /// Bits per pixel for uncompressed formats.
    pub bit_count: u32,
    /// R, G, B, A channel masks.
    pub masks: [u32; 4],
    /// `dwCaps2` (cube map / volume flags).
    pub caps2: u32,
    /// DXGI format and resource dimension from the DX10 extension header, if present.
    pub dx10: Option<(u32, u32)>,
    /// Header length: 128, or 148 with a DX10 extension.
    pub header_len: usize,
    /// Pixel data length (file length − header length).
    pub data_len: usize,
}

/// Why a DDS was rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DdsError {
    /// Not a DDS file / truncated header.
    NotDds(&'static str),
    /// Valid DDS but different shape than the vanilla texture.
    Incompatible(String),
}

impl std::fmt::Display for DdsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DdsError::NotDds(why) => write!(f, "not a valid DDS texture ({why})"),
            DdsError::Incompatible(why) => write!(f, "texture does not match the original: {why}"),
        }
    }
}

impl std::error::Error for DdsError {}

fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(b[at..at + 4].try_into().expect("4 bytes"))
}

impl DdsInfo {
    /// Parse the header of a complete DDS file.
    pub fn parse(bytes: &[u8]) -> Result<DdsInfo, DdsError> {
        if bytes.len() < 128 || &bytes[0..4] != b"DDS " {
            return Err(DdsError::NotDds("missing 'DDS ' magic"));
        }
        if u32_at(bytes, 4) != 124 || u32_at(bytes, 76) != 32 {
            return Err(DdsError::NotDds("bad header size"));
        }
        let fourcc: [u8; 4] = bytes[84..88].try_into().expect("4 bytes");
        let (dx10, header_len) = if &fourcc == b"DX10" {
            if bytes.len() < 148 {
                return Err(DdsError::NotDds("truncated DX10 header"));
            }
            (Some((u32_at(bytes, 128), u32_at(bytes, 132))), 148)
        } else {
            (None, 128)
        };
        let info = DdsInfo {
            height: u32_at(bytes, 12),
            width: u32_at(bytes, 16),
            depth: u32_at(bytes, 24),
            mips: u32_at(bytes, 28).max(1),
            pf_flags: u32_at(bytes, 80),
            fourcc,
            bit_count: u32_at(bytes, 88),
            masks: [
                u32_at(bytes, 92),
                u32_at(bytes, 96),
                u32_at(bytes, 100),
                u32_at(bytes, 104),
            ],
            caps2: u32_at(bytes, 112),
            dx10,
            header_len,
            data_len: bytes.len() - header_len,
        };
        if info.width == 0 || info.height == 0 || info.data_len == 0 {
            return Err(DdsError::NotDds("empty texture"));
        }
        Ok(info)
    }

    /// Check that `self` (a candidate) can replace `vanilla` byte-for-byte.
    pub fn check_compatible(&self, vanilla: &DdsInfo) -> Result<(), DdsError> {
        let fmt = |i: &DdsInfo| -> String {
            let fourcc = if i.fourcc == [0; 4] {
                format!("uncompressed {}-bit", i.bit_count)
            } else {
                String::from_utf8_lossy(&i.fourcc).into_owned()
            };
            format!("{}x{}, {} mips, {fourcc}", i.width, i.height, i.mips)
        };
        let shape_eq = self.width == vanilla.width
            && self.height == vanilla.height
            && self.depth.max(1) == vanilla.depth.max(1)
            && self.mips == vanilla.mips
            && self.caps2 == vanilla.caps2;
        let format_eq = self.fourcc == vanilla.fourcc
            && self.dx10 == vanilla.dx10
            && (self.fourcc != [0; 4]
                || (self.bit_count == vanilla.bit_count && self.masks == vanilla.masks));
        if !shape_eq || !format_eq {
            return Err(DdsError::Incompatible(format!(
                "expected {}, got {}",
                fmt(vanilla),
                fmt(self)
            )));
        }
        if self.data_len != vanilla.data_len {
            return Err(DdsError::Incompatible(format!(
                "pixel data is {} bytes, expected {}",
                self.data_len, vanilla.data_len
            )));
        }
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Build a minimal uncompressed 32-bit ARGB DDS (with full mip chain size) for tests.
    pub fn make_dds(w: u32, h: u32, mips: u32, fill: u8) -> Vec<u8> {
        let mut b = vec![0u8; 128];
        b[0..4].copy_from_slice(b"DDS ");
        let put =
            |b: &mut Vec<u8>, at: usize, v: u32| b[at..at + 4].copy_from_slice(&v.to_le_bytes());
        put(&mut b, 4, 124);
        put(&mut b, 8, 0x0002_100F);
        put(&mut b, 12, h);
        put(&mut b, 16, w);
        put(&mut b, 28, mips);
        put(&mut b, 76, 32);
        put(&mut b, 80, 0x41);
        put(&mut b, 88, 32);
        put(&mut b, 92, 0x00FF_0000);
        put(&mut b, 96, 0x0000_FF00);
        put(&mut b, 100, 0x0000_00FF);
        put(&mut b, 104, 0xFF00_0000);
        put(&mut b, 108, 0x1000);
        let mut size = 0usize;
        let (mut mw, mut mh) = (w, h);
        for _ in 0..mips.max(1) {
            size += (mw * mh * 4) as usize;
            mw = (mw / 2).max(1);
            mh = (mh / 2).max(1);
        }
        b.extend(std::iter::repeat_n(fill, size));
        b
    }

    #[test]
    fn parse_and_compare() {
        let a = DdsInfo::parse(&make_dds(8, 4, 4, 1)).unwrap();
        assert_eq!((a.width, a.height, a.mips, a.header_len), (8, 4, 4, 128));
        let mut other = make_dds(8, 4, 4, 9);
        other[120..124].copy_from_slice(b"TOOL"); // reserved field: ignored
        assert!(DdsInfo::parse(&other).unwrap().check_compatible(&a).is_ok());

        let wrong_size = DdsInfo::parse(&make_dds(4, 8, 4, 1)).unwrap();
        assert!(
            wrong_size
                .check_compatible(&a)
                .unwrap_err()
                .to_string()
                .contains("expected 8x4")
        );
        let wrong_mips = DdsInfo::parse(&make_dds(8, 4, 1, 1)).unwrap();
        assert!(wrong_mips.check_compatible(&a).is_err());
        let mut truncated = make_dds(8, 4, 4, 1);
        truncated.pop();
        let t = DdsInfo::parse(&truncated).unwrap();
        assert!(
            t.check_compatible(&a)
                .unwrap_err()
                .to_string()
                .contains("pixel data")
        );
    }

    #[test]
    fn rejects_non_dds() {
        assert!(DdsInfo::parse(b"PNG").is_err());
        assert!(DdsInfo::parse(&[0u8; 200]).is_err());
        let mut d = make_dds(4, 4, 1, 0);
        d[84..88].copy_from_slice(b"DX10");
        d.truncate(140);
        assert!(DdsInfo::parse(&d).is_err());
    }
}
