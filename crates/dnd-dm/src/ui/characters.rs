//! Character builder and live sheet.

use crate::app::DmApp;
use crate::ui::{bonus, checked_combo, entry_combo, flag, heading, BAD};
use crate::ui::roll_asks::clickable;
use dnd_core::requirements::{self, reasons, Area};
use dnd_core::model::*;
use dnd_core::{derive, Library, Sheet};
use eframe::egui;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Build,
    Sheet,
    Inventory,
    Spells,
    Modifiers,
    Notes,
    PlayerNotes,
    Model,
}

#[derive(Default)]
pub struct CharState {
    pub selected: Option<String>,
    pub tab: Tab,
    pub new_name: String,
    pub item_filter: String,
    pub item_pick: String,
    pub item_qty: u32,
    pub custom_item: String,
    pub feat_pick: String,
    /// The setting feature about to be given (a dark bargain, a curse).
    pub setting_feature_pick: String,
    pub spell_filter: String,
    pub show_trace: bool,
    pub confirm_delete: bool,
    /// Loaded photos the players sent.
    pub photos: crate::ui::tarot::Textures,
    /// A new character goes in the roster only, not the campaign.
    pub create_outside: bool,
    /// Starting-equipment picks on the Build tab, and the character they are for.
    pub gear_choices: Vec<usize>,
    /// The weapon picked for each "a martial weapon" in that equipment (blank = not picked).
    pub gear_weapons: Vec<String>,
    pub gear_for: String,
    pub model: dnd_mapview::model3d::Viewer,
    /// The player's note a link was followed to.
    pub note_open: Option<String>,
}

/// A button for the character sheet of each book this campaign uses that has
/// one of its own.
fn book_sheet_buttons(ui: &mut egui::Ui, app: &mut DmApp, id: &str) {
    let names: Vec<String> = {
        let w = app.world.read().unwrap();
        w.library.sheets_on(&w.library.off_packs(&w.campaign.settings)).iter().map(|b| b.name.clone()).collect()
    };
    for name in names {
        if ui.button(format!("📄 {name}")).on_hover_text("The character on the book's own sheet, to print or save as a PDF").clicked() {
            export_sheet(app, id, &Character::slug(&name), None);
        }
    }
}

/// Write one of a character's printable pages to the exports folder and open
/// it: the sheet, the sheet with the cheat sheet, the action economy page, or
/// (no `kind`) the book's sheet whose name makes `suffix`.
fn export_sheet(app: &mut DmApp, id: &str, suffix: &str, kind: Option<usize>) {
    let html = {
        let w = app.world.read().unwrap();
        let ch = w.character_anywhere(id);
        let photo = ch.and_then(|c| w.portrait_path(c)).and_then(|p| std::fs::read(p).ok()).map(|b| dnd_core::classic_sheet::picture_src("image/png", &b));
        w.sheet(id).and_then(|s| match kind {
            None => {
                let book = w.library.sheets_on(&w.library.off_packs(&w.campaign.settings)).into_iter().find(|b| Character::slug(&b.name) == suffix)?;
                Some(dnd_core::book_sheet::book_sheet_html(book, &s, ch, photo.as_deref(), &w.library))
            }
            Some(0) => Some(dnd_core::classic_sheet::classic_sheet_html(&s, ch, photo.as_deref(), &w.library)),
            Some(1) => Some(dnd_core::classic_sheet::classic_sheet_with_cheat_sheet_html(&s, ch, photo.as_deref(), &w.library)),
            Some(_) => Some(dnd_core::action_economy::action_economy_html(&s, &w.library)),
        })
    };
    let Some(html) = html else { return };
    let path = app.paths.exports_dir.join(format!("{id}_{suffix}.html"));
    match std::fs::write(&path, html) {
        Ok(()) => {
            let _ = open::that(&path);
            app.set_status(format!("Exported {}", path.display()), false);
        }
        Err(e) => app.set_status(format!("Export failed: {e}"), true),
    }
}

pub fn show(app: &mut DmApp, ui: &mut egui::Ui) {
    egui::SidePanel::left("char_list").resizable(true).default_width(180.0).min_width(140.0).show_inside(ui, |ui| {
        // the campaign's characters, then the rest of the roster
        type Row = (String, String, String);
        let (here, others): (Vec<Row>, Vec<Row>) = {
            let w = app.world.read().unwrap();
            let off = &w.library.off_packs(&w.campaign.settings);
            let row = |c: &Character| {
                let s = derive(c, &w.library);
                // a mark for a character using content this campaign leaves out
                let mark = if requirements::from_excluded_packs(&w.library, c, off).is_empty() { "" } else { "  ⚠" };
                (c.id.clone(), format!("{}{mark}", c.name), format!("{} · L{}", s.class_line, s.level))
            };
            (w.campaign.characters.iter().map(row).collect(), w.roster.iter().map(row).collect())
        };
        // the "Not in this campaign" list folded away (kept in view.toml)
        let hidden = app.prefs.hide_other_characters;
        let mut toggle = false;
        crate::ui::theme::edge_scroll(ui, egui::ScrollArea::vertical().max_height(ui.available_height() - 150.0), |ui| {
            let none = app.no_campaign;
            if none {
                ui.label(egui::RichText::new("All characters").strong()).on_hover_text("No campaign is running: every character you have");
            } else {
                ui.label(egui::RichText::new("In this campaign").strong());
                if here.is_empty() {
                    ui.label(egui::RichText::new("None yet").weak().small());
                }
            }
            let mut pick = None;
            for (id, name, sub) in &here {
                if crate::ui::theme::chip(ui, app.characters.selected.as_deref() == Some(id.as_str()), format!("{name}\n{sub}")).clicked() {
                    pick = Some(id.clone());
                }
            }
            if !others.is_empty() && !none {
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new("Not in this campaign").strong()).on_hover_text("Every other character you have: in other campaigns, or in none. Pick one to edit it or add it to this campaign.");
                    let (label, tip) = if hidden { (format!("Show ({})", others.len()), "Show the characters not in this campaign") } else { ("Hide".to_string(), "Hide the characters not in this campaign; the app remembers") };
                    if ui.small_button(label).on_hover_text(tip).clicked() {
                        toggle = true;
                    }
                });
            }
            if !others.is_empty() && (none || !hidden) {
                for (id, name, sub) in &others {
                    if crate::ui::theme::chip(ui, app.characters.selected.as_deref() == Some(id.as_str()), format!("{name}\n{sub}")).clicked() {
                        pick = Some(id.clone());
                    }
                }
            }
            if let Some(id) = pick {
                app.characters.selected = Some(id);
                app.characters.confirm_delete = false;
            }
        });
        if toggle {
            app.prefs.hide_other_characters = !hidden;
            app.prefs.save(&app.paths.root);
        }
        ui.separator();
        ui.add(crate::ui::theme::line_edit(&mut app.characters.new_name).hint_text("New character name").desired_width(f32::INFINITY));
        if !app.no_campaign {
            ui.checkbox(&mut app.characters.create_outside, "Keep out of this campaign").on_hover_text("Make the character without putting it in the campaign; add it to one later");
        }
        if ui.button("➕ Create").clicked() && !app.characters.new_name.trim().is_empty() {
            let name = app.characters.new_name.trim().to_string();
            let mut w = app.world.write().unwrap();
            let id = w.unique_character_id(&name);
            let mut ch = Character::new(id.clone(), name.clone());
            ch.ability_method = "standard_array".into();
            if let Some(first) = w.library.list(Kind::Class).first() {
                ch.classes.push(ClassLevel { class: first.0.clone(), level: 1, ..Default::default() });
            }
            ch.hp.current = derive(&ch, &w.library).hp_max;
            if app.characters.create_outside || app.no_campaign {
                w.roster.push(ch);
                w.roster.sort_by_key(|c| c.name.to_lowercase());
            } else {
                w.campaign.characters.push(ch);
                w.campaign.log(format!("character '{name}' created"));
            }
            w.touch();
            drop(w);
            app.characters.selected = Some(id);
            app.characters.new_name.clear();
            app.characters.tab = Tab::Build;
        }
    });

    egui::CentralPanel::default().show_inside(ui, |ui| {
        let Some(id) = app.characters.selected.clone() else {
            ui.label("Select or create a character.");
            return;
        };
        // whether the character is in the loaded campaign, and the way in or out
        let (member, in_name) = {
            let w = app.world.read().unwrap();
            (w.campaign.character(&id).is_some(), w.campaign.name.clone())
        };
        if !app.no_campaign { ui.horizontal_wrapped(|ui| {
            if member {
                ui.label(egui::RichText::new(format!("In {in_name}")).weak());
                if ui.button("Remove from campaign").on_hover_text("Take the character out of this campaign. It stays on your list, and in any other campaign it is in.").clicked() {
                    app.world.write().unwrap().leave_campaign(&id);
                }
            } else {
                ui.label(egui::RichText::new(format!("Not in {in_name}")).weak());
                if ui.add(crate::ui::theme::primary("➕ Add to campaign")).on_hover_text("Bring this character into the campaign you have loaded").clicked() {
                    app.world.write().unwrap().join_campaign(&id);
                }
            }
        }); }
        if member {
            build_row(app, ui, &id);
            crate::ui::death::chance_row(ui, &mut app.world.write().unwrap(), &id);
        }
        photo_row(app, ui, &id);
        // an STL dropped on the window is this character's model
        if let Some(file) = ui.ctx().input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).find(|f| dnd_core::stl::is_stl(f))) {
            let done = app.world.write().unwrap().set_model(&id, &file);
            match done {
                Ok(()) => app.set_status("3D model saved with the character".to_string(), false),
                Err(e) => app.set_status(e, true),
            }
            app.characters.tab = Tab::Model;
        }
        // in a narrow window (or with Windows display scaling) the buttons go
        // on their own row instead of covering the tabs
        let narrow = ui.available_width() < 1400.0;
        // a book's own sheet is one button more
        let books_below = ui.available_width() < 1650.0;
        ui.horizontal_wrapped(|ui| {
            for (t, l) in [
                (Tab::Build, "Build"),
                (Tab::Sheet, "Sheet"),
                (Tab::Inventory, "Inventory"),
                (Tab::Spells, "Spells"),
                (Tab::Modifiers, "Modifiers"),
                (Tab::Notes, "Notes & State"),
                (Tab::PlayerNotes, "Player's notes"),
                (Tab::Model, "3D model"),
            ] {
                crate::ui::theme::choice(ui, &mut app.characters.tab, t, l);
            }
            if narrow {
                ui.end_row();
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if app.characters.confirm_delete {
                    if ui.button("Delete for good").on_hover_text("Every campaign loses this character, and its file is deleted").clicked() {
                        let mut w = app.world.write().unwrap();
                        w.clear_portrait(&id);
                        w.campaign.characters.retain(|c| c.id != id);
                        w.roster.retain(|c| c.id != id);
                        w.campaign.log(format!("character '{id}' deleted"));
                        w.touch();
                        drop(w);
                        if let Err(e) = dnd_core::save::delete_roster_character(&app.paths.characters_dir, &id) {
                            app.set_status(format!("{e:#}"), true);
                        }
                        app.characters.selected = None;
                        app.characters.confirm_delete = false;
                        return;
                    }
                    if ui.button("Cancel").clicked() {
                        app.characters.confirm_delete = false;
                    }
                    ui.label(egui::RichText::new("Delete it from every campaign?").color(BAD));
                } else if ui.button("🗑 Delete").clicked() {
                    app.characters.confirm_delete = true;
                }
                // the character laid out like the usual three-page 5E sheet,
                // alone or with every feature and spell in full after it, and
                // the one page of what it can do in a fight
                for (label, hover, suffix, kind) in [
                    ("📄 Character sheet", "The character on the classic three-page 5E sheet layout, to print or save as a PDF", "sheet", Some(0)),
                    ("📄 Character sheet + cheat sheet", "The character sheet, then every feature and spell in full (with every spell a cleric or druid can prepare)", "sheet_and_cheat_sheet", Some(1)),
                    ("⚔ Action economy", "One page for a fight: AC, speed and spellcasting on top, then actions (with weapons), bonus actions, reactions, free actions and combat features", "action_economy", Some(2)),
                ] {
                    if ui.button(label).on_hover_text(hover).clicked() {
                        export_sheet(app, &id, suffix, kind);
                    }
                }
                if !books_below {
                    book_sheet_buttons(ui, app, &id);
                }
                if ui.button("Save .toml").clicked() {
                    let res = {
                        let w = app.world.read().unwrap();
                        w.character_anywhere(&id).map(|c| {
                            let p = app.paths.exports_dir.join(format!("{id}.toml"));
                            dnd_core::save::save_character(c, &p).map(|_| p)
                        })
                    };
                    match res {
                        Some(Ok(p)) => app.set_status(format!("Wrote {}", p.display()), false),
                        Some(Err(e)) => app.set_status(format!("{e:#}"), true),
                        None => {}
                    }
                }
            });
            if books_below {
                ui.end_row();
                book_sheet_buttons(ui, app, &id);
            }
        });
        ui.separator();
        if app.characters.selected.is_none() {
            return;
        }

        let world = app.world.clone();
        let mut w = world.write().unwrap();
        let w = &mut *w;
        let mut journal = w.journal_info(&id);
        if w.campaign.character(&id).is_none() {
            journal.given.clear();
        }
        let model = w.character_anywhere(&id).and_then(|c| w.model_path(c));
        let lib = &w.library;
        let off = w.library.off_packs(&w.campaign.settings);
        let scenes = w.campaign.settings.death_scenes.clone();
        let found = match w.campaign.characters.iter_mut().find(|c| c.id == id) {
            Some(c) => Some(c),
            None => w.roster.iter_mut().find(|c| c.id == id),
        };
        let Some(ch) = found else {
            app.characters.selected = None;
            return;
        };
        let before = ch.clone();
        crate::ui::theme::edge_scroll(ui, egui::ScrollArea::vertical(), |ui| match app.characters.tab {
            Tab::Build => build_tab(ui, ch, lib, &off, &mut app.characters),
            Tab::Sheet => sheet_tab(ui, ch, lib, &mut app.characters),
            Tab::Inventory => inventory_tab(ui, ch, lib, &mut app.characters),
            Tab::Spells => spells_tab(ui, ch, lib, &mut app.characters),
            Tab::Modifiers => modifiers_tab(ui, ch, &weapon_groups(lib)),
            Tab::Notes => notes_tab(ui, ch, lib, &scenes),
            Tab::Model => {
                app.characters.model.show(ui, model.as_deref(), &mut ch.model);
                ui.label(crate::ui::theme::muted(if ch.model.is_none() { "Drop an STL file on this window to give this character a 3D model, the kind made for printing miniatures." } else { "Drop another STL file on this window to change it." }));
            }
            Tab::PlayerNotes => {
                player_notes_tab(ui, ch, &journal, &mut app.characters.note_open);
                journal_view(ui, ch, &journal, &mut app.characters.note_open);
            }
        });
        if *ch != before {
            let on = |c: &Character| c.conditions.iter().any(|x| x == "concentrating");
            let lost = on(&before) && !on(ch);
            // a level put in by hand is one the player no longer has to take
            ch.level_ups = ch.level_ups.saturating_sub(ch.total_level().saturating_sub(before.total_level()));
            w.revision += 1;
            // unticked here: their spell ends, and their token knows
            if let Some(c) = w.pc_combatant(&id).filter(|_| lost) {
                let _ = w.end_concentration(&c);
            }
        }
    });
}

