//! What a character's spell or item calls to their side, read from its own
//! text: "One beast of challenge rating 2 or lower", a familiar's forms, a
//! table by the die, "the statistics of a berserker", or a stat block
//! written in the spell itself. [`crate::companions`] brings them.

use crate::creature_actions::{number, tidy};
use crate::creature_summons::named;
use crate::library::Library;
use crate::model::{Attack, Creature, Feature, Item, Kind, Spell};
use crate::wild_shape::BeastChoice;
use serde::{Deserialize, Serialize};

/// Before the id of a creature made from a spell's own text.
pub const MADE: &str = "called:";

/// The caster's numbers, for a stat block that borrows them.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Numbers {
    pub dc: i32,
    pub attack: i32,
}

/// What comes when a spell is cast or an item used.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Calling {
    /// The player picks one of these.
    pub offers: Vec<Offer>,
    /// Within so many feet; 0 when it doesn't say.
    pub within: u32,
    pub rounds: Option<u32>,
    pub concentration: bool,
    /// When concentration is lost they stay, and turn on their caller.
    pub breaks_free: bool,
    pub no_attack: bool,
    /// They act only on an order, a bonus action, given within so many feet
    /// (0: any distance).
    pub orders: Option<u32>,
    /// They act right after their caller.
    pub same_turn: bool,
    /// They stay until something ends it, also between fights.
    pub kept: bool,
    /// Control lasts a day, unless it is cast again.
    pub daily: bool,
    /// Only one at a time.
    pub single: bool,
    /// Any damage ends it.
    pub fragile: bool,
    /// They do as they like: the DM runs them.
    pub dm_runs: bool,
}

/// One choice of what comes.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Offer {
    /// How many: a number, or dice.
    pub count: String,
    pub what: What,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum What {
    /// Any creature of these types, up to a challenge rating.
    Any(Vec<String>, f64),
    /// One of these, by id.
    These(Vec<String>),
    /// The die says which (its sides; from, to, id).
    Table(u32, Vec<(u32, u32, String)>),
    /// Read from the text itself.
    Made(Vec<Creature>),
    /// No new ones: control over so many of those already made goes on.
    Keep(u32),
}

impl Default for What {
    fn default() -> Self {
        What::These(Vec::new())
    }
}

/// The offers as a phone shows them.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct CallView {
    pub offers: Vec<OfferView>,
    /// "within 60 ft · up to 1 hour · can't attack"
    #[serde(default)]
    pub brief: String,
    /// The DM picks what comes at this table.
    #[serde(default)]
    pub dm_picks: bool,
    /// Not creatures that come but the shape someone takes.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub shape: bool,
    /// Whose shape changes has to be picked first.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_target: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct OfferView {
    pub label: String,
    /// A number or dice; empty when nothing new comes.
    pub count: String,
    pub creatures: Vec<BeastChoice>,
    /// Which one comes is rolled, on this die.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub die: u32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
}

/// A table to roll on: from, to, and what comes.
type Rows = Vec<(u32, u32, String)>;

fn is_zero(n: &u32) -> bool {
    *n == 0
}

/// What the player picked: an offer by its place, and which creatures (one
/// stands for all of them).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct CallPick {
    pub offer: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub creatures: Vec<String>,
    /// The square they appear by.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<(i32, i32)>,
}

// ------------------------------------------------------------------ words

const NUMBERS: [&str; 12] = ["one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve"];

/// A creature made from a spell's or item's own text, for one campaign.
pub fn made(id: &str) -> bool {
    id.starts_with(MADE)
}

fn count_of(w: &str) -> Option<u32> {
    match w {
        "a" | "an" => Some(1),
        _ if w.chars().all(|c| c.is_ascii_digit()) => w.parse().ok(),
        _ => NUMBERS.iter().position(|n| *n == w).map(|i| i as u32 + 1),
    }
}

fn is_dice(s: &str) -> bool {
    s.split_once('d').is_some_and(|(a, b)| number(a).is_some() && number(b).is_some())
}

/// "1/4", "1/2", "6".
fn rating(s: &str) -> Option<(f64, &str)> {
    let end = s.find(|c: char| !c.is_ascii_digit() && c != '/').unwrap_or(s.len());
    let (n, rest) = s.split_at(end);
    let v = match n.split_once('/') {
        Some((a, b)) => a.parse::<f64>().ok()? / b.parse::<f64>().ok().filter(|b| *b > 0.0)?,
        None => n.parse().ok()?,
    };
    Some((v, rest))
}

/// The longest creature name at the start of some words, and the words after.
fn name_at<'a>(s: &'a str, lib: &Library) -> Option<(String, &'a str)> {
    let ends: Vec<usize> = s.match_indices(' ').map(|(i, _)| i).chain([s.len()]).take(4).collect();
    ends.into_iter().rev().find_map(|e| {
        let w = &s[..e];
        let clean = w.trim_end_matches([',', '.', ';', ')', ':']);
        (!clean.contains([',', '.', ';', '(', ':'])).then(|| named(clean, lib)).flatten().map(|id| (id, s[e..].trim_start()))
    })
}

fn after_article(s: &str) -> Option<&str> {
    ["a ", "an "].iter().find_map(|a| s.strip_prefix(a))
}

fn plural(n: u32, w: &str) -> String {
    if n == 1 { w.to_string() } else { format!("{w}s") }
}

// ------------------------------------------------------------------ reading

