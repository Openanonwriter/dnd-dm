//! The character sheet, tab by tab.

use crate::app::{PlayerApp, Screen, Tab};
use crate::client::Cmd;
use crate::theme::{self, section, tile};
use crate::ui::{bonus, portrait_card};
use dnd_core::{Character, Sheet};

pub fn show(app: &mut PlayerApp, ctx: &egui::Context) {
    let (inset_top, inset_bottom) = crate::system_insets(ctx);
    // ---- header: who you are, hit points and armor class on every tab
    let down = app.character.as_ref().map(|c| c.hp.current <= 0 && !c.is_dead()).unwrap_or(false);
    // Without the DM's server the sheet is something to read, nothing more:
    // no rolls, no hit point changes, no conditions, no spending of anything.
    let offline = !app.online;
    if offline {
        app.ui_state.hp_open = false;
    } else if down {
        // the death save button lives in the hit point panel
        app.ui_state.hp_open = true;
    }
    egui::TopBottomPanel::top("sheet_top").frame(egui::Frame::new().fill(theme::BG).inner_margin(egui::Margin { left: 12, right: 12, top: 8 + inset_top as i8, bottom: 8 })).show(ctx, |ui| {
        let (name, sub) = match &app.sheet {
            Some(s) => (s.name.clone(), format!("{} · {} · L{}", s.species, s.class_line, s.level)),
            None => (app.config.character_id.clone(), "loading…".into()),
        };
        let vitals = match (&app.sheet, &app.character) {
            (Some(s), Some(c)) => Some((c.hp.current, s.hp_max, c.hp.temp, s.ac)),
            _ => None,
        };
        ui.horizontal(|ui| {
            // back to the main page (browse, your characters, your games)
            if ui.button("‹").on_hover_text("Main menu").clicked() {
                app.go_home();
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if let Some((hp, max, temp, ac)) = vitals {
                    if vitals_button(ui, hp, max, temp, ac, app.ui_state.hp_open).clicked() && !down && !offline {
                        app.ui_state.hp_open = !app.ui_state.hp_open;
                    }
                }
                // no connection dot or spinner here: they crowded the name (being
                // offline shows as the banner under this row)
                if app.last_edit.is_some() {
                    ui.label(theme::accent("⏺").small());
                }
                // the name takes what is left and is cut short rather than pushing the numbers off
                ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    // tap the name for the list of this player's characters
                    let n = app.my_characters().len();
                    let shown = if n > 1 { format!("{name} ▼") } else { name.to_string() };
                    if ui.add(egui::Label::new(egui::RichText::new(shown).strong().size(20.0).color(theme::ORANGE)).truncate().sense(egui::Sense::click())).clicked() {
                        app.show_my_characters();
                    }
                    // "Saved to DM", "Connected to ..." show here for a moment, in the line
                    // under the name; the race, class and level are on the Sheet tab
                    let note = (!app.status_error && !app.status.is_empty() && app.status_at.elapsed().as_secs() < 3).then(|| app.status.clone());
                    if let Some(n) = note {
                        ui.add(egui::Label::new(egui::RichText::new(n).small().color(theme::GOOD)).truncate());
                        ui.ctx().request_repaint_after(std::time::Duration::from_secs(1));
                    } else if app.sheet.is_none() {
                        ui.add(egui::Label::new(theme::muted(sub).small()).truncate());
                    }
                });
            });
        });
        // the hit point panel belongs to the tab it was opened on
        if app.ui_state.hp_open && !down && app.ui_state.hp_open_on != Some(app.tab) {
            if app.ui_state.hp_open_on.is_some() {
                app.ui_state.hp_open = false;
            }
            app.ui_state.hp_open_on = if app.ui_state.hp_open { Some(app.tab) } else { None };
        }
        if !app.ui_state.hp_open {
            app.ui_state.hp_open_on = None;
        }
        // whose turn it is: one place, on every tab but the map (which has its own bar)
        let fight = app.encounter.as_ref().filter(|e| e.active).map(|e| (e.round, e.combatants.iter().find(|c| c.is_current).map(|c| c.name.clone()).unwrap_or_default()));
        if offline {
            egui::Frame::new().fill(theme::CARD).stroke(egui::Stroke::new(1.0_f32, theme::BAD)).corner_radius(theme::R_CTRL).inner_margin(egui::Margin::symmetric(10, 6)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_min_height(40.0);
                ui.label(egui::RichText::new("Not connected to the DM").color(theme::BAD));
                ui.label(theme::muted("This is the copy of your sheet kept on this device. Tap to roll: the dice are rolled here and not sent to the DM. Changes come back when the DM's server does.").small());
            });
        } else if app.my_turn() && app.tab != Tab::Party {
            egui::Frame::new().fill(theme::ORANGE_FAINT).stroke(egui::Stroke::new(1.0_f32, theme::ORANGE)).corner_radius(theme::R_CTRL).inner_margin(egui::Margin::symmetric(10, 6)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Your turn").strong().size(18.0).color(theme::ORANGE));
                    dnd_mapview::help::term(ui, "turn");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add(theme::primary("End turn")).clicked() {
                            app.act(Cmd::Do { action: "end_turn".into(), arg: String::new() });
                        }
                    });
                });
            });
        } else if let Some(b) = crate::ui::calls::on_turn(app).filter(|_| app.tab != Tab::Party) {
            egui::Frame::new().fill(theme::ORANGE_FAINT).stroke(egui::Stroke::new(1.0_f32, theme::ORANGE)).corner_radius(theme::R_CTRL).inner_margin(egui::Margin::symmetric(10, 6)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_min_height(40.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new(format!("{}'s turn", b.name)).strong().size(18.0).color(theme::ORANGE));
                    if app.tab != Tab::Combat && ui.button("Its actions").clicked() {
                        app.tab = Tab::Combat;
                    }
                });
            });
        } else if let Some((round, who)) = fight.filter(|_| !app.my_turn()) {
            // the same height as the "Your turn" banner, so the page does not jump when turns change
            egui::Frame::new().fill(theme::CARD).stroke(egui::Stroke::new(1.0_f32, theme::LINE)).corner_radius(theme::R_CTRL).inner_margin(egui::Margin::symmetric(10, 6)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_min_height(40.0);
                ui.horizontal_centered(|ui| {
                    ui.label(theme::muted(if who.is_empty() { format!("Round {round}") } else { format!("Round {round} · {who}'s turn") }));
                });
            });
        }
        crate::ui::level::banner(app, ui);
        if app.ui_state.hp_open {
            hp_block(app, ui);
        }
    });

    // ---- bottom bar: at most six places, the rest behind "More"
    egui::TopBottomPanel::bottom("tabs").frame(egui::Frame::new().fill(theme::BG).inner_margin(egui::Margin { left: 4, right: 4, top: 4, bottom: 4 + inset_bottom as i8 })).show(ctx, |ui| {
        let caster = app.sheet.as_ref().map(|s| !s.spellcasting.is_empty() || !s.spells_granted.is_empty()).unwrap_or(true);
        let mut nav: Vec<(Tab, &str, &str)> = vec![(Tab::Stats, Tab::Stats.icon(), Tab::Stats.label()), (Tab::Combat, Tab::Combat.icon(), "Combat")];
        if caster {
            nav.push((Tab::Spells, Tab::Spells.icon(), "Spells"));
        }
        nav.push((Tab::Items, Tab::Items.icon(), "Items"));
        nav.push((Tab::Persona, Tab::Persona.icon(), "Persona"));
        nav.push((Tab::Settings, "☰", "More"));
        let w = ui.available_width() / nav.len() as f32;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for (t, icon, label) in nav {
                let more = t == Tab::Settings;
                let sel = if more { app.tab.in_more() } else { app.tab == t };
                let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 56.0), egui::Sense::click());
                if ui.is_rect_visible(rect) {
                    let col = if sel { theme::ORANGE } else { theme::MUTED };
                    if sel {
                        ui.painter().rect_filled(rect.shrink2(egui::vec2(3.0, 1.0)), theme::R_CTRL, theme::ORANGE_FAINT);
                    }
                    // a two-line label ("Character / Sheet") sits a little higher and smaller
                    let two = label.contains('\n');
                    let (icon_y, label_y, size) = if two { (-13.0, 13.0, 11.0) } else { (-9.0, 15.0, 13.0) };
                    ui.painter().text(rect.center() + egui::vec2(0.0, icon_y), egui::Align2::CENTER_CENTER, icon, egui::FontId::proportional(21.0), col);
                    let galley = ui.painter().layout(label.to_string(), egui::FontId::proportional(size), col, f32::INFINITY);
                    let at = rect.center() + egui::vec2(0.0, label_y) - galley.size() / 2.0;
                    // each line centred on the tab
                    let mut job = (*galley.job).clone();
                    job.halign = egui::Align::Center;
                    let galley = ui.painter().layout_job(job);
                    ui.painter().galley(egui::pos2(rect.center().x, at.y), galley, col);
                    // something new to read under "More"
                    if more && app.ui_state.messages.unread() > 0 {
                        ui.painter().circle_filled(rect.center() + egui::vec2(13.0, -17.0), 5.0, theme::BAD);
                    }
                }
                if resp.clicked() {
                    app.tab = if more { app.ui_state.more_tab.unwrap_or(Tab::Dice) } else { t };
                }
            }
        });
    });

    // scrolling tabs put their scroll bar on the screen edge, so they keep the right margin inside the scroll area
    let scrolls = app.sheet.is_some() && app.character.is_some() && app.tab != Tab::Party;
    let margin = egui::Margin { left: 12, right: if scrolls { 0 } else { 12 }, top: 12, bottom: 12 };
    egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::PANEL).inner_margin(margin)).show(ctx, |ui| {
        if app.sheet.is_none() || app.character.is_none() {
            ui.vertical_centered(|ui| {
                ui.add_space(40.0);
                ui.spinner();
                ui.label(theme::muted("Fetching your sheet from the DM…"));
                if app.can_choose() && ui.button("Pick a different character").clicked() {
                    app.screen = Screen::Pick;
                }
                if ui.button("‹ Main menu").clicked() {
                    app.go_home();
                }
            });
            return;
        }
        if app.tab.in_more() {
            app.ui_state.more_tab = Some(app.tab);
            let pages = [Tab::Dice, Tab::Party, Tab::Notes, Tab::Messages, Tab::Settings];
            let at = pages.iter().position(|t| *t == app.tab).unwrap_or(0);
            ui.horizontal(|ui| {
                // a scrolling page has no right margin of its own (see above); the map does
                ui.set_width(ui.available_width() - if scrolls { 12.0 } else { 0.0 });
                let unread = app.ui_state.messages.unread();
                let messages = if unread > 0 { format!("✉ {unread}") } else { "✉".to_string() };
                if let Some(i) = theme::segmented(ui, &["Dice", "Map", "Notes", &messages, "Settings"], at) {
                    app.tab = pages[i];
                }
            });
            ui.add_space(2.0);
        }
        crate::ui::asks::reminder(app, ui);
        crate::ui::messages::reminder(app, ui);
        if app.tab == Tab::Party {
            if offline {
                ui.add_space(30.0);
                ui.vertical_centered(|ui| ui.label(theme::muted("The map comes from the DM's server. It is back when you are connected.")));
                return;
            }
            // the map pans and zooms by itself, so it does not sit in a scroll area
            crate::ui::map::show(app, ui);
            return;
        }
        // DND_PLAYER_SCROLL=<points> starts scrolled down (screenshots)
        let mut area = egui::ScrollArea::vertical().auto_shrink([false, false]);
        if let Some(y) = std::env::var("DND_PLAYER_SCROLL").ok().and_then(|v| v.parse::<f32>().ok()) {
            area = area.vertical_scroll_offset(y);
        }
        // DND_PLAYER_SCROLL=<points> starts scrolled down (screenshots)
        let area = match std::env::var("DND_PLAYER_SCROLL").ok().and_then(|v| v.parse::<f32>().ok()) {
            Some(y) => area.vertical_scroll_offset(y),
            None => area,
        };
        theme::page_scroll(ui, area, 12, |ui| {
            // offline: everything on the page can be read and scrolled, nothing can be pressed
            // but the dice. Settings stay usable (switch game, text size); the Features page
            // handles its own text boxes; Stats and Dice only roll; Combat locks all but its rolls.
            if offline && !matches!(app.tab, Tab::Settings | Tab::Persona | Tab::Notes | Tab::Stats | Tab::Dice | Tab::Combat) {
                ui.disable();
            }
            match app.tab {
            Tab::Stats => stats_tab(app, ui),
            Tab::Combat => combat_tab(app, ui),
            Tab::Spells => crate::ui::spells::tab(app, ui),
            Tab::Items => items_tab(app, ui),
            Tab::Notes => crate::ui::notes::tab(app, ui),
            Tab::Messages => crate::ui::messages::tab(app, ui),
            Tab::Persona => persona_tab(app, ui),
            Tab::Party => {}
            Tab::Dice => dice_tab(app, ui),
            Tab::Settings => settings_tab(app, ui),
            }
        });
    });

    // what the dice just said: a card floating above the bottom bar, so nothing
    // on the page moves under the player's finger when it comes and goes
    if app.ui_state.result.as_ref().map(|r| r.3.elapsed().as_secs() >= 8).unwrap_or(false) {
        app.ui_state.result = None;
    }
    // short messages ("Connected to ...", "it is not your turn") use the same card when no roll is showing
    // only refusals float ("it is not your turn"); everything else is in the header
    // (not while offline: the strip under the name already says so, and each failed reconnect would pop up again)
    let message = if !offline && app.ui_state.result.is_none() && app.status_error && !app.status.is_empty() && app.status_at.elapsed().as_secs() < 8 {
        Some((0, Some(false), app.status.clone(), app.status_at))
    } else {
        None
    };
    let is_message = message.is_some();
    if let Some((total, hit, text, _)) = app.ui_state.result.clone().or(message) {
        let hit = if is_message { None } else { hit };
        let edge = if is_message && app.status_error { theme::BAD } else if is_message { theme::GOOD } else { match hit {
            Some(true) => theme::GOOD,
            Some(false) => theme::BAD,
            None => theme::ORANGE,
        } };
        let width = ctx.screen_rect().width() - 24.0;
        let area = egui::Area::new(egui::Id::new(if is_message { "message" } else { "roll_result" })).order(egui::Order::Foreground).anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -(72.0 + inset_bottom))).show(ctx, |ui| {
            if is_message {
                // a short message: a small pill, just wide enough for its words
                egui::Frame::new().fill(theme::CARD_HI).stroke(egui::Stroke::new(1.0_f32, edge)).corner_radius(theme::R_CTRL).inner_margin(egui::Margin::symmetric(14, 9)).show(ui, |ui| {
                    ui.set_max_width(width - 28.0);
                    ui.add(egui::Label::new(egui::RichText::new(text).size(14.0).color(edge)).wrap());
                });
            } else {
                egui::Frame::new().fill(theme::CARD_HI).stroke(egui::Stroke::new(2.0_f32, edge)).corner_radius(theme::R_CARD).inner_margin(egui::Margin::symmetric(14, 12)).show(ui, |ui| {
                    ui.set_width(width - 28.0);
                    ui.horizontal(|ui| {
                        let big = match hit {
                            Some(true) => "HIT".to_string(),
                            Some(false) => "MISS".to_string(),
                            None => total.to_string(),
                        };
                        if hit.is_some() || total != 0 {
                            ui.label(egui::RichText::new(big).size(28.0).color(edge));
                        }
                        ui.add(egui::Label::new(egui::RichText::new(text).size(14.0)).wrap());
                    });
                });
            }
        });
        if area.response.interact(egui::Sense::click()).clicked() {
            app.ui_state.result = None;
            app.status.clear();
        }
        ctx.request_repaint_after(std::time::Duration::from_secs(1));
    }
}

