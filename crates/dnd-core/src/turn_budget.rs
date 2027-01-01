//! What a character may do on a turn in a fight: one action and one bonus
//! action, on their own turn, and one reaction a round. An action on someone
//! else's turn is one they readied on their own (the Ready action), and it
//! uses their reaction. Actions and bonus actions are counted for characters
//! only (the DM referees the creatures), and only while the campaign's
//! *Count actions* setting is on; a reaction is counted for everyone.

use crate::World;

/// What something costs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cost {
    Action,
    Bonus,
    Reaction,
}

impl Cost {
    /// From a spell's casting time or a feature's `action`.
    pub fn of(text: &str) -> Option<Cost> {
        let t = text.trim().to_lowercase();
        if t.contains("bonus") {
            Some(Cost::Bonus)
        } else if t.contains("reaction") {
            Some(Cost::Reaction)
        } else if t == "action" || t == "1 action" {
            Some(Cost::Action)
        } else {
            None
        }
    }
}

impl World {
    /// Whether this combatant's actions are counted right now.
    pub fn counts_actions(&self, cid: &str) -> bool {
        self.campaign.settings.count_actions && self.campaign.encounter.active && self.pc_of(cid).is_some()
    }

    fn my_own_turn(&self, cid: &str) -> bool {
        self.campaign.encounter.current().is_some_and(|c| c.id == cid)
    }

    /// Whether this combatant has a reaction to take right now; why not, if
    /// it hasn't. For anyone in a fight, whatever the *Count actions* setting.
    pub fn reaction_check(&self, cid: &str) -> Result<(), String> {
        if !self.campaign.encounter.active {
            return Ok(());
        }
        let Some(c) = self.campaign.encounter.find(cid) else { return Ok(()) };
        if c.hp <= 0 && c.hp_max > 0 {
            return Err(format!("{} is down: no reactions", c.name));
        }
        if c.surprised {
            return Err(format!("{} is surprised: no reaction until its first turn ends", c.name));
        }
        if let Some(bad) = ["incapacitated", "paralyzed", "petrified", "stunned", "unconscious"].iter().find(|b| c.conditions.iter().any(|x| x.eq_ignore_ascii_case(b))) {
            return Err(format!("{} is {bad}: no reactions", c.name));
        }
        if c.reaction_used {
            return Err(format!("{} has no reaction left: it comes back at the start of their turn", c.name));
        }
        Ok(())
    }

    /// The Ready action: on their turn a character spends the action to
    /// hold one, and takes it with their reaction before their next turn.
    pub fn pc_ready(&mut self, character: &str) -> Result<String, String> {
        let cid = self.my_turn(character)?;
        self.costing(&cid.clone(), Cost::Action, |w| {
            w.can_act(&cid)?;
            let c = w.campaign.encounter.find_mut(&cid).ok_or("no such combatant")?;
            c.readied = true;
            let name = c.name.clone();
            w.campaign.say(&name, "readies an action", "turn");
            w.touch();
            Ok(format!("{name} readies an action: they take it with their reaction, before their next turn"))
        })
    }

    /// Whether they can still pay this; why not, if they can't.
    pub(crate) fn budget_check(&self, cid: &str, cost: Cost) -> Result<(), String> {
        if cost == Cost::Reaction {
            return self.reaction_check(cid);
        }
        if !self.counts_actions(cid) {
            return Ok(());
        }
        let Some(c) = self.campaign.encounter.find(cid) else { return Ok(()) };
        if !self.my_own_turn(cid) {
            return match cost {
                Cost::Bonus => Err("a bonus action is for your own turn".into()),
                _ if !c.readied => Err("it is not your turn: take the Ready action on your turn to act on someone else's".into()),
                _ => self.reaction_check(cid).map_err(|e| format!("a readied action needs a reaction: {e}")),
            };
        }
        match cost {
            Cost::Action if c.action_used => Err("you have used your action this turn".into()),
            Cost::Bonus if c.bonus_used => Err("you have used your bonus action this turn".into()),
            _ => Ok(()),
        }
    }

    /// Pay it. Words to add to what is said (" (readied: their reaction)").
    pub(crate) fn budget_spend(&mut self, cid: &str, cost: Cost) -> &'static str {
        if cost == Cost::Reaction {
            if self.campaign.encounter.active {
                self.spend_reaction(cid);
            }
            return "";
        }
        if !self.counts_actions(cid) {
            return "";
        }
        let own = self.my_own_turn(cid);
        if !own && cost == Cost::Action {
            self.spend_reaction(cid);
            if let Some(c) = self.campaign.encounter.find_mut(cid) {
                c.readied = false;
            }
            return " (readied: it uses their reaction)";
        }
        if let Some(c) = self.campaign.encounter.find_mut(cid) {
            match cost {
                Cost::Action => c.action_used = true,
                Cost::Bonus => c.bonus_used = true,
                Cost::Reaction => {}
            }
        }
        ""
    }

    /// Dash, Disengage and Hide: the action, or a rogue's bonus action
    /// (Cunning Action) when that is what is left.
    pub(crate) fn budget_either(&self, cid: &str, character: &str) -> Result<Cost, String> {
        if self.budget_check(cid, Cost::Action).is_ok() {
            return Ok(Cost::Action);
        }
        let cunning = self.sheet(character).is_some_and(|s| crate::passives::has(&s, "Cunning Action"));
        if cunning && self.budget_check(cid, Cost::Bonus).is_ok() {
            return Ok(Cost::Bonus);
        }
        self.budget_check(cid, Cost::Action).map(|_| Cost::Action)
    }

    /// Hide: as above, and a ranger's bonus action too (Vanish).
    pub(crate) fn budget_hide(&self, cid: &str, character: &str) -> Result<Cost, String> {
        match self.budget_either(cid, character) {
            Err(e) if self.pc_has(character, "Vanish") => self.budget_check(cid, Cost::Bonus).map(|_| Cost::Bonus).map_err(|_| e),
            r => r,
        }
    }

    /// Using an object: the action, or a thief's bonus action (Fast Hands).
    pub(crate) fn budget_object(&self, cid: &str, character: &str) -> Cost {
        if self.budget_check(cid, Cost::Action).is_err() && self.pc_has(character, "Fast Hands") && self.budget_check(cid, Cost::Bonus).is_ok() {
            Cost::Bonus
        } else {
            Cost::Action
        }
    }

    /// Run something that costs `cost`: checked first, paid if it worked.
    pub(crate) fn costing<T>(&mut self, cid: &str, cost: Cost, f: impl FnOnce(&mut World) -> Result<T, String>) -> Result<T, String> {
        self.budget_check(cid, cost)?;
        let r = f(self)?;
        self.budget_spend(cid, cost);
        Ok(r)
    }
}
