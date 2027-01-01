//! Making magic items: how much an item of each rarity should do (a book's
//! table, from `item_power.toml` files), checking an item against it, and
//! the ways to make a variant of one (another form, another damage type,
//! joined with another item).

use crate::library::Library;
use crate::model::{Item, ModOp};
use serde::{Deserialize, Serialize};

pub const FILE: &str = "item_power.toml";

/// Rarities from least to most (artifacts are past the table).
pub const RARITY_ORDER: [&str; 6] = ["common", "uncommon", "rare", "very rare", "legendary", "artifact"];

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ItemPower {
    pub rarities: Vec<Power>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Power {
    pub rarity: String,
    /// The highest level of spell the item should give.
    pub max_spell_level: u32,
    /// The highest bonus to AC, attacks, saves or checks (0: none).
    pub max_bonus: i32,
}

impl ItemPower {
    pub fn parse(text: &str) -> anyhow::Result<Self> {
        let p: ItemPower = toml::from_str(text)?;
        for r in &p.rarities {
            anyhow::ensure!(RARITY_ORDER.contains(&r.rarity.as_str()), "\"{}\" is not a rarity ({})", r.rarity, RARITY_ORDER.join(", "));
        }
        Ok(p)
    }

    /// Another file's rows replace these by rarity.
    pub fn add(&mut self, other: ItemPower) {
        for r in other.rarities {
            match self.rarities.iter_mut().find(|x| x.rarity == r.rarity) {
                Some(x) => *x = r,
                None => self.rarities.push(r),
            }
        }
    }

    pub fn of(&self, rarity: &str) -> Option<&Power> {
        self.rarities.iter().find(|r| r.rarity.eq_ignore_ascii_case(rarity))
    }

    /// The least rarity whose limits an item's bonus and spell level fit.
    pub fn least_rarity(&self, bonus: i32, spell_level: u32) -> Option<&Power> {
        RARITY_ORDER.iter().filter_map(|r| self.of(r)).find(|p| p.max_bonus >= bonus && p.max_spell_level >= spell_level)
    }
}

/// What an item gives that the table limits.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Gives {
    /// Bonuses, each with what it is to: ("+2 to AC", 2).
    pub bonuses: Vec<(String, i32)>,
    /// Spells its description names where it speaks of casting or spells:
    /// (name, level).
    pub spells: Vec<(String, u32)>,
}

impl Gives {
    pub fn bonus(&self) -> i32 {
        self.bonuses.iter().map(|b| b.1).max().unwrap_or(0)
    }
    pub fn spell_level(&self) -> u32 {
        self.spells.iter().map(|s| s.1).max().unwrap_or(0)
    }
}

/// A modifier target the table's bonus is for: AC, attack rolls, saving
/// throws and ability checks (skills and initiative are checks).
fn bonus_target(t: &str) -> Option<&'static str> {
    let head = t.split('.').next().unwrap_or(t);
    match head {
        "ac" => Some("AC"),
        "attack" => Some("attack rolls"),
        "save" => Some("saving throws"),
        "skill" | "check" | "initiative" => Some("ability checks"),
        "spell" if t == "spell.attack" => Some("spell attacks"),
        "spell" if t == "spell.dc" => Some("spell save DC"),
        _ => None,
    }
}

/// What an item gives: its bonuses, and the spells it speaks of.
pub fn gives(lib: &Library, it: &Item) -> Gives {
    let mut g = Gives::default();
    if let Some(w) = it.weapon.as_ref().filter(|w| w.bonus > 0) {
        g.bonuses.push((format!("+{} to attack and damage", w.bonus), w.bonus));
    }
    if let Some(a) = it.armor.as_ref().filter(|a| a.bonus > 0) {
        g.bonuses.push((format!("+{} to AC", a.bonus), a.bonus));
    }
    if it.bonus > 0 {
        g.bonuses.push((format!("+{} (made from a weapon or armor)", it.bonus), it.bonus));
    }
    for m in it.modifiers.iter().filter(|m| m.op == ModOp::Add) {
        let (Some(what), Ok(n)) = (bonus_target(&m.target), m.value.trim().parse::<i32>()) else { continue };
        if n > 0 {
            g.bonuses.push((format!("+{n} to {what}"), n));
        }
    }
    g.spells = spells_named(lib, &it.description);
    g
}

