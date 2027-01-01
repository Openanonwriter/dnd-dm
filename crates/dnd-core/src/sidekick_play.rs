//! A sidekick in play. It is one of a character's companions
//! ([`crate::companions`]), so it joins the map and fights with them and its
//! player (or the DM) runs it like a familiar. Here is what it has besides:
//! hit points, slots and uses kept between fights, death saves, rests with
//! Hit Dice, and the features of its class ([`crate::sidekicks::DOES`]).

use crate::asks::{AskEffect, RollAsk};
use crate::companions::Companion;
use crate::expr::{self, fmt_bonus, Env};
use crate::model::{Combatant, DeathSaves, Spell, DEAD};
use crate::play::{ActionResult, RollMode};
use crate::sidekicks::{Power, Sidekick, HP_ROLL, KEPT};
use crate::spellfx::Aim;
use crate::World;
use serde::{Deserialize, Serialize};

/// Its bonus action is spent this turn (kept with what it did once a turn).
const BONUS: &str = "bonus action";
/// It dashed as an action and as a bonus action.
pub(crate) const DASHED_TWICE: &str = "dashed twice";
const STRIKE: &str = "strike ";
/// The conditions it keeps from one fight to the next.
const LASTING: [&str; 3] = ["unconscious", "stable", DEAD];

/// Someone's Help, waiting on the creature it is about: the next attack of
/// an ally on it, or its own next ability check.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Helped {
    pub by: String,
    /// Dice that come with it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub dice: String,
    /// The dice go on the damage instead of the roll.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub on_damage: bool,
    /// For an ability check, not an attack.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub check: bool,
}

/// A button for something it can do.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SidekickMove {
    pub action: String,
    pub label: String,
    #[serde(default)]
    pub text: String,
    /// It needs someone picked.
    #[serde(default)]
    pub target: bool,
    /// Why it can't be used now.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub not_now: String,
}

/// What a sidekick's card has besides a companion's.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SidekickView {
    pub class: String,
    pub level: u32,
    #[serde(default)]
    pub moves: Vec<SidekickMove>,
    /// Its checks and saves: what to roll, its name and bonus.
    #[serde(default)]
    pub checks: Vec<(String, String, i32)>,
    #[serde(default)]
    pub spells: Vec<Spell>,
    /// Level, slots left, slots in all.
    #[serde(default)]
    pub slots: Vec<(u32, u32, u32)>,
    /// At 0 hit points; `None` when the DM keeps death saves to themself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deaths: Option<DeathSaves>,
    /// Attacks it can make with the Attack action.
    #[serde(default)]
    pub attacks: u32,
}

fn number_of(kept: u64) -> Option<u64> {
    kept.checked_sub(KEPT).filter(|n| *n > 0)
}

impl World {
    /// Which sidekick a combatant is.
    pub fn sidekick_id(&self, cid: &str) -> Option<u64> {
        number_of(self.campaign.encounter.find(cid)?.summoned.as_ref()?.kept)
    }

    pub fn sidekick_at(&self, cid: &str) -> Option<&Sidekick> {
        self.sidekick(self.sidekick_id(cid)?)
    }

    fn powers_of(&self, id: u64) -> Vec<Power> {
        let Some(sk) = self.sidekick(id) else { return Vec::new() };
        self.library.sidekicks.class(&sk.class).map(|c| c.powers(sk)).unwrap_or_default()
    }

    /// The feature of a combatant's sidekick class that does this.
    pub(crate) fn power_at(&self, cid: &str, does: &str) -> Option<Power> {
        // (asked with every roll: most combatants aren't sidekicks)
        self.powers_of(self.sidekick_id(cid)?).into_iter().rev().find(|p| p.does == does)
    }

    // ------------------------------------------------- along with the party

