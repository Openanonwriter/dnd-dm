//! Spells on creatures: the conditions and numbers a spell brings to its
//! targets (Hold Person, Bless, Mage Armor, Hunter's Mark), how long they
//! last, and how they end. A player character's are kept on the character,
//! so the sheet counts them in and fight after fight they stay; a
//! creature's are on its combatant.

use crate::expr::{self, Env};
use crate::model::{Combatant, CombatantKind, ModOp, Modifier, Spell, SpellOn};
use crate::World;

/// A spell's hold as it starts, before it lands on anyone: `None` when the
/// spell brings nothing to keep (Fire Bolt). `slot` goes into its numbers
/// (Aid: `5 * (slot - 1)`).
pub fn hold_of(spell: &Spell, slot: u32, dc: i32) -> Option<SpellOn> {
    let conditions: Vec<String> = spell.condition.split(',').map(|c| c.trim().to_lowercase()).filter(|c| !c.is_empty()).collect();
    let act = spell.act.as_deref().cloned().unwrap_or_default();
    let rules = crate::lingering::rules_of(spell);
    if conditions.is_empty() && spell.modifiers.is_empty() && spell.mark.trim().is_empty() && rules.is_empty() {
        return None;
    }
    let (free_by, free_dc) = crate::lingering::free_of(&spell.description).map(|(by, n)| (by, if n > 0 { n } else { dc })).unwrap_or_default();
    let modifiers = spell
        .modifiers
        .iter()
        .map(|m| Modifier { value: with_slot(&m.value, slot), condition: m.condition.clone(), source: spell.name.clone(), ..m.clone() })
        .collect();
    Some(SpellOn {
        // a creature's action goes by its name: the same one twice doesn't add up
        spell: if spell.act.is_some() { format!("{}{}", crate::creature_actions::PREFIX, crate::model::Character::slug(&spell.name)) } else { spell.id.clone() },
        name: spell.name.clone(),
        concentration: spell.concentration,
        rounds_left: crate::spellfx::rounds(spell).or_else(|| rounds_said(spell)).filter(|_| !act.their_turn),
        until_turn_end: act.my_turn,
        own_turns: act.their_turn.then_some(1),
        ends_on_damage: act.ends_on_damage,
        plain: spell.act.is_some() && !act.magic,
        worse: act.worse,
        later_dc: act.hardens,
        rules,
        free_by,
        free_dc,
        conditions,
        modifiers,
        repeat_save: if spell.repeat_save { spell.save.trim().to_lowercase() } else { String::new() },
        repeat_damage: if spell.repeat_save { repeat_damage(spell, slot) } else { String::new() },
        dc,
        mark: spell.mark.trim().to_string(),
        ..Default::default()
    })
}

/// How long an instantaneous spell's hold lasts, when its text says:
/// "incapacitated until the start of your next turn", "stuck for 1 minute".
fn rounds_said(spell: &Spell) -> Option<u32> {
    if spell.act.is_some() || !spell.duration.trim().to_lowercase().starts_with("instant") {
        return None;
    }
    if spell.description.contains("until the start of your next turn") {
        return Some(1);
    }
    let said = crate::creature_actions::time_in(&spell.description)?;
    crate::spellfx::rounds(&Spell { duration: said, ..Default::default() })
}

/// `slot` in a formula, as the number it was cast with.
/// "must succeed on a Wisdom saving throw or take 4d10 psychic damage", said
/// of each of the target's turns: the dice (more with a higher slot) and type.
fn repeat_damage(spell: &Spell, slot: u32) -> String {
    let text = spell.description.to_lowercase();
    let Some(s) = text.split(". ").find(|s| s.contains("each of the target's turns") && s.contains("saving throw or take ")) else { return String::new() };
    let rest = &s[s.find("saving throw or take ").unwrap_or(0) + "saving throw or take ".len()..];
    let mut words = rest.split_whitespace();
    let (Some(dice), Some(kind)) = (words.next(), words.next()) else { return String::new() };
    let Some((n, die)) = dice.split_once('d').and_then(|(n, d)| Some((n.parse::<u32>().ok()?, d.parse::<u32>().ok()?))) else { return String::new() };
    // "the damage increases by 1d10 for each slot level above 4th"
    let up = spell.higher_levels.to_lowercase();
    let more = up.find("increases by ").and_then(|at| up[at + "increases by ".len()..].split('d').next()?.trim().parse::<u32>().ok()).filter(|_| up.contains("for each slot level above")).unwrap_or(0);
    format!("{}d{die} {}", n + more * slot.saturating_sub(spell.level), kind.trim_matches(|c: char| !c.is_alphabetic()))
}

