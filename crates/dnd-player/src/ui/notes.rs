//! The Notes page: the player's own entries and what the DM shared, with
//! links between them, a timeline and a web. What the DM wrote is only read
//! here; the player's words on it are kept apart, under it.

use crate::app::PlayerApp;
use crate::client::Cmd;
use crate::theme;
use dnd_core::journal::{as_setting, rename_links, Given, JournalInfo, NOTES};
use dnd_core::setting::{GameDate, Setting, Visibility};
use dnd_core::wikilinks::{plain, Source};
use dnd_mapview::links::{date_edit, link_edit, linked_text, type_label, Complete, LinkClick, FILE_TYPES};
use dnd_mapview::{timeline, web};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Page {
    #[default]
    Files,
    Timeline,
    Web,
}

const PAGES: [(Page, &str); 3] = [(Page::Files, "Files"), (Page::Timeline, "Timeline"), (Page::Web, "Web Graph")];

#[derive(Default)]
pub struct NotesUi {
    pub page: Page,
    /// The entry or event open, by id.
    open: Option<String>,
    editing: bool,
    /// What it was called when the player began to change it.
    was: String,
    deleting: bool,
    search: String,
    new_kind: String,
    new_name: String,
    complete: Option<Complete>,
    /// The timeline is drawn as a line, and where it was moved to.
    pub drawn: bool,
    line: Option<timeline::View>,
    web: web::Graph,
    /// Already opened what `DND_PLAYER_NOTE` names (screenshots).
    started: bool,
}

impl NotesUi {
    fn go(&mut self, id: Option<String>, editing: bool) {
        self.open = id;
        self.editing = editing;
        self.was.clear();
        self.deleting = false;
        self.complete = None;
    }
}

/// The notes can be written: at the table, or with the character kept here.
fn can_write(app: &PlayerApp) -> bool {
    app.online || app.viewing_local.is_some()
}

/// What the DM shared since the player last looked.
fn unseen(app: &PlayerApp) -> Vec<(Given, bool)> {
    let Some(c) = app.character.as_ref().filter(|c| app.viewing_local.is_none() && c.id == app.journal.0) else { return Vec::new() };
    app.journal.1.given.iter().filter_map(|g| match app.config.files_seen.get(&format!("{}/{}", c.id, g.id)) {
        None => Some((g.clone(), true)),
        Some(seq) if *seq < g.seq => Some((g.clone(), false)),
        _ => None,
    })
    .collect()
}

/// Says what the DM just shared, over the page.
pub fn news(app: &mut PlayerApp, ctx: &egui::Context) {
    if !app.online || app.screen != crate::app::Screen::Sheet || app.ui_state.asks.first().is_some() || app.own.asking().is_some() {
        return;
    }
    let new = unseen(app);
    if new.is_empty() {
        return;
    }
    let (mut read, mut close) = (None, false);
    let width = (ctx.screen_rect().width() - 32.0).min(360.0);
    egui::Window::new("From the DM").id(egui::Id::new("dm_shared")).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).fixed_size([width, 0.0]).show(ctx, |ui| {
        let wide = ui.available_width();
        egui::ScrollArea::vertical().min_scrolled_height(ctx.screen_rect().height() * 0.5).max_height(ctx.screen_rect().height() * 0.5).show(ui, |ui| {
            for (g, first) in &new {
                ui.label(theme::muted(if *first { "Added to your notes" } else { "Your DM changed" }).small());
                if ui.add_sized([wide, 46.0], theme::primary(&format!("📁 {}", g.name))).clicked() {
                    read = Some(g.id.clone());
                }
            }
        });
        ui.add_space(4.0);
        close = ui.add_sized([wide, theme::H_CTRL], egui::Button::new("Close")).clicked();
    });
    if read.is_some() || close {
        let id = app.journal.0.clone();
        for (g, _) in new {
            app.config.files_seen.insert(format!("{id}/{}", g.id), g.seq);
        }
        app.persist();
    }
    if read.is_some() {
        finish(app);
        let st = &mut app.ui_state.notes;
        st.page = Page::Files;
        st.go(read, false);
        app.tab = crate::app::Tab::Notes;
    }
}

/// Done with an entry's name: the links to it follow.
fn finish(app: &mut PlayerApp) {
    let was = std::mem::take(&mut app.ui_state.notes.was);
    let Some(id) = app.ui_state.notes.open.clone().filter(|_| !was.trim().is_empty()) else { return };
    if let Some(ch) = app.character.as_mut() {
        let now = ch.journal.entries.iter().find(|e| e.id == id).map(|e| e.name.trim().to_string()).unwrap_or_default();
        if !now.is_empty() && now != was {
            rename_links(ch, &was, &now);
        }
    }
}

