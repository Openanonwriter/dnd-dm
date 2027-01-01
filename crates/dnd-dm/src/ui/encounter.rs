//! Initiative tracker, HP, positions, distance / radius / area tools.

use crate::app::DmApp;
use crate::ui::{bonus, heading, id_combo, theme};
use dnd_core::grid::{self, Pos};
use dnd_core::model::*;
use dnd_core::World;
use eframe::egui;

#[derive(Default)]
pub struct EncounterState {
    pub selected: Option<String>,
    pub pc_pick: String,
    pub creature_filter: String,
    pub creature_pick: String,
    pub creature_count: u32,
    pub custom_name: String,
    pub custom_hp: i32,
    pub custom_ac: i32,
    pub amount: i32,
    pub dist_a: String,
    pub dist_b: String,
    pub radius_ft: u32,
    pub area_shape: usize,
    pub area_size: u32,
    pub area_dir: usize,
    pub area_origin: String,
    pub show_stat_block: bool,
    /// Who the selected combatant attacks, how, and what came of it.
    pub target: String,
    pub mode: usize,
    pub last_result: String,
    /// What rides on a player's character's next attack (Sneak Attack, a smite...).
    pub pc_opts: dnd_core::play::AttackOpts,
    /// The selected creature's other actions, and one waiting for its
    /// targets (one put on the map goes to the Map screen instead).
    pub deeds: crate::ui::deeds::DeedState,
    pub act: Option<crate::ui::casting::Casting>,
    pub to_map: Option<crate::ui::casting::Casting>,
    /// The Future tab is open, not the Current one.
    pub future: bool,
    pub later: crate::ui::future_encounters::FutureState,
}

pub const MODES: [(&str, dnd_core::play::RollMode); 3] =
    [("normal", dnd_core::play::RollMode::Normal), ("advantage", dnd_core::play::RollMode::Advantage), ("disadvantage", dnd_core::play::RollMode::Disadvantage)];

pub const SHAPES: [&str; 4] = ["sphere", "cube", "cone", "line"];
pub const DIRS: [(&str, (f64, f64)); 8] = [
    ("E", (1.0, 0.0)),
    ("SE", (1.0, 1.0)),
    ("S", (0.0, 1.0)),
    ("SW", (-1.0, 1.0)),
    ("W", (-1.0, 0.0)),
    ("NW", (-1.0, -1.0)),
    ("N", (0.0, -1.0)),
    ("NE", (1.0, -1.0)),
];

/// Cells highlighted by the current area tool (used by the map view too).
pub fn area_cells(st: &EncounterState, w: &World) -> Vec<Pos> {
    let origin = w.campaign.encounter.find(&st.area_origin).and_then(|c| c.pos);
    let Some(origin) = origin else { return Vec::new() };
    let fps = w.library.rules.feet_per_square;
    let rule = w.campaign.settings.distance_rule;
    let dir = DIRS[st.area_dir.min(DIRS.len() - 1)].1;
    match SHAPES[st.area_shape.min(3)] {
        "sphere" => grid::cells_in_sphere(origin, st.area_size, fps, rule),
        "cube" => grid::cells_in_cube(origin, st.area_size, fps),
        "cone" => grid::cells_in_cone(origin, dir, st.area_size, fps),
        _ => grid::cells_in_line(origin, dir, st.area_size, 5, fps),
    }
}

