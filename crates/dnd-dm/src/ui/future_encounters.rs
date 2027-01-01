//! The Future tab of the Encounters screen: encounters prepared ahead and
//! kept with the campaign, one of which becomes the current one when its
//! time comes.

use crate::ui::encounter::{difficulty, EncounterState};
use crate::ui::{entry_combo, theme};
use dnd_core::model::*;
use dnd_core::{Now, World};
use eframe::egui;

#[derive(Default)]
pub struct FutureState {
    pick: usize,
    new_name: String,
    creature: String,
    count: u32,
    custom_name: String,
    custom_hp: i32,
    custom_ac: i32,
    /// Asking what happens to the encounter that is current now.
    asking: bool,
    deleting: bool,
    /// Leave the player characters out when it becomes current.
    without_party: bool,
}

impl FutureState {
    /// Open one, asking what happens to the current one when `ask`.
    pub fn open(&mut self, index: usize, ask: bool) {
        self.pick = index;
        self.asking = ask;
        self.deleting = false;
    }
}

fn name_of(e: &Encounter) -> &str {
    if e.name.trim().is_empty() {
        "(no name)"
    } else {
        &e.name
    }
}

/// What to do after the page is drawn.
enum Do {
    Bring(Now),
    Copy,
    Delete,
}

pub fn show(ui: &mut egui::Ui, st: &mut EncounterState, w: &mut World) {
    let f = &mut st.later;
    f.pick = f.pick.min(w.campaign.future.len().saturating_sub(1));
    let levels = w.party_levels();
    egui::SidePanel::left("future_list").resizable(true).default_width(240.0).show_inside(ui, |ui| {
        ui.label("New encounter");
        let typed = ui.add(theme::line_edit(&mut f.new_name).hint_text("its name").desired_width(f32::INFINITY));
        let enter = typed.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if (ui.add(theme::primary("➕ Add")).clicked() || enter) && !f.new_name.trim().is_empty() {
            w.campaign.future.push(Encounter { name: f.new_name.trim().to_string(), ..Default::default() });
            f.new_name.clear();
            f.pick = w.campaign.future.len() - 1;
            (f.asking, f.deleting) = (false, false);
        }
        ui.separator();
        theme::edge_scroll(ui, egui::ScrollArea::vertical(), |ui| {
            if w.campaign.future.is_empty() {
                ui.label(theme::muted("None yet. Prepare as many as you like: they are saved with the campaign, and players don't see them."));
            }
            for (i, e) in w.campaign.future.iter().enumerate() {
                ui.push_id(i, |ui| {
                    if theme::short_chip(ui, i == f.pick, name_of(e), 0.0).clicked() && i != f.pick {
                        f.pick = i;
                        (f.asking, f.deleting) = (false, false);
                    }
                    let n = e.combatants.len();
                    let hard = if levels.is_empty() || n == 0 { String::new() } else { w.difficulty_of(e, &levels).0.rating.map(|r| format!(" · {}", r.label())).unwrap_or_default() };
                    ui.label(theme::muted(format!("{n} creature{}{hard}", if n == 1 { "" } else { "s" })).small());
                });
            }
        });
    });
    egui::CentralPanel::default().show_inside(ui, |ui| {
        let Some(mut e) = w.campaign.future.get(f.pick).cloned() else {
            ui.add_space(20.0);
            ui.vertical_centered(|ui| {
                ui.label(egui::RichText::new("Add an encounter on the left to prepare it.").size(16.0));
            });
            return;
        };
        let mut then: Option<Do> = None;
        theme::edge_scroll(ui, egui::ScrollArea::vertical().id_salt(("future", f.pick)), |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.add(theme::line_edit(&mut e.name).hint_text("name").desired_width(260.0));
                let busy = !w.campaign.encounter.combatants.is_empty();
                if ui.add(theme::primary("▶ Make current")).on_hover_text("Moves it to the Current tab, ready to run").clicked() {
                    f.deleting = false;
                    if busy {
                        f.asking = true;
                    } else {
                        then = Some(Do::Bring(Now::Clear));
                    }
                }
                let mut party = !f.without_party;
                if ui.checkbox(&mut party, "with the party").on_hover_text("Adds every player character of the campaign too").changed() {
                    f.without_party = !party;
                }
                if ui.button("Duplicate").clicked() {
                    then = Some(Do::Copy);
                }
                if f.deleting {
                    if ui.add(egui::Button::new("Confirm delete").fill(theme::BAD)).clicked() {
                        then = Some(Do::Delete);
                    }
                    if ui.button("Cancel").clicked() {
                        f.deleting = false;
                    }
                } else if ui.button("🗑 Delete").clicked() {
                    f.deleting = true;
                    f.asking = false;
                }
            });
            if f.asking {
                theme::card_hi().show(ui, |ui| {
                    let now = &w.campaign.encounter;
                    ui.label(format!("{} is on the Current tab, with {} in it. What should happen to it?", if now.name.trim().is_empty() { "An encounter" } else { &now.name }, now.combatants.len()));
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Put it in Future").on_hover_text("They change places. Player characters and places on the map aren't kept in it").clicked() {
                            then = Some(Do::Bring(Now::Shelve));
                        }
                        if ui.button("Add this one to it").on_hover_text("Reinforcements: one bigger fight").clicked() {
                            then = Some(Do::Bring(Now::Join));
                        }
                        if ui.button("Clear it").on_hover_text("It is removed").clicked() {
                            then = Some(Do::Bring(Now::Clear));
                        }
                        if ui.button("Cancel").clicked() {
                            f.asking = false;
                        }
                    });
                });
            }

            theme::section(ui, "Creatures");
            ui.horizontal_wrapped(|ui| {
                let list = w.library.list(Kind::Creature);
                entry_combo(ui, "future_creature", &mut f.creature, &list, "— creature —", &w.library, Kind::Creature);
                f.count = f.count.max(1);
                ui.add(egui::DragValue::new(&mut f.count).range(1..=30).prefix("× "));
                if ui.add_enabled(!f.creature.is_empty(), egui::Button::new("Add")).clicked() {
                    w.add_creatures(&mut e, &f.creature, f.count);
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.add(theme::line_edit(&mut f.custom_name).hint_text("or one typed in").desired_width(150.0));
                ui.label("HP");
                ui.add(egui::DragValue::new(&mut f.custom_hp).range(0..=999));
                ui.label("AC");
                ui.add(egui::DragValue::new(&mut f.custom_ac).range(0..=40));
                if ui.add_enabled(!f.custom_name.trim().is_empty(), egui::Button::new("Add").small()).clicked() {
                    let name = f.custom_name.trim().to_string();
                    e.combatants.push(Combatant { id: e.unique_id(&name), name, hp: f.custom_hp, hp_max: f.custom_hp, ac: f.custom_ac, ..Default::default() });
                    f.custom_name.clear();
                }
            });
            let mut gone = None;
            if !e.combatants.is_empty() {
                ui.add_space(4.0);
                egui::Grid::new("future_creatures").striped(true).num_columns(5).spacing([12.0, 4.0]).show(ui, |ui| {
                    for h in ["Name", "HP", "AC", "Visible", ""] {
                        ui.label(theme::muted(h));
                    }
                    ui.end_row();
                    for (i, c) in e.combatants.iter_mut().enumerate() {
                        ui.add_sized([220.0, theme::H_CTRL], theme::line_edit(&mut c.name));
                        if ui.add(egui::DragValue::new(&mut c.hp_max).range(0..=9999)).changed() {
                            c.hp = c.hp_max;
                        }
                        ui.add(egui::DragValue::new(&mut c.ac).range(0..=40));
                        ui.checkbox(&mut c.visible, "").on_hover_text("Players see it once the encounter is current");
                        if ui.button("✖").on_hover_text("Take it out").clicked() {
                            gone = Some(i);
                        }
                        ui.end_row();
                    }
                });
            }
            if let Some(i) = gone {
                e.combatants.remove(i);
            }
            difficulty(ui, w, &e, &levels);
            theme::section(ui, "Notes");
            ui.add(egui::TextEdit::multiline(&mut e.notes).hint_text("The scene, what they want, how they fight, the treasure").desired_rows(5).desired_width(f32::INFINITY));
        });
        if w.campaign.future[f.pick] != e {
            w.campaign.future[f.pick] = e;
        }
        match then {
            Some(Do::Bring(now)) => {
                w.bring_encounter(f.pick, now);
                if !f.without_party {
                    w.add_party();
                }
                f.asking = false;
                st.selected = None;
                st.future = false;
            }
            Some(Do::Copy) => {
                let mut copy = w.campaign.future[f.pick].clone();
                copy.name = format!("{} (copy)", name_of(&copy));
                w.campaign.future.insert(f.pick + 1, copy);
                f.pick += 1;
            }
            Some(Do::Delete) => {
                w.campaign.future.remove(f.pick);
                f.deleting = false;
            }
            None => {}
        }
    });
}
