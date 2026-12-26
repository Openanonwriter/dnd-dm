//! Class options that change a spell as it is cast: the sorcerer's
//! Metamagic, the warlock's Eldritch Invocations (Agonizing Blast,
//! Repelling Blast, Eldritch Spear and the ones that cast a spell at will)
//! and the evoker's Sculpt Spells. A warlock's Fiendish Resilience and a
//! bard's Song of Rest are here too. Dice stay the player's.

use serde::{Deserialize, Serialize};

use crate::model::Spell;
use crate::passives::has;
use crate::play::ActionResult;
use crate::sheet::Sheet;
use crate::World;

/// How a character casts this time: Metamagic, and who is shielded from it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CastOpts {
    /// Metamagic options used, by key: `careful`, `distant`, `empowered`,
    /// `extended`, `heightened`, `quickened`, `subtle`, `twinned`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub metamagic: Vec<String>,
    /// Careful Spell: creatures (combatant ids) among the targets who make
    /// their save whatever they roll.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub protect: Vec<String>,
    /// Heightened Spell: the target with disadvantage on its first save
    /// (unset with one target: that one).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub heighten: String,
}

/// The Metamagic options: key, the option's name, and its cost in sorcery
/// points (Twinned Spell's depends on the spell: see [`metamagic_cost`]).
pub const METAMAGIC: [(&str, &str, u32); 8] = [
    ("careful", "Careful Spell", 1),
    ("distant", "Distant Spell", 1),
    ("empowered", "Empowered Spell", 1),
    ("extended", "Extended Spell", 1),
    ("heightened", "Heightened Spell", 3),
    ("quickened", "Quickened Spell", 2),
    ("subtle", "Subtle Spell", 1),
    ("twinned", "Twinned Spell", 0),
];

/// The option's name for a key ("careful" → "Careful Spell").
pub fn metamagic_name(key: &str) -> Option<&'static str> {
    METAMAGIC.iter().find(|(k, _, _)| *k == key).map(|(_, n, _)| *n)
}

/// Sorcery points an option costs on this spell, cast at `slot`: Twinned
/// Spell costs the spell's level (1 for a cantrip).
pub fn metamagic_cost(key: &str, spell: &Spell, slot: u32) -> u32 {
    match key {
        "twinned" => slot.max(spell.level).max(1),
        _ => METAMAGIC.iter().find(|(k, _, _)| *k == key).map(|(_, _, c)| *c).unwrap_or(0),
    }
}

/// The Metamagic options this sheet knows, by key.
pub fn known_metamagic(sheet: &Sheet) -> Vec<&'static str> {
    METAMAGIC.iter().filter(|(_, n, _)| has(sheet, n)).map(|(k, _, _)| *k).collect()
}

fn range_feet(spell: &Spell) -> Option<u32> {
    let r = spell.range.trim().to_lowercase();
    if r.starts_with("touch") {
        return Some(0);
    }
    let n: String = r.chars().take_while(|c| c.is_ascii_digit()).collect();
    let n: u32 = n.parse().ok()?;
    Some(if r.contains("mile") { n * 5280 } else { n })
}

fn lasts_a_minute(spell: &Spell) -> bool {
    let d = spell.duration.to_lowercase();
    ["minute", "hour", "day"].iter().any(|w| d.contains(w))
}

fn one_action(spell: &Spell) -> bool {
    let t = spell.casting_time.trim().to_lowercase();
    t == "1 action" || t == "action"
}

/// Why this option can't be used on this spell, if it can't.
pub fn metamagic_refusal(key: &str, spell: &Spell) -> Option<String> {
    let name = metamagic_name(key)?;
    let self_only = spell.range.trim().to_lowercase().starts_with("self");
    let why = match key {
        "careful" | "heightened" if spell.save.trim().is_empty() => "only for a spell that calls for a saving throw",
        "distant" if self_only || range_feet(spell).is_none_or(|f| f > 0 && f < 5) => "only for a spell with a range of touch or 5 feet or more",
        "extended" if !lasts_a_minute(spell) => "only for a spell that lasts 1 minute or longer",
        "quickened" if !one_action(spell) => "only for a spell cast with 1 action",
        "twinned" if self_only || spell.area.is_some() => "only for a spell that targets one creature",
        "empowered" if spell.damage.trim().is_empty() => "only for a spell that rolls damage",
        _ => return None,
    };
    Some(format!("{name}: {why}"))
}

