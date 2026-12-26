//! What a creature of a challenge rating usually has (armor class, hit
//! points, attack bonus, damage, save DC), and which challenge rating a
//! creature's own numbers look like.
//!
//! The numbers are worked out from the SRD's creatures (`TABLE`, made by
//! `examples/creature_numbers.rs`), so they are the app's own and not any
//! book's table. A creature's damage is measured the same way there and
//! here: what it usually does to one target in a round.

use crate::model::{Attack, Creature, Feature};
use crate::{difficulty, expr, Library};

/// Every challenge rating, in order.
pub const CRS: [&str; 34] = [
    "0", "1/8", "1/4", "1/2", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16", "17", "18", "19", "20", "21", "22", "23", "24", "25", "26", "27", "28", "29", "30",
];

/// The place of a challenge rating in [`CRS`] (the nearest one at or under it).
pub fn cr_place(cr: &str) -> usize {
    let v = crate::model::parse_cr(cr);
    CRS.iter().rposition(|c| crate::model::parse_cr(c) <= v + 0.01).unwrap_or(0)
}

/// What matters for a challenge rating.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Numbers {
    pub ac: i32,
    pub hp: i32,
    /// Its best attack bonus, spell attacks too (0: it has none).
    pub to_hit: i32,
    /// What it does to one target in a round, on average, if it all hits.
    pub damage: i32,
    /// The highest DC of its saves (0: it has none).
    pub save_dc: i32,
}

/// Usual armor class, hit points, attack bonus, damage a round and save DC
/// for each of [`CRS`].
const TABLE: [(i32, i32, i32, i32, i32); 34] = [
    (11, 3, 3, 2, 10), // 0
    (12, 6, 3, 3, 10), // 1/8
    (12, 12, 4, 5, 11), // 1/4
    (12, 19, 4, 8, 11), // 1/2
    (13, 28, 5, 10, 12), // 1
    (13, 42, 5, 13, 12), // 2
    (14, 57, 6, 17, 13), // 3
    (14, 75, 6, 21, 13), // 4
    (15, 93, 7, 26, 14), // 5
    (15, 106, 7, 30, 14), // 6
    (16, 115, 8, 33, 15), // 7
    (16, 127, 8, 36, 15), // 8
    (16, 142, 9, 41, 15), // 9
    (17, 156, 9, 47, 16), // 10
    (17, 163, 10, 49, 16), // 11
    (17, 164, 10, 53, 17), // 12
    (17, 169, 10, 61, 17), // 13
    (18, 179, 11, 73, 18), // 14
    (18, 194, 11, 83, 19), // 15
    (19, 216, 12, 86, 20), // 16
    (19, 246, 13, 86, 20), // 17
    (19, 257, 13, 87, 21), // 18
    (20, 271, 14, 92, 21), // 19
    (20, 285, 14, 95, 22), // 20
    (20, 306, 14, 104, 23), // 21
    (21, 373, 15, 113, 24), // 22
    (21, 465, 15, 120, 24), // 23
    (22, 528, 16, 129, 25), // 24
    (22, 558, 16, 141, 25), // 25
    (23, 580, 17, 154, 25), // 26
    (23, 614, 17, 167, 25), // 27
    (24, 658, 18, 179, 25), // 28
    (24, 706, 18, 192, 25), // 29
    (24, 769, 19, 209, 25), // 30
];

/// The usual numbers for a challenge rating: the book's when there is a book
/// table ([`crate::creature_book`]), else the app's own.
pub fn usual_in(cr: &str, book: Option<&crate::creature_book::BookTable>) -> Numbers {
    book.and_then(|b| b.usual(cr)).unwrap_or_else(|| usual(cr))
}

/// The app's own usual numbers for a challenge rating.
pub fn usual(cr: &str) -> Numbers {
    let (ac, hp, to_hit, damage, save_dc) = TABLE[cr_place(cr)];
    Numbers { ac, hp, to_hit, damage, save_dc }
}

fn average(formula: &str) -> f64 {
    expr::eval(formula, &expr::Env::new(), expr::Mode::Average, None).map(|r| r.value).unwrap_or(0.0)
}

