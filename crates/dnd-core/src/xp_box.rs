//! The XP box of a session: the creatures its fights had and other XP the
//! party earned, added up and given out in even shares. Only what is put in
//! the box counts, never a name in the notes. Kept with the campaign, and
//! never sent to players or to the setting.

use crate::model::CombatantKind;
use crate::{difficulty, World};
use serde::{Deserialize, Serialize};

fn is_false(b: &bool) -> bool {
    !*b
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct XpBox {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub creatures: Vec<XpCreature>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub other: Vec<XpOther>,
    /// Characters who get no share (they missed the session).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub out: Vec<String>,
    /// What was given out, oldest first.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub given: Vec<XpGiven>,
}

/// A kind of creature, and how many. Its name and XP are kept as they were
/// when it was put in, so the box still adds up when its book is off.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct XpCreature {
    pub creature: String,
    pub name: String,
    pub count: u32,
    /// For one of them.
    pub xp: u32,
    /// Met in its lair, where it is worth more.
    #[serde(skip_serializing_if = "is_false")]
    pub lair: bool,
}

/// A trap, a quest, good roleplaying.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct XpOther {
    pub name: String,
    pub xp: u32,
}

/// XP that was given out.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct XpGiven {
    pub time: String,
    /// How much of the box it gave out.
    pub total: u32,
    pub shares: Vec<XpShare>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct XpShare {
    pub character: String,
    pub name: String,
    pub xp: u32,
}

impl XpBox {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// All the XP in the box.
    pub fn total(&self) -> u32 {
        let c = self.creatures.iter().map(|c| c.xp.saturating_mul(c.count));
        c.chain(self.other.iter().map(|o| o.xp)).fold(0, u32::saturating_add)
    }

    /// How much of it was given out already.
    pub fn given_out(&self) -> u32 {
        self.given.iter().map(|g| g.total).fold(0, u32::saturating_add)
    }

    /// What is still to give out.
    pub fn left(&self) -> u32 {
        self.total().saturating_sub(self.given_out())
    }

    fn add(&mut self, new: XpCreature) {
        match self.creatures.iter_mut().find(|c| c.creature == new.creature && c.lair == new.lair && c.xp == new.xp) {
            Some(c) => c.count = c.count.saturating_add(new.count),
            None => self.creatures.push(new),
        }
    }
}

/// The creatures of the fight on now that can go in the box.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FightXp {
    pub creatures: Vec<XpCreature>,
    /// Typed in by hand, or without XP: names.
    pub without: Vec<String>,
    /// Put in a box before.
    pub already: usize,
    ids: Vec<String>,
}

impl World {
    /// What overcoming a creature is worth; some are worth more in their lair.
    pub fn creature_xp(&self, id: &str, lair: bool) -> Option<u32> {
        let c = self.library.creatures.get(id)?;
        Some(match &c.lair {
            Some(l) if lair && !l.cr.is_empty() => difficulty::xp_for_cr(&l.cr),
            _ if c.xp > 0 => c.xp,
            _ => difficulty::xp_for_cr(&c.cr),
        })
    }

    /// Whether it is worth another amount in its lair.
    pub fn worth_more_at_home(&self, id: &str) -> bool {
        self.creature_xp(id, true) != self.creature_xp(id, false)
    }

    fn xp_box(&mut self, session: u32) -> Result<&mut XpBox, String> {
        self.campaign.sessions.iter_mut().find(|s| s.number == session).map(|s| &mut s.xp).ok_or_else(|| "that session is gone".into())
    }

    /// Put creatures in a session's box.
    pub fn xp_add(&mut self, session: u32, creature: &str, count: u32) -> Result<(), String> {
        let xp = self.creature_xp(creature, false).ok_or("no such creature")?;
        let name = self.library.creatures[creature].name.trim().to_string();
        self.xp_box(session)?.add(XpCreature { creature: creature.into(), name, count: count.max(1), xp, lair: false });
        self.touch();
        Ok(())
    }

    /// A row's creature was met in its lair, or not.
    pub fn xp_lair(&mut self, session: u32, row: usize, lair: bool) -> Result<(), String> {
        let id = self.xp_box(session)?.creatures.get(row).map(|c| c.creature.clone()).ok_or("that row is gone")?;
        let xp = self.creature_xp(&id, lair).ok_or("that creature isn't in your books any more")?;
        let c = &mut self.xp_box(session)?.creatures[row];
        (c.lair, c.xp) = (lair, xp);
        self.touch();
        Ok(())
    }

