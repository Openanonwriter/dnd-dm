//! Rules of the world around a fight: climbing, swimming, squeezing and
//! flying, jumping, fighting underwater, holding one's breath, going
//! without food and water, searching, flasks that are thrown, mounts, gazes
//! to look away from, and creatures that change shape.

use crate::expr::Env;
use crate::model::{Combatant, CombatantKind, Creature, SpellOn};
use crate::play::{ActionResult, Defended, Riders, RollMode};
use crate::range::Reach;
use crate::sheet::Sheet;
use crate::turn_budget::Cost;
use crate::World;

pub const HOLDING: &str = "holding breath";
pub const CHOKING: &str = "suffocating";
pub const UNDERWATER: &str = "underwater";
pub const FIRE: &str = "item:alchemists_fire";
pub const OIL: &str = "item:oil_flask";
/// The ways to move a player or the DM can pick.
pub const MODES: [&str; 6] = ["walk", "climb", "swim", "squeeze", "fly", "jump"];
/// The flasks that are thrown as improvised weapons.
pub const THROWN: [&str; 4] = ["acid_vial", "alchemists_fire", "holy_water", "oil_flask"];

/// A running long jump and a running high jump, in feet (half as far from
/// a standing start). Second-Story Work adds the Dexterity modifier.
pub fn jumps(sheet: &Sheet) -> (u32, u32) {
    let more = if crate::passives::has(sheet, "Second-Story Work") { sheet.abilities.modifier("dex").max(0) } else { 0 };
    let str_score = sheet.abilities.get("str").unwrap_or(10).max(0);
    let long = (str_score + more).max(0) as u32;
    let high = (3 + sheet.abilities.modifier("str") + more).max(0) as u32;
    (long, high)
}

/// The forms a shapechanger's stat block names ("Bite (Wolf or Hybrid
/// Form Only)"): each one, in the order met.
pub fn forms_of(cr: &Creature) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for f in cr.traits.iter().chain(&cr.actions) {
        for form in only_forms(&f.name) {
            if !out.contains(&form) {
                out.push(form);
            }
        }
    }
    out
}

/// The forms an action is kept to; empty: any.
fn only_forms(name: &str) -> Vec<String> {
    let lower = name.to_lowercase();
    let Some(end) = lower.find(" form only") else { return Vec::new() };
    let Some(start) = lower[..end].rfind('(') else { return Vec::new() };
    lower[start + 1..end].replace(" or ", ",").split(',').map(|f| f.trim().to_string()).filter(|f| !f.is_empty()).collect()
}

/// A gaze that catches whoever starts its turn near it: the save's ability
/// and DC, from the trait's words.
fn gaze_of(cr: &Creature) -> Option<(String, String, i32)> {
    let t = cr.traits.iter().find(|t| t.name.to_lowercase().contains("gaze") && t.description.to_lowercase().contains("starts its turn within 30"))?;
    let text = &t.description;
    let at = text.find("DC ")?;
    let mut words = text[at + 3..].split_whitespace();
    let dc: i32 = words.next()?.parse().ok()?;
    let ability = words.next()?.to_lowercase();
    Some((t.name.clone(), ability.chars().take(3).collect(), dc))
}

fn has(c: &Combatant, k: &str) -> bool {
    c.conditions.iter().any(|x| x.eq_ignore_ascii_case(k))
}

fn out(c: &Combatant) -> bool {
    c.hp <= 0 || ["incapacitated", "paralyzed", "petrified", "stunned", "unconscious"].iter().any(|k| has(c, k))
}

impl World {
    // ---- ways of moving ------------------------------------------------

    /// A combatant's speed of one kind (climb, swim, fly); 0: none.
    pub fn speed_in(&self, cid: &str, mode: &str) -> u32 {
        match self.campaign.encounter.find(cid).map(|c| &c.kind) {
            Some(CombatantKind::Pc { id }) => self.sheet(id).and_then(|s| s.speeds.get(mode).copied()).unwrap_or(0).max(0) as u32,
            Some(CombatantKind::Creature { template }) => self.library.creatures.get(template).and_then(|cr| cr.speed.get(mode).copied()).unwrap_or(0),
            _ => 0,
        }
    }

    /// Climbing or swimming without a speed for it, or squeezing through a
    /// space a size too small: every foot costs one more.
    pub(crate) fn slow_mode(&self, cid: &str) -> bool {
        let Some(c) = self.campaign.encounter.find(cid) else { return false };
        match c.move_mode.as_str() {
            "climb" | "swim" => self.speed_in(cid, &c.move_mode) == 0,
            "squeeze" => true,
            _ => false,
        }
    }

    /// Change how a combatant moves. Flying takes a flying speed.
    pub fn set_move_mode(&mut self, cid: &str, mode: &str) -> Result<String, String> {
        let mode = mode.trim().to_lowercase();
        if !MODES.contains(&mode.as_str()) {
            return Err(format!("no such way to move: {mode}"));
        }
        let name = self.who_is(cid);
        if mode == "fly" && self.speed_in(cid, "fly") == 0 {
            return Err(format!("{name} has no flying speed"));
        }
        let slow = match mode.as_str() {
            "climb" | "swim" if self.speed_in(cid, &mode) == 0 => ": each foot costs 1 more",
            "squeeze" => ": each foot costs 1 more, disadvantage on attacks, and attacks against them have advantage",
            "jump" => ": their next move is one long jump, over rough ground and the fallen",
            _ => "",
        };
        let c = self.campaign.encounter.find_mut(cid).ok_or("no such combatant")?;
        c.move_mode = if mode == "walk" { String::new() } else { mode.clone() };
        self.touch();
        Ok(match mode.as_str() {
            "walk" => format!("{name} walks"),
            "climb" => format!("{name} climbs{slow}"),
            "swim" => format!("{name} swims{slow}"),
            "squeeze" => format!("{name} squeezes through{slow}"),
            _ => format!("{name} flies"),
        })
    }

