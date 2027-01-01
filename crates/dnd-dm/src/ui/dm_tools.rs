//! The DM Tools page: the Dungeon Master's Guide's tools for running a game.
//! Treasure first: roll what creatures carry or a hoard on a book's tables
//! (`dnd_core::treasure`, from a `treasure.toml` in the homebrew folder),
//! then share the coins among the party and hand out the rest. Without the
//! tables the coins and items are typed in by hand.

use crate::app::DmApp;
use crate::ui::theme;
use dnd_core::model::{Character, Currency, InventoryItem, Kind};
use dnd_core::rng::Rng;
use dnd_core::treasure::{self, Found, Haul, How, Valuable};
use dnd_core::Library;
use eframe::egui;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Section {
    #[default]
    Treasure,
    Traps,
    Weather,
    Downtime,
    Tools,
    Guides,
    Sidekicks,
    Modules,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Roll {
    #[default]
    Individual,
    Hoard,
}

pub struct ToolsState {
    pub section: Section,
    pub roll: Roll,
    pub cr: String,
    /// How many creatures carry individual treasure.
    pub count: u32,
    /// The book's averages instead of dice.
    pub average: bool,
    /// A legendary hoarder: two rolls on the hoard table.
    pub twice: bool,
    /// The hoard's d100, typed in from a real die; empty to roll it.
    pub d100: String,
    /// What has been found and not given out yet.
    pub haul: Haul,
    /// Typing to find an item to add by hand.
    pub find: String,
    pub custom: String,
    /// The Tools section: the tool shown, and typing to find one.
    pub tool: Option<String>,
    pub tool_find: String,
    /// Typing to narrow the list of common magic items.
    pub common: String,
    pub note: String,
    /// The Traps & hazards section.
    pub traps: crate::ui::dm_traps::TrapsState,
    /// The Downtime section.
    pub weather: crate::ui::dm_weather::Picked,
    pub downtime: crate::ui::dm_downtime::DowntimeState,
    /// The Guides section: a book's rules for the DM.
    pub guides: crate::ui::content_rules::RulesState,
    /// The Modules section.
    pub modules: crate::ui::dm_modules::ModulesUi,
    /// The Sidekicks section.
    pub sidekicks: crate::ui::dm_sidekicks::SidekicksState,
    rng: Rng,
    open: Option<String>,
    /// Picture-taking runs: `DND_DM_TREASURE=<challenge>` rolls a hoard twice.
    auto: Option<String>,
}

impl Default for ToolsState {
    fn default() -> Self {
        // picture-taking: DND_DM_TOOLS=traps opens that section, DND_DM_SELECT a trap
        let shot = std::env::var("DND_DM_SHOT").is_ok();
        let traps_shot = shot && std::env::var("DND_DM_TOOLS").ok().as_deref() == Some("traps");
        Self {
            section: match std::env::var("DND_DM_TOOLS").ok().filter(|_| shot).as_deref() {
                Some("traps") => Section::Traps,
                Some("weather") => Section::Weather,
                Some("downtime") => Section::Downtime,
                Some("tools") => Section::Tools,
                Some("guides") => Section::Guides,
                Some("sidekicks") => Section::Sidekicks,
                Some("modules") => Section::Modules,
                _ => Section::Treasure,
            },
            roll: Roll::Individual,
            cr: "1".into(),
            count: 1,
            average: false,
            twice: false,
            d100: String::new(),
            haul: Haul::default(),
            find: String::new(),
            custom: String::new(),
            common: String::new(),
            tool: std::env::var("DND_DM_SELECT").ok().filter(|_| shot),
            tool_find: String::new(),
            note: String::new(),
            weather: std::env::var("DND_DM_SELECT").ok().filter(|_| shot).map(crate::ui::dm_weather::Picked::Effect).unwrap_or_default(),
            downtime: Default::default(),
            sidekicks: Default::default(),
            modules: if shot { crate::ui::dm_modules::ModulesUi::from_env() } else { Default::default() },
            traps: crate::ui::dm_traps::TrapsState { selected: std::env::var("DND_DM_SELECT").ok().filter(|_| traps_shot), ..Default::default() },
            guides: crate::ui::content_rules::RulesState { open: std::env::var("DND_DM_SELECT").ok().filter(|_| shot), ..Default::default() },
            rng: Rng::from_time(),
            open: None,
            auto: std::env::var("DND_DM_SHOT").ok().and(std::env::var("DND_DM_TREASURE").ok()),
        }
    }
}

pub fn show(app: &mut DmApp, ui: &mut egui::Ui) {
    let world = app.world.clone();
    let mut guard = world.write().unwrap();
    let w = &mut *guard;
    let st = &mut app.tools;
    ui.horizontal(|ui| {
        ui.heading("DM Tools");
        ui.add_space(12.0);
        if theme::chip(ui, st.section == Section::Treasure, "💰 Treasure").clicked() {
            st.section = Section::Treasure;
        }
        if theme::chip(ui, st.section == Section::Traps, "⚠ Traps & hazards").clicked() {
            st.section = Section::Traps;
        }
        if theme::chip(ui, st.section == Section::Weather, "☁ Weather").clicked() {
            st.section = Section::Weather;
        }
        if theme::chip(ui, st.section == Section::Downtime, "⏳ Downtime").clicked() {
            st.section = Section::Downtime;
        }
        if theme::chip(ui, st.section == Section::Sidekicks, "🐾 Sidekicks").on_hover_text("A weak creature that comes along with the party and gains levels with it").clicked() {
            st.section = Section::Sidekicks;
        }
        if theme::chip(ui, st.section == Section::Tools, "🔧 Tools").on_hover_text("What each tool proficiency is good for, from a book's tool_uses.toml").clicked() {
            st.section = Section::Tools;
        }
        if theme::chip(ui, st.section == Section::Guides, "📖 Guides").on_hover_text("What your books say about running the game: puzzles, strange places, NPCs who come along").clicked() {
            st.section = Section::Guides;
        }
        if theme::chip(ui, st.section == Section::Modules, "🗺 Modules").on_hover_text("Run an adventure from its pages").clicked() {
            st.section = Section::Modules;
        }
        if !st.note.is_empty() && st.section != Section::Modules {
            ui.add_space(12.0);
            ui.label(theme::accent(&st.note));
        }
    });
    ui.separator();
    let mut edit = None;
    let mut left = None;
    let changed = match st.section {
        Section::Treasure => theme::edge_scroll(ui, egui::ScrollArea::vertical().auto_shrink([false, false]), |ui| treasure_page(ui, st, &w.library, &mut w.campaign.characters, app.no_campaign)),
        Section::Traps => theme::edge_scroll(ui, egui::ScrollArea::vertical().auto_shrink([false, false]), |ui| crate::ui::dm_traps::page(ui, &mut st.traps, w)),
        Section::Weather => crate::ui::dm_weather::page(ui, &mut st.weather, w),
        Section::Downtime => crate::ui::dm_downtime::page(ui, &mut st.downtime, w),
        Section::Tools => {
            theme::edge_scroll(ui, egui::ScrollArea::vertical().auto_shrink([false, false]), |ui| tools_page(ui, st, &w.library));
            false
        }
        Section::Sidekicks => {
            theme::edge_scroll(ui, egui::ScrollArea::vertical().auto_shrink([false, false]), |ui| crate::ui::dm_sidekicks::page(ui, &mut st.sidekicks, w));
            false
        }
        Section::Modules => {
            left = Some(crate::ui::dm_modules::page(ui, &mut st.modules, w, &mut st.haul, app.no_campaign));
            false
        }
        Section::Guides => {
            edit = crate::ui::content_rules::page(ui, &mut st.guides, w, true);
            false
        }
    };
    if changed {
        w.touch();
    }
    drop(guard);
    if let Some(l) = left {
        crate::ui::dm_modules::leave(app, l);
    }
    if let Some(id) = edit {
        crate::ui::content::open_entry(app, Kind::Extra, &id);
    }
    if let Some(id) = app.tools.open.take() {
        crate::ui::content::open_entry(app, Kind::Item, &id);
    }
    if let Some((id, name, kind)) = app.tools.traps.place.take() {
        app.map.tool = crate::ui::map::Tool::Prop;
        app.map.prop = kind;
        app.map.prop_hidden = true;
        app.map.prop_trap = id;
        app.map.prop_trap_name = name;
        app.view = crate::app::View::Map;
    }
}

fn treasure_page(ui: &mut egui::Ui, st: &mut ToolsState, lib: &Library, party: &mut [Character], no_campaign: bool) -> bool {
    let mut changed = false;
    // ---- rolling
    match &lib.treasure {
        None => {
            ui.label(theme::muted("No treasure tables are loaded. A book's tables go in a treasure.toml file in the homebrew folder (see docs/CONTENT_FORMAT.md). You can still type in coins and items below and hand them out."));
        }
        Some(tables) => {
            if let Some(cr) = st.auto.take() {
                st.rng = Rng::seeded(5);
                st.roll = Roll::Hoard;
                st.cr = cr.clone();
                let mut h = tables.hoard(&cr, How::Roll, Some(90), lib, &mut st.rng);
                h.add(tables.hoard(&cr, How::Roll, Some(60), lib, &mut st.rng));
                st.haul.add(h);
            }
            theme::section(ui, &if tables.name.is_empty() { "Roll on the treasure tables".to_string() } else { format!("Roll on the {}'s tables", tables.name) });
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(&mut st.roll, Roll::Individual, "What creatures carry").on_hover_text("Coins on each creature, by its challenge rating");
                ui.selectable_value(&mut st.roll, Roll::Hoard, "A hoard").on_hover_text("A lair's or a band's treasure: coins, gems or art objects, and magic items. Use the leader's challenge rating, or the party's level for a reward.");
                ui.add_space(12.0);
                ui.label("Challenge");
                ui.add(egui::TextEdit::singleline(&mut st.cr).desired_width(36.0));
                match st.roll {
                    Roll::Individual => {
                        ui.label("Creatures");
                        ui.add(egui::DragValue::new(&mut st.count).range(1..=100));
                    }
                    Roll::Hoard => {
                        ui.checkbox(&mut st.twice, "Twice").on_hover_text("Legendary creatures that hoard treasure: roll at least twice and add them together");
                        ui.label("d100");
                        ui.add(egui::TextEdit::singleline(&mut st.d100).desired_width(32.0).hint_text("roll")).on_hover_text("Type a d100 you rolled at the table, or leave it empty for the app to roll");
                    }
                }
                ui.checkbox(&mut st.average, "Book averages").on_hover_text("The averages in brackets in the book instead of rolling the coin and gem dice");
                if ui.button("🎲 Roll").clicked() {
                    let how = if st.average { How::Average } else { How::Roll };
                    let got = match st.roll {
                        Roll::Individual => tables.individual(&st.cr, st.count, how, &mut st.rng),
                        Roll::Hoard => {
                            let typed = st.d100.trim().parse::<u32>().ok().filter(|n| (1..=100).contains(n));
                            let mut h = tables.hoard(&st.cr, how, typed, lib, &mut st.rng);
                            if st.twice {
                                h.add(tables.hoard(&st.cr, how, None, lib, &mut st.rng));
                            }
                            h
                        }
                    };
                    st.note = if got.is_empty() { "Nothing this time.".into() } else { format!("Found about {} gp of coins, gems and art, and {} magic item(s).", got.gold_value().round(), got.items.len()) };
                    st.haul.add(got);
                    st.d100.clear();
                }
            });
            if !tables.magic.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    ui.label(theme::muted("One magic item from table"));
                    for t in &tables.magic {
                        if ui.small_button(&t.table).clicked() {
                            if let Some(f) = tables.magic_item(&t.table, lib, &mut st.rng) {
                                st.note = format!("Table {}: {}", t.table, f.name);
                                st.haul.items.push(f);
                            }
                        }
                    }
                });
            }
        }
    }
    ui.add_space(8.0);
    // ---- what was found
    ui.horizontal(|ui| {
        theme::section(ui, "Found");
        if !st.haul.is_empty() && ui.small_button("Clear").on_hover_text("Forget everything not handed out yet").clicked() {
            st.haul = Haul::default();
            st.note.clear();
        }
    });
    let names: Vec<String> = party.iter().map(|c| c.name.clone()).collect();
    if no_campaign || party.is_empty() {
        ui.label(theme::muted("No characters in this campaign to hand anything to."));
    }
    // coins
    theme::card().show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            let c = &mut st.haul.coins;
            for (label, v) in [("pp", &mut c.pp), ("gp", &mut c.gp), ("ep", &mut c.ep), ("sp", &mut c.sp), ("cp", &mut c.cp)] {
                ui.add(egui::DragValue::new(v).speed(1.0));
                ui.label(label);
            }
            ui.label(theme::muted(format!("= {} gp", round2(treasure::coins_in_gold(c)))));
        });
        let coins = st.haul.coins.clone();
        if coins != Currency::default() && !party.is_empty() {
            ui.horizontal_wrapped(|ui| {
                if ui.button(format!("Split among the party ({})", party.len())).on_hover_text("Each character gets an even share; coins that don't split evenly stay here").clicked() {
                    let (each, left) = treasure::split(&coins, party.len() as u32);
                    for ch in party.iter_mut() {
                        treasure::add_coins(&mut ch.currency, &each);
                    }
                    st.note = format!("Each got {}.{}", coin_words(&each), if left == Currency::default() { String::new() } else { format!(" {} left over.", coin_words(&left)) });
                    st.haul.coins = left;
                    changed = true;
                }
                if let Some(i) = give_to(ui, "coins", &names) {
                    treasure::add_coins(&mut party[i].currency, &coins);
                    st.note = format!("{} got {}.", party[i].name, coin_words(&coins));
                    st.haul.coins = Currency::default();
                    changed = true;
                }
            });
        }
    });
    // gems and art
    let mut gone = None;
    for (n, v) in st.haul.valuables.iter().enumerate() {
        ui.horizontal_wrapped(|ui| {
            ui.label(format!("{} × {}", v.count, v.name));
            ui.label(theme::muted(format!("{} gp each{}", v.value, if v.art { ", art object" } else { "" })));
            if let Some(i) = give_to(ui, ("valuable", n), &names) {
                give_valuable(&mut party[i], v);
                st.note = format!("{} got {} × {}.", party[i].name, v.count, v.name);
                gone = Some(n);
                changed = true;
            }
            if ui.small_button("✖").on_hover_text("Leave it out").clicked() {
                gone = Some(n);
            }
        });
    }
    if let Some(n) = gone {
        st.haul.valuables.remove(n);
    }
    // magic items
    let mut gone = None;
    for (n, f) in st.haul.items.iter().enumerate() {
        ui.horizontal_wrapped(|ui| {
            let name = match f.id.as_ref().and_then(|i| lib.items.get(i)) {
                Some(it) => {
                    let base = f.base.as_ref().and_then(|b| lib.items.get(b)).map(|b| format!(" ({})", b.name)).unwrap_or_default();
                    if ui.link(format!("{}{base}", it.name)).on_hover_text("Read it on the Content page").clicked() {
                        st.open = f.id.clone();
                    }
                    if it.rarity.is_empty() { String::new() } else { it.rarity.clone() }
                }
                None => {
                    ui.label(&f.name);
                    "not in the library: given as written".into()
                }
            };
            let from = if f.table.is_empty() { name } else if name.is_empty() { format!("table {}", f.table) } else { format!("{name}, table {}", f.table) };
            ui.label(theme::muted(from));
            if let Some(i) = give_to(ui, ("item", n), &names) {
                give_item(&mut party[i], f);
                st.note = format!("{} got {}.", party[i].name, f.id.as_ref().and_then(|i| lib.items.get(i)).map(|it| it.name.as_str()).unwrap_or(&f.name));
                gone = Some(n);
                changed = true;
            }
            if ui.small_button("✖").on_hover_text("Leave it out").clicked() {
                gone = Some(n);
            }
        });
    }
    if let Some(n) = gone {
        st.haul.items.remove(n);
    }
    // adding by hand
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        ui.label(theme::muted("Add an item"));
        ui.add(egui::TextEdit::singleline(&mut st.find).desired_width(180.0).hint_text("find a magic item"));
        ui.add(egui::TextEdit::singleline(&mut st.custom).desired_width(160.0).hint_text("or type anything"));
        if ui.add_enabled(!st.custom.trim().is_empty(), egui::Button::new("Add")).clicked() {
            st.haul.items.push(Found { table: String::new(), name: st.custom.trim().to_string(), id: None, base: None });
            st.custom.clear();
        }
    });
    let q = st.find.trim().to_lowercase();
    if q.len() >= 2 {
        ui.horizontal_wrapped(|ui| {
            for (id, it) in lib.items.iter().filter(|(_, it)| it.name.to_lowercase().contains(&q)).take(12) {
                if ui.small_button(&it.name).clicked() {
                    st.haul.items.push(Found { table: String::new(), name: it.name.clone(), id: Some(id.clone()), base: None });
                    st.find.clear();
                }
            }
        });
    }
    changed |= common_items(ui, st, lib, party, &names);
    if !st.haul.rolls.is_empty() {
        ui.add_space(8.0);
        ui.collapsing("Rolls", |ui| {
            for r in &st.haul.rolls {
                ui.label(egui::RichText::new(r).small().monospace());
            }
        });
    }
    changed
}

