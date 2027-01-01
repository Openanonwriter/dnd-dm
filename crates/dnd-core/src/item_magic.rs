//! What a magic item does, read from its own words: powers used with an
//! action (a horn's blast), spells it casts without charges, weapons that
//! hit harder (always, against some creatures, or once switched on), and
//! the light it sheds. A homebrew item written the same way works the same
//! way; what can't be read stays as text for the DM.
//!
//! A power is cast like any spell, under the id `power:<item>:<number>`:
//! its area goes on the map, the targets make their saves, and the player
//! rolls its dice.

use crate::creature_actions::{number, read_as, save_in, tidy, Act};
use crate::creature_book::DAMAGE_TYPES;
use crate::library::Library;
use crate::model::{Character, Creature, InventoryItem, Item, ModOp, Modifier, Spell, SpellOn};
use crate::play::{ActionResult, AttackOpts, ItemPay, RollMode};
use crate::sheet::{AttackLine, ExtraDamage, ItemCast, Sheet};
use crate::spellfx::Aim;
use crate::World;
use serde::{Deserialize, Serialize};

/// The start of a power's spell id.
pub const PREFIX: &str = "power:";

pub(crate) const KINDS: [&str; 14] = ["aberration", "beast", "celestial", "construct", "dragon", "elemental", "fey", "fiend", "giant", "humanoid", "monstrosity", "ooze", "plant", "undead"];

/// Something an item does when its button is pressed.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Power {
    /// The spell it is cast as: one of the library's, or `power:...`.
    pub spell: Spell,
    pub dc: i32,
    /// Charges it takes, and the most it can (each more adds its dice again).
    pub cost: u32,
    pub most: u32,
    /// Dawns until it can be used again; 0: as often as they like.
    pub wait: u32,
    /// Using it uses the item up.
    pub gone: bool,
    /// Its attack roll is the wielder's own, with Dexterity.
    pub dex_attack: bool,
    /// Something for the wearer alone (turning invisible, wings).
    pub own: bool,
    /// The app only counts it: the DM tells what it does.
    pub told: bool,
    /// It readies the weapon for its next hit (a coated blade).
    pub readies: bool,
    /// It calls creatures (see [`crate::calling`]).
    pub calls: Option<crate::calling::Calling>,
    /// How often before `wait` counts (0 or 1: once).
    pub times: u32,
}

/// What a weapon adds to a hit.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Strike {
    pub name: String,
    pub dice: String,
    /// Empty: the weapon's own type.
    pub damage_type: String,
    /// Only against these creature types (empty: any), and never these.
    pub against: Vec<String>,
    pub not: Vec<String>,
    /// Other dice against some creatures ("2d8 if the target is a giant").
    pub better: String,
    pub better_against: Vec<String>,
    /// Only on a 20 on the d20.
    pub on_20: bool,
    /// Only while it is switched on; `once`: the next hit switches it off.
    pub lit: bool,
    pub once: bool,
    pub melee: bool,
    pub ranged: bool,
    /// The player picks it before the attack.
    pub chosen: bool,
    /// Charges it takes, and the most (each adds the dice again).
    pub cost: u32,
    pub most: u32,
    /// Dawns until it can be used again.
    pub wait: u32,
    /// Its save only comes when the target has this many hit points or fewer.
    pub under: i32,
    /// On the sheet: it can be used now.
    pub ready: bool,
    /// What the target saves against after the hit.
    #[serde(skip)]
    pub save: Option<Spell>,
    /// The save in a line, for the player.
    pub then: String,
}

/// An item that is switched on and off.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Switch {
    pub bonus_action: bool,
    /// Feet of bright light, and how far the dim light reaches in all.
    pub light: Option<(u32, u32)>,
}

// ------------------------------------------------------------------ reading

/// One part of a description: its title, if any, and its words.
struct Block {
    title: String,
    text: String,
    t: String,
}

fn blocks(item: &Item) -> Vec<Block> {
    let small = ["of", "the", "and", "or", "in", "to", "a"];
    item.description
        .lines()
        .map(|l| l.trim().trim_start_matches("* ").trim_start_matches("- ").trim())
        .filter(|l| !l.is_empty())
        .map(|l| {
            let head = l.split(". ").next().unwrap_or("");
            let words: Vec<&str> = head.split_whitespace().collect();
            let named = (1..=5).contains(&words.len()) && l.len() > head.len() + 2 && words.iter().all(|w| small.contains(w) || w.starts_with(char::is_uppercase));
            let (title, text) = if named { (head.to_string(), l[head.len() + 2..].to_string()) } else { (String::new(), l.to_string()) };
            let t = tidy(&text).replace("foot radius", "foot-radius").replace("* foot", "-foot").replace(" foot-", "-foot-").replace(" foot cone", "-foot cone").replace("- foot", "-foot");
            Block { title, text, t }
        })
        .collect()
}

fn is_dice(w: &str) -> bool {
    w.split_once('d').is_some_and(|(n, s)| !n.is_empty() && !s.is_empty() && n.chars().chain(s.chars()).all(|c| c.is_ascii_digit()))
}

/// "5d6 thunder damage" as a creature's text has it: "(5d6) thunder damage".
fn bracketed(t: &str) -> String {
    let w: Vec<&str> = t.split(' ').collect();
    let mut out: Vec<String> = Vec::new();
    for (i, x) in w.iter().enumerate() {
        let hurts = is_dice(x) && w.get(i + 1).is_some_and(|k| DAMAGE_TYPES.contains(k)) && w.get(i + 2).is_some_and(|d| d.starts_with("damage"));
        out.push(if hurts { format!("({x})") } else { x.to_string() });
    }
    out.join(" ")
}

const DEEDS: [&str; 7] = ["use an action", "use a bonus action", "as an action", "as a bonus action", "use your action", "speak its command word, it ", "command word expends"];

/// The wielder can do this (not some other creature).
fn deed(s: &str) -> bool {
    DEEDS.iter().any(|w| s.match_indices(w).any(|(i, _)| !["creature can ", "someone can ", "target can ", "wearer can ", "enclosed creature can "].iter().any(|x| s[..i].ends_with(x)) && !s[..i].contains("a creature can") && !s[..i].contains("until you ")))
}