/// Spells named in a text, where the sentence speaks of casting or a spell
/// (so "fear" or "gate" in passing don't count). Each once, by level.
pub fn spells_named(lib: &Library, text: &str) -> Vec<(String, u32)> {
    let mut found: Vec<(String, u32)> = Vec::new();
    let sentences: Vec<String> = text.split(['.', '\n', ';']).map(|s| s.to_lowercase()).filter(|s| s.contains("cast") || s.contains("spell")).collect();
    if sentences.is_empty() {
        return found;
    }
    for s in lib.spells.values() {
        let name = s.name.to_lowercase();
        if name.len() < 3 || found.iter().any(|f| f.0.eq_ignore_ascii_case(&s.name)) {
            continue;
        }
        // a one-word name ("dawn", "fear") only right by "cast" or "spell"
        let one_word = !name.contains(' ');
        if sentences.iter().any(|t| if one_word { cast_word(t, &name) || listed(t, &name) } else { has_words(t, &name) }) {
            found.push((s.name.clone(), s.level));
        }
    }
    // "invulnerability" inside "globe of invulnerability" is the longer one
    let names: Vec<String> = found.iter().map(|f| f.0.to_lowercase()).collect();
    found.retain(|f| {
        let n = f.0.to_lowercase();
        !names.iter().any(|o| *o != n && has_words(o, &n))
    });
    found.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    found
}

/// A one-word spell name used as one: "cast" in the three words before
/// it, or "spell" just after ("cast the wish spell", "casts fireball").
fn cast_word(text: &str, name: &str) -> bool {
    let words: Vec<&str> = text.split(|c: char| !c.is_alphanumeric() && c != '\'').filter(|w| !w.is_empty()).collect();
    words.iter().enumerate().any(|(i, w)| {
        *w == name && (words[i.saturating_sub(3)..i].iter().any(|b| b.starts_with("cast")) || words.get(i + 1).is_some_and(|n| n.starts_with("spell")))
    })
}

/// A name in a list of spells: "one of the following spells: fear, slow, or
/// web".
fn listed(text: &str, name: &str) -> bool {
    text.split_once("following spells").and_then(|(_, r)| r.split_once(':')).is_some_and(|(_, r)| {
        r.split([',', '(']).flat_map(|p| p.split(" or ")).any(|p| p.trim().trim_start_matches("or ").trim_start_matches("and ").trim() == name)
    })
}

/// `words` in `text` with no letter just before or after.
fn has_words(text: &str, words: &str) -> bool {
    let mut from = 0;
    while let Some(at) = text[from..].find(words) {
        let start = from + at;
        let end = start + words.len();
        let before = text[..start].chars().next_back().is_some_and(|c| c.is_alphanumeric());
        let after = text[end..].chars().next().is_some_and(|c| c.is_alphanumeric());
        if !before && !after {
            return true;
        }
        from = end;
    }
    false
}

/// How an item stands against its rarity's limits.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Check {
    /// "Rare: spells up to 6th level, bonuses up to +2."
    pub limits: String,
    /// What goes past them.
    pub over: Vec<String>,
    /// The rarity it would fit, when that differs.
    pub fits: Option<String>,
}

