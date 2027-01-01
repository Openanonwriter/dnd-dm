//! Personal scenes at death's door: text the DM wrote for each turn a death
//! save can take, sent to that character's player alone, and the second chance
//! at life the DM may offer a character who died.
//!
//! What waits for the DM, and what is on its way to a player, is on the
//! campaign's [`Desk`], so it is still there after a restart.

use crate::World;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Scenes by [`Moment::key`]; one without text isn't sent.
pub type DeathScenes = BTreeMap<String, String>;

/// Where a death save has brought the character.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Moment {
    /// The first or second success.
    Success(u32),
    /// The third success.
    Stable,
    /// The first or second failure.
    Failure(u32),
    /// The third failure.
    Dead,
    /// A natural 20: back up with 1 hit point.
    Twenty,
}

impl Moment {
    pub const ALL: [Moment; 7] = [Moment::Success(1), Moment::Success(2), Moment::Stable, Moment::Failure(1), Moment::Failure(2), Moment::Dead, Moment::Twenty];

    pub fn key(self) -> &'static str {
        match self {
            Moment::Success(n) => if n <= 1 { "success_1" } else { "success_2" },
            Moment::Stable => "success_3",
            Moment::Failure(n) => if n <= 1 { "failure_1" } else { "failure_2" },
            Moment::Dead => "failure_3",
            Moment::Twenty => "natural_20",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Moment::Success(n) => if n <= 1 { "1st success" } else { "2nd success" },
            Moment::Stable => "3rd success (stable)",
            Moment::Failure(n) => if n <= 1 { "1st failure" } else { "2nd failure" },
            Moment::Dead => "3rd failure (dead)",
            Moment::Twenty => "Natural 20 (back up)",
        }
    }
}

/// Another go at life, and what it costs.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct SecondChance {
    /// What the player reads.
    #[serde(default)]
    pub text: String,
    /// The consequence, written on the sheet when they accept.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub price: String,
    /// The player isn't told the consequence; it goes in the DM's notes.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub secret: bool,
    /// Hit points they come back with.
    #[serde(default = "one")]
    pub hp: i32,
}

fn one() -> i32 {
    1
}

/// A scene held for the DM to look over.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Waiting {
    pub id: u64,
    pub character: String,
    /// What the death save did, for the DM.
    pub moment: String,
    pub text: String,
}

/// A scene or an offer sent to a character's player and not answered yet.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Letter {
    pub id: u64,
    pub character: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offer: Option<SecondChance>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Desk {
    #[serde(default)]
    pub last_id: u64,
    /// What a player answered, until the DM has read it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub answers: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub waiting: Vec<Waiting>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub letters: Vec<Letter>,
}

impl Desk {
    pub fn is_empty(&self) -> bool {
        *self == Desk::default()
    }
    fn next(&mut self) -> u64 {
        self.last_id += 1;
        self.last_id
    }
}

/// A [`Letter`] as its player gets it.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct LetterView {
    pub id: u64,
    pub text: String,
    /// An offer of a second chance, to accept or refuse.
    #[serde(default)]
    pub offer: bool,
    /// What accepting costs, when the player may know.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub price: String,
    /// Hit points they would come back with.
    #[serde(default)]
    pub hp: i32,
}

/// A player's answer to a letter: `read`, `accept` or `refuse`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct LetterReq {
    pub device_id: String,
    pub id: u64,
    pub answer: String,
}

impl World {
    /// The scene this character has for a moment: its own, or the campaign's.
    pub fn death_scene(&self, character: &str, at: Moment) -> Option<String> {
        let has = |s: &DeathScenes| s.get(at.key()).filter(|t| !t.trim().is_empty()).cloned();
        has(&self.campaign.character(character)?.death_scenes).or_else(|| has(&self.campaign.settings.death_scenes))
    }

    /// A death save got here: send its scene, or put it before the DM first.
    pub(crate) fn play_death_scene(&mut self, character: &str, at: Moment) {
        let Some(text) = self.death_scene(character, at) else { return };
        let id = self.campaign.desk.next();
        self.campaign.desk.waiting.push(Waiting { id, character: character.into(), moment: at.label().into(), text });
        if !self.campaign.settings.death_scenes_ask {
            self.send_scene(id);
        }
    }

    fn name_of(&self, character: &str) -> String {
        self.campaign.character(character).map(|c| c.name.clone()).unwrap_or_default()
    }

    /// Send a scene that waits for the DM, as it reads now.
    pub fn send_scene(&mut self, id: u64) {
        let Some(i) = self.campaign.desk.waiting.iter().position(|s| s.id == id) else { return };
        let s = self.campaign.desk.waiting.remove(i);
        if !s.text.trim().is_empty() {
            let name = self.name_of(&s.character);
            // no text for the table: only the DM sees this line
            self.campaign.say_both(&name, String::new(), format!("gets the scene for {}: {}", s.moment, s.text.trim()), "info");
            self.campaign.desk.letters.push(Letter { id, character: s.character, text: s.text.trim().into(), offer: None });
        }
        self.touch();
    }

