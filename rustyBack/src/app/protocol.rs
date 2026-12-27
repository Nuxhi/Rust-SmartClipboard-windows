//! Le dialogue entre rustyBack (le presse-papiers) et rustyFront (l'interface).
//!
//! - Front → Back : une `Command` (« vide la liste »...).
//! - Back → Front : un `State`, tout ce qu'il y a à afficher, à chaque changement.
//!
//! Le transport est `WM_COPYDATA`, prévu par Windows pour envoyer des données
//! d'une fenêtre à une autre. Rien ne passe par le réseau.

use windows_sys::Win32::Foundation::{HWND, LPARAM};
use windows_sys::Win32::System::DataExchange::COPYDATASTRUCT;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// Noms des fenêtres invisibles qui reçoivent les messages.
pub const BACK_WINDOW: &str = "rusty.back";
pub const FRONT_WINDOW: &str = "rusty.front";

/// Numéros qui identifient nos messages. À changer si le format change.
const COMMAND: usize = 0x5275_0003;
const STATE: usize = 0x5275_0004;

/// Au-delà, on considère que l'autre côté est bloqué.
const TIMEOUT_MS: u32 = 500;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Settings {
    /// Lancer au démarrage de Windows.
    pub autostart: bool,
    /// Rester près de l'horloge quand on ferme l'interface.
    pub tray: bool,
    /// 0 = 1 2 3, 1 = 3 2 1.
    pub default_order: u8,
    /// 0 = retour à la ligne, 1 = espace, 2 = virgule.
    pub separator: u8,
    pub keep_history: bool,
    /// 0 = 24 heures, 1 = 7 jours, 2 = 30 jours, 3 = sans limite.
    pub retention: u8,
    /// 0 = clair, 1 = sombre, 2 = système.
    pub theme: u8,
    pub violet: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            autostart: false,
            tray: true,
            default_order: 0,
            separator: 0,
            keep_history: true,
            retention: 3,
            theme: 2,
            violet: false,
        }
    }
}

impl Settings {
    pub fn encode(&self) -> Vec<u8> {
        vec![
            self.autostart.into(),
            self.tray.into(),
            self.default_order,
            self.separator,
            self.keep_history.into(),
            self.retention,
            self.theme,
            self.violet.into(),
        ]
    }

    pub fn decode(bytes: &[u8]) -> Option<Self> {
        Reader(bytes).settings()
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Clip {
    pub id: u32,
    /// Moment de la copie, en secondes depuis 1970.
    pub time: i64,
    /// L'application d'origine, vide si inconnue.
    pub source: String,
    pub text: String,
}

/// Tout ce que l'interface affiche.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct State {
    /// 0 = 1 2 3, 1 = 3 2 1.
    pub order: u8,
    pub settings: Settings,
    /// Du plus ancien au plus récent.
    pub queue: Vec<Clip>,
    pub history: Vec<Clip>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Command {
    /// « Je suis ouvert, envoie-moi l'état. »
    Hello,
    SetOrder(u8),
    /// Coller ce texte au prochain Ctrl+V.
    PasteNext(u32),
    RemoveFromQueue(u32),
    ClearQueue,
    /// Remettre un texte de l'historique dans la liste à coller.
    Restore(u32),
    RemoveFromHistory(u32),
    ClearHistory,
    SetSettings(Settings),
    Quit,
}

// ---------- Conversion en octets ----------

impl Command {
    pub fn encode(&self) -> Vec<u8> {
        let with_id = |tag: u8, id: u32| [&[tag][..], &id.to_le_bytes()].concat();
        match self {
            Command::Hello => vec![0],
            Command::SetOrder(order) => vec![1, *order],
            Command::PasteNext(id) => with_id(2, *id),
            Command::RemoveFromQueue(id) => with_id(3, *id),
            Command::ClearQueue => vec![4],
            Command::Restore(id) => with_id(5, *id),
            Command::RemoveFromHistory(id) => with_id(6, *id),
            Command::ClearHistory => vec![7],
            Command::SetSettings(settings) => [vec![8], settings.encode()].concat(),
            Command::Quit => vec![9],
        }
    }

    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let mut reader = Reader(bytes);
        Some(match reader.u8()? {
            0 => Command::Hello,
            1 => Command::SetOrder(reader.u8()?),
            2 => Command::PasteNext(reader.u32()?),
            3 => Command::RemoveFromQueue(reader.u32()?),
            4 => Command::ClearQueue,
            5 => Command::Restore(reader.u32()?),
            6 => Command::RemoveFromHistory(reader.u32()?),
            7 => Command::ClearHistory,
            8 => Command::SetSettings(reader.settings()?),
            9 => Command::Quit,
            _ => return None,
        })
    }
}

impl State {
    pub fn encode(&self) -> Vec<u8> {
        let mut bytes = vec![self.order];
        bytes.extend(self.settings.encode());
        for clips in [&self.queue, &self.history] {
            bytes.extend((clips.len() as u32).to_le_bytes());
            for clip in clips {
                bytes.extend(clip.id.to_le_bytes());
                bytes.extend(clip.time.to_le_bytes());
                for text in [&clip.source, &clip.text] {
                    bytes.extend((text.len() as u32).to_le_bytes());
                    bytes.extend(text.as_bytes());
                }
            }
        }
        bytes
    }

    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let mut reader = Reader(bytes);
        Some(Self {
            order: reader.u8()?,
            settings: reader.settings()?,
            queue: reader.clips()?,
            history: reader.clips()?,
        })
    }
}

