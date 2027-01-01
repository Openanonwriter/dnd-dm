//! Spells that give someone another creature's shape (Polymorph, Animal
//! Shapes, Shapechange): read from the spell's own text. A character's
//! sheet becomes the creature's, the way Wild Shape works
//! ([`crate::wild_shape`]); a creature's token takes the other stat block.
//! The shape goes when the spell does, or at 0 hit points, when the damage
//! left over carries on to the one who comes back.

use crate::calling::{CallPick, CallView, OfferView};
use crate::creature_actions::tidy;
use crate::features::cr_number;
use crate::model::{CombatantKind, Creature, Kind, Spell, SpellOn};
use crate::wild_shape::{BeastChoice, WildShape};
use crate::World;
use serde::{Deserialize, Serialize};

/// `shape:full`, `shape:mind` (its Intelligence, Wisdom and Charisma stay)
/// or `shape:own` (its training, features and spells too).
pub const SHAPE: &str = "shape:";
/// `to:<whom>=<creature>`: the shape picked, until it takes hold.
const TO: &str = "to:";
/// `as:<creature>`: the shape it is in.
const AS: &str = "as:";

/// How strong a shape can be.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Limit {
    /// The target's own challenge rating, or its level.
    Target,
    /// The caster's level.
    Level,
    Rating(f64),
}

/// The shapes a spell gives.
#[derive(Debug, Clone, PartialEq)]
pub struct Shaping {
    pub limit: Limit,
    /// Beasts alone; else anything but constructs and undead.
    pub beasts: bool,
    pub large_at_most: bool,
    /// Their mental scores stay their own.
    pub mind: bool,
    /// An unwilling one makes the save; the party is willing.
    pub unwilling: bool,
    /// Their proficiencies and features stay too.
    pub trained: bool,
    /// The caster can change the shape again with an action.
    pub again: bool,
    /// Only one creature changes.
    pub one: bool,
}

/// What a creature was, while a spell has it in another shape.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Was {
    /// Its stat block; empty for one typed in by hand.
    pub template: String,
    pub hp: i32,
    pub hp_max: i32,
    pub ac: i32,
    pub size: String,
    /// What it is now, by name.
    pub shape: String,
}

/// The shapes a spell gives, by its text; None for any other spell.
pub fn read(sp: &Spell) -> Option<Shaping> {
    let t = tidy(&sp.description);
    if sp.act.is_some() || !(t.contains("transform") && t.contains("statistics")) || !t.contains("replaced by the statistics of the chosen") {
        return None;
    }
    let limit = if t.contains("equal to or less than the target's") {
        Limit::Target
    } else if t.contains("challenge rating equal to your level or lower") {
        Limit::Level
    } else {
        Limit::Rating(t.split_once("challenge rating of ").map(|(_, r)| cr_number(r.split(' ').next().unwrap_or(""))).filter(|n| *n > 0.0)?)
    };
    // one that also turns things to objects, or lasts for good, stays the DM's
    if t.contains("into an object") || t.contains("object into") || t.contains("until it is dispelled") || t.contains("until dispelled") {
        return None;
    }
    // hit points kept, half a level: other rules than these
    if ["retains its hit points", "retain your hit points", "half the target's level", "temporary hit points"].iter().any(|w| t.contains(w)) {
        return None;
    }
    Some(Shaping {
        limit,
        beasts: t.contains("chosen beast") || t.contains("can be any beast"),
        large_at_most: t.contains("large or smaller"),
        mind: ["retains its alignment and intelligence", "retain your alignment and intelligence"].iter().any(|w| t.contains(w)),
        unwilling: t.contains("an unwilling creature must"),
        trained: t.contains("retain all of your skill and saving throw proficiencies"),
        again: ["use your action to assume a different form", "use your action to transform affected creatures"].iter().any(|w| t.contains(w)),
        one: !["any number of", "each target", "up to "].iter().any(|w| t.contains(w)),
    })
}

/// The rule the spell leaves on whom it changes.
pub(crate) fn rule_of(sp: &Spell) -> Option<String> {
    read(sp).map(|s| format!("{SHAPE}{}", if s.trained { "own" } else if s.mind { "mind" } else { "full" }))
}

fn after<'a>(e: &'a SpellOn, key: &str) -> Option<&'a str> {
    e.rules.iter().find_map(|r| r.strip_prefix(key))
}

impl World {
    /// Its level, or the challenge rating of the one it is (not of a shape
    /// it is in).
    fn rating_of(&self, combatant: &str) -> f64 {
        let Some(c) = self.campaign.encounter.find(combatant) else { return 0.0 };
        match &c.kind {
            CombatantKind::Pc { id } => self.campaign.character(id).map_or(0.0, |c| c.total_level() as f64),
            CombatantKind::Creature { template } => {
                let id = c.was.as_ref().map(|w| &w.template).filter(|t| !t.is_empty()).unwrap_or(template);
                self.library.creatures.get(id).map_or(0.0, |c| cr_number(&c.cr))
            }
            CombatantKind::Custom => 0.0,
        }
    }

