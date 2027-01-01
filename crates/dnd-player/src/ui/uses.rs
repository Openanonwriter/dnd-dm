//! The Use button on a limited feature's card: Second Wind heals, Ki buys
//! a Flurry of Blows, Lay on Hands spends points on the chosen target.
//! The table does the rest (see `dnd_core::features`).

use crate::app::PlayerApp;
use crate::client::Cmd;
use crate::theme;
use dnd_core::features::{font_cost, pool_of, use_choices, use_kind_on, use_pool, UseKind};
use dnd_core::sheet::Sheet;

/// Who the chosen target is: its id and name; yourself without one.
fn target(app: &PlayerApp) -> Option<(String, String)> {
    let e = app.encounter.as_ref()?;
    let id = app.targets.first()?;
    e.combatants.iter().find(|c| &c.id == id).map(|c| (c.id.clone(), c.name.clone()))
}

fn send(app: &mut PlayerApp, feature: &str, target: &str, amount: u32, choice: &str) {
    app.act(Cmd::Use { feature: feature.into(), target: target.into(), amount, choice: choice.into() });
}

/// The Use controls for one feature, if it has any.
pub fn use_row(app: &mut PlayerApp, ui: &mut egui::Ui, s: &Sheet, feature: &str) {
    // one that acts like a spell
    if s.features.iter().any(|f| f.name == feature && f.effect.is_some()) {
        return effect_row(app, ui, s, feature);
    }
    match dnd_core::passives::like(s, feature).as_str() {
        "Divine Intervention" => return divine_intervention(app, ui, feature),
        "Fiendish Resilience" => return fiendish_resilience(app, ui),
        "Wild Shape" => return wild_shape(app, ui, s, feature),
        _ => {}
    }
    let Some(kind) = use_kind_on(s, feature) else { return };
    let Some(ch) = app.character.as_ref() else { return };
    let Some((pool, max, cost)) = use_pool(s, feature) else { return };
    // (nothing to run out: always there)
    let left = if cost == 0 { u32::MAX } else { max.saturating_sub(ch.uses.get(&pool).copied().unwrap_or(0)) };
    let me = ch.name.clone();
    let chosen = target(app);
    let like = dnd_core::passives::like(s, feature);
    let all: Vec<(String, String)> = app.encounter.as_ref().map(|e| app.targets.iter().filter_map(|id| e.combatants.iter().find(|c| &c.id == id).map(|c| (c.id.clone(), c.name.clone()))).collect()).unwrap_or_default();
    let mut todo: Option<(String, u32, String)> = None;
    ui.horizontal_wrapped(|ui| {
        let some = left >= cost.max(1) || cost == 0;
        match kind {
            // its own row (wild_shape below)
            UseKind::Shape => {}
            UseKind::Choice if use_choices(&like).len() > 6 => {
                ui.add_enabled_ui(some, |ui| {
                    ui.menu_button(format!("{feature}…"), |ui| {
                        egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                            for (choice, label) in use_choices(&like) {
                                if ui.button(label).clicked() {
                                    todo = Some((String::new(), 0, choice));
                                    ui.close_menu();
                                }
                            }
                        });
                    });
                });
            }
            UseKind::Choice => {
                for (choice, label) in use_choices(&like) {
                    // a slot they still have
                    let free = like != "Primeval Awareness" || choice.parse::<usize>().is_ok_and(|l| s.spell_slots_used.get(l - 1).copied().unwrap_or(0) < s.spell_slots.get(l - 1).copied().unwrap_or(0));
                    if free && ui.add_enabled(some, egui::Button::new(label)).on_disabled_hover_text("Not enough left").clicked() {
                        todo = Some((String::new(), 0, choice));
                    }
                }
            }
            UseKind::Share => {
                let most = 5 * ch.class_level("cleric");
                let who: Vec<(String, String)> = if all.is_empty() { vec![(String::new(), "yourself".to_string())] } else { all.clone() };
                let key = ui.id().with("share");
                let mut points: Vec<u32> = ui.data_mut(|d| d.get_temp::<Vec<u32>>(key)).unwrap_or_default();
                points.resize(who.len(), 0);
                for (i, (_, name)) in who.iter().enumerate() {
                    ui.label(name);
                    ui.add(egui::DragValue::new(&mut points[i]).range(0..=most).suffix(" hp"));
                }
                let sum: u32 = points.iter().sum();
                ui.label(theme::muted(format!("{sum} of {most} · no one above half their hit points · pick targets to share it")).small());
                if ui.add_enabled(some && sum > 0 && sum <= most, theme::primary("Restore")).clicked() {
                    let choice = who.iter().zip(&points).filter(|(_, n)| **n > 0).map(|((id, _), n)| format!("{id}={n}")).collect::<Vec<_>>().join(",");
                    todo = Some((String::new(), 0, choice));
                    points.clear();
                }
                ui.data_mut(|d| d.insert_temp(key, points));
            }
            UseKind::Plain => {
                if ui.add_enabled(some, theme::primary("Use")).on_disabled_hover_text("None left until you rest").clicked() {
                    todo = Some((String::new(), 0, String::new()));
                }
            }
            UseKind::Ally => {
                let other = chosen.as_ref().filter(|(_, n)| *n != me);
                let label = match other {
                    Some((_, n)) if like == "Bardic Inspiration" => format!("Give to {n}"),
                    Some((_, n)) => format!("Use on {n}"),
                    None => "Pick someone as the target".to_string(),
                };
                if ui.add_enabled(some && other.is_some(), theme::primary(&label)).clicked() {
                    todo = other.map(|(id, _)| (id.clone(), 0, String::new()));
                }
            }
            UseKind::Pool => {
                let (id, name) = chosen.clone().unwrap_or_default();
                let who = if name.is_empty() || name == me { "yourself".to_string() } else { name };
                let key = ui.id().with("lay_on_hands");
                let mut n: u32 = ui.data_mut(|d| *d.get_temp_mut_or(key, 5u32));
                ui.add(egui::DragValue::new(&mut n).range(1..=left.max(1)).suffix(" points"));
                ui.data_mut(|d| d.insert_temp(key, n));
                if ui.add_enabled(some, theme::primary(&format!("Heal {who}"))).clicked() {
                    todo = Some((id.clone(), n.min(left), String::new()));
                }
                if ui.add_enabled(left >= 5, egui::Button::new("Cure poison (5)")).on_hover_text("Ends the poisoned condition. A disease is the DM's to end.").clicked() {
                    todo = Some((id, 0, "cure".into()));
                }
            }
            UseKind::Ki => {
                for (choice, label, tip) in [
                    ("flurry", "Flurry of Blows", "After the Attack action: two unarmed strikes as a bonus action"),
                    ("patient", "Patient Defense", "Dodge as a bonus action"),
                    ("dash", "Step: Dash", "Dash as a bonus action"),
                    ("disengage", "Step: Disengage", "Disengage as a bonus action"),
                ] {
                    if ui.add_enabled(some, egui::Button::new(label)).on_hover_text(format!("1 ki: {tip}")).clicked() {
                        todo = Some((String::new(), 0, choice.into()));
                    }
                }
            }
            UseKind::Cleanse => match chosen.clone().filter(|(_, n)| *n != me) {
                Some((id, name)) => {
                    if ui.add_enabled(some, theme::primary(&format!("End a spell on {name}"))).clicked() {
                        todo = Some((id, 0, String::new()));
                    }
                }
                None => {
                    let mine = ch.spell_effects.iter().filter(|e| !e.spell.is_empty()).map(|e| (e.id, e.name.clone())).collect::<Vec<_>>();
                    if mine.is_empty() {
                        ui.label(theme::muted("No spell on you: pick someone as the target").small());
                    }
                    for (id, name) in mine {
                        if ui.add_enabled(some, egui::Button::new(format!("End {name}"))).clicked() {
                            todo = Some((String::new(), 0, id.to_string()));
                        }
                    }
                }
            },
            UseKind::Recover => {
                let class = if feature == "Arcane Recovery" { "wizard" } else { "druid" };
                let most = ch.class_level(class).div_ceil(2);
                let key = ui.id().with("recover");
                let mut picked: Vec<u32> = ui.data_mut(|d| d.get_temp::<Vec<u32>>(key)).unwrap_or_default();
                let spent: Vec<(u32, u32)> = (1..=5u32).map(|l| (l, s.spell_slots_used.get(l as usize - 1).copied().unwrap_or(0))).filter(|(_, n)| *n > 0).collect();
                if spent.is_empty() {
                    ui.label(theme::muted("No spent slots of 5th level or lower").small());
                }
                for (l, n) in spent {
                    let have = picked.iter().filter(|p| **p == l).count() as u32;
                    if ui.add_enabled(have < n && picked.iter().sum::<u32>() + l <= most, egui::Button::new(format!("+ level {l}"))).clicked() {
                        picked.push(l);
                    }
                }
                if !picked.is_empty() {
                    ui.label(format!("{} of {most} levels", picked.iter().sum::<u32>()));
                    if ui.add_enabled(some, theme::primary("Recover")).clicked() {
                        todo = Some((String::new(), 0, picked.iter().map(|l| l.to_string()).collect::<Vec<_>>().join(",")));
                        picked.clear();
                    }
                    if ui.small_button("Clear").clicked() {
                        picked.clear();
                    }
                }
                ui.data_mut(|d| d.insert_temp(key, picked));
            }
            UseKind::Font => {
                ui.label(theme::muted("Slot → points").small());
                for l in 1..=s.spell_slots.len() as u32 {
                    let free = s.spell_slots_used.get(l as usize - 1).copied().unwrap_or(0) < s.spell_slots[l as usize - 1];
                    if free && ui.add_enabled(left < max, egui::Button::new(format!("level {l}"))).on_hover_text(format!("Spend a level {l} slot for {l} sorcery points")).clicked() {
                        todo = Some((String::new(), 0, format!("points:{l}")));
                    }
                }
                ui.label(theme::muted("Points → slot").small());
                for l in 1..=5u32 {
                    let cost = font_cost(l).unwrap_or(99);
                    if ui.add_enabled(left >= cost, egui::Button::new(format!("level {l} ({cost})"))).on_hover_text("A bonus action; the slot lasts until a long rest").clicked() {
                        todo = Some((String::new(), 0, format!("slot:{l}")));
                    }
                }
            }
        }
    });
    if let Some((target, amount, choice)) = todo {
        send(app, feature, &target, amount, &choice);
    }
}

