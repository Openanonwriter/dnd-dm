//! The Table map: a second window with the map as the party sees it, for a
//! touch screen at the table (or lying flat as the table top). Players move
//! their characters and open doors on it by touch, by the same rules as on
//! their phones. Nothing of the DM's shows there, and nothing is rolled.

use crate::app::DmApp;
use crate::prefs::{TableMapPrefs, TableView};
use crate::ui::theme;
use dnd_core::grid::Pos;
use dnd_core::view::{MapView, TokenView, Viewer};
use dnd_core::World;
use dnd_mapview::{turned, Anim, Camera, DrawOpts};
use eframe::egui;
use std::collections::HashMap;

/// Seconds a refusal ("too far") stays on the screen.
const NOTE_SECONDS: f64 = 3.0;

#[derive(Default)]
pub struct TableMapState {
    pub open: bool,
    pub cam: Camera,
    pub anim: Anim,
    /// The ruler line is on the screen, to set the real size by.
    pub ruler: bool,
    /// Bring the window back beside the DM's own.
    pub fetch: bool,
    held: Option<(String, (f32, f32))>,
    note: Option<(String, f64)>,
    cache: Option<((u64, String, String), MapView)>,
    /// Where the window opened, kept while it is open.
    start: Option<[f32; 4]>,
    frames: u32,
    /// The frame the choices were last written down on.
    kept: u32,
    full: Option<bool>,
    /// The map the camera was last settled on.
    settled: Option<String>,
    /// Where the camera is on its way to, and what it follows.
    goal: Option<egui::Vec2>,
    turn: Option<(String, i32, i32)>,
    stood: HashMap<String, (i32, i32)>,
}

/// The pictures the map is drawn with, loaded.
pub struct Loaded {
    pub tokens: HashMap<String, egui::TextureId>,
    pub models: HashMap<String, egui::TextureId>,
    pub spells: HashMap<String, Option<dnd_mapview::spells::Picture>>,
    pub map: Option<egui::TextureId>,
}

/// Load what a view of the map is drawn with, each picture once.
pub fn load(ctx: &egui::Context, w: &World, view: &MapView, anim: &mut Anim, pictures: &mut crate::ui::tarot::Textures, models: &mut crate::ui::tokens3d::Models) -> Loaded {
    // the token pictures on the map
    let tokens = view
        .tokens
        .iter()
        .filter(|t| !t.picture.is_empty())
        .filter_map(|t| w.library.tokens.get(&t.picture).and_then(|tok| pictures.get(ctx, &tok.path)).map(|tex| (t.picture.clone(), tex.id())))
        .collect();
    // the pictures of the spells going off, each beside its spell's file
    let spells = anim
        .spell_pictures_wanted()
        .into_iter()
        .map(|id| {
            let file = w.library.spells.get(&id).filter(|s| !s.picture.is_empty()).and_then(|s| Some(w.library.source_of(dnd_core::Kind::Spell, &id)?.parent()?.join(&s.picture)));
            let tex = file.and_then(|f| pictures.get(ctx, &f));
            (id, tex.map(|t| (t.id(), t.size_vec2())))
        })
        .collect();
    // painted models, as pictures facing every way, made by `tokens3d`
    let mut painted = HashMap::new();
    for t in view.tokens.iter().filter(|t| !t.model.is_empty()) {
        if let Some(tex) = models.texture(ctx, &t.model, || w.facings_of_token(&t.id)) {
            painted.insert(t.model.clone(), tex);
        }
    }
    let map = w.picture_file(&view.picture).and_then(|p| pictures.get(ctx, &p)).map(|t| t.id());
    Loaded { tokens, models: painted, spells, map }
}

fn middle(t: &TokenView) -> egui::Vec2 {
    egui::vec2(t.x as f32, t.y as f32) + egui::Vec2::splat(t.size.max(1) as f32 / 2.0)
}

