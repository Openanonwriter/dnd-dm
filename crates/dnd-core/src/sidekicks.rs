//! Sidekicks: a weak creature that travels with the party and gains levels
//! in a simple class of its own. The classes (their tables, features and
//! words) come from a book's `sidekicks.toml`; this knows what a feature can
//! *do* ([`DOES`]). The campaign keeps each [`Sidekick`]: the creature as it
//! was, its class, level and choices. [`build`] turns that into an ordinary
//! creature, so it fights, moves and shows like any other. How one is played
//! (death saves, helping, casting) is in [`crate::sidekick_play`].

use crate::expr::fmt_bonus;
use crate::model::{Abilities, Attack, Creature, DeathSaves, Feature, Item, ABILITY_KEYS};
use crate::range::Reach;
use crate::{ability_mod, Library, World};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const FILE: &str = "sidekicks.toml";

/// What a feature of a sidekick class can do in play:
/// - `quick_help`: the Help action as a bonus action
/// - `strike`: helping that way reaches `range` feet, and its next hit on
///   that target this turn deals `dice` more
/// - `inspire`: whoever it helps adds `dice` too
/// - `quick_moves`: Dash, Disengage or Hide as a bonus action
/// - `evasion`, `reliable`: as the features of those names
/// - `to_hit`: `amount` more on its attack rolls
/// - `guard`: its reaction gives disadvantage to an attack within `range`
///   feet of it on someone else
/// - `second_wind`: a bonus action for `dice` + its level hit points
/// - `critical`: a critical hit on `amount` or higher
/// - `extra_attack`: `amount` more attacks with the Attack action
/// - `ready`: advantage on initiative
/// - `armor`: `amount` more armor class
/// - `reroll_save`: a failed save rolled again
/// - `cantrip_damage`: its casting modifier on a cantrip's damage
/// - `school_damage`: the same on the damage or healing of a spell cast with
///   a slot, of the school picked
/// - `focus`: damage doesn't break its concentration
pub const DOES: &[&str] = &[
    "quick_help", "strike", "inspire", "quick_moves", "evasion", "reliable", "to_hit", "guard", "second_wind", "critical", "extra_attack", "ready", "armor", "reroll_save",
    "cantrip_damage", "school_damage", "focus",
];

fn is_zero(n: &u32) -> bool {
    *n == 0
}
fn is_false(b: &bool) -> bool {
    !*b
}
fn is_true(b: &bool) -> bool {
    *b
}
fn yes() -> bool {
    true
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct SidekickRules {
    /// The highest challenge rating a creature can have to become one.
    pub max_cr: String,
    pub text: String,
    pub page: String,
    pub classes: Vec<SidekickClass>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct SidekickClass {
    pub id: String,
    pub name: String,
    pub text: String,
    pub page: String,
    /// Only for a creature that can speak a language.
    pub speaks: bool,
    /// The proficiency bonus at each level.
    pub proficiency: Vec<i32>,
    /// The levels at which ability scores go up by 2 in all.
    pub increases: Vec<u32>,
    pub casting: Option<Casting>,
    pub features: Vec<Power>,
}

/// Spellcasting, level by level.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Casting {
    pub roles: Vec<Role>,
    pub cantrips: Vec<u32>,
    pub spells: Vec<u32>,
    /// Slots from 1st level up, a line for each level: "4/3/2".
    pub slots: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Role {
    pub id: String,
    pub name: String,
    /// The classes whose spells it can learn.
    pub lists: Vec<String>,
    pub ability: String,
}

/// A feature of a sidekick class. A later one of the same name that does the
/// same takes the place of the earlier one.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Power {
    pub level: u32,
    pub name: String,
    pub text: String,
    /// One of [`DOES`], or empty: only words and choices.
    pub does: String,
    pub dice: String,
    pub range: u32,
    pub amount: i32,
    /// So many uses between rests, or between long rests with `per = "day"`.
    pub uses: u32,
    pub per: String,
    /// Proficiency in one of these saving throws.
    pub saves: Vec<String>,
    /// So many skills, from `skill_list` (empty: any).
    pub skills: u32,
    pub skill_list: Vec<String>,
    /// So many of its skills count its proficiency bonus twice.
    pub expertise: u32,
    /// One of these is picked.
    pub options: Vec<Power>,
}

impl Power {
    /// How its spent uses are kept on a combatant (a limit per day in its
    /// name keeps it through a short rest, as for any creature's action).
    pub fn key(&self) -> String {
        if self.per == "day" { format!("{} ({}/Day)", self.name, self.uses.max(1)) } else { self.name.clone() }
    }
}

impl SidekickRules {
    pub fn parse(text: &str) -> anyhow::Result<Self> {
        let r: Self = toml::from_str(text)?;
        let ability = |k: &String| ABILITY_KEYS.contains(&k.as_str());
        for c in &r.classes {
            anyhow::ensure!(!c.id.is_empty() && !c.name.is_empty(), "a sidekick class needs an id and a name");
            anyhow::ensure!(!c.proficiency.is_empty(), "{}: no proficiency bonuses", c.id);
            let top = c.proficiency.len();
            for f in c.features.iter().flat_map(|f| std::iter::once(f).chain(&f.options)) {
                anyhow::ensure!(!f.name.is_empty(), "{}: a feature has no name", c.id);
                anyhow::ensure!(f.does.is_empty() || DOES.contains(&f.does.as_str()), "{}: {}: the app doesn't know how to do \"{}\"", c.id, f.name, f.does);
                anyhow::ensure!(f.dice.is_empty() || crate::expr::eval(&f.dice, &crate::expr::Env::new(), crate::expr::Mode::Average, None).is_ok(), "{}: {}: can't read \"{}\" as dice", c.id, f.name, f.dice);
                anyhow::ensure!(f.saves.iter().all(ability), "{}: {}: saves are str, dex, con, int, wis, cha", c.id, f.name);
            }
            if let Some(k) = &c.casting {
                anyhow::ensure!(k.cantrips.len() == top && k.spells.len() == top && k.slots.len() == top, "{}: cantrips, spells and slots need a number for each of the {top} levels", c.id);
                anyhow::ensure!(!k.roles.is_empty() && k.roles.iter().all(|r| ability(&r.ability)), "{}: each casting role needs an ability", c.id);
            }
        }
        Ok(r)
    }

    pub fn is_empty(&self) -> bool {
        self.classes.is_empty()
    }

    pub fn add(&mut self, more: SidekickRules) {
        for c in more.classes {
            self.classes.retain(|x| x.id != c.id);
            self.classes.push(c);
        }
        for (a, b) in [(&mut self.max_cr, more.max_cr), (&mut self.text, more.text), (&mut self.page, more.page)] {
            if !b.is_empty() {
                *a = b;
            }
        }
    }

    pub fn class(&self, id: &str) -> Option<&SidekickClass> {
        self.classes.iter().find(|c| c.id == id)
    }

    /// Whether a creature can take this class, or why not.
    pub fn can_be(&self, c: &Creature, class: &SidekickClass) -> Result<(), String> {
        let max = if self.max_cr.is_empty() { 0.5 } else { crate::model::parse_cr(&self.max_cr) };
        if c.cr.trim().is_empty() || crate::model::parse_cr(&c.cr) > max {
            return Err(format!("only a creature of challenge {} or lower can be a sidekick", if self.max_cr.is_empty() { "1/2" } else { &self.max_cr }));
        }
        if class.speaks && !speaks(c) {
            return Err(format!("{} needs a creature that can speak a language", class.name));
        }
        Ok(())
    }
}

/// It has a language it can speak ("understands Common but can't speak" isn't one).
fn speaks(c: &Creature) -> bool {
    c.languages.iter().map(|l| l.trim().to_lowercase()).any(|l| l.chars().any(char::is_alphanumeric) && !l.contains("can't speak") && !l.contains("cannot speak") && !l.starts_with("understands") && !l.starts_with("telepathy") && l != "none")
}

/// A sidekick of the campaign.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Sidekick {
    pub id: u64,
    pub name: String,
    pub class: String,
    pub level: u32,
    /// The creature as it was before its first level.
    pub base: Box<Creature>,
    /// The character it is a friend of, whose player runs it unless the DM does.
    pub friend: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub dm_runs: bool,
    /// What was chosen, by [`Choice::key`].
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub picks: BTreeMap<String, Vec<String>>,
    /// The Hit Die rolled for each level after the first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rolls: Vec<u32>,
    /// Weapons and armor it was given (item ids).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gear: Vec<String>,
    /// Its reaction defends the others when it can.
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub guards: bool,
    /// Left behind: it doesn't come along.
    #[serde(default, skip_serializing_if = "is_false")]
    pub away: bool,
    // how it is, kept between fights
    #[serde(default)]
    pub hp: i32,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub uses: BTreeMap<String, u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub conditions: Vec<String>,
    #[serde(default)]
    pub deaths: DeathSaves,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub dice_used: u32,
    /// The party level the DM was last told it is ready for.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub told: u32,
}

