//! Spell areas left on the map that hurt (2014 SRD): Moonbeam and Spirit
//! Guardians when a creature starts its turn in them or walks in, Wall of
//! Fire when it ends its turn there, Spike Growth for every 5 feet walked
//! through it. Which, and when, is read from the spell's own text; what it
//! does (damage, save, condition) from its data. The caster's player rolls
//! the damage of their spell, a character's player their save; the DM's app
//! rolls for creatures.

use crate::asks::{AskEffect, RollAsk};
use crate::grid::{self, Pos};
use crate::model::Spell;
use crate::spellfx::{stays, Lasting};
use crate::World;

/// When a spell area does what it does.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Triggers {
    /// A creature starts its turn in it.
    pub start: bool,
    /// A creature ends its turn in it.
    pub end: bool,
    /// A creature moves into it.
    pub enter: bool,
    /// Every 5 feet a creature moves inside it (Spike Growth).
    pub per_step: bool,
}

impl Triggers {
    pub fn any(&self) -> bool {
        self.start || self.end || self.enter || self.per_step
    }
}

/// When this spell's area acts, from its text.
pub fn triggers(spell: &Spell) -> Triggers {
    let t = spell.description.to_lowercase();
    let says = |list: &[&str]| list.iter().any(|w| t.contains(w));
    let per_step = says(&["for every 5 feet it travels", "for every 5 feet it moves"]);
    Triggers {
        start: says(&["starts its turn", "start its turn", "starting its turn"]),
        end: says(&["ends its turn", "end its turn"]),
        enter: !per_step && says(&["enters the", "enter the", "that enters", "moves into"]),
        per_step,
    }
}

/// A spell whose area stays and does something to whoever is caught in it
/// later: damage, or a save with a condition.
pub fn hurts(spell: &Spell) -> bool {
    stays(spell) && triggers(spell).any() && (!spell.damage.trim().is_empty() || (!spell.save.trim().is_empty() && !spell.condition.trim().is_empty()))
}

/// It does something to whoever is in it the moment it is cast ("when the
/// wall appears"); otherwise only later, when a creature starts its turn
/// there or walks in.
pub fn acts_on_cast(spell: &Spell) -> bool {
    let t = spell.description.to_lowercase();
    ["when the area appears", "when the wall appears", "when the cloud appears", "when it appears", "when the sphere appears", "in the area when you cast", "in its area when you cast", "when you cast the spell, each creature", "when you cast this spell, each creature"].iter().any(|w| t.contains(w))
}

/// The damage dice at this slot (`2d10 + 1d10` for Moonbeam at 3rd).
pub fn dice_at(spell: &Spell, slot: u32) -> String {
    let base = spell.damage.trim();
    if base.is_empty() {
        return String::new();
    }
    if slot > spell.level && spell.level > 0 && !spell.upcast.trim().is_empty() {
        return format!("{base} + {}", crate::play::mul_dice(&spell.upcast, slot - spell.level));
    }
    base.to_string()
}

impl World {
    /// The spell areas on the map now that hurt, with their squares.
    fn hurting_areas(&self) -> Vec<(Lasting, Spell, Vec<Pos>)> {
        if !self.campaign.settings.spell_areas_hurt || !self.campaign.encounter.active {
            return Vec::new();
        }
        self.campaign
            .map
            .lasting
            .iter()
            .filter_map(|l| {
                let sp = self.spell_laid(l).filter(hurts)?;
                let cells = self.lasting_area(l)?.cells;
                Some((l.clone(), sp, cells))
            })
            .collect()
    }

    /// The squares a combatant takes up when standing at `at`.
    fn footprint_at(&self, combatant: &str, at: Pos) -> Vec<Pos> {
        let side = self.campaign.encounter.find(combatant).map(|c| self.library.rules.size_squares(&c.size).max(1)).unwrap_or(1);
        grid::footprint(at, side)
    }

