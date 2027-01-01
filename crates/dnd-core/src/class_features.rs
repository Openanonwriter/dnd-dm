//! More class, subclass and species features put into play: the attacks a
//! feature gives besides the Attack action's (Frenzy, Retaliation, Giant
//! Killer, Horde Breaker, Volley, Whirlwind Attack), what rides on a hit
//! (Quivering Palm, Hurl Through Hell, Foe Slayer), Use buttons (Stillness
//! of Mind, Divine Sense, Primeval Awareness, Eldritch Master, Empty Body,
//! Dragon Wings, Holy Nimbus, Countercharm, Preserve Life, Intimidating
//! Presence, Draconic Presence and others), and what works on its own
//! (Multiattack Defense, Nature's Sanctuary, Purity of Spirit, Feral
//! Senses, Escape the Horde, the Protection fighting style, Superior
//! Inspiration, Perfect Self, Indomitable Might).

use crate::expr::Env;
use crate::model::{Combatant, CombatantKind, ModOp, Modifier, SpellOn};
use crate::passives::has;
use crate::play::AttackHow;
use crate::sheet::{AttackLine, Sheet};
use crate::World;

/// The kinds of creature Purity of Spirit (protection from evil and good) wards against.
const WARDED: [&str; 6] = ["aberration", "celestial", "elemental", "fey", "fiend", "undead"];

/// The plural a favored enemy is picked by, as a creature's kind is written.
fn kind_word(pick: &str) -> String {
    let p = pick.trim().to_lowercase();
    let p = p.strip_prefix("favored_enemy_").unwrap_or(&p).to_string();
    match p.as_str() {
        "fey" | "undead" => p,
        _ if p.ends_with("ies") => format!("{}y", &p[..p.len() - 3]),
        _ => p.trim_end_matches('s').to_string(),
    }
}

/// A feature's name without the choice it was picked under ("Hunter's Prey:
/// Horde Breaker" is "Horde Breaker"), when the whole name isn't known.
pub fn plain_name(feature: &str) -> &str {
    feature.rsplit_once(": ").map(|(_, n)| n).unwrap_or(feature)
}

/// A dragonborn's Breath Weapon as their ancestry gives it ("Damage type:
/// acid. Dragonborn breath weapon: 5 by 30 ft. line, Dexterity save."):
/// 2d6, 3d6 at 6th level, 4d6 at 11th and 5d6 at 16th; half on a save
/// against DC 8 + Constitution modifier + proficiency bonus.
pub fn breath_effect(ancestry: &str, level: u32) -> Option<crate::model::FeatureEffect> {
    let t = ancestry.to_lowercase();
    let kind = t.split("damage type:").nth(1)?.split('.').next()?.trim().to_string();
    let line = t.contains("line");
    let save = ["dexterity", "constitution", "strength", "wisdom"].into_iter().find(|s| t.contains(&format!("{s} save")))?;
    let dice = match level {
        16.. => 5,
        11.. => 4,
        6.. => 3,
        _ => 2,
    };
    Some(crate::model::FeatureEffect {
        targets: "area".into(),
        area: Some(crate::model::Area { shape: if line { "line".into() } else { "cone".into() }, size: if line { 30 } else { 15 }, width: line.then_some(5) }),
        save: save[..3].to_string(),
        dc: "8 + con_mod + pb".into(),
        damage: format!("{dice}d6"),
        damage_type: kind,
        save_half: true,
        ..Default::default()
    })
}

/// Whether this sheet may Overchannel this spell: a wizard spell of 1st
/// to 5th level that deals damage.
pub fn overchannel_fits(sheet: &Sheet, spell: &crate::model::Spell) -> bool {
    has(sheet, "Overchannel") && (1..=5).contains(&spell.level) && !spell.damage.trim().is_empty() && spell.classes.iter().any(|c| c.eq_ignore_ascii_case("wizard"))
}

/// The attacks this sheet's features give besides the Attack action's.
pub fn attack_kinds(sheet: &Sheet) -> Vec<AttackHow> {
    [AttackHow::Frenzy, AttackHow::Retaliation, AttackHow::GiantKiller, AttackHow::HordeBreaker, AttackHow::Volley, AttackHow::Whirlwind].into_iter().filter(|h| has(sheet, h.feature())).collect()
}

fn incapacitated(c: &Combatant) -> bool {
    c.conditions.iter().any(|x| matches!(x.as_str(), "incapacitated" | "paralyzed" | "petrified" | "stunned" | "unconscious"))
}

impl World {
    /// Is this creature one of the ranger's favored enemies?
    pub(crate) fn favored_enemy(&self, sheet: &Sheet, target: &str) -> bool {
        let kind = self.kind_of(target);
        if kind.is_empty() {
            return false;
        }
        sheet.features.iter().filter(|f| f.name == "Favored Enemy").flat_map(|f| f.chosen.iter()).any(|p| kind.contains(&kind_word(p)))
    }

    // ------------------------------------------------ attacks a feature gives

