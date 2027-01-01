//! Guides that belong to no campaign: books the DM writes on their own, each
//! for a setting or for none (a one-shot). Each is a folder in `guides/`,
//! laid out as a module is (`guide.toml`, and its pictures in `pictures/`),
//! and a campaign runs one the way it runs a module ([`crate::modules`]).
//!
//! Everything that works on a campaign's guide works on these too: for that
//! time [`World::with_guide`] puts the guide in an empty campaign's place.

use crate::guide::Guide;
use crate::model::{Campaign, Character};
use crate::modules::MINE;
use crate::setting::Setting;
use crate::World;
use std::path::{Path, PathBuf};

/// Where guides that were removed are kept, in `guides/`.
pub const REMOVED: &str = "_removed";

/// A guide of the DM's own.
#[derive(Debug, Clone, PartialEq)]
pub struct OwnGuide {
    /// Its folder's name.
    pub id: String,
    pub guide: Guide,
    /// Its folder.
    pub dir: PathBuf,
}

impl OwnGuide {
    /// What it is called among the modules.
    pub fn module(&self) -> String {
        format!("{MINE}{}", self.id)
    }

    pub fn name(&self) -> &str {
        Some(self.guide.title.trim()).filter(|t| !t.is_empty()).unwrap_or(&self.id)
    }
}

impl World {
    /// Read the guides in a folder. Returns a warning for each that can't be.
    pub fn load_guides(&mut self, dir: &Path) -> Vec<String> {
        let (found, warnings) = crate::modules::load_folder(dir, "");
        self.guides = found.into_iter().map(|m| OwnGuide { id: m.id, guide: m.guide, dir: m.dir }).collect();
        self.guides_dir = Some(dir.to_path_buf());
        warnings
    }

    pub fn own_guide(&self, id: &str) -> Option<&OwnGuide> {
        self.guides.iter().find(|g| g.id == id)
    }

    /// Start a guide, for a setting or (empty) for none. Returns its id.
    pub fn new_guide(&mut self, title: &str, setting: &str) -> Option<String> {
        let root = self.guides_dir.clone()?;
        let base = Some(Character::slug(title)).filter(|s| !s.is_empty()).unwrap_or_else(|| "guide".into());
        let free = |id: &String| self.own_guide(id).is_none() && !root.join(id).exists();
        let id = std::iter::once(base.clone()).chain((2..).map(|n| format!("{base}_{n}"))).find(free)?;
        let guide = Guide { title: title.trim().into(), setting: setting.into(), ..Default::default() };
        self.guides.push(OwnGuide { dir: root.join(&id), id: id.clone(), guide });
        self.touch();
        Some(id)
    }

    /// Take a guide away. Its folder moves to `guides/_removed/`.
    pub fn remove_guide(&mut self, id: &str) -> std::io::Result<()> {
        let Some(i) = self.guides.iter().position(|g| g.id == id) else { return Ok(()) };
        let (dir, root) = (self.guides[i].dir.clone(), self.guides_dir.clone().unwrap_or_default().join(REMOVED));
        if dir.exists() {
            std::fs::create_dir_all(&root)?;
            let to = std::iter::once(root.join(id)).chain((2..).map(|n| root.join(format!("{id}_{n}")))).find(|p| !p.exists()).unwrap_or_default();
            std::fs::rename(&dir, to)?;
        }
        self.guides.remove(i);
        self.touch();
        Ok(())
    }

    /// Work on a guide of the DM's own as if it were the campaign's: the
    /// campaign is set aside meanwhile, and the guide's setting is the open one.
    pub fn with_guide<R>(&mut self, id: &str, f: impl FnOnce(&mut World) -> R) -> Option<R> {
        let i = self.guides.iter().position(|g| g.id == id)?;
        let guide = std::mem::take(&mut self.guides[i].guide);
        let setting = guide.setting.clone();
        let open = self.guide_folder.replace(self.guides[i].dir.clone());
        let desk = Campaign { guide, setting: setting.clone(), ..Campaign::new("") };
        let campaign = std::mem::replace(&mut self.campaign, desk);
        let r = self.with_setting(&setting, f);
        let desk = std::mem::replace(&mut self.campaign, campaign);
        self.guide_folder = open;
        self.guides[i].guide = desk.guide;
        Some(r)
    }

