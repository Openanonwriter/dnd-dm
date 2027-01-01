//! Creature traits the app puts into play, found by name or `works_like`:
//! Pack Tactics, Sunlight Sensitivity, Magic Weapons, Charge (and Pounce,
//! Trampling Charge), Regeneration, Undead Fortitude, Legendary Resistance
//! and the Keen senses. Their numbers come from each creature's own text.
//! The DM app rolls a creature's dice; a character's save is still asked of
//! their player.

use crate::class_options::DAMAGE_TYPES;
use crate::model::{CombatantKind, Feature, LegendaryOffer};
use crate::World;

/// The traits this module knows, for the Content editor's "works like".
pub const CREATURE_BUILT_INS: &[&str] = &["Charge", "Invisibility", "Keen Hearing", "Keen Sight", "Keen Smell", "Legendary Resistance", "Magic Resistance", "Magic Weapons", "Pack Tactics", "Pounce", "Regeneration", "Resistance in Dim Light", "Sunlight Sensitivity", "Trampling Charge", "Undead Fortitude"];

/// Whether a trait is (or works like) `name`: "Legendary Resistance (3/Day)"
/// is Legendary Resistance, "Keen Hearing and Smell" is Keen Smell too.
pub fn is(t: &Feature, name: &str) -> bool {
    let n = t.name.to_lowercase();
    let want = name.to_lowercase();
    let own = n.split('(').next().unwrap_or("").trim();
    if own == want || t.works_like.eq_ignore_ascii_case(name) {
        return true;
    }
    // the Keen senses go together ("Keen Hearing and Smell")
    match want.strip_prefix("keen ") {
        Some(sense) => own.starts_with("keen ") && own.split(|c: char| !c.is_alphabetic()).any(|w| w == sense),
        None => false,
    }
}

/// What Charge does: after moving `feet` toward the target and hitting with
/// the `attack`, the extra damage and a save against a condition.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Charge {
    pub feet: u32,
    /// The attack it goes with, as the text names it ("gore").
    pub attack: String,
    pub damage: String,
    pub damage_type: String,
    pub save: String,
    pub dc: i32,
    pub condition: String,
}

/// Read Charge's numbers from its text.
pub fn charge_of(text: &str) -> Option<Charge> {
    let t = text.to_lowercase();
    let words: Vec<&str> = t.split_whitespace().collect();
    let at = words.iter().position(|w| *w == "least")?;
    let feet = words.get(at + 1)?.parse().ok()?;
    let attack = words.windows(4).find(|w| w[0] == "with" && (w[1] == "a" || w[1] == "an") && w[3].starts_with("attack")).map(|w| w[2].to_string()).unwrap_or_default();
    let mut c = Charge { feet, attack, ..Default::default() };
    // "an extra 9 (2d8) piercing damage"
    if let Some(i) = words.iter().position(|w| *w == "extra") {
        let dice = words.get(i + 2).map(|w| w.trim_matches(|c| c == '(' || c == ')')).filter(|w| w.contains('d'));
        let flat = words.get(i + 1).filter(|w| w.chars().all(|c| c.is_ascii_digit()));
        if let Some(d) = dice.map(str::to_string).or(flat.map(|w| w.to_string())) {
            c.damage = d;
            let ty = words.get(i + if dice.is_some() { 3 } else { 2 }).copied().unwrap_or("");
            if DAMAGE_TYPES.contains(&ty) {
                c.damage_type = ty.to_string();
            }
        }
    }
    // "a DC 15 Strength saving throw or be knocked prone"
    if let Some(i) = words.iter().position(|w| *w == "dc") {
        c.dc = words.get(i + 1).and_then(|n| n.parse().ok()).unwrap_or(0);
        c.save = words.get(i + 2).map(|a| crate::traps::ability_key(a)).unwrap_or_default();
    }
    if c.dc > 0 {
        c.condition = ["prone", "grappled", "restrained", "stunned", "frightened"].into_iter().find(|k| t.contains(&format!("be knocked {k}")) || t.contains(&format!("be {k}"))).unwrap_or("").to_string();
    }
    Some(c)
}

/// Regeneration: how many hit points it gets back, and the damage types
/// that stop it ("If the troll takes acid or fire damage").
pub fn regeneration_of(text: &str) -> (i32, Vec<String>) {
    let t = text.to_lowercase();
    let words: Vec<&str> = t.split_whitespace().collect();
    let amount = words.windows(3).find(|w| w[0].starts_with("regain") && w[2].starts_with("hit")).and_then(|w| w[1].parse().ok()).unwrap_or(0);
    let stops = match t.find(" takes ") {
        Some(i) => {
            let rest = &t[i + 7..];
            let clause = &rest[..rest.find(" damage").unwrap_or(0)];
            DAMAGE_TYPES.into_iter().filter(|d| clause.split(|c: char| !c.is_alphabetic()).any(|w| w == *d)).map(str::to_string).collect()
        }
        None => Vec::new(),
    };
    (amount, stops)
}

