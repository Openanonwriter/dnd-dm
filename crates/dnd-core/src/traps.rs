//! Traps and hazards as numbers the app can use: how to spot and disarm one,
//! and what it does when it goes off (an attack, or a saving throw against
//! damage and a condition). They come from packs (`traps.toml` or
//! `hazards.toml` files, any folder) and from the campaign (the DM's own).
//! On a map, a prop with `trap` set is one of them.
//!
//! Also the SRD's guide to how hard a trap hits for the party's level.

use crate::grid::Pos;
use crate::model::{CombatantKind, Prop};
use crate::{Rng, World};
use serde::{Deserialize, Serialize};

/// The files a pack keeps them in.
pub const FILES: [&str; 2] = ["traps.toml", "hazards.toml"];

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Trap {
    pub id: String,
    pub name: String,
    /// "mechanical", "magic" or "hazard".
    pub kind: String,
    /// "setback", "dangerous" or "deadly", when it says.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub danger: String,
    /// The prop it is on the map: "trap", "web", "slime", "mold".
    #[serde(skip_serializing_if = "String::is_empty")]
    pub look: String,
    /// What sets it off.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub trigger: String,
    /// The check that finds it ("Wisdom (Perception)") and its DC; 0 for
    /// one that needs no check.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub spot: String,
    #[serde(skip_serializing_if = "is_zero")]
    pub spot_dc: i32,
    /// How it is disarmed or got past, and the DC.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub disarm: String,
    #[serde(skip_serializing_if = "is_zero")]
    pub disarm_dc: i32,
    /// An attack's bonus to hit, for one that attacks.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attack: Option<i32>,
    /// The saving throw it asks for ("dex"), and its DC.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub save: String,
    #[serde(skip_serializing_if = "is_zero")]
    pub save_dc: i32,
    /// Dice: "2d10".
    #[serde(skip_serializing_if = "String::is_empty")]
    pub damage: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub damage_type: String,
    /// Damage of another kind that comes with it, a flat amount ("1 piercing":
    /// the needle itself); it lands whenever the trap's damage does.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub plus: String,
    /// Half damage on a successful save.
    #[serde(skip_serializing_if = "is_false")]
    pub half: bool,
    /// The damage lands whatever the save: the save only keeps the
    /// condition off (a poison needle).
    #[serde(skip_serializing_if = "is_false")]
    pub always: bool,
    /// A condition on a hit or a failed save ("restrained", "poisoned").
    #[serde(skip_serializing_if = "String::is_empty")]
    pub condition: String,
    /// How far it reaches: "a 10-foot square", "the pit".
    #[serde(skip_serializing_if = "String::is_empty")]
    pub area: String,
    /// The levels it suits: "1-4", "5-10", "11-16" or "17-20".
    #[serde(skip_serializing_if = "String::is_empty")]
    pub levels: String,
    /// Attacks it makes on each target, each with its own damage (0 or 1: one).
    #[serde(skip_serializing_if = "is_zero_u")]
    pub attacks: u32,
    /// A disarm check with this total or lower sets it off (0: a failed
    /// check does no harm, unless `disarm` says otherwise).
    #[serde(skip_serializing_if = "is_zero")]
    pub misfire: i32,
    /// What follows a hit or a failed save, in words: "Its speed is 0 until
    /// it, or someone beside it, makes a DC 15 Strength check."
    #[serde(skip_serializing_if = "String::is_empty")]
    pub after: String,
    /// A complex trap's initiative counts: 20, 10, or both. It acts
    /// after the creatures on the same count. Empty for a simple trap.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub initiative: Vec<i32>,
    /// A complex trap's parts: what it does on its turns, how it changes,
    /// what it does all the time, and how each is defeated.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub elements: Vec<Element>,
    /// Experience for overcoming a complex trap (disabling it, or living
    /// through it).
    #[serde(skip_serializing_if = "is_zero_u")]
    pub xp: u32,
    pub description: String,
}

