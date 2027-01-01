//! The Draw maps screen: stamps from brush packs, pens, filled areas and
//! names on paper. A finished map goes to the setting, the Map screen or a
//! picture file.

pub mod brushes;
pub mod render;

use crate::app::DmApp;
use crate::ui::theme;
use brushes::{Library, Stamps};
use dnd_core::drawing::{self, Area, Behind, Dash, Drawing, Item, Label, Line, Paper, Point, Rgb, Stamp, INK};
use eframe::egui;
use egui::{pos2, vec2, Color32, Pos2, Rect, Vec2};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tool {
    Select,
    #[default]
    Stamp,
    Scatter,
    Pen,
    Area,
    Name,
}

impl Tool {
    const ALL: [(Tool, &'static str, &'static str); 6] = [
        (Tool::Select, "✋ Move", "Click something to change it, drag it to move it. Hold Shift to pick several, or to drag a box around them."),
        (Tool::Stamp, "⬇ Stamp", "Click to put the chosen brush down. Ctrl and the wheel change its size, Shift and the wheel turn it."),
        (Tool::Scatter, "⁂ Scatter", "Drag to scatter the chosen brushes: a forest, a mountain range. Ctrl-click brushes to mix several."),
        (Tool::Pen, "✏ Pen", "Drag to draw a line: a road, a river, a border. Hold Shift for a straight one."),
        (Tool::Area, "⬛ Area", "Draw around a place to fill it: land, a lake, a forest floor."),
        (Tool::Name, "🇹 Name", "Click where a name goes."),
    ];
}

/// Colours worth having at hand on a map.
const SWATCHES: [Rgb; 18] = [
    INK,
    [92, 64, 44],
    [140, 94, 58],
    [160, 42, 36],
    [206, 120, 50],
    [222, 190, 96],
    [240, 226, 190],
    [255, 255, 255],
    [150, 150, 146],
    [92, 96, 100],
    [188, 202, 142],
    [134, 164, 94],
    [78, 112, 66],
    [226, 206, 152],
    [168, 198, 204],
    [104, 152, 172],
    [52, 96, 130],
    [104, 74, 130],
];

const PAPERS: [(&str, Paper, Rgb); 5] = [
    ("Parchment", Paper::Parchment, [240, 222, 182]),
    ("Pale paper", Paper::Parchment, [250, 244, 228]),
    ("White", Paper::Plain, [255, 255, 255]),
    ("Sea", Paper::Parchment, [164, 198, 206]),
    ("Grass", Paper::Parchment, [176, 194, 128]),
];

const SIZES: [(&str, u32, u32, &str); 5] = [
    ("World", 3200, 2400, "A world or a region"),
    ("Wide", 4096, 2304, "As wide as a screen"),
    ("Tall", 2400, 3200, "Like a page"),
    ("Town", 2800, 2100, "A town, 40 × 30 squares on the Map screen"),
    ("Battle map", 2100, 1400, "30 × 20 squares on the Map screen"),
];

/// Where a finished map goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum To {
    Setting,
    Map,
    File,
}

enum Msg {
    Progress(f32),
    Brushes(Result<(String, usize), String>),
    Pictures(Result<PathBuf, String>),
    /// The picture made, where, and the drawing it is of.
    Sent(Result<PathBuf, String>, To, String),
}

/// Work on another thread.
struct Job {
    what: String,
    done: f32,
    rx: Receiver<Msg>,
}

/// What the pointer is doing on the paper.
#[derive(Default)]
enum Hand {
    #[default]
    Free,
    Pan,
    Move,
    Box(Pos2),
    /// Drawing with the tool in hand; the stamps put down by a scatter so far.
    Draw(usize),
}

struct Form {
    name: String,
    size: (u32, u32),
    paper: usize,
}

impl Default for Form {
    fn default() -> Self {
        Self { name: String::new(), size: (SIZES[0].1, SIZES[0].2), paper: 0 }
    }
}

/// What the tools put down.
struct Kit {
    brushes: Vec<String>,
    size: f32,
    turn: f32,
    flip: bool,
    ink: Rgb,
    behind: Behind,
    /// Scatter: how wide, how close together, how much sizes differ.
    reach: f32,
    space: f32,
    vary: f32,
    mirror: bool,
    /// Scatter only on the ground the stroke started on.
    stay: bool,
    pen: Line,
    area: Area,
    /// An area closes by itself when the button is let go.
    close: bool,
    label: Label,
}

impl Default for Kit {
    fn default() -> Self {
        Self {
            brushes: Vec::new(),
            size: 400.0,
            turn: 0.0,
            flip: false,
            ink: INK,
            behind: Behind::Ground,
            reach: 250.0,
            space: 0.5,
            vary: 0.25,
            mirror: true,
            stay: true,
            pen: Line { points: Vec::new(), width: 6.0, color: INK, dash: Dash::Solid },
            area: Area { points: Vec::new(), fill: [226, 206, 152], width: 5.0, color: INK },
            close: true,
            label: Label { text: "Name".into(), x: 0.0, y: 0.0, size: 90.0, turn: 0.0, color: INK, edge: true },
        }
    }
}

#[derive(Default)]
pub struct DrawState {
    open: Option<Drawing>,
    list: Option<Vec<(String, String)>>,
    lib: Option<Library>,
    stamps: Option<Stamps>,
    tile: Option<egui::TextureHandle>,
    pub tool: Tool,
    kit: Kit,
    form: Option<Form>,
    picked: Vec<usize>,
    hand: Hand,
    stroke: Vec<Point>,
    /// The area a scatter started on (its place in the list).
    home: Option<usize>,
    /// The middle of the view (drawing pixels) and points per pixel.
    view: Option<(Vec2, f32)>,
    undo: Vec<Drawing>,
    redo: Vec<Drawing>,
    /// When the last slider change was, so one drag of it is one Undo.
    slid: Option<Instant>,
    changed: Option<Instant>,
    /// What the stamps have behind them and the areas' strips, worked out
    /// again after a change.
    grounds: Option<(Vec<Option<Rgb>>, Vec<Vec<[Point; 4]>>)>,
    squares: bool,
    search: String,
    pack: Option<usize>,
    sure: bool,
    jobs: Vec<Job>,
    waiting: Vec<PathBuf>,
    seed: u32,
    shot: bool,
}

fn color(c: Rgb) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

fn brushes_dir(app: &DmApp) -> PathBuf {
    crate::ui::content::homebrew_dir(app).join(drawing::BRUSHES_FOLDER)
}

fn drawings_dir(app: &DmApp) -> PathBuf {
    crate::ui::content::homebrew_dir(app).join(drawing::DRAWINGS_FOLDER)
}

impl DrawState {
    /// Another thread is reading or making something.
    pub fn busy(&self) -> bool {
        !self.jobs.is_empty() || !self.waiting.is_empty()
    }

    /// Keep the drawing as it is for Undo, before changing it.
    fn before(&mut self) {
        if let Some(d) = &self.open {
            self.undo.push(d.clone());
            if self.undo.len() > 100 {
                self.undo.remove(0);
            }
            self.redo.clear();
        }
        self.slid = None;
        self.touched();
    }

    fn touched(&mut self) {
        self.changed = Some(Instant::now());
        self.grounds = None;
    }

    /// A change made with a slider or a text box: `old` is how it was. A run
    /// of them is one Undo.
    fn slid_from(&mut self, old: Drawing) {
        if self.slid.is_none_or(|t| t.elapsed() > Duration::from_millis(900)) {
            self.undo.push(old);
            self.redo.clear();
        }
        self.slid = Some(Instant::now());
        self.touched();
    }

    fn step_back(&mut self, forward: bool) {
        let (from, to) = if forward { (&mut self.redo, &mut self.undo) } else { (&mut self.undo, &mut self.redo) };
        if let (Some(d), Some(mut old)) = (self.open.as_mut(), from.pop()) {
            // where it was saved and sent to isn't part of the picture
            (old.id, old.sent) = (d.id.clone(), d.sent.clone());
            to.push(std::mem::replace(d, old));
            self.picked.clear();
            self.slid = None;
            self.touched();
        }
    }

    fn open_drawing(&mut self, d: Option<Drawing>) {
        self.open = d;
        self.picked.clear();
        self.undo.clear();
        self.redo.clear();
        self.stroke.clear();
        self.hand = Hand::Free;
        self.view = None;
        self.sure = false;
        self.changed = None;
        self.grounds = None;
    }

    fn add(&mut self, item: Item) {
        self.before();
        if let Some(d) = &mut self.open {
            d.items.push(item);
        }
    }

    fn random(&mut self) -> f32 {
        let mut x = self.seed.max(1);
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.seed = x;
        (x >> 8) as f32 / (1 << 24) as f32
    }

