//! The Modules section of DM Tools: running an adventure from its pages. The
//! pages are drawn as the Campaign Guide's (`ui::guide`), with buttons to
//! send what is on them to the rest of the app. The rules are
//! `dnd_core::modules`.

use crate::app::{DmApp, View};
use crate::ui::guide::{follow_from, title_of, tree, Go, PageView, RunCx, WIDE};
use crate::ui::sessions::{text_box, Links, Text};
use crate::ui::setting::{Complete, LinkClick};
use crate::ui::theme;
use dnd_core::guide::{Guide, Thing, What};
use dnd_core::modules::{self, Mark, Running, OWN};
use dnd_core::World;
use eframe::egui;
use std::collections::BTreeSet;
use std::path::PathBuf;

#[derive(Default)]
pub struct ModulesUi {
    /// The module open, by id, and its page; no page: where the party is.
    module: Option<String>,
    page: Option<String>,
    /// Looking at what could be opened.
    choosing: bool,
    open: BTreeSet<String>,
    find: String,
    view: PageView,
    notes_editing: bool,
    complete: Option<Complete>,
    closing: bool,
    note: Option<(String, bool)>,
}

/// A button pressed on a page.
#[derive(Debug, Clone, PartialEq)]
pub enum Act {
    /// The fight on this line, now or kept for later.
    Fight { now: bool },
    /// One of this creature in the current encounter.
    AddOne,
    Play,
    Shelf,
    Show(String, PathBuf),
    Treasure,
    Xp,
}

/// Where to go once something was done.
enum Then {
    Fight { index: usize, ask: bool },
    Encounters,
    Map,
}

impl ModulesUi {
    /// Open a page, of the module and id a link has: `module/page`.
    pub fn go(&mut self, module: &str, page: Option<String>) {
        self.module = Some(module.into());
        self.page = page;
        (self.choosing, self.closing, self.notes_editing) = (false, false, false);
        self.note = None;
        self.complete = None;
    }

    /// For the pictures that check the screen: DND_DM_SELECT=module/page.
    pub fn from_env() -> Self {
        let mut st = Self::default();
        if let Some((m, p)) = std::env::var("DND_DM_SELECT").ok().and_then(|s| s.split_once('/').map(|(m, p)| (m.to_string(), p.to_string()))) {
            st.go(&m, Some(p).filter(|p| !p.is_empty()));
        }
        st
    }
}

/// What the page asks of the app, once the world is let go of.
pub struct Leave {
    go: Option<Go>,
    then: Option<Then>,
    /// The setting of the guide read, when it is no campaign's.
    setting: Option<String>,
}

