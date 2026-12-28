//! rustyBack : le presse-papiers multiple, qui tourne en arrière-plan.
//!
//! Ce fichier est le "routeur" : il démarre l'application, reçoit les
//! événements de Windows et les envoie à la bonne fonctionnalité de `app/`.

mod app;

// Ce que rusty.exe et l'interface utilisent.
pub use app::{launcher, protocol};

use std::cell::Cell;
use std::mem::zeroed;
use std::ptr::{null, null_mut};
use std::time::Duration;

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::HiDpi::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use app::keyboard::{KeyDecision, Shortcut};
use app::tray::Command;
use app::{clipboard, clipboard_manager, hud, keyboard, storage, to_wide, tray};

const APP_NAME: &str = "rustyClipboad";

/// Les fenêtres des versions qui avaient plusieurs fichiers .exe.
const OLD_WINDOWS: [&str; 2] = ["rustyClipboad", "rustyClipboad.front"];

// Nos propres messages, en plus de ceux de Windows.
const MSG_TRAY: u32 = WM_APP + 1;
const MSG_PASTE_ALL: u32 = WM_APP + 2;
const MSG_REFRESH: u32 = WM_APP + 3;
const MSG_MENU: u32 = WM_APP + 4;
const MSG_HUD_MOVED: u32 = WM_APP + 5;

/// Minuteur pour relire le presse-papiers quand il était occupé.
const RETRY_TIMER: usize = 1;
const RETRY_DELAY_MS: u32 = 15;

/// Minuteur pour enregistrer l'historique : on attend un peu, pour n'écrire
/// qu'une fois quand plusieurs textes sont copiés à la suite.
const SAVE_TIMER: usize = 2;
const SAVE_DELAY_MS: u32 = 2000;

thread_local! {
    /// Notre fenêtre invisible, à laquelle Windows envoie les événements.
    static WINDOW: Cell<HWND> = const { Cell::new(null_mut()) };
    /// La fenêtre de rustyFront, tant que l'interface est ouverte.
    static FRONT: Cell<HWND> = const { Cell::new(null_mut()) };
    /// Message envoyé par Windows quand la barre des tâches redémarre.
    static TASKBAR_CREATED: Cell<u32> = const { Cell::new(0) };
}

/// Démarre le presse-papiers, et l'interface si `open_interface` est vrai.
pub fn run(open_interface: bool) {
    if is_already_running() {
        // Déjà lancé : on se contente d'ouvrir l'interface.
        if open_interface {
            open_front();
        }
        return;
    }
    close_old_versions();
    if let Err(message) = start() {
        show_error(message);
        return;
    }
    if open_interface {
        open_front();
    }
    run_message_loop();
}

fn start() -> Result<(), &'static str> {
    // Menu net sur les écrans avec mise à l'échelle.
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };

    let hwnd = create_hidden_window();
    if hwnd.is_null() {
        return Err("Impossible de créer la fenêtre de l'application.");
    }
    WINDOW.set(hwnd);
    TASKBAR_CREATED.set(unsafe { RegisterWindowMessageW(to_wide("TaskbarCreated").as_ptr()) });

    clipboard_manager::restore_session(storage::load_settings(), storage::load_history());
    clipboard_manager::ignore_current_content();
    if !clipboard::listen(hwnd) {
        return Err("Impossible de surveiller le presse-papiers.");
    }
    if !keyboard::install(on_shortcut) {
        return Err("Impossible de surveiller le clavier.");
    }
    keyboard::register_hud_shortcut(hwnd);
    let saved_hud = storage::load_hud();
    hud::restore(saved_hud);
    if saved_hud.visible {
        show_hud(hwnd);
    }
    // Si la barre des tâches n'est pas prête, TaskbarCreated ajoutera l'icône.
    tray::add(hwnd, MSG_TRAY, &clipboard_manager::snapshot());
    Ok(())
}

