//! A book's own table for making a creature, read from a
//! `creature_numbers.toml` file in a pack (the DM's homebrew folder), and the
//! book's way of working out a challenge rating with it.
//!
//! The method: the hit points (made "effective" by resistances, immunities
//! and some traits) pick a row, and the armor class moves it one row for
//! every 2 points it is off that row's; that is the defence. The damage a
//! round picks a row, and the attack bonus (or save DC, for a creature with
//! no attacks) moves it the same way; that is the offence. The challenge
//! rating is the average of the two. Traits named in the file's features add
//! to the effective numbers.
//!
//! The app comes with no such table: without one the creature builder keeps
//! the app's own numbers ([`crate::creature_numbers`]).

use crate::creature_numbers::{cr_place, damage_in, measure, measure_with, Numbers, CRS};
use crate::model::{parse_cr, Creature, Feature};
use crate::Library;
use serde::Deserialize;

/// The file a pack keeps its table in.
pub const TABLE_FILE: &str = "creature_numbers.toml";

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
pub struct BookTable {
    /// The book's name, to say where the numbers come from.
    #[serde(default)]
    pub name: String,
    /// A row for each challenge rating, lowest first.
    #[serde(default)]
    pub cr: Vec<BookRow>,
    #[serde(default)]
    pub hp_multiplier: Vec<HpMultiplier>,
    /// Effective armor class up by this for a creature that flies and does
    /// damage at range, at an expected challenge rating up to `flying_up_to`.
    #[serde(default)]
    pub flying_ac: i32,
    #[serde(default)]
    pub flying_up_to: String,
    /// `[saving throws, effective AC up]`: from that many saving throw
    /// bonuses on, its effective armor class goes up by that much.
    #[serde(default)]
    pub saves: Vec<(usize, i32)>,
    #[serde(default)]
    pub feature: Vec<BookFeature>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
pub struct BookRow {
    pub cr: String,
    #[serde(default)]
    pub pb: i32,
    pub ac: i32,
    /// Lowest and highest.
    pub hp: (i32, i32),
    pub attack: i32,
    pub damage: (i32, i32),
    pub dc: i32,
}

/// How much resistances and immunities stretch hit points, for creatures of
/// an expected challenge rating from `from` to `to`.
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
pub struct HpMultiplier {
    pub from: String,
    pub to: String,
    pub resistances: f64,
    pub immunities: f64,
}

/// A trait and what it adds to a creature's effective numbers.
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct BookFeature {
    pub name: String,
    /// The book's words for what it does to the challenge rating.
    pub effect: String,
    pub ac: i32,
    pub attack: i32,
    /// Damage a round.
    pub damage: i32,
    pub hp_times: f64,
    pub hp_percent: i32,
    /// `[up to this expected challenge rating, hit points]`.
    pub hp_by_cr: Vec<(String, i32)>,
    /// `hp_by_cr` for each use a day ("Legendary Resistance (3/Day)").
    pub per_use: bool,
    /// Damage given in the trait's own text: "round" every round, "attack"
    /// on one attack a round, "once" in one round of three, "once_two" once
    /// on two creatures, "swallow" two rounds of it in three.
    pub noted: String,
    /// Effective hit points up by this times what it regains a round.
    pub regenerate: i32,
    /// Its damage counted on this many targets (a breath weapon).
    pub targets: i32,
    /// This share of its hit points added to its damage a round.
    pub hp_to_damage: f64,
    /// Only at an expected challenge rating up to this.
    pub up_to: String,
    /// Other words in a trait's name that mean this one ("breath").
    pub also: Vec<String>,
}

impl BookFeature {
    fn names(&self, f: &Feature) -> bool {
        let name = f.name.to_lowercase();
        let base = name.split(" (").next().unwrap_or("").trim();
        base == self.name.to_lowercase() || self.also.iter().any(|w| name.contains(&w.to_lowercase()))
    }
}

/// How the book's numbers count a creature.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BookEstimate {
    /// Places in [`CRS`].
    pub all: usize,
    pub defence: usize,
    pub offence: usize,
    /// Its own numbers.
    pub has: Numbers,
    /// Its numbers as the book counts them for the challenge rating.
    pub effective: Numbers,
    /// Hit points before rounding, for the effective numbers.
    pub effective_hp: f64,
    /// Its offence goes by its save DC, not an attack bonus.
    pub by_dc: bool,
    /// What changed the effective numbers, in words.
    pub notes: Vec<String>,
}