/// "One beast of challenge rating 2 or lower", as many as there are.
fn by_rating(t: &str) -> Vec<Offer> {
    let mut out: Vec<Offer> = Vec::new();
    for (i, w) in t.match_indices("of challenge rating ") {
        let Some((cr, rest)) = rating(&t[i + w.len()..]) else { continue };
        if !rest.starts_with(" or lower") {
            continue;
        }
        let words: Vec<&str> = t[..i].split_whitespace().collect();
        let near = words.len().saturating_sub(12);
        let Some(k) = (near..words.len()).rev().find(|k| count_of(words[*k]).is_some()) else { continue };
        let count = count_of(words[k]).unwrap_or(1);
        let kind = |list: &[&str]| -> String {
            let k = list.iter().take_while(|w| !["that", "from", "of", "which", "loyal"].contains(w)).filter(|w| !w.starts_with("creature")).last().copied().unwrap_or("");
            let k = k.trim_end_matches(|c: char| !c.is_alphabetic());
            k.strip_suffix('s').unwrap_or(k).to_string()
        };
        let mut what = kind(&words[k + 1..]);
        if what.is_empty() || what == "one" {
            // "you summon a devil ... one of challenge rating 6 or lower"
            what = ["summon a ", "summon an ", "summon one ", "summoning a ", "summoning an ", "summoning one "].iter().find_map(|v| t.split_once(v)).map(|(_, r)| kind(&r.split_whitespace().take(3).collect::<Vec<_>>())).unwrap_or_default();
        }
        if what.is_empty() {
            continue;
        }
        match out.iter_mut().find(|o| o.count == count.to_string() && matches!(&o.what, What::Any(_, c) if *c == cr)) {
            Some(Offer { what: What::Any(kinds, _), .. }) => {
                if !kinds.contains(&what) {
                    kinds.push(what);
                }
            }
            _ => out.push(Offer { count: count.to_string(), what: What::Any(vec![what], cr), ..Default::default() }),
        }
    }
    out
}

/// "a form you choose: bat, cat, crab, frog (toad) or weasel".
fn by_forms(t: &str, lib: &Library) -> Vec<Offer> {
    let leads = ["form you choose: ", "form that you choose: ", "form you choose, such as ", "form that you choose, such as ", "one of the following forms: ", "following creatures: "];
    let Some(rest) = leads.iter().find_map(|l| t.split_once(l)).map(|x| x.1) else { return Vec::new() };
    let mut ids: Vec<String> = Vec::new();
    for part in rest.split('.').next().unwrap_or("").split([',', ';']) {
        for p in part.split(" or ") {
            let p = p.trim().trim_start_matches("or ").trim();
            let p = after_article(p).unwrap_or(p);
            let (name, inner) = p.split_once('(').map_or((p, ""), |(a, b)| (a.trim(), b.trim_end_matches(')').trim()));
            if let Some(id) = named(name, lib).or_else(|| named(inner, lib)) {
                if !ids.contains(&id) {
                    ids.push(id);
                }
            }
        }
    }
    if ids.is_empty() { Vec::new() } else { vec![Offer { count: "1".into(), what: What::These(ids), ..Default::default() }] }
}

/// "Each corpse becomes a ghoul", "a spider becomes a giant spider".
fn by_change(t: &str, lib: &Library) -> Vec<Offer> {
    let mut out: Vec<Offer> = Vec::new();
    for s in t.split_inclusive(". ").filter(|s| !s.contains("saving throw")) {
        for verb in [" becomes ", " become "] {
            for (i, _) in s.match_indices(verb) {
                let Some((id, mut rest)) = after_article(&s[i + verb.len()..]).and_then(|r| {
                    // "a Large goat with the same statistics as a riding horse"
                    name_at(r, lib).or_else(|| ["same statistics as a ", "same statistics as an "].iter().find_map(|l| r.split('.').next()?.split_once(l)).and_then(|(_, r)| name_at(r, lib)))
                }) else { continue };
                let who = s[..i].trim_end_matches(" can").rsplit([' ', ',']).next().unwrap_or("");
                // so many of them can change
                let many = |t: &str| {
                    let words: Vec<&str> = t.split_whitespace().map(|w| w.trim_matches(|c: char| !c.is_alphanumeric())).collect();
                    let all = [format!("{who}s"), format!("{who}es")];
                    words.iter().enumerate().filter(|(_, w)| who.len() > 2 && all.iter().any(|a| a == *w)).find_map(|(k, _)| (k.saturating_sub(5)..k).rev().find_map(|j| count_of(words[j])))
                };
                let count = many(t).unwrap_or(1);
                let mut add = |id: String| {
                    if !out.iter().any(|o| o.what == What::These(vec![id.clone()])) {
                        out.push(Offer { count: count.to_string(), what: What::These(vec![id]), ..Default::default() });
                    }
                };
                add(id);
                // "a skeleton if you chose bones or a zombie if you chose a corpse"
                while let Some((_, r)) = rest.split_once(" or a ") {
                    let Some((id, r)) = name_at(r, lib) else { break };
                    add(id);
                    rest = r;
                }
            }
        }
    }
    out
}

/// "Up to five corpses ... You decide whether it is a zombie or a skeleton".
fn by_whether(t: &str, lib: &Library) -> Vec<Offer> {
    let Some((before, rest)) = t.split_once("whether it is a") else { return Vec::new() };
    let count = before.split_once("up to ").and_then(|(_, r)| count_of(r.split(' ').next()?)).unwrap_or(1);
    let s = rest.trim_start_matches("n ").trim_start();
    let ids: Vec<String> = s.split(" or a ").take(4).filter_map(|p| name_at(p, lib)).map(|x| x.0).collect();
    if ids.len() < 2 { Vec::new() } else { vec![Offer { count: count.to_string(), what: What::These(ids), ..Default::default() }] }
}

/// "They use the statistics of a berserker", "the statistics for a riding horse".
fn by_statistics(t: &str, name: &str, lib: &Library) -> Vec<Offer> {
    for lead in ["statistics of a ", "statistics of an ", "statistics for a ", "statistics for an ", "same statistics as a ", "same statistics as an "] {
        let Some((_, rest)) = t.split_once(lead) else { continue };
        let Some((id, rest)) = name_at(rest, lib) else { continue };
        // "except it has a speed of 100 feet"
        let speed = rest.split('.').next().and_then(|s| s.split_once("speed of ")).and_then(|(_, r)| number(r));
        let what = match (speed, lib.creatures.get(&id)) {
            (Some(n), Some(c)) => {
                let mut c = c.clone();
                c.id = format!("{MADE}{}:{id}", crate::model::Character::slug(name));
                c.speed.insert("walk".into(), n);
                c.hidden = true;
                What::Made(vec![c])
            }
            _ => What::These(vec![id]),
        };
        return vec![Offer { count: "1".into(), what, ..Default::default() }];
    }
    Vec::new()
}

