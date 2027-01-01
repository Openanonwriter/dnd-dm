//! Spells: the Spells tab of the sheet (slots, prepare, cast, learn) and
//! the spell section of the character builder.

use crate::app::PlayerApp;
use crate::client::Cmd;
use crate::theme::{self, section};
use crate::ui::bonus;
use dnd_core::play;
use dnd_core::{Character, Library, Sheet, Spell};

fn level_name(l: u32) -> String {
    if l == 0 {
        "Cantrips".into()
    } else {
        format!("Level {l}")
    }
}

/// "1 action · 60 feet · V, S · concentration"
fn facts(s: &Spell) -> String {
    let mut v: Vec<String> = Vec::new();
    for p in [&s.casting_time, &s.range, &s.components, &s.duration] {
        if !p.is_empty() {
            v.push(p.clone());
        }
    }
    if s.ritual {
        v.push("ritual".into());
    }
    v.join(" · ")
}

/// What the spell does in numbers, for the row under its name.
fn effect(s: &Spell) -> String {
    let mut v: Vec<String> = Vec::new();
    if s.attack {
        v.push("spell attack".into());
    }
    if !s.save.is_empty() {
        v.push(format!("{} save{}", s.save.to_uppercase(), if s.save_half { " for half" } else { "" }));
    }
    if !s.damage.is_empty() {
        v.push(format!("{} {}", s.damage, s.damage_type));
    }
    if !s.heal.is_empty() {
        v.push(format!("heals {}", s.heal.replace("mod", "your modifier")));
    }
    if s.concentration {
        v.push("concentration".into());
    }
    v.join(" · ")
}

fn details(ui: &mut egui::Ui, s: &Spell) {
    ui.label(theme::muted(format!("{}{}", if s.school.is_empty() { String::new() } else { format!("{} · ", s.school) }, facts(s))).small());
    ui.horizontal_wrapped(|ui| {
        if s.level == 0 {
            dnd_mapview::help::label_term(ui, theme::muted("cantrip").small(), "cantrip");
        }
        if s.concentration {
            dnd_mapview::help::label_term(ui, theme::muted("concentration").small(), "concentration");
        }
        if s.ritual {
            dnd_mapview::help::label_term(ui, theme::muted("ritual").small(), "ritual");
        }
        dnd_mapview::help::label_term(ui, theme::muted("components").small(), "components");
        if !s.higher_levels.is_empty() {
            dnd_mapview::help::label_term(ui, theme::muted("upcasting").small(), "upcast");
        }
    });
    ui.label(&s.description);
    if !s.higher_levels.is_empty() {
        ui.label(theme::muted(format!("Higher levels: {}", s.higher_levels)).small());
    }
}

/// The name and short line of a spell card, tapped: shows or hides its
/// description. Answers offline too, when the sheet is read-only.
fn name_tapped(ui: &mut egui::Ui, rect: egui::Rect, salt: impl std::hash::Hash) -> bool {
    // from the card's left edge to where its buttons start
    let rect = rect.expand2(egui::vec2(6.0, 4.0));
    let r = ui.interact(rect, ui.id().with(salt), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    dnd_mapview::help::tapped(ui, &r)
}

/// Spell slots of this level still unspent (pact slots count at their level).
fn slots_left(sheet: &Sheet, ch: &Character, level: u32) -> u32 {
    let i = level as usize - 1;
    let mut n = sheet.spell_slots.get(i).copied().unwrap_or(0).saturating_sub(ch.spells.slots_used.get(i).copied().unwrap_or(0));
    if let Some((count, l)) = sheet.pact_slots {
        if l == level {
            n += count.saturating_sub(ch.spells.pact_slots_used);
        }
    }
    n
}

/// "Concentrating on Bless" with a button to stop: allowed at any time, also
/// when it isn't our turn. Nothing while we don't concentrate.
pub fn concentration_row(app: &mut PlayerApp, ui: &mut egui::Ui) {
    // in a fight the map knows best: our copy of the sheet waits while edits
    // are on their way
    let held = match (&app.map, app.my_token()) {
        (Some(m), Some(_)) => m.concentrating.clone(),
        _ => app.character.as_ref().filter(|c| c.conditions.iter().any(|x| x == "concentrating")).map(|_| String::new()),
    };
    let Some(spell) = held else { return };
    let mut lose = false;
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new(if spell.is_empty() { "Concentrating".to_string() } else { format!("Concentrating on {spell}") }).small().strong());
        dnd_mapview::help::term(ui, "concentration");
        lose = ui.add_enabled(app.online, egui::Button::new("Drop concentration")).on_hover_text("The spell ends. You can do this at any time, also when it isn't your turn").clicked();
    });
    if lose {
        app.act(Cmd::Do { action: "drop_concentration".into(), arg: String::new() });
    }
}

/// Normal / advantage / disadvantage for the next d20.
pub fn mode_row(app: &mut PlayerApp, ui: &mut egui::Ui) {
    use dnd_core::play::RollMode::*;
    ui.horizontal(|ui| {
        ui.label(theme::muted("Next d20"));
        dnd_mapview::help::term(ui, "roll_mode");
        let modes = [Normal, Advantage, Disadvantage];
        let at = modes.iter().position(|m| *m == app.mode).unwrap_or(0);
        if let Some(i) = theme::segmented(ui, &["Normal", "Advantage", "Disadv."], at) {
            app.mode = modes[i];
        }
    });
}

