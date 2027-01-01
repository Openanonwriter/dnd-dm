//! Makes circle tokens out of photos: photos dropped on the Content screen's
//! Tokens tab wait here, and one at a time the DM fits each in the circle,
//! picks a ring, says who it is for, and saves it to a book's
//! `tokens/circle/` folder. The photo itself is never changed.

use crate::app::DmApp;
use crate::ui::theme::{self, section};
use dnd_core::tokens::{self, TokenKind};
use eframe::egui::{self, pos2, vec2, Color32, Pos2, Rect, Stroke, Vec2};
use image::imageops::FilterType;
use image::{DynamicImage, ImageDecoder, ImageReader, Rgba, RgbaImage};
use std::path::{Path, PathBuf};

/// Pixels across a saved token: sharp on four squares, still a small file.
pub const TOKEN_PX: u32 = 512;

/// The longest side a photo keeps while it is worked on.
const WORK_SIDE: u32 = 2048;

const MAX_ZOOM: f32 = 12.0;

/// Screen points across the fitting area, and the part of it the circle takes.
const CANVAS: f32 = 340.0;
const CIRCLE: f32 = 0.88;

const GOLD: [u8; 3] = [212, 168, 72];
const RINGS: [(&str, [u8; 3]); 4] = [("Gold", GOLD), ("Silver", [190, 194, 202]), ("Red", [168, 36, 32]), ("Black", [28, 26, 26])];

/// Which part of the photo is in the circle: a square of it, in its pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Crop {
    pub centre: Pos2,
    /// 1 is the biggest circle the photo holds.
    pub zoom: f32,
}

impl Crop {
    /// The start: as much as fits, near the top of a tall photo, where a
    /// person's face usually is.
    pub fn start(photo: Vec2) -> Self {
        let side = photo.min_elem();
        Self { centre: pos2(photo.x / 2.0, side / 2.0 + (photo.y - side) * 0.2), zoom: 1.0 }
    }

    /// Photo pixels across the circle.
    pub fn side(&self, photo: Vec2) -> f32 {
        (photo.min_elem() / self.zoom).max(1.0)
    }

    /// Keep the whole circle on the photo.
    pub fn keep_in(&mut self, photo: Vec2) {
        self.zoom = self.zoom.clamp(1.0, MAX_ZOOM);
        let half = self.side(photo) / 2.0;
        self.centre.x = self.centre.x.clamp(half, (photo.x - half).max(half));
        self.centre.y = self.centre.y.clamp(half, (photo.y - half).max(half));
    }

    /// Move the photo under the circle by `by`, in circle widths.
    pub fn drag(&mut self, photo: Vec2, by: Vec2) {
        self.centre -= by * self.side(photo);
        self.keep_in(photo);
    }

    /// Zoom by `factor`, the spot `at` (circle widths from the middle) staying put.
    pub fn zoom_at(&mut self, photo: Vec2, factor: f32, at: Vec2) {
        let spot = self.centre + at * self.side(photo);
        self.zoom = (self.zoom * factor).clamp(1.0, MAX_ZOOM);
        self.centre = spot - at * self.side(photo);
        self.keep_in(photo);
    }
}

/// How the finished token looks around the photo.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    /// The ring's colour, or none.
    pub ring: Option<[u8; 3]>,
    /// The ring's width, as a part of the token's radius.
    pub width: f32,
    /// What shows behind a photo with see-through parts.
    pub behind: [u8; 3],
}

impl Default for Look {
    fn default() -> Self {
        Self { ring: Some(GOLD), width: 0.1, behind: [46, 44, 50] }
    }
}

/// The ring's colour `across` it (0 its outer edge, 1 its inner): a little
/// darker at both edges, so it stands off the photo and the map.
fn ring_shade(c: [u8; 3], across: f32) -> [u8; 3] {
    let lit = if !(0.16..=0.84).contains(&across) { 0.62 } else { 1.0 };
    c.map(|v| (v as f32 * lit) as u8)
}