/// A trait that gives resistance while in dim light or darkness, by its
/// words or by `works_like = "Resistance in Dim Light"`.
pub fn dim_light_resistance(t: &Feature) -> bool {
    let d = t.description.to_lowercase();
    is(t, "Resistance in Dim Light") || t.works_like.eq_ignore_ascii_case("Resistance in Shadow") || (d.contains("while in dim light or darkness") && d.contains("has resistance to damage"))
}

/// Resistance in dim light: the damage it doesn't resist ("resistance to damage
/// that isn't force, psychic, or radiant").
pub fn shadow_exceptions(text: &str) -> Vec<String> {
    let t = text.to_lowercase();
    let rest = t.split_once("isn't").map(|r| r.1.split('.').next().unwrap_or("").to_string()).unwrap_or_default();
    DAMAGE_TYPES.into_iter().filter(|d| rest.split(|c: char| !c.is_alphabetic()).any(|w| w == *d)).map(str::to_string).collect()
}

/// Invisibility as a trait ("The stalker is invisible."): always so, and not
/// an action it takes.
pub fn always_invisible(c: &crate::model::Creature) -> bool {
    c.traits.iter().any(|t| is(t, "Invisibility") && (t.works_like.eq_ignore_ascii_case("Invisibility") || t.description.trim_end_matches('.').to_lowercase().ends_with(" is invisible")))
}

/// "Legendary Resistance (3/Day)": 3 (1 when it says none).
pub fn per_day(name: &str) -> u32 {
    name.split('(').nth(1).and_then(|r| r.split('/').next()).and_then(|n| n.trim().parse().ok()).unwrap_or(1)
}

impl World {
    /// A creature combatant's trait that is (or works like) `name`.
    pub fn creature_trait(&self, combatant: &str, name: &str) -> Option<Feature> {
        let c = self.campaign.encounter.find(combatant)?;
        let CombatantKind::Creature { template } = &c.kind else { return None };
        self.library.creatures.get(template)?.traits.iter().find(|t| is(t, name)).cloned()
    }

    /// Whether a creature with resistance in dim light or darkness resists `damage_type`
    /// where it stands; None when no map tells how lit it is.
    pub(crate) fn shadow_resists(&self, c: &crate::model::Combatant, damage_type: &str) -> Option<bool> {
        let CombatantKind::Creature { template } = &c.kind else { return Some(false) };
        let Some(t) = self.library.creatures.get(template).and_then(|cr| cr.traits.iter().find(|t| dim_light_resistance(t))) else { return Some(false) };
        if shadow_exceptions(&t.description).iter().any(|x| x == damage_type) {
            return Some(false);
        }
        self.light_on(c).map(|l| l < 2)
    }

    /// Pack Tactics: an ally of the attacker's that can act is within 5
    /// feet of the target.
    pub(crate) fn pack_tactics(&self, attacker: &str, target: &str) -> bool {
        if self.creature_trait(attacker, "Pack Tactics").is_none() {
            return false;
        }
        let e = &self.campaign.encounter;
        let (Some(a), Some(t)) = (e.find(attacker), e.find(target)) else { return false };
        let pc = |c: &crate::model::Combatant| c.with_party();
        let rules = &self.library.rules;
        let rule = self.campaign.settings.distance_rule;
        e.combatants.iter().any(|o| {
            o.id != a.id && o.id != t.id && o.hp > 0 && pc(o) == pc(a) && !o.conditions.iter().any(|k| matches!(k.as_str(), "incapacitated" | "paralyzed" | "petrified" | "stunned" | "unconscious")) && crate::grid::combatant_distance_ft(o, t, rules, rule).is_some_and(|d| d <= 5)
        })
    }

    /// Sunlight Sensitivity: the map is in daylight.
    pub(crate) fn sunlit(&self, combatant: &str) -> bool {
        self.creature_trait(combatant, "Sunlight Sensitivity").is_some() && self.campaign.map.darkness <= 0.0 && self.campaign.map.width > 0
    }

    /// Charge, when it moved far enough this turn and the attack is the one
    /// its text names (or the text names none).
    pub(crate) fn charge_for(&self, attacker: &str, attack: &str) -> Option<(String, Charge)> {
        let moved = self.campaign.encounter.find(attacker)?.moved;
        for name in ["Charge", "Pounce", "Trampling Charge"] {
            if let Some(t) = self.creature_trait(attacker, name) {
                let c = charge_of(&t.description)?;
                let fits = c.attack.is_empty() || attack.to_lowercase().contains(&c.attack);
                if moved >= c.feet && fits {
                    return Some((t.name.clone(), c));
                }
            }
        }
        None
    }

