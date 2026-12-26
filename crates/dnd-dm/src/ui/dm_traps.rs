//! DM Tools, Traps & hazards: every trap and hazard the library and the
//! campaign have, to read and put on the map, and the DM's own made with the
//! SRD's guide to a trap's danger for the party's level.

use crate::ui::theme;
use dnd_core::traps::{self, Trap, DANGERS};
use dnd_core::World;
use eframe::egui;

#[derive(Default)]
pub struct TrapsState {
    pub find: String,
    pub selected: Option<String>,
    /// A trap being made or changed, and whether it is a new one.
    pub making: Option<(Trap, bool)>,
    /// The party level the danger guide is read for.
    pub level: u32,
    /// Asked for: put this trap on the map (id, name, prop kind).
    pub place: Option<(String, String, String)>,
}

pub fn page(ui: &mut egui::Ui, st: &mut TrapsState, w: &mut World) -> bool {
    if st.level == 0 {
        st.level = w.campaign.characters.iter().map(|c| c.total_level()).max().unwrap_or(1).max(1);
    }
    if st.making.is_some() {
        return make(ui, st, w);
    }
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        ui.add(egui::TextEdit::singleline(&mut st.find).hint_text("find a trap or hazard").desired_width(200.0));
        if ui.button("➕ Make a trap").on_hover_text("Your own, kept with this campaign").clicked() {
            st.making = Some((Trap { kind: "mechanical".into(), danger: "dangerous".into(), save: "dex".into(), half: true, ..Default::default() }, true));
        }
    });
    ui.add_space(6.0);
    let q = st.find.trim().to_lowercase();
    let own: Vec<String> = w.campaign.traps.iter().map(|t| t.id.clone()).collect();
    let list: Vec<Trap> = w.all_traps().into_iter().filter(|t| q.is_empty() || t.name.to_lowercase().contains(&q) || t.kind.contains(&q)).cloned().collect();
    if list.is_empty() {
        ui.label(theme::muted(if q.is_empty() { "No traps or hazards yet. Make one above." } else { "Nothing by that name." }));
    }
    ui.columns(2, |cols| {
        egui::ScrollArea::vertical().id_salt("trap_list").auto_shrink([false, false]).show(&mut cols[0], |ui| {
            for group in ["complex", "mechanical", "magic", "hazard", ""] {
                let in_group: Vec<&Trap> = list
                    .iter()
                    .filter(|t| match group {
                        "complex" => t.is_complex(),
                        _ if t.is_complex() => false,
                        "" => !["mechanical", "magic", "hazard"].contains(&t.kind.as_str()),
                        g => t.kind == g,
                    })
                    .collect();
                if in_group.is_empty() {
                    continue;
                }
                theme::section(ui, match group {
                    "complex" => "Complex traps",
                    "mechanical" => "Mechanical traps",
                    "magic" => "Magic traps",
                    "hazard" => "Hazards",
                    _ => "Others",
                });
                for t in in_group {
                    let on = st.selected.as_deref() == Some(t.id.as_str());
                    let mine = if own.contains(&t.id) { "  ✎" } else { "" };
                    if ui.selectable_label(on, format!("{}{mine}", t.name)).clicked() {
                        st.selected = Some(t.id.clone());
                    }
                }
            }
        });
        let ui = &mut cols[1];
        let Some(t) = st.selected.as_ref().and_then(|id| list.iter().find(|t| &t.id == id)) else {
            ui.label(theme::muted("Pick one to read it."));
            return;
        };
        ui.heading(&t.name);
        let mut about = vec![if t.is_complex() { format!("complex {}", t.kind).trim().to_string() } else { t.kind.clone() }];
        if !t.danger.is_empty() {
            about.push(format!("{} threat", t.danger));
        }
        if !t.levels.is_empty() {
            about.push(format!("levels {}", t.levels));
        }
        ui.label(theme::muted(about.join(", ")));
        card(ui, t, false);
        ui.add_space(6.0);
        if t.is_complex() {
            changed |= complex_controls(ui, t, w);
        }
        ui.horizontal_wrapped(|ui| {
            if ui.add(theme::primary("🗺 Place on the map")).on_hover_text("Hidden from players; right-click it on the map to spring it").clicked() {
                st.place = Some((t.id.clone(), t.name.clone(), t.prop_kind().to_string()));
            }
            if ui.button("Copy to change").on_hover_text("Make your own from this one").clicked() {
                let mut c = t.clone();
                c.id.clear();
                c.name = format!("{} (copy)", t.name);
                st.making = Some((c, true));
            }
            if own.contains(&t.id) {
                if ui.button("Change").clicked() {
                    st.making = Some((t.clone(), false));
                }
                if ui.button("Delete").on_hover_text("Delete this campaign's trap").clicked() {
                    w.campaign.traps.retain(|o| o.id != t.id);
                    st.selected = None;
                    changed = true;
                }
            }
        });
    });
    changed
}