/// The finished token, `px` across: the photo in a circle, the ring on it,
/// see-through outside.
pub fn render(photo: &RgbaImage, crop: &Crop, look: &Look, px: u32, filter: FilterType) -> RgbaImage {
    let (w, h) = photo.dimensions();
    let side = (crop.side(vec2(w as f32, h as f32)).round() as u32).clamp(1, w.min(h));
    let at = |c: f32, max: u32| ((c - side as f32 / 2.0).round().max(0.0) as u32).min(max - side);
    let mut cut = image::imageops::crop_imm(photo, at(crop.centre.x, w), at(crop.centre.y, h), side, side).to_image();
    // filled in behind before it is resized, or see-through edges get a dark fringe
    for p in cut.pixels_mut() {
        let a = p.0[3] as u32;
        if a < 255 {
            for (v, b) in p.0.iter_mut().zip(look.behind) {
                *v = ((*v as u32 * a + b as u32 * (255 - a)) / 255) as u8;
            }
            p.0[3] = 255;
        }
    }
    let mut out = image::imageops::resize(&cut, px, px, filter);
    let r = px as f32 / 2.0;
    for (x, y, p) in out.enumerate_pixels_mut() {
        let d = vec2(x as f32 + 0.5 - r, y as f32 + 0.5 - r).length();
        let inside = (r - d + 0.5).clamp(0.0, 1.0);
        if inside <= 0.0 {
            *p = Rgba([0, 0, 0, 0]);
            continue;
        }
        if let Some(c) = look.ring {
            let wide = r * look.width;
            let on = (d - (r - wide) + 0.5).clamp(0.0, 1.0);
            let c = ring_shade(c, (r - d) / wide.max(1.0));
            for (v, c) in p.0.iter_mut().zip(c) {
                *v = (*v as f32 * (1.0 - on) + c as f32 * on) as u8;
            }
        }
        p.0[3] = (inside * 255.0) as u8;
    }
    out
}

/// Read a photo the right way up (phones note which way they were held),
/// made smaller when it is big.
fn read_photo(path: &Path) -> Result<RgbaImage, String> {
    let no = |e: image::ImageError| format!("can't read {}: {e}", path.display());
    let reader = ImageReader::open(path).and_then(|r| r.with_guessed_format()).map_err(|e| format!("can't read {}: {e}", path.display()))?;
    let mut decoder = reader.into_decoder().map_err(no)?;
    let turned = decoder.orientation().unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut img = DynamicImage::from_decoder(decoder).map_err(no)?;
    img.apply_orientation(turned);
    if img.width().max(img.height()) > WORK_SIDE {
        img = img.resize(WORK_SIDE, WORK_SIDE, FilterType::Triangle);
    }
    Ok(img.to_rgba8())
}

/// The creature size a creature's or character's `size` text starts with
/// ("Medium or Small" is Medium), Medium for anything else.
fn size_of(text: &str) -> String {
    let word = text.split(|c: char| !c.is_alphabetic()).next().unwrap_or("");
    tokens::SIZES.iter().find(|s| s.eq_ignore_ascii_case(word)).copied().unwrap_or("Medium").to_string()
}

/// The photo being made into a token.
struct Photo {
    img: RgbaImage,
    tex: egui::TextureHandle,
    /// It has see-through parts.
    clear: bool,
    crop: Crop,
}

impl Photo {
    fn size(&self) -> Vec2 {
        vec2(self.img.width() as f32, self.img.height() as f32)
    }
}

/// The preview pictures and what they were drawn from.
struct Preview {
    of: (Crop, Look, u32),
    big: egui::TextureHandle,
    small: egui::TextureHandle,
}

#[derive(Default)]
pub struct TokenMaker {
    /// Photos still to do, the open one first.
    queue: Vec<PathBuf>,
    /// The open photo is of this character, whatever its file is called.
    of: Option<String>,
    /// How many of this batch are behind us.
    done: usize,
    photo: Option<Photo>,
    preview: Option<Preview>,
    look: Look,
    name: String,
    size: String,
    search: String,
}

impl TokenMaker {
    pub fn is_open(&self) -> bool {
        !self.queue.is_empty()
    }

    pub fn add(&mut self, files: impl IntoIterator<Item = PathBuf>) {
        if self.queue.is_empty() {
            self.done = 0;
        }
        self.queue.extend(files);
    }

    /// Open this photo now, as one of `name` (a character's, from the
    /// Characters screen), before any that wait.
    pub fn open_for(&mut self, photo: PathBuf, name: &str) {
        if self.queue.is_empty() {
            self.done = 0;
        }
        self.photo = None;
        self.preview = None;
        self.queue.insert(0, photo);
        self.of = Some(name.to_string());
    }

