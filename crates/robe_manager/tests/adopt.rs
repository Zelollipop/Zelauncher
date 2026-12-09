//! Keeping a robe mod installed by hand before Zelauncher (`adopt`), on a synthetic game folder.

mod common;

use common::*;
use robe_manager::adopt;
use robe_manager::slots::Wad;
use robe_manager::{Error, RobeDraft, Selection, TrustPolicy, VanillaBackup, apply, wad};

/// What robe mods do: replace a wad and some loose `.dds`, but not the loose `.dds.D3D11x64`.
fn install_hand_mod(env: &Env) -> (Vec<u8>, Vec<u8>) {
    let atlas = slot("ClothPlayerAtlasWhite1");
    let scarf = slot("ClothPlayerScarf");
    let modded_atlas = [phyre_header(atlas), pixels_of(&make_dds(11)).to_vec()].concat();
    env.write(
        &format!("game/{}", atlas.wad.rel_path()),
        &vanilla_wad(atlas.wad, |s| (s == atlas).then(|| modded_atlas.clone())),
    );
    let modded_scarf = make_dds(33);
    env.write(&format!("game/{}", scarf.dds_rel()), &modded_scarf);
    (modded_atlas, modded_scarf)
}

/// What Steam's "Verify integrity of game files" does.
fn verify_game(env: &Env) {
    let fresh = Env::new();
    for w in Wad::ALL {
        std::fs::copy(
            fresh.game().join(w.rel_path()),
            env.game().join(w.rel_path()),
        )
        .unwrap();
    }
    for s in robe_manager::SLOTS.iter() {
        std::fs::copy(fresh.game().join(s.dds_rel()), env.game().join(s.dds_rel())).unwrap();
    }
}

#[test]
fn a_hand_installed_robe_is_kept_through_verify() {
    let env = Env::new();
    let (modded_atlas, modded_scarf) = install_hand_mod(&env);
    let game_before = env.game_hashes();

    // The backup refuses the modded game, with its own error.
    let r = VanillaBackup::create(
        &env.game(),
        &env.backups(),
        BUILD,
        TrustPolicy::AllowUnknownBuild,
        None,
    );
    assert!(matches!(r, Err(Error::ForeignRobe(_))), "{r:?}");

    // 1. Copy the installed robe out (read-only on the game). Never overwritten.
    let root = env.p("data/adopt");
    let cap = adopt::capture(&env.game(), &root, BUILD).unwrap();
    assert_eq!(
        env.game_hashes(),
        game_before,
        "capture must not touch the game"
    );
    assert!(matches!(
        adopt::capture(&env.game(), &root, BUILD),
        Err(Error::CaptureExists(_))
    ));
    assert!(adopt::pending(&root, BUILD).unwrap().is_ok());
    assert!(adopt::pending(&root, "other-build").is_none());

    // 2. Steam restores the original files; 3. the backup is taken and the copy read back.
    verify_game(&env);
    let vanilla = env.backup();
    let ins = cap.inspect(&vanilla).unwrap();
    let atlas = slot("ClothPlayerAtlasWhite1");
    let scarf = slot("ClothPlayerScarf");
    assert_eq!(ins.pixels.len(), 2, "{:?}", ins.findings);
    assert_eq!(ins.pixels[atlas.id], modded_atlas[96..]);
    assert_eq!(ins.pixels[scarf.id], pixels_of(&modded_scarf));

    // It becomes an ordinary robe, and installing it gives the game its robe back.
    let store = env.store();
    let draft = RobeDraft {
        name: "My robe".into(),
        ..Default::default()
    };
    let robe = store
        .add_from_pixels(&vanilla, &draft, &ins.clone().usable(&cap.dir).unwrap())
        .unwrap();
    apply(
        &env.game(),
        BUILD,
        &vanilla,
        Selection::Robe(&robe),
        &env.state(),
        false,
    )
    .unwrap();
    let gz = std::fs::read(env.game().join(atlas.wad.rel_path())).unwrap();
    let w = wad::Wad::from_gz(&gz).unwrap();
    assert_eq!(w.data(&atlas.member()).unwrap(), modded_atlas.as_slice());

    cap.discard().unwrap();
    assert!(adopt::pending(&root, BUILD).is_none());
}

#[test]
fn a_damaged_capture_is_refused() {
    let env = Env::new();
    install_hand_mod(&env);
    let root = env.p("data/adopt");
    let cap = adopt::capture(&env.game(), &root, BUILD).unwrap();
    let wad_rel = slot("ClothPlayerAtlasWhite1").wad.rel_path();
    std::fs::write(cap.dir.join(&wad_rel), b"not a wad").unwrap();
    verify_game(&env);
    let vanilla = env.backup();
    assert!(matches!(cap.inspect(&vanilla), Err(Error::InvalidRobe(_))));

    // A manifest naming a file outside the robe files is refused when opened.
    let m = cap.dir.join("capture.json");
    let text = std::fs::read_to_string(&m)
        .unwrap()
        .replace(&wad_rel, "../../outside.txt");
    std::fs::write(&m, text).unwrap();
    assert!(adopt::pending(&root, BUILD).unwrap().is_err());
}

#[test]
fn hostile_build_ids_are_refused() {
    let env = Env::new();
    for bad in ["..", "a/b", "", "x\\y"] {
        assert!(adopt::capture(&env.game(), &env.p("data/adopt"), bad).is_err());
    }
}
