//! What a roll is made with before anyone rolls it: advantage or
//! disadvantage from features ("vs. poison"), conditions and exhaustion, and
//! the saves a condition fails outright. The table works it out; the player
//! still rolls their own dice.

use crate::model::CombatantKind;
use crate::play::RollMode;
use crate::sheet::Sheet;
use crate::World;

/// What a roll is for, as far as the table knows.
#[derive(Debug, Clone, Default)]
pub struct Call<'a> {
    /// `save:dex`, `check:str`, `skill:stealth`, `initiative` or `attack`.
    pub roll: &'a str,
    /// Whether the table knows what it is against; without it, a feature
    /// that holds "only when…" is a maybe for the player to judge.
    pub known: bool,
    /// Against a spell or other magic.
    pub magic: bool,
    pub damage_type: &'a str,
    /// What it is against, in its own words (a spell's description).
    pub text: &'a str,
}

/// How a roll goes, before it is rolled.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Odds {
    pub mode: RollMode,
    /// Why: "advantage: Fey Ancestry (vs. being charmed)", "disadvantage: restrained".
    pub why: Vec<String>,
    /// Features that may hold, for the player to judge ("advantage: Brave (vs. being frightened)").
    pub maybe: Vec<String>,
    /// The roll fails without a die: "paralyzed".
    pub auto_fail: Option<String>,
}

impl Odds {
    /// The caller's own choice (the DM's ask, the player's button) on top.
    pub fn with(mut self, mode: RollMode) -> Self {
        self.mode = combine(&[self.mode, mode]);
        self
    }
}

/// Advantage and disadvantage together cancel out.
pub fn combine(modes: &[RollMode]) -> RollMode {
    let adv = modes.contains(&RollMode::Advantage);
    let dis = modes.contains(&RollMode::Disadvantage);
    match (adv, dis) {
        (true, false) => RollMode::Advantage,
        (false, true) => RollMode::Disadvantage,
        _ => RollMode::Normal,
    }
}

/// Whether a feature's "only when…" holds for this roll: `None` when the
/// table can't tell.
pub fn holds(when: &str, call: &Call, conditions: &[String]) -> Option<bool> {
    let w = when.trim().to_lowercase();
    if w.is_empty() {
        return Some(true);
    }
    if !call.known {
        return None;
    }
    let has = |c: &str| conditions.iter().any(|x| x.eq_ignore_ascii_case(c));
    // Danger Sense: effects you can see, so not while blinded
    if w.contains("you can see") {
        return Some(!(has("blinded") || has("incapacitated") || has("unconscious") || has("paralyzed") || has("stunned") || has("petrified")));
    }
    let text = call.text.to_lowercase();
    // War Caster: only a save to keep concentrating
    if w.contains("concentrat") {
        return Some(text.contains("concentration"));
    }
    if w.contains("spell") || w.contains("magic") {
        return Some(call.magic);
    }
    if w.contains("poison") {
        return Some(call.damage_type.eq_ignore_ascii_case("poison") || text.contains("poison"));
    }
    if w.contains("charm") {
        return Some(text.contains("charm"));
    }
    if w.contains("frighten") || w.contains("fear") {
        return Some(text.contains("frighten") || text.contains("fear"));
    }
    if w.contains("gas") || w.contains("vapor") {
        return Some(["gas", "vapor", "fumes"].iter().any(|k| text.contains(k)));
    }
    None
}

/// The feature targets a roll answers to.
fn targets(roll: &str) -> Vec<String> {
    match roll.split_once(':') {
        Some(("save", a)) => vec![format!("save.{a}"), "save.all".into()],
        Some(("skill", s)) => vec![format!("skill.{s}"), "skill.all".into(), "check.all".into()],
        Some(("check", a)) => vec![format!("check.{a}"), "check.all".into()],
        _ if roll == "initiative" => vec!["initiative".into()],
        _ => vec![roll.to_string()],
    }
}