/// Divine Intervention: the player rolls d100; at or under the cleric
/// level, the deity answers. Then 7 days (long rests) before another try,
/// or a long rest after a failed one.
fn divine_intervention(app: &mut PlayerApp, ui: &mut egui::Ui, feature: &str) {
    let Some(ch) = app.character.as_ref() else { return };
    let wait = ch.divine_wait;
    let mut go = false;
    ui.horizontal_wrapped(|ui| {
        go = ui.add_enabled(wait == 0, theme::primary("Call on your deity (d100)")).on_disabled_hover_text("Not yet").clicked();
        if wait > 0 {
            ui.label(theme::muted(format!("again after {wait} long rest{}", if wait == 1 { "" } else { "s" })).small());
        }
    });
    if go {
        send(app, feature, "", 0, "");
    }
}

/// Fiendish Resilience: the damage type resisted, picked when a rest ends.
fn fiendish_resilience(app: &mut PlayerApp, ui: &mut egui::Ui) {
    let Some(ch) = app.character.as_ref() else { return };
    let now = ch.choices.get("Fiendish Resilience").and_then(|v| v.first()).cloned().unwrap_or_default();
    let mut pick = now.clone();
    ui.horizontal_wrapped(|ui| {
        ui.label(theme::muted("Resistance to").small());
        egui::ComboBox::from_id_salt("fiendish_resilience").selected_text(if now.is_empty() { "pick one".to_string() } else { now.clone() }).show_ui(ui, |ui| {
            for t in dnd_core::class_options::DAMAGE_TYPES {
                ui.selectable_value(&mut pick, t.to_string(), t);
            }
        });
        ui.label(theme::muted("changed when a rest ends").small());
    });
    if pick != now {
        app.act(Cmd::Do { action: "resilience".into(), arg: pick });
    }
}

