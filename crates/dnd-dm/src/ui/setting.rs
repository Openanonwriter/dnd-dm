//! The campaign's setting: which world it is played in, today's date in that
//! world's calendar, and an editor for the setting itself.
//!
//! The setting is shared by every campaign that names it, so it is saved to
//! its own folder under `campaigns/`, and only when it was changed here: a
//! setting file edited by hand while the app runs is read back in instead of
//! being written over.

use crate::app::DmApp;
use crate::ui::{heading, theme};
use dnd_core::save;
use dnd_core::setting::{Calendar, Entity, EntityLink, Era, GameDate, Month, Setting, TimelineEvent, Visibility};
use dnd_core::wikilinks::{Piece, Source, Target};
use eframe::egui;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

#[derive(Default)]
pub struct SettingUi {
    /// The setting as it is on disk, to tell whether it needs saving.
    saved: Option<Setting>,
    /// When its files last changed on disk.
    stamp: Option<SystemTime>,
    last_check: Option<Instant>,
    /// A setting that failed to load; not retried every frame.
    failed: String,

    copy_name: String,
    new_weekday: String,
    new_month: String,
    advance: i64,
    /// The Add setting window is open.
    pub adding: bool,
    add_name: String,
    add_about: String,
    add_use: bool,
    /// The Settings screen's tab.
    pub tab: Tab,
    /// What the Content tab makes next, and its name.
    content_kind: Option<dnd_core::Kind>,
    content_name: String,
    /// The Files tab: the type shown (empty = every type), a search, the
    /// entry open, and the new entry's type and name.
    files_type: String,
    files_search: String,
    pub files_selected: Option<String>,
    /// Why a picture dropped on the open entry could not be used.
    files_note: String,
    files_new_type: String,
    files_new_name: String,
    files_confirm_delete: bool,
    /// A connection being made from the open entry: to which entry, and what it is.
    link_to: String,
    link_label: String,
    /// An event being added (from an entry or the Timeline tab).
    event_title: String,
    event_desc: String,
    event_kind: String,
    event_date: Option<GameDate>,
    /// The Timeline tab: the event open, the kind shown (empty = all) and a search.
    pub timeline_selected: Option<String>,
    timeline_kind: String,
    timeline_search: String,
    timeline_add_entity: String,
    timeline_confirm_delete: bool,
    /// Dates written in entries' text are left off the Timeline.
    timeline_hide_mentions: bool,
    /// The Web Graph tab.
    graph: Graph,
    /// The open entry's text is being written (else it is read, links clickable).
    pub files_editing: bool,
    /// The entry's name when its name box was entered, to rewrite links on leaving it.
    rename_from: Option<String>,
    /// A `[[link]]` being typed: offers the names of entries.
    complete: Option<Complete>,
    /// The Timeline tab scrolls to this date when it next opens.
    pub timeline_scroll_to: Option<GameDate>,
    /// Entries' pictures, loaded for drawing.
    pictures: crate::ui::tarot::Textures,
    /// The Maps tab.
    pub maps: crate::ui::setting_maps::MapsTab,
}

/// The Settings screen's tabs.
#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    /// Name, what the world is like, its words, what is kept with it.
    #[default]
    Overview,
    /// Today's date there and the calendar.
    Calendar,
    /// The DM's entries about the world: NPCs, items, places, factions, notes.
    Files,
    /// The world's events in date order.
    Timeline,
    /// The entries and how they connect.
    Graph,
    /// The world's maps, with pins on them.
    Maps,
    /// The setting's homebrew book.
    Content,
}

/// Make a setting with a plain twelve-month calendar and save it; with
/// `play_here`, the current campaign is played in it. Returns whether it was made.
fn create(app: &mut DmApp, name: &str, about: &str, play_here: bool) -> bool {
    let name = name.trim();
    let mut s = Setting::new(name);
    s.description = about.trim().to_string();
    let dir = dir_of(app, &s.id);
    if name.is_empty() || s.id.is_empty() {
        app.set_status("Give the setting a name first", true);
        return false;
    }
    if dir.exists() {
        app.set_status(format!("A setting called '{}' already exists", s.id), true);
        return false;
    }
    if let Err(e) = save::save_setting(&s, &dir) {
        app.set_status(format!("Couldn't create the setting: {e:#}"), true);
        return false;
    }
    if play_here {
        // save the old setting's changes before letting go of it
        if let Err(e) = save_if_changed(app) {
            app.set_status(format!("Couldn't save the setting: {e:#}"), true);
        }
        let mut w = app.world.write().unwrap();
        w.campaign.setting = s.id.clone();
        w.campaign.date = None;
        w.touch();
        drop(w);
        app.campaign.setting.failed.clear();
        sync(app);
    }
    app.set_status(format!("New setting '{name}'"), false);
    true
}

/// The Add setting window (opened from the dashboard): a name and a few
/// words about the world, then on to the Settings screen for the rest.
pub fn add_dialog(app: &mut DmApp, ctx: &egui::Context) {
    if !app.campaign.setting.adding {
        return;
    }
    let campaign = app.world.read().unwrap().campaign.name.clone();
    let no_campaign = app.no_campaign;
    let mut open = true;
    let mut made = false;
    egui::Window::new("Add a setting").open(&mut open).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
        ui.label(theme::muted("A homebrew world for your games: its name, what it's like, and (on the Settings screen) its calendar, people, places and history."));
        ui.add_space(6.0);
        let form = &mut app.campaign.setting;
        ui.label("Name");
        let name = ui.add(theme::line_edit(&mut form.add_name).hint_text("e.g. The Shattered Coast").desired_width(380.0));
        if name.gained_focus() || form.add_name.is_empty() && !name.has_focus() {
            name.request_focus();
        }
        ui.label("About");
        ui.add(egui::TextEdit::multiline(&mut form.add_about).hint_text("A sentence or two: the tone, the big conflict, what makes it yours").desired_rows(4).desired_width(380.0));
        if !no_campaign {
            ui.checkbox(&mut form.add_use, format!("Play \"{campaign}\" in it"));
        }
        ui.add_space(6.0);
        let ready = !form.add_name.trim().is_empty();
        let (go, cancel) = ui.horizontal(|ui| (ui.add_enabled(ready, theme::primary("➕ Create setting")).clicked(), ui.button("Cancel").clicked())).inner;
        if go {
            // with no campaign running, a new setting simply opens
            let (name, about, play) = (form.add_name.clone(), form.add_about.clone(), form.add_use || no_campaign);
            made = create(app, &name, &about, play);
        } else if cancel {
            form.adding = false;
        }
    });
    if made {
        let form = &mut app.campaign.setting;
        form.add_name.clear();
        form.add_about.clear();
        form.adding = false;
        app.view = crate::app::View::Setting;
    } else if !open {
        app.campaign.setting.adding = false;
    }
}

/// Open the Add setting window.
pub fn start_adding(app: &mut DmApp) {
    let form = &mut app.campaign.setting;
    form.adding = true;
    form.add_use = app.world.read().unwrap().campaign.setting.is_empty();
}

/// The Settings screen: which world the campaign is played in, today's date
/// there, and the whole setting to edit.
pub fn page(app: &mut DmApp, ui: &mut egui::Ui) {
    theme::edge_scroll(ui, egui::ScrollArea::vertical(), |ui| {
        heading(ui, "Settings");
        ui.label(theme::muted("The worlds your campaigns are played in, each with its own calendar, history and homebrew. Several campaigns can share one setting and its timeline."));
        ui.horizontal(|ui| {
            if ui.add(theme::primary("➕ Add setting")).clicked() {
                start_adding(app);
            }
        });
        ui.add_space(4.0);
        picker(app, ui);
        if app.world.read().unwrap().setting.is_none() {
            ui.add_space(8.0);
            ui.label(theme::muted(if app.no_campaign { "Pick a setting above to work on it, or add one." } else { "This campaign isn't played in a setting. Pick one above, or add one." }));
            return;
        }
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            for (t, l) in [(Tab::Overview, "Overview"), (Tab::Calendar, "Calendar"), (Tab::Files, "Files"), (Tab::Timeline, "Timeline"), (Tab::Graph, "Web Graph"), (Tab::Maps, "Maps"), (Tab::Content, "Content")] {
                theme::choice(ui, &mut app.campaign.setting.tab, t, l);
            }
        });
        ui.separator();
        match app.campaign.setting.tab {
            Tab::Overview => editor(app, ui, Tab::Overview),
            Tab::Calendar => {
                if !app.no_campaign {
                    date(app, ui);
                }
                ui.add_space(10.0);
                editor(app, ui, Tab::Calendar);
            }
            Tab::Files => files_tab(app, ui),
            Tab::Timeline => timeline_tab(app, ui),
            Tab::Graph => graph_tab(app, ui),
            Tab::Maps => crate::ui::setting_maps::maps_tab(app, ui),
            Tab::Content => content_tab(app, ui),
        }
    });
}

/// The types the Files tab offers; an entry may have any other type typed in.
const FILE_TYPES: [(&str, &str); 7] = [("npc", "NPC"), ("item", "Item"), ("location", "Location"), ("faction", "Faction"), ("organization", "Organization"), ("note", "Note"), ("handout", "Handout")];

/// How a type is shown: "npc" is "NPC", a type of the DM's own as typed.
fn type_label(t: &str) -> String {
    FILE_TYPES.iter().find(|(id, _)| *id == t).map(|(_, l)| l.to_string()).unwrap_or_else(|| {
        let mut c = t.chars();
        c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
    })
}

