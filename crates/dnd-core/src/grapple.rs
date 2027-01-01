//! Grapple and Shove, the 2014 SRD's special melee attacks: an Athletics
//! check against the target's Athletics or Acrobatics (its choice: the
//! better one). Escaping a grapple, letting go, dragging what is held;
//! standing up from prone and crawling; and a frightened creature's steps.
//! A player's character rolls their own check, the DM's app a creature's.

use crate::asks::AskEffect;
use crate::grid::{self, Pos};
use crate::model::CombatantKind;
use crate::play::ActionResult;
use crate::World;

const SIZES: [&str; 6] = ["tiny", "small", "medium", "large", "huge", "gargantuan"];

/// Tiny 0 up to Gargantuan 5 (Medium when unknown).
pub fn size_rank(size: &str) -> usize {
    SIZES.iter().position(|s| size.trim().eq_ignore_ascii_case(s)).unwrap_or(2)
}

/// "athletics" → "Athletics".
fn cap(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// What a contest is for, in words.
fn what(how: &str) -> &'static str {
    match how {
        "grapple" => "Grapple",
        "hold" => "Escape",
        _ => "Shove",
    }
}

impl World {
    /// A combatant's Athletics or Acrobatics bonus.
    pub(crate) fn contest_bonus(&self, cid: &str, skill: &str) -> i32 {
        match self.campaign.encounter.find(cid).map(|c| &c.kind) {
            Some(CombatantKind::Pc { id }) => self.sheet(id).and_then(|s| s.skills.iter().find(|x| x.key == skill).map(|x| x.bonus)).unwrap_or(0),
            Some(CombatantKind::Creature { template }) => self.library.creatures.get(template).map_or(0, |cr| self.creature_skill(cr, skill)),
            _ => 0,
        }
    }

    /// The better of a combatant's Athletics and Acrobatics.
    fn better_skill(&self, cid: &str) -> (&'static str, i32) {
        let (a, b) = (self.contest_bonus(cid, "athletics"), self.contest_bonus(cid, "acrobatics"));
        if b > a {
            ("acrobatics", b)
        } else {
            ("athletics", a)
        }
    }

    /// A check rolled here (a player's dice when they roll their own):
    /// conditions and exhaustion weigh on it. Its total and a line.
    pub(crate) fn contest_roll(&mut self, cid: &str, skill: &str, why: &str) -> (i64, String) {
        let bonus = self.contest_bonus(cid, skill);
        let roll = format!("skill:{skill}");
        let o = self.combatant_odds(cid, &crate::odds::Call { roll: &roll, known: true, ..Default::default() });
        let name = self.who_is(cid);
        self.rng.about(format!("{why}: {name}'s {} check", cap(skill)));
        let (d, dtext) = self.dice_of(cid, |w| w.d20_mode(o.mode));
        let total = i64::from(d + bonus);
        let why = if o.why.is_empty() { String::new() } else { format!("; {}", o.why.join(", ")) };
        (total, format!("{name}'s {} {dtext} {} = {total}{why}", cap(skill), crate::expr::fmt_bonus(i64::from(bonus))))
    }

    /// Put a condition on a combatant (and the character it stands for), or take it off.
    pub(crate) fn mark(&mut self, cid: &str, condition: &str, on: bool) {
        let pc = self.pc_of(cid);
        if let Some(c) = self.campaign.encounter.find_mut(cid) {
            c.conditions.retain(|x| x != condition);
            if on {
                c.conditions.push(condition.into());
            }
        }
        if let Some(ch) = pc.and_then(|p| self.campaign.character_mut(&p)) {
            ch.conditions.retain(|x| x != condition);
            if on {
                ch.conditions.push(condition.into());
            }
        }
    }