    /// Leave a waiting scene unsent.
    pub fn skip_scene(&mut self, id: u64) {
        self.campaign.desk.waiting.retain(|s| s.id != id);
        self.touch();
    }

    /// The second chance this character's player is thinking about.
    pub fn open_offer(&self, character: &str) -> Option<&SecondChance> {
        self.campaign.desk.letters.iter().filter(|l| l.character == character).find_map(|l| l.offer.as_ref())
    }

    /// Offer a dead character a second chance (in place of an earlier offer).
    pub fn offer_second_chance(&mut self, character: &str, offer: SecondChance) -> Result<(), String> {
        let ch = self.campaign.character(character).ok_or("no such character")?;
        if !ch.is_dead() {
            return Err(format!("{} isn't dead", ch.name));
        }
        if offer.text.trim().is_empty() && offer.price.trim().is_empty() {
            return Err("write the offer first".into());
        }
        let name = ch.name.clone();
        self.campaign.desk.letters.retain(|l| l.character != character || l.offer.is_none());
        let id = self.campaign.desk.next();
        self.campaign.say_both(&name, String::new(), "is offered a 2nd chance".into(), "info");
        self.campaign.desk.letters.push(Letter { id, character: character.into(), text: String::new(), offer: Some(offer) });
        self.touch();
        Ok(())
    }

    pub fn withdraw_second_chance(&mut self, character: &str) {
        self.campaign.desk.letters.retain(|l| l.character != character || l.offer.is_none());
        self.touch();
    }

    /// What this character's player has to read, oldest first.
    pub fn letters_for(&self, character: &str) -> Vec<LetterView> {
        self.campaign
            .desk
            .letters
            .iter()
            .filter(|l| l.character == character)
            .map(|l| match &l.offer {
                Some(o) => LetterView { id: l.id, text: o.text.trim().into(), offer: true, price: if o.secret { String::new() } else { o.price.trim().into() }, hp: o.hp.max(1) },
                None => LetterView { id: l.id, text: l.text.clone(), ..Default::default() },
            })
            .collect()
    }

    /// The player has read a letter, or answers an offer.
    pub fn answer_letter(&mut self, character: &str, id: u64, answer: &str) -> Result<(), String> {
        let i = self.campaign.desk.letters.iter().position(|l| l.id == id && l.character == character).ok_or("your DM took this back")?;
        let offer = self.campaign.desk.letters[i].offer.clone();
        match (&offer, answer) {
            (None, "read") | (Some(_), "accept" | "refuse") => {}
            _ => return Err("that isn't an answer to this".into()),
        }
        self.campaign.desk.letters.remove(i);
        let Some(o) = offer else {
            self.touch();
            return Ok(());
        };
        let max = self.sheet(character).map(|s| s.hp_max).unwrap_or(1).max(1);
        let ch = self.campaign.character_mut(character).ok_or("no such character")?;
        let name = ch.name.clone();
        if answer == "refuse" {
            self.campaign.say_both(&name, String::new(), "refuses the 2nd chance".into(), "info");
            let tell = if self.campaign.settings.hide_death_saves { " The others don't know: ☠ Dead on the Map screen tells them." } else { "" };
            self.campaign.desk.answers.push(format!("{name} refused the 2nd chance and stays dead.{tell}"));
            self.touch();
            return Ok(());
        }
        let hp = o.hp.clamp(1, max);
        crate::play::revive(ch, hp);
        let price = o.price.trim();
        if !price.is_empty() {
            if o.secret {
                if !ch.dm_notes.trim().is_empty() {
                    ch.dm_notes.push('\n');
                }
                ch.dm_notes.push_str(&format!("2nd chance: {price}"));
            } else {
                ch.consequences.push(price.to_string());
            }
        }
        self.sync_combatant_from_pc(character);
        let back = format!("is back up with {hp} hit point{}", if hp == 1 { "" } else { "s" });
        let full = if price.is_empty() { format!("takes the 2nd chance and {back}") } else { format!("takes the 2nd chance and {back}. The price: {price}") };
        self.campaign.say_both(&name, back.clone(), full, "info");
        let where_to = if price.is_empty() { "" } else if o.secret { " The price is in your DM notes for them." } else { " The price is on their sheet." };
        self.campaign.desk.answers.push(format!("{name} accepted the 2nd chance and {back}.{where_to}"));
        self.touch();
        Ok(())
    }

