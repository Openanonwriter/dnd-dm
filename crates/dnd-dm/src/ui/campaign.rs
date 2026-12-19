use crate::app::DmApp;
use crate::ui::heading;
use crate::ui::theme;
use dnd_core::model::Campaign;
use dnd_core::save;
use eframe::egui;

#[derive(Default)]
pub struct CampaignState {
    pub save_as: String,
    pub new_name: String,
    pub confirm_new: bool,
    pub setting: crate::ui::setting::SettingUi,
    pub tab: Tab,
    /// The campaign notes are being written (else read, links clickable).
    notes_editing: bool,
    /// A `[[link]]` being typed in the notes.
    notes_complete: Option<crate::ui::setting::Complete>,
}

/// The Campaign page's tabs.
#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    /// Name, saving, rules for players, content packs, log.
    #[default]
    Game,
    /// The DM's notes for the campaign.
    Notes,
    /// Every character in the campaign at a glance.
    Sheets,
}

/// The folder the campaign is saved in, when it has one (a name, and a
/// campaign open).
pub fn campaign_dir(app: &DmApp) -> Option<std::path::PathBuf> {
    if app.no_campaign {
        return None;
    }
    if let Some(d) = &app.campaign_dir {
        return Some(d.clone());
    }
    let name = dnd_core::Character::slug(&app.world.read().unwrap().campaign.name);
    (!name.is_empty()).then(|| app.paths.saves_dir.join(name))
}

/// Save to `saves/<slug of campaign name>/`. Used by autosave.
pub fn save_quiet(app: &mut DmApp) -> anyhow::Result<std::path::PathBuf> {
    if app.no_campaign && !app.no_save {
        // no campaign to save: only the characters (edited on the Characters
        // page) and the setting open on the Setting page
        save::save_roster(&app.world.read().unwrap().roster, &app.paths.characters_dir)?;
        crate::ui::setting::save_if_changed(app)?;
        return Ok(app.paths.characters_dir.clone());
    }
    let name = {
        let w = app.world.read().unwrap();
        dnd_core::Character::slug(&w.campaign.name)
    };
    if name.is_empty() {
        anyhow::bail!("campaign has no name");
    }
    if app.no_save {
        anyhow::bail!("this run doesn't save (picture-taking mode)");
    }
    let dir = app.campaign_dir.clone().unwrap_or_else(|| app.paths.saves_dir.join(&name));
    let mut w = app.world.write().unwrap();
    save::save_campaign_with_roster(&mut w.campaign, &dir, &app.paths.characters_dir)?;
    // characters out of the campaign are saved too: the DM edits them on the Characters tab
    save::save_roster(&w.roster, &app.paths.characters_dir)?;
    drop(w);
    crate::ui::setting::save_if_changed(app)?;
    Ok(dir)
}

pub fn save_current(app: &mut DmApp) {
    match save_quiet(app) {
        Ok(dir) => {
            let rev = app.world.read().unwrap().revision;
            app.saved_revision = rev;
            app.set_status(format!("Saved to {}", dir.display()), false);
        }
        Err(e) => app.set_status(format!("Save failed: {e:#}"), true),
    }
}

