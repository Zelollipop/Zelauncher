//! Read-only checks against a real Journey install and the Galaxy reference mod.
//! Run with: `cargo test -p robe_manager --test real_data -- --ignored`
//! Paths: `ZL_JOURNEY_DIR` (default: native Steam location), `ZL_GALAXY_DIR` (default: ../Galaxy).
//! Nothing is written to the game folder: backups go to a temp dir, robes are built in memory.

use std::path::PathBuf;

use robe_manager::slots::Wad;
use robe_manager::{RobeDraft, RobeStore, Selection, TrustPolicy, VanillaBackup, apply, wad};

fn journey() -> PathBuf {
    std::env::var_os("ZL_JOURNEY_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap())
                .join(".local/share/Steam/steamapps/common/Journey")
        })
}

fn galaxy() -> PathBuf {
    std::env::var_os("ZL_GALAXY_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../Galaxy"))
}

#[test]
#[ignore = "needs a local Journey install (build 5289039) and the Galaxy folder"]
fn real_backup_and_galaxy_parity() {
    let game = journey();
    let tmp = tempfile::TempDir::new().unwrap();
    let backup = VanillaBackup::create(
        &game,
        &tmp.path().join("vanilla"),
        "5289039",
        TrustPolicy::KnownBuildsOnly,
        None,
    )
    .expect("installed game matches the known vanilla hashes");
    let v = backup.load().unwrap();

    // Restoring vanilla reproduces every original file (checked inside build()).
    apply::build(&v, Selection::Original).unwrap();

    let store = RobeStore::new(
        &tmp.path().join("builtin"),
        &tmp.path().join("user"),
        &tmp.path().join("vanilla"),
    )
    .unwrap();
    let d = RobeDraft {
        name: "Galaxy".into(),
        ..Default::default()
    };
    let (robe, warnings) = store.add_from_mod_folder(&v, &galaxy(), &d).unwrap();
    eprintln!(
        "galaxy: {} textures, warnings: {warnings:#?}",
        robe.manifest.textures.len()
    );
    let built = apply::build(&v, Selection::Robe(&robe)).unwrap();
    for w in Wad::ALL {
        let ours = wad::Wad::from_gz(&built[&w.rel_path()]).unwrap();
        let theirs =
            wad::Wad::from_gz(&std::fs::read(galaxy().join("Wads").join(w.file_name())).unwrap())
                .unwrap();
        assert!(
            ours.tar == theirs.tar,
            "{}: rebuilt archive differs from Galaxy's",
            w.file_name()
        );
    }
}