/// Who may change the character's build, and levels for its player to take.
fn build_row(app: &mut DmApp, ui: &mut egui::Ui, id: &str) {
    let Some((locked, played, level, waiting, player)) = app.world.read().unwrap().campaign.character(id).map(|c| (c.locked, c.played, c.total_level(), c.level_ups, c.player.clone())) else { return };
    let who = if player.is_empty() { "Its player".to_string() } else { player };
    let mut lock = None;
    let mut give = None;
    ui.horizontal_wrapped(|ui| {
        if locked {
            ui.label(egui::RichText::new("🔒 Build locked").strong());
            if ui.button("🔓 Unlock").on_hover_text(format!("Let {who} change race, class, scores and the rest in their app, to fix a mistake. Items, coins, wounds and level stay. It locks again at the next Start game, or when you lock it.")).clicked() {
                lock = Some(false);
            }
        } else {
            let (text, tip) = if played { ("🔓 Build unlocked", format!("{who} can change it in their app until you lock it, or until the next Start game")) } else { ("🔓 Not locked yet", "Locks by itself when you press Start game on the Dashboard".to_string()) };
            ui.label(egui::RichText::new(text).weak()).on_hover_text(tip);
            if ui.button("🔒 Lock").on_hover_text("From now on only you change the build").clicked() {
                lock = Some(true);
            }
        }
        ui.separator();
        let tip = format!("{who} gets a message in their app to level up, and picks what level {} brings there", level + waiting + 1);
        if ui.add_enabled(level + waiting < 20, crate::ui::theme::primary("⬆ Level Up")).on_hover_text(tip).clicked() {
            give = Some(true);
        }
        if waiting > 0 {
            let n = if waiting == 1 { String::new() } else { format!(" ({waiting} levels)") };
            ui.label(egui::RichText::new(format!("Waiting for {who} to take level {}{n}", level + waiting)).color(crate::ui::theme::ORANGE));
            if ui.button("Take back").clicked() {
                give = Some(false);
            }
        }
    });
    if lock.is_none() && give.is_none() {
        return;
    }
    let mut w = app.world.write().unwrap();
    if let Some(l) = lock {
        w.lock_build(id, l);
    }
    if let Some(g) = give {
        if let Err(e) = w.offer_level(id, g) {
            drop(w);
            app.set_status(e, true);
        }
    }
}

/// The photo the character's player sent from their app, if any: small, big
/// while the pointer is on it, with a way to make a token of it.
fn photo_row(app: &mut DmApp, ui: &mut egui::Ui, id: &str) {
    let (path, name) = {
        let w = app.world.read().unwrap();
        let Some(ch) = w.character_anywhere(id) else { return };
        let Some(path) = w.portrait_path(ch) else { return };
        (path, ch.name.clone())
    };
    let tex = app.characters.photos.get(ui.ctx(), &path);
    ui.horizontal(|ui| {
        match &tex {
            Some(t) => {
                let fit = |side: f32| t.size_vec2() * (side / t.size_vec2().max_elem());
                ui.add(egui::Image::new(t).fit_to_exact_size(fit(72.0)).corner_radius(4.0)).on_hover_ui(|ui| {
                    ui.add(egui::Image::new(t).fit_to_exact_size(fit(420.0)));
                });
            }
            None => {
                ui.colored_label(BAD, "The photo can't be shown");
            }
        }
        ui.vertical(|ui| {
            ui.label(crate::ui::theme::muted("Photo from the player's app"));
            if tex.is_some() && ui.button("Make a token").on_hover_text("Fit this photo in a circle, for this character on the map").clicked() {
                crate::ui::content::flush(app);
                app.content.tokens = true;
                app.content.error.clear();
                app.content.token_added.clear();
                app.content.maker.open_for(path.clone(), &name);
                app.view = crate::app::View::Content;
            }
        });
    });
}

