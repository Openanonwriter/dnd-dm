//! "Apply a template" on a creature's page: pick a template of the homebrew
//! folder (`dnd_core::creature_templates`), see what changes, and keep the
//! result as a new creature. The creature itself stays as it was.

use crate::ui::theme;
use dnd_core::creature_templates::{self as templates, Picked, Template};
use dnd_core::{Creature, Library};
use eframe::egui;

#[derive(Default)]
pub struct TemplateState {
    pub open: bool,
    /// The creature it was opened for.
    creature: String,
    /// The template picked, by id.
    picked: String,
    with: Picked,
    /// The new creature's name, once the DM typed one.
    name: String,
    show_all: bool,
    find: String,
    /// The result, worked out again only when something changed.
    made: Option<(Creature, String, Picked, Creature, Vec<String>, String)>,
}

impl TemplateState {
    /// Open or close it for a creature.
    pub fn toggle(&mut self, id: &str) {
        *self = Self { open: !self.open, creature: id.to_string(), show_all: self.show_all, ..Default::default() };
    }

    pub fn open_for(&self, id: &str) -> bool {
        self.open && self.creature == id
    }

    fn pick(&mut self, id: &str) {
        self.picked = id.to_string();
        self.with = Picked::default();
        self.name.clear();
        self.find.clear();
    }

    fn make(&mut self, t: &Template, c: &Creature, lib: &Library) -> (Creature, Vec<String>, String) {
        match &self.made {
            Some((base, id, with, made, lines, cr)) if base == c && *id == t.id && *with == self.with => (made.clone(), lines.clone(), cr.clone()),
            _ => {
                let made = templates::apply(t, c, lib, &self.with);
                let lines = templates::changes(c, &made);
                let cr = match &lib.creature_table {
                    Some(b) => b.estimate(&made, lib).cr(),
                    None => dnd_core::creature_numbers::estimate(&made, lib).cr(),
                }
                .to_string();
                self.made = Some((c.clone(), t.id.clone(), self.with.clone(), made.clone(), lines.clone(), cr.clone()));
                (made, lines, cr)
            }
        }
    }
}

/// The spells it may have, to tick: up to `room` of level `most` or lower.
fn spells(ui: &mut egui::Ui, st: &mut TemplateState, lib: &Library, room: usize, most: u32) {
    ui.label(theme::accent(format!("Spells: {} of {room}, up to level {most}", st.with.spells.len())));
    ui.horizontal_wrapped(|ui| {
        let mut off = None;
        for (i, s) in st.with.spells.iter().enumerate() {
            let name = lib.spells.get(s).map(|s| s.name.as_str()).unwrap_or(s);
            if theme::chip(ui, true, format!("{name}  ✕")).on_hover_text("Take it off").clicked() {
                off = Some(i);
            }
        }
        if let Some(i) = off {
            st.with.spells.remove(i);
        }
    });
    if st.with.spells.len() >= room {
        return;
    }
    ui.add(theme::line_edit(&mut st.find).desired_width(240.0).hint_text("Find a spell"));
    let find = st.find.trim().to_lowercase();
    let mut fits: Vec<_> = lib.spells.values().filter(|s| (1..=most).contains(&s.level) && !st.with.spells.contains(&s.id) && s.name.to_lowercase().contains(&find)).collect();
    fits.sort_by(|a, b| (a.level, &a.name).cmp(&(b.level, &b.name)));
    egui::ScrollArea::vertical().id_salt("template_spells").max_height(180.0).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            for s in fits {
                if theme::chip(ui, false, format!("{} ({})", s.name, s.level)).clicked() {
                    st.with.spells.push(s.id.clone());
                }
            }
        });
    });
}