/// "summon a water elemental", "an efreeti appears".
fn by_name(t: &str, lib: &Library) -> Vec<Offer> {
    for verb in ["summon ", "summons ", "summoning "] {
        for (_, rest) in t.match_indices(verb).map(|(i, v)| (i, &t[i + v.len()..])) {
            let Some(rest) = after_article(rest) else { continue };
            if let Some((id, _)) = name_at(rest.strip_prefix("particular ").unwrap_or(rest), lib) {
                return vec![Offer { count: "1".into(), what: What::These(vec![id]), ..Default::default() }];
            }
        }
    }
    Vec::new()
}

/// "1d4 + 1 black bears appear within 60 feet of you", "a wolf appears in an
/// unoccupied space".
fn by_appearing(t: &str, lib: &Library) -> Vec<Offer> {
    for (i, w) in [" appear ", " appears "].iter().flat_map(|w| t.match_indices(w)) {
        if !["in ", "within ", "at ", "beside ", "next to ", "adjacent ", "near ", "around "].iter().any(|p| t[i + w.len()..].starts_with(p)) {
            continue;
        }
        let from = t[..i].rfind(['.', ',', ';', ':']).map_or(0, |n| n + 1);
        let words: Vec<&str> = t[from..i].split_whitespace().collect();
        for n in (0..words.len()).rev() {
            let (count, rest) = match (count_of(words[n]), is_dice(words[n])) {
                (Some(k), _) if n < 2 || words[n - 1] != "+" => (k.to_string(), n + 1),
                (_, true) if words.get(n + 1) == Some(&"+") => (words[n..(n + 3).min(words.len())].join(" "), n + 3),
                (_, true) => (words[n].to_string(), n + 1),
                _ => continue,
            };
            if let Some(id) = words.get(rest..).filter(|r| !r.is_empty()).and_then(|r| named(&r.join(" "), lib)) {
                return vec![Offer { count, what: What::These(vec![id]), ..Default::default() }];
            }
        }
    }
    Vec::new()
}

/// The lines of a table by the die ("1: Weasel", "2-3: Owl"), and its die.
/// Of several tables, the one whose heading is most like `name`.
fn by_die(text: &str, name: &str, lib: &Library) -> Vec<Offer> {
    let t = tidy(text);
    if !t.contains("rolling a d") && !t.contains("roll a d") {
        return Vec::new();
    }
    let own: Vec<String> = name.to_lowercase().split_whitespace().map(str::to_string).collect();
    let mut best: Option<(usize, u32, Rows)> = None;
    let (mut heading, mut last) = (String::new(), String::new());
    let mut now: Option<(u32, Rows)> = None;
    let mut done = |heading: &str, table: Option<(u32, Rows)>| {
        let Some((die, rows)) = table.filter(|t| t.1.len() > 1) else { return };
        let h = heading.to_lowercase();
        let alike = own.iter().filter(|w| h.split_whitespace().any(|x| x == *w)).count();
        if best.as_ref().is_none_or(|b| alike > b.0) {
            best = Some((alike, die, rows));
        }
    };
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let (head, tail) = line.split_once(':').map_or((line, ""), |(a, b)| (a.trim(), b.trim()));
        if let Some(die) = head.strip_prefix('d').and_then(|d| d.parse::<u32>().ok()) {
            done(&heading, now.take());
            heading = std::mem::take(&mut last);
            now = Some((die, Vec::new()));
        } else if let Some((_, rows)) = now.as_mut() {
            let (a, b) = head.split_once(['-', '\u{2013}']).unwrap_or((head, head));
            match (a.trim().parse(), b.trim().parse(), named(&tail.to_lowercase(), lib)) {
                (Ok(a), Ok(b), Some(id)) => rows.push((a, b, id)),
                (Ok(_), ..) => {}
                _ => {
                    done(&heading, now.take());
                    last = line.to_string();
                }
            }
        } else {
            last = line.to_string();
        }
    }
    done(&heading, now);
    best.map(|(_, die, rows)| vec![Offer { count: "1".into(), what: What::Table(die, rows), ..Default::default() }]).unwrap_or_default()
}

/// Is this for the form chosen? "(Land and Water only)" says for which; the
/// words without it come back.
fn only(s: &str, form: &str) -> Option<String> {
    let low = s.to_lowercase();
    let Some(z) = low.find(" only)") else { return Some(s.to_string()) };
    let a = low[..z].rfind('(')?;
    let forms = &low[a + 1..z];
    let fits = forms.split([',', ' ']).any(|f| f == form.to_lowercase());
    fits.then(|| format!("{}{}", s[..a].trim_end(), &s[z + " only)".len()..]))
}

/// The forms a stat block has, from what is only some forms' own.
fn forms_in(block: &str) -> Vec<String> {
    let low = block.to_lowercase();
    let mut out: Vec<String> = Vec::new();
    for (z, _) in low.match_indices(" only)") {
        let Some(a) = low[..z].rfind('(') else { continue };
        for f in block[a + 1..z].split([',', ' ']).filter(|f| !f.is_empty() && *f != "and" && *f != "or") {
            if !out.iter().any(|x| x == f) {
                out.push(f.to_string());
            }
        }
    }
    out
}

/// "20 (Air only) or 30 (Land only) + 5 for each spell level above 2nd".
fn sum(s: &str, form: &str, level: u32) -> i32 {
    s.split(" + ")
        .filter_map(|term| term.split(" or ").find_map(|x| only(x, form)))
        .map(|x| {
            let x = x.trim().to_lowercase();
            let n = number(&x).unwrap_or(0) as i32;
            match x.split_once(" above ") {
                Some((_, base)) => n * (level as i32 - number(base).unwrap_or(0) as i32).max(0),
                None if n == 0 && x.contains("level") => level as i32,
                None => n,
            }
        })
        .sum()
}