    /// The damage types a combatant took, for Regeneration.
    pub(crate) fn note_hurt(&mut self, target: &str, damage_type: &str) {
        let dt = damage_type.trim().to_lowercase();
        if let Some(c) = self.campaign.encounter.find_mut(target).filter(|_| !dt.is_empty()) {
            if !c.hurt_by.contains(&dt) {
                c.hurt_by.push(dt);
            }
        }
    }

    /// Undead Fortitude: dropped to 0 by `amount` of damage that isn't
    /// radiant and isn't a critical hit's, a Constitution save (DC 5 + the
    /// damage) keeps it at 1. A line for the log.
    pub(crate) fn undead_fortitude(&mut self, target: &str, amount: i32, damage_type: &str) -> String {
        let Some(t) = self.creature_trait(target, "Undead Fortitude") else { return String::new() };
        let name = self.who_is(target);
        if damage_type.eq_ignore_ascii_case("radiant") || self.crit_now {
            return format!(" · {}: no save ({})", t.name, if self.crit_now { "a critical hit" } else { "radiant damage" });
        }
        let dc = 5 + amount;
        let bonus = self.save_bonus(target, "con");
        self.rng.about(format!("{}: {name}'s Constitution save", t.name));
        let (d, _) = self.dice_of(target, |w| w.d20(crate::play::RollMode::Normal));
        let total = d + bonus;
        if total >= dc {
            if let Some(c) = self.campaign.encounter.find_mut(target) {
                c.hp = 1;
            }
            format!(" · {}: {name} makes the DC {dc} Constitution save ({total}) and drops to 1 hit point instead", t.name)
        } else {
            format!(" · {}: {name} fails the DC {dc} Constitution save ({total})", t.name)
        }
    }

    /// Down, but it gets up again unless fire or acid stopped it (a troll):
    /// its turn isn't skipped.
    pub(crate) fn regenerates_from_zero(&self, combatant: &str) -> bool {
        self.campaign.encounter.find(combatant).is_some_and(|c| !c.is_dead()) && self.creature_trait(combatant, "Regeneration").is_some_and(|t| t.description.to_lowercase().contains("dies only if"))
    }

    /// Regeneration at the start of a creature's turn: hit points back,
    /// unless it took damage that stops it, or is at 0. Then a fresh count
    /// of what hurts it.
    pub(crate) fn regenerate(&mut self, combatant: &str) {
        let trait_ = self.creature_trait(combatant, "Regeneration");
        let Some(c) = self.campaign.encounter.find(combatant).cloned() else { return };
        if let Some(c) = self.campaign.encounter.find_mut(combatant) {
            c.hurt_by.clear();
        }
        let Some(t) = trait_ else { return };
        let (amount, stops) = regeneration_of(&t.description);
        if amount <= 0 || c.hp >= c.hp_max {
            return;
        }
        // a troll "dies only if it starts its turn with 0 hit points and doesn't regenerate"
        let from_zero = t.description.to_lowercase().contains("dies only if");
        let line = if c.hp <= 0 && (!from_zero || c.is_dead()) {
            format!("{}: {} is at 0 hit points and doesn't regenerate", t.name, c.name)
        } else if let Some(why) = c.hurt_by.iter().find(|d| stops.contains(d)) {
            if c.hp <= 0 {
                if let Some(cm) = self.campaign.encounter.find_mut(combatant) {
                    cm.set_dead(true);
                }
                format!("{}: {} took {why} damage and starts its turn at 0 hit points: it dies", t.name, c.name)
            } else {
                format!("{}: {} took {why} damage, so it doesn't regenerate this turn", t.name, c.name)
            }
        } else {
            let back = amount.min(c.hp_max - c.hp);
            if let Some(cm) = self.campaign.encounter.find_mut(combatant) {
                cm.hp += back;
            }
            format!("{}: {} regains {back} hit points", t.name, c.name)
        };
        self.campaign.say(&c.name, line, "feature");
    }

    /// Legendary Resistance: before a failed save lands, how the creature
    /// is now, for the DM to turn it into a success. Whether it has any left.
    pub(crate) fn offer_legendary(&mut self, target: &str, effect: &crate::asks::AskEffect, hold: &str) -> bool {
        let Some(t) = self.creature_trait(target, "Legendary Resistance") else { return false };
        let Some(c) = self.campaign.encounter.find(target).cloned() else { return false };
        if c.legendary_used >= per_day(&t.name) {
            return false;
        }
        let offer = LegendaryOffer { source: effect.source.clone(), hp: c.hp, temp_hp: c.temp_hp, conditions: c.conditions.clone(), pos: c.pos, hold: hold.to_string(), again: None, effect: effect.clone() };
        if let Some(cm) = self.campaign.encounter.find_mut(target) {
            cm.legendary_offer = Some(Box::new(offer));
        }
        true
    }

