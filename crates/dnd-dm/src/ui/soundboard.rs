//! The Soundboard: the DM's own pads, one board for every campaign, sorted
//! into sections. Beside it, every sound the app knows, to add as pads. With
//! a setting open, its sounds come up on the board too, as they are kept in
//! the setting. Dropped sound files are copied into the board's folder.

use crate::app::DmApp;
use crate::ui::theme;
use dnd_core::audio::{track_path, Track};
use dnd_core::soundboard::{Board, Pad, Places, BOARD_FOLDER, PAD_COLOURS};
use eframe::egui;
use std::path::PathBuf;

const PAD_SIZE: egui::Vec2 = egui::vec2(150.0, 66.0);

#[derive(Default, Clone, Copy, PartialEq)]
enum Tab {
    #[default]
    Pads,
    Instruments,
    Voices,
}

impl BoardState {
    /// Have the Voices tab open on an entry of the setting.
    pub fn speak_as(&mut self, id: &str) {
        self.tab = Tab::Voices;
        self.voices.speak_as(id);
    }
}

#[derive(Default)]
pub struct BoardState {
    board: Option<Board>,
    /// Why the board file couldn't be read, or a file couldn't be copied.
    pub error: String,
    /// What the last drop or add did.
    note: String,
    search: String,
    new_section: String,
    /// The section whose name is being changed.
    renaming: Option<usize>,
    tab: Tab,
    pub voices: crate::ui::voices::VoicesState,
    playing: crate::ui::instruments::PlayState,
}

/// A sound to put on the board, from the list beside it.
#[derive(Clone)]
struct Sound {
    /// As a pad keeps it: `""`, `"setting:<id>"`, `"campaign"` or `"path"`.
    from: String,
    file: String,
    name: String,
    /// Where it was found ("The Mill", "Goblin").
    of: String,
}

/// A pad being dragged to another section.
struct PadMove(usize, usize);

/// The board's folder, in the home folder.
pub fn board_dir(app: &DmApp) -> PathBuf {
    app.paths.root.join(BOARD_FOLDER)
}

/// The board, read from its file the first time.
fn ensure(app: &mut DmApp) {
    if app.board.board.is_none() {
        let (b, err) = Board::load(&board_dir(app));
        app.board.board = Some(b);
        if let Some(e) = err {
            app.board.error = format!("Couldn't read the board, so a new one is shown (it won't be saved over the file until you change something): {e}");
        }
    }
}

/// Write a tune into the board's folder, and a pad for it. Says in which
/// section.
fn keep_tune(board: &mut Board, dir: &std::path::Path, k: &crate::ui::instruments::NewPad) -> Result<String, String> {
    let file = k.tune.save(&dir.join(dnd_core::audio::AUDIO_FOLDER), &k.name)?;
    if board.sections.is_empty() {
        board.sections.push(dnd_core::soundboard::Section { name: "Tunes".into(), ..Default::default() });
    }
    let si = k.section.min(board.sections.len() - 1);
    let mut pad = Pad::own(&format!("{}/{file}", dnd_core::audio::AUDIO_FOLDER));
    pad.track.name = k.name.clone();
    pad.track.looped = k.looped;
    board.sections[si].pads.push(pad);
    Ok(board.sections[si].name.clone())
}

/// The DM's board's pads, with where their files are (for `[[audio:Name]]`).
pub fn pad_paths(app: &mut DmApp) -> Vec<(PathBuf, Track)> {
    ensure(app);
    let dir = board_dir(app);
    let campaign = app.world.read().unwrap().save_dir.clone();
    let at = Places { board_dir: &dir, settings_dir: &app.paths.settings_dir, campaign_dir: campaign.as_deref() };
    app.board.board.as_ref().map(|b| b.pads().filter_map(|(_, _, p)| p.path(&at).map(|path| (path, p.track.clone()))).collect()).unwrap_or_default()
}