/// Wild Shape: pick a beast your druid level allows (the books you turned
/// on only), and take its shape; or change back.
fn wild_shape(app: &mut PlayerApp, ui: &mut egui::Ui, s: &Sheet, feature: &str) {
    let Some(ch) = app.character.as_ref() else { return };
    let unlimited = ch.class_level("druid") >= 20;
    let left = pool_of(s, feature).map(|(pool, max)| max.saturating_sub(ch.uses.get(&pool).copied().unwrap_or(0))).unwrap_or(0);
    let shapes: Vec<_> = s.beast_shapes.iter().filter(|b| b.book.is_empty() || app.book_on(&b.book)).cloned().collect();
    if shapes.is_empty() {
        ui.label(theme::muted("No beast to become yet: Wild Shape starts at 2nd druid level").small());
        return;
    }
    let key = ui.id().with("wild_shape_pick");
    let mut pick: String = ui.data_mut(|d| d.get_temp::<String>(key)).filter(|p| shapes.iter().any(|b| &b.id == p)).unwrap_or_else(|| shapes[0].id.clone());
    let mut go = None;
    ui.horizontal_wrapped(|ui| {
        let shown = shapes.iter().find(|b| b.id == pick).map(|b| format!("{} (CR {})", b.name, b.cr)).unwrap_or_default();
        egui::ComboBox::from_id_salt("wild_shape").selected_text(shown).height(320.0).show_ui(ui, |ui| {
            for b in &shapes {
                ui.selectable_value(&mut pick, b.id.clone(), format!("{} (CR {})", b.name, b.cr));
            }
        });
        let some = unlimited || left > 0;
        if ui.add_enabled(some, theme::primary("Take this shape")).on_hover_text("An action: a beast you have seen before").on_disabled_hover_text("None left until you rest").clicked() {
            go = Some(pick.clone());
        }
        if s.beast_form.is_some() && ui.button("Change back").on_hover_text("A bonus action: your own shape and hit points").clicked() {
            go = Some("revert".to_string());
        }
    });
    ui.data_mut(|d| d.insert_temp(key, pick));
    if let Some(choice) = go {
        send(app, feature, "", 0, &choice);
    }
}