    pub fn pc_move_mode(&mut self, character: &str, mode: &str) -> Result<String, String> {
        let cid = self.pc_combatant(character).ok_or("you are not on the map")?;
        self.set_move_mode(&cid, mode)
    }

    // ---- underwater ----------------------------------------------------

    pub fn is_underwater(&self, c: &Combatant) -> bool {
        self.campaign.encounter.underwater || has(c, UNDERWATER)
    }

    /// What the place and the way they move do to an attack roll. An attack
    /// that can't be made at all is an error.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn rule_modes(&self, a: &Combatant, t: &Combatant, what: &str, melee: bool, dist: Option<i32>, reach: &Reach, adv: &mut Vec<String>, dis: &mut Vec<String>) -> Result<(), String> {
        if a.move_mode == "squeeze" {
            dis.push("squeezing".into());
        }
        if t.move_mode == "squeeze" {
            adv.push("target squeezing".into());
        }
        // a gaze looked away from: they can't see its owner
        if a.averting && self.creature_of(&t.id).is_some_and(|cr| gaze_of(cr).is_some()) {
            dis.push("eyes averted".into());
        }
        if t.averting && self.creature_of(&a.id).is_some_and(|cr| gaze_of(cr).is_some()) {
            adv.push("target's eyes averted".into());
        }
        // underwater: weapon attacks only
        let w = what.to_lowercase();
        if self.is_underwater(a) && !self.library.spells.values().any(|s| s.name.eq_ignore_ascii_case(what)) {
            let swims = self.speed_in(&a.id, "swim") > 0;
            if melee {
                if !swims && !["dagger", "javelin", "shortsword", "spear", "trident"].iter().any(|k| w.contains(k)) {
                    dis.push("underwater".into());
                }
            } else {
                if dist.is_some_and(|d| reach.normal > 0 && d.max(0) as u32 > reach.normal) {
                    return Err(format!("{what} misses anything past its normal range underwater ({} ft)", reach.normal));
                }
                if !["crossbow", "net", "javelin", "spear", "trident", "dart"].iter().any(|k| w.contains(k)) {
                    dis.push("underwater".into());
                }
            }
        }
        Ok(())
    }

    /// What the place adds to a combatant's defenses: fire resisted
    /// underwater, no thunder inside a Silence.
    pub(crate) fn rule_defenses(&self, c: &Combatant, dt: &str, d: &mut Defended) {
        if dt == "fire" && self.is_underwater(c) {
            d.resists = true;
        }
        if dt == "thunder" && self.silenced(&c.id) {
            d.immune = true;
        }
    }

    /// Oil on them that fire sets alight: its effect's id.
    pub(crate) fn oiled(&self, target: &str) -> Option<u64> {
        self.effects_on(target).into_iter().find(|e| e.spell == OIL).map(|e| e.id)
    }

    // ---- breath --------------------------------------------------------

    fn ability_mod_of(&self, cid: &str, ability: &str) -> i32 {
        match self.campaign.encounter.find(cid).map(|c| &c.kind) {
            Some(CombatantKind::Pc { id }) => self.sheet(id).map(|s| s.abilities.modifier(ability)).unwrap_or(0),
            Some(CombatantKind::Creature { template }) => self.library.creatures.get(template).map(|cr| cr.abilities.modifier(ability)).unwrap_or(0),
            _ => 0,
        }
    }

    /// Start holding their breath: 1 + Constitution modifier minutes (30
    /// seconds at least), counted in rounds at the start of their turns.
    pub fn hold_breath(&mut self, cid: &str) -> Result<String, String> {
        let name = self.campaign.encounter.find(cid).map(|c| c.name.clone()).ok_or("no such combatant")?;
        let rounds = ((1 + self.ability_mod_of(cid, "con")) * 10).max(5) as u32;
        self.mark(cid, CHOKING, false);
        self.mark(cid, HOLDING, true);
        if let Some(c) = self.campaign.encounter.find_mut(cid) {
            c.breath = rounds;
        }
        let line = format!("{name} holds their breath: {rounds} rounds of air");
        self.campaign.say("", line.clone(), "turn");
        self.touch();
        Ok(line)
    }

    /// A player holds their character's breath, or lets it out.
    pub fn pc_breath(&mut self, character: &str, hold: bool) -> Result<String, String> {
        let cid = self.pc_combatant(character).ok_or("you are not in the fight")?;
        if hold {
            self.hold_breath(&cid)
        } else {
            self.breathe(&cid)
        }
    }

    /// Out of breath, or choking: Constitution modifier rounds (1 at
    /// least), then 0 hit points.
    pub fn start_choking(&mut self, cid: &str) -> Result<String, String> {
        let name = self.campaign.encounter.find(cid).map(|c| c.name.clone()).ok_or("no such combatant")?;
        let rounds = self.ability_mod_of(cid, "con").max(1) as u32;
        self.mark(cid, HOLDING, false);
        self.mark(cid, CHOKING, true);
        if let Some(c) = self.campaign.encounter.find_mut(cid) {
            c.breath = rounds;
        }
        let line = format!("{name} is suffocating: {rounds} round{} before they drop", if rounds == 1 { "" } else { "s" });
        self.campaign.say("", line.clone(), "turn");
        self.touch();
        Ok(line)
    }

    /// They can breathe again.
    pub fn breathe(&mut self, cid: &str) -> Result<String, String> {
        let name = self.campaign.encounter.find(cid).map(|c| c.name.clone()).ok_or("no such combatant")?;
        self.mark(cid, HOLDING, false);
        self.mark(cid, CHOKING, false);
        if let Some(c) = self.campaign.encounter.find_mut(cid) {
            c.breath = 0;
        }
        self.touch();
        Ok(format!("{name} breathes again"))
    }

    /// The start of a combatant's turn: their air runs down, flames on them
    /// burn, a gaze near them takes hold, their mount's movement comes back.
    pub(crate) fn rules_turn_start(&mut self, cid: &str) {
        let Some(c) = self.campaign.encounter.find(cid).cloned() else { return };
        // a mount moves on its rider's turn
        if !c.riding.is_empty() {
            if let Some(m) = self.campaign.encounter.find_mut(&c.riding) {
                m.moved = 0;
                m.dashed = false;
                m.disengaged = false;
                m.action_used = false;
            }
        }
        if has(&c, HOLDING) {
            if c.breath <= 1 {
                let _ = self.start_choking(cid);
            } else if let Some(m) = self.campaign.encounter.find_mut(cid) {
                m.breath -= 1;
            }
        } else if has(&c, CHOKING) && c.hp > 0 {
            if c.breath == 0 {
                self.deal_damage(cid, c.hp + c.temp_hp, "");
                self.campaign.say("", format!("{} drops to 0 hit points, out of air: they can't be healed or made stable until they can breathe", c.name), "turn");
            } else if let Some(m) = self.campaign.encounter.find_mut(cid) {
                m.breath -= 1;
            }
        }
        // alchemist's fire still burning
        if self.effects_on(cid).iter().any(|e| e.spell == FIRE) && c.hp > 0 {
            self.rng.about(format!("{}: alchemist's fire (1d4 fire)", c.name));
            let n = self.rng.roll_die(4) as i32;
            let (dealt, note) = self.deal_damage(cid, n, "fire");
            self.campaign.say("", format!("{} burns: {dealt} fire damage{note} (an action and a DC 10 Dexterity check puts it out)", c.name), "turn");
        }
        self.gazes_on(&c);
    }

    // ---- gazes ---------------------------------------------------------

    /// Look away from every gaze, or look again.
    pub fn set_averting(&mut self, cid: &str, on: bool) -> Result<String, String> {
        let c = self.campaign.encounter.find_mut(cid).ok_or("no such combatant")?;
        if on && c.surprised {
            return Err(format!("{} is surprised: no looking away yet", c.name));
        }
        c.averting = on;
        let line = if on { format!("{} averts their eyes: no gaze takes hold, and they can't see a creature whose gaze they avoid", c.name) } else { format!("{} looks up again", c.name) };
        self.touch();
        Ok(line)
    }

    pub fn pc_avert(&mut self, character: &str, on: bool) -> Result<String, String> {
        let cid = self.pc_combatant(character).ok_or("you are not in the fight")?;
        self.set_averting(&cid, on)
    }

    fn gazes_on(&mut self, c: &Combatant) {
        if !self.campaign.encounter.active || c.hp <= 0 {
            return;
        }
        let sight = self.campaign.settings.sight_matters;
        let gazers: Vec<(String, String, String, String, i32, String)> = self
            .campaign
            .encounter
            .combatants
            .iter()
            .filter(|g| g.id != c.id && !out(g) && !has(g, "blinded") && crate::optional_rules::side(g) != crate::optional_rules::side(c))
            .filter_map(|g| {
                let cr = self.creature_of(&g.id)?;
                let (name, ability, dc) = gaze_of(cr)?;
                let stone = cr.traits.iter().find(|t| t.name == name).is_some_and(|t| t.description.to_lowercase().contains("petrified"));
                Some((g.id.clone(), g.name.clone(), name, ability, dc, if stone { "petrified".to_string() } else { String::new() }))
            })
            .collect();
        for (gid, gname, name, ability, dc, worse) in gazers {
            if !self.within(&c.id, &gid, 30) || (sight && (self.cant_see(&c.id, &gid).is_some() || self.cant_see(&gid, &c.id).is_some())) || has(c, "blinded") {
                continue;
            }
            let key = format!("gaze:{gid}");
            if self.effects_on(&c.id).iter().any(|e| e.spell == key) || has(c, "petrified") {
                continue;
            }
            if c.averting {
                self.campaign.say("", format!("{} keeps their eyes off {gname}: no save against {name}", c.name), "turn");
                continue;
            }
            if worse.is_empty() {
                self.campaign.log(format!("{gname}'s {name} can be used on {} now (the DM chooses)", c.name));
                continue;
            }
            let hold = SpellOn { spell: key, name: name.clone(), by: gid.clone(), by_name: gname.clone(), conditions: vec!["restrained".into()], repeat_save: ability.clone(), dc, worse, ..Default::default() };
            // "fails the save by 5 or more: instantly petrified"
            let by5 = self.creature_of(&gid).and_then(|cr| cr.traits.iter().find(|t| t.name == name)).is_some_and(|t| t.description.to_lowercase().contains("by 5 or more"));
            let effect = crate::asks::AskEffect { combatant: c.id.clone(), source: name.clone(), kind: "save".into(), spell_on: Some(hold), by5, ..Default::default() };
            let (_, line) = self.save_against(&c.id, &ability, dc, effect);
            self.campaign.say(&gname, line, "feature");
        }
    }

    // ---- shapes --------------------------------------------------------

    /// A shapechanger takes one of its forms (empty: any, nothing is kept from it).
    pub fn set_form(&mut self, cid: &str, form: &str) -> Result<String, String> {
        let forms = self.creature_of(cid).map(forms_of).unwrap_or_default();
        let form = form.trim().to_lowercase();
        if !form.is_empty() && !forms.contains(&form) {
            return Err(format!("it has no {form} form"));
        }
        // its Armor Class in that form ("11 in humanoid form, 12 in wolf or hybrid form")
        let ac = self.creature_of(cid).and_then(|cr| if form.is_empty() { Some(cr.ac) } else { form_ac(&cr.ac_note, &form) });
        let c = self.campaign.encounter.find_mut(cid).ok_or("no such combatant")?;
        c.form = form.clone();
        let mut line = if form.is_empty() { format!("{} is in no set form", c.name) } else { format!("{} takes its {form} form", c.name) };
        if let Some(ac) = ac.filter(|a| *a != c.ac) {
            c.ac = ac;
            line.push_str(&format!(" (AC {ac})"));
        }
        self.campaign.log(line.clone());
        self.touch();
        Ok(line)
    }

    /// Its speed in the form it is in, when its stat block gives one for
    /// that form ("40 ft., climb 30 ft. in bear or hybrid form").
    pub(crate) fn form_speed(&self, c: &Combatant) -> Option<u32> {
        if c.form.is_empty() {
            return None;
        }
        let cr = self.creature_of(&c.id)?;
        let mode = if c.move_mode.is_empty() || c.move_mode == "squeeze" { "walk" } else { c.move_mode.as_str() };
        form_speeds(&cr.speed_note, &c.form).into_iter().find(|(m, _)| m == mode).map(|x| x.1)
    }

    /// An action its present form doesn't have.
    pub(crate) fn form_bars(&self, cid: &str, action: &str) -> Result<(), String> {
        let Some(c) = self.campaign.encounter.find(cid) else { return Ok(()) };
        let only = only_forms(action);
        if c.form.is_empty() || only.is_empty() || only.contains(&c.form) {
            return Ok(());
        }
        Err(format!("{} is in its {} form: {} is for its {} form", c.name, c.form, crate::creature_actions::plain(action), only.join(" or ")))
    }

    // ---- searching -----------------------------------------------------

    /// The Search action: a Wisdom (Perception) check against the Stealth
    /// of every enemy hidden from them.
    pub fn search(&mut self, cid: &str) -> Result<ActionResult, String> {
        let c = self.campaign.encounter.find(cid).cloned().ok_or("no such combatant")?;
        self.can_act(cid)?;
        let (total, line) = self.contest_roll(cid, "perception", "Search");
        let found: Vec<String> = self.campaign.encounter.combatants.iter().filter(|o| o.hidden_from.iter().any(|h| h == cid) && o.stealth <= total).map(|o| o.id.clone()).collect();
        let names: Vec<String> = found.iter().map(|f| self.who_is(f)).collect();
        for f in &found {
            if let Some(o) = self.campaign.encounter.find_mut(f) {
                o.hidden_from.retain(|h| h != cid);
            }
        }
        let text = format!("searches: {line} · {}", if names.is_empty() { "finds no one hidden".to_string() } else { format!("finds {}", names.join(", ")) });
        self.campaign.say(&c.name, text.clone(), "turn");
        self.touch();
        Ok(ActionResult { text, total, ..Default::default() })
    }

    pub fn pc_search(&mut self, character: &str) -> Result<ActionResult, String> {
        let cid = self.pc_combatant(character).ok_or("you are not in the fight")?;
        self.costing(&cid, Cost::Action, |w| w.search(&cid))
    }

    // ---- flasks --------------------------------------------------------

    /// Throw a flask of acid, alchemist's fire, holy water or oil: a ranged
    /// attack with an improvised weapon, up to 20 feet.
    pub fn pc_throw(&mut self, character: &str, item: &str, target: &str, mode: RollMode) -> Result<ActionResult, String> {
        let cid = self.pc_combatant(character).ok_or("you are not in the fight")?;
        self.costing(&cid, Cost::Action, |w| w.pc_throw_now(character, &cid, item, target, mode))
    }

    fn pc_throw_now(&mut self, character: &str, cid: &str, item: &str, target: &str, mode: RollMode) -> Result<ActionResult, String> {
        let (_, _, it) = self.stack_of(character, item)?;
        if !THROWN.contains(&it.id.as_str()) {
            return Err(format!("{} isn't thrown like that", it.name));
        }
        let sheet = self.sheet(character).ok_or("no such character")?;
        if self.campaign.encounter.find(target).is_none() {
            return Err("no such target".into());
        }
        let kind = self.kind_of(target).to_lowercase();
        let (dice, dtype) = match it.id.as_str() {
            "acid_vial" => ("2d6", "acid"),
            "holy_water" if kind.contains("fiend") || kind.contains("undead") => ("2d6", "radiant"),
            _ => ("0", ""),
        };
        let reach = Reach { normal: 20, long: 20, ..Default::default() };
        let apply = self.campaign.settings.players_apply_damage;
        let (mut r, _, _) = self.resolve_attack_with(Some(cid), &reach, &it.name, sheet.abilities.modifier("dex"), "", dice, dtype, &[], false, &Riders::default(), target, mode, &Env::new(), apply)?;
        self.use_up(character, item, 1);
        if r.hit == Some(true) {
            let tname = self.who_is(target);
            match it.id.as_str() {
                "alchemists_fire" => {
                    self.put_effect(target, SpellOn { spell: FIRE.into(), name: "Alchemist's fire".into(), by: cid.to_string(), plain: true, ..Default::default() });
                    r.text.push_str(&format!(" · {tname} burns: 1d4 fire damage at the start of each of its turns"));
                }
                "oil_flask" => {
                    self.put_effect(target, SpellOn { spell: OIL.into(), name: "Oil".into(), by: cid.to_string(), rounds_left: Some(10), plain: true, ..Default::default() });
                    r.text.push_str(&format!(" · {tname} is covered in oil: 5 more fire damage the next time fire hurts it"));
                }
                "holy_water" if dtype.is_empty() => r.text.push_str(" · it only gets wet"),
                _ => {}
            }
        }
        self.campaign.say(&sheet.name, r.text.clone(), "attack");
        self.touch();
        Ok(r)
    }

    /// Put out alchemist's fire: an action and a DC 10 Dexterity check.
    pub fn douse(&mut self, cid: &str) -> Result<ActionResult, String> {
        let c = self.campaign.encounter.find(cid).cloned().ok_or("no such combatant")?;
        let e = self.effects_on(cid).into_iter().find(|e| e.spell == FIRE).ok_or("nothing is burning")?;
        self.can_act(cid)?;
        let bonus = self.ability_mod_of(cid, "dex");
        self.rng.about(format!("{}: putting out the flames (Dexterity check, DC 10)", c.name));
        let (d, shown) = self.dice_of(cid, |w| w.d20_mode(RollMode::Normal));
        let total = d + bonus;
        let ok = total >= 10;
        if ok {
            self.end_effect_quietly(e.id);
        }
        let text = format!("beats at the flames: Dexterity {shown} {} = {total} against DC 10: {}", crate::expr::fmt_bonus(i64::from(bonus)), if ok { "the fire is out" } else { "still burning" });
        self.campaign.say(&c.name, text.clone(), "turn");
        self.touch();
        Ok(ActionResult { text, hit: Some(ok), total: total as i64, ..Default::default() })
    }

    pub fn pc_douse(&mut self, character: &str) -> Result<ActionResult, String> {
        let cid = self.pc_combatant(character).ok_or("you are not in the fight")?;
        self.costing(&cid, Cost::Action, |w| w.douse(&cid))
    }

    // ---- food and water ------------------------------------------------

    /// A day's food and water for a character: `full`, `half` or `none` of
    /// each. Thirst and hunger bring exhaustion. The line for the table.
    pub fn day_of_fare(&mut self, character: &str, food: &str, water: &str) -> Result<String, String> {
        let sheet = self.sheet(character).ok_or("no such character")?;
        let name = sheet.name.clone();
        if sheet.features.iter().any(|f| f.name == "Timeless Body" && f.description.to_lowercase().contains("food")) {
            return Ok(format!("{name} needs no food or water (Timeless Body)"));
        }
        let con = sheet.abilities.modifier("con");
        let mut lines = Vec::new();
        let mut gain = 0;
        let tired = self.campaign.character(character).map(|c| c.exhaustion).unwrap_or(0);
        match water {
            "none" => {
                gain += if tired > 0 { 2 } else { 1 };
                lines.push("no water".to_string());
            }
            "half" => {
                let bonus = sheet.saves.iter().find(|s| s.key == "con").map(|s| s.bonus).unwrap_or(con);
                self.rng.about(format!("{name}: half the water of a day (Constitution save, DC 15)"));
                let d = self.rng.roll_die(20) as i32;
                if d + bonus < 15 {
                    gain += if tired > 0 { 2 } else { 1 };
                    lines.push(format!("half the water, Constitution save {d} {} = {} against DC 15: failed", crate::expr::fmt_bonus(i64::from(bonus)), d + bonus));
                } else {
                    lines.push(format!("half the water, Constitution save {} against DC 15: made", d + bonus));
                }
            }
            _ => {}
        }
        // days without food, counted in halves
        let ch = self.campaign.character_mut(character).ok_or("no such character")?;
        match food {
            "none" => ch.unfed += 2,
            "half" => ch.unfed += 1,
            _ => ch.unfed = 0,
        }
        let limit = (3 + con).max(1) as u32 * 2;
        if food != "full" && ch.unfed > limit {
            gain += 1;
            lines.push(format!("{} days without enough food (they can go {})", ch.unfed.div_ceil(2), limit / 2));
        } else if food != "full" {
            lines.push(format!("day {} of {} without enough food", ch.unfed.div_ceil(2), limit / 2));
        }
        if gain > 0 {
            ch.exhaustion = (ch.exhaustion + gain).min(6);
            lines.push(format!("exhaustion {}", ch.exhaustion));
        }
        let line = if lines.is_empty() { format!("{name} eats and drinks their fill") } else { format!("{name}: {}", lines.join(" · ")) };
        self.campaign.say("", line.clone(), "turn");
        self.sync_combatant_from_pc(character);
        self.touch();
        Ok(line)
    }

    // ---- mounts --------------------------------------------------------

    /// Those riding a combatant.
    pub fn riders_of(&self, mount: &str) -> Vec<String> {
        self.campaign.encounter.combatants.iter().filter(|c| c.riding == mount).map(|c| c.id.clone()).collect()
    }

    /// Half their speed, for getting on or off a mount on their own turn.
    fn mount_cost(&mut self, rider: &str) -> Result<(), String> {
        let e = &self.campaign.encounter;
        if !e.active || e.current().is_none_or(|c| c.id != rider) {
            return Ok(());
        }
        let half = self.speed_of(rider) / 2;
        if self.move_budget(rider).unwrap_or(0) < half {
            return Err(format!("that takes half your speed ({half} ft), and you have less left"));
        }
        if let Some(c) = self.campaign.encounter.find_mut(rider) {
            c.moved += half;
        }
        Ok(())
    }

    /// Get on a creature within 5 feet that is at least one size larger.
    /// Whether it is willing is the table's call.
    pub fn mount(&mut self, rider: &str, mount: &str) -> Result<String, String> {
        let (r, m) = match (self.campaign.encounter.find(rider), self.campaign.encounter.find(mount)) {
            (Some(r), Some(m)) => (r.clone(), m.clone()),
            _ => return Err("no such combatant".into()),
        };
        if !r.riding.is_empty() {
            return Err(format!("{} is mounted already", r.name));
        }
        if !self.riders_of(mount).is_empty() || !m.riding.is_empty() {
            return Err(format!("{} can't take a rider now", m.name));
        }
        if crate::grapple::size_rank(&m.size) <= crate::grapple::size_rank(&r.size) {
            return Err(format!("{} is too small to carry {}: a mount is at least one size larger", m.name, r.name));
        }
        // willing: the table's call (the DM can take the rider off again)
        if out(&m) {
            return Err(format!("{} can't carry anyone now", m.name));
        }
        if !self.within(rider, mount, 5) {
            return Err(format!("{} is out of reach: within 5 feet", m.name));
        }
        self.mount_cost(rider)?;
        if let Some(c) = self.campaign.encounter.find_mut(rider) {
            c.riding = mount.to_string();
            c.pos = m.pos;
        }
        let line = format!("{} mounts {}: it moves on their turn, and can only Dash, Disengage or Dodge", r.name, m.name);
        self.campaign.say("", line.clone(), "turn");
        self.touch();
        Ok(line)
    }

    /// Get off, for half their speed.
    pub fn dismount(&mut self, rider: &str) -> Result<String, String> {
        let r = self.campaign.encounter.find(rider).cloned().ok_or("no such combatant")?;
        if r.riding.is_empty() {
            return Err(format!("{} isn't mounted", r.name));
        }
        self.mount_cost(rider)?;
        let m = self.who_is(&r.riding);
        if let Some(c) = self.campaign.encounter.find_mut(rider) {
            c.riding.clear();
        }
        let line = format!("{} gets off {m}", r.name);
        self.campaign.say("", line.clone(), "turn");
        self.touch();
        Ok(line)
    }

    pub fn pc_mount(&mut self, character: &str, mount: &str) -> Result<String, String> {
        let cid = self.pc_combatant(character).ok_or("you are not in the fight")?;
        if mount.trim().is_empty() {
            self.dismount(&cid)
        } else {
            self.mount(&cid, mount.trim())
        }
    }

    /// A ridden mount's one action on its rider's turn: Dash, Disengage or Dodge.
    pub fn mount_acts(&mut self, rider: &str, action: &str) -> Result<String, String> {
        let mount = self.campaign.encounter.find(rider).map(|c| c.riding.clone()).filter(|m| !m.is_empty()).ok_or("you aren't mounted")?;
        let m = self.campaign.encounter.find(&mount).cloned().ok_or("no such mount")?;
        if m.own_mind {
            return Err(format!("{} acts on its own, on its own turn", m.name));
        }
        if m.action_used {
            return Err(format!("{} has acted this turn", m.name));
        }
        let line = match action {
            "dash" => {
                if let Some(c) = self.campaign.encounter.find_mut(&mount) {
                    c.dashed = true;
                }
                format!("{} dashes", m.name)
            }
            "disengage" => {
                if let Some(c) = self.campaign.encounter.find_mut(&mount) {
                    c.disengaged = true;
                }
                format!("{} disengages: its movement provokes no opportunity attacks this turn", m.name)
            }
            "dodge" => {
                self.mark(&mount, "dodging", true);
                format!("{} dodges", m.name)
            }
            _ => return Err("a ridden mount can only Dash, Disengage or Dodge".into()),
        };
        if let Some(c) = self.campaign.encounter.find_mut(&mount) {
            c.action_used = true;
        }
        self.campaign.say("", line.clone(), "turn");
        self.touch();
        Ok(line)
    }

    pub fn pc_mount_acts(&mut self, character: &str, action: &str) -> Result<String, String> {
        let cid = self.pc_combatant(character).ok_or("you are not in the fight")?;
        self.my_turn(character)?;
        self.mount_acts(&cid, action)
    }

    /// A rider moves: their mount walks, at its speed, on the rider's turn.
    pub(crate) fn ride(&mut self, rider: &str, mount: &str, to: crate::grid::Pos) -> Result<u32, String> {
        let fps = self.campaign.map.feet_per_square.max(1);
        let in_fight = self.campaign.encounter.active;
        if in_fight && self.campaign.encounter.current().is_none_or(|c| c.id != rider) {
            return Err("wait for your turn".into());
        }
        if let Some(m) = self.campaign.encounter.find(mount).filter(|m| m.own_mind) {
            return Err(format!("{} acts on its own: it moves on its own turn, and carries you along", m.name));
        }
        let budget = if in_fight { self.mount_budget(mount) } else { self.speed_of(mount) * 4 };
        if budget < fps {
            return Err("your mount has no movement left this turn (its Dash gives more)".into());
        }
        let cost = self.move_cost(mount);
        let feet = self.move_token(mount, to, true, budget / fps / cost)?;
        if in_fight {
            if let Some(c) = self.campaign.encounter.find_mut(mount) {
                c.moved += feet * cost;
            }
        }
        Ok(feet)
    }

    /// Feet a ridden mount can still move on its rider's turn.
    pub fn mount_budget(&self, mount: &str) -> u32 {
        let Some(m) = self.campaign.encounter.find(mount) else { return 0 };
        (self.speed_of(mount) * if m.dashed { 2 } else { 1 }).saturating_sub(m.moved)
    }

    /// Someone is knocked prone: a mount's rider comes off (on their feet
    /// with a reaction, else prone beside it), and a rider must make a DC
    /// 10 Dexterity save or fall off.
    pub(crate) fn unseat(&mut self, cid: &str) {
        for r in self.riders_of(cid) {
            let Some(c) = self.campaign.encounter.find(&r).cloned() else { continue };
            let mount = self.who_is(cid);
            let quick = !c.reaction_used && !out(&c);
            let fighting = self.campaign.encounter.active;
            if let Some(m) = self.campaign.encounter.find_mut(&r) {
                m.riding.clear();
                m.reaction_used |= quick && fighting;
            }
            if quick {
                self.campaign.say("", format!("{mount} goes down: {} lands on their feet (their reaction)", c.name), "turn");
            } else {
                self.mark(&r, "prone", true);
                self.campaign.say("", format!("{mount} goes down: {} falls prone beside it", c.name), "turn");
            }
        }
        let Some(c) = self.campaign.encounter.find(cid).cloned().filter(|c| !c.riding.is_empty()) else { return };
        let bonus = self.save_bonus(cid, "dex");
        self.rng.about(format!("{}: staying in the saddle (Dexterity save, DC 10)", c.name));
        let d = self.rng.roll_die(20) as i32;
        if d + bonus < 10 {
            if let Some(m) = self.campaign.encounter.find_mut(cid) {
                m.riding.clear();
            }
            self.campaign.say("", format!("{} is knocked prone and falls off their mount (Dexterity save {})", c.name, d + bonus), "turn");
        } else {
            self.campaign.say("", format!("{} is knocked prone but stays mounted (Dexterity save {})", c.name, d + bonus), "turn");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forms_come_from_the_action_names() {
        assert_eq!(only_forms("Bite (Wolf or Hybrid Form Only)"), vec!["wolf", "hybrid"]);
        assert_eq!(only_forms("Multiattack (Humanoid or Hybrid Form Only)"), vec!["humanoid", "hybrid"]);
        assert!(only_forms("Bite").is_empty());
    }
}

impl World {
    /// For the DM and for tests: is every foot dearer the way it moves now?
    pub fn slow_mode_of(&self, cid: &str) -> bool {
        self.slow_mode(cid)
    }

    /// Gag a combatant, or let them speak again: no verbal components.
    pub fn mark_silenced(&mut self, cid: &str, on: bool) {
        self.mark(cid, "silenced", on);
        self.touch();
    }

    /// How far the next move can go as one long jump: the Strength score in
    /// feet after a 10-foot run this turn, half that from a standing start.
    pub fn jump_feet(&self, cid: &str) -> u32 {
        let Some(c) = self.campaign.encounter.find(cid) else { return 0 };
        let long = match &c.kind {
            CombatantKind::Pc { id } => self.sheet(id).map(|s| jumps(&s).0).unwrap_or(10),
            CombatantKind::Creature { template } => self.library.creatures.get(template).map(|cr| cr.abilities.get("str").unwrap_or(10).max(0) as u32).unwrap_or(10),
            CombatantKind::Custom => 10,
        };
        let run = !self.campaign.encounter.active || c.moved >= 10;
        if run { long } else { long / 2 }
    }

    /// A jump has landed: back on their feet, or not. On difficult terrain
    /// it takes a DC 10 Dexterity (Acrobatics) check to stay standing.
    pub(crate) fn landed(&mut self, cid: &str) {
        let Some(c) = self.campaign.encounter.find_mut(cid) else { return };
        c.move_mode.clear();
        let (name, pos) = (c.name.clone(), c.pos);
        let rough = pos.is_some_and(|p| self.slow_ground(cid).contains_key(&p));
        if !rough {
            self.campaign.say("", format!("{name} jumps and lands on their feet"), "turn");
            return;
        }
        let (total, line) = self.contest_roll(cid, "acrobatics", "Landing on difficult terrain (DC 10)");
        if total >= 10 {
            self.campaign.say("", format!("{name} lands on difficult terrain and keeps their feet: {line}"), "turn");
        } else {
            self.add_condition(cid, "prone");
            self.campaign.say("", format!("{name} lands on difficult terrain and falls prone: {line}"), "turn");
        }
    }

    /// A mount that acts on its own keeps its turn in the order (an
    /// intelligent one, or one its rider lets have its head).
    pub fn set_own_mind(&mut self, cid: &str, on: bool) -> Result<String, String> {
        let c = self.campaign.encounter.find_mut(cid).ok_or("no such combatant")?;
        c.own_mind = on;
        let line = if on { format!("{} acts on its own: it keeps its turn, and its rider doesn't steer it", c.name) } else { format!("{} is controlled by its rider: it moves on their turn, and can only Dash, Disengage or Dodge", c.name) };
        self.campaign.log(line.clone());
        self.touch();
        Ok(line)
    }

    /// The turn of a mount its rider controls is the rider's: passed over.
    pub(crate) fn skip_ridden(&mut self) {
        let e = &self.campaign.encounter;
        let Some(c) = e.current().filter(|c| e.active && !c.own_mind && c.riding.is_empty()) else { return };
        let riders = self.riders_of(&c.id);
        let Some(rider) = riders.iter().filter_map(|r| self.campaign.encounter.find(r)).find(|r| !out(r)) else { return };
        self.campaign.log(format!("{} is ridden by {}: it moves and acts on their turn", c.name, rider.name));
        self.next_turn();
    }

    /// Someone goes prone: a mount's rider comes off, a rider may fall
    /// from the saddle, and one in the air falls.
    pub(crate) fn went_prone(&mut self, cid: &str) {
        self.unseat(cid);
        let Some(c) = self.campaign.encounter.find(cid).cloned().filter(|c| c.move_mode == "fly") else { return };
        // held up by magic, or hovering: it stays in the air
        let hovers = self.creature_of(cid).is_some_and(|cr| cr.speed_note.to_lowercase().contains("hover") || cr.speed.contains_key("hover")) || self.effects_on(cid).iter().any(|e| e.spell == "fly" || e.spell == "levitate");
        if hovers {
            return;
        }
        if let Some(m) = self.campaign.encounter.find_mut(cid) {
            m.move_mode.clear();
        }
        self.campaign.say("", format!("{} is knocked prone in the air: it falls (Fall, with the height, deals the damage)", c.name), "turn");
    }

    /// Use an Object: the action (a thief's bonus action with Fast Hands)
    /// for a lever, a door, a thing with no button of its own.
    pub fn pc_use_object(&mut self, character: &str) -> Result<ActionResult, String> {
        let cid = self.pc_combatant(character).ok_or("you are not in the fight")?;
        let cost = self.budget_object(&cid, character);
        self.costing(&cid, cost, |w| w.use_object(&cid, cost == Cost::Bonus))
    }

    /// The same for anyone (the DM's button): what they do with it is said at the table.
    pub fn use_object(&mut self, cid: &str, quick: bool) -> Result<ActionResult, String> {
        self.can_act(cid)?;
        let name = self.who_is(cid);
        let text = if quick { "uses an object (Fast Hands: a bonus action)".to_string() } else { "uses an object (their action)".to_string() };
        self.campaign.say(&name, text.clone(), "turn");
        self.touch();
        Ok(ActionResult { text, ..Default::default() })
    }

    /// Knock a combatant prone or stand them up, without the rules of a fall.
    pub fn mark_prone(&mut self, cid: &str, on: bool) {
        self.mark(cid, "prone", on);
        self.touch();
    }
}

/// The forms named at the end of a note: "in wolf or hybrid form".
fn note_forms(part: &str) -> Vec<String> {
    let lower = part.to_lowercase();
    let Some(end) = lower.rfind(" form") else { return Vec::new() };
    let Some(start) = lower[..end].rfind(" in ") else { return Vec::new() };
    lower[start + 4..end].replace(" and ", " or ").replace(',', " or ").split(" or ").map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
}

/// An Armor Class note read for one form: "11 in humanoid form, 12
/// (natural armor) in wolf or hybrid form".
pub fn form_ac(note: &str, form: &str) -> Option<i32> {
    note.split(", ").filter(|p| note_forms(p).iter().any(|f| f == form)).find_map(|p| p.trim().split(|c: char| !c.is_ascii_digit()).next()?.parse().ok())
}

/// A speed note read for one form: "40 ft., climb 30 ft. in bear or
/// hybrid form" gives walk 40 and climb 30 in those forms.
pub fn form_speeds(note: &str, form: &str) -> Vec<(String, u32)> {
    if !note_forms(note).iter().any(|f| f == form) {
        return Vec::new();
    }
    let lower = note.to_lowercase();
    let body = lower.rfind(" in ").map(|i| &lower[..i]).unwrap_or(&lower);
    body.split(',')
        .filter_map(|p| {
            let mut words = p.split_whitespace();
            let first = words.next()?;
            match first.parse::<u32>() {
                Ok(n) => Some(("walk".to_string(), n)),
                Err(_) => words.next()?.parse::<u32>().ok().map(|n| (first.to_string(), n)),
            }
        })
        .collect()
}