fn with_slot(value: &str, slot: u32) -> String {
    let mut out = String::new();
    let mut word = String::new();
    for ch in value.chars().chain(std::iter::once(' ')) {
        if ch.is_alphanumeric() || ch == '_' || ch == '.' {
            word.push(ch);
            continue;
        }
        if word == "slot" {
            out.push_str(&slot.to_string());
        } else {
            out.push_str(&word);
        }
        word.clear();
        out.push(ch);
    }
    out.pop();
    out
}

/// The numbers a creature's spells give one of its stats: what they add,
/// and the least it can be (Barkskin), in a creature's own terms.
fn creature_num(c: &Combatant, env: &Env, targets: &[&str]) -> (i32, Option<i32>, f64) {
    let (mut add, mut least, mut times) = (0, None::<i32>, 1.0);
    for m in c.spell_effects.iter().flat_map(|e| &e.modifiers).filter(|m| targets.contains(&m.target.as_str())) {
        if !m.condition.trim().is_empty() && !expr::eval(&m.condition, env, expr::Mode::Average, None).map(|v| v.value != 0.0).unwrap_or(false) {
            continue;
        }
        let Ok(v) = expr::eval(&m.value, env, expr::Mode::Average, None) else { continue };
        // dice (Bless) are rolled with the roll, not counted here
        if has_dice(&m.value) {
            continue;
        }
        match m.op {
            ModOp::Add => add += v.value.round() as i32,
            ModOp::Max => least = Some(least.map_or(v.value.round() as i32, |l| l.max(v.value.round() as i32))),
            ModOp::Mul => times *= v.value,
            _ => {}
        }
    }
    (add, least, times)
}

fn has_dice(value: &str) -> bool {
    let b = value.as_bytes();
    b.windows(2).any(|w| w[0] == b'd' && w[1].is_ascii_digit()) && b.iter().any(|c| c.is_ascii_digit())
}

/// Dice a creature's spells add to a roll (`1d4` for Bless, `-1d4` for Bane).
pub(crate) fn creature_dice(c: &Combatant, targets: &[&str]) -> String {
    let dice: Vec<String> = c.spell_effects.iter().flat_map(|e| &e.modifiers).filter(|m| m.op == ModOp::Add && targets.contains(&m.target.as_str()) && has_dice(&m.value)).map(|m| m.value.trim().to_string()).collect();
    join_dice(&dice)
}

/// Dice a creature's spells add to its damage. A damage type in the note is
/// damage of its own; the rest is the weapon's.
pub(crate) fn creature_damage(c: &Combatant, targets: &[&str]) -> Vec<crate::sheet::ExtraDamage> {
    let one = |m: &Modifier, source: &str| {
        let kind = m.note.trim().to_lowercase();
        let damage_type = if crate::creature_book::DAMAGE_TYPES.contains(&kind.as_str()) { kind } else { String::new() };
        crate::sheet::ExtraDamage { dice: m.value.trim().to_string(), damage_type, source: source.to_string(), on_20: false }
    };
    let all = c.spell_effects.iter().flat_map(|e| e.modifiers.iter().map(move |m| (m, e.name.as_str())));
    let (typed, plain): (Vec<_>, Vec<_>) = all.filter(|(m, _)| m.op == ModOp::Add && targets.contains(&m.target.as_str()) && has_dice(&m.value)).map(|(m, s)| one(m, s)).partition(|x| !x.damage_type.is_empty());
    let mut out = typed;
    let dice = join_dice(&plain.into_iter().map(|x| x.dice).collect::<Vec<_>>());
    if !dice.is_empty() {
        out.push(crate::sheet::ExtraDamage { dice, damage_type: String::new(), source: "spells".into(), on_20: false });
    }
    out
}