/// What each tool proficiency is good for (a book's `tool_uses.toml`): pick a
/// tool to see its kit, the skills it helps, its special use and sample DCs.
fn tools_page(ui: &mut egui::Ui, st: &mut ToolsState, lib: &Library) {
    let tools = &lib.tools;
    if tools.is_empty() {
        ui.label(theme::muted("No tool notes are loaded. A book's go in a tool_uses.toml file in the homebrew folder (see docs/CONTENT_FORMAT.md). Character sheets still list tool proficiencies; with the notes, hovering one shows them."));
        return;
    }
    if !tools.about.is_empty() {
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(&tools.about);
            if !tools.page.is_empty() {
                ui.label(theme::muted(&tools.page));
            }
        });
        ui.add_space(6.0);
    }
    ui.horizontal(|ui| {
        ui.label(theme::muted("Find"));
        ui.add(egui::TextEdit::singleline(&mut st.tool_find).desired_width(180.0).hint_text("a tool, or a skill it helps"));
    });
    let q = st.tool_find.trim().to_lowercase();
    let shown: Vec<&dnd_core::tools::Tool> = tools.tools.iter().filter(|t| q.is_empty() || t.name.to_lowercase().contains(&q) || t.also.iter().any(|a| a.to_lowercase().contains(&q)) || t.skills.iter().any(|s| s.skill.to_lowercase().contains(&q))).collect();
    ui.horizontal_wrapped(|ui| {
        for t in &shown {
            if theme::chip(ui, st.tool.as_deref() == Some(t.id.as_str()), &t.name).clicked() {
                st.tool = Some(t.id.clone());
            }
        }
    });
    ui.add_space(6.0);
    let Some(t) = st.tool.as_deref().and_then(|id| tools.tools.iter().find(|t| t.id == id)).or(shown.first().copied()) else {
        ui.label(theme::muted("No tool matches."));
        return;
    };
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.heading(&t.name);
        if !t.also.is_empty() {
            ui.label(theme::muted(format!("Also: {}", t.also.join(", "))));
        }
        if !t.components.is_empty() {
            ui.label(&t.components);
        }
        if !t.skills.is_empty() {
            theme::section(ui, "With a skill");
            for s in &t.skills {
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new(&s.skill).strong());
                    ui.label(&s.text);
                });
            }
        }
        if !t.uses.is_empty() {
            theme::section(ui, "Special use");
            for u in &t.uses {
                ui.horizontal_wrapped(|ui| {
                    if !u.name.is_empty() {
                        ui.label(egui::RichText::new(&u.name).strong());
                    }
                    ui.label(&u.text);
                });
            }
        }
        if !t.dcs.is_empty() {
            theme::section(ui, "Sample DCs");
            egui::Grid::new(("tool_dcs", &t.id)).striped(true).num_columns(2).show(ui, |ui| {
                for d in &t.dcs {
                    ui.label(&d.activity);
                    ui.label(egui::RichText::new(d.dc_text()).strong());
                    ui.end_row();
                }
            });
        }
        if !t.page.is_empty() {
            ui.label(theme::muted(&t.page));
        }
    });
}