/// What a trap is, row by row; the description folded away when `fold`.
pub fn card(ui: &mut egui::Ui, t: &Trap, fold: bool) {
    let row = |ui: &mut egui::Ui, label: &str, text: String| {
        if !text.trim().is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new(label).strong());
                ui.label(text);
            });
        }
    };
    row(ui, "Trigger", t.trigger.clone());
    row(ui, "Spot", match (t.spot.is_empty(), t.spot_dc) {
        (_, 0) => t.spot.clone(),
        (true, dc) => format!("DC {dc}"),
        (false, dc) => format!("DC {dc}, {}", t.spot),
    });
    let misfire = if t.misfire > 0 { format!("; a total of {} or lower sets it off", t.misfire) } else { String::new() };
    row(ui, "Disarm", match t.disarm_dc {
        0 => format!("{}{misfire}", t.disarm),
        dc => format!("DC {dc}, {}{misfire}", t.disarm),
    });
    row(ui, "Effect", t.effect());
    row(ui, "Then", t.after.clone());
    row(ui, "Area", t.area.clone());
    if t.is_complex() {
        let counts: Vec<String> = t.initiative.iter().map(|c| c.to_string()).collect();
        row(ui, "Initiative", if counts.is_empty() { String::new() } else { format!("{} (after the creatures on the same count)", counts.join(" and ")) });
        for (kind, title) in [("active", "On its turns"), ("dynamic", "As it runs"), ("constant", "All the time")] {
            let list: Vec<&traps::Element> = t.elements.iter().filter(|e| e.kind == kind).collect();
            if list.is_empty() {
                continue;
            }
            ui.add_space(4.0);
            ui.label(theme::accent(title));
            for e in list {
                let et = traps::Trap { attack: e.attack, save: e.save.clone(), save_dc: e.save_dc, damage: e.damage.clone(), damage_type: e.damage_type.clone(), half: e.half, condition: e.condition.clone(), ..Default::default() };
                ui.horizontal_wrapped(|ui| {
                    let when = if e.initiative > 0 { format!(" ({})", e.initiative) } else { String::new() };
                    ui.label(egui::RichText::new(format!("{}{when}", e.name)).strong());
                    let effect = et.effect();
                    if !effect.is_empty() {
                        ui.label(theme::accent(effect));
                    }
                    if !e.area.is_empty() {
                        ui.label(theme::muted(&e.area));
                    }
                });
                if !e.text.is_empty() {
                    ui.label(&e.text);
                }
                if !e.counter.is_empty() {
                    ui.label(theme::muted(format!("Defeat it: {}{}", e.counter, if e.successes > 0 { format!(" ({} successes)", e.successes) } else { String::new() })));
                }
            }
        }
        if t.xp > 0 {
            row(ui, "Experience", format!("{} XP for overcoming it", t.xp));
        }
    }
    if t.description.trim().is_empty() {
        return;
    }
    if fold {
        ui.collapsing("Description", |ui| {
            ui.label(t.description.trim());
        });
    } else {
        ui.add_space(4.0);
        ui.label(t.description.trim());
    }
}