/// "1d4 + -1d4" read right: "1d4 - 1d4".
pub(crate) fn join_dice(dice: &[String]) -> String {
    let mut s = String::new();
    for d in dice.iter().map(|d| d.trim()).filter(|d| !d.is_empty()) {
        match (s.is_empty(), d.strip_prefix('-')) {
            (true, _) => s.push_str(d),
            (false, Some(rest)) => s.push_str(&format!(" - {}", rest.trim())),
            (false, None) => s.push_str(&format!(" + {}", d.trim_start_matches('+').trim())),
        }
    }
    s
}

impl World {
    /// What spells are on this combatant now: a player's from their character.
    pub fn effects_on(&self, combatant: &str) -> Vec<SpellOn> {
        match self.pc_of(combatant) {
            Some(pc) => self.campaign.character(&pc).map(|c| c.spell_effects.clone()).unwrap_or_default(),
            None => self.campaign.encounter.find(combatant).map(|c| c.spell_effects.clone()).unwrap_or_default(),
        }
    }

    fn creature_env(&self, c: &Combatant) -> Env {
        let mut env = Env::new();
        if let CombatantKind::Creature { template } = &c.kind {
            if let Some(cr) = self.library.creatures.get(template) {
                for k in crate::model::ABILITY_KEYS {
                    env.set(format!("{k}_mod"), cr.abilities.modifier(k) as f64);
                }
            }
        }
        for k in &c.conditions {
            env.set(crate::sheet::norm(k), 1.0);
        }
        env
    }

    /// A combatant's armour class with its spells: a character's from their
    /// sheet, a creature's from its stat block and what is on it.
    pub fn armor_class(&self, c: &Combatant) -> i32 {
        if matches!(c.kind, CombatantKind::Pc { .. }) || c.spell_effects.is_empty() {
            return c.ac;
        }
        let env = self.creature_env(c);
        let (add, least, _) = creature_num(c, &env, &["ac", "ac.base"]);
        least.map_or(c.ac, |l| c.ac.max(l)) + add
    }

    /// A creature's speed with its spells (Haste doubles it).
    pub(crate) fn creature_speed(&self, c: &Combatant, base: u32) -> u32 {
        if c.spell_effects.is_empty() {
            return base;
        }
        let env = self.creature_env(c);
        let (add, _, times) = creature_num(c, &env, &["speed"]);
        ((base as f64 * times).round() as i32 + add).max(0) as u32
    }

    /// What a creature's spells add to a save of this ability, in numbers.
    pub(crate) fn creature_save_extra(&self, c: &Combatant, ability: &str) -> i32 {
        if c.spell_effects.is_empty() {
            return 0;
        }
        let env = self.creature_env(c);
        creature_num(c, &env, &[&format!("save.{ability}"), "save.all"]).0
    }

    /// The advantage and disadvantage a creature's spells give it, as a
    /// sheet's would (Haste on Dexterity saves).
    pub(crate) fn creature_edges(&self, c: &Combatant) -> Vec<crate::sheet::Edge> {
        c.spell_effects
            .iter()
            .flat_map(|e| e.modifiers.iter().map(move |m| (e, m)))
            .filter(|(_, m)| matches!(m.op, ModOp::Advantage | ModOp::Disadvantage))
            .map(|(e, m)| crate::sheet::Edge { target: m.target.clone(), advantage: m.op == ModOp::Advantage, when: m.note.trim().to_string(), source: e.name.clone() })
            .collect()
    }

    pub(crate) fn next_effect_id(&self) -> u64 {
        let c = &self.campaign;
        let on_pcs = c.characters.iter().flat_map(|x| &x.spell_effects);
        let on_creatures = c.encounter.combatants.iter().flat_map(|x| &x.spell_effects);
        on_pcs.chain(on_creatures).map(|e| e.id).max().unwrap_or(0) + 1
    }

