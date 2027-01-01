//! DM Tools, Downtime: a period between adventures. Each character's
//! lifestyle, activity and days; resolving it (the tables rolled, the checks
//! asked of the players or rolled here); applying it. Their long projects,
//! the party's property and its upkeep, and renown when the campaign uses it.
//! The rules are `dnd_core::downtime`.

use crate::ui::{dm_read, theme};
use dnd_core::downtime::{self, coin_text, Activity, Plan, Property, Result as Outcome};
use dnd_core::rng::Rng;
use dnd_core::World;
use eframe::egui;
use std::collections::BTreeMap;

/// What is picked in the list.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum Picked {
    /// What each character does this period.
    #[default]
    Period,
    Property,
    Rivals,
    /// To read, by id.
    Activity(String),
    Lifestyle(String),
}

#[derive(Default)]
pub struct DowntimeState {
    pub picked: Picked,
    pub days: u32,
    pub plans: BTreeMap<String, Plan>,
    /// A plan's dice (so it rolls the same when resolved again), its result,
    /// and whether it was applied.
    pub seeds: BTreeMap<String, u64>,
    pub results: BTreeMap<String, (Outcome, bool)>,
    pub errors: BTreeMap<String, String>,
    pub new_property: (String, String, String),
    pub find: String,
    /// An activity being made or changed.
    pub making: Option<Making>,
    /// A rival being added (name, who), and steps being written, by rival.
    pub new_rival: (String, String),
    pub new_step: BTreeMap<String, (String, bool)>,
}

/// The DM's own downtime option in the making: the activity, its d100 table
/// (for "other"), and whether it is new.
pub struct Making {
    pub a: Activity,
    pub table: Vec<downtime::Outcome>,
    pub new: bool,
}

pub fn page(ui: &mut egui::Ui, st: &mut DowntimeState, w: &mut World) -> bool {
    let mut changed = false;
    if st.days == 0 {
        st.days = 7;
    }
    // picture-taking: DND_DM_DOWNTIME=make opens the form, filled in
    if std::env::var("DND_DM_SHOT").is_ok() && std::env::var("DND_DM_DOWNTIME").as_deref() == Ok("make") && st.making.is_none() && st.days == 7 {
        st.days = 8;
        let a = Activity { name: "Pit fighting".into(), kind: "other".into(), check: "skill:athletics".into(), dc: 12, adds: "level".into(), cost_per_day: "1 sp".into(), summary: "Fights in the pits below the market, for the purse.".into(), ..Default::default() };
        let table = vec![downtime::Outcome { roll: (1, 40), text: "Beaten: the purse goes to someone else.".into(), ..Default::default() }, downtime::Outcome { roll: (41, 999), text: "A win.".into(), gold: "+2d6x5".into(), ..Default::default() }];
        st.making = Some(Making { a, table, new: true });
    }
    if let Some(m) = st.making.as_mut() {
        return make(ui, m, w).map(|save| {
            let m = st.making.take().unwrap();
            if save {
                keep(w, m);
            }
            true
        }).unwrap_or(false);
    }
    let d = w.downtime().into_owned();
    // picture-taking: DND_DM_DOWNTIME=rivals shows only the rivals
    if std::env::var("DND_DM_SHOT").is_ok() && std::env::var("DND_DM_DOWNTIME").as_deref() == Ok("rivals") {
        theme::section(ui, "Rivals");
        return rivals(ui, st, w, &d);
    }
    if st.picked == Picked::Period && std::env::var("DND_DM_SHOT").is_ok() {
        if let Some(id) = std::env::var("DND_DM_SELECT").ok().filter(|id| d.activity(id).is_some()) {
            st.picked = Picked::Activity(id);
        }
    }
    let own: Vec<String> = w.campaign.downtime.activities.iter().map(|a| a.id.clone()).collect();
    dm_read::columns(ui, "downtime", st, |ui, st| list(ui, st, &own, &d), |ui, st| {
        changed = match st.picked.clone() {
            Picked::Period => period(ui, st, w, &d),
            Picked::Property => {
                theme::section(ui, "Property");
                properties(ui, st, w, &d)
            }
            Picked::Rivals => {
                theme::section(ui, "Rivals");
                rivals(ui, st, w, &d)
            }
            Picked::Activity(id) => {
                match d.activity(&id) {
                    Some(a) => read(ui, st, w, &d, a),
                    None => st.picked = Picked::Period,
                }
                false
            }
            Picked::Lifestyle(id) => {
                let Some(l) = d.lifestyle(&id) else { return };
                ui.heading(&l.name);
                dm_read::row(ui, "Costs", if l.per_day.is_empty() { "nothing" } else { &l.per_day });
                ui.label(theme::muted("for each day, for each character who lives so"));
                ui.add_space(4.0);
                ui.label(l.description.trim());
                false
            }
        };
    });
    changed
}

/// Everything to pick: the period and what the party has, then each activity
/// and lifestyle to read.
fn list(ui: &mut egui::Ui, st: &mut DowntimeState, own: &[String], d: &downtime::Downtime) {
    let mut line = |ui: &mut egui::Ui, to: Picked, text: &str| {
        if dm_read::pick(ui, st.picked == to, text) {
            st.picked = to;
        }
    };
    theme::section(ui, "This campaign");
    line(ui, Picked::Period, "Who does what");
    line(ui, Picked::Property, "Property");
    line(ui, Picked::Rivals, "Rivals");
    let (mine, books): (Vec<&Activity>, Vec<&Activity>) = d.activities.iter().partition(|a| own.contains(&a.id));
    for (title, some) in [("Your own", mine), ("Activities", books)] {
        if !some.is_empty() {
            theme::section(ui, title);
        }
        for a in some {
            line(ui, Picked::Activity(a.id.clone()), &a.name);
        }
    }
    if !d.lifestyles.is_empty() {
        theme::section(ui, "Lifestyles");
    }
    for l in &d.lifestyles {
        line(ui, Picked::Lifestyle(l.id.clone()), &l.name);
    }
    ui.add_space(8.0);
    own_options(ui, st);
}

/// The tables an activity is rolled on: their names here, and their ids.
fn tables_of(a: &Activity) -> Vec<(String, String)> {
    let main = match a.kind.as_str() {
        "carouse" => "carousing",
        "business" => "business",
        "sell" => "selling",
        _ => a.id.as_str(),
    };
    let mut v = vec![("What comes of it".to_string(), main.to_string()), ("Complications".into(), format!("{}_complications", a.id))];
    for c in a.choices.iter().filter(|c| !c.complications.is_empty()) {
        match v.iter_mut().find(|t| t.1 == c.complications) {
            Some(_) => {}
            None => v.push((format!("Complications: {}", c.name), c.complications.clone())),
        }
    }
    v
}