    /// The creatures the party faces in the fight on now: not the party, its
    /// sidekicks, what the players called, nor any put in a box before.
    pub fn fight_xp(&self) -> FightXp {
        let e = &self.campaign.encounter;
        let mut out = FightXp::default();
        let mut sum = XpBox::default();
        for c in e.combatants.iter().filter(|c| c.trap.is_empty() && !c.with_party()) {
            // one a player called that broke free is still no foe they met
            if c.summoned.as_ref().is_some_and(|s| s.by == c.id) {
                continue;
            }
            if c.xp_counted {
                out.already += 1;
                continue;
            }
            // (in another shape, it is worth what it was)
            let id = match (&c.was, &c.kind) {
                (Some(was), _) => Some(was.template.as_str()).filter(|t| !t.is_empty()),
                (None, CombatantKind::Creature { template }) => Some(template.as_str()),
                _ => None,
            };
            let lair = e.combatants.iter().any(|x| x.lair_of() == Some(c.id.as_str())) && id.is_some_and(|id| self.worth_more_at_home(id));
            match id.and_then(|id| Some((id, self.creature_xp(id, lair)?))) {
                Some((id, xp)) => {
                    let name = self.library.creatures[id].name.trim().to_string();
                    sum.add(XpCreature { creature: id.into(), name, count: 1, xp, lair });
                    out.ids.push(c.id.clone());
                }
                None => out.without.push(c.name.clone()),
            }
        }
        out.creatures = sum.creatures;
        out
    }

    /// Put the fight's creatures in a session's box, each of them once.
    /// Returns how many.
    pub fn xp_from_fight(&mut self, session: u32) -> Result<usize, String> {
        let fight = self.fight_xp();
        if fight.creatures.is_empty() {
            return Err("no more creatures in this fight to put in the box".into());
        }
        let b = self.xp_box(session)?;
        for c in fight.creatures {
            b.add(c);
        }
        for c in self.campaign.encounter.combatants.iter_mut().filter(|c| fight.ids.contains(&c.id)) {
            c.xp_counted = true;
        }
        self.touch();
        Ok(fight.ids.len())
    }

    /// Who gets a share, and how much each: what is left in the box, evenly
    /// and rounded down.
    pub fn xp_shares(&self, session: u32) -> (Vec<String>, u32) {
        let Some(b) = self.campaign.sessions.iter().find(|s| s.number == session).map(|s| &s.xp) else { return Default::default() };
        let who: Vec<String> = self.campaign.characters.iter().map(|c| c.id.clone()).filter(|id| !b.out.contains(id)).collect();
        let each = b.left().checked_div(who.len() as u32).unwrap_or(0);
        (who, each)
    }

    /// Give out what is left in the box, onto the sheets.
    pub fn xp_give(&mut self, session: u32) -> Result<String, String> {
        let (who, each) = self.xp_shares(session);
        if who.is_empty() {
            return Err("nobody is ticked to get it".into());
        }
        if each == 0 {
            return Err("there is no XP left to give out".into());
        }
        let mut shares = Vec::new();
        for ch in self.campaign.characters.iter_mut().filter(|c| who.contains(&c.id)) {
            let before = ch.xp;
            ch.xp = ch.xp.saturating_add(each);
            shares.push(XpShare { character: ch.id.clone(), name: ch.name.clone(), xp: ch.xp - before });
        }
        let names: Vec<&str> = shares.iter().map(|s| s.name.as_str()).collect();
        let text = format!("{each} XP each: {}", names.join(", "));
        let time = chrono::Local::now().format("%Y-%m-%d %H:%M").to_string();
        let b = self.xp_box(session)?;
        b.given.push(XpGiven { time, total: b.left(), shares });
        self.campaign.log(text.clone());
        self.touch();
        Ok(text)
    }

    /// Take back what was given out last.
    pub fn xp_undo(&mut self, session: u32) -> Result<String, String> {
        let g = self.xp_box(session)?.given.pop().ok_or("nothing was given out")?;
        for s in &g.shares {
            if let Some(ch) = self.campaign.character_mut(&s.character) {
                ch.xp = ch.xp.saturating_sub(s.xp);
            }
        }
        let text = format!("The XP of {} was taken back", g.time);
        self.campaign.log(text.clone());
        self.touch();
        Ok(text)
    }

