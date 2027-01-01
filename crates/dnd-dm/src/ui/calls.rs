//! What a player's spell or item calls, when the DM picks the creatures.

use super::theme;
use dnd_core::calling::CallPick;
use dnd_core::World;

/// A row for each call that waits: which creatures come, or nothing.
pub fn rows(ui: &mut egui::Ui, w: &mut World) {
    for (id, title, list) in w.shapes_waiting() {
        let key = egui::Id::new(("pending_shape", id));
        let mut pick: String = ui.data(|d| d.get_temp(key)).unwrap_or_default();
        let mut go = false;
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new(format!("🐾 {title}: which shape?")).color(theme::ORANGE));
            let list: Vec<(String, String)> = list.iter().map(|b| (b.id.clone(), format!("{} (CR {})", b.name, b.cr))).collect();
            super::id_combo(ui, format!("shape_{id}"), &mut pick, &list, "— creature —");
            go = ui.add_enabled(!pick.is_empty(), egui::Button::new("Change it")).clicked();
        });
        ui.data_mut(|d| d.insert_temp(key, pick.clone()));
        if go {
            if let Err(e) = w.set_shape(id, &pick) {
                w.campaign.log(e);
            }
        }
    }
    let waiting: Vec<u64> = w.campaign.calls.iter().map(|c| c.id).collect();
    for id in waiting {
        let key = egui::Id::new(("pending_call", id));
        let mut p: CallPick = ui.data(|d| d.get_temp(key)).unwrap_or_default();
        let mut go = false;
        let view = w.pending_view(id);
        ui.horizontal_wrapped(|ui| {
            let Some((title, v)) = &view else {
                ui.label(theme::muted("Something was called that the app can't read any more."));
                return;
            };
            ui.label(egui::RichText::new(format!("🐾 {title}: what comes?")).color(theme::ORANGE));
            let Some(offer) = v.offers.get(p.offer) else { return };
            if v.offers.len() > 1 {
                egui::ComboBox::from_id_salt(("call_offer", id)).selected_text(&offer.label).show_ui(ui, |ui| {
                    for (i, o) in v.offers.iter().enumerate() {
                        if ui.selectable_label(p.offer == i, &o.label).clicked() {
                            p = CallPick { offer: i, ..Default::default() };
                        }
                    }
                });
            } else {
                ui.label(&offer.label);
            }
            let Some(offer) = v.offers.get(p.offer) else { return };
            if offer.die == 0 && offer.creatures.len() > 1 {
                let list: Vec<(String, String)> = offer.creatures.iter().map(|b| (b.id.clone(), if b.cr.is_empty() { b.name.clone() } else { format!("{} (CR {})", b.name, b.cr) })).collect();
                let mut pick = p.creatures.first().cloned().unwrap_or_default();
                super::id_combo(ui, format!("call_creature_{id}"), &mut pick, &list, "— creature —");
                p.creatures = [pick].into_iter().filter(|x| !x.is_empty()).collect();
            }
            let ready = offer.die > 0 || offer.creatures.len() <= 1 || !p.creatures.is_empty();
            go = ui.add_enabled(ready, egui::Button::new("Bring them")).on_hover_text("They appear beside the character, whose player runs them").clicked();
        });
        let drop = ui.small_button("Nothing comes").clicked();
        ui.data_mut(|d| d.insert_temp(key, p.clone()));
        if go {
            if let Err(e) = w.answer_call(id, &p) {
                w.campaign.log(e);
            }
        } else if drop {
            w.drop_call(id);
        }
    }
}
