//! Templates: a set of changes put on a creature to make another ("any beast
//! can become a mud-touched one"). They come from a `creature_templates.toml`
//! file in a pack (see docs/CONTENT_FORMAT.md), so a new one needs no code.
//! The result is an ordinary creature: the one it was made from stays as it is.

use crate::class_options::DAMAGE_TYPES;
use crate::model::{parse_cr, Attack, Creature, Feature, ABILITY_KEYS};
use crate::range::Reach;
use crate::Library;
use serde::Deserialize;
use std::collections::BTreeMap;

pub const FILE: &str = "creature_templates.toml";

/// A template of a pack. Its texts may hold `{noun}` (what the creature is
/// called in its text: "dragon"), `{name}`, the words of what was picked,
/// `{dc_cha}`, `{hit_cha}`, `{mod_cha}` (any ability) and `{spells}`.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Template {
    pub id: String,
    pub name: String,
    pub page: u32,
    /// What it is, to read before using it.
    pub text: String,
    /// What the app can't settle: the challenge rating, a judgment call.
    pub note: String,
    pub fits: Fits,
    /// The new creature's name: "Mud-Touched {name}".
    pub called: String,
    /// Or a word of its name changed for another ("Dragon", "Mud Dragon"),
    /// when it has that word.
    pub rename: Vec<String>,
    /// A creature whose lore is about this template too.
    pub lore_of: String,
    pub picks: Vec<Pick>,
    pub spells: Option<SpellPicks>,
    pub change: Change,
    /// The book it is from, by its pack's name.
    #[serde(skip)]
    pub book: String,
}

/// The creatures a template may go on. An empty list takes any.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Fits {
    pub kinds: Vec<String>,
    pub not_kinds: Vec<String>,
    pub sizes: Vec<String>,
    /// Names, where `*` stands for anything: "adult * dragon".
    pub names: Vec<String>,
    pub not_names: Vec<String>,
    /// Templates it can't have already.
    pub not_with: Vec<String>,
}

/// Something the DM picks (a color), and the words each option gives.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Pick {
    pub label: String,
    pub options: Vec<PickOption>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct PickOption {
    pub name: String,
    /// `{damage}` in the template's texts becomes "fire".
    pub words: BTreeMap<String, String>,
}

/// Spells the DM picks for it: as many as its ability modifier, of at most
/// its challenge rating divided by `cr_per_level`.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct SpellPicks {
    pub ability: String,
    pub cr_per_level: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Change {
    pub kind: String,
    pub alignment: String,
    /// What its text calls it now ("the husk makes two attacks").
    pub noun: String,
    /// A new armor class: a number, or a pick's word.
    pub ac: String,
    pub ac_note: String,
    /// Feet off every speed, down to `speed_least`.
    pub speed_less: u32,
    pub speed_least: u32,
    /// Speeds it gains, by kind: feet, or "walk" for its walking speed; the
    /// faster one stays. "0" takes the speed away.
    pub speeds: BTreeMap<String, String>,
    pub abilities: BTreeMap<String, i32>,
    pub damage_vulnerabilities: Vec<String>,
    pub damage_resistances: Vec<String>,
    pub damage_immunities: Vec<String>,
    pub condition_immunities: Vec<String>,
    /// Senses it gains; the longer range counts when it has the sense.
    pub senses: Vec<String>,
    /// It loses the senses it had first.
    pub senses_only: bool,
    pub languages: Vec<String>,
    pub no_languages: bool,
    pub no_saves: bool,
    pub no_skills: bool,
    /// Skills it adds twice its proficiency bonus to.
    pub expertise: Vec<String>,
    /// Traits it loses, by name (`*` for all).
    pub lose_traits: Vec<String>,
    /// Actions, bonus actions and reactions it no longer has.
    pub lose_actions: Vec<String>,
    /// It keeps only Multiattack and melee attacks of bludgeoning, piercing
    /// or slashing damage; one with none gets its fists.
    pub plain_attacks: bool,
    pub retype: Vec<Retype>,
    pub borrow: Vec<Borrow>,
    pub traits: Vec<Feature>,
    pub actions: Vec<Feature>,
    pub bonus_actions: Vec<Feature>,
    pub reactions: Vec<Feature>,
}

/// Damage of some actions that becomes another type.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Retype {
    /// The actions, by name: "bite", "*breath*".
    pub on: Vec<String>,
    pub from: Vec<String>,
    pub to: String,
    /// A new name for what changed.
    pub rename: String,
    /// Words changed in its text: pairs of old and new.
    pub words: Vec<[String; 2]>,
    /// Added after its text.
    pub add: String,
}

/// An action taken from another creature of the library.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Borrow {
    /// For creatures of these sizes (empty: any).
    pub sizes: Vec<String>,
    /// The other creature's id.
    pub from: String,
    /// The action's name, where `*` stands for anything.
    pub action: String,
    /// The lowest challenge rating that keeps its rating with this.
    pub least_cr: String,
}

/// What the DM picked: the option of each [`Pick`], spells, and a challenge
/// rating ("" keeps the creature's own).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Picked {
    pub options: Vec<usize>,
    pub spells: Vec<String>,
    pub cr: String,
    /// A new rating leaves its attacks, saves and DCs as they are.
    pub keep_numbers: bool,
}

/// Traits and actions a book gives creatures of another pack (a summoning
/// some of them may have), without a copy of the creature.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Addition {
    pub creatures: Vec<String>,
    pub traits: Vec<Feature>,
    pub actions: Vec<Feature>,
    /// A lair for them (see [`crate::creature_lairs`]).
    pub lair: Option<crate::creature_lairs::Lair>,
    /// The book it is from, by its pack's name.
    #[serde(skip)]
    pub book: String,
}