/// What a page asks for.
enum Do {
    Open(String),
    Back,
    /// A link or the New button: an entry of this type and name.
    Make(String, String),
    Event(GameDate),
    Delete(String),
    Edit,
    Done,
    Find(GameDate),
}

fn follow(c: LinkClick) -> Option<Do> {
    match c {
        LinkClick::Entry(id) | LinkClick::File(id) => Some(Do::Open(id)),
        LinkClick::Make(name) => Some(Do::Make("note".into(), name)),
        LinkClick::Date(d) => Some(Do::Find(d)),
        LinkClick::Audio(_) | LinkClick::Creature(_) | LinkClick::Page(_) => None,
    }
}

pub fn tab(app: &mut PlayerApp, ui: &mut egui::Ui) {
    let Some(ch) = app.character.clone() else { return };
    let info = app.journal_info();
    let s = as_setting(&ch.notes, &ch.journal, &info);
    let write = can_write(app);
    if !app.ui_state.notes.started {
        app.ui_state.notes.started = true;
        // DND_PLAYER_NOTE=timeline | line | web | <an entry's name> (screenshots)
        if let Ok(v) = std::env::var("DND_PLAYER_NOTE") {
            let st = &mut app.ui_state.notes;
            match v.as_str() {
                "timeline" | "line" => (st.page, st.drawn) = (Page::Timeline, v == "line"),
                "web" => st.page = Page::Web,
                name => st.open = s.entity_named(name).map(|e| e.id.clone()),
            }
        }
    }
    let mut st = std::mem::take(&mut app.ui_state.notes);
    // gone since: taken back by the DM, or another character
    if st.open.as_ref().is_some_and(|id| s.entity(id).is_none() && !s.timeline.iter().any(|e| e.id == *id)) {
        st.go(None, false);
    }
    if !write {
        st.editing = false;
    }
    let mut then: Option<Do> = None;
    if let Some(id) = st.open.clone() {
        app.ui_state.notes = st;
        then = open_page(app, ui, &id, &s, &info, write);
        st = std::mem::take(&mut app.ui_state.notes);
    } else {
        let at = PAGES.iter().position(|p| p.0 == st.page).unwrap_or(0);
        if let Some(i) = theme::segmented(ui, &PAGES.map(|p| p.1), at) {
            st.page = PAGES[i].0;
        }
        let who = if app.viewing_local.is_some() {
            "Kept on this phone with the character. Your DM can read them once it plays in their game."
        } else if app.online {
            "Only you and your DM can read these."
        } else {
            "Not connected to the DM: your notes can be read, and written again once you are back."
        };
        ui.label(theme::muted(who).small());
        match st.page {
            Page::Files => files(ui, &mut st, &s, write, &mut then),
            Page::Timeline => events(ui, &mut st, &s, &info, write, &mut then),
            Page::Web => {
                if let Some(id) = web::show(ui, &mut st.web, &web_of(&s), true) {
                    then = Some(Do::Open(id));
                }
            }
        }
    }
    app.ui_state.notes = st;
    let Some(then) = then else { return };
    if !matches!(then, Do::Edit) {
        finish(app);
    }
    let st = &mut app.ui_state.notes;
    let Some(ch) = app.character.as_mut() else { return };
    match then {
        Do::Open(id) => st.go(Some(id), false),
        Do::Back => st.go(None, false),
        Do::Edit => {
            st.editing = true;
            st.was = ch.journal.entries.iter().find(|e| e.id == *st.open.as_ref().unwrap_or(&String::new())).map(|e| e.name.clone()).unwrap_or_default();
        }
        Do::Done => st.editing = false,
        Do::Make(kind, name) => {
            // one of that name is there: that is the one meant
            match s.entity_named(&name).map(|e| e.id.clone()) {
                Some(id) => st.go(Some(id), false),
                None if write => {
                    let id = ch.journal.add_entry(&kind, &name);
                    st.go(Some(id), true);
                    st.was = name.trim().to_string();
                }
                None => {}
            }
        }
        Do::Event(d) => {
            let id = ch.journal.add_event(d, "");
            st.go(Some(id), true);
        }
        Do::Delete(id) => {
            ch.journal.entries.retain(|e| e.id != id);
            ch.journal.events.retain(|e| e.id != id);
            st.go(None, false);
        }
        Do::Find(d) => {
            st.go(None, false);
            (st.page, st.drawn) = (Page::Timeline, false);
            st.search = s.calendar.format(&d);
        }
    }
}