fn sheet(app: &PlayerApp) -> Sheet {
    app.sheet.clone().unwrap()
}

fn tiles_row(ui: &mut egui::Ui, items: &[(&str, String, String)]) {
    let n = items.len().max(1) as f32;
    // item spacing between tiles plus 1 px stroke on each side of every tile
    let w = ((ui.available_width() - ui.spacing().item_spacing.x * (n - 1.0)) / n).floor().max(60.0);
    ui.horizontal(|ui| {
        for (l, v, s) in items {
            tile(ui, w, l, v, s);
        }
    });
}

// ------------------------------------------------------------------ Stats

/// One outlined panel of side-by-side numbers (label, value, small line,
/// glossary key), split by thin lines. Returns the column tapped.
fn stat_strip(ui: &mut egui::Ui, items: &[(&str, String, &str, &str)]) -> Option<usize> {
    let n = items.len().max(1);
    let mut tapped = None;
    let frame = egui::Frame::new().fill(theme::CARD).stroke(egui::Stroke::new(1.0_f32, theme::ORANGE_DIM)).corner_radius(theme::R_CARD).inner_margin(egui::Margin::symmetric(4, 12));
    frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        let col = (ui.available_width() / n as f32).floor();
        // every column starts at the top, whatever its height
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Min), |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for (i, (label, value, sub, key)) in items.iter().enumerate() {
                let r = ui
                    .allocate_ui_with_layout(egui::vec2(col, 0.0), egui::Layout::top_down(egui::Align::Center), |ui| {
                        ui.set_width(col);
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.label(egui::RichText::new(label.to_uppercase()).color(theme::MUTED).size(10.5).extra_letter_spacing(0.4));
                        ui.label(egui::RichText::new(value).color(theme::TEXT).size(28.0).strong());
                        ui.label(egui::RichText::new(if sub.is_empty() { " " } else { sub }).color(theme::MUTED).size(11.0));
                    })
                    .response;
                if r.interact(egui::Sense::click()).clicked() {
                    tapped = Some(i);
                }
                dnd_mapview::help::term_in_corner(ui, r.rect.translate(egui::vec2(0.0, -6.0)), key);
                // a thin line between columns
                if i + 1 < n {
                    let x = r.rect.right();
                    ui.painter().vline(x, r.rect.y_range().shrink(4.0), egui::Stroke::new(1.0_f32, theme::LINE));
                }
            }
        });
    });
    tapped
}

fn stats_tab(app: &mut PlayerApp, ui: &mut egui::Ui) {
    let s = sheet(app);
    for w in &s.warnings {
        ui.colored_label(theme::ORANGE, format!("⚠ {w}"));
    }
    // who the character is, in full (the header only has room for the name)
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.add(egui::Label::new(egui::RichText::new(format!("{} · {}", s.species, s.class_line)).size(16.0)).wrap());
        let mut more = vec![format!("Level {}", s.level)];
        if !s.background.is_empty() {
            more.push(s.background.clone());
        }
        if !s.alignment.is_empty() {
            more.push(s.alignment.clone());
        }
        ui.add(egui::Label::new(theme::muted(more.join(" · "))).wrap());
    });
    // the numbers a fight needs, apart from the abilities
    section(ui, "Combat stats");
    let combat = [
        ("Armor", s.ac.to_string(), "class", "armor_class"),
        ("Initiative", bonus(s.initiative), "tap to roll", "initiative"),
        ("Speed", s.speed.to_string(), "ft", "speed"),
        ("Prof", bonus(s.proficiency_bonus), "bonus", "proficiency_bonus"),
    ];
    if stat_strip(ui, &combat) == Some(1) {
        app.roll_for(&format!("1d20 {}", signed(s.initiative)), "Initiative", "initiative");
    }

    // tap a score to roll a check with it
    section(ui, "Abilities");
    let ab: Vec<(String, i32, i32)> = s.abilities.iter().map(|(k, v)| (k.to_string(), dnd_core::ability_mod(v), v)).collect();
    for row in ab.chunks(3) {
        let n = row.len() as f32;
        let w = ((ui.available_width() - ui.spacing().item_spacing.x * (n - 1.0)) / n).floor().max(60.0);
        ui.horizontal(|ui| {
            for (k, m, v) in row {
                // short names, as on the saving throws (the ⓘ explains each)
                if tile(ui, w, &k.to_uppercase(), &bonus(*m), &v.to_string()).clicked() {
                    app.roll_for(&format!("1d20 {}", signed(*m)), &format!("{} check", dnd_core::sheet::ability_name(k)), &format!("check:{k}"));
                }
            }
        });
    }
    ui.label(theme::muted("Tap an ability, a save or a skill to roll it.").small());

    let s = sheet(app);
    section(ui, "Saving throws");
    // one button per save: the number is the roll
    let saves: Vec<_> = s.saves.clone();
    for row in saves.chunks(3) {
        ui.horizontal(|ui| {
            let w = ((ui.available_width() - ui.spacing().item_spacing.x * 2.0) / 3.0).floor();
            for sv in row {
                let mark = if sv.proficient { "⏺ " } else { "" };
                let text = egui::RichText::new(format!("{mark}{}  {}", &sv.name[..3].to_uppercase(), bonus(sv.bonus))).color(if sv.proficient { theme::ORANGE } else { theme::TEXT });
                let mut r = ui.add_sized([w, theme::H_CTRL], egui::Button::new(text));
                if !sv.notes.is_empty() {
                    r = r.on_hover_text(sv.notes.join("; "));
                }
                if r.clicked() {
                    let dice = if sv.dice.is_empty() { String::new() } else if let Some(d) = sv.dice.strip_prefix('-') { format!(" - {}", d.trim()) } else { format!(" + {}", sv.dice) };
                    app.roll_for(&format!("1d20 {}{dice}", signed(sv.bonus)), &format!("{} save", sv.name), &format!("save:{}", sv.key));
                }
            }
        });
    }

    section(ui, "Skills");
    let skills: Vec<_> = s.skills.clone();
    for sk in skills {
        ui.horizontal(|ui| {
            let room = theme::Room::new(ui, ("skill", &sk.key));
            let mut tapped = false;
            ui.horizontal_wrapped(|ui| {
                room.limit(ui);
                ui.label(if sk.expertise { theme::accent("★") } else if sk.proficient { theme::accent("⏺") } else { theme::muted("○") });
                tapped = ui.add(egui::Label::new(format!("{}  {}", sk.name, theme_dim(&sk.ability))).sense(egui::Sense::click())).clicked();
                dnd_mapview::help::term(ui, &sk.key);
                if !sk.notes.is_empty() {
                    ui.label(theme::muted(sk.notes.join("; ")).small());
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add(egui::Button::new(egui::RichText::new(bonus(sk.bonus)).strong()).min_size(egui::vec2(56.0, theme::H_CTRL))).clicked() || tapped {
                    app.roll_for(&format!("1d20 {}", signed(sk.bonus)), &sk.name, &format!("skill:{}", sk.key));
                }
                room.note(ui);
            });
        });
    }
    ui.horizontal_wrapped(|ui| {
        ui.label(theme::muted(format!("Passive Perception {} · Investigation {} · Insight {}", s.passive_perception, s.passive_investigation, s.passive_insight)).small());
        dnd_mapview::help::term(ui, "passive_perception");
    });

    section(ui, "Proficiencies & languages");
    let words = |v: &[String]| v.iter().map(|x| x.replace('_', " ")).collect::<Vec<_>>().join(", ");
    ui.label(format!("Armor: {}", words(&s.proficiencies.armor)));
    ui.label(format!("Weapons: {}", words(&s.proficiencies.weapons)));
    ui.label(format!("Tools: {}", words(&s.proficiencies.tools)));
    ui.label(format!("Languages: {}", s.proficiencies.languages.join(", ")));
    for (label, list) in [("Resistances", &s.damage_resistances), ("Immunities", &s.damage_immunities), ("Vulnerabilities", &s.damage_vulnerabilities)] {
        if !list.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("{label}: {}", list.join(", ")));
                if label == "Resistances" {
                    dnd_mapview::help::term(ui, "resistance");
                }
            });
        }
    }
    if s.darkvision > 0 {
        ui.label(format!("Darkvision {} ft", s.darkvision));
    }

    // the tarot cards drawn for the character, with their pictures
    let fated: Vec<&dnd_core::sheet::FeatureLine> = s.features.iter().filter(|f| f.source == FATED).collect();
    if !fated.is_empty() {
        section(ui, "Fated Tarot");
        let ids = app.character.as_ref().map(|c| c.fated_tarot.clone()).unwrap_or_default();
        for (n, f) in fated.iter().enumerate() {
            theme::card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_top(|ui| {
                    if let Some(id) = ids.get(n) {
                        if let Some(tex) = tarot_picture(app, ui.ctx(), id) {
                            ui.add(egui::Image::new(&tex).fit_to_exact_size(egui::vec2(90.0, 90.0 * 1543.0 / 900.0)).corner_radius(5.0));
                        }
                    }
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new(f.name.trim_start_matches("Fated Tarot: ")).strong().size(16.0));
                        ui.add(egui::Label::new(&f.description).wrap());
                    });
                });
            });
        }
    }

    // every feature and trait, with where it came from; tap a name for the rest
    if !s.features.is_empty() {
        section(ui, "Features & traits");
        ui.label(theme::muted("Tap a feature to read what it does.").small());
        for f in s.features.iter().filter(|f| !f.answered_choice() && f.source != FATED) {
            feature_card(ui, f);
        }
    }
}

/// The source of the sheet lines for tarot cards drawn for the character.
const FATED: &str = "Fated Tarot Reading";

/// The picture of a card drawn for our character: asked of the DM's
/// server once, made ready to draw when it comes.
fn tarot_picture(app: &mut PlayerApp, ctx: &egui::Context, id: &str) -> Option<egui::TextureHandle> {
    picture(app, ctx, id, || crate::client::Cmd::TarotPicture(id.to_string()))
}

/// A Thread of Fate's symbol, asked of the server the first time.
fn fate_symbol(app: &mut PlayerApp, ctx: &egui::Context, id: &str) -> Option<egui::TextureHandle> {
    picture(app, ctx, &format!("{}{id}", crate::client::FATE_PREFIX), || crate::client::Cmd::FateSymbol(id.to_string()))
}

/// A picture kept with the tarot pictures under `id`, made ready to draw
/// once its bytes arrive; `ask` fetches it the first time.
pub(crate) fn picture(app: &mut PlayerApp, ctx: &egui::Context, id: &str, ask: impl FnOnce() -> crate::client::Cmd) -> Option<egui::TextureHandle> {
    if let Some(bytes) = app.tarot_bytes.remove(id) {
        let tex = image::load_from_memory(&bytes).ok().map(|img| {
            let rgba = img.to_rgba8();
            let size = [rgba.width() as usize, rgba.height() as usize];
            ctx.load_texture(format!("tarot-{id}"), egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()), egui::TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..egui::TextureOptions::LINEAR })
        });
        app.tarot_pictures.insert(id.to_string(), tex);
    }
    match app.tarot_pictures.get(id) {
        Some(t) => t.clone(),
        None => {
            if app.online {
                app.tarot_pictures.insert(id.to_string(), None);
                let _ = app.client.tx.send(ask());
            }
            None
        }
    }
}