impl Sidekick {
    /// The id of the creature made of it.
    pub fn creature(&self) -> String {
        format!("sidekick_{}", self.id)
    }

    /// Its Hit Dice: how many, and their sides.
    pub fn hit_dice(&self) -> (u32, u32) {
        let (n, die) = hit_dice(&self.base);
        (n + self.level.saturating_sub(1), die)
    }

    /// Levels whose Hit Die nobody rolled yet.
    pub fn owed(&self) -> u32 {
        self.level.saturating_sub(1).saturating_sub(self.rolls.len() as u32)
    }
}

/// Something to choose for a sidekick, and what was.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Choice {
    pub key: String,
    pub label: String,
    /// The feature's words.
    pub text: String,
    pub count: usize,
    /// Id and name.
    pub options: Vec<(String, String)>,
    pub picked: Vec<String>,
    /// The same one can be picked again (an ability score by 2).
    pub twice: bool,
}

impl Choice {
    /// How many are still to pick.
    pub fn left(&self) -> usize {
        let most = if self.twice { self.count } else { self.count.min(self.options.len()) };
        most.saturating_sub(self.picked.len())
    }
}

fn slug(s: &str) -> String {
    crate::model::Character::slug(s)
}

/// Its Hit Dice as its stat block has them, or one of its size.
pub(crate) fn hit_dice(c: &Creature) -> (u32, u32) {
    let read = || {
        let (n, rest) = c.hp_formula.trim().split_once('d')?;
        let die: String = rest.chars().take_while(char::is_ascii_digit).collect();
        Some((n.trim().parse().ok()?, die.parse().ok().filter(|d| *d > 0)?))
    };
    read().unwrap_or_else(|| {
        let die = match c.size.to_lowercase().as_str() {
            "tiny" => 4,
            "small" => 6,
            "large" => 10,
            "huge" => 12,
            "gargantuan" => 20,
            _ => 8,
        };
        let con = c.abilities.modifier("con") as f64;
        (((c.hp as f64) / (die as f64 / 2.0 + 0.5 + con).max(1.0)).round().max(1.0) as u32, die)
    })
}

impl SidekickClass {
    fn at<T: Clone + Default>(list: &[T], level: u32) -> T {
        list.get((level.max(1) as usize - 1).min(list.len().max(1) - 1)).cloned().unwrap_or_default()
    }

    pub fn proficiency_at(&self, level: u32) -> i32 {
        Self::at(&self.proficiency, level)
    }