pub fn show(app: &mut DmApp, ui: &mut egui::Ui) {
    let world = app.world.clone();
    let mut w = world.write().unwrap();
    let w = &mut *w;
    if let Some(c) = app.encounter.to_map.take() {
        app.map.tool = crate::ui::map::Tool::Select;
        app.map.cast_note = None;
        app.map.casting = Some(c);
        app.view = crate::app::View::Map;
        ui.ctx().request_repaint();
    }
    let st = &mut app.encounter;
    // an attack rolled by hand (Manual) is done once its numbers are in
    if let Some(out) = crate::manual::finished("attack") {
        st.last_result = out.unwrap_or_else(|e| e);
    }
    let _ = crate::manual::finished("initiative");
    if st.creature_count == 0 {
        st.creature_count = 1;
    }
    if st.radius_ft == 0 {
        st.radius_ft = 20;
    }
    if st.area_size == 0 {
        st.area_size = 20;
    }
    let before = w.campaign.encounter.clone();

    ui.horizontal_wrapped(|ui| {
        theme::choice(ui, &mut st.future, false, "Current");
        let n = w.campaign.future.len();
        theme::choice(ui, &mut st.future, true, if n == 0 { "Future".to_string() } else { format!("Future ({n})") }).on_hover_text("Encounters prepared for later");
    });
    ui.separator();
    if st.future {
        let prepared = w.campaign.future.clone();
        crate::ui::future_encounters::show(ui, st, w);
        if w.campaign.future != prepared || w.campaign.encounter != before {
            w.touch();
        }
        return;
    }

    // ---------------------------------------------------------- add panel
    // never more than 45% of the space, so the tracker keeps its columns in a narrow window
    let cap = (ui.available_width() * 0.45).max(220.0);
    egui::SidePanel::right("enc_tools").resizable(true).default_width(330.0_f32.min(cap)).max_width(cap).show_inside(ui, |ui| {
        crate::ui::theme::edge_scroll(ui, egui::ScrollArea::vertical(), |ui| {
            heading(ui, "Add combatants");
            let pcs: Vec<(String, String)> = w.campaign.characters.iter().map(|c| (c.id.clone(), c.name.clone())).collect();
            ui.horizontal_wrapped(|ui| {
                id_combo(ui, "pcpick", &mut st.pc_pick, &pcs, "— player character —");
                if ui.button("Add").clicked() && !st.pc_pick.is_empty() {
                    if let Some(c) = w.combatant_from_character(&st.pc_pick) {
                        w.campaign.encounter.combatants.push(c);
                    }
                }
                if ui.button("All PCs").clicked() {
                    w.add_party();
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.add(crate::ui::theme::line_edit(&mut st.creature_filter).hint_text("filter").desired_width(90.0));
                let f = st.creature_filter.to_lowercase();
                let list: Vec<(String, String)> = w.library.list(Kind::Creature).into_iter().filter(|(id, n)| f.is_empty() || n.to_lowercase().contains(&f) || id.contains(&f)).collect();
                crate::ui::entry_combo(ui, "crpick", &mut st.creature_pick, &list, "— creature —", &w.library, Kind::Creature);
                ui.add(egui::DragValue::new(&mut st.creature_count).range(1..=30));
                if ui.button("Add").clicked() && !st.creature_pick.is_empty() {
                    let mut e = std::mem::take(&mut w.campaign.encounter);
                    w.add_creatures(&mut e, &st.creature_pick, st.creature_count);
                    w.campaign.encounter = e;
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.add(crate::ui::theme::line_edit(&mut st.custom_name).hint_text("custom name").desired_width(110.0));
                ui.label("HP");
                ui.add(egui::DragValue::new(&mut st.custom_hp).range(0..=999));
                ui.label("AC");
                ui.add(egui::DragValue::new(&mut st.custom_ac).range(0..=40));
                if ui.button("Add").clicked() && !st.custom_name.trim().is_empty() {
                    let id = w.campaign.encounter.unique_id(&st.custom_name);
                    w.campaign.encounter.combatants.push(Combatant { id, name: st.custom_name.trim().into(), hp: st.custom_hp, hp_max: st.custom_hp, ac: st.custom_ac, ..Default::default() });
                    st.custom_name.clear();
                }
            });

            difficulty(ui, w, &w.campaign.encounter, &[]);

            heading(ui, "Selected combatant");
            let sel_id = st.selected.clone();
            match sel_id.as_ref().and_then(|id| w.campaign.encounter.find(id).cloned()) {
                None => {
                    ui.label(egui::RichText::new("Click a row in the tracker.").weak());
                }
                Some(c) => {
                    ui.label(egui::RichText::new(&c.name).strong().size(16.0));
                    if let CombatantKind::Pc { id } = &c.kind {
                        crate::ui::death::chance_row(ui, w, id);
                        // limited features: what is left
                        if let Some(sheet) = w.sheet(id) {
                            let left: Vec<String> = sheet.features.iter().filter(|f| f.uses.is_some_and(|u| u > 0)).map(|f| format!("{} {}/{}", f.name, w.uses_left(id, &f.name), f.uses.unwrap_or(0))).collect();
                            if !left.is_empty() {
                                ui.label(egui::RichText::new(format!("Uses left: {}", left.join(" · "))).weak());
                            }
                        }
                        // Wild Shape: the token is the beast for now
                        if let Some(ws) = w.campaign.character(id).and_then(|ch| ch.wild_shape.clone()) {
                            let mut back = false;
                            ui.horizontal_wrapped(|ui| {
                                let (how, left) = if ws.spell.is_empty() { ("Wild Shape", format!(", {} hour{} left", ws.hours_left, if ws.hours_left == 1 { "" } else { "s" })) } else { (ws.spell.as_str(), String::new()) };
                                ui.label(format!("🐾 {how}: a {}{left} (their own {} hit points wait)", ws.name, ws.own_hp));
                                back = ui.small_button("Change back").on_hover_text("Back to their own shape and hit points").clicked();
                            });
                            if back {
                                if let Some(l) = w.revert_shape(id, "") {
                                    w.campaign.log(l);
                                }
                            }
                        }
                        if let Some(i) = w.campaign.character(id).and_then(|ch| ch.inspired.clone()) {
                            ui.label(format!("🎵 Bardic Inspiration {} from {}", i.die, i.from));
                        }
                        if let Some(t) = aura_text(w, id) {
                            ui.label(format!("🛡 {t}"));
                        }
                    }
                    shock_row(ui, w, &c.id);
                    // the actions anyone may take in place of attacking, and its reaction
                    let mut act = None;
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Dash").on_hover_text("Twice its speed this turn").clicked() {
                            act = Some("dash");
                        }
                        if ui.button("Dodge").on_hover_text("Until its next turn: attacks against it have disadvantage, and its Dexterity saves advantage").clicked() {
                            act = Some("dodge");
                        }
                        if ui.add_enabled(!c.disengaged, egui::Button::new("Disengage")).on_hover_text("Its movement provokes no opportunity attacks this turn").clicked() {
                            act = Some("disengage");
                        }
                        if ui.button("Hide").on_hover_text("Its action: Stealth against each enemy's passive Perception, rolled here. Only out of their clear sight: good cover, darkness, or invisible").clicked() {
                            act = Some("hide");
                        }
                        if c.hidden_from.is_empty() {
                            if ui.button("Hide from all").on_hover_text("Hidden from every enemy, without a roll").clicked() {
                                act = Some("hide_all");
                            }
                        } else {
                            ui.label(format!("🫥 hidden from {}", c.hidden_from.len()));
                            if ui.button("Reveal").on_hover_text("It is found: no longer hidden").clicked() {
                                act = Some("reveal");
                            }
                        }
                        let mut surprised = c.surprised;
                        if ui.checkbox(&mut surprised, "Surprised").on_hover_text("No move, action or reaction until its first turn ends").changed() {
                            w.set_surprised(&c.id, surprised);
                        }
                        // a creature with more than one speed: how it moves now
                        if let CombatantKind::Creature { template } = &c.kind {
                            let speeds: Vec<(String, u32)> = w.library.creatures.get(template).map(|cr| cr.speed.iter().filter(|(_, v)| **v > 0).map(|(k, v)| (k.clone(), *v)).collect()).unwrap_or_default();
                            if speeds.len() > 1 {
                                let mut mode = if c.move_mode.is_empty() { "walk".to_string() } else { c.move_mode.clone() };
                                let was = mode.clone();
                                egui::ComboBox::from_id_salt(("move_mode", &c.id)).selected_text(format!("Moves: {mode}")).show_ui(ui, |ui| {
                                    for (k, v) in &speeds {
                                        ui.selectable_value(&mut mode, k.clone(), format!("{k} {v} ft"));
                                    }
                                });
                                if mode != was {
                                    if let Some(cm) = w.campaign.encounter.find_mut(&c.id) {
                                        cm.move_mode = if mode == "walk" { String::new() } else { mode };
                                    }
                                }
                            }
                        }
                        let mut used = c.reaction_used;
                        if ui.checkbox(&mut used, "Reaction used").on_hover_text("One a round (an opportunity attack, Shield, a readied action); back at the start of its turn").changed() {
                            if let Some(cm) = w.campaign.encounter.find_mut(&c.id) {
                                cm.reaction_used = used;
                            }
                        }
                    });
                    super::rules_more::combatant_row(ui, w, &c.id);
                    let done = match act {
                        Some("dash") => {
                            if let Some(cm) = w.campaign.encounter.find_mut(&c.id) {
                                cm.dashed = true;
                            }
                            w.campaign.say(&c.name, "dashes", "turn");
                            Ok(String::new())
                        }
                        Some("dodge") => w.take_dodge(&c.id),
                        Some("disengage") => w.take_disengage(&c.id),
                        Some("hide") => w.hide(&c.id).map(|r| r.text),
                        Some("hide_all") => {
                            w.hide_from_all(&c.id);
                            Ok(String::new())
                        }
                        Some("reveal") => {
                            w.reveal(&c.id);
                            w.touch();
                            Ok(String::new())
                        }
                        _ => Ok(String::new()),
                    };
                    if let Err(e) = done {
                        w.campaign.log(e);
                    }
                    // Grapple and Shove on someone within reach; escaping, letting go, standing up
                    let key = egui::Id::new(("grapple_on", c.id.clone()));
                    let mut on: String = ui.data_mut(|d| d.get_temp::<String>(key)).unwrap_or_default();
                    let near: Vec<(String, String)> = w.campaign.encounter.combatants.iter().filter(|o| o.id != c.id && o.lair_of().is_none() && !o.is_down()).map(|o| (o.id.clone(), o.name.clone())).collect();
                    let has = |k: &str| c.conditions.iter().any(|x| x == k);
                    let holding = w.holding(&c.id);
                    let mut move_act: Option<&str> = None;
                    let mut face: Option<&str> = None;
                    ui.horizontal_wrapped(|ui| {
                        let shown = near.iter().find(|(id, _)| *id == on).map(|(_, n)| n.clone()).unwrap_or_else(|| "pick a target".into());
                        egui::ComboBox::from_id_salt(("grapple_target", c.id.clone())).selected_text(shown).show_ui(ui, |ui| {
                            for (id, name) in &near {
                                ui.selectable_value(&mut on, id.clone(), name);
                            }
                        });
                        let tip = "One of its attacks: Athletics against the target's Athletics or Acrobatics; within 5 ft, no more than one size larger. A player's character rolls their own.";
                        if ui.add_enabled(!on.is_empty(), egui::Button::new("Grapple")).on_hover_text(tip).clicked() {
                            move_act = Some("grapple");
                        }
                        if ui.add_enabled(!on.is_empty(), egui::Button::new("Shove prone")).on_hover_text(tip).clicked() {
                            move_act = Some("prone");
                        }
                        if ui.add_enabled(!on.is_empty(), egui::Button::new("Shove away")).on_hover_text(tip).clicked() {
                            move_act = Some("push");
                        }
                        if has("grappled") && ui.button("Escape").on_hover_text("Its action: Athletics or Acrobatics against the grappler's Athletics").clicked() {
                            move_act = Some("escape");
                        }
                        if !holding.is_empty() && ui.button("Let go").clicked() {
                            move_act = Some("release");
                        }
                        if !w.swallowed_by(&c.id).is_empty() && ui.button("Spit out").on_hover_text("Everyone it swallowed comes out, prone beside it").clicked() {
                            move_act = Some("spit");
                        }
                        if has("prone") && ui.button("Stand up").on_hover_text("Half its speed").clicked() {
                            move_act = Some("stand");
                        }
                        // a bullseye lantern: which way it points
                        if w.shines_one_way(&c.id) {
                            ui.menu_button("Point lantern", |ui| {
                                for (key, label) in [("n", "↑ up"), ("ne", "↗"), ("e", "→ right"), ("se", "↘"), ("s", "↓ down"), ("sw", "↙"), ("w", "← left"), ("nw", "↖")] {
                                    if ui.button(label).clicked() {
                                        face = Some(key);
                                        ui.close_menu();
                                    }
                                }
                            })
                            .response
                            .on_hover_text("Its bullseye lantern shines this way on the map. It also turns when they step or attack");
                        }
                    });
                    if let Some(way) = face {
                        let _ = w.face(&c.id, way);
                    }
                    ui.data_mut(|d| d.insert_temp(key, on.clone()));
                    let done = match move_act {
                        Some("escape") => w.escape_grapple(&c.id).map(|r| r.text),
                        Some("release") => w.release_grapple(&c.id),
                        Some("spit") => w.spit_out(&c.id),
                        Some("stand") => w.stand_up(&c.id),
                        Some(how) => w.grapple(&c.id, &on, how).map(|r| r.text),
                        None => Ok(String::new()),
                    };
                    if let Err(e) = done {
                        w.campaign.log(e);
                    }
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Amount");
                        ui.add(egui::DragValue::new(&mut st.amount).range(0..=999));
                        if ui.button("💥 Damage").clicked() {
                            // the number is what it takes: resistances are the DM's to work out.
                            // The engine does the rest: down at 0, death save failures, a shape
                            // ending, concentration and the massive damage rule
                            let amt = st.amount;
                            let (lost, after) = w.settled_damage(&c.id, amt, "");
                            let hp = w.campaign.encounter.find(&c.id).map_or(0, |x| x.hp);
                            w.campaign.log(format!("{} takes {amt} damage ({lost} to HP), now {hp}{after}", c.name));
                        }
                        if ui.button("💚 Heal").clicked() {
                            let amt = st.amount;
                            if let Some(why) = w.cant_heal(&c.id, true) {
                                w.campaign.log(format!("{} can't regain hit points ({why}): end that on it first", c.name));
                            } else {
                                // through the engine: healed from 0, a character wakes
                                let got = w.heal(&c.id, amt);
                                let hp = w.campaign.encounter.find(&c.id).map_or(0, |x| x.hp);
                                w.campaign.log(format!("{} heals {got}, now {hp}", c.name));
                            }
                        }
                        if ui.button("Temp").clicked() {
                            let amt = st.amount;
                            if let Some(cm) = w.campaign.encounter.find_mut(&c.id) {
                                cm.temp_hp = cm.temp_hp.max(amt);
                            }
                        }
                        if ui.button(format!("🪂 Fall {} ft", st.amount)).on_hover_text("1d6 bludgeoning for every 10 feet (Amount), up to 20d6, then prone. A monk's Slow Fall takes some off with their reaction.").clicked() {
                            match w.fall(&c.id, st.amount.max(0) as u32) {
                                Ok(_) => {}
                                Err(e) => w.campaign.log(e),
                            }
                        }
                    });
                    let holds = !c.concentrating_on.is_empty() || c.conditions.iter().any(|x| x == "concentrating");
                    let due: Vec<String> = w.waiting_rolls().into_iter().filter(|(a, _)| a.effect.as_ref().is_some_and(|e| e.kind == "concentration" && e.combatant == c.id)).map(|(a, name)| format!("◎ waiting for {name}'s DC {} concentration save", a.dc.unwrap_or(10))).collect();
                    let spells_on = w.effects_on(&c.id);
                    let mut end_spell = None;
                    let mut free = None;
                    let mut hurts = None;
                    let mut lose = false;
                    if let Some(cm) = w.campaign.encounter.find_mut(&c.id) {
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Concentrating on");
                            ui.add(crate::ui::theme::line_edit(&mut cm.concentrating_on).desired_width(140.0));
                            lose = holds && crate::ui::map::drop_button(ui);
                        });
                        for d in &due {
                            ui.label(egui::RichText::new(d).color(crate::ui::theme::BAD));
                        }
                        if !spells_on.is_empty() {
                            ui.label("Spells on it");
                            for e in &spells_on {
                                ui.horizontal_wrapped(|ui| {
                                    let mut tip = vec![e.summary()];
                                    if e.concentration {
                                        tip.push("ends with its caster's concentration".into());
                                    }
                                    ui.label(format!("✨ {}", e.describe())).on_hover_text(tip.join("\n"));
                                    if !e.free_by.is_empty() && ui.small_button("Break free").on_hover_text(format!("Its action: {}, DC {}", e.free_words(), e.free_dc)).clicked() {
                                        free = Some(e.id);
                                    }
                                    if e.has_rule(dnd_core::lingering::ILLUSION) && ui.small_button("It hurts").on_hover_text("What it believes in harms it: 1d6 psychic").clicked() {
                                        hurts = Some(e.id);
                                    }
                                    if ui.small_button("End").on_hover_text("End this spell on it").clicked() {
                                        end_spell = Some(e.id);
                                    }
                                });
                            }
                        }
                        ui.label("Conditions");
                        // columns that line up, as many as fit
                        let col = 124.0;
                        let per_row = ((ui.available_width() / col).floor() as usize).clamp(1, 4);
                        egui::Grid::new("combatant_conditions").num_columns(per_row).min_col_width(col - 8.0).spacing([8.0, 4.0]).show(ui, |ui| {
                            for (i, cond) in w.library.rules.conditions.iter().enumerate() {
                                let mut on = cm.conditions.contains(cond);
                                if ui.checkbox(&mut on, cond).on_hover_text(dnd_core::rule_book::condition_hint(&w.library, cond)).changed() {
                                    if on {
                                        cm.conditions.push(cond.clone());
                                    } else {
                                        cm.conditions.retain(|x| x != cond);
                                    }
                                }
                                if (i + 1) % per_row == 0 {
                                    ui.end_row();
                                }
                            }
                        });
                        ui.label("Notes");
                        ui.add(egui::TextEdit::multiline(&mut cm.notes).desired_rows(2).desired_width(f32::INFINITY));
                    }
                    if let Some(id) = free {
                        let who = c.id.clone();
                        crate::manual::start(w, "free", format!("{} breaks free", c.name), move |w| w.break_free(&who, id).map(|r| r.text));
                    }
                    if let Some(id) = hurts {
                        let who = c.id.clone();
                        crate::manual::start(w, "free", format!("Damage to {}", c.name), move |w| w.illusion_hurts(&who, id));
                    }
                    if let Some(Err(e)) = crate::manual::finished("free") {
                        w.campaign.log(e);
                    }
                    if lose {
                        let _ = w.end_concentration(&c.id);
                    }
                    if let Some(id) = end_spell {
                        w.end_effect(id, "ended by the DM");
                    }
                    // ---- attack someone: rolled against their armor class, damage applied
                    let targets: Vec<(String, String)> = w.campaign.encounter.combatants.iter().filter(|x| x.id != c.id && x.lair_of().is_none()).map(|x| (x.id.clone(), x.name.clone())).collect();
                    let attacks: Vec<(usize, String)> = match &c.kind {
                        CombatantKind::Creature { template } => w
                            .library
                            .creatures
                            .get(template)
                            .map(|cr| cr.actions.iter().enumerate().filter_map(|(i, a)| a.attack.as_ref().map(|k| (i, format!("{} {} · {} {}", a.name, bonus(k.to_hit), k.damage, k.extra).trim_end().to_string()))).collect())
                            .unwrap_or_default(),
                        CombatantKind::Pc { id } => w.sheet(id).map(|s| s.attacks.iter().enumerate().map(|(i, a)| (i, format!("{} {} · {}", a.name, bonus(a.bonus), a.damage))).collect()).unwrap_or_default(),
                        CombatantKind::Custom => Vec::new(),
                    };
                    if !attacks.is_empty() {
                        ui.add_space(4.0);
                        ui.label(egui::RichText::new("Attack").strong());
                        ui.horizontal_wrapped(|ui| {
                            id_combo(ui, "atk_target", &mut st.target, &targets, "— target —");
                            egui::ComboBox::from_id_salt("atk_mode").width(90.0).selected_text(MODES[st.mode.min(2)].0).show_ui(ui, |ui| {
                                for (i, m) in MODES.iter().enumerate() {
                                    ui.selectable_value(&mut st.mode, i, m.0);
                                }
                            });
                        });
                        if let CombatantKind::Pc { id } = &c.kind {
                            if let Some(s) = w.sheet(id) {
                                crate::ui::pc_play::attack_options(ui, w, st, id, &s);
                            }
                        }
                        ui.horizontal_wrapped(|ui| {
                            for (i, label) in &attacks {
                                if ui.add_enabled(!st.target.is_empty(), egui::Button::new(format!("⚔ {label}"))).on_disabled_hover_text("Pick a target first").clicked() {
                                    let mode = MODES[st.mode.min(2)].1;
                                    let pc = match &c.kind {
                                        CombatantKind::Pc { id } => Some(id.clone()),
                                        _ => None,
                                    };
                                    let (by, target, i) = (c.id.clone(), st.target.clone(), *i);
                                    let what = format!("{}: {label}", c.name);
                                    let name = pc.as_ref().and_then(|id| w.sheet(id)).and_then(|s| s.attacks.get(i).map(|a| a.name.clone())).unwrap_or_default();
                                    let opts = pc.as_ref().map(|id| crate::ui::pc_play::opts_for(ui.ctx(), st, id, &name)).unwrap_or_default();
                                    crate::manual::start(w, "attack", what, move |w| {
                                        match &pc {
                                            Some(id) => w.pc_attack_with(id, i, &target, mode, opts),
                                            None => w.creature_attack(&by, i, &target, mode),
                                        }
                                        .map(|r| r.text)
                                    });
                                    if let Some(out) = crate::manual::finished("attack") {
                                        st.last_result = out.unwrap_or_else(|e| e);
                                    }
                                }
                            }
                        });
                        if !st.last_result.is_empty() {
                            ui.label(egui::RichText::new(&st.last_result).color(crate::ui::theme::ORANGE));
                        }
                    }
                    actions(ui, w, st, &c.id);
                    if let CombatantKind::Pc { id } = &c.kind {
                        if st.act.is_none() {
                            crate::ui::pc_play::rows(ui, w, st, id, &c.id);
                        }
                    }
                    match &c.kind {
                        CombatantKind::Creature { template } => {
                            ui.checkbox(&mut st.show_stat_block, "Show stat block");
                            if st.show_stat_block {
                                if let Some(cr) = w.library.creatures.get(template) {
                                    crate::ui::stat_block::show(ui, cr, &w.library);
                                }
                            }
                        }
                        CombatantKind::Pc { id } => {
                            if let Some(s) = w.sheet(id) {
                                ui.label(egui::RichText::new(format!("AC {} · HP {}/{} · init {} · PP {} · speed {}", s.ac, s.hp_current, s.hp_max, bonus(s.initiative), s.passive_perception, s.speed)).weak());
                                ui.label(egui::RichText::new("HP changes here sync back to the character sheet.").weak().small());
                            }
                        }
                        CombatantKind::Custom => {}
                    }
                }
            }

            heading(ui, "Distance");
            let names: Vec<(String, String)> = w.campaign.encounter.combatants.iter().map(|c| (c.id.clone(), c.name.clone())).collect();
            ui.horizontal_wrapped(|ui| {
                id_combo(ui, "dista", &mut st.dist_a, &names, "— A —");
                id_combo(ui, "distb", &mut st.dist_b, &names, "— B —");
            });
            if let (Some(a), Some(b)) = (w.campaign.encounter.find(&st.dist_a), w.campaign.encounter.find(&st.dist_b)) {
                match grid::combatant_distance_ft(a, b, &w.library.rules, w.campaign.settings.distance_rule) {
                    Some(d) => {
                        ui.label(egui::RichText::new(format!("{d} ft apart ({:?} rule)", w.campaign.settings.distance_rule)).strong());
                    }
                    None => {
                        ui.label(egui::RichText::new("Set positions on both (x,y) or on the Map tab.").weak());
                    }
                }
            }

            heading(ui, "Within radius");
            ui.horizontal_wrapped(|ui| {
                ui.label("Center");
                id_combo(ui, "radc", &mut st.area_origin, &names, "— combatant —");
                ui.label("ft");
                ui.add(egui::DragValue::new(&mut st.radius_ft).range(5..=1000).speed(5));
            });
            if let Some(center) = w.campaign.encounter.find(&st.area_origin).and_then(|c| c.pos) {
                let hits = grid::combatants_within(center, st.radius_ft, &w.campaign.encounter.combatants, &w.library.rules, w.campaign.settings.distance_rule);
                for (c, d) in hits.iter().filter(|(c, _)| c.id != st.area_origin) {
                    ui.label(format!("• {} — {d} ft", c.name));
                }
                if hits.len() <= 1 {
                    ui.label(egui::RichText::new("nobody else in range").weak());
                }
            }

            heading(ui, "Area of effect");
            ui.horizontal_wrapped(|ui| {
                egui::ComboBox::from_id_salt("shape").selected_text(SHAPES[st.area_shape.min(3)]).show_ui(ui, |ui| {
                    for (i, s) in SHAPES.iter().enumerate() {
                        ui.selectable_value(&mut st.area_shape, i, *s);
                    }
                });
                ui.add(egui::DragValue::new(&mut st.area_size).range(5..=500).speed(5).suffix(" ft"));
                if SHAPES[st.area_shape.min(3)] == "cone" || SHAPES[st.area_shape.min(3)] == "line" {
                    egui::ComboBox::from_id_salt("dir").selected_text(DIRS[st.area_dir.min(7)].0).show_ui(ui, |ui| {
                        for (i, d) in DIRS.iter().enumerate() {
                            ui.selectable_value(&mut st.area_dir, i, d.0);
                        }
                    });
                }
            });
            ui.label(egui::RichText::new("Origin = the 'Center' combatant above. Highlighted on the Map tab.").weak().small());
            let cells = area_cells(st, w);
            if !cells.is_empty() {
                let hits = grid::combatants_in_cells(&cells, &w.campaign.encounter.combatants, &w.library.rules);
                ui.label(format!("{} squares; affected:", cells.len()));
                for c in hits.iter().filter(|c| c.id != st.area_origin) {
                    ui.label(format!("• {}", c.name));
                }
            }
        });
    });

    // ---------------------------------------------------------- what the table sees
    egui::TopBottomPanel::bottom("table_feed").resizable(true).default_height(120.0).show_inside(ui, |ui| {
        ui.label(egui::RichText::new("At the table (players see this)").weak().small());
        egui::ScrollArea::vertical().stick_to_bottom(true).auto_shrink([false, false]).show(ui, |ui| {
            let t = &w.campaign.table;
            for e in &t[t.len().saturating_sub(40)..] {
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new(&e.time).weak().small());
                    if !e.who.is_empty() {
                        ui.label(egui::RichText::new(&e.who).strong().color(crate::ui::theme::ORANGE));
                    }
                    if e.dm_text.is_empty() {
                        ui.label(&e.text);
                    } else {
                        ui.label(&e.dm_text);
                        ui.label(egui::RichText::new("🔒 only you see this").weak().small()).on_hover_text(format!("Players see: {}", e.text));
                    }
                });
            }
        });
    });

    // ---------------------------------------------------------- tracker
    egui::CentralPanel::default().show_inside(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label("Encounter");
            ui.add(crate::ui::theme::line_edit(&mut w.campaign.encounter.name).desired_width(160.0).hint_text("name"));
            // the optional initiative score: no roll
            let score = w.initiative_score().map(|s| format!("{} ({}): {} + each one's initiative bonus, no die", s.name, s.page, s.base));
            let (all, missing) = if score.is_some() { ("🎲 Initiative scores (all)", "Scores for the missing") } else { ("🎲 Roll initiative (all)", "Roll missing") };
            let tip = score.unwrap_or_else(|| "Creatures: a d20 + their initiative bonus. Characters: each player is asked to roll their own".into());
            if ui.button(all).on_hover_text(&tip).clicked() {
                crate::manual::start(w, "initiative", "Initiative for everyone", |w| {
                    w.roll_initiative(false);
                    Ok(String::new())
                });
            }
            if ui.button(missing).on_hover_text(&tip).clicked() {
                crate::manual::start(w, "initiative", "Initiative for those without one", |w| {
                    w.roll_initiative(true);
                    Ok(String::new())
                });
            }
            if ui.button("Sort").clicked() {
                w.campaign.encounter.sort_by_initiative();
            }
            ui.separator();
            if !w.campaign.encounter.active {
                if ui.button("▶ Start").clicked() {
                    let name = w.campaign.encounter.name.clone();
                    w.campaign.log(format!("encounter '{name}' started"));
                    w.start_encounter();
                }
                let tip = "Before starting: that side rolls Stealth (a player's character on their phone, creatures here). Who notices none of them is surprised";
                let mut sneak = None;
                ui.menu_button("Surprise…", |ui| {
                    if ui.button("The party sneaks up").on_hover_text(tip).clicked() {
                        sneak = Some(true);
                        ui.close_menu();
                    }
                    if ui.button("The creatures sneak up").on_hover_text(tip).clicked() {
                        sneak = Some(false);
                        ui.close_menu();
                    }
                });
                match sneak.map(|p| w.sneak_up(p)) {
                    Some(Ok(t)) => w.campaign.log(t),
                    Some(Err(e)) => w.campaign.log(e),
                    None => {}
                }
            } else {
                if ui.button("◀ Prev").clicked() {
                    w.prev_turn();
                }
                if ui.button("Next ▶").clicked() {
                    next_turn(w);
                }
                ui.label(egui::RichText::new(format!("Round {} · {}", w.campaign.encounter.round, w.campaign.encounter.current().map(|c| c.name.clone()).unwrap_or_default())).strong());
                if ui.button("⏹ End").clicked() {
                    w.campaign.encounter.end();
                    w.campaign.log("encounter ended");
                }
            }
            ui.separator();
            if ui.button("Put away").on_hover_text("Moves it to the Future tab, for another time. Player characters and places on the map aren't kept in it").clicked() {
                w.shelve_encounter();
                st.selected = None;
            }
            if ui.button("Clear all").clicked() {
                w.campaign.encounter = Encounter::default();
                st.selected = None;
            }
        });
        egui::CollapsingHeader::new("📝 Notes").id_salt("encounter_notes").show(ui, |ui| {
            ui.add(egui::TextEdit::multiline(&mut w.campaign.encounter.notes).hint_text("Only you see these").desired_rows(3).desired_width(f32::INFINITY));
        });
        // its own row: a drop-down can't wrap with the buttons above
        ui.horizontal(|ui| {
            ui.label("Distance rule");
            dnd_mapview::help::term(ui, "distance_rule");
            egui::ComboBox::from_id_salt("drule").selected_text(format!("{:?}", w.campaign.settings.distance_rule)).show_ui(ui, |ui| {
                for r in [DistanceRule::Chebyshev, DistanceRule::Alternating, DistanceRule::Euclidean] {
                    ui.selectable_value(&mut w.campaign.settings.distance_rule, r, format!("{r:?}"));
                }
            });
        });
        super::rules_more::encounter_row(ui, w);
        ui.separator();
        opportunity_rows(ui, w);
        super::rules_more::held_rows(ui, w);
        legendary_rows(ui, w);
        if let Some((by, d, way)) = crate::ui::deeds::lair_turn(ui, w, &mut st.deeds) {
            begin_act(w, st, &by, &d, way);
        }
        let turn = w.campaign.encounter.turn;
        let active = w.campaign.encounter.active;
        let mut remove: Option<String> = None;
        let mut select: Option<String> = None;
        let saves: Vec<Option<String>> = w.campaign.encounter.combatants.iter().map(|c| death_saves(w, c)).collect();
        let spelled: Vec<Vec<String>> = w.campaign.encounter.combatants.iter().map(|c| w.effects_on(&c.id).iter().map(|e| e.describe()).collect()).collect();
        // a Bardic Inspiration die a character holds
        let inspired: Vec<Option<String>> = w.campaign.encounter.combatants.iter().map(|c| match &c.kind { CombatantKind::Pc { id } => w.campaign.character(id).and_then(|ch| ch.inspired.as_ref()).map(|i| format!("Bardic Inspiration {} from {}", i.die, i.from)), _ => None }).collect();
        let auras: Vec<Option<String>> = w.campaign.encounter.combatants.iter().map(|c| match &c.kind { CombatantKind::Pc { id } => aura_text(w, id), _ => None }).collect();
        let hints: Vec<String> = w.campaign.encounter.combatants.iter().map(|c| c.conditions.iter().map(|x| { let h = dnd_core::rule_book::condition_hint(&w.library, x); if h.is_empty() { String::new() } else { format!("{x}\n{h}") } }).filter(|h| !h.is_empty()).collect::<Vec<_>>().join("\n\n")).collect();
        // the optional flanking rule: who flanks each
        let flank = w.flanking().cloned();
        let flanks: Vec<Vec<String>> = w.campaign.encounter.combatants.iter().map(|c| w.flanked_by(&c.id)).collect();
        // a concentration save its player hasn't rolled yet
        let waiting = w.waiting_rolls();
        let focus: Vec<Option<i32>> = w.campaign.encounter.combatants.iter().map(|c| waiting.iter().find(|(a, _)| a.effect.as_ref().is_some_and(|e| e.kind == "concentration" && e.combatant == c.id)).map(|(a, _)| a.dc.unwrap_or(10))).collect();
        // scrolls sideways too, so no column is ever out of reach
        egui::ScrollArea::both().show(ui, |ui| {
            egui::Grid::new("tracker").striped(true).num_columns(11).spacing([8.0, 4.0]).show(ui, |ui| {
                for h in ["", "Init", "Name", "HP", "Max", "Temp", "AC", "X", "Y", "Conditions", ""] {
                    // hover a column title for what it means
                    let r = ui.label(egui::RichText::new(h).weak());
                    if let Some(t) = dnd_core::glossary::explain(h) {
                        r.on_hover_text(t);
                    }
                }
                ui.end_row();
                for (i, c) in w.campaign.encounter.combatants.iter_mut().enumerate() {
                    let is_turn = active && i == turn;
                    let is_sel = st.selected.as_deref() == Some(c.id.as_str());
                    let marker = if is_turn { "▶" } else if is_sel { "⏺" } else { "" };
                    if ui.selectable_label(is_sel, marker).clicked() {
                        select = Some(c.id.clone());
                    }
                    ui.add(egui::DragValue::new(&mut c.initiative));
                    let mut name = egui::RichText::new(&c.name);
                    if c.is_down() {
                        name = name.strikethrough();
                    }
                    if !c.visible {
                        name = name.weak();
                    }
                    if matches!(c.kind, CombatantKind::Pc { .. }) {
                        name = name.color(crate::ui::theme::PC_BLUE);
                    }
                    if ui.selectable_label(false, name).clicked() {
                        select = Some(c.id.clone());
                    }
                    ui.add(egui::DragValue::new(&mut c.hp));
                    ui.add(egui::DragValue::new(&mut c.hp_max));
                    ui.add(egui::DragValue::new(&mut c.temp_hp));
                    ui.add(egui::DragValue::new(&mut c.ac));
                    let mut p = c.pos.unwrap_or(Pos::new(-1, -1));
                    let mut changed = false;
                    changed |= ui.add(egui::DragValue::new(&mut p.x).range(-1..=200)).changed();
                    changed |= ui.add(egui::DragValue::new(&mut p.y).range(-1..=200)).changed();
                    if changed {
                        c.pos = if p.x < 0 || p.y < 0 { None } else { Some(p) };
                    }
                    ui.horizontal(|ui| {
                        if let Some(s) = &saves[i] {
                            ui.label(egui::RichText::new(s).small().color(crate::ui::theme::BAD));
                        }
                        if let Some(dc) = focus[i] {
                            ui.label(egui::RichText::new("◎").color(crate::ui::theme::BAD)).on_hover_text(format!("Owes a DC {dc} concentration save: waiting for their player"));
                        }
                        if c.shock {
                            ui.label(egui::RichText::new("⚡").color(crate::ui::theme::BAD)).on_hover_text("Owes a save after massive damage: select it to roll");
                        }
                        if let (Some(f), false) = (&flank, flanks[i].is_empty()) {
                            ui.label(egui::RichText::new("⚔ flanked").small().color(crate::ui::theme::ORANGE)).on_hover_text(format!("{} ({}) by {}: they have {}", f.name, f.page, flanks[i].join(" and "), f.gives));
                        }
                        let r = ui.label(egui::RichText::new(c.conditions.join(", ")).small());
                        if !hints[i].is_empty() {
                            r.on_hover_text(&hints[i]);
                        }
                        if c.reaction_used {
                            ui.label(egui::RichText::new("⟲").weak()).on_hover_text("Reaction used this round");
                        }
                        if let Some(t) = &inspired[i] {
                            ui.label(egui::RichText::new("🎵").weak()).on_hover_text(t);
                        }
                        if let Some(t) = &auras[i] {
                            ui.label(egui::RichText::new("🛡").weak()).on_hover_text(t);
                        }
                        if !spelled[i].is_empty() {
                            ui.label(egui::RichText::new(format!("✨{}", spelled[i].len())).small().color(crate::ui::theme::ORANGE)).on_hover_text(spelled[i].join("\n"));
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut c.visible, "").on_hover_text("visible to players");
                        if ui.button("✖").clicked() {
                            remove = Some(c.id.clone());
                        }
                    });
                    ui.end_row();
                }
            });
        });
        if let Some(id) = select {
            st.selected = Some(id.clone());
            st.area_origin = id;
        }
        if let Some(id) = remove {
            w.campaign.encounter.remove(&id);
            if st.selected.as_deref() == Some(id.as_str()) {
                st.selected = None;
            }
        }
    });

    if w.campaign.encounter != before {
        sync_pcs(w);
        w.touch();
    }
}