/// Where a feature came from, for the line under its name.
fn feature_origin(f: &dnd_core::sheet::FeatureLine) -> String {
    let mut s = if f.source.is_empty() { "From your character".to_string() } else { format!("From {}", f.source) };
    if f.level > 1 {
        s.push_str(&format!(" · level {}", f.level));
    }
    if let Some(u) = f.uses {
        s.push_str(&format!(" · {u}× per {}", if f.recharge.is_empty() { "rest" } else { &f.recharge }));
    }
    s
}

/// A feature as a card: its name and origin; tapped, its description too.
/// Opens offline as well, when the rest of the sheet is read-only.
fn feature_card(ui: &mut egui::Ui, f: &dnd_core::sheet::FeatureLine) {
    let id = egui::Id::new(("feature_card", &f.name, &f.source));
    let open = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
    let frame = if open { theme::card_hi() } else { theme::card() };
    let r = frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(if open { "–" } else { "+" }).color(theme::ORANGE));
            ui.vertical(|ui| {
                ui.label(egui::RichText::new(&f.name).strong().size(16.0));
                ui.add(egui::Label::new(theme::muted(feature_origin(f)).small()).wrap());
            });
        });
        if open {
            ui.add_space(4.0);
            let text = if f.description.trim().is_empty() { "No description." } else { f.description.as_str() };
            ui.add(egui::Label::new(text).wrap());
        }
    });
    // just opened: show all of it, even at the bottom of the page
    crate::ui::reveal_if_asked(ui, id, r.response.rect);
    let card = ui.interact(r.response.rect, id.with("tap"), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    if dnd_mapview::help::tapped(ui, &card) {
        ui.data_mut(|d| d.insert_temp(id, !open));
        if !open {
            crate::ui::reveal_next(ui, id);
        }
    }
}

fn theme_dim(s: &str) -> String {
    s.to_uppercase()
}

fn signed(b: i32) -> String {
    if b >= 0 {
        format!("+ {b}")
    } else {
        format!("- {}", -b)
    }
}

fn hp_block(app: &mut PlayerApp, ui: &mut egui::Ui) {
    let hp_max = app.sheet.as_ref().map(|s| s.hp_max).unwrap_or(1);
    let mut death_save = false;
    // given back by hand: the DM's server does it (`PlayerApp::mark`)
    let mut mark: Option<(&str, i32)> = None;
    // the DM keeps to themself how it goes at 0 hit points
    let secret = app.seat.as_ref().is_some_and(|s| s.hide_death_saves);
    let Some(ch) = app.character.as_mut() else { return };
    let secret = secret && !ch.is_dead();
    let frozen = secret && ch.hp.current <= 0;
    let dead = ch.is_dead();
    theme::card_hi().show(ui, |ui| {
        ui.set_width(ui.available_width());
        // nothing on this card can bring the dead back
        if dead {
            ui.disable();
        }
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.label(theme::muted("HIT POINTS").small());
                    dnd_mapview::help::term(ui, "hit_points");
                    if ch.hp.temp == 0 {
                        ui.label(theme::muted("· temp").small());
                        dnd_mapview::help::term(ui, "temp_hp");
                    }
                });
                let col = if ch.hp.current <= hp_max / 4 { theme::BAD } else if ch.hp.current <= hp_max / 2 { theme::ORANGE } else { theme::GOOD };
                ui.label(egui::RichText::new(format!("{} / {}", ch.hp.current, hp_max)).color(col).strong().size(30.0));
                if ch.hp.temp > 0 {
                    ui.horizontal(|ui| {
                        ui.label(theme::muted(format!("+{} temp", ch.hp.temp)).small());
                        dnd_mapview::help::term(ui, "temp_hp");
                    });
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if frozen {
                    ui.disable();
                }
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        if ui.add(theme::big_button("+5")).clicked() {
                            mark = Some(("heal", 5));
                        }
                        if ui.add(theme::big_button("+1")).clicked() {
                            mark = Some(("heal", 1));
                        }
                    });
                    ui.horizontal(|ui| {
                        if ui.add(theme::big_button("−5")).clicked() {
                            apply_damage(ch, 5);
                        }
                        if ui.add(theme::big_button("−1")).clicked() {
                            apply_damage(ch, 1);
                        }
                    });
                });
            });
        });
        ui.horizontal_wrapped(|ui| {
            if frozen {
                ui.disable();
            }
            ui.label(theme::muted("Amount"));
            ui.add(egui::DragValue::new(&mut app.ui_state.damage_amount).range(0..=999));
            if ui.button("💥 Damage").clicked() {
                apply_damage(ch, app.ui_state.damage_amount);
            }
            if ui.button("💚 Heal").clicked() {
                mark = Some(("heal", app.ui_state.damage_amount));
            }
            if ui.button("Temp").clicked() {
                mark = Some(("temp_hp", app.ui_state.damage_amount));
            }
        });
        let dying = ch.hp.current <= 0 || ch.death_saves.successes > 0 || ch.death_saves.failures > 0;
        if secret {
            if frozen {
                ui.horizontal_wrapped(|ui| {
                    ui.label(theme::muted("Death saves"));
                    dnd_mapview::help::term(ui, "death_saves");
                    ui.label(theme::muted("Only your DM knows how they are going. A healing spell, or your DM, brings your hit points back.").small());
                });
            }
        } else if dying {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            ui.label(theme::muted("Death saves"));
            dnd_mapview::help::term(ui, "death_saves");
            ui.end_row();
            ui.label(egui::RichText::new("pass").small().color(theme::GOOD));
            for i in 0..3 {
                let mut on = ch.death_saves.successes > i;
                // one marked stays marked: healing, or the DM, clears them
                if ui.checkbox(&mut on, "").changed() && on {
                    ch.death_saves.successes = i + 1;
                }
            }
            ui.label(egui::RichText::new(" fail").small().color(theme::BAD));
            for i in 0..3 {
                let mut on = ch.death_saves.failures > i;
                if ui.checkbox(&mut on, "").changed() && on {
                    ch.death_saves.failures = i + 1;
                }
            }
        });
        }
        ui.horizontal(|ui| {
            // once the character has played, the DM gives it and the player spends it
            ui.add_enabled(ch.inspiration || !ch.played, egui::Checkbox::new(&mut ch.inspiration, "Inspiration")).on_disabled_hover_text("Your DM gives inspiration");
            dnd_mapview::help::term(ui, "inspiration");
            if ch.hp.current > 0 {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Close").clicked() {
                        app.ui_state.hp_open = false;
                    }
                });
            }
        });
        if ch.is_dead() {
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new("Your character has died.").color(theme::BAD).strong());
                dnd_mapview::help::term(ui, "dead");
            });
            ui.label(theme::muted("Only magic such as revivify or raise dead can bring them back. Talk to your DM.").small());
        }
        if ch.hp.current <= 0 && ch.death_saves.failures < 3 {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("You are down.").color(theme::BAD).strong());
                death_save = ui.add(theme::primary("Roll death save")).clicked();
            });
        }
    });
    if death_save {
        app.act(Cmd::Do { action: "death_save".into(), arg: String::new() });
    }
    if let Some((action, n)) = mark.filter(|(_, n)| *n > 0) {
        app.mark(action, n.to_string());
    }
}

fn apply_damage(ch: &mut Character, amt: i32) {
    let mut rem = amt.max(0);
    let soak = rem.min(ch.hp.temp);
    ch.hp.temp -= soak;
    rem -= soak;
    ch.hp.current = (ch.hp.current - rem).max(0);
}

// ------------------------------------------------------------------ Combat

/// A feature's uses as dots, filled while left: tap one to spend up to it,
/// tap a spent one to get one back (true: the DM's server gives it,
/// `PlayerApp::mark` with "use_back").
#[must_use]
fn uses_dots(ui: &mut egui::Ui, ch: &mut dnd_core::Character, name: &str, max: u32) -> bool {
    let used = ch.uses.get(name).copied().unwrap_or(0).min(max);
    let mut back = false;
    for k in 0..max {
        let spent = k < used;
        if ui.add(egui::Button::new(egui::RichText::new(if spent { "○" } else { "⏺" }).size(22.0).color(if spent { theme::MUTED } else { theme::ORANGE })).frame(false)).clicked() {
            if spent {
                back = true;
            } else {
                ch.uses.insert(name.to_string(), k + 1);
            }
        }
    }
    back
}

/// Where the pick of a weapon's own magic is kept until the attack.
fn strike_key(attack: &str) -> egui::Id {
    egui::Id::new(("item_strike", attack.to_string()))
}

/// An attack's options with what was picked of its weapon's magic (the
/// staff's charges); `spend`: the attack is made, the pick is over.
pub fn with_strike(ctx: &egui::Context, opts: dnd_core::play::AttackOpts, attack: &str, spend: bool) -> dnd_core::play::AttackOpts {
    let (item_strike, item_charges): (u32, u32) = ctx.data(|d| d.get_temp(strike_key(attack))).unwrap_or_default();
    if spend {
        ctx.data_mut(|d| d.remove::<(u32, u32)>(strike_key(attack)));
    }
    dnd_core::play::AttackOpts { item_strike, item_charges, ..opts }
}

/// What a weapon's magic can add to the next hit, for the player to pick.
fn strike_picks(ui: &mut egui::Ui, a: &dnd_core::sheet::AttackLine) {
    if !a.strikes.iter().any(|s| s.chosen) {
        return;
    }
    let key = strike_key(&a.name);
    let (mut pick, mut n): (u32, u32) = ui.data(|d| d.get_temp(key)).unwrap_or_default();
    let before = (pick, n);
    ui.horizontal_wrapped(|ui| {
        for (i, s) in a.strikes.iter().enumerate().filter(|(_, s)| s.chosen) {
            let me = i as u32 + 1;
            let mut on = pick == me;
            let price = if s.cost > 0 { format!(" ({} ch.)", if s.most > s.cost { format!("{}\u{2013}{}", s.cost, s.most) } else { s.cost.to_string() }) } else { String::new() };
            let name = if a.name.contains(&s.name) { dnd_core::item_magic::say(s) } else { format!("{}: {}", s.name, dnd_core::item_magic::say(s)) };
            let why = if s.cost > 0 { "No charges left for it" } else { "Used: it is back at dawn" };
            if ui.add_enabled(s.ready, egui::Checkbox::new(&mut on, format!("{name}{price}"))).on_hover_text("On this weapon's next hit. Nothing is spent on a miss.").on_disabled_hover_text(why).changed() {
                pick = if on { me } else { 0 };
                n = s.cost;
            }
            if on && s.most > s.cost {
                let top = s.most.min(a.item_charges.unwrap_or(s.most)).max(s.cost);
                ui.add(egui::DragValue::new(&mut n).range(s.cost..=top).suffix(" ch."));
            }
        }
    });
    if (pick, n) != before {
        ui.data_mut(|d| d.insert_temp(key, (pick, n)));
    }
}

