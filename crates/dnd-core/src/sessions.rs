//! A campaign's sessions, and what of the campaign its setting gets to know.
//!
//! Each session has the DM's prep and notes. The notes (never the prep) and
//! the campaign's events carry over to the setting it is played in, under the
//! campaign's name, so the world remembers what each campaign did in it.
//!
//! Events live in one place: the setting's timeline, marked with the
//! campaign's key, or `Campaign::events` while it has no setting. Notes live
//! in the campaign; the setting keeps a copy to read (`campaigns.toml`).

use crate::model::Campaign;
use crate::setting::{Calendar, GameDate, Setting};
use crate::{Character, World};
use serde::{Deserialize, Serialize};

/// One session of a campaign.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Session {
    /// Stays the same when an earlier session is deleted.
    pub number: u32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub title: String,
    /// The day it begins, in the game's calendar.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date: Option<GameDate>,
    /// What the DM plans for it. Never leaves the campaign.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub prep: String,
    /// What happened in it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub notes: String,
    /// The XP the party earned in it. Never leaves the campaign.
    #[serde(default, skip_serializing_if = "crate::xp_box::XpBox::is_empty")]
    pub xp: crate::xp_box::XpBox,
}

/// What a setting knows of a campaign played in it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct CampaignRecord {
    /// The campaign's key, which its events on the timeline carry.
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sessions: Vec<SessionRecord>,
}

/// A session's notes, as the setting keeps them.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct SessionRecord {
    pub number: u32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date: Option<GameDate>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub notes: String,
}

/// "Session 3" or "Session 3: The mill", in the setting's word for one.
pub fn session_name(word: &str, number: u32, title: &str) -> String {
    let word = if word.trim().is_empty() { "Session" } else { word.trim() };
    if title.trim().is_empty() {
        format!("{word} {number}")
    } else {
        format!("{word} {number}: {}", title.trim())
    }
}

impl Campaign {
    /// Notes from before there were sessions become the first one.
    pub fn notes_to_session(&mut self) {
        if self.notes.trim().is_empty() {
            return;
        }
        let notes = std::mem::take(&mut self.notes);
        match self.sessions.first_mut() {
            None => self.sessions.push(Session { number: 1, notes, ..Default::default() }),
            // written by an older app after there were sessions
            Some(s) if s.notes.trim().is_empty() => s.notes = notes,
            Some(s) => s.notes = format!("{}\n\n{notes}", s.notes.trim_end()),
        }
    }

    /// Start a session after the others; returns its number.
    pub fn new_session(&mut self, date: Option<GameDate>) -> u32 {
        let number = self.sessions.iter().map(|s| s.number).max().unwrap_or(0) + 1;
        self.sessions.push(Session { number, date, ..Default::default() });
        number
    }

    /// The session being played: the newest.
    pub fn current_session(&self) -> Option<u32> {
        self.sessions.iter().map(|s| s.number).max()
    }

    /// The sessions with notes, as a setting keeps them.
    pub fn session_records(&self) -> Vec<SessionRecord> {
        self.sessions.iter().filter(|s| !s.notes.trim().is_empty()).map(|s| SessionRecord { number: s.number, title: s.title.clone(), date: s.date.clone(), notes: s.notes.clone() }).collect()
    }

    /// Rewrite the dates kept in the campaign from one calendar to another.
    pub fn adopt_calendar(&mut self, from: &Calendar, to: &Calendar) {
        for d in self.date.iter_mut().chain(self.sessions.iter_mut().filter_map(|s| s.date.as_mut())).chain(self.events.iter_mut().map(|e| &mut e.date)) {
            *d = to.adopt(from, d);
        }
    }
}

impl Calendar {
    /// A date of another calendar in this one: the month in the same place of
    /// the year. A month this calendar has is kept.
    pub fn adopt(&self, from: &Calendar, d: &GameDate) -> GameDate {
        if self.month(&d.month).is_some() {
            return d.clone();
        }
        let Some(m) = from.months.iter().position(|m| m.id == d.month).and_then(|i| self.months.get(i.min(self.months.len().saturating_sub(1)))) else { return d.clone() };
        GameDate { year: d.year, month: m.id.clone(), day: d.day.clamp(1, m.days.max(1)) }
    }
}

impl Setting {
    /// A campaign's name by its key; a key with no record is shown as words.
    pub fn campaign_name(&self, id: &str) -> String {
        match self.campaigns.iter().find(|c| c.id == id) {
            Some(c) if !c.name.trim().is_empty() => c.name.clone(),
            _ => id.split(['_', '-']).filter(|w| !w.is_empty()).map(|w| {
                let mut c = w.chars();
                c.next().map(|f| f.to_uppercase().chain(c).collect::<String>()).unwrap_or_default()
            }).collect::<Vec<_>>().join(" "),
        }
    }

    fn event_id(&self, wanted: &str) -> String {
        let mut id = wanted.to_string();
        let mut n = 2;
        while self.timeline.iter().any(|e| e.id == id) {
            id = format!("{wanted}_{n}");
            n += 1;
        }
        id
    }
}