fn web_of(s: &Setting) -> web::Web {
    // an entry with nothing in it and no links only adds clutter
    let mut w = web::Web::of(s);
    let linked = |id: &str| w.links.iter().chain(&w.event_links).any(|(a, b, _)| a == id || b == id);
    if !linked(NOTES) && s.entity(NOTES).is_some_and(|e| e.dm_notes.trim().is_empty()) {
        w.nodes.retain(|n| n.id != NOTES);
    }
    for n in &mut w.nodes {
        n.locked = false;
    }
    w
}

/// The entries: the player's and the DM's in one list.
fn files(ui: &mut egui::Ui, st: &mut NotesUi, s: &Setting, write: bool, then: &mut Option<Do>) {
    if write {
        theme::section(ui, "New entry");
        if st.new_kind.is_empty() {
            st.new_kind = "npc".into();
        }
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("note_kind").selected_text(type_label(&st.new_kind)).width(120.0).show_ui(ui, |ui| {
                for (t, l) in FILE_TYPES.iter().filter(|(t, _)| *t != "handout") {
                    ui.selectable_value(&mut st.new_kind, t.to_string(), *l);
                }
            });
            let typed = ui.add(theme::line_edit(&mut st.new_name).hint_text("its name").desired_width(150.0));
            let ready = !st.new_name.trim().is_empty();
            let add = ui.add_enabled(ready, theme::primary("➕ Add")).clicked() || (typed.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
            if ready && add {
                *then = Some(Do::Make(st.new_kind.clone(), std::mem::take(&mut st.new_name)));
            }
        });
    }
    theme::section(ui, "Entries");
    if s.entities.len() > 6 || !st.search.is_empty() {
        ui.add(theme::line_edit(&mut st.search).hint_text("search names and notes").desired_width(f32::INFINITY));
    }
    let q = st.search.trim().to_lowercase();
    let mut list: Vec<_> = s.entities.iter().filter(|e| q.is_empty() || [&e.name, &e.description, &e.dm_notes].iter().any(|t| t.to_lowercase().contains(&q))).collect();
    // the old notes stay on top
    list.sort_by_key(|e| (e.id != NOTES, e.name.to_lowercase()));
    if list.is_empty() {
        ui.label(theme::muted("Nothing matches."));
    }
    for e in list {
        let from_dm = e.visibility == Visibility::Lore;
        let mut about = if e.id == NOTES { String::new() } else { type_label(&e.kind) };
        if from_dm {
            about.push_str(if e.dm_notes.trim().is_empty() { " · from the DM" } else { " · from the DM, with your notes" });
        }
        let words = plain(if from_dm { &e.description } else { &e.dm_notes });
        let first: String = words.lines().find(|l| !l.trim().is_empty()).unwrap_or_default().chars().take(90).collect();
        let r = theme::card()
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.add(egui::Label::new(egui::RichText::new(if e.name.trim().is_empty() { "(no name)" } else { &e.name }).strong().size(17.0)).wrap().selectable(false));
                if !about.is_empty() {
                    let about = if from_dm { theme::accent(about) } else { theme::muted(about) };
                    ui.add(egui::Label::new(about.small()).selectable(false));
                }
                if !first.is_empty() {
                    ui.add(egui::Label::new(theme::muted(first)).truncate().selectable(false));
                }
            })
            .response
            .interact(egui::Sense::click());
        if r.clicked() {
            *then = Some(Do::Open(e.id.clone()));
        }
    }
}