/// The attack in a stat block's line.
fn attack_in(text: &str, form: &str, by: &Numbers) -> Option<Attack> {
    let (head, hit) = text.split_once("Hit: ")?;
    if !head.contains(" Attack: ") {
        return None;
    }
    let to_hit = match head.split_once('+').and_then(|(_, r)| number(r)) {
        Some(n) => n as i32,
        None => by.attack,
    };
    let reach = ["reach ", "range "].iter().find_map(|w| head.find(w)).map(|i| head[i..].split(',').next().unwrap_or("").to_string()).unwrap_or_default();
    let reach = if head.contains("Ranged") { reach.replace("reach ", "range ") } else { reach };
    // "1d8 + 4 + 3 piercing damage + 1d6 force damage"
    let first = hit.split(". ").next().unwrap_or(hit);
    let (mut parts, mut flat, mut dice, mut kind) = (Vec::new(), 0i32, Vec::new(), String::new());
    let words: Vec<&str> = first.split_whitespace().collect();
    for (i, w) in words.iter().enumerate() {
        let w = w.trim_matches(|c: char| !c.is_alphanumeric());
        if is_dice(w) {
            dice.push(w.to_string());
        } else if let (Ok(n), true) = (w.parse::<i32>(), i == 0 || words[i - 1] == "+") {
            flat += n;
        } else if words.get(i + 1).is_some_and(|d| d.starts_with("damage")) {
            // "bludgeoning damage (Air only) or fire damage (Fire only)"
            let mut k = w.to_string();
            let rest = words[i..].join(" ");
            if rest.contains(" only)") {
                k = rest.split(" or ").find_map(|x| only(x, form)).and_then(|x| x.split_whitespace().next().map(str::to_string)).unwrap_or(k);
            }
            if kind.is_empty() && !dice.is_empty() {
                kind = k.clone();
            }
            if !dice.is_empty() {
                let d = dice.join(" + ");
                parts.push((if flat != 0 { format!("{d} + {flat}") } else { d }, k));
            }
            (dice, flat) = (Vec::new(), 0);
            if words[i..].contains(&"or") {
                break;
            }
        }
    }
    let (damage, damage_type) = parts.first().cloned()?;
    let extra = parts.get(1).map(|(d, k)| format!("plus {d} {k}")).unwrap_or_default();
    Some(Attack { to_hit, reach, damage, damage_type, extra })
}

/// The creature a stat block in the text describes, in one of its forms.
fn block(lines: &[&str], name: &str, form: &str, level: u32, by: &Numbers) -> Option<Creature> {
    let mut c = Creature { name: if form.is_empty() { name.to_string() } else { format!("{name} ({form})") }, size: "medium".into(), hidden: true, ..Default::default() };
    let sizes = ["tiny", "small", "medium", "large", "huge", "gargantuan"];
    let words = ["zero", "one", "two", "three", "four", "five"];
    let half = words[(level / 2).clamp(1, 5) as usize];
    let mut list = 0; // traits, actions, bonus actions, reactions
    for line in lines {
        let Some(line) = (if line.starts_with("Armor") || line.starts_with("Hit P") || line.starts_with("Speed") { Some(line.to_string()) } else { only_head(line, form) }) else { continue };
        let line = line.replace("the spell's level", &level.to_string()).replace("the level of the spell (", &format!("{level} ("));
        let line = line.replace("a number of attacks equal to half this spell's level (rounded down)", &format!("{half} attack{}", if level / 2 > 1 { "s" } else { "" }));
        let line = with_dc(&line, by.dc);
        let low = line.to_lowercase();
        let after = |k: &str| low.starts_with(k).then(|| line[k.len()..].trim_start_matches([':', ' ']).to_string());
        if let Some(s) = sizes.iter().find(|s| low.starts_with(&format!("{s} "))).filter(|_| c.kind.is_empty() && low.len() < 40) {
            c.size = s.to_string();
            c.kind = low[s.len()..].split(',').next().unwrap_or("").trim().to_string();
        } else if let Some(v) = after("armor class") {
            c.ac = sum(&v, form, level);
        } else if let Some(v) = after("hit points") {
            c.hp = sum(&v, form, level);
        } else if let Some(v) = after("speed") {
            c.speed.clear();
            for p in v.split([',', ';']).filter_map(|p| only(p, form)) {
                let p = p.trim().to_lowercase();
                let how = p.split(|ch: char| ch.is_ascii_digit()).next().unwrap_or("").trim().to_string();
                if let Some(n) = p[how.len()..].trim().split(' ').next().and_then(|n| n.parse().ok()) {
                    c.speed.insert(if how.is_empty() { "walk".into() } else { how }, n);
                }
            }
        } else if low.starts_with("str ") || low.contains("(+") && low.starts_with('|') {
            let nums: Vec<i32> = line.split(['(', '|', ' ']).filter_map(|w| w.parse().ok()).collect();
            for (k, n) in ["str", "dex", "con", "int", "wis", "cha"].iter().zip(nums) {
                c.abilities.set(k, n);
            }
        } else if low.starts_with('|') || low.starts_with("languages") || low.starts_with("challenge") || low.starts_with("proficiency bonus") {
        } else if let Some((k, v)) = ["damage resistances", "damage immunities", "damage vulnerabilities", "condition immunities", "senses"].iter().find_map(|k| after(k).map(|v| (*k, v))) {
            let v: Vec<String> = v.split(';').filter_map(|p| only(p, form)).flat_map(|p| p.replace(" and ", ", ").split(',').map(|x| if k == "senses" { x.trim().to_string() } else { x.trim().to_lowercase() }).collect::<Vec<_>>()).filter(|x| !x.is_empty()).collect();
            match k {
                "damage resistances" => c.damage_resistances = v,
                "damage immunities" => c.damage_immunities = v,
                "damage vulnerabilities" => c.damage_vulnerabilities = v,
                "condition immunities" => c.condition_immunities = v,
                _ => c.senses = v,
            }
        } else if let Some(i) = ["actions", "bonus actions", "reactions"].iter().position(|h| low.trim() == *h) {
            list = i + 1;
        } else if let Some((name, text)) = line.split_once(". ").filter(|(n, _)| n.len() < 60) {
            let f = Feature { name: name.trim().to_string(), description: text.trim().to_string(), attack: attack_in(text, form, by), ..Default::default() };
            [&mut c.traits, &mut c.actions, &mut c.bonus_actions, &mut c.reactions][list].push(f);
        }
    }
    (c.hp > 0 && c.ac > 0).then_some(c)
}

/// A feature's line, when its heading is for this form.
fn only_head(line: &str, form: &str) -> Option<String> {
    let head = line.split(". ").next().unwrap_or(line);
    if !head.to_lowercase().contains(" only)") || head.contains(':') {
        return Some(line.to_string());
    }
    only(head, form).map(|h| format!("{h}{}", &line[head.len()..]))
}