pub fn page(ui: &mut egui::Ui, st: &mut ModulesUi, w: &mut World, haul: &mut dnd_core::treasure::Haul, no_campaign: bool) -> Leave {
    let mut leave = Leave { go: None, then: None, setting: None };
    let running = |w: &World, m: &str| w.campaign.modules.iter().position(|r| r.module == m);
    if !st.module.as_ref().is_some_and(|m| running(w, m).is_some() || w.module_guide(m).is_some()) {
        st.module = w.campaign.modules.last().map(|r| r.module.clone());
        st.page = None;
    }
    if st.module.is_none() {
        st.choosing = true;
    }
    ui.horizontal_wrapped(|ui| {
        for r in &w.campaign.modules {
            let on = !st.choosing && st.module.as_ref() == Some(&r.module);
            if theme::chip(ui, on, &r.name).clicked() && !on {
                st.go(&r.module, None);
            }
        }
        // one that is only being read
        if let Some(m) = st.module.clone().filter(|m| running(w, m).is_none()) {
            let name = w.all_modules().into_iter().find(|(id, ..)| *id == m).map(|(_, n, _)| n).unwrap_or_default();
            if theme::chip(ui, !st.choosing, format!("📖 {name}")).clicked() {
                st.choosing = false;
            }
        }
        if st.module.is_some() && theme::chip(ui, st.choosing, "All modules").clicked() {
            st.choosing = !st.choosing;
        }
        if let Some(title) = w.shown.as_ref().map(|s| s.title.clone()) {
            if ui.button(format!("Stop showing {title}")).on_hover_text("The players see this picture now").clicked() {
                w.show_picture(None);
            }
        }
    });
    if st.choosing {
        theme::edge_scroll(ui, egui::ScrollArea::vertical().id_salt("modules_choose").auto_shrink([false, false]), |ui| choose(ui, st, w, no_campaign));
        return leave;
    }
    let Some(id) = st.module.clone() else { return leave };
    // where the campaign is running it; none: it is only read
    let at = running(w, &id);
    let Some(g) = w.module_guide(&id).cloned() else {
        let Some(i) = at else { return leave };
        ui.add_space(8.0);
        ui.label(if id == OWN { "The Campaign Guide has no pages now." } else { "This module isn't in your books any more. Your place and notes in it are kept." });
        close(ui, st, w, i);
        return leave;
    };
    let now = st.page.clone().filter(|p| g.page(p).is_some()).or_else(|| at.map(|i| w.campaign.modules[i].at.clone()).filter(|p| g.page(p).is_some())).unwrap_or_else(|| g.pages[0].id.clone());
    let mut to = None;
    let mut run = at.map(|i| w.campaign.modules[i].clone()).unwrap_or_else(|| Running { module: id.clone(), ..Default::default() });
    let campaign = (!no_campaign).then(|| w.campaign.name.clone());
    let mut start = false;
    egui::SidePanel::left("module_contents").resizable(true).default_width(270.0).show_inside(ui, |ui| {
        ui.add(theme::line_edit(&mut st.find).hint_text(theme::muted("🔍 Search the module")).desired_width(f32::INFINITY));
        if at.is_some() { ui.horizontal_wrapped(|ui| {
            let at = g.page(&run.at);
            if ui.add_enabled(at.is_some(), egui::Button::new("▶ Where we are")).on_hover_text(at.map(title_of).unwrap_or_default()).clicked() {
                to = Some(run.at.clone());
                st.find.clear();
            }
            let n = g.pages.iter().filter(|p| run.mark(&p.id) == Some(Mark::Done)).count();
            ui.label(theme::muted(format!("{n} of {} done", g.pages.len())).small());
        }); }
        ui.add_space(4.0);
        theme::edge_scroll(ui, egui::ScrollArea::vertical().id_salt(("module_list", &id)).auto_shrink([false, false]), |ui| {
            let sign = |p: &dnd_core::guide::Page| match run.mark(&p.id) {
                _ if p.id == run.at => "▶ ",
                Some(Mark::Done) => "✔ ",
                Some(Mark::Skipped) => "✖ ",
                None => "",
            };
            to = to.take().or(tree(ui, &g, Some(&now), &mut st.open, &st.find, &sign));
        });
    });
    let mut act = None;
    egui::CentralPanel::default().show_inside(ui, |ui| {
        theme::edge_scroll(ui, egui::ScrollArea::vertical().id_salt(("module_page", &id, &now)).auto_shrink([false, false]), |ui| {
            ui.set_max_width(WIDE);
            if at.is_none() {
                start = reading(ui, campaign.as_deref());
            }
            // a guide for another setting than the campaign's shows its own
            let setting = w.module_setting(&id).map(str::to_string);
            let mut draw = |w: &mut World| read(ui, st, w, &g, &now, &mut run, at.is_some(), &mut leave.go, &mut act);
            let next = match &setting {
                Some(s) => w.with_setting(s, draw),
                None => draw(w),
            };
            to = to.take().or(next);
            leave.setting = setting;
        });
    });
    if start {
        w.open_module(&id);
        st.go(&id, Some(now.clone()));
    }
    if let Some(i) = at.filter(|i| run != w.campaign.modules[*i]) {
        w.campaign.modules[i] = run;
        w.touch();
    }
    if let Some(i) = at.filter(|_| st.closing) {
        // asked for on the page
        if close(ui, st, w, i) {
            return leave;
        }
    }
    if let (Some((t, a)), Some(i)) = (act, at) {
        let key = modules::used_key(&now, &t);
        match doing(w, haul, &t, a) {
            Ok((said, then)) => {
                st.note = Some((said, false));
                leave.then = then;
                if let Some(r) = w.campaign.modules.get_mut(i).filter(|r| !r.used.contains(&key)) {
                    r.used.push(key);
                    w.touch();
                }
            }
            Err(e) => st.note = Some((e, true)),
        }
    }
    // a link to a page of this module stays here
    if let Some(Go::Link(LinkClick::Page(link))) = &leave.go {
        let here = match link.split_once('/') {
            Some((m, p)) => (m == id).then(|| p.to_string()),
            None => (id == OWN).then(|| link.clone()),
        };
        if here.is_some() {
            to = here;
            leave.go = None;
        }
    }
    if let Some(p) = to {
        st.go(&id, Some(p));
    }
    leave
}