/// Route les raccourcis clavier.
fn on_shortcut(shortcut: Shortcut) -> KeyDecision {
    let hwnd = WINDOW.get();
    let decision = match shortcut {
        Shortcut::Paste => clipboard_manager::paste_next(hwnd),
        Shortcut::PasteAll if clipboard_manager::can_paste_all(hwnd) => {
            // Le collage simule des touches : on le fait une fois sorti d'ici.
            post(hwnd, MSG_PASTE_ALL);
            KeyDecision::Block
        }
        Shortcut::PasteAll => KeyDecision::Ignore,
    };
    if decision != KeyDecision::Ignore {
        post(hwnd, MSG_REFRESH);
    }
    decision
}

/// Route les choix faits dans le menu de l'icône.
fn on_command(hwnd: HWND, command: Command) {
    match command {
        Command::OpenFront => open_front(),
        Command::Toggle => clipboard_manager::toggle(),
        Command::ToggleHud => toggle_hud(hwnd),
        Command::SetOrder(order) => clipboard_manager::set_order(order),
        Command::Clear => clipboard_manager::clear(),
        Command::Quit => {
            unsafe { DestroyWindow(hwnd) };
            return;
        }
    }
    refresh(hwnd);
}

/// Route les demandes de l'interface graphique.
fn on_front_command(hwnd: HWND, front: HWND, command: protocol::Command) {
    use protocol::Command;
    match command {
        Command::Hello => FRONT.set(front),
        Command::SetOrder(order) => {
            clipboard_manager::set_order(clipboard_manager::order_from(order));
        }
        Command::PasteNext(id) => clipboard_manager::paste_first(id),
        Command::RemoveFromQueue(id) => clipboard_manager::remove_from_queue(id),
        Command::ClearQueue => clipboard_manager::clear(),
        Command::Restore(id) => clipboard_manager::restore(id),
        Command::RemoveFromHistory(id) => clipboard_manager::remove_from_history(id),
        Command::ClearHistory => clipboard_manager::clear_history(),
        Command::SetSettings(mut settings) => {
            if settings.autostart != clipboard_manager::settings().autostart
                && !launcher::set_autostart(settings.autostart)
            {
                settings.autostart = !settings.autostart; // refusé par Windows
            }
            clipboard_manager::set_settings(settings);
            storage::save_settings(&settings);
        }
        Command::Quit => {
            post(hwnd, WM_CLOSE);
            return;
        }
    }
    // Après avoir rendu la main à l'interface, qui attend notre réponse.
    post(hwnd, MSG_REFRESH);
}

/// Route les événements envoyés par Windows à notre fenêtre.
unsafe extern "system" fn on_message(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_CLIPBOARDUPDATE => on_clipboard_changed(hwnd),
        WM_TIMER if wparam == RETRY_TIMER => {
            unsafe { KillTimer(hwnd, RETRY_TIMER) };
            on_clipboard_changed(hwnd);
        }
        WM_TIMER if wparam == SAVE_TIMER => {
            unsafe { KillTimer(hwnd, SAVE_TIMER) };
            save_history();
        }
        WM_COPYDATA => {
            // Sûr : Windows garantit le contenu de `lparam` pour ce message.
            let Some(command) = (unsafe { protocol::received_command(lparam) }) else {
                return 0;
            };
            on_front_command(hwnd, wparam as HWND, command);
            return 1;
        }
        // Un seul raccourci passe par ici : celui du HUD.
        WM_HOTKEY => toggle_hud(hwnd),
        MSG_HUD_MOVED => {
            storage::save_hud(&hud::saved());
        }
        // Windows s'éteint ou l'utilisateur se déconnecte.
        WM_ENDSESSION if wparam != 0 => save_history(),
        MSG_PASTE_ALL => {
            clipboard_manager::paste_all(hwnd);
            refresh(hwnd);
        }
        MSG_REFRESH => refresh(hwnd),
        MSG_TRAY => match lparam as u32 {
            WM_LBUTTONUP => open_front(),
            WM_RBUTTONUP => {
                let state = clipboard_manager::snapshot();
                tray::show_menu(hwnd, MSG_MENU, &state, hud::is_visible());
            }
            _ => {}
        },
        MSG_MENU => {
            if let Some(command) = tray::command(wparam) {
                on_command(hwnd, command);
            }
        }
        WM_DESTROY => {
            keyboard::uninstall();
            save_history();
            // « Quitter » ferme aussi l'interface.
            if !FRONT.get().is_null() {
                post(FRONT.get(), WM_CLOSE);
            }
            tray::remove(hwnd);
            unsafe { PostQuitMessage(0) };
        }
        _ if message != 0 && message == TASKBAR_CREATED.get() => {
            tray::add(hwnd, MSG_TRAY, &clipboard_manager::snapshot());
        }
        _ => return unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
    }
    0
}