    /// A spell takes hold of a combatant: its conditions are added (none a
    /// creature is immune to), its numbers count from now on. The same
    /// spell on them already gives way to this one. A note for the log
    /// line: ", paralyzed".
    pub fn put_effect(&mut self, combatant: &str, mut e: SpellOn) -> String {
        let Some(c) = self.campaign.encounter.find(combatant) else { return String::new() };
        let name = c.name.clone();
        // the slot the spell was just cast with
        if e.level == 0 && e.spell == self.cast_level.0 {
            e.level = self.cast_level.1;
        }
        let old: Vec<u64> = self.effects_on(combatant).iter().filter(|x| x.spell == e.spell).map(|x| x.id).collect();
        for id in old {
            self.end_effect_quietly(id);
        }
        let mut added = Vec::new();
        for k in &e.conditions {
            if self.add_condition(combatant, k) {
                added.push(k.clone());
            }
        }
        if !e.conditions.is_empty() && added.is_empty() && e.modifiers.is_empty() && e.mark.is_empty() && e.rules.is_empty() {
            return format!(" ({name} is immune)");
        }
        e.conditions = added.clone();
        self.effect_starts(combatant, &mut e);
        e.id = self.next_effect_id();
        let hp_up = hp_bonus(&e);
        match self.pc_of(combatant) {
            Some(pc) => {
                let before = self.sheet(&pc).map(|s| s.hp_max).unwrap_or(0);
                if let Some(ch) = self.campaign.character_mut(&pc) {
                    ch.spell_effects.push(e);
                }
                let after = self.sheet(&pc).map(|s| s.hp_max).unwrap_or(0);
                // Aid: the maximum and the hit points now go up together
                if let Some(ch) = self.campaign.character_mut(&pc).filter(|_| after > before) {
                    ch.hp.current += after - before;
                }
                self.sync_combatant_from_pc(&pc);
            }
            None => {
                if let Some(c) = self.campaign.encounter.find_mut(combatant) {
                    c.spell_effects.push(e);
                    if hp_up > 0 {
                        c.hp_max += hp_up;
                        c.hp += hp_up;
                    }
                }
            }
        }
        if added.is_empty() {
            String::new()
        } else {
            format!(", {}", added.join(", "))
        }
    }

    /// End a spell on someone, by hand or for a reason (`why`): its
    /// conditions and numbers go with it. A line for the log.
    pub fn end_effect(&mut self, id: u64, why: &str) -> Option<String> {
        let bearer = self.campaign.encounter.combatants.iter().map(|c| c.id.clone()).find(|c| self.effects_on(c).iter().any(|e| e.id == id));
        let (target, e) = self.end_effect_quietly(id)?;
        if let Some(b) = bearer {
            self.grow_immune(&b, &e.then_immune);
        }
        let line = if why.is_empty() { format!("{} ends on {target}", e.name) } else { format!("{} ends on {target} ({why})", e.name) };
        let known = self.library.spells.get(&e.spell).is_none_or(|s| !s.hidden);
        if known {
            self.campaign.say("", line.clone(), "spell");
        } else {
            self.campaign.log(line.clone());
        }
        self.touch();
        Some(line)
    }

    /// It is immune to that action of that creature from now on.
    pub(crate) fn grow_immune(&mut self, combatant: &str, key: &str) {
        if let Some(c) = self.campaign.encounter.find_mut(combatant).filter(|c| !key.is_empty() && !c.immune_to.iter().any(|k| k == key)) {
            c.immune_to.push(key.to_string());
        }
    }