fn build_tab(ui: &mut egui::Ui, ch: &mut Character, lib: &Library, off: &[String], st: &mut CharState) {
    // rule checks: the DM may give anything, but sees what breaks the rules
    let rules_sheet = derive(ch, lib);
    let problems = requirements::check_with(lib, ch, &rules_sheet);
    let renv = requirements::env(ch, &rules_sheet);
    let feat_bad = |id: &str| lib.feats.get(id).and_then(|f| requirements::feat_failure(&renv, f));
    heading(ui, "Rules check");
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut ch.allow_rule_breaks, "Let this character's player pick options they don't qualify for");
        dnd_mapview::help::text(ui, "You (the DM) can always give a character anything; it just shows in red. Players can only pick what their character qualifies for, unless you tick this box, or tick \"Players may break the rules\" on the Dashboard for everyone.");
    });
    if problems.is_empty() {
        ui.label(egui::RichText::new("Everything this character has meets the rules.").weak());
    } else {
        egui::Frame::new().stroke(egui::Stroke::new(1.5_f32, BAD)).corner_radius(crate::ui::theme::R_CTRL).inner_margin(8.0).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(egui::RichText::new(format!("{} thing(s) break the rules (allowed because you are the DM):", problems.len())).color(BAD).strong());
            for p in &problems {
                ui.label(egui::RichText::new(format!("- {}", p.message)).color(BAD));
            }
        });
    }
    // content from packs this campaign leaves out (players may still build with them)
    let outside = requirements::from_excluded_packs(lib, ch, off);
    if !outside.is_empty() {
        let orange = crate::ui::theme::ORANGE;
        egui::Frame::new().stroke(egui::Stroke::new(1.5_f32, orange)).corner_radius(crate::ui::theme::R_CTRL).inner_margin(8.0).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(egui::RichText::new(format!("⚠ {} thing(s) come from packs this campaign leaves out:", outside.len())).color(orange).strong());
            for line in &outside {
                ui.label(egui::RichText::new(format!("- {line}")).color(orange));
            }
            ui.label(egui::RichText::new("Turn packs on or off on the Campaign screen.").weak().small());
        });
    }
    heading(ui, "Identity");
    // two label/field pairs per row when there's room, one when narrow
    let narrow = ui.available_width() < 640.0;
    let field = 170.0;
    egui::Grid::new("ident").num_columns(if narrow { 2 } else { 4 }).spacing([10.0, 6.0]).show(ui, |ui| {
        ui.label("Name");
        ui.add(crate::ui::theme::line_edit(&mut ch.name).desired_width(field));
        if narrow {
            ui.end_row();
        }
        ui.label("Player");
        ui.add(crate::ui::theme::line_edit(&mut ch.player).desired_width(field));
        ui.end_row();
        ui.label("Alignment");
        dnd_mapview::help::alignment_combo(ui, ("alignment", &ch.id), &mut ch.alignment, field);
        if narrow {
            ui.end_row();
        }
        ui.label("XP");
        ui.horizontal(|ui| {
            ui.add(egui::DragValue::new(&mut ch.xp).speed(10));
            let lvl = lib.rules.level_for_xp(ch.xp);
            ui.label(egui::RichText::new(format!("(XP level {lvl})")).weak());
        });
        ui.end_row();
        ui.label("Race");
        ui.horizontal(|ui| {
            entry_combo(ui, "species", &mut ch.species, &lib.list(Kind::Species), "— none —", lib, Kind::Species);
        });
        if narrow {
            ui.end_row();
        }
        ui.label("Background");
        ui.horizontal(|ui| {
            entry_combo(ui, "background", &mut ch.background, &lib.list(Kind::Background), "— none —", lib, Kind::Background);
        });
        ui.end_row();
    });

    heading(ui, "Classes");
    let classes = lib.list(Kind::Class);
    let mut remove: Option<usize> = None;
    for (i, cl) in ch.classes.iter_mut().enumerate() {
        let (lvl, cur_class) = (cl.level, cl.class.clone());
        ui.horizontal_wrapped(|ui| {
            checked_combo(ui, ("class", i), &mut cl.class, &classes, "— class —", lib, Kind::Class, |id| if id == cur_class { reasons(&problems, Area::Class, id) } else { None });
            let sub_at = lib.classes.get(&cl.class).map(|c| c.subclass_level).unwrap_or(1);
            let subs: Vec<(String, String)> = lib.subclasses_of(&cl.class).into_iter().map(|s| (s.id.clone(), s.name.clone())).collect();
            let mut sub = cl.subclass.clone().unwrap_or_default();
            let label = lib.classes.get(&cl.class).map(|c| if c.subclass_label.is_empty() { "— subclass —".to_string() } else { format!("— {} —", c.subclass_label) }).unwrap_or("— subclass —".into());
            let sub_bad = |id: &str| if lvl < sub_at { Some(format!("Comes at class level {sub_at}; this character is level {lvl}")) } else { reasons(&problems, Area::Subclass, id) };
            if checked_combo(ui, ("subclass", i), &mut sub, &subs, &label, lib, Kind::Subclass, sub_bad) {
                cl.subclass = if sub.is_empty() { None } else { Some(sub) };
            }
            ui.label("Level");
            ui.add(egui::DragValue::new(&mut cl.level).range(1..=20));
            if let Some(c) = lib.classes.get(&cl.class) {
                ui.label(egui::RichText::new(format!("d{}", c.hit_die)).weak());
                if lib.rules.hp_mode == "roll" || !cl.hp_rolls.is_empty() {
                    ui.label(egui::RichText::new(format!("rolls {:?}", cl.hp_rolls)).weak().small());
                }
            }
            if ui.button("✖").clicked() {
                remove = Some(i);
            }
        });
    }
    if let Some(i) = remove {
        ch.classes.remove(i);
    }
    if ui.button("➕ Add class (multiclass)").clicked() {
        ch.classes.push(ClassLevel { class: classes.first().map(|c| c.0.clone()).unwrap_or_default(), level: 1, ..Default::default() });
    }

    heading(ui, "Ability scores (base, before race/feat bonuses)");
    ui.horizontal_wrapped(|ui| {
        ui.label("Method");
        dnd_mapview::help::term(ui, "ability_method");
        egui::ComboBox::from_id_salt("abmethod").selected_text(if ch.ability_method.is_empty() { "manual" } else { &ch.ability_method }).show_ui(ui, |ui| {
            for m in ["point_buy", "standard_array", "rolled", "manual"] {
                // a point-buy table comes from a book
                if m == "point_buy" && lib.rules.point_buy.costs.is_empty() {
                    continue;
                }
                ui.selectable_value(&mut ch.ability_method, m.to_string(), m);
            }
        });
        if !lib.rules.standard_array.is_empty() && ui.button("Apply standard array").clicked() {
            let a = &lib.rules.standard_array;
            let get = |i: usize| a.get(i).copied().unwrap_or(10);
            ch.base_abilities = Abilities { str: get(0), dex: get(1), con: get(2), int: get(3), wis: get(4), cha: get(5) };
        }
        if ui.button("Reset to 10s").clicked() {
            ch.base_abilities = Abilities::default();
        }
        if ch.ability_method == "point_buy" {
            let scores: Vec<i32> = ABILITY_KEYS.iter().map(|k| ch.base_abilities.get(k).unwrap()).collect();
            match lib.rules.point_buy_cost(&scores) {
                Some(cost) => {
                    let c = if cost > lib.rules.point_buy.budget { egui::Color32::from_rgb(220, 80, 80) } else { egui::Color32::from_rgb(120, 170, 120) };
                    ui.colored_label(c, format!("Point buy: {cost} / {}", lib.rules.point_buy.budget));
                }
                None => {
                    ui.colored_label(egui::Color32::from_rgb(220, 80, 80), format!("scores must be {}–{} for point buy", lib.rules.point_buy.min, lib.rules.point_buy.max));
                }
            }
        }
    });
    let sheet = derive(ch, lib);
    ui.horizontal_wrapped(|ui| {
        for k in ABILITY_KEYS {
            ui.vertical(|ui| {
                ui.label(egui::RichText::new(k.to_uppercase()).strong());
                let v = ch.base_abilities.get_mut(k).unwrap();
                ui.add(egui::DragValue::new(v).range(1..=30));
                let fin = sheet.abilities.get(k).unwrap();
                ui.label(egui::RichText::new(format!("= {} ({})", fin, bonus(dnd_core::ability_mod(fin)))).weak());
            });
            ui.add_space(6.0);
        }
    });

    // features that offer a pick: Fighting Style, Eldritch Invocations, Draconic Ancestry…
    let open: Vec<_> = sheet.features.iter().filter(|f| !f.options.is_empty()).collect();
    if !open.is_empty() {
        heading(ui, "Choices (fighting style, invocations, ancestry…)");
        for f in open {
            let opts: Vec<(String, String)> = dnd_core::builder::feature_options(lib, &f.options).iter().map(|x| (x.id.clone(), x.name.clone())).collect();
            let mut slots: Vec<String> = ch.choices.get(&f.name).cloned().unwrap_or_default();
            let n = (f.picks as usize).max(slots.len());
            slots.resize(n, String::new());
            let mut changed = false;
            ui.label(egui::RichText::new(format!("{} ({}, pick {})", f.name, f.source, f.picks)).strong()).on_hover_text(&f.description);
            ui.horizontal_wrapped(|ui| {
                ui.add_space(12.0);
                for (i, slot) in slots.iter_mut().enumerate() {
                    changed |= checked_combo(ui, ("choice", &f.name, i), slot, &opts, "— choose —", lib, Kind::Feat, feat_bad);
                }
            });
            if changed {
                let mut picked: Vec<String> = Vec::new();
                for s in slots.into_iter().filter(|s| !s.is_empty()) {
                    if !picked.contains(&s) {
                        picked.push(s);
                    }
                }
                if picked.is_empty() {
                    ch.choices.remove(&f.name);
                } else {
                    ch.choices.insert(f.name.clone(), picked);
                }
            }
        }
    }

    // spells a race or feature lets the character pick (the high elf's wizard cantrip)
    let spell_picks: Vec<_> = sheet.features.iter().filter(|f| f.options.is_empty() && f.spell_choice.is_some()).collect();
    if !spell_picks.is_empty() {
        heading(ui, "Spell choices (race and features)");
        for f in spell_picks {
            let Some(sc) = &f.spell_choice else { continue };
            // the allowed spells, plus anything already picked so a bad pick still shows (in red)
            let mut opts: Vec<(String, String)> = dnd_core::builder::spell_choice_options(lib, sc).iter().map(|s| (s.id.clone(), s.name.clone())).collect();
            let mut slots: Vec<String> = ch.choices.get(&f.name).cloned().unwrap_or_default();
            for id in &slots {
                if !opts.iter().any(|(o, _)| o == id) {
                    opts.push((id.clone(), lib.spells.get(id).map(|s| s.name.clone()).unwrap_or_else(|| id.clone())));
                }
            }
            let n = (sc.count as usize).max(slots.len());
            slots.resize(n, String::new());
            let mut changed = false;
            ui.label(egui::RichText::new(format!("{} ({}): choose {}", f.name, f.source, sc.describe())).strong()).on_hover_text(&f.description);
            ui.horizontal_wrapped(|ui| {
                ui.add_space(12.0);
                for (i, slot) in slots.iter_mut().enumerate() {
                    changed |= checked_combo(ui, ("spell_choice", &f.name, i), slot, &opts, "— choose —", lib, Kind::Spell, |id| reasons(&problems, Area::Choice, id));
                }
            });
            if changed {
                let mut picked: Vec<String> = Vec::new();
                for s in slots.into_iter().filter(|s| !s.is_empty()) {
                    if !picked.contains(&s) {
                        picked.push(s);
                    }
                }
                if picked.is_empty() {
                    ch.choices.remove(&f.name);
                } else {
                    ch.choices.insert(f.name.clone(), picked);
                }
            }
        }
    }

    heading(ui, "Advancements (ASI / feats at class levels)");
    // class options (tag `option`) are picked above, not as general feats
    let feats: Vec<(String, String)> = lib.list(Kind::Feat).into_iter().filter(|(id, _)| lib.feats.get(id).map(|f| !dnd_core::builder::is_option_feat(f)).unwrap_or(true)).collect();
    let mut remove: Option<usize> = None;
    // a multiclassed character's improvements each belong to one class (empty id: the first)
    let class_opts: Vec<(String, String)> = ch.classes.iter().enumerate().filter_map(|(i, cl)| lib.classes.get(&cl.class).map(|c| (if i == 0 { String::new() } else { c.id.clone() }, c.name.clone()))).collect();
    for (i, adv) in ch.advancements.iter_mut().enumerate() {
        let adv_why = reasons(&problems, Area::Advancement, &adv.level.to_string());
        let row = ui.horizontal_wrapped(|ui| {
            if class_opts.len() > 1 {
                let first = class_opts[0].1.clone();
                let rest: Vec<(String, String)> = class_opts[1..].to_vec();
                crate::ui::id_combo(ui, ("advclass", i), &mut adv.class, &rest, &first);
            }
            ui.label("Level");
            ui.add(egui::DragValue::new(&mut adv.level).range(1..=20));
            for k in ABILITY_KEYS {
                let mut v = adv.ability_increases.get(k).copied().unwrap_or(0);
                ui.label(k.to_uppercase());
                if ui.add(egui::DragValue::new(&mut v).range(0..=2)).changed() {
                    if v == 0 {
                        adv.ability_increases.remove(k);
                    } else {
                        adv.ability_increases.insert(k.to_string(), v);
                    }
                }
            }
            ui.label("or feat");
            let mut f = adv.feat.clone().unwrap_or_default();
            if checked_combo(ui, ("advfeat", i), &mut f, &feats, "— none —", lib, Kind::Feat, feat_bad) {
                adv.feat = if f.is_empty() { None } else { Some(f) };
            }
            if ui.button("✖").clicked() {
                remove = Some(i);
            }
        });
        flag(ui, &row.response, adv_why.as_deref());
    }
    if let Some(i) = remove {
        ch.advancements.remove(i);
    }
    ui.horizontal_wrapped(|ui| {
        if ui.button("➕ Add advancement").clicked() {
            let next = ch.advancements.iter().map(|a| a.level).max().map(|l| l + 4).unwrap_or(4);
            ch.advancements.push(Advancement { level: next, ..Default::default() });
        }
        let asi: Vec<String> = ch
            .classes
            .iter()
            .filter_map(|c| lib.classes.get(&c.class).map(|k| (k, c.level)))
            .map(|(k, lvl)| format!("{}: {}", k.name, k.asi_levels.iter().filter(|l| **l <= lvl).map(|l| l.to_string()).collect::<Vec<_>>().join(", ")))
            .collect();
        ui.label(egui::RichText::new(format!("ASI levels reached — {}", asi.join(" · "))).weak());
    });

    heading(ui, "Bonus feats (not from an ASI)");
    ui.horizontal_wrapped(|ui| {
        let mut remove: Option<usize> = None;
        for (i, f) in ch.feats.iter().enumerate() {
            let name = lib.feats.get(f).map(|x| x.name.clone()).unwrap_or_else(|| f.clone());
            dnd_mapview::help::entry(ui, lib, Kind::Feat, f);
            let b = ui.button(format!("{name} ✖"));
            flag(ui, &b, reasons(&problems, Area::Feat, f).as_deref());
            if b.clicked() {
                remove = Some(i);
            }
        }
        if let Some(i) = remove {
            ch.feats.remove(i);
        }
        checked_combo(ui, "featpick", &mut st.feat_pick, &feats, "— pick feat —", lib, Kind::Feat, feat_bad);
        if ui.button("Add").clicked() && !st.feat_pick.is_empty() {
            ch.feats.push(st.feat_pick.clone());
            st.feat_pick.clear();
        }
    });

    // only the DM gives these: a bargain struck, a curse caught
    if !lib.setting_features.is_empty() || !ch.setting_features.is_empty() {
        heading(ui, "Setting features (dark bargains, curses…)");
        ui.horizontal_wrapped(|ui| {
            let mut remove: Option<usize> = None;
            for (i, id) in ch.setting_features.iter().enumerate() {
                let (name, cat) = lib.setting_features.get(id).map(|x| (x.name.clone(), x.category_label().to_string())).unwrap_or_else(|| (id.clone(), "unknown".into()));
                dnd_mapview::help::entry(ui, lib, Kind::SettingFeature, id);
                if ui.button(format!("{name} ✖")).on_hover_text(format!("{cat}. Click to take it away.")).clicked() {
                    remove = Some(i);
                }
            }
            if let Some(i) = remove {
                ch.setting_features.remove(i);
            }
            // grouped by category, then by name; the ones the character has are left out
            let mut opts: Vec<(String, String)> = lib
                .setting_features
                .values()
                .filter(|x| !ch.setting_features.contains(&x.id))
                .map(|x| (x.id.clone(), format!("{}: {}", x.category_label(), x.name)))
                .collect();
            opts.sort_by(|a, b| a.1.to_lowercase().cmp(&b.1.to_lowercase()));
            crate::ui::id_combo(ui, "sfpick", &mut st.setting_feature_pick, &opts, "— pick one —");
            if ui.button("Give").clicked() && !st.setting_feature_pick.is_empty() {
                ch.setting_features.push(std::mem::take(&mut st.setting_feature_pick));
            }
        });
    }

    heading(ui, "Skill proficiencies");
    let hints: Vec<String> = ch
        .classes
        .iter()
        .filter_map(|c| lib.classes.get(&c.class))
        .map(|k| format!("{}: choose {} from {}", k.name, k.skill_choices.count, if k.skill_choices.from.is_empty() { "any".to_string() } else { k.skill_choices.from.join(", ") }))
        .collect();
    for h in hints {
        ui.label(egui::RichText::new(h).weak());
    }
    if let Some(bg) = lib.backgrounds.get(&ch.background) {
        if !bg.skill_proficiencies.is_empty() {
            ui.label(egui::RichText::new(format!("{} background grants: {}", bg.name, bg.skill_proficiencies.join(", "))).weak());
        }
    }
    // skills the background, race or a feat's pick give: picking them again is wasted
    let given = dnd_core::builder::granted_skills(lib, ch, &sheet);
    ui.columns(3, |cols| {
        for (i, s) in lib.rules.skills.iter().enumerate() {
            let ui = &mut cols[i % 3];
            let mut on = ch.skill_proficiencies.contains(&s.key);
            let from = given.iter().find(|(k, _)| *k == s.key).map(|(_, f)| f.clone());
            let label = format!("{} ({})", s.name, s.ability.to_uppercase());
            let r = match &from {
                // already had: red, and only to be unticked
                Some(f) => {
                    let text = egui::RichText::new(format!("{label} (already have, from {f})")).color(super::BAD);
                    ui.add_enabled(on, egui::Checkbox::new(&mut on, text))
                }
                None => ui.checkbox(&mut on, label),
            };
            flag(ui, &r, reasons(&problems, Area::Skill, &s.key).as_deref());
            if r.changed() {
                if on {
                    ch.skill_proficiencies.push(s.key.clone());
                } else {
                    ch.skill_proficiencies.retain(|k| k != &s.key);
                }
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.label(format!("Expertise ({} of {} from features):", ch.expertise.iter().filter(|k| !k.is_empty()).count(), sheet.expertise_picks));
        for s in sheet.skills.iter().filter(|s| s.proficient) {
            let mut on = ch.expertise.contains(&s.key);
            if ui.checkbox(&mut on, &s.name).changed() {
                if on {
                    ch.expertise.push(s.key.clone());
                } else {
                    ch.expertise.retain(|k| k != &s.key);
                }
            }
        }
    });

    let species = lib.species.get(&ch.species);
    let background = lib.backgrounds.get(&ch.background);
    let class = ch.classes.first().and_then(|c| lib.classes.get(&c.class));
    // each later class (multiclassing) adds only the tools multiclassing into it gives
    let later: Vec<&dnd_core::Class> = ch.classes.iter().skip(1).filter_map(|c| lib.classes.get(&c.class)).collect();

    // ---- languages: the race and background's, then a pick for each free choice
    heading(ui, "Languages");
    {
        let fixed = dnd_core::builder::fixed_languages(species, background);
        let slots = dnd_core::builder::language_slots(species, background);
        let all: Vec<String> = lib.rules.languages.clone();
        let given = |l: &str| fixed.iter().any(|(x, _)| x.eq_ignore_ascii_case(l));
        let picks: Vec<String> = ch.languages.iter().filter(|l| !given(l)).cloned().collect();
        let names = |chosen: &[String]| -> Vec<(String, String)> {
            let mut v: Vec<(String, String)> = all.iter().filter(|l| !given(l)).map(|l| (l.clone(), l.clone())).collect();
            // a language the rules list doesn't have still shows
            for c in chosen.iter().filter(|c| !c.is_empty() && !all.contains(c)) {
                v.push((c.clone(), c.clone()));
            }
            v
        };
        if let Some(new) = pick_rows(ui, "lang", &fixed, &slots.iter().map(|from| (format!("choice from {from}"), names(&picks))).collect::<Vec<_>>(), &picks, names(&picks)) {
            ch.languages = new;
        }
    }

    // ---- tools: the race, class and background's, then a pick for each choice
    heading(ui, "Tools");
    {
        let (fixed, slots) = dnd_core::builder::tool_grants_with(&lib.rules, species, class, &later, background);
        let given = |t: &str| fixed.iter().any(|(x, _)| x.eq_ignore_ascii_case(t));
        let picks: Vec<String> = ch.tool_proficiencies.iter().filter(|t| !given(t)).cloned().collect();
        let as_opts = |v: Vec<String>, chosen: &[String]| -> Vec<(String, String)> {
            let mut o: Vec<(String, String)> = v.into_iter().map(|t| (t.clone(), t)).collect();
            for c in chosen.iter().filter(|c| !c.is_empty()) {
                if !o.iter().any(|(x, _)| x == c) {
                    o.push((c.clone(), c.clone()));
                }
            }
            o
        };
        let all: Vec<String> = lib.rules.tools.iter().map(|t| t.name.clone()).filter(|t| !given(t)).collect();
        let slot_rows: Vec<(String, Vec<(String, String)>)> = slots.iter().map(|s| (format!("{} from {}", s.label, s.from), as_opts(s.options.clone(), &picks))).collect();
        if let Some(new) = pick_rows(ui, "tool", &fixed, &slot_rows, &picks, as_opts(all, &picks)) {
            ch.tool_proficiencies = new;
        }
    }

    // ---- starting equipment: pick an option per line, then add it all to the inventory
    if let Some(c) = class {
        let lines = dnd_core::builder::gear_lines(c, background);
        if !lines.is_empty() {
            heading(ui, "Starting equipment");
            if st.gear_for != ch.id {
                st.gear_for = ch.id.clone();
                st.gear_choices.clear();
                st.gear_weapons.clear();
            }
            st.gear_choices.resize(lines.len(), 0);
            let items = dnd_core::builder::item_names(lib);
            ui.label(egui::RichText::new(format!("From {}{}. Pick one option per line, then add it to the inventory.", c.name, background.map(|b| format!(" and {}", b.name)).unwrap_or_default())).weak());
            for (i, line) in lines.iter().enumerate() {
                let options = dnd_core::builder::gear_options(line, &items);
                if st.gear_choices[i] >= options.len() {
                    st.gear_choices[i] = 0;
                }
                ui.horizontal_wrapped(|ui| {
                    ui.add_space(12.0);
                    if options.len() <= 1 {
                        if let Some(o) = options.first() {
                            ui.label(format!("• {}", dnd_core::builder::gear_option_text(o, &items)));
                        }
                    } else {
                        for (n, o) in options.iter().enumerate() {
                            ui.radio_value(&mut st.gear_choices[i], n, dnd_core::builder::gear_option_text(o, &items));
                        }
                    }
                });
            }
            // "a martial weapon" and the like: pick which one
            let slots = dnd_core::builder::weapon_slots(&lines, &st.gear_choices, &items);
            st.gear_weapons.resize(slots.len(), String::new());
            for (p, slot) in st.gear_weapons.iter_mut().zip(&slots) {
                if !p.is_empty() && !lib.items.get(p.as_str()).map(|i| slot.fits(i)).unwrap_or(false) {
                    p.clear();
                }
            }
            for (i, slot) in slots.iter().enumerate() {
                let opts: Vec<(String, String)> = dnd_core::builder::weapon_options(lib, slot).iter().map(|o| (o.id.clone(), o.name.clone())).collect();
                ui.horizontal_wrapped(|ui| {
                    ui.add_space(12.0);
                    ui.label(egui::RichText::new(format!("Weapon for \"{}\"", slot.text)).weak());
                    checked_combo(ui, ("gear_weapon", i), &mut st.gear_weapons[i], &opts, &format!("— {} —", slot.describe()), lib, Kind::Item, |_| None);
                });
            }
            let unpicked = st.gear_weapons.iter().filter(|w| w.is_empty()).count();
            ui.horizontal_wrapped(|ui| {
                if ui.button("➕ Add starting equipment to inventory").clicked() {
                    let (mut inv, money) = dnd_core::builder::starting_gear(&lines, &st.gear_choices, &items);
                    // the weapons picked for "a martial weapon"; any not picked stay as words
                    let _ = dnd_core::builder::swap_in_weapons(lib, &mut inv, &slots, &st.gear_weapons);
                    // ready to use: weapons equipped, armor and shield on unless already wearing some
                    let from = ch.inventory.len();
                    ch.inventory.extend(inv);
                    dnd_core::builder::equip_starting_gear(lib, &mut ch.inventory, from);
                    ch.currency.cp += money.cp;
                    ch.currency.sp += money.sp;
                    ch.currency.ep += money.ep;
                    ch.currency.gp += money.gp;
                    ch.currency.pp += money.pp;
                }
                if !ch.inventory.is_empty() {
                    ui.label(egui::RichText::new(format!("adds to the {} item(s) already in the inventory", ch.inventory.len())).weak());
                }
                if unpicked > 0 {
                    ui.label(egui::RichText::new(format!("{unpicked} weapon(s) not picked: added as words")).color(crate::ui::theme::ORANGE));
                }
            });
        }
    }
}

/// Proficiencies given outright (ticked, with where from), a dropdown for
/// each free choice, then any extras the DM gave beyond the rules (each
/// with a remove button). Returns the new list of picks when one changed:
/// slot picks first in order (blank until chosen), then the extras.
fn pick_rows(ui: &mut egui::Ui, salt: &str, fixed: &[(String, String)], slots: &[(String, Vec<(String, String)>)], picks: &[String], all: Vec<(String, String)>) -> Option<Vec<String>> {
    let mut rows: Vec<String> = picks.to_vec();
    let n = slots.len().max(rows.len());
    rows.resize(n, String::new());
    let mut changed = false;
    let mut remove: Option<usize> = None;
    ui.horizontal_wrapped(|ui| {
        for (name, from) in fixed {
            ui.label(format!("✓ {name}")).on_hover_text(format!("from {from}"));
            ui.label(egui::RichText::new(format!("({from})")).weak().small());
            ui.add_space(8.0);
        }
        if fixed.is_empty() && slots.is_empty() {
            ui.label(egui::RichText::new("None from the race, class or background.").weak());
        }
    });
    for i in 0..n {
        ui.horizontal_wrapped(|ui| {
            ui.add_space(12.0);
            let (label, opts) = match slots.get(i) {
                Some((label, opts)) => (label.clone(), opts.clone()),
                None => ("extra (beyond the rules)".to_string(), all.clone()),
            };
            // not one already picked in another row
            let opts: Vec<(String, String)> = opts.into_iter().filter(|(id, _)| *id == rows[i] || !rows.iter().enumerate().any(|(j, r)| j != i && r == id)).collect();
            changed |= crate::ui::id_combo(ui, (salt, i), &mut rows[i], &opts, "— choose —");
            ui.label(egui::RichText::new(&label).weak());
            if i >= slots.len() && ui.button("✖").clicked() {
                remove = Some(i);
            }
            if i < slots.len() && rows[i].is_empty() {
                ui.label(egui::RichText::new("not chosen yet").color(crate::ui::theme::ORANGE));
            }
        });
    }
    if let Some(i) = remove {
        rows.remove(i);
        changed = true;
    }
    if ui.button("➕ Add extra").clicked() {
        rows.push(String::new());
        changed = true;
    }
    if !changed {
        return None;
    }
    // blanks stay: an open choice, or an extra row about to be filled
    Some(rows)
}

fn stat_box(ui: &mut egui::Ui, label: &str, value: &str, sub: &str) -> egui::Response {
    // a fixed-width tile, so a row of them wraps instead of each one
    // stretching across the panel; long breakdowns are cut with a tooltip
    let r = egui::Frame::new().fill(crate::ui::theme::CARD).corner_radius(crate::ui::theme::R_CARD).inner_margin(7.0).show(ui, |ui| {
        ui.set_width(96.0);
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
            ui.label(egui::RichText::new(label.to_uppercase()).color(crate::ui::theme::MUTED).size(10.5).extra_letter_spacing(0.4));
            ui.label(egui::RichText::new(value).color(crate::ui::theme::ORANGE).size(20.0));
            // every tile has the small line (blank when there is nothing to say), so a row is one height
            let small = egui::RichText::new(if sub.is_empty() { " " } else { sub }).color(crate::ui::theme::MUTED).size(11.0);
            let l = ui.add(egui::Label::new(small).truncate());
            if !sub.is_empty() {
                l.on_hover_text(sub);
            }
        });
    });
    let key = match label {
        "Prof. bonus" => "proficiency_bonus",
        "Passive Perc." => "passive_perception",
        other => other,
    };
    dnd_mapview::help::term_in_corner(ui, r.response.rect, key);
    r.response
}

