//! Form editors for every content kind. The TOML file stays the source of
//! truth; these forms just make it painless to fill in.

use crate::ui::theme::{self, section};
use crate::ui::{id_combo, list_edit};
use dnd_core::model::*;
use dnd_core::Library;
use eframe::egui;
use std::collections::BTreeMap;

pub const SIZES: [&str; 6] = ["Tiny", "Small", "Medium", "Large", "Huge", "Gargantuan"];
pub const ITEM_KINDS: [&str; 12] = ["weapon", "armor", "shield", "gear", "consumable", "wondrous", "tool", "ammunition", "mount", "vehicle", "service", "trade"];
pub const RARITIES: [&str; 7] = ["", "common", "uncommon", "rare", "very rare", "legendary", "artifact"];
pub const SCHOOLS: [&str; 8] = ["abjuration", "conjuration", "divination", "enchantment", "evocation", "illusion", "necromancy", "transmutation"];
pub const WEAPON_PROPS: [&str; 10] = ["finesse", "light", "heavy", "two_handed", "thrown", "reach", "ammunition", "loading", "versatile", "special"];
pub const COMMON_TARGETS: [&str; 28] = [
    "ability.str", "ability.dex", "ability.con", "ability.int", "ability.wis", "ability.cha",
    "save.str", "save.dex", "save.con", "save.int", "save.wis", "save.cha", "save.all",
    "skill.perception", "skill.stealth", "skill.all", "ac", "ac.base", "hp.max", "hp.per_level",
    "initiative", "speed", "darkvision", "attack.melee", "attack.ranged", "damage.all", "spell.dc", "proficiency.skill.perception",
];

// ------------------------------------------------------------------ small widgets

pub fn row(ui: &mut egui::Ui, label: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        ui.add_sized([130.0, 20.0], egui::Label::new(theme::muted(label)).halign(egui::Align::RIGHT));
        add(ui);
    });
}

pub fn text(ui: &mut egui::Ui, label: &str, v: &mut String) {
    row(ui, label, |ui| {
        ui.add(crate::ui::theme::line_edit(v).desired_width(f32::INFINITY));
    });
}

pub fn text_w(ui: &mut egui::Ui, label: &str, v: &mut String, width: f32) {
    row(ui, label, |ui| {
        ui.add(crate::ui::theme::line_edit(v).desired_width(width));
    });
}

pub fn multiline(ui: &mut egui::Ui, label: &str, v: &mut String, rows: usize) {
    ui.label(theme::muted(label));
    ui.add(egui::TextEdit::multiline(v).desired_rows(rows).desired_width(f32::INFINITY));
}

pub fn num_u32(ui: &mut egui::Ui, label: &str, v: &mut u32, range: std::ops::RangeInclusive<u32>) {
    row(ui, label, |ui| {
        ui.add(egui::DragValue::new(v).range(range));
    });
}

pub fn choice(ui: &mut egui::Ui, label: &str, v: &mut String, options: &[&str]) {
    row(ui, label, |ui| {
        egui::ComboBox::from_id_salt(label).selected_text(if v.is_empty() { "—" } else { v.as_str() }).show_ui(ui, |ui| {
            for o in options {
                ui.selectable_value(v, o.to_string(), if o.is_empty() { "—" } else { *o });
            }
        });
    });
}

/// Chip list with an "add" box. Enter or + adds.
pub fn chips(ui: &mut egui::Ui, label: &str, list: &mut Vec<String>, suggestions: &[&str]) {
    let id = ui.id().with(label).with("chips");
    row(ui, label, |ui| {
        ui.horizontal_wrapped(|ui| {
            let mut remove = None;
            for (i, s) in list.iter().enumerate() {
                if ui.add(egui::Button::new(format!("{s}  ✖")).small().fill(theme::ORANGE_FAINT)).clicked() {
                    remove = Some(i);
                }
            }
            if let Some(i) = remove {
                list.remove(i);
            }
            let mut buf: String = ui.data_mut(|d| d.get_temp(id).unwrap_or_default());
            let r = ui.add(crate::ui::theme::line_edit(&mut buf).desired_width(110.0).hint_text("add…"));
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if (ui.button("+").clicked() || enter) && !buf.trim().is_empty() {
                list.push(buf.trim().to_string());
                buf.clear();
                r.request_focus();
            }
            if !suggestions.is_empty() {
                egui::ComboBox::from_id_salt(id.with("sugg")).selected_text("…").width(40.0).show_ui(ui, |ui| {
                    for s in suggestions {
                        if !list.iter().any(|x| x == s) && ui.selectable_label(false, *s).clicked() {
                            list.push(s.to_string());
                        }
                    }
                });
            }
            ui.data_mut(|d| d.insert_temp(id, buf));
        });
    });
}

/// Checkbox grid for skill keys.
pub fn skill_picker(ui: &mut egui::Ui, label: &str, list: &mut Vec<String>, lib: &Library) {
    ui.label(theme::muted(label));
    ui.horizontal_wrapped(|ui| {
        for s in &lib.rules.skills {
            let mut on = list.contains(&s.key);
            if ui.checkbox(&mut on, &s.name).changed() {
                if on {
                    list.push(s.key.clone());
                } else {
                    list.retain(|k| k != &s.key);
                }
            }
        }
    });
}

pub fn ability_picker(ui: &mut egui::Ui, label: &str, list: &mut Vec<String>) {
    row(ui, label, |ui| {
        for k in ABILITY_KEYS {
            let mut on = list.iter().any(|x| x == k);
            if ui.checkbox(&mut on, k.to_uppercase()).changed() {
                if on {
                    list.push(k.to_string());
                } else {
                    list.retain(|x| x != k);
                }
            }
        }
    });
}

pub fn abilities(ui: &mut egui::Ui, ab: &mut Abilities) {
    row(ui, "Abilities", |ui| {
        for k in ABILITY_KEYS {
            ui.label(theme::muted(k.to_uppercase()));
            // 0 for an object (a ship, a siege weapon): it has none
            ui.add(egui::DragValue::new(ab.get_mut(k).unwrap()).range(0..=30));
        }
    });
}

/// key -> number map (speeds, saves, skills).
pub fn map_i32(ui: &mut egui::Ui, label: &str, map: &mut BTreeMap<String, i32>, suggestions: &[String]) {
    let id = ui.id().with(label).with("map");
    row(ui, label, |ui| {
        ui.horizontal_wrapped(|ui| {
            let keys: Vec<String> = map.keys().cloned().collect();
            for k in keys {
                ui.label(&k);
                ui.add(egui::DragValue::new(map.get_mut(&k).unwrap()));
                if ui.button("✖").clicked() {
                    map.remove(&k);
                }
            }
            let mut buf: String = ui.data_mut(|d| d.get_temp(id).unwrap_or_default());
            let r = ui.add(crate::ui::theme::line_edit(&mut buf).desired_width(100.0).hint_text("key…"));
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if (ui.button("+").clicked() || enter) && !buf.trim().is_empty() {
                map.entry(buf.trim().to_string()).or_insert(0);
                buf.clear();
            }
            if !suggestions.is_empty() {
                egui::ComboBox::from_id_salt(id.with("s")).selected_text("…").width(40.0).show_ui(ui, |ui| {
                    for s in suggestions {
                        if !map.contains_key(s) && ui.selectable_label(false, s).clicked() {
                            map.insert(s.clone(), 0);
                        }
                    }
                });
            }
            ui.data_mut(|d| d.insert_temp(id, buf));
        });
    });
}

pub fn map_u32(ui: &mut egui::Ui, label: &str, map: &mut BTreeMap<String, u32>, suggestions: &[&str]) {
    let mut tmp: BTreeMap<String, i32> = map.iter().map(|(k, v)| (k.clone(), *v as i32)).collect();
    let sugg: Vec<String> = suggestions.iter().map(|s| s.to_string()).collect();
    map_i32(ui, label, &mut tmp, &sugg);
    *map = tmp.into_iter().map(|(k, v)| (k, v.max(0) as u32)).collect();
}

// ------------------------------------------------------------------ modifiers & features

pub fn modifiers(ui: &mut egui::Ui, list: &mut Vec<Modifier>) {
    let mut remove = None;
    if !list.is_empty() {
        egui::Grid::new(ui.id().with("mods")).num_columns(7).spacing([6.0, 3.0]).show(ui, |ui| {
            for h in ["Target", "Op", "Value", "Condition", "Note", "", ""] {
                ui.label(theme::muted(h).small());
            }
            ui.end_row();
            for (i, m) in list.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.add(crate::ui::theme::line_edit(&mut m.target).desired_width(140.0));
                    egui::ComboBox::from_id_salt(("tgt", i)).selected_text("…").width(36.0).show_ui(ui, |ui| {
                        for t in COMMON_TARGETS {
                            if ui.selectable_label(false, t).clicked() {
                                m.target = t.to_string();
                            }
                        }
                    });
                });
                egui::ComboBox::from_id_salt(("op", i)).selected_text(format!("{:?}", m.op).to_lowercase()).width(92.0).show_ui(ui, |ui| {
                    for op in [ModOp::Add, ModOp::Set, ModOp::Max, ModOp::Min, ModOp::Mul, ModOp::Grant, ModOp::Expertise, ModOp::Advantage, ModOp::Disadvantage, ModOp::Note] {
                        ui.selectable_value(&mut m.op, op, format!("{op:?}").to_lowercase());
                    }
                });
                ui.add(crate::ui::theme::line_edit(&mut m.value).desired_width(90.0).hint_text("2 · level"));
                ui.add(crate::ui::theme::line_edit(&mut m.condition).desired_width(110.0).hint_text("armored"));
                ui.add(crate::ui::theme::line_edit(&mut m.note).desired_width(120.0));
                ui.label("");
                if ui.button("✖").clicked() {
                    remove = Some(i);
                }
                ui.end_row();
            }
        });
    }
    if let Some(i) = remove {
        list.remove(i);
    }
    if ui.button("➕ modifier").clicked() {
        list.push(Modifier { target: "ac".into(), op: ModOp::Add, value: "1".into(), ..Default::default() });
    }
}