/// One part of a complex trap.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Element {
    pub name: String,
    /// "active" (acts on the trap's turn), "dynamic" (changes as it runs)
    /// or "constant" (hits whoever ends a turn in its area).
    pub kind: String,
    /// The count an active element acts on.
    #[serde(skip_serializing_if = "is_zero")]
    pub initiative: i32,
    /// What it does, in words.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attack: Option<i32>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub save: String,
    #[serde(skip_serializing_if = "is_zero")]
    pub save_dc: i32,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub damage: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub damage_type: String,
    /// Damage of another kind that comes with it, a flat amount ("1 piercing":
    /// the needle itself); it lands whenever the trap's damage does.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub plus: String,
    #[serde(skip_serializing_if = "is_false")]
    pub half: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub condition: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub area: String,
    /// How it is defeated, in words, and the successes that takes (0: it
    /// can't be, or isn't counted).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub counter: String,
    #[serde(skip_serializing_if = "is_zero_u")]
    pub successes: u32,
}

fn is_zero_u(v: &u32) -> bool {
    *v == 0
}

fn is_zero(v: &i32) -> bool {
    *v == 0
}
fn is_false(v: &bool) -> bool {
    !*v
}

#[derive(Debug, Clone, Default, Deserialize)]
struct File {
    #[serde(default)]
    traps: Vec<Trap>,
}

/// The traps in a `traps.toml` or `hazards.toml`.
pub fn parse(text: &str) -> anyhow::Result<Vec<Trap>> {
    let f: File = toml::from_str(text)?;
    for t in &f.traps {
        anyhow::ensure!(!t.id.trim().is_empty(), "a trap has no id ({})", t.name);
    }
    Ok(f.traps)
}

pub const DANGERS: [&str; 3] = ["setback", "dangerous", "deadly"];

/// What the SRD suggests for a trap of a danger at a character level: the
/// save DC and attack bonus ranges, and its damage.
pub fn danger_numbers(danger: &str, level: u32) -> ((i32, i32), (i32, i32), &'static str) {
    // a "moderate" threat (another book's word) reads as a setback
    let col = DANGERS.iter().position(|d| d.eq_ignore_ascii_case(danger.trim())).unwrap_or(0);
    let row = match level {
        0..=4 => 0,
        5..=10 => 1,
        11..=16 => 2,
        _ => 3,
    };
    const DC: [(i32, i32); 3] = [(10, 11), (12, 15), (16, 20)];
    const ATTACK: [(i32, i32); 3] = [(3, 5), (6, 8), (9, 12)];
    const DAMAGE: [[&str; 3]; 4] = [["1d10", "2d10", "4d10"], ["2d10", "4d10", "10d10"], ["4d10", "10d10", "18d10"], ["10d10", "18d10", "24d10"]];
    (DC[col], ATTACK[col], DAMAGE[row][col])
}

impl Trap {
    /// One line on what it does: "+8 to hit, 2d10 piercing" or "DC 13 Dex
    /// save, 4d10 fire, half on a success".
    pub fn effect(&self) -> String {
        let mut parts = Vec::new();
        if let Some(a) = self.attack {
            parts.push(if self.attacks > 1 { format!("{} attacks at {a:+} to hit", self.attacks) } else { format!("{a:+} to hit") });
        }
        if !self.save.is_empty() {
            parts.push(format!("DC {} {} save", self.save_dc, ability_name(&self.save)));
        }
        if !self.damage.is_empty() {
            parts.push(format!("{} {}", self.damage, self.damage_type).trim().to_string());
        }
        if self.half && !self.save.is_empty() {
            parts.push("half on a success".into());
        }
        if self.always && !self.save.is_empty() {
            parts.push("damage either way".into());
        }
        if !self.condition.is_empty() {
            parts.push(self.condition.clone());
        }
        parts.join(", ")
    }

