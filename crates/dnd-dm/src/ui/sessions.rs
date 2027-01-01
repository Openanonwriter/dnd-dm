//! The Campaign notes tab: a list of sessions, each with its prep and notes.

use crate::app::DmApp;
use crate::ui::campaign::Tab;
use crate::ui::creature_jump::names_like;
use crate::ui::setting::{date_edit, link_edit_with, linked_text, unique_event_id, Complete, LinkClick};
use dnd_core::campaign_files::{self, CampaignFile};
use crate::ui::{heading, theme};
use dnd_core::sessions::session_name;
use dnd_core::modules::PageRef;
use dnd_core::wikilinks::{Piece, Target};
use dnd_core::setting::{Setting, TimelineEvent, Visibility};
use eframe::egui;

#[derive(Default)]
pub struct SessionsUi {
    /// The session open, by its number; none: the current one.
    pub selected: Option<u32>,
    prep_editing: bool,
    notes_editing: bool,
    /// A `[[link]]` being typed.
    complete: Option<Complete>,
    deleting: bool,
    event_title: String,
    /// What the XP box did last, and whether it failed.
    xp_note: Option<(String, bool)>,
}

impl SessionsUi {
    pub fn open(&mut self, number: Option<u32>) {
        *self = Self { selected: number, ..Default::default() };
    }
    /// The current session, with its prep to read and its notes to write.
    pub fn start_game(&mut self) {
        self.open(None);
        self.notes_editing = true;
    }
}

/// What the `[[links]]` in a campaign's texts can lead to: the setting's
/// entries and the campaign's own files. Creatures' names are links too,
/// without brackets.
pub struct Links<'a> {
    setting: Option<&'a Setting>,
    /// Copied, as the texts are among them.
    files: Vec<CampaignFile>,
    names: Vec<(String, String)>,
    /// The Campaign Guide's pages: a link leads to one when nothing else has
    /// its name.
    pages: Vec<PageRef>,
    lib: &'a dnd_core::Library,
}

impl<'a> Links<'a> {
    pub fn new(setting: Option<&'a Setting>, files: &[CampaignFile], lib: &'a dnd_core::Library) -> Self {
        let mut names = setting.map(|s| s.link_names()).unwrap_or_default();
        let own: Vec<CampaignFile> = files.iter().filter(|f| setting.and_then(|s| s.entity(&f.entry)).is_none()).cloned().collect();
        for f in &own {
            names.extend(std::iter::once(&f.name).chain(f.aliases.iter().map(|a| &a.name)).filter(|n| !n.trim().is_empty()).map(|n| (f.id.clone(), n.clone())));
        }
        Self { setting, files: own, names, pages: Vec::new(), lib }
    }

    pub fn with_pages(mut self, pages: Vec<PageRef>) -> Self {
        self.pages = pages;
        self
    }

    /// In a module's texts, its own pages are looked for first.
    pub fn of_module(mut self, module: &str) -> Self {
        let own = format!("{module}/");
        self.pages.sort_by_key(|p| !p.link.starts_with(&own));
        self
    }

    pub fn names(&self) -> &[(String, String)] {
        &self.names
    }

    pub fn lib(&self) -> &'a dnd_core::Library {
        self.lib
    }

    pub fn calendar(&self) -> dnd_core::setting::Calendar {
        self.setting.map(|s| s.calendar.clone()).unwrap_or_default()
    }

    /// Pages to offer while a link is typed.
    pub fn pages_like(&self, typed: &str) -> Vec<String> {
        let t = typed.trim().to_lowercase();
        self.pages.iter().filter(|p| !t.is_empty() && p.title.to_lowercase().contains(&t)).map(|p| p.title.clone()).take(6).collect()
    }

    /// A text cut into words and links.
    pub fn pieces(&self, text: &str) -> Vec<Piece> {
        let mut out = dnd_core::creature_links::link(self.lib, campaign_files::pieces(self.setting, &self.files, text), &self.names);
        for p in &mut out {
            if let Piece::Link { target, raw, shown } = p {
                if *target == Target::Missing {
                    let name = dnd_core::wikilinks::wikilinks(raw).first().map(|l| l.target.trim().to_string()).unwrap_or_default();
                    // [[page:The Mill]] is a page, whatever else has the name
                    let only = name.strip_prefix("page:");
                    if let Some(p) = self.pages.iter().find(|p| p.named(only.unwrap_or(&name))) {
                        *target = Target::Page(p.link.clone());
                        if only.is_some() && *shown == name {
                            *shown = p.title.clone();
                        }
                    }
                }
            }
        }
        out
    }
}