    /// [`Self::end_effect`] without a word: who it was on, and what it was.
    pub(crate) fn end_effect_quietly(&mut self, id: u64) -> Option<(String, SpellOn)> {
        // a player's character
        if let Some(i) = self.campaign.characters.iter().position(|c| c.spell_effects.iter().any(|e| e.id == id)) {
            let ch = &mut self.campaign.characters[i];
            let at = ch.spell_effects.iter().position(|e| e.id == id)?;
            let e = ch.spell_effects.remove(at);
            let still: Vec<String> = ch.spell_effects.iter().flat_map(|x| x.conditions.clone()).collect();
            ch.conditions.retain(|k| !e.conditions.contains(k) || still.contains(k));
            let (pc, name) = (ch.id.clone(), ch.name.clone());
            if let Some(cid) = self.pc_combatant(&pc) {
                if let Some(c) = self.campaign.encounter.find_mut(&cid) {
                    c.conditions.retain(|k| !e.conditions.contains(k) || still.contains(k));
                }
            }
            if let Some(max) = self.sheet(&pc).map(|s| s.hp_max) {
                if let Some(ch) = self.campaign.character_mut(&pc) {
                    ch.hp.current = ch.hp.current.min(max);
                }
            }
            self.sync_combatant_from_pc(&pc);
            match self.pc_combatant(&pc) {
                Some(cid) => self.effect_ended(&cid, &e),
                None => self.campaign.characters[i].spell_effects.extend(e.aside.clone()),
            }
            return Some((name, e));
        }
        let c = self.campaign.encounter.combatants.iter_mut().find(|c| c.spell_effects.iter().any(|e| e.id == id))?;
        let at = c.spell_effects.iter().position(|e| e.id == id)?;
        let e = c.spell_effects.remove(at);
        let still: Vec<String> = c.spell_effects.iter().flat_map(|x| x.conditions.clone()).collect();
        c.conditions.retain(|k| !e.conditions.contains(k) || still.contains(k));
        let up = hp_bonus(&e);
        if up > 0 {
            c.hp_max -= up;
            c.hp = c.hp.min(c.hp_max);
        }
        let (id, name) = (c.id.clone(), c.name.clone());
        self.effect_ended(&id, &e);
        Some((name, e))
    }

    /// Every spell on anyone, with who it is on.
    pub fn all_effects(&self) -> Vec<(String, SpellOn)> {
        let c = &self.campaign;
        let on_pcs = c.characters.iter().flat_map(|ch| ch.spell_effects.iter().map(move |e| (ch.name.clone(), e.clone())));
        let on_creatures = c.encounter.combatants.iter().flat_map(|x| x.spell_effects.iter().map(move |e| (x.name.clone(), e.clone())));
        on_pcs.chain(on_creatures).collect()
    }

    /// This combatant cast it (or the character it stands for).
    pub(crate) fn cast_by(&self, e: &SpellOn, combatant: &str) -> bool {
        e.by == combatant || (!e.by_pc.is_empty() && self.pc_of(combatant).is_some_and(|pc| pc == e.by_pc))
    }

    /// Its caster still holds it, if it needs holding.
    pub(crate) fn effect_held(&self, e: &SpellOn) -> bool {
        if !e.concentration {
            return true;
        }
        if !e.by_pc.is_empty() {
            let Some(ch) = self.campaign.character(&e.by_pc) else { return false };
            if !ch.conditions.iter().any(|x| x == "concentrating") {
                return false;
            }
            let token = self.pc_combatant(&e.by_pc).and_then(|cid| self.campaign.encounter.find(&cid));
            return token.is_none_or(|c| c.concentrating_on.is_empty() || c.concentrating_on == e.name);
        }
        if e.by.is_empty() {
            return true;
        }
        self.anyone(&e.by).is_some_and(|c| c.concentrating_on == e.name && !(c.is_dead() || (c.hp_max > 0 && c.hp <= 0)))
    }

    /// Spells whose caster let go of them end (run with every change).
    pub(crate) fn settle_effects(&mut self) {
        let gone: Vec<u64> = self.all_effects().into_iter().filter(|(_, e)| !self.effect_held(e)).map(|(_, e)| e.id).collect();
        for id in gone {
            if let Some((target, e)) = self.end_effect_quietly(id) {
                let line = format!("{} ends on {target} (no longer concentrated on)", e.name);
                self.campaign.log(line);
            }
        }
    }

    /// A round (or more) gone by for the spells whose caster `due` picks.
    pub(crate) fn age_effects(&mut self, due: impl Fn(&World, &SpellOn) -> bool, rounds: i64) {
        let picked: Vec<u64> = self.all_effects().into_iter().filter(|(_, e)| e.rounds_left.is_some() && due(self, e)).map(|(_, e)| e.id).collect();
        let mut over = Vec::new();
        let step = |e: &mut SpellOn, over: &mut Vec<u64>| {
            if let Some(n) = &mut e.rounds_left {
                *n = (*n as i64 - rounds).clamp(0, u32::MAX as i64) as u32;
                if *n == 0 && !e.until_turn_end {
                    over.push(e.id);
                }
            }
        };
        let c = &mut self.campaign;
        for e in c.characters.iter_mut().flat_map(|x| x.spell_effects.iter_mut()).chain(c.encounter.combatants.iter_mut().flat_map(|x| x.spell_effects.iter_mut())).filter(|e| picked.contains(&e.id)) {
            step(e, &mut over);
        }
        for id in over {
            self.end_effect(id, "its time ran out");
        }
    }

