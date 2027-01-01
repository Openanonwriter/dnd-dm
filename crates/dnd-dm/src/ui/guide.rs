//! The Guide screen: the campaign's own book, or another of the DM's, with a table of
//! contents, pages to write and to read, and things from the app put in them
//! as they are now. The book itself is `dnd_core::guide`.

use crate::app::DmApp;
use crate::ui::creature_jump::names_like;
use crate::ui::sessions::Links;
use crate::ui::setting::{link_edit_with, marked_text, type_label, Complete, LinkClick};
use crate::ui::{pictures, theme};
use dnd_core::guide::{self, Block, Guide, Mark, Move, Page, Thing, What};
use crate::ui::dm_modules::Act;
use dnd_core::model::{CombatantKind, Kind};
use dnd_core::modules;
use dnd_core::wikilinks::Piece;
use dnd_core::World;
use eframe::egui;
use std::collections::{BTreeSet, HashMap};
use std::ops::Range;
use std::path::{Path, PathBuf};

/// The widest a page is, so its lines stay easy to read.
pub const WIDE: f32 = 840.0;

#[derive(Default)]
pub struct GuideUi {
    /// The guide open, by id; none: the campaign's own.
    pub which: Option<String>,
    /// Looking at all the guides.
    pub choosing: bool,
    pub shelf: crate::ui::guide_shelf::Shelf,
    /// The page open, by id; none: the cover.
    selected: Option<String>,
    /// Pages whose own pages show in the table of contents.
    open: BTreeSet<String>,
    find: String,
    editing: bool,
    complete: Option<Complete>,
    deleting: bool,
    /// Picking something to put in, and what there is to pick from.
    adding: Option<Adding>,
    /// Filling chapters from the campaign: the ones left out.
    filling: Option<BTreeSet<String>>,
    note: Option<(String, bool)>,
    /// The text box, as drawn last.
    text_box: Option<egui::Id>,
    view: PageView,
    /// The PDF being made, and the last one.
    making: Option<std::sync::mpsc::Receiver<Result<Saved, String>>>,
    saved: Option<Result<Saved, String>>,
}

/// A PDF of the guide.
struct Saved {
    path: PathBuf,
    pages: usize,
    missing: Vec<(String, String)>,
}

struct Adding {
    label: &'static str,
    find: String,
    things: Vec<(What, (String, String, String))>,
    /// Picking several: a fight's creatures, or a treasure's items.
    basket: Option<Basket>,
}

struct Basket {
    what: What,
    name: String,
    coins: String,
    /// Id, name and how many.
    rows: Vec<(String, String, u32)>,
}

impl Basket {
    fn thing(&self) -> Option<Thing> {
        let mut id = modules::counted_text(&self.rows.iter().map(|(id, _, n)| (id.clone(), *n)).collect::<Vec<_>>());
        if !self.coins.trim().is_empty() {
            id = if id.is_empty() { self.coins.trim().into() } else { format!("{}, {id}", self.coins.trim()) };
        }
        let clean = |t: &str| t.replace(['|', '{', '}'], "").trim().to_string();
        (!id.is_empty()).then(|| Thing { what: self.what, id: clean(&id), caption: clean(&self.name) })
    }
}

/// Draws pages, keeping what it takes to do it again quickly.
#[derive(Default)]
pub struct PageView {
    pics: Pics,
    read: Cut,
}

/// A page being run: what was used on it.
pub struct RunCx<'a> {
    pub page: &'a str,
    pub used: &'a [String],
}

impl GuideUi {
    /// Open a guide (none: the campaign's own), at a page or its cover.
    pub fn open(&mut self, which: Option<String>, page: Option<String>) {
        if self.which != which {
            self.open.clear();
            self.find.clear();
        }
        self.which = which;
        self.choosing = false;
        self.go(page);
    }

    pub fn go(&mut self, page: Option<String>) {
        self.selected = page;
        self.text_box = None;
        self.complete = None;
        self.deleting = false;
        self.adding = None;
        self.filling = None;
        self.note = None;
    }

    /// For the pictures that check the screen.
    pub fn from_env() -> Self {
        Self { which: std::env::var("DND_DM_GUIDE").ok(), selected: std::env::var("DND_DM_SELECT").ok(), editing: std::env::var("DND_DM_GUIDE_EDIT").is_ok(), ..Default::default() }
    }
}

/// Pictures for the pages, made small enough to keep a few of.
#[derive(Default)]
struct Pics(Vec<(PathBuf, Option<egui::TextureHandle>)>);

impl Pics {
    fn get(&mut self, ctx: &egui::Context, path: &Path) -> Option<egui::TextureHandle> {
        if let Some(i) = self.0.iter().position(|(p, _)| p == path) {
            return self.0[i].1.clone();
        }
        let tex = image::open(path).ok().map(|img| {
            let most = 1600;
            let img = if img.width().max(img.height()) > most { img.thumbnail(most, most) } else { img };
            let rgba = img.to_rgba8();
            let pixels = egui::ColorImage::from_rgba_unmultiplied([rgba.width() as usize, rgba.height() as usize], rgba.as_raw());
            ctx.load_texture(path.display().to_string(), pixels, egui::TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..egui::TextureOptions::LINEAR })
        });
        if self.0.len() >= 24 {
            self.0.remove(0);
        }
        self.0.push((path.to_path_buf(), tex.clone()));
        tex
    }
}

/// The page being read, cut up; done again when it or the world changes.
#[derive(Default)]
struct Cut {
    text: String,
    revision: u64,
    blocks: Vec<Block>,
    lines: HashMap<String, Vec<(Piece, Mark)>>,
}

/// What a click on a page asks for.
pub enum Go {
    Link(LinkClick),
    Entry(Kind, String),
}

/// What to do once the screen is drawn.
enum Do {
    /// Make a PDF, on white or not.
    Pdf(bool),
    Page(Option<String>),
    Shift(String, Move),
    Chapter,
    Under(String),
    Delete(String),
    Fill(Vec<String>),
}

/// Make the PDF beside the app, on a copy of what it needs.
fn make_pdf(app: &mut DmApp, ctx: &egui::Context, plain: bool) {
    let copy = {
        let copy = |w: &mut World| World { library: w.library.clone(), campaign: w.campaign.clone(), setting: w.setting.clone(), save_dir: w.save_dir.clone(), settings_dir: w.settings_dir.clone(), guide_folder: w.guide_folder.clone(), ..Default::default() };
        let mut w = app.world.write().unwrap();
        match &app.guide.which {
            Some(id) => w.with_guide(id, copy),
            None => Some(copy(&mut w)),
        }
    };
    let Some(copy) = copy else { return };
    let name = [&copy.campaign.guide.title, &copy.campaign.name].into_iter().map(|t| dnd_core::model::Character::slug(t)).find(|t| !t.is_empty()).unwrap_or_else(|| "campaign_guide".into());
    let path = app.paths.exports_dir.join(format!("{name}{}.pdf", if plain { "_plain" } else { "" }));
    let (send, get) = std::sync::mpsc::channel();
    app.guide.making = Some(get);
    app.guide.saved = None;
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let done = crate::guide_pdf::make(&copy, plain).and_then(|m| match std::fs::write(&path, &m.pdf) {
            Ok(()) => Ok(Saved { path, pages: m.pages, missing: m.missing }),
            Err(e) => Err(format!("Can't save {}: {e}. Is it open in another program?", path.display())),
        });
        let _ = send.send(done);
        ctx.request_repaint();
    });
}