/// Pick who an attack or spell is aimed at, from the combatants in view:
/// foes first and nearest first, then friends, then whoever is down.
/// `with_self` adds the character itself (spells can be cast on yourself).
pub fn target_row(app: &mut PlayerApp, ui: &mut egui::Ui, with_self: bool) {
    let Some(enc) = &app.encounter else { return };
    if enc.combatants.is_empty() {
        return;
    }
    let me = app.my_token();
    let down_ids: Vec<String> = app.map.as_ref().map(|m| m.tokens.iter().filter(|t| t.down).map(|t| t.id.clone()).collect()).unwrap_or_default();
    let feet = |id: &String| -> Option<u32> {
        let m = me.as_ref()?;
        if m == id {
            return None;
        }
        app.map.as_ref()?.distance_ft(m, id)
    };
    // (id, name, is a player character, feet away, down)
    let mut list: Vec<(String, String, bool, Option<u32>, bool)> = enc
        .combatants
        .iter()
        .filter(|c| with_self || Some(&c.id) != me.as_ref())
        .map(|c| {
            let down = c.hp.map(|h| h <= 0).unwrap_or(false) || c.conditions.iter().any(|x| x == "dead" || x == "unconscious") || down_ids.contains(&c.id);
            (c.id.clone(), c.name.clone(), c.is_pc, feet(&c.id), down)
        })
        .collect();
    list.sort_by_key(|(id, _, pc, d, down)| (*down, *pc && Some(id) != me.as_ref(), Some(id) == me.as_ref(), d.unwrap_or(u32::MAX)));
    // a target that left or went down is no longer aimed at
    app.targets.retain(|t| list.iter().any(|c| &c.0 == t && !c.4));
    ui.horizontal_wrapped(|ui| {
        ui.label(theme::muted("Target"));
        dnd_mapview::help::term(ui, "target");
        for (id, name, pc, d, down) in &list {
            let on = app.targets.contains(id);
            let label = match (down, d) {
                (true, _) => format!("{name} · down"),
                (false, Some(d)) => format!("{name} · {d} ft"),
                (false, None) if Some(id) == me.as_ref() => format!("{name} (you)"),
                (false, None) => name.clone(),
            };
            // cover from walls or someone in the way
            let label = match app.tactics.cover.iter().find(|(c, _)| c == id) {
                Some((_, k)) if !*down => format!("{label} · {k}"),
                _ => label,
            };
            let text = egui::RichText::new(label).color(if on { egui::Color32::WHITE } else if *down { theme::MUTED } else if *pc { theme::PC_BLUE } else { theme::TEXT });
            if theme::chip(ui, on, text).clicked() {
                if on {
                    app.targets.retain(|t| t != id);
                } else {
                    app.targets.push(id.clone());
                }
            }
        }
    });
}

// ------------------------------------------------------------------ sheet tab

pub fn tab(app: &mut PlayerApp, ui: &mut egui::Ui) {
    let Some(s) = app.sheet.clone() else { return };
    if s.spellcasting.is_empty() && s.spells_granted.is_empty() {
        ui.label(theme::muted("No spellcasting on this character."));
        return;
    }
    // the casting numbers in a line: the room goes to the spells
    for sc in &s.spellcasting {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            ui.label(theme::muted(format!("{} ({})", sc.class_name, sc.ability.to_uppercase())).small());
            ui.label(theme::muted("· attack").small());
            ui.label(egui::RichText::new(bonus(sc.attack_bonus)).strong().color(theme::ORANGE));
            dnd_mapview::help::term(ui, "Attack");
            ui.label(theme::muted("· save DC").small());
            ui.label(egui::RichText::new(sc.save_dc.to_string()).strong().color(theme::ORANGE));
            dnd_mapview::help::term(ui, "Save DC");
            if let Some(p) = sc.prepared_max {
                ui.label(theme::muted("· prepare").small());
                ui.label(egui::RichText::new(p.to_string()).strong().color(theme::ORANGE));
                dnd_mapview::help::term(ui, "Prepare");
            }
        });
    }
    // spells from feats and traits that cast with an ability of their own (Fey Touched)
    for g in &s.granted_casting {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            ui.label(theme::muted(format!("{} ({})", g.source, g.ability.to_uppercase())).small());
            ui.label(theme::muted("· attack").small());
            ui.label(egui::RichText::new(bonus(g.attack_bonus)).strong().color(theme::ORANGE));
            ui.label(theme::muted("· save DC").small());
            ui.label(egui::RichText::new(g.save_dc.to_string()).strong().color(theme::ORANGE));
        });
    }
    concentration_row(app, ui);
    slots(app, ui, &s);
    match app.builder_lib.take() {
        Some(lib) => {
            book(app, ui, &s, &lib);
            app.builder_lib = Some(lib);
        }
        None => {
            ui.label(theme::muted("The spell list arrives from the DM the first time this device connects."));
        }
    }
}

fn slots(app: &mut PlayerApp, ui: &mut egui::Ui, s: &Sheet) {
    let Some(ch) = app.character.as_mut() else { return };
    if s.spell_slots.iter().all(|n| *n == 0) && s.pact_slots.is_none() {
        return;
    }
    section(ui, "Spell slots");
    // a slot given back by hand: the DM's server does it (`PlayerApp::mark`)
    let mut back: Option<String> = None;
    ch.spells.slots_used.resize(9, 0);
    for (i, n) in s.spell_slots.iter().enumerate() {
        if *n == 0 {
            continue;
        }
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(format!("L{}", i + 1)).strong());
            for k in 0..*n {
                let used = k < ch.spells.slots_used[i];
                let txt = if used { "○" } else { "⏺" };
                if ui.add(egui::Button::new(egui::RichText::new(txt).size(22.0).color(if used { theme::MUTED } else { theme::ORANGE })).frame(false)).clicked() {
                    if used {
                        back = Some((i + 1).to_string());
                    } else {
                        ch.spells.slots_used[i] = k + 1;
                    }
                }
            }
        });
    }
    if let Some((n, l)) = s.pact_slots {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(format!("Pact L{l}")).strong());
            for k in 0..n {
                let used = k < ch.spells.pact_slots_used;
                if ui.add(egui::Button::new(egui::RichText::new(if used { "○" } else { "⏺" }).size(22.0).color(if used { theme::MUTED } else { theme::ORANGE })).frame(false)).clicked() {
                    if used {
                        back = Some("pact".into());
                    } else {
                        ch.spells.pact_slots_used = k + 1;
                    }
                }
            }
        });
    }
    ui.label(theme::muted("Casting spends a slot by itself. Tap a slot to fix it by hand: a spent one comes back one at a time, and your DM is told.").small());
    if let Some(arg) = back {
        app.mark("slot_back", arg);
    }
}