/// An activity in full: what it takes, how it goes, and its tables.
fn read(ui: &mut egui::Ui, st: &mut DowntimeState, w: &World, d: &downtime::Downtime, a: &Activity) {
    ui.heading(&a.name);
    if !a.summary.is_empty() {
        ui.label(theme::muted(a.summary.trim()));
    }
    ui.add_space(4.0);
    let life = |id: &str| d.lifestyle(id).map(|l| l.name.to_lowercase()).unwrap_or_else(|| id.to_string());
    let roll = |r: &str| w.campaign.characters.first().and_then(|c| w.roll_line(&c.id, r)).map(|x| x.0).unwrap_or_else(|| r.rsplit(':').next().unwrap_or(r).replace('_', " "));
    if a.days > 0 {
        dm_read::row(ui, "Takes", &format!("{} days", a.days));
    }
    dm_read::row(ui, "Costs", &if a.cost_per_day.is_empty() { String::new() } else { format!("{} a day", a.cost_per_day) });
    if !a.charges.is_empty() {
        dm_read::row(ui, "Lifestyle", &format!("costs a {} one instead of their own", life(&a.charges)));
    }
    if !a.covers.is_empty() {
        dm_read::row(ui, "Earns", &format!("a {} lifestyle", life(&a.covers)));
    }
    dm_read::row(ui, "Progress", &if a.progress.is_empty() { String::new() } else { format!("{} of its value a day", a.progress) });
    if !a.check.is_empty() {
        dm_read::row(ui, "Check", &format!("{}{}", roll(&a.check), if a.dc > 0 { format!(" DC {}", a.dc) } else { String::new() }));
    }
    let checks: Vec<String> = a.checks.iter().map(|c| if c.label.is_empty() { roll(&c.roll) } else { c.label.clone() }).collect();
    dm_read::row(ui, "Checks", &checks.join(", "));
    dm_read::row(ui, "Each DC", &a.dc_roll);
    if a.stake.1 > 0 {
        dm_read::row(ui, "Stake", &format!("{} to {} gp", a.stake.0, a.stake.1));
    }
    if a.complication > 0 {
        dm_read::row(ui, "Complication", &format!("{}% chance for each {} days", a.complication, a.complication_days.max(1)));
    }
    ui.add_space(4.0);
    ui.label(a.description.trim());
    if !a.page.is_empty() {
        ui.label(theme::muted(&a.page).small());
    }
    ui.add_space(6.0);
    if !w.campaign.characters.is_empty() {
        ui.horizontal_wrapped(|ui| {
            ui.label("Plan it for");
            for c in &w.campaign.characters {
                if ui.button(&c.name).on_hover_text("They do this in the period being planned").clicked() {
                    let plan = st.plans.entry(c.id.clone()).or_insert_with(|| Plan { character: c.id.clone(), ..Default::default() });
                    plan.activity = a.id.clone();
                    st.results.remove(&c.id);
                    st.seeds.remove(&c.id);
                    st.picked = Picked::Period;
                }
            }
        });
    }
    if w.campaign.downtime.activities.iter().any(|o| o.id == a.id) && ui.button("✏ Change").clicked() {
        let table = d.outcomes.iter().filter(|o| o.table == a.id).cloned().collect();
        st.making = Some(Making { a: a.clone(), table, new: false });
    }
    let choices: Vec<String> = a.choices.iter().map(|c| {
        let facts = [if c.dc > 0 { format!("DC {}", c.dc) } else { String::new() }, if c.cost.is_empty() { String::new() } else { format!("costs {}", c.cost) }, if c.gold.is_empty() { String::new() } else { format!("worth {}", c.gold) }];
        let facts = facts.into_iter().filter(|f| !f.is_empty()).collect::<Vec<_>>().join(", ");
        if facts.is_empty() { c.name.clone() } else { format!("{}: {facts}", c.name) }
    }).collect();
    if !choices.is_empty() {
        theme::section(ui, "To choose from");
    }
    for c in choices {
        ui.label(format!("• {c}"));
    }
    for (title, id) in tables_of(a) {
        let lines: Vec<_> = d.outcomes.iter().filter(|o| o.table == id).map(|o| (dm_read::totals(o.roll), o.text.clone())).collect();
        dm_read::table(ui, &title, &lines);
    }
}

/// The period being planned: its days, and what each character does in it.
fn period(ui: &mut egui::Ui, st: &mut DowntimeState, w: &mut World, d: &downtime::Downtime) -> bool {
    let mut changed = false;
    if d.activities.is_empty() {
        ui.label(theme::muted("No downtime activities: the app's content has the SRD's; a book's go in a downtime.toml in a pack."));
        return false;
    }
    ui.horizontal_wrapped(|ui| {
        ui.label("Days of downtime");
        ui.add(egui::DragValue::new(&mut st.days).range(1..=3650));
        let dated = w.setting.is_some() && w.campaign.date.is_some();
        let label = if dated { format!("⏩ Move the date on {} days", st.days) } else { format!("⏩ {} days pass", st.days) };
        if ui.button(label).on_hover_text("Do this once the period is over: upkeep comes due by it").clicked() {
            w.days_pass(st.days);
            w.campaign.log(format!("{} days of downtime pass", st.days));
            st.results.clear();
            st.seeds.clear();
            changed = true;
        }
        if ui.button("New period").on_hover_text("Clear the results to plan another").clicked() {
            st.results.clear();
            st.seeds.clear();
            st.errors.clear();
        }
    });
    // upkeep due
    for (i, owed) in w.upkeep_due() {
        let p = w.campaign.properties[i].clone();
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(theme::ORANGE, format!("Upkeep due: {} owes {} days ({})", p.name, owed, coin_text(p.per_day_cp * owed as u64)));
            if ui.button("Pay").clicked() {
                match w.pay_upkeep(i, owed) {
                    Ok(line) => w.campaign.log(line),
                    Err(e) => {
                        st.errors.insert("upkeep".into(), e);
                    }
                }
                changed = true;
            }
        });
    }
    if let Some(e) = st.errors.get("upkeep") {
        ui.colored_label(theme::BAD, e);
    }
    ui.add_space(6.0);
    let ids: Vec<String> = w.campaign.characters.iter().map(|c| c.id.clone()).collect();
    // picture-taking: DND_DM_DOWNTIME=<activity id> for the first character, resolved
    if let (true, Ok(act), Some(first)) = (std::env::var("DND_DM_SHOT").is_ok() && st.results.is_empty(), std::env::var("DND_DM_DOWNTIME"), ids.first()) {
        let totals = std::env::var("DND_DM_TOTALS").map(|t| t.split(',').filter_map(|x| x.trim().parse().ok()).collect()).unwrap_or_default();
        let plan = Plan { character: first.clone(), activity: act, days: st.days, stake: 100, totals, ..Default::default() };
        let r = w.resolve(&plan, &mut Rng::seeded(4));
        st.plans.insert(first.clone(), plan);
        st.results.insert(first.clone(), (r, false));
    }
    for id in ids {
        changed |= character_card(ui, st, w, d, &id);
    }
    changed
}