fn colour(name: &str) -> egui::Color32 {
    match name {
        "red" => egui::Color32::from_rgb(150, 40, 36),
        "orange" => egui::Color32::from_rgb(160, 84, 10),
        "yellow" => egui::Color32::from_rgb(140, 118, 20),
        "green" => egui::Color32::from_rgb(40, 116, 52),
        "teal" => egui::Color32::from_rgb(20, 110, 110),
        "blue" => egui::Color32::from_rgb(40, 80, 150),
        "purple" => egui::Color32::from_rgb(100, 56, 150),
        _ => theme::CARD_HI,
    }
}

/// Every sound the app knows, in groups: the open setting's, the
/// campaign's, then content's.
fn sounds(app: &DmApp) -> Vec<(String, Vec<Sound>)> {
    let w = app.world.read().unwrap();
    let mut out = Vec::new();
    let sound = |from: String, t: &Track, of: &str| Sound { from, file: t.file.clone(), name: t.title(), of: of.to_string() };
    if let Some(s) = &w.setting {
        let from = format!("setting:{}", w.campaign.setting);
        let mut v: Vec<Sound> = s.entities.iter().flat_map(|e| e.audio.iter().map(|t| sound(from.clone(), t, &e.name))).collect();
        v.extend(s.timeline.iter().flat_map(|ev| ev.audio.iter().map(|t| sound(from.clone(), t, &format!("📅 {}", ev.title)))));
        out.push((format!("🌍 {}", s.name), v));
    }
    if w.save_dir.is_some() {
        let mut v: Vec<Sound> = w.campaign.audio.iter().map(|t| sound("campaign".into(), t, "Campaign notes")).collect();
        v.extend(w.campaign.map.audio.iter().map(|t| sound("campaign".into(), t, &format!("🗺 {}", w.campaign.map.name))));
        v.extend(w.campaign.maps.iter().flat_map(|m| m.audio.iter().map(|t| sound("campaign".into(), t, &format!("🗺 {}", m.name)))));
        out.push(("💾 This campaign".into(), v));
    }
    let mut content = Vec::new();
    for kind in dnd_core::Kind::ALL {
        for (id, name) in w.library.list(kind) {
            if let (Some(e), Some(dir)) = (w.library.get(kind, &id), w.library.source_of(kind, &id).and_then(|p| p.parent())) {
                for t in e.audio() {
                    if let Some(p) = track_path(dir, t) {
                        content.push(Sound { from: "path".into(), file: p.to_string_lossy().into_owned(), name: t.title(), of: name.clone() });
                    }
                }
            }
        }
    }
    out.push(("📚 Content".into(), content));
    out
}

