//! The Soundboard's Voices tab: say a line into the microphone, hear it in
//! other voices, and keep it with the NPC who says it (or as a pad). The
//! voice is saved on the NPC, so the next line, months later, sounds like the
//! same person. What was really said is kept beside each line, so lines can be
//! made again when the voice is changed.

use crate::audio::{AudioPlayer, LISTENING};
use crate::ui::theme;
use crate::ui::transcript::Mic;
use crate::voice::{change, middle_pitch, Take, LONGEST};
use dnd_core::audio::{Track, AUDIO_FOLDER};
use dnd_core::setting::{Entity, Setting};
use dnd_core::soundboard::{Board, Pad, Section};
use dnd_core::voices::{Like, NamedVoice, Voice, READY};
use eframe::egui;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;

/// What was really said, in the audio folder.
const TAKES: &str = "takes";

#[derive(Default)]
pub struct VoicesState {
    /// Whose voice: a setting entry's id; none for a voice of nobody's.
    who: Option<String>,
    /// `who` was just picked, so their voice is to be put on.
    picked: bool,
    search: String,
    voice: Voice,
    recording: Option<Recording>,
    take: Option<Arc<Take>>,
    /// `take` in the voice it was last made in.
    made: Option<(Voice, Arc<Take>)>,
    making: Option<(Receiver<Take>, Voice, After)>,
    redoing: Option<Receiver<(usize, Vec<String>)>>,
    line: String,
    pad: bool,
    section: usize,
    /// The name to keep a voice of nobody's under.
    named: String,
    /// Saving a voice makes the lines already kept again in it.
    leave_lines: bool,
    note: String,
    error: String,
    /// The pass the tab was last drawn in: elsewhere, the microphone is off.
    drawn: u64,
    set_up: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum After {
    Listen,
    Keep,
}

struct Recording {
    mic: Mic,
    said: Vec<f32>,
    level: f32,
}

impl Recording {
    fn take_in(&mut self) -> Result<(), String> {
        let ch = usize::from(self.mic.channels.max(1));
        while let Ok(block) = self.mic.rx.try_recv() {
            let block = block?;
            self.level = (self.level * 0.8).max(block.iter().fold(0.0f32, |m, s| m.max(s.abs())));
            self.said.extend(block.chunks(ch).map(|c| c.iter().sum::<f32>() / c.len() as f32));
        }
        Ok(())
    }
    fn seconds(&self) -> f32 {
        self.said.len() as f32 / self.mic.rate as f32
    }
}

/// What the tab needs of the app.
pub struct Around<'a> {
    pub board_dir: &'a Path,
    /// The open setting's id and folder.
    pub setting: Option<(&'a str, &'a Path)>,
    pub world: &'a dnd_server::SharedWorld,
    pub microphone: &'a str,
}

/// Where what was really said is, for a track of `dir`'s.
fn take_of(dir: &Path, t: &Track) -> Option<PathBuf> {
    let file = Path::new(&t.file);
    (file.parent() == Some(Path::new(AUDIO_FOLDER))).then(|| dir.join(AUDIO_FOLDER).join(TAKES).join(file.file_name().unwrap_or_default())).filter(|p| p.is_file())
}

/// Write a line and what was really said into `dir`'s audio folder, under a
/// name nothing there has. The line's file, as a track names it.
fn write_line(dir: &Path, name: &str, said: &Take, line: &Take) -> Result<String, String> {
    let takes = dir.join(AUDIO_FOLDER).join(TAKES);
    std::fs::create_dir_all(&takes).map_err(|e| format!("can't make {}: {e}", takes.display()))?;
    let stem: String = name.chars().map(|c| if c.is_alphanumeric() || " '-_".contains(c) { c } else { '-' }).take(80).collect();
    let stem = stem.trim().trim_start_matches('_');
    let stem = if stem.is_empty() { "line" } else { stem };
    let file = (1..).map(|n| if n == 1 { format!("{stem}.wav") } else { format!("{stem} {n}.wav") }).find(|f| !dir.join(AUDIO_FOLDER).join(f).exists() && !takes.join(f).exists()).unwrap();
    said.write(&takes.join(&file))?;
    line.write(&dir.join(AUDIO_FOLDER).join(&file))?;
    Ok(format!("{AUDIO_FOLDER}/{file}"))
}