/// The middle of the characters on the map.
fn party_middle(view: &MapView) -> Option<egui::Vec2> {
    let pcs: Vec<egui::Vec2> = view.tokens.iter().filter(|t| t.kind == "pc").map(middle).collect();
    (!pcs.is_empty()).then(|| pcs.iter().fold(egui::Vec2::ZERO, |a, b| a + *b) / pcs.len() as f32)
}

/// The least the camera has to move for `at` to sit well inside the screen.
fn bring_in(cam: &Camera, rect: egui::Rect, at: egui::Vec2) -> egui::Vec2 {
    let room = rect.size() * 0.3 / cam.zoom;
    let off = at - cam.center;
    cam.center + off - off.clamp(-room, room)
}

impl TableMapState {
    /// Follow the action: whose turn it is, or outside a fight whoever moved.
    fn follow(&mut self, rect: egui::Rect, view: &MapView) {
        let stood: HashMap<String, (i32, i32)> = view.tokens.iter().filter(|t| t.kind == "pc").map(|t| (t.id.clone(), (t.x, t.y))).collect();
        let to = if view.encounter_active {
            let now = view.tokens.iter().find(|t| t.current);
            let key = now.map(|t| (t.id.clone(), t.x, t.y));
            let new = key.is_some() && key != self.turn;
            self.turn = key.or(self.turn.take());
            now.filter(|_| new)
        } else {
            self.turn = None;
            view.tokens.iter().find(|t| t.kind == "pc" && self.stood.get(&t.id).is_some_and(|p| *p != (t.x, t.y)))
        };
        if let Some(t) = to {
            self.goal = Some(bring_in(&self.cam, rect, middle(t)));
        }
        self.stood = stood;
    }
}

