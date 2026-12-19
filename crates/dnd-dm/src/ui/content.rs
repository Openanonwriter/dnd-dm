//! Content library: browse everything, edit with forms, autosave to TOML.
//!
//! Base pack files are treated as read-only; editing one writes an override
//! with the same id into the homebrew pack. Homebrew files are edited in
//! place (single-entry files are overwritten, multi-entry files are patched).

use crate::app::DmApp;
use crate::ui::editors;
use crate::ui::theme::{self, section};
use dnd_core::library::entry_to_toml;
use dnd_core::{Entry, Kind};
use eframe::egui;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const SAVE_DELAY: Duration = Duration::from_millis(900);

#[derive(Default)]
pub struct ContentState {
    pub kind: Option<Kind>,
    pub filter: String,
    pub selected: Option<String>,
    /// Working copy being edited.
    pub draft: Option<Entry>,
    /// Last version written to disk.
    pub saved: Option<Entry>,
    /// Previous frame, to detect edits.
    pub prev: Option<Entry>,
    pub last_edit: Option<Instant>,
    pub error: String,
    pub info: String,
    pub new_name: String,
    pub new_id: String,
    pub show_toml: bool,
    pub confirm_delete: bool,
    /// The book new entries go in: a folder in `homebrew/Optional/`.
    pub book: String,
    /// The name typed for a new book.
    pub new_book: String,
    /// The Tokens tab is open instead of a kind's list.
    pub tokens: bool,
    /// Where tokens dropped on the Tokens tab go: the book's name ("" for
    /// Homebrew), the sub-folder of its tokens folder, and the size put on
    /// the end of their names ("" to leave the names as they are).
    pub token_book: String,
    pub token_group: String,
    pub token_size: String,
    /// The tokens added by the last drop.
    pub token_added: Vec<PathBuf>,
    /// Loaded pictures of entries (a book's art).
    pub pictures: crate::ui::tarot::Textures,
    /// Which of the entry's pictures is shown big.
    pub picture: usize,
    /// Which picture a file dropped on the window goes to.
    pub pic_slot: crate::ui::pictures::Slot,
    /// An extra's entries drawn out of its deck (their places).
    pub extra_out: Vec<usize>,
    /// The extra's entry last drawn, rolled or picked, and how.
    pub extra_pick: Option<(usize, String)>,
}

