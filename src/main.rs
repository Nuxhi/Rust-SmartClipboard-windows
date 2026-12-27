//! rusty.exe : tout le programme, dans un seul fichier.
//!
//! Le code est séparé en deux dossiers, `rustyBack` et `rustyFront`. Ici, on
//! choisit seulement lequel démarrer.
//!
//! L'interface s'ouvre comme une deuxième copie de rusty.exe : la fermer rend
//! toute sa mémoire, et si elle ralentit, le clavier n'est pas touché.

// Pas de console noire en version release (elle reste visible en debug).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use rusty_back::launcher::{BACKGROUND, INTERFACE};

fn main() {
    let mode = std::env::args().nth(1).unwrap_or_default();
    if mode == INTERFACE {
        rusty_front::run();
    } else {
        // Double-clic : on ouvre aussi l'interface. Démarrage de Windows : non.
        rusty_back::run(mode != BACKGROUND);
    }
}