pub fn attack(ui: &mut egui::Ui, a: &mut Attack) {
    ui.horizontal_wrapped(|ui| {
        ui.label(theme::muted("to hit"));
        ui.add(egui::DragValue::new(&mut a.to_hit));
        ui.label(theme::muted("reach/range"));
        ui.add(crate::ui::theme::line_edit(&mut a.reach).desired_width(150.0).hint_text("reach 5 ft., one target"));
        ui.label(theme::muted("damage"));
        ui.add(crate::ui::theme::line_edit(&mut a.damage).desired_width(80.0).hint_text("1d6 + 2"));
        ui.add(crate::ui::theme::line_edit(&mut a.damage_type).desired_width(90.0).hint_text("slashing"));
        ui.label(theme::muted("extra"));
        ui.add(crate::ui::theme::line_edit(&mut a.extra).desired_width(140.0).hint_text("plus 2d6 fire")).on_hover_text("More damage on every hit, rolled with it: plus 2d6 fire. Anything else you write here is shown as a note.");
    });
}

/// What a feature says and what it does in play.
fn feature_play(ui: &mut egui::Ui, salt: impl std::hash::Hash + Copy, f: &mut Feature, with_attack: bool) {
    ui.add(egui::TextEdit::multiline(&mut f.description).desired_rows(2).desired_width(f32::INFINITY).hint_text("What it does"));
    if !with_attack {
        ui.horizontal(|ui| {
            ui.label(theme::muted("Choice: options tag"));
            ui.add(crate::ui::theme::line_edit(&mut f.options).desired_width(170.0).hint_text("e.g. fighting_style"))
                .on_hover_text("The character picks from the feats carrying this tag (and the tag `option`). Leave empty for no choice.");
            ui.label(theme::muted("how many"));
            ui.add(crate::ui::theme::line_edit(&mut f.choose).desired_width(120.0).hint_text("1 (formula)"));
            ui.label(theme::muted("only if already"));
            ui.add(crate::ui::theme::line_edit(&mut f.if_already).desired_width(120.0).hint_text("e.g. save.wis"))
                .on_hover_text("A proficiency this feature gives (skill.persuasion, save.wis). The choice is only offered to a character who already has it from something else.");
        });
        list_edit(ui, "Granted spells (ids; always prepared, unlock as the spell level becomes castable)", &mut f.spells);
        ui.horizontal(|ui| {
            ui.label(theme::muted("In a fight"));
            fight_cost(ui, (salt, "action"), &mut f.action);
        });
    }
    works_like(ui, (salt, "like"), &mut f.works_like, &mut f.works_like_with);
    what_it_does(ui, (salt, "does"), &mut f.effect, &mut f.uses_from, &f.description);
}

/// How often a feature can be used.
fn feature_uses(ui: &mut egui::Ui, salt: impl std::hash::Hash + Copy, f: &mut Feature) {
    ui.label(theme::muted("Uses"));
    ui.add(crate::ui::theme::line_edit(&mut f.uses).desired_width(90.0).hint_text("formula"));
    ui.label(theme::muted("Recharge"));
    egui::ComboBox::from_id_salt(("rech", salt)).selected_text(if f.recharge.is_empty() { "—" } else { f.recharge.as_str() }).width(110.0).show_ui(ui, |ui| {
        for r in ["", "short_rest", "long_rest", "dawn", "recharge 5-6", "recharge 6"] {
            ui.selectable_value(&mut f.recharge, r.to_string(), if r.is_empty() { "—" } else { r });
        }
    });
}

/// Editable list of features (traits / class features / creature actions).
pub fn features(ui: &mut egui::Ui, label: &str, list: &mut Vec<Feature>, level_label: Option<&str>, with_attack: bool) {
    section(ui, label);
    let mut remove = None;
    let mut swap: Option<(usize, usize)> = None;
    let n = list.len();
    for (i, f) in list.iter_mut().enumerate() {
        let title = if f.name.is_empty() { format!("{label} #{}", i + 1) } else { f.name.clone() };
        let header = if level_label.is_some() { format!("{title}   (level {})", f.level) } else { title };
        egui::CollapsingHeader::new(egui::RichText::new(header).strong()).id_salt((label, i)).default_open(f.name.is_empty()).show(ui, |ui| {
            theme::card().show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(theme::muted("Name"));
                    ui.add(crate::ui::theme::line_edit(&mut f.name).desired_width(220.0));
                    if let Some(l) = level_label {
                        ui.label(theme::muted(l));
                        ui.add(egui::DragValue::new(&mut f.level).range(1..=20));
                    }
                    feature_uses(ui, (label, i), f);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("✖ remove").clicked() {
                            remove = Some(i);
                        }
                        if i + 1 < n && ui.button("▼").clicked() {
                            swap = Some((i, i + 1));
                        }
                        if i > 0 && ui.button("▲").clicked() {
                            swap = Some((i, i - 1));
                        }
                    });
                });
                feature_play(ui, (label, i), f, with_attack);
                if with_attack {
                    let mut has = f.attack.is_some();
                    if ui.checkbox(&mut has, "Attack roll").changed() {
                        f.attack = if has { Some(Attack::default()) } else { None };
                    }
                    if let Some(a) = f.attack.as_mut() {
                        attack(ui, a);
                    }
                }
                ui.label(theme::muted("Modifiers").small());
                modifiers(ui, &mut f.modifiers);
            });
        });
    }
    if let Some(i) = remove {
        list.remove(i);
    }
    if let Some((a, b)) = swap {
        list.swap(a, b);
    }
    if ui.add(theme::primary(&format!("➕ Add {}", label.trim_end_matches('s').to_lowercase()))).clicked() {
        list.push(Feature { level: 1, ..Default::default() });
    }
}

fn hidden_box(ui: &mut egui::Ui, hidden: &mut bool) {
    ui.checkbox(hidden, "Hidden from players").on_hover_text("Player apps will not see this entry at all");
}

fn spellcasting(ui: &mut egui::Ui, sc: &mut Option<Spellcasting>, class_hint: &str) {
    section(ui, "Spellcasting");
    let mut has = sc.is_some();
    if ui.checkbox(&mut has, "Has spellcasting").changed() {
        *sc = if has {
            Some(Spellcasting { ability: "int".into(), progression: "full".into(), prepared: format!("max(1, int_mod + class.{class_hint}.level)"), ..Default::default() })
        } else {
            None
        };
    }
    if let Some(s) = sc.as_mut() {
        row(ui, "Ability", |ui| {
            for k in ["int", "wis", "cha"] {
                crate::ui::theme::choice(ui, &mut s.ability, k.to_string(), k.to_uppercase());
            }
        });
        choice(ui, "Progression", &mut s.progression, &["full", "half", "third", "pact", "none"]);
        text(ui, "Prepared formula", &mut s.prepared);
        row(ui, "Cantrips by level", |ui| {
            let mut t = s.cantrips_known.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(",");
            if ui.add(crate::ui::theme::line_edit(&mut t).desired_width(f32::INFINITY).hint_text("3,3,3,4,4,…")).changed() {
                s.cantrips_known = t.split(',').filter_map(|x| x.trim().parse().ok()).collect();
            }
        });
        row(ui, "Spells known by level", |ui| {
            let mut t = s.spells_known.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(",");
            if ui.add(crate::ui::theme::line_edit(&mut t).desired_width(f32::INFINITY).hint_text("leave empty for prepared casters")).changed() {
                s.spells_known = t.split(',').filter_map(|x| x.trim().parse().ok()).collect();
            }
        });
        row(ui, "", |ui| {
            ui.checkbox(&mut s.ritual_casting, "Ritual casting");
        });
        text_w(ui, "Focus", &mut s.focus, 200.0);
        chips(ui, "Extra spell lists", &mut s.spell_lists, &[]);
    }
}

// ------------------------------------------------------------------ per-kind forms

pub fn species(ui: &mut egui::Ui, s: &mut Species) {
    section(ui, "Basics");
    text_w(ui, "Name", &mut s.name, 300.0);
    choice(ui, "Size", &mut s.size, &SIZES);
    num_u32(ui, "Speed (ft)", &mut s.speed, 0..=120);
    map_u32(ui, "Other speeds", &mut s.speeds, &["fly", "swim", "climb", "burrow"]);
    num_u32(ui, "Darkvision (ft)", &mut s.darkvision, 0..=300);
    chips(ui, "Languages", &mut s.languages, &["Common", "Elvish", "Dwarvish", "Halfling", "Draconic", "Giant", "Gnomish", "Goblin", "Orc", "Infernal", "Celestial", "Sylvan", "Undercommon"]);
    chips(ui, "Tags", &mut s.tags, &[]);
    row(ui, "", |ui| hidden_box(ui, &mut s.hidden));
    multiline(ui, "Description", &mut s.description, 3);
    section(ui, "Ability bonuses & other modifiers");
    modifiers(ui, &mut s.modifiers);
    features(ui, "Traits", &mut s.traits, Some("Character level"), false);
}