    /// Its spell slots at a level, from 1st up.
    pub fn slots_at(&self, level: u32) -> Vec<u32> {
        self.casting.as_ref().map(|c| Self::at(&c.slots, level).split('/').filter_map(|n| n.trim().parse().ok()).collect()).unwrap_or_default()
    }

    fn role(&self, sk: &Sidekick) -> Option<&Role> {
        let k = self.casting.as_ref()?;
        let id = sk.picks.get("role").and_then(|p| p.first())?;
        k.roles.iter().find(|r| r.id == *id)
    }

    /// The features it has, options picked and older versions left out.
    pub fn powers(&self, sk: &Sidekick) -> Vec<Power> {
        let mut out: Vec<Power> = Vec::new();
        for f in self.features.iter().filter(|f| f.level <= sk.level) {
            let mut f = f.clone();
            if !f.options.is_empty() {
                let picked = sk.picks.get(&key_of(&f, "option")).and_then(|p| p.first()).and_then(|id| f.options.iter().find(|o| slug(&o.name) == *id)).cloned();
                match picked {
                    Some(o) => f = Power { level: f.level, name: format!("{}: {}", f.name, o.name), ..o },
                    None => continue,
                }
            }
            if !f.does.is_empty() {
                out.retain(|x| x.name != f.name || x.does != f.does);
            }
            out.push(f);
        }
        out
    }

    /// Everything there is to choose at its level.
    pub fn choices(&self, sk: &Sidekick, lib: &Library) -> Vec<Choice> {
        let mut out: Vec<Choice> = Vec::new();
        let picked = |k: &str| sk.picks.get(k).cloned().unwrap_or_default();
        let skill_name = |k: &str| lib.rules.skills.iter().find(|s| s.key == k).map_or_else(|| k.replace('_', " "), |s| s.name.clone());
        let mut trained: Vec<String> = sk.base.skills.keys().cloned().collect();
        let mut expert: Vec<String> = Vec::new();
        let mut safe: Vec<String> = sk.base.saves.keys().cloned().collect();
        for f in self.features.iter().filter(|f| f.level <= sk.level) {
            let mut add = |what: &str, label: String, count: usize, options: Vec<(String, String)>| -> Vec<String> {
                let key = key_of(f, what);
                let mut p = picked(&key);
                p.retain(|x| options.iter().any(|o| o.0 == *x));
                out.push(Choice { key, label, text: f.text.clone(), count, options, picked: p.clone(), twice: false });
                p
            };
            if !f.saves.is_empty() {
                let o = f.saves.iter().filter(|s| !safe.contains(s)).map(|s| (s.clone(), crate::sheet::ability_name(s).to_string())).collect();
                safe.extend(add("save", format!("{}: a saving throw", f.name), 1, o));
            }
            if f.skills > 0 {
                let o = lib.rules.skills.iter().filter(|s| (f.skill_list.is_empty() || f.skill_list.contains(&s.key)) && !trained.contains(&s.key)).map(|s| (s.key.clone(), s.name.clone())).collect();
                trained.extend(add("skills", format!("{}: skills", f.name), f.skills as usize, o));
            }
            if f.expertise > 0 {
                let mut o: Vec<(String, String)> = trained.iter().filter(|s| !expert.contains(s)).map(|s| (s.clone(), skill_name(s))).collect();
                o.sort_by(|a, b| a.1.cmp(&b.1));
                expert.extend(add("expertise", format!("{} (level {}): skills", f.name, f.level), f.expertise as usize, o));
            }
            if f.does == "school_damage" {
                let schools: std::collections::BTreeSet<String> = lib.spells.values().filter(|s| !s.school.trim().is_empty()).map(|s| s.school.trim().to_lowercase()).collect();
                add("school", format!("{}: a school of magic", f.name), 1, schools.into_iter().map(|s| (s.clone(), cap(&s))).collect());
            }
            if !f.options.is_empty() {
                add("option", f.name.clone(), 1, f.options.iter().map(|o| (slug(&o.name), o.name.clone())).collect());
            }
        }
        let mut scores = sk.base.abilities;
        for l in self.increases.iter().filter(|l| **l <= sk.level) {
            let key = format!("increase:{l}");
            let mut mine: Vec<String> = Vec::new();
            // (nothing goes above 20 this way)
            for a in picked(&key) {
                if let Some(v) = scores.get_mut(&a).filter(|v| **v < 20) {
                    *v += 1;
                    mine.push(a);
                }
            }
            out.push(Choice {
                key,
                label: format!("Ability scores (level {l})"),
                text: "One score by 2, or two scores by 1; none above 20.".into(),
                count: 2,
                options: scores.iter().map(|(k, v)| (k.to_string(), format!("{} {v}", crate::sheet::ability_name(k)))).collect(),
                picked: mine,
                twice: true,
            });
        }
        if let Some(k) = &self.casting {
            out.push(Choice { key: "role".into(), label: "Spellcasting role".into(), text: String::new(), count: 1, options: k.roles.iter().map(|r| (r.id.clone(), r.name.clone())).collect(), picked: picked("role"), twice: false });
            if let Some(role) = self.role(sk) {
                let top = self.slots_at(sk.level).len() as u32;
                for (key, label, count, levels) in [("cantrips", "Cantrips", Self::at(&k.cantrips, sk.level), 0..=0), ("spells", "Spells", Self::at(&k.spells, sk.level), 1..=top)] {
                    let mut v: Vec<&crate::model::Spell> = lib.spells.values().filter(|s| !s.hidden && levels.contains(&s.level) && role.lists.iter().any(|l| crate::play::on_class_list(lib, l, s))).collect();
                    v.sort_by(|a, b| (a.level, &a.name).cmp(&(b.level, &b.name)));
                    let options: Vec<(String, String)> = v.into_iter().map(|s| (s.id.clone(), if s.level == 0 { s.name.clone() } else { format!("{} ({})", s.name, s.level) })).collect();
                    let mut p = picked(key);
                    p.retain(|x| options.iter().any(|o| o.0 == *x));
                    out.push(Choice { key: key.into(), label: label.into(), text: String::new(), count: count as usize, options, picked: p, twice: false });
                }
            }
        }
        out
    }
}