/// Make lines again in another voice, from what was really said. How many,
/// and what went wrong.
fn redo(lines: &[(PathBuf, PathBuf)], v: &Voice) -> (usize, Vec<String>) {
    let mut bad = Vec::new();
    let mut n = 0;
    for (said, line) in lines {
        match Take::read(said).and_then(|t| change(&t, v).write(line)) {
            Ok(()) => n += 1,
            Err(e) => bad.push(e),
        }
    }
    (n, bad)
}

/// The lines an entry has that can be made again: what was said, and the line.
fn lines(dir: &Path, e: &Entity) -> Vec<(PathBuf, PathBuf)> {
    e.audio.iter().filter_map(|t| Some((take_of(dir, t)?, dnd_core::audio::track_path(dir, t)?))).collect()
}

/// Whether an entry is someone who talks.
pub fn talks(e: &Entity) -> bool {
    e.kind.eq_ignore_ascii_case("npc") || e.voice.is_some()
}

impl VoicesState {
    /// Have the tab open on an entry.
    pub fn speak_as(&mut self, id: &str) {
        self.pick(Some(id.to_string()));
    }

    fn pick(&mut self, who: Option<String>) {
        self.who = who;
        self.picked = true;
        self.line.clear();
        self.note.clear();
        self.error.clear();
    }

    /// Every frame, whatever is on screen: the microphone is let go of once
    /// the tab isn't.
    pub fn tick(&mut self, ctx: &egui::Context) {
        if self.recording.is_some() && ctx.cumulative_pass_nr() > self.drawn + 2 {
            self.stop_recording();
        }
    }

    fn stop_recording(&mut self) {
        let Some(mut r) = self.recording.take() else { return };
        if let Err(e) = r.take_in() {
            self.error = format!("The microphone stopped: {e}");
        }
        match Take::heard(r.mic.rate, r.said) {
            Some(t) => {
                self.take = Some(Arc::new(t));
                self.made = None;
                self.making = None;
            }
            None => self.error = "Nothing was heard. Check that the right microphone is picked and isn't muted.".into(),
        }
    }

    /// Male or female: how far is measured once, on the first line there is.
    fn fit(&mut self) {
        if self.voice.like != Like::Recorded && self.voice.lift.is_none() {
            if let Some(t) = &self.take {
                self.voice.lift = Some(self.voice.like.lift_for(middle_pitch(t)));
            }
        }
    }

    /// Make the take in the voice now set, then listen to it or keep it.
    fn make(&mut self, after: After, ctx: &egui::Context) {
        let Some(t) = self.take.clone() else { return };
        let (tx, rx) = channel();
        let (v, ctx) = (self.voice, ctx.clone());
        std::thread::spawn(move || {
            let _ = tx.send(change(&t, &v));
            ctx.request_repaint();
        });
        self.making = Some((rx, v, after));
    }
}

fn clock(secs: f32) -> String {
    format!("{}:{:02}", secs as u32 / 60, secs as u32 % 60)
}

fn slider(ui: &mut egui::Ui, v: &mut i8, range: std::ops::RangeInclusive<i8>, name: &str, about: &str) {
    ui.label(name).on_hover_text(about);
    ui.add(egui::Slider::new(v, range)).on_hover_text(about);
}