fn sheet_tab(ui: &mut egui::Ui, ch: &mut Character, lib: &Library, st: &mut CharState) {
    let s: Sheet = derive(ch, lib);
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new(&s.name).strong().size(22.0));
        ui.label(egui::RichText::new(format!("{} · {} · {} · level {}", s.class_line, s.species, s.background, s.level)).weak());
        ui.checkbox(&mut st.show_trace, "show modifier trace");
    });
    for wmsg in &s.warnings {
        ui.colored_label(egui::Color32::from_rgb(220, 150, 60), format!("⚠ {wmsg}"));
    }
    let mut tiles: Vec<(String, String, String)> = s.abilities.iter().map(|(k, v)| (k.to_uppercase(), bonus(dnd_core::ability_mod(v)), v.to_string())).collect();
    tiles.push(("Armor Class".into(), s.ac.to_string(), s.ac_breakdown.clone()));
    tiles.push(("Initiative".into(), bonus(s.initiative), String::new()));
    tiles.push(("Speed".into(), format!("{} ft", s.speed), s.speeds.iter().filter(|(k, _)| *k != "walk").map(|(k, v)| format!("{k} {v}")).collect::<Vec<_>>().join(" ")));
    tiles.push(("Prof. bonus".into(), bonus(s.proficiency_bonus), String::new()));
    tiles.push(("Passive Perc.".into(), s.passive_perception.to_string(), if s.darkvision > 0 { "darkvision".into() } else { String::new() }));
    tiles.push(("Hit dice".into(), s.hit_dice.iter().map(|(d, n)| format!("{n}{d}")).collect::<Vec<_>>().join(" "), String::new()));
    // as many tiles per row as fit (egui can't wrap framed tiles by itself)
    let per_row = (((ui.available_width() - 16.0) / 118.0).floor() as usize).max(1);
    for row in tiles.chunks(per_row) {
        ui.horizontal(|ui| {
            for (label, value, sub) in row {
                let r = stat_box(ui, label, value, sub);
                // the six abilities are checks to ask for
                if label.len() == 3 {
                    clickable(ui, r, &ch.id, &format!("check:{}", label.to_lowercase()));
                }
            }
        });
    }
    ui.horizontal_wrapped(|ui| {
        if ch.is_dead() {
            ui.label(egui::RichText::new("DEAD").color(BAD).strong());
            dnd_mapview::help::term(ui, "dead");
        }
        ui.label(egui::RichText::new("Hit points").strong());
        dnd_mapview::help::term(ui, "hit_points");
        ui.add(egui::DragValue::new(&mut ch.hp.current).range(-999..=s.hp_max));
        ui.label(format!("/ {}", s.hp_max));
        ui.label("temp");
        ui.add(egui::DragValue::new(&mut ch.hp.temp).range(0..=999));
        if ui.button("full heal").clicked() {
            ch.hp.current = s.hp_max;
            ch.hp.temp = 0;
        }
        let mut ov = ch.hp.max_override.is_some();
        if ui.checkbox(&mut ov, "override max").changed() {
            ch.hp.max_override = if ov { Some(s.hp_max) } else { None };
        }
        if let Some(m) = ch.hp.max_override.as_mut() {
            ui.add(egui::DragValue::new(m).range(1..=999));
        }
    });
    ui.horizontal_wrapped(|ui| {
        // the built-in font has no check/cross glyphs, so words instead
        ui.label("Death saves: successes");
        dnd_mapview::help::term(ui, "death_saves");
        ui.add(egui::DragValue::new(&mut ch.death_saves.successes).range(0..=3));
        ui.label("failures");
        ui.add(egui::DragValue::new(&mut ch.death_saves.failures).range(0..=3));
        ui.checkbox(&mut ch.inspiration, "Inspiration");
        dnd_mapview::help::term(ui, "inspiration");
    });

    ui.columns(2, |cols| {
        let ui = &mut cols[0];
        heading(ui, "Saving throws");
        for sv in &s.saves {
            ui.horizontal_wrapped(|ui| {
                ui.label(if sv.proficient { "⏺" } else { "○" });
                let r = ui.label(format!("{:<13}", sv.name)) | ui.label(egui::RichText::new(bonus(sv.bonus)).strong());
                clickable(ui, r, &ch.id, &format!("save:{}", sv.key));
                if !sv.notes.is_empty() {
                    ui.label(egui::RichText::new(sv.notes.join("; ")).weak().small());
                }
            });
        }
        heading(ui, "Attacks");
        egui::Grid::new("atk").striped(true).show(ui, |ui| {
            ui.label(egui::RichText::new("Name").weak());
            ui.label(egui::RichText::new("Hit").weak());
            ui.label(egui::RichText::new("Damage").weak());
            ui.label(egui::RichText::new("Range").weak());
            ui.end_row();
            for a in &s.attacks {
                ui.label(&a.name).on_hover_text(a.properties.join(", "));
                ui.label(egui::RichText::new(bonus(a.bonus)).strong());
                ui.label(format!("{} {}", a.damage, a.damage_type));
                ui.vertical(|ui| {
                    ui.label(&a.range);
                    if !a.notes.is_empty() {
                        ui.label(egui::RichText::new(a.notes.join("; ")).weak().small());
                    }
                });
                ui.end_row();
            }
        });
        if !s.spellcasting.is_empty() {
            heading(ui, "Spellcasting");
            for sc in &s.spellcasting {
                ui.label(format!(
                    "{}: {} · attack {} · DC {}{}{}",
                    sc.class_name,
                    sc.ability.to_uppercase(),
                    bonus(sc.attack_bonus),
                    sc.save_dc,
                    sc.prepared_max.map(|p| format!(" · prepare {p}")).unwrap_or_default(),
                    if sc.cantrips_known > 0 { format!(" · {} cantrips", sc.cantrips_known) } else { String::new() }
                ));
            }
            let slots: Vec<String> = s
                .spell_slots
                .iter()
                .enumerate()
                .filter(|(_, n)| **n > 0)
                .map(|(i, n)| format!("L{} {}/{}", i + 1, n.saturating_sub(s.spell_slots_used.get(i).copied().unwrap_or(0)), n))
                .collect();
            if !slots.is_empty() {
                ui.label(format!("Slots: {}", slots.join("  ")));
            }
            if let Some((n, l)) = s.pact_slots {
                ui.label(format!("Pact magic: {n} slots of level {l}"));
            }
        }
        if !s.granted_casting.is_empty() {
            heading(ui, "Spells from feats & traits");
            for g in &s.granted_casting {
                ui.label(format!("{}: {}", g.source, dnd_core::export::granted_casting_text(g, lib)));
            }
        }
        heading(ui, "Proficiencies");
        ui.label(format!("Armor: {}", s.proficiencies.armor.join(", ")));
        ui.label(format!("Weapons: {}", s.proficiencies.weapons.join(", ")));
        if lib.tools.is_empty() {
            ui.label(format!("Tools: {}", s.proficiencies.tools.join(", ")));
        } else {
            // a book's tool notes (Xanathar's) over each one it knows
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.label("Tools: ");
                for (i, t) in s.proficiencies.tools.iter().enumerate() {
                    let sep = if i + 1 < s.proficiencies.tools.len() { ", " } else { "" };
                    match lib.tools.find(t) {
                        Some(info) => {
                            ui.label(egui::RichText::new(t).underline()).on_hover_ui(|ui| {
                                ui.set_max_width(420.0);
                                ui.label(info.text());
                            });
                        }
                        None => {
                            ui.label(t.as_str());
                        }
                    }
                    ui.label(sep);
                }
            });
        }
        ui.label(format!("Languages: {}", s.proficiencies.languages.join(", ")));
        for (label, list) in [("Resistances", &s.damage_resistances), ("Immunities", &s.damage_immunities), ("Vulnerabilities", &s.damage_vulnerabilities)] {
            if !list.is_empty() {
                ui.label(format!("{label}: {}", list.join(", ")));
            }
        }
        if !s.other.is_empty() {
            heading(ui, "Other values");
            for (k, v) in &s.other {
                ui.label(format!("{k} = {v}"));
            }
        }

        let ui = &mut cols[1];
        heading(ui, "Skills");
        for sk in &s.skills {
            ui.horizontal_wrapped(|ui| {
                ui.label(if sk.expertise { "★" } else if sk.proficient { "⏺" } else { "○" });
                let r = ui.label(format!("{} ({})", sk.name, sk.ability.to_uppercase()));
                clickable(ui, r, &ch.id, &format!("skill:{}", sk.key));
                dnd_mapview::help::term(ui, &sk.key);
                let r = ui.label(egui::RichText::new(bonus(sk.bonus)).strong());
                clickable(ui, r, &ch.id, &format!("skill:{}", sk.key));
                if !sk.notes.is_empty() {
                    ui.label(egui::RichText::new(sk.notes.join("; ")).weak().small());
                }
            });
        }
        ui.label(egui::RichText::new(format!("Passive: Perception {} · Investigation {} · Insight {}", s.passive_perception, s.passive_investigation, s.passive_insight)).weak());
    });

    heading(ui, "Features & traits");
    for (i, f) in s.features.iter().filter(|f| !f.answered_choice()).enumerate() {
        // a feat and the pick it asks for can share a name
        egui::CollapsingHeader::new(format!("{} — {}{}", f.name, f.source, f.uses.map(|u| format!(" ({u}× per {})", if f.recharge.is_empty() { "rest" } else { &f.recharge })).unwrap_or_default())).id_salt(("feature", i)).show(ui, |ui| {
            ui.label(&f.description);
        });
    }

    if st.show_trace {
        heading(ui, "Modifier trace (why is this number what it is?)");
        egui::Grid::new("trace").striped(true).show(ui, |ui| {
            for t in &s.trace {
                ui.label(if t.applied { "✓" } else { "–" });
                ui.label(&t.target);
                ui.label(&t.op);
                ui.label(format!("{}{}", t.value, t.resolved.map(|v| format!(" = {v}")).unwrap_or_default()));
                ui.label(egui::RichText::new(&t.source).weak());
                ui.label(egui::RichText::new(&t.reason).weak().small());
                ui.end_row();
            }
        });
    }
}

