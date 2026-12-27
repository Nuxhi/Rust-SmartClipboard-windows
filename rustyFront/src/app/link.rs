//! La liaison avec rustyBack, qui gère le presse-papiers.
//!
//! On lui envoie des commandes, et il nous envoie son état à chaque changement.
//! Il l'écrit à une petite fenêtre invisible, créée ici.

use std::cell::{Cell, RefCell};
use std::mem::zeroed;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use super::protocol::{self, BACK_WINDOW, Command, FRONT_WINDOW, State};
use super::to_wide;

const MSG_STATE: u32 = WM_APP + 1;
const MSG_SHOW: u32 = WM_APP + 2;

/// Ce que l'interface doit faire.
pub enum Event {
    State(State),
    /// L'utilisateur a rouvert l'interface : passer au premier plan.
    Show,
    /// L'application a été quittée depuis l'icône.
    Quit,
}

type Handler = Box<dyn Fn(Event)>;

thread_local! {
    static WINDOW: Cell<HWND> = const { Cell::new(null_mut()) };
    static HANDLER: RefCell<Option<Handler>> = const { RefCell::new(None) };
    /// Le dernier état reçu, pas encore affiché.
    static RECEIVED: Cell<Option<State>> = const { Cell::new(None) };
}

/// Si l'interface est déjà ouverte, lui demande de passer au premier plan.
pub fn show_existing() -> bool {
    let window = find(FRONT_WINDOW);
    if window.is_null() {
        return false;
    }
    unsafe {
        AllowSetForegroundWindow(ASFW_ANY);
        PostMessageW(window, MSG_SHOW, 0, 0) != 0
    }
}

/// Commence à écouter rustyBack.
pub fn listen(handler: impl Fn(Event) + 'static) {
    HANDLER.set(Some(Box::new(handler)));
    WINDOW.set(create_hidden_window());
}

/// Renvoie faux si rustyBack n'a pas compris ou n'est pas lancé.
pub fn send(command: Command) -> bool {
    let back = find(BACK_WINDOW);
    !back.is_null() && protocol::send_command(back, WINDOW.get(), &command)
}

fn find(class: &str) -> HWND {
    unsafe { FindWindowW(to_wide(class).as_ptr(), null()) }
}

fn notify(event: Event) {
    HANDLER.with_borrow(|handler| {
        if let Some(handler) = handler {
            handler(event);
        }
    });
}

unsafe extern "system" fn on_message(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_COPYDATA => {
            // Sûr : Windows garantit le contenu de `lparam` pour ce message.
            let Some(state) = (unsafe { protocol::received_state(lparam) }) else {
                return 0;
            };
            // Ce message peut arriver au milieu d'un clic : on affiche juste après.
            RECEIVED.set(Some(state));
            unsafe { PostMessageW(hwnd, MSG_STATE, 0, 0) };
            return 1;
        }
        MSG_STATE => {
            if let Some(state) = RECEIVED.take() {
                notify(Event::State(state));
            }
        }
        MSG_SHOW => notify(Event::Show),
        WM_CLOSE => notify(Event::Quit),
        _ => return unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
    }
    0
}

fn create_hidden_window() -> HWND {
    let class_name = to_wide(FRONT_WINDOW);
    unsafe {
        let instance = GetModuleHandleW(null());
        let class = WNDCLASSW {
            lpfnWndProc: Some(on_message),
            hInstance: instance,
            lpszClassName: class_name.as_ptr(),
            ..zeroed()
        };
        RegisterClassW(&class);
        // Jamais affichée : il manque volontairement WS_VISIBLE.
        CreateWindowExW(
            WS_EX_TOOLWINDOW,
            class_name.as_ptr(),
            class_name.as_ptr(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            instance,
            null(),
        )
    }
}