fn character_card(ui: &mut egui::Ui, st: &mut DowntimeState, w: &mut World, d: &downtime::Downtime, id: &str) -> bool {
    let mut changed = false;
    let Some(ch) = w.campaign.character(id).cloned() else { return false };
    let renown_on = w.campaign.settings.renown;
    let plan = st.plans.entry(id.to_string()).or_insert_with(|| Plan { character: id.to_string(), days: 0, ..Default::default() });
    if plan.days == 0 || plan.days > st.days {
        plan.days = st.days;
    }
    // a project finished or given up is no longer worked on
    if !plan.project.is_empty() {
        let holder = if plan.owner.is_empty() { id } else { plan.owner.as_str() };
        if !w.campaign.character(holder).is_some_and(|h| h.projects.iter().any(|p| p.id == plan.project)) {
            plan.project.clear();
            plan.owner.clear();
        }
    }
    let mut resolve = false;
    let mut apply = false;
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new(&ch.name).strong().size(16.0));
            ui.label(theme::muted(coin_text(ch.currency.in_copper())));
            ui.label("Lifestyle");
            let mut life = ch.lifestyle.clone();
            let shown = d.lifestyle(&life).map(|l| format!("{} ({})", l.name, if l.per_day.is_empty() { "free".into() } else { format!("{} a day", l.per_day) })).unwrap_or_else(|| "— none —".into());
            egui::ComboBox::from_id_salt(("life", id)).selected_text(shown).show_ui(ui, |ui| {
                ui.selectable_value(&mut life, String::new(), "— none —");
                for l in &d.lifestyles {
                    let r = ui.selectable_value(&mut life, l.id.clone(), format!("{} ({})", l.name, if l.per_day.is_empty() { "free".into() } else { l.per_day.clone() }));
                    if !l.description.is_empty() {
                        r.on_hover_text(&l.description);
                    }
                }
            });
            if life != ch.lifestyle {
                if let Some(c) = w.campaign.character_mut(id) {
                    c.lifestyle = life;
                }
                changed = true;
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("Does");
            let act = d.activity(&plan.activity);
            egui::ComboBox::from_id_salt(("act", id)).selected_text(act.map(|a| a.name.clone()).unwrap_or_else(|| "— nothing —".into())).width(200.0).show_ui(ui, |ui| {
                ui.selectable_value(&mut plan.activity, String::new(), "— nothing —");
                for a in &d.activities {
                    if a.kind == "renown" && !renown_on {
                        continue;
                    }
                    let r = ui.selectable_value(&mut plan.activity, a.id.clone(), &a.name);
                    if !a.summary.is_empty() {
                        r.on_hover_text(&a.summary);
                    }
                }
            });
            ui.label("for");
            ui.add(egui::DragValue::new(&mut plan.days).range(1..=st.days).suffix(" days"));
        });
        if let Some(a) = d.activity(&plan.activity).cloned() {
            if !a.summary.is_empty() {
                ui.label(theme::muted(&a.summary).small());
            }
            if !a.page.is_empty() {
                ui.label(theme::muted(&a.page).small());
            }
            details(ui, plan, w, d, &a, &ch, &mut st.find);
            ui.horizontal(|ui| {
                if ui.add(theme::primary("🎲 Resolve")).clicked() {
                    resolve = true;
                }
                if st.results.contains_key(id) && w.complications_table(plan).is_some() && ui.button("🎲 A complication").on_hover_text("Roll one on its complications table, whatever the chance").clicked() {
                    if let Some(line) = w.roll_complication(plan, &mut Rng::from_time()) {
                        if let Some((r, _)) = st.results.get_mut(id) {
                            r.lines.push(line);
                        }
                    }
                }
            });
        }
        // what it came to
        if let Some((r, applied)) = st.results.get(id).cloned() {
            ui.separator();
            for l in &r.lines {
                ui.label(l);
            }
            let made = plan.totals.len();
            for (i, (roll, dc, why)) in r.checks.iter().enumerate() {
                let what = w.roll_line(id, roll).map(|x| x.0).unwrap_or_else(|| roll.clone());
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new(format!("{what}{} for {why}", if *dc > 0 { format!(" DC {dc}") } else { String::new() })).strong());
                    if ui.button("🎲 Ask the player").clicked() {
                        crate::ui::roll_asks::start_for(ui.ctx(), vec![id.to_string()], roll, (*dc).max(1), why);
                    }
                    if i == 0 {
                        let mut total = st.errors.get(&format!("total:{id}")).and_then(|t| t.parse().ok()).unwrap_or(10);
                        ui.label("their total");
                        if ui.add(egui::DragValue::new(&mut total).range(-10..=60)).changed() {
                            st.errors.insert(format!("total:{id}"), total.to_string());
                        }
                        if ui.button("Use it").clicked() {
                            plan.totals.truncate(made);
                            plan.totals.push(total);
                            resolve = true;
                        }
                        if ui.button("Roll here").clicked() {
                            let bonus = w.roll_line(id, roll).map(|x| x.1).unwrap_or(0);
                            let t = Rng::from_time().roll_die(20) as i32 + bonus;
                            plan.totals.truncate(made);
                            plan.totals.push(t);
                            resolve = true;
                        }
                    }
                });
            }
            if applied {
                ui.label(theme::muted("Applied."));
            } else if r.checks.is_empty() && ui.add(theme::primary("✔ Apply")).on_hover_text("Pay and gain the coins, move the project on, and log it").clicked() {
                apply = true;
            }
        }
        if let Some(e) = st.errors.get(id) {
            ui.colored_label(theme::BAD, e);
        }
        // projects and renown
        if !ch.projects.is_empty() {
            ui.separator();
            let mut drop = None;
            let mut skip = None;
            for (i, p) in ch.projects.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(&p.name);
                    ui.add(egui::ProgressBar::new(p.done as f32 / p.needed.max(1) as f32).text(p.progress_text()).desired_width(220.0));
                    let helpers: Vec<String> = p.helpers.iter().filter_map(|h| w.campaign.character(h).map(|c| c.name.clone())).collect();
                    if !helpers.is_empty() {
                        ui.label(theme::muted(format!("helped by {}", helpers.join(", "))));
                    }
                    if p.kind == "level" && ui.small_button("Skip the training").on_hover_text("Give the level now").clicked() {
                        skip = Some(i);
                    }
                    if ui.small_button("✖").on_hover_text("Give up the project").clicked() {
                        drop = Some(i);
                    }
                });
            }
            if let Some(c) = w.campaign.character_mut(id) {
                if let Some(i) = skip {
                    c.projects.remove(i);
                    c.level_ups += 1;
                    changed = true;
                } else if let Some(i) = drop {
                    c.projects.remove(i);
                    changed = true;
                }
            }
        }
        if renown_on {
            ui.horizontal_wrapped(|ui| {
                ui.label(theme::muted("Renown"));
                let mut renown = ch.renown.clone();
                for (org, n) in renown.iter_mut() {
                    ui.label(org);
                    ui.add(egui::DragValue::new(n).range(0..=50));
                }
                if renown != ch.renown {
                    if let Some(c) = w.campaign.character_mut(id) {
                        c.renown = renown.into_iter().filter(|(_, n)| *n > 0).collect();
                    }
                    changed = true;
                }
            });
        }
    });
    if resolve {
        let seed = *st.seeds.entry(id.to_string()).or_insert_with(|| Rng::from_time().roll_die(1_000_000) as u64);
        let plan = st.plans[id].clone();
        let r = w.resolve(&plan, &mut Rng::seeded(seed));
        st.results.insert(id.to_string(), (r, false));
        st.errors.remove(id);
    }
    if apply {
        let plan = st.plans[id].clone();
        let r = st.results[id].0.clone();
        match w.apply(&plan, &r) {
            Ok(_) => {
                st.results.get_mut(id).unwrap().1 = true;
                // others working on the same project resolve again
                let key = |p: &Plan| (if p.owner.is_empty() { p.character.clone() } else { p.owner.clone() }, p.project.clone());
                if !plan.project.is_empty() {
                    let same: Vec<String> = st.plans.iter().filter(|(o, p)| o.as_str() != id && key(p) == key(&plan)).map(|(o, _)| o.clone()).collect();
                    for o in same {
                        if st.results.get(&o).is_some_and(|x| !x.1) {
                            st.results.remove(&o);
                        }
                    }
                }
                // a new project is now the one worked on
                if let Some(p) = &r.start {
                    if let Some(pl) = st.plans.get_mut(id) {
                        pl.project = p.id.clone();
                    }
                }
                if let Some(pl) = st.plans.get_mut(id) {
                    pl.totals.clear();
                }
                st.seeds.remove(id);
                changed = true;
            }
            Err(e) => {
                st.errors.insert(id.to_string(), e);
            }
        }
    }
    changed
}

