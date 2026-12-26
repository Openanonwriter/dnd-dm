//! Homebrew conditions, from packs' `conditions.toml` files: a condition
//! with rules of its own. It can carry built-in conditions (`includes`,
//! put on and taken off with it), give advantage or disadvantage, fail
//! saves, change speed, give modifiers, hurt at the start of a turn and be
//! shaken off with a save at the end of one. The SRD's conditions stay
//! built in; these sit beside them.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::model::{Modifier, SpellOn};
use crate::odds::{Call, Odds};
use crate::play::RollMode;
use crate::World;

pub const FILE: &str = "conditions.toml";

/// A save that ends the condition at the end of each of its turns.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct EndSave {
    pub ability: String,
    pub dc: i32,
}

/// Its saves: one word for all of them, or one for each ability
/// (`{ dex = "fail", wis = "disadvantage" }`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Saves {
    All(String),
    Each(BTreeMap<String, String>),
}

impl Default for Saves {
    fn default() -> Self {
        Saves::All(String::new())
    }
}

impl Saves {
    /// What it does to a save of `ability`: "advantage", "disadvantage",
    /// "fail" or "".
    pub fn of(&self, ability: &str) -> &str {
        match self {
            Saves::All(s) => s,
            Saves::Each(m) => m.get(ability).or_else(|| m.get("all")).map(String::as_str).unwrap_or(""),
        }
    }

    pub fn is_empty(&self) -> bool {
        match self {
            Saves::All(s) => s.is_empty(),
            Saves::Each(m) => m.is_empty(),
        }
    }
}

/// A homebrew condition.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Condition {
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// Built-in conditions it carries ("incapacitated").
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub includes: Vec<String>,
    /// Its own attack rolls: "advantage" or "disadvantage".
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub attacks: String,
    /// Attack rolls against it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub attacked: String,
    /// Its ability checks.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub checks: String,
    #[serde(default, skip_serializing_if = "Saves::is_empty")]
    pub saves: Saves,
    /// "zero" or "half".
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub speed: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub modifiers: Vec<Modifier>,
    /// Damage at the start of each of its turns: "1d4 necrotic".
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub turn_start_damage: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn_end_save: Option<EndSave>,
    /// The optional book it comes from ("" for none), set as it loads (and
    /// sent to the phones with it; never written to a file).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub book: String,
    /// The file it came from.
    #[serde(skip)]
    pub source: PathBuf,
}

impl Condition {
    /// The key it is kept and found by: its name, in lower case.
    pub fn key(&self) -> String {
        self.name.trim().to_lowercase()
    }

    /// The dice and type of its damage ("1d4 necrotic": "1d4", "necrotic").
    pub fn damage(&self) -> (String, String) {
        let t = self.turn_start_damage.trim();
        match t.rsplit_once(' ') {
            Some((dice, ty)) if crate::class_options::DAMAGE_TYPES.contains(&ty.to_lowercase().as_str()) => (dice.trim().to_string(), ty.to_lowercase()),
            _ => (t.to_string(), String::new()),
        }
    }

    /// What it does, in a line (for the editor and the hint).
    pub fn rules_line(&self) -> String {
        let mut out = Vec::new();
        if !self.includes.is_empty() {
            out.push(format!("also {}", self.includes.join(", ")));
        }
        let mut say = |what: &str, w: &str| {
            if !w.is_empty() {
                out.push(format!("{w} on {what}"));
            }
        };
        say("its attacks", &self.attacks);
        say("attacks against it", &self.attacked);
        say("its checks", &self.checks);
        match &self.saves {
            Saves::All(s) if !s.is_empty() => out.push(format!("{s} on its saves")),
            Saves::Each(m) => out.extend(m.iter().map(|(k, v)| format!("{v} on {} saves", crate::sheet::ability_name(k)))),
            _ => {}
        }
        match self.speed.as_str() {
            "zero" => out.push("speed 0".into()),
            "half" => out.push("half speed".into()),
            _ => {}
        }
        for m in &self.modifiers {
            out.push(format!("{} {}", m.target, m.value));
        }
        if !self.turn_start_damage.is_empty() {
            out.push(format!("{} at the start of its turns", self.turn_start_damage));
        }
        if let Some(s) = &self.turn_end_save {
            out.push(format!("DC {} {} save at the end of its turns ends it", s.dc, crate::sheet::ability_name(&s.ability)));
        }
        out.join(" · ")
    }
}

#[derive(Debug, Default, Deserialize, Serialize)]
struct ConditionsFile {
    #[serde(default)]
    conditions: Vec<Condition>,
}