/// The player's events, and every day their notes speak of.
fn events(ui: &mut egui::Ui, st: &mut NotesUi, s: &Setting, info: &JournalInfo, write: bool, then: &mut Option<Do>) {
    let cal = &s.calendar;
    let today = info.today.clone();
    if let Some(d) = &today {
        ui.label(theme::accent(format!("Today: {}", cal.format(d))));
    }
    let mut to_today = false;
    ui.horizontal(|ui| {
        if write && ui.add(theme::primary("➕ Event")).on_hover_text("Something that happened, on its day").clicked() {
            let last = s.timeline.iter().max_by_key(|e| cal.ordinal(&e.date)).map(|e| e.date.clone());
            *then = Some(Do::Event(today.clone().or(last).unwrap_or_else(|| cal.first_day(1))));
        }
        if theme::chip(ui, !st.drawn, "List").clicked() {
            st.drawn = false;
        }
        if theme::chip(ui, st.drawn, "Line").clicked() {
            st.drawn = true;
        }
        // (the line has its own)
        to_today = !st.drawn && today.is_some() && timeline::today_button(ui);
    });
    // (day, what opens, title, the words there, only a date in a text)
    let mut rows: Vec<(i64, String, String, String, bool)> = s.timeline.iter().map(|e| (cal.ordinal(&e.date), e.id.clone(), plain(&e.title), plain(&e.description), false)).collect();
    for m in s.date_mentions() {
        let (id, name) = match &m.from {
            Source::Entity(id) => (id.clone(), s.entity(id).map(|e| e.name.clone()).unwrap_or_default()),
            Source::Event(id) => (id.clone(), s.timeline.iter().find(|e| e.id == *id).map(|e| plain(&e.title)).unwrap_or_default()),
            Source::Session(..) => continue,
        };
        rows.push((cal.ordinal(&m.date), id, name, m.snippet, true));
    }
    rows.sort_by_key(|r| (r.0, r.4));
    if st.drawn {
        let items: Vec<timeline::Item> = rows
            .iter()
            .map(|(day, id, title, about, ring)| {
                let from_dm = s.entity(id).is_some_and(|e| e.visibility == Visibility::Lore);
                let title = if title.trim().is_empty() { "(no title)" } else { title };
                timeline::Item { day: *day, title: title.into(), about: format!("{}\n{title}\n{about}", cal.format(&cal.from_ordinal(*day))), color: if from_dm { theme::ORANGE } else { theme::PC_BLUE }, ring: *ring }
            })
            .collect();
        if let Some(n) = timeline::show_in(ui, &mut st.line, &items, cal, today.as_ref().map(|d| cal.ordinal(d)), true) {
            *then = Some(Do::Open(rows[n].1.clone()));
        }
        return;
    }
    if !st.search.is_empty() || rows.len() > 10 {
        ui.add(theme::line_edit(&mut st.search).hint_text("search").desired_width(f32::INFINITY));
    }
    let q = st.search.trim().to_lowercase();
    let dated = |day: i64| cal.format(&cal.from_ordinal(day));
    rows.retain(|r| q.is_empty() || r.2.to_lowercase().contains(&q) || r.3.to_lowercase().contains(&q) || dated(r.0).to_lowercase().contains(&q));
    if rows.is_empty() {
        ui.label(theme::muted(if q.is_empty() { "Nothing yet. Add an event, or write a date as [[3 March 12]] in an entry." } else { "Nothing matches." }));
    }
    let mut last = None;
    // today, or what comes next after it; the last when nothing does
    let now = today.as_ref().map(|d| cal.ordinal(d)).filter(|_| to_today).and_then(|t| rows.iter().map(|r| r.0).find(|d| *d >= t).or(rows.last().map(|r| r.0)));
    for (day, id, title, about, ring) in rows {
        if last != Some(day) {
            ui.add_space(6.0);
            let r = ui.label(theme::accent(dated(day)).strong());
            if now == Some(day) {
                r.scroll_to_me(Some(egui::Align::Center));
            }
            last = Some(day);
        }
        let r = theme::card()
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let title = if title.trim().is_empty() { "(no title)".to_string() } else { title };
                ui.add(egui::Label::new(if ring { theme::muted(format!("Written in {title}")).small() } else { egui::RichText::new(title).strong() }).wrap().selectable(false));
                if !about.trim().is_empty() {
                    ui.add(egui::Label::new(theme::muted(about.lines().next().unwrap_or_default())).truncate().selectable(false));
                }
            })
            .response
            .interact(egui::Sense::click());
        if r.clicked() {
            *then = Some(Do::Open(id));
        }
    }
}