/// What the activity needs: the project, the item, the place...
fn details(ui: &mut egui::Ui, plan: &mut Plan, w: &World, d: &downtime::Downtime, a: &downtime::Activity, ch: &dnd_core::model::Character, find: &mut String) {
    // their own projects of the kind, and others' they can help with:
    // (whose, the project, how it is shown)
    let fits = |p: &downtime::Project| p.kind == a.kind || (a.kind == "train" && p.kind == "level");
    let mut projects: Vec<(String, &downtime::Project, String)> = ch.projects.iter().filter(|p| fits(p)).map(|p| (String::new(), p, format!("{} ({})", p.name, p.progress_text()))).collect();
    if downtime::HELPED.contains(&a.kind.as_str()) {
        for o in w.campaign.characters.iter().filter(|o| o.id != ch.id) {
            for p in o.projects.iter().filter(|p| p.kind == a.kind) {
                projects.push((o.id.clone(), p, format!("Help {}: {} ({})", o.name, p.name, p.progress_text())));
            }
        }
    }
    let project_pick = |ui: &mut egui::Ui, plan: &mut Plan| {
        let mine = |o: &String| o.is_empty() || *o == ch.id;
        let picked = |o: &String, p: &downtime::Project, plan: &Plan| p.id == plan.project && (mine(o) && mine(&plan.owner) || *o == plan.owner);
        let shown = projects.iter().find(|(o, p, _)| picked(o, p, plan)).map(|x| x.2.clone()).unwrap_or_else(|| "a new one".into());
        egui::ComboBox::from_id_salt(("proj", &ch.id)).selected_text(shown).width(260.0).show_ui(ui, |ui| {
            if ui.selectable_label(plan.project.is_empty(), "a new one").clicked() {
                plan.project.clear();
                plan.owner.clear();
            }
            for (o, p, text) in &projects {
                if ui.selectable_label(picked(o, p, plan), text).clicked() {
                    plan.project = p.id.clone();
                    plan.owner = o.clone();
                }
            }
        });
    };
    ui.horizontal_wrapped(|ui| match a.kind.as_str() {
        "craft" | "magic_item" => {
            ui.label("Working on");
            project_pick(ui, plan);
            if plan.project.is_empty() {
                ui.add(egui::TextEdit::singleline(find).hint_text("find an item").desired_width(140.0));
                let q = find.to_lowercase();
                let magic = a.kind == "magic_item";
                let mut items: Vec<(&String, &dnd_core::model::Item)> = w.library.items.iter().filter(|(_, i)| if magic && !a.crafting.is_empty() { downtime::craft_for(a, i).is_some() } else if magic { !i.rarity.is_empty() && !i.is_mundane() } else { i.is_mundane() && downtime::coins(&i.cost).unwrap_or(0) > 0 }).filter(|(_, i)| q.is_empty() || i.name.to_lowercase().contains(&q)).collect();
                items.sort_by(|x, y| x.1.name.cmp(&y.1.name));
                let shown = w.library.items.get(&plan.what).map(|i| i.name.clone()).unwrap_or_else(|| "— item —".into());
                egui::ComboBox::from_id_salt(("item", &ch.id)).selected_text(shown).height(300.0).show_ui(ui, |ui| {
                    for (iid, i) in items.into_iter().take(200) {
                        let note = if let Some((days, gp)) = downtime::craft_for(a, i).filter(|_| magic) { format!("{days} days, {gp} gp") } else if magic { d.rarity(&i.rarity).map(|r| format!("{}, {} gp, level {}", i.rarity, r.craft_cost, r.min_level)).unwrap_or_else(|| i.rarity.clone()) } else { i.cost.clone() };
                        ui.selectable_value(&mut plan.what, iid.clone(), format!("{} ({note})", i.name));
                    }
                });
            }
        }
        "train" => {
            ui.label("Working on");
            project_pick(ui, plan);
            if plan.project.is_empty() {
                let (mut kind, mut name) = plan.what.split_once(':').map(|(k, n)| (k.to_string(), n.to_string())).unwrap_or(("language".into(), plan.what.clone()));
                theme::choice(ui, &mut kind, "language".to_string(), "a language");
                theme::choice(ui, &mut kind, "tool".to_string(), "a tool");
                ui.add(egui::TextEdit::singleline(&mut name).hint_text(if kind == "language" { "Elvish" } else { "Smith's Tools" }).desired_width(140.0));
                plan.what = format!("{kind}:{name}");
            }
        }
        "stronghold" => {
            ui.label("Building");
            project_pick(ui, plan);
            if plan.project.is_empty() {
                egui::ComboBox::from_id_salt(("build", &ch.id)).selected_text(if plan.what.is_empty() { "— what —".to_string() } else { plan.what.clone() }).show_ui(ui, |ui| {
                    for k in d.properties.iter().filter(|k| k.build_days > 0) {
                        ui.selectable_value(&mut plan.what, k.name.clone(), format!("{} ({} gp, {} days)", k.name, k.build_cost, k.build_days));
                    }
                });
            }
        }
        "renown" => {
            ui.label("With");
            project_pick(ui, plan);
            if plan.project.is_empty() {
                ui.add(egui::TextEdit::singleline(&mut plan.what).hint_text("an organization").desired_width(180.0));
            }
        }
        "sell" => {
            ui.label("Selling");
            let shown = ch.inventory.get(plan.slot).map(|s| w.library.item_for(s).map(|i| i.name.clone()).unwrap_or_else(|| s.item.clone())).unwrap_or_else(|| "— item —".into());
            egui::ComboBox::from_id_salt(("sell", &ch.id)).selected_text(shown).show_ui(ui, |ui| {
                for (i, s) in ch.inventory.iter().enumerate() {
                    if let Some(it) = w.library.item_for(s).filter(|it| !it.is_mundane() && d.rarity(&it.rarity).is_some_and(|r| r.price > 0)) {
                        ui.selectable_value(&mut plan.slot, i, format!("{} ({})", it.name, it.rarity));
                    }
                }
            });
        }
        "business" => {
            ui.label("The business");
            let owned: Vec<&Property> = w.campaign.properties.iter().filter(|p| p.business).collect();
            if owned.is_empty() {
                ui.label(theme::muted("none yet: add one under Property and tick Business"));
            }
            let shown = owned.iter().find(|p| p.id == plan.property).map(|p| p.name.clone()).unwrap_or_else(|| "— which —".into());
            egui::ComboBox::from_id_salt(("biz", &ch.id)).selected_text(shown).show_ui(ui, |ui| {
                for p in owned {
                    ui.selectable_value(&mut plan.property, p.id.clone(), format!("{}{}", p.name, if p.debts > 0 { format!(" ({} debts)", p.debts) } else { String::new() }));
                }
            });
        }
        "rumors" => {
            ui.label("In a");
            for s in &d.settlements {
                theme::choice(ui, &mut plan.settlement, s.size.clone(), &s.size);
            }
        }
        "checks" => {
            if !a.choices.is_empty() {
                ui.label("Going for");
                let shown = a.choices.get(plan.choice).map(|c| c.name.clone()).unwrap_or_else(|| "— which —".into());
                egui::ComboBox::from_id_salt(("choice", &ch.id)).selected_text(shown).show_ui(ui, |ui| {
                    for (i, c) in a.choices.iter().enumerate() {
                        let mut bits = Vec::new();
                        if c.dc > 0 {
                            bits.push(format!("DC {}", c.dc));
                        }
                        if !c.gold.is_empty() {
                            bits.push(format!("for {}", c.gold));
                        }
                        if !c.cost.is_empty() {
                            bits.push(format!("costs {}", c.cost));
                        }
                        let text = if bits.is_empty() { c.name.clone() } else { format!("{} ({})", c.name, bits.join(", ")) };
                        ui.selectable_value(&mut plan.choice, i, text);
                    }
                });
            }
            if a.stake.1 > 0 {
                if plan.stake == 0 {
                    plan.stake = a.stake.0;
                }
                ui.label("Stake");
                ui.add(egui::DragValue::new(&mut plan.stake).range(a.stake.0..=a.stake.1).suffix(" gp"));
            }
            if a.bonus_gp > 0 {
                ui.label("Spends more");
                ui.add(egui::DragValue::new(&mut plan.spend).range(0..=100_000).suffix(" gp")).on_hover_text(format!("+1 to the check for each {} gp", a.bonus_gp));
            }
            if a.sells {
                ui.label("Selling");
                let priced = |it: &dnd_core::model::Item| a.prices.iter().any(|p| p.base > 0 && p.rarity.eq_ignore_ascii_case(&it.rarity));
                let shown = ch.inventory.get(plan.slot).map(|s| w.library.item_for(s).map(|i| i.name.clone()).unwrap_or_else(|| s.item.clone())).unwrap_or_else(|| "— item —".into());
                egui::ComboBox::from_id_salt(("sell", &ch.id)).selected_text(shown).show_ui(ui, |ui| {
                    for (i, s) in ch.inventory.iter().enumerate() {
                        if let Some(it) = w.library.item_for(s).filter(|it| !it.is_mundane() && priced(it)) {
                            ui.selectable_value(&mut plan.slot, i, format!("{} ({})", it.name, it.rarity));
                        }
                    }
                });
            }
        }
        "profession" => {
            ui.checkbox(&mut plan.guild, "In an organization (a temple, a guild)");
            ui.checkbox(&mut plan.performer, "As a performer (Performance)");
        }
        _ => {}
    });
}

