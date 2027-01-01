//! DM Tools, Weather: roll the day's weather on a book's tables (a pack's
//! `weather.toml`, see `dnd_core::weather`) or set it by hand, read what it
//! does in play, and run the hourly saves of extreme cold and heat.

use crate::ui::{dm_read, theme};
use dnd_core::rng::Rng;
use dnd_core::weather::{Weather, PRECIPITATION, WINDS};
use dnd_core::World;
use eframe::egui;

/// The normal temperature when nothing says (°F).
const MILD: i32 = 60;

/// What is picked in the list: a kind of weather by its id, the tables, or
/// today.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum Picked {
    #[default]
    Today,
    Effect(String),
    Tables,
}

/// The list of what weather there is, and today's or the one picked to read.
pub fn page(ui: &mut egui::Ui, picked: &mut Picked, w: &mut World) -> bool {
    let tables = w.library.weather.clone().unwrap_or_default();
    let now: Vec<String> = w.campaign.weather.iter().flat_map(|x| x.effects(&tables)).map(|e| e.id.clone()).collect();
    if matches!(picked, Picked::Effect(id) if !tables.effects.iter().any(|e| e.id == *id)) {
        *picked = Picked::Today;
    }
    let mut changed = false;
    dm_read::columns(ui, "weather", picked, |ui, picked| {
        theme::section(ui, "Today");
        if dm_read::pick(ui, *picked == Picked::Today, "Today's weather") {
            *picked = Picked::Today;
        }
        if tables.effects.is_empty() {
            return;
        }
        theme::section(ui, "Kinds of weather");
        for e in &tables.effects {
            let on = matches!(picked, Picked::Effect(id) if *id == e.id);
            let text = if now.contains(&e.id) { egui::RichText::new(format!("{}  ⏺ now", e.name)).color(if on { theme::TEXT } else { theme::ORANGE }) } else { egui::RichText::new(&e.name) };
            if dm_read::pick(ui, on, text) {
                *picked = Picked::Effect(e.id.clone());
            }
        }
        theme::section(ui, "Rolling it");
        if dm_read::pick(ui, *picked == Picked::Tables, "The weather tables") {
            *picked = Picked::Tables;
        }
    }, |ui, picked| match picked {
        Picked::Today => changed = today(ui, w),
        Picked::Effect(id) => {
            let Some(e) = tables.effects.iter().find(|e| e.id == *id) else { return };
            read(ui, e);
            if now.contains(id) {
                ui.add_space(6.0);
                ui.label(theme::accent("It is like this today."));
                if !e.save.is_empty() {
                    theme::card().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        changed = hourly(ui, w, e);
                    });
                }
            }
        }
        Picked::Tables => {
            ui.heading("The weather tables");
            ui.label(theme::muted(&tables.name));
            ui.label("Roll a d20 on each for the day, or press Roll today and the app does.");
            for (title, rows) in [("Temperature", &tables.temperature), ("Wind", &tables.wind), ("Rain or snow", &tables.precipitation)] {
                let lines: Vec<_> = rows.iter().map(|r| (dm_read::totals((r.roll.0 as i32, r.roll.1 as i32)), if r.change.is_empty() { r.text.clone() } else { format!("{} ({} °F)", r.text, r.change) })).collect();
                dm_read::table(ui, title, &lines);
            }
        }
    });
    changed
}

/// All there is to say about a kind of weather.
fn read(ui: &mut egui::Ui, e: &dnd_core::weather::Effect) {
    ui.heading(&e.name);
    dm_read::row(ui, "When", &e.when());
    if !e.save.is_empty() {
        let step = if e.dc_step != 0 { format!(" the first hour, {} higher each hour after", e.dc_step) } else { String::new() };
        dm_read::row(ui, "Save", &format!("{} DC {}{step}, at the end of each hour; a failure is a level of exhaustion", dnd_core::traps::ability_name(&e.save), e.save_dc));
        if !e.safe.is_empty() {
            dm_read::row(ui, "Safe", &format!("those who resist or are immune to {} damage", e.safe));
        }
        dm_read::row(ui, "Disadvantage", &e.disadvantage);
    }
    ui.add_space(4.0);
    ui.label(e.summary.trim());
    if !e.page.is_empty() {
        ui.label(theme::muted(&e.page).small());
    }
}