/// The DM's entries about the world (the setting's `entities.toml`): NPCs,
/// items, places, factions and notes. A list with a type filter and a search
/// on the left, the open entry on the right. Saved with the setting, so
/// every campaign in it shares them.
fn files_tab(app: &mut DmApp, ui: &mut egui::Ui) {
    let (rows, types) = {
        let w = app.world.read().unwrap();
        let Some(s) = w.setting.as_ref() else { return };
        let mut types: Vec<String> = FILE_TYPES.iter().map(|(id, _)| id.to_string()).collect();
        for e in &s.entities {
            if !e.kind.is_empty() && !types.contains(&e.kind) {
                types.push(e.kind.clone());
            }
        }
        let rows: Vec<(String, String, String, Visibility)> = s.entities.iter().map(|e| (e.id.clone(), e.name.clone(), e.kind.clone(), e.visibility)).collect();
        (rows, types)
    };
    let (setting_dir, showing) = {
        let w = app.world.read().unwrap();
        (app.paths.settings_dir.join(&w.campaign.setting), w.shown.as_ref().map(|s| s.title.clone()))
    };
    let mut show_req: Option<Option<(String, PathBuf)>> = None;
    let form = &mut app.campaign.setting;
    if form.files_new_type.is_empty() {
        form.files_new_type = "npc".into();
    }
    let mut create = false;
    let mut pick: Option<String> = None;

    ui.columns(2, |cols| {
        // ---------------- the list
        let ui = &mut cols[0];
        ui.horizontal_wrapped(|ui| {
            ui.label("Show");
            let shown = if form.files_type.is_empty() { "Every type".to_string() } else { type_label(&form.files_type) };
            egui::ComboBox::from_id_salt("files_type").selected_text(shown).show_ui(ui, |ui| {
                ui.selectable_value(&mut form.files_type, String::new(), "Every type");
                for t in &types {
                    let n = rows.iter().filter(|r| r.2 == *t).count();
                    ui.selectable_value(&mut form.files_type, t.clone(), format!("{} ({n})", type_label(t)));
                }
            });
            ui.add(theme::line_edit(&mut form.files_search).hint_text("search").desired_width(160.0));
        });
        let q = form.files_search.to_lowercase();
        let mut shown: Vec<&(String, String, String, Visibility)> = rows.iter().filter(|r| (form.files_type.is_empty() || r.2 == form.files_type) && (q.is_empty() || r.1.to_lowercase().contains(&q))).collect();
        shown.sort_by_key(|r| (types.iter().position(|t| *t == r.2), r.1.to_lowercase()));
        ui.add_space(4.0);
        if shown.is_empty() {
            ui.label(theme::muted(if rows.is_empty() { "No entries yet. Make one below." } else { "Nothing matches." }));
        }
        for (id, name, kind, vis) in shown {
            let secret = if *vis == Visibility::Dm { "  🔒" } else { "" };
            let text = format!("{name}{secret}\n{}", type_label(kind));
            if theme::chip(ui, form.files_selected.as_deref() == Some(id.as_str()), text).clicked() {
                pick = Some(id.clone());
            }
        }
        ui.add_space(8.0);
        ui.label(egui::RichText::new("New entry").strong());
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("files_new_type").selected_text(type_label(&form.files_new_type)).show_ui(ui, |ui| {
                for t in &types {
                    ui.selectable_value(&mut form.files_new_type, t.clone(), type_label(t));
                }
            });
            let typed = ui.add(theme::line_edit(&mut form.files_new_name).hint_text("its name").desired_width(180.0));
            let ready = !form.files_new_name.trim().is_empty();
            let clicked = ui.add_enabled(ready, theme::primary("➕ Add")).clicked();
            create = ready && (clicked || typed.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
        });
        ui.label(theme::muted("For another kind of entry, pick a type and rename it on the entry."));

        // ---------------- the open entry
        let ui = &mut cols[1];
        let Some(sel) = form.files_selected.clone() else {
            ui.label(theme::muted("Pick an entry, or make one."));
            return;
        };
        let mut w = app.world.write().unwrap();
        let creatures = w.library.list(dnd_core::Kind::Creature);
        let today = w.campaign.date.clone();
        let Some(s) = w.setting.as_mut() else { return };
        let Some(i) = s.entities.iter().position(|e| e.id == sel) else {
            form.files_selected = None;
            return;
        };
        // what the entry is connected to, and the events it was part of
        let cal = s.calendar.clone();
        let others: Vec<(String, String)> = s.entities.iter().filter(|o| o.id != sel).map(|o| (o.id.clone(), o.name.clone())).collect();
        let name_of = |id: &str| others.iter().find(|(o, _)| o == id).map(|(_, n)| n.clone()).unwrap_or_else(|| id.to_string());
        let incoming: Vec<(String, String, String)> = s.entities.iter().filter(|o| o.id != sel).flat_map(|o| o.links.iter().filter(|l| l.to == sel).map(move |l| (o.id.clone(), o.name.clone(), l.label.clone()))).collect();
        let events: Vec<(String, String, String)> = s.events_of(&sel).iter().map(|ev| (ev.id.clone(), cal.format(&ev.date), ev.title.clone())).collect();
        // what its text links to, what links to it, and the dates it mentions
        let names: Vec<(String, String)> = s.entities.iter().map(|o| (o.id.clone(), o.name.clone())).collect();
        let desc_pieces = s.pieces(&s.entities[i].description);
        let notes_pieces = s.pieces(&s.entities[i].dm_notes);
        let text_links: Vec<String> = s.text_links(&sel).into_iter().filter(|to| !s.entities[i].links.iter().any(|l| l.to == *to)).collect();
        let source_name = |s: &Setting, from: &Source| match from {
            Source::Entity(id) => s.entity(id).map(|e| e.name.clone()).unwrap_or_default(),
            Source::Event(id) => s.timeline.iter().find(|ev| ev.id == *id).map(|ev| format!("📅 {}", ev.title)).unwrap_or_default(),
        };
        let backlinks: Vec<(Source, String, String)> = s.backlinks(&sel).into_iter().map(|m| (m.from.clone(), source_name(s, &m.from), m.snippet)).collect();
        let unlinked: Vec<(Source, String, String)> = s.unlinked_mentions(&sel).into_iter().map(|m| (m.from.clone(), source_name(s, &m.from), m.snippet)).collect();
        let dates: Vec<(GameDate, String)> = s.dates_of(&sel).into_iter().filter(|m| !s.events_of(&sel).iter().any(|ev| cal.ordinal(&ev.date) == cal.ordinal(&m.date))).map(|m| (m.date, m.snippet)).collect();
        let mut open_entry: Option<String> = None;
        let mut open_event: Option<String> = None;
        let mut add_event = false;
        let mut clicked: Option<LinkClick> = None;
        let mut link_from: Option<Source> = None;
        let mut event_from_date: Option<(GameDate, String)> = None;
        let mut rename: Option<(String, String)> = None;
        let before = s.entities[i].clone();
        let e = &mut s.entities[i];
        // a picture dropped on the window becomes the open entry's
        if let Some(file) = crate::ui::pictures::dropped(ui.ctx()) {
            match crate::ui::pictures::import(&file, &setting_dir.join("pictures"), &e.id) {
                Ok(name) => {
                    e.image = format!("pictures/{name}");
                    form.files_note.clear();
                }
                Err(err) => form.files_note = err,
            }
        }
        // and sound files go in its audio folder, onto the entry's tracks
        let sounds = crate::ui::sounds::dropped(ui.ctx());
        if !sounds.is_empty() {
            match crate::ui::sounds::add_dropped(&sounds, &setting_dir, dnd_core::audio::AUDIO_FOLDER, &mut e.audio) {
                Ok(()) => form.files_note.clear(),
                Err(err) => form.files_note = err,
            }
        }
        if !e.image.is_empty() {
            let path = setting_dir.join(&e.image);
            match form.pictures.get(ui.ctx(), &path) {
                Some(tex) => {
                    let size = tex.size_vec2();
                    let fit = (240.0 / size.x).min(320.0 / size.y).min(1.0);
                    ui.add(egui::Image::new(&tex).fit_to_exact_size(size * fit).corner_radius(8.0));
                }
                None => {
                    ui.colored_label(theme::BAD, format!("No picture at {}", path.display()));
                }
            }
            ui.horizontal_wrapped(|ui| {
                if ui.button("🖼 Show to players").on_hover_text("Every player's app shows this picture until they close it").clicked() {
                    show_req = Some(Some((e.name.clone(), path.clone())));
                }
                if ui.button("Show without name").on_hover_text("The same, but the players don't see its name").clicked() {
                    show_req = Some(Some((String::new(), path.clone())));
                }
                if let Some(title) = &showing {
                    if ui.button("Stop showing").clicked() {
                        show_req = Some(None);
                    }
                    ui.label(theme::muted(if title.is_empty() { "Showing a picture without its name".to_string() } else { format!("Showing: {title}") }));
                }
            });
            ui.add_space(4.0);
        }
        let e = &mut s.entities[i];
        egui::Grid::new("files_entry").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
            ui.label("Name");
            let r = ui.add(theme::line_edit(&mut e.name).desired_width(f32::INFINITY)).on_hover_text("Renaming rewrites every [[link]] to it when you leave the box");
            if r.gained_focus() {
                form.rename_from = Some(format!("{sel}\n{}", e.name));
            }
            if r.lost_focus() {
                if let Some((id, old)) = form.rename_from.take().as_deref().and_then(|t| t.split_once('\n')) {
                    if id == sel && old != e.name {
                        rename = Some((old.to_string(), e.name.clone()));
                    }
                }
            }
            ui.end_row();
            ui.label("Type");
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt("files_entry_type").selected_text(type_label(&e.kind)).show_ui(ui, |ui| {
                    for (t, l) in FILE_TYPES {
                        ui.selectable_value(&mut e.kind, t.to_string(), l);
                    }
                });
                ui.add(theme::line_edit(&mut e.kind).hint_text("or your own").desired_width(120.0)).on_hover_text("Any word: shrine, ship, deity, rumour… Entries of a new type get their own filter.");
            });
            ui.end_row();
            ui.label("Who knows");
            ui.horizontal(|ui| {
                theme::choice(ui, &mut e.visibility, Visibility::Dm, "🔒 Only the DM");
                theme::choice(ui, &mut e.visibility, Visibility::Lore, "Common knowledge");
            });
            ui.end_row();
            if e.kind == "npc" || !e.statblock.is_empty() {
                ui.label("Stat block");
                let shown = creatures.iter().find(|(id, _)| *id == e.statblock).map(|(_, n)| n.clone()).unwrap_or_else(|| "none".into());
                egui::ComboBox::from_id_salt("files_statblock").selected_text(shown).width(240.0).show_ui(ui, |ui| {
                    ui.selectable_value(&mut e.statblock, String::new(), "none");
                    for (id, n) in &creatures {
                        ui.selectable_value(&mut e.statblock, id.clone(), n);
                    }
                })
                .response
                .on_hover_text("A creature from your content, so this NPC can join a fight");
                ui.end_row();
            }
            ui.label("Picture");
            ui.horizontal(|ui| {
                ui.add(theme::line_edit(&mut e.image).hint_text("drop a picture on the window").desired_width(200.0)).on_hover_text("A PNG, JPEG or WebP file in the setting's folder. Drop one on the window to copy it there and use it.");
                if !e.image.is_empty() && ui.small_button("Remove").on_hover_text("The file stays in the setting's folder").clicked() {
                    e.image.clear();
                }
                if !form.files_note.is_empty() {
                    ui.colored_label(theme::BAD, &form.files_note);
                }
                if ui.small_button("Folder").on_hover_text("Open the setting's pictures folder").clicked() {
                    let d = setting_dir.join("pictures");
                    let _ = std::fs::create_dir_all(&d);
                    let _ = open::that(&d);
                }
            });
            ui.end_row();
            ui.label("Tags");
            let mut tags = e.tags.join(", ");
            if ui.add(theme::line_edit(&mut tags).hint_text("comma separated").desired_width(f32::INFINITY)).changed() {
                e.tags = tags.split(',').map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).collect();
            }
            ui.end_row();
            ui.label("Sound");
            ui.vertical(|ui| {
                crate::ui::sounds::track_list(ui, "entity_audio", &mut e.audio, Some(&setting_dir), &mut app.audio, " to this entry");
            });
            ui.end_row();
        });
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Description").strong());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let label = if form.files_editing { "✔ Done" } else { "✏ Edit" };
                if ui.button(label).on_hover_text("Write [[a name]] to link an entry, or [[30 Deepdark 1038]] for a date").clicked() {
                    form.files_editing = !form.files_editing;
                    form.complete = None;
                }
                if form.files_editing {
                    ui.label(theme::muted("[[ links an entry or a date"));
                }
            });
        });
        if form.files_editing {
            link_edit(ui, &mut e.description, &names, &mut form.complete, "files_desc", "What the players can learn: looks, history, what it's known for", 4);
            ui.label(egui::RichText::new("DM notes").strong());
            link_edit(ui, &mut e.dm_notes, &names, &mut form.complete, "files_notes", "Secrets, plans, stats, reminders: never shown to players", 3);
        } else {
            let read = |ui: &mut egui::Ui, pieces: &[Piece], empty: &str| {
                let mut c = None;
                theme::card().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    if pieces.is_empty() {
                        ui.label(theme::muted(empty));
                    } else {
                        c = linked_text(ui, pieces, &cal, &names);
                    }
                });
                c
            };
            clicked = read(ui, &desc_pieces, "Nothing written yet. Edit to write it.");
            ui.label(egui::RichText::new("DM notes").strong());
            clicked = clicked.or(read(ui, &notes_pieces, "No notes."));
        }

        // ---- connections to other entries (the Web Graph draws them)
        ui.add_space(6.0);
        ui.label(egui::RichText::new("Connections").strong()).on_hover_text("How this entry relates to others: \"member of\" House Holt, \"rival of\" the Pale Abbot. They are drawn on the Web Graph.");
        let mut unlink = None;
        for (n, l) in e.links.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(theme::muted(if l.label.is_empty() { "→".to_string() } else { format!("→ {}", l.label) }));
                if ui.link(name_of(&l.to)).clicked() {
                    open_entry = Some(l.to.clone());
                }
                if ui.small_button("✖").on_hover_text("Remove this connection").clicked() {
                    unlink = Some(n);
                }
            });
        }
        if let Some(n) = unlink {
            e.links.remove(n);
        }
        for (from, from_name, label) in &incoming {
            ui.horizontal(|ui| {
                if ui.link(from_name).clicked() {
                    open_entry = Some(from.clone());
                }
                ui.label(theme::muted(if label.is_empty() { "→ this".to_string() } else { format!("{label} this") }));
            });
        }
        for to in &text_links {
            ui.horizontal(|ui| {
                ui.label(theme::muted("→ mentions"));
                if ui.link(name_of(to)).on_hover_text("A [[link]] in this entry's text").clicked() {
                    open_entry = Some(to.clone());
                }
            });
        }
        if e.links.is_empty() && incoming.is_empty() && text_links.is_empty() {
            ui.label(theme::muted("Not connected to anything yet."));
        }
        if !others.is_empty() {
            ui.horizontal_wrapped(|ui| {
                let shown = others.iter().find(|(id, _)| *id == form.link_to).map(|(_, n)| n.clone()).unwrap_or_else(|| "connect to…".into());
                egui::ComboBox::from_id_salt("files_link_to").selected_text(shown).width(180.0).show_ui(ui, |ui| {
                    for (id, n) in &others {
                        ui.selectable_value(&mut form.link_to, id.clone(), n);
                    }
                });
                ui.add(theme::line_edit(&mut form.link_label).hint_text("how: member of, sister…").desired_width(170.0));
                let ready = others.iter().any(|(id, _)| *id == form.link_to);
                if ui.add_enabled(ready, egui::Button::new("➕ Connect")).clicked() {
                    e.links.push(EntityLink { to: std::mem::take(&mut form.link_to), label: std::mem::take(&mut form.link_label).trim().to_string() });
                }
            });
        }

        // ---- what mentions this entry, linked or not
        let source_click = |ui: &mut egui::Ui, from: &Source, name: &str| -> Option<Source> { ui.link(name).clicked().then(|| from.clone()) };
        let mut go: Option<Source> = None;
        ui.add_space(6.0);
        ui.label(egui::RichText::new(format!("Linked from ({})", backlinks.len())).strong()).on_hover_text("Entries and events whose text has a [[link]] to this one");
        for (from, name, snip) in &backlinks {
            ui.horizontal_wrapped(|ui| {
                go = go.take().or(source_click(ui, from, name));
                ui.label(theme::muted(snip));
            });
        }
        if backlinks.is_empty() {
            ui.label(theme::muted("Nothing links here yet."));
        }
        if !unlinked.is_empty() {
            ui.label(egui::RichText::new(format!("Mentioned without a link ({})", unlinked.len())).strong()).on_hover_text("Texts that say this entry's name without [[ ]]");
            for (from, name, snip) in &unlinked {
                ui.horizontal_wrapped(|ui| {
                    if ui.small_button("🔗 Link").on_hover_text("Put [[ ]] around the name there").clicked() {
                        link_from = Some(from.clone());
                    }
                    go = go.take().or(source_click(ui, from, name));
                    ui.label(theme::muted(snip));
                });
            }
        }
        match go {
            Some(Source::Entity(id)) => open_entry = Some(id),
            Some(Source::Event(id)) => open_event = Some(id),
            None => {}
        }

        // ---- the events this entry was part of (the Timeline tab lists them all)
        ui.add_space(6.0);
        ui.label(egui::RichText::new("Timeline").strong());
        for (id, date, title) in &events {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(date).color(theme::ORANGE));
                if ui.link(title).on_hover_text("Open on the Timeline tab").clicked() {
                    open_event = Some(id.clone());
                }
            });
        }
        for (d, snip) in &dates {
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new(cal.format(d)).color(theme::ORANGE)).on_hover_text("A date written in this entry's text");
                ui.label(theme::muted(snip));
                if ui.small_button("➕ Make it an event").on_hover_text("An event on this date, linked to this entry").clicked() {
                    event_from_date = Some((d.clone(), snip.clone()));
                }
            });
        }
        if events.is_empty() && dates.is_empty() {
            ui.label(theme::muted("No events yet."));
        }
        egui::CollapsingHeader::new("➕ Add an event").id_salt(("files_add_event", &sel)).show(ui, |ui| {
            let d = form.event_date.get_or_insert_with(|| cal.normalize(&today.clone().unwrap_or_else(|| cal.first_day(1))));
            date_edit(ui, &cal, d, "files_event_date");
            ui.add(theme::line_edit(&mut form.event_title).hint_text("what happened").desired_width(f32::INFINITY));
            ui.add(egui::TextEdit::multiline(&mut form.event_desc).hint_text("the story of it (optional)").desired_rows(3).desired_width(f32::INFINITY));
            add_event = ui.add_enabled(!form.event_title.trim().is_empty(), theme::primary("Add event")).clicked();
        });
        let mut delete = false;
        ui.horizontal(|ui| {
            if form.files_confirm_delete {
                delete = ui.button("Delete for good").clicked();
                if ui.button("Cancel").clicked() {
                    form.files_confirm_delete = false;
                }
            } else if ui.button("🗑 Delete").clicked() {
                form.files_confirm_delete = true;
            }
        });
        if let Some((old, new)) = rename {
            s.rename_links(&old, &new);
            w.touch();
            return;
        }
        if let Some(from) = link_from {
            if s.link_mention(&from, &sel) {
                w.touch();
            }
            return;
        }
        if let Some((date, snip)) = event_from_date {
            let title: String = if snip.chars().count() > 60 { format!("{}…", snip.chars().take(60).collect::<String>().trim_end()) } else { snip.clone() };
            let id = unique_event_id(s, &title);
            s.timeline.push(TimelineEvent { audio: Vec::new(), id: id.clone(), title, date, kind: "history".into(), visibility: before.visibility, campaign: String::new(), session: None, entities: vec![sel.clone()], description: snip });
            w.touch();
            form.timeline_selected = Some(id);
            return;
        }
        match clicked {
            Some(LinkClick::Entry(id)) => open_entry = Some(id),
            Some(LinkClick::Date(d)) => {
                form.timeline_scroll_to = Some(d);
                form.tab = Tab::Timeline;
            }
            Some(LinkClick::Make(name)) => {
                let id = new_entity(s, "note", &name);
                w.touch();
                form.files_selected = Some(id);
                form.files_editing = true;
                form.files_confirm_delete = false;
                form.files_type.clear();
                return;
            }
            Some(LinkClick::Audio(name)) => app.audio.pending = Some(name),
            None => {}
        }
        if add_event {
            let date = form.event_date.take().unwrap_or_else(|| cal.first_day(1));
            let title = std::mem::take(&mut form.event_title).trim().to_string();
            let id = unique_event_id(s, &title);
            s.timeline.push(TimelineEvent { audio: Vec::new(), id, title, date, kind: "history".into(), visibility: before.visibility, campaign: String::new(), session: None, entities: vec![sel.clone()], description: std::mem::take(&mut form.event_desc).trim().to_string() });
            w.touch();
        } else if delete {
            s.remove_entity(&sel);
            form.files_selected = None;
            form.files_confirm_delete = false;
            w.touch();
        } else if s.entities.get(i) != Some(&before) {
            w.touch();
        }
        if let Some(id) = open_entry {
            form.files_selected = Some(id);
            form.files_editing = false;
            form.complete = None;
            form.files_confirm_delete = false;
        }
        if let Some(id) = open_event {
            form.timeline_selected = Some(id);
            form.tab = Tab::Timeline;
        }
    });

    if let Some(req) = show_req {
        app.world.write().unwrap().show_picture(req);
    }
    if let Some(id) = pick {
        app.campaign.setting.files_selected = Some(id);
        app.campaign.setting.files_confirm_delete = false;
        app.campaign.setting.files_editing = false;
        app.campaign.setting.complete = None;
    }
    if create {
        let form = &mut app.campaign.setting;
        let name = form.files_new_name.trim().to_string();
        let kind = form.files_new_type.clone();
        let mut w = app.world.write().unwrap();
        let Some(s) = w.setting.as_mut() else { return };
        let id = new_entity(s, &kind, &name);
        w.touch();
        form.files_new_name.clear();
        form.files_editing = true;
        form.files_selected = Some(id);
        form.files_confirm_delete = false;
        // show the new entry even when the filter was on another type
        if !form.files_type.is_empty() && form.files_type != form.files_new_type {
            form.files_type.clear();
        }
    }
}

