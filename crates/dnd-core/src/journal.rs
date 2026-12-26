//! The notes a player keeps for their character, and what the DM shared with
//! them to write on.
//!
//! The DM's text and the player's stay apart: what the DM shares (a
//! [`Shared`] copy of a campaign's file) is only ever read by the player,
//! whose own words about it are a [`JournalEntry`] that says which one it is
//! about. Sending a new version replaces the first and never the second.
//!
//! What goes to a player must not say more than the DM meant: a shared entry
//! has an id of its own that says nothing, and a link to something the player
//! wasn't given is sent as plain words.

use crate::campaign_files::{CampaignFile, Knows};
use crate::setting::{Calendar, Entity, GameDate, Setting, TimelineEvent, Visibility};
use crate::wikilinks::{audio_link, rename_in, wikilinks, Target};
use crate::{Character, World};
use serde::{Deserialize, Serialize};

/// The id of the entry that shows `Character::notes`: the one text players
/// had before they could make entries.
pub const NOTES: &str = "notes";
const MOST: usize = 1000;
const TEXT_LIMIT: usize = 20_000;

/// An entry the player wrote, or their own words on one the DM shared.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct JournalEntry {
    pub id: String,
    /// The DM's entry it is about ([`Given::id`]); empty for their own.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub given: String,
    #[serde(rename = "type", default)]
    pub kind: String,
    #[serde(default)]
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub text: String,
}

/// Something that happened, on the player's own timeline.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct JournalEvent {
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub text: String,
    pub date: GameDate,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Journal {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub entries: Vec<JournalEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub events: Vec<JournalEvent>,
}

/// What the DM sent players of a campaign's file. The file and the setting
/// may change afterwards: players keep this until the DM sends it again.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Shared {
    /// The characters it is for; `None` is everyone, whoever joins later too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<Vec<String>>,
    /// Goes up each time it is sent.
    pub seq: u64,
    /// No longer shared. Kept, for the name players knew it by.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stopped: bool,
    #[serde(rename = "type", default)]
    pub kind: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub text: String,
    /// Its picture, from the folder all settings are in; empty: not sent.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub picture: String,
}

impl Shared {
    fn names(&self, character: &str) -> bool {
        self.to.as_ref().is_none_or(|t| t.iter().any(|c| c == character))
    }
    pub fn is_for(&self, character: &str) -> bool {
        !self.stopped && self.names(character)
    }
}

/// A shared entry as its player gets it.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Given {
    pub id: String,
    pub seq: u64,
    #[serde(rename = "type", default)]
    pub kind: String,
    pub name: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub picture: bool,
}

/// What a player's app needs beside the notes themselves.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct JournalInfo {
    #[serde(default)]
    pub given: Vec<Given>,
    #[serde(default)]
    pub calendar: Calendar,
    #[serde(default)]
    pub today: Option<GameDate>,
}

fn same(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

fn cut(t: &mut String, most: usize) {
    if let Some((at, _)) = t.char_indices().nth(most) {
        t.truncate(at);
    }
}

/// An id that says nothing about what it is for, and that no other campaign
/// has: characters move between them with their notes.
fn new_share_id() -> String {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0));
    format!("dm-{:016x}", h.finish())
}

