//! What ties creatures together besides what their own lore says: those whose
//! lore names them, and those of the same family (a goblin and its boss).
//! Found for all of them at once, since it takes reading every creature's
//! lore (see [`Library::creature_ties`]).

use crate::creature_links::{book_of, key, of_book, Counted, Names};
use crate::library::Library;
use std::collections::{BTreeMap, HashMap, HashSet};

/// A piece of lore about more creatures than this is about a place or a
/// people, and they are no family for it.
const KIN: usize = 12;

#[derive(Debug, Default)]
pub struct Ties {
    named_by: HashMap<String, Vec<Vec<String>>>,
    family: HashMap<String, Vec<Vec<String>>>,
}

/// Is a name found in a book's text that of the creature it is read for?
pub fn is_own(lib: &Library, ids: &[String], id: &str, book: &str) -> bool {
    ids.iter().any(|i| i == id) || of_book(lib, ids, book).iter().any(|i| i == id)
}

/// These with those of one name together, never one that has `id`'s own name.
fn by_name<'a>(lib: &Library, id: &str, ids: impl Iterator<Item = &'a String>) -> Vec<Vec<String>> {
    let name = |id: &str| lib.creatures.get(id).map(|c| key(&c.name));
    let own = name(id);
    let mut at: HashMap<String, usize> = HashMap::new();
    let mut out: Vec<Vec<String>> = Vec::new();
    for other in ids {
        let Some(n) = name(other).filter(|n| Some(n) != own.as_ref()) else { continue };
        let i = *at.entry(n).or_insert_with(|| {
            out.push(Vec::new());
            out.len() - 1
        });
        if !out[i].contains(other) {
            out[i].push(other.clone());
        }
    }
    out
}

impl Ties {
    pub fn new(lib: &Library) -> Self {
        let names = lib.creature_names();
        Ties { named_by: named_by(lib, names), family: family(lib, names) }
    }

    /// Those whose lore names this creature, the ones it has most to do with
    /// first. Creatures of one name are together.
    pub fn named_by(&self, id: &str) -> &[Vec<String>] {
        self.named_by.get(id).map(Vec::as_slice).unwrap_or_default()
    }

    /// Those of its family, by name.
    pub fn family(&self, id: &str) -> &[Vec<String>] {
        self.family.get(id).map(Vec::as_slice).unwrap_or_default()
    }
}

fn named_by(lib: &Library, names: &Names) -> HashMap<String, Vec<Vec<String>>> {
    // who is named, by whom: how many that lore is about, and how often
    let mut all: HashMap<String, BTreeMap<String, (usize, usize)>> = HashMap::new();
    let mut add = |found: &Counted, book: &str, about: &[String]| {
        for (ids, times) in found {
            let meant = of_book(lib, ids, book);
            for by in about.iter().filter(|by| lib.creatures.contains_key(*by) && !ids.contains(by) && !meant.contains(by)) {
                for id in &meant {
                    let e = all.entry(id.clone()).or_default().entry(by.clone()).or_insert((usize::MAX, 0));
                    *e = (e.0.min(about.len()), e.1 + times);
                }
            }
        }
    };
    for (l, found) in lib.creature_lore.iter().zip(names.in_books(lib)) {
        add(&found, &l.book, &l.creatures);
    }
    for c in lib.creatures.values().filter(|c| !c.lore.trim().is_empty()) {
        add(&names.count(&c.lore), book_of(lib, &c.id), std::slice::from_ref(&c.id));
    }
    all.into_iter()
        .map(|(id, by)| {
            let mut v: Vec<_> = by.into_iter().collect();
            v.sort_by_key(|(_, (shared, times))| (*shared, std::cmp::Reverse(*times)));
            let groups = by_name(lib, &id, v.iter().map(|(by, _)| by));
            (id, groups)
        })
        .collect()
}

