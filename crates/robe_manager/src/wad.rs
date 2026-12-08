//! PhyreEngine wad files: `*.Phyre.D3D11x64.gz` = gzip(tar).
//!
//! The game's tars are old-style (v7, no `ustar` magic). We never re-create a tar: member data is
//! overwritten **in place**, with the same length, so every header byte, the member order and the
//! padding stay exactly as shipped. This is exactly how the bundled robe mods (Zelo Nebula, Zelo Pink) differ from vanilla.

use std::io::{Read, Write};

use flate2::read::GzDecoder;
use flate2::{Compression, GzBuilder};

/// Upper bound for a decompressed wad (vanilla max ≈ 38 MB).
pub const MAX_TAR_SIZE: u64 = 256 * 1024 * 1024;
const BLOCK: usize = 512;

/// Wad parsing errors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WadError {
    /// Not gzip / corrupt stream.
    Gzip(String),
    /// Malformed tar.
    Tar(String),
    /// Requested member is missing.
    NoMember(String),
    /// Replacement has a different length.
    SizeMismatch {
        /// Member name.
        member: String,
        /// Expected length.
        expected: usize,
        /// Given length.
        got: usize,
    },
}

impl std::fmt::Display for WadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WadError::Gzip(e) => write!(f, "corrupt wad (gzip): {e}"),
            WadError::Tar(e) => write!(f, "corrupt wad (tar): {e}"),
            WadError::NoMember(m) => write!(f, "wad has no member {m}"),
            WadError::SizeMismatch {
                member,
                expected,
                got,
            } => {
                write!(
                    f,
                    "{member}: replacement is {got} bytes, expected {expected}"
                )
            }
        }
    }
}

impl std::error::Error for WadError {}

/// A tar member: name and the byte range of its data inside the tar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    /// Member path.
    pub name: String,
    /// Offset of the data in the tar.
    pub offset: usize,
    /// Data length.
    pub size: usize,
}

/// A decompressed wad.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wad {
    /// Raw tar bytes.
    pub tar: Vec<u8>,
    /// Members in file order.
    pub members: Vec<Member>,
    /// Original gzip file name field (kept when recompressing).
    pub gz_name: Option<Vec<u8>>,
    /// Original gzip mtime field.
    pub gz_mtime: u32,
}

impl Wad {
    /// Decompress and parse a `.gz` wad.
    pub fn from_gz(gz: &[u8]) -> Result<Wad, WadError> {
        let mut dec = GzDecoder::new(gz);
        let mut tar = Vec::new();
        (&mut dec)
            .take(MAX_TAR_SIZE + 1)
            .read_to_end(&mut tar)
            .map_err(|e| WadError::Gzip(e.to_string()))?;
        if tar.len() as u64 > MAX_TAR_SIZE {
            return Err(WadError::Gzip("decompressed size exceeds limit".into()));
        }
        let header = dec
            .header()
            .ok_or_else(|| WadError::Gzip("missing gzip header".into()))?;
        let gz_name = header.filename().map(<[u8]>::to_vec);
        let gz_mtime = header.mtime();
        let members = parse_tar(&tar)?;
        Ok(Wad {
            tar,
            members,
            gz_name,
            gz_mtime,
        })
    }

    /// Find a member.
    pub fn member(&self, name: &str) -> Option<&Member> {
        self.members.iter().find(|m| m.name == name)
    }

    /// A member's data.
    pub fn data(&self, name: &str) -> Option<&[u8]> {
        self.member(name)
            .map(|m| &self.tar[m.offset..m.offset + m.size])
    }

    /// Overwrite a member's data with bytes of exactly the same length.
    pub fn replace(&mut self, name: &str, data: &[u8]) -> Result<(), WadError> {
        let m = self
            .member(name)
            .ok_or_else(|| WadError::NoMember(name.to_owned()))?
            .clone();
        if data.len() != m.size {
            return Err(WadError::SizeMismatch {
                member: name.to_owned(),
                expected: m.size,
                got: data.len(),
            });
        }
        self.tar[m.offset..m.offset + m.size].copy_from_slice(data);
        Ok(())
    }

    /// Recompress, keeping the original gzip name and mtime fields.
    pub fn to_gz(&self) -> Vec<u8> {
        let mut b = GzBuilder::new().mtime(self.gz_mtime);
        if let Some(n) = &self.gz_name {
            b = b.filename(n.clone());
        }
        let mut enc = b.write(
            Vec::with_capacity(self.tar.len() / 4),
            Compression::default(),
        );
        enc.write_all(&self.tar)
            .expect("writing to Vec cannot fail");
        enc.finish().expect("writing to Vec cannot fail")
    }
}

fn parse_octal(field: &[u8]) -> Option<usize> {
    let s = std::str::from_utf8(field).ok()?;
    let s = s.trim_matches(|c: char| c == '\0' || c == ' ');
    if s.is_empty() {
        return Some(0);
    }
    usize::from_str_radix(s, 8).ok()
}