pub fn class(ui: &mut egui::Ui, c: &mut Class, lib: &Library) {
    section(ui, "Basics");
    text_w(ui, "Name", &mut c.name, 300.0);
    row(ui, "Hit die", |ui| {
        for d in [6u32, 8, 10, 12] {
            crate::ui::theme::choice(ui, &mut c.hit_die, d, format!("d{d}"));
        }
    });
    ability_picker(ui, "Primary abilities", &mut c.primary_abilities);
    ability_picker(ui, "Saving throws", &mut c.saving_throws);
    chips(ui, "Armor", &mut c.armor_proficiencies, &["light", "medium", "heavy", "shields"]);
    chips(ui, "Weapons", &mut c.weapon_proficiencies, &["simple", "martial", "dagger", "quarterstaff", "light_crossbow", "shortsword", "longsword", "rapier", "hand_crossbow"]);
    chips(ui, "Tools", &mut c.tool_proficiencies, &["thieves' tools", "herbalism kit", "musical instrument"]);
    row(ui, "Skill choices", |ui| {
        ui.label(theme::muted("choose"));
        ui.add(egui::DragValue::new(&mut c.skill_choices.count).range(0..=10));
        ui.label(theme::muted("from (none = any)"));
    });
    skill_picker(ui, "", &mut c.skill_choices.from, lib);
    chips(ui, "Starting equipment", &mut c.starting_equipment, &[]);
    num_u32(ui, "Subclass at level", &mut c.subclass_level, 1..=20);
    text_w(ui, "Subclass label", &mut c.subclass_label, 220.0);
    row(ui, "ASI levels", |ui| {
        let mut t = c.asi_levels.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(",");
        if ui.add(crate::ui::theme::line_edit(&mut t).desired_width(200.0)).changed() {
            c.asi_levels = t.split(',').filter_map(|x| x.trim().parse().ok()).collect();
        }
    });
    text(ui, "Multiclass prereq.", &mut c.multiclass_prerequisite);
    chips(ui, "Tags", &mut c.tags, &[]);
    row(ui, "", |ui| hidden_box(ui, &mut c.hidden));
    multiline(ui, "Description", &mut c.description, 3);
    let id = c.id.clone();
    spellcasting(ui, &mut c.spellcasting, &id);
    section(ui, "Always-on modifiers");
    modifiers(ui, &mut c.modifiers);
    features(ui, "Features", &mut c.features, Some("Class level"), false);
}

pub fn subclass(ui: &mut egui::Ui, s: &mut Subclass, lib: &Library) {
    section(ui, "Basics");
    text_w(ui, "Name", &mut s.name, 300.0);
    row(ui, "Parent class", |ui| {
        id_combo(ui, "subclass_parent", &mut s.class, &lib.list(Kind::Class), "— class —");
    });
    chips(ui, "Tags", &mut s.tags, &[]);
    row(ui, "", |ui| hidden_box(ui, &mut s.hidden));
    multiline(ui, "Description", &mut s.description, 3);
    let hint = s.class.clone();
    spellcasting(ui, &mut s.spellcasting, &hint);
    section(ui, "Always-on modifiers");
    modifiers(ui, &mut s.modifiers);
    features(ui, "Features", &mut s.features, Some("Class level"), false);
}

pub fn background(ui: &mut egui::Ui, b: &mut Background, lib: &Library) {
    section(ui, "Basics");
    text_w(ui, "Name", &mut b.name, 300.0);
    skill_picker(ui, "Skill proficiencies", &mut b.skill_proficiencies, lib);
    row(ui, "Skill choices", |ui| {
        ui.label(theme::muted("choose"));
        ui.add(egui::DragValue::new(&mut b.skill_choices.count).range(0..=5));
        ui.label(theme::muted("more from (none = any)"));
    });
    skill_picker(ui, "", &mut b.skill_choices.from, lib);
    chips(ui, "Tool proficiencies", &mut b.tool_proficiencies, &["thieves' tools", "gaming set", "musical instrument", "vehicles (land)", "disguise kit", "forgery kit"]);
    row(ui, "Tool choices", |ui| {
        ui.label(theme::muted("choose"));
        ui.add(egui::DragValue::new(&mut b.tool_choices.count).range(0..=5));
        ui.label(theme::muted("more from (none = any)"));
    });
    let tool_names: Vec<&str> = lib.rules.tools.iter().map(|t| t.name.as_str()).collect();
    chips(ui, "Choose tools from", &mut b.tool_choices.from, &tool_names);
    chips(ui, "Languages", &mut b.languages, &["Common", "Elvish", "Dwarvish"]);
    num_u32(ui, "Language choices", &mut b.language_choices, 0..=5);
    chips(ui, "Starting equipment", &mut b.starting_equipment, &[]);
    chips(ui, "Tags", &mut b.tags, &[]);
    row(ui, "", |ui| hidden_box(ui, &mut b.hidden));
    multiline(ui, "Description", &mut b.description, 3);
    section(ui, "Feature");
    let mut has = b.feature.is_some();
    if ui.checkbox(&mut has, "Has a background feature").changed() {
        b.feature = if has { Some(Feature { level: 1, ..Default::default() }) } else { None };
    }
    if let Some(f) = b.feature.as_mut() {
        theme::card().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(theme::muted("Name"));
                ui.add(theme::line_edit(&mut f.name).desired_width(220.0));
                feature_uses(ui, "bg_feature", f);
            });
            feature_play(ui, "bg_feature", f, false);
            ui.label(theme::muted("Modifiers").small());
            modifiers(ui, &mut f.modifiers);
        });
    }
    section(ui, "Modifiers");
    modifiers(ui, &mut b.modifiers);
}

pub fn item(ui: &mut egui::Ui, it: &mut Item, lib: &Library) {
    section(ui, "Basics");
    text_w(ui, "Name", &mut it.name, 300.0);
    choice(ui, "Kind", &mut it.kind, &ITEM_KINDS);
    text_w(ui, "Cost", &mut it.cost, 120.0);
    row(ui, "Weight (lb)", |ui| {
        ui.add(egui::DragValue::new(&mut it.weight).speed(0.5).range(0.0..=5000.0));
    });
    choice(ui, "Rarity", &mut it.rarity, &RARITIES);
    power(ui, it, lib);
    row(ui, "", |ui| {
        ui.checkbox(&mut it.requires_attunement, "Requires attunement");
        ui.checkbox(&mut it.cursed, "Cursed").on_hover_text("Whoever attunes to it is cursed: they can't end the attunement or let it go until the curse is removed. A \"Curse.\" paragraph in the description does the same.");
        hidden_box(ui, &mut it.hidden);
    });
    if it.requires_attunement {
        text_w(ui, "Attunement by", &mut it.attunement_by, 220.0);
    }
    attunement_questions(ui, it, lib);
    chips(ui, "Tags", &mut it.tags, &[]);
    multiline(ui, "Description", &mut it.description, 3);
    understood(ui, it, lib);

    section(ui, "Weapon stats");
    let mut has = it.weapon.is_some();
    if ui.checkbox(&mut has, "Is a weapon").changed() {
        it.weapon = if has { Some(Weapon { damage: "1d6".into(), damage_type: "slashing".into(), category: "simple".into(), kind: "melee".into(), ..Default::default() }) } else { None };
        if has && it.kind == "gear" {
            it.kind = "weapon".into();
        }
    }
    if let Some(w) = it.weapon.as_mut() {
        row(ui, "Damage", |ui| {
            ui.add(crate::ui::theme::line_edit(&mut w.damage).desired_width(70.0));
            egui::ComboBox::from_id_salt("dmgtype").selected_text(if w.damage_type.is_empty() { "type" } else { w.damage_type.as_str() }).width(120.0).show_ui(ui, |ui| {
                for t in &lib.rules.damage_types {
                    ui.selectable_value(&mut w.damage_type, t.clone(), t);
                }
            });
            ui.label(theme::muted("versatile"));
            ui.add(crate::ui::theme::line_edit(&mut w.versatile).desired_width(60.0).hint_text("1d10"));
            ui.label(theme::muted("magic bonus"));
            ui.add(egui::DragValue::new(&mut w.bonus).range(-3..=5));
        });
        row(ui, "Category", |ui| {
            for c in ["simple", "martial"] {
                crate::ui::theme::choice(ui, &mut w.category, c.to_string(), c);
            }
            ui.separator();
            for k in ["melee", "ranged"] {
                crate::ui::theme::choice(ui, &mut w.kind, k.to_string(), k);
            }
            ui.label(theme::muted("range"));
            ui.add(crate::ui::theme::line_edit(&mut w.range).desired_width(80.0).hint_text("80/320"));
        });
        chips(ui, "Properties", &mut w.properties, &WEAPON_PROPS);
        firearm(ui, w);
    }

    section(ui, "Armor stats");
    let mut has_a = it.armor.is_some();
    if ui.checkbox(&mut has_a, "Is armor or a shield").changed() {
        it.armor = if has_a { Some(Armor { base_ac: 11, category: "light".into(), ..Default::default() }) } else { None };
        if has_a && it.kind == "gear" {
            it.kind = "armor".into();
        }
    }
    if let Some(a) = it.armor.as_mut() {
        row(ui, "Base AC", |ui| {
            ui.add(egui::DragValue::new(&mut a.base_ac).range(0..=30));
            ui.label(theme::muted("magic bonus"));
            ui.add(egui::DragValue::new(&mut a.bonus).range(-3..=5));
        });
        row(ui, "Category", |ui| {
            for c in ["light", "medium", "heavy", "shield"] {
                if crate::ui::theme::choice(ui, &mut a.category, c.to_string(), c).clicked() {
                    a.dex_cap = match c {
                        "light" => None,
                        "medium" => Some(2),
                        _ => Some(0),
                    };
                    if c == "shield" {
                        it.kind = "shield".into();
                    }
                }
            }
        });
        row(ui, "Dex bonus cap", |ui| {
            let mut capped = a.dex_cap.is_some();
            if ui.checkbox(&mut capped, "capped").changed() {
                a.dex_cap = if capped { Some(2) } else { None };
            }
            if let Some(c) = a.dex_cap.as_mut() {
                ui.add(egui::DragValue::new(c).range(0..=10));
            }
        });
        row(ui, "Str requirement", |ui| {
            ui.add(egui::DragValue::new(&mut a.strength_requirement).range(0..=30));
            ui.checkbox(&mut a.stealth_disadvantage, "Stealth disadvantage");
        });
    }

    section(ui, "Modifiers while equipped");
    modifiers(ui, &mut it.modifiers);
    use_effect(ui, it, lib);
    item_charges(ui, it, lib);
    explosive(ui, it, lib);
    if !it.rarity.is_empty() || !it.base.is_empty() {
        change_it(ui, it, lib);
    }
}