/// The common magic items the library has, by name: the books' own lists
/// (Xanathar's, in its dm/ folder) and the SRD's few.
fn common_list(lib: &Library) -> Vec<&dnd_core::Item> {
    let mut v: Vec<&dnd_core::Item> = lib.items.values().filter(|i| !i.hidden && i.rarity.eq_ignore_ascii_case("common")).collect();
    v.sort_by(|a, b| a.name.cmp(&b.name));
    v
}

/// Common magic items: little treats that seldom make anyone stronger.
/// Search them, roll one, add it to what was found or give it straight away.
fn common_items(ui: &mut egui::Ui, st: &mut ToolsState, lib: &Library, party: &mut [Character], names: &[String]) -> bool {
    let all = common_list(lib);
    if all.is_empty() {
        return false;
    }
    let mut changed = false;
    ui.add_space(8.0);
    egui::CollapsingHeader::new(format!("Common magic items ({})", all.len())).id_salt("common_items").default_open(std::env::var("DND_DM_COMMON").is_ok()).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.add(egui::TextEdit::singleline(&mut st.common).desired_width(180.0).hint_text("find one"));
            if ui.button("🎲 Random").on_hover_text("Add one at random to what was found").clicked() {
                let it = all[st.rng.roll_die(all.len() as u32) as usize - 1];
                st.note = format!("Rolled {}.", it.name);
                st.haul.items.push(Found { table: String::new(), name: it.name.clone(), id: Some(it.id.clone()), base: None });
            }
            ui.label(theme::muted("Kept with the DM: players see one only once a character has it."));
        });
        let q = st.common.trim().to_lowercase();
        for it in all.iter().filter(|it| q.is_empty() || it.name.to_lowercase().contains(&q)) {
            ui.horizontal_wrapped(|ui| {
                if ui.link(&it.name).on_hover_text(&it.description).clicked() {
                    st.open = Some(it.id.clone());
                }
                let mut what = it.description.lines().find(|l| !l.trim().is_empty()).unwrap_or("").to_string();
                if it.requires_attunement && !what.contains("attunement") {
                    what.push_str(" (requires attunement)");
                }
                ui.label(theme::muted(what));
                let found = Found { table: String::new(), name: it.name.clone(), id: Some(it.id.clone()), base: None };
                if ui.small_button("+ Found").on_hover_text("Add it to what was found, above").clicked() {
                    st.haul.items.push(found.clone());
                }
                if let Some(i) = give_to(ui, ("common", &it.id), names) {
                    give_item(&mut party[i], &found);
                    st.note = format!("{} got {}.", party[i].name, it.name);
                    changed = true;
                }
            });
        }
    });
    changed
}

