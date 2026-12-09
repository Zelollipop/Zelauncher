//! End-to-end tests on a synthetic game folder: backup, import, apply, restore, store.

mod common;

use std::collections::BTreeMap;
use std::path::PathBuf;

use common::*;
use robe_manager::slots::{SLOTS, Wad};
use robe_manager::{
    Error, Installed, RobeDraft, RobeStore, Selection, State, TrustPolicy, VanillaBackup, apply,
    installed, wad,
};

fn draft(env: &Env, name: &str, slots: &[(&str, u8)]) -> RobeDraft {
    let mut textures = BTreeMap::new();
    for (id, fill) in slots {
        textures.insert(
            (*id).to_owned(),
            env.write(&format!("in/{name}/{id}.dds"), &make_dds(*fill)),
        );
    }
    RobeDraft {
        name: name.into(),
        author: "Tester".into(),
        textures,
        ..Default::default()
    }
}

fn wad_member(env: &Env, w: Wad, member: &str) -> Vec<u8> {
    let gz = std::fs::read(env.game().join(w.rel_path())).unwrap();
    wad::Wad::from_gz(&gz)
        .unwrap()
        .data(member)
        .unwrap()
        .to_vec()
}

#[test]
fn backup_is_complete_verified_and_never_overwritten() {
    let env = Env::new();
    let before = env.game_hashes();
    let v = env.backup();
    assert_eq!(v.manifest.files.len(), 4 + 2 * SLOTS.len());
    assert_eq!(
        env.game_hashes(),
        before,
        "taking a backup must not touch the game"
    );
    for (rel, rec) in &v.manifest.files {
        assert_eq!(before[rel], rec.sha256, "{rel}");
    }
    // A second backup for the same build is refused.
    let again = VanillaBackup::create(
        &env.game(),
        &env.backups(),
        BUILD,
        TrustPolicy::AllowUnknownBuild,
        None,
    );
    assert!(matches!(again, Err(Error::BackupExists(_))));
    // No temp folders left behind.
    let names: Vec<_> = std::fs::read_dir(env.backups())
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(names, vec![std::ffi::OsString::from(BUILD)]);
}

#[test]
fn damaged_backup_is_detected() {
    let env = Env::new();
    env.backup();
    let s = &SLOTS[3];
    let p = env
        .backups()
        .join(BUILD)
        .join("dds")
        .join(format!("{}.dds", s.id));
    let mut b = std::fs::read(&p).unwrap();
    *b.last_mut().unwrap() ^= 1;
    std::fs::write(&p, b).unwrap();
    let err = VanillaBackup::open(&env.backups(), BUILD)
        .unwrap()
        .load()
        .unwrap_err();
    assert!(matches!(err, Error::BackupCorrupt(_)), "{err}");

    let env = Env::new();
    env.backup();
    let p = env
        .backups()
        .join(BUILD)
        .join("wads")
        .join(Wad::Ninja.file_name());
    std::fs::write(&p, b"not a wad").unwrap();
    assert!(matches!(
        VanillaBackup::open(&env.backups(), BUILD).unwrap().load(),
        Err(Error::BackupCorrupt(_))
    ));
}

#[test]
fn backup_refuses_inconsistent_unknown_or_modded_games() {
    // Loose .D3D11x64 differs from the wad.
    let env = Env::new();
    env.write(&format!("game/{}", SLOTS[0].wrapped_rel()), &vec![1; 268]);
    let r = VanillaBackup::create(
        &env.game(),
        &env.backups(),
        BUILD,
        TrustPolicy::AllowUnknownBuild,
        None,
    );
    assert!(matches!(r, Err(Error::ForeignRobe(_))));
    assert!(!env.backups().join(BUILD).exists());

    // Missing file.
    let env = Env::new();
    std::fs::remove_file(env.game().join(SLOTS[5].dds_rel())).unwrap();
    assert!(
        VanillaBackup::create(
            &env.game(),
            &env.backups(),
            BUILD,
            TrustPolicy::AllowUnknownBuild,
            None
        )
        .is_err()
    );

    // Unknown build under the strict policy.
    let env = Env::new();
    let r = VanillaBackup::create(
        &env.game(),
        &env.backups(),
        BUILD,
        TrustPolicy::KnownBuildsOnly,
        None,
    );
    assert!(matches!(r, Err(Error::UnknownBuild(_))));

    // Known build whose files are not the real vanilla ones.
    let r = VanillaBackup::create(
        &env.game(),
        &env.backups(),
        "5289039",
        TrustPolicy::AllowUnknownBuild,
        None,
    );
    assert!(matches!(r, Err(Error::ForeignRobe(_))), "{r:?}");

    // Hostile build ids.
    for bad in ["..", "a/b", "", "x\\y"] {
        let r = VanillaBackup::create(
            &env.game(),
            &env.backups(),
            bad,
            TrustPolicy::AllowUnknownBuild,
            None,
        );
        assert!(matches!(r, Err(Error::Path(_))), "{bad:?}");
    }
}

