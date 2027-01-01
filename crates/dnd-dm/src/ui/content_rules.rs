//! Content, Rules: the rules to read, chapter by chapter (the SRD's, and a
//! book's beside them), searched by their words, each with a list of its
//! parts to jump to. The rules are list extras (`dnd_core::rule_book`);
//! changing one is done on the Extras tab. A book's guides for the DM are
//! read the same way on DM Tools, Guides.

use crate::app::DmApp;
use crate::ui::theme;
use dnd_core::model::Extra;
use dnd_core::rule_book::{self, Block};
use dnd_core::{Kind, World};
use eframe::egui;

#[derive(Default)]
pub struct RulesState {
    /// The rule open, and the words looked for.
    pub open: Option<String>,
    pub find: String,
    /// A block to scroll to once it is drawn.
    pub jump: Option<usize>,
}

pub fn show(app: &mut DmApp, ui: &mut egui::Ui) {
    let world = app.world.clone();
    let w = world.read().unwrap();
    let edit = page(ui, &mut app.content.rules_state, &w, false);
    drop(w);
    if let Some(id) = edit {
        crate::ui::content::open_entry(app, Kind::Extra, &id);
    }
}

/// The list and the rule open beside it: the DM Tools' guides, or all the
/// other rules. Returns the one to change, when its button was clicked.
pub fn page(ui: &mut egui::Ui, st: &mut RulesState, w: &World, guides: bool) -> Option<String> {
    let lib = &w.library;
    // a book the campaign turned off leaves the tab with its other content
    let off = &w.campaign.settings.excluded_packs;
    let on: Vec<&Extra> = lib.extras.values().filter(|x| rule_book::is_guide(x) == guides && lib.excluded_pack(Kind::Extra, &x.id, off).is_none()).collect();
    let mut edit = None;
    egui::SidePanel::left("rules_list").resizable(true).default_width(330.0).frame(egui::Frame::new().fill(theme::BG).inner_margin(8.0)).show_inside(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(theme::accent("🔍"));
            ui.add(theme::line_edit(&mut st.find).desired_width(f32::INFINITY).hint_text("search the rules' words"));
        });
        theme::edge_scroll(ui, egui::ScrollArea::vertical().id_salt("rules_scroll"), |ui| {
            if st.find.trim().is_empty() {
                let chapters: Vec<(&str, Vec<&Extra>)> = if guides { rule_book::guides(on.iter().copied()) } else { rule_book::group(on.iter().copied(), true).into_iter().map(|(k, v)| (rule_book::chapter_name(k), v)).collect() };
                if chapters.is_empty() {
                    ui.label(theme::muted(if guides { "No guides are loaded. A book's go in its pack: rules tagged \"dm_tools\" (see docs/CONTENT_FORMAT.md)." } else { "No rules are loaded. The SRD's come with the app, in content/extras/srd_rules.toml." }));
                }
                for (name, rules) in chapters {
                    theme::section(ui, name);
                    ui.horizontal_wrapped(|ui| {
                        for x in rules {
                            let sel = st.open.as_deref() == Some(x.id.as_str());
                            let book = rule_book::book(lib, x);
                            let label = match &book { Some((_, short)) => format!("{}  · {short}", x.name), None => x.name.clone() };
                            let mut tip = book.map(|(name, _)| format!("From {name}")).unwrap_or_default();
                            if x.hidden {
                                tip = format!("{tip}{}For the DM: players don't see it", if tip.is_empty() { "" } else { "\n" });
                            }
                            let r = theme::chip(ui, sel, &label);
                            let r = if tip.is_empty() { r } else { r.on_hover_text(tip) };
                            if r.clicked() {
                                st.open = Some(x.id.clone());
                                st.jump = Some(0);
                            }
                        }
                    });
                }
            } else {
                let hits = rule_book::search_in(on.iter().copied(), &st.find, true);
                ui.label(theme::muted(match hits.len() { 0 => "Nothing matches.".to_string(), 1 => "1 place".to_string(), n => format!("{n} places") }).small());
                for h in hits.iter().take(300) {
                    let title = if h.under.is_empty() { h.rule.clone() } else { format!("{} › {}", h.rule, h.under) };
                    let r = ui.add(egui::Button::new(egui::RichText::new(&title).strong()).frame(false));
                    if !h.snippet.is_empty() {
                        ui.label(theme::muted(&h.snippet).small());
                    }
                    if r.clicked() {
                        st.open = Some(h.id.clone());
                        st.jump = Some(h.block);
                    }
                    ui.add_space(4.0);
                }
            }
        });
    });
    egui::CentralPanel::default().show_inside(ui, |ui| {
        let Some(x) = st.open.as_ref().and_then(|id| on.iter().copied().find(|x| x.id == *id)).filter(|x| rule_book::is_rule(x)) else {
            ui.add_space(20.0);
            ui.vertical_centered(|ui| {
                ui.label(egui::RichText::new(if guides { "Pick a guide on the left, or search their words." } else { "Pick a rule on the left, or search their words." }).size(16.0));
                ui.label(theme::muted(if guides { "What your books say about running the game: puzzles, strange places, NPCs who come along." } else { "The SRD's rules, in its own words, chapter by chapter. A book's rules go beside them." }));
            });
            return;
        };
        let blocks = rule_book::blocks(x);
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new(&x.name).size(24.0).strong());
            if !guides {
                ui.label(theme::muted(rule_book::chapter_name(rule_book::chapter(x))));
            }
            if let Some((name, _)) = rule_book::book(lib, x) {
                ui.label(theme::accent(name)).on_hover_text("A book's rule, in our own words: its page is at the end");
            }
            if x.hidden {
                ui.label(theme::accent("DM only")).on_hover_text("Players don't see this one in their app");
            }
            if ui.small_button("✏ Edit").on_hover_text("Change it on the Extras tab").clicked() {
                edit = Some(x.id.clone());
            }
        });
        // its parts, to jump to
        let parts: Vec<(usize, &Block)> = blocks.iter().enumerate().filter(|(_, b)| b.is_heading()).collect();
        if parts.len() > 1 {
            ui.horizontal_wrapped(|ui| {
                ui.label(theme::muted("Contents"));
                for (i, b) in &parts {
                    let name = b.text();
                    let shown = if matches!(b, Block::Part(_)) { egui::RichText::new(name).strong() } else { egui::RichText::new(name) };
                    if ui.add(egui::Button::new(shown).small()).clicked() {
                        st.jump = Some(*i);
                    }
                }
            });
        }
        ui.separator();
        theme::edge_scroll(ui, egui::ScrollArea::vertical().id_salt(("rule_text", &x.id)), |ui| {
            ui.set_max_width(820.0);
            read(ui, x, &blocks, &mut st.jump);
            ui.add_space(30.0);
        });
    });
    edit
}

