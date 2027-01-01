//! Text with `[[links]]`, to read and to write, for both apps.

use crate::look as theme;
use dnd_core::setting::{Calendar, GameDate};
use dnd_core::guide::Mark;
use dnd_core::wikilinks::{Piece, Target};

/// The types the Files tab offers; an entry may have any other type typed in.
pub const FILE_TYPES: [(&str, &str); 7] = [("npc", "NPC"), ("item", "Item"), ("location", "Location"), ("faction", "Faction"), ("organization", "Organization"), ("note", "Note"), ("handout", "Handout")];

/// How a type is shown: "npc" is "NPC", a type of the DM's own as typed.
pub fn type_label(t: &str) -> String {
    FILE_TYPES.iter().find(|(id, _)| *id == t).map(|(_, l)| l.to_string()).unwrap_or_else(|| {
        let mut c = t.chars();
        c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
    })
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
    link_edit_with(ui, text, names, complete, salt, hint, rows, None)
}

/// Finds more names to offer for what is typed.
pub type Offer<'a> = &'a dyn Fn(&str) -> Vec<String>;

/// The same, offering the creatures `creatures` finds for what is typed too.
#[allow(clippy::too_many_arguments)]
pub fn link_edit_with(ui: &mut egui::Ui, text: &mut String, names: &[(String, String)], complete: &mut Option<Complete>, salt: &str, hint: &str, rows: usize, creatures: Option<Offer>) -> bool {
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
        // an entry of the same name is the one a link leads to
        let mut beasts = creatures.map(|f| f(&typed)).unwrap_or_default();
        beasts.retain(|b| !names.iter().any(|(_, n)| n.trim().eq_ignore_ascii_case(b.trim())));
        beasts.dedup();
        let mut pick: Option<String> = None;
        theme::card().show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(theme::muted("Link to"));
                for (_, n) in found.iter().take(8) {
                    if ui.button(n).clicked() {
                        pick = Some(n.clone());
                    }
                }
                if found.is_empty() && beasts.is_empty() {
                    ui.label(theme::muted(if typed.is_empty() { "no entries yet" } else { "no entry by that name: close it with ]] to link it anyway, or write a date" }));
                }
            });
            if !beasts.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    ui.label(theme::muted("Creatures"));
                    for n in &beasts {
                        if ui.button(n).clicked() {
                            pick = Some(n.clone());
                        }
                    }
                });
            }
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
    /// One of the campaign's own files, by id.
    File(String),
    /// A page of the campaign's guide, by id.
    Page(String),
    /// A sound track to play or stop, by name.
    Audio(String),
    /// The creatures of a name, by id (only in the DM app's texts).
    Creature(Vec<String>),
}

/// Text drawn with its `[[links]]` as links: entries to open, dates to find
/// on the timeline, and names of entries not made yet.
pub fn linked_text(ui: &mut egui::Ui, pieces: &[Piece], cal: &Calendar, names: &[(String, String)]) -> Option<LinkClick> {
    draw(ui, pieces.iter().map(|p| (p, Mark::default())), cal, names)
}

/// The same with bold and italic words.
pub fn marked_text(ui: &mut egui::Ui, pieces: &[(Piece, Mark)], cal: &Calendar, names: &[(String, String)]) -> Option<LinkClick> {
    draw(ui, pieces.iter().map(|(p, m)| (p, *m)), cal, names)
}

fn draw<'a>(ui: &mut egui::Ui, pieces: impl Iterator<Item = (&'a Piece, Mark)>, cal: &Calendar, names: &[(String, String)]) -> Option<LinkClick> {
    enum Bit<'a> {
        Words(&'a str, Mark),
        Link(&'a Piece),
    }
    let mut paragraphs: Vec<Vec<Bit>> = vec![Vec::new()];
    for (p, mark) in pieces {
        match p {
            Piece::Text(t) => {
                for (n, line) in t.split('\n').enumerate() {
                    if n > 0 {
                        paragraphs.push(Vec::new());
                    }
                    if !line.is_empty() {
                        paragraphs.last_mut().unwrap().push(Bit::Words(line, mark));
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
                    Bit::Words(t, mark) => {
                        for w in t.split_inclusive(' ') {
                            let mut words = egui::RichText::new(w);
                            if mark.italic {
                                words = words.italics();
                            }
                            // the font has no bold letters: drawn twice, a hair apart
                            if mark.bold {
                                let (at, galley, _) = egui::Label::new(words).layout_in_ui(ui);
                                for x in [0.0, 0.7] {
                                    ui.painter().galley(at + egui::vec2(x, 0.0), galley.clone(), theme::TEXT);
                                }
                            } else {
                                ui.label(words);
                            }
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
                        Target::Creature { ids, about } => {
                            let r = ui.add(egui::Label::new(egui::RichText::new(shown).color(theme::ORANGE).underline()).sense(egui::Sense::click())).on_hover_cursor(egui::CursorIcon::PointingHand);
                            if r.on_hover_text(about).clicked() {
                                clicked = Some(LinkClick::Creature(ids.clone()));
                            }
                        }
                        Target::Audio(name) => {
                            let r = ui.add(egui::Button::new(egui::RichText::new(format!("▶ {name}")).color(theme::ORANGE)).small()).on_hover_text("Play or stop this sound (a track of the campaign, its map or the setting)");
                            if r.clicked() {
                                clicked = Some(LinkClick::Audio(name.clone()));
                            }
                        }
                        Target::File(id) => {
                            let name = names.iter().find(|(e, _)| e == id).map(|(_, n)| n.as_str()).unwrap_or(shown);
                            let r = ui.add(egui::Label::new(egui::RichText::new(shown).color(theme::PC_BLUE).underline()).sense(egui::Sense::click())).on_hover_cursor(egui::CursorIcon::PointingHand);
                            if r.on_hover_text(format!("Open {name}")).clicked() {
                                clicked = Some(LinkClick::File(id.clone()));
                            }
                        }
                        Target::Page(id) => {
                            let r = ui.add(egui::Label::new(egui::RichText::new(shown).color(theme::PC_BLUE).underline()).sense(egui::Sense::click())).on_hover_cursor(egui::CursorIcon::PointingHand);
                            if r.on_hover_text("Open this page of the Campaign Guide").clicked() {
                                clicked = Some(LinkClick::Page(id.clone()));
                            }
                        }
                        Target::Missing => {
                            let name = dnd_core::wikilinks::wikilinks(raw).first().map(|l| l.target.clone()).unwrap_or_else(|| shown.clone());
                            let r = ui.add(egui::Label::new(egui::RichText::new(shown).color(theme::MUTED).italics().underline()).sense(egui::Sense::click())).on_hover_cursor(egui::CursorIcon::PointingHand);
                            if r.on_hover_text(format!("No entry named \"{name}\" yet")).clicked() {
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

/// Year, month and day of the setting's calendar. True when changed.
pub fn date_edit(ui: &mut egui::Ui, cal: &Calendar, d: &mut GameDate, salt: &str) -> bool {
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