/// After the world is let go of.
pub fn leave(app: &mut DmApp, l: Leave) {
    follow_from(app, l.go, l.setting.as_deref());
    match l.then {
        Some(Then::Fight { index, ask }) => {
            app.encounter.future = true;
            app.encounter.later.open(index, ask);
            app.view = View::Encounter;
        }
        Some(Then::Encounters) => {
            app.encounter.future = false;
            app.view = View::Encounter;
        }
        Some(Then::Map) => {
            app.map.show_live();
            app.view = View::Map;
        }
        None => {}
    }
}

/// Over a page of a module no campaign here is running. True to run it.
fn reading(ui: &mut egui::Ui, campaign: Option<&str>) -> bool {
    let mut start = false;
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| match campaign {
            Some(name) => {
                ui.label("You are reading it.");
                start = ui.add(theme::primary(&format!("▶ Run it in {name}"))).on_hover_text("The campaign keeps its own place and notes in it, and the fights, maps and treasure get their buttons").clicked();
            }
            None => {
                ui.label("You are reading it. To run it, with its fights, maps and treasure, pick a campaign on the Dashboard.");
            }
        });
    });
    ui.add_space(4.0);
    start
}

/// Every module there is, to read or to run.
fn choose(ui: &mut egui::Ui, st: &mut ModulesUi, w: &mut World, no_campaign: bool) {
    ui.set_max_width(WIDE);
    ui.add_space(6.0);
    ui.add(egui::Label::new(theme::muted("Read an adventure any time, or run it in a campaign: send its fights to Encounters, put its maps in play, show its pictures, and give out its treasure and XP. Each campaign keeps its own place and notes, so several can run the same one. The module itself never changes.")).wrap());
    ui.add_space(6.0);
    let list = w.all_modules();
    let (mut open, mut start) = (None, None);
    for (id, title, book) in &list {
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(theme::accent(title).strong().size(18.0));
                ui.label(theme::muted(book));
                let n = w.module_guide(id).map_or(0, |g| g.pages.len());
                ui.label(theme::muted(format!("{n} page{}", if n == 1 { "" } else { "s" })));
                if let Some(r) = w.campaign.modules.iter().find(|r| r.module == *id) {
                    ui.colored_label(theme::GOOD, "▶ this campaign runs it").on_hover_text(w.module_guide(id).and_then(|g| g.page(&r.at)).map(title_of).unwrap_or_default());
                    if ui.add(theme::primary("Open")).clicked() {
                        open = Some(id.clone());
                    }
                } else {
                    if ui.add(theme::primary("Read")).clicked() {
                        open = Some(id.clone());
                    }
                    if !no_campaign && ui.button(format!("▶ Run it in {}", w.campaign.name)).clicked() {
                        start = Some(id.clone());
                    }
                }
            });
        });
    }
    if list.is_empty() {
        ui.label("None yet. Write one on the Guide screen, or put a book's module in its dm/modules folder in homebrew.");
    }
    if let Some(id) = &start {
        w.open_module(id);
    }
    if let Some(id) = open.or(start) {
        st.go(&id, None);
    }
}

