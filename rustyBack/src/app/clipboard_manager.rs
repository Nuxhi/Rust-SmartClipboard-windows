//! Le cœur de l'application : que faire quand on copie, quand on colle.
//!
//! Ce module ne connaît ni le tray ni l'interface graphique : ce sont eux qui
//! l'appellent, en passant par `main.rs`.

use std::cell::RefCell;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use windows_sys::Win32::Foundation::HWND;

use super::clipboard::{self, Content};
use super::history::{Entry, History};
use super::keyboard::{self, KeyDecision};
use super::protocol::{self, Settings};
use super::queue::{Item, PasteOrder, Queue};
use super::source;

/// Certaines applications écrivent plusieurs fois pour une seule copie :
/// le même texte revu dans ce délai ne compte qu'une fois.
const DUPLICATE_DELAY: Duration = Duration::from_millis(300);

/// L'interface n'affiche que le début des très longs textes.
const PREVIEW_LENGTH: usize = 2000;

/// Le HUD n'a qu'une ligne par texte.
const LINE_LENGTH: usize = 200;

struct State {
    queue: Queue,
    history: History,
    /// L'historique a changé depuis son dernier enregistrement.
    history_changed: bool,
    settings: Settings,
    /// Dernier numéro donné à un texte.
    last_id: u32,
    enabled: bool,
    /// Dernière version du presse-papiers déjà traitée.
    seen_sequence: u32,
    last_copy: Option<Instant>,
    /// Le presse-papiers contient autre chose que du texte (image, fichiers...) :
    /// Ctrl+V doit alors garder son comportement normal.
    holds_other: bool,
}

// L'état de l'application. Tout tourne sur un seul thread, pas besoin de verrou.
// Règle à respecter : ne jamais appeler Windows à l'intérieur de `with_state`,
// car Windows peut nous rappeler aussitôt et l'état serait emprunté deux fois.
thread_local! {
    static STATE: RefCell<State> = const {
        RefCell::new(State {
            queue: Queue::new(),
            history: History::new(),
            history_changed: false,
            settings: Settings {
                autostart: false,
                tray: true,
                default_order: 0,
                separator: 0,
                keep_history: true,
                retention: 3,
                theme: 2,
                violet: false,
            },
            last_id: 0,
            enabled: true,
            seen_sequence: 0,
            last_copy: None,
            holds_other: false,
        })
    };
}

fn with_state<T>(action: impl FnOnce(&mut State) -> T) -> T {
    STATE.with_borrow_mut(action)
}

impl State {
    fn next_id(&mut self) -> u32 {
        self.last_id += 1;
        self.last_id
    }
}

/// L'heure actuelle, en secondes depuis 1970.
fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_secs() as i64)
}

/// Au démarrage : reprend les réglages et l'historique enregistrés.
pub fn restore_session(settings: Settings, history: History) {
    let now = now();
    with_state(|s| {
        s.last_id = history.iter().map(|entry| entry.id).max().unwrap_or(0);
        s.history = history;
        s.history_changed = s.history.forget_old(settings.retention, now);
        s.settings = settings;
        s.queue.order = order_from(settings.default_order);
    });
}

/// Convertit le choix de l'interface (0 ou 1) en ordre de collage.
pub fn order_from(value: u8) -> PasteOrder {
    if value == 0 {
        PasteOrder::OldestFirst
    } else {
        PasteOrder::NewestFirst
    }
}

/// Ce que le tray a besoin d'afficher.
pub struct Snapshot {
    pub enabled: bool,
    pub order: PasteOrder,
    pub count: usize,
}

pub fn snapshot() -> Snapshot {
    with_state(|s| Snapshot {
        enabled: s.enabled,
        order: s.queue.order,
        count: s.queue.len(),
    })
}

/// Ce que le HUD a besoin d'afficher.
#[derive(PartialEq, Eq)]
pub struct Upcoming {
    pub enabled: bool,
    /// Le presse-papiers contient autre chose que du texte : c'est cela que
    /// Ctrl+V va coller, et non le premier texte de la liste.
    pub holds_other: bool,
    pub order: PasteOrder,
    /// Nombre total de textes en attente.
    pub count: usize,
    /// Le début des prochains textes, chacun sur une seule ligne.
    pub texts: Vec<String>,
}

