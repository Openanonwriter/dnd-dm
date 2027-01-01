//! Rolls the DM asks players for: a check, save or skill of their character,
//! made in their own app.

use crate::play::{ActionResult, RollMode};
use crate::{ability_mod, World};
use serde::{Deserialize, Serialize};

/// One character asked for one roll.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct RollAsk {
    pub id: u64,
    pub character: String,
    /// What to roll: `check:str`, `save:dex` or `skill:perception`.
    pub roll: String,
    /// How it reads: "Dexterity save".
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dc: Option<i32>,
    /// The player sees the DC, and whether they made it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub show_dc: bool,
    #[serde(default)]
    pub mode: RollMode,
    /// Why, in the DM's words: "the floor gives way".
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub reason: String,
    /// What they rolled, once they have.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total: Option<i64>,
    /// The roll is the player's, for a whisper of theirs (its id).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub whisper: Option<u64>,
    /// What the table does with it once rolled: a spell's or trap's
    /// damage, massive damage, a place in the initiative order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effect: Option<AskEffect>,
    /// Why it has advantage or disadvantage ("advantage: Fey Ancestry (vs. being charmed)").
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub why: Vec<String>,
    /// Features that may hold, for the player to judge.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub maybe: Vec<String>,
    /// It failed, and these features of theirs may change that
    /// (Indomitable, Stroke of Luck): it waits on the player's choice.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub chance: Vec<String>,
    /// Rolled again with Indomitable: the new roll stands.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub rerolled: bool,
}

/// What a roll the table asked for does once its player rolls it.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct AskEffect {
    /// The combatant it lands on.
    pub combatant: String,
    /// What asked for it: "Fireball", "Collapsing Roof".
    pub source: String,
    /// `save` (damage, a condition), `massive` (the massive damage table),
    /// `initiative`, `concentration` or `repeat` (a save against what holds them).
    pub kind: String,
    /// Hit points lost on a failed save, and on a made one.
    #[serde(default)]
    pub fail_damage: i32,
    #[serde(default)]
    pub save_damage: i32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub damage_type: String,
    /// A condition a failed save brings.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub condition: String,
    /// The table takes the hit points off; otherwise the DM does.
    #[serde(default)]
    pub apply: bool,
    /// It's a spell's damage: never nonmagical.
    #[serde(default)]
    pub magical: bool,
    /// A spell that takes hold on a failed save (Hold Person).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spell_on: Option<crate::model::SpellOn>,
    /// Cover from where a spell bursts: added to a Dexterity save.
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub cover: i32,
    /// `repeat`: the spell on them (its id) that a made save ends.
    #[serde(default, skip_serializing_if = "is_zero_u64")]
    pub ends: u64,
    /// `area`: the caster's damage roll for a spell area (`dice`); then the
    /// target's save of this ability against `dc`, half on a made one when
    /// `half`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub dice: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub save: String,
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub dc: i32,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub half: bool,
    /// Failing by 5 or more brings the hold's worse state at once (a
    /// medusa's gaze: petrified, not just restrained).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub by5: bool,
    /// By how much the save was missed, once it is rolled.
    #[serde(default, skip)]
    pub missed_by: i32,
    /// `contest`: who started it (the grappler, or the one escaping) and
    /// what they tried: `grapple`, `prone`, `push`, or `hold` (the grappler
    /// answering an escape).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub by: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub choice: String,
    /// A creature's action (`by` is the creature): damage of more types,
    /// lost on a failed save and on a made one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub also: Vec<(i32, i32, String)>,
    /// The type of a made save's damage, when it is another.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub made_type: String,
    /// A failed save: hit points to 0.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub drops: bool,
    /// Pushed this many feet from `by`.
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub push: u32,
    /// And this many on a made save.
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub push_made: u32,
    /// Immune to this once it saves.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub then_immune: String,
    /// A failed save lowers the hit point maximum by this much (a life drain).
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub max_hp_loss: i32,
    /// A failed save: swallowed whole by `by` (a purple worm's bite).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub swallowed: bool,
    /// What else a failed save means, in words ("13 years older").
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub fail_note: String,
}

fn is_zero_u32(n: &u32) -> bool {
    *n == 0
}

fn is_zero_u64(n: &u64) -> bool {
    *n == 0
}

fn is_zero_i32(n: &i32) -> bool {
    *n == 0
}