fn properties(ui: &mut egui::Ui, st: &mut DowntimeState, w: &mut World, d: &downtime::Downtime) -> bool {
    let mut changed = false;
    let names: Vec<(String, String)> = w.campaign.characters.iter().map(|c| (c.id.clone(), c.name.clone())).collect();
    let mut remove = None;
    let dated = w.setting.is_some() && w.campaign.date.is_some();
    let statuses: Vec<String> = w
        .campaign
        .properties
        .iter()
        .map(|p| match (&p.paid, dated) {
            (Some(paid), true) => {
                let since = w.days_since(paid).unwrap_or(0);
                if since >= downtime::UPKEEP_DAYS { format!("owes {since} days") } else { format!("paid; due in {} days", downtime::UPKEEP_DAYS - since) }
            }
            _ => format!("{} days unpaid", p.unpaid_days),
        })
        .collect();
    if w.campaign.properties.is_empty() {
        ui.label(theme::muted("The party owns nothing yet."));
    }
    egui::Grid::new("properties").striped(true).num_columns(6).spacing([10.0, 4.0]).show(ui, |ui| {
        for (i, p) in w.campaign.properties.iter_mut().enumerate() {
            changed |= ui.add(egui::TextEdit::singleline(&mut p.name).desired_width(160.0)).changed();
            ui.label(theme::muted(&p.kind));
            let owner = names.iter().find(|n| n.0 == p.owner).map(|n| n.1.clone()).unwrap_or_else(|| "— owner —".into());
            egui::ComboBox::from_id_salt(("owner", i)).selected_text(owner).show_ui(ui, |ui| {
                for (cid, n) in &names {
                    changed |= ui.selectable_value(&mut p.owner, cid.clone(), n).changed();
                }
            });
            ui.label(format!("{} a day", coin_text(p.per_day_cp)));
            changed |= ui.checkbox(&mut p.business, "Business").on_hover_text("It earns: run it in downtime (Running a business)").changed();
            ui.horizontal(|ui| {
                ui.label(theme::muted(&statuses[i]));
                if ui.small_button("✖").clicked() {
                    remove = Some(i);
                }
            });
            ui.end_row();
        }
    });
    if let Some(i) = remove {
        w.campaign.properties.remove(i);
        changed = true;
    }
    ui.horizontal_wrapped(|ui| {
        let (kind, name, owner) = &mut st.new_property;
        egui::ComboBox::from_id_salt("new_prop_kind").selected_text(if kind.is_empty() { "— kind —".to_string() } else { kind.clone() }).show_ui(ui, |ui| {
            for k in &d.properties {
                ui.selectable_value(kind, k.name.clone(), format!("{} ({} a day)", k.name, k.per_day));
            }
        });
        ui.add(egui::TextEdit::singleline(name).hint_text("its name").desired_width(160.0));
        let shown = names.iter().find(|n| &n.0 == owner).map(|n| n.1.clone()).unwrap_or_else(|| "— owner —".into());
        egui::ComboBox::from_id_salt("new_prop_owner").selected_text(shown).show_ui(ui, |ui| {
            for (cid, n) in &names {
                ui.selectable_value(owner, cid.clone(), n);
            }
        });
        if ui.add_enabled(!kind.is_empty(), egui::Button::new("➕ Add property")).clicked() {
            let per = d.property_kind(kind).and_then(|k| downtime::coins(&k.per_day)).unwrap_or(0);
            let id = format!("property_{}", w.campaign.properties.len() + 1);
            let name = if name.trim().is_empty() { kind.clone() } else { name.trim().to_string() };
            w.campaign.properties.push(Property { id, name, kind: kind.clone(), owner: owner.clone(), per_day_cp: per, paid: w.campaign.date.clone(), ..Default::default() });
            st.new_property = Default::default();
            changed = true;
        }
    });
    if d.properties.is_empty() {
        ui.label(theme::muted("No upkeep table: a book's goes in a downtime.toml ([[properties]])."));
    }
    changed
}