/// Setting the day's weather, and what it does.
fn today(ui: &mut egui::Ui, w: &mut World) -> bool {
    // picture-taking: DND_DM_WEATHER=<°F> sets a stormy day, an hour gone
    if std::env::var("DND_DM_SHOT").is_ok() && w.campaign.weather.is_none() {
        if let Some(t) = std::env::var("DND_DM_WEATHER").ok().and_then(|t| t.parse().ok()) {
            w.campaign.weather = Some(Weather { normal: t, temperature: t, wind: "strong".into(), precipitation: "heavy".into(), hours: 2, date: w.campaign.date.clone(), ..Default::default() });
        }
    }
    let mut changed = false;
    let tables = w.library.weather.clone();
    let month_normal = w.normal_temperature();
    let today = w.campaign.date.clone();
    let date_text = today.as_ref().and_then(|d| w.setting.as_ref().map(|s| s.calendar.format(d)));
    match &tables {
        Some(t) => {
            ui.label(theme::muted(format!("Tables: {}", if t.name.is_empty() { "a pack's weather.toml" } else { t.name.as_str() })));
        }
        None => {
            ui.label(theme::muted("No weather tables: put a weather.toml in a pack (a book's go in homebrew). You can set the weather by hand."));
        }
    }
    ui.add_space(4.0);
    let mut weather = w.campaign.weather.clone().unwrap_or(Weather { normal: month_normal.unwrap_or(MILD), temperature: month_normal.unwrap_or(MILD), wind: "none".into(), precipitation: "none".into(), ..Default::default() });
    let before = weather.clone();
    ui.horizontal_wrapped(|ui| {
        ui.label("Normal for the season");
        match month_normal {
            Some(n) => {
                weather.normal = n;
                ui.label(egui::RichText::new(format!("{n} °F")).strong()).on_hover_text("This month's, from the Setting's calendar");
            }
            None => {
                ui.add(egui::DragValue::new(&mut weather.normal).range(-80..=140).suffix(" °F")).on_hover_text("Give each month its own on the Setting page");
            }
        }
        ui.add_space(8.0);
        if let Some(t) = &tables {
            if ui.add(theme::primary("🎲 Roll today")).clicked() {
                let mut new = t.roll(weather.normal, &mut Rng::from_time());
                (new.desert, new.altitude) = (weather.desert, weather.altitude);
                weather = new;
            }
        }
    });
    let stale = w.campaign.weather.is_some() && weather.date != today;
    if stale {
        ui.colored_label(theme::ORANGE, "This weather is from an earlier day: roll today's, or keep it.");
    }
    ui.add_space(4.0);
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(egui::RichText::new(weather.summary()).strong().size(18.0));
        if let Some(d) = &date_text {
            ui.label(theme::muted(d));
        }
        egui::Grid::new("weather_set").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
            ui.label("Temperature");
            ui.add(egui::DragValue::new(&mut weather.temperature).range(-100..=160).suffix(" °F"));
            ui.end_row();
            ui.label("Wind");
            ui.horizontal(|ui| {
                for k in WINDS {
                    theme::choice(ui, &mut weather.wind, k.to_string(), k);
                }
            });
            ui.end_row();
            ui.label(if weather.rains() { "Rain" } else { "Snow" });
            ui.horizontal(|ui| {
                for k in PRECIPITATION {
                    theme::choice(ui, &mut weather.precipitation, k.to_string(), k);
                }
            });
            ui.end_row();
            ui.label("Where");
            ui.horizontal(|ui| {
                ui.checkbox(&mut weather.desert, "Desert").on_hover_text("A strong wind raises a sandstorm");
                ui.checkbox(&mut weather.altitude, "High altitude");
            });
            ui.end_row();
        });
        if !weather.rolls.is_empty() {
            ui.collapsing("Rolls", |ui| {
                for r in &weather.rolls {
                    ui.label(theme::muted(r));
                }
            });
        }
        ui.horizontal(|ui| {
            if ui.button("📣 Tell the players").on_hover_text("Posts it to the table").clicked() {
                let mut text = format!("The weather: {}", weather.summary());
                if let Some(d) = &date_text {
                    text = format!("{d}. {text}");
                }
                w.campaign.say("", text, "weather");
                changed = true;
            }
            if w.campaign.weather.is_some() && ui.button("Clear").on_hover_text("No weather kept").clicked() {
                w.campaign.weather = None;
                changed = true;
            }
        });
    });
    if weather != before {
        if weather.temperature != before.temperature || weather.wind != before.wind || weather.precipitation != before.precipitation || weather.rolls != before.rolls {
            weather.hours = 0;
        }
        weather.date = today.clone();
        w.campaign.weather = Some(weather.clone());
        changed = true;
    }
    // what it does
    let Some(tables) = tables else { return changed };
    let effects: Vec<dnd_core::weather::Effect> = weather.effects(&tables).into_iter().cloned().collect();
    theme::section(ui, "What it does");
    if effects.is_empty() {
        ui.label(theme::muted("Nothing out of the ordinary."));
    }
    for e in &effects {
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(egui::RichText::new(&e.name).strong());
            if !e.summary.is_empty() {
                ui.label(&e.summary);
            }
            if !e.page.is_empty() {
                ui.label(theme::muted(&e.page).small());
            }
            if !e.save.is_empty() {
                ui.separator();
                changed |= hourly(ui, w, e);
            }
        });
    }
    changed
}