/// "a Wisdom saving throw against your spell save DC", with the number.
fn with_dc(s: &str, dc: i32) -> String {
    let mut out = s.to_string();
    for a in ["Strength", "Dexterity", "Constitution", "Intelligence", "Wisdom", "Charisma"] {
        out = out.replace(&format!("{a} saving throw against your spell save DC"), &format!("DC {dc} {a} saving throw"));
    }
    out
}

/// "uses the Glass Hound stat block", the block below; or a block in the
/// text of a creature by that name.
fn by_block(id: &str, text: &str, level: u32, by: &Numbers) -> Vec<Offer> {
    let text = text.replace(['\u{2019}', '\u{2018}'], "'").replace(['\u{2212}', '\u{2013}'], "-");
    let lines: Vec<&str> = text.lines().map(|l| l.trim_start_matches(['>', '#', ' ']).trim()).filter(|l| !l.is_empty()).collect();
    let Some(ac) = lines.iter().position(|l| l.to_lowercase().starts_with("armor class")) else { return Vec::new() };
    let Some((_, rest)) = text.split_once("uses the ").filter(|(_, r)| r.contains(" stat block")) else { return Vec::new() };
    let name = rest.split(" stat block").next().unwrap_or("").trim().to_string();
    let from = lines[..ac].iter().rposition(|l| *l == name).unwrap_or(ac) + 1;
    let body = &lines[from.min(ac)..];
    let forms = forms_in(&body.join("\n"));
    let forms = if forms.is_empty() { vec![String::new()] } else { forms };
    let made: Vec<Creature> = forms.iter().filter_map(|f| block(body, &name, f, level, by).map(|c| Creature { id: format!("{MADE}{id}:{level}:{}:{}:{}", f.to_lowercase(), by.dc, by.attack), ..c })).collect();
    if made.is_empty() { Vec::new() } else { vec![Offer { count: "1".into(), what: What::Made(made), ..Default::default() }] }
}

/// The block of a creature written in an item's text ("It can become a
/// giant fly"), for one the library doesn't have.
fn by_own_block(id: &str, t: &str, text: &str) -> Vec<Offer> {
    let lines: Vec<&str> = text.lines().map(|l| l.trim_start_matches(['>', '#', ' ']).trim()).filter(|l| !l.is_empty()).collect();
    let Some(ac) = lines.iter().position(|l| l.to_lowercase().starts_with("armor class")).filter(|i| *i > 0) else { return Vec::new() };
    let name = lines[ac - 1];
    let low = name.to_lowercase();
    if name.len() > 40 || !["become a ", "becomes a ", "become an ", "becomes an "].iter().any(|v| t.contains(&format!("{v}{low}"))) {
        return Vec::new();
    }
    let end = lines[ac..].iter().position(|l| l.to_lowercase().starts_with("languages")).map_or(lines.len(), |i| ac + i + 1);
    let Some(mut c) = block(&lines[ac..end], name, "", 1, &Numbers::default()) else { return Vec::new() };
    c.id = format!("{MADE}{id}:{}", crate::model::Character::slug(name));
    if t.contains("ridden as a mount") {
        c.size = "large".into();
    }
    vec![Offer { count: "1".into(), what: What::Made(vec![c]), ..Default::default() }]
}

/// "Size: HP | AC | Attack | Str | Dex" and a row for each: things that come
/// to life. How many of each size fill the number the text allows.
fn by_sizes(id: &str, text: &str, budget: u32) -> Vec<Offer> {
    let mut lines = text.lines().map(str::trim);
    if !lines.any(|l| l.to_lowercase().starts_with("size: hp | ac | attack")) {
        return Vec::new();
    }
    let t = tidy(text);
    let speed = t.split_once("speed is ").and_then(|(_, r)| number(r)).unwrap_or(30);
    let sight = t.split_once("blindsight with a radius of ").and_then(|(_, r)| number(r));
    let mut out = Vec::new();
    for row in lines.map_while(|l| l.split_once(':')) {
        let cells: Vec<&str> = row.1.split('|').map(str::trim).collect();
        let [hp, ac, attack, st, dx] = cells[..] else { break };
        let size = row.0.to_lowercase();
        let takes = t.split_once(&format!("{size} targets count as ")).and_then(|(_, r)| count_of(r.split(' ').next()?)).unwrap_or(1);
        let n = budget / takes.max(1);
        let (Ok(hp), Ok(ac), true) = (hp.parse(), ac.parse(), n > 0) else { continue };
        let mut c = Creature { id: format!("{MADE}{id}:{size}"), name: format!("{} Object", row.0), size, kind: "construct".into(), hp, ac, hidden: true, ..Default::default() };
        c.speed.insert("walk".into(), speed);
        for (k, v) in [("str", st), ("dex", dx), ("con", "10"), ("int", "3"), ("wis", "3"), ("cha", "1")] {
            c.abilities.set(k, v.parse().unwrap_or(10));
        }
        c.senses = sight.map(|n| format!("blindsight {n} ft. (blind beyond this radius)")).into_iter().collect();
        let to_hit = number(attack.trim_start_matches('+')).unwrap_or(0) as i32;
        let damage = attack.split_once("to hit, ").map_or("", |x| x.1).trim_end_matches(" damage").to_string();
        c.actions.push(Feature { name: "Slam".into(), description: format!("Melee Weapon Attack: +{to_hit} to hit, reach 5 ft., one target. Hit: {damage} bludgeoning damage."), attack: Some(Attack { to_hit, reach: "reach 5 ft.".into(), damage, damage_type: "bludgeoning".into(), ..Default::default() }), ..Default::default() });
        out.push(Offer { count: n.to_string(), what: What::Made(vec![c]), ..Default::default() });
    }
    out
}

