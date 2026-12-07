//! Developer tool: package a Galaxy-layout mod folder as a bundled robe.
//! Reads the game (read-only) to take a temporary vanilla backup, then writes `<out>/<id>/`.
//! Usage: cargo run -p robe_manager --example build_galaxy -- <game dir> <build id> <mod folder> <out dir> <id> <name> [author]
fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.len() < 7 {
        eprintln!(
            "usage: build_galaxy <game dir> <build id> <mod folder> <out dir> <id> <name> [author]"
        );
        std::process::exit(2);
    }
    let p = std::path::Path::new;
    let tmp = tempfile::TempDir::new().unwrap();
    let run = || -> Result<(), robe_manager::Error> {
        let v = robe_manager::VanillaBackup::create(
            p(&a[1]),
            &tmp.path().join("vanilla"),
            &a[2],
            robe_manager::TrustPolicy::KnownBuildsOnly,
            None,
        )?
        .load()?;
        let store = robe_manager::RobeStore::new(
            p(&a[4]),
            &tmp.path().join("user"),
            &tmp.path().join("vanilla"),
        )?;
        let draft = robe_manager::RobeDraft {
            name: a[6].clone(),
            author: a.get(7).cloned().unwrap_or_default(),
            ..Default::default()
        };
        let (robe, warnings) = store.build_builtin_from_mod_folder(&v, p(&a[3]), &a[5], &draft)?;
        for w in warnings {
            eprintln!("warning: {w}");
        }
        println!(
            "{} ({} textures) -> {}",
            robe.manifest.name,
            robe.manifest.textures.len(),
            robe.dir.display()
        );
        Ok(())
    };
    if let Err(e) = run() {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}
