//! How hard a fight is. The XP a monster is worth for its challenge rating is
//! the SRD's. The rating (Easy to Deadly) is not in the SRD: it comes from a
//! book's `encounter_difficulty.toml`, which gives each level's four XP
//! thresholds and the multipliers for how many monsters there are. The
//! party's thresholds are added up and the monsters' XP, multiplied, is
//! compared with them. Without such a file a fight shows only its XP.

use serde::Deserialize;

pub const FILE: &str = "encounter_difficulty.toml";

/// How hard a fight is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rating {
    /// Below the party's Easy threshold.
    Trivial,
    Easy,
    Medium,
    Hard,
    Deadly,
}

impl Rating {
    pub fn label(self) -> &'static str {
        match self {
            Rating::Trivial => "Trivial",
            Rating::Easy => "Easy",
            Rating::Medium => "Medium",
            Rating::Hard => "Hard",
            Rating::Deadly => "Deadly",
        }
    }
}

/// A book's numbers for rating a fight.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Table {
    /// The Easy, Medium, Hard and Deadly XP of one character, by level (1 first).
    pub thresholds: Vec<[u32; 4]>,
    /// The multipliers for the monsters' XP, lowest first.
    pub multipliers: Vec<f32>,
    /// The most monsters for each multiplier from the second on; more than
    /// the last takes the one after it.
    pub upto: Vec<usize>,
    /// A party of fewer than this goes one multiplier up (0: never).
    pub few: usize,
    /// A party of this many or more goes one multiplier down (0: never).
    pub many: usize,
    /// What each rating means at the table, Trivial first.
    pub meanings: Vec<String>,
    pub page: String,
}

impl Table {
    pub fn parse(text: &str) -> anyhow::Result<Self> {
        let t: Table = toml::from_str(text)?;
        anyhow::ensure!(!t.thresholds.is_empty(), "no thresholds");
        anyhow::ensure!(t.multipliers.len() >= 2, "needs at least two multipliers");
        Ok(t)
    }

    /// The Easy, Medium, Hard and Deadly XP thresholds of one character.
    pub fn thresholds(&self, level: u32) -> [u32; 4] {
        self.thresholds[(level.max(1) as usize - 1).min(self.thresholds.len() - 1)]
    }

    /// The multiplier for this many monsters, changed one step for a small
    /// party (up) or a big one (down).
    pub fn multiplier(&self, monsters: usize, party: usize) -> f32 {
        let step = 1 + self.upto.iter().take_while(|most| monsters > **most).count();
        let step = if self.few > 0 && party < self.few {
            step + 1
        } else if self.many > 0 && party >= self.many {
            step - 1
        } else {
            step
        };
        self.multipliers[step.min(self.multipliers.len() - 1)]
    }

    /// What a rating means at the table.
    pub fn meaning(&self, rating: Rating) -> &str {
        self.meanings.get(rating as usize).map(|s| s.as_str()).unwrap_or("")
    }
}

/// The XP a monster of this challenge rating is worth ("1/4" and "0.25" both read).
pub fn xp_for_cr(cr: &str) -> u32 {
    let cr = cr.trim();
    let value = match cr.split_once('/') {
        Some((a, b)) => a.trim().parse::<f32>().ok().zip(b.trim().parse::<f32>().ok()).map(|(a, b)| a / b),
        None => cr.parse::<f32>().ok(),
    };
    let Some(v) = value else { return 0 };
    const BY_CR: [u32; 31] = [
        10, 200, 450, 700, 1100, 1800, 2300, 2900, 3900, 5000, 5900, 7200, 8400, 10000, 11500, 13000, 15000, 18000, 20000, 22000, 25000, 33000, 41000, 50000, 62000, 75000, 90000, 105000, 120000, 135000, 155000,
    ];
    if v <= 0.0 {
        // CR 0: 10 XP (the SRD gives 0 to one that has no attacks)
        10
    } else if v < 0.2 {
        25
    } else if v < 0.4 {
        50
    } else if v < 0.9 {
        100
    } else {
        BY_CR[(v.round() as usize).min(30)]
    }
}

/// A fight weighed up.
#[derive(Debug, Clone, PartialEq)]
pub struct Assessment {
    /// The party's Easy, Medium, Hard and Deadly thresholds, added up (all 0
    /// without a table).
    pub thresholds: [u32; 4],
    /// The monsters' XP as it is: what the party earns for beating them.
    pub xp: u32,
    pub multiplier: f32,
    /// `xp` times `multiplier`: what is compared with the thresholds.
    pub adjusted: u32,
    /// How hard it is; `None` when no book's table is loaded.
    pub rating: Option<Rating>,
    /// Each character's share of `xp`.
    pub share: u32,
}

