//! Class features with limited uses that do something when used: the
//! phone's Use buttons. Each spends its uses (or its parent's, for
//! "Channel Divinity: Turn Undead") and does what the feature says; dice
//! are the player's, as for any roll.

use crate::model::{CombatantKind, Inspired, ModOp, Modifier, SpellOn};
use crate::play::ActionResult;
use crate::sheet::Sheet;
use crate::World;

/// What a feature's Use button needs from the player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UseKind {
    /// Just the button.
    Plain,
    /// Someone to use it on (the chosen target).
    Ally,
    /// Lay on Hands: someone, and how many points.
    Pool,
    /// Ki: which use.
    Ki,
    /// Cleansing Touch: someone, and which spell on them.
    Cleanse,
    /// Arcane or Natural Recovery: which spent slots.
    Recover,
    /// Font of Magic: a slot into points, or points into a slot.
    Font,
    /// Wild Shape: which beast, or "revert" to change back.
    Shape,
    /// One of a few named choices (see [`use_choices`]).
    Choice,
    /// Preserve Life: hit points shared among several, `id=points,id=points`.
    Share,
}

/// The choices of a [`UseKind::Choice`] feature: what to send, and its label.
pub fn use_choices(feature: &str) -> Vec<(String, String)> {
    match feature {
        "Draconic Presence" => vec![("awe".into(), "Awe (charmed)".into()), ("fear".into(), "Fear (frightened)".into())],
        "Primeval Awareness" => (1..=5).map(|l| (l.to_string(), format!("Level {l} slot"))).collect(),
        "Pact of the Blade" => crate::pacts::pact_choices(),
        _ => Vec::new(),
    }
}

/// What a feature's Use button draws on: the pool, how many it holds and
/// what one use costs. A feature with nothing to run out costs 0. None
/// when it has no Use button to show.
pub fn use_pool(sheet: &Sheet, feature: &str) -> Option<(String, u32, u32)> {
    if let Some((pool, max)) = pool_of(sheet, feature) {
        return Some((pool, max, 1));
    }
    match crate::passives::like(sheet, feature).as_str() {
        "Empty Body" => pool_of(sheet, "Ki").map(|(p, m)| (p, m, 4)),
        "Peerless Skill" => pool_of(sheet, "Bardic Inspiration").map(|(p, m)| (p, m, 1)),
        "Draconic Presence" => pool_of(sheet, "Font of Magic").map(|(p, m)| (p, m, 5)),
        "Stillness of Mind" | "Dragon Wings" | "Hide in Plain Sight" | "One with Shadows" | "Frenzy" | "Countercharm" | "Tranquility" | "Quivering Palm" | "Intimidating Presence" | "Stand Against the Tide" | "Primeval Awareness" | "Pact of the Blade" | "Gaze of Two Minds" | "Voice of the Chain Master" => Some((String::new(), 0, 0)),
        _ => None,
    }
}

/// The features with a Use button, by name.
pub fn use_kind(feature: &str) -> Option<UseKind> {
    Some(match feature {
        "Divine Intervention" | "Second Wind" | "Wholeness of Body" | "Action Surge" | "Channel Divinity: Turn Undead" | "Channel Divinity: Turn the Unholy" | "Channel Divinity: Sacred Weapon" => UseKind::Plain,
        "Stillness of Mind" | "Divine Sense" | "Eldritch Master" | "Empty Body" | "Dragon Wings" | "Hide in Plain Sight" | "One with Shadows" | "Frenzy" | "Holy Nimbus" | "Countercharm" | "Tranquility" | "Dark One's Own Luck" | "Peerless Skill" => UseKind::Plain,
        "Quivering Palm" | "Intimidating Presence" | "Stand Against the Tide" | "Gaze of Two Minds" => UseKind::Ally,
        "Draconic Presence" | "Primeval Awareness" | "Pact of the Blade" => UseKind::Choice,
        "Voice of the Chain Master" => UseKind::Plain,
        "Channel Divinity: Preserve Life" => UseKind::Share,
        "Bardic Inspiration" => UseKind::Ally,
        "Lay on Hands" => UseKind::Pool,
        "Ki" => UseKind::Ki,
        "Cleansing Touch" => UseKind::Cleanse,
        "Arcane Recovery" | "Natural Recovery" => UseKind::Recover,
        "Font of Magic" => UseKind::Font,
        "Wild Shape" => UseKind::Shape,
        _ => return None,
    })
}

