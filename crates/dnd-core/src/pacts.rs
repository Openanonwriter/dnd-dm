//! A warlock's pact in play: the pact weapon (Pact of the Blade, with
//! Thirsting Blade and Lifedrinker), a familiar that attacks in place of
//! its master (Pact of the Chain), and the invocations that borrow or
//! sharpen sight (Gaze of Two Minds, Voice of the Chain Master, Witch
//! Sight).

use crate::model::{Combatant, CombatantKind, InventoryItem, SpellOn};
use crate::sheet::Sheet;
use crate::World;

/// The mark, in an item's notes, of a pact weapon.
pub const PACT_NOTE: &str = "pact weapon";
const CONJURED: &str = "pact weapon (conjured)";
/// An effect's rule: its bearer sees through this combatant's eyes.
pub const EYES: &str = "eyes:";
const BORROWED: &str = "borrowed_eyes";
/// Spells that give someone another look.
const DISGUISES: [&str; 5] = ["disguise_self", "alter_self", "seeming", "shapechange", "true_polymorph"];
/// The forms a conjured pact weapon can take: the melee weapons.
pub const PACT_FORMS: [&str; 28] = [
    "club", "dagger", "greatclub", "handaxe", "javelin", "light_hammer", "mace", "quarterstaff", "sickle", "spear", "battleaxe", "flail", "glaive", "greataxe", "greatsword", "halberd", "lance", "longsword", "maul",
    "morningstar", "pike", "rapier", "scimitar", "shortsword", "trident", "war_pick", "warhammer", "whip",
];

/// Is this the character's pact weapon? One conjured with the feature, or
/// a weapon bonded to it: "pact weapon" in the item's notes.
pub fn is_pact_weapon(inv: &InventoryItem) -> bool {
    inv.notes.to_lowercase().contains(PACT_NOTE)
}