pub fn show(ui: &mut egui::Ui, st: &mut VoicesState, board: &mut Board, at: &Around, audio: &mut AudioPlayer, microphone_box: impl FnOnce(&mut egui::Ui)) {
    st.drawn = ui.ctx().cumulative_pass_nr();
    let setting: Option<Setting> = at.world.read().unwrap().setting.clone().filter(|_| at.setting.is_some());
    if !st.set_up {
        st.set_up = true;
        // picture-taking: DND_DM_VOICE names the entry, with something said
        if let (Ok(name), true) = (std::env::var("DND_DM_VOICE"), std::env::var("DND_DM_SHOT").is_ok()) {
            if let Some(e) = setting.as_ref().and_then(|s| s.entities.iter().find(|e| e.name == name)) {
                st.pick(Some(e.id.clone()));
            }
            st.take = Some(Arc::new(Take { rate: 48_000, samples: vec![0.0; 48_000 * 4] }));
        }
    }
    let who: Option<Entity> = st.who.as_ref().and_then(|id| setting.as_ref()?.entity(id).cloned());
    if who.is_none() && st.who.is_some() {
        // another setting was opened, or the entry is gone
        st.pick(None);
    }
    if std::mem::take(&mut st.picked) {
        if let Some(v) = who.as_ref().and_then(|e| e.voice) {
            st.voice = v.within();
        } else if who.is_some() {
            st.voice = Voice::default();
        }
    }
    let voice_was = st.voice;

    // ---------------- what the background work brought
    if let Some(r) = &mut st.recording {
        let failed = r.take_in().is_err();
        if failed || r.seconds() > LONGEST {
            st.stop_recording();
            if failed {
                st.error = "The microphone stopped working.".into();
            }
        }
        ui.ctx().request_repaint();
    }
    let mut keep = None;
    if let Some((rx, v, after)) = &st.making {
        if let Ok(t) = rx.try_recv() {
            let (v, after, t) = (*v, *after, Arc::new(t));
            st.making = None;
            st.made = Some((v, t.clone()));
            match after {
                After::Listen => audio.listen_to(&t),
                After::Keep => keep = Some(t),
            }
        }
    }
    if let Some((n, bad)) = st.redoing.as_ref().and_then(|rx| rx.try_recv().ok()) {
        st.redoing = None;
        if n > 0 {
            st.note = format!("{n} earlier line{} made again in the new voice", if n == 1 { "" } else { "s" });
        }
        if !bad.is_empty() {
            st.error = bad.join("; ");
        }
    }

    // changed below, then put back into the setting
    let mut entity = who.clone();
    let mut pick: Option<Option<String>> = None;
    theme::list_and_entry(ui, 240.0, |cols| {
        // ---------------- who is talking
        let ui = &mut cols[0];
        ui.label(egui::RichText::new("Who is talking?").strong());
        if ui.selectable_label(st.who.is_none(), "Nobody in particular").clicked() {
            pick = Some(None);
        }
        match &setting {
            Some(s) => {
                ui.add(theme::line_edit(&mut st.search).hint_text("Search every entry").desired_width(f32::INFINITY));
                let q = st.search.trim().to_lowercase();
                let mut found: Vec<&Entity> = s.entities.iter().filter(|e| if q.is_empty() { talks(e) } else { e.name.to_lowercase().contains(&q) }).collect();
                found.sort_by_key(|e| (e.voice.is_none(), e.name.to_lowercase()));
                if found.is_empty() {
                    ui.label(theme::muted(if q.is_empty() { "This setting has no NPCs yet: add them on Setting > Files." } else { "No entry by that name." }).small());
                }
                egui::ScrollArea::vertical().id_salt("voices_who").show(ui, |ui| {
                    for e in found {
                        let on = st.who.as_ref() == Some(&e.id);
                        let r = ui.selectable_label(on, if e.voice.is_some() { format!("🔊 {}", e.name) } else { e.name.clone() });
                        if r.on_hover_text(if e.voice.is_some() { "Has a voice" } else { "No voice yet" }).clicked() && !on {
                            pick = Some(Some(e.id.clone()));
                        }
                    }
                });
            }
            None => {
                ui.label(theme::muted("Open a campaign with a setting to give its NPCs voices. Without one, keep voices by name and lines as pads.").small());
            }
        }

        let ui = &mut cols[1];
        theme::edge_scroll(ui, egui::ScrollArea::vertical().id_salt("voices"), |ui| {
            for (text, bad) in [(&mut st.error, true), (&mut st.note, false)] {
                if !text.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        ui.colored_label(if bad { theme::BAD } else { theme::GOOD }, text.as_str());
                        if ui.small_button("✖").clicked() {
                            text.clear();
                        }
                    });
                }
            }
            // ---------------- saying it
            theme::card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    if let Some(r) = &st.recording {
                        let (secs, level) = (r.seconds(), r.level);
                        if ui.button(egui::RichText::new("⏹ Stop").color(theme::BAD)).clicked() {
                            st.stop_recording();
                        }
                        ui.label(clock(secs));
                        ui.add(egui::ProgressBar::new(level.min(1.0)).desired_width(160.0));
                        ui.label(theme::muted(if level > 0.97 { "Too loud: move back a little" } else { "Say the line" }));
                        return;
                    }
                    let text = if st.take.is_some() { "⏺ Say it again" } else { "⏺ Say a line" };
                    if ui.button(text).on_hover_text("Records from the microphone until you press Stop, up to 3 minutes").clicked() {
                        audio.stop_listening();
                        st.error.clear();
                        st.note.clear();
                        match Mic::open(at.microphone) {
                            Ok(mic) => st.recording = Some(Recording { mic, said: Vec::new(), level: 0.0 }),
                            Err(e) => st.error = e,
                        }
                    }
                    if let Some(t) = st.take.clone() {
                        let on = audio.is_playing(Path::new(LISTENING));
                        if st.making.is_some() {
                            ui.spinner();
                        } else if ui.button(if on { "⏹ Stop" } else { "▶ Listen" }).on_hover_text("Hear it in the voice set below").clicked() {
                            match &st.made {
                                _ if on => audio.stop_listening(),
                                Some((v, m)) if *v == st.voice => audio.listen_to(m),
                                _ => st.make(After::Listen, ui.ctx()),
                            }
                        }
                        ui.label(theme::muted(clock(t.seconds().ceil())));
                    }
                });
                if st.take.is_none() && st.recording.is_none() {
                    microphone_box(ui);
                    ui.label(theme::muted("Say a line, then try voices on it: you only have to say it once.").small());
                }
            });

            // ---------------- the voice
            ui.add_space(8.0);
            ui.label(egui::RichText::new(entity.as_ref().map_or("Voice".into(), |e| format!("{}'s voice", e.name))).strong());
            ui.horizontal_wrapped(|ui| {
                let was = st.voice.like;
                for (name, like, about) in [("As recorded", Like::Recorded, "No change to how male or female you sound"), ("Male", Like::Male, "Lower, from a bigger throat"), ("Female", Like::Female, "Higher, from a smaller throat")] {
                    theme::choice(ui, &mut st.voice.like, like, name).on_hover_text(format!("{about}. Goes with any voice below"));
                }
                if st.voice.like != was {
                    st.voice.lift = None;
                }
                st.fit();
                match (st.voice.like, st.voice.lift) {
                    (Like::Recorded, _) => {}
                    (_, None) => {
                        ui.label(theme::muted("Say a line to fit it to your voice").small());
                    }
                    (_, Some(by)) => {
                        let text = if by == 0 { "Your voice is there already".to_string() } else { format!("Fitted to your voice: {by:+}") };
                        ui.label(theme::muted(text).small()).on_hover_text("Kept with the voice, so later lines sound like the same person");
                        if st.take.is_some() && ui.small_button("Fit again").on_hover_text("Measures the line just said: for when somebody else does this voice now").clicked() {
                            st.voice.lift = None;
                            st.fit();
                        }
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                // male or female stays as it is
                let mut plain = st.voice.as_recorded();
                for (name, v) in READY {
                    theme::choice(ui, &mut plain, v, name);
                }
                st.voice = Voice { like: st.voice.like, lift: st.voice.lift, ..plain };
            });
            if !board.voices.is_empty() {
                let mut forget = None;
                ui.horizontal_wrapped(|ui| {
                    ui.label(theme::muted("Yours"));
                    for (i, n) in board.voices.iter().enumerate() {
                        theme::choice(ui, &mut st.voice, n.voice.within(), &n.name).context_menu(|ui| {
                            if ui.button("Forget this voice").clicked() {
                                forget = Some(i);
                                ui.close_menu();
                            }
                        });
                    }
                    ui.label(theme::muted("right-click to forget one").small());
                });
                if let Some(i) = forget {
                    board.voices.remove(i);
                }
            }
            ui.add_space(4.0);
            egui::Grid::new("voice_sliders").num_columns(4).spacing([12.0, 6.0]).show(ui, |ui| {
                let v = &mut st.voice;
                slider(ui, &mut v.pitch, -12..=12, "Pitch", "Lower or higher than you speak");
                slider(ui, &mut v.size, -60..=60, "Size", "A tiny speaker, or a huge one");
                ui.end_row();
                slider(ui, &mut v.growl, 0..=100, "Growl", "Rough, as from the throat");
                slider(ui, &mut v.whisper, 0..=100, "Whisper", "Breath in place of voice");
                ui.end_row();
                slider(ui, &mut v.tremble, 0..=100, "Tremble", "Unsteady: old, frightened or ghostly");
                slider(ui, &mut v.flat, 0..=100, "Flat", "Every word on one note");
                ui.end_row();
                slider(ui, &mut v.double, 0..=100, "Second voice", "A deeper voice speaking along");
                slider(ui, &mut v.metal, 0..=100, "Metal", "The ring of a metal throat");
                ui.end_row();
                slider(ui, &mut v.echo, 0..=100, "Echo", "A great hall around it");
                ui.end_row();
            });
            ui.add_space(4.0);
            match (&mut entity, at.setting) {
                (Some(e), Some((_, dir))) => {
                    let saved = e.voice.map(Voice::within);
                    if saved == Some(st.voice) {
                        ui.label(theme::muted(format!("Saved with {}: every new line starts from it.", e.name)));
                    } else {
                        ui.horizontal_wrapped(|ui| {
                            let earlier = lines(dir, e);
                            if ui.add_enabled(st.redoing.is_none(), theme::primary(&format!("Save as {}'s voice", e.name))).clicked() {
                                e.voice = Some(st.voice);
                                st.note = format!("{}'s voice is saved", e.name);
                                if !earlier.is_empty() && !st.leave_lines {
                                    for (_, line) in &earlier {
                                        audio.stop_path(line);
                                    }
                                    let (tx, rx) = channel();
                                    let (v, ctx, earlier) = (st.voice, ui.ctx().clone(), earlier.clone());
                                    std::thread::spawn(move || {
                                        let _ = tx.send(redo(&earlier, &v));
                                        ctx.request_repaint();
                                    });
                                    st.redoing = Some(rx);
                                }
                            }
                            if let Some(v) = saved {
                                if ui.button("Back to their voice").on_hover_text("Undo what you changed here").clicked() {
                                    st.voice = v;
                                }
                                if !earlier.is_empty() {
                                    let mut also = !st.leave_lines;
                                    ui.checkbox(&mut also, format!("Change their {} earlier line{} too", earlier.len(), if earlier.len() == 1 { "" } else { "s" })).on_hover_text("Makes the lines recorded here again in the new voice, so they all still sound like the same person");
                                    st.leave_lines = !also;
                                }
                            }
                        });
                        if saved.is_some() {
                            ui.label(theme::muted(format!("Not {}'s saved voice. A line kept now has this voice; theirs stays as it was.", e.name)).small());
                        }
                    }
                }
                _ => {
                    ui.horizontal(|ui| {
                        ui.add(theme::line_edit(&mut st.named).hint_text("Name this voice").desired_width(180.0));
                        let name = st.named.trim().to_string();
                        if ui.add_enabled(!name.is_empty(), egui::Button::new("Keep the voice")).on_disabled_hover_text("Give it a name first").clicked() {
                            match board.voices.iter_mut().find(|n| n.name.eq_ignore_ascii_case(&name)) {
                                Some(n) => n.voice = st.voice,
                                None => board.voices.push(NamedVoice { name: name.clone(), voice: st.voice }),
                            }
                            st.note = format!("The voice {name} is kept: it is beside the ready ones now");
                            st.named.clear();
                        }
                    });
                }
            }

            // ---------------- keeping the line
            if st.take.is_some() {
                ui.add_space(8.0);
                theme::card().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        ui.add(theme::line_edit(&mut st.line).hint_text("Name the line (or leave it)").desired_width(220.0));
                        if entity.is_some() {
                            ui.checkbox(&mut st.pad, "Also a pad").on_hover_text("On the Soundboard, beside being on their entry");
                        }
                        if entity.is_none() || st.pad {
                            if let Some(shown) = board.sections.get(st.section).or(board.sections.first()) {
                                egui::ComboBox::from_id_salt("line_section").selected_text(&shown.name).show_ui(ui, |ui| {
                                    for (i, s) in board.sections.iter().enumerate() {
                                        ui.selectable_value(&mut st.section, i, &s.name);
                                    }
                                });
                            }
                        }
                        let text = entity.as_ref().map_or("Keep as a pad".into(), |e| format!("Keep with {}", e.name));
                        if ui.add_enabled(st.making.is_none() && st.recording.is_none(), theme::primary(&text)).clicked() {
                            match &st.made {
                                Some((v, m)) if *v == st.voice => keep = Some(m.clone()),
                                _ => st.make(After::Keep, ui.ctx()),
                            }
                        }
                        if ui.button("Throw away").clicked() {
                            audio.stop_listening();
                            (st.take, st.made, st.making) = (None, None, None);
                        }
                    });
                });
            }

            // ---------------- what they have said so far
            if let (Some(e), Some((_, dir))) = (&mut entity, at.setting) {
                if !e.audio.is_empty() {
                    ui.add_space(8.0);
                    ui.label(egui::RichText::new(format!("{}'s lines and sounds", e.name)).strong()).on_hover_text("Play one to match how you said it");
                    crate::ui::sounds::track_list(ui, "voice_lines", &mut e.audio, Some(dir), audio, " to this entry");
                }
            }
        });
    });
    if st.voice != voice_was {
        audio.stop_listening();
    }

    if let (Some(line), Some(said)) = (keep, st.take.clone()) {
        audio.stop_listening();
        let to = entity.as_mut().zip(at.setting);
        match keep_line(board, at.board_dir, to, &said, &line, st) {
            Ok(note) => {
                st.note = note;
                st.line.clear();
                (st.take, st.made) = (None, None);
            }
            Err(e) => st.error = e,
        }
    }
    if entity != who {
        if let (Some(e), Some(s)) = (entity, at.world.write().unwrap().setting.as_mut()) {
            if let Some(x) = s.entities.iter_mut().find(|x| x.id == e.id) {
                (x.voice, x.audio) = (e.voice, e.audio);
            }
        }
    }
    if let Some(p) = pick {
        audio.stop_listening();
        st.pick(p);
    }
}

