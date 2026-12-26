//! What the DM sent this player alone, over the whole screen: a scene from a
//! death save, or an offer of a second chance at life.

use crate::app::{PlayerApp, Screen};
use crate::client::Cmd;
use crate::theme;
use dnd_core::scenes::LetterView;

/// Letters from the DM, and how far the player is with the first.
#[derive(Default)]
pub struct Letters {
    pub list: Vec<LetterView>,
    /// Answered here; the DM's list may still have it for a moment.
    answered: u64,
    /// The letter on the screen, and since when.
    open: Option<(u64, f64)>,
    /// The answer to an offer that waits for "are you sure".
    sure: Option<bool>,
}

impl Letters {
    pub fn arrived(&mut self, list: Vec<LetterView>) {
        if !list.iter().any(|l| l.id == self.answered) {
            self.answered = 0;
        }
        self.list = list;
    }
    /// The answer didn't get there: the letter opens again.
    pub fn not_sent(&mut self) {
        self.answered = 0;
    }
    pub fn first(&self) -> Option<&LetterView> {
        self.list.iter().find(|l| l.id != self.answered)
    }
}

/// Send the answer to a letter; it leaves the screen at once.
pub fn answer(app: &mut PlayerApp, id: u64, what: &str) {
    app.ui_state.letters.answered = id;
    app.ui_state.letters.sure = None;
    let _ = app.client.tx.send(Cmd::Letter { id, answer: what.into() });
}

/// Draws the letter that waits, in place of the sheet. False: there is none.
pub fn show(app: &mut PlayerApp, ctx: &egui::Context) -> bool {
    // only where the answer can be sent, and never over the builder
    if !app.online || app.character.is_none() || !matches!(app.screen, Screen::Sheet | Screen::LockedEdit | Screen::LevelUp) {
        return false;
    }
    let Some(l) = app.ui_state.letters.first().cloned() else { return false };
    let now = ctx.input(|i| i.time);
    let since = match app.ui_state.letters.open {
        Some((id, t)) if id == l.id => t,
        _ => {
            app.ui_state.letters.open = Some((l.id, now));
            app.ui_state.letters.sure = None;
            now
        }
    };
    let shade = ((now - since) / 1.5).clamp(0.0, 1.0) as f32;
    if shade < 1.0 {
        ctx.request_repaint();
    }
    let name = app.character.as_ref().map(|c| c.name.clone()).unwrap_or_default();
    let (top, bottom) = crate::system_insets(ctx);
    let frame = |t: f32, b: f32| egui::Frame::new().fill(theme::BG).inner_margin(egui::Margin { left: 20, right: 20, top: t as i8, bottom: b as i8 });
    let mut say = None;
    egui::TopBottomPanel::bottom("letter_answers").show_separator_line(false).frame(frame(10.0, 18.0 + bottom)).show(ctx, |ui| {
        ui.set_opacity(shade);
        let wide = ui.available_width();
        let big = |ui: &mut egui::Ui, b: egui::Button<'_>| ui.add_sized([wide, 46.0], b).clicked();
        let sure = &mut app.ui_state.letters.sure;
        ui.vertical_centered(|ui| match *sure {
            _ if !l.offer => {
                if big(ui, theme::primary("Continue")) {
                    say = Some("read");
                }
            }
            None => {
                if big(ui, theme::primary("Accept")) {
                    *sure = Some(true);
                }
                ui.add_space(4.0);
                if big(ui, egui::Button::new("Refuse")) {
                    *sure = Some(false);
                }
            }
            Some(yes) => {
                ui.label(egui::RichText::new(if yes { "Accept the offer?".to_string() } else { format!("Refuse, and {name} stays dead?") }).size(17.0).strong());
                ui.add_space(4.0);
                if big(ui, theme::primary(if yes { "Yes, accept" } else { "Yes, refuse" })) {
                    say = Some(if yes { "accept" } else { "refuse" });
                }
                ui.add_space(4.0);
                if big(ui, egui::Button::new("Back")) {
                    *sure = None;
                }
            }
        });
    });
    egui::CentralPanel::default().frame(frame(24.0 + top, 10.0)).show(ctx, |ui| {
        ui.set_opacity(shade);
        let tall = ui.available_height();
        egui::ScrollArea::vertical().id_salt(("letter", l.id)).auto_shrink([false, false]).show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.set_max_width(ui.available_width().min(560.0));
                // a short text sits in the upper middle
                ui.add_space(tall * 0.16);
                if l.offer {
                    ui.label(egui::RichText::new(format!("{name} has died")).size(15.0).color(theme::MUTED));
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new("A second chance").size(26.0).strong().color(theme::ORANGE));
                    ui.add_space(14.0);
                }
                ui.label(egui::RichText::new(&l.text).size(20.0).line_height(Some(30.0)));
                if !l.price.is_empty() {
                    ui.add_space(18.0);
                    ui.label(egui::RichText::new("The price").size(15.0).color(theme::MUTED));
                    ui.label(egui::RichText::new(&l.price).size(19.0).line_height(Some(28.0)).color(theme::ORANGE));
                }
                if l.offer {
                    ui.add_space(18.0);
                    ui.label(theme::muted(format!("You come back with {} hit point{}.", l.hp, if l.hp == 1 { "" } else { "s" })));
                }
                ui.add_space(20.0);
            });
        });
    });
    if let Some(what) = say {
        answer(app, l.id, what);
    }
    true
}