/// One entry or event, to read or to write.
fn open_page(app: &mut PlayerApp, ui: &mut egui::Ui, id: &str, s: &Setting, info: &JournalInfo, write: bool) -> Option<Do> {
    let mut then = None;
    let names = s.link_names();
    let cal = &s.calendar;
    let given = info.given.iter().find(|g| g.id == id);
    let is_event = s.timeline.iter().any(|e| e.id == id);
    let st = &mut app.ui_state.notes;
    let editing = st.editing;
    ui.horizontal_wrapped(|ui| {
        if ui.button("‹ Back").clicked() {
            then = Some(Do::Back);
        }
        if write && ui.add(if editing { theme::primary("✔ Done") } else { egui::Button::new("✏ Write") }).clicked() {
            then = Some(if editing { Do::Done } else { Do::Edit });
        }
        if write && editing && id != NOTES && given.is_none() {
            if !st.deleting {
                st.deleting = ui.button("🗑 Delete").clicked();
            } else {
                if ui.add(egui::Button::new("Delete for good").fill(theme::BAD)).clicked() {
                    then = Some(Do::Delete(id.to_string()));
                }
                if ui.button("Keep").clicked() {
                    st.deleting = false;
                }
            }
        }
    });
    let mut clicked: Option<LinkClick> = None;
    let mut read = |ui: &mut egui::Ui, text: &str, empty: &str| {
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            if text.trim().is_empty() {
                ui.label(theme::muted(empty));
            } else if let Some(c) = linked_text(ui, &s.pieces(text), cal, &names) {
                clicked = Some(c);
            }
        });
    };
    if editing {
        ui.label(theme::muted("[[a name]] links another entry, [[a date]] a day of the calendar.").small());
    }

    if is_event {
        let Some(ev) = app.character.as_mut().and_then(|c| c.journal.events.iter_mut().find(|e| e.id == id)) else { return then };
        if editing {
            ui.add(theme::line_edit(&mut ev.title).hint_text("what happened").desired_width(f32::INFINITY));
            date_edit(ui, cal, &mut ev.date, "event_date");
            ui.label(theme::muted(cal.format(&ev.date)));
            link_edit(ui, &mut ev.text, &names, &mut app.ui_state.notes.complete, "event_text", "Who was there, where, what came of it…", 8);
        } else {
            ui.add(egui::Label::new(egui::RichText::new(plain(&ev.title)).strong().size(21.0)).wrap());
            ui.label(theme::accent(cal.format(&ev.date)));
            read(ui, &ev.text, "Nothing written.");
        }
        return clicked.and_then(follow).or(then);
    }

    let Some(e) = s.entity(id) else { return then };
    // the DM's part, and then the player's
    if let Some(g) = given {
        ui.add(egui::Label::new(egui::RichText::new(&g.name).strong().size(21.0)).wrap());
        ui.label(theme::accent(format!("{} · from the DM", type_label(&g.kind))));
        if g.picture {
            let (gid, seq) = (g.id.clone(), g.seq);
            let ctx = ui.ctx().clone();
            if let Some(t) = crate::ui::sheet::picture(app, &ctx, &format!("given:{gid}:{seq}"), || Cmd::GivenPicture { id: gid.clone(), seq }) {
                let size = t.size_vec2();
                let fit = (ui.available_width() / size.x).min(360.0 / size.y).min(1.5);
                ui.vertical_centered(|ui| ui.add(egui::Image::new(&t).fit_to_exact_size(size * fit).corner_radius(theme::R_CTRL)));
            }
        }
        read(ui, &g.text, "Only the name so far.");
        theme::section(ui, "Your notes");
        let mine = app.character.as_ref().map(|c| c.journal.on(id).to_string()).unwrap_or_default();
        if editing {
            let mut text = mine;
            if link_edit(ui, &mut text, &names, &mut app.ui_state.notes.complete, "given_text", "What you think, what you found out…", 8) {
                if let Some(c) = app.character.as_mut() {
                    c.journal.write_on(g, &text);
                }
            }
        } else {
            read(ui, &mine, "Nothing yet. What you write stays when the DM changes the rest.");
        }
    } else if id == NOTES {
        theme::section(ui, "My notes");
        let Some(c) = app.character.as_mut() else { return then };
        if editing {
            link_edit(ui, &mut c.notes, &names, &mut app.ui_state.notes.complete, "my_notes", "Session notes, people you met, places, quests, loot to split, things to ask the DM…", 14);
        } else {
            read(ui, &c.notes, "Nothing written yet.");
        }
    } else {
        let Some(mine) = app.character.as_mut().and_then(|c| c.journal.entries.iter_mut().find(|e| e.id == id)) else { return then };
        if editing {
            ui.add(theme::line_edit(&mut mine.name).hint_text("name").desired_width(f32::INFINITY));
            egui::ComboBox::from_id_salt("entry_kind").selected_text(type_label(&mine.kind)).width(140.0).show_ui(ui, |ui| {
                for (t, l) in FILE_TYPES.iter().filter(|(t, _)| *t != "handout") {
                    ui.selectable_value(&mut mine.kind, t.to_string(), *l);
                }
            });
            link_edit(ui, &mut mine.text, &names, &mut app.ui_state.notes.complete, "entry_text", "What you know about it…", 10);
        } else {
            ui.add(egui::Label::new(egui::RichText::new(&mine.name).strong().size(21.0)).wrap());
            ui.label(theme::muted(type_label(&mine.kind)));
            read(ui, &mine.text, "Nothing written yet.");
        }
    }

    // ---- where else it comes up
    let back = s.backlinks(id);
    let mut seen: Vec<String> = Vec::new();
    for m in back {
        let (to, name) = match m.from {
            Source::Entity(x) => (x.clone(), s.entity(&x).map(|e| e.name.clone()).unwrap_or_default()),
            Source::Event(x) => (x.clone(), s.timeline.iter().find(|e| e.id == x).map(|e| format!("📅 {}", plain(&e.title))).unwrap_or_default()),
            Source::Session(..) => continue,
        };
        if to == e.id || seen.contains(&to) {
            continue;
        }
        if seen.is_empty() {
            theme::section(ui, "Linked from");
        }
        if ui.button(name).clicked() {
            then = Some(Do::Open(to.clone()));
        }
        seen.push(to);
    }
    clicked.and_then(follow).or(then)
}