/// A `[[link]]` being typed in one text box: the bytes after `[[` up to the cursor.
pub struct Complete {
    field: String,
    start: usize,
    end: usize,
}

/// A text box for text with `[[links]]`. Typing `[[` offers the entries
/// whose names match what follows; picking one finishes the link. True when
/// the text changed.
pub fn link_edit(ui: &mut egui::Ui, text: &mut String, names: &[(String, String)], complete: &mut Option<Complete>, salt: &str, hint: &str, rows: usize) -> bool {
    let id = ui.make_persistent_id(("link_edit", salt));
    let out = egui::TextEdit::multiline(text).id(id).hint_text(hint).desired_rows(rows).desired_width(f32::INFINITY).show(ui);
    let mut changed = out.response.changed();
    let focused = out.response.has_focus();
    if focused {
        // an open [[ before the cursor, on its line
        let open = out.cursor_range.and_then(|cr| {
            let b = text.char_indices().nth(cr.primary.ccursor.index).map(|(i, _)| i).unwrap_or(text.len());
            let a = text[..b].rfind("[[")?;
            let typed = &text[a + 2..b];
            (!typed.contains("]]") && !typed.contains('\n') && !typed.contains('|') && !typed.contains('#')).then(|| Complete { field: salt.to_string(), start: a + 2, end: b })
        });
        if open.is_some() || complete.as_ref().is_some_and(|c| c.field == salt) {
            *complete = open;
        }
    }
    let mine = complete.as_ref().filter(|c| c.field == salt && c.end <= text.len() && text.is_char_boundary(c.start) && text.is_char_boundary(c.end) && c.start <= c.end).map(|c| (c.start, c.end));
    if let Some((start, end)) = mine {
        let typed = text[start..end].trim().to_lowercase();
        let mut found: Vec<&(String, String)> = names.iter().filter(|(_, n)| n.to_lowercase().contains(&typed)).collect();
        found.sort_by_key(|(_, n)| (!n.to_lowercase().starts_with(&typed), n.to_lowercase()));
        let mut pick: Option<String> = None;
        theme::card().show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(theme::muted("Link to"));
                for (_, n) in found.iter().take(8) {
                    if ui.button(n).clicked() {
                        pick = Some(n.clone());
                    }
                }
                if found.is_empty() {
                    ui.label(theme::muted(if typed.is_empty() { "no entries yet" } else { "no entry by that name: close it with ]] to link it anyway, or write a date" }));
                }
            });
        });
        if let Some(n) = pick {
            let closed = text[end..].starts_with("]]");
            text.replace_range(start..end, &if closed { n.clone() } else { format!("{n}]]") });
            let cursor = text[..start + n.len() + 2].chars().count();
            if let Some(mut st) = egui::text_edit::TextEditState::load(ui.ctx(), id) {
                st.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(cursor))));
                st.store(ui.ctx(), id);
            }
            ui.memory_mut(|m| m.request_focus(id));
            *complete = None;
            changed = true;
        } else if !focused && !ui.input(|i| i.pointer.any_down()) {
            // left the box (a click on a name lands when the button is let go)
            *complete = None;
        }
    }
    changed
}

