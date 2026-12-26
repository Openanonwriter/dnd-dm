//! Features set off on their own (an `effect` with `when`): on a weapon hit,
//! after being hit (a reaction), at the start or end of the character's
//! turn, on dropping a foe, after a save, or always around them (an aura).
//! Each uses the effect's fields as a spell would (see
//! [`crate::feature_effects`]). Dice stay the player's: one that rolls dice
//! where no roll of theirs is under way is made ready for them to use
//! instead, and so is one that `ask`s.

use crate::feature_effects::{as_spell, numbers, rolls_dice};
use crate::model::{CombatantKind, FeatureEffect, SpellOn};
use crate::sheet::{ExtraDamage, FeatureLine, Sheet};
use crate::World;

/// The sheet's features set off by `when`.
pub fn triggers<'a>(sheet: &'a Sheet, when: &'a str) -> impl Iterator<Item = &'a FeatureLine> + 'a {
    sheet.features.iter().filter(move |f| f.effect.as_ref().is_some_and(|e| e.when == when))
}

/// Whether an effect's numbers roll dice.
fn has_dice(e: &FeatureEffect) -> bool {
    [&e.damage, &e.heal, &e.temp_hp].iter().any(|s| rolls_dice(s))
}

/// The weapon the effect wants, against the one used.
fn weapon_fits(e: &FeatureEffect, melee: bool) -> bool {
    match e.weapon.as_str() {
        "melee" => melee,
        "ranged" => !melee,
        _ => true,
    }
}

/// The spell id an aura's effect is kept under on those it reaches.
fn aura_id(pc: &str, feature: &str) -> String {
    format!("aura:{pc}:{feature}")
}

impl World {
    /// Whether a character's trigger may go off now: what it needs holds, a
    /// use is left, and not twice in a turn when once is all.
    fn trigger_ok(&self, character: &str, sheet: &Sheet, f: &FeatureLine) -> bool {
        let Some(e) = f.effect.as_ref() else { return false };
        if !e.only_if.trim().is_empty() {
            let Some(ch) = self.campaign.character(character) else { return false };
            if !crate::expr::eval_cond(&e.only_if, &crate::requirements::env(ch, sheet)).unwrap_or(false) {
                return false;
            }
        }
        if crate::features::pool_of(sheet, &f.name).is_some() && self.uses_left(character, &f.name) == 0 {
            return false;
        }
        let me = self.pc_combatant(character);
        let c = me.as_deref().and_then(|m| self.campaign.encounter.find(m));
        if e.once_per_turn && c.is_some_and(|c| c.struck.contains(&f.name)) {
            return false;
        }
        if (e.reaction || e.when == "hit_taken") && c.is_some_and(|c| c.reaction_used) {
            return false;
        }
        true
    }

    /// What a trigger's targets are: itself for `self`, else those given.
    fn trigger_targets(&self, e: &FeatureEffect, me: Option<&str>, given: &[String]) -> Vec<String> {
        match (e.targets.as_str(), me) {
            ("self", Some(m)) => vec![m.to_string()],
            _ if e.area.is_some() => match me {
                Some(m) => self.around(m, e.area.as_ref().map(|a| a.size).unwrap_or(0) as i32, &e.targets),
                None => Vec::new(),
            },
            _ => given.to_vec(),
        }
    }

    /// Those within `feet` of a combatant: its allies for `ally`, its
    /// enemies for `creature`, anyone (but itself) otherwise.
    fn around(&self, me: &str, feet: i32, who: &str) -> Vec<String> {
        let mine = self.campaign.encounter.find(me).map(|c| matches!(c.kind, CombatantKind::Pc { .. })).unwrap_or(true);
        self.campaign
            .encounter
            .combatants
            .iter()
            .filter(|c| c.id != me && c.hp > 0 && c.visible)
            .filter(|c| {
                let pc = matches!(c.kind, CombatantKind::Pc { .. });
                match who {
                    "ally" => pc == mine,
                    "creature" => pc != mine,
                    _ => true,
                }
            })
            .filter(|c| self.within(me, &c.id, feet))
            .map(|c| c.id.clone())
            .collect()
    }