/// What rides on the next attack, for a character who has it: Sneak
/// Attack (on unless held back), Reckless Attack, a slot for Divine Smite.
pub fn attack_options(app: &mut PlayerApp, ui: &mut egui::Ui, s: &Sheet) {
    let inspired = app.character.as_ref().and_then(|c| c.inspired.clone());
    let stunning = s.features.iter().any(|f| f.name == "Stunning Strike");
    let once: Vec<&str> = ["Divine Strike", "Colossus Slayer"].into_iter().filter(|f| dnd_core::passives::has(s, f)).collect();
    let open_hand = dnd_core::passives::has(s, "Open Hand Technique");
    let hows = dnd_core::class_features::attack_kinds(s);
    let quiver = dnd_core::passives::has(s, "Quivering Palm");
    let hurl = dnd_core::passives::has(s, "Hurl Through Hell");
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut app.attack_opts.knock_out, "Knock out").on_hover_text("A melee attack that takes a creature to 0 hit points leaves it unconscious and stable instead of dead.");
        if !hows.is_empty() {
            use dnd_core::play::AttackHow;
            egui::ComboBox::from_id_salt("attack_how").selected_text(app.attack_opts.how.label()).show_ui(ui, |ui| {
                ui.selectable_value(&mut app.attack_opts.how, AttackHow::Normal, AttackHow::Normal.label());
                for h in &hows {
                    ui.selectable_value(&mut app.attack_opts.how, *h, h.label()).on_hover_text(h.tip());
                }
            })
            .response
            .on_hover_text("What your next attack is: one of the Attack action's, or one a feature gives you.");
        }
        if quiver {
            ui.checkbox(&mut app.attack_opts.quiver, "Quivering Palm (3 ki)").on_hover_text("On your next unarmed strike that hits: lethal vibrations you can end later with an action (Use Quivering Palm): a Constitution save, or it drops to 0 hit points; 10d10 necrotic if it saves.");
        }
        if hurl {
            ui.checkbox(&mut app.attack_opts.hurl, "Hurl Through Hell").on_hover_text("On your next hit, once between long rests: the creature vanishes until the end of your next turn and, unless it is a fiend, takes 10d10 psychic damage.");
        }
        if s.sneak_dice > 0 {
            ui.checkbox(&mut app.attack_opts.sneak, format!("Sneak Attack {}d6", s.sneak_dice)).on_hover_text("Once a turn, on a hit with a finesse or ranged weapon, when you have advantage or an ally is next to the target (and no disadvantage). The table checks; untick to hold it back.");
        }
        if s.reckless {
            ui.checkbox(&mut app.attack_opts.reckless, "Reckless").on_hover_text("This turn: advantage on your Strength melee attacks, and attacks against you have advantage until your next turn.");
        }
        if s.smite {
            let left: Vec<u32> = (1..=s.spell_slots.len() as u32).filter(|l| s.spell_slots_used.get(*l as usize - 1).copied().unwrap_or(0) < s.spell_slots[*l as usize - 1]).collect();
            let label = if app.attack_opts.smite == 0 { "No smite".to_string() } else { format!("Smite: level {} slot", app.attack_opts.smite) };
            egui::ComboBox::from_id_salt("smite").selected_text(label).show_ui(ui, |ui| {
                ui.selectable_value(&mut app.attack_opts.smite, 0, "No smite");
                for l in left {
                    ui.selectable_value(&mut app.attack_opts.smite, l, format!("Smite: level {l} slot ({}d8)", (1 + l).min(5)));
                }
            })
            .response
            .on_hover_text("Divine Smite on your next melee hit: the slot is spent only if it hits. +1d8 against undead and fiends.");
        }
        if stunning {
            ui.checkbox(&mut app.attack_opts.stun, "Stunning Strike (1 ki)").on_hover_text("On your next melee weapon hit: spend 1 ki, and the target makes a Constitution save or is stunned until the end of your next turn.");
        }
        if !once.is_empty() {
            ui.checkbox(&mut app.attack_opts.strike, once.join(" · ")).on_hover_text("Once a turn, its extra damage on your first weapon hit (Colossus Slayer: on a creature already hurt). You roll the dice.");
        }
        if open_hand {
            use dnd_core::play::OpenHand;
            let name = |o: OpenHand| match o {
                OpenHand::No => "Open Hand: nothing",
                OpenHand::Prone => "Open Hand: knock prone",
                OpenHand::Push => "Open Hand: push 15 ft",
                OpenHand::Reactions => "Open Hand: no reactions",
            };
            egui::ComboBox::from_id_salt("open_hand").selected_text(name(app.attack_opts.open_hand)).show_ui(ui, |ui| {
                for o in [OpenHand::No, OpenHand::Prone, OpenHand::Push, OpenHand::Reactions] {
                    ui.selectable_value(&mut app.attack_opts.open_hand, o, name(o));
                }
            })
            .response
            .on_hover_text("On a Flurry of Blows hit: a Dexterity save or prone, a Strength save or pushed 15 feet, or no reactions until the end of your next turn.");
        }
        if let Some(i) = &inspired {
            ui.checkbox(&mut app.attack_opts.inspire, format!("Bardic Inspiration {}", i.die)).on_hover_text(format!("From {}: add it to your next attack roll. It's gone once used.", i.from));
        }
    });
}

fn combat_tab(app: &mut PlayerApp, ui: &mut egui::Ui) {
    let s = sheet(app);
    // offline the attacks still roll (here, for the player only); the rest is to read
    let offline = !app.online;
    // Wild Shape: the beast's numbers are on the sheet for now
    if let Some(f) = s.beast_form.clone() {
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new(format!("🐾 You are a {}", f.name)).strong().size(17.0));
                let left = if f.spell.is_empty() { format!("{} hour{} left", f.hours_left, if f.hours_left == 1 { "" } else { "s" }) } else { f.spell.clone() };
                ui.label(theme::muted(format!("{left} · AC {} · {}/{} hit points", s.ac, s.hp_current, s.hp_max)).small());
            });
            let own = app.character.as_ref().and_then(|c| c.wild_shape.as_ref()).map(|w| w.own_hp).unwrap_or(0);
            ui.label(theme::muted(format!("Your own {own} hit points wait: at 0 you change back and the rest of the damage carries over.{}", if f.can_cast { "" } else { " No spells in this shape." })).small());
            if !offline && f.spell.is_empty() && ui.add(theme::primary("Change back")).on_hover_text("A bonus action on your turn").clicked() {
                app.act(Cmd::Use { feature: "Wild Shape".into(), target: String::new(), amount: 0, choice: "revert".into() });
            }
        });
    }
    crate::ui::calls::cards(app, ui);
    section(ui, "Attacks");
    crate::ui::spells::mode_row(app, ui);
    if !offline {
        crate::ui::spells::target_row(app, ui, false);
    }
    if !offline {
        attack_options(app, ui, &s);
    }
    crate::ui::react::actions(app, ui);
    let target = app.targets.first().cloned().filter(|_| !offline);
    if target.is_none() && app.encounter.as_ref().map(|e| !e.combatants.is_empty()).unwrap_or(false) {
        ui.label(theme::muted("Pick a target and the attack is rolled against it. Without one you just roll the dice.").small());
    }
    let attacks = s.attacks.clone();
    for (i, a) in attacks.into_iter().enumerate() {
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let room = theme::Room::new(ui, ("attack", i));
                ui.vertical(|ui| {
                    room.limit(ui);
                    ui.label(egui::RichText::new(&a.name).strong().size(17.0));
                    ui.label(theme::muted(format!("{} to hit · {} {} · {}{}", bonus(a.bonus), a.damage, a.damage_type, a.range, if a.notes.is_empty() { String::new() } else { format!(" · {}", a.notes.join("; ")) })).small());
                    // weapon properties, each with its (i)
                    // weapon properties in one line, with one (i) that explains them all
                    // (the icon comes first so it can never be left alone on a line)
                    if !a.properties.is_empty() {
                        let names: Vec<String> = a.properties.iter().map(|p| p.replace('_', "-")).collect();
                        let help: Vec<String> = a.properties.iter().filter_map(|p| dnd_core::glossary::explain(p).map(|t| format!("{}: {t}", p.replace('_', "-")))).collect();
                        ui.horizontal(|ui| {
                            dnd_mapview::help::text(ui, &help.join("\n\n"));
                            ui.add(egui::Label::new(theme::muted(names.join(" · ")).small()).wrap());
                        });
                    }
                    if !offline {
                        strike_picks(ui, &a);
                    }
                    // reload and burst fire, with the DM's app
                    if (a.shots.is_some() || a.burst_fire.is_some()) && !offline {
                        ui.horizontal_wrapped(|ui| {
                            if let Some((left, max)) = a.shots {
                                if ui.add_enabled(left < max, egui::Button::new("Reload")).on_hover_text("An action or a bonus action").clicked() {
                                    app.act(Cmd::Do { action: "reload".into(), arg: i.to_string() });
                                }
                            }
                            if let Some(b) = &a.burst_fire {
                                let enough = a.shots.is_none_or(|(left, _)| left >= b.shots);
                                let what = format!("Spray a {}-foot cube within normal range: each creature there makes a DC {} {} saving throw or takes the weapon's damage. Uses {} shots.", b.cube, b.dc, b.save.to_uppercase(), b.shots);
                                if ui.add_enabled(enough, egui::Button::new("Burst fire")).on_hover_text(&what).on_disabled_hover_text(format!("Needs {} shots: reload first", b.shots)).clicked() {
                                    app.act(Cmd::Do { action: "burst_fire".into(), arg: i.to_string() });
                                }
                            }
                        });
                    }
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if let Some(t) = &target {
                        let dist = app.my_token().and_then(|m| app.map.as_ref().and_then(|v| v.distance_ft(&m, t)));
                        let ok = a.reach == dnd_core::range::Reach::default() || dist.map(|d| a.reach.judge(d).is_some()).unwrap_or(true);
                        if ui.add_enabled(ok, theme::primary("Attack")).on_disabled_hover_text(format!("Out of range: reaches {}", a.reach.describe())).clicked() {
                            let mode = app.mode;
                            let opts = with_strike(ui.ctx(), app.attack_opts, &a.name, true);
                            app.act(Cmd::Attack { attack: i, target: t.clone(), mode, opts });
                            // a smite and a reckless turn are picked again for the next one
                            app.attack_opts.smite = 0;
                            app.attack_opts.reckless = false;
                            app.attack_opts.stun = false;
                            app.attack_opts.inspire = false;
                            app.attack_opts.open_hand = dnd_core::play::OpenHand::No;
                            app.attack_opts.riders_spent();
                        }
                    } else {
                        if ui.add(theme::primary(&format!("Hit {}", bonus(a.bonus)))).clicked() {
                            app.roll(&format!("1d20 {}", signed(a.bonus)), &format!("{} attack", a.name));
                        }
                        if ui.add(theme::big_button("Dmg")).clicked() {
                            app.roll(&a.damage, &format!("{} damage", a.name));
                        }
                    }
                    room.note(ui);
                });
            });
        });
    }

    if !s.explosives.is_empty() {
        section(ui, "Explosives");
        for e in &s.explosives {
            let x = &e.explosive;
            let mut what = Vec::new();
            if x.range > 0 {
                what.push(format!("thrown up to {} ft.", x.range));
            }
            if x.radius > 0 {
                what.push(format!("within {} ft.", x.radius));
            }
            if !x.save.is_empty() {
                what.push(format!("DC {} {}", x.dc, x.save.to_uppercase()));
            }
            if !x.damage.is_empty() {
                what.push(format!("{} {}{}", x.damage, x.damage_type, if x.save_half { ", half on a save" } else { "" }));
            }
            theme::card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let room = theme::Room::new(ui, ("explosive", e.item.as_str()));
                    ui.vertical(|ui| {
                        room.limit(ui);
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(&e.name).strong().size(17.0));
                            dnd_mapview::help::entry(ui, app.content_lib.as_ref().unwrap_or(&Default::default()), dnd_core::Kind::Item, &e.item);
                        });
                        ui.label(theme::muted(format!("×{} · {}", e.qty, what.join(" · "))).small());
                        if !x.note.is_empty() {
                            ui.label(theme::muted(&x.note).small());
                        }
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let label = if x.range > 0 { "Throw" } else { "Set off" };
                        if ui.add_enabled(!offline, theme::primary(label)).on_hover_text("An action. Uses one up; the DM's app rolls the damage").clicked() {
                            app.act(Cmd::Do { action: "explode".into(), arg: e.item.clone() });
                        }
                        room.note(ui);
                    });
                });
            });
        }
    }

    // potions and kits: used up in a fight too
    let usable: Vec<&dnd_core::sheet::InventoryLine> = s.inventory.iter().filter(|l| !l.use_verb.is_empty() && l.qty > 0).collect();
    if !usable.is_empty() {
        section(ui, "Items to use");
        let near = within_reach(app);
        let far = within_feet(app, 20);
        let mut send = None;
        for l in usable {
            theme::card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new(&l.name).strong());
                    let mut facts = vec![format!("×{}", l.qty)];
                    if let Some((left, max)) = l.charges {
                        facts.push(format!("{left}/{max} uses"));
                    }
                    ui.label(theme::muted(facts.join(" · ")).small());
                    if let Some(c) = use_buttons(ui, l, !offline, if l.use_verb == "Throw" { &far } else { &near }) {
                        send = Some(c);
                    }
                });
            });
        }
        if let Some(c) = send {
            app.act(c);
        }
    }

    ui.add_enabled_ui(!offline, |ui| combat_rest(app, ui, &s));
}