/// The Tokens tab: where each book keeps its token pictures, and what is
/// in them. The map draws creatures with them (`World::token_of`).
fn tokens_tab(app: &mut DmApp, ui: &mut egui::Ui) {
    let homebrew = homebrew_dir(app);
    let optional = optional_dir(&homebrew);
    let mut places: Vec<(String, PathBuf)> = vec![("Homebrew".to_string(), homebrew.clone())];
    places.extend(list_books(&optional).into_iter().map(|(folder, name)| (name, optional.join(folder))));
    let tokens: Vec<dnd_core::tokens::Token> = app.world.read().unwrap().library.tokens.values().cloned().collect();
    section(ui, "Token folders");
    ui.label(theme::muted("Put token pictures (PNG, WebP or JPEG) in a book's tokens folder, or drop them on this window (see Add tokens below). Sub-folders are fine, such as tokens/creatures and tokens/players. A size at the end of a name (Dingpot_Tiny) is read as the token's size."));
    ui.add_space(4.0);
    let mut reload = false;
    egui::Grid::new("token_places").num_columns(3).spacing([12.0, 4.0]).striped(true).show(ui, |ui| {
        for (name, dir) in &places {
            let folder = dir.join(dnd_core::tokens::TOKENS_FOLDER);
            let n = tokens.iter().filter(|t| t.path.starts_with(&folder)).count();
            ui.label(name);
            ui.label(theme::muted(if folder.is_dir() { format!("{n} token{}", if n == 1 { "" } else { "s" }) } else { "no folder yet".to_string() }));
            if ui.button(if folder.is_dir() { "📂 Open folder" } else { "📁 Make folder" }).on_hover_text(folder.display().to_string()).clicked() {
                match std::fs::create_dir_all(&folder) {
                    Ok(()) => {
                        let _ = open::that(&folder);
                        reload = true;
                    }
                    Err(e) => app.content.error = format!("Couldn't make {}: {e}", folder.display()),
                }
            }
            ui.end_row();
        }
    });
    ui.horizontal(|ui| {
        if ui.button("🔄 Reload").on_hover_text("Read the token folders again after adding pictures").clicked() {
            reload = true;
        }
        if !app.content.error.is_empty() {
            ui.colored_label(theme::BAD, &app.content.error);
        }
    });
    // tokens dropped on the window go to the chosen book and sub-folder
    let place = places.iter().find(|(n, _)| *n == app.content.token_book).unwrap_or(&places[0]).clone();
    let dropped: Vec<PathBuf> = ui.ctx().input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
    if !dropped.is_empty() {
        let folder = place.1.join(dnd_core::tokens::TOKENS_FOLDER);
        let mut added = Vec::new();
        let mut bad = Vec::new();
        for f in &dropped {
            match dnd_core::tokens::add_token(f, &folder, &app.content.token_group, &app.content.token_size) {
                Ok(p) => added.push(p),
                Err(e) => bad.push(e),
            }
        }
        app.content.error = bad.join("; ");
        if !added.is_empty() {
            app.content.token_added = added;
            reload = true;
        }
    }
    if reload {
        app.world.write().unwrap().reload_content();
    }
    section(ui, "Add tokens");
    let hovering = ui.ctx().input(|i| !i.raw.hovered_files.is_empty());
    egui::Frame::group(ui.style()).stroke(egui::Stroke::new(if hovering { 2.0_f32 } else { 1.0 }, if hovering { theme::ORANGE } else { theme::CARD_HI })).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(if hovering { egui::RichText::new("Let go to add them").color(theme::ORANGE).strong() } else { egui::RichText::new("Drop token pictures (PNG, WebP or JPEG) on this window. Several at once is fine.") });
        ui.label(theme::muted("They are copied as they are, keeping see-through edges. A file already there is never written over."));
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.label("Into");
            egui::ComboBox::from_id_salt("token_book").selected_text(&place.0).show_ui(ui, |ui| {
                for (name, _) in &places {
                    let v = if name == &places[0].0 { String::new() } else { name.clone() };
                    ui.selectable_value(&mut app.content.token_book, v, name);
                }
            });
            ui.label("sub-folder");
            ui.add(egui::TextEdit::singleline(&mut app.content.token_group).hint_text("none").desired_width(140.0));
            // the sub-folders this book already has, to pick from
            let folder = place.1.join(dnd_core::tokens::TOKENS_FOLDER);
            let mut groups: Vec<String> = tokens.iter().filter(|t| t.path.starts_with(&folder) && !t.group.is_empty()).map(|t| t.group.clone()).collect();
            groups.sort();
            groups.dedup();
            for g in groups {
                let on = app.content.token_group == g;
                if ui.selectable_label(on, &g).clicked() {
                    app.content.token_group = if on { String::new() } else { g };
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("Size");
            let shown = if app.content.token_size.is_empty() { "From the file name".to_string() } else { app.content.token_size.clone() };
            egui::ComboBox::from_id_salt("token_size").selected_text(shown).show_ui(ui, |ui| {
                ui.selectable_value(&mut app.content.token_size, String::new(), "From the file name");
                for s in dnd_core::tokens::SIZES {
                    ui.selectable_value(&mut app.content.token_size, s.to_string(), s);
                }
            });
            ui.label(theme::muted(if app.content.token_size.is_empty() {
                "a name ending in a size (Imp_Tiny) gives the token's size"
            } else {
                "put on the end of names that don't give a size already"
            }));
        });
        if !app.content.token_added.is_empty() {
            ui.add_space(6.0);
            let n = app.content.token_added.len();
            ui.label(theme::muted(format!("Added {n} token{}:", if n == 1 { "" } else { "s" })));
            ui.horizontal_wrapped(|ui| {
                for p in app.content.token_added.clone() {
                    ui.vertical(|ui| {
                        match app.content.pictures.get(ui.ctx(), &p) {
                            Some(tex) => {
                                let s = tex.size_vec2();
                                let fit = (64.0 / s.x).min(64.0 / s.y);
                                ui.add(egui::Image::new(&tex).fit_to_exact_size(s * fit));
                            }
                            None => {
                                ui.colored_label(theme::BAD, "can't show it");
                            }
                        }
                        ui.label(theme::muted(p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default())).on_hover_text(p.display().to_string());
                    });
                }
            });
        }
    });
    section(ui, &format!("Tokens ({})", tokens.len()));
    let filter = app.content.filter.to_lowercase();
    theme::edge_scroll(ui, egui::ScrollArea::vertical(), |ui| {
        egui::Grid::new("token_list").num_columns(4).spacing([12.0, 2.0]).striped(true).show(ui, |ui| {
            for t in tokens.iter().filter(|t| filter.is_empty() || t.name.to_lowercase().contains(&filter) || t.group.to_lowercase().contains(&filter)) {
                let book = places.iter().filter(|(_, d)| t.path.starts_with(d)).max_by_key(|(_, d)| d.components().count()).map(|(n, _)| n.as_str()).unwrap_or("");
                ui.label(&t.name).on_hover_text(t.path.display().to_string());
                ui.label(theme::muted(&t.group));
                ui.label(theme::muted(&t.size));
                ui.label(theme::muted(book));
                ui.end_row();
            }
        });
    });
}

pub fn homebrew_dir(app: &DmApp) -> PathBuf {
    app.paths.content_dirs.last().cloned().unwrap_or_else(|| app.paths.root.join("homebrew"))
}

/// The folder of optional books inside the homebrew pack: books players turn
/// on themselves (its `pack.toml` says `optional = true`).
pub fn optional_dir(homebrew: &Path) -> PathBuf {
    homebrew.join("Optional")
}

const OPTIONAL_PACK: &str = "# Books players turn on themselves (Kickstarter supplements, a friend's homebrew).\n\
# Each book is a folder in here with a pack.toml naming it; the DM app's Content tab makes them.\n\
# On the phone a book stays out of the builder and Browse until the player ticks\n\
# it under Homebrew -> Optional books. The DM still decides what a campaign allows.\n\
name = \"Optional\"\ndescription = \"Books players turn on themselves.\"\noptional = true\n";

/// The books in the optional folder, as (folder, name), by name: each
/// folder with a `pack.toml`, named by it (the folder's name without one).
pub fn list_books(optional: &Path) -> Vec<(String, String)> {
    let Ok(rd) = std::fs::read_dir(optional) else { return Vec::new() };
    let mut books: Vec<(String, String)> = rd
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.join("pack.toml").is_file())
        .filter_map(|p| {
            let folder = p.file_name()?.to_string_lossy().to_string();
            let info: Option<dnd_core::library::PackInfo> = std::fs::read_to_string(p.join("pack.toml")).ok().and_then(|t| toml::from_str(&t).ok());
            let name = info.map(|i| i.name.trim().to_string()).filter(|n| !n.is_empty()).unwrap_or_else(|| folder.clone());
            Some((folder, name))
        })
        .collect();
    books.sort_by_key(|(_, n)| n.to_lowercase());
    books
}

/// Make a book in the optional folder (and the folder, the first time):
/// its folder, from the name, and a `pack.toml` with the name. Returns the
/// folder's name.
pub fn create_book(optional: &Path, name: &str) -> anyhow::Result<String> {
    let folder = dnd_core::Character::slug(name.trim());
    create_book_in(optional, &folder, name, None)?;
    Ok(folder)
}

