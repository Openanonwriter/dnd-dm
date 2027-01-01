//! Overview: every campaign, every character, server, content health.

use crate::app::{DmApp, View};
use crate::ui::theme::{self, section};
use dnd_core::save;
use eframe::egui;
use std::path::PathBuf;
use std::time::Instant;

pub struct CharRow {
    pub id: String,
    /// The saved campaigns it is in.
    pub campaigns: Vec<String>,
}

#[derive(Default)]
pub struct DashState {
    pub campaigns: Vec<(String, PathBuf, String, usize)>,
    pub characters: Vec<CharRow>,
    pub scanned_at: Option<Instant>,
    pub filter: String,
    /// The roster character picked to add to the campaign, by id.
    pub add_pick: Option<String>,
}

fn rescan(app: &mut DmApp) {
    let mut campaigns = Vec::new();
    // which campaigns each character is in, by id
    let mut in_campaigns: std::collections::HashMap<String, Vec<String>> = Default::default();
    for (name, dir, saved) in save::list_campaigns(&app.paths.saves_dir) {
        let camp = save::load_campaign(&dir).ok();
        let title = camp.as_ref().map(|c| c.name.clone()).unwrap_or_else(|| name.clone());
        let ids: Vec<String> = camp.map(|c| c.roster.clone().unwrap_or_else(|| c.characters.iter().map(|ch| ch.id.clone()).collect())).unwrap_or_default();
        for id in &ids {
            in_campaigns.entry(id.clone()).or_default().push(title.clone());
        }
        campaigns.push((title, dir, saved, ids.len()));
    }
    // every character: the loaded campaign's and the rest of the roster
    let w = app.world.read().unwrap();
    let characters = w
        .campaign
        .characters
        .iter()
        .chain(w.roster.iter())
        .map(|ch| {
            CharRow {
                id: ch.id.clone(),
                campaigns: in_campaigns.remove(&ch.id).unwrap_or_default(),
            }
        })
        .collect();
    drop(w);
    app.dashboard.campaigns = campaigns;
    app.dashboard.characters = characters;
    app.dashboard.scanned_at = Some(Instant::now());
}

/// The file in saves/ naming the campaign picked last on the dashboard:
/// its folder name, or empty for none.
fn remembered_path(saves_dir: &std::path::Path) -> PathBuf {
    saves_dir.join("current.txt")
}

/// The campaign picked last: `None` if nothing was picked yet, `Some("")`
/// for no campaign, else its folder name in saves/.
pub fn remembered(saves_dir: &std::path::Path) -> Option<String> {
    std::fs::read_to_string(remembered_path(saves_dir)).ok().map(|t| t.trim().to_string())
}

pub fn remember(app: &DmApp, dir: Option<&std::path::Path>) {
    if app.no_save || app.campaign_dir.is_some() {
        return;
    }
    let name = dir.and_then(|d| d.file_name()).map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let _ = std::fs::create_dir_all(&app.paths.saves_dir);
    let _ = std::fs::write(remembered_path(&app.paths.saves_dir), name);
}

/// Save what the running campaign has changed before another takes its place.
fn save_before_switching(app: &mut DmApp) {
    crate::ui::content::flush_all(app);
    let rev = app.world.read().unwrap().revision;
    if rev != app.saved_revision && !app.no_save {
        if let Err(e) = crate::ui::campaign::save_quiet(app) {
            app.set_status(format!("Save failed: {e:#}"), true);
        }
    }
}

/// Run no campaign: the campaign pages wait until one is picked.
fn close_campaign(app: &mut DmApp) {
    save_before_switching(app);
    {
        let mut w = app.world.write().unwrap();
        let port = w.campaign.settings.port;
        // the setting that was open stays open, to keep working on it
        let setting = w.campaign.setting.clone();
        w.replace_campaign(dnd_core::Campaign::new(""));
        w.campaign.settings.port = port;
        w.campaign.setting = setting;
    }
    let rev = app.world.read().unwrap().revision;
    app.saved_revision = rev;
    app.seen_revision = rev;
    app.no_campaign = true;
    app.characters.selected = None;
    app.encounter.selected = None;
    remember(app, None);
    app.set_status("No campaign running", false);
}

