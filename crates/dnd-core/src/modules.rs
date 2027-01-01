//! Modules: adventures to run from their pages. A module is a book written
//! like the Campaign Guide ([`crate::guide`]), in a pack's
//! `dm/modules/<name>/guide.toml` with its pictures in `pictures/` beside it;
//! the campaign's own guide can be run too. The campaign keeps where the party
//! is in it, what is done and the DM's notes ([`Running`]); the module itself
//! is never changed. Only the DM has any of it.

use crate::guide::{Guide, Page, Thing, What};
use crate::model::{Currency, Encounter, MapState};
use crate::rng::Rng;
use crate::treasure::{self, Found, Haul, How, Valuable};
use crate::{Library, Now, World};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The folder in a pack's `dm/`.
pub const FOLDER: &str = "modules";
/// What the campaign's own guide is called among the modules.
pub const OWN: &str = "guide";
/// Before the id of a guide the DM wrote outside campaigns
/// ([`crate::own_guides`]), among the modules.
pub const MINE: &str = "my:";

/// A module a book brings.
#[derive(Debug, Clone, PartialEq)]
pub struct Module {
    /// Its folder's name.
    pub id: String,
    /// The book it is from, by name.
    pub book: String,
    pub guide: Guide,
    /// Its folder.
    pub dir: PathBuf,
}

/// The modules in a `modules/` folder, and a warning for each that can't be
/// read.
pub fn load_folder(dir: &Path, book: &str) -> (Vec<Module>, Vec<String>) {
    let (mut out, mut warnings) = (Vec::new(), Vec::new());
    let Ok(rd) = std::fs::read_dir(dir) else { return (out, warnings) };
    let mut folders: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    folders.sort();
    for d in folders {
        let id = d.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        if id.starts_with(['.', '_']) {
            continue;
        }
        let file = d.join("guide.toml");
        match std::fs::read_to_string(&file).map_err(|e| e.to_string()).and_then(|t| toml::from_str::<Guide>(&t).map_err(|e| e.to_string())) {
            Ok(mut guide) => {
                guide.normalize();
                if guide.title.trim().is_empty() {
                    guide.title = id.replace('_', " ");
                }
                out.push(Module { id, book: book.to_string(), guide, dir: d });
            }
            Err(e) => warnings.push(format!("{}: {e}", file.display())),
        }
    }
    (out, warnings)
}

/// A module the campaign is running.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Running {
    /// The module's id, or [`OWN`].
    pub module: String,
    /// Its title, to show should the module go away.
    pub name: String,
    /// The page the party is at.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub at: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub done: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub skipped: Vec<String>,
    /// The DM's notes, by page.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub notes: BTreeMap<String, String>,
    /// What was sent, shown or given already ([`used_key`]).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub used: Vec<String>,
}

/// How a page stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    Done,
    Skipped,
}

impl Running {
    pub fn mark(&self, page: &str) -> Option<Mark> {
        if self.done.iter().any(|p| p == page) {
            Some(Mark::Done)
        } else {
            self.skipped.iter().any(|p| p == page).then_some(Mark::Skipped)
        }
    }

    pub fn set_mark(&mut self, page: &str, mark: Option<Mark>) {
        self.done.retain(|p| p != page);
        self.skipped.retain(|p| p != page);
        match mark {
            Some(Mark::Done) => self.done.push(page.into()),
            Some(Mark::Skipped) => self.skipped.push(page.into()),
            None => {}
        }
    }
}

/// A thing on a page, in [`Running::used`].
pub fn used_key(page: &str, t: &Thing) -> String {
    format!("{page}: {}", t.written())
}

/// "ogre x2, wolf" as ids and how many.
pub fn counted(text: &str) -> Vec<(String, u32)> {
    text.split(", ").filter_map(|part| {
        let part = part.trim().trim_end_matches(',');
        let (name, n) = part.rsplit_once(" x").and_then(|(a, n)| Some((a.trim(), n.trim().parse::<u32>().ok()?))).unwrap_or((part, 1));
        (!name.is_empty()).then(|| (name.to_string(), n.clamp(1, 100)))
    }).collect()
}

/// The other way around.
pub fn counted_text(list: &[(String, u32)]) -> String {
    list.iter().map(|(id, n)| if *n == 1 { id.clone() } else { format!("{id} x{n}") }).collect::<Vec<_>>().join(", ")
}