    /// Grapple (`how` = `grapple`) or Shove (`prone` or `push`): one of the
    /// attacker's attacks, against a creature within 5 feet and no more than
    /// one size larger.
    pub fn grapple(&mut self, attacker: &str, target: &str, how: &str) -> Result<ActionResult, String> {
        if !matches!(how, "grapple" | "prone" | "push") {
            return Err("grapple, or shove it prone or away?".into());
        }
        let e = &self.campaign.encounter;
        let a = e.find(attacker).cloned().ok_or("no such combatant")?;
        let t = e.find(target).cloned().ok_or("no such target")?;
        if attacker == target {
            return Err("not yourself".into());
        }
        self.can_act(attacker)?;
        if !self.within(attacker, target, 5) {
            return Err(format!("{} is out of reach: grapple and shove are against a creature within 5 feet", t.name));
        }
        if size_rank(&t.size) > size_rank(&a.size) + 1 {
            return Err(format!("{} is too big: no more than one size larger than you", t.name));
        }
        if how == "grapple" && t.grappled_by == attacker {
            return Err(format!("you already hold {}", t.name));
        }
        let word = what(how);
        let (total, line) = self.contest_roll(attacker, "athletics", word);
        // it takes one of their attacks
        if self.campaign.encounter.active {
            if let Some(c) = self.campaign.encounter.find_mut(attacker) {
                c.attacks_made += 1;
            }
        }
        let (skill, _) = self.better_skill(target);
        let mut text = format!("{word}: {line}");
        // a character answers with their own roll: it lands when they make it
        if let Some(pc) = self.roller(target) {
            let roll = format!("skill:{skill}");
            let call = crate::odds::Call { roll: &roll, known: true, ..Default::default() };
            let effect = AskEffect { combatant: target.into(), source: format!("{}'s {word}", a.name), kind: "contest".into(), by: attacker.into(), choice: how.into(), ..Default::default() };
            if self.ask_for(&pc, &roll, Some(total as i32), &call, effect).is_some() {
                text.push_str(&format!(" · waiting for {}'s {} check", t.name, cap(skill)));
                self.campaign.say(&a.name, text.clone(), "attack");
                self.touch();
                return Ok(ActionResult { text, total, ..Default::default() });
            }
        }
        let (theirs, their_line) = self.contest_roll(target, skill, word);
        text.push_str(&format!(" against {their_line}"));
        // a tie leaves things as they were
        let won = total > theirs;
        text.push_str(&self.contest_lands(attacker, target, how, won));
        self.campaign.say(&a.name, text.clone(), "attack");
        self.touch();
        Ok(ActionResult { text, total, hit: Some(won), ..Default::default() })
    }

    /// What a won (or lost) Grapple or Shove does. A line for the table.
    fn contest_lands(&mut self, attacker: &str, target: &str, how: &str, won: bool) -> String {
        let tname = self.who_is(target);
        if !won {
            return format!(" · {tname} resists");
        }
        match how {
            "grapple" => {
                if let Some(c) = self.campaign.encounter.find_mut(target) {
                    c.grappled_by = attacker.into();
                }
                self.mark(target, "grappled", true);
                format!(" · {tname} is grappled")
            }
            "prone" => {
                self.mark(target, "prone", true);
                self.went_prone(target);
                format!(" · {tname} is knocked prone")
            }
            _ => match self.push_any(attacker, target, 5, true) {
                0 => format!(" · {tname} can't be pushed further that way"),
                n => format!(" · {tname} is pushed {n} ft away"),
            },
        }
    }

    /// A character's roll in a contest has come in: `made` when it held its
    /// own (a tie included).
    pub(crate) fn contest_answered(&mut self, e: &AskEffect, made: bool, total: i64) -> String {
        let name = self.who_is(&e.combatant);
        if e.choice == "hold" {
            // the grappler (`combatant`) against the one escaping (`by`)
            if made {
                format!("{name} keeps hold of {} ({total})", self.who_is(&e.by))
            } else {
                self.let_go_of(&e.by);
                format!("{} escapes {name}'s grapple ({name} rolled {total})", self.who_is(&e.by))
            }
        } else {
            let line = self.contest_lands(&e.by, &e.combatant, &e.choice, !made);
            format!("{name} rolls {total} against {}{line}", e.source)
        }
    }