/// What the campaign pages show while no campaign runs.
pub fn no_campaign(app: &mut DmApp, ui: &mut egui::Ui) {
    ui.add_space(40.0);
    ui.vertical_centered(|ui| {
        ui.heading(theme::accent("No campaign running"));
        ui.label(theme::muted("This page belongs to a campaign. Pick one on the Dashboard to use it."));
        ui.add_space(8.0);
        if ui.add(theme::primary("Go to the Dashboard")).clicked() {
            app.view = View::Dashboard;
        }
    });
}

pub fn load_campaign(app: &mut DmApp, dir: &std::path::Path, select_char: Option<String>) {
    save_before_switching(app);
    match save::load_campaign_with_roster(dir, &app.paths.characters_dir) {
        Ok(c) => {
            let name = c.name.clone();
            app.no_campaign = false;
            remember(app, Some(dir));
            {
                let mut w = app.world.write().unwrap();
                w.replace_campaign(c);
                // a session does not outlive the app: the DM starts it again
                w.campaign.settings.game_live = false;
                w.touch();
            }
            let rev = app.world.read().unwrap().revision;
            app.saved_revision = rev; // freshly loaded == saved
            app.seen_revision = rev;
            app.characters.selected = select_char;
            app.encounter.selected = None;
            app.set_status(format!("Loaded '{name}'"), false);
            if app.characters.selected.is_some() {
                app.view = View::Characters;
            }
        }
        Err(e) => app.set_status(format!("Load failed: {e:#}"), true),
    }
}

