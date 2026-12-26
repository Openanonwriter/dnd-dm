//! Private messages between a player and the DM, and whispers in the game.
//!
//! Every character has one conversation with the DM. A whisper goes to other
//! characters, the party or an NPC: the whisperer rolls Dexterity (Stealth)
//! (a [`RollAsk`] of theirs), and every other character within earshot
//! compares their passive Perception with it. Meeting the roll, they hear
//! whispering; beating it by the campaign's margin, they hear the words. The
//! DM always gets the words, and sees how the creatures on the map fare.

use crate::asks::RollAsk;
use crate::model::CombatantKind;
use crate::World;
use serde::{Deserialize, Serialize};

/// Longest message or whisper, in characters.
pub const LONGEST: usize = 2000;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Post {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub messages: Vec<Message>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub whispers: Vec<Whisper>,
}

impl Post {
    pub fn is_empty(&self) -> bool {
        self.messages.is_empty() && self.whispers.is_empty()
    }
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// Written by the player or the DM.
    #[default]
    Said,
    /// A whisper's words: to this character, or overheard.
    Whisper,
    /// Only that someone whispered.
    Heard,
}

/// A line of a character's conversation with the DM.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Message {
    pub id: u64,
    /// Whose conversation it is in (a character id).
    pub character: String,
    #[serde(default)]
    pub kind: Kind,
    /// Written by the DM; else by the player (whispers come from the game).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub from_dm: bool,
    /// A whisper's: who whispered, and to whom ("you", "the party", a name).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub by: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub to: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub text: String,
    pub time: String,
    /// Seen by whoever it is for: the DM for what a player wrote, else the player.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub read: bool,
}

impl Message {
    /// For the DM to read (else for the player).
    pub fn for_dm(&self) -> bool {
        self.kind == Kind::Said && !self.from_dm
    }
}

/// Who a whisper is for.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum WhisperTo {
    #[default]
    Party,
    Characters { ids: Vec<String> },
    /// Someone the DM plays.
    Npc { name: String },
}


/// Who heard a whisper they weren't meant to, or a creature that didn't.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Overheard {
    pub name: String,
    pub passive: i32,
    /// The words (else only whispering, or for a creature perhaps nothing).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub words: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub heard: bool,
    /// A creature on the map: only the DM learns of it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub creature: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Whisper {
    pub id: u64,
    /// Who whispers (a character id).
    pub from: String,
    pub to: WhisperTo,
    pub text: String,
    pub time: String,
    /// The Stealth roll asked of the whisperer.
    pub ask: u64,
    /// What they rolled; until then nobody has heard it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total: Option<i64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub overheard: Vec<Overheard>,
    /// Seen by the DM.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub read: bool,
}

/// A character's conversation, as their app gets it.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct MessagesView {
    pub messages: Vec<Message>,
    /// The others in the party, to whisper to: id and name.
    #[serde(default)]
    pub party: Vec<(String, String)>,
    /// The DM allows whispers.
    #[serde(default)]
    pub whispers: bool,
}

impl MessagesView {
    pub fn unread(&self) -> usize {
        self.messages.iter().filter(|m| !m.read && !m.for_dm()).count()
    }
}

/// A player writes the DM, or has read what came.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct MessageReq {
    pub device_id: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub text: String,
    /// Everything for them so far has been read.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub read: bool,
}

/// A player whispers, or takes back a whisper not yet rolled for (`cancel`,
/// its roll's id).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct WhisperReq {
    pub device_id: String,
    #[serde(default)]
    pub to: WhisperTo,
    #[serde(default)]
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cancel: Option<u64>,
}

fn now() -> String {
    chrono::Local::now().format("%Y-%m-%d %H:%M").to_string()
}

fn clean(text: &str) -> Result<String, String> {
    let t = text.trim();
    if t.is_empty() {
        return Err("write something first".into());
    }
    Ok(t.chars().take(LONGEST).collect())
}