    /// Escape a grapple, with an action: the better of Athletics and
    /// Acrobatics against the grappler's Athletics. Without a known
    /// grappler (a monster's bite that grapples) the roll goes to the DM.
    pub fn escape_grapple(&mut self, cid: &str) -> Result<ActionResult, String> {
        let c = self.campaign.encounter.find(cid).cloned().ok_or("no such combatant")?;
        if !c.conditions.iter().any(|x| x == "grappled") {
            return Err(format!("{} isn't grappled", c.name));
        }
        // held by an effect that gives its own check (walls that grasp, tentacles)
        if let Some(e) = self.effects_on(cid).into_iter().find(|e| !e.free_by.is_empty() && e.conditions.iter().any(|x| x == "grappled")) {
            return self.break_free(cid, e.id);
        }
        self.can_act(cid)?;
        let (skill, _) = self.better_skill(cid);
        let (total, line) = self.contest_roll(cid, skill, "Escape");
        let grappler = c.grappled_by.clone();
        let mut text = format!("tries to escape: {line}");
        if grappler.is_empty() || self.campaign.encounter.find(&grappler).is_none() {
            text.push_str(" · the DM judges it (the escape DC is in what grappled them)");
            self.campaign.say(&c.name, text.clone(), "attack");
            self.touch();
            return Ok(ActionResult { text, total, ..Default::default() });
        }
        let gname = self.who_is(&grappler);
        // a stat block's own escape DC (a crocodile's bite): a check against it
        if c.escape_dc > 0 {
            let free = total >= c.escape_dc as i64;
            text.push_str(&format!(" against escape DC {}", c.escape_dc));
            if free {
                self.let_go_of(cid);
                text.push_str(&format!(" · {} breaks free", c.name));
            } else {
                text.push_str(&format!(" · {gname} keeps hold"));
            }
            self.campaign.say(&c.name, text.clone(), "attack");
            self.touch();
            return Ok(ActionResult { text, total, hit: Some(free), ..Default::default() });
        }
        // a character holding on rolls their own Athletics
        if let Some(pc) = self.roller(&grappler) {
            let call = crate::odds::Call { roll: "skill:athletics", known: true, ..Default::default() };
            let effect = AskEffect { combatant: grappler.clone(), source: format!("{}'s escape", c.name), kind: "contest".into(), by: cid.into(), choice: "hold".into(), ..Default::default() };
            if self.ask_for(&pc, "skill:athletics", Some(total as i32), &call, effect).is_some() {
                text.push_str(&format!(" · waiting for {gname}'s Athletics check"));
                self.campaign.say(&c.name, text.clone(), "attack");
                self.touch();
                return Ok(ActionResult { text, total, ..Default::default() });
            }
        }
        let (theirs, their_line) = self.contest_roll(&grappler, "athletics", "Escape");
        text.push_str(&format!(" against {their_line}"));
        let free = total > theirs;
        if free {
            self.let_go_of(cid);
            text.push_str(&format!(" · {} breaks free", c.name));
        } else {
            text.push_str(&format!(" · {gname} keeps hold"));
        }
        self.campaign.say(&c.name, text.clone(), "attack");
        self.touch();
        Ok(ActionResult { text, total, hit: Some(free), ..Default::default() })
    }

    /// The grapple on this combatant ends.
    fn let_go_of(&mut self, cid: &str) {
        let had = self.campaign.encounter.find_mut(cid).map(|c| std::mem::take(&mut c.grappled_by)).unwrap_or_default();
        if !had.is_empty() {
            self.mark(cid, "grappled", false);
            let restrained = self.campaign.encounter.find_mut(cid).is_some_and(|c| {
                c.escape_dc = 0;
                std::mem::take(&mut c.grapple_restrains)
            });
            if restrained {
                self.mark(cid, "restrained", false);
            }
        }
    }

    /// The grapple on this combatant ends (it is swallowed, or freed).
    pub(crate) fn end_grapple_on(&mut self, cid: &str) {
        self.let_go_of(cid);
    }

    /// Let go of whoever this combatant holds. A line, or an error when
    /// they hold no one.
    pub fn release_grapple(&mut self, grappler: &str) -> Result<String, String> {
        let held: Vec<String> = self.campaign.encounter.combatants.iter().filter(|c| c.grappled_by == grappler).map(|c| c.id.clone()).collect();
        if held.is_empty() {
            return Err("you aren't holding anyone".into());
        }
        let names: Vec<String> = held.iter().map(|h| self.who_is(h)).collect();
        for h in &held {
            self.let_go_of(h);
        }
        let line = format!("lets go of {}", names.join(", "));
        let name = self.who_is(grappler);
        self.campaign.say(&name, line.clone(), "turn");
        self.touch();
        Ok(line)
    }

    /// Grapples that can't hold: the grappler gone, down, incapacitated or
    /// out of reach. Runs with every change.
    pub(crate) fn settle_grapples(&mut self) {
        let lost: Vec<String> = self
            .campaign
            .encounter
            .combatants
            .iter()
            .filter(|c| !c.grappled_by.is_empty())
            .filter(|c| self.campaign.encounter.find(&c.grappled_by).is_none() || self.can_act(&c.grappled_by).is_err() || (c.escape_dc == 0 && !self.within(&c.grappled_by, &c.id, 5)))
            .map(|c| c.id.clone())
            .collect();
        for id in lost {
            self.let_go_of(&id);
        }
    }

    /// Whom this combatant holds.
    pub fn holding(&self, grappler: &str) -> Vec<String> {
        self.campaign.encounter.combatants.iter().filter(|c| c.grappled_by == grappler).map(|c| c.id.clone()).collect()
    }

    /// Stand up from prone: half its speed, on its turn in a fight.
    pub fn stand_up(&mut self, cid: &str) -> Result<String, String> {
        let c = self.campaign.encounter.find(cid).cloned().ok_or("no such combatant")?;
        if !c.conditions.iter().any(|x| x == "prone") {
            return Err(format!("{} isn't prone", c.name));
        }
        self.can_act(cid)?;
        let speed = self.speed_of(cid);
        if speed == 0 {
            return Err("you can't stand up with a speed of 0".into());
        }
        let cost = speed / 2;
        if let Some(left) = self.move_budget(cid).filter(|_| self.campaign.settings.enforce_range) {
            if left < cost {
                return Err(format!("standing up takes half your speed ({cost} ft); you have {left} ft left"));
            }
        }
        if self.campaign.encounter.active && self.campaign.encounter.current().is_some_and(|x| x.id == cid) {
            if let Some(m) = self.campaign.encounter.find_mut(cid) {
                m.moved += cost;
            }
        }
        self.mark(cid, "prone", false);
        self.campaign.say(&c.name, format!("stands up ({cost} ft of movement)"), "turn");
        self.touch();
        Ok(format!("{} stands up", c.name))
    }

