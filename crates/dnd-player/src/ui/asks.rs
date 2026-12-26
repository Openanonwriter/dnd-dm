//! Rolls the DM asked for: a card over the sheet, with the roll ready to
//! make. "Later" leaves a reminder at the top of the page.

use crate::app::{PlayerApp, Screen};
use crate::client::Cmd;
use crate::theme;
use crate::ui::bonus;
use dnd_core::asks::AskView;
use dnd_core::play::RollMode;

#[derive(Default)]
pub struct Asks {
    list: Vec<AskView>,
    /// Put off by the player.
    later: Vec<u64>,
    /// Sent, and not answered yet.
    rolling: Option<u64>,
    /// Advantage or disadvantage the player picked in place of the table's.
    mode: std::collections::BTreeMap<u64, RollMode>,
    /// Add their Bardic Inspiration die to it.
    inspire: std::collections::BTreeSet<u64>,
}

impl Asks {
    pub fn arrived(&mut self, list: Vec<AskView>) {
        self.later.retain(|id| list.iter().any(|a| a.id == *id));
        self.list = list;
    }
    /// The roll came out, was refused, or needs a die from the player.
    pub fn answered(&mut self) {
        self.rolling = None;
    }
    /// The one to show on the card.
    pub fn first(&self) -> Option<&AskView> {
        self.list.iter().find(|a| self.rolling != Some(a.id) && !self.later.contains(&a.id))
    }
}

fn what(a: &AskView, mode: RollMode) -> String {
    // damage dice, not a d20
    if !a.damage.is_empty() {
        return format!("{}: {}", a.label, a.damage);
    }
    let mode = match mode {
        RollMode::Normal => "",
        RollMode::Advantage => " with advantage",
        RollMode::Disadvantage => " with disadvantage",
    };
    let dice = match a.dice.trim() {
        "" => String::new(),
        d if d.starts_with('-') => format!(" - {}", d[1..].trim()),
        d => format!(" + {d}"),
    };
    format!("{} {}{dice}{mode}", a.label, bonus(a.bonus))
}

/// Make the roll.
pub fn roll(app: &mut PlayerApp, id: u64) {
    app.ui_state.asks.rolling = Some(id);
    let mode = app.ui_state.asks.mode.get(&id).copied();
    let inspire = app.ui_state.asks.inspire.remove(&id) && app.character.as_ref().is_some_and(|c| c.inspired.is_some());
    if inspire {
        app.act(Cmd::AskMore { id, mode, inspire, chance: None });
    } else {
        app.act(Cmd::Asked(id, mode));
    }
}

/// The card, over whichever page of the sheet is open.
pub fn card(app: &mut PlayerApp, ctx: &egui::Context) {
    // never while a die of an earlier roll is being asked for
    if !app.online || app.character.is_none() || app.viewing_local.is_some() || app.screen != Screen::Sheet || app.own.asking().is_some() {
        return;
    }
    let Some(a) = app.ui_state.asks.first().cloned() else { return };
    // it failed, and a feature of theirs may change that
    if let Some(total) = a.failed_with {
        second_chance_card(app, ctx, &a, total);
        return;
    }
    let inspired = app.character.as_ref().and_then(|c| c.inspired.clone());
    let mut inspire = app.ui_state.asks.inspire.contains(&a.id);
    let (mut go, mut later) = (false, false);
    let width = (ctx.screen_rect().width() - 32.0).min(360.0);
    let title = if a.whisper {
        "Roll to whisper".to_string()
    } else if a.source.is_empty() {
        "The DM asks for a roll".to_string()
    } else {
        format!("{}: your roll", a.source)
    };
    let mut mode = app.ui_state.asks.mode.get(&a.id).copied().unwrap_or(a.mode);
    egui::Window::new(title).id(egui::Id::new("dm_ask")).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).fixed_size([width, 0.0]).show(ctx, |ui| {
        ui.vertical_centered(|ui| {
            ui.add_space(4.0);
            ui.add(egui::Label::new(egui::RichText::new(what(&a, mode)).size(22.0).strong().color(theme::ORANGE)).wrap());
            if !a.reason.is_empty() {
                ui.add_space(4.0);
                ui.add(egui::Label::new(egui::RichText::new(&a.reason).size(17.0)).wrap());
            }
            if let Some(dc) = a.dc {
                ui.label(theme::muted(format!("DC {dc}")));
            }
            // why it has advantage or disadvantage, and what may count
            for w in &a.why {
                ui.add(egui::Label::new(egui::RichText::new(capital(w)).color(theme::ORANGE)).wrap());
            }
            for m in &a.maybe {
                ui.add(egui::Label::new(theme::muted(format!("If it counts here, {m}"))).wrap());
            }
            if !a.whisper && a.damage.is_empty() {
                ui.horizontal(|ui| {
                    for (m, label) in [(RollMode::Disadvantage, "Disadvantage"), (RollMode::Normal, "Normal"), (RollMode::Advantage, "Advantage")] {
                        if ui.selectable_label(mode == m, label).clicked() {
                            mode = m;
                        }
                    }
                });
            }
            if let (Some(i), false, true) = (&inspired, a.whisper, a.damage.is_empty()) {
                ui.checkbox(&mut inspire, format!("Add Bardic Inspiration {} (from {})", i.die, i.from));
            }
            ui.add_space(10.0);
            let wide = ui.available_width();
            go = ui.add_sized([wide, 48.0], theme::primary("🎲 Roll")).clicked();
            later = ui.add_sized([wide, theme::H_CTRL], egui::Button::new(if a.whisper { "Take it back" } else { "Later" })).clicked();
        });
    });
    if inspire {
        app.ui_state.asks.inspire.insert(a.id);
    } else {
        app.ui_state.asks.inspire.remove(&a.id);
    }
    if mode != a.mode {
        app.ui_state.asks.mode.insert(a.id, mode);
    } else {
        app.ui_state.asks.mode.remove(&a.id);
    }
    if go {
        roll(app, a.id);
    } else if later && a.whisper {
        app.ui_state.asks.rolling = Some(a.id);
        app.act(Cmd::TakeBack(a.id));
    } else if later {
        app.ui_state.asks.later.push(a.id);
    }
}

