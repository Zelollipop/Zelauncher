//! Developer tool: package a mod folder as a bundled robe, compressed for shipping.
//! Reads the game (read-only) to take a temporary vanilla backup, or uses an existing backup when
//! the first argument is a backup root (`<data dir>/vanilla`, holding `<build id>/manifest.json`),
//! for a game that has a robe installed. Then writes
//! `<out>/<id>/robe.json` and `<out>/<id>/textures/<slot>.dds.lzma` (see `robe_manager::bundled`).
//! Usage: cargo run --release -p robe_manager --example build_robe -- <game dir | backup root> <build id> <mod folder> <out dir> <id> <name> [author]
use std::path::Path;

fn pack(data: &[u8]) -> Vec<u8> {
    use std::io::Write;
    let mut opts = lzma_rust2::LzmaOptions::with_preset(9);
    opts.dict_size = opts.dict_size.min(64 << 20);
    let mut w =
        lzma_rust2::LzmaWriter::new_use_header(Vec::new(), &opts, Some(data.len() as u64)).unwrap();
    w.write_all(data).unwrap();
    w.finish().unwrap()
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.len() < 7 {
        eprintln!(
            "usage: build_robe <game dir | backup root> <build id> <mod folder> <out dir> <id> <name> [author]"
        );
        std::process::exit(2);
    }
    let p = Path::new;
    let tmp = tempfile::TempDir::new().unwrap();
    let run = || -> Result<(), robe_manager::Error> {
        let backup = if p(&a[1]).join(&a[2]).join("manifest.json").is_file() {
            robe_manager::VanillaBackup::open(p(&a[1]), &a[2])?
        } else {
            robe_manager::VanillaBackup::create(
                p(&a[1]),
                &tmp.path().join("vanilla"),
                &a[2],
                robe_manager::TrustPolicy::KnownBuildsOnly,
                None,
            )?
        };
        let v = backup.load()?;
        let store = robe_manager::RobeStore::new(
            &tmp.path().join("raw"),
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
        let out = p(&a[4]).join(robe.id());
        if out.exists() {
            return Err(robe_manager::Error::RobeExists(out.display().to_string()));
        }
        std::fs::create_dir_all(out.join("textures")).unwrap();
        let mut total = 0;
        for s in robe.slots() {
            let raw = std::fs::read(robe.texture_path(s)).unwrap();
            let packed = pack(&raw);
            assert_eq!(robe_manager::bundled::unpack(&packed).unwrap(), raw);
            total += packed.len();
            std::fs::write(robe_manager::bundled::packed_texture(&out, s.id), packed).unwrap();
        }
        std::fs::copy(robe.dir.join("robe.json"), out.join("robe.json")).unwrap();
        println!(
            "{} ({} textures, {:.1} MB packed) -> {}",
            robe.manifest.name,
            robe.manifest.textures.len(),
            total as f64 / 1e6,
            out.display()
        );
        Ok(())
    };
    if let Err(e) = run() {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}
