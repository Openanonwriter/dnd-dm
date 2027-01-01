//! Maps: the shelf of maps for the campaign, the editor (terrain, walls,
//! doors, lights, props, notes, fog) and the table view with tokens. The
//! party is on one map ("in play"); any other can be opened for preparing
//! without moving the party.

use crate::app::DmApp;
use crate::ui::encounter::area_cells;
use crate::ui::theme;
use dnd_core::grid::{self, Pos};
use dnd_core::model::*;
use dnd_core::view::{MapView, Viewer};
use dnd_core::World;
use dnd_mapview::{Anim, Camera, DrawOpts};
use eframe::egui;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tool {
    #[default]
    Select,
    Paint,
    Room,
    Wall,
    Door,
    Light,
    Prop,
    Note,
    Fog,
    Erase,
    Start,
}

impl Tool {
    const ALL: [(Tool, &'static str, &'static str); 11] = [
        (Tool::Select, "✋ Move", "Drag tokens. Click a door to open or close it; right-click to lock it. Right-click a token, prop or note to hide it from players; right-click a trap for its window."),
        (Tool::Paint, "✏ Paint", "Paint squares with the chosen terrain. Solid rock is a wall: it blocks sight and movement by itself."),
        (Tool::Room, "⬛ Room", "Drag a rectangle to fill it with the chosen terrain. Dig rooms and corridors out of rock."),
        (Tool::Wall, "◼ Wall", "Drag from one point to another to draw a thin wall (snaps to half squares)."),
        (Tool::Door, "🚪 Door", "Click the edge between two squares to put a door, secret door or window there. Click again to remove it."),
        (Tool::Light, "🔥 Light", "Click to place a torch or lamp. With Move, click a light to switch it on or off."),
        (Tool::Prop, "💺 Prop", "Click to place furniture and scenery."),
        (Tool::Note, "📌 Note", "Click a square to pin a note on it."),
        (Tool::Fog, "☁ Fog", "Drag to reveal squares to the players (or hide them again)."),
        (Tool::Erase, "✖ Erase", "Click a wall, door, light, prop or note to remove it."),
        (Tool::Start, "⚑ Start", "Click where the party arrives when the game moves to this map."),
    ];
}

#[derive(Default)]
pub struct MapViewState {
    pub cam: Camera,
    pub anim: Anim,
    pub tool: Tool,
    pub tile: char,
    pub brush: i32,
    pub door_kind: usize,
    pub prop: String,
    pub prop_rot: u8,
    pub prop_hidden: bool,
    /// The trap or hazard the next prop placed is (an id); see `trap_window`.
    pub prop_trap: String,
    pub prop_trap_name: String,
    /// A trap's window, open from right-clicking it.
    pub trap_open: Option<crate::ui::trap_window::TrapOpen>,
    /// Characters already told about near a hidden trap: (prop, combatant).
    pub trap_near: std::collections::BTreeSet<(usize, String)>,
    pub light_bright: u32,
    pub note: String,
    pub note_public: bool,
    pub fog_hide: bool,
    pub no_grid: bool,
    pub player_view: bool,
    /// Shelf map being prepared; `None` = the map in play.
    pub editing: Option<String>,
    pub undo: Vec<MapState>,
    pub redo: Vec<MapState>,
    /// Token in hand: id, where it is held (top-left, squares), where it came from.
    pub held: Option<(String, (f32, f32), Pos)>,
    pub drag_from: Option<(f32, f32)>,
    pub cache: Option<(u64, bool, Option<String>, MapView)>,
    pub new_name: String,
    pub new_w: u32,
    pub new_h: u32,
    pub confirm_delete: bool,
    pub creature_pick: String,
    pub hover: Option<(i32, i32)>,
    /// Map pictures loaded for drawing.
    pub pictures: crate::ui::tarot::Textures,
    /// Painted models as tokens: their facing pictures, made and loaded.
    pub models: crate::ui::tokens3d::Models,
    /// A picture dropped on the window, waiting for the DM to say what it is
    /// for, with its size in pixels.
    pub dropped: Option<(std::path::PathBuf, u32, u32)>,
    /// The book "Save to a book" writes to, by name ("" for Homebrew), and
    /// what the last save said.
    pub to_book: String,
    pub book_note: String,
    /// The search in the selected token's picture list.
    pub token_search: String,
    frames: u32,
    /// The selected token is casting a spell.
    pub casting: Option<crate::ui::casting::Casting>,
    /// What the last spell cast here did, or why it couldn't be: who cast it,
    /// the text, and whether it was refused.
    pub cast_note: Option<(String, String, bool)>,
    /// A spell that stays on the map, to be put where the DM clicks next.
    pub moving_spell: Option<u64>,
}

const DOOR_KINDS: [(WallKind, &str); 3] = [(WallKind::Door, "Door"), (WallKind::SecretDoor, "Secret door"), (WallKind::Window, "Window")];

/// Bring a shelf map in as if it were in play, so every tool works on it.
/// Call again with the same index to put things back.
fn swap_shelf(w: &mut World, index: usize) {
    let c = &mut w.campaign;
    if c.map.id == c.maps[index].id {
        return;
    }
    std::mem::swap(&mut c.map, &mut c.maps[index]);
    std::mem::swap(&mut c.encounter.combatants, &mut c.map.parked);
}

fn swap_back(w: &mut World, index: usize) {
    let c = &mut w.campaign;
    std::mem::swap(&mut c.encounter.combatants, &mut c.map.parked);
    std::mem::swap(&mut c.map, &mut c.maps[index]);
}

fn remember(st: &mut MapViewState, map: &MapState) {
    st.undo.push(map.clone());
    if st.undo.len() > 40 {
        st.undo.remove(0);
    }
    st.redo.clear();
}

/// Frames this screen has been drawn, counted up to 99.
fn count_frame(st: &mut MapViewState) -> u32 {
    st.frames = (st.frames + 1).min(99);
    st.frames
}

pub fn show(app: &mut DmApp, ui: &mut egui::Ui) {
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
    let books = book_places(app);
    let world = app.world.clone();
    let mut guard = world.write().unwrap();
    let w = &mut *guard;
    {
        let st = &mut app.map;
        if st.tile == '\0' {
            st.tile = tile::FLOOR;
            st.brush = 1;
            st.prop = "chest".into();
            st.light_bright = 20;
            st.new_w = 40;
            st.new_h = 28;
        }
        if w.campaign.map.id.is_empty() {
            w.campaign.map.id = w.campaign.unique_map_id(&w.campaign.map.name.clone());
        }
        if st.editing.as_ref().map(|id| !w.campaign.maps.iter().any(|m| &m.id == id)).unwrap_or(false) {
            st.editing = None;
        }
    }
    let mut status: Option<(String, bool)> = None;

    // a picture dropped on the window: ask what it is for
    let files: Vec<std::path::PathBuf> = ui.ctx().input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).filter(|p| !dnd_core::audio::is_audio(p)).collect());
    if let Some(f) = files.first() {
        match image::image_dimensions(f) {
            Ok((pw, ph)) if crate::ui::pictures::is_picture(f) => app.map.dropped = Some((f.clone(), pw, ph)),
            _ => status = Some((format!("{} isn't a PNG, JPEG or WebP picture", f.display()), true)),
        }
    }
    if app.map.dropped.is_some() {
        dropped_picture(app, w, ui, &mut status);
    }

    shelf_panel(app, w, ui, &mut status);

    // DND_DM_CAST=<spell id>: for pictures, see `shot`
    if count_frame(&mut app.map) == 20 {
        if let (Ok(spell), Some(by), Some(view)) = (std::env::var("DND_DM_CAST"), app.encounter.selected.clone(), app.map.cache.as_ref().map(|c| c.3.clone())) {
            let mut c = crate::ui::casting::Casting::new(w, &by);
            c.choose(w, &view, &spell);
            if std::env::var("DND_DM_SHOT_SPELL").is_ok() {
                c.targets = view.tokens.iter().filter(|t| t.id != by).map(|t| t.id.clone()).collect();
                app.map.cast_note = Some((by, c.cast(w, &view).unwrap_or_else(|e| e), false));
            } else {
                app.map.casting = Some(c);
            }
        }
    }
    // DND_DM_TRAP=<trap id>: a hidden trap beside the first token, its window open (pictures)
    if app.map.frames == 20 {
        if let Ok(id) = std::env::var("DND_DM_TRAP") {
            let pos = w.campaign.encounter.combatants.iter().find_map(|c| c.pos).unwrap_or(Pos::new(w.campaign.map.width as i32 / 2, w.campaign.map.height as i32 / 2));
            let kind = w.trap(&id).map(|t| t.prop_kind().to_string()).unwrap_or_else(|| "trap".into());
            w.campaign.map.props.push(dnd_core::model::Prop { kind, x: pos.x as f32 + 1.5, y: pos.y as f32 + 0.5, hidden: true, trap: id, ..Default::default() });
            app.map.trap_open = crate::ui::trap_window::TrapOpen::new(w, w.campaign.map.props.len() - 1);
        }
    }
    let before_rev = w.revision;
    let shelf_index = app.map.editing.as_ref().and_then(|id| w.campaign.maps.iter().position(|m| &m.id == id));
    if let Some(i) = shelf_index {
        swap_shelf(w, i);
    }
    let before = (w.campaign.map.clone(), w.campaign.encounter.combatants.clone());
    // everything sits to the right of the map: settings and tokens on the
    // outside, the tool strip against the canvas
    side_panel(app, w, ui, shelf_index.is_some(), &books);
    tool_strip(app, w, ui);
    egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::PANEL)).show_inside(ui, |ui| {
        canvas(app, w, ui, &mut status);
    });
    if shelf_index.is_none() {
        crate::ui::trap_window::notice(&mut app.map, w, &mut status);
        crate::ui::trap_window::window(&mut app.map, w, &ui.ctx().clone(), &mut status);
    }
    if (&w.campaign.map, &w.campaign.encounter.combatants) != (&before.0, &before.1) {
        if shelf_index.is_none() && w.campaign.encounter.combatants != before.1 {
            // hit points and conditions set here belong on the character sheets too
            crate::ui::encounter::sync_pcs(w);
        }
        w.update_explored();
        w.touch();
    }
    if let Some(i) = shelf_index {
        swap_back(w, i);
    }
    if w.revision != before_rev {
        app.map.cache = None;
    }
    drop(guard);
    if let Some((text, error)) = status {
        app.set_status(text, error);
    }
}