/// What a click on a link in read text asks for.
pub enum LinkClick {
    Entry(String),
    Date(GameDate),
    /// No entry has that name: make one.
    Make(String),
    /// A sound track to play or stop, by name.
    Audio(String),
}

/// Text drawn with its `[[links]]` as links: entries to open, dates to find
/// on the timeline, and names of entries not made yet.
pub fn linked_text(ui: &mut egui::Ui, pieces: &[Piece], cal: &Calendar, names: &[(String, String)]) -> Option<LinkClick> {
    enum Bit<'a> {
        Words(&'a str),
        Link(&'a Piece),
    }
    let mut paragraphs: Vec<Vec<Bit>> = vec![Vec::new()];
    for p in pieces {
        match p {
            Piece::Text(t) => {
                for (n, line) in t.split('\n').enumerate() {
                    if n > 0 {
                        paragraphs.push(Vec::new());
                    }
                    if !line.is_empty() {
                        paragraphs.last_mut().unwrap().push(Bit::Words(line));
                    }
                }
            }
            link => paragraphs.last_mut().unwrap().push(Bit::Link(link)),
        }
    }
    let mut clicked = None;
    for para in paragraphs {
        if para.is_empty() {
            ui.label("");
            continue;
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for bit in para {
                match bit {
                    Bit::Words(t) => {
                        for w in t.split_inclusive(' ') {
                            ui.label(w);
                        }
                    }
                    Bit::Link(Piece::Link { shown, target, raw }) => match target {
                        Target::Entity(id) => {
                            let name = names.iter().find(|(e, _)| e == id).map(|(_, n)| n.as_str()).unwrap_or(id);
                            let r = ui.add(egui::Label::new(egui::RichText::new(shown).color(theme::PC_BLUE).underline()).sense(egui::Sense::click())).on_hover_cursor(egui::CursorIcon::PointingHand);
                            if r.on_hover_text(format!("Open {name}")).clicked() {
                                clicked = Some(LinkClick::Entry(id.clone()));
                            }
                        }
                        Target::Date(d) => {
                            let r = ui.add(egui::Label::new(egui::RichText::new(shown).color(theme::ORANGE).underline()).sense(egui::Sense::click())).on_hover_cursor(egui::CursorIcon::PointingHand);
                            if r.on_hover_text(format!("{}: find it on the Timeline", cal.format(d))).clicked() {
                                clicked = Some(LinkClick::Date(d.clone()));
                            }
                        }
                        Target::Audio(name) => {
                            let r = ui.add(egui::Button::new(egui::RichText::new(format!("▶ {name}")).color(theme::ORANGE)).small()).on_hover_text("Play or stop this sound (a track of the campaign, its map or the setting)");
                            if r.clicked() {
                                clicked = Some(LinkClick::Audio(name.clone()));
                            }
                        }
                        Target::Missing => {
                            let name = dnd_core::wikilinks::wikilinks(raw).first().map(|l| l.target.clone()).unwrap_or_else(|| shown.clone());
                            let r = ui.add(egui::Label::new(egui::RichText::new(shown).color(theme::MUTED).italics().underline()).sense(egui::Sense::click())).on_hover_cursor(egui::CursorIcon::PointingHand);
                            if r.on_hover_text(format!("No entry named \"{name}\" yet. Click to make one.")).clicked() {
                                clicked = Some(LinkClick::Make(name));
                            }
                        }
                    },
                    Bit::Link(Piece::Text(_)) => {}
                }
            }
        });
    }
    clicked
}

/// Make an entry of a type and name, with an id no other entry has.
pub fn new_entity(s: &mut Setting, kind: &str, name: &str) -> String {
    let base = dnd_core::Character::slug(&format!("{kind} {name}"));
    let mut id = base.clone();
    let mut n = 2;
    while s.entities.iter().any(|e| e.id == id) {
        id = format!("{base}_{n}");
        n += 1;
    }
    s.entities.push(Entity { id: id.clone(), kind: kind.to_string(), name: name.to_string(), ..Default::default() });
    id
}

/// Year, month and day of the setting's calendar. True when changed.
fn date_edit(ui: &mut egui::Ui, cal: &Calendar, d: &mut GameDate, salt: &str) -> bool {
    let before = d.clone();
    ui.horizontal_wrapped(|ui| {
        ui.label("Year");
        ui.add(egui::DragValue::new(&mut d.year).speed(0.2));
        let (era, shown) = cal.era_year(d.year);
        if let Some(e) = era {
            ui.label(theme::muted(format!("= {shown} {}", if e.abbr.is_empty() { &e.name } else { &e.abbr })));
        }
        ui.label("Month");
        let month_name = cal.month(&d.month).map(|m| m.name.clone()).unwrap_or_default();
        egui::ComboBox::from_id_salt((salt, "month")).selected_text(month_name).show_ui(ui, |ui| {
            for m in &cal.months {
                ui.selectable_value(&mut d.month, m.id.clone(), &m.name);
            }
        });
        let days = cal.month(&d.month).map(|m| m.days.max(1)).unwrap_or(1);
        ui.label("Day");
        ui.add(egui::DragValue::new(&mut d.day).range(1..=days));
    });
    *d = cal.normalize(d);
    *d != before
}

/// An id for a new event that no other event has.
fn unique_event_id(s: &Setting, title: &str) -> String {
    let base = dnd_core::Character::slug(&format!("evt {title}"));
    let mut id = base.clone();
    let mut n = 2;
    while s.timeline.iter().any(|e| e.id == id) {
        id = format!("{base}_{n}");
        n += 1;
    }
    id
}

/// The kinds of event offered; an event may have any other kind typed in.
const EVENT_KINDS: [(&str, &str); 4] = [("history", "History"), ("planned", "Planned"), ("session", "Session"), ("secret", "Secret")];

