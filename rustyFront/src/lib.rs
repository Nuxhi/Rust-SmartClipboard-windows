//! rustyFront : l'interface graphique de rustyClipboad.
//!
//! Ce fichier est le "routeur" : il relie chaque bouton de l'interface (dossier
//! `ui/`) à une commande envoyée à rustyBack, puis affiche l'état qu'il renvoie.

mod app;

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use chrono::Local;
use slint::{ComponentHandle, ModelRc, Timer, TimerMode, VecModel};

use app::link::{self, Event};
use app::protocol::{Command, Settings, State};
use app::store::{Clip, Store};
use app::{color, dates, window};

slint::include_modules!();

const NO_ANSWER: &str =
    "Le presse-papiers ne répond pas : quitte-le depuis son icône, puis relance rusty.exe.";

/// Longueur maximale d'un texte affiché sur une carte.
const CARD_LENGTH: usize = 300;

/// Ouvre l'interface et attend sa fermeture.
pub fn run() {
    if let Err(error) = open() {
        eprintln!("Impossible d'ouvrir l'interface : {error}");
    }
}

fn open() -> Result<(), slint::PlatformError> {
    if link::show_existing() {
        return Ok(());
    }
    let ui = AppWindow::new()?;
    let store = Rc::new(RefCell::new(Store::default()));

    let version = env!("CARGO_PKG_VERSION");
    ui.global::<AppState>().set_version(version.into());
    connect(&ui, &store);
    listen_to_back(&ui, &store);
    send(&ui, Command::Hello, "");
    let _timer = refresh_every_minute(&ui, &store);

    ui.show()?;
    let weak = ui.as_weak();
    let _ = slint::spawn_local(async move {
        if let Some(ui) = weak.upgrade() {
            window::round_corners(ui.window()).await;
        }
    });
    slint::run_event_loop()?;

    // Sans « Réduire dans la barre », fermer l'interface quitte l'application.
    if !ui.global::<AppState>().get_tray() {
        link::send(Command::Quit);
    }
    Ok(())
}

/// Route chaque action de l'interface vers rustyBack.
fn connect(ui: &AppWindow, store: &Rc<RefCell<Store>>) {
    // Fabrique une action : envoyer une commande, puis afficher un message.
    let action = |status: &'static str, command: fn(u32) -> Command| {
        let ui = ui.as_weak();
        move |id: i32| {
            if let Some(ui) = ui.upgrade() {
                send(&ui, command(id as u32), status);
            }
        }
    };
    let state = ui.global::<AppState>();

    // Presse-papier
    state.on_copy_clip(action(
        "Ce texte sera collé au prochain Ctrl+V.",
        Command::PasteNext,
    ));
    state.on_remove_clip(action(
        "Élément retiré de la liste.",
        Command::RemoveFromQueue,
    ));
    let clear = action("Liste vidée.", |_| Command::ClearQueue);
    state.on_clear_clips(move || clear(0));
    let weak = ui.as_weak();
    state.on_order_changed(move || {
        if let Some(ui) = weak.upgrade() {
            let order = ui.global::<AppState>().get_order();
            send(&ui, Command::SetOrder(order as u8), "");
        }
    });

    // Historique
    state.on_restore_clip(action(
        "Élément remis dans la liste à coller.",
        Command::Restore,
    ));
    state.on_remove_history(action(
        "Élément supprimé de l’historique.",
        Command::RemoveFromHistory,
    ));
    let clear = action("Historique effacé.", |_| Command::ClearHistory);
    let weak = ui.as_weak();
    state.on_clear_history(move || {
        if let Some(ui) = weak.upgrade() {
            ui.global::<AppState>().set_query("".into());
        }
        clear(0);
    });
    let (weak, store) = (ui.as_weak(), store.clone());
    state.on_query_changed(move || {
        if let Some(ui) = weak.upgrade() {
            refresh(&ui, &store.borrow());
        }
    });

    // Paramètres
    let weak = ui.as_weak();
    state.on_settings_changed(move || {
        if let Some(ui) = weak.upgrade() {
            let settings = read_settings(&ui);
            color::save(ui.global::<AppState>().get_color());
            apply_theme(&ui, &settings);
            send(&ui, Command::SetSettings(settings), "");
        }
    });
}

