//! A campaign's own files: what its party found out about the setting's
//! entries, and entries only this campaign has.
//!
//! A file can be sent to the setting. That never changes what the setting
//! says: the campaign's text goes in a box of its own on the entry
//! (`Entity::campaign_notes`), and sending again replaces only that box.

use crate::model::Campaign;
use crate::setting::{Alias, CampaignNote, Entity, Setting};
use crate::wikilinks::{rename_in, wikilinks, Piece, Target};
use crate::{Character, World};
use serde::{Deserialize, Serialize};

/// What a campaign's players know of an entry.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Knows {
    #[default]
    Nothing,
    /// Only by this alias (its id).
    Alias(String),
    Truth,
}

impl Knows {
    fn is_nothing(&self) -> bool {
        *self == Knows::Nothing
    }
}

/// An entry of the campaign's Files.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct CampaignFile {
    pub id: String,
    /// The setting's entry it is about; empty for one only the campaign has.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub entry: String,
    /// npc, location, … and the name. For a setting's entry these follow it,
    /// so the file still has them if the entry goes away.
    #[serde(rename = "type", default)]
    pub kind: String,
    #[serde(default)]
    pub name: String,
    #[serde(default, skip_serializing_if = "Knows::is_nothing")]
    pub knows: Knows,
    /// The campaign's own entry; unused for a setting's, which has its own.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// The creature whose numbers it uses, by id; unused for a setting's entry,
    /// which has its own. Only the DM sees it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub statblock: String,
    /// What this campaign found out, and what the DM notes about it here.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub findings: String,
    /// The id players get it under, once it was shared.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub share_id: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub aliases: Vec<Alias>,
    /// What the DM sent the players of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shared: Option<crate::journal::Shared>,
}

/// Whether the setting has what a campaign's file says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sent {
    /// Nothing written to send.
    Empty,
    No,
    /// It has an older version.
    Older,
    Yes,
}

/// An id for another alias of an entry.
pub fn new_alias_id(aliases: &[Alias]) -> String {
    (1..).map(|n| format!("a{n}")).find(|id| !aliases.iter().any(|a| a.id == *id)).unwrap_or_default()
}