/// Homebrew and every book in it, as (name, folder): where "Save to a book"
/// can put a map.
fn book_places(app: &DmApp) -> Vec<(String, std::path::PathBuf)> {
    let homebrew = crate::ui::content::homebrew_dir(app);
    let optional = crate::ui::content::optional_dir(&homebrew);
    let mut places = vec![("Homebrew".to_string(), homebrew)];
    places.extend(crate::ui::content::list_books(&optional).into_iter().map(|(folder, name)| (name, optional.join(folder))));
    places
}

/// The question a dropped picture asks: a new map made from it, or the
/// picture under the map open. Either way it is copied into the campaign's
/// `maps/pictures/` folder first, so moving the file later loses nothing.
fn dropped_picture(app: &mut DmApp, w: &mut World, ui: &mut egui::Ui, status: &mut Option<(String, bool)>) {
    let st = &mut app.map;
    let Some((file, pw, ph)) = st.dropped.clone() else { return };
    let (sw, sh) = crate::ui::pictures::squares_for(pw, ph);
    let open_name = st.editing.as_ref().and_then(|id| w.campaign.maps.iter().find(|m| &m.id == id)).unwrap_or(&w.campaign.map).name.clone();
    let stem = file.file_stem().map(|s| s.to_string_lossy().replace(['_', '-'], " ").trim().to_string()).unwrap_or_default();
    #[derive(PartialEq)]
    enum Do {
        New,
        Under,
        Cancel,
    }
    let mut choice: Option<Do> = None;
    egui::Window::new("A picture for a map").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ui.ctx(), |ui| {
        ui.label(egui::RichText::new(file.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default()).strong());
        ui.label(theme::muted(format!("{pw} × {ph} pixels: about {sw} × {sh} squares at {} pixels a square.", crate::ui::pictures::PIXELS_PER_SQUARE)));
        ui.add_space(6.0);
        if ui.add(egui::Button::new(format!("🗺 New map from it ({sw} × {sh} squares)")).min_size(egui::vec2(320.0, 28.0))).on_hover_text("A new map on the shelf with this picture under it. The party stays where it is.").clicked() {
            choice = Some(Do::New);
        }
        if ui.add(egui::Button::new(format!("🖼 Put it under '{open_name}'")).min_size(egui::vec2(320.0, 28.0))).on_hover_text("The map open keeps its size, walls and everything on it; only its picture changes").clicked() {
            choice = Some(Do::Under);
        }
        if ui.button("Cancel").clicked() {
            choice = Some(Do::Cancel);
        }
        ui.add_space(4.0);
        ui.label(theme::muted("The picture is copied into the campaign's folder (maps/pictures). Pictures over 4096 pixels a side are made smaller.").small());
    });
    // picture-taking runs: DND_DM_DROP_CHOICE=new|under answers for the DM
    if choice.is_none() && std::env::var("DND_DM_SHOT").is_ok() {
        choice = match std::env::var("DND_DM_DROP_CHOICE").as_deref() {
            Ok("new") => Some(Do::New),
            Ok("under") => Some(Do::Under),
            _ => None,
        };
    }
    let Some(choice) = choice else { return };
    st.dropped = None;
    if choice == Do::Cancel {
        return;
    }
    let Some(dir) = w.save_dir.clone() else {
        *status = Some(("Give the campaign a name first: its pictures are kept in its folder.".into(), true));
        return;
    };
    let (name, pw, ph) = match crate::ui::pictures::import_map(&file, &dir.join("maps").join("pictures")) {
        Ok(r) => r,
        Err(e) => {
            *status = Some((e, true));
            return;
        }
    };
    let image = format!("pictures/{name}");
    st.cache = None;
    st.undo.clear();
    st.redo.clear();
    if choice == Do::New {
        let (sw, sh) = crate::ui::pictures::squares_for(pw, ph);
        let mut m = MapState::new(if stem.is_empty() { "New map".to_string() } else { stem }, sw, sh);
        m.image = image;
        m.chapter = open_chapter(st, w);
        let id = w.campaign.add_map(m);
        st.editing = Some(id);
        *status = Some((format!("New map, {sw} × {sh} squares"), false));
    } else {
        let map = match st.editing.as_ref().and_then(|id| w.campaign.maps.iter_mut().find(|m| &m.id == id)) {
            Some(m) => m,
            None => &mut w.campaign.map,
        };
        map.image = image;
        *status = Some((format!("New picture under '{}'", map.name), false));
    }
    w.touch();
}

/// The chapter of the map open.
fn open_chapter(st: &MapViewState, w: &World) -> String {
    st.editing.as_ref().and_then(|id| w.campaign.maps.iter().find(|m| &m.id == id)).unwrap_or(&w.campaign.map).chapter.clone()
}

/// Copy the map open, and its picture, into a book's `maps/` folder: it is
/// then under "From a book" for any campaign. Prepared creatures and what
/// the party has seen stay behind.
fn save_to_book(map: &MapState, picture: Option<&std::path::Path>, book_dir: &std::path::Path) -> Result<String, String> {
    use crate::ui::pictures::free_name;
    let dir = book_dir.join(dnd_core::book_maps::MAPS_FOLDER);
    std::fs::create_dir_all(&dir).map_err(|e| format!("can't make {}: {e}", dir.display()))?;
    let mut m = map.clone();
    m.id.clear();
    m.parked.clear();
    m.lasting.clear();
    m.explored.clear();
    m.audio.clear();
    m.image.clear();
    if let Some(p) = picture {
        let stem = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        let same = dir.join(p.file_name().unwrap_or_default());
        // the same picture already there (saved before) is used again
        m.image = if same.is_file() && std::fs::read(&same).ok() == std::fs::read(p).ok() {
            same.file_name().unwrap_or_default().to_string_lossy().to_string()
        } else {
            let name = free_name(&dir, &stem, &ext);
            std::fs::copy(p, dir.join(&name)).map_err(|e| format!("can't copy {}: {e}", p.display()))?;
            name
        };
    }
    let slug = dnd_core::Character::slug(&map.name);
    let file = free_name(&dir, if slug.is_empty() { "map" } else { &slug }, "toml");
    dnd_core::save::save_map(&m, &dir.join(&file)).map_err(|e| format!("can't write {file}: {e}"))?;
    Ok(file)
}

/// The ☰ that folds the list of maps away and brings it back.
fn menu_button(ui: &mut egui::Ui, tip: &str) -> bool {
    let (rect, r) = ui.allocate_exact_size(egui::vec2(32.0, 28.0), egui::Sense::click());
    ui.painter().rect_filled(rect, theme::R_CTRL, if r.hovered() { theme::CARD_HI } else { theme::CARD });
    for dy in [-5.0, 0.0, 5.0] {
        let c = rect.center() + egui::vec2(0.0, dy);
        ui.painter().line_segment([c - egui::vec2(8.0, 0.0), c + egui::vec2(8.0, 0.0)], egui::Stroke::new(2.0_f32, theme::TEXT));
    }
    r.on_hover_text(tip).clicked()
}

/// How wide the list of maps must be for every name in it to be read, within
/// what the window has room for.
fn shelf_width(ui: &egui::Ui, w: &World) -> f32 {
    let font = egui::TextStyle::Button.resolve(ui.style());
    let wide = |t: String| ui.fonts(|f| f.layout_no_wrap(t, font.clone(), theme::TEXT).size().x);
    // beside each: its button's edges and ▶, or how far in its heading is
    let own = std::iter::once(&w.campaign.map).chain(&w.campaign.maps).map(|m| wide(format!("▶ {}", m.name)) + 64.0);
    let maps = &w.library.maps;
    let books = maps.iter().map(|m| wide(m.map.name.clone()).max(wide(m.map.chapter.clone())) + 66.0);
    let heads = maps.iter().enumerate().filter(|(i, m)| *i == 0 || maps[i - 1].book != m.book).map(|(_, m)| wide(format!("{} (000)", m.book)) + 24.0);
    let most = (ui.available_width() * 0.36).clamp(214.0, 460.0);
    (own.chain(books).chain(heads).fold(0.0, f32::max) + 30.0).clamp(214.0, most)
}