    /// Scatter some brushes around `at`, none closer to this stroke's others
    /// than the spacing says.
    fn scatter(&mut self, at: Point, first: usize) {
        if self.kit.brushes.is_empty() {
            return;
        }
        for _ in 0..12 {
            let (a, r) = (self.random() * std::f32::consts::TAU, self.random().sqrt() * self.kit.reach);
            let (x, y) = (at[0] + a.cos() * r, at[1] + a.sin() * r);
            let size = self.kit.size * (1.0 + (self.random() * 2.0 - 1.0) * self.kit.vary);
            let which = self.random() * self.kit.brushes.len() as f32;
            let brush = self.kit.brushes[(which as usize).min(self.kit.brushes.len() - 1)].clone();
            let flip = if self.kit.mirror { self.random() < 0.5 } else { self.kit.flip };
            let Some(d) = &mut self.open else { return };
            if x < 0.0 || y < 0.0 || x > d.width as f32 || y > d.height as f32 {
                continue;
            }
            // trees started on the land stay out of the sea
            if self.kit.stay && d.area_at([x, y], first) != self.home {
                continue;
            }
            let room = (self.kit.size * self.kit.space).max(4.0);
            if d.items[first..].iter().any(|i| matches!(i, Item::Stamp(s) if drawing::dist([s.x, s.y], [x, y]) < room)) {
                continue;
            }
            d.items.push(Item::Stamp(Stamp { brush, x: x.round(), y: y.round(), size: size.round(), turn: self.kit.turn, flip, ink: self.kit.ink, behind: self.kit.behind, patch: first as u32 + 1 }));
            self.touched();
        }
    }

    /// Write the open drawing if it changed.
    fn save(&mut self, dir: &std::path::Path) -> Result<(), String> {
        if let (Some(d), Some(_)) = (&mut self.open, self.changed) {
            let new = d.id.is_empty();
            d.save(dir).map_err(|e| format!("{e:#}"))?;
            self.changed = None;
            if new {
                self.list = None;
            }
        }
        Ok(())
    }
}

/// Save the open drawing now: before another is opened, and on closing.
pub fn flush(app: &mut DmApp) {
    let dir = drawings_dir(app);
    if app.no_save {
        return;
    }
    if let Err(e) = app.draw.save(&dir) {
        app.draw.changed = Some(Instant::now());
        app.set_status(format!("The drawing wasn't saved: {e}"), true);
    }
}

/// Every frame, whatever screen is open: save after a change, and take in
/// what other threads finished.
pub fn tick(app: &mut DmApp, ctx: &egui::Context) {
    if app.draw.changed.is_some_and(|t| t.elapsed() > Duration::from_millis(1500)) && matches!(app.draw.hand, Hand::Free) {
        flush(app);
    }
    if app.draw.jobs.iter().all(|j| !j.what.starts_with("Reading")) && !app.draw.waiting.is_empty() {
        let file = app.draw.waiting.remove(0);
        let dir = brushes_dir(app);
        start(app, ctx, format!("Reading {}", file.file_name().unwrap_or_default().to_string_lossy()), move |p| Msg::Brushes(brushes::import(&file, &dir, p)));
    }
    let mut done = Vec::new();
    app.draw.jobs.retain_mut(|j| loop {
        match j.rx.try_recv() {
            Ok(Msg::Progress(p)) => j.done = p,
            Ok(m) => {
                done.push(m);
                return false;
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => return true,
            Err(_) => {
                done.push(Msg::Pictures(Err(format!("{} stopped", j.what))));
                return false;
            }
        }
    });
    for m in done {
        match m {
            Msg::Progress(_) => {}
            Msg::Brushes(Ok((name, n))) => {
                app.draw.lib = None;
                app.draw.pack = None;
                app.draw.search.clear();
                app.set_status(format!("{name}: {n} brushes in the library"), false);
            }
            Msg::Pictures(Ok(p)) => {
                app.set_status(format!("Saved in {}", p.display()), false);
                let _ = open::that(&p);
            }
            Msg::Sent(Ok(p), to, id) => sent(app, p, to, &id),
            Msg::Brushes(Err(e)) | Msg::Pictures(Err(e)) | Msg::Sent(Err(e), ..) => app.set_status(e, true),
        }
    }
}

fn start(app: &mut DmApp, ctx: &egui::Context, what: String, work: impl FnOnce(&(dyn Fn(f32) + Sync)) -> Msg + Send + 'static) {
    let (tx, rx) = channel();
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let said = std::sync::Mutex::new(tx.clone());
        let m = work(&|p| {
            let _ = said.lock().unwrap().send(Msg::Progress(p));
        });
        let _ = tx.send(m);
        ctx.request_repaint();
    });
    app.draw.jobs.push(Job { what, done: 0.0, rx });
}

/// Make the picture on another thread, in the folder it goes to.
fn send(app: &mut DmApp, ctx: &egui::Context, to: To) {
    flush(app);
    let dir = {
        let w = app.world.read().unwrap();
        match to {
            To::Setting if w.setting.is_some() => Ok(app.paths.settings_dir.join(&w.campaign.setting).join("maps")),
            To::Setting => Err("This campaign has no setting yet: pick one on the Setting screen first."),
            To::Map if app.no_campaign => Err("No campaign is running: pick one on the dashboard first."),
            To::Map => w.save_dir.as_ref().map(|d| d.join("maps").join("pictures")).ok_or("Give the campaign a name first: its pictures are kept in its folder."),
            To::File => Ok(app.paths.exports_dir.join("maps")),
        }
    };
    let dir = match dir {
        Ok(d) => d,
        Err(e) => return app.set_status(e, true),
    };
    let Some(d) = app.draw.open.clone() else { return };
    let brushes = brushes_dir(app);
    start(app, ctx, format!("Making the picture of {}", d.name), move |p| {
        let img = render::render(&d, &brushes, p);
        // a map is sent to phones, so it is a JPEG; a picture to keep is a PNG
        let ext = if to == To::File { "png" } else { "jpg" };
        let slug = dnd_core::Character::slug(&d.name);
        let made = std::fs::create_dir_all(&dir).map_err(|e| e.to_string()).and_then(|_| {
            let path = dir.join(crate::ui::pictures::free_name(&dir, if slug.is_empty() { "map" } else { &slug }, ext));
            let r = if to == To::File {
                img.save(&path)
            } else {
                std::fs::File::create(&path).map_err(image::ImageError::IoError).and_then(|f| image::codecs::jpeg::JpegEncoder::new_with_quality(std::io::BufWriter::new(f), 92).encode_image(&img))
            };
            r.map(|_| path).map_err(|e| e.to_string())
        });
        Msg::Sent(made.map_err(|e| format!("The picture wasn't made: {e}")), to, d.id)
    });
}

/// The picture is made: put it where it was sent. Sent there before, it
/// takes the place of the old picture, and the pins, walls and tokens stay.
fn sent(app: &mut DmApp, path: PathBuf, to: To, id: &str) {
    if to == To::File {
        app.set_status(format!("Saved {}", path.display()), false);
        let _ = open::that(path.parent().unwrap_or(&path));
        return;
    }
    // the drawing may have been closed meanwhile
    let dir = drawings_dir(app);
    let mut closed = None;
    let d = match app.draw.open.as_mut().filter(|d| d.id == id) {
        Some(d) => d,
        None => match Drawing::load(&dir.join(format!("{id}.toml"))) {
            Ok(d) => closed.insert(d),
            Err(_) => return,
        },
    };
    let file = path.file_name().unwrap_or_default().to_string_lossy().to_string();
    let placed = {
        let mut w = app.world.write().unwrap();
        let folder = if to == To::Setting { Some(app.paths.settings_dir.join(&w.campaign.setting)) } else { w.save_dir.clone().map(|d| d.join("maps")) };
        folder.and_then(|f| place(&mut w, &f, d, &file, to))
    };
    let Some(Placed { old, said, new }) = placed else { return };
    d.sent.retain(|s| !old.iter().any(|o| o.as_path() == std::path::Path::new(s)));
    d.sent.push(path.display().to_string());
    if let Some(mut d) = closed {
        if !app.no_save {
            let _ = d.save(&dir);
        }
    } else {
        app.draw.changed = Some(Instant::now());
        flush(app);
    }
    if to == To::Map {
        app.map.cache = None;
        app.map.undo.clear();
        app.map.redo.clear();
        app.map.editing = new.or(app.map.editing.take());
    } else if new.is_some() {
        app.campaign.setting.maps.selected = new;
    }
    app.status = None;
    app.maybe_autosave(true);
    if app.status.as_ref().is_some_and(|s| s.error) {
        return; // it says why; the old pictures stay, as the save still uses them
    }
    app.set_status(said, false);
    if !app.no_save {
        // made by this before, and nothing uses them now
        for p in old {
            let _ = std::fs::remove_file(p);
        }
    }
    if std::env::var("DND_DM_SHOT").is_ok() {
        app.view = if to == To::Map { crate::app::View::Map } else { crate::app::View::Setting };
    }
}

struct Placed {
    /// Pictures sent before that nothing uses any more.
    old: Vec<PathBuf>,
    said: String,
    /// The map made, if it wasn't there yet.
    new: Option<String>,
}

/// Put the picture `file` on the setting's or the campaign's maps: in place
/// of the one this drawing sent before, else as a new map. Pictures are kept
/// in `folder`, as the maps name them.
fn place(w: &mut dnd_core::World, folder: &std::path::Path, d: &Drawing, file: &str, to: To) -> Option<Placed> {
    let was = |image: &str| Some(folder.join(image)).filter(|p| !image.is_empty() && d.sent.iter().any(|s| std::path::Path::new(s) == p.as_path()));
    let mut old: Vec<PathBuf> = Vec::new();
    let mut new = None;
    let name = &d.name;
    let said;
    if to == To::Setting {
        let s = w.setting.as_mut()?;
        for m in &mut s.maps {
            if let Some(p) = was(&m.image) {
                old.push(p);
                m.image = format!("maps/{file}");
            }
        }
        if old.is_empty() {
            crate::ui::setting_maps::add_map(s, file);
            let m = s.maps.last_mut()?;
            m.name = name.clone();
            new = Some(m.id.clone());
            said = format!("{name} is on the setting's Maps tab");
        } else {
            said = format!("{name} is updated in the setting, pins kept");
        }
    } else {
        let c = &mut w.campaign;
        for m in std::iter::once(&mut c.map).chain(&mut c.maps) {
            if let Some(p) = was(&m.image) {
                old.push(p);
                m.image = format!("pictures/{file}");
            }
        }
        if old.is_empty() {
            let (sw, sh) = crate::ui::pictures::squares_for(d.width, d.height);
            let mut m = dnd_core::model::MapState::new(name.clone(), sw, sh);
            m.image = format!("pictures/{file}");
            new = Some(c.add_map(m));
            said = format!("{name} is on the Map screen");
        } else {
            said = format!("{name} is updated on the Map screen");
        }
    }
    w.touch();
    Some(Placed { old, said, new })
}