/// An item against its rarity's limits; None when there is no table or no
/// rarity in it.
pub fn check(lib: &Library, it: &Item) -> Option<Check> {
    let table = &lib.item_power;
    let p = table.of(&it.rarity)?;
    let g = gives(lib, it);
    let mut c = Check { limits: format!("{}: spells up to {}, bonuses up to {}.", capital(&p.rarity), level_text(p.max_spell_level), if p.max_bonus > 0 { format!("+{}", p.max_bonus) } else { "none".into() }), ..Default::default() };
    for (what, n) in &g.bonuses {
        if *n > p.max_bonus {
            c.over.push(format!("{what} is more than {}", if p.max_bonus > 0 { format!("+{}", p.max_bonus) } else { "none".into() }));
        }
    }
    for (name, level) in &g.spells {
        if *level > p.max_spell_level {
            c.over.push(format!("it speaks of {name}, a {} spell", level_text(*level)));
        }
    }
    let least = table.least_rarity(g.bonus(), g.spell_level());
    if let Some(l) = least {
        // only when it is past its rarity: much of what an item does (extra
        // damage, resistances) the table does not count, so never "less"
        if !c.over.is_empty() && !l.rarity.eq_ignore_ascii_case(&p.rarity) {
            c.fits = Some(l.rarity.clone());
        }
    } else if !c.over.is_empty() {
        c.fits = Some("past the table".into());
    }
    Some(c)
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// "1st level", "cantrips".
pub fn level_text(level: u32) -> String {
    match level {
        0 => "cantrips".into(),
        1 => "1st level".into(),
        2 => "2nd level".into(),
        3 => "3rd level".into(),
        n => format!("{n}th level"),
    }
}

/// Whether an item should need attunement, by its answers to the two
/// questions (passing it around would be a problem; its bonus is one other
/// items give too). The second starts as true for an item with a bonus.
pub fn bonus_like_others(lib: &Library, it: &Item) -> bool {
    !gives(lib, it).bonuses.is_empty()
}

// ------------------------------------------------------------------ variants

/// A copy to change: a new name, and the same id with "_variant" (the
/// editor gives it one nothing else has).
pub fn variant(it: &Item) -> Item {
    Item { id: format!("{}_variant", it.id), name: format!("{} (variant)", it.name), ..it.clone() }
}

/// The item in another form: a mundane weapon's or armor's stats (its
/// magic bonus kept), or, made from any weapon of a kind, made from this
/// one instead.
pub fn with_form(it: &Item, form: &Item) -> Item {
    let mut v = it.clone();
    if !it.base.is_empty() {
        v.base = form.id.clone();
        return v;
    }
    let bonus = it.weapon.as_ref().map(|w| w.bonus).or(it.armor.as_ref().map(|a| a.bonus)).unwrap_or(0);
    v.weapon = form.weapon.clone().map(|mut w| {
        w.bonus = bonus;
        w
    });
    v.armor = form.armor.clone().map(|mut a| {
        a.bonus = bonus;
        a
    });
    v.kind = form.kind.clone();
    v.weight = form.weight;
    v
}

/// The item dealing (or resisting) another damage type: its weapon, its
/// modifiers and its description.
pub fn with_damage_type(it: &Item, from: &str, to: &str) -> Item {
    let (from, to) = (from.trim().to_lowercase(), to.trim().to_lowercase());
    let mut v = it.clone();
    if from.is_empty() || to.is_empty() || from == to {
        return v;
    }
    if let Some(w) = v.weapon.as_mut().filter(|w| w.damage_type == from) {
        w.damage_type = to.clone();
    }
    for m in &mut v.modifiers {
        m.target = m.target.split('.').map(|p| if p == from { to.as_str() } else { p }).collect::<Vec<_>>().join(".");
    }
    v.description = replace_words(&v.description, &from, &to);
    v
}

/// Whole-word replacing, keeping a capital letter.
fn replace_words(text: &str, from: &str, to: &str) -> String {
    let lower = text.to_lowercase();
    let mut out = String::new();
    let mut last = 0;
    let mut from_at = 0;
    while let Some(at) = lower[from_at..].find(from) {
        let start = from_at + at;
        let end = start + from.len();
        let before = lower[..start].chars().next_back().is_some_and(|c| c.is_alphanumeric());
        let after = lower[end..].chars().next().is_some_and(|c| c.is_alphanumeric());
        if !before && !after && text.is_char_boundary(start) && text.is_char_boundary(end) {
            out.push_str(&text[last..start]);
            let capital_first = text[start..].chars().next().is_some_and(|c| c.is_uppercase());
            out.push_str(&if capital_first { capital(to) } else { to.to_string() });
            last = end;
        }
        from_at = end;
    }
    out.push_str(&text[last..]);
    out
}

/// Two items made one: the first's form, both descriptions and modifiers,
/// attunement if either needs it, and a step more rare than the rarer.
pub fn joined(a: &Item, b: &Item) -> Item {
    let mut v = a.clone();
    v.name = format!("{} and {}", a.name, b.name);
    v.description = format!("{}\n\nFrom the {}:\n{}", a.description.trim_end(), b.name, b.description.trim());
    v.modifiers.extend(b.modifiers.iter().cloned());
    v.requires_attunement = a.requires_attunement || b.requires_attunement;
    v.cursed = a.cursed || b.cursed;
    if v.weapon.is_none() && v.armor.is_none() {
        v.weapon = b.weapon.clone();
        v.armor = b.armor.clone();
    }
    if v.base.is_empty() {
        v.base = b.base.clone();
    }
    v.bonus = a.bonus.max(b.bonus);
    let idx = |r: &str| RARITY_ORDER.iter().position(|x| x.eq_ignore_ascii_case(r)).unwrap_or(0);
    let top = idx(&a.rarity).max(idx(&b.rarity));
    v.rarity = RARITY_ORDER[(top + 1).min(4).max(top)].to_string();
    for t in &b.tags {
        if !v.tags.contains(t) {
            v.tags.push(t.clone());
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Armor, Modifier, Spell, Weapon};

    // made-up numbers, not a book's
    const TABLE: &str = r#"
[[rarities]]
rarity = "common"
max_spell_level = 0
max_bonus = 0
[[rarities]]
rarity = "uncommon"
max_spell_level = 2
max_bonus = 1
[[rarities]]
rarity = "rare"
max_spell_level = 4
max_bonus = 2
"#;

    fn lib() -> Library {
        let mut lib = Library::new();
        lib.item_power = ItemPower::parse(TABLE).unwrap();
        for (id, name, level) in [("blaze", "Blaze", 3), ("fear", "Fear", 3), ("spark", "Spark", 0)] {
            lib.spells.insert(id.into(), Spell { id: id.into(), name: name.into(), level, ..Default::default() });
        }
        lib
    }

    fn sword() -> Item {
        Item { id: "glow_sword".into(), name: "Glow Sword".into(), kind: "weapon".into(), rarity: "uncommon".into(), weapon: Some(Weapon { damage: "1d8".into(), damage_type: "slashing".into(), bonus: 1, ..Default::default() }), description: "It glows. You can cast blaze from it once a day. Foes feel fear of it, as the spell.".into(), ..Default::default() }
    }

    #[test]
    fn an_item_is_checked_against_its_rarity() {
        let lib = lib();
        let mut it = sword();
        let c = check(&lib, &it).unwrap();
        assert_eq!(c.limits, "Uncommon: spells up to 2nd level, bonuses up to +1.");
        assert_eq!(c.over, vec!["it speaks of Blaze, a 3rd level spell".to_string()], "fear isn't in a sentence about casting");
        assert_eq!(c.fits.as_deref(), Some("rare"));
        it.rarity = "rare".into();
        it.modifiers.push(Modifier { target: "save.all".into(), op: ModOp::Add, value: "3".into(), ..Default::default() });
        let c = check(&lib, &it).unwrap();
        assert_eq!(c.over, vec!["+3 to saving throws is more than +2".to_string()]);
        assert_eq!(c.fits.as_deref(), Some("past the table"));
        it.rarity = "legendary".into();
        assert!(check(&lib, &it).is_none(), "no row for it");
        assert!(ItemPower::parse("[[rarities]]\nrarity = \"epic\"").is_err());
    }

    #[test]
    fn variants_change_form_damage_and_join() {
        let lib = lib();
        let flail = Item { id: "flail".into(), name: "Flail".into(), kind: "weapon".into(), weight: 2.0, weapon: Some(Weapon { damage: "1d8".into(), damage_type: "bludgeoning".into(), ..Default::default() }), ..Default::default() };
        let v = with_form(&sword(), &flail);
        let w = v.weapon.unwrap();
        assert_eq!((w.damage_type.as_str(), w.bonus, v.weight), ("bludgeoning", 1, 2.0));
        let any = Item { base: "sword".into(), ..sword() };
        assert_eq!(with_form(&any, &flail).base, "flail");

        let mut hot = sword();
        hot.weapon.as_mut().unwrap().damage_type = "fire".into();
        hot.description = "Fire leaps from it: 2d6 fire damage. Firework.".into();
        hot.modifiers.push(Modifier { target: "resistance.fire".into(), op: ModOp::Grant, ..Default::default() });
        let v = with_damage_type(&hot, "fire", "cold");
        assert_eq!(v.weapon.unwrap().damage_type, "cold");
        assert_eq!(v.modifiers[0].target, "resistance.cold");
        assert_eq!(v.description, "Cold leaps from it: 2d6 cold damage. Firework.");

        let shield = Item { id: "ward".into(), name: "Ward".into(), rarity: "uncommon".into(), requires_attunement: true, armor: Some(Armor { base_ac: 2, category: "shield".into(), bonus: 1, ..Default::default() }), description: "It wards.".into(), ..Default::default() };
        let j = joined(&sword(), &shield);
        assert_eq!((j.rarity.as_str(), j.requires_attunement, j.name.as_str()), ("rare", true, "Glow Sword and Ward"));
        assert!(j.description.contains("From the Ward:\nIt wards."));
        assert!(check(&lib, &j).unwrap().over.is_empty());
        assert!(bonus_like_others(&lib, &sword()));
    }
}