pub fn feat(ui: &mut egui::Ui, f: &mut Feat) {
    section(ui, "Basics");
    text_w(ui, "Name", &mut f.name, 300.0);
    text(ui, "Prerequisite", &mut f.prerequisite);
    chips(ui, "Tags", &mut f.tags, &[]);
    row(ui, "", |ui| {
        ui.label(theme::muted("Tag a class option with `option` plus the word its feature offers (e.g. fighting_style)."));
    });
    row(ui, "", |ui| hidden_box(ui, &mut f.hidden));
    multiline(ui, "Description", &mut f.description, 4);
    list_edit(ui, "Granted spells (ids)", &mut f.spells);
    row(ui, "In a fight", |ui| fight_cost(ui, "feat_action", &mut f.action));
    works_like(ui, "feat_like", &mut f.works_like, &mut f.works_like_with);
    section(ui, "Modifiers");
    modifiers(ui, &mut f.modifiers);
}

/// A setting's own feature: a dark bargain, a curse, a tarot card's boon.
pub fn setting_feature(ui: &mut egui::Ui, f: &mut SettingFeature, lib: &Library) {
    section(ui, "Basics");
    text_w(ui, "Name", &mut f.name, 300.0);
    text_w(ui, "Category", &mut f.category, 300.0);
    // the categories other entries use, to keep one spelling
    let mut used: Vec<&str> = lib.setting_features.values().map(|x| x.category.trim()).filter(|c| !c.is_empty()).collect();
    used.sort_unstable();
    used.dedup();
    if !used.is_empty() {
        row(ui, "", |ui| {
            ui.horizontal_wrapped(|ui| {
                for c in used {
                    if ui.small_button(c).clicked() {
                        f.category = c.to_string();
                    }
                }
            });
        });
    }
    text(ui, "Prerequisite", &mut f.prerequisite);
    chips(ui, "Tags", &mut f.tags, &[]);
    row(ui, "", |ui| hidden_box(ui, &mut f.hidden));
    multiline(ui, "Description", &mut f.description, 5);
    multiline(ui, "Cost / drawback", &mut f.cost, 2);
    list_edit(ui, "Granted spells (ids)", &mut f.spells);
    text_w(ui, "Spells cast with", &mut f.spellcasting_ability, 120.0);
    row(ui, "In a fight", |ui| fight_cost(ui, "sf_action", &mut f.action));
    section(ui, "Modifiers");
    modifiers(ui, &mut f.modifiers);
    features(ui, "What it gives (picks, uses, attacks)", &mut f.features, None, true);
}

pub fn spell(ui: &mut egui::Ui, s: &mut Spell, lib: &Library) {
    section(ui, "Basics");
    text_w(ui, "Name", &mut s.name, 300.0);
    row(ui, "Level", |ui| {
        ui.add(egui::DragValue::new(&mut s.level).range(0..=9));
        ui.label(theme::muted(if s.level == 0 { "(cantrip)" } else { "" }));
    });
    choice(ui, "School", &mut s.school, &SCHOOLS);
    text_w(ui, "Casting time", &mut s.casting_time, 260.0);
    text_w(ui, "Range", &mut s.range, 260.0);
    text_w(ui, "Components", &mut s.components, 260.0);
    text_w(ui, "Duration", &mut s.duration, 260.0);
    row(ui, "", |ui| {
        ui.checkbox(&mut s.concentration, "Concentration");
        ui.checkbox(&mut s.ritual, "Ritual");
        ui.checkbox(&mut s.attack, "Spell attack roll");
        hidden_box(ui, &mut s.hidden);
    });
    let classes: Vec<&str> = lib.classes.keys().map(|k| k.as_str()).collect();
    chips(ui, "Classes", &mut s.classes, &classes);
    section(ui, "Effect");
    row(ui, "Damage", |ui| {
        ui.add(crate::ui::theme::line_edit(&mut s.damage).desired_width(120.0).hint_text("8d6"));
        egui::ComboBox::from_id_salt("sp_dmgtype").selected_text(if s.damage_type.is_empty() { "type" } else { s.damage_type.as_str() }).width(120.0).show_ui(ui, |ui| {
            ui.selectable_value(&mut s.damage_type, String::new(), "—");
            for t in &lib.rules.damage_types {
                ui.selectable_value(&mut s.damage_type, t.clone(), t);
            }
        });
        ui.label(theme::muted("each slot above"));
        ui.add(theme::line_edit(&mut s.upcast).desired_width(80.0).hint_text("none")).on_hover_text("Damage or healing added for each slot level above the spell's own, such as 1d6");
    });
    row(ui, "Healing", |ui| {
        ui.add(theme::line_edit(&mut s.heal).desired_width(120.0).hint_text("none")).on_hover_text("Such as 1d8 + mod; mod is the caster's spellcasting modifier");
        ui.label(theme::muted("temporary HP"));
        ui.add(theme::line_edit(&mut s.temp_hp).desired_width(120.0).hint_text("none")).on_hover_text("Such as 1d4 + 4; slot is the slot level it is cast with");
        ui.label(theme::muted("raises the dead with"));
        ui.add(theme::line_edit(&mut s.revive).desired_width(50.0).hint_text("none")).on_hover_text("Hit points a dead target comes back to life with, such as 1; max for all of them");
    });
    row(ui, "Saving throw", |ui| {
        crate::ui::theme::choice(ui, &mut s.save, String::new(), "none");
        for k in ABILITY_KEYS {
            crate::ui::theme::choice(ui, &mut s.save, k.to_string(), k.to_uppercase());
        }
        if !s.save.is_empty() {
            ui.checkbox(&mut s.save_half, "half damage on a save");
        }
    });
    row(ui, "Area", |ui| {
        let mut has = s.area.is_some();
        if ui.checkbox(&mut has, "has an area").changed() {
            s.area = if has { Some(Area { shape: "sphere".into(), size: 20, width: None }) } else { None };
        }
        if let Some(a) = s.area.as_mut() {
            egui::ComboBox::from_id_salt("shape").selected_text(a.shape.clone()).width(90.0).show_ui(ui, |ui| {
                for sh in ["sphere", "cube", "cone", "line", "cylinder"] {
                    ui.selectable_value(&mut a.shape, sh.to_string(), sh);
                }
            });
            ui.add(egui::DragValue::new(&mut a.size).range(5..=1000).speed(5).suffix(" ft"));
            if a.shape == "line" {
                let mut w = a.width.unwrap_or(5);
                ui.label(theme::muted("width"));
                if ui.add(egui::DragValue::new(&mut w).range(1..=100).speed(1).suffix(" ft")).changed() {
                    a.width = Some(w);
                }
            }
        }
    });
    row(ui, "Conditions", |ui| {
        ui.add(theme::line_edit(&mut s.condition).desired_width(200.0).hint_text("none")).on_hover_text("Such as frightened, or prone, poisoned. On a failed save, or on each target when there is no save. They end with the spell.");
        if !s.save.is_empty() {
            ui.checkbox(&mut s.repeat_save, "save again each turn").on_hover_text("At the end of each of its turns; a success ends it");
        }
        ui.label(theme::muted("weapon hits add"));
        ui.add(theme::line_edit(&mut s.mark).desired_width(60.0).hint_text("none")).on_hover_text("Dice, such as 1d6, the caster's weapon hits add against the spell's target");
    });
    row(ui, "While it lasts", |ui| {
        ui.vertical(|ui| {
            ui.label(theme::muted("On its targets, such as ac add 2, or attack.all add 1d4").small());
            modifiers(ui, &mut s.modifiers);
        });
    });
    row(ui, "Works like", |ui| {
        let options: Vec<(String, String)> = Spell::LIKE.iter().map(|n| (n.to_string(), n.to_string())).collect();
        id_combo(ui, "sp_like", &mut s.works_like, &options, "— no other spell —");
        ui.label(theme::muted("what changes that spell (its invocations) changes this one too").small());
    });
    spell_on_the_map(ui, s);
    chips(ui, "Tags", &mut s.tags, &[]);
    multiline(ui, "Description", &mut s.description, 5);
    multiline(ui, "At higher levels", &mut s.higher_levels, 2);
}