    fn next(&mut self) {
        if !self.queue.is_empty() {
            self.queue.remove(0);
            self.done += 1;
        }
        self.photo = None;
        self.of = None;
        self.preview = None;
    }

    fn close(&mut self) {
        self.queue.clear();
        self.photo = None;
        self.of = None;
        self.preview = None;
    }

    /// Make the preview pictures again when something changed.
    fn refresh(&mut self, ctx: &egui::Context, small_px: u32) {
        let Some(photo) = &self.photo else { return };
        let of = (photo.crop, self.look, small_px);
        if self.preview.as_ref().is_some_and(|p| p.of == of) {
            return;
        }
        let load = |name: &str, px: u32| {
            let img = render(&photo.img, &photo.crop, &self.look, px, FilterType::Triangle);
            let pixels = egui::ColorImage::from_rgba_unmultiplied([px as usize; 2], img.as_raw());
            ctx.load_texture(name, pixels, egui::TextureOptions::LINEAR)
        };
        self.preview = Some(Preview { of, big: load("token_preview", 256), small: load("token_on_map", small_px) });
    }
}

/// Someone a token can be for.
struct Who {
    id: String,
    name: String,
    character: bool,
}

fn everyone(app: &DmApp) -> Vec<Who> {
    let w = app.world.read().unwrap();
    let mut all: Vec<Who> = w.campaign.characters.iter().map(|c| Who { id: c.id.clone(), name: c.name.clone(), character: true }).collect();
    let mut creatures: Vec<Who> = w.library.creatures.iter().filter(|(id, _)| !dnd_core::calling::made(id)).map(|(id, c)| Who { id: id.clone(), name: c.name.clone(), character: false }).collect();
    creatures.sort_by_key(|c| c.name.to_lowercase());
    all.extend(creatures);
    all
}

fn size_for(app: &DmApp, who: &Who) -> String {
    let w = app.world.read().unwrap();
    if who.character {
        w.campaign.character(&who.id).map(|c| size_of(&dnd_core::derive(c, &w.library).size)).unwrap_or_else(|| "Medium".into())
    } else {
        w.library.creatures.get(&who.id).map(|c| size_of(&c.size)).unwrap_or_else(|| "Medium".into())
    }
}

fn named<'a>(all: &'a [Who], name: &str) -> Option<&'a Who> {
    let key = tokens::match_key(name);
    all.iter().find(|w| !key.is_empty() && tokens::match_key(&w.name) == key)
}

/// The token maker, in place of the Tokens tab while photos wait. `places`
/// are the books a token can go in, by name.
pub fn show(app: &mut DmApp, ui: &mut egui::Ui, places: &[(String, PathBuf)]) {
    let all = everyone(app);
    // open the next photo; one that can't be read is skipped, and said so
    while app.content.maker.photo.is_none() && app.content.maker.is_open() {
        let path = app.content.maker.queue[0].clone();
        match read_photo(&path) {
            Ok(img) => {
                let pixels = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
                let tex = ui.ctx().load_texture("token_photo", pixels, egui::TextureOptions::LINEAR);
                let clear = img.pixels().any(|p| p.0[3] < 250);
                let crop = Crop::start(vec2(img.width() as f32, img.height() as f32));
                let (name, size) = tokens::plain_name(&path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default());
                let (name, size) = match app.content.maker.of.clone() {
                    Some(n) => (n, String::new()),
                    None => (name, size),
                };
                // a photo named like someone is taken to be of them
                let who = named(&all, &name);
                let size = who.map(|w| size_for(app, w)).unwrap_or(if size.is_empty() { "Medium".into() } else { size });
                let m = &mut app.content.maker;
                m.name = who.map(|w| w.name.clone()).unwrap_or(name);
                m.size = size;
                m.search.clear();
                m.photo = Some(Photo { img, tex, clear, crop });
            }
            Err(e) => {
                if !app.content.error.is_empty() {
                    app.content.error.push_str("; ");
                }
                app.content.error.push_str(&e);
                app.content.maker.next();
            }
        }
    }
    if !app.content.maker.is_open() {
        return;
    }
    // picture-taking runs: DND_DM_TOKEN_SAVE=1 saves each photo as it opens
    if std::env::var("DND_DM_SHOT").is_ok() && std::env::var("DND_DM_TOKEN_SAVE").is_ok() {
        let book = places.iter().find(|(n, _)| *n == app.content.token_book).unwrap_or(&places[0]).1.clone();
        save(app, &book);
        return;
    }

    let of = app.content.maker.done + app.content.maker.queue.len();
    section(ui, &if of > 1 { format!("Make a circle token: photo {} of {of}", app.content.maker.done + 1) } else { "Make a circle token".to_string() });
    if !app.content.error.is_empty() {
        ui.colored_label(theme::BAD, &app.content.error);
    }
    let wide = ui.available_width() > CANVAS + 330.0;
    theme::edge_scroll(ui, egui::ScrollArea::vertical().id_salt("token_maker"), |ui| {
        if wide {
            ui.horizontal_top(|ui| {
                fitting(&mut app.content.maker, ui);
                ui.add_space(16.0);
                ui.vertical(|ui| choices(app, &all, places, ui));
            });
        } else {
            fitting(&mut app.content.maker, ui);
            ui.add_space(8.0);
            choices(app, &all, places, ui);
        }
    });
}

