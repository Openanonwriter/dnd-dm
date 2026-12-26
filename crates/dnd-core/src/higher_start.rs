//! Starting above 1st level: the gold and magic items a new character gets
//! by level and by how much magic the campaign has (a book's table, from
//! `higher_level_start.toml` files). The server rolls the gold when it
//! makes the character; the player picks the items while building.

use crate::library::Library;
use crate::model::{Character, InventoryItem, Item};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const FILE: &str = "higher_level_start.toml";

/// How much magic a campaign has (a campaign setting).
pub const MAGIC: [(&str, &str); 3] = [("low", "Low magic"), ("standard", "Standard"), ("high", "High magic")];

/// Where a draft keeps the magic items picked ("id,id"): the upload carries
/// it in the character's `custom`, and the server reads it there.
pub const PICKS_KEY: &str = "_magic_items";

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct HigherStart {
    pub rows: Vec<Row>,
}

/// What a character of these levels starts with in a campaign of this much
/// magic, besides the normal starting equipment.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Row {
    /// Lowest and highest level.
    pub levels: (u32, u32),
    /// low | standard | high
    pub magic: String,
    /// Gold pieces, plus dice of them ("1d10x25").
    pub gold: u32,
    pub dice: String,
    /// Magic items to pick, by rarity: { uncommon = 2, rare = 1 }.
    pub items: BTreeMap<String, u32>,
}

impl HigherStart {
    pub fn parse(text: &str) -> anyhow::Result<Self> {
        let h: HigherStart = toml::from_str(text)?;
        for r in &h.rows {
            anyhow::ensure!(MAGIC.iter().any(|m| m.0 == r.magic), "levels {}-{}: magic \"{}\" is not low, standard or high", r.levels.0, r.levels.1, r.magic);
            anyhow::ensure!(r.dice.trim().is_empty() || crate::weather::change(&r.dice, &mut Rng::seeded(1)).is_some(), "levels {}-{}: can't read \"{}\" as dice", r.levels.0, r.levels.1, r.dice);
        }
        Ok(h)
    }

    /// Another file's rows replace these by levels and magic.
    pub fn add(&mut self, other: HigherStart) {
        for r in other.rows {
            match self.rows.iter_mut().find(|x| x.levels.0 == r.levels.0 && x.magic == r.magic) {
                Some(x) => *x = r,
                None => self.rows.push(r),
            }
        }
    }

    pub fn row(&self, level: u32, magic: &str) -> Option<&Row> {
        self.rows.iter().find(|r| r.magic == magic && (r.levels.0..=r.levels.1).contains(&level))
    }

    /// The rows for a campaign's magic (what the player app is sent).
    pub fn for_magic(&self, magic: &str) -> Vec<Row> {
        self.rows.iter().filter(|r| r.magic == magic).cloned().collect()
    }
}

impl Row {
    /// "500 gp + 1d10x25 gp, 1 uncommon magic item"
    pub fn text(&self) -> String {
        let mut parts = Vec::new();
        if self.gold > 0 || !self.dice.is_empty() {
            parts.push(match (self.gold, self.dice.trim()) {
                (g, "") => format!("{g} gp"),
                (0, d) => format!("{d} gp"),
                (g, d) => format!("{g} gp + {d} gp"),
            });
        }
        for (rarity, n) in self.items.iter().filter(|(_, n)| **n > 0) {
            parts.push(format!("{n} {rarity} magic item{}", if *n == 1 { "" } else { "s" }));
        }
        parts.join(", ")
    }

    /// Whether these picks fit: items of a rarity the row gives, no more of
    /// each than it gives. Fewer is fine.
    pub fn check(&self, items: &BTreeMap<String, Item>, picks: &[String]) -> Result<(), String> {
        let mut count: BTreeMap<String, u32> = BTreeMap::new();
        for id in picks {
            let it = items.get(id).filter(|i| !i.hidden).ok_or_else(|| format!("no magic item \"{id}\""))?;
            let rarity = it.rarity.to_lowercase();
            let allowed = self.items.get(&rarity).copied().unwrap_or(0);
            let n = count.entry(rarity.clone()).or_insert(0);
            *n += 1;
            if *n > allowed {
                return Err(if allowed == 0 { format!("{} is {rarity}: you get no {rarity} items", it.name) } else { format!("you may pick {allowed} {rarity} item(s)") });
            }
        }
        Ok(())
    }

    /// Picks still open, by rarity.
    pub fn open(&self, items: &BTreeMap<String, Item>, picks: &[String]) -> BTreeMap<String, u32> {
        let mut open = self.items.clone();
        for id in picks {
            if let Some(n) = items.get(id).and_then(|i| open.get_mut(&i.rarity.to_lowercase())) {
                *n = n.saturating_sub(1);
            }
        }
        open.retain(|_, n| *n > 0);
        open
    }
}

/// The picks a draft carries.
pub fn picks(ch: &Character) -> Vec<String> {
    ch.custom.get(PICKS_KEY).map(|s| s.split(',').map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect()).unwrap_or_default()
}