/// What came of it.
fn pdf_made(ui: &mut egui::Ui, st: &mut GuideUi) {
    use std::sync::mpsc::TryRecvError;
    let news = st.making.as_ref().map(|m| m.try_recv());
    match news {
        Some(Ok(done)) => {
            st.making = None;
            if let Ok(s) = &done {
                // not for the pictures that check the screen
                if std::env::var_os("DND_DM_SHOT").is_none() {
                    let _ = open::that(&s.path);
                }
            }
            st.saved = Some(done);
        }
        Some(Err(TryRecvError::Disconnected)) => {
            st.making = None;
            st.saved = Some(Err("The PDF couldn't be made".into()));
        }
        Some(Err(TryRecvError::Empty)) => {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Making the PDF…");
            });
        }
        None => {}
    }
    let mut close = false;
    match &st.saved {
        Some(Ok(s)) => {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(theme::GOOD, format!("Saved, {} pages", s.pages)).on_hover_text(s.path.display().to_string());
                if ui.small_button("Open").clicked() {
                    let _ = open::that(&s.path);
                }
                if ui.small_button("Folder").clicked() {
                    let _ = open::that(s.path.parent().unwrap_or(&s.path));
                }
                close = ui.small_button("✖").clicked();
            });
            if !s.missing.is_empty() {
                egui::CollapsingHeader::new(egui::RichText::new(format!("Left out: {}", s.missing.len())).color(theme::BAD)).id_salt("guide_pdf_missing").default_open(true).show(ui, |ui| {
                    egui::ScrollArea::vertical().id_salt("guide_pdf_missing_list").max_height(140.0).show(ui, |ui| {
                        for (page, line) in &s.missing {
                            ui.add(egui::Label::new(theme::muted(format!("{page}: {line}")).small()).wrap()).on_hover_text("It isn't in your books or this campaign, or its picture can't be opened");
                        }
                    });
                });
            }
        }
        Some(Err(e)) => {
            ui.add(egui::Label::new(egui::RichText::new(e).color(theme::BAD)).wrap());
        }
        None => {}
    }
    if close {
        st.saved = None;
    }
}

pub fn show(app: &mut DmApp, ui: &mut egui::Ui) {
    // one that was removed, or the campaign's with no campaign: pick another
    let gone = match &app.guide.which {
        Some(id) => app.world.read().unwrap().own_guide(id).is_none(),
        None => app.no_campaign,
    };
    if gone {
        app.guide.open(None, None);
    }
    if app.guide.choosing || (gone && app.no_campaign) {
        return crate::ui::guide_shelf::show(app, ui);
    }
    app.guide.shelf.look(&app.paths.settings_dir);
    let mut go = None;
    let mut pdf = None;
    let mut act = None;
    let mut run = false;
    let which = app.guide.which.clone();
    let setting = {
        let mut guard = app.world.write().unwrap();
        let w = &mut *guard;
        let st = &mut app.guide;
        egui::SidePanel::left("guide_contents").resizable(true).default_width(270.0).show_inside(ui, |ui| {
            let g = match &which {
                Some(id) => w.own_guide(id).map(|g| &g.guide),
                None => Some(&w.campaign.guide),
            };
            let Some(g) = g else { return };
            let title = match &which {
                Some(id) => w.own_guide(id).map(|g| g.name().to_string()).unwrap_or_default(),
                None => "This campaign's own".into(),
            };
            crate::ui::guide_shelf::top(ui, st, (!app.no_campaign).then_some(&w.campaign), g.pages.len(), &title, &mut run);
            contents(ui, st, g, &mut act);
        });
        let body = |w: &mut World| {
        if st.selected.as_ref().is_some_and(|id| w.campaign.guide.page(id).is_none()) {
            st.go(None);
        }
        egui::CentralPanel::default().show_inside(ui, |ui| {
            // the page being written scrolls below its buttons
            if let Some(id) = st.selected.clone().filter(|_| st.editing && st.filling.is_none()) {
                if page(ui, st, w, &id, &mut go, &mut act) {
                    w.touch();
                }
                return;
            }
            theme::edge_scroll(ui, egui::ScrollArea::vertical().id_salt(("guide", &st.selected, st.filling.is_some())), |ui| {
                let changed = if st.filling.is_some() || w.campaign.guide.is_empty() {
                    fill(ui, st, w, &mut act);
                    false
                } else if let Some(id) = st.selected.clone() {
                    page(ui, st, w, &id, &mut go, &mut act)
                } else {
                    cover(ui, st, w)
                };
                if changed {
                    w.touch();
                }
            });
        });
        match act {
            Some(Do::Pdf(plain)) => pdf = Some(plain),
            Some(a) => done(st, w, a),
            None => {}
        }
        };
        match &which {
            Some(id) => {
                w.with_guide(id, body);
                w.own_guide(id).map(|g| g.guide.setting.clone())
            }
            None => {
                body(w);
                None
            }
        }
    };
    if let Some(plain) = pdf {
        make_pdf(app, ui.ctx(), plain);
    }
    if let Some(id) = which.filter(|_| run) {
        let module = format!("{}{id}", modules::MINE);
        app.world.write().unwrap().open_module(&module);
        return crate::ui::campaign_files::follow(app, LinkClick::Page(format!("{module}/")));
    }
    // its own pages open here
    if let Some(Go::Link(LinkClick::Page(p))) = &go {
        if !p.contains('/') {
            return app.guide.go(Some(p.clone()));
        }
    }
    follow_from(app, go, setting.as_deref());
}

/// Go where a page leads. `setting` is the one of a guide that is no
/// campaign's: its entries may be in another than the one open.
pub fn follow_from(app: &mut DmApp, go: Option<Go>, setting: Option<&str>) {
    if let (Some(Go::Link(c)), true) = (&go, setting.is_some() || app.no_campaign) {
        let open = app.world.read().unwrap().campaign.setting.clone();
        let setting = setting.unwrap_or(&open);
        match c {
            LinkClick::Make(name) => return app.set_status(format!("Nothing is called {name} yet: make it in the setting, or a page with that title"), true),
            LinkClick::Entry(_) | LinkClick::Date(_) if setting != open => {
                if !app.no_campaign || setting.is_empty() {
                    return app.set_status("That is in the guide's setting, and this campaign isn't played there", true);
                }
                crate::ui::setting::switch_to(app, setting);
            }
            _ => {}
        }
    }
    follow_go(app, go);
}

