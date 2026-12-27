//! Lancer l'interface, et se lancer au démarrage de Windows.

use std::cell::RefCell;
use std::process::{Child, Command};
use std::ptr::{null, null_mut};

use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::UI::WindowsAndMessaging::FindWindowW;

use super::protocol::FRONT_WINDOW;
use super::to_wide;

/// Les options de rusty.exe : voir `src/main.rs`.
pub const INTERFACE: &str = "--interface";
pub const BACKGROUND: &str = "--arriere-plan";

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const RUN_NAME: &str = "rustyClipboad";

thread_local! {
    /// La dernière interface lancée.
    static FRONT: RefCell<Option<Child>> = const { RefCell::new(None) };
}

/// Ouvre l'interface. Si elle est déjà ouverte, elle passe au premier plan.
pub fn open_front() -> bool {
    if is_front_starting() {
        return true; // double-clic : une seule fenêtre suffit
    }
    let front = std::env::current_exe().and_then(|exe| Command::new(exe).arg(INTERFACE).spawn());
    let opened = front.is_ok();
    FRONT.set(front.ok());
    opened
}

/// Vrai si l'interface vient d'être lancée et n'a pas encore sa fenêtre.
fn is_front_starting() -> bool {
    let is_alive = FRONT.with_borrow_mut(|front| {
        front
            .as_mut()
            .is_some_and(|front| matches!(front.try_wait(), Ok(None)))
    });
    is_alive && unsafe { FindWindowW(to_wide(FRONT_WINDOW).as_ptr(), null()) }.is_null()
}

/// Ajoute ou retire l'application des programmes lancés avec Windows.
pub fn set_autostart(enabled: bool) -> bool {
    let (key, name) = (to_wide(RUN_KEY), to_wide(RUN_NAME));
    unsafe {
        if !enabled {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr());
            // Vrai aussi si la valeur n'existait déjà pas.
            return RegGetValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                RRF_RT_REG_SZ,
                null_mut(),
                null_mut(),
                null_mut(),
            ) != 0;
        }
        let Ok(exe) = std::env::current_exe() else {
            return false;
        };
        let value = to_wide(&format!("\"{}\" {BACKGROUND}", exe.display()));
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            REG_SZ,
            value.as_ptr().cast(),
            (value.len() * 2) as u32,
        ) == 0
    }
}