/// Every phone/PC that joined by name, with a drop-down to hand it a character.
fn players_section(app: &mut DmApp, ui: &mut egui::Ui) {
    section(ui, "Players at the table");
    struct Row {
        id: String,
        name: String,
        character: Option<String>,
        online: bool,
        last_seen: String,
        rolled: Vec<i32>,
        made: bool,
    }
    let (rows, chars, live) = {
        let w = app.world.read().unwrap();
        let mut rows: Vec<Row> = w
            .campaign
            .devices
            .iter()
            .map(|d| Row {
                id: d.id.clone(),
                name: d.name.clone(),
                character: w.campaign.device_character(&d.id).map(|c| c.id.clone()),
                online: w.device_online(&d.id),
                last_seen: d.last_seen.clone(),
                rolled: d.rolled.clone(),
                made: !d.made.is_empty() && d.made == d.character,
            })
            .collect();
        // online first, waiting-for-a-character first within that
        rows.sort_by_key(|r| (!r.online, r.character.is_some(), r.name.to_lowercase()));
        let chars: Vec<(String, String)> = w.campaign.characters.iter().map(|c| (c.id.clone(), c.name.clone())).collect();
        (rows, chars, w.campaign.settings.game_live)
    };

    // between sessions players build their own characters; during one the DM hands them out
    let frame = if live { theme::card_hi() } else { theme::card() };
    frame.show(ui, |ui| {
        ui.horizontal(|ui| {
            if live {
                ui.label(egui::RichText::new("⏺ Game in progress").color(theme::GOOD).strong().size(15.0));
            } else {
                ui.label(egui::RichText::new("○ Between sessions").strong().size(15.0));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let label = if live { "⏹ End game" } else { "▶ Start game" };
                let tip = if live { "Players can make new characters again; the ones that have played stay locked" } else { "Locks every character in the campaign: from then on players change only their story, photo, hit points and spell slots, and can spend coins and items" };
                if ui.add(theme::primary(label)).on_hover_text(tip).clicked() {
                    app.world.write().unwrap().set_game_live(!live);
                    if !live {
                        // the DM's notes are what the session starts from
                        app.campaign.sessions.start_game();
                        app.campaign.tab = crate::ui::campaign::Tab::Notes;
                        app.view = crate::app::View::Campaign;
                    }
                }
            });
        });
        // under the buttons, so it wraps in a narrow column instead of running beneath them
        ui.label(theme::muted(if live { "Characters are locked, and players can't make new ones now. Give anyone without one a character below. To unlock one, or give a level, open it on the Characters screen." } else { "Players can build a character in their app and upload it; it becomes theirs automatically." }).small());
    });

    // a rest variant says how long each rest takes
    let variant = app.world.read().unwrap().rest_variant().cloned();
    ui.horizontal_wrapped(|ui| {
        for (label, long) in [("🌙 Long rest (party)", true), ("☕ Short rest (party)", false)] {
            let took = variant.as_ref().map(|v| if long { v.long.clone() } else { v.short.clone() }).filter(|t| !t.is_empty());
            let label = match &took { Some(t) => format!("{label} · {t}"), None => label.to_string() };
            let tip = match &variant { Some(v) => format!("Every character: hit points, spell slots and features come back as the rules say. {} ({}): {}", v.name, v.page, v.note), None => "Every character: hit points, spell slots and features come back as the rules say".to_string() };
            if ui.button(label).on_hover_text(tip).clicked() {
                let mut w = app.world.write().unwrap();
                let ids: Vec<String> = w.campaign.characters.iter().map(|c| c.id.clone()).collect();
                // the dead (and, for a long rest, anyone at 0 HP) don't rest
                let skipped: Vec<String> = ids.iter().filter_map(|id| w.rest(id, long).err()).collect();
                // a long rest of days: the calendar moves on
                let days = if long { w.rest_days() } else { 0 };
                drop(w);
                if !skipped.is_empty() {
                    app.set_status(skipped.join(" "), true);
                } else if days > 0 {
                    app.set_status(format!("The party rested {days} days"), false);
                }
            }
        }
        let fare = {
            let mut w = app.world.write().unwrap();
            super::rules_more::fare_menu(ui, &mut w)
        };
        if let Some(line) = fare {
            app.set_status(line, false);
        }
        if ui.button("✨ Auto-assign by name").on_hover_text("Give each unassigned device the character whose Player (or character) name matches the device's name").clicked() {
            let n = {
                let mut w = app.world.write().unwrap();
                let n = w.campaign.auto_assign_devices();
                if n > 0 {
                    w.touch();
                }
                n
            };
            app.set_status(if n == 0 { "No matching names found".to_string() } else { format!("Assigned {n} device(s)") }, n == 0);
        }
    });

    if rows.is_empty() {
        let hint = if app.server.is_some() {
            "Nobody has joined yet. Players open dnd-player, type their name and connect; they show up here."
        } else {
            "Start the server, then players open dnd-player, type their name and connect; they show up here."
        };
        ui.label(theme::muted(hint));
        return;
    }

    let mut assign: Option<(String, Option<String>)> = None;
    let mut forget: Option<String> = None;
    let mut reroll: Option<String> = None;
    for r in &rows {
        let waiting = r.online && r.character.is_none();
        let frame = if waiting { theme::card_hi() } else { theme::card() };
        frame.show(ui, |ui| {
            ui.horizontal(|ui| {
                let (dot, col, tip) = if r.online { ("⏺", theme::GOOD, "connected".to_string()) } else { ("○", theme::MUTED, format!("offline · last seen {}", r.last_seen)) };
                ui.label(egui::RichText::new(dot).color(col)).on_hover_text(tip);
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new(&r.name).strong().size(15.0));
                    let short = &r.id[..r.id.len().min(4)];
                    let state = if waiting && live { "waiting for a character" } else if waiting { "no character yet (can make one)" } else if r.online { "online" } else { "offline" };
                    let made = if r.made { " · made by the player" } else { "" };
                    ui.label(theme::muted(format!("{state}{made} · device {short}")).small());
                    if !r.rolled.is_empty() {
                        ui.horizontal(|ui| {
                            ui.label(theme::muted(format!("rolled {}", r.rolled.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(", "))).small());
                            if ui.button("↻").on_hover_text("Throw these rolls away so the player can roll again").clicked() {
                                reroll = Some(r.id.clone());
                            }
                        });
                    }
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("✖").on_hover_text("Forget this device (it can join again)").clicked() {
                        forget = Some(r.id.clone());
                    }
                    let current = r.character.as_ref().and_then(|cid| chars.iter().find(|(id, _)| id == cid)).map(|(_, n)| n.clone()).unwrap_or_else(|| "— no character —".to_string());
                    egui::ComboBox::from_id_salt(("seat", &r.id)).selected_text(current).width(180.0).show_ui(ui, |ui| {
                        if ui.selectable_label(r.character.is_none(), "— no character —").clicked() && r.character.is_some() {
                            assign = Some((r.id.clone(), None));
                        }
                        for (cid, cname) in &chars {
                            let holder = rows.iter().find(|o| o.id != r.id && o.character.as_deref() == Some(cid.as_str()));
                            let label = match holder {
                                Some(h) => format!("{cname}  (now: {})", h.name),
                                None => cname.clone(),
                            };
                            if ui.selectable_label(r.character.as_deref() == Some(cid.as_str()), label).clicked() && r.character.as_deref() != Some(cid.as_str()) {
                                assign = Some((r.id.clone(), Some(cid.clone())));
                            }
                        }
                    });
                });
            });
        });
    }
    if chars.is_empty() {
        ui.label(theme::muted("Create characters on the Characters tab, then assign them here.").small());
    }

    if let Some((dev, ch)) = assign {
        let mut w = app.world.write().unwrap();
        // one device per character: giving it to someone new takes it from the old holder
        if let Some(cid) = &ch {
            let others: Vec<String> = w.campaign.devices.iter().filter(|d| d.id != dev && d.character == *cid).map(|d| d.id.clone()).collect();
            for o in others {
                w.campaign.assign_device(&o, None);
            }
        }
        w.campaign.assign_device(&dev, ch.as_deref());
        w.touch();
    }
    if let Some(dev) = reroll {
        let mut w = app.world.write().unwrap();
        if let Some(d) = w.campaign.devices.iter_mut().find(|d| d.id == dev) {
            d.rolled.clear();
        }
        w.touch();
    }
    if let Some(dev) = forget {
        let mut w = app.world.write().unwrap();
        w.campaign.forget_device(&dev);
        w.presence.remove(&dev);
        w.touch();
    }
}