/// Every "12 (2d6 + 5) slashing damage" in a text, added up; one after "or"
/// is the same hit done another way ("or 8 (1d10 + 3) … in two hands").
pub(crate) fn damage_in(text: &str) -> f64 {
    let mut total = 0.0;
    let mut last = 0.0;
    let mut i = 0;
    let b = text.as_bytes();
    while i < b.len() {
        let starts = b[i].is_ascii_digit() && (i == 0 || !(b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'+' || b[i - 1] == b'/'));
        if !starts {
            i += 1;
            continue;
        }
        let from = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        let n: f64 = text[from..i].parse().unwrap_or(0.0);
        let mut rest = text[i..].trim_start();
        if rest.starts_with('(') {
            // the dice behind the average, not more damage
            rest = rest.split_once(')').map(|(_, r)| r).unwrap_or("");
            i = text.len() - rest.len();
        }
        // "slashing damage", "cold or fire damage", "damage"
        let is_damage = rest.split_whitespace().take(4).any(|w| w.starts_with("damage")) && !rest.trim_start().starts_with("ft");
        if is_damage {
            if text[..from].trim_end().ends_with("or") || text[..from].trim_end().ends_with("or take") {
                total += f64::max(0.0, n - last);
                last = last.max(n);
            } else {
                total += n;
                last = n;
            }
        }
    }
    total
}

/// The average damage of an attack: what its text says, else its dice.
fn hit(f: &Feature, a: &Attack) -> f64 {
    let said = f.description.split_once("Hit:").map(|(_, t)| damage_in(t.split(". ").next().unwrap_or(t))).unwrap_or(0.0);
    if said > 0.0 {
        return said;
    }
    // "plus 2d6 fire": the dice in what else it does
    let extra: f64 = a.extra.split_whitespace().filter(|w| w.contains('d') && w.starts_with(|c: char| c.is_ascii_digit())).map(average).sum();
    average(&a.damage) + extra
}

fn number_word(w: &str) -> Option<u32> {
    let w = w.trim_matches(|c: char| !c.is_alphanumeric());
    ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten"].iter().position(|n| *n == w).map(|n| n as u32).or_else(|| w.parse().ok())
}

/// The damage of one round of Multiattack: "three attacks: one with its bite
/// and two with its claws", "two scimitar attacks or two shortbow attacks".
fn multiattack(text: &str, attacks: &[(String, f64)]) -> f64 {
    let low = text.to_lowercase();
    let Some(s) = low.split(". ").find(|s| s.contains("attack") && (s.contains("make") || s.contains("with"))) else { return 0.0 };
    let words: Vec<&str> = s.split_whitespace().collect();
    let many = words.iter().position(|w| w.starts_with("make")).and_then(|i| words[i + 1..].iter().find_map(|w| number_word(w))).unwrap_or(1).min(10);
    let best = attacks.iter().map(|a| a.1).fold(0.0, f64::max);
    let parts = s.split_once(':').map(|(_, p)| p).unwrap_or(s);
    let mut top: f64 = 0.0;
    for way in parts.split(" or ") {
        let (mut sum, mut count, mut named) = (0.0, 0, 0.0f64);
        for clause in way.split([',', ';']).flat_map(|c| c.split(" and ")) {
            for (name, d) in attacks {
                // "claws" for Claw, "tentacle attacks" for Tentacle
                if clause.contains(name.as_str()) {
                    let n = clause[..clause.find(name.as_str()).unwrap_or(0)].split_whitespace().rev().find_map(number_word).unwrap_or(1).min(10);
                    sum += n as f64 * d;
                    count += n;
                    named = named.max(*d);
                    break;
                }
            }
        }
        // the attacks it doesn't say ("three melee attacks")
        let rest = many.saturating_sub(count) as f64;
        top = top.max(sum + rest * if named > 0.0 { named } else { best });
    }
    top
}

/// The number after "DC" wherever a saving throw follows.
fn save_dcs(text: &str) -> impl Iterator<Item = i32> + '_ {
    text.match_indices("DC ").filter_map(|(i, _)| {
        let rest = &text[i + 3..];
        let n: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        let after: String = rest[n.len()..].chars().take(30).collect();
        after.contains("sav").then(|| n.parse().ok()).flatten()
    })
}

/// A creature's numbers as the table counts them.
pub fn measure(c: &Creature, lib: &Library) -> Numbers {
    measure_with(c, lib, &|_| 1.0)
}