/// Make a book in the optional folder under the folder name given; with
/// `setting`, its `pack.toml` says the book belongs to that world.
pub fn create_book_in(optional: &Path, folder: &str, name: &str, setting: Option<&str>) -> anyhow::Result<()> {
    let name = name.trim();
    anyhow::ensure!(!name.is_empty(), "give the book a name");
    anyhow::ensure!(!folder.is_empty(), "the book's name needs a letter or number");
    std::fs::create_dir_all(optional)?;
    if !optional.join("pack.toml").is_file() {
        std::fs::write(optional.join("pack.toml"), OPTIONAL_PACK)?;
    }
    let dir = optional.join(folder);
    anyhow::ensure!(!dir.exists(), "there is a book in {folder} already");
    std::fs::create_dir_all(&dir)?;
    let mut pack = toml::Table::new();
    pack.insert("name".into(), toml::Value::String(name.to_string()));
    if let Some(s) = setting {
        pack.insert("setting".into(), toml::Value::String(s.to_string()));
    }
    std::fs::write(dir.join("pack.toml"), toml::to_string(&pack)?)?;
    Ok(())
}

/// What one entry of a kind is called ("spell").
pub fn one_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Species => "race",
        Kind::Class => "class",
        Kind::Subclass => "subclass",
        Kind::Background => "background",
        Kind::Item => "item",
        Kind::Feat => "feat",
        Kind::Spell => "spell",
        Kind::Creature => "creature",
        Kind::SettingFeature => "setting feature",
        Kind::Extra => "extra",
    }
}

/// Make a blank entry in a book of the optional folder and open it on the
/// Content tab (the id comes from the name). Returns the file it went in.
pub fn create_in_book(app: &mut DmApp, book: &str, kind: Kind, name: &str, id: &str) -> Result<PathBuf, String> {
    let name = name.trim();
    let id = dnd_core::Character::slug(if id.trim().is_empty() { name } else { id.trim() });
    if name.is_empty() || id.is_empty() {
        return Err("give it a name".into());
    }
    if app.world.read().unwrap().library.get(kind, &id).is_some() {
        return Err(format!("id '{id}' already exists — pick another id"));
    }
    let path = new_entry_path(&optional_dir(&homebrew_dir(app)), book, kind, &id);
    write_entry(&path, &editors::blank(kind, &id, name)).map_err(|e| e.to_string())?;
    app.world.write().unwrap().reload_content();
    open_entry(app, kind, &id);
    Ok(path)
}

/// Show an entry on the Content tab.
pub fn open_entry(app: &mut DmApp, kind: Kind, id: &str) {
    app.content.kind = Some(kind);
    select(app, kind, id);
    app.view = crate::app::View::Content;
}

/// Where a new entry of a book is written: the book's folder, then the
/// kind's folder (`Optional/moth_book/spells/moonbeam_ii.toml`).
pub fn new_entry_path(optional: &Path, book: &str, kind: Kind, id: &str) -> PathBuf {
    optional.join(book).join(kind.folder()).join(format!("{id}.toml"))
}

fn in_homebrew(app: &DmApp, p: &Path) -> bool {
    p.starts_with(homebrew_dir(app))
}

/// Where an edit of this entry gets written, and whether it is an override of base content.
fn save_target(app: &DmApp, kind: Kind, id: &str) -> (PathBuf, bool) {
    let w = app.world.read().unwrap();
    if let Some(src) = w.library.source_of(kind, id) {
        if in_homebrew(app, src) {
            return (src.clone(), false);
        }
    }
    (homebrew_dir(app).join(kind.folder()).join(format!("{id}.toml")), true)
}

/// Write `entry` to `path`. Multi-entry files are patched in place.
fn write_entry(path: &Path, entry: &Entry) -> anyhow::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    if stem == entry.id() || !path.exists() {
        std::fs::write(path, entry_to_toml(entry)?)?;
        return Ok(());
    }
    // multi-entry file: replace the matching element
    let text = std::fs::read_to_string(path)?;
    let mut table: toml::Table = toml::from_str(&text)?;
    let key = if table.contains_key("entries") { "entries".to_string() } else { entry.kind().folder().to_string() };
    let value: toml::Value = toml::from_str(&entry_to_toml(entry)?)?;
    let mut replaced = false;
    if let Some(arr) = table.get_mut(&key).and_then(|v| v.as_array_mut()) {
        for v in arr.iter_mut() {
            if v.get("id").and_then(|i| i.as_str()) == Some(entry.id()) {
                *v = value.clone();
                replaced = true;
                break;
            }
        }
        if !replaced {
            arr.push(value);
        }
    } else {
        // not a multi-entry file after all; overwrite
        std::fs::write(path, entry_to_toml(entry)?)?;
        return Ok(());
    }
    std::fs::write(path, toml::to_string_pretty(&table)?)?;
    Ok(())
}

fn remove_entry(path: &Path, entry: &Entry) -> anyhow::Result<()> {
    let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    if stem == entry.id() {
        std::fs::remove_file(path)?;
        return Ok(());
    }
    let text = std::fs::read_to_string(path)?;
    let mut table: toml::Table = toml::from_str(&text)?;
    let key = if table.contains_key("entries") { "entries".to_string() } else { entry.kind().folder().to_string() };
    if let Some(arr) = table.get_mut(&key).and_then(|v| v.as_array_mut()) {
        arr.retain(|v| v.get("id").and_then(|i| i.as_str()) != Some(entry.id()));
    }
    std::fs::write(path, toml::to_string_pretty(&table)?)?;
    Ok(())
}