pub fn show(app: &mut DmApp, ui: &mut egui::Ui) {
    let mut area = egui::ScrollArea::vertical();
    // DND_DM_SCROLL=<points> starts scrolled down (screenshots)
    if let Some(y) = std::env::var("DND_DM_SCROLL").ok().and_then(|v| v.parse::<f32>().ok()) {
        area = area.vertical_scroll_offset(y);
    }
    ui.horizontal(|ui| {
        for (t, l) in [(Tab::Game, "Game settings"), (Tab::Notes, "Campaign notes"), (Tab::Sheets, "Player sheets")] {
            crate::ui::theme::choice(ui, &mut app.campaign.tab, t, l);
        }
    });
    ui.separator();
    match app.campaign.tab {
        Tab::Game => {}
        Tab::Notes => return notes_tab(app, ui),
        Tab::Sheets => return sheets_tab(app, ui),
    }
    crate::ui::theme::edge_scroll(ui, area, |ui| {
        heading(ui, "Current campaign");
        {
            let mut w = app.world.write().unwrap();
            let mut changed = false;
            let has_setting = w.setting.is_some();
            ui.horizontal(|ui| {
                ui.label("Name");
                changed |= ui.add(crate::ui::theme::line_edit(&mut w.campaign.name).desired_width(300.0)).changed();
                // a campaign in a setting keeps its date in the setting's calendar (below)
                if !has_setting {
                    ui.label("In-game date/time");
                    changed |= ui.add(crate::ui::theme::line_edit(&mut w.campaign.game_time).desired_width(220.0)).changed();
                }
            });
            ui.label("Description");
            changed |= ui.add(egui::TextEdit::multiline(&mut w.campaign.description).desired_rows(2).desired_width(f32::INFINITY)).changed();
            ui.label(egui::RichText::new(format!("Created {} · last saved {}", w.campaign.created, w.campaign.saved)).weak().small());
            if changed {
                w.touch();
            }
        }
        ui.horizontal(|ui| {
            if ui.button("💾 Save").clicked() {
                save_current(app);
            }
            ui.label("Save as:");
            ui.add(crate::ui::theme::line_edit(&mut app.campaign.save_as).desired_width(200.0).hint_text("folder name"));
            if ui.button("Save copy").clicked() && !app.campaign.save_as.trim().is_empty() {
                let dir = app.paths.saves_dir.join(dnd_core::Character::slug(&app.campaign.save_as));
                let res = {
                    let mut w = app.world.write().unwrap();
                    save::save_campaign_with_roster(&mut w.campaign, &dir, &app.paths.characters_dir)
                };
                match res {
                    Ok(()) => app.set_status(format!("Saved copy to {}", dir.display()), false),
                    Err(e) => app.set_status(format!("Save failed: {e:#}"), true),
                }
            }
            if ui.button("Open saves folder").clicked() {
                let _ = open::that(&app.paths.saves_dir);
            }
        });

        crate::ui::setting::summary(app, ui);
        player_rules(app, ui);
        content_packs(app, ui);

        heading(ui, "New campaign");
        ui.horizontal(|ui| {
            ui.add(crate::ui::theme::line_edit(&mut app.campaign.new_name).desired_width(240.0).hint_text("campaign name"));
            if !app.campaign.confirm_new {
                if ui.button("Start new campaign…").clicked() && !app.campaign.new_name.trim().is_empty() {
                    app.campaign.confirm_new = true;
                }
            } else {
                ui.colored_label(egui::Color32::from_rgb(220, 150, 60), "Unsaved changes to the current campaign will be lost.");
                if ui.button("Confirm").clicked() {
                    let name = app.campaign.new_name.trim().to_string();
                    let port = app.world.read().unwrap().campaign.settings.port;
                    {
                        let mut w = app.world.write().unwrap();
                        w.replace_campaign(Campaign::new(name.clone()));
                        w.campaign.settings.port = port;
                        w.touch();
                    }
                    app.characters.selected = None;
                    app.campaign.confirm_new = false;
                    app.campaign.new_name.clear();
                    app.no_campaign = false;
                    crate::ui::dashboard::remember(app, Some(&app.paths.saves_dir.join(dnd_core::Character::slug(&name))));
                    app.set_status(format!("New campaign '{name}'"), false);
                }
                if ui.button("Cancel").clicked() {
                    app.campaign.confirm_new = false;
                }
            }
        });

        heading(ui, "Saved campaigns");
        let saves = save::list_campaigns(&app.paths.saves_dir);
        if saves.is_empty() {
            ui.label(egui::RichText::new("No saves yet.").weak());
        }
        egui::Grid::new("saves").striped(true).num_columns(4).show(ui, |ui| {
            for (name, path, saved) in saves {
                ui.label(egui::RichText::new(&name).strong());
                ui.label(egui::RichText::new(saved.split('T').next().unwrap_or("").to_string()).weak());
                if ui.button("Load").clicked() {
                    crate::ui::dashboard::load_campaign(app, &path, None);
                    app.view = crate::app::View::Campaign;
                }
                if ui.button("folder").clicked() {
                    let _ = open::that(&path);
                }
                ui.end_row();
            }
        });

        heading(ui, "Log");
        let log: Vec<String> = {
            let w = app.world.read().unwrap();
            w.campaign.log.iter().rev().take(200).map(|l| format!("{}  {}", l.time, l.text)).collect()
        };
        ui.horizontal(|ui| {
            if ui.button("Clear log").clicked() {
                let mut w = app.world.write().unwrap();
                w.campaign.log.clear();
                w.touch();
            }
        });
        for l in log {
            ui.label(egui::RichText::new(l).monospace().small());
        }
    });
}