/// "Light hammer" for `light_hammer`.
fn words(id: &str) -> String {
    let s = id.replace('_', " ");
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// The choices of the Pact of the Blade button: what to send, and its label.
pub fn pact_choices() -> Vec<(String, String)> {
    PACT_FORMS.iter().map(|w| (w.to_string(), words(w))).chain(std::iter::once(("dismiss".to_string(), "Dismiss it".to_string()))).collect()
}

impl World {
    /// Pact of the Blade: a pact weapon in the hand, in the form picked, or
    /// the conjured one sent away. The one before it is gone.
    pub(crate) fn pact_weapon(&mut self, character: &str, choice: &str) -> Result<String, String> {
        let choice = choice.trim().to_lowercase();
        let had = self.campaign.character(character).is_some_and(|c| c.inventory.iter().any(|i| i.notes.to_lowercase().contains(CONJURED)));
        if choice == "dismiss" || choice.is_empty() {
            if !had {
                return Err("pick the form your pact weapon takes".into());
            }
            let ch = self.campaign.character_mut(character).ok_or("no such character")?;
            ch.inventory.retain(|i| !i.notes.to_lowercase().contains(CONJURED));
            self.touch();
            return Ok("dismisses their pact weapon".into());
        }
        if !PACT_FORMS.contains(&choice.as_str()) {
            return Err("a pact weapon is a melee weapon".into());
        }
        let name = self.library.items.get(&choice).map(|i| i.name.clone()).ok_or("no such weapon")?;
        // it appears in an empty hand
        let mut bare = self.campaign.character(character).cloned().ok_or("no such character")?;
        bare.inventory.retain(|i| !i.notes.to_lowercase().contains(CONJURED));
        if crate::scrolls::hands_of(&self.library, &bare).full >= 2 {
            return Err("your pact weapon appears in an empty hand: both of yours are full".into());
        }
        let ch = self.campaign.character_mut(character).ok_or("no such character")?;
        ch.inventory.retain(|i| !i.notes.to_lowercase().contains(CONJURED));
        ch.inventory.push(InventoryItem { item: choice, name: format!("Pact {}", name.to_lowercase()), qty: 1, equipped: true, notes: CONJURED.into(), ..Default::default() });
        self.touch();
        Ok(format!("uses Pact of the Blade: a pact {} appears in their hand (magical, and they are proficient with it)", name.to_lowercase()))
    }

    /// Gaze of Two Minds: through the senses of a willing humanoid they
    /// touch, until the end of their next turn; blind and deaf to their own.
    pub(crate) fn gaze_of_two_minds(&mut self, character: &str, sheet: &Sheet, me: Option<&str>, target: &str) -> Result<String, String> {
        let me = me.ok_or("that needs you on the map with them")?;
        if target.is_empty() || target == me {
            return Err("pick the humanoid you touch".into());
        }
        if !self.within(me, target, 5) {
            return Err(format!("{} is out of reach: you touch them", self.who_is(target)));
        }
        let humanoid = match self.campaign.encounter.find(target).map(|c| &c.kind) {
            Some(CombatantKind::Pc { .. }) => true,
            Some(CombatantKind::Creature { .. }) => self.creature_of(target).is_some_and(|cr| cr.kind.to_lowercase().contains("humanoid")),
            _ => true,
        };
        if !humanoid {
            return Err(format!("{} is no humanoid", self.who_is(target)));
        }
        self.borrow_eyes(character, sheet, me, target, "Gaze of Two Minds", Some(1));
        Ok(format!("uses Gaze of Two Minds: they perceive through {}'s senses until the end of their next turn (their action each turn keeps it up), blind and deaf to their own surroundings", self.who_is(target)))
    }

    /// Voice of the Chain Master: through the familiar's senses, wherever
    /// it is; used again, their own senses come back.
    pub(crate) fn voice_of_the_chain_master(&mut self, character: &str, sheet: &Sheet, me: Option<&str>) -> Result<String, String> {
        let me = me.ok_or("that needs you on the map")?;
        if let Some(e) = self.effects_on(me).into_iter().find(|e| e.spell == BORROWED) {
            self.end_effect_quietly(e.id);
            self.touch();
            return Ok("goes back to their own senses".into());
        }
        let familiar = self.familiar_of(character).ok_or("your familiar isn't on the map")?;
        self.borrow_eyes(character, sheet, me, &familiar, "Voice of the Chain Master", None);
        Ok(format!("perceives through {}'s senses and speaks through it, at any distance; blind and deaf to their own surroundings until they use this again", self.who_is(&familiar)))
    }

    fn borrow_eyes(&mut self, character: &str, sheet: &Sheet, me: &str, from: &str, feature: &str, rounds: Option<u32>) {
        let hold = SpellOn {
            spell: BORROWED.into(),
            name: feature.into(),
            by: me.into(),
            by_pc: character.into(),
            by_name: sheet.name.clone(),
            conditions: vec!["blinded".into(), "deafened".into()],
            rules: vec![format!("{EYES}{from}")],
            rounds_left: rounds,
            until_turn_end: rounds.is_some(),
            plain: true,
            ..Default::default()
        };
        self.put_effect(me, hold);
        self.touch();
    }

    /// Whose eyes this combatant sees through instead of its own.
    pub(crate) fn eyes_from(&self, c: &Combatant) -> Option<String> {
        let from = self.effects_on(&c.id).iter().filter(|e| e.spell == BORROWED).find_map(|e| e.rules.iter().find_map(|r| r.strip_prefix(EYES)).map(str::to_string))?;
        self.campaign.encounter.find(&from).filter(|x| x.hp > 0 && x.pos.is_some()).map(|x| x.id.clone())
    }

    /// The character's familiar in the fight.
    pub(crate) fn familiar_of(&self, character: &str) -> Option<String> {
        self.campaign.encounter.combatants.iter().find(|c| c.summoned.as_ref().is_some_and(|s| s.pc == character && s.from.to_lowercase().contains("familiar"))).map(|c| c.id.clone())
    }

    /// A touch spell out of its caster's reach that their familiar can
    /// deliver: the familiar within 100 feet, its reaction free, and the
    /// target within its reach. The familiar's id.
    pub(crate) fn touch_bearer(&self, caster: &str, target: &str, what: &str) -> Option<String> {
        // (empty: the melee spell attack of a touch spell)
        if !what.is_empty() && !self.library.spells.values().any(|s| s.name == what && s.range.trim().eq_ignore_ascii_case("touch")) {
            return None;
        }
        let f = self.familiar_of(&self.pc_of(caster)?)?;
        let fam = self.campaign.encounter.find(&f)?;
        // measured on the map, as the reach that failed was
        let near = |a: &str, b: &str, feet: i32| {
            let e = &self.campaign.encounter;
            e.find(a).zip(e.find(b)).and_then(|(x, y)| crate::grid::combatant_distance_ft(x, y, &self.library.rules, self.campaign.settings.distance_rule)).is_some_and(|d| d <= feet)
        };
        (fam.hp > 0 && !fam.reaction_used && f != target && near(caster, &f, 100) && near(&f, target, 5)).then_some(f)
    }

    /// The touch spell was delivered by the familiar: its reaction is spent.
    pub(crate) fn touch_delivered(&mut self, caster: &str, spell: &crate::model::Spell, targets: &[String]) -> Option<String> {
        let e = &self.campaign.encounter;
        let far = |t: &str| e.find(caster).zip(e.find(t)).and_then(|(x, y)| crate::grid::combatant_distance_ft(x, y, &self.library.rules, self.campaign.settings.distance_rule)).is_some_and(|d| d > 5);
        let f = targets.iter().filter(|t| t.as_str() != caster && far(t)).find_map(|t| self.touch_bearer(caster, t, &spell.name))?;
        self.spend_reaction(&f);
        Some(format!("delivered by {} (its reaction)", self.who_is(&f)))
    }

    /// Witch Sight: what a warlock within 30 feet sees for what it is.
    /// A line for each: a shapechanger, or one changed by a spell.
    pub fn true_forms(&self, character: &str) -> Vec<String> {
        let Some(me) = self.pc_combatant(character) else { return Vec::new() };
        if !self.pc_has(character, "Witch Sight") {
            return Vec::new();
        }
        let mut out = Vec::new();
        for c in &self.campaign.encounter.combatants {
            if c.id == me || !c.visible || !self.within(&me, &c.id, 30) || self.cant_see(&me, &c.id).is_some() {
                continue;
            }
            if let Some(w) = &c.was {
                let real = self.library.creatures.get(&w.template).map(|cr| cr.name.clone()).unwrap_or_else(|| "someone else".into());
                out.push(format!("{} is {real} in another shape", c.name));
            } else if self.creature_of(&c.id).is_some_and(|cr| cr.kind.to_lowercase().contains("shapechanger")) {
                let real = self.creature_of(&c.id).map(|cr| cr.name.clone()).unwrap_or_default();
                out.push(format!("{} is a shapechanger: {real}", c.name));
            } else if self.spell_hides(c) {
                out.push(format!("{} is hidden by a spell: you see them", c.name));
            } else if let Some(e) = self.effects_on(&c.id).into_iter().find(|e| DISGUISES.contains(&e.spell.as_str())) {
                out.push(format!("{} is under {}: you see their true form", c.name, e.name));
            }
        }
        out
    }

    /// Invisible by a spell of illusion or transmutation.
    pub(crate) fn spell_hides(&self, c: &Combatant) -> bool {
        self.effects_on(&c.id).iter().any(|e| e.conditions.iter().any(|k| k == "invisible") && self.library.spells.get(&e.spell).is_some_and(|s| matches!(s.school.to_lowercase().as_str(), "illusion" | "transmutation")))
    }
}
