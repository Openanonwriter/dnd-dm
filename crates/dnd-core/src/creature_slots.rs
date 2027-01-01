//! A creature's spell slots, counted as its stat block gives them ("3rd
//! level (3 slots): ..."). Kept with its other uses (`slot 3`) until a long
//! rest. What it casts at will takes none; a creature without slots (or that shares
//! them with others, like a coven) casts
//! as its text says, for the DM to keep count.

use crate::creature_actions::{number, tidy};
use crate::model::{Creature, Spell};
use crate::World;

/// How a spent slot is kept among a combatant's uses.
pub const PREFIX: &str = "slot ";

fn key(level: u32) -> String {
    format!("{PREFIX}{level}")
}

fn text_of(c: &Creature) -> String {
    let f = c.traits.iter().chain(&c.actions).find(|f| f.name.to_lowercase().contains("spellcasting") && !f.name.to_lowercase().contains("shared") && f.description.to_lowercase().contains("slot"));
    f.map(|f| tidy(&f.description)).unwrap_or_default()
}

/// Slots of 1st level up to 9th.
pub fn slots_of(c: &Creature) -> [u32; 9] {
    let mut out = [0; 9];
    let t = text_of(c);
    for (i, _) in t.match_indices(" slot") {
        // "3rd level (3 slots", "1st-5th level (4 5th-level slots"
        let Some(open) = t[..i].rfind('(').filter(|o| i - o < 24) else { continue };
        let inside = &t[open + 1..i];
        let Some(n) = number(inside) else { continue };
        let head = t[..open].trim_end();
        let level = match inside.split_once(' ') {
            Some((_, l)) => number(l),
            None => head.strip_suffix("level").map(|h| h.trim_end_matches([' ', '-'])).and_then(|h| h.rsplit(|c: char| !c.is_ascii_alphanumeric()).next()).and_then(number),
        };
        if let Some(l) = level.filter(|l| (1..=9).contains(l)) {
            out[l as usize - 1] = n;
        }
    }
    out
}

/// "can cast disguise self and invisibility at will".
fn at_will(c: &Creature, spell: &Spell) -> bool {
    let name = spell.name.to_lowercase();
    c.traits.iter().chain(&c.actions).any(|f| {
        let t = tidy(&f.description);
        t.split(". ").any(|s| {
            // (what comes after "at will" may be a list of the prepared ones)
            let before = s.split_once("at will").map(|x| x.0).filter(|b| b.contains(" cast "));
            before.is_some_and(|b| b.contains(&name))
        }) || t.split("at will: ").skip(1).any(|s| s.split(['\u{2022}', ':']).next().is_some_and(|s| s.contains(&name)))
    })
}

/// How an innate spell's castings are kept among a combatant's uses.
pub const INNATE: &str = "innate ";

/// "3/day each: fly, haste" or "1/day: power word stun": how often it casts this one.
pub fn per_day(c: &Creature, spell: &Spell) -> Option<u32> {
    let name = spell.name.to_lowercase();
    for f in c.traits.iter().chain(&c.actions) {
        let text = f.description.to_lowercase();
        for line in text.lines() {
            // each "N/day" on the line owns the words up to the next one
            let marks: Vec<usize> = line.match_indices("/day").map(|(i, _)| i).collect();
            for (k, at) in marks.iter().enumerate() {
                let n: String = line[..*at].chars().rev().take_while(|c| c.is_ascii_digit()).collect::<String>().chars().rev().collect();
                let end = marks.get(k + 1).map_or(line.len(), |next| line[..*next].trim_end_matches(|c: char| c.is_ascii_digit()).len());
                let list = &line[*at..end];
                let named = list.split([',', ':', '.', ';']).any(|w| {
                    let w = w.trim().trim_start_matches("day each").trim_start_matches("day").trim();
                    w == name || w.strip_prefix("and ").is_some_and(|x| x.trim() == name) || w.split(" (").next().is_some_and(|x| x.trim() == name)
                });
                if let (true, Ok(n)) = (named, n.parse::<u32>()) {
                    return Some(n);
                }
            }
        }
    }
    None
}

impl World {
    /// An innate spell cast so many times a day: whether one is left.
    pub(crate) fn innate_for(&self, combatant: &str, spell: &Spell) -> Result<Option<String>, String> {
        if spell.act.is_some() || !self.library.spells.contains_key(&spell.id) {
            return Ok(None);
        }
        let Some(most) = self.creature_of(combatant).and_then(|c| per_day(c, spell)) else { return Ok(None) };
        let key = format!("{INNATE}{}", spell.id);
        let used = self.campaign.encounter.find(combatant).and_then(|c| c.uses.get(&key).copied()).unwrap_or(0);
        if used >= most {
            return Err(format!("{} has cast {} {} today: no more until it rests", self.who_is(combatant), spell.name, if most == 1 { "once".to_string() } else { format!("{most} times") }));
        }
        Ok(Some(key))
    }

    /// Whether it can still cast this innate spell today (true when it isn't counted).
    pub fn innate_left(&self, combatant: &str, spell_id: &str) -> bool {
        self.library.spells.get(spell_id).is_none_or(|s| self.innate_for(combatant, s).is_ok())
    }