fn key_of(f: &Power, what: &str) -> String {
    format!("{}:{}:{what}", slug(&f.name), f.level)
}

fn cap(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// "1d6 + 2" as its dice and what is added.
fn split_flat(d: &str) -> (String, i32) {
    let d = d.trim();
    if let Some(i) = d.rfind(['+', '-', '\u{2212}']).filter(|i| *i > 0) {
        let sign = if d[i..].starts_with('+') { 1 } else { -1 };
        let digits = d[i..].trim_start_matches(['+', '-', '\u{2212}']).trim();
        if let Ok(n) = digits.parse::<i32>() {
            return (d[..i].trim().to_string(), sign * n);
        }
    }
    (d.to_string(), 0)
}

fn join_flat(dice: &str, n: i32) -> String {
    match n {
        0 => dice.to_string(),
        n if n > 0 => format!("{dice} + {n}"),
        n => format!("{dice} - {}", -n),
    }
}

fn average(dice: &str, flat: i32) -> Option<i32> {
    let (n, die) = dice.split_once('d')?;
    let (n, die): (i32, i32) = (if n.trim().is_empty() { 1 } else { n.trim().parse().ok()? }, die.trim().parse().ok()?);
    Some((n * (die + 1) / 2 + flat).max(0))
}

/// Every "(1d6 + 2)" of an attack's words that adds `was` adds `now`, and the
/// average before it follows. Dice that add nothing are only the attack's own.
fn new_damage(text: &str, own: &str, was: i32, now: i32) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(open) = rest.find('(') {
        let Some(close) = rest[open..].find(')').map(|c| open + c) else { break };
        let (dice, flat) = split_flat(&rest[open + 1..close]);
        let mut head = rest[..open].to_string();
        let ours = average(&dice, 0).is_some() && flat == was && (was != 0 || dice == own);
        if ours && was != now {
            // "5 (1d6 + 2)"
            let trimmed = head.trim_end();
            let start = trimmed.rfind(|c: char| !c.is_ascii_digit()).map_or(0, |i| i + trimmed[i..].chars().next().map_or(1, char::len_utf8));
            if let (true, Some(avg)) = (start < trimmed.len(), average(&dice, now)) {
                head = format!("{}{avg} ", &trimmed[..start]);
            }
            out.push_str(&format!("{head}({})", join_flat(&dice, now)));
        } else {
            out.push_str(&rest[..=close]);
        }
        rest = &rest[close + 1..];
    }
    out.push_str(rest);
    out
}

/// The numbers after `word` ("DC 12", "+4 to hit"), changed by `f`.
fn each_dc(text: &str, f: &dyn Fn(i32) -> i32) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(i) = rest.find("DC ") {
        let digits: String = rest[i + 3..].chars().take_while(char::is_ascii_digit).collect();
        out.push_str(&rest[..i + 3]);
        rest = &rest[i + 3 + digits.len()..];
        if let Ok(n) = digits.parse::<i32>() {
            out.push_str(&f(n).to_string());
        }
    }
    out.push_str(rest);
    out
}

fn each_to_hit(text: &str, f: &dyn Fn(i32) -> i32) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(i) = rest.find(" to hit") {
        let head = &rest[..i];
        let start = head.rfind(['+', '-']).filter(|s| !head[s + 1..].is_empty() && head[s + 1..].chars().all(|c| c.is_ascii_digit()));
        match start.and_then(|s| Some((s, head[s..].parse::<i32>().ok()?))) {
            Some((s, n)) => out.push_str(&format!("{}{}", &head[..s], fmt_bonus(f(n) as i64))),
            None => out.push_str(head),
        }
        out.push_str(" to hit");
        rest = &rest[i + 7..];
    }
    out.push_str(rest);
    out
}

/// What a level and new ability scores change in the numbers of a stat block.
struct Shift<'a> {
    was: &'a Abilities,
    now: &'a Abilities,
    was_pb: i32,
    pb: i32,
    to_hit: i32,
}

impl Shift<'_> {
    fn moved(&self, a: &str) -> i32 {
        self.now.modifier(a) - self.was.modifier(a)
    }

    /// How much more a number that is `base` over its proficiency bonus gets:
    /// what the ability it comes from gained, going by the first that fits.
    fn from(&self, base: i32, order: &[&str]) -> i32 {
        order.iter().find(|a| self.was.modifier(a) == base).map_or(0, |a| self.moved(a))
    }

    fn feature(&self, f: &mut Feature) {
        let more = self.pb - self.was_pb;
        let mental = ["cha", "wis", "int"];
        let mut hit = |n: i32| n + more + self.to_hit + self.from(n - self.was_pb, &mental);
        if let Some(a) = f.attack.as_mut() {
            let base = a.to_hit - self.was_pb;
            let spell = f.description.contains("Spell Attack");
            let (dice, flat) = split_flat(&a.damage);
            // Strength or Dexterity: when it could be either, the one that gained more
            let gain = if spell { self.from(base, &mental) } else { ["str", "dex"].iter().filter(|k| self.was.modifier(k) == base).map(|k| self.moved(k)).max().unwrap_or(0) };
            let harder = if flat == base && !(spell && flat == 0) && average(&dice, 0).is_some() { gain } else { 0 };
            let (old, new) = (a.to_hit, a.to_hit + more + self.to_hit + gain);
            a.to_hit = new;
            if harder != 0 {
                a.damage = join_flat(&dice, flat + harder);
                f.description = new_damage(&f.description, &dice, flat, flat + harder);
            }
            f.description = each_to_hit(&f.description, &|n| if n == old { new } else { n });
        } else {
            f.description = each_to_hit(&f.description, &mut hit);
        }
        let order = ["con", "str", "cha", "wis", "int", "dex"];
        let dc = |n: i32| n + more + self.from(n - 8 - self.was_pb, &order);
        f.description = each_dc(&f.description, &dc);
    }
}