    /// Keeps the sidekicks with their friends: each is among one character's
    /// companions, and how it is in the scene is written down. Runs with
    /// every change.
    pub(crate) fn settle_sidekicks(&mut self) {
        if self.campaign.sidekicks.is_empty() {
            return;
        }
        let party = self.party_level();
        for sk in self.campaign.sidekicks.clone() {
            let kept = KEPT + sk.id;
            let mut now = sk.clone();
            // how it is
            if let Some(c) = self.sidekick_there(sk.id).and_then(|cid| self.campaign.encounter.find(&cid)) {
                now.hp = c.hp;
                now.uses = c.uses.clone();
                now.conditions = c.conditions.iter().filter(|x| LASTING.contains(&x.as_str())).cloned().collect();
            }
            if now.hp > 0 {
                now.deaths = DeathSaves::default();
                now.conditions.clear();
            }
            // handed from one character to another, in the middle of a scene too
            for ch in self.campaign.characters.iter_mut().filter(|c| c.id != sk.friend) {
                ch.companions.retain(|c| c.id != kept);
            }
            let friend = self.pc_combatant(&sk.friend);
            if let Some(cid) = self.sidekick_there(sk.id) {
                let mut gone = false;
                if let Some(s) = self.campaign.encounter.find_mut(&cid).and_then(|c| c.summoned.as_mut()) {
                    s.dm_runs = sk.dm_runs;
                    match &friend {
                        Some(f) => (s.pc, s.by) = (sk.friend.clone(), f.clone()),
                        None => gone = s.pc != sk.friend,
                    }
                }
                if gone {
                    self.leave_fight(&cid);
                }
            }
            let there = self.sidekick_there(sk.id).is_some();
            let max = self.library.creatures.get(&sk.creature()).map_or(sk.hp, |c| c.hp);
            if let Some(ch) = self.campaign.character_mut(&sk.friend) {
                match ch.companions.iter_mut().find(|c| c.id == kept) {
                    Some(c) => {
                        now.away = c.away;
                        if !there {
                            (c.hp, c.hp_max) = (now.hp, max);
                            c.name = sk.name.clone();
                        }
                    }
                    None => ch.companions.push(Companion { id: kept, creature: sk.creature(), name: sk.name.clone(), hp: now.hp, hp_max: max, from: "Sidekick".into(), key: "sidekick".into(), away: sk.away, out: there, ..Default::default() }),
                }
            }
            // told once when the party has outgrown it
            if let Some(p) = party.filter(|p| *p > now.told.max(now.level)) {
                now.told = p;
                self.campaign.log(format!("{} can gain a level: the party's average is {p} (DM Tools, Sidekicks)", sk.name));
            }
            if now != sk {
                if let Some(s) = self.campaign.sidekicks.iter_mut().find(|s| s.id == sk.id) {
                    *s = now;
                }
            }
            self.ask_sidekick_hp(sk.id);
        }
    }

    /// The Hit Dice of its new levels are its player's to roll.
    fn ask_sidekick_hp(&mut self, id: u64) {
        let Some(sk) = self.sidekick(id) else { return };
        let roll = format!("damage:{}d{}", sk.owed(), sk.hit_dice().1);
        let wanted = sk.owed() > 0 && !sk.dm_runs && self.campaign.character(&sk.friend).is_some();
        let (who, name, from) = (sk.friend.clone(), sk.name.clone(), sk.rolls.len() as u32 + 2);
        let to = sk.level;
        let mine = |a: &RollAsk| a.effect.as_ref().is_some_and(|e| e.kind == HP_ROLL && e.ends == id);
        let asks = &mut self.campaign.asks;
        asks.retain(|a| !mine(a) || (wanted && a.character == who && a.roll == roll));
        if !wanted || asks.iter().any(mine) {
            return;
        }
        let n = asks.iter().map(|x| x.id).max().unwrap_or(0) + 1;
        let levels = if from == to { format!("level {to}") } else { format!("levels {from} to {to}") };
        let effect = AskEffect { source: format!("{name}: more hit points"), kind: HP_ROLL.into(), ends: id, ..Default::default() };
        asks.push(RollAsk { id: n, character: who, roll, label: format!("{name}: Hit Dice for {levels}"), reason: format!("{name} gained a level. Its Constitution is added to each die."), effect: Some(effect), ..Default::default() });
    }

    /// What it left the last scene with.
    pub(crate) fn sidekick_comes(&mut self, kept: u64, cid: &str) {
        let Some(sk) = number_of(kept).and_then(|n| self.sidekick(n)).cloned() else { return };
        if let Some(c) = self.campaign.encounter.find_mut(cid) {
            c.hp = sk.hp;
            c.uses = sk.uses;
            c.conditions.extend(sk.conditions);
            if let Some(s) = c.summoned.as_mut() {
                s.dm_runs = sk.dm_runs;
            }
        }
    }

    /// A rest of its friend's is its own too.
    pub(crate) fn sidekicks_rest(&mut self, character: &str, long: bool) {
        for id in self.campaign.sidekicks.iter().filter(|s| s.friend == character).map(|s| s.id).collect::<Vec<_>>() {
            if let Some(cid) = self.sidekick_there(id) {
                let up = self.campaign.encounter.find(&cid).is_some_and(|c| c.hp > 0);
                if up || !long {
                    self.creature_rest(&cid, long);
                }
                if let Some(c) = self.campaign.encounter.find_mut(&cid).filter(|_| up && long) {
                    c.hp = c.hp_max;
                    c.temp_hp = 0;
                }
            }
            let max = self.sidekick(id).and_then(|s| self.library.creatures.get(&s.creature())).map_or(0, |c| c.hp);
            let Some(s) = self.campaign.sidekicks.iter_mut().find(|s| s.id == id) else { continue };
            if long && s.hp > 0 {
                s.hp = s.hp.max(max);
                s.uses.clear();
                s.dice_used = s.dice_used.saturating_sub((s.hit_dice().0 / 2).max(1));
            } else if !long {
                s.uses.retain(|k, _| matches!(crate::creature_actions::limit_of(k), crate::creature_actions::Limit::PerDay(_)) || k.starts_with(crate::creature_slots::PREFIX));
            }
        }
    }

