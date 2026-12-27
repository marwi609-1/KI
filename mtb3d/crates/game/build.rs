//! Meldet dem Spiel, welche Musikstücke da sind.
//!
//! `content/music/` liegt nicht im öffentlichen Repo. Ohne diese Liste würde das Spiel nach
//! fehlenden Dateien fragen, und jede Anfrage stünde als Fehler in der Konsole.

use std::path::Path;

fn main() {
    let folder = Path::new("../../content/music");
    let mut pieces: Vec<String> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| path.extension().is_some_and(|e| e == "mp3"))
        .filter_map(|path| Some(path.file_stem()?.to_str()?.to_owned()))
        .collect();
    pieces.sort();
    println!("cargo:rustc-env=MTB3D_MUSIC={}", pieces.join(","));
    // Gibt es den Ordner noch nicht, fällt er im übergeordneten auf.
    let watched = if folder.exists() {
        folder
    } else {
        Path::new("../../content")
    };
    println!("cargo:rerun-if-changed={}", watched.display());
    println!("cargo:rerun-if-changed=build.rs");
}
