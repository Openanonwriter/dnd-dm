//! Counterspell, Dispel Magic and Feather Fall.
//!
//! A spell cast in a fight within 60 feet of an enemy who could cast
//! Counterspell is held: nothing is spent and nothing happens until each of
//! them has answered (or the DM lets it through). Countered, the spell's
//! slot and casting time are spent and it does nothing.

use crate::model::{Combatant, CombatantKind, Spell, SpellOn};
use crate::play::{ActionResult, ItemPay, RollMode};
use crate::spellfx::Aim;
use crate::World;
use serde::{Deserialize, Serialize};

pub const COUNTERSPELL: &str = "counterspell";
pub const DISPEL_MAGIC: &str = "dispel_magic";
pub const FEATHER_FALL: &str = "feather_fall";

/// What the held casting was called with.
#[derive(Debug, Clone)]
pub(crate) enum HeldArgs {
    Pc { character: String, spell: Box<Spell>, slot: u32, targets: Vec<String>, aim: Option<Aim>, mode: RollMode, by: Box<ItemPay> },
    Creature { spell: String, slot: u32, targets: Vec<String>, aim: Option<Aim>, mode: RollMode, dc: i32, attack: i32 },
}

/// A spell being cast that someone may still counter.
#[derive(Debug, Clone)]
pub struct HeldCast {
    /// The caster's combatant id and name.
    pub caster: String,
    pub caster_name: String,
    /// The spell's name and the level it is cast at.
    pub spell: String,
    pub level: u32,
    /// Combatant ids of those who may still answer.
    pub may: Vec<String>,
    pub(crate) args: HeldArgs,
}

/// A character's chance to counter the spell being cast.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CounterOffer {
    pub caster: String,
    pub spell: String,
    /// The slot levels they could spend on it.
    pub slots: Vec<u32>,
}

fn out_of_it(c: &Combatant) -> bool {
    c.hp <= 0 || c.surprised || c.reaction_used || ["incapacitated", "paralyzed", "petrified", "stunned", "unconscious"].iter().any(|k| c.conditions.iter().any(|x| x.eq_ignore_ascii_case(k)))
}

impl World {
    /// The slot levels a character could spend on Counterspell now.
    pub fn counter_slots(&self, character: &str) -> Vec<u32> {
        let (Some(s), Some(ch)) = (self.sheet(character), self.campaign.character(character)) else { return Vec::new() };
        if !crate::play::spells_available(&self.library, ch, &s).iter().any(|x| x == COUNTERSPELL) || self.is_raging(character) {
            return Vec::new();
        }
        (3..=9).filter(|l| self.slot_free(character, &s, *l)).collect()
    }

    /// The slot levels a creature could spend on Counterspell: empty when
    /// its stat block doesn't have the spell.
    pub fn creature_counter_slots(&self, combatant: &str) -> Vec<u32> {
        let Some(cr) = self.creature_of(combatant) else { return Vec::new() };
        if !cr.traits.iter().chain(&cr.actions).any(|f| f.description.to_lowercase().contains(COUNTERSPELL)) {
            return Vec::new();
        }
        let slots: Vec<u32> = self.creature_slots(combatant).into_iter().filter(|(l, left, _)| *l >= 3 && *left > 0).map(|x| x.0).collect();
        // an innate caster: at its level
        if slots.is_empty() && self.creature_slots(combatant).is_empty() && self.innate_left(combatant, COUNTERSPELL) {
            return vec![3];
        }
        slots
    }

    /// Who could counter a spell this combatant casts now.
    fn may_counter(&self, caster: &Combatant) -> Vec<String> {
        let side = crate::optional_rules::side(caster);
        let sight = self.campaign.settings.sight_matters;
        self.campaign
            .encounter
            .combatants
            .iter()
            .filter(|o| o.id != caster.id && crate::optional_rules::side(o) != side && !out_of_it(o))
            .filter(|o| self.within(&o.id, &caster.id, 60) && (!sight || self.cant_see(&o.id, &caster.id).is_none()))
            .filter(|o| match &o.kind {
                CombatantKind::Pc { id } => caster.visible && !self.counter_slots(id).is_empty(),
                CombatantKind::Creature { .. } => !self.creature_counter_slots(&o.id).is_empty(),
                CombatantKind::Custom => false,
            })
            .map(|o| o.id.clone())
            .collect()
    }