/// What a higher slot does to the offers.
fn higher(offers: &mut Vec<Offer>, text: &str, slot: u32, lib: &Library) {
    let t = tidy(text);
    let ordinal = |s: &str| s.split_whitespace().find_map(|w| number(w).filter(|_| ["st", "nd", "rd", "th"].iter().any(|o| w.trim_start_matches(|c: char| c.is_ascii_digit()).starts_with(o))));
    // "twice as many with a 5th-level slot, three times as many with a 7th"
    let mut times = 1;
    for (w, n) in [("twice as many with", 2), ("three times as many with", 3), ("four times as many with", 4), ("five times as many with", 5)] {
        if t.split_once(w).and_then(|(_, r)| ordinal(r)).is_some_and(|l| slot >= l) {
            times = n;
        }
    }
    for o in offers.iter_mut().filter(|_| times > 1) {
        if let Ok(n) = o.count.parse::<u32>() {
            o.count = (n * times).to_string();
        }
    }
    let above = |r: &str| r.split_once("level above ").and_then(|(_, r)| number(r)).map(|l| slot.saturating_sub(l));
    if let Some(n) = t.split_once("challenge rating increases by 1 for each ").and_then(|(_, r)| above(r)) {
        for o in offers.iter_mut() {
            if let What::Any(_, cr) = &mut o.what {
                *cr += n as f64;
            }
        }
    }
    if let Some((more, n)) = t.split_once(" additional ").and_then(|(a, r)| Some((count_of(a.rsplit(' ').next()?)?, above(r.split('.').next()?)?))) {
        for o in offers.iter_mut() {
            match &mut o.what {
                What::These(_) if !matches!(more, 0) => o.count = (o.count.parse::<u32>().unwrap_or(1) + more * n).to_string(),
                What::Keep(k) => *k += more * n,
                _ => {}
            }
        }
    }
    // "using an 8th-level spell slot, you can animate or reassert control
    // over five ghouls or two ghasts or wights"
    for s in t.split(". ") {
        let Some(l) = s.split_once("using a").and_then(|(_, r)| ordinal(r.split("spell slot").next()?)).filter(|l| *l <= slot && !s.contains("or higher")) else { continue };
        if let Some((cr, _)) = s.split_once("of challenge rating ").and_then(|(_, r)| rating(r)) {
            for o in offers.iter_mut() {
                if let What::Any(_, c) = &mut o.what {
                    *c = cr;
                }
            }
        }
        let Some((_, list)) = s.split_once("control over ") else { continue };
        let (mut new, mut n) = (Vec::new(), 1);
        for p in list.trim_end_matches('.').split(',').flat_map(|p| p.split(" or ")) {
            let p = p.trim().trim_start_matches("or ");
            let (first, rest) = p.split_once(' ').unwrap_or((p, ""));
            let name = match count_of(first) {
                Some(k) => {
                    n = k;
                    rest
                }
                None => p,
            };
            if let Some(id) = named(name, lib) {
                new.push(Offer { count: n.to_string(), what: What::These(vec![id]), ..Default::default() });
            }
        }
        if let (false, _) = (new.is_empty(), l) {
            let most = new.iter().filter_map(|o| o.count.parse().ok()).max().unwrap_or(1);
            new.push(Offer { what: What::Keep(most), ..Default::default() });
            *offers = new;
        }
    }
}

/// Everything about how they come and go, from the words.
fn manner(t: &str, c: &mut Calling) {
    let has = |list: &[&str]| list.iter().any(|w| t.contains(w));
    c.breaks_free = has(&["you lose control of the"]) && has(&["becomes hostile"]);
    c.no_attack = has(&["familiar can't attack", "commands and can't attack", "creature can't attack"]);
    c.same_turn = has(&["acts on your turn", "act on your turn", "shares your initiative count", "acting on your turn", "takes its turn immediately after you"]);
    c.single = has(&["more than one familiar", "more than one steed", "more than one mount", "have only one "]);
    c.fragile = has(&["takes any damage"]) && has(&["the spell ends if"]);
    c.dm_runs = has(&["under the dungeon master's control", "under the dm's control", "under the gm's control", "under no compulsion", "hostile to all creatures"]);
    c.daily = has(&["under your control for 24 hours"]);
    if has(&["bonus action to mentally command", "bonus action to command", "bonus action on each of your turns, you can mentally command", "bonus action, you can mentally command"]) {
        c.orders = Some(t.split_once("the creature is within ").or_else(|| t.split_once("command")?.1.split_once("is within ")).and_then(|(_, r)| number(r)).unwrap_or(0));
    }
}

const VERBS: [&str; 13] = ["summon", "call forth", "conjure", "raising it", "becomes a", "come to life", "creature appears", "comes to life", "animates and becomes", "service of a", "becomes undead", " appear within ", " appear in "];

/// Spells that call something in a way this app leaves to the DM.
fn too_free(name: &str) -> bool {
    ["Wish", "Gate", "True Polymorph", "Planar Ally", "Simulacrum"].iter().any(|n| name.eq_ignore_ascii_case(n))
}

/// Whether a spell may call something, by its words alone: the phone asks
/// the DM's app about these.
pub fn may_call(sp: &Spell) -> bool {
    let t = tidy(&sp.description);
    crate::shapes::read(sp).is_some() || !too_free(&sp.name) && sp.damage.is_empty() && VERBS.iter().any(|v| t.contains(v))
}

/// What a spell calls when cast from this slot; None for any other spell.
pub fn of_spell(sp: &Spell, slot: u32, by: &Numbers, lib: &Library) -> Option<Calling> {
    let t = tidy(&sp.description);
    if too_free(&sp.name) || crate::shapes::read(sp).is_some() || !VERBS.iter().any(|v| t.contains(v)) || !sp.damage.is_empty() {
        return None;
    }
    let level = slot.max(sp.level);
    let budget = t.split_once("up to ").and_then(|(_, r)| count_of(r.split(' ').next()?)).unwrap_or(1);
    let more = tidy(&sp.higher_levels);
    let budget = budget + more.split_once(" additional objects for each ").and_then(|(a, r)| Some(count_of(a.rsplit(' ').next()?)? * level.saturating_sub(number(r.split_once("above ")?.1)?))).unwrap_or(0);
    let mut offers = by_block(&sp.id, &sp.description, level, by);
    if !sp.save.is_empty() && !t.contains("summon") {
        return None;
    }
    for read in [by_rating(&t), by_whether(&t, lib), by_forms(&t, lib), by_sizes(&sp.id, &sp.description, budget), by_change(&t, lib), by_statistics(&t, &sp.name, lib), by_name(&t, lib), by_appearing(&t, lib)] {
        if offers.is_empty() {
            offers = read;
        }
    }
    if offers.is_empty() {
        return None;
    }
    if let Some(n) = t.split_once("reasserts your control over up to ").and_then(|(_, r)| count_of(r.split(' ').next()?)) {
        offers.push(Offer { what: What::Keep(n), ..Default::default() });
    }
    higher(&mut offers, &sp.higher_levels, level, lib);
    let long = tidy(&sp.duration);
    let mut c = Calling { offers, within: number(&sp.range).unwrap_or(0), rounds: crate::spellfx::rounds(sp), concentration: sp.concentration, kept: long.starts_with("instantaneous") || long.contains("dispelled"), ..Default::default() };
    manner(&t, &mut c);
    Some(c)
}