/// The map and the touches on it, filling `ui`.
pub fn map_ui(ui: &mut egui::Ui, w: &mut World, st: &mut TableMapState, prefs: &TableMapPrefs, pictures: &mut crate::ui::tarot::Textures, models: &mut crate::ui::tokens3d::Models) {
    let (screen, resp) = ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
    let (time, dt) = ui.input(|i| (i.time, i.stable_dt.min(0.1)));
    let q = prefs.turn % 4;
    let mid = screen.center();
    let rect = turned::canvas(screen, q);

    // as the whole party sees it, made again only when something changed
    let key = (w.revision, w.campaign.name.clone(), w.campaign.map.id.clone());
    if st.cache.as_ref().is_none_or(|(k, _)| *k != key) {
        st.cache = Some((key, w.map_view(&Viewer::Party)));
    }
    let view = st.cache.as_ref().map(|c| c.1.clone()).unwrap_or_default();

    // ---- where it looks
    let real = prefs.real_size.then(|| prefs.inch.clamp(20.0, 500.0) / ui.ctx().pixels_per_point());
    let map_key = format!("{}|{}x{}", view.id, view.width, view.height);
    if st.settled.as_ref() != Some(&map_key) && screen.width() > 10.0 {
        st.cam.fit(rect, view.width, view.height);
        if let (Some(_), Some(at)) = (real, party_middle(&view)) {
            st.cam.center = at;
        }
        (st.goal, st.turn, st.held) = (None, None, None);
        st.stood.clear();
        st.settled = Some(map_key);
    }
    if let Some(zoom) = real {
        st.cam.zoom = zoom;
    }
    let fingers = ui.input(|i| i.multi_touch());
    let two = fingers.is_some();
    if two {
        // a second finger: they are zooming, not moving anyone
        st.held = None;
    }
    if prefs.view != TableView::Still {
        let mut zoom = None;
        if let Some(t) = fingers {
            zoom = Some((t.center_pos, t.zoom_delta));
            if t.translation_delta != egui::Vec2::ZERO {
                st.cam.pan(turned::turn_vec(t.translation_delta, 4 - q));
                st.goal = None;
            }
        } else if let Some(p) = resp.hover_pos() {
            let f = ui.input(|i| (i.smooth_scroll_delta.y * 0.004).exp() * i.zoom_delta());
            zoom = Some((p, f));
        }
        if let (None, Some((p, f))) = (real, zoom.filter(|(_, f)| *f != 1.0)) {
            st.cam.zoom_about(rect, turned::back(p, mid, q), f);
            st.goal = None;
        }
    }
    let cam = st.cam;
    let map_at = |p: egui::Pos2| cam.to_map(rect, turned::back(p, mid, q));
    let on = |t: &TokenView, (x, y): (f32, f32)| x >= t.x as f32 && y >= t.y as f32 && x < (t.x + t.size as i32) as f32 && y < (t.y + t.size as i32) as f32;

    // ---- moving a character, or the map
    let mut said = None;
    if resp.drag_started() && !two && prefs.touch {
        // where the finger came down, not where it has got to
        let from = ui.input(|i| i.pointer.press_origin()).map(map_at);
        st.held = from.and_then(|at| view.tokens.iter().rev().find(|t| on(t, at) && w.table_moves(&t.id))).map(|t| (t.id.clone(), (t.x as f32, t.y as f32)));
        // someone else's character: say why it won't come along
        if let (None, Some(at)) = (&st.held, from) {
            if let Some(t) = view.tokens.iter().rev().find(|t| on(t, at) && t.kind == "pc") {
                said = w.table_walk(&t.id, Pos::new(t.x, t.y)).err();
            }
        }
    }
    let size_of = |id: &str| view.tokens.iter().find(|t| t.id == id).map(|t| t.size.max(1) as f32).unwrap_or(1.0);
    if resp.dragged() && !two {
        match (&mut st.held, resp.interact_pointer_pos()) {
            (Some((id, held)), Some(p)) => {
                let (x, y) = map_at(p);
                let half = size_of(id) / 2.0;
                *held = (x - half, y - half);
            }
            _ if prefs.view != TableView::Still => {
                st.cam.pan(turned::turn_vec(resp.drag_delta(), 4 - q));
                st.goal = None;
            }
            _ => {}
        }
    }
    if resp.drag_stopped() {
        if let Some((id, held)) = st.held.take() {
            let to = Pos::new(held.0.round() as i32, held.1.round() as i32);
            if view.tokens.iter().any(|t| t.id == id && (t.x, t.y) != (to.x, to.y)) {
                said = w.table_walk(&id, to).err();
            }
        }
    }
    if let (true, true, Some((x, y))) = (resp.clicked(), prefs.touch, resp.interact_pointer_pos().map(map_at)) {
        // only a door that shows: the rest of the map isn't given away
        let door = view.walls.iter().any(|w| w.is_door() && dnd_core::model::point_seg_distance((x, y), (w.x1, w.y1), (w.x2, w.y2)) < 0.45);
        if door {
            said = w.table_door(x, y).err();
        }
    }
    if let Some(s) = said {
        st.note = Some((s, time));
    }

    // ---- follow the action, gently
    if prefs.view == TableView::Follow && st.held.is_none() {
        st.follow(rect, &view);
    }
    if prefs.view != TableView::Follow {
        st.goal = None;
    }
    if let Some(goal) = st.goal {
        let left = goal - st.cam.center;
        st.cam.center += left * (1.0 - (-6.0 * dt).exp());
        if left.length() < 0.02 {
            st.goal = None;
        }
    }

    // ---- draw
    st.anim.take_spells(&view.effects, time);
    let art = load(ui.ctx(), w, &view, &mut st.anim, pictures, models);
    let cam = st.cam;
    let held = st.held.clone();
    let far = held.as_ref().and_then(|(id, at)| {
        let t = view.tokens.iter().find(|t| t.id == *id)?;
        let to = Pos::new(at.0.round() as i32, at.1.round() as i32);
        let ft = dnd_core::grid::distance_ft(Pos::new(t.x, t.y), to, w.campaign.settings.distance_rule, view.feet_per_square);
        Some((egui::pos2(at.0 + t.size as f32 / 2.0, at.1), format!("{ft} ft")))
    });
    st.note = st.note.take().filter(|(_, at)| time - at < NOTE_SECONDS);
    let note = st.note.as_ref().map(|(n, _)| n.clone());
    let anim = &mut st.anim;
    turned::painted(ui, screen, q, |p, rect| {
        let opts = DrawOpts {
            grid: view.grid,
            selected: None,
            held: held.as_ref().map(|(id, at)| (id.as_str(), *at)),
            highlight: &[],
            highlight_color: None,
            solid_fog: true,
            picture: art.map,
            token_pictures: Some(&art.tokens),
            token_models: Some(&art.models),
            spell_pictures: Some(&art.spells),
        };
        dnd_mapview::draw(p, rect, &cam, &view, anim, time, &opts);
        let words = |at: egui::Pos2, align: egui::Align2, text: &str, size: f32| {
            p.text(at + egui::vec2(1.5, 1.5), align, text, egui::FontId::proportional(size), egui::Color32::BLACK);
            p.text(at, align, text, egui::FontId::proportional(size), egui::Color32::WHITE);
        };
        if let Some((at, text)) = &far {
            words(cam.to_screen(rect, at.x, at.y) - egui::vec2(0.0, 10.0), egui::Align2::CENTER_BOTTOM, text, 24.0);
        }
        if let Some(n) = &note {
            words(rect.center_bottom() - egui::vec2(0.0, 24.0), egui::Align2::CENTER_BOTTOM, n, 24.0);
        }
    });
    if st.ruler {
        // six inches, to hold a ruler against
        let long = prefs.inch * 6.0 / ui.ctx().pixels_per_point();
        let (a, b) = (mid - egui::vec2(long / 2.0, 0.0), mid + egui::vec2(long / 2.0, 0.0));
        let p = ui.painter();
        p.rect_filled(egui::Rect::from_two_pos(a, b).expand2(egui::vec2(24.0, 56.0)), 8.0, egui::Color32::from_black_alpha(230));
        p.line_segment([a, b], egui::Stroke::new(2.0_f32, theme::ORANGE));
        for i in 0..=6 {
            let x = a.x + long * i as f32 / 6.0;
            p.line_segment([egui::pos2(x, a.y - 14.0), egui::pos2(x, a.y + 14.0)], egui::Stroke::new(2.0_f32, theme::ORANGE));
        }
        p.text(mid + egui::vec2(0.0, 36.0), egui::Align2::CENTER_CENTER, "This line should be 6 inches long", egui::FontId::proportional(16.0), egui::Color32::WHITE);
    }
}