    /// Hold a casting while it can be countered. None: no one can, cast on.
    pub(crate) fn hold_cast(&mut self, caster: &str, spell: &Spell, slot: u32, args: HeldArgs) -> Option<ActionResult> {
        if self.cast_gate != 0 || self.held_cast.is_some() || !self.campaign.encounter.active || spell.id == COUNTERSPELL || spell.casting_time.to_lowercase().contains("reaction") {
            return None;
        }
        let c = self.campaign.encounter.find(caster)?.clone();
        let may = self.may_counter(&c);
        if may.is_empty() {
            return None;
        }
        let names: Vec<String> = may.iter().map(|m| self.who_is(m)).collect();
        let who = if c.visible { c.name.clone() } else { "Something unseen".to_string() };
        let text = format!("begins to cast {}: {} may counter it", spell.name, names.join(", "));
        self.campaign.say(&who, text.clone(), "spell");
        self.held_cast = Some(HeldCast { caster: caster.to_string(), caster_name: who, spell: spell.name.clone(), level: slot.max(spell.level), may, args });
        self.touch();
        Some(ActionResult { text, ..Default::default() })
    }

    /// The chance a character has to counter the spell being cast.
    pub fn counter_offer(&self, character: &str) -> Option<CounterOffer> {
        let h = self.held_cast.as_ref()?;
        let cid = self.pc_combatant(character)?;
        // which spell it is: the table's rule
        let spell = if self.campaign.settings.counter_names_spell { h.spell.clone() } else { "a spell".to_string() };
        h.may.contains(&cid).then(|| CounterOffer { caster: h.caster_name.clone(), spell, slots: self.counter_slots(character) })
    }

    /// A character counters the spell being cast with a slot of this level.
    pub fn pc_counterspell(&mut self, character: &str, slot: u32) -> Result<ActionResult, String> {
        let h = self.held_cast.clone().ok_or("no spell is being cast")?;
        let cid = self.pc_combatant(character).filter(|c| h.may.contains(c)).ok_or("you can't counter that")?;
        let sheet = self.sheet(character).ok_or("no such character")?;
        let slot = slot.clamp(3, 9);
        if !self.slot_free(character, &sheet, slot) {
            return Err(format!("no level {slot} spell slot left"));
        }
        let spell = self.library.spells.get(COUNTERSPELL).cloned().ok_or("no such spell")?;
        let ability_mod = crate::play::casting_block(&self.library, &sheet, &spell).or_else(|| sheet.spellcasting.first().cloned()).map(|b| b.ability_mod).unwrap_or(0);
        self.spend_slot(character, &sheet, slot);
        self.spend_reaction(&cid);
        let name = sheet.name.clone();
        self.counter_now(&cid, &name, slot, ability_mod, &h)
    }

    /// A creature counters it (the DM's button).
    pub fn creature_counterspell(&mut self, combatant: &str, slot: u32) -> Result<ActionResult, String> {
        let h = self.held_cast.clone().ok_or("no spell is being cast")?;
        if !h.may.iter().any(|m| m == combatant) {
            return Err("it can't counter that".into());
        }
        let slots = self.creature_counter_slots(combatant);
        let slot = if slots.contains(&slot) { slot } else { *slots.first().ok_or("it has no slot for that")? };
        if self.creature_slots(combatant).iter().any(|x| x.0 == slot) {
            self.spend_creature_slot(combatant, slot);
        }
        self.spend_reaction(combatant);
        let ability_mod = self.creature_of(combatant).map(|cr| ["int", "wis", "cha"].iter().map(|a| cr.abilities.modifier(a)).max().unwrap_or(0)).unwrap_or(0);
        let name = self.who_is(combatant);
        self.counter_now(combatant, &name, slot, ability_mod, &h)
    }

    fn counter_now(&mut self, cid: &str, name: &str, slot: u32, ability_mod: i32, h: &HeldCast) -> Result<ActionResult, String> {
        let mut text = format!("casts Counterspell{} at {}'s {}", if slot > 3 { format!(" with a level {slot} slot") } else { String::new() }, h.caster_name, h.spell);
        let mut total = 0;
        let stopped = if h.level <= slot {
            true
        } else {
            let dc = 10 + h.level as i32;
            self.rng.about(format!("{name}: Counterspell (spellcasting ability check, DC {dc})"));
            let (d, shown) = self.d20(RollMode::Normal);
            total = d + ability_mod;
            text.push_str(&format!(" · ability check {shown} + {ability_mod} = {total} against DC {dc}"));
            total >= dc
        };
        text.push_str(if stopped { ": the spell fails" } else { ": the spell goes on" });
        self.campaign.say(name, text.clone(), "spell");
        if stopped {
            self.release_cast(true);
        } else {
            self.pass_cast(cid);
        }
        self.touch();
        Ok(ActionResult { text, hit: Some(stopped), total: total as i64, ..Default::default() })
    }

