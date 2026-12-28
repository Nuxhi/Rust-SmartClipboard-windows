//! Les fonctionnalités de l'interface, une par fichier.

pub mod color;
pub mod dates;
pub mod kind;
pub mod link;
pub mod store;
pub mod window;

// Les messages échangés avec le presse-papiers sont décrits dans rustyBack.
pub use rusty_back::protocol;

/// Convertit un texte au format attendu par Windows (UTF-16 terminé par un zéro).
pub fn to_wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}