#[test]
fn apply_and_restore_round_trip_exactly() {
    let env = Env::new();
    let original = env.game_hashes();
    let v = env.backup();
    let store = env.store();
    let robe = store
        .add_from_dds(
            &v,
            &draft(
                &env,
                "Night Sky",
                &[("ClothPlayerAtlasRed2", 9), ("NinjaGlow", 77)],
            ),
        )
        .unwrap();
    assert_eq!(robe.id(), "night-sky");

    let rep = apply(
        &env.game(),
        BUILD,
        &v,
        Selection::Robe(&robe),
        &env.state(),
        false,
    )
    .unwrap();
    let red2 = slot("ClothPlayerAtlasRed2");
    let ninja = slot("NinjaGlow");
    let mut expect_written = vec![
        Wad::Cloth.rel_path(),
        Wad::Ninja.rel_path(),
        red2.dds_rel(),
        red2.wrapped_rel(),
        ninja.dds_rel(),
        ninja.wrapped_rel(),
    ];
    expect_written.sort();
    assert_eq!(rep.written, expect_written);
    assert_eq!(rep.unchanged.len(), 60 - 6);

    // Content: vanilla wrapper header + new pixels everywhere; vanilla DDS header on the loose file.
    let new_px = pixels_of(&make_dds(9)).to_vec();
    let member = wad_member(&env, Wad::Cloth, &red2.member());
    assert_eq!(member, [phyre_header(red2), new_px.clone()].concat());
    assert_eq!(
        std::fs::read(env.game().join(red2.wrapped_rel())).unwrap(),
        member
    );
    let loose = std::fs::read(env.game().join(red2.dds_rel())).unwrap();
    assert_eq!(&loose[128..], new_px.as_slice());
    // Other members of the touched wad are untouched.
    let other = slot("ClothPlayerAtlasRed1");
    assert_eq!(
        wad_member(&env, Wad::Cloth, &other.member()),
        vanilla_member(other)
    );

    // Only managed files changed.
    let now = env.game_hashes();
    let changed: Vec<_> = original
        .keys()
        .filter(|k| original[*k] != now[*k])
        .cloned()
        .collect();
    assert_eq!(changed, expect_written);
    let state = State::read(&env.state()).unwrap();
    assert_eq!(
        installed(&env.game(), &v, Some(&state)).unwrap(),
        Installed::LastApplied(Some("night-sky".into()))
    );

    // Same robe again: nothing written.
    let rep = apply(
        &env.game(),
        BUILD,
        &v,
        Selection::Robe(&robe),
        &env.state(),
        false,
    )
    .unwrap();
    assert!(rep.written.is_empty());

    // Restore: the game folder is byte-identical to before.
    let rep = apply(
        &env.game(),
        BUILD,
        &v,
        Selection::Original,
        &env.state(),
        false,
    )
    .unwrap();
    assert_eq!(rep.written, expect_written);
    assert_eq!(env.game_hashes(), original);
    assert_eq!(
        installed(&env.game(), &v, State::read(&env.state()).as_ref()).unwrap(),
        Installed::Original
    );
}

