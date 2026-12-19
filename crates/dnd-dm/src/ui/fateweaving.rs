//! The Tarot screen's Fateweaving tab: give each character a Thread of
//! Fate, see where their next touchpoint happens and what happens there,
//! and mark it done, which gives its reward (see `dnd_core::fateweaving`).

use crate::ui::tarot::Textures;
use crate::ui::theme;
use dnd_core::fateweaving::{complete_stage, undo_stage, Fate, Fateweaving, Reward, RewardPick, Stage, Thread};
use dnd_core::model::{Character, ABILITY_KEYS};
use dnd_core::Library;
use eframe::egui;
use std::collections::HashMap;

#[derive(Default, Clone, Copy, PartialEq)]
pub enum View {
    /// Each character: their thread and next touchpoint.
    #[default]
    Characters,
    /// Every character's touchpoints, stage by stage, in adventure order.
    ByStage,
    /// The threads themselves, to read.
    Threads,
}

#[derive(Default)]
pub struct FateState {
    pub view: View,
    /// What the DM picked for a reward that needs a choice, by character.
    pub picks: HashMap<String, RewardPick>,
    /// The feat list's filter, by character.
    pub feat_filter: HashMap<String, String>,
    pub symbols: Textures,
    /// What the last button did.
    pub note: String,
}

/// The tab. Returns true when a character changed.
pub fn page(ui: &mut egui::Ui, st: &mut FateState, lib: &Library, chars: &mut [Character]) -> bool {
    let fw = &lib.fateweaving;
    let mut changed = false;
    ui.horizontal(|ui| {
        for (v, label) in [(View::Characters, "Characters"), (View::ByStage, "By stage"), (View::Threads, "The threads")] {
            if theme::chip(ui, st.view == v, label).clicked() {
                st.view = v;
            }
        }
        if !fw.book.is_empty() {
            ui.label(theme::muted(format!("from {}", fw.book)));
        }
        if !st.note.is_empty() {
            ui.add_space(12.0);
            ui.label(theme::accent(&st.note));
        }
    });
    ui.add_space(4.0);
    theme::edge_scroll(ui, egui::ScrollArea::vertical().auto_shrink([false, false]), |ui| match st.view {
        View::Characters => {
            if chars.is_empty() {
                ui.label(theme::muted("No characters in this campaign yet."));
            }
            for i in 0..chars.len() {
                changed |= character_card(ui, st, lib, chars, i);
                ui.add_space(6.0);
            }
        }
        View::ByStage => by_stage(ui, fw, chars),
        View::Threads => threads(ui, st, fw),
    });
    changed
}

fn symbol(ui: &mut egui::Ui, tex: &mut Textures, t: &Thread, size: f32) {
    match t.symbol_path.as_deref().and_then(|p| tex.get(ui.ctx(), p)) {
        Some(h) => {
            ui.add(egui::Image::new(&h).fit_to_exact_size(egui::vec2(size, size)));
        }
        None => {
            ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
        }
    }
}