/// Les `limit` prochains textes, dans l'ordre où ils seront collés.
pub fn upcoming(limit: usize) -> Upcoming {
    with_state(|s| Upcoming {
        enabled: s.enabled,
        holds_other: s.holds_other,
        order: s.queue.order,
        count: s.queue.len(),
        texts: s
            .queue
            .upcoming()
            .into_iter()
            .take(limit)
            .map(one_line)
            .collect(),
    })
}

/// Le début d'un texte. Retours à la ligne et tabulations deviennent des espaces.
fn one_line(text: &[u16]) -> String {
    let start: String = char::decode_utf16(text.iter().copied())
        .map(|character| character.unwrap_or(char::REPLACEMENT_CHARACTER))
        .skip_while(|character| character.is_whitespace())
        .take(LINE_LENGTH)
        .collect();
    start.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn set_order(order: PasteOrder) {
    with_state(|s| s.queue.order = order);
}

pub fn clear() {
    with_state(|s| s.queue.clear());
}

/// Tout ce que l'interface graphique a besoin d'afficher.
pub fn state_for_front() -> protocol::State {
    let now = now();
    let clip = |id, time, source: &str, text: &[u16]| protocol::Clip {
        id,
        time,
        source: source.to_string(),
        text: String::from_utf16_lossy(&text[..text.len().min(PREVIEW_LENGTH)]),
    };
    with_state(|s| {
        s.history_changed |= s.history.forget_old(s.settings.retention, now);
        protocol::State {
            order: u8::from(s.queue.order == PasteOrder::NewestFirst),
            settings: s.settings,
            queue: s
                .queue
                .iter()
                .map(|item| clip(item.id, item.time, &item.source, &item.text))
                .collect(),
            history: s
                .history
                .iter()
                .map(|entry| clip(entry.id, entry.time, &entry.source, &entry.text))
                .collect(),
        }
    })
}

/// Ce texte sera collé au prochain Ctrl+V.
pub fn paste_first(id: u32) {
    with_state(|s| {
        s.queue.move_first(id);
        // Le choix est explicite : il passe avant une image copiée entre-temps.
        s.holds_other = false;
    });
}

pub fn remove_from_queue(id: u32) {
    with_state(|s| s.queue.remove(id));
}

/// Remet un texte de l'historique dans la liste à coller.
pub fn restore(id: u32) {
    with_state(|s| {
        let Some(entry) = s.history.get(id).cloned() else {
            return;
        };
        let id = s.next_id();
        s.queue.push(Item {
            id,
            time: entry.time,
            source: entry.source,
            text: entry.text,
            sequence: 0, // pas dans le presse-papiers
        });
        s.holds_other = false;
    });
}

pub fn remove_from_history(id: u32) {
    with_state(|s| {
        s.history.remove(id);
        s.history_changed = true;
    });
}

pub fn clear_history() {
    with_state(|s| {
        s.history.clear();
        s.history_changed = true;
    });
}

pub fn settings() -> Settings {
    with_state(|s| s.settings)
}

pub fn set_settings(settings: Settings) {
    let now = now();
    with_state(|s| {
        s.settings = settings;
        s.history_changed |= s.history.forget_old(settings.retention, now);
    });
}

pub fn history_needs_saving() -> bool {
    with_state(|s| s.history_changed)
}

/// Le contenu à enregistrer, si l'historique a changé depuis la dernière fois.
pub fn take_history_to_save() -> Option<Vec<u8>> {
    with_state(|s| std::mem::take(&mut s.history_changed).then(|| s.history.encode()))
}

/// Active ou désactive l'application. Désactivée, Windows se comporte normalement.
pub fn toggle() {
    ignore_current_content();
    with_state(|s| {
        s.enabled = !s.enabled;
        s.holds_other = false;
    });
}

/// Ne pas enregistrer ce qui est déjà dans le presse-papiers.
pub fn ignore_current_content() {
    let sequence = clipboard::sequence();
    with_state(|s| s.seen_sequence = sequence);
}

/// Le presse-papiers a changé : on enregistre le nouveau texte.
/// Renvoie `false` s'il était occupé et qu'il faut réessayer.
pub fn copy(hwnd: HWND) -> bool {
    let sequence = clipboard::sequence();
    let (enabled, seen) = with_state(|s| (s.enabled, s.seen_sequence));
    if sequence == seen {
        return true;
    }
    if !enabled || clipboard::is_owned_by(hwnd) {
        ignore_current_content();
        return true;
    }

    let Some(content) = clipboard::read(hwnd) else {
        return false;
    };
    // Relu après coup : lire un contenu peut changer le numéro de version.
    let sequence = clipboard::sequence();
    let time = now();
    let source = match content {
        Content::Text(_) => source::current(),
        _ => String::new(),
    };

    with_state(|s| {
        s.seen_sequence = sequence;
        s.holds_other = matches!(content, Content::Other);
        let Content::Text(text) = content else {
            return;
        };

        let now = Instant::now();
        let is_recent = s
            .last_copy
            .is_some_and(|last| now.duration_since(last) < DUPLICATE_DELAY);
        s.last_copy = Some(now);

        match s.queue.last_mut() {
            Some(last) if is_recent && last.text == text => last.sequence = sequence,
            _ => {
                let id = s.next_id();
                if s.settings.keep_history {
                    s.history.push(Entry {
                        id,
                        time,
                        source: source.clone(),
                        text: text.clone(),
                    });
                    s.history_changed = true;
                }
                s.queue.push(Item {
                    id,
                    time,
                    source,
                    text,
                    sequence,
                });
            }
        }
    });
    true
}

/// Ctrl+V : place le prochain texte dans le presse-papiers, puis laisse la
/// touche continuer sa route. L'application visée colle donc normalement.
pub fn paste_next(hwnd: HWND) -> KeyDecision {
    // Si on colle juste après avoir copié, la copie n'est peut-être pas encore traitée.
    copy(hwnd);

    let next = with_state(|s| {
        if !s.enabled || s.holds_other {
            None
        } else {
            s.queue.take_next()
        }
    });
    // Rien en attente : Windows recolle le dernier texte, comme d'habitude.
    let Some(item) = next else {
        return KeyDecision::Ignore;
    };

    // Déjà dans le presse-papiers : ne pas y toucher conserve la mise en forme.
    if item.sequence == clipboard::sequence() {
        return KeyDecision::PassOnce;
    }
    if clipboard::write(hwnd, &item.text) {
        ignore_current_content();
        KeyDecision::PassOnce
    } else {
        // Mieux vaut ne rien coller que coller le mauvais texte.
        with_state(|s| s.queue.put_back(item));
        KeyDecision::Block
    }
}

/// Y a-t-il quelque chose à coller avec Ctrl+Shift+V ?
pub fn can_paste_all(hwnd: HWND) -> bool {
    copy(hwnd);
    with_state(|s| s.enabled && !s.queue.is_empty())
}

/// Ctrl+Shift+V : réunit tous les textes et les colle en une seule fois.
pub fn paste_all(hwnd: HWND) {
    let text = with_state(|s| {
        let separator = match s.settings.separator {
            0 => "\r\n",
            1 => " ",
            _ => ", ",
        };
        let separator: Vec<u16> = separator.encode_utf16().collect();
        s.queue.join_all(&separator)
    });
    if text.is_empty() || !clipboard::write(hwnd, &text) {
        return;
    }
    ignore_current_content();
    with_state(|s| {
        s.queue.clear();
        s.holds_other = false;
    });
    keyboard::send_ctrl_v();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hud_texts_fit_on_one_line() {
        let line = |text: &str| one_line(&text.encode_utf16().collect::<Vec<_>>());
        assert_eq!(line("\r\n\t  un\r\n\tdeux  trois\n"), "un deux trois");
        assert_eq!(line(" \n\t"), "");
        // Un long retrait ne cache pas le texte, et un emoji n'est pas coupé.
        assert_eq!(line(&(" ".repeat(500) + "fin")), "fin");
        assert_eq!(line(&"🎉".repeat(500)), "🎉".repeat(LINE_LENGTH));
    }
}