/// What one power of an item calls.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ItemCall {
    pub name: String,
    pub calling: Calling,
    /// How often before the wait, and the days it takes.
    pub times: u32,
    pub wait: u32,
    pub bonus: bool,
}

/// "can't be used again until 5 days have passed", in days.
fn days(t: &str) -> u32 {
    // "it can't transform again until 36 hours have passed"
    if let Some(h) = t.split_once(" again until ").and_then(|(_, r)| r.split_once(" hours have passed")).and_then(|(h, _)| h.parse::<u32>().ok()) {
        return h.div_ceil(24);
    }
    let Some((_, r)) = ["can't be used again until ", "can't be used this way again until ", "can't be summoned again for ", "can't use it again until "].iter().find_map(|w| t.split_once(w)) else { return 0 };
    let first = r.split(' ').next().unwrap_or("");
    if r.contains(" day") && !r.starts_with("the next dawn") {
        count_of(first).unwrap_or(1)
    } else {
        1
    }
}

/// What an item calls, from the part of its text about this one ("Bronze
/// Griffon (Rare). ...") when it tells of several.
pub fn of_item(it: &Item, lib: &Library) -> Vec<ItemCall> {
    let t = tidy(&it.description);
    if it.calls.is_empty() && (!["summon", "transforms into a creature", "becomes a", "become a", "statistics of a", " appear within ", " appear in ", " appears within ", " appears in "].iter().any(|v| t.contains(v)) || ["gm rolls to determine", "dm rolls to determine"].iter().any(|v| t.contains(v))) {
        return Vec::new();
    }
    if !["use an action", "as an action", "use a bonus action", "as a bonus action"].iter().any(|v| t.contains(v)) {
        return Vec::new();
    }
    let own = tidy(&it.name);
    // the parts with a heading of their own, and whether it is this item's
    let head = |l: &str| l.split_once(". ").map(|(h, _)| tidy(h.split('(').next().unwrap_or(h)).trim().to_string()).filter(|h| !h.is_empty() && h.split(' ').count() <= 4 && l.starts_with(char::is_uppercase));
    let lines: Vec<&str> = it.description.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let mine = lines.iter().position(|l| head(l).is_some_and(|h| h.split(' ').all(|w| own.split(' ').any(|x| x == w))));
    let (shared, part): (String, Vec<&str>) = match mine {
        Some(i) => {
            let end = lines[i + 1..].iter().position(|l| head(l).is_some() && !l.starts_with(['*', '-', '>', '|'])).map_or(lines.len(), |n| i + 1 + n);
            let first = lines.iter().position(|l| head(l).is_some_and(|h| h.split(' ').count() <= 3 && !h.starts_with("this") && !h.starts_with("the"))).unwrap_or(i).min(i);
            (tidy(&lines[..first].join(" ")), lines[i..end].to_vec())
        }
        None => (t.clone(), lines.clone()),
    };
    // "* The goat of travail becomes a giant goat": each its own
    let bullets: Vec<&str> = part.iter().filter(|l| l.starts_with("* ")).copied().collect();
    let parts: Vec<String> = if bullets.is_empty() { vec![part.join("\n")] } else { bullets.iter().map(|l| l.trim_start_matches("* ").to_string()).collect() };
    let mut out: Vec<ItemCall> = Vec::new();
    for (n, p) in parts.iter().enumerate() {
        let pt = tidy(p);
        let mut c = Calling::default();
        // cast like a spell: its own way of coming and going
        if let Some((_, r)) = pt.split_once("as if you had cast the ") {
            let spell = r.split(" spell").next().unwrap_or("");
            if let Some(x) = lib.spells.values().find(|s| tidy(&s.name) == spell).and_then(|s| of_spell(s, s.level, &Numbers::default(), lib)) {
                c = Calling { offers: Vec::new(), ..x };
            }
        }
        let told: Vec<String> = it.calls.iter().filter(|id| lib.creatures.contains_key(*id)).cloned().collect();
        let gem: Vec<String> = p.lines().filter_map(|l| l.split_once(": ")).filter_map(|(_, w)| named(&w.to_lowercase(), lib).filter(|_| tidy(w).split(' ').all(|x| own.split(' ').any(|y| x == y)))).collect();
        let mut offers = by_die(p, &it.name, lib);
        if let (true, false) = (offers.is_empty(), gem.is_empty() || c.rounds.is_none()) {
            offers = vec![Offer { count: "1".into(), what: What::These(gem), ..Default::default() }];
        }
        if !told.is_empty() {
            offers = vec![Offer { count: "1".into(), what: What::These(told), ..Default::default() }];
        }
        for read in [by_own_block(&it.id, &pt, p), by_change(&pt, lib), by_statistics(&pt, &it.id, lib), by_name(&pt, lib), by_appearing(&pt, lib)] {
            if offers.is_empty() {
                offers = read;
            }
        }
        let Some(first) = offers.first().cloned() else { continue };
        // how many, by a table's row for this item: "Silver | 2d4 + 2 | None"
        if let Some(cells) = p.lines().filter(|l| l.contains(" | ")).map(|l| l.split_once(": ").map_or(l, |x| x.1).split(" | ").map(str::trim).collect::<Vec<_>>()).find(|c| c.len() > 1 && own.split(' ').any(|w| w == tidy(c[0])) && is_dice(c[1].split(' ').next().unwrap_or(""))) {
            offers[0].count = cells[1].into();
            offers[0].note = cells.get(2).filter(|r| !r.eq_ignore_ascii_case("none")).map(|r| format!("Needs: {r}")).unwrap_or_default();
        } else if pt.contains("one figurine or both") {
            offers.push(Offer { count: "2".into(), ..first });
        }
        let after = |w: &str| pt.split(w).skip(1).find_map(|r| crate::creature_actions::time_in(&format!("for {r}")));
        let time = after("for up to ").or_else(|| after("a maximum of ")).or_else(|| after("after ")).or_else(|| crate::creature_actions::time_in(&pt).filter(|_| !pt.contains("24 hours, ")));
        c.offers = offers;
        if c.rounds.is_none() {
            c.rounds = time.and_then(|d| crate::spellfx::rounds(&Spell { duration: d, ..Default::default() }));
            c.concentration = pt.contains("as long as you concentrate");
        }
        let all = format!("{shared} {pt}");
        c.within = ["within ", "throw it up to ", "up to "].iter().flat_map(|w| all.split(w).skip(1)).find_map(|r| number(r).filter(|n| r.trim_start_matches(|ch: char| ch.is_ascii_digit()).starts_with(" feet") && *n > 0)).unwrap_or(c.within);
        let spell_like = c.breaks_free;
        manner(&all, &mut c);
        c.breaks_free |= spell_like;
        c.no_attack |= pt.contains("can't attack");
        // gone at dawn: it stays until the night's rest
        if c.rounds.is_none() && (all.contains("vanishes at the next dawn") || all.contains("until the next dawn or until") || all.contains("disappears at the next dawn")) {
            c.rounds = Some(4800);
        }
        c.kept = c.rounds.is_none() && !c.concentration;
        let wait = days(&pt).max(if pt.contains("can't be") { 0 } else { days(&shared) });
        let times = pt.split_once("once ").filter(|(_, r)| r.contains("have been pulled")).and_then(|(_, r)| count_of(r.split(' ').next()?)).unwrap_or(1);
        let name = match parts.len() {
            1 => it.name.clone(),
            _ => p.split([',', '.']).next().and_then(|s| [" becomes", " can become"].iter().find_map(|w| s.split_once(w))).map(|(a, _)| a.trim_start_matches("The ").to_string()).map(|a| a[..1].to_uppercase() + &a[1..]).unwrap_or_else(|| format!("{} {}", it.name, n + 1)),
        };
        let bonus = all.contains("use a bonus action") && !all.contains("use an action");
        out.push(ItemCall { name, calling: c, times, wait, bonus });
    }
    out
}