/// Save the draft now if it differs from what is on disk.
pub fn flush(app: &mut DmApp) {
    let (Some(draft), Some(saved)) = (app.content.draft.clone(), app.content.saved.clone()) else { return };
    if draft == saved {
        return;
    }
    let (path, override_base) = save_target(app, draft.kind(), draft.id());
    match write_entry(&path, &draft) {
        Ok(()) => {
            app.world.write().unwrap().reload_content();
            app.content.saved = Some(draft);
            app.content.error.clear();
            app.content.info = if override_base {
                format!("Saved as homebrew override: {}", path.display())
            } else {
                format!("Saved: {}", path.display())
            };
        }
        Err(e) => app.content.error = format!("Save failed: {e:#}"),
    }
}

fn select(app: &mut DmApp, kind: Kind, id: &str) {
    flush(app);
    let e = app.world.read().unwrap().library.get(kind, id);
    app.content.selected = Some(id.to_string());
    app.content.draft = e.clone();
    app.content.saved = e.clone();
    app.content.prev = e;
    app.content.last_edit = None;
    app.content.error.clear();
    app.content.info.clear();
    app.content.confirm_delete = false;
    app.content.picture = 0;
    app.content.pic_slot = Default::default();
    app.content.extra_out.clear();
    app.content.extra_pick = None;
}