/// The Combat tab below the attacks: features by action, limited uses,
/// conditions, concentration and rests.
fn combat_rest(app: &mut PlayerApp, ui: &mut egui::Ui, s: &Sheet) {
    // ---- features that take an action, a bonus action or a reaction
    for (kind, title) in [("action", "Actions"), ("bonus_action", "Bonus actions"), ("reaction", "Reactions"), ("free", "Free (no action needed)"), ("passive", "Always on")] {
        let list: Vec<&dnd_core::sheet::FeatureLine> = s.features.iter().filter(|f| f.action == kind).collect();
        if list.is_empty() {
            continue;
        }
        section(ui, title);
        for f in list {
            theme::card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new(&f.name).strong().size(16.0));
                    dnd_mapview::help::text(ui, &f.description);
                    ui.label(theme::muted(format!("from {}", f.source)).small());
                });
                let summary = dnd_core::describe::short(&f.description);
                if !summary.is_empty() {
                    ui.add(egui::Label::new(theme::muted(summary).small()).wrap());
                }
                // a feature that runs out: its uses, tap to spend or get one back
                let mut back = false;
                if let (Some(max), Some(ch)) = (f.uses.filter(|u| *u > 0), app.character.as_mut()) {
                    ui.horizontal_wrapped(|ui| {
                        back = uses_dots(ui, ch, &f.name, max as u32);
                        if !f.recharge.is_empty() {
                            ui.label(theme::muted(format!("back after a {}", f.recharge.replace('_', " "))).small());
                        }
                    });
                }
                if back {
                    app.mark("use_back", f.name.clone());
                }
                if app.online {
                    crate::ui::uses::use_row(app, ui, s, &f.name);
                }
            });
        }
    }

    // ---- other features that run out (the ones above show their uses there)
    let limited: Vec<(String, u32, String)> = s.features.iter().filter(|f| f.action.is_empty()).filter_map(|f| f.uses.filter(|u| *u > 0).map(|u| (f.name.clone(), u as u32, f.recharge.replace('_', " ")))).collect();
    if !limited.is_empty() {
        section(ui, "Limited uses");
        let mut back = None;
        if let Some(ch) = app.character.as_mut() {
            for (name, max, recharge) in &limited {
                ui.horizontal(|ui| {
                    if uses_dots(ui, ch, name, *max) {
                        back = Some(name.clone());
                    }
                    ui.label(name);
                    if !recharge.is_empty() {
                        ui.label(theme::muted(format!("back after a {recharge}")).small());
                    }
                });
            }
        }
        if let Some(name) = back {
            app.mark("use_back", name);
        }
        if app.online {
            for (name, _, _) in &limited {
                crate::ui::uses::use_row(app, ui, s, name);
            }
        }
    }

    // conditions are the DM's to set: shown here only when the DM has put one on
    if let Some(ch) = app.character.as_ref().filter(|c| c.conditions.iter().any(|x| !x.trim().is_empty()) || c.exhaustion > 0) {
        section(ui, "Conditions");
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                for c in ch.conditions.iter().filter(|x| !x.trim().is_empty()) {
                    ui.label(egui::RichText::new(c).color(egui::Color32::WHITE).background_color(theme::SELECT));
                    dnd_mapview::help::term(ui, c);
                    // a homebrew condition: its own text and rules (of the books turned on)
                    if let Some(lib) = app.builder_lib.as_ref().filter(|l| l.condition_rules.contains_key(&c.trim().to_lowercase())) {
                        dnd_mapview::help::info(ui, &dnd_core::rule_book::condition_hint(lib, c));
                    }
                    ui.add_space(6.0);
                }
                if ch.exhaustion > 0 {
                    ui.label(egui::RichText::new(format!("exhaustion {}", ch.exhaustion)).color(egui::Color32::WHITE).background_color(theme::SELECT));
                    dnd_mapview::help::term(ui, "exhaustion");
                }
            });
            ui.label(theme::muted("Set by your DM.").small());
        });
    }
    // spells on the character: what they do, and for how long
    if !s.spell_effects.is_empty() {
        section(ui, "Spells on you");
        let fighting = app.online && app.encounter.as_ref().is_some_and(|e| e.active);
        let mut free = None;
        for e in &s.spell_effects {
            theme::card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(egui::RichText::new(format!("✨ {}", e.describe())).strong());
                let what = e.summary();
                if !what.is_empty() {
                    ui.add(egui::Label::new(theme::muted(what).small()).wrap());
                }
                if !e.free_by.is_empty() && ui.add_enabled(fighting, egui::Button::new(format!("Break free ({})", e.free_words()))).on_hover_text("Takes your action, on your turn").clicked() {
                    free = Some(e.id);
                }
            });
        }
        if let Some(id) = free {
            app.act(Cmd::Do { action: "break_free".into(), arg: id.to_string() });
        }
    }
    crate::ui::spells::concentration_row(app, ui);

    section(ui, "Rest");
    let mut todo: Option<(&str, String)> = None;
    let online = app.online;
    if let Some(ch) = app.character.as_ref() {
        ui.horizontal_wrapped(|ui| {
            for (d, n) in &s.hit_dice {
                let used = ch.hp.hit_dice_used.get(d).copied().unwrap_or(0);
                ui.label(format!("{d} hit dice: {} of {n}", n.saturating_sub(used)));
                dnd_mapview::help::term(ui, "hit_dice");
                if ui.add_enabled(online && used < *n && ch.hp.current < s.hp_max, egui::Button::new(format!("Spend a {d}"))).on_hover_text("During a short rest: roll it, add Constitution, heal that much").clicked() {
                    todo = Some(("hit_die", d.clone()));
                }
            }
        });
        // the dead can't rest, and a long rest needs at least 1 hit point
        let dead = ch.is_dead();
        let down = ch.hp.current <= 0;
        ui.horizontal(|ui| {
            dnd_mapview::help::term(ui, "short_rest");
            if ui.add_enabled(online && !dead, egui::Button::new("☕ Short rest")).clicked() {
                todo = Some(("short_rest", String::new()));
            }
            if ui.add_enabled(online && !down, egui::Button::new("🌙 Long rest")).on_hover_text("Full hit points, all spell slots, half your hit dice").clicked() {
                todo = Some(("long_rest", String::new()));
            }
        });
        if dead {
            ui.label(egui::RichText::new("The dead can't rest. Resting won't bring your character back.").color(theme::BAD).small());
        } else if down {
            ui.label(theme::muted("You need at least 1 hit point to benefit from a long rest.").small());
        }
        if !online {
            ui.label(theme::muted("Rests are taken with the DM: connect first.").small());
        }
    }
    if let Some((action, arg)) = todo {
        app.act(Cmd::Do { action: action.into(), arg });
    }
}

// ------------------------------------------------------------------ Items

/// A button that changes one coin into smaller ones, while there is one.
fn change(ui: &mut egui::Ui, label: &str, from: &mut u32, n: u32, to: &mut u32) {
    if *from > 0 && ui.button(label).clicked() {
        *from -= 1;
        *to += n;
    }
}

/// Creatures within 5 feet of the character (everyone, without a map to
/// go by): who an item can be used on besides them. (id, name)
fn within_reach(app: &PlayerApp) -> Vec<(String, String)> {
    within_feet(app, 5)
}

/// The combatants within so many feet of the player's own.
fn within_feet(app: &PlayerApp, feet: u32) -> Vec<(String, String)> {
    let me = app.my_token();
    let Some(enc) = &app.encounter else { return Vec::new() };
    enc.combatants
        .iter()
        .filter(|c| Some(&c.id) != me.as_ref() && c.id != app.config.character_id)
        .filter(|c| me.as_ref().and_then(|m| app.map.as_ref()?.distance_ft(m, &c.id)).is_none_or(|d| d <= feet))
        .map(|c| (c.id.clone(), c.name.clone()))
        .collect()
}

/// An item's Drink or Use button, and "on…" someone within 5 feet when
/// it works on others: what was tapped.
fn use_buttons(ui: &mut egui::Ui, line: &dnd_core::sheet::InventoryLine, online: bool, near: &[(String, String)]) -> Option<Cmd> {
    let mut out = None;
    // a flask: thrown at someone within 20 feet
    if line.use_verb == "Throw" {
        ui.add_enabled_ui(online && !near.is_empty(), |ui| {
            ui.menu_button("Throw at…", |ui| {
                for (id, name) in near {
                    if ui.button(name).clicked() {
                        out = Some(Cmd::Do { action: "use_item".into(), arg: format!("{},{id}", line.item) });
                        ui.close_menu();
                    }
                }
            })
            .response
            .on_hover_text("Your action: a ranged attack with an improvised weapon (your Dexterity modifier, no proficiency) at a creature within 20 feet. One fewer")
            .on_disabled_hover_text("No one within 20 feet, or the DM's app is away");
        });
        return out;
    }
    let hint = if line.use_verb == "Drink" { "An action in a fight. One fewer; you roll its dice" } else { "An action in a fight. Uses one up; you roll its dice" };
    if ui.add_enabled(online, theme::primary(&line.use_verb)).on_hover_text(hint).on_disabled_hover_text("Needs the DM's app").clicked() {
        out = Some(Cmd::Do { action: "use_item".into(), arg: line.item.clone() });
    }
    if line.use_on_others && !near.is_empty() {
        let label = if line.use_verb == "Drink" { "Give to…".to_string() } else { format!("{} on…", line.use_verb) };
        ui.add_enabled_ui(online, |ui| {
            ui.menu_button(label, |ui| {
                for (id, name) in near {
                    if ui.button(name).clicked() {
                        out = Some(Cmd::Do { action: "use_item".into(), arg: format!("{},{id}", line.item) });
                        ui.close_menu();
                    }
                }
            })
            .response
            .on_hover_text("Someone within 5 feet");
        });
    }
    out
}

/// Cast a spell from an item: aimed on the map first when it has an
/// area and we are on it, else sent with the picked targets.
fn cast_from_item(app: &mut PlayerApp, spell: String, charges: u32, item: String, power: Option<Box<dnd_core::Spell>>) {
    // what calls creatures: which ones, before it is used
    let lib = app.content_lib.as_ref().or(app.builder_lib.as_ref());
    let calls = match &power {
        Some(p) => app.sheet.as_ref().is_some_and(|s| s.inventory.iter().flat_map(|i| &i.casts).any(|c| c.calls && c.spell == p.id)).then(|| p.name.clone()),
        None => lib.and_then(|l| l.spells.get(&spell)).filter(|s| dnd_core::calling::may_call(s)).map(|s| s.name.clone()),
    };
    if let Some(name) = calls.filter(|_| app.online) {
        return crate::ui::calls::ask(app, spell, charges, item, name);
    }
    app.deed_aim = None;
    let (targets, mode) = (app.targets.clone(), app.mode);
    let me = app.my_token();
    let area = power.map(|p| *p).or_else(|| app.content_lib.as_ref().or(app.builder_lib.as_ref()).and_then(|l| l.spells.get(&spell)).cloned()).filter(dnd_core::spellfx::aimed);
    let on_map = app.map.as_ref().zip(me.as_ref()).filter(|(m, me)| m.tokens.iter().any(|t| &t.id == *me)).map(|(m, me)| (m.clone(), me.clone()));
    match (area, on_map, app.online) {
        (Some(sp), Some((map, me)), true) => {
            // the level those charges cast it at
            let level = app.content_lib.as_ref().or(app.builder_lib.as_ref()).and_then(|l| {
                let c = dnd_core::item_use::charges_of(l, l.items.get(&item)?)?;
                let cs = c.spells.iter().find(|s| s.spell == sp.id)?;
                dnd_core::item_use::cast_cost(cs, &sp, charges).ok().map(|c| c.0)
            });
            app.cast_item = item;
            app.map_ui.aiming = Some(dnd_mapview::aim::Aiming::new(&sp, charges, &me, &map, targets.first().map(String::as_str)));
            if let Some(a) = &mut app.map_ui.aiming {
                a.level = Some(level.unwrap_or(sp.level));
            }
            app.tab = Tab::Party;
        }
        _ => app.act(Cmd::Cast { spell, slot: charges, targets, mode, aim: None, item, opts: Default::default() }),
    }
}

