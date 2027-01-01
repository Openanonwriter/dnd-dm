//! Swallowed whole, and thrown: what a stat block's Swallow and Fling say.
//! The one inside is blinded and restrained, takes acid at the start of each
//! of the swallower's turns, and comes out when the swallower fails a save
//! after enough damage from inside on one turn, or dies.

use crate::asks::AskEffect;
use crate::creature_actions::{damage_in, plain, tidy, Way};
use crate::model::{Creature, Feature};
use crate::play::ActionResult;
use crate::World;

/// What a creature's words say of swallowing.
#[derive(Debug, Clone, PartialEq)]
pub struct Terms {
    /// Acid at the start of each of its turns (dice).
    pub acid: String,
    /// This much damage from inside on one turn asks for its save (0: never).
    pub damage: i32,
    pub dc: i32,
    /// The largest it swallows.
    pub size: &'static str,
    /// Only one at a time.
    pub one: bool,
}

fn number_after(t: &str, lead: &str) -> Option<i32> {
    let at = t.find(lead)? + lead.len();
    t[at..].chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().ok()
}

fn number_before(t: &str, what: &str) -> Option<i32> {
    let at = t.find(what)?;
    let digits: String = t[..at].chars().rev().take_while(|c| c.is_ascii_digit()).collect();
    digits.chars().rev().collect::<String>().parse().ok()
}

/// The action of a creature that tells how it swallows: its Swallow, or the
/// bite that does it.
fn telling(c: &Creature) -> Option<&Feature> {
    c.actions.iter().find(|f| {
        let t = f.description.to_lowercase();
        t.contains("swallowed") && t.contains("acid damage at the start")
    })
}

pub fn terms(c: &Creature) -> Option<Terms> {
    let t = tidy(&telling(c)?.description);
    let acid = damage_in(&t).into_iter().find(|(_, kind)| kind == "acid")?.0;
    let size = [("small or smaller", "Small"), ("medium or smaller", "Medium"), ("large or smaller", "Large"), ("huge or smaller", "Huge")].iter().find(|(w, _)| t.contains(w)).map_or("Gargantuan", |x| x.1);
    Some(Terms { acid, damage: number_before(&t, " damage or more on a single turn").unwrap_or(0), dc: number_after(&t, "succeed on a dc ").unwrap_or(0), size, one: t.contains("only one") })
}

/// A Swallow or Fling among a creature's actions, as a way to use it: the
/// bite its Swallow is made with, or the throw.
pub(crate) fn way_of(c: &Creature, i: usize, f: &Feature) -> Option<Way> {
    let t = tidy(&f.description);
    if f.attack.is_none() && t.contains("swallowed") && t.contains("bite attack against") {
        let bite = c.actions.iter().position(|a| a.attack.is_some() && plain(&a.name).eq_ignore_ascii_case("bite"))?;
        return Some(Way::Attack(bite, SWALLOW.into()));
    }
    if f.attack.is_none() && t.contains("is thrown up to") && t.contains("grappled by") {
        return Some(Way::Act(format!("{}a:{i}:", crate::creature_actions::PREFIX), FLING.into()));
    }
    None
}

pub const SWALLOW: &str = "Swallow";
pub const FLING: &str = "Fling";

impl World {
    /// Who is inside this one.
    pub fn swallowed_by(&self, swallower: &str) -> Vec<String> {
        self.campaign.encounter.combatants.iter().filter(|c| c.swallowed_by == swallower).map(|c| c.id.clone()).collect()
    }

    /// Whether its Swallow can be used on this one now, or why not.
    pub(crate) fn can_swallow(&self, by: &str, target: &str) -> Result<(), String> {
        let terms = self.creature_of(by).and_then(terms).ok_or("it can't swallow")?;
        let t = self.campaign.encounter.find(target).ok_or("no such target")?;
        if t.grappled_by != by {
            return Err(format!("it swallows only what it is grappling: {} isn't", t.name));
        }
        if crate::grapple::size_rank(&t.size) > crate::grapple::size_rank(terms.size) {
            return Err(format!("{} is too big to swallow", t.name));
        }
        if terms.one && !self.swallowed_by(by).is_empty() {
            return Err("it has one swallowed already".into());
        }
        Ok(())
    }