/// Weigh up a fight: the characters' levels and each monster's XP, rated by
/// a book's table when there is one.
pub fn assess(table: Option<&Table>, levels: &[u32], monster_xp: &[u32]) -> Assessment {
    let xp: u32 = monster_xp.iter().sum();
    let share = if levels.is_empty() { 0 } else { xp / levels.len() as u32 };
    let Some(table) = table else {
        return Assessment { thresholds: [0; 4], xp, multiplier: 1.0, adjusted: xp, rating: None, share };
    };
    let mut t = [0u32; 4];
    for l in levels {
        for (i, v) in table.thresholds(*l).iter().enumerate() {
            t[i] += v;
        }
    }
    let multiplier = if monster_xp.is_empty() { 1.0 } else { table.multiplier(monster_xp.len(), levels.len()) };
    let adjusted = (xp as f32 * multiplier).round() as u32;
    let rating = match t.iter().rposition(|th| adjusted >= *th) {
        _ if monster_xp.is_empty() => Rating::Trivial,
        None => Rating::Trivial,
        Some(0) => Rating::Easy,
        Some(1) => Rating::Medium,
        Some(2) => Rating::Hard,
        Some(_) => Rating::Deadly,
    };
    Assessment { thresholds: t, xp, multiplier, adjusted, rating: Some(rating), share }
}

/// A made-up table for tests (the real ones are in books): a character of
/// level n has thresholds 10n, 20n, 30n and 40n.
#[doc(hidden)]
pub fn test_table() -> Table {
    Table {
        thresholds: (1..=20).map(|l| [10 * l, 20 * l, 30 * l, 40 * l]).collect(),
        multipliers: vec![0.5, 1.0, 1.5, 2.0, 2.5, 3.0, 4.0, 5.0],
        upto: vec![1, 2, 6, 10, 14],
        few: 3,
        many: 6,
        meanings: ["trivial", "easy", "medium", "hard", "deadly"].map(String::from).to_vec(),
        page: String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fight_is_rated_by_the_table() {
        let t = test_table();
        // levels 3, 3, 3, 2: thresholds 110 / 220 / 330 / 440
        let a = assess(Some(&t), &[3, 3, 3, 2], &[100, 20, 20, 20]);
        assert_eq!(a.thresholds, [110, 220, 330, 440]);
        assert_eq!((a.xp, a.multiplier, a.adjusted), (160, 2.0, 320));
        assert_eq!(a.rating, Some(Rating::Medium));
        assert_eq!(a.share, 40);
        assert_eq!(t.meaning(Rating::Medium), "medium");
    }

    #[test]
    fn without_a_table_a_fight_has_only_its_xp() {
        let a = assess(None, &[3, 3, 3, 2], &[200, 100, 100, 100]);
        assert_eq!((a.xp, a.adjusted, a.rating, a.share), (500, 500, None, 125));
        assert_eq!(a.thresholds, [0; 4]);
    }

    #[test]
    fn small_and_big_parties_shift_the_multiplier() {
        let t = test_table();
        assert_eq!(t.multiplier(1, 4), 1.0);
        assert_eq!(t.multiplier(1, 2), 1.5, "two characters: one step up");
        assert_eq!(t.multiplier(1, 6), 0.5, "six characters: one step down");
        assert_eq!(t.multiplier(15, 1), 5.0);
        assert_eq!(t.multiplier(4, 4), 2.0);
        assert_eq!(t.multiplier(8, 4), 2.5);
    }

    #[test]
    fn ratings_at_the_edges() {
        let t = test_table();
        // four level 1 characters: 40 / 80 / 120 / 160
        let rate = |xp: &[u32]| assess(Some(&t), &[1, 1, 1, 1], xp).rating;
        assert_eq!(rate(&[20]), Some(Rating::Trivial));
        assert_eq!(rate(&[40]), Some(Rating::Easy));
        assert_eq!(rate(&[80]), Some(Rating::Medium));
        assert_eq!(rate(&[170]), Some(Rating::Deadly));
        assert_eq!(rate(&[]), Some(Rating::Trivial));
    }

    #[test]
    fn a_table_is_read_from_a_file() {
        let t = Table::parse("thresholds = [[1, 2, 3, 4]]\nmultipliers = [1.0, 2.0]\nupto = [1]\n").unwrap();
        assert_eq!(t.thresholds(20), [1, 2, 3, 4], "a level past the table takes its last row");
        assert_eq!((t.multiplier(1, 4), t.multiplier(5, 4)), (2.0, 2.0));
        assert!(Table::parse("multipliers = [1.0, 2.0]").is_err(), "no thresholds");
    }

    #[test]
    fn xp_from_challenge_rating() {
        assert_eq!(xp_for_cr("1/4"), 50);
        assert_eq!(xp_for_cr("0.125"), 25);
        assert_eq!(xp_for_cr("1/2"), 100);
        assert_eq!(xp_for_cr("5"), 1800);
        assert_eq!(xp_for_cr("30"), 155000);
        assert_eq!(xp_for_cr("?"), 0);
    }
}
