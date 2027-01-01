//! A 3D model to look at from every side, and to paint. It is drawn into a
//! picture on the processor, so it looks the same on every computer and phone
//! and needs nothing of the graphics card.

use crate::look as theme;
use dnd_core::model::Model3d;
use dnd_core::paint::{path_for, Painted, Rgb, BARE};
use dnd_core::stl::Point;
use egui::{Color32, ColorImage, Pos2, Vec2};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::time::{Duration, Instant, SystemTime};

const NOTHING: u32 = u32::MAX;

/// Where it is looked at from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    /// How far it is turned, and how far above it the eye is (radians).
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: f32,
    /// How far it is moved aside, in widths of the picture.
    pub pan: Vec2,
}

impl Default for View {
    fn default() -> Self {
        Self { yaw: 0.45, pitch: 0.3, zoom: 1.0, pan: Vec2::ZERO }
    }
}

impl View {
    /// Zoom, keeping what is at `at` (from the middle, in widths) in place.
    fn zoom_at(&mut self, by: f32, at: Vec2) {
        let to = (self.zoom * by).clamp(0.5, 12.0);
        self.pan = at - (at - self.pan) * (to / self.zoom);
        self.zoom = to;
        if self.zoom <= 1.0 {
            self.pan = Vec2::ZERO;
        }
    }
}

/// A corner the way the DM set the model: stood up, then turned to the front.
fn stood(p: Point, tip: u8, turn: u8) -> Point {
    let mut p = p;
    for _ in 0..tip % 4 {
        p = [p[0], -p[2], p[1]];
    }
    for _ in 0..turn % 4 {
        p = [-p[1], p[0], p[2]];
    }
    p
}

/// The way from the model to the picture, and back.
struct Camera {
    mid: Point,
    tip: u8,
    turn: u8,
    yaw: (f32, f32),
    pitch: (f32, f32),
    scale: f32,
    middle: Pos2,
}

impl Camera {
    /// To (right, up, away from the eye).
    fn seen(&self, p: Point) -> Point {
        let p = stood(std::array::from_fn(|a| p[a] - self.mid[a]), self.tip, self.turn);
        let ((ys, yc), (ps, pc)) = (self.yaw, self.pitch);
        let (x, y) = (p[0] * yc - p[1] * ys, p[0] * ys + p[1] * yc);
        [x, p[2] * pc + y * ps, y * pc - p[2] * ps]
    }
    fn unseen(&self, s: Point) -> Point {
        let ((ys, yc), (ps, pc)) = (self.yaw, self.pitch);
        let y = s[1] * ps + s[2] * pc;
        let p = [s[0] * yc + y * ys, y * yc - s[0] * ys, s[1] * pc - s[2] * ps];
        let p = stood(stood(p, 0, 4 - self.turn % 4), 4 - self.tip % 4, 0);
        std::array::from_fn(|a| p[a] + self.mid[a])
    }
}

/// A model drawn without its colours: which triangle is where, and how lit.
/// Paint only changes the colours, so this stays while one paints.
pub struct Raster {
    side: usize,
    /// Dots a side for each pixel: 2 gives smooth edges.
    fine: usize,
    ids: Vec<u32>,
    depth: Vec<f32>,
    light: Vec<u8>,
    camera: Camera,
}

impl Raster {
    pub fn draw(model: &Painted, tip: u8, turn: u8, view: &View, side: usize, fine: usize) -> Self {
        let big = side * fine;
        let (lo, hi) = model.mesh.bounds();
        let across = (0..3).map(|a| (hi[a] - lo[a]).powi(2)).sum::<f32>().sqrt().max(1e-6);
        let half = big as f32 / 2.0;
        let camera = Camera {
            mid: std::array::from_fn(|a| (lo[a] + hi[a]) / 2.0),
            tip,
            turn,
            yaw: view.yaw.sin_cos(),
            pitch: view.pitch.sin_cos(),
            scale: big as f32 * 0.96 / across * view.zoom,
            middle: Pos2::new(half, half) + view.pan * big as f32,
        };
        Self::seen_by(model, camera, side, fine)
    }

    fn seen_by(model: &Painted, camera: Camera, side: usize, fine: usize) -> Self {
        let big = side * fine;
        let mut out = Self { side, fine, ids: vec![NOTHING; big * big], depth: vec![f32::MAX; big * big], light: vec![0; big * big], camera };
        for (i, t) in model.mesh.tris.iter().enumerate() {
            out.triangle(i as u32, t.map(|p| out.camera.seen(p)), big);
        }
        out
    }