pub fn follow_go(app: &mut DmApp, go: Option<Go>) {
    match go {
        Some(Go::Link(c)) => crate::ui::campaign_files::follow(app, c),
        Some(Go::Entry(Kind::Creature, id)) => app.jumps.go_to(vec![id]),
        Some(Go::Entry(kind, id)) => {
            app.view = crate::app::View::Content;
            crate::ui::content::open_entry(app, kind, &id);
        }
        None => {}
    }
}

fn done(st: &mut GuideUi, w: &mut World, act: Do) {
    let g = &mut w.campaign.guide;
    match act {
        Do::Page(p) => return st.go(p),
        Do::Pdf(_) => return, // `show` does that, without holding the world
        Do::Shift(id, how) => g.shift(&id, how),
        Do::Chapter => {
            let id = g.add_chapter("New chapter");
            st.go(Some(id));
            st.editing = true;
        }
        Do::Under(id) => {
            let new = g.add_under(&id, "New page");
            st.open.insert(id);
            st.go(new);
            st.editing = true;
        }
        Do::Delete(id) => {
            // the page before it is shown next
            let at = g.pages.iter().position(|p| p.id == id).unwrap_or(0);
            let next = at.checked_sub(1).map(|i| g.pages[i].id.clone());
            g.remove(&id);
            st.go(next);
        }
        Do::Fill(chapters) => {
            let n = w.guide_fill(&chapters);
            st.go(None);
            st.editing = false;
            st.note = Some((format!("{n} page{} added", if n == 1 { "" } else { "s" }), false));
        }
    }
    w.touch();
}

/// The table of contents, or the pages found.
fn contents(ui: &mut egui::Ui, st: &mut GuideUi, g: &Guide, act: &mut Option<Do>) {
    ui.add(theme::line_edit(&mut st.find).hint_text("🔍 Search the guide").desired_width(f32::INFINITY));
    let own = st.which.is_none();
    ui.horizontal_wrapped(|ui| {
        if ui.add(theme::primary("➕ Chapter")).clicked() {
            *act = Some(Do::Chapter);
        }
        if ui.add_enabled(!g.is_empty(), egui::Button::new(if own { "Fill from the campaign" } else { "Fill from the setting" })).on_hover_text(if own { "Chapters made of your setting, files, encounters and maps. Only what the guide doesn't have yet" } else { "Chapters made of its setting's entries and maps. Only what the guide doesn't have yet" }).clicked() {
            st.go(None);
            st.filling = Some(BTreeSet::new());
        }
    });
    ui.horizontal(|ui| {
        ui.add_enabled_ui(!g.is_empty() && st.making.is_none(), |ui| {
            ui.menu_button("📄 Make a PDF", |ui| {
                for (label, tip, plain) in [("Like a book", "Old paper, colored boxes and a red cover", false), ("On white, to save ink", "The same pages, for printing", true)] {
                    if ui.button(label).on_hover_text(tip).clicked() {
                        *act = Some(Do::Pdf(plain));
                        ui.close_menu();
                    }
                }
            }).response.on_hover_text("The whole guide as a book, for you: it has all your DM notes. Saved in the exports folder");
        });
    });
    pdf_made(ui, st);
    ui.add_space(4.0);
    theme::edge_scroll(ui, egui::ScrollArea::vertical().id_salt("guide_contents_list").auto_shrink([false, false]), |ui| {
        if st.find.trim().is_empty() && !g.is_empty() && theme::short_chip(ui, st.selected.is_none() && st.filling.is_none(), "Cover", 0.0).clicked() {
            *act = Some(Do::Page(None));
        }
        if let Some(id) = tree(ui, g, st.selected.as_ref(), &mut st.open, &st.find, &|_| "") {
            *act = Some(Do::Page(Some(id)));
        }
    });
}

/// The pages of a book, or those that have the words looked for. `sign` goes
/// before a title. Returns the one clicked.
pub fn tree(ui: &mut egui::Ui, g: &Guide, selected: Option<&String>, open: &mut BTreeSet<String>, find: &str, sign: &dyn Fn(&Page) -> &'static str) -> Option<String> {
    let mut picked = None;
    if !find.trim().is_empty() {
        let found = g.search(find);
        if found.is_empty() {
            ui.label(theme::muted("No page has that."));
        }
        for (id, line) in found.iter().take(100) {
            let title = g.page(id).map(|p| format!("{}{}", sign(p), title_of(p))).unwrap_or_default();
            if theme::short_chip(ui, selected == Some(id), &title, 0.0).clicked() {
                picked = Some(id.clone());
            }
            if !line.is_empty() {
                ui.add(egui::Label::new(theme::muted(line).small()).wrap());
            }
        }
        return picked;
    }
    // the way down to the open page always shows
    let mut way = BTreeSet::new();
    let mut at = selected.and_then(|id| g.pages.iter().position(|p| p.id == *id));
    while let Some(p) = at.and_then(|i| g.parent(i)) {
        way.insert(g.pages[p].id.clone());
        at = Some(p);
    }
    let mut i = 0;
    while i < g.pages.len() {
        let p = &g.pages[i];
        let family = g.family(i);
        let shown = way.contains(&p.id) || open.contains(&p.id);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.add_space(f32::from(p.depth) * 14.0);
            let (rect, r) = ui.allocate_exact_size(egui::vec2(14.0, 22.0), if family.len() > 1 { egui::Sense::click() } else { egui::Sense::hover() });
            if family.len() > 1 {
                let c = rect.center();
                let tri = if shown { [(-5.0, -3.0), (5.0, -3.0), (0.0, 4.0)] } else { [(-3.0, -5.0), (4.0, 0.0), (-3.0, 5.0)] };
                let color = if r.hovered() { theme::ORANGE } else { theme::MUTED };
                ui.painter().add(egui::Shape::convex_polygon(tri.map(|(x, y)| c + egui::vec2(x, y)).to_vec(), color, egui::Stroke::NONE));
                if r.on_hover_text(if shown { "Hide its pages" } else { "Show its pages" }).clicked() && !way.contains(&p.id) && !open.remove(&p.id) {
                    open.insert(p.id.clone());
                }
            }
            if theme::short_chip(ui, selected == Some(&p.id), &format!("{}{}", sign(p), title_of(p)), 0.0).clicked() {
                open.insert(p.id.clone());
                picked = Some(p.id.clone());
            }
        });
        i = if shown { i + 1 } else { family.end };
    }
    picked
}

pub fn title_of(p: &Page) -> String {
    if p.title.trim().is_empty() { "(no title)".into() } else { p.title.trim().into() }
}

fn say(ui: &mut egui::Ui, note: &Option<(String, bool)>) {
    if let Some((t, bad)) = note {
        ui.add(egui::Label::new(egui::RichText::new(t).color(if *bad { theme::BAD } else { theme::GOOD })).wrap());
    }
}

