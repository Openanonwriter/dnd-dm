//! The Messages page: the player's conversation with the DM, what they
//! whispered and overheard, and writing a message or a whisper.

use crate::app::{PlayerApp, Tab};
use crate::client::Cmd;
use crate::theme;
use dnd_core::messages::{Kind, Message, MessagesView, WhisperTo, LONGEST};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Mode {
    #[default]
    Dm,
    Whisper,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
enum Who {
    #[default]
    Party,
    /// Characters of the party, by id.
    Some(Vec<String>),
    Npc,
}

#[derive(Default)]
pub struct Messages {
    pub view: MessagesView,
    mode: Mode,
    who: Who,
    npc: String,
    draft: String,
    /// Told the DM's app all was read, for this many messages.
    read_sent: usize,
}

impl Messages {
    pub fn arrived(&mut self, view: MessagesView) {
        if view.messages.len() < self.read_sent {
            self.read_sent = 0;
        }
        self.view = view;
    }

    pub fn unread(&self) -> usize {
        self.view.unread()
    }
}

/// How a message reads: whose it is, and what it says.
fn heading(m: &Message, me: &str) -> (String, egui::Color32) {
    match m.kind {
        Kind::Said if m.from_dm => ("DM".into(), theme::ORANGE),
        Kind::Said => (format!("{me} to the DM"), theme::MUTED),
        Kind::Whisper if m.to == "you" => (format!("{} whispers to you", m.by), theme::PC_BLUE),
        Kind::Whisper if m.to == "the party" => (format!("{} whispers to the party", m.by), theme::PC_BLUE),
        Kind::Whisper => (format!("👂 You overhear {} whisper to {}", m.by, m.to), theme::GOOD),
        Kind::Heard => (format!("👂 You hear {} whispering to {}.", m.by, m.to), theme::GOOD),
    }
}

/// New messages, at the top of every page but this one.
pub fn reminder(app: &mut PlayerApp, ui: &mut egui::Ui) {
    let n = app.ui_state.messages.unread();
    if !app.online || app.viewing_local.is_some() || app.tab == Tab::Messages || n == 0 {
        return;
    }
    let what = if n == 1 { "✉ A new message".to_string() } else { format!("✉ {n} new messages") };
    if ui.add(theme::primary(&what)).clicked() {
        app.tab = Tab::Messages;
    }
}

pub fn tab(app: &mut PlayerApp, ui: &mut egui::Ui) {
    if !app.online {
        ui.add_space(30.0);
        ui.vertical_centered(|ui| ui.label(theme::muted("Messages go through the DM's server. They are here when you are connected.")));
        return;
    }
    let me = app.character.as_ref().map(|c| c.name.clone()).unwrap_or_default();
    let st = &mut app.ui_state.messages;
    // seen now
    let n = st.view.messages.len();
    let mut read = false;
    if st.view.unread() > 0 && st.read_sent != n {
        st.read_sent = n;
        read = true;
        for m in st.view.messages.iter_mut().filter(|m| !m.for_dm()) {
            m.read = true;
        }
    }

    // writing
    let mut send = None;
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        if !st.view.whispers {
            st.mode = Mode::Dm;
        } else if let Some(i) = theme::segmented(ui, &["✉ To the DM", "Whisper"], (st.mode == Mode::Whisper) as usize) {
            st.mode = if i == 0 { Mode::Dm } else { Mode::Whisper };
        }
        if st.mode == Mode::Whisper {
            ui.add_space(6.0);
            ui.label(theme::muted("Whisper to"));
            ui.horizontal_wrapped(|ui| {
                if theme::chip(ui, st.who == Who::Party, "The party").clicked() {
                    st.who = Who::Party;
                }
                for (id, name) in &st.view.party {
                    let on = matches!(&st.who, Who::Some(ids) if ids.contains(id));
                    if theme::chip(ui, on, name.as_str()).clicked() {
                        let mut ids = match &st.who {
                            Who::Some(ids) => ids.clone(),
                            _ => Vec::new(),
                        };
                        if on {
                            ids.retain(|i| i != id);
                        } else {
                            ids.push(id.clone());
                        }
                        st.who = if ids.is_empty() { Who::Party } else { Who::Some(ids) };
                    }
                }
                if theme::chip(ui, st.who == Who::Npc, "Someone else").clicked() {
                    st.who = Who::Npc;
                }
            });
            if st.who == Who::Npc {
                ui.add(theme::line_edit(&mut st.npc).hint_text("who? (the innkeeper, Old Mara…)").desired_width(f32::INFINITY));
            }
        }
        ui.add_space(6.0);
        let hint = if st.mode == Mode::Whisper { "what you whisper" } else { "a message only the DM reads" };
        ui.add(egui::TextEdit::multiline(&mut st.draft).hint_text(hint).desired_rows(3).desired_width(f32::INFINITY).char_limit(LONGEST));
        ui.add_space(4.0);
        let ready = !st.draft.trim().is_empty() && !(st.mode == Mode::Whisper && st.who == Who::Npc && st.npc.trim().is_empty());
        let wide = ui.available_width();
        if st.mode == Mode::Whisper {
            if ui.add_enabled(ready, egui::Button::new(theme::accent("Whisper")).min_size(egui::vec2(wide, theme::H_CTRL))).clicked() {
                let to = match &st.who {
                    Who::Party => WhisperTo::Party,
                    Who::Some(ids) => WhisperTo::Characters { ids: ids.clone() },
                    Who::Npc => WhisperTo::Npc { name: st.npc.trim().to_string() },
                };
                send = Some(Cmd::Whisper { to, text: st.draft.trim().to_string() });
            }
            ui.label(theme::muted("Then you roll Stealth. The others near you may hear you whispering, or even the words. Your DM hears it all.").small());
        } else if ui.add_enabled(ready, theme::primary("✉ Send to the DM").min_size(egui::vec2(wide, theme::H_CTRL))).clicked() {
            send = Some(Cmd::Message(st.draft.trim().to_string()));
        }
    });
    if send.is_some() {
        st.draft.clear();
    }

    // the conversation, newest first
    ui.add_space(8.0);
    if st.view.messages.is_empty() {
        ui.label(theme::muted("Nothing yet. What you write here only the DM reads."));
    }
    for m in st.view.messages.iter().rev() {
        let (head, col) = heading(m, &me);
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new(head).color(col).strong());
                ui.label(theme::muted(m.time.get(11..).unwrap_or(&m.time)).small());
            });
            if !m.text.is_empty() {
                ui.add(egui::Label::new(egui::RichText::new(&m.text).size(17.0)).wrap().selectable(true));
            }
        });
        ui.add_space(4.0);
    }
    if let Some(c) = send {
        app.act(c);
    }
    if read {
        app.act(Cmd::MessagesRead);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn how_messages_read() {
        let m = |kind, from_dm, to: &str| Message { kind, from_dm, by: "Thia".into(), to: to.into(), ..Default::default() };
        assert_eq!(heading(&m(Kind::Said, true, ""), "Bo").0, "DM");
        assert_eq!(heading(&m(Kind::Said, false, ""), "Bo").0, "Bo to the DM");
        assert_eq!(heading(&m(Kind::Whisper, false, "you"), "Bo").0, "Thia whispers to you");
        assert_eq!(heading(&m(Kind::Whisper, false, "Borin"), "Bo").0, "👂 You overhear Thia whisper to Borin");
        assert_eq!(heading(&m(Kind::Heard, false, "Old Mara"), "Bo").0, "👂 You hear Thia whispering to Old Mara.");
    }
}