impl Journal {
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty() && self.events.is_empty()
    }

    fn new_id(&self) -> String {
        let ids = self.entries.iter().map(|e| &e.id).chain(self.events.iter().map(|e| &e.id));
        let n = ids.filter_map(|id| id.strip_prefix('n')?.parse::<u64>().ok()).max().unwrap_or(0);
        format!("n{}", n.saturating_add(1))
    }

    /// Make an entry; returns its id.
    pub fn add_entry(&mut self, kind: &str, name: &str) -> String {
        let id = self.new_id();
        self.entries.push(JournalEntry { id: id.clone(), kind: kind.into(), name: name.trim().into(), ..Default::default() });
        id
    }

    pub fn add_event(&mut self, date: GameDate, title: &str) -> String {
        let id = self.new_id();
        self.events.push(JournalEvent { id: id.clone(), date, title: title.trim().into(), text: String::new() });
        id
    }

    /// The player's own words on something the DM shared.
    pub fn on(&self, given: &str) -> &str {
        self.entries.iter().find(|e| e.given == given).map(|e| e.text.as_str()).unwrap_or_default()
    }

    /// Write on something the DM shared. Nothing written takes no entry.
    pub fn write_on(&mut self, g: &Given, text: &str) {
        if let Some(e) = self.entries.iter_mut().find(|e| e.given == g.id) {
            e.text = text.to_string();
        } else {
            let id = self.add_entry(&g.kind, &g.name);
            if let Some(e) = self.entries.iter_mut().find(|e| e.id == id) {
                (e.given, e.text) = (g.id.clone(), text.to_string());
            }
        }
        self.entries.retain(|e| e.given != g.id || !e.text.is_empty());
    }

    /// What the player's app sent takes the place of this, but a note the
    /// DM's app has joined to a shared entry meanwhile stays joined.
    pub fn take(&mut self, mut sent: Journal) {
        sent.entries.truncate(MOST);
        sent.events.truncate(MOST);
        for e in &mut sent.entries {
            cut(&mut e.name, 120);
            cut(&mut e.kind, 40);
            cut(&mut e.text, TEXT_LIMIT);
            if e.given.is_empty() {
                if let Some(old) = self.entries.iter().find(|o| o.id == e.id && !o.given.is_empty() && same(&o.name, &e.name)) {
                    e.given = old.given.clone();
                }
            }
        }
        for e in &mut sent.events {
            cut(&mut e.title, 200);
            cut(&mut e.text, TEXT_LIMIT);
        }
        *self = sent;
    }
}

/// Something was renamed: the links to it in all the player wrote follow.
pub fn rename_links(ch: &mut Character, old: &str, new: &str) {
    rename_in(&mut ch.notes, old, new);
    for e in &mut ch.journal.entries {
        rename_in(&mut e.text, old, new);
    }
    for e in &mut ch.journal.events {
        rename_in(&mut e.title, old, new);
        rename_in(&mut e.text, old, new);
    }
}

/// A character's notes as a little world of their own, so links, dates, the
/// timeline and the web work as they do in a setting. An entry's
/// `description` is the DM's text and its `dm_notes` the player's; `Lore`
/// marks the ones the DM shared.
pub fn as_setting(notes: &str, journal: &Journal, info: &JournalInfo) -> Setting {
    let mut s = Setting { calendar: info.calendar.clone(), ..Setting::new("Notes") };
    s.entities.push(Entity { id: NOTES.into(), kind: "note".into(), name: "My notes".into(), dm_notes: notes.into(), ..Default::default() });
    for g in &info.given {
        s.entities.push(Entity { id: g.id.clone(), kind: g.kind.clone(), name: g.name.clone(), description: g.text.clone(), dm_notes: journal.on(&g.id).into(), visibility: Visibility::Lore, ..Default::default() });
    }
    for e in &journal.entries {
        if e.given.is_empty() || !info.given.iter().any(|g| g.id == e.given) {
            s.entities.push(Entity { id: e.id.clone(), kind: e.kind.clone(), name: e.name.clone(), dm_notes: e.text.clone(), ..Default::default() });
        }
    }
    for e in &journal.events {
        let mut entities: Vec<String> = Vec::new();
        for l in wikilinks(&e.title).iter().chain(&wikilinks(&e.text)) {
            if let Target::Entity(id) = s.link_target(&l.target) {
                if !entities.contains(&id) {
                    entities.push(id);
                }
            }
        }
        s.timeline.push(TimelineEvent {
            id: e.id.clone(),
            title: e.title.clone(),
            date: e.date.clone(),
            kind: String::new(),
            visibility: Visibility::Lore,
            campaign: String::new(),
            session: None,
            entities,
            description: e.text.clone(),
            audio: Vec::new(),
        });
    }
    s
}