/// The chapters the campaign could fill.
fn fill(ui: &mut egui::Ui, st: &mut GuideUi, w: &World, act: &mut Option<Do>) {
    ui.set_max_width(WIDE);
    let own = st.which.is_none();
    crate::ui::heading(ui, if own { "Campaign Guide" } else { "Fill the guide" });
    if w.campaign.guide.is_empty() {
        ui.add(egui::Label::new(theme::muted("Your campaign's own book: write chapters and pages, and put creatures, places, maps and more in them. Only you see it. Start with an empty chapter, or let the app lay out what the campaign has.")).wrap());
        ui.add_space(4.0);
    }
    let layout = w.guide_layout();
    let off = st.filling.get_or_insert_with(BTreeSet::new);
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(theme::accent(if own { "From the campaign" } else { "From the setting" }).strong().size(16.0));
        if layout.is_empty() {
            ui.label(theme::muted(if !own && w.setting.is_none() { "This guide has no setting. Pick one on its cover to fill chapters from it." } else if !own && w.campaign.guide.pages.is_empty() { "The setting has nothing in it yet." } else if w.campaign.guide.is_empty() { "Nothing yet: it uses the setting's entries, the campaign's files, prepared encounters and maps." } else { "The guide has it all already." }));
        } else {
            ui.add(egui::Label::new(theme::muted("One page for each. A page shows the entry as it is now, so what you change there changes here, and you can write around it.")).wrap());
        }
        for (name, things) in &layout {
            let mut on = !off.contains(name);
            let names: Vec<String> = things.iter().take(12).filter_map(|t| w.thing_name(t)).collect();
            let more = if things.len() > 12 { format!(" and {} more", things.len() - 12) } else { String::new() };
            if ui.checkbox(&mut on, format!("{name} ({})", things.len())).on_hover_text(format!("{}{more}", names.join(", "))).changed() && !off.remove(name) {
                off.insert(name.clone());
            }
        }
        ui.horizontal(|ui| {
            let pick: Vec<String> = layout.iter().map(|(n, _)| n).filter(|n| !off.contains(*n)).cloned().collect();
            if !layout.is_empty() && ui.add_enabled(!pick.is_empty(), theme::primary("Add these chapters")).clicked() {
                *act = Some(Do::Fill(pick));
            }
            if w.campaign.guide.is_empty() {
                if ui.button("Start with an empty chapter").clicked() {
                    *act = Some(Do::Chapter);
                }
            } else if ui.button("Cancel").clicked() {
                *act = Some(Do::Page(None));
            }
        });
    });
}

/// Copy a dropped picture into the guide's folder.
fn drop_picture(ui: &egui::Ui, w: &World, note: &mut Option<(String, bool)>) -> Option<String> {
    let file = pictures::dropped(ui.ctx())?;
    let Some(dir) = w.pictures_of_guide() else {
        *note = Some(("Give the campaign a name first: its pictures are kept in its folder.".into(), true));
        return None;
    };
    // the name is written in the text, so without what the text uses
    let stem: String = file.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default().chars().map(|c| if matches!(c, '|' | '{' | '}') { '_' } else { c }).collect();
    match pictures::import(&file, &dir, stem.trim()) {
        Ok(name) => Some(name),
        Err(e) => {
            *note = Some((e, true));
            None
        }
    }
}

fn cover(ui: &mut egui::Ui, st: &mut GuideUi, w: &mut World) -> bool {
    ui.set_max_width(WIDE);
    let before = w.campaign.guide.clone();
    if let Some(name) = drop_picture(ui, w, &mut st.note) {
        w.campaign.guide.cover = name;
        st.note = None;
    }
    let pic = w.guide_picture(&w.campaign.guide.cover);
    let name = if st.which.is_some() { "its name".into() } else { w.campaign.name.clone() };
    let g = &mut w.campaign.guide;
    ui.label(theme::accent("Cover").strong().size(24.0));
    say(ui, &st.note);
    egui::Grid::new("guide_cover").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
        for (label, text, hint) in [("Title", &mut g.title, name.as_str()), ("Subtitle", &mut g.subtitle, "a line under it"), ("Written by", &mut g.author, "your name")] {
            ui.label(label);
            ui.add(theme::line_edit(text).hint_text(theme::muted(hint)).desired_width(420.0));
            ui.end_row();
        }
        if st.which.is_some() {
            ui.label("Setting");
            st.shelf.pick(ui, "guide_setting", &mut g.setting);
            ui.end_row();
        }
        ui.label("Picture");
        ui.horizontal(|ui| {
            if g.cover.is_empty() {
                ui.label(theme::muted("Drop a picture on the window."));
            } else {
                ui.label(&g.cover);
                if ui.small_button("Remove").on_hover_text("The file stays in the guide's folder").clicked() {
                    g.cover.clear();
                }
            }
        });
        ui.end_row();
    });
    if let Some(p) = pic {
        ui.add_space(6.0);
        picture(ui, &mut st.view.pics, &p, 460.0);
    }
    *g != before
}

fn picture(ui: &mut egui::Ui, pics: &mut Pics, path: &Path, tall: f32) {
    match pics.get(ui.ctx(), path) {
        Some(t) => {
            let s = t.size_vec2();
            let fit = (ui.available_width() / s.x).min(tall / s.y).min(1.0);
            ui.add(egui::Image::new(&t).fit_to_exact_size(s * fit).corner_radius(6.0));
        }
        None => {
            ui.colored_label(theme::BAD, format!("Can't open {}", path.display()));
        }
    }
}