/// What players may do in this campaign. Saved with the campaign; set once,
/// not something to reach for in the middle of a session.
fn player_rules(app: &mut DmApp, ui: &mut egui::Ui) {
    heading(ui, "Rules for players");
    let mut w = app.world.write().unwrap();
    let mut changed = false;
    let st = &mut w.campaign.settings;
    let mut rule = |ui: &mut egui::Ui, on: &mut bool, label: &str, what: &str| {
        ui.horizontal(|ui| {
            changed |= ui.checkbox(on, label).changed();
            dnd_mapview::help::text(ui, what);
        });
    };
    rule(ui, &mut st.players_choose_character, "Players may pick their own character", "Off: a player's app waits until you give them a character on the Dashboard, and can only open that one.");
    rule(ui, &mut st.players_move_tokens, "Players move their own token", "On their turn in a fight, freely while exploring. Walls and doors are checked by the DM app.");
    rule(ui, &mut st.players_apply_damage, "Players' attacks change hit points", "On: an attack or spell from a player's app is rolled by the DM app against the target and the damage or healing is applied. Off: it is only rolled and you apply it.");
    rule(ui, &mut st.enforce_range, "Enforce reach, range and movement", "On: an attack or spell must be within its reach or range with no wall in the way (long range and an enemy next to an archer give disadvantage), and a turn's walking is limited by speed. Off: you referee distances yourself.");
    rule(ui, &mut st.show_monster_hp_to_players, "Players see monster HP", "On: players' apps show creatures' hit points. Off: they only see that a creature is hurt or down.");
    rule(ui, &mut st.allow_rule_breaks, "Players may break the rules", "When ticked, every player may pick options their character doesn't qualify for (a feat above their level, a spell they can't cast yet). They still show in red. To allow it for just one character, use the tick on that character's Build tab.");
    ui.horizontal(|ui| {
        let mut lvl = st.player_start_level.clamp(1, 20);
        if ui.add(egui::DragValue::new(&mut lvl).range(1..=20)).changed() {
            st.player_start_level = lvl;
            changed = true;
        }
        ui.label("Default level for player-made characters (players can pick 1 to 20)");
    });
    if changed {
        w.touch();
    }
}