fn book(app: &mut PlayerApp, ui: &mut egui::Ui, s: &Sheet, lib: &Library) {
    let Some(ch) = app.character.clone() else { return };
    let live = app.game_live() || ch.locked;
    mode_row(app, ui);
    target_row(app, ui, true);

    let prepares = s.spellcasting.iter().any(|b| b.prepared_max.is_some());
    let prepared_max: i32 = s.spellcasting.iter().filter_map(|b| b.prepared_max).sum();
    let prepared_now = ch.spells.prepared.iter().filter(|p| lib.spells.get(*p).map(|x| x.level > 0).unwrap_or(true)).count() as i32;
    let mut available: Vec<&Spell> = play::spells_available(lib, &ch, s).iter().filter_map(|id| lib.spells.get(id)).collect();
    available.sort_by(|a, b| a.level.cmp(&b.level).then(a.name.cmp(&b.name)));
    if available.is_empty() {
        ui.add_space(6.0);
        ui.label(theme::muted("No spells yet. Choose some below."));
    }
    let mut cast: Option<(String, u32)> = None;
    // the feature whose use pays for it, instead of a slot
    let mut cast_with = String::new();
    let mut toggle: Option<String> = None;
    let mut forget: Option<String> = None;
    let mut last_level = u32::MAX;
    for sp in &available {
        if sp.level != last_level {
            last_level = sp.level;
            let title = if sp.level == 0 {
                "Cantrips".to_string()
            } else {
                format!("Level {} · {} slot(s) left", sp.level, slots_left(s, &ch, sp.level))
            };
            section(ui, &title);
            if sp.level == 1 && prepares {
                let col = if prepared_now > prepared_max { theme::BAD } else { theme::MUTED };
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new(format!("Prepared {prepared_now} of {prepared_max}. Tick the spells you have ready today.")).small().color(col));
                    dnd_mapview::help::term(ui, "prepared");
                });
            }
        }
        let is_prepared = ch.spells.prepared.contains(&sp.id);
        // granted by a feature (domain, oath, circle, racial magic): always ready
        let granted = s.spells_granted.contains(&sp.id);
        let ready = sp.level == 0 || !prepares || is_prepared || granted;
        let open = app.ui_state.spell_open == sp.id;
        let card = theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                if granted && sp.level > 0 {
                    ui.label(theme::accent("always").small());
                    dnd_mapview::help::term(ui, "always_prepared");
                } else if sp.level > 0 && prepares {
                    let mut p = is_prepared;
                    if ui.add_enabled(is_prepared || prepared_now < prepared_max, egui::Checkbox::new(&mut p, "")).changed() {
                        toggle = Some(sp.id.clone());
                    }
                }
                let room = theme::Room::new(ui, ("spell", &sp.id));
                let head = ui.vertical(|ui| {
                    room.limit(ui);
                    let name = egui::RichText::new(&sp.name).size(16.0);
                    ui.label(if ready { name.strong() } else { name.color(theme::MUTED) });
                    let e = effect(sp);
                    ui.add(egui::Label::new(theme::muted(if e.is_empty() { facts(sp) } else { e }).small()));
                    // a costly material component, and whether they carry it
                    if let Some((line, have)) = dnd_core::components::need_line(&ch, lib, sp) {
                        ui.add(egui::Label::new(egui::RichText::new(line).small().color(if have { theme::MUTED } else { theme::BAD })).wrap());
                    }
                });
                if name_tapped(ui, head.response.rect, ("spell_head", &sp.id)) {
                    app.ui_state.spell_open = if open { String::new() } else { sp.id.clone() };
                    if !open {
                        crate::ui::reveal_next(ui, egui::Id::new(("spell_card", &sp.id)));
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if sp.level > 0 && s.at_will.contains(&sp.id) {
                        // an invocation's spell: at will, no slot
                        if ui.add(theme::primary("Cast at will")).on_hover_text("An invocation lets you cast it without a slot").clicked() {
                            cast = Some((sp.id.clone(), 0));
                        }
                    } else if s.arcanum.contains(&sp.id) {
                        // a Mystic Arcanum: once between long rests, no slot
                        let left = ch.uses.get(&dnd_core::play::arcanum_key(&sp.id)).copied().unwrap_or(0) == 0;
                        if ui.add_enabled(left, theme::primary("Cast arcanum")).on_hover_text("Mystic Arcanum: once, with no slot").on_disabled_hover_text("Cast already: back after a long rest").clicked() {
                            cast = Some((sp.id.clone(), 0));
                        }
                    } else if sp.level == 0 {
                        if ui.add(theme::primary("Cast")).clicked() {
                            cast = Some((sp.id.clone(), 0));
                        }
                    } else if ready || sp.ritual {
                        // a feature's own casting of it: no slot
                        let own = dnd_core::class_options::granted_casts(s, sp);
                        let uses = |f: &str| dnd_core::features::pool_of(s, f).map(|(pool, max)| max.saturating_sub(ch.uses.get(&pool).copied().unwrap_or(0))).unwrap_or(0);
                        let own_left = own.iter().any(|g| uses(&g.feature) > 0);
                        let lowest = (sp.level..=9).find(|l| slots_left(s, &ch, *l) > 0);
                        // spent ones give way to the slots, when there are any
                        for g in own.iter().filter(|g| uses(&g.feature) > 0 || lowest.is_none()) {
                            let left = uses(&g.feature);
                            let at = if g.level > sp.level { format!(" L{}", g.level) } else { String::new() };
                            let b = ui.add_enabled(left > 0, theme::primary(&format!("No slot{at} ({left})")));
                            if b.on_hover_text(format!("Cast it with {}: no slot", g.feature)).on_disabled_hover_text(format!("No {} left until you rest", g.feature)).clicked() {
                                cast = Some((sp.id.clone(), g.level));
                                cast_with = g.feature.clone();
                            }
                        }
                        // the slot levels go in the menu while the feature pays
                        let higher: Vec<u32> = (sp.level..=9).filter(|l| (own_left || Some(*l) != lowest) && slots_left(s, &ch, *l) > 0).collect();
                        if !higher.is_empty() || sp.ritual {
                            ui.menu_button("⬆", |ui| {
                                for l in &higher {
                                    if ui.button(format!("Level {l} slot ({} left)", slots_left(s, &ch, *l))).clicked() {
                                        cast = Some((sp.id.clone(), *l));
                                        ui.close_menu();
                                    }
                                }
                                if sp.ritual && ui.button("As a ritual (no slot, 10 minutes)").clicked() {
                                    cast = Some((sp.id.clone(), 0));
                                    ui.close_menu();
                                }
                            });
                        }
                        // while the feature's own button is there, that one is enough
                        if ready && !own_left && (lowest.is_some() || own.is_empty()) {
                            let label = match lowest {
                                Some(l) if l > sp.level => format!("Cast L{l}"),
                                _ => "Cast".to_string(),
                            };
                            if ui.add_enabled(lowest.is_some(), theme::primary(&label)).on_disabled_hover_text("No spell slot left").clicked() {
                                cast = lowest.map(|l| (sp.id.clone(), l));
                            }
                        }
                    }
                    room.note(ui);
                });
            });
            if open {
                ui.separator();
                if app.online {
                    metamagic_row(app, ui, s, sp, None);
                }
                details(ui, sp);
                let chosen = ch.spells.known.contains(&sp.id);
                if chosen && !live && ui.button("Forget this spell").on_hover_text("Between games you may swap the spells you chose").clicked() {
                    forget = Some(sp.id.clone());
                }
            }
        });
        crate::ui::reveal_if_asked(ui, egui::Id::new(("spell_card", &sp.id)), card.response.rect);
    }
    // spells the sheet lists that this app has no text for (DM-only content)
    for id in ch.spells.known.iter().filter(|id| !lib.spells.contains_key(*id)) {
        ui.label(theme::muted(format!("{} (ask the DM what it does)", id.replace('_', " "))));
    }

    if let Some(id) = toggle {
        if let Some(c) = app.character.as_mut() {
            if c.spells.prepared.contains(&id) {
                c.spells.prepared.retain(|p| p != &id);
            } else {
                c.spells.prepared.push(id);
            }
        }
    }
    // which feature pays for it, if one does
    if let Some((spell, _)) = &cast {
        if app.cast_opts.0 != *spell {
            app.cast_opts = (spell.clone(), Default::default());
        }
        app.cast_opts.1.feature = cast_with;
    }
    // what calls creatures: which ones, before it is cast
    if let Some((spell, slot)) = cast.clone().filter(|_| app.online) {
        if let Some(s) = lib.spells.get(&spell).filter(|s| dnd_core::calling::may_call(s)) {
            let name = s.name.clone();
            return crate::ui::calls::ask(app, spell, slot, String::new(), name);
        }
    }
    if let Some((spell, slot)) = cast {
        app.deed_aim = None;
        let (targets, mode) = (app.targets.clone(), app.mode);
        // one with an area is put on the map first, when we are on it
        let me = app.my_token();
        let on_map = app.map.as_ref().zip(me.as_ref()).filter(|(m, me)| m.tokens.iter().any(|t| &t.id == *me));
        match (lib.spells.get(&spell).filter(|s| dnd_core::spellfx::aimed(s)), on_map, app.online) {
            (Some(sp), Some((map, me)), true) => {
                app.cast_item.clear();
                app.map_ui.aiming = Some(dnd_mapview::aim::Aiming::new(sp, slot, me, map, targets.first().map(String::as_str)));
                app.tab = crate::app::Tab::Party;
            }
            _ => {
                let opts = take_opts(app, &spell);
                app.act(Cmd::Cast { spell, slot, targets, mode, aim: None, item: String::new(), opts })
            }
        }
    }
    if let Some(id) = forget {
        let known: Vec<String> = ch.spells.known.iter().filter(|k| *k != &id).cloned().collect();
        app.act(Cmd::ChooseSpells(known));
    }

    // ---- beyond the rules, when the DM allows it
    let free = app.seat.as_ref().map(|x| x.allow_rule_breaks).unwrap_or(false) || ch.allow_rule_breaks;
    if free {
        let (_, _, normal) = play::spell_picks(lib, &ch, s);
        let mut extra: Vec<&Spell> = lib
            .spells
            .values()
            .filter(|sp| !sp.hidden && !ch.spells.known.contains(&sp.id) && !normal.contains(&sp.id) && !s.spells_granted.contains(&sp.id))
            .filter(|sp| s.spellcasting.iter().any(|b| play::on_list(lib, b, sp) && (sp.level == 0 || b.spell_limit.is_some())))
            .collect();
        extra.sort_by(|a, b| a.level.cmp(&b.level).then(a.name.cmp(&b.name)));
        if !extra.is_empty() {
            let mut learn: Option<String> = None;
            egui::CollapsingHeader::new(egui::RichText::new(format!("More spells your DM allows ({})", extra.len())).color(theme::BAD)).id_salt("dm_allowed_spells").show(ui, |ui| {
                ui.label(theme::muted("Your character doesn't qualify for these yet (too high a level, or no picks left), but your DM lets you take them.").small());
                for sp in extra {
                    ui.horizontal_wrapped(|ui| {
                        let r = ui.add(theme::big_button("Learn"));
                        theme::red_outline(ui, r.rect);
                        if r.clicked() {
                            learn = Some(sp.id.clone());
                        }
                        ui.label(egui::RichText::new(format!("{} · {}", sp.name, level_name(sp.level))).size(15.0));
                    });
                }
            });
            if let Some(id) = learn {
                let mut known = ch.spells.known.clone();
                known.push(id);
                app.act(Cmd::ChooseSpells(known));
            }
        }
    }

    // ---- learn
    let (cantrips_left, spells_left, options) = play::spell_picks(lib, &ch, s);
    if cantrips_left > 0 || spells_left > 0 {
        let mut what: Vec<String> = Vec::new();
        if cantrips_left > 0 {
            what.push(format!("{cantrips_left} cantrip(s)"));
        }
        if spells_left > 0 {
            what.push(format!("{spells_left} spell(s)"));
        }
        section(ui, &format!("Learn {}", what.join(" and ")));
        let mut list: Vec<&Spell> = options.iter().filter_map(|id| lib.spells.get(id)).collect();
        list.sort_by(|a, b| a.level.cmp(&b.level).then(a.name.cmp(&b.name)));
        let mut learn: Option<String> = None;
        for sp in list {
            let open = app.ui_state.spell_open == sp.id;
            let card = theme::card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let room = theme::Room::new(ui, ("learn", &sp.id));
                    let head = ui.vertical(|ui| {
                        room.limit(ui);
                        ui.label(egui::RichText::new(&sp.name).size(16.0));
                        let e = effect(sp);
                        ui.add(egui::Label::new(theme::muted(format!("{}{}", level_name(sp.level), if e.is_empty() { String::new() } else { format!(" · {e}") })).small()));
                    });
                    if name_tapped(ui, head.response.rect, ("learn_head", &sp.id)) {
                        app.ui_state.spell_open = if open { String::new() } else { sp.id.clone() };
                        if !open {
                            crate::ui::reveal_next(ui, egui::Id::new(("spell_card", &sp.id)));
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add(theme::big_button("Learn")).clicked() {
                            learn = Some(sp.id.clone());
                        }
                        room.note(ui);
                    });
                });
                if open {
                    ui.separator();
                    details(ui, sp);
                }
            });
            crate::ui::reveal_if_asked(ui, egui::Id::new(("spell_card", &sp.id)), card.response.rect);
        }
        if let Some(id) = learn {
            let mut known = ch.spells.known.clone();
            known.push(id);
            app.act(Cmd::ChooseSpells(known));
        }
    }
}