/// [`measure`], with the damage of an action that isn't an attack (a breath
/// weapon) counted on `targets(action)` creatures.
pub fn measure_with(c: &Creature, lib: &Library, targets: &dyn Fn(&Feature) -> f64) -> Numbers {
    let all: Vec<&Feature> = [&c.traits, &c.actions, &c.bonus_actions, &c.reactions, &c.legendary_actions].into_iter().flatten().collect();
    let mut attacks: Vec<(String, f64)> = c.actions.iter().filter_map(|f| f.attack.as_ref().map(|a| (f.name.split(" (").next().unwrap_or("").to_lowercase(), hit(f, a)))).collect();
    // the longest name first: "heavy crossbow" before "crossbow"
    attacks.sort_by_key(|(n, _)| std::cmp::Reverse(n.len()));
    let single = attacks.iter().map(|a| a.1).fold(0.0, f64::max);
    let mut round = c.actions.iter().find(|f| f.name.to_lowercase().starts_with("multiattack")).map(|f| multiattack(&f.description, &attacks)).unwrap_or(0.0).max(single);
    let mut to_hit = c.actions.iter().filter_map(|f| f.attack.as_ref()).map(|a| a.to_hit).max().unwrap_or(0);
    let mut save_dc = all.iter().flat_map(|f| save_dcs(&f.description)).max().unwrap_or(0);
    // a breath weapon, a gaze: used once in a fight of about three rounds,
    // unless it can be used every round
    let mut once: f64 = 0.0;
    for f in c.actions.iter().filter(|f| f.attack.is_none() && !f.name.to_lowercase().starts_with("multiattack")) {
        let d = f.description.split(". ").map(damage_in).fold(0.0, f64::max) * targets(f);
        let limited = f.name.contains('/') || f.name.to_lowercase().contains("recharge") || f.description.contains("Recharge");
        if limited {
            once = once.max(d);
        } else {
            round = round.max(d);
        }
    }
    let text = || all.iter().map(|f| f.description.as_str());
    if !c.spells.is_empty() || all.iter().any(|f| f.name.to_lowercase().contains("spellcasting")) {
        let m = crate::spellfx::creature_magic(c, lib);
        let level = text().find_map(|t| t.split_once("-level spellcaster").and_then(|(h, _)| h.rsplit(' ').next().map(|w| w.chars().take_while(|c| c.is_ascii_digit()).collect::<String>()).and_then(|n| n.parse::<u32>().ok()))).unwrap_or(1);
        for s in m.spells.iter().filter_map(|id| lib.spells.get(id)).filter(|s| !s.damage.is_empty() && s.damage_type != "healing") {
            let d = average(&s.damage);
            if s.level == 0 {
                round = round.max(d * f64::from(1 + u32::from(level >= 5) + u32::from(level >= 11) + u32::from(level >= 17)));
            } else {
                once = once.max(d);
            }
            if s.attack {
                to_hit = to_hit.max(m.attack);
            } else if !s.save.is_empty() {
                save_dc = save_dc.max(m.dc);
            }
        }
    }
    if once > round {
        round = (once + 2.0 * round) / 3.0;
    }
    if !c.legendary_actions.is_empty() {
        // its best use of them on one target, every round
        let best = c
            .legendary_actions
            .iter()
            .map(|f| {
                let low = f.description.to_lowercase();
                let own = f.description.split(". ").map(damage_in).fold(0.0, f64::max).max(f.attack.as_ref().map(|a| hit(f, a)).unwrap_or(0.0));
                let named = if low.contains("attack") { attacks.iter().find(|(n, _)| low.contains(n.as_str())).map(|a| a.1).unwrap_or(0.0) } else { 0.0 };
                let cost = f.name.to_lowercase().split("costs ").nth(1).and_then(|t| t.split_whitespace().next().and_then(number_word)).unwrap_or(1).max(1);
                own.max(named) / cost as f64
            })
            .fold(0.0, f64::max);
        let times = c.legendary_text.split_whitespace().find_map(number_word).unwrap_or(3);
        round += best * times as f64;
    }
    Numbers { ac: c.ac, hp: c.hp, to_hit, damage: round.round() as i32, save_dc }
}

/// How much longer its hit points last for what it shrugs off.
pub fn toughness(c: &Creature) -> f64 {
    let weapons = |l: &[String]| l.iter().any(|t| t.contains("bludgeoning") && t.contains("slashing")) || ["bludgeoning", "piercing", "slashing"].iter().all(|k| l.iter().any(|t| t.contains(k)));
    if weapons(&c.damage_immunities) {
        1.5
    } else if weapons(&c.damage_resistances) {
        1.25
    } else {
        1.0
    }
}

/// How much each number says about the challenge rating: hit points, armor
/// class, damage, and its attacks or saves. From the SRD's creatures too;
/// with them 8 in 10 come out within one step of their own rating, 9 in 10
/// within two.
const WEIGHTS: [f64; 4] = [0.4, 0.08, 0.34, 0.18];