    /// The start (`start`) or the end of a combatant's turn: the areas it
    /// stands in that act then.
    pub(crate) fn areas_at_turn(&mut self, combatant: &str, start: bool) {
        let Some(at) = self.campaign.encounter.find(combatant).filter(|c| !c.is_down()).and_then(|c| c.pos) else { return };
        let feet = self.footprint_at(combatant, at);
        for (l, sp, cells) in self.hurting_areas() {
            let t = triggers(&sp);
            if ((start && t.start) || (!start && t.end)) && feet.iter().any(|p| cells.contains(p)) {
                let why = if start { "starts its turn in" } else { "ends its turn in" };
                self.area_strike(l.id, combatant, 1, why);
            }
        }
    }

    /// A combatant moved along `path` (where it stood, in order, the first
    /// square where it started): the areas it walked into, and Spike
    /// Growth's every 5 feet.
    pub(crate) fn areas_on_move(&mut self, combatant: &str, path: &[Pos]) {
        if path.len() < 2 {
            return;
        }
        let steps: Vec<Vec<Pos>> = path.iter().map(|p| self.footprint_at(combatant, *p)).collect();
        for (l, sp, cells) in self.hurting_areas() {
            let inside = |feet: &Vec<Pos>| feet.iter().any(|p| cells.contains(p));
            let t = triggers(&sp);
            if t.per_step {
                // each square moved into or within it is 5 feet travelled there
                let n = steps.iter().skip(1).filter(|f| inside(f)).count() as u32;
                if n > 0 {
                    self.area_strike(l.id, combatant, n, "moves through");
                }
            } else if t.enter && steps.windows(2).any(|w| !inside(&w[0]) && inside(&w[1])) {
                self.area_strike(l.id, combatant, 1, "enters");
            }
        }
    }

    /// A spell area catches a combatant (`times` over, for Spike Growth).
    /// Once a turn each; the damage is rolled (or asked of the caster's
    /// player), then the save made.
    fn area_strike(&mut self, lasting: u64, target: &str, times: u32, why: &str) {
        let Some(l) = self.campaign.map.lasting.iter().find(|l| l.id == lasting).cloned() else { return };
        let Some(sp) = self.spell_laid(&l) else { return };
        if l.spared.iter().any(|s| s == target) || (times == 1 && l.struck.iter().any(|s| s == target)) {
            return;
        }
        // its own side is left alone, where it can choose; magic stops at an antimagic field
        let side = |id: &str| self.campaign.encounter.find(id).map(crate::optional_rules::side);
        if sp.act.as_ref().is_some_and(|a| a.walls.is_some() && a.choice) && side(target) == side(&l.by) {
            return;
        }
        if sp.act.as_ref().is_none_or(|a| a.magic) && self.no_magic(target) {
            return;
        }
        if times == 1 {
            if let Some(m) = self.campaign.map.lasting.iter_mut().find(|m| m.id == lasting) {
                m.struck.push(target.to_string());
            }
        }
        let tname = self.who_is(target);
        let slot = l.slot.max(sp.level);
        let mut dice = dice_at(&sp, slot);
        if times > 1 && !dice.is_empty() {
            dice = (0..times).map(|_| dice.clone()).collect::<Vec<_>>().join(" + ");
        }
        // what comes later has no save of its own (a cloud's sting)
        let sure = sp.act.as_ref().is_some_and(|a| a.sure_later);
        let mut hold = crate::spell_effects::hold_of(&sp, slot, l.dc).filter(|_| !sure);
        if let Some(h) = hold.as_mut() {
            h.by = l.by.clone();
            h.by_pc = self.pc_of(&l.by).unwrap_or_default();
            h.by_name = self.who_is(&l.by);
            h.clock = l.clock.clone();
            // it lets go when the place does
            if !l.clock.is_empty() && h.own_turns.is_none() {
                h.rounds_left = l.rounds_left;
            }
        }
        let effect = AskEffect {
            combatant: target.to_string(),
            source: sp.name.clone(),
            kind: "area".into(),
            damage_type: sp.damage_type.clone(),
            apply: true,
            magical: true,
            spell_on: hold,
            dice: dice.clone(),
            save: if sure { String::new() } else { sp.save.trim().to_lowercase() },
            dc: l.dc,
            half: sp.save_half,
            ..Default::default()
        };
        let head = format!("{tname} {why} {}", sp.name);
        if dice.is_empty() {
            let line = self.area_lands(&effect, 0);
            self.campaign.log(format!("{head}: {line}"));
            return;
        }
        // a character's spell: its player rolls the damage
        if let Some(pc) = self.pc_of(&l.by) {
            let asks = &mut self.campaign.asks;
            let id = asks.iter().map(|x| x.id).max().unwrap_or(0) + 1;
            let roll = format!("damage:{dice}");
            asks.push(RollAsk { id, character: pc.clone(), roll, label: format!("{} damage", sp.name), reason: format!("{head}: roll the damage"), effect: Some(effect), ..Default::default() });
            self.campaign.log(format!("{head}: waiting for {}'s damage roll", self.who_is(&l.by)));
            self.touch();
            return;
        }
        let mut env = crate::expr::Env::new();
        env.set("mod", l.ability_mod as f64);
        env.set("slot", slot as f64);
        self.rng.about(format!("{}: damage to {tname}", sp.name));
        let n = crate::expr::roll(&dice, &env, &mut self.rng).map(|r| r.int().max(0) as i32).unwrap_or(0);
        let line = self.area_lands(&effect, n);
        self.campaign.say("", format!("{head}: {dice} = {n} · {line}"), "spell");
    }