/// The attack a weapon gives it.
fn armed(it: &Item, now: &Abilities, pb: i32, more: i32) -> Vec<Feature> {
    let Some(w) = &it.weapon else { return Vec::new() };
    let has = |p: &str| w.properties.iter().any(|x| x.to_lowercase().starts_with(p));
    let ranged = w.kind.eq_ignore_ascii_case("ranged");
    let m = match (has("finesse"), ranged) {
        (true, _) => now.modifier("str").max(now.modifier("dex")),
        (_, true) => now.modifier("dex"),
        _ => now.modifier("str"),
    };
    let plus = w.bonus.max(it.bonus);
    let hit = pb + m + plus + more;
    let near = if has("reach") { "reach 10 ft." } else { "reach 5 ft." };
    let far = format!("range {} ft.", w.range);
    let (kind, reach) = match (ranged, has("thrown") && !w.range.is_empty()) {
        (true, _) => ("Ranged", far),
        (_, true) => ("Melee or Ranged", format!("{near} or {far}")),
        _ => ("Melee", near.to_string()),
    };
    let mut ways = vec![(it.name.clone(), w.damage.clone())];
    if !w.versatile.is_empty() {
        ways.push((format!("{} (two hands)", it.name), w.versatile.clone()));
    }
    ways.into_iter()
        .map(|(name, dice)| {
            let damage = join_flat(&dice, m + plus);
            let avg = average(&dice, m + plus).map(|n| format!("{n} ")).unwrap_or_default();
            Feature {
                name,
                level: 1,
                description: format!("{kind} Weapon Attack: {} to hit, {reach}, one target. Hit: {avg}({damage}) {} damage.", fmt_bonus(hit as i64), w.damage_type),
                attack: Some(Attack { to_hit: hit, reach: reach.clone(), damage, damage_type: w.damage_type.clone(), ..Default::default() }),
                ..Default::default()
            }
        })
        .collect()
}

/// How much of a Dexterity bonus its armor lets through.
fn dex_cap(note: &str) -> i32 {
    let n = note.to_lowercase();
    let any = |l: &[&str]| l.iter().any(|w| n.contains(w));
    if any(&["ring mail", "chain mail", "splint", "plate armor", "plate mail"]) || n.trim() == "plate" {
        0
    } else if any(&["hide", "chain shirt", "scale", "breastplate", "half plate"]) {
        2
    } else {
        i32::MAX
    }
}

fn skill_ability(lib: &Library, skill: &str) -> String {
    lib.rules.skills.iter().find(|k| k.key == skill).map(|k| k.ability.clone()).unwrap_or_default()
}

