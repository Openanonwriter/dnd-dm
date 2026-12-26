//! A book's treasure tables, read from a `treasure.toml` file in a pack (the
//! DM's homebrew folder), and rolling on them: coins a creature carries, a
//! hoard of coins, gems, art objects and magic items.
//!
//! The app comes with no tables. Without one the DM Tools tab still splits
//! coins and hands out items.

use crate::model::{parse_cr, Currency};
use crate::{Library, Rng};
use serde::Deserialize;

/// The file a pack keeps its tables in.
pub const TABLE_FILE: &str = "treasure.toml";

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct TreasureTables {
    /// The book's name, to say where the tables come from.
    pub name: String,
    /// What one creature carries, by challenge rating.
    pub individual: Vec<Individual>,
    pub hoard: Vec<Hoard>,
    pub gems: Vec<Valued>,
    pub art: Vec<Valued>,
    pub magic: Vec<MagicTable>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
pub struct Individual {
    /// Lowest and highest challenge rating.
    pub cr: (u32, u32),
    pub rows: Vec<CoinRow>,
}

/// Coins as dice: `"4d6*100"`, `"3d6"` or a number. Empty for none.
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Coins {
    pub cp: String,
    pub sp: String,
    pub ep: String,
    pub gp: String,
    pub pp: String,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
pub struct CoinRow {
    /// The d100 numbers, lowest and highest.
    pub roll: (u32, u32),
    #[serde(flatten)]
    pub coins: Coins,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
pub struct Hoard {
    pub cr: (u32, u32),
    #[serde(default)]
    pub coins: Coins,
    pub rows: Vec<HoardRow>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
pub struct HoardRow {
    pub roll: (u32, u32),
    /// How many gems (dice) of what value each.
    #[serde(default)]
    pub gems: Option<(String, u32)>,
    #[serde(default)]
    pub art: Option<(String, u32)>,
    /// `[how many times (dice), which magic item table]`.
    #[serde(default)]
    pub magic: Vec<(String, String)>,
}

/// Gems or art objects of one value, one name per face of the die.
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
pub struct Valued {
    pub value: u32,
    pub names: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
pub struct MagicTable {
    pub table: String,
    pub rows: Vec<MagicRow>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
pub struct MagicRow {
    pub roll: (u32, u32),
    pub item: String,
    /// The library item it is, when its name doesn't say.
    #[serde(default)]
    pub id: String,
    /// Several it may be: one of them is picked at random (Potion of
    /// Resistance: one of the damage types).
    #[serde(default)]
    pub ids: Vec<String>,
    /// A smaller table rolled on for which one (a figurine, a magic armor).
    #[serde(default)]
    pub pick: Vec<MagicRow>,
}

/// Dice or the book's average (the dice's average, rounded down).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum How {
    Roll,
    Average,
}

/// Gems or an art object found: `count` of the same one.
#[derive(Debug, Clone, PartialEq)]
pub struct Valuable {
    pub name: String,
    pub value: u32,
    pub count: u32,
    pub art: bool,
}

/// A magic item found.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    /// The table it came from.
    pub table: String,
    /// As the table names it.
    pub name: String,
    /// The library item, when there is one.
    pub id: Option<String>,
    /// The weapon or armor it is made from, when the table says (+1 half
    /// plate: the half plate).
    pub base: Option<String>,
}

/// Everything one roll turned up.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Haul {
    pub coins: Currency,
    pub valuables: Vec<Valuable>,
    pub items: Vec<Found>,
    /// What was rolled, to show the DM.
    pub rolls: Vec<String>,
}

impl Haul {
    /// Value of coins, gems and art in gold pieces.
    pub fn gold_value(&self) -> f64 {
        coins_in_gold(&self.coins) + self.valuables.iter().map(|v| (v.value * v.count) as f64).sum::<f64>()
    }

    pub fn add(&mut self, other: Haul) {
        add_coins(&mut self.coins, &other.coins);
        for v in other.valuables {
            match self.valuables.iter_mut().find(|w| w.name == v.name && w.value == v.value) {
                Some(w) => w.count += v.count,
                None => self.valuables.push(v),
            }
        }
        self.items.extend(other.items);
        self.rolls.extend(other.rolls);
    }

    pub fn is_empty(&self) -> bool {
        self.coins == Currency::default() && self.valuables.is_empty() && self.items.is_empty()
    }
}

pub fn coins_in_gold(c: &Currency) -> f64 {
    c.cp as f64 / 100.0 + c.sp as f64 / 10.0 + c.ep as f64 / 2.0 + c.gp as f64 + c.pp as f64 * 10.0
}

pub fn add_coins(to: &mut Currency, c: &Currency) {
    to.cp += c.cp;
    to.sp += c.sp;
    to.ep += c.ep;
    to.gp += c.gp;
    to.pp += c.pp;
}

/// Coins shared out among `people`: each one's share, and what is left over
/// (coins that don't split evenly).
pub fn split(c: &Currency, people: u32) -> (Currency, Currency) {
    if people == 0 {
        return (Currency::default(), c.clone());
    }
    let share = |n: u32| (n / people, n % people);
    let (cp, cp_left) = share(c.cp);
    let (sp, sp_left) = share(c.sp);
    let (ep, ep_left) = share(c.ep);
    let (gp, gp_left) = share(c.gp);
    let (pp, pp_left) = share(c.pp);
    (Currency { cp, sp, ep, gp, pp }, Currency { cp: cp_left, sp: sp_left, ep: ep_left, gp: gp_left, pp: pp_left })
}

/// Dice as the tables write them: `"4d6*100"`, `"2d4"`, `"1"`. None when
/// it can't be read.
pub fn amount(dice: &str, how: How, rng: &mut Rng) -> Option<u32> {
    let s: String = dice.chars().filter(|c| !c.is_whitespace()).collect::<String>().replace(['x', '×'], "*");
    if s.is_empty() {
        return Some(0);
    }
    let (d, times) = match s.split_once('*') {
        Some((d, t)) => (d, t.replace(',', "").parse::<u32>().ok()?),
        None => (s.as_str(), 1),
    };
    let base = match d.split_once('d') {
        Some((n, sides)) => {
            let n: u32 = if n.is_empty() { 1 } else { n.parse().ok()? };
            let sides: u32 = sides.parse().ok()?;
            match how {
                How::Roll => rng.roll_dice(n, sides).iter().sum(),
                How::Average => n * (sides + 1) / 2,
            }
        }
        None => d.parse().ok()?,
    };
    // the book's averages round down after multiplying: 1d6 x 10 is 35
    Some(match (how, d.split_once('d')) {
        (How::Average, Some((n, sides))) => {
            let n: u32 = if n.is_empty() { 1 } else { n.parse().ok()? };
            let sides: u32 = sides.parse().ok()?;
            n * (sides + 1) * times / 2
        }
        _ => base * times,
    })
}

fn roll_coins(c: &Coins, how: How, rng: &mut Rng) -> Currency {
    let mut get = |d: &str| amount(d, how, rng).unwrap_or(0);
    Currency { cp: get(&c.cp), sp: get(&c.sp), ep: get(&c.ep), gp: get(&c.gp), pp: get(&c.pp) }
}

fn d100(rng: &mut Rng) -> u32 {
    rng.roll_die(100)
}

/// The row a roll lands on.
fn row_for<T>(rows: &[T], roll: u32, range: impl Fn(&T) -> (u32, u32)) -> Option<&T> {
    rows.iter().find(|r| {
        let (lo, hi) = range(r);
        lo <= roll && roll <= hi
    })
}

/// The band (individual or hoard) a challenge rating falls in: the one that
/// holds it, else the highest under it.
fn band_for<'a, T>(bands: &'a [T], cr: &str, range: impl Fn(&T) -> (u32, u32)) -> Option<&'a T> {
    let cr = parse_cr(cr).floor().max(0.0) as u32;
    bands.iter().find(|b| range(b).0 <= cr && cr <= range(b).1).or_else(|| bands.iter().filter(|b| range(b).0 <= cr).max_by_key(|b| range(b).0))
}

fn cr_words(cr: (u32, u32)) -> String {
    if cr.1 >= 30 {
        format!("challenge {}+", cr.0)
    } else {
        format!("challenge {}-{}", cr.0, cr.1)
    }
}

impl TreasureTables {
    pub fn parse(text: &str) -> anyhow::Result<Self> {
        let t: TreasureTables = toml::from_str(text)?;
        anyhow::ensure!(!t.individual.is_empty() || !t.hoard.is_empty() || !t.magic.is_empty(), "it has no [[individual]], [[hoard]] or [[magic]] tables");
        Ok(t)
    }

    /// Gaps and overlaps in the tables' d100 ranges, as sentences.
    pub fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        fn check(out: &mut Vec<String>, what: String, ranges: Vec<(u32, u32)>, top: u32) {
            let mut next = 1;
            let mut sorted = ranges;
            sorted.sort();
            for (lo, hi) in sorted {
                if lo != next {
                    out.push(format!("{what}: {} where {next} was expected", if lo < next { format!("{lo}-{hi} overlaps") } else { format!("{lo}-{hi} starts") }));
                }
                next = hi + 1;
            }
            if next != top + 1 {
                out.push(format!("{what}: ends at {} instead of {top}", next - 1));
            }
        }
        for b in &self.individual {
            check(&mut out, format!("Individual treasure, {}", cr_words(b.cr)), b.rows.iter().map(|r| r.roll).collect(), 100);
        }
        for b in &self.hoard {
            check(&mut out, format!("Hoard, {}", cr_words(b.cr)), b.rows.iter().map(|r| r.roll).collect(), 100);
            for r in &b.rows {
                for (_, t) in &r.magic {
                    if self.magic_table(t).is_none() {
                        out.push(format!("Hoard, {}: there is no magic item table {t}", cr_words(b.cr)));
                    }
                }
            }
        }
        for t in &self.magic {
            check(&mut out, format!("Magic item table {}", t.table), t.rows.iter().map(|r| r.roll).collect(), 100);
            for r in t.rows.iter().filter(|r| !r.pick.is_empty()) {
                let top = r.pick.iter().map(|p| p.roll.1).max().unwrap_or(0);
                check(&mut out, format!("Magic item table {}, {}", t.table, r.item), r.pick.iter().map(|p| p.roll).collect(), top);
            }
        }
        out
    }

    pub fn magic_table(&self, table: &str) -> Option<&MagicTable> {
        self.magic.iter().find(|t| t.table.eq_ignore_ascii_case(table.trim()))
    }

    /// What `count` creatures of a challenge rating carry, each rolled for.
    pub fn individual(&self, cr: &str, count: u32, how: How, rng: &mut Rng) -> Haul {
        let mut haul = Haul::default();
        let Some(band) = band_for(&self.individual, cr, |b| b.cr) else { return haul };
        for _ in 0..count.max(1) {
            let roll = match how {
                How::Roll => d100(rng),
                // the row the middle of the die lands on
                How::Average => 50,
            };
            if let Some(row) = row_for(&band.rows, roll, |r| r.roll) {
                let coins = roll_coins(&row.coins, how, rng);
                haul.rolls.push(format!("Individual treasure ({}): d100 {roll}", cr_words(band.cr)));
                add_coins(&mut haul.coins, &coins);
            }
        }
        haul
    }

    /// A hoard for a challenge rating. `d100` picks the row when given;
    /// else it is rolled.
    pub fn hoard(&self, cr: &str, how: How, d100_roll: Option<u32>, lib: &Library, rng: &mut Rng) -> Haul {
        let mut haul = Haul::default();
        let Some(band) = band_for(&self.hoard, cr, |b| b.cr) else { return haul };
        haul.coins = roll_coins(&band.coins, how, rng);
        let roll = d100_roll.unwrap_or_else(|| d100(rng));
        haul.rolls.push(format!("Hoard ({}): d100 {roll}", cr_words(band.cr)));
        let Some(row) = row_for(&band.rows, roll, |r| r.roll) else { return haul };
        for (art, what) in [(false, &row.gems), (true, &row.art)] {
            if let Some((dice, value)) = what {
                let n = amount(dice, how, rng).unwrap_or(0);
                haul.add(Haul { valuables: self.valuables(*value, n, art, rng), ..Default::default() });
            }
        }
        for (times, table) in &row.magic {
            let n = amount(times, how, rng).unwrap_or(1);
            for _ in 0..n {
                if let Some(f) = self.magic_item(table, lib, rng) {
                    haul.items.push(f);
                }
            }
        }
        haul
    }

    /// `count` gems or art objects of a value, each rolled for and the same
    /// ones put together.
    pub fn valuables(&self, value: u32, count: u32, art: bool, rng: &mut Rng) -> Vec<Valuable> {
        let list = if art { &self.art } else { &self.gems };
        let names = list.iter().find(|v| v.value == value).map(|v| v.names.as_slice()).unwrap_or(&[]);
        let mut out: Vec<Valuable> = Vec::new();
        for _ in 0..count {
            let name = if names.is_empty() {
                format!("{} ({value} gp)", if art { "Art object" } else { "Gemstone" })
            } else {
                names[rng.roll_die(names.len() as u32) as usize - 1].clone()
            };
            match out.iter_mut().find(|v| v.name == name) {
                Some(v) => v.count += 1,
                None => out.push(Valuable { name, value, count: 1, art }),
            }
        }
        out
    }

    /// One roll on a magic item table.
    pub fn magic_item(&self, table: &str, lib: &Library, rng: &mut Rng) -> Option<Found> {
        let t = self.magic_table(table)?;
        let row = row_for(&t.rows, d100(rng), |r| r.roll)?;
        let row = if row.pick.is_empty() {
            row
        } else {
            let top = row.pick.iter().map(|p| p.roll.1).max().unwrap_or(1);
            let n = rng.roll_die(top);
            row_for(&row.pick, n, |r| r.roll).unwrap_or(row)
        };
        let id = if !row.ids.is_empty() {
            Some(row.ids[rng.roll_die(row.ids.len() as u32) as usize - 1].clone())
        } else if !row.id.is_empty() {
            Some(row.id.clone())
        } else {
            find_item(lib, &row.item)
        };
        let id = id.filter(|i| lib.items.contains_key(i));
        let base = id.as_deref().and_then(|i| find_base(lib, &row.item, i));
        Some(Found { table: t.table.clone(), name: row.item.clone(), id, base })
    }
}