impl RollAsk {
    /// Whether it was made; `None` while it waits, or without a DC.
    pub fn passed(&self) -> Option<bool> {
        Some(self.total? >= i64::from(self.dc?))
    }
}

/// A [`RollAsk`] as its player gets it.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct AskView {
    pub id: u64,
    pub label: String,
    pub bonus: i32,
    #[serde(default)]
    pub mode: RollMode,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub reason: String,
    /// Only when the DM shows it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dc: Option<i32>,
    /// For a whisper of theirs: "Later" takes it back.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub whisper: bool,
    /// Why it has advantage or disadvantage.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub why: Vec<String>,
    /// Features that may hold, for the player to judge.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub maybe: Vec<String>,
    /// The table is waiting on it: a spell, a trap, initiative.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub source: String,
    /// Dice that go with the roll (Bless: `1d4`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub dice: String,
    /// It failed with this total, and these features may change that.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failed_with: Option<i64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub chance: Vec<String>,
    /// Not a d20 at all: the damage dice to roll (a spell area's, `2d10`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub damage: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct AskReq {
    pub device_id: String,
    pub id: u64,
    /// The player's own dice, as for any roll.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dice: Option<Vec<u32>>,
    /// The player's own choice of advantage or disadvantage, over the table's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<RollMode>,
    /// Add their Bardic Inspiration die to it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub inspire: bool,
    /// After a failed roll: the feature to use on it ("Indomitable",
    /// "Stroke of Luck"), or "" to let the failure stand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chance: Option<String>,
}

/// What the DM asks for, before it is known of whom.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Asking {
    pub roll: String,
    pub dc: Option<i32>,
    pub show_dc: bool,
    pub mode: RollMode,
    pub reason: String,
}

impl World {
    /// The name and bonus a character has for a roll (`save:dex`).
    pub fn roll_line(&self, character: &str, roll: &str) -> Option<(String, i32)> {
        let s = self.sheet(character)?;
        if roll == "initiative" {
            return Some(("Initiative".into(), s.initiative));
        }
        // a spell's damage, the caster's to roll (`damage:2d10`)
        if let Some(dice) = roll.strip_prefix("damage:") {
            return Some((format!("Damage ({dice})"), 0));
        }
        let (what, key) = roll.split_once(':')?;
        match what {
            "check" => s.abilities.iter().find(|(k, _)| *k == key).map(|(k, v)| (format!("{} check", crate::sheet::ability_name(k)), s.checks.get(k).copied().unwrap_or(ability_mod(v)))),
            // another paladin's Aura of Protection reaches them
            "save" => s.saves.iter().find(|x| x.key == key).map(|x| (format!("{} save", x.name), x.bonus + self.aura_on(character).protection)),
            "skill" => s.skills.iter().find(|x| x.key == key).map(|x| (format!("{} check", x.name), x.bonus)),
            _ => None,
        }
    }

    /// The label, bonus and dice of a roll asked of a player: their
    /// character's, or a creature's they called.
    fn ask_line(&self, character: &str, e: Option<&AskEffect>, roll: &str) -> Option<(String, i32, String)> {
        match self.asked_creature(character, e) {
            Some(b) => self.creature_line(&b, roll),
            None => self.roll_line(character, roll).map(|(l, b)| (l, b, self.roll_dice(character, roll))),
        }
    }

    /// Dice that go with a character's roll: a spell's on their saves.
    pub fn roll_dice(&self, character: &str, roll: &str) -> String {
        let Some(key) = roll.strip_prefix("save:") else {
            return self.pc_combatant(character).and_then(|c| self.help_on_check(&c, roll)).map(|(_, h)| h.dice).unwrap_or_default();
        };
        self.sheet(character).and_then(|s| s.saves.into_iter().find(|x| x.key == key)).map(|x| x.dice).unwrap_or_default()
    }