fn inventory_tab(ui: &mut egui::Ui, ch: &mut Character, lib: &Library, st: &mut CharState) {
    let s = derive(ch, lib);
    let problems = requirements::check_with(lib, ch, &s);
    heading(ui, "Add item");
    ui.horizontal_wrapped(|ui| {
        ui.add(crate::ui::theme::line_edit(&mut st.item_filter).hint_text("filter").desired_width(120.0));
        let f = st.item_filter.to_lowercase();
        let items: Vec<(String, String)> = lib.list(Kind::Item).into_iter().filter(|(id, n)| f.is_empty() || n.to_lowercase().contains(&f) || id.contains(&f)).collect();
        entry_combo(ui, "itempick", &mut st.item_pick, &items, "— item —", lib, Kind::Item);
        if st.item_qty == 0 {
            st.item_qty = 1;
        }
        ui.add(egui::DragValue::new(&mut st.item_qty).range(1..=999));
        if ui.button("Add").clicked() && !st.item_pick.is_empty() {
            if let Some(existing) = ch.inventory.iter_mut().find(|i| i.item == st.item_pick && !i.custom) {
                existing.qty += st.item_qty;
            } else {
                ch.inventory.push(InventoryItem { item: st.item_pick.clone(), qty: st.item_qty, ..Default::default() });
            }
        }
        ui.separator();
        ui.add(crate::ui::theme::line_edit(&mut st.custom_item).hint_text("custom item name").desired_width(160.0));
        if ui.button("Add custom").clicked() && !st.custom_item.trim().is_empty() {
            ch.inventory.push(InventoryItem { item: st.custom_item.trim().to_string(), name: st.custom_item.trim().to_string(), qty: 1, custom: true, ..Default::default() });
            st.custom_item.clear();
        }
    });
    heading(ui, "Inventory");
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(format!("Weight {} / {} lb", s.total_weight, s.carrying_capacity)).weak());
        let attuned = dnd_core::attunement::attuned(ch);
        let text = format!("Attuned {attuned} / {}", dnd_core::attunement::LIMIT);
        if attuned > dnd_core::attunement::LIMIT {
            ui.colored_label(crate::ui::theme::BAD, text).on_hover_text("More than the rules allow: a player can't do this, but you can");
        } else {
            ui.label(egui::RichText::new(text).weak());
        }
    });
    let mut remove: Option<usize> = None;
    ui.label(egui::RichText::new("“Hidden” = fog of war for loot: the player app does not see the item at all (its bonuses still apply). DM notes are never sent to players.").weak().small());
    egui::Grid::new("inv").striped(true).num_columns(10).spacing([10.0, 4.0]).show(ui, |ui| {
        ui.label(egui::RichText::new("Item").weak());
        ui.label(egui::RichText::new("Qty").weak());
        ui.label(egui::RichText::new("Equipped").weak());
        ui.label(egui::RichText::new("Attuned").weak());
        ui.label(egui::RichText::new("Curse").weak()).on_hover_text("A cursed item holds on to whoever attunes to it until you remove the curse");
        ui.label(egui::RichText::new("Hidden").weak());
        ui.label(egui::RichText::new("Wt").weak());
        ui.label(egui::RichText::new("Notes").weak());
        ui.label(egui::RichText::new("DM notes").weak());
        ui.label("");
        ui.end_row();
        for (i, inv) in ch.inventory.iter_mut().enumerate() {
            let item = if inv.custom { None } else { lib.item_for(inv) };
            let name = item.as_ref().map(|x| x.name.clone()).unwrap_or_else(|| if inv.name.is_empty() { inv.item.clone() } else { inv.name.clone() });
            ui.horizontal(|ui| {
                let r = ui.label(&name);
                if inv.equipped {
                    flag(ui, &r, reasons(&problems, Area::Item, &inv.item).as_deref());
                }
                if item.is_some() {
                    dnd_mapview::help::entry(ui, lib, Kind::Item, &inv.item);
                }
                // Flame Tongue, Armor +1…: which sword or armor it is
                if let Some(m) = lib.items.get(&inv.item).filter(|m| !inv.custom && !m.base.trim().is_empty()) {
                    let opts = lib.base_options(m);
                    if opts.len() > 1 {
                        let shown = opts.iter().find(|o| o.id == inv.base).map(|o| o.name.clone()).unwrap_or_else(|| "pick which…".into());
                        egui::ComboBox::from_id_salt(("base", i))
                            .selected_text(shown)
                            .height(360.0)
                            .show_ui(ui, |ui| {
                                for o in &opts {
                                    ui.selectable_value(&mut inv.base, o.id.clone(), &o.name);
                                }
                            })
                            .response
                            .on_hover_text("Which weapon or armor this magic item is. Its damage, AC and weight come from it.");
                    }
                }
                // charges or a kit's uses left, a dawn owed, arrows left
                let x = dnd_core::item_use::line_extras(lib, inv);
                if let Some((left, max)) = x.charges {
                    let mut l = left;
                    if ui.add(egui::DragValue::new(&mut l).range(0..=max).suffix(format!("/{max}"))).on_hover_text("Charges (or uses) left in the one in hand").changed() {
                        inv.spent = max - l;
                    }
                    if inv.dawn {
                        ui.label("☀").on_hover_text(format!("A dawn has come: {} charges are owed. The player rolls them on their phone, or set them here.", x.regain));
                    }
                }
                // powers used until a dawn, and what is switched on
                for c in x.casts.iter().filter(|c| c.used) {
                    if ui.small_button(format!("{} used", c.name)).on_hover_text(format!("{}. Press to give it back now.", c.limit)).clicked() {
                        inv.used.remove(&c.spell);
                    }
                }
                if let Some(k) = inv.used.keys().find(|k| k.starts_with("hit:")).cloned() {
                    if ui.small_button(format!("{} used", k.trim_start_matches("hit:"))).on_hover_text("Back at dawn. Press to give it back now.").clicked() {
                        inv.used.remove(&k);
                    }
                }
                if x.switch {
                    ui.checkbox(&mut inv.lit, "on").on_hover_text("Switched on: its flames or its light. The light shows on the map.");
                }
                if let Some(n) = x.ammo {
                    ui.label(egui::RichText::new(format!("{n} left")).weak());
                }
            });
            ui.add(egui::DragValue::new(&mut inv.qty).range(0..=999));
            let equippable = item.as_ref().map(|x| x.weapon.is_some() || x.armor.is_some() || !x.modifiers.is_empty()).unwrap_or(true);
            ui.add_enabled(equippable, egui::Checkbox::new(&mut inv.equipped, ""));
            let attunable = item.as_ref().map(|x| x.requires_attunement).unwrap_or(false);
            let by = item.as_ref().map(|x| x.attuned_by()).unwrap_or_default();
            let r = ui.add_enabled(attunable, egui::Checkbox::new(&mut inv.attuned, ""));
            if r.changed() && inv.attuned && (inv.cursed || item.as_ref().is_some_and(|x| x.is_cursed())) {
                // attuning finds the curse out
                inv.curse_known = true;
            }
            if !by.is_empty() {
                r.on_hover_text(format!("Only {by} can attune to it"));
            }
            curse_cell(ui, inv, item.as_ref().is_some_and(|x| x.is_cursed()));
            ui.checkbox(&mut inv.hidden, "").on_hover_text("Hidden from the player app");
            ui.label(format!("{}", item.as_ref().map(|x| x.weight).unwrap_or(0.0) * inv.qty as f64));
            ui.add(crate::ui::theme::line_edit(&mut inv.notes).desired_width(160.0));
            ui.add(crate::ui::theme::line_edit(&mut inv.dm_notes).desired_width(160.0).hint_text("secret"));
            if ui.button("✖").clicked() {
                remove = Some(i);
            }
            ui.end_row();
        }
    });
    if let Some(i) = remove {
        ch.inventory.remove(i);
    }
    heading(ui, "Coins");
    ui.horizontal_wrapped(|ui| {
        for (l, v) in [("cp", &mut ch.currency.cp), ("sp", &mut ch.currency.sp), ("ep", &mut ch.currency.ep), ("gp", &mut ch.currency.gp), ("pp", &mut ch.currency.pp)] {
            ui.label(l);
            ui.add(egui::DragValue::new(v).range(0..=1_000_000));
        }
    });
}