/// The campaign's rivals: who they are, what they want and have, and their
/// plan's steps, the next of which moves on when downtime is resolved.
fn rivals(ui: &mut egui::Ui, st: &mut DowntimeState, w: &mut World, d: &downtime::Downtime) -> bool {
    let mut changed = false;
    if w.campaign.rivals.is_empty() {
        ui.label(theme::muted("No rivals yet. Two or three at a time is plenty: each period of downtime, the next step of one of their plans comes to pass."));
    }
    let mut step = None;
    let mut remove = None;
    for r in w.campaign.rivals.iter_mut() {
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                changed |= ui.add(egui::TextEdit::singleline(&mut r.name).font(egui::TextStyle::Heading).desired_width(220.0)).changed();
                changed |= ui.add(egui::TextEdit::singleline(&mut r.who).hint_text("who they are").desired_width(520.0)).changed();
                if ui.small_button("✖").on_hover_text("Remove this rival").clicked() {
                    remove = Some(r.id.clone());
                }
            });
            egui::Grid::new(("rival", &r.id)).num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
                ui.label(theme::muted("Wants"));
                changed |= ui.add(egui::TextEdit::singleline(&mut r.goal).hint_text("their goal").desired_width(700.0)).changed();
                ui.end_row();
                ui.label(theme::muted("Has"));
                changed |= ui.add(egui::TextEdit::singleline(&mut r.assets).hint_text("money, friends, magic, a title...").desired_width(700.0)).changed();
                ui.end_row();
            });
            let next = r.steps.iter().position(|s| !s.done);
            let mut drop = None;
            for (i, s) in r.steps.iter_mut().enumerate() {
                ui.horizontal_wrapped(|ui| {
                    changed |= ui.checkbox(&mut s.done, "").changed();
                    let kind = if s.action { "Action" } else { "Event" };
                    let text = format!("{kind}: {}", s.text);
                    if Some(i) == next {
                        ui.label(egui::RichText::new(format!("▶ {text}")).strong());
                    } else if s.done {
                        ui.label(theme::muted(text));
                    } else {
                        ui.label(text);
                    }
                    if ui.small_button("✖").clicked() {
                        drop = Some(i);
                    }
                });
            }
            if let Some(i) = drop {
                r.steps.remove(i);
                changed = true;
            }
            ui.horizontal_wrapped(|ui| {
                let (text, action) = st.new_step.entry(r.id.clone()).or_insert_with(|| (String::new(), true));
                theme::choice(ui, action, true, "Action");
                theme::choice(ui, action, false, "Event");
                ui.add(egui::TextEdit::singleline(text).hint_text("the next step of their plan").desired_width(320.0));
                if ui.add_enabled(!text.trim().is_empty(), egui::Button::new("➕ Step")).clicked() {
                    r.steps.push(downtime::RivalStep { text: text.trim().to_string(), action: *action, done: false });
                    text.clear();
                    changed = true;
                }
                if next.is_some() && ui.add(theme::primary("⏩ It happens")).on_hover_text("The next step comes to pass: it is logged").clicked() {
                    step = Some(r.id.clone());
                }
            });
            changed |= ui.add(egui::TextEdit::multiline(&mut r.notes).hint_text("notes").desired_rows(1).desired_width(f32::INFINITY)).changed();
        });
    }
    if let Some(id) = step {
        w.rival_step(&id);
        changed = true;
    }
    if let Some(id) = remove {
        w.campaign.rivals.retain(|r| r.id != id);
        changed = true;
    }
    ui.horizontal_wrapped(|ui| {
        let (name, who) = &mut st.new_rival;
        ui.add(egui::TextEdit::singleline(name).hint_text("a rival's name").desired_width(160.0));
        ui.add(egui::TextEdit::singleline(who).hint_text("who they are").desired_width(220.0));
        if !d.rival_ideas.is_empty() && ui.button("🎲 An idea").on_hover_text("Roll who they might be").clicked() {
            let i = Rng::from_time().roll_die(d.rival_ideas.len() as u32) as usize - 1;
            *who = d.rival_ideas[i].clone();
        }
        if ui.add_enabled(!name.trim().is_empty(), egui::Button::new("➕ Add rival")).clicked() {
            let (n, wh) = std::mem::take(&mut st.new_rival);
            w.add_rival(&n, &wh);
            changed = true;
        }
    });
    changed
}