/// Which content packs this campaign uses. Players still see and can build
/// with every pack; a character here that uses something from a pack that is
/// off gets a warning on the Characters screen.
fn content_packs(app: &mut DmApp, ui: &mut egui::Ui) {
    heading(ui, "Content packs");
    ui.label(egui::RichText::new("Untick a pack to leave it out of this campaign. Players can still build with it; a character that uses something from it gets a warning on the Characters screen.").weak());
    let mut w = app.world.write().unwrap();
    // how many entries each pack holds (an entry counts for its innermost pack)
    let mut counts: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for (kind, id) in w.library.sources.keys() {
        if let Some(p) = w.library.pack_of(*kind, id) {
            *counts.entry(p.id.clone()).or_default() += 1;
        }
    }
    let packs = w.library.packs.clone();
    let mut off = w.campaign.settings.excluded_packs.clone();
    let before = off.clone();
    for p in &packs {
        // a pack inside a pack that is off is off with it
        let parent_off = p.nested && off.iter().any(|o| p.id.starts_with(&format!("{o}/")));
        let mut on = !off.contains(&p.id) && !parent_off;
        let n = counts.get(&p.id).copied().unwrap_or(0);
        ui.horizontal(|ui| {
            if p.nested {
                ui.add_space(24.0);
            }
            let label = if p.nested { egui::RichText::new(&p.name) } else { egui::RichText::new(&p.name).strong() };
            if ui.add_enabled(!parent_off, egui::Checkbox::new(&mut on, label)).changed() {
                if on {
                    off.retain(|o| o != &p.id);
                } else if !off.contains(&p.id) {
                    off.push(p.id.clone());
                }
            }
            ui.label(egui::RichText::new(format!("{n} entr{}", if n == 1 { "y" } else { "ies" })).weak().small());
            if !p.description.is_empty() {
                dnd_mapview::help::text(ui, &p.description);
            }
        });
    }
    if off != before {
        off.sort();
        w.campaign.settings.excluded_packs = off.clone();
        w.touch();
    }
    // forget packs that are no longer installed only when asked
    let missing: Vec<String> = off.iter().filter(|o| !packs.iter().any(|p| &p.id == *o)).cloned().collect();
    if !missing.is_empty() {
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new(format!("Also left out, but not installed here: {}", missing.join(", "))).weak().small());
            if ui.small_button("forget").clicked() {
                w.campaign.settings.excluded_packs.retain(|o| !missing.contains(o));
                w.touch();
            }
        });
    }
    // who uses something from a pack that is off
    let flagged: Vec<(String, usize)> = w
        .campaign
        .characters
        .iter()
        .map(|c| (c.name.clone(), dnd_core::requirements::from_excluded_packs(&w.library, c, &off).len()))
        .filter(|(_, n)| *n > 0)
        .collect();
    if !flagged.is_empty() {
        let names: Vec<String> = flagged.iter().map(|(n, k)| format!("{n} ({k})")).collect();
        ui.colored_label(crate::ui::theme::ORANGE, format!("⚠ Using content from packs that are off: {}", names.join(", ")));
    }
}

/// The DM's notes for the campaign: plans, threads, reminders. In a setting,
/// `[[a name]]` links one of its entries and `[[a date]]` a day of its calendar.
fn notes_tab(app: &mut DmApp, ui: &mut egui::Ui) {
    use crate::ui::setting::{linked_text, link_edit, LinkClick};
    let setting_name = app.world.read().unwrap().setting.as_ref().map(|s| s.name.clone());
    ui.horizontal(|ui| {
        heading(ui, "Campaign notes");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button(if app.campaign.notes_editing { "✔ Done" } else { "✏ Edit" }).clicked() {
                app.campaign.notes_editing = !app.campaign.notes_editing;
                app.campaign.notes_complete = None;
            }
        });
    });
    ui.label(theme::muted(match &setting_name {
        Some(n) => format!("Plans, threads and reminders for this campaign, never shown to players. [[a name]] links an entry of {n}, [[a date]] a day of its calendar."),
        None => "Plans, threads and reminders for this campaign, never shown to players.".to_string(),
    }));
    ui.add_space(4.0);
    let mut clicked = None;
    {
        let mut w = app.world.write().unwrap();
        let w = &mut *w;
        // the campaign's sound: dropped files go in its audio folder
        let before_audio = w.campaign.audio.clone();
        let sounds = crate::ui::sounds::dropped(ui.ctx());
        if !sounds.is_empty() {
            match w.save_dir.clone() {
                Some(dir) => {
                    if let Err(e) = crate::ui::sounds::add_dropped(&sounds, &dir, dnd_core::audio::AUDIO_FOLDER, &mut w.campaign.audio) {
                        app.audio.error = e;
                    }
                }
                None => app.audio.error = "Give the campaign a name first: its sound is kept in its folder.".into(),
            }
        }
        egui::CollapsingHeader::new(theme::accent(format!("♫ Campaign sound ({})", w.campaign.audio.len()))).default_open(!w.campaign.audio.is_empty()).show(ui, |ui| {
            let dir = w.save_dir.clone();
            crate::ui::sounds::track_list(ui, "campaign_audio", &mut w.campaign.audio, dir.as_deref(), &mut app.audio, " to the campaign. Write [[audio:its name]] in the notes for a ▶ button there");
        });
        if w.campaign.audio != before_audio {
            w.touch();
        }
        ui.add_space(4.0);
        let names: Vec<(String, String)> = w.setting.as_ref().map(|s| s.entities.iter().map(|e| (e.id.clone(), e.name.clone())).collect()).unwrap_or_default();
        let before = w.campaign.notes.clone();
        crate::ui::theme::edge_scroll(ui, egui::ScrollArea::vertical(), |ui| {
            if app.campaign.notes_editing {
                let hint = "What's coming up, loose threads, who wants what…";
                if w.setting.is_some() {
                    link_edit(ui, &mut w.campaign.notes, &names, &mut app.campaign.notes_complete, "campaign_notes", hint, 24);
                } else {
                    ui.add(egui::TextEdit::multiline(&mut w.campaign.notes).hint_text(hint).desired_rows(24).desired_width(f32::INFINITY));
                }
            } else {
                theme::card().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    if w.campaign.notes.trim().is_empty() {
                        ui.label(theme::muted("No notes yet. Edit to write some."));
                        return;
                    }
                    let (pieces, cal) = match &w.setting {
                        Some(s) => (s.pieces(&w.campaign.notes), s.calendar.clone()),
                        // no setting: only [[audio:…]] links mean anything
                        None => (dnd_core::setting::Setting::default().pieces(&w.campaign.notes), Default::default()),
                    };
                    clicked = linked_text(ui, &pieces, &cal, &names);
                });
            }
        });
        if w.campaign.notes != before {
            w.touch();
        }
    }
    // a link leads to the setting
    let form = &mut app.campaign.setting;
    match clicked {
        Some(LinkClick::Entry(id)) => {
            form.files_selected = Some(id);
            form.files_editing = false;
            form.tab = crate::ui::setting::Tab::Files;
        }
        Some(LinkClick::Date(d)) => {
            form.timeline_scroll_to = Some(d);
            form.tab = crate::ui::setting::Tab::Timeline;
        }
        Some(LinkClick::Make(name)) => {
            let mut w = app.world.write().unwrap();
            let Some(s) = w.setting.as_mut() else { return };
            let id = crate::ui::setting::new_entity(s, "note", &name);
            w.touch();
            form.files_selected = Some(id);
            form.files_editing = true;
            form.tab = crate::ui::setting::Tab::Files;
        }
        Some(LinkClick::Audio(name)) => {
            app.audio.pending = Some(name);
            return;
        }
        None => return,
    }
    app.view = crate::app::View::Setting;
}