    /// With a setting open, or none when `id` is empty, whatever the campaign
    /// is played in. What `f` changes in another setting is not kept.
    pub fn with_setting<R>(&mut self, id: &str, f: impl FnOnce(&mut World) -> R) -> R {
        let open = self.setting.as_ref().map_or("", |s| s.id.as_str());
        if open == id {
            // it may change while it is open, so a copy from before is no use
            self.other_setting = None;
            return f(self);
        }
        let other = if id.is_empty() {
            None
        } else {
            if self.other_setting.as_ref().is_none_or(|(had, _)| had != id) {
                let s: Option<Setting> = self.settings_dir.as_ref().and_then(|d| crate::save::load_setting(&d.join(id)).ok());
                self.other_setting = Some((id.to_string(), s));
            }
            self.other_setting.take().and_then(|(_, s)| s)
        };
        let mine = std::mem::replace(&mut self.setting, other);
        let r = f(self);
        let other = std::mem::replace(&mut self.setting, mine);
        if !id.is_empty() {
            self.other_setting = Some((id.to_string(), other));
        }
        r
    }

    /// The setting a module is for, when it is one of the DM's own guides.
    pub fn module_setting(&self, module: &str) -> Option<&str> {
        let g = self.own_guide(module.strip_prefix(MINE)?)?;
        Some(g.guide.setting.as_str()).filter(|s| !s.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::guide::{Thing, What};

    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("dnd-dm-own-guides-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_guide_is_written_without_a_campaign_and_read_again() {
        let dir = folder("write");
        let mut w = World { guides_dir: Some(dir.clone()), ..Default::default() };
        w.campaign.guide.add_chapter("The campaign's");
        let id = w.new_guide("The Mud Mill", "").unwrap();
        assert_eq!((id.as_str(), w.new_guide("The Mud Mill", "").unwrap().as_str()), ("the_mud_mill", "the_mud_mill_2"));
        w.with_guide(&id, |w| {
            assert!(w.campaign.guide.pages.is_empty() && w.setting.is_none());
            w.campaign.guide.add_chapter("The Wheel");
        });
        assert_eq!(w.campaign.guide.pages[0].title, "The campaign's", "the campaign is back");
        crate::save::save_guides(&w.guides).unwrap();
        let mut again = World::default();
        assert!(again.load_guides(&dir).is_empty());
        assert_eq!(again.guides, w.guides);
        // removed, its folder is still there
        again.remove_guide(&id).unwrap();
        assert!(again.own_guide(&id).is_none() && dir.join(REMOVED).join(&id).join("guide.toml").is_file());
        assert_eq!(World::default().load_guides(&dir).len(), 0);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_guide_shows_its_own_setting() {
        let dir = folder("setting");
        for id in ["marsh", "hills"] {
            crate::save::save_setting(&Setting { id: id.into(), name: id.to_uppercase(), ..Default::default() }, &dir.join(id)).unwrap();
        }
        let mut w = World { guides_dir: Some(dir.join("guides")), settings_dir: Some(dir.clone()), ..Default::default() };
        w.setting = Some(crate::save::load_setting(&dir.join("hills")).unwrap());
        let id = w.new_guide("Reeds", "marsh").unwrap();
        for _ in 0..2 {
            let name = w.with_guide(&id, |w| w.thing_name(&Thing::new(What::Setting, "marsh")));
            assert_eq!(name.flatten().as_deref(), Some("MARSH"));
            assert_eq!(w.setting.as_ref().unwrap().id, "hills");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn campaigns_run_the_same_guide_each_at_its_own_place() {
        let mut w = World { guides_dir: Some("none".into()), ..Default::default() };
        let id = w.new_guide("Reeds", "").unwrap();
        let module = w.own_guide(&id).unwrap().module();
        assert!(w.modules_to_open().is_empty(), "nothing in it to run");
        let (a, b) = w.with_guide(&id, |w| (w.campaign.guide.add_chapter("One"), w.campaign.guide.add_chapter("Two"))).unwrap();
        assert!(w.open_module(&module));
        w.campaign.modules[0].at = b.clone();
        let first = std::mem::replace(&mut w.campaign, Campaign::new("Other"));
        // read without running it: its pages can still be linked to
        assert!(w.book_pages().is_empty());
        assert_eq!(w.book_pages_and(&module).len(), 2);
        assert!(w.open_module(&module));
        assert_eq!((w.campaign.modules[0].at.as_str(), first.modules[0].at.as_str()), (a.as_str(), b.as_str()));
    }
}
