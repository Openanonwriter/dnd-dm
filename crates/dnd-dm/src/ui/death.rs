//! Death's door, the DM's side: the scenes written for death saves, the window
//! where each waits to be sent, and the 2nd Chance button with its offer.

use crate::app::DmApp;
use crate::ui::theme;
use dnd_core::scenes::{DeathScenes, Moment, SecondChance};
use dnd_core::World;
use eframe::egui;

/// The offer being written (character, offer).
#[derive(Default)]
pub struct DeathUi {
    offer: Option<(String, SecondChance)>,
}

/// Where a 2nd Chance button leaves the character it was pressed for: the
/// buttons sit on screens that hold the world, so the window opens after.
fn asked() -> egui::Id {
    egui::Id::new("second_chance_for")
}

/// A box of text for each way a death save can go.
pub fn scene_boxes(ui: &mut egui::Ui, scenes: &mut DeathScenes, campaign: Option<&DeathScenes>) -> bool {
    let mut changed = false;
    for m in Moment::ALL {
        ui.label(m.label());
        let mut text = scenes.get(m.key()).cloned().unwrap_or_default();
        let hint = match campaign.and_then(|c| c.get(m.key())).filter(|t| !t.trim().is_empty()) {
            Some(t) => format!("Empty: the campaign's scene is sent. {t}"),
            None => "Empty: nothing is sent".to_string(),
        };
        if ui.add(egui::TextEdit::multiline(&mut text).id_salt(("scene", m.key())).hint_text(hint).desired_rows(2).desired_width(f32::INFINITY)).changed() {
            changed = true;
            if text.is_empty() {
                scenes.remove(m.key());
            } else {
                scenes.insert(m.key().into(), text);
            }
        }
    }
    changed
}

/// The 2nd Chance button of a dead character, or how its offer stands.
/// Nothing for the living.
pub fn chance_row(ui: &mut egui::Ui, w: &mut World, character: &str) {
    let Some(ch) = w.campaign.character(character).filter(|c| c.is_dead()) else { return };
    let who = if ch.player.is_empty() { ch.name.clone() } else { ch.player.clone() };
    let open = w.open_offer(character).is_some();
    let mut back = false;
    ui.horizontal_wrapped(|ui| {
        if open {
            ui.label(egui::RichText::new(format!("Waiting for {who} to answer the 2nd chance")).color(theme::ORANGE));
            back = ui.button("Take back").clicked();
        } else if ui.add(theme::primary("✨ 2nd Chance")).on_hover_text(format!("Offer {who} another go at life, at a price. Only they get the offer, to accept or refuse.")).clicked() {
            ui.ctx().data_mut(|d| d.insert_temp(asked(), character.to_string()));
        }
    });
    if back {
        w.withdraw_second_chance(character);
    }
}

/// Over every screen: scenes waiting to be sent, answers, the offer being written.
pub fn windows(app: &mut DmApp, ctx: &egui::Context) {
    desk(app, ctx);
    if let Some(id) = ctx.data_mut(|d| d.remove_temp::<String>(asked())) {
        app.death.offer = Some((id, SecondChance { hp: 1, ..Default::default() }));
    }
    offer(app, ctx);
}

fn desk(app: &mut DmApp, ctx: &egui::Context) {
    let (mut waiting, answers) = {
        let w = app.world.read().unwrap();
        let d = &w.campaign.desk;
        if d.waiting.is_empty() && d.answers.is_empty() {
            return;
        }
        let who = |id: &str| w.campaign.character(id).map(|c| (c.name.clone(), c.player.clone())).unwrap_or_default();
        (d.waiting.iter().map(|s| (s.clone(), who(&s.character))).collect::<Vec<_>>(), d.answers.clone())
    };
    let (mut send, mut skip, mut edited, mut seen) = (None, None, None, false);
    egui::Window::new("Death's door").collapsible(true).resizable(true).default_width(380.0).pivot(egui::Align2::CENTER_BOTTOM).default_pos(ctx.screen_rect().center_bottom() - egui::vec2(0.0, 16.0)).show(ctx, |ui| {
        egui::ScrollArea::vertical().max_height((ctx.screen_rect().height() * 0.6).max(160.0)).show(ui, |ui| {
            for a in &answers {
                ui.label(egui::RichText::new(a).strong());
            }
            if !answers.is_empty() && ui.button("OK").clicked() {
                seen = true;
            }
            for (s, (name, player)) in &mut waiting {
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new(name.as_str()).strong().color(theme::ORANGE));
                    ui.label(s.moment.as_str());
                });
                if ui.add(egui::TextEdit::multiline(&mut s.text).id_salt(("waiting", s.id)).desired_rows(3).desired_width(f32::INFINITY)).changed() {
                    edited = Some((s.id, s.text.clone()));
                }
                ui.horizontal(|ui| {
                    let to = if player.is_empty() { "its player".to_string() } else { player.clone() };
                    if ui.add_enabled(!s.text.trim().is_empty(), theme::primary("Send")).on_hover_text(format!("Only {to} sees it")).clicked() {
                        send = Some(s.id);
                    }
                    if ui.button("Skip").on_hover_text("Nothing is sent this time").clicked() {
                        skip = Some(s.id);
                    }
                });
                ui.add_space(6.0);
            }
        });
    });
    if send.is_none() && skip.is_none() && edited.is_none() && !seen {
        return;
    }
    let mut w = app.world.write().unwrap();
    if let Some((id, text)) = edited {
        if let Some(s) = w.campaign.desk.waiting.iter_mut().find(|s| s.id == id) {
            s.text = text;
        }
    }
    if seen {
        w.campaign.desk.answers.drain(..answers.len());
        w.revision += 1;
    }
    if let Some(id) = send {
        w.send_scene(id);
    }
    if let Some(id) = skip {
        w.skip_scene(id);
    }
}