// ------------------------------------------------------------------ builder

/// The spell part of the character builder. Keeps `draft.spells` legal for
/// the class it has now and returns what is still open to choose.
/// The spells the race and features give, for the character builder: the
/// ones given outright (with what gives them), and a pick for each feature
/// that lets the player choose ("one wizard cantrip of your choice"), kept
/// in `draft.choices` under the feature's name. Returns the picks still open.
pub fn feature_section(ui: &mut egui::Ui, lib: &Library, draft: &mut Character, sheet: &Sheet, open: &mut String) -> Vec<String> {
    let given: Vec<(&str, &str, &Spell)> = sheet
        .features
        .iter()
        .flat_map(|f| f.spells.iter().filter_map(|id| lib.spells.get(id).filter(|s| !s.hidden)).map(move |s| (f.source.as_str(), f.name.as_str(), s)))
        .collect();
    let picks: Vec<_> = sheet.features.iter().filter(|f| f.options.is_empty() && f.spell_choice.is_some()).collect();
    // race magic that comes later (tiefling: hellish rebuke at level 3)
    let level = draft.total_level();
    let later: Vec<(u32, &Spell)> = lib
        .species
        .get(&draft.species)
        .map(|sp| sp.traits.iter().filter(|t| t.level > level).flat_map(|t| t.spells.iter().filter_map(|id| lib.spells.get(id).filter(|s| !s.hidden)).map(move |s| (t.level, s))).collect())
        .unwrap_or_default();
    if given.is_empty() && picks.is_empty() && later.is_empty() {
        return Vec::new();
    }
    theme::section(ui, "Spells from your race and features");
    ui.label(theme::muted("Always ready, and they don't count against the spells your class lets you learn or prepare.").small());
    let mut still = Vec::new();
    if !given.is_empty() || !later.is_empty() {
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            for (source, feature, s) in &given {
                let label = if s.level > 0 { format!("{} · L{}", s.name, s.level) } else { format!("{} · cantrip", s.name) };
                let r = ui.add(egui::Button::new(egui::RichText::new(label).size(15.0)).selected(*open == s.id));
                if r.clicked() {
                    *open = if *open == s.id { String::new() } else { s.id.clone() };
                }
                ui.label(theme::muted(format!("from {source}: {feature}")).small());
            }
            for (at, s) in &later {
                ui.label(theme::muted(format!("{} · L{}: from character level {at}", s.name, s.level)).small());
            }
            if let Some((_, _, s)) = given.iter().find(|(_, _, s)| s.id == *open) {
                spell_card(ui, s);
            }
        });
    }
    for f in picks {
        let Some(sc) = &f.spell_choice else { continue };
        let options = dnd_core::builder::spell_choice_options(lib, sc);
        let mut picked: Vec<String> = draft.choices.get(&f.name).cloned().unwrap_or_default();
        picked.retain(|id| options.iter().any(|o| &o.id == id));
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            let n = picked.len();
            ui.label(egui::RichText::new(format!("{} · {}: choose {}  {n} of {}", f.source, f.name, sc.describe(), sc.count)).strong().color(if n as u32 == sc.count { theme::GOOD } else { theme::ORANGE }));
            if !f.description.is_empty() {
                ui.label(theme::muted(&f.description).small());
            }
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().button_padding = egui::vec2(10.0, 7.0);
                for s in &options {
                    let on = picked.contains(&s.id);
                    // a spell the character already has from elsewhere would be a wasted pick
                    let have = !on && (sheet.spells_granted.contains(&s.id) || draft.spells.known.contains(&s.id));
                    let text = egui::RichText::new(&s.name).size(15.0).color(if on { egui::Color32::BLACK } else { theme::TEXT });
                    let r = ui.add_enabled(!have, egui::Button::new(text).fill(if on { theme::ORANGE } else { theme::CARD }));
                    if r.clicked() {
                        if on {
                            picked.retain(|x| x != &s.id);
                        } else if (picked.len() as u32) < sc.count {
                            picked.push(s.id.clone());
                        } else if sc.count == 1 {
                            // one pick: tapping another swaps it
                            picked = vec![s.id.clone()];
                        }
                        *open = s.id.clone();
                    }
                }
            });
            if let Some(s) = options.iter().find(|s| s.id == *open) {
                spell_card(ui, s);
            }
        });
        if (picked.len() as u32) < sc.count {
            still.push(format!("{} ({} more spell)", f.name, sc.count - picked.len() as u32));
        }
        if picked.is_empty() {
            draft.choices.remove(&f.name);
        } else {
            draft.choices.insert(f.name.clone(), picked);
        }
    }
    still
}