/// Colours to pick from, and any other. True when changed.
fn colors(ui: &mut egui::Ui, c: &mut Rgb) -> bool {
    let was = *c;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
        ui.color_edit_button_srgb(c).on_hover_text("Any colour");
        for s in SWATCHES {
            let (r, resp) = ui.allocate_exact_size(vec2(18.0, 18.0), egui::Sense::click());
            ui.painter().rect_filled(r, 4.0, color(s));
            if *c == s {
                ui.painter().rect_stroke(r, 4.0, egui::Stroke::new(2.0_f32, theme::ORANGE), egui::StrokeKind::Outside);
            }
            if resp.clicked() {
                *c = s;
            }
        }
    });
    *c != was
}

fn slider(ui: &mut egui::Ui, v: &mut f32, range: std::ops::RangeInclusive<f32>, name: &str, log: bool) -> bool {
    ui.add(egui::Slider::new(v, range).logarithmic(log).text(name).max_decimals(if log { 0 } else { 2 })).changed()
}

fn behind(ui: &mut egui::Ui, b: &mut Behind) -> bool {
    let was = *b;
    ui.horizontal_wrapped(|ui| {
        ui.label("Behind").on_hover_text("A brush is only lines. This is what fills the drawing inside them, so a mountain hides the trees behind it.");
        theme::choice(ui, b, Behind::Ground, "Ground").on_hover_text("The colour of the paper, or of the area it stands on");
        theme::choice(ui, b, Behind::Nothing, "Nothing").on_hover_text("Only the lines: what is under it shows through");
        if theme::chip(ui, matches!(b, Behind::Color(_)), "Colour").clicked() && !matches!(b, Behind::Color(_)) {
            *b = Behind::Color([255, 255, 255]);
        }
    });
    if let Behind::Color(c) = b {
        ui.push_id("behind", |ui| colors(ui, c));
    }
    *b != was
}

fn pen(ui: &mut egui::Ui, l: &mut Line) -> bool {
    let was = (l.width, l.color, l.dash);
    ui.horizontal_wrapped(|ui| {
        for (d, name) in [(Dash::Solid, "Line"), (Dash::River, "River"), (Dash::Dashed, "Dashes"), (Dash::Dotted, "Dots")] {
            let r = theme::choice(ui, &mut l.dash, d, name);
            if d == Dash::River {
                r.on_hover_text("Thin where it starts and wider to its end: draw it from the spring to the sea");
            }
        }
    });
    slider(ui, &mut l.width, 1.0..=120.0, "width", true);
    colors(ui, &mut l.color);
    was != (l.width, l.color, l.dash)
}

fn area(ui: &mut egui::Ui, a: &mut Area) -> bool {
    let was = (a.width, a.color, a.fill);
    ui.label(theme::muted("Filled with"));
    ui.push_id("fill", |ui| colors(ui, &mut a.fill));
    slider(ui, &mut a.width, 0.0..=40.0, "outline", false);
    if a.width > 0.0 {
        ui.push_id("outline", |ui| colors(ui, &mut a.color));
    }
    was != (a.width, a.color, a.fill)
}

fn label(ui: &mut egui::Ui, l: &mut Label) -> bool {
    let mut c = ui.add(theme::line_edit(&mut l.text).desired_width(f32::INFINITY).hint_text("the name")).changed();
    c |= slider(ui, &mut l.size, 16.0..=400.0, "size", true);
    c |= slider(ui, &mut l.turn, -180.0..=180.0, "turn", false);
    c |= ui.checkbox(&mut l.edge, "Paper-coloured edge").on_hover_text("So the letters read over a busy picture").changed();
    c | colors(ui, &mut l.color)
}

pub fn show(app: &mut DmApp, ui: &mut egui::Ui) {
    let (dir, brushes) = (drawings_dir(app), brushes_dir(app));
    for f in ui.ctx().input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect::<Vec<_>>()) {
        if f.extension().is_some_and(|e| e.eq_ignore_ascii_case("abr")) {
            app.draw.waiting.push(f);
        } else {
            app.set_status("Only brush packs (.abr) can be dropped here. A map's picture goes on the Map screen.", true);
        }
    }
    let st = &mut app.draw;
    st.list.get_or_insert_with(|| drawing::list(&dir));
    st.lib.get_or_insert_with(|| Library::load(&brushes));
    let ctx = ui.ctx().clone();
    st.stamps.get_or_insert_with(|| Stamps::new(brushes, ctx.clone())).tick(&ctx);
    // picture-taking runs: DND_DM_SELECT opens a drawing, DND_DM_DRAW_TOOL picks a tool,
    // DND_DM_DRAW_SEND=setting|map|file sends it
    let mut go = None;
    if !std::mem::replace(&mut st.shot, true) && std::env::var("DND_DM_SHOT").is_ok() {
        if let Some(d) = std::env::var("DND_DM_SELECT").ok().and_then(|id| Drawing::load(&dir.join(format!("{id}.toml"))).ok()) {
            st.open_drawing(Some(d));
        }
        let t = std::env::var("DND_DM_DRAW_TOOL").unwrap_or_default();
        if let Some(t) = Tool::ALL.iter().find(|x| x.1.to_lowercase().ends_with(&t) && !t.is_empty()) {
            st.tool = t.0;
        }
        if let Some(b) = st.lib.as_ref().and_then(|l| l.all.first()) {
            st.kit.brushes = vec![b.id.clone()];
        }
        go = match std::env::var("DND_DM_DRAW_SEND").as_deref() {
            Ok("setting") => Some(To::Setting),
            Ok("map") => Some(To::Map),
            Ok("file") => Some(To::File),
            _ => None,
        };
    }
    go = top_row(app, ui, &dir).or(go);
    if let Some(to) = go {
        send(app, &ctx, to);
    }
    for j in &app.draw.jobs {
        ui.horizontal(|ui| {
            ui.add(egui::ProgressBar::new(j.done).desired_width(220.0).desired_height(10.0));
            ui.label(theme::muted(&j.what));
        });
    }
    if app.draw.form.is_some() || app.draw.open.is_none() {
        return new_form(app, ui, &dir);
    }
    let full = ui.available_rect_before_wrap();
    const SIDE: f32 = 300.0;
    let canvas_rect = Rect::from_min_max(full.min, pos2(full.right() - SIDE - 12.0, full.bottom()));
    let side_rect = Rect::from_min_max(pos2(full.right() - SIDE, full.top()), full.max);
    keys(&mut app.draw, ui);
    // what the panel changes is on the paper the same frame
    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(side_rect), |ui| {
        ui.set_clip_rect(side_rect.expand(2.0).intersect(ui.clip_rect()));
        side(app, ui, &ctx);
    });
    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(canvas_rect), |ui| canvas(&mut app.draw, ui));
}

/// The drawing open, and what to do with it.
fn top_row(app: &mut DmApp, ui: &mut egui::Ui, dir: &std::path::Path) -> Option<To> {
    let mut go = None;
    let mut open = None;
    let mut delete = false;
    let st = &mut app.draw;
    ui.horizontal_wrapped(|ui| {
        let shown = st.open.as_ref().map(|d| d.name.clone()).unwrap_or_else(|| "— my maps —".into());
        theme::short_combo(ui, "drawings", shown, 200.0, |ui| {
            for (id, name) in st.list.iter().flatten() {
                if ui.selectable_label(st.open.as_ref().is_some_and(|d| &d.id == id), name).clicked() {
                    open = Some(id.clone());
                }
            }
        });
        if ui.button("➕ New").clicked() {
            st.form = Some(Form::default());
        }
        if st.open.is_none() || st.form.is_some() {
            return;
        }
        ui.separator();
        if ui.add_enabled(!st.undo.is_empty(), egui::Button::new("Undo")).on_hover_text("Ctrl+Z").clicked() {
            st.step_back(false);
        }
        if ui.add_enabled(!st.redo.is_empty(), egui::Button::new("Redo")).on_hover_text("Ctrl+Y").clicked() {
            st.step_back(true);
        }
        if ui.button("Fit").on_hover_text("See the whole map").clicked() {
            st.view = None;
        }
        theme::choice(ui, &mut st.squares, true, "Squares").on_hover_text("Show the squares it would have on the Map screen. They are not part of the picture.");
        ui.separator();
        ui.menu_button("➡ Use this map", |ui| {
            ui.set_min_width(250.0);
            for (to, name, tip) in [
                (To::Setting, "Put it on the setting's Maps tab", "A world or region map, to pin places on. Sent again, it is updated and the pins stay."),
                (To::Map, "Make it a map on the Map screen", "For tokens, walls and fog. Sent again, it is updated and everything on it stays."),
                (To::File, "Save it as a picture", "A PNG in the exports folder"),
            ] {
                if ui.button(name).on_hover_text(tip).clicked() {
                    go = Some(to);
                    ui.close_menu();
                }
            }
        });
        if st.sure {
            if ui.button(egui::RichText::new("Delete it for good").color(theme::BAD)).clicked() {
                delete = true;
            }
            if ui.button("Keep it").clicked() {
                st.sure = false;
            }
        } else if ui.button("🗑").on_hover_text("Delete this drawing. Pictures already made from it stay.").clicked() {
            st.sure = true;
        }
    });
    if let Some(id) = open {
        flush(app);
        match Drawing::load(&dir.join(format!("{id}.toml"))) {
            Ok(d) => {
                app.draw.open_drawing(Some(d));
                app.draw.form = None;
            }
            Err(e) => app.set_status(format!("{e:#}"), true),
        }
    }
    if delete {
        if let Some(d) = app.draw.open.as_ref().filter(|d| !d.id.is_empty() && !app.no_save) {
            let _ = std::fs::remove_file(dir.join(format!("{}.toml", d.id)));
        }
        app.draw.open_drawing(None);
        app.draw.list = None;
    }
    go
}