#[test]
fn switching_robes_and_reloaded_backup() {
    let env = Env::new();
    let original = env.game_hashes();
    let v = env.backup();
    let store = env.store();
    let a = store
        .add_from_dds(&v, &draft(&env, "A", &[("ClothPlayerScarf", 1)]))
        .unwrap();
    let b = store
        .add_from_dds(&v, &draft(&env, "B", &[("ClothPlayerAtlasMask5", 2)]))
        .unwrap();
    apply(
        &env.game(),
        BUILD,
        &v,
        Selection::Robe(&a),
        &env.state(),
        false,
    )
    .unwrap();
    // Switching from A to B with a freshly loaded backup (as on next app start).
    let v2 = VanillaBackup::open(&env.backups(), BUILD)
        .unwrap()
        .load()
        .unwrap();
    apply(
        &env.game(),
        BUILD,
        &v2,
        Selection::Robe(&b),
        &env.state(),
        false,
    )
    .unwrap();
    let now = env.game_hashes();
    let scarf = slot("ClothPlayerScarf");
    assert_eq!(
        now[&scarf.dds_rel()],
        original[&scarf.dds_rel()],
        "A's textures are gone"
    );
    assert_ne!(
        now[&slot("ClothPlayerAtlasMask5").dds_rel()],
        original[&slot("ClothPlayerAtlasMask5").dds_rel()]
    );
    apply(
        &env.game(),
        BUILD,
        &v2,
        Selection::Original,
        &env.state(),
        false,
    )
    .unwrap();
    assert_eq!(env.game_hashes(), original);
}

#[test]
fn foreign_changes_block_apply_unless_forced() {
    let env = Env::new();
    let original = env.game_hashes();
    let v = env.backup();
    let robe = env
        .store()
        .add_from_dds(&v, &draft(&env, "R", &[("ClothPlayerAtlasWhite1", 5)]))
        .unwrap();
    // Someone else modded a file.
    let s = slot("NinjaMask");
    env.write(&format!("game/{}", s.dds_rel()), &make_dds(42));
    let snapshot = env.game_hashes();
    let err = apply(
        &env.game(),
        BUILD,
        &v,
        Selection::Robe(&robe),
        &env.state(),
        false,
    )
    .unwrap_err();
    assert!(
        matches!(&err, Error::GameFilesChanged(f) if f == &vec![s.dds_rel()]),
        "{err}"
    );
    assert_eq!(env.game_hashes(), snapshot, "nothing written");
    assert!(matches!(
        installed(&env.game(), &v, None).unwrap(),
        Installed::Unknown(_)
    ));
    // Forced restore repairs it.
    apply(
        &env.game(),
        BUILD,
        &v,
        Selection::Original,
        &env.state(),
        true,
    )
    .unwrap();
    assert_eq!(env.game_hashes(), original);
}

#[test]
fn game_update_requires_new_backup() {
    let env = Env::new();
    let v = env.backup();
    let err = apply(
        &env.game(),
        "test-2",
        &v,
        Selection::Original,
        &env.state(),
        false,
    )
    .unwrap_err();
    assert!(matches!(err, Error::BuildMismatch { .. }));
}

#[test]
fn backup_refused_while_our_robe_is_installed() {
    let env = Env::new();
    let v = env.backup();
    let robe = env
        .store()
        .add_from_dds(&v, &draft(&env, "R", &[("ClothPlayerAtlasRed0", 5)]))
        .unwrap();
    apply(
        &env.game(),
        BUILD,
        &v,
        Selection::Robe(&robe),
        &env.state(),
        false,
    )
    .unwrap();
    let state = State::read(&env.state()).unwrap();
    let other_root = env.p("data/vanilla2");
    let r = VanillaBackup::create(
        &env.game(),
        &other_root,
        BUILD,
        TrustPolicy::AllowUnknownBuild,
        Some(&state),
    );
    assert!(matches!(r, Err(Error::NotVanilla(_))), "{r:?}");
}

