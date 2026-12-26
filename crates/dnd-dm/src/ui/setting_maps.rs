//! The Settings screen's Maps tab: the world's maps (`maps/` in the setting's
//! folder), with pins that open their entry, to pan, zoom and show the players.

use crate::app::DmApp;
use crate::ui::theme;
use dnd_core::setting::{MapPin, SettingMap, Visibility};
use std::path::PathBuf;

/// What the Maps tab remembers between frames.
#[derive(Default)]
pub struct MapsTab {
    /// The map open, by id.
    pub selected: Option<String>,
    /// Where the view is: the map it was fitted for, the picture pixel at the
    /// middle, screen pixels per picture pixel.
    view: Option<(String, egui::Vec2, f32)>,
    /// The entry the next click pins, and the search for it.
    placing: Option<String>,
    search: String,
    /// The pin being dragged (its index).
    dragging: Option<usize>,
    pictures: crate::ui::tarot::Textures,
    /// Why the last dropped file couldn't be added.
    note: String,
}

/// Picture files in the setting's maps folder that no map uses yet.
fn loose_pictures(dir: &std::path::Path, maps: &[SettingMap]) -> Vec<String> {
    let Ok(rd) = std::fs::read_dir(dir.join("maps")) else { return Vec::new() };
    let mut out: Vec<String> = rd
        .flatten()
        .map(|e| e.file_name().to_string_lossy().to_string())
        .filter(|n| {
            let l = n.to_lowercase();
            (l.ends_with(".jpg") || l.ends_with(".jpeg") || l.ends_with(".png") || l.ends_with(".webp")) && !maps.iter().any(|m| m.image.trim_start_matches("maps/") == n.as_str())
        })
        .collect();
    out.sort();
    out
}

/// Make the picture `file` (in the setting's maps folder) a map of the
/// setting, named after the file.
pub fn add_map(s: &mut dnd_core::setting::Setting, file: &str) {
    let stem = std::path::Path::new(file).file_stem().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
    let mut id = dnd_core::Character::slug(&stem);
    if id.is_empty() {
        id = "map".into();
    }
    while s.maps.iter().any(|m| m.id == id) {
        id.push('_');
    }
    let name = stem.replace(['_', '-'], " ");
    s.maps.push(SettingMap { id, name, image: format!("maps/{file}"), ..Default::default() });
}