/// What a file has: its `[[template]]`s and its `[[addition]]`s.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct File {
    pub template: Vec<Template>,
    pub addition: Vec<Addition>,
}

pub fn parse(text: &str) -> anyhow::Result<File> {
    let file = toml::from_str::<File>(text)?;
    let all = &file.template;
    for t in all {
        anyhow::ensure!(!t.id.is_empty() && !t.name.is_empty(), "a template needs an id and a name");
        anyhow::ensure!(t.rename.is_empty() || t.rename.len() == 2, "{}: rename is two words, the old and the new", t.id);
        anyhow::ensure!(t.picks.iter().all(|p| !p.options.is_empty()), "{}: a pick without options", t.id);
        anyhow::ensure!(t.change.abilities.keys().all(|k| ABILITY_KEYS.contains(&k.as_str())), "{}: an ability is one of {}", t.id, ABILITY_KEYS.join(", "));
    }
    Ok(file)
}

/// Whether `text` fits `pattern`, where `*` stands for anything.
fn like(pattern: &str, text: &str) -> bool {
    let (p, t) = (pattern.to_lowercase(), text.to_lowercase());
    let parts: Vec<&str> = p.split('*').collect();
    if parts.len() == 1 {
        return p == t;
    }
    let (first, last) = (parts[0], parts[parts.len() - 1]);
    if t.len() < first.len() + last.len() || !t.starts_with(first) || !t.ends_with(last) {
        return false;
    }
    let mut rest = &t[first.len()..t.len() - last.len()];
    parts[1..parts.len() - 1].iter().all(|m| match rest.find(m) {
        Some(i) => {
            rest = &rest[i + m.len()..];
            true
        }
        None => false,
    })
}

/// "Legendary Resistance (3/Day)": without what is in brackets.
fn plain(name: &str) -> &str {
    name.split('(').next().unwrap_or("").trim()
}

fn any(patterns: &[String], text: &str) -> bool {
    patterns.iter().any(|p| like(p, text))
}

/// Whether a size ("Large", or "Medium or Small") is one of these; no sizes
/// take any.
fn of_size(sizes: &[String], size: &str) -> bool {
    sizes.is_empty() || size.split_whitespace().any(|w| sizes.iter().any(|s| s.eq_ignore_ascii_case(w)))
}

/// Why a template can't go on a creature; None when it fits.
pub fn misfit(t: &Template, c: &Creature) -> Option<String> {
    let f = &t.fits;
    let kind = c.kind.to_lowercase();
    let kind = kind.split(|x: char| !x.is_alphabetic()).next().unwrap_or("").to_string();
    let has = |l: &[String], v: &str| l.iter().any(|x| x.eq_ignore_ascii_case(v));
    if c.templates.contains(&t.id) {
        return Some(format!("It is already a {}", t.name));
    }
    if let Some(x) = c.templates.iter().find(|x| has(&f.not_with, x)) {
        return Some(format!("Not with the {} template", x.replace('_', " ")));
    }
    if !f.kinds.is_empty() && !has(&f.kinds, &kind) {
        return Some(format!("Only a {}", f.kinds.join(", ")));
    }
    if has(&f.not_kinds, &kind) {
        return Some(format!("Not a {kind}"));
    }
    if !of_size(&f.sizes, &c.size) {
        return Some(format!("Only {} creatures", f.sizes.join(", ")));
    }
    if (!f.names.is_empty() && !any(&f.names, &c.name)) || any(&f.not_names, &c.name) {
        return Some(format!("Only {}", f.names.join(", ").replace('*', "…")));
    }
    None
}

/// The borrowed action's rating the creature is under: its own rating may
/// not hold then.
pub fn under_rating(t: &Template, c: &Creature) -> Option<String> {
    t.change.borrow.iter().find(|b| of_size(&b.sizes, &c.size)).filter(|b| !b.least_cr.is_empty() && parse_cr(&c.cr) < parse_cr(&b.least_cr)).map(|b| b.least_cr.clone())
}

/// How many spells it picks, and their highest level.
pub fn spell_room(t: &Template, c: &Creature) -> Option<(usize, u32)> {
    let s = t.spells.as_ref()?;
    Some((c.abilities.modifier(&s.ability).max(0) as usize, (parse_cr(&c.cr) / s.cr_per_level.max(1) as f64) as u32))
}

/// What a creature's text calls it: "The veteran makes two attacks".
fn noun_of(c: &Creature) -> String {
    const VERBS: [&str; 12] = ["makes", "can", "has", "is", "uses", "exhales", "targets", "takes", "beats", "attacks", "regains", "magically"];
    for f in c.actions.iter().chain(&c.traits) {
        let Some(rest) = f.description.strip_prefix("The ") else { continue };
        let words: Vec<&str> = rest.split_whitespace().take(5).collect();
        if let Some(i) = words.iter().position(|w| VERBS.contains(w)).filter(|i| *i > 0) {
            return words[..i].join(" ");
        }
    }
    c.name.split_whitespace().last().unwrap_or("creature").to_lowercase()
}