    /// Whether this attack may be made as the feature's: who has it, on whom,
    /// and when. Nothing is spent here.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn feature_attack_check(&self, sheet: &Sheet, me: Option<&str>, a: &AttackLine, target: &str, melee: bool, how: AttackHow) -> Result<(), String> {
        let name = how.feature();
        if !has(sheet, name) {
            return Err(format!("{} doesn't have {name}", sheet.name));
        }
        let m = me.filter(|_| self.campaign.encounter.active).ok_or_else(|| format!("{name} is for a fight"))?;
        let c = self.campaign.encounter.find(m).ok_or("you are not in the fight")?.clone();
        let mine = self.campaign.encounter.current().is_some_and(|x| x.id == m);
        let weapon = !a.item.is_empty() && !a.name.eq_ignore_ascii_case("Unarmed Strike");
        match how {
            AttackHow::Normal => {}
            AttackHow::Frenzy => {
                if !mine {
                    return Err("a bonus action is for your own turn".into());
                }
                if !c.conditions.iter().any(|x| x == "frenzied") {
                    return Err("go into a frenzy first: Use Frenzy while you rage".into());
                }
                if !melee || !weapon {
                    return Err("Frenzy gives a melee weapon attack".into());
                }
            }
            AttackHow::Retaliation => {
                self.reaction_check(m)?;
                if !melee || !weapon {
                    return Err("Retaliation is a melee weapon attack".into());
                }
                if !c.last_hit.as_ref().is_some_and(|h| h.attacker == target && h.damage > 0) {
                    return Err("Retaliation answers damage a creature just dealt you".into());
                }
                if !self.within(m, target, 5) {
                    return Err(format!("{} is more than 5 feet away", self.who_is(target)));
                }
            }
            AttackHow::GiantKiller => {
                self.reaction_check(m)?;
                if !c.attacked_by.iter().any(|x| x == target) {
                    return Err("Giant Killer answers a creature that just attacked you".into());
                }
                let size = self.campaign.encounter.find(target).map(|t| t.size.clone()).unwrap_or_default();
                if crate::grapple::size_rank(&size) < crate::grapple::size_rank("Large") {
                    return Err("Giant Killer is for a Large or larger creature".into());
                }
                if !self.within(m, target, 5) {
                    return Err(format!("{} is more than 5 feet away", self.who_is(target)));
                }
            }
            AttackHow::HordeBreaker => {
                if !mine {
                    return Err("Horde Breaker is for your own turn".into());
                }
                if c.horde_used {
                    return Err("Horde Breaker: once on each of your turns".into());
                }
                if c.attacks_made == 0 || c.last_target.is_empty() {
                    return Err("Horde Breaker follows a weapon attack".into());
                }
                if c.last_target == target {
                    return Err("Horde Breaker is against a different creature".into());
                }
                if !self.within(&c.last_target, target, 5) {
                    return Err(format!("{} isn't within 5 feet of {}", self.who_is(target), self.who_is(&c.last_target)));
                }
            }
            AttackHow::Volley | AttackHow::Whirlwind => {
                let volley = how == AttackHow::Volley;
                let key = if volley { "volley" } else { "whirlwind" };
                if !mine {
                    return Err(format!("{name} is your action"));
                }
                if volley == melee {
                    return Err(if volley { "Volley is a ranged attack".into() } else { "Whirlwind Attack is a melee attack".to_string() });
                }
                if c.sweep.is_empty() {
                    if c.attacks_made > 0 {
                        return Err(format!("{name} takes the whole action: you have already attacked"));
                    }
                } else if c.sweep != key {
                    return Err(format!("{name}: you have used your action"));
                } else if c.swept.iter().any(|x| x == target) {
                    return Err(format!("{name}: one attack on each creature"));
                } else if volley && !c.swept.first().is_none_or(|first| self.within(first, target, 20)) {
                    return Err("Volley: everyone within 10 feet of one point".into());
                }
                if !volley && !self.within(m, target, 5) {
                    return Err(format!("{} is more than 5 feet away", self.who_is(target)));
                }
            }
        }
        Ok(())
    }

    /// The attack is made: what the feature's kind of attack uses up.
    pub(crate) fn feature_attack_made(&mut self, sheet: &Sheet, me: &str, target: &str, how: AttackHow) -> String {
        let per_action = sheet.attacks_per_action.max(1);
        match how {
            AttackHow::Normal => {
                if let Some(c) = self.campaign.encounter.find_mut(me) {
                    c.last_target = target.to_string();
                }
                return String::new();
            }
            AttackHow::Retaliation | AttackHow::GiantKiller => {
                self.spend_reaction(me);
                if let Some(c) = self.campaign.encounter.find_mut(me) {
                    c.last_hit = None;
                    c.attacked_by.retain(|x| x != target);
                }
            }
            AttackHow::HordeBreaker => {
                if let Some(c) = self.campaign.encounter.find_mut(me) {
                    c.horde_used = true;
                }
            }
            AttackHow::Volley | AttackHow::Whirlwind => {
                if let Some(c) = self.campaign.encounter.find_mut(me) {
                    c.sweep = if how == AttackHow::Volley { "volley".into() } else { "whirlwind".into() };
                    c.swept.push(target.to_string());
                    c.attacks_made = c.attacks_made.max(per_action);
                }
            }
            AttackHow::Frenzy => {}
        }
        format!(" ({})", how.label())
    }

    /// What a hit brings besides its damage, picked for this attack:
    /// Quivering Palm and Hurl Through Hell.
    pub(crate) fn hit_riders_more(&mut self, character: &str, sheet: &Sheet, me: Option<&str>, a: &AttackLine, target: &str, opts: &crate::play::AttackOpts) -> String {
        let mut out = String::new();
        if opts.quiver && has(sheet, "Quivering Palm") {
            if !a.name.eq_ignore_ascii_case("Unarmed Strike") {
                out.push_str(" · Quivering Palm needs an unarmed strike");
            } else if self.uses_left(character, "Ki") < 3 {
                out.push_str(" · not enough ki for Quivering Palm (3)");
            } else {
                self.spend_use(character, "Ki", 3);
                // one creature at a time
                let old: Vec<u64> = self.campaign.encounter.combatants.iter().map(|c| c.id.clone()).collect::<Vec<_>>().iter().flat_map(|id| self.effects_on(id)).filter(|e| e.spell == "quivering_palm" && e.by_pc == character).map(|e| e.id).collect();
                for id in old {
                    self.end_effect_quietly(id);
                }
                let days = self.campaign.character(character).map(|c| c.class_level("monk")).unwrap_or(1).max(1);
                let hold = SpellOn { spell: "quivering_palm".into(), name: "Quivering Palm".into(), by: me.unwrap_or_default().into(), by_pc: character.into(), by_name: sheet.name.clone(), mark: format!("lethal vibrations for {days} days"), plain: true, ..Default::default() };
                self.put_effect(target, hold);
                out.push_str(&format!(" · Quivering Palm (3 ki): imperceptible vibrations for {days} days; an action ends them (Use Quivering Palm on it)"));
            }
        }
        if opts.hurl && has(sheet, "Hurl Through Hell") {
            if self.uses_left(character, "Hurl Through Hell") == 0 {
                out.push_str(" · Hurl Through Hell is used: back after a long rest");
            } else {
                self.spend_use(character, "Hurl Through Hell", 1);
                let tname = self.who_is(target);
                let fiend = self.kind_of(target).contains("fiend");
                let hold = SpellOn { spell: "hurl_through_hell".into(), name: "Hurled Through Hell".into(), by: me.unwrap_or_default().into(), by_pc: character.into(), by_name: sheet.name.clone(), rounds_left: Some(1), until_turn_end: true, rules: vec![crate::lingering::AWAY.into()], plain: true, ..Default::default() };
                self.put_effect(target, hold);
                if fiend {
                    out.push_str(&format!(" · Hurl Through Hell: {tname} vanishes until the end of {}'s next turn (a fiend: no damage)", sheet.name));
                } else {
                    self.rng.about(format!("{}: Hurl Through Hell on {tname} (10d10 psychic)", sheet.name));
                    let n = crate::expr::roll("10d10", &Env::new(), &mut self.rng).map(|r| r.int() as i32).unwrap_or(55);
                    let (lost, note) = self.deal_damage(target, n, "psychic");
                    out.push_str(&format!(" · Hurl Through Hell: {tname} vanishes until the end of {}'s next turn and takes {n} psychic ({lost} to HP){note}", sheet.name));
                }
            }
        }
        out
    }

    // ------------------------------------------------ on their own

    /// What features do to an attack roll: advantage and disadvantage, by
    /// who attacks whom. `dis` may lose what a feature sees past.
    pub(crate) fn feature_modes(&self, a: &Combatant, t: &Combatant, _adv: &mut Vec<String>, dis: &mut Vec<String>) {
        // Feral Senses: no disadvantage for a target they can't see, within 30 feet
        if let Some(id) = self.pc_of(&a.id) {
            if self.pc_has(&id, "Feral Senses") && !a.conditions.iter().any(|x| x == "blinded" || x == "deafened") && self.within(&a.id, &t.id, 30) {
                dis.retain(|d| !(d.starts_with("target invisible") || d.starts_with("target hidden") || d.starts_with("target unseen")));
            }
        }
        if let Some(id) = self.pc_of(&t.id) {
            let Some(s) = self.sheet(&id) else { return };
            // Purity of Spirit: always under protection from evil and good
            if has(&s, "Purity of Spirit") {
                let kind = self.kind_of(&a.id);
                if let Some(k) = WARDED.iter().find(|k| kind.contains(*k)) {
                    dis.push(format!("Purity of Spirit ({k})"));
                }
            }
            // Escape the Horde: opportunity attacks against them
            if self.opportunity_now && has(&s, "Escape the Horde") {
                dis.push("Escape the Horde".into());
            }
        }
    }

    /// The Protection fighting style: a character with a shield, within 5
    /// feet of the one attacked, who can see the attacker and has their
    /// reaction. Their combatant id and name.
    pub(crate) fn protector(&self, attacker: &Combatant, target: &Combatant) -> Option<(String, String)> {
        if !self.campaign.encounter.active {
            return None;
        }
        self.campaign.encounter.combatants.iter().filter(|c| c.id != target.id && c.id != attacker.id && !c.reaction_used && !c.surprised && c.hp > 0 && !incapacitated(c)).find_map(|c| {
            let CombatantKind::Pc { id } = &c.kind else { return None };
            let s = self.sheet(id)?;
            let near = crate::grid::combatant_distance_ft(c, target, &self.library.rules, self.campaign.settings.distance_rule).is_none_or(|d| d <= 5);
            (has(&s, "Protection") && self.shield_worn(id) && near && c.with_party() == target.with_party() && attacker.with_party() != target.with_party() && self.cant_see_at(c, attacker).is_none()).then(|| (c.id.clone(), c.name.clone()))
        })
    }

    /// Do they have a shield on their arm?
    pub(crate) fn shield_worn(&self, character: &str) -> bool {
        let Some(ch) = self.campaign.character(character) else { return false };
        ch.inventory.iter().filter(|i| i.equipped && !i.custom).filter_map(|i| crate::lingering::worn(&self.library, ch, i)).any(|item| item.kind == "shield" || item.armor.as_ref().is_some_and(|a| a.category == "shield"))
    }

    /// Multiattack Defense: +4 AC against the one who already hit them this turn.
    pub(crate) fn multiattack_defense(&self, attacker: Option<&str>, target: &str) -> i32 {
        let Some(a) = attacker else { return 0 };
        let struck = self.campaign.encounter.find(target).is_some_and(|c| !c.struck_by.is_empty() && c.struck_by == a);
        if struck && self.pc_of(target).is_some_and(|id| self.pc_has(&id, "Multiattack Defense")) {
            4
        } else {
            0
        }
    }

    /// A creature's attack on a character is over: who attacked, who hit,
    /// who missed in melee (Giant Killer, Multiattack Defense, Stand
    /// Against the Tide).
    pub(crate) fn note_attack_on(&mut self, attacker: &str, action: usize, target: &str, hit: bool, melee: bool) {
        if self.pc_of(target).is_none() {
            return;
        }
        if let Some(c) = self.campaign.encounter.find_mut(target) {
            if !c.attacked_by.iter().any(|x| x == attacker) {
                c.attacked_by.push(attacker.to_string());
            }
            if hit {
                c.struck_by = attacker.to_string();
                c.missed_by = None;
            } else if melee {
                c.missed_by = Some((attacker.to_string(), action));
            }
        }
    }

    /// What stops this attack before it is rolled: a ward on the target
    /// (the Sanctuary spell, Tranquility) or Nature's Sanctuary.
    pub(crate) fn ward_stops(&mut self, attacker: &str, target: &str) -> Option<String> {
        if let Some(e) = self.effects_on(target).into_iter().find(|e| (e.spell == "sanctuary" || e.spell == "tranquility") && e.dc > 0) {
            let (made, line) = self.feature_save(attacker, "wis", e.dc, &e.name, None);
            if made == Some(false) {
                return Some(format!("{}: {line}: it must choose a new target or lose the attack", e.name));
            }
            let name = self.who_is(target);
            self.campaign.say(&name, format!("{}: {line}", e.name), "feature");
        }
        self.natures_sanctuary(attacker, target)
    }

    /// The warded one attacks: the ward ends.
    pub(crate) fn ward_ends(&mut self, me: &str) {
        let ids: Vec<u64> = self.effects_on(me).iter().filter(|e| e.spell == "sanctuary" || e.spell == "tranquility").map(|e| e.id).collect();
        for id in ids {
            self.end_effect(id, "they attacked");
        }
    }

    /// Nature's Sanctuary: a beast or plant that attacks the druid makes a
    /// Wisdom save, or must pick another target (the attack misses). Made,
    /// it is immune for a day. `Some(line)`: the attack doesn't happen.
    pub(crate) fn natures_sanctuary(&mut self, attacker: &str, target: &str) -> Option<String> {
        let id = self.pc_of(target)?;
        let s = self.sheet(&id).filter(|s| has(s, "Nature's Sanctuary"))?;
        let kind = self.kind_of(attacker);
        if !(kind.contains("beast") || kind.contains("plant")) {
            return None;
        }
        if self.campaign.encounter.find(target).is_some_and(|c| c.sanctuary_passed.iter().any(|x| x == attacker)) {
            return None;
        }
        let dc = s.spellcasting.iter().find(|b| b.class == "druid").map(|b| b.save_dc).unwrap_or(8 + s.proficiency_bonus + s.abilities.modifier("wis"));
        let (made, line) = self.feature_save(attacker, "wis", dc, "Nature's Sanctuary", None);
        if made == Some(false) {
            return Some(format!("Nature's Sanctuary: {line}: it must choose a different target, or the attack misses"));
        }
        if let Some(c) = self.campaign.encounter.find_mut(target) {
            c.sanctuary_passed.push(attacker.to_string());
        }
        let name = self.who_is(target);
        self.campaign.say(&name, format!("Nature's Sanctuary: {line} (immune to it for 24 hours)"), "feature");
        None
    }

    /// Holy Nimbus: an enemy that starts its turn in the paladin's light
    /// takes 10 radiant damage.
    pub(crate) fn holy_nimbus_turn(&mut self, id: &str) {
        let Some(me) = self.campaign.encounter.find(id).cloned() else { return };
        if me.hp <= 0 {
            return;
        }
        let shining: Vec<(String, String)> = self.campaign.encounter.combatants.iter().filter(|c| c.id != id && c.hp > 0 && c.with_party() != me.with_party()).filter(|c| self.effects_on(&c.id).iter().any(|e| e.spell == "holy_nimbus")).map(|c| (c.id.clone(), c.name.clone())).collect();
        for (pal, name) in shining {
            if self.within(&pal, id, 30) {
                let (lost, note) = self.deal_damage(id, 10, "radiant");
                self.campaign.say(&name, format!("Holy Nimbus: {} starts its turn in the light and takes 10 radiant ({lost} to HP){note}", me.name), "feature");
            }
        }
    }

    /// Countercharm: a friendly creature within 30 feet of a bard performing
    /// it has advantage on saves against being frightened or charmed.
    pub(crate) fn countercharmed(&self, target: &str, condition: &str) -> bool {
        let c = condition.to_lowercase();
        if !(c.contains("frighten") || c.contains("charm")) {
            return false;
        }
        let Some(t) = self.campaign.encounter.find(target) else { return false };
        if t.conditions.iter().any(|x| x == "deafened") {
            return false;
        }
        self.campaign.encounter.combatants.iter().filter(|b| b.hp > 0 && b.with_party() == t.with_party()).any(|b| self.effects_on(&b.id).iter().any(|e| e.spell == "countercharm") && self.within(&b.id, target, 30))
    }

    /// Overchannel: for a wizard spell of 1st to 5th level that deals damage.
    pub(crate) fn overchannel_check(&self, sheet: &Sheet, spell: &crate::model::Spell, slot: u32) -> Result<(), String> {
        if !has(sheet, "Overchannel") {
            return Err(format!("{} doesn't have Overchannel", sheet.name));
        }
        if spell.level == 0 || spell.level > 5 || slot > 5 {
            return Err("Overchannel is for a spell of 1st to 5th level".into());
        }
        if spell.damage.trim().is_empty() {
            return Err("Overchannel is for a spell that deals damage".into());
        }
        if !spell.classes.iter().any(|c| c.eq_ignore_ascii_case("wizard")) {
            return Err("Overchannel is for a wizard spell".into());
        }
        Ok(())
    }

    /// The first Overchannel between long rests is free; each one after it
    /// costs 2d12 necrotic damage for each level of the spell, and 1d12
    /// more for each level every time, past resistance and immunity.
    pub(crate) fn overchannel_pay(&mut self, character: &str, sheet: &Sheet, level: u32) -> String {
        if self.uses_left(character, "Overchannel") > 0 {
            self.spend_use(character, "Overchannel", 1);
            return " (Overchannel: its highest damage)".into();
        }
        let again = self.campaign.character(character).and_then(|c| c.uses.get("Overchannel again").copied()).unwrap_or(0);
        let dice = format!("{}d12", (2 + again) * level.max(1));
        self.rng.about(format!("{}: Overchannel again ({dice} necrotic)", sheet.name));
        let n = crate::expr::roll(&dice, &Env::new(), &mut self.rng).map(|r| r.int() as i32).unwrap_or(13);
        if let Some(c) = self.campaign.character_mut(character) {
            c.uses.insert("Overchannel again".into(), again + 1);
        }
        let note = match self.pc_combatant(character) {
            Some(cid) => self.settled_damage(&cid, n, "").1,
            None => {
                if let Some(c) = self.campaign.character_mut(character) {
                    c.hp.current = (c.hp.current - n).max(0);
                }
                String::new()
            }
        };
        format!(" (Overchannel again before a long rest: its highest damage, and {} takes {dice} = {n} necrotic that nothing lessens{note})", sheet.name)
    }

    /// Thief's Reflexes: the thief whose second turn of the first round comes
    /// now, before the turn passes on: one who has had their turn, with an
    /// initiative 10 or more above whoever is next (or the round is ending).
    pub(crate) fn second_turn_due(&self) -> Option<usize> {
        let e = &self.campaign.encounter;
        if !e.active || e.round != 1 {
            return None;
        }
        let next = e.combatants.get(e.turn + 1).map(|c| c.initiative);
        e.combatants.iter().enumerate().take(e.turn + 1).find(|(_, c)| {
            let CombatantKind::Pc { id } = &c.kind else { return false };
            !c.second_turn && c.hp > 0 && next.is_none_or(|n| n <= c.initiative - 10) && self.pc_has(id, "Thief's Reflexes")
        }).map(|(i, _)| i)
    }

    /// Rolling initiative with nothing left: Superior Inspiration gives one
    /// Bardic Inspiration back, Perfect Self 4 ki.
    pub(crate) fn initiative_refills(&mut self, character: &str) {
        let Some(s) = self.sheet(character) else { return };
        for (feature, pool, back) in [("Superior Inspiration", "Bardic Inspiration", 1u32), ("Perfect Self", "Ki", 4)] {
            if !has(&s, feature) || self.uses_left(character, pool) > 0 {
                continue;
            }
            let Some((key, _)) = crate::features::pool_of(&s, pool) else { continue };
            if let Some(ch) = self.campaign.character_mut(character) {
                let used = ch.uses.entry(key).or_insert(0);
                *used = used.saturating_sub(back);
            }
            let what = if pool == "Ki" { "4 ki points".to_string() } else { "one use of Bardic Inspiration".to_string() };
            self.campaign.say(&s.name, format!("{feature}: regains {what}"), "feature");
        }
    }

    /// Indomitable Might: a Strength check's total is at least the Strength score.
    pub(crate) fn indomitable_might(&self, character: &str, key: &str, total: i64) -> Option<i64> {
        let s = self.sheet(character)?;
        let strength = match key.split_once(':') {
            Some(("check", "str")) => true,
            Some(("skill", k)) => s.skills.iter().any(|x| x.key == k && x.ability == "str"),
            _ => false,
        };
        let score = s.abilities.get("str").unwrap_or(10) as i64;
        (strength && has(&s, "Indomitable Might") && total < score).then_some(score)
    }

    /// Put Indomitable Might's floor under a check just rolled.
    pub(crate) fn might_floor(&mut self, character: &str, key: &str, r: &mut crate::play::ActionResult) {
        if let Some(score) = self.indomitable_might(character, key, r.total) {
            r.total = score;
            r.text = format!("{} · Indomitable Might: their Strength score counts, {score}", r.text);
            if let Some(e) = self.campaign.table.last_mut() {
                e.text = r.text.clone();
            }
        }
    }

    /// A frenzy ends with the rage: one level of exhaustion.
    pub(crate) fn frenzy_ends(&mut self, character: &str) {
        let frenzied = |c: &[String]| c.iter().any(|x| x == "frenzied");
        let was = self.campaign.character(character).is_some_and(|c| frenzied(&c.conditions)) || self.pc_combatant(character).and_then(|c| self.campaign.encounter.find(&c)).is_some_and(|c| frenzied(&c.conditions));
        if !was {
            return;
        }
        let mut name = String::new();
        let mut level = 0;
        if let Some(ch) = self.campaign.character_mut(character) {
            ch.conditions.retain(|x| x != "frenzied");
            ch.exhaustion = (ch.exhaustion + 1).min(6);
            level = ch.exhaustion;
            name = ch.name.clone();
        }
        if let Some(c) = self.pc_combatant(character).and_then(|c| self.campaign.encounter.find_mut(&c)) {
            c.conditions.retain(|x| x != "frenzied");
        }
        self.campaign.say(&name, format!("the frenzy ends: one level of exhaustion (now {level})"), "turn");
    }

    // ------------------------------------------------ Use buttons

    /// The Use buttons this module answers; `None` for any other feature.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn use_more(&mut self, character: &str, feature: &str, kind: &str, sheet: &Sheet, me: Option<&str>, target: &str, choice: &str) -> Option<Result<String, String>> {
        Some(match kind {
            "Stillness of Mind" => self.stillness_of_mind(character, me),
            "Pact of the Blade" => self.pact_weapon(character, choice),
            "Gaze of Two Minds" => self.gaze_of_two_minds(character, sheet, me, target),
            "Voice of the Chain Master" => self.voice_of_the_chain_master(character, sheet, me),
            "Divine Sense" => self.sense_kinds(character, feature, me, &["celestial", "fiend", "undead"], 60, true),
            "Primeval Awareness" => self.primeval_awareness(character, sheet, choice),
            "Eldritch Master" => self.eldritch_master(character, feature),
            "Empty Body" => self.empty_body(character, sheet, me),
            "Dragon Wings" | "Hide in Plain Sight" | "One with Shadows" => self.toggle_on_self(character, feature, kind, sheet, me),
            "Frenzy" => self.frenzy(character, me),
            "Holy Nimbus" => self.timed_on_self(character, feature, "holy_nimbus", sheet, me, 10, "bright light for 30 feet: an enemy that starts its turn in it takes 10 radiant damage (1 minute)"),
            "Countercharm" => self.timed_on_self(character, feature, "countercharm", sheet, me, 1, "friends within 30 feet have advantage on saves against being frightened or charmed until the end of their next turn"),
            "Tranquility" => self.tranquility(character, sheet, me),
            "Channel Divinity: Preserve Life" => self.preserve_life(character, feature, sheet, me, target, choice),
            "Quivering Palm" => self.quivering_palm_ends(character, sheet, me, target),
            "Intimidating Presence" => self.intimidating_presence(character, sheet, me, target),
            "Draconic Presence" => self.draconic_presence(character, sheet, me, choice),
            "Stand Against the Tide" => self.stand_against_the_tide(me, target),
            "Dark One's Own Luck" => self.luck_die(character, feature, feature, "1d10", sheet),
            "Peerless Skill" => {
                let lvl = self.campaign.character(character).map(|c| c.class_level("bard")).unwrap_or(0);
                self.luck_die(character, feature, "Bardic Inspiration", &format!("1{}", crate::features::inspiration_die(lvl)), sheet)
            }
            _ => return None,
        })
    }

    fn need(&self, character: &str, pool: &str, n: u32) -> Result<(), String> {
        let left = self.uses_left(character, pool);
        if left >= n {
            Ok(())
        } else {
            Err(format!("not enough {pool} left ({left} of the {n} it takes)"))
        }
    }

    /// The combatant (or, out of a fight, the character) something is put on.
    fn on_me(&self, character: &str, me: Option<&str>) -> String {
        me.map(str::to_string).unwrap_or_else(|| character.to_string())
    }

    fn stillness_of_mind(&mut self, character: &str, me: Option<&str>) -> Result<String, String> {
        let on = self.on_me(character, me);
        let ends: Vec<u64> = self.effects_on(&on).iter().filter(|e| e.conditions.iter().any(|c| c == "charmed" || c == "frightened")).map(|e| e.id).collect();
        let had = |c: &[String]| c.iter().any(|x| x == "charmed" || x == "frightened");
        let any = !ends.is_empty() || self.campaign.character(character).is_some_and(|c| had(&c.conditions)) || self.campaign.encounter.find(&on).is_some_and(|c| had(&c.conditions));
        if !any {
            return Err("you are neither charmed nor frightened".into());
        }
        for id in ends {
            self.end_effect(id, "Stillness of Mind");
        }
        if let Some(c) = self.campaign.encounter.find_mut(&on) {
            c.conditions.retain(|x| x != "charmed" && x != "frightened");
        }
        if let Some(c) = self.campaign.character_mut(character) {
            c.conditions.retain(|x| x != "charmed" && x != "frightened");
        }
        Ok("uses Stillness of Mind: no longer charmed or frightened".into())
    }

    /// Divine Sense: how many of each kind are near, not who or where
    /// exactly (the DM points them out).
    fn sense_kinds(&mut self, character: &str, feature: &str, me: Option<&str>, kinds: &[&str], feet: i32, spend: bool) -> Result<String, String> {
        if spend {
            self.need(character, feature, 1)?;
            self.spend_use(character, feature, 1);
        }
        let mut found: Vec<String> = Vec::new();
        for k in kinds {
            let n = self.campaign.encounter.combatants.iter().filter(|c| c.hp > 0 && me.is_none_or(|m| c.id != m && self.within(m, &c.id, feet) && self.cover_between(m, &c.id) != crate::tactics::Cover::Total)).filter(|c| self.kind_of(&c.id).contains(k)).count();
            if n > 0 {
                found.push(format!("{n} {k}"));
            }
        }
        let what = if found.is_empty() { "none within range".to_string() } else { format!("{} (the DM says where)", found.join(", ")) };
        Ok(format!("uses {feature}: celestials, fiends and undead within {feet} feet, not behind total cover, until the end of their next turn: {what}"))
    }

    fn primeval_awareness(&mut self, character: &str, sheet: &Sheet, choice: &str) -> Result<String, String> {
        let free = |l: u32| self.slot_free(character, sheet, l);
        let level = match choice.trim().parse::<u32>() {
            Ok(l) if (1..=9).contains(&l) => l,
            _ => (1..=9).find(|l| free(*l)).ok_or("no spell slot left for Primeval Awareness")?,
        };
        if !free(level) {
            return Err(format!("no level {level} spell slot left"));
        }
        self.spend_slot(character, sheet, level);
        let kinds = ["aberration", "celestial", "dragon", "elemental", "fey", "fiend", "undead"];
        let here: Vec<&str> = kinds.into_iter().filter(|k| self.campaign.encounter.combatants.iter().any(|c| c.hp > 0 && self.kind_of(&c.id).contains(k))).collect();
        let what = if here.is_empty() { "none among those in this encounter".to_string() } else { format!("{} (not where, nor how many)", here.join(", ")) };
        Ok(format!("uses Primeval Awareness (a level {level} slot, {level} minute{}): aberrations, celestials, dragons, elementals, fey, fiends and undead within 1 mile (6 in favored terrain): {what}", if level == 1 { "" } else { "s" }))
    }

    fn eldritch_master(&mut self, character: &str, feature: &str) -> Result<String, String> {
        self.need(character, feature, 1)?;
        if self.campaign.encounter.active && self.pc_combatant(character).is_some() {
            return Err("Eldritch Master takes a minute: not in a fight".into());
        }
        self.spend_use(character, feature, 1);
        if let Some(ch) = self.campaign.character_mut(character) {
            ch.spells.pact_slots_used = 0;
        }
        Ok("uses Eldritch Master: a minute's entreaty brings back all Pact Magic spell slots".into())
    }

    fn empty_body(&mut self, character: &str, sheet: &Sheet, me: Option<&str>) -> Result<String, String> {
        self.need(character, "Ki", 4)?;
        self.spend_use(character, "Ki", 4);
        let kinds = ["acid", "bludgeoning", "cold", "fire", "lightning", "necrotic", "piercing", "poison", "psychic", "radiant", "slashing", "thunder"];
        let modifiers = kinds.iter().map(|k| Modifier { target: format!("resistance.{k}"), op: ModOp::Grant, source: "Empty Body".into(), ..Default::default() }).collect();
        let on = self.on_me(character, me);
        let hold = SpellOn { spell: "empty_body".into(), name: "Empty Body".into(), by: on.clone(), by_pc: character.into(), by_name: sheet.name.clone(), rounds_left: Some(10), conditions: vec!["invisible".into()], modifiers, plain: true, ..Default::default() };
        self.put_effect(&on, hold);
        Ok("spends 4 ki on Empty Body: invisible for 1 minute, with resistance to all damage but force".into())
    }

    /// Something on themself until they end it: used again, it ends.
    fn toggle_on_self(&mut self, character: &str, feature: &str, kind: &str, sheet: &Sheet, me: Option<&str>) -> Result<String, String> {
        let on = self.on_me(character, me);
        let key = kind.to_lowercase().replace(' ', "_");
        if let Some(e) = self.effects_on(&on).into_iter().find(|e| e.spell == key) {
            self.end_effect_quietly(e.id);
            return Ok(format!("ends {feature}"));
        }
        let (conditions, modifiers, said): (Vec<String>, Vec<Modifier>, String) = match kind {
            "Dragon Wings" => (Vec::new(), vec![Modifier { target: "speed.fly".into(), op: ModOp::Max, value: sheet.speed.to_string(), source: feature.into(), ..Default::default() }], format!("a flying speed of {} feet until dismissed (a bonus action); not in armor that isn't made for them", sheet.speed)),
            "Hide in Plain Sight" => (Vec::new(), vec![Modifier { target: "skill.stealth".into(), op: ModOp::Add, value: "10".into(), source: feature.into(), ..Default::default() }], "after a minute of camouflage, +10 to Stealth while they stay still against a solid surface; use it again when they move or act".to_string()),
            _ => (vec!["invisible".into()], Vec::new(), "invisible in dim light or darkness until they move or take an action or a reaction; use it again then".to_string()),
        };
        let hold = SpellOn { spell: key, name: feature.to_string(), by: on.clone(), by_pc: character.into(), by_name: sheet.name.clone(), conditions, modifiers, plain: true, ..Default::default() };
        self.put_effect(&on, hold);
        Ok(format!("uses {feature}: {said}"))
    }

    #[allow(clippy::too_many_arguments)]
    fn timed_on_self(&mut self, character: &str, feature: &str, key: &str, sheet: &Sheet, me: Option<&str>, rounds: u32, said: &str) -> Result<String, String> {
        if crate::features::pool_of(sheet, feature).is_some() {
            self.need(character, feature, 1)?;
            self.spend_use(character, feature, 1);
        }
        let on = self.on_me(character, me);
        let hold = SpellOn { spell: key.into(), name: feature.to_string(), by: on.clone(), by_pc: character.into(), by_name: sheet.name.clone(), rounds_left: Some(rounds), until_turn_end: rounds == 1, plain: true, ..Default::default() };
        self.put_effect(&on, hold);
        Ok(format!("uses {feature}: {said}"))
    }

    fn frenzy(&mut self, character: &str, me: Option<&str>) -> Result<String, String> {
        if !self.is_raging(character) {
            return Err("Frenzy is for when you rage: rage first".into());
        }
        let on = self.on_me(character, me);
        if self.campaign.encounter.find(&on).is_some_and(|c| c.conditions.iter().any(|x| x == "frenzied")) {
            return Err("already in a frenzy".into());
        }
        self.add_condition(&on, "frenzied");
        if let Some(ch) = self.campaign.character_mut(character) {
            if !ch.conditions.iter().any(|x| x == "frenzied") {
                ch.conditions.push("frenzied".into());
            }
        }
        Ok("goes into a frenzy: one melee weapon attack as a bonus action on each turn of this rage, and a level of exhaustion when it ends".into())
    }

    fn tranquility(&mut self, character: &str, sheet: &Sheet, me: Option<&str>) -> Result<String, String> {
        let on = self.on_me(character, me);
        if self.effects_on(&on).iter().any(|e| e.spell == "tranquility") {
            return Err("Tranquility is already on you".into());
        }
        let dc = 8 + sheet.abilities.modifier("wis") + sheet.proficiency_bonus;
        let hold = SpellOn { spell: "tranquility".into(), name: "Tranquility (sanctuary)".into(), by: on.clone(), by_pc: character.into(), by_name: sheet.name.clone(), dc, mark: format!("sanctuary, DC {dc} Wisdom"), plain: true, ..Default::default() };
        self.put_effect(&on, hold);
        Ok(format!("uses Tranquility: sanctuary on themself until their next long rest (a creature that attacks them makes a DC {dc} Wisdom save or picks another target); it ends when they attack or cast a spell on a hostile creature"))
    }

    /// Preserve Life: 5 hit points for each cleric level, shared among those
    /// within 30 feet, none of them above half their hit points.
    /// `choice` is `id=points,id=points`; alone, `target` gets them all.
    fn preserve_life(&mut self, character: &str, feature: &str, sheet: &Sheet, me: Option<&str>, target: &str, choice: &str) -> Result<String, String> {
        self.need(character, feature, 1)?;
        let pool = 5 * self.campaign.character(character).map(|c| c.class_level("cleric")).unwrap_or(0) as i32;
        let mut shares: Vec<(String, i32)> = choice.split(',').filter_map(|p| p.split_once('=')).filter_map(|(id, n)| n.trim().parse::<i32>().ok().filter(|n| *n > 0).map(|n| (id.trim().to_string(), n))).collect();
        // (no id: themself)
        for s in shares.iter_mut().filter(|s| s.0.is_empty()) {
            s.0 = self.on_me(character, me);
        }
        if shares.is_empty() {
            shares.push((target.to_string(), pool));
        }
        if shares.iter().map(|s| s.1).sum::<i32>() > pool {
            return Err(format!("Preserve Life restores {pool} hit points in all"));
        }
        for (id, _) in &shares {
            let kind = self.kind_of(id);
            if kind.contains("undead") || kind.contains("construct") {
                return Err("Preserve Life has no effect on undead and constructs".into());
            }
            if let Some(m) = me {
                if !self.within(m, id, 30) {
                    return Err(format!("{} is more than 30 feet away", self.who_is(id)));
                }
            }
        }
        self.spend_use(character, feature, 1);
        let mut parts = Vec::new();
        for (id, n) in shares {
            let (hp, max) = match self.campaign.encounter.find(&id) {
                Some(c) => (c.hp, c.hp_max),
                None => self.campaign.character(&id).map(|c| c.hp.current).zip(self.sheet(&id).map(|s| s.hp_max)).unwrap_or((0, 0)),
            };
            let room = (max / 2 - hp).max(0);
            let got = self.heal_someone(&id, n.min(room));
            parts.push(format!("{} regains {got}", self.who_is(&id)));
        }
        let _ = sheet;
        Ok(format!("uses {feature}: {} (no one above half their hit points)", parts.join(", ")))
    }

    fn quivering_palm_ends(&mut self, character: &str, sheet: &Sheet, me: Option<&str>, target: &str) -> Result<String, String> {
        let e = self.effects_on(target).into_iter().find(|e| e.spell == "quivering_palm" && e.by_pc == character).ok_or("no vibrations of yours in that creature: land an unarmed strike with Quivering Palm first")?;
        let _ = me;
        let dc = 8 + sheet.proficiency_bonus + sheet.abilities.modifier("wis");
        let tname = self.who_is(target);
        self.end_effect_quietly(e.id);
        let (made, line) = self.feature_save(target, "con", dc, "Quivering Palm", None);
        Ok(match made {
            Some(false) => {
                let hp = self.campaign.encounter.find(target).map_or(0, |c| c.hp);
                let (_, note) = self.settled_damage(target, hp.max(0), "");
                format!("ends the vibrations of Quivering Palm: {line}: {tname} drops to 0 hit points{note}")
            }
            Some(true) => {
                self.rng.about(format!("{}: Quivering Palm on {tname} (10d10 necrotic)", sheet.name));
                let n = crate::expr::roll("10d10", &Env::new(), &mut self.rng).map(|r| r.int() as i32).unwrap_or(55);
                let (lost, note) = self.deal_damage(target, n, "necrotic");
                format!("ends the vibrations of Quivering Palm: {line}: {tname} takes {n} necrotic ({lost} to HP){note}")
            }
            None => format!("ends the vibrations of Quivering Palm: {line}: failed, {tname} drops to 0 hit points; made, 10d10 necrotic (the DM applies it)"),
        })
    }

    fn intimidating_presence(&mut self, character: &str, sheet: &Sheet, me: Option<&str>, target: &str) -> Result<String, String> {
        if let Some(m) = me {
            if m == target {
                return Err("pick a creature to frighten".into());
            }
            if !self.within(m, target, 30) {
                return Err(format!("{} is more than 30 feet away", self.who_is(target)));
            }
        }
        let dc = 8 + sheet.proficiency_bonus + sheet.abilities.modifier("cha");
        let hold = SpellOn { spell: "intimidating_presence".into(), name: "Intimidating Presence".into(), by: me.unwrap_or_default().into(), by_pc: character.into(), by_name: sheet.name.clone(), rounds_left: Some(1), until_turn_end: true, conditions: vec!["frightened".into()], plain: true, ..Default::default() };
        let (_, line) = self.feature_save(target, "wis", dc, "Intimidating Presence", Some(hold));
        Ok(format!("uses Intimidating Presence: {line} (frightened until the end of their next turn; their action each turn keeps it up; it ends out of sight or past 60 feet)"))
    }

    fn draconic_presence(&mut self, character: &str, sheet: &Sheet, me: Option<&str>, choice: &str) -> Result<String, String> {
        let condition = match choice.trim() {
            "awe" | "charmed" => "charmed",
            "fear" | "frightened" | "" => "frightened",
            _ => return Err("awe or fear?".into()),
        };
        self.need(character, "Font of Magic", 5)?;
        self.spend_use(character, "Font of Magic", 5);
        let dc = sheet.spellcasting.iter().find(|b| b.class == "sorcerer").map(|b| b.save_dc).unwrap_or(8 + sheet.proficiency_bonus + sheet.abilities.modifier("cha"));
        let party = me.and_then(|m| self.campaign.encounter.find(m)).is_none_or(|c| c.with_party());
        let foes: Vec<String> = self.campaign.encounter.combatants.iter().filter(|c| c.hp > 0 && c.with_party() != party && c.lair_of().is_none()).filter(|c| me.is_none_or(|m| self.within(m, &c.id, 60))).map(|c| c.id.clone()).collect();
        let mut parts = Vec::new();
        for t in foes {
            let hold = SpellOn { spell: "draconic_presence".into(), name: "Draconic Presence".into(), by: me.unwrap_or_default().into(), by_pc: character.into(), by_name: sheet.name.clone(), rounds_left: Some(10), concentration: true, conditions: vec![condition.into()], then_immune: "draconic_presence".into(), ..Default::default() };
            let (_, line) = self.feature_save(&t, "wis", dc, "Draconic Presence", Some(hold));
            parts.push(line);
        }
        if let Some(c) = me.and_then(|m| self.campaign.encounter.find_mut(m)) {
            c.concentrating_on = "Draconic Presence".into();
        }
        if parts.is_empty() {
            parts.push("no hostile creature within 60 feet".into());
        }
        Ok(format!("spends 5 sorcery points on Draconic Presence ({}, 1 minute, concentration): {}", if condition == "charmed" { "awe" } else { "fear" }, parts.join("; ")))
    }

    /// Stand Against the Tide: the creature whose melee attack just missed
    /// them repeats it against another creature of their choice.
    fn stand_against_the_tide(&mut self, me: Option<&str>, target: &str) -> Result<String, String> {
        let m = me.ok_or("Stand Against the Tide is for a fight")?;
        self.reaction_check(m)?;
        let (attacker, action) = self.campaign.encounter.find(m).and_then(|c| c.missed_by.clone()).ok_or("no melee attack has just missed you")?;
        if target == attacker || target == m {
            return Err("pick another creature for it to attack (not itself)".into());
        }
        let r = self.creature_attack(&attacker, action, target, crate::play::RollMode::Normal)?;
        self.spend_reaction(m);
        if let Some(c) = self.campaign.encounter.find_mut(m) {
            c.missed_by = None;
        }
        Ok(format!("uses Stand Against the Tide: {} repeats its attack: {}", self.who_is(&attacker), r.text))
    }

    /// A die added to a check or save just rolled (Dark One's Own Luck,
    /// Peerless Skill): rolled here, and said for the table to add.
    fn luck_die(&mut self, character: &str, feature: &str, pool: &str, dice: &str, sheet: &Sheet) -> Result<String, String> {
        self.need(character, pool, 1)?;
        self.spend_use(character, pool, 1);
        self.rng.about(format!("{}: {feature} ({dice})", sheet.name));
        let n = crate::expr::roll(dice, &Env::new(), &mut self.rng).map(|r| r.int()).unwrap_or(1);
        Ok(format!("uses {feature}: {dice} = {n}, added to the ability check{} just rolled", if feature == "Peerless Skill" { "" } else { " or saving throw" }))
    }
}
