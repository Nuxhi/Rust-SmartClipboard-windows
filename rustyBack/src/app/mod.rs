//! Les fonctionnalités de l'application, une par fichier.
//! (`mod.rs` est l'équivalent du `__init__.py` de Python.)

pub mod canvas;
pub mod clipboard;
pub mod clipboard_manager;
pub mod gdi;
pub mod history;
pub mod hud;
pub mod keyboard;
pub mod launcher;
pub mod menu;
pub mod protocol;
pub mod queue;
pub mod source;
pub mod storage;
pub mod tray;

/// Convertit un texte Rust (UTF-8) vers le format attendu par Windows
/// (UTF-16 terminé par un zéro).
pub fn to_wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}