/// The window, while it is open: drawn with every frame of the app.
pub fn window(app: &mut DmApp, ctx: &egui::Context) {
    // DND_DM_TABLE=1: drawn over the app's own window, for pictures (see `shot`)
    let pictured = std::env::var("DND_DM_TABLE").is_ok();
    if !app.table.open && !pictured {
        return;
    }
    let world = app.world.clone();
    if pictured || app.no_campaign {
        if pictured {
            let mut w = world.write().unwrap();
            egui::CentralPanel::default().frame(egui::Frame::new().fill(egui::Color32::BLACK)).show(ctx, |ui| map_ui(ui, &mut w, &mut app.table, &app.prefs.table_map, &mut app.map.pictures, &mut app.map.models));
        }
        return;
    }
    let kept = app.prefs.table_map.clone();
    let start = *app.table.start.get_or_insert(kept.place.unwrap_or([80.0, 80.0, 1100.0, 750.0]));
    let mut builder = egui::ViewportBuilder::default().with_title("Table map").with_inner_size([start[2], start[3]]).with_min_inner_size([320.0, 240.0]);
    if kept.place.is_some() {
        builder = builder.with_position([start[0], start[1]]);
    }
    let home = ctx.input(|i| i.viewport().outer_rect);
    let mut close = false;
    ctx.show_viewport_immediate(egui::ViewportId::from_hash_of("table_map"), builder, |ctx, _| {
        ctx.request_repaint_after(std::time::Duration::from_millis(33));
        let prefs = &mut app.prefs.table_map;
        let st = &mut app.table;
        st.frames = st.frames.saturating_add(1);
        if ctx.input(|i| i.key_pressed(egui::Key::F11)) {
            prefs.full_screen = !prefs.full_screen;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            prefs.full_screen = false;
        }
        if std::mem::take(&mut st.fetch) {
            prefs.full_screen = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(home.map(|r| r.min).unwrap_or_default() + egui::vec2(60.0, 60.0)));
            st.full = Some(false);
        }
        // full screen only once the window stands on its own screen, so it
        // fills that one and not the DM's
        if st.frames > 8 && st.full != Some(prefs.full_screen) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(prefs.full_screen));
            st.full = Some(prefs.full_screen);
        } else if st.frames > 8 && !prefs.full_screen {
            let (outer, inner, small, full) = ctx.input(|i| (i.viewport().outer_rect, i.viewport().inner_rect, i.viewport().minimized, i.viewport().fullscreen));
            if let (Some(o), Some(n), false, false) = (outer, inner, small == Some(true), full == Some(true)) {
                prefs.place = Some([o.min.x, o.min.y, n.width(), n.height()]);
            }
        }
        let mut w = world.write().unwrap();
        egui::CentralPanel::default().frame(egui::Frame::new().fill(egui::Color32::BLACK)).show(ctx, |ui| map_ui(ui, &mut w, st, prefs, &mut app.map.pictures, &mut app.map.models));
        close = ctx.input(|i| i.viewport().close_requested());
    });
    if close {
        app.table.shut();
    }
    // a window being dragged about isn't written down at every step
    let still = !ctx.input(|i| i.pointer.any_down());
    if (close || app.table.frames >= app.table.kept + 60 || kept.full_screen != app.prefs.table_map.full_screen) && still {
        app.table.kept = app.table.frames;
        app.table.keep(&app.prefs, &app.paths.root);
    }
}