/// A "Give to…" menu of the party; the one picked.
fn give_to(ui: &mut egui::Ui, salt: impl std::hash::Hash, names: &[String]) -> Option<usize> {
    let mut picked = None;
    if names.is_empty() {
        return None;
    }
    egui::ComboBox::from_id_salt(("give_to", salt)).selected_text("Give to…").width(110.0).show_ui(ui, |ui| {
        for (i, n) in names.iter().enumerate() {
            if ui.selectable_label(false, n).clicked() {
                picked = Some(i);
            }
        }
    });
    picked
}

fn give_valuable(ch: &mut Character, v: &Valuable) {
    let name = format!("{} ({} gp)", v.name, v.value);
    match ch.inventory.iter_mut().find(|i| i.custom && i.name == name) {
        Some(i) => i.qty += v.count,
        None => ch.inventory.push(InventoryItem { item: name.clone(), name, qty: v.count, custom: true, ..Default::default() }),
    }
}

fn give_item(ch: &mut Character, f: &Found) {
    match &f.id {
        Some(id) => {
            let base = f.base.clone().unwrap_or_default();
            match ch.inventory.iter_mut().find(|i| !i.custom && &i.item == id && i.base == base) {
                Some(i) => i.qty += 1,
                None => ch.inventory.push(InventoryItem { item: id.clone(), base, qty: 1, ..Default::default() }),
            }
        }
        None => ch.inventory.push(InventoryItem { item: f.name.clone(), name: f.name.clone(), qty: 1, custom: true, ..Default::default() }),
    }
}