fn character_card(ui: &mut egui::Ui, st: &mut FateState, lib: &Library, chars: &mut [Character], i: usize) -> bool {
    let fw = &lib.fateweaving;
    let mut changed = false;
    let taken: Vec<(String, String)> = chars.iter().enumerate().filter(|(j, _)| *j != i).filter_map(|(_, c)| c.fate.as_ref().map(|f| (f.thread.clone(), c.name.clone()))).collect();
    let ch = &mut chars[i];
    let id = ch.id.clone();
    egui::Frame::group(ui.style()).corner_radius(8.0).inner_margin(10.0).show(ui, |ui| {
        ui.set_width(ui.available_width());
        let current = ch.fate.as_ref().map(|f| f.thread.clone()).unwrap_or_default();
        let thread = fw.thread(&current);
        ui.horizontal(|ui| {
            if let Some(t) = thread {
                symbol(ui, &mut st.symbols, t, 40.0);
            }
            ui.label(egui::RichText::new(&ch.name).size(18.0).strong());
            let shown = thread.map(|t| t.name.clone()).unwrap_or_else(|| "No Thread of Fate".into());
            let mut pick = current.clone();
            egui::ComboBox::from_id_salt(("fate_thread", &id)).selected_text(shown).width(240.0).show_ui(ui, |ui| {
                ui.selectable_value(&mut pick, String::new(), "No Thread of Fate");
                for t in &fw.threads {
                    let by = taken.iter().find(|(tid, _)| *tid == t.id).map(|(_, n)| format!("  (followed by {n})")).unwrap_or_default();
                    ui.selectable_value(&mut pick, t.id.clone(), format!("{}{by}", t.name));
                }
            });
            if pick != current {
                if pick.is_empty() {
                    ch.fate = None;
                } else {
                    // a new thread starts its arc again
                    ch.fate = Some(Fate { thread: pick, ..Default::default() });
                }
                changed = true;
            }
        });
        let (Some(t), Some(fate)) = (thread, ch.fate.as_ref()) else { return };
        let fate = fate.clone();
        ui.label(egui::RichText::new(&t.goal).italics());
        ui.horizontal_wrapped(|ui| {
            ui.label(theme::muted("Their answer:"));
            let mut text = fate.personalization.clone();
            if ui.add(theme::line_edit(&mut text).hint_text("what the player made of it").desired_width(ui.available_width())).changed() {
                ch.fate.as_mut().unwrap().personalization = text;
                changed = true;
            }
        });
        // where they are along the arc
        ui.horizontal_wrapped(|ui| {
            for s in &fw.stages {
                let done = fate.done.contains(&s.id);
                let text = egui::RichText::new(if done { format!("✔ {}", s.name) } else { s.name.clone() });
                let r = ui.add(egui::Button::new(if done { text.color(theme::GOOD) } else { text.color(theme::MUTED) }).frame(false));
                if done && r.on_hover_text("Done. Right-click to take it back with its reward.").secondary_clicked() {
                    undo_stage(ch, s);
                    st.note = format!("{}: {} taken back", ch.name, s.name);
                    changed = true;
                }
            }
        });
        let mut status = Vec::new();
        if fate.twists > 0 {
            status.push(format!("Twist of Fate ×{}", fate.twists));
        }
        if fate.bless {
            status.push("Bless (from their Connection)".into());
        }
        if !fate.ability.is_empty() {
            status.push(format!("+2 {} (up to 24)", fate.ability.to_uppercase()));
        }
        if let Some(f) = lib.feats.get(&fate.feat) {
            status.push(format!("feat: {}", f.name));
        }
        if !status.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.label(theme::accent(status.join(" · ")));
                if fate.bless && ui.small_button("Bless is over").clicked() {
                    ch.fate.as_mut().unwrap().bless = false;
                    changed = true;
                }
            });
        }
        // the next touchpoint
        let Some(next) = fw.next_stage(&fate.done) else {
            ui.label(theme::accent("Their story is complete."));
            return;
        };
        ui.add_space(4.0);
        ui.label(egui::RichText::new(format!("Next: {}", next.name)).strong().color(theme::ORANGE));
        if !next.placement.is_empty() {
            ui.label(theme::muted(&next.placement));
        }
        match t.touchpoint(&next.id) {
            Some(tp) => {
                ui.label(format!("{}{}", if tp.page.is_empty() { String::new() } else { format!("({}) ", tp.page) }, tp.text));
            }
            None => {
                ui.label(theme::muted("This thread doesn't say how it happens."));
            }
        }
        let pick = st.picks.entry(id.clone()).or_default();
        ui.horizontal_wrapped(|ui| {
            match next.reward {
                Reward::AbilityIncrease => {
                    egui::ComboBox::from_id_salt(("fate_ability", &id)).selected_text(if pick.ability.is_empty() { "ability…".to_string() } else { pick.ability.to_uppercase() }).show_ui(ui, |ui| {
                        for k in ABILITY_KEYS {
                            ui.selectable_value(&mut pick.ability, k.to_string(), k.to_uppercase());
                        }
                    });
                }
                Reward::Feat => feat_picker(ui, lib, pick, st.feat_filter.entry(id.clone()).or_default(), &id),
                _ => {}
            }
            let label = format!("✔ {} done{}", next.name, reward_label(next));
            if ui.button(label).on_hover_text(&next.reward_text).clicked() {
                match complete_stage(ch, next, pick) {
                    Ok(given) => {
                        st.note = if given.is_empty() { format!("{}: {} done", ch.name, next.name) } else { format!("{}: {} done, gained {given}", ch.name, next.name) };
                        changed = true;
                    }
                    Err(e) => st.note = e,
                }
            }
        });
    });
    if changed {
        st.picks.remove(&id);
    }
    changed
}