    /// Ask these characters' players for a roll. Returns how many were asked.
    /// Asking again for the same roll takes the place of one still waiting.
    pub fn ask_for_roll(&mut self, characters: &[String], a: &Asking) -> usize {
        let mut asked = 0;
        for id in characters {
            let Some((label, _)) = self.roll_line(id, &a.roll) else { continue };
            let asks = &mut self.campaign.asks;
            let n = asks.iter().map(|x| x.id).max().unwrap_or(0) + 1;
            asks.retain(|x| !(x.total.is_none() && x.character == *id && x.roll == a.roll && x.whisper.is_none()));
            // conditions, exhaustion and features weigh on it too
            let o = self.character_odds(id, &crate::odds::Call { roll: &a.roll, ..Default::default() });
            let (mode, why, maybe) = (o.clone().with(a.mode).mode, o.why, o.maybe);
            let asks = &mut self.campaign.asks;
            asks.push(RollAsk { id: n, character: id.clone(), roll: a.roll.clone(), label, dc: a.dc, show_dc: a.show_dc && a.dc.is_some(), mode, reason: a.reason.trim().to_string(), total: None, whisper: None, effect: None, why, maybe, ..Default::default() });
            asked += 1;
        }
        if asked > 0 {
            self.touch();
        }
        asked
    }

    /// The rolls a character's player still has to make.
    pub fn asks_for(&self, character: &str) -> Vec<AskView> {
        let waiting = self.campaign.asks.iter().filter(|a| a.character == character && (a.total.is_none() || !a.chance.is_empty()));
        waiting.filter_map(|a| self.ask_line(character, a.effect.as_ref(), &a.roll).map(|(_, bonus, dice)| AskView { id: a.id, label: a.label.clone(), bonus: bonus + a.effect.as_ref().map_or(0, |e| e.cover), mode: a.mode, reason: a.reason.clone(), dc: a.dc.filter(|_| a.show_dc), whisper: a.whisper.is_some(), why: a.why.iter().cloned().chain(a.effect.as_ref().filter(|e| e.cover > 0).map(|e| format!("cover +{}", e.cover))).collect(), maybe: a.maybe.clone(), source: a.effect.as_ref().map(|e| e.source.clone()).unwrap_or_default(), dice, failed_with: a.total.filter(|_| !a.chance.is_empty()), chance: a.chance.clone(), damage: a.roll.strip_prefix("damage:").unwrap_or_default().to_string() })).collect()
    }

    /// The player rolls what was asked.
    pub fn answer_ask(&mut self, character: &str, id: u64) -> Result<ActionResult, String> {
        self.answer_ask_as(character, id, None)
    }

    /// [`Self::answer_ask`], with the player's own choice of advantage or
    /// disadvantage in place of the table's.
    pub fn answer_ask_as(&mut self, character: &str, id: u64, mode: Option<RollMode>) -> Result<ActionResult, String> {
        self.answer_ask_with(character, id, mode, false)
    }

    /// [`Self::answer_ask_as`], adding their Bardic Inspiration die when
    /// `inspire`.
    /// A roll a player taps on their sheet (`skill:stealth`, `save:con`,
    /// `check:str`, `initiative`): with everything a roll the DM asks for
    /// has (Jack of All Trades, an aura, a spell's dice, Reliable Talent).
    pub fn sheet_roll(&mut self, character: &str, key: &str, label: &str, mode: RollMode) -> Result<ActionResult, String> {
        let (_, bonus, dice) = self.ask_line(character, None, key).ok_or("your character has no such roll")?;
        let name = self.campaign.character(character).map(|c| c.name.clone()).unwrap_or_default();
        let sign = if bonus < 0 { '-' } else { '+' };
        let formula = if dice.is_empty() { format!("1d20 {sign} {}", bonus.abs()) } else { crate::spell_effects::join_dice(&[format!("1d20 {sign} {}", bonus.abs()), dice]) };
        let (mut r, d20) = self.table_roll_d20(&name, &formula, label, mode)?;
        if let (Some(d), Some(skill)) = (d20.filter(|d| *d < 10), key.strip_prefix("skill:")) {
            let trained = self.sheet(character).is_some_and(|s| s.skills.iter().any(|x| x.key == skill && x.proficient) && crate::passives::has(&s, "Reliable Talent"));
            if trained {
                r.total += i64::from(10 - d);
                r.text = format!("{} · Reliable Talent: the {d} counts as 10, {}", r.text, r.total);
                if let Some(e) = self.campaign.table.last_mut() {
                    e.text = r.text.clone();
                }
            }
        }
        self.might_floor(character, key, &mut r);
        Ok(r)
    }