/// What a feature of this sheet's Use button needs: by its name, or the
/// built-in feature it works like.
pub fn use_kind_on(sheet: &Sheet, feature: &str) -> Option<UseKind> {
    use_kind(&crate::passives::like(sheet, feature))
}

/// Sorcery points a slot made with Font of Magic costs, by its level.
pub fn font_cost(level: u32) -> Option<u32> {
    Some(match level {
        1 => 2,
        2 => 3,
        3 => 5,
        4 => 6,
        5 => 7,
        _ => return None,
    })
}

/// The Bardic Inspiration die at this bard level.
pub fn inspiration_die(level: u32) -> &'static str {
    match level {
        15.. => "d12",
        10.. => "d10",
        5.. => "d8",
        _ => "d6",
    }
}

/// The highest challenge rating Destroy Undead destroys at this cleric level.
pub fn destroy_undead_cr(level: u32) -> Option<f64> {
    Some(match level {
        17.. => 4.0,
        14.. => 3.0,
        11.. => 2.0,
        8.. => 1.0,
        5.. => 0.5,
        _ => return None,
    })
}

pub(crate) fn cr_number(cr: &str) -> f64 {
    match cr.trim().split_once('/') {
        Some((a, b)) => a.trim().parse::<f64>().unwrap_or(0.0) / b.trim().parse::<f64>().unwrap_or(1.0).max(1.0),
        None => cr.trim().parse().unwrap_or(0.0),
    }
}

/// The feature whose uses this one spends: itself, or "Channel Divinity"
/// for "Channel Divinity: Turn Undead". Its name and how many it has.
pub fn pool_of(sheet: &Sheet, feature: &str) -> Option<(String, u32)> {
    let f = crate::passives::line(sheet, feature)?;
    // one that spends another's uses (`uses_from`)
    if !f.uses_from.is_empty() && f.uses_from != f.name {
        return crate::passives::line(sheet, &f.uses_from).and_then(|p| p.uses.filter(|n| *n > 0).map(|n| (p.name.clone(), n as u32)));
    }
    if let Some(n) = f.uses.filter(|n| *n > 0) {
        return Some((f.name.clone(), n as u32));
    }
    let parent = f.name.split_once(':')?.0.trim();
    sheet.features.iter().find(|p| p.name == parent).and_then(|p| p.uses.filter(|n| *n > 0).map(|n| (p.name.clone(), n as u32)))
}

impl World {
    /// Uses left of a feature (or of the pool it draws on).
    pub fn uses_left(&self, character: &str, feature: &str) -> u32 {
        let (Some(sheet), Some(ch)) = (self.sheet(character), self.campaign.character(character)) else { return 0 };
        let Some((pool, max)) = pool_of(&sheet, feature) else { return 0 };
        max.saturating_sub(ch.uses.get(&pool).copied().unwrap_or(0))
    }

    /// Spend `n` uses of a feature's pool.
    pub(crate) fn spend_use(&mut self, character: &str, feature: &str, n: u32) {
        let Some(sheet) = self.sheet(character) else { return };
        let Some((pool, max)) = pool_of(&sheet, feature) else { return };
        if let Some(ch) = self.campaign.character_mut(character) {
            let used = ch.uses.entry(pool).or_insert(0);
            *used = (*used + n).min(max);
        }
    }

    /// Within `feet` of each other on the map; true without a map to go by.
    pub(crate) fn within(&self, a: &str, b: &str, feet: i32) -> bool {
        let e = &self.campaign.encounter;
        let (Some(x), Some(y)) = (e.find(a), e.find(b)) else { return true };
        if a == b || !self.campaign.settings.enforce_range || x.pos.is_none() || y.pos.is_none() || self.campaign.map.cells.is_empty() {
            return true;
        }
        crate::grid::combatant_distance_ft(x, y, &self.library.rules, self.campaign.settings.distance_rule).is_none_or(|d| d <= feet)
    }

    /// In a fight they are in, only on their own turn.
    pub(crate) fn my_turn_if_fighting(&self, character: &str) -> Result<Option<String>, String> {
        let Some(cid) = self.pc_combatant(character) else { return Ok(None) };
        let e = &self.campaign.encounter;
        if !e.active {
            return Ok(Some(cid));
        }
        if e.current().is_none_or(|c| c.id != cid) {
            return Err("only on your turn".into());
        }
        self.can_act(&cid)?;
        Ok(Some(cid))
    }