/// Where a value sits among the places of one column of [`TABLE`].
fn sits(column: impl Fn(&(i32, i32, i32, i32, i32)) -> i32, x: f64) -> f64 {
    let at = |i: usize| f64::from(column(&TABLE[i]));
    if x < at(0) {
        return 0.0;
    }
    let last = TABLE.len() - 1;
    // the middle of the places that share this number
    let low = (0..=last).find(|i| at(*i) >= x);
    let Some(low) = low else { return last as f64 };
    if at(low) > x {
        return (low - 1) as f64 + (x - at(low - 1)) / (at(low) - at(low - 1));
    }
    let high = (low..=last).rev().find(|i| at(*i) == x).unwrap_or(low);
    (low + high) as f64 / 2.0
}

/// The challenge rating a creature's numbers look like.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Estimate {
    /// Places in [`CRS`]: all of it, its armor class and hit points, and its
    /// attacks, damage and saves.
    pub all: usize,
    pub defence: usize,
    pub offence: usize,
    pub has: Numbers,
}

impl Estimate {
    pub fn cr(&self) -> &'static str {
        CRS[self.all]
    }
}

/// Where a creature's hit points, armor class, damage, and attack bonus or
/// save DC sit among [`CRS`].
pub fn places(c: &Creature, has: Numbers) -> [f64; 4] {
    let hp = sits(|t| t.1, f64::from(has.hp) * toughness(c));
    let ac = sits(|t| t.0, f64::from(has.ac));
    let damage = if has.damage > 0 { sits(|t| t.3, f64::from(has.damage)) } else { 0.0 };
    let to_hit = if has.to_hit > 0 { sits(|t| t.2, f64::from(has.to_hit)) } else { 0.0 };
    let dc = if has.save_dc > 0 { sits(|t| t.4, f64::from(has.save_dc)) } else { 0.0 };
    // an attack bonus or DC without damage behind it hurts nobody
    let aim = if has.damage > 0 { to_hit.max(dc) } else { 0.0 };
    [hp, ac, damage, aim]
}

pub fn estimate(c: &Creature, lib: &Library) -> Estimate {
    let has = measure(c, lib);
    let [hp, ac, damage, aim] = places(c, has);
    let [h, a, d, m] = WEIGHTS;
    let place = |v: f64| (v.round() as usize).min(CRS.len() - 1);
    Estimate { all: place(h * hp + a * ac + d * damage + m * aim), defence: place((h * hp + a * ac) / (h + a)), offence: place((d * damage + m * aim) / (d + m)), has }
}

/// The hit die of a size.
pub fn hit_die(size: &str) -> i32 {
    match size.trim().to_lowercase().as_str() {
        "tiny" => 4,
        "small" => 6,
        "large" => 10,
        "huge" => 12,
        "gargantuan" => 20,
        _ => 8,
    }
}

fn dice(n: i32, die: i32, plus: i32) -> String {
    match plus {
        0 => format!("{n}d{die}"),
        p if p < 0 => format!("{n}d{die} - {}", -p),
        p => format!("{n}d{die} + {p}"),
    }
}

/// Hit dice for about this many hit points at a size and Constitution
/// modifier, and the hit points they average.
pub fn hit_dice(hp: i32, size: &str, con: i32) -> (String, i32) {
    let die = hit_die(size);
    let each = (f64::from(die + 1) / 2.0 + f64::from(con)).max(0.5);
    let n = (f64::from(hp) / each).round().max(1.0) as i32;
    let average = (n * (die + 1)) / 2 + n * con;
    (dice(n, die, n * con), average.max(1))
}

/// Damage dice for about this much, the modifier in it.
fn damage_dice(damage: f64, plus: i32) -> String {
    let left = (damage - f64::from(plus)).max(1.0);
    // bigger dice before a fistful of small ones
    let die = [4, 6, 8, 10, 12].into_iter().find(|d| left / (f64::from(d + 1) / 2.0) <= 3.4).unwrap_or(12);
    dice((left / (f64::from(die + 1) / 2.0)).round().max(1.0) as i32, die, plus)
}

/// Give a creature this challenge rating, with the XP that goes with it.
pub fn set_cr(c: &mut Creature, cr: &str) {
    c.cr = cr.to_string();
    c.xp = difficulty::xp_for_cr(cr);
}

/// The usual armor class and hit points of its challenge rating.
pub fn use_defence(c: &mut Creature, book: Option<&crate::creature_book::BookTable>) {
    let n = usual_in(&c.cr, book);
    c.ac = n.ac;
    (c.hp_formula, c.hp) = hit_dice(n.hp, &c.size, c.abilities.modifier("con"));
}

