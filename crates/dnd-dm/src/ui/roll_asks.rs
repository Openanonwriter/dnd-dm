//! Asking players for a roll: click a check, save or skill on a character's
//! sheet, and their app asks them for it. A window keeps who has rolled.

use crate::app::DmApp;
use crate::ui::theme;
use dnd_core::asks::Asking;
use dnd_core::play::RollMode;
use eframe::egui;

#[derive(Default)]
pub struct RollAsks {
    form: Option<Form>,
}

struct Form {
    ask: Asking,
    /// The characters it is asked of.
    who: Vec<String>,
    has_dc: bool,
    dc: i32,
}

fn clicked_on() -> egui::Id {
    egui::Id::new("ask_for_a_roll")
}

/// A check, save or skill was clicked on this character's sheet.
pub fn start(ctx: &egui::Context, character: &str, roll: &str) {
    ctx.data_mut(|d| d.insert_temp(clicked_on(), (character.to_string(), roll.to_string())));
}

/// Ask several characters for one roll with a DC and a reason (a trap's
/// saving throw): the form opens filled in.
pub fn start_for(ctx: &egui::Context, who: Vec<String>, roll: &str, dc: i32, reason: &str) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("ask_for_a_roll_for"), (who, roll.to_string(), dc, reason.to_string())));
}

/// Make something on the sheet a way to ask for that roll.
pub fn clickable(ui: &egui::Ui, r: egui::Response, character: &str, roll: &str) {
    let r = r.interact(egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Click to ask for this roll in the player's app");
    if r.clicked() {
        start(ui.ctx(), character, roll);
    }
}

pub fn windows(app: &mut DmApp, ctx: &egui::Context) {
    if let Some((character, roll)) = ctx.data_mut(|d| d.remove_temp::<(String, String)>(clicked_on())) {
        // the DC and the rest stay from last time: the next roll is often alike
        let last = app.roll_asks.form.take();
        let (has_dc, dc, mut ask) = last.map(|f| (f.has_dc, f.dc, f.ask)).unwrap_or((false, 10, Asking::default()));
        ask.roll = roll;
        app.roll_asks.form = Some(Form { ask, who: vec![character], has_dc, dc });
    }
    if let Some((who, roll, dc, reason)) = ctx.data_mut(|d| d.remove_temp::<(Vec<String>, String, i32, String)>(egui::Id::new("ask_for_a_roll_for"))) {
        let mut ask = app.roll_asks.form.take().map(|f| f.ask).unwrap_or_default();
        ask.roll = roll;
        ask.reason = reason;
        app.roll_asks.form = Some(Form { ask, who, has_dc: true, dc });
    }
    form(app, ctx);
    waiting(app, ctx);
}

fn form(app: &mut DmApp, ctx: &egui::Context) {
    let Some(mut f) = app.roll_asks.form.take() else { return };
    // the characters, with the player who has each (empty: nobody)
    let (title, party): (String, Vec<(String, String, String, bool)>) = {
        let w = app.world.read().unwrap();
        let of = |id: &str| w.campaign.devices.iter().find(|d| d.character == id).map(|d| (d.name.clone(), w.device_online(&d.id)));
        let party = w.campaign.characters.iter().map(|c| {
            let (player, online) = of(&c.id).unwrap_or_default();
            (c.id.clone(), c.name.clone(), player, online)
        });
        let title = f.who.iter().chain(w.campaign.characters.iter().map(|c| &c.id)).find_map(|id| w.roll_line(id, &f.ask.roll)).map(|l| l.0).unwrap_or_else(|| "Roll".into());
        (title, party.collect())
    };
    let playing = |id: &str| party.iter().any(|p| p.0 == id && !p.2.is_empty());
    let (mut send, mut open) = (false, true);
    egui::Window::new(format!("Ask for a roll: {title}")).id(egui::Id::new("ask_roll_form")).open(&mut open).collapsible(false).resizable(false).default_width(340.0).default_pos(ctx.screen_rect().center() - egui::vec2(170.0, 160.0)).show(ctx, |ui| {
        ui.label(egui::RichText::new("Who").strong());
        for (id, name, player, online) in &party {
            let mut on = f.who.contains(id);
            let text = match (player.is_empty(), online) {
                (true, _) => format!("{name} (no player has this character)"),
                (_, true) => format!("{name} ({player})"),
                _ => format!("{name} ({player}, not connected: it waits for them)"),
            };
            if ui.add_enabled(!player.is_empty(), egui::Checkbox::new(&mut on, text)).changed() {
                f.who.retain(|w| w != id);
                if on {
                    f.who.push(id.clone());
                }
            }
        }
        if party.len() > 1 && ui.small_button("The whole party").clicked() {
            f.who = party.iter().filter(|p| !p.2.is_empty()).map(|p| p.0.clone()).collect();
        }
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.checkbox(&mut f.has_dc, "DC");
            ui.add_enabled(f.has_dc, egui::DragValue::new(&mut f.dc).range(1..=40));
            ui.add_enabled(f.has_dc, egui::Checkbox::new(&mut f.ask.show_dc, "Show the DC")).on_hover_text("Off: only you see it, and whether they made it");
        });
        ui.horizontal_wrapped(|ui| {
            theme::choice(ui, &mut f.ask.mode, RollMode::Normal, "Normal");
            theme::choice(ui, &mut f.ask.mode, RollMode::Advantage, "Advantage");
            theme::choice(ui, &mut f.ask.mode, RollMode::Disadvantage, "Disadvantage");
        });
        ui.add(theme::line_edit(&mut f.ask.reason).hint_text("why (the player reads it): the floor gives way").desired_width(f32::INFINITY));
        ui.add_space(4.0);
        let ready = f.who.iter().any(|id| playing(id));
        if ui.add_enabled(ready, theme::primary("🎲 Ask them to roll")).clicked() {
            send = true;
        }
    });
    if send {
        f.who.retain(|id| playing(id));
        f.ask.dc = f.has_dc.then_some(f.dc);
        app.world.write().unwrap().ask_for_roll(&f.who, &f.ask);
    } else if open {
        app.roll_asks.form = Some(f);
    }
}