#[test]
fn incompatible_textures_are_rejected() {
    let env = Env::new();
    let v = env.backup();
    let store = env.store();
    // Wrong size.
    let mut d = draft(&env, "Bad", &[]);
    let mut small = make_dds(1);
    small.truncate(200);
    d.textures.insert(
        "ClothPlayerAtlasRed0".into(),
        env.write("in/small.dds", &small),
    );
    assert!(matches!(
        store.add_from_dds(&v, &d),
        Err(Error::InvalidRobe(_))
    ));
    // Wrong format (different mask), same size.
    let mut other = make_dds(1);
    other[92] ^= 0xFF;
    d.textures.insert(
        "ClothPlayerAtlasRed0".into(),
        env.write("in/fmt.dds", &other),
    );
    assert!(matches!(
        store.add_from_dds(&v, &d),
        Err(Error::InvalidRobe(_))
    ));
    // Not a .dds / not a DDS.
    d.textures.insert(
        "ClothPlayerAtlasRed0".into(),
        env.write("in/x.png", &make_dds(1)),
    );
    assert!(store.add_from_dds(&v, &d).is_err());
    d.textures.insert(
        "ClothPlayerAtlasRed0".into(),
        env.write("in/y.dds", b"hello"),
    );
    assert!(store.add_from_dds(&v, &d).is_err());
    // Unknown slot / traversal-looking slot id.
    let mut d = draft(&env, "Bad2", &[]);
    d.textures.insert(
        "../../etc/passwd".into(),
        env.write("in/z.dds", &make_dds(1)),
    );
    assert!(matches!(
        store.add_from_dds(&v, &d),
        Err(Error::InvalidRobe(_))
    ));
    // Nothing was added, and no staging folders remain.
    assert!(store.list().0.is_empty());
    assert_eq!(std::fs::read_dir(env.p("data/robes")).unwrap().count(), 0);
}

#[test]
fn preview_and_metadata() {
    let env = Env::new();
    let v = env.backup();
    let store = env.store();
    let mut d = draft(&env, "Pretty", &[("ClothPlayerScarfMask", 3)]);
    d.preview = Some(env.write("in/p.svg", b"<svg onload=alert(1)>"));
    assert!(store.add_from_dds(&v, &d).is_err());
    d.preview = Some(env.write("in/p.png", b"\x89PNG\r\n\x1a\n...."));
    d.description = "Stars\nand more".into();
    let r = store.add_from_dds(&v, &d).unwrap();
    assert_eq!(r.manifest.preview.as_deref(), Some("preview.png"));
    assert!(r.preview_path().unwrap().is_file());
    assert_eq!(r.manifest.author.as_deref(), Some("Tester"));
    // Same name again gets a distinct id.
    d.preview = None;
    assert_eq!(store.add_from_dds(&v, &d).unwrap().id(), "pretty-2");
}

#[test]
fn store_listing_tampering_and_deletion() {
    let env = Env::new();
    let v = env.backup();
    let store = env.store();
    let r = store
        .add_from_dds(&v, &draft(&env, "Keep", &[("ClothPlayerAtlasRed3", 3)]))
        .unwrap();
    let gone = store
        .add_from_dds(&v, &draft(&env, "Gone", &[("ClothPlayerAtlasRed3", 4)]))
        .unwrap();
    // A bundled robe, built the developer way.
    let builtin =
        RobeStore::new(&env.p("app/robes"), &env.p("data/robes"), &env.backups()).unwrap();
    std::fs::create_dir_all(env.p("app/robes")).unwrap();
    std::fs::rename(&r.dir, env.p("app/robes/keep")).unwrap();
    let (list, broken) = builtin.list();
    assert!(broken.is_empty(), "{broken:?}");
    assert_eq!(
        list.iter().map(|r| (r.id(), r.builtin)).collect::<Vec<_>>(),
        vec![("keep", true), ("gone", false)]
    );
    assert!(matches!(store.delete("keep"), Err(Error::Builtin(_))));
    assert!(matches!(
        store.delete("../vanilla"),
        Err(Error::NoSuchRobe(_))
    ));
    assert!(matches!(store.delete("nope"), Err(Error::NoSuchRobe(_))));
    store.delete(gone.id()).unwrap();
    assert!(!gone.dir.exists());
    assert!(
        env.backups().join(BUILD).join("manifest.json").is_file(),
        "backup untouched"
    );

    // Tampered texture → listed as broken, not loadable.
    let keep = store.get("keep").unwrap();
    let tex = keep.texture_path(slot("ClothPlayerAtlasRed3"));
    let mut b = std::fs::read(&tex).unwrap();
    b[200] ^= 1;
    std::fs::write(&tex, b).unwrap();
    let (list, broken) = store.list();
    assert!(list.is_empty());
    assert_eq!(broken.len(), 1);

    // robe.json whose id does not match its folder, or with unknown slots.
    let evil = env.p("data/robes/evil");
    std::fs::create_dir_all(&evil).unwrap();
    std::fs::write(
        evil.join("robe.json"),
        r#"{"format":1,"id":"other","name":"x","textures":{"ClothPlayerScarf":{"sha256":"00"}}}"#,
    )
    .unwrap();
    assert!(matches!(
        robe_manager::Robe::load(&evil, false),
        Err(Error::InvalidRobe(_))
    ));
    std::fs::write(
        evil.join("robe.json"),
        r#"{"format":1,"id":"evil","name":"x","textures":{"../../x":{"sha256":"00"}}}"#,
    )
    .unwrap();
    assert!(matches!(
        robe_manager::Robe::load(&evil, false),
        Err(Error::InvalidRobe(_))
    ));
}

