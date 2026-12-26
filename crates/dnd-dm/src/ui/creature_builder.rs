//! "Build by challenge rating" on a creature's page: the usual numbers of a
//! rating beside the creature's own, and the rating its numbers look like.
//! With a book's table in the homebrew folder (`creature_numbers.toml`, see
//! `dnd_core::creature_book`) the numbers and the rating are the book's.

use crate::ui::{bonus, theme};
use dnd_core::creature_book::{BookEstimate, BookTable};
use dnd_core::creature_numbers::{self as numbers, Estimate, CRS};
use dnd_core::model::Creature;
use dnd_core::Library;
use eframe::egui;

/// A drop-down of every challenge rating. True when another was picked.
pub fn cr_combo(ui: &mut egui::Ui, salt: &str, cr: &mut String) -> bool {
    let mut changed = false;
    egui::ComboBox::from_id_salt(salt).selected_text(if cr.is_empty() { "—" } else { cr.as_str() }).width(70.0).height(400.0).show_ui(ui, |ui| {
        for c in CRS {
            if ui.selectable_label(cr == c, c).clicked() && cr != c {
                *cr = c.to_string();
                changed = true;
            }
        }
    });
    changed
}

/// What the builder worked out for a creature.
#[derive(Clone)]
enum Read {
    Own(Estimate),
    Book(BookEstimate),
}

/// The estimate, worked out again only when the creature changes.
#[derive(Default)]
pub struct BuilderState {
    read: Option<(Creature, Option<BookTable>, Read)>,
}

impl BuilderState {
    fn estimate(&mut self, c: &Creature, lib: &Library) -> Read {
        match &self.read {
            Some((was, table, r)) if was == c && *table == lib.creature_table => r.clone(),
            _ => {
                let r = match &lib.creature_table {
                    Some(t) => Read::Book(t.estimate(c, lib)),
                    None => Read::Own(numbers::estimate(c, lib)),
                };
                self.read = Some((c.clone(), lib.creature_table.clone(), r.clone()));
                r
            }
        }
    }
}