/// The whole panel. The new creature, when the DM keeps it.
pub fn show(ui: &mut egui::Ui, st: &mut TemplateState, c: &Creature, lib: &Library) -> Option<Creature> {
    theme::section(ui, "Apply a template");
    if lib.creature_templates.is_empty() {
        ui.add(egui::Label::new(theme::muted("There are no templates yet. They come from a creature_templates.toml file in your homebrew folder; docs/CONTENT_FORMAT.md shows how to write one.")).wrap());
        return None;
    }
    ui.add(egui::Label::new(theme::muted(format!("A template makes a new creature from {}, which stays as it is.", c.name))).wrap());
    ui.add_space(4.0);
    let all = lib.creature_templates.clone();
    let mut fitting = 0;
    ui.horizontal_wrapped(|ui| {
        for t in all.iter() {
            let why = templates::misfit(t, c);
            fitting += why.is_none() as usize;
            if why.is_some() && !st.show_all {
                continue;
            }
            let name = if why.is_some() { format!("{} (doesn't fit)", t.name) } else { t.name.clone() };
            let r = theme::chip(ui, st.picked == t.id, name);
            let r = if let Some(w) = &why { r.on_hover_text(w) } else { r };
            if r.clicked() {
                st.pick(&t.id);
            }
        }
    });
    if fitting == 0 && !st.show_all {
        ui.label(theme::muted("None of your templates fit this creature."));
    }
    ui.checkbox(&mut st.show_all, "Show all").on_hover_text("Also the templates whose rules say they can't go on this creature");
    let t = all.iter().find(|t| t.id == st.picked)?;

    ui.separator();
    for (i, p) in t.picks.iter().enumerate() {
        st.with.options.resize(t.picks.len().max(st.with.options.len()), 0);
        ui.horizontal_wrapped(|ui| {
            ui.label(&p.label);
            for (n, o) in p.options.iter().enumerate() {
                if theme::chip(ui, st.with.options[i] == n, &o.name).clicked() {
                    st.with.options[i] = n;
                }
            }
        });
    }
    if let Some((room, most)) = templates::spell_room(t, c) {
        spells(ui, st, lib, room, most);
    }
    let (made, lines, looks) = st.make(t, c, lib);
    ui.horizontal_wrapped(|ui| {
        ui.label("Challenge rating");
        let mut cr = made.cr.clone();
        if crate::ui::creature_builder::cr_combo(ui, "template_cr", &mut cr) {
            st.with.cr = if cr == c.cr { String::new() } else { cr };
        }
        ui.label(theme::muted(format!("{} has {}. The new one's numbers look like {looks}.", c.name, c.cr)));
    });
    if made.cr != c.cr && made.proficiency_bonus() != c.proficiency_bonus() {
        let mut raise = !st.with.keep_numbers;
        if ui.checkbox(&mut raise, "Match its attacks, saves and DCs to the new rating").on_hover_text("They follow the proficiency bonus of the rating. Untick it to keep the creature's own numbers").changed() {
            st.with.keep_numbers = !raise;
        }
    }
    if let Some(least) = templates::under_rating(t, c) {
        ui.add(egui::Label::new(egui::RichText::new(format!("The book keeps the rating only for a creature of challenge {least} or higher, so pick one yourself.")).color(theme::ORANGE)).wrap());
    }
    if !t.note.is_empty() {
        ui.add(egui::Label::new(theme::muted(&t.note)).wrap());
    }
    ui.add_space(6.0);
    let mut keep = None;
    ui.horizontal_wrapped(|ui| {
        ui.label("Name");
        let mut name = if st.name.is_empty() { made.name.clone() } else { st.name.clone() };
        if ui.add(theme::line_edit(&mut name).desired_width(280.0)).changed() {
            st.name = name.clone();
        }
        let ready = templates::spell_room(t, c).is_none_or(|(room, _)| room == 0 || !st.with.spells.is_empty());
        if ui.add_enabled(ready, theme::primary("Make this creature")).on_disabled_hover_text("Pick at least one spell first").on_hover_text("A new creature in your homebrew, to use and change like any other").clicked() {
            let id = dnd_core::model::Character::slug(&name);
            keep = Some(Creature { name, id, ..made.clone() });
        }
    });
    ui.add_space(6.0);
    ui.label(theme::accent("What changes"));
    for l in &lines {
        ui.add(egui::Label::new(format!("• {l}")).wrap());
    }
    ui.add_space(8.0);
    egui::CollapsingHeader::new("The new stat block").id_salt("template_block").show(ui, |ui| crate::ui::stat_block::show(ui, &made, lib));
    if !t.text.is_empty() {
        let from = match (t.book.is_empty(), t.page) {
            (true, _) => format!("About {}", t.name),
            (false, 0) => format!("About {} ({})", t.name, t.book),
            (false, p) => format!("About {} ({}, page {p})", t.name, t.book),
        };
        egui::CollapsingHeader::new(from).id_salt("template_text").show(ui, |ui| crate::ui::creature_lore::draw(ui, &t.text));
    }
    keep
}
