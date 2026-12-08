//! Fake Journey install for tests (feature `testkit`): tiny DDS textures, wads and a vanilla game
//! folder with the same structure as the real one. Not part of the app.
#![allow(missing_docs, clippy::missing_panics_doc, clippy::new_without_default)]

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::slots::{SLOTS, Slot, Wad};
use crate::{RobeStore, TrustPolicy, VanillaBackup, VanillaData};
use flate2::{Compression, GzBuilder};
use tempfile::TempDir;

pub const BUILD: &str = "test-1";

/// Small uncompressed 32-bit DDS: 8x4 with 4 mips (172 bytes of pixels).
pub fn make_dds(fill: u8) -> Vec<u8> {
    let mut b = vec![0u8; 128];
    b[0..4].copy_from_slice(b"DDS ");
    let put = |b: &mut Vec<u8>, at: usize, v: u32| b[at..at + 4].copy_from_slice(&v.to_le_bytes());
    put(&mut b, 4, 124);
    put(&mut b, 8, 0x0002_100F);
    put(&mut b, 12, 4);
    put(&mut b, 16, 8);
    put(&mut b, 28, 4);
    put(&mut b, 76, 32);
    put(&mut b, 80, 0x41);
    put(&mut b, 88, 32);
    put(&mut b, 92, 0x00FF_0000);
    put(&mut b, 96, 0x0000_FF00);
    put(&mut b, 100, 0x0000_00FF);
    put(&mut b, 104, 0xFF00_0000);
    put(&mut b, 108, 0x1000);
    b.extend((0..172u32).map(|i| fill.wrapping_add(i as u8)));
    b
}

pub fn pixels_of(dds: &[u8]) -> &[u8] {
    &dds[128..]
}

/// Phyre-like wrapper header, distinct per slot.
pub fn phyre_header(slot: &Slot) -> Vec<u8> {
    let mut h = b"PHYRD3D11".to_vec();
    h.extend(slot.id.as_bytes());
    h.resize(96, 0xAB);
    h
}

/// v7 tar + gzip, like the game's wads.
pub fn make_wad(members: &[(String, Vec<u8>)], gz_name: &str) -> Vec<u8> {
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

/// The wad member bytes used by the fake vanilla game for a slot.
pub fn vanilla_member(slot: &Slot) -> Vec<u8> {
    let seed = SLOTS.iter().position(|s| s == slot).unwrap() as u8;
    [
        phyre_header(slot),
        pixels_of(&make_dds(seed.wrapping_mul(7))).to_vec(),
    ]
    .concat()
}

/// Vanilla wad bytes (with an extra non-robe member, like ClothAtlas).
pub fn vanilla_wad(w: Wad, override_member: impl Fn(&Slot) -> Option<Vec<u8>>) -> Vec<u8> {
    let mut members = vec![(
        format!("Data/Wads/{}.Phyre.tar.tmp.lst", w.stem()),
        b"asset list".to_vec(),
    )];
    members.push((
        format!(
            "x64/Data/Textures/Bin/{}WorldClothWorld.dds.D3D11x64",
            w.stem()
        ),
        vec![0x5A; 300],
    ));
    for s in SLOTS.iter().filter(|s| s.wad == w) {
        members.push((
            s.member(),
            override_member(s).unwrap_or_else(|| vanilla_member(s)),
        ));
    }
    make_wad(&members, &format!("{}.Phyre.tar.tmp", w.stem()))
}

/// A temp area with a fake vanilla game folder and launcher folders.
pub struct Env {
    pub tmp: TempDir,
}

impl Env {
    pub fn new() -> Env {
        let e = Env {
            tmp: TempDir::new().unwrap(),
        };
        for w in Wad::ALL {
            e.write(&format!("game/{}", w.rel_path()), &vanilla_wad(w, |_| None));
        }
        for (i, s) in SLOTS.iter().enumerate() {
            e.write(&format!("game/{}", s.wrapped_rel()), &vanilla_member(s));
            // Like the real game: the loose source .dds holds *different* pixels than the wad.
            e.write(
                &format!("game/{}", s.dds_rel()),
                &make_dds(200u8.wrapping_add(i as u8)),
            );
        }
        e.write("game/Journey.exe", b"MZ");
        e
    }

    pub fn p(&self, rel: &str) -> PathBuf {
        self.tmp.path().join(rel)
    }

    pub fn write(&self, rel: &str, bytes: &[u8]) -> PathBuf {
        let p = self.p(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, bytes).unwrap();
        p
    }

    pub fn game(&self) -> PathBuf {
        self.p("game")
    }

    pub fn backups(&self) -> PathBuf {
        self.p("data/vanilla")
    }

    pub fn state(&self) -> PathBuf {
        self.p("data/robe_state.json")
    }

    pub fn store(&self) -> RobeStore {
        RobeStore::new(&self.p("app/robes"), &self.p("data/robes"), &self.backups()).unwrap()
    }

    pub fn backup(&self) -> VanillaData {
        VanillaBackup::create(
            &self.game(),
            &self.backups(),
            BUILD,
            TrustPolicy::AllowUnknownBuild,
            None,
        )
        .unwrap()
        .load()
        .unwrap()
    }

    /// Hash of every file under the game dir.
    pub fn game_hashes(&self) -> BTreeMap<String, String> {
        let mut out = BTreeMap::new();
        walk(&self.game(), &self.game(), &mut out);
        out
    }
}

fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<String, String>) {
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            walk(root, &p, out);
        } else {
            let rel = p
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            out.insert(rel, safe_fs::sha256_file(&p).unwrap());
        }
    }
}

pub fn slot(id: &str) -> &'static Slot {
    crate::slots::slot(id).unwrap()
}