/// Left: every map of the campaign, grouped by chapter.
fn shelf_panel(app: &mut DmApp, w: &mut World, ui: &mut egui::Ui, status: &mut Option<(String, bool)>) {
    let st = &mut app.map;
    let mut fold = false;
    if app.prefs.hide_map_list {
        egui::SidePanel::left("map_shelf_folded").resizable(false).exact_width(44.0).frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(4, 6))).show_inside(ui, |ui| {
            fold = menu_button(ui, "Show the list of maps");
        });
        if fold {
            app.prefs.hide_map_list = false;
            app.prefs.save(&app.paths.root);
        }
        return;
    }
    let wide = shelf_width(ui, w);
    egui::SidePanel::left("map_shelf").resizable(false).exact_width(wide).show_inside(ui, |ui| {
        theme::edge_scroll(ui, egui::ScrollArea::vertical(), |ui| {
            fold = menu_button(ui, "Hide the list of maps");
            theme::section(ui, "Maps");
            let mut rows: Vec<(String, String, String, bool)> = vec![(w.campaign.map.chapter.clone(), w.campaign.map.id.clone(), w.campaign.map.name.clone(), true)];
            rows.extend(w.campaign.maps.iter().map(|m| (m.chapter.clone(), m.id.clone(), m.name.clone(), false)));
            rows.sort_by(|a, b| (chapter_order(&a.0), a.2.to_lowercase()).cmp(&(chapter_order(&b.0), b.2.to_lowercase())));
            let mut chapter: Option<String> = None;
            let mut go: Option<String> = None;
            for (ch, id, name, live) in &rows {
                if chapter.as_ref() != Some(ch) {
                    chapter = Some(ch.clone());
                    ui.add_space(4.0);
                    ui.label(theme::muted(if ch.is_empty() { "No chapter" } else { ch.as_str() }).small());
                }
                let open = if *live { st.editing.is_none() } else { st.editing.as_deref() == Some(id.as_str()) };
                ui.horizontal(|ui| {
                    let label = if *live { format!("▶ {name}") } else { name.clone() };
                    let text = egui::RichText::new(label).color(if open { egui::Color32::BLACK } else if *live { theme::ORANGE } else { theme::TEXT });
                    let room = ui.available_width() - 34.0;
                    let b = egui::Button::new(text).fill(if open { theme::ORANGE } else { egui::Color32::TRANSPARENT }).min_size(egui::vec2(room, 24.0)).wrap();
                    let r = ui.scope(|ui| {
                        ui.set_max_width(room);
                        ui.add(b)
                    });
                    if r.inner.on_hover_text(format!("{name}\n{}", if *live { "The party is here. Players see this map." } else { "Open to prepare it. The party stays where it is." })).clicked() {
                        st.editing = if *live { None } else { Some(id.clone()) };
                        st.undo.clear();
                        st.redo.clear();
                        st.cache = None;
                        st.confirm_delete = false;
                    }
                    if !*live && ui.button("▶").on_hover_text("Move the party here. Creatures on the current map stay there; the ones prepared here appear.").clicked() {
                        go = Some(id.clone());
                    }
                });
            }
            if let Some(id) = go {
                let rules = w.library.rules.clone();
                if w.campaign.switch_map(&id, |s| rules.size_squares(s)) {
                    w.update_explored();
                    w.touch();
                    st.editing = None;
                    st.undo.clear();
                    st.cache = None;
                    *status = Some((format!("The party is now in '{}'", w.campaign.map.name), false));
                }
            }

            theme::section(ui, "New map");
            ui.add(crate::ui::theme::line_edit(&mut st.new_name).hint_text("name").desired_width(f32::INFINITY));
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(&mut st.new_w).range(12..=120).prefix("W "));
                ui.add(egui::DragValue::new(&mut st.new_h).range(10..=120).prefix("H "));
            });
            let mut made: Option<MapState> = None;
            let name = |st: &MapViewState, fallback: &str| if st.new_name.trim().is_empty() { fallback.to_string() } else { st.new_name.trim().to_string() };
            ui.horizontal_wrapped(|ui| {
                if ui.button("Dungeon").on_hover_text("Rooms, corridors and doors, in the dark").clicked() {
                    made = Some(dnd_core::mapgen::dungeon(&name(st, "Dungeon"), st.new_w, st.new_h, &mut w.rng));
                }
                if ui.button("Cave").clicked() {
                    made = Some(dnd_core::mapgen::cave(&name(st, "Cave"), st.new_w, st.new_h, &mut w.rng));
                }
                if ui.button("Outdoors").clicked() {
                    made = Some(dnd_core::mapgen::wilderness(&name(st, "Wilderness"), st.new_w, st.new_h, &mut w.rng));
                }
                if ui.button("Blank").on_hover_text("An empty stone floor").clicked() {
                    made = Some(MapState::new(name(st, "New map"), st.new_w, st.new_h));
                }
                if ui.button("Solid rock").on_hover_text("All rock: dig rooms out with the Room tool").clicked() {
                    let mut m = MapState::new(name(st, "New map"), st.new_w, st.new_h);
                    m.fill(tile::ROCK);
                    made = Some(m);
                }
                if ui.button("Copy this one").clicked() {
                    let src = st.editing.as_ref().and_then(|id| w.campaign.maps.iter().find(|m| &m.id == id)).unwrap_or(&w.campaign.map);
                    let mut m = src.clone();
                    m.name = name(st, &format!("{} (copy)", src.name));
                    m.parked.clear();
                    m.lasting.clear();
                    made = Some(m);
                }
            });
            if let Some(mut m) = made {
                m.chapter = st.editing.as_ref().and_then(|id| w.campaign.maps.iter().find(|m| &m.id == id)).unwrap_or(&w.campaign.map).chapter.clone();
                let id = w.campaign.add_map(m);
                w.touch();
                st.editing = Some(id);
                st.undo.clear();
                st.cache = None;
                st.new_name.clear();
                *status = Some(("New map added. The party has not moved; press ▶ next to it when they go there.".into(), false));
            }

            // ready-made maps from the books, by book and chapter
            if !w.library.maps.is_empty() {
                theme::section(ui, "From a book");
                let mut take: Option<MapState> = None;
                let mut books: Vec<&str> = w.library.maps.iter().map(|m| m.book.as_str()).collect();
                books.dedup();
                for book in books {
                    let maps: Vec<&dnd_core::book_maps::BookMap> = w.library.maps.iter().filter(|m| m.book == book).collect();
                    egui::CollapsingHeader::new(format!("{book} ({})", maps.len())).id_salt(("book_maps", book)).show(ui, |ui| {
                        let mut chapters: Vec<&str> = maps.iter().map(|m| m.map.chapter.as_str()).collect();
                        chapters.sort_by_key(|c| chapter_order(c));
                        chapters.dedup();
                        for ch in chapters {
                            egui::CollapsingHeader::new(if ch.is_empty() { "No chapter" } else { ch }).id_salt(("book_chapter", book, ch)).show(ui, |ui| {
                                for m in maps.iter().filter(|m| m.map.chapter == ch) {
                                    let hover = format!("Put a copy on this campaign's shelf ({} × {} squares)", m.map.width, m.map.height);
                                    if ui.add(egui::Button::new(&m.map.name).min_size(egui::vec2(ui.available_width(), 20.0)).wrap()).on_hover_text(format!("{}\n{hover}", m.map.name)).clicked() {
                                        take = Some(m.map.clone());
                                    }
                                }
                            });
                        }
                    });
                }
                if let Some(m) = take {
                    let name = m.name.clone();
                    let id = w.campaign.add_map(m);
                    w.touch();
                    st.editing = Some(id);
                    st.undo.clear();
                    st.cache = None;
                    *status = Some((format!("'{name}' is on the shelf. The party has not moved; press ▶ next to it when they go there."), false));
                }
            }

            if let Some(id) = st.editing.clone() {
                theme::section(ui, "This map");
                if !st.confirm_delete {
                    if ui.button("🗑 Delete map…").clicked() {
                        st.confirm_delete = true;
                    }
                } else {
                    ui.colored_label(theme::BAD, "Delete this map and everything on it?");
                    ui.horizontal(|ui| {
                        if ui.button("Delete").clicked() {
                            w.campaign.maps.retain(|m| m.id != id);
                            w.touch();
                            st.editing = None;
                            st.confirm_delete = false;
                            st.cache = None;
                        }
                        if ui.button("Keep").clicked() {
                            st.confirm_delete = false;
                        }
                    });
                }
            }
            ui.add_space(6.0);
            ui.label(theme::muted("Each map is a text file in the campaign's maps folder; they save with the campaign.").small());
        });
    });
    if fold {
        app.prefs.hide_map_list = true;
        app.prefs.save(&app.paths.root);
    }
}

/// Chapters in book order: "9. …" before "10. …", then by name.
fn chapter_order(c: &str) -> (u32, String) {
    let n: String = c.chars().take_while(|ch| ch.is_ascii_digit()).collect();
    (n.parse().unwrap_or(u32::MAX), c.to_lowercase())
}

/// One square button of the tool strip: a symbol with its name under it.
fn strip_button(ui: &mut egui::Ui, icon: &str, name: &str, on: bool, enabled: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(50.0, 40.0), if enabled { egui::Sense::click() } else { egui::Sense::hover() });
    let fill = if on {
        theme::ORANGE
    } else if enabled && resp.hovered() {
        theme::CARD_HI
    } else {
        theme::CARD
    };
    let fg = if on {
        egui::Color32::BLACK
    } else if enabled {
        theme::TEXT
    } else {
        theme::MUTED.gamma_multiply(0.5)
    };
    ui.painter().rect_filled(rect, 5.0, fill);
    ui.painter().text(rect.center_top() + egui::vec2(0.0, 4.0), egui::Align2::CENTER_TOP, icon, egui::FontId::proportional(17.0), fg);
    ui.painter().text(rect.center_bottom() - egui::vec2(0.0, 3.0), egui::Align2::CENTER_BOTTOM, name, egui::FontId::proportional(9.5), fg);
    resp
}

/// The tool strip down the right edge of the map: every tool, then undo and
/// the view switches.
fn tool_strip(app: &mut DmApp, w: &mut World, ui: &mut egui::Ui) {
    let st = &mut app.map;
    let map = &mut w.campaign.map;
    egui::SidePanel::right("map_tools").resizable(false).exact_width(54.0).frame(egui::Frame::new().fill(theme::BG).inner_margin(egui::Margin::symmetric(4, 6))).show_inside(ui, |ui| {
        egui::ScrollArea::vertical().scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            for (t, label, tip) in Tool::ALL {
                let (icon, name) = label.split_once(' ').unwrap_or(("", label));
                if strip_button(ui, icon, name, st.tool == t, true).on_hover_text(tip).clicked() {
                    st.tool = t;
                }
            }
            ui.separator();
            if strip_button(ui, "↩", "Undo", false, !st.undo.is_empty()).on_hover_text("Ctrl+Z").clicked() {
                undo(st, map);
            }
            if strip_button(ui, "↪", "Redo", false, !st.redo.is_empty()).clicked() {
                if let Some(mut m) = st.redo.pop() {
                    m.lasting = map.lasting.clone();
                    st.undo.push(std::mem::replace(map, m));
                }
            }
            ui.separator();
            if strip_button(ui, "👁", "Players", st.player_view, true).on_hover_text("Show exactly what the players can see right now").clicked() {
                st.player_view = !st.player_view;
            }

            if strip_button(ui, "#", "Grid", !st.no_grid, true).on_hover_text("Show or hide the grid").clicked() {
                st.no_grid = !st.no_grid;
            }
            if strip_button(ui, "⛶", "Fit", false, true).on_hover_text("Show the whole map").clicked() {
                st.cam = Camera::default();
            }
        });
    });
}

