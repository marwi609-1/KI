//! Meldet dem Spiel, welche Musikstücke und Töne da sind.
//!
//! `content/music/` und `content/sounds/` liegen nicht im öffentlichen Repo. Ohne diese Listen
//! würde das Spiel nach fehlenden Dateien fragen, und jede Anfrage stünde als Fehler in der
//! Konsole.

use std::path::Path;

fn main() {
    list("../../content/music", "MTB3D_MUSIC");
    list("../../content/sounds", "MTB3D_SOUNDS");
    println!("cargo:rerun-if-changed=build.rs");
}

/// Schreibt die Namen aller MP3s eines Ordners in eine Umgebungsvariable für `env!`.
fn list(folder: &str, variable: &str) {
    let folder = Path::new(folder);
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| path.extension().is_some_and(|e| e == "mp3"))
        .filter_map(|path| Some(path.file_stem()?.to_str()?.to_owned()))
        .collect();
    names.sort();
    println!("cargo:rustc-env={variable}={}", names.join(","));
    // Gibt es den Ordner noch nicht, fällt er im übergeordneten auf.
    let watched = if folder.exists() {
        folder
    } else {
        Path::new("../../content")
    };
    println!("cargo:rerun-if-changed={}", watched.display());
}