    pub fn answer_ask_with(&mut self,
 character: &str, id: u64, mode: Option<RollMode>, inspire: bool) -> Result<ActionResult, String> {
        let mut a = self.campaign.asks.iter().find(|a| a.id == id && a.character == character && a.total.is_none()).cloned().ok_or("your DM no longer asks for this roll")?;
        if let Some(m) = mode {
            a.mode = m;
        }
        // damage dice, not a d20: rolled, then what waits on it lands
        if let Some(dice) = a.roll.strip_prefix("damage:") {
            let name = self.campaign.character(character).map(|c| c.name.clone()).unwrap_or_default();
            self.rng.about(a.label.clone());
            // each of a sidekick's Hit Dice counts by itself
            let apart = a.effect.as_ref().filter(|e| e.kind == crate::sidekicks::HP_ROLL).and_then(|_| dice.split_once('d')).and_then(|(n, d)| Some(vec![format!("1d{d}"); n.parse().ok()?].join(" + ")));
            let rolled = crate::expr::roll(apart.as_deref().unwrap_or(dice), &crate::expr::Env::new(), &mut self.rng).map_err(|e| e.to_string())?;
            let total = rolled.int().max(0);
            let shown: Vec<String> = rolled.rolls.iter().map(|d| d.to_string()).collect();
            let mut text = format!("{}: {dice} = {total}  [{}]", a.label, shown.join(", "));
            self.campaign.say(&name, text.clone(), "roll");
            if let Some(x) = self.campaign.asks.iter_mut().find(|x| x.id == id) {
                x.total = Some(total);
            }
            if let Some(e) = a.effect.clone() {
                let line = if e.kind == crate::sidekicks::HP_ROLL {
                    let dice: Vec<u32> = rolled.rolls.iter().flat_map(|d| d.kept.clone()).collect();
                    self.sidekick_rolled(e.ends, &dice)
                } else {
                    self.settle_ask(&a, &e, total)
                };
                if !line.is_empty() {
                    text = format!("{text} · {line}");
                }
            }
            self.campaign.asks.retain(|x| x.id != id);
            self.touch();
            return Ok(ActionResult { text, total, ..Default::default() });
        }
        // one of a creature they called: its own numbers, none of their features
        let beast = self.asked_creature(character, a.effect.as_ref());
        let (_, bonus, dice) = self.ask_line(character, a.effect.as_ref(), &a.roll).ok_or("your character has no such roll")?;
        let bonus = bonus + a.effect.as_ref().map_or(0, |e| e.cover);
        let name = match &beast {
            Some(b) => self.who_is(b),
            None => self.campaign.character(character).map(|c| c.name.clone()).unwrap_or_default(),
        };
        let inspire = inspire && beast.is_none();
        let sign = if bonus < 0 { '-' } else { '+' };
        let mut dice = dice;
        // Bardic Inspiration: their die, then it's gone
        let inspired = if inspire { self.campaign.character(character).and_then(|c| c.inspired.clone()) } else { None };
        if let Some(i) = &inspired {
            dice = if dice.is_empty() { format!("1{}", i.die) } else { crate::spell_effects::join_dice(&[dice, format!("1{}", i.die)]) };
        }
        let formula = if dice.is_empty() { format!("1d20 {sign} {}", bonus.abs()) } else { crate::spell_effects::join_dice(&[format!("1d20 {sign} {}", bonus.abs()), dice]) };
        let (mut r, d20) = self.table_roll_d20(&name, &formula, &a.label, a.mode)?;
        // Reliable Talent: a skill they are proficient in counts a d20 under 10 as 10
        if let (Some(d), Some(key)) = (d20.filter(|d| *d < 10 && beast.is_none()), a.roll.strip_prefix("skill:")) {
            let trained = self.sheet(character).is_some_and(|s| s.skills.iter().any(|x| x.key == key && x.proficient) && crate::passives::has(&s, "Reliable Talent"));
            if trained {
                r.total += i64::from(10 - d);
                r.text = format!("{} · Reliable Talent: the {d} counts as 10, {}", r.text, r.total);
                if let Some(e) = self.campaign.table.last_mut() {
                    e.text = r.text.clone();
                }
            }
        }
        if beast.is_none() {
            self.might_floor(character, &a.roll, &mut r);
        }
        // the same of a sidekick's
        let kept = beast.as_ref().and_then(|b| self.sidekick_id(b)).and_then(|n| self.sidekick_reliable(n, &a.roll, d20?));
        if let Some((from, more)) = kept {
            r.total += more;
            r.text = format!("{} · {from}: the die counts as 10, {}", r.text, r.total);
        }
        // Help is spent on the check it was for
        let who = beast.clone().or_else(|| self.pc_combatant(character));
        if let Some((cid, (_, h))) = who.and_then(|c| Some((c.clone(), self.help_on_check(&c, &a.roll)?))) {
            self.help_used(&cid, &h);
        }
        if let (Some(i), Some(c)) = (&inspired, self.campaign.character_mut(character)) {
            c.inspired = None;
            r.text = format!("{} (with {}'s Bardic Inspiration)", r.text, i.from);
        }
        if let Some(x) = self.campaign.asks.iter_mut().find(|x| x.id == id) {
            x.total = Some(r.total);
        }
        if let Some(whisper) = a.whisper {
            // the roll, like the words, is for the DM alone
            self.campaign.asks.retain(|x| x.id != id);
            let said = self.whispered(whisper, r.total);
            if let Some(e) = self.campaign.table.last_mut() {
                e.dm_text = format!("{}: {said}", e.text);
                e.text.clear();
            }
            r.text = format!("{}. Whispered.", r.text);
            self.touch();
            return Ok(r);
        }
        if let Some(dc) = a.dc {
            let full = format!("{} · DC {dc}: {}", r.text, if r.total >= i64::from(dc) { "passed" } else { "failed" });
            if let Some(e) = self.campaign.table.last_mut() {
                if a.show_dc {
                    e.text = full.clone();
                } else {
                    e.dm_text = full.clone();
                }
            }
            if a.show_dc {
                r.text = full;
            }
        }
        // failed: a feature of theirs may change it, if they choose
        let failed = a.dc.is_some_and(|dc| r.total < i64::from(dc)) && a.show_dc;
        let mut chance = match &beast {
            _ if !failed => Vec::new(),
            Some(b) => self.sidekick_reroll(b).filter(|_| a.roll.starts_with("save:") && !a.rerolled).map(|p| p.name).into_iter().collect(),
            None => self.second_chances(character, &a),
        };
        // Lucky: a 1 on the d20 may be rolled again, failed or not
        if d20 == Some(1) && !a.rerolled && beast.is_none() && self.lucky_on(character) {
            chance.insert(0, "Lucky".to_string());
        }
        if !chance.is_empty() {
            if let Some(x) = self.campaign.asks.iter_mut().find(|x| x.id == id) {
                x.chance = chance.clone();
            }
            r.text = format!("{} · {} may change it", r.text, chance.join(" or "));
            self.touch();
            return Ok(r);
        }
        // homebrew features set off by a save (`when = "on_save"`)
        if let (true, Some(dc)) = (a.roll.starts_with("save:"), a.dc) {
            let by = a.effect.as_ref().map(|e| e.by.clone()).unwrap_or_default();
            let line = match &beast {
                Some(b) => self.creature_save_fires(b, r.total >= i64::from(dc), &by),
                None => self.save_triggers(character, r.total >= i64::from(dc), &by),
            };
            if !line.is_empty() {
                r.text = format!("{} · {line}", r.text);
            }
        }
        if let Some(e) = a.effect.clone() {
            let line = self.settle_ask(&a, &e, r.total);
            if !line.is_empty() {
                r.text = format!("{} · {line}", r.text);
            }
        }
        Ok(r)
    }