/// The setting of the campaign, or giving it one. Nothing without a campaign.
fn setting_section(app: &mut DmApp, ui: &mut egui::Ui) {
    if app.no_campaign {
        ui.label(theme::muted("Pick a campaign to see its setting."));
        return;
    }
    let (id, name) = {
        let w = app.world.read().unwrap();
        (w.campaign.setting.clone(), w.setting.as_ref().map(|s| s.name.clone()))
    };
    if !id.is_empty() {
        let name = name.unwrap_or_else(|| format!("{id} (missing)"));
        if ui.button(format!("🌍 {name}")).on_hover_text("Open it on the Setting page, where the campaign can change to another too").clicked() {
            app.view = View::Setting;
        }
        return;
    }
    ui.label(theme::muted("This campaign has no setting: a world with its own calendar, people, places and history."));
    let settings = save::list_settings(&app.paths.settings_dir);
    let mut pick = None;
    ui.horizontal_wrapped(|ui| {
        if !settings.is_empty() {
            egui::ComboBox::from_id_salt("dash_setting").selected_text("Add a setting").width(200.0).show_ui(ui, |ui| {
                for (id, name) in &settings {
                    if ui.selectable_label(false, name).clicked() {
                        pick = Some(id.clone());
                    }
                }
            });
        }
        if ui.button("➕ New setting").clicked() {
            crate::ui::setting::start_adding(app);
            app.view = View::Setting;
        }
    });
    if let Some(id) = pick {
        crate::ui::setting::switch_to(app, &id);
    }
}

/// The modules the campaign runs and where the party is in each, and adding
/// one. Nothing without a campaign.
fn module_section(app: &mut DmApp, ui: &mut egui::Ui) {
    if app.no_campaign {
        ui.label(theme::muted("Pick a campaign to see its module."));
        return;
    }
    let mut open = None;
    let mut add = None;
    {
        let w = app.world.read().unwrap();
        for r in &w.campaign.modules {
            ui.horizontal_wrapped(|ui| {
                if ui.button(format!("🗺 {}", r.name)).on_hover_text("Open it where the party is, on DM Tools").clicked() {
                    open = Some(r.module.clone());
                }
                let at = match w.module_guide(&r.module) {
                    Some(g) => {
                        let done = g.pages.iter().filter(|p| r.mark(&p.id) == Some(dnd_core::modules::Mark::Done)).count();
                        let at = g.page(&r.at).map(|p| format!("at {} · ", crate::ui::guide::title_of(p))).unwrap_or_default();
                        format!("{at}{done} of {} done", g.pages.len())
                    }
                    None => "not in your books any more".into(),
                };
                ui.label(theme::muted(at));
            });
        }
        if w.campaign.modules.is_empty() {
            ui.label(theme::muted("This campaign runs no module: an adventure from a book, or a guide of yours."));
        }
        let more = w.modules_to_open();
        if !more.is_empty() {
            egui::ComboBox::from_id_salt("dash_module").selected_text("Add a module").width(200.0).show_ui(ui, |ui| {
                for (id, name, book) in &more {
                    if ui.selectable_label(false, name).on_hover_text(book).clicked() {
                        add = Some(id.clone());
                    }
                }
            });
        } else if w.campaign.modules.is_empty() {
            ui.label(theme::muted("There are none to add yet: write one on the Guide screen.").small());
        }
    }
    if let Some(id) = add {
        app.world.write().unwrap().open_module(&id);
    }
    if let Some(id) = open {
        crate::ui::campaign_files::follow(app, crate::ui::setting::LinkClick::Page(format!("{id}/")));
    }
}