fn family(lib: &Library, names: &Names) -> HashMap<String, Vec<Vec<String>>> {
    // each family: a creature and those with its name in theirs, those with
    // the same two last words ("red dragon"), and those of one piece of lore
    let mut with: BTreeMap<String, HashSet<&String>> = BTreeMap::new();
    for c in lib.creatures.values() {
        let w = names.words_of(&c.name);
        for n in 1..w.len() {
            for part in [&w[..n], &w[w.len() - n..]] {
                let base = names.base(part);
                if !base.is_empty() && !base.contains(&c.id) {
                    let f = with.entry(format!("of {}", base[0])).or_default();
                    f.extend(base.iter().filter_map(|b| lib.creatures.get(b)).map(|b| &b.id));
                    f.insert(&c.id);
                }
            }
        }
        if w.len() > 2 {
            with.entry(format!("end {}", w[w.len() - 2..].join(" "))).or_default().insert(&c.id);
        }
    }
    for (i, l) in lib.creature_lore.iter().enumerate().filter(|(_, l)| l.creatures.len() <= KIN) {
        with.entry(format!("lore {i}")).or_default().extend(l.creatures.iter().filter_map(|id| lib.creatures.get(id)).map(|c| &c.id));
    }
    let mut kin: HashMap<&String, HashSet<&String>> = HashMap::new();
    for f in with.values().filter(|f| f.len() > 1) {
        for id in f {
            kin.entry(id).or_default().extend(f.iter().filter(|o| *o != id));
        }
    }
    kin.into_iter()
        .map(|(id, others)| {
            let mut v: Vec<&String> = others.into_iter().collect();
            v.sort_by_key(|o| (key(&lib.creatures[*o].name), *o));
            (id.clone(), by_name(lib, id, v.into_iter()))
        })
        .filter(|(_, v)| !v.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::creature_lore::Lore;
    use crate::{Creature, Entry};

    fn lib(all: &[(&str, &str, &str)], lore: &[(&[&str], &str)]) -> Library {
        let mut l = Library::default();
        for (id, name, lore) in all {
            l.insert(Entry::Creature(Creature { id: id.to_string(), name: name.to_string(), lore: lore.to_string(), ..Default::default() }), None);
        }
        let piece = |(ids, text): &(&[&str], &str)| Lore { creatures: ids.iter().map(|s| s.to_string()).collect(), text: text.to_string(), ..Default::default() };
        l.creature_lore = std::sync::Arc::new(lore.iter().map(piece).collect());
        l
    }

    #[test]
    fn a_creature_named_in_lore_knows_by_whom() {
        let l = lib(
            &[("newt", "Newt", "Newts fear the toad."), ("toad", "Toad", ""), ("eel", "Eel", ""), ("frog", "Frog", ""), ("old_a", "Old One", ""), ("old_b", "Old One", "")],
            &[(&["eel", "frog"], "Toads. And toads."), (&["old_a"], "A toad."), (&["old_b"], "A toad."), (&["gone"], "A toad.")],
        );
        // a piece about one alone counts for more; two of one name are together
        let by = l.creature_ties().named_by("toad");
        assert_eq!(by, [vec!["newt"], vec!["old_a", "old_b"], vec!["eel"], vec!["frog"]]);
        assert!(l.creature_ties().named_by("newt").is_empty(), "never itself");
    }

    #[test]
    fn a_family_shares_a_name_or_a_piece_of_lore() {
        let many: Vec<(String, String)> = (0..KIN + 1).map(|n| (format!("x{n}"), format!("Thing{n}"))).collect();
        let mut all = vec![
            ("newt", "Newt", ""), ("king", "Newt King", ""), ("giant", "Giant Newt", ""), ("newtling", "Newtling", ""), ("knight", "Knight", ""), ("mud_knight", "Mud Knight", ""),
            ("old_bog", "Old Bog Eel", ""), ("wee_bog", "Wee Bog Eel", ""), ("toad", "Toad", ""), ("frog", "Frog", ""),
        ];
        all.extend(many.iter().map(|(a, b)| (a.as_str(), b.as_str(), "")));
        let crowd: Vec<&str> = many.iter().map(|m| m.0.as_str()).collect();
        let l = lib(&all, &[(&["toad", "frog"], "Hoppers."), (&crowd, "A whole town.")]);
        let kin = |id: &str| l.creature_ties().family(id).concat();
        assert_eq!(kin("newt"), ["giant", "king"]);
        assert_eq!(kin("king"), ["giant", "newt"]);
        assert_eq!(kin("old_bog"), ["wee_bog"]);
        assert_eq!(kin("toad"), ["frog"]);
        // a word inside another, an everyday word, and too many in one piece
        assert!(kin("newtling").is_empty() && kin("mud_knight").is_empty() && kin("x0").is_empty());
    }

    #[test]
    fn a_new_creature_is_tied_at_once() {
        let mut l = lib(&[("newt", "Newt", "")], &[]);
        assert!(l.creature_ties().family("newt").is_empty());
        l.insert(Entry::Creature(Creature { id: "king".into(), name: "Newt King".into(), lore: "King of newts.".into(), ..Default::default() }), None);
        assert_eq!((l.creature_ties().family("newt"), l.creature_ties().named_by("newt")), (&[vec!["king".to_string()]][..], &[vec!["king".to_string()]][..]));
    }
}