/// A text of the DM's with only the links its reader can follow: dates, and
/// entries by the names in `known`. Every other link is the words it shows.
pub fn for_reader(text: &str, cal: &Calendar, known: &[String]) -> String {
    let mut out = text.to_string();
    for l in wikilinks(text).iter().rev() {
        let keep = known.iter().any(|n| same(n, &l.target)) || cal.parse_date(&l.target).is_some();
        let shown = if audio_link(&l.target).is_some() { "" } else { l.shown() };
        if !keep {
            out.replace_range(l.range.clone(), shown);
        } else if !l.part.is_empty() {
            // the part named may be a secret of its own
            out.replace_range(l.range.clone(), &format!("[[{}|{shown}]]", l.target));
        }
    }
    out.trim().to_string()
}

impl World {
    /// What sharing a file would send now: its name, type and text as the
    /// players know it, and its picture. `Err` says why there is nothing.
    pub fn share_text(&self, f: &CampaignFile) -> Result<Shared, &'static str> {
        let e = self.setting.as_ref().and_then(|s| s.entity(&f.entry));
        let (name, text) = match &f.knows {
            Knows::Nothing => return Err("Choose what the players know first."),
            Knows::Alias(id) => {
                let a = e.map(|e| &e.aliases).unwrap_or(&f.aliases).iter().find(|a| a.id == *id).ok_or("That alias is gone: choose what the players know.")?;
                (&a.name, &a.told)
            }
            Knows::Truth => match e {
                Some(e) => (&e.name, &e.description),
                None => (&f.name, &f.description),
            },
        };
        if name.trim().is_empty() {
            return Err("It needs a name first.");
        }
        let picture = e.filter(|e| !e.image.trim().is_empty()).map(|e| format!("{}/{}", self.campaign.setting, e.image)).unwrap_or_default();
        Ok(Shared { kind: e.map(|e| &e.kind).unwrap_or(&f.kind).clone(), name: name.trim().into(), text: text.trim().into(), picture, ..Default::default() })
    }

    /// Share a file with these characters' players (`None`: everyone), or
    /// send it again as it is now. Players who knew it by another name find
    /// what they wrote, and their links, under the new one.
    pub fn share_file(&mut self, id: &str, to: Option<Vec<String>>, picture: bool) -> Result<(), &'static str> {
        let f = self.campaign.file(id).ok_or("That file is gone.")?;
        let mut now = self.share_text(f)?;
        if !picture {
            now.picture.clear();
        }
        let old = f.shared.clone();
        now.to = to;
        now.seq = old.as_ref().map(|o| o.seq).unwrap_or(0) + 1;
        let key = if f.share_id.is_empty() { new_share_id() } else { f.share_id.clone() };
        for ch in self.campaign.characters.iter_mut().filter(|c| now.is_for(&c.id)) {
            // only for who had it under that name: to others it would be news
            if let Some(o) = old.as_ref().filter(|o| o.names(&ch.id) && !same(&o.name, &now.name)) {
                rename_links(ch, &o.name, &now.name);
            }
            // a note they already kept under this name is about it
            if !ch.journal.entries.iter().any(|e| e.given == key) {
                if let Some(e) = ch.journal.entries.iter_mut().find(|e| e.given.is_empty() && same(&e.name, &now.name)) {
                    e.given = key.clone();
                }
            }
            for e in ch.journal.entries.iter_mut().filter(|e| e.given == key) {
                (e.name, e.kind) = (now.name.clone(), now.kind.clone());
            }
        }
        if let Some(f) = self.campaign.files.iter_mut().find(|f| f.id == id) {
            (f.share_id, f.shared) = (key, Some(now));
        }
        self.touch();
        Ok(())
    }

    /// Take a shared file back. What players wrote on it stays theirs.
    pub fn stop_sharing(&mut self, id: &str) {
        if let Some(s) = self.campaign.files.iter_mut().find(|f| f.id == id).and_then(|f| f.shared.as_mut()) {
            s.stopped = true;
            self.touch();
        }
    }

    /// What the DM shared with a character, and the calendar its dates are in.
    pub fn journal_info(&self, character: &str) -> JournalInfo {
        let calendar = self.setting.as_ref().map(|s| s.calendar.clone()).unwrap_or_default();
        let theirs: Vec<(&str, &Shared)> = self.campaign.files.iter().filter_map(|f| Some((f.share_id.as_str(), f.shared.as_ref()?))).filter(|(_, s)| s.is_for(character)).collect();
        let known: Vec<String> = theirs.iter().map(|(_, s)| s.name.clone()).collect();
        let given = theirs.iter().map(|(id, s)| Given { id: id.to_string(), seq: s.seq, kind: s.kind.clone(), name: s.name.clone(), text: for_reader(&s.text, &calendar, &known), picture: !s.picture.is_empty() }).collect();
        JournalInfo { given, today: self.setting.as_ref().and(self.campaign.date.clone()), calendar }
    }

    /// The picture of something shared with a character.
    pub fn given_picture(&self, character: &str, given: &str) -> Option<std::path::PathBuf> {
        let s = self.campaign.files.iter().find(|f| !given.is_empty() && f.share_id == given)?.shared.as_ref().filter(|s| s.is_for(character))?;
        let rel = std::path::Path::new(&s.picture);
        if s.picture.is_empty() || !rel.components().all(|c| matches!(c, std::path::Component::Normal(_))) {
            return None;
        }
        Some(self.settings_dir.as_ref()?.join(rel))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::setting::Alias;
    use crate::Campaign;

    fn world() -> World {
        let mut w = World::new(Vec::new());
        w.campaign = Campaign::new("Webb");
        w.campaign.setting = "reach".into();
        w.campaign.characters = vec![Character::new("bo", "Bo"), Character::new("al", "Al")];
        let mut s = Setting::new("Reach");
        let told = "Sells herbs at [[The Mill]] since [[3 March 12]]. Knows [[The Hag|an old friend]]. [[audio:Wind]]";
        let marta = Alias { id: "a1".into(), name: "Old Marta".into(), description: "Secretly [[The Hag]].".into(), told: told.into() };
        s.entities.push(Entity {
            id: "npc_the_hag".into(),
            kind: "npc".into(),
            name: "The Hag".into(),
            description: "She eats names.".into(),
            dm_notes: "Weak to salt.".into(),
            image: "pictures/npc_the_hag.png".into(),
            aliases: vec![marta],
            ..Default::default()
        });
        s.entities.push(Entity { id: "mill".into(), kind: "location".into(), name: "The Mill".into(), description: "By the river.".into(), ..Default::default() });
        for e in &s.entities {
            w.campaign.add_entry(e);
        }
        for f in &mut w.campaign.files {
            f.findings = "The party suspects her.".into();
        }
        w.setting = Some(s);
        w
    }

    fn sent(w: &World, who: &str) -> String {
        toml::to_string(&w.journal_info(who)).unwrap()
    }

    #[test]
    fn an_alias_gives_nothing_away() {
        let mut w = world();
        let id = w.campaign.files[0].id.clone();
        assert!(w.share_file(&id, None, false).is_err(), "nothing known, nothing sent");
        w.campaign.files[0].knows = Knows::Alias("a1".into());
        assert!(w.journal_info("bo").given.is_empty(), "not until it is shared");
        w.share_file(&id, Some(vec!["bo".into()]), false).unwrap();
        assert!(w.journal_info("al").given.is_empty(), "only for Bo");
        let g = w.journal_info("bo").given.remove(0);
        assert_eq!((g.name.as_str(), g.text.as_str(), g.picture), ("Old Marta", "Sells herbs at The Mill since [[3 March 12]]. Knows an old friend.", false));
        let raw = sent(&w, "bo").to_lowercase();
        for secret in ["hag", "salt", "suspects", "secretly", "alias"] {
            assert!(!raw.contains(secret), "{secret} in {raw}");
        }
        // a change is the DM's until it is sent
        w.setting.as_mut().unwrap().entities[0].aliases[0].told = "Gone.".into();
        assert!(sent(&w, "bo").contains("herbs"));
        w.share_file(&id, None, false).unwrap();
        assert!(sent(&w, "al").contains("Gone."));
    }

    #[test]
    fn links_between_shared_entries_work() {
        let mut w = world();
        let ids: Vec<String> = w.campaign.files.iter().map(|f| f.id.clone()).collect();
        (w.campaign.files[0].knows, w.campaign.files[1].knows) = (Knows::Alias("a1".into()), Knows::Truth);
        w.share_file(&ids[0], None, false).unwrap();
        w.share_file(&ids[1], Some(vec!["al".into()]), true).unwrap();
        assert!(sent(&w, "al").contains("[[The Mill]]") && !sent(&w, "bo").contains("[[The Mill]]"));
        assert!(w.given_picture("al", &w.campaign.files[1].share_id).is_none(), "the mill has none");
    }

    #[test]
    fn what_the_player_wrote_outlives_the_secret() {
        let mut w = world();
        let id = w.campaign.files[0].id.clone();
        // Bo had a note on her already
        let bo = &mut w.campaign.characters[0];
        let n = bo.journal.add_entry("npc", "old marta");
        bo.journal.entries[0].text = "Smells of salt.".into();
        bo.notes = "Ask [[Old Marta]] about the river.".into();
        w.campaign.files[0].knows = Knows::Alias("a1".into());
        w.share_file(&id, None, false).unwrap();
        let key = w.campaign.files[0].share_id.clone();
        assert_eq!(w.campaign.characters[0].journal.on(&key), "Smells of salt.");
        // the truth comes out
        w.campaign.files[0].knows = Knows::Truth;
        w.settings_dir = Some("settings".into());
        w.share_file(&id, None, true).unwrap();
        let bo = &w.campaign.characters[0];
        assert_eq!((bo.notes.as_str(), bo.journal.on(&key), bo.journal.entries[0].id.as_str()), ("Ask [[The Hag]] about the river.", "Smells of salt.", n.as_str()));
        let info = w.journal_info("bo");
        assert_eq!(info.given.len(), 1, "one entry, not two");
        let s = as_setting(&bo.notes, &bo.journal, &info);
        assert_eq!(s.entities.len(), 2);
        assert_eq!(s.backlinks(&key).len(), 1);
        assert!(w.given_picture("bo", &key).unwrap().ends_with("reach/pictures/npc_the_hag.png"));
        assert!(!sent(&w, "bo").contains("npc_the_hag"));
        // saved with the campaign and the character
        let back: Campaign = toml::from_str(&toml::to_string_pretty(&w.campaign).unwrap()).unwrap();
        assert_eq!(back.files, w.campaign.files);
        // taken back: the DM's words go, the player's stay
        w.stop_sharing(&id);
        let info = w.journal_info("bo");
        assert!(info.given.is_empty() && w.given_picture("bo", &key).is_none());
        let bo = &w.campaign.characters[0];
        let s = as_setting(&bo.notes, &bo.journal, &info);
        assert_eq!((s.entities[1].name.as_str(), s.entities[1].description.as_str(), s.entities[1].dm_notes.as_str()), ("The Hag", "", "Smells of salt."));
    }

    #[test]
    fn the_players_notes_make_a_timeline_and_a_web() {
        let mut ch = Character::new("bo", "Bo");
        let j = &mut ch.journal;
        let mill = j.add_entry("location", "The Mill");
        j.entries[0].text = "Burned on [[3 March 12]].".into();
        let e = j.add_event(GameDate { year: 12, month: "march".into(), day: 4 }, "We fled");
        assert_ne!(mill, e);
        j.events[0].text = "From [[The Mill]].".into();
        let s = as_setting("See [[the mill]] and [[Nobody]].", j, &JournalInfo::default());
        assert_eq!(s.text_connections(), [(NOTES.to_string(), mill.clone())]);
        assert_eq!(s.timeline[0].entities, [mill]);
        assert_eq!(s.date_mentions().len(), 1);
        assert_eq!(s.link_target("Nobody"), Target::Missing);
        let back: Character = toml::from_str(&toml::to_string_pretty(&ch).unwrap()).unwrap();
        assert_eq!(back.journal, ch.journal);
    }

    #[test]
    fn a_note_joined_to_a_shared_entry_stays_joined() {
        let mut kept = Journal::default();
        kept.add_entry("npc", "Marta");
        let late = kept.clone();
        kept.entries[0].given = "dm-1".into();
        kept.take(late);
        assert_eq!(kept.entries[0].given, "dm-1");
        let g = Given { id: "dm-1".into(), ..Default::default() };
        kept.write_on(&g, "Hm.");
        assert_eq!((kept.entries.len(), kept.on("dm-1")), (1, "Hm."));
        kept.write_on(&g, "");
        assert!(kept.is_empty());
    }
}
