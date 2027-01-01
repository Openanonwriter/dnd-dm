//! A barbarian's Rage in a fight: it lasts a minute, ends at the end of a
//! turn on which they neither attacked nor were hurt since their last one,
//! ends when they fall unconscious, and stops them casting spells.

use crate::World;

/// A minute, in rounds.
const ROUNDS: u32 = 10;

impl World {
    pub(crate) fn is_raging(&self, character: &str) -> bool {
        self.campaign.character(character).is_some_and(|c| c.conditions.iter().any(|x| x == "raging"))
            || self.pc_combatant(character).and_then(|c| self.campaign.encounter.find(&c)).is_some_and(|c| c.conditions.iter().any(|x| x == "raging"))
    }

    /// The rage is over; `why` goes in the log.
    pub(crate) fn end_rage(&mut self, character: &str, why: &str) {
        if !self.is_raging(character) {
            return;
        }
        let mut name = String::new();
        if let Some(ch) = self.campaign.character_mut(character) {
            ch.conditions.retain(|x| x != "raging");
            name = ch.name.clone();
        }
        if let Some(c) = self.pc_combatant(character).and_then(|c| self.campaign.encounter.find_mut(&c)) {
            c.conditions.retain(|x| x != "raging");
            c.rage_turns = 0;
        }
        self.campaign.say(&name, &format!("is no longer raging ({why})"), "turn");
        self.frenzy_ends(character);
        self.touch();
    }

    /// They attacked, or were hurt: the rage goes on past this turn.
    pub(crate) fn rage_fed(&mut self, combatant: &str) {
        if let Some(c) = self.campaign.encounter.find_mut(combatant) {
            c.rage_fed = true;
        }
    }

    /// The end of a combatant's turn.
    pub(crate) fn rage_turn_end(&mut self, combatant: &str) {
        let Some(id) = self.pc_of(combatant) else { return };
        let raging = self.is_raging(&id);
        let persistent = self.pc_has(&id, "Persistent Rage");
        let Some(c) = self.campaign.encounter.find_mut(combatant) else { return };
        let fed = std::mem::take(&mut c.rage_fed);
        if !raging {
            c.rage_turns = 0;
            return;
        }
        c.rage_turns += 1;
        let turns = c.rage_turns;
        if !fed && !persistent {
            self.end_rage(&id, "no attack made and no damage taken since their last turn");
        } else if turns >= ROUNDS {
            self.end_rage(&id, "a minute has passed");
        }
    }
}