    /// An offer is gone once its character lives again some other way, and
    /// everything is for a character no longer here.
    pub(crate) fn settle_desk(&mut self) {
        if self.campaign.desk.letters.is_empty() && self.campaign.desk.waiting.is_empty() {
            return;
        }
        let here: Vec<(String, bool)> = self.campaign.characters.iter().map(|c| (c.id.clone(), c.is_dead())).collect();
        let dead = |id: &str| here.iter().find(|(c, _)| c == id).map(|(_, d)| *d);
        self.campaign.desk.letters.retain(|l| dead(&l.character).is_some_and(|d| d || l.offer.is_none()));
        self.campaign.desk.waiting.retain(|s| dead(&s.character).is_some());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;

    fn world() -> World {
        let mut w = World::new(Vec::new());
        let mut bo = Character::new("bo", "Bo");
        bo.death_scenes.insert("failure_1".into(), "Your mother calls.".into());
        bo.hp.current = 0;
        w.campaign.characters.push(bo);
        w.campaign.settings.death_scenes = [("failure_1".to_string(), "Cold.".to_string()), ("failure_2".into(), "Colder.".into()), ("success_1".into(), "Warm.".into()), ("success_2".into(), "  ".into())].into();
        w
    }

    /// Roll until the count is what we want to look at.
    fn roll_until(w: &mut World, start: (u32, u32), want: fn(&Character) -> bool) {
        for _ in 0..500 {
            let c = w.campaign.character_mut("bo").unwrap();
            c.hp.current = 0;
            c.conditions.clear();
            c.death_saves = DeathSaves { successes: start.0, failures: start.1 };
            w.campaign.desk = Desk::default();
            w.death_save("bo").unwrap();
            if want(w.campaign.character("bo").unwrap()) {
                return;
            }
        }
        panic!("never rolled it");
    }

    #[test]
    fn a_death_save_brings_its_scene() {
        let mut w = world();
        assert!(w.campaign.settings.death_scenes_ask, "the DM is asked first");
        roll_until(&mut w, (0, 0), |c| c.death_saves.failures == 1);
        assert_eq!(w.campaign.desk.waiting[0].text, "Your mother calls.", "its own before the campaign's");
        assert!(w.letters_for("bo").is_empty());
        let id = w.campaign.desk.waiting[0].id;
        w.campaign.desk.waiting[0].text = "Your mother calls twice.".into();
        w.send_scene(id);
        assert_eq!(w.letters_for("bo")[0].text, "Your mother calls twice.");
        assert!(w.campaign.table.last().unwrap().text.is_empty(), "nothing for the table");
        assert!(w.answer_letter("bo", id, "accept").is_err() && w.answer_letter("al", id, "read").is_err());
        w.answer_letter("bo", id, "read").unwrap();
        assert!(w.letters_for("bo").is_empty());

        // a natural 1 goes straight to the second failure; sent at once when the DM says so
        w.campaign.settings.death_scenes_ask = false;
        roll_until(&mut w, (0, 0), |c| c.death_saves.failures == 2);
        assert_eq!(w.letters_for("bo").iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), ["Colder."]);
        // an empty box sends nothing
        roll_until(&mut w, (1, 0), |c| c.death_saves.successes == 2);
        assert!(w.letters_for("bo").is_empty() && w.campaign.desk.waiting.is_empty());
    }

    #[test]
    fn a_second_chance_has_its_price() {
        let mut w = world();
        let offer = SecondChance { text: "Live again?".into(), price: "You cast no shadow.".into(), hp: 1, ..Default::default() };
        assert!(w.offer_second_chance("bo", offer.clone()).is_err(), "not dead yet");
        let die = |w: &mut World| {
            let c = w.campaign.character_mut("bo").unwrap();
            c.hp.current = 0;
            c.death_saves.failures = 3;
        };
        die(&mut w);
        w.offer_second_chance("bo", offer.clone()).unwrap();
        let l = w.letters_for("bo");
        assert!(l.len() == 1 && l[0].offer && l[0].price == "You cast no shadow.");
        w.answer_letter("bo", l[0].id, "refuse").unwrap();
        assert!(w.campaign.character("bo").unwrap().is_dead() && w.campaign.desk.answers[0].contains("refused"));

        w.offer_second_chance("bo", offer.clone()).unwrap();
        let id = w.letters_for("bo")[0].id;
        w.answer_letter("bo", id, "accept").unwrap();
        let c = w.campaign.character("bo").unwrap();
        assert!(!c.is_dead() && c.hp.current == 1 && c.death_saves == DeathSaves::default());
        assert!(w.player_sheet("bo").unwrap().features.iter().any(|f| f.description == "You cast no shadow."));
        assert!(!w.campaign.table.last().unwrap().text.contains("shadow"), "the others only see them get up");

        // a secret price: in the DM's notes, nowhere a player looks
        die(&mut w);
        w.offer_second_chance("bo", SecondChance { secret: true, price: "It remembers you.".into(), ..offer.clone() }).unwrap();
        let l = w.letters_for("bo");
        assert!(l[0].price.is_empty());
        w.answer_letter("bo", l[0].id, "accept").unwrap();
        let c = w.campaign.character("bo").unwrap();
        assert!(c.dm_notes.contains("It remembers you.") && c.consequences.len() == 1);
        let seen = format!("{:?}", (w.player_character(c), w.player_sheet("bo")));
        assert!(!seen.contains("remembers") && !seen.contains("Your mother calls"), "{seen}");

        // brought back some other way: the offer is gone
        die(&mut w);
        w.offer_second_chance("bo", offer).unwrap();
        crate::play::revive(w.campaign.character_mut("bo").unwrap(), 5);
        w.touch();
        assert!(w.open_offer("bo").is_none());
        // and all of it is saved with the campaign
        let text = toml::to_string(&w.campaign).unwrap();
        assert_eq!(toml::from_str::<Campaign>(&text).unwrap().desk, w.campaign.desk);
    }
}