/// How a player character at 0 hit points stands, for the DM.
pub fn death_saves(w: &World, c: &Combatant) -> Option<String> {
    if let Some(sk) = w.sidekick_at(&c.id).filter(|_| c.hp <= 0) {
        if w.sidekick_dead(sk.id) {
            return Some("died".into());
        }
        let stable = c.conditions.iter().any(|x| x == "stable");
        return (!stable).then(|| format!("death saves: {} passed, {} failed", sk.deaths.successes, sk.deaths.failures));
    }
    let CombatantKind::Pc { id } = &c.kind else { return None };
    let ch = w.campaign.character(id).filter(|_| c.hp <= 0)?;
    if ch.is_dead() {
        return Some("died".into());
    }
    if ch.conditions.iter().any(|x| x == "stable") {
        return None;
    }
    Some(format!("death saves: {} passed, {} failed", ch.death_saves.successes, ch.death_saves.failures))
}

/// Copies each player character's hit points and conditions from its
/// combatant back to its character sheet.
pub fn sync_pcs(w: &mut World) {
    let updates: Vec<(String, i32, i32, Vec<String>)> = w
        .campaign
        .encounter
        .combatants
        .iter()
        .filter_map(|c| match &c.kind {
            CombatantKind::Pc { id } => Some((id.clone(), c.hp, c.temp_hp, c.conditions.clone())),
            _ => None,
        })
        .collect();
    for (id, hp, temp, conditions) in updates {
        if let Some(ch) = w.campaign.character_mut(&id) {
            ch.hp.current = hp;
            ch.hp.temp = temp;
            ch.conditions = conditions;
        }
    }
}