    /// The features that may change this failed roll: Indomitable for a
    /// save (not one already rolled again), Stroke of Luck for a check.
    fn second_chances(&self, character: &str, a: &RollAsk) -> Vec<String> {
        if a.effect.as_ref().is_some_and(|e| e.kind == "initiative") {
            return Vec::new();
        }
        let mut out = Vec::new();
        if a.roll.starts_with("save:") && !a.rerolled && self.uses_left(character, "Indomitable") > 0 {
            out.push("Indomitable".to_string());
        }
        if (a.roll.starts_with("check:") || a.roll.starts_with("skill:")) && self.uses_left(character, "Stroke of Luck") > 0 {
            out.push("Stroke of Luck".to_string());
        }
        out
    }

    /// After a 1 on the d20: Lucky rolls it again (the new roll stands).
    /// After a failed roll: use Indomitable (roll the save again; the new
    /// roll stands), Stroke of Luck (the d20 counts as a 20), or let it
    /// stand (`""`). What was waiting on it then lands.
    pub fn second_chance(&mut self, character: &str, id: u64, feature: &str) -> Result<ActionResult, String> {
        let a = self.campaign.asks.iter().find(|a| a.id == id && a.character == character && !a.chance.is_empty()).cloned().ok_or("that roll is settled")?;
        let failed = a.total.unwrap_or(0);
        if !feature.is_empty() && !a.chance.iter().any(|c| c == feature) {
            return Err(format!("{feature} can't change this roll"));
        }
        let (_, bonus) = self.roll_line(character, &a.roll).unwrap_or_default();
        let name = self.campaign.character(character).map(|c| c.name.clone()).unwrap_or_default();
        let x = self.campaign.asks.iter_mut().find(|x| x.id == id).ok_or("that roll is settled")?;
        x.chance.clear();
        // a sidekick's save, rolled again
        if let Some(b) = self.asked_creature(character, a.effect.as_ref()).filter(|_| !feature.is_empty()) {
            let x = self.campaign.asks.iter_mut().find(|x| x.id == id).ok_or("that roll is settled")?;
            (x.total, x.rerolled) = (None, true);
            self.sidekick_reroll_spent(&b);
            return self.answer_ask_as(character, id, None);
        }
        let x = self.campaign.asks.iter_mut().find(|x| x.id == id).ok_or("that roll is settled")?;
        let total = match feature {
            "Lucky" => {
                x.total = None;
                x.rerolled = true;
                self.campaign.say(&name, "is Lucky: the 1 is rolled again", "roll");
                return self.answer_ask_as(character, id, None);
            }
            "Indomitable" => {
                x.total = None;
                x.rerolled = true;
                self.spend_use(character, "Indomitable", 1);
                self.campaign.say(&name, "uses Indomitable to roll the save again", "roll");
                return self.answer_ask_as(character, id, None);
            }
            "Stroke of Luck" => {
                let total = 20 + i64::from(bonus);
                x.total = Some(total);
                self.spend_use(character, "Stroke of Luck", 1);
                self.campaign.say(&name, format!("uses Stroke of Luck: the {} counts as a 20, {total}", a.label), "roll");
                total
            }
            _ => failed,
        };
        let mut r = ActionResult { text: format!("{}: {total}", a.label), total, ..Default::default() };
        if let Some(e) = a.effect.clone() {
            let line = self.settle_ask(&a, &e, total);
            if !line.is_empty() {
                r.text = format!("{} · {line}", r.text);
            }
        }
        self.touch();
        Ok(r)
    }