/// An attack that does the usual damage of its challenge rating, made as
/// often as a creature of that rating would.
pub fn add_attack(c: &mut Creature, book: Option<&crate::creature_book::BookTable>) {
    let n = usual_in(&c.cr, book);
    let times = match cr_place(&c.cr) {
        0..=4 => 1,
        5..=13 => 2,
        _ => 3,
    };
    let modifier = (n.to_hit - c.proficiency_bonus()).max(0);
    let mut name = "Attack".to_string();
    let mut i = 2;
    while c.actions.iter().any(|f| f.name == name) {
        name = format!("Attack {i}");
        i += 1;
    }
    let has_multi = c.actions.iter().any(|f| f.name.to_lowercase().starts_with("multiattack"));
    if times > 1 && !has_multi {
        let word = ["", "one", "two", "three"][times];
        c.actions.insert(0, Feature { name: "Multiattack".into(), description: format!("The {} makes {word} attacks.", c.name.to_lowercase()), ..Default::default() });
    }
    let attack = Attack { to_hit: n.to_hit, reach: "reach 5 ft., one target".into(), damage: damage_dice(f64::from(n.damage) / times as f64, modifier), damage_type: "slashing".into(), ..Default::default() };
    c.actions.push(Feature { name, attack: Some(attack), ..Default::default() });
}

/// A new creature of a challenge rating: its usual numbers, the Strength
/// its attack bonus comes from, and an attack.
pub fn start(c: &mut Creature, cr: &str, book: Option<&crate::creature_book::BookTable>) {
    set_cr(c, cr);
    let modifier = (usual_in(cr, book).to_hit - c.proficiency_bonus()).max(0);
    c.abilities.set("str", 10 + 2 * modifier);
    use_defence(c, book);
    add_attack(c, book);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lib() -> Library {
        Library::load_packs(&[std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content")])
    }

    #[test]
    fn damage_is_read_from_the_text() {
        assert_eq!(damage_in("12 (2d6 + 5) bludgeoning damage plus 7 (2d6) fire damage"), 19.0);
        assert_eq!(damage_in("7 (1d8 + 3) slashing damage, or 8 (1d10 + 3) slashing damage if used with two hands"), 8.0);
        assert_eq!(damage_in("1 piercing damage"), 1.0);
        assert_eq!(damage_in("moves 30 ft. and takes no damage for 10 minutes"), 0.0);
        let a = [("bite".to_string(), 10.0), ("claw".to_string(), 5.0)];
        assert_eq!(multiattack("The bear makes three attacks: one with its bite and two with its claws.", &a), 20.0);
        assert_eq!(multiattack("It makes two claw attacks.", &a), 10.0);
        assert_eq!(multiattack("It makes two melee attacks.", &a), 20.0);
        assert_eq!(multiattack("It makes two claw attacks or two bite attacks.", &a), 20.0);
    }

    #[test]
    fn creatures_measure_as_they_fight() {
        let l = lib();
        let m = |id: &str| measure(&l.creatures[id], &l);
        assert_eq!(m("goblin"), Numbers { ac: 15, hp: 7, to_hit: 4, damage: 5, save_dc: 0 });
        assert_eq!(m("aboleth").damage, 3 * 12 + 3 * 15);
    }

    #[test]
    fn the_srd_creatures_look_like_their_rating() {
        let l = lib();
        let fights: Vec<_> = l.creatures.values().filter(|c| measure(c, &l).damage > 0).collect();
        let near = fights.iter().filter(|c| estimate(c, &l).all.abs_diff(cr_place(&c.cr)) <= 1).count();
        let share = near as f64 / fights.len() as f64;
        assert!(share > 0.75, "{share}");
        let far: Vec<_> = fights.iter().filter(|c| estimate(c, &l).all.abs_diff(cr_place(&c.cr)) > 4).map(|c| &c.name).collect();
        assert!(far.len() <= 8, "{far:?}");
    }

    #[test]
    fn a_creature_started_at_a_rating_looks_like_it() {
        let l = Library::new();
        for cr in CRS {
            for size in ["Tiny", "Medium", "Huge"] {
                let mut c = Creature { name: "Test".into(), size: size.into(), ..Default::default() };
                start(&mut c, cr, None);
                let e = estimate(&c, &l);
                assert!(e.all.abs_diff(cr_place(cr)) <= 1, "{cr} {size}: {} {:?} {:?}", e.cr(), e, c.actions);
                assert_eq!(c.xp, difficulty::xp_for_cr(cr));
                assert_eq!(average(&c.hp_formula).floor() as i32, c.hp, "{}", c.hp_formula);
            }
        }
    }
}
