//! `tori-fixtures <new folder> [number of files]`: make a tree to try Tori on.

use std::path::Path;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(root) = args.first().map(Path::new) else {
        eprintln!("usage: tori-fixtures <new folder> [number of files]");
        std::process::exit(2);
    };
    if root.exists() {
        eprintln!("{} already exists; give a new folder", root.display());
        std::process::exit(2);
    }
    if let Err(e) = std::fs::create_dir_all(root) {
        eprintln!("cannot create {}: {e}", root.display());
        std::process::exit(2);
    }
    match args.get(1).and_then(|n| n.parse().ok()) {
        Some(count) => tori_fixtures::large(root, count),
        None => tori_fixtures::awkward(root),
    }
}
