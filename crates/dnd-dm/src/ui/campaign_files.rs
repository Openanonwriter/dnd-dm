//! The Campaign screen's Files tab: what this campaign found out about the
//! setting's entries, and entries only it has. Also the alias rows, which
//! the setting's entries use too.

use crate::app::DmApp;
use crate::ui::campaign::Tab;
use crate::ui::sessions::{read_text, text_box, Links, Text};
use crate::ui::setting::{type_label, Complete, LinkClick, FILE_TYPES};
use crate::ui::theme;
use dnd_core::campaign_files::{new_alias_id, Knows, Sent};
use dnd_core::journal::{for_reader, Shared};
use dnd_core::setting::{Alias, Calendar, Visibility};
use dnd_core::wikilinks::plain;
use eframe::egui;

#[derive(Default)]
pub struct FilesUi {
    pub selected: Option<String>,
    search: String,
    /// The type shown (empty = every type).
    kind: String,
    new_type: String,
    new_name: String,
    /// Searching the setting's entries for one to add.
    add_search: String,
    desc_editing: bool,
    findings_editing: bool,
    complete: Option<Complete>,
    rename_from: Option<String>,
    deleting: bool,
    share: Option<ShareForm>,
}

/// Choosing who gets an entry, and what of it.
struct ShareForm {
    everyone: bool,
    who: Vec<String>,
    picture: bool,
}

impl FilesUi {
    /// Open a file; `write` starts with its texts being written.
    pub fn open(&mut self, id: String, write: bool) {
        self.selected = Some(id);
        (self.desc_editing, self.findings_editing) = (write, write);
        self.complete = None;
        self.rename_from = None;
        self.deleting = false;
        self.share = None;
    }
}

/// Open a file on the Campaign screen.
pub fn open(app: &mut DmApp, id: String, write: bool) {
    app.campaign.files.open(id, write);
    app.campaign.tab = Tab::Files;
    app.view = crate::app::View::Campaign;
}

/// Go where a link in the campaign's own text leads. An entry the campaign
/// has a file on opens there; a name nobody has starts a file of the campaign.
pub fn follow(app: &mut DmApp, click: LinkClick) {
    let has_setting = app.world.read().unwrap().setting.is_some();
    match click {
        LinkClick::File(id) => open(app, id, false),
        LinkClick::Entry(id) => {
            let file = app.world.read().unwrap().campaign.file_on(&id).map(|f| f.id.clone());
            match file {
                Some(f) => open(app, f, false),
                None => {
                    app.campaign.setting.open_entry(id);
                    app.view = crate::app::View::Setting;
                }
            }
        }
        LinkClick::Make(name) => {
            let id = {
                let mut w = app.world.write().unwrap();
                let id = w.campaign.new_file("note", &name);
                w.touch();
                id
            };
            open(app, id, true);
        }
        LinkClick::Date(d) => {
            let form = &mut app.campaign.setting;
            form.timeline_drawn = false;
            form.timeline_scroll_to = Some(d);
            if has_setting {
                form.tab = crate::ui::setting::Tab::Timeline;
                app.view = crate::app::View::Setting;
            } else {
                app.campaign.tab = Tab::Timeline;
            }
        }
        LinkClick::Audio(name) => app.audio.pending = Some(name),
        LinkClick::Creature(ids) => app.jumps.go_to(ids),
        LinkClick::Page(id) => match id.split_once('/') {
            Some((module, page)) => {
                app.tools.modules.go(module, Some(page.to_string()).filter(|p| !p.is_empty()));
                app.tools.section = crate::ui::dm_tools::Section::Modules;
                app.view = crate::app::View::Tools;
            }
            None => {
                app.guide.open(None, Some(id));
                app.view = crate::app::View::Guide;
            }
        },
    }
}