pub fn show(app: &mut DmApp, ui: &mut egui::Ui) {
    let kind = app.content.kind.unwrap_or(Kind::Species);
    app.content.kind = Some(kind);

    // kind tabs
    ui.horizontal_wrapped(|ui| {
        for k in Kind::ALL {
            let n = app.world.read().unwrap().library.count(k);
            let selected = kind == k && !app.content.tokens;
            let text = egui::RichText::new(format!("{}  {n}", k.label())).color(if selected { egui::Color32::BLACK } else { theme::TEXT });
            if ui.add(egui::Button::new(text).fill(if selected { theme::ORANGE } else { theme::CARD_HI })).clicked() && !selected {
                flush(app);
                app.content.tokens = false;
                app.content.kind = Some(k);
                app.content.selected = None;
                app.content.draft = None;
                app.content.saved = None;
                app.content.prev = None;
            }
        }
        // token pictures for the map: not entries, but kept by the books too
        let n = app.world.read().unwrap().library.tokens.len();
        let on = app.content.tokens;
        let text = egui::RichText::new(format!("Tokens  {n}")).color(if on { egui::Color32::BLACK } else { theme::TEXT });
        if ui.add(egui::Button::new(text).fill(if on { theme::ORANGE } else { theme::CARD_HI })).clicked() && !on {
            flush(app);
            app.content.tokens = true;
            app.content.error.clear();
        }
    });
    if app.content.tokens {
        tokens_tab(app, ui);
        return;
    }
    let kind = app.content.kind.unwrap();

    // autosave of the draft
    if let (Some(d), Some(p)) = (&app.content.draft, &app.content.prev) {
        if d != p {
            app.content.last_edit = Some(Instant::now());
            app.content.prev = app.content.draft.clone();
        }
    }
    if let Some(t) = app.content.last_edit {
        if t.elapsed() >= SAVE_DELAY {
            flush(app);
            app.content.last_edit = None;
        }
    }

    egui::SidePanel::left("content_list").resizable(true).default_width(270.0).frame(egui::Frame::new().fill(theme::BG).inner_margin(8.0)).show_inside(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(theme::accent("🔍"));
            ui.add(crate::ui::theme::line_edit(&mut app.content.filter).desired_width(f32::INFINITY).hint_text("filter by name or id"));
        });
        // the new-entry box first, at the bottom, so the list above scrolls instead of
        // pushing it out of a short window
        egui::TopBottomPanel::bottom("content_new").frame(egui::Frame::new().fill(theme::BG)).show_separator_line(false).show_inside(ui, |ui| {
            ui.separator();
            let one = one_name(kind);
            section(ui, &format!("New {one}"));
            // every new entry goes in a book: a folder of homebrew/Optional, which players turn on themselves
            let optional = optional_dir(&homebrew_dir(app));
            let books = list_books(&optional);
            if !books.iter().any(|(f, _)| *f == app.content.book) {
                app.content.book = books.first().map(|(f, _)| f.clone()).unwrap_or_default();
            }
            let shown = books.iter().find(|(f, _)| *f == app.content.book).map(|(_, n)| n.clone()).unwrap_or_else(|| "— make a book first —".into());
            ui.horizontal(|ui| {
                ui.label("Book");
                egui::ComboBox::from_id_salt("content_book").selected_text(shown).width(ui.available_width()).show_ui(ui, |ui| {
                    for (folder, name) in &books {
                        ui.selectable_value(&mut app.content.book, folder.clone(), name);
                    }
                });
            });
            ui.horizontal(|ui| {
                let make = ui.button("New book").clicked();
                let typed = ui.add(crate::ui::theme::line_edit(&mut app.content.new_book).hint_text("its name").desired_width(f32::INFINITY));
                if (make || (typed.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))) && !app.content.new_book.trim().is_empty() {
                    match create_book(&optional, &app.content.new_book) {
                        Ok(folder) => {
                            app.content.info = format!("Made the book {} in {}", app.content.new_book.trim(), optional.join(&folder).display());
                            app.content.book = folder;
                            app.content.new_book.clear();
                            app.world.write().unwrap().reload_content();
                        }
                        Err(e) => app.content.error = e.to_string(),
                    }
                }
            });
            ui.add(crate::ui::theme::line_edit(&mut app.content.new_name).hint_text("Name").desired_width(f32::INFINITY));
            ui.add(crate::ui::theme::line_edit(&mut app.content.new_id).hint_text("id (auto from name)").desired_width(f32::INFINITY));
            if ui.add_enabled(!app.content.book.is_empty(), theme::primary("➕ Create")).clicked() && !app.content.new_name.trim().is_empty() {
                let (book, name, id) = (app.content.book.clone(), app.content.new_name.clone(), app.content.new_id.clone());
                match create_in_book(app, &book, kind, &name, &id) {
                    Ok(path) => {
                        app.content.new_name.clear();
                        app.content.new_id.clear();
                        app.content.info = format!("Created {}", path.display());
                    }
                    Err(e) => app.content.error = e,
                }
            }
        });
        let (list, hb): (Vec<(String, String)>, Vec<bool>) = {
            let w = app.world.read().unwrap();
            let list = w.library.list(kind);
            let hb = list.iter().map(|(id, _)| w.library.source_of(kind, id).map(|p| in_homebrew(app, p)).unwrap_or(false)).collect();
            (list, hb)
        };
        let filter = app.content.filter.to_lowercase();
        let mut to_select: Option<String> = None;
        theme::edge_scroll(ui, egui::ScrollArea::vertical(), |ui| {
            for ((id, name), is_hb) in list.iter().zip(hb) {
                if !(filter.is_empty() || name.to_lowercase().contains(&filter) || id.contains(&filter)) {
                    continue;
                }
                let sel = app.content.selected.as_deref() == Some(id.as_str());
                ui.horizontal(|ui| {
                    if crate::ui::theme::chip(ui, sel, name).on_hover_text(id).clicked() {
                        to_select = Some(id.clone());
                    }
                    if is_hb {
                        ui.label(theme::accent("⏺").small()).on_hover_text("homebrew");
                    }
                });
            }
        });
        if let Some(id) = to_select {
            select(app, kind, &id);
        }
    });

    egui::CentralPanel::default().show_inside(ui, |ui| {
        let Some(id) = app.content.selected.clone() else {
            ui.add_space(20.0);
            ui.vertical_centered(|ui| {
                ui.label(egui::RichText::new("Pick an entry on the left, or create a new one.").size(16.0));
                ui.label(theme::muted("Every change is saved to a TOML file automatically. Base content is never modified: your edits become overrides in the homebrew pack."));
            });
            return;
        };
        if app.content.draft.is_none() {
            select(app, kind, &id);
        }
        // DND_DM_EXTRA_PICK=<n>: an extra opens with its nth entry come up (screenshots)
        if app.content.extra_pick.is_none() && matches!(app.content.draft, Some(Entry::Extra(_))) {
            if let Some(n) = std::env::var("DND_DM_EXTRA_PICK").ok().and_then(|v| v.parse::<usize>().ok()) {
                app.content.extra_pick = Some((n, "Rolled 2 on 1d6".into()));
            }
        }
        // a picture dropped on the window goes beside the entry's file
        if let Some(file) = crate::ui::pictures::dropped(ui.ctx()) {
            drop_picture(app, kind, &id, &file);
        }
        // and sound files too
        let sounds = crate::ui::sounds::dropped(ui.ctx());
        if !sounds.is_empty() {
            drop_sounds(app, kind, &id, &sounds);
        }
        let (src, is_hb) = {
            let w = app.world.read().unwrap();
            let src = w.library.source_of(kind, &id).cloned();
            let is_hb = src.as_ref().map(|p| in_homebrew(app, p)).unwrap_or(false);
            (src, is_hb)
        };

        ui.horizontal(|ui| {
            let name = app.content.draft.as_ref().map(|e| e.name().to_string()).unwrap_or_default();
            ui.label(egui::RichText::new(name).strong().size(20.0).color(theme::ORANGE));
            ui.label(theme::muted(format!("id: {id}")));
            if is_hb {
                ui.label(theme::accent("homebrew").small());
            } else {
                ui.label(theme::muted("base pack (edits become a homebrew override)").small());
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if app.content.confirm_delete {
                    if ui.add(egui::Button::new("Confirm delete").fill(theme::BAD)).clicked() {
                        if let (Some(p), Some(e)) = (src.clone(), app.content.draft.clone()) {
                            match remove_entry(&p, &e) {
                                Ok(()) => {
                                    app.world.write().unwrap().reload_content();
                                    app.content.selected = None;
                                    app.content.draft = None;
                                    app.content.saved = None;
                                    app.content.prev = None;
                                    app.content.confirm_delete = false;
                                    app.set_status(format!("Deleted {id}"), false);
                                }
                                Err(e) => app.content.error = e.to_string(),
                            }
                        }
                    }
                    if ui.button("Cancel").clicked() {
                        app.content.confirm_delete = false;
                    }
                } else if is_hb && ui.button("🗑 Delete").clicked() {
                    app.content.confirm_delete = true;
                }
                if is_hb && src.is_some() && ui.button("Open file").clicked() {
                    let _ = open::that(src.as_ref().unwrap());
                }
                if ui.button("Print / HTML").clicked() {
                    let html = match &app.content.draft {
                        Some(Entry::Creature(c)) => dnd_core::export::creature_html(c),
                        Some(e) => generic_html(e),
                        None => String::new(),
                    };
                    let path = app.paths.exports_dir.join(format!("{}_{}.html", kind.folder(), id));
                    if std::fs::write(&path, html).is_ok() {
                        let _ = open::that(&path);
                    }
                }
                ui.checkbox(&mut app.content.show_toml, "TOML");
                if ui.button("Duplicate").clicked() {
                    if let Some(e) = app.content.draft.clone() {
                        let mut n = 2;
                        let base = e.id().to_string();
                        let mut new_id = format!("{base}_{n}");
                        while app.world.read().unwrap().library.get(kind, &new_id).is_some() {
                            n += 1;
                            new_id = format!("{base}_{n}");
                        }
                        let copy = with_id(e, &new_id);
                        let path = homebrew_dir(app).join(kind.folder()).join(format!("{new_id}.toml"));
                        if let Err(err) = write_entry(&path, &copy) {
                            app.content.error = err.to_string();
                        } else {
                            app.world.write().unwrap().reload_content();
                            select(app, kind, &new_id);
                        }
                    }
                }
            });
        });
        if !app.content.error.is_empty() {
            ui.colored_label(theme::BAD, &app.content.error);
        } else if !app.content.info.is_empty() {
            ui.label(theme::muted(&app.content.info).small());
        } else if app.content.last_edit.is_some() {
            ui.label(theme::accent("⏺ unsaved edits…").small());
        }
        ui.separator();

        let lib_snapshot = app.world.read().unwrap().library.clone();
        let showing = app.world.read().unwrap().shown.as_ref().map(|s| s.title.clone());
        let mut show_req: Option<Option<(String, PathBuf)>> = None;
        let dir: Option<PathBuf> = src.as_ref().and_then(|p| p.parent()).map(Path::to_path_buf);
        crate::ui::theme::edge_scroll(ui, egui::ScrollArea::vertical(), |ui| {
            let c = &mut app.content;
            if let Some(draft) = c.draft.as_mut() {
                picture_area(ui, draft, dir.as_deref(), &mut c.pictures, &mut c.picture, &mut c.pic_slot, &showing, &mut show_req);
                if !c.show_toml {
                    if !draft.audio().is_empty() {
                        ui.label(theme::accent("♫ Sound"));
                    }
                    crate::ui::sounds::track_list(ui, "entry_audio", draft.audio_mut(), dir.as_deref(), &mut app.audio, " to this entry");
                    ui.separator();
                }
            }
            if let (Some(Entry::Extra(x)), false) = (c.draft.clone(), c.show_toml) {
                extra_at_table(ui, c, &x, dir.as_deref(), &mut show_req);
                ui.separator();
            }
            if let Some(draft) = c.draft.as_mut() {
                if c.show_toml {
                    let text = entry_to_toml(draft).unwrap_or_default();
                    ui.label(theme::muted("Read-only view of what gets written to disk. Edit the file directly with “Open file” if you prefer."));
                    ui.add(egui::TextEdit::multiline(&mut text.as_str()).code_editor().desired_width(f32::INFINITY));
                } else {
                    let mut pics = crate::ui::pictures::PicCtx { dir: dir.clone(), textures: &mut c.pictures, slot: &mut c.pic_slot };
                    editors::entry_form(ui, draft, &lib_snapshot, &mut pics);
                }
            }
        });
        if let Some(req) = show_req {
            app.world.write().unwrap().show_picture(req);
        }
    });
}