    /// A complex trap: it takes turns and has elements.
    pub fn is_complex(&self) -> bool {
        !self.initiative.is_empty() || !self.elements.is_empty()
    }

    /// An element as a trap of its own, to spring on the map like a simple one.
    pub fn element_trap(&self, i: usize) -> Option<Trap> {
        let e = self.elements.get(i)?;
        Some(Trap {
            id: self.id.clone(),
            name: format!("{}: {}", self.name, e.name),
            kind: self.kind.clone(),
            attack: e.attack,
            save: e.save.clone(),
            save_dc: e.save_dc,
            damage: e.damage.clone(),
            damage_type: e.damage_type.clone(),
            plus: e.plus.clone(),
            half: e.half,
            condition: e.condition.clone(),
            area: e.area.clone(),
            description: e.text.clone(),
            ..Default::default()
        })
    }

    /// The active elements that act on an initiative count (one with no
    /// count of its own acts on the trap's first).
    pub fn acting_on(&self, count: i32) -> Vec<&Element> {
        self.elements.iter().filter(|e| e.kind == "active" && (e.initiative == count || (e.initiative == 0 && self.initiative.first() == Some(&count)))).collect()
    }

    /// Something to roll or save against: it can be sprung.
    pub fn can_spring(&self) -> bool {
        self.attack.is_some() || !self.save.is_empty() || !self.damage.is_empty()
    }

    /// The prop kind it is drawn as.
    pub fn prop_kind(&self) -> &str {
        if self.look.is_empty() {
            "trap"
        } else {
            &self.look
        }
    }
}

pub fn ability_name(a: &str) -> &'static str {
    match a.trim().to_lowercase().get(..3).unwrap_or("") {
        "str" => "Strength",
        "dex" => "Dexterity",
        "con" => "Constitution",
        "int" => "Intelligence",
        "wis" => "Wisdom",
        "cha" => "Charisma",
        _ => "",
    }
}

/// The three-letter key of an ability ("Dexterity" -> "dex").
pub fn ability_key(a: &str) -> String {
    a.trim().to_lowercase().chars().take(3).collect()
}

/// Squares between two places on the grid (diagonals count as one).
pub fn squares(a: (f32, f32), b: Pos) -> i32 {
    let (ax, ay) = (a.0.floor() as i32, a.1.floor() as i32);
    (ax - b.x).abs().max((ay - b.y).abs())
}

/// What one target got from a trap going off.
#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    /// The combatant.
    pub id: String,
    pub name: String,
    /// The character, for asking their player for the save.
    pub character: Option<String>,
    /// The d20 and the total: the attack against it, or its save. None for
    /// a save its player is asked to make.
    pub roll: Option<(u32, i32)>,
    /// What it is checked against: AC for an attack, the DC for a save.
    pub against: i32,
    /// Hit (attack) or failed the save (save). Unknown until a player's
    /// save comes in.
    pub hurt: Option<bool>,
    /// Its own damage, for the second or a later attack of a trap that
    /// makes several; else the trap's one roll.
    pub damage: Option<i32>,
}

/// A trap going off.
#[derive(Debug, Clone, PartialEq)]
pub struct Sprung {
    pub damage: i32,
    pub dice: Vec<u32>,
    pub hits: Vec<Hit>,
}

impl Sprung {
    /// The damage a target takes: all on a hit or failed save, half (rounded
    /// down) on a made save for one that halves, else none.
    pub fn damage_for(&self, trap: &Trap, hurt: bool) -> i32 {
        if hurt || trap.always {
            self.damage
        } else if trap.half && !trap.save.is_empty() {
            self.damage / 2
        } else {
            0
        }
    }

    /// The same for one target: its own damage, if its attack rolled some.
    pub fn damage_for_hit(&self, trap: &Trap, hit: &Hit, hurt: bool) -> i32 {
        match hit.damage {
            Some(d) if hurt || trap.always => d,
            Some(d) if trap.half && !trap.save.is_empty() => d / 2,
            Some(_) => 0,
            None => self.damage_for(trap, hurt),
        }
    }
}