/// A text of the campaign with its links. Returns the one clicked.
pub fn read_text(ui: &mut egui::Ui, text: &str, links: &Links) -> Option<LinkClick> {
    if text.trim().is_empty() {
        return None;
    }
    linked_text(ui, &links.pieces(text), &links.calendar(), &links.names)
}

/// A text of the campaign, in a box of its own.
pub struct Text<'a> {
    pub title: &'a str,
    pub about: &'a str,
    pub hint: &'a str,
}

/// A text read with its links, or written. Returns a link clicked.
pub fn text_box(ui: &mut egui::Ui, what: Text, text: &mut String, editing: &mut bool, complete: &mut Option<Complete>, links: &Links) -> Option<LinkClick> {
    let mut clicked = None;
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(theme::accent(what.title).strong().size(16.0)).on_hover_text(what.about);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(if *editing { "✔ Done" } else { "✏ Edit" }).clicked() {
                    *editing = !*editing;
                    *complete = None;
                }
            });
        });
        if *editing {
            link_edit_with(ui, text, &links.names, complete, what.title, what.hint, 10, Some(&|t| names_like(links.lib, t).into_iter().chain(links.pages_like(t)).collect()));
        } else if text.trim().is_empty() {
            ui.label(theme::muted("Nothing written yet."));
        } else {
            clicked = read_text(ui, text, links);
        }
    });
    clicked
}