fn on_clipboard_changed(hwnd: HWND) {
    if clipboard_manager::copy(hwnd) {
        refresh(hwnd);
    } else {
        unsafe { SetTimer(hwnd, RETRY_TIMER, RETRY_DELAY_MS, None) };
    }
}

/// Quelque chose a changé : met à jour l'icône, le HUD, l'interface et le fichier.
fn refresh(hwnd: HWND) {
    tray::update(hwnd, MSG_TRAY, &clipboard_manager::snapshot());
    if hud::is_visible() {
        hud::update(clipboard_manager::upcoming(hud::MAX_ROWS));
    }

    let front = FRONT.get();
    if !front.is_null() {
        let state = clipboard_manager::state_for_front();
        // Interface fermée entre-temps : on arrête de lui écrire.
        if !protocol::send_state(front, hwnd, &state) && unsafe { IsWindow(front) } == 0 {
            FRONT.set(null_mut());
        }
    }
    if clipboard_manager::history_needs_saving() {
        unsafe { SetTimer(hwnd, SAVE_TIMER, SAVE_DELAY_MS, None) };
    }
}

fn show_hud(hwnd: HWND) {
    let content = clipboard_manager::upcoming(hud::MAX_ROWS);
    hud::show(hwnd, MSG_HUD_MOVED, content);
}

/// Affiche ou cache le HUD, et s'en souvient pour le prochain démarrage.
fn toggle_hud(hwnd: HWND) {
    if hud::is_visible() {
        hud::hide();
    } else {
        show_hud(hwnd);
    }
    storage::save_hud(&hud::saved());
}

fn open_front() {
    if !launcher::open_front() {
        show_error("Impossible d'ouvrir l'interface.");
    }
}

fn save_history() {
    if let Some(bytes) = clipboard_manager::take_history_to_save() {
        storage::save_history(&bytes);
    }
}

fn post(hwnd: HWND, message: u32) {
    unsafe { PostMessageW(hwnd, message, 0, 0) };
}

/// Deux instances se disputeraient chaque Ctrl+V : on n'en autorise qu'une.
fn is_already_running() -> bool {
    let mut name = "rusty.instance".to_string();
    // Permet aux essais de tourner à côté de l'application installée.
    if cfg!(debug_assertions)
        && let Ok(suffix) = std::env::var("RUSTY_TEST")
    {
        name += &suffix;
    }
    unsafe {
        // Volontairement jamais libéré : Windows s'en charge à la fermeture.
        CreateMutexW(null(), 0, to_wide(&name).as_ptr());
        GetLastError() == ERROR_ALREADY_EXISTS
    }
}

/// Une ancienne version encore ouverte prendrait les Ctrl+V à notre place :
/// on lui demande de se fermer, et on lui laisse 2 secondes.
fn close_old_versions() {
    for class in OLD_WINDOWS.map(to_wide) {
        for attempt in 0..100 {
            let window = unsafe { FindWindowW(class.as_ptr(), null()) };
            if window.is_null() {
                break;
            }
            if attempt == 0 {
                post(window, WM_CLOSE);
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

fn create_hidden_window() -> HWND {
    let class_name = to_wide(protocol::BACK_WINDOW);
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

/// Dort jusqu'au prochain événement (0 % de processeur), le traite, recommence.
fn run_message_loop() {
    unsafe {
        let mut message: MSG = zeroed();
        while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

fn show_error(message: &str) {
    unsafe {
        MessageBoxW(
            null_mut(),
            to_wide(message).as_ptr(),
            to_wide(APP_NAME).as_ptr(),
            MB_OK | MB_ICONERROR,
        )
    };
}
