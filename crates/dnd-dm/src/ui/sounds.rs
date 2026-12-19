//! Sound tracks kept with something (a content entry, a setting entry, a
//! timeline event, the campaign, a map): the list to play and change them,
//! and files dropped on the window to add them. Removing a track only takes
//! it off the list; its file stays.

use crate::audio::AudioPlayer;
use crate::ui::theme;
use dnd_core::audio::{is_audio, track_path, Track};
use eframe::egui;
use std::path::{Path, PathBuf};

/// The sound files dropped on the window this frame.
pub fn dropped(ctx: &egui::Context) -> Vec<PathBuf> {
    ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).filter(|p| is_audio(p)).collect())
}

/// Copy dropped sound files into `dir/sub` and add a track for each to
/// `tracks`, its file written as `sub/<name>` ("" for beside). Returns what
/// went wrong, if anything.
pub fn add_dropped(files: &[PathBuf], dir: &Path, sub: &str, tracks: &mut Vec<Track>) -> Result<(), String> {
    let mut errors = Vec::new();
    let to = if sub.is_empty() { dir.to_path_buf() } else { dir.join(sub) };
    for f in files {
        match dnd_core::audio::add_audio(f, &to) {
            Ok(name) => tracks.push(Track::new(&if sub.is_empty() { name } else { format!("{sub}/{name}") })),
            Err(e) => errors.push(e),
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("; "))
    }
}

/// Every track the DM app knows, with the folder its file is in: the map in
/// play, the campaign's shelf of maps, the campaign, the setting's entries
/// and events, then content.
pub fn all_tracks(app: &crate::app::DmApp) -> Vec<(PathBuf, Track)> {
    let w = app.world.read().unwrap();
    let mut out = Vec::new();
    if let Some(dir) = &w.save_dir {
        for t in w.campaign.map.audio.iter().chain(w.campaign.maps.iter().flat_map(|m| m.audio.iter())).chain(w.campaign.audio.iter()) {
            out.push((dir.clone(), t.clone()));
        }
    }
    if let Some(s) = &w.setting {
        let dir = app.paths.settings_dir.join(&w.campaign.setting);
        for t in s.entities.iter().flat_map(|e| e.audio.iter()).chain(s.timeline.iter().flat_map(|ev| ev.audio.iter())) {
            out.push((dir.clone(), t.clone()));
        }
    }
    for kind in dnd_core::Kind::ALL {
        for (id, _) in w.library.list(kind) {
            if let (Some(e), Some(dir)) = (w.library.get(kind, &id), w.library.source_of(kind, &id).and_then(|p| p.parent())) {
                for t in e.audio() {
                    out.push((dir.to_path_buf(), t.clone()));
                }
            }
        }
    }
    out
}

/// Play (or stop) the track named `name`, as an `[[audio:Name]]` link
/// gives it: by its name, else its file's.
pub fn play_named(app: &mut crate::app::DmApp, name: &str) {
    // the soundboard's pads first: their files are already where they play
    let name_is = |t: &Track| t.title().eq_ignore_ascii_case(name.trim()) || Path::new(&t.file).file_stem().is_some_and(|s| s.to_string_lossy().eq_ignore_ascii_case(name.trim()));
    if let Some((path, t)) = crate::ui::soundboard::pad_paths(app).into_iter().find(|(_, t)| name_is(t)) {
        app.audio.toggle(&path, &t);
        return;
    }
    let found = all_tracks(app).into_iter().find(|(_, t)| t.title().eq_ignore_ascii_case(name.trim()) || Path::new(&t.file).file_stem().is_some_and(|s| s.to_string_lossy().eq_ignore_ascii_case(name.trim())));
    match found.and_then(|(dir, t)| track_path(&dir, &t).map(|p| (p, t))) {
        Some((path, t)) => app.audio.toggle(&path, &t),
        None => app.audio.error = format!("No sound named \"{}\": add it to the campaign's sound on Campaign notes", name.trim()),
    }
}

/// The tracks, each with play or stop, its name, loop, volume and remove;
/// then how to add more. `dir` is where their files are (None: nowhere yet).
/// True when a track was changed.
pub fn track_list(ui: &mut egui::Ui, salt: &str, tracks: &mut Vec<Track>, dir: Option<&Path>, audio: &mut AudioPlayer, add_hint: &str) -> bool {
    let mut changed = false;
    let mut remove = None;
    for (i, t) in tracks.iter_mut().enumerate() {
        ui.push_id((salt, i), |ui| {
            // in a narrow place (the Map screen's side panel) loop, volume and
            // remove go on a line of their own
            let narrow = ui.available_width() < 330.0;
            // (whether it changed, whether to remove it)
            let rest = |ui: &mut egui::Ui, t: &mut Track| -> (bool, bool) {
                let mut changed = false;
                changed |= ui.toggle_value(&mut t.looped, "🔁").on_hover_text("Loop: start again when it ends (music, ambience)").changed();
                let mut v = t.volume as u32;
                if ui.add(egui::DragValue::new(&mut v).range(0..=200).suffix("%")).on_hover_text("How loud (drag)").changed() {
                    t.volume = v as u8;
                    changed = true;
                }
                let gone = ui.small_button("🗑").on_hover_text("Take it off the list (the file stays)").clicked();
                (changed, gone)
            };
            let mut apply = |(c, gone): (bool, bool)| {
                changed |= c;
                if gone {
                    remove = Some(i);
                }
            };
            ui.horizontal(|ui| {
                let path = dir.and_then(|d| track_path(d, t));
                match &path {
                    Some(p) => {
                        let on = audio.is_playing(p);
                        if ui.add(egui::Button::new(if on { "⏹" } else { "▶" }).min_size(egui::vec2(26.0, 22.0))).on_hover_text(if on { "Stop" } else { "Play" }).clicked() {
                            audio.toggle(p, t);
                        }
                    }
                    None => {
                        ui.colored_label(theme::BAD, "missing").on_hover_text(format!("No file {} here", t.file));
                    }
                }
                let hint = t.title();
                let width = if narrow { (ui.available_width() - 8.0).max(60.0) } else { 220.0 };
                apply((ui.add(theme::line_edit(&mut t.name).hint_text(hint).desired_width(width)).on_hover_text(&t.file).changed(), false));
                if !narrow {
                    apply(rest(ui, t));
                }
            });
            if narrow {
                apply(ui.horizontal(|ui| rest(ui, t)).inner);
            }
        });
    }
    if let Some(i) = remove {
        tracks.remove(i);
        changed = true;
    }
    ui.add(egui::Label::new(theme::muted(format!("Drop an MP3, OGG, WAV or FLAC file on this window to add sound{add_hint}.")).small()).wrap());
    changed
}