/// An entry's aliases, to change, with a button for another. Returns the old
/// and new name of one that was renamed, for the links to it.
pub fn alias_rows(ui: &mut egui::Ui, owner: &str, aliases: &mut Vec<Alias>, rename_from: &mut Option<String>) -> Option<(String, String)> {
    let mut renamed = None;
    let mut gone = None;
    for (n, a) in aliases.iter_mut().enumerate() {
        let salt = format!("alias_{owner}_{}", a.id);
        let title = if a.name.trim().is_empty() { "(no name yet)".to_string() } else { a.name.clone() };
        egui::CollapsingHeader::new(theme::accent(title)).id_salt(&salt).default_open(a.name.trim().is_empty()).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                let r = ui.add(theme::line_edit(&mut a.name).hint_text("the other name").desired_width(220.0));
                // as with an entry's name, links follow when the box is left
                if r.gained_focus() {
                    *rename_from = Some(format!("{salt}\n{}", a.name));
                }
                if r.lost_focus() {
                    if let Some((id, old)) = rename_from.take().as_deref().and_then(|t| t.split_once('\n')) {
                        if id == salt && old != a.name && !old.trim().is_empty() {
                            renamed = Some((old.to_string(), a.name.clone()));
                        }
                    }
                }
                if ui.small_button("✖ Remove").on_hover_text("Takes this name off the entry. The entry and its connections stay").clicked() {
                    gone = Some(n);
                }
            });
            ui.label(theme::muted("Under this name").small());
            ui.add(egui::TextEdit::multiline(&mut a.description).hint_text("Who they seem to be, how they look and act").desired_rows(2).desired_width(f32::INFINITY));
            ui.label(theme::muted("What players are told").small());
            ui.add(egui::TextEdit::multiline(&mut a.told).hint_text("For players who only know this name").desired_rows(2).desired_width(f32::INFINITY));
        });
    }
    if let Some(n) = gone {
        aliases.remove(n);
    }
    if ui.small_button("➕ Alias").on_hover_text("Another name for the same entry: a disguise, a title, a false history. Its connections stay as they are").clicked() {
        let id = new_alias_id(aliases);
        aliases.push(Alias { id, ..Default::default() });
    }
    renamed
}

/// What to do once the page is drawn.
enum Do {
    Send,
    /// With these characters (`None`: everyone), with its picture or not.
    Share(Option<Vec<String>>, bool),
    StopSharing,
    Delete,
    /// Open the setting's own entry.
    Setting(String),
    Rename(String, String),
}

/// Whether players have this, what they would get, and the buttons for it.
fn share_row(ui: &mut egui::Ui, form: &mut Option<ShareForm>, shared: Option<&Shared>, offer: &Result<Shared, &'static str>, party: &[(String, String)], cal: &Calendar) -> Option<Do> {
    let mut out = None;
    let now = shared.filter(|s| !s.stopped);
    let who = |to: &Option<Vec<String>>| match to {
        None => "everyone".to_string(),
        Some(t) => {
            let names: Vec<&str> = party.iter().filter(|(id, _)| t.contains(id)).map(|(_, n)| n.as_str()).collect();
            if names.is_empty() { "nobody".into() } else { names.join(", ") }
        }
    };
    ui.horizontal_wrapped(|ui| {
        let changed = match (now, offer) {
            (Some(s), Ok(o)) => s.name != o.name || s.text != o.text || s.kind != o.kind || (!s.picture.is_empty() && s.picture != o.picture),
            _ => false,
        };
        if form.is_none() {
            let text = match now {
                None => "📤 Share with players",
                Some(_) if changed => "📤 Update for players",
                Some(_) => "📤 Change who has it",
            };
            let b = if changed { theme::primary(text) } else { egui::Button::new(text) };
            let r = ui.add_enabled(offer.is_ok(), b).on_hover_text("You see what is sent first");
            if r.on_disabled_hover_text(*offer.as_ref().err().unwrap_or(&"")).clicked() {
                let last = shared.map(|s| ShareForm { everyone: s.to.is_none(), who: s.to.clone().unwrap_or_default(), picture: !s.picture.is_empty() });
                *form = Some(last.unwrap_or(ShareForm { everyone: true, who: Vec::new(), picture: false }));
            }
        }
        if let Some(s) = now {
            if ui.button("Stop sharing").on_hover_text("It leaves the players' notes. What they wrote about it stays with them").clicked() {
                out = Some(Do::StopSharing);
            }
            ui.colored_label(theme::GOOD, format!("✔ Shared with {} as \"{}\"", who(&s.to), s.name));
            if changed {
                ui.label(theme::accent("Changed since: players still have the old one"));
            }
        } else if let Err(why) = offer {
            ui.label(theme::muted(*why));
        }
    });
    let (Some(f), Ok(o)) = (form.as_mut(), offer) else {
        *form = None;
        return out;
    };
    let mut close = false;
    theme::card_hi().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new("Share with").strong());
            theme::choice(ui, &mut f.everyone, true, "Everyone");
            theme::choice(ui, &mut f.everyone, false, "Only some");
        });
        if !f.everyone {
            ui.horizontal_wrapped(|ui| {
                for (id, name) in party {
                    let mut on = f.who.contains(id);
                    if ui.checkbox(&mut on, name).changed() {
                        f.who.retain(|w| w != id);
                        if on {
                            f.who.push(id.clone());
                        }
                    }
                }
                if party.is_empty() {
                    ui.label(theme::muted("No characters in this campaign yet."));
                }
            });
        }
        if !o.picture.is_empty() {
            ui.checkbox(&mut f.picture, "Send its picture too").on_hover_text("It is the same picture under any alias, and could give the secret away");
        }
        ui.label(theme::muted("What they get").small());
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(egui::RichText::new(&o.name).strong());
            ui.label(theme::muted(type_label(&o.kind)).small());
            let text = plain(&for_reader(&o.text, cal, &[]));
            if text.is_empty() {
                ui.label(theme::accent("Only the name: nothing is written for players."));
            } else {
                ui.add(egui::Label::new(text).wrap());
            }
        });
        if let Some(s) = shared.filter(|s| s.name != o.name) {
            ui.label(theme::muted(format!("Players who had \"{}\" find it, and what they wrote on it, under the new name.", s.name)).small());
        }
        ui.horizontal(|ui| {
            let to = (!f.everyone).then(|| f.who.clone());
            if ui.add_enabled(f.everyone || !f.who.is_empty(), theme::primary("📤 Share")).clicked() {
                out = Some(Do::Share(to, f.picture && !o.picture.is_empty()));
            }
            close = ui.button("Cancel").clicked();
        });
    });
    if close {
        *form = None;
    }
    out
}