/// A picture in a circle: `uv` is the part of it the circle's square shows.
fn disc(p: &egui::Painter, tex: egui::TextureId, c: Pos2, r: f32, uv: Rect) {
    let mut mesh = egui::Mesh::with_texture(tex);
    let n = 96u32;
    let mut put = |d: Vec2| mesh.vertices.push(egui::epaint::Vertex { pos: c + d * r, uv: uv.center() + d * uv.size() / 2.0, color: Color32::WHITE });
    put(Vec2::ZERO);
    for i in 0..=n {
        put(Vec2::angled(i as f32 / n as f32 * std::f32::consts::TAU));
    }
    for i in 1..=n {
        mesh.add_triangle(0, i, i + 1);
    }
    p.add(egui::Shape::mesh(mesh));
}

fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

/// The photo under the circle: drag to move it, scroll or pinch to zoom.
fn fitting(m: &mut TokenMaker, ui: &mut egui::Ui) {
    let look = m.look;
    let Some(photo) = &mut m.photo else { return };
    let size = photo.size();
    ui.vertical(|ui| {
        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(CANVAS), egui::Sense::drag());
        let across = CANVAS * CIRCLE;
        if resp.dragged() {
            photo.crop.drag(size, resp.drag_delta() / across);
        }
        if let Some(at) = resp.hover_pos() {
            // the wheel zooms here, and doesn't scroll the page too
            let (scroll, pinch) = ui.input_mut(|i| (std::mem::take(&mut i.smooth_scroll_delta).y, i.zoom_delta()));
            let factor = (scroll * 0.004).exp() * pinch;
            if factor != 1.0 {
                photo.crop.zoom_at(size, factor, (at - rect.center()) / across);
            }
        }
        let p = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
        p.rect_filled(rect, theme::R_CTRL, Color32::from_gray(16));
        // the whole photo, dim, then what is in the circle at full light
        let scale = across / photo.crop.side(size);
        let full = Rect::from_min_size(rect.center() - photo.crop.centre.to_vec2() * scale, size * scale);
        p.image(photo.tex.id(), full, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::from_gray(70));
        let r = across / 2.0;
        p.circle_filled(rect.center(), r, rgb(look.behind));
        let uv = Rect::from_center_size((photo.crop.centre.to_vec2() / size).to_pos2(), Vec2::splat(photo.crop.side(size)) / size);
        disc(&p, photo.tex.id(), rect.center(), r, uv);
        match look.ring {
            Some(c) => {
                let wide = r * look.width;
                p.circle_stroke(rect.center(), r - wide / 2.0, Stroke::new(wide, rgb(c)));
            }
            None => {
                p.circle_stroke(rect.center(), r, Stroke::new(1.5_f32, Color32::WHITE));
            }
        }
        resp.on_hover_cursor(egui::CursorIcon::Grab);
        ui.horizontal(|ui| {
            ui.label("Zoom");
            let mut zoom = photo.crop.zoom;
            if ui.add(egui::Slider::new(&mut zoom, 1.0..=MAX_ZOOM).logarithmic(true).show_value(false)).changed() {
                photo.crop.zoom_at(size, zoom / photo.crop.zoom, Vec2::ZERO);
            }
            if ui.button("Start over").on_hover_text("Put the photo back where it started").clicked() {
                photo.crop = Crop::start(size);
            }
        });
        ui.label(theme::muted("Drag the photo to move it, scroll to zoom."));
        if photo.crop.side(size) < 140.0 {
            ui.label(theme::muted("This is a small part of the photo, so the token may look soft."));
        }
    });
}

