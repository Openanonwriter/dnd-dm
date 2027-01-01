//! Which creatures work with which, as the DM set it: those put in a
//! creature's "Works with" by hand, and those taken out of it. The rest of
//! that list is found in its lore ([`crate::creature_links`]). Kept in the
//! DM's homebrew folder, apart from the books, so changing a book's files
//! leaves it alone. Players never get it.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const FILE: &str = "works_with.toml";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct WorksWith {
    /// Put together by the DM, by id: each is in the other's list.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pairs: Vec<[String; 2]>,
    /// Taken out of a creature's list, though its lore names them.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub removed: BTreeMap<String, Vec<String>>,
}

impl WorksWith {
    pub fn parse(text: &str) -> anyhow::Result<Self> {
        Ok(toml::from_str(text)?)
    }

    /// Another folder's list on top of this one.
    pub fn extend(&mut self, other: WorksWith) {
        for [a, b] in other.pairs {
            if !self.with(&a).any(|x| x == b) {
                self.pairs.push([a, b]);
            }
        }
        for (id, gone) in other.removed {
            self.remove(&id, &gone);
        }
    }

    /// Those the DM put with this creature, in the order they were.
    pub fn with<'a>(&'a self, id: &'a str) -> impl Iterator<Item = &'a str> + 'a {
        self.pairs.iter().filter_map(move |[a, b]| if a == id { Some(b.as_str()) } else if b == id { Some(a.as_str()) } else { None })
    }

    pub fn is_removed(&self, id: &str, who: &str) -> bool {
        self.removed.get(id).is_some_and(|l| l.iter().any(|x| x == who))
    }

    /// Put two together: each is in the other's list, taken out before or not.
    pub fn add(&mut self, id: &str, who: &str) {
        if id == who {
            return;
        }
        self.put_back(id, who);
        self.put_back(who, id);
        if !self.with(id).any(|x| x == who) {
            self.pairs.push([id.to_string(), who.to_string()]);
        }
    }

    /// Take creatures out of one's list. One put there by hand goes from both.
    pub fn remove(&mut self, id: &str, who: &[String]) {
        self.pairs.retain(|[a, b]| !(a == id && who.contains(b) || b == id && who.contains(a)));
        let gone = self.removed.entry(id.to_string()).or_default();
        gone.extend(who.iter().filter(|w| w.as_str() != id).cloned());
        gone.sort();
        gone.dedup();
        if gone.is_empty() {
            self.removed.remove(id);
        }
    }

    /// Undo taking one out.
    pub fn put_back(&mut self, id: &str, who: &str) {
        if let Some(l) = self.removed.get_mut(id) {
            l.retain(|x| x != who);
            if l.is_empty() {
                self.removed.remove(id);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn put_together_taken_out_and_put_back() {
        let mut w = WorksWith::default();
        w.add("king", "newt");
        w.add("newt", "king");
        w.add("king", "king");
        assert_eq!((w.with("king").collect::<Vec<_>>(), w.with("newt").collect::<Vec<_>>()), (vec!["newt"], vec!["king"]));
        // taken out of one, it leaves both, and only that one says so
        w.remove("king", &["newt".into(), "toad".into()]);
        assert!(w.pairs.is_empty() && w.is_removed("king", "newt") && w.is_removed("king", "toad") && !w.is_removed("newt", "king"));
        let again = WorksWith::parse(&toml::to_string_pretty(&w).unwrap()).unwrap();
        assert_eq!(again, w);
        w.put_back("king", "toad");
        assert!(!w.is_removed("king", "toad"));
        // putting them together from the other side counts as well
        w.add("newt", "king");
        assert!(w.removed.is_empty() && w.with("king").eq(["newt"]));
        let mut all = again;
        all.extend(w);
        assert_eq!(all.pairs.len(), 1);
        assert_eq!(WorksWith::parse("").unwrap(), WorksWith::default());
    }
}
