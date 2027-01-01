//! DM Tools, Sidekicks: a weak creature made into a companion of the party
//! that levels with it. Making one, its choices, its levels, its gear, and
//! who runs it. The rules are `dnd_core::sidekicks`.

use crate::ui::theme;
use dnd_core::sidekicks::{Choice, Sidekick};
use dnd_core::World;
use eframe::egui;
use std::collections::BTreeMap;

#[derive(Default)]
pub struct SidekicksState {
    making: bool,
    class: String,
    creature: String,
    name: String,
    friend: String,
    dm_runs: bool,
    /// Typing to narrow a list, by the list.
    find: BTreeMap<String, String>,
    /// What the last button did, and whether it failed.
    note: Option<(String, bool)>,
    /// About to be sent off for good.
    sure: Option<u64>,
}

pub fn page(ui: &mut egui::Ui, st: &mut SidekicksState, w: &mut World) {
    if let Some(out) = crate::manual::finished("sidekick_page") {
        st.note = Some(out.map_or_else(|e| (e, true), |t| (t, false)));
    }
    if w.library.sidekicks.is_empty() && w.campaign.sidekicks.is_empty() {
        ui.label("No sidekick classes yet.");
        ui.add(egui::Label::new(theme::muted("They come from a book's sidekicks.toml in your homebrew folder: what a sidekick of each class gains at each level. The content guide (CONTENT_FORMAT) shows how to write one.")).wrap());
        return;
    }
    if w.campaign.characters.is_empty() {
        ui.label(theme::muted("A sidekick goes along with a character: add the party first."));
        return;
    }
    // picture-taking: DND_DM_SELECT=make opens the form
    if st.making || w.campaign.sidekicks.is_empty() || (std::env::var("DND_DM_SHOT").is_ok() && std::env::var("DND_DM_SELECT").as_deref() == Ok("make")) {
        make(ui, st, w);
    } else if ui.add(theme::primary("➕ New sidekick")).clicked() {
        st.making = true;
        st.note = None;
    }
    if let Some((t, bad)) = &st.note {
        ui.add(egui::Label::new(egui::RichText::new(t).color(if *bad { theme::BAD } else { theme::GOOD })).wrap());
    }
    ui.add_space(6.0);
    for sk in w.campaign.sidekicks.clone() {
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.push_id(sk.id, |ui| one(ui, st, w, &sk));
        });
        ui.add_space(6.0);
    }
}

fn say<T>(st: &mut SidekicksState, r: Result<T, String>, done: impl FnOnce(T) -> String) {
    st.note = Some(match r {
        Ok(t) => (done(t), false),
        Err(e) => (e, true),
    });
}

/// Who it goes along with, and who runs it.
fn who(ui: &mut egui::Ui, w: &World, friend: &mut String, dm_runs: &mut bool) -> bool {
    let mut changed = false;
    let shown = w.campaign.character(friend).map(|c| c.name.clone()).unwrap_or_else(|| "pick a character".into());
    ui.label("Goes along with");
    theme::short_combo(ui, "sidekick_friend", shown, 160.0, |ui| {
        for c in &w.campaign.characters {
            changed |= ui.selectable_value(friend, c.id.clone(), &c.name).changed();
        }
    });
    ui.label("Run by");
    changed |= theme::choice(ui, dm_runs, false, "their player").on_hover_text("On that player's phone, who rolls its dice").changed();
    changed |= theme::choice(ui, dm_runs, true, "the DM").changed();
    changed
}

