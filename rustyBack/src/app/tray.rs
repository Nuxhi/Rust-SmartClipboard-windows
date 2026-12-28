//! L'icône à côté de l'horloge et le contenu de son menu (remplace `pystray`).

use std::mem::{size_of, zeroed};
use std::ptr::null;

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use super::canvas::{Canvas, Shape};
use super::clipboard_manager::Snapshot;
use super::menu::{self, Entry, Item, Left, Right};
use super::queue::PasteOrder;

const ICON_ID: u32 = 1;
const ICON_SIZE: usize = 32;

/// Ce que l'utilisateur a choisi dans le menu.
#[derive(Clone, Copy)]
pub enum Command {
    OpenFront,
    Toggle,
    ToggleHud,
    SetOrder(PasteOrder),
    Clear,
    Quit,
}

// Numéros des lignes du menu.
const ID_TOGGLE: usize = 1;
const ID_OLDEST_FIRST: usize = 2;
const ID_NEWEST_FIRST: usize = 3;
const ID_CLEAR: usize = 4;
const ID_QUIT: usize = 5;
const ID_OPEN: usize = 6;
const ID_HUD: usize = 7;

/// Ajoute l'icône. Windows enverra `message` à notre fenêtre quand on clique dessus.
pub fn add(hwnd: HWND, message: u32, state: &Snapshot) {
    notify(NIM_ADD, hwnd, message, state);
}

/// Met à jour la couleur et l'info-bulle.
pub fn update(hwnd: HWND, message: u32, state: &Snapshot) {
    notify(NIM_MODIFY, hwnd, message, state);
}

pub fn remove(hwnd: HWND) {
    let data = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: ICON_ID,
        ..unsafe { zeroed() }
    };
    unsafe { Shell_NotifyIconW(NIM_DELETE, &data) };
}

fn notify(action: NOTIFY_ICON_MESSAGE, hwnd: HWND, message: u32, state: &Snapshot) {
    let icon = create_icon(state);
    let mut data = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: ICON_ID,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
        uCallbackMessage: message,
        hIcon: icon,
        ..unsafe { zeroed() }
    };

    let tip = if state.enabled {
        let order = match state.order {
            PasteOrder::OldestFirst => "1 2 3",
            PasteOrder::NewestFirst => "3 2 1",
        };
        format!("rustyClipboad ({order}) - {} en attente", state.count)
    } else {
        "rustyClipboad - désactivé".to_string()
    };
    // Le reste de szTip est déjà à zéro : le texte est donc bien terminé.
    for (target, unit) in data.szTip.iter_mut().take(127).zip(tip.encode_utf16()) {
        *target = unit;
    }

    unsafe {
        Shell_NotifyIconW(action, &data);
        // Windows en a fait une copie, on peut libérer la nôtre.
        DestroyIcon(icon);
    }
}

/// La couleur associée à chaque ordre, dans l'icône et dans le menu.
fn order_color(order: PasteOrder) -> u32 {
    match order {
        PasteOrder::OldestFirst => 0xFF28_78C8, // bleu
        PasteOrder::NewestFirst => 0xFFE0_7820, // orange
    }
}

/// Dessine l'icône : une feuille avec trois lignes, grise si l'app est désactivée.
fn create_icon(state: &Snapshot) -> HICON {
    const WHITE: u32 = 0xFFFF_FFFF;
    let color = if state.enabled {
        order_color(state.order)
    } else {
        0xFF80_8080
    };

    let mut pixels = [0u32; ICON_SIZE * ICON_SIZE];
    let mut canvas = Canvas {
        pixels: &mut pixels,
        width: ICON_SIZE,
    };
    let mut fill = |x: f32, y: f32, width: f32, height: f32, radius: f32, color: u32| {
        let shape = Shape {
            x,
            y,
            width,
            height,
            radius,
        };
        canvas.fill(shape, color);
    };
    fill(3.0, 4.0, 26.0, 27.0, 6.0, color); // la feuille
    fill(10.0, 1.0, 12.0, 7.0, 3.0, color); // la pince
    fill(13.0, 3.0, 6.0, 3.0, 1.5, WHITE);
    for y in [11.0, 17.0, 23.0] {
        fill(9.0, y, 14.0, 3.0, 1.5, WHITE); // les lignes
    }

    // Masque de transparence, inutilisé avec des pixels 32 bits mais obligatoire.
    let mask = [0u8; ICON_SIZE * ICON_SIZE / 8];
    unsafe {
        CreateIcon(
            GetModuleHandleW(null()),
            ICON_SIZE as i32,
            ICON_SIZE as i32,
            1,
            32,
            mask.as_ptr(),
            pixels.as_ptr().cast(),
        )
    }
}

/// Ouvre le menu. Le choix arrivera à `hwnd` dans `message` (voir `command`).
pub fn show_menu(hwnd: HWND, message: u32, state: &Snapshot, hud_visible: bool) {
    let order_item = |id, label, order| {
        Entry::Item(Item {
            id,
            label,
            left: Left::Radio((state.order == order).then(|| order_color(order))),
            right: Right::Nothing,
            enabled: true,
        })
    };
    let entries = vec![
        Entry::Item(Item {
            id: ID_OPEN,
            label: "Ouvrir l'interface",
            left: Left::Icon('\u{E8A7}'), // fenêtre qui s'ouvre
            right: Right::Nothing,
            enabled: true,
        }),
        Entry::Item(Item {
            id: ID_TOGGLE,
            label: "Activé",
            left: Left::Icon('\u{E7E8}'), // bouton marche/arrêt
            right: Right::Switch(state.enabled),
            enabled: true,
        }),
        Entry::Item(Item {
            id: ID_HUD,
            label: "Afficher le HUD",
            left: Left::Icon('\u{E7B3}'), // œil
            right: Right::Switch(hud_visible),
            enabled: true,
        }),
        Entry::Separator,
        order_item(
            ID_OLDEST_FIRST,
            "Coller dans l'ordre 1 2 3",
            PasteOrder::OldestFirst,
        ),
        order_item(
            ID_NEWEST_FIRST,
            "Coller dans l'ordre 3 2 1",
            PasteOrder::NewestFirst,
        ),
        Entry::Separator,
        Entry::Item(Item {
            id: ID_CLEAR,
            label: "Vider la liste",
            left: Left::Icon('\u{E74D}'), // corbeille
            right: Right::Text(state.count.to_string()),
            enabled: state.count > 0,
        }),
        Entry::Item(Item {
            id: ID_QUIT,
            label: "Quitter",
            left: Left::Icon('\u{E711}'), // croix
            right: Right::Nothing,
            enabled: true,
        }),
    ];
    menu::show(hwnd, message, entries);
}

/// L'action correspondant à la ligne choisie dans le menu.
pub fn command(id: usize) -> Option<Command> {
    match id {
        ID_OPEN => Some(Command::OpenFront),
        ID_TOGGLE => Some(Command::Toggle),
        ID_HUD => Some(Command::ToggleHud),
        ID_OLDEST_FIRST => Some(Command::SetOrder(PasteOrder::OldestFirst)),
        ID_NEWEST_FIRST => Some(Command::SetOrder(PasteOrder::NewestFirst)),
        ID_CLEAR => Some(Command::Clear),
        ID_QUIT => Some(Command::Quit),
        _ => None,
    }
}