/// How a spell looks when it goes off, whether it stays, and it playing.
fn spell_on_the_map(ui: &mut egui::Ui, s: &mut Spell) {
    use dnd_core::spellfx;
    // what the app picks by itself, to say it in the list
    let auto = spellfx::look_of(&Spell { animation: String::new(), ..s.clone() });
    let auto_stays = spellfx::stays(&Spell { stays: None, ..s.clone() });
    row(ui, "Animation", |ui| {
        let label = |l: &str| l[..1].to_uppercase() + &l[1..];
        let known = spellfx::LOOKS.contains(&s.animation.as_str());
        egui::ComboBox::from_id_salt("sp_look").selected_text(if known { label(&s.animation) } else { format!("Automatic ({auto})") }).width(170.0).height(320.0).show_ui(ui, |ui| {
            if ui.selectable_label(!known, format!("Automatic ({auto})")).clicked() {
                s.animation.clear();
            }
            let mut looks = spellfx::LOOKS.to_vec();
            looks.sort_unstable();
            for l in looks {
                ui.selectable_value(&mut s.animation, l.to_string(), label(l));
            }
        })
        .response
        .on_hover_text("How it looks going off on the map. Automatic goes by its damage type, name and school");
        if spellfx::area_of(s).is_some() {
            let name = |v: Option<bool>| match v {
                Some(true) => "Stays on the map".to_string(),
                Some(false) => "Over at once".to_string(),
                None => format!("Automatic ({})", if auto_stays { "stays" } else { "over at once" }),
            };
            egui::ComboBox::from_id_salt("sp_stays").selected_text(name(s.stays)).width(180.0).show_ui(ui, |ui| {
                for v in [None, Some(true), Some(false)] {
                    ui.selectable_value(&mut s.stays, v, name(v));
                }
            })
            .response
            .on_hover_text("Whether its area stays on the map, like fog or a web, until its caster stops concentrating, its time is up or you end it. Automatic goes by its duration and description");
        }
    });
    row(ui, "", |ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width().clamp(120.0, 416.0), 224.0), egui::Sense::hover());
        if ui.is_rect_visible(rect) {
            let time = ui.input(|i| i.time);
            dnd_mapview::spells::preview(ui.painter(), rect, s, time);
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
        }
    });
    if !s.picture.is_empty() {
        row(ui, "", |ui| {
            ui.label(theme::muted("On the map its picture is used as well.").small());
        });
    }
}

pub fn creature(ui: &mut egui::Ui, c: &mut Creature, lib: &Library) {
    section(ui, "Basics");
    text_w(ui, "Name", &mut c.name, 300.0);
    row(ui, "Size / type", |ui| {
        egui::ComboBox::from_id_salt("csize").selected_text(c.size.clone()).width(110.0).show_ui(ui, |ui| {
            for s in SIZES {
                ui.selectable_value(&mut c.size, s.to_string(), s);
            }
        });
        ui.add(crate::ui::theme::line_edit(&mut c.kind).desired_width(180.0).hint_text("humanoid (goblinoid)"));
        ui.label(theme::muted("alignment"));
        ui.add(crate::ui::theme::line_edit(&mut c.alignment).desired_width(140.0));
    });
    row(ui, "Armor class", |ui| {
        ui.add(egui::DragValue::new(&mut c.ac).range(0..=40));
        ui.add(crate::ui::theme::line_edit(&mut c.ac_note).desired_width(200.0).hint_text("natural armor"));
    });
    row(ui, "Hit points", |ui| {
        ui.add(egui::DragValue::new(&mut c.hp).range(0..=2000));
        ui.add(crate::ui::theme::line_edit(&mut c.hp_formula).desired_width(120.0).hint_text("2d8 + 2"));
        if ui.button("average from formula").clicked() && !c.hp_formula.is_empty() {
            if let Ok(r) = dnd_core::expr::eval(&c.hp_formula, &dnd_core::expr::Env::new(), dnd_core::expr::Mode::Average, None) {
                c.hp = r.value.floor() as i32;
            }
        }
    });
    row(ui, "Challenge", |ui| {
        ui.add(crate::ui::theme::line_edit(&mut c.cr).desired_width(50.0).hint_text("1/4"));
        ui.label(theme::muted("XP"));
        ui.add(egui::DragValue::new(&mut c.xp).range(0..=200000).speed(10));
        ui.label(theme::muted(format!("PB {}", crate::ui::bonus(c.proficiency_bonus()))));
    });
    map_u32(ui, "Speed", &mut c.speed, &["walk", "fly", "swim", "climb", "burrow"]);
    abilities(ui, &mut c.abilities);
    let keys: Vec<String> = ABILITY_KEYS.iter().map(|k| k.to_string()).collect();
    map_i32(ui, "Save bonuses", &mut c.saves, &keys);
    let skills: Vec<String> = lib.rules.skills.iter().map(|s| s.key.clone()).collect();
    map_i32(ui, "Skill bonuses", &mut c.skills, &skills);
    let dt: Vec<&str> = lib.rules.damage_types.iter().map(|s| s.as_str()).collect();
    chips(ui, "Vulnerabilities", &mut c.damage_vulnerabilities, &dt);
    chips(ui, "Resistances", &mut c.damage_resistances, &dt);
    chips(ui, "Immunities", &mut c.damage_immunities, &dt);
    let conds: Vec<&str> = lib.rules.conditions.iter().map(|s| s.as_str()).collect();
    chips(ui, "Condition immunities", &mut c.condition_immunities, &conds);
    if dnd_core::Creature::THRESHOLD_KINDS.iter().any(|k| c.kind.to_lowercase().contains(k)) {
        row(ui, "Damage threshold", |ui| {
            ui.add(egui::DragValue::new(&mut c.threshold).range(0..=200));
            dnd_mapview::help::text(ui, "For a vehicle, a building or a siege weapon: a hit doing less damage than this does nothing to it.");
        });
    }
    chips(ui, "Senses", &mut c.senses, &["darkvision 60 ft.", "darkvision 120 ft.", "blindsight 10 ft.", "tremorsense 60 ft.", "truesight 60 ft."]);
    chips(ui, "Languages", &mut c.languages, &["Common", "Goblin", "Orc", "Giant", "Draconic", "Abyssal", "Infernal", "Undercommon"]);
    let spells: Vec<&str> = lib.spells.keys().map(|k| k.as_str()).collect();
    chips(ui, "Spells", &mut c.spells, &spells);
    chips(ui, "Tags", &mut c.tags, &[]);
    row(ui, "", |ui| hidden_box(ui, &mut c.hidden));
    multiline(ui, "Description / lore", &mut c.description, 3);
    features(ui, "Traits", &mut c.traits, None, false);
    features(ui, "Actions", &mut c.actions, None, true);
    features(ui, "Bonus actions", &mut c.bonus_actions, None, true);
    features(ui, "Reactions", &mut c.reactions, None, true);
    multiline(ui, "Legendary actions: how many, and when", &mut c.legendary_text, 2);
    features(ui, "Legendary actions", &mut c.legendary_actions, None, true);
}

/// A book's own deck, table or list: how it is used, and its entries, each
/// with its text, a picture and notes for the DM.
pub fn extra(ui: &mut egui::Ui, x: &mut Extra, pics: &mut crate::ui::pictures::PicCtx) {
    use crate::ui::pictures::Slot;
    text(ui, "Name", &mut x.name);
    multiline(ui, "What it is and how it is used", &mut x.description, 3);
    row(ui, "Used as", |ui| {
        for m in ExtraMode::ALL {
            if theme::chip(ui, x.mode == m, m.label()).clicked() {
                x.mode = m;
            }
        }
    });
    ui.label(theme::muted(match x.mode {
        ExtraMode::List => "Entries to read and pick from.",
        ExtraMode::Deck => "Draw one at random; drawn ones stay out until shuffled back.",
        ExtraMode::Table => "Roll the dice; each entry covers the rolls written beside it (\"4\" or \"1-3\").",
    }));
    if x.mode == ExtraMode::Table {
        let auto = Extra { die: String::new(), ..x.clone() }.table_die();
        row(ui, "Dice", |ui| {
            ui.add(theme::line_edit(&mut x.die).hint_text(format!("{auto} (from the rolls)")).desired_width(140.0));
        });
    }
    let mut dm_only = x.hidden;
    row(ui, "Who may read it", |ui| {
        if theme::chip(ui, dm_only, "DM only").clicked() {
            dm_only = true;
        }
        if theme::chip(ui, !dm_only, "Players too").clicked() {
            dm_only = false;
        }
    });
    x.hidden = dm_only;
    if !x.hidden {
        ui.label(theme::muted("Players read it in their app's Browse, once its book is turned on. DM notes never reach them."));
    }
    chips(ui, "Tags", &mut x.tags, &[]);

    section(ui, &format!("Entries ({})", x.entries.len()));
    let (mut remove, mut up) = (None, None);
    let n = x.entries.len();
    for (i, e) in x.entries.iter_mut().enumerate() {
        egui::Frame::group(ui.style()).corner_radius(6.0).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                if x.mode == ExtraMode::Table {
                    ui.add(theme::line_edit(&mut e.roll).hint_text("roll").desired_width(56.0));
                }
                // the buttons from the right, the name in what is left
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("🗑").on_hover_text("Remove this entry").clicked() {
                        remove = Some(i);
                    }
                    if ui.add_enabled(i + 1 < n, egui::Button::new("⬇").small()).on_hover_text("Move down").clicked() {
                        up = Some(i + 1);
                    }
                    if ui.add_enabled(i > 0, egui::Button::new("⬆").small()).on_hover_text("Move up").clicked() {
                        up = Some(i);
                    }
                    ui.add(theme::line_edit(&mut e.name).hint_text("name").desired_width(ui.available_width()));
                });
            });
            ui.add(egui::TextEdit::multiline(&mut e.text).hint_text("what it says").desired_rows(2).desired_width(f32::INFINITY));
            ui.add(egui::TextEdit::multiline(&mut e.dm_notes).hint_text("DM notes (never shown to players)").desired_rows(1).desired_width(f32::INFINITY));
            ui.horizontal(|ui| {
                pics.thumb(ui, &e.picture, 56.0);
                let armed = *pics.slot == Slot::ExtraEntry(i);
                if armed {
                    ui.label(theme::accent("Now drop a picture on the window"));
                    if ui.small_button("Cancel").clicked() {
                        *pics.slot = Slot::Main;
                    }
                } else if ui.small_button(if e.picture.is_empty() { "🖼 Add picture" } else { "🖼 Change picture" }).clicked() {
                    *pics.slot = Slot::ExtraEntry(i);
                }
                if !e.picture.is_empty() && ui.small_button("Remove picture").on_hover_text("The file stays in the book's folder").clicked() {
                    e.picture.clear();
                }
            });
        });
    }
    if let Some(i) = remove {
        x.entries.remove(i);
        *pics.slot = Slot::Main;
    }
    if let Some(i) = up {
        x.entries.swap(i - 1, i);
        *pics.slot = Slot::Main;
    }
    if ui.button("➕ Add entry").clicked() {
        // a table's next row starts after the last one
        let next = x.entries.iter().filter_map(|e| e.rolls()).map(|(_, b)| b + 1).max().unwrap_or(1);
        let roll = if x.mode == ExtraMode::Table { next.to_string() } else { String::new() };
        x.entries.push(ExtraEntry { roll, ..Default::default() });
    }
}

