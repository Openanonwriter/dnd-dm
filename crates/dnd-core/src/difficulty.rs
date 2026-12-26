//! How hard a fight is, by the 2014 rules (Dungeon Master's Guide, "Creating
//! a Combat Encounter"): each character's level gives four XP thresholds,
//! the party's are added up, and the monsters' XP, multiplied for how many
//! monsters there are, is compared with them.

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

    /// What it means at the table.
    pub fn meaning(self) -> &'static str {
        match self {
            Rating::Trivial => "No real threat: hardly worth a fight.",
            Rating::Easy => "No real danger; maybe a few hit points or a spell slot spent.",
            Rating::Medium => "One or two scary moments; the party should win without deaths, though some may need healing.",
            Rating::Hard => "Could go badly: the weaker characters may be taken out of the fight, and someone could die.",
            Rating::Deadly => "Could kill one or more characters. Winning takes good tactics and quick thinking, and the party risks defeat.",
        }
    }
}

/// The Easy, Medium, Hard and Deadly XP thresholds of one character, by level.
pub fn thresholds(level: u32) -> [u32; 4] {
    const T: [[u32; 4]; 20] = [
        [25, 50, 75, 100],
        [50, 100, 150, 200],
        [75, 150, 225, 400],
        [125, 250, 375, 500],
        [250, 500, 750, 1100],
        [300, 600, 900, 1400],
        [350, 750, 1100, 1700],
        [450, 900, 1400, 2100],
        [550, 1100, 1600, 2400],
        [600, 1200, 1900, 2800],
        [800, 1600, 2400, 3600],
        [1000, 2000, 3000, 4500],
        [1100, 2200, 3400, 5100],
        [1250, 2500, 3800, 5700],
        [1400, 2800, 4300, 6400],
        [1600, 3200, 4800, 7200],
        [2000, 3900, 5900, 8800],
        [2100, 4200, 6300, 9500],
        [2400, 4900, 7300, 10900],
        [2800, 5700, 8500, 12700],
    ];
    T[level.clamp(1, 20) as usize - 1]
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
        // CR 0: 10 XP, or 0 for one that has no attacks (the DMG's "0 or 10")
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

/// The multiplier for this many monsters, changed one step for a party of
/// fewer than three (up) or six or more (down).
pub fn multiplier(monsters: usize, party: usize) -> f32 {
    const STEPS: [f32; 8] = [0.5, 1.0, 1.5, 2.0, 2.5, 3.0, 4.0, 5.0];
    let step: usize = match monsters {
        0 | 1 => 1,
        2 => 2,
        3..=6 => 3,
        7..=10 => 4,
        11..=14 => 5,
        _ => 6,
    };
    let step = match party {
        0..=2 => step + 1,
        6.. => step - 1,
        _ => step,
    };
    STEPS[step.min(STEPS.len() - 1)]
}

/// A fight weighed up.
#[derive(Debug, Clone, PartialEq)]
pub struct Assessment {
    /// The party's Easy, Medium, Hard and Deadly thresholds, added up.
    pub thresholds: [u32; 4],
    /// The monsters' XP as it is: what the party earns for beating them.
    pub xp: u32,
    pub multiplier: f32,
    /// `xp` times `multiplier`: what is compared with the thresholds.
    pub adjusted: u32,
    pub rating: Rating,
    /// Each character's share of `xp`.
    pub share: u32,
}

/// Weigh up a fight: the characters' levels and each monster's XP.
pub fn assess(levels: &[u32], monster_xp: &[u32]) -> Assessment {
    let mut t = [0u32; 4];
    for l in levels {
        for (i, v) in thresholds(*l).iter().enumerate() {
            t[i] += v;
        }
    }
    let xp: u32 = monster_xp.iter().sum();
    let multiplier = if monster_xp.is_empty() { 1.0 } else { multiplier(monster_xp.len(), levels.len()) };
    let adjusted = (xp as f32 * multiplier).round() as u32;
    let rating = match t.iter().rposition(|th| adjusted >= *th) {
        _ if monster_xp.is_empty() => Rating::Trivial,
        None => Rating::Trivial,
        Some(0) => Rating::Easy,
        Some(1) => Rating::Medium,
        Some(2) => Rating::Hard,
        Some(_) => Rating::Deadly,
    };
    let share = if levels.is_empty() { 0 } else { xp / levels.len() as u32 };
    Assessment { thresholds: t, xp, multiplier, adjusted, rating, share }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The DMG's own example: a party of three 3rd-level and one 2nd-level
    /// character (Easy 275, Medium 550, Hard 825, Deadly 1400) against a
    /// bugbear (200 XP) and three hobgoblins (100 XP each).
    #[test]
    fn the_dmg_example() {
        let a = assess(&[3, 3, 3, 2], &[200, 100, 100, 100]);
        assert_eq!(a.thresholds, [275, 550, 825, 1400]);
        assert_eq!((a.xp, a.multiplier, a.adjusted), (500, 2.0, 1000));
        assert_eq!(a.rating, Rating::Hard);
        assert_eq!(a.share, 125);
    }

    #[test]
    fn small_and_big_parties_shift_the_multiplier() {
        assert_eq!(multiplier(1, 4), 1.0);
        assert_eq!(multiplier(1, 2), 1.5, "two characters: one step up");
        assert_eq!(multiplier(1, 6), 0.5, "six characters: one step down");
        assert_eq!(multiplier(15, 1), 5.0);
        assert_eq!(multiplier(4, 4), 2.0);
        assert_eq!(multiplier(8, 4), 2.5);
    }

    #[test]
    fn ratings_at_the_edges() {
        // four level 1 characters: 100 / 200 / 300 / 400
        assert_eq!(assess(&[1, 1, 1, 1], &[50]).rating, Rating::Trivial);
        assert_eq!(assess(&[1, 1, 1, 1], &[100]).rating, Rating::Easy);
        assert_eq!(assess(&[1, 1, 1, 1], &[200]).rating, Rating::Medium);
        assert_eq!(assess(&[1, 1, 1, 1], &[450]).rating, Rating::Deadly);
        assert_eq!(assess(&[1, 1, 1, 1], &[]).rating, Rating::Trivial);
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