/// The world's events in date order, today marked among them: a filter by
/// kind and a search, a form to add one, and the open event to edit
/// (when, what, who knows, the entries it involves).
fn timeline_tab(app: &mut DmApp, ui: &mut egui::Ui) {
    let setting_dir = app.paths.settings_dir.join(&app.world.read().unwrap().campaign.setting);
    let mut w = app.world.write().unwrap();
    let today = w.campaign.date.clone();
    let Some(s) = w.setting.as_mut() else { return };
    let before = s.timeline.clone();
    let cal = s.calendar.clone();
    let today = today.map(|d| cal.normalize(&d)).unwrap_or_else(|| cal.first_day(1));
    let form = &mut app.campaign.setting;
    let entries: Vec<(String, String)> = s.entities.iter().map(|e| (e.id.clone(), e.name.clone())).collect();
    let name_of = |id: &str| entries.iter().find(|(e, _)| e == id).map(|(_, n)| n.clone()).unwrap_or_else(|| id.to_string());
    let mut kinds: Vec<String> = EVENT_KINDS.iter().map(|(k, _)| k.to_string()).collect();
    for ev in &s.timeline {
        if !ev.kind.is_empty() && !kinds.contains(&ev.kind) {
            kinds.push(ev.kind.clone());
        }
    }
    let kind_label = |k: &str| EVENT_KINDS.iter().find(|(id, _)| *id == k).map(|(_, l)| l.to_string()).unwrap_or_else(|| type_label(k));
    if form.event_kind.is_empty() {
        form.event_kind = "history".into();
    }

    // ---- add an event
    heading(ui, "Add an event");
    let d = form.event_date.get_or_insert_with(|| today.clone());
    date_edit(ui, &cal, d, "timeline_new_date");
    ui.horizontal_wrapped(|ui| {
        egui::ComboBox::from_id_salt("timeline_new_kind").selected_text(kind_label(&form.event_kind)).show_ui(ui, |ui| {
            for k in &kinds {
                ui.selectable_value(&mut form.event_kind, k.clone(), kind_label(k));
            }
        });
        ui.add(theme::line_edit(&mut form.event_title).hint_text("what happened").desired_width(320.0));
        if ui.add_enabled(!form.event_title.trim().is_empty(), theme::primary("➕ Add event")).clicked() {
            let title = std::mem::take(&mut form.event_title).trim().to_string();
            let id = unique_event_id(s, &title);
            let date = form.event_date.take().unwrap_or_else(|| today.clone());
            let visibility = if form.event_kind == "secret" || form.event_kind == "planned" { Visibility::Dm } else { Visibility::Lore };
            s.timeline.push(TimelineEvent { audio: Vec::new(), id: id.clone(), title, date, kind: form.event_kind.clone(), visibility, campaign: String::new(), session: None, entities: Vec::new(), description: String::new() });
            form.timeline_selected = Some(id);
        }
    });
    ui.label(theme::muted("Events can also be added from an entry on the Files tab, already linked to it."));

    // ---- the list
    heading(ui, "Timeline");
    ui.horizontal_wrapped(|ui| {
        ui.label("Show");
        let shown = if form.timeline_kind.is_empty() { "Every kind".to_string() } else { kind_label(&form.timeline_kind) };
        egui::ComboBox::from_id_salt("timeline_kind").selected_text(shown).show_ui(ui, |ui| {
            ui.selectable_value(&mut form.timeline_kind, String::new(), "Every kind");
            for k in &kinds {
                let n = s.timeline.iter().filter(|e| e.kind == *k).count();
                ui.selectable_value(&mut form.timeline_kind, k.clone(), format!("{} ({n})", kind_label(k)));
            }
        });
        ui.add(theme::line_edit(&mut form.timeline_search).hint_text("search").desired_width(180.0));
        let mut show = !form.timeline_hide_mentions;
        if ui.checkbox(&mut show, "Dates written in entries").on_hover_text("[[30 Deepdark 1038]] in an entry's text shows here at its date").changed() {
            form.timeline_hide_mentions = !show;
        }
    });
    let q = form.timeline_search.to_lowercase();
    let mut order: Vec<usize> = (0..s.timeline.len())
        .filter(|&i| {
            let ev = &s.timeline[i];
            (form.timeline_kind.is_empty() || ev.kind == form.timeline_kind) && (q.is_empty() || ev.title.to_lowercase().contains(&q) || ev.description.to_lowercase().contains(&q) || ev.entities.iter().any(|x| name_of(x).to_lowercase().contains(&q)))
        })
        .collect();
    order.sort_by_key(|&i| cal.ordinal(&s.timeline[i].date));
    // dates written in entries, unless an event of that day already involves the entry
    let mentions: Vec<(GameDate, String, String)> = if form.timeline_hide_mentions || !form.timeline_kind.is_empty() {
        Vec::new()
    } else {
        s.date_mentions()
            .into_iter()
            .filter_map(|m| match m.from {
                Source::Entity(id) => Some((m.date, id, m.snippet)),
                Source::Event(_) => None,
            })
            .filter(|(d, id, _)| !s.timeline.iter().any(|ev| cal.ordinal(&ev.date) == cal.ordinal(d) && ev.entities.contains(id)))
            .filter(|(_, id, snip)| q.is_empty() || snip.to_lowercase().contains(&q) || name_of(id).to_lowercase().contains(&q))
            .collect()
    };
    let ev_pieces: Vec<Vec<Piece>> = s.timeline.iter().map(|ev| s.pieces(&ev.description)).collect();
    // events and dates together, by date
    let mut rows: Vec<(i64, Result<usize, usize>)> = order.iter().map(|&i| (cal.ordinal(&s.timeline[i].date), Ok(i))).chain(mentions.iter().enumerate().map(|(k, m)| (cal.ordinal(&m.0), Err(k)))).collect();
    rows.sort_by_key(|r| r.0);
    if rows.is_empty() {
        ui.label(theme::muted(if s.timeline.is_empty() { "No events yet." } else { "Nothing matches." }));
    }
    let today_n = cal.ordinal(&today);
    // with no campaign running there is no today to mark
    let mut today_shown = app.no_campaign;
    let mut remove: Option<usize> = None;
    let mut open_entry: Option<String> = None;
    let mut make_entry: Option<String> = None;
    let mut make_event: Option<usize> = None;
    let mut scroll_to = form.timeline_scroll_to.take().map(|d| cal.ordinal(&d));
    for (n, row) in rows {
        if scroll_to.is_some_and(|t| n >= t) {
            ui.scroll_to_cursor(Some(egui::Align::Center));
            scroll_to = None;
        }
        let i = match row {
            Ok(i) => i,
            Err(k) => {
                if !today_shown && n > today_n {
                    today_shown = true;
                    ui.label(egui::RichText::new(format!("▶ Today: {}", cal.format(&today))).color(theme::GOOD).strong());
                }
                let (d, id, snip) = &mentions[k];
                egui::Frame::new().inner_margin(egui::Margin::symmetric(14, 4)).show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(egui::RichText::new(cal.format(d)).color(theme::ORANGE).italics());
                        ui.label(theme::muted("written in"));
                        if ui.link(name_of(id)).on_hover_text("Open on the Files tab").clicked() {
                            open_entry = Some(id.clone());
                        }
                        ui.label(theme::muted(snip));
                        if ui.small_button("➕ Make it an event").on_hover_text("An event on this date, linked to the entry").clicked() {
                            make_event = Some(k);
                        }
                    });
                });
                continue;
            }
        };
        if !today_shown && n > today_n {
            today_shown = true;
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(format!("▶ Today: {}", cal.format(&today))).color(theme::GOOD).strong());
            });
        }
        let open = form.timeline_selected.as_deref() == Some(s.timeline[i].id.as_str());
        let frame = if open { theme::card_hi() } else { theme::card() };
        frame.show(ui, |ui| {
            ui.set_width(ui.available_width());
            let ev = &mut s.timeline[i];
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new(cal.format(&ev.date)).color(theme::ORANGE));
                ui.label(egui::RichText::new(&ev.title).strong());
                ui.label(theme::muted(kind_label(&ev.kind)));
                if ev.visibility == Visibility::Dm {
                    ui.label("🔒");
                }
                if !ev.campaign.is_empty() {
                    ui.label(theme::muted(format!("({})", ev.campaign)));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button(if open { "Close" } else { "Edit" }).clicked() {
                        form.timeline_selected = if open { None } else { Some(ev.id.clone()) };
                        form.timeline_confirm_delete = false;
                    }
                });
            });
            if !ev.entities.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    for x in &ev.entities {
                        if ui.small_button(name_of(x)).on_hover_text("Open on the Files tab").clicked() {
                            open_entry = Some(x.clone());
                        }
                    }
                });
            }
            if !open {
                if !ev.description.is_empty() {
                    match linked_text(ui, &ev_pieces[i], &cal, &entries) {
                        Some(LinkClick::Entry(id)) => open_entry = Some(id),
                        Some(LinkClick::Date(d)) => form.timeline_scroll_to = Some(d),
                        Some(LinkClick::Make(name)) => make_entry = Some(name),
                        Some(LinkClick::Audio(name)) => app.audio.pending = Some(name),
                        None => {}
                    }
                }
                return;
            }
            // the open event
            ui.add(theme::line_edit(&mut ev.title).desired_width(f32::INFINITY));
            date_edit(ui, &cal, &mut ev.date, &format!("timeline_{}", ev.id));
            ui.horizontal_wrapped(|ui| {
                egui::ComboBox::from_id_salt(("timeline_kind_of", &ev.id)).selected_text(kind_label(&ev.kind)).show_ui(ui, |ui| {
                    for (k, l) in EVENT_KINDS {
                        ui.selectable_value(&mut ev.kind, k.to_string(), l);
                    }
                });
                ui.add(theme::line_edit(&mut ev.kind).hint_text("or your own").desired_width(110.0));
                theme::choice(ui, &mut ev.visibility, Visibility::Dm, "🔒 Only the DM");
                theme::choice(ui, &mut ev.visibility, Visibility::Lore, "Common knowledge");
            });
            link_edit(ui, &mut ev.description, &entries, &mut form.complete, &format!("timeline_desc_{}", ev.id), "What happened: [[a name]] links an entry", 3);
            // sound for the event: dropped files go in the setting's audio folder
            let sounds = crate::ui::sounds::dropped(ui.ctx());
            if !sounds.is_empty() {
                match crate::ui::sounds::add_dropped(&sounds, &setting_dir, dnd_core::audio::AUDIO_FOLDER, &mut ev.audio) {
                    Ok(()) => form.files_note.clear(),
                    Err(err) => form.files_note = err,
                }
            }
            if !ev.audio.is_empty() {
                ui.label(theme::accent("♫ Sound"));
            }
            crate::ui::sounds::track_list(ui, &format!("event_audio_{}", ev.id), &mut ev.audio, Some(&setting_dir), &mut app.audio, " to this event");
            if !form.files_note.is_empty() {
                ui.colored_label(theme::BAD, &form.files_note);
            }
            ui.horizontal_wrapped(|ui| {
                ui.label("Involves");
                let mut drop_entity = None;
                for (n, x) in ev.entities.iter().enumerate() {
                    if ui.small_button(format!("{} ✖", name_of(x))).on_hover_text("Take it out of this event").clicked() {
                        drop_entity = Some(n);
                    }
                }
                if let Some(n) = drop_entity {
                    ev.entities.remove(n);
                }
                let shown = entries.iter().find(|(id, _)| *id == form.timeline_add_entity).map(|(_, n)| n.clone()).unwrap_or_else(|| "add an entry…".into());
                egui::ComboBox::from_id_salt(("timeline_add_entity", &ev.id)).selected_text(shown).width(170.0).show_ui(ui, |ui| {
                    for (id, n) in entries.iter().filter(|(id, _)| !ev.entities.contains(id)) {
                        ui.selectable_value(&mut form.timeline_add_entity, id.clone(), n);
                    }
                });
                if !form.timeline_add_entity.is_empty() && !ev.entities.contains(&form.timeline_add_entity) && entries.iter().any(|(id, _)| *id == form.timeline_add_entity) {
                    ev.entities.push(std::mem::take(&mut form.timeline_add_entity));
                }
            });
            ui.horizontal(|ui| {
                if form.timeline_confirm_delete {
                    if ui.button("Delete for good").clicked() {
                        remove = Some(i);
                    }
                    if ui.button("Cancel").clicked() {
                        form.timeline_confirm_delete = false;
                    }
                } else if ui.button("🗑 Delete").clicked() {
                    form.timeline_confirm_delete = true;
                }
            });
        });
    }
    if !today_shown && !s.timeline.is_empty() {
        ui.label(egui::RichText::new(format!("▶ Today: {}", cal.format(&today))).color(theme::GOOD).strong());
    }
    if scroll_to.is_some() {
        ui.scroll_to_cursor(Some(egui::Align::Center));
    }
    if let Some(i) = remove {
        s.timeline.remove(i);
        form.timeline_selected = None;
        form.timeline_confirm_delete = false;
    }
    if let Some(k) = make_event {
        let (date, id, snip) = mentions[k].clone();
        let title: String = if snip.chars().count() > 60 { format!("{}…", snip.chars().take(60).collect::<String>().trim_end()) } else { snip.clone() };
        let visibility = s.entity(&id).map(|e| e.visibility).unwrap_or(Visibility::Dm);
        let ev_id = unique_event_id(s, &title);
        s.timeline.push(TimelineEvent { audio: Vec::new(), id: ev_id.clone(), title, date, kind: "history".into(), visibility, campaign: String::new(), session: None, entities: vec![id], description: snip });
        form.timeline_selected = Some(ev_id);
    }
    let made = make_entry.map(|name| new_entity(s, "note", &name));
    if s.timeline != before || made.is_some() {
        w.touch();
    }
    if let Some(id) = made.clone().or(open_entry) {
        // a new entry opens to be written
        form.files_editing = made.is_some();
        form.files_selected = Some(id);
        form.complete = None;
        form.tab = Tab::Files;
    }
}

/// The Web Graph's layout: where each entry sits (in graph units, around
/// 0,0), how much it may still move, the entry being dragged, and filters.
#[derive(Default)]
pub struct Graph {
    pos: std::collections::HashMap<String, egui::Vec2>,
    /// The layout settles as this cools; a change heats it up again.
    heat: f32,
    dragging: Option<String>,
    /// The entries last laid out, to notice new or removed ones.
    laid_out: Vec<String>,
    /// The type shown (empty = every type).
    kind: String,
    /// Entries in the same timeline event are drawn as connected too.
    with_events: bool,
}

/// A colour for each type of entry.
fn type_color(t: &str) -> egui::Color32 {
    match t {
        "npc" => theme::ORANGE,
        "location" => theme::GOOD,
        "faction" => theme::PC_BLUE,
        "organization" => theme::CONDITION,
        "item" => egui::Color32::from_rgb(255, 214, 10),
        "note" => theme::MUTED,
        other => {
            const MORE: [egui::Color32; 4] = [egui::Color32::from_rgb(255, 105, 180), egui::Color32::from_rgb(100, 210, 255), egui::Color32::from_rgb(172, 142, 104), egui::Color32::from_rgb(48, 209, 160)];
            MORE[other.bytes().map(usize::from).sum::<usize>() % MORE.len()]
        }
    }
}

