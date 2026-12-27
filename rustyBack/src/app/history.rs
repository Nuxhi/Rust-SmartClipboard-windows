//! L'historique : tout ce qui a été copié, même après collage.
//!
//! Logique pure, sans appel à Windows (voir `storage.rs` pour le fichier).

use std::collections::VecDeque;

use super::protocol::Reader;

/// Au-delà, le plus ancien texte est oublié.
const MAX_ENTRIES: usize = 1000;
/// Les textes plus longs (en caractères) ne vont pas dans l'historique.
const MAX_LENGTH: usize = 100_000;

/// Les 8 premiers octets du fichier. Le dernier est la version du format : à
/// augmenter si le format change, en continuant à lire les anciennes versions.
const HEADER: [u8; 8] = *b"rusty\0\0\x02";

const DAY: i64 = 24 * 60 * 60;

#[derive(Clone, PartialEq, Debug)]
pub struct Entry {
    pub id: u32,
    /// Moment de la copie, en secondes depuis 1970.
    pub time: i64,
    /// L'application d'origine, vide si inconnue.
    pub source: String,
    pub text: Vec<u16>,
}

pub struct History {
    entries: VecDeque<Entry>,
}

impl History {
    pub const fn new() -> Self {
        Self {
            entries: VecDeque::new(),
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = &Entry> {
        self.entries.iter()
    }

    pub fn get(&self, id: u32) -> Option<&Entry> {
        self.entries.iter().find(|entry| entry.id == id)
    }

    pub fn push(&mut self, entry: Entry) {
        if entry.text.len() > MAX_LENGTH {
            return;
        }
        if self.entries.len() == MAX_ENTRIES {
            self.entries.pop_front();
        }
        self.entries.push_back(entry);
    }

    pub fn remove(&mut self, id: u32) {
        self.entries.retain(|entry| entry.id != id);
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// Oublie les textes trop vieux. `retention` est le choix fait dans les
    /// paramètres. Renvoie vrai si quelque chose a été oublié.
    pub fn forget_old(&mut self, retention: u8, now: i64) -> bool {
        let days = match retention {
            0 => 1,
            1 => 7,
            2 => 30,
            _ => return false, // sans limite
        };
        let before = self.entries.len();
        self.entries.retain(|entry| now - entry.time < days * DAY);
        self.entries.len() != before
    }

    /// Le contenu du fichier d'historique.
    pub fn encode(&self) -> Vec<u8> {
        let mut bytes = HEADER.to_vec();
        for entry in &self.entries {
            bytes.extend(entry.time.to_le_bytes());
            bytes.extend((entry.source.len() as u32).to_le_bytes());
            bytes.extend(entry.source.as_bytes());
            bytes.extend((entry.text.len() as u32).to_le_bytes());
            bytes.extend(entry.text.iter().flat_map(|unit| unit.to_le_bytes()));
        }
        bytes
    }

    /// Relit le fichier. Les textes reçoivent les numéros 1, 2, 3...
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let mut history = Self::new();
        // La première version n'avait ni en-tête, ni application d'origine.
        let (has_source, content) = match bytes.strip_prefix(&HEADER) {
            Some(content) => (true, content),
            None => (false, bytes),
        };
        let mut reader = Reader(content);
        let mut id = 0;
        while !reader.0.is_empty() {
            let time = reader.i64()?;
            let source = if has_source {
                reader.string()?
            } else {
                String::new()
            };
            let length = reader.u32()?;
            let text = reader.bytes(length as usize * 2)?;
            id += 1;
            history.push(Entry {
                id,
                time,
                source,
                text: text
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|pair| u16::from_le_bytes(*pair))
                    .collect(),
            });
        }
        Some(history)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn history() -> History {
        let mut history = History::new();
        for (id, time) in [(1, 0), (2, 5 * DAY), (3, 6 * DAY)] {
            history.push(Entry {
                id,
                time,
                source: "Éditeur".to_string(),
                text: "é€".encode_utf16().collect(),
            });
        }
        history
    }

    fn ids(history: &History) -> Vec<u32> {
        history.iter().map(|entry| entry.id).collect()
    }

    #[test]
    fn old_entries_are_forgotten() {
        let mut history = history();
        assert!(!history.forget_old(3, 1000 * DAY));
        assert!(history.forget_old(0, 6 * DAY)); // « 5 jours » a pile 24 h
        assert_eq!(ids(&history), [3]);
    }

    #[test]
    fn file_content_survives_the_trip() {
        let history = history();
        let bytes = history.encode();
        let read = History::decode(&bytes).unwrap();
        assert_eq!(read.entries, history.entries);
        assert!(History::decode(&bytes[..bytes.len() - 1]).is_none());
    }

    #[test]
    fn first_version_is_still_readable() {
        let mut bytes = 1_800_000_000i64.to_le_bytes().to_vec();
        bytes.extend(2u32.to_le_bytes());
        bytes.extend("ok".encode_utf16().flat_map(u16::to_le_bytes));
        let history = History::decode(&bytes).unwrap();
        let entry = history.get(1).unwrap();
        assert_eq!(String::from_utf16(&entry.text).unwrap(), "ok");
        assert_eq!((entry.time, entry.source.as_str()), (1_800_000_000, ""));
        assert!(History::decode(&[]).unwrap().entries.is_empty());
    }

    #[test]
    fn size_is_limited() {
        let mut history = History::new();
        for id in 0..=MAX_ENTRIES as u32 {
            history.push(Entry {
                id,
                time: 0,
                source: String::new(),
                text: vec![65],
            });
        }
        history.push(Entry {
            id: 9999,
            time: 0,
            source: String::new(),
            text: vec![65; MAX_LENGTH + 1],
        });
        assert_eq!(history.entries.len(), MAX_ENTRIES);
        assert!(history.get(0).is_none() && history.get(9999).is_none());
    }
}