/// Read a `conditions.toml`.
pub fn parse(text: &str) -> anyhow::Result<Vec<Condition>> {
    let f: ConditionsFile = toml::from_str(text)?;
    Ok(f.conditions.into_iter().filter(|c| !c.name.trim().is_empty()).collect())
}

/// Write a `conditions.toml`.
pub fn to_toml(list: &[Condition]) -> anyhow::Result<String> {
    let conditions = list.iter().map(|c| Condition { book: String::new(), ..c.clone() }).collect();
    Ok(toml::to_string_pretty(&ConditionsFile { conditions })?)
}

/// The roll mode a word gives.
fn mode_of(w: &str) -> Option<RollMode> {
    match w {
        "advantage" => Some(RollMode::Advantage),
        "disadvantage" => Some(RollMode::Disadvantage),
        _ => None,
    }
}

impl World {
    /// The homebrew conditions a list of conditions holds.
    pub fn homebrew_conditions(&self, conditions: &[String]) -> Vec<Condition> {
        conditions.iter().filter_map(|c| self.library.condition_rules.get(&c.trim().to_lowercase())).cloned().collect()
    }

    /// A combatant's homebrew conditions.
    pub fn homebrew_on(&self, combatant: &str) -> Vec<Condition> {
        let Some(c) = self.campaign.encounter.find(combatant) else { return Vec::new() };
        let mut all = c.conditions.clone();
        if let Some(ch) = self.pc_of(combatant).and_then(|p| self.campaign.character(&p)) {
            all.extend(ch.conditions.iter().filter(|x| !c.conditions.contains(x)).cloned());
        }
        self.homebrew_conditions(&all)
    }

    /// What homebrew conditions do to a roll's odds (saves and checks).
    pub(crate) fn homebrew_odds(&self, combatant: &str, call: &Call, o: &mut Odds) {
        let (kind, ability) = call.roll.split_once(':').unwrap_or((call.roll, ""));
        for c in self.homebrew_on(combatant) {
            let w = match kind {
                "save" => c.saves.of(ability).to_string(),
                "check" | "skill" => c.checks.clone(),
                _ => String::new(),
            };
            if w == "fail" && o.auto_fail.is_none() {
                o.auto_fail = Some(c.name.to_lowercase());
            } else if let Some(m) = mode_of(&w) {
                o.mode = crate::odds::combine(&[o.mode, m]);
                o.why.push(format!("{w}: {}", c.name.to_lowercase()));
            }
        }
    }

    /// What homebrew conditions do to an attack roll: the attacker's
    /// (`attacks`) and the target's (`attacked`), as notes for the reasons.
    pub(crate) fn homebrew_attack(&self, attacker: &str, target: &str) -> (Vec<String>, Vec<String>) {
        let (mut adv, mut dis) = (Vec::new(), Vec::new());
        for c in self.homebrew_on(attacker) {
            match c.attacks.as_str() {
                "advantage" => adv.push(c.name.to_lowercase()),
                "disadvantage" => dis.push(c.name.to_lowercase()),
                _ => {}
            }
        }
        for c in self.homebrew_on(target) {
            match c.attacked.as_str() {
                "advantage" => adv.push(format!("target {}", c.name.to_lowercase())),
                "disadvantage" => dis.push(format!("target {}", c.name.to_lowercase())),
                _ => {}
            }
        }
        (adv, dis)
    }

    /// Speed under homebrew conditions: 0 for one that stops it, half for
    /// one that halves it.
    pub(crate) fn homebrew_speed(&self, combatant: &str, speed: u32) -> u32 {
        let on = self.homebrew_on(combatant);
        if on.iter().any(|c| c.speed == "zero") {
            0
        } else if on.iter().any(|c| c.speed == "half") {
            speed / 2
        } else {
            speed
        }
    }