/// `text` with the whole word `old` (as it is, or with a capital) changed.
fn swap_word(text: &str, old: &str, new: &str) -> String {
    fn cap(s: &str) -> String {
        let mut c = s.chars();
        c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
    }
    let once = |text: &str, old: &str, new: &str| {
        let mut out = String::new();
        let mut rest = text;
        while let Some(i) = rest.find(old).filter(|_| !old.is_empty()) {
            let end = i + old.len();
            let whole = !rest[..i].chars().next_back().is_some_and(char::is_alphanumeric) && !rest[end..].chars().next().is_some_and(char::is_alphanumeric);
            out.push_str(&rest[..i]);
            out.push_str(if whole { new } else { old });
            rest = &rest[end..];
        }
        out + rest
    };
    let t = once(text, old, new);
    if cap(old) == old { t } else { once(&t, &cap(old), &cap(new)) }
}

/// A copy of a creature where what books added to it is its own, so it is
/// saved with it.
pub fn own(c: &Creature) -> Creature {
    let mut c = c.clone();
    each_feature(&mut c).for_each(|f| f.added_by.clear());
    if let Some(l) = &mut c.lair {
        l.added_by.clear();
        l.actions.iter_mut().for_each(|f| f.added_by.clear());
    }
    c
}

fn each_feature(c: &mut Creature) -> impl Iterator<Item = &mut Feature> {
    c.traits.iter_mut().chain(c.actions.iter_mut()).chain(c.bonus_actions.iter_mut()).chain(c.reactions.iter_mut()).chain(c.legendary_actions.iter_mut())
}