/// Options for the tool in hand.
fn tool_options(st: &mut MapViewState, map: &mut MapState, ui: &mut egui::Ui) {
    let (label, tip) = Tool::ALL.iter().find(|(t, _, _)| *t == st.tool).map(|t| (t.1, t.2)).unwrap_or(("", ""));
    theme::section(ui, label.split_once(' ').map(|l| l.1).unwrap_or(label));
    ui.label(theme::muted(tip).small());
    ui.add_space(2.0);
    match st.tool {
        Tool::Paint | Tool::Room => {
            ui.horizontal_wrapped(|ui| {
                for (c, name) in tile::ALL {
                    let sel = st.tile == c;
                    let text = egui::RichText::new(name).color(if sel { egui::Color32::BLACK } else { theme::TEXT }).small();
                    if ui.add(egui::Button::new(text).fill(if sel { theme::ORANGE } else { theme::CARD })).clicked() {
                        st.tile = c;
                    }
                }
            });
            if st.tool == Tool::Paint {
                ui.add(egui::Slider::new(&mut st.brush, 1..=6).text("brush"));
            }
        }
        Tool::Door => {
            ui.horizontal_wrapped(|ui| {
                for (i, (_, name)) in DOOR_KINDS.iter().enumerate() {
                    crate::ui::theme::choice(ui, &mut st.door_kind, i, *name);
                }
            });
        }
        Tool::Light => {
            ui.horizontal(|ui| {
                ui.label("Bright light");
                ui.add(egui::DragValue::new(&mut st.light_bright).range(5..=120).suffix(" ft"));
            });
            ui.label(theme::muted("Dim light reaches twice as far.").small());
        }
        Tool::Prop => {
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt("propkind").selected_text(st.prop.clone()).show_ui(ui, |ui| {
                    for k in PROP_KINDS {
                        ui.selectable_value(&mut st.prop, k.to_string(), k);
                    }
                });
                if ui.button("⟳ Turn").clicked() {
                    st.prop_rot = (st.prop_rot + 1) % 4;
                }
            });
            ui.checkbox(&mut st.prop_hidden, "Hidden from players").on_hover_text("A trap or hidden loot: only you see it until you right-click it");
            if !st.prop_trap.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(theme::ORANGE, format!("Click the map to place {}", st.prop_trap_name));
                    if ui.small_button("Cancel").clicked() {
                        st.prop_trap.clear();
                    }
                });
            }
        }
        Tool::Note => {
            ui.add(crate::ui::theme::line_edit(&mut st.note).desired_width(f32::INFINITY).hint_text("what to remember here"));
            ui.checkbox(&mut st.note_public, "Players can read it");
        }
        Tool::Fog => {
            ui.horizontal(|ui| {
                crate::ui::theme::choice(ui, &mut st.fog_hide, false, "Reveal");
                crate::ui::theme::choice(ui, &mut st.fog_hide, true, "Hide");
            });
            ui.add(egui::Slider::new(&mut st.brush, 1..=6).text("brush"));
            if map.fog == FogMode::Off {
                ui.colored_label(theme::ORANGE, "Fog is off: choose a fog mode under Map below first.");
            }
        }
        _ => {}
    }
}

/// Name, size, fog and darkness of the map on the canvas.
impl MapViewState {
    /// Show the map in play, after the party was moved by another screen.
    pub fn show_live(&mut self) {
        self.editing = None;
        self.undo.clear();
        self.cache = None;
    }
}

fn map_settings(st: &mut MapViewState, map: &mut MapState, picture: Option<&std::path::Path>, ui: &mut egui::Ui) {
    theme::section(ui, "Map");
    ui.add(crate::ui::theme::line_edit(&mut map.name).desired_width(f32::INFINITY).hint_text("map name"));
    ui.add(crate::ui::theme::line_edit(&mut map.chapter).desired_width(f32::INFINITY).hint_text("chapter / place")).on_hover_text("Which part of the campaign this map belongs to; maps are grouped by it");
    ui.horizontal_wrapped(|ui| {
        let (mut mw, mut mh) = (map.width, map.height);
        ui.add(egui::DragValue::new(&mut mw).range(4..=200).prefix("W "));
        ui.add(egui::DragValue::new(&mut mh).range(4..=200).prefix("H "));
        if (mw, mh) != (map.width, map.height) {
            map.resize(mw, mh);
        }
        ui.add(egui::DragValue::new(&mut map.feet_per_square).range(1..=100).suffix(" ft/sq"));
        ui.checkbox(&mut map.grid, "Grid").on_hover_text("Draw the grid, for you and the players. Off for a town or a region drawn to a scale bar: squares still count for moving and measuring");
    });
    ui.add(crate::ui::theme::line_edit(&mut map.image).desired_width(f32::INFINITY).hint_text("picture: drop one on the window"))
        .on_hover_text("A picture drawn under the grid, stretched to the map's width and height in squares. Drop a picture on the window to set it; or type a file's full path, or the file name of a book map's picture");
    if !map.image.is_empty() {
        ui.horizontal_wrapped(|ui| {
            match picture.and_then(|p| image::image_dimensions(p).ok()) {
                Some((pw, ph)) => {
                    let (sw, sh) = crate::ui::pictures::squares_for(pw, ph);
                    if (sw, sh) != (map.width, map.height)
                        && ui.small_button(format!("Size to picture ({sw} × {sh})")).on_hover_text(format!("{pw} × {ph} pixels at {} pixels a square", crate::ui::pictures::PIXELS_PER_SQUARE)).clicked()
                    {
                        remember(st, map);
                        map.resize(sw, sh);
                    }
                }
                None => {
                    ui.colored_label(theme::BAD, "picture not found");
                }
            }
            if ui.small_button("Remove picture").on_hover_text("The map goes back to its own terrain. The picture's file stays where it is.").clicked() {
                remember(st, map);
                map.image.clear();
            }
        });
    }
    ui.horizontal(|ui| {
        ui.label("Fog");
        egui::ComboBox::from_id_salt("fogmode")
            .selected_text(match map.fog {
                FogMode::Off => "Off",
                FogMode::Manual => "Painted by me",
                FogMode::Vision => "What characters see",
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut map.fog, FogMode::Off, "Off").on_hover_text("Players see the whole map");
                ui.selectable_value(&mut map.fog, FogMode::Manual, "Painted by me").on_hover_text("Players see only what you reveal with the Fog tool");
                ui.selectable_value(&mut map.fog, FogMode::Vision, "What characters see").on_hover_text("Walls, doors and darkness decide; each player sees through their own character");
            });
    });
    if map.fog != FogMode::Off {
        ui.horizontal(|ui| {
            if ui.button("Reveal all").clicked() {
                remember(st, map);
                map.reveal_all();
            }
            if ui.button("Forget all").on_hover_text("Players forget everything they have seen here").clicked() {
                remember(st, map);
                map.reset_fog();
            }
        });
    }
    ui.checkbox(&mut map.open_air, "Open air").on_hover_text("Under the open sky: a strong wind in today's weather clears fog and gas here.");
    ui.horizontal(|ui| {
        ui.label("Darkness");
        ui.add(egui::Slider::new(&mut map.darkness, 0.0..=1.0).show_value(false)).on_hover_text("Left: daylight. Middle: dim. Right: pitch black, only lights and darkvision help.");
    });
}

/// The selected token's picture: the one matched by name, a drawn figure,
/// or one the DM picks from every book's tokens.
fn token_picker(st: &mut MapViewState, c: &mut Combatant, current: Option<(String, std::path::PathBuf)>, all: &[(String, String, String)], ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        match &current {
            Some((_, path)) => match st.pictures.get(ui.ctx(), path) {
                Some(tex) => {
                    ui.add(egui::Image::new(&tex).fit_to_exact_size(egui::vec2(40.0, 40.0)));
                }
                None => {
                    ui.label(theme::muted("?"));
                }
            },
            None => {
                ui.label(theme::muted("figure"));
            }
        }
        ui.vertical(|ui| {
            let how = match &c.token {
                None => "matched by name",
                Some(t) if t.is_empty() => "drawn figure, chosen",
                Some(_) => "chosen",
            };
            ui.label(egui::RichText::new(current.as_ref().map(|(n, _)| n.as_str()).unwrap_or("Drawn figure")).small());
            ui.label(theme::muted(how).small());
        });
    });
    let shown = match &c.token {
        None => "Token: matched by name".to_string(),
        Some(t) if t.is_empty() => "Token: drawn figure".to_string(),
        Some(t) => format!("Token: {}", all.iter().find(|(id, _, _)| id == t).map(|(_, n, _)| n.as_str()).unwrap_or(t)),
    };
    egui::ComboBox::from_id_salt("token_pick").selected_text(shown).width(210.0).height(360.0).truncate().show_ui(ui, |ui| {
        ui.add(theme::line_edit(&mut st.token_search).hint_text("search tokens").desired_width(200.0));
        if ui.selectable_label(c.token.is_none(), "Matched by name").on_hover_text("The token named like this creature or character, in the campaign's token style").clicked() {
            c.token = None;
        }
        if ui.selectable_label(c.token.as_deref() == Some(""), "Drawn figure").clicked() {
            c.token = Some(String::new());
        }
        ui.separator();
        let q = st.token_search.to_lowercase();
        let mut shown = 0;
        for (id, name, group) in all.iter().filter(|(_, n, g)| q.is_empty() || n.to_lowercase().contains(&q) || g.to_lowercase().contains(&q)) {
            shown += 1;
            if shown > 200 {
                ui.label(theme::muted("… search to see more").small());
                break;
            }
            let label = if group.is_empty() { name.clone() } else { format!("{name}  ({group})") };
            if ui.selectable_label(c.token.as_deref() == Some(id.as_str()), label).clicked() {
                c.token = Some(id.clone());
            }
        }
        if all.is_empty() {
            ui.label(theme::muted("No tokens yet: add pictures on the Content screen's Tokens tab").small());
        }
    });
}