impl World {
    /// Put a complex trap in the encounter: a turn on each of its initiative
    /// counts, after the creatures on the same count, with what acts then in
    /// its notes. Returns false when it is already there or isn't complex.
    pub fn add_complex_trap(&mut self, trap: &Trap) -> bool {
        if trap.initiative.is_empty() || self.campaign.encounter.combatants.iter().any(|c| c.trap == trap.id) {
            return false;
        }
        let constant: Vec<String> = trap.elements.iter().filter(|e| e.kind == "constant").map(|e| e.name.clone()).collect();
        let current = self.campaign.encounter.current().map(|c| c.id.clone());
        for &count in &trap.initiative {
            let acting: Vec<String> = trap.acting_on(count).iter().map(|e| e.name.clone()).collect();
            let mut notes = if acting.is_empty() { String::new() } else { format!("Acts: {}.", acting.join(", ")) };
            if !constant.is_empty() {
                notes.push_str(&format!(" At the end of each creature's turn: {}.", constant.join(", ")));
            }
            let name = if trap.initiative.len() > 1 { format!("{} ({count})", trap.name) } else { trap.name.clone() };
            self.campaign.encounter.combatants.push(crate::model::Combatant { id: format!("trap_{}_{count}", trap.id), name, initiative: count, hp: 1, hp_max: 1, visible: true, notes: notes.trim().to_string(), trap: trap.id.clone(), ..Default::default() });
        }
        if self.campaign.encounter.active {
            // keep the turn where it was
            self.campaign.encounter.sort_by_initiative();
            if let Some(i) = current.and_then(|id| self.campaign.encounter.combatants.iter().position(|c| c.id == id)) {
                self.campaign.encounter.turn = i;
            }
        }
        self.touch();
        true
    }

    /// Successes so far against a complex trap's element (kept on its turn
    /// in the encounter), and the change by `by`.
    pub fn trap_progress(&mut self, trap: &str, element: &str, by: i32) -> Option<u32> {
        let c = self.campaign.encounter.combatants.iter_mut().find(|c| c.trap == trap)?;
        let key = format!("counter:{element}");
        let n = c.uses.get(&key).copied().unwrap_or(0) as i32 + by;
        c.uses.insert(key, n.max(0) as u32);
        Some(n.max(0) as u32)
    }
    /// The trap a prop is: the campaign's own first, then the library's.
    pub fn trap(&self, id: &str) -> Option<&Trap> {
        self.campaign.traps.iter().find(|t| t.id == id).or_else(|| self.library.traps.get(id))
    }

    /// Every trap and hazard: the library's, then the campaign's own (which
    /// win over the library's of the same id).
    pub fn all_traps(&self) -> Vec<&Trap> {
        let mut out: Vec<&Trap> = self.library.traps.values().filter(|t| !self.campaign.traps.iter().any(|o| o.id == t.id)).collect();
        out.extend(self.campaign.traps.iter());
        out
    }

    /// The characters on the map near a prop (within `reach` squares), with
    /// their passive Perception: who notices it, against its DC.
    pub fn who_notices(&self, prop: &Prop, reach: i32) -> Vec<(String, i32, bool)> {
        let dc = self.trap(&prop.trap).map(|t| t.spot_dc).unwrap_or(0);
        let mut out = Vec::new();
        for c in &self.campaign.encounter.combatants {
            let (Some(pos), CombatantKind::Pc { id }) = (c.pos, &c.kind) else { continue };
            if squares((prop.x, prop.y), pos) > reach {
                continue;
            }
            let passive = self.sheet(id).map(|s| s.passive_perception).unwrap_or(10);
            out.push((c.name.clone(), passive, passive >= dc));
        }
        out
    }