/// The creature a sidekick is now. Without its class (the book is gone) it
/// is the creature it was.
pub fn build(sk: &Sidekick, class: Option<&SidekickClass>, lib: &Library) -> Creature {
    let mut c = crate::creature_templates::own(&sk.base);
    c.id = sk.creature();
    c.name = sk.name.clone();
    c.hidden = true;
    c.lair = None;
    c.lore.clear();
    if !sk.base.id.is_empty() && !c.made_from.contains(&sk.base.id) {
        c.made_from.push(sk.base.id.clone());
    }
    let Some(class) = class else { return c };
    c.description = format!("{}, a level {} {}.", sk.base.name, sk.level, class.name);
    let choices = class.choices(sk, lib);
    let picks = |what: &str| -> Vec<String> { choices.iter().filter(|x| x.key.ends_with(what)).flat_map(|x| x.picked.iter().cloned()).collect() };
    let powers = class.powers(sk);
    let total = |does: &str| powers.iter().filter(|p| p.does == does).map(|p| p.amount).sum::<i32>();

    // ability scores, and what comes from them
    for a in choices.iter().filter(|x| x.key.starts_with("increase:")).flat_map(|x| &x.picked) {
        if let Some(v) = c.abilities.get_mut(a) {
            *v += 1;
        }
    }
    let (was, now) = (sk.base.abilities, c.abilities);
    let (was_pb, pb) = (sk.base.proficiency_bonus(), class.proficiency_at(sk.level));
    let shift = Shift { was: &was, now: &now, was_pb, pb, to_hit: total("to_hit") };
    if class.casting.is_some() {
        c.traits.retain(|f| !crate::creature_actions::plain(&f.name).eq_ignore_ascii_case("Spellcasting"));
    }
    for f in c.traits.iter_mut().chain(&mut c.actions).chain(&mut c.bonus_actions).chain(&mut c.reactions) {
        shift.feature(f);
    }

    // hit points: a Hit Die for each level after the first
    let con = now.modifier("con");
    let (n, die) = hit_dice(&sk.base);
    let first = if sk.base.hp > 0 { sk.base.hp } else { average(&format!("{n}d{die}"), n as i32 * was.modifier("con")).unwrap_or(1) };
    c.hp = (first + shift.moved("con") * n as i32).max(1) + sk.rolls.iter().map(|r| (*r as i32 + con).max(1)).sum::<i32>();
    c.hp_formula = join_flat(&format!("{}d{die}", n + sk.rolls.len() as u32), (n as i32 + sk.rolls.len() as i32) * con);

    // saves and skills
    for (k, v) in c.saves.iter_mut() {
        *v += pb - was_pb + shift.moved(k);
    }
    for k in picks(":save") {
        let v = now.modifier(&k) + pb;
        let e = c.saves.entry(k).or_insert(v);
        *e = (*e).max(v);
    }
    let passive = |c: &Creature| 10 + c.skills.get("perception").copied().unwrap_or_else(|| c.abilities.modifier("wis"));
    let was_passive = passive(&sk.base);
    for (k, v) in c.skills.iter_mut() {
        let a = skill_ability(lib, k);
        // a book's expertise counts the bonus twice
        let times = if *v >= was.modifier(&a) + 2 * was_pb { 2 } else { 1 };
        *v += times * (pb - was_pb) + shift.moved(&a);
    }
    for k in picks(":skills") {
        let v = now.modifier(&skill_ability(lib, &k)) + pb;
        c.skills.entry(k).or_insert(v);
    }
    for k in picks(":expertise") {
        let v = now.modifier(&skill_ability(lib, &k)) + 2 * pb;
        let e = c.skills.entry(k).or_insert(v);
        *e = (*e).max(v);
    }
    let more = passive(&c) - was_passive;
    if let Some(s) = c.senses.iter_mut().find(|s| s.to_lowercase().starts_with("passive")) {
        *s = s.split(' ').map(|w| w.parse::<i32>().map_or_else(|_| w.to_string(), |n| (n + more).to_string())).collect::<Vec<_>>().join(" ");
    }

    // armor and weapons: its own, and what it was given
    let dex = now.modifier("dex");
    let cap_ = dex_cap(&c.ac_note);
    c.ac += dex.min(cap_) - was.modifier("dex").min(cap_);
    let given: Vec<&Item> = sk.gear.iter().filter_map(|g| lib.items.get(g)).collect();
    let mut note = Vec::new();
    if let Some((it, a)) = given.iter().filter_map(|i| Some((i, i.armor.as_ref()?))).find(|(_, a)| a.category != "shield") {
        let most = a.dex_cap.unwrap_or(if a.category == "heavy" { 0 } else { i32::MAX });
        c.ac = a.base_ac + if a.category == "heavy" { 0 } else { dex.min(most) } + a.bonus.max(it.bonus);
        note.push(it.name.to_lowercase());
    }
    if let Some((it, a)) = given.iter().filter_map(|i| Some((i, i.armor.as_ref()?))).find(|(_, a)| a.category == "shield") {
        if !note.is_empty() || !c.ac_note.to_lowercase().contains("shield") {
            c.ac += a.base_ac + a.bonus.max(it.bonus);
        }
        if note.is_empty() && !c.ac_note.is_empty() {
            note.push(c.ac_note.clone());
        }
        note.push(it.name.to_lowercase());
    }
    if !note.is_empty() {
        c.ac_note = note.join(", ");
    }
    c.ac += total("armor");
    for it in &given {
        c.actions.extend(armed(it, &now, pb, shift.to_hit));
    }

    // its features, as traits
    for p in &powers {
        let works_like = match p.does.as_str() {
            "evasion" => "Evasion",
            "reliable" => "Reliable Talent",
            _ => "",
        };
        c.traits.push(Feature { name: p.name.clone(), level: p.level, description: p.text.clone(), works_like: works_like.into(), ..Default::default() });
    }
    if let (Some(role), Some(_)) = (class.role(sk), &class.casting) {
        let m = now.modifier(&role.ability);
        let mut known = picks("cantrips");
        known.extend(picks("spells"));
        let of = |level: u32| {
            let v: Vec<String> = known.iter().filter_map(|id| lib.spells.get(id)).filter(|s| s.level == level).map(|s| s.name.to_lowercase()).collect();
            if v.is_empty() { "none".to_string() } else { v.join(", ") }
        };
        let mut text = format!(
            "It casts spells as a {} {}. Its spellcasting ability is {} (spell save DC {}, {} to hit with spell attacks). It knows these spells:\nCantrips (at will): {}",
            role.name,
            class.name,
            crate::sheet::ability_name(&role.ability),
            8 + pb + m,
            fmt_bonus((pb + m) as i64),
            of(0)
        );
        for (i, n) in class.slots_at(sk.level).iter().enumerate() {
            let l = i as u32 + 1;
            let th = match l {
                1 => "1st",
                2 => "2nd",
                3 => "3rd",
                _ => "",
            };
            let th = if th.is_empty() { format!("{l}th") } else { th.to_string() };
            text.push_str(&format!("\n{th} level ({n} slot{}): {}", if *n == 1 { "" } else { "s" }, of(l)));
        }
        c.traits.push(Feature { name: "Spellcasting".into(), level: 1, description: text, ..Default::default() });
        for id in known {
            if !c.spells.contains(&id) {
                c.spells.push(id);
            }
        }
    }
    c
}

impl World {
    pub fn sidekick(&self, id: u64) -> Option<&Sidekick> {
        self.campaign.sidekicks.iter().find(|s| s.id == id)
    }

    fn sidekick_mut(&mut self, id: u64) -> Result<&mut Sidekick, String> {
        self.campaign.sidekicks.iter_mut().find(|s| s.id == id).ok_or_else(|| "that sidekick is gone".into())
    }

    /// The party's average level, rounded down: a sidekick's own.
    pub fn party_level(&self) -> Option<u32> {
        let l: Vec<u32> = self.campaign.characters.iter().map(|c| c.total_level().max(1)).collect();
        (!l.is_empty()).then(|| l.iter().sum::<u32>() / l.len() as u32)
    }

    /// The levels an encounter is weighed against: every character's, and
    /// every sidekick's that comes along.
    pub fn party_levels(&self) -> Vec<u32> {
        let along = self.campaign.sidekicks.iter().filter(|s| !s.away && self.campaign.character(&s.friend).is_some());
        self.campaign.characters.iter().map(|c| c.total_level().max(1)).chain(along.map(|s| s.level)).collect()
    }