/// Ask before a module is closed. True when it was.
fn close(ui: &mut egui::Ui, st: &mut ModulesUi, w: &mut World, i: usize) -> bool {
    if !st.closing {
        if ui.button("Close this module").clicked() {
            st.closing = true;
        }
        return false;
    }
    let mut gone = false;
    egui::Window::new("Close the module").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO).show(ui.ctx(), |ui| {
        ui.label("Your place, marks and notes in it are deleted. The module itself stays.");
        ui.horizontal(|ui| {
            if ui.add(egui::Button::new("Close it and delete them").fill(theme::BAD)).clicked() {
                gone = true;
            }
            if ui.button("Cancel").clicked() {
                st.closing = false;
            }
        });
    });
    if gone {
        w.campaign.modules.remove(i);
        w.touch();
        st.module = None;
        st.closing = false;
    }
    gone
}

/// One page. Returns the page to go to.
#[allow(clippy::too_many_arguments)]
fn read(ui: &mut egui::Ui, st: &mut ModulesUi, w: &mut World, g: &Guide, now: &str, run: &mut Running, running: bool, go: &mut Option<Go>, act: &mut Option<(Thing, Act)>) -> Option<String> {
    let i = g.pages.iter().position(|p| p.id == now)?;
    let p = &g.pages[i];
    let mut to = None;
    let mut above = Vec::new();
    let mut at = i;
    while let Some(up) = g.parent(at) {
        above.insert(0, up);
        at = up;
    }
    ui.horizontal_wrapped(|ui| {
        for up in above {
            if ui.add(egui::Label::new(theme::muted(format!("{} ›", title_of(&g.pages[up])))).sense(egui::Sense::click())).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                to = Some(g.pages[up].id.clone());
            }
        }
    });
    ui.add(egui::Label::new(theme::accent(title_of(p)).strong().size(24.0)).wrap());
    if running { ui.horizontal_wrapped(|ui| {
        let here = run.at == p.id;
        if theme::chip(ui, here, "▶ We are here").on_hover_text("The module opens at this page").clicked() {
            run.at = p.id.clone();
        }
        for (mark, label) in [(Mark::Done, "✔ Done"), (Mark::Skipped, "✖ Skipped")] {
            let on = run.mark(&p.id) == Some(mark);
            if theme::chip(ui, on, label).clicked() {
                run.set_mark(&p.id, (!on).then_some(mark));
            }
        }
        if ui.button("Add to prep").on_hover_text("Puts a link to this page in the prep of the newest session").clicked() {
            st.note = Some(match w.link_in_prep(&run.module, &p.id) {
                Ok(n) => (format!("Linked in session {n}'s prep"), false),
                Err(e) => (e, true),
            });
        }
        if ui.button("Close the module").clicked() {
            st.closing = true;
        }
    }); }
    if let Some((t, bad)) = &st.note {
        ui.add(egui::Label::new(egui::RichText::new(t).color(if *bad { theme::BAD } else { theme::GOOD })).wrap());
    }
    ui.add_space(6.0);
    let links = Links::new(w.setting.as_ref(), &w.campaign.files, &w.library).with_pages(w.book_pages_and(&run.module)).of_module(&run.module);
    let cx = RunCx { page: &p.id, used: &run.used };
    st.view.show(ui, w, &p.text, &links, go, w.module_pictures(&run.module), running.then_some((cx, act)));
    let family = g.family(i);
    for q in g.pages[family.start + 1..family.end].iter().filter(|q| q.depth == p.depth + 1) {
        if ui.add(egui::Label::new(egui::RichText::new(format!("• {}", title_of(q))).color(theme::PC_BLUE)).sense(egui::Sense::click())).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            to = Some(q.id.clone());
        }
    }
    ui.add_space(8.0);
    if running {
    let mut text = run.notes.get(&p.id).cloned().unwrap_or_default();
    let about = Text { title: "Your notes", about: "Kept with the campaign, not in the module. Players don't see them.", hint: "What you changed, what the party did here…" };
    if let Some(c) = text_box(ui, about, &mut text, &mut st.notes_editing, &mut st.complete, &links) {
        *go = Some(Go::Link(c));
    }
    if text.is_empty() {
        run.notes.remove(&p.id);
    } else if run.notes.get(&p.id) != Some(&text) {
        run.notes.insert(p.id.clone(), text);
    }
    }
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        if let Some(b) = i.checked_sub(1).map(|b| &g.pages[b]) {
            if ui.button(format!("⏴ {}", title_of(b))).clicked() {
                to = Some(b.id.clone());
            }
        }
        if let Some(n) = g.pages.get(i + 1) {
            if ui.button(format!("{} ⏵", title_of(n))).clicked() {
                to = Some(n.id.clone());
            }
            if running && ui.add(theme::primary("✔ Done, go on ⏵")).on_hover_text("Marks this page done, and the next one as where the party is").clicked() {
                run.set_mark(&p.id, Some(Mark::Done));
                run.at = n.id.clone();
                to = Some(n.id.clone());
            }
        }
    });
    to
}