/// Dispatch to the right form. Returns nothing; the caller diffs the entry.
pub fn entry_form(ui: &mut egui::Ui, e: &mut Entry, lib: &Library, pics: &mut crate::ui::pictures::PicCtx) {
    match e {
        Entry::Species(x) => species(ui, x),
        Entry::Class(x) => class(ui, x, lib),
        Entry::Subclass(x) => subclass(ui, x, lib),
        Entry::Background(x) => background(ui, x, lib),
        Entry::Item(x) => item(ui, x, lib),
        Entry::Feat(x) => feat(ui, x),
        Entry::Spell(x) => spell(ui, x, lib),
        Entry::Creature(x) => creature(ui, x, lib),
        Entry::SettingFeature(x) => setting_feature(ui, x, lib),
        Entry::Extra(x) => extra(ui, x, pics),
    }
}

/// A blank entry of the given kind.
pub fn blank(kind: Kind, id: &str, name: &str) -> Entry {
    let id = id.to_string();
    let name = name.to_string();
    match kind {
        Kind::Species => Entry::Species(Species { id, name, size: "Medium".into(), speed: 30, languages: vec!["Common".into()], ..Default::default() }),
        Kind::Class => Entry::Class(Class { id, name, hit_die: 8, subclass_level: 3, asi_levels: vec![4, 8, 12, 16, 19], ..Default::default() }),
        Kind::Subclass => Entry::Subclass(Subclass { id, name, ..Default::default() }),
        Kind::Background => Entry::Background(Background { id, name, ..Default::default() }),
        Kind::Item => Entry::Item(Item { id, name, kind: "gear".into(), ..Default::default() }),
        Kind::Feat => Entry::Feat(Feat { id, name, ..Default::default() }),
        Kind::Spell => Entry::Spell(Spell { id, name, level: 1, casting_time: "1 action".into(), range: "60 feet".into(), components: "V, S".into(), duration: "Instantaneous".into(), ..Default::default() }),
        Kind::Creature => Entry::Creature(Creature { id, name, size: "Medium".into(), ac: 10, hp: 10, cr: "1/4".into(), speed: [("walk".to_string(), 30u32)].into_iter().collect(), ..Default::default() }),
        Kind::SettingFeature => Entry::SettingFeature(SettingFeature { id, name, ..Default::default() }),
        // DM only until the DM lets players read it
        Kind::Extra => Entry::Extra(Extra { id, name, mode: ExtraMode::Table, hidden: true, ..Default::default() }),
    }
}

/// Unused-import guard for `list_edit` kept for other modules.
#[allow(dead_code)]
fn _keep(ui: &mut egui::Ui, v: &mut Vec<String>) {
    list_edit(ui, "", v);
}

/// What using a feature or feat costs in a fight; one that costs an action,
/// bonus action or reaction is listed on the player's Combat tab.
fn fight_cost(ui: &mut egui::Ui, salt: impl std::hash::Hash, action: &mut String) {
    let options: Vec<(String, String)> = [("action", "Action"), ("bonus_action", "Bonus action"), ("reaction", "Reaction"), ("free", "Free (no action needed)"), ("passive", "Always on")].iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    id_combo(ui, salt, action, &options, "— no action —");
}

// ------------------------------------------------------------------ making magic items

/// The rarity's limits (a book's `item_power.toml`), and what goes past them.
fn power(ui: &mut egui::Ui, it: &mut Item, lib: &Library) {
    use dnd_core::item_power;
    let Some(c) = item_power::check(lib, it) else { return };
    row(ui, "", |ui| {
        ui.label(theme::muted(&c.limits).small());
    });
    for o in &c.over {
        row(ui, "", |ui| {
            ui.colored_label(theme::ORANGE, format!("⚠ {o}"));
        });
    }
    if let Some(f) = &c.fits {
        row(ui, "", |ui| {
            if item_power::RARITY_ORDER.contains(&f.as_str()) {
                ui.label(theme::muted(format!("What it gives fits {f}.")));
                if ui.small_button(format!("Make it {f}")).clicked() {
                    it.rarity = f.clone();
                }
            } else {
                ui.label(theme::muted("What it gives is past the table: an artifact, or less of it."));
            }
        });
    }
}

/// Whether it should need attunement: two questions, after the book's
/// rules of thumb.
fn attunement_questions(ui: &mut egui::Ui, it: &mut Item, lib: &Library) {
    if it.rarity.is_empty() || it.rarity == "artifact" && it.requires_attunement {
        return;
    }
    let key = egui::Id::new(("attunement_questions", it.id.clone()));
    let (mut passed, mut stacks) = ui.data(|d| d.get_temp::<(bool, bool)>(key)).unwrap_or((false, dnd_core::item_power::bonus_like_others(lib, it)));
    row(ui, "Attunement?", |ui| {
        ui.vertical(|ui| {
            ui.checkbox(&mut passed, "Passing it around the party for its lasting benefit would be a problem");
            ui.checkbox(&mut stacks, "It gives a bonus other items give too (so they'd be collected)");
            match (passed || stacks, it.requires_attunement) {
                (true, false) => {
                    ui.horizontal(|ui| {
                        ui.colored_label(theme::ORANGE, "It should need attunement.");
                        if ui.small_button("Require attunement").clicked() {
                            it.requires_attunement = true;
                        }
                    });
                }
                (false, true) => {
                    ui.label(theme::muted("Neither: it may not need attunement."));
                }
                _ => {}
            }
        });
    });
    ui.data_mut(|d| d.insert_temp(key, (passed, stacks)));
}

/// Changing a magic item: another form, another damage type, or joined
/// with another item.
fn change_it(ui: &mut egui::Ui, it: &mut Item, lib: &Library) {
    use dnd_core::item_power;
    section(ui, "Change it");
    row(ui, "", |ui| {
        ui.label(theme::muted("These change this item: use Make a variant first to keep the one it came from.").small());
    });
    // another form
    let mut forms: Vec<&Item> = lib.items.values().filter(|f| f.is_mundane() && (f.weapon.is_some() || f.armor.is_some())).collect();
    forms.sort_by(|a, b| a.name.cmp(&b.name));
    row(ui, if it.base.is_empty() { "Another form" } else { "Made from" }, |ui| {
        if !it.base.is_empty() {
            ui.add(crate::ui::theme::line_edit(&mut it.base).desired_width(160.0)).on_hover_text("What it can be made from: weapon, sword, axe, armor, shield, light, melee, slashing, or an item id; commas for alternatives");
        }
        egui::ComboBox::from_id_salt("item_form").selected_text(if it.base.is_empty() { "— a weapon or armor —" } else { "— or just one —" }).height(320.0).show_ui(ui, |ui| {
            for f in forms {
                if ui.selectable_label(false, &f.name).clicked() {
                    *it = item_power::with_form(it, f);
                }
            }
        });
    });
    // another damage type
    let key = egui::Id::new("item_damage_swap");
    let (mut from, mut to) = ui.data(|d| d.get_temp::<(String, String)>(key)).unwrap_or_default();
    if from.is_empty() {
        from = it.weapon.as_ref().map(|w| w.damage_type.clone()).filter(|t| !t.is_empty()).or_else(|| lib.rules.damage_types.iter().find(|t| it.description.to_lowercase().contains(&t.to_lowercase()) || it.modifiers.iter().any(|m| m.target.split('.').any(|p| p == t.as_str()))).cloned()).unwrap_or_default();
    }
    row(ui, "Another damage type", |ui| {
        for (salt, v) in [("dmg_from", &mut from), ("dmg_to", &mut to)] {
            egui::ComboBox::from_id_salt(salt).selected_text(if v.is_empty() { "type" } else { v.as_str() }).width(110.0).show_ui(ui, |ui| {
                for t in &lib.rules.damage_types {
                    ui.selectable_value(v, t.clone(), t);
                }
            });
            if salt == "dmg_from" {
                ui.label("→");
            }
        }
        if ui.add_enabled(!from.is_empty() && !to.is_empty() && from != to, egui::Button::new("Swap")).on_hover_text("In its weapon, its modifiers (resistances) and its description").clicked() {
            *it = item_power::with_damage_type(it, &from, &to);
            from = to.clone();
            to.clear();
        }
    });
    ui.data_mut(|d| d.insert_temp(key, (from, to)));
    // joined with another
    let key = egui::Id::new("item_join_find");
    let mut find = ui.data(|d| d.get_temp::<String>(key)).unwrap_or_default();
    row(ui, "Join with", |ui| {
        ui.add(crate::ui::theme::line_edit(&mut find).hint_text("find a magic item").desired_width(140.0));
        let q = find.to_lowercase();
        let mut magic: Vec<&Item> = lib.items.values().filter(|o| !o.is_mundane() && o.id != it.id && (q.is_empty() || o.name.to_lowercase().contains(&q))).collect();
        magic.sort_by(|a, b| a.name.cmp(&b.name));
        egui::ComboBox::from_id_salt("item_join").selected_text("— another item —").height(320.0).show_ui(ui, |ui| {
            for o in magic.into_iter().take(300) {
                if ui.selectable_label(false, format!("{} ({})", o.name, o.rarity)).on_hover_text("Its description and modifiers are added, and the rarity goes up a step").clicked() {
                    *it = item_power::joined(it, o);
                }
            }
        });
    });
    ui.data_mut(|d| d.insert_temp(key, find));
}