    /// `target` is swallowed by `by`: the grapple ends, blinded and
    /// restrained inside. What to tell, or nothing when it is too big.
    pub(crate) fn swallow(&mut self, by: &str, target: &str) -> String {
        let Some(terms) = self.creature_of(by).and_then(terms) else { return String::new() };
        let Some(t) = self.campaign.encounter.find(target).cloned() else { return String::new() };
        if crate::grapple::size_rank(&t.size) > crate::grapple::size_rank(terms.size) || (terms.one && !self.swallowed_by(by).is_empty()) || !t.swallowed_by.is_empty() {
            return String::new();
        }
        self.end_grapple_on(target);
        self.add_condition(target, "blinded");
        self.add_condition(target, "restrained");
        let hp = self.campaign.encounter.find(by).map_or(0, |c| c.hp);
        if let Some(c) = self.campaign.encounter.find_mut(target) {
            c.swallowed_by = by.into();
            c.swallower_hp = hp;
        }
        self.touch();
        format!(" · {} is swallowed: blinded and restrained, with total cover from outside, and {} acid at the start of each of {}'s turns", t.name, terms.acid, self.who_is(by))
    }

    /// Out again: no longer blinded or restrained by it, and prone.
    fn comes_out(&mut self, target: &str) {
        if let Some(c) = self.campaign.encounter.find_mut(target) {
            c.swallowed_by.clear();
            c.swallower_hp = 0;
        }
        self.mark(target, "blinded", false);
        self.mark(target, "restrained", false);
        self.add_condition(target, "prone");
    }

    /// The DM has it spit out everyone inside.
    pub fn spit_out(&mut self, swallower: &str) -> Result<String, String> {
        let inside = self.swallowed_by(swallower);
        if inside.is_empty() {
            return Err("nothing is inside it".into());
        }
        let names: Vec<String> = inside.iter().map(|i| self.who_is(i)).collect();
        for i in &inside {
            self.comes_out(i);
        }
        let line = format!("regurgitates {}: prone beside it", names.join(", "));
        let who = self.who_is(swallower);
        self.campaign.say(&who, line.clone(), "turn");
        self.touch();
        Ok(line)
    }

    /// The start of a turn: acid for whoever is inside this one; and one
    /// that is inside notes how its swallower stands, to count its damage.
    pub(crate) fn swallow_turn_start(&mut self, id: &str) {
        let inside = self.swallowed_by(id);
        if let (false, Some(terms)) = (inside.is_empty(), self.creature_of(id).and_then(terms)) {
            let who = self.who_is(id);
            for t in inside {
                if self.campaign.encounter.find(&t).is_none_or(|c| c.is_dead()) {
                    continue;
                }
                self.rng.about(format!("inside {who}: acid on {}", self.who_is(&t)));
                let n = crate::expr::roll(&terms.acid, &crate::expr::Env::new(), &mut self.rng).map(|r| r.int() as i32).unwrap_or(0).max(0);
                let (lost, note) = self.deal_damage(&t, n, "acid");
                let line = format!("inside {who}: {} takes {lost} acid ({n} on {}){}", self.who_is(&t), terms.acid, if note.is_empty() { String::new() } else { format!(" ({note})") });
                self.campaign.say("", line, "info");
            }
        }
        let by = self.campaign.encounter.find(id).map(|c| c.swallowed_by.clone()).unwrap_or_default();
        if !by.is_empty() {
            let hp = self.campaign.encounter.find(&by).map_or(0, |c| c.hp);
            if let Some(c) = self.campaign.encounter.find_mut(id) {
                c.swallower_hp = hp;
            }
        }
    }

