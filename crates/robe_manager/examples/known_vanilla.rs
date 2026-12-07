//! Read-only developer tool: print the known-vanilla file hashes of an installed game.
//! Usage: cargo run -p robe_manager --example known_vanilla -- <game dir> <build id> > known_vanilla/<build>.json
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let [_, dir, build] = args.as_slice() else {
        eprintln!("usage: known_vanilla <game dir> <build id>");
        std::process::exit(2);
    };
    match robe_manager::vanilla::manifest_of(std::path::Path::new(dir), build) {
        Ok(m) => println!("{}", serde_json::to_string_pretty(&m.files).unwrap()),
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    }
}