pub fn set_picks(ch: &mut Character, picks: &[String]) {
    if picks.is_empty() {
        ch.custom.remove(PICKS_KEY);
    } else {
        ch.custom.insert(PICKS_KEY.into(), picks.join(","));
    }
}

/// Give a new character what starting at its level brings: the gold (rolled,
/// or the old character's when this rebuilds one in the same band, so a
/// rebuild doesn't roll again) and the magic items picked. The lines for the
/// log; nothing when the table has no row for it.
pub fn give(lib: &Library, magic: &str, ch: &mut Character, picks: &[String], old: Option<&Character>, rng: &mut Rng) -> Result<Vec<String>, String> {
    let level = ch.total_level();
    let Some(row) = lib.higher_start.row(level, magic) else { return Ok(Vec::new()) };
    row.check(&lib.items, picks)?;
    let mut lines = Vec::new();
    let kept = old.filter(|o| o.start_gold > 0 && lib.higher_start.row(o.total_level(), magic).is_some_and(|r| r.levels == row.levels)).map(|o| o.start_gold);
    let gp = match kept {
        Some(gp) => gp,
        None => {
            let (extra, dice) = crate::weather::change(&row.dice, rng).unwrap_or((0, Vec::new()));
            let gp = row.gold + extra.max(0) as u32;
            if row.dice.trim().is_empty() {
                lines.push(format!("{} starts at level {level} with {gp} gp", ch.name));
            } else {
                lines.push(format!("{} starts at level {level} with {} gp + {} {dice:?} = {gp} gp", ch.name, row.gold, row.dice));
            }
            gp
        }
    };
    ch.currency.gp += gp;
    ch.start_gold = gp;
    for id in picks {
        let name = lib.items.get(id).map(|i| i.name.clone()).unwrap_or_else(|| id.clone());
        ch.inventory.push(InventoryItem { item: id.clone(), qty: 1, ..Default::default() });
        lines.push(format!("{} starts with {name}", ch.name));
    }
    Ok(lines)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::ClassLevel;

    // made-up numbers, not a book's
    const TABLE: &str = r#"
[[rows]]
levels = [3, 8]
magic = "standard"
gold = 100
dice = "1d4x10"
items = { uncommon = 1 }
[[rows]]
levels = [3, 8]
magic = "high"
gold = 100
dice = "1d4x10"
items = { uncommon = 2, rare = 1 }
"#;

    fn lib() -> Library {
        let mut lib = Library::new();
        lib.higher_start = HigherStart::parse(TABLE).unwrap();
        for (id, rarity) in [("bell", "uncommon"), ("horn", "uncommon"), ("crown", "rare")] {
            lib.items.insert(id.into(), Item { id: id.into(), name: id.into(), rarity: rarity.into(), ..Default::default() });
        }
        lib
    }

    fn hero(level: u32) -> Character {
        let mut c = Character::new("ana", "Ana");
        c.classes = vec![ClassLevel { class: "fighter".into(), level, ..Default::default() }];
        c
    }

    #[test]
    fn a_higher_start_gives_gold_and_the_picks() {
        let lib = lib();
        let mut c = hero(5);
        let lines = give(&lib, "standard", &mut c, &["bell".into()], None, &mut Rng::seeded(3)).unwrap();
        assert!((110..=140).contains(&c.currency.gp) && c.start_gold == c.currency.gp, "{lines:?}");
        assert!(c.inventory.iter().any(|i| i.item == "bell"));
        // too many, or the wrong rarity
        assert!(give(&lib, "standard", &mut hero(5), &["bell".into(), "horn".into()], None, &mut Rng::seeded(3)).is_err());
        assert!(give(&lib, "standard", &mut hero(5), &["crown".into()], None, &mut Rng::seeded(3)).is_err());
        assert!(give(&lib, "high", &mut hero(5), &["bell".into(), "horn".into(), "crown".into()], None, &mut Rng::seeded(3)).is_ok());
        // a rebuild keeps the gold; first level and a campaign without the row get nothing
        let mut again = hero(6);
        give(&lib, "standard", &mut again, &[], Some(&c), &mut Rng::seeded(99)).unwrap();
        assert_eq!(again.currency.gp, c.start_gold);
        let mut first = hero(1);
        assert!(give(&lib, "standard", &mut first, &[], None, &mut Rng::seeded(3)).unwrap().is_empty());
        assert_eq!(first.currency.gp, 0);
        assert!(give(&lib, "low", &mut hero(5), &[], None, &mut Rng::seeded(3)).unwrap().is_empty());
        let row = lib.higher_start.row(4, "high").unwrap();
        assert_eq!(row.text(), "100 gp + 1d4x10 gp, 1 rare magic item, 2 uncommon magic items");
        assert_eq!(row.open(&lib.items, &["bell".into()]), BTreeMap::from([("rare".to_string(), 1), ("uncommon".to_string(), 1)]));
        assert!(HigherStart::parse("[[rows]]\nlevels = [1, 2]\nmagic = \"wild\"").is_err());
    }
}