    /// One who could counter lets the spell go. The last to answer sets it off.
    pub fn pass_cast(&mut self, combatant: &str) {
        let Some(h) = self.held_cast.as_mut() else { return };
        h.may.retain(|m| m != combatant);
        if h.may.is_empty() {
            self.release_cast(false);
        }
        self.touch();
    }

    /// A player lets it go.
    pub fn pc_pass_cast(&mut self, character: &str) {
        if let Some(cid) = self.pc_combatant(character) {
            self.pass_cast(&cid);
        }
    }

    /// Finish the held casting: countered, or as it was meant. What came of it.
    pub fn release_cast(&mut self, countered: bool) -> Option<ActionResult> {
        let h = self.held_cast.take()?;
        self.cast_gate = if countered { 2 } else { 1 };
        let r = match h.args {
            HeldArgs::Pc { character, spell, slot, targets, aim, mode, by } => match (self.sheet(&character), self.campaign.character(&character).cloned()) {
                (Some(sheet), Some(ch)) => self.cast_spell(&character, &sheet, &ch, &spell, slot, &targets, aim.as_ref(), mode, &by),
                _ => Err("no such character".into()),
            },
            HeldArgs::Creature { spell, slot, targets, aim, mode, dc, attack } => self.creature_cast(&h.caster, &spell, slot, &targets, aim.as_ref(), mode, dc, attack),
        };
        self.cast_gate = 0;
        self.touch();
        match r {
            Ok(r) => Some(r),
            Err(e) => {
                self.campaign.log(format!("{}'s {} comes to nothing: {e}", h.caster_name, h.spell));
                None
            }
        }
    }

    /// What a spell does besides its dice: Dispel Magic ends the spells on
    /// its targets, Feather Fall slows their fall. Lines for the log.
    pub(crate) fn cast_extras(&mut self, caster: Option<&str>, caster_name: &str, ability_mod: i32, spell: &Spell, slot: u32, targets: &[String]) -> Vec<String> {
        let mut out = Vec::new();
        self.cast_level = (spell.id.clone(), slot);
        self.stamp_level(&spell.id, slot);
        if spell.id == DISPEL_MAGIC {
            for t in targets {
                let on: Vec<SpellOn> = self.effects_on(t).into_iter().filter(|e| self.library.spells.contains_key(&e.spell)).collect();
                if on.is_empty() {
                    out.push(format!("no spell on {} to end", self.who_is(t)));
                }
                for e in on {
                    // the slot it was cast with, when that is known
                    let level = self.library.spells.get(&e.spell).map(|s| s.level).unwrap_or(0).max(e.level);
                    if level > slot {
                        let dc = 10 + level as i32;
                        self.rng.about(format!("{caster_name}: Dispel Magic on {} (spellcasting ability check, DC {dc})", e.name));
                        let (d, shown) = self.d20(RollMode::Normal);
                        if d + ability_mod < dc {
                            out.push(format!("{} holds: {shown} + {ability_mod} = {} against DC {dc}", e.name, d + ability_mod));
                            continue;
                        }
                    }
                    let who = self.who_is(t);
                    self.end_effect(e.id, "dispelled");
                    out.push(format!("{} on {who} ends", e.name));
                }
            }
        }
        if spell.id == FEATHER_FALL {
            for t in targets {
                let e = SpellOn { spell: FEATHER_FALL.into(), name: spell.name.clone(), by: caster.unwrap_or_default().to_string(), rounds_left: Some(10), ..Default::default() };
                self.put_effect(t, e);
            }
            if !targets.is_empty() {
                out.push("they fall 60 feet a round and land on their feet, unhurt".into());
            }
        }
        out
    }

    /// What this casting left on creatures remembers the slot it was cast with.
    fn stamp_level(&mut self, spell: &str, slot: u32) {
        if slot == 0 {
            return;
        }
        let fresh = |e: &mut SpellOn| {
            if e.spell == spell && e.level == 0 {
                e.level = slot;
            }
        };
        self.campaign.encounter.combatants.iter_mut().flat_map(|c| c.spell_effects.iter_mut()).for_each(fresh);
        self.campaign.characters.iter_mut().flat_map(|c| c.spell_effects.iter_mut()).for_each(fresh);
    }