/// A complex trap's turn in the encounter, and the successes against each
/// element that can be defeated. True when the campaign changed.
fn complex_controls(ui: &mut egui::Ui, t: &Trap, w: &mut World) -> bool {
    let mut changed = false;
    let in_fight = w.campaign.encounter.combatants.iter().any(|c| c.trap == t.id);
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        if !in_fight {
            ui.horizontal_wrapped(|ui| {
                let can = !t.initiative.is_empty();
                if ui.add_enabled(can, theme::primary("⚔ Add to the encounter")).on_hover_text("It takes its turns on its initiative counts, after the creatures on the same count").on_disabled_hover_text("It has no initiative counts").clicked() {
                    changed = w.add_complex_trap(t);
                }
                ui.label(theme::muted("Its turns go in the Encounter's order; count successes against it here."));
            });
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new("In the encounter").strong());
            if ui.small_button("Take it out").on_hover_text("Its turns leave the encounter, with the successes counted").clicked() {
                let ids: Vec<String> = w.campaign.encounter.combatants.iter().filter(|c| c.trap == t.id).map(|c| c.id.clone()).collect();
                for id in ids {
                    w.campaign.encounter.remove(&id);
                }
                changed = true;
            }
        });
        let mut all_done = true;
        let mut any = false;
        for e in t.elements.iter().filter(|e| e.successes > 0) {
            any = true;
            let have = w.campaign.encounter.combatants.iter().find(|c| c.trap == t.id).and_then(|c| c.uses.get(&format!("counter:{}", e.name)).copied()).unwrap_or(0);
            all_done &= have >= e.successes;
            ui.horizontal(|ui| {
                if ui.small_button("−").clicked() {
                    w.trap_progress(&t.id, &e.name, -1);
                    changed = true;
                }
                ui.label(egui::RichText::new(format!("{}/{}", have.min(e.successes), e.successes)).strong());
                if ui.small_button("+").on_hover_text("A success against it").clicked() {
                    w.trap_progress(&t.id, &e.name, 1);
                    changed = true;
                }
                let done = if have >= e.successes { "  ✔ disabled" } else { "" };
                ui.label(format!("{}{done}", e.name));
            });
        }
        if any && all_done {
            ui.label(theme::accent(format!("Every part that can be is disabled.{}", if t.xp > 0 { format!(" The party has earned {} XP.", t.xp) } else { String::new() })));
        }
    });
    changed
}