/// The hourly saves of one effect: an hour passes, the DC, who is safe, who
/// rolls with disadvantage, asking the players and exhaustion for those who fail.
fn hourly(ui: &mut egui::Ui, w: &mut World, e: &dnd_core::weather::Effect) -> bool {
    let mut changed = false;
    let hours = w.campaign.weather.as_ref().map(|x| x.hours).unwrap_or(0);
    let ability = dnd_core::traps::ability_name(&e.save);
    ui.horizontal_wrapped(|ui| {
        if hours == 0 {
            ui.label(format!("A {ability} saving throw at the end of each hour out in it."));
        } else {
            ui.label(egui::RichText::new(format!("Hour {hours}: DC {} {ability}", e.dc(hours))).strong());
        }
        if ui.button("⏱ An hour passes").clicked() {
            if let Some(x) = w.campaign.weather.as_mut() {
                x.hours += 1;
            }
            w.campaign.log(format!("{}: hour {}, DC {} {ability} saves", e.name, hours + 1, e.dc(hours + 1)));
            changed = true;
        }
        if hours > 0 && ui.small_button("Reset").on_hover_text("Back to the first hour (shelter, a new day)").clicked() {
            if let Some(x) = w.campaign.weather.as_mut() {
                x.hours = 0;
            }
            changed = true;
        }
    });
    if hours == 0 {
        return changed;
    }
    let facing = w.weather_facing(e);
    let asking: Vec<String> = facing.iter().filter(|f| f.safe.is_empty()).map(|f| f.id.clone()).collect();
    if !asking.is_empty() && ui.button(format!("🎲 Ask for the DC {} {ability} save", e.dc(hours))).clicked() {
        crate::ui::roll_asks::start_for(ui.ctx(), asking, &format!("save:{}", dnd_core::traps::ability_key(&e.save)), e.dc(hours), &e.name);
    }
    for f in &facing {
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new(&f.name).strong());
            if !f.safe.is_empty() {
                ui.label(theme::muted(format!("passes: {}", f.safe)));
                return;
            }
            if !f.disadvantage.is_empty() {
                ui.label(egui::RichText::new(format!("disadvantage ({})", f.disadvantage)).color(theme::ORANGE));
            }
            let level = w.campaign.character(&f.id).map(|c| c.exhaustion).unwrap_or(0);
            if level > 0 {
                ui.label(theme::muted(format!("exhaustion {level}")));
            }
            if ui.add_enabled(level < 6, egui::Button::new("Failed: +1 exhaustion")).clicked() {
                if let Some(c) = w.campaign.character_mut(&f.id) {
                    c.exhaustion = (c.exhaustion + 1).min(6);
                }
                w.sync_combatant_from_pc(&f.id);
                w.campaign.log(format!("{} fails the {} save: exhaustion {}", f.name, e.name.to_lowercase(), level + 1));
                changed = true;
            }
        });
    }
    if facing.iter().any(|f| !f.disadvantage.is_empty()) && !e.disadvantage.is_empty() {
        ui.label(theme::muted(format!("Disadvantage for {}: their players roll it so.", e.disadvantage)).small());
    }
    changed
}
