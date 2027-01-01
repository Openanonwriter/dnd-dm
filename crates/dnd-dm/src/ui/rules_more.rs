//! The DM's buttons for Counterspell, ways of moving, breath, mounts,
//! gazes and shapechangers (see `dnd_core::counter` and `dnd_core::wilds`).

use crate::ui::theme;
use dnd_core::model::CombatantKind;
use dnd_core::wilds;
use dnd_core::World;
use eframe::egui;

fn name_of(w: &World, id: &str) -> String {
    w.campaign.encounter.find(id).map(|c| c.name.clone()).unwrap_or_default()
}

fn done<T>(w: &mut World, r: Result<T, String>) {
    if let Err(e) = r {
        w.campaign.log(e);
    }
}

/// A spell that waits to be countered: each creature that could, and
/// "Let it through".
pub fn held_rows(ui: &mut egui::Ui, w: &mut World) {
    let Some(h) = w.held_cast.clone() else { return };
    let (mut counter, mut pass, mut through) = (None, None, false);
    let mut theirs: Option<(String, u32)> = None;
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new(format!("✨ {} is casting {} (level {}): it can be countered", h.caster_name, h.spell, h.level)).color(theme::ORANGE));
        for m in &h.may {
            let name = name_of(w, m);
            let pc = match w.campaign.encounter.find(m).map(|c| c.kind.clone()) {
                Some(CombatantKind::Pc { id }) => Some(id),
                _ => None,
            };
            if let Some(pc) = pc {
                ui.label(egui::RichText::new(format!("{name}: their player decides, or you:")).weak());
                for slot in w.counter_slots(&pc) {
                    if ui.small_button(format!("{name}: level {slot}")).on_hover_text("Counterspell for the player, with this slot and their reaction").clicked() {
                        theirs = Some((pc.clone(), slot));
                    }
                }
                if ui.small_button(format!("{name} lets it go")).on_hover_text("Answer for the player").clicked() {
                    pass = Some(m.clone());
                }
                continue;
            }
            for slot in w.creature_counter_slots(m) {
                let tip = if slot >= h.level { "Its reaction and this slot: the spell fails".to_string() } else { format!("Its reaction and this slot: a spellcasting ability check against DC {}", 10 + h.level) };
                if ui.button(format!("{name}: Counterspell (level {slot})")).on_hover_text(tip).clicked() {
                    counter = Some((m.clone(), slot));
                }
            }
            if ui.button(format!("{name} lets it go")).clicked() {
                pass = Some(m.clone());
            }
        }
        through = ui.button("Let it through").on_hover_text("No one counters it: the spell is cast now. Moving to the next turn does the same").clicked();
    });
    if let Some((pc, slot)) = theirs {
        let r = w.pc_counterspell(&pc, slot);
        done(w, r);
    } else if let Some((m, slot)) = counter {
        let r = w.creature_counterspell(&m, slot);
        done(w, r);
    } else if let Some(m) = pass {
        w.pass_cast(&m);
    } else if through {
        w.release_cast(false);
    }
}

/// The whole fight underwater.
pub fn encounter_row(ui: &mut egui::Ui, w: &mut World) {
    let mut on = w.campaign.encounter.underwater;
    if ui.checkbox(&mut on, "Underwater").on_hover_text("Everyone fights underwater: melee weapon attacks have disadvantage without a swimming speed (not a dagger, javelin, shortsword, spear or trident), ranged weapon attacks miss past normal range and have disadvantage within it (not a crossbow, a net or a thrown javelin, spear, trident or dart), and everyone resists fire. For one creature only, give it the condition \"underwater\"").changed() {
        w.campaign.encounter.underwater = on;
        w.touch();
    }
}