pub fn show(ui: &mut egui::Ui, st: &mut BuilderState, c: &mut Creature, lib: &Library) {
    theme::section(ui, "Build by challenge rating");
    let read = st.estimate(c, lib);
    let book = lib.creature_table.as_ref();
    ui.horizontal_wrapped(|ui| {
        ui.label("Challenge rating");
        let mut cr = c.cr.clone();
        if cr_combo(ui, "builder_cr", &mut cr) {
            numbers::set_cr(c, &cr);
        }
        ui.label(theme::muted(format!("{} XP · proficiency bonus {}", c.xp, bonus(c.proficiency_bonus()))));
    });
    let (all, defence, offence, has, effective) = match &read {
        Read::Own(e) => (e.all, e.defence, e.offence, e.has, None),
        Read::Book(e) => (e.all, e.defence, e.offence, e.has, Some(e)),
    };
    ui.horizontal_wrapped(|ui| {
        let aim = numbers::cr_place(&c.cr);
        // the book's rating is its method's answer; the app's own is a guess within a step
        let near = if effective.is_some() { 0 } else { 1 };
        let (text, color) = match all.abs_diff(aim) {
            d if d <= near => (format!("Its numbers look like CR {}: about right.", CRS[all]), theme::GOOD),
            _ if all > aim => (format!("Its numbers look like CR {}: stronger than CR {}.", CRS[all], CRS[aim]), theme::ORANGE),
            _ => (format!("Its numbers look like CR {}: weaker than CR {}.", CRS[all], CRS[aim]), theme::ORANGE),
        };
        ui.colored_label(color, text);
        ui.label(theme::muted(format!("Defense like CR {} · offense like CR {}", CRS[defence], CRS[offence])));
    });
    ui.add_space(4.0);
    let none = |v: i32, t: String| if v == 0 { "—".to_string() } else { t };
    let usual = numbers::usual_in(&c.cr, book);
    // the book gives ranges; the app's own numbers are single values
    let range = |own: String, r: Option<(i32, i32)>| r.map(|(a, b)| format!("{a}–{b}")).unwrap_or(own);
    let row = book.and_then(|b| b.row(&c.cr));
    let damage_tip = "What it does to one target in a round if everything hits: its Multiattack, its legendary actions, and something it can only do now and then (a breath weapon) counted once in three rounds";
    let rows = [
        ("Armor class", usual.ac.to_string(), has.ac.to_string(), effective.map(|e| e.effective.ac.to_string()), ""),
        ("Hit points", range(usual.hp.to_string(), row.map(|r| r.hp)), has.hp.to_string(), effective.map(|e| e.effective.hp.to_string()), ""),
        ("Attack bonus", bonus(usual.to_hit), none(has.to_hit, bonus(has.to_hit)), effective.map(|e| none(e.effective.to_hit, bonus(e.effective.to_hit))), "Its best one, spell attacks too"),
        ("Damage a round", range(usual.damage.to_string(), row.map(|r| r.damage)), none(has.damage, has.damage.to_string()), effective.map(|e| none(e.effective.damage, e.effective.damage.to_string())), damage_tip),
        ("Save DC", usual.save_dc.to_string(), none(has.save_dc, has.save_dc.to_string()), effective.map(|e| none(e.effective.save_dc, e.effective.save_dc.to_string())), "The highest DC in its text. Not every creature needs one"),
    ];
    let columns = if effective.is_some() { 4 } else { 3 };
    egui::Grid::new("builder_numbers").num_columns(columns).spacing([24.0, 4.0]).striped(true).show(ui, |ui| {
        ui.label("");
        let place = CRS[numbers::cr_place(&c.cr)];
        ui.label(theme::muted(match book {
            Some(b) => format!("CR {place} in the {}", if b.name.is_empty() { "book" } else { b.name.as_str() }),
            None => format!("Usual for CR {place}"),
        }));
        ui.label(theme::muted("This creature"));
        if effective.is_some() {
            ui.label(theme::muted("Counted as")).on_hover_text("Its numbers as the book counts them for the challenge rating, with what its traits, resistances and saving throws add. Its real numbers don't change");
        }
        ui.end_row();
        for (name, u, own, counted, tip) in rows {
            let r = ui.label(name);
            if !tip.is_empty() {
                r.on_hover_text(tip);
            }
            ui.label(theme::accent(u));
            ui.label(&own);
            if let Some(counted) = counted {
                if counted == own { ui.label(theme::muted(counted)) } else { ui.label(theme::accent(counted)) };
            }
            ui.end_row();
        }
    });
    if let Some(e) = effective {
        if e.by_dc {
            ui.label(theme::muted("It has no attacks, so its offense goes by its save DC.").small());
        }
        if !e.notes.is_empty() {
            ui.add_space(2.0);
            ui.label(theme::muted("What the book counts:").small());
            for n in &e.notes {
                ui.label(theme::muted(format!("• {n}")).small());
            }
        }
    }
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        if ui.button("Use the usual AC and hit points").on_hover_text("Sets both, with hit dice for its size and Constitution").clicked() {
            numbers::use_defence(c, book);
        }
        if ui.button("➕ Add a usual attack").on_hover_text("An attack with the usual bonus and damage, to rename and change").clicked() {
            numbers::add_attack(c, book);
        }
    });
    let note = match book {
        Some(b) => format!(
            "The usual numbers and the rating follow the {}'s tables, from creature_numbers.toml in your homebrew folder. Its traits table counts a trait by its name.",
            if b.name.is_empty() { "book" } else { b.name.as_str() }
        ),
        None => "The usual numbers are averages of the SRD's creatures. They are a guide: traits that make a creature harder to beat aren't counted.".into(),
    };
    ui.label(theme::muted(note).small());
}