/// One page, to read or to write. True when it changed.
fn page(ui: &mut egui::Ui, st: &mut GuideUi, w: &mut World, id: &str, go: &mut Option<Go>, act: &mut Option<Do>) -> bool {
    let Some(i) = w.campaign.guide.pages.iter().position(|p| p.id == id) else { return false };
    let mut p = w.campaign.guide.pages[i].clone();
    let links = Links::new(w.setting.as_ref(), &w.campaign.files, &w.library).with_pages(w.book_pages());
    let g = &w.campaign.guide;
    let side_by_side = st.editing && ui.available_width() >= 1000.0;
    if !side_by_side {
        ui.set_max_width(WIDE);
    }
    // where it is
    let mut above = Vec::new();
    let mut at = i;
    while let Some(up) = g.parent(at) {
        above.insert(0, up);
        at = up;
    }
    if !above.is_empty() {
        ui.horizontal_wrapped(|ui| {
            for up in above {
                if ui.add(egui::Label::new(theme::muted(format!("{} ›", title_of(&g.pages[up])))).sense(egui::Sense::click())).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    *act = Some(Do::Page(Some(g.pages[up].id.clone())));
                }
            }
        });
    }
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button(if st.editing { "✔ Done" } else { "✏ Edit" }).clicked() {
                st.editing = !st.editing;
                st.complete = None;
                st.adding = None;
                st.deleting = false;
                st.note = None;
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                if st.editing {
                    ui.add(theme::line_edit(&mut p.title).hint_text("the page's title").desired_width(ui.available_width().min(520.0)));
                } else {
                    ui.add(egui::Label::new(theme::accent(title_of(&p)).strong().size(24.0)).wrap());
                }
            });
        });
    });
    if st.editing {
        places(ui, st, g, i, act);
    }
    let dropped = drop_picture(ui, w, &mut st.note);
    say(ui, &st.note);
    ui.add_space(4.0);
    if st.editing {
        let w = &*w;
        tools(ui, st, w, &mut p, dropped);
        ui.add_space(4.0);
        ui.columns(if side_by_side { 2 } else { 1 }, |c| {
            theme::edge_scroll(&mut c[0], egui::ScrollArea::vertical().id_salt(("guide_write", id)).auto_shrink([false, false]), |ui| write(ui, st, &mut p, &links));
            if let Some(ui) = c.get_mut(1) {
                theme::edge_scroll(ui, egui::ScrollArea::vertical().id_salt(("guide_preview", id)).auto_shrink([false, false]), |ui| {
                    theme::card().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        st.view.show(ui, w, &p.text, &links, go, w.module_pictures(modules::OWN), None);
                    });
                });
            }
        });
    } else {
        if let Some(name) = dropped {
            let end = p.text.len();
            guide::put_in(&mut p.text, end, &Thing::new(What::Picture, &name).written());
            st.note = None;
        }
        if p.text.trim().is_empty() {
            let under = g.family(i).len() - 1;
            ui.label(theme::muted(if under == 0 { "Nothing written yet." } else { "Its pages:" }));
        }
        st.view.show(ui, w, &p.text, &links, go, w.module_pictures(modules::OWN), None);
        // a chapter lists what is in it
        let family = g.family(i);
        let depth = g.pages[i].depth;
        for q in g.pages[family.start + 1..family.end].iter().filter(|q| q.depth == depth + 1) {
            if ui.add(egui::Label::new(egui::RichText::new(format!("• {}", title_of(q))).color(theme::PC_BLUE)).sense(egui::Sense::click())).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                *act = Some(Do::Page(Some(q.id.clone())));
            }
        }
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            if let Some(b) = i.checked_sub(1).map(|b| &g.pages[b]) {
                if ui.button(format!("⏴ {}", title_of(b))).clicked() {
                    *act = Some(Do::Page(Some(b.id.clone())));
                }
            }
            if let Some(n) = g.pages.get(i + 1) {
                if ui.button(format!("{} ⏵", title_of(n))).clicked() {
                    *act = Some(Do::Page(Some(n.id.clone())));
                }
            }
        });
    }
    let changed = p != w.campaign.guide.pages[i];
    if changed {
        w.campaign.guide.pages[i] = p;
    }
    changed
}

/// Its place in the book, a page under it, and deleting it.
fn places(ui: &mut egui::Ui, st: &mut GuideUi, g: &Guide, i: usize, act: &mut Option<Do>) {
    let id = g.pages[i].id.clone();
    ui.horizontal_wrapped(|ui| {
        for (how, icon, tip) in [(Move::Up, "⏶", "Earlier in the book"), (Move::Down, "⏷", "Later in the book"), (Move::Out, "⏴", "Out, beside the page it is under"), (Move::In, "⏵", "In, under the page before it")] {
            if ui.add_enabled(g.can_move(&id, how), egui::Button::new(icon)).on_hover_text(format!("{tip}. Its own pages go with it")).clicked() {
                *act = Some(Do::Shift(id.clone(), how));
            }
        }
        if ui.button("➕ Page under it").clicked() {
            *act = Some(Do::Under(id.clone()));
        }
        let under = g.family(i).len() - 1;
        if st.deleting {
            let what = match under {
                0 => "Delete for good".to_string(),
                1 => "Delete it and the page under it for good".to_string(),
                n => format!("Delete it and the {n} pages under it for good"),
            };
            if ui.add(egui::Button::new(what).fill(theme::BAD)).clicked() {
                *act = Some(Do::Delete(id));
            }
            if ui.button("Cancel").clicked() {
                st.deleting = false;
            }
        } else if ui.button("🗑 Delete").on_hover_text("Only the page: what it shows from the app stays").clicked() {
            st.deleting = true;
        }
    });
}

/// The byte a character starts at.
fn byte(text: &str, chars: usize) -> usize {
    text.char_indices().nth(chars).map_or(text.len(), |(i, _)| i)
}

fn write(ui: &mut egui::Ui, st: &mut GuideUi, p: &mut Page, links: &Links) {
    let salt = format!("guide_{}", p.id);
    // the box's own id, as `link_edit_with` makes it
    st.text_box = Some(ui.make_persistent_id(("link_edit", salt.as_str())));
    let offer = |t: &str| {
        let mut v = names_like(links.lib(), t);
        v.extend(links.pages_like(t));
        v
    };
    link_edit_with(ui, &mut p.text, links.names(), &mut st.complete, &salt, "Write here. [[a name]] links an entry or a page, and creatures' names become links on their own. Drop a picture on the window to put it in.", 26, Some(&offer));
}