    /// Ask a character's player for a roll the table waits on: a save
    /// against a spell or trap, massive damage, their initiative. The
    /// advantage their features, conditions and exhaustion give comes with
    /// it; a save a condition fails outright isn't asked for (`None`).
    pub fn ask_for(&mut self, character: &str, roll: &str, dc: Option<i32>, call: &crate::odds::Call, effect: AskEffect) -> Option<u64> {
        let (label, ..) = self.ask_line(character, Some(&effect), roll)?;
        let o = self.combatant_odds(&effect.combatant, call);
        if o.auto_fail.is_some() {
            return None;
        }
        let asks = &mut self.campaign.asks;
        let n = asks.iter().map(|x| x.id).max().unwrap_or(0) + 1;
        let reason = match dc {
            _ if effect.kind == "concentration" => "You took damage while concentrating: make it to keep the spell going.".to_string(),
            Some(_) => format!("{} calls for a {label}", effect.source),
            None => effect.source.clone(),
        };
        asks.push(RollAsk { id: n, character: character.into(), roll: roll.into(), label, dc, show_dc: dc.is_some(), mode: o.mode, reason, total: None, whisper: None, effect: Some(effect), why: o.why, maybe: o.maybe, ..Default::default() });
        self.touch();
        Some(n)
    }

    /// The rolls the table waits on, with whose they are: for the DM.
    pub fn waiting_rolls(&self) -> Vec<(RollAsk, String)> {
        let c = &self.campaign;
        c.asks.iter().filter(|a| a.total.is_none() && a.effect.is_some()).map(|a| (a.clone(), c.character(&a.character).map(|x| x.name.clone()).unwrap_or_default())).collect()
    }