fn spells_tab(ui: &mut egui::Ui, ch: &mut Character, lib: &Library, st: &mut CharState) {
    let s = derive(ch, lib);
    if s.spellcasting.is_empty() {
        ui.label("No spellcasting class. (Classes or subclasses get a [spellcasting] table in their TOML.)");
    }
    // from the race and features (racial magic, domain spells, picks on the Build tab)
    if !s.spells_granted.is_empty() {
        heading(ui, "Granted spells (always ready, not counted)");
        ui.horizontal_wrapped(|ui| {
            for id in &s.spells_granted {
                let name = lib.spells.get(id).map(|sp| if sp.level == 0 { format!("{} (cantrip)", sp.name) } else { format!("{} (L{})", sp.name, sp.level) }).unwrap_or_else(|| id.clone());
                ui.label(name);
                dnd_mapview::help::entry(ui, lib, Kind::Spell, id);
            }
        });
    }
    // counts over the limit (you may; it just shows in red)
    for p in requirements::check_with(lib, ch, &s).iter().filter(|p| p.area == Area::Spell && p.key.is_empty()) {
        ui.label(egui::RichText::new(&p.message).color(BAD));
    }
    heading(ui, "Spell slots used");
    ui.horizontal_wrapped(|ui| {
        ch.spells.slots_used.resize(9, 0);
        for (i, n) in s.spell_slots.iter().enumerate() {
            if *n == 0 {
                continue;
            }
            ui.label(format!("L{}", i + 1));
            ui.add(egui::DragValue::new(&mut ch.spells.slots_used[i]).range(0..=*n));
            ui.label(egui::RichText::new(format!("/{n}")).weak());
        }
        if let Some((n, l)) = s.pact_slots {
            ui.label(format!("Pact (L{l})"));
            ui.add(egui::DragValue::new(&mut ch.spells.pact_slots_used).range(0..=n));
            ui.label(egui::RichText::new(format!("/{n}")).weak());
        }
        if ui.button("Long rest (reset)").clicked() {
            ch.spells.slots_used = vec![0; 9];
            ch.spells.pact_slots_used = 0;
        }
    });
    heading(ui, "Spell list");
    ui.horizontal_wrapped(|ui| {
        ui.add(crate::ui::theme::line_edit(&mut st.spell_filter).hint_text("filter").desired_width(160.0));
        ui.label(egui::RichText::new(format!("known {} · prepared {}{}", ch.spells.known.len(), ch.spells.prepared.len(), s.spellcasting.iter().filter_map(|c| c.prepared_max).map(|m| format!(" (max {m})")).collect::<String>())).weak());
    });
    let f = st.spell_filter.to_lowercase();
    let mut class_ids: Vec<String> = s.spellcasting.iter().map(|c| c.class.clone()).collect();
    for cl in &ch.classes {
        if let Some(c) = lib.classes.get(&cl.class) {
            if let Some(sc) = &c.spellcasting {
                class_ids.extend(sc.spell_lists.iter().cloned());
            }
        }
    }
    let mut spells: Vec<&Spell> = lib
        .spells
        .values()
        .filter(|sp| class_ids.is_empty() || sp.classes.iter().any(|c| class_ids.contains(c)) || ch.spells.known.contains(&sp.id))
        .filter(|sp| f.is_empty() || sp.name.to_lowercase().contains(&f))
        .collect();
    spells.sort_by(|a, b| a.level.cmp(&b.level).then_with(|| a.name.cmp(&b.name)));
    // where the panel ends: the last column is cut short there instead of running past it
    let right_edge = ui.max_rect().right();
    egui::Grid::new("spells").striped(true).num_columns(6).spacing([10.0, 3.0]).show(ui, |ui| {
        ui.label(egui::RichText::new("Known").weak());
        ui.label(egui::RichText::new("Prep").weak());
        ui.label(egui::RichText::new("Lvl").weak());
        ui.label(egui::RichText::new("Spell").weak());
        ui.label(egui::RichText::new("Time / Range").weak());
        ui.label(egui::RichText::new("Effect").weak());
        ui.end_row();
        for sp in spells {
            let mut known = ch.spells.known.contains(&sp.id);
            if ui.checkbox(&mut known, "").changed() {
                if known {
                    ch.spells.known.push(sp.id.clone());
                } else {
                    ch.spells.known.retain(|k| k != &sp.id);
                    ch.spells.prepared.retain(|k| k != &sp.id);
                }
            }
            let mut prep = ch.spells.prepared.contains(&sp.id);
            if ui.add_enabled(known, egui::Checkbox::new(&mut prep, "")).changed() {
                if prep {
                    ch.spells.prepared.push(sp.id.clone());
                } else {
                    ch.spells.prepared.retain(|k| k != &sp.id);
                }
            }
            ui.label(if sp.level == 0 { "C".to_string() } else { sp.level.to_string() });
            ui.horizontal(|ui| {
                // red: the character can't cast it yet (or at all); outlined if known anyway
                let why = requirements::spell_failure(lib, &s, sp);
                let r = ui.label(if why.is_some() { egui::RichText::new(&sp.name).color(BAD) } else { egui::RichText::new(&sp.name) });
                if ch.spells.known.contains(&sp.id) {
                    flag(ui, &r, why.as_deref());
                } else if let Some(w) = &why {
                    r.on_hover_text(w);
                }
                dnd_mapview::help::entry(ui, lib, Kind::Spell, &sp.id);
            });
            ui.label(format!("{} / {}", sp.casting_time, sp.range));
            let mut eff = String::new();
            if !sp.damage.is_empty() {
                eff.push_str(&format!("{} {}", sp.damage, sp.damage_type));
            }
            if !sp.save.is_empty() {
                eff.push_str(&format!(" {} save", sp.save.to_uppercase()));
            }
            if let Some(a) = &sp.area {
                eff.push_str(&format!(" · {} ft {}", a.size, a.shape));
            }
            if sp.concentration {
                eff.push_str(" · conc.");
            }
            // cut short with … rather than running off the edge of the window
            ui.scope(|ui| {
                ui.set_max_width((right_edge - ui.cursor().left() - 12.0).max(60.0));
                ui.add(egui::Label::new(eff.trim()).truncate()).on_hover_text(eff.trim());
            });
            ui.end_row();
        }
    });
}