/// What a new map is: its name, size and paper.
fn new_form(app: &mut DmApp, ui: &mut egui::Ui, dir: &std::path::Path) {
    let no_brushes = app.draw.lib.as_ref().is_none_or(|l| l.all.is_empty());
    let has_open = app.draw.open.is_some();
    let f = app.draw.form.get_or_insert_with(Form::default);
    let (mut make, mut back) = (false, false);
    ui.add_space(8.0);
    theme::card().show(ui, |ui| {
        ui.set_max_width(620.0);
        ui.label(egui::RichText::new("A new map").size(18.0).color(theme::ORANGE));
        ui.add_space(6.0);
        ui.add(theme::line_edit(&mut f.name).desired_width(320.0).hint_text("its name"));
        ui.add_space(6.0);
        ui.label(theme::muted("Size"));
        ui.horizontal_wrapped(|ui| {
            for (name, w, h, tip) in SIZES {
                theme::choice(ui, &mut f.size, (w, h), name).on_hover_text(format!("{tip} ({w} × {h} pixels)"));
            }
        });
        ui.horizontal(|ui| {
            ui.add(egui::DragValue::new(&mut f.size.0).range(400..=drawing::MAX_SIDE).speed(10));
            ui.label("×");
            ui.add(egui::DragValue::new(&mut f.size.1).range(400..=drawing::MAX_SIDE).speed(10));
            let (w, h) = crate::ui::pictures::squares_for(f.size.0, f.size.1);
            ui.label(theme::muted(format!("pixels: {w} × {h} squares on the Map screen")));
        });
        ui.add_space(6.0);
        ui.label(theme::muted("Paper"));
        ui.horizontal_wrapped(|ui| {
            for (i, (name, _, c)) in PAPERS.iter().enumerate() {
                let (r, resp) = ui.allocate_exact_size(vec2(100.0, 54.0), egui::Sense::click());
                ui.painter().rect_filled(r, theme::R_CTRL, color(*c));
                ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, name, egui::FontId::proportional(13.0), color(INK));
                if f.paper == i {
                    ui.painter().rect_stroke(r, theme::R_CTRL, egui::Stroke::new(3.0_f32, theme::ORANGE), egui::StrokeKind::Outside);
                }
                if resp.clicked() {
                    f.paper = i;
                }
            }
        });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            make = ui.add(theme::primary("Start drawing")).clicked();
            back = has_open && ui.button("Cancel").clicked();
        });
        if no_brushes {
            ui.add_space(6.0);
            ui.label(theme::muted("Got brush packs? Drop .abr files on this window to stamp with them."));
        }
    });
    if make {
        let f = app.draw.form.take().unwrap_or_default();
        flush(app);
        let (_, paper, c) = PAPERS[f.paper];
        let name = if f.name.trim().is_empty() { "New map" } else { f.name.trim() };
        app.draw.open_drawing(Some(Drawing::new(name, f.size.0, f.size.1, paper, c)));
        app.draw.touched();
        if !app.no_save {
            if let Err(e) = app.draw.save(dir) {
                app.set_status(e, true);
            }
        }
    } else if back {
        app.draw.form = None;
    }
}

fn keys(st: &mut DrawState, ui: &mut egui::Ui) {
    if ui.ctx().memory(|m| m.focused()).is_some() {
        return;
    }
    let cmd = egui::Modifiers::COMMAND;
    let key = |m: egui::Modifiers, k: egui::Key| ui.input_mut(|i| i.consume_key(m, k));
    if key(cmd | egui::Modifiers::SHIFT, egui::Key::Z) || key(cmd, egui::Key::Y) {
        st.step_back(true);
    } else if key(cmd, egui::Key::Z) {
        st.step_back(false);
    }
    if key(cmd, egui::Key::D) {
        duplicate(st);
    }
    if key(Default::default(), egui::Key::Delete) || key(Default::default(), egui::Key::Backspace) {
        delete(st);
    }
    if key(Default::default(), egui::Key::Escape) {
        st.picked.clear();
        st.stroke.clear();
        // an unfinished scatter stays: it is already on the paper
        st.hand = Hand::Free;
    }
    if key(Default::default(), egui::Key::Enter) && st.tool == Tool::Area {
        close_area(st);
    }
}

fn delete(st: &mut DrawState) {
    if st.picked.is_empty() {
        return;
    }
    st.before();
    let picked = std::mem::take(&mut st.picked);
    if let Some(d) = &mut st.open {
        let mut i = 0;
        d.items.retain(|_| {
            i += 1;
            !picked.contains(&(i - 1))
        });
    }
}

fn duplicate(st: &mut DrawState) {
    if st.picked.is_empty() {
        return;
    }
    st.before();
    let Some(d) = &mut st.open else { return };
    st.picked.sort_unstable();
    let from = d.items.len();
    for i in &st.picked {
        let mut c = d.items[*i].clone();
        c.shift(40.0, 40.0);
        d.items.push(c);
    }
    st.picked = (from..d.items.len()).collect();
}

/// Move what is picked over or under everything else.
fn restack(st: &mut DrawState, front: bool) {
    st.before();
    let Some(d) = &mut st.open else { return };
    let picked = std::mem::take(&mut st.picked);
    let mut moved = Vec::new();
    let mut rest = Vec::new();
    for (i, item) in std::mem::take(&mut d.items).into_iter().enumerate() {
        if picked.contains(&i) { moved.push(item) } else { rest.push(item) }
    }
    let n = moved.len();
    st.picked = if front { (rest.len()..rest.len() + n).collect() } else { (0..n).collect() };
    d.items = if front { [rest, moved].concat() } else { [moved, rest].concat() };
}

fn close_area(st: &mut DrawState) {
    let points = std::mem::take(&mut st.stroke);
    let keep = st.view.map(|v| 1.5 / v.1).unwrap_or(2.0).clamp(1.0, 6.0);
    let points = drawing::smooth(&points, true, keep);
    if points.len() >= 3 {
        st.add(Item::Area(Area { points, ..st.kit.area.clone() }));
    }
}

/// The tools, what the one in hand does, and the brushes.
fn side(app: &mut DmApp, ui: &mut egui::Ui, ctx: &egui::Context) {
    let st = &mut app.draw;
    ui.horizontal_wrapped(|ui| {
        for (t, name, tip) in Tool::ALL {
            if theme::chip(ui, st.tool == t, name).on_hover_text(tip).clicked() {
                st.tool = t;
                st.stroke.clear();
                if t != Tool::Select {
                    st.picked.clear();
                }
            }
        }
    });
    if let Some(t) = Tool::ALL.iter().find(|t| t.0 == st.tool) {
        ui.label(theme::muted(t.2).small());
    }
    ui.add_space(4.0);
    ui.spacing_mut().slider_width = 150.0;
    match st.tool {
        Tool::Select => {
            let old = st.open.clone();
            if picked_panel(st, ui) {
                if let Some(old) = old {
                    st.slid_from(old);
                }
            }
        }
        Tool::Stamp | Tool::Scatter => {
            let k = &mut st.kit;
            slider(ui, &mut k.size, 20.0..=3000.0, "size", true);
            if st.tool == Tool::Scatter {
                slider(ui, &mut k.reach, 10.0..=1500.0, "how wide", true);
                slider(ui, &mut k.space, 0.1..=1.5, "apart", false);
                slider(ui, &mut k.vary, 0.0..=0.8, "sizes differ", false);
                ui.checkbox(&mut k.mirror, "Turn some over");
                ui.checkbox(&mut k.stay, "Stay on this ground").on_hover_text("Started on the land, none land in the sea");
            } else {
                slider(ui, &mut k.turn, -180.0..=180.0, "turn", false);
                ui.checkbox(&mut k.flip, "Turned over");
            }
            behind(ui, &mut k.behind);
            ui.label(theme::muted("Ink"));
            colors(ui, &mut k.ink);
            ui.add_space(4.0);
            library(app, ui, ctx);
        }
        Tool::Pen => {
            pen(ui, &mut st.kit.pen);
        }
        Tool::Area => {
            area(ui, &mut st.kit.area);
            ui.checkbox(&mut st.kit.close, "Close it when I let go").on_hover_text("Off: draw the outline in several goes, or click corner by corner, then press Enter");
            if !st.stroke.is_empty() && !st.kit.close && ui.add(theme::primary("Close the shape")).clicked() {
                close_area(st);
            }
        }
        Tool::Name => {
            label(ui, &mut st.kit.label);
        }
    }
}

