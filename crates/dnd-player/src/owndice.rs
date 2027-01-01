//! The player's own dice, their numbers typed in (Manual), in place of the
//! app rolling. Away from the table always; at the table only when the DM lets
//! players roll their own dice (the server then asks for each die it needs,
//! see [`crate::client::Evt::DieAsk`]).

use crate::app::PlayerApp;
use crate::client::Cmd;
use crate::theme;
use dnd_core::rng::Ask;
use serde::{Deserialize, Serialize};

/// Who rolls the player's dice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase", from = "String")]
pub enum Source {
    /// The app (or, at the table, the DM's app).
    #[default]
    App,
    /// Real dice, their numbers typed in.
    Manual,
}

impl From<String> for Source {
    /// A saved choice this app doesn't have was another way for the player to
    /// roll real dice: they type them in.
    fn from(s: String) -> Source {
        match s.as_str() {
            "app" => Source::App,
            _ => Source::Manual,
        }
    }
}

/// What the dice being asked for are for.
#[derive(Debug, Clone)]
pub enum Todo {
    /// Sent to the DM's server again with the numbers so far.
    Send(Box<Cmd>),
    /// Rolled on this device.
    Here { formula: String, label: String },
}

/// A die still to roll.
#[derive(Debug, Clone)]
pub struct Pending {
    pub todo: Todo,
    /// The numbers already given, in order.
    pub given: Vec<u32>,
    pub ask: Ask,
    pub input: String,
}

#[derive(Default)]
pub struct OwnDice {
    pub pending: Option<Pending>,
}

impl OwnDice {
    pub fn asking(&self) -> Option<&Ask> {
        self.pending.as_ref().map(|p| &p.ask)
    }
}

/// Whether this command rolls dice the player may roll themself.
pub fn rolls_dice(cmd: &Cmd, hidden_death_saves: bool) -> bool {
    match cmd {
        Cmd::Companion(r) => matches!(r.action.as_str(), "attack" | "act" | "opportunity" | "hide" | "escape"),
        Cmd::Roll { .. } | Cmd::Asked(..) | Cmd::Attack { .. } | Cmd::Cast { .. } | Cmd::AskMore { .. } | Cmd::Use { .. } => true,
        Cmd::Do { action, .. } => action == "luck" || action == "lucky" || action == "deflect" || action == "cutting_words" || matches!(action.as_str(), "grapple" | "shove_prone" | "shove_push" | "escape" | "break_free" | "hide" | "counterspell" | "search" | "douse" | "dispel_area") || action == "hit_die" || action == "use_item" || action == "recharge" || action == "explode" || (action == "death_save" && !hidden_death_saves),
        _ => false,
    }
}

/// A number given for the die being asked for: the roll goes on (to the
/// DM's server or here), and may ask for the next die.
pub fn give(app: &mut PlayerApp, n: u32) {
    let Some(mut p) = app.own.pending.take() else { return };
    p.given.push(n);
    match p.todo {
        Todo::Send(cmd) => {
            let _ = app.client.tx.send(Cmd::Own { cmd, dice: p.given });
        }
        Todo::Here { formula, label } => app.roll_here(&formula, &label, Some(p.given)),
    }
}

/// Each frame: the box asking for a die.
pub fn frame(app: &mut PlayerApp, ctx: &egui::Context) {
    let Some(mut p) = app.own.pending.take() else { return };
    let (mut accept, mut cancel) = (false, false);
    let width = (ctx.screen_rect().width() - 24.0).min(360.0);
    egui::Window::new("Roll it yourself").id(egui::Id::new("own_dice")).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).fixed_size([width, 0.0]).show(ctx, |ui| {
        if !p.ask.about.is_empty() {
            ui.label(egui::RichText::new(&p.ask.about).strong().size(17.0));
        }
        let dice = p.ask.dice();
        let say = if p.ask.count > 1 { format!("Roll {dice} and type their total") } else { format!("Roll a {dice} and type what it shows") };
        ui.label(egui::RichText::new(say).color(theme::ORANGE));
        if !p.given.is_empty() {
            let so_far: Vec<String> = p.given.iter().map(|n| n.to_string()).collect();
            ui.label(theme::muted(format!("So far: {}", so_far.join(", "))).small());
        }
        let range = p.ask.range();
        ui.horizontal(|ui| {
            let r = ui.add(theme::line_edit(&mut p.input).desired_width(90.0).hint_text(format!("{}–{}", range.start(), range.end())));
            // numbers only
            p.input.retain(|c| c.is_ascii_digit());
            p.input.truncate(4);
            let valid = p.input.parse::<u32>().ok().filter(|n| range.contains(n));
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if ui.add_enabled(valid.is_some(), theme::primary("Accept")).clicked() || (enter && valid.is_some()) {
                accept = true;
            }
            if ui.button("Cancel").clicked() {
                cancel = true;
            }
        });
        if !p.input.is_empty() && p.input.parse::<u32>().ok().filter(|n| range.contains(n)).is_none() {
            ui.label(egui::RichText::new(format!("A {dice} shows {} to {}.", range.start(), range.end())).color(theme::BAD).small());
        }
        ui.label(theme::muted("Cancel: nothing is rolled or sent.").small());
    });
    if cancel {
        app.calls = None;
        app.set_status("Cancelled: nothing was rolled", false);
        return;
    }
    let typed = p.input.parse::<u32>().ok().filter(|_| accept);
    app.own.pending = Some(p);
    if let Some(n) = typed {
        give(app, n);
    }
}

/// The "Who rolls" part of the Dice page.
pub fn settings(app: &mut PlayerApp, ui: &mut egui::Ui) {
    theme::section(ui, "Who rolls your dice");
    let at = match app.config.dice_source {
        Source::App => 0,
        Source::Manual => 1,
    };
    if let Some(i) = theme::segmented(ui, &["The app", "Manual"], at) {
        app.config.dice_source = [Source::App, Source::Manual][i];
        app.store.save_config(&app.config);
    }
    let at_table = app.online && app.seat.as_ref().is_some_and(|s| s.character.is_some());
    let allowed = app.seat.as_ref().is_some_and(|s| s.own_dice);
    let say = match (app.config.dice_source, at_table, allowed) {
        (Source::App, _, _) => "The app rolls (at the table, your DM's app does).",
        (_, true, false) => "Your DM rolls at this table, so the app does here. Manual works when you roll away from the table, or when your DM lets players roll their own dice.",
        (Source::Manual, _, _) => "Roll real dice: each roll asks you for the number, then adds your bonuses.",
    };
    ui.add(egui::Label::new(theme::muted(say)).wrap());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_saved_choice_this_app_does_not_have_is_manual() {
        #[derive(Deserialize)]
        struct Kept {
            dice_source: Source,
        }
        for (saved, want) in [("app", Source::App), ("manual", Source::Manual), ("something else", Source::Manual)] {
            let k: Kept = toml::from_str(&format!("dice_source = \"{saved}\"")).unwrap();
            assert_eq!(k.dice_source, want);
        }
    }
}