    // ----------------------------------------------------------- dying

    /// Down but not gone: it falls unconscious, as a character would.
    pub(crate) fn sidekick_falls(&mut self, cid: &str) {
        if self.sidekick_id(cid).is_some() {
            self.add_condition(cid, "unconscious");
            self.add_condition(cid, "prone");
        }
    }

    /// Hit points back: awake, though still prone.
    pub(crate) fn sidekick_wakes(&mut self, cid: &str) {
        let Some(id) = self.sidekick_id(cid) else { return };
        if let Some(c) = self.campaign.encounter.find_mut(cid) {
            c.conditions.retain(|x| x != "unconscious" && x != "stable");
        }
        if let Some(s) = self.campaign.sidekicks.iter_mut().find(|s| s.id == id) {
            s.deaths = DeathSaves::default();
        }
    }

    /// Dead: marked so, or three saves failed.
    pub fn sidekick_dead(&self, id: u64) -> bool {
        let marked = self.sidekick_there(id).and_then(|c| self.campaign.encounter.find(&c)).is_some_and(|c| c.is_dead());
        self.sidekick(id).is_some_and(|s| s.hp <= 0 && (marked || s.deaths.failures >= 3 || s.conditions.iter().any(|x| x == DEAD)))
    }

    /// Its turn comes while it is dying, not when it is dead.
    pub(crate) fn sidekick_dying(&self, cid: &str) -> bool {
        self.sidekick_id(cid).is_some_and(|id| !self.sidekick_dead(id))
    }

    /// A dead sidekick lives again (a spell brought it back).
    pub fn revive_sidekick(&mut self, id: u64, hp: i32) {
        if let Some(s) = self.campaign.sidekicks.iter_mut().find(|s| s.id == id) {
            s.hp = hp.max(1);
            s.deaths = DeathSaves::default();
            s.conditions.clear();
        }
        if let Some(c) = self.sidekick_there(id).and_then(|c| self.campaign.encounter.find_mut(&c)) {
            c.hp = hp.max(1);
            c.conditions.retain(|x| !LASTING.contains(&x.as_str()));
        }
        self.touch();
    }

    /// The marks of its death saves, set by hand.
    pub fn set_sidekick_deaths(&mut self, id: u64, deaths: DeathSaves) {
        if let Some(s) = self.campaign.sidekicks.iter_mut().find(|s| s.id == id && s.hp <= 0) {
            s.deaths = deaths;
        }
        self.touch();
    }

    fn sidekick_death_save(&mut self, id: u64) -> Result<ActionResult, String> {
        let sk = self.sidekick(id).cloned().ok_or("that sidekick is gone")?;
        let there = self.sidekick_there(id);
        let hide = self.campaign.settings.hide_death_saves;
        let marked = |x: &str| match there.as_ref().and_then(|c| self.campaign.encounter.find(c)) {
            Some(c) => c.conditions.iter().any(|y| y == x),
            None => sk.conditions.iter().any(|y| y == x),
        };
        if sk.hp > 0 {
            return Err(format!("{} isn't dying", sk.name));
        }
        let over = if self.sidekick_dead(id) { "dead" } else if marked("stable") { "stable" } else { "" };
        if !over.is_empty() && !hide {
            return Err(format!("{} is already {over}", sk.name));
        }
        self.rng.about(format!("{}: death save", sk.name));
        let d = self.rng.roll_die(20);
        let mut deaths = sk.deaths.clone();
        let mut text = format!("death save: {d}");
        let mut now = "";
        if !over.is_empty() {
            text.push_str(&format!(" · no effect, already {over}"));
        } else if d == 20 {
            self.revive_sidekick(id, 1);
            text.push_str(" · back on its feet with 1 hit point!");
        } else if d >= 10 {
            deaths.successes += 1;
            if deaths.successes >= 3 {
                deaths = DeathSaves::default();
                now = "stable";
                text.push_str(" · success, and now stable");
            } else {
                text.push_str(&format!(" · success ({} of 3)", deaths.successes));
            }
        } else {
            deaths.failures = (deaths.failures + if d == 1 { 2 } else { 1 }).min(3);
            if deaths.failures >= 3 {
                // with hidden saves the DM tells the table when it is time
                now = if hide { "" } else { DEAD };
                text.push_str(" · failure. It dies.");
            } else {
                text.push_str(&format!(" · failure ({} of 3)", deaths.failures));
            }
        }
        if let (true, Some(s)) = (over.is_empty() && d != 20, self.campaign.sidekicks.iter_mut().find(|s| s.id == id)) {
            s.deaths = deaths;
            if !now.is_empty() {
                s.conditions.push(now.into());
            }
        }
        if let (false, Some(c)) = (now.is_empty(), there.and_then(|c| self.campaign.encounter.find_mut(&c))) {
            c.conditions.push(now.into());
        }
        let told = if hide && d != 20 {
            self.campaign.say_both(&sk.name, "rolls a death save".into(), text, "roll");
            "Death save rolled. Only your DM knows how it went.".to_string()
        } else {
            self.campaign.say(&sk.name, text.clone(), "roll");
            text
        };
        self.touch();
        Ok(ActionResult { text: told, ..Default::default() })
    }