/// A creature's passive Perception, from its senses ("passive Perception 12").
fn passive_of(senses: &[String]) -> Option<i32> {
    senses.iter().find_map(|s| {
        let l = s.to_lowercase();
        let rest = &l[l.find("passive perception")? + "passive perception".len()..];
        rest.trim().split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()
    })
}

impl World {
    fn whisperer_name(&self, character: &str) -> String {
        self.campaign.character(character).map(|c| c.name.clone()).unwrap_or_else(|| character.to_string())
    }

    fn next_message(&self) -> u64 {
        self.campaign.post.messages.iter().map(|m| m.id).max().unwrap_or(0) + 1
    }

    fn post_message(&mut self, m: Message) {
        let id = self.next_message();
        self.campaign.post.messages.push(Message { id, time: now(), ..m });
    }

    /// A line in a character's conversation with the DM.
    pub fn send_message(&mut self, character: &str, from_dm: bool, text: &str) -> Result<(), String> {
        let text = clean(text)?;
        if self.campaign.character(character).is_none() {
            return Err("no such character".into());
        }
        self.post_message(Message { character: character.into(), from_dm, text, ..Default::default() });
        self.touch();
        Ok(())
    }

    /// Everything in a character's conversation has been seen: by the DM
    /// (what the player wrote) or by the player (the rest).
    pub fn read_messages(&mut self, character: &str, by_dm: bool) {
        let mut changed = false;
        for m in self.campaign.post.messages.iter_mut().filter(|m| m.character == character && !m.read && m.for_dm() == by_dm) {
            m.read = true;
            changed = true;
        }
        if by_dm {
            for w in self.campaign.post.whispers.iter_mut().filter(|w| w.from == character && !w.read && w.total.is_some()) {
                w.read = true;
                changed = true;
            }
        }
        if changed {
            self.touch();
        }
    }

    /// What the DM hasn't seen yet in a character's conversation (their
    /// messages and whispers).
    pub fn unread_by_dm(&self, character: &str) -> usize {
        let m = self.campaign.post.messages.iter().filter(|m| m.character == character && m.for_dm() && !m.read).count();
        m + self.campaign.post.whispers.iter().filter(|w| w.from == character && !w.read && w.total.is_some()).count()
    }

    pub fn messages_for(&self, character: &str) -> MessagesView {
        let messages = self.campaign.post.messages.iter().filter(|m| m.character == character).cloned().collect();
        let party = self.campaign.characters.iter().filter(|c| c.id != character).map(|c| (c.id.clone(), c.name.clone())).collect();
        MessagesView { messages, party, whispers: self.campaign.settings.whispers }
    }

    /// How a whisper's "to" reads, for someone other than whom it is to.
    pub fn whisper_to(&self, to: &WhisperTo) -> String {
        match to {
            WhisperTo::Party => "the party".into(),
            WhisperTo::Npc { name } => name.clone(),
            WhisperTo::Characters { ids } => {
                let names: Vec<String> = ids.iter().map(|i| self.whisperer_name(i)).collect();
                match names.len() {
                    0 => "nobody".into(),
                    1 => names[0].clone(),
                    n => format!("{} and {}", names[..n - 1].join(", "), names[n - 1]),
                }
            }
        }
    }

    /// A player whispers. Nobody hears it until they roll for it: the
    /// returned id is that roll's.
    pub fn whisper(&mut self, from: &str, to: WhisperTo, text: &str) -> Result<u64, String> {
        if !self.campaign.settings.whispers {
            return Err("your DM has turned whispers off".into());
        }
        let text = clean(text)?;
        if self.campaign.character(from).is_none() {
            return Err("no such character".into());
        }
        let to = match to {
            WhisperTo::Characters { mut ids } => {
                ids.retain(|i| i != from);
                ids.dedup();
                if ids.is_empty() || ids.iter().any(|i| self.campaign.character(i).is_none()) {
                    return Err("whisper to whom?".into());
                }
                WhisperTo::Characters { ids }
            }
            WhisperTo::Npc { name } if name.trim().is_empty() => return Err("whisper to whom?".into()),
            WhisperTo::Npc { name } => WhisperTo::Npc { name: name.trim().chars().take(80).collect() },
            WhisperTo::Party => WhisperTo::Party,
        };
        let (label, _) = self.roll_line(from, "skill:stealth").ok_or("your character has no Stealth")?;
        let asks = &self.campaign.asks;
        let ask = asks.iter().map(|x| x.id).max().unwrap_or(0) + 1;
        let id = self.campaign.post.whispers.iter().map(|w| w.id).max().unwrap_or(0) + 1;
        let reason = format!("To whisper to {}: anyone listening with a higher passive Perception may hear it.", self.whisper_to(&to));
        self.campaign.asks.push(RollAsk { id: ask, character: from.into(), roll: "skill:stealth".into(), label, reason, whisper: Some(id), ..Default::default() });
        self.campaign.post.whispers.push(Whisper { id, from: from.into(), to, text, time: now(), ask, ..Default::default() });
        self.touch();
        Ok(ask)
    }