/// A spell's name, numbers and text, in a card of its own.
fn spell_card(ui: &mut egui::Ui, s: &Spell) {
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(egui::RichText::new(&s.name).strong());
        let e = effect(s);
        if !e.is_empty() {
            ui.label(theme::accent(e).small());
        }
        details(ui, s);
    });
}

/// More spells to choose from than this, and the builder shows a search box
/// and folds each spell level away until it is opened.
const LONG_SPELL_LIST: usize = 30;

/// One list of the builder's spells (cantrips, spellbook, prepared): its
/// count and what is picked, then the spells by level. In a long list each
/// level folds open on its own; a tapped spell's description opens right
/// under its level's buttons and scrolls into view, so it is never a long
/// way down from the button. `needle` (lowercase) keeps only matching names.
#[allow(clippy::too_many_arguments)]
fn spell_group(ui: &mut egui::Ui, title: &str, hint: &str, list: &[&Spell], chosen: &mut Vec<String>, count: usize, max: usize, open: &mut String, needle: &str) {
    ui.label(egui::RichText::new(format!("{title}  {count} of {max}")).strong().color(if count == max { theme::GOOD } else { theme::ORANGE }));
    if !hint.is_empty() {
        ui.label(theme::muted(hint).small());
    }
    // what is picked, by name, so it shows without opening every level
    let picked: Vec<&str> = list.iter().filter(|s| chosen.contains(&s.id)).map(|s| s.name.as_str()).collect();
    if !picked.is_empty() && list.len() > LONG_SPELL_LIST {
        ui.label(theme::accent(format!("Picked: {}", picked.join(", "))).small());
    }
    let shown: Vec<&Spell> = list.iter().copied().filter(|s| needle.is_empty() || s.name.to_lowercase().contains(needle)).collect();
    if shown.is_empty() {
        ui.label(theme::muted("No spell here matches the search.").small());
        ui.add_space(6.0);
        return;
    }
    let mut levels: Vec<u32> = shown.iter().map(|s| s.level).collect();
    levels.dedup();
    let fold = list.len() > LONG_SPELL_LIST && levels.len() > 1;
    let scroll_id = egui::Id::new("builder_spell_scroll");
    for level in levels {
        let here: Vec<&Spell> = shown.iter().copied().filter(|s| s.level == level).collect();
        let body = |ui: &mut egui::Ui, open: &mut String, chosen: &mut Vec<String>| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().button_padding = egui::vec2(10.0, 7.0);
                for s in &here {
                    let on = chosen.contains(&s.id);
                    let label = if s.level > 0 && !fold { format!("{} · L{}", s.name, s.level) } else { s.name.clone() };
                    let text = egui::RichText::new(label).size(15.0).color(if on { egui::Color32::BLACK } else { theme::TEXT });
                    let fill = if on { theme::ORANGE } else if *open == s.id { theme::CARD_HI } else { theme::CARD };
                    let mut b = egui::Button::new(text).fill(fill);
                    if *open == s.id && !on {
                        b = b.stroke(egui::Stroke::new(1.5_f32, theme::ORANGE));
                    }
                    if ui.add(b).clicked() {
                        if on {
                            chosen.retain(|x| x != &s.id);
                        } else if count < max {
                            chosen.push(s.id.clone());
                        }
                        *open = s.id.clone();
                        ui.ctx().data_mut(|d| d.insert_temp(scroll_id, s.id.clone()));
                    }
                }
            });
            // the description of the tapped spell, under its own level
            if let Some(s) = here.iter().find(|s| &s.id == open) {
                let r = theme::card().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(&s.name).strong());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("✕").on_hover_text("Hide the description").clicked() {
                                open.clear();
                            }
                        });
                    });
                    let e = effect(s);
                    if !e.is_empty() {
                        ui.label(theme::accent(e).small());
                    }
                    details(ui, s);
                });
                // just tapped: bring the description into view, wherever the list moved
                if ui.ctx().data(|d| d.get_temp::<String>(scroll_id)).as_deref() == Some(s.id.as_str()) {
                    r.response.scroll_to_me(None);
                    ui.ctx().data_mut(|d| d.remove_temp::<String>(scroll_id));
                }
            }
        };
        if fold {
            let n = here.iter().filter(|s| chosen.contains(&s.id)).count();
            let head = if n > 0 { format!("{}  ·  {} spells  ·  {n} picked", level_name(level), here.len()) } else { format!("{}  ·  {} spells", level_name(level), here.len()) };
            let mut h = egui::CollapsingHeader::new(egui::RichText::new(head).size(15.0).color(if n > 0 { theme::ORANGE } else { theme::TEXT })).id_salt(("spell_level", title, level));
            // a search keeps every level open; a spell just tapped opens its own
            let tapped: Option<String> = ui.ctx().data(|d| d.get_temp(scroll_id));
            if !needle.is_empty() || here.iter().any(|s| Some(&s.id) == tapped.as_ref()) {
                h = h.open(Some(true));
            }
            h.show(ui, |ui| body(ui, open, chosen));
        } else {
            body(ui, open, chosen);
        }
    }
    ui.add_space(6.0);
}