pub fn show(app: &mut DmApp, ui: &mut egui::Ui) {
    let stale = app.dashboard.scanned_at.map(|t| t.elapsed().as_secs() > 15).unwrap_or(true);
    if stale || app.saved_revision != app.seen_revision && app.dashboard.scanned_at.map(|t| t.elapsed().as_secs() > 3).unwrap_or(true) {
        rescan(app);
    }

    crate::ui::theme::edge_scroll(ui, egui::ScrollArea::vertical(), |ui| {
        let (name, pcs, enc_active, enc_round, enc_n, rev, log_len, join, port) = {
            let w = app.world.read().unwrap();
            (
                w.campaign.name.clone(),
                w.campaign.characters.len(),
                w.campaign.encounter.active,
                w.campaign.encounter.round,
                w.campaign.encounter.combatants.len(),
                w.revision,
                w.campaign.log.len(),
                w.campaign.settings.join_code.clone(),
                w.campaign.settings.port,
            )
        };
        ui.horizontal(|ui| {
            ui.heading(theme::accent("Dashboard"));
            ui.label(theme::muted(format!("· {} · revision {rev}", app.paths.root.display())))
                .on_hover_text(format!("config: {}", app.paths.config_path.display()));
        });
        ui.horizontal_wrapped(|ui| {
            if app.no_campaign {
                theme::stat(ui, "Current campaign", "None", "pick one under Campaigns");
            } else {
                theme::stat(ui, "Current campaign", &name, &format!("{pcs} characters"));
                theme::stat(ui, "Encounter", if enc_active { "running" } else { "idle" }, &if enc_active { format!("round {enc_round}, {enc_n} combatants") } else { format!("{enc_n} combatants staged") });
            }
            match &app.server {
                Some(h) => {
                    let ip = app.ips.first().map(|s| s.split(' ').next().unwrap_or(s).to_string()).unwrap_or_else(|| "127.0.0.1".into());
                    theme::stat(ui, "Server", "ON", &format!("http://{ip}:{}", h.addr.port()));
                }
                None => theme::stat(ui, "Server", "OFF", &format!("port {port}")),
            }
            if !app.no_campaign {
                let w = app.world.read().unwrap();
                let online = w.campaign.devices.iter().filter(|d| w.device_online(&d.id)).count();
                let waiting = w.campaign.devices.iter().filter(|d| w.device_online(&d.id) && w.campaign.device_character(&d.id).is_none()).count();
                let sub = if waiting > 0 { format!("{waiting} waiting for a character") } else { format!("{} devices known", w.campaign.devices.len()) };
                theme::stat(ui, "Players", &format!("{online} online"), &sub);
            }
            theme::stat(ui, "Campaigns on disk", &app.dashboard.campaigns.len().to_string(), &format!("{} characters total", app.dashboard.characters.len()));
            if !app.no_campaign {
                theme::stat(ui, "Log entries", &log_len.to_string(), if join.is_empty() { "no join code" } else { "join code set" });
            }
        });

        // two columns side by side, or one under the other in a narrow window
        let n_cols = if ui.available_width() < 820.0 { 1 } else { 2 };
        ui.columns(n_cols, |cols| {
            // ---------------- campaigns
            let ui = &mut cols[0];
            section(ui, "Campaigns");
            let rows = app.dashboard.campaigns.clone();
            // the running campaign's folder
            let current: Option<PathBuf> = if app.no_campaign {
                None
            } else {
                let slug = dnd_core::Character::slug(&app.world.read().unwrap().campaign.name);
                Some(app.campaign_dir.clone().unwrap_or_else(|| app.paths.saves_dir.join(slug)))
            };
            let shown = match &current {
                None => "None".to_string(),
                Some(d) => rows.iter().find(|r| r.1 == *d).map(|r| r.0.clone()).unwrap_or_else(|| app.world.read().unwrap().campaign.name.clone()),
            };
            let mut pick: Option<Option<PathBuf>> = None;
            ui.horizontal(|ui| {
                ui.label("Running");
                egui::ComboBox::from_id_salt("dash_campaign").selected_text(egui::RichText::new(shown).strong()).width(260.0).show_ui(ui, |ui| {
                    if ui.selectable_label(current.is_none(), "None").on_hover_text("No campaign: the Campaign, Encounters and Map pages wait until one is picked").clicked() && current.is_some() {
                        pick = Some(None);
                    }
                    for (title, dir, saved, n) in &rows {
                        let here = current.as_ref() == Some(dir);
                        let when = saved.split('T').next().unwrap_or(saved);
                        if ui.selectable_label(here, title).on_hover_text(format!("{n} characters · saved {when}")).clicked() && !here {
                            pick = Some(Some(dir.clone()));
                        }
                    }
                });
                if let Some(d) = &current {
                    if ui.button("Open folder").on_hover_text("Open this campaign's save folder in File Explorer").clicked() {
                        let _ = open::that(d);
                    }
                }
                if ui.button("⟳").on_hover_text("Look for saved campaigns again").clicked() {
                    rescan(app);
                }
            });
            match pick {
                Some(Some(dir)) => load_campaign(app, &dir, None),
                Some(None) => close_campaign(app),
                None => {}
            }
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.add(crate::ui::theme::line_edit(&mut app.campaign.new_name).hint_text("new campaign name").desired_width(200.0));
                if ui.button("➕ New campaign").clicked() && !app.campaign.new_name.trim().is_empty() {
                    save_before_switching(app);
                    let nm = app.campaign.new_name.trim().to_string();
                    {
                        let mut w = app.world.write().unwrap();
                        let port = w.campaign.settings.port;
                        w.replace_campaign(dnd_core::Campaign::new(nm.clone()));
                        w.campaign.settings.port = port;
                        w.touch();
                    }
                    app.characters.selected = None;
                    app.campaign.new_name.clear();
                    app.no_campaign = false;
                    let slug = dnd_core::Character::slug(&nm);
                    remember(app, Some(&app.paths.saves_dir.join(slug)));
                    app.set_status(format!("New campaign '{nm}' (autosaves to saves/)"), false);
                }
            });
            // ---------------- what the campaign is played in, and runs
            section(ui, "Setting");
            setting_section(app, ui);
            section(ui, "Module");
            module_section(app, ui);

            // ---------------- server
            section(ui, "Players connect to");
            ui.horizontal_wrapped(|ui| {
                if app.server.is_some() {
                    if ui.button("⏹ Stop server").clicked() {
                        app.stop_server();
                    }
                } else if ui.add(theme::primary("▶ Start server")).clicked() {
                    app.start_server();
                }
                ui.label(theme::muted("Join code"));
                let mut code = join.clone();
                if ui.add(crate::ui::theme::line_edit(&mut code).desired_width(90.0).hint_text("optional")).on_hover_text("Players need this to save changes").changed() {
                    let mut w = app.world.write().unwrap();
                    w.campaign.settings.join_code = code;
                    w.touch();
                }
                ui.label(theme::muted("DM code"));
                let mut dm = app.world.read().unwrap().campaign.settings.dm_code.clone();
                if ui.add(crate::ui::theme::line_edit(&mut dm).desired_width(90.0).hint_text("off")).on_hover_text("Required for remote DM tools (/api/dm/*). Empty = disabled").changed() {
                    let mut w = app.world.write().unwrap();
                    w.campaign.settings.dm_code = dm;
                    w.touch();
                }
                if ui.button("Rules for players…").on_hover_text("What players may do in this campaign (pick their character, move their token, break the rules…) is on the Campaign tab").clicked() {
                    app.view = crate::app::View::Campaign;
                }
            });
            if app.server.is_some() {
                for ip in &app.ips {
                    let addr = ip.split(' ').next().unwrap_or(ip);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(egui::RichText::new(format!("http://{addr}:{port}")).monospace().color(theme::ORANGE));
                        ui.label(theme::muted(ip.split(' ').skip(1).collect::<Vec<_>>().join(" ")).small());
                        if ui.button("copy").clicked() {
                            ui.ctx().copy_text(format!("http://{addr}:{port}"));
                        }
                    });
                }
                if !app.server_error.is_empty() {
                    ui.colored_label(theme::BAD, &app.server_error);
                }
            }

            // ---------------- content health
            section(ui, "Content packs");
            let (packs, warnings) = {
                let w = app.world.read().unwrap();
                (w.library.packs.clone(), w.library.warnings.clone())
            };
            for p in packs.iter().filter(|p| !p.nested) {
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new(&p.name).strong());
                    ui.label(theme::muted(p.path.display().to_string()).small());
                    if ui.button("folder").clicked() {
                        let _ = open::that(&p.path);
                    }
                });
                // a pack's licence (the base pack's SRD attribution) goes wherever the pack is shown
                if !p.license.trim().is_empty() {
                    // left-aligned: this column is justified, which would stretch the letter spacing
                    ui.with_layout(egui::Layout::top_down(egui::Align::LEFT), |ui| {
                        ui.label(theme::muted(p.license.trim()).small());
                    });
                }
            }
            ui.horizontal(|ui| {
                if ui.button("⟳ Reload content").clicked() {
                    app.world.write().unwrap().reload_content();
                    app.set_status("Content reloaded", false);
                }
                if ui.button("Open Content tab").clicked() {
                    app.view = View::Content;
                }
            });
            if !warnings.is_empty() {
                ui.collapsing(egui::RichText::new(format!("⚠ {} content warning(s)", warnings.len())).color(theme::ORANGE), |ui| {
                    for wmsg in &warnings {
                        ui.colored_label(theme::ORANGE, wmsg);
                    }
                });
            }

            // ---------------- characters (all campaigns)
            let ui = &mut cols[n_cols - 1];
            if app.no_campaign {
                // nothing runs: the characters are all on the Characters page
                section(ui, "Characters");
                let n = app.world.read().unwrap().roster.len();
                ui.label(theme::muted(format!("{n} characters saved. With no campaign running they can still be made and edited on the Characters page.")));
                if ui.button("Open Characters tab").clicked() {
                    app.view = View::Characters;
                }
                return;
            }
            players_section(app, ui);
            section(ui, "Characters in this campaign");
            ui.horizontal_wrapped(|ui| {
                ui.label(theme::accent("🔍"));
                ui.add(crate::ui::theme::line_edit(&mut app.dashboard.filter).desired_width(200.0).hint_text("name, player, class"));
                if ui.button("Open Characters tab").clicked() {
                    app.view = View::Characters;
                }
            });
            // the loaded campaign's own characters, as they are now (not as last saved)
            let f = app.dashboard.filter.to_lowercase();
            let rows: Vec<(String, String, String, String, String)> = {
                let w = app.world.read().unwrap();
                w.campaign
                    .characters
                    .iter()
                    .map(|ch| {
                        let s = dnd_core::derive(ch, &w.library);
                        (ch.id.clone(), ch.name.clone(), ch.player.clone(), format!("{} · {} · L{}", s.species, s.class_line, s.level), format!("{}/{}", s.hp_current, s.hp_max))
                    })
                    .filter(|(_, name, player, summary, _)| f.is_empty() || name.to_lowercase().contains(&f) || player.to_lowercase().contains(&f) || summary.to_lowercase().contains(&f))
                    .collect()
            };
            if rows.is_empty() {
                ui.label(theme::muted(if f.is_empty() { "No characters in this campaign yet. Add one below, or create one on the Characters tab." } else { "No character here matches." }));
            }
            let mut open_char: Option<String> = None;
            for (id, name, player, summary, hp) in rows {
                theme::card().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(&name).strong().size(15.0));
                                if !player.is_empty() {
                                    ui.label(theme::muted(format!("({player})")));
                                }
                            });
                            ui.label(theme::muted(&summary).small());
                            ui.label(theme::muted(format!("HP {hp}")).small());
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.add(theme::primary("Open")).clicked() {
                                open_char = Some(id.clone());
                            }
                        });
                    });
                });
            }
            if let Some(id) = open_char {
                app.characters.selected = Some(id);
                app.view = View::Characters;
            }
            add_character(app, ui);

            // NPCs travelling with the party, with the loyalty only the DM sees
            // (name, score, band and whether it warns)
            type Travelling = (String, String, Option<(String, bool)>);
            let travelling: Vec<Travelling> = {
                let w = app.world.read().unwrap();
                let names = |id: &str| w.setting.as_ref().and_then(|s| s.entity(id)).map(|e| e.name.clone()).unwrap_or_else(|| id.to_string());
                if w.campaign.settings.loyalty {
                    w.campaign.loyalty.keys().filter_map(|id| w.loyalty_of(id).map(|(s, m, b)| (names(id), format!("{s} / {m}"), b.map(|b| (b.name.clone(), b.warn))))).collect()
                } else {
                    Vec::new()
                }
            };
            if !travelling.is_empty() {
                section(ui, "Travelling with the party");
                ui.label(theme::muted("🔒 Loyalty: only you see it. Change it on their card in the Setting.").small());
                for (name, score, band) in travelling {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(name).strong());
                        ui.label(score);
                        match band {
                            Some((b, true)) => {
                                ui.colored_label(theme::ORANGE, b);
                            }
                            Some((b, false)) => {
                                ui.label(theme::muted(b));
                            }
                            None => {}
                        }
                    });
                }
            }

            section(ui, "Recent log");
            let log: Vec<String> = {
                let w = app.world.read().unwrap();
                w.campaign.log.iter().rev().take(12).map(|l| format!("{}  {}", l.time, l.text)).collect()
            };
            for l in log {
                ui.label(egui::RichText::new(l).monospace().small());
            }
        });
    });
}