    // --------------------------------------------------- what it can do

    fn sidekick_uses_left(&self, id: u64, p: &Power) -> u32 {
        let used = match self.sidekick_there(id).and_then(|c| self.campaign.encounter.find(&c)) {
            Some(c) => c.uses.get(&p.key()).copied(),
            None => self.sidekick(id).and_then(|s| s.uses.get(&p.key()).copied()),
        };
        p.uses.max(1).saturating_sub(used.unwrap_or(0))
    }

    fn sidekick_spends(&mut self, id: u64, p: &Power) {
        match self.sidekick_there(id) {
            Some(c) => self.spend(&c, &p.key(), 1),
            None => {
                if let Some(s) = self.campaign.sidekicks.iter_mut().find(|s| s.id == id) {
                    *s.uses.entry(p.key()).or_default() += 1;
                }
            }
        }
    }

    /// The buttons a sidekick has besides its attacks and spells.
    pub fn sidekick_moves(&self, id: u64) -> Vec<SidekickMove> {
        let Some(sk) = self.sidekick(id) else { return Vec::new() };
        let there = self.sidekick_there(id);
        let me = there.as_ref().and_then(|c| self.campaign.encounter.find(c));
        let e = &self.campaign.encounter;
        let turn = e.active && me.is_some_and(|m| e.current().is_some_and(|c| c.id == m.id));
        let mut out = Vec::new();
        let stable = me.map_or(&sk.conditions, |m| &m.conditions).iter().any(|x| x == "stable");
        if sk.hp <= 0 {
            if self.campaign.settings.hide_death_saves || (!stable && !self.sidekick_dead(id)) {
                out.push(SidekickMove { action: "death_save".into(), label: "Death save".into(), text: "A d20: 10 or higher is a success.".into(), ..Default::default() });
            }
            return out;
        }
        let powers = self.powers_of(id);
        let find = |does: &str| powers.iter().rev().find(|p| p.does == does);
        let wait = if e.active && !turn { "on its turn".to_string() } else { there.as_ref().and_then(|c| self.can_act(c).err()).unwrap_or_default() };
        let bonus = if wait.is_empty() && me.is_some_and(|m| m.struck.iter().any(|s| s == BONUS)) { "its bonus action is used".to_string() } else { wait.clone() };
        if me.is_some() && e.active {
            let inspire = find("inspire").map(|p| p.dice.clone());
            let mut help = |action: &str, label: &str, text: String, not_now: &str| {
                let one = |action: String, label: String| SidekickMove { action, label, text: text.clone(), target: true, not_now: not_now.into() };
                match &inspire {
                    Some(d) => {
                        out.push(one(action.into(), format!("{label}: {d} on the roll")));
                        out.push(one(format!("{action}+damage"), format!("{label}: {d} on the damage")));
                    }
                    None => out.push(one(action.into(), label.into())),
                }
            };
            help("help", "Help", "Pick an enemy: the next attack on it by an ally has advantage. Or pick an ally: advantage on their next ability check.".into(), &wait);
            if let Some(p) = find("quick_help") {
                help("quick_help", "Help (bonus action)", p.text.clone(), &bonus);
            }
            if let Some(p) = find("quick_moves") {
                for (a, l) in [("quick_dash", "Dash"), ("quick_disengage", "Disengage"), ("quick_hide", "Hide")] {
                    out.push(SidekickMove { action: a.into(), label: format!("{l} (bonus action)"), text: p.text.clone(), target: false, not_now: bonus.clone() });
                }
            }
        }
        let max = me.map_or_else(|| self.library.creatures.get(&sk.creature()).map_or(sk.hp, |c| c.hp), |m| m.hp_max);
        if let Some(p) = find("second_wind") {
            let left = self.sidekick_uses_left(id, p);
            let not_now = if left == 0 { "used: back after a rest".into() } else if sk.hp >= max { "it isn't hurt".into() } else { bonus };
            out.push(SidekickMove { action: "second_wind".into(), label: format!("{} (bonus action)", p.name), text: p.text.clone(), target: false, not_now });
        }
        let (dice, die) = sk.hit_dice();
        let left = dice.saturating_sub(sk.dice_used);
        if !e.active && sk.hp < max {
            let not_now = if left == 0 { "no Hit Dice left until a long rest".into() } else { String::new() };
            out.push(SidekickMove { action: "hit_die".into(), label: format!("Spend a Hit Die (d{die}, {left} left)"), text: "During a short rest: the die and its Constitution modifier in hit points.".into(), target: false, not_now });
        }
        if let Some(p) = find("guard") {
            let label = format!("{}: {}", p.name, if sk.guards { "on" } else { "off" });
            out.push(SidekickMove { action: "guard".into(), label, text: format!("{}\nWhile on, it does this by itself with its reaction.", p.text), ..Default::default() });
        }
        out
    }