/// How entries connect: a dot for each entry, a line for each connection
/// (and, if asked, for entries in the same event). The layout settles by
/// itself; drag a dot to move it, click one to open it on the Files tab.
fn graph_tab(app: &mut DmApp, ui: &mut egui::Ui) {
    let (nodes, links, event_links) = {
        let w = app.world.read().unwrap();
        let Some(s) = w.setting.as_ref() else { return };
        let nodes: Vec<(String, String, String, Visibility, String)> = s.entities.iter().map(|e| (e.id.clone(), e.name.clone(), e.kind.clone(), e.visibility, e.description.clone())).collect();
        let mut event_links: Vec<(String, String, String)> = Vec::new();
        for ev in &s.timeline {
            for (a, x) in ev.entities.iter().enumerate() {
                for y in &ev.entities[a + 1..] {
                    if x != y && s.entity(x).is_some() && s.entity(y).is_some() {
                        event_links.push((x.clone(), y.clone(), ev.title.clone()));
                    }
                }
            }
        }
        let mut links = s.connections();
        links.extend(s.text_connections().into_iter().map(|(a, b)| (a, b, String::new())));
        (nodes, links, event_links)
    };
    let g = &mut app.campaign.setting.graph;
    let mut types: Vec<String> = FILE_TYPES.iter().map(|(t, _)| t.to_string()).filter(|t| nodes.iter().any(|n| n.2 == *t)).collect();
    for n in &nodes {
        if !n.2.is_empty() && !types.contains(&n.2) {
            types.push(n.2.clone());
        }
    }
    let mut reshuffle = false;
    ui.horizontal_wrapped(|ui| {
        ui.label("Show");
        let shown = if g.kind.is_empty() { "Every type".to_string() } else { type_label(&g.kind) };
        egui::ComboBox::from_id_salt("graph_kind").selected_text(shown).show_ui(ui, |ui| {
            ui.selectable_value(&mut g.kind, String::new(), "Every type");
            for t in &types {
                ui.selectable_value(&mut g.kind, t.clone(), type_label(t));
            }
        });
        if ui.checkbox(&mut g.with_events, "Entries in the same event are connected").changed() {
            g.heat = g.heat.max(20.0);
        }
        reshuffle = ui.button("⟳ Lay out again").clicked();
        // the legend
        for t in &types {
            ui.label(egui::RichText::new("●").color(type_color(t)));
            ui.label(theme::muted(type_label(t)));
        }
    });
    let shown: Vec<&(String, String, String, Visibility, String)> = nodes.iter().filter(|n| g.kind.is_empty() || n.2 == g.kind).collect();
    if shown.is_empty() {
        ui.add_space(8.0);
        ui.label(theme::muted(if nodes.is_empty() { "No entries yet. Make some on the Files tab, then connect them there." } else { "No entries of that type." }));
        return;
    }
    let visible = |id: &str| shown.iter().any(|n| n.0 == id);
    let mut edges: Vec<(String, String, String, bool)> = links.into_iter().filter(|(a, b, _)| visible(a) && visible(b)).map(|(a, b, l)| (a, b, l, false)).collect();
    if g.with_events {
        edges.extend(event_links.into_iter().filter(|(a, b, _)| visible(a) && visible(b)).map(|(a, b, l)| (a, b, l, true)));
    }

    // new or removed entries: place the new ones on a ring and settle again
    let ids: Vec<String> = shown.iter().map(|n| n.0.clone()).collect();
    if ids != g.laid_out || reshuffle {
        if reshuffle {
            g.pos.clear();
        }
        let count = ids.len().max(1) as f32;
        for (k, id) in ids.iter().enumerate() {
            g.pos.entry(id.clone()).or_insert_with(|| {
                let a = k as f32 / count * std::f32::consts::TAU;
                egui::vec2(a.cos(), a.sin()) * (60.0 + 18.0 * count)
            });
        }
        g.pos.retain(|id, _| ids.contains(id));
        g.laid_out = ids.clone();
        g.heat = 40.0;
    }

    // settle: entries push each other apart, connections pull together
    if g.heat > 0.3 {
        for _ in 0..4 {
            let k = 120.0_f32;
            let mut push: std::collections::HashMap<&str, egui::Vec2> = ids.iter().map(|id| (id.as_str(), egui::Vec2::ZERO)).collect();
            for (a, ia) in ids.iter().enumerate() {
                for ib in &ids[a + 1..] {
                    let d = g.pos[ia] - g.pos[ib];
                    let len = d.length().max(1.0);
                    let f = d / len * (k * k / len);
                    *push.get_mut(ia.as_str()).unwrap() += f;
                    *push.get_mut(ib.as_str()).unwrap() -= f;
                }
            }
            for (a, b, _, from_event) in &edges {
                let d = g.pos[a] - g.pos[b];
                let len = d.length().max(1.0);
                let f = d / len * (len * len / k) * if *from_event { 0.5 } else { 1.0 };
                *push.get_mut(a.as_str()).unwrap() -= f;
                *push.get_mut(b.as_str()).unwrap() += f;
            }
            for id in &ids {
                if g.dragging.as_deref() == Some(id.as_str()) {
                    continue;
                }
                let p = g.pos[id];
                let f = push[id.as_str()] - p * 0.05;
                let step = f.length().min(g.heat);
                if step > 0.0 {
                    *g.pos.get_mut(id).unwrap() += f.normalized() * step;
                }
            }
            g.heat *= 0.96;
        }
        ui.ctx().request_repaint();
    }

    // fit the graph to the canvas
    let height = (ui.available_height() - 8.0).max(420.0);
    let (resp, painter) = ui.allocate_painter(egui::vec2(ui.available_width(), height), egui::Sense::click_and_drag());
    let rect = resp.rect;
    painter.rect_filled(rect, theme::R_CARD, theme::CARD);
    let (mut lo, mut hi) = (egui::vec2(f32::MAX, f32::MAX), egui::vec2(f32::MIN, f32::MIN));
    for id in &ids {
        lo = lo.min(g.pos[id]);
        hi = hi.max(g.pos[id]);
    }
    let span = (hi - lo).max(egui::vec2(1.0, 1.0));
    let room = rect.size() - egui::vec2(160.0, 90.0);
    let scale = (room.x / span.x).min(room.y / span.y).clamp(0.2, 1.6);
    let mid = (lo + hi) / 2.0;
    let to_screen = |p: egui::Vec2| rect.center() + (p - mid) * scale;
    let to_graph = |p: egui::Pos2| (p - rect.center()) / scale + mid;
    const R: f32 = 13.0;

    // the entry under the pointer
    let pointer = resp.hover_pos();
    let hovered: Option<String> = pointer.and_then(|p| ids.iter().find(|id| to_screen(g.pos[*id]).distance(p) <= R + 4.0).cloned());
    if resp.drag_started() {
        g.dragging = hovered.clone();
    }
    if let (Some(id), Some(p)) = (g.dragging.clone(), resp.interact_pointer_pos()) {
        if resp.dragged() {
            g.pos.insert(id, to_graph(p));
            g.heat = g.heat.max(6.0);
        }
    }
    if resp.drag_stopped() {
        g.dragging = None;
    }
    let focus = g.dragging.clone().or(hovered.clone());

    // the connections, then the entries over them
    let font = egui::FontId::proportional(12.0);
    for (a, b, label, from_event) in &edges {
        let (pa, pb) = (to_screen(g.pos[a]), to_screen(g.pos[b]));
        let lit = focus.as_deref().map(|f| f == a || f == b).unwrap_or(false);
        let color = if lit { theme::TEXT } else if *from_event { theme::LINE } else { theme::EDGE };
        if *from_event {
            painter.extend(egui::Shape::dashed_line(&[pa, pb], egui::Stroke::new(1.0_f32, color), 6.0, 4.0));
        } else {
            painter.line_segment([pa, pb], egui::Stroke::new(if lit { 2.0_f32 } else { 1.5 }, color));
            // an arrowhead where it arrives
            let dir = (pb - pa).normalized();
            let tip = pb - dir * (R + 2.0);
            let side = egui::vec2(-dir.y, dir.x) * 4.5;
            painter.add(egui::Shape::convex_polygon(vec![tip, tip - dir * 9.0 + side, tip - dir * 9.0 - side], color, egui::Stroke::NONE));
        }
        if !label.is_empty() && (lit || !*from_event) {
            painter.text(pa + (pb - pa) / 2.0, egui::Align2::CENTER_CENTER, label, font.clone(), if lit { theme::TEXT } else { theme::MUTED });
        }
    }
    for n in &shown {
        let p = to_screen(g.pos[&n.0]);
        let lit = focus.as_deref() == Some(n.0.as_str());
        painter.circle(p, if lit { R + 3.0 } else { R }, type_color(&n.2), egui::Stroke::new(if lit { 2.5_f32 } else { 1.0 }, theme::BG));
        let name = if n.3 == Visibility::Dm { format!("{} 🔒", n.1) } else { n.1.clone() };
        painter.text(p + egui::vec2(0.0, R + 4.0), egui::Align2::CENTER_TOP, name, egui::FontId::proportional(13.0), theme::TEXT);
    }
    if let Some(id) = &hovered {
        if g.dragging.is_none() {
            if let Some(n) = shown.iter().find(|n| n.0 == *id) {
                let about: String = n.4.chars().take(160).collect();
                let text = if about.is_empty() { format!("{} · {}\nClick to open", n.1, type_label(&n.2)) } else { format!("{} · {}\n{about}\nClick to open", n.1, type_label(&n.2)) };
                resp.clone().on_hover_text(text);
            }
        }
    }
    if resp.clicked() {
        if let Some(id) = hovered {
            app.campaign.setting.files_selected = Some(id);
            app.campaign.setting.tab = Tab::Files;
        }
    }
}