pub fn builder_section(ui: &mut egui::Ui, lib: &Library, draft: &mut Character, sheet: &Sheet, open: &mut String, free: bool) -> Vec<String> {
    if sheet.spellcasting.is_empty() {
        draft.spells.known.clear();
        draft.spells.prepared.clear();
        return Vec::new();
    }
    let allowed = |s: &Spell| sheet.spellcasting.iter().any(|b| play::on_list(lib, b, s) && (s.level == 0 || (b.spell_limit.is_some() && s.level <= b.max_spell_level)));
    // on the class list but too high a level: locked unless the DM allows rule breaks
    let learnable = |s: &Spell| sheet.spellcasting.iter().any(|b| play::on_list(lib, b, s) && (s.level == 0 || b.spell_limit.is_some()));
    draft.spells.known.retain(|id| lib.spells.get(id).map(|s| !s.hidden && (allowed(s) || (free && learnable(s)))).unwrap_or(false));
    let cantrip_max: usize = sheet.spellcasting.iter().map(|b| b.cantrips_known as usize).sum();
    let spell_max: usize = sheet.spellcasting.iter().filter_map(|b| b.spell_limit).sum::<u32>() as usize;
    let prepared_max: usize = sheet.spellcasting.iter().filter_map(|b| b.prepared_max).sum::<i32>().max(0) as usize;
    let book = sheet.spellcasting.iter().any(|b| b.spell_limit.is_some());

    let mut all: Vec<&Spell> = lib.spells.values().filter(|s| !s.hidden).collect();
    all.sort_by(|a, b| a.level.cmp(&b.level).then(a.name.cmp(&b.name)));
    let is_cantrip = |id: &String| lib.spells.get(id).map(|s| s.level == 0).unwrap_or(false);

    theme::section(ui, "Spells");
    // a search box once the lists get long (a high-level cleric prepares from 100+)
    let filter_id = egui::Id::new("builder_spell_filter");
    let mut filter: String = ui.ctx().data(|d| d.get_temp(filter_id)).unwrap_or_default();
    // what can be learned, or prepared from the whole class list (cleric, druid)
    let long = all.iter().filter(|s| allowed(s)).count() > LONG_SPELL_LIST || play::spells_available(lib, draft, sheet).len() > LONG_SPELL_LIST;
    if long {
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut filter).hint_text("🔍 Find a spell").desired_width(ui.available_width() - 40.0));
            if !filter.is_empty() && ui.button("✕").on_hover_text("Clear the search").clicked() {
                filter.clear();
            }
        });
        ui.ctx().data_mut(|d| d.insert_temp(filter_id, filter.clone()));
    }
    let needle = if long { filter.trim().to_lowercase() } else { String::new() };
    let group = |ui: &mut egui::Ui, title: &str, hint: &str, list: Vec<&Spell>, chosen: &mut Vec<String>, count: usize, max: usize, open: &mut String| {
        spell_group(ui, title, hint, &list, chosen, count, max, open, &needle);
    };

    // cantrips
    let cantrips: Vec<&Spell> = all.iter().copied().filter(|s| s.level == 0 && allowed(s) && !sheet.spells_granted.contains(&s.id)).collect();
    let n = draft.spells.known.iter().filter(|id| is_cantrip(id)).count();
    group(ui, "Cantrips", "Small spells you can cast as often as you like.", cantrips, &mut draft.spells.known, n, cantrip_max, open);
    // spellbook / spells known
    if book {
        let spells: Vec<&Spell> = all.iter().copied().filter(|s| s.level > 0 && allowed(s) && !sheet.spells_granted.contains(&s.id)).collect();
        let n = draft.spells.known.iter().filter(|id| !is_cantrip(id)).count();
        group(ui, if prepared_max > 0 { "Spellbook" } else { "Spells known" }, "The spells your character has learned.", spells, &mut draft.spells.known, n, spell_max, open);
    }
    // higher-level spells: shown so players know what's coming, picked only with the DM's say-so
    let locked: Vec<&Spell> = all.iter().copied().filter(|s| s.level > 0 && learnable(s) && !allowed(s)).collect();
    if !locked.is_empty() {
        egui::CollapsingHeader::new(egui::RichText::new(format!("Higher-level spells ({})", locked.len())).color(theme::BAD)).id_salt("locked_spells").show(ui, |ui| {
            ui.label(theme::muted(if free { "Your character can't cast these yet, but your DM allows picking them." } else { "Your character can't learn these yet; they unlock as you level up. Ask your DM if you want one now." }).small());
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().button_padding = egui::vec2(10.0, 7.0);
                for s in &locked {
                    let on = draft.spells.known.contains(&s.id);
                    let r = ui.add_enabled(free || on, egui::Button::new(egui::RichText::new(format!("{} · L{}", s.name, s.level)).size(15.0)).selected(on));
                    theme::red_outline(ui, r.rect);
                    if r.clicked() {
                        if on {
                            draft.spells.known.retain(|x| x != &s.id);
                        } else {
                            draft.spells.known.push(s.id.clone());
                        }
                        *open = s.id.clone();
                    }
                }
            });
        });
    }
    // prepared
    let available = play::spells_available(lib, draft, sheet);
    draft.spells.prepared.retain(|p| available.contains(p) && !is_cantrip(p));
    if prepared_max > 0 {
        let spells: Vec<&Spell> = all.iter().copied().filter(|s| s.level > 0 && available.contains(&s.id)).collect();
        let n = draft.spells.prepared.len();
        let hint = if book { "Which spells from your book are ready today. You can change this after every long rest." } else { "Your class can prepare any spell on its list. Pick today's; you can change them after every long rest." };
        group(ui, "Prepared", hint, spells, &mut draft.spells.prepared, n, prepared_max, open);
    }

    let mut open_picks = Vec::new();
    let c = draft.spells.known.iter().filter(|id| is_cantrip(id)).count();
    if c < cantrip_max {
        open_picks.push(format!("{} more cantrip(s)", cantrip_max - c));
    }
    let k = draft.spells.known.len() - c;
    if book && k < spell_max {
        open_picks.push(format!("{} more spell(s)", spell_max - k));
    }
    if prepared_max > 0 && draft.spells.prepared.len() < prepared_max.min(available.iter().filter(|a| !is_cantrip(a)).count()) {
        open_picks.push("more prepared spells".to_string());
    }
    open_picks
}

