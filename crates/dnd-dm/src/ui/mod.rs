pub mod calls;
pub mod campaign;
pub mod campaign_files;
pub mod casting;
pub mod deeds;
pub mod characters;
pub mod content;
pub mod content_conditions;
pub mod content_rules;
pub mod feature_review;
pub mod creature_builder;
pub mod creature_jump;
pub mod creature_lore;
pub mod creature_template;
pub mod dashboard;
pub mod death;
pub mod editors;
pub mod dm_tools;
pub mod dm_downtime;
pub mod dm_sidekicks;
pub mod xp_box;
pub mod guide;
pub mod guide_shelf;
pub mod dm_modules;
pub mod dm_read;
pub mod dm_traps;
pub mod dm_weather;
pub mod draw;
pub mod encounter;
pub mod fateweaving;
pub mod future_encounters;
pub mod pc_play;
pub mod rules_more;
pub mod pictures;
pub mod instruments;
pub mod soundboard;
pub mod entry_read;
pub mod entry_table;
pub mod stat_block;
pub mod sounds;
pub mod map;
pub mod messages;
pub mod roll_asks;
pub mod sessions;
pub mod setting;
pub mod setting_maps;
pub mod table_map;
pub mod tarot;
pub mod theme;
pub mod token_maker;
pub mod tokens3d;
pub mod transcript;
pub mod voices;
pub mod trap_window;

use eframe::egui;

/// Combo box over (id, name) pairs. Returns true when the selection changed.
pub fn id_combo(ui: &mut egui::Ui, salt: impl std::hash::Hash, current: &mut String, options: &[(String, String)], none_label: &str) -> bool {
    id_combo_with(ui, salt, current, options, none_label, |_| None)
}

/// Combo box over library entries of one kind: hovering an option shows
/// what it is, and an (i) after the box explains the one picked.
pub fn entry_combo(ui: &mut egui::Ui, salt: impl std::hash::Hash, current: &mut String, options: &[(String, String)], none_label: &str, lib: &dnd_core::Library, kind: dnd_core::Kind) -> bool {
    let changed = combo_core(ui, salt, current, options, none_label, &|id| lib.get(kind, id).map(|e| dnd_core::describe::short(e.description())).filter(|s| !s.is_empty()), &|_| None, &|id| lib.setting_of(kind, id).to_string()).0;
    if !current.is_empty() {
        dnd_mapview::help::entry(ui, lib, kind, current);
    }
    changed
}

/// Red used for broken rules.
pub const BAD: egui::Color32 = egui::Color32::from_rgb(235, 80, 70);

/// A red outline around something that breaks the rules.
pub fn red_outline(ui: &egui::Ui, rect: egui::Rect) {
    ui.painter().rect_stroke(rect.expand(2.0), crate::ui::theme::R_CTRL, egui::Stroke::new(1.6_f32, BAD), egui::StrokeKind::Outside);
}

/// Outline `r` in red with the reason on hover when `why` is set.
pub fn flag(ui: &egui::Ui, r: &egui::Response, why: Option<&str>) {
    if let Some(w) = why {
        red_outline(ui, r.rect);
        r.clone().on_hover_text(egui::RichText::new(w).color(BAD));
    }
}

/// [`entry_combo`] that knows the rules: options the character doesn't
/// qualify for are listed in red with the reason (the DM may still pick
/// them), and a rule-breaking pick gets a red outline.
#[allow(clippy::too_many_arguments)]
pub fn checked_combo(
    ui: &mut egui::Ui,
    salt: impl std::hash::Hash,
    current: &mut String,
    options: &[(String, String)],
    none_label: &str,
    lib: &dnd_core::Library,
    kind: dnd_core::Kind,
    bad: impl Fn(&str) -> Option<String>,
) -> bool {
    let (changed, resp) = combo_core(ui, salt, current, options, none_label, &|id| lib.get(kind, id).map(|e| dnd_core::describe::short(e.description())).filter(|s| !s.is_empty()), &bad, &|id| lib.setting_of(kind, id).to_string());
    if !current.is_empty() {
        let why = bad(current);
        flag(ui, &resp, why.as_deref());
        dnd_mapview::help::entry(ui, lib, kind, current);
    }
    changed
}