/// Keep a line on the entry of whoever says it, and as a pad if asked; one
/// nobody says is always a pad. Someone without a voice gets the one it is in.
fn keep_line(board: &mut Board, board_dir: &Path, to: Option<(&mut Entity, (&str, &Path))>, said: &Take, line: &Take, st: &VoicesState) -> Result<String, String> {
    let given = st.line.trim();
    let mut add_pad = |mut pad: Pad, name: &str| {
        if board.sections.is_empty() {
            board.sections.push(Section { name: "Voices".into(), ..Default::default() });
        }
        let si = st.section.min(board.sections.len() - 1);
        pad.track.name = name.to_string();
        board.sections[si].pads.push(pad);
        board.sections[si].name.clone()
    };
    let Some((e, (id, dir))) = to else {
        let name = if given.is_empty() { "Line" } else { given };
        let file = write_line(board_dir, name, said, line)?;
        let section = add_pad(Pad::own(&file), name);
        return Ok(format!("{name} is a pad now, in {section}"));
    };
    let name = if given.is_empty() {
        (1..).map(|n| format!("{} line {n}", e.name)).find(|n| !e.audio.iter().any(|t| t.title() == *n)).unwrap()
    } else {
        given.to_string()
    };
    let file = write_line(dir, &if given.is_empty() { name.clone() } else { format!("{} - {given}", e.name) }, said, line)?;
    e.audio.push(Track { name: name.clone(), ..Track::new(&file) });
    let mut note = format!("{name} is on {}'s entry now", e.name);
    if e.voice.is_none() {
        e.voice = Some(st.voice);
        note += ", and the voice is saved as theirs";
    }
    if st.pad {
        let section = add_pad(Pad { from: format!("setting:{id}"), ..Pad::own(&file) }, &name);
        note += &format!(", and a pad in {section}");
    }
    Ok(note)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tab itself, clicked through. No microphone, no sound.
    #[test]
    fn the_tab_keeps_a_voice_and_finds_it_again() {
        use egui::{Event, Modifiers, PointerButton, Pos2, Rect};
        let dir = std::env::temp_dir().join(format!("dnd-voices-tab-{}", std::process::id()));
        let npc = |id: &str, name: &str| Entity { id: id.into(), kind: "npc".into(), name: name.into(), ..Default::default() };
        let mut w = dnd_core::World::default();
        w.campaign.setting = "mill".into();
        w.setting = Some(Setting { entities: vec![npc("mag", "Old Mag"), npc("tam", "Tam Reed")], ..Default::default() });
        let world: dnd_server::SharedWorld = Arc::new(std::sync::RwLock::new(w));
        let (own, folder) = (dir.join("board"), dir.join("mill"));
        let ctx = egui::Context::default();
        let (mut st, mut board, mut audio) = (VoicesState::default(), Board::default(), AudioPlayer::default());
        let mut frame = |events: Vec<Event>, st: &mut VoicesState| -> Vec<(String, Pos2)> {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1200.0, 900.0))), events, ..Default::default() };
            let around = Around { board_dir: &own, setting: Some(("mill", &folder)), world: &world, microphone: "" };
            let out = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| show(ui, st, &mut board, &around, &mut audio, |_| {}));
            });
            out.shapes.iter().filter_map(|s| if let egui::Shape::Text(t) = &s.shape { Some((t.galley.text().to_string(), t.visual_bounding_rect().center())) } else { None }).collect()
        };
        let mut click = |what: &str, st: &mut VoicesState| {
            frame(vec![], st);
            let words = frame(vec![], st);
            let pos = words.iter().find(|x| x.0 == what).unwrap_or_else(|| panic!("no {what} in {words:?}")).1;
            let button = |pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
            frame(vec![Event::PointerMoved(pos)], st);
            frame(vec![button(true)], st);
            frame(vec![button(false)], st);
            // what was started in the background
            for _ in 0..400 {
                frame(vec![], st);
                if st.making.is_none() && st.redoing.is_none() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(25));
            }
        };
        let said = Some(Arc::new(crate::voice::tests::vowel(130.0, [650.0, 1300.0], 1)));
        let of = |id: &str| world.read().unwrap().setting.as_ref().unwrap().entity(id).unwrap().clone();

        click("Old Mag", &mut st);
        st.take = said.clone();
        click("Goblin", &mut st);
        click("Keep with Old Mag", &mut st);
        assert_eq!((of("mag").voice, of("mag").audio.len()), (Some(READY[2].1), 1), "{}", st.error);
        assert!(st.take.is_none());

        // a woman: measured on what was said, and kept whatever else is set
        st.take = said.clone();
        click("Female", &mut st);
        let lift = st.voice.lift;
        assert!(lift.is_some_and(|l| (6..=10).contains(&l)), "{lift:?}");
        click("Orc", &mut st);
        assert_eq!(st.voice, Voice { like: Like::Female, lift, ..READY[5].1 });
        click("As recorded", &mut st);
        assert_eq!(st.voice, READY[5].1);
        click("Throw away", &mut st);
        click("Male", &mut st);
        assert_eq!((st.voice.like, st.voice.lift), (Like::Male, None), "nothing to measure yet");

        // somebody else starts from their own voice, not hers
        click("Tam Reed", &mut st);
        assert_eq!(st.voice, Voice::default());
        click("Giant", &mut st);
        click("Save as Tam Reed's voice", &mut st);
        assert_eq!((of("tam").voice, of("mag").voice), (Some(READY[1].1), Some(READY[2].1)));

        // back to her, after the app was closed too: the same voice
        let mut st = VoicesState::default();
        click("🔊 Old Mag", &mut st);
        assert_eq!(st.voice, READY[2].1);
        click("Pixie", &mut st);
        assert_eq!(of("mag").voice, Some(READY[2].1), "trying one changes nothing");
        click("Back to their voice", &mut st);
        assert_eq!(st.voice, READY[2].1);

        // changing it takes her earlier line along
        let line = folder.join("audio/Old Mag line 1.wav");
        let was = std::fs::read(&line).unwrap();
        click("Pixie", &mut st);
        click("Save as Old Mag's voice", &mut st);
        assert_eq!(of("mag").voice, Some(READY[3].1));
        assert!(std::fs::read(&line).unwrap() != was && st.error.is_empty(), "{}", st.error);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_line_goes_to_its_npc_and_the_next_sounds_the_same() {
        let dir = std::env::temp_dir().join(format!("dnd-voices-{}", std::process::id()));
        let (own, setting) = (dir.join("board"), dir.join("setting"));
        let mut b = Board::default();
        let mut e = Entity { id: "mag".into(), kind: "NPC".into(), name: "Old Mag".into(), ..Default::default() };
        let said = crate::voice::tests::vowel(130.0, [650.0, 1300.0], 1);
        let mut st = VoicesState { voice: READY[1].1, pad: true, section: 2, ..Default::default() };
        let line = change(&said, &st.voice);

        let note = keep_line(&mut b, &own, Some((&mut e, ("mill", &setting))), &said, &line, &st).unwrap();
        assert!(note.contains("saved as theirs"), "{note}");
        assert_eq!(e.voice, Some(READY[1].1));
        assert_eq!((e.audio[0].file.as_str(), e.audio[0].title().as_str()), ("audio/Old Mag line 1.wav", "Old Mag line 1"));
        let pad = &b.sections[2].pads[0];
        assert_eq!((pad.from.as_str(), pad.track.file.as_str()), ("setting:mill", "audio/Old Mag line 1.wav"));

        // another in a passing mood leaves the voice alone
        (st.voice, st.pad, st.line) = (READY[2].1, false, "Get out!".into());
        keep_line(&mut b, &own, Some((&mut e, ("mill", &setting))), &said, &line, &st).unwrap();
        assert_eq!(e.voice, Some(READY[1].1));
        assert_eq!(e.audio[1].file, "audio/Old Mag - Get out-.wav");
        // the voice and lines outlive being saved
        let text = toml::to_string(&e).unwrap();
        assert_eq!(toml::from_str::<Entity>(&text).unwrap(), e);

        // a new voice: her lines are made again from what was said, a sound
        // of another kind is left alone
        e.audio.push(Track::new("audio/theme.ogg"));
        std::fs::write(setting.join("audio/theme.ogg"), "not hers").unwrap();
        let all = lines(&setting, &e);
        assert_eq!(all.len(), 2);
        assert_eq!(redo(&all, &READY[3].1), (2, vec![]));
        let now = Take::read(&setting.join("audio/Old Mag line 1.wav")).unwrap();
        let want = change(&Take::read(&setting.join("audio/takes/Old Mag line 1.wav")).unwrap(), &READY[3].1);
        assert!(now.samples.len() == want.samples.len() && now.samples.iter().zip(&want.samples).all(|(a, b)| (a - b).abs() < 1e-3));
        assert_eq!(std::fs::read_to_string(setting.join("audio/theme.ogg")).unwrap(), "not hers");

        // nobody's line is a pad of the board's own, never over another
        st.line = "Boo".into();
        keep_line(&mut b, &own, None, &said, &line, &st).unwrap();
        keep_line(&mut b, &own, None, &said, &line, &st).unwrap();
        assert_eq!(b.sections[2].pads[2].track.file, "audio/Boo 2.wav");
        assert!(own.join("audio/Boo.wav").is_file());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
