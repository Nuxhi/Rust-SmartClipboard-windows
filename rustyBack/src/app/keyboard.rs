//! Détecter Ctrl+V et Ctrl+Shift+V partout dans Windows, et simuler un Ctrl+V
//! (remplace le module `keyboard` de Python).
//!
//! Ctrl+C n'est pas surveillé ici : Windows nous prévient lui-même quand le
//! presse-papiers change (voir `clipboard::listen`).

use std::cell::Cell;
use std::mem::size_of;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const KEY_V: u16 = b'V' as u16;

/// Touche qui n'existe sur aucun clavier et ne fait rien. Sans elle, Windows
/// verrait "Ctrl+Shift" seuls, un raccourci qui peut changer la langue du clavier.
const KEY_NONE: u16 = 0xE8;

/// Signature des touches que nous simulons, pour ne pas les intercepter.
const OUR_SIGNATURE: usize = 0x5275_7374;

/// Deux appuis plus rapprochés que ça, sans relâchement, viennent d'une touche
/// maintenue (le délai de répétition de Windows est d'une seconde au maximum).
const REPEAT_DELAY_MS: u32 = 1100;

pub enum Shortcut {
    Paste,
    PasteAll,
}

/// Ce qu'il faut faire de la touche après l'avoir analysée.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum KeyDecision {
    /// On n'intervient pas du tout.
    Ignore,
    /// Laisser passer cet appui, mais bloquer sa répétition si la touche reste
    /// enfoncée (sinon un appui un peu long viderait toute la liste).
    PassOnce,
    /// L'application visée ne verra pas cette touche.
    Block,
}

type Handler = fn(Shortcut) -> KeyDecision;

/// L'appui en cours sur la touche V.
#[derive(Clone, Copy)]
struct Press {
    decision: KeyDecision,
    time: u32,
}

thread_local! {
    static HANDLER: Cell<Option<Handler>> = const { Cell::new(None) };
    static HOOK: Cell<HHOOK> = const { Cell::new(null_mut()) };
    static PRESS: Cell<Option<Press>> = const { Cell::new(None) };
}

/// Commence à surveiller le clavier ; `handler` est appelé à chaque raccourci.
pub fn install(handler: Handler) -> bool {
    HANDLER.set(Some(handler));
    let hook = unsafe {
        SetWindowsHookExW(
            WH_KEYBOARD_LL,
            Some(keyboard_hook),
            GetModuleHandleW(null()),
            0,
        )
    };
    HOOK.set(hook);
    !hook.is_null()
}

pub fn uninstall() {
    let hook = HOOK.replace(null_mut());
    if !hook.is_null() {
        unsafe { UnhookWindowsHookEx(hook) };
    }
}

/// Ctrl+Alt+H, pour afficher ou cacher le HUD : `hwnd` recevra `WM_HOTKEY`.
/// Windows s'en occupe seul, sans passer par `keyboard_hook`.
///
/// Si un autre programme a déjà pris ce raccourci, il reste le menu de l'icône.
pub fn register_hud_shortcut(hwnd: HWND) {
    let keys = MOD_CONTROL | MOD_ALT | MOD_NOREPEAT;
    unsafe { RegisterHotKey(hwnd, 1, keys, u32::from(b'H')) };
}

/// Appelée par Windows à chaque touche. Elle doit rester très rapide : toutes
/// les touches autres que V ressortent immédiatement.
unsafe extern "system" fn keyboard_hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        // Windows garantit que `lparam` pointe vers cette structure.
        let key = unsafe { &*(lparam as *const KBDLLHOOKSTRUCT) };
        if key.vkCode == u32::from(KEY_V)
            && key.dwExtraInfo != OUR_SIGNATURE
            && should_block(wparam as u32, key.time)
        {
            return 1;
        }
    }
    unsafe { CallNextHookEx(null_mut(), code, wparam, lparam) }
}

fn should_block(message: u32, time: u32) -> bool {
    if message != WM_KEYDOWN && message != WM_SYSKEYDOWN {
        // Touche relâchée : à bloquer seulement si l'appui l'était aussi.
        let press = PRESS.take();
        return press.is_some_and(|p| p.decision == KeyDecision::Block);
    }

    // Touche maintenue enfoncée ?
    if let Some(press) = PRESS.get()
        && time.wrapping_sub(press.time) < REPEAT_DELAY_MS
    {
        PRESS.set(Some(Press { time, ..press }));
        return press.decision != KeyDecision::Ignore;
    }

    let decision = match (current_shortcut(), HANDLER.get()) {
        (Some(shortcut), Some(handler)) => handler(shortcut),
        _ => KeyDecision::Ignore,
    };
    PRESS.set(Some(Press { decision, time }));
    decision == KeyDecision::Block
}

fn is_down(key: u16) -> bool {
    // Le bit de poids fort (donc le signe) indique que la touche est enfoncée.
    unsafe { GetAsyncKeyState(i32::from(key)) < 0 }
}

/// Le raccourci correspondant aux touches enfoncées en même temps que V.
fn current_shortcut() -> Option<Shortcut> {
    // Alt est exclu car AltGr équivaut à Ctrl+Alt.
    if !is_down(VK_CONTROL) || is_down(VK_MENU) || is_down(VK_LWIN) || is_down(VK_RWIN) {
        return None;
    }
    Some(if is_down(VK_SHIFT) {
        Shortcut::PasteAll
    } else {
        Shortcut::Paste
    })
}

/// Simule un Ctrl+V, même si l'utilisateur tient encore Shift.
pub fn send_ctrl_v() {
    let held_shifts: Vec<u16> = [VK_LSHIFT, VK_RSHIFT]
        .into_iter()
        .filter(|&key| is_down(key))
        .collect();
    let ctrl_held = is_down(VK_CONTROL);

    let mut inputs = vec![key_input(KEY_NONE, true), key_input(KEY_NONE, false)];
    inputs.extend(held_shifts.iter().map(|&key| key_input(key, false)));
    if !ctrl_held {
        inputs.push(key_input(VK_LCONTROL, true));
    }
    inputs.push(key_input(KEY_V, true));
    inputs.push(key_input(KEY_V, false));
    if !ctrl_held {
        inputs.push(key_input(VK_LCONTROL, false));
    }
    // On remet Shift dans l'état où l'utilisateur le tient.
    inputs.extend(held_shifts.iter().map(|&key| key_input(key, true)));
    inputs.push(key_input(KEY_NONE, true));
    inputs.push(key_input(KEY_NONE, false));

    unsafe {
        SendInput(
            inputs.len() as u32,
            inputs.as_ptr(),
            size_of::<INPUT>() as i32,
        )
    };
}

fn key_input(key: u16, down: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: key,
                wScan: unsafe { MapVirtualKeyW(u32::from(key), MAPVK_VK_TO_VSC) } as u16,
                dwFlags: if down { 0 } else { KEYEVENTF_KEYUP },
                time: 0,
                dwExtraInfo: OUR_SIGNATURE,
            },
        },
    }
}