pub fn show(app: &mut DmApp, ui: &mut egui::Ui) {
    ensure(app);
    let dir = board_dir(app);
    let campaign_dir = app.world.read().unwrap().save_dir.clone();
    let settings_dir = app.paths.settings_dir.clone();
    let all = sounds(app);
    let setting_sounds: Option<(String, Vec<Sound>)> = app.world.read().unwrap().setting.as_ref().and(all.first().cloned());
    let st = &mut app.board;
    let audio = &mut app.audio;
    let Some(board) = st.board.as_mut() else { return };
    let before = board.clone();
    let at = Places { board_dir: &dir, settings_dir: &settings_dir, campaign_dir: campaign_dir.as_deref() };

    // the header: how loud, and stopping everything
    ui.horizontal(|ui| {
        crate::ui::heading(ui, "Soundboard");
        ui.add_space(8.0);
        theme::choice(ui, &mut st.tab, Tab::Pads, "Pads");
        theme::choice(ui, &mut st.tab, Tab::Instruments, "Instruments");
        theme::choice(ui, &mut st.tab, Tab::Voices, "Voices");
        ui.add_space(16.0);
        ui.label("Volume");
        let mut m = board.master as u32;
        if ui.add(egui::Slider::new(&mut m, 0..=200).suffix("%")).on_hover_text("Over everything the board plays").changed() {
            board.master = m as u8;
        }
        if ui.button("Fade all").clicked() {
            audio.fade_all();
        }
        if ui.button("⏹ Stop all").clicked() {
            audio.stop_all();
        }
    });
    audio.set_master(board.master);
    if std::env::var("DND_DM_INSTRUMENT").is_ok() && std::env::var("DND_DM_SHOT").is_ok() {
        st.tab = Tab::Instruments;
    }
    if std::env::var("DND_DM_VOICE").is_ok() && std::env::var("DND_DM_SHOT").is_ok() {
        st.tab = Tab::Voices;
    }
    if st.tab == Tab::Voices {
        ui.add_space(8.0);
        let id = app.world.read().unwrap().campaign.setting.clone();
        let folder = settings_dir.join(&id);
        let microphone = app.prefs.microphone.clone();
        let around = crate::ui::voices::Around { board_dir: &dir, setting: (!id.is_empty()).then_some((id.as_str(), folder.as_path())), world: &app.world, microphone: &microphone };
        let (transcripts, prefs, root) = (&mut app.transcript, &mut app.prefs, &app.paths.root);
        crate::ui::voices::show(ui, &mut st.voices, board, &around, audio, |ui| crate::ui::transcript::microphone_box(ui, transcripts, prefs, root));
        if *board != before && !app.no_save {
            if let Err(e) = board.save(&dir) {
                app.board.error = format!("Couldn't save the board: {e}");
            }
        }
        return;
    }
    if st.tab == Tab::Instruments {
        ui.add_space(8.0);
        let master = board.master;
        let names: Vec<String> = board.sections.iter().map(|s| s.name.clone()).collect();
        let mut kept = None;
        crate::ui::theme::edge_scroll(ui, egui::ScrollArea::vertical().id_salt("instruments"), |ui| {
            kept = crate::ui::instruments::show(ui, &mut st.playing, &mut board.instruments, master, &names, audio);
        });
        if let Some(k) = kept {
            st.error.clear();
            match keep_tune(board, &dir, &k) {
                Ok(at) => st.note = format!("{} is a pad now, in {at}", k.name),
                Err(e) => {
                    st.error = e;
                    st.playing.give_back(k);
                }
            }
        }
        if *board != before && !app.no_save {
            if let Err(e) = board.save(&dir) {
                app.board.error = format!("Couldn't save the board: {e}");
            }
        }
        return;
    }
    ui.label(theme::muted("Click a pad to play it, again to stop. Right-click it to change it. Keys 1–9 play the first nine pads. Drop MP3, OGG, WAV or FLAC files on a section to add them.").small());
    if !st.error.is_empty() {
        ui.horizontal(|ui| {
            ui.colored_label(theme::BAD, &st.error);
            if ui.small_button("✖").clicked() {
                st.error.clear();
            }
        });
    } else if !st.note.is_empty() {
        ui.label(theme::accent(&st.note).small());
    }
    ui.add_space(4.0);

    // keys 1-9: the first nine pads
    let mut play: Option<(PathBuf, Track, Option<String>)> = None;
    if !ui.ctx().wants_keyboard_input() {
        const KEYS: [egui::Key; 9] = [egui::Key::Num1, egui::Key::Num2, egui::Key::Num3, egui::Key::Num4, egui::Key::Num5, egui::Key::Num6, egui::Key::Num7, egui::Key::Num8, egui::Key::Num9];
        for (n, key) in KEYS.iter().enumerate() {
            if ui.input(|i| i.key_pressed(*key)) {
                if let Some((s, _, p)) = board.pads().nth(n) {
                    if let Some(path) = p.path(&at) {
                        play = Some((path, p.track.clone(), board.sections[s].one_at_a_time.then(|| board.sections[s].name.clone())));
                    }
                }
            }
        }
    }

    let files_over = ui.ctx().input(|i| !i.raw.hovered_files.is_empty());
    let dropped = crate::ui::sounds::dropped(ui.ctx());
    let pointer = ui.ctx().input(|i| i.pointer.latest_pos());
    let mut section_rects: Vec<egui::Rect> = Vec::new();
    let mut add_to: Option<(usize, Sound)> = None;
    let mut move_pad: Option<(usize, usize, usize)> = None;
    let mut remove_pad: Option<(usize, usize)> = None;
    let mut swap: Option<(usize, usize, usize)> = None;
    let mut section_move: Option<(usize, usize)> = None;
    let mut delete_section: Option<usize> = None;
    let section_names: Vec<String> = board.sections.iter().map(|s| s.name.clone()).collect();

    // ---------------- every sound, to add
    egui::SidePanel::right("board_sounds").resizable(false).exact_width(290.0).frame(egui::Frame::new().inner_margin(egui::Margin { left: 10, ..Default::default() })).show_inside(ui, |ui| {
        theme::section(ui, "All sounds");
        ui.add(theme::line_edit(&mut st.search).hint_text("🔍 search").desired_width(f32::INFINITY));
        ui.label(theme::muted("Drag one onto a section, or + to add it. ▶ to listen first.").small());
        let q = st.search.to_lowercase();
        crate::ui::theme::edge_scroll(ui, egui::ScrollArea::vertical().id_salt("board_sounds_list"), |ui| {
            for (group, list) in &all {
                let shown: Vec<&Sound> = list.iter().filter(|s| q.is_empty() || s.name.to_lowercase().contains(&q) || s.of.to_lowercase().contains(&q)).collect();
                ui.label(egui::RichText::new(format!("{group} ({})", shown.len())).strong());
                if shown.is_empty() {
                    ui.label(theme::muted(if list.is_empty() { "No sound here yet." } else { "Nothing matches." }).small());
                }
                for (n, s) in shown.into_iter().enumerate() {
                    ui.push_id((group, n), |ui| {
                        ui.horizontal(|ui| {
                            let pad = Pad { track: Track::new(&s.file), from: s.from.clone(), colour: String::new() };
                            if let Some(path) = pad.path(&at) {
                                let on = audio.is_playing(&path);
                                if ui.small_button(if on { "⏹" } else { "▶" }).clicked() {
                                    play = Some((path, Track { name: s.name.clone(), ..pad.track.clone() }, None));
                                }
                            }
                            ui.menu_button("+", |ui| {
                                for (i, name) in section_names.iter().enumerate() {
                                    if ui.button(name).clicked() {
                                        add_to = Some((i, s.clone()));
                                        ui.close_menu();
                                    }
                                }
                            })
                            .response
                            .on_hover_text("Add it to a section");
                            let r = ui.add(egui::Label::new(format!("{}  ", s.name)).sense(egui::Sense::drag())).on_hover_cursor(egui::CursorIcon::Grab);
                            r.dnd_set_drag_payload(s.clone());
                            ui.label(theme::muted(&s.of).small());
                        });
                    });
                }
                ui.add_space(6.0);
            }
        });
    });

    // ---------------- the board
    crate::ui::theme::edge_scroll(ui, egui::ScrollArea::vertical().id_salt("board_pads"), |ui| {
        let mut key = 0usize;
        let count = board.sections.len();
        for (si, sec) in board.sections.iter_mut().enumerate() {
            let hot = files_over || egui::DragAndDrop::has_any_payload(ui.ctx());
            let frame = if hot { theme::card_hi().stroke(egui::Stroke::new(1.5_f32, theme::ORANGE_DIM)) } else { theme::card() };
            let r = frame.show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    if st.renaming == Some(si) {
                        let r = ui.add(theme::line_edit(&mut sec.name).desired_width(200.0));
                        if r.lost_focus() || ui.button("✔").clicked() {
                            st.renaming = None;
                        }
                    } else {
                        ui.label(egui::RichText::new(&sec.name).strong().size(16.0).color(theme::ORANGE));
                        if ui.small_button("✏").on_hover_text("Rename").clicked() {
                            st.renaming = Some(si);
                        }
                    }
                    ui.checkbox(&mut sec.one_at_a_time, "One at a time").on_hover_text("Starting a pad here fades out the one already playing here (for music)");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if sec.pads.is_empty() {
                            if ui.small_button("🗑").on_hover_text("Remove this section").clicked() {
                                delete_section = Some(si);
                            }
                        } else {
                            ui.add_enabled(false, egui::Button::new("🗑").small()).on_disabled_hover_text("Move or remove its pads first");
                        }
                        if si + 1 < count && ui.small_button("⬇").on_hover_text("Move down").clicked() {
                            section_move = Some((si, si + 1));
                        }
                        if si > 0 && ui.small_button("⬆").on_hover_text("Move up").clicked() {
                            section_move = Some((si, si - 1));
                        }
                    });
                });
                ui.horizontal_wrapped(|ui| {
                    let n_pads = sec.pads.len();
                    for (pi, pad) in sec.pads.iter_mut().enumerate() {
                        key += 1;
                        let path = pad.path(&at);
                        let playing = path.as_ref().and_then(|p| audio.find(p));
                        let (rect, resp) = ui.allocate_exact_size(PAD_SIZE, egui::Sense::click_and_drag());
                        let fill = colour(&pad.colour);
                        let painter = ui.painter_at(rect);
                        painter.rect_filled(rect, 8.0, if resp.hovered() { fill.gamma_multiply(1.25) } else { fill });
                        if playing.is_some() {
                            painter.rect_stroke(rect.shrink(1.0), 8.0, egui::Stroke::new(2.5_f32, theme::ORANGE), egui::StrokeKind::Inside);
                        }
                        let text_col = if path.is_some() { theme::TEXT } else { theme::BAD };
                        let galley = ui.painter().layout(pad.track.title(), egui::FontId::proportional(14.0), text_col, rect.width() - 16.0);
                        painter.galley(rect.left_top() + egui::vec2(8.0, 7.0), galley, text_col);
                        let mut foot = String::new();
                        if key <= 9 {
                            foot.push_str(&format!("{key}  "));
                        }
                        if pad.track.looped {
                            foot.push_str("🔁 ");
                        }
                        if path.is_none() {
                            foot.push_str("missing");
                        } else if playing.is_some_and(|p| p.paused()) {
                            foot.push_str("paused");
                        }
                        painter.text(rect.left_bottom() + egui::vec2(8.0, -7.0), egui::Align2::LEFT_BOTTOM, foot, egui::FontId::proportional(11.0), theme::MUTED);
                        if let Some(p) = playing.and_then(|p| p.progress()) {
                            let bar = egui::Rect::from_min_size(rect.left_bottom() + egui::vec2(6.0, -4.0), egui::vec2((rect.width() - 12.0) * p, 2.5));
                            painter.rect_filled(bar, 1.0, theme::ORANGE);
                        }
                        let hover = match &path {
                            Some(_) => format!("{}\n{}", pad.track.file, if playing.is_some() { "Click to stop" } else { "Click to play" }),
                            None => pad.missing(&at),
                        };
                        let resp = resp.on_hover_text(hover);
                        resp.dnd_set_drag_payload(PadMove(si, pi));
                        if resp.clicked() {
                            if let Some(path) = path.clone() {
                                play = Some((path, pad.track.clone(), sec.one_at_a_time.then(|| sec.name.clone())));
                            }
                        }
                        resp.context_menu(|ui| {
                            let hint = Track { name: String::new(), ..pad.track.clone() }.title();
                            ui.add(theme::line_edit(&mut pad.track.name).hint_text(hint).desired_width(180.0));
                            ui.horizontal(|ui| {
                                for c in PAD_COLOURS {
                                    let (r, resp) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::click());
                                    ui.painter().rect_filled(r, 4.0, colour(c));
                                    if (pad.colour == c) || (pad.colour.is_empty() && c == "grey") {
                                        ui.painter().rect_stroke(r, 4.0, egui::Stroke::new(2.0_f32, theme::TEXT), egui::StrokeKind::Inside);
                                    }
                                    if resp.on_hover_text(c).clicked() {
                                        pad.colour = if c == "grey" { String::new() } else { c.to_string() };
                                    }
                                }
                            });
                            ui.checkbox(&mut pad.track.looped, "🔁 Loop");
                            let mut v = pad.track.volume as u32;
                            if ui.add(egui::Slider::new(&mut v, 0..=200).suffix("%").text("volume")).changed() {
                                pad.track.volume = v as u8;
                            }
                            ui.separator();
                            ui.horizontal(|ui| {
                                if pi > 0 && ui.button("◀ Earlier").clicked() {
                                    swap = Some((si, pi, pi - 1));
                                }
                                if pi + 1 < n_pads && ui.button("Later ▶").clicked() {
                                    swap = Some((si, pi, pi + 1));
                                }
                            });
                            ui.menu_button("Move to", |ui| {
                                for (to, name) in section_names.iter().enumerate() {
                                    if to != si && ui.button(name).clicked() {
                                        move_pad = Some((si, pi, to));
                                        ui.close_menu();
                                    }
                                }
                            });
                            if ui.button("🗑 Remove from the board").on_hover_text("The file stays").clicked() {
                                remove_pad = Some((si, pi));
                                ui.close_menu();
                            }
                        });
                    }
                    if sec.pads.is_empty() {
                        ui.label(theme::muted("Drop sound files here, or drag one from All sounds."));
                    }
                });
            });
            let resp = r.response;
            section_rects.push(resp.rect);
            if let Some(s) = resp.dnd_release_payload::<Sound>() {
                add_to = Some((si, (*s).clone()));
            }
            if let Some(m) = resp.dnd_release_payload::<PadMove>() {
                if m.0 != si {
                    move_pad = Some((m.0, m.1, si));
                }
            }
            ui.add_space(6.0);
        }
        ui.horizontal(|ui| {
            ui.add(theme::line_edit(&mut st.new_section).hint_text("new section's name").desired_width(200.0));
            if ui.add_enabled(!st.new_section.trim().is_empty(), egui::Button::new("+ Section")).clicked() {
                board.sections.push(dnd_core::soundboard::Section { name: std::mem::take(&mut st.new_section).trim().to_string(), ..Default::default() });
            }
        });

        // the open setting's sounds, as the setting keeps them
        if let Some((title, list)) = &setting_sounds {
            ui.add_space(10.0);
            theme::card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(title).strong().size(16.0).color(theme::PC_BLUE));
                    ui.label(theme::muted("from the open setting: add sound to its entries and events on the Setting screen. 📌 puts one on your board."));
                });
                if list.is_empty() {
                    ui.label(theme::muted("None of its entries has sound yet."));
                }
                ui.horizontal_wrapped(|ui| {
                    for (n, s) in list.iter().enumerate() {
                        let pad = Pad { track: Track { name: s.name.clone(), ..Track::new(&s.file) }, from: s.from.clone(), colour: String::new() };
                        let path = pad.path(&at);
                        let on = path.as_ref().is_some_and(|p| audio.is_playing(p));
                        ui.push_id(("setting_pad", n), |ui| {
                            let (rect, resp) = ui.allocate_exact_size(PAD_SIZE, egui::Sense::click());
                            let painter = ui.painter_at(rect);
                            painter.rect_filled(rect, 8.0, if resp.hovered() { theme::FILL_HOVER } else { theme::CARD_HI });
                            painter.rect_stroke(rect.shrink(1.0), 8.0, egui::Stroke::new(if on { 2.5_f32 } else { 1.0 }, if on { theme::ORANGE } else { theme::PC_BLUE }), egui::StrokeKind::Inside);
                            let galley = ui.painter().layout(s.name.clone(), egui::FontId::proportional(14.0), theme::TEXT, rect.width() - 30.0);
                            painter.galley(rect.left_top() + egui::vec2(8.0, 7.0), galley, theme::TEXT);
                            painter.text(rect.left_bottom() + egui::vec2(8.0, -7.0), egui::Align2::LEFT_BOTTOM, &s.of, egui::FontId::proportional(11.0), theme::MUTED);
                            if resp.on_hover_text(if on { "Click to stop" } else { "Click to play" }).clicked() {
                                if let Some(p) = path.clone() {
                                    play = Some((p, pad.track.clone(), None));
                                }
                            }
                            let pin = egui::Rect::from_min_size(rect.right_top() + egui::vec2(-26.0, 4.0), egui::vec2(22.0, 22.0));
                            ui.put(pin, egui::Button::new("📌").small().frame(false)).on_hover_text("Put it on your board (in the first section)").clicked().then(|| add_to = Some((0, s.clone())));
                        });
                    }
                });
            });
        }
    });

    // sound files dropped on the window: onto the section under the pointer
    if !dropped.is_empty() {
        let si = pointer.and_then(|p| section_rects.iter().position(|r| r.contains(p))).unwrap_or(0);
        if board.sections.is_empty() {
            board.sections.push(dnd_core::soundboard::Section { name: "Sounds".into(), ..Default::default() });
        }
        let audio_dir = dir.join(dnd_core::audio::AUDIO_FOLDER);
        let mut added = 0;
        st.error.clear();
        for f in &dropped {
            match dnd_core::audio::add_audio(f, &audio_dir) {
                Ok(name) => {
                    board.sections[si].pads.push(Pad::own(&format!("{}/{name}", dnd_core::audio::AUDIO_FOLDER)));
                    added += 1;
                }
                Err(e) => st.error = e,
            }
        }
        st.note = format!("{added} sound{} added to {}", if added == 1 { "" } else { "s" }, board.sections[si].name);
    }
    if let Some((si, s)) = add_to {
        if let Some(sec) = board.sections.get_mut(si) {
            let name = if s.name == Track::new(&s.file).title() { String::new() } else { s.name.clone() };
            sec.pads.push(Pad { track: Track { name, ..Track::new(&s.file) }, from: s.from, colour: String::new() });
            st.note = format!("{} added to {}", s.name, sec.name);
        }
    }
    if let Some((from, i, to)) = move_pad {
        if from < board.sections.len() && to < board.sections.len() && i < board.sections[from].pads.len() {
            let p = board.sections[from].pads.remove(i);
            board.sections[to].pads.push(p);
        }
    }
    if let Some((s, a, b)) = swap {
        board.sections[s].pads.swap(a, b);
    }
    if let Some((s, i)) = remove_pad {
        board.sections[s].pads.remove(i);
    }
    if let Some((a, b)) = section_move {
        board.sections.swap(a, b);
    }
    if let Some(s) = delete_section {
        board.sections.remove(s);
    }
    if let Some((path, track, group)) = play {
        audio.toggle_in(&path, &Track { volume: track.volume, ..track.clone() }, group.as_deref());
    }
    if *board != before && !app.no_save {
        if let Err(e) = board.save(&dir) {
            app.board.error = format!("Couldn't save the board: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tunes::{Played, Tune};

    #[test]
    fn a_recorded_tune_becomes_a_pad_that_plays() {
        let dir = std::env::temp_dir().join(format!("dnd-keep-tune-{}", std::process::id()));
        let tune = Tune { instrument: "lyre".into(), notes: vec![Played { at: 0.0, held: 0.4, note: "C4".into() }] };
        let k = crate::ui::instruments::NewPad { tune, name: "Moth's Song".into(), section: 1, looped: true };
        let mut b = Board::default();
        assert_eq!(keep_tune(&mut b, &dir, &k).unwrap(), "Ambience");
        let pad = &b.sections[1].pads[0];
        assert_eq!((pad.track.title().as_str(), pad.track.looped), ("Moth's Song", true));
        let at = Places { board_dir: &dir, settings_dir: &dir, campaign_dir: None };
        let (mut sound, length) = crate::decode::open(&pad.path(&at).unwrap(), false).unwrap();
        assert!(length.is_some_and(|l| l.as_secs_f32() > 1.0));
        assert!(sound.by_ref().take(9600).any(|s| s.abs() > 0.01));

        b.sections.clear();
        assert_eq!(keep_tune(&mut b, &dir, &k).unwrap(), "Tunes");
        assert_eq!(b.sections[0].pads[0].track.file, "audio/Moth's Song 2.tune");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