/// A character from the roster brought into this campaign: a drop-down of
/// every character that isn't in it. The character itself joins, not a copy.
fn add_character(app: &mut DmApp, ui: &mut egui::Ui) {
    let others: Vec<(String, String)> = {
        let w = app.world.read().unwrap();
        w.roster
            .iter()
            .map(|ch| {
                let s = dnd_core::derive(ch, &w.library);
                let camps = app.dashboard.characters.iter().find(|r| r.id == ch.id).map(|r| r.campaigns.join(", ")).unwrap_or_default();
                let place = if camps.is_empty() { "no campaign".to_string() } else { camps };
                (ch.id.clone(), format!("{} · {} · L{} ({place})", ch.name, s.class_line, s.level))
            })
            .collect()
    };
    if app.dashboard.add_pick.as_ref().map(|p| !others.iter().any(|(id, _)| id == p)).unwrap_or(false) {
        app.dashboard.add_pick = None;
    }
    let shown = app
        .dashboard
        .add_pick
        .as_ref()
        .and_then(|p| others.iter().find(|(id, _)| id == p))
        .map(|(_, l)| l.clone())
        .unwrap_or_else(|| if others.is_empty() { "every character is in this campaign".into() } else { "pick a character".into() });
    ui.add_space(4.0);
    egui::ComboBox::from_id_salt("dash_add_char").selected_text(shown).width(ui.available_width()).show_ui(ui, |ui| {
        for (id, label) in &others {
            ui.selectable_value(&mut app.dashboard.add_pick, Some(id.clone()), label);
        }
    });
    let go = ui.horizontal(|ui| ui.add_enabled(app.dashboard.add_pick.is_some(), theme::primary("➕ Add Character to Campaign")).clicked()).inner;
    if go {
        if let Some(id) = app.dashboard.add_pick.take() {
            let mut w = app.world.write().unwrap();
            let name = w.roster.iter().find(|c| c.id == id).map(|c| c.name.clone()).unwrap_or_default();
            if w.join_campaign(&id) {
                drop(w);
                app.set_status(format!("{name} joined the campaign"), false);
            }
        }
    }
}