/// "Works like": a feature the app already puts into play that this one
/// does the same as, and the numbers of its own (see `dnd_core::passives::BUILT_INS`).
fn works_like(ui: &mut egui::Ui, salt: impl std::hash::Hash + Copy, like: &mut String, with: &mut Option<dnd_core::model::LikeWith>) {
    ui.horizontal_wrapped(|ui| {
        ui.label(theme::muted("Works like"));
        // the features a character's sheet knows, and the traits a creature's does
        let mut names: Vec<&str> = dnd_core::passives::BUILT_INS.iter().chain(dnd_core::creature_traits::CREATURE_BUILT_INS).copied().collect();
        names.sort_unstable();
        names.dedup();
        let options: Vec<(String, String)> = names.iter().map(|n| (n.to_string(), n.to_string())).collect();
        id_combo(ui, (salt, "combo"), like, &options, "— nothing built in —");
    })
    .response
    .on_hover_text("The app does what that feature does for this one: its Use button, or what it does on its own in play. Its uses are this feature's own.");
    if like.is_empty() {
        *with = None;
        return;
    }
    let w = with.get_or_insert_with(Default::default);
    ui.horizontal_wrapped(|ui| {
        ui.label(theme::muted("its own: class"));
        ui.add(theme::line_edit(&mut w.class).desired_width(90.0).hint_text("whose level"));
        ui.label(theme::muted("dice"));
        ui.add(theme::line_edit(&mut w.dice).desired_width(60.0).hint_text("e.g. 1d6"));
        ui.label(theme::muted("range (ft)"));
        let mut range = if w.range == 0 { String::new() } else { w.range.to_string() };
        if ui.add(theme::line_edit(&mut range).desired_width(50.0)).changed() {
            w.range = range.trim().parse().unwrap_or(0);
        }
        ui.label(theme::muted("damage type"));
        ui.add(theme::line_edit(&mut w.damage_type).desired_width(80.0));
    })
    .response
    .on_hover_text("Leave any empty to keep the built-in feature's own.");
    if *w == Default::default() {
        *with = None;
    }
}