/// Lit des octets un par un. Chaque lecture renvoie `None` s'il en manque :
/// un message abîmé est donc ignoré, sans faire planter le programme.
pub struct Reader<'a>(pub &'a [u8]);

impl<'a> Reader<'a> {
    pub fn bytes(&mut self, count: usize) -> Option<&'a [u8]> {
        let (taken, rest) = self.0.split_at_checked(count)?;
        self.0 = rest;
        Some(taken)
    }

    pub fn u8(&mut self) -> Option<u8> {
        Some(self.bytes(1)?[0])
    }

    pub fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.bytes(4)?.try_into().ok()?))
    }

    pub fn i64(&mut self) -> Option<i64> {
        Some(i64::from_le_bytes(self.bytes(8)?.try_into().ok()?))
    }

    /// Un texte précédé de sa longueur.
    pub fn string(&mut self) -> Option<String> {
        let length = self.u32()?;
        String::from_utf8(self.bytes(length as usize)?.to_vec()).ok()
    }

    fn settings(&mut self) -> Option<Settings> {
        Some(Settings {
            autostart: self.u8()? != 0,
            tray: self.u8()? != 0,
            default_order: self.u8()?.min(1),
            separator: self.u8()?.min(2),
            keep_history: self.u8()? != 0,
            retention: self.u8()?.min(3),
            theme: self.u8()?.min(2),
            violet: self.u8()? != 0,
        })
    }

    fn clips(&mut self) -> Option<Vec<Clip>> {
        let count = self.u32()?;
        (0..count)
            .map(|_| {
                Some(Clip {
                    id: self.u32()?,
                    time: self.i64()?,
                    source: self.string()?,
                    text: self.string()?,
                })
            })
            .collect()
    }
}

// ---------- Envoi et réception ----------

pub fn send_command(to: HWND, from: HWND, command: &Command) -> bool {
    send(to, from, COMMAND, &command.encode())
}

pub fn send_state(to: HWND, from: HWND, state: &State) -> bool {
    send(to, from, STATE, &state.encode())
}

/// Envoie des octets à une fenêtre et attend qu'elle réponde 1 (« compris »).
fn send(to: HWND, from: HWND, kind: usize, bytes: &[u8]) -> bool {
    let data = COPYDATASTRUCT {
        dwData: kind,
        cbData: bytes.len() as u32,
        lpData: bytes.as_ptr() as *mut _,
    };
    let mut answer = 0;
    let sent = unsafe {
        SendMessageTimeoutW(
            to,
            WM_COPYDATA,
            from as usize,
            &raw const data as isize,
            SMTO_ABORTIFHUNG,
            TIMEOUT_MS,
            &mut answer,
        )
    };
    // Une ancienne version, qui ne connaît pas nos messages, répond 0.
    sent != 0 && answer == 1
}

/// Les données d'un message `WM_COPYDATA`, si elles sont du type attendu.
///
/// # Safety
/// `lparam` doit venir d'un message `WM_COPYDATA`.
unsafe fn received<'a>(lparam: LPARAM, kind: usize) -> Option<&'a [u8]> {
    unsafe {
        let data = (lparam as *const COPYDATASTRUCT).as_ref()?;
        if data.dwData != kind || data.lpData.is_null() {
            return None;
        }
        Some(std::slice::from_raw_parts(
            data.lpData.cast(),
            data.cbData as usize,
        ))
    }
}

/// # Safety
/// `lparam` doit venir d'un message `WM_COPYDATA`.
pub unsafe fn received_command(lparam: LPARAM) -> Option<Command> {
    Command::decode(unsafe { received(lparam, COMMAND) }?)
}

/// # Safety
/// `lparam` doit venir d'un message `WM_COPYDATA`.
pub unsafe fn received_state(lparam: LPARAM) -> Option<State> {
    State::decode(unsafe { received(lparam, STATE) }?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_survive_the_trip() {
        let settings = Settings {
            autostart: true,
            violet: true,
            retention: 1,
            ..Settings::default()
        };
        for command in [
            Command::Hello,
            Command::SetOrder(1),
            Command::PasteNext(70_000),
            Command::RemoveFromQueue(1),
            Command::ClearQueue,
            Command::Restore(2),
            Command::RemoveFromHistory(3),
            Command::ClearHistory,
            Command::SetSettings(settings),
            Command::Quit,
        ] {
            assert_eq!(Command::decode(&command.encode()), Some(command));
        }
    }

    #[test]
    fn state_survives_the_trip_and_damage_is_ignored() {
        let clip = |id, text: &str| Clip {
            id,
            time: 1_800_000_000,
            source: "Éditeur".to_string(),
            text: text.to_string(),
        };
        let state = State {
            order: 1,
            settings: Settings::default(),
            queue: vec![clip(1, "é€\r\n"), clip(2, "")],
            history: vec![clip(3, "a")],
        };
        let bytes = state.encode();
        assert_eq!(State::decode(&bytes), Some(state));
        for length in 0..bytes.len() {
            assert_eq!(State::decode(&bytes[..length]), None);
        }
    }
}
