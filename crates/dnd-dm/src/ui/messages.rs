//! The DM's messages: a conversation with each character's player, every
//! whisper with its roll and who heard what, and the rules for whispers.

use crate::app::DmApp;
use crate::ui::theme;
use dnd_core::messages::{Kind, Whisper};
use dnd_core::World;
use eframe::egui;

#[derive(Default)]
pub struct MessagesUi {
    pub open: bool,
    /// The character whose conversation is open; `None`: every whisper.
    with: Option<String>,
    draft: String,
}

/// A line of the DM's view, a message or a whisper, in time order.
enum Line<'a> {
    Message(&'a dnd_core::messages::Message),
    Whisper(&'a Whisper),
}

impl Line<'_> {
    fn key(&self) -> (&str, u8, u64) {
        match self {
            Line::Message(m) => (m.time.as_str(), 1, m.id),
            Line::Whisper(w) => (w.time.as_str(), 0, w.id),
        }
    }
}

fn unread(w: &World) -> usize {
    w.campaign.characters.iter().map(|c| w.unread_by_dm(&c.id)).sum()
}

/// The ✉ button of the top bar, with what is new.
pub fn button(app: &mut DmApp, ui: &mut egui::Ui) {
    if app.no_campaign {
        return;
    }
    let n = unread(&app.world.read().unwrap());
    let text = if n > 0 { egui::RichText::new(format!("✉ {n}")).color(theme::ORANGE).strong() } else { egui::RichText::new("✉") };
    let tip = if n > 0 { format!("{n} new from your players: messages and whispers") } else { "Messages with your players, and their whispers".to_string() };
    if ui.selectable_label(app.messages.open, text).on_hover_text(tip).clicked() {
        app.messages.open = !app.messages.open;
    }
}

fn time(t: &str) -> &str {
    t.get(11..).unwrap_or(t)
}

fn whisper_card(ui: &mut egui::Ui, w: &World, x: &Whisper) {
    let by = w.campaign.character(&x.from).map(|c| c.name.clone()).unwrap_or_default();
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new(format!("{by} whispers to {}", w.whisper_to(&x.to))).color(theme::PC_BLUE).strong());
        match x.total {
            Some(t) => drop(ui.label(theme::muted(format!("Stealth {t}")))),
            None => drop(ui.label(theme::muted("waiting for the Stealth roll…"))),
        }
        ui.label(theme::muted(time(&x.time)).small());
    });
    ui.label(egui::RichText::new(&x.text).size(15.0));
    if x.total.is_some() {
        let names = |f: &dyn Fn(&dnd_core::messages::Overheard) -> bool| x.overheard.iter().filter(|o| f(o)).map(|o| format!("{} ({})", o.name, o.passive)).collect::<Vec<_>>();
        for (what, l, col) in [
            ("Heard the words", names(&|o| o.words), theme::BAD),
            ("Heard whispering", names(&|o| o.heard && !o.words), theme::ORANGE),
            ("Heard nothing", names(&|o| o.creature && !o.heard), theme::MUTED),
        ] {
            if !l.is_empty() {
                ui.label(egui::RichText::new(format!("{what}: {}", l.join(", "))).color(col).small());
            }
        }
        if x.overheard.iter().all(|o| !o.heard) {
            ui.label(theme::muted("Nobody else heard it.").small());
        }
    }
}