    /// The creatures that can be sidekicks, by name.
    pub fn sidekick_creatures(&self, class: &str) -> Vec<(String, String, String)> {
        let rules = &self.library.sidekicks;
        let Some(k) = rules.class(class) else { return Vec::new() };
        let off = self.library.off_packs(&self.campaign.settings);
        let mut v: Vec<(String, String, String)> = self.library.creatures.values().filter(|c| !c.id.starts_with("sidekick_") && rules.can_be(c, k).is_ok() && self.library.excluded_pack(crate::model::Kind::Creature, &c.id, &off).is_none()).map(|c| (c.id.clone(), c.name.clone(), c.cr.clone())).collect();
        v.sort_by(|a, b| a.1.cmp(&b.1));
        v
    }

    /// A creature joins the party as a sidekick of its average level. The
    /// creature in the library stays as it is.
    pub fn new_sidekick(&mut self, creature: &str, name: &str, class: &str, friend: &str, dm_runs: bool) -> Result<u64, String> {
        let base = self.library.creatures.get(creature).cloned().ok_or("pick a creature first")?;
        let rules = &self.library.sidekicks;
        let k = rules.class(class).ok_or("pick a class first")?;
        rules.can_be(&base, k)?;
        let top = k.proficiency.len() as u32;
        let who = self.campaign.character(friend).map(|c| c.name.clone()).ok_or("pick whose friend it is")?;
        let level = self.party_level().unwrap_or(1).clamp(1, top);
        let id = self.campaign.sidekicks.iter().map(|s| s.id).max().unwrap_or(0) + 1;
        let name = if name.trim().is_empty() { base.name.clone() } else { name.trim().to_string() };
        let hp = base.hp;
        self.campaign.sidekicks.push(Sidekick {
            id,
            name: name.clone(),
            class: class.into(),
            level,
            base: Box::new(base),
            friend: friend.into(),
            dm_runs,
            picks: BTreeMap::new(),
            rolls: Vec::new(),
            gear: Vec::new(),
            guards: true,
            away: false,
            hp,
            uses: BTreeMap::new(),
            conditions: Vec::new(),
            deaths: DeathSaves::default(),
            dice_used: 0,
            told: level,
        });
        self.rebuild_sidekick(id);
        self.campaign.say("", format!("{name} joins the party as {who}'s sidekick"), "turn");
        self.touch();
        Ok(id)
    }

    /// Put its new numbers in play: hit points it gains are its own at once.
    pub(crate) fn rebuild_sidekick(&mut self, id: u64) {
        let Some(sk) = self.sidekick(id).cloned() else { return };
        let was = self.library.creatures.get(&sk.creature()).map(|c| c.hp);
        let c = build(&sk, self.library.sidekicks.class(&sk.class), &self.library);
        let gain = was.map_or(0, |w| c.hp - w);
        self.make_known(&c);
        let new_hp = |hp: i32| if hp > 0 { (hp + gain.max(0)).clamp(1, c.hp) } else { hp };
        if let Ok(s) = self.sidekick_mut(id) {
            s.hp = new_hp(s.hp);
        }
        if let Some(x) = self.sidekick_there(id).and_then(|cid| self.campaign.encounter.find_mut(&cid)) {
            (x.hp, x.hp_max, x.ac, x.name, x.size) = (new_hp(x.hp), c.hp, c.ac, c.name.clone(), c.size.clone());
        }
    }

    pub(crate) fn rebuild_sidekicks(&mut self) {
        for id in self.campaign.sidekicks.iter().map(|s| s.id).collect::<Vec<_>>() {
            self.rebuild_sidekick(id);
        }
    }

    /// What there is to choose for it.
    pub fn sidekick_choices(&self, id: u64) -> Vec<Choice> {
        let Some(sk) = self.sidekick(id) else { return Vec::new() };
        self.library.sidekicks.class(&sk.class).map(|k| k.choices(sk, &self.library)).unwrap_or_default()
    }

    pub fn pick_sidekick(&mut self, id: u64, key: &str, picks: Vec<String>) -> Result<(), String> {
        let c = self.sidekick_choices(id).into_iter().find(|c| c.key == key).ok_or("nothing to choose there")?;
        if picks.len() > c.count {
            return Err(format!("{}: pick {}", c.label, c.count));
        }
        if let Some(bad) = picks.iter().find(|p| !c.options.iter().any(|o| o.0 == **p)) {
            return Err(format!("{}: {bad} isn't one of them", c.label));
        }
        self.sidekick_mut(id)?.picks.insert(key.into(), picks);
        self.rebuild_sidekick(id);
        self.touch();
        Ok(())
    }

    /// The level it is ready for, when the party's average went past its own.
    pub fn sidekick_ready(&self, id: u64) -> Option<u32> {
        let sk = self.sidekick(id)?;
        let top = self.library.sidekicks.class(&sk.class)?.proficiency.len() as u32;
        (sk.level < top && self.party_level()? > sk.level).then_some(sk.level + 1)
    }

    /// It gains a level: its numbers follow, and its Hit Die is owed a roll.
    pub fn level_sidekick(&mut self, id: u64) -> Result<u32, String> {
        let sk = self.sidekick(id).cloned().ok_or("that sidekick is gone")?;
        let top = self.library.sidekicks.class(&sk.class).ok_or("its class isn't in your books any more")?.proficiency.len() as u32;
        if sk.level >= top {
            return Err(format!("{} is at the highest level", sk.name));
        }
        self.sidekick_mut(id)?.level += 1;
        self.rebuild_sidekick(id);
        self.campaign.say("", format!("{} reaches level {}", sk.name, sk.level + 1), "turn");
        self.touch();
        Ok(sk.level + 1)
    }