fn parse_tar(tar: &[u8]) -> Result<Vec<Member>, WadError> {
    let mut members = Vec::new();
    let mut pos = 0usize;
    loop {
        if pos + BLOCK > tar.len() {
            return Err(WadError::Tar("truncated (no end-of-archive marker)".into()));
        }
        let h = &tar[pos..pos + BLOCK];
        if h.iter().all(|&b| b == 0) {
            return Ok(members); // end of archive
        }
        let stored =
            parse_octal(&h[148..156]).ok_or_else(|| WadError::Tar("bad checksum field".into()))?;
        let sum: usize = h
            .iter()
            .enumerate()
            .map(|(i, &b)| {
                if (148..156).contains(&i) {
                    32
                } else {
                    usize::from(b)
                }
            })
            .sum();
        if stored != sum {
            return Err(WadError::Tar(format!(
                "header checksum mismatch at offset {pos}"
            )));
        }
        let mut name_bytes = &h[0..100];
        if let Some(end) = name_bytes.iter().position(|&b| b == 0) {
            name_bytes = &name_bytes[..end];
        }
        let mut name = String::from_utf8_lossy(name_bytes).into_owned();
        if &h[257..262] == b"ustar" {
            let prefix = &h[345..500];
            let prefix = &prefix[..prefix.iter().position(|&b| b == 0).unwrap_or(prefix.len())];
            if !prefix.is_empty() {
                name = format!("{}/{name}", String::from_utf8_lossy(prefix));
            }
        }
        let size =
            parse_octal(&h[124..136]).ok_or_else(|| WadError::Tar("bad size field".into()))?;
        let typeflag = h[156];
        let offset = pos + BLOCK;
        let end = offset
            .checked_add(size)
            .filter(|&e| e <= tar.len())
            .ok_or_else(|| WadError::Tar("member runs past end".into()))?;
        if typeflag == b'0' || typeflag == 0 {
            members.push(Member { name, offset, size });
        }
        pos = end.div_ceil(BLOCK) * BLOCK;
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Build a v7 tar (as the game ships) and gzip it, for tests.
    pub fn make_wad(members: &[(&str, &[u8])], gz_name: &str) -> Vec<u8> {
        let mut tar = Vec::new();
        for (name, data) in members {
            let mut h = [0u8; 512];
            h[..name.len()].copy_from_slice(name.as_bytes());
            h[100..107].copy_from_slice(b"0000777");
            h[108..115].copy_from_slice(b"0000000");
            h[116..123].copy_from_slice(b"0000000");
            h[124..135].copy_from_slice(format!("{:011o}", data.len()).as_bytes());
            h[136..147].copy_from_slice(b"13607306437");
            h[156] = b'0';
            h[148..156].copy_from_slice(b"        ");
            let sum: u32 = h.iter().map(|&b| u32::from(b)).sum();
            h[148..155].copy_from_slice(format!("{sum:06o}\0").as_bytes());
            tar.extend_from_slice(&h);
            tar.extend_from_slice(data);
            tar.resize(tar.len().div_ceil(512) * 512, 0);
        }
        tar.extend_from_slice(&[0u8; 1024]);
        let mut enc = GzBuilder::new()
            .filename(gz_name)
            .mtime(1_578_994_975)
            .write(Vec::new(), Compression::fast());
        enc.write_all(&tar).unwrap();
        enc.finish().unwrap()
    }

    #[test]
    fn round_trip_and_in_place_replace() {
        let gz = make_wad(
            &[
                ("Data/Wads/x.lst", b"list"),
                ("x64/a.D3D11x64", &[1u8; 700]),
                ("x64/b", b"bb"),
            ],
            "x.tar.tmp",
        );
        let mut w = Wad::from_gz(&gz).unwrap();
        assert_eq!(w.members.len(), 3);
        assert_eq!(w.gz_name.as_deref(), Some(&b"x.tar.tmp"[..]));
        assert_eq!(w.data("x64/a.D3D11x64").unwrap(), &[1u8; 700][..]);
        let before = w.tar.clone();
        w.replace("x64/a.D3D11x64", &[2u8; 700]).unwrap();
        let m = w.member("x64/a.D3D11x64").unwrap().clone();
        for (i, (a, b)) in before.iter().zip(&w.tar).enumerate() {
            if a != b {
                assert!(
                    (m.offset..m.offset + m.size).contains(&i),
                    "byte {i} outside member changed"
                );
            }
        }
        let again = Wad::from_gz(&w.to_gz()).unwrap();
        assert_eq!(again.tar, w.tar);
        assert_eq!(again.gz_name, w.gz_name);
        assert_eq!(again.gz_mtime, 1_578_994_975);
    }

    #[test]
    fn replace_rejects_wrong_size_and_unknown_member() {
        let mut w = Wad::from_gz(&make_wad(&[("a", b"1234")], "n")).unwrap();
        assert!(matches!(
            w.replace("a", b"123"),
            Err(WadError::SizeMismatch { .. })
        ));
        assert!(matches!(
            w.replace("zz", b"1234"),
            Err(WadError::NoMember(_))
        ));
    }

    #[test]
    fn rejects_corrupt_input() {
        assert!(matches!(Wad::from_gz(b"not gzip"), Err(WadError::Gzip(_))));
        let mut gz = make_wad(&[("a", b"1234")], "n");
        let mut w = Wad::from_gz(&gz).unwrap();
        w.tar[0] ^= 0xFF; // break header checksum
        gz = w.to_gz();
        assert!(matches!(Wad::from_gz(&gz), Err(WadError::Tar(_))));
    }
}