    /// The slots a character could spend on Dispel Magic at a spell's area
    /// on the map: empty when they don't have the spell ready.
    pub fn dispel_slots(&self, character: &str) -> Vec<u32> {
        let (Some(s), Some(ch)) = (self.sheet(character), self.campaign.character(character)) else { return Vec::new() };
        if !crate::play::spells_available(&self.library, ch, &s).iter().any(|x| x == DISPEL_MAGIC) || self.is_raging(character) {
            return Vec::new();
        }
        (3..=9).filter(|l| self.slot_free(character, &s, *l)).collect()
    }

    /// Dispel Magic at a spell's area on the map (a wall, a cloud): their
    /// action and a slot. It ends when the slot is as high as the one it was
    /// cast with; a lower one takes the ability check.
    pub fn pc_dispel_area(&mut self, character: &str, id: u64, slot: u32) -> Result<ActionResult, String> {
        let sheet = self.sheet(character).ok_or("no such character")?;
        if !self.dispel_slots(character).contains(&slot) {
            return Err(format!("no level {slot} spell slot for Dispel Magic"));
        }
        let l = self.campaign.map.lasting.iter().find(|l| l.id == id).cloned().ok_or("that spell has ended already")?;
        let spell = self.library.spells.get(DISPEL_MAGIC).cloned().ok_or("no such spell")?;
        let me = self.pc_combatant(character);
        // within 120 feet of some part of it
        if self.campaign.settings.enforce_range {
            let from = me.as_deref().and_then(|m| self.campaign.encounter.find(m)).map(|c| crate::grid::combatant_footprint(c, &self.library.rules)).filter(|f| !f.is_empty());
            if let (Some(from), Some(area)) = (from, self.lasting_area(&l)) {
                let cells: Vec<crate::grid::Pos> = area.cells.iter().copied().collect();
                let feet = crate::grid::footprint_distance(&from, &cells, self.campaign.settings.distance_rule) * self.campaign.map.feet_per_square as f64;
                if !cells.is_empty() && feet > 120.0 {
                    return Err(format!("{} is {} ft away; Dispel Magic reaches 120 ft", l.name, feet.round()));
                }
            }
        }
        self.component_bar(character, me.as_deref(), &sheet, &spell)?;
        if let Some(m) = &me {
            self.budget_check(m, crate::turn_budget::Cost::Action)?;
        }
        let ability_mod = crate::play::casting_block(&self.library, &sheet, &spell).or_else(|| sheet.spellcasting.first().cloned()).map(|b| b.ability_mod).unwrap_or(0);
        self.spend_slot(character, &sheet, slot);
        if let Some(m) = &me {
            self.budget_spend(m, crate::turn_budget::Cost::Action);
        }
        let level = self.library.spells.get(&l.spell).map(|s| s.level).unwrap_or(0).max(l.slot);
        let mut text = format!("casts Dispel Magic (level {slot} slot) at {}", l.name);
        if level > slot {
            let dc = 10 + level as i32;
            self.rng.about(format!("{}: Dispel Magic on {} (spellcasting ability check, DC {dc})", sheet.name, l.name));
            let (d, shown) = self.d20(RollMode::Normal);
            if d + ability_mod < dc {
                text.push_str(&format!(": it holds ({shown} + {ability_mod} = {} against DC {dc})", d + ability_mod));
                self.campaign.say(&sheet.name, text.clone(), "spell");
                self.touch();
                return Ok(ActionResult { text, hit: Some(false), total: (d + ability_mod) as i64, ..Default::default() });
            }
            text.push_str(&format!(" ({shown} + {ability_mod} = {} against DC {dc})", d + ability_mod));
        }
        self.end_spell(id, None)?;
        text.push_str(": it ends");
        self.campaign.say(&sheet.name, text.clone(), "spell");
        self.touch();
        Ok(ActionResult { text, hit: Some(true), ..Default::default() })
    }

    /// Feather Fall on one who falls: no damage. The line for the table.
    pub(crate) fn feather_falls(&mut self, combatant: &str, feet: u32) -> Option<String> {
        let e = self.effects_on(combatant).into_iter().find(|e| e.spell == FEATHER_FALL)?;
        self.end_effect_quietly(e.id);
        let line = format!("{} drifts down {feet} ft and lands on their feet (Feather Fall)", self.who_is(combatant));
        self.campaign.say("", line.clone(), "turn");
        self.touch();
        Some(line)
    }
}