    /// Hit points back for a character, in a fight or out of one.
    pub(crate) fn heal_character(&mut self, character: &str, amount: i32) -> i32 {
        if let Some(cid) = self.pc_combatant(character) {
            return self.heal(&cid, amount);
        }
        let Some(max) = self.sheet(character).map(|s| s.hp_max) else { return 0 };
        if self.cant_heal(character, true).is_some() {
            return 0;
        }
        let Some(ch) = self.campaign.character_mut(character) else { return 0 };
        if ch.is_dead() {
            return 0;
        }
        let before = ch.hp.current;
        ch.hp.current = (ch.hp.current + amount.max(0)).min(max.max(before));
        let got = ch.hp.current - before;
        if got > 0 {
            ch.death_saves = Default::default();
            if before <= 0 {
                ch.conditions.retain(|x| x != "unconscious");
            }
        }
        got
    }

    /// Heal whoever this is: a combatant, or a character out of a fight.
    pub(crate) fn heal_someone(&mut self, target: &str, amount: i32) -> i32 {
        if self.campaign.encounter.find(target).is_some() {
            self.heal(target, amount)
        } else {
            self.heal_character(target, amount)
        }
    }

    pub(crate) fn who_is(&self, target: &str) -> String {
        self.campaign.encounter.find(target).map(|c| c.name.clone()).or_else(|| self.campaign.character(target).map(|c| c.name.clone())).unwrap_or_else(|| target.to_string())
    }

    /// A creature's kind ("undead"), or "" for a character.
    pub(crate) fn kind_of(&self, target: &str) -> String {
        match self.campaign.encounter.find(target).map(|c| &c.kind) {
            Some(CombatantKind::Creature { template }) => self.library.creatures.get(template).map(|c| c.kind.to_lowercase()).unwrap_or_default(),
            _ => String::new(),
        }
    }

    /// A save a feature forces: a character's player is asked (what fails
    /// lands when they roll), a creature's is rolled here. Whether it was
    /// made (`None` while the player rolls), and a line for the log.
    pub(crate) fn feature_save(&mut self, target: &str, ability: &str, dc: i32, source: &str, hold: Option<SpellOn>) -> (Option<bool>, String) {
        self.feature_save_with(target, ability, dc, source, hold, "")
    }

    /// [`Self::feature_save`], with a condition a failed save brings (prone).
    pub(crate) fn feature_save_with(&mut self, target: &str, ability: &str, dc: i32, source: &str, hold: Option<SpellOn>, condition: &str) -> (Option<bool>, String) {
        let effect = crate::asks::AskEffect { combatant: target.into(), source: source.into(), kind: "save".into(), spell_on: hold, condition: condition.into(), ..Default::default() };
        self.save_against(target, ability, dc, effect)
    }

    /// A save against `effect` (its damage, condition and hold): a
    /// character's player is asked, a creature's is rolled here.
    pub(crate) fn save_against(&mut self, target: &str, ability: &str, dc: i32, effect: crate::asks::AskEffect) -> (Option<bool>, String) {
        let source = effect.source.clone();
        let source = source.as_str();
        let tname = self.who_is(target);
        let roll = format!("save:{ability}");
        let save_name = crate::sheet::ability_name(ability);
        // what it would leave them (charmed, frightened), for what guards against that
        let leaves = effect.spell_on.iter().flat_map(|h| h.conditions.iter().cloned()).chain([effect.condition.clone()]).collect::<Vec<_>>().join(" ");
        let call = crate::odds::Call { roll: &roll, known: true, magic: true, damage_type: &effect.damage_type, text: &leaves };
        let mut o = self.combatant_odds(target, &call);
        // against being turned: Turn Resistance, a lair that strengthens the dead
        if source.starts_with("Turn ") {
            let from = self.under(target, crate::lingering::TURNING).map(|e| e.name).or_else(|| self.creature_trait(target, "Turn Resistance").map(|t| t.name));
            if let Some(from) = from {
                o = o.with(crate::play::RollMode::Advantage);
                o.why.push(format!("advantage: {from}"));
            }
        }
        if let (Some(pc), None) = (self.roller(target), &o.auto_fail) {
            if self.ask_for(&pc, &roll, Some(dc), &call, effect.clone()).is_some() {
                return (None, format!("{tname}: a DC {dc} {save_name} save, waiting for their roll"));
            }
        }
        let mut missed = 0;
        let (made, how) = match &o.auto_fail {
            Some(why) => (false, format!("fails the {save_name} save ({why})")),
            None => {
                let bonus = self.save_bonus(target, ability);
                self.rng.about(format!("{source}: {tname}'s {save_name} save"));
                let (d, _) = self.dice_of(target, |w| w.d20_mode(o.mode));
                let total = d + bonus;
                let made = total >= dc;
                missed = dc - total;
                let why = if o.why.is_empty() { String::new() } else { format!("; {}", o.why.join(", ")) };
                (made, format!("{} the DC {dc} {save_name} save ({total}{why})", if made { "makes" } else { "fails" }))
            }
        };
        // Legendary Resistance: the DM may turn it into a success
        let offered = !made && self.offer_legendary(target, &effect, effect.spell_on.as_ref().map(|h| h.spell.as_str()).unwrap_or(""));
        let again = !made && o.auto_fail.is_none() && self.offer_reroll(target, &effect, effect.spell_on.as_ref().map(|h| h.spell.as_str()).unwrap_or(""), ability, dc);
        let effect = crate::asks::AskEffect { missed_by: missed, ..effect };
        let mut line = self.save_lands(target, &effect, made, &format!("{tname} {how}"));
        if again {
            line.push_str(" · it can roll the save again");
        }
        if offered {
            line.push_str(" · Legendary Resistance can make it a success (the DM chooses)");
        }
        if self.pc_of(target).is_none() {
            let by = effect.by.clone();
            line.push_str(&self.creature_save_fires(target, made, &by));
        }
        (Some(made), line)
    }