/// Invocations that let a warlock cast a spell at will, with no slot:
/// the invocation and the spell's id.
pub const AT_WILL_INVOCATIONS: [(&str, &str); 10] = [
    ("Armor of Shadows", "mage_armor"),
    ("Ascendant Step", "levitate"),
    ("Beast Speech", "speak_with_animals"),
    ("Eldritch Sight", "detect_magic"),
    ("Fiendish Vigor", "false_life"),
    ("Mask of Many Faces", "disguise_self"),
    ("Master of Myriad Forms", "alter_self"),
    ("Misty Visions", "silent_image"),
    ("Otherworldly Leap", "jump"),
    ("Whispers of the Grave", "speak_with_dead"),
];

/// The spells this sheet may cast at will through its invocations.
pub fn at_will_spells(sheet: &Sheet) -> Vec<String> {
    AT_WILL_INVOCATIONS.iter().filter(|(inv, _)| has(sheet, inv)).map(|(_, s)| s.to_string()).collect()
}

/// Repelling Blast pushes up to 10 feet; Eldritch Spear's range.
pub const REPEL_FEET: u32 = 10;
pub const SPEAR_RANGE: &str = "300 feet";

/// Damage types Fiendish Resilience may pick.
pub const DAMAGE_TYPES: [&str; 13] = ["acid", "bludgeoning", "cold", "fire", "force", "lightning", "necrotic", "piercing", "poison", "psychic", "radiant", "slashing", "thunder"];

/// A ranger's Favored Enemy and Natural Explorer, as notes on the rolls
/// they change: which enemy and which terrain is the table's to say.
pub fn ranger_notes(s: &mut Sheet) {
    let enemy = crate::passives::has(s, "Favored Enemy");
    let explorer = crate::passives::has(s, "Natural Explorer");
    for line in s.skills.iter_mut() {
        if enemy && line.key == "survival" {
            line.notes.push("Favored Enemy: advantage to track your favored enemies".into());
        }
        if enemy && line.ability == "int" {
            line.notes.push("Favored Enemy: advantage to recall information about your favored enemies".into());
        }
        if explorer && line.proficient && !line.expertise && matches!(line.ability.as_str(), "int" | "wis") {
            line.notes.push("Natural Explorer: double proficiency bonus on checks about your favored terrain".into());
        }
    }
}

impl World {
    /// Check the Metamagic a character chose for this spell and what it
    /// costs. Nothing is spent here.
    pub(crate) fn metamagic_check(&self, character: &str, sheet: &Sheet, spell: &Spell, slot: u32, targets: &[String], opts: &CastOpts) -> Result<u32, String> {
        if opts.metamagic.is_empty() {
            if !opts.protect.is_empty() {
                return Err("only Careful Spell shields creatures from a spell".into());
            }
            return Ok(0);
        }
        let mut cost = 0;
        for key in &opts.metamagic {
            let name = metamagic_name(key).ok_or_else(|| format!("no Metamagic called {key}"))?;
            if !has(sheet, name) {
                return Err(format!("{} doesn't know {name}", sheet.name));
            }
            if let Some(why) = metamagic_refusal(key, spell) {
                return Err(why);
            }
            cost += metamagic_cost(key, spell, slot);
        }
        // one option a spell, Empowered Spell besides
        if opts.metamagic.iter().filter(|k| *k != "empowered").count() > 1 {
            return Err("only one Metamagic option a spell (Empowered Spell can go with another)".into());
        }
        let used = |k: &str| opts.metamagic.iter().any(|x| x == k);
        if used("careful") {
            let most = sheet.abilities.modifier("cha").max(1) as usize;
            if opts.protect.is_empty() {
                return Err("Careful Spell: pick who it shields".into());
            }
            if opts.protect.len() > most {
                return Err(format!("Careful Spell shields {most} creature{} at most", if most == 1 { "" } else { "s" }));
            }
            if let Some(p) = opts.protect.iter().find(|p| !targets.contains(p)) {
                return Err(format!("{} isn't caught by the spell", self.who_is(p)));
            }
        } else if !opts.protect.is_empty() {
            return Err("only Careful Spell shields creatures from a spell".into());
        }
        if used("twinned") && targets.len() > 2 {
            return Err("Twinned Spell: two targets at most".into());
        }
        if used("heightened") && targets.len() > 1 && !targets.contains(&opts.heighten) {
            return Err("Heightened Spell: pick which target has disadvantage".into());
        }
        let left = self.uses_left(character, "Font of Magic");
        if cost > left {
            return Err(format!("not enough sorcery points: {cost} needed, {left} left"));
        }
        Ok(cost)
    }