fn items_tab(app: &mut PlayerApp, ui: &mut egui::Ui) {
    let s = sheet(app);
    tiles_row(
        ui,
        &[
            ("Weight", format!("{}", s.total_weight), format!("of {} lb", s.carrying_capacity)),
            ("Coins", coins_total(&s.currency), coins_line(&s.currency)),
        ],
    );
    let online = app.online;
    if !s.encumbrance.is_empty() {
        ui.label(egui::RichText::new(format!("⚠ Carrying too much: {}", s.encumbrance)).color(theme::BAD).small());
    }
    for a in &s.armor_untrained {
        ui.label(egui::RichText::new(format!("⚠ Not proficient with {a}: disadvantage on Strength and Dexterity checks, saves and attacks, and no spells")).color(theme::BAD).small());
    }
    // after a fight: half the arrows can be found again
    if !s.ammo_spent.is_empty() {
        let shot: u32 = s.ammo_spent.values().sum();
        let fighting = app.encounter.as_ref().is_some_and(|e| e.active) && app.my_token().is_some();
        if ui
            .add_enabled(online && !fighting, egui::Button::new(format!("Recover ammunition ({shot} shot)")))
            .on_hover_text("After the fight, a minute's search finds half of what you shot")
            .on_disabled_hover_text("After the fight")
            .clicked()
        {
            app.act(Cmd::Do { action: "recover_ammo".into(), arg: String::new() });
        }
    }
    let near = within_reach(app);
    let far = within_feet(app, 20);
    let mut send: Option<Cmd> = None;
    let mut cast: Option<(String, u32, String, Option<Box<dnd_core::Spell>>)> = None;
    let lib = app.builder_lib.as_ref();
    // what the DM's app last had
    let had = app.synced.as_ref().map(|c| c.inventory.clone()).unwrap_or_default();
    let purse = app.synced.as_ref().map(|c| c.currency.clone());
    let Some(ch) = app.character.as_mut() else { return };
    let played = ch.played;
    section(ui, "Inventory");
    let lines: std::collections::HashMap<String, dnd_core::sheet::InventoryLine> = s.inventory.iter().map(|l| (l.item.clone(), l.clone())).collect();
    let mut attuned = ch.inventory.iter().filter(|i| i.attuned).count();
    let casts = !s.spellcasting.is_empty();
    let fits: Vec<Option<bool>> = ch.inventory.iter().map(|inv| match (lib, lines.get(&inv.item)) {
        (Some(lib), Some(l)) if !l.attunement_by.is_empty() && !dnd_core::passives::has(&s, "Use Magic Device") => dnd_core::attunement::fits(lib, ch, &l.attunement_by, casts),
        _ => None,
    }).collect();
    let mut remove = None;
    for (i, inv) in ch.inventory.iter_mut().enumerate() {
        let line = lines.get(&inv.item).cloned().unwrap_or_default();
        let (name, kind) = if line.item.is_empty() { (if inv.name.is_empty() { inv.item.clone() } else { inv.name.clone() }, "custom".to_string()) } else { (line.name.clone(), line.kind.clone()) };
        // a cursed item, once attuned, holds on until the DM removes the curse
        let bound = inv.attuned && (line.cursed || inv.cursed);
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            // the name has the whole line; the buttons sit on a line of their own
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new(&name).strong());
                if !inv.custom && !line.description.is_empty() {
                    // one of the DM's own items: its words come with the sheet
                    let hide = (line.cursed || inv.cursed) && !inv.curse_known && !bound;
                    dnd_mapview::help::text(ui, &if hide { dnd_core::attunement::without_curse(&line.description) } else { line.description.clone() });
                } else if let (Some(lib), false) = (lib, inv.custom) {
                    // the curse stays a secret until they attune to it
                    if (line.cursed || inv.cursed) && !inv.curse_known && !bound {
                        if let Some(t) = dnd_core::describe::describe(lib, dnd_core::Kind::Item, &inv.item) {
                            dnd_mapview::help::text(ui, &dnd_core::attunement::without_curse(&t));
                        }
                    } else {
                        dnd_mapview::help::entry(ui, lib, dnd_core::Kind::Item, &inv.item);
                    }
                }
                if bound || (inv.curse_known && (line.cursed || inv.cursed)) {
                    ui.label(egui::RichText::new("☠ cursed").color(theme::BAD).small()).on_hover_text("Attuning to it cursed you: you can't end the attunement or let go of it until the curse is removed (remove curse, or your DM says so).");
                }
            });
            if !inv.attuned && line.needs_attunement {
                if let Some(false) = fits[i] {
                    ui.label(egui::RichText::new(format!("Only {} can attune to it.", line.attunement_by)).color(theme::BAD).small());
                }
            }
            // on a line of its own: the buttons below fill a phone's width
            let mut facts = vec![kind.clone()];
            if let Some((left, max)) = line.charges {
                let word = if line.casts.is_empty() && !line.use_verb.is_empty() { "uses" } else { "charges" };
                facts.push(format!("{} {left}/{max} {word}", "●".repeat(left.min(10) as usize)));
            }
            if let Some(n) = line.ammo {
                facts.push(format!("{n} left"));
            }
            if !inv.notes.is_empty() {
                facts.push(inv.notes.clone());
            }
            ui.label(theme::muted(facts.join(" · ")).small());
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    // count with plus and minus; at zero the row offers to remove itself
                    // (once the character has played, up again only to what the DM has noted)
                    let most = if played { had.iter().filter(|o| o.item == inv.item && o.name == inv.name).map(|o| o.qty).max().unwrap_or(0) } else { 999 };
                    if ui.add_enabled(inv.qty < most, egui::Button::new("+").min_size(egui::vec2(theme::H_CTRL, theme::H_CTRL))).on_disabled_hover_text("Your DM gives you items").clicked() {
                        inv.qty = (inv.qty + 1).min(999);
                    }
                    ui.label(egui::RichText::new(inv.qty.to_string()).strong().size(17.0));
                    if ui.add_enabled(!bound, egui::Button::new("−").min_size(egui::vec2(theme::H_CTRL, theme::H_CTRL))).clicked() {
                        inv.qty = inv.qty.saturating_sub(1);
                    }
                    if inv.qty == 0 && !bound && ui.add(egui::Button::new(egui::RichText::new("Remove").color(theme::BAD))).clicked() {
                        remove = Some(i);
                    }
                    if inv.qty > 0 {
                        let label = if inv.equipped { "equipped" } else { "equip" };
                        ui.add_enabled_ui(!(bound && inv.equipped), |ui| theme::toggle(ui, &mut inv.equipped, label));
                    }
                    if inv.attuned || line.needs_attunement || (line.item.is_empty() && kind == "wondrous") {
                        let full = !inv.attuned && attuned >= dnd_core::attunement::LIMIT;
                        let r = ui.add_enabled_ui(!bound && !full, |ui| theme::toggle(ui, &mut inv.attuned, "attuned")).inner;
                        if r.changed() {
                            attuned = if inv.attuned { attuned + 1 } else { attuned.saturating_sub(1) };
                            // attuning takes a short rest, and puts it to use
                            inv.equipped |= inv.attuned;
                        }
                        if full {
                            r.on_disabled_hover_text(format!("You're attuned to {} items: end one first", dnd_core::attunement::LIMIT));
                        } else if bound {
                            r.on_disabled_hover_text("Cursed: only removing the curse ends it");
                        }
                        dnd_mapview::help::term(ui, "attuned");
                    }
                });
            });
            // what it does in play: drunk or used, its charges' spells, a dawn's charges back
            let usable = !line.use_verb.is_empty() && inv.qty > 0;
            if usable || !line.casts.is_empty() || line.dawn || line.switch {
                ui.horizontal_wrapped(|ui| {
                    if usable {
                        if let Some(c) = use_buttons(ui, &line, online, if line.use_verb == "Throw" { &far } else { &near }) {
                            send = Some(c);
                        }
                    }
                    let left = line.charges.map(|c| c.0).unwrap_or(0);
                    for c in &line.casts {
                        let key = egui::Id::new(("item_charges", &inv.item, &c.spell));
                        let mut n: u32 = ui.data(|d| d.get_temp(key)).unwrap_or(c.cost).clamp(c.cost, c.most.max(c.cost));
                        if c.most > c.cost {
                            ui.add(egui::DragValue::new(&mut n).range(c.cost..=c.most).suffix(" ch."));
                            ui.data_mut(|d| d.insert_temp(key, n));
                        }
                        let dc = if c.dc > 0 { format!(" · DC {}", c.dc) } else { String::new() };
                        let spend = if n == 0 { if c.limit.is_empty() { "As often as you like".to_string() } else { c.limit.clone() } } else { format!("Spends {n} {} of {left}", if n == 1 { "charge" } else { "charges" }) };
                        let what = if c.what.is_empty() { String::new() } else { format!("{}. ", c.what) };
                        let hint = format!("{what}{}. {spend}{dc}; your targets are the ones picked on the Combat tab", if c.bonus { "A bonus action" } else { "An action" });
                        let label = match &c.power {
                            Some(_) if c.name == line.name => "Use its power".to_string(),
                            Some(_) => c.name.clone(),
                            None => format!("Cast {}", c.name),
                        };
                        let why = if c.used { c.limit.clone() } else if left < n { "Not enough charges".into() } else { "Needs the DM's app".into() };
                        if ui.add_enabled(online && left >= n && inv.qty > 0 && !c.used, theme::primary(&label)).on_hover_text(hint).on_disabled_hover_text(why).clicked() {
                            cast = Some((c.spell.clone(), n, inv.item.clone(), c.power.clone()));
                        }
                        // what it does, to read before pressing
                        if !c.what.is_empty() || !c.limit.is_empty() {
                            let say: Vec<&str> = [c.what.as_str(), c.limit.as_str()].into_iter().filter(|x| !x.is_empty()).collect();
                            ui.label(theme::muted(say.join(" · ")).small());
                        }
                    }
                    if line.switch {
                        let hold = line.lit || line.equipped || line.kind != "weapon";
                        if ui.add_enabled(online && hold, egui::Button::new(if line.lit { "Switch off" } else { "Switch on" })).on_hover_text("Its flames or its light. The light shows on the map; a weapon goes out when you put it away.").on_disabled_hover_text(if online { "Take it in hand first" } else { "Needs the DM's app" }).clicked() {
                            send = Some(Cmd::Do { action: "item_switch".into(), arg: inv.item.clone() });
                        }
                    }
                    if line.dawn && ui.add_enabled(online, egui::Button::new(format!("Dawn: roll {} charges back", line.regain))).on_hover_text("A long rest counts as a dawn: you roll what comes back").clicked() {
                        send = Some(Cmd::Do { action: "recharge".into(), arg: inv.item.clone() });
                    }
                });
            }
        });
    }
    if let Some(i) = remove {
        ch.inventory.remove(i);
    }
    if played {
        ui.label(theme::muted("Your DM gives you items and coins; here you use them up. Anything else you pick up can go in your notes.").small());
    }
    ui.add_enabled_ui(!played, |ui| ui.horizontal(|ui| {
        if played {
            return;
        }
        ui.add(crate::theme::line_edit(&mut app.ui_state.hp_input).hint_text("add a custom item (e.g. “goblin ear”)").desired_width(f32::INFINITY));
        if ui.button("Add").clicked() && !app.ui_state.hp_input.trim().is_empty() {
            ch.inventory.push(dnd_core::InventoryItem { item: app.ui_state.hp_input.trim().into(), name: app.ui_state.hp_input.trim().into(), qty: 1, custom: true, ..Default::default() });
            app.ui_state.hp_input.clear();
        }
    }));
    section(ui, "Coins");
    let top = purse.filter(|_| played).map(|p| [p.cp, p.sp, p.ep, p.gp, p.pp]);
    ui.horizontal_wrapped(|ui| {
        for (i, (l, v)) in [("cp", &mut ch.currency.cp), ("sp", &mut ch.currency.sp), ("ep", &mut ch.currency.ep), ("gp", &mut ch.currency.gp), ("pp", &mut ch.currency.pp)].into_iter().enumerate() {
            ui.label(theme::muted(l));
            let max = top.map(|t| t[i].max(*v)).unwrap_or(1_000_000);
            ui.add(egui::DragValue::new(v).range(0..=max));
        }
    });
    // paying a silver with a gold piece: change it first
    if played {
        ui.horizontal_wrapped(|ui| {
            let c = &mut ch.currency;
            change(ui, "1 pp → 10 gp", &mut c.pp, 10, &mut c.gp);
            change(ui, "1 gp → 10 sp", &mut c.gp, 10, &mut c.sp);
            change(ui, "1 ep → 5 sp", &mut c.ep, 5, &mut c.sp);
            change(ui, "1 sp → 10 cp", &mut c.sp, 10, &mut c.cp);
        });
    }
    // between adventures: what the DM keeps for the character
    if !ch.lifestyle.is_empty() || !ch.projects.is_empty() || !ch.renown.is_empty() {
        section(ui, "Between adventures");
        if !ch.lifestyle.is_empty() {
            let life = lib.and_then(|l| l.downtime.lifestyle(&ch.lifestyle)).cloned();
            ui.horizontal_wrapped(|ui| {
                ui.label(theme::muted("Lifestyle"));
                ui.label(egui::RichText::new(life.as_ref().map(|l| l.name.clone()).unwrap_or_else(|| ch.lifestyle.clone())).strong());
                if let Some(l) = &life {
                    if !l.per_day.is_empty() {
                        ui.label(theme::muted(format!("{} a day", l.per_day)));
                    }
                    if !l.description.is_empty() {
                        dnd_mapview::help::text(ui, &l.description);
                    }
                }
            });
        }
        for p in &ch.projects {
            ui.label(&p.name);
            ui.add(egui::ProgressBar::new(p.done as f32 / p.needed.max(1) as f32).text(p.progress_text()));
        }
        for (org, n) in &ch.renown {
            ui.horizontal(|ui| {
                ui.label(theme::muted("Renown"));
                ui.label(format!("{org}: {n}"));
            });
        }
    }
    if let Some(c) = send {
        app.act(c);
    }
    if let Some((spell, n, item, power)) = cast {
        cast_from_item(app, spell, n, item, power);
    }
}

// ------------------------------------------------------------------ Persona

/// Who the character is: their picture, alignment, the characteristics from
/// their background, how they look and where they come from.
fn persona_tab(app: &mut PlayerApp, ui: &mut egui::Ui) {
    // offline the whole page is there to read, but for the picture
    persona_fields(app, ui);
    fate_section(ui, app);
}

/// What a player may always change: the picture and the story.
pub(crate) fn persona_fields(app: &mut PlayerApp, ui: &mut egui::Ui) {
    // the picture is kept on this phone, so it can be changed even when the DM is away (they get it later)
    if let Some(who) = app.sheet_portrait_owner() {
        portrait_card(app, ui, &who, true);
    }
    let alignment = sheet(app).alignment.clone();
    let editable = app.online || app.viewing_local.is_some();
    let Some(ch) = app.character.as_mut() else { return };
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        ui.label(theme::muted("Alignment"));
        dnd_mapview::help::term(ui, "alignment");
        ui.label(egui::RichText::new(if alignment.is_empty() { "not chosen" } else { alignment.as_str() }).strong());
    });
    if !editable {
        // read, not changed, while the DM's server is away (a character only on this phone can always be written)
        ui.disable();
    }
    theme::section_help(ui, "Suggested characteristics", "suggested_characteristics");
    for (l, hint, v) in [
        ("Personality traits", "How do you act?", &mut ch.personality),
        ("Ideals", "What do you believe in?", &mut ch.ideals),
        ("Bonds", "Who or what do you care about most?", &mut ch.bonds),
        ("Flaws", "What gets you into trouble?", &mut ch.flaws),
    ] {
        ui.label(theme::muted(l));
        ui.add(egui::TextEdit::multiline(v).desired_rows(2).desired_width(f32::INFINITY).hint_text(hint));
    }
    // picks from the background's own lists (a criminal's specialty), kept apart from the backstory
    for (name, v) in ch.background_picks.iter().filter(|(_, v)| !v.trim().is_empty()) {
        ui.horizontal_wrapped(|ui| {
            ui.label(theme::muted(name));
            ui.label(egui::RichText::new(v).strong());
        });
    }
    section(ui, "Appearance");
    ui.add(egui::TextEdit::multiline(&mut ch.appearance).desired_rows(3).desired_width(f32::INFINITY).hint_text("What do people see?"));
    section(ui, "Backstory");
    ui.add(egui::TextEdit::multiline(&mut ch.backstory).desired_rows(6).desired_width(f32::INFINITY).hint_text("Where do you come from?"));
}