fn make(ui: &mut egui::Ui, st: &mut SidekicksState, w: &mut World) {
    let rules = w.library.sidekicks.clone();
    if rules.is_empty() {
        return;
    }
    theme::section(ui, "New sidekick");
    if rules.class(&st.class).is_none() {
        st.class = rules.classes[0].id.clone();
    }
    if w.campaign.character(&st.friend).is_none() {
        st.friend = w.campaign.characters[0].id.clone();
    }
    ui.horizontal_wrapped(|ui| {
        ui.label("Class");
        for c in &rules.classes {
            theme::choice(ui, &mut st.class, c.id.clone(), &c.name).on_hover_text(&c.text);
        }
        if !rules.page.is_empty() {
            ui.label(theme::muted(&rules.page).small());
        }
    });
    let list = w.sidekick_creatures(&st.class);
    if !list.iter().any(|c| c.0 == st.creature) {
        st.creature.clear();
    }
    let speaks = if rules.class(&st.class).is_some_and(|c| c.speaks) { ", that speaks a language" } else { "" };
    ui.label(format!("Creature (challenge {} or lower{speaks})", rules.max_cr));
    let find = st.find.entry("creature".into()).or_default();
    ui.add(theme::line_edit(find).hint_text("Search creatures").desired_width(260.0));
    let q = find.trim().to_lowercase();
    egui::ScrollArea::vertical().id_salt("sidekick_creatures").max_height(150.0).min_scrolled_height(150.0).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            for (id, name, cr) in list.iter().filter(|c| q.is_empty() || c.1.to_lowercase().contains(&q)) {
                theme::choice(ui, &mut st.creature, id.clone(), format!("{name} ({cr})"));
            }
        });
    });
    ui.horizontal_wrapped(|ui| {
        ui.label("Name");
        let hint = w.library.creatures.get(&st.creature).map(|c| c.name.clone()).unwrap_or_default();
        ui.add(theme::line_edit(&mut st.name).hint_text(hint).desired_width(180.0));
        who(ui, w, &mut st.friend, &mut st.dm_runs);
    });
    ui.horizontal(|ui| {
        let level = w.party_level().unwrap_or(1);
        let b = ui.add_enabled(!st.creature.is_empty(), theme::primary(&format!("Make it, at level {level}")));
        if b.on_hover_text("The party's average level").on_disabled_hover_text("Pick a creature first").clicked() {
            let r = w.new_sidekick(&st.creature, &st.name, &st.class, &st.friend, st.dm_runs);
            if r.is_ok() {
                (st.making, st.creature, st.name) = (false, String::new(), String::new());
            }
            say(st, r, |_| "It joins the party. Make its choices below.".into());
        }
        if !w.campaign.sidekicks.is_empty() && ui.button("Cancel").clicked() {
            st.making = false;
        }
    });
}