impl BookEstimate {
    pub fn cr(&self) -> &'static str {
        CRS[self.all]
    }
}

pub const DAMAGE_TYPES: [&str; 13] = ["acid", "bludgeoning", "cold", "fire", "force", "lightning", "necrotic", "piercing", "poison", "psychic", "radiant", "slashing", "thunder"];
const WEAPONS: [&str; 3] = ["bludgeoning", "piercing", "slashing"];

fn types(list: &[String]) -> Vec<&'static str> {
    DAMAGE_TYPES.into_iter().filter(|t| list.iter().any(|l| l.to_lowercase().contains(t))).collect()
}

/// "Legendary Resistance (3/Day)": 3.
fn per_day(name: &str) -> i32 {
    name.split('(').nth(1).and_then(|r| r.split('/').next()).and_then(|n| n.trim().parse().ok()).unwrap_or(1)
}

/// "regains 10 hit points": 10.
fn regains(text: &str) -> i32 {
    let words: Vec<&str> = text.split_whitespace().collect();
    words.windows(3).find(|w| w[0].starts_with("regain") && w[2].starts_with("hit")).and_then(|w| w[1].parse().ok()).unwrap_or(0)
}

fn signed(n: i32) -> String {
    if n < 0 { n.to_string() } else { format!("+{n}") }
}

impl BookTable {
    /// Read a table file, with what is wrong with it.
    pub fn parse(text: &str) -> anyhow::Result<Self> {
        let t: BookTable = toml::from_str(text)?;
        anyhow::ensure!(!t.cr.is_empty(), "it has no [[cr]] rows");
        Ok(t)
    }

    /// The row of a challenge rating: the last one at or under it.
    pub fn row(&self, cr: &str) -> Option<&BookRow> {
        let v = parse_cr(cr);
        self.cr.iter().rev().find(|r| parse_cr(&r.cr) <= v + 0.001).or(self.cr.first())
    }

    /// The middle of its row's ranges.
    pub fn usual(&self, cr: &str) -> Option<Numbers> {
        self.row(cr).map(|r| Numbers { ac: r.ac, hp: (r.hp.0 + r.hp.1) / 2, to_hit: r.attack, damage: (r.damage.0 + r.damage.1) / 2, save_dc: r.dc })
    }

    fn up_to(cr: &str, limit: &str) -> bool {
        limit.is_empty() || parse_cr(cr) <= parse_cr(limit) + 0.001
    }

    /// The first row whose range reaches `x`, else the last.
    fn place_by(&self, x: f64, top: impl Fn(&BookRow) -> i32) -> usize {
        self.cr.iter().position(|r| f64::from(top(r)) >= x).unwrap_or(self.cr.len() - 1)
    }

    /// Move a row one for every 2 points `has` is off the row's `own`.
    fn moved(&self, at: usize, has: i32, own: impl Fn(&BookRow) -> i32) -> usize {
        let steps = (has - own(&self.cr[at])) / 2;
        (at as i64 + i64::from(steps)).clamp(0, self.cr.len() as i64 - 1) as usize
    }