    /// Use one of [`Self::sidekick_moves`], or roll a check (`check:str`,
    /// `skill:stealth`, `save:con`).
    pub fn sidekick_do(&mut self, id: u64, action: &str, target: Option<&str>, mode: RollMode) -> Result<ActionResult, String> {
        if action.contains(':') {
            return self.sidekick_check(id, action, mode);
        }
        let m = self.sidekick_moves(id).into_iter().find(|m| m.action == action).ok_or("it can't do that now")?;
        if !m.not_now.is_empty() {
            return Err(m.not_now);
        }
        if m.target && target.is_none() {
            return Err("pick a target first".into());
        }
        let sk = self.sidekick(id).cloned().ok_or("that sidekick is gone")?;
        let cid = self.sidekick_there(id);
        let there = || cid.clone().ok_or("it isn't there");
        let done = |text: String| Ok(ActionResult { text, ..Default::default() });
        match action {
            "death_save" => self.sidekick_death_save(id),
            "guard" => {
                self.sidekick_guards(id, !sk.guards)?;
                done(format!("{} {}", sk.name, if sk.guards { "stops defending the others" } else { "defends the others with its reaction" }))
            }
            "hit_die" => {
                let (_, die) = sk.hit_dice();
                self.rng.about(format!("{}: Hit Die", sk.name));
                let d = self.rng.roll_die(die) as i32;
                let con = self.library.creatures.get(&sk.creature()).map_or(0, |c| c.abilities.modifier("con"));
                if let Some(s) = self.campaign.sidekicks.iter_mut().find(|s| s.id == id) {
                    s.dice_used += 1;
                }
                let got = self.heal_sidekick(id, (d + con).max(0));
                let text = format!("spends a Hit Die: {d} {}, regains {got} hit points", fmt_bonus(con as i64));
                self.campaign.say(&sk.name, text.clone(), "rest");
                self.touch();
                done(text)
            }
            "second_wind" => {
                let p = self.powers_of(id).into_iter().rev().find(|p| p.does == "second_wind").ok_or("it can't do that")?;
                self.rng.about(format!("{}: {}", sk.name, p.name));
                let n = expr::roll(&p.dice, &Env::new(), &mut self.rng).map_err(|e| e.to_string())?.int() as i32 + sk.level as i32;
                self.sidekick_spends(id, &p);
                self.bonus_spent(id);
                let got = self.heal_sidekick(id, n);
                let text = format!("uses {}: {} + {} = {n}, regains {got} hit points", p.name, p.dice, sk.level);
                self.campaign.say(&sk.name, text.clone(), "feature");
                self.touch();
                done(text)
            }
            "quick_dash" => {
                let cid = there()?;
                if let Some(c) = self.campaign.encounter.find_mut(&cid) {
                    if c.dashed {
                        c.struck.push(DASHED_TWICE.into());
                    }
                    c.dashed = true;
                }
                self.bonus_spent(id);
                self.campaign.say(&sk.name, "dashes (bonus action)", "turn");
                self.touch();
                done(format!("{} dashes", sk.name))
            }
            "quick_disengage" => {
                let t = self.take_disengage(&there()?)?;
                self.bonus_spent(id);
                done(t)
            }
            "quick_hide" => {
                let r = self.hide(&there()?)?;
                self.bonus_spent(id);
                Ok(r)
            }
            _ => self.sidekick_helps(id, &there()?, action, target.unwrap_or_default()),
        }
    }

    fn bonus_spent(&mut self, id: u64) {
        if let Some(c) = self.sidekick_there(id).filter(|_| self.campaign.encounter.active).and_then(|c| self.campaign.encounter.find_mut(&c)) {
            c.struck.push(BONUS.into());
        }
    }

