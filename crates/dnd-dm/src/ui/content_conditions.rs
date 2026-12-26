//! The Content screen's Conditions tab: the SRD's conditions to read, and
//! homebrew conditions with rules of their own to make and change (see
//! `dnd_core::conditions`), kept in their pack's `conditions.toml`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::app::DmApp;
use crate::ui::content::homebrew_dir;
use crate::ui::id_combo;
use crate::ui::theme::{self, section};
use dnd_core::conditions::{Condition, EndSave, Saves};
use eframe::egui;

#[derive(Default)]
pub struct ConditionsState {
    /// The condition open: its key.
    pub open: String,
    /// The working copy of a homebrew one.
    pub draft: Option<Condition>,
    pub new_name: String,
    pub said: String,
    pub confirm_delete: bool,
}

/// "made-up daze" → "Made-up daze".
fn title(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

fn strs(v: &[(&str, &str)]) -> Vec<(String, String)> {
    v.iter().map(|(k, n)| (k.to_string(), n.to_string())).collect()
}

const ABILITIES: [(&str, &str); 6] = [("str", "Strength"), ("dex", "Dexterity"), ("con", "Constitution"), ("int", "Intelligence"), ("wis", "Wisdom"), ("cha", "Charisma")];

/// Write the conditions of one file, with `c` put in place of the one
/// keyed `old` (or added), or taken out (`c` None).
pub fn write(file: &Path, old: &str, c: Option<&Condition>) -> anyhow::Result<()> {
    let mut list: Vec<Condition> = match std::fs::read_to_string(file) {
        Ok(t) => dnd_core::conditions::parse(&t)?,
        Err(_) => Vec::new(),
    };
    match list.iter().position(|x| x.key() == old) {
        Some(i) => match c {
            Some(c) => list[i] = c.clone(),
            None => {
                list.remove(i);
            }
        },
        None => list.extend(c.cloned()),
    }
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(file, dnd_core::conditions::to_toml(&list)?)?;
    Ok(())
}

/// The editor of a homebrew condition. Whether anything changed.
fn editor(ui: &mut egui::Ui, c: &mut Condition) -> bool {
    let before = c.clone();
    ui.horizontal(|ui| {
        ui.label(theme::muted("Name"));
        ui.add(theme::line_edit(&mut c.name).desired_width(220.0));
    });
    ui.label(theme::muted("What it says"));
    ui.add(egui::TextEdit::multiline(&mut c.description).desired_rows(3).desired_width(f32::INFINITY));
    section(ui, "What it does");
    let mut includes = c.includes.join(", ");
    ui.horizontal_wrapped(|ui| {
        ui.label(theme::muted("Also carries"));
        if ui.add(theme::line_edit(&mut includes).desired_width(260.0).hint_text("incapacitated, prone")).on_hover_text("Built-in conditions it puts on with it, and takes off with it").changed() {
            c.includes = includes.split(',').map(|x| x.trim().to_lowercase()).filter(|x| !x.is_empty()).collect();
        }
    });
    let edge = strs(&[("advantage", "advantage"), ("disadvantage", "disadvantage")]);
    ui.horizontal_wrapped(|ui| {
        ui.label(theme::muted("Its attacks"));
        id_combo(ui, "cond_attacks", &mut c.attacks, &edge, "— as usual —");
        ui.label(theme::muted("Attacks against it"));
        id_combo(ui, "cond_attacked", &mut c.attacked, &edge, "— as usual —");
        ui.label(theme::muted("Its checks"));
        id_combo(ui, "cond_checks", &mut c.checks, &edge, "— as usual —");
    });
    // saves: one word for all, or one for each
    let save_words = strs(&[("advantage", "advantage"), ("disadvantage", "disadvantage"), ("fail", "fail")]);
    let mut each: BTreeMap<String, String> = match &c.saves {
        Saves::Each(m) => m.clone(),
        Saves::All(s) if !s.is_empty() => [("all".to_string(), s.clone())].into(),
        _ => BTreeMap::new(),
    };
    ui.horizontal_wrapped(|ui| {
        ui.label(theme::muted("Saves: all"));
        let mut all = each.get("all").cloned().unwrap_or_default();
        if id_combo(ui, "cond_save_all", &mut all, &save_words, "—") {
            each.insert("all".into(), all);
        }
        for (k, name) in ABILITIES {
            ui.label(theme::muted(name));
            let mut v = each.get(k).cloned().unwrap_or_default();
            if id_combo(ui, ("cond_save", k), &mut v, &save_words, "—") {
                each.insert(k.into(), v);
            }
        }
    });
    each.retain(|_, v| !v.is_empty());
    c.saves = match (each.len(), each.get("all")) {
        (0, _) => Saves::default(),
        (1, Some(all)) => Saves::All(all.clone()),
        _ => Saves::Each(each),
    };
    ui.horizontal_wrapped(|ui| {
        ui.label(theme::muted("Speed"));
        id_combo(ui, "cond_speed", &mut c.speed, &strs(&[("zero", "0"), ("half", "half")]), "— as usual —");
        ui.label(theme::muted("Damage at the start of its turns"));
        ui.add(theme::line_edit(&mut c.turn_start_damage).desired_width(120.0).hint_text("1d4 necrotic"));
    });
    ui.horizontal_wrapped(|ui| {
        let mut on = c.turn_end_save.is_some();
        if ui.checkbox(&mut on, "A save at the end of its turns ends it").changed() {
            c.turn_end_save = on.then(|| EndSave { ability: "con".into(), dc: 12 });
        }
        if let Some(s) = c.turn_end_save.as_mut() {
            let abilities: Vec<(String, String)> = ABILITIES.iter().map(|(k, n)| (k.to_string(), n.to_string())).collect();
            id_combo(ui, "cond_end_ability", &mut s.ability, &abilities, "—");
            ui.label(theme::muted("DC"));
            ui.add(egui::DragValue::new(&mut s.dc).range(1..=30));
        }
    });
    ui.label(theme::muted("While it holds (a character's sheet, a creature's numbers):").small());
    crate::ui::editors::modifiers(ui, &mut c.modifiers);
    *c != before
}

pub fn show(app: &mut DmApp, ui: &mut egui::Ui) {
    let lib = app.world.read().unwrap().library.clone();
    let homebrew = homebrew_dir(app);
    let srd: Vec<String> = lib.rules.conditions.iter().filter(|k| !lib.condition_rules.contains_key(*k) && dnd_core::rule_book::condition(&lib, k).is_some()).cloned().collect();
    egui::SidePanel::left("conditions_list").resizable(true).default_width(260.0).frame(egui::Frame::new().fill(theme::BG).inner_margin(8.0)).show_inside(ui, |ui| {
        let st = &mut app.content.conditions;
        egui::ScrollArea::vertical().id_salt("conditions_scroll").show(ui, |ui| {
            section(ui, "Homebrew");
            if lib.condition_rules.is_empty() {
                ui.label(theme::muted("None yet: add one below."));
            }
            for (key, c) in &lib.condition_rules {
                let book = if c.book.is_empty() { String::new() } else { format!("  ({})", c.book) };
                if ui.selectable_label(st.open == *key, format!("{}{book}", c.name)).clicked() {
                    st.open = key.clone();
                    st.draft = Some(c.clone());
                    st.confirm_delete = false;
                    st.said.clear();
                }
            }
            ui.horizontal(|ui| {
                ui.add(theme::line_edit(&mut st.new_name).desired_width(150.0).hint_text("a new condition"));
                if ui.add_enabled(!st.new_name.trim().is_empty(), egui::Button::new("➕ Add")).clicked() {
                    let c = Condition { name: st.new_name.trim().to_string(), ..Default::default() };
                    let key = c.key();
                    if lib.condition_rules.contains_key(&key) || srd.contains(&key) {
                        st.said = format!("There is already a condition called {}", c.name);
                    } else {
                        match write(&homebrew.join(dnd_core::conditions::FILE), &key, Some(&c)) {
                            Ok(()) => {
                                st.open = key;
                                st.draft = Some(c);
                                st.new_name.clear();
                                st.said = "Added to your homebrew's conditions.toml".into();
                                app.world.write().unwrap().reload_content();
                            }
                            Err(e) => st.said = e.to_string(),
                        }
                    }
                }
            });
            section(ui, "The SRD's");
            for k in &srd {
                if ui.selectable_label(st.open == *k, title(k)).clicked() {
                    st.open = k.clone();
                    st.draft = None;
                    st.said.clear();
                }
            }
        });
    });
    let st = &mut app.content.conditions;
    // a homebrew condition always opens in its editor
    if st.draft.is_none() {
        st.draft = lib.condition_rules.get(&st.open).cloned();
    }
    egui::ScrollArea::vertical().id_salt("condition_open").show(ui, |ui| {
        if !st.said.is_empty() {
            ui.label(theme::accent(&st.said).small());
        }
        let Some(draft) = st.draft.as_mut() else {
            if st.open.is_empty() {
                ui.label(theme::muted("The SRD's conditions to read, and your own with rules of their own: pick one on the left, or add one."));
            } else {
                ui.label(egui::RichText::new(title(&st.open)).strong().size(20.0).color(theme::ORANGE));
                ui.label(dnd_core::rule_book::condition_hint(&lib, &st.open));
                ui.label(theme::muted("Built in: the app applies it. Make a homebrew condition to add one of your own.").small());
            }
            return;
        };
        let old = st.open.clone();
        let source: PathBuf = lib.condition_rules.get(&old).map(|c| c.source.clone()).unwrap_or_else(|| homebrew.join(dnd_core::conditions::FILE));
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(&draft.name).strong().size(20.0).color(theme::ORANGE));
            ui.label(theme::muted(source.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()).small());
        });
        let changed = editor(ui, draft);
        let rules = draft.rules_line();
        if !rules.is_empty() {
            ui.label(theme::accent(rules));
        }
        ui.separator();
        let mut save = false;
        let mut delete = false;
        ui.horizontal(|ui| {
            save = ui.button("Save").clicked();
            if st.confirm_delete {
                if ui.add(egui::Button::new("Confirm delete").fill(theme::BAD)).clicked() {
                    delete = true;
                }
                if ui.button("Cancel").clicked() {
                    st.confirm_delete = false;
                }
            } else if ui.button("🗑 Delete").clicked() {
                st.confirm_delete = true;
            }
            if changed {
                ui.label(theme::accent("unsaved changes").small());
            }
        });
        if save && !draft.name.trim().is_empty() {
            let c = draft.clone();
            match write(&source, &old, Some(&c)) {
                Ok(()) => {
                    st.open = c.key();
                    st.said = format!("Saved {}", c.name);
                    app.world.write().unwrap().reload_content();
                }
                Err(e) => st.said = e.to_string(),
            }
        } else if delete {
            match write(&source, &old, None) {
                Ok(()) => {
                    st.said = format!("Deleted {}", draft.name);
                    st.open.clear();
                    st.draft = None;
                    st.confirm_delete = false;
                    app.world.write().unwrap().reload_content();
                }
                Err(e) => st.said = e.to_string(),
            }
        }
    });
}
