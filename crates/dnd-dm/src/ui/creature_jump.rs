//! Following a creature's name from a text (its lore, or the DM's notes) to
//! that creature, and back again.

use crate::app::{DmApp, View};
use crate::ui::creature_lore::Act;
use crate::ui::{campaign, content, theme};
use dnd_core::creature_links::{about, search};
use dnd_core::works_with::WorksWith;
use dnd_core::Library;

/// A name clicked in a text.
#[derive(Debug, Clone, PartialEq)]
pub struct Go {
    /// The creatures it can mean. Several are asked about.
    pub ids: Vec<String>,
    /// The creature whose lore was read in the list, to name the way back.
    pub reading: String,
}

/// Where a link was followed from.
#[derive(Clone)]
struct Place {
    view: View,
    tab: campaign::Tab,
    label: String,
    /// The creature open there, and on which tab.
    creature: Option<(String, content::CreatureTab)>,
    /// The creature the link led to.
    to: String,
}

#[derive(Default)]
pub struct Jumps {
    /// Set where a link is drawn, and followed once the screen is drawn.
    pub go: Option<Go>,
    pub back: bool,
    /// Its stat block was asked for, not its lore.
    pub stats: bool,
    /// A change to a creature's Works with (its id first), made the same way.
    pub change: Option<(String, Act)>,
    asking: Option<Go>,
    trail: Vec<Place>,
}

impl Jumps {
    /// Something clicked in the lore of a creature. `reading`: its name, when
    /// it is read in the list.
    pub fn clicked(&mut self, id: &str, reading: String, act: Act) {
        match act {
            Act::Go(ids) => self.go = Some(Go { ids, reading }),
            act => self.change = Some((id.to_string(), act)),
        }
    }

    /// A creature's name clicked in the DM's notes.
    pub fn go_to(&mut self, ids: Vec<String>) {
        self.go = Some(Go { ids, reading: String::new() });
    }

    /// The way back from this creature, by name. The trail ends when another
    /// one was opened in some other way.
    pub fn way_back(&mut self, open: Option<&str>) -> Option<&str> {
        if self.trail.last().is_some_and(|p| Some(p.to.as_str()) != open) {
            self.trail.clear();
        }
        self.trail.last().map(|p| p.label.as_str())
    }
}

fn name_of(app: &DmApp, id: &str) -> Option<String> {
    app.world.read().unwrap().library.creatures.get(id).map(|c| c.name.clone())
}

/// Open the creature, unless what is being edited there can't be saved.
fn follow(app: &mut DmApp, id: &str, reading: &str) {
    let stats = std::mem::take(&mut app.jumps.stats);
    let tab = {
        let w = app.world.read().unwrap();
        let Some(c) = w.library.creatures.get(id) else { return };
        let lore = !stats && crate::ui::creature_lore::any(&w.library, c);
        if lore { content::CreatureTab::Lore } else { content::CreatureTab::Stats }
    };
    let here = app.view;
    let open = app.creatures.selected.clone().filter(|_| here == View::Creatures);
    if open.as_deref() == Some(id) {
        app.creatures.creature_tab = tab;
        return;
    }
    let place = Place {
        view: here,
        tab: app.campaign.tab,
        label: match &open {
            Some(o) => name_of(app, o).unwrap_or_default(),
            None if here == View::Creatures => reading.to_string(),
            None if here == View::Setting => "Setting".into(),
            None => match app.campaign.tab {
                campaign::Tab::Files => "Files".into(),
                campaign::Tab::Timeline => "Timeline".into(),
                _ => "Campaign notes".into(),
            },
        },
        creature: open.clone().map(|o| (o, app.creatures.creature_tab)),
        to: id.to_string(),
    };
    app.jumps.way_back(open.as_deref());
    app.view = View::Creatures;
    if content::open_creature(app, Some((id, tab))) {
        app.jumps.trail.push(place);
    }
}

fn back(app: &mut DmApp) {
    let Some(p) = app.jumps.trail.last().cloned() else { return };
    // one deleted since: its list instead
    let creature = p.creature.as_ref().filter(|(id, _)| name_of(app, id).is_some());
    if content::open_creature(app, creature.map(|(id, tab)| (id.as_str(), *tab))) {
        app.jumps.trail.pop();
        app.view = p.view;
        app.campaign.tab = p.tab;
    }
}

