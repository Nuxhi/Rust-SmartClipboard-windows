//! Les textes affichés : la liste à coller et l'historique.
//!
//! Logique pure, sans interface ni Windows, donc testable avec `cargo test`.

use chrono::{DateTime, Local};

use super::{dates, kind, protocol};

#[derive(Clone, Debug, PartialEq)]
pub struct Clip {
    pub id: i32,
    pub text: String,
    /// Lien, Code, Texte...
    pub kind: String,
    /// L'application d'origine, vide si inconnue.
    pub source: String,
    pub time: DateTime<Local>,
}

impl From<protocol::Clip> for Clip {
    fn from(clip: protocol::Clip) -> Self {
        Self {
            id: clip.id as i32,
            kind: kind::detect(&clip.text).to_string(),
            source: clip.source,
            time: dates::from_seconds(clip.time),
            text: clip.text,
        }
    }
}

/// Les textes copiés le même jour.
pub struct Day<'a> {
    pub label: String,
    pub clips: Vec<&'a Clip>,
}

#[derive(Default)]
pub struct Store {
    /// La liste à coller, du plus ancien au plus récent.
    queue: Vec<Clip>,
    history: Vec<Clip>,
}

impl Store {
    /// Les textes envoyés par rustyBack.
    pub fn new(queue: Vec<protocol::Clip>, history: Vec<protocol::Clip>) -> Self {
        let convert = |clips: Vec<protocol::Clip>| clips.into_iter().map(Clip::from).collect();
        Self {
            queue: convert(queue),
            history: convert(history),
        }
    }

    /// La liste dans l'ordre où elle sera collée.
    pub fn queue(&self, newest_first: bool) -> Vec<&Clip> {
        if newest_first {
            self.queue.iter().rev().collect()
        } else {
            self.queue.iter().collect()
        }
    }

    pub fn history_is_empty(&self) -> bool {
        self.history.is_empty()
    }

    /// L'historique groupé par jour, du plus récent au plus ancien,
    /// limité aux textes qui contiennent `query`.
    pub fn history(&self, query: &str, now: DateTime<Local>) -> Vec<Day<'_>> {
        let query = search_key(query.trim());
        let mut found: Vec<&Clip> = self
            .history
            .iter()
            .filter(|clip| {
                [&clip.text, &clip.kind, &clip.source]
                    .iter()
                    .any(|text| search_key(text).contains(&query))
            })
            .collect();
        found.sort_by_key(|clip| std::cmp::Reverse(clip.time));

        found
            .chunk_by(|a, b| a.time.date_naive() == b.time.date_naive())
            .map(|clips| Day {
                label: dates::day_label(clips[0].time.date_naive(), now.date_naive()),
                clips: clips.to_vec(),
            })
            .collect()
    }
}

/// Texte simplifié pour la recherche : sans majuscules ni accents.
fn search_key(text: &str) -> String {
    let mut key = String::with_capacity(text.len());
    for letter in text.chars().flat_map(char::to_lowercase) {
        match letter {
            'à' | 'â' | 'ä' | 'á' | 'ã' => key.push('a'),
            'é' | 'è' | 'ê' | 'ë' => key.push('e'),
            'î' | 'ï' | 'í' => key.push('i'),
            'ô' | 'ö' | 'ó' | 'õ' => key.push('o'),
            'ù' | 'û' | 'ü' | 'ú' => key.push('u'),
            'ÿ' => key.push('y'),
            'ç' => key.push('c'),
            'ñ' => key.push('n'),
            'œ' => key.push_str("oe"),
            'æ' => key.push_str("ae"),
            '’' => key.push('\''),
            other => key.push(other),
        }
    }
    key
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn at(day: u32, hour: u32) -> DateTime<Local> {
        Local.with_ymd_and_hms(2026, 3, day, hour, 0, 0).unwrap()
    }

    fn clip(id: u32, text: &str, time: DateTime<Local>) -> protocol::Clip {
        protocol::Clip {
            id,
            time: time.timestamp(),
            source: "Éditeur".to_string(),
            text: text.to_string(),
        }
    }

    fn store() -> Store {
        let history = vec![
            clip(1, "ancien", at(1, 9)),
            clip(2, "Déjà vu", at(9, 9)),
            clip(3, "https://matin.fr", at(10, 8)),
            clip(4, "midi", at(10, 12)),
        ];
        let queue = ["1", "2", "3"].map(|text| clip(5, text, at(1, 1)));
        Store::new(queue.to_vec(), history)
    }

    fn texts(clips: &[&Clip]) -> Vec<String> {
        clips.iter().map(|clip| clip.text.clone()).collect()
    }

    #[test]
    fn queue_follows_order() {
        let store = store();
        assert_eq!(texts(&store.queue(false)), ["1", "2", "3"]);
        assert_eq!(texts(&store.queue(true)), ["3", "2", "1"]);
    }

    #[test]
    fn history_is_grouped_newest_first() {
        let store = store();
        let days = store.history("", at(10, 15));
        let labels: Vec<_> = days.iter().map(|day| day.label.as_str()).collect();
        assert_eq!(labels, ["Aujourd’hui", "Hier", "1er mars 2026"]);
        assert_eq!(texts(&days[0].clips), ["midi", "https://matin.fr"]);
    }

    #[test]
    fn search_ignores_accents_and_case() {
        let store = store();
        assert_eq!(store.history("DEJA", at(10, 15)).len(), 1);
        assert_eq!(
            texts(&store.history("lien", at(10, 15))[0].clips),
            ["https://matin.fr"]
        );
        assert_eq!(store.history("editeur", at(10, 15)).len(), 3);
        assert!(store.history("introuvable", at(10, 15)).is_empty());
    }
}
