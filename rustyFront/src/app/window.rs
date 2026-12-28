//! Ce que Slint ne sait pas demander à Windows pour notre fenêtre.

use slint::winit_030::{WinitWindowAccessor, winit::platform::windows::*};

/// La fenêtre n'a pas de cadre : on demande à Windows 11 d'arrondir ses coins
/// et d'ajouter l'ombre. Windows 10 ignore l'arrondi.
///
/// La vraie fenêtre n'est créée qu'une fois la boucle d'événements lancée. Il
/// faut donc l'attendre : demandé trop tôt, l'arrondi est ignoré sans erreur.
pub async fn round_corners(window: &slint::Window) {
    if let Ok(window) = window.winit_window().await {
        window.set_corner_preference(CornerPreference::Round);
        window.set_undecorated_shadow(true);
    }
}

/// Affiche la fenêtre devant les autres, même si elle était réduite.
pub fn bring_to_front(window: &slint::Window) {
    window.set_minimized(false);
    window.with_winit_window(|window| window.focus_window());
}