/// The preview, ring, name, size, book and buttons.
fn choices(app: &mut DmApp, all: &[Who], places: &[(String, PathBuf)], ui: &mut egui::Ui) {
    let who = named(all, &app.content.maker.name);
    let squares = app.world.read().unwrap().library.rules.size_squares(&app.content.maker.size).max(1);
    preview(&mut app.content.maker, who, squares, ui);
    ui.add_space(8.0);

    let m = &mut app.content.maker;
    ui.horizontal_wrapped(|ui| {
        ui.label("Ring");
        theme::choice(ui, &mut m.look.ring, None, "None");
        for (name, c) in RINGS {
            theme::choice(ui, &mut m.look.ring, Some(c), name);
        }
        let mut own = m.look.ring.unwrap_or(GOLD);
        if ui.color_edit_button_srgb(&mut own).on_hover_text("Any other colour").changed() {
            m.look.ring = Some(own);
        }
    });
    if m.look.ring.is_some() {
        ui.horizontal(|ui| {
            ui.label("Ring width");
            ui.add(egui::Slider::new(&mut m.look.width, 0.04..=0.2).show_value(false));
        });
    }
    if m.photo.as_ref().is_some_and(|p| p.clear) {
        ui.horizontal(|ui| {
            ui.label("Behind it");
            ui.color_edit_button_srgb(&mut m.look.behind).on_hover_text("This picture has see-through parts: the colour that shows there");
        });
    }
    ui.add_space(8.0);

    ui.horizontal_wrapped(|ui| {
        ui.label("Name");
        ui.add(theme::line_edit(&mut app.content.maker.name).hint_text("who it is").desired_width(180.0));
        let mut picked = None;
        egui::ComboBox::from_id_salt("token_for").selected_text("Pick who it's for").width(170.0).height(360.0).show_ui(ui, |ui| {
            ui.add(theme::line_edit(&mut app.content.maker.search).hint_text("search").desired_width(200.0));
            let q = app.content.maker.search.to_lowercase();
            let mut part = None;
            for (n, w) in all.iter().filter(|w| q.is_empty() || w.name.to_lowercase().contains(&q)).enumerate() {
                if n == 200 {
                    ui.label(theme::muted("… search to see more").small());
                    break;
                }
                if part != Some(w.character) {
                    part = Some(w.character);
                    ui.label(theme::accent(if w.character { "Characters" } else { "Creatures" }));
                }
                if ui.push_id((w.character, &w.id), |ui| ui.selectable_label(false, &w.name)).inner.clicked() {
                    picked = Some(w);
                }
            }
        });
        if let Some(w) = picked {
            app.content.maker.size = size_for(app, w);
            app.content.maker.name = w.name.clone();
            app.content.maker.search.clear();
        }
    });
    let who = named(all, &app.content.maker.name);
    let has = {
        let w = app.world.read().unwrap();
        tokens::find(w.library.tokens.values(), &[app.content.maker.name.clone()], TokenKind::Circle).filter(|t| t.kind() == TokenKind::Circle).map(|t| t.name.clone())
    };
    ui.label(theme::muted(match (who, &has) {
        (_, Some(t)) => format!("There is a circle token of that name already ({t}), and the map may go on using it. To use this one, select the creature or character on the Map screen and pick it under Token."),
        (Some(w), None) => format!("The map will draw {} with it.", w.name),
        (None, None) => "No creature or character has this name. You can still pick the token on the Map screen.".to_string(),
    }));
    ui.add_space(4.0);

    ui.horizontal_wrapped(|ui| {
        ui.label("Size");
        for s in tokens::SIZES {
            theme::choice(ui, &mut app.content.maker.size, s.to_string(), s);
        }
    });
    if let Some(w) = who {
        let real = size_for(app, w);
        if real != app.content.maker.size {
            ui.label(theme::muted(format!("{} is {real}, and the map draws a token at its creature's size.", w.name)));
        }
    }
    ui.add_space(4.0);

    let place = places.iter().find(|(n, _)| *n == app.content.token_book).unwrap_or(&places[0]).clone();
    ui.horizontal_wrapped(|ui| {
        ui.label("Save in");
        egui::ComboBox::from_id_salt("token_maker_book").selected_text(&place.0).show_ui(ui, |ui| {
            for (i, (name, _)) in places.iter().enumerate() {
                ui.selectable_value(&mut app.content.token_book, if i == 0 { String::new() } else { name.clone() }, name);
            }
        });
    });
    ui.add_space(10.0);
    ui.horizontal_wrapped(|ui| {
        let named = !app.content.maker.name.trim().is_empty();
        if ui.add_enabled(named, theme::primary("Save token")).on_disabled_hover_text("Give it a name first").clicked() {
            save(app, &place.1);
        }
        let more = app.content.maker.queue.len() > 1;
        if more && ui.button("Skip this photo").clicked() {
            app.content.maker.next();
        }
        if ui.button(if more { "Cancel all" } else { "Cancel" }).clicked() {
            app.content.maker.close();
        }
    });
}