    /// The shapes this spell can give these targets, strongest first.
    pub fn shape_choices(&self, sp: &Spell, caster_level: u32, targets: &[String]) -> Vec<BeastChoice> {
        let Some(s) = read(sp) else { return Vec::new() };
        let most = match s.limit {
            Limit::Rating(n) => n,
            Limit::Level => caster_level as f64,
            Limit::Target => targets.iter().map(|t| self.rating_of(t)).fold(f64::MAX, f64::min),
        };
        let off = self.library.off_packs(&self.campaign.settings);
        let fits = |c: &&Creature| {
            let kind = c.kind.to_lowercase();
            let small = !s.large_at_most || !["huge", "gargantuan"].contains(&c.size.to_lowercase().as_str());
            let right = if s.beasts { kind.trim() == "beast" } else { !kind.contains("construct") && !kind.contains("undead") };
            !c.hidden && !crate::calling::made(&c.id) && right && small && cr_number(&c.cr) <= most && self.library.excluded_pack(Kind::Creature, &c.id, &off).is_none()
        };
        let mut v: Vec<&Creature> = self.library.creatures.values().filter(fits).collect();
        v.sort_by(|a, b| cr_number(&b.cr).total_cmp(&cr_number(&a.cr)).then_with(|| a.name.cmp(&b.name)));
        v.into_iter().map(|c| BeastChoice { id: c.id.clone(), name: c.name.clone(), cr: c.cr.clone(), book: self.library.optional.get(&(Kind::Creature, c.id.clone())).cloned().unwrap_or_default() }).collect()
    }

    /// What a player picks from for a spell that gives a shape.
    pub fn shape_view(&self, character: &str, key: &str, targets: &[String]) -> Option<CallView> {
        let sp = self.library.spells.get(key)?;
        let s = read(sp)?;
        let level = self.campaign.character(character)?.total_level();
        let own = sp.range.trim().to_lowercase().starts_with("self");
        let creatures = if s.limit == Limit::Target && targets.is_empty() && !own { Vec::new() } else { self.shape_choices(sp, level, targets) };
        let who: Vec<String> = targets.iter().map(|t| self.who_is(t)).collect();
        let brief = match (own, who.is_empty()) {
            (true, _) => "Your new shape".to_string(),
            (_, true) => String::new(),
            _ => format!("The new shape of {}", who.join(", ")),
        };
        Some(CallView { offers: vec![OfferView { label: sp.name.clone(), count: targets.len().max(1).to_string(), creatures, ..Default::default() }], brief, dm_picks: self.campaign.settings.dm_picks_called, shape: true, no_target: who.is_empty() && !own })
    }

    /// Before anything is paid: the shape picked for each target, as the
    /// rules its effect starts with. Without a pick the DM is asked.
    pub(crate) fn plan_shape(&self, sp: &Spell, level: u32, targets: &[String], pick: Option<&CallPick>) -> Result<Vec<String>, String> {
        if read(sp).is_none() {
            return Ok(Vec::new());
        }
        let own = sp.range.trim().to_lowercase().starts_with("self");
        if targets.is_empty() && !own {
            return Err("pick who changes shape first".into());
        }
        if targets.len() > 1 && read(sp).is_some_and(|s| s.one) {
            return Err(format!("{} changes one creature: pick one", sp.name));
        }
        if let Some(t) = targets.iter().find(|t| self.campaign.encounter.find(t).is_some_and(|c| c.hp <= 0)) {
            return Err(format!("{} has no hit points: it has no effect on them", self.who_is(t)));
        }
        let Some(pick) = pick.filter(|p| !p.creatures.is_empty() && !self.campaign.settings.dm_picks_called) else { return Ok(Vec::new()) };
        let list = self.shape_choices(sp, level, targets);
        if let Some(bad) = pick.creatures.iter().find(|p| !list.iter().any(|c| c.id == **p)) {
            return Err(format!("{} can't give the shape of a {}", sp.name, self.library.creatures.get(bad).map_or(bad.as_str(), |c| &c.name)));
        }
        if targets.is_empty() {
            return Ok(vec![format!("{TO}*={}", pick.creatures[0])]);
        }
        Ok(targets.iter().enumerate().map(|(i, t)| format!("{TO}{t}={}", pick.creatures.get(i).unwrap_or(&pick.creatures[0]))).collect())
    }

    /// Whether this one lets the spell happen: the party's own do.
    pub(crate) fn lets_shape(&self, caster: Option<&str>, target: &str, sp: &Spell) -> bool {
        let side = |id: &str| self.campaign.encounter.find(id).map(|c| c.with_party());
        read(sp).is_some_and(|s| s.unwilling) && caster.is_some_and(|c| c == target || side(c) == side(target))
    }