/// The roll's odds from its conditions, exhaustion level and features.
pub fn odds(conditions: &[String], exhaustion: u32, sheet: Option<&Sheet>, magic_resistance: bool, call: &Call) -> Odds {
    let has = |c: &str| conditions.iter().any(|x| x.eq_ignore_ascii_case(c));
    let mut adv: Vec<String> = Vec::new();
    let mut dis: Vec<String> = Vec::new();
    let mut maybe = Vec::new();
    let (kind, ability) = call.roll.split_once(':').unwrap_or((call.roll, ""));
    let mut auto_fail = None;
    match kind {
        "save" => {
            if ability == "str" || ability == "dex" {
                auto_fail = ["paralyzed", "stunned", "unconscious", "petrified"].into_iter().find(|c| has(c)).map(String::from);
            }
            if ability == "dex" && has("restrained") {
                dis.push("restrained".into());
            }
            // Dodge: not while it can't move or act
            if ability == "dex" && has("dodging") && !["incapacitated", "paralyzed", "petrified", "stunned", "unconscious", "grappled", "restrained"].iter().any(|c| has(c)) {
                adv.push("dodging".into());
            }
            if exhaustion >= 3 {
                dis.push(format!("exhaustion {exhaustion}"));
            }
        }
        "check" | "skill" | "initiative" => {
            // initiative is a Dexterity check
            for c in ["poisoned", "frightened"] {
                if has(c) {
                    dis.push(c.into());
                }
            }
            if exhaustion >= 1 {
                dis.push(format!("exhaustion {exhaustion}"));
            }
        }
        "attack" if exhaustion >= 3 => dis.push(format!("exhaustion {exhaustion}")),
        _ => {}
    }
    if magic_resistance && kind == "save" && call.known && call.magic {
        adv.push("Magic Resistance".into());
    }
    if let Some(s) = sheet {
        let mut wanted = targets(call.roll);
        // a skill is a check of its ability (Athletics: Strength)
        if let Some(sk) = call.roll.strip_prefix("skill:").and_then(|k| s.skills.iter().find(|x| x.key == k)) {
            wanted.push(format!("check.{}", sk.ability));
        }
        for e in s.edges.iter().filter(|e| wanted.contains(&e.target)) {
            let label = if e.when.is_empty() { e.source.clone() } else { format!("{} ({})", e.source, e.when) };
            match holds(&e.when, call, conditions) {
                Some(true) if e.advantage => adv.push(label),
                Some(true) => dis.push(label),
                Some(false) => {}
                None => maybe.push(format!("{}: {label}", if e.advantage { "advantage" } else { "disadvantage" })),
            }
        }
    }
    let mode = combine(&[if adv.is_empty() { RollMode::Normal } else { RollMode::Advantage }, if dis.is_empty() { RollMode::Normal } else { RollMode::Disadvantage }]);
    let why = adv.into_iter().map(|a| format!("advantage: {a}")).chain(dis.into_iter().map(|d| format!("disadvantage: {d}"))).collect();
    Odds { mode, why, maybe, auto_fail }
}

