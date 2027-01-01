//! Content library: browse everything, edit with forms, autosave to TOML.
//!
//! Base pack files are treated as read-only; editing one writes an override
//! with the same id into the homebrew pack. Homebrew files are edited in
//! place (single-entry files are overwritten, multi-entry files are patched).

use crate::app::DmApp;
use crate::ui::editors;
use crate::ui::entry_table;
use crate::ui::theme::{self, section};
use dnd_core::library::entry_to_toml;
use dnd_core::{Entry, Kind};
use eframe::egui;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const SAVE_DELAY: Duration = Duration::from_millis(900);

/// The tabs of a creature.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum CreatureTab {
    #[default]
    Stats,
    Lore,
    Pictures,
}

#[derive(Default)]
pub struct ContentState {
    /// Pictures of creatures read in the list: which of each is shown.
    pub list_picture: std::collections::BTreeMap<String, usize>,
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
    /// Which tab of the creature is open.
    pub creature_tab: CreatureTab,
    pub confirm_delete: bool,
    /// The book new entries go in: a folder in `homebrew/Optional/`.
    pub book: String,
    /// The name typed for a new book.
    pub new_book: String,
    /// The Tokens tab is open instead of a kind's list.
    pub tokens: bool,
    /// The Rules tab is open instead (the rules to read, see `content_rules`).
    pub rules: bool,
    pub rules_state: crate::ui::content_rules::RulesState,
    /// The Review tab is open instead (homebrew features to fill in, see `feature_review`).
    pub review_open: bool,
    pub review: crate::ui::feature_review::ReviewState,
    /// The Conditions tab is open instead (see `content_conditions`).
    pub conditions_open: bool,
    pub conditions: crate::ui::content_conditions::ConditionsState,
    /// Where tokens dropped on the Tokens tab go: the book's name ("" for
    /// Homebrew), the sub-folder of its tokens folder, and the size put on
    /// the end of their names ("" to leave the names as they are).
    pub token_book: String,
    pub token_group: String,
    pub token_size: String,
    /// Dropped pictures are finished tokens, copied as they are; else they
    /// are photos the token maker makes circle tokens of.
    pub token_finished: bool,
    pub maker: crate::ui::token_maker::TokenMaker,
    /// The tokens added by the last drop.
    pub token_added: Vec<PathBuf>,
    /// Loaded pictures of entries (a book's art).
    pub pictures: crate::ui::tarot::Textures,
    /// Which of the entry's pictures is shown big.
    pub picture: usize,
    /// Which picture a file dropped on the window goes to.
    pub pic_slot: crate::ui::pictures::Slot,
    /// The 3D model of the creature open.
    pub model: dnd_mapview::model3d::Viewer,
    /// An extra's entries drawn out of its deck (their places).
    pub extra_out: Vec<usize>,
    /// The extra's entry last drawn, rolled or picked, and how.
    pub extra_pick: Option<(usize, String)>,
    /// The new-entry box is open, in a window too short to show it always.
    pub new_open: bool,
    /// What the Spells list is filtered and sorted by.
    pub spells: dnd_core::spell_list::SpellFilter,
    /// What the other lists are filtered and sorted by: the one of the kind
    /// that is open.
    pub entries: crate::ui::entry_read::Filter,
    /// The rows of the kind open, and of which state of the world.
    rows: Option<(Kind, u64, Vec<entry_table::Row>)>,
    /// The class a new subclass is for; empty when a class is made.
    pub new_class: String,
    /// What the Creatures list is filtered and sorted by.
    pub beasts: dnd_core::creature_list::CreatureFilter,
    /// The spells or creatures opened in the list to read.
    pub list_open: std::collections::BTreeSet<String>,
    /// The one last edited: the list goes back to it.
    pub list_last: Option<String>,
    pub list_scroll: entry_table::Scroll,
    /// This is the Creatures screen's own state, not the Content screen's.
    pub creatures: bool,
    /// The challenge rating a new creature starts at.
    pub new_cr: String,
    pub builder: crate::ui::creature_builder::BuilderState,
    /// "Apply a template" on the creature open.
    pub template: crate::ui::creature_template::TemplateState,
}

/// The boxes over the Spells list: one for each fact to filter by, and what
/// the list is sorted by.
fn spell_filters(ui: &mut egui::Ui, f: &mut dnd_core::spell_list::SpellFilter, lib: &dnd_core::Library, count: usize) {
    use dnd_core::spell_list::{options, SpellFact};
    let width = (ui.available_width() - ui.spacing().item_spacing.x) / 2.0;
    let mut boxes: Vec<Option<SpellFact>> = SpellFact::ALL.into_iter().map(Some).collect();
    boxes.push(None); // the last one sorts
    for pair in boxes.chunks(2) {
        ui.horizontal(|ui| {
            for b in pair {
                let Some(fact) = *b else {
                    let shown = format!("Sort: {}", f.sort.map(|s| s.label()).unwrap_or("Name"));
                    theme::short_combo(ui, "spell_sort", shown, width, |ui| {
                        ui.selectable_value(&mut f.sort, None, "Name");
                        for s in SpellFact::ALL {
                            ui.selectable_value(&mut f.sort, Some(s), s.label());
                        }
                    });
                    continue;
                };
                let picked = f.pick(fact).map(str::to_string);
                let text = match &picked {
                    Some(g) => egui::RichText::new(g).color(theme::ORANGE),
                    None => egui::RichText::new(fact.label()),
                };
                let r = theme::short_combo(ui, ("spell_filter", fact), text, width, |ui| {
                    if ui.selectable_label(picked.is_none(), "Any").clicked() {
                        f.set(fact, None);
                    }
                    for g in options(fact, lib.spells.values()) {
                        if ui.selectable_label(picked.as_ref() == Some(&g), &g).clicked() {
                            f.set(fact, Some(g));
                        }
                    }
                });
                r.response.on_hover_text(format!("Show only spells with this: {}", fact.label().to_lowercase()));
            }
        });
    }
    ui.horizontal(|ui| {
        ui.label(theme::muted(format!("{count} of {} spells", lib.spells.len())).small());
        if f.is_on() && ui.small_button("Clear filters").clicked() {
            f.clear();
        }
    });
}