    /// A shapechanger shrugs these spells off.
    pub(crate) fn is_shapechanger(&self, target: &str) -> bool {
        self.creature_of(target).is_some_and(|c| c.kind.to_lowercase().contains("shapechanger") || c.traits.iter().any(|t| t.name.eq_ignore_ascii_case("Shapechanger")))
    }

    /// Its effect takes hold: the shape picked for this one.
    pub(crate) fn shape_starts(&mut self, combatant: &str, e: &mut SpellOn) {
        let Some(how) = after(e, SHAPE).map(str::to_string) else { return };
        let mine = |r: &String| r.strip_prefix(TO).and_then(|r| r.split_once('=')).filter(|(t, _)| *t == combatant || *t == "*").map(|(_, b)| b.to_string());
        let to = e.rules.iter().find_map(mine).or(after(e, AS).map(str::to_string));
        e.rules.retain(|r| !r.starts_with(TO) && !r.starts_with(AS));
        if let Some(b) = to.filter(|b| self.take_shape(combatant, b, &how, &e.name)) {
            let (who, what) = (self.who_is(combatant), self.library.creatures.get(&b).map_or(b.clone(), |c| c.name.clone()));
            e.rules.push(format!("{AS}{b}"));
            self.campaign.say("", format!("{who} takes the shape of a {what} ({})", e.name), "spell");
        }
    }

    fn take_shape(&mut self, combatant: &str, beast: &str, how: &str, spell: &str) -> bool {
        let Some(b) = self.library.creatures.get(beast).cloned() else { return false };
        let Some(c) = self.campaign.encounter.find(combatant).cloned() else { return false };
        if let CombatantKind::Pc { id } = &c.kind {
            if let Some(ch) = self.campaign.character_mut(id) {
                let own_hp = ch.wild_shape.as_ref().map(|w| w.own_hp).unwrap_or(ch.hp.current);
                ch.wild_shape = Some(WildShape { beast: b.id.clone(), name: b.name.clone(), hp_max: b.hp, own_hp, hours_left: 0, spell: spell.into(), full: how != "own", mind: how == "mind" });
                ch.hp.current = b.hp;
            }
            self.sync_combatant_from_pc(id);
            return true;
        }
        let template = if let CombatantKind::Creature { template } = &c.kind { template.clone() } else { String::new() };
        let was = Was { shape: b.name.clone(), ..c.was.as_deref().cloned().unwrap_or(Was { template, hp: c.hp, hp_max: c.hp_max, ac: c.ac, size: c.size.clone(), shape: String::new() }) };
        if let Some(x) = self.campaign.encounter.find_mut(combatant) {
            x.was = Some(Box::new(was));
            x.kind = CombatantKind::Creature { template: b.id.clone() };
            (x.hp, x.hp_max, x.ac, x.size) = (b.hp, b.hp, b.ac, b.size.clone());
        }
        true
    }

    /// Its effect is over: back to what it was.
    pub(crate) fn shape_ends(&mut self, combatant: &str, e: &SpellOn) {
        if after(e, SHAPE).is_none() {
            return;
        }
        match self.pc_of(combatant) {
            Some(pc) => {
                if self.campaign.character(&pc).and_then(|c| c.wild_shape.as_ref()).is_some_and(|w| w.spell == e.name) {
                    self.revert_shape(&pc, "");
                }
            }
            None => {
                self.old_shape(combatant);
            }
        }
    }

    /// A creature's own stat block and hit points again.
    fn old_shape(&mut self, combatant: &str) -> Option<String> {
        let c = self.campaign.encounter.find_mut(combatant)?;
        let w = c.was.take()?;
        c.kind = if w.template.is_empty() { CombatantKind::Custom } else { CombatantKind::Creature { template: w.template } };
        (c.hp, c.hp_max, c.ac, c.size) = (w.hp, w.hp_max, w.ac, w.size);
        Some(format!("{} changes back from a {}", c.name, w.shape))
    }

    /// The spell's effect goes with the shape it gave.
    pub(crate) fn shape_effect_over(&mut self, combatant: &str) {
        let ids: Vec<u64> = self.effects_on(combatant).iter().filter(|e| after(e, SHAPE).is_some()).map(|e| e.id).collect();
        for id in ids {
            self.end_effect_quietly(id);
        }
    }

