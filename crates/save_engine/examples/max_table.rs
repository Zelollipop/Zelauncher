//! Prints the maximum scarf length at each level start for generated saves.
use save_engine::{Level, RobeColor, max_scarf};

fn main() {
    for level in Level::all() {
        println!(
            "{:2} {:15} red {:2}  white {:2}",
            level.get(),
            level.name(),
            max_scarf(level, RobeColor::Red).get(),
            max_scarf(level, RobeColor::White).get()
        );
    }
}
