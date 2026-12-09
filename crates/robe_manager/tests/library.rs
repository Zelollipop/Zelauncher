//! Robe library features used by the launcher UI: import inspection (all mod layouts and loose
//! DDS files), bundled packages, icons and metadata. Synthetic data only.

mod common;

use std::io::Write;

use common::*;
use robe_manager::bundled;
use robe_manager::icon::{self, IconKind};
use robe_manager::robe::{Verdict, inspect_dds_files, inspect_mod_folder};
use robe_manager::slots::Wad;
use robe_manager::{Error, Robe, RobeDraft};

fn draft(name: &str) -> RobeDraft {
    RobeDraft {
        name: name.into(),
        author: "Someone".into(),
        ..Default::default()
    }
}

fn verdicts(ins: &robe_manager::robe::Inspection) -> Vec<(String, Verdict)> {
    ins.findings
        .iter()
        .map(|f| (f.file.clone(), f.verdict.clone()))
        .collect()
}

#[test]
fn all_mod_layouts_are_recognised() {
    let env = Env::new();
    let v = env.backup();
    let s = slot("ClothPlayerAtlasWhite1");
    for dir in ["Textures-bin", "Textures/Bin", "Data/Textures/Bin", "Bin"] {
        let root = format!("mod-{}", dir.replace('/', "_"));
        env.write(&format!("{root}/{dir}/{}", s.file), &make_dds(42));
        let ins = inspect_mod_folder(&v, &env.p(&root));
        assert_eq!(ins.pixels.len(), 1, "{dir}");
        assert_eq!(ins.pixels[s.id], pixels_of(&make_dds(42)), "{dir}");
        assert_eq!(verdicts(&ins), vec![(s.file.to_owned(), Verdict::Used)]);
    }
}

#[test]
fn inspection_reports_each_file() {
    let env = Env::new();
    let v = env.backup();
    let white1 = slot("ClothPlayerAtlasWhite1");
    let white2 = slot("ClothPlayerAtlasWhite2");
    let scarf = slot("ClothPlayerScarf");
    env.write(&format!("m/Textures/Bin/{}", white1.file), &make_dds(42));
    // Wrong shape: refused, but does not hide the good file.
    let mut bad = make_dds(1);
    bad[16..20].copy_from_slice(&16u32.to_le_bytes());
    env.write(&format!("m/Textures/Bin/{}", white2.file), &bad);
    // Original pixels: nothing to replace.
    env.write(
        &format!("m/Textures/Bin/{}", scarf.file),
        &[&make_dds(0)[..128], v.pixels(scarf)].concat(),
    );
    env.write("m/Textures/Bin/Unrelated.dds", &make_dds(3));
    let ins = inspect_mod_folder(&v, &env.p("m"));
    let found = verdicts(&ins);
    assert_eq!(found.len(), 4, "{found:#?}");
    assert!(found.contains(&(white1.file.to_owned(), Verdict::Used)));
    assert!(found.contains(&(scarf.file.to_owned(), Verdict::Unchanged)));
    assert!(
        matches!(&found.iter().find(|f| f.0 == white2.file).unwrap().1,
        Verdict::Error(e) if e.contains("expected 8x4"))
    );
    assert!(matches!(
        &found.iter().find(|f| f.0 == "Unrelated.dds").unwrap().1,
        Verdict::Ignored(_)
    ));
    assert_eq!(ins.errors().len(), 1);
    assert_eq!(ins.warnings().len(), 1);
    // The wizard keeps what is usable; the strict API refuses the whole folder.
    let store = env.store();
    let pixels = ins.clone().usable(&env.p("m")).unwrap();
    let robe = store
        .add_from_pixels(&v, &draft("Partial"), &pixels)
        .unwrap();
    assert_eq!(robe.manifest.textures.len(), 1);
    assert!(matches!(
        store.add_from_mod_folder(&v, &env.p("m"), &draft("Strict")),
        Err(Error::InvalidRobe(_))
    ));
    // Nothing usable: a clear refusal naming the problem.
    std::fs::remove_file(env.p(&format!("m/Textures/Bin/{}", white1.file))).unwrap();
    let err = inspect_mod_folder(&v, &env.p("m"))
        .usable(&env.p("m"))
        .unwrap_err();
    assert!(err.to_string().contains(white2.file), "{err}");
    let empty = inspect_mod_folder(&v, &env.p("nothing-here"));
    assert!(
        empty
            .usable(&env.p("nothing-here"))
            .unwrap_err()
            .to_string()
            .contains("no changed")
    );
}