    /// The trap goes off on these combatants: one damage roll for all, and
    /// an attack against each or each one's save. Creatures' saves are
    /// rolled; characters' are left for their players ([`Self::ask_trap_saves`]),
    /// unless a condition fails it outright.
    pub fn spring_trap(&self, trap: &Trap, targets: &[String], rng: &mut Rng) -> Sprung {
        let (dice, damage) = roll_damage(&trap.damage, rng);
        let mut hits = Vec::new();
        for id in targets {
            let Some(c) = self.campaign.encounter.find(id) else { continue };
            let character = match &c.kind {
                CombatantKind::Pc { id } => Some(id.clone()),
                _ => None,
            };
            let hit = if let Some(bonus) = trap.attack {
                // one attack, or several: each after the first rolls its own damage
                for n in 0..trap.attacks.max(1) {
                    let d = rng.roll_die(20);
                    let total = d as i32 + bonus;
                    let hurt = d == 20 || (d != 1 && total >= c.ac);
                    let damage = (n > 0).then(|| roll_damage(&trap.damage, rng).1);
                    hits.push(Hit { id: id.clone(), name: c.name.clone(), character: character.clone(), roll: Some((d, total)), against: c.ac, hurt: Some(hurt), damage });
                }
                continue;
            } else if trap.save.is_empty() {
                // nothing to dodge: a fall
                Hit { id: id.clone(), name: c.name.clone(), character, roll: None, against: 0, hurt: Some(true), damage: None }
            } else {
                let roll = format!("save:{}", ability_key(&trap.save));
                let text = format!("{} {}", trap.condition, trap.description);
                let o = self.combatant_odds(id, &crate::odds::Call { roll: &roll, known: true, damage_type: &trap.damage_type, text: &text, ..Default::default() });
                if o.auto_fail.is_some() {
                    Hit { id: id.clone(), name: c.name.clone(), character, roll: None, against: trap.save_dc, hurt: Some(true), damage: None }
                } else if character.is_some() {
                    Hit { id: id.clone(), name: c.name.clone(), character, roll: None, against: trap.save_dc, hurt: None, damage: None }
                } else {
                    let (a, b) = (rng.roll_die(20), rng.roll_die(20));
                    let d = match o.mode {
                        crate::play::RollMode::Normal => a,
                        crate::play::RollMode::Advantage => a.max(b),
                        crate::play::RollMode::Disadvantage => a.min(b),
                    };
                    let total = d as i32 + self.save_bonus(id, &ability_key(&trap.save));
                    Hit { id: id.clone(), name: c.name.clone(), character, roll: Some((d, total)), against: trap.save_dc, hurt: Some(total < trap.save_dc), damage: None }
                }
            };
            hits.push(hit);
        }
        Sprung { damage, dice, hits }
    }

    /// Damage and the condition for one target of a sprung trap. Returns a
    /// line for the log.
    pub fn trap_hurts(&mut self, trap: &Trap, sprung: &Sprung, hit: &Hit, hurt: bool) -> String {
        let amount = sprung.damage_for_hit(trap, hit, hurt);
        let mut line = format!("{}: {}", trap.name, hit.name);
        if amount > 0 {
            let (lost, note) = self.deal_damage(&hit.id, amount, &trap.damage_type);
            line.push_str(format!(" takes {lost} {}{note}", trap.damage_type).trim_end());
            if let Some((n, kind)) = trap.plus.trim().split_once(' ').and_then(|(n, k)| Some((n.parse::<i32>().ok()?, k))) {
                let (lost, note) = self.deal_damage(&hit.id, n, kind);
                line.push_str(format!(" and {lost} {kind}{note}").trim_end());
            }
        } else {
            line.push_str(" takes no damage");
        }
        if hurt && !trap.condition.is_empty() && self.add_condition(&hit.id, &trap.condition) {
            line.push_str(&format!(", {}", trap.condition.trim().to_lowercase()));
        }
        line
    }