/// Hit points, dead or alive, and conditions of the selected token.
/// Its health, and conditions to tick; the log line, and the damage it took
/// (for the optional massive damage rule).
fn token_health(c: &mut Combatant, amount: &mut i32, conditions: &[(String, String)], ui: &mut egui::Ui) -> (Option<String>, i32) {
    let mut log = None;
    let mut hurt = 0;
    let dead = c.is_dead();
    let (state, col) = if dead {
        ("dead", theme::BAD)
    } else if c.is_down() {
        ("down", theme::BAD)
    } else if c.hp * 2 <= c.hp_max {
        ("bloodied", theme::ORANGE)
    } else if c.hp < c.hp_max {
        ("injured", theme::TEXT)
    } else {
        ("unhurt", theme::GOOD)
    };
    ui.horizontal(|ui| {
        ui.label("HP");
        let top = c.hp_max.max(c.hp);
        ui.add(egui::DragValue::new(&mut c.hp).range(0..=top));
        ui.label(format!("/ {}", c.hp_max));
        ui.label(egui::RichText::new(state).color(col).strong());
    });
    ui.horizontal(|ui| {
        ui.add(egui::DragValue::new(amount).range(0..=999));
        if ui.button("💥 Hurt").on_hover_text("Take this much damage").clicked() {
            let under = if c.superficial(*amount) { format!(", under its damage threshold {}", c.damage_threshold) } else { String::new() };
            let lost = c.damage(*amount);
            hurt = *amount;
            log = Some(format!("{} takes {} damage ({lost} to HP{under}), now {}", c.name, *amount, c.hp));
        }
        if ui.button("💚 Heal").clicked() {
            c.set_dead(false);
            c.heal(*amount);
            log = Some(format!("{} heals {}, now {}", c.name, *amount, c.hp));
        }
    });
    ui.horizontal(|ui| {
        if dead {
            if ui.button("Not dead").on_hover_text("Back up with 1 hit point").clicked() {
                c.set_dead(false);
                c.hp = c.hp.max(1);
                log = Some(format!("{} is not dead after all", c.name));
            }
        } else if ui.button("☠ Dead").on_hover_text("0 hit points and marked dead on the map").clicked() {
            c.hp = 0;
            c.temp_hp = 0;
            c.set_dead(true);
            log = Some(format!("{} is dead", c.name));
        }
        if !dead && c.hp < c.hp_max && ui.button("Full health").clicked() {
            c.hp = c.hp_max;
        }
    });
    ui.label(theme::muted("Conditions").small());
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(4.0, 3.0);
        for (cond, hint) in conditions.iter().filter(|c| c.0.as_str() != DEAD) {
            let on = c.conditions.contains(cond);
            let text = egui::RichText::new(cond).small().color(if on { egui::Color32::BLACK } else { theme::TEXT });
            let b = ui.add(egui::Button::new(text).fill(if on { theme::ORANGE } else { theme::CARD }));
            let b = if hint.is_empty() { b } else { b.on_hover_text(hint) };
            if b.clicked() {
                if on {
                    c.conditions.retain(|x| x != cond);
                } else {
                    c.conditions.push(cond.clone());
                }
            }
        }
    });
    (log, hurt)
}

