//! A deck of chance encounters a book can bring (`encounter_cards/` in a
//! book): a scene the party stumbles on while travelling, how it develops,
//! how it ends, and the creatures it calls for at the party's level.
//!
//! The DM draws one at random or picks one on the Tarot screen, and can put
//! its creatures straight into the fight.

use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// The folder a book keeps its encounter deck in.
pub const ENCOUNTER_FOLDER: &str = "encounter_cards";

/// One card.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct EncounterCard {
    /// Made from the name when left out.
    #[serde(default)]
    pub id: String,
    pub name: String,
    /// Trivial, Easy, Medium, Hard or Deadly.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub difficulty: String,
    /// What the party comes upon.
    #[serde(default)]
    pub setup: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub development: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub outcome: String,
    /// The creatures it calls for, by the party's level.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub foes: Vec<Foe>,
    /// Other creatures it names (a familiar to bond with), by id.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub creatures: Vec<String>,
    /// Items it names, by id.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
}

/// Creatures for parties of at least some level.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Foe {
    /// The lowest party level they are for (the highest level a party has
    /// reached wins); 0 or 1: any party.
    #[serde(default)]
    pub level: u32,
    /// What the card calls them ("Violet Fungus").
    pub name: String,
    /// The creature's id in the library, when there is one.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub creature: String,
    /// How many: a number, dice ("1d4"), "party" (one per character) or
    /// "level" (the party's level).
    #[serde(default = "one")]
    pub count: String,
}

fn one() -> String {
    "1".into()
}

impl Foe {
    /// How many come, for a party of so many characters at this level.
    pub fn how_many(&self, party: u32, level: u32, rng: &mut Rng) -> u32 {
        match self.count.trim() {
            "party" => party.max(1),
            "level" => level.max(1),
            c => c.parse().ok().or_else(|| crate::expr::roll(c, &crate::expr::Env::new(), rng).ok().map(|r| r.int().max(0) as u32)).unwrap_or(1),
        }
    }
}

impl EncounterCard {
    /// The creatures for a party of this level: those of the highest tier it
    /// has reached.
    pub fn foes_for(&self, level: u32) -> Vec<&Foe> {
        let tier = self.foes.iter().map(|f| f.level).filter(|l| *l <= level.max(1)).max();
        self.foes.iter().filter(|f| Some(f.level) == tier || (f.level <= 1 && tier.is_none())).collect()
    }

    /// The level tiers it has, lowest first ([1, 6, 12]).
    pub fn tiers(&self) -> Vec<u32> {
        let mut t: Vec<u32> = self.foes.iter().map(|f| f.level.max(1)).collect();
        t.sort();
        t.dedup();
        t
    }
}

/// A deck file.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EncounterDeckFile {
    #[serde(default)]
    pub name: String,
    /// How to use it (shown above the cards).
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub cards: Vec<EncounterCard>,
}

/// Every encounter card the loaded books bring.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EncounterDeck {
    pub name: String,
    pub description: String,
    pub cards: Vec<EncounterCard>,
    /// The book it came from.
    pub book: String,
}

impl EncounterDeck {
    pub fn card(&self, id: &str) -> Option<&EncounterCard> {
        self.cards.iter().find(|c| c.id == id)
    }

    pub fn is_empty(&self) -> bool {
        self.cards.iter().all(|c| c.hidden)
    }

    /// Take in a file: a card with an id already held replaces it.
    pub fn add(&mut self, file: EncounterDeckFile, book: &str) {
        if !file.name.is_empty() {
            self.name = file.name;
        }
        if !file.description.is_empty() {
            self.description = file.description;
        }
        if self.book.is_empty() {
            self.book = book.to_string();
        }
        for mut c in file.cards {
            if c.id.is_empty() {
                c.id = crate::tokens::token_id(&c.name);
            }
            match self.cards.iter_mut().find(|o| o.id == c.id) {
                Some(o) => *o = c,
                None => self.cards.push(c),
            }
        }
    }

    /// Read every `.toml` in a book's `encounter_cards/` folder; returns warnings.
    pub fn load_folder(&mut self, dir: &Path, book: &str) -> Vec<String> {
        let mut warnings = Vec::new();
        let Ok(rd) = std::fs::read_dir(dir) else { return warnings };
        let mut files: Vec<_> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().map(|x| x == "toml").unwrap_or(false)).collect();
        files.sort();
        for f in files {
            match std::fs::read_to_string(&f).map_err(|e| e.to_string()).and_then(|t| toml::from_str::<EncounterDeckFile>(&t).map_err(|e| e.to_string())) {
                Ok(file) => self.add(file, book),
                Err(e) => warnings.push(format!("{}: {e}", f.display())),
            }
        }
        warnings
    }

    /// A card at random, leaving out hidden ones and those in `skip` (unless
    /// that leaves none).
    pub fn draw(&self, skip: &[String], rng: &mut Rng) -> Option<&EncounterCard> {
        let mut pool: Vec<&EncounterCard> = self.cards.iter().filter(|c| !c.hidden && !skip.contains(&c.id)).collect();
        if pool.is_empty() {
            pool = self.cards.iter().filter(|c| !c.hidden).collect();
        }
        if pool.is_empty() {
            return None;
        }
        let n = (rng.roll_die(pool.len() as u32) - 1) as usize;
        Some(pool[n])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_party_level_picks_the_foes() {
        let file: EncounterDeckFile = toml::from_str(
            r#"
            [[cards]]
            name = "Toll Bridge"
            difficulty = "Hard"
            setup = "A gate across the bridge."
            foes = [
              { level = 1, name = "Bandit", creature = "bandit", count = "4" },
              { level = 6, name = "Toll Keeper", count = "4" },
              { level = 12, name = "Bandit Captain", creature = "bandit_captain", count = "party" },
              { level = 1, name = "Mastiff", creature = "mastiff" },
            ]
            "#,
        )
        .unwrap();
        let mut d = EncounterDeck::default();
        d.add(file, "Test");
        let c = d.card("toll_bridge").expect("id from the name");
        let names = |l| c.foes_for(l).iter().map(|f| f.name.clone()).collect::<Vec<_>>();
        assert_eq!(names(3), ["Bandit", "Mastiff"]);
        assert_eq!(names(7), ["Toll Keeper"]);
        assert_eq!(names(20), ["Bandit Captain"]);
        assert_eq!(c.tiers(), [1, 6, 12]);
        let mut rng = Rng::seeded(3);
        assert_eq!(c.foes_for(12)[0].how_many(5, 12, &mut rng), 5);
        assert!(d.draw(&[], &mut rng).is_some());
        assert_eq!(d.draw(&["toll_bridge".into()], &mut rng).map(|c| c.id.as_str()), Some("toll_bridge"));
    }
}