    /// Set a trigger off: spend its use (and reaction), mark it for the
    /// turn, and resolve its effect. A line for the log.
    pub(crate) fn fire(&mut self, character: &str, f: &FeatureLine, targets: &[String]) -> String {
        let (Some(sheet), Some(ch)) = (self.sheet(character), self.campaign.character(character).cloned()) else { return String::new() };
        let Some(e) = f.effect.as_deref() else { return String::new() };
        let me = self.pc_combatant(character);
        let targets = self.trigger_targets(e, me.as_deref(), targets);
        let env = crate::requirements::env(&ch, &sheet);
        let Some(spell) = as_spell(f, Some(&env)) else { return String::new() };
        let Ok((dc, attack, ability_mod)) = numbers(&sheet, &env, e, &f.name) else { return String::new() };
        self.spent_trigger(character, f);
        match self.resolve_feature(character, me, &spell, &targets, dc, attack, ability_mod) {
            Ok(parts) if parts.is_empty() => f.name.clone(),
            Ok(parts) => format!("{}: {}", f.name, parts.join(", ")),
            Err(err) => format!("{}: {err}", f.name),
        }
    }

    /// What going off costs: a use, the reaction, its once a turn.
    fn spent_trigger(&mut self, character: &str, f: &FeatureLine) {
        let Some(e) = f.effect.as_deref() else { return };
        let Some(sheet) = self.sheet(character) else { return };
        if crate::features::pool_of(&sheet, &f.name).is_some() {
            self.spend_use(character, &f.name, 1);
        }
        if let Some(m) = self.pc_combatant(character) {
            if e.reaction || e.when == "hit_taken" {
                self.spend_reaction(&m);
            }
            if let Some(c) = self.campaign.encounter.find_mut(&m) {
                if e.once_per_turn && !c.struck.contains(&f.name) {
                    c.struck.push(f.name.clone());
                }
            }
        }
        if let Some(c) = self.campaign.character_mut(character) {
            c.ready.retain(|x| x != &f.name);
        }
    }

    /// Set off now, or made ready for the player: one that asks, or that
    /// rolls dice outside a roll of theirs, waits for them. A line for the log.
    fn fire_or_ready(&mut self, character: &str, f: &FeatureLine, targets: &[String]) -> String {
        let Some(e) = f.effect.as_deref() else { return String::new() };
        if e.ask || has_dice(e) {
            let Some(c) = self.campaign.character_mut(character) else { return String::new() };
            if !c.ready.contains(&f.name) {
                c.ready.push(f.name.clone());
            }
            return format!("{} is ready to use", f.name);
        }
        self.fire(character, f, targets)
    }

    /// `on_hit`: the extra damage a character's weapon hit adds (one with no
    /// save), as Divine Strike's is.
    pub(crate) fn hit_extras(&self, character: &str, sheet: &Sheet, melee: bool) -> Vec<ExtraDamage> {
        let Some(ch) = self.campaign.character(character) else { return Vec::new() };
        let env = crate::requirements::env(ch, sheet);
        triggers(sheet, "on_hit")
            .filter(|f| self.trigger_ok(character, sheet, f))
            .filter_map(|f| {
                let e = f.effect.as_deref()?;
                (weapon_fits(e, melee) && e.save.is_empty() && !e.damage.is_empty() && !e.ask).then(|| ExtraDamage { dice: crate::feature_effects::fill(&e.damage, &env), damage_type: e.damage_type.clone(), source: f.name.clone() })
            })
            .collect()
    }

    /// After a weapon hit: the uses the extra damage spent, and the
    /// triggers that do more than damage (a save, a condition, healing).
    /// A line for the log.
    pub(crate) fn after_hit(&mut self, character: &str, sheet: &Sheet, target: &str, melee: bool, extras: &[ExtraDamage]) -> String {
        let mut said = Vec::new();
        for f in triggers(sheet, "on_hit").cloned().collect::<Vec<_>>() {
            let Some(e) = f.effect.as_deref() else { continue };
            if extras.iter().any(|x| x.source == f.name) {
                self.spent_trigger(character, &f);
                continue;
            }
            let damage_only = e.save.is_empty() && !e.damage.is_empty();
            if damage_only || !weapon_fits(e, melee) || !self.trigger_ok(character, sheet, &f) {
                continue;
            }
            if e.ask {
                said.push(self.fire_or_ready(character, &f, &[target.to_string()]));
            } else {
                // dice here are part of the player's attack
                said.push(self.fire(character, &f, &[target.to_string()]));
            }
        }
        said.retain(|s| !s.is_empty());
        said.iter().map(|s| format!(" · {s}")).collect()
    }