/// The entry's pictures, big, with the buttons to show them to the players,
/// and how to set, add or remove one (a file dropped on the window).
#[allow(clippy::too_many_arguments)]
fn picture_area(
    ui: &mut egui::Ui,
    draft: &mut Entry,
    dir: Option<&Path>,
    textures: &mut crate::ui::tarot::Textures,
    picture: &mut usize,
    slot: &mut crate::ui::pictures::Slot,
    showing: &Option<String>,
    show_req: &mut Option<Option<(String, PathBuf)>>,
) {
    use crate::ui::pictures::Slot;
    let pics: Vec<PathBuf> = dir.map(|d| draft.pictures().iter().map(|p| d.join(p)).collect()).unwrap_or_default();
    let pick = (*picture).min(pics.len().saturating_sub(1));
    ui.horizontal(|ui| {
        if let Some(p) = pics.get(pick) {
            match textures.get(ui.ctx(), p) {
                Some(tex) => {
                    let size = tex.size_vec2();
                    let fit = (240.0 / size.x).min(300.0 / size.y).min(1.0);
                    ui.add(egui::Image::new(&tex).fit_to_exact_size(size * fit).corner_radius(8.0));
                }
                None => {
                    ui.colored_label(theme::BAD, format!("No picture at {}", p.display()));
                }
            }
        }
        ui.vertical(|ui| {
            if pics.len() > 1 {
                ui.horizontal_wrapped(|ui| {
                    for (i, p) in pics.iter().enumerate() {
                        let label = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                        if ui.selectable_label(i == pick, label).clicked() {
                            *picture = i;
                        }
                    }
                });
            }
            if let Some(p) = pics.get(pick) {
                if ui.button("🖼 Show to players").on_hover_text("Every player's app shows this picture until they close it").clicked() {
                    *show_req = Some(Some((draft.name().to_string(), p.clone())));
                }
                if ui.button("Show without name").on_hover_text("The same, but the players don't see its name: for a creature they haven't identified yet").clicked() {
                    *show_req = Some(Some((String::new(), p.clone())));
                }
            }
            if let Some(title) = showing {
                if ui.button("Stop showing").clicked() {
                    *show_req = Some(None);
                }
                ui.label(theme::muted(if title.is_empty() { "Showing a picture without its name".to_string() } else { format!("Showing: {title}") }));
            }
            ui.add_space(4.0);
            let to = match *slot {
                Slot::Main if draft.picture().is_empty() => "to give it a picture",
                Slot::Main => "to change its picture",
                Slot::NewAlt => "to add a picture for another form",
                Slot::ExtraEntry(_) => "to give that entry its picture",
            };
            ui.label(theme::muted(format!("Drop a PNG, JPEG or WebP file on this window {to}.")));
            ui.horizontal_wrapped(|ui| {
                if *slot != Slot::Main && ui.small_button("Cancel").clicked() {
                    *slot = Slot::Main;
                }
                if !draft.picture().is_empty() && ui.small_button("Remove picture").on_hover_text("The file stays in the book's folder").clicked() {
                    draft.picture_mut().clear();
                    *picture = 0;
                }
                if let Entry::Creature(c) = draft {
                    if *slot != Slot::NewAlt && ui.small_button("➕ Picture for another form").clicked() {
                        *slot = Slot::NewAlt;
                    }
                    // the alternates come after the main picture, when there is one
                    let alt = pick.checked_sub(usize::from(!c.picture.is_empty()));
                    if let Some(a) = alt.filter(|a| *a < c.alt_pictures.len()) {
                        if ui.small_button("Remove this form's picture").clicked() {
                            c.alt_pictures.remove(a);
                            *picture = 0;
                        }
                    }
                }
            });
        });
    });
    ui.separator();
}