    /// The book's count of a creature, against the challenge rating it is
    /// meant to have (its `cr`).
    pub fn estimate(&self, c: &Creature, lib: &Library) -> BookEstimate {
        let mut notes = Vec::new();
        let expected = c.cr.as_str();
        let all_features: Vec<&Feature> = [&c.traits, &c.actions, &c.bonus_actions, &c.reactions, &c.legendary_actions].into_iter().flatten().collect();
        // the book's traits it has, each once, with the trait itself
        let found: Vec<(&BookFeature, &Feature)> = self.feature.iter().filter_map(|b| all_features.iter().find(|f| b.names(f)).map(|f| (b, *f))).collect();
        let has = measure(c, lib);
        let twice = |f: &Feature| found.iter().find(|(b, t)| b.targets > 1 && t.name == f.name).map(|(b, _)| f64::from(b.targets)).unwrap_or(1.0);
        let counted = measure_with(c, lib, &twice);
        for (b, f) in found.iter().filter(|(b, _)| b.targets > 1) {
            notes.push(format!("{}: damage counted on {} targets", f.name, b.targets));
        }

        // defence
        let mut hp = f64::from(c.hp);
        let immune = types(&c.damage_immunities);
        let resist = types(&c.damage_resistances);
        let all_weapons = |l: &[&str]| WEAPONS.iter().all(|w| l.contains(w));
        let both: Vec<&str> = immune.iter().chain(resist.iter()).copied().collect();
        if let Some(m) = self.hp_multiplier.iter().find(|m| parse_cr(expected) + 0.001 >= parse_cr(&m.from) && Self::up_to(expected, &m.to)) {
            let (times, what) = if all_weapons(&immune) || immune.len() >= 3 {
                (m.immunities, "Immunities")
            } else if all_weapons(&both) || both.len() >= 3 {
                (m.resistances, "Resistances")
            } else {
                (1.0, "")
            };
            if times != 1.0 {
                hp *= times;
                notes.push(format!("{what}: effective hit points ×{times}"));
            }
        }
        let vulnerable = types(&c.damage_vulnerabilities);
        if WEAPONS.iter().filter(|w| vulnerable.contains(w)).count() >= 2 {
            hp *= 0.5;
            notes.push("Vulnerable to weapons: effective hit points ×0.5".into());
        }
        let mut ac = c.ac;
        let mut attack = counted.to_hit;
        let mut damage = f64::from(counted.damage);
        for (b, f) in &found {
            if !Self::up_to(expected, &b.up_to) {
                continue;
            }
            let name = &f.name;
            if b.hp_times > 0.0 && b.hp_times != 1.0 {
                hp *= b.hp_times;
                notes.push(format!("{name}: effective hit points ×{}", b.hp_times));
            }
            if b.hp_percent != 0 {
                hp *= 1.0 + f64::from(b.hp_percent) / 100.0;
                notes.push(format!("{name}: effective hit points {}%", signed(b.hp_percent)));
            }
            if let Some((_, n)) = b.hp_by_cr.iter().find(|(up, _)| Self::up_to(expected, up)) {
                let uses = if b.per_use { per_day(name) } else { 1 };
                hp += f64::from(n * uses);
                notes.push(format!("{name}: effective hit points {}", signed(n * uses)));
            }
            if b.regenerate != 0 {
                let r = regains(&f.description) * b.regenerate;
                if r != 0 {
                    hp += f64::from(r);
                    notes.push(format!("{name}: effective hit points {}", signed(r)));
                }
            }
            if b.ac != 0 {
                ac += b.ac;
                notes.push(format!("{name}: effective AC {}", signed(b.ac)));
            }
            if b.attack != 0 {
                attack += b.attack;
                notes.push(format!("{name}: effective attack bonus {}", signed(b.attack)));
            }
            if b.damage != 0 {
                damage += f64::from(b.damage);
                notes.push(format!("{name}: damage a round {}", signed(b.damage)));
            }
            if b.hp_to_damage > 0.0 {
                let d = f64::from(c.hp) * b.hp_to_damage;
                damage += d;
                notes.push(format!("{name}: damage a round +{}", d.round()));
            }
            // damage the trait's own text gives, unless the attacks already have it
            let amount = if f.description.contains("included in the attack") { 0.0 } else { damage_in(&f.description) };
            let share = match b.noted.as_str() {
                "round" | "attack" => 1.0,
                "once" => 1.0 / 3.0,
                "once_two" | "swallow" => 2.0 / 3.0,
                _ => 0.0,
            };
            if share > 0.0 && amount > 0.0 {
                damage += amount * share;
                notes.push(format!("{name}: damage a round +{}", (amount * share).round()));
            }
        }
        let ranged = c.actions.iter().any(|f| f.attack.as_ref().is_some_and(|a| a.reach.contains("range")) || f.description.contains("Ranged")) || !c.spells.is_empty() || c.actions.iter().any(|f| f.attack.is_none() && damage_in(&f.description) > 0.0);
        if self.flying_ac != 0 && c.speed.get("fly").copied().unwrap_or(0) > 0 && ranged && Self::up_to(expected, &self.flying_up_to) {
            ac += self.flying_ac;
            notes.push(format!("Flies and does damage at range: effective AC {}", signed(self.flying_ac)));
        }
        if let Some((n, up)) = self.saves.iter().filter(|(n, _)| c.saves.len() >= *n).max_by_key(|(n, _)| *n) {
            ac += up;
            notes.push(format!("{} saving throw bonuses (from {n}): effective AC {}", c.saves.len(), signed(*up)));
        }
        let hp_row = self.place_by(hp.round(), |r| r.hp.1);
        let defence = self.moved(hp_row, ac, |r| r.ac);

        // offence
        let by_dc = attack == 0 && counted.save_dc > 0;
        let offence = if damage <= 0.0 {
            0
        } else {
            let row = self.place_by(damage.round(), |r| r.damage.1);
            if by_dc { self.moved(row, counted.save_dc, |r| r.dc) } else if attack > 0 { self.moved(row, attack, |r| r.attack) } else { row }
        };

        // the average of the two ratings, to the nearest row (halves up)
        let mid = (parse_cr(&self.cr[defence].cr) + parse_cr(&self.cr[offence].cr)) / 2.0;
        let all = self
            .cr
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| {
                let (da, db) = ((parse_cr(&a.cr) - mid).abs(), (parse_cr(&b.cr) - mid).abs());
                da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal).then(parse_cr(&b.cr).partial_cmp(&parse_cr(&a.cr)).unwrap_or(std::cmp::Ordering::Equal))
            })
            .map(|(i, _)| i)
            .unwrap_or(0);
        let place = |i: usize| cr_place(&self.cr[i].cr);
        BookEstimate {
            all: place(all),
            defence: place(defence),
            offence: place(offence),
            has,
            effective: Numbers { ac, hp: hp.round() as i32, to_hit: attack, damage: damage.round() as i32, save_dc: counted.save_dc },
            effective_hp: hp,
            by_dc,
            notes,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::creature_numbers::start;
    use crate::model::Attack;

    /// A made-up table, not any book's.
    fn table() -> BookTable {
        let cr = CRS
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let i = i as i32;
                BookRow { cr: c.to_string(), pb: 2 + i / 6, ac: 12 + i / 4, hp: (i * 20 + 1, i * 20 + 20), attack: 3 + i / 4, damage: (i * 5 + 1, i * 5 + 5), dc: 12 + i / 4 }
            })
            .collect();
        BookTable {
            name: "Test Book".into(),
            cr,
            hp_multiplier: vec![HpMultiplier { from: "0".into(), to: "30".into(), resistances: 1.4, immunities: 1.8 }],
            flying_ac: 3,
            flying_up_to: "8".into(),
            saves: vec![(2, 1), (4, 3)],
            feature: vec![
                BookFeature { name: "Magic Resistance".into(), ac: 3, ..Default::default() },
                BookFeature { name: "Pack Tactics".into(), attack: 2, ..Default::default() },
                BookFeature { name: "Legendary Resistance".into(), hp_by_cr: vec![("4".into(), 5), ("30".into(), 15)], per_use: true, ..Default::default() },
                BookFeature { name: "Breath Weapon".into(), targets: 3, also: vec!["breath".into()], ..Default::default() },
                BookFeature { name: "Elemental Body".into(), noted: "round".into(), ..Default::default() },
            ],
        }
    }

    fn trait_(name: &str, text: &str) -> Feature {
        Feature { name: name.into(), description: text.into(), ..Default::default() }
    }

    #[test]
    fn its_usual_numbers_are_the_middle_of_the_row() {
        let t = table();
        assert_eq!(t.usual("2"), Some(Numbers { ac: 13, hp: 110, to_hit: 4, damage: 28, save_dc: 13 }));
        assert_eq!(t.row("1/3").unwrap().cr, "1/4");
    }

    #[test]
    fn a_creature_started_from_the_book_looks_like_its_rating() {
        let t = table();
        let l = Library::new();
        for cr in CRS {
            for size in ["Tiny", "Medium", "Huge"] {
                let mut c = Creature { name: "Test".into(), size: size.into(), ..Default::default() };
                start(&mut c, cr, Some(&t));
                let e = t.estimate(&c, &l);
                assert!(e.all.abs_diff(cr_place(cr)) <= 1, "{cr} {size}: {} {e:?} {:?}", e.cr(), c.actions);
                assert!(e.notes.is_empty(), "{:?}", e.notes);
            }
        }
    }

    #[test]
    fn armor_class_moves_the_defence_a_row_for_every_two() {
        let t = table();
        let l = Library::new();
        let mut c = Creature { name: "Test".into(), ..Default::default() };
        start(&mut c, "5", Some(&t));
        let base = t.estimate(&c, &l).defence;
        c.ac += 1;
        assert_eq!(t.estimate(&c, &l).defence, base, "one point is not enough");
        c.ac += 3;
        assert_eq!(t.estimate(&c, &l).defence, base + 2);
    }

    #[test]
    fn traits_and_defences_count_as_the_book_says() {
        let t = table();
        let l = Library::new();
        let mut c = Creature { name: "Test".into(), ..Default::default() };
        start(&mut c, "8", Some(&t));
        let plain = t.estimate(&c, &l);
        c.damage_resistances = vec!["bludgeoning, piercing, and slashing from nonmagical attacks".into()];
        c.traits.push(trait_("Magic Resistance", "The test has advantage on saving throws against spells."));
        c.traits.push(trait_("Pack Tactics", "Advantage on an attack roll when an ally is near."));
        c.traits.push(trait_("Legendary Resistance (3/Day)", "If it fails a saving throw, it can choose to succeed instead."));
        c.traits.push(trait_("Elemental Body", "A creature that touches the test takes 5 (1d10) fire damage."));
        c.saves = [("dex", 5), ("con", 6), ("wis", 4)].into_iter().map(|(k, v)| (k.to_string(), v)).collect();
        let e = t.estimate(&c, &l);
        assert_eq!(e.effective_hp, f64::from(c.hp) * 1.4 + 45.0);
        assert_eq!(e.effective.ac, c.ac + 3 + 1);
        assert_eq!(e.effective.to_hit, plain.effective.to_hit + 2);
        assert_eq!(e.effective.damage, plain.effective.damage + 5);
        assert_eq!(e.notes.len(), 6, "{:?}", e.notes);
        assert!(e.all > plain.all);
    }

    #[test]
    fn a_breath_weapon_counts_on_more_targets() {
        let t = table();
        let l = Library::new();
        let mut c = Creature { name: "Test".into(), cr: "5".into(), hp: 110, ac: 15, ..Default::default() };
        c.actions.push(Feature { name: "Bite".into(), attack: Some(Attack { to_hit: 6, damage: "2d10 + 4".into(), reach: "reach 5 ft., one target".into(), ..Default::default() }), ..Default::default() });
        c.actions.push(trait_("Fire Breath (Recharge 5–6)", "Each creature in a 30-foot cone must make a DC 14 Dexterity saving throw, taking 45 (10d8) fire damage on a failed save."));
        let e = t.estimate(&c, &l);
        // the bite twice, the breath once on three: (135 + 15 + 15) / 3
        assert_eq!(e.effective.damage, 55);
        assert_eq!(e.has.damage, 25);
    }

    #[test]
    fn a_pack_brings_its_table() {
        let dir = std::env::temp_dir().join(format!("creature_book_{}", std::process::id()));
        std::fs::create_dir_all(dir.join("DMG")).unwrap();
        std::fs::write(dir.join("DMG").join(TABLE_FILE), "name = \"Test Book\"\n[[cr]]\ncr = \"0\"\nac = 12\nhp = [1, 5]\nattack = 3\ndamage = [0, 1]\ndc = 12\n").unwrap();
        let lib = Library::load_packs(std::slice::from_ref(&dir));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(lib.warnings.is_empty(), "{:?}", lib.warnings);
        assert_eq!(lib.creature_table.as_ref().map(|t| t.name.as_str()), Some("Test Book"));
        assert_eq!(lib.creature_table.unwrap().cr[0].hp, (1, 5));
    }
}