impl World {
    /// Bring the setting up to date with the campaign: its name, its
    /// sessions' notes, and the events it had before it was played here.
    /// `folder` is its save folder's name. True when something changed.
    pub fn carry_to_setting(&mut self, folder: &str) -> bool {
        let Some(s) = self.setting.as_mut() else { return false };
        let c = &mut self.campaign;
        let mut changed = false;
        if c.key.is_empty() {
            let base = if folder.is_empty() { Character::slug(&c.name) } else { folder.to_string() };
            if base.is_empty() {
                return false;
            }
            // another campaign may have had that folder name before it was renamed
            let taken = |id: &str| s.campaigns.iter().any(|r| r.id == id && r.name != c.name);
            let mut key = base.clone();
            let mut n = 2;
            while taken(&key) {
                key = format!("{base}_{n}");
                n += 1;
            }
            c.key = key;
            changed = true;
        }
        for mut e in std::mem::take(&mut c.events) {
            e.id = s.event_id(&e.id);
            e.campaign = c.key.clone();
            s.timeline.push(e);
            changed = true;
        }
        changed |= c.follow_entries(s);
        let record = CampaignRecord { id: c.key.clone(), name: c.name.clone(), sessions: c.session_records() };
        match s.campaigns.iter_mut().find(|r| r.id == c.key) {
            Some(r) if *r == record => {}
            Some(r) => {
                *r = record;
                changed = true;
            }
            None => {
                s.campaigns.push(record);
                changed = true;
            }
        }
        changed
    }

    /// The campaign leaves its setting for another: its notes go with it.
    /// Events that happened here and what it sent stay, and its name with them.
    pub fn leave_setting(&mut self) {
        let key = self.campaign.key.clone();
        let Some(s) = self.setting.as_mut() else { return };
        if key.is_empty() {
            return;
        }
        if s.timeline.iter().any(|e| e.campaign == key) || s.entities.iter().any(|e| e.campaign_notes.iter().any(|n| n.campaign == key)) {
            if let Some(r) = s.campaigns.iter_mut().find(|r| r.id == key) {
                r.sessions.clear();
            }
        } else {
            s.campaigns.retain(|r| r.id != key);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::setting::{Month, TimelineEvent, Visibility};

    fn event(title: &str, date: GameDate) -> TimelineEvent {
        TimelineEvent { id: "evt".into(), title: title.into(), date, kind: "history".into(), visibility: Visibility::Dm, campaign: String::new(), session: Some(1), entities: Vec::new(), description: String::new(), audio: Vec::new() }
    }

    #[test]
    fn old_notes_become_the_first_session() {
        let mut c: Campaign = toml::from_str("name = \"Webb\"\nnotes = \"Find the mill.\"\n").unwrap();
        c.notes_to_session();
        c.notes_to_session();
        assert!(c.notes.is_empty());
        assert_eq!((c.sessions.len(), c.sessions[0].number, c.sessions[0].notes.as_str()), (1, 1, "Find the mill."));
        assert_eq!((c.new_session(None), c.current_session()), (2, Some(2)));
        // numbers aren't used again for a session in the middle
        c.new_session(None);
        c.sessions.remove(1);
        assert_eq!(c.new_session(None), 4);
        let back: Campaign = toml::from_str(&toml::to_string_pretty(&c).unwrap()).unwrap();
        assert_eq!(back.sessions, c.sessions);
    }

    #[test]
    fn the_setting_gets_the_notes_and_events_but_not_the_prep() {
        let mut w = World::new(Vec::new());
        w.campaign = Campaign::new("Webb");
        let plain = Calendar::default();
        w.campaign.events.push(event("The mill burned", plain.first_day(3)));
        w.campaign.sessions.push(Session { number: 1, title: "The mill".into(), prep: "SECRET".into(), notes: "It burned.".into(), ..Default::default() });
        w.campaign.sessions.push(Session { number: 2, prep: "SECRET".into(), ..Default::default() });
        assert!(!w.carry_to_setting("webb"), "no setting, nothing to carry");
        let mut s = Setting::new("Reach");
        // an older campaign that was renamed after it took the key "webb"
        s.campaigns.push(CampaignRecord { id: "webb".into(), name: "Ash".into(), sessions: Vec::new() });
        s.timeline.push(event("Old", plain.first_day(1)));
        w.setting = Some(s);
        assert!(w.carry_to_setting("webb"));
        assert!(!w.carry_to_setting("webb"), "only once");
        assert!(w.campaign.events.is_empty());
        let s = w.setting.as_ref().unwrap();
        assert_eq!(w.campaign.key, "webb_2");
        assert_eq!((s.timeline[1].campaign.as_str(), s.timeline[1].id.as_str()), ("webb_2", "evt_2"));
        assert_eq!((s.campaign_name("webb_2"), s.campaign_name("old_road")), ("Webb".into(), "Old Road".into()));
        assert_eq!(s.campaigns[1].sessions.len(), 1);
        assert!(!format!("{s:?}").contains("SECRET"));
        // a new name keeps its events
        w.campaign.name = "Webb Returns".into();
        assert!(w.carry_to_setting("webb"));
        assert_eq!(w.setting.as_ref().unwrap().campaign_name("webb_2"), "Webb Returns");
        w.leave_setting();
        assert_eq!(w.setting.as_ref().unwrap().campaigns[1].sessions.len(), 0);
    }

    #[test]
    fn dates_follow_into_another_calendar() {
        let month = |id: &str, days| Month { id: id.into(), name: id.into(), days, festival: false, normal_temperature: None };
        let to = Calendar { months: vec![month("thaw", 30), month("gold", 20)], ..Default::default() };
        let from = Calendar::default();
        let d = |m: &str, day| GameDate { year: 5, month: m.into(), day };
        assert_eq!(to.adopt(&from, &d("january", 31)), d("thaw", 30));
        assert_eq!(to.adopt(&from, &d("december", 31)), d("gold", 20));
        assert_eq!(to.adopt(&from, &d("gold", 3)), d("gold", 3));
    }
}