#[test]
fn loose_dds_files_are_matched_by_name() {
    let env = Env::new();
    let v = env.backup();
    let white1 = slot("ClothPlayerAtlasWhite1");
    let a = env.write(&format!("pick/{}", white1.file), &make_dds(42));
    let dup = env.write(&format!("pick/copy/{}", white1.file), &make_dds(43));
    let other = env.write("pick/robe.dds", &make_dds(44));
    let ins = inspect_dds_files(&v, &[a, dup, other]);
    assert_eq!(ins.pixels.len(), 1);
    assert_eq!(ins.pixels[white1.id], pixels_of(&make_dds(42)));
    assert_eq!(ins.warnings().len(), 2, "{:?}", ins.warnings());
}

fn pack(data: &[u8]) -> Vec<u8> {
    let opts = lzma_rust2::LzmaOptions::with_preset(1);
    let mut w =
        lzma_rust2::LzmaWriter::new_use_header(Vec::new(), &opts, Some(data.len() as u64)).unwrap();
    w.write_all(data).unwrap();
    w.finish().unwrap()
}

/// Turn an unpacked package into a resource package (robe.json + packed textures).
fn make_resource(robe: &Robe, res_root: &std::path::Path) -> std::path::PathBuf {
    let out = res_root.join(robe.id());
    std::fs::create_dir_all(out.join("textures")).unwrap();
    std::fs::copy(robe.dir.join("robe.json"), out.join("robe.json")).unwrap();
    for s in robe.slots() {
        let raw = std::fs::read(robe.texture_path(s)).unwrap();
        std::fs::write(bundled::packed_texture(&out, s.id), pack(&raw)).unwrap();
    }
    out
}

#[test]
fn bundled_packages_unpack_verified() {
    let env = Env::new();
    let v = env.backup();
    let src = env.store();
    let mut d = draft("Nebula Test");
    d.textures.insert(
        "ClothPlayerAtlasWhite1".into(),
        env.write("in/w1.dds", &make_dds(42)),
    );
    let robe = src.add_from_dds(&v, &d).unwrap();
    let res_root = env.p("resources/robes");
    let res = make_resource(&robe, &res_root);
    let cache = env.p("data/bundled_robes");

    let (now, errs) = bundled::install(&res_root, &cache).unwrap();
    assert_eq!((now, errs.len()), (vec!["nebula-test".to_owned()], 0));
    let cached = Robe::load(&cache.join("nebula-test"), true).unwrap();
    assert_eq!(cached.content_key(), robe.content_key());
    // Second run: nothing to do.
    assert!(bundled::install(&res_root, &cache).unwrap().0.is_empty());
    assert_eq!(
        bundled::shipped(&res_root),
        vec![("nebula-test".to_owned(), "Nebula Test".to_owned())]
    );
    // Removed by the user: not unpacked, and its cache entry is deleted; back once no longer removed.
    let removed = ["nebula-test".to_owned()];
    let sha = |p: &std::path::Path| safe_fs::sha256_file(p);
    let (now, errs) = bundled::install_except(&res_root, &cache, &removed, &sha).unwrap();
    assert!(now.is_empty() && errs.is_empty());
    assert!(!cache.join("nebula-test").exists());
    assert!(
        bundled::install_except(&res_root, &cache, &removed, &sha)
            .unwrap()
            .0
            .is_empty()
    );
    assert_eq!(bundled::install(&res_root, &cache).unwrap().0.len(), 1);
    // A damaged cache file is repaired from the resource.
    std::fs::write(cached.texture_path(slot("ClothPlayerAtlasWhite1")), b"junk").unwrap();
    assert_eq!(bundled::install(&res_root, &cache).unwrap().0.len(), 1);
    assert!(Robe::load(&cache.join("nebula-test"), true).is_ok());

    // A tampered resource is refused and leaves no half-written package behind.
    let packed = bundled::packed_texture(&res, "ClothPlayerAtlasWhite1");
    std::fs::write(&packed, pack(&make_dds(99))).unwrap();
    std::fs::remove_dir_all(cache.join("nebula-test")).unwrap();
    let (now, errs) = bundled::install(&res_root, &cache).unwrap();
    assert!(now.is_empty());
    assert!(errs[0].contains("hash mismatch"), "{errs:?}");
    assert!(!cache.join("nebula-test").exists());
    assert_eq!(
        std::fs::read_dir(&cache).unwrap().count(),
        0,
        "no staging left"
    );
    std::fs::write(&packed, b"not lzma").unwrap();
    assert_eq!(bundled::install(&res_root, &cache).unwrap().1.len(), 1);

    // Packages no longer shipped are removed from the cache.
    std::fs::create_dir_all(cache.join("old-robe")).unwrap();
    std::fs::remove_dir_all(&res).unwrap();
    bundled::install(&res_root, &cache).unwrap();
    assert!(!cache.join("old-robe").exists());
}