    /// A level gained by mistake is taken back, with its Hit Die.
    pub fn unlevel_sidekick(&mut self, id: u64) -> Result<(), String> {
        let s = self.sidekick_mut(id)?;
        if s.level <= 1 {
            return Err(format!("{} is at level 1", s.name));
        }
        s.level -= 1;
        s.rolls.truncate(s.level as usize - 1);
        self.rebuild_sidekick(id);
        self.touch();
        Ok(())
    }

    /// Hit Dice were rolled for its new levels. A line for the table.
    pub(crate) fn sidekick_rolled(&mut self, id: u64, dice: &[u32]) -> String {
        let Some(sk) = self.sidekick(id).cloned() else { return String::new() };
        let before = self.library.creatures.get(&sk.creature()).map_or(0, |c| c.hp);
        if let Ok(s) = self.sidekick_mut(id) {
            s.rolls.extend(dice.iter().take(sk.owed() as usize));
        }
        self.rebuild_sidekick(id);
        let now = self.library.creatures.get(&sk.creature()).map_or(0, |c| c.hp);
        format!("{}'s hit point maximum goes from {before} to {now}", sk.name)
    }

    /// The DM rolls its new Hit Dice, for one they run.
    pub fn roll_sidekick_hp(&mut self, id: u64) -> Result<String, String> {
        let sk = self.sidekick(id).cloned().ok_or("that sidekick is gone")?;
        let (_, die) = sk.hit_dice();
        let mut dice = Vec::new();
        for i in 0..sk.owed() {
            self.rng.about(format!("{}: Hit Die for level {}", sk.name, sk.rolls.len() as u32 + 2 + i));
            dice.push(self.rng.roll_die(die));
        }
        if dice.is_empty() {
            return Err("nothing to roll".into());
        }
        let shown: Vec<String> = dice.iter().map(u32::to_string).collect();
        let text = format!("{}d{die} [{}]: {}", dice.len(), shown.join(", "), self.sidekick_rolled(id, &dice));
        self.campaign.log(text.clone());
        self.touch();
        Ok(text)
    }

    /// Give it a weapon or armor, or take it back.
    pub fn arm_sidekick(&mut self, id: u64, item: &str, has: bool) -> Result<(), String> {
        if has && !self.library.items.get(item).is_some_and(|i| i.weapon.is_some() || i.armor.is_some()) {
            return Err("only weapons and armor change its numbers".into());
        }
        let s = self.sidekick_mut(id)?;
        s.gear.retain(|g| g != item);
        if has {
            s.gear.push(item.into());
        }
        self.rebuild_sidekick(id);
        self.touch();
        Ok(())
    }

    pub fn rename_sidekick(&mut self, id: u64, name: &str) -> Result<(), String> {
        if name.trim().is_empty() {
            return Err("it needs a name".into());
        }
        self.sidekick_mut(id)?.name = name.trim().into();
        self.rebuild_sidekick(id);
        self.touch();
        Ok(())
    }

    /// Whose friend it is, and who runs it: that character's player, or the DM.
    pub fn hand_sidekick(&mut self, id: u64, friend: &str, dm_runs: bool) -> Result<(), String> {
        if self.campaign.character(friend).is_none() {
            return Err("no such character".into());
        }
        let s = self.sidekick_mut(id)?;
        (s.friend, s.dm_runs) = (friend.into(), dm_runs);
        self.touch();
        Ok(())
    }

    pub fn sidekick_guards(&mut self, id: u64, on: bool) -> Result<(), String> {
        self.sidekick_mut(id)?.guards = on;
        self.touch();
        Ok(())
    }

    /// Left behind, or along again.
    pub fn sidekick_away(&mut self, id: u64, away: bool) -> Result<(), String> {
        self.sidekick_mut(id)?.away = away;
        let friend = self.sidekick(id).map(|s| s.friend.clone()).unwrap_or_default();
        if let Some(c) = self.campaign.character_mut(&friend).and_then(|ch| ch.companions.iter_mut().find(|c| c.id == KEPT + id)) {
            c.away = away;
            if away {
                c.out = false;
            }
        }
        if let Some(cid) = self.sidekick_there(id).filter(|_| away) {
            self.leaves(&cid, "stays behind");
        }
        self.touch();
        Ok(())
    }

    /// It is no longer a sidekick: its levels go with it.
    pub fn dismiss_sidekick(&mut self, id: u64) -> Result<String, String> {
        let sk = self.sidekick(id).cloned().ok_or("that sidekick is gone")?;
        self.campaign.sidekicks.retain(|s| s.id != id);
        self.campaign.asks.retain(|a| !a.effect.as_ref().is_some_and(|e| e.kind == HP_ROLL && e.ends == id));
        if let Some(cid) = self.sidekick_there(id) {
            self.leaves(&cid, "leaves the party");
        }
        for ch in &mut self.campaign.characters {
            ch.companions.retain(|c| c.id != KEPT + id);
        }
        self.campaign.called.retain(|c| c.id != sk.creature());
        self.library.creatures.remove(&sk.creature());
        self.touch();
        Ok(format!("{} leaves the party", sk.name))
    }

    /// Its combatant, when it is in the scene.
    pub fn sidekick_there(&self, id: u64) -> Option<String> {
        self.campaign.encounter.combatants.iter().find(|c| c.summoned.as_ref().is_some_and(|s| s.kept == KEPT + id)).map(|c| c.id.clone())
    }
}

/// A sidekick among a character's companions has this and its own number.
pub const KEPT: u64 = 1_000_000_000;

/// The kind of the roll for a new level's hit points.
pub(crate) const HP_ROLL: &str = "sidekick_hp";

/// What a new score is as a modifier, for the pickers.
pub fn modifier_of(score: i32) -> i32 {
    ability_mod(score)
}

/// Whether an attack's words are for reach (used by the DM's page).
pub fn is_melee(a: &Attack) -> bool {
    Reach::parse(&a.reach).melee > 0
}