fn one(ui: &mut egui::Ui, st: &mut SidekicksState, w: &mut World, sk: &Sidekick) {
    let id = sk.id;
    let class = w.library.sidekicks.class(&sk.class).cloned();
    let Some(cr) = w.library.creatures.get(&sk.creature()).cloned() else { return };
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new(&sk.name).strong().size(18.0));
        ui.label(theme::muted(format!("{} {} · {}", class.as_ref().map_or(sk.class.as_str(), |c| c.name.as_str()), sk.level, sk.base.name)));
        let (dice, die) = sk.hit_dice();
        let hp = w.sidekick_there(id).and_then(|c| w.campaign.encounter.find(&c)).map_or(sk.hp, |c| c.hp);
        ui.label(format!("{hp}/{} hit points · AC {} · Hit Dice {}/{dice} d{die}", cr.hp, cr.ac, dice.saturating_sub(sk.dice_used)));
        if w.sidekick_dead(id) {
            ui.colored_label(theme::BAD, "dead");
        } else if sk.away {
            ui.label(theme::muted("left behind"));
        }
    });
    if class.is_none() {
        ui.colored_label(theme::BAD, "Its class isn't in your books any more: it keeps the creature's own numbers.");
    }
    // a level to gain, dice to roll
    let news = w.sidekick_ready(id).is_some() || sk.owed() > 0;
    if news {
        ui.horizontal_wrapped(|ui| {
            if let Some(l) = w.sidekick_ready(id) {
                ui.colored_label(theme::ORANGE, format!("The party's average level is {}.", w.party_level().unwrap_or(l)));
                if ui.add(theme::primary(&format!("⬆ Level {l}"))).clicked() {
                    let r = w.level_sidekick(id);
                    say(st, r, |l| format!("{} is level {l}", sk.name));
                }
            }
            if sk.owed() > 0 {
                let (n, die) = (sk.owed(), sk.hit_dice().1);
                if sk.dm_runs {
                    if ui.button(format!("🎲 Roll {n}d{die} for hit points")).on_hover_text("One Hit Die, and its Constitution modifier, for each level gained").clicked() {
                        crate::manual::start(w, "sidekick_page", format!("{}: Hit Dice", sk.name), move |w| w.roll_sidekick_hp(id));
                    }
                } else {
                    let name = w.campaign.character(&sk.friend).map(|c| c.name.clone()).unwrap_or_default();
                    ui.label(theme::accent(format!("Waiting for {name}'s player to roll {n}d{die} for its hit points")));
                }
            }
        });
    }
    // ---- choices
    let choices = w.sidekick_choices(id);
    let left: usize = choices.iter().map(Choice::left).sum();
    let title = if left > 0 { egui::RichText::new(format!("Choices: {left} left to make")).color(theme::ORANGE) } else { egui::RichText::new("Choices") };
    egui::CollapsingHeader::new(title).id_salt("choices").default_open(left > 0).show(ui, |ui| {
        for c in &choices {
            if let Some(p) = pick(ui, st, w, id, c) {
                if let Err(e) = w.pick_sidekick(id, &c.key, p) {
                    st.note = Some((e, true));
                }
            }
        }
    });
    // ---- who runs it, and what it carries
    ui.horizontal_wrapped(|ui| {
        let (mut friend, mut dm) = (sk.friend.clone(), sk.dm_runs);
        if who(ui, w, &mut friend, &mut dm) {
            if let Err(e) = w.hand_sidekick(id, &friend, dm) {
                st.note = Some((e, true));
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.label("Weapons and armor");
        for g in &sk.gear {
            let name = w.library.items.get(g).map_or(g.as_str(), |i| i.name.as_str()).to_string();
            if ui.button(format!("{name} ✖")).on_hover_text("Take it back").clicked() {
                let _ = w.arm_sidekick(id, g, false);
            }
        }
        let find = st.find.entry(format!("gear{id}")).or_default();
        ui.menu_button("➕ Give", |ui| {
            ui.add(theme::line_edit(find).hint_text("Search weapons and armor").desired_width(220.0));
            let q = find.trim().to_lowercase();
            let mut v: Vec<(String, String)> = w.library.items.values().filter(|i| (i.weapon.is_some() || i.armor.is_some()) && !sk.gear.contains(&i.id) && (q.is_empty() || i.name.to_lowercase().contains(&q))).map(|i| (i.name.clone(), i.id.clone())).collect();
            v.sort();
            egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                for (name, item) in v {
                    if ui.button(name).clicked() {
                        if let Err(e) = w.arm_sidekick(id, &item, true) {
                            st.note = Some((e, true));
                        }
                        ui.close_menu();
                    }
                }
            });
        });
    });
    // ---- what it can do, and its rolls
    if let Some(card) = w.sidekick_card(id) {
        egui::CollapsingHeader::new("Use a feature, a check or a save").id_salt("rolls").show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                // (what needs a target is on the creature's card in Encounter)
                for m in card.moves.iter().filter(|m| !m.target) {
                    if ui.add_enabled(m.not_now.is_empty(), egui::Button::new(&m.label)).on_hover_text(&m.text).on_disabled_hover_text(&m.not_now).clicked() {
                        roll(w, "sidekick_page", id, &sk.name, &m.label, &m.action, None);
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                for (key, label, bonus) in &card.checks {
                    if ui.small_button(format!("{label} {bonus:+}")).clicked() {
                        roll(w, "sidekick_page", id, &sk.name, label, key, None);
                    }
                }
            });
        });
    }
    if sk.hp <= 0 && !w.sidekick_dead(id) {
        ui.horizontal(|ui| {
            let mut d = sk.deaths.clone();
            ui.label("Death saves: passed");
            let a = ui.add(egui::DragValue::new(&mut d.successes).range(0..=3)).changed();
            ui.label("failed");
            let b = ui.add(egui::DragValue::new(&mut d.failures).range(0..=3)).changed();
            if a || b {
                w.set_sidekick_deaths(id, d);
            }
        });
    }
    egui::CollapsingHeader::new("Stat block").id_salt("block").show(ui, |ui| {
        crate::ui::stat_block::show(ui, &cr, &w.library);
    });
    // ---- leaving
    ui.horizontal_wrapped(|ui| {
        let find = st.find.entry(format!("name{id}")).or_insert_with(|| sk.name.clone());
        let typed = ui.add(theme::line_edit(find).desired_width(140.0)).on_hover_text("Its name");
        if typed.lost_focus() && *find != sk.name {
            if let Err(e) = w.rename_sidekick(id, &find.clone()) {
                st.note = Some((e, true));
            }
            st.find.remove(&format!("name{id}"));
        }
        if ui.button(if sk.away { "Bring it along" } else { "Leave it behind" }).clicked() {
            let _ = w.sidekick_away(id, !sk.away);
        }
        if sk.hp <= 0 && ui.button("Back to life").on_hover_text("With 1 hit point: a spell, or your own reasons").clicked() {
            w.revive_sidekick(id, 1);
        }
        if sk.level > 1 && ui.button("⬇ Undo a level").on_hover_text("Takes the last level back, with its Hit Die").clicked() {
            let r = w.unlevel_sidekick(id);
            say(st, r, |_| "The level is taken back".into());
        }
        if st.sure == Some(id) {
            ui.colored_label(theme::BAD, "Its levels and choices are gone for good.");
            if ui.button("It leaves").clicked() {
                let r = w.dismiss_sidekick(id);
                say(st, r, |t| t);
                st.sure = None;
            }
            if ui.button("Keep it").clicked() {
                st.sure = None;
            }
        } else if ui.button("It leaves the party…").clicked() {
            st.sure = Some(id);
        }
    });
}