/// How hard the fight is: the characters in it against its creatures, updated
/// as either side changes. The rating needs a book's
/// `encounter_difficulty.toml`; without one only the XP shows. `levels` are characters
/// beside the ones in it: the campaign's, for one prepared ahead.
pub fn difficulty(ui: &mut egui::Ui, w: &World, e: &Encounter, levels: &[u32]) {
    use dnd_core::difficulty::Rating;
    let (a, unknown) = w.difficulty_of(e, levels);
    let rated = w.library.difficulty.is_some();
    heading(ui, if rated { "Difficulty" } else { "Experience" });
    let party = levels.len() + e.combatants.iter().filter(|c| matches!(c.kind, CombatantKind::Pc { .. }) || c.summoned.as_ref().is_some_and(|s| s.kept > dnd_core::sidekicks::KEPT)).count();
    let monsters = e.combatants.iter().filter(|c| matches!(c.kind, CombatantKind::Creature { .. }) && !c.with_party()).count();
    if party == 0 || monsters == 0 {
        let what = if rated { "how hard the fight is" } else { "what the fight is worth" };
        ui.label(theme::muted(if party == 0 { format!("Add the party and the creatures to see {what}.") } else { format!("Add creatures to see {what}.") }));
        return;
    }
    if let (Some(rating), Some(table)) = (a.rating, w.library.difficulty.as_ref()) {
        let colour = match rating {
            Rating::Trivial | Rating::Easy => theme::GOOD,
            Rating::Medium => theme::ORANGE,
            Rating::Hard | Rating::Deadly => theme::BAD,
        };
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new(rating.label()).strong().size(20.0).color(colour));
            ui.label(theme::muted(format!("{} XP adjusted (×{} for {monsters} creature{})", a.adjusted, a.multiplier, if monsters == 1 { "" } else { "s" })));
        });
        ui.add(egui::Label::new(table.meaning(rating)).wrap());
        let names = ["Easy", "Medium", "Hard", "Deadly"];
        let line: Vec<String> = names.iter().zip(a.thresholds).map(|(n, t)| format!("{n} {t}")).collect();
        ui.label(theme::muted(format!("This party ({party}): {}", line.join(" · "))).small());
    }
    ui.label(format!("Worth {} XP: {} each", a.xp, a.share));
    if unknown > 0 {
        ui.label(theme::muted(format!("{unknown} combatant{} not counted (typed in, or without XP)", if unknown == 1 { "" } else { "s" })).small());
    }
}