/// The template on a creature. What was not picked takes the first option.
pub fn apply(t: &Template, base: &Creature, lib: &Library, picked: &Picked) -> Creature {
    let mut c = own(base);
    let ch = &t.change;
    if !picked.cr.is_empty() && picked.cr != c.cr {
        let was = c.proficiency_bonus();
        crate::creature_numbers::set_cr(&mut c, &picked.cr);
        if !picked.keep_numbers {
            new_proficiency(&mut c, was, lib);
        }
    }
    for (k, v) in &ch.abilities {
        if let Some(a) = c.abilities.get_mut(k) {
            *a = *v;
        }
    }
    let old_noun = noun_of(base);
    let noun = if ch.noun.is_empty() { old_noun.clone() } else { ch.noun.clone() };

    // the words its texts may hold
    let pb = c.proficiency_bonus();
    let mut words: BTreeMap<String, String> = BTreeMap::new();
    words.insert("noun".into(), noun.clone());
    words.insert("name".into(), base.name.clone());
    for k in ABILITY_KEYS {
        let m = c.abilities.modifier(k);
        words.insert(format!("mod_{k}"), m.to_string());
        words.insert(format!("dc_{k}"), (8 + pb + m).to_string());
        words.insert(format!("hit_{k}"), crate::expr::fmt_bonus((pb + m) as i64));
    }
    let names: Vec<String> = picked.spells.iter().map(|s| lib.spells.get(s).map(|s| s.name.to_lowercase()).unwrap_or_else(|| s.replace('_', " "))).collect();
    words.insert("spells".into(), names.join(", "));
    for (i, p) in t.picks.iter().enumerate() {
        if let Some(o) = p.options.get(picked.options.get(i).copied().unwrap_or(0)).or(p.options.first()) {
            words.extend(o.words.clone());
        }
    }
    let say = |s: &str| words.iter().fold(s.to_string(), |s, (k, v)| s.replace(&format!("{{{k}}}"), v));
    let feature = |f: &Feature| {
        let mut f = f.clone();
        f.name = say(&f.name);
        f.description = say(&f.description);
        if let Some(a) = &mut f.attack {
            for x in [&mut a.damage, &mut a.damage_type, &mut a.extra, &mut a.reach] {
                *x = say(x);
            }
        }
        f
    };

    // its name
    let swapped = match t.rename.as_slice() {
        [old, new] => swap_word(&base.name, old, &say(new)),
        _ => base.name.clone(),
    };
    c.name = if swapped != base.name { swapped } else if t.called.is_empty() { format!("{} ({})", base.name, t.name) } else { say(&t.called) };
    c.id = crate::model::Character::slug(&c.name);

    if !ch.kind.is_empty() {
        c.kind = say(&ch.kind);
    }
    if !ch.alignment.is_empty() {
        c.alignment = say(&ch.alignment);
    }
    if let Ok(ac) = say(&ch.ac).trim().parse() {
        c.ac = ac;
        c.ac_note = say(&ch.ac_note);
    }
    if ch.speed_less > 0 {
        for v in c.speed.values_mut().filter(|v| **v > 0) {
            *v = v.saturating_sub(ch.speed_less).max(ch.speed_least);
        }
    }
    let walk = c.speed.get("walk").copied().unwrap_or(0);
    for (kind, v) in &ch.speeds {
        let v = say(v);
        let feet = if v.trim() == "walk" { walk } else { v.trim().parse().unwrap_or(0) };
        if feet == 0 {
            c.speed.remove(kind);
        } else {
            let e = c.speed.entry(kind.clone()).or_insert(0);
            *e = (*e).max(feet);
        }
    }

    // resistances and the rest: one it is already immune to adds nothing
    let add = |list: &mut Vec<String>, more: &[String]| {
        for x in more.iter().map(|x| say(x)) {
            // "fire (red), or cold (white)": the one picked takes its place
            list.retain(|y| !(y.contains('(') && y.contains(',') && y.to_lowercase().contains(&x.to_lowercase())));
            if !list.iter().any(|y| y.eq_ignore_ascii_case(&x)) {
                list.push(x);
            }
        }
    };
    add(&mut c.damage_immunities, &ch.damage_immunities);
    add(&mut c.damage_resistances, &ch.damage_resistances);
    add(&mut c.damage_vulnerabilities, &ch.damage_vulnerabilities);
    add(&mut c.condition_immunities, &ch.condition_immunities);
    let immune = c.damage_immunities.clone();
    c.damage_resistances.retain(|r| !immune.iter().any(|i| i.eq_ignore_ascii_case(r)));
    c.damage_vulnerabilities.retain(|r| !immune.iter().any(|i| i.eq_ignore_ascii_case(r)));
    c.condition_immunities.sort();
    if ch.no_languages {
        c.languages.clear();
    }
    add(&mut c.languages, &ch.languages);

    // skills and senses; passive Perception follows its Wisdom and skill
    let passive = |c: &Creature| 10 + c.skills.get("perception").copied().unwrap_or_else(|| c.abilities.modifier("wis"));
    let was = passive(base);
    if ch.no_saves {
        c.saves.clear();
    }
    if ch.no_skills {
        c.skills.clear();
    }
    for s in &ch.expertise {
        let ability = skill_ability(lib, s).unwrap_or_default();
        let bonus = c.abilities.modifier(&ability) + 2 * pb;
        let e = c.skills.entry(s.clone()).or_insert(bonus);
        *e = (*e).max(bonus);
    }
    let is_passive = |s: &str| s.to_lowercase().starts_with("passive");
    if ch.senses_only {
        c.senses.retain(|s| is_passive(s));
    }
    let range = |s: &str| s.split_whitespace().find_map(|w| w.parse::<u32>().ok()).unwrap_or(0);
    let kind = |s: &str| s.split_whitespace().next().unwrap_or("").to_lowercase();
    for s in ch.senses.iter().map(|s| say(s)) {
        match c.senses.iter().position(|x| kind(x) == kind(&s)) {
            Some(i) if range(&c.senses[i]) >= range(&s) => {}
            Some(i) => c.senses[i] = s,
            None => {
                let at = c.senses.iter().position(|x| is_passive(x)).unwrap_or(c.senses.len());
                c.senses.insert(at, s);
            }
        }
    }
    let now = passive(&c);
    if now != was {
        if let Some(s) = c.senses.iter_mut().find(|s| is_passive(s)) {
            *s = s.split_whitespace().map(|w| w.parse::<i32>().map(|n| (n + now - was).to_string()).unwrap_or_else(|_| w.to_string())).collect::<Vec<_>>().join(" ");
        }
    }

    // what it can do
    c.traits.retain(|f| !any(&ch.lose_traits, &f.name) && !any(&ch.lose_traits, plain(&f.name)));
    for list in [&mut c.actions, &mut c.bonus_actions, &mut c.reactions] {
        list.retain(|f| !any(&ch.lose_actions, plain(&f.name)));
    }
    if any(&ch.lose_traits, "") {
        c.spells.clear();
    }
    if ch.plain_attacks {
        only_plain_attacks(&mut c, &noun, pb);
    }
    for r in &ch.retype {
        if r.to.is_empty() && r.from.is_empty() {
            // only other words, wherever they are
            for f in each_feature(&mut c).filter(|f| any(&r.on, plain(&f.name))) {
                for [a, b] in &r.words {
                    f.description = f.description.replace(a.as_str(), &say(b));
                }
            }
            continue;
        }
        for f in c.actions.iter_mut().filter(|f| any(&r.on, plain(&f.name))) {
            retype(f, r, &say);
        }
    }
    if noun != old_noun {
        for f in each_feature(&mut c) {
            f.description = swap_word(&f.description, &old_noun, &noun);
        }
        c.legendary_text = swap_word(&c.legendary_text, &old_noun, &noun);
    }
    for b in ch.borrow.iter().filter(|b| of_size(&b.sizes, &base.size)) {
        let Some(from) = lib.creatures.get(&say(&b.from)) else { continue };
        let theirs = noun_of(from);
        for f in from.actions.iter().filter(|f| like(&b.action, plain(&f.name))) {
            let mut f = f.clone();
            f.description = swap_word(&f.description, &theirs, &noun);
            c.actions.push(f);
        }
    }
    c.traits.extend(ch.traits.iter().map(feature));
    c.actions.extend(ch.actions.iter().map(feature));
    c.bonus_actions.extend(ch.bonus_actions.iter().map(feature));
    c.reactions.extend(ch.reactions.iter().map(feature));
    for s in &picked.spells {
        if !c.spells.contains(s) {
            c.spells.push(s.clone());
        }
    }

    // where it came from, for its lore and for what else may go on it
    c.templates.push(t.id.clone());
    for id in [&base.id, &t.lore_of] {
        if !id.is_empty() && !c.made_from.contains(id) {
            c.made_from.push(id.clone());
        }
    }
    c.lore.clear();
    c.hidden = true;
    let page = if t.page > 0 { format!(", page {}", t.page) } else { String::new() };
    let book = if t.book.is_empty() { String::new() } else { format!(" ({}{page})", t.book) };
    c.description = format!("{} with the {} template{book}.", base.name, t.name);
    c
}

fn skill_ability(lib: &Library, skill: &str) -> Option<String> {
    lib.rules.skills.iter().find(|k| k.key == skill).map(|k| k.ability.clone())
}