    /// A spell area's damage is known: the save, if it has one (half on a
    /// made one, Evasion counted), then what it costs. A line for the log.
    pub(crate) fn area_lands(&mut self, e: &AskEffect, damage: i32) -> String {
        let target = e.combatant.clone();
        if e.save.is_empty() {
            let (lost, note) = self.deal_damage_as(&target, damage, &e.damage_type, true);
            let mut line = format!("{lost} {}{note}", e.damage_type);
            if let Some(h) = &e.spell_on {
                line.push_str(&self.put_effect(&target, h.clone()));
            }
            return line;
        }
        let made = if e.half { damage / 2 } else { 0 };
        let (fail_damage, save_damage) = if damage > 0 { self.evade(&target, &e.save, damage, made) } else { (0, 0) };
        let effect = AskEffect { kind: "save".into(), fail_damage, save_damage, dice: String::new(), ..e.clone() };
        self.save_against(&target, &e.save.clone(), e.dc, effect).1
    }

    /// Spirit Guardians: the party members its caster can see when it is
    /// cast are left alone. The caster's own side only, and not while
    /// blinded; an invisible one, or one out of sight, isn't spared.
    pub(crate) fn spared_by(&self, caster: &str, spell: &Spell) -> Vec<String> {
        let text = spell.description.to_lowercase();
        if !text.contains("designate") || !text.contains("can see") || !text.contains("unaffected") {
            return Vec::new();
        }
        let e = &self.campaign.encounter;
        let Some(me) = e.find(caster) else { return Vec::new() };
        let has = |c: &crate::model::Combatant, k: &str| c.conditions.iter().any(|x| x.eq_ignore_ascii_case(k));
        if has(me, "blinded") {
            return Vec::new();
        }
        let pc_side = me.with_party();
        let walls = self.campaign.map.sight_blockers();
        let from = self.stand(caster).map(|s| s.centre());
        e.combatants
            .iter()
            .filter(|c| c.id != caster && c.with_party() == pc_side)
            .filter(|c| !has(c, "invisible") || has(c, "outlined"))
            .filter(|c| match (from, self.stand(&c.id)) {
                (Some(a), Some(b)) => crate::vision::los(a, b.centre(), &walls),
                // without places on the map, everyone is in sight
                _ => true,
            })
            .map(|c| c.id.clone())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn triggers_come_from_the_text() {
        let sp = |d: &str| Spell { description: d.into(), ..Default::default() };
        let moon = triggers(&sp("When a creature enters the spell's area for the first time on a turn or starts its turn there"));
        assert!(moon.start && moon.enter && !moon.end && !moon.per_step);
        let wall = triggers(&sp("when a creature enters the wall for the first time on a turn or ends its turn there"));
        assert!(wall.end && wall.enter && !wall.start);
        let spikes = triggers(&sp("it takes 2d4 piercing damage for every 5 feet it travels"));
        assert!(spikes.per_step && !spikes.enter);
        let up = Spell { damage: "2d10".into(), upcast: "1d10".into(), level: 2, ..Default::default() };
        assert_eq!(dice_at(&up, 4), "2d10 + 2d10");
        assert_eq!(dice_at(&up, 2), "2d10");
    }
}