impl TableMapState {
    /// The window is closed: next time it opens where it was.
    pub fn shut(&mut self) {
        let anim = std::mem::take(&mut self.anim);
        *self = TableMapState { anim, ..Default::default() };
    }

    /// Write the choices down, if they changed.
    fn keep(&self, prefs: &crate::prefs::Prefs, root: &std::path::Path) {
        if crate::prefs::Prefs::load(root) != *prefs {
            prefs.save(root);
        }
    }
}

/// The DM's side of it, on the Map screen: open it, and how it shows.
pub fn controls(ui: &mut egui::Ui, st: &mut TableMapState, prefs: &mut TableMapPrefs, players_move: bool) -> bool {
    let before = prefs.clone();
    theme::section(ui, "Table map");
    if ui.button(if st.open { "Close table map" } else { "Open table map" }).on_hover_text("The map as the party sees it, in a window of its own for a touch screen at the table").clicked() {
        if st.open {
            st.shut();
        } else {
            st.open = true;
        }
    }
    if !st.open {
        return false;
    }
    ui.checkbox(&mut prefs.full_screen, "Full screen").on_hover_text("Drag the window to the touch screen first. F11 there does the same, and Esc leaves it.");
    ui.checkbox(&mut prefs.touch, "Touch moves tokens").on_hover_text("Players drag their characters and tap doors, by the same rules as on their phones. Off: it only shows the map.");
    if prefs.touch && !players_move {
        ui.label(theme::muted("The campaign's setting for players moving tokens is off, so nobody moves here.").small());
    }
    for (v, name, hint) in [
        (TableView::Follow, "Follow the action", "Keep whoever's turn it is in view, or outside a fight whoever moved last"),
        (TableView::Free, "Leave it where it's put", "Only dragging and pinching move the view"),
        (TableView::Still, "Hold it still", "Nobody moves or zooms the view by touch"),
    ] {
        ui.radio_value(&mut prefs.view, v, name).on_hover_text(hint);
    }
    ui.horizontal(|ui| {
        if ui.button("⟳ Turn").on_hover_text("Turn the picture a quarter, for a screen that lies flat").clicked() {
            prefs.turn = (prefs.turn + 1) % 4;
        }
        if ui.button("Whole map").on_hover_text("Show the whole map").clicked() {
            st.settled = None;
        }
    });
    if ui.checkbox(&mut prefs.real_size, "Squares are 1 inch").on_hover_text("For miniatures on the screen").changed() {
        st.settled = None;
    }
    if prefs.real_size {
        ui.checkbox(&mut st.ruler, "Show the ruler line").on_hover_text("Hold a ruler to the line on the table map, and change the number until it is 6 inches long");
        if st.ruler {
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(&mut prefs.inch).range(20.0..=500.0).speed(0.2).max_decimals(1));
                ui.label(theme::muted("dots to an inch").small());
            });
        }
    } else {
        st.ruler = false;
    }
    if ui.button("Bring it to this screen").on_hover_text("If the window is somewhere you can't reach").clicked() {
        st.fetch = true;
    }
    *prefs != before
}