    /// The end of the turn of one inside: enough damage done to its
    /// swallower this turn, and that one saves or brings everyone up.
    pub(crate) fn swallow_turn_end(&mut self, id: &str) {
        let Some((by, before)) = self.campaign.encounter.find(id).filter(|c| !c.swallowed_by.is_empty()).map(|c| (c.swallowed_by.clone(), c.swallower_hp)) else { return };
        let Some(terms) = self.creature_of(&by).and_then(terms) else { return };
        let now = self.campaign.encounter.find(&by).map_or(0, |c| c.hp);
        let done = before - now;
        if terms.damage <= 0 || done < terms.damage || now <= 0 {
            return;
        }
        let effect = AskEffect { combatant: by.clone(), source: "Regurgitate".into(), kind: "save".into(), ..Default::default() };
        let (made, line) = self.save_against(&by, "con", terms.dc, effect);
        let mut text = format!("{done} damage from inside this turn · {line}");
        if made == Some(false) {
            if let Ok(more) = self.spit_out(&by) {
                text.push_str(&format!(" · {more}"));
            }
        }
        self.campaign.log(text);
    }

    /// Whoever is inside one that died, or is gone: out, prone. Runs with
    /// every change.
    pub(crate) fn settle_swallowed(&mut self) {
        let e = &self.campaign.encounter;
        let out: Vec<String> = e.combatants.iter().filter(|c| !c.swallowed_by.is_empty()).filter(|c| e.find(&c.swallowed_by).is_none_or(|s| s.hp <= 0 || s.is_dead())).map(|c| c.id.clone()).collect();
        for id in out {
            let name = self.who_is(&id);
            self.comes_out(&id);
            self.campaign.log(format!("{name} is no longer held inside: out of the corpse, prone"));
        }
    }

    /// Total cover: nothing from outside reaches one that is swallowed, and
    /// from inside only the swallower can be struck.
    pub(crate) fn swallow_allows(&self, attacker: &str, target: &str) -> Result<(), String> {
        let e = &self.campaign.encounter;
        let inside = |id: &str| e.find(id).map(|c| c.swallowed_by.clone()).unwrap_or_default();
        let (a, t) = (inside(attacker), inside(target));
        if !t.is_empty() && t != attacker && a != t {
            return Err(format!("{} is inside {}: total cover from outside", self.who_is(target), self.who_is(&t)));
        }
        if !a.is_empty() && a != target && t != a {
            return Err(format!("{} is inside {}: only that can be struck from there", self.who_is(attacker), self.who_is(&a)));
        }
        Ok(())
    }