/// The mundane item a table's name says a magic item is made from:
/// "Armor, +1 half plate" and "Adamantine armor (plate)". Only for items
/// with a `base`.
pub fn find_base(lib: &Library, name: &str, id: &str) -> Option<String> {
    let item = lib.items.get(id)?;
    if item.base.trim().is_empty() {
        return None;
    }
    let full = plain(name);
    let mut tries = Vec::new();
    if let Some((_, after)) = name.split_once('(') {
        tries.push(plain(after.trim_end_matches(')')));
    }
    if let Some(rest) = full.strip_prefix(&plain(&item.name)) {
        tries.push(rest.trim().to_string());
    }
    tries.into_iter().filter(|t| !t.is_empty()).find_map(|t| lib.items.iter().find(|(_, it)| it.rarity.trim().is_empty() && plain(&it.name) == t).map(|(i, _)| i.clone()))
}

/// Letters, digits and `+`, lower case, single spaces; "level" and "the"
/// left out (so "Spell scroll (1st level)" reads like "Spell Scroll (1st)").
fn plain(s: &str) -> String {
    let s: String = s.to_lowercase().chars().map(|c| if c.is_alphanumeric() || c == '+' { c } else { ' ' }).collect();
    s.split_whitespace().filter(|w| *w != "level" && *w != "the").collect::<Vec<_>>().join(" ")
}