/// Rolls or does something of a sidekick's (by hand with Manual dice).
pub fn roll(w: &mut World, key: &'static str, id: u64, name: &str, label: &str, action: &str, target: Option<String>) {
    let action = action.to_string();
    crate::manual::start(w, key, format!("{name}: {label}"), move |w| w.sidekick_do(id, &action, target.as_deref(), Default::default()).map(|r| r.text));
}

/// One choice: the new picks, when they changed.
fn pick(ui: &mut egui::Ui, st: &mut SidekicksState, w: &World, id: u64, c: &Choice) -> Option<Vec<String>> {
    let mut new = None;
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new(&c.label).strong()).on_hover_text(&c.text);
        let count = format!("{} of {}", c.picked.len(), c.count);
        ui.label(if c.left() > 0 { theme::accent(count) } else { theme::muted(count) });
    });
    let toggled = |o: &str| {
        let mut p = c.picked.clone();
        let n = p.iter().filter(|x| *x == o).count();
        if n > 0 && (!c.twice || p.len() >= c.count) {
            p.retain(|x| x != o);
        } else {
            // one choice alone is changed by picking another
            if c.count == 1 {
                p.clear();
            }
            if p.len() < c.count {
                p.push(o.to_string());
            }
        }
        p
    };
    let long = c.options.len() > 24;
    let q = if long {
        let find = st.find.entry(format!("{id}{}", c.key)).or_default();
        ui.add(theme::line_edit(find).hint_text("Search").desired_width(220.0));
        find.trim().to_lowercase()
    } else {
        String::new()
    };
    let mut row = |ui: &mut egui::Ui| {
        ui.horizontal_wrapped(|ui| {
            // what is picked comes first in a long list
            let (on, off): (Vec<_>, Vec<_>) = c.options.iter().partition(|o| long && c.picked.contains(&o.0));
            for (o, name) in on.into_iter().chain(off.into_iter().filter(|o| q.is_empty() || o.1.to_lowercase().contains(&q))) {
                let n = c.picked.iter().filter(|p| *p == o).count();
                let text = if n > 0 && c.twice { format!("{name} (+{n})") } else { name.clone() };
                let r = theme::chip(ui, n > 0, text);
                let r = match w.library.spells.get(o).filter(|_| long) {
                    Some(s) => r.on_hover_text(&s.description),
                    None => r,
                };
                if r.clicked() {
                    new = Some(toggled(o));
                }
            }
        });
    };
    if long {
        egui::ScrollArea::vertical().id_salt(&c.key).max_height(130.0).min_scrolled_height(130.0).show(ui, |ui| row(ui));
    } else {
        row(ui);
    }
    new
}