    /// Use a limited feature of a character's: see [`use_kind`] for which.
    /// `target` is a combatant (or a character out of a fight), `amount`
    /// Lay on Hands' points, `choice` the way to use it.
    pub fn use_feature(&mut self, character: &str, feature: &str, target: &str, amount: u32, choice: &str) -> Result<ActionResult, String> {
        let sheet = self.sheet(character).ok_or("no such character")?;
        // a homebrew feature that works like a built-in one does what it does
        let kind = crate::passives::like(&sheet, feature);
        let w = sheet.features.iter().find(|f| f.name == feature).and_then(|f| f.works_like_with.clone()).unwrap_or_default();
        let reach = |feet: i32| if w.range > 0 { w.range as i32 } else { feet };
        if use_kind(&kind).is_none() {
            return Err(format!("{feature} has no Use button: mark its uses by hand"));
        }
        if !sheet.features.iter().any(|f| f.name == feature) {
            return Err(format!("{} doesn't have {feature}", sheet.name));
        }
        let left = self.uses_left(character, feature);
        let ch = self.campaign.character(character).ok_or("no such character")?;
        if ch.is_dead() || ch.hp.current <= 0 {
            return Err(format!("{} is down", ch.name));
        }
        let name = sheet.name.clone();
        let level = |class: &str| self.campaign.character(character).map(|c| c.class_level(if w.class.is_empty() { class } else { &w.class })).unwrap_or(0);
        // what it costs this turn: as its `action` says; ki's options are bonus actions
        let cost = if kind == "Ki" { Some(crate::turn_budget::Cost::Bonus) } else { sheet.features.iter().find(|f| f.name == feature).and_then(|f| crate::turn_budget::Cost::of(&f.action)) };
        // a reaction is taken on anyone's turn
        // so is a die added to a roll just made
        let any_turn = cost == Some(crate::turn_budget::Cost::Reaction) || matches!(kind.as_str(), "Dark One's Own Luck" | "Peerless Skill");
        let me = if any_turn { self.pc_combatant(character) } else { self.my_turn_if_fighting(character)? };
        let payer = me.clone();
        if let (Some(m), Some(c)) = (payer.as_deref(), cost) {
            self.budget_check(m, c)?;
        }
        let need = |n: u32| if left >= n { Ok(()) } else { Err(format!("not enough {feature} left ({left})")) };
        let target = if target.is_empty() { me.clone().unwrap_or_else(|| character.to_string()) } else { target.to_string() };
        let text = match kind.as_str() {
            "Divine Intervention" => {
                let wait = self.campaign.character(character).map(|c| c.divine_wait).unwrap_or(0);
                if wait > 0 {
                    return Err(format!("Divine Intervention can be tried again after {wait} more long rest{}", if wait == 1 { "" } else { "s" }));
                }
                let lvl = level("cleric");
                // at 20th level it simply works
                let (worked, line) = if lvl >= 20 {
                    (true, "at 20th level the call is answered".to_string())
                } else {
                    self.rng.about(format!("{name}: Divine Intervention (d100, {lvl} or lower)"));
                    let d = self.rng.roll_die(100);
                    (d <= lvl, format!("d100 {d} against {lvl}"))
                };
                if let Some(c) = self.campaign.character_mut(character) {
                    c.divine_wait = if worked { 7 } else { 1 };
                }
                let ask = if choice.trim().is_empty() { String::new() } else { format!(" for \"{}\"", choice.trim()) };
                if worked {
                    self.campaign.log(format!("{name}'s deity answers Divine Intervention{ask}: the DM chooses what happens (a cleric spell or a domain spell fits)."));
                    format!("calls on their deity{ask}: {line}, the deity intervenes! The DM says how. (Not again for 7 days)")
                } else {
                    format!("calls on their deity{ask}: {line}, no answer this time (try again after a long rest)")
                }
            }
            "Wild Shape" => self.wild_shape_use(character, choice)?,
            "Second Wind" => {
                need(1)?;
                let lvl = level("fighter") as i32;
                self.rng.about(format!("{name}: Second Wind"));
                let d = self.rng.roll_die(crate::passives::sides(&w.dice, 10)) as i32;
                self.spend_use(character, feature, 1);
                let got = self.heal_character(character, d + lvl);
                format!("uses {feature}: {d} + {lvl} = {}, regains {got} hit points", d + lvl)
            }
            "Wholeness of Body" => {
                need(1)?;
                let n = 3 * level("monk") as i32;
                self.spend_use(character, feature, 1);
                let got = self.heal_character(character, n);
                format!("uses {feature}: regains {got} hit points")
            }
            "Action Surge" => {
                need(1)?;
                let cid = me.filter(|_| self.campaign.encounter.active).ok_or("Action Surge is for your turn in a fight")?;
                let c = self.campaign.encounter.find_mut(&cid).ok_or("you are not in the fight")?;
                if c.surged {
                    return Err("only once on the same turn".into());
                }
                c.surged = true;
                c.attacks_made = 0;
                c.action_used = false;
                self.spend_use(character, feature, 1);
                "uses Action Surge: one more action this turn".to_string()
            }
            "Lay on Hands" => {
                let cure = choice == "cure";
                let n = if cure { 5 } else { amount };
                if n == 0 {
                    return Err("how many points?".into());
                }
                need(n)?;
                let kind = self.kind_of(&target);
                if kind.contains("undead") || kind.contains("construct") {
                    return Err("Lay on Hands has no effect on undead and constructs".into());
                }
                if let Some(m) = &me {
                    if !self.within(m, &target, reach(5)) {
                        return Err(format!("{} is out of reach: Lay on Hands is a touch", self.who_is(&target)));
                    }
                }
                let tname = self.who_is(&target);
                self.spend_use(character, feature, n);
                if cure {
                    let pc = self.pc_of(&target).unwrap_or_else(|| target.clone());
                    if let Some(c) = self.campaign.encounter.find_mut(&target) {
                        c.conditions.retain(|x| x != "poisoned");
                    }
                    if let Some(c) = self.campaign.character_mut(&pc) {
                        c.conditions.retain(|x| x != "poisoned");
                    }
                    format!("lays on hands: {tname} is no longer poisoned (5 points)")
                } else {
                    let got = self.heal_someone(&target, n as i32);
                    format!("lays on hands: {tname} regains {got} hit points ({n} points)")
                }
            }
            "Ki" => {
                need(1)?;
                let cid = me.clone().filter(|_| self.campaign.encounter.active).ok_or("Ki is for your turn in a fight")?;
                let text = match choice {
                    "flurry" => {
                        let c = self.campaign.encounter.find_mut(&cid).ok_or("you are not in the fight")?;
                        if c.attacks_made == 0 {
                            return Err("Flurry of Blows comes right after you take the Attack action".into());
                        }
                        c.flurry_left = 2;
                        "spends 1 ki on Flurry of Blows: two unarmed strikes".to_string()
                    }
                    "patient" => {
                        self.take_dodge(&cid)?;
                        "spends 1 ki on Patient Defense: Dodge as a bonus action".to_string()
                    }
                    "dash" => {
                        let c = self.campaign.encounter.find_mut(&cid).ok_or("you are not in the fight")?;
                        c.dashed = true;
                        "spends 1 ki on Step of the Wind: Dash as a bonus action".to_string()
                    }
                    "disengage" => {
                        self.take_disengage(&cid)?;
                        "spends 1 ki on Step of the Wind: Disengage as a bonus action".to_string()
                    }
                    _ => return Err("which use of ki?".into()),
                };
                self.spend_use(character, feature, 1);
                text
            }
            "Bardic Inspiration" => {
                need(1)?;
                let pc = self.pc_of(&target).or_else(|| self.campaign.character(&target).map(|c| c.id.clone())).ok_or("Bardic Inspiration goes to another character")?;
                if pc == character {
                    return Err("Bardic Inspiration goes to someone other than you".into());
                }
                if let Some(m) = &me {
                    if !self.within(m, &target, reach(60)) {
                        return Err(format!("{} is more than 60 feet away", self.who_is(&target)));
                    }
                }
                let die = if w.dice.is_empty() { inspiration_die(level("bard")).to_string() } else { format!("d{}", crate::passives::sides(&w.dice, 6)) };
                let c = self.campaign.character_mut(&pc).ok_or("no such character")?;
                if c.inspired.is_some() {
                    return Err(format!("{} already has a Bardic Inspiration die", c.name));
                }
                c.inspired = Some(Inspired { die: die.clone(), from: name.clone() });
                let tname = c.name.clone();
                self.spend_use(character, feature, 1);
                format!("gives {tname} a {feature} die ({die})")
            }
            "Channel Divinity: Turn Undead" | "Channel Divinity: Turn the Unholy" => {
                need(1)?;
                let unholy = kind.ends_with("Unholy");
                let class = if unholy { "paladin" } else { "cleric" };
                let dc = sheet.spellcasting.iter().find(|b| b.class == class).map(|b| b.save_dc).unwrap_or(8 + sheet.proficiency_bonus + sheet.abilities.modifier(if unholy { "cha" } else { "wis" }));
                let destroy = if unholy { None } else { destroy_undead_cr(level("cleric")) };
                self.spend_use(character, feature, 1);
                let who: Vec<(String, String)> = self
                    .campaign
                    .encounter
                    .combatants
                    .iter()
                    .filter(|c| c.hp > 0 && c.visible)
                    .filter_map(|c| match &c.kind {
                        CombatantKind::Creature { template } => self.library.creatures.get(template).map(|cr| (c.id.clone(), cr.kind.to_lowercase(), cr.cr.clone())),
                        _ => None,
                    })
                    .filter(|(_, kind, _)| kind.contains("undead") || (unholy && kind.contains("fiend")))
                    .filter(|(id, _, _)| me.as_ref().is_none_or(|m| self.within(m, id, reach(30))))
                    .map(|(id, _, cr)| (id, cr))
                    .collect();
                let mut parts = Vec::new();
                for (t, cr) in who {
                    let hold = SpellOn { spell: "turned".into(), name: "Turned".into(), by: me.clone().unwrap_or_default(), by_pc: character.into(), by_name: name.clone(), rounds_left: Some(10), conditions: vec!["turned".into()], ends_on_damage: true, ..Default::default() };
                    // a creature destroyed isn't turned
                    let small = destroy.is_some_and(|max| cr_number(&cr) <= max);
                    let (made, line) = self.feature_save(&t, "wis", dc, feature.trim_start_matches("Channel Divinity: "), if small { None } else { Some(hold) });
                    if small && made == Some(false) {
                        let tname = self.who_is(&t);
                        if let Some(c) = self.campaign.encounter.find_mut(&t) {
                            c.hp = 0;
                        }
                        parts.push(format!("{line}: {tname} is destroyed"));
                    } else {
                        parts.push(line);
                    }
                }
                if parts.is_empty() {
                    parts.push(if unholy { "no undead or fiends within 30 feet".into() } else { "no undead within 30 feet".into() });
                }
                format!("uses {feature}: {}", parts.join("; "))
            }
            "Channel Divinity: Sacred Weapon" => {
                need(1)?;
                let cid = me.clone().unwrap_or_default();
                let bonus = sheet.abilities.modifier("cha").max(1);
                let on = SpellOn { spell: "sacred_weapon".into(), name: "Sacred Weapon".into(), by: cid.clone(), by_pc: character.into(), by_name: name.clone(), rounds_left: Some(10), modifiers: vec![Modifier { target: "attack.all".into(), op: ModOp::Add, value: bonus.to_string(), source: "Sacred Weapon".into(), ..Default::default() }], ..Default::default() };
                self.spend_use(character, feature, 1);
                let target = if cid.is_empty() { character.to_string() } else { cid };
                self.put_effect(&target, on);
                format!("uses {feature}: +{bonus} to attack rolls for 1 minute")
            }
            "Cleansing Touch" => {
                need(1)?;
                if let Some(m) = &me {
                    if !self.within(m, &target, reach(5)) {
                        return Err(format!("{} is out of reach: Cleansing Touch is a touch", self.who_is(&target)));
                    }
                }
                let on = self.effects_on(&target);
                let pick = match choice.parse::<u64>() {
                    Ok(id) => on.iter().find(|e| e.id == id),
                    Err(_) if on.len() == 1 => on.first(),
                    Err(_) if on.is_empty() => return Err(format!("no spell on {} to end", self.who_is(&target))),
                    Err(_) => on.iter().find(|e| e.name.eq_ignore_ascii_case(choice.trim())),
                }
                .cloned()
                .ok_or_else(|| format!("which spell? {}", on.iter().map(|e| e.name.clone()).collect::<Vec<_>>().join(", ")))?;
                if !self.library.spells.contains_key(&pick.spell) {
                    return Err(format!("{} isn't a spell", pick.name));
                }
                self.spend_use(character, feature, 1);
                let line = self.end_effect(pick.id, &format!("{name}'s Cleansing Touch")).unwrap_or_default();
                format!("uses {feature}: {line}")
            }
            "Arcane Recovery" | "Natural Recovery" => {
                need(1)?;
                if self.campaign.encounter.active && me.is_some() {
                    return Err(format!("{feature} is for after a short rest, not in a fight"));
                }
                let class = if kind == "Arcane Recovery" { "wizard" } else { "druid" };
                let most = level(class).div_ceil(2);
                let levels: Vec<u32> = choice.split(',').filter_map(|s| s.trim().parse().ok()).collect();
                if levels.is_empty() {
                    return Err("which slots?".into());
                }
                if levels.iter().any(|l| *l == 0 || *l >= 6) {
                    return Err("only slots of 5th level or lower".into());
                }
                let sum: u32 = levels.iter().sum();
                if sum > most {
                    return Err(format!("{feature} brings back slots adding up to {most} levels at most"));
                }
                let ch = self.campaign.character_mut(character).ok_or("no such character")?;
                let mut used = ch.spells.slots_used.clone();
                used.resize(9, 0);
                for l in &levels {
                    let u = &mut used[*l as usize - 1];
                    if *u == 0 {
                        return Err(format!("no spent level {l} slot to bring back"));
                    }
                    *u -= 1;
                }
                ch.spells.slots_used = used;
                self.spend_use(character, feature, 1);
                format!("uses {feature}: regains spell slots of level {}", levels.iter().map(|l| l.to_string()).collect::<Vec<_>>().join(", "))
            }
            "Font of Magic" => {
                let (way, n) = choice.split_once(':').ok_or("a slot into points, or points into a slot?")?;
                let level: u32 = n.trim().parse().map_err(|_| "which level?")?;
                let (pool, max) = pool_of(&sheet, feature).ok_or("no sorcery points")?;
                match way {
                    // a slot into sorcery points
                    "points" => {
                        if level == 0 || level > 9 {
                            return Err("pick the level of the slot to spend".into());
                        }
                        let used_slot = sheet.spell_slots_used.get(level as usize - 1).copied().unwrap_or(0);
                        if used_slot >= sheet.spell_slots.get(level as usize - 1).copied().unwrap_or(0) {
                            return Err(format!("no level {level} slot to spend"));
                        }
                        let ch = self.campaign.character_mut(character).ok_or("no such character")?;
                        let spent = ch.uses.get(&pool).copied().unwrap_or(0);
                        if spent == 0 {
                            return Err(format!("you have all {max} sorcery points"));
                        }
                        ch.uses.insert(pool, spent.saturating_sub(level));
                        ch.spells.slots_used.resize(9, 0);
                        ch.spells.slots_used[level as usize - 1] += 1;
                        format!("turns a level {level} spell slot into {} sorcery points", level.min(spent))
                    }
                    // sorcery points into a slot
                    "slot" => {
                        let cost = font_cost(level).ok_or("a slot of 5th level or lower")?;
                        need(cost)?;
                        self.spend_use(character, feature, cost);
                        let ch = self.campaign.character_mut(character).ok_or("no such character")?;
                        ch.spells.extra_slots.resize(9, 0);
                        ch.spells.extra_slots[level as usize - 1] += 1;
                        format!("turns {cost} sorcery points into a level {level} spell slot")
                    }
                    _ => return Err("a slot into points, or points into a slot?".into()),
                }
            }
            other => match self.use_more(character, feature, other, &sheet, me.as_deref(), &target, choice) {
                Some(r) => r?,
                None => return Err(format!("{feature} has no Use button")),
            },
        };
        if let (Some(m), Some(c)) = (payer.as_deref(), cost) {
            self.budget_spend(m, c);
        }
        self.sync_combatant_from_pc(character);
        self.campaign.say(&name, text.clone(), "feature");
        self.touch();
        Ok(ActionResult { text, ..Default::default() })
    }