/// A feature that acts like a spell (`effect`): what it does, and Use. One
/// with an area is put on the map first, as a spell is; one for someone else
/// goes to the chosen target.
fn effect_row(app: &mut PlayerApp, ui: &mut egui::Ui, s: &Sheet, feature: &str) {
    use dnd_core::feature_effects::{as_spell, describe, spell_id};
    let Some(line) = s.features.iter().find(|f| f.name == feature && f.effect.is_some()) else { return };
    let Some(effect) = line.effect.clone() else { return };
    let Some(sp) = as_spell(line, None) else { return };
    let said = describe(&effect);
    if !said.is_empty() {
        ui.label(theme::muted(said).small());
    }
    // set off on its own: a Use button only when it waits for us
    let ready = app.character.as_ref().is_some_and(|c| c.ready.iter().any(|x| x == feature));
    if ready {
        ui.colored_label(theme::ORANGE, "Ready now");
    } else if !effect.when.is_empty() {
        return;
    }
    let left = match (pool_of(s, feature), app.character.as_ref()) {
        (Some((pool, max)), Some(ch)) => Some(max.saturating_sub(ch.uses.get(&pool).copied().unwrap_or(0))),
        _ => None,
    };
    let some = left.is_none_or(|n| n > 0);
    let me = app.my_token();
    let on_map = app.map.as_ref().zip(me.as_ref()).filter(|(m, me)| m.tokens.iter().any(|t| &t.id == *me)).is_some();
    let area = dnd_core::spellfx::area_of(&sp).is_some();
    let for_other = !area && !sp.range.trim().to_lowercase().starts_with("self");
    let chosen = target(app);
    let label = if area && on_map {
        "Aim on the map".to_string()
    } else if for_other {
        match &chosen {
            Some((_, n)) => format!("Use on {n}"),
            None => "Pick a target".to_string(),
        }
    } else {
        "Use".to_string()
    };
    let can = some && (!for_other || chosen.is_some());
    let button = ui.add_enabled(can, theme::primary(&label));
    let button = if some { button } else { button.on_disabled_hover_text("None left until you rest") };
    if !button.clicked() {
        return;
    }
    let targets = app.targets.clone();
    match (area && on_map, me, app.map.as_ref()) {
        (true, Some(me), Some(map)) => {
            app.cast_item.clear();
            app.deed_aim = None;
            app.map_ui.aiming = Some(dnd_mapview::aim::Aiming::new(&sp, 0, &me, map, targets.first().map(String::as_str)));
            app.tab = crate::app::Tab::Party;
        }
        _ => {
            let mode = app.mode;
            app.act(Cmd::Cast { spell: spell_id(feature), slot: 0, targets, mode, aim: None, item: String::new(), opts: Default::default() });
        }
    }
}
