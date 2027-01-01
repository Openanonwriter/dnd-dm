//! A creature's stat block laid out to be read: the top of its page on the
//! Creatures screen, and beside the tracker in a fight.

use crate::ui::{bonus, theme};
use dnd_core::model::{Creature, Feature};
use dnd_core::Library;
use eframe::egui;

/// Wide enough for the actions to go beside the rest.
const TWO_COLUMNS: f32 = 720.0;

/// "**Label** value", wrapped; nothing without a value.
fn line(ui: &mut egui::Ui, label: &str, value: &str) {
    if value.trim().is_empty() {
        return;
    }
    let font = egui::TextStyle::Body.resolve(ui.style());
    let mut job = egui::text::LayoutJob::default();
    job.append(&format!("{label} "), 0.0, egui::TextFormat { font_id: font.clone(), color: theme::ORANGE, ..Default::default() });
    job.append(value, 0.0, egui::TextFormat { font_id: font, color: theme::TEXT, ..Default::default() });
    ui.add(egui::Label::new(job).wrap());
}

fn rule(ui: &mut egui::Ui) {
    ui.add_space(3.0);
    let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter().rect_filled(r, 0.0, theme::ORANGE_DIM);
    ui.add_space(3.0);
}

fn noted(main: String, note: &str) -> String {
    if note.trim().is_empty() {
        main
    } else {
        format!("{main} ({})", note.trim())
    }
}

/// "30 ft., climb 20 ft."
fn speed(c: &Creature) -> String {
    let walk = c.speed.get("walk").map(|v| format!("{v} ft."));
    let all = walk.into_iter().chain(c.speed.iter().filter(|(k, _)| *k != "walk").map(|(k, v)| format!("{k} {v} ft."))).collect::<Vec<_>>().join(", ");
    if c.speed_note.is_empty() { all } else { format!("{all} ({})", c.speed_note) }
}

/// An attack in words, for one whose text doesn't say it.
fn attack_text(f: &Feature) -> String {
    let Some(a) = f.attack.as_ref().filter(|_| !f.states_its_attack()) else { return String::new() };
    let mut t = format!("{} to hit", bonus(a.to_hit));
    if !a.reach.is_empty() {
        t.push_str(&format!(", {}", a.reach.trim_end_matches('.')));
    }
    if !a.damage.is_empty() {
        t.push_str(&format!(". Hit: {}", a.damage));
        if !a.damage_type.is_empty() {
            t.push_str(&format!(" {}", a.damage_type));
        }
        t.push_str(" damage");
    }
    if !a.extra.is_empty() {
        t.push_str(&format!(", {}", a.extra));
    }
    t + ". "
}

/// "**Name.** text", wrapped.
fn feature(ui: &mut egui::Ui, f: &Feature) {
    let font = egui::TextStyle::Body.resolve(ui.style());
    let mut job = egui::text::LayoutJob::default();
    job.append(&format!("{}. ", f.name.trim_end_matches('.')), 0.0, egui::TextFormat { font_id: font.clone(), color: egui::Color32::WHITE, italics: true, ..Default::default() });
    job.append(&format!("{}{}", attack_text(f), f.description), 0.0, egui::TextFormat { font_id: font, color: theme::TEXT, ..Default::default() });
    ui.add(egui::Label::new(job).wrap());
    ui.add_space(4.0);
}

fn group(ui: &mut egui::Ui, title: &str, intro: &str, list: &[Feature]) {
    if list.is_empty() {
        return;
    }
    if !title.is_empty() {
        ui.add_space(4.0);
        ui.label(egui::RichText::new(title).size(17.0).color(theme::ORANGE));
        rule(ui);
    }
    if !intro.trim().is_empty() {
        ui.add(egui::Label::new(intro).wrap());
        ui.add_space(4.0);
    }
    for f in list {
        feature(ui, f);
    }
}

fn abilities(ui: &mut egui::Ui, c: &Creature) {
    // two rows of three where six don't fit (beside the tracker)
    let each = if ui.available_width() < 300.0 { 3 } else { 6 };
    let width = (ui.available_width() / each as f32).min(90.0);
    let all: Vec<_> = c.abilities.iter().collect();
    for row in all.chunks(each) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for &(k, v) in row {
                ui.allocate_ui_with_layout(egui::vec2(width, 36.0), egui::Layout::top_down(egui::Align::Center), |ui| {
                    ui.set_width(width);
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.label(theme::accent(k.to_uppercase()).strong().small());
                    ui.label(format!("{v} ({})", bonus(dnd_core::ability_mod(v))));
                });
            }
        });
    }
}