pub fn tab(app: &mut DmApp, ui: &mut egui::Ui) {
    let mut clicked = None;
    let mut to_timeline: Option<String> = None;
    {
        let mut guard = app.world.write().unwrap();
        let w = &mut *guard;
        let st = &mut app.campaign.sessions;
        let word = w.setting.as_ref().map(|s| s.terms.session.clone()).filter(|t| !t.trim().is_empty()).unwrap_or_else(|| "Session".into());
        let before = (w.campaign.sessions.clone(), w.campaign.audio.clone());
        let mut event_added = false;
        if !st.selected.is_some_and(|n| w.campaign.sessions.iter().any(|s| s.number == n)) {
            st.selected = w.campaign.current_session();
        }
        // the campaign's sound: dropped files go in its audio folder
        let sounds = crate::ui::sounds::dropped(ui.ctx());
        if !sounds.is_empty() && app.transcript.wants_drop() {
            // but a recording asked for goes to its session
            app.transcript.take_drop(&sounds[0], w, &app.paths.root, ui.ctx());
        } else if !sounds.is_empty() {
            match w.save_dir.clone() {
                Some(dir) => {
                    if let Err(e) = crate::ui::sounds::add_dropped(&sounds, &dir, dnd_core::audio::AUDIO_FOLDER, &mut w.campaign.audio) {
                        app.audio.error = e;
                    }
                }
                None => app.audio.error = "Give the campaign a name first: its sound is kept in its folder.".into(),
            }
        }

        egui::SidePanel::left("session_list").resizable(true).default_width(230.0).show_inside(ui, |ui| {
            if ui.add(theme::primary(&format!("➕ New {}", word.to_lowercase()))).on_hover_text("Becomes the current one, which Start game opens").clicked() {
                let today = w.setting.as_ref().and(w.campaign.date.clone());
                let n = w.campaign.new_session(today);
                st.open(Some(n));
                st.prep_editing = true;
            }
            ui.add_space(4.0);
            theme::edge_scroll(ui, egui::ScrollArea::vertical(), |ui| {
                for s in w.campaign.sessions.iter().rev() {
                    let on = st.selected == Some(s.number);
                    if theme::short_chip(ui, on, &session_name(&word, s.number, &s.title), 0.0).clicked() && !on {
                        st.open(Some(s.number));
                    }
                    let date = s.date.as_ref().zip(w.setting.as_ref()).map(|(d, t)| t.calendar.format(d));
                    let now = (w.campaign.current_session() == Some(s.number)).then(|| "Current".to_string());
                    let line: Vec<String> = now.into_iter().chain(date).collect();
                    if !line.is_empty() {
                        ui.add(egui::Label::new(theme::muted(line.join(" · ")).small()).wrap());
                    }
                }
            });
        });
        egui::CentralPanel::default().show_inside(ui, |ui| {
            theme::edge_scroll(ui, egui::ScrollArea::vertical().id_salt(("session", st.selected)), |ui| {
                let pages = w.book_pages();
                let setting = w.setting.as_ref();
                let Some(i) = w.campaign.sessions.iter().position(|s| Some(s.number) == st.selected) else {
                    heading(ui, "Campaign notes");
                    ui.label(theme::muted(format!("Make a {} on the left to write its prep, and its notes as you play.", word.to_lowercase())));
                    return;
                };
                let links = Links::new(setting, &w.campaign.files, &w.library).with_pages(pages);
                let recordings = crate::ui::transcript::home(&app.paths.root, &w.campaign.recordings);
                let s = &mut w.campaign.sessions[i];
                let number = s.number;
                let mut delete = false;
                ui.horizontal_wrapped(|ui| {
                    ui.label(theme::accent(format!("{word} {number}")).strong().size(20.0));
                    ui.add(theme::line_edit(&mut s.title).hint_text("a title").desired_width(260.0));
                    if st.deleting {
                        delete = ui.add(egui::Button::new("Delete for good").fill(theme::BAD)).on_hover_text("Its prep, notes, recording and transcript go too. Its events stay on the timeline").clicked();
                        if ui.button("Cancel").clicked() {
                            st.deleting = false;
                        }
                    } else if ui.add_enabled(!app.transcript.importing(number), egui::Button::new("🗑 Delete")).clicked() {
                        st.deleting = true;
                    }
                });
                if let Some(t) = setting {
                    let mut clear = false;
                    match s.date.as_mut() {
                        Some(d) => {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(egui::RichText::new(t.calendar.format(d)).color(theme::ORANGE));
                                clear = ui.small_button("✖").on_hover_text("No date").clicked();
                            });
                            date_edit(ui, &t.calendar, d, &format!("session_{number}"));
                        }
                        None => {
                            if ui.button("📅 Set the in-game date").on_hover_text("Puts it in its place on the timelines").clicked() {
                                s.date = Some(w.campaign.date.clone().unwrap_or_else(|| t.calendar.first_day(1)));
                            }
                        }
                    }
                    if clear {
                        s.date = None;
                    }
                }
                ui.add_space(4.0);
                let about = match setting {
                    Some(t) => format!("What happened. It can be read on the timeline of {} too, under this campaign's name. Players don't see it.", t.name),
                    None => "What happened. Players don't see it.".to_string(),
                };
                let prep = Text { title: "Prep", about: "Your plan for it. It stays in this campaign.", hint: "What's coming up, who wants what, what could go wrong…" };
                let notes = Text { title: "Notes", about: &about, hint: "What happened, who they met, loose threads…" };
                // side by side where there is room
                let n = if ui.available_width() >= 820.0 { 2 } else { 1 };
                ui.columns(n, |c| {
                    let a = text_box(&mut c[0], prep, &mut s.prep, &mut st.prep_editing, &mut st.complete, &links);
                    if n == 1 {
                        c[0].add_space(6.0);
                    }
                    let b = text_box(&mut c[n - 1], notes, &mut s.notes, &mut st.notes_editing, &mut st.complete, &links);
                    clicked = a.or(b);
                });
                ui.label(theme::muted(if setting.is_some() { "[[a name]] links an entry of the setting or of the campaign's Files, [[a date]] a day of its calendar. Creatures' names become links on their own." } else { "[[a name]] links an entry of the campaign's Files. Creatures' names become links on their own." }).small());
                ui.add_space(6.0);
                crate::ui::xp_box::show(ui, w, number, &mut st.xp_note);
                ui.add_space(6.0);
                let s = &mut w.campaign.sessions[i];
                crate::ui::transcript::section(ui, &mut app.transcript, &mut app.prefs, &app.paths.root, &recordings, number, &mut s.notes);
                let session_date = s.date.clone();

                // what happened, for the timeline
                theme::section(ui, "Events");
                let key = w.campaign.key.clone();
                let has_setting = w.setting.is_some();
                let cal = w.setting.as_ref().map(|t| t.calendar.clone()).unwrap_or_default();
                let list: &Vec<TimelineEvent> = w.setting.as_ref().map(|t| &t.timeline).unwrap_or(&w.campaign.events);
                let mut mine: Vec<&TimelineEvent> = list.iter().filter(|e| !has_setting || e.campaign == key).collect();
                mine.sort_by_key(|e| cal.ordinal(&e.date));
                for e in mine.iter().filter(|e| e.session == Some(number)) {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(egui::RichText::new(cal.format(&e.date)).color(theme::ORANGE));
                        if ui.link(&e.title).on_hover_text("Open on the Timeline tab").clicked() {
                            to_timeline = Some(e.id.clone());
                        }
                    });
                }
                let last = mine.last().map(|e| e.date.clone());
                ui.horizontal_wrapped(|ui| {
                    let typed = ui.add(theme::line_edit(&mut st.event_title).hint_text("something that happened").desired_width(300.0));
                    let ready = !st.event_title.trim().is_empty();
                    let go = ui.add_enabled(ready, egui::Button::new("➕ Add to the timeline")).clicked() || (typed.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
                    if go && ready {
                        let title = std::mem::take(&mut st.event_title).trim().to_string();
                        let today = w.setting.as_ref().and(w.campaign.date.clone());
                        let date = session_date.or(today).or(last).unwrap_or_else(|| cal.first_day(1));
                        let timeline = w.setting.as_mut().map(|t| &mut t.timeline).unwrap_or(&mut w.campaign.events);
                        let id = unique_event_id(timeline, &title);
                        timeline.push(TimelineEvent { id, title, date, kind: "history".into(), visibility: Visibility::Dm, campaign: key, session: Some(number), entities: Vec::new(), description: String::new(), audio: Vec::new() });
                        event_added = true;
                    }
                });
                ui.add_space(6.0);
                egui::CollapsingHeader::new(theme::accent(format!("♫ Campaign sound ({})", w.campaign.audio.len()))).id_salt("campaign_sound").show(ui, |ui| {
                    let dir = w.save_dir.clone();
                    crate::ui::sounds::track_list(ui, "campaign_audio", &mut w.campaign.audio, dir.as_deref(), &mut app.audio, " to the campaign. Write [[audio:its name]] in the notes for a ▶ button there");
                });
                if delete {
                    w.campaign.sessions.remove(i);
                    if !w.campaign.recordings.is_empty() {
                        app.transcript.forget(&recordings, number);
                    }
                    st.open(None);
                }
            });
        });
        if event_added || before.0 != w.campaign.sessions || before.1 != w.campaign.audio {
            w.touch();
        }
    }
    if let Some(id) = to_timeline {
        app.campaign.setting.open_event(id);
        app.campaign.tab = Tab::Timeline;
    } else if let Some(c) = clicked {
        crate::ui::campaign_files::follow(app, c);
    }
}