/// [`id_combo`] with a hover tip for each option.
pub fn id_combo_with(ui: &mut egui::Ui, salt: impl std::hash::Hash, current: &mut String, options: &[(String, String)], none_label: &str, tip: impl Fn(&str) -> Option<String>) -> bool {
    combo_core(ui, salt, current, options, none_label, &tip, &|_| None, &|_| String::new()).0
}

/// Lists longer than this can be typed in.
const FIND_FROM: usize = 8;

/// The box to type in at the top of an open list: ready for typing as the
/// list opens. Returns what is typed, and whether Enter was pressed.
fn find_box(ui: &mut egui::Ui) -> (String, bool) {
    let id = ui.id().with("find");
    let pass = ui.ctx().cumulative_pass_nr();
    let (mut typed, last) = ui.data(|d| d.get_temp::<(String, u64)>(id)).unwrap_or_default();
    let opened = last + 1 < pass;
    if opened {
        typed.clear();
    }
    let r = ui.add(theme::line_edit(&mut typed).hint_text("Type to find").desired_width(f32::INFINITY));
    if opened {
        r.request_focus();
    }
    ui.data_mut(|d| d.insert_temp(id, (typed.clone(), pass)));
    (typed.trim().to_string(), r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
}

#[allow(clippy::too_many_arguments)]
fn combo_core(
    ui: &mut egui::Ui,
    salt: impl std::hash::Hash,
    current: &mut String,
    options: &[(String, String)],
    none_label: &str,
    tip: &dyn Fn(&str) -> Option<String>,
    bad: &dyn Fn(&str) -> Option<String>,
    setting: &dyn Fn(&str) -> String,
) -> (bool, egui::Response) {
    let shown = options.iter().find(|(id, _)| id == current).map(|(_, n)| n.clone()).unwrap_or_else(|| {
        if current.is_empty() {
            none_label.to_string()
        } else {
            format!("{current} (missing)")
        }
    });
    let mut changed = false;
    // egui doesn't wrap a combo box by itself: in a wrapping row, start a
    // new line when it won't fit (narrow windows, Windows display scaling)
    if ui.layout().main_wrap && ui.available_size_before_wrap().x < 200.0 {
        ui.end_row();
    }
    let find = options.len() > FIND_FROM;
    let mut combo = egui::ComboBox::from_id_salt(salt).selected_text(shown).width(180.0).truncate();
    if find {
        // the list scrolls under the box; a click in the box leaves it open
        combo = combo.height(400.0).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
    }
    let resp = combo.show_ui(ui, |ui| {
        let (typed, enter) = if find { find_box(ui) } else { Default::default() };
        let mut rows = |ui: &mut egui::Ui| {
            if typed.is_empty() && ui.selectable_label(current.is_empty(), none_label).clicked() {
                current.clear();
                changed = true;
            }
            // general options first, then those from one world only, under a heading per setting
            let mut groups: Vec<(String, Vec<&(String, String)>)> = vec![(String::new(), Vec::new())];
            let mut first_hit = enter && !typed.is_empty();
            let hits = dnd_core::find::matching(options, &typed, |o| o.1.clone());
            if hits.is_empty() && !typed.is_empty() {
                ui.label(egui::RichText::new("Nothing by that name").weak());
            }
            for o in hits {
                let s = setting(&o.0);
                match groups.iter_mut().find(|(g, _)| *g == s) {
                    Some((_, v)) => v.push(o),
                    None => groups.push((s, vec![o])),
                }
            }
            groups[1..].sort_by(|a, b| a.0.cmp(&b.0));
            let list = groups.iter().enumerate().flat_map(|(gi, (world, v))| v.iter().enumerate().map(move |(i, o)| (if i == 0 && !world.is_empty() { Some((world.as_str(), gi == 1)) } else { None }, *o)));
            for (head, (id, name)) in list {
                if let Some((world, first)) = head {
                    if first {
                        ui.separator();
                        ui.label(egui::RichText::new("Setting-specific").weak().small());
                    }
                    ui.label(egui::RichText::new(world).color(crate::ui::theme::ORANGE).strong());
                }
                let why = bad(id);
                let text = match &why {
                    Some(_) => egui::RichText::new(format!("{name}  (doesn't qualify)")).color(BAD),
                    None if !setting(id).is_empty() => egui::RichText::new(name).color(egui::Color32::from_gray(200)),
                    None => egui::RichText::new(name),
                };
                let mut r = ui.selectable_label(current == id, text);
                let hover = match (tip(id), why) {
                    (Some(t), Some(w)) => Some(format!("{w}\n\n{t}")),
                    (t, w) => t.or(w),
                };
                if let Some(t) = hover {
                    r = r.on_hover_text(t);
                }
                if r.clicked() || std::mem::take(&mut first_hit) {
                    *current = id.clone();
                    changed = true;
                }
            }
        };
        if find {
            // as tall as ever while the list gets shorter, so the box stays put
            egui::ScrollArea::vertical().max_height(280.0).auto_shrink([true, false]).show(ui, rows);
            if changed {
                ui.memory_mut(|m| m.close_popup());
            }
        } else {
            rows(ui);
        }
    });
    (changed, resp.response)
}

pub fn bonus(v: i32) -> String {
    dnd_core::expr::fmt_bonus(v as i64)
}

pub fn heading(ui: &mut egui::Ui, text: &str) {
    theme::section(ui, text);
}

/// Comma separated text <-> `Vec<String>` editing helper.
pub fn list_edit(ui: &mut egui::Ui, label: &str, list: &mut Vec<String>) -> bool {
    let mut text = list.join(", ");
    ui.label(label);
    let r = ui.add(crate::ui::theme::line_edit(&mut text).desired_width(f32::INFINITY));
    if r.changed() {
        *list = text.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
        true
    } else {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_list_is_picked_from_by_typing() {
        let ctx = egui::Context::default();
        let options: Vec<(String, String)> = ["Bard", "Cleric", "Druid", "Fighter", "Monk", "Paladin", "Ranger", "Rogue", "Wizard"].iter().map(|n| (n.to_lowercase(), n.to_string())).collect();
        let mut current = String::from("bard");
        let mut at = egui::Pos2::ZERO;
        let mut frame = |current: &mut String, at: &mut egui::Pos2, events: Vec<egui::Event>| {
            let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0))), events, ..Default::default() };
            let mut changed = false;
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let (c, r) = combo_core(ui, "class", current, &options, "— class —", &|_| None, &|_| None, &|_| String::new());
                    changed = c;
                    *at = r.rect.center();
                });
            });
            (changed, ctx.memory(|m| m.any_popup_open()))
        };
        frame(&mut current, &mut at, vec![]);
        let click = |pressed, pos| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        for _ in 0..2 {
            let pos = at;
            frame(&mut current, &mut at, vec![egui::Event::PointerMoved(pos), click(true, pos)]);
            frame(&mut current, &mut at, vec![click(false, pos)]);
            assert!(frame(&mut current, &mut at, vec![]).1, "open");
            // ready to type in, empty each time it opens
            frame(&mut current, &mut at, vec![egui::Event::Text("r".into())]);
            frame(&mut current, &mut at, vec![egui::Event::Text("o".into())]);
            let enter = egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() };
            assert!(frame(&mut current, &mut at, vec![enter]).0);
            assert_eq!(current, "rogue");
            assert!(!frame(&mut current, &mut at, vec![]).1, "closed");
            current = "bard".into();
        }
    }
}