#[cfg(test)]
mod tests {
    use super::*;
    use dnd_core::model::*;
    use egui::{pos2, vec2, Event, PointerButton};

    fn world() -> World {
        let mut w = World::default();
        let mut m = MapState::new("Made-up hall", 10, 10);
        m.cells = vec![tile::FLOOR.to_string().repeat(10); 10];
        m.walls.push(Wall { x1: 4.0, y1: 4.0, x2: 5.0, y2: 4.0, kind: WallKind::Door, ..Default::default() });
        w.campaign.map = m;
        w.campaign.settings.players_move_tokens = true;
        w.campaign.characters.push(Character::new("ann", "Ann"));
        for (id, kind, x, y) in [("ann", CombatantKind::Pc { id: "ann".into() }, 4, 4), ("rat", CombatantKind::Creature { template: "rat".into() }, 7, 7)] {
            w.campaign.encounter.combatants.push(Combatant { id: id.into(), name: id.into(), kind, hp: 9, hp_max: 9, pos: Some(Pos::new(x, y)), visible: true, ..Default::default() });
        }
        w
    }

    struct Table {
        ctx: egui::Context,
        st: TableMapState,
        prefs: TableMapPrefs,
        pictures: crate::ui::tarot::Textures,
        models: crate::ui::tokens3d::Models,
        time: f64,
    }

    impl Table {
        fn new(prefs: TableMapPrefs) -> Self {
            Table { ctx: Default::default(), st: Default::default(), prefs, pictures: Default::default(), models: Default::default(), time: 0.0 }
        }