/// The boxes over the Creatures list: type, challenge rating and sorting.
fn creature_filters(ui: &mut egui::Ui, f: &mut dnd_core::creature_list::CreatureFilter, lib: &dnd_core::Library, count: usize) {
    use dnd_core::creature_list::{cr_options, type_options, CreatureSort};
    let width = (ui.available_width() - ui.spacing().item_spacing.x) / 2.0;
    let text = |picked: Option<String>, none: &str| match picked {
        Some(t) => egui::RichText::new(t).color(theme::ORANGE),
        None => egui::RichText::new(none),
    };
    ui.horizontal(|ui| {
        let r = theme::short_combo(ui, "creature_type", text(f.kind.clone(), "Type"), width, |ui| {
            ui.selectable_value(&mut f.kind, None, "Any");
            for t in type_options(lib.creatures.values()) {
                ui.selectable_value(&mut f.kind, Some(t.clone()), t);
            }
        });
        r.response.on_hover_text("Show only creatures of this type");
        theme::short_combo(ui, "creature_sort", format!("Sort: {}", f.sort.map_or("Name", |s| s.label())), width, |ui| {
            ui.selectable_value(&mut f.sort, None, "Name");
            for s in CreatureSort::ALL {
                ui.selectable_value(&mut f.sort, Some(s), s.label());
            }
        });
    });
    ui.horizontal(|ui| {
        for low in [true, false] {
            let picked = if low { f.cr_from() } else { f.cr_to() }.map(str::to_string);
            let word = if low { "CR from" } else { "CR to" };
            let mut set = None;
            let r = theme::short_combo(ui, ("creature_cr", low), text(picked.as_ref().map(|c| format!("{word} {c}")), word), width, |ui| {
                if ui.selectable_label(picked.is_none(), "Any").clicked() {
                    set = Some(None);
                }
                for c in cr_options(lib.creatures.values()) {
                    if ui.selectable_label(picked.as_ref() == Some(&c), &c).clicked() {
                        set = Some(Some(c));
                    }
                }
            });
            r.response.on_hover_text(if low { "The lowest challenge rating to show" } else { "The highest challenge rating to show" });
            match (set, low) {
                (Some(c), true) => f.set_cr_from(c),
                (Some(c), false) => f.set_cr_to(c),
                _ => {}
            }
        }
    });
    ui.horizontal(|ui| {
        ui.label(theme::muted(format!("{count} of {} creatures", lib.creatures.len())).small());
        if f.is_on() && ui.small_button("Clear filters").clicked() {
            f.clear();
        }
    });
}