    fn heal_sidekick(&mut self, id: u64, amount: i32) -> i32 {
        if let Some(cid) = self.sidekick_there(id) {
            return self.heal(&cid, amount);
        }
        let max = self.sidekick(id).and_then(|s| self.library.creatures.get(&s.creature())).map_or(0, |c| c.hp);
        let Some(s) = self.campaign.sidekicks.iter_mut().find(|s| s.id == id) else { return 0 };
        let before = s.hp;
        s.hp = (s.hp + amount.max(0)).min(max.max(s.hp));
        s.hp - before
    }

    /// The Help action, or the same as a bonus action.
    fn sidekick_helps(&mut self, id: u64, me: &str, action: &str, target: &str) -> Result<ActionResult, String> {
        let (what, on_damage) = action.strip_suffix("+damage").map_or((action, false), |a| (a, true));
        let quick = what == "quick_help";
        let e = &self.campaign.encounter;
        let (Some(m), Some(t)) = (e.find(me).cloned(), e.find(target).cloned()) else { return Err("pick a target first".into()) };
        if m.id == t.id {
            return Err("pick someone else".into());
        }
        let powers = self.powers_of(id);
        let strike = powers.iter().rev().find(|p| p.does == "strike").filter(|_| quick).cloned();
        let check = t.with_party();
        if !check {
            let feet = strike.as_ref().map_or(5, |p| p.range.max(5));
            if !self.within(me, target, feet as i32) {
                return Err(format!("{} is more than {feet} feet away", t.name));
            }
        }
        let dice = powers.iter().rev().find(|p| p.does == "inspire").map(|p| p.dice.clone()).unwrap_or_default();
        if let Some(c) = self.campaign.encounter.find_mut(target) {
            c.helps.retain(|h| h.by != me);
            c.helps.push(Helped { by: me.into(), dice: dice.clone(), on_damage: on_damage && !check, check });
        }
        if let (Some(_), false) = (&strike, check) {
            if let Some(c) = self.campaign.encounter.find_mut(me) {
                c.struck.retain(|s| !s.starts_with(STRIKE));
                c.struck.push(format!("{STRIKE}{target}"));
            }
        }
        if quick {
            self.bonus_spent(id);
        }
        let more = if dice.is_empty() { String::new() } else { format!(" and {dice}") };
        let bonus = if quick { " (bonus action)" } else { "" };
        let text = if check { format!("helps {}: advantage{more} on their next ability check{bonus}", t.name) } else { format!("helps against {}: the next attack of an ally on it has advantage{more}{}{bonus}", t.name, if on_damage { " more damage" } else { "" }) };
        self.campaign.say(&m.name, text.clone(), "turn");
        self.touch();
        Ok(ActionResult { text, ..Default::default() })
    }

    /// The Help waiting for an attack of this one on that target.
    pub(crate) fn help_against(&self, attacker: &Combatant, target: &Combatant) -> Option<(String, Helped)> {
        let e = &self.campaign.encounter;
        target.helps.iter().filter(|h| !h.check && h.by != attacker.id).find_map(|h| {
            let by = e.find(&h.by)?;
            (crate::optional_rules::side(by) == crate::optional_rules::side(attacker)).then(|| (by.name.clone(), h.clone()))
        })
    }

    pub(crate) fn help_used(&mut self, on: &str, h: &Helped) {
        if let Some(c) = self.campaign.encounter.find_mut(on) {
            c.helps.retain(|x| x != h);
        }
    }

    /// The Help waiting for an ability check of this one.
    pub(crate) fn help_on_check(&self, cid: &str, roll: &str) -> Option<(String, Helped)> {
        if !roll.starts_with("check:") && !roll.starts_with("skill:") {
            return None;
        }
        let h = self.campaign.encounter.find(cid)?.helps.iter().find(|h| h.check)?;
        Some((self.who_is(&h.by), h.clone()))
    }

    /// The Help it gave lasts until its next turn starts.
    pub(crate) fn helps_end(&mut self, by: &str) {
        for c in self.campaign.encounter.combatants.iter_mut().filter(|c| !c.helps.is_empty()) {
            c.helps.retain(|h| h.by != by);
        }
    }

    /// More on its next hit after helping against that target.
    pub(crate) fn sidekick_strikes(&self, me: &Combatant, target: &str) -> Option<Power> {
        let e = &self.campaign.encounter;
        if !e.active || e.current().is_none_or(|c| c.id != me.id) || !me.struck.contains(&format!("{STRIKE}{target}")) {
            return None;
        }
        self.power_at(&me.id, "strike")
    }

    pub(crate) fn sidekick_struck(&mut self, me: &str) {
        if let Some(c) = self.campaign.encounter.find_mut(me) {
            c.struck.retain(|s| !s.starts_with(STRIKE));
        }
    }