    /// `hit_taken`: the character's reactions to the hit they just took.
    pub(crate) fn hit_taken_options(&self, character: &str, sheet: &Sheet, ranged: bool) -> Vec<String> {
        triggers(sheet, "hit_taken").filter(|f| f.effect.as_deref().is_some_and(|e| weapon_fits(e, !ranged)) && self.trigger_ok(character, sheet, f)).map(|f| f.name.clone()).collect()
    }

    /// Use a `hit_taken` reaction: on themself (`self`), or on who hit them.
    pub(crate) fn hit_taken_use(&mut self, character: &str, feature: &str, attacker: &str) -> Option<String> {
        let sheet = self.sheet(character)?;
        let f = triggers(&sheet, "hit_taken").find(|f| f.name == feature)?.clone();
        let line = self.fire(character, &f, &[attacker.to_string()]);
        Some(line)
    }

    /// `turn_start` / `turn_end`, for the combatant whose turn it is.
    pub(crate) fn turn_triggers(&mut self, combatant: &str, when: &str) {
        let Some(pc) = self.pc_of(combatant) else {
            self.creature_turn_triggers(combatant, when);
            return;
        };
        let Some(sheet) = self.sheet(&pc) else { return };
        if when == "turn_end" {
            // what waited for them this turn is gone
            if let Some(c) = self.campaign.character_mut(&pc) {
                c.ready.clear();
            }
        }
        let name = sheet.name.clone();
        for f in triggers(&sheet, when).cloned().collect::<Vec<_>>() {
            if !self.trigger_ok(&pc, &sheet, &f) {
                continue;
            }
            let line = self.fire_or_ready(&pc, &f, &[]);
            if !line.is_empty() {
                self.campaign.say(&name, line, "feature");
            }
        }
    }

    /// `drop_foe`: a character's foes just dropped to 0.
    pub(crate) fn drop_triggers(&mut self, character: &str, down: &[String]) -> String {
        if down.is_empty() {
            return String::new();
        }
        let Some(sheet) = self.sheet(character) else { return String::new() };
        let mut said = Vec::new();
        for f in triggers(&sheet, "drop_foe").cloned().collect::<Vec<_>>() {
            if self.trigger_ok(character, &sheet, &f) {
                said.push(self.fire_or_ready(character, &f, down));
            }
        }
        said.retain(|s| !s.is_empty());
        said.iter().map(|s| format!(" · {s}")).collect()
    }

    /// `on_save`: after a character's save, made or failed; `by` is the
    /// combatant whose effect they saved against, if known.
    pub(crate) fn save_triggers(&mut self, character: &str, made: bool, by: &str) -> String {
        let Some(sheet) = self.sheet(character) else { return String::new() };
        let mut said = Vec::new();
        let by: Vec<String> = if by.is_empty() { Vec::new() } else { vec![by.to_string()] };
        for f in triggers(&sheet, "on_save").cloned().collect::<Vec<_>>() {
            let fits = f.effect.as_deref().is_some_and(|e| e.made.is_none_or(|m| m == made));
            if fits && self.trigger_ok(character, &sheet, &f) {
                // dice here follow the player's save
                let line = if f.effect.as_deref().is_some_and(|e| e.ask) { self.fire_or_ready(character, &f, &by) } else { self.fire(character, &f, &by) };
                said.push(line);
            }
        }
        said.retain(|s| !s.is_empty());
        said.join(" · ")
    }