/// A combatant owing a save after massive damage (the optional rule): a
/// button rolls the save and, on a failure, the table; ✖ forgets it.
/// Opportunity attacks that may be taken now: a creature's with its
/// melee attacks, a character's waiting on their player.
pub fn opportunity_rows(ui: &mut egui::Ui, w: &mut dnd_core::World) {
    super::calls::rows(ui, w);
    let offers = w.campaign.encounter.opportunities.clone();
    for o in offers {
        let attacks: Vec<(usize, String)> = match w.campaign.encounter.find(&o.by).map(|c| c.kind.clone()) {
            Some(CombatantKind::Creature { template }) => w.library.creatures.get(&template).map(|cr| cr.actions.iter().enumerate().filter(|(_, a)| a.attack.as_ref().is_some_and(|x| dnd_core::range::Reach::parse(&x.reach).melee > 0)).map(|(i, a)| (i, a.name.clone())).collect()).unwrap_or_default(),
            _ => Vec::new(),
        };
        let pc = w.campaign.encounter.find(&o.by).is_some_and(|c| matches!(c.kind, CombatantKind::Pc { .. }) || w.run_by(&c.id).is_some());
        let (mut take, mut pass) = (None, false);
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new(format!("⚔ {} may attack {} as it leaves its reach", o.by_name, o.against_name)).color(crate::ui::theme::ORANGE));
            if pc {
                ui.label(egui::RichText::new("(their player decides)").weak());
            }
            for (i, name) in &attacks {
                if ui.button(name).on_hover_text("Its opportunity attack: uses its reaction").clicked() {
                    take = Some(*i);
                }
            }
            pass = ui.button("Let it go").clicked();
        });
        if let Some(i) = take {
            if let Err(e) = w.take_opportunity(o.id, i) {
                w.campaign.log(e);
            }
        } else if pass {
            w.let_opportunity_go(o.id);
        }
    }
}

