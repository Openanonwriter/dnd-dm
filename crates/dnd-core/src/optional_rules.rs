//! A book's optional rules that the app can apply, each a campaign setting
//! the DM turns on: rest variants (how long a rest takes), an initiative
//! score instead of a roll, a save after massive damage, and flanking. Their
//! numbers come from a book's `optional_rules.toml`, so with no such file
//! the settings aren't offered. What each rule says is the book's to tell:
//! the rules to read sit on the Rules tab.

use crate::grid::Pos;
use crate::model::{Combatant, CombatantKind};
use crate::World;
use serde::{Deserialize, Serialize};

pub const FILE: &str = "optional_rules.toml";

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct OptionalRules {
    /// Other lengths of rest; the campaign picks one by id (none: the usual).
    pub rests: Vec<RestVariant>,
    pub initiative_score: Option<InitiativeScore>,
    pub massive_damage: Option<MassiveDamage>,
    pub flanking: Option<Flanking>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct RestVariant {
    pub id: String,
    pub name: String,
    /// How long each rest takes, as said: "2 hours", "3 days".
    pub short: String,
    pub long: String,
    /// Days a long rest moves the calendar on (0: less than a day).
    pub long_days: u32,
    /// What else changes, in a line.
    pub note: String,
    pub page: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct InitiativeScore {
    pub name: String,
    /// The score is this plus the creature's initiative bonus.
    pub base: i32,
    pub page: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct MassiveDamage {
    pub name: String,
    /// Damage from one source of at least this part of the hit point
    /// maximum, in percent, calls for the save.
    pub percent: u32,
    pub dc: i32,
    /// The save's ability: "con".
    pub save: String,
    /// The extra (a table) rolled on a failed save.
    pub table: String,
    pub page: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Flanking {
    pub name: String,
    /// What flanking gives, in a line ("advantage on melee attacks").
    pub gives: String,
    pub page: String,
}

impl OptionalRules {
    pub fn parse(text: &str) -> anyhow::Result<Self> {
        Ok(toml::from_str(text)?)
    }

    /// Another book's rules join these: its rest variants, and the rules
    /// these don't have yet.
    pub fn add(&mut self, other: OptionalRules) {
        for r in other.rests {
            self.rests.retain(|x| x.id != r.id);
            self.rests.push(r);
        }
        self.initiative_score = self.initiative_score.take().or(other.initiative_score);
        self.massive_damage = self.massive_damage.take().or(other.massive_damage);
        self.flanking = self.flanking.take().or(other.flanking);
    }

    pub fn is_empty(&self) -> bool {
        self.rests.is_empty() && self.initiative_score.is_none() && self.massive_damage.is_none() && self.flanking.is_none()
    }

    pub fn rest(&self, id: &str) -> Option<&RestVariant> {
        (!id.is_empty()).then(|| self.rests.iter().find(|r| r.id == id)).flatten()
    }
}

/// The side a combatant fights on: the player characters and what they
/// called, or everyone else.
pub(crate) fn side(c: &Combatant) -> u8 {
    if c.with_party() { 0 } else { 1 }
}

/// Can't flank: down, or a condition that stops it acting or seeing.
pub(crate) fn out_of_it(c: &Combatant) -> bool {
    c.hp <= 0 || !c.trap.is_empty() || c.conditions.iter().any(|x| matches!(x.as_str(), "incapacitated" | "paralyzed" | "petrified" | "stunned" | "unconscious" | "blinded" | "dead"))
}

/// Does the line between the centres of squares `a` and `b` pass through
/// opposite sides (or corners) of the space `t` (squares `x0..=x1`,
/// `y0..=y1`)? Both must be beside it.
fn opposite(a: Pos, b: Pos, t: (i32, i32, i32, i32)) -> bool {
    let (x0, y0, x1, y1) = (t.0 as f64, t.1 as f64, t.2 as f64 + 1.0, t.3 as f64 + 1.0);
    let (ax, ay) = (a.x as f64 + 0.5, a.y as f64 + 0.5);
    let (dx, dy) = (b.x as f64 + 0.5 - ax, b.y as f64 + 0.5 - ay);
    // where the line enters and leaves the space (Liang-Barsky)
    let (mut t0, mut t1) = (0.0f64, 1.0f64);
    let (mut enter, mut leave) = ([false; 4], [false; 4]);
    // the four sides: left, right, top, bottom
    for (side, p, q) in [(0, -dx, ax - x0), (1, dx, x1 - ax), (2, -dy, ay - y0), (3, dy, y1 - ay)] {
        if p == 0.0 {
            if q < 0.0 {
                return false;
            }
            continue;
        }
        let r = q / p;
        if p < 0.0 {
            if r > t0 + 1e-9 {
                t0 = r;
                enter = [false; 4];
            }
            if (r - t0).abs() < 1e-9 {
                enter[side] = true;
            }
        } else {
            if r < t1 - 1e-9 {
                t1 = r;
                leave = [false; 4];
            }
            if (r - t1).abs() < 1e-9 {
                leave[side] = true;
            }
        }
    }
    if t0 > t1 {
        return false;
    }
    (enter[0] && leave[1]) || (enter[1] && leave[0]) || (enter[2] && leave[3]) || (enter[3] && leave[2])
}

impl World {
    /// The rest the campaign uses, when not the usual one.
    pub fn rest_variant(&self) -> Option<&RestVariant> {
        self.library.optional_rules.rest(&self.campaign.settings.rest_variant)
    }

    /// After the party's long rest: a rest variant that takes days moves the
    /// calendar on (when the campaign has one) and counts the days for property
    /// upkeep. The days, if any.
    pub fn rest_days(&mut self) -> u32 {
        let days = self.rest_variant().map(|v| v.long_days).unwrap_or(0);
        if days == 0 {
            return 0;
        }
        // the calendar, and property upkeep, as for days of downtime
        self.days_pass(days);
        self.touch();
        days
    }

    /// The initiative score rule, when the campaign uses it.
    pub fn initiative_score(&self) -> Option<&InitiativeScore> {
        self.library.optional_rules.initiative_score.as_ref().filter(|_| self.campaign.settings.initiative_score)
    }

    /// The massive damage rule, when the campaign uses it.
    pub fn massive_damage(&self) -> Option<&MassiveDamage> {
        self.library.optional_rules.massive_damage.as_ref().filter(|_| self.campaign.settings.massive_damage)
    }

    /// The flanking rule, when the campaign uses it.
    pub fn flanking(&self) -> Option<&Flanking> {
        self.library.optional_rules.flanking.as_ref().filter(|_| self.campaign.settings.flanking)
    }

    /// After `amount` damage from one source: if it is massive, the
    /// combatant owes the save (marked on it) and the note says so.
    pub fn check_massive_damage(&mut self, id: &str, amount: i32) -> Option<String> {
        let m = self.massive_damage()?.clone();
        let c = self.campaign.encounter.find_mut(id)?;
        if amount <= 0 || c.hp <= 0 || c.hp_max <= 0 || (amount as i64) * 100 < (m.percent as i64) * (c.hp_max as i64) {
            return None;
        }
        c.shock = true;
        let pc = match &c.kind {
            CombatantKind::Pc { id } => Some(id.clone()),
            _ => None,
        };
        let mut note = format!("{}: massive damage, a DC {} {} save or roll on {}", c.name, m.dc, m.save.to_uppercase(), self.library.extras.get(&m.table).map(|x| x.name.as_str()).unwrap_or("the table"));
        // a character's save is their player's to roll
        if let Some(pc) = pc {
            let effect = crate::asks::AskEffect { combatant: id.into(), source: m.name.clone(), kind: "massive".into(), ..Default::default() };
            let call = crate::odds::Call { roll: &format!("save:{}", m.save), known: true, ..Default::default() };
            match self.ask_for(&pc, &format!("save:{}", m.save), Some(m.dc), &call, effect) {
                Some(_) => note.push_str(" (asked of their player)"),
                None => {
                    // a save they fail outright
                    let out = self.massive_outcome(id, false, &format!("{} fails the save outright", self.campaign.encounter.find(id).map(|c| c.name.clone()).unwrap_or_default()));
                    note.push_str(&format!(": {out}"));
                }
            }
        }
        self.campaign.log(note.clone());
        Some(note)
    }

    /// The combatant's save against massive damage: rolled, and on a
    /// failure the table rolled too. What happened, for the log.
    pub fn roll_massive_damage(&mut self, id: &str) -> Option<String> {
        let m = self.massive_damage()?.clone();
        let c = self.campaign.encounter.find(id)?.clone();
        let bonus = match &c.kind {
            CombatantKind::Pc { id } => self.sheet(id).and_then(|s| s.saves.iter().find(|x| x.key == m.save).map(|x| x.bonus)).unwrap_or(0),
            CombatantKind::Creature { template } => self.library.creatures.get(template).map(|cr| cr.save_bonus(&m.save)).unwrap_or(0),
            CombatantKind::Custom => 0,
        };
        let call = crate::odds::Call { roll: &format!("save:{}", m.save), known: true, ..Default::default() };
        let o = self.combatant_odds(id, &call);
        let (line, made) = if let Some(why) = &o.auto_fail {
            (format!("{} fails the save against {} ({why})", c.name, m.name.to_lowercase()), false)
        } else {
            self.rng.about(format!("{}: {}", c.name, m.name));
            let (d, dtext) = self.dice_of(id, |w| w.d20_mode(o.mode));
            (format!("{} saves against {}: {dtext} {} = {} vs DC {}", c.name, m.name.to_lowercase(), crate::expr::fmt_bonus(bonus as i64), d + bonus, m.dc), d + bonus >= m.dc)
        };
        let out = self.massive_outcome(id, made, &line);
        self.campaign.log(out.clone());
        self.touch();
        Some(out)
    }

    /// After a save against massive damage: on a failure, the table rolled.
    /// `line` says how the save went; this adds what came of it.
    pub fn massive_outcome(&mut self, id: &str, made: bool, line: &str) -> String {
        let Some(m) = self.massive_damage().cloned() else { return line.to_string() };
        let name = self.campaign.encounter.find(id).map(|c| c.name.clone()).unwrap_or_default();
        let mut out = line.to_string();
        if made {
            out.push_str(": saved");
        } else if let Some(x) = self.library.extras.get(&m.table).cloned() {
            let die = x.table_die();
            let faces: u32 = die.trim_start_matches("1d").trim_start_matches('d').parse().unwrap_or(10);
            self.rng.about(format!("{name}: {}", x.name));
            let r = self.dice_of(id, |w| w.rng.roll_die(faces));
            match x.entry_for_roll(r).and_then(|i| x.entries.get(i)) {
                Some(e) => out.push_str(&format!(": failed. {} {r}: {}", x.name, if e.text.is_empty() { e.name.clone() } else { format!("{}. {}", e.name, e.text) })),
                None => out.push_str(&format!(": failed. {} {r}", x.name)),
            }
        } else {
            out.push_str(": failed");
        }
        if let Some(cm) = self.campaign.encounter.find_mut(id) {
            cm.shock = false;
        }
        out
    }

    /// What flanking gives `attacker` on a melee attack against `target`,
    /// as the book's line says: advantage, and a bonus to the roll ("+2").
    pub(crate) fn flank_gives(&self, attacker: &str, target: &str) -> (bool, i32) {
        let Some(f) = self.flanking() else { return (false, 0) };
        let Some(a) = self.campaign.encounter.find(attacker) else { return (false, 0) };
        if !self.flanked_by(target).contains(&a.name) {
            return (false, 0);
        }
        let gives = f.gives.to_ascii_lowercase();
        let bonus = gives.split_whitespace().find_map(|w| w.strip_prefix('+').and_then(|n| n.trim_matches(|c: char| !c.is_ascii_digit()).parse().ok())).unwrap_or(0);
        (gives.contains("advantage"), bonus)
    }

    /// Who flanks this combatant (their names), when the campaign uses
    /// flanking: a creature and an ally beside it on opposite sides or
    /// corners of its space. Empty when nobody does.
    pub fn flanked_by(&self, id: &str) -> Vec<String> {
        if self.flanking().is_none() {
            return Vec::new();
        }
        let rules = &self.library.rules;
        let Some(t) = self.campaign.encounter.find(id).filter(|t| t.pos.is_some() && t.trap.is_empty() && !t.is_dead()) else { return Vec::new() };
        let tf = crate::grid::combatant_footprint(t, rules);
        let bounds = (tf.iter().map(|p| p.x).min().unwrap_or(0), tf.iter().map(|p| p.y).min().unwrap_or(0), tf.iter().map(|p| p.x).max().unwrap_or(0), tf.iter().map(|p| p.y).max().unwrap_or(0));
        let beside = |p: &Pos| !tf.contains(p) && p.x >= bounds.0 - 1 && p.x <= bounds.2 + 1 && p.y >= bounds.1 - 1 && p.y <= bounds.3 + 1;
        // the foes beside it, with their squares that touch it
        let foes: Vec<(&Combatant, Vec<Pos>)> = self
            .campaign
            .encounter
            .combatants
            .iter()
            .filter(|c| c.id != t.id && c.pos.is_some() && side(c) != side(t) && !out_of_it(c))
            .map(|c| (c, crate::grid::combatant_footprint(c, rules).into_iter().filter(|p| beside(p)).collect::<Vec<_>>()))
            .filter(|(_, sq)| !sq.is_empty())
            .collect();
        let mut by = Vec::new();
        for (i, (a, sa)) in foes.iter().enumerate() {
            for (b, sb) in foes.iter().skip(i + 1) {
                if side(a) == side(b) && sa.iter().any(|pa| sb.iter().any(|pb| opposite(*pa, *pb, bounds))) {
                    for n in [&a.name, &b.name] {
                        if !by.contains(n) {
                            by.push(n.clone());
                        }
                    }
                }
            }
        }
        by
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opposite_sides_and_corners_flank() {
        let t = (5, 5, 5, 5);
        assert!(opposite(Pos::new(4, 5), Pos::new(6, 5), t), "left and right");
        assert!(opposite(Pos::new(4, 4), Pos::new(6, 6), t), "corner to corner");
        assert!(opposite(Pos::new(5, 4), Pos::new(5, 6), t), "above and below");
        assert!(!opposite(Pos::new(4, 5), Pos::new(6, 6), t), "a side and a corner off the line");
        assert!(!opposite(Pos::new(4, 5), Pos::new(5, 4), t), "side by side");
        // a big space: 2 by 2
        let big = (5, 5, 6, 6);
        assert!(opposite(Pos::new(4, 5), Pos::new(7, 6), big));
        assert!(!opposite(Pos::new(4, 5), Pos::new(5, 7), big));
    }

    #[test]
    fn a_books_rules_join() {
        let mut a = OptionalRules::parse("[[rests]]\nid = \"slow\"\nname = \"Slow\"\nlong = \"3 days\"\nlong_days = 3\n").unwrap();
        a.add(OptionalRules::parse("[flanking]\nname = \"Pincers\"\n[[rests]]\nid = \"quick\"\nname = \"Quick\"\n").unwrap());
        assert_eq!(a.rests.len(), 2);
        assert_eq!(a.rest("slow").map(|r| r.long_days), Some(3));
        assert!(a.rest("").is_none(), "no id: the usual rest");
        assert_eq!(a.flanking.map(|f| f.name), Some("Pincers".into()));
    }
}

#[cfg(test)]
mod world_tests {
    use super::*;
    use crate::model::{Encounter, Extra, ExtraEntry, ExtraMode};

    /// A world with made-up optional rules, three goblins and a PC token.
    fn world() -> World {
        let mut w = World::new(vec![std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content")]);
        w.library.optional_rules = OptionalRules::parse(
            "[[rests]]\nid = \"slow\"\nname = \"Slow\"\nshort = \"2 hours\"\nlong = \"3 days\"\nlong_days = 3\n\
             [initiative_score]\nname = \"Steady start\"\nbase = 7\n\
             [massive_damage]\nname = \"Big hit\"\npercent = 40\ndc = 30\nsave = \"con\"\ntable = \"jolt\"\n\
             [flanking]\nname = \"Pincers\"\ngives = \"an edge\"\n",
        )
        .unwrap();
        let rows = [("Dazed", "1-3"), ("Fine", "4")].map(|(n, r)| ExtraEntry { name: n.into(), roll: r.into(), ..Default::default() });
        w.library.extras.insert("jolt".into(), Extra { id: "jolt".into(), name: "Jolt".into(), mode: ExtraMode::Table, die: "1d4".into(), entries: rows.to_vec(), ..Default::default() });
        let mut e = Encounter::default();
        w.add_creatures(&mut e, "goblin", 3);
        w.campaign.encounter = e;
        w
    }

    #[test]
    fn nothing_changes_until_the_campaign_turns_a_rule_on() {
        let mut w = world();
        assert!(w.rest_variant().is_none() && w.initiative_score().is_none() && w.massive_damage().is_none() && w.flanking().is_none());
        let id = w.campaign.encounter.combatants[0].id.clone();
        let hp = w.campaign.encounter.combatants[0].hp_max;
        w.deal_damage(&id, hp - 1, "");
        assert!(!w.campaign.encounter.combatants[0].shock);
        assert_eq!(w.rest_days(), 0);
    }

    #[test]
    fn an_initiative_score_needs_no_die() {
        let mut w = world();
        w.campaign.settings.initiative_score = true;
        w.roll_initiative(false);
        // a goblin's initiative bonus is its Dexterity modifier
        let dex = w.library.creatures["goblin"].abilities.modifier("dex");
        assert!(w.campaign.encounter.combatants.iter().all(|c| c.initiative == 7 + dex));
    }

    #[test]
    fn a_big_hit_owes_a_save_and_a_roll_on_the_table() {
        let mut w = world();
        w.campaign.settings.massive_damage = true;
        let c = w.campaign.encounter.combatants[0].clone();
        let small = (c.hp_max * 40 / 100 - 1).max(0);
        w.deal_damage(&c.id, small, "");
        assert!(!w.campaign.encounter.find(&c.id).unwrap().shock, "under the part of its maximum");
        let (_, note) = w.deal_damage(&c.id, c.hp_max, "");
        assert!(!note.contains("massive"), "dropped to 0: no save");
        w.heal(&c.id, c.hp_max);
        let (_, note) = w.deal_damage(&c.id, (c.hp_max * 40 + 99) / 100, "");
        assert!(note.contains("massive") && w.campaign.encounter.find(&c.id).unwrap().shock, "{note}");
        // DC 30: a goblin fails, and the table is rolled
        let out = w.roll_massive_damage(&c.id).unwrap();
        assert!(out.contains("failed. Jolt"), "{out}");
        assert!(!w.campaign.encounter.find(&c.id).unwrap().shock);
    }

    #[test]
    fn foes_on_opposite_sides_flank() {
        let mut w = world();
        w.campaign.settings.flanking = true;
        let ids: Vec<String> = w.campaign.encounter.combatants.iter().map(|c| c.id.clone()).collect();
        let place = |w: &mut World, id: &str, x: i32, y: i32| w.campaign.encounter.find_mut(id).unwrap().pos = Some(Pos::new(x, y));
        place(&mut w, &ids[0], 5, 5);
        place(&mut w, &ids[1], 4, 5);
        place(&mut w, &ids[2], 6, 5);
        assert!(w.flanked_by(&ids[0]).is_empty(), "goblins don't flank a goblin");
        // two characters either side of a goblin
        for (n, x) in [("Ann", 4), ("Bo", 6)] {
            let mut c = w.campaign.encounter.find(&ids[1]).unwrap().clone();
            c.id = n.to_lowercase();
            c.name = n.into();
            c.kind = CombatantKind::Pc { id: n.to_lowercase() };
            c.pos = Some(Pos::new(x, 9));
            w.campaign.encounter.combatants.push(c);
        }
        place(&mut w, &ids[2], 5, 9);
        assert_eq!(w.flanked_by(&ids[2]), ["Ann", "Bo"]);
        w.campaign.encounter.find_mut("bo").unwrap().conditions.push("stunned".into());
        assert!(w.flanked_by(&ids[2]).is_empty(), "stunned: it can't flank");
    }

    #[test]
    fn a_slow_rest_says_how_long_it_took() {
        let mut w = world();
        w.campaign.settings.rest_variant = "slow".into();
        assert_eq!(w.rest_days(), 3);
        assert_eq!(w.rest_variant().map(|v| v.short.as_str()), Some("2 hours"));
    }
}