    /// `aura`: what a character's auras give those within reach (its
    /// `modifiers` and `condition`, no save), kept up as they move and
    /// taken off as they leave it, or the fight ends, or the character
    /// can't act.
    pub(crate) fn settle_auras(&mut self) {
        let active = self.campaign.encounter.active;
        let mut want: Vec<(String, SpellOn)> = Vec::new();
        if active {
            for c in self.campaign.encounter.combatants.clone() {
                let CombatantKind::Pc { id } = &c.kind else { continue };
                let down = c.hp <= 0 || c.conditions.iter().any(|x| matches!(x.as_str(), "incapacitated" | "paralyzed" | "petrified" | "stunned" | "unconscious"));
                if down {
                    continue;
                }
                let Some(sheet) = self.sheet(id) else { continue };
                for f in triggers(&sheet, "aura") {
                    if !self.trigger_ok(id, &sheet, f) {
                        continue;
                    }
                    let Some(e) = f.effect.as_deref() else { continue };
                    let feet = e.area.as_ref().map(|a| a.size as i32).or_else(|| e.range.split_whitespace().next().and_then(|n| n.parse().ok())).unwrap_or(10);
                    let mut reach = self.around(&c.id, feet, if e.targets.is_empty() { "ally" } else { &e.targets });
                    if e.targets.is_empty() || e.targets == "self" {
                        reach.push(c.id.clone());
                    }
                    if e.targets == "self" {
                        reach.retain(|x| x == &c.id);
                    }
                    let conditions: Vec<String> = e.condition.split(',').map(|x| x.trim().to_lowercase()).filter(|x| !x.is_empty()).collect();
                    for t in reach {
                        want.push((t, SpellOn { spell: aura_id(id, &f.name), name: f.name.clone(), by: c.id.clone(), by_pc: id.clone(), by_name: c.name.clone(), conditions: conditions.clone(), modifiers: e.modifiers.clone(), ..Default::default() }));
                    }
                }
            }
        }
        if active {
            want.extend(self.creature_auras());
        }
        // what is on now
        let mut have: Vec<(String, String, u64)> = Vec::new();
        for c in &self.campaign.encounter.combatants {
            for x in self.effects_on(&c.id) {
                if x.spell.starts_with("aura:") {
                    have.push((c.id.clone(), x.spell.clone(), x.id));
                }
            }
        }
        for (cid, spell, id) in &have {
            if !want.iter().any(|(t, s)| t == cid && &s.spell == spell) {
                self.end_effect_quietly(*id);
            }
        }
        for (t, s) in want {
            if !have.iter().any(|(cid, spell, _)| cid == &t && spell == &s.spell) {
                self.put_effect(&t, s);
            }
        }
    }
}

/// A creature's traits set off by `when`.
fn creature_triggers(w: &World, combatant: &str, when: &str) -> Vec<crate::model::Feature> {
    let Some(c) = w.campaign.encounter.find(combatant) else { return Vec::new() };
    let CombatantKind::Creature { template } = &c.kind else { return Vec::new() };
    w.library.creatures.get(template).map(|cr| cr.traits.iter().filter(|t| t.effect.as_ref().is_some_and(|e| e.when == when)).cloned().collect()).unwrap_or_default()
}

impl World {
    /// Whether a creature's trigger may go off now: it can act (an aura or a
    /// turn's start needs it up), what it needs holds, not twice a turn when
    /// once is all, and its reaction is there when it takes one.
    fn creature_trigger_ok(&self, combatant: &str, t: &crate::model::Feature) -> bool {
        let (Some(c), Some(e)) = (self.campaign.encounter.find(combatant), t.effect.as_deref()) else { return false };
        let out = c.hp <= 0 || c.conditions.iter().any(|x| matches!(x.as_str(), "incapacitated" | "paralyzed" | "petrified" | "stunned" | "unconscious"));
        if out {
            return false;
        }
        if !e.only_if.trim().is_empty() {
            let CombatantKind::Creature { template } = &c.kind else { return false };
            let Some(cr) = self.library.creatures.get(template) else { return false };
            if !crate::expr::eval_cond(&e.only_if, &crate::feature_effects::creature_env(cr)).unwrap_or(false) {
                return false;
            }
        }
        if e.once_per_turn && c.struck.contains(&t.name) {
            return false;
        }
        !((e.reaction || e.when == "hit_taken") && c.reaction_used)
    }