/// How each kind of activity is run, in a few words, for the form.
const KIND_NAMES: [(&str, &str); 14] = [
    ("other", "Your own: a cost, a check and a d100 table, as you like"),
    ("craft", "Crafting: a project of an item's value"),
    ("magic_item", "Crafting a magic item: a project of its rarity's cost"),
    ("train", "Training: a project of days, then a language or tool"),
    ("profession", "Working: pays for a lifestyle"),
    ("recuperate", "Recuperating: days, then a check"),
    ("research", "Researching: a cost a day"),
    ("carouse", "Carousing: d100 + level on the carousing table"),
    ("business", "Running a business: d100 + days on the business table"),
    ("sell", "Selling a magic item: a check, then the selling table"),
    ("rites", "Rites: days, then inspiration"),
    ("rumors", "Rumors: days by the place's size, then a check"),
    ("renown", "Renown: days for each point"),
    ("stronghold", "Building: a project of a property's days"),
];

/// The checks an activity can ask for.
fn checks() -> Vec<(String, String)> {
    let abilities = [("str", "Strength"), ("dex", "Dexterity"), ("con", "Constitution"), ("int", "Intelligence"), ("wis", "Wisdom"), ("cha", "Charisma")];
    let skills = [
        ("acrobatics", "Acrobatics"), ("animal_handling", "Animal Handling"), ("arcana", "Arcana"), ("athletics", "Athletics"), ("deception", "Deception"), ("history", "History"),
        ("insight", "Insight"), ("intimidation", "Intimidation"), ("investigation", "Investigation"), ("medicine", "Medicine"), ("nature", "Nature"), ("perception", "Perception"),
        ("performance", "Performance"), ("persuasion", "Persuasion"), ("religion", "Religion"), ("sleight_of_hand", "Sleight of Hand"), ("stealth", "Stealth"), ("survival", "Survival"),
    ];
    let mut out = vec![(String::new(), "— no check —".to_string())];
    out.extend(skills.iter().map(|(k, n)| (format!("skill:{k}"), format!("{n} check"))));
    out.extend(abilities.iter().map(|(k, n)| (format!("check:{k}"), format!("{n} check"))));
    out.extend(abilities.iter().map(|(k, n)| (format!("save:{k}"), format!("{n} save"))));
    out
}

/// The buttons to make a downtime option, or change one of the DM's own.
fn own_options(ui: &mut egui::Ui, st: &mut DowntimeState) {
    ui.horizontal_wrapped(|ui| {
        if ui.button("➕ Create a downtime option").on_hover_text("An activity of your own for this campaign").clicked() {
            st.making = Some(Making { a: Activity { kind: "other".into(), ..Default::default() }, table: Vec::new(), new: true });
        }
    });
}

enum Done {
    Save,
    Cancel,
    Delete,
}