    /// A sidekick beside the attacker that gets in its way: who.
    pub(crate) fn guard_against(&self, attacker: &Combatant, target: &Combatant) -> Option<(String, String)> {
        if self.campaign.sidekicks.is_empty() || !self.campaign.encounter.active || attacker.with_party() || !target.with_party() {
            return None;
        }
        self.campaign.encounter.combatants.iter().filter(|c| c.id != target.id && !c.reaction_used && c.hp > 0).find_map(|c| {
            let sk = self.sidekick_at(&c.id).filter(|s| s.guards)?;
            let p = self.power_at(&c.id, "guard")?;
            let feet = if p.range > 0 { p.range as i32 } else { 5 };
            let near = crate::grid::combatant_distance_ft(c, attacker, &self.library.rules, self.campaign.settings.distance_rule).is_none_or(|d| d <= feet);
            (near && self.can_act(&c.id).is_ok() && self.cant_see_at(c, attacker).is_none()).then(|| (c.id.clone(), sk.name.clone()))
        })
    }

    // ------------------------------------------------------- its rolls

    /// The bonus of a check, skill or save of its own.
    pub fn sidekick_bonus(&self, id: u64, roll: &str) -> Option<(String, i32)> {
        let sk = self.sidekick(id)?;
        let cr = self.library.creatures.get(&sk.creature())?;
        let (what, key) = roll.split_once(':')?;
        Some(match what {
            "save" => (format!("{} save", crate::sheet::ability_name(key)), self.sidekick_there(id).map_or_else(|| cr.save_bonus(key), |c| self.save_bonus(&c, key))),
            "check" => (format!("{} check", crate::sheet::ability_name(key)), cr.abilities.modifier(key)),
            "skill" => {
                let s = self.library.rules.skills.iter().find(|s| s.key == key)?;
                (format!("{} check", s.name), self.creature_skill(cr, key))
            }
            _ => return None,
        })
    }

    /// A creature's bonus with a skill, trained or not.
    pub(crate) fn creature_skill(&self, cr: &crate::model::Creature, skill: &str) -> i32 {
        cr.skills.get(skill).copied().unwrap_or_else(|| {
            let ability = self.library.rules.skills.iter().find(|s| s.key == skill).map(|s| s.ability.as_str()).unwrap_or(match skill {
                "acrobatics" | "stealth" | "sleight_of_hand" => "dex",
                "athletics" => "str",
                _ => "wis",
            });
            cr.abilities.modifier(ability)
        })
    }

    /// A low d20 on a skill it is trained in counts as a 10: how much more.
    pub(crate) fn sidekick_reliable(&self, id: u64, roll: &str, d20: u32) -> Option<(String, i64)> {
        let key = roll.strip_prefix("skill:").filter(|_| d20 < 10)?;
        let sk = self.sidekick(id)?;
        let trained = self.library.creatures.get(&sk.creature()).is_some_and(|c| c.skills.contains_key(key));
        let p = self.powers_of(id).into_iter().find(|p| p.does == "reliable").filter(|_| trained)?;
        Some((p.name, i64::from(10 - d20)))
    }

    fn sidekick_check(&mut self, id: u64, roll: &str, mode: RollMode) -> Result<ActionResult, String> {
        let (label, bonus) = self.sidekick_bonus(id, roll).ok_or("it has no such roll")?;
        let name = self.sidekick(id).map(|s| s.name.clone()).unwrap_or_default();
        let there = self.sidekick_there(id);
        let odds = there.as_ref().map(|c| self.combatant_odds(c, &crate::odds::Call { roll, ..Default::default() })).unwrap_or_default();
        if let Some(why) = &odds.auto_fail {
            return Err(format!("it fails outright ({why})"));
        }
        let why = if odds.why.is_empty() { String::new() } else { format!(" ({})", odds.why.join(", ")) };
        let mode = odds.with(mode).mode;
        let help = there.as_ref().and_then(|c| self.help_on_check(c, roll));
        let mut formula = format!("1d20 {} {}", if bonus < 0 { '-' } else { '+' }, bonus.abs());
        if let Some((_, h)) = help.as_ref().filter(|h| !h.1.dice.is_empty()) {
            formula = format!("{formula} + {}", h.dice);
        }
        let (mut r, d20) = self.table_roll_d20(&name, &formula, &label, mode)?;
        r.text.push_str(&why);
        if let Some((from, more)) = d20.and_then(|d| self.sidekick_reliable(id, roll, d)) {
            r.total += more;
            r.text.push_str(&format!(" · {from}: the die counts as 10, {}", r.total));
        }
        if let Some(e) = self.campaign.table.last_mut() {
            e.text = r.text.clone();
        }
        if let (Some(c), Some((_, h))) = (there, help) {
            self.help_used(&c, &h);
        }
        self.touch();
        Ok(r)
    }