fn top(ui: &mut egui::Ui, c: &Creature, lib: &Library) {
    line(ui, "Armor Class", &noted(c.ac.to_string(), &c.ac_note));
    line(ui, "Hit Points", &noted(c.hp.to_string(), &c.hp_formula));
    line(ui, "Speed", &speed(c));
    rule(ui);
    // an object (a siege weapon, a ship) has no ability scores (all 0)
    if c.abilities.iter().any(|(_, v)| v != 0) {
        abilities(ui, c);
        rule(ui);
    }
    let saves: Vec<String> = dnd_core::ABILITY_KEYS.iter().filter_map(|k| c.saves.get(*k).map(|v| format!("{}{} {}", k[..1].to_uppercase(), &k[1..], bonus(*v)))).collect();
    line(ui, "Saving Throws", &saves.join(", "));
    let skills: Vec<String> = c.skills.iter().map(|(k, v)| format!("{} {}", lib.rules.skill(k).map(|s| s.name.clone()).unwrap_or_else(|| k.clone()), bonus(*v))).collect();
    line(ui, "Skills", &if c.skills_note.is_empty() { skills.join(", ") } else { format!("{} ({})", skills.join(", "), c.skills_note) });
    line(ui, "Damage Vulnerabilities", &c.damage_vulnerabilities.join(", "));
    line(ui, "Damage Resistances", &c.damage_resistances.join(", "));
    line(ui, "Damage Immunities", &c.damage_immunities.join(", "));
    line(ui, "Condition Immunities", &c.condition_immunities.join(", "));
    if c.damage_threshold() > 0 {
        line(ui, "Damage Threshold", &c.damage_threshold().to_string());
    }
    line(ui, "Senses", &c.senses.join(", "));
    line(ui, "Languages", &c.languages.join(", "));
    if !c.cr.is_empty() {
        line(ui, "Challenge", &format!("{} ({} XP) · proficiency bonus {}", c.cr, c.xp, bonus(c.proficiency_bonus())));
    }
    let spells: Vec<String> = c.spells.iter().map(|id| lib.spells.get(id).map(|s| s.name.clone()).unwrap_or_else(|| id.clone())).collect();
    line(ui, "Spells", &spells.join(", "));
    rule(ui);
    group(ui, "", "", &c.traits);
}

fn actions(ui: &mut egui::Ui, c: &Creature) {
    group(ui, "Actions", "", &c.actions);
    group(ui, "Bonus Actions", "", &c.bonus_actions);
    group(ui, "Reactions", "", &c.reactions);
    group(ui, "Legendary Actions", &c.legendary_text, &c.legendary_actions);
    if let Some(l) = &c.lair {
        let cr = if l.cr.is_empty() { String::new() } else { format!(" There it has a challenge rating of {}.", l.cr) };
        group(ui, "Lair Actions", &format!("In its lair, on initiative count 20 (losing ties), one of these.{cr}"), &l.actions);
    }
}

pub fn show(ui: &mut egui::Ui, c: &Creature, lib: &Library) {
    egui::Frame::new().fill(theme::CARD).stroke(egui::Stroke::new(1.0_f32, theme::ORANGE_DIM)).corner_radius(theme::R_CARD).inner_margin(12.0).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 3.0;
        ui.add(egui::Label::new(egui::RichText::new(if c.name.is_empty() { "No name" } else { &c.name }).size(22.0).strong().color(theme::ORANGE)).wrap());
        read(ui, c, lib);
    });
}

/// The same without its card and name, for a place that has them.
pub fn read(ui: &mut egui::Ui, c: &Creature, lib: &Library) {
    let kind = [c.size.as_str(), c.kind.as_str()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" ");
    let who = [kind.as_str(), c.alignment.as_str()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(", ");
    ui.add(egui::Label::new(theme::muted(who).italics()).wrap());
    rule(ui);
    if ui.available_width() >= TWO_COLUMNS {
        ui.columns(2, |cols| {
            // a column spreads its text to both edges; this keeps it plain
            let plain = egui::Layout::top_down(egui::Align::LEFT);
            cols[0].with_layout(plain, |ui| top(ui, c, lib));
            cols[1].with_layout(plain, |ui| actions(ui, c));
        });
    } else {
        top(ui, c, lib);
        actions(ui, c);
    }
    if !c.description.trim().is_empty() {
        rule(ui);
        ui.add(egui::Label::new(theme::muted(c.description.trim())).wrap());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dnd_core::model::Attack;

    #[test]
    fn an_attack_is_put_in_words_once() {
        let attack = Attack { to_hit: 4, reach: "reach 5 ft., one target".into(), damage: "1d6 + 2".into(), damage_type: "slashing".into(), ..Default::default() };
        let mut f = Feature { name: "Claw".into(), attack: Some(attack), ..Default::default() };
        assert_eq!(attack_text(&f), "+4 to hit, reach 5 ft., one target. Hit: 1d6 + 2 slashing damage. ");
        f.description = "Melee Weapon Attack: +4 to hit, reach 5 ft.".into();
        assert_eq!(attack_text(&f), "");
        let c = Creature { speed: [("walk".to_string(), 30), ("climb".to_string(), 20)].into_iter().collect(), ..Default::default() };
        assert_eq!(speed(&c), "30 ft., climb 20 ft.");
    }
}