/// A page's treasure, its dice rolled: coins ("2d6 gp"), items by id or name,
/// and anything with its worth ("Silver ring (25 gp)").
pub fn treasure_of(text: &str, lib: &Library, rng: &mut Rng) -> Haul {
    let mut h = Haul::default();
    for (what, count) in counted(text) {
        if let Some((dice, coin)) = what.rsplit_once(' ') {
            if let Some(n) = ["pp", "gp", "ep", "sp", "cp"].contains(&coin).then(|| treasure::amount(dice, How::Roll, rng)).flatten() {
                let n = n.saturating_mul(count);
                let mut c = Currency::default();
                match coin {
                    "pp" => c.pp = n as _,
                    "gp" => c.gp = n as _,
                    "ep" => c.ep = n as _,
                    "sp" => c.sp = n as _,
                    _ => c.cp = n as _,
                }
                treasure::add_coins(&mut h.coins, &c);
                continue;
            }
        }
        if let Some((name, value)) = what.strip_suffix(" gp)").and_then(|t| t.rsplit_once(" (")).and_then(|(n, v)| Some((n, v.parse::<u32>().ok()?))) {
            h.valuables.push(Valuable { name: name.into(), value, count, art: true });
            continue;
        }
        let id = Some(what.clone()).filter(|id| lib.items.contains_key(id)).or_else(|| treasure::find_item(lib, &what));
        let name = id.as_ref().and_then(|i| lib.items.get(i)).map_or(what, |i| i.name.clone());
        for _ in 0..count {
            h.items.push(Found { table: String::new(), name: name.clone(), id: id.clone(), base: None });
        }
    }
    h
}

/// The same in words, its dice not rolled.
pub fn treasure_words(text: &str, lib: &Library) -> Vec<String> {
    counted(text).into_iter().map(|(what, n)| {
        let name = lib.items.get(&what).map_or(what, |i| i.name.clone());
        if n > 1 { format!("{n} × {name}") } else { name }
    }).collect()
}

/// A page of the guide or a running module, for links from notes.
#[derive(Debug, Clone, PartialEq)]
pub struct PageRef {
    /// The page's id; `module/page` for a module's.
    pub link: String,
    pub title: String,
    /// The page it is under.
    pub under: String,
}

/// A title as a link can hold it.
fn plain_title(t: &str) -> String {
    t.chars().filter(|c| !matches!(c, '|' | '#' | '[' | ']')).collect::<String>().trim().to_string()
}

impl PageRef {
    /// Is it the page a link names: "Title", or "Chapter/Title"?
    pub fn named(&self, name: &str) -> bool {
        let same = |a: &str, b: &str| !a.is_empty() && a.to_lowercase() == b.trim().to_lowercase();
        same(&self.title, name) || same(&format!("{}/{}", self.under, self.title), name)
    }
}

impl World {
    /// A module's book, by its id.
    pub fn module_guide(&self, id: &str) -> Option<&Guide> {
        if id == OWN {
            return Some(&self.campaign.guide).filter(|g| !g.pages.is_empty());
        }
        if let Some(mine) = id.strip_prefix(MINE) {
            return self.own_guide(mine).map(|g| &g.guide).filter(|g| !g.pages.is_empty());
        }
        self.library.modules.iter().find(|m| m.id == id).map(|m| &m.guide).filter(|g| !g.pages.is_empty())
    }

    /// The folder its pictures are in.
    pub fn module_pictures(&self, id: &str) -> Option<PathBuf> {
        if id == OWN {
            return self.pictures_of_guide();
        }
        let dir = match id.strip_prefix(MINE) {
            Some(mine) => &self.own_guide(mine)?.dir,
            None => &self.library.modules.iter().find(|m| m.id == id)?.dir,
        };
        Some(dir.join(crate::guide::PICTURES))
    }

    /// The modules the campaign isn't running: id, title and book.
    pub fn modules_to_open(&self) -> Vec<(String, String, String)> {
        self.all_modules().into_iter().filter(|(id, ..)| !self.campaign.modules.iter().any(|r| r.module == *id)).collect()
    }

    /// Every module there is to read, the campaign's guide first, then the
    /// DM's other guides, then the books': id, title and book.
    pub fn all_modules(&self) -> Vec<(String, String, String)> {
        let own = self.module_guide(OWN).map(|g| (OWN.to_string(), if g.title.trim().is_empty() { self.campaign.name.clone() } else { g.title.clone() }, "Your Campaign Guide".to_string()));
        let books = self.library.modules.iter().map(|m| (m.id.clone(), m.guide.title.clone(), m.book.clone()));
        let mine = self.guides.iter().map(|g| (g.module(), g.name().to_string(), "Your guide".to_string()));
        own.into_iter().chain(mine).chain(books).filter(|(id, ..)| self.module_guide(id).is_some()).collect()
    }