/// The Tokens tab: where each book keeps its token pictures, and what is
/// in them. The map draws creatures with them (`World::token_of`).
fn tokens_tab(app: &mut DmApp, ui: &mut egui::Ui) {
    let homebrew = homebrew_dir(app);
    let optional = optional_dir(&homebrew);
    let mut places: Vec<(String, PathBuf)> = vec![("Homebrew".to_string(), homebrew.clone())];
    places.extend(list_books(&optional).into_iter().map(|(folder, name)| (name, optional.join(folder))));
    // pictures dropped on the window: photos for the token maker, or finished
    // tokens, copied to the chosen book and sub-folder
    let place = places.iter().find(|(n, _)| *n == app.content.token_book).unwrap_or(&places[0]).clone();
    let dropped: Vec<PathBuf> = ui.ctx().input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
    if !dropped.is_empty() {
        let mut bad = Vec::new();
        if app.content.maker.is_open() || !app.content.token_finished {
            let (photos, others): (Vec<_>, Vec<_>) = dropped.into_iter().partition(|f| dnd_core::tokens::is_token_file(f));
            bad.extend(others.iter().map(|f| format!("{} isn't a PNG, WebP or JPEG picture", f.display())));
            if !app.content.maker.is_open() {
                app.content.token_added.clear();
            }
            app.content.maker.add(photos);
        } else {
            let folder = place.1.join(dnd_core::tokens::TOKENS_FOLDER);
            let mut added = Vec::new();
            for f in &dropped {
                match dnd_core::tokens::add_token(f, &folder, &app.content.token_group, &app.content.token_size) {
                    Ok(p) => added.push(p),
                    Err(e) => bad.push(e),
                }
            }
            if !added.is_empty() {
                app.content.token_added = added;
                app.world.write().unwrap().reload_content();
            }
        }
        app.content.error = bad.join("; ");
    }
    if app.content.maker.is_open() {
        crate::ui::token_maker::show(app, ui, &places);
        return;
    }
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
    if reload {
        app.world.write().unwrap().reload_content();
    }
    section(ui, "Add tokens");
    let hovering = ui.ctx().input(|i| !i.raw.hovered_files.is_empty());
    egui::Frame::group(ui.style()).stroke(egui::Stroke::new(if hovering { 2.0_f32 } else { 1.0 }, if hovering { theme::ORANGE } else { theme::CARD_HI })).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(if hovering { egui::RichText::new("Let go to add them").color(theme::ORANGE).strong() } else { egui::RichText::new("Drop pictures (PNG, WebP or JPEG) on this window. Several at once is fine.") });
        ui.horizontal_wrapped(|ui| {
            ui.label("Dropped pictures are");
            theme::choice(ui, &mut app.content.token_finished, false, "Photos to make circle tokens of");
            theme::choice(ui, &mut app.content.token_finished, true, "Already finished tokens");
        });
        if !app.content.token_finished {
            ui.label(theme::muted("Each one opens here to fit in the circle, ring and name. It is saved in a book's tokens/circle folder, to use in any campaign."));
        } else {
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
        }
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

/// Show an entry on the Content screen, or a creature on its own.
pub fn open_entry(app: &mut DmApp, kind: Kind, id: &str) {
    let creature = kind == Kind::Creature;
    let open = |app: &mut DmApp| {
        // the entry shows, not a tab that was open over the kinds
        app.content.rules = false;
        app.content.tokens = false;
        app.content.review_open = false;
        app.content.conditions_open = false;
        app.content.kind = Some(kind);
        select(app, kind, id);
    };
    if creature == app.content.creatures {
        open(app);
    } else {
        other_screen(app, open);
    }
    app.view = if creature { crate::app::View::Creatures } else { crate::app::View::Content };
}

/// Do `act` with the other screen's state in `app.content`: the Creatures
/// screen is the Content screen with one kind and a state of its own, so
/// each keeps what is open on it.
fn other_screen(app: &mut DmApp, act: impl FnOnce(&mut DmApp)) {
    let here = app.content.creatures;
    std::mem::swap(&mut app.content, &mut app.creatures);
    app.content.creatures = !here;
    act(app);
    std::mem::swap(&mut app.content, &mut app.creatures);
    app.content.creatures = here;
}

/// The Creatures screen.
pub fn show_creatures(app: &mut DmApp, ui: &mut egui::Ui) {
    other_screen(app, |app| {
        app.content.kind = Some(Kind::Creature);
        show(app, ui);
    });
}

/// Save what is being edited on both screens.
pub fn flush_all(app: &mut DmApp) {
    flush(app);
    other_screen(app, flush);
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
pub(crate) fn save_target(app: &DmApp, kind: Kind, id: &str) -> (PathBuf, bool) {
    let w = app.world.read().unwrap();
    if let Some(src) = w.library.source_of(kind, id) {
        if in_homebrew(app, src) {
            return (src.clone(), false);
        }
    }
    (homebrew_dir(app).join(kind.folder()).join(format!("{id}.toml")), true)
}

/// Write `entry` to `path`. Multi-entry files are patched in place.
pub(crate) fn write_entry(path: &Path, entry: &Entry) -> anyhow::Result<()> {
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

pub(crate) fn select(app: &mut DmApp, kind: Kind, id: &str) {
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

/// Save and close the open entry, to show the list again. It stays open if
/// it can't be saved, with the error over it.
fn close_entry(app: &mut DmApp) -> bool {
    app.content.error.clear();
    flush(app);
    if !app.content.error.is_empty() {
        return false;
    }
    let c = &mut app.content;
    c.list_last = c.selected.take();
    c.draft = None;
    c.saved = None;
    c.prev = None;
    c.last_edit = None;
    c.confirm_delete = false;
    c.info.clear();
    true
}

/// Open a creature on the Creatures screen, on one of its tabs; or its
/// list, with none. What was open is saved first: when it can't be, it stays
/// open with the error over it, and this returns false.
pub(crate) fn open_creature(app: &mut DmApp, to: Option<(&str, CreatureTab)>) -> bool {
    let mut done = false;
    other_screen(app, |app| {
        app.content.error.clear();
        flush(app);
        done = app.content.error.is_empty();
        match to {
            _ if !done => {}
            Some((id, tab)) => {
                app.content.kind = Some(Kind::Creature);
                select(app, Kind::Creature, id);
                app.content.creature_tab = tab;
                app.content.show_toml = false;
            }
            None => {
                close_entry(app);
            }
        }
    });
    done
}

/// A spell opened in the list, as the player app shows it: its picture,
/// then its facts and text.
fn read_spell(ui: &mut egui::Ui, lib: &dnd_core::Library, pictures: &mut crate::ui::tarot::Textures, id: &str) {
    let Some(s) = lib.spells.get(id) else { return };
    let file = lib.source_of(Kind::Spell, id).and_then(|p| p.parent()).map(|d| d.join(&s.picture));
    if let Some(tex) = file.filter(|_| !s.picture.is_empty()).and_then(|p| pictures.get(ui.ctx(), &p)) {
        let size = tex.size_vec2();
        let fit = (ui.available_width().min(280.0) / size.x).min(320.0 / size.y).min(1.0);
        ui.add(egui::Image::new(&tex).fit_to_exact_size(size * fit).corner_radius(6.0));
    }
    let name = |k: &String| lib.classes.get(k).map(|c| c.name.clone()).or_else(|| lib.subclasses.get(k).map(|c| c.name.clone())).unwrap_or_else(|| k.clone());
    let who: Vec<String> = s.classes.iter().map(name).collect();
    dnd_mapview::read::spell(ui, s, &who.join(", "));
}

/// A creature opened in the list: its stat block, its lore, or its pictures
/// when it has any. Returns what was clicked in the lore.
fn read_creature(ui: &mut egui::Ui, lib: &dnd_core::Library, pictures: &mut crate::ui::tarot::Textures, pick: &mut usize, id: &str) -> Option<crate::ui::creature_lore::Act> {
    let c = lib.creatures.get(id)?;
    let key = egui::Id::new(("creature_list_tab", id));
    let mut tab: CreatureTab = ui.data(|d| d.get_temp(key)).unwrap_or_default();
    let pics: Vec<&String> = std::iter::once(&c.picture).chain(&c.alt_pictures).filter(|p| !p.is_empty()).collect();
    let shows = !pics.is_empty() || !c.model.is_none();
    creature_tabs(ui, &mut tab, shows);
    ui.data_mut(|d| d.insert_temp(key, tab));
    match tab {
        CreatureTab::Lore => return crate::ui::creature_lore::read(ui, c, lib).1,
        CreatureTab::Pictures if shows => {
            let dir = lib.source_of(Kind::Creature, id).and_then(|p| p.parent()).map(Path::to_path_buf).unwrap_or_default();
            let files: Vec<PathBuf> = pics.iter().map(|p| dir.join(p)).collect();
            big_picture(ui, pictures, &files, pick);
            if files.len() > 1 {
                picture_names(ui, &files, pick);
            }
            if !c.model.is_none() {
                ui.label(theme::muted("It has a 3D model too: press Edit to see and turn it."));
            }
        }
        _ => crate::ui::stat_block::read(ui, c, lib),
    }
    None
}

/// The tabs over a creature.
fn creature_tabs(ui: &mut egui::Ui, tab: &mut CreatureTab, pictures: bool) {
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(tab, CreatureTab::Stats, "Stat block");
        ui.selectable_value(tab, CreatureTab::Lore, "Lore").on_hover_text("Its history and ways: yours, and what your books tell. Only you see it");
        if pictures {
            ui.selectable_value(tab, CreatureTab::Pictures, "Pictures & 3D").on_hover_text("Its pictures, to show to the players, and its 3D model");
        }
    });
}

/// The picture picked, as big as there is room for.
fn big_picture(ui: &mut egui::Ui, textures: &mut crate::ui::tarot::Textures, pics: &[PathBuf], pick: &mut usize) {
    *pick = (*pick).min(pics.len().saturating_sub(1));
    let Some(p) = pics.get(*pick) else { return };
    match textures.get(ui.ctx(), p) {
        Some(tex) => {
            let size = tex.size_vec2();
            let fit = (ui.available_width().min(460.0) / size.x).min(480.0 / size.y).min(1.0);
            ui.add(egui::Image::new(&tex).fit_to_exact_size(size * fit).corner_radius(8.0));
        }
        None => {
            ui.colored_label(theme::BAD, format!("No picture at {}", p.display()));
        }
    }
}

/// The pictures by name, to pick one.
fn picture_names(ui: &mut egui::Ui, pics: &[PathBuf], pick: &mut usize) {
    ui.horizontal_wrapped(|ui| {
        for (i, p) in pics.iter().enumerate() {
            let label = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            if ui.selectable_label(i == *pick, label).clicked() {
                *pick = i;
            }
        }
    });
}

/// The rows of a kind without boxes of its own, made again when anything in
/// the world changed.
fn entry_rows(app: &mut DmApp, kind: Kind) -> &[entry_table::Row] {
    let w = app.world.read().unwrap();
    if !matches!(&app.content.rows, Some((k, at, _)) if *k == kind && *at == w.revision) {
        let dir = homebrew_dir(app);
        let rows = crate::ui::entry_read::rows(&w.library, kind, |id| {
            let src = w.library.source_of(kind, id).or_else(|| w.library.source_of(Kind::Subclass, id));
            src.is_some_and(|p| p.starts_with(&dir))
        });
        app.content.rows = Some((kind, w.revision, rows));
    }
    app.content.rows.as_ref().map(|r| r.2.as_slice()).unwrap_or_default()
}

/// The spells or creatures that pass the boxes and the search, in order.
fn list_rows(app: &mut DmApp, kind: Kind) -> Vec<entry_table::Row> {
    if !matches!(kind, Kind::Spell | Kind::Creature) {
        let (filter, typed) = (app.content.entries.clone(), app.content.filter.clone());
        return filter.apply(entry_rows(app, kind), &typed);
    }
    let w = app.world.read().unwrap();
    let filter = app.content.filter.to_lowercase();
    let found = |name: &str, id: &str| filter.is_empty() || name.to_lowercase().contains(&filter) || id.contains(&filter);
    let homebrew = homebrew_dir(app);
    let homebrew = |id: &str| w.library.source_of(kind, id).is_some_and(|p| p.starts_with(&homebrew));
    if kind == Kind::Creature {
        return app.content.beasts.apply(w.library.creatures.values().filter(|c| found(&c.name, &c.id))).into_iter().map(|(g, c)| entry_table::Row::creature(c, g, homebrew(&c.id))).collect();
    }
    app.content
        .spells
        .apply(w.library.spells.values().filter(|s| found(&s.name, &s.id)))
        .into_iter()
        .map(|(g, s)| entry_table::Row::spell(s, g, homebrew(&s.id)))
        .collect()
}

pub fn show(app: &mut DmApp, ui: &mut egui::Ui) {
    let kind = match app.content.kind.unwrap_or(Kind::Species) {
        // they are listed under their classes
        Kind::Subclass if app.content.selected.is_none() => Kind::Class,
        k => k,
    };
    app.content.kind = Some(kind);

    // kind tabs
    let creatures = app.content.creatures;
    let tabs = |app: &mut DmApp, ui: &mut egui::Ui| {
        for k in Kind::ALL.into_iter().filter(|k| !matches!(k, Kind::Creature | Kind::Subclass)) {
            // the rules have their own tab
            let n = if k == Kind::Extra { dnd_core::rule_book::count(&app.world.read().unwrap().library).1 } else { app.world.read().unwrap().library.count(k) };
            let here = kind == k || (kind == Kind::Subclass && k == Kind::Class);
            let selected = here && !app.content.tokens && !app.content.rules && !app.content.review_open && !app.content.conditions_open;
            let text = egui::RichText::new(format!("{}  {n}", k.label())).color(if selected { egui::Color32::BLACK } else { theme::TEXT });
            if ui.add(egui::Button::new(text).fill(if selected { theme::ORANGE } else { theme::CARD_HI })).clicked() && !selected {
                flush(app);
                app.content.tokens = false;
                app.content.rules = false;
                if app.content.kind != Some(k) {
                    app.content.entries = Default::default();
                    app.content.list_open.clear();
                    app.content.list_last = None;
                }
                app.content.kind = Some(k);
                app.content.review_open = false;
                app.content.conditions_open = false;
                app.content.selected = None;
                app.content.draft = None;
                app.content.saved = None;
                app.content.prev = None;
            }
        }
        // the rules to read: list extras tagged as rules
        let n = {
            let w = app.world.read().unwrap();
            dnd_core::rule_book::count(&w.library).0 - w.library.extras.values().filter(|x| dnd_core::rule_book::is_guide(x)).count()
        };
        let on = app.content.rules;
        let text = egui::RichText::new(format!("Rules  {n}")).color(if on { egui::Color32::BLACK } else { theme::TEXT });
        if ui.add(egui::Button::new(text).fill(if on { theme::ORANGE } else { theme::CARD_HI })).on_hover_text("The SRD's rules, and a book's, to read and search").clicked() && !on {
            flush(app);
            app.content.rules = true;
            app.content.tokens = false;
            app.content.review_open = false;
            app.content.conditions_open = false;
            app.content.error.clear();
        }
        // token pictures for the map: not entries, but kept by the books too
        let n = app.world.read().unwrap().library.tokens.len();
        let on = app.content.tokens;
        let text = egui::RichText::new(format!("Tokens  {n}")).color(if on { egui::Color32::BLACK } else { theme::TEXT });
        if ui.add(egui::Button::new(text).fill(if on { theme::ORANGE } else { theme::CARD_HI })).clicked() && !on {
            flush(app);
            app.content.tokens = true;
            app.content.rules = false;
            app.content.review_open = false;
            app.content.conditions_open = false;
            app.content.error.clear();
        }
        // conditions: the SRD's to read, and homebrew ones with rules of their own
        let n = app.world.read().unwrap().library.condition_rules.len();
        let on = app.content.conditions_open;
        let text = egui::RichText::new(format!("Conditions  {n}")).color(if on { egui::Color32::BLACK } else { theme::TEXT });
        if ui.add(egui::Button::new(text).fill(if on { theme::ORANGE } else { theme::CARD_HI })).on_hover_text("The SRD's conditions, and your own with rules of their own").clicked() && !on {
            flush(app);
            app.content.conditions_open = true;
            app.content.rules = false;
            app.content.tokens = false;
            app.content.review_open = false;
            app.content.error.clear();
        }
        // homebrew features that do nothing yet, with what their text suggests
        let on = app.content.review_open;
        let text = egui::RichText::new("Review features").color(if on { egui::Color32::BLACK } else { theme::TEXT });
        if ui.add(egui::Button::new(text).fill(if on { theme::ORANGE } else { theme::CARD_HI })).on_hover_text("Homebrew features that do nothing on the sheet or the map yet, with what their text suggests").clicked() && !on {
            flush(app);
            app.content.review_open = true;
            app.content.review.stale();
            app.content.rules = false;
            app.content.tokens = false;
            app.content.conditions_open = false;
            app.content.error.clear();
        }
    };
    if !creatures {
        ui.horizontal_wrapped(|ui| tabs(app, ui));
    }
    if app.content.conditions_open && !creatures {
        crate::ui::content_conditions::show(app, ui);
        return;
    }
    if app.content.review_open && !creatures {
        crate::ui::feature_review::show(app, ui);
        return;
    }
    if app.content.tokens {
        tokens_tab(app, ui);
        return;
    }
    if app.content.rules && !creatures {
        crate::ui::content_rules::show(app, ui);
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

    egui::SidePanel::left("content_list").resizable(true).default_width(310.0).frame(egui::Frame::new().fill(theme::BG).inner_margin(8.0)).show_inside(ui, |ui| {
        let searched = ui
            .horizontal(|ui| {
                ui.label(theme::accent("🔍"));
                ui.add(crate::ui::theme::line_edit(&mut app.content.filter).desired_width(f32::INFINITY).hint_text("filter by name or id")).changed()
            })
            .inner;
        let short = ui.available_height() < 560.0;
        // the new-entry box first, at the bottom, so the list above scrolls instead of
        // pushing it out of a short window
        egui::TopBottomPanel::bottom("content_new").frame(egui::Frame::new().fill(theme::BG)).show_separator_line(false).show_inside(ui, |ui| {
            ui.separator();
            // on the classes' list a subclass can be made too
            let classes = matches!(kind, Kind::Class | Kind::Subclass);
            let (kind, one) = if classes { (Kind::Class, "class or subclass") } else { (kind, one_name(kind)) };
            if short {
                // folded away, so the list keeps some room
                let open = app.content.new_open;
                if theme::chip(ui, open, format!("➕ New {one}")).clicked() {
                    app.content.new_open = !open;
                }
                if !app.content.new_open {
                    return;
                }
            } else {
                section(ui, &format!("New {one}"));
            }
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
            if classes {
                let classes = app.world.read().unwrap().library.list(Kind::Class);
                ui.horizontal(|ui| {
                    ui.label("It is");
                    let name = classes.iter().find(|(id, _)| *id == app.content.new_class).map(|(_, n)| format!("a subclass of {n}"));
                    theme::short_combo(ui, "new_class", name.unwrap_or_else(|| "a class".into()), ui.available_width(), |ui| {
                        ui.selectable_value(&mut app.content.new_class, String::new(), "a class");
                        for (id, n) in &classes {
                            ui.selectable_value(&mut app.content.new_class, id.clone(), format!("a subclass of {n}"));
                        }
                    });
                });
            }
            if creatures {
                if app.content.new_cr.is_empty() {
                    app.content.new_cr = "1".into();
                }
                ui.horizontal(|ui| {
                    ui.label("Challenge rating").on_hover_text("It starts with the usual armor class, hit points and an attack for this rating");
                    crate::ui::creature_builder::cr_combo(ui, "new_cr", &mut app.content.new_cr);
                });
            }
            if ui.add_enabled(!app.content.book.is_empty(), theme::primary("➕ Create")).clicked() && !app.content.new_name.trim().is_empty() {
                let (book, name, id) = (app.content.book.clone(), app.content.new_name.clone(), app.content.new_id.clone());
                let of = Some(app.content.new_class.clone()).filter(|c| classes && !c.is_empty());
                let kind = if of.is_some() { Kind::Subclass } else { kind };
                match create_in_book(app, &book, kind, &name, &id) {
                    Ok(path) => {
                        app.content.new_name.clear();
                        app.content.new_id.clear();
                        let book = app.world.read().unwrap().library.creature_table.clone();
                        if let (true, Some(Entry::Creature(c))) = (creatures, app.content.draft.as_mut()) {
                            dnd_core::creature_numbers::start(c, &app.content.new_cr, book.as_ref());
                        }
                        if let (Some(of), Some(Entry::Subclass(s))) = (of, app.content.draft.as_mut()) {
                            s.class = of;
                        }
                        app.content.info = format!("Created {}", path.display());
                    }
                    Err(e) => app.content.error = e,
                }
            }
        });
        // the entries are listed in the large space; only their filters are here
        let before = (app.content.spells.clone(), app.content.beasts.clone(), app.content.entries.clone());
        let shown = if kind == Kind::Subclass { Kind::Class } else { kind };
        let count = list_rows(app, shown).len();
        if matches!(kind, Kind::Spell | Kind::Creature) {
            let world = app.world.clone();
            theme::edge_scroll(ui, egui::ScrollArea::vertical().id_salt("list_filters"), |ui| {
                let lib = &world.read().unwrap().library;
                if creatures {
                    creature_filters(ui, &mut app.content.beasts, lib, count);
                } else {
                    spell_filters(ui, &mut app.content.spells, lib, count);
                }
            });
        } else {
            entry_rows(app, shown);
            let c = &mut app.content;
            let (f, rows) = (&mut c.entries, c.rows.as_ref().map(|r| r.2.as_slice()).unwrap_or_default());
            theme::edge_scroll(ui, egui::ScrollArea::vertical().id_salt("list_filters"), |ui| crate::ui::entry_read::filters(ui, f, shown, rows, count));
        }
        if searched || (&app.content.spells, &app.content.beasts, &app.content.entries) != (&before.0, &before.1, &before.2) {
            // an open entry gives way to the list just asked for
            if app.content.selected.is_none() || close_entry(app) {
                app.content.list_scroll = entry_table::Scroll::Top;
            }
        }
    });

    egui::CentralPanel::default().show_inside(ui, |ui| {
        let id = app.content.selected.clone().unwrap_or_default();
        // where a link in a text was followed from, beside the way to the list
        let from = creatures.then(|| app.jumps.way_back(app.content.selected.as_deref()).map(str::to_string)).flatten();
        let mut to_list = false;
        if !id.is_empty() {
            ui.horizontal_wrapped(|ui| {
                if let Some(from) = from {
                    app.jumps.back |= ui.button(format!("◀ {from}")).on_hover_text("Back to where you clicked its name").clicked();
                }
                to_list = ui.button(format!("◀ Back to {}", if kind == Kind::Subclass { "classes".into() } else { kind.label().to_lowercase() })).clicked();
            });
        }
        if to_list && close_entry(app) {
            app.content.list_scroll = entry_table::Scroll::ToLast;
            // opened in the list too, so what was changed can be read: a
            // subclass is under its class
            let class = app.world.read().unwrap().library.subclasses.get(&id).filter(|_| kind == Kind::Subclass).map(|s| s.class.clone());
            let row = class.unwrap_or(id);
            app.content.list_last = Some(row.clone());
            app.content.list_open.insert(row);
            if kind == Kind::Subclass {
                return;
            }
        }
        if app.content.selected.is_none() {
            if !app.content.error.is_empty() {
                ui.colored_label(theme::BAD, &app.content.error);
            } else if !app.content.info.is_empty() {
                ui.label(theme::muted(&app.content.info).small());
            }
            let rows = list_rows(app, kind);
            let look = crate::ui::entry_read::look(kind);
            let typed = app.content.filter.clone();
            let mut subclass = None;
            let world = app.world.clone();
            let (c, jumps) = (&mut app.content, &mut app.jumps);
            let edit = entry_table::show(ui, look, &rows, &mut c.list_open, c.list_last.as_deref(), &mut c.list_scroll, |ui, id| {
                let lib = &world.read().unwrap().library;
                if creatures {
                    if let Some(act) = read_creature(ui, lib, &mut c.pictures, c.list_picture.entry(id.to_string()).or_default(), id) {
                        let reading = lib.creatures.get(id).map(|c| c.name.clone()).unwrap_or_default();
                        jumps.clicked(id, reading, act);
                    }
                } else if kind == Kind::Spell {
                    read_spell(ui, lib, &mut c.pictures, id);
                } else if let Some(s) = crate::ui::entry_read::read(ui, lib, &mut c.pictures, kind, id, &typed) {
                    subclass = Some(s);
                }
            });
            let lost = edit.as_deref().and_then(|id| id.strip_prefix(crate::ui::entry_read::LOST)).map(str::to_string);
            if let Some(s) = subclass.or(lost) {
                app.content.kind = Some(Kind::Subclass);
                select(app, Kind::Subclass, &s);
            } else if let Some(id) = edit {
                select(app, kind, &id);
            }
            return;
        }
        let Some(id) = app.content.selected.clone() else { return };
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
        // a 3D model the same way
        if let Some(file) = ui.ctx().input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).find(|f| dnd_core::stl::is_stl(f))) {
            drop_model(app, kind, &id, &file);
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

        // in a narrow window the buttons get a row of their own
        let narrow = ui.available_width()
            < match app.content.draft {
                Some(Entry::Item(_)) => 1100.0,
                // its buttons, beside a name of any length
                Some(Entry::Creature(ref c)) => {
                    let wide = |text: &str, size: f32| ui.painter().layout_no_wrap(text.to_string(), egui::FontId::proportional(size), theme::ORANGE).size().x;
                    wide(&c.name, 20.0) + wide(&format!("id: {id}"), 14.0) + if is_hb { 740.0 } else { 540.0 }
                }
                _ => 640.0,
            };
        let buttons = |app: &mut DmApp, ui: &mut egui::Ui| {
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
                let item = match &app.content.draft {
                    Some(Entry::Item(it)) => Some(it.clone()),
                    _ => None,
                };
                if let Some(it) = item.filter(|it| !it.is_mundane()) {
                    if ui.button("Make a variant").on_hover_text("A copy named \"(variant)\" in your homebrew, to change: another form, another damage type, or joined with another item (under Change it)").clicked() {
                        let mut v = dnd_core::item_power::variant(&it);
                        let base = v.id.clone();
                        let mut n = 2;
                        while app.world.read().unwrap().library.get(kind, &v.id).is_some() {
                            v.id = format!("{base}_{n}");
                            n += 1;
                        }
                        let path = homebrew_dir(app).join(kind.folder()).join(format!("{}.toml", v.id));
                        let id = v.id.clone();
                        if let Err(err) = write_entry(&path, &Entry::Item(v)) {
                            app.content.error = err.to_string();
                        } else {
                            app.world.write().unwrap().reload_content();
                            select(app, kind, &id);
                        }
                    }
                }
                if matches!(app.content.draft, Some(Entry::Creature(_))) && ui.button("Apply a template").on_hover_text("Make another creature from this one: a set of changes from your homebrew's templates").clicked() {
                    app.content.template.toggle(&id);
                    app.content.creature_tab = CreatureTab::Stats;
                }
                if ui.button("Duplicate").clicked() {
                    if let Some(e) = app.content.draft.clone() {
                        let mut n = 2;
                        let base = e.id().to_string();
                        let mut new_id = format!("{base}_{n}");
                        while app.world.read().unwrap().library.get(kind, &new_id).is_some() {
                            n += 1;
                            new_id = format!("{base}_{n}");
                        }
                        let copy = with_id(if let Entry::Creature(c) = &e { Entry::Creature(dnd_core::creature_templates::own(c)) } else { e }, &new_id);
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
        };
        ui.horizontal(|ui| {
            let name = app.content.draft.as_ref().map(|e| e.name().to_string()).unwrap_or_default();
            ui.label(egui::RichText::new(name).strong().size(20.0).color(theme::ORANGE));
            ui.label(theme::muted(format!("id: {id}")));
            if is_hb {
                ui.label(theme::accent("homebrew").small());
            } else {
                ui.label(theme::muted("base pack").small()).on_hover_text("Edits become a homebrew override: the base pack's own file stays as it is");
            }
            if !narrow {
                buttons(app, ui);
            }
        });
        if narrow {
            ui.horizontal(|ui| buttons(app, ui));
        }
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
        if app.content.draft.as_ref().is_some_and(|e| e.kind() == Kind::Creature) && !app.content.show_toml {
            creature_tabs(ui, &mut app.content.creature_tab, true);
            ui.add_space(4.0);
        }
        // a class's subclasses are a click away while it is changed
        if let Some(Entry::Class(k)) = &app.content.draft {
            let mut subs: Vec<(String, String)> = lib_snapshot.subclasses_of(&k.id).iter().map(|s| (s.id.clone(), s.name.clone())).collect();
            subs.sort_by_key(|s| s.1.to_lowercase());
            let mut open = None;
            if !subs.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    ui.label(theme::accent("Subclasses"));
                    for (id, name) in &subs {
                        if ui.small_button(name).on_hover_text("Change this subclass").clicked() {
                            open = Some(id.clone());
                        }
                    }
                });
                ui.add_space(4.0);
            }
            if let Some(s) = open {
                flush(app);
                if app.content.error.is_empty() {
                    app.content.kind = Some(Kind::Subclass);
                    select(app, Kind::Subclass, &s);
                }
                return;
            }
        }
        let mut from_template: Option<dnd_core::Creature> = None;
        // each entry keeps its own place, so a new one opens at its top
        crate::ui::theme::edge_scroll(ui, egui::ScrollArea::vertical().id_salt(("entry", &id, app.content.creature_tab)), |ui| {
            let c = &mut app.content;
            if let (Some(Entry::Creature(cr)), false, true) = (c.draft.as_mut(), c.show_toml, c.creature_tab == CreatureTab::Lore) {
                if let Some(act) = crate::ui::creature_lore::show(ui, cr, &lib_snapshot) {
                    app.jumps.clicked(&id, String::new(), act);
                }
                return;
            }
            if matches!(c.draft, Some(Entry::Creature(_))) && !c.show_toml && c.creature_tab == CreatureTab::Pictures {
                section(ui, "Pictures");
                if let Some(draft) = c.draft.as_mut() {
                    picture_area(ui, draft, dir.as_deref(), &mut c.pictures, &mut c.picture, &mut c.pic_slot, &showing, &mut show_req);
                }
                if let Some(Entry::Creature(cr)) = c.draft.as_mut() {
                    let path = dir.as_deref().and_then(|d| cr.model.path(d));
                    section(ui, "3D model");
                    c.model.show(ui, path.as_deref(), &mut cr.model);
                    ui.label(theme::muted(if cr.model.is_none() { "Drop an STL file on this window to give it a 3D model." } else { "Drop another STL file on this window to change it." }));
                }
                return;
            }
            if let (Some(Entry::Creature(cr)), false, true) = (c.draft.as_ref(), c.show_toml, c.template.open_for(&id)) {
                from_template = crate::ui::creature_template::show(ui, &mut c.template, cr, &lib_snapshot);
                return;
            }
            // a creature: its stat block to read, the builder, then the fields
            if let (Some(Entry::Creature(cr)), false) = (c.draft.as_mut(), c.show_toml) {
                crate::ui::stat_block::show(ui, cr, &lib_snapshot);
                crate::ui::creature_builder::show(ui, &mut c.builder, cr, &lib_snapshot);
                ui.separator();
            }
            if let Some(draft) = c.draft.as_mut() {
                // a creature's are on their own tab
                if draft.kind() != Kind::Creature || c.show_toml {
                    picture_area(ui, draft, dir.as_deref(), &mut c.pictures, &mut c.picture, &mut c.pic_slot, &showing, &mut show_req);
                }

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
        if let Some(made) = from_template {
            keep_made(app, made, dir.as_deref());
            return;
        }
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
            app.content.creature_tab = CreatureTab::Pictures;
        }
        (Slot::ExtraEntry(i), Entry::Extra(x)) if i < x.entries.len() => x.entries[i].picture = name.clone(),
        _ => {
            *draft.picture_mut() = name.clone();
            app.content.picture = 0;
            app.content.creature_tab = CreatureTab::Pictures;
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

/// Copy a dropped STL beside the creature's file (its homebrew copy, for a
/// base creature) and set it as its model, then save.
fn drop_model(app: &mut DmApp, kind: Kind, id: &str, file: &Path) {
    let Some(Entry::Creature(mut cr)) = app.content.draft.clone() else {
        app.content.error = "A 3D model can be given to a creature (Creatures screen) or a character (Characters screen)".into();
        return;
    };
    let (target, _) = save_target(app, kind, id);
    let Some(dir) = target.parent() else { return };
    cr.model = match dnd_core::stl::import(file, dir, id) {
        Ok(m) => m,
        Err(e) => {
            app.content.error = e;
            return;
        }
    };
    let saved = dir.join(&cr.model.file);
    app.content.draft = Some(Entry::Creature(cr));
    app.content.creature_tab = CreatureTab::Pictures;
    flush(app);
    app.content.prev = app.content.draft.clone();
    if app.content.error.is_empty() {
        app.content.info = format!("3D model saved as {}", saved.display());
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

/// Keep a creature made with a template: a file of its own in the homebrew
/// folder. Pictures, sounds and a model stay with the first one, unless they
/// are in the same folder.
fn keep_made(app: &mut DmApp, mut c: dnd_core::Creature, from: Option<&Path>) {
    let dir = homebrew_dir(app).join(Kind::Creature.folder());
    if from != Some(dir.as_path()) {
        (c.picture, c.alt_pictures, c.audio, c.model) = Default::default();
    }
    if c.id.is_empty() {
        app.content.error = "It needs a name".into();
        return;
    }
    let base = c.id.clone();
    let mut n = 2;
    while app.world.read().unwrap().library.get(Kind::Creature, &c.id).is_some() {
        c.id = format!("{base}_{n}");
        n += 1;
    }
    let (id, name) = (c.id.clone(), c.name.clone());
    if let Err(e) = write_entry(&dir.join(format!("{id}.toml")), &Entry::Creature(c)) {
        app.content.error = e.to_string();
        return;
    }
    app.world.write().unwrap().reload_content();
    app.content.template.open = false;
    select(app, Kind::Creature, &id);
    app.set_status(format!("Made {name}"), false);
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