        fn frame(&mut self, w: &mut World, events: Vec<Event>) {
            self.time += 0.1;
            let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(pos2(0.0, 0.0), vec2(900.0, 600.0))), time: Some(self.time), events, ..Default::default() };
            let ctx = self.ctx.clone();
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| map_ui(ui, w, &mut self.st, &self.prefs, &mut self.pictures, &mut self.models));
            });
        }

        /// Where the middle of a square is on the screen.
        fn at(&self, x: f32, y: f32) -> egui::Pos2 {
            let screen = egui::Rect::from_min_size(pos2(0.0, 0.0), vec2(900.0, 600.0));
            let q = self.prefs.turn;
            turned::turn_pos(self.st.cam.to_screen(turned::canvas(screen, q), x, y), screen.center(), q)
        }

        fn drag(&mut self, w: &mut World, from: (f32, f32), to: (f32, f32)) {
            let (a, b) = (self.at(from.0, from.1), self.at(to.0, to.1));
            let button = |pos, pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Default::default() };
            self.frame(w, vec![Event::PointerMoved(a), button(a, true)]);
            for i in 1..=4 {
                self.frame(w, vec![Event::PointerMoved(a + (b - a) * i as f32 / 4.0)]);
            }
            self.frame(w, vec![button(b, false)]);
        }

        fn tap(&mut self, w: &mut World, at: (f32, f32)) {
            let p = self.at(at.0, at.1);
            let button = |pressed| Event::PointerButton { pos: p, button: PointerButton::Primary, pressed, modifiers: Default::default() };
            self.frame(w, vec![Event::PointerMoved(p), button(true)]);
            self.frame(w, vec![button(false)]);
        }
    }

    fn pos(w: &World, id: &str) -> (i32, i32) {
        w.campaign.encounter.find(id).and_then(|c| c.pos).map(|p| (p.x, p.y)).unwrap()
    }

    #[test]
    fn a_finger_moves_a_character_whichever_way_the_screen_is_turned() {
        for turn in 0..4 {
            let mut w = world();
            let mut t = Table::new(TableMapPrefs { turn, view: TableView::Still, ..Default::default() });
            t.frame(&mut w, vec![]);
            t.frame(&mut w, vec![]);
            t.drag(&mut w, (4.5, 4.5), (6.5, 5.5));
            assert_eq!(pos(&w, "ann"), (6, 5), "turned {turn}");
            // a creature stays put
            t.drag(&mut w, (7.5, 7.5), (8.5, 7.5));
            assert_eq!(pos(&w, "rat"), (7, 7));
            // a door across the room, then one beside her
            t.tap(&mut w, (4.5, 4.0));
            assert!(!w.campaign.map.walls[0].open && t.st.note.is_some());
            t.drag(&mut w, (6.5, 5.5), (4.5, 4.5));
            t.tap(&mut w, (4.5, 4.0));
            assert!(w.campaign.map.walls[0].open, "turned {turn}");
        }
    }

    #[test]
    fn it_only_shows_the_map_with_touch_off_and_waits_for_turns() {
        let mut w = world();
        let mut t = Table::new(TableMapPrefs { touch: false, view: TableView::Still, ..Default::default() });
        t.frame(&mut w, vec![]);
        t.frame(&mut w, vec![]);
        t.drag(&mut w, (4.5, 4.5), (6.5, 5.5));
        t.tap(&mut w, (4.5, 4.0));
        assert!(pos(&w, "ann") == (4, 4) && !w.campaign.map.walls[0].open);
        // the rat's turn: she waits, and is told so
        t.prefs.touch = true;
        w.campaign.encounter.active = true;
        w.campaign.encounter.turn = 1;
        t.drag(&mut w, (4.5, 4.5), (6.5, 5.5));
        assert_eq!(pos(&w, "ann"), (4, 4));
        assert_eq!(t.st.note.as_ref().map(|n| n.0.as_str()), Some("wait for your turn"));
    }

    #[test]
    fn squares_can_be_an_inch_and_the_view_follows_the_turn() {
        let mut w = world();
        let mut t = Table::new(TableMapPrefs { real_size: true, inch: 200.0, ..Default::default() });
        t.frame(&mut w, vec![]);
        assert_eq!(t.st.cam.zoom, 200.0);
        let before = t.st.cam.center;
        assert_eq!(before, vec2(4.5, 4.5), "on the party");
        w.campaign.encounter.active = true;
        w.campaign.encounter.turn = 1;
        w.touch();
        for _ in 0..40 {
            t.frame(&mut w, vec![]);
        }
        assert!(t.st.cam.center.x > before.x && t.st.cam.center.y > before.y, "towards the rat");
        // an unseen creature's turn doesn't move the view
        let mut w = world();
        w.campaign.encounter.find_mut("rat").unwrap().visible = false;
        w.campaign.encounter.active = true;
        w.campaign.encounter.turn = 1;
        let mut t = Table::new(TableMapPrefs { real_size: true, inch: 200.0, ..Default::default() });
        for _ in 0..10 {
            t.frame(&mut w, vec![]);
        }
        assert_eq!(t.st.cam.center, before);
    }
}