    /// Start running one, at its first page.
    pub fn open_module(&mut self, id: &str) -> bool {
        let Some((_, name, _)) = self.modules_to_open().into_iter().find(|(m, ..)| m == id) else { return false };
        let at = self.module_guide(id).and_then(|g| g.pages.first()).map(|p| p.id.clone()).unwrap_or_default();
        self.campaign.modules.push(Running { module: id.into(), name, at, ..Default::default() });
        self.touch();
        true
    }

    /// The pages notes can link to: the guide's, then the running modules'.
    pub fn book_pages(&self) -> Vec<PageRef> {
        self.book_pages_and("")
    }

    /// The same, with those of a module that is only being read.
    pub fn book_pages_and(&self, module: &str) -> Vec<PageRef> {
        fn of<'a>(g: &'a Guide, prefix: String) -> impl Iterator<Item = PageRef> + 'a {
            g.pages.iter().enumerate().filter(|(_, p)| !p.title.trim().is_empty()).map(move |(i, p): (usize, &Page)| PageRef {
                link: format!("{prefix}{}", p.id),
                title: plain_title(&p.title),
                under: g.parent(i).map(|j| plain_title(&g.pages[j].title)).unwrap_or_default(),
            })
        }
        let mut out: Vec<PageRef> = of(&self.campaign.guide, String::new()).collect();
        let running = self.campaign.modules.iter().map(|r| r.module.as_str());
        let read = Some(module).filter(|m| !self.campaign.modules.iter().any(|r| r.module == *m));
        for m in running.chain(read).filter(|m| !m.is_empty() && *m != OWN) {
            if let Some(g) = self.module_guide(m) {
                out.extend(of(g, format!("{m}/")));
            }
        }
        out
    }

    /// Put a link to a module's page in the prep of the newest session.
    /// Returns the session's number.
    pub fn link_in_prep(&mut self, module: &str, page: &str) -> Result<u32, String> {
        let link = if module == OWN { page.to_string() } else { format!("{module}/{page}") };
        let pages = self.book_pages();
        let p = pages.iter().find(|p| p.link == link).ok_or("The page needs a title first")?;
        // the chapter too, when another page has the title
        let text = if pages.iter().filter(|q| q.named(&p.title)).count() > 1 && !p.under.is_empty() { format!("[[page:{}/{}|{}]]", p.under, p.title, p.title) } else { format!("[[page:{}]]", p.title) };
        let s = self.campaign.sessions.iter_mut().max_by_key(|s| s.number).ok_or("Make a session in Campaign notes first")?;
        if !s.prep.contains(&text) {
            let gap = if s.prep.trim().is_empty() { "" } else { "\n" };
            s.prep = format!("{}{gap}{text}", s.prep.trim_end());
        }
        let n = s.number;
        self.touch();
        Ok(n)
    }

    /// A book's map by `<book>/<id>`, or by its id alone.
    pub fn book_map(&self, id: &str) -> Option<&crate::book_maps::BookMap> {
        self.library.maps.iter().find(|m| format!("{}/{}", m.book, m.map.id) == id).or_else(|| self.library.maps.iter().find(|m| m.map.id == id))
    }

    /// The campaign's map for a page's: its own, or a book's, copied to the
    /// shelf the first time. Returns its id.
    pub fn shelve_map(&mut self, t: &Thing) -> Result<String, String> {
        match t.what {
            What::Map => self.map_by_id(&t.id).map(|m| m.id.clone()).ok_or("That map isn't in the campaign any more".into()),
            What::BookMap => {
                let m = self.book_map(&t.id).ok_or("That map isn't in your books")?.map.clone();
                let same = |c: &MapState| c.name == m.name && c.image == m.image && c.chapter == m.chapter;
                if let Some(c) = std::iter::once(&self.campaign.map).chain(&self.campaign.maps).find(|c| same(c)) {
                    return Ok(c.id.clone());
                }
                let id = self.campaign.add_map(m);
                self.touch();
                Ok(id)
            }
            _ => Err("Not a map".into()),
        }
    }

    /// Move the party to a page's map. Returns the map's name.
    pub fn play_map(&mut self, t: &Thing) -> Result<String, String> {
        let id = self.shelve_map(t)?;
        if self.campaign.map.id != id {
            let rules = self.library.rules.clone();
            if !self.campaign.switch_map(&id, |s| rules.size_squares(s)) {
                return Err("That map can't be opened".into());
            }
            self.update_explored();
            self.touch();
        }
        Ok(self.campaign.map.name.clone())
    }

    /// Prepare a page's fight with the future encounters. Returns its place
    /// there. A creature not in the library is left out, and named.
    pub fn prepare_fight(&mut self, name: &str, foes: &[(String, u32)]) -> Result<(usize, Vec<String>), String> {
        let mut e = Encounter { name: name.trim().into(), ..Default::default() };
        let mut without = Vec::new();
        for (id, n) in foes {
            if self.library.creatures.contains_key(id) {
                self.add_creatures(&mut e, id, *n);
            } else {
                without.push(id.clone());
            }
        }
        if e.combatants.is_empty() {
            return Err("None of its creatures are in your books".into());
        }
        self.campaign.future.push(e);
        self.touch();
        Ok((self.campaign.future.len() - 1, without))
    }

    /// Make a future encounter the current one, with the party in it. False,
    /// with nothing changed, when the current one has other creatures or notes:
    /// the DM says what happens to those.
    pub fn run_fight(&mut self, index: usize) -> bool {
        let now = &self.campaign.encounter;
        if index >= self.campaign.future.len() || !now.notes.trim().is_empty() || now.combatants.iter().any(|c| !c.with_party()) {
            return false;
        }
        // the party stays where it stands
        let name = self.campaign.future[index].name.clone();
        self.bring_encounter(index, Now::Join);
        self.campaign.encounter.name = name;
        self.add_party();
        self.touch();
        true
    }

    /// Put XP for something in the newest session's XP box. Returns the
    /// session's number.
    pub fn note_xp(&mut self, name: &str, xp: u32) -> Result<u32, String> {
        let s = self.campaign.sessions.iter_mut().max_by_key(|s| s.number).ok_or("Make a session in Campaign notes first")?;
        s.xp.other.push(crate::xp_box::XpOther { name: name.into(), xp });
        let n = s.number;
        self.touch();
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Creature, Item};

    fn world() -> World {
        let mut w = World::new(Vec::new());
        w.library = Library::default();
        for id in ["mud_imp", "reed_cat"] {
            w.library.creatures.insert(id.into(), Creature { id: id.into(), name: id.into(), hp: 5, ..Default::default() });
        }
        w.library.items.insert("mud_pie".into(), Item { id: "mud_pie".into(), name: "Mud Pie".into(), ..Default::default() });
        let page = |id: &str, title: &str, depth: u8| Page { id: id.into(), title: title.into(), depth, ..Default::default() };
        let guide = Guide { title: "Mud".into(), pages: vec![page("a", "One", 0), page("b", "Doors", 1), page("c", "Two", 0), page("d", "Doors", 1)], ..Default::default() };
        w.library.modules.push(Module { id: "mud".into(), book: "Mud Book".into(), guide, dir: "mud".into() });
        w
    }

    #[test]
    fn a_module_is_opened_and_marked() {
        let mut w = world();
        assert_eq!(w.modules_to_open().len(), 1, "an empty guide isn't one");
        assert!(w.open_module("mud") && !w.open_module("mud"));
        let r = &mut w.campaign.modules[0];
        assert_eq!((r.name.as_str(), r.at.as_str()), ("Mud", "a"));
        r.set_mark("a", Some(Mark::Skipped));
        r.set_mark("a", Some(Mark::Done));
        assert_eq!((r.mark("a"), r.skipped.len()), (Some(Mark::Done), 0));
        w.campaign.guide.add_chapter("Mine");
        assert_eq!(w.modules_to_open()[0].0, OWN);
        let text = toml::to_string(&w.campaign).unwrap();
        assert_eq!(toml::from_str::<crate::Campaign>(&text).unwrap().modules, w.campaign.modules);
    }

    #[test]
    fn a_page_is_linked_in_the_prep() {
        let mut w = world();
        w.open_module("mud");
        assert!(w.link_in_prep("mud", "a").is_err(), "no session yet");
        w.campaign.new_session(None);
        for p in ["a", "d", "a"] {
            w.link_in_prep("mud", p).unwrap();
        }
        assert_eq!(w.campaign.sessions[0].prep, "[[page:One]]\n[[page:Two/Doors|Doors]]");
        let pages = w.book_pages();
        assert_eq!(pages.iter().find(|p| p.named("two/doors")).unwrap().link, "mud/d");
    }

    #[test]
    fn a_fight_waits_when_others_are_there() {
        let mut w = world();
        assert_eq!(counted("mud_imp x2, reed_cat"), [("mud_imp".to_string(), 2), ("reed_cat".to_string(), 1)]);
        assert_eq!(counted_text(&counted("mud_imp x2, reed_cat")), "mud_imp x2, reed_cat");
        let (i, without) = w.prepare_fight("Door", &counted("mud_imp x2, nobody")).unwrap();
        assert_eq!(without, ["nobody"]);
        assert!(w.run_fight(i));
        assert_eq!((w.campaign.encounter.name.as_str(), w.campaign.encounter.combatants.len(), w.campaign.future.len()), ("Door", 2, 0));
        let (i, _) = w.prepare_fight("Next", &counted("reed_cat")).unwrap();
        assert!(!w.run_fight(i));
        assert_eq!((w.campaign.encounter.combatants.len(), w.campaign.future.len()), (2, 1));
        w.campaign.encounter = Encounter { notes: "They fled north".into(), ..Default::default() };
        assert!(!w.run_fight(i), "the notes would be lost");
        assert!(w.prepare_fight("None", &counted("nobody")).is_err());
    }

    #[test]
    fn a_books_map_is_copied_once() {
        let mut w = world();
        w.library.maps.push(crate::book_maps::BookMap { map: MapState { id: "cellar".into(), name: "Cellar".into(), ..MapState::new("Cellar", 12, 10) }, book: "Mud: maps".into(), image_path: None });
        let t = Thing::parse("{{book_map:Mud: maps/cellar}}").unwrap();
        let id = w.shelve_map(&t).unwrap();
        assert_eq!(w.shelve_map(&t).unwrap(), id);
        let shelf = w.campaign.maps.len();
        assert_eq!(w.play_map(&t).unwrap(), "Cellar");
        assert_eq!(w.play_map(&t).unwrap(), "Cellar");
        assert_eq!((w.campaign.map.id.as_str(), w.campaign.maps.len()), (id.as_str(), shelf));
        assert!(w.play_map(&Thing::new(What::BookMap, "gone")).is_err());
    }

    #[test]
    fn treasure_is_read_and_rolled() {
        let w = world();
        let h = treasure_of("50 gp, 2d6 sp, mud_pie x2, Silver ring (25 gp), An odd key", &w.library, &mut Rng::seeded(1));
        assert_eq!(h.coins.gp, 50);
        assert!((2..=12).contains(&h.coins.sp));
        assert_eq!((h.valuables[0].name.as_str(), h.valuables[0].value), ("Silver ring", 25));
        assert_eq!(h.items.iter().map(|i| (i.name.as_str(), i.id.is_some())).collect::<Vec<_>>(), [("Mud Pie", true), ("Mud Pie", true), ("An odd key", false)]);
        assert_eq!(treasure_words("2d6 sp, mud_pie x2", &w.library), ["2d6 sp", "2 × Mud Pie"]);
    }

    #[test]
    fn modules_load_from_a_books_dm_folder_only() {
        let dir = std::env::temp_dir().join(format!("dnd-dm-modules-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for (place, text) in [("dm/modules/mill", "[[pages]]\ntitle = \"In\"\n[[pages]]\ntitle = \"Out\"\n"), ("dm/modules/bad", "pages = 3"), ("modules/open", "title = \"Seen\"")] {
            std::fs::create_dir_all(dir.join(place)).unwrap();
            std::fs::write(dir.join(place).join("guide.toml"), text).unwrap();
        }
        std::fs::write(dir.join("pack.toml"), "name = \"Mill Book\"").unwrap();
        let w = World::new(vec![dir.clone()]);
        std::fs::remove_dir_all(&dir).unwrap();
        let m = &w.library.modules;
        assert_eq!(m.len(), 1);
        assert_eq!((m[0].id.as_str(), m[0].book.as_str(), m[0].guide.title.as_str()), ("mill", "Mill Book", "mill"));
        assert_ne!(m[0].guide.pages[0].id, m[0].guide.pages[1].id);
        assert_eq!(w.library.warnings.iter().filter(|t| t.contains("modules")).count(), 2, "{:?}", w.library.warnings);
    }
}