/// The buttons over the text box: they work where its cursor is, or at the
/// end of a text not clicked in yet.
fn tools(ui: &mut egui::Ui, st: &mut GuideUi, w: &World, p: &mut Page, dropped: Option<String>) {
    let state = st.text_box.and_then(|id| egui::text_edit::TextEditState::load(ui.ctx(), id));
    let at: Range<usize> = match state.as_ref().and_then(|s| s.cursor.char_range()) {
        Some(r) => {
            let (a, b) = (r.primary.index.min(r.secondary.index), r.primary.index.max(r.secondary.index));
            byte(&p.text, a)..byte(&p.text, b)
        }
        None => p.text.len()..p.text.len(),
    };
    let mut after = None;
    ui.horizontal_wrapped(|ui| {
        for (label, tip, mark) in [("Heading", "# in front of the line", "# "), ("Smaller", "A smaller heading: ## in front of the line", "## "), ("• List", "* in front of each line", "* "), ("Read aloud", "A box to read to the players: > in front of each line", "> "), ("DM box", "A box with an aside for you: ! in front of each line", "! ")] {
            if ui.button(label).on_hover_text(tip).clicked() {
                after = Some(guide::mark_lines(&mut p.text, at.clone(), mark));
            }
        }
        for (label, tip, star) in [("Bold", "**two stars** around the words", "**"), ("Italic", "*one star* around the words", "*")] {
            if ui.button(egui::RichText::new(label)).on_hover_text(tip).clicked() {
                after = Some(guide::mark_words(&mut p.text, at.clone(), star));
            }
        }
        if ui.button("Table").on_hover_text("Cells between | bars. The first row is its head").clicked() {
            after = Some(guide::put_in(&mut p.text, at.end, "| d6 | What happens |\n| 1 |  |\n| 2 |  |"));
        }
        if ui.button("Page break").on_hover_text("=== starts a new page in the PDF").clicked() {
            after = Some(guide::put_in(&mut p.text, at.end, "==="));
        }
        ui.menu_button("➕ From the app", |ui| {
            let mut pick = |ui: &mut egui::Ui, label: &'static str, kinds: &[What]| {
                if ui.button(label).clicked() {
                    let things = kinds.iter().flat_map(|k| w.guide_things(*k).into_iter().map(|t| (*k, t))).collect();
                    let basket = matches!(label, "Fight" | "Treasure").then(|| Basket { what: if label == "Fight" { What::Fight } else { What::Treasure }, name: String::new(), coins: String::new(), rows: Vec::new() });
                    st.adding = Some(Adding { label, find: String::new(), things, basket });
                    ui.close_menu();
                }
            };
            pick(ui, "Creature", &[What::Content(Kind::Creature)]);
            pick(ui, "NPC, place or other entry", &[What::Entry, What::File]);
            if st.which.is_none() {
                pick(ui, "Encounter", &[What::Encounter]);
            }
            pick(ui, "Fight", &[What::Content(Kind::Creature)]);
            pick(ui, "Treasure", &[What::Content(Kind::Item)]);
            if ui.button("XP").on_hover_text("XP for something other than creatures").clicked() {
                after = Some(guide::put_in(&mut p.text, at.end, "{{xp:100|What it is for}}"));
                ui.close_menu();
            }
            pick(ui, "Map", &[What::Map, What::WorldMap, What::BookMap]);
            pick(ui, "Picture", &[What::Picture]);
            ui.separator();
            for (label, k) in [("Item", Kind::Item), ("Spell", Kind::Spell), ("Race", Kind::Species), ("Class", Kind::Class), ("Subclass", Kind::Subclass), ("Background", Kind::Background), ("Feat", Kind::Feat), ("Setting feature", Kind::SettingFeature), ("Table, deck or rule", Kind::Extra)] {
                pick(ui, label, &[What::Content(k)]);
            }
        });
    });
    if let Some(name) = dropped {
        after = Some(guide::put_in(&mut p.text, at.end, &Thing::new(What::Picture, &name).written()));
        st.note = None;
    }
    if let Some(t) = picker(ui, &mut st.adding) {
        after = Some(guide::put_in(&mut p.text, at.end, &t.written()));
        st.adding = None;
    }
    if let Some(r) = after {
        let char_at = |b: usize| egui::text::CCursor::new(p.text[..b].chars().count());
        let mut s = state.unwrap_or_default();
        s.cursor.set_char_range(Some(egui::text::CCursorRange::two(char_at(r.start), char_at(r.end))));
        if let Some(id) = st.text_box {
            s.store(ui.ctx(), id);
            ui.memory_mut(|m| m.request_focus(id));
        }
    }
}

/// The box to find something in. Returns what was picked.
fn picker(ui: &mut egui::Ui, adding: &mut Option<Adding>) -> Option<Thing> {
    let a = adding.as_mut()?;
    let mut picked = None;
    let mut close = false;
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        let mut enter = false;
        ui.horizontal(|ui| {
            ui.label(theme::accent(a.label));
            let r = ui.add(theme::line_edit(&mut a.find).hint_text("its name").desired_width((ui.available_width() - 90.0).max(80.0)));
            enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            close = ui.button("Cancel").clicked();
        });
        if let Some(b) = &mut a.basket {
            ui.horizontal_wrapped(|ui| {
                ui.label("Called");
                ui.add(theme::line_edit(&mut b.name).hint_text(theme::muted(if b.what == What::Fight { "Ambush at the mill" } else { "Under the floorboards" })).desired_width(220.0));
                if b.what == What::Treasure {
                    ui.label("Coins");
                    ui.add(theme::line_edit(&mut b.coins).hint_text(theme::muted("2d6 gp, 40 sp")).desired_width(160.0));
                }
            });
            let mut gone = None;
            ui.horizontal_wrapped(|ui| {
                for (n, (_, name, count)) in b.rows.iter_mut().enumerate() {
                    ui.add(egui::DragValue::new(count).range(1..=100));
                    ui.label(format!("× {name}"));
                    if ui.small_button("✖").clicked() {
                        gone = Some(n);
                    }
                }
            });
            if let Some(n) = gone {
                b.rows.remove(n);
            }
            let ready = b.thing();
            if ui.add_enabled(ready.is_some(), theme::primary("Put it on the page")).clicked() {
                picked = ready;
            }
        }
        let find = a.find.trim().to_lowercase();
        let mut found: Vec<&(What, (String, String, String))> = a.things.iter().filter(|(_, (_, n, _))| { let n = n.to_lowercase(); find.split_whitespace().all(|f| n.contains(f)) }).collect();
        found.sort_by_key(|(_, (_, n, _))| !n.to_lowercase().starts_with(&find));
        if found.is_empty() {
            ui.label(theme::muted(match (a.things.is_empty(), a.label) {
                (true, "Picture") => "None yet: drop a picture on the window.",
                (true, _) => "There are none yet.",
                _ => "None by that name.",
            }));
        }
        ui.horizontal_wrapped(|ui| {
            for (n, (what, (id, name, from))) in found.iter().take(14).enumerate() {
                let shown = if from.is_empty() { name.clone() } else { format!("{name} ({})", if matches!(what, What::Entry | What::File) { type_label(from) } else { from.clone() }) };
                if ui.button(shown).clicked() || (enter && n == 0 && !find.is_empty()) {
                    match &mut a.basket {
                        Some(b) => {
                            match b.rows.iter_mut().find(|r| r.0 == *id) {
                                Some(r) => r.2 += 1,
                                None => b.rows.push((id.clone(), name.clone(), 1)),
                            }
                        }
                        None => picked = Some(Thing::new(*what, id)),
                    }
                }
            }
            if found.len() > 14 {
                ui.label(theme::muted(format!("and {} more", found.len() - 14)));
            }
        });
    });
    if close {
        *adding = None;
    }
    picked
}

// ------------------------------------------------------------ reading

struct Reader<'a> {
    w: &'a World,
    links: &'a Links<'a>,
    lines: &'a mut HashMap<String, Vec<(Piece, Mark)>>,
    pics: &'a mut Pics,
    go: &'a mut Option<Go>,
    /// The folder of the book's own pictures.
    folder: Option<PathBuf>,
    run: Option<(RunCx<'a>, &'a mut Option<(Thing, Act)>)>,
}

impl PageView {
    /// Draw a page's text. With `run`, things have buttons to use them.
    #[allow(clippy::too_many_arguments)]
    pub fn show(&mut self, ui: &mut egui::Ui, w: &World, text: &str, links: &Links, go: &mut Option<Go>, folder: Option<PathBuf>, run: Option<(RunCx, &mut Option<(Thing, Act)>)>) {
        if self.read.text != text || self.read.revision != w.revision {
            self.read = Cut { text: text.into(), revision: w.revision, blocks: guide::blocks(text), lines: HashMap::new() };
        }
        let mut r = Reader { w, links, lines: &mut self.read.lines, pics: &mut self.pics, go, folder, run };
        r.blocks(ui, &self.read.blocks);
    }
}