/// The form for the DM's own downtime option. `Some(true)`: keep it.
fn make(ui: &mut egui::Ui, m: &mut Making, w: &mut World) -> Option<bool> {
    let d = w.downtime().into_owned();
    let book_kinds: Vec<String> = d.activities.iter().map(|x| x.kind.clone()).collect();
    let mut done = None;
    theme::edge_scroll(ui, egui::ScrollArea::vertical().auto_shrink([false, false]), |ui| {
        theme::section(ui, if m.new { "A new downtime option" } else { "Your downtime option" });
        let a = &mut m.a;
        egui::Grid::new("make_downtime").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
            ui.label("Name");
            ui.add(egui::TextEdit::singleline(&mut a.name).hint_text("Pit fighting").desired_width(260.0));
            ui.end_row();
            if m.new {
                ui.label("Start from");
                egui::ComboBox::from_id_salt("downtime_from").selected_text("— a copy of… —").height(300.0).show_ui(ui, |ui| {
                    for x in &d.activities {
                        if ui.selectable_label(false, &x.name).clicked() {
                            let name = if a.name.trim().is_empty() { format!("{} (mine)", x.name) } else { a.name.clone() };
                            *a = Activity { id: String::new(), name, page: String::new(), ..x.clone() };
                            m.table = d.outcomes.iter().filter(|o| o.table == x.id).cloned().collect();
                        }
                    }
                });
                ui.end_row();
            }
            ui.label("How it works");
            let shown = KIND_NAMES.iter().find(|k| k.0 == a.kind).map(|k| k.1).unwrap_or("");
            egui::ComboBox::from_id_salt("downtime_kind").selected_text(shown).width(360.0).show_ui(ui, |ui| {
                // the SRD's five, and whichever others a loaded book uses
                let srd = ["other", "craft", "train", "profession", "recuperate", "research"];
                let now = a.kind.clone();
                for (k, text) in KIND_NAMES.into_iter().filter(|(k, _)| srd.contains(k) || *k == now || book_kinds.iter().any(|b| b == k)) {
                    ui.selectable_value(&mut a.kind, k.to_string(), text);
                }
            });
            ui.end_row();
            let k = a.kind.clone();
            let has = |list: &[&str]| list.contains(&k.as_str());
            if has(&["craft", "magic_item"]) {
                coins_field(ui, "A day's work", &mut a.progress, "5 gp");
            }
            if has(&["craft"]) {
                ui.label("Materials");
                ui.add(egui::DragValue::new(&mut a.materials).range(0.0..=2.0).speed(0.05).suffix(" × the value"));
                ui.end_row();
            }
            if has(&["train", "recuperate", "rites"]) {
                number(ui, if k == "train" { "Days to learn" } else { "Days at least" }, &mut a.days, 1..=3650);
            }
            if has(&["train", "research", "rumors", "other"]) {
                coins_field(ui, "Costs a day", &mut a.cost_per_day, "1 gp");
            }
            if has(&["carouse", "other"]) {
                life_field(ui, "Costs this lifestyle", &mut a.charges, &d);
            }
            if has(&["craft", "magic_item", "profession", "other"]) {
                life_field(ui, "Pays for this lifestyle", &mut a.covers, &d);
            }
            if has(&["craft", "magic_item"]) {
                life_field(ui, "Halves this lifestyle", &mut a.halves, &d);
            }
            if has(&["profession"]) {
                life_field(ui, "…in an organization", &mut a.covers_guild, &d);
                life_field(ui, "…as a performer", &mut a.covers_performer, &d);
            }
            if has(&["recuperate", "sell", "rumors", "other"]) {
                ui.label("Check");
                ui.horizontal(|ui| {
                    let list = checks();
                    let shown = list.iter().find(|c| c.0 == a.check).map(|c| c.1.clone()).unwrap_or_else(|| a.check.clone());
                    egui::ComboBox::from_id_salt("downtime_check").selected_text(shown).height(300.0).show_ui(ui, |ui| {
                        for (key, name) in list {
                            ui.selectable_value(&mut a.check, key, name);
                        }
                    });
                    if !a.check.is_empty() {
                        ui.label("DC");
                        ui.add(egui::DragValue::new(&mut a.dc).range(0..=30)).on_hover_text("0: no DC, the total is only shown");
                    }
                });
                ui.end_row();
            }
            if has(&["rites"]) {
                ui.label("Inspiration for");
                ui.add(egui::TextEdit::singleline(&mut a.inspiration).hint_text("2d6").desired_width(80.0));
                ui.end_row();
            }
            if has(&["business"]) {
                number(ui, "Days counted at most", &mut a.max_days, 0..=365);
                ui.label("Each unpaid debt");
                ui.add(egui::DragValue::new(&mut a.debt).range(-50..=0).suffix(" to the roll"));
                ui.end_row();
            }
            if has(&["renown"]) {
                number(ui, "Days × renown for +1", &mut a.days_per_renown, 1..=100);
            }
            if has(&["stronghold"]) {
                number(ui, "Days added per day away", &mut a.away_days, 0..=10);
            }
            ui.label("One line");
            ui.add(egui::TextEdit::singleline(&mut a.summary).hint_text("shown under the name").desired_width(420.0));
            ui.end_row();
            ui.label("Description");
            ui.add(egui::TextEdit::multiline(&mut a.description).desired_rows(3).desired_width(420.0));
            ui.end_row();
        });
        if a.kind == "other" {
            theme::section(ui, "Its d100 table (optional)");
            ui.horizontal(|ui| {
                ui.label("d100 +");
                theme::choice(ui, &mut a.adds, String::new(), "nothing");
                theme::choice(ui, &mut a.adds, "level".to_string(), "level");
                theme::choice(ui, &mut a.adds, "days".to_string(), "days");
            });
            let mut remove = None;
            egui::Grid::new("downtime_table").num_columns(5).spacing([8.0, 4.0]).show(ui, |ui| {
                if !m.table.is_empty() {
                    for h in ["From", "To", "What happens", "Gold (+2d6x10, -1d4x5)", ""] {
                        ui.label(theme::muted(h));
                    }
                    ui.end_row();
                }
                for (i, o) in m.table.iter_mut().enumerate() {
                    ui.add(egui::DragValue::new(&mut o.roll.0).range(-999..=999));
                    ui.add(egui::DragValue::new(&mut o.roll.1).range(-999..=999));
                    ui.add_sized([320.0, 22.0], egui::TextEdit::singleline(&mut o.text));
                    let ok = o.gold.trim().is_empty() || dnd_core::weather::change(&o.gold, &mut Rng::seeded(1)).is_some();
                    ui.add_sized([110.0, 22.0], egui::TextEdit::singleline(&mut o.gold).text_color_opt((!ok).then_some(theme::BAD)));
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut o.lifestyle_back, "lifestyle back");
                        if ui.small_button("✖").clicked() {
                            remove = Some(i);
                        }
                    });
                    ui.end_row();
                }
            });
            if let Some(i) = remove {
                m.table.remove(i);
            }
            if ui.button("➕ Add a line").clicked() {
                let from = m.table.last().map(|o| o.roll.1 + 1).unwrap_or(1);
                m.table.push(downtime::Outcome { roll: (from, (from + 19).min(100)), ..Default::default() });
            }
            let gaps = (1..=100).filter(|n| !m.table.iter().any(|o| (o.roll.0..=o.roll.1).contains(n))).count();
            if !m.table.is_empty() && gaps > 0 {
                ui.label(theme::muted(format!("{gaps} of the rolls 1-100 have no line yet.")));
            }
        }
        ui.add_space(8.0);
        let coins_ok = [&m.a.progress, &m.a.cost_per_day].iter().all(|c| downtime::coins(c).is_some());
        ui.horizontal(|ui| {
            if ui.add_enabled(!m.a.name.trim().is_empty() && coins_ok, theme::primary("✔ Save")).clicked() {
                done = Some(Done::Save);
            }
            if ui.button("Cancel").clicked() {
                done = Some(Done::Cancel);
            }
            if !m.new && ui.button("🗑 Delete").clicked() {
                done = Some(Done::Delete);
            }
        });
        if !coins_ok {
            ui.colored_label(theme::BAD, "Write coins as \"5 gp\", \"2 sp\"…");
        }
    });
    match done? {
        Done::Save => Some(true),
        Done::Cancel => Some(false),
        Done::Delete => {
            let id = m.a.id.clone();
            w.campaign.downtime.activities.retain(|a| a.id != id);
            w.campaign.downtime.outcomes.retain(|o| o.table != id);
            w.touch();
            Some(false)
        }
    }
}

fn coins_field(ui: &mut egui::Ui, label: &str, text: &mut String, hint: &str) {
    ui.label(label);
    let ok = downtime::coins(text).is_some();
    ui.add(egui::TextEdit::singleline(text).hint_text(hint).desired_width(100.0).text_color_opt((!ok).then_some(theme::BAD)));
    ui.end_row();
}

fn number(ui: &mut egui::Ui, label: &str, n: &mut u32, range: std::ops::RangeInclusive<u32>) {
    ui.label(label);
    ui.add(egui::DragValue::new(n).range(range));
    ui.end_row();
}

fn life_field(ui: &mut egui::Ui, label: &str, id: &mut String, d: &downtime::Downtime) {
    ui.label(label);
    let shown = d.lifestyle(id).map(|l| l.name.clone()).unwrap_or_else(|| "—".into());
    egui::ComboBox::from_id_salt(("downtime_life", label)).selected_text(shown).show_ui(ui, |ui| {
        ui.selectable_value(id, String::new(), "—");
        for l in &d.lifestyles {
            ui.selectable_value(id, l.id.clone(), &l.name);
        }
    });
    ui.end_row();
}

/// Keep the DM's option with the campaign, with an id nothing else has.
fn keep(w: &mut World, m: Making) {
    let Making { mut a, table, .. } = m;
    a.name = a.name.trim().to_string();
    if a.id.is_empty() {
        let base: String = a.name.to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { '_' }).collect::<String>().split('_').filter(|s| !s.is_empty()).collect::<Vec<_>>().join("_");
        let base = format!("own_{}", if base.is_empty() { "activity" } else { &base });
        let all = w.downtime().into_owned();
        let mut id = base.clone();
        let mut n = 2;
        while all.activity(&id).is_some() {
            id = format!("{base}_{n}");
            n += 1;
        }
        a.id = id;
    }
    let own = &mut w.campaign.downtime;
    match own.activities.iter_mut().find(|x| x.id == a.id) {
        Some(x) => *x = a.clone(),
        None => own.activities.push(a.clone()),
    }
    own.outcomes.retain(|o| o.table != a.id);
    if a.kind == "other" {
        own.outcomes.extend(table.into_iter().map(|o| downtime::Outcome { table: a.id.clone(), ..o }));
    }
    w.campaign.log(format!("Downtime option saved: {}", a.name));
    w.touch();
}
