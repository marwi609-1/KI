//! Bindet alle Strecken aus `content/tracks/*.json` in die Crate ein (`track::BUILTIN`).
//! Eine neue Strecke braucht damit keine Codeänderung: Datei ablegen, neu bauen.

use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    let dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../content/tracks");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut ids: Vec<String> = fs::read_dir(&dir)
        .expect("content/tracks/ lesbar")
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .filter_map(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned()))
        .collect();
    ids.sort();
    let mut code = String::from("&[\n");
    for id in &ids {
        let path = dir.join(format!("{id}.json"));
        println!("cargo:rerun-if-changed={}", path.display());
        code += &format!(
            "    ({id:?}, include_str!({:?})),\n",
            path.display().to_string()
        );
    }
    code += "]\n";
    let out = PathBuf::from(env::var("OUT_DIR").unwrap()).join("builtin_tracks.rs");
    fs::write(out, code).expect("builtin_tracks.rs schreibbar");
}