/// The setting's homebrew: a book named after it in `homebrew/Optional/`,
/// whose `pack.toml` says it belongs to this world. New entries go in it and
/// open on the Content screen.
fn content_tab(app: &mut DmApp, ui: &mut egui::Ui) {
    use crate::ui::content;
    use dnd_core::Kind;
    let Some((id, name)) = app.world.read().unwrap().setting.as_ref().map(|s| (s.id.clone(), s.name.clone())) else { return };
    let optional = content::optional_dir(&content::homebrew_dir(app));
    let dir = optional.join(&id);
    if !dir.join("pack.toml").is_file() {
        ui.label(format!("Homebrew made for {name} (races, classes, spells, items, creatures…) goes in its own book, \"{name}\"."));
        ui.label(theme::muted("Players see the book in their app under Homebrew → Optional books and turn it on themselves; their options list it under the setting's name."));
        ui.add_space(6.0);
        if ui.add(theme::primary(&format!("📖 Make the {name} book"))).clicked() {
            match content::create_book_in(&optional, &id, &name, Some(&name)) {
                Ok(()) => {
                    app.world.write().unwrap().reload_content();
                    app.set_status(format!("Made the book {name} in {}", dir.display()), false);
                }
                Err(e) => app.set_status(format!("Couldn't make the book: {e:#}"), true),
            }
        }
        return;
    }

    // a new entry of the book, opened on the Content screen to fill in
    let form = &mut app.campaign.setting;
    let kind = form.content_kind.unwrap_or(Kind::Spell);
    heading(ui, &format!("Add to {name}"));
    let mut go = false;
    ui.horizontal_wrapped(|ui| {
        egui::ComboBox::from_id_salt("setting_content_kind").selected_text(content::one_name(kind)).show_ui(ui, |ui| {
            for k in Kind::ALL {
                if ui.selectable_label(k == kind, content::one_name(k)).clicked() {
                    form.content_kind = Some(k);
                }
            }
        });
        let typed = ui.add(theme::line_edit(&mut form.content_name).hint_text(format!("the {}'s name", content::one_name(kind))).desired_width(260.0));
        go = ui.add_enabled(!form.content_name.trim().is_empty(), theme::primary("➕ Create")).clicked() || typed.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !form.content_name.trim().is_empty();
    });
    ui.label(theme::muted("It opens on the Content screen, where you fill in the rest."));
    if go {
        let entry_name = app.campaign.setting.content_name.clone();
        match content::create_in_book(app, &id, kind, &entry_name, "") {
            Ok(path) => {
                app.campaign.setting.content_name.clear();
                app.set_status(format!("Created {}", path.display()), false);
            }
            Err(e) => app.set_status(e, true),
        }
        return;
    }

    // what is in the book now, by kind
    heading(ui, "In the book");
    let entries: Vec<(Kind, String, String)> = {
        let w = app.world.read().unwrap();
        let mut v: Vec<(Kind, String, String)> = w
            .library
            .sources
            .iter()
            .filter(|(_, p)| p.starts_with(&dir))
            .filter_map(|((k, eid), _)| w.library.get(*k, eid).map(|e| (*k, eid.clone(), e.name().to_string())))
            .collect();
        v.sort_by_key(|(k, _, n)| (Kind::ALL.iter().position(|x| x == k), n.to_lowercase()));
        v
    };
    if entries.is_empty() {
        ui.label(theme::muted("Nothing yet. Add a race, class, spell or anything else above."));
    }
    let mut open = None;
    let mut last: Option<Kind> = None;
    for (k, eid, ename) in &entries {
        if last != Some(*k) {
            ui.add_space(4.0);
            ui.label(egui::RichText::new(k.label()).strong());
            last = Some(*k);
        }
        if ui.button(ename).on_hover_text("Open on the Content screen").clicked() {
            open = Some((*k, eid.clone()));
        }
    }
    if let Some((k, eid)) = open {
        content::open_entry(app, k, &eid);
    }
    ui.add_space(8.0);
    if ui.button("Open the book's folder").clicked() {
        let _ = open::that(&dir);
    }
}

/// A line for the Campaign screen: the setting it is played in, and the way
/// to the Settings screen.
pub fn summary(app: &mut DmApp, ui: &mut egui::Ui) {
    heading(ui, "Setting");
    let name = app.world.read().unwrap().setting.as_ref().map(|s| s.name.clone());
    ui.horizontal(|ui| {
        ui.label("Played in");
        ui.label(egui::RichText::new(name.unwrap_or_else(|| "none".into())).strong());
        if ui.button("Settings screen").clicked() {
            app.view = crate::app::View::Setting;
        }
    });
}

fn dir_of(app: &DmApp, id: &str) -> PathBuf {
    app.paths.settings_dir.join(id)
}

/// The newest change time among a setting's files.
fn disk_stamp(dir: &Path) -> Option<SystemTime> {
    let mut files: Vec<PathBuf> = ["setting.toml", "entities.toml", "timeline.toml"].iter().map(|f| dir.join(f)).collect();
    if let Ok(rd) = std::fs::read_dir(dir.join("maps")) {
        files.extend(rd.flatten().map(|e| e.path()).filter(|p| p.extension().map(|x| x == "toml").unwrap_or(false)));
    }
    files.iter().filter_map(|f| std::fs::metadata(f).and_then(|m| m.modified()).ok()).max()
}

fn load(app: &mut DmApp, id: &str) {
    let dir = dir_of(app, id);
    match save::load_setting(&dir) {
        Ok(s) => {
            let mut w = app.world.write().unwrap();
            if w.campaign.date.is_none() {
                w.campaign.date = Some(s.calendar.first_day(1));
                w.touch();
            }
            w.setting = Some(s.clone());
            drop(w);
            app.campaign.setting.saved = Some(s);
            app.campaign.setting.stamp = disk_stamp(&dir);
            app.campaign.setting.failed.clear();
        }
        Err(e) => {
            app.world.write().unwrap().setting = None;
            app.campaign.setting.saved = None;
            app.campaign.setting.failed = id.to_string();
            app.set_status(format!("Couldn't load setting '{id}': {e:#}"), true);
        }
    }
}

/// Keep the loaded setting in step with the campaign (called every frame):
/// load it when the campaign names another one, and read it again when its
/// files were edited by hand and the app has no changes of its own to save.
pub fn sync(app: &mut DmApp) {
    let (want, have, dirty) = {
        let w = app.world.read().unwrap();
        let have = w.setting.as_ref().map(|s| s.id.clone()).unwrap_or_default();
        (w.campaign.setting.clone(), have, w.setting != app.campaign.setting.saved)
    };
    if want != have {
        if want.is_empty() {
            app.world.write().unwrap().setting = None;
            app.campaign.setting.saved = None;
        } else if want != app.campaign.setting.failed {
            load(app, &want);
        }
        return;
    }
    if want.is_empty() || dirty {
        return;
    }
    let ui = &mut app.campaign.setting;
    if ui.last_check.map(|t| t.elapsed() < Duration::from_secs(2)).unwrap_or(false) {
        return;
    }
    ui.last_check = Some(Instant::now());
    if disk_stamp(&dir_of(app, &want)) != app.campaign.setting.stamp {
        load(app, &want);
        app.set_status("Setting files changed on disk: read them again", false);
    }
}

/// Save the setting if it was changed in the app. Part of saving the campaign.
pub fn save_if_changed(app: &mut DmApp) -> anyhow::Result<()> {
    let s = {
        let w = app.world.read().unwrap();
        match &w.setting {
            Some(s) if Some(s) != app.campaign.setting.saved.as_ref() => s.clone(),
            _ => return Ok(()),
        }
    };
    let dir = dir_of(app, &s.id);
    save::save_setting(&s, &dir)?;
    app.campaign.setting.stamp = disk_stamp(&dir);
    app.campaign.setting.saved = Some(s);
    Ok(())
}

/// Today in the campaign's setting, for the top bar.
pub fn today(app: &DmApp) -> Option<String> {
    let w = app.world.read().unwrap();
    let s = w.setting.as_ref()?;
    Some(s.calendar.format(w.campaign.date.as_ref()?))
}

fn picker(app: &mut DmApp, ui: &mut egui::Ui) {
    let settings = save::list_settings(&app.paths.settings_dir);
    let (current, current_name) = {
        let w = app.world.read().unwrap();
        (w.campaign.setting.clone(), w.setting.as_ref().map(|s| s.name.clone()))
    };
    let mut pick = current.clone();
    ui.horizontal(|ui| {
        ui.label(if app.no_campaign { "Open" } else { "Played in" }).on_hover_text(if app.no_campaign { "No campaign is running: pick any setting to work on it" } else { "The setting this campaign is played in" });
        let shown = current_name.clone().unwrap_or_else(|| if current.is_empty() { "(no setting)".into() } else { format!("{current} (missing)") });
        egui::ComboBox::from_id_salt("setting_pick").selected_text(shown).width(240.0).show_ui(ui, |ui| {
            ui.selectable_value(&mut pick, String::new(), "(no setting)");
            for (id, name) in &settings {
                ui.selectable_value(&mut pick, id.clone(), name);
            }
        });
        if ui.button("Open settings folder").clicked() {
            let _ = std::fs::create_dir_all(&app.paths.settings_dir);
            let dir = if current.is_empty() { app.paths.settings_dir.clone() } else { dir_of(app, &current) };
            let _ = open::that(dir);
        }
        if !current.is_empty() && ui.button("Reload from files").on_hover_text("Read the setting's files again, dropping changes made here since the last save").clicked() {
            app.campaign.setting.failed.clear();
            load(app, &current);
        }
    });
    if pick != current {
        switch_to(app, &pick);
    }
    if !current.is_empty() {
        ui.horizontal(|ui| {
            ui.add(theme::line_edit(&mut app.campaign.setting.copy_name).desired_width(200.0).hint_text("name for the copy"));
            if ui.button("Duplicate").on_hover_text("Copy this setting, timeline and maps included, for an alternate history. This campaign stays where it is.").clicked() {
                duplicate(app, &current);
            }
        });
    }
}

/// Play the campaign in another setting (or, with no campaign running, just
/// open it to work on), saving the old one's changes first.
pub fn switch_to(app: &mut DmApp, id: &str) {
    if let Err(e) = save_if_changed(app) {
        app.set_status(format!("Couldn't save the setting: {e:#}"), true);
    }
    let mut w = app.world.write().unwrap();
    w.campaign.setting = id.to_string();
    w.touch();
    drop(w);
    app.campaign.setting.failed.clear();
    sync(app);
}

fn duplicate(app: &mut DmApp, from: &str) {
    if let Err(e) = save_if_changed(app) {
        app.set_status(format!("Couldn't save the setting: {e:#}"), true);
        return;
    }
    let name = app.campaign.setting.copy_name.trim().to_string();
    let id = dnd_core::Character::slug(&name);
    if id.is_empty() {
        app.set_status("Give the copy a name first", true);
        return;
    }
    let to = dir_of(app, &id);
    let res = save::copy_setting(&dir_of(app, from), &to).and_then(|()| {
        let mut s = save::load_setting(&to)?;
        s.name = name.clone();
        save::save_setting(&s, &to)
    });
    match res {
        Ok(()) => {
            app.campaign.setting.copy_name.clear();
            app.set_status(format!("Copied to '{name}': pick it under Played in to use it"), false);
        }
        Err(e) => app.set_status(format!("Couldn't copy the setting: {e:#}"), true),
    }
}