    fn triangle(&mut self, id: u32, [a, b, c]: [Point; 3], big: usize) {
        let (u, v): (Point, Point) = (std::array::from_fn(|i| b[i] - a[i]), std::array::from_fn(|i| c[i] - a[i]));
        let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        if len <= 0.0 {
            return;
        }
        // not every file winds its triangles the right way round
        let n = n.map(|x| if n[2] > 0.0 { -x / len } else { x / len });
        let lit = (n[0] * -0.45 + n[1] * 0.65 - n[2] * 0.61).max(0.0);
        let shade = ((0.2 + 0.8 * lit) * 255.0) as u8;
        let (scale, m) = (self.camera.scale, self.camera.middle);
        let at = |p: Point| (m.x + p[0] * scale, m.y - p[1] * scale, p[2]);
        let (a, b, c) = (at(a), at(b), at(c));
        let area = (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
        if area.abs() < 1e-9 {
            return;
        }
        let cells = |lo: f32, hi: f32| (lo.floor().max(0.0) as usize)..(hi.ceil().clamp(0.0, big as f32) as usize);
        for y in cells(a.1.min(b.1).min(c.1), a.1.max(b.1).max(c.1)) {
            let py = y as f32 + 0.5;
            for x in cells(a.0.min(b.0).min(c.0), a.0.max(b.0).max(c.0)) {
                let px = x as f32 + 0.5;
                let wb = ((px - a.0) * (c.1 - a.1) - (py - a.1) * (c.0 - a.0)) / area;
                let wc = ((b.0 - a.0) * (py - a.1) - (b.1 - a.1) * (px - a.0)) / area;
                // a hair over the edge, so no gaps show between triangles
                if wb < -1e-4 || wc < -1e-4 || wb + wc > 1.0002 {
                    continue;
                }
                let z = a.2 + wb * (b.2 - a.2) + wc * (c.2 - a.2);
                let i = y * big + x;
                if z < self.depth[i] {
                    (self.depth[i], self.light[i], self.ids[i]) = (z, shade, id);
                }
            }
        }
    }

    /// With the colours on, see-through around it.
    pub fn colored(&self, colors: &[Rgb]) -> ColorImage {
        let (side, fine, big) = (self.side, self.fine, self.side * self.fine);
        let all = (fine * fine) as u32;
        let mut out = ColorImage::new([side, side], Color32::TRANSPARENT);
        for y in 0..side {
            for x in 0..side {
                let (mut sum, mut n) = ([0u32; 3], 0u32);
                for k in 0..fine * fine {
                    let i = (y * fine + k / fine) * big + x * fine + k % fine;
                    if let Some(c) = colors.get(self.ids[i] as usize) {
                        n += 1;
                        for a in 0..3 {
                            sum[a] += u32::from(c[a]) * u32::from(self.light[i]) / 255;
                        }
                    }
                }
                if n > 0 {
                    out[(x, y)] = Color32::from_rgba_unmultiplied((sum[0] / n) as u8, (sum[1] / n) as u8, (sum[2] / n) as u8, (n * 255 / all) as u8);
                }
            }
        }
        out
    }

    /// The triangle at a place in the picture (in widths from its top left),
    /// and where on the model that is.
    pub fn hit(&self, at: Vec2) -> Option<(u32, Point)> {
        let big = (self.side * self.fine) as f32;
        let p = at * big;
        if !(0.0..big).contains(&p.x) || !(0.0..big).contains(&p.y) {
            return None;
        }
        let i = p.y as usize * self.side * self.fine + p.x as usize;
        let c = &self.camera;
        (self.ids[i] != NOTHING).then(|| (self.ids[i], c.unseen([(p.x - c.middle.x) / c.scale, (c.middle.y - p.y) / c.scale, self.depth[i]])))
    }
}

/// A painted model as a picture, `side` pixels each way.
pub fn picture(model: &Painted, tip: u8, turn: u8, view: &View, side: usize) -> ColorImage {
    Raster::draw(model, tip, turn, view, side, 2).colored(&model.colors)
}

/// Where a facing picture's base is: its middle this far down the picture.
pub const FEET: f32 = 0.72;
/// How wide the base is in a facing picture, at most (in pictures across). A
/// model too tall for that is drawn smaller.
pub const BASE: f32 = 0.5;
/// How far above the map the eye is (radians): at a slant, so the whole
/// figure shows and not only the top of its head.
const SLANT: f32 = 0.75;

/// A painted model as a token: one picture for each way it faces (east
/// first, then a step clockwise each), `cell` pixels each, in a square of
/// `FACINGS_ACROSS` a side. Every picture has the middle of the base at the
/// same place (`FEET`) and the same size, so it can turn without moving.
pub fn facings(model: &Painted, tip: u8, turn: u8, cell: usize) -> ColorImage {
    use dnd_core::paint::{FACINGS, FACINGS_ACROSS};
    let fine = 2;
    let big = (cell * fine) as f32;
    let corners: Vec<Point> = model.mesh.tris.iter().flatten().map(|p| stood(*p, tip, turn)).collect();
    let mut lo: Point = [f32::MAX; 3];
    let mut hi: Point = [f32::MIN; 3];
    for p in &corners {
        for a in 0..3 {
            lo[a] = lo[a].min(p[a]);
            hi[a] = hi[a].max(p[a]);
        }
    }
    let foot: Point = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, lo[2]];
    let round = corners.iter().map(|p| ((p[0] - foot[0]).powi(2) + (p[1] - foot[1]).powi(2)).sqrt()).fold(1e-6, f32::max);
    let tall = (hi[2] - lo[2]).max(0.0);
    let (ps, pc) = SLANT.sin_cos();
    // the base as wide as it may be, unless the front of it or the top of
    // the figure would then go out of the picture
    let scale = (BASE * 0.5 * big / round).min((1.0 - FEET) * 0.95 * big / (round * ps)).min(FEET * 0.97 * big / (tall * pc + round * ps));
    // the foot as it is in the file, before it is stood up
    let mid = stood(stood(foot, 0, 4 - turn % 4), 4 - tip % 4, 0);
    let mut out = ColorImage::new([cell * FACINGS_ACROSS; 2], Color32::TRANSPARENT);
    for i in 0..FACINGS {
        let facing = i as f32 * std::f32::consts::TAU / FACINGS as f32;
        // its front (toward the eye unturned) the way it faces on the map
        let camera = Camera { mid, tip, turn, yaw: (std::f32::consts::FRAC_PI_2 - facing).sin_cos(), pitch: (ps, pc), scale, middle: Pos2::new(big / 2.0, FEET * big) };
        let one = Raster::seen_by(model, camera, cell, fine).colored(&model.colors);
        let (x0, y0) = (i % FACINGS_ACROSS * cell, i / FACINGS_ACROSS * cell);
        for y in 0..cell {
            for x in 0..cell {
                out[(x0 + x, y0 + y)] = one[(x, y)];
            }
        }
    }
    out
}