/// Do what a button on a page says.
fn doing(w: &mut World, haul: &mut dnd_core::treasure::Haul, t: &Thing, act: Act) -> Result<(String, Option<Then>), String> {
    let name = w.thing_name(t).unwrap_or_default();
    Ok(match act {
        Act::Fight { now } => {
            let (index, without) = match t.what {
                // a prepared one is copied, so the page still has it
                What::Encounter => {
                    let e = w.future_named(&t.id).cloned().ok_or("That encounter isn't in the campaign any more")?;
                    if !now {
                        let i = w.campaign.future.iter().position(|f| f.name.trim() == t.id).unwrap_or(0);
                        return Ok((format!("{name} is on Encounters, under Future"), Some(Then::Fight { index: i, ask: false })));
                    }
                    w.campaign.future.push(e);
                    (w.campaign.future.len() - 1, Vec::new())
                }
                _ => w.prepare_fight(&name, &modules::counted(&t.id))?,
            };
            let left = if without.is_empty() { String::new() } else { format!(". Not in your books: {}", without.join(", ")) };
            if !now {
                (format!("{name} is on Encounters, under Future{left}"), None)
            } else if w.run_fight(index) {
                (format!("{name} is the current encounter{left}"), Some(Then::Encounters))
            } else {
                (format!("{name} waits on Encounters, under Future{left}"), Some(Then::Fight { index, ask: true }))
            }
        }
        Act::AddOne => {
            let mut e = std::mem::take(&mut w.campaign.encounter);
            w.add_creatures(&mut e, &t.id, 1);
            w.campaign.encounter = e;
            w.touch();
            (format!("{name} is in the current encounter"), None)
        }
        Act::Play => (format!("The party is now in {}", w.play_map(t)?), Some(Then::Map)),
        Act::Shelf => {
            w.shelve_map(t)?;
            (format!("{name} is on the campaign's map shelf"), None)
        }
        Act::Show(title, path) => {
            w.show_picture(Some((title.clone(), path)));
            (format!("The players see {title}"), None)
        }
        Act::Treasure => {
            let text = if t.what == What::Treasure { t.id.clone() } else { t.id.replace(", ", " ") };
            let mut rng = dnd_core::Rng::from_time();
            let found = modules::treasure_of(&text, &w.library, &mut rng);
            let c = &found.coins;
            let coins: Vec<String> = [(c.pp, "pp"), (c.gp, "gp"), (c.ep, "ep"), (c.sp, "sp"), (c.cp, "cp")].iter().filter(|(n, _)| *n > 0).map(|(n, k)| format!("{n} {k}")).collect();
            haul.add(found);
            let coins = if coins.is_empty() { String::new() } else { format!(" ({})", coins.join(", ")) };
            (format!("{name}{coins} is on Treasure, ready to hand out"), None)
        }
        Act::Xp => {
            let xp = t.id.trim().replace(',', "").parse::<u32>().map_err(|_| format!("{} isn't a number of XP", t.id))?;
            let n = w.note_xp(&t.caption, xp)?;
            (format!("{xp} XP is in session {n}'s XP box"), None)
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the page says, drawn for a while.
    fn drawn(st: &mut ModulesUi, w: &mut World, no_campaign: bool) -> Vec<String> {
        let ctx = egui::Context::default();
        let mut v = Vec::new();
        for n in 0..4 {
            let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 900.0))), time: Some(f64::from(n) * 0.1), ..Default::default() };
            let out = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    page(ui, st, w, &mut Default::default(), no_campaign);
                });
            });
            v = out.shapes.iter().filter_map(|s| if let egui::Shape::Text(t) = &s.shape { Some(t.galley.text().to_string()) } else { None }).collect();
        }
        v
    }

    #[test]
    fn a_module_is_read_without_a_campaign_and_run_with_one() {
        let mut w = World { guides_dir: Some("none".into()), ..Default::default() };
        let id = w.new_guide("Reeds", "").unwrap();
        w.with_guide(&id, |w| {
            w.campaign.guide.add_chapter("The Ford");
            w.campaign.guide.pages[0].text = "{{fight:eel x2|Eels}}".into();
        });
        let module = w.own_guide(&id).unwrap().module();
        let has = |v: &[String], t: &str| v.iter().any(|x| x.contains(t));
        let mut st = ModulesUi::default();
        assert!(has(&drawn(&mut st, &mut w, true), "Reeds"), "it is in the list");
        st.go(&module, None);
        let v = drawn(&mut st, &mut w, true);
        assert!(has(&v, "The Ford") && has(&v, "Eels") && has(&v, "You are reading it"));
        assert!(!has(&v, "Run it now") && !has(&v, "We are here") && !has(&v, "Your notes"));
        assert!(w.campaign.modules.is_empty(), "reading it changes nothing");
        w.open_module(&module);
        let v = drawn(&mut st, &mut w, false);
        assert!(has(&v, "Run it now") && has(&v, "We are here") && has(&v, "Your notes") && !has(&v, "You are reading it"));
    }

    #[test]
    fn what_a_page_gives_lands_where_it_is_handed_out() {
        let mut w = World::new(Vec::new());
        let mut haul = Default::default();
        let mut run = |w: &mut World, line: &str, a: Act| doing(w, &mut haul, &Thing::parse(line).unwrap(), a).map(|r| r.0);
        assert_eq!(run(&mut w, "{{treasure:12 gp, 3 sp|The chest}}", Act::Treasure).unwrap(), "The chest (12 gp, 3 sp) is on Treasure, ready to hand out");
        assert!(run(&mut w, "{{xp:50|A door}}", Act::Xp).is_err(), "no session");
        w.campaign.new_session(None);
        assert_eq!(run(&mut w, "{{xp:50|A door}}", Act::Xp).unwrap(), "50 XP is in session 1's XP box");
        assert!(run(&mut w, "{{xp:lots|A door}}", Act::Xp).is_err());
        assert_eq!(w.campaign.sessions[0].xp.total(), 50);
        assert!(run(&mut w, "{{fight:nobody|Ambush}}", Act::Fight { now: true }).is_err());
        assert_eq!(haul.coins.gp, 12);
    }
}