pub fn window(app: &mut DmApp, ctx: &egui::Context) {
    if !app.messages.open || app.no_campaign {
        return;
    }
    let mut open = true;
    let st = &mut app.messages;
    let mut w = app.world.write().unwrap();
    let people: Vec<(String, String, usize)> = w.campaign.characters.iter().map(|c| (c.id.clone(), c.name.clone(), w.unread_by_dm(&c.id))).collect();
    if st.with.as_ref().is_some_and(|id| !people.iter().any(|p| p.0 == *id)) {
        st.with = None;
    }
    egui::Window::new("✉ Messages").id(egui::Id::new("dm_messages")).open(&mut open).default_size([640.0, 480.0]).min_width(560.0).resizable(true).show(ctx, |ui| {
        ui.horizontal_top(|ui| {
            // who
            ui.vertical(|ui| {
                ui.set_width(160.0);
                if ui.selectable_label(st.with.is_none(), "All whispers").clicked() {
                    st.with = None;
                }
                ui.separator();
                for (id, name, n) in &people {
                    let text = if *n > 0 { egui::RichText::new(format!("{name}  ● {n}")).color(theme::ORANGE) } else { egui::RichText::new(name) };
                    if ui.selectable_label(st.with.as_deref() == Some(id), text).clicked() {
                        st.with = Some(id.clone());
                    }
                }
                if people.is_empty() {
                    ui.label(theme::muted("No characters in this campaign yet."));
                }
                ui.add_space(10.0);
                egui::CollapsingHeader::new(theme::muted("Whispers")).id_salt("whisper_rules").show(ui, |ui| {
                    let s = &mut w.campaign.settings;
                    let mut changed = ui.checkbox(&mut s.whispers, "Players may whisper").on_hover_text("A player writes what they whisper and to whom, then rolls Dexterity (Stealth). The others near them compare their passive Perception with it. You always get the words").changed();
                    ui.add_enabled_ui(s.whispers, |ui| {
                        ui.label(theme::muted("Meeting the roll: they hear whispering. Beating it by"));
                        ui.horizontal(|ui| {
                            changed |= ui.add(egui::DragValue::new(&mut s.whisper_words).range(1..=20)).changed();
                            ui.label("or more: the words");
                        });
                        ui.horizontal(|ui| {
                            ui.label("Carries");
                            changed |= ui.add(egui::DragValue::new(&mut s.whisper_feet).range(5..=300).speed(5.0).suffix(" ft")).on_hover_text("When the whisperer and a listener both stand on the map. Anyone not on it is taken to be near").changed();
                        });
                    });
                    if changed {
                        w.touch();
                    }
                });
            });
            ui.separator();
            // what was said
            ui.vertical(|ui| {
                match st.with.clone() {
                    None => {
                        ui.label(theme::accent("Every whisper").strong());
                        let mut list: Vec<&Whisper> = w.campaign.post.whispers.iter().collect();
                        list.sort_by(|a, b| (b.time.as_str(), b.id).cmp(&(a.time.as_str(), a.id)));
                        egui::ScrollArea::vertical().id_salt("whispers").auto_shrink([false, false]).show(ui, |ui| {
                            if list.is_empty() {
                                ui.label(theme::muted("No whispers yet. Players whisper from the ✉ Messages page of their app."));
                            }
                            for x in list {
                                theme::card().show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    whisper_card(ui, &w, x);
                                });
                                ui.add_space(4.0);
                            }
                        });
                        let read: Vec<String> = people.iter().filter(|p| p.2 > 0).map(|p| p.0.clone()).collect();
                        // whispers seen here; messages stay new until their conversation is opened
                        for id in read {
                            let fresh = w.campaign.post.whispers.iter().any(|x| x.from == id && !x.read && x.total.is_some());
                            if fresh {
                                for x in w.campaign.post.whispers.iter_mut().filter(|x| x.from == id && x.total.is_some()) {
                                    x.read = true;
                                }
                                w.touch();
                            }
                        }
                    }
                    Some(id) => {
                        let name = people.iter().find(|p| p.0 == id).map(|p| p.1.clone()).unwrap_or_default();
                        ui.label(theme::accent(format!("{name}'s player")).strong());
                        let mut sent = false;
                        ui.horizontal(|ui| {
                            let edit = ui.add(theme::line_edit(&mut st.draft).hint_text(format!("a message only {name}'s player reads")).desired_width(ui.available_width() - 70.0));
                            let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                            if (ui.add_enabled(!st.draft.trim().is_empty(), egui::Button::new("Send")).clicked() || enter) && !st.draft.trim().is_empty() {
                                sent = true;
                            }
                        });
                        if sent && w.send_message(&id, true, &st.draft).is_ok() {
                            st.draft.clear();
                        }
                        let mut lines: Vec<Line> = w.campaign.post.messages.iter().filter(|m| m.character == id).map(Line::Message).collect();
                        lines.extend(w.campaign.post.whispers.iter().filter(|x| x.from == id).map(Line::Whisper));
                        lines.sort_by(|a, b| b.key().cmp(&a.key()));
                        egui::ScrollArea::vertical().id_salt(("talk", &id)).auto_shrink([false, false]).show(ui, |ui| {
                            if lines.is_empty() {
                                ui.label(theme::muted("Nothing yet."));
                            }
                            for l in &lines {
                                theme::card().show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    match l {
                                        Line::Whisper(x) => whisper_card(ui, &w, x),
                                        Line::Message(m) => {
                                            let (head, col) = match m.kind {
                                                Kind::Said if m.from_dm => ("You".to_string(), theme::MUTED),
                                                Kind::Said => (name.clone(), theme::ORANGE),
                                                Kind::Whisper if m.to == "you" || m.to == "the party" => (format!("{} whispered to {}", m.by, if m.to == "you" { name.as_str() } else { "the party" }), theme::PC_BLUE),
                                                Kind::Whisper => (format!("👂 {name} overheard {} whisper to {}", m.by, m.to), theme::GOOD),
                                                Kind::Heard => (format!("👂 {name} heard {} whispering to {}", m.by, m.to), theme::GOOD),
                                            };
                                            ui.horizontal(|ui| {
                                                ui.label(egui::RichText::new(head).color(col).strong());
                                                ui.label(theme::muted(time(&m.time)).small());
                                            });
                                            if !m.text.is_empty() {
                                                ui.add(egui::Label::new(egui::RichText::new(&m.text).size(15.0)).selectable(true));
                                            }
                                        }
                                    }
                                });
                                ui.add_space(4.0);
                            }
                        });
                        if w.unread_by_dm(&id) > 0 {
                            w.read_messages(&id, true);
                        }
                    }
                }
            });
        });
    });
    drop(w);
    if !open {
        app.messages.open = false;
    }
}

impl MessagesUi {
    /// `DND_DM_MESSAGES=all|<character id>` starts with the window open (pictures).
    pub fn from_env() -> Self {
        match std::env::var("DND_DM_MESSAGES") {
            Ok(v) => Self { open: true, with: (v != "all").then_some(v), ..Default::default() },
            Err(_) => Self::default(),
        }
    }
}
