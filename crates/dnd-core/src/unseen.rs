//! Not being seen, by the 2014 SRD: the Hide action (Stealth against each
//! enemy's passive Perception), surprise at the start of a fight, and a
//! charmed creature that can't attack its charmer. Invisible creatures
//! leaving players' maps is in [`crate::view`]. A player's character rolls
//! their own Stealth; the DM's app rolls a creature's.

use crate::asks::AskEffect;
use crate::model::CombatantKind;
use crate::play::ActionResult;
use crate::World;

/// "passive Perception 13" in a stat block's senses.
fn passive_in(senses: &[String]) -> Option<i32> {
    senses.iter().find_map(|s| s.to_ascii_lowercase().strip_prefix("passive perception").and_then(|n| n.trim().parse().ok()))
}

impl World {
    /// Passive Perception against a Stealth roll: Keen Hearing or Keen Sight
    /// give a creature advantage, +5 on a passive check.
    pub fn passive_against_stealth(&self, cid: &str) -> i32 {
        let keen = self.creature_trait(cid, "Keen Hearing").is_some() || self.creature_trait(cid, "Keen Sight").is_some();
        self.passive_perception(cid) + if keen { 5 } else { 0 }
    }

    /// A combatant's passive Wisdom (Perception).
    pub fn passive_perception(&self, cid: &str) -> i32 {
        match self.campaign.encounter.find(cid).map(|c| &c.kind) {
            Some(CombatantKind::Pc { id }) => self.sheet(id).map(|s| s.passive_perception).unwrap_or(10),
            Some(CombatantKind::Creature { template }) => self
                .library
                .creatures
                .get(template)
                .map(|cr| passive_in(&cr.senses).unwrap_or_else(|| 10 + cr.skills.get("perception").copied().unwrap_or_else(|| cr.abilities.modifier("wis"))))
                .unwrap_or(10),
            _ => 10,
        }
    }

    fn is_pc(&self, cid: &str) -> bool {
        self.campaign.encounter.find(cid).is_some_and(|c| c.with_party())
    }

    /// The other side: characters and what they called against everyone else.
    fn enemies_of(&self, cid: &str) -> Vec<String> {
        let mine = self.is_pc(cid);
        self.campaign.encounter.combatants.iter().filter(|o| o.id != cid && o.with_party() != mine && !o.is_down()).map(|o| o.id.clone()).collect()
    }

    /// The Hide action: only out of every enemy's clear sight (invisible,
    /// in darkness it can't see into, or behind three-quarters or total
    /// cover). Stealth against each enemy's passive Perception.
    pub fn hide(&mut self, cid: &str) -> Result<ActionResult, String> {
        let c = self.campaign.encounter.find(cid).cloned().ok_or("no such combatant")?;
        self.can_act(cid)?;
        let has = |k: &str| c.conditions.iter().any(|x| x == k);
        let invisible = has("invisible") && !has("outlined");
        if !invisible {
            for e in self.enemies_of(cid) {
                let cover = self.cover_between(&e, cid);
                if cover < crate::tactics::Cover::ThreeQuarters && self.sees_clearly(&e, cid) && !self.naturally_hidden(cid, &e) {
                    // one they can't see themselves isn't named to them
                    let unseen = self.pc_of(cid).is_some_and(|pc| self.campaign.encounter.find(&e).is_some_and(|o| self.unseen_by(o, &crate::view::Viewer::Character(pc))));
                    let who = if unseen { "Someone you can't see".to_string() } else { self.who_is(&e) };
                    return Err(format!("{who} can see you clearly: hide behind good cover, in darkness, or while invisible"));
                }
            }
        }
        let (total, line) = self.contest_roll(cid, "stealth", "Hide");
        let r = self.hide_lands(cid, total);
        let text = format!("hides: {line} · {r}");
        self.campaign.say(&c.name, text.clone(), "turn");
        self.touch();
        Ok(ActionResult { text, total, ..Default::default() })
    }

    /// Naturally Stealthy: a creature at least one size larger, right beside
    /// them, is enough to hide behind.
    fn naturally_hidden(&self, cid: &str, from: &str) -> bool {
        let Some(me) = self.campaign.encounter.find(cid) else { return false };
        let rank = |s: &str| crate::grapple::size_rank(s);
        self.pc_of(cid).is_some_and(|pc| self.pc_has(&pc, "Naturally Stealthy")) && self.campaign.encounter.combatants.iter().any(|o| o.id != cid && o.id != from && o.hp > 0 && rank(&o.size) > rank(&me.size) && self.within(cid, &o.id, 5))
    }

    /// Blindsense: one who can hear knows where a hidden creature within 10 feet is.
    fn blindsense_near(&self, watcher: &str, cid: &str) -> bool {
        let deaf = self.campaign.encounter.find(watcher).is_some_and(|c| c.conditions.iter().any(|x| x == "deafened"));
        !deaf && self.pc_of(watcher).is_some_and(|pc| self.pc_has(&pc, "Blindsense")) && self.within(watcher, cid, 10)
    }

    /// A Stealth total is in: hidden from the enemies whose passive
    /// Perception is under it. A line for the table.
    fn hide_lands(&mut self, cid: &str, total: i64) -> String {
        let (missed, saw): (Vec<String>, Vec<String>) = self.enemies_of(cid).into_iter().partition(|e| i64::from(self.passive_against_stealth(e) - self.haze_on(e, cid)) < total && !self.blindsense_near(e, cid));
        let saw_names: Vec<String> = saw.iter().map(|e| self.who_is(e)).collect();
        let n = missed.len();
        if let Some(c) = self.campaign.encounter.find_mut(cid) {
            c.hidden_from = missed;
            c.stealth = total;
        }
        match (n, saw_names.is_empty()) {
            (0, _) => "every enemy notices".into(),
            (_, true) => "hidden from every enemy".into(),
            (_, false) => format!("hidden, but {} notice", saw_names.join(", ")),
        }
    }