/// A new challenge rating's proficiency bonus, in all that has it: attacks,
/// saves, skills, and the save DCs that come from its abilities.
fn new_proficiency(c: &mut Creature, was: i32, lib: &Library) {
    let now = c.proficiency_bonus();
    if now == was {
        return;
    }
    c.saves.values_mut().for_each(|v| *v += now - was);
    let mods: Vec<i32> = ABILITY_KEYS.iter().map(|k| c.abilities.modifier(k)).collect();
    let by_mod = |v: i32| mods.iter().any(|m| m + was == v);
    let abilities = c.abilities;
    for (k, v) in c.skills.iter_mut() {
        // expertise: twice the bonus on top of its ability
        let m = skill_ability(lib, k).map(|a| abilities.modifier(&a)).unwrap_or(0);
        *v += if *v >= m + 2 * was { 2 * (now - was) } else { now - was };
    }
    let (hits, dcs) = (|v: i32| by_mod(v), |v: i32| by_mod(v - 8));
    for f in each_feature(c) {
        if let Some(a) = f.attack.as_mut() {
            a.to_hit += now - was;
        }
        let is_attack = f.attack.is_some();
        let words: Vec<&str> = f.description.split(' ').collect();
        let mut out: Vec<String> = Vec::with_capacity(words.len());
        for (i, w) in words.iter().enumerate() {
            let digits: String = w.trim_start_matches('+').chars().take_while(char::is_ascii_digit).collect();
            let tail = w.trim_start_matches('+').trim_start_matches(|x: char| x.is_ascii_digit()).to_string();
            let n = digits.parse::<i32>().ok();
            let next = words.get(i + 1).copied().unwrap_or("");
            let after = words.get(i + 2).copied().unwrap_or("");
            let dc = i > 0 && words[i - 1].ends_with("DC") && !words.get(i.wrapping_sub(2)).is_some_and(|p| p.ends_with("escape")) && (after.starts_with("saving") || (i > 1 && words[i - 2].ends_with("save")));
            out.push(match n {
                Some(n) if w.starts_with('+') && next == "to" && after.starts_with("hit") && (is_attack || hits(n)) => format!("+{}{tail}", n + now - was),
                Some(n) if dc && dcs(n) => format!("{}{tail}", n + now - was),
                _ => w.to_string(),
            });
        }
        f.description = out.join(" ");
    }
}

fn is_weapon_type(k: &str) -> bool {
    ["bludgeoning", "piercing", "slashing"].iter().any(|w| k.trim().eq_ignore_ascii_case(w))
}

fn only_plain_attacks(c: &mut Creature, noun: &str, pb: i32) {
    c.actions.retain(|f| plain(&f.name) == "Multiattack" || f.attack.as_ref().is_some_and(|a| Reach::parse(&a.reach).melee > 0 && is_weapon_type(&a.damage_type)));
    c.bonus_actions.clear();
    c.reactions.clear();
    c.legendary_actions.clear();
    c.legendary_text.clear();
    for f in c.actions.iter_mut() {
        let Some(a) = f.attack.as_mut() else { continue };
        for (dice, kind) in a.extra_dice() {
            if !is_weapon_type(&kind) {
                // " plus 7 (2d6) fire damage" goes from its text too
                if let Some(end) = f.description.find(&format!("({dice}) {kind} damage")) {
                    if let Some(start) = f.description[..end].rfind(" plus ") {
                        f.description.replace_range(start..end + format!("({dice}) {kind} damage").len(), "");
                    }
                }
                a.extra = a.extra.replace(&format!("plus {dice} {kind}"), "").trim().to_string();
            }
        }
    }
    if !c.actions.iter().any(|f| f.attack.is_some()) {
        c.actions.clear();
        let m = c.abilities.modifier("str");
        let n = if c.size.eq_ignore_ascii_case("large") { 2 } else { 1 };
        let plus = |v: i32| match v {
            0 => String::new(),
            v if v > 0 => format!(" + {v}"),
            v => format!(" - {}", -v),
        };
        let dice = format!("{n}d4{}", plus(m));
        let hit = crate::expr::fmt_bonus((pb + m) as i64);
        c.actions.push(Feature {
            name: "Unarmed Strike".into(),
            level: 1,
            description: format!("Melee Weapon Attack: {hit} to hit, reach 5 ft., one target. Hit: {} ({dice}) bludgeoning damage. The {noun} uses its fists or limbs.", (n * 5 / 2 + m).max(0)),
            attack: Some(Attack { to_hit: pb + m, reach: "reach 5 ft., one target".into(), damage: dice, damage_type: "bludgeoning".into(), ..Default::default() }),
            ..Default::default()
        });
    }
}

fn retype(f: &mut Feature, r: &Retype, say: &dyn Fn(&str) -> String) {
    let to = say(&r.to);
    let from: Vec<&str> = DAMAGE_TYPES.into_iter().filter(|d| r.from.is_empty() || r.from.iter().any(|x| x == d)).filter(|d| *d != to).collect();
    if let Some(a) = f.attack.as_mut() {
        for k in &from {
            a.extra = swap_word(&a.extra, k, &to);
            if a.damage_type.eq_ignore_ascii_case(k) {
                a.damage_type = to.clone();
            }
        }
    }
    let many = f.description.lines().count() > 1;
    let mut changed = false;
    let lines: Vec<String> = f
        .description
        .lines()
        .map(|line| {
            let mut l = from.iter().fold(line.to_string(), |l, k| l.replace(&format!(" {k} damage"), &format!(" {to} damage")));
            if l == line {
                return l;
            }
            changed = true;
            for [a, b] in &r.words {
                l = l.replace(a.as_str(), &say(b));
            }
            // "Fire Breath. The dragon exhales…" among several
            if let (true, false, Some((head, rest))) = (many, r.rename.is_empty(), l.split_once(". ")) {
                if any(&r.on, head) {
                    l = format!("{}. {rest}", say(&r.rename));
                }
            }
            if !r.add.is_empty() {
                l.push(' ');
                l.push_str(&say(&r.add));
            }
            l
        })
        .collect();
    f.description = lines.join("\n");
    if changed && !many && !r.rename.is_empty() {
        let rest = f.name.find('(').map(|i| f.name[i..].to_string()).unwrap_or_default();
        f.name = format!("{} {rest}", say(&r.rename)).trim().to_string();
    }
}