    /// How many Legendary Resistances a creature has left, of how many.
    pub fn legendary_left(&self, combatant: &str) -> Option<(u32, u32)> {
        let t = self.creature_trait(combatant, "Legendary Resistance")?;
        let used = self.campaign.encounter.find(combatant)?.legendary_used;
        let max = per_day(&t.name);
        Some((max.saturating_sub(used), max))
    }

    /// The DM turns the failed save into a success: the creature is put back
    /// as it was, then the save lands as made.
    pub fn legendary_succeed(&mut self, combatant: &str) -> Result<String, String> {
        let c = self.campaign.encounter.find(combatant).cloned().ok_or("no such combatant")?;
        let offer = c.legendary_offer.clone().ok_or("no failed save to change")?;
        let (left, _) = self.legendary_left(combatant).ok_or("it has no Legendary Resistance")?;
        if left == 0 {
            return Err("no Legendary Resistance left".into());
        }
        self.unfail(combatant, &offer);
        if let Some(cm) = self.campaign.encounter.find_mut(combatant) {
            cm.legendary_used += 1;
        }
        let effect = crate::asks::AskEffect { spell_on: None, ..offer.effect.clone() };
        let landed = self.save_lands(combatant, &effect, true, &format!("{} uses Legendary Resistance to succeed instead", c.name));
        let left = left - 1;
        let text = format!("{landed} ({left} left)");
        self.campaign.say(&c.name, text.clone(), "feature");
        self.touch();
        Ok(text)
    }

    /// The same for a sidekick whose feature rolls a failed save again: when
    /// the app rolled it (its player is offered it with their own roll).
    pub(crate) fn offer_reroll(&mut self, target: &str, effect: &crate::asks::AskEffect, hold: &str, ability: &str, dc: i32) -> bool {
        if self.sidekick_reroll(target).is_none() {
            return false;
        }
        let Some(c) = self.campaign.encounter.find_mut(target) else { return false };
        let offer = LegendaryOffer { source: effect.source.clone(), hp: c.hp, temp_hp: c.temp_hp, conditions: c.conditions.clone(), pos: c.pos, hold: hold.to_string(), again: Some((ability.to_string(), dc)), effect: effect.clone() };
        c.legendary_offer = Some(Box::new(offer));
        true
    }

    /// The failed save is rolled again, and the new roll stands.
    pub fn reroll_save(&mut self, combatant: &str) -> Result<String, String> {
        let c = self.campaign.encounter.find(combatant).cloned().ok_or("no such combatant")?;
        let offer = c.legendary_offer.clone().ok_or("no failed save to change")?;
        let (ability, dc) = offer.again.clone().ok_or("no failed save to roll again")?;
        self.sidekick_reroll(combatant).ok_or("it is used up")?;
        self.sidekick_reroll_spent(combatant);
        let roll = format!("save:{ability}");
        let o = self.combatant_odds(combatant, &crate::odds::Call { roll: &roll, known: true, magic: offer.effect.magical, damage_type: &offer.effect.damage_type, ..Default::default() });
        let bonus = self.save_bonus(combatant, &ability) + offer.effect.cover;
        self.rng.about(format!("{}: the save again", c.name));
        let total = self.d20_mode(o.mode).0 + bonus;
        let name = crate::sheet::ability_name(&ability);
        let text = if total >= dc {
            self.unfail(combatant, &offer);
            let effect = crate::asks::AskEffect { spell_on: None, ..offer.effect.clone() };
            self.save_lands(combatant, &effect, true, &format!("{} makes the {name} save this time ({total})", c.name))
        } else {
            format!("{} fails the {name} save again ({total})", c.name)
        };
        if let Some(cm) = self.campaign.encounter.find_mut(combatant) {
            cm.legendary_offer = None;
        }
        self.campaign.say(&c.name, text.clone(), "feature");
        self.touch();
        Ok(text)
    }

    /// Back to how it was before the save failed.
    fn unfail(&mut self, combatant: &str, offer: &LegendaryOffer) {
        if !offer.hold.is_empty() {
            let ids: Vec<u64> = self.effects_on(combatant).iter().filter(|e| e.spell == offer.hold).map(|e| e.id).collect();
            for id in ids {
                self.end_effect_quietly(id);
            }
        }
        if let Some(cm) = self.campaign.encounter.find_mut(combatant) {
            cm.hp = offer.hp;
            cm.temp_hp = offer.temp_hp;
            cm.conditions = offer.conditions.clone();
            cm.pos = offer.pos.or(cm.pos);
            cm.legendary_offer = None;
        }
    }

    /// The DM lets the failed save stand.
    pub fn legendary_pass(&mut self, combatant: &str) {
        if let Some(c) = self.campaign.encounter.find_mut(combatant) {
            c.legendary_offer = None;
        }
        self.touch();
    }
}