// ------------------------------------------------------------------ choosing

/// The creatures an offer allows, lowest challenge first.
pub fn choices(what: &What, lib: &Library) -> Vec<BeastChoice> {
    let one = |c: &Creature| BeastChoice { id: c.id.clone(), name: c.name.clone(), cr: c.cr.clone(), book: lib.optional.get(&(Kind::Creature, c.id.clone())).cloned().unwrap_or_default() };
    match what {
        What::Any(kinds, cr) => {
            // (a swarm is many creatures, not one)
            let fits = |c: &&Creature| !c.hidden && !c.id.starts_with(MADE) && crate::features::cr_number(&c.cr) <= *cr && !c.kind.to_lowercase().contains("swarm") && !c.cr.trim().is_empty() && kinds.iter().any(|k| c.kind.to_lowercase().split(|x: char| !x.is_alphabetic()).any(|w| w == k));
            let mut v: Vec<&Creature> = lib.creatures.values().filter(fits).collect();
            v.sort_by(|a, b| crate::features::cr_number(&b.cr).total_cmp(&crate::features::cr_number(&a.cr)).then_with(|| a.name.cmp(&b.name)));
            v.into_iter().map(one).collect()
        }
        What::These(ids) => ids.iter().filter_map(|id| lib.creatures.get(id)).map(one).collect(),
        What::Table(_, rows) => rows.iter().filter_map(|r| lib.creatures.get(&r.2)).map(one).collect(),
        What::Made(list) => list.iter().map(one).collect(),
        What::Keep(_) => Vec::new(),
    }
}

impl Offer {
    /// "8 × beast, challenge 1/4 or lower".
    pub fn label(&self, lib: &Library) -> String {
        let n: Option<u32> = self.count.parse().ok();
        let count = n.map_or(self.count.clone(), |n| n.to_string());
        match &self.what {
            What::Any(kinds, cr) => {
                let cr = if *cr > 0.0 && *cr < 1.0 { format!("1/{}", (1.0 / cr).round()) } else { format!("{cr}") };
                let kinds = kinds.iter().map(|k| if k == "fey" { k.clone() } else { plural(n.unwrap_or(2), k) }).collect::<Vec<_>>().join(" or ");
                format!("{count} {kinds} of challenge {cr} or lower")
            }
            What::Table(die, _) => format!("{count}, by a d{die}"),
            What::Keep(k) => format!("Keep control of {k} you have"),
            What::These(_) | What::Made(_) => match &choices(&self.what, lib)[..] {
                [one] => format!("{count} × {}", one.name),
                _ => format!("{count}, in the form you choose"),
            },
        }
    }
}

impl Calling {
    /// "within 60 ft · about 1 h · can't attack".
    pub fn brief(&self) -> String {
        let mut out = Vec::new();
        if self.within > 0 {
            out.push(format!("within {} ft", self.within));
        }
        match self.rounds {
            _ if self.daily => out.push("obeys for a day, unless cast again".into()),
            Some(r) => out.push(format!("up to {}", crate::spellfx::time_left(r).trim_start_matches("about "))),
            None if self.kept => out.push("stays with you".into()),
            None => {}
        }
        if self.concentration {
            out.push(if self.breaks_free { "turns on you if you lose concentration".into() } else { "while you concentrate".into() });
        }
        if self.no_attack {
            out.push("can't attack".into());
        }
        if self.orders.is_some() {
            out.push("a bonus action to command".into());
        }
        if self.dm_runs {
            out.push("your DM runs it".into());
        }
        out.join(" · ")
    }

    pub fn view(&self, lib: &Library) -> CallView {
        let offers = self
            .offers
            .iter()
            .map(|o| OfferView { label: o.label(lib), count: if matches!(o.what, What::Keep(_)) { String::new() } else { o.count.clone() }, creatures: choices(&o.what, lib), die: if let What::Table(d, _) = &o.what { *d } else { 0 }, note: o.note.clone() })
            .collect();
        CallView { offers, brief: self.brief(), ..Default::default() }
    }
}