    /// The turn came to `now`: a round less for what it cast.
    pub(crate) fn effect_rounds(&mut self, back: bool) {
        if !self.campaign.encounter.active {
            return;
        }
        let Some(now) = self.campaign.encounter.current().map(|c| c.id.clone()) else { return };
        let first = self.campaign.encounter.turn == 0;
        let here: Vec<String> = self.campaign.encounter.combatants.iter().map(|c| c.id.clone()).collect();
        self.age_effects(move |w, e| if e.clock.is_empty() { w.cast_by(e, &now) || (first && e.by_pc.is_empty() && !here.contains(&e.by)) } else { e.clock == now || (first && !here.contains(&e.clock)) }, if back { -1 } else { 1 });
    }

    /// A failed save at the end of a turn that hurts (Phantasmal Killer):
    /// the damage is dealt. What to say of it.
    pub(crate) fn repeat_hurts(&mut self, combatant: &str, id: u64) -> Option<String> {
        let e = self.effects_on(combatant).into_iter().find(|e| e.id == id && !e.repeat_damage.is_empty())?;
        let (dice, kind) = e.repeat_damage.split_once(' ').unwrap_or((e.repeat_damage.as_str(), ""));
        self.rng.about(format!("{}: damage", e.name));
        let n = expr::roll(dice, &Env::new(), &mut self.rng).map(|r| r.int() as i32).unwrap_or(0);
        let (dealt, _) = self.deal_damage_as(combatant, n, kind, !e.plain);
        Some(format!("{dealt} {kind} damage from {}", e.name))
    }

    /// A failed second save: what began to turn to stone is stone.
    pub(crate) fn grows_worse(&mut self, combatant: &str, id: u64) -> Option<String> {
        let e = self.effects_on(combatant).into_iter().find(|e| e.id == id && !e.worse.is_empty())?;
        self.end_effect_quietly(id)?;
        let name = self.campaign.encounter.find(combatant).map(|c| c.name.clone()).unwrap_or_default();
        let line = format!("{}: {name} is now {}", e.name, e.worse);
        let conditions = e.worse.split(", ").map(str::to_string).collect();
        self.put_effect(combatant, SpellOn { conditions, worse: String::new(), repeat_save: String::new(), rounds_left: None, own_turns: None, until_turn_end: false, ..e });
        self.campaign.say("", line.clone(), "spell");
        Some(line)
    }

    /// The end of `combatant`'s turn: it saves again against what holds it.
    /// A character's player is asked; a creature's is rolled here.
    pub(crate) fn repeat_saves(&mut self, combatant: &str) {
        let held: Vec<SpellOn> = self.effects_on(combatant).into_iter().filter(|e| !e.repeat_save.is_empty()).collect();
        for e in held {
            let roll = format!("save:{}", e.repeat_save);
            let text = self.spell_of(&e.spell).map(|s| s.description).unwrap_or_default();
            let call = crate::odds::Call { roll: &roll, known: true, magic: !e.plain, text: &text, ..Default::default() };
            if let Some(pc) = self.roller(combatant) {
                let ask = crate::asks::AskEffect { combatant: combatant.into(), source: format!("{}: the end of your turn", e.name), kind: "repeat".into(), ends: e.id, ..Default::default() };
                self.ask_for(&pc, &roll, Some(e.dc), &call, ask);
                continue;
            }
            let Some(c) = self.campaign.encounter.find(combatant).cloned() else { continue };
            let o = self.combatant_odds(combatant, &call);
            if let Some(why) = o.auto_fail {
                self.campaign.log(format!("{} stays under {} ({why})", c.name, e.name));
                continue;
            }
            let ability = e.repeat_save.clone();
            let bonus = self.save_bonus(combatant, &ability);
            self.rng.about(format!("{}: {}'s save at the end of its turn", e.name, c.name));
            let (d, _) = self.d20_mode(o.mode);
            let dice = creature_dice(&c, &[&format!("save.{ability}"), "save.all"]);
            let more = if dice.is_empty() { 0 } else { expr::roll(&dice, &Env::new(), &mut self.rng).map(|r| r.int() as i32).unwrap_or(0) };
            let total = d + bonus + more;
            if total >= e.dc {
                self.end_effect(e.id, &format!("{} saved with {total}", c.name));
            } else {
                let hurt = self.repeat_hurts(combatant, e.id).map(|h| format!(" · {h}")).unwrap_or_default();
                self.campaign.log(format!("{} fails its save against {} ({total}){hurt}", c.name, e.name));
                self.grows_worse(combatant, e.id);
            }
        }
    }