#[cfg(test)]
mod tests {
    use super::*;
    use dnd_core::Character;

    /// Make an entry by typing its name, rename it, and delete it, by tapping.
    #[test]
    fn entries_are_made_renamed_and_deleted_by_tapping() {
        let dir = std::env::temp_dir().join(format!("dnd-player-test-notes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let mut app = PlayerApp::with_context(&ctx, dir.clone());
        let mut ch = Character::new("thia", "Thia");
        ch.notes = "Ask [[Old Tam]] about the rope.".into();
        app.character = Some(ch);
        app.viewing_local = Some("thia".into());
        app.online = false;
        let size = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(420.0, 900.0));
        let draw = |app: &mut PlayerApp, events: Vec<egui::Event>| {
            let out = ctx.run(egui::RawInput { screen_rect: Some(size), events, ..Default::default() }, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| tab(app, ui));
            });
            let nodes = out.platform_output.accesskit_update.map(|u| u.nodes).unwrap_or_default();
            nodes.iter().filter_map(|(_, n)| Some((n.label()?.to_string(), n.bounds()?))).map(|(l, b)| (l, egui::pos2(((b.x0 + b.x1) / 2.0) as f32, ((b.y0 + b.y1) / 2.0) as f32))).collect::<Vec<_>>()
        };
        let tap_at = |app: &mut PlayerApp, pos: egui::Pos2| {
            let button = |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
            draw(app, vec![egui::Event::PointerMoved(pos), button(true)]);
            draw(app, vec![button(false)]);
        };
        let find = |app: &mut PlayerApp, what: &str| {
            draw(app, vec![]);
            let shown = draw(app, vec![]);
            shown.iter().find(|(l, _)| l.contains(what)).unwrap_or_else(|| panic!("no {what}: {shown:?}")).1
        };

        let add = find(&mut app, "Add");
        tap_at(&mut app, add - egui::vec2(120.0, 0.0)); // the name's box is left of it
        draw(&mut app, vec![egui::Event::Text("Old Tam".into())]);
        let add = find(&mut app, "Add");
        tap_at(&mut app, add);
        let entries = |app: &PlayerApp| app.character.as_ref().unwrap().journal.entries.clone();
        assert_eq!(entries(&app).len(), 1);
        assert_eq!((entries(&app)[0].name.as_str(), entries(&app)[0].kind.as_str()), ("Old Tam", "npc"));
        assert!(app.ui_state.notes.editing, "a new entry opens ready to write");

        // a new name takes the links along once the player is done
        app.character.as_mut().unwrap().journal.entries[0].name = "Tam Reed".into();
        let done = find(&mut app, "Done");
        tap_at(&mut app, done);
        assert_eq!(app.character.as_ref().unwrap().notes, "Ask [[Tam Reed]] about the rope.");

        // deleting asks first
        for (b, left) in [("Write", 1), ("Delete", 1), ("Delete for good", 0)] {
            let at = find(&mut app, b);
            tap_at(&mut app, at);
            assert_eq!(entries(&app).len(), left, "{b}");
        }
        assert!(app.ui_state.notes.open.is_none());

        // away from the DM a character of theirs is only read
        app.viewing_local = None;
        draw(&mut app, vec![]);
        assert!(!draw(&mut app, vec![]).iter().any(|(l, _)| l.contains("Add")));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