#[test]
fn store_folders_must_not_overlap_backup() {
    let env = Env::new();
    let r = RobeStore::new(&env.p("app/robes"), &env.p("data"), &env.p("data/vanilla"));
    assert!(matches!(r, Err(Error::Path(_))));
    let r = RobeStore::new(&env.p("data/robes"), &env.p("data/robes/user"), &env.p("x"));
    assert!(matches!(r, Err(Error::Path(_))));
}

/// Build a mod folder (`Wads/` layout) from member overrides.
fn mod_folder(env: &Env, name: &str, overrides: &[(&str, Vec<u8>)]) -> PathBuf {
    for w in Wad::ALL {
        let ov = |s: &robe_manager::Slot| {
            overrides
                .iter()
                .find(|(id, _)| *id == s.id)
                .map(|(_, m)| m.clone())
        };
        if SLOTS.iter().any(|s| s.wad == w && ov(s).is_some()) {
            env.write(
                &format!("{name}/Wads/{}", w.file_name()),
                &vanilla_wad(w, ov),
            );
        }
    }
    env.p(name)
}

#[test]
fn import_mod_folder() {
    let env = Env::new();
    let original = env.game_hashes();
    let v = env.backup();
    let store = env.store();
    let red0 = slot("ClothPlayerAtlasRed0");
    let ninja = slot("Ninja");
    let new_red0 = [phyre_header(red0), pixels_of(&make_dds(150)).to_vec()].concat();
    let new_ninja = [phyre_header(ninja), pixels_of(&make_dds(160)).to_vec()].concat();
    let folder = mod_folder(
        &env,
        "Modlike",
        &[(red0.id, new_red0.clone()), (ninja.id, new_ninja.clone())],
    );
    // Loose DDS for a third slot, plus one that duplicates the wad and one that disagrees.
    env.write(
        &format!("Modlike/Textures-bin/{}", slot("ClothPlayerScarfGlow").file),
        &make_dds(170),
    );
    env.write(
        &format!("Modlike/Textures-bin/{}", red0.file),
        &make_dds(150),
    );
    env.write(
        &format!("Modlike/Textures-bin/{}", ninja.file),
        &make_dds(1),
    );
    env.write("Modlike/Textures-bin/SomethingElse.dds", &make_dds(1));
    env.write("Modlike/readme.txt", b"hi");

    let d = RobeDraft {
        name: "Modlike".into(),
        ..Default::default()
    };
    let (robe, warnings) = store.add_from_mod_folder(&v, &folder, &d).unwrap();
    assert_eq!(
        robe.manifest
            .textures
            .keys()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        vec!["ClothPlayerAtlasRed0", "ClothPlayerScarfGlow", "Ninja"]
    );
    assert_eq!(warnings.len(), 2, "{warnings:?}");
    apply(
        &env.game(),
        BUILD,
        &v,
        Selection::Robe(&robe),
        &env.state(),
        false,
    )
    .unwrap();
    // The wad we produce holds exactly the mod's member bytes.
    assert_eq!(wad_member(&env, Wad::Cloth, &red0.member()), new_red0);
    assert_eq!(wad_member(&env, Wad::Ninja, &ninja.member()), new_ninja);
    let gz = std::fs::read(env.game().join(Wad::Ninja.rel_path())).unwrap();
    let ours = wad::Wad::from_gz(&gz).unwrap();
    let theirs = wad::Wad::from_gz(
        &std::fs::read(folder.join("Wads").join(Wad::Ninja.file_name())).unwrap(),
    )
    .unwrap();
    assert_eq!(
        ours.tar, theirs.tar,
        "rebuilt tar is identical to the mod's"
    );
    apply(
        &env.game(),
        BUILD,
        &v,
        Selection::Original,
        &env.state(),
        false,
    )
    .unwrap();
    assert_eq!(env.game_hashes(), original);
}