/// The proficiencies of their own some weapons need (firearms), from the library.
fn weapon_groups(lib: &dnd_core::Library) -> Vec<String> {
    let set: std::collections::BTreeSet<String> = lib.items.values().filter_map(|i| i.weapon.as_ref()).map(|w| w.proficiency.trim().to_lowercase().replace(' ', "_")).filter(|g| !g.is_empty()).collect();
    set.into_iter().collect()
}

fn modifiers_tab(ui: &mut egui::Ui, ch: &mut Character, weapon_groups: &[String]) {
    heading(ui, "Custom modifiers (DM / house rules / blessings)");
    ui.label(egui::RichText::new("Targets: ability.str, save.wis, save.all, skill.stealth, skill.all, ac, ac.base, hp.max, hp.per_level, initiative, speed, speed.fly, darkvision, attack.melee, attack.ranged, attack.all, damage.melee, damage.ranged, damage.all, spell.attack, spell.dc, passive.perception, proficiency_bonus, proficiency.skill.x / save.x / armor.x / weapon.x / tool.x / language.x, carrying_capacity — or any name of your own.").weak().small());
    ui.label(egui::RichText::new("Values are formulas: 2, -1, level, floor(level/2)+1, str_mod, pb, class.fighter.level, armored, 1d4. Conditions: level >= 5, armored, !shield, dex > str.").weak().small());
    let mut remove: Option<usize> = None;
    egui::Grid::new("mods").striped(true).num_columns(7).spacing([8.0, 4.0]).show(ui, |ui| {
        for h in ["Target", "Op", "Value", "Condition", "Source", "Note", ""] {
            ui.label(egui::RichText::new(h).weak());
        }
        ui.end_row();
        for (i, m) in ch.modifiers.iter_mut().enumerate() {
            ui.add(crate::ui::theme::line_edit(&mut m.target).desired_width(140.0));
            egui::ComboBox::from_id_salt(("op", i)).selected_text(format!("{:?}", m.op).to_lowercase()).width(90.0).show_ui(ui, |ui| {
                for op in [ModOp::Add, ModOp::Set, ModOp::Max, ModOp::Min, ModOp::Mul, ModOp::Grant, ModOp::Expertise, ModOp::Advantage, ModOp::Disadvantage, ModOp::Note] {
                    ui.selectable_value(&mut m.op, op, format!("{op:?}").to_lowercase());
                }
            });
            ui.add(crate::ui::theme::line_edit(&mut m.value).desired_width(110.0));
            ui.add(crate::ui::theme::line_edit(&mut m.condition).desired_width(120.0));
            ui.add(crate::ui::theme::line_edit(&mut m.source).desired_width(120.0));
            ui.add(crate::ui::theme::line_edit(&mut m.note).desired_width(140.0));
            if ui.button("✖").clicked() {
                remove = Some(i);
            }
            ui.end_row();
        }
    });
    if let Some(i) = remove {
        ch.modifiers.remove(i);
    }
    ui.horizontal_wrapped(|ui| {
        if ui.button("➕ Add modifier").clicked() {
            ch.modifiers.push(Modifier { target: "ac".into(), op: ModOp::Add, value: "1".into(), source: "DM".into(), ..Default::default() });
        }
        // weapons that need a proficiency of their own (firearms): the DM decides who has it
        for group in weapon_groups {
            let target = format!("proficiency.weapon.{group}");
            if !ch.modifiers.iter().any(|m| m.target == target) && ui.button(format!("➕ Proficiency with {}", group.replace('_', " "))).on_hover_text("These weapons need a proficiency of their own: martial weapons doesn't cover them").clicked() {
                ch.modifiers.push(Modifier { target, op: ModOp::Grant, value: "1".into(), source: "DM".into(), ..Default::default() });
            }
        }
    });
    ui.add_space(6.0);
    ui.label(egui::RichText::new("Custom fields (anything else to track)").strong());
    let mut remove_key: Option<String> = None;
    let keys: Vec<String> = ch.custom.keys().cloned().collect();
    for k in keys {
        ui.horizontal(|ui| {
            ui.label(&k);
            if let Some(v) = ch.custom.get_mut(&k) {
                ui.text_edit_singleline(v);
            }
            if ui.button("✖").clicked() {
                remove_key = Some(k.clone());
            }
        });
    }
    if let Some(k) = remove_key {
        ch.custom.remove(&k);
    }
    if ui.button("➕ Add field").clicked() {
        let n = ch.custom.len() + 1;
        ch.custom.insert(format!("field_{n}"), String::new());
    }
}