    /// Ask the players of the characters a sprung trap waits on for their
    /// saves: each one's damage and condition land when they roll. The ask
    /// for each hit, by its place in `sprung.hits`.
    pub fn ask_trap_saves(&mut self, trap: &Trap, sprung: &Sprung) -> Vec<Option<u64>> {
        let roll = format!("save:{}", ability_key(&trap.save));
        let text = format!("{} {}", trap.condition, trap.description);
        let mut out = Vec::new();
        for h in &sprung.hits {
            let asked = match (&h.character, h.hurt) {
                (Some(pc), None) => {
                    // Evasion: none on a made Dexterity save, half on a failed one
                    let (fail_damage, save_damage) = self.evade(&h.id, &ability_key(&trap.save), sprung.damage_for_hit(trap, h, true), sprung.damage_for_hit(trap, h, false));
                    let effect = crate::asks::AskEffect {
                        combatant: h.id.clone(),
                        source: trap.name.clone(),
                        kind: "save".into(),
                        fail_damage,
                        save_damage,
                        damage_type: trap.damage_type.clone(),
                        condition: trap.condition.trim().to_lowercase(),
                        apply: true,
                        magical: false,
                        ..Default::default()
                    };
                    let call = crate::odds::Call { roll: &roll, known: true, damage_type: &trap.damage_type, text: &text, ..Default::default() };
                    self.ask_for(pc, &roll, Some(trap.save_dc), &call, effect)
                }
                _ => None,
            };
            out.push(asked);
        }
        out
    }
}