/// A roll that failed, with Indomitable or Stroke of Luck to change it.
fn second_chance_card(app: &mut PlayerApp, ctx: &egui::Context, a: &AskView, total: i64) {
    let mut pick: Option<String> = None;
    let width = (ctx.screen_rect().width() - 32.0).min(360.0);
    let title = if a.chance.iter().any(|c| c == "Lucky") { "You rolled a 1" } else { "The roll failed" };
    egui::Window::new(title).id(egui::Id::new("dm_ask_failed")).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).fixed_size([width, 0.0]).show(ctx, |ui| {
        ui.vertical_centered(|ui| {
            ui.add_space(4.0);
            let dc = a.dc.map(|d| format!(" against DC {d}")).unwrap_or_default();
            ui.add(egui::Label::new(egui::RichText::new(format!("{}: {total}{dc}", a.label)).size(20.0).strong().color(theme::ORANGE)).wrap());
            ui.add_space(8.0);
            let wide = ui.available_width();
            for c in &a.chance {
                let (label, tip) = match c.as_str() {
                    "Lucky" => ("Lucky: roll it again", "A 1 on the d20: roll it again, and use the new roll."),
                    "Indomitable" => ("Indomitable: roll it again", "Roll the save again; the new roll stands."),
                    _ => ("Stroke of Luck: count it as a 20", "The d20 counts as a 20."),
                };
                if ui.add_sized([wide, 44.0], theme::primary(label)).on_hover_text(tip).clicked() {
                    pick = Some(c.clone());
                }
            }
            if ui.add_sized([wide, theme::H_CTRL], egui::Button::new("Let it stand")).clicked() {
                pick = Some(String::new());
            }
        });
    });
    if let Some(chance) = pick {
        app.ui_state.asks.rolling = Some(a.id);
        app.act(Cmd::AskMore { id: a.id, mode: None, inspire: false, chance: Some(chance) });
    }
}

/// The rolls put off, at the top of every page.
pub fn reminder(app: &mut PlayerApp, ui: &mut egui::Ui) {
    if !app.online || app.viewing_local.is_some() {
        return;
    }
    let asks = &app.ui_state.asks;
    let off: Vec<(AskView, RollMode)> = asks.list.iter().filter(|a| asks.later.contains(&a.id) && asks.rolling != Some(a.id)).map(|a| (a.clone(), asks.mode.get(&a.id).copied().unwrap_or(a.mode))).collect();
    for (a, mode) in off {
        if ui.add(theme::primary(&format!("🎲 The DM asked: {}", what(&a, mode)))).clicked() {
            roll(app, a.id);
        }
    }
}

/// "advantage: Fey Ancestry" → "Advantage: Fey Ancestry".
fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}