fn notes_tab(ui: &mut egui::Ui, ch: &mut Character, lib: &Library, campaign_scenes: &dnd_core::scenes::DeathScenes) {
    heading(ui, "Conditions");
    // columns that line up, as many as fit
    let col = 150.0;
    let per_row = ((ui.available_width() / col).floor() as usize).clamp(1, 6);
    egui::Grid::new("conditions").num_columns(per_row).min_col_width(col - 8.0).spacing([8.0, 4.0]).show(ui, |ui| {
        for (i, c) in lib.rules.conditions.iter().enumerate() {
            let mut on = ch.conditions.contains(c);
            if ui.checkbox(&mut on, c).on_hover_text(dnd_core::rule_book::condition_hint(lib, c)).changed() {
                if on {
                    ch.conditions.push(c.clone());
                } else {
                    ch.conditions.retain(|x| x != c);
                }
            }
            if (i + 1) % per_row == 0 {
                ui.end_row();
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.label("Exhaustion");
        dnd_mapview::help::term(ui, "exhaustion");
        ui.add(egui::DragValue::new(&mut ch.exhaustion).range(0..=6));
    });
    heading(ui, "Hit dice spent");
    ui.horizontal_wrapped(|ui| {
        let s = derive(ch, lib);
        for (d, n) in &s.hit_dice {
            let used = ch.hp.hit_dice_used.entry(d.clone()).or_insert(0);
            ui.label(d);
            ui.add(egui::DragValue::new(used).range(0..=*n));
            ui.label(egui::RichText::new(format!("/{n}")).weak());
        }
        // the dead don't rest; bringing them back is a separate, deliberate call
        let dead = ch.is_dead();
        let rest = ui.add_enabled(!dead, egui::Button::new("Long rest"));
        if dead {
            crate::ui::red_outline(ui, rest.rect);
            rest.clone().on_disabled_hover_text(egui::RichText::new("Dead: resting won't bring them back. Use \"Bring back to life\" if magic (revivify, raise dead) or your story revives them.").color(BAD));
            if ui.button(egui::RichText::new("Bring back to life (1 HP)").color(BAD)).on_hover_text("DM override: back at 1 hit point, death saves cleared").clicked() {
                dnd_core::play::revive(ch, 1);
            }
        }
        if rest.clicked() {
            ch.hp.hit_dice_used.clear();
            ch.spells.slots_used = vec![0; 9];
            ch.spells.pact_slots_used = 0;
            ch.hp.current = s.hp_max;
            ch.hp.temp = 0;
            ch.death_saves = DeathSaves::default();
        }
    });
    heading(ui, "Roleplay");
    ui.label("Appearance");
    ui.add(egui::TextEdit::multiline(&mut ch.appearance).desired_rows(2).desired_width(f32::INFINITY));
    // each field can pull ideas from the background's suggestion tables
    let tables: Vec<SuggestionTable> = lib.backgrounds.get(&ch.background).map(|b| b.suggestions.clone()).unwrap_or_default();
    for (label, key, rows) in [("Personality", "personality", 2), ("Ideals", "ideals", 2), ("Bonds", "bonds", 2), ("Flaws", "flaws", 2), ("Backstory", "backstory", 6)] {
        ui.horizontal(|ui| {
            ui.label(label);
            dnd_mapview::help::term(ui, key);
            for t in tables.iter().filter(|t| t.fills == key && !dnd_core::builder::kept_apart(&t.fills)) {
                ui.menu_button(format!("{} ideas...", t.name), |ui| {
                    ui.set_max_width(420.0);
                    // one idea per list: another replaces it; type your own in the box below
                    for o in &t.options {
                        let on = dnd_core::builder::has_suggestion(ch, key, o);
                        if ui.selectable_label(on, o).clicked() {
                            dnd_core::builder::pick_suggestion(ch, key, &t.options, &[], o);
                            ui.close_menu();
                        }
                    }
                });
            }
        });
        if let Some(v) = dnd_core::builder::suggestion_field(ch, key) {
            ui.add(egui::TextEdit::multiline(v).desired_rows(rows).desired_width(f32::INFINITY));
        }
    }
    // picks from the background's own lists (a criminal's specialty), kept apart from the backstory
    let apart: Vec<&SuggestionTable> = tables.iter().filter(|t| dnd_core::builder::kept_apart(&t.fills)).collect();
    if !apart.is_empty() {
        ui.label("Background details");
        for t in apart {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(&t.name).weak());
                ui.menu_button("ideas...", |ui| {
                    ui.set_max_width(420.0);
                    for o in &t.options {
                        let on = ch.background_picks.get(&t.name) == Some(o);
                        if ui.selectable_label(on, o).clicked() {
                            ch.background_picks.insert(t.name.clone(), o.clone());
                            ui.close_menu();
                        }
                    }
                });
                let mut v = ch.background_picks.get(&t.name).cloned().unwrap_or_default();
                if ui.add(crate::ui::theme::line_edit(&mut v).desired_width(f32::INFINITY)).changed() {
                    if v.trim().is_empty() {
                        ch.background_picks.remove(&t.name);
                    } else {
                        ch.background_picks.insert(t.name.clone(), v);
                    }
                }
            });
        }
    }
    ui.label(egui::RichText::new("DM notes (never sent to the player app)").color(crate::ui::theme::ORANGE));
    ui.add(egui::TextEdit::multiline(&mut ch.dm_notes).desired_rows(4).desired_width(f32::INFINITY));

    if !ch.consequences.is_empty() {
        heading(ui, "Price of a 2nd chance");
        ui.label(crate::ui::theme::muted("On the character's sheet, where the player reads it.").small());
        let mut gone = None;
        for (i, c) in ch.consequences.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                if ui.button("✖").on_hover_text("Take it off the sheet").clicked() {
                    gone = Some(i);
                }
                ui.add(egui::TextEdit::multiline(c).id_salt(("consequence", i)).desired_rows(1).desired_width(f32::INFINITY));
            });
        }
        if let Some(i) = gone {
            ch.consequences.remove(i);
        }
    }

    heading(ui, "Death scenes");
    ui.label(crate::ui::theme::muted("What this character's player alone reads when a death save goes that way. A natural 1 is two failures: it sends the scene for the count it reaches.").small());
    crate::ui::death::scene_boxes(ui, &mut ch.death_scenes, Some(campaign_scenes));
}

/// The entries and events the player made, and what they wrote on those the
/// DM shared, to read. They stay with the character.
fn journal_view(ui: &mut egui::Ui, ch: &Character, info: &dnd_core::journal::JournalInfo, open: &mut Option<String>) {
    use crate::ui::setting::{linked_text, type_label, LinkClick};
    use dnd_core::setting::Visibility;
    if ch.journal.is_empty() && info.given.is_empty() {
        return;
    }
    let s = dnd_core::journal::as_setting(&ch.notes, &ch.journal, info);
    let names = s.link_names();
    let to = open.take();
    let mut clicked = None;
    heading(ui, "Entries");
    for e in s.entities.iter().filter(|e| e.id != dnd_core::journal::NOTES) {
        let from_dm = e.visibility == Visibility::Lore;
        let title = format!("{} · {}{}", e.name, type_label(&e.kind), if from_dm { " · shared by you" } else { "" });
        let r = egui::CollapsingHeader::new(title).id_salt(("note", &e.id)).default_open(!e.dm_notes.trim().is_empty()).open((to.as_ref() == Some(&e.id)).then_some(true)).show(ui, |ui| {
            if e.dm_notes.trim().is_empty() {
                ui.label(crate::ui::theme::muted(if from_dm { "They wrote nothing on it." } else { "Nothing written." }));
            }
            clicked = clicked.take().or(linked_text(ui, &s.pieces(&e.dm_notes), &s.calendar, &names));
        });
        if to.as_ref() == Some(&e.id) {
            r.header_response.scroll_to_me(Some(egui::Align::Center));
        }
    }
    if !s.timeline.is_empty() {
        heading(ui, "Their timeline");
        let mut events: Vec<_> = s.timeline.iter().collect();
        events.sort_by_key(|e| s.calendar.ordinal(&e.date));
        for e in events {
            ui.horizontal_wrapped(|ui| {
                ui.label(crate::ui::theme::accent(s.calendar.format(&e.date)));
                ui.label(egui::RichText::new(dnd_core::wikilinks::plain(&e.title)).strong());
            });
            if !e.description.trim().is_empty() {
                clicked = clicked.take().or(linked_text(ui, &s.pieces(&e.description), &s.calendar, &names));
            }
        }
    }
    if let Some(LinkClick::Entry(id)) = clicked {
        *open = Some(id);
    }
}

/// The campaign notes the player keeps on their phone (the Notes page of the
/// player app). They come in as the player writes them; the DM reads them
/// here and leaves them alone, so nothing the player writes is overwritten.
/// A character without a player (one the DM runs) has notes the DM writes.
fn player_notes_tab(ui: &mut egui::Ui, ch: &mut Character, info: &dnd_core::journal::JournalInfo, open: &mut Option<String>) {
    if ch.player.trim().is_empty() {
        heading(ui, "Notes");
        ui.label(egui::RichText::new("No player has this character; these notes are yours. A player who takes it over sees them on their Notes page.").weak());
        ui.add(egui::TextEdit::multiline(&mut ch.notes).desired_rows(16).desired_width(f32::INFINITY));
        return;
    }
    heading(ui, &format!("{}'s campaign notes", ch.player.trim()));
    let words = ch.notes.split_whitespace().count();
    ui.label(egui::RichText::new(format!("Written by the player in the player app, and updated as they write ({words} words). Read only here; your own notes are under Notes & State.")).weak());
    ui.add_space(6.0);
    egui::Frame::group(ui.style()).inner_margin(10.0).show(ui, |ui| {
        ui.set_width(ui.available_width());
        if ch.notes.trim().is_empty() {
            ui.label(egui::RichText::new("Nothing written yet.").weak().italics());
        } else if ch.notes.contains("[[") {
            let s = dnd_core::journal::as_setting(&ch.notes, &ch.journal, info);
            if let Some(crate::ui::setting::LinkClick::Entry(id)) = crate::ui::setting::linked_text(ui, &s.pieces(&ch.notes), &s.calendar, &s.link_names()) {
                *open = Some(id);
            }
        } else {
            // selectable, so the DM can copy a line out
            ui.add(egui::Label::new(egui::RichText::new(&ch.notes).size(15.0)).selectable(true).wrap());
        }
    });
}

/// The DM's say over a carried item's curse: ☠ when cursed, and a menu to
/// curse it by hand, tell the player, or remove the curse (which ends the
/// attunement; the item stays cursed for whoever attunes to it next).
fn curse_cell(ui: &mut egui::Ui, inv: &mut InventoryItem, item_cursed: bool) {
    let cursed = item_cursed || inv.cursed;
    let label = match (cursed, inv.attuned) {
        (true, true) => egui::RichText::new("☠ cursing").color(crate::ui::theme::BAD),
        (true, false) => egui::RichText::new("☠").color(crate::ui::theme::BAD),
        _ => egui::RichText::new("—").weak(),
    };
    ui.menu_button(label, |ui| {
        if item_cursed {
            ui.label(egui::RichText::new("This item is cursed (its description says how).").weak());
        } else {
            ui.checkbox(&mut inv.cursed, "Cursed").on_hover_text("Curse this one by hand: say how in the DM notes");
        }
        if cursed {
            ui.checkbox(&mut inv.curse_known, "The player knows").on_hover_text("Off: their app leaves the curse out of the item's description until they attune to it");
            if inv.attuned && ui.button("Remove curse").on_hover_text("As remove curse does: the attunement ends and they can let it go").clicked() {
                inv.attuned = false;
                ui.close_menu();
            }
        }
    });
}
