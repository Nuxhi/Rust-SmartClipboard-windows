//! La liste des textes copiés, en attente d'être collés.
//!
//! Aucun appel à Windows ici : c'est de la logique pure, donc testable
//! avec `cargo test`.

use std::collections::VecDeque;

/// Au-delà, le plus ancien texte est oublié (évite de remplir la mémoire
/// si on copie toute la journée sans jamais coller).
const MAX_ITEMS: usize = 500;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PasteOrder {
    /// 1 2 3 : le premier copié est collé en premier.
    OldestFirst,
    /// 3 2 1 : le dernier copié est collé en premier.
    NewestFirst,
}

/// Un texte copié. On le garde en UTF-16, le format de Windows,
/// pour ne jamais avoir à le convertir.
pub struct Item {
    pub id: u32,
    /// Moment de la copie, en secondes depuis 1970.
    pub time: i64,
    /// L'application d'origine, vide si inconnue.
    pub source: String,
    pub text: Vec<u16>,
    /// Numéro de version du presse-papiers au moment de la copie. S'il n'a pas
    /// changé au moment de coller, le texte est encore dans le presse-papiers.
    pub sequence: u32,
}

pub struct Queue {
    items: VecDeque<Item>,
    pub order: PasteOrder,
}

impl Queue {
    pub const fn new() -> Self {
        Self {
            items: VecDeque::new(),
            order: PasteOrder::OldestFirst,
        }
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }

    pub fn push(&mut self, item: Item) {
        if self.items.len() == MAX_ITEMS {
            self.items.pop_front();
        }
        self.items.push_back(item);
    }

    pub fn iter(&self) -> impl Iterator<Item = &Item> {
        self.items.iter()
    }

    pub fn remove(&mut self, id: u32) -> Option<Item> {
        let index = self.items.iter().position(|item| item.id == id)?;
        self.items.remove(index)
    }

    /// Fait passer un texte devant les autres : il sera collé en premier.
    pub fn move_first(&mut self, id: u32) {
        if let Some(item) = self.remove(id) {
            self.put_back(item);
        }
    }

    /// Le dernier texte copié, s'il n'a pas encore été collé.
    pub fn last_mut(&mut self) -> Option<&mut Item> {
        self.items.back_mut()
    }

    /// Retire et renvoie le prochain texte à coller, selon l'ordre choisi.
    pub fn take_next(&mut self) -> Option<Item> {
        match self.order {
            PasteOrder::OldestFirst => self.items.pop_front(),
            PasteOrder::NewestFirst => self.items.pop_back(),
        }
    }

    /// Remet un texte pris par `take_next` à sa place (si le collage a échoué).
    pub fn put_back(&mut self, item: Item) {
        match self.order {
            PasteOrder::OldestFirst => self.items.push_front(item),
            PasteOrder::NewestFirst => self.items.push_back(item),
        }
    }

    /// Les textes dans l'ordre où ils seront collés, le prochain en premier.
    pub fn upcoming(&self) -> Vec<&[u16]> {
        let texts = self.items.iter().map(|item| &item.text[..]);
        match self.order {
            PasteOrder::OldestFirst => texts.collect(),
            PasteOrder::NewestFirst => texts.rev().collect(),
        }
    }

    /// Tous les textes réunis en un seul, selon l'ordre choisi.
    pub fn join_all(&self, separator: &[u16]) -> Vec<u16> {
        self.upcoming().join(separator)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(text: &str) -> Item {
        Item {
            id: text.parse().unwrap_or(0),
            time: 0,
            source: String::new(),
            text: text.encode_utf16().collect(),
            sequence: 0,
        }
    }

    fn queue_123(order: PasteOrder) -> Queue {
        let mut queue = Queue::new();
        queue.order = order;
        for text in ["1", "2", "3"] {
            queue.push(item(text));
        }
        queue
    }

    fn drain(queue: &mut Queue) -> Vec<String> {
        std::iter::from_fn(|| queue.take_next())
            .map(|i| String::from_utf16(&i.text).unwrap())
            .collect()
    }

    #[test]
    fn oldest_first_gives_1_2_3() {
        assert_eq!(
            drain(&mut queue_123(PasteOrder::OldestFirst)),
            ["1", "2", "3"]
        );
    }

    #[test]
    fn newest_first_gives_3_2_1() {
        assert_eq!(
            drain(&mut queue_123(PasteOrder::NewestFirst)),
            ["3", "2", "1"]
        );
    }

    #[test]
    fn order_can_change_midway() {
        let mut queue = queue_123(PasteOrder::OldestFirst);
        assert_eq!(queue.take_next().unwrap().text, item("1").text);
        queue.order = PasteOrder::NewestFirst;
        assert_eq!(drain(&mut queue), ["3", "2"]);
    }

    #[test]
    fn put_back_keeps_order() {
        for order in [PasteOrder::OldestFirst, PasteOrder::NewestFirst] {
            let mut queue = queue_123(order);
            let taken = queue.take_next().unwrap();
            queue.put_back(taken);
            assert_eq!(drain(&mut queue), drain(&mut queue_123(order)));
        }
    }

    #[test]
    fn join_all_follows_order() {
        let separator: Vec<u16> = ", ".encode_utf16().collect();
        let join = |order| String::from_utf16(&queue_123(order).join_all(&separator)).unwrap();
        assert_eq!(join(PasteOrder::OldestFirst), "1, 2, 3");
        assert_eq!(join(PasteOrder::NewestFirst), "3, 2, 1");
    }

    #[test]
    fn upcoming_announces_what_will_be_pasted() {
        for order in [PasteOrder::OldestFirst, PasteOrder::NewestFirst] {
            let mut queue = queue_123(order);
            queue.move_first(2);
            let announced: Vec<String> = queue
                .upcoming()
                .into_iter()
                .map(|text| String::from_utf16(text).unwrap())
                .collect();
            assert_eq!(announced, drain(&mut queue));
        }
    }

    #[test]
    fn a_chosen_text_goes_first() {
        let mut queue = queue_123(PasteOrder::OldestFirst);
        queue.move_first(3);
        queue.move_first(42); // inconnu : sans effet
        assert_eq!(drain(&mut queue), ["3", "1", "2"]);
        let mut queue = queue_123(PasteOrder::NewestFirst);
        queue.move_first(1);
        assert_eq!(drain(&mut queue), ["1", "3", "2"]);
    }

    #[test]
    fn oldest_is_dropped_when_full() {
        let mut queue = Queue::new();
        for i in 0..=MAX_ITEMS {
            queue.push(item(&i.to_string()));
        }
        assert_eq!(queue.len(), MAX_ITEMS);
        assert_eq!(queue.take_next().unwrap().text, item("1").text);
    }
}