fn png(w: u32, h: u32) -> Vec<u8> {
    icon::encode_png(w, h, &vec![200u8; (w * h * 4) as usize])
}

#[test]
fn icons_and_metadata() {
    let env = Env::new();
    let v = env.backup();
    // A bundled robe (moved into the store's builtin folder), and a user robe.
    let mut d = draft("Shipped");
    d.textures.insert(
        "ClothPlayerAtlasWhite1".into(),
        env.write("in/w1.dds", &make_dds(42)),
    );
    let store = env.store();
    std::fs::create_dir_all(env.p("app/robes")).unwrap();
    let shipped_src = store.add_from_dds(&v, &d).unwrap();
    std::fs::rename(&shipped_src.dir, env.p("app/robes/shipped")).unwrap();
    let shipped = store.get("shipped").unwrap();
    assert!(shipped.builtin);
    let mine = store.add_from_dds(&v, &draft_with(&env, "Mine")).unwrap();

    // Rendered icons are deterministic and differ by content.
    let a = icon::render_robe_icon(&shipped);
    assert_eq!(a, icon::render_robe_icon(&shipped));
    assert_eq!(icon::validate_icon(&a).unwrap(), (IconKind::Png, 256, 256));
    assert_ne!(a, icon::render_robe_icon(&mine));
    // The original look of every tier is available from the backup.
    let look = icon::vanilla_look(&v);
    assert!(look.atlases.iter().all(Option::is_some) && look.red_face.is_some());

    // Custom icons: never written into the bundled folder.
    assert!(store.custom_icon(&shipped).is_none());
    assert_eq!(
        store.set_icon("shipped", &png(128, 128)).unwrap(),
        IconKind::Png
    );
    assert!(store.custom_icon(&shipped).is_some());
    assert!(env.p("data/robes/.icons/shipped/icon.png").is_file());
    assert!(!env.p("app/robes/shipped/icon.png").exists());
    assert!(
        store.list().1.is_empty(),
        "the icon folder is not listed as a robe"
    );
    store.reset_icon("shipped").unwrap();
    assert!(store.custom_icon(&shipped).is_none());
    // User robes keep theirs next to the manifest; a new format replaces the old file.
    store.set_icon(mine.id(), &png(100, 100)).unwrap();
    assert!(mine.dir.join("icon.png").is_file());
    assert!(matches!(
        store.set_icon(mine.id(), &png(300, 200)),
        Err(Error::InvalidRobe(_))
    ));
    assert!(store.set_icon(mine.id(), b"<svg/>").is_err());
    assert!(
        store.custom_icon(&mine).is_some(),
        "a refused icon keeps the old one"
    );
    assert!(
        Robe::load(&mine.dir, false).is_ok(),
        "icon does not affect the package"
    );

    // Metadata: user robes only, validated.
    let renamed = store.update_meta(mine.id(), " Renamed ", "").unwrap();
    assert_eq!(
        (
            renamed.manifest.name.as_str(),
            renamed.manifest.author.clone()
        ),
        ("Renamed", None)
    );
    assert_eq!(renamed.id(), mine.id(), "the id does not change");
    assert!(store.update_meta(mine.id(), "", "x").is_err());
    assert!(matches!(
        store.update_meta("shipped", "X", ""),
        Err(Error::Builtin(_))
    ));
    assert!(matches!(store.delete("shipped"), Err(Error::Builtin(_))));
    store.delete(mine.id()).unwrap();
    assert!(!mine.dir.exists());
}

fn draft_with(env: &Env, name: &str) -> RobeDraft {
    let mut d = draft(name);
    d.textures.insert(
        "ClothPlayerAtlasRed0".into(),
        env.write(&format!("in/{name}.dds"), &make_dds(77)),
    );
    d
}

#[test]
fn wad_layouts_in_data_folder() {
    let env = Env::new();
    let v = env.backup();
    let s = slot("Ninja");
    let member = [phyre_header(s), pixels_of(&make_dds(160)).to_vec()].concat();
    env.write(
        &format!("dm/Data/Wads/{}", Wad::Ninja.file_name()),
        &vanilla_wad(Wad::Ninja, |x| (x.id == s.id).then(|| member.clone())),
    );
    let ins = inspect_mod_folder(&v, &env.p("dm"));
    assert_eq!(
        ins.pixels.keys().copied().collect::<Vec<_>>(),
        vec!["Ninja"]
    );
}