fn send(ui: &AppWindow, command: Command, status: &str) {
    let status = if link::send(command) {
        status
    } else {
        NO_ANSWER
    };
    let state = ui.global::<AppState>();
    state.set_connected(status != NO_ANSWER);
    state.set_status(status.into());
}

/// Route ce que rustyBack nous envoie.
fn listen_to_back(ui: &AppWindow, store: &Rc<RefCell<Store>>) {
    let (ui, store) = (ui.as_weak(), store.clone());
    link::listen(move |event| {
        let Some(ui) = ui.upgrade() else { return };
        match event {
            Event::State(state) => show_state(&ui, &store, state),
            Event::Show => window::bring_to_front(ui.window()),
            Event::Quit => {
                let _ = slint::quit_event_loop();
            }
        }
    });
}

/// Met à jour les titres de jours. Se présenter de nouveau fait aussi oublier
/// les textes trop vieux, et rétablit la liaison si rustyBack a redémarré.
fn refresh_every_minute(ui: &AppWindow, store: &Rc<RefCell<Store>>) -> Timer {
    let (ui, store) = (ui.as_weak(), store.clone());
    let timer = Timer::default();
    timer.start(TimerMode::Repeated, Duration::from_secs(60), move || {
        if !link::send(Command::Hello)
            && let Some(ui) = ui.upgrade()
        {
            refresh(&ui, &store.borrow());
        }
    });
    timer
}

/// Affiche l'état envoyé par rustyBack.
fn show_state(ui: &AppWindow, store: &Rc<RefCell<Store>>, state: State) {
    let app = ui.global::<AppState>();
    app.set_connected(true);
    app.set_order(state.order.into());
    app.set_autostart(state.settings.autostart);
    app.set_tray(state.settings.tray);
    app.set_default_order(state.settings.default_order.into());
    app.set_separator(state.settings.separator.into());
    app.set_keep_history(state.settings.keep_history);
    app.set_retention(state.settings.retention.into());
    app.set_theme_mode(state.settings.theme.into());
    app.set_color(color::load(state.settings.violet));
    apply_theme(ui, &state.settings);

    *store.borrow_mut() = Store::new(state.queue, state.history);
    refresh(ui, &store.borrow());
}

fn read_settings(ui: &AppWindow) -> Settings {
    let app = ui.global::<AppState>();
    Settings {
        autostart: app.get_autostart(),
        tray: app.get_tray(),
        default_order: app.get_default_order() as u8,
        separator: app.get_separator() as u8,
        keep_history: app.get_keep_history(),
        retention: app.get_retention() as u8,
        theme: app.get_theme_mode() as u8,
        violet: app.get_color() == color::VIOLET,
    }
}

fn apply_theme(ui: &AppWindow, settings: &Settings) {
    let theme = ui.global::<Theme>();
    theme.set_color(ui.global::<AppState>().get_color());
    theme.invoke_set_mode(match settings.theme {
        0 => ThemeMode::Light,
        1 => ThemeMode::Dark,
        _ => ThemeMode::System,
    });
}

/// Redessine les listes.
fn refresh(ui: &AppWindow, store: &Store) {
    let state = ui.global::<AppState>();

    let newest_first = state.get_order() == 1;
    let clips: Vec<ClipItem> = store.queue(newest_first).into_iter().map(to_item).collect();
    state.set_clips(to_model(clips));

    let mut rows = Vec::new();
    for day in store.history(&state.get_query(), Local::now()) {
        rows.push(HistoryRow {
            day: day.label.into(),
            clip: ClipItem::default(),
        });
        rows.extend(day.clips.into_iter().map(|clip| HistoryRow {
            day: "".into(),
            clip: to_item(clip),
        }));
    }
    state.set_history(to_model(rows));
    state.set_history_is_empty(store.history_is_empty());
}

fn to_item(clip: &Clip) -> ClipItem {
    // Sur une carte, les retours à la ligne et les tabulations deviennent des espaces.
    let start: String = clip.text.trim_start().chars().take(CARD_LENGTH).collect();
    let text = start.split_whitespace().collect::<Vec<_>>().join(" ");
    ClipItem {
        id: clip.id,
        text: text.into(),
        kind: clip.kind.as_str().into(),
        source: clip.source.as_str().into(),
        time: dates::clock(clip.time).into(),
    }
}

/// Convertit une liste Rust en liste affichable par Slint.
fn to_model<T: Clone + 'static>(items: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(items))
}