    /// Repelling Blast: push a creature up to 10 feet straight away from
    /// the caster, stopping at a wall or another creature. How far it went.
    pub(crate) fn push_away(&mut self, from: &str, target: &str, feet: u32) -> u32 {
        let e = &self.campaign.encounter;
        let (Some(a), Some(t)) = (e.find(from), e.find(target)) else { return 0 };
        let (Some(ap), Some(tp)) = (a.pos, t.pos) else { return 0 };
        let rules = &self.library.rules;
        // Large or smaller
        if rules.size_squares(&t.size) > 2 {
            return 0;
        }
        let side = rules.size_squares(&t.size).max(1);
        let (dx, dy) = ((tp.x - ap.x).signum(), (tp.y - ap.y).signum());
        if dx == 0 && dy == 0 {
            return 0;
        }
        let map = &self.campaign.map;
        let squares = feet / map.feet_per_square.max(1);
        let mut at = tp;
        for _ in 0..squares {
            let next = crate::grid::Pos::new(at.x + dx, at.y + dy);
            let taken = e.combatants.iter().any(|o| o.id != t.id && o.pos == Some(next));
            if taken || crate::vision::find_path(map, at, next, side, 1).is_none() {
                break;
            }
            at = next;
        }
        if at == tp {
            return 0;
        }
        let moved = (at.x - tp.x).unsigned_abs().max((at.y - tp.y).unsigned_abs()) * map.feet_per_square;
        if let Some(c) = self.campaign.encounter.find_mut(target) {
            c.pos = Some(at);
        }
        self.update_explored();
        moved
    }

    /// A bard in the party who can sing at a short rest: their name and the
    /// Song of Rest die (d6, d8 at 9th level, d10 at 13th, d12 at 17th).
    pub(crate) fn song_of_rest(&self) -> Option<(String, String)> {
        self.campaign.characters.iter().filter(|c| !c.is_dead() && c.hp.current > 0).find_map(|c| {
            let s = self.sheet(&c.id)?;
            if !has(&s, "Song of Rest") {
                return None;
            }
            let die = match crate::passives::level_for(c, &s, "Song of Rest", "bard") {
                17.. => "d12",
                13.. => "d10",
                9.. => "d8",
                _ => "d6",
            };
            Some((c.name.clone(), die.to_string()))
        })
    }

    /// Fiendish Resilience: after a short or long rest, the warlock picks a
    /// damage type to resist until they pick another.
    pub fn pc_fiendish_resilience(&mut self, character: &str, damage_type: &str) -> Result<ActionResult, String> {
        let sheet = self.sheet(character).ok_or("no such character")?;
        if !has(&sheet, "Fiendish Resilience") {
            return Err(format!("{} doesn't have Fiendish Resilience", sheet.name));
        }
        let t = damage_type.trim().to_lowercase();
        if !DAMAGE_TYPES.contains(&t.as_str()) {
            return Err(format!("{damage_type} isn't a damage type"));
        }
        if self.campaign.encounter.active && self.pc_combatant(character).is_some() {
            return Err("Fiendish Resilience is picked when a rest ends, not in a fight".into());
        }
        let ch = self.campaign.character_mut(character).ok_or("no such character")?;
        ch.choices.insert("Fiendish Resilience".into(), vec![t.clone()]);
        self.sync_combatant_from_pc(character);
        let text = format!("Fiendish Resilience: resistance to {t} damage");
        self.campaign.say(&sheet.name, text.clone(), "feature");
        self.touch();
        Ok(ActionResult { text, ..Default::default() })
    }
}