    /// What a rolled ask does: damage and a condition, the massive damage
    /// table, a place in the initiative order. A line for the log.
    fn settle_ask(&mut self, a: &RollAsk, e: &AskEffect, total: i64) -> String {
        let name = self.campaign.encounter.find(&e.combatant).map(|c| c.name.clone()).unwrap_or_default();
        let line = match e.kind.as_str() {
            "area" => self.area_lands(e, total as i32),
            "sneak" => self.sneak_answered(e, total),
            "contest" => {
                let made = a.dc.is_some_and(|dc| total >= i64::from(dc));
                self.contest_answered(e, made, total)
            }
            "initiative" => {
                self.called_initiative(&e.combatant, total as i32);
                format!("{name} rolls initiative: {total}")
            }
            "concentration" => {
                let made = a.dc.is_some_and(|dc| total >= i64::from(dc));
                if made {
                    format!("{name} keeps concentrating ({total})")
                } else {
                    self.lose_concentration_quietly(&e.combatant, &format!("failed the save with {total}"))
                }
            }
            "repeat" => {
                let made = a.dc.is_some_and(|dc| total >= i64::from(dc));
                if made {
                    self.end_effect(e.ends, &format!("{name} saved with {total}")).unwrap_or_default()
                } else {
                    let mut line = format!("{name} fails the save against {} ({total})", e.source.split(':').next().unwrap_or_default());
                    if let Some(hurt) = self.repeat_hurts(&e.combatant, e.ends) {
                        line.push_str(&format!(" · {hurt}"));
                    }
                    if let Some(more) = self.grows_worse(&e.combatant, e.ends) {
                        line.push_str(&format!(" · {more}"));
                    }
                    line
                }
            }
            "cord" => self.cord_answered(e, a.dc.is_some_and(|dc| total >= i64::from(dc))),
            "pain" => self.pain_answered(e, a.dc.is_some_and(|dc| total >= i64::from(dc))),
            "shake_off" => {
                let made = a.dc.is_some_and(|dc| total >= i64::from(dc));
                self.shake_off_answered(e, made, total)
            }
            "relentless" => {
                let made = a.dc.is_some_and(|dc| total >= i64::from(dc));
                if made {
                    self.relentless_made(&e.combatant)
                } else {
                    format!("Relentless Rage: {name} fails the save ({total}) and stays down")
                }
            }
            "massive" => {
                let made = a.dc.is_some_and(|dc| total >= i64::from(dc));
                self.massive_outcome(&e.combatant, made, &format!("{name} saves against {}: {total}", e.source.to_lowercase()))
            }
            _ => {
                let made = a.dc.is_some_and(|dc| total >= i64::from(dc));
                let e = &AskEffect { missed_by: a.dc.map_or(0, |dc| (i64::from(dc) - total) as i32), ..e.clone() };
                self.save_lands(&e.combatant, e, made, &format!("{}: {name} {} the save", e.source, if made { "makes" } else { "fails" }))
            }
        };
        self.campaign.log(line.clone());
        self.touch();
        line
    }

    /// A save's damage and condition on its combatant, made or failed;
    /// `line` says who did what, and this adds what it cost.
    pub fn save_lands(&mut self, combatant: &str, e: &AskEffect, made: bool, line: &str) -> String {
        let mut line = line.to_string();
        let amount = if made { e.save_damage } else { e.fail_damage };
        if !e.also.is_empty() && e.apply {
            // several kinds, as one hit
            let kinds: Vec<(i32, String)> = std::iter::once((amount, e.damage_type.clone())).chain(e.also.iter().map(|(f, m, k)| (if made { *m } else { *f }, k.clone()))).filter(|(n, _)| *n > 0).collect();
            if kinds.is_empty() {
                line.push_str(": no damage");
            } else {
                let (lost, notes, after) = self.deal_hit(combatant, &kinds, e.magical);
                let each: Vec<String> = kinds.iter().zip(notes).map(|((n, k), note)| format!("{n} {k}{note}")).collect();
                line.push_str(&format!(": {lost} in all ({}){after}", each.join(" and ")));
            }
        } else if e.fail_damage > 0 || amount > 0 {
            let damage_type = if made && !e.made_type.is_empty() { &e.made_type } else { &e.damage_type };
            if amount > 0 && e.apply {
                let (lost, note) = self.deal_damage_as(combatant, amount, damage_type, e.magical);
                line.push_str(&format!(": {lost} {damage_type}{note}"));
            } else if amount > 0 {
                line.push_str(&format!(": {amount} {} (the DM applies it)", e.damage_type));
            } else {
                line.push_str(": no damage");
            }
        }
        if let (false, true, Some(c)) = (made, e.drops, self.campaign.encounter.find(combatant).cloned()) {
            if c.hp > 0 {
                let (.., note) = self.deal_hit(combatant, &[(c.hp + c.temp_hp, String::new())], true);
                line.push_str(&format!(": to 0 hit points{note}"));
            }
        }
        let push = if made { e.push_made } else { e.push };
        if push > 0 {
            let feet = self.push_away(&e.by, combatant, push);
            if feet > 0 {
                line.push_str(&format!(", pushed {feet} ft"));
            }
        }
        if made {
            self.grow_immune(combatant, &e.then_immune);
        }
        if !made && !e.condition.is_empty() && self.add_condition(combatant, &e.condition) {
            line.push_str(&format!(", {}", e.condition));
        }
        if !made && e.max_hp_loss > 0 {
            let more = self.drain_max(combatant, e.max_hp_loss);
            line.push_str(&more);
        }
        if !made && e.swallowed {
            let more = self.swallow(&e.by, combatant);
            line.push_str(&more);
        }
        if !made && !e.fail_note.is_empty() {
            line.push_str(&format!(": {}", e.fail_note));
        }
        if let (false, Some(hold)) = (made, &e.spell_on) {
            line.push_str(&self.put_effect(combatant, hold.clone()));
            // failed by 5 or more: the worse of it, at once
            if e.by5 && e.missed_by >= 5 {
                let id = self.effects_on(combatant).iter().find(|x| x.spell == hold.spell).map(|x| x.id);
                if let Some(worse) = id.and_then(|id| self.grows_worse(combatant, id)) {
                    line.push_str(&format!(" · failed by 5 or more: {worse}"));
                }
            }
        }
        line
    }