pub fn maps_tab(app: &mut DmApp, ui: &mut egui::Ui) {
    let (setting_dir, showing) = {
        let w = app.world.read().unwrap();
        (app.paths.settings_dir.join(&w.campaign.setting), w.shown.as_ref().map(|s| s.title.clone()))
    };
    let mut show_req: Option<Option<(String, PathBuf)>> = None;
    let mut open_entry: Option<String> = None;
    let mut w = app.world.write().unwrap();
    let Some(s) = w.setting.as_mut() else { return };
    let st = &mut app.campaign.setting.maps;
    if st.selected.as_ref().map(|id| !s.maps.iter().any(|m| &m.id == id)).unwrap_or(true) {
        st.selected = s.maps.first().map(|m| m.id.clone());
    }
    let loose = loose_pictures(&setting_dir, &s.maps);

    ui.horizontal_wrapped(|ui| {
        for m in &s.maps {
            let on = st.selected.as_deref() == Some(m.id.as_str());
            if theme::chip(ui, on, &m.name).clicked() && !on {
                st.selected = Some(m.id.clone());
                st.placing = None;
            }
        }
        if ui.small_button("Folder").on_hover_text("Open the setting's maps folder. Or drop a map's picture on this window to add it").clicked() {
            let d = setting_dir.join("maps");
            let _ = std::fs::create_dir_all(&d);
            let _ = open::that(&d);
        }
    });
    let mut added: Option<String> = None;
    // pictures dropped on the window are copied into the maps folder and become maps
    let dropped: Vec<PathBuf> = ui.ctx().input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
    for f in &dropped {
        match crate::ui::pictures::import_map(f, &setting_dir.join("maps")) {
            Ok((name, _, _)) => {
                add_map(s, &name);
                st.selected = s.maps.last().map(|m| m.id.clone());
                st.placing = None;
                st.note.clear();
            }
            Err(e) => st.note = e,
        }
    }
    if !st.note.is_empty() {
        ui.colored_label(theme::BAD, &st.note);
    }
    if !loose.is_empty() {
        ui.horizontal_wrapped(|ui| {
            ui.label(theme::muted("New pictures in the maps folder:"));
            for f in &loose {
                if ui.small_button(format!("➕ {f}")).on_hover_text("Make it a map of this setting").clicked() {
                    added = Some(f.clone());
                }
            }
        });
    }
    if let Some(f) = added {
        add_map(s, &f);
        st.selected = s.maps.last().map(|m| m.id.clone());
    }
    let Some(i) = st.selected.as_ref().and_then(|id| s.maps.iter().position(|m| &m.id == id)) else {
        ui.add_space(8.0);
        ui.label(theme::muted("No maps yet. Drop a map's picture (PNG, JPEG or WebP) on this window, or put one in the setting's maps folder (the Folder button) and add it here."));
        return;
    };

    // the open map: its name, show it, pin an entry
    let entries: Vec<(String, String, Visibility)> = s.entities.iter().map(|e| (e.id.clone(), e.name.clone(), e.visibility)).collect();
    let name_of = |id: &str| entries.iter().find(|e| e.0 == id).map(|e| e.1.clone()).unwrap_or_else(|| id.to_string());
    let path = setting_dir.join(&s.maps[i].image);
    let map = &mut s.maps[i];
    ui.horizontal_wrapped(|ui| {
        ui.add(theme::line_edit(&mut map.name).desired_width(220.0).hint_text("map name"));
        if ui.button("🖼 Show to players").on_hover_text("Every player's app shows this map until they close it (without its pins)").clicked() {
            show_req = Some(Some((map.name.clone(), path.clone())));
        }
        if let Some(title) = &showing {
            if ui.button("Stop showing").clicked() {
                show_req = Some(None);
            }
            ui.label(theme::muted(format!("Showing: {title}")));
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.label("Pin");
        let current = st.placing.as_deref().map(name_of).unwrap_or_else(|| "an entry…".into());
        egui::ComboBox::from_id_salt("map_pin_entry").selected_text(current).height(360.0).show_ui(ui, |ui| {
            ui.add(theme::line_edit(&mut st.search).hint_text("search").desired_width(220.0));
            let q = st.search.to_lowercase();
            for (id, n, _) in entries.iter().filter(|e| q.is_empty() || e.1.to_lowercase().contains(&q)) {
                if ui.selectable_label(st.placing.as_deref() == Some(id.as_str()), n).clicked() {
                    st.placing = Some(id.clone());
                }
            }
        });
        if st.placing.is_some() {
            ui.label(theme::accent("Click the map to put the pin there."));
            if ui.small_button("Cancel").clicked() {
                st.placing = None;
            }
        } else {
            ui.label(theme::muted(format!("{} pins. Click a pin to open its entry, drag it to move it, right-click to take it off. Scroll to zoom, drag the map to move around.", map.pins.len())));
        }
    });

    // the picture
    let Some(tex) = st.pictures.get(ui.ctx(), &path) else {
        ui.colored_label(theme::BAD, format!("No picture at {}", path.display()));
        return;
    };
    let size = tex.size_vec2();
    let height = (ui.available_height() - 8.0).max(480.0);
    let (resp, painter) = ui.allocate_painter(egui::vec2(ui.available_width(), height), egui::Sense::click_and_drag());
    let rect = resp.rect;
    let painter = painter.with_clip_rect(rect);
    painter.rect_filled(rect, theme::R_CARD, theme::CARD);
    let fit = (rect.width() / size.x).min(rect.height() / size.y);
    if st.view.as_ref().map(|v| v.0 != map.id).unwrap_or(true) {
        st.view = Some((map.id.clone(), size / 2.0, fit));
    }
    let Some((_, center, zoom)) = st.view.as_mut() else { return };
    if let Some(p) = resp.hover_pos() {
        let scroll = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll != 0.0 {
            ui.input_mut(|i| i.smooth_scroll_delta = egui::Vec2::ZERO);
            let before = (p - rect.center()) / *zoom + *center;
            *zoom = (*zoom * (scroll * 0.002).exp()).clamp(fit * 0.5, 4.0);
            *center = before - (p - rect.center()) / *zoom;
        }
    }
    let to_screen = |c: egui::Vec2, z: f32, v: egui::Vec2| rect.center() + (v - c) * z;
    let (c, z) = (*center, *zoom);
    painter.image(tex.id(), egui::Rect::from_min_max(to_screen(c, z, egui::Vec2::ZERO), to_screen(c, z, size)), egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::WHITE);

    // pins: drag to move, click to open, right-click to take off
    const R: f32 = 7.0;
    let pointer = resp.hover_pos();
    let hovered: Option<usize> = pointer.and_then(|p| map.pins.iter().position(|pin| to_screen(c, z, egui::vec2(pin.x, pin.y)).distance(p) <= R + 4.0));
    if resp.drag_started() {
        st.dragging = hovered;
    }
    if resp.dragged() {
        match (st.dragging, resp.interact_pointer_pos()) {
            (Some(k), Some(p)) => {
                let v = (p - rect.center()) / z + c;
                map.pins[k].x = v.x.clamp(0.0, size.x);
                map.pins[k].y = v.y.clamp(0.0, size.y);
            }
            _ => *center -= resp.drag_delta() / *zoom,
        }
    }
    if resp.drag_stopped() {
        st.dragging = None;
    }
    if resp.clicked() {
        if let (Some(id), Some(p)) = (st.placing.take(), pointer) {
            let v = (p - rect.center()) / z + c;
            map.pins.push(MapPin { entity: id, layer: String::new(), x: v.x, y: v.y });
        } else if let Some(k) = hovered {
            open_entry = Some(map.pins[k].entity.clone());
        }
    }
    if resp.secondary_clicked() {
        if let Some(k) = hovered {
            map.pins.remove(k);
        }
    }
    let font = egui::FontId::proportional(13.0);
    for (k, pin) in map.pins.iter().enumerate() {
        let at = to_screen(c, z, egui::vec2(pin.x, pin.y));
        if !rect.expand(40.0).contains(at) {
            continue;
        }
        let dm_only = entries.iter().find(|e| e.0 == pin.entity).map(|e| e.2 == Visibility::Dm).unwrap_or(true);
        let fill = if dm_only { theme::BAD } else { theme::ORANGE };
        painter.circle(at, R, fill, egui::Stroke::new(2.0_f32, egui::Color32::BLACK));
        if hovered == Some(k) || z >= fit * 1.6 {
            let label = name_of(&pin.entity);
            let galley = painter.layout_no_wrap(label, font.clone(), egui::Color32::WHITE);
            let box_ = egui::Rect::from_min_size(at + egui::vec2(R + 4.0, -galley.size().y / 2.0), galley.size()).expand(3.0);
            painter.rect_filled(box_, 4.0, egui::Color32::from_black_alpha(190));
            painter.galley(box_.min + egui::vec2(3.0, 3.0), galley, egui::Color32::WHITE);
        }
    }
    if hovered.is_some() || st.placing.is_some() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    drop(w);

    if let Some(req) = show_req {
        app.world.write().unwrap().show_picture(req);
    }
    if let Some(id) = open_entry {
        let form = &mut app.campaign.setting;
        form.files_selected = Some(id);
        form.files_editing = false;
        form.tab = crate::ui::setting::Tab::Files;
    }
}