pub fn tab(app: &mut DmApp, ui: &mut egui::Ui) {
    let mut clicked: Option<LinkClick> = None;
    let mut then: Option<Do> = None;
    {
        let mut guard = app.world.write().unwrap();
        let w = &mut *guard;
        let st = &mut app.campaign.files;
        let before = w.campaign.files.clone();
        if st.new_type.is_empty() {
            st.new_type = "npc".into();
        }
        if st.selected.as_ref().is_some_and(|id| w.campaign.file(id).is_none()) {
            st.selected = None;
        }

        egui::SidePanel::left("campaign_files").resizable(true).default_width(250.0).show_inside(ui, |ui| {
            ui.label(egui::RichText::new("New entry").strong()).on_hover_text("One only this campaign has. You can send it to the setting later");
            ui.horizontal_wrapped(|ui| {
                theme::short_combo(ui, "campaign_new_type", type_label(&st.new_type), 110.0, |ui| {
                    for (t, l) in FILE_TYPES {
                        ui.selectable_value(&mut st.new_type, t.to_string(), l);
                    }
                });
                let typed = ui.add(theme::line_edit(&mut st.new_name).hint_text("its name").desired_width(150.0));
                let ready = !st.new_name.trim().is_empty();
                let add = ui.add_enabled(ready, theme::primary("➕ Add")).clicked() || (typed.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
                if ready && add {
                    let id = w.campaign.new_file(&st.new_type, &std::mem::take(&mut st.new_name));
                    st.open(id, true);
                }
            });
            if let Some(s) = &w.setting {
                ui.add_space(4.0);
                ui.label(egui::RichText::new(format!("Add from {}", s.name)).strong()).on_hover_text("Write what this campaign found out about an entry of the setting. The setting's own text stays as it is");
                ui.add(theme::line_edit(&mut st.add_search).hint_text("search its entries").desired_width(f32::INFINITY));
                let q = st.add_search.trim().to_lowercase();
                if !q.is_empty() {
                    let found: Vec<_> = s.entities.iter().filter(|e| e.name.to_lowercase().contains(&q) || e.aliases.iter().any(|a| a.name.to_lowercase().contains(&q))).collect();
                    let mut pick = None;
                    for e in found.iter().take(8) {
                        let there = w.campaign.file_on(&e.id).is_some();
                        if theme::short_chip(ui, false, &format!("{} {}", if there { "→" } else { "➕" }, e.name), 0.0).on_hover_text(if there { "Already in the campaign: open it" } else { "Add it to the campaign" }).clicked() {
                            pick = Some(*e);
                        }
                    }
                    if found.len() > 8 {
                        ui.label(theme::muted(format!("{} more: type more of the name", found.len() - 8)).small());
                    } else if found.is_empty() {
                        ui.label(theme::muted("No entry by that name.").small());
                    }
                    if let Some(e) = pick {
                        let id = w.campaign.add_entry(e);
                        st.add_search.clear();
                        st.open(id, false);
                        st.findings_editing = w.campaign.files.last().is_some_and(|f| f.entry == e.id && f.findings.is_empty());
                    }
                }
            }
            ui.separator();
            let mut types: Vec<String> = FILE_TYPES.iter().map(|(t, _)| t.to_string()).filter(|t| w.campaign.files.iter().any(|f| f.kind == *t)).collect();
            for f in &w.campaign.files {
                if !f.kind.is_empty() && !types.contains(&f.kind) {
                    types.push(f.kind.clone());
                }
            }
            ui.horizontal_wrapped(|ui| {
                theme::short_combo(ui, "campaign_files_type", if st.kind.is_empty() { "Every type".into() } else { type_label(&st.kind) }, 130.0, |ui| {
                    ui.selectable_value(&mut st.kind, String::new(), "Every type");
                    for t in &types {
                        ui.selectable_value(&mut st.kind, t.clone(), type_label(t));
                    }
                });
                ui.add(theme::line_edit(&mut st.search).hint_text("search").desired_width(110.0));
            });
            let q = st.search.trim().to_lowercase();
            let mut list: Vec<(String, String, String)> = Vec::new();
            for f in &w.campaign.files {
                let aliases = w.setting.as_ref().and_then(|s| s.entity(&f.entry)).map(|e| &e.aliases).unwrap_or(&f.aliases);
                let named = f.name.to_lowercase().contains(&q) || aliases.iter().any(|a| a.name.to_lowercase().contains(&q));
                if named && (st.kind.is_empty() || st.kind == f.kind) {
                    let own = w.setting.is_some() && f.entry.is_empty();
                    list.push((f.id.clone(), f.name.clone(), format!("{}{}", type_label(&f.kind), if own { " · only this campaign" } else { "" })));
                }
            }
            list.sort_by_key(|(_, n, _)| n.to_lowercase());
            theme::edge_scroll(ui, egui::ScrollArea::vertical(), |ui| {
                if list.is_empty() {
                    ui.label(theme::muted(if w.campaign.files.is_empty() { "Nothing here yet." } else { "Nothing matches." }));
                }
                for (id, name, about) in list {
                    let on = st.selected.as_ref() == Some(&id);
                    if theme::short_chip(ui, on, if name.trim().is_empty() { "(no name)" } else { &name }, 0.0).clicked() && !on {
                        st.open(id, false);
                    }
                    ui.label(theme::muted(about).small());
                }
            });
        });

        egui::CentralPanel::default().show_inside(ui, |ui| {
            theme::edge_scroll(ui, egui::ScrollArea::vertical().id_salt(("campaign_file", &st.selected)), |ui| {
                let Some(i) = st.selected.as_ref().and_then(|id| w.campaign.files.iter().position(|f| f.id == *id)) else {
                    ui.add_space(10.0);
                    ui.label(theme::muted("People, places and things as this campaign knows them. Add an entry of the setting to write what the party found out about it, or make one only this campaign has."));
                    return;
                };
                let sent = w.file_sent(&w.campaign.files[i].id);
                let offer = w.share_text(&w.campaign.files[i]);
                let party: Vec<(String, String)> = w.campaign.characters.iter().map(|c| (c.id.clone(), c.name.clone())).collect();
                let pages = w.book_pages();
                let links = Links::new(w.setting.as_ref(), &w.campaign.files, &w.library).with_pages(pages);
                let setting = w.setting.as_ref();
                let entry = setting.and_then(|s| s.entity(&w.campaign.files[i].entry));
                // one of this name is there: sending adds to it instead of making another
                let twin = setting.filter(|_| entry.is_none()).and_then(|s| s.entity_named(&w.campaign.files[i].name));
                let f = &mut w.campaign.files[i];

                ui.horizontal_wrapped(|ui| {
                    if entry.is_some() {
                        ui.label(theme::accent(&f.name).strong().size(20.0));
                        ui.label(theme::muted(type_label(&f.kind)));
                    } else {
                        let salt = format!("file_{}", f.id);
                        let r = ui.add(theme::line_edit(&mut f.name).hint_text("name").desired_width(260.0));
                        if r.gained_focus() {
                            st.rename_from = Some(format!("{salt}\n{}", f.name));
                        }
                        if r.lost_focus() {
                            if let Some((id, old)) = st.rename_from.take().as_deref().and_then(|t| t.split_once('\n')) {
                                if id == salt && old != f.name {
                                    then = Some(Do::Rename(old.to_string(), f.name.clone()));
                                }
                            }
                        }
                        theme::short_combo(ui, "campaign_file_type", type_label(&f.kind), 120.0, |ui| {
                            for (t, l) in FILE_TYPES {
                                ui.selectable_value(&mut f.kind, t.to_string(), l);
                            }
                        });
                    }
                    if st.deleting {
                        let tip = if entry.is_some() { "The findings here go. The setting's entry stays, with what you sent to it" } else { "It is only kept in this campaign" };
                        if ui.add(egui::Button::new("Delete for good").fill(theme::BAD)).on_hover_text(tip).clicked() {
                            then = Some(Do::Delete);
                        }
                        if ui.button("Cancel").clicked() {
                            st.deleting = false;
                        }
                    } else if ui.button(if entry.is_some() { "Take out of the campaign" } else { "🗑 Delete" }).clicked() {
                        st.deleting = true;
                    }
                });

                // ---- the creature an NPC uses, its own or the setting's entry's
                let mut block = None;
                match entry {
                    Some(e) => {
                        if let Some(c) = w.library.creatures.get(&e.statblock) {
                            ui.horizontal_wrapped(|ui| {
                                ui.label("Stat block");
                                if ui.button(&c.name).on_hover_text("Open it. It is chosen on the setting's entry").clicked() {
                                    block = Some(vec![c.id.clone()]);
                                }
                            });
                        }
                    }
                    None if f.kind == "npc" || !f.statblock.is_empty() => {
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Stat block").on_hover_text("The creature whose numbers it uses. Only you see it");
                            block = crate::ui::creature_jump::stat_block_row(ui, &f.id, &w.library, &mut f.statblock);
                        });
                    }
                    None => {}
                }

                // ---- the setting
                ui.horizontal_wrapped(|ui| {
                    let Some(s) = setting else { return };
                    if let Some(e) = entry {
                        if ui.button("🌍 Open in the setting").on_hover_text("The setting's own entry, which every campaign shares").clicked() {
                            then = Some(Do::Setting(e.id.clone()));
                        }
                    }
                    let (text, tip) = match (entry.is_some(), sent) {
                        (true, Sent::Older) => ("⬆ Update the setting", "Replaces what this campaign sent before, in its own box. Nothing else there changes"),
                        (true, _) => ("⬆ Send findings to the setting", "Adds a box for this campaign to the setting's entry. Nothing else there changes"),
                        (false, _) if twin.is_some() => ("⬆ Add to the setting's entry", "What you wrote goes in a box for this campaign. Nothing else there changes"),
                        _ => ("⬆ Send to the setting", "Makes it an entry of the setting, with the findings in a box for this campaign"),
                    };
                    let ready = !f.name.trim().is_empty() && matches!(sent, Sent::No | Sent::Older);
                    if ready && ui.add(theme::primary(text)).on_hover_text(tip).clicked() {
                        then = Some(Do::Send);
                    }
                    match (sent, twin) {
                        (Sent::Yes, _) => ui.colored_label(theme::GOOD, "✔ The setting has these findings"),
                        (Sent::Older, _) => ui.label(theme::accent("Changed since you sent it")),
                        (_, Some(t)) => ui.label(theme::muted(format!("{} already has {}.", s.name, t.name))),
                        _ => ui.label(""),
                    };
                });

                // ---- what the players know
                ui.add_space(4.0);
                let aliases: Vec<Alias> = entry.map(|e| &e.aliases).unwrap_or(&f.aliases).iter().filter(|a| !a.name.trim().is_empty()).cloned().collect();
                if matches!(&f.knows, Knows::Alias(id) if !aliases.iter().any(|a| a.id == *id)) && !aliases.is_empty() {
                    ui.label(theme::accent("The alias the players knew is gone: pick again.").small());
                }
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new("Players know").strong()).on_hover_text("For you to keep track of, in this campaign. Nothing is sent until you share it");
                    theme::choice(ui, &mut f.knows, Knows::Nothing, "Nothing");
                    for a in &aliases {
                        theme::choice(ui, &mut f.knows, Knows::Alias(a.id.clone()), format!("\"{}\"", a.name));
                    }
                    theme::choice(ui, &mut f.knows, Knows::Truth, if aliases.is_empty() { "About it" } else { "The truth" });
                });
                if let Some(a) = aliases.iter().find(|a| f.knows == Knows::Alias(a.id.clone())) {
                    let told = if a.told.trim().is_empty() { "Nothing written for players under this name.".to_string() } else { format!("They are told: {}", a.told.trim()) };
                    ui.add(egui::Label::new(theme::muted(told)).wrap());
                }

                // ---- sharing it
                let cal = setting.map(|s| s.calendar.clone()).unwrap_or_default();
                if let Some(d) = share_row(ui, &mut st.share, f.shared.as_ref(), &offer, &party, &cal) {
                    then = Some(d);
                }

                // ---- the entry itself
                ui.add_space(4.0);
                match entry {
                    Some(e) => {
                        let sure = Text { title: "Findings", about: "What this campaign found out, and your notes on it here. The setting's own text stays as it is", hint: "What the party found out, what they did about it…" };
                        clicked = text_box(ui, sure, &mut f.findings, &mut st.findings_editing, &mut st.complete, &links);
                        theme::section(ui, "In the setting");
                        theme::card().show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(theme::muted(if e.visibility == Visibility::Dm { "🔒 Only the DM" } else { "Common knowledge" }).small());
                            if e.description.trim().is_empty() {
                                ui.label(theme::muted("No description."));
                            }
                            clicked = clicked.take().or(read_text(ui, &e.description, &links));
                            if !e.dm_notes.trim().is_empty() {
                                ui.label(theme::accent("DM notes").small());
                                clicked = clicked.take().or(read_text(ui, &e.dm_notes, &links));
                            }
                        });
                        for a in &aliases {
                            theme::card().show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.label(theme::accent(format!("Alias: {}", a.name)));
                                clicked = clicked.take().or(read_text(ui, &a.description, &links));
                                if !a.told.trim().is_empty() {
                                    ui.label(theme::muted("What players are told").small());
                                    clicked = clicked.take().or(read_text(ui, &a.told, &links));
                                }
                            });
                        }
                    }
                    None => {
                        if !f.entry.is_empty() && setting.is_some() {
                            ui.label(theme::muted("This entry isn't in the setting any more, so it is only in this campaign."));
                        }
                        ui.label(egui::RichText::new("Aliases").strong());
                        if let Some((old, new)) = alias_rows(ui, &format!("file_{}", f.id), &mut f.aliases, &mut st.rename_from) {
                            then = Some(Do::Rename(old, new));
                        }
                        ui.add_space(4.0);
                        clicked = text_box(ui, Text { title: "Description", about: "Looks, history, what it's known for", hint: "Looks, history, what it's known for" }, &mut f.description, &mut st.desc_editing, &mut st.complete, &links);
                        ui.add_space(6.0);
                        let found = text_box(ui, Text { title: "Findings", about: "What this campaign found out, and your notes", hint: "What the party found out, secrets, plans…" }, &mut f.findings, &mut st.findings_editing, &mut st.complete, &links);
                        clicked = clicked.take().or(found);
                    }
                }
                app.jumps.stats |= block.is_some();
                clicked = block.map(LinkClick::Creature).or(clicked.take());
            });
        });

        match &then {
            Some(Do::Send) => {
                if let Some(id) = st.selected.clone() {
                    w.send_file(&id);
                    // what was typed is now read, as sent
                    st.open(id, false);
                }
            }
            Some(Do::Share(to, picture)) => {
                if let Some(id) = &st.selected {
                    let _ = w.share_file(id, to.clone(), *picture);
                    st.share = None;
                }
            }
            Some(Do::StopSharing) => {
                if let Some(id) = &st.selected {
                    w.stop_sharing(id);
                    st.share = None;
                }
            }
            Some(Do::Delete) => {
                if let Some(id) = st.selected.take() {
                    w.campaign.files.retain(|f| f.id != id);
                    st.deleting = false;
                }
            }
            Some(Do::Rename(old, new)) => w.campaign.rename_links(old, new),
            Some(Do::Setting(_)) | None => {}
        }
        if w.campaign.files != before {
            w.touch();
        }
    }
    if let Some(Do::Setting(id)) = then {
        app.campaign.setting.open_entry(id);
        app.view = crate::app::View::Setting;
    } else if let Some(c) = clicked {
        follow(app, c);
    }
}