/// Copy a dropped picture beside the entry's file (where its edits are
/// saved) and set it where `pic_slot` says, then save.
fn drop_picture(app: &mut DmApp, kind: Kind, id: &str, file: &Path) {
    use crate::ui::pictures::{import, Slot};
    let Some(mut draft) = app.content.draft.clone() else { return };
    let (target, _) = save_target(app, kind, id);
    let Some(dir) = target.parent().map(Path::to_path_buf) else { return };
    let slot = app.content.pic_slot;
    let stem = match (slot, &draft) {
        (Slot::NewAlt, _) => format!("{id}_form"),
        (Slot::ExtraEntry(i), Entry::Extra(x)) => {
            let name = x.entries.get(i).map(|e| dnd_core::Character::slug(&e.name)).filter(|s| !s.is_empty()).unwrap_or_else(|| (i + 1).to_string());
            format!("{id}_{name}")
        }
        _ => id.to_string(),
    };
    let name = match import(file, &dir, &stem) {
        Ok(n) => n,
        Err(e) => {
            app.content.error = e;
            return;
        }
    };
    match (slot, &mut draft) {
        (Slot::NewAlt, Entry::Creature(c)) => {
            c.alt_pictures.push(name.clone());
            app.content.picture = c.alt_pictures.len() + usize::from(!c.picture.is_empty()) - 1;
        }
        (Slot::ExtraEntry(i), Entry::Extra(x)) if i < x.entries.len() => x.entries[i].picture = name.clone(),
        _ => {
            *draft.picture_mut() = name.clone();
            app.content.picture = 0;
        }
    }
    app.content.draft = Some(draft);
    app.content.pic_slot = Slot::Main;
    flush(app);
    app.content.prev = app.content.draft.clone();
    if app.content.error.is_empty() {
        app.content.info = format!("Picture saved as {}", dir.join(&name).display());
    }
}

/// Sound files dropped on the window go beside the entry's file (its
/// homebrew copy, for a base entry) and onto its list of tracks.
fn drop_sounds(app: &mut DmApp, kind: Kind, id: &str, files: &[PathBuf]) {
    let Some(mut draft) = app.content.draft.clone() else { return };
    let (target, _) = save_target(app, kind, id);
    let Some(dir) = target.parent().map(Path::to_path_buf) else { return };
    let before = draft.audio().len();
    if let Err(e) = crate::ui::sounds::add_dropped(files, &dir, "", draft.audio_mut()) {
        app.content.error = e;
    }
    if draft.audio().len() == before {
        return;
    }
    let n = draft.audio().len() - before;
    app.content.draft = Some(draft);
    flush(app);
    app.content.prev = app.content.draft.clone();
    if app.content.error.is_empty() {
        app.content.info = format!("{n} sound file{} saved in {}", if n == 1 { "" } else { "s" }, dir.display());
    }
}

/// An extra at the table: draw from a deck, roll on a table or pick from a
/// list, and read (or show the players) what came up.
fn extra_at_table(ui: &mut egui::Ui, c: &mut ContentState, x: &dnd_core::model::Extra, dir: Option<&Path>, show_req: &mut Option<Option<(String, PathBuf)>>) {
    use dnd_core::model::ExtraMode;
    if x.entries.is_empty() {
        return;
    }
    theme::section(ui, "At the table");
    ui.horizontal_wrapped(|ui| match x.mode {
        ExtraMode::Deck => {
            let left: Vec<usize> = (0..x.entries.len()).filter(|i| !c.extra_out.contains(i)).collect();
            if ui.add_enabled(!left.is_empty(), theme::primary("🂠 Draw")).clicked() {
                let mut rng = dnd_core::rng::Rng::from_time();
                let i = left[rng.roll_die(left.len() as u32) as usize - 1];
                c.extra_out.push(i);
                c.extra_pick = Some((i, format!("Drawn: {} left in the deck", left.len() - 1)));
            }
            if !c.extra_out.is_empty() && ui.button(format!("Shuffle {} back in", c.extra_out.len())).clicked() {
                c.extra_out.clear();
            }
        }
        ExtraMode::Table => {
            let die = x.table_die();
            if ui.add(theme::primary(&format!("🎲 Roll {die}"))).clicked() {
                let mut rng = dnd_core::rng::Rng::from_time();
                match dnd_core::expr::roll(&die, &dnd_core::expr::Env::new(), &mut rng) {
                    Ok(r) => {
                        let v = r.int().max(0) as u32;
                        c.extra_pick = match x.entry_for_roll(v) {
                            Some(i) => Some((i, format!("Rolled {v} on {die}"))),
                            None => {
                                c.error = format!("Rolled {v} on {die}: no entry covers it");
                                None
                            }
                        };
                    }
                    Err(e) => c.error = format!("Can't roll {die}: {e}"),
                }
            }
        }
        ExtraMode::List => {
            for (i, e) in x.entries.iter().enumerate() {
                let on = c.extra_pick.as_ref().map(|(p, _)| *p == i).unwrap_or(false);
                if theme::chip(ui, on, if e.name.is_empty() { "(unnamed)" } else { e.name.as_str() }).clicked() {
                    c.extra_pick = Some((i, "Picked".into()));
                }
            }
        }
    });
    let Some((i, how)) = c.extra_pick.clone() else { return };
    let Some(e) = x.entries.get(i) else { return };
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(theme::muted(how));
        ui.horizontal_top(|ui| {
            let pic = dir.filter(|_| !e.picture.is_empty()).map(|d| d.join(&e.picture));
            if let Some(tex) = pic.as_ref().and_then(|p| c.pictures.get(ui.ctx(), p)) {
                let s = tex.size_vec2();
                let fit = (160.0 / s.x).min(200.0 / s.y).min(1.0);
                ui.add(egui::Image::new(&tex).fit_to_exact_size(s * fit).corner_radius(6.0));
            }
            ui.vertical(|ui| {
                ui.label(egui::RichText::new(&e.name).strong().size(18.0).color(theme::ORANGE));
                if !e.text.is_empty() {
                    ui.add(egui::Label::new(&e.text).wrap());
                }
                if !e.dm_notes.is_empty() {
                    ui.add(egui::Label::new(theme::muted(format!("DM: {}", e.dm_notes))).wrap());
                }
                if let Some(p) = pic {
                    ui.horizontal(|ui| {
                        if ui.button("🖼 Show to players").clicked() {
                            *show_req = Some(Some((e.name.clone(), p.clone())));
                        }
                        if ui.button("Show without name").clicked() {
                            *show_req = Some(Some((String::new(), p)));
                        }
                    });
                }
            });
        });
    });
}