/// The Metamagic picked for this spell, taken for its casting (and cleared).
pub fn take_opts(app: &mut PlayerApp, spell: &str) -> dnd_core::class_options::CastOpts {
    let (id, opts) = std::mem::take(&mut app.cast_opts);
    if id == spell {
        opts
    } else {
        Default::default()
    }
}

/// A sorcerer's Metamagic for this spell: the options that fit it, with
/// their cost in sorcery points. With Careful Spell, who it shields among
/// `caught` (the creatures an aimed spell catches; else the targets picked
/// on the Combat tab); with Heightened Spell and several targets, which one.
pub fn metamagic_row(app: &mut PlayerApp, ui: &mut egui::Ui, s: &Sheet, spell: &Spell, caught: Option<&[(String, String)]>) {
    use dnd_core::class_options::{known_metamagic, metamagic_cost, metamagic_name, metamagic_refusal};
    // Overchannel: an evoker's wizard spell at its highest damage
    if dnd_core::class_features::overchannel_fits(s, spell) {
        if app.cast_opts.0 != spell.id {
            app.cast_opts = (spell.id.clone(), Default::default());
        }
        let free = app.character.as_ref().is_some_and(|ch| dnd_core::features::pool_of(s, "Overchannel").is_some_and(|(pool, max)| max > ch.uses.get(&pool).copied().unwrap_or(0)));
        ui.checkbox(&mut app.cast_opts.1.overchannel, if free { "Overchannel" } else { "Overchannel (it will hurt you)" }).on_hover_text("The spell deals its highest damage. The first time between long rests is free; each time after, you take 2d12 necrotic damage for each level of the spell, and 1d12 more for each level every time.");
    }
    let known: Vec<&str> = known_metamagic(s).into_iter().filter(|k| metamagic_refusal(k, spell).is_none()).collect();
    if known.is_empty() {
        return;
    }
    let Some(ch) = app.character.as_ref() else { return };
    let left = dnd_core::features::pool_of(s, "Font of Magic").map(|(pool, max)| max.saturating_sub(ch.uses.get(&pool).copied().unwrap_or(0))).unwrap_or(0);
    if app.cast_opts.0 != spell.id {
        app.cast_opts = (spell.id.clone(), Default::default());
    }
    let targets: Vec<(String, String)> = match caught {
        Some(c) => c.to_vec(),
        None => app.targets.iter().filter_map(|id| app.encounter.as_ref().and_then(|e| e.combatants.iter().find(|c| &c.id == id)).map(|c| (c.id.clone(), c.name.clone()))).collect(),
    };
    let opts = &mut app.cast_opts.1;
    let mut spent: u32 = opts.metamagic.iter().map(|k| metamagic_cost(k, spell, spell.level)).sum();
    ui.horizontal_wrapped(|ui| {
        ui.label(theme::muted("Metamagic").small());
        for k in &known {
            let cost = metamagic_cost(k, spell, spell.level);
            let mut on = opts.metamagic.iter().any(|x| x == k);
            let name = metamagic_name(k).unwrap_or(k).trim_end_matches(" Spell");
            let r = ui.add_enabled(on || spent + cost <= left, egui::Button::new(format!("{name} {cost}")).selected(on));
            if r.on_hover_text(format!("{} sorcery point{}", cost, if cost == 1 { "" } else { "s" })).clicked() {
                on = !on;
                if on {
                    // one option a spell; Empowered Spell goes with another
                    if *k != "empowered" {
                        opts.metamagic.retain(|x| x == "empowered");
                    }
                    opts.metamagic.push(k.to_string());
                } else {
                    opts.metamagic.retain(|x| x != k);
                }
                spent = opts.metamagic.iter().map(|k| metamagic_cost(k, spell, spell.level)).sum();
            }
        }
        ui.label(theme::muted(format!("{left} left")).small()).on_hover_text("Sorcery points left");
    });
    if !opts.metamagic.iter().any(|x| x == "careful") {
        opts.protect.clear();
    } else {
        let most = s.abilities.modifier("cha").max(1) as usize;
        ui.horizontal_wrapped(|ui| {
            ui.label(theme::muted(format!("Careful: shield up to {most}")).small());
            if targets.is_empty() {
                ui.label(theme::muted("(pick the targets first)").small());
            }
            for (id, name) in &targets {
                let mut on = opts.protect.contains(id);
                if ui.add_enabled(on || opts.protect.len() < most, egui::Checkbox::new(&mut on, name)).changed() {
                    if on {
                        opts.protect.push(id.clone());
                    } else {
                        opts.protect.retain(|p| p != id);
                    }
                }
            }
        });
    }
    if opts.metamagic.iter().any(|x| x == "heightened") && targets.len() > 1 {
        ui.horizontal_wrapped(|ui| {
            ui.label(theme::muted("Heightened: disadvantage for").small());
            for (id, name) in &targets {
                ui.radio_value(&mut opts.heighten, id.clone(), name);
            }
        });
    } else {
        opts.heighten.clear();
    }
    if opts.metamagic.iter().any(|x| x == "empowered") {
        ui.label(theme::muted(format!("Empowered: when you roll the damage, roll up to {} of the dice again before you give the total.", s.abilities.modifier("cha").max(1))).small());
    }
}