/// How a saved offer is named in the list: its price, or how it starts.
fn short(o: &SecondChance) -> String {
    let t = if o.price.trim().is_empty() { o.text.trim() } else { o.price.trim() };
    let line = t.lines().next().unwrap_or_default();
    if line.chars().count() > 48 { format!("{}…", line.chars().take(47).collect::<String>()) } else { line.to_string() }
}

fn offer(app: &mut DmApp, ctx: &egui::Context) {
    let Some((id, mut o)) = app.death.offer.take() else { return };
    let (name, player, max, mut saved) = {
        let w = app.world.read().unwrap();
        // brought back meanwhile, or gone
        let Some(c) = w.campaign.character(&id).filter(|c| c.is_dead()) else { return };
        (c.name.clone(), c.player.clone(), w.sheet(&id).map(|s| s.hp_max).unwrap_or(1).max(1), w.campaign.settings.second_chances.clone())
    };
    let who = if player.is_empty() { "The player".to_string() } else { player };
    let had = saved.clone();
    let (mut open, mut send, mut cancel) = (true, false, false);
    egui::Window::new(format!("A 2nd chance for {name}")).id(egui::Id::new("second_chance")).open(&mut open).collapsible(false).resizable(false).default_width(440.0).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
        if !saved.is_empty() {
            let mut gone = None;
            ui.menu_button("Saved offers ⏷", |ui| {
                for (i, s) in saved.iter().enumerate() {
                    ui.horizontal(|ui| {
                        if ui.button(short(s)).on_hover_text(&s.text).clicked() {
                            o = s.clone();
                            ui.close_menu();
                        }
                        if ui.button("✖").on_hover_text("Forget this one").clicked() {
                            gone = Some(i);
                        }
                    });
                }
            });
            if let Some(i) = gone {
                saved.remove(i);
            }
        }
        ui.label("The offer");
        ui.add(egui::TextEdit::multiline(&mut o.text).hint_text("What they hear, and from whom").desired_rows(4).desired_width(f32::INFINITY));
        ui.label("The consequence");
        ui.add(egui::TextEdit::multiline(&mut o.price).hint_text("What it costs them. Written down when they accept; any rules effect is yours to apply.").desired_rows(2).desired_width(f32::INFINITY));
        ui.checkbox(&mut o.secret, "Keep the price secret");
        ui.label(theme::muted(if o.secret { format!("{who} isn't told there is a price. It goes in your DM notes for {name}.") } else { format!("{who} reads it before choosing. It goes on {name}'s sheet.") }).small());
        ui.horizontal(|ui| {
            ui.label("Back with");
            o.hp = o.hp.clamp(1, max);
            ui.add(egui::DragValue::new(&mut o.hp).range(1..=max));
            ui.label("hit points");
        });
        ui.add_space(6.0);
        let written = !o.text.trim().is_empty() || !o.price.trim().is_empty();
        ui.horizontal(|ui| {
            send = ui.add_enabled(written, theme::primary("Send the offer")).clicked();
            if ui.add_enabled(written && !saved.contains(&o), egui::Button::new("Save for later")).on_hover_text("Keep this offer in the campaign's list, to use again").clicked() {
                saved.push(o.clone());
            }
            cancel = ui.button("Cancel").clicked();
        });
    });
    if saved != had {
        let mut w = app.world.write().unwrap();
        w.campaign.settings.second_chances = saved;
        w.touch();
    }
    if send {
        let r = app.world.write().unwrap().offer_second_chance(&id, o);
        match r {
            Ok(()) => app.set_status(format!("{who} has your offer"), false),
            Err(e) => app.set_status(e, true),
        }
    } else if open && !cancel {
        app.death.offer = Some((id, o));
    }
}