fn save(homebrew: &std::path::Path, list: &WorksWith) -> anyhow::Result<()> {
    std::fs::create_dir_all(homebrew)?;
    Ok(std::fs::write(homebrew.join(dnd_core::works_with::FILE), toml::to_string_pretty(list)?)?)
}

/// Change a creature's Works with, and save it in the homebrew folder.
fn change(app: &mut DmApp, id: &str, act: Act) {
    let list = {
        let mut w = app.world.write().unwrap();
        let list = &mut w.library.works_with;
        match act {
            Act::Go(_) => return,
            Act::Add(who) => list.add(id, &who),
            Act::Remove(who) => list.remove(id, &who),
            Act::PutBack { who, named: true } => list.put_back(id, &who),
            Act::PutBack { who, named: false } => list.add(id, &who),
        }
        list.clone()
    };
    if app.no_save {
        return;
    }
    let dir = content::homebrew_dir(app);
    if let Err(e) = save(&dir, &list) {
        app.set_status(format!("Works with isn't saved in {}: {e:#}", dir.display()), true);
    }
}

/// A button that opens a box to search the creatures in. Returns the one
/// picked.
pub fn search_menu(ui: &mut egui::Ui, salt: impl std::hash::Hash, button: &str, lib: &Library, not: &[&str]) -> Option<String> {
    let key = egui::Id::new(("creature_search", salt));
    let mut picked = None;
    ui.menu_button(button, |ui| {
        ui.set_width(360.0);
        // what was typed, while the box stays open: it starts empty the next time
        let now = ui.ctx().cumulative_pass_nr();
        let (then, mut typed): (u64, String) = ui.data(|d| d.get_temp(key)).unwrap_or_default();
        if then + 1 < now {
            typed.clear();
        }
        let r = ui.add(theme::line_edit(&mut typed).hint_text("a creature's name").desired_width(f32::INFINITY));
        if !r.has_focus() && !r.lost_focus() {
            r.request_focus();
        }
        let found: Vec<_> = search(lib, &typed, 12 + not.len()).into_iter().filter(|c| !not.contains(&c.id.as_str())).take(12).collect();
        for c in &found {
            if ui.add(egui::Button::new(about(lib, &c.id)).wrap()).clicked() {
                picked = Some(c.id.clone());
            }
        }
        // Enter takes the first
        if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            picked = picked.take().or(found.first().map(|c| c.id.clone()));
        }
        if found.is_empty() && !typed.trim().is_empty() {
            ui.label(theme::muted("No creature by that name."));
        }
        ui.data_mut(|d| d.insert_temp(key, (now, typed)));
        if picked.is_some() {
            ui.close_menu();
        }
    });
    picked
}

/// The names of creatures to offer while a `[[link]]` is typed.
pub fn names_like(lib: &Library, typed: &str) -> Vec<String> {
    if typed.trim().chars().count() < 2 {
        return Vec::new();
    }
    let mut v: Vec<String> = search(lib, typed, 16).into_iter().map(|c| c.name.trim().to_string()).collect();
    v.dedup();
    v.truncate(8);
    v
}

/// The creature an NPC uses the numbers of: to pick, to open and to clear.
/// Returns the one to open.
pub fn stat_block_row(ui: &mut egui::Ui, salt: &str, lib: &Library, block: &mut String) -> Option<Vec<String>> {
    let mut open = None;
    ui.horizontal_wrapped(|ui| {
        let shown = match lib.creatures.get(block.as_str()) {
            Some(c) => c.name.as_str(),
            None if block.is_empty() => "Pick a creature…",
            None => "Not in your books",
        };
        if let Some(id) = search_menu(ui, ("stat_block", salt), shown, lib, &[]) {
            *block = id;
        }
        if lib.creatures.contains_key(block.as_str()) && ui.button("Open").on_hover_ui(|ui| { ui.label(about(lib, block)); }).clicked() {
            open = Some(vec![block.clone()]);
        }
        if !block.is_empty() && ui.small_button("✖").on_hover_text("No stat block").clicked() {
            block.clear();
        }
    });
    open
}