    /// Keep each combatant's homebrew conditions in force: the built-in
    /// ones they include put on (and taken off once nothing includes them
    /// any more), and their modifiers held on it as an effect.
    pub(crate) fn settle_conditions(&mut self) {
        if self.library.condition_rules.is_empty() && !self.campaign.encounter.combatants.iter().any(|c| !c.implied.is_empty()) {
            return;
        }
        for c in self.campaign.encounter.combatants.clone() {
            let on = self.homebrew_on(&c.id);
            // the built-in conditions they carry
            let want: Vec<String> = on.iter().flat_map(|h| h.includes.iter().map(|x| x.trim().to_lowercase())).collect();
            for gone in c.implied.iter().filter(|x| !want.contains(x)) {
                self.set_condition(&c.id, gone, false);
            }
            let mut implied: Vec<String> = c.implied.iter().filter(|x| want.contains(x)).cloned().collect();
            for k in &want {
                if !c.conditions.contains(k) && !implied.contains(k) {
                    self.set_condition(&c.id, k, true);
                    implied.push(k.clone());
                }
            }
            if let Some(cm) = self.campaign.encounter.find_mut(&c.id) {
                cm.implied = implied;
            }
            // their modifiers, as an effect on it while they hold
            let have: Vec<(String, u64)> = self.effects_on(&c.id).iter().filter(|e| e.spell.starts_with("condition:")).map(|e| (e.spell.clone(), e.id)).collect();
            for (spell, id) in &have {
                if !on.iter().any(|h| !h.modifiers.is_empty() && format!("condition:{}", h.key()) == *spell) {
                    self.end_effect_quietly(*id);
                }
            }
            for h in on.iter().filter(|h| !h.modifiers.is_empty()) {
                let spell = format!("condition:{}", h.key());
                if !have.iter().any(|(s, _)| *s == spell) {
                    self.put_effect(&c.id, SpellOn { spell, name: h.name.clone(), modifiers: h.modifiers.clone(), ..Default::default() });
                }
            }
        }
    }

    /// Put a condition on or take it off, on the token and the character.
    fn set_condition(&mut self, combatant: &str, condition: &str, on: bool) {
        if on {
            self.add_condition(combatant, condition);
            return;
        }
        let pc = self.pc_of(combatant);
        if let Some(c) = self.campaign.encounter.find_mut(combatant) {
            c.conditions.retain(|x| x != condition);
        }
        if let Some(ch) = pc.and_then(|p| self.campaign.character_mut(&p)) {
            ch.conditions.retain(|x| x != condition);
        }
    }

    /// The start of a combatant's turn: the damage its homebrew conditions
    /// do. A character's player rolls it; a creature's is rolled here.
    pub(crate) fn condition_turn_start(&mut self, combatant: &str) {
        let name = self.who_is(combatant);
        for h in self.homebrew_on(combatant) {
            let (dice, ty) = h.damage();
            if dice.is_empty() {
                continue;
            }
            let effect = crate::asks::AskEffect { combatant: combatant.to_string(), source: h.name.clone(), kind: "area".into(), damage_type: ty.clone(), apply: true, dice: dice.clone(), ..Default::default() };
            let head = format!("{name} is {}", h.name.to_lowercase());
            if let Some(pc) = self.pc_of(combatant) {
                let asks = &mut self.campaign.asks;
                let id = asks.iter().map(|x| x.id).max().unwrap_or(0) + 1;
                asks.push(crate::asks::RollAsk { id, character: pc, roll: format!("damage:{dice}"), label: format!("{} damage", h.name), reason: format!("{head}: roll its damage to you"), effect: Some(effect), ..Default::default() });
                self.campaign.log(format!("{head}: waiting for their roll of {dice}"));
                continue;
            }
            self.rng.about(format!("{}: damage to {name}", h.name));
            let n = crate::expr::roll(&dice, &crate::expr::Env::new(), &mut self.rng).map(|r| r.int().max(0) as i32).unwrap_or(0);
            let (lost, note) = self.deal_damage(combatant, n, &ty);
            self.campaign.say(&name, format!("{head}: {lost} {ty}{note}"), "feature");
        }
    }

    /// The end of a combatant's turn: a save against each homebrew condition
    /// that has one; made, it ends. A character's is their player's to roll.
    pub(crate) fn condition_turn_end(&mut self, combatant: &str) {
        for h in self.homebrew_on(combatant) {
            let Some(s) = h.turn_end_save.clone() else { continue };
            let effect = crate::asks::AskEffect { combatant: combatant.to_string(), source: h.name.clone(), kind: "shake_off".into(), condition: h.key(), ..Default::default() };
            let (made, line) = self.save_against(combatant, &s.ability, s.dc, effect);
            if made == Some(true) {
                self.set_condition(combatant, &h.key(), false);
            }
            let name = self.who_is(combatant);
            let line = if made == Some(true) { format!("{line}: no longer {}", h.name.to_lowercase()) } else { line };
            self.campaign.say(&name, line, "feature");
        }
    }

    /// A character's save against a homebrew condition is in: made, it ends.
    pub(crate) fn shake_off_answered(&mut self, e: &crate::asks::AskEffect, made: bool, total: i64) -> String {
        let name = self.who_is(&e.combatant);
        if made {
            self.set_condition(&e.combatant, &e.condition, false);
            format!("{name} saves ({total}) and is no longer {}", e.source.to_lowercase())
        } else {
            format!("{name} fails the save ({total}) and is still {}", e.source.to_lowercase())
        }
    }

}