fn with_id(e: Entry, id: &str) -> Entry {
    let id = id.to_string();
    match e {
        Entry::Species(mut x) => {
            x.id = id;
            x.name = format!("{} (copy)", x.name);
            Entry::Species(x)
        }
        Entry::Class(mut x) => {
            x.id = id;
            x.name = format!("{} (copy)", x.name);
            Entry::Class(x)
        }
        Entry::Subclass(mut x) => {
            x.id = id;
            x.name = format!("{} (copy)", x.name);
            Entry::Subclass(x)
        }
        Entry::Background(mut x) => {
            x.id = id;
            x.name = format!("{} (copy)", x.name);
            Entry::Background(x)
        }
        Entry::Item(mut x) => {
            x.id = id;
            x.name = format!("{} (copy)", x.name);
            Entry::Item(x)
        }
        Entry::Feat(mut x) => {
            x.id = id;
            x.name = format!("{} (copy)", x.name);
            Entry::Feat(x)
        }
        Entry::Spell(mut x) => {
            x.id = id;
            x.name = format!("{} (copy)", x.name);
            Entry::Spell(x)
        }
        Entry::Creature(mut x) => {
            x.id = id;
            x.name = format!("{} (copy)", x.name);
            Entry::Creature(x)
        }
        Entry::SettingFeature(mut x) => {
            x.id = id;
            x.name = format!("{} (copy)", x.name);
            Entry::SettingFeature(x)
        }
        Entry::Extra(mut x) => {
            x.id = id;
            x.name = format!("{} (copy)", x.name);
            Entry::Extra(x)
        }
    }
}

fn generic_html(e: &Entry) -> String {
    let toml = entry_to_toml(e).unwrap_or_default();
    format!(
        "<!doctype html><html><head><meta charset=utf-8><title>{}</title><style>body{{font-family:Georgia,serif;margin:24px}}pre{{background:#f4f1ea;padding:12px;white-space:pre-wrap}}</style></head><body><h1>{}</h1><p>{}</p><pre>{}</pre></body></html>",
        e.name(),
        e.name(),
        e.description().replace('\n', "<br>"),
        toml.replace('<', "&lt;")
    )
}

#[cfg(test)]
mod book_tests {
    use super::*;

    #[test]
    fn a_new_book_lands_in_the_optional_folder_and_its_entries_inside_it() {
        let root = std::env::temp_dir().join(format!("dnd-dm-books-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let optional = optional_dir(&root.join("homebrew"));
        assert!(list_books(&optional).is_empty());

        let folder = create_book(&optional, "The Moth Book").unwrap();
        assert_eq!(folder, "the_moth_book");
        // the first book makes the optional folder, marked optional
        let marker: dnd_core::library::PackInfo = toml::from_str(&std::fs::read_to_string(optional.join("pack.toml")).unwrap()).unwrap();
        assert!(marker.optional);
        assert_eq!(list_books(&optional), [("the_moth_book".to_string(), "The Moth Book".to_string())]);
        assert!(create_book(&optional, "The Moth Book").is_err(), "the same book twice");
        assert!(create_book(&optional, "  ").is_err(), "a book needs a name");

        // a spell of the book goes in the book's spells folder, and the library finds it optional
        let path = new_entry_path(&optional, &folder, Kind::Spell, "moonbeam_ii");
        assert!(path.ends_with("Optional/the_moth_book/spells/moonbeam_ii.toml"));
        write_entry(&path, &editors::blank(Kind::Spell, "moonbeam_ii", "Moonbeam II")).unwrap();
        let lib = dnd_core::Library::load_packs(&[root.join("homebrew")]);
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(lib.optional_book(Kind::Spell, "moonbeam_ii"), "The Moth Book");
    }
}

#[cfg(test)]
mod setting_book_tests {
    use super::*;

    #[test]
    fn a_settings_book_belongs_to_its_world_and_is_optional() {
        let root = std::env::temp_dir().join(format!("dnd-dm-setting-book-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let optional = optional_dir(&root.join("homebrew"));
        create_book_in(&optional, "the_ashen_reach", "The Ashen Reach", Some("The Ashen Reach")).unwrap();
        let path = new_entry_path(&optional, "the_ashen_reach", Kind::Species, "cinderkin");
        write_entry(&path, &editors::blank(Kind::Species, "cinderkin", "Cinderkin")).unwrap();
        let lib = dnd_core::Library::load_packs(&[root.join("homebrew")]);
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(lib.optional_book(Kind::Species, "cinderkin"), "The Ashen Reach");
        assert_eq!(lib.settings.get(&(Kind::Species, "cinderkin".to_string())).map(String::as_str), Some("The Ashen Reach"));
    }
}