    /// Stroke of Luck on the attack that just missed: it hits instead.
    pub fn stroke_of_luck(&mut self, character: &str) -> Result<ActionResult, String> {
        if self.uses_left(character, "Stroke of Luck") == 0 {
            return Err("no Stroke of Luck left".into());
        }
        let cid = self.pc_combatant(character).ok_or("you are not in the fight")?;
        let (attack, target) = self.campaign.encounter.find(&cid).and_then(|c| c.missed.clone()).ok_or("no missed attack to change")?;
        if let Some(c) = self.campaign.encounter.find_mut(&cid) {
            c.missed = None;
        }
        self.spend_use(character, "Stroke of Luck", 1);
        let opts = crate::play::AttackOpts { sure_hit: true, ..Default::default() };
        let mut r = self.pc_attack_with(character, attack, &target, crate::play::RollMode::Normal, opts)?;
        r.text = format!("Stroke of Luck · {}", r.text);
        Ok(r)
    }

    /// The end of `combatant`'s turn: what it cast that lasts "until the
    /// end of its next turn" and has run its rounds ends now.
    pub(crate) fn turn_end_effects(&mut self, combatant: &str) {
        let over: Vec<u64> = self.all_effects().into_iter().filter(|(_, e)| e.until_turn_end && e.rounds_left == Some(0) && self.cast_by(e, combatant)).map(|(_, e)| e.id).collect();
        // and what lasts until the end of the bearer's own turn
        let own: Vec<u64> = self.effects_on(combatant).into_iter().filter(|e| e.own_turns.is_some()).map(|e| e.id).collect();
        let mut over = over;
        for id in own {
            if self.own_turn_passes(combatant, id) {
                over.push(id);
            }
        }
        for id in over {
            self.end_effect(id, "its time ran out");
        }
        // ground that is hard going until the end of its caster's next turn
        let ground: Vec<u64> = self.campaign.map.lasting.iter().filter(|l| l.until_turn_end && l.by == combatant && l.rounds_left == Some(0)).map(|l| l.id).collect();
        for id in ground {
            let _ = self.end_spell(id, None);
        }
        self.pain_lapses(combatant);
    }