    /// Slots left and slots in all, for the levels it has.
    pub fn creature_slots(&self, combatant: &str) -> Vec<(u32, u32, u32)> {
        let (Some(c), Some(me)) = (self.creature_of(combatant), self.campaign.encounter.find(combatant)) else { return Vec::new() };
        let slots = slots_of(c).into_iter().zip(1..).filter(|(n, _)| *n > 0);
        slots.map(|(n, l)| (l, n.saturating_sub(me.uses.get(&key(l)).copied().unwrap_or(0)), n)).collect()
    }

    /// The slot this casting spends: none for a cantrip, a trait, what it
    /// casts at will, or a creature without slots of that level.
    pub(crate) fn slot_for(&self, combatant: &str, spell: &Spell, slot: u32) -> Result<Option<u32>, String> {
        if spell.act.is_some() || spell.level == 0 || !self.library.spells.contains_key(&spell.id) || self.creature_of(combatant).is_none_or(|c| at_will(c, spell)) {
            return Ok(None);
        }
        match self.creature_slots(combatant).into_iter().find(|x| x.0 == slot) {
            Some((_, 0, _)) => Err(format!("{} has no level {slot} slot left", self.who_is(combatant))),
            Some(_) => Ok(Some(slot)),
            None => Ok(None),
        }
    }

    /// Mark so many of its slots of a level spent.
    pub fn set_slots_spent(&mut self, combatant: &str, level: u32, spent: u32) {
        self.mark_deed(combatant, &key(level), spent);
    }

    pub(crate) fn spend_creature_slot(&mut self, combatant: &str, level: u32) {
        self.spend(combatant, &key(level), 1);
    }

    /// It rolls a d8 and regains a spent slot of that level or lower: the highest.
    pub(crate) fn regain_slot(&mut self, combatant: &str) -> String {
        let name = self.who_is(combatant);
        self.rng.about(format!("{name}: which slot comes back"));
        let d = crate::expr::roll("1d8", &crate::expr::Env::new(), &mut self.rng).map(|r| r.int() as u32).unwrap_or(1);
        let back = self.creature_slots(combatant).into_iter().rev().find(|(l, left, max)| *l <= d && left < max);
        match back {
            Some((l, left, max)) => {
                self.set_slots_spent(combatant, l, max - left - 1);
                format!("rolls {d}: a level {l} slot is back")
            }
            None => format!("rolls {d}: no spent slot of that level or lower"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Campaign, Entry, Feature};

    #[test]
    fn slots_are_spent_and_come_back() {
        let text = "The hexer is an 8th-level spellcaster. It can cast glimmer at will and has these spells prepared:\nCantrips (at will): spark\n1st level (4 slots): dart, glimmer\n2nd level (1 slot): mist";
        let c = Creature { id: "hexer".into(), name: "Hexer".into(), hp: 30, traits: vec![Feature { name: "Spellcasting".into(), description: text.into(), ..Default::default() }], ..Default::default() };
        assert_eq!(slots_of(&c), [4, 1, 0, 0, 0, 0, 0, 0, 0]);
        let pact = Creature { traits: vec![Feature { name: "Spellcasting".into(), description: "1st\u{2013}5th level (3 5th-level slots): dart".into(), ..Default::default() }], ..Default::default() };
        assert_eq!(slots_of(&pact), [0, 0, 0, 0, 3, 0, 0, 0, 0]);
        let mut w = World { campaign: Campaign::default(), ..Default::default() };
        w.library.insert(Entry::Creature(c), None);
        for (id, level) in [("spark", 0), ("dart", 1), ("glimmer", 1), ("mist", 2)] {
            w.library.insert(Entry::Spell(Spell { id: id.into(), name: id.into(), level, range: "60 feet".into(), ..Default::default() }), None);
        }
        let c = w.combatant_from_creature("hexer", None).unwrap();
        let me = c.id.clone();
        w.campaign.encounter.combatants.push(c);
        let mut cast = |id: &str, slot: u32| w.creature_cast(&me, id, slot, &[], None, Default::default(), 13, 5).map(|_| ());
        assert!(cast("mist", 2).is_ok() && cast("spark", 1).is_ok() && cast("glimmer", 1).is_ok());
        assert!(cast("mist", 2).unwrap_err().contains("no level 2 slot left"));
        assert!(cast("dart", 1).is_ok());
        assert_eq!(w.creature_slots(&me), [(1, 3, 4), (2, 0, 1)]);
        // a 1 brings back the 1st-level one, a 7 the best that is spent
        w.rng.script(vec![1]);
        w.regain_slot(&me);
        assert_eq!(w.creature_slots(&me), [(1, 4, 4), (2, 0, 1)]);
        w.creature_rest(&me, false);
        assert_eq!(w.creature_slots(&me)[1], (2, 0, 1), "a short rest gives none back");
        w.rng.script(vec![7]);
        assert!(w.regain_slot(&me).contains("level 2"));
        w.spend_creature_slot(&me, 1);
        w.creature_rest(&me, true);
        assert_eq!(w.creature_slots(&me)[0], (1, 4, 4));
    }
}
