//! The DM's guides: the running campaign's own, and those that belong to no
//! campaign (`dnd_core::own_guides`). Here one is picked, made or removed;
//! writing it is `ui::guide`.

use crate::app::DmApp;
use crate::ui::guide::{GuideUi, WIDE};
use crate::ui::theme;
use eframe::egui;
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct Shelf {
    title: String,
    setting: String,
    removing: Option<String>,
    /// The settings there are, by id and name, looked for now and then.
    settings: Vec<(String, String)>,
    looked: Option<Instant>,
}

impl Shelf {
    pub fn look(&mut self, dir: &std::path::Path) {
        if self.looked.is_none_or(|t| t.elapsed() > Duration::from_secs(3)) {
            self.settings = dnd_core::save::list_settings(dir);
            self.looked = Some(Instant::now());
        }
    }

    /// What a guide says of its setting.
    pub fn named(&self, id: &str) -> String {
        match self.settings.iter().find(|(s, _)| s == id) {
            _ if id.is_empty() => "No setting".into(),
            Some((_, n)) => n.clone(),
            None => format!("{id} (missing)"),
        }
    }

    /// The box to pick a guide's setting, or none.
    pub fn pick(&self, ui: &mut egui::Ui, salt: &str, setting: &mut String) {
        egui::ComboBox::from_id_salt(salt).selected_text(self.named(setting)).width(240.0).show_ui(ui, |ui| {
            ui.selectable_value(setting, String::new(), "No setting").on_hover_text("For a one-shot, or anything that fits every world");
            for (id, name) in &self.settings {
                ui.selectable_value(setting, id.clone(), name);
            }
        });
    }
}

enum Do {
    Open(Option<String>),
    Make,
    Remove(String),
}

pub fn show(app: &mut DmApp, ui: &mut egui::Ui) {
    app.guide.shelf.look(&app.paths.settings_dir);
    let mut act = None;
    {
        let w = app.world.read().unwrap();
        let st = &mut app.guide.shelf;
        theme::edge_scroll(ui, egui::ScrollArea::vertical().id_salt("guides").auto_shrink([false, false]), |ui| {
            ui.set_max_width(WIDE);
            crate::ui::heading(ui, "Guides");
            ui.add(egui::Label::new(theme::muted("Books of your own: chapters, pages, creatures, maps and pictures. A guide can be written without a campaign, for one of your settings or for none, and any campaign can run it. Only you see them.")).wrap());
            ui.add_space(6.0);
            let pages = |n: usize| format!("{n} page{}", if n == 1 { "" } else { "s" });
            if !app.no_campaign {
                theme::card().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let g = &w.campaign.guide;
                    let name = [g.title.trim(), w.campaign.name.trim()].into_iter().find(|t| !t.is_empty()).unwrap_or("Campaign Guide");
                    ui.horizontal_wrapped(|ui| {
                        ui.label(theme::accent(name).strong().size(18.0));
                        ui.label(theme::muted(format!("This campaign's own · {}", pages(g.pages.len()))));
                        if ui.add(theme::primary("Open")).clicked() {
                            act = Some(Do::Open(None));
                        }
                    });
                });
            }
            for g in &w.guides {
                theme::card().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        ui.label(theme::accent(g.name()).strong().size(18.0));
                        ui.label(theme::muted(format!("{} · {}", st.named(&g.guide.setting), pages(g.guide.pages.len()))));
                        if ui.add(theme::primary("Open")).clicked() {
                            act = Some(Do::Open(Some(g.id.clone())));
                        }
                        if st.removing.as_ref() == Some(&g.id) {
                            ui.label("Campaigns running it lose it too. Its folder is kept in guides/_removed.");
                            if ui.add(egui::Button::new("Remove it").fill(theme::BAD)).clicked() {
                                act = Some(Do::Remove(g.id.clone()));
                            }
                            if ui.button("Cancel").clicked() {
                                st.removing = None;
                            }
                        } else if ui.button("🗑 Remove").clicked() {
                            st.removing = Some(g.id.clone());
                        }
                    });
                });
            }
            ui.add_space(8.0);
            theme::section(ui, "New guide");
            ui.horizontal_wrapped(|ui| {
                ui.add(theme::line_edit(&mut st.title).hint_text("its name").desired_width(260.0));
                ui.label("Setting");
                let mut setting = std::mem::take(&mut st.setting);
                st.pick(ui, "new_guide_setting", &mut setting);
                st.setting = setting;
                if ui.add_enabled(!st.title.trim().is_empty(), theme::primary("➕ Make it")).clicked() {
                    act = Some(Do::Make);
                }
            });
        });
    }
    match act {
        Some(Do::Open(which)) => app.guide.open(which, None),
        Some(Do::Make) => {
            let (title, setting) = (std::mem::take(&mut app.guide.shelf.title), app.guide.shelf.setting.clone());
            let id = app.world.write().unwrap().new_guide(&title, &setting);
            match id {
                Some(id) => app.guide.open(Some(id), None),
                None => app.set_status("The guide couldn't be made: no folder for guides", true),
            }
        }
        Some(Do::Remove(id)) => {
            app.guide.shelf.removing = None;
            let done = app.world.write().unwrap().remove_guide(&id);
            if let Err(e) = done {
                app.set_status(format!("The guide couldn't be removed: {e}"), true);
            }
        }
        None => {}
    }
}

/// Over a guide's contents: what is open, the way to the others, and running
/// it in the campaign.
pub fn top(ui: &mut egui::Ui, st: &mut GuideUi, campaign: Option<&dnd_core::Campaign>, pages: usize, title: &str, run: &mut bool) {
    ui.horizontal(|ui| {
        if ui.button("◀ Guides").on_hover_text("All your guides, and making a new one").clicked() {
            st.choosing = true;
        }
        ui.add(egui::Label::new(egui::RichText::new(title).strong()).truncate());
    });
    let Some(id) = &st.which else { return };
    let Some(c) = campaign else { return };
    let module = format!("{}{id}", dnd_core::modules::MINE);
    let on = c.modules.iter().any(|r| r.module == module);
    let label = if on { "▶ Run it".to_string() } else { format!("Use it in {}", c.name) };
    let r = ui.add_enabled(pages > 0, egui::Button::new(label).truncate());
    if r.on_hover_text(if on { "Its pages on DM Tools, Modules, with this campaign's place and notes" } else { "The campaign runs it on DM Tools, Modules, and keeps its own place and notes in it" }).on_disabled_hover_text("Write a page first").clicked() {
        *run = true;
    }
}