pub fn shock_row(ui: &mut egui::Ui, w: &mut dnd_core::World, id: &str) {
    let Some(m) = w.massive_damage().cloned() else { return };
    if !w.campaign.encounter.find(id).is_some_and(|c| c.shock) {
        return;
    }
    ui.horizontal_wrapped(|ui| {
        let tip = format!("{} ({}): a DC {} {} save; on a failure, a roll on {}", m.name, m.page, m.dc, m.save.to_uppercase(), w.library.extras.get(&m.table).map(|x| x.name.as_str()).unwrap_or("its table"));
        // a character's save is their player's: it waits for them
        let asked = w.waiting_rolls().into_iter().find(|(a, _)| a.effect.as_ref().is_some_and(|e| e.kind == "massive" && e.combatant == id));
        if let Some((_, name)) = asked {
            ui.label(egui::RichText::new(format!("⚡ waiting for {name}'s {} save", m.name)).color(crate::ui::theme::BAD)).on_hover_text(tip);
            return;
        }
        if ui.button(egui::RichText::new(format!("⚡ {} save", m.name)).color(crate::ui::theme::BAD)).on_hover_text(tip).clicked() {
            w.roll_massive_damage(id);
        }
        if ui.small_button("✖").on_hover_text("No save after all").clicked() {
            if let Some(c) = w.campaign.encounter.find_mut(id) {
                c.shock = false;
            }
        }
    });
}