    /// Hiding ends: it attacked, cast a spell, or the DM says it is found.
    pub fn reveal(&mut self, cid: &str) {
        if let Some(c) = self.campaign.encounter.find_mut(cid) {
            c.hidden_from.clear();
            c.stealth = 0;
        }
    }

    /// The DM hides a combatant from every enemy.
    pub fn hide_from_all(&mut self, cid: &str) {
        let all = self.enemies_of(cid);
        if let Some(c) = self.campaign.encounter.find_mut(cid) {
            c.hidden_from = all;
        }
        self.touch();
    }

    /// Before a fight: the sneaking side (`party` true for the characters)
    /// rolls Stealth. A character's player is asked; creatures are rolled
    /// here. Who notices none of them is surprised.
    pub fn sneak_up(&mut self, party: bool) -> Result<String, String> {
        if self.campaign.encounter.active {
            return Err("surprise is settled before the fight starts".into());
        }
        let sneakers: Vec<String> = self.campaign.encounter.combatants.iter().filter(|c| c.with_party() == party && !c.is_down()).map(|c| c.id.clone()).collect();
        if sneakers.is_empty() {
            return Err("no one on that side to sneak".into());
        }
        for c in &mut self.campaign.encounter.combatants {
            c.sneak = 0;
            c.surprised = false;
        }
        let mut waiting = vec![];
        for s in &sneakers {
            if let Some(pc) = self.roller(s) {
                let call = crate::odds::Call { roll: "skill:stealth", known: true, ..Default::default() };
                let effect = AskEffect { combatant: s.clone(), source: "sneaking up".into(), kind: "sneak".into(), ..Default::default() };
                if self.ask_for(&pc, "skill:stealth", None, &call, effect).is_some() {
                    waiting.push(self.who_is(s));
                    continue;
                }
            }
            let (total, line) = self.contest_roll(s, "stealth", "Sneaking up");
            self.campaign.say("", line, "turn");
            if let Some(c) = self.campaign.encounter.find_mut(s) {
                c.sneak = total.max(1);
            }
        }
        let text = if waiting.is_empty() { self.settle_surprise() } else { format!("sneaking up: waiting for the Stealth of {}", waiting.join(", ")) };
        self.touch();
        Ok(text)
    }

    /// A character's Stealth for surprise came in.
    pub(crate) fn sneak_answered(&mut self, e: &AskEffect, total: i64) -> String {
        if let Some(c) = self.campaign.encounter.find_mut(&e.combatant) {
            c.sneak = total.max(1);
        }
        let waiting = self.campaign.asks.iter().any(|a| a.effect.as_ref().is_some_and(|x| x.kind == "sneak" && x.combatant != e.combatant));
        if waiting {
            format!("{} sneaks: {total}", self.who_is(&e.combatant))
        } else {
            self.settle_surprise()
        }
    }

    /// Who notices no sneaker (passive Perception under every Stealth) is
    /// surprised: no reaction until its first turn ends.
    fn settle_surprise(&mut self) -> String {
        let sneakers: Vec<(String, i64)> = self.campaign.encounter.combatants.iter().filter(|c| c.sneak > 0).map(|c| (c.id.clone(), c.sneak)).collect();
        let Some((first, _)) = sneakers.first().cloned() else { return String::new() };
        let party = self.is_pc(&first);
        let others: Vec<String> = self.campaign.encounter.combatants.iter().filter(|c| c.with_party() != party && !c.is_down()).map(|c| c.id.clone()).collect();
        let mut caught = vec![];
        for o in others {
            let pp = i64::from(self.passive_against_stealth(&o));
            let surprised = sneakers.iter().all(|(who, s)| pp - i64::from(self.haze_on(&o, who)) < *s);
            if surprised {
                caught.push(self.who_is(&o));
            }
            if let Some(c) = self.campaign.encounter.find_mut(&o) {
                c.surprised = surprised;
                c.reaction_used |= surprised;
            }
        }
        let line = if caught.is_empty() { "no one is surprised".to_string() } else { format!("surprised: {}", caught.join(", ")) };
        self.campaign.say("", line.clone(), "turn");
        line
    }

    /// The DM marks a combatant surprised, or not.
    pub fn set_surprised(&mut self, cid: &str, on: bool) {
        if let Some(c) = self.campaign.encounter.find_mut(cid) {
            c.surprised = on;
            c.reaction_used = on;
        }
        self.touch();
    }

    /// Charmed by `target` (a spell or ability the table knows of): no
    /// attack, nor harmful spell, against it.
    pub(crate) fn charm_allows(&self, attacker: &str, target: &str) -> Result<(), String> {
        if attacker == target {
            return Ok(());
        }
        let charmed = self.effects_on(attacker).into_iter().any(|e| e.by == target && e.conditions.iter().any(|k| k == "charmed"));
        if charmed {
            return Err(format!("charmed by {}: you can't attack it or harm it with magic", self.who_is(target)));
        }
        Ok(())
    }

    /// A player hides, on their turn in a fight.
    pub fn pc_hide(&mut self, character: &str) -> Result<ActionResult, String> {
        let cid = self.my_turn_if_fighting(character)?.filter(|_| self.campaign.encounter.active).ok_or("hiding is for your turn in a fight")?;
        let cost = self.budget_hide(&cid, character)?;
        self.costing(&cid.clone(), cost, |w| w.hide(&cid))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn passive_perception_comes_from_the_senses() {
        assert_eq!(super::passive_in(&["darkvision 60 ft.".into(), "passive Perception 13".into()]), Some(13));
        assert_eq!(super::passive_in(&[]), None);
    }
}