#[test]
fn import_mod_folder_rejections() {
    let env = Env::new();
    let v = env.backup();
    let store = env.store();
    let d = RobeDraft {
        name: "X".into(),
        ..Default::default()
    };
    // Empty / unchanged folder.
    std::fs::create_dir_all(env.p("empty/Wads")).unwrap();
    assert!(matches!(
        store.add_from_mod_folder(&v, &env.p("empty"), &d),
        Err(Error::InvalidRobe(_))
    ));
    // Modified Phyre header.
    let s = slot("ClothPlayerAtlasWhite2");
    let mut m = vanilla_member(s);
    m[3] ^= 1;
    m[120] ^= 1;
    let f = mod_folder(&env, "hdr", &[(s.id, m)]);
    assert!(matches!(
        store.add_from_mod_folder(&v, &f, &d),
        Err(Error::InvalidRobe(_))
    ));
    // Different member size.
    let mut m = vanilla_member(s);
    m.push(0);
    let f = mod_folder(&env, "size", &[(s.id, m)]);
    assert!(matches!(
        store.add_from_mod_folder(&v, &f, &d),
        Err(Error::InvalidRobe(_))
    ));
    // Garbage wad.
    env.write(
        &format!("junk/Wads/{}", Wad::Cloth.file_name()),
        b"\x1f\x8bnope",
    );
    assert!(store.add_from_mod_folder(&v, &env.p("junk"), &d).is_err());
}

#[test]
fn game_texture_comes_from_the_wad() {
    let env = Env::new();
    env.backup();
    let b = VanillaBackup::open(&env.backups(), BUILD).unwrap();
    let s = slot("Ninja");
    let t = b.game_texture(s).unwrap();
    // Header of the loose .dds, pixels of the wad member (the loose pixels differ in the game).
    assert_eq!(
        &t[..128],
        &std::fs::read(env.game().join(s.dds_rel())).unwrap()[..128]
    );
    assert_eq!(&t[128..], &vanilla_member(s)[96..]);
    // A damaged wad is refused.
    let p = env
        .backups()
        .join(BUILD)
        .join("wads")
        .join(s.wad.file_name());
    let mut gz = std::fs::read(&p).unwrap();
    let n = gz.len();
    gz[n - 9] ^= 1;
    std::fs::write(&p, gz).unwrap();
    assert!(matches!(b.game_texture(s), Err(Error::BackupCorrupt(_))));
}

#[test]
fn texture_from_a_verified_game() {
    let env = Env::new();
    let known = robe_manager::vanilla::manifest_of(&env.game(), BUILD)
        .unwrap()
        .files;
    let s = slot("Ninja");
    let t = robe_manager::vanilla::texture_from_game(&env.game(), s, &known).unwrap();
    // Same as the backup would give: the loose header, the wad pixels.
    env.backup();
    let b = VanillaBackup::open(&env.backups(), BUILD).unwrap();
    assert_eq!(t, b.game_texture(s).unwrap());
    // A changed file (another mod) is not used.
    env.write(&format!("game/{}", s.wrapped_rel()), &[1u8; 300]);
    assert!(robe_manager::vanilla::texture_from_game(&env.game(), s, &known).is_none());
}