    /// The dice a creature's spells add to its attacks (Bless).
    pub(crate) fn attack_dice_of(&self, combatant: &str, melee: bool) -> String {
        let Some(c) = self.campaign.encounter.find(combatant).filter(|c| !matches!(c.kind, CombatantKind::Pc { .. })) else { return String::new() };
        creature_dice(c, &["attack.all", if melee { "attack.melee" } else { "attack.ranged" }])
    }

    /// Hunter's Mark: what the attacker's hits on this target add.
    pub(crate) fn marks_on(&self, target: &str, attacker: &str) -> Vec<crate::sheet::ExtraDamage> {
        self.effects_on(target).into_iter().filter(|e| !e.mark.is_empty() && self.cast_by(e, attacker)).map(|e| crate::sheet::ExtraDamage { dice: e.mark.clone(), damage_type: String::new(), source: e.name.clone(), on_20: false }).collect()
    }

    /// A concentration spell cast: what this caster held before ends, even an
    /// earlier casting of the same spell (its new effects come after this).
    pub(crate) fn let_go_of_others(&mut self, caster: &str) {
        let old: Vec<u64> = self.all_effects().into_iter().filter(|(_, e)| e.concentration && self.cast_by(e, caster)).map(|(_, e)| e.id).collect();
        for id in old {
            self.end_effect(id, "its caster concentrates on something else");
        }
    }
}

/// Hit points a spell adds to the maximum (Aid), in numbers.
fn hp_bonus(e: &SpellOn) -> i32 {
    e.modifiers.iter().filter(|m| m.target == "hp.max" && m.op == ModOp::Add).filter_map(|m| expr::eval_int(&m.value, &Env::new()).ok()).sum::<i64>() as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spells_dice_on_a_creatures_hit_keep_their_damage_type() {
        let m = |value: &str, note: &str| Modifier { target: "damage.all".into(), op: ModOp::Add, value: value.into(), note: note.into(), ..Default::default() };
        let on = |name: &str, m: Modifier| SpellOn { name: name.into(), modifiers: vec![m], ..Default::default() };
        let c = Combatant { spell_effects: vec![on("Glowing Edge", m("2d8", "Necrotic")), on("Big Arms", m("1d4", "")), on("Small Arms", m("-1d4", "while small"))], ..Default::default() };
        let got: Vec<_> = creature_damage(&c, &["damage.all"]).into_iter().map(|x| (x.dice, x.damage_type, x.source)).collect();
        assert_eq!(got, [("2d8", "necrotic", "Glowing Edge"), ("1d4 - 1d4", "", "spells")].map(|(a, b, c)| (a.to_string(), b.to_string(), c.to_string())));
        assert!(creature_damage(&c, &["damage.melee"]).is_empty());
    }

    /// An instantaneous spell's condition lasts as long as its text says.
    #[test]
    fn an_instant_spell_tells_how_long() {
        let sp = |t: &str| Spell { duration: "Instantaneous".into(), description: t.into(), ..Default::default() };
        assert_eq!(rounds_said(&sp("The target is stunned until the start of your next turn.")), Some(1));
        assert_eq!(rounds_said(&sp("A creature that fails is slowed for 1 minute.")), Some(10));
        assert_eq!(rounds_said(&sp("A creature takes 2d6 cold damage.")), None);
    }
}