fn date(app: &mut DmApp, ui: &mut egui::Ui) {
    let mut w = app.world.write().unwrap();
    let Some(cal) = w.setting.as_ref().map(|s| s.calendar.clone()) else { return };
    let terms = w.setting.as_ref().map(|s| s.terms.clone()).unwrap_or_default();
    let mut d = cal.normalize(&w.campaign.date.clone().unwrap_or_else(|| cal.first_day(1)));
    let before = d.clone();
    let mut stepped = false;
    ui.horizontal(|ui| {
        ui.label("Today");
        ui.label(egui::RichText::new(cal.format(&d)).color(theme::ORANGE).strong().size(16.0));
    });
    ui.horizontal(|ui| {
        ui.label("Year");
        ui.add(egui::DragValue::new(&mut d.year).speed(0.2));
        let (era, shown) = cal.era_year(d.year);
        if let Some(e) = era {
            ui.label(theme::muted(format!("= {shown} {}", if e.abbr.is_empty() { &e.name } else { &e.abbr })));
        }
        ui.label("Month");
        let month_name = cal.month(&d.month).map(|m| m.name.clone()).unwrap_or_default();
        egui::ComboBox::from_id_salt("date_month").selected_text(month_name).show_ui(ui, |ui| {
            for m in &cal.months {
                ui.selectable_value(&mut d.month, m.id.clone(), &m.name);
            }
        });
        let days = cal.month(&d.month).map(|m| m.days.max(1)).unwrap_or(1);
        ui.label("Day");
        ui.add(egui::DragValue::new(&mut d.day).range(1..=days));
    });
    ui.horizontal(|ui| {
        let week = cal.weekdays.len().max(1) as i64;
        for (label, step) in [("− 1 day", -1), ("+ 1 day", 1), ("+ 1 week", week)] {
            if ui.button(label).clicked() {
                d = cal.add_days(&d, step);
                stepped = true;
            }
        }
        if ui.button("+ 1 month").clicked() {
            d = cal.add_months(&d, 1);
            stepped = true;
        }
        ui.separator();
        let n = &mut app.campaign.setting.advance;
        if *n == 0 {
            *n = 10;
        }
        ui.add(egui::DragValue::new(n).range(1..=100_000).suffix(" days"));
        if ui.button("Pass").on_hover_text("Travel, downtime, a long wait").clicked() {
            d = cal.add_days(&d, *n);
            stepped = true;
        }
    });
    if d != before {
        if stepped {
            let line = format!("Date: {} → {}", cal.format(&before), cal.format(&d));
            w.campaign.log(line);
        }
        w.campaign.date = Some(d.clone());
        w.touch();
    }
    // what's coming on the timeline, and planned events this campaign has passed
    let today = cal.ordinal(&d);
    let Some(s) = w.setting.as_ref() else { return };
    let mut events: Vec<_> = s.timeline.iter().map(|e| (cal.ordinal(&e.date), e)).collect();
    events.sort_by_key(|(n, _)| *n);
    let overdue: Vec<_> = events.iter().filter(|(n, e)| *n <= today && e.kind == "planned").collect();
    let next: Vec<_> = events.iter().filter(|(n, _)| *n > today).take(3).collect();
    for (_, e) in overdue {
        ui.colored_label(theme::ORANGE, format!("⚠ Planned for {}: {}. Has it happened?", cal.format(&e.date), e.title));
    }
    for (n, e) in next {
        let secret = if e.visibility == Visibility::Dm { " (DM only)" } else { "" };
        ui.label(theme::muted(format!("In {} day{}: {}{secret}", n - today, if n - today == 1 { "" } else { "s" }, e.title)));
    }
    let campaign_id = dnd_core::Character::slug(&w.campaign.name);
    let sessions = s.timeline.iter().filter(|e| e.campaign == campaign_id && e.kind == "session").count();
    if sessions > 0 {
        ui.label(theme::muted(format!("{sessions} {} of this campaign on the timeline", plural(&terms.session, sessions))));
    }
}

fn plural(word: &str, n: usize) -> String {
    if n == 1 || word.is_empty() {
        word.to_lowercase()
    } else if word.ends_with('s') {
        format!("{}es", word.to_lowercase())
    } else {
        format!("{}s", word.to_lowercase())
    }
}

/// An id for a new month that no other month has.
fn month_id(cal: &Calendar, name: &str) -> String {
    let base = dnd_core::Character::slug(name);
    let base = if base.is_empty() { "month".to_string() } else { base };
    let mut id = base.clone();
    let mut n = 2;
    while cal.months.iter().any(|m| m.id == id) {
        id = format!("{base}_{n}");
        n += 1;
    }
    id
}

fn editor(app: &mut DmApp, ui: &mut egui::Ui, part: Tab) {
    let mut w = app.world.write().unwrap();
    let preview = w.campaign.date.clone();
    let Some(s) = w.setting.as_mut() else { return };
    let before = s.clone();
    let form = &mut app.campaign.setting;

    if part == Tab::Overview {
        egui::Grid::new("setting_about").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
            ui.label("Name");
            ui.add_sized([300.0, 22.0], theme::line_edit(&mut s.name));
            ui.end_row();
            ui.label("About");
            ui.add_sized([500.0, 44.0], egui::TextEdit::multiline(&mut s.description));
            ui.end_row();
        });

        ui.add_space(4.0);
        ui.label(egui::RichText::new("Words this world uses").strong());
        egui::Grid::new("setting_terms").num_columns(4).spacing([8.0, 4.0]).show(ui, |ui| {
            let t = &mut s.terms;
            for (i, (label, v)) in [("Session", &mut t.session), ("Story arc", &mut t.arc), ("Region", &mut t.region), ("Currency", &mut t.currency), ("Faction", &mut t.faction)].into_iter().enumerate() {
                ui.label(label);
                ui.add_sized([140.0, 22.0], theme::line_edit(v));
                if i % 2 == 1 {
                    ui.end_row();
                }
            }
        });
    }

    if part == Tab::Calendar {
        ui.add_space(4.0);
        let cal = &mut s.calendar;
        ui.label(egui::RichText::new("Calendar").strong());
        ui.label(theme::muted(format!("A year has {} days; a week has {}.", cal.year_length(), cal.weekdays.len())));

        // weekdays
        ui.horizontal_wrapped(|ui| {
            ui.label("Weekdays");
            let mut remove = None;
            for i in 0..cal.weekdays.len() {
                let was_epoch = cal.weekdays[i] == cal.epoch_weekday;
                if ui.add(theme::line_edit(&mut cal.weekdays[i]).desired_width(80.0)).changed() && was_epoch {
                    cal.epoch_weekday = cal.weekdays[i].clone();
                }
                if ui.small_button("✖").clicked() {
                    remove = Some(i);
                }
            }
            if let Some(i) = remove {
                cal.weekdays.remove(i);
            }
            ui.add(theme::line_edit(&mut form.new_weekday).desired_width(80.0).hint_text("add"));
            if ui.small_button("➕").clicked() && !form.new_weekday.trim().is_empty() {
                cal.weekdays.push(form.new_weekday.trim().to_string());
                form.new_weekday.clear();
            }
        });
        ui.horizontal(|ui| {
            ui.label("Year 1 starts on");
            let shown = if cal.epoch_weekday.is_empty() { cal.weekdays.first().cloned().unwrap_or_default() } else { cal.epoch_weekday.clone() };
            egui::ComboBox::from_id_salt("epoch_weekday").selected_text(shown).show_ui(ui, |ui| {
                for wd in cal.weekdays.clone() {
                    ui.selectable_value(&mut cal.epoch_weekday, wd.clone(), wd);
                }
            });
            ui.checkbox(&mut cal.festivals_in_week, "Festival days have a weekday");
        });

        // months
        let used: Vec<String> = s.timeline.iter().map(|e| e.date.month.clone()).collect();
        ui.label("Months");
        let mut action: Option<(usize, i32)> = None; // (index, -1 up / 1 down / 0 remove)
        egui::Grid::new("setting_months").striped(true).num_columns(5).spacing([8.0, 2.0]).show(ui, |ui| {
            ui.label(theme::muted("Name"));
            ui.label(theme::muted("Days"));
            ui.label(theme::muted("Festival"));
            ui.label("");
            ui.label("");
            ui.end_row();
            let count = cal.months.len();
            for (i, m) in cal.months.iter_mut().enumerate() {
                ui.add_sized([180.0, 22.0], theme::line_edit(&mut m.name)).on_hover_text(format!("Dates refer to it as '{}'", m.id));
                ui.add(egui::DragValue::new(&mut m.days).range(1..=400));
                ui.checkbox(&mut m.festival, "").on_hover_text("A festival day or days, usually outside the week");
                ui.horizontal(|ui| {
                    if ui.add_enabled(i > 0, egui::Button::new("⬆").small()).clicked() {
                        action = Some((i, -1));
                    }
                    if ui.add_enabled(i + 1 < count, egui::Button::new("⬇").small()).clicked() {
                        action = Some((i, 1));
                    }
                });
                let n = used.iter().filter(|u| **u == m.id).count();
                let r = ui.add_enabled(n == 0, egui::Button::new("✖").small());
                if n > 0 {
                    r.on_disabled_hover_text(format!("{n} timeline event{} dated in this month", if n == 1 { " is" } else { "s are" }));
                } else if r.clicked() {
                    action = Some((i, 0));
                }
                ui.end_row();
            }
        });
        match action {
            Some((i, 0)) => {
                cal.months.remove(i);
            }
            Some((i, -1)) => cal.months.swap(i, i - 1),
            Some((i, _)) => cal.months.swap(i, i + 1),
            None => {}
        }
        ui.horizontal(|ui| {
            ui.add(theme::line_edit(&mut form.new_month).desired_width(180.0).hint_text("new month"));
            if ui.button("Add month").clicked() && !form.new_month.trim().is_empty() {
                let name = form.new_month.trim().to_string();
                let id = month_id(cal, &name);
                cal.months.push(Month { id, name, days: 30, festival: false });
                form.new_month.clear();
            }
        });

        // eras
        ui.label("Eras").on_hover_text("How years are written. Years count from year 1; an era that counts backward (like BC) ends at its last year and numbers years down from it.");
        let mut remove_era = None;
        egui::Grid::new("setting_eras").striped(true).num_columns(6).spacing([8.0, 2.0]).show(ui, |ui| {
            for l in ["Name", "Short", "From year", "To year", "Counts backward", ""] {
                ui.label(theme::muted(l));
            }
            ui.end_row();
            for (i, e) in cal.eras.iter_mut().enumerate() {
                ui.add_sized([140.0, 22.0], theme::line_edit(&mut e.name));
                ui.add_sized([50.0, 22.0], theme::line_edit(&mut e.abbr));
                optional_year(ui, &mut e.starts_year);
                optional_year(ui, &mut e.ends_year);
                ui.checkbox(&mut e.counts_backward, "");
                if ui.small_button("✖").clicked() {
                    remove_era = Some(i);
                }
                ui.end_row();
            }
        });
        if let Some(i) = remove_era {
            cal.eras.remove(i);
        }
        if ui.button("Add era").clicked() {
            let n = cal.eras.len() + 1;
            let start = cal.eras.iter().filter_map(|e| e.ends_year.or(e.starts_year)).max().map(|y| y + 1).unwrap_or(1);
            cal.eras.push(Era { id: format!("era_{n}"), name: format!("Era {n}"), starts_year: Some(start), ..Default::default() });
        }

        ui.horizontal(|ui| {
            ui.label("Dates read");
            ui.add(theme::line_edit(&mut cal.date_format).desired_width(320.0));
            dnd_mapview::help::text(ui, "{weekday}, {day}, {month}, {year}, {era} (short name) and {era_name} are filled in.");
        });
        let sample = preview.unwrap_or_else(|| cal.first_day(1));
        ui.label(theme::muted(format!("e.g. {}", cal.format(&sample))));
        for p in cal.problems() {
            ui.colored_label(theme::BAD, p);
        }
    }

    if part == Tab::Overview {
        ui.add_space(4.0);
        let lore = s.entities.iter().filter(|e| e.visibility == Visibility::Lore).count();
        ui.label(theme::muted(format!(
            "Kept with this setting: {} entries on the Files tab ({lore} common knowledge), {} timeline events on the Timeline tab, {} map{} on the Maps tab. Its files are in the setting's folder (Open settings folder), which the app reads again when they change.",
            s.entities.len(),
            s.timeline.len(),
            s.maps.len(),
            if s.maps.len() == 1 { "" } else { "s" }
        )));
    }

    if *s != before {
        // dates that pointed at a removed or shortened month move onto a real day
        if let Some(d) = w.campaign.date.clone() {
            let cal = w.setting.as_ref().map(|s| s.calendar.clone()).unwrap_or_default();
            w.campaign.date = Some(cal.normalize(&d));
        }
        w.touch();
    }
}

fn optional_year(ui: &mut egui::Ui, year: &mut Option<i64>) {
    ui.horizontal(|ui| {
        let mut on = year.is_some();
        if ui.checkbox(&mut on, "").changed() {
            *year = if on { Some(1) } else { None };
        }
        if let Some(y) = year {
            ui.add(egui::DragValue::new(y).speed(0.2));
        }
    });
}