impl World {
    /// A combatant's odds on a roll: a character's with their sheet, a
    /// creature's with Magic Resistance.
    pub fn combatant_odds(&self, combatant: &str, call: &Call) -> Odds {
        let Some(c) = self.campaign.encounter.find(combatant) else { return Odds::default() };
        let mut conditions = c.conditions.clone();
        // frightened: only while what frightens it is in its sight
        let calm = !self.fear_in_sight(combatant);
        conditions.retain(|x| !(calm && x == "frightened"));
        let mut o = match &c.kind {
            CombatantKind::Pc { id } => {
                let ch = self.character_anywhere(id);
                if let Some(ch) = ch {
                    conditions.extend(ch.conditions.iter().filter(|x| !c.conditions.contains(x) && !(calm && *x == "frightened")).cloned());
                }
                let mut o = odds(&conditions, ch.map(|c| c.exhaustion).unwrap_or(0), self.sheet(id).as_ref(), false, call);
                // another paladin's Aura of Protection on a save
                if call.roll.starts_with("save:") {
                    let aura = self.aura_on(id);
                    if aura.protection > 0 {
                        o.why.push(format!("+{} Aura of Protection ({})", aura.protection, aura.from.join(", ")));
                    }
                }
                o
            }
            CombatantKind::Creature { template } => {
                let mr = self.library.creatures.get(template).is_some_and(|cr| cr.traits.iter().any(|t| t.name.eq_ignore_ascii_case("Magic Resistance") || t.works_like.eq_ignore_ascii_case("Magic Resistance")));
                // what spells on it give (Haste on Dexterity saves), as a sheet would
                let edges = self.creature_edges(c);
                let s = (!edges.is_empty()).then(|| Sheet { edges, ..Default::default() });
                let mut o = odds(&conditions, 0, s.as_ref(), mr, call);
                // the Keen senses: advantage on Perception that relies on that sense
                if call.roll == "skill:perception" {
                    for sense in ["hearing", "sight", "smell"] {
                        if self.creature_trait(combatant, &format!("Keen {sense}")).is_some() {
                            o.why.push(format!("advantage if it relies on {sense} (Keen {sense})"));
                        }
                    }
                }
                o
            }
            CombatantKind::Custom => odds(&conditions, 0, None, false, call),
        };
        // someone's Help on a check, and a sidekick that is always ready
        if let Some((who, _)) = self.help_on_check(combatant, call.roll) {
            o = o.with(RollMode::Advantage);
            o.why.push(format!("advantage: help from {who}"));
        }
        if let Some(p) = Some(()).filter(|_| call.roll == "initiative").and_then(|_| self.power_at(combatant, "ready")) {
            o = o.with(RollMode::Advantage);
            o.why.push(format!("advantage: {}", p.name));
        }
        // looking about in the dark or the fog
        if call.roll == "skill:perception" {
            o.maybe.extend(self.haze_words(combatant));
        }
        // Countercharm: a bard's performance, against being frightened or charmed
        if call.roll.starts_with("save:") && self.countercharmed(combatant, call.text) {
            o = o.with(RollMode::Advantage);
            o.why.push("advantage: Countercharm".into());
        }
        // squeezing through a tight space: disadvantage on Dexterity saves
        if call.roll == "save:dex" && c.move_mode == "squeeze" {
            o = o.with(RollMode::Disadvantage);
            o.why.push("disadvantage: squeezing".into());
        }
        // Land's Stride: plants made or moved by magic to hold them back
        if call.roll.starts_with("save:") && call.magic {
            let text = call.text.to_lowercase();
            let plants = ["plant", "weeds", "vines", "thorns", "brambles"].iter().any(|k| text.contains(k));
            if plants && self.pc_of(combatant).is_some_and(|pc| self.pc_has(&pc, "Land's Stride")) {
                o = o.with(RollMode::Advantage);
                o.why.push("advantage: Land's Stride (magical plants)".into());
            }
        }
        // homebrew conditions
        self.homebrew_odds(combatant, call, &mut o);
        o
    }