/// Right: the options of the tool in hand, who is on this map (with their
/// health and conditions), and the map's own settings.
fn side_panel(app: &mut DmApp, w: &mut World, ui: &mut egui::Ui, preparing: bool, books: &[(String, std::path::PathBuf)]) {
    let st = &mut app.map;
    let est = &mut app.encounter;
    let audio = &mut app.audio;
    egui::SidePanel::right("map_side").resizable(false).exact_width(236.0).show_inside(ui, |ui| {
        theme::edge_scroll(ui, egui::ScrollArea::vertical(), |ui| {
            // a spell being cast comes first, so its Cast button is in reach
            if preparing || st.casting.as_ref().is_some_and(|c| est.selected.as_ref() != Some(&c.by)) {
                st.casting = None;
            }
            if st.casting.is_some() {
                cast_section(st, w, ui);
            } else {
                tool_options(st, &mut w.campaign.map, ui);
            }

            if !preparing {
                crate::ui::calls::rows(ui, w);
                if st.casting.is_none() {
                    if let Some((by, d, way)) = crate::ui::deeds::lair_turn(ui, w, &mut est.deeds) {
                        let view = st.cache.as_ref().map(|c| c.3.clone()).unwrap_or_default();
                        st.casting = Some(crate::ui::casting::Casting::for_act(w, &view, &by, &d, way));
                        est.selected = Some(by);
                        st.tool = Tool::Select;
                        st.cast_note = None;
                    }
                }
                lasting_section(st, w, ui);
                if crate::ui::table_map::controls(ui, &mut app.table, &mut app.prefs.table_map, w.campaign.settings.players_move_tokens) {
                    app.prefs.save(&app.paths.root);
                }
            }

            theme::section(ui, if preparing { "Waiting on this map" } else { "On the table" });
            if preparing {
                ui.label(theme::muted("Creatures you put here wait until the party arrives.").small());
            }
            let mut remove: Option<String> = None;
            // (a lair has a turn, not a token)
            for c in w.campaign.encounter.combatants.iter().filter(|c| c.lair_of().is_none()) {
                let sel = est.selected.as_deref() == Some(c.id.as_str());
                ui.horizontal(|ui| {
                    let col = match c.kind {
                        CombatantKind::Pc { .. } => theme::PC_BLUE,
                        CombatantKind::Creature { .. } if c.with_party() => theme::GOOD,
                        CombatantKind::Creature { .. } => theme::BAD,
                        CombatantKind::Custom => theme::MUTED,
                    };
                    ui.colored_label(col, "⏺");
                    // a long name is cut short, with room left for what follows it
                    let label = if c.pos.is_some() { c.name.clone() } else { format!("{} (not placed)", c.name) };
                    let after = if c.visible { 58.0 } else { 104.0 };
                    if theme::short_chip(ui, sel, &label, after).on_hover_text(format!("{label}\nSelect to see its health and conditions; then click a square to put it there")).clicked() {
                        est.selected = if sel { None } else { Some(c.id.clone()) };
                        st.tool = Tool::Select;
                    }
                    if c.is_dead() {
                        ui.label(egui::RichText::new("dead").small().color(theme::BAD));
                    } else if c.is_down() {
                        ui.label(egui::RichText::new("down").small().color(theme::BAD));
                    } else {
                        ui.label(egui::RichText::new(format!("{}/{}", c.hp, c.hp_max)).small().color(if c.hp * 2 <= c.hp_max { theme::ORANGE } else { theme::MUTED }));
                    }
                    if !c.visible {
                        ui.label(theme::muted("hidden").small());
                    }
                });
                let conds: Vec<&str> = c.conditions.iter().map(|s| s.as_str()).filter(|s| *s != DEAD).collect();
                if !conds.is_empty() {
                    ui.label(egui::RichText::new(format!("      {}", conds.join(", "))).small().color(theme::CONDITION));
                }
            }
            if w.campaign.encounter.combatants.is_empty() {
                ui.label(theme::muted("Nobody yet. Add player characters on the Encounter tab; add creatures below."));
            }
            ui.add_space(4.0);
            let creatures: Vec<(String, String)> = w.library.creatures.iter().filter(|(id, _)| !dnd_core::calling::made(id)).map(|(id, c)| (id.clone(), c.name.clone())).collect();
            ui.horizontal(|ui| {
                crate::ui::id_combo(ui, "map_creature", &mut st.creature_pick, &creatures, "— creature —");
            });
            if ui.button("➕ Add creature").clicked() && !st.creature_pick.is_empty() {
                if let Some(c) = w.combatant_from_creature(&st.creature_pick, None) {
                    est.selected = Some(c.id.clone());
                    w.campaign.encounter.combatants.push(c);
                    st.tool = Tool::Select;
                }
            }
            if !preparing && ui.button("Place the party at ⚑").on_hover_text("Stand every player character that is not on the map at the start point").clicked() {
                let rules = w.library.rules.clone();
                w.campaign.place_party(|s| rules.size_squares(s));
            }

            if let Some(id) = est.selected.clone() {
                let conditions: Vec<(String, String)> = w.library.rules.conditions.iter().map(|c| (c.clone(), dnd_core::rule_book::condition_hint(&w.library, c))).collect();
                let mut log = None;
                let mut hurt = 0;
                // its token picture now, and every token to pick from
                let current = w.campaign.encounter.combatants.iter().find(|c| c.id == id).and_then(|c| w.token_of(c)).map(|t| (t.name.clone(), t.path.clone()));
                let all_tokens: Vec<(String, String, String)> = w.library.tokens.values().map(|t| (t.id.clone(), t.name.clone(), t.group.clone())).collect();
                if let Some(c) = w.campaign.encounter.find(&id) {
                    theme::section(ui, &c.name);
                }
                if !preparing {
                    if let Some((_, _, spell)) = w.concentrating().into_iter().find(|(c, ..)| *c == id) {
                        ui.label(theme::muted(if spell.is_empty() { "Concentrating".to_string() } else { format!("Concentrating on {spell}") }).small());
                        if drop_button(ui) {
                            let _ = w.end_concentration(&id);
                        }
                    }
                }
                if !preparing && st.casting.is_none() {
                    if ui.button("✨ Cast a spell").on_hover_text("Pick a spell, put it on the map or click who it is cast at; the app rolls it and everyone sees it go off").clicked() {
                        st.casting = Some(crate::ui::casting::Casting::new(w, &id));
                        st.tool = Tool::Select;
                        st.cast_note = None;
                    }
                    // what its last spell did
                    if let Some((_, text, error)) = st.cast_note.as_ref().filter(|(by, ..)| *by == id) {
                        ui.label(egui::RichText::new(text).small().color(if *error { theme::BAD } else { theme::GOOD }));
                    }
                    if let Some((d, way)) = crate::ui::deeds::rows(ui, w, &mut est.deeds, &id) {
                        let view = st.cache.as_ref().map(|c| c.3.clone()).unwrap_or_default();
                        st.casting = Some(crate::ui::casting::Casting::for_act(w, &view, &id, &d, way));
                        st.tool = Tool::Select;
                        st.cast_note = None;
                    }
                }
                if let Some(s) = w.campaign.encounter.find(&id).filter(|c| !c.is_dead()).and_then(|c| crate::ui::encounter::death_saves(w, c)) {
                    ui.colored_label(theme::BAD, s);
                    if w.campaign.settings.hide_death_saves {
                        ui.label(theme::muted("Only you see this. ☠ Dead tells the players.").small());
                    }
                }
                if let Some(pc) = w.pc_of(&id) {
                    crate::ui::death::chance_row(ui, w, &pc);
                }
                if let Some(c) = w.campaign.encounter.find_mut(&id) {
                    let (l, h) = token_health(c, &mut est.amount, &conditions, ui);
                    log = l;
                    hurt = h;
                    ui.add_space(4.0);
                    token_picker(st, c, current, &all_tokens, ui);
                    ui.add_space(4.0);
                    ui.checkbox(&mut c.visible, "Players can see it");
                    ui.horizontal(|ui| {
                        ui.label("Light");
                        ui.add(egui::DragValue::new(&mut c.light).range(0..=120).suffix(" ft"));
                        if ui.button("torch").clicked() {
                            c.light = 20;
                        }
                        if ui.button("none").clicked() {
                            c.light = 0;
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.label("Darkvision");
                        ui.add(egui::DragValue::new(&mut c.darkvision).range(0..=300).suffix(" ft"));
                    });
                    ui.horizontal(|ui| {
                        if c.pos.is_some() && ui.button("Take off the map").clicked() {
                            c.pos = None;
                        }
                        if !matches!(c.kind, CombatantKind::Pc { .. }) && ui.button("Remove").clicked() {
                            remove = Some(id.clone());
                        }
                    });
                }
                if let Some(text) = log {
                    w.campaign.log(text);
                }
                // the optional rules: a save after massive damage, and who flanks it
                w.check_massive_damage(&id, hurt);
                if let Some(n) = w.check_concentration(&id, hurt) {
                    w.campaign.log(format!("{}{n}", w.campaign.encounter.find(&id).map(|c| c.name.clone()).unwrap_or_default()));
                }
                crate::ui::encounter::shock_row(ui, w, &id);
                if let Some(f) = w.flanking().cloned() {
                    let by = w.flanked_by(&id);
                    if !by.is_empty() {
                        ui.label(egui::RichText::new(format!("⚔ Flanked by {}", by.join(" and "))).color(theme::ORANGE)).on_hover_text(format!("{} ({}): they have {}", f.name, f.page, f.gives));
                    }
                }
            } else if !w.campaign.encounter.combatants.is_empty() {
                ui.label(theme::muted("Click a token or a name to set its hit points, mark it dead or give it a condition.").small());
            }
            if let Some(id) = remove {
                w.campaign.encounter.remove(&id);
                est.selected = None;
            }

            let picture = w.picture_file(&w.campaign.map.image);
            map_settings(st, &mut w.campaign.map, picture.as_deref(), ui);
            ui.horizontal(|ui| {
                ui.label("Tokens");
                let style = &mut w.campaign.settings.token_style;
                egui::ComboBox::from_id_salt("token_style").selected_text(style.label()).truncate().show_ui(ui, |ui| {
                    for s in TokenStyle::ALL {
                        ui.selectable_value(style, s, s.label());
                    }
                })
                .response
                .on_hover_text("How creatures and characters look on every map of this campaign, for you and the players. One without a picture of that kind uses the other kind, or a drawn figure.");
            });

            let mut models = w.campaign.settings.model_tokens;
            if ui.checkbox(&mut models, "3D tokens").on_hover_text("A character or creature with a painted 3D model stands on the map as that miniature, for you and the players. Off: its picture or drawn figure").changed() {
                w.campaign.settings.model_tokens = models;
                w.touch();
            }
            let mut play = !st.anim.no_spells;
            if ui.checkbox(&mut play, "Show spells going off").on_hover_text("Spells are animated on this screen. The players choose for themselves in their app's Settings").changed() {
                st.anim.no_spells = !play;
            }

            // sound for this map: dropped files go in the campaign's audio folder
            theme::section(ui, "Sound");
            let sounds = crate::ui::sounds::dropped(ui.ctx());
            if !sounds.is_empty() {
                match w.save_dir.clone() {
                    Some(dir) => {
                        if let Err(e) = crate::ui::sounds::add_dropped(&sounds, &dir, dnd_core::audio::AUDIO_FOLDER, &mut w.campaign.map.audio) {
                            st.book_note = e;
                        }
                    }
                    None => st.book_note = "Give the campaign a name first: its sound is kept in its folder.".into(),
                }
            }
            let save_dir = w.save_dir.clone();
            crate::ui::sounds::track_list(ui, "map_audio", &mut w.campaign.map.audio, save_dir.as_deref(), audio, " to this map");

            // a copy of this map, ready-made in a book
            theme::section(ui, "Save to a book");
            ui.label(theme::muted("A copy of this map and its picture in a book's maps folder, for any campaign's 'From a book' list. Creatures and what the party saw stay here.").small());
            ui.horizontal(|ui| {
                let shown = books.iter().find(|(n, _)| *n == st.to_book).map(|(n, _)| n.clone()).unwrap_or_else(|| books[0].0.clone());
                // the Save button goes after it
                let room = (ui.available_width() - 90.0).max(60.0);
                theme::short_combo(ui, "map_to_book", shown, room, |ui| {
                    for (i, (name, _)) in books.iter().enumerate() {
                        ui.selectable_value(&mut st.to_book, if i == 0 { String::new() } else { name.clone() }, name);
                    }
                });
                if ui.button("💾 Save").clicked() {
                    let (book, dir) = books.iter().find(|(n, _)| *n == st.to_book).unwrap_or(&books[0]);
                    match save_to_book(&w.campaign.map, picture.as_deref(), dir) {
                        Ok(file) => {
                            st.book_note = format!("Saved in {book} as maps/{file}.");
                            w.reload_content();
                        }
                        Err(e) => st.book_note = e,
                    }
                }
            });
            if !st.book_note.is_empty() {
                ui.label(theme::muted(&st.book_note).small());
            }
        });
    });
}

/// To end what someone concentrates on: a caster may stop at any time.
pub fn drop_button(ui: &mut egui::Ui) -> bool {
    ui.button("Drop concentration").on_hover_text("Its caster stops concentrating and the spell ends. Allowed at any time, also when it isn't their turn").clicked()
}

/// The spells going on: those that stay on the map, with whose, how long, and
/// to move or end them; then whatever else someone concentrates on.
fn lasting_section(st: &mut MapViewState, w: &mut World, ui: &mut egui::Ui) {
    let mut held = w.concentrating();
    held.retain(|(id, ..)| !w.campaign.map.lasting.iter().any(|l| l.concentration && l.by == *id));
    if held.is_empty() && w.campaign.map.lasting.is_empty() {
        return;
    }
    theme::section(ui, "Spells in effect");
    let shown = st.cache.as_ref().map(|c| c.3.lasting.clone()).unwrap_or_default();
    let mut end: Option<u64> = None;
    let mut lose: Option<String> = None;
    for l in &w.campaign.map.lasting {
        let who = w.campaign.encounter.find(&l.by).map(|c| c.name.clone()).unwrap_or_else(|| "caster gone".into());
        let mut facts = vec![who];
        facts.push(match l.rounds_left {
            Some(n) => dnd_core::spellfx::time_left(n),
            None => "until ended".into(),
        });
        if l.concentration {
            facts.push("concentration".into());
        }
        ui.label(egui::RichText::new(&l.name).strong());
        ui.label(theme::muted(facts.join(" · ")).small());
        ui.horizontal(|ui| {
            let moving = st.moving_spell == Some(l.id);
            if shown.iter().any(|v| v.id == l.id && v.moves) && theme::chip(ui, moving, if moving { "click the map" } else { "Move" }).on_hover_text(if l.follows { "Then click the map to turn it that way" } else { "Then click where it goes" }).clicked() {
                st.moving_spell = (!moving).then_some(l.id);
                st.tool = Tool::Select;
            }
            if l.concentration {
                if drop_button(ui) {
                    end = Some(l.id);
                }
            } else if ui.button("End").on_hover_text("Take it off the map").clicked() {
                end = Some(l.id);
            }
        });
    }
    for (id, who, spell) in &held {
        ui.label(egui::RichText::new(if spell.is_empty() { "A spell" } else { spell.as_str() }).strong());
        ui.label(theme::muted(format!("{who} · concentration")).small());
        if ui.push_id(id, drop_button).inner {
            lose = Some(id.clone());
        }
    }
    if let Some(id) = end {
        let _ = w.end_spell(id, None);
    }
    if let Some(id) = lose {
        let _ = w.end_concentration(&id);
    }
    ui.add_space(4.0);
}

/// The spell the selected token is casting.
fn cast_section(st: &mut MapViewState, w: &mut World, ui: &mut egui::Ui) {
    use crate::ui::casting::{panel, Ask};
    // what it did reaches the table's feed; say it here as well (with Manual,
    // once the DM has typed in its dice)
    if let Some(out) = crate::manual::finished("cast") {
        let by = st.casting.as_ref().map(|c| c.by.clone()).unwrap_or_default();
        match out {
            Ok(text) => {
                st.cast_note = Some((by, text, false));
                st.casting = None;
            }
            Err(e) => st.cast_note = Some((by, e, true)),
        }
    }
    let Some(casting) = &mut st.casting else { return };
    let by = casting.by.clone();
    theme::section(ui, &format!("{} {}", w.campaign.encounter.find(&by).map(|c| c.name.as_str()).unwrap_or_default(), casting.verb()));
    let view = st.cache.as_ref().map(|c| c.3.clone()).unwrap_or_default();
    let ask = theme::card().show(ui, |ui| panel(casting, w, &view, ui)).inner;
    if let Some((_, text, true)) = &st.cast_note {
        ui.label(egui::RichText::new(text).small().color(theme::BAD));
    }
    match ask {
        Ask::Nothing => {}
        Ask::Close => st.casting = None,
        Ask::Cast => {
            let caster = w.campaign.encounter.find(&by).map(|c| c.name.clone()).unwrap_or_default();
            let spell = casting.spell(w).map(|s| s.name).unwrap_or_default();
            let (mut c, v) = (casting.clone(), view.clone());
            crate::manual::start(w, "cast", format!("{caster} {} {spell}", casting.verb()), move |w| c.cast(w, &v));
            if let Some(out) = crate::manual::finished("cast") {
                match out {
                    Ok(text) => {
                        st.cast_note = Some((by, text, false));
                        st.casting = None;
                    }
                    Err(e) => st.cast_note = Some((by, e, true)),
                }
            }
        }
    }
    ui.add_space(4.0);
}

fn undo(st: &mut MapViewState, map: &mut MapState) {
    if let Some(mut m) = st.undo.pop() {
        // a spell cast since then isn't part of the drawing
        m.lasting = map.lasting.clone();
        st.redo.push(std::mem::replace(map, m));
    }
}

fn brush_cells(cx: i32, cy: i32, size: i32) -> Vec<(i32, i32)> {
    let lo = -(size - 1) / 2;
    let hi = size / 2;
    (lo..=hi).flat_map(|dy| (lo..=hi).map(move |dx| (cx + dx, cy + dy))).collect()
}

fn canvas(app: &mut DmApp, w: &mut World, ui: &mut egui::Ui, status: &mut Option<(String, bool)>) {
    let highlight_area: Vec<(i32, i32)> = if app.map.editing.is_none() { area_cells(&app.encounter, w).into_iter().map(|p| (p.x, p.y)).collect() } else { Vec::new() };
    let st = &mut app.map;
    let selected = &mut app.encounter.selected;
    let (resp, painter) = ui.allocate_painter(ui.available_size(), egui::Sense::click_and_drag());
    let rect = resp.rect;
    let time = ui.input(|i| i.time);

    // the picture, rebuilt only when something changed
    let key = w.revision;
    let fresh = st.cache.as_ref().map(|(k, pv, ed, _)| *k == key && *pv == st.player_view && ed == &st.editing).unwrap_or(false);
    if !fresh {
        let view = w.map_view(if st.player_view { &Viewer::Party } else { &Viewer::Dm });
        st.cache = Some((key, st.player_view, st.editing.clone(), view));
    }
    let view = st.cache.as_ref().map(|c| c.3.clone()).unwrap_or_default();
    st.cam.fit_once(rect, view.width, view.height, dnd_mapview::key_of(&view.id) ^ ((view.width as u64) << 32 | view.height as u64));
    st.cam.zoom_input(ui, &resp);
    if resp.dragged_by(egui::PointerButton::Secondary) || resp.dragged_by(egui::PointerButton::Middle) {
        st.cam.pan(resp.drag_delta());
    }
    let cam = st.cam;
    let pointer = resp.interact_pointer_pos().or(resp.hover_pos());
    let at = pointer.map(|p| cam.to_map(rect, p));
    let cell_at = at.map(|(x, y)| (x.floor() as i32, y.floor() as i32));
    st.hover = cell_at.filter(|_| resp.hovered());
    let rules = w.library.rules.clone();
    let token_at = |w: &World, c: (i32, i32)| {
        w.campaign.encounter.combatants.iter().rev().find(|t| t.pos.map(|p| grid::footprint(p, rules.size_squares(&t.size)).contains(&Pos::new(c.0, c.1))).unwrap_or(false)).map(|t| t.id.clone())
    };
    let primary_down = resp.drag_started_by(egui::PointerButton::Primary);
    let primary_drag = resp.dragged_by(egui::PointerButton::Primary);
    let primary_up = resp.drag_stopped_by(egui::PointerButton::Primary);
    let mut preview: Vec<(i32, i32)> = Vec::new();
    let mut preview_line: Option<[(f32, f32); 2]> = None;

    if ui.input(|i| i.modifiers.command && i.key_pressed(egui::Key::Z)) {
        undo(st, &mut w.campaign.map);
    }

    // a spell being cast takes the clicks: where it goes, or at whom
    let cast_spell = st.casting.as_ref().filter(|_| st.tool == Tool::Select && st.editing.is_none()).and_then(|c| c.spell(w));
    if let (Some(c), Some(_), Some((fx, fy))) = (&mut st.casting, &cast_spell, at) {
        if let Some(a) = &mut c.aiming {
            if resp.clicked() || primary_drag {
                a.point(&view, fx, fy);
            }
        } else if resp.clicked() {
            if let Some(t) = token_at(w, (fx.floor() as i32, fy.floor() as i32)) {
                match c.targets.iter().position(|x| *x == t) {
                    Some(i) => drop(c.targets.remove(i)),
                    None => c.targets.push(t),
                }
            }
        }
    }

    // a spell that stays is being moved: the next click is where to
    if st.tool != Tool::Select || cast_spell.is_some() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        st.moving_spell = None;
    }
    let moving = st.moving_spell;
    if let (Some(id), Some(to), true) = (moving, at, resp.clicked()) {
        st.moving_spell = None;
        if let Err(e) = w.move_spell(id, to, None) {
            *status = Some((e, true));
        }
    }

    if let (Some((fx, fy)), Some((cx, cy)), None, None) = (at, cell_at, &cast_spell, moving) {
        match st.tool {
            Tool::Select => {
                if primary_down {
                    if let Some(id) = token_at(w, (cx, cy)) {
                        let from = w.campaign.encounter.find(&id).and_then(|c| c.pos).unwrap_or_default();
                        *selected = Some(id.clone());
                        st.held = Some((id, (from.x as f32, from.y as f32), from));
                    }
                }
                if primary_drag {
                    if let Some((id, held, _)) = &mut st.held {
                        let side = w.campaign.encounter.find(id).map(|c| rules.size_squares(&c.size)).unwrap_or(1) as f32;
                        *held = (fx - side / 2.0, fy - side / 2.0);
                    }
                }
                if primary_up {
                    if let Some((id, held, _)) = st.held.take() {
                        let to = Pos::new(held.0.round() as i32, held.1.round() as i32);
                        if let Err(e) = w.move_token(&id, to, false, 0) {
                            *status = Some((e, true));
                        }
                    }
                }
                if resp.clicked() {
                    if let Some(i) = w.campaign.map.door_near(fx, fy, 0.3) {
                        let _ = w.toggle_door(i, true);
                    } else if let Some(i) = w.campaign.map.lights.iter().position(|l| (l.x - fx).abs() < 0.4 && (l.y - fy).abs() < 0.4) {
                        w.campaign.map.lights[i].on = !w.campaign.map.lights[i].on;
                    } else if let Some(id) = token_at(w, (cx, cy)) {
                        *selected = Some(id);
                    } else if let Some(id) = selected.clone() {
                        // put the selected token here
                        if w.campaign.map.in_bounds(cx, cy) {
                            let _ = w.move_token(&id, Pos::new(cx, cy), false, 0);
                        }
                    }
                }
                if resp.secondary_clicked() {
                    if let Some(i) = w.campaign.map.door_near(fx, fy, 0.3) {
                        let d = &mut w.campaign.map.walls[i];
                        d.locked = !d.locked;
                    } else if let Some(id) = token_at(w, (cx, cy)) {
                        if let Some(c) = w.campaign.encounter.find_mut(&id) {
                            c.visible = !c.visible;
                        }
                    } else if let Some(i) = w.campaign.map.props.iter().rposition(|p| (p.x - fx).abs() < 0.5 && (p.y - fy).abs() < 0.5) {
                        // a trap opens its window; anything else hides or shows
                        if let Some(open) = crate::ui::trap_window::TrapOpen::new(w, i) {
                            st.trap_open = Some(open);
                        } else {
                            let p = &mut w.campaign.map.props[i];
                            p.hidden = !p.hidden;
                        }
                    } else if let Some(m) = w.campaign.map.markers.iter_mut().find(|m| m.x == cx && m.y == cy) {
                        m.hidden = !m.hidden;
                    }
                }
            }
            Tool::Paint | Tool::Fog => {
                let cells = brush_cells(cx, cy, st.brush.max(1));
                if resp.hovered() {
                    preview = cells.clone();
                }
                if primary_down || resp.clicked() {
                    remember(st, &w.campaign.map);
                }
                if primary_down || primary_drag || resp.clicked() {
                    for (x, y) in cells {
                        if st.tool == Tool::Paint {
                            if w.campaign.map.in_bounds(x, y) && w.campaign.map.tile(x, y) != st.tile {
                                w.campaign.map.set_tile(x, y, st.tile);
                            }
                        } else if w.campaign.map.is_explored(x, y) == st.fog_hide {
                            w.campaign.map.set_explored(x, y, !st.fog_hide);
                        }
                    }
                }
            }
            Tool::Room => {
                if primary_down {
                    st.drag_from = Some((fx, fy));
                }
                if let Some((sx, sy)) = st.drag_from {
                    let (ax, ay) = (sx.floor() as i32, sy.floor() as i32);
                    for y in ay.min(cy)..=ay.max(cy) {
                        for x in ax.min(cx)..=ax.max(cx) {
                            preview.push((x, y));
                        }
                    }
                    if primary_up {
                        remember(st, &w.campaign.map);
                        for (x, y) in preview.drain(..) {
                            w.campaign.map.set_tile(x, y, st.tile);
                        }
                        st.drag_from = None;
                    }
                }
            }
            Tool::Wall => {
                let snap = |v: f32| (v * 2.0).round() / 2.0;
                if primary_down {
                    st.drag_from = Some((snap(fx), snap(fy)));
                }
                if let Some(from) = st.drag_from {
                    let to = (snap(fx), snap(fy));
                    preview_line = Some([from, to]);
                    if primary_up {
                        if from != to {
                            remember(st, &w.campaign.map);
                            w.campaign.map.walls.push(Wall { x1: from.0, y1: from.1, x2: to.0, y2: to.1, ..Default::default() });
                        }
                        st.drag_from = None;
                    }
                }
            }
            Tool::Door => {
                // the nearest edge between two squares
                let (rx, ry) = (fx.round(), fy.round());
                let seg = if (fx - rx).abs() < (fy - ry).abs() { [(rx, fy.floor()), (rx, fy.floor() + 1.0)] } else { [(fx.floor(), ry), (fx.floor() + 1.0, ry)] };
                preview_line = Some(seg);
                if resp.clicked() {
                    remember(st, &w.campaign.map);
                    let same = |d: &Wall| ((d.x1, d.y1), (d.x2, d.y2)) == (seg[0], seg[1]);
                    if w.campaign.map.walls.iter().any(same) {
                        w.campaign.map.walls.retain(|d| !same(d));
                    } else {
                        w.campaign.map.walls.push(Wall { x1: seg[0].0, y1: seg[0].1, x2: seg[1].0, y2: seg[1].1, kind: DOOR_KINDS[st.door_kind.min(2)].0, ..Default::default() });
                    }
                }
            }
            Tool::Light | Tool::Prop | Tool::Note | Tool::Start => {
                preview.push((cx, cy));
                if resp.clicked() && w.campaign.map.in_bounds(cx, cy) {
                    remember(st, &w.campaign.map);
                    let (mx, my) = (cx as f32 + 0.5, cy as f32 + 0.5);
                    let map = &mut w.campaign.map;
                    match st.tool {
                        Tool::Light => map.lights.push(Light { x: mx, y: my, bright: st.light_bright, dim: st.light_bright * 2, ..Default::default() }),
                        Tool::Prop => map.props.push(Prop { kind: st.prop.clone(), x: mx, y: my, rot: st.prop_rot, hidden: st.prop_hidden, trap: std::mem::take(&mut st.prop_trap), ..Default::default() }),
                        Tool::Note => {
                            map.markers.retain(|m| !(m.x == cx && m.y == cy));
                            if !st.note.trim().is_empty() {
                                map.markers.push(Marker { x: cx, y: cy, text: st.note.trim().to_string(), hidden: !st.note_public });
                            }
                        }
                        _ => map.start = Some(Pos::new(cx, cy)),
                    }
                }
            }
            Tool::Erase => {
                preview.push((cx, cy));
                if resp.clicked() {
                    remember(st, &w.campaign.map);
                    let map = &mut w.campaign.map;
                    let near = |x: f32, y: f32| (x - fx).abs() < 0.5 && (y - fy).abs() < 0.5;
                    if let Some(i) = map.props.iter().rposition(|p| near(p.x, p.y)) {
                        map.props.remove(i);
                    } else if let Some(i) = map.lights.iter().position(|l| near(l.x, l.y)) {
                        map.lights.remove(i);
                    } else if let Some(i) = map.markers.iter().position(|m| m.x == cx && m.y == cy) {
                        map.markers.remove(i);
                    } else if let Some(i) = map.wall_near(fx, fy, 0.3) {
                        map.walls.remove(i);
                    } else {
                        st.undo.pop();
                    }
                }
            }
        }
    }
    if !primary_drag && !primary_up && st.tool != Tool::Room && st.tool != Tool::Wall {
        st.drag_from = None;
    }

    // ---- draw
    let held = st.held.as_ref().map(|(id, at, _)| (id.as_str(), *at));
    let highlight: Vec<(i32, i32)> = if preview.is_empty() { highlight_area } else { preview };
    // the pictures on the map, and of the spells going off, loaded once each
    st.anim.take_spells(&view.effects, time);
    let art = crate::ui::table_map::load(ui.ctx(), w, &view, &mut st.anim, &mut st.pictures, &mut st.models);
    let opts = DrawOpts {
        token_pictures: Some(&art.tokens),
        token_models: Some(&art.models),
        spell_pictures: Some(&art.spells),
        grid: !st.no_grid && view.grid,
        selected: selected.as_deref(),
        held,
        highlight: &highlight,
        highlight_color: None,
        solid_fog: st.player_view,
        picture: art.map,
    };
    dnd_mapview::draw(&painter, rect, &cam, &view, &mut st.anim, time, &opts);
    if let (Some(c), Some(sp)) = (&mut st.casting, &cast_spell) {
        match &mut c.aiming {
            Some(a) => a.draw(&painter, rect, &cam, &view, sp, true),
            None => {
                for t in c.targets.iter().filter_map(|id| view.tokens.iter().find(|t| t.id == *id)) {
                    let half = t.size.max(1) as f32 / 2.0;
                    painter.circle_stroke(cam.to_screen(rect, t.x as f32 + half, t.y as f32 + half), cam.zoom * half * 1.08, egui::Stroke::new(3.0_f32, theme::ORANGE));
                }
            }
        }
    }
    if let Some([a, b]) = preview_line {
        painter.line_segment([cam.to_screen(rect, a.0, a.1), cam.to_screen(rect, b.0, b.1)], egui::Stroke::new(3.0_f32, theme::ORANGE));
    }
    // how far the token in hand has come
    if let (Some((_, at, from)), Some(p)) = (&st.held, pointer) {
        let to = Pos::new(at.0.round() as i32, at.1.round() as i32);
        let ft = grid::distance_ft(*from, to, w.campaign.settings.distance_rule, w.campaign.map.feet_per_square);
        let text = format!("{ft} ft");
        painter.text(p + egui::vec2(15.0, -17.0), egui::Align2::LEFT_BOTTOM, &text, egui::FontId::proportional(16.0), egui::Color32::BLACK);
        painter.text(p + egui::vec2(14.0, -18.0), egui::Align2::LEFT_BOTTOM, &text, egui::FontId::proportional(16.0), egui::Color32::WHITE);
    }
    // corner read-out
    if let Some((x, y)) = st.hover {
        let name = tile::ALL.iter().find(|(c, _)| *c == w.campaign.map.tile(x, y)).map(|t| t.1).unwrap_or("");
        let note = w.campaign.map.markers.iter().find(|m| m.x == x && m.y == y).map(|m| format!("  📌 {}", m.text)).unwrap_or_default();
        let text = format!("({x}, {y})  {name}{note}");
        let pos = rect.left_bottom() + egui::vec2(8.0, -6.0);
        painter.text(pos + egui::vec2(1.0, 1.0), egui::Align2::LEFT_BOTTOM, &text, egui::FontId::monospace(12.0), egui::Color32::BLACK);
        painter.text(pos, egui::Align2::LEFT_BOTTOM, &text, egui::FontId::monospace(12.0), egui::Color32::from_gray(220));
    }
    if st.player_view {
        painter.text(rect.center_top() + egui::vec2(0.0, 8.0), egui::Align2::CENTER_TOP, "PLAYERS' VIEW", egui::FontId::proportional(14.0), theme::ORANGE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_maps_settings_fit_the_sidebar() {
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let (mut st, mut map) = (MapViewState::default(), MapState::new("Old Cellar".to_string(), 120, 100));
        (map.fog, map.image, map.feet_per_square) = (FogMode::Vision, "pictures/cellar.jpg".into(), 100);
        let mut wide = 0.0;
        for _ in 0..3 {
            let _ = ctx.run(Default::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.scope(|ui| {
                        // 236 less the panel's own edges
                        ui.set_max_width(220.0);
                        map_settings(&mut st, &mut map, None, ui);
                        wide = ui.min_rect().width();
                    });
                });
            });
        }
        assert!(wide <= 220.5, "{wide}");
    }

    #[test]
    fn a_map_saved_to_a_book_is_a_book_map_with_its_picture() {
        let dir = std::env::temp_dir().join(format!("dnd_map_to_book_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let pic = dir.join("cellar.jpg");
        std::fs::write(&pic, b"jpg bytes").unwrap();
        let mut map = MapState::new("Old Cellar".to_string(), 10, 7);
        map.id = "old_cellar".into();
        map.chapter = "1. Below".into();
        map.image = "pictures/cellar.jpg".into();
        map.explored = vec!["seen".into()];
        map.parked.push(Combatant { id: "rat".into(), name: "Rat".into(), ..Default::default() });
        let book = dir.join("Moth Book");
        assert_eq!(save_to_book(&map, Some(&pic), &book).unwrap(), "old_cellar.toml");
        // saved again: a second map, the same picture used again
        assert_eq!(save_to_book(&map, Some(&pic), &book).unwrap(), "old_cellar_2.toml");
        let (maps, warnings) = dnd_core::book_maps::load_folder(&book.join("maps"), "Moth Book");
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(maps.len(), 2);
        let m = &maps[0];
        assert_eq!((m.map.name.as_str(), m.map.chapter.as_str(), m.map.width, m.map.height), ("Old Cellar", "1. Below", 10, 7));
        assert_eq!(m.map.image, "cellar.jpg");
        assert_eq!(m.image_path.as_deref(), Some(book.join("maps").join("cellar.jpg").as_path()));
        assert!(m.map.parked.is_empty() && m.map.explored.is_empty(), "creatures and what was seen stay in the campaign");
        assert_eq!(std::fs::read_dir(book.join("maps")).unwrap().count(), 3, "two maps, one picture");
        // a different picture of the same name doesn't write over it
        std::fs::write(&pic, b"other bytes").unwrap();
        save_to_book(&map, Some(&pic), &book).unwrap();
        assert!(book.join("maps").join("cellar_2.jpg").is_file());
        // no picture: a map of its own terrain
        let mut plain = map.clone();
        plain.image.clear();
        let file = save_to_book(&plain, None, &book).unwrap();
        assert!(!std::fs::read_to_string(book.join("maps").join(file)).unwrap().contains("image"));
        let _ = std::fs::remove_dir_all(dir);
    }
}