impl Reader<'_> {
    fn text(&mut self, ui: &mut egui::Ui, text: &str) {
        if text.trim().is_empty() {
            return;
        }
        let links = self.links;
        let pieces = self.lines.entry(text.to_string()).or_insert_with(|| guide::marks(text).into_iter().flat_map(|(t, m)| links.pieces(&t).into_iter().map(move |p| (p, m))).collect());
        // lines as close as in a book, not as far apart as buttons
        let tall = std::mem::replace(&mut ui.spacing_mut().interact_size.y, 18.0);
        if let Some(c) = marked_text(ui, pieces, &links.calendar(), links.names()) {
            *self.go = Some(Go::Link(c));
        }
        ui.spacing_mut().interact_size.y = tall;
    }

    fn blocks(&mut self, ui: &mut egui::Ui, blocks: &[Block]) {
        for (i, b) in blocks.iter().enumerate() {
            match b {
                Block::Heading(n, t) => {
                    ui.add_space(if i == 0 { 0.0 } else { 8.0 });
                    let t = egui::RichText::new(dnd_core::wikilinks::plain(t)).strong();
                    ui.add(egui::Label::new(match n {
                        1 => t.size(20.0).color(theme::ORANGE),
                        2 => t.size(17.0).color(theme::ORANGE),
                        _ => t.size(15.0),
                    }).wrap());
                }
                Block::Para(t) => {
                    self.text(ui, t);
                    ui.add_space(4.0);
                }
                Block::Item { number, text } => {
                    ui.horizontal_top(|ui| {
                        ui.add_space(8.0);
                        ui.label(theme::accent(if number.is_empty() { "•".to_string() } else { format!("{number}.") }));
                        ui.vertical(|ui| self.text(ui, text));
                    });
                }
                Block::ReadAloud(inside) => {
                    egui::Frame::new().fill(theme::CARD_HI).stroke(egui::Stroke::new(1.0_f32, theme::ORANGE_DIM)).corner_radius(4.0).inner_margin(12.0).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        self.blocks(ui, inside);
                    }).response.on_hover_text("To read to the players");
                }
                Block::Sidebar(inside) => {
                    let r = theme::card_hi().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        self.blocks(ui, inside);
                    }).response;
                    ui.painter().vline(r.rect.left() + 3.0, r.rect.shrink(8.0).y_range(), egui::Stroke::new(2.0_f32, theme::PC_BLUE));
                }
                Block::Table(rows) => self.table(ui, rows),
                Block::Thing(t) => self.thing(ui, t),
                Block::PageBreak => {
                    ui.label(theme::muted("page break").small());
                    ui.separator();
                }
            }
        }
    }

    fn table(&mut self, ui: &mut egui::Ui, rows: &[Vec<String>]) {
        let wide = rows.first().map_or(1, Vec::len).max(1);
        // a column of short cells (a die's numbers) needs little room
        let most: Vec<f32> = (0..wide).map(|c| rows.iter().map(|r| dnd_core::wikilinks::plain(&r[c]).chars().count()).max().unwrap_or(0).clamp(4, 40) as f32).collect();
        let all: f32 = most.iter().sum();
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            let gap = 10.0;
            let room = ui.available_width() - gap * (wide as f32 - 1.0);
            for (n, row) in rows.iter().enumerate() {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for (c, cell) in row.iter().enumerate() {
                        let w = room * most[c] / all;
                        ui.allocate_ui_with_layout(egui::vec2(w, 0.0), egui::Layout::top_down(egui::Align::LEFT), |ui| {
                            ui.set_width(w);
                            if n == 0 {
                                ui.add(egui::Label::new(theme::accent(dnd_core::wikilinks::plain(cell)).strong()).wrap());
                            } else {
                                self.text(ui, cell);
                            }
                        });
                    }
                });
                if n == 0 {
                    ui.separator();
                }
            }
        });
    }

    /// Something of the app's, as it is now.
    fn thing(&mut self, ui: &mut egui::Ui, t: &Thing) {
        let w = self.w;
        ui.add_space(4.0);
        // a module's pictures are its own
        let own_pic = std::path::Path::new(&t.id).file_name().and_then(|n| Some(self.folder.as_ref()?.join(n))).filter(|p| t.what == What::Picture && p.is_file());
        let name = if t.what == What::Picture { own_pic.as_ref().map(|_| t.id.clone()) } else { w.thing_name(t) };
        let mut show: Option<PathBuf> = None;
        let Some(name) = name else {
            let why = match t.what {
                What::Content(_) => "Not in your books",
                What::Picture => "No such picture in the guide's folder",
                What::Entry | What::Setting | What::WorldMap => "Not in this campaign's setting",
                What::BookMap => "No such map in your books",
                _ => "Not in the campaign any more",
            };
            ui.colored_label(theme::BAD, format!("{why}: {}", t.id));
            return;
        };
        let setting_dir = || Some(w.settings_dir.as_ref()?.join(&w.setting.as_ref()?.id));
        match t.what {
            What::Content(kind) => {
                if let (Kind::Creature, Some(c)) = (kind, w.library.creatures.get(&t.id)) {
                    crate::ui::stat_block::show(ui, c, &w.library);
                } else {
                    theme::card().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.add(egui::Label::new(theme::accent(&name).strong().size(18.0)).wrap());
                        ui.add(egui::Label::new(dnd_core::describe::describe(&w.library, kind, &t.id).unwrap_or_default()).wrap());
                    });
                }
                if ui.small_button("Open").on_hover_text(format!("See {name} on its own screen")).clicked() {
                    *self.go = Some(Go::Entry(kind, t.id.clone()));
                }
            }
            What::Setting => {
                if let Some(s) = &w.setting {
                    self.text(ui, &s.description);
                }
            }
            What::Entry => {
                if let Some(e) = w.setting.as_ref().and_then(|s| s.entity(&t.id)) {
                    let pic = setting_dir().filter(|_| !e.image.is_empty()).map(|d| d.join(&e.image)).filter(|p| p.is_file());
                    let found = w.campaign.file_on(&e.id).map(|f| f.findings.clone()).unwrap_or_default();
                    show = pic.clone();
                    self.entry(ui, &name, &e.kind, pic, &e.description, &e.dm_notes, &found, &e.statblock, LinkClick::Entry(e.id.clone()));
                }
            }
            What::File => {
                if let Some(f) = w.campaign.file(&t.id) {
                    self.entry(ui, &name, &f.kind, None, &f.description, "", &f.findings, &f.statblock, LinkClick::File(f.id.clone()));
                }
            }
            What::Map => {
                if let Some(m) = w.map_by_id(&t.id) {
                    self.titled(ui, &name, &format!("{} × {} squares", m.width, m.height));
                    match w.map_picture(m) {
                        Some(p) => picture(ui, self.pics, &p, 640.0),
                        None => { ui.label(theme::muted("Drawn on the Map screen, without a picture.")); }
                    }
                }
            }
            What::WorldMap => {
                self.titled(ui, &name, "");
                if let Some(p) = w.setting.as_ref().and_then(|s| s.maps.iter().find(|m| m.id == t.id)).and_then(|m| Some(setting_dir()?.join(&m.image))) {
                    picture(ui, self.pics, &p, 640.0);
                    show = Some(p);
                }
            }
            What::BookMap => {
                if let Some(m) = w.book_map(&t.id) {
                    self.titled(ui, &name, &format!("{} × {} squares · {}", m.map.width, m.map.height, m.book));
                    if let Some(p) = &m.image_path {
                        picture(ui, self.pics, p, 640.0);
                    }
                }
            }
            What::Fight => {
                let foes = modules::counted(&t.id).into_iter().map(|(id, n)| (w.library.creatures.get(&id).map_or(format!("{id} (not in your books)"), |c| c.name.clone()), Some(id), n)).collect();
                self.fight(ui, &name, "Fight", foes, "");
            }
            What::Treasure => {
                theme::card().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.add(egui::Label::new(theme::accent(&name).strong().size(18.0)).wrap());
                    ui.add(egui::Label::new(modules::treasure_words(&t.id, &w.library).join(", ")).wrap());
                });
            }
            What::Xp => {
                ui.horizontal_wrapped(|ui| {
                    ui.label(theme::accent(format!("{} XP", t.id)).strong());
                    ui.label(&t.caption);
                });
            }
            What::Encounter => {
                if let Some(e) = w.future_named(&t.id) {
                    self.encounter(ui, &name, e);
                }
            }
            What::Picture => {
                if let Some(p) = own_pic {
                    picture(ui, self.pics, &p, 640.0);
                    show = Some(p);
                }
            }
        }
        let named = matches!(t.what, What::Fight | What::Treasure | What::Xp);
        let title = if t.caption.is_empty() || named { if t.what == What::Picture { "a picture".into() } else { name } } else { t.caption.clone() };
        self.buttons(ui, t, title, show);
        if !t.caption.is_empty() && !named {
            ui.add(egui::Label::new(theme::muted(&t.caption).italics()).wrap());
        }
        ui.add_space(4.0);
    }

    /// What can be done with it while the page is run.
    fn buttons(&mut self, ui: &mut egui::Ui, t: &Thing, title: String, show: Option<PathBuf>) {
        let Some((cx, act)) = &mut self.run else { return };
        let mut list: Vec<(&str, &str, Act)> = Vec::new();
        match t.what {
            What::Fight | What::Encounter => {
                list.push(("⚔ Run it now", "Makes it the current encounter, with the party in it", Act::Fight { now: true }));
                list.push(("Keep for later", "Puts it on Encounters, under Future", Act::Fight { now: false }));
            }
            What::Content(Kind::Creature) => list.push(("⚔ Add to the fight", "One more in the current encounter", Act::AddOne)),
            What::Content(Kind::Item) | What::Treasure => list.push(("💰 To Treasure", "Rolls its dice, and puts it with what was found on Treasure, to hand out", Act::Treasure)),
            What::Map | What::BookMap => {
                list.push(("▶ Put in play", "Moves the party to this map", Act::Play));
                if t.what == What::BookMap {
                    list.push(("Add to the shelf", "Puts a copy with the campaign's maps, to prepare it", Act::Shelf));
                }
            }
            What::Xp => list.push(("To the XP box", "Puts it in the newest session's XP box", Act::Xp)),
            _ => {}
        }
        if let Some(p) = show {
            list.push(("👁 Show to players", "They see the picture until you stop it", Act::Show(title, p)));
        }
        if list.is_empty() {
            return;
        }
        let used = cx.used.contains(&modules::used_key(cx.page, t));
        ui.horizontal_wrapped(|ui| {
            for (label, tip, a) in list {
                if ui.button(label).on_hover_text(tip).clicked() {
                    **act = Some((t.clone(), a));
                }
            }
            if used {
                ui.label(egui::RichText::new("✔ used").color(theme::GOOD)).on_hover_text("You used this already. You can again.");
            }
        });
    }

    fn titled(&self, ui: &mut egui::Ui, name: &str, sub: &str) {
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new(name).strong().size(16.0));
            ui.label(theme::muted(sub));
        });
    }

    /// An entry of the setting or the campaign.
    #[allow(clippy::too_many_arguments)]
    fn entry(&mut self, ui: &mut egui::Ui, name: &str, kind: &str, pic: Option<PathBuf>, about: &str, notes: &str, found: &str, block: &str, open: LinkClick) {
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("Open").on_hover_text("See or change the entry").clicked() {
                        *self.go = Some(Go::Link(open));
                    }
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.label(theme::accent(name).strong().size(18.0));
                        ui.label(theme::muted(type_label(kind)));
                    });
                });
            });
            if let Some(p) = pic {
                picture(ui, self.pics, &p, 340.0);
            }
            self.text(ui, about.trim());
            for (label, text) in [("DM notes", notes), ("In this campaign", found)] {
                if !text.trim().is_empty() {
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new(label).strong());
                    self.text(ui, text.trim());
                }
            }
            if let Some(c) = self.w.library.creatures.get(block) {
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(theme::muted("Stat block:"));
                    if ui.small_button(&c.name).clicked() {
                        *self.go = Some(Go::Entry(Kind::Creature, block.to_string()));
                    }
                });
            }
        });
    }

    fn encounter(&mut self, ui: &mut egui::Ui, name: &str, e: &dnd_core::model::Encounter) {
        let mut foes: Vec<(String, Option<String>, u32)> = Vec::new();
        for c in &e.combatants {
            let (n, id) = match &c.kind {
                CombatantKind::Pc { .. } => continue,
                CombatantKind::Creature { template } => (self.w.library.creatures.get(template).map_or(c.name.clone(), |b| b.name.clone()), Some(template.clone())),
                CombatantKind::Custom => (c.name.clone(), None),
            };
            match foes.iter_mut().find(|f| f.0 == n && f.1 == id) {
                Some(f) => f.2 += 1,
                None => foes.push((n, id, 1)),
            }
        }
        self.fight(ui, name, "Encounter", foes, &e.notes);
    }

    fn fight(&mut self, ui: &mut egui::Ui, name: &str, what: &str, foes: Vec<(String, Option<String>, u32)>, notes: &str) {
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(theme::accent(name).strong().size(18.0));
                ui.label(theme::muted(what));
            });
            ui.horizontal_wrapped(|ui| {
                for (n, id, count) in &foes {
                    let shown = if *count > 1 { format!("{count} × {n}") } else { n.clone() };
                    match id.as_ref().filter(|id| self.w.library.creatures.contains_key(*id)) {
                        Some(id) => {
                            if ui.button(shown).clicked() {
                                *self.go = Some(Go::Entry(Kind::Creature, id.clone()));
                            }
                        }
                        None => { ui.label(shown); }
                    }
                }
                if foes.is_empty() {
                    ui.label(theme::muted("No creatures in it yet."));
                }
            });
            self.text(ui, notes.trim());
        });
    }
}