    /// One of its bearer's turns is over: whether the effect is too.
    fn own_turn_passes(&mut self, combatant: &str, id: u64) -> bool {
        let pc = self.pc_of(combatant);
        let list = match pc {
            Some(pc) => self.campaign.character_mut(&pc).map(|c| &mut c.spell_effects),
            None => self.campaign.encounter.find_mut(combatant).map(|c| &mut c.spell_effects),
        };
        let Some(n) = list.and_then(|l| l.iter_mut().find(|e| e.id == id)).and_then(|e| e.own_turns.as_mut()) else { return false };
        *n = n.saturating_sub(1);
        *n == 0
    }

    /// Damage ends what ends on damage (a creature turned).
    pub(crate) fn hurt_ends(&mut self, combatant: &str) {
        let over: Vec<u64> = self.effects_on(combatant).into_iter().filter(|e| e.ends_on_damage).map(|e| e.id).collect();
        for id in over {
            self.end_effect(id, "it took damage");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers() {
        assert_eq!(inspiration_die(4), "d6");
        assert_eq!(inspiration_die(10), "d10");
        assert_eq!(destroy_undead_cr(4), None);
        assert_eq!(destroy_undead_cr(5), Some(0.5));
        assert_eq!(cr_number("1/2"), 0.5);
        assert_eq!(font_cost(3), Some(5));
    }
}
