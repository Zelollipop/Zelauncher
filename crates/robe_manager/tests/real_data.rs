//! Read-only checks against a real Journey install and the two bundled mod folders.
//! Run with: `cargo test -p robe_manager --test real_data -- --ignored`
//! Paths: `ZL_JOURNEY_DIR` (default: native Steam location); the mods are read from
//! `../Zelo_Nebula` and `../Zelo_Pink` next to the workspace.
//! Nothing is written to the game folder: backups go to a temp dir, robes are built in memory.

use std::path::PathBuf;

use robe_manager::robe::{Verdict, inspect_mod_folder};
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

fn mod_dir(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .join(name)
}

#[test]
#[ignore = "needs a local Journey install (build 5289039) and the Zelo_Nebula / Zelo_Pink folders"]
fn real_backup_and_mod_parity() {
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
    for (name, textures) in [("Zelo_Nebula", 16), ("Zelo_Pink", 17)] {
        let folder = mod_dir(name);
        // Every loose texture is read and agrees with the wads (no conflicts, nothing refused).
        let ins = inspect_mod_folder(&v, &folder);
        assert!(ins.errors().is_empty(), "{name}: {:#?}", ins.errors());
        assert!(ins.warnings().is_empty(), "{name}: {:#?}", ins.warnings());
        let loose = ins
            .findings
            .iter()
            .filter(|f| f.file.ends_with(".dds"))
            .count();
        assert!(
            loose >= 15,
            "{name}: loose textures were not read ({loose})"
        );
        assert!(
            ins.findings
                .iter()
                .all(|f| matches!(f.verdict, Verdict::Used | Verdict::Unchanged))
        );

        let d = RobeDraft {
            name: name.into(),
            ..Default::default()
        };
        let (robe, warnings) = store.add_from_mod_folder(&v, &folder, &d).unwrap();
        assert!(warnings.is_empty(), "{warnings:#?}");
        assert_eq!(robe.manifest.textures.len(), textures, "{name}");
        // The tars rebuilt from the import are byte-identical to the mod's own wads.
        let built = apply::build(&v, Selection::Robe(&robe)).unwrap();
        for w in Wad::ALL {
            let ours = wad::Wad::from_gz(&built[&w.rel_path()]).unwrap();
            let theirs =
                wad::Wad::from_gz(&std::fs::read(folder.join("Wads").join(w.file_name())).unwrap())
                    .unwrap();
            assert!(
                ours.tar == theirs.tar,
                "{name}/{}: rebuilt archive differs from the mod's",
                w.file_name()
            );
        }
    }
}