    /// A kraken's Fling: one it is grappling is thrown in a random
    /// direction and lands prone; 1d6 bludgeoning for each 10 feet thrown
    /// when it strikes something solid, and a creature it strikes saves or
    /// takes the same and falls prone.
    pub(crate) fn fling(&mut self, by: &str, target: &str) -> Result<ActionResult, String> {
        let text = self.creature_of(by).and_then(|c| c.actions.iter().find(|f| plain(&f.name) == FLING)).map(|f| tidy(&f.description)).ok_or("it has no Fling")?;
        let t = self.campaign.encounter.find(target).cloned().ok_or("pick who is thrown")?;
        if t.grappled_by != by {
            return Err(format!("it throws only what it is grappling: {} isn't", t.name));
        }
        if text.contains("large or smaller") && crate::grapple::size_rank(&t.size) > crate::grapple::size_rank("Large") {
            return Err(format!("{} is too big to throw", t.name));
        }
        let feet = number_after(&text, "thrown up to ").unwrap_or(60).max(0) as u32;
        let dc = number_after(&text, "succeed on a dc ").unwrap_or(0);
        self.end_grapple_on(target);
        let who = self.who_is(by);
        let mut line = format!("Fling: {} is thrown", t.name);
        // (no map: the DM says where it lands)
        let mut struck: Option<(String, u32)> = None;
        if let Some(tp) = t.pos {
            self.rng.about(format!("{who}'s Fling: which way (d8)"));
            let way = crate::expr::roll("1d8", &crate::expr::Env::new(), &mut self.rng).map(|r| r.int() as usize).unwrap_or(1).clamp(1, 8);
            let (dx, dy, name) = [(0, -1, "north"), (1, -1, "north-east"), (1, 0, "east"), (1, 1, "south-east"), (0, 1, "south"), (-1, 1, "south-west"), (-1, 0, "west"), (-1, -1, "north-west")][way - 1];
            let rules = &self.library.rules;
            let side = rules.size_squares(&t.size).max(1);
            let map = &self.campaign.map;
            let fps = map.feet_per_square.max(1);
            let mut at = tp;
            let mut thrown = 0;
            for _ in 0..feet / fps {
                let next = crate::grid::Pos::new(at.x + dx, at.y + dy);
                let mine = crate::grid::footprint(next, side);
                let taken = self.campaign.encounter.combatants.iter().find(|o| o.id != t.id && o.id != by && !o.is_dead() && crate::grid::combatant_footprint(o, rules).iter().any(|p| mine.contains(p))).map(|o| o.id.clone());
                if taken.is_some() || crate::vision::find_path(map, at, next, side, 1).is_none() {
                    struck = Some((taken.unwrap_or_default(), thrown));
                    break;
                }
                at = next;
                thrown += fps;
            }
            if let Some(c) = self.campaign.encounter.find_mut(target) {
                c.pos = Some(at);
            }
            self.update_explored();
            line.push_str(&format!(" {thrown} ft {name}"));
        } else {
            line.push_str(&format!(" up to {feet} ft in a random direction"));
        }
        self.add_condition(target, "prone");
        line.push_str(", prone");
        let mut damage = 0;
        if let Some((other, thrown)) = struck {
            let dice = thrown / 10;
            let into = if other.is_empty() { "something solid".to_string() } else { self.who_is(&other) };
            line.push_str(&format!(" · strikes {into}"));
            if dice > 0 {
                self.rng.about(format!("{who}'s Fling: {} strikes {into}", t.name));
                let n = crate::expr::roll(&format!("{dice}d6"), &crate::expr::Env::new(), &mut self.rng).map(|r| r.int() as i32).unwrap_or(dice as i32).max(1);
                let (lost, note) = self.deal_damage(target, n, "bludgeoning");
                damage = lost;
                line.push_str(&format!(": {n} bludgeoning ({dice}d6), {} takes {lost}{}", t.name, if note.is_empty() { String::new() } else { format!(" ({note})") }));
                if !other.is_empty() && dc > 0 {
                    let effect = AskEffect { combatant: other.clone(), source: FLING.into(), kind: "save".into(), by: by.into(), fail_damage: n, damage_type: "bludgeoning".into(), condition: "prone".into(), apply: true, ..Default::default() };
                    let (_, save) = self.save_against(&other, "dex", dc, effect);
                    line.push_str(&format!(" · {save}"));
                }
            }
        }
        let said = if self.campaign.encounter.find(by).is_some_and(|c| c.visible) { who } else { "Something unseen".into() };
        self.campaign.say(&said, line.clone(), "attack");
        self.touch();
        Ok(ActionResult { text: line, hit: None, total: 0, damage })
    }
}

impl World {
    /// The start and end of a turn as far as swallowing goes, for tests.
    #[doc(hidden)]
    pub fn swallow_turn_test(&mut self, id: &str) {
        self.swallow_turn_start(id);
    }

    #[doc(hidden)]
    pub fn swallow_turn_end_test(&mut self, id: &str) {
        self.swallow_turn_end(id);
        self.touch();
    }
}
