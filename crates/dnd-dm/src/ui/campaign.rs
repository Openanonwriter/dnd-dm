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
    /// The Campaign notes tab.
    pub sessions: crate::ui::sessions::SessionsUi,
    /// The Files tab.
    pub files: crate::ui::campaign_files::FilesUi,
}

/// The Campaign page's tabs.
#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    /// Name, saving, rules for players, content packs, log.
    #[default]
    Game,
    /// The sessions, each with its prep and notes.
    Notes,
    /// What happened in this campaign, in date order.
    Timeline,
    /// The setting's entries as this campaign knows them, and its own.
    Files,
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
        // page), the guides and the setting open on the Setting page
        save::save_roster(&app.world.read().unwrap().roster, &app.paths.characters_dir)?;
        save::save_guides(&app.world.read().unwrap().guides)?;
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
    save::save_guides(&w.guides)?;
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
        for (t, l) in [(Tab::Game, "Game Rules"), (Tab::Notes, "Campaign notes"), (Tab::Timeline, "Timeline"), (Tab::Files, "Files"), (Tab::Sheets, "Player sheets")] {
            crate::ui::theme::choice(ui, &mut app.campaign.tab, t, l);
        }
    });
    ui.separator();
    match app.campaign.tab {
        Tab::Game => {}
        Tab::Notes => return crate::ui::sessions::tab(app, ui),
        Tab::Files => return crate::ui::campaign_files::tab(app, ui),
        Tab::Timeline => {
            crate::ui::theme::edge_scroll(ui, area, |ui| crate::ui::setting::timeline_tab(app, ui, true));
            return;
        }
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
    let has_start = !w.library.higher_start.rows.is_empty();
    let has_loyalty = w.loyalty_rules().is_some();
    let optional = w.library.optional_rules.clone();
    let st = &mut w.campaign.settings;
    let rule = |ui: &mut egui::Ui, on: &mut bool, label: &str, what: &str| -> bool {
        ui.horizontal(|ui| {
            let c = ui.checkbox(on, label).changed();
            dnd_mapview::help::text(ui, what);
            c
        })
        .inner
    };
    changed |= rule(ui, &mut st.players_choose_character, "Players may pick their own character", "Off: a player's app waits until you give them a character on the Dashboard, and can only open that one.");
    changed |= rule(ui, &mut st.players_move_tokens, "Players move their own token", "On their turn in a fight, freely while exploring. Walls and doors are checked by the DM app.");
    changed |= rule(ui, &mut st.count_actions, "Count actions", "On: in a fight a character has one action and one bonus action a turn, on their own turn (the Attack action gives its attacks; Action Surge another action). An action on someone else's turn is a readied one and uses their reaction. Off: nothing is counted and you referee it. Creatures you run are never counted.");
    changed |= rule(ui, &mut st.players_apply_damage, "Players' attacks change hit points", "On: an attack or spell from a player's app is rolled by the DM app against the target and the damage or healing is applied. Off: it is only rolled and you apply it.");
    changed |= rule(ui, &mut st.enforce_range, "Enforce reach, range and movement", "On: an attack or spell must be within its reach or range with no wall in the way (long range and an enemy next to an archer give disadvantage), and a turn's walking is limited by speed. Off: you referee distances yourself.");
    changed |= rule(ui, &mut st.opportunity_attacks, "Opportunity attacks", "On: when a creature leaves an enemy's reach on its turn (without Disengage), the enemy is offered an opportunity attack: a player gets a card on their phone, a monster a row on the Encounters screen. Taking it spends the reaction. Off: you call them yourself.");
    changed |= rule(ui, &mut st.push_collisions, "Pushed into things (house rule)", "On: a creature shoved or pushed into a wall or into another creature takes bludgeoning damage as from a fall: 1d6 for each 10 feet it could not go, 1d6 at least. The creature it is pushed into takes the same. Off: it just stops.");
    changed |= rule(ui, &mut st.spell_areas_hurt, "Spell areas hurt", "On: a spell area left on the map (Moonbeam, Spirit Guardians, Wall of Fire, Spike Growth) does what it says to a creature that starts or ends its turn there or walks in, once a turn. The caster's player rolls the damage of their spell; a character's player rolls their save. Off: you run them yourself.");
    changed |= rule(ui, &mut st.hide_invisible, "Invisible creatures are hidden", "On: an invisible creature (the condition ticked) isn't on any player's map or list, except its own player's. Off: invisible creatures show as usual, and you untick Visible to hide one.");
    changed |= rule(ui, &mut st.sight_matters, "Fog and darkness hide", "On: thick fog and magical darkness hide what is in them and behind them on the players' maps. Attacking someone you can't see has disadvantage, attacking someone who can't see you has advantage, and a spell that needs a creature you can see is refused. Blindsight, tremorsense, truesight and eyes made for the dark count. Off: fog is only drawn, and you judge who sees whom.");
    changed |= rule(ui, &mut st.costly_components, "Costly components are checked", "On: a spell with a priced material component (Revivify's diamond worth 300 gp) needs that much of it in the caster's inventory, found by name, with its value in the name or notes (\"Diamond (300 gp)\") or its price in the book. One the spell consumes is used up. A component pouch or focus doesn't stand in for it. Off: you keep track.");
    changed |= rule(ui, &mut st.spell_components, "Spell components are checked", "On: a spell with a somatic or material component needs a free hand (a weapon in one hand and a shield or a second weapon in the other leaves none, unless a focus is already in hand: a staff, or a holy symbol on the shield), and a material component without a price needs a component pouch or a spellcasting focus in the caster's inventory. A verbal component can never be spoken inside a Silence, whatever this is set to.");
    changed |= rule(ui, &mut st.counter_names_spell, "Counterspell: players see which spell", "On: the card that offers a player Counterspell names the spell being cast. Off: it says only that a spell is being cast, and by whom.");
    changed |= rule(ui, &mut st.dm_picks_called, "You pick the creatures players call", "Off: a player whose spell or item calls creatures (Conjure Animals, Find Familiar) picks them from what it allows. On: you do, in a row above the turn order.");
    changed |= rule(ui, &mut st.crit_max_dice, "Critical hits: the extra dice count as maximum", "A house rule. On: on a critical hit the damage is rolled as normal, then the extra dice are added at their highest (a longsword's 1d8 + 3 is rolled, plus 8). Off: the 2014 rule, all the damage dice are rolled twice.");
    changed |= rule(ui, &mut st.variant_encumbrance, "Variant encumbrance", "The SRD's optional rule. On: carrying more than 5 times Strength in pounds is 10 feet slower; more than 10 times, 20 feet slower and disadvantage on Strength, Dexterity and Constitution checks, saves and attacks. Off: only more than the carrying capacity (15 times Strength) slows a character, to 5 feet.");
    changed |= rule(ui, &mut st.show_monster_hp_to_players, "Players see monster HP", "On: players' apps show creatures' hit points. Off: they only see that a creature is hurt or down.");
    changed |= rule(ui, &mut st.hide_death_saves, "Hide death saves from players", "On: at 0 hit points a player still rolls, but only you see the number and the count, under \"At the table\" on the Encounters screen and on the Characters and Map screens. They aren't told when the character is stable or has died: mark it ☠ Dead on the Map screen when you want them to know. Off: players see their own death saves.");
    changed |= rule(ui, &mut st.players_roll_own_dice, "Players may roll their own dice", "On: a player can switch their app to Manual (they roll real dice and type what they show), and those numbers are used for their rolls at the table: checks, attacks and damage, spells, death saves and hit dice. Off: your app rolls for them, and their Manual only works away from the table.");
    changed |= rule(ui, &mut st.whispers, "Players may whisper", "On: from the ✉ Messages page of their app, a player whispers to other characters, the party or an NPC, then rolls Dexterity (Stealth). Characters near them whose passive Perception meets the roll hear whispering; beating it by 5 or more (set in the DM app's ✉ Messages window), they hear the words. You always get the words.");
    changed |= rule(ui, &mut st.renown, "Renown", "On: characters have renown with organizations (on DM Tools, Downtime), and can spend downtime gaining it. Off: renown is hidden.");
    changed |= rule(ui, &mut st.train_to_level, "Training to gain levels", "On: a level you give must be trained for in downtime first, for the days and gold of a book's table (a downtime.toml with [[level_training]]); the player can take it once the training is done. Off: they take it at once.");
    if has_loyalty {
        changed |= rule(ui, &mut st.loyalty, "Loyalty", "On: an NPC can travel with the party (tick it on their card in the Setting) and has a loyalty score only you see, kept with this campaign. Its numbers come from a book's loyalty.toml. Off: no loyalty.");
    }
    changed |= rule(ui, &mut st.allow_rule_breaks, "Players may break the rules", "When ticked, every player may pick options their character doesn't qualify for (a feat above their level, a spell they can't cast yet). They still show in red. To allow it for just one character, use the tick on that character's Build tab.");
    ui.horizontal(|ui| {
        let mut lvl = st.player_start_level.clamp(1, 20);
        if ui.add(egui::DragValue::new(&mut lvl).range(1..=20)).changed() {
            st.player_start_level = lvl;
            changed = true;
        }
        ui.label("Default level for player-made characters (players can pick 1 to 20)");
    });
    if has_start {
        ui.horizontal(|ui| {
            ui.label("Magic in this campaign");
            for (key, name) in dnd_core::higher_start::MAGIC {
                changed |= theme::choice(ui, &mut st.magic, key.to_string(), name).changed();
            }
            dnd_mapview::help::text(ui, "A character made above 1st level gets gold and magic items by its level and this, from a book's higher_level_start.toml: the server rolls the gold and the player picks the items while building.");
        });
    }
    ui.horizontal(|ui| {
        ui.label("Death scenes");
        for (ask, label) in [(true, "Ask me first"), (false, "Send now")] {
            if crate::ui::theme::chip(ui, st.death_scenes_ask == ask, label).clicked() && st.death_scenes_ask != ask {
                st.death_scenes_ask = ask;
                changed = true;
            }
        }
        dnd_mapview::help::text(ui, "Text a player alone reads when their death save goes a certain way. Ask me first: each scene waits in a window for you to change, send or skip. Send now: it goes out with the roll. Write a character's own scenes on their Notes tab on the Characters screen.");
    });
    egui::CollapsingHeader::new("Scenes for characters without their own").id_salt("campaign_scenes").show(ui, |ui| {
        changed |= crate::ui::death::scene_boxes(ui, &mut st.death_scenes, None);
    });
    // a book's optional rules the app can apply (optional_rules.toml)
    if !optional.is_empty() {
        ui.add_space(8.0);
        theme::section(ui, "Optional rules");
        ui.label(theme::muted("From the books: what each says is on Content, Rules.").small());
        if !optional.rests.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.label("Rests");
                changed |= theme::choice(ui, &mut st.rest_variant, String::new(), "Usual").on_hover_text("A short rest takes an hour, a long rest 8 hours").changed();
                for r in &optional.rests {
                    let tip = format!("Short rest {}, long rest {}. {} ({})", r.short, r.long, r.note, r.page);
                    changed |= theme::choice(ui, &mut st.rest_variant, r.id.clone(), &r.name).on_hover_text(tip).changed();
                }
                dnd_mapview::help::text(ui, "How long rests take. The rest buttons and the table log say it, and a party's long rest that takes days moves the calendar on (when the campaign has one) and counts those days for property upkeep.");
            });
        }
        if let Some(s) = &optional.initiative_score {
            changed |= rule(ui, &mut st.initiative_score, &format!("{} ({})", s.name, s.page), &format!("On: Roll initiative gives every combatant {} + their initiative bonus, with no die. Off: initiative is rolled.", s.base));
        }
        if let Some(m) = &optional.massive_damage {
            changed |= rule(ui, &mut st.massive_damage, &format!("{} ({})", m.name, m.page), &format!("On: a combatant that takes {}% or more of its hit point maximum from one source is marked ⚡ in the encounter; a click rolls its DC {} {} save and, on a failure, the table it names. Off: no save.", m.percent, m.dc, m.save.to_uppercase()));
        }
        if let Some(f) = &optional.flanking {
            changed |= rule(ui, &mut st.flanking, &format!("{} ({})", f.name, f.page), &format!("On: a combatant with two foes beside it on opposite sides or corners is marked flanked in the encounter and on the map's token panel: they have {}. Off: not shown.", f.gives));
        }
    }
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
    let mut inc = w.campaign.settings.included_packs.clone();
    let inc_before = inc.clone();
    for p in &packs {
        // a pack inside a pack that is off is off with it
        let parent_off = p.nested && off.iter().any(|o| p.id.starts_with(&format!("{o}/")));
        // a book off until a campaign turns it on: on only once ticked here
        let mut on = !off.contains(&p.id) && !parent_off && (!p.campaign_off || inc.contains(&p.id));
        let n = counts.get(&p.id).copied().unwrap_or(0);
        ui.horizontal(|ui| {
            if p.nested {
                ui.add_space(24.0);
            }
            let label = if p.nested { egui::RichText::new(&p.name) } else { egui::RichText::new(&p.name).strong() };
            if ui.add_enabled(!parent_off, egui::Checkbox::new(&mut on, label)).changed() {
                if p.campaign_off {
                    off.retain(|o| o != &p.id);
                    if on {
                        inc.push(p.id.clone());
                    } else {
                        inc.retain(|o| o != &p.id);
                    }
                } else if on {
                    off.retain(|o| o != &p.id);
                } else if !off.contains(&p.id) {
                    off.push(p.id.clone());
                }
            }
            if p.campaign_off && !on {
                ui.label(egui::RichText::new("off until you turn it on: players don't see it").weak().small());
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
    if inc != inc_before {
        inc.sort();
        w.campaign.settings.included_packs = inc;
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
    let off = w.library.off_packs(&w.campaign.settings);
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
