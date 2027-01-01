//! Creatures at home. A creature with a lair can be fought in it: the DM
//! turns that on for the fight, and on initiative 20, after everyone tied,
//! the lair takes a turn with one of its effects. Its effects are read like
//! any other action (see [`crate::creature_actions`]); one that lasts "until
//! initiative count 20" ends on the lair's turn.
//!
//! A creature has its lair in its own file (`[lair]`), or a pack's
//! `creature_templates.toml` gives one to several creatures. Players' apps
//! are never sent it.

use crate::creature_actions::{number, Deed};
use crate::model::{Combatant, Feature, Spell};
use crate::World;
use serde::{Deserialize, Serialize};

/// The turn it acts on.
pub const COUNT: i32 = 20;
/// How a lair's effect is named as a spell: `lair:<creature>:<which>:`.
pub const PREFIX: &str = "lair:";

const ACTED: &str = "acted";
const ROLL: &str = "roll";
const LAST: &str = "last";
const LAST_ROUND: &str = "last_round";
/// How a lair's effect begins in the DM's log; the players aren't told.
pub(crate) const SAID: &str = "lair action: ";
const MORE: &str = "more legendary";

/// When an effect can be used again.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Repeat {
    #[default]
    Any,
    /// Not two rounds in a row.
    NotTwice,
    /// Not until each was used, nor two rounds in a row.
    AllFirst,
    /// Not until a rest.
    Rest,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Lair {
    /// Its challenge rating when met there, if it is another.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub cr: String,
    pub repeat: Repeat,
    /// It rolls a d20 each round, and needs this much (0: no roll).
    #[serde(skip_serializing_if = "is_zero")]
    pub needs: u32,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub actions: Vec<Feature>,
    /// It has more uses for its legendary actions there: how many, to start
    /// with (the DM can change it for the fight).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub more_legendary: Option<u32>,
    /// In a book's addition: its actions join those of the lair the creature
    /// has, if it has one.
    #[serde(skip_serializing)]
    pub more: bool,
    /// The book that gave it to the creature: not written to its file.
    #[serde(skip)]
    pub added_by: String,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

impl Combatant {
    /// This is the turn of someone's lair: whose.
    pub fn lair_of(&self) -> Option<&str> {
        self.trap.strip_prefix(PREFIX)
    }
}

impl World {
    /// The lair of a creature in the fight, wherever it is fought.
    pub fn lair(&self, combatant: &str) -> Option<&Lair> {
        self.creature_of(combatant)?.lair.as_ref()
    }

    /// Its lair's turn, when it is fought at home.
    pub fn lair_turn(&self, combatant: &str) -> Option<&Combatant> {
        self.campaign.encounter.combatants.iter().find(|c| c.lair_of() == Some(combatant))
    }

    /// Fight it in its lair, or not.
    pub fn set_in_lair(&mut self, combatant: &str, on: bool) {
        let more = self.lair(combatant).and_then(|l| l.more_legendary);
        let have = self.lair_turn(combatant).map(|c| c.id.clone());
        match (on, have) {
            (true, None) if self.lair(combatant).is_some() => {
                let e = &mut self.campaign.encounter;
                let Some(name) = e.find(combatant).map(|c| c.name.clone()) else { return };
                let now = e.current().map(|c| c.id.clone());
                let uses = more.map(|n| (MORE.to_string(), n)).into_iter().collect();
                e.combatants.push(Combatant { uses, id: format!("lair_{combatant}"), name: format!("{name}'s lair"), initiative: COUNT, hp: 1, hp_max: 1, visible: false, trap: format!("{PREFIX}{combatant}"), ..Default::default() });
                if e.active {
                    e.resort(now.as_deref());
                }
            }
            (false, Some(id)) => self.leave_fight(&id),
            _ => {}
        }
        self.touch();
    }

    /// The legendary actions it has more of in its lair; None when it has none more.
    pub fn more_legendary(&self, combatant: &str) -> Option<u32> {
        self.lair(combatant)?.more_legendary?;
        self.lair_turn(combatant).map(|c| c.uses.get(MORE).copied().unwrap_or(0))
    }

    pub fn set_more_legendary(&mut self, combatant: &str, n: u32) {
        if let Some(c) = self.campaign.encounter.combatants.iter_mut().find(|c| c.lair_of() == Some(combatant)) {
            c.uses.insert(MORE.into(), n);
        }
        self.touch();
    }

    /// Whose lair acts now.
    pub fn lair_acting(&self) -> Option<&str> {
        let e = &self.campaign.encounter;
        e.current().filter(|_| e.active)?.lair_of()
    }

    /// Whether a lair's turn is passed over: its creature can't act.
    pub(crate) fn lair_rests(&self, c: &Combatant) -> bool {
        c.lair_of().is_some_and(|owner| self.campaign.encounter.find(owner).is_none() || self.can_act(owner).is_err() || self.is_away(owner))
    }

    fn lair_note(&self, combatant: &str, key: &str) -> u32 {
        self.lair_turn(combatant).and_then(|c| c.uses.get(key).copied()).unwrap_or(0)
    }

    /// The start of a lair's turn: a new effect, and the roll some need.
    pub(crate) fn lair_begins(&mut self, id: &str) {
        let Some(owner) = self.campaign.encounter.find(id).and_then(|c| c.lair_of()).map(str::to_string) else { return };
        let needs = self.lair(&owner).map_or(0, |l| l.needs);
        let roll = (needs > 0).then(|| {
            let name = self.campaign.encounter.find(&owner).map(|c| c.name.clone()).unwrap_or_default();
            self.rng.about(format!("{name}: does its lair act? ({needs} or higher)"));
            let d = self.d20_mode(Default::default()).0 as u32;
            self.campaign.log(format!("{name}'s lair {} (rolled {d}, needs {needs})", if d >= needs { "acts" } else { "doesn't act this round" }));
            d
        });
        if let Some(c) = self.campaign.encounter.find_mut(id) {
            c.uses.remove(ACTED);
            c.uses.remove(ROLL);
            c.uses.extend(roll.map(|d| (ROLL.to_string(), d)));
        }
    }

    /// Whether this effect of its lair can be used now, or why not.
    pub(crate) fn lair_ready(&self, combatant: &str, d: &Deed) -> Result<(), String> {
        let (Some(l), Some(_)) = (self.lair(combatant), self.lair_turn(combatant)) else { return Err("it isn't in its lair".into()) };
        let e = &self.campaign.encounter;
        if e.active && self.lair_acting() != Some(combatant) {
            return Err("on the lair's turn (initiative 20)".into());
        }
        if self.lair_note(combatant, ACTED) > 0 && e.active {
            return Err("the lair has acted this round".into());
        }
        let roll = self.lair_note(combatant, ROLL);
        if l.needs > 0 && e.active && roll < l.needs {
            return Err(format!("the lair rolled {roll}, and needs {}", l.needs));
        }
        // an illusion it must keep up leaves no room for the rest
        if let Some(c) = self.campaign.encounter.find(combatant).filter(|c| !c.concentrating_on.is_empty()) {
            // (once nobody believes in it there is nothing to keep up)
            let holds = self.all_effects().iter().any(|(_, e)| e.by == combatant && e.name == c.concentrating_on) || self.campaign.asks.iter().any(|a| a.total.is_none() && a.effect.as_ref().is_some_and(|e| e.by == combatant && e.source == c.concentrating_on));
            if holds && l.actions.iter().any(|f| f.name == c.concentrating_on && f.description.contains("can't take other lair actions")) {
                return Err(format!("it is concentrating on {}", c.concentrating_on));
            }
        }
        let me = which(d) + 1;
        let used = |n: u32| self.lair_note(combatant, &format!("used {n}")) > 0;
        let last = self.lair_note(combatant, LAST);
        let just = last == me && e.round <= self.lair_note(combatant, LAST_ROUND) + 1;
        let all = (1..=l.actions.len() as u32).all(used);
        // "can't use this again until it has used a different one"
        if last == me && d.text.contains("until it has used a different one") {
            return Err("not again until it uses a different one".into());
        }
        match l.repeat {
            Repeat::NotTwice | Repeat::AllFirst if just => Err("not two rounds in a row".into()),
            Repeat::AllFirst if used(me) && !all => Err("not again until all have been used".into()),
            Repeat::Rest if used(me) => Err("used: back after a short or long rest".into()),
            _ => self.can_act(combatant),
        }
    }

    pub(crate) fn lair_paid(&mut self, combatant: &str, d: &Deed) {
        let round = self.campaign.encounter.round;
        let n = self.lair(combatant).map_or(0, |l| l.actions.len() as u32);
        let first = self.lair(combatant).is_some_and(|l| l.repeat == Repeat::AllFirst);
        let me = which(d) + 1;
        let Some(c) = self.campaign.encounter.combatants.iter_mut().find(|c| c.lair_of() == Some(combatant)) else { return };
        // a new time around, once each was used
        if first && (1..=n).all(|i| c.uses.contains_key(&format!("used {i}"))) {
            c.uses.retain(|k, _| !k.starts_with("used "));
        }
        c.uses.extend([(ACTED.to_string(), 1), (LAST.to_string(), me), (LAST_ROUND.to_string(), round), (format!("used {me}"), 1)]);
    }

    /// Whose turn counts the time of what this one leaves: its lair's, when
    /// it lasts until initiative 20 (or until the lair does it again).
    pub(crate) fn clock_of(&self, by: &str, sp: &Spell) -> String {
        let ours = sp.act.as_ref().is_some_and(|a| a.clock || a.again || a.hardens > 0 || a.leaves.iter().any(|r| r == crate::lingering::AWAY));
        self.lair_turn(by).filter(|_| ours).map(|c| c.id.clone()).unwrap_or_default()
    }

    /// What this effect of its lair left before, to be ended when it is used
    /// again: areas on the map, and holds on creatures.
    pub(crate) fn lair_leftovers(&self, by: &str, id: &str) -> (Vec<u64>, Vec<u64>) {
        let Some(sp) = self.lair_spell(id).filter(|s| s.act.as_ref().is_some_and(|a| a.again)) else { return Default::default() };
        let areas = self.campaign.map.lasting.iter().filter(|l| l.by == by && l.spell == id).map(|l| l.id).collect();
        let holds = self.all_effects().into_iter().filter(|(_, e)| e.by == by && e.name == sp.name && !e.clock.is_empty()).map(|(_, e)| e.id).collect();
        (areas, holds)
    }

    pub(crate) fn lair_clears(&mut self, (areas, holds): (Vec<u64>, Vec<u64>)) {
        for id in areas {
            let _ = self.end_spell(id, None);
        }
        for id in holds {
            self.end_effect(id, "");
        }
    }

    /// A fight starts: last fight's rounds don't count, only what waits for a rest.
    pub(crate) fn fresh_lairs(&mut self) {
        let rest: Vec<String> = self.campaign.encounter.combatants.iter().filter(|c| c.lair_of().and_then(|o| self.lair(o)).is_some_and(|l| l.repeat == Repeat::Rest)).map(|c| c.id.clone()).collect();
        for c in self.campaign.encounter.combatants.iter_mut().filter(|c| c.lair_of().is_some()) {
            let keep = rest.contains(&c.id);
            c.uses.retain(|k, _| k == MORE || (keep && k.starts_with("used ")));
        }
    }

    /// Its creature rested, or the DM says so: every effect can be used.
    pub fn lair_reset(&mut self, combatant: &str) {
        if let Some(c) = self.campaign.encounter.combatants.iter_mut().find(|c| c.lair_of() == Some(combatant)) {
            c.uses.retain(|k, _| k == MORE);
        }
    }

    /// A lair's effect as a spell, by its id: from the library alone, as what
    /// it leaves on the map outlives the moment.
    pub(crate) fn lair_spell(&self, id: &str) -> Option<Spell> {
        let mut parts = id.strip_prefix(PREFIX)?.split(':');
        let c = self.library.creatures.get(parts.next()?)?;
        let i: usize = parts.next()?.parse().ok()?;
        let f = c.lair.as_ref()?.actions.get(i)?;
        let mut sp = crate::creature_actions::read_lair(&f.name, &f.description, c, &self.library)?;
        sp.id = id.to_string();
        Some(sp)
    }
}

fn which(d: &Deed) -> u32 {
    d.id.trim_end_matches(':').rsplit(':').next().and_then(number).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::creature_actions::Way;
    use crate::grid::Pos;
    use crate::model::{Campaign, Character, CombatantKind, Creature, Entry, HitPoints, MapState};
    use crate::spellfx::Aim;

    fn act(name: &str, text: &str) -> Feature {
        Feature { name: name.into(), description: text.into(), ..Default::default() }
    }

    fn lair(repeat: Repeat) -> Lair {
        Lair {
            cr: "9".into(),
            repeat,
            actions: vec![
                act("Quake", "The floor shakes in a 60-foot radius around the wyrm. Each creature other than the wyrm on the ground in that area must succeed on a DC 15 Dexterity saving throw or be knocked prone."),
                act("Bees", "A cloud of bees fills a 20-foot-radius sphere centered on a point the wyrm chooses within 120 feet of it. The cloud remains until the wyrm uses this lair action again or dies. Any creature in the cloud when it appears must make a DC 15 Constitution saving throw, taking 10 (3d6) piercing damage on a failed save, or half as much damage on a successful one. A creature that ends its turn in the cloud takes 10 (3d6) piercing damage."),
                act("Smoke", "Smoke fills a 20-foot-radius sphere centered on a point within 120 feet of the wyrm until initiative count 20 on the next round."),
                act("Whispers", "The walls whisper of the wyrm's hoard."),
            ],
            ..Default::default()
        }
    }

    /// A wyrm on 12, a dummy on 20 and Ann on 5.
    fn world(l: Lair, dice: &[u32]) -> (World, String, String) {
        let mut w = World { campaign: Campaign { map: MapState::new("Cave", 40, 40), ..Default::default() }, ..Default::default() };
        w.rng.script(dice.to_vec());
        let c = |id: &str, name: &str| Creature { id: id.into(), name: name.into(), kind: "dragon".into(), size: "medium".into(), hp: 90, cr: "5".into(), ..Default::default() };
        w.library.insert(Entry::Creature(Creature { lair: Some(l), ..c("test_wyrm", "Test Wyrm") }), None);
        w.library.insert(Entry::Creature(c("dummy", "Dummy")), None);
        w.campaign.characters.push(Character { id: "ann".into(), name: "Ann".into(), hp: HitPoints { current: 80, max_override: Some(80), ..Default::default() }, ..Default::default() });
        for (k, x, i) in [("test_wyrm", 10, 12), ("dummy", 14, 20), ("dummy", 16, 5)] {
            let mut c = w.combatant_from_creature(k, None).unwrap();
            (c.pos, c.initiative, c.visible) = (Some(Pos::new(x, 10)), i, true);
            w.campaign.encounter.combatants.push(c);
        }
        let c = w.campaign.encounter.combatants.last_mut().unwrap();
        (c.id, c.name, c.kind) = ("ann-token".into(), "Ann".into(), CombatantKind::Pc { id: "ann".into() });
        let (me, dummy) = (w.campaign.encounter.combatants[0].id.clone(), w.campaign.encounter.combatants[1].id.clone());
        (w, me, dummy)
    }

    fn try_it(w: &mut World, me: &str, name: &str, on: &[&str], at: Option<(i32, i32)>) -> Result<String, String> {
        let d = w.deeds_of(me).into_iter().find(|d| d.name == name).ok_or("no such effect")?;
        let on: Vec<String> = on.iter().map(|s| s.to_string()).collect();
        match d.ways.first().cloned() {
            Some(way @ Way::Act(..)) => w.creature_act(me, &d.id, &way, &on, at.map(|(x, y)| Aim { x, y, angle: 0.0, way: 0 }).as_ref(), Default::default()).map(|r| r.text),
            _ => w.use_deed(me, &d.id),
        }
    }

    fn to_lair(w: &mut World, me: &str) {
        w.next_turn();
        while w.lair_acting() != Some(me) {
            w.next_turn();
        }
    }

    #[test]
    fn it_acts_on_twenty_after_ties() {
        let (mut w, me, _) = world(lair(Repeat::NotTwice), &[]);
        assert!(try_it(&mut w, &me, "Quake", &[], None).is_err(), "not at home yet");
        let xp = |w: &World| w.difficulty_of(&w.campaign.encounter, &[5]).0.xp;
        let away = xp(&w);
        w.set_in_lair(&me, true);
        assert!(xp(&w) > away, "worth more at home");
        w.start_encounter();
        let order: Vec<_> = w.campaign.encounter.combatants.iter().map(|c| c.name.clone()).collect();
        assert_eq!(order, ["Dummy", "Test Wyrm's lair", "Test Wyrm", "Ann"]);
        w.roll_initiative(true);
        assert!(try_it(&mut w, &me, "Whispers", &[], None).unwrap_err().contains("initiative 20"));
        to_lair(&mut w, &me);
        try_it(&mut w, &me, "Whispers", &[], None).unwrap();
        assert!(try_it(&mut w, &me, "Quake", &[], None).unwrap_err().contains("this round"));
        to_lair(&mut w, &me);
        assert!(try_it(&mut w, &me, "Whispers", &[], None).unwrap_err().contains("in a row"));
        // nothing done this round: it can be used the next
        to_lair(&mut w, &me);
        try_it(&mut w, &me, "Whispers", &[], None).unwrap();
        // it can't act while its creature can't
        w.campaign.encounter.find_mut(&me).unwrap().conditions.push("stunned".into());
        for _ in 0..8 {
            w.next_turn();
            assert_eq!(w.lair_acting(), None);
        }
        w.set_in_lair(&me, false);
        assert_eq!(w.campaign.encounter.combatants.len(), 3);
    }

    #[test]
    fn each_repeats_by_its_own_rule() {
        let names = ["Quake", "Bees", "Smoke", "Whispers"];
        let ready = |w: &World, me: &str| w.deeds_of(me).iter().filter(|d| w.deed_ready(me, d).is_ok()).map(|d| d.name.clone()).collect::<Vec<_>>();
        let mark = |w: &mut World, me: &str, name: &str| {
            let d = w.deeds_of(me).into_iter().find(|d| d.name == name).unwrap();
            w.lair_paid(me, &d);
        };
        let (mut w, me, _) = world(lair(Repeat::AllFirst), &[]);
        w.set_in_lair(&me, true);
        w.start_encounter();
        for (i, n) in names.iter().enumerate() {
            to_lair(&mut w, &me);
            assert_eq!(ready(&w, &me), names[i..], "round {i}");
            mark(&mut w, &me, n);
        }
        to_lair(&mut w, &me);
        assert_eq!(ready(&w, &me), names[..3], "all again, but not the last one");
        mark(&mut w, &me, "Quake");
        to_lair(&mut w, &me);
        assert_eq!(ready(&w, &me), names[1..]);

        let (mut w, me, _) = world(lair(Repeat::Rest), &[]);
        w.set_in_lair(&me, true);
        w.start_encounter();
        to_lair(&mut w, &me);
        mark(&mut w, &me, "Bees");
        (0..3).for_each(|_| to_lair(&mut w, &me));
        assert_eq!(ready(&w, &me), ["Quake", "Smoke", "Whispers"]);
        w.start_encounter();
        to_lair(&mut w, &me);
        assert_eq!(ready(&w, &me).len(), 3, "another fight is no rest");
        w.creature_rest(&me, false);
        assert_eq!(ready(&w, &me).len(), 4);
    }

    #[test]
    fn some_roll_for_it() {
        let (mut w, me, _) = world(Lair { needs: 11, ..lair(Repeat::Any) }, &[10, 11]);
        w.set_in_lair(&me, true);
        w.start_encounter();
        to_lair(&mut w, &me);
        assert!(try_it(&mut w, &me, "Whispers", &[], None).unwrap_err().contains("rolled 10"));
        to_lair(&mut w, &me);
        try_it(&mut w, &me, "Whispers", &[], None).unwrap();
    }

    #[test]
    fn what_it_leaves_ends_on_its_turn_or_when_used_again() {
        let (mut w, me, dummy) = world(lair(Repeat::Any), &[3, 9]);
        w.set_in_lair(&me, true);
        w.start_encounter();
        to_lair(&mut w, &me);
        try_it(&mut w, &me, "Smoke", &[], Some((14, 10))).unwrap();
        for _ in 0..3 {
            assert_eq!(w.campaign.map.lasting.len(), 1);
            w.next_turn();
        }
        assert_eq!(w.campaign.map.lasting.len(), 1, "still there on the dummy's turn");
        w.next_turn();
        assert!(w.campaign.map.lasting.is_empty(), "gone on initiative 20");

        // the bees: a save when they come, none at the end of a turn in them
        let r = try_it(&mut w, &me, "Bees", &[&dummy], Some((14, 14))).unwrap();
        assert!(r.contains("Constitution save"), "{r}");
        let hp = w.campaign.encounter.find(&dummy).unwrap().hp;
        assert_eq!(w.campaign.map.lasting.len(), 1);
        while w.campaign.encounter.current().unwrap().id != dummy {
            w.next_turn();
        }
        w.next_turn();
        assert_eq!(hp - w.campaign.encounter.find(&dummy).unwrap().hp, 3);
        // again: the first cloud goes
        try_it(&mut w, &me, "Bees", &[], Some((30, 30))).unwrap();
        assert_eq!(w.campaign.map.lasting.len(), 1);
        // players see a cloud, not whose or what
        let v = w.map_view(&crate::view::Viewer::Party);
        assert!(v.lasting.iter().all(|l| l.name.is_empty() && l.spell.is_empty()));
        w.campaign.encounter.find_mut(&me).unwrap().hp = 0;
        w.tidy_fight();
        assert!(w.campaign.map.lasting.is_empty() && w.lair_turn(&me).is_none());
    }

    #[test]
    fn a_player_rolls_their_own_save() {
        let (mut w, me, _) = world(lair(Repeat::Any), &[]);
        w.set_in_lair(&me, true);
        w.start_encounter();
        to_lair(&mut w, &me);
        try_it(&mut w, &me, "Quake", &["ann-token"], None).unwrap();
        assert_eq!(w.waiting_rolls().len(), 1);
    }

    #[test]
    fn a_book_gives_it_and_the_file_keeps_its_own() {
        let l = crate::creature_templates::parse("[[addition]]\ncreatures = [\"x\"]\n[addition.lair]\nrepeat = \"all_first\"\nneeds = 11\n[[addition.lair.actions]]\nname = \"Quake\"\ndescription = \"It shakes.\"\n").unwrap();
        let l = l.addition[0].lair.clone().unwrap();
        assert_eq!((l.repeat, l.needs, l.actions.len()), (Repeat::AllFirst, 11, 1));
    }
}