/// What can be changed on what is picked; on the whole map with nothing
/// picked. True when a slider, colour or text changed.
fn picked_panel(st: &mut DrawState, ui: &mut egui::Ui) -> bool {
    let Some(d) = &mut st.open else { return false };
    st.picked.retain(|i| *i < d.items.len());
    if st.picked.is_empty() {
        let mut c = ui.add(theme::line_edit(&mut d.name).desired_width(f32::INFINITY).hint_text("the map's name")).changed();
        if c {
            st.list = None;
        }
        ui.label(theme::muted("Paper"));
        ui.horizontal_wrapped(|ui| {
            for (name, p, rgb) in PAPERS {
                if theme::chip(ui, d.paper == p && d.color == rgb, name).clicked() {
                    (d.paper, d.color) = (p, rgb);
                    c = true;
                }
            }
        });
        c |= colors(ui, &mut d.color);
        ui.label(theme::muted("Size")).on_hover_text("More or less paper on the right and at the bottom");
        ui.horizontal(|ui| {
            c |= ui.add(egui::DragValue::new(&mut d.width).range(400..=drawing::MAX_SIDE).speed(10)).changed();
            ui.label("×");
            c |= ui.add(egui::DragValue::new(&mut d.height).range(400..=drawing::MAX_SIDE).speed(10)).changed();
        });
        return c;
    }
    let mut changed = false;
    if let [i] = st.picked[..] {
        changed = match &mut d.items[i] {
            Item::Stamp(s) => {
                let name = st.lib.as_ref().and_then(|l| l.get(&s.brush)).map(|b| b.name.clone()).unwrap_or_else(|| format!("{} (not in the library)", s.brush));
                ui.label(theme::accent(name));
                let mut c = slider(ui, &mut s.size, 20.0..=3000.0, "size", true);
                c |= slider(ui, &mut s.turn, -180.0..=180.0, "turn", false);
                c |= ui.checkbox(&mut s.flip, "Turned over").changed();
                c |= behind(ui, &mut s.behind);
                ui.label(theme::muted("Ink"));
                c | colors(ui, &mut s.ink)
            }
            Item::Line(l) => pen(ui, l),
            Item::Area(a) => area(ui, a),
            Item::Label(l) => label(ui, l),
        };
    } else {
        ui.label(theme::accent(format!("{} things picked", st.picked.len())));
        // the first stamp's looks, given to all
        let first = st.picked.iter().find_map(|i| match &d.items[*i] {
            Item::Stamp(s) => Some(s.clone()),
            _ => None,
        });
        if let Some(mut s) = first {
            let was = s.clone();
            let mut grow = 1.0;
            ui.horizontal(|ui| {
                ui.label("Stamps");
                if ui.button("Smaller").clicked() {
                    grow = 1.0 / 1.1;
                }
                if ui.button("Bigger").clicked() {
                    grow = 1.1;
                }
            });
            behind(ui, &mut s.behind);
            ui.label(theme::muted("Ink"));
            colors(ui, &mut s.ink);
            changed = s != was || grow != 1.0;
            for i in &st.picked {
                if let Item::Stamp(o) = &mut d.items[*i] {
                    o.size = (o.size * grow).clamp(10.0, 4000.0);
                    if s.behind != was.behind {
                        o.behind = s.behind;
                    }
                    if s.ink != was.ink {
                        o.ink = s.ink;
                    }
                }
            }
        }
    }
    let patch = |i: &Item| if let Item::Stamp(s) = i { s.patch } else { 0 };
    let patches: Vec<u32> = st.picked.iter().map(|i| patch(&d.items[*i])).filter(|p| *p != 0).collect();
    let whole: Vec<usize> = (0..d.items.len()).filter(|i| patches.contains(&patch(&d.items[*i]))).collect();
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        if whole.len() > st.picked.len() && ui.button("Pick all scattered with it").clicked() {
            st.picked = whole;
        }
        if ui.button("Copy").on_hover_text("Another one beside it (Ctrl+D)").clicked() {
            duplicate(st);
        }
        if ui.button("To the front").clicked() {
            restack(st, true);
        }
        if ui.button("To the back").clicked() {
            restack(st, false);
        }
        if ui.button("🗑 Delete").on_hover_text("Delete key").clicked() {
            delete(st);
        }
    });
    changed
}

