//! Developer tool: render the icon of each robe package in a folder, and its scarf for both colours
//! when it replaces the scarf.
//! Usage: cargo run -p robe_manager --example render_icons -- <robes dir> <out dir>
fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.len() != 3 {
        eprintln!("usage: render_icons <robes dir> <out dir>");
        std::process::exit(2);
    }
    std::fs::create_dir_all(&a[2]).unwrap();
    for e in std::fs::read_dir(&a[1]).unwrap().flatten() {
        match robe_manager::Robe::load(&e.path(), false) {
            Ok(r) => {
                let out = std::path::Path::new(&a[2]).join(format!("{}.png", r.id()));
                std::fs::write(&out, robe_manager::icon::render_robe_icon(&r)).unwrap();
                println!("{}", out.display());
                for (white, c) in [(false, "red"), (true, "white")] {
                    if let Some(png) = robe_manager::icon::render_robe_scarf_for(&r, white) {
                        let out =
                            std::path::Path::new(&a[2]).join(format!("{}-scarf-{c}.png", r.id()));
                        std::fs::write(&out, png).unwrap();
                        println!("{}", out.display());
                    }
                }
            }
            Err(err) => eprintln!("{}: {err}", e.path().display()),
        }
    }
}