    /// Take back a roll that was asked for, or clear its answer away.
    pub fn drop_ask(&mut self, id: u64) {
        // (damage that waited on it lands as if the save was made)
        if let Some(e) = self.campaign.asks.iter().find(|a| a.id == id && a.total.is_none()).and_then(|a| a.effect.clone()).filter(|e| e.kind == "cord") {
            let line = self.cord_answered(&e, true);
            self.campaign.log(line);
        }
        self.campaign.asks.retain(|a| a.id != id);
        self.campaign.post.whispers.retain(|w| w.ask != id || w.total.is_some());
        self.touch();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Character;

    #[test]
    fn a_hidden_dc_stays_with_the_dm() {
        let mut w = World::new(Vec::new());
        for (id, name) in [("bo", "Bo"), ("al", "Al")] {
            let mut c = Character::new(id, name);
            c.base_abilities.dex = 14;
            w.campaign.characters.push(c);
        }
        let both = ["bo".to_string(), "al".to_string()];
        let mut a = Asking { roll: "check:dex".into(), dc: Some(12), reason: " The floor gives way ".into(), ..Default::default() };
        assert_eq!(w.ask_for_roll(&both, &a), 2);
        // asked again, not twice
        w.ask_for_roll(&both[..1], &a);
        let v = w.asks_for("bo");
        assert_eq!((v.len(), v[0].label.as_str(), v[0].bonus, v[0].dc, v[0].reason.as_str()), (1, "Dexterity check", 2, None, "The floor gives way"));
        // another character's ask isn't theirs to roll
        assert!(w.answer_ask("al", v[0].id).is_err());
        let r = w.with_dice(&[10], |w| w.answer_ask("bo", v[0].id)).unwrap().unwrap();
        assert!(r.total == 12 && !r.text.contains("DC"));
        let e = w.campaign.table.last().unwrap();
        assert!(e.dm_text.contains("DC 12: passed") && !e.for_players().text.contains("DC"));
        assert!(w.asks_for("bo").is_empty() && w.answer_ask("bo", v[0].id).is_err(), "once");
        assert_eq!(w.campaign.asks.iter().filter_map(|a| a.passed()).collect::<Vec<_>>(), [true]);
        // a die still to roll leaves it waiting
        let id = w.asks_for("al")[0].id;
        assert!(w.with_dice(&[], |w| w.answer_ask("al", id)).is_err());
        assert_eq!(w.asks_for("al").len(), 1);
        // a DC the DM shows
        (a.show_dc, a.mode) = (true, RollMode::Disadvantage);
        w.ask_for_roll(&both[1..], &a);
        let v = w.asks_for("al");
        assert_eq!((v.len(), v[0].dc), (1, Some(12)));
        assert!(w.answer_ask("al", v[0].id).unwrap().text.contains("DC 12"));
    }
}