    /// The feature that rolls a failed save again, when it has a use left.
    pub(crate) fn sidekick_reroll(&self, cid: &str) -> Option<Power> {
        let id = self.sidekick_id(cid)?;
        self.power_at(cid, "reroll_save").filter(|p| self.sidekick_uses_left(id, p) > 0)
    }

    pub(crate) fn sidekick_reroll_spent(&mut self, cid: &str) {
        if let (Some(id), Some(p)) = (self.sidekick_id(cid), self.power_at(cid, "reroll_save")) {
            self.sidekick_spends(id, &p);
            let who = self.who_is(cid);
            self.campaign.say(&who, format!("uses {} to roll the save again", p.name), "roll");
        }
    }

    // ------------------------------------------------------ its spells

    /// Its casting ability's modifier on this spell's damage, and on what it
    /// heals.
    pub(crate) fn sidekick_spell_more(&self, cid: &str, spell: &Spell, slot: u32) -> (i32, i32) {
        let Some(sk) = self.sidekick_at(cid).filter(|_| spell.act.is_none()) else { return (0, 0) };
        let Some(class) = self.library.sidekicks.class(&sk.class) else { return (0, 0) };
        let m = || {
            let role = sk.picks.get("role").and_then(|p| p.first()).and_then(|r| class.casting.as_ref()?.roles.iter().find(|x| x.id == *r));
            role.and_then(|r| Some(self.library.creatures.get(&sk.creature())?.abilities.modifier(&r.ability))).unwrap_or(0).max(0)
        };
        if spell.level == 0 {
            return if class.powers(sk).iter().any(|p| p.does == "cantrip_damage") { (m(), 0) } else { (0, 0) };
        }
        let school = class.choices(sk, &self.library).into_iter().find(|c| c.key.ends_with(":school")).and_then(|c| c.picked.first().cloned());
        if slot > 0 && school.is_some_and(|s| spell.school.trim().eq_ignore_ascii_case(&s)) { (m(), m()) } else { (0, 0) }
    }

    /// Its player casts one of its spells.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn sidekick_casts(&mut self, cid: &str, spell: &str, slot: u32, targets: &[String], aim: Option<&Aim>, mode: RollMode) -> Result<ActionResult, String> {
        let cr = self.creature_of(cid).ok_or("it is gone")?.clone();
        if !cr.spells.iter().any(|s| s == spell) {
            return Err("it doesn't know that spell".into());
        }
        let m = crate::spellfx::creature_magic(&cr, &self.library);
        self.creature_cast(cid, spell, slot, targets, aim, mode, m.dc, m.attack)
    }

    /// What its card shows besides a companion's.
    pub fn sidekick_card(&self, id: u64) -> Option<SidekickView> {
        let sk = self.sidekick(id)?;
        let cr = self.library.creatures.get(&sk.creature())?;
        let class = self.library.sidekicks.class(&sk.class);
        let mut checks: Vec<(String, String, i32)> = Vec::new();
        for s in &self.library.rules.skills {
            checks.push((format!("skill:{}", s.key), s.name.clone(), self.creature_skill(cr, &s.key)));
        }
        for what in ["check", "save"] {
            for k in crate::model::ABILITY_KEYS {
                let roll = format!("{what}:{k}");
                if let Some((label, b)) = self.sidekick_bonus(id, &roll) {
                    checks.push((roll, label, b));
                }
            }
        }
        let slots = match self.sidekick_there(id) {
            Some(c) => self.creature_slots(&c),
            None => crate::creature_slots::slots_of(cr).into_iter().zip(1..).filter(|(n, _)| *n > 0).map(|(n, l)| (l, n.saturating_sub(sk.uses.get(&format!("{}{l}", crate::creature_slots::PREFIX)).copied().unwrap_or(0)), n)).collect(),
        };
        let mut spells: Vec<Spell> = cr.spells.iter().filter_map(|s| self.library.spells.get(s)).filter(|s| !s.hidden).cloned().collect();
        spells.sort_by(|a, b| (a.level, &a.name).cmp(&(b.level, &b.name)));
        let extra: i32 = self.powers_of(id).iter().filter(|p| p.does == "extra_attack").map(|p| p.amount).sum();
        Some(SidekickView {
            class: class.map(|c| c.name.clone()).unwrap_or_default(),
            level: sk.level,
            moves: self.sidekick_moves(id),
            checks,
            spells,
            slots,
            deaths: (sk.hp <= 0 && !self.campaign.settings.hide_death_saves).then(|| sk.deaths.clone()),
            attacks: 1 + extra.max(0) as u32,
        })
    }
}