/// A rule's text, block by block; scrolls to `jump` when it is drawn.
pub fn read(ui: &mut egui::Ui, x: &Extra, blocks: &[Block], jump: &mut Option<usize>) {
    let _ = x;
    for (i, b) in blocks.iter().enumerate() {
        let r = match b {
            Block::Part(t) => {
                ui.add_space(10.0);
                ui.label(egui::RichText::new(t).size(20.0).strong().color(theme::ORANGE))
            }
            Block::Heading(t) => {
                ui.add_space(6.0);
                ui.label(egui::RichText::new(t).size(16.0).strong())
            }
            Block::Para { lead, text } => {
                let mut job = egui::text::LayoutJob::default();
                let font = egui::TextStyle::Body.resolve(ui.style());
                if !lead.is_empty() {
                    job.append(&format!("{lead} "), 0.0, egui::TextFormat { font_id: font.clone(), color: theme::TEXT, italics: true, ..Default::default() });
                }
                job.append(text, 0.0, egui::TextFormat { font_id: font, color: theme::TEXT, ..Default::default() });
                job.wrap.max_width = ui.available_width();
                ui.add(egui::Label::new(job).wrap())
            }
            Block::Item(t) => ui.horizontal_top(|ui| {
                ui.label(theme::accent("•"));
                ui.add(egui::Label::new(t).wrap());
            }).response,
            Block::Aside(t) => theme::card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.add(egui::Label::new(theme::muted(t)).wrap());
            }).response,
        };
        if *jump == Some(i) {
            r.scroll_to_me(Some(egui::Align::TOP));
            *jump = None;
        }
        ui.add_space(4.0);
    }
}