/// Follow what was clicked on this frame's screen, and ask which creature is
/// meant when several have the name.
pub fn tick(app: &mut DmApp, ctx: &egui::Context) {
    if std::mem::take(&mut app.jumps.back) {
        back(app);
    }
    if let Some((id, act)) = app.jumps.change.take() {
        change(app, &id, act);
        ctx.request_repaint();
    }
    if let Some(go) = app.jumps.go.take() {
        match go.ids.as_slice() {
            [one] => follow(app, one, &go.reading),
            _ => app.jumps.asking = Some(go),
        }
        ctx.request_repaint();
        return;
    }
    let Some(go) = app.jumps.asking.clone() else { return };
    let mut keep = true;
    let mut pick = None;
    let at = ctx.input(|i| i.pointer.interact_pos()).unwrap_or(ctx.screen_rect().center());
    egui::Window::new("Which one?").id(egui::Id::new("creature_pick")).open(&mut keep).collapsible(false).resizable(false).default_pos(at).show(ctx, |ui| {
        let w = app.world.read().unwrap();
        for id in &go.ids {
            if ui.button(about(&w.library, id)).clicked() {
                pick = Some(id.clone());
            }
        }
        ui.label(theme::muted("Your books have more than one creature of this name.").small());
    });
    if let Some(id) = &pick {
        follow(app, id, &go.reading);
    }
    if pick.is_some() || !keep || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.jumps.asking = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_way_back_ends_when_another_creature_is_opened() {
        let place = |label: &str, to: &str| Place { view: View::Creatures, tab: Default::default(), label: label.into(), creature: None, to: to.into() };
        let mut j = Jumps { trail: vec![place("Campaign notes", "mudling"), place("Mudling", "newt")], ..Default::default() };
        assert_eq!(j.way_back(Some("newt")), Some("Mudling"));
        j.trail.pop();
        assert_eq!(j.way_back(Some("mudling")), Some("Campaign notes"));
        assert_eq!(j.way_back(Some("ogre")), None);
        assert_eq!(j.way_back(Some("mudling")), None, "it is forgotten");
    }

    fn lib() -> Library {
        let mut l = Library::default();
        for (id, name) in [("newt", "Newt"), ("king", "Newt King"), ("toad", "Toad")] {
            l.insert(dnd_core::Entry::Creature(dnd_core::Creature { id: id.into(), name: name.into(), ..Default::default() }), None);
        }
        l
    }

    #[test]
    fn a_creature_is_searched_and_picked() {
        let lib = lib();
        let ctx = egui::Context::default();
        let mut time = 0.0;
        // each step gets time to settle, as at a table
        let mut frame = |events: Vec<egui::Event>| {
            let mut picked = None;
            for n in 0..6 {
                time += 0.1;
                let events = if n == 0 { events.clone() } else { vec![] };
                let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(700.0, 500.0))), time: Some(time), events, ..Default::default() };
                let _ = ctx.run(input, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| picked = picked.take().or(search_menu(ui, "t", "Add", &lib, &["toad"])));
                });
            }
            picked
        };
        let at = |x: f32, y: f32, pressed| egui::Event::PointerButton { pos: egui::pos2(x, y), button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        let mut click = |x: f32, y: f32| {
            frame(vec![egui::Event::PointerMoved(egui::pos2(x, y))]);
            frame(vec![at(x, y, true)]).or(frame(vec![at(x, y, false)])).or(if y < 20.0 { frame(vec![egui::Event::Text("toad".into())]) } else { None })
        };
        assert_eq!(click(20.0, 16.0), None, "the one left out isn't offered");
        // clicked away, and opened again: nothing is typed
        assert_eq!(click(600.0, 400.0), None);
        let key = egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() };
        frame(vec![egui::Event::PointerMoved(egui::pos2(20.0, 16.0))]);
        frame(vec![at(20.0, 16.0, true)]);
        frame(vec![at(20.0, 16.0, false)]);
        assert_eq!(frame(vec![egui::Event::Text("kin".into())]), None);
        assert_eq!(frame(vec![key]).as_deref(), Some("king"));
    }

    #[test]
    fn works_with_is_saved_and_read_again() {
        let dir = std::env::temp_dir().join(format!("dnd-works-{}", std::process::id()));
        let mut list = WorksWith::default();
        list.add("king", "newt");
        list.remove("newt", &["toad".into()]);
        save(&dir, &list).unwrap();
        let read = Library::load_packs(std::slice::from_ref(&dir));
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(read.works_with, list);
        assert!(read.warnings.iter().all(|w| !w.contains("works_with")), "{:?}", read.warnings);
    }

    #[test]
    fn creatures_are_offered_for_a_link() {
        let l = lib();
        assert_eq!(names_like(&l, "new"), ["Newt", "Newt King"]);
        assert!(names_like(&l, "n").is_empty(), "one letter is too few");
    }
}