    /// Characters whose XP is enough for a level they don't have, nor were
    /// given: their name and that level.
    pub fn xp_level_ups(&self) -> Vec<(String, u32)> {
        let rules = &self.library.rules;
        self.campaign.characters.iter().filter_map(|c| Some((c.name.clone(), rules.level_for_xp(c.xp))).filter(|(_, l)| *l > c.total_level() + c.level_ups)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Character, ClassLevel, Combatant};
    use crate::sessions::Session;
    use std::path::PathBuf;

    fn table() -> World {
        let mut w = World::new(vec![PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content")]);
        for id in ["ann", "bo", "cy"] {
            let mut c = Character::new(id, id);
            c.classes = vec![ClassLevel { class: "fighter".into(), level: 1, ..Default::default() }];
            w.campaign.characters.push(c);
        }
        w.campaign.sessions.push(Session { number: 1, notes: "They heard of an ogre and a troll.".into(), ..Default::default() });
        w
    }

    fn xp(w: &World) -> Vec<u32> {
        w.campaign.characters.iter().map(|c| c.xp).collect()
    }

    #[test]
    fn it_adds_up_gives_out_and_takes_back() {
        let mut w = table();
        assert_eq!(w.campaign.sessions[0].xp.total(), 0, "a name in the notes is nothing");
        w.xp_add(1, "ogre", 2).unwrap();
        w.xp_add(1, "ogre", 1).unwrap();
        w.xp_add(1, "goblin", 1).unwrap();
        assert!(w.xp_add(1, "nobody", 1).is_err() && w.xp_add(9, "ogre", 1).is_err());
        w.campaign.sessions[0].xp.other.push(XpOther { name: "The bridge".into(), xp: 51 });
        let b = &w.campaign.sessions[0].xp;
        assert_eq!((b.creatures.len(), b.total()), (2, 3 * 450 + 50 + 51));
        // Cy missed it: two shares, rounded down
        w.campaign.sessions[0].xp.out.push("cy".into());
        assert_eq!(w.xp_shares(1).1, 725);
        assert_eq!(xp(&w), [0, 0, 0], "nothing yet");
        w.xp_give(1).unwrap();
        assert_eq!(xp(&w), [725, 725, 0]);
        assert!(w.xp_give(1).is_err(), "not twice");
        assert_eq!(w.xp_level_ups(), [("ann".to_string(), 2), ("bo".to_string(), 2)]);
        assert_eq!(w.campaign.characters[0].total_level(), 1, "the level is the DM's to give");
        w.offer_level("ann", true).unwrap();
        assert_eq!(w.xp_level_ups().len(), 1);
        // more later: only that
        w.xp_add(1, "goblin", 2).unwrap();
        w.xp_give(1).unwrap();
        assert_eq!(xp(&w), [775, 775, 0]);
        // saved with the campaign
        let back: crate::Campaign = toml::from_str(&toml::to_string(&w.campaign).unwrap()).unwrap();
        assert_eq!(back.sessions, w.campaign.sessions);
        // taken back, last first, whatever else they earned
        w.campaign.characters[0].xp += 10;
        w.xp_undo(1).unwrap();
        assert_eq!(xp(&w), [735, 725, 0]);
        w.xp_undo(1).unwrap();
        assert_eq!(xp(&w), [10, 0, 0]);
        assert!(w.xp_undo(1).is_err());
        assert_eq!(w.campaign.sessions[0].xp.left(), 1551);
    }

    #[test]
    fn the_fights_creatures_go_in_once() {
        let mut w = table();
        for (id, kind) in [("o1", "ogre"), ("o2", "ogre"), ("g", "goblin"), ("pet", "wolf"), ("free", "wolf")] {
            let mut c = w.combatant_from_creature(kind, None).unwrap();
            c.id = id.into();
            w.campaign.encounter.combatants.push(c);
        }
        let ann = w.combatant_from_character("ann").unwrap();
        w.campaign.encounter.combatants.push(ann);
        w.campaign.encounter.combatants.push(Combatant { id: "odd".into(), name: "Odd thing".into(), hp: 1, ..Default::default() });
        // one Ann called, and one that broke free
        w.campaign.encounter.find_mut("pet").unwrap().summoned = Some(Box::new(crate::creature_summons::Summoned { by: "ann".into(), pc: "ann".into(), ..Default::default() }));
        w.campaign.encounter.find_mut("free").unwrap().summoned = Some(Box::new(crate::creature_summons::Summoned { by: "free".into(), ..Default::default() }));
        w.campaign.encounter.find_mut("o2").unwrap().hp = 0;
        let f = w.fight_xp();
        assert_eq!((f.creatures.len(), f.without.clone(), f.already), (2, vec!["Odd thing".to_string()], 0));
        assert_eq!(w.xp_from_fight(1).unwrap(), 3);
        assert_eq!(w.campaign.sessions[0].xp.total(), 950);
        assert!(w.xp_from_fight(1).is_err(), "not twice");
        // one that comes later still can
        let mut c = w.combatant_from_creature("ogre", None).unwrap();
        c.id = "o3".into();
        w.campaign.encounter.combatants.push(c);
        assert_eq!((w.xp_from_fight(1), w.fight_xp().already), (Ok(1), 4));
        assert_eq!(w.campaign.sessions[0].xp.creatures[0].count, 3);
    }

    #[test]
    fn some_are_worth_more_in_their_lair() {
        let mut w = table();
        let mut c = w.library.creatures["ogre"].clone();
        (c.id, c.name) = ("king".into(), "Ogre King".into());
        c.lair = Some(crate::creature_lairs::Lair { cr: "5".into(), ..Default::default() });
        w.library.creatures.insert("king".into(), c);
        assert!(w.worth_more_at_home("king") && !w.worth_more_at_home("ogre"));
        w.xp_add(1, "king", 1).unwrap();
        w.xp_lair(1, 0, true).unwrap();
        assert_eq!(w.campaign.sessions[0].xp.total(), 1800);
        // the box still adds up without the book, and the tick stays as it is
        w.library.creatures.remove("king");
        assert!(w.xp_lair(1, 0, false).is_err());
        assert_eq!(w.campaign.sessions[0].xp.total(), 1800);
    }
}
