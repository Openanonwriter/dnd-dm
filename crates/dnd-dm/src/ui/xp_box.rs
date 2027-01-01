//! The XP box on a session's page: what the party overcame in it, added up
//! and given out. The rules are `dnd_core::xp_box`.

use crate::ui::{creature_jump, theme};
use dnd_core::xp_box::XpOther;
use dnd_core::World;
use eframe::egui;

/// `note`: what the last button did, and whether it failed.
pub fn show(ui: &mut egui::Ui, w: &mut World, session: u32, note: &mut Option<(String, bool)>) {
    let Some(i) = w.campaign.sessions.iter().position(|s| s.number == session) else { return };
    let mut said: Option<Result<String, String>> = None;
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(theme::accent("XP").strong().size(16.0)).on_hover_text("What the party earned in this session. Only what is in this box counts, not creatures named in the notes. Players don't see it.");
            let total = w.campaign.sessions[i].xp.total();
            if total > 0 {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(egui::RichText::new(format!("{total} XP")).strong().size(16.0)));
            }
        });
        rows(ui, w, i, session, &mut said);
        ui.horizontal_wrapped(|ui| {
            if let Some(id) = creature_jump::search_menu(ui, ("xp", session), "➕ Creature", &w.library, &[]) {
                said = w.xp_add(session, &id, 1).err().map(Err);
            }
            if ui.button("➕ Other XP").on_hover_text("A trap, a quest, good roleplaying: its name and how much").clicked() {
                w.campaign.sessions[i].xp.other.push(XpOther::default());
            }
            let f = w.fight_xp();
            let list: Vec<String> = f.creatures.iter().map(|c| format!("{} × {}", c.count, c.name)).collect();
            let skipped = if f.without.is_empty() { String::new() } else { format!("\nNo XP known for: {}", f.without.join(", ")) };
            let why = if f.already > 0 { "This fight's creatures were put in a box already" } else { "No creatures in the fight on Encounters" };
            if ui.add_enabled(!f.creatures.is_empty(), egui::Button::new("⚔ Add from the fight")).on_hover_text(format!("{}{skipped}\nTake out any that got away.", list.join(", "))).on_disabled_hover_text(format!("{why}{skipped}")).clicked() {
                said = Some(w.xp_from_fight(session).map(|n| format!("{n} creature{} added", if n == 1 { "" } else { "s" })));
            }
        });
        give(ui, w, i, session, &mut said);
        if let Some(r) = said.take() {
            *note = Some(r.map_or_else(|e| (e, true), |t| (t, false)));
        }
        if let Some((t, bad)) = note {
            ui.add(egui::Label::new(egui::RichText::new(t.as_str()).color(if *bad { theme::BAD } else { theme::GOOD })).wrap());
        }
    });
}

/// The creatures and the other XP.
fn rows(ui: &mut egui::Ui, w: &mut World, i: usize, session: u32, said: &mut Option<Result<String, String>>) {
    let (mut drop, mut drop_other, mut lair) = (None, None, None);
    let homes: Vec<bool> = w.campaign.sessions[i].xp.creatures.iter().map(|c| c.lair || w.worth_more_at_home(&c.creature)).collect();
    let b = &mut w.campaign.sessions[i].xp;
    for (n, c) in b.creatures.iter_mut().enumerate() {
        ui.horizontal_wrapped(|ui| {
            ui.add(egui::DragValue::new(&mut c.count).range(1..=9999)).on_hover_text("How many");
            ui.label(format!("× {}", c.name));
            ui.label(theme::muted(format!("{} XP each", c.xp)));
            if c.count > 1 {
                ui.label(format!("{} XP", c.xp.saturating_mul(c.count)));
            }
            let mut home = c.lair;
            if homes[n] && ui.checkbox(&mut home, "in its lair").on_hover_text("It is worth more there").changed() {
                lair = Some((n, home));
            }
            if ui.small_button("✖").on_hover_text("Take it out of the box").clicked() {
                drop = Some(n);
            }
        });
    }
    for (n, o) in b.other.iter_mut().enumerate() {
        ui.horizontal_wrapped(|ui| {
            ui.add(theme::line_edit(&mut o.name).hint_text("what for").desired_width(220.0));
            ui.add(egui::DragValue::new(&mut o.xp).range(0..=1_000_000).speed(5).suffix(" XP"));
            if ui.small_button("✖").on_hover_text("Take it out of the box").clicked() {
                drop_other = Some(n);
            }
        });
    }
    if let Some(n) = drop {
        b.creatures.remove(n);
    } else if let Some(n) = drop_other {
        b.other.remove(n);
    } else if let Some((n, on)) = lair {
        *said = w.xp_lair(session, n, on).err().map(Err);
    }
}

/// Who gets it, and what was given out.
fn give(ui: &mut egui::Ui, w: &mut World, i: usize, session: u32, said: &mut Option<Result<String, String>>) {
    let b = w.campaign.sessions[i].xp.clone();
    if b.total() == 0 && b.given.is_empty() {
        return;
    }
    let left = b.left();
    if left > 0 {
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.label("Shared by");
            let party: Vec<(String, String)> = w.campaign.characters.iter().map(|c| (c.id.clone(), c.name.clone())).collect();
            for (id, name) in party {
                let on = !b.out.contains(&id);
                if theme::chip(ui, on, name).on_hover_text("Off: missed the session, and gets no share").clicked() {
                    let out = &mut w.campaign.sessions[i].xp.out;
                    if on { out.push(id) } else { out.retain(|x| *x != id) }
                }
            }
        });
        let (who, each) = w.xp_shares(session);
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(each > 0, theme::primary(&format!("Give {each} XP each"))).on_hover_text("Goes onto their sheets. It can be undone").on_disabled_hover_text(if who.is_empty() { "Nobody is ticked" } else { "Too little to share" }).clicked() {
                *said = Some(w.xp_give(session).map(|t| format!("Given: {t}")));
            }
            if !b.given.is_empty() {
                ui.label(theme::muted(format!("{left} XP was added since the last time")));
            }
        });
    } else if b.given_out() > b.total() {
        ui.colored_label(theme::ORANGE, format!("{} XP more was given out than the box has now. Undo it, then give it again.", b.given_out() - b.total()));
    }
    for (n, g) in b.given.iter().enumerate() {
        ui.horizontal_wrapped(|ui| {
            let names: Vec<String> = g.shares.iter().map(|s| format!("{} +{}", s.name, s.xp)).collect();
            ui.label(theme::muted(format!("Given {}: {}", g.time, names.join(", "))));
            if n + 1 == b.given.len() && ui.small_button("Undo").on_hover_text("Takes this XP off their sheets").clicked() {
                *said = Some(w.xp_undo(session));
            }
        });
    }
    let ready: Vec<String> = w.xp_level_ups().into_iter().map(|(n, l)| format!("{n} (level {l})")).collect();
    if !b.given.is_empty() && !ready.is_empty() {
        ui.add(egui::Label::new(theme::accent(format!("Enough XP for a new level: {}. Give it with ⬆ Level Up on Characters.", ready.join(", ")))).wrap());
    }
}