    /// A creature in a spell's shape is at 0 hit points: it comes back, and
    /// `over` damage carries on. The line, and whether it is still down.
    pub fn creature_shape_breaks(&mut self, combatant: &str, over: i32) -> Option<String> {
        self.campaign.encounter.find(combatant)?.was.as_ref()?;
        let mut line = format!(" · {}", self.old_shape(combatant)?);
        self.shape_effect_over(combatant);
        if let Some(c) = self.campaign.encounter.find_mut(combatant).filter(|_| over > 0) {
            let lost = c.damage(over);
            line.push_str(&format!(", and the other {lost} damage carries over"));
        }
        Some(line)
    }

    /// A spell that can give a new form again, still held by its caster:
    /// the action it takes, and no new slot. None when it has to be cast.
    pub(crate) fn change_form(&mut self, character: &str, sp: &Spell, targets: &[String], pick: Option<&CallPick>) -> Option<Result<String, String>> {
        let s = read(sp).filter(|s| s.again)?;
        let me = self.pc_combatant(character)?;
        let own = [me.clone()];
        let targets = if targets.is_empty() || sp.range.trim().to_lowercase().starts_with("self") { &own[..] } else { targets };
        let on: Vec<(String, u64)> = targets.iter().filter_map(|t| self.effects_on(t).into_iter().find(|e| e.spell == sp.id && e.by_pc == character && after(e, AS).is_some()).map(|e| (t.clone(), e.id))).collect();
        if on.is_empty() || on.len() < targets.len() {
            return None;
        }
        let level = self.campaign.character(character)?.total_level();
        let list = self.shape_choices(sp, level, targets);
        let picks = pick.map(|p| p.creatures.clone()).unwrap_or_default();
        if picks.is_empty() || self.campaign.settings.dm_picks_called {
            return Some(Err("pick the new form (your DM can change it, if the DM picks at this table)".into()));
        }
        if picks.iter().any(|p| !list.iter().any(|c| c.id == *p)) {
            return Some(Err(format!("{} can't give that shape", sp.name)));
        }
        for (i, (who, id)) in on.iter().enumerate() {
            let before = self.campaign.encounter.find(who).map_or(0, |c| c.hp);
            if let Err(e) = self.set_shape(*id, picks.get(i).unwrap_or(&picks[0])) {
                return Some(Err(e));
            }
            // one's own new form is never healthier than the last
            if s.trained {
                if let Some(ch) = self.campaign.character_mut(character) {
                    ch.hp.current = ch.hp.current.min(before);
                }
                self.sync_combatant_from_pc(character);
            }
        }
        Some(Ok(format!("{} gives a new form (an action, no new slot)", sp.name)))
    }

    // ---------------------------------------------- the DM picks the shape

    /// Shapes a spell gives that nobody has picked yet: the effect, on
    /// whom by which spell, and what it can be.
    pub fn shapes_waiting(&self) -> Vec<(u64, String, Vec<BeastChoice>)> {
        let mut out = Vec::new();
        for c in &self.campaign.encounter.combatants {
            for e in self.effects_on(&c.id) {
                if after(&e, SHAPE).is_none() || after(&e, AS).is_some() {
                    continue;
                }
                let Some(sp) = self.library.spells.get(&e.spell) else { continue };
                let level = if e.by_pc.is_empty() { self.rating_of(&e.by).max(1.0) as u32 } else { self.campaign.character(&e.by_pc).map_or(1, |c| c.total_level()) };
                out.push((e.id, format!("{}: {}", c.name, e.name), self.shape_choices(sp, level, std::slice::from_ref(&c.id))));
            }
        }
        out
    }

    /// The DM says which shape an effect gives.
    pub fn set_shape(&mut self, effect: u64, creature: &str) -> Result<(), String> {
        let (who, e) = self.campaign.encounter.combatants.iter().find_map(|c| self.effects_on(&c.id).into_iter().find(|e| e.id == effect).map(|e| (c.id.clone(), e))).ok_or("that spell has ended")?;
        let how = after(&e, SHAPE).ok_or("that spell gives no shape")?;
        if !self.take_shape(&who, creature, how, &e.name) {
            return Err("no such creature".into());
        }
        let c = &mut self.campaign;
        for x in c.characters.iter_mut().flat_map(|x| x.spell_effects.iter_mut()).chain(c.encounter.combatants.iter_mut().flat_map(|x| x.spell_effects.iter_mut())).filter(|x| x.id == effect) {
            x.rules.retain(|r| !r.starts_with(AS));
            x.rules.push(format!("{AS}{creature}"));
        }
        let name = self.library.creatures.get(creature).map(|c| c.name.clone()).unwrap_or_default();
        self.campaign.say("", format!("{} takes the shape of a {name}", self.who_is(&who)), "spell");
        self.touch();
        Ok(())
    }

    /// "in the shape of a Cat", for its effect's line.
    pub fn shape_words(&self, e: &SpellOn) -> Option<String> {
        let b = after(e, AS)?;
        Some(format!("in the shape of a {}", self.library.creatures.get(b).map_or(b, |c| &c.name)))
    }
}