/// Damage dice like "2d10" or "4d10 + 2": the dice and the total.
pub fn roll_damage(dice: &str, rng: &mut Rng) -> (Vec<u32>, i32) {
    let s: String = dice.chars().filter(|c| !c.is_whitespace()).collect();
    if s.is_empty() {
        return (Vec::new(), 0);
    }
    let (d, plus) = match s.split_once('+') {
        Some((d, p)) => (d, p.parse::<i32>().unwrap_or(0)),
        None => (s.as_str(), 0),
    };
    match d.split_once('d') {
        Some((n, sides)) => {
            let n: u32 = if n.is_empty() { 1 } else { n.parse().unwrap_or(1) };
            let sides: u32 = sides.parse().unwrap_or(0);
            let rolled = rng.roll_dice(n, sides);
            let total = rolled.iter().sum::<u32>() as i32 + plus;
            (rolled, total)
        }
        None => (Vec::new(), d.parse::<i32>().unwrap_or(0) + plus),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Combatant, CombatantKind};

    // made-up hazards: not any book's
    const FILE: &str = r#"
[[traps]]
id = "sticky_floor"
name = "Sticky Floor"
kind = "hazard"
look = "slime"
spot = "Wisdom (Perception)"
spot_dc = 13
save = "dex"
save_dc = 12
damage = "2d6"
damage_type = "acid"
half = true
condition = "restrained"
description = "Glue."

[[traps]]
id = "spring_spear"
name = "Spring Spear"
kind = "mechanical"
attack = 30
damage = "1d6"
damage_type = "piercing"
"#;

    fn world() -> World {
        let mut w = World::new(Vec::new());
        for t in parse(FILE).unwrap() {
            w.library.traps.insert(t.id.clone(), t);
        }
        let mut ogre = Combatant { id: "o".into(), name: "Ogre".into(), hp: 50, hp_max: 50, ac: 11, pos: Some(Pos::new(2, 2)), kind: CombatantKind::Custom, ..Default::default() };
        ogre.ac = 11;
        w.campaign.encounter.combatants.push(ogre);
        w
    }

    #[test]
    fn the_srd_guide_by_danger_and_level() {
        assert_eq!(danger_numbers("setback", 1), ((10, 11), (3, 5), "1d10"));
        assert_eq!(danger_numbers("Deadly", 12), ((16, 20), (9, 12), "18d10"));
        assert_eq!(danger_numbers("dangerous", 20).2, "18d10");
    }

    #[test]
    fn a_trap_says_what_it_does() {
        let w = world();
        let t = w.trap("sticky_floor").unwrap();
        assert_eq!(t.effect(), "DC 12 Dexterity save, 2d6 acid, half on a success, restrained");
        assert_eq!(t.prop_kind(), "slime");
        assert_eq!(w.trap("spring_spear").unwrap().effect(), "+30 to hit, 1d6 piercing");
        assert_eq!(w.all_traps().len(), 2);
    }

    #[test]
    fn an_attack_hits_and_a_save_halves() {
        let mut w = world();
        let mut rng = Rng::seeded(4);
        let spear = w.trap("spring_spear").unwrap().clone();
        let s = w.spring_trap(&spear, &["o".into()], &mut rng);
        let h = &s.hits[0];
        assert_eq!(h.against, 11);
        // +30 can't miss but on a 1
        assert_eq!(h.hurt, Some(h.roll.unwrap().0 != 1));
        let floor = w.trap("sticky_floor").unwrap().clone();
        let s = w.spring_trap(&floor, &["o".into()], &mut rng);
        assert!(s.hits[0].roll.is_some(), "a creature's save is rolled");
        assert_eq!(s.damage_for(&floor, false), s.damage / 2);
        let line = w.trap_hurts(&floor, &s, &s.hits[0].clone(), true);
        let ogre = w.campaign.encounter.find("o").unwrap();
        assert_eq!(ogre.hp, 50 - s.damage);
        assert!(ogre.conditions.contains(&"restrained".to_string()), "{line}");
    }

    #[test]
    fn a_characters_save_waits_for_the_player() {
        let mut w = world();
        w.campaign.encounter.combatants.push(Combatant { id: "c".into(), name: "Mira".into(), hp: 10, hp_max: 10, kind: CombatantKind::Pc { id: "mira".into() }, pos: Some(Pos::new(3, 3)), ..Default::default() });
        let floor = w.trap("sticky_floor").unwrap().clone();
        let s = w.spring_trap(&floor, &["c".into()], &mut Rng::seeded(1));
        assert_eq!((s.hits[0].roll, s.hits[0].hurt, s.hits[0].character.as_deref()), (None, None, Some("mira")));
        // the player rolls it, and the damage and condition land then
        w.campaign.characters.push(crate::Character::new("mira", "Mira"));
        let asked = w.ask_trap_saves(&floor, &s);
        let id = asked[0].expect("asked");
        assert_eq!(w.asks_for("mira")[0].source, floor.name);
        let r = w.with_dice(&[1], |w| w.answer_ask("mira", id)).unwrap().unwrap();
        let mira = w.campaign.encounter.find("c").unwrap();
        assert_eq!(mira.hp, (10 - s.damage).max(0), "{}", r.text);
        assert!(mira.conditions.contains(&"restrained".to_string()) && r.text.contains("fails the save"), "{}", r.text);
        // paralyzed, it fails without a roll
        w.campaign.encounter.find_mut("c").unwrap().conditions = vec!["paralyzed".into()];
        let s = w.spring_trap(&floor, &["c".into()], &mut Rng::seeded(1));
        assert_eq!((s.hits[0].roll, s.hits[0].hurt), (None, Some(true)));
        assert_eq!(w.ask_trap_saves(&floor, &s), vec![None]);
        // who notices: a character with no sheet counts passive 10
        let prop = Prop { kind: "slime".into(), x: 2.5, y: 2.5, trap: "sticky_floor".into(), ..Default::default() };
        assert_eq!(w.who_notices(&prop, 1), vec![("Mira".to_string(), 10, false)]);
        assert!(w.who_notices(&prop, 0).is_empty());
    }

    #[test]
    fn two_attacks_each_roll_their_own_damage() {
        let w = world();
        let twin = Trap { id: "twin".into(), name: "Twin Darts".into(), attack: Some(30), attacks: 2, damage: "1d6".into(), damage_type: "piercing".into(), ..Default::default() };
        assert_eq!(twin.effect(), "2 attacks at +30 to hit, 1d6 piercing");
        let s = w.spring_trap(&twin, &["o".into()], &mut Rng::seeded(9));
        assert_eq!(s.hits.len(), 2);
        assert_eq!(s.hits[0].damage, None);
        let second = s.hits[1].damage.unwrap();
        assert!((1..=6).contains(&second));
        assert_eq!(s.damage_for_hit(&twin, &s.hits[1], true), second);
        assert_eq!(s.damage_for_hit(&twin, &s.hits[1], false), 0);
    }

    // a made-up complex trap
    const COMPLEX: &str = r#"
[[traps]]
id = "clock_hall"
name = "Clock Hall"
kind = "mechanical"
danger = "moderate"
levels = "1-4"
initiative = [20, 10]
xp = 123
[[traps.elements]]
name = "Pendulums"
kind = "active"
initiative = 20
attack = 4
damage = "1d8"
damage_type = "bludgeoning"
counter = "Jam the gears with thieves' tools."
successes = 3
[[traps.elements]]
name = "Falling cogs"
kind = "active"
initiative = 10
save = "dex"
save_dc = 11
damage = "1d6"
half = true
[[traps.elements]]
name = "Grinding floor"
kind = "constant"
text = "Whoever ends a turn on it takes 1d4."
"#;

    #[test]
    fn a_complex_trap_takes_its_turns_after_the_creatures() {
        let mut w = world();
        let t = parse(COMPLEX).unwrap().remove(0);
        assert!(t.is_complex() && !w.trap("sticky_floor").unwrap().is_complex());
        assert_eq!(t.acting_on(20).len(), 1);
        assert_eq!(t.acting_on(10)[0].name, "Falling cogs");
        assert_eq!(danger_numbers(&t.danger, 1), danger_numbers("setback", 1));
        let cogs = t.element_trap(1).unwrap();
        assert_eq!(cogs.effect(), "DC 11 Dexterity save, 1d6, half on a success");
        // an ogre on 20: the trap's 20 comes after it
        w.campaign.encounter.combatants[0].initiative = 20;
        w.campaign.encounter.combatants[0].name = "Zed the ogre".into();
        w.campaign.encounter.start();
        assert!(w.add_complex_trap(&t));
        assert!(!w.add_complex_trap(&t), "only once");
        let order: Vec<&str> = w.campaign.encounter.combatants.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(order, ["Zed the ogre", "Clock Hall (20)", "Clock Hall (10)"]);
        assert_eq!(w.campaign.encounter.turn, 0, "still the ogre's turn");
        assert!(w.campaign.encounter.combatants[1].notes.contains("Pendulums") && w.campaign.encounter.combatants[1].notes.contains("Grinding floor"));
        assert_eq!(w.trap_progress("clock_hall", "Pendulums", 1), Some(1));
        assert_eq!(w.trap_progress("clock_hall", "Pendulums", -5), Some(0));
        assert_eq!(w.trap_progress("nothing", "Pendulums", 1), None);
    }

    #[test]
    fn damage_dice() {
        let mut rng = Rng::seeded(2);
        let (d, t) = roll_damage("4d10 + 2", &mut rng);
        assert_eq!(d.len(), 4);
        assert_eq!(t, d.iter().sum::<u32>() as i32 + 2);
        assert_eq!(roll_damage("", &mut rng).1, 0);
        assert_eq!(squares((2.5, 2.5), Pos::new(4, 1)), 2);
    }

    #[test]
    fn a_pack_brings_its_hazards() {
        let dir = std::env::temp_dir().join(format!("dnd_traps_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("pack.toml"), "name = \"Test\"\n").unwrap();
        std::fs::write(dir.join(FILES[1]), FILE).unwrap();
        let lib = crate::Library::load_packs(std::slice::from_ref(&dir));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(lib.warnings.is_empty(), "{:?}", lib.warnings);
        assert_eq!(lib.traps.len(), 2);
    }
}