/// The library item a table's name means: the same name; else the one
/// whose name starts it ("Armor, +2 half plate" is "Armor, +2"); else the
/// only one it starts ("Bronze griffon" is "Bronze Griffon Figurine of
/// Wondrous Power"). Words in brackets are tried without too.
pub fn find_item(lib: &Library, name: &str) -> Option<String> {
    let mut tries = vec![plain(name)];
    if let Some((before, after)) = name.split_once('(') {
        let inside = after.trim_end_matches(')');
        // "Ioun stone (absorption)" is "Ioun Stone of Absorption"
        tries.push(plain(&format!("{before} of {inside}")));
        // "Bag of tricks (gray)" is "Gray Bag of Tricks"
        tries.push(plain(&format!("{inside} {before}")));
        tries.push(plain(before));
        // "Figurine of wondrous power (silver raven)" is "Silver Raven Figurine…"
        tries.push(plain(inside));
    }
    // magic items only: "(leather)" is not the leather armor
    let items: Vec<(&String, String)> = lib.items.iter().filter(|(_, it)| !it.rarity.trim().is_empty()).map(|(id, it)| (id, plain(&it.name))).collect();
    for t in &tries {
        if t.is_empty() {
            continue;
        }
        if let Some((id, _)) = items.iter().find(|(_, n)| n == t) {
            return Some((*id).clone());
        }
    }
    for t in &tries {
        if let Some((id, _)) = items.iter().filter(|(_, n)| n.contains(' ') && t.starts_with(&format!("{n} "))).max_by_key(|(_, n)| n.len()) {
            return Some((*id).clone());
        }
        let starts: Vec<_> = items.iter().filter(|(_, n)| n.starts_with(&format!("{t} "))).collect();
        if starts.len() == 1 {
            return Some(starts[0].0.clone());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Item;

    // made-up tables: not any book's
    const TABLE: &str = r#"
name = "Test Book"

[[individual]]
cr = [0, 3]
rows = [
  { roll = [1, 50], cp = "2d6" },
  { roll = [51, 100], gp = "1d4*10" },
]

[[individual]]
cr = [4, 30]
rows = [{ roll = [1, 100], pp = "3d4" }]

[[hoard]]
cr = [0, 30]
coins = { gp = "2d6*10" }
rows = [
  { roll = [1, 40] },
  { roll = [41, 80], gems = ["2d4", 20], magic = [["1", "X"]] },
  { roll = [81, 100], art = ["1d4", 75], magic = [["2", "X"], ["1", "Y"]] },
]

[[gems]]
value = 20
names = ["Glassy stone", "Cloudy stone"]

[[art]]
value = 75
names = ["Brass cup"]

[[magic]]
table = "X"
rows = [
  { roll = [1, 60], item = "Shiny ring" },
  { roll = [61, 100], item = "Little statue (roll d4)", pick = [
    { roll = [1, 3], item = "Clay cat" },
    { roll = [4, 4], item = "Stone owl" },
  ] },
]

[[magic]]
table = "Y"
rows = [{ roll = [1, 100], item = "Armor, +2 chain shirt" }]
"#;

    fn lib() -> Library {
        let mut lib = Library::default();
        for (id, name) in [("shiny_ring", "Shiny Ring"), ("clay_cat_statue", "Clay Cat Statue of Wonder"), ("armor_plus_2", "Armor, +2")] {
            lib.items.insert(id.into(), Item { id: id.into(), name: name.into(), rarity: "rare".into(), ..Default::default() });
        }
        lib.items.get_mut("armor_plus_2").unwrap().base = "armor".into();
        lib.items.insert("chain_shirt".into(), Item { id: "chain_shirt".into(), name: "Chain Shirt".into(), ..Default::default() });
        lib
    }

    #[test]
    fn dice_and_the_books_averages() {
        let mut rng = Rng::seeded(1);
        assert_eq!(amount("5d6", How::Average, &mut rng), Some(17));
        assert_eq!(amount("1d6*10", How::Average, &mut rng), Some(35));
        assert_eq!(amount("4d6 x 100", How::Average, &mut rng), Some(1400));
        assert_eq!(amount("1", How::Roll, &mut rng), Some(1));
        assert_eq!(amount("", How::Roll, &mut rng), Some(0));
        assert_eq!(amount("a lot", How::Roll, &mut rng), None);
        for _ in 0..50 {
            let n = amount("2d6*10", How::Roll, &mut rng).unwrap();
            assert!((20..=120).contains(&n) && n.is_multiple_of(10));
        }
    }

    #[test]
    fn a_table_with_no_gaps_has_no_problems() {
        let t = TreasureTables::parse(TABLE).unwrap();
        assert_eq!(t.problems(), Vec::<String>::new());
        let mut bad = t.clone();
        bad.magic[0].rows[1].roll = (62, 99);
        let p = bad.problems();
        assert_eq!(p.len(), 2, "{p:?}");
        bad.hoard[0].rows[0].magic.push(("1".into(), "Q".into()));
        assert!(bad.problems().iter().any(|p| p.contains("no magic item table Q")));
    }

    #[test]
    fn individual_treasure_comes_from_the_creatures_band() {
        let t = TreasureTables::parse(TABLE).unwrap();
        let mut rng = Rng::seeded(7);
        let h = t.individual("1/2", 1, How::Average, &mut rng);
        assert_eq!(h.coins.cp, 7);
        let h = t.individual("12", 3, How::Average, &mut rng);
        assert_eq!(h.coins.pp, 21);
        assert_eq!(h.rolls.len(), 3);
        // past the last band: the highest one
        assert_eq!(t.individual("40", 1, How::Average, &mut rng).coins.pp, 7);
    }

    #[test]
    fn a_hoard_brings_its_row() {
        let t = TreasureTables::parse(TABLE).unwrap();
        let lib = lib();
        let mut rng = Rng::seeded(3);
        let h = t.hoard("5", How::Average, Some(20), &lib, &mut rng);
        assert_eq!(h.coins.gp, 70);
        assert!(h.valuables.is_empty() && h.items.is_empty());
        let h = t.hoard("5", How::Average, Some(50), &lib, &mut rng);
        assert_eq!(h.valuables.iter().map(|v| v.count).sum::<u32>(), 5);
        assert!(h.valuables.iter().all(|v| v.value == 20 && !v.art));
        assert_eq!(h.items.len(), 1);
        let h = t.hoard("5", How::Roll, Some(90), &lib, &mut rng);
        assert_eq!(h.valuables, vec![Valuable { name: "Brass cup".into(), value: 75, count: h.valuables[0].count, art: true }]);
        assert_eq!(h.items.len(), 3);
        let y = h.items.iter().find(|f| f.table == "Y").unwrap();
        assert_eq!(y.id.as_deref(), Some("armor_plus_2"));
        assert_eq!(y.base.as_deref(), Some("chain_shirt"));
    }

    #[test]
    fn a_tables_names_find_the_library_items() {
        let lib = lib();
        assert_eq!(find_item(&lib, "Shiny ring"), Some("shiny_ring".into()));
        assert_eq!(find_item(&lib, "Clay cat"), Some("clay_cat_statue".into()));
        assert_eq!(find_item(&lib, "Armor, +2 chain shirt"), Some("armor_plus_2".into()));
        assert_eq!(find_item(&lib, "Stone owl"), None);
        let t = TreasureTables::parse(TABLE).unwrap();
        let mut rng = Rng::seeded(11);
        let mut seen = std::collections::BTreeSet::new();
        for _ in 0..200 {
            let f = t.magic_item("x", &lib, &mut rng).unwrap();
            seen.insert((f.name, f.id));
        }
        assert!(seen.contains(&("Shiny ring".to_string(), Some("shiny_ring".to_string()))));
        assert!(seen.contains(&("Stone owl".to_string(), None)));
    }

    #[test]
    fn coins_split_evenly_with_the_rest_left_over() {
        let c = Currency { gp: 10, sp: 3, ..Default::default() };
        let (each, left) = split(&c, 3);
        assert_eq!((each.gp, each.sp, left.gp, left.sp), (3, 1, 1, 0));
        assert_eq!(coins_in_gold(&c), 10.3);
    }

    #[test]
    fn a_pack_brings_its_tables() {
        let dir = std::env::temp_dir().join(format!("dnd_treasure_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("pack.toml"), "name = \"Test\"\n").unwrap();
        std::fs::write(dir.join(TABLE_FILE), TABLE).unwrap();
        let lib = Library::load_packs(std::slice::from_ref(&dir));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(lib.treasure.as_ref().map(|t| t.name.as_str()), Some("Test Book"));
        assert!(lib.warnings.is_empty(), "{:?}", lib.warnings);
    }
}