    /// Set a creature's trigger off: the DM app rolls its dice. One that
    /// `ask`s is only named in the log, for the DM to use. A line for the log.
    fn creature_fire(&mut self, combatant: &str, t: &crate::model::Feature, given: &[String]) -> String {
        let Some(e) = t.effect.as_deref() else { return String::new() };
        if !self.creature_trigger_ok(combatant, t) {
            return String::new();
        }
        if e.ask {
            return format!("{} can be used now (the DM chooses)", t.name);
        }
        let Some(spell) = self.spell_for(combatant, &crate::feature_effects::spell_id(&t.name)) else { return String::new() };
        let targets = self.trigger_targets(e, Some(combatant), given);
        if let Some(c) = self.campaign.encounter.find_mut(combatant) {
            if e.once_per_turn {
                c.struck.push(t.name.clone());
            }
        }
        if e.reaction || e.when == "hit_taken" {
            self.spend_reaction(combatant);
        }
        match self.resolve_creature_feature(combatant, &spell, &targets) {
            Ok(parts) if parts.is_empty() => t.name.clone(),
            Ok(parts) => format!("{}: {}", t.name, parts.join(", ")),
            Err(err) => format!("{}: {err}", t.name),
        }
    }

    /// Every one of a creature's triggers for `when` (with a weapon that is
    /// melee or not, where it matters). Lines for the log, joined.
    pub(crate) fn creature_fires(&mut self, combatant: &str, when: &str, melee: Option<bool>, given: &[String]) -> String {
        let mut said = Vec::new();
        for t in creature_triggers(self, combatant, when) {
            if let (Some(m), Some(e)) = (melee, t.effect.as_deref()) {
                if !weapon_fits(e, m) {
                    continue;
                }
            }
            said.push(self.creature_fire(combatant, &t, given));
        }
        said.retain(|s| !s.is_empty());
        said.iter().map(|s| format!(" · {s}")).collect()
    }

    /// A creature's start or end of turn.
    pub(crate) fn creature_turn_triggers(&mut self, combatant: &str, when: &str) {
        let line = self.creature_fires(combatant, when, None, &[]);
        if !line.is_empty() {
            let name = self.who_is(combatant);
            self.campaign.say(&name, line.trim_start_matches(" · ").to_string(), "feature");
        }
    }

    /// A creature's auras: what they give those around it, as a character's.
    pub(crate) fn creature_auras(&self) -> Vec<(String, SpellOn)> {
        let mut want = Vec::new();
        for c in &self.campaign.encounter.combatants {
            if !matches!(c.kind, CombatantKind::Creature { .. }) {
                continue;
            }
            for t in creature_triggers(self, &c.id, "aura") {
                if !self.creature_trigger_ok(&c.id, &t) {
                    continue;
                }
                let Some(e) = t.effect.as_deref() else { continue };
                let feet = e.area.as_ref().map(|a| a.size as i32).or_else(|| e.range.split_whitespace().next().and_then(|n| n.parse().ok())).unwrap_or(10);
                let mut reach = self.around(&c.id, feet, if e.targets.is_empty() { "ally" } else { &e.targets });
                if e.targets.is_empty() || e.targets == "self" {
                    reach.push(c.id.clone());
                }
                if e.targets == "self" {
                    reach.retain(|x| x == &c.id);
                }
                let conditions: Vec<String> = e.condition.split(',').map(|x| x.trim().to_lowercase()).filter(|x| !x.is_empty()).collect();
                for r in reach {
                    want.push((r, SpellOn { spell: aura_id(&c.id, &t.name), name: t.name.clone(), by: c.id.clone(), by_name: c.name.clone(), conditions: conditions.clone(), modifiers: e.modifiers.clone(), ..Default::default() }));
                }
            }
        }
        want
    }
}

impl World {
    /// A creature's `on_save` triggers, after its save. A line for the log.
    pub(crate) fn creature_save_fires(&mut self, combatant: &str, made: bool, by: &str) -> String {
        let given: Vec<String> = if by.is_empty() { Vec::new() } else { vec![by.to_string()] };
        let mut said = Vec::new();
        for t in creature_triggers(self, combatant, "on_save") {
            if t.effect.as_deref().is_some_and(|e| e.made.is_none_or(|m| m == made)) {
                said.push(self.creature_fire(combatant, &t, &given));
            }
        }
        said.retain(|s| !s.is_empty());
        said.iter().map(|s| format!(" · {s}")).collect()
    }
}