/// The brushes: by pack, by name, as pictures.
fn library(app: &mut DmApp, ui: &mut egui::Ui, ctx: &egui::Context) {
    let mut export = None;
    let st = &mut app.draw;
    let (Some(lib), Some(stamps)) = (&st.lib, &mut st.stamps) else { return };
    theme::section(ui, "Brushes");
    if lib.all.is_empty() {
        ui.label(theme::muted("None yet. Drop brush packs (.abr files) on this window."));
        return;
    }
    ui.horizontal(|ui| {
        let shown = st.pack.and_then(|p| lib.packs.get(p)).map(|p| p.name.clone()).unwrap_or_else(|| "All packs".into());
        theme::short_combo(ui, "brush_pack", shown, 130.0, |ui| {
            ui.selectable_value(&mut st.pack, None, format!("All packs ({})", lib.all.len()));
            for (i, p) in lib.packs.iter().enumerate() {
                ui.selectable_value(&mut st.pack, Some(i), format!("{} ({})", p.name, p.brushes.len()));
            }
        });
        ui.add(theme::line_edit(&mut st.search).hint_text("🔍 find").desired_width(f32::INFINITY));
    });
    if let Some(p) = st.pack.and_then(|p| lib.packs.get(p)) {
        if ui.small_button("Save this pack as PNG pictures").on_hover_text("See-through pictures other drawing apps can open, in the exports folder").clicked() {
            export = Some(p.clone());
        }
    }
    let q = st.search.to_lowercase();
    let found: Vec<&brushes::Found> = lib.all.iter().filter(|b| st.pack.is_none_or(|p| p == b.pack) && (q.is_empty() || b.name.to_lowercase().contains(&q) || lib.packs[b.pack].name.to_lowercase().contains(&q))).collect();
    if found.is_empty() {
        ui.label(theme::muted("No brush is called that."));
    }
    const GAP: f32 = 6.0;
    const COLS: usize = 3;
    let side = ((ui.available_width() - 12.0 - GAP * 2.0) / COLS as f32).floor();
    let many = ui.input(|i| i.modifiers.command || i.modifiers.shift);
    ui.spacing_mut().item_spacing = vec2(GAP, GAP);
    egui::ScrollArea::vertical().auto_shrink([false, false]).show_rows(ui, side, found.len().div_ceil(COLS), |ui, rows| {
        for row in rows {
            ui.horizontal(|ui| {
                for b in found.iter().skip(row * COLS).take(COLS) {
                    let (r, resp) = ui.allocate_exact_size(Vec2::splat(side), egui::Sense::click());
                    let on = st.kit.brushes.contains(&b.id);
                    ui.painter().rect_filled(r, theme::R_CTRL, color(PAPERS[1].2));
                    if let Some(t) = stamps.get(&b.id, INK, None, 128.0) {
                        ui.painter().image(t, Rect::from_center_size(r.center(), b.shape * (side - 10.0)), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                    }
                    if on {
                        ui.painter().rect_stroke(r, theme::R_CTRL, egui::Stroke::new(3.0_f32, theme::ORANGE), egui::StrokeKind::Inside);
                    }
                    if resp.on_hover_text(format!("{} ({})", b.name, lib.packs[b.pack].name)).clicked() {
                        match (many, on) {
                            (true, true) => st.kit.brushes.retain(|x| x != &b.id),
                            (true, false) => st.kit.brushes.push(b.id.clone()),
                            _ => st.kit.brushes = vec![b.id.clone()],
                        }
                    }
                }
            });
        }
    });
    if let Some(p) = export {
        let (dir, exports) = (brushes_dir(app), app.paths.exports_dir.clone());
        start(app, ctx, format!("Saving {}", p.name), move |say| Msg::Pictures(brushes::export_pack(&p, &dir, &exports, &say)));
    }
}

/// The paper on the screen.
#[derive(Clone, Copy)]
struct See {
    mid: Pos2,
    at: Vec2,
    z: f32,
}

impl See {
    fn to(&self, p: Point) -> Pos2 {
        self.mid + (vec2(p[0], p[1]) - self.at) * self.z
    }
    fn from(&self, p: Pos2) -> Point {
        let v = (p - self.mid) / self.z + self.at;
        [v.x, v.y]
    }
}

/// The corners of something `size` big around `at`, turned.
fn corners(at: Pos2, size: Vec2, turn: f32) -> [Pos2; 4] {
    let rot = egui::emath::Rot2::from_angle(turn.to_radians());
    [vec2(-1.0, -1.0), vec2(1.0, -1.0), vec2(1.0, 1.0), vec2(-1.0, 1.0)].map(|c| at + rot * (size / 2.0 * c))
}

fn shape_of(lib: &Option<Library>, s: &Stamp) -> Vec2 {
    lib.as_ref().and_then(|l| l.get(&s.brush)).map(|b| b.shape).unwrap_or(vec2(1.0, 1.0)) * s.size
}

fn words(painter: &egui::Painter, l: &Label, size: f32) -> std::sync::Arc<egui::Galley> {
    painter.layout_no_wrap(l.text.clone(), egui::FontId::proportional(size.max(1.0)), color(l.color))
}

/// How big a label is on the drawing.
fn label_size(painter: &egui::Painter, l: &Label) -> Vec2 {
    words(painter, l, 40.0).size() * (l.size / 40.0)
}

fn paint_stamp(painter: &egui::Painter, see: &See, stamps: &mut Stamps, lib: &Option<Library>, s: &Stamp, ground: Option<Rgb>, alpha: f32) {
    let size = shape_of(lib, s) * see.z;
    let c = corners(see.to([s.x, s.y]), size, s.turn);
    if !Rect::from_points(&c).intersects(painter.clip_rect()) {
        return;
    }
    if lib.as_ref().and_then(|l| l.get(&s.brush)).is_none() {
        painter.add(egui::Shape::closed_line(c.to_vec(), egui::Stroke::new(1.0_f32, theme::BAD)));
        painter.text(see.to([s.x, s.y]), egui::Align2::CENTER_CENTER, "brush not in the library", egui::FontId::proportional(12.0), theme::BAD);
        return;
    }
    let Some(t) = stamps.get(&s.brush, s.ink, ground, size.max_elem() * painter.pixels_per_point()) else { return };
    let mut mesh = egui::Mesh::with_texture(t);
    let (l, r) = if s.flip { (1.0, 0.0) } else { (0.0, 1.0) };
    for (p, uv) in c.iter().zip([pos2(l, 0.0), pos2(r, 0.0), pos2(r, 1.0), pos2(l, 1.0)]) {
        mesh.vertices.push(egui::epaint::Vertex { pos: *p, uv, color: Color32::WHITE.gamma_multiply(alpha) });
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(mesh);
}

fn paint_line(painter: &egui::Painter, see: &See, l: &Line) {
    let (clip, col) = (painter.clip_rect(), color(l.color));
    for p in drawing::pieces(l) {
        let on: Vec<(Pos2, f32)> = p.iter().map(|(p, w)| (see.to(*p), (w * see.z).max(0.6))).collect();
        for s in on.windows(2) {
            if Rect::from_two_pos(s[0].0, s[1].0).expand(s[1].1).intersects(clip) {
                painter.line_segment([s[0].0, s[1].0], egui::Stroke::new((s[0].1 + s[1].1) / 2.0, col));
            }
        }
        for (c, w) in on {
            if w > 1.5 && clip.expand(w).contains(c) {
                painter.circle_filled(c, w / 2.0, col);
            }
        }
    }
}

fn paint_area(painter: &egui::Painter, see: &See, a: &Area, strips: &[[Point; 4]]) {
    let mut mesh = egui::Mesh::default();
    for s in strips {
        let i = mesh.vertices.len() as u32;
        for p in s {
            mesh.colored_vertex(see.to(*p), color(a.fill));
        }
        mesh.add_triangle(i, i + 1, i + 2);
        mesh.add_triangle(i, i + 2, i + 3);
    }
    painter.add(mesh);
    let mut points = a.points.clone();
    points.extend(a.points.first());
    // with no outline, a thin one in its own colour keeps the edge smooth
    let (width, color) = if a.width > 0.0 { (a.width, a.color) } else { (0.8 / see.z, a.fill) };
    paint_line(painter, see, &Line { points, width, color, dash: Dash::Solid });
}

fn paint_label(painter: &egui::Painter, see: &See, l: &Label, paper: Rgb) {
    let g = words(painter, l, l.size * see.z);
    let at = corners(see.to([l.x, l.y]), g.size(), l.turn)[0];
    if !Rect::from_points(&corners(see.to([l.x, l.y]), g.size(), l.turn)).intersects(painter.clip_rect()) {
        return;
    }
    let put = |off: Vec2, c: Color32| {
        painter.add(egui::epaint::TextShape::new(at + off, g.clone(), c).with_override_text_color(c).with_angle(l.turn.to_radians()));
    };
    if l.edge {
        let r = render::edge_width(l.size) * see.z;
        for i in 0..16 {
            put(Vec2::angled(i as f32 / 16.0 * std::f32::consts::TAU) * r, color(paper));
        }
    }
    put(Vec2::ZERO, color(l.color));
}

/// What is under a point, the top one first.
fn hit(d: &Drawing, lib: &Option<Library>, painter: &egui::Painter, p: Point, near: f32) -> Option<usize> {
    let in_box = |x: f32, y: f32, size: Vec2, turn: f32| {
        let v = egui::emath::Rot2::from_angle(-turn.to_radians()) * vec2(p[0] - x, p[1] - y);
        v.x.abs() <= size.x / 2.0 && v.y.abs() <= size.y / 2.0
    };
    d.items.iter().rposition(|i| match i {
        Item::Stamp(s) => in_box(s.x, s.y, shape_of(lib, s) * 0.9, s.turn),
        Item::Label(l) => in_box(l.x, l.y, label_size(painter, l), l.turn),
        Item::Line(l) => l.points.windows(2).any(|s| drawing::from_segment(p, s[0], s[1]) <= l.width / 2.0 + near),
        Item::Area(a) => drawing::inside(&a.points, p),
    })
}

/// The box around something, for picking with a box and showing what is picked.
fn outline(item: &Item, lib: &Option<Library>, painter: &egui::Painter, see: &See) -> Vec<Pos2> {
    let square = |x: f32, y: f32, size: Vec2, turn: f32| corners(see.to([x, y]), size * see.z, turn).to_vec();
    match item {
        Item::Stamp(s) => square(s.x, s.y, shape_of(lib, s), s.turn),
        Item::Label(l) => square(l.x, l.y, label_size(painter, l), l.turn),
        Item::Line(Line { points, .. }) | Item::Area(Area { points, .. }) => {
            let r = Rect::from_points(&points.iter().map(|p| see.to(*p)).collect::<Vec<_>>()).expand(4.0);
            vec![r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()]
        }
    }
}

fn canvas(st: &mut DrawState, ui: &mut egui::Ui) {
    let (resp, painter) = ui.allocate_painter(ui.available_size(), egui::Sense::click_and_drag());
    let rect = resp.rect;
    painter.rect_filled(rect, theme::R_CARD, theme::CARD);
    let Some(d) = &st.open else { return };
    let paper = vec2(d.width as f32, d.height as f32);
    let fit = (rect.width() / paper.x).min(rect.height() / paper.y) * 0.97;
    let (at, z) = st.view.get_or_insert((paper / 2.0, fit));

    // the wheel: zoom; with Ctrl the brush's size, with Shift its turn
    if let Some(p) = resp.hover_pos() {
        let (wheel, pinch, shift) = ui.input(|i| (i.smooth_scroll_delta, i.zoom_delta(), i.modifiers.shift));
        let stamping = matches!(st.tool, Tool::Stamp | Tool::Scatter);
        if pinch != 1.0 && stamping {
            st.kit.size = (st.kit.size * pinch).clamp(20.0, 3000.0);
        } else if shift && st.tool == Tool::Stamp && wheel.x + wheel.y != 0.0 {
            st.kit.turn = (st.kit.turn + (wheel.x + wheel.y) * 0.1 + 180.0).rem_euclid(360.0) - 180.0;
        } else {
            let k = pinch * (wheel.y * 0.0025).exp();
            if k != 1.0 {
                let before = (p - rect.center()) / *z + *at;
                *z = (*z * k).clamp(fit * 0.5, 6.0);
                *at = before - (p - rect.center()) / *z;
            }
        }
        ui.input_mut(|i| i.smooth_scroll_delta = Vec2::ZERO);
    }
    let see = See { mid: rect.center(), at: *at, z: *z };
    let pointer = resp.interact_pointer_pos().or(resp.hover_pos());
    let shift = ui.input(|i| i.modifiers.shift);
    let left = ui.input(|i| i.pointer.primary_down());
    let near = 5.0 / see.z;

    // the start of a drag
    if resp.drag_started() {
        let from = ui.input(|i| i.pointer.press_origin()).or(pointer).unwrap_or(rect.center());
        let p = see.from(from);
        st.hand = if !left {
            Hand::Pan
        } else {
            match st.tool {
                Tool::Select => {
                    let under = hit(d, &st.lib, &painter, p, near);
                    match under {
                        _ if shift => Hand::Box(from),
                        // an area is moved only once it is picked: else dragging the land would move it
                        Some(i) if st.picked.contains(&i) || !matches!(d.items[i], Item::Area(_)) => {
                            if !st.picked.contains(&i) {
                                st.picked = vec![i];
                            }
                            Hand::Move
                        }
                        _ => Hand::Pan,
                    }
                }
                Tool::Stamp | Tool::Name => Hand::Pan,
                Tool::Scatter => {
                    st.home = d.area_at(p, d.items.len());
                    Hand::Draw(d.items.len())
                }
                Tool::Pen => {
                    st.stroke = vec![p];
                    Hand::Draw(0)
                }
                Tool::Area => {
                    if st.kit.close {
                        st.stroke.clear();
                    }
                    st.stroke.push(p);
                    Hand::Draw(0)
                }
            }
        };
        if matches!(st.hand, Hand::Move) || (matches!(st.hand, Hand::Draw(_)) && st.tool == Tool::Scatter) {
            st.before();
        }
    }
    if resp.dragged() {
        let by = resp.drag_delta();
        match st.hand {
            Hand::Pan => {
                if let Some(v) = &mut st.view {
                    v.0 -= by / see.z;
                }
            }
            Hand::Move => {
                if let Some(d) = &mut st.open {
                    for i in &st.picked {
                        if let Some(item) = d.items.get_mut(*i) {
                            item.shift(by.x / see.z, by.y / see.z);
                        }
                    }
                }
                st.touched();
            }
            Hand::Draw(first) => {
                if let Some(p) = pointer.map(|p| see.from(p)) {
                    if st.tool == Tool::Scatter {
                        st.scatter(p, first);
                    } else if st.tool == Tool::Pen && shift {
                        st.stroke.truncate(1);
                        st.stroke.push(p);
                    } else if st.stroke.last().is_none_or(|l| drawing::dist(*l, p) > 1.0 / see.z) {
                        st.stroke.push(p);
                    }
                }
            }
            _ => {}
        }
    }
    if resp.drag_stopped() {
        match std::mem::take(&mut st.hand) {
            Hand::Draw(first) => match st.tool {
                Tool::Scatter => {
                    // those further down the map are nearer: over the ones behind
                    if let Some(d) = &mut st.open {
                        let foot = |i: &Item| if let Item::Stamp(s) = i { s.y + s.size / 2.0 * st.lib.as_ref().and_then(|l| l.get(&s.brush)).map_or(1.0, |b| b.shape.y) } else { 0.0 };
                        let first = first.min(d.items.len());
                        d.items[first..].sort_by(|a, b| foot(a).total_cmp(&foot(b)));
                    }
                    st.touched();
                }
                Tool::Pen => {
                    let points = drawing::smooth(&std::mem::take(&mut st.stroke), false, (1.5 / see.z).clamp(1.0, 6.0));
                    if points.len() > 1 {
                        st.add(Item::Line(Line { points, ..st.kit.pen.clone() }));
                    }
                }
                Tool::Area if st.kit.close => close_area(st),
                _ => {}
            },
            Hand::Move => {
                // whole pixels are plenty, and keep the file short
                if let Some(d) = &mut st.open {
                    for i in &st.picked {
                        if let Some(Item::Stamp(s)) = d.items.get_mut(*i) {
                            (s.x, s.y) = (s.x.round(), s.y.round());
                        }
                    }
                }
            }
            Hand::Box(from) => {
                if let (Some(to), Some(d)) = (pointer, &st.open) {
                    let r = Rect::from_two_pos(from, to);
                    for (i, item) in d.items.iter().enumerate() {
                        let o = outline(item, &st.lib, &painter, &see);
                        if !st.picked.contains(&i) && !matches!(item, Item::Area(_)) && r.contains(Rect::from_points(&o).center()) {
                            st.picked.push(i);
                        }
                    }
                }
            }
            _ => {}
        }
    }
    if resp.clicked() {
        ui.memory_mut(|m| if let Some(f) = m.focused() { m.surrender_focus(f) });
        if let (Some(p), Some(d)) = (pointer.map(|p| see.from(p)), &st.open) {
            let on_paper = p[0] >= 0.0 && p[1] >= 0.0 && p[0] <= d.width as f32 && p[1] <= d.height as f32;
            match st.tool {
                Tool::Select => match hit(d, &st.lib, &painter, p, near) {
                    Some(i) if shift => {
                        if st.picked.contains(&i) {
                            st.picked.retain(|x| *x != i);
                        } else {
                            st.picked.push(i);
                        }
                    }
                    Some(i) => st.picked = vec![i],
                    None if !shift => st.picked.clear(),
                    None => {}
                },
                Tool::Stamp if on_paper => {
                    if let Some(s) = next_stamp(&st.kit, p) {
                        st.add(Item::Stamp(s));
                    }
                }
                Tool::Scatter if on_paper => {
                    let first = d.items.len();
                    st.home = d.area_at(p, first);
                    st.before();
                    st.scatter(p, first);
                }
                Tool::Area if !st.kit.close => st.stroke.push(p),
                Tool::Name if on_paper && !st.kit.label.text.trim().is_empty() => {
                    st.add(Item::Label(Label { x: p[0].round(), y: p[1].round(), ..st.kit.label.clone() }));
                    // picked, so its text and size can be changed at once
                    st.picked = st.open.iter().map(|d| d.items.len() - 1).collect();
                    st.tool = Tool::Select;
                }
                _ => {}
            }
        }
    }
    // quick clicks on two corners aren't a double-click: that is twice in one place
    let twice = matches!(st.stroke[..], [.., a, b] if drawing::dist(a, b) * see.z < 8.0);
    if resp.double_clicked() && twice && st.tool == Tool::Area && !st.kit.close {
        close_area(st);
    }

    // the paper and everything on it
    let Some(d) = &st.open else { return };
    let sheet = Rect::from_min_max(see.to([0.0, 0.0]), see.to([paper.x, paper.y]));
    let on = painter.with_clip_rect(sheet.intersect(rect));
    on.rect_filled(sheet, 0.0, color(d.color));
    let Some(stamps) = &mut st.stamps else { return };
    let (grounds, strips) = st.grounds.get_or_insert_with(|| {
        let g = (0..d.items.len()).map(|i| d.ground(i)).collect();
        (g, d.items.iter().map(|i| if let Item::Area(a) = i { drawing::strips(&a.points) } else { Vec::new() }).collect())
    });
    for (i, item) in d.items.iter().enumerate() {
        match item {
            Item::Stamp(s) => paint_stamp(&on, &see, stamps, &st.lib, s, grounds[i], 1.0),
            Item::Line(l) => paint_line(&on, &see, l),
            Item::Area(a) => paint_area(&on, &see, a, &strips[i]),
            Item::Label(l) => paint_label(&on, &see, l, grounds[i].unwrap_or(d.color)),
        }
    }
    // what is being drawn
    if !st.stroke.is_empty() {
        match st.tool {
            Tool::Pen => paint_line(&on, &see, &Line { points: st.stroke.clone(), ..st.kit.pen.clone() }),
            Tool::Area => {
                if st.stroke.len() > 2 {
                    paint_area(&on, &see, &Area { points: st.stroke.clone(), ..st.kit.area.clone() }, &drawing::strips(&st.stroke));
                }
                for p in st.stroke.iter().take(1).chain(st.stroke.last()) {
                    on.circle_filled(see.to(*p), 4.0, theme::ORANGE);
                }
            }
            _ => {}
        }
    }
    if let Some(p) = resp.hover_pos() {
        match st.tool {
            Tool::Stamp => {
                if let Some(s) = next_stamp(&st.kit, see.from(p)) {
                    let ground = match s.behind {
                        Behind::Nothing => None,
                        Behind::Color(c) => Some(c),
                        Behind::Ground => Some(d.ground_at([s.x, s.y], d.items.len())),
                    };
                    paint_stamp(&on, &see, stamps, &st.lib, &s, ground, 0.75);
                }
            }
            Tool::Scatter => {
                painter.circle_stroke(p, st.kit.reach * see.z, egui::Stroke::new(1.5_f32, theme::ORANGE));
            }
            Tool::Pen => {
                painter.circle_stroke(p, (st.kit.pen.width * see.z / 2.0).max(2.0), egui::Stroke::new(1.0_f32, theme::ORANGE));
            }
            Tool::Name => {
                let at = see.from(p);
                paint_label(&on, &see, &Label { x: at[0], y: at[1], ..st.kit.label.clone() }, d.ground_at(at, d.items.len()));
            }
            _ => {}
        }
    }
    if d.paper == Paper::Parchment {
        let t = st.tile.get_or_insert_with(|| {
            let pixels = render::tile().into_iter().map(Color32::from_black_alpha).collect();
            let opts = egui::TextureOptions { wrap_mode: egui::TextureWrapMode::Repeat, mipmap_mode: Some(egui::TextureFilter::Linear), ..egui::TextureOptions::LINEAR };
            ui.ctx().load_texture("parchment", egui::ColorImage { size: [render::TILE; 2], pixels }, opts)
        });
        on.image(t.id(), sheet, Rect::from_min_max(pos2(0.0, 0.0), (paper / render::TILE as f32).to_pos2()), Color32::WHITE);
    }
    if st.squares {
        let (w, h) = crate::ui::pictures::squares_for(d.width, d.height);
        let line = egui::Stroke::new(1.0_f32, Color32::from_black_alpha(90));
        for i in 0..=w {
            on.vline(egui::lerp(sheet.x_range(), i as f32 / w as f32), sheet.y_range(), line);
        }
        for i in 0..=h {
            on.hline(sheet.x_range(), egui::lerp(sheet.y_range(), i as f32 / h as f32), line);
        }
    }
    for i in st.picked.iter().filter(|_| st.tool == Tool::Select) {
        if let Some(item) = d.items.get(*i) {
            painter.add(egui::Shape::closed_line(outline(item, &st.lib, &painter, &see), egui::Stroke::new(1.5_f32, theme::ORANGE)));
        }
    }
    if let (Hand::Box(from), Some(to)) = (&st.hand, pointer) {
        painter.rect_stroke(Rect::from_two_pos(*from, to), 0.0, egui::Stroke::new(1.5_f32, theme::ORANGE), egui::StrokeKind::Middle);
    }
    if stamps.loading() {
        ui.ctx().request_repaint_after(Duration::from_millis(60));
    }
}

/// The stamp the kit would put down at `p`.
fn next_stamp(k: &Kit, p: Point) -> Option<Stamp> {
    Some(Stamp { brush: k.brushes.first()?.clone(), x: p[0].round(), y: p[1].round(), size: k.size.round(), turn: k.turn.round(), flip: k.flip, ink: k.ink, behind: k.behind, patch: 0 })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_map_sent_again_replaces_its_picture_only() {
        let mut w = dnd_core::World::new(Vec::new());
        w.setting = Some(Default::default());
        let mut d = Drawing::new("The Broken Coast", 2100, 1400, Paper::Plain, [255; 3]);
        for to in [To::Setting, To::Map] {
            let folder = PathBuf::from("home").join(if to == To::Setting { "moth" } else { "maps" });
            let sub = if to == To::Setting { "maps" } else { "pictures" };
            let maps = |w: &dnd_core::World| -> Vec<String> { if to == To::Setting { w.setting.as_ref().unwrap().maps.iter().map(|m| m.image.clone()).collect() } else { w.campaign.maps.iter().map(|m| m.image.clone()).collect() } };
            let p = place(&mut w, &folder, &d, "coast.jpg", to).unwrap();
            assert!(p.old.is_empty() && p.new.is_some());
            let first = folder.join(format!("{sub}/coast.jpg"));
            d.sent.push(first.display().to_string());
            let p = place(&mut w, &folder, &d, "coast_2.jpg", to).unwrap();
            assert_eq!((p.old, p.new), (vec![first], None));
            assert_eq!(maps(&w), [format!("{sub}/coast_2.jpg")]);
            // a drawing that never sent it makes a map of its own
            let other = Drawing::new("The Broken Coast", 2100, 1400, Paper::Plain, [255; 3]);
            assert!(place(&mut w, &folder, &other, "coast_3.jpg", to).unwrap().new.is_some());
            assert_eq!(maps(&w).len(), 2);
        }
        assert_eq!((w.campaign.maps[0].width, w.campaign.maps[0].height), (30, 20));
        assert_eq!(w.setting.unwrap().maps[0].name, "The Broken Coast");
    }

    /// Draw a frame of the canvas with these events.
    fn frame(ctx: &egui::Context, st: &mut DrawState, events: Vec<egui::Event>) {
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))), events, ..Default::default() };
        let _ = ctx.run(input, |ctx| {
            egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| canvas(st, ui));
        });
    }

    fn button(pos: Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() }
    }

    fn drag(ctx: &egui::Context, st: &mut DrawState, path: &[Pos2]) {
        frame(ctx, st, vec![egui::Event::PointerMoved(path[0])]);
        frame(ctx, st, vec![button(path[0], true)]);
        for p in &path[1..] {
            frame(ctx, st, vec![egui::Event::PointerMoved(*p)]);
        }
        frame(ctx, st, vec![button(path[path.len() - 1], false)]);
        frame(ctx, st, vec![]);
    }

    fn click(ctx: &egui::Context, st: &mut DrawState, p: Pos2) {
        drag(ctx, st, &[p]);
    }

    /// An 800 × 600 map, one point a pixel.
    fn start() -> (egui::Context, DrawState) {
        let ctx = egui::Context::default();
        dnd_mapview::face::install(&ctx);
        let mut st = DrawState { stamps: Some(Stamps::new("nowhere".into(), ctx.clone())), ..Default::default() };
        st.open_drawing(Some(Drawing::new("t", 800, 600, Paper::Plain, [255; 3])));
        st.view = Some((vec2(400.0, 300.0), 1.0));
        st.kit.brushes = vec!["p/a".into(), "p/b".into()];
        st.kit.size = 60.0;
        frame(&ctx, &mut st, vec![]);
        (ctx, st)
    }

    fn items(st: &DrawState) -> &[Item] {
        &st.open.as_ref().unwrap().items
    }

    #[test]
    fn stamps_are_put_down_moved_and_undone() {
        let (ctx, mut st) = start();
        st.tool = Tool::Stamp;
        click(&ctx, &mut st, pos2(200.0, 150.0));
        let Item::Stamp(s) = &items(&st)[0] else { panic!() };
        assert_eq!((s.x, s.y, s.size, s.brush.as_str()), (200.0, 150.0, 60.0, "p/a"));
        // dragging with the stamp in hand moves the paper, and puts nothing down
        drag(&ctx, &mut st, &[pos2(300.0, 300.0), pos2(350.0, 300.0), pos2(380.0, 300.0)]);
        assert_eq!(items(&st).len(), 1);
        assert!(st.view.unwrap().0.x < 400.0);
        st.view = Some((vec2(400.0, 300.0), 1.0));
        st.tool = Tool::Select;
        drag(&ctx, &mut st, &[pos2(200.0, 150.0), pos2(220.0, 160.0), pos2(300.0, 250.0)]);
        let at = |st: &DrawState| if let Item::Stamp(s) = &items(st)[0] { (s.x, s.y) } else { (0.0, 0.0) };
        assert_eq!(at(&st), (300.0, 250.0));
        st.step_back(false);
        assert_eq!(at(&st), (200.0, 150.0));
        st.step_back(true);
        assert_eq!(at(&st), (300.0, 250.0));
        click(&ctx, &mut st, pos2(300.0, 250.0));
        assert_eq!(st.picked, [0]);
        duplicate(&mut st);
        assert_eq!((items(&st).len(), st.picked.clone()), (2, vec![1]));
        restack(&mut st, false);
        assert_eq!(at(&st), (340.0, 290.0));
        delete(&mut st);
        assert_eq!((items(&st).len(), at(&st)), (1, (300.0, 250.0)));
    }

    #[test]
    fn a_forest_is_scattered_in_one_go() {
        let (ctx, mut st) = start();
        st.tool = Tool::Scatter;
        (st.kit.reach, st.kit.space) = (80.0, 0.5);
        let path: Vec<Pos2> = (0..30).map(|i| pos2(150.0 + i as f32 * 15.0, 300.0)).collect();
        drag(&ctx, &mut st, &path);
        let s: Vec<&Stamp> = items(&st).iter().filter_map(|i| if let Item::Stamp(s) = i { Some(s) } else { None }).collect();
        assert!(s.len() > 20, "{}", s.len());
        assert!(s.iter().any(|s| s.brush == "p/a") && s.iter().any(|s| s.brush == "p/b"));
        assert!(s.iter().all(|a| a.patch == 1 && (a.y - 300.0).abs() < 82.0));
        assert!(s.iter().enumerate().all(|(i, a)| s[..i].iter().all(|b| drawing::dist([a.x, a.y], [b.x, b.y]) > 28.0)), "apart");
        assert!(s.windows(2).all(|w| w[0].y + w[0].size / 2.0 <= w[1].y + w[1].size / 2.0), "the near ones on top");
        st.step_back(false);
        assert!(items(&st).is_empty(), "one Undo takes all of it");
        // started on an island, none of it lands in the sea
        let island = vec![[100.0, 200.0], [400.0, 200.0], [400.0, 400.0], [100.0, 400.0]];
        st.add(Item::Area(Area { points: island, fill: [1, 2, 3], width: 0.0, color: INK }));
        drag(&ctx, &mut st, &path);
        assert!(items(&st).len() > 8);
        assert!(items(&st)[1..].iter().all(|i| matches!(i, Item::Stamp(s) if s.x <= 400.0)));
    }

    #[test]
    fn land_rivers_and_names_are_drawn() {
        let (ctx, mut st) = start();
        st.tool = Tool::Area;
        let ring: Vec<Pos2> = (0..60).map(|i| pos2(400.0, 300.0) + Vec2::angled(i as f32 / 60.0 * std::f32::consts::TAU) * 200.0).collect();
        drag(&ctx, &mut st, &ring);
        let Item::Area(a) = &items(&st)[0] else { panic!() };
        assert!(drawing::inside(&a.points, [400.0, 300.0]) && !drawing::inside(&a.points, [50.0, 300.0]));
        // corner by corner, closed when asked
        st.kit.close = false;
        for p in [pos2(10.0, 10.0), pos2(90.0, 10.0), pos2(90.0, 90.0), pos2(10.0, 90.0)] {
            click(&ctx, &mut st, p);
        }
        assert_eq!(items(&st).len(), 1);
        close_area(&mut st);
        let Item::Area(a) = &items(&st)[1] else { panic!() };
        assert!(drawing::inside(&a.points, [50.0, 50.0]), "{:?}", a.points);
        st.tool = Tool::Pen;
        st.kit.pen.dash = Dash::River;
        drag(&ctx, &mut st, &[pos2(300.0, 200.0), pos2(350.0, 260.0), pos2(400.0, 300.0), pos2(420.0, 420.0)]);
        assert!(matches!(&items(&st)[2], Item::Line(l) if l.dash == Dash::River && l.points.len() >= 3));
        st.tool = Tool::Name;
        st.kit.label.text = "Saltmarsh".into();
        click(&ctx, &mut st, pos2(500.0, 250.0));
        assert!(matches!(&items(&st)[3], Item::Label(l) if l.text == "Saltmarsh" && l.x == 500.0));
        assert_eq!((st.tool, st.picked.clone()), (Tool::Select, vec![3]));
        // dragging the land moves the view; it isn't moved unless it was picked first
        st.picked.clear();
        let before = items(&st)[0].clone();
        drag(&ctx, &mut st, &[pos2(400.0, 450.0), pos2(440.0, 450.0), pos2(460.0, 450.0)]);
        assert_eq!(items(&st)[0], before);
    }
}