fn same(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

/// Two texts one after the other.
fn joined(a: &str, b: &str) -> String {
    [a.trim(), b.trim()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n\n")
}

/// The campaign's text cut into words and links. A name no entry of the
/// setting has may be one of the campaign's own files.
pub fn pieces(setting: Option<&Setting>, files: &[CampaignFile], text: &str) -> Vec<Piece> {
    let none = Setting::default();
    let mut out = setting.unwrap_or(&none).pieces(text);
    for p in &mut out {
        if let Piece::Link { target, raw, .. } = p {
            if *target == Target::Missing {
                let name = wikilinks(raw).first().map(|l| l.target.clone()).unwrap_or_default();
                if let Some(f) = files.iter().find(|f| same(&f.name, &name)).or_else(|| files.iter().find(|f| f.aliases.iter().any(|a| same(&a.name, &name)))) {
                    *target = Target::File(f.id.clone());
                }
            }
        }
    }
    out
}

impl Campaign {
    pub fn file(&self, id: &str) -> Option<&CampaignFile> {
        self.files.iter().find(|f| f.id == id)
    }

    /// The campaign's file on an entry of the setting.
    pub fn file_on(&self, entry: &str) -> Option<&CampaignFile> {
        self.files.iter().find(|f| !f.entry.is_empty() && f.entry == entry)
    }

    /// Make an entry only this campaign has; returns its id.
    pub fn new_file(&mut self, kind: &str, name: &str) -> String {
        let base = Character::slug(&format!("{kind} {name}"));
        let id = (1..).map(|n| if n == 1 { base.clone() } else { format!("{base}_{n}") }).find(|id| self.file(id).is_none()).unwrap_or_default();
        self.files.push(CampaignFile { id: id.clone(), kind: kind.to_string(), name: name.trim().to_string(), ..Default::default() });
        id
    }

    /// Add an entry of the setting to the campaign's files; returns the
    /// file's id. One that is there already is kept as it is.
    pub fn add_entry(&mut self, e: &Entity) -> String {
        if let Some(f) = self.file_on(&e.id) {
            return f.id.clone();
        }
        let id = self.new_file(&e.kind, &e.name);
        if let Some(f) = self.files.last_mut() {
            f.entry = e.id.clone();
        }
        id
    }

    /// An entry or alias was renamed: links to it in the campaign's texts follow.
    pub fn rename_links(&mut self, old: &str, new: &str) {
        for s in &mut self.sessions {
            rename_in(&mut s.prep, old, new);
            rename_in(&mut s.notes, old, new);
        }
        for f in &mut self.files {
            rename_in(&mut f.description, old, new);
            rename_in(&mut f.findings, old, new);
            for a in &mut f.aliases {
                rename_in(&mut a.description, old, new);
                rename_in(&mut a.told, old, new);
            }
        }
    }

    /// Files on the setting's entries take on their names and types.
    pub(crate) fn follow_entries(&mut self, s: &Setting) -> bool {
        let mut changed = false;
        for f in &mut self.files {
            if let Some(e) = s.entity(&f.entry).filter(|e| e.name != f.name || e.kind != f.kind) {
                (f.name, f.kind) = (e.name.clone(), e.kind.clone());
                changed = true;
            }
        }
        changed
    }
}

impl World {
    /// Whether the setting's entry has this file's findings.
    pub fn file_sent(&self, id: &str) -> Sent {
        let Some(f) = self.campaign.file(id) else { return Sent::Empty };
        let Some(e) = self.setting.as_ref().and_then(|s| s.entity(&f.entry)) else { return Sent::No };
        match e.campaign_notes.iter().find(|n| n.campaign == self.campaign.key) {
            Some(n) if n.text.trim() == f.findings.trim() => Sent::Yes,
            Some(_) => Sent::Older,
            None if f.findings.trim().is_empty() => Sent::Empty,
            None => Sent::No,
        }
    }

    /// Send a file to the setting, or send what changed since: its findings
    /// go in the campaign's own box on the entry. A file only the campaign
    /// has becomes a new entry of the setting; if one of that name is there
    /// already, what the campaign says of it goes in the box and the
    /// entry stays as it was, but for aliases it didn't have.
    pub fn send_file(&mut self, id: &str) -> bool {
        let key = self.campaign.key.clone();
        let Some(s) = self.setting.as_mut() else { return false };
        let Some(f) = self.campaign.files.iter_mut().find(|f| f.id == id) else { return false };
        if key.is_empty() || f.name.trim().is_empty() {
            return false;
        }
        if s.entity(&f.entry).is_none() {
            match s.entity_named(&f.name).map(|e| e.id.clone()) {
                Some(there) => {
                    // its own words join the findings: the entry has a description
                    f.findings = joined(&std::mem::take(&mut f.description), &f.findings);
                    if let Some(e) = s.entities.iter_mut().find(|e| e.id == there) {
                        let block = std::mem::take(&mut f.statblock);
                        if e.statblock.is_empty() {
                            e.statblock = block;
                        }
                        for a in std::mem::take(&mut f.aliases) {
                            let known = e.aliases.iter().find(|x| same(&x.name, &a.name)).map(|x| x.id.clone());
                            let new = known.clone().unwrap_or_else(|| new_alias_id(&e.aliases));
                            if f.knows == Knows::Alias(a.id.clone()) {
                                // marked so a later alias with this id isn't taken for it
                                f.knows = Knows::Alias(format!("={new}"));
                            }
                            if known.is_none() {
                                e.aliases.push(Alias { id: new, ..a });
                            }
                        }
                        if let Knows::Alias(a) = &mut f.knows {
                            *a = a.trim_start_matches('=').to_string();
                        }
                    }
                    f.entry = there;
                }
                None => {
                    let base = Character::slug(&format!("{} {}", f.kind, f.name));
                    let new = (1..).map(|n| if n == 1 { base.clone() } else { format!("{base}_{n}") }).find(|i| s.entity(i).is_none()).unwrap_or_default();
                    s.entities.push(Entity { id: new.clone(), kind: f.kind.clone(), name: f.name.trim().to_string(), description: std::mem::take(&mut f.description), statblock: std::mem::take(&mut f.statblock), aliases: std::mem::take(&mut f.aliases), ..Default::default() });
                    f.entry = new;
                }
            }
        }
        let text = f.findings.trim().to_string();
        if let Some(e) = s.entities.iter_mut().find(|e| e.id == f.entry) {
            match e.campaign_notes.iter_mut().find(|n| n.campaign == key) {
                Some(_) if text.is_empty() => e.campaign_notes.retain(|n| n.campaign != key),
                Some(n) => n.text = text,
                None if text.is_empty() => {}
                None => e.campaign_notes.push(CampaignNote { campaign: key, text }),
            }
        }
        self.campaign.follow_entries(self.setting.as_ref().expect("checked above"));
        self.touch();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alias(id: &str, name: &str) -> Alias {
        Alias { id: id.into(), name: name.into(), description: "An old woman.".into(), told: "She sells herbs.".into() }
    }

    fn world() -> World {
        let mut w = World::new(Vec::new());
        w.campaign = Campaign::new("Webb");
        w.campaign.key = "webb".into();
        let mut s = Setting::new("Reach");
        s.entities.push(Entity { id: "hag".into(), kind: "npc".into(), name: "The Hag".into(), description: "A hag.".into(), dm_notes: "Weak to salt.".into(), aliases: vec![alias("a1", "Old Marta")], ..Default::default() });
        w.setting = Some(s);
        w
    }

    #[test]
    fn findings_go_in_the_campaigns_own_box() {
        let mut w = world();
        let hag = w.setting.as_ref().unwrap().entities[0].clone();
        let id = w.campaign.add_entry(&hag);
        assert_eq!(w.campaign.add_entry(&hag), id, "once");
        assert_eq!(w.file_sent(&id), Sent::Empty);
        w.campaign.files[0].findings = "She took a name.".into();
        assert_eq!(w.file_sent(&id), Sent::No);
        // another campaign's box
        let other = CampaignNote { campaign: "ash".into(), text: "She helped us.".into() };
        w.setting.as_mut().unwrap().entities[0].campaign_notes.push(other.clone());
        assert!(w.send_file(&id));
        assert_eq!(w.file_sent(&id), Sent::Yes);
        w.campaign.files[0].findings = "She gave it back.".into();
        assert_eq!(w.file_sent(&id), Sent::Older);
        w.send_file(&id);
        let e = &w.setting.as_ref().unwrap().entities[0];
        assert_eq!(e.campaign_notes, [other, CampaignNote { campaign: "webb".into(), text: "She gave it back.".into() }]);
        assert_eq!((&e.description, &e.dm_notes, &e.aliases), (&hag.description, &hag.dm_notes, &hag.aliases));
        let back: Entity = toml::from_str(&toml::to_string_pretty(e).unwrap()).unwrap();
        assert_eq!(back, *e, "saved with the setting");
        // cleared findings take only their box away
        w.campaign.files[0].findings.clear();
        w.send_file(&id);
        assert_eq!(w.setting.as_ref().unwrap().entities[0].campaign_notes.len(), 1);
    }

    #[test]
    fn a_file_of_the_campaigns_own_becomes_an_entry() {
        let mut w = world();
        let id = w.campaign.new_file("npc", "Henning");
        let f = &mut w.campaign.files[0];
        (f.description, f.findings, f.aliases, f.knows) = ("A miller.".into(), "Lost the mill.".into(), vec![alias("a1", "The Miller")], Knows::Alias("a1".into()));
        f.statblock = "mudling".into();
        w.send_file(&id);
        let s = w.setting.as_ref().unwrap();
        let e = s.entity("npc_henning").unwrap();
        assert_eq!(e.statblock, "mudling", "its stat block goes along");
        assert_eq!((e.description.as_str(), e.campaign_notes[0].text.as_str(), e.aliases.len()), ("A miller.", "Lost the mill.", 1));
        let f = w.campaign.file(&id).unwrap();
        assert_eq!((f.entry.as_str(), f.description.as_str(), &f.knows), ("npc_henning", "", &Knows::Alias("a1".into())));
    }

    #[test]
    fn a_name_the_setting_has_is_not_written_over() {
        let mut w = world();
        let id = w.campaign.new_file("npc", "the hag");
        let f = &mut w.campaign.files[0];
        (f.description, f.findings) = ("Lives in a mill.".into(), "Wants a name.".into());
        (f.aliases, f.knows) = (vec![alias("a1", "Granny"), alias("a2", "old marta")], Knows::Alias("a1".into()));
        w.campaign.files[0].statblock = "mudling".into();
        w.setting.as_mut().unwrap().entities[0].statblock = "witch".into();
        w.send_file(&id);
        let s = w.setting.as_ref().unwrap();
        assert_eq!(s.entities.len(), 1);
        let e = &s.entities[0];
        assert_eq!(e.statblock, "witch", "it keeps its own");
        assert_eq!((e.name.as_str(), e.description.as_str(), e.dm_notes.as_str()), ("The Hag", "A hag.", "Weak to salt."));
        assert_eq!(e.campaign_notes[0].text, "Lives in a mill.\n\nWants a name.");
        assert_eq!(e.aliases.iter().map(|a| (a.id.as_str(), a.name.as_str())).collect::<Vec<_>>(), [("a1", "Old Marta"), ("a2", "Granny")]);
        // it still points at Granny, whose id is another one here
        assert_eq!(w.campaign.files[0].knows, Knows::Alias("a2".into()));
        assert_eq!(w.campaign.files[0].name, "The Hag");
    }

    #[test]
    fn an_alias_links_to_its_entry_and_links_follow_a_new_name() {
        let mut w = world();
        w.campaign.new_file("npc", "Henning");
        w.campaign.sessions.push(crate::sessions::Session { number: 1, notes: "[[Old Marta]] met [[Henning]].".into(), ..Default::default() });
        let targets = |w: &World| -> Vec<Target> {
            let text = &w.campaign.sessions[0].notes;
            pieces(w.setting.as_ref(), &w.campaign.files, text).into_iter().filter_map(|p| if let Piece::Link { target, .. } = p { Some(target) } else { None }).collect()
        };
        assert_eq!(targets(&w), [Target::Entity("hag".into()), Target::File("npc_henning".into())]);
        w.setting.as_mut().unwrap().entities[0].aliases[0].name = "Granny".into();
        w.campaign.rename_links("Old Marta", "Granny");
        assert_eq!(w.campaign.sessions[0].notes, "[[Granny]] met [[Henning]].");
        assert_eq!(targets(&w)[0], Target::Entity("hag".into()));
        // a campaign without a setting links its own files
        w.setting = None;
        assert_eq!(targets(&w), [Target::Missing, Target::File("npc_henning".into())]);
    }

    #[test]
    fn files_are_saved_with_the_campaign() {
        let mut w = world();
        w.campaign.new_file("npc", "Henning");
        for knows in [Knows::Nothing, Knows::Truth, Knows::Alias("a1".into())] {
            w.campaign.files[0].knows = knows;
            w.campaign.files[0].aliases = vec![alias("a1", "The Miller")];
            let back: Campaign = toml::from_str(&toml::to_string_pretty(&w.campaign).unwrap()).unwrap();
            assert_eq!(back.files, w.campaign.files);
        }
    }
}