fn coin_words(c: &Currency) -> String {
    let parts: Vec<String> = [(c.pp, "pp"), (c.gp, "gp"), (c.ep, "ep"), (c.sp, "sp"), (c.cp, "cp")].iter().filter(|(n, _)| *n > 0).map(|(n, l)| format!("{n} {l}")).collect();
    if parts.is_empty() {
        "nothing".into()
    } else {
        parts.join(", ")
    }
}

fn round2(x: f64) -> f64 {
    (x * 100.0).round() / 100.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gems_pile_up_and_items_keep_their_base() {
        let mut ch = Character::default();
        let v = Valuable { name: "Glassy stone".into(), value: 20, count: 2, art: false };
        give_valuable(&mut ch, &v);
        give_valuable(&mut ch, &v);
        assert_eq!(ch.inventory.len(), 1);
        assert_eq!((ch.inventory[0].qty, ch.inventory[0].name.as_str()), (4, "Glassy stone (20 gp)"));
        let f = Found { table: "A".into(), name: "Armor, +1 plate".into(), id: Some("armor_plus_1".into()), base: Some("plate".into()) };
        give_item(&mut ch, &f);
        give_item(&mut ch, &f);
        let a = ch.inventory.iter().find(|i| i.item == "armor_plus_1").unwrap();
        assert_eq!((a.qty, a.base.as_str(), a.custom), (2, "plate", false));
        give_item(&mut ch, &Found { table: String::new(), name: "Odd key".into(), id: None, base: None });
        assert!(ch.inventory.iter().any(|i| i.custom && i.name == "Odd key"));
        assert_eq!(coin_words(&Currency { gp: 3, cp: 2, ..Default::default() }), "3 gp, 2 cp");
    }
}