fn reward_label(s: &Stage) -> &'static str {
    match s.reward {
        Reward::None => "",
        Reward::Inspiration => ": give inspiration",
        Reward::Bless => ": give Bless",
        Reward::Twist => ": give a Twist of Fate",
        Reward::AbilityIncrease => ": give +2",
        Reward::Feat => ": give the feat",
    }
}

/// Any general feat (not a class option), searchable.
fn feat_picker(ui: &mut egui::Ui, lib: &Library, pick: &mut RewardPick, filter: &mut String, id: &str) {
    let shown = lib.feats.get(&pick.feat).map(|f| f.name.clone()).unwrap_or_else(|| "feat…".into());
    egui::ComboBox::from_id_salt(("fate_feat", id)).selected_text(shown).width(220.0).height(320.0).show_ui(ui, |ui| {
        ui.add(theme::line_edit(filter).hint_text("search"));
        let f = filter.to_lowercase();
        let mut feats: Vec<_> = lib.feats.values().filter(|x| !x.hidden && !dnd_core::builder::is_option_feat(x) && (f.is_empty() || x.name.to_lowercase().contains(&f))).collect();
        feats.sort_by(|a, b| a.name.cmp(&b.name));
        for x in feats {
            ui.selectable_value(&mut pick.feat, x.id.clone(), &x.name);
        }
    });
}

/// Every character's touchpoints, stage by stage: what to prepare before
/// running the part of the adventure where they happen.
fn by_stage(ui: &mut egui::Ui, fw: &Fateweaving, chars: &[Character]) {
    let following: Vec<(&Character, &Fate, &Thread)> = chars.iter().filter_map(|c| c.fate.as_ref().and_then(|f| fw.thread(&f.thread).map(|t| (c, f, t)))).collect();
    if following.is_empty() {
        ui.label(theme::muted("No character follows a Thread of Fate yet: give them one on the Characters view."));
        return;
    }
    for s in &fw.stages {
        theme::section(ui, &s.name);
        if !s.placement.is_empty() {
            ui.label(theme::muted(&s.placement));
        }
        for (c, f, t) in &following {
            let done = f.done.contains(&s.id);
            ui.horizontal_wrapped(|ui| {
                let who = egui::RichText::new(format!("{}{} ({})", if done { "✔ " } else { "" }, c.name, t.name)).strong();
                ui.label(if done { who.color(theme::GOOD) } else { who });
                if let Some(tp) = t.touchpoint(&s.id) {
                    ui.label(format!("{}{}", if tp.page.is_empty() { String::new() } else { format!("({}) ", tp.page) }, tp.text));
                }
            });
            ui.add_space(2.0);
        }
        ui.add_space(6.0);
    }
}

/// The threads to read: what players see, then the touchpoints.
fn threads(ui: &mut egui::Ui, st: &mut FateState, fw: &Fateweaving) {
    if !fw.description.is_empty() {
        egui::CollapsingHeader::new("How Fateweaving works").id_salt("fate_how").show(ui, |ui| {
            ui.label(&fw.description);
            for s in &fw.stages {
                ui.add_space(4.0);
                ui.label(egui::RichText::new(&s.name).strong());
                ui.label(&s.description);
                if !s.placement.is_empty() {
                    ui.label(theme::muted(format!("When: {}", s.placement)));
                }
                ui.label(theme::muted(format!("Reward: {}", s.reward_text)));
            }
        });
    }
    for t in &fw.threads {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            symbol(ui, &mut st.symbols, t, 48.0);
            ui.vertical(|ui| {
                ui.label(egui::RichText::new(&t.name).size(17.0).strong());
                ui.label(&t.summary);
            });
        });
        egui::CollapsingHeader::new("Read more").id_salt(("fate_thread_more", &t.id)).show(ui, |ui| {
            for (label, text) in [("Goal", &t.goal), ("Make it theirs", &t.personalization), ("Call to adventure", &t.call_to_adventure)] {
                if !text.is_empty() {
                    ui.label(egui::RichText::new(label).strong());
                    ui.label(text);
                }
            }
            ui.add_space(4.0);
            ui.label(egui::RichText::new("Touchpoints (DM only)").strong().color(theme::ORANGE));
            for s in &fw.stages {
                if let Some(tp) = t.touchpoint(&s.id) {
                    ui.label(format!("{}{}: {}", s.name, if tp.page.is_empty() { String::new() } else { format!(" ({})", tp.page) }, tp.text));
                }
            }
        });
    }
}
