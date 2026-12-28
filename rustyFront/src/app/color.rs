//! La couleur « Neutre », retenue par l'interface.
//!
//! rustyBack enregistre seulement « violet ou non ». La troisième couleur ne
//! concerne que l'apparence : l'interface la retient elle-même, avec un fichier
//! vide `%APPDATA%\rustyClipboad\neutre`, présent si cette couleur est choisie.

use std::fs;
use std::path::PathBuf;

/// La position de chaque couleur dans la liste des paramètres.
pub const VIOLET: i32 = 1;
pub const NEUTRAL: i32 = 2;

fn path() -> Option<PathBuf> {
    let folder = PathBuf::from(std::env::var_os("APPDATA")?).join("rustyClipboad");
    fs::create_dir_all(&folder).ok()?;
    Some(folder.join("neutre"))
}

/// La couleur à afficher, à partir de ce que rustyBack a enregistré.
pub fn load(violet: bool) -> i32 {
    if path().is_some_and(|path| path.exists()) {
        NEUTRAL
    } else {
        violet.into()
    }
}

pub fn save(color: i32) {
    let Some(path) = path() else { return };
    if color == NEUTRAL {
        let _ = fs::write(path, []);
    } else {
        let _ = fs::remove_file(path);
    }
}