/// The paladins' auras on a character: "Aura of Protection +3, Aura of
/// Courage (from Borin)".
fn aura_text(w: &dnd_core::World, character: &str) -> Option<String> {
    let a = w.aura_on(character);
    let mut parts = Vec::new();
    if a.protection > 0 {
        parts.push(format!("Aura of Protection +{} to saves", a.protection));
    }
    if a.courage {
        parts.push("Aura of Courage (can't be frightened)".to_string());
    }
    if a.devotion {
        parts.push("Aura of Devotion (can't be charmed)".to_string());
    }
    if parts.is_empty() {
        return None;
    }
    let from = if a.from.is_empty() { String::new() } else { format!(" from {}", a.from.join(", ")) };
    Some(format!("{}{from}", parts.join(", ")))
}

/// Breath weapons, legendary actions and the like, and picking who for.
fn actions(ui: &mut egui::Ui, w: &mut World, st: &mut EncounterState, by: &str) {
    use crate::ui::casting::{panel, Ask};
    if let Some(out) = crate::manual::finished("act") {
        st.last_result = out.unwrap_or_else(|e| e);
        st.act = None;
    }
    if st.act.as_ref().is_some_and(|a| a.by != by) {
        st.act = None;
    }
    if let Some(c) = &mut st.act {
        match crate::ui::theme::card().show(ui, |ui| panel(c, w, &Default::default(), ui)).inner {
            Ask::Nothing => {}
            Ask::Close => st.act = None,
            Ask::Cast => {
                let mut c = c.clone();
                let what = c.spell(w).map(|s| s.name).unwrap_or_default();
                crate::manual::start(w, "act", what, move |w| c.cast(w, &Default::default()));
            }
        }
        return;
    }
    sidekick_row(ui, w, st, by);
    if let Some((d, way)) = crate::ui::deeds::rows(ui, w, &mut st.deeds, by) {
        begin_act(w, st, by, &d, way);
    }
}