/// "What it does": a feature that acts like a spell when used (its Use
/// button casts it), with Suggest from text to fill it in from the
/// description (see `dnd_core::feature_effects`).
fn what_it_does(ui: &mut egui::Ui, salt: impl std::hash::Hash + Copy, effect: &mut Option<Box<FeatureEffect>>, uses_from: &mut String, description: &str) {
    let id = ui.id().with((salt, "open"));
    let mut open = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(effect.is_some());
    ui.horizontal_wrapped(|ui| {
        if ui.selectable_label(open, if effect.is_some() { "▼ What it does (used like a spell)" } else { "▶ What it does when used" }).clicked() {
            open = !open;
        }
        if ui.small_button("Suggest from text").on_hover_text("Fill these in from the description: a save and its DC, an area or range, damage, healing, conditions, how long. Check them, then save.").clicked() {
            let mut got = dnd_core::feature_effects::suggest(description);
            if let Some(old) = effect.as_ref() {
                // keep what the text doesn't say
                if got.attack.is_empty() {
                    got.attack = old.attack.clone();
                }
                if got.ability.is_empty() {
                    got.ability = old.ability.clone();
                }
                if got.modifiers.is_empty() {
                    got.modifiers = old.modifiers.clone();
                }
            }
            *effect = Some(Box::new(got));
            open = true;
        }
        if effect.is_some() && ui.small_button("✖ none").on_hover_text("It does nothing the app puts into play").clicked() {
            *effect = None;
        }
    });
    ui.data_mut(|d| d.insert_temp(id, open));
    if !open {
        return;
    }
    let Some(e) = effect.as_mut() else {
        if ui.small_button("+ give it an effect").clicked() {
            *effect = Some(Box::default());
        }
        return;
    };
    let strs = |v: &[(&str, &str)]| v.iter().map(|(k, n)| (k.to_string(), n.to_string())).collect::<Vec<_>>();
    let abilities = strs(&[("str", "Strength"), ("dex", "Dexterity"), ("con", "Constitution"), ("int", "Intelligence"), ("wis", "Wisdom"), ("cha", "Charisma")]);
    let field = |ui: &mut egui::Ui, label: &str, text: &mut String, width: f32, hint: &str| {
        ui.label(theme::muted(label));
        ui.add(theme::line_edit(text).desired_width(width).hint_text(hint));
    };
    ui.horizontal_wrapped(|ui| {
        ui.label(theme::muted("for"));
        id_combo(ui, (salt, "targets"), &mut e.targets, &strs(&[("self", "themself"), ("ally", "an ally"), ("creature", "a creature"), ("area", "an area")]), "— from range —");
        field(ui, "range", &mut e.range, 80.0, "Self, Touch, 30 feet");
        ui.label(theme::muted("area"));
        let mut shape = e.area.as_ref().map(|a| a.shape.clone()).unwrap_or_default();
        if id_combo(ui, (salt, "shape"), &mut shape, &strs(&[("sphere", "sphere"), ("cube", "cube"), ("cone", "cone"), ("line", "line"), ("cylinder", "cylinder")]), "— none —") {
            e.area = if shape.is_empty() { None } else { Some(Area { shape, size: e.area.as_ref().map(|a| a.size).unwrap_or(10), width: None }) };
        }
        if let Some(a) = e.area.as_mut() {
            let mut size = a.size.to_string();
            ui.label(theme::muted("ft"));
            if ui.add(theme::line_edit(&mut size).desired_width(40.0)).changed() {
                a.size = size.trim().parse().unwrap_or(a.size);
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.label(theme::muted("save"));
        id_combo(ui, (salt, "save"), &mut e.save, &abilities, "— none —");
        field(ui, "DC", &mut e.dc, 120.0, "spell save DC");
        ui.checkbox(&mut e.save_half, "half on a save");
        field(ui, "attack", &mut e.attack, 100.0, "none, or pb + str_mod");
        ui.label(theme::muted("mod is"));
        id_combo(ui, (salt, "ability"), &mut e.ability, &abilities, "— casting —");
    });
    ui.horizontal_wrapped(|ui| {
        field(ui, "damage", &mut e.damage, 110.0, "2d6 + wis_mod");
        field(ui, "type", &mut e.damage_type, 70.0, "fire");
        field(ui, "heals", &mut e.heal, 100.0, "1d8 + mod");
        field(ui, "temp HP", &mut e.temp_hp, 80.0, "pb + con_mod");
    });
    ui.horizontal_wrapped(|ui| {
        field(ui, "conditions", &mut e.condition, 120.0, "frightened");
        field(ui, "lasts", &mut e.duration, 90.0, "1 minute");
        ui.checkbox(&mut e.repeat_save, "save again each turn");
        ui.checkbox(&mut e.concentration, "concentration");
        field(ui, "weapon hits add", &mut e.mark, 60.0, "1d6");
    });
    ui.horizontal_wrapped(|ui| {
        field(ui, "spends the uses of", uses_from, 150.0, "its own, or Channel Divinity");
    });
    ui.horizontal_wrapped(|ui| {
        ui.label(theme::muted("goes off"));
        let whens = strs(&[("on_hit", "on a weapon hit"), ("hit_taken", "when hit (reaction)"), ("turn_start", "at the start of the turn"), ("turn_end", "at the end of the turn"), ("drop_foe", "on dropping a foe"), ("on_save", "after a save"), ("aura", "always, around them")]);
        id_combo(ui, (salt, "when"), &mut e.when, &whens, "— only when used —");
        if !e.when.is_empty() {
            if matches!(e.when.as_str(), "on_hit" | "hit_taken") {
                id_combo(ui, (salt, "weapon"), &mut e.weapon, &strs(&[("melee", "melee only"), ("ranged", "ranged only")]), "— any weapon —");
            }
            if e.when == "on_save" {
                let mut made = match e.made {
                    Some(true) => "made".to_string(),
                    Some(false) => "failed".to_string(),
                    None => String::new(),
                };
                if id_combo(ui, (salt, "made"), &mut made, &strs(&[("made", "a made save"), ("failed", "a failed save")]), "— either —") {
                    e.made = match made.as_str() {
                        "made" => Some(true),
                        "failed" => Some(false),
                        _ => None,
                    };
                }
            }
            ui.checkbox(&mut e.once_per_turn, "once a turn");
            ui.checkbox(&mut e.reaction, "takes the reaction");
            ui.checkbox(&mut e.ask, "the player chooses")
                .on_hover_text("Offered to the player as ready to use, not done on its own. One that rolls dice outside the player's own roll is offered anyway.");
            field(ui, "only while", &mut e.only_if, 100.0, "raging");
        }
    });
    ui.label(theme::muted("While it lasts, on its targets:").small());
    modifiers(ui, &mut e.modifiers);
}

// ------------------------------------------------------------------ what an item does in play

/// What the app read from the item, and will do in play: seen before the
/// item is handed out.
fn understood(ui: &mut egui::Ui, it: &Item, lib: &Library) {
    // read again only when something changed
    let key = egui::Id::new("item_understood");
    let now = format!("{it:?}");
    let kept: Option<(String, Vec<String>)> = ui.data(|d| d.get_temp(key));
    let lines = match kept {
        Some((was, lines)) if was == now => lines,
        _ => {
            let lines = dnd_core::item_magic::understood(lib, it);
            ui.data_mut(|d| d.insert_temp(key, (now, lines.clone())));
            lines
        }
    };
    row(ui, "In play", |ui| {
        ui.vertical(|ui| {
            if lines.is_empty() {
                ui.label(theme::muted("Nothing beyond its weapon and armor numbers: the rest of its text is yours to play out."));
            }
            for l in &lines {
                ui.label(format!("✔ {l}"));
            }
            ui.label(theme::muted("Read from the description and the boxes below. What isn't listed stays text. Word a power as the rules do: \"you can use an action to… each creature in a 30-foot cone must make a DC 15 Constitution saving throw, taking 5d6 thunder damage on a failed save… can't be used again until the next dawn.\"").small());
        });
    });
}

fn damage_type(ui: &mut egui::Ui, salt: &str, v: &mut String, lib: &Library) {
    egui::ComboBox::from_id_salt(salt).selected_text(if v.is_empty() { "type" } else { v.as_str() }).width(110.0).show_ui(ui, |ui| {
        ui.selectable_value(v, String::new(), "—");
        for t in &lib.rules.damage_types {
            ui.selectable_value(v, t.clone(), t);
        }
    });
}

/// A saving throw and its DC.
fn save_dc(ui: &mut egui::Ui, save: &mut String, dc: &mut i32) {
    crate::ui::theme::choice(ui, save, String::new(), "none");
    for k in ABILITY_KEYS {
        crate::ui::theme::choice(ui, save, k.to_string(), k.to_uppercase());
    }
    if !save.is_empty() {
        ui.label(theme::muted("DC"));
        ui.add(egui::DragValue::new(dc).range(1..=30));
    }
}

/// Magazines, burst fire and ammunition.
fn firearm(ui: &mut egui::Ui, w: &mut Weapon) {
    row(ui, "Reload", |ui| {
        ui.add(egui::DragValue::new(&mut w.reload).range(0..=200)).on_hover_text("Shots before it must be reloaded; 0: it needs no reloading");
        ui.label(theme::muted("shots"));
        ui.label(theme::muted("ammunition"));
        ui.add(theme::line_edit(&mut w.ammo).desired_width(90.0).hint_text("by itself")).on_hover_text("A word in its ammunition's name, such as bolt. Empty: worked out from the weapon. Only for a weapon with the ammunition property.");
        ui.label(theme::muted("proficiency"));
        ui.add(theme::line_edit(&mut w.proficiency).desired_width(90.0).hint_text("by category")).on_hover_text("A proficiency of its own, such as firearms");
    });
    row(ui, "Burst fire", |ui| {
        let mut has = w.burst_fire.is_some();
        if ui.checkbox(&mut has, "sprays an area").changed() {
            w.burst_fire = has.then(|| dnd_core::model::BurstFire { cube: 10, save: "dex".into(), dc: 15, shots: 10 });
        }
        if let Some(b) = w.burst_fire.as_mut() {
            ui.add(egui::DragValue::new(&mut b.cube).range(5..=60).speed(5).suffix(" ft cube"));
            save_dc(ui, &mut b.save, &mut b.dc);
            ui.add(egui::DragValue::new(&mut b.shots).range(1..=100).suffix(" shots"));
        }
    });
}

/// What using it up does: a potion, a kit.
fn use_effect(ui: &mut egui::Ui, it: &mut Item, lib: &Library) {
    section(ui, "Used up (a potion, a kit)");
    let mut has = it.on_use.is_some();
    if ui.checkbox(&mut has, "Using it does something").on_hover_text("A button on the player's phone: one fewer, and what is set here happens. The player rolls its dice.").changed() {
        it.on_use = has.then(Default::default);
    }
    let Some(u) = it.on_use.as_mut() else { return };
    row(ui, "Button", |ui| {
        ui.add(theme::line_edit(&mut u.verb).desired_width(90.0).hint_text("by itself")).on_hover_text("Its word, such as Drink or Apply");
        ui.checkbox(&mut u.others, "works on others within 5 feet");
        ui.label(theme::muted("uses in one"));
        ui.add(egui::DragValue::new(&mut u.uses).range(0..=100)).on_hover_text("Uses before one is gone (a healer's kit has 10); 0 or 1: a single use");
    });
    row(ui, "Hit points", |ui| {
        ui.label(theme::muted("heals"));
        ui.add(theme::line_edit(&mut u.heal).desired_width(80.0).hint_text("2d4 + 2"));
        ui.label(theme::muted("temporary"));
        ui.add(theme::line_edit(&mut u.temp_hp).desired_width(80.0).hint_text("none"));
        ui.checkbox(&mut u.stabilize, "stabilizes the dying");
    });
    row(ui, "Harm", |ui| {
        ui.add(theme::line_edit(&mut u.damage).desired_width(80.0).hint_text("none"));
        damage_type(ui, "use_dmg", &mut u.damage_type, lib);
        ui.label(theme::muted("save"));
        save_dc(ui, &mut u.save, &mut u.dc);
        if !u.save.is_empty() {
            ui.checkbox(&mut u.repeat_save, "again each turn");
        }
    });
    row(ui, "Conditions", |ui| {
        ui.add(theme::line_edit(&mut u.condition).desired_width(150.0).hint_text("none")).on_hover_text("Such as invisible. With a save, only on a failed one.");
        ui.label(theme::muted("ends"));
        ui.add(theme::line_edit(&mut u.cures).desired_width(150.0).hint_text("none")).on_hover_text("Conditions it ends, such as poisoned, blinded");
    });
    row(ui, "Lasts", |ui| {
        ui.add(theme::line_edit(&mut u.duration).desired_width(110.0).hint_text("1 hour"));
        ui.label(theme::muted("as the spell"));
        id_combo(ui, "use_spell", &mut u.spell, &lib.list(Kind::Spell), "— none —");
    });
    row(ui, "While it lasts", |ui| {
        ui.vertical(|ui| modifiers(ui, &mut u.modifiers));
    });
    text(ui, "Note", &mut u.note);
}

/// Charges, how they come back, and the spells they cast.
fn item_charges(ui: &mut egui::Ui, it: &mut Item, lib: &Library) {
    section(ui, "Charges");
    let mut has = it.charges.is_some();
    row(ui, "", |ui| {
        if ui.checkbox(&mut has, "Set its charges here").on_hover_text("Otherwise they are read from the description (\"This wand has 7 charges\u{2026}\")").changed() {
            // start from what the description says
            it.charges = has.then(|| dnd_core::item_use::charges_of(lib, it).unwrap_or_default());
        }
    });
    let Some(c) = it.charges.as_mut() else { return };
    row(ui, "Charges", |ui| {
        ui.add(egui::DragValue::new(&mut c.max).range(0..=100));
        ui.label(theme::muted("back at dawn"));
        ui.add(theme::line_edit(&mut c.regain).desired_width(90.0).hint_text("none")).on_hover_text("Such as 1d6 + 1, or all");
        ui.label(theme::muted("save DC"));
        ui.add(egui::DragValue::new(&mut c.dc).range(0..=30)).on_hover_text("0: the wielder's own");
        ui.checkbox(&mut c.destroy, "a 1 on a d20 destroys it").on_hover_text("Rolled when the last charge is spent");
    });
    let mut gone = None;
    for (i, s) in c.spells.iter_mut().enumerate() {
        row(ui, if i == 0 { "Casts" } else { "" }, |ui| {
            id_combo(ui, ("charge_spell", i), &mut s.spell, &lib.list(Kind::Spell), "— spell —");
            ui.checkbox(&mut s.at_will, "at will");
            if !s.at_will {
                ui.checkbox(&mut s.per_level, "a charge per level");
                if s.per_level {
                    ui.label(theme::muted("up to level"));
                    ui.add(egui::DragValue::new(&mut s.max_level).range(0..=9));
                } else {
                    ui.add(egui::DragValue::new(&mut s.cost).range(1..=50).suffix(" ch."));
                    ui.checkbox(&mut s.upcast, "more raise its level");
                }
            }
            ui.label(theme::muted("cast at level"));
            ui.add(egui::DragValue::new(&mut s.level).range(0..=9)).on_hover_text("0: the spell's own");
            if ui.small_button("✖").clicked() {
                gone = Some(i);
            }
        });
    }
    if let Some(i) = gone {
        c.spells.remove(i);
    }
    row(ui, "", |ui| {
        if ui.button("+ spell").clicked() {
            c.spells.push(dnd_core::model::ChargeSpell { cost: 1, ..Default::default() });
        }
    });
}

/// Thrown, and it bursts.
fn explosive(ui: &mut egui::Ui, it: &mut Item, lib: &Library) {
    section(ui, "Explosive");
    let mut has = it.explosive.is_some();
    if ui.checkbox(&mut has, "Thrown, and it bursts").changed() {
        it.explosive = has.then(|| dnd_core::model::Explosive { range: 60, radius: 20, save: "dex".into(), dc: 15, damage: "3d6".into(), damage_type: "fire".into(), save_half: true, ..Default::default() });
    }
    let Some(e) = it.explosive.as_mut() else { return };
    row(ui, "Thrown", |ui| {
        ui.add(egui::DragValue::new(&mut e.range).range(0..=1000).speed(5).suffix(" ft"));
        ui.label(theme::muted("bursts"));
        ui.add(egui::DragValue::new(&mut e.radius).range(5..=200).speed(5).suffix(" ft radius"));
    });
    row(ui, "Damage", |ui| {
        ui.add(theme::line_edit(&mut e.damage).desired_width(80.0));
        damage_type(ui, "boom_dmg", &mut e.damage_type, lib);
        save_dc(ui, &mut e.save, &mut e.dc);
        ui.checkbox(&mut e.save_half, "half on a save");
    });
    text(ui, "Note", &mut e.note);
}