/// What is different, a line for each thing.
pub fn changes(a: &Creature, b: &Creature) -> Vec<String> {
    let mut out = Vec::new();
    let mut one = |what: &str, x: String, y: String| {
        if x != y {
            let or = |s: String| if s.is_empty() { "none".to_string() } else { s };
            out.push(format!("{what}: {} → {}", or(x), or(y)));
        }
    };
    one("Type", a.kind.clone(), b.kind.clone());
    one("Alignment", a.alignment.clone(), b.alignment.clone());
    one("Challenge", a.cr.clone(), b.cr.clone());
    one("Armor class", a.ac.to_string(), b.ac.to_string());
    let map = |m: &BTreeMap<String, i32>| m.iter().map(|(k, v)| format!("{} {}", k.replace('_', " "), crate::expr::fmt_bonus(*v as i64))).collect::<Vec<_>>().join(", ");
    let speed = |c: &Creature| c.speed.iter().map(|(k, v)| format!("{k} {v} ft.")).collect::<Vec<_>>().join(", ");
    one("Speed", speed(a), speed(b));
    for k in ABILITY_KEYS {
        let v = |c: &Creature| c.abilities.get(k).unwrap_or(10).to_string();
        one(&k.to_uppercase(), v(a), v(b));
    }
    one("Saving throws", map(&a.saves), map(&b.saves));
    one("Skills", map(&a.skills), map(&b.skills));
    let lists: [(&str, &[String], &[String]); 6] = [
        ("Vulnerabilities", &a.damage_vulnerabilities, &b.damage_vulnerabilities),
        ("Resistances", &a.damage_resistances, &b.damage_resistances),
        ("Immunities", &a.damage_immunities, &b.damage_immunities),
        ("Conditions it can't have", &a.condition_immunities, &b.condition_immunities),
        ("Senses", &a.senses, &b.senses),
        ("Languages", &a.languages, &b.languages),
    ];
    for (what, x, y) in lists {
        one(what, x.join(", "), y.join(", "));
    }
    for (what, x, y) in [("trait", &a.traits, &b.traits), ("action", &a.actions, &b.actions), ("bonus action", &a.bonus_actions, &b.bonus_actions), ("reaction", &a.reactions, &b.reactions), ("legendary action", &a.legendary_actions, &b.legendary_actions)] {
        for f in x.iter().filter(|f| !y.iter().any(|g| g.name == f.name)) {
            out.push(format!("Loses the {what} {}", f.name));
        }
        for f in y.iter().filter(|f| !x.iter().any(|g| g.name == f.name)) {
            out.push(format!("Gains the {what} {}", f.name));
        }
        for f in y {
            if let Some(g) = x.iter().find(|g| g.name == f.name) {
                let hit = |f: &Feature| f.attack.as_ref().map(|a| a.to_hit).unwrap_or(0);
                if hit(f) != hit(g) {
                    out.push(format!("{}: {} to hit", f.name, crate::expr::fmt_bonus(hit(f) as i64)));
                }
                let extra = |f: &Feature| f.attack.as_ref().map(|a| (a.damage_type.clone(), a.extra.clone()));
                if extra(f) != extra(g) {
                    let e = extra(f).map(|e| e.1).unwrap_or_default();
                    out.push(format!("{}: {}", f.name, if e.is_empty() { "no extra damage".into() } else { e }));
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lib() -> Library {
        let mut l = Library::default();
        let breather: Creature = toml::from_str("id = \"red_newt\"\nname = \"Red Newt\"\n[[actions]]\nname = \"Fire Breath (Recharge 6)\"\ndescription = \"The newt exhales fire in a cone, taking 7 (2d6) fire damage.\"\n").unwrap();
        l.creatures.insert("red_newt".into(), breather);
        l
    }

    fn beast() -> Creature {
        toml::from_str(
            r#"
            id = "old_red_drake"
            name = "Old Red Drake"
            size = "Large"
            kind = "beast (made up)"
            cr = "5"
            senses = ["darkvision 30 ft.", "passive Perception 14"]
            languages = ["Common"]
            legendary_text = "The drake can take 3 legendary actions."
            speed = { walk = 40, climb = 10 }
            abilities = { str = 18, dex = 14, con = 10, int = 10, wis = 12, cha = 16 }
            saves = { con = 3 }
            skills = { perception = 4 }
            [[traits]]
            name = "Gills (Both)"
            description = "The drake can breathe water."
            [[traits]]
            name = "Pack Tactics"
            [[actions]]
            name = "Multiattack"
            description = "The drake makes two attacks."
            [[actions]]
            name = "Bite"
            description = "Hit: 7 (1d6 + 4) piercing damage plus 7 (2d6) fire damage. The drakeling hides."
            attack = { to_hit = 7, reach = "reach 5 ft.", damage = "1d6 + 4", damage_type = "piercing", extra = "plus 2d6 fire" }
            [[actions]]
            name = "Spit"
            attack = { to_hit = 7, reach = "range 30 ft.", damage = "1d6", damage_type = "acid" }
            [[actions]]
            name = "Breath Weapons (Recharge 5-6)"
            description = "The drake uses one.\nFire Breath. It exhales fire, taking 7 (2d6) fire damage.\nSleep Breath. It exhales sleep gas."
            "#,
        )
        .unwrap()
    }

    const HUSK: &str = r#"
        [[template]]
        id = "husk"
        name = "Husk"
        called = "{name} Husk"
        rename = ["Drake", "Huskdrake"]
        lore_of = "first_husk"
        fits = { kinds = ["beast"], names = ["old * drake"], not_names = ["*stone*"], sizes = ["Large"] }
        [template.change]
        kind = "undead"
        noun = "huskdrake"
        damage_immunities = ["poison"]
        damage_vulnerabilities = ["radiant", "poison"]
        senses = ["blindsight 10 ft.", "darkvision 60 ft."]
        expertise = ["stealth"]
        lose_traits = ["Gills"]
        retype = [
            { on = ["bite"], to = "necrotic", from = ["fire", "cold"] },
            { on = ["*breath*"], to = "necrotic", from = ["fire"], rename = "Dust Breath", words = [["exhales ", "exhales dusty "]], add = "The {noun} laughs." },
        ]
        [[template.change.traits]]
        name = "Dry"
        description = "The {noun} is dry."
    "#;

    /// A creature whose text leaves its kind open, made one of them.
    #[test]
    fn a_kind_takes_the_place_of_the_list() {
        let (l, mut b) = (lib(), beast());
        b.damage_immunities = vec!["poison".into(), "cold (blue), fire (red)".into()];
        b.bonus_actions = vec![Feature { name: "Spark (1/Day)".into(), description: "It deals 3 damage of its kind: cold or fire.".into(), ..Default::default() }, Feature { name: "Hop".into(), ..Default::default() }];
        let t = &parse("[[template]]\nid = \"hue\"\nname = \"Hue\"\n[[template.picks]]\nlabel = \"Hue\"\noptions = [{ name = \"Red\", words = { damage = \"fire\" } }]\n[template.change]\ndamage_immunities = [\"{damage}\"]\nlose_actions = [\"hop\"]\nretype = [{ on = [\"spark\"], words = [[\"damage of its kind: cold or fire\", \"{damage} damage\"]] }]\n").unwrap().template[0];
        let c = apply(t, &b, &l, &Picked::default());
        assert_eq!(c.damage_immunities, ["poison", "fire"]);
        assert_eq!(c.bonus_actions.iter().map(|f| f.description.as_str()).collect::<Vec<_>>(), ["It deals 3 fire damage."]);
    }

    #[test]
    fn a_template_makes_another_creature() {
        let (l, b) = (lib(), beast());
        let t = &parse(HUSK).unwrap().template[0];
        assert_eq!(misfit(t, &b), None);
        let c = apply(t, &b, &l, &Picked::default());
        assert_eq!((c.name.as_str(), c.id.as_str(), c.kind.as_str()), ("Old Red Huskdrake", "old_red_huskdrake", "undead"));
        assert_eq!(c.senses, ["darkvision 60 ft.", "blindsight 10 ft.", "passive Perception 14"]);
        assert_eq!(c.traits.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["Pack Tactics", "Dry"]);
        assert_eq!(c.traits[1].description, "The huskdrake is dry.");
        assert_eq!(c.skills["stealth"], 8, "Dexterity and twice the bonus");
        let bite = &c.actions[1];
        assert_eq!(bite.attack.as_ref().unwrap().extra, "plus 2d6 necrotic");
        assert_eq!(bite.description, "Hit: 7 (1d6 + 4) piercing damage plus 7 (2d6) necrotic damage. The drakeling hides.");
        assert_eq!(c.actions[3].name, "Breath Weapons (Recharge 5-6)");
        assert_eq!(c.actions[3].description, "The huskdrake uses one.\nDust Breath. It exhales dusty fire, taking 7 (2d6) necrotic damage. The huskdrake laughs.\nSleep Breath. It exhales sleep gas.");
        assert_eq!(c.legendary_text, "The huskdrake can take 3 legendary actions.");
        assert_eq!((c.made_from.join(" "), c.cr.as_str(), c.hidden), ("old_red_drake first_husk".to_string(), "5", true));
        assert!(misfit(t, &c).is_some(), "not twice");
        assert_eq!(b, beast(), "the first one stays as it is");
        let said = changes(&b, &c);
        for w in ["Type: beast (made up) → undead", "Immunities: none → poison", "Vulnerabilities: none → radiant", "Loses the trait Gills (Both)", "Gains the trait Dry", "Bite: plus 2d6 necrotic"] {
            assert!(said.iter().any(|s| s == w), "{w}: {said:#?}");
        }
        // what doesn't fit
        let other = |f: &dyn Fn(&mut Creature)| {
            let mut c = beast();
            f(&mut c);
            misfit(t, &c).is_some()
        };
        assert!(other(&|c| c.kind = "ooze".into()) && other(&|c| c.size = "Huge".into()) && other(&|c| c.name = "Old Stone Drake".into()) && other(&|c| c.name = "Drake".into()));
    }

    #[test]
    fn picks_borrowed_actions_and_spells() {
        let (l, b) = (lib(), beast());
        let text = r#"
            [[template]]
            id = "newtish"
            name = "Newtish"
            called = "{color} Newtish {name}"
            spells = { ability = "cha", cr_per_level = 2 }
            [[template.picks]]
            label = "Color"
            options = [{ name = "Blue", words = { color = "Blue", damage = "cold", who = "blue_newt" } }, { name = "Red", words = { color = "Red", damage = "fire", who = "red_newt" } }]
            [template.change]
            ac = "19"
            damage_resistances = ["{damage}"]
            borrow = [{ sizes = ["Large"], from = "{who}", action = "*breath", least_cr = "6" }]
            [[template.change.traits]]
            name = "Innate Spells"
            description = "The {noun} (spell save DC {dc_cha}, {hit_cha} to hit) casts {spells}."
        "#;
        let t = &parse(text).unwrap().template[0];
        assert_eq!((spell_room(t, &b), under_rating(t, &b).as_deref()), (Some((3, 2)), Some("6")));
        let c = apply(t, &b, &l, &Picked { options: vec![1], spells: vec!["odd_spark".into()], cr: "9".into(), ..Default::default() });
        assert_eq!((c.name.as_str(), c.ac, c.cr.as_str(), c.damage_resistances.join("")), ("Red Newtish Old Red Drake", 19, "9", "fire".to_string()));
        assert!(c.xp > 0);
        // a rating of 9 has a proficiency bonus of 4
        assert_eq!(c.traits.last().unwrap().description, "The drake (spell save DC 15, +7 to hit) casts odd spark.");
        let breath = c.actions.last().unwrap();
        assert_eq!((breath.name.as_str(), breath.description.as_str()), ("Fire Breath (Recharge 6)", "The drake exhales fire in a cone, taking 7 (2d6) fire damage."));
    }

    #[test]
    fn a_new_rating_brings_its_proficiency_bonus() {
        let l = lib();
        let t = &parse("[[template]]\nid = \"moss\"\nname = \"Moss\"\n").unwrap().template[0];
        let mut b = beast();
        b.size = "Medium or Small".into();
        // Wisdom +1 and twice the bonus of 3; Dexterity +2 and once
        b.skills = [("perception".to_string(), 7), ("stealth".to_string(), 5)].into();
        b.actions[1].description = "Melee Weapon Attack: +7 to hit. A DC 15 Strength saving throw, or a DC 13 Wisdom saving throw (escape DC 15), or a poison's DC 17 Constitution saving throw.".into();
        let c = apply(t, &b, &l, &Picked { cr: "9".into(), ..Default::default() });
        assert_eq!((c.saves["con"], c.skills["perception"], c.skills["stealth"]), (4, 9, 6));
        assert!(c.senses.iter().any(|s| s == "passive Perception 16"));
        assert_eq!(c.actions[1].description, "Melee Weapon Attack: +8 to hit. A DC 16 Strength saving throw, or a DC 14 Wisdom saving throw (escape DC 15), or a poison's DC 17 Constitution saving throw.");
        assert_eq!(c.actions[1].attack.as_ref().unwrap().to_hit, 8);
        assert!(of_size(&["Small".into()], "Medium or Small") && !of_size(&["Huge".into()], "Medium or Small"));
        assert_eq!(apply(t, &beast(), &l, &Picked { cr: "9".into(), keep_numbers: true, ..Default::default() }).saves["con"], 3);
        assert_eq!(apply(t, &beast(), &l, &Picked { cr: "6".into(), ..Default::default() }).saves["con"], 3, "the same bonus");
    }

    #[test]
    fn one_that_keeps_only_plain_attacks() {
        let l = lib();
        let t = &parse("[[template]]\nid = \"moss\"\nname = \"Moss\"\n[template.change]\nplain_attacks = true\nlose_traits = [\"*\"]\nno_saves = true\nno_skills = true\nsenses_only = true\nno_languages = true\nspeed_less = 10\nspeed_least = 5\nabilities = { wis = 6 }\n").unwrap().template[0];
        let c = apply(t, &beast(), &l, &Picked::default());
        assert_eq!(c.name, "Old Red Drake (Moss)");
        assert_eq!(c.actions.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["Multiattack", "Bite"]);
        assert_eq!((c.actions[1].attack.as_ref().unwrap().extra.as_str(), c.actions[1].description.as_str()), ("", "Hit: 7 (1d6 + 4) piercing damage. The drakeling hides."));
        assert_eq!((c.senses.join(""), c.speed["walk"], c.speed["climb"]), ("passive Perception 8".to_string(), 30, 5));
        assert!(c.traits.is_empty() && c.saves.is_empty() && c.skills.is_empty() && c.languages.is_empty() && c.legendary_text.is_empty());
        // nothing left to hit with: its fists
        let mut b = beast();
        b.actions.remove(1);
        let c = apply(t, &b, &l, &Picked::default());
        assert_eq!(c.actions.len(), 1);
        assert_eq!(c.actions[0].attack.as_ref().map(|a| (a.to_hit, a.damage.as_str())), Some((7, "2d4 + 4")));
    }

    #[test]
    fn a_change_gives_and_takes_speeds() {
        let t = &parse("[[template]]\nid = \"finned\"\nname = \"Finned\"\n[template.change]\nspeeds = { swim = \"walk\", fly = \"30\", climb = \"0\", walk = \"5\" }\n").unwrap().template[0];
        let c = apply(t, &beast(), &lib(), &Picked::default());
        assert_eq!((c.speed.get("swim"), c.speed.get("fly"), c.speed.get("climb"), c.speed.get("walk")), (Some(&40), Some(&30), None, Some(&40)));
    }

    #[test]
    fn a_wrong_file_says_so() {
        for bad in ["[[template]]\nname = \"No id\"", "[[template]]\nid = \"x\"\nname = \"X\"\nrename = [\"one\"]", "[[template]]\nid = \"x\"\nname = \"X\"\nchange = { abilities = { luck = 3 } }"] {
            assert!(parse(bad).is_err(), "{bad}");
        }
        assert!(like("a*c*e", "abcde") && like("*", "") && !like("a*a", "a") && !like("gills", "gill"));
    }
}