    /// Each foot moved costs this many: crawling while prone one more,
    /// dragging someone grappled one more.
    pub(crate) fn move_cost(&self, cid: &str) -> u32 {
        let prone = self.campaign.encounter.find(cid).is_some_and(|c| c.conditions.iter().any(|x| x == "prone"));
        1 + u32::from(prone) + u32::from(!self.holding(cid).is_empty()) + u32::from(self.slow_mode(cid))
    }

    /// Whether what frightens a combatant is in its line of sight; yes when
    /// the table doesn't know what that is (a condition the DM set).
    pub(crate) fn fear_in_sight(&self, cid: &str) -> bool {
        let by: Vec<String> = self.effects_on(cid).into_iter().filter(|e| e.conditions.iter().any(|k| k == "frightened")).map(|e| e.by).filter(|b| b != cid && self.campaign.encounter.find(b).is_some()).collect();
        by.is_empty() || by.iter().any(|b| self.sees_clearly(cid, b))
    }

    /// A frightened combatant may not end a move closer to what frightens
    /// it, when the table knows what that is (a spell's or feature's hold).
    pub(crate) fn fear_allows(&self, cid: &str, from: Pos, to: Pos) -> Result<(), String> {
        let Some(c) = self.campaign.encounter.find(cid) else { return Ok(()) };
        if !c.conditions.iter().any(|x| x == "frightened") {
            return Ok(());
        }
        let rules = &self.library.rules;
        let side = rules.size_squares(&c.size).max(1);
        let rule = self.campaign.settings.distance_rule;
        for e in self.effects_on(cid).into_iter().filter(|e| e.conditions.iter().any(|k| k == "frightened")) {
            let Some(src) = self.campaign.encounter.find(&e.by).filter(|s| s.id != cid) else { continue };
            let Some(sp) = src.pos else { continue };
            let theirs = grid::footprint(sp, rules.size_squares(&src.size).max(1));
            let d = |p: Pos| grid::footprint_distance(&grid::footprint(p, side), &theirs, rule);
            if d(to) < d(from) - 0.01 {
                return Err(format!("frightened of {}: you can't move closer to it", src.name));
            }
        }
        Ok(())
    }

    /// A player's Grapple or Shove, on their turn.
    pub fn pc_grapple(&mut self, character: &str, target: &str, how: &str) -> Result<ActionResult, String> {
        let cid = self.my_turn_if_fighting(character)?.filter(|_| self.campaign.encounter.active).ok_or("grapple and shove are for your turn in a fight")?;
        // it takes the place of one attack of the Attack action
        let made = self.campaign.encounter.find(&cid).map_or(0, |c| c.attacks_made);
        if self.counts_actions(&cid) && made > 0 {
            let n = self.sheet(character).map_or(1, |s| s.attacks_per_action.max(1));
            if made >= n {
                return Err(format!("no attacks left this turn: the Attack action gives you {n}"));
            }
            return self.grapple(&cid, target, how);
        }
        self.costing(&cid.clone(), crate::turn_budget::Cost::Action, |w| w.grapple(&cid, target, how))
    }

    /// A player escapes a grapple, on their turn.
    pub fn pc_escape(&mut self, character: &str) -> Result<ActionResult, String> {
        let cid = self.my_turn_if_fighting(character)?.ok_or("you are not in the fight")?;
        self.costing(&cid.clone(), crate::turn_budget::Cost::Action, |w| w.escape_grapple(&cid))
    }

    /// A player lets go of whoever they hold, at any time.
    pub fn pc_release(&mut self, character: &str) -> Result<String, String> {
        let cid = self.pc_combatant(character).ok_or("you are not in the fight")?;
        self.release_grapple(&cid)
    }

    /// A player stands up, on their turn.
    pub fn pc_stand_up(&mut self, character: &str) -> Result<String, String> {
        let cid = self.my_turn_if_fighting(character)?.ok_or("you are not in the fight")?;
        self.stand_up(&cid)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn sizes_go_up() {
        assert!(super::size_rank("Large") == super::size_rank("medium") + 1);
        assert_eq!(super::size_rank("Gargantuan"), 5);
        assert_eq!(super::size_rank(""), 2);
    }
}