/// What a sidekick can do besides its attacks: its class's features, Help,
/// a death save.
fn sidekick_row(ui: &mut egui::Ui, w: &mut World, st: &mut EncounterState, by: &str) {
    if let Some(out) = crate::manual::finished("sidekick_fight") {
        st.last_result = out.unwrap_or_else(|e| e);
    }
    let Some(sk) = w.sidekick_at(by).cloned() else { return };
    ui.horizontal_wrapped(|ui| {
        ui.label(theme::muted("Sidekick:").small());
        for m in w.sidekick_moves(sk.id) {
            let aimed = !m.target || !st.target.is_empty();
            let why = if m.not_now.is_empty() { "Pick a target first" } else { &m.not_now };
            if ui.add_enabled(m.not_now.is_empty() && aimed, egui::Button::new(&m.label)).on_hover_text(&m.text).on_disabled_hover_text(why).clicked() {
                let target = m.target.then(|| st.target.clone());
                crate::ui::dm_sidekicks::roll(w, "sidekick_fight", sk.id, &sk.name, &m.label, &m.action, target);
            }
        }
    });
}

/// On to the next one (with Manual dice, what recharges is rolled at the
/// start of a turn).
pub fn next_turn(w: &mut World) {
    crate::manual::start(w, "next_turn", "The next turn".to_string(), |w| {
        w.next_turn();
        Ok(String::new())
    });
    let _ = crate::manual::finished("next_turn");
}

/// Aim it on the map, or tick who it is used on when it has no place there.
fn begin_act(w: &World, st: &mut EncounterState, by: &str, d: &dnd_core::creature_actions::Deed, way: dnd_core::creature_actions::Way) {
    let c = crate::ui::casting::Casting::for_act(w, &w.map_view(&dnd_core::view::Viewer::Dm), by, d, way);
    st.selected = Some(by.to_string());
    if c.from_list {
        st.act = Some(c);
    } else {
        st.to_map = Some(c);
    }
}

/// Legendary Resistance: each creature that just failed a save and could
/// succeed instead, with the DM's choice.
pub fn legendary_rows(ui: &mut egui::Ui, w: &mut dnd_core::World) {
    let offers: Vec<(String, String, String)> = w.campaign.encounter.combatants.iter().filter_map(|c| c.legendary_offer.as_ref().map(|o| (c.id.clone(), c.name.clone(), o.source.clone()))).collect();
    for (id, name, source) in offers {
        // a sidekick's: the save is rolled again
        if let Some(sk) = w.sidekick_at(&id).map(|s| s.name.clone()) {
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new(format!("{sk} failed its save against {source}")).color(crate::ui::theme::ORANGE));
                if ui.button("Roll it again").on_hover_text("Its class's feature; the new roll stands").clicked() {
                    let who = id.clone();
                    crate::manual::start(w, "sidekick_fight", format!("{sk}: the save again"), move |w| w.reroll_save(&who));
                }
                if ui.button("Let it fail").clicked() {
                    w.legendary_pass(&id);
                }
            });
            continue;
        }
        let Some((left, max)) = w.legendary_left(&id) else { continue };
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new(format!("{name} failed its save against {source}: Legendary Resistance, {left} of {max} left")).color(crate::ui::theme::ORANGE));
            if ui.button("Succeed instead").on_hover_text("Puts it back as it was, then the save lands as made").clicked() {
                if let Err(e) = w.legendary_succeed(&id) {
                    w.campaign.log(e);
                }
            }
            if ui.button("Let it fail").clicked() {
                w.legendary_pass(&id);
            }
        });
    }
}