/// Which facing picture to show for a token facing `angle` (radians, 0 =
/// east, clockwise on the map).
pub fn facing_index(angle: f32) -> usize {
    use dnd_core::paint::FACINGS;
    let step = std::f32::consts::TAU / FACINGS as f32;
    (angle.rem_euclid(std::f32::consts::TAU) / step).round() as usize % FACINGS
}

/// Colours miniatures are painted in.
const PAINTS: [(&str, Rgb); 24] = [
    ("Bare", BARE),
    ("White", [240, 238, 232]),
    ("Grey", [128, 130, 134]),
    ("Black", [38, 38, 44]),
    ("Steel", [158, 168, 182]),
    ("Gold", [214, 168, 62]),
    ("Copper", [184, 110, 66]),
    ("Bone", [222, 206, 166]),
    ("Light skin", [236, 192, 160]),
    ("Tan skin", [198, 142, 102]),
    ("Dark skin", [116, 74, 52]),
    ("Goblin green", [112, 148, 66]),
    ("Blonde", [222, 186, 98]),
    ("Leather", [134, 86, 48]),
    ("Dark wood", [86, 58, 40]),
    ("Sand", [196, 170, 122]),
    ("Red", [172, 36, 40]),
    ("Orange", [222, 120, 38]),
    ("Yellow", [236, 202, 60]),
    ("Grass", [74, 122, 52]),
    ("Teal", [38, 130, 130]),
    ("Blue", [44, 84, 164]),
    ("Purple", [104, 58, 140]),
    ("Pink", [214, 120, 152]),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Tool {
    #[default]
    Brush,
    Fill,
    Pick,
}

/// The pointer held down on the model.
struct Stroke {
    last: Vec2,
    /// False when it began beside the model: it turns it.
    paints: bool,
    /// The colours from before, to go back to.
    was: HashMap<u32, Rgb>,
}

enum State {
    Reading(Receiver<Result<Painted, String>>),
    Ready(Box<Painted>),
    Failed(String),
}

/// What the picture was drawn of: the view, how it stands, its size, and how fine.
type Drawn = (View, u8, u8, usize, usize);

/// The model on the screen: which file, what was drawn of it last, and the paint.
#[derive(Default)]
pub struct Viewer {
    open: Option<(PathBuf, State)>,
    view: View,
    raster: Option<(Drawn, Raster)>,
    texture: Option<egui::TextureHandle>,
    /// The colours changed since the texture was made.
    stale: bool,
    pub painting: bool,
    tool: Tool,
    color: Option<Rgb>,
    /// The brush's size, as a part of the model's.
    brush: Option<f32>,
    /// How sharp an edge stops a fill, in degrees.
    edge: Option<f32>,
    stroke: Option<Stroke>,
    undo: Vec<HashMap<u32, Rgb>>,
    /// Painted, and not saved since.
    unsaved: Option<Instant>,
    /// The paint file as it was read or written last: someone else may change it.
    file: Option<SystemTime>,
    looked: Option<Instant>,
    problem: String,
}

impl Drop for Viewer {
    fn drop(&mut self) {
        self.save();
    }
}

fn changed_at(stl: &Path) -> Option<SystemTime> {
    std::fs::metadata(path_for(stl)).and_then(|m| m.modified()).ok()
}

impl Viewer {
    /// Save what was painted, if anything was.
    pub fn save(&mut self) {
        if self.unsaved.is_none() {
            return;
        }
        if let Some((stl, State::Ready(m))) = &self.open {
            match m.save(stl) {
                Ok(()) => {
                    self.unsaved = None;
                    self.problem.clear();
                    self.file = changed_at(stl);
                }
                Err(e) => {
                    self.unsaved = Some(Instant::now()); // try again in a while
                    self.problem = e;
                }
            }
        }
    }

    fn read(&mut self, ctx: &egui::Context, path: &Path) {
        self.save();
        let (tx, rx) = channel();
        let (from, ctx) = (path.to_path_buf(), ctx.clone());
        // a big one takes a moment: the app goes on meanwhile
        std::thread::spawn(move || {
            let _ = tx.send(Painted::open(&from));
            ctx.request_repaint();
        });
        if self.open.as_ref().is_none_or(|(p, _)| p != path) {
            self.view = View::default();
        }
        self.open = Some((path.to_path_buf(), State::Reading(rx)));
        (self.raster, self.stroke, self.file, self.unsaved) = (None, None, changed_at(path), None);
        self.undo.clear();
        self.problem.clear();
    }

    /// The model in `path`, to turn by dragging and to paint, with buttons to
    /// stand it up and take it away. True when the DM changed `model`.
    pub fn show(&mut self, ui: &mut egui::Ui, path: Option<&Path>, model: &mut Model3d) -> bool {
        let Some(path) = path else { return false };
        if self.open.as_ref().is_none_or(|(p, _)| p != path) {
            self.read(ui.ctx(), path);
        } else if self.unsaved.is_none() && self.stroke.is_none() && self.looked.is_none_or(|t| t.elapsed() > Duration::from_secs(1)) {
            // painted by something else meanwhile: show that
            self.looked = Some(Instant::now());
            if changed_at(path) != self.file {
                self.read(ui.ctx(), path);
            }
        }
        if self.unsaved.is_some_and(|t| t.elapsed() > Duration::from_millis(1500)) && self.stroke.is_none() {
            self.save();
        }
        if self.unsaved.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(500));
        }
        if let Some((_, state @ State::Reading(_))) = &mut self.open {
            let got = match state {
                State::Reading(rx) => rx.try_recv(),
                _ => Err(TryRecvError::Empty),
            };
            match got {
                Ok(Ok(m)) => *state = State::Ready(Box::new(m)),
                Ok(Err(e)) => *state = State::Failed(e),
                Err(TryRecvError::Disconnected) => *state = State::Failed("that model can't be shown".into()),
                Err(TryRecvError::Empty) => {}
            }
        }
        let before = model.clone();
        let ready = match &self.open {
            Some((_, State::Reading(_))) => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Reading the model…");
                });
                false
            }
            Some((_, State::Failed(e))) => {
                ui.colored_label(theme::ORANGE, e.as_str());
                false
            }
            _ => true,
        };
        if ready {
            if self.painting {
                self.tools(ui);
            }
            self.canvas(ui, model);
        }
        if !self.problem.is_empty() {
            ui.colored_label(theme::ORANGE, &self.problem);
        }
        ui.horizontal_wrapped(|ui| {
            if ready {
                let text = if self.painting { "✔ Done painting" } else { "✏ Paint" };
                if ui.button(text).clicked() {
                    self.painting = !self.painting;
                }
                for (label, by) in [("−", 0.8), ("+", 1.25)] {
                    if ui.button(label).clicked() {
                        self.view.zoom_at(by, Vec2::ZERO);
                    }
                }
                if !self.painting {
                    if ui.button("Tip over").on_hover_text("For a model lying on its back: click until it stands").clicked() {
                        model.tip = (model.tip + 1) % 4;
                    }
                    if ui.button("Turn the front").on_hover_text("A quarter turn, so its front is where it should be").clicked() {
                        model.turn = (model.turn + 1) % 4;
                    }
                }
            }
            if !self.painting && ui.button("Remove model").on_hover_text("The file stays in its folder, with its paint").clicked() {
                *model = Model3d::default();
            }
        });
        *model != before
    }

    fn tools(&mut self, ui: &mut egui::Ui) {
        let color = self.color.unwrap_or(PAINTS[16].1);
        ui.horizontal_wrapped(|ui| {
            for (t, label, about) in [
                (Tool::Brush, "Brush", "Paint by dragging over the model"),
                (Tool::Fill, "Fill", "Click to paint a whole area, up to its edges or to other paint"),
                (Tool::Pick, "Pick up", "Click the model to take the colour there"),
            ] {
                if ui.selectable_label(self.tool == t, label).on_hover_text(about).clicked() {
                    self.tool = t;
                }
            }
            match self.tool {
                Tool::Brush => {
                    ui.add(egui::Slider::new(self.brush.get_or_insert(4.0), 0.5..=20.0).logarithmic(true).show_value(false).text("size"));
                }
                Tool::Fill => {
                    ui.add(egui::Slider::new(self.edge.get_or_insert(18.0), 3.0..=70.0).show_value(false).text("spreads further")).on_hover_text("Left: stops at the faintest edge. Right: only at sharp ones");
                }
                Tool::Pick => {}
            }
            if ui.add_enabled(!self.undo.is_empty(), egui::Button::new("Undo")).clicked() {
                self.go_back();
            }
            if ui.button("Strip the paint").on_hover_text("Back to bare grey (Undo brings it back)").clicked() {
                if let Some((_, State::Ready(m))) = &mut self.open {
                    let was: HashMap<u32, Rgb> = m.colors.iter().enumerate().filter(|(_, c)| **c != BARE).map(|(i, c)| (i as u32, *c)).collect();
                    m.colors.fill(BARE);
                    self.painted(was);
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
            let mut own = color;
            if ui.color_edit_button_srgb(&mut own).on_hover_text("Any colour").changed() {
                self.color = Some(own);
            }
            for (name, c) in PAINTS {
                let (rect, r) = ui.allocate_exact_size(egui::vec2(22.0, 22.0), egui::Sense::click());
                ui.painter().rect_filled(rect, 5.0, Color32::from_rgb(c[0], c[1], c[2]));
                if c == color {
                    ui.painter().rect_stroke(rect, 5.0, egui::Stroke::new(2.0_f32, theme::ORANGE), egui::StrokeKind::Outside);
                }
                if r.on_hover_text(name).clicked() {
                    self.color = Some(c);
                    if self.tool == Tool::Pick {
                        self.tool = Tool::Brush;
                    }
                }
            }
        });
        self.color.get_or_insert(color);
    }

    /// Something was painted over: keep what was there, to go back to.
    fn painted(&mut self, was: HashMap<u32, Rgb>) {
        if was.is_empty() {
            return;
        }
        self.undo.push(was);
        if self.undo.len() > 60 {
            self.undo.remove(0);
        }
        self.unsaved = Some(Instant::now());
        self.stale = true;
    }

    fn go_back(&mut self) {
        let (Some(was), Some((_, State::Ready(m)))) = (self.undo.pop(), &mut self.open) else { return };
        for (i, c) in was {
            m.colors[i as usize] = c;
        }
        self.unsaved = Some(Instant::now());
        self.stale = true;
    }

    /// Use the tool at a place in the picture.
    fn touch(&mut self, at: Vec2) {
        let (Some((_, raster)), Some((_, State::Ready(m))), Some(stroke)) = (&self.raster, &mut self.open, &mut self.stroke) else { return };
        let Some((on, point)) = raster.hit(at) else { return };
        let color = self.color.unwrap_or(BARE);
        let area = match self.tool {
            Tool::Brush => {
                let (lo, hi) = m.mesh.bounds();
                let across = (0..3).map(|a| (hi[a] - lo[a]).powi(2)).sum::<f32>().sqrt();
                m.dab(on, point, across * self.brush.unwrap_or(4.0) / 200.0)
            }
            Tool::Fill => m.area(on, self.edge.unwrap_or(18.0)),
            Tool::Pick => {
                self.color = m.colors.get(on as usize).copied();
                return;
            }
        };
        for i in area {
            let c = &mut m.colors[i as usize];
            if *c != color {
                stroke.was.entry(i).or_insert(*c);
                *c = color;
                self.stale = true;
            }
        }
    }

    fn canvas(&mut self, ui: &mut egui::Ui, model: &Model3d) {
        let side = if self.painting { ui.available_width().min(ui.clip_rect().height() - 150.0).clamp(280.0, 760.0) } else { ui.available_width().min(320.0) };
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(side, side), egui::Sense::click_and_drag());
        let place = |p: Pos2| (p - rect.min) / side;
        let mut moving = false;
        let mut turn = |v: &mut View, d: Vec2| {
            v.yaw += d.x * 0.012;
            v.pitch = (v.pitch + d.y * 0.012).clamp(-1.5, 1.57);
            moving |= d != Vec2::ZERO;
        };

        if self.painting {
            let (down, pointer, delta, shift) = ui.input(|i| (i.pointer.primary_down(), i.pointer.interact_pos(), i.pointer.delta(), i.modifiers.shift));
            // let go in the same instant as the last move: that counts too
            let last = !down && self.stroke.is_some();
            if (down && resp.is_pointer_button_down_on()) || last {
                if let Some(at) = pointer.map(place) {
                    let fresh = self.stroke.is_none();
                    let paints = self.raster.as_ref().is_some_and(|(_, r)| r.hit(at).is_some());
                    let s = self.stroke.get_or_insert_with(|| Stroke { last: at, paints, was: HashMap::new() });
                    let (from, paints) = (s.last, s.paints);
                    s.last = at;
                    if !paints {
                        turn(&mut self.view, delta);
                    } else if fresh {
                        self.touch(at);
                    } else if self.tool == Tool::Brush && at != from {
                        // all along the way there, however fast it went
                        let step = (self.brush.unwrap_or(4.0) / 600.0 * self.view.zoom).max(0.004);
                        let n = ((at - from).length() / step).ceil().clamp(1.0, 60.0) as usize;
                        for k in 1..=n {
                            self.touch(from + (at - from) * (k as f32 / n as f32));
                        }
                    }
                }
            }
            if !down {
                if let Some(s) = self.stroke.take() {
                    self.painted(s.was);
                }
            }
            if resp.dragged_by(egui::PointerButton::Secondary) || resp.dragged_by(egui::PointerButton::Middle) {
                if shift || resp.dragged_by(egui::PointerButton::Middle) {
                    self.view.pan += delta / side;
                    moving = true;
                } else {
                    turn(&mut self.view, delta);
                }
            }
            if let Some(p) = resp.hover_pos() {
                // the wheel zooms here instead of moving the page
                let wheel = ui.input_mut(|i| std::mem::take(&mut i.smooth_scroll_delta).y);
                if wheel != 0.0 {
                    self.view.zoom_at((wheel * 0.004_f32).exp(), place(p) - Vec2::splat(0.5));
                    moving = true;
                }
                if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Z)) && self.stroke.is_none() {
                    self.go_back();
                }
            }
        } else {
            if resp.dragged() {
                turn(&mut self.view, resp.drag_delta());
            }
            if resp.double_clicked() {
                self.view = View::default();
            }
        }

        let Some((_, State::Ready(m))) = &self.open else { return };
        // quicker while it turns, finer once it is still
        let pixels = ((side * ui.ctx().pixels_per_point()) as usize).clamp(16, 1000);
        let want: Drawn = (self.view, model.tip, model.turn, pixels, if moving { 1 } else { 2 });
        if ui.is_rect_visible(rect) {
            if self.raster.as_ref().is_none_or(|(k, _)| *k != want) {
                self.raster = Some((want, Raster::draw(m, model.tip, model.turn, &self.view, pixels, want.4)));
                self.stale = true;
            }
            if let (true, Some((_, r))) = (self.stale, &self.raster) {
                let img = r.colored(&m.colors);
                match &mut self.texture {
                    Some(t) => t.set(img, egui::TextureOptions::LINEAR),
                    None => self.texture = Some(ui.ctx().load_texture("model3d", img, egui::TextureOptions::LINEAR)),
                }
                self.stale = false;
            }
            if moving {
                ui.ctx().request_repaint(); // the finer one comes next
            }
        }
        let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
        painter.rect_filled(rect, theme::R_CARD, theme::CARD);
        if let Some(t) = &self.texture {
            painter.image(t.id(), rect, egui::Rect::from_min_max(Pos2::ZERO, egui::pos2(1.0, 1.0)), Color32::WHITE);
        }
        let on_model = resp.hover_pos().filter(|p| self.raster.as_ref().is_some_and(|(_, r)| r.hit(place(*p)).is_some()));
        if let (true, Some(p), Tool::Brush) = (self.painting, on_model, self.tool) {
            let r = side * 0.96 * self.view.zoom * self.brush.unwrap_or(4.0) / 200.0;
            painter.circle_stroke(p, r.max(2.0), egui::Stroke::new(1.5_f32, Color32::WHITE));
            painter.circle_stroke(p, r.max(2.0) + 1.5, egui::Stroke::new(1.0_f32, Color32::BLACK));
        }
        let cursor = if self.painting && on_model.is_some() { egui::CursorIcon::Crosshair } else { egui::CursorIcon::Grab };
        resp.on_hover_cursor(cursor);
        if self.painting {
            ui.label(theme::muted("Drag on the model to paint. To turn it, drag beside it or with the right button; the wheel zooms, and the middle button moves it."));
        } else {
            let (lo, hi) = m.mesh.bounds();
            // its height is whatever stands up now
            let s = stood(std::array::from_fn(|a| hi[a] - lo[a]), model.tip, model.turn).map(f32::abs);
            ui.label(theme::muted(format!("{:.0} mm tall, {:.0} × {:.0} mm around. Drag to turn it, double-click to go back.", s[2], s[0], s[1])));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dnd_core::stl::Mesh;

    /// A post 1 × 1 × 8 tall along the axis `up`.
    fn post(up: usize) -> Painted {
        let size: Point = std::array::from_fn(|a| if a == up { 8.0 } else { 1.0 });
        let at = |i: usize| -> Point { std::array::from_fn(|a| if i >> a & 1 == 1 { size[a] } else { 0.0 }) };
        let faces = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
        Painted::new(&Mesh { tris: faces.iter().flat_map(|f| [[at(f[0]), at(f[1]), at(f[2])], [at(f[0]), at(f[2]), at(f[3])]]).collect() })
    }
    fn extent(i: &ColorImage) -> (usize, usize) {
        let on: Vec<(usize, usize)> = (0..i.size[0] * i.size[1]).filter(|k| i.pixels[*k].a() > 0).map(|k| (k % i.size[0], k / i.size[0])).collect();
        let span = |f: fn(&(usize, usize)) -> usize| on.iter().map(f).max().unwrap() - on.iter().map(f).min().unwrap() + 1;
        (span(|p| p.0), span(|p| p.1))
    }
    const FRONT: View = View { yaw: 0.0, pitch: 0.0, zoom: 1.0, pan: Vec2::ZERO };

    #[test]
    fn it_stands_up_fits_and_is_solid() {
        let img = picture(&post(2), 0, 0, &FRONT, 100);
        let (w, h) = extent(&img);
        assert!(h > 90 && h <= 100 && (10..=14).contains(&w), "{w}x{h}");
        let solid = img.pixels.iter().filter(|p| p.a() == 255).count();
        assert!(solid >= (w - 2) * (h - 2), "no holes between triangles: {solid}");
        // one made with y up lies down until it is tipped over
        assert!(extent(&picture(&post(1), 0, 0, &FRONT, 100)).1 < 20);
        assert!(extent(&picture(&post(1), 1, 0, &FRONT, 100)).1 > 90);
        picture(&post(2), 3, 3, &View { zoom: 6.0, ..FRONT }, 60);
    }

    /// A post with a short beam out of its front (toward -y, as `turn`
    /// leaves it), near the top.
    fn nosed() -> Painted {
        let mut tris = post(2).mesh.tris;
        tris.extend(post(1).mesh.tris.iter().map(|t| t.map(|p| [p[0], -p[1] * 0.375, p[2] * 0.3 + 6.0])));
        Painted::new(&Mesh { tris })
    }

    fn cell(img: &ColorImage, i: usize, c: usize) -> ColorImage {
        let (x0, y0) = (i % 4 * c, i / 4 * c);
        let mut out = ColorImage::new([c, c], Color32::TRANSPARENT);
        for y in 0..c {
            for x in 0..c {
                out[(x, y)] = img[(x0 + x, y0 + y)];
            }
        }
        out
    }

    /// Where the opaque part of a picture is: left, right, top, bottom.
    fn bounds(i: &ColorImage) -> (usize, usize, usize, usize) {
        let on: Vec<(usize, usize)> = (0..i.size[0] * i.size[1]).filter(|k| i.pixels[*k].a() > 0).map(|k| (k % i.size[0], k / i.size[0])).collect();
        (on.iter().map(|p| p.0).min().unwrap(), on.iter().map(|p| p.0).max().unwrap(), on.iter().map(|p| p.1).min().unwrap(), on.iter().map(|p| p.1).max().unwrap())
    }

    #[test]
    fn facing_pictures_turn_the_model_without_moving_it() {
        let c = 64;
        let sheet = facings(&nosed(), 0, 0, c);
        assert_eq!(sheet.size, [c * 4, c * 4]);
        for i in 0..16 {
            let b = bounds(&cell(&sheet, i, c));
            assert!(b.2 > 0 && b.3 < c - 1 && b.0 > 0 && b.1 < c - 1, "{i}: inside its picture: {b:?}");
        }
        // facing east the beam points right, so the post behind it is left
        let across = |i: usize| {
            let one = cell(&sheet, i, c);
            let on: Vec<usize> = (0..c * c).filter(|k| one.pixels[*k].a() > 0).map(|k| k % c).collect();
            on.iter().sum::<usize>() as f32 / on.len() as f32 - c as f32 / 2.0
        };
        assert!(across(0) < -2.0, "east: {}", across(0));
        assert!(across(8) > 2.0, "west: {}", across(8));
        for i in [4, 12] {
            assert!(across(i).abs() < 1.5, "{i}: even side to side: {}", across(i));
        }
        // it doesn't move: a plain post's bottom is in the same place every way
        let plain = facings(&post(2), 0, 0, c);
        let bottoms: Vec<usize> = (0..16).map(|i| bounds(&cell(&plain, i, c)).3).collect();
        assert!(bottoms.iter().max().unwrap() - bottoms.iter().min().unwrap() <= 2, "{bottoms:?}");
        // a model made lying down stands up the same once tipped
        assert!(bounds(&cell(&facings(&post(1), 1, 0, c), 0, c)).2 < c / 4);
    }

    #[test]
    fn the_nearest_facing_is_picked() {
        let step = std::f32::consts::TAU / 16.0;
        assert_eq!(facing_index(0.0), 0);
        assert_eq!(facing_index(step * 0.4), 0);
        assert_eq!(facing_index(step * 0.6), 1);
        assert_eq!(facing_index(std::f32::consts::FRAC_PI_2), 4);
        assert_eq!(facing_index(-std::f32::consts::FRAC_PI_2), 12);
        assert_eq!(facing_index(-step * 0.2), 0);
        assert_eq!(facing_index(std::f32::consts::TAU * 3.0 + step * 2.0), 2);
    }

    #[test]
    fn a_place_in_the_picture_is_found_on_the_model() {
        for n in 0..12u8 {
            let m = post(usize::from(n) % 3);
            let v = View { yaw: f32::from(n) * 0.6, pitch: f32::from(n) * 0.11, zoom: 1.0 + f32::from(n) * 0.1, pan: egui::vec2(0.03, -0.02) };
            let r = Raster::draw(&m, n % 4, n / 3, &v, 80, 2);
            let (id, p) = r.hit(egui::vec2(0.53, 0.48)).expect("the middle of it");
            let t = m.mesh.tris[id as usize];
            let far = (0..3).map(|a| (t[0][a] - p[a]).powi(2)).sum::<f32>().sqrt();
            assert!(far < 0.3, "{n}: {p:?} isn't on {t:?}");
        }
        assert!(Raster::draw(&post(2), 0, 0, &FRONT, 80, 1).hit(egui::vec2(0.1, 0.5)).is_none());
    }

    /// Paint with the mouse, undo, fill, and find it all saved.
    #[test]
    fn painting_by_hand_is_kept_and_can_be_undone() {
        let dir = std::env::temp_dir().join(format!("dnd_viewer_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let stl = dir.join("post.stl");
        post(2).save(&stl).unwrap(); // a bare one, ready
        let ctx = egui::Context::default();
        let mut model = Model3d { file: "post.stl".into(), ..Default::default() };
        let mut v = Viewer::default();
        (v.painting, v.color) = (true, Some([200, 0, 0]));
        let mut middle = Pos2::ZERO;
        let mut frame = |v: &mut Viewer, events: Vec<egui::Event>| {
            let screen = egui::Rect::from_min_size(Pos2::ZERO, egui::vec2(600.0, 700.0));
            let _ = ctx.run(egui::RawInput { screen_rect: Some(screen), events, ..Default::default() }, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    v.show(ui, Some(&stl), &mut model);
                    // the canvas fills the space between the tools and the buttons
                    middle = egui::pos2(8.0 + 275.0, 350.0);
                });
            });
            middle
        };
        for _ in 0..200 {
            frame(&mut v, vec![]);
            if matches!(v.open, Some((_, State::Ready(_)))) {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let at = frame(&mut v, vec![]);
        let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        let red = |v: &Viewer| match &v.open {
            Some((_, State::Ready(m))) => m.colors.iter().filter(|c| **c == [200, 0, 0]).count(),
            _ => panic!("not read"),
        };
        let mut drag = |v: &mut Viewer, by: f32| {
            let to = at + egui::vec2(0.0, by);
            frame(v, vec![egui::Event::PointerMoved(at)]);
            frame(v, vec![button(at, true)]);
            frame(v, vec![egui::Event::PointerMoved(to), button(to, false)]);
            frame(v, vec![]);
        };
        drag(&mut v, 0.0);
        let dab = red(&v);
        assert!(dab > 0, "a click paints a spot");
        drag(&mut v, 80.0);
        let line = red(&v);
        assert!(line > dab * 2, "and a drag a line: {dab}, {line}");
        v.go_back();
        assert_eq!(red(&v), dab);
        v.tool = Tool::Fill;
        v.color = Some([0, 0, 200]);
        drag(&mut v, 0.0);
        v.go_back();
        assert_eq!(red(&v), dab, "a fill is undone whole");
        drop(v); // closing the app saves it
        let kept = Painted::open(&stl).unwrap();
        assert_eq!(kept.colors.iter().filter(|c| **c == [200, 0, 0]).count(), dab);
        let _ = std::fs::remove_dir_all(dir);
    }
}