    /// A whisper not rolled for yet is taken back (by its roll's id).
    pub fn take_back_whisper(&mut self, from: &str, ask: u64) -> Result<(), String> {
        let w = self.campaign.post.whispers.iter().position(|w| w.ask == ask && w.from == from && w.total.is_none()).ok_or("that whisper has been made")?;
        self.campaign.post.whispers.remove(w);
        self.campaign.asks.retain(|a| a.id != ask);
        self.touch();
        Ok(())
    }

    /// Who is near enough to hear the whisperer: everyone, unless both
    /// stand on the map.
    fn within_earshot(&self, from: &str, pos: Option<crate::grid::Pos>) -> bool {
        let at = |id: &str| self.pc_combatant(id).and_then(|c| self.campaign.encounter.find(&c).and_then(|c| c.pos));
        let (Some(a), Some(b)) = (at(from), pos) else { return true };
        let map = &self.campaign.map;
        crate::grid::distance_ft(a, b, self.campaign.settings.distance_rule, map.feet_per_square.max(1)) <= self.campaign.settings.whisper_feet as i32
    }

    /// The whisperer rolled: who hears what.
    pub(crate) fn whispered(&mut self, id: u64, total: i64) -> String {
        let Some(w) = self.campaign.post.whispers.iter().find(|w| w.id == id && w.total.is_none()).cloned() else { return String::new() };
        let by = self.whisperer_name(&w.from);
        let to_label = self.whisper_to(&w.to);
        let addressed: Vec<String> = match &w.to {
            WhisperTo::Party => self.campaign.characters.iter().map(|c| c.id.clone()).filter(|c| *c != w.from).collect(),
            WhisperTo::Characters { ids } => ids.clone(),
            WhisperTo::Npc { .. } => Vec::new(),
        };
        let margin = i64::from(self.campaign.settings.whisper_words);
        let mut overheard = Vec::new();
        let mut out = Vec::new();
        for c in &addressed {
            let to = if matches!(w.to, WhisperTo::Party) { "the party".to_string() } else { "you".to_string() };
            out.push(Message { character: c.clone(), kind: Kind::Whisper, by: by.clone(), to, text: w.text.clone(), ..Default::default() });
        }
        let others: Vec<String> = self.campaign.characters.iter().map(|c| c.id.clone()).filter(|c| *c != w.from && !addressed.contains(c)).collect();
        for c in others {
            let pos = self.pc_combatant(&c).and_then(|x| self.campaign.encounter.find(&x).and_then(|x| x.pos));
            if !self.within_earshot(&w.from, pos) {
                continue;
            }
            let Some(passive) = self.sheet(&c).map(|s| i64::from(s.passive_perception)) else { continue };
            let words = passive >= total + margin;
            if passive >= total {
                let (kind, text) = if words { (Kind::Whisper, w.text.clone()) } else { (Kind::Heard, String::new()) };
                out.push(Message { character: c.clone(), kind, by: by.clone(), to: to_label.clone(), text, ..Default::default() });
                overheard.push(Overheard { name: self.whisperer_name(&c), passive: passive as i32, words, heard: true, creature: false });
            }
        }
        // the creatures on the map, for the DM: only where the whisperer stands on it
        if self.pc_combatant(&w.from).and_then(|x| self.campaign.encounter.find(&x).and_then(|x| x.pos)).is_some() {
            for c in &self.campaign.encounter.combatants {
                let CombatantKind::Creature { template } = &c.kind else { continue };
                if c.hp <= 0 || !self.within_earshot(&w.from, c.pos) || c.pos.is_none() {
                    continue;
                }
                let passive = self.library.creatures.get(template).and_then(|m| passive_of(&m.senses)).unwrap_or(10);
                let p = i64::from(passive);
                overheard.push(Overheard { name: c.name.clone(), passive, words: p >= total + margin, heard: p >= total, creature: true });
            }
        }
        for m in out {
            self.post_message(m);
        }
        let mut said = vec![format!("whispers to {to_label} (Stealth {total}): \u{201c}{}\u{201d}", w.text)];
        let list = |f: &dyn Fn(&Overheard) -> bool| overheard.iter().filter(|o| f(o)).map(|o| format!("{} ({})", o.name, o.passive)).collect::<Vec<_>>().join(", ");
        for (what, l) in [("Heard the words", list(&|o| o.words)), ("Heard whispering", list(&|o| o.heard && !o.words)), ("Heard nothing", list(&|o| o.creature && !o.heard))] {
            if !l.is_empty() {
                said.push(format!("{what}: {l}."));
            }
        }
        if let Some(x) = self.campaign.post.whispers.iter_mut().find(|x| x.id == id) {
            x.total = Some(total);
            x.overheard = overheard;
        }
        said.join(" ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Combatant;
    use crate::Character;

    fn table() -> World {
        let mut w = World::new(Vec::new());
        // passive Perception 10 + Wisdom
        for (id, name, wis) in [("thia", "Thia", 10), ("borin", "Borin", 10), ("al", "Al", 18), ("bo", "Bo", 14)] {
            let mut c = Character::new(id, name);
            c.base_abilities.wis = wis;
            w.campaign.characters.push(c);
        }
        w
    }

    fn whisper(w: &mut World, to: WhisperTo, die: u32) -> String {
        let ask = w.whisper("thia", to, " Meet me at the mill. ").unwrap();
        let r = w.with_dice(&[die], |w| w.answer_ask("thia", ask)).unwrap().unwrap();
        r.text
    }

    fn got(w: &World, c: &str) -> Vec<(Kind, String)> {
        w.messages_for(c).messages.iter().map(|m| (m.kind, m.text.clone())).collect()
    }

    #[test]
    fn who_hears_a_whisper() {
        let mut w = table();
        // Stealth +0, passive Perception Borin 10, Bo 12, Al 14: a 12 is
        // met by Bo and Al, beaten by 5 by nobody
        whisper(&mut w, WhisperTo::Characters { ids: vec!["borin".into()] }, 12);
        assert_eq!(got(&w, "borin"), [(Kind::Whisper, "Meet me at the mill.".to_string())]);
        assert_eq!(got(&w, "bo"), [(Kind::Heard, String::new())]);
        assert_eq!(got(&w, "al"), [(Kind::Heard, String::new())]);
        assert!(got(&w, "thia").is_empty());
        let m = &w.messages_for("bo").messages[0];
        assert_eq!((m.by.as_str(), m.to.as_str()), ("Thia", "Borin"));
        // the roll and the words are the DM's alone
        let e = w.campaign.table.last().unwrap();
        assert!(e.text.is_empty() && e.dm_text.contains("Meet me at the mill") && e.dm_text.contains("Heard whispering: Al (14), Bo (12)"), "{}", e.dm_text);
        assert_eq!(w.unread_by_dm("thia"), 1);
        w.read_messages("thia", true);
        assert_eq!(w.unread_by_dm("thia"), 0);

        // a poor roll: Al beats it by 5 and hears the words
        let mut w = table();
        whisper(&mut w, WhisperTo::Npc { name: "Old Mara".into() }, 9);
        assert_eq!(got(&w, "al"), [(Kind::Whisper, "Meet me at the mill.".to_string())]);
        assert_eq!(got(&w, "bo"), [(Kind::Heard, String::new())]);
        assert_eq!(got(&w, "borin"), [(Kind::Heard, String::new())]);
        assert_eq!(w.messages_for("al").messages[0].to, "Old Mara");
        // the DM sets the margin
        let mut w = table();
        w.campaign.settings.whisper_words = 1;
        whisper(&mut w, WhisperTo::Npc { name: "Old Mara".into() }, 10);
        assert_eq!(got(&w, "bo")[0].0, Kind::Whisper);
        assert_eq!(got(&w, "borin")[0].0, Kind::Heard, "meets it only");
        // too quiet for anyone
        let mut w = table();
        whisper(&mut w, WhisperTo::Party, 20);
        for c in ["borin", "al", "bo"] {
            assert_eq!(got(&w, c), [(Kind::Whisper, "Meet me at the mill.".to_string())], "the party all get it");
        }
    }

    #[test]
    fn earshot_on_the_map_and_creatures() {
        use crate::grid::Pos;
        let mut w = table();
        let at = |w: &mut World, id: &str, kind: CombatantKind, x: i32| {
            w.campaign.encounter.combatants.push(Combatant { id: id.into(), name: id.into(), kind, hp: 7, pos: Some(Pos::new(x, 0)), ..Default::default() })
        };
        at(&mut w, "c_thia", CombatantKind::Pc { id: "thia".into() }, 0);
        at(&mut w, "c_al", CombatantKind::Pc { id: "al".into() }, 20);
        at(&mut w, "c_bo", CombatantKind::Pc { id: "bo".into() }, 3);
        at(&mut w, "Goblin 1", CombatantKind::Creature { template: "nobody-knows".into() }, 2);
        at(&mut w, "Goblin 2", CombatantKind::Creature { template: "nobody-knows".into() }, 30);
        whisper(&mut w, WhisperTo::Characters { ids: vec!["borin".into()] }, 9);
        assert!(got(&w, "al").is_empty(), "100 feet away");
        assert_eq!(got(&w, "bo")[0].0, Kind::Heard);
        // Borin has no token: he hears it, as anyone off the map would
        assert_eq!(got(&w, "borin")[0].0, Kind::Whisper);
        let wh = &w.campaign.post.whispers[0];
        let gob: Vec<_> = wh.overheard.iter().filter(|o| o.creature).map(|o| (o.name.as_str(), o.heard)).collect();
        assert_eq!(gob, [("Goblin 1", true)]);
        assert_eq!(passive_of(&["darkvision 60 ft.".into(), "passive Perception 12".into()]), Some(12));
    }

    #[test]
    fn messages_and_taking_a_whisper_back() {
        let mut w = table();
        assert!(w.send_message("thia", false, "   ").is_err());
        w.send_message("thia", false, "Can I pick the lock while they talk?").unwrap();
        w.send_message("thia", true, "Roll Sleight of Hand.").unwrap();
        let v = w.messages_for("thia");
        assert_eq!((v.messages.len(), v.unread(), w.unread_by_dm("thia")), (2, 1, 1));
        assert!(w.messages_for("al").messages.is_empty(), "only their own");
        assert_eq!(v.party.len(), 3);
        w.read_messages("thia", false);
        assert_eq!((w.messages_for("thia").unread(), w.unread_by_dm("thia")), (0, 1));
        // whispered but not rolled: nobody hears, and it can be taken back
        let ask = w.whisper("thia", WhisperTo::Party, "psst").unwrap();
        assert!(w.asks_for("thia")[0].whisper);
        assert!(w.messages_for("al").messages.is_empty());
        assert!(w.take_back_whisper("al", ask).is_err());
        w.take_back_whisper("thia", ask).unwrap();
        assert!(w.asks_for("thia").is_empty() && w.campaign.post.whispers.is_empty());
        // turned off
        w.campaign.settings.whispers = false;
        assert!(w.whisper("thia", WhisperTo::Party, "psst").is_err());
        assert!(w.whisper("thia", WhisperTo::Characters { ids: vec!["thia".into()] }, "x").is_err());
    }
}