/// The finished token, big, and on the map's squares at its size.
fn preview(m: &mut TokenMaker, who: Option<&Who>, squares: u32, ui: &mut egui::Ui) {
    const SIDE: f32 = 156.0;
    let cells = (squares + 2).max(6);
    let cell = SIDE / cells as f32;
    let r = cell * squares as f32 * 0.47;
    m.refresh(ui.ctx(), ((r * 2.0 * ui.ctx().pixels_per_point()).round() as u32).max(8));
    let Some(pics) = &m.preview else { return };
    let whole = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(SIDE), egui::Sense::hover());
            ui.painter().image(pics.big.id(), rect, whole, Color32::WHITE);
            ui.label(theme::muted("The token"));
        });
        ui.add_space(12.0);
        ui.vertical(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(SIDE), egui::Sense::hover());
            let p = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
            p.rect_filled(rect, 4.0, Color32::from_rgb(92, 86, 76));
            for i in 0..=cells {
                let at = i as f32 * cell;
                let line = Stroke::new(1.0_f32, Color32::from_rgb(62, 58, 52));
                p.vline(rect.left() + at, rect.y_range(), line);
                p.hline(rect.x_range(), rect.top() + at, line);
            }
            // on whole squares, as near the middle as they allow
            let first = ((cells - squares) / 2) as f32 * cell;
            let c = rect.min + Vec2::splat(first + cell * squares as f32 / 2.0);
            disc(&p, pics.small.id(), c, r, whole);
            let edge = match who {
                Some(w) if w.character => Color32::from_rgb(64, 138, 236),
                Some(_) => Color32::from_rgb(206, 62, 52),
                None => Color32::from_rgb(150, 150, 156),
            };
            p.circle_stroke(c, r, Stroke::new((cell * 0.04).max(1.5), edge));
            ui.label(theme::muted(if squares == 1 { "On the map: 1 square".to_string() } else { format!("On the map: {squares} × {squares} squares") }));
        });
    });
}

/// Write the token into the book's `tokens/circle/` folder and go on to the
/// next photo.
fn save(app: &mut DmApp, book: &Path) {
    let m = &app.content.maker;
    let Some(photo) = &m.photo else { return };
    let img = render(&photo.img, &photo.crop, &m.look, TOKEN_PX, FilterType::Lanczos3);
    let to = {
        let w = app.world.read().unwrap();
        tokens::circle_path(&book.join(tokens::TOKENS_FOLDER), &m.name, &m.size, |id| w.library.tokens.contains_key(id))
    };
    match write(&img, &to) {
        Ok(()) => {
            app.content.error.clear();
            app.content.token_added.push(to);
            app.content.maker.next();
            app.world.write().unwrap().reload_content();
        }
        Err(e) => app.content.error = e,
    }
}

