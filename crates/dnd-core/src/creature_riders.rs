//! What a creature's hit does beyond its damage: a save against poison or
//! paralysis, a grapple with its own escape DC, being swallowed, a life
//! drain that lowers the hit point maximum.

use crate::asks::AskEffect;
use crate::creature_actions::{read, rider_text, PREFIX};
use crate::model::{CombatantKind, Feature};
use crate::play::{ActionResult, RollMode};
use crate::World;

fn number_after(text: &str, lead: &str) -> Option<i32> {
    let at = text.find(lead)? + lead.len();
    text[at..].chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().ok()
}

/// How many it can hold at once, from its words.
fn holds(low: &str) -> usize {
    if low.contains("has ten ") {
        10
    } else if low.contains("has two ") || low.contains("two other creatures") {
        2
    } else if low.contains("isn't already") || low.contains("another target") {
        1
    } else {
        usize::MAX
    }
}

impl World {
    /// The hit point maximum of a combatant goes down (a life drain); it
    /// dies at 0. For a character it lasts until a long rest.
    pub fn drain_max(&mut self, target: &str, amount: i32) -> String {
        if amount <= 0 {
            return String::new();
        }
        let Some(c) = self.campaign.encounter.find(target).cloned() else { return String::new() };
        if let CombatantKind::Pc { id } = &c.kind {
            if let Some(ch) = self.campaign.character_mut(id) {
                ch.hp.max_lost += amount;
            }
            let _ = self.sync_combatant_from_pc(id);
        } else if let Some(cm) = self.campaign.encounter.find_mut(target) {
            cm.hp_max = (cm.hp_max - amount).max(0);
            cm.hp = cm.hp.min(cm.hp_max);
        }
        let left = self.campaign.encounter.find(target).map_or(0, |c| c.hp_max);
        let mut line = format!(" · {}'s hit point maximum is {amount} lower ({left}) until a long rest", c.name);
        if left <= 0 {
            if let Some(cm) = self.campaign.encounter.find_mut(target) {
                cm.hp = 0;
            }
            if let CombatantKind::Pc { id } = &c.kind {
                if let Some(ch) = self.campaign.character_mut(id) {
                    ch.hp.current = 0;
                    ch.death_saves.failures = 3;
                }
            }
            line.push_str(": it dies");
        }
        self.touch();
        line
    }

    /// A creature's hit grapples: with the escape DC its stat block gives.
    fn hit_grapples(&mut self, attacker: &str, target: &str, low: &str, dc: i32) -> String {
        let Some(t) = self.campaign.encounter.find(target).cloned() else { return String::new() };
        for (words, size) in [("large or smaller", "Large"), ("medium or smaller", "Medium"), ("small or smaller", "Small")] {
            if low.contains(words) && crate::grapple::size_rank(&t.size) > crate::grapple::size_rank(size) {
                return format!(" · {} is too big to be grappled", t.name);
            }
        }
        if t.grappled_by == attacker {
            return String::new();
        }
        if self.holding(attacker).len() >= holds(low) {
            return String::new();
        }
        let restrains = low.contains("restrained");
        self.add_condition(target, "grappled");
        if restrains {
            self.add_condition(target, "restrained");
        }
        if let Some(c) = self.campaign.encounter.find_mut(target) {
            c.grappled_by = attacker.into();
            c.escape_dc = dc;
            c.grapple_restrains = restrains;
        }
        format!(" · {} is grappled{} (escape DC {dc})", t.name, if restrains { " and restrained" } else { "" })
    }

    /// After a creature's attack hit: what its words say comes with it.
    pub(crate) fn hit_rider(&mut self, attacker: &str, action: usize, act: &Feature, target: &str, r: &ActionResult, mode: RollMode) -> String {
        let Some((_, hit)) = act.description.split_once("Hit:") else { return String::new() };
        let Some(text) = rider_text(hit) else { return String::new() };
        if self.campaign.encounter.find(target).is_none_or(|t| t.hp <= 0 || t.is_dead()) {
            return String::new();
        }
        let low = text.to_lowercase();
        let mut out = String::new();
        // swallowed: only one it holds already
        if low.contains("or be swallowed") {
            // a purple worm's bite: a save, or down it goes
            let ability = crate::creature_actions::save_in(&crate::creature_actions::tidy(&text));
            if let Some((ability, dc, _)) = ability {
                let effect = AskEffect { combatant: target.into(), source: "Swallow".into(), kind: "save".into(), by: attacker.into(), swallowed: true, ..Default::default() };
                let (_, line) = self.save_against(target, ability, dc, effect);
                out.push_str(&format!(" · {line}"));
            }
            return out;
        } else if low.contains("is swallowed") {
            let held = self.campaign.encounter.find(target).is_some_and(|t| t.grappled_by == attacker);
            if held || !low.contains("grappled by") {
                out.push_str(&self.swallow(attacker, target));
            }
        } else if let Some(dc) = number_after(&low, "escape dc ") {
            out.push_str(&self.hit_grapples(attacker, target, &low, dc));
        }
        let drain = low.contains("hit point maximum is reduced") || low.contains("hit point maximum is reduced by");
        // the necrotic part of the hit, when its words say so
        let taken = if low.contains("necrotic damage taken") { number_before(&r.text, " necrotic").unwrap_or(r.damage as i32) } else { r.damage as i32 };
        if low.contains("saving throw") {
            let Some(cr) = self.creature_of(attacker).cloned() else { return out };
            let Some(sp) = read(crate::creature_actions::plain(&act.name), "", &text, &cr) else { return out };
            let dc = sp.act.as_ref().map_or(0, |a| a.dc);
            if drain {
                let effect = AskEffect { combatant: target.into(), source: sp.name.clone(), kind: "save".into(), by: attacker.into(), max_hp_loss: taken, ..Default::default() };
                let (_, line) = self.save_against(target, &sp.save.trim().to_lowercase(), dc, effect);
                out.push_str(&format!(" · {line}"));
            } else {
                let id = format!("{PREFIX}a:{action}:hit");
                match self.creature_cast(attacker, &id, 1, &[target.to_string()], None, mode, dc, 0) {
                    Ok(more) => out.push_str(&format!(" · {}", more.text)),
                    Err(e) => out.push_str(&format!(" · ({e})")),
                }
            }
            if low.contains("lycanthropy") {
                out.push_str(" · on a failed save it is cursed with lycanthropy (the DM notes it)");
            }
        } else if drain {
            out.push_str(&self.drain_max(target, taken));
            if low.contains("regains hit points equal to") {
                let got = self.heal(attacker, taken);
                if got > 0 {
                    out.push_str(&format!(" · {} regains {got}", self.who_is(attacker)));
                }
            }
        }
        out
    }
}

fn number_before(text: &str, what: &str) -> Option<i32> {
    let at = text.find(what)?;
    let digits: String = text[..at].chars().rev().take_while(|c| c.is_ascii_digit()).collect();
    digits.chars().rev().collect::<String>().parse().ok()
}