/// The form for the DM's own trap. True when the campaign changed.
fn make(ui: &mut egui::Ui, st: &mut TrapsState, w: &mut World) -> bool {
    let Some((t, new)) = st.making.as_mut() else { return false };
    let mut done = None;
    ui.heading(if *new { "Make a trap" } else { "Change a trap" });
    egui::Grid::new("make_trap").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
        ui.label("Name");
        ui.add(egui::TextEdit::singleline(&mut t.name).desired_width(260.0));
        ui.end_row();
        ui.label("Kind");
        ui.horizontal(|ui| {
            for k in ["mechanical", "magic", "hazard"] {
                theme::choice(ui, &mut t.kind, k.to_string(), k);
            }
            ui.label(theme::muted("drawn as"));
            egui::ComboBox::from_id_salt("trap_look").selected_text(t.prop_kind().to_string()).show_ui(ui, |ui| {
                for k in ["trap", "web", "slime", "mold"] {
                    ui.selectable_value(&mut t.look, if k == "trap" { String::new() } else { k.to_string() }, k);
                }
            });
        });
        ui.end_row();
        ui.label("Danger");
        ui.horizontal_wrapped(|ui| {
            for d in DANGERS {
                theme::choice(ui, &mut t.danger, d.to_string(), d);
            }
            ui.label(theme::muted("levels"));
            ui.add(egui::TextEdit::singleline(&mut t.levels).hint_text("1-4").desired_width(44.0));
            ui.label(theme::muted("for level"));
            ui.add(egui::DragValue::new(&mut st.level).range(1..=20));
            let (dc, attack, dmg) = traps::danger_numbers(&t.danger, st.level);
            ui.label(theme::muted(format!("save DC {}-{}, attack +{}-{}, damage {dmg}", dc.0, dc.1, attack.0, attack.1)));
            if ui.small_button("Use these").on_hover_text("The middle of the ranges, and the damage").clicked() {
                t.save_dc = (dc.0 + dc.1) / 2;
                if t.attack.is_some() {
                    t.attack = Some((attack.0 + attack.1) / 2);
                }
                t.damage = dmg.to_string();
            }
        });
        ui.end_row();
        ui.label("Trigger");
        ui.add(egui::TextEdit::singleline(&mut t.trigger).hint_text("a pressure plate, a trip wire").desired_width(320.0));
        ui.end_row();
        ui.label("Spot");
        ui.horizontal(|ui| {
            ui.label("DC");
            ui.add(egui::DragValue::new(&mut t.spot_dc).range(0..=30));
            ui.add(egui::TextEdit::singleline(&mut t.spot).hint_text("what gives it away").desired_width(240.0));
        });
        ui.end_row();
        ui.label("Disarm");
        ui.horizontal(|ui| {
            ui.label("DC");
            ui.add(egui::DragValue::new(&mut t.disarm_dc).range(0..=30));
            ui.add(egui::TextEdit::singleline(&mut t.disarm).hint_text("Dexterity with thieves' tools").desired_width(240.0));
            ui.label("sets it off at").on_hover_text("A disarm check with this total or lower sets it off (0: never)");
            ui.add(egui::DragValue::new(&mut t.misfire).range(0..=30));
        });
        ui.end_row();
        ui.label("It makes");
        ui.horizontal_wrapped(|ui| {
            let mut attack = t.attack.is_some();
            if ui.radio(attack, "an attack").clicked() {
                attack = true;
            }
            if ui.radio(!attack && !t.save.is_empty(), "a saving throw").clicked() {
                attack = false;
                if t.save.is_empty() {
                    t.save = "dex".into();
                }
            }
            if ui.radio(!attack && t.save.is_empty(), "neither (a fall)").clicked() {
                attack = false;
                t.save.clear();
            }
            match (attack, t.attack) {
                (true, None) => {
                    t.attack = Some(traps::danger_numbers(&t.danger, st.level).1 .0);
                    t.save.clear();
                }
                (false, Some(_)) => t.attack = None,
                _ => {}
            }
            if let Some(a) = t.attack.as_mut() {
                ui.label("+");
                ui.add(egui::DragValue::new(a).range(0..=20));
                ui.label("×");
                ui.add(egui::DragValue::new(&mut t.attacks).range(1..=6)).on_hover_text("Attacks on each target");
            } else if !t.save.is_empty() {
                egui::ComboBox::from_id_salt("trap_save").selected_text(traps::ability_name(&t.save)).show_ui(ui, |ui| {
                    for a in ["str", "dex", "con", "int", "wis", "cha"] {
                        ui.selectable_value(&mut t.save, a.to_string(), traps::ability_name(a));
                    }
                });
                ui.label("DC");
                ui.add(egui::DragValue::new(&mut t.save_dc).range(1..=30));
                ui.checkbox(&mut t.half, "half on a success");
            }
        });
        ui.end_row();
        ui.label("Damage");
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut t.damage).hint_text("2d10").desired_width(70.0));
            ui.add(egui::TextEdit::singleline(&mut t.damage_type).hint_text("piercing").desired_width(90.0));
            ui.label("then");
            ui.add(egui::TextEdit::singleline(&mut t.condition).hint_text("a condition: prone").desired_width(120.0));
        });
        ui.end_row();
        ui.label("Then");
        ui.add(egui::TextEdit::singleline(&mut t.after).hint_text("what follows a hit: its speed is 0 until it breaks free").desired_width(320.0));
        ui.end_row();
        ui.label("Area");
        ui.add(egui::TextEdit::singleline(&mut t.area).hint_text("a 10-foot square").desired_width(320.0));
        ui.end_row();
        ui.label("Notes");
        ui.add(egui::TextEdit::multiline(&mut t.description).desired_rows(4).desired_width(320.0));
        ui.end_row();
    });
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        if ui.add_enabled(!t.name.trim().is_empty(), theme::primary("Save")).clicked() {
            done = Some(true);
        }
        if ui.button("Cancel").clicked() {
            done = Some(false);
        }
    });
    let Some(save) = done else { return false };
    let (mut t, new) = st.making.take().unwrap();
    if !save {
        return false;
    }
    t.name = t.name.trim().to_string();
    if new || t.id.is_empty() {
        t.id = unique_id(w, &t.name);
    }
    match w.campaign.traps.iter_mut().find(|o| o.id == t.id) {
        Some(o) => *o = t.clone(),
        None => w.campaign.traps.push(t.clone()),
    }
    st.selected = Some(t.id);
    true
}

/// An id for the DM's own trap that nothing else has.
fn unique_id(w: &World, name: &str) -> String {
    let base: String = name.to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { '_' }).collect::<String>().split('_').filter(|s| !s.is_empty()).collect::<Vec<_>>().join("_");
    let base = format!("own_{}", if base.is_empty() { "trap" } else { &base });
    let mut id = base.clone();
    let mut n = 2;
    while w.trap(&id).is_some() {
        id = format!("{base}_{n}");
        n += 1;
    }
    id
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn own_traps_get_ids_nothing_else_has() {
        let mut w = World::new(Vec::new());
        assert_eq!(unique_id(&w, "Spiked Floor!"), "own_spiked_floor");
        w.campaign.traps.push(Trap { id: "own_spiked_floor".into(), name: "Spiked Floor".into(), ..Default::default() });
        assert_eq!(unique_id(&w, "Spiked Floor"), "own_spiked_floor_2");
        assert_eq!(unique_id(&w, "!!"), "own_trap");
    }
}