/// One combatant's row: how it moves, Search, eyes averted, its form, its
/// breath, flames on it, its mount.
pub fn combatant_row(ui: &mut egui::Ui, w: &mut World, id: &str) {
    let Some(c) = w.campaign.encounter.find(id).cloned() else { return };
    let creature = matches!(c.kind, CombatantKind::Creature { .. });
    let has = |k: &str| c.conditions.iter().any(|x| x == k);
    ui.horizontal_wrapped(|ui| {
        // a creature's speeds are picked above; anyone can squeeze, a character picks any
        if creature {
            let mut squeeze = c.move_mode == "squeeze";
            if ui.checkbox(&mut squeeze, "Squeezing").on_hover_text("Through a space one size too small: each foot costs 1 more, disadvantage on its attacks, advantage on attacks against it").changed() {
                let r = w.set_move_mode(id, if squeeze { "squeeze" } else { "walk" });
                done(w, r);
            }
        } else {
            let mut mode = if c.move_mode.is_empty() { "walk".to_string() } else { c.move_mode.clone() };
            let was = mode.clone();
            egui::ComboBox::from_id_salt(("move_how", id)).selected_text(format!("Moves: {mode}")).show_ui(ui, |ui| {
                for m in wilds::MODES {
                    ui.selectable_value(&mut mode, m.to_string(), m);
                }
            }).response.on_hover_text("Climbing or swimming without a speed for it, and squeezing, cost 1 more for each foot. Flying takes a flying speed. Jump: their next move is one long jump, over difficult terrain and the fallen");
            if mode != was {
                let r = w.set_move_mode(id, &mode);
                done(w, r);
            }
        }
        if ui.button("Search").on_hover_text("Its action: Wisdom (Perception), rolled here, against the Stealth of every enemy hidden from it").clicked() {
            let r = w.search(id);
            done(w, r);
        }
        if ui.button("Uses an object").on_hover_text("Its action on a thing with no button of its own: a lever, a door").clicked() {
            let r = w.use_object(id, false);
            done(w, r);
        }
        // a mount with a rider: whose turn it moves on
        if !w.riders_of(id).is_empty() {
            let mut own = c.own_mind;
            if ui.checkbox(&mut own, "Acts on its own").on_hover_text("Off: its rider controls it. It moves on their turn, can only Dash, Disengage or Dodge, and its own turn is passed over. On: an independent mount keeps its turn and does as it likes, carrying its rider along").changed() {
                let r = w.set_own_mind(id, own);
                done(w, r);
            }
        }
        let mut averting = c.averting;
        if ui.checkbox(&mut averting, "Eyes averted").on_hover_text("It looks away from every gaze (a basilisk's, a medusa's): no save at the start of its turn, but it can't see that creature").changed() {
            let r = w.set_averting(id, averting);
            done(w, r);
        }
        let mut gagged = has("silenced");
        if ui.checkbox(&mut gagged, "Can't speak").on_hover_text("Gagged or silenced: no spell with a verbal component. Inside a Silence spell on the map this is so without ticking it").changed() {
            w.mark_silenced(id, gagged);
        }
        // a shapechanger's form
        let forms = match &c.kind {
            CombatantKind::Creature { template } => w.library.creatures.get(template).map(wilds::forms_of).unwrap_or_default(),
            _ => Vec::new(),
        };
        if !forms.is_empty() {
            let mut form = c.form.clone();
            let was = form.clone();
            egui::ComboBox::from_id_salt(("form", id)).selected_text(if form.is_empty() { "Form: any".to_string() } else { format!("Form: {form}") }).show_ui(ui, |ui| {
                ui.selectable_value(&mut form, String::new(), "any");
                for f in &forms {
                    ui.selectable_value(&mut form, f.clone(), f);
                }
            }).response.on_hover_text("The form it is in: an attack kept to another form can't be used. Changing takes its action");
            if form != was {
                let r = w.set_form(id, &form);
                done(w, r);
            }
        }
        // breath
        if has(wilds::HOLDING) || has(wilds::CHOKING) {
            ui.label(format!("🫁 {} round{} of air", c.breath, if c.breath == 1 { "" } else { "s" }));
            if ui.button("Breathes").clicked() {
                let r = w.breathe(id);
                done(w, r);
            }
            if has(wilds::HOLDING) && ui.button("Out of breath").on_hover_text("Suffocating now: its Constitution modifier in rounds (1 at least), then 0 hit points").clicked() {
                let r = w.start_choking(id);
                done(w, r);
            }
        } else {
            if ui.button("Holds breath").on_hover_text("1 + its Constitution modifier minutes (30 seconds at least), counted down at the start of its turns; then it suffocates").clicked() {
                let r = w.hold_breath(id);
                done(w, r);
            }
            if ui.button("Suffocating").on_hover_text("Choking, or out of breath: its Constitution modifier in rounds (1 at least), then it drops to 0 hit points").clicked() {
                let r = w.start_choking(id);
                done(w, r);
            }
        }
        if w.effects_on(id).iter().any(|e| e.spell == wilds::FIRE) && ui.button("🔥 Put out the flames").on_hover_text("Its action: a DC 10 Dexterity check ends the alchemist's fire").clicked() {
            let r = w.douse(id);
            done(w, r);
        }
        // its mount
        if c.riding.is_empty() {
            let rank = |s: &str| dnd_core::grapple::size_rank(s);
            let mounts: Vec<(String, String)> = w.campaign.encounter.combatants.iter().filter(|m| m.id != c.id && m.hp > 0 && rank(&m.size) > rank(&c.size) && m.riding.is_empty()).map(|m| (m.id.clone(), m.name.clone())).collect();
            if !mounts.is_empty() {
                let mut pick = None;
                ui.menu_button("Mount…", |ui| {
                    for (mid, name) in &mounts {
                        if ui.button(name).clicked() {
                            pick = Some(mid.clone());
                            ui.close_menu();
                        }
                    }
                })
                .response
                .on_hover_text("Onto a creature within 5 feet, at least one size larger: half its speed. The mount then moves on the rider's turn and can only Dash, Disengage or Dodge");
                if let Some(m) = pick {
                    let r = w.mount(id, &m);
                    done(w, r);
                }
            }
        } else {
            ui.label(format!("🐎 on {} ({} ft left)", name_of(w, &c.riding), w.mount_budget(&c.riding)));
            for (act, label) in [("dash", "Mount: Dash"), ("disengage", "Mount: Disengage"), ("dodge", "Mount: Dodge")] {
                if ui.small_button(label).on_hover_text("The mount's one action on its rider's turn").clicked() {
                    let r = w.mount_acts(id, act);
                    done(w, r);
                }
            }
            if ui.button("Dismount").on_hover_text("Half the rider's speed").clicked() {
                let r = w.dismount(id);
                done(w, r);
            }
        }
    });
}

/// A day's food and water for the whole party.
pub fn fare_menu(ui: &mut egui::Ui, w: &mut World) -> Option<String> {
    let mut picked = None;
    ui.menu_button("🍞 Food and water (party)", |ui| {
        for (label, food, water) in [("Ate and drank", "full", "full"), ("Half rations", "half", "full"), ("No food", "none", "full"), ("Half the water", "full", "half"), ("No water", "full", "none"), ("No food, no water", "none", "none")] {
            if ui.button(label).clicked() {
                picked = Some((food, water));
                ui.close_menu();
            }
        }
    })
    .response
    .on_hover_text("The end of a day for every character. Without water: a level of exhaustion (two for one already exhausted); on half, a DC 15 Constitution save or the same. Without food for more than 3 + Constitution modifier days: a level each day after. A day of eating starts the count again");
    let (food, water) = picked?;
    let ids: Vec<String> = w.campaign.characters.iter().filter(|c| !c.is_dead()).map(|c| c.id.clone()).collect();
    let lines: Vec<String> = ids.iter().filter_map(|id| w.day_of_fare(id, food, water).ok()).collect();
    Some(lines.join(" · "))
}