impl World {
    /// A fall (the DM's Fall button): 1d6 bludgeoning for every 10 feet, up
    /// to 20d6, rolled like a trap's damage, and prone after any damage.
    /// A monk with Slow Fall takes off five times their monk level with
    /// their reaction. The line for the table.
    pub fn fall(&mut self, combatant: &str, feet: u32) -> Result<String, String> {
        let c = self.campaign.encounter.find(combatant).cloned().ok_or("no such combatant")?;
        let dice = (feet / 10).min(20);
        if dice == 0 {
            let line = format!("{} drops {feet} ft and lands unhurt", c.name);
            self.campaign.say("", line.clone(), "turn");
            return Ok(line);
        }
        self.rng.about(format!("{}: a {feet} ft fall ({dice}d6)", c.name));
        let mut total = 0;
        for _ in 0..dice {
            total += self.rng.roll_die(6) as i32;
        }
        let mut line = format!("{} falls {feet} ft: {dice}d6 = {total}", c.name);
        // Slow Fall: a monk's reaction takes some of it off
        if let Some(pc) = self.pc_of(combatant) {
            let sheet = self.sheet(&pc);
            let monk = match (self.campaign.character(&pc), sheet.as_ref()) { (Some(ch), Some(s)) => crate::passives::level_for(ch, s, "Slow Fall", "monk"), _ => 0 };
            let slow = sheet.as_ref().is_some_and(|s| has(s, "Slow Fall"));
            if slow && monk > 0 && !c.reaction_used && self.can_act(combatant).is_ok() {
                let cut = (5 * monk) as i32;
                total = (total - cut).max(0);
                line.push_str(&format!(", Slow Fall takes off {cut} (their reaction)"));
                if self.campaign.encounter.active {
                    if let Some(cm) = self.campaign.encounter.find_mut(combatant) {
                        cm.reaction_used = true;
                    }
                }
            }
        }
        let (lost, note) = self.deal_damage(combatant, total, "bludgeoning");
        line.push_str(&format!(", takes {lost} bludgeoning damage{note}"));
        if total > 0 {
            self.add_condition(combatant, "prone");
            if let Some(ch) = self.pc_of(combatant).and_then(|pc| self.campaign.character_mut(&pc)) {
                if !ch.conditions.iter().any(|x| x == "prone") {
                    ch.conditions.push("prone".into());
                }
            }
            line.push_str(" and lands prone");
        }
        self.campaign.say("", line.clone(), "turn");
        self.touch();
        Ok(line)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spell(range: &str, time: &str, duration: &str, save: &str) -> Spell {
        Spell { range: range.into(), casting_time: time.into(), duration: duration.into(), save: save.into(), damage: "8d6".into(), level: 3, ..Default::default() }
    }

    #[test]
    fn metamagic_fits_the_spell() {
        let fireball = Spell { area: Some(Default::default()), ..spell("150 feet", "1 action", "Instantaneous", "dex") };
        assert!(metamagic_refusal("careful", &fireball).is_none());
        assert!(metamagic_refusal("twinned", &fireball).is_some());
        assert!(metamagic_refusal("extended", &fireball).is_some());
        assert!(metamagic_refusal("distant", &fireball).is_none());
        let shield = spell("Self", "1 reaction", "1 round", "");
        assert!(metamagic_refusal("quickened", &shield).is_some());
        assert!(metamagic_refusal("distant", &shield).is_some());
        assert!(metamagic_refusal("heightened", &shield).is_some());
        let hold = spell("60 feet", "1 action", "Concentration, up to 1 minute", "wis");
        assert!(metamagic_refusal("extended", &hold).is_none());
        assert!(metamagic_refusal("twinned", &hold).is_none());
        let touch = spell("Touch", "1 action", "1 hour", "");
        assert!(metamagic_refusal("distant", &touch).is_none());
        assert_eq!(metamagic_cost("twinned", &hold, 5), 5);
        assert_eq!(metamagic_cost("twinned", &Spell { level: 0, ..hold.clone() }, 0), 1);
        assert_eq!(metamagic_cost("heightened", &hold, 3), 3);
    }
}