    /// A character's odds on a roll, from their token's conditions when
    /// they have one.
    pub fn character_odds(&self, character: &str, call: &Call) -> Odds {
        if let Some(cid) = self.pc_combatant(character) {
            return self.combatant_odds(&cid, call);
        }
        let Some(ch) = self.character_anywhere(character) else { return Odds::default() };
        odds(&ch.conditions, ch.exhaustion, self.sheet(character).as_ref(), false, call)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sheet::Edge;

    fn sheet(edges: &[(&str, bool, &str)]) -> Sheet {
        Sheet { edges: edges.iter().map(|(t, a, w)| Edge { target: t.to_string(), advantage: *a, when: w.to_string(), source: "Feature X".into() }).collect(), ..Default::default() }
    }

    #[test]
    fn a_feature_holds_only_against_what_it_names() {
        let s = sheet(&[("save.con", true, "vs. poison"), ("save.all", true, "vs. being charmed"), ("save.int", true, "vs. magic")]);
        let poison = Call { roll: "save:con", known: true, damage_type: "poison", ..Default::default() };
        let o = odds(&[], 0, Some(&s), false, &poison);
        assert_eq!((o.mode, o.why.clone()), (RollMode::Advantage, vec!["advantage: Feature X (vs. poison)".to_string()]));
        // "vs. being charmed" is on save.all, but this isn't a charm
        assert!(o.maybe.is_empty());
        let fire = Call { roll: "save:con", known: true, damage_type: "fire", text: "a burst of flame", ..Default::default() };
        assert_eq!(odds(&[], 0, Some(&s), false, &fire).mode, RollMode::Normal);
        let charm = Call { roll: "save:wis", known: true, magic: true, text: "The target is charmed by you.", ..Default::default() };
        assert_eq!(odds(&[], 0, Some(&s), false, &charm).mode, RollMode::Advantage);
        // on its own the player judges it
        let own = Call { roll: "save:int", ..Default::default() };
        let o = odds(&[], 0, Some(&s), false, &own);
        assert_eq!((o.mode, o.maybe.len()), (RollMode::Normal, 2));
    }

    #[test]
    fn conditions_fail_saves_and_weigh_on_checks() {
        let dex = Call { roll: "save:dex", known: true, ..Default::default() };
        let o = odds(&["paralyzed".into()], 0, None, false, &dex);
        assert_eq!(o.auto_fail.as_deref(), Some("paralyzed"));
        assert!(odds(&["paralyzed".into()], 0, None, false, &Call { roll: "save:wis", ..Default::default() }).auto_fail.is_none());
        assert_eq!(odds(&["restrained".into()], 0, None, false, &dex).mode, RollMode::Disadvantage);
        let stealth = Call { roll: "skill:stealth", ..Default::default() };
        assert_eq!(odds(&["poisoned".into()], 0, None, false, &stealth).mode, RollMode::Disadvantage);
        assert_eq!(odds(&[], 1, None, false, &stealth).mode, RollMode::Disadvantage);
        assert_eq!(odds(&[], 2, None, false, &dex).mode, RollMode::Normal);
        assert_eq!(odds(&[], 3, None, false, &dex).mode, RollMode::Disadvantage);
        // advantage and disadvantage cancel
        let s = sheet(&[("skill.stealth", true, "")]);
        assert_eq!(odds(&["poisoned".into()], 0, Some(&s), false, &stealth).mode, RollMode::Normal);
        assert_eq!(odds(&[], 0, Some(&s), false, &stealth).with(RollMode::Disadvantage).mode, RollMode::Normal);
    }

    #[test]
    fn war_caster_counts_only_to_keep_concentrating() {
        let s = sheet(&[("save.con", true, "to maintain concentration when you take damage")]);
        let focus = Call { roll: "save:con", known: true, text: "concentration", ..Default::default() };
        assert_eq!(odds(&[], 0, Some(&s), false, &focus).mode, RollMode::Advantage);
        let poison = Call { roll: "save:con", known: true, damage_type: "poison", ..Default::default() };
        assert_eq!(odds(&[], 0, Some(&s), false, &poison).mode, RollMode::Normal);
    }

    #[test]
    fn danger_sense_needs_eyes() {
        let s = sheet(&[("save.dex", true, "vs. effects you can see")]);
        let dex = Call { roll: "save:dex", known: true, ..Default::default() };
        assert_eq!(odds(&[], 0, Some(&s), false, &dex).mode, RollMode::Advantage);
        // rolled on its own, the player judges whether they see it
        assert_eq!(odds(&[], 0, Some(&s), false, &Call { roll: "save:dex", ..Default::default() }).maybe.len(), 1);
        assert_eq!(odds(&["blinded".into()], 0, Some(&s), false, &dex).mode, RollMode::Normal);
    }

    #[test]
    fn magic_resistance_is_against_magic() {
        let spell = Call { roll: "save:wis", known: true, magic: true, ..Default::default() };
        assert_eq!(odds(&[], 0, None, true, &spell).mode, RollMode::Advantage);
        assert_eq!(odds(&[], 0, None, true, &Call { magic: false, ..spell.clone() }).mode, RollMode::Normal);
    }
}