fn signed(n: i32) -> String {
    format!("{n:+}")
}

/// Every character in the campaign at a glance: the numbers a DM asks for
/// mid-game, without opening each one.
fn sheets_tab(app: &mut DmApp, ui: &mut egui::Ui) {
    let rows: Vec<(dnd_core::Sheet, String)> = {
        let w = app.world.read().unwrap();
        w.campaign.characters.iter().map(|ch| (dnd_core::derive(ch, &w.library), ch.notes.clone())).collect()
    };
    heading(ui, "Player sheets");
    if rows.is_empty() {
        ui.label(theme::muted("No characters in this campaign yet. Add them on the Dashboard or the Characters page."));
        return;
    }
    let mut open: Option<String> = None;
    crate::ui::theme::edge_scroll(ui, egui::ScrollArea::vertical(), |ui| {
        let n = ((ui.available_width() / 440.0).floor() as usize).clamp(1, 3);
        ui.columns(n, |cols| {
            for (k, (s, notes)) in rows.iter().enumerate() {
                let ui = &mut cols[k % n];
                theme::card().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(&s.name).strong().size(16.0));
                        if !s.player.is_empty() {
                            ui.label(theme::muted(format!("({})", s.player)));
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("Open").on_hover_text("The whole sheet, on the Characters page").clicked() {
                                open = Some(s.character_id.clone());
                            }
                        });
                    });
                    ui.label(theme::muted(format!("{} · {} · level {}", s.species, s.class_line, s.level)));
                    ui.add_space(4.0);
                    // the numbers asked for most
                    let hp_color = if s.hp_current <= 0 { theme::BAD } else if s.hp_current * 2 <= s.hp_max { theme::ORANGE } else { theme::GOOD };
                    egui::Grid::new(("sheet_top", &s.character_id)).num_columns(5).spacing([14.0, 2.0]).show(ui, |ui| {
                        for l in ["AC", "HP", "Speed", "Initiative", "Proficiency"] {
                            ui.label(theme::muted(l).small());
                        }
                        ui.end_row();
                        ui.label(egui::RichText::new(s.ac.to_string()).strong().size(18.0)).on_hover_text(&s.ac_breakdown);
                        let temp = if s.hp_temp > 0 { format!(" +{}", s.hp_temp) } else { String::new() };
                        ui.label(egui::RichText::new(format!("{}/{}{temp}", s.hp_current, s.hp_max)).strong().size(18.0).color(hp_color));
                        ui.label(egui::RichText::new(format!("{} ft", s.speed)).strong().size(18.0));
                        ui.label(egui::RichText::new(signed(s.initiative)).strong().size(18.0));
                        ui.label(egui::RichText::new(signed(s.proficiency_bonus)).strong().size(18.0));
                        ui.end_row();
                    });
                    ui.add_space(4.0);
                    // abilities, with their saves (● where proficient)
                    egui::Grid::new(("sheet_ab", &s.character_id)).num_columns(6).spacing([14.0, 1.0]).show(ui, |ui| {
                        let keys = ["str", "dex", "con", "int", "wis", "cha"];
                        for k in keys {
                            ui.label(egui::RichText::new(k.to_uppercase()).strong().small());
                        }
                        ui.end_row();
                        for k in keys {
                            let score = s.abilities.get(k).unwrap_or(10);
                            ui.label(format!("{score} ({})", signed(s.ability_mods.get(k).copied().unwrap_or(0))));
                        }
                        ui.end_row();
                        for k in keys {
                            match s.saves.iter().find(|v| v.key == k) {
                                Some(v) => ui.label(theme::muted(format!("save {}{}", signed(v.bonus), if v.proficient { " ●" } else { "" })).small()),
                                None => ui.label(""),
                            };
                        }
                        ui.end_row();
                    });
                    ui.add_space(4.0);
                    let mut senses = format!("Passive Perception {} · Investigation {} · Insight {}", s.passive_perception, s.passive_investigation, s.passive_insight);
                    if s.darkvision > 0 {
                        senses.push_str(&format!(" · Darkvision {} ft", s.darkvision));
                    }
                    ui.label(egui::RichText::new(senses).small());
                    for c in &s.spellcasting {
                        ui.label(egui::RichText::new(format!("{}: spell save DC {}, {} to hit", c.class_name, c.save_dc, signed(c.attack_bonus))).small());
                    }
                    let slots: Vec<String> = s
                        .spell_slots
                        .iter()
                        .enumerate()
                        .filter(|(_, &n)| n > 0)
                        .map(|(i, &n)| format!("{}: {}/{n}", i + 1, n.saturating_sub(s.spell_slots_used.get(i).copied().unwrap_or(0))))
                        .collect();
                    if !slots.is_empty() || s.pact_slots.is_some() {
                        let mut line = if slots.is_empty() { String::new() } else { format!("Slots left {}", slots.join(" · ")) };
                        if let Some((left, max)) = s.pact_slots {
                            if !line.is_empty() {
                                line.push_str(" · ");
                            }
                            line.push_str(&format!("Pact {left}/{max}"));
                        }
                        ui.label(egui::RichText::new(line).small());
                    }
                    let mut state: Vec<String> = s.conditions.clone();
                    if s.exhaustion > 0 {
                        state.push(format!("exhaustion {}", s.exhaustion));
                    }
                    if !state.is_empty() {
                        ui.label(egui::RichText::new(state.join(", ")).color(theme::CONDITION).small());
                    }
                    if s.inspiration {
                        ui.label(egui::RichText::new("★ Inspiration").color(theme::ORANGE).small());
                    }
                    if !s.damage_resistances.is_empty() {
                        ui.label(theme::muted(format!("Resists {}", s.damage_resistances.join(", "))).small());
                    }
                    if !notes.trim().is_empty() {
                        egui::CollapsingHeader::new("Player's notes").id_salt(("sheet_notes", &s.character_id)).show(ui, |ui| {
                            ui.label(theme::muted(notes));
                        });
                    }
                });
                ui.add_space(6.0);
            }
        });
    });
    if let Some(id) = open {
        app.characters.selected = Some(id);
        app.view = crate::app::View::Characters;
    }
}