/// The character's Thread of Fate: pick one, answer its questions, see how
/// far along it they are and spend a Twist of Fate. Only with the threads
/// in the options, so not while their book is turned off; where and how the
/// touchpoints happen stays with the DM.
fn fate_section(ui: &mut egui::Ui, app: &mut PlayerApp) {
    use dnd_core::fateweaving::Fate;
    if app.viewing_local.is_some() {
        return;
    }
    let Some(o) = app.builder.as_ref() else { return };
    let fw = o.fateweaving.clone();
    let taken_ids = o.fateweaving_taken.clone();
    if fw.is_empty() {
        return;
    }
    let current = app.character.as_ref().and_then(|c| c.fate.as_ref()).map(|f| f.thread.clone()).unwrap_or_default();
    // a thread from a book turned off, or one the DM's content no longer has
    if !current.is_empty() && fw.thread(&current).is_none() {
        return;
    }
    // the symbols of the threads shown: theirs, or every one to pick from
    let mut symbols = std::collections::HashMap::new();
    for t in fw.threads.iter().filter(|t| (current.is_empty() || t.id == current) && !t.symbol.is_empty()) {
        if let Some(tex) = fate_symbol(app, ui.ctx(), &t.id) {
            symbols.insert(t.id.clone(), tex);
        }
    }
    let symbol = |ui: &mut egui::Ui, id: &str, size: f32| {
        if let Some(tex) = symbols.get(id) {
            ui.add(egui::Image::new(tex).fit_to_exact_size(egui::vec2(size, size)));
        }
    };
    let Some(ch) = app.character.as_mut() else { return };
    let fw = &fw;
    section(ui, "Thread of Fate");
    let Some(t) = fw.thread(&current) else {
        ui.label(theme::muted("A personal story woven through the adventure. Pick one with your DM: each can be followed by only one character.").small());
        for t in &fw.threads {
            let taken = taken_ids.iter().any(|x| *x == t.id);
            theme::card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    symbol(ui, &t.id, 36.0);
                    ui.label(egui::RichText::new(&t.name).strong().size(16.0));
                    if taken {
                        ui.label(theme::muted("taken"));
                    } else if ui.button("Follow this thread").clicked() {
                        ch.fate = Some(Fate { thread: t.id.clone(), ..Default::default() });
                    }
                });
                ui.add(egui::Label::new(&t.summary).wrap());
                egui::CollapsingHeader::new("Goal and questions").id_salt(("fate_pick", &t.id)).show(ui, |ui| {
                    ui.add(egui::Label::new(egui::RichText::new(&t.goal).italics()).wrap());
                    ui.add(egui::Label::new(&t.personalization).wrap());
                });
            });
        }
        return;
    };
    let fate = ch.fate.as_mut().unwrap();
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            symbol(ui, &t.id, 56.0);
            ui.label(egui::RichText::new(&t.name).strong().size(18.0));
        });
        ui.add(egui::Label::new(&t.summary).wrap());
        ui.label(theme::muted("Goal"));
        ui.add(egui::Label::new(egui::RichText::new(&t.goal).italics()).wrap());
        if !t.call_to_adventure.is_empty() {
            ui.label(theme::muted("Call to adventure"));
            ui.add(egui::Label::new(&t.call_to_adventure).wrap());
        }
    });
    ui.label(theme::muted("Make it yours"));
    ui.add(egui::Label::new(egui::RichText::new(&t.personalization).small()).wrap());
    ui.add(egui::TextEdit::multiline(&mut fate.personalization).desired_rows(3).desired_width(f32::INFINITY).hint_text("Your answers"));
    ui.add_space(4.0);
    ui.label(theme::muted(format!("Touchpoints reached: {} of {}", fate.done.len(), fw.stages.len())));
    for s in &fw.stages {
        let done = fate.done.contains(&s.id);
        ui.horizontal_wrapped(|ui| {
            ui.label(if done { theme::accent(format!("✔ {}", s.name)) } else { theme::muted(format!("○ {}", s.name)) });
            if done && !s.reward_text.is_empty() {
                ui.add(egui::Label::new(egui::RichText::new(&s.reward_text).small()).wrap());
            }
        });
    }
    if fate.bless {
        ui.label(theme::accent("Bless is on you, from your Connection."));
    }
    if fate.twists > 0 {
        ui.horizontal_wrapped(|ui| {
            ui.label(theme::accent(format!("Twist of Fate ×{}", fate.twists)));
            if ui.button("Spend one").on_hover_text(fw.stage("discovery").map(|s| s.reward_text.as_str()).unwrap_or("")).clicked() {
                fate.twists -= 1;
            }
        });
    }
}

// ------------------------------------------------------------------ Dice

fn dice_tab(app: &mut PlayerApp, ui: &mut egui::Ui) {
    section(ui, "Roll");
    ui.horizontal(|ui| {
        let r = ui.add(crate::theme::line_edit(&mut app.dice_formula).desired_width(ui.available_width() - 150.0).font(egui::TextStyle::Heading));
        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if ui.add(theme::primary("Roll")).clicked() || enter {
            let f = app.dice_formula.clone();
            app.roll(&f, "");
        }
        dnd_mapview::help::term(ui, "dice_notation");
    });
    // an even grid: every die the same size
    let gap = ui.spacing().item_spacing.x;
    let full = ui.available_width();
    for (row, n) in [(&["d20", "d12", "d10", "d8", "d6", "d4"][..], 6.0_f32), (&["d100", "2d20kh1", "2d20kl1", "4d6kh3"][..], 4.0)] {
        ui.horizontal(|ui| {
            let w = (full - gap * (n - 1.0)) / n;
            for d in row {
                if ui.add_sized([w, theme::H_CTRL], egui::Button::new(*d)).clicked() {
                    app.roll(d, "");
                }
            }
        });
    }
    ui.horizontal(|ui| {
        let w = (full - gap * 2.0) / 3.0;
        if ui.add_sized([w, theme::H_CTRL], egui::Button::new("Advantage")).clicked() {
            let f = app.dice_formula.replacen("1d20", "2d20kh1", 1).replacen("d20", "2d20kh1", 1);
            app.roll(&f, "advantage");
        }
        if ui.add_sized([w, theme::H_CTRL], egui::Button::new("Disadvantage")).clicked() {
            let f = app.dice_formula.replacen("1d20", "2d20kl1", 1).replacen("d20", "2d20kl1", 1);
            app.roll(&f, "disadvantage");
        }
        if ui.add_sized([w, theme::H_CTRL], egui::Button::new("Clear log")).clicked() {
            app.dice_log.clear();
        }
    });
    crate::ui::spells::mode_row(app, ui);
    crate::owndice::settings(app, ui);
    if let Some(l) = app.dice_log.first() {
        section(ui, "Your last roll");
        ui.label(egui::RichText::new(l).size(19.0).color(theme::ORANGE));
    }
    if !app.table.is_empty() {
        section(ui, "At the table");
        let me = app.character.as_ref().map(|c| c.name.clone()).unwrap_or_default();
        for e in app.table.iter().rev().take(40) {
            ui.horizontal_wrapped(|ui| {
                ui.label(theme::muted(&e.time).small());
                if !e.who.is_empty() {
                    ui.label(egui::RichText::new(&e.who).strong().color(if e.who == me { theme::ORANGE } else { theme::PC_BLUE }));
                }
                ui.label(if e.kind == "turn" { theme::muted(&e.text) } else { egui::RichText::new(&e.text) });
            });
        }
    } else if app.dice_log.len() > 1 {
        section(ui, "Earlier");
        for l in app.dice_log.iter().skip(1) {
            ui.label(egui::RichText::new(l).monospace().size(14.0));
        }
    }
}

// ------------------------------------------------------------------ Settings

fn settings_tab(app: &mut PlayerApp, ui: &mut egui::Ui) {
    section(ui, "Connection");
    if let Some(i) = &app.info {
        ui.label(format!("Campaign: {}", i.campaign));
    }
    ui.label(theme::muted(&app.config.server_url));
    let can_choose = app.can_choose();
    ui.label(theme::muted(format!(
        "Signed in as {} · {}",
        app.config.player_name,
        if can_choose { "you picked this character" } else { "character assigned by the DM" }
    )));
    ui.horizontal(|ui| {
        if ui.button("‹ Main menu").on_hover_text("Make a character, your characters, browse, switch game or change name").clicked() {
            app.go_home();
        }
        let n = app.my_characters().len();
        let label = if n > 1 { format!("Your characters ({n})") } else { "Your characters".to_string() };
        if (can_choose || n > 0 || app.can_create()) && ui.button(label).clicked() {
            if can_choose {
                let _ = app.client.tx.send(Cmd::LoadList);
            }
            app.show_my_characters();
        }
        if ui.button("⟳ Refresh").clicked() {
            let _ = app.client.tx.send(Cmd::Refresh);
        }
    });
    if app.viewing_local.is_none() && app.character.is_some() {
        ui.add_space(4.0);
        let (rebuild, played) = (app.can_rebuild(), app.character.as_ref().is_some_and(|c| c.played));
        if ui.button("✏  Edit this character").clicked() {
            app.edit_character();
        }
        ui.label(theme::muted(match (rebuild, played) {
            (true, true) => "Your DM unlocked this character: you can change its build. Items, coins and wounds stay as they are.",
            (true, false) => "You made this character, so until the game starts you can change its build. That starts it fresh: starting gear again, full health.",
            _ => "Your story and your picture. The build is your DM's to change.",
        }).small());
    }
    section(ui, "Display");
    if ui.checkbox(&mut app.config.show_help, "Show the (i) explanations of game terms").changed() {
        dnd_mapview::help::set_enabled(app.config.show_help);
        app.store.save_config(&app.config);
    }
    ui.horizontal(|ui| {
        ui.label("Text size");
        let mut z = app.config.zoom;
        if ui.add(egui::Slider::new(&mut z, 0.7..=1.8).show_value(false)).changed() {
            app.config.zoom = z;
            ui.ctx().set_zoom_factor(z);
            app.store.save_config(&app.config);
        }
    });
    if ui.checkbox(&mut app.config.spell_animations, "Show spells going off on the map").changed() {
        app.store.save_config(&app.config);
    }
    section(ui, "Sheet");
    // print this character: the sheet, the sheet with a cheat sheet, or a stat block
    if ui.button("Export…").clicked() {
        if let Some(s) = &app.sheet {
            let what = match &app.viewing_local {
                Some(key) => crate::app::ExportWhat::Local(key.clone()),
                None => crate::app::ExportWhat::Dm(s.character_id.clone()),
            };
            app.ui_state.export_pick = Some((what, s.name.clone()));
        }
    }
    ui.label(theme::muted(format!("Data folder: {}", app.store.dir.display())).small());
    ui.label(theme::muted(format!("dnd-player v{}", env!("CARGO_PKG_VERSION"))).small());
    section(ui, "Game content");
    ui.label(theme::muted(dnd_core::SRD_ATTRIBUTION).small());
}

/// Hit points and armor class in the header: visible on every tab, and the
/// way into the hit point panel.
fn vitals_button(ui: &mut egui::Ui, hp: i32, max: i32, temp: i32, ac: i32, open: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(168.0, 44.0), egui::Sense::click());
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let p = ui.painter();
    let col = if hp <= max / 4 { theme::BAD } else if hp <= max / 2 { theme::ORANGE } else { theme::GOOD };
    let split = rect.right() - 54.0;
    let hp_rect = egui::Rect::from_min_max(rect.min, egui::pos2(split - 4.0, rect.bottom()));
    let ac_rect = egui::Rect::from_min_max(egui::pos2(split, rect.top()), rect.max);
    p.rect(hp_rect, theme::R_CTRL, theme::CARD_HI, egui::Stroke::new(1.0_f32, if open || resp.hovered() { theme::ORANGE } else { theme::EDGE }), egui::StrokeKind::Inside);
    p.text(hp_rect.left_center() + egui::vec2(9.0, -3.0), egui::Align2::LEFT_CENTER, "♥", egui::FontId::proportional(15.0), col);
    let label = if temp > 0 { format!("{hp}/{max} +{temp}") } else { format!("{hp} / {max}") };
    p.text(hp_rect.left_center() + egui::vec2(29.0, -3.0), egui::Align2::LEFT_CENTER, label, egui::FontId::proportional(17.0), col);
    // how full, as a bar along the bottom
    let bar = egui::Rect::from_min_max(egui::pos2(hp_rect.left() + 8.0, hp_rect.bottom() - 8.0), egui::pos2(hp_rect.right() - 8.0, hp_rect.bottom() - 4.0));
    p.rect_filled(bar, 2.0, theme::LINE);
    let frac = if max > 0 { (hp as f32 / max as f32).clamp(0.0, 1.0) } else { 0.0 };
    p.rect_filled(egui::Rect::from_min_max(bar.min, egui::pos2(bar.left() + bar.width() * frac, bar.bottom())), 2.0, col);
    p.rect(ac_rect, theme::R_CTRL, theme::CARD, egui::Stroke::new(1.0_f32, theme::LINE), egui::StrokeKind::Inside);
    p.text(ac_rect.center() + egui::vec2(0.0, -11.0), egui::Align2::CENTER_CENTER, "AC", egui::FontId::proportional(10.5), theme::MUTED);
    p.text(ac_rect.center() + egui::vec2(0.0, 6.0), egui::Align2::CENTER_CENTER, ac.to_string(), egui::FontId::proportional(18.0), theme::TEXT);
    resp
}