const NUMBERS: [&str; 11] = ["one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "thirty"];

/// "can't be used again until the next dawn": how many dawns.
fn wait_in(t: &str) -> u32 {
    for s in t.split(". ") {
        if !["can't be used", "can't use", "can't summon", "shouldn't be used", "can't function", "can't be invoked", "can't be cast", "can't do so again"].iter().any(|w| s.contains(w)) {
            continue;
        }
        if s.contains("next dawn") || s.contains("next dusk") || s.contains("a long rest") || (s.contains("hours") && !s.contains("do so again")) {
            return 1;
        }
        if let Some(i) = s.find(" days") {
            let w = s[..i].rsplit(' ').next().unwrap_or("");
            if let Some(n) = number(w).or_else(|| NUMBERS.iter().position(|x| *x == w).map(|n| if n == 10 { 30 } else { n as u32 + 1 })) {
                return n;
            }
        }
    }
    0
}

/// "expend 1 charge", "expend 1 to 3 of its charges", "expends 5 charges".
fn cost_in(t: &str) -> Option<(u32, u32)> {
    let i = ["expend ", "expends ", "expending "].iter().filter_map(|w| t.find(w).map(|i| i + w.len())).find(|i| t[*i..].split('.').next().is_some_and(|r| r.contains("charge")))?;
    let rest = &t[i..];
    if let Some(r) = rest.strip_prefix("up to ") {
        return number(r).map(|n| (1, n));
    }
    let a = number(rest)?;
    let more = rest.trim_start_matches(|c: char| c.is_ascii_digit());
    Some((a, more.strip_prefix(" to ").and_then(number).unwrap_or(a)))
}

fn magic(item: &Item) -> bool {
    !item.rarity.trim().is_empty()
}

/// Someone to read the text as: only "the wielder must" would be its own.
fn reader() -> Creature {
    Creature { name: "Wielder".into(), ..Default::default() }
}

/// "takes 4d6 acid, cold, or fire damage (your choice)" with only the first
/// type left, as one is read.
fn one_of_many(t: &str) -> Option<String> {
    let end = t.find(" damage (your choice)")?;
    let w: Vec<&str> = t[..end].split(' ').collect();
    let at = w.iter().rposition(|x| is_dice(x))?;
    let first = w.get(at + 1)?.strip_suffix(',').filter(|k| DAMAGE_TYPES.contains(k))?;
    Some(format!("{} ({}) {first}{}", w[..at].join(" "), w[at], &t[end..]))
}

/// A save in the item's words, read as an action is.
fn read_save(item: &Item, name: &str, text: &str, t: &str) -> Option<Spell> {
    let t = bracketed(t).replace("a creature affected in this way is", "on a failed save, the creature is").replace(" or be destroyed", " or drops to 0 hit points").replace(" or die.", " or drops to 0 hit points.");
    let t = t.replace("takes half damage", "takes half as much damage");
    // "4d6 acid, cold, or fire damage (your choice)": the dice, and no one type
    let (t, chosen) = one_of_many(&t).map_or((t, false), |x| (x, true));
    // "a line that is 5 feet wide and 120 feet long"
    let t = match t.split_once("in a line that is ").and_then(|(a, r)| r.split_once(" feet wide and ").and_then(|(w, r)| r.split_once(" feet long").map(|(l, z)| (a, w, l, z)))) {
        Some((a, w, l, z)) => format!("{a}in a {l}-foot line that is {w} feet wide{z}"),
        None => t,
    };
    save_in(&t).filter(|s| s.1 > 0)?;
    let mut sp = read_as(name, "", text, &t, &reader(), false)?;
    if sp.save.is_empty() {
        return None;
    }
    if chosen {
        sp.damage_type.clear();
    }
    let mut a = sp.act.take().map(|a| *a).unwrap_or_default();
    a.magic |= magic(item);
    // it ends as the wielder's next turn starts, not with it
    if t.contains("until the start of your next turn") {
        (a.my_turn, a.their_turn) = (false, false);
        sp.duration = "1 round".into();
    }
    if sp.duration == "Instantaneous" && !sp.condition.is_empty() {
        let short = t.contains("until the end of your next turn");
        a.my_turn |= short;
        sp.duration = if short { "1 round" } else { "Special" }.into();
    }
    if let Some((_, r)) = t.split_once(" on any ability check or saving throw that uses ") {
        let used = r.split('.').next().unwrap_or("");
        for (k, name) in crate::feature_effects::ABILITIES.iter().filter(|x| used.contains(x.1)) {
            let _ = name;
            sp.modifiers.extend(["check", "save"].map(|w| Modifier { target: format!("{w}.{k}"), op: ModOp::Disadvantage, ..Default::default() }));
        }
    }
    sp.act = Some(Box::new(a));
    Some(sp)
}

fn dc_of(sp: &Spell) -> i32 {
    sp.act.as_ref().map(|a| a.dc).unwrap_or(0)
}

/// The sentence the item's use starts in, at or before `upto`.
fn start(sentences: &[&str], upto: usize) -> Option<usize> {
    (0..=upto.min(sentences.len().saturating_sub(1))).rev().find(|k| deed(sentences[*k]))
}

fn sentences(t: &str) -> Vec<&str> {
    t.split_inclusive(". ").collect()
}

/// Everything an item does at the press of a button, but for what its
/// charges cast ([`crate::item_use::charges_of`]) and what uses it up
/// ([`crate::item_use::on_use_of`]).
pub fn powers(lib: &Library, item: &Item) -> Vec<Power> {
    if item.on_use.is_some() || item.explosive.is_some() || crate::item_use::is_potion(item) || item.description.is_empty() {
        return Vec::new();
    }
    let charges = crate::item_use::charges_of(lib, item);
    let mut all = blocks(item);
    // a part headed with another item's name is that item's (a plain Crystal
    // Ball's text also tells of the Crystal Ball of Mind Reading)
    all.retain(|b| b.title.is_empty() || b.title.eq_ignore_ascii_case(&item.name) || !lib.items.values().any(|i| i.name.eq_ignore_ascii_case(&b.title)));
    let whole: String = all.iter().map(|b| b.t.as_str()).collect::<Vec<_>>().join(" ");
    let mut out: Vec<Power> = Vec::new();
    let mut before = false; // the block before had the deed, and nothing came of it
    let ready = strikes_in(item, &all).iter().any(|s| s.once);
    for (nth, b) in all.iter().enumerate() {
        if b.text.contains(" | ") {
            continue; // a table's row
        }
        let name = if b.title.is_empty() { item.name.clone() } else { b.title.clone() };
        let first = out.len();
        let (wait, cost) = (wait_in(&b.t), cost_in(&b.t).filter(|_| charges.is_some()));
        // ---- spells it casts
        let mut casts = false;
        let ss = sentences(&b.t);
        for s in &ss {
            let told = ["you can cast", "action to cast", "use it to cast", "you can also cast", "as if you had cast", "detonates as", "cast one of the following"].iter().any(|w| s.contains(w));
            // "invoke the rune to cast the web spell", "use the horn to cast"
            let told = told || (deed(s) && s.contains(" to cast ") && !s.contains("charge")) || (s.contains("can immediately use ") && s.contains(" to cast "));
            if !told || s.contains("as a component") || s.contains("as if you had cast the identify") {
                continue;
            }
            // "the web spell (save DC 13)", its name as the book writes it
            let at = b.t.find(s.trim()).unwrap_or(0);
            let named = crate::item_power::spells_named(lib, &b.t[at..at + s.trim().len()]);
            // (a name the library spells another way: its written charges cast it)
            casts |= !named.is_empty() || item.charges.as_ref().is_some_and(|c| !c.spells.is_empty());
            for (n, _) in named {
                // one with a price in charges is another's ("fireball (2 charges)")
                let priced = b.t.split_once(&n.to_lowercase()).is_some_and(|(_, r)| r.trim_start().strip_prefix('(').and_then(|r| r.split(')').next()).is_some_and(|x| x.contains("charge")));
                if priced {
                    continue;
                }
                let Some(sp) = lib.spells.values().find(|s| !s.hidden && s.name == n) else { continue };
                if charges.as_ref().is_some_and(|c| c.spells.iter().any(|x| x.spell == sp.id)) || out.iter().any(|p| p.spell.id == sp.id) {
                    continue;
                }
                let mut sp = sp.clone();
                sp.level = s.find("th-level").or_else(|| s.find("rd-level")).and_then(|i| s[..i].rsplit(|c: char| !c.is_ascii_digit()).next()?.parse().ok()).unwrap_or(sp.level).max(sp.level);
                cast_as_told(&mut sp, &b.t);
                let dc = b.t.split_once("save dc ").and_then(|(_, r)| number(r.trim_start_matches("of "))).unwrap_or(0) as i32;
                out.push(Power { spell: sp, dc, wait: if s.contains("at will") { 0 } else { wait }, ..Default::default() });
            }
        }
        // "you can use it to cast certain spells", named in a line of their own
        if b.t.contains("to cast certain spells") {
            let by = |n: &str| lib.spells.values().find(|s| !s.hidden && s.name.eq_ignore_ascii_case(n));
            // ("someone's magic missile" may be in the library without the name)
            let known = |n: &str| by(n).or_else(|| n.split_once("'s ").and_then(|(_, r)| by(r)));
            let list = all[nth + 1..].iter().find_map(|x| x.t.trim().trim_end_matches('.').split(',').map(|n| known(n.trim().trim_start_matches("and ").trim())).collect::<Option<Vec<_>>>());
            for sp in list.unwrap_or_default() {
                if charges.as_ref().is_some_and(|c| c.spells.iter().any(|x| x.spell == sp.id)) || out.iter().any(|p| p.spell.id == sp.id) {
                    continue;
                }
                casts = true;
                out.push(Power { spell: sp.clone(), wait: if b.t.contains("until the next dawn") { 1 } else { wait }, ..Default::default() });
            }
        }
        // what its charges cast has its own button
        casts |= cost.is_some() && charges.as_ref().is_some_and(|c| c.spells.iter().any(|x| lib.spells.get(&x.spell).is_some_and(|sp| b.t.contains(&sp.name.to_lowercase()))));
        // ---- a save, or an attack of its own
        let hits = b.t.contains("when you hit") || b.t.contains("on an attack roll made with") || b.t.contains("using this weapon hits");
        let at = ss.iter().position(|s| save_in(s).is_some() || s.contains("a saving throw as if"));
        let fresh = |mut sp: Spell, n: usize, bonus: bool| {
            sp.id = format!("{PREFIX}{}:{n}", item.id);
            sp.name = name.clone();
            sp.casting_time = if bonus { "1 bonus action" } else { "1 action" }.into();
            sp.level = 1;
            sp
        };
        if let (Some(k), false, false) = (at, hits, casts) {
            let from = start(&ss, k);
            let there = before && ss[0].starts_with("each creature in the area where");
            let hurled = item.weapon.is_some() || !item.base.is_empty();
            let hurled = hurled && b.t.contains("when you hurl ") && b.t.contains(" command word");
            // "you can use your reaction to expend 1 charge to force it to make a save"
            let answers = from.is_none() && ss[k].contains("you can use your reaction");
            if from.is_some() || there || hurled || answers {
                let body = ss[from.unwrap_or(if answers { k } else { 0 })..].concat();
                let bonus = from.is_some_and(|f| ss[f].contains("bonus action"));
                let sp = if ss[k].contains("a saving throw as if") {
                    out.last().filter(|p| !p.spell.save.is_empty()).map(|p| {
                        let like = read_save(item, &name, &b.text, &body.replace("a saving throw as if", "a dc 1 dexterity saving throw as if"));
                        let mut sp = p.spell.clone();
                        sp.area = like.as_ref().and_then(|l| l.area.clone());
                        sp.range = like.map(|l| l.range).unwrap_or(sp.range);
                        sp.description = b.text.clone();
                        sp
                    })
                } else if hurled {
                    // the bolt it turns into: a line as far as it flies
                    let long = b.t.split_once("within ").and_then(|(_, r)| number(r)).unwrap_or(0);
                    let to = b.t.find("make a ranged").unwrap_or(b.t.len());
                    read_save(item, &name, &b.text, &b.t[..to]).map(|sp| Spell { range: "Self".into(), area: Some(crate::model::Area { shape: "line".into(), size: long, width: Some(5) }), ..sp })
                } else {
                    read_save(item, &name, &b.text, &body)
                };
                if let Some(sp) = sp {
                    let dc = dc_of(&sp);
                    let mut spell = fresh(sp, out.len(), bonus);
                    if answers {
                        spell.casting_time = "1 reaction".into();
                    }
                    out.push(Power { spell, dc, wait, readies: hurled && ready, ..Default::default() });
                }
            }
        }
        // one save for each kind of damage, in a table of its own
        if let (Some((_, r)), Some(k)) = (b.t.split_once(" saving throw, the type of which is "), ss.iter().position(|s| deed(s))) {
            let dc = b.t.split_once(" must make a dc ").and_then(|(_, r)| number(r)).unwrap_or(0);
            let dice = r.split_once(" takes ").and_then(|(_, r)| r.split(' ').next()).filter(|d| is_dice(d));
            for (kind, row) in all.iter().filter_map(|x| x.t.split_once(": ")).filter(|(kind, _)| DAMAGE_TYPES.contains(kind)) {
                let (Some(dice), Some((area, save))) = (dice, row.rsplit_once(", ")) else { continue };
                let area = match area.split_once(" feet wide, ") {
                    Some((w, long)) => format!("{} line that is {w} feet wide", long.trim_end_matches(" line").trim_end_matches(" long").replace(" feet", "-foot")),
                    None => area.replace(" feet", "-foot"),
                };
                let words = format!("each creature in a {area} must make a dc {dc} {save} saving throw, taking {dice} {kind} damage on a failed save, or half as much damage on a successful one.");
                let Some(sp) = read_save(item, &name, &b.text, &words) else { continue };
                let dc = dc_of(&sp);
                let mut spell = fresh(sp, out.len(), ss[k].contains("bonus action"));
                spell.name = format!("{name}: {kind}");
                out.push(Power { spell, dc, wait: wait.max(wait_in(&whole)), ..Default::default() });
            }
        }
        let bonus_roll = b.t.split_once("attack roll with a +").and_then(|(_, r)| number(r));
        let dex = b.t.contains("ranged attack roll with an attack bonus equal to your dexterity modifier");
        if let (true, Some(hit)) = (bonus_roll.is_some() || dex, b.t.split_once("on a hit, ").map(|x| x.1)) {
            let hit = bracketed(hit);
            let (damage, damage_type) = crate::creature_actions::damage_in(&hit).into_iter().next().unwrap_or_default();
            let mut on = Vec::new();
            crate::creature_actions::conditions_in(hit.split(". ").next().unwrap_or(""), &mut on);
            let prior = all.iter().map(|x| x.t.as_str()).collect::<Vec<_>>().join(" ");
            let far = prior.split("within ").skip(1).find_map(number).unwrap_or(5);
            let push = hit.split_once("pushed ").and_then(|(_, r)| number(r)).unwrap_or(0);
            let act = Act { magic: magic(item), most: 1, push, to_hit: bonus_roll.map(|n| n as i32), ..Default::default() };
            let sp = Spell { damage, damage_type, attack: true, condition: on.join(", "), range: format!("{far} feet"), duration: if on.is_empty() { "Instantaneous".into() } else { "Special".into() }, stays: Some(false), description: b.text.clone(), act: Some(Box::new(act)), ..Default::default() };
            out.push(Power { spell: fresh(sp, out.len(), false), wait, dex_attack: dex, ..Default::default() });
        }
        // ---- something for its wearer
        let k = ss.iter().position(|s| deed(s));
        if let (Some(k), true, false) = (k, out.len() == first, casts) {
            let body = ss[k..].concat();
            let mut sp = Spell { range: "Self".into(), stays: Some(false), description: b.text.clone(), duration: "Special".into(), ..Default::default() };
            let modifier = |target: &str, op: ModOp, value: String| Modifier { target: target.into(), op, value, source: item.name.clone(), ..Default::default() };
            let mut time = crate::creature_actions::time_in(&body);
            if ["turn invisible", "you become invisible", "you to become invisible", "become invisible for"].iter().any(|w| body.contains(w)) {
                sp.condition = "invisible".into();
            }
            if let Some(n) = body.split_once("flying speed of ").and_then(|(_, r)| number(r)) {
                sp.modifiers.push(modifier("speed.fly", ModOp::Max, n.to_string()));
            } else if body.contains("flying speed equal to your walking speed") {
                sp.modifiers.push(modifier("speed.fly", ModOp::Max, "walk_speed".into()));
            }
            // "a flying speed of 60 feet and resistance to fire and cold damage"
            if let Some((_, r)) = body.split_once(" and resistance to ").filter(|_| !sp.modifiers.is_empty()) {
                let kinds = r.split(" damage").next().unwrap_or("");
                sp.modifiers.extend(DAMAGE_TYPES.iter().filter(|k| kinds.contains(*k)).map(|k| modifier(&format!("resistance.{k}"), ModOp::Grant, String::new())));
            }
            if body.contains("double your walking speed") {
                sp.modifiers.push(modifier("speed", ModOp::Mul, "2".into()));
                time = whole.split_once("a total of ").and_then(|(_, r)| crate::creature_actions::time_in(&format!("for {r}")));
            }
            let own = !sp.condition.is_empty() || !sp.modifiers.is_empty();
            // what the app can't do is still counted, when there is something to count
            let counted = wait > 0 || cost.is_some_and(|c| c.0 == c.1) || uses_up(&b.t);
            if own || (counted && !hits) || (ready && b.t.contains("using this weapon hits")) {
                sp.duration = time.unwrap_or(sp.duration);
                let readies = ready && b.t.contains("using this weapon hits");
                out.push(Power { spell: fresh(sp, out.len(), ss[k].contains("bonus action")), wait, own, told: !own && !readies, readies, ..Default::default() });
            }
        }
        for p in &mut out[first..] {
            if let (Some((a, z)), true) = (cost, p.spell.id.starts_with(PREFIX)) {
                // more charges, more dice; else one at a time
                (p.cost, p.most) = (a, if b.t.contains("for each charge you") { z } else { a });
            }
            p.gone = uses_up(&whole) || item.kind == "consumable";
        }
        before = out.len() == first && ss.iter().any(|s| deed(s));
    }
    // ---- creatures it calls: in place of what the app would only count
    let calls = crate::calling::of_item(item, lib);
    if !calls.is_empty() {
        let whole = whole.replace("this token disappears", "the token disappears");
        out.retain(|p| !p.told && crate::calling::of_spell(&p.spell, p.spell.level, &Default::default(), lib).is_none());
        for (n, c) in calls.into_iter().enumerate() {
            let sp = Spell { id: format!("{PREFIX}{}:c{n}", item.id), name: c.name, level: 1, casting_time: if c.bonus { "1 bonus action" } else { "1 action" }.into(), range: if c.calling.within > 0 { format!("{} feet", c.calling.within) } else { "Self".into() }, duration: "Instantaneous".into(), concentration: c.calling.concentration, stays: Some(false), description: item.description.clone(), ..Default::default() };
            let gone = uses_up(&whole) || whole.contains("the token disappears") || item.kind == "consumable";
            out.push(Power { spell: sp, wait: c.wait, times: c.times, gone, calls: Some(c.calling), ..Default::default() });
        }
        return out;
    }
    // the limit of one property by its name, that lasts while the others are
    // used: "once you use the belt's Ember Form property, that property can't …"
    let form = all.iter().filter(|b| wait_in(&b.t) > 0).find_map(|b| {
        let (_, r) = b.text.split_once("nce you use ")?;
        let name = r.split_once(" property, that property")?.0;
        Some((name.split_once("'s ").map_or(name, |x| x.1).to_string(), wait_in(&b.t)))
    });
    let form = form.and_then(|(name, wait)| all.iter().find(|b| deed(&b.t) && b.text.contains(&name)).map(|b| (name, wait, b)));
    if let Some((name, wait, b)) = &form {
        let bonus = sentences(&b.t).iter().any(|s| s.contains("bonus action"));
        let spell = Spell { id: format!("{PREFIX}{}:{}", item.id, out.len()), name: name.clone(), level: 1, casting_time: if bonus { "1 bonus action" } else { "1 action" }.into(), range: "Self".into(), stays: Some(false), duration: crate::creature_actions::time_in(&b.t).unwrap_or("Special".into()), description: b.text.clone(), ..Default::default() };
        out.insert(0, Power { spell, wait: *wait, told: true, ..Default::default() });
    }
    // a limit said once for all of them, or after the only one
    let shared = all.iter().find(|b| b.t.contains("one of these properties") || out.len() == 1).map_or(0, |_| wait_in(&whole));
    let one = out.len() == 1 && form.is_none();
    for p in out.iter_mut().filter(|p| p.wait == 0 && p.cost == 0 && !p.gone) {
        if (one || whole.contains("one of these properties")) && !whole.contains(" at will") {
            p.wait = shared;
        }
    }
    // two of the same name: say where they differ
    let names: Vec<String> = out.iter().map(|p| p.spell.name.clone()).collect();
    let mut same = 0;
    for p in out.iter_mut().filter(|p| p.spell.id.starts_with(PREFIX)) {
        if names.iter().filter(|n| **n == p.spell.name).count() > 1 {
            let how = match &p.spell.area {
                Some(a) => format!("{} ft {}", a.size, a.shape),
                None if !p.spell.save.is_empty() || p.spell.attack => "one creature".into(),
                None if p.cost > 0 => format!("{} charge{}", p.cost, if p.cost == 1 { "" } else { "s" }),
                None => {
                    same += 1;
                    if same == 1 {
                        continue;
                    }
                    same.to_string()
                }
            };
            p.spell.name = format!("{} ({how})", p.spell.name);
        }
    }
    out
}

/// How an item's words change the spell cast from it: "the spell has a
/// duration of 1 minute and doesn't require concentration", "its duration
/// increases to 1 hour".
pub(crate) fn cast_as_told(sp: &mut Spell, t: &str) {
    if t.contains("doesn't require concentration") {
        sp.concentration = false;
        if let Some((_, r)) = sp.duration.split_once("up to ").filter(|_| sp.duration.to_lowercase().starts_with("concentration")) {
            sp.duration = r.to_string();
        }
    }
    let time = ["spell has a duration of ", "its duration increases to "].iter().find_map(|w| t.split_once(w)).and_then(|(_, r)| crate::creature_actions::time_in(&format!("for {r}")));
    if let Some(time) = time {
        sp.duration = if sp.concentration { format!("Concentration, up to {time}") } else { time };
    }
}

/// Dawns until a power can be used again; 0: now. One used several times a
/// day counts each on its own.
fn waits(inv: &InventoryItem, p: &Power) -> u32 {
    if p.times <= 1 {
        return inv.used.get(&p.spell.id).copied().unwrap_or(0);
    }
    let mut spent: Vec<u32> = (1..=p.times).filter_map(|n| inv.used.get(&format!("{}#{n}", p.spell.id)).copied()).collect();
    spent.sort();
    if spent.len() < p.times as usize { 0 } else { spent[0] }
}

/// It is gone once used.
fn uses_up(t: &str) -> bool {
    let t = t.split_once("last charge").map_or(t, |(a, _)| a);
    // (not what happens to it later: "if the snake is reduced to 0 hit points ... the staff then shatters and is destroyed")
    t.split(". ").filter(|s| !s.contains("then shatters")).any(|s| ["and is destroyed", "magic is lost", "enough of it for one use", "vanishes after you"].iter().any(|w| s.contains(w)))
}

/// The creature types named in some words.
fn kinds_in(s: &str) -> Vec<String> {
    let words: Vec<&str> = s.split(|c: char| !c.is_alphabetic()).collect();
    KINDS.iter().filter(|k| words.iter().any(|w| w == *k || w.strip_suffix('s') == Some(k))).map(|k| k.to_string()).collect()
}

/// What an item's weapon adds to its hits.
pub fn strikes(item: &Item) -> Vec<Strike> {
    if item.weapon.is_none() && item.base.is_empty() {
        return Vec::new();
    }
    // its own numbers already say so
    if item.modifiers.iter().any(|m| m.target.starts_with("damage.") && m.value.contains('d')) || item.kind == "ammunition" {
        return Vec::new();
    }
    strikes_in(item, &blocks(item))
}

/// "on a hit, the whip deals an extra 1d6 fire damage".
fn more_on_a_hit(s: &str) -> bool {
    s.split_once("on a hit, the ").and_then(|(_, r)| r.split_once(" deals an ")).is_some_and(|(who, r)| who.split(' ').count() <= 3 && (r.starts_with("extra ") || r.starts_with("additional ")))
}

/// "the axe deals an extra 1d6 cold damage to creatures that aren't oozes",
/// "it deals an extra 1d6 fire damage to swamp trolls".
fn more_against(s: &str) -> bool {
    s.starts_with("it deals an extra ") && s.contains(" damage to ") || s.strip_prefix("the ").and_then(|r| r.split_once(" deals an extra ")).is_some_and(|(who, r)| who.split(' ').count() <= 2 && r.contains(" damage to "))
}

fn strikes_in(item: &Item, all: &[Block]) -> Vec<Strike> {
    let mut out: Vec<Strike> = Vec::new();
    let whole: String = all.iter().map(|b| b.t.as_str()).collect::<Vec<_>>().join(" ");
    for b in all.iter().filter(|b| !b.text.contains(" | ")) {
        let ss = sentences(&b.t);
        for (i, s) in ss.iter().enumerate() {
            let last = if i > 0 { ss[i - 1] } else { "" };
            let saves = save_in(s).filter(|_| !s.contains("saving throw as if"));
            let head = &s[..saves.map_or(s.len(), |x| s[..x.2].rfind(" dc ").unwrap_or(0))];
            let hit = ["when you hit", "when you attack", "when you roll a 20", "if the attack hits", "it deals an extra", "you can expend", "the first time you hit", "hit by this weapon takes an extra", "hit by the weapon takes an extra"].iter().any(|w| s.contains(w)) || more_on_a_hit(s) || more_against(s) || (i > 0 && ["when you hit", "you hit", "weapon hits a creature"].iter().any(|w| last.contains(w)));
            // "plus 4d6 lightning damage", on the throw that turned it into a bolt
            let bolt = s.contains("damage from the ") && s.contains(" plus ") && b.t.contains("command word");
            if (!hit && !bolt) || s.starts_with("such a creature instead") || s.starts_with("on a fail") || s.contains("ability check") {
                continue;
            }
            let mut x = Strike { name: if b.title.is_empty() { item.name.clone() } else { b.title.clone() }, wait: wait_in(&b.t), ..Default::default() };
            let words: Vec<&str> = head.split(|c: char| c.is_whitespace() || c == ',').filter(|w| !w.is_empty()).collect();
            if let Some(k) = words.windows(2).position(|w| ["extra", "additional"].contains(&w[0]) && is_dice(w[1])).or_else(|| words.windows(2).position(|w| bolt && w[0] == "plus" && is_dice(w[1]))) {
                x.dice = words[k + 1].to_string();
                x.damage_type = words.get(k + 2).filter(|w| DAMAGE_TYPES.contains(w)).map(|w| w.to_string()).unwrap_or_default();
                // "or, if the target is a giant, 2d8 damage", "or 4d6 ... if it's a construct"
                if let Some(n) = words[k + 2..].iter().find(|w| is_dice(w)) {
                    x.better = n.to_string();
                    x.better_against = head.split_once(" or").map(|(_, r)| kinds_in(r)).unwrap_or_default();
                }
            }
            // the save it brings: in this sentence, or the next one
            let save = |k: usize| read_save(item, &x.name, &b.text, &ss[k..].concat()).filter(|sp| !sp.save.is_empty());
            let chain = saves.is_some().then_some(i).or_else(|| (i + 1 < ss.len() && !ss[i + 1].starts_with("the first time") && save_in(ss[i + 1]).is_some()).then_some(i + 1));
            let sp = chain.and_then(save);
            if x.dice.is_empty() && (saves.is_none() || sp.is_none()) {
                continue;
            }
            // already read with the sentence before
            if x.dice.is_empty() && out.last().is_some_and(|o| o.save.is_some() && o.save.as_ref().map(dc_of) == sp.as_ref().map(dc_of) && (o.name == x.name)) {
                continue;
            }
            if let Some(k) = chain.filter(|_| sp.is_some()) {
                if let Some((_, r)) = ss[k].split_once("has ").filter(|(_, r)| r.contains("hit points or fewer")) {
                    x.under = number(r).unwrap_or(0) as i32;
                }
            }
            // "slain instantly": the DM's
            if s.contains("slain instantly") {
                continue;
            }
            x.then = sp.as_ref().map(|sp| crate::creature_actions::brief(sp).replace("the creature's next turn", "your next turn")).unwrap_or_default();
            x.save = sp;
            let target = ["hit a ", "hit an ", "against a ", "against an "].iter().filter_map(|w| head.find(w).map(|i| &head[i..])).map(|r| r.split(" with ").next().unwrap_or(r).split(',').next().unwrap_or(r)).next().unwrap_or("");
            x.against = kinds_in(target);
            // "an ooze hit by the weapon takes an extra 1d8", "to creatures that aren't oozes"
            if let (true, Some((who, _))) = (x.against.is_empty(), s.split_once(" hit by th")) {
                x.against = kinds_in(who);
            }
            let mut some = false;
            if let (true, Some((_, r))) = (more_against(s) && !s.contains("aren't"), s.split_once(" damage to ")) {
                x.against = kinds_in(r);
                // "to frost giants": whether this giant is one, the player says
                some = !x.against.is_empty() && r.trim().split(' ').next().is_some_and(|w| kinds_in(w).is_empty() && !["a", "an", "any", "all"].contains(&w));
            }
            x.not = s.split_once("isn't a").or_else(|| s.split_once("aren't ")).map(|(_, r)| kinds_in(r)).unwrap_or_default();
            x.on_20 = s.contains("roll a 20");
            x.lit = bolt || (s.starts_with("while the ") && s.contains("it deals an extra"));
            x.once = bolt;
            if last.contains("using this weapon hits a creature") || last.contains("using this weapon hits") {
                (x.lit, x.once) = (true, true);
            }
            x.melee = s.contains("melee attack") || last.contains("with a melee attack");
            x.ranged = s.contains("ranged attack");
            let paid = cost_in(s).or_else(|| cost_in(last).filter(|_| s.contains("for each charge")));
            if let Some((a, z)) = paid {
                (x.cost, x.most) = (a, z);
            }
            x.chosen = !x.lit && (some || paid.is_some() || s.contains("the first time you hit") || head.contains("you can ") || (last.contains("you can ") && last.contains("when you hit")) || s.contains("sworn enemy"));
            if x.wait == 0 && x.chosen && x.cost == 0 && whole.contains("one of these properties") {
                x.wait = wait_in(&whole);
            }
            if x.lit || x.cost > 0 || !x.chosen {
                x.wait = 0;
            }
            out.push(x);
        }
    }
    out
}

/// Whether, and how, an item is switched on: a blade that bursts into
/// flame, a torch, a gem that glows.
pub fn switch_of(item: &Item) -> Option<Switch> {
    let all = blocks(item);
    let burns = strikes(item).iter().any(|s| s.lit && !s.once);
    let mut found: Option<Switch> = burns.then(Switch::default);
    for b in all.iter().filter(|b| !b.text.contains(" | ") && !b.t.replace("doesn't expend", "").contains("expend")) {
        let Some(light) = light_in(&b.t) else { continue };
        if always(&b.t) || b.t.contains("in freezing") || save_in(&b.t).is_some() || b.t.contains("weapon you are holding") {
            continue;
        }
        let s = found.get_or_insert_with(Switch::default);
        s.light = s.light.or(Some(light));
    }
    let text = all.iter().map(|b| b.t.as_str()).collect::<Vec<_>>().join(" ");
    found.map(|s| Switch { bonus_action: text.contains("bonus action"), ..s })
}

/// "bright light in a 40-foot radius and dim light for an additional 40
/// feet": 40 and 80.
fn light_in(t: &str) -> Option<(u32, u32)> {
    let (_, r) = t.split_once("bright light in a ")?;
    let n = number(r)?;
    // (a bullseye lantern's cone: see `light_is_cone`)
    let shape = r.trim_start_matches(|c: char| c.is_ascii_digit());
    if !["-foot-radius", "-foot radius", "-foot cone", "-foot-cone"].iter().any(|s| shape.starts_with(s)) {
        return None;
    }
    let more = r.split_once("additional ").and_then(|(_, r)| number(r)).unwrap_or(0);
    Some((n, n + more))
}

fn always(t: &str) -> bool {
    t.contains("while you hold this weapon, it sheds")
}

/// The light a character's items shed now: bright, and to the end of the dim.
pub fn light_of(lib: &Library, ch: &Character) -> Option<(u32, u32)> {
    let mut best: Option<(u32, u32)> = None;
    for inv in ch.inventory.iter().filter(|i| !i.custom && i.qty > 0 && (i.lit || i.equipped)) {
        let Some(item) = lib.item_for(inv) else { continue };
        if !item.description.contains("bright light") {
            continue;
        }
        let on = is_lit(&item, inv).then(|| switch_of(&item)).flatten().and_then(|s| s.light);
        let held = (inv.equipped && (inv.attuned || !item.requires_attunement)).then(|| blocks(&item).iter().find(|b| always(&b.t)).and_then(|b| light_in(&b.t))).flatten();
        for l in on.into_iter().chain(held) {
            best = Some(best.map_or(l, |b| (b.0.max(l.0), b.1.max(l.1))));
        }
    }
    best
}

/// The light a character carries shines one way only: a lit bullseye
/// lantern, and nothing lit that shines all round.
pub fn light_is_cone(lib: &Library, ch: &Character) -> bool {
    let lit: Vec<bool> = ch.inventory.iter().filter(|i| !i.custom && i.qty > 0 && (i.lit || i.equipped)).filter_map(|inv| {
        let item = lib.item_for(inv)?;
        let on = is_lit(&item, inv).then(|| switch_of(&item)).flatten().and_then(|s| s.light).is_some();
        let held = (inv.equipped && (inv.attuned || !item.requires_attunement)) && blocks(&item).iter().any(|b| always(&b.t) && light_in(&b.t).is_some());
        (on || held).then(|| on && !held && item.description.to_lowercase().contains("-foot cone"))
    }).collect();
    !lit.is_empty() && lit.iter().all(|c| *c)
}

/// Switched on, and still in hand if it is a weapon (a sword sheathed goes out).
pub fn is_lit(item: &Item, inv: &InventoryItem) -> bool {
    inv.lit && (inv.equipped || (item.weapon.is_none() && item.base.is_empty()))
}

// ------------------------------------------------------------------ on the sheet

/// The buttons of an item's powers, for the inventory.
pub fn casts(lib: &Library, item: &Item, inv: &InventoryItem) -> Vec<ItemCast> {
    powers(lib, item)
        .into_iter()
        .map(|p| {
            let mine = p.spell.id.starts_with(PREFIX);
            let left = waits(inv, &p);
            let mut limit = Vec::new();
            if p.gone {
                limit.push("uses it up".to_string());
            }
            match (p.wait, left) {
                (0, _) => {}
                (1, 0) if p.times > 1 => limit.push(format!("{} of {} left today (back at dawn)", p.times - (1..=p.times).filter(|n| inv.used.contains_key(&format!("{}#{n}", p.spell.id))).count() as u32, p.times)),
                (1, 0) => limit.push("once a day (back at dawn)".into()),
                (n, 0) => limit.push(format!("once every {n} days")),
                (_, 1) => limit.push("used: back at dawn".into()),
                (_, n) => limit.push(format!("used: back in {n} days")),
            }
            let mut what = if p.told { "The app counts it; your DM tells what it does".into() } else if mine { crate::creature_actions::brief(&p.spell) } else { String::new() };
            if p.own {
                what = SpellOn { conditions: vec![p.spell.condition.clone()].into_iter().filter(|c| !c.is_empty()).collect(), modifiers: p.spell.modifiers.clone(), ..Default::default() }.summary();
                if what.is_empty() {
                    what = p.spell.condition.clone();
                }
            }
            if p.dex_attack {
                what = format!("attack roll · {}", what.trim_end_matches(" · Special"));
            }
            if p.readies {
                what = format!("{what} (readies the weapon for its next hit)").trim().to_string();
            }
            if let Some(c) = &p.calls {
                let list: Vec<String> = c.offers.iter().map(|o| o.label(lib)).collect();
                what = [format!("calls {}", list.join(" or ")), c.brief()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ");
            }
            let what = what.replace("the creature's next turn", "your next turn").replace(" ,", ",");
            ItemCast { spell: p.spell.id.clone(), name: p.spell.name.clone(), level: p.spell.level, cost: p.cost, most: p.most.max(p.cost), dc: p.dc, used: left > 0, limit: limit.join(" · "), what, bonus: p.spell.casting_time.contains("bonus"), calls: p.calls.is_some(), power: mine.then(|| Box::new(p.spell)) }
        })
        .collect()
}

/// An attack's strikes as they stand: whether each can be used now.
pub fn on_attack(lib: &Library, item: &Item, inv: &InventoryItem) -> Vec<Strike> {
    if item.requires_attunement && !inv.attuned {
        return Vec::new();
    }
    let left = crate::item_use::charges_of(lib, item).map_or(0, |c| c.max.saturating_sub(inv.spent));
    strikes(item)
        .into_iter()
        .map(|s| {
            let ready = if s.lit { is_lit(item, inv) } else { s.cost <= left && inv.used.get(&key(&s)).copied().unwrap_or(0) == 0 };
            Strike { ready, ..s }
        })
        .collect()
}

fn key(s: &Strike) -> String {
    format!("hit:{}", s.name)
}

/// "a fiend or an undead".
fn a_or(kinds: &[String]) -> String {
    kinds.iter().map(|k| format!("{} {k}", if k.starts_with(['a', 'e', 'o', 'u']) { "an" } else { "a" })).collect::<Vec<_>>().join(" or ")
}

/// A strike in a line: "+3d6 against a dragon".
pub fn say(s: &Strike) -> String {
    let mut out = if s.dice.is_empty() { String::new() } else { format!("+{} {}", s.dice, s.damage_type).trim().to_string() };
    if s.most > s.cost {
        out.push_str(" for each charge");
    }
    if !s.better.is_empty() {
        out.push_str(&format!(" ({} against {})", s.better, a_or(&s.better_against)));
    }
    if !s.then.is_empty() {
        out = if out.is_empty() { s.then.clone() } else { format!("{out}, then {}", s.then) };
    }
    if !s.against.is_empty() {
        out.push_str(&format!(" against {}", a_or(&s.against)));
    }
    if !s.not.is_empty() {
        out.push_str(&format!(" (not {})", a_or(&s.not)));
    }
    if s.on_20 {
        out.push_str(" on a 20");
    }
    if s.under > 0 {
        out.push_str(&format!(" (the save: at {} hit points or fewer)", s.under));
    }
    if s.ranged {
        out.push_str(" when thrown or shot");
    }
    if s.lit {
        out.push_str(if s.once { " on the next hit once readied" } else { " while switched on" });
    }
    if s.wait > 0 {
        out.push_str(", once a day");
    }
    out
}

/// What the app understood of an item, a line each: what the editor shows
/// before it is handed out.
pub fn understood(lib: &Library, item: &Item) -> Vec<String> {
    let mut out = Vec::new();
    let inv = InventoryItem { item: item.id.clone(), qty: 1, ..Default::default() };
    if let Some(e) = &item.explosive {
        out.push(format!("Thrown: {} {} · {} ft radius · {} save, DC {}", e.damage, e.damage_type, e.radius, crate::sheet::ability_name(&e.save), e.dc));
    }
    if let Some(u) = crate::item_use::on_use_of(item) {
        let mut parts = Vec::new();
        for (what, v) in [("heals", &u.heal), ("temporary hit points", &u.temp_hp), ("damage", &u.damage), ("condition", &u.condition), ("cures", &u.cures)] {
            if !v.trim().is_empty() {
                parts.push(format!("{what} {v}"));
            }
        }
        if !u.save.is_empty() {
            parts.push(format!("{} save, DC {}", crate::sheet::ability_name(&u.save), u.dc));
        }
        if !u.spell.is_empty() {
            parts.push(format!("as {}", lib.spells.get(&u.spell).map(|s| s.name.as_str()).unwrap_or(&u.spell)));
        }
        if !u.modifiers.is_empty() {
            parts.push(SpellOn { modifiers: u.modifiers.clone(), ..Default::default() }.summary());
        }
        if u.stabilize {
            parts.push("stabilizes".into());
        }
        if !u.duration.is_empty() {
            parts.push(u.duration.clone());
        }
        let powered = !powers(lib, item).is_empty();
        if !powered {
            out.push(format!("Button \"{}\": {}", crate::item_use::verb(item, &u), if parts.is_empty() { "used up; you tell what it does".into() } else { parts.join(" · ") }));
        }
    }
    if let Some(c) = crate::item_use::charges_of(lib, item) {
        let back = match c.regain.as_str() {
            "" => "none come back".to_string(),
            "all" => "all back at dawn".to_string(),
            r => format!("{r} back at dawn"),
        };
        out.push(format!("{} {}, {back}{}", c.max, if c.max == 1 { "charge" } else { "charges" }, if c.destroy { ", may be destroyed with the last" } else { "" }));
        for s in &c.spells {
            let name = lib.spells.get(&s.spell).map(|s| s.name.clone()).unwrap_or_else(|| format!("{} (no such spell)", s.spell));
            let cost = if s.at_will { "at will".into() } else if s.per_level { "1 charge a level".into() } else { format!("{} charge{}", s.cost.max(1), if s.cost > 1 { "s" } else { "" }) };
            out.push(format!("Casts {name}: {cost}{}", if c.dc > 0 { format!(", DC {}", c.dc) } else { String::new() }));
        }
    }
    for c in casts(lib, item, &inv) {
        let cost = if c.cost > 0 { format!("{}{} charge{}", c.cost, if c.most > c.cost { format!(" to {}", c.most) } else { String::new() }, if c.most > 1 { "s" } else { "" }) } else { String::new() };
        let rest: Vec<String> = [c.what, cost, c.limit].into_iter().filter(|x| !x.is_empty()).collect();
        let what = if c.power.is_some() { format!("Button \"{}\"", c.name) } else { format!("Casts {}{}", c.name, if c.dc > 0 { format!(", DC {}", c.dc) } else { String::new() }) };
        out.push(if rest.is_empty() { what } else { format!("{what}: {}", rest.join(" · ")) });
    }
    for s in strikes(item) {
        out.push(format!("On a hit{}: {}", if s.chosen { " (the player picks it)" } else { "" }, say(&s)));
    }
    if let Some(s) = switch_of(item) {
        out.push(match s.light {
            Some((b, d)) => format!("Switched on and off: sheds bright light {b} ft, dim to {d} ft"),
            None => "Switched on and off".into(),
        });
    } else if let Some(b) = blocks(item).iter().find(|b| always(&b.t)) {
        out.extend(light_in(&b.t).map(|(b, d)| format!("In hand it sheds bright light {b} ft, dim to {d} ft")));
    }
    if item.bonus != 0 {
        out.push(format!("{:+} from its magic", item.bonus));
    }
    if !item.modifiers.is_empty() {
        out.push(format!("On the sheet: {}", SpellOn { modifiers: item.modifiers.clone(), ..Default::default() }.summary()));
    }
    out
}

// ------------------------------------------------------------------ at the table

/// `2d10` spent three times over: `6d10`.
fn times(dice: &str, n: u32) -> String {
    match dice.split_once('d') {
        Some((c, s)) if n > 1 => format!("{}d{s}", c.parse::<u32>().unwrap_or(1) * n),
        _ => dice.to_string(),
    }
}

impl World {
    fn inv_mut(&mut self, character: &str, item: &str) -> Option<&mut InventoryItem> {
        self.campaign.character_mut(character)?.inventory.iter_mut().find(|i| i.item == item && !i.custom && i.qty > 0)
    }

    /// Use an item's power (or a spell it casts without charges), as
    /// [`World::pc_item_cast`] casts one with them.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn pc_item_power(&mut self, character: &str, inv: &InventoryItem, it: &Item, spell: &str, charges: u32, targets: &[String], aim: Option<&Aim>, mode: RollMode, call: Option<&crate::calling::CallPick>) -> Result<ActionResult, String> {
        let p = powers(&self.library, it).into_iter().find(|p| p.spell.id == spell).ok_or_else(|| format!("{} doesn't do that", it.name))?;
        let name = if inv.name.is_empty() { it.name.clone() } else { inv.name.clone() };
        if it.requires_attunement && !inv.attuned {
            return Err(format!("attune to {name} first"));
        }
        match waits(inv, &p) {
            0 => {}
            1 => return Err(format!("{name} can't do that again until the next dawn")),
            n => return Err(format!("{name} can't do that again for {n} days")),
        }
        let max = crate::item_use::charges_of(&self.library, it).map_or(0, |c| c.max);
        let left = max.saturating_sub(inv.spent);
        let cost = charges.clamp(p.cost, p.most.max(p.cost));
        if cost > left {
            return Err(format!("{name} has {left} {} left; that takes {cost}", if left == 1 { "charge" } else { "charges" }));
        }
        let sheet = self.sheet(character).ok_or("no such character")?;
        let ch = self.campaign.character(character).ok_or("no such character")?.clone();
        if ch.is_dead() || ch.hp.current <= 0 {
            return Err(format!("{} is down", ch.name));
        }
        let me = self.my_turn_if_fighting(character)?;
        if magic(it) && me.as_deref().is_some_and(|m| self.no_magic(m)) {
            return Err(format!("you are in an antimagic field: {name} does nothing here"));
        }
        let mine = spell.starts_with(PREFIX);
        let mut sp = p.spell.clone();
        if cost > 1 && p.most > p.cost {
            sp.damage = times(&sp.damage, cost);
            if let Some(a) = sp.act.as_mut() {
                a.push *= cost;
            }
        }
        let mut r = if let Some(c) = &p.calls {
            if me.is_none() && !c.kept {
                return Err("your character isn't in the scene yet: ask your DM".into());
            }
            let plan = self.plan_call(character, spell, 0, Default::default(), call)?.ok_or_else(|| format!("the app can't read what {name} calls"))?;
            if let (true, Some(m)) = (c.concentration, me.as_deref()) {
                let _ = self.end_concentration(m);
                if let Some(ch) = self.campaign.character_mut(character) {
                    ch.conditions.push("concentrating".into());
                }
                if let Some(cm) = self.campaign.encounter.find_mut(m) {
                    cm.concentrating_on = it.name.clone();
                }
                self.sync_combatant_from_pc(character);
                self.let_go_of_others(m);
            }
            let line = self.bring_called(character, plan);
            let text = if p.spell.name == it.name { format!("uses {name} · {line}") } else { format!("uses {name}, {} · {line}", p.spell.name) };
            self.campaign.say(&ch.name, text.clone(), "item");
            ActionResult { text, ..Default::default() }
        } else if p.told || p.own || (p.readies && sp.save.is_empty()) {
            let mut text = if p.spell.name == it.name { format!("uses {name}") } else { format!("uses {}, from {name}", p.spell.name) };
            if p.own {
                let by = me.clone().unwrap_or_else(|| character.to_string());
                let conditions: Vec<String> = sp.condition.split(',').map(|c| c.trim().to_string()).filter(|c| !c.is_empty()).collect();
                let hold = SpellOn { spell: sp.id.clone(), name: sp.name.clone(), by: me.clone().unwrap_or_default(), by_pc: character.into(), by_name: ch.name.clone(), rounds_left: crate::spellfx::rounds(&sp), modifiers: sp.modifiers.clone(), conditions, ..Default::default() };
                let what = hold.summary();
                let note = self.hold_on(&by, hold);
                text.push_str(&format!(": {}", if what.is_empty() { note.trim_start_matches(", ").to_string() } else { what }));
                self.campaign.say(&ch.name, text.clone(), "item");
            } else if p.readies {
                text.push_str(": ready for the next hit");
                self.campaign.say(&ch.name, text.clone(), "item");
            } else {
                text.push_str(" (your DM tells what it does)");
                self.campaign.say_both(&ch.name, text.clone(), format!("{} {text}\n{}", ch.name, sp.description), "item");
            }
            self.sync_combatant_from_pc(character);
            ActionResult { text, ..Default::default() }
        } else {
            let block = crate::play::casting_block(&self.library, &sheet, &sp).or_else(|| sheet.spellcasting.first().cloned());
            let (dc, attack, ability_mod) = block.as_ref().map_or((8 + sheet.proficiency_bonus, sheet.proficiency_bonus, 0), |b| (b.save_dc, b.attack_bonus, b.ability_mod));
            let to_hit = sp.act.as_ref().and_then(|a| a.to_hit);
            let attack = match to_hit {
                Some(n) => n,
                None if p.dex_attack => sheet.abilities.modifier("dex") + sheet.proficiency_bonus,
                None if p.dc > 0 => p.dc - 8,
                None => attack,
            };
            let by = ItemPay { item: if mine && p.spell.name == it.name { String::new() } else { name.clone() }, dc: if p.dc > 0 { p.dc } else { dc }, attack, ability_mod, free: mine, feature: mine, opts: crate::class_options::CastOpts { call: call.cloned(), ..Default::default() }, ..Default::default() };
            let level = sp.level;
            if !mine {
                if let Some(r) = self.pc_combatant(character).and_then(|m| self.pain_gate(&m, &sp, level, &format!("{}|0", it.id))) {
                    self.touch();
                    return Ok(r);
                }
            }
            if sp.attack && targets.is_empty() {
                return Err("pick a target first".into());
            }
            self.cast_spell(character, &sheet, &ch, &sp, level, targets, aim, mode, &by)?
        };
        // ---- what it costs
        let mut line = String::new();
        if let Some(i) = self.inv_mut(character, &it.id) {
            i.spent += cost;
            if p.wait > 0 {
                let key = if p.times <= 1 { spell.to_string() } else { (1..=p.times).map(|n| format!("{spell}#{n}")).find(|k| !i.used.contains_key(k)).unwrap_or_default() };
                i.used.insert(key, p.wait);
            }
            i.lit |= p.readies;
            if p.gone {
                i.qty -= 1;
                line = format!("{name}: used up");
            } else if cost > 0 {
                line = format!("{name}: {} of {max} charges left", left - cost);
            } else if p.times > 1 {
                let left = (1..=p.times).filter(|n| !i.used.contains_key(&format!("{spell}#{n}"))).count();
                line = format!("{name}: {left} of {} left today", p.times);
            } else if p.wait == 1 {
                line = format!("{name}: again after the next dawn");
            } else if p.wait > 1 {
                line = format!("{name}: again in {} days", p.wait);
            }
        }
        if let Some(c) = self.campaign.character_mut(character).filter(|_| p.gone) {
            c.inventory.retain(|i| i.qty > 0 || i.item != it.id);
        }
        if cost > 0 && left == cost && crate::item_use::charges_of(&self.library, it).is_some_and(|c| c.destroy) {
            line = self.last_charge(character, &it.id, &name);
        }
        if !line.is_empty() {
            self.campaign.say(&ch.name, line.clone(), "item");
            r.text.push_str(&format!(" · {line}"));
        }
        self.touch();
        Ok(r)
    }

    /// Switch an item on or off: a blade's flames, a torch.
    pub fn pc_item_switch(&mut self, character: &str, item: &str) -> Result<ActionResult, String> {
        let (_, inv, it) = self.stack_of(character, item)?;
        switch_of(&it).ok_or_else(|| format!("{} has nothing to switch on", it.name))?;
        let name = if inv.name.is_empty() { it.name.clone() } else { inv.name.clone() };
        let on = !is_lit(&it, &inv);
        if on && it.requires_attunement && !inv.attuned {
            return Err(format!("attune to {name} first"));
        }
        if on && !inv.equipped && (it.weapon.is_some() || !it.base.is_empty()) {
            return Err(format!("take {name} in hand first"));
        }
        let me = self.my_turn_if_fighting(character)?;
        if on && magic(&it) && me.as_deref().is_some_and(|m| self.no_magic(m)) {
            return Err(format!("you are in an antimagic field: {name} does nothing here"));
        }
        if let Some(i) = self.inv_mut(character, item) {
            i.lit = on;
        }
        let who = self.campaign.character(character).map(|c| c.name.clone()).unwrap_or_default();
        let text = format!("switches {name} {}", if on { "on" } else { "off" });
        self.campaign.say(&who, text.clone(), "item");
        self.touch();
        Ok(ActionResult { text, ..Default::default() })
    }

    /// The strikes that ride on this attack, with the dice each brings
    /// against this target. An error: the one they picked can't be used.
    pub(crate) fn strikes_on(&self, me: Option<&str>, a: &AttackLine, target: &str, melee: bool, opts: &AttackOpts) -> Result<Vec<Strike>, String> {
        if a.strikes.is_empty() || me.is_some_and(|m| self.no_magic(m)) {
            return Ok(Vec::new());
        }
        let kind = if self.pc_of(target).is_some() { "humanoid".to_string() } else { self.kind_of(target).to_lowercase() };
        let is = |list: &[String]| list.iter().any(|k| kind.contains(k.as_str()));
        let far = me.is_some_and(|m| !self.within(m, target, a.reach.melee.max(5) as i32));
        let mut out = Vec::new();
        for (i, s) in a.strikes.iter().enumerate() {
            let picked = opts.item_strike as usize == i + 1;
            if s.chosen && !picked {
                continue;
            }
            if s.chosen && !s.ready {
                return Err(if s.cost > 0 { format!("{} has no charges left for that", a.name) } else { format!("{} can't be used again until the next dawn", s.name) });
            }
            if !s.ready || (!s.against.is_empty() && !is(&s.against)) || is(&s.not) || (s.melee && (!melee || far)) || (s.ranged && melee && !far) {
                continue;
            }
            let mut s = s.clone();
            if !s.better.is_empty() && is(&s.better_against) {
                s.dice = s.better.clone();
            }
            if s.cost > 0 {
                let n = opts.item_charges.clamp(s.cost, s.most.max(s.cost));
                if s.most > s.cost {
                    s.dice = times(&s.dice, n);
                }
                s.cost = n;
            }
            // the sheet has no room for its save: read it again
            s.save = self.library.items.get(&a.item).and_then(|it| strikes(it).into_iter().nth(i)).and_then(|x| x.save);
            out.push(s);
        }
        // more charges than are left
        if let Some(s) = out.iter().find(|s| s.cost > 0) {
            if let Some(left) = a.item_charges.filter(|l| *l < s.cost) {
                return Err(format!("{} has {left} charges left", a.name));
            }
        }
        Ok(out)
    }

    /// Strikes as dice on the hit.
    pub(crate) fn strike_dice(strikes: &[Strike]) -> Vec<ExtraDamage> {
        strikes.iter().filter(|s| !s.dice.is_empty()).map(|s| ExtraDamage { dice: s.dice.clone(), damage_type: s.damage_type.clone(), source: s.name.clone(), on_20: s.on_20 }).collect()
    }

    /// After the attack: charges and uses spent on a hit, a blade's poison
    /// gone, and the saves it brings.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn strikes_land(&mut self, character: &str, sheet: &Sheet, me: Option<String>, a: &AttackLine, strikes: &[Strike], target: &str, hit: bool, crit: bool) -> Result<String, String> {
        let mut text = String::new();
        for s in strikes {
            // a bolt is spent whether it hits or not; poison waits for a hit
            if s.once && (hit || s.save.is_none()) {
                if let Some(i) = self.inv_mut(character, &a.item) {
                    i.lit = false;
                }
            }
            if !hit || (s.on_20 && !crit) {
                continue;
            }
            if s.cost > 0 || s.wait > 0 {
                let mut last = false;
                let max = self.library.items.get(&a.item).and_then(|i| crate::item_use::charges_of(&self.library, i)).map_or((0, false), |c| (c.max, c.destroy));
                if let Some(i) = self.inv_mut(character, &a.item) {
                    i.spent += s.cost;
                    if s.wait > 0 {
                        i.used.insert(key(s), s.wait);
                    }
                    last = s.cost > 0 && max.1 && i.spent >= max.0;
                    if s.cost > 0 {
                        text.push_str(&format!(" · {} of {} charges left", max.0.saturating_sub(i.spent), max.0));
                    }
                }
                if last {
                    let line = self.last_charge(character, &a.item, &a.name);
                    text.push_str(&format!(" · {line}"));
                }
            }
            let Some(sp) = &s.save else { continue };
            let hp = self.campaign.encounter.find(target).map_or(0, |c| c.hp);
            if hp <= 0 || (s.under > 0 && hp > s.under) {
                continue;
            }
            let lines = self.resolve_feature(character, me.clone(), sp, &[target.to_string()], dc_of(sp), 0, sheet.abilities.modifier("str"))?;
            if !lines.is_empty() {
                text.push_str(&format!(" · {}: {}", s.name, lines.join(" · ")));
            }
        }
        Ok(text)
    }

    /// The light a combatant's items shed, for the map.
    /// Whether that light is a cone, the way the combatant faces.
    pub(crate) fn item_light_cone(&self, c: &crate::model::Combatant) -> bool {
        let crate::model::CombatantKind::Pc { id } = &c.kind else { return false };
        self.campaign.character(id).is_some_and(|ch| light_is_cone(&self.library, ch))
    }

    pub(crate) fn item_light(&self, c: &crate::model::Combatant) -> Option<(u32, u32)> {
        let crate::model::CombatantKind::Pc { id } = &c.kind else { return None };
        light_of(&self.library, self.campaign.character(id)?)
    }
}
