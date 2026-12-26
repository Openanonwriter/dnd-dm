//! Loyalty (an optional rule): a secret score for an NPC who travels with
//! the party, kept with the campaign. Its numbers come from a book's
//! `loyalty.toml`: the highest it can be (the party's best score in an
//! ability), where it starts, the changes and their dice, and what each
//! band of scores means. Only the DM sees it.

use crate::rng::Rng;
use crate::World;
use serde::{Deserialize, Serialize};

pub const FILE: &str = "loyalty.toml";

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct LoyaltyRules {
    /// The ability whose best score in the party is the highest loyalty.
    pub max_from: String,
    /// Where a score starts, as a part of the highest.
    pub start: f64,
    /// The lowest a score can be.
    pub floor: i32,
    pub changes: Vec<Change>,
    pub bands: Vec<Band>,
    pub page: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Change {
    pub id: String,
    /// What the party did, short: "Helped with their bond".
    pub name: String,
    /// "+1d4", "-2d4".
    pub dice: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Band {
    /// Lowest and highest score.
    pub scores: (i32, i32),
    pub name: String,
    pub summary: String,
    /// Shown as a warning (they may leave or betray the party).
    pub warn: bool,
}

/// An NPC's loyalty in one campaign.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Loyalty {
    pub score: i32,
    /// What changed it, newest last.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub history: Vec<String>,
}

impl LoyaltyRules {
    pub fn parse(text: &str) -> anyhow::Result<Self> {
        let r: LoyaltyRules = toml::from_str(text)?;
        anyhow::ensure!(crate::model::ABILITY_KEYS.contains(&r.max_from.as_str()), "max_from \"{}\" is not an ability (str, dex, con, int, wis, cha)", r.max_from);
        for c in &r.changes {
            anyhow::ensure!(crate::weather::change(&c.dice, &mut Rng::seeded(1)).is_some(), "{}: can't read \"{}\" as dice", c.id, c.dice);
        }
        Ok(r)
    }

    pub fn is_empty(&self) -> bool {
        self.max_from.is_empty()
    }

    pub fn band(&self, score: i32) -> Option<&Band> {
        self.bands.iter().find(|b| (b.scores.0..=b.scores.1).contains(&score))
    }
}

impl World {
    /// The rule's numbers, when a book has them.
    pub fn loyalty_rules(&self) -> Option<&LoyaltyRules> {
        Some(&self.library.loyalty).filter(|r| !r.is_empty())
    }

    /// The highest loyalty: the party's best score in the rule's ability.
    pub fn loyalty_max(&self) -> Option<i32> {
        let key = &self.loyalty_rules()?.max_from;
        self.campaign.characters.iter().filter_map(|c| self.sheet(&c.id)).filter_map(|s| s.abilities.get(key)).max()
    }

    /// An NPC's loyalty, within the highest it can be now (that changes as
    /// the party does), and its band.
    pub fn loyalty_of(&self, npc: &str) -> Option<(i32, i32, Option<&Band>)> {
        let rules = self.loyalty_rules()?;
        let l = self.campaign.loyalty.get(npc)?;
        let max = self.loyalty_max().unwrap_or(l.score);
        let score = l.score.min(max).max(rules.floor);
        Some((score, max, rules.band(score)))
    }

    /// The NPC joins the party: its loyalty starts at the rule's part of the
    /// highest. False when there is no rule or no party.
    pub fn join_party(&mut self, npc: &str, name: &str) -> bool {
        let (Some(rules), Some(max)) = (self.loyalty_rules(), self.loyalty_max()) else { return false };
        let score = ((max as f64) * rules.start).floor() as i32;
        self.campaign.loyalty.insert(npc.to_string(), Loyalty { score, history: vec![format!("Joined the party: {score}")] });
        self.campaign.log(format!("{name} travels with the party"));
        self.touch();
        true
    }

    pub fn leave_party(&mut self, npc: &str, name: &str) {
        if self.campaign.loyalty.remove(npc).is_some() {
            self.campaign.log(format!("{name} no longer travels with the party"));
            self.touch();
        }
    }

    /// Roll one of the rule's changes: the line for the DM.
    pub fn loyalty_change(&mut self, npc: &str, name: &str, change: &str, rng: &mut Rng) -> Option<String> {
        let rules = self.loyalty_rules()?.clone();
        let c = rules.changes.iter().find(|c| c.id == change)?;
        let (score, max, _) = self.loyalty_of(npc)?;
        let (n, dice) = crate::weather::change(&c.dice, rng)?;
        let new = (score + n).clamp(rules.floor, max.max(rules.floor));
        let band = rules.band(new).map(|b| format!(": {}", b.name.to_lowercase())).unwrap_or_default();
        let line = format!("{name}'s loyalty {score} → {new} ({}, {} {dice:?}){band}", c.name.to_lowercase(), c.dice);
        let l = self.campaign.loyalty.get_mut(npc)?;
        l.score = new;
        l.history.push(line.clone());
        if l.history.len() > 30 {
            l.history.remove(0);
        }
        self.touch();
        Some(line)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Character;

    // made-up numbers, not a book's
    const RULES: &str = r#"
max_from = "wis"
start = 0.25
floor = 0
[[changes]]
id = "kind"
name = "Treated kindly"
dice = "+1d2"
[[changes]]
id = "cruel"
name = "Treated cruelly"
dice = "-3d2"
[[bands]]
scores = [0, 0]
name = "Gone"
warn = true
[[bands]]
scores = [1, 99]
name = "Staying"
"#;

    #[test]
    fn loyalty_starts_from_the_party_and_moves_within_it() {
        let mut w = World::new(Vec::new());
        assert!(!w.join_party("gil", "Gil"), "no rule, no loyalty");
        w.library.loyalty = LoyaltyRules::parse(RULES).unwrap();
        for (id, wis) in [("a", 12), ("b", 16)] {
            let mut c = Character::new(id, id);
            c.base_abilities.wis = wis;
            w.campaign.characters.push(c);
        }
        assert_eq!(w.loyalty_max(), Some(16));
        assert!(w.join_party("gil", "Gil"));
        assert_eq!(w.loyalty_of("gil").map(|x| (x.0, x.1)), Some((4, 16)));
        let line = w.loyalty_change("gil", "Gil", "kind", &mut Rng::seeded(1)).unwrap();
        assert!(line.contains("treated kindly"), "{line}");
        let up = w.loyalty_of("gil").unwrap().0;
        assert!((5..=6).contains(&up));
        for _ in 0..5 {
            w.loyalty_change("gil", "Gil", "cruel", &mut Rng::seeded(2));
        }
        let (score, _, band) = w.loyalty_of("gil").unwrap();
        assert_eq!((score, band.map(|b| b.warn)), (0, Some(true)), "never below the floor");
        // the best score leaves: the highest falls, and the score with it
        w.campaign.loyalty.get_mut("gil").unwrap().score = 15;
        w.campaign.characters.retain(|c| c.id != "b");
        assert_eq!(w.loyalty_of("gil").map(|x| (x.0, x.1)), Some((12, 12)));
        assert!(LoyaltyRules::parse("max_from = \"luck\"").is_err());
    }
}