fn write(img: &RgbaImage, to: &Path) -> Result<(), String> {
    if let Some(dir) = to.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("can't make {}: {e}", dir.display()))?;
    }
    img.save_with_format(to, image::ImageFormat::Png).map_err(|e| {
        // don't leave half a picture behind as a token
        let _ = std::fs::remove_file(to);
        format!("can't write {}: {e}", to.display())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Left half red, right half green.
    fn two_halves(w: u32, h: u32) -> RgbaImage {
        RgbaImage::from_fn(w, h, |x, _| if x < w / 2 { Rgba([200, 0, 0, 255]) } else { Rgba([0, 200, 0, 255]) })
    }

    #[test]
    fn a_token_is_a_circle_with_a_ring_and_nothing_outside() {
        let photo = two_halves(800, 400);
        let mut crop = Crop::start(vec2(800.0, 400.0));
        let look = Look { ring: Some([10, 20, 250]), ..Default::default() };
        let t = render(&photo, &crop, &look, TOKEN_PX, FilterType::Lanczos3);
        assert_eq!(t.dimensions(), (512, 512));
        assert_eq!(t.get_pixel(2, 2).0, [0, 0, 0, 0], "the corner is see-through");
        assert_eq!(t.get_pixel(13, 256).0, [10, 20, 250, 255], "the ring");
        assert_eq!(t.get_pixel(150, 256).0, [200, 0, 0, 255]);
        assert_eq!(t.get_pixel(360, 256).0, [0, 200, 0, 255]);
        // the photo dragged to the right: only its left half is in the circle
        crop.drag(vec2(800.0, 400.0), vec2(5.0, 0.0));
        assert_eq!(crop.centre, pos2(200.0, 200.0), "it stops at the photo's edge");
        let t = render(&photo, &crop, &Look { ring: None, ..look }, 64, FilterType::Triangle);
        assert_eq!(t.get_pixel(60, 32).0, [200, 0, 0, 255]);
    }

    #[test]
    fn see_through_parts_take_the_colour_behind() {
        let photo = RgbaImage::from_pixel(300, 300, Rgba([255, 255, 255, 0]));
        let look = Look { ring: None, behind: [40, 50, 60], ..Default::default() };
        let t = render(&photo, &Crop::start(vec2(300.0, 300.0)), &look, 64, FilterType::Triangle);
        assert_eq!(t.get_pixel(32, 32).0, [40, 50, 60, 255]);
    }

    #[test]
    fn zooming_keeps_the_spot_under_the_pointer() {
        let size = vec2(1000.0, 1000.0);
        let mut crop = Crop::start(size);
        let at = vec2(0.25, -0.1);
        let spot = crop.centre + at * crop.side(size);
        crop.zoom_at(size, 2.0, at);
        assert!((crop.centre + at * crop.side(size) - spot).length() < 0.01);
        crop.zoom_at(size, 0.01, at);
        assert_eq!(crop, Crop::start(size), "all the way out again, and no further");
        // odd shapes and tiny pictures don't break it
        for (w, h) in [(1, 1), (1, 900), (7, 3)] {
            let mut c = Crop::start(vec2(w as f32, h as f32));
            c.zoom_at(vec2(w as f32, h as f32), 50.0, vec2(0.5, 0.5));
            render(&two_halves(w, h), &c, &Look::default(), 32, FilterType::Lanczos3);
        }
    }

    #[test]
    fn dragging_and_the_wheel_move_and_zoom_the_photo() {
        let ctx = egui::Context::default();
        let img = two_halves(800, 400);
        let tex = ctx.load_texture("t", egui::ColorImage::example(), egui::TextureOptions::LINEAR);
        let mut m = TokenMaker { photo: Some(Photo { crop: Crop::start(vec2(800.0, 400.0)), img, tex, clear: false }), ..Default::default() };
        let frame = |m: &mut TokenMaker, events: Vec<egui::Event>| {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(900.0, 700.0))), events, ..Default::default() };
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| fitting(m, ui));
            });
            m.photo.as_ref().unwrap().crop
        };
        let mid = pos2(170.0, 170.0);
        let press = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        frame(&mut m, vec![]);
        let start = frame(&mut m, vec![egui::Event::PointerMoved(mid)]);
        frame(&mut m, vec![press(mid, true)]);
        frame(&mut m, vec![egui::Event::PointerMoved(mid + vec2(60.0, 0.0))]);
        let moved = frame(&mut m, vec![press(mid + vec2(60.0, 0.0), false)]);
        assert!(moved.centre.x < start.centre.x - 40.0, "dragged right, so more of the left shows: {moved:?}");
        frame(&mut m, vec![egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: vec2(0.0, 120.0), modifiers: Default::default() }]);
        let mut zoomed = moved;
        for _ in 0..20 {
            zoomed = frame(&mut m, vec![]);
        }
        assert!(zoomed.zoom > 1.2, "{zoomed:?}");
    }

    #[test]
    fn creature_sizes_are_read() {
        assert_eq!(size_of("Medium or Small"), "Medium");
        assert_eq!(size_of("large"), "Large");
        assert_eq!(size_of("Varies"), "Medium");
    }
}