/// Who was asked, and what they rolled, until the DM clears it.
fn waiting(app: &mut DmApp, ctx: &egui::Context) {
    let asks: Vec<_> = {
        let w = app.world.read().unwrap();
        // a whisper's roll is the player's own, shown with the whisper
        if !w.campaign.asks.iter().any(|a| a.whisper.is_none()) || app.no_campaign {
            return;
        }
        w.campaign.asks.iter().filter(|a| a.whisper.is_none()).map(|a| (a.clone(), w.campaign.character(&a.character).map(|c| c.name.clone()).unwrap_or_default())).collect()
    };
    let mut gone: Vec<u64> = Vec::new();
    let left = asks.iter().filter(|(a, _)| a.total.is_none()).count();
    let title = if left > 0 { format!("Rolls asked for ({left} to come)") } else { "Rolls asked for".to_string() };
    egui::Window::new(title).id(egui::Id::new("roll_asks")).collapsible(true).resizable(false).default_width(320.0).pivot(egui::Align2::RIGHT_BOTTOM).default_pos(ctx.screen_rect().right_bottom() - egui::vec2(16.0, 16.0)).show(ctx, |ui| {
        egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
            for (a, name) in &asks {
                ui.horizontal(|ui| {
                    ui.label(theme::accent(name));
                    // a roll the table waits on: what for, and what weighs on it
                    let what = match &a.effect {
                        Some(e) if e.kind != "initiative" => format!("{} ({})", a.label, e.source),
                        _ => a.label.clone(),
                    };
                    let r = ui.label(what);
                    let mut tip: Vec<String> = a.why.clone();
                    tip.extend(a.maybe.iter().map(|m| format!("maybe {m}")));
                    if let Some(e) = a.effect.as_ref().filter(|e| e.fail_damage > 0) {
                        tip.push(format!("{} {} on a failure, {} on a success: it lands when they roll", e.fail_damage, e.damage_type, e.save_damage));
                    }
                    if !tip.is_empty() {
                        r.on_hover_text(tip.join("\n"));
                    }
                    if let Some(dc) = a.dc {
                        ui.label(theme::muted(format!("DC {dc}")));
                    }
                    match (a.total, a.passed()) {
                        (None, _) => {
                            ui.label(theme::muted("waiting…"));
                            if ui.small_button("Cancel").on_hover_text("Take it back").clicked() {
                                gone.push(a.id);
                            }
                        }
                        (Some(t), Some(true)) => drop(ui.colored_label(theme::GOOD, format!("{t} ✔ passed"))),
                        (Some(t), Some(false)) => drop(ui.colored_label(theme::BAD, format!("{t} ✖ failed"))),
                        (Some(t), None) => drop(ui.label(egui::RichText::new(t.to_string()).strong())),
                    }
                });
            }
        });
        if left < asks.len() && ui.button("Clear the ones rolled").clicked() {
            gone.extend(asks.iter().filter(|(a, _)| a.total.is_some()).map(|(a, _)| a.id));
        }
    });
    if !gone.is_empty() {
        let mut w = app.world.write().unwrap();
        for id in gone {
            w.drop_ask(id);
        }
    }
}