/// What all the coins are worth, in gold pieces (1 pp = 10 gp, 1 ep = 1/2 gp,
/// 1 sp = 1/10 gp, 1 cp = 1/100 gp).
fn coins_total(c: &dnd_core::Currency) -> String {
    let cp = c.pp as i64 * 1000 + c.gp as i64 * 100 + c.ep as i64 * 50 + c.sp as i64 * 10 + c.cp as i64;
    let text = format!("{}.{:02}", cp / 100, cp % 100);
    format!("{} gp", text.trim_end_matches('0').trim_end_matches('.'))
}

/// The coins held, largest first, leaving out the kinds there are none of.
fn coins_line(c: &dnd_core::Currency) -> String {
    let parts: Vec<String> = [(c.pp, "pp"), (c.gp, "gp"), (c.ep, "ep"), (c.sp, "sp"), (c.cp, "cp")].iter().filter(|(n, _)| *n > 0).map(|(n, k)| format!("{n} {k}")).collect();
    if parts.is_empty() {
        "no coins".into()
    } else {
        parts.join(" · ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coins_add_up_in_gold() {
        let c = dnd_core::Currency { cp: 7, sp: 4, ep: 3, gp: 12, pp: 2 };
        // 20 + 12 + 1.5 + 0.4 + 0.07
        assert_eq!(coins_total(&c), "33.97 gp");
        assert_eq!(coins_line(&c), "2 pp · 12 gp · 3 ep · 4 sp · 7 cp");
        assert_eq!(coins_total(&dnd_core::Currency { gp: 5, sp: 5, ..Default::default() }), "5.5 gp");
        assert_eq!(coins_total(&dnd_core::Currency { gp: 10, ..Default::default() }), "10 gp");
        assert_eq!(coins_total(&dnd_core::Currency::default()), "0 gp");
        assert_eq!(coins_line(&dnd_core::Currency::default()), "no coins");
    }

    /// The Spells tab of a wizard's sheet while away from the DM: a tap on a
    /// spell's name opens its description.
    #[cfg(not(target_os = "android"))]
    #[test]
    fn spells_open_on_the_sheet_offline() {
        let dir = std::env::temp_dir().join(format!("dnd-player-test-sheet-spells-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let mut app = PlayerApp::with_context(&ctx, dir.clone());
        let lib = app.builder_lib.clone().expect("the standard content is built in");
        let mut ch = Character::new("thia", "Thia");
        ch.species = "elf".into();
        ch.classes = vec![dnd_core::ClassLevel { class: "wizard".into(), level: 1, ..Default::default() }];
        ch.spells.known = vec!["fire_bolt".into(), "magic_missile".into()];
        ch.spells.prepared = vec!["magic_missile".into()];
        app.sheet = Some(dnd_core::derive(&ch, &lib));
        app.character = Some(ch);
        app.screen = Screen::Sheet;
        app.tab = Tab::Spells;
        app.online = false;
        let size = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(420.0, 900.0));
        let mut draw = |app: &mut PlayerApp, events: Vec<egui::Event>| {
            let out = ctx.run(egui::RawInput { screen_rect: Some(size), events, ..Default::default() }, |ctx| show(app, ctx));
            let mut found: Vec<(String, egui::Pos2)> = Vec::new();
            for (_, node) in out.platform_output.accesskit_update.map(|u| u.nodes).unwrap_or_default() {
                if let (Some(l), Some(b)) = (node.label(), node.bounds()) {
                    found.push((l.to_string(), egui::pos2(b.x0 as f32 + 4.0, ((b.y0 + b.y1) / 2.0) as f32)));
                }
            }
            found
        };
        draw(&mut app, vec![]);
        let shown = draw(&mut app, vec![]);
        // Magic Missile is the second spell; its name sits left of its Cast button
        let mut casts: Vec<f32> = shown.iter().filter(|(l, _)| l == "Cast").map(|(_, p)| p.y).collect();
        casts.sort_by(|a, b| a.total_cmp(b));
        let p = egui::pos2(120.0, *casts.get(1).unwrap_or_else(|| panic!("two spells: {shown:?}")) - 8.0);
        let button = |pressed| egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        draw(&mut app, vec![egui::Event::PointerMoved(p), button(true)]);
        draw(&mut app, vec![button(false)]);
        assert_eq!(app.ui_state.spell_open, "magic_missile", "the description opens offline");
        draw(&mut app, vec![egui::Event::PointerMoved(p), button(true)]);
        draw(&mut app, vec![button(false)]);
        assert_eq!(app.ui_state.spell_open, "", "and closes again");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Away from the DM the dice still roll: a save on Stats and an attack on
    /// Combat show their result, marked as not sent; a rest stays locked.
    #[test]
    fn offline_the_sheet_still_rolls() {
        let dir = std::env::temp_dir().join(format!("dnd-player-test-offline-rolls-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let mut app = PlayerApp::with_context(&ctx, dir.clone());
        let lib = app.builder_lib.clone().expect("the standard content is built in");
        let mut ch = Character::new("brannoc", "Brannoc");
        ch.species = "human".into();
        ch.classes = vec![dnd_core::ClassLevel { class: "fighter".into(), level: 1, ..Default::default() }];
        ch.inventory.push(dnd_core::model::InventoryItem { item: "longsword".into(), qty: 1, equipped: true, ..Default::default() });
        app.sheet = Some(dnd_core::derive(&ch, &lib));
        app.character = Some(ch);
        app.screen = Screen::Sheet;
        app.online = false;
        let size = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(420.0, 900.0));
        let mut draw = |app: &mut PlayerApp, events: Vec<egui::Event>| {
            let out = ctx.run(egui::RawInput { screen_rect: Some(size), events, ..Default::default() }, |ctx| show(app, ctx));
            let mut found: Vec<(String, egui::Pos2)> = Vec::new();
            for (_, node) in out.platform_output.accesskit_update.map(|u| u.nodes).unwrap_or_default() {
                if let (Some(l), Some(b)) = (node.label(), node.bounds()) {
                    found.push((l.to_string(), egui::pos2(((b.x0 + b.x1) / 2.0) as f32, ((b.y0 + b.y1) / 2.0) as f32)));
                }
            }
            found
        };
        let mut tap = |app: &mut PlayerApp, starts: &str| {
            draw(app, vec![]);
            let shown = draw(app, vec![]);
            let p = shown.iter().find(|(l, _)| l.starts_with(starts)).unwrap_or_else(|| panic!("{starts} on the page: {shown:?}")).1;
            let button = |pressed| egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
            draw(app, vec![egui::Event::PointerMoved(p), button(true)]);
            draw(app, vec![button(false)]);
        };
        app.tab = Tab::Stats;
        tap(&mut app, "⏺ STR");
        let text = app.ui_state.result.as_ref().map(|r| r.2.clone()).expect("a save rolls offline");
        assert!(text.contains("save: 1d20 + 2") && text.ends_with("(not sent to the DM)"), "{text}");

        app.ui_state.result = None;
        app.mode = dnd_core::play::RollMode::Advantage;
        app.tab = Tab::Combat;
        tap(&mut app, "Hit ");
        let text = app.ui_state.result.as_ref().map(|r| r.2.clone()).expect("an attack rolls offline");
        assert!(text.contains("attack: 2d20kh1"), "with advantage: {text}");
        app.ui_state.result = None;
        tap(&mut app, "Dmg");
        assert!(app.ui_state.result.as_ref().is_some_and(|r| r.2.contains("damage")), "damage rolls too");
        let rested = app.status.clone();
        tap(&mut app, "☕ Short rest");
        assert_eq!(app.status, rested, "a rest stays locked offline");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Manual: a roll asks for the die (with advantage, each d20), and the
    /// number typed is used with the bonuses added. Cancel rolls nothing.
    #[test]
    fn manual_dice_are_typed_in() {
        let dir = std::env::temp_dir().join(format!("dnd-player-test-manual-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let mut app = PlayerApp::with_context(&ctx, dir.clone());
        let lib = app.builder_lib.clone().expect("the standard content is built in");
        let mut ch = Character::new("brannoc", "Brannoc");
        ch.species = "human".into();
        ch.classes = vec![dnd_core::ClassLevel { class: "fighter".into(), level: 1, ..Default::default() }];
        app.sheet = Some(dnd_core::derive(&ch, &lib));
        app.character = Some(ch);
        app.screen = Screen::Sheet;
        app.online = false;
        app.config.dice_source = crate::owndice::Source::Manual;
        let size = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(420.0, 900.0));
        let mut draw = |app: &mut PlayerApp, events: Vec<egui::Event>| {
            let out = ctx.run(egui::RawInput { screen_rect: Some(size), events, ..Default::default() }, |ctx| {
                show(app, ctx);
                crate::owndice::frame(app, ctx);
            });
            let mut found: Vec<(String, egui::Pos2)> = Vec::new();
            for (_, node) in out.platform_output.accesskit_update.map(|u| u.nodes).unwrap_or_default() {
                if let (Some(l), Some(b)) = (node.label(), node.bounds()) {
                    found.push((l.to_string(), egui::pos2(((b.x0 + b.x1) / 2.0) as f32, ((b.y0 + b.y1) / 2.0) as f32)));
                }
            }
            found
        };
        let mut tap = |app: &mut PlayerApp, starts: &str| {
            draw(app, vec![]);
            let shown = draw(app, vec![]);
            let p = shown.iter().find(|(l, _)| l.starts_with(starts)).unwrap_or_else(|| panic!("{starts} on the page: {shown:?}")).1;
            let button = |pressed| egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
            draw(app, vec![egui::Event::PointerMoved(p), button(true)]);
            draw(app, vec![button(false)]);
        };
        app.tab = Tab::Stats;
        tap(&mut app, "⏺ STR");
        assert!(app.ui_state.result.is_none(), "nothing rolled yet");
        assert_eq!(app.own.asking().map(|a| (a.dice(), a.about.clone())), Some(("d20".into(), "Strength save".into())));
        app.own.pending.as_mut().unwrap().input = "15".into();
        tap(&mut app, "Accept");
        let text = app.ui_state.result.as_ref().map(|r| r.2.clone()).expect("rolled");
        assert!(text.contains("= 17") && text.contains("[15]"), "15 + 2: {text}");

        // advantage: two d20s, one after the other
        app.ui_state.result = None;
        app.mode = dnd_core::play::RollMode::Advantage;
        tap(&mut app, "⏺ STR");
        app.own.pending.as_mut().unwrap().input = "3".into();
        tap(&mut app, "Accept");
        assert_eq!(app.own.pending.as_ref().map(|p| p.given.clone()), Some(vec![3]), "the second d20 next");
        app.own.pending.as_mut().unwrap().input = "19".into();
        tap(&mut app, "Accept");
        assert!(app.ui_state.result.as_ref().is_some_and(|r| r.2.contains("= 21")), "{:?}", app.ui_state.result);

        app.ui_state.result = None;
        tap(&mut app, "⏺ STR");
        tap(&mut app, "Cancel");
        assert!(app.own.pending.is_none() && app.ui_state.result.is_none(), "cancelled: nothing rolled");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A feature card opens and closes on a tap, also on a read-only
    /// (offline) sheet, and says where the feature came from.
    #[test]
    fn feature_cards_open_offline_and_name_their_origin() {
        let f = dnd_core::sheet::FeatureLine { name: "Arcane Recovery".into(), source: "Wizard".into(), level: 2, description: "Get slots back.".into(), uses: Some(1), recharge: "long rest".into(), ..Default::default() };
        assert_eq!(feature_origin(&f), "From Wizard · level 2 · 1× per long rest");
        let ctx = egui::Context::default();
        let mut rect = egui::Rect::NOTHING;
        let mut frame = |events: Vec<egui::Event>, rect: &mut egui::Rect| {
            let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 600.0))), events, ..Default::default() };
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.disable();
                    let top = ui.cursor().min;
                    feature_card(ui, &f);
                    *rect = egui::Rect::from_min_max(top, egui::pos2(ui.max_rect().right(), ui.cursor().min.y));
                });
            });
        };
        let open = || ctx.data(|d| d.get_temp::<bool>(egui::Id::new(("feature_card", "Arcane Recovery", "Wizard")))).unwrap_or(false);
        let mut tap = |rect: &mut egui::Rect| {
            frame(vec![], rect);
            let p = egui::pos2(rect.right() - 20.0, rect.top() + 10.0);
            let b = |pressed| egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
            frame(vec![egui::Event::PointerMoved(p), b(true)], rect);
            frame(vec![b(false)], rect);
        };
        tap(&mut rect);
        assert!(open(), "a tap at the card's edge opens it");
        tap(&mut rect);
        assert!(!open(), "and closes it");
    }
}
