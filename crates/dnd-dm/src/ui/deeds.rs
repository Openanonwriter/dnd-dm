//! What a creature can do besides its attacks, as buttons: breath weapons,
//! legendary actions, eye rays. On the Encounter screen's card and beside
//! the map. Used ones are greyed until they are back. Its lair's turn
//! (initiative 20) has a place of its own.

use crate::ui::theme;
use dnd_core::creature_actions::{at_once, brief, plain, Deed, Limit, List, Way, LEGENDARY};
use dnd_core::World;
use eframe::egui;

#[derive(Debug, Clone, Default)]
pub struct DeedState {
    /// Which choices chance gave: whose, of which action, and their names.
    rolled: Option<(String, String, Vec<usize>)>,
    /// The action a button was clicked for, while its dice are typed.
    waiting: Option<(String, String)>,
    /// What the last one did, whose, and whether it was refused.
    note: Option<(String, String, bool)>,
    /// How far time is to move.
    years: i32,
}

/// Dice typed in for a button are in: what came of them.
fn settle(st: &mut DeedState, by: &str) {
    if let Some(out) = crate::manual::finished("deed") {
        st.note = Some(match out {
            Ok(t) => (by.to_string(), t, false),
            Err(e) => (by.to_string(), e, true),
        });
    }
    if let Some(out) = crate::manual::finished("deed_which") {
        if let (Some((who, deed)), Ok(t)) = (st.waiting.take(), out) {
            st.rolled = Some((who, deed, t.split(',').filter_map(|n| n.parse().ok()).collect()));
        }
    }
}

/// What the last one did.
fn note(ui: &mut egui::Ui, st: &DeedState, by: &str) {
    if let Some((_, text, bad)) = st.note.as_ref().filter(|(who, ..)| who == by) {
        ui.label(egui::RichText::new(text).small().color(if *bad { theme::BAD } else { theme::GOOD }));
    }
}

/// The turn of someone's lair: its effects, and whose it is.
pub fn lair_turn(ui: &mut egui::Ui, w: &mut World, st: &mut DeedState) -> Option<(String, Deed, Way)> {
    let by = w.lair_acting()?.to_string();
    settle(st, &by);
    let name = w.campaign.encounter.find(&by).map(|c| c.name.clone()).unwrap_or_default();
    let deeds: Vec<Deed> = w.deeds_of(&by).into_iter().filter(|d| d.list == List::Lair).collect();
    let mut pick = None;
    let mut next = false;
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(theme::accent(format!("{name}'s lair acts")));
        // the reason all share: it has acted, or its roll was too low
        let ready: Vec<_> = deeds.iter().map(|d| w.deed_ready(&by, d)).collect();
        let hint = match ready.first() {
            Some(Err(why)) if ready.iter().all(|r| r.is_err()) => format!("{}{}. Go on with Next.", why[..1].to_uppercase(), &why[1..]),
            _ => "Pick one, or go on with Next to skip it.".to_string(),
        };
        ui.label(theme::muted(hint).small());
        for d in &deeds {
            if let Some(way) = deed_row(ui, w, st, &by, d) {
                pick = Some((d.clone(), way));
            }
        }
        note(ui, st, &by);
        next = ui.button("Next ▶").on_hover_text("On to the next turn").clicked();
    });
    if next {
        crate::ui::encounter::next_turn(w);
        return None;
    }
    let (d, way) = pick?;
    st.note = None;
    if at_a_click(w, &by, &d, &way) {
        return None;
    }
    Some((by, d, way))
}

/// Fought in its lair or not, what called it, and what it called.
fn home(ui: &mut egui::Ui, w: &mut World, by: &str) {
    if let Some(l) = w.lair(by) {
        let cr = if l.cr.is_empty() { String::new() } else { format!(" There it is challenge rating {}.", l.cr) };
        let mut on = w.lair_turn(by).is_some();
        ui.horizontal_wrapped(|ui| {
            if ui.checkbox(&mut on, "In its lair").on_hover_text(format!("Its lair takes a turn on initiative 20, after anyone tied.{cr}")).changed() {
                w.set_in_lair(by, on);
            }
            if let Some(mut n) = w.more_legendary(by) {
                ui.label("More legendary actions").on_hover_text("Its book says it has more of them in its lair, but not how many");
                if ui.add(egui::DragValue::new(&mut n).range(0..=5)).changed() {
                    w.set_more_legendary(by, n);
                }
            }
        });
    }
    if let Some(was) = w.campaign.encounter.find(by).and_then(|c| c.was.clone()) {
        ui.label(theme::muted(format!("🐾 In the shape of a {} (its own {} hit points wait)", was.shape, was.hp)).small());
    }
    let away = w.sent_away(by);
    if away > 0 {
        ui.horizontal_wrapped(|ui| {
            ui.label(theme::muted(format!("On another plane: {away}")).small());
            if ui.small_button("Return").on_hover_text("Back where they stood, or the nearest free place").clicked() {
                w.come_back(by);
            }
        });
    }
    let near = w.senses(by);
    if !near.is_empty() {
        let list: Vec<String> = near.iter().map(|(n, d)| format!("{n} {d} ft")).collect();
        ui.add(egui::Label::new(theme::muted(format!("It senses: {}", list.join(" · "))).small()).wrap());
    }
    slots(ui, w, by);
    let e = &w.campaign.encounter;
    if let Some(s) = e.find(by).and_then(|c| c.summoned.as_ref()) {
        let who = e.find(&s.by).map(|c| c.name.as_str()).unwrap_or("someone gone");
        let left = s.rounds_left.map(|n| format!(" · {} left", dnd_core::spellfx::time_left(n))).unwrap_or_default();
        let from = if s.from.is_empty() { String::new() } else { format!(" ({})", s.from) };
        let (called, runs, yours, order) = (s.pc.is_empty(), !s.pc.is_empty(), s.dm_runs, s.orders.filter(|_| !s.pc.is_empty() && e.active).map(|_| s.order.is_some()));
        let free = called && s.by == by;
        let sidekick = w.sidekick_id(by).is_some();
        ui.label(theme::muted(if sidekick { format!("{who}'s sidekick: its choices and levels are on DM Tools, Sidekicks") } else if free { format!("It broke free{from}{left}") } else { format!("Called by {who}{from}{left}") }).small());
        if order == Some(false) {
            ui.label(theme::muted("No order from its caller: it only defends itself").small());
        }
        if runs {
            ui.horizontal_wrapped(|ui| {
                let mut mine = yours;
                if ui.checkbox(&mut mine, "I run it").on_hover_text("Off: its player moves it and rolls for it on their phone").changed() {
                    w.take_over(by, mine);
                }
                if !sidekick && ui.small_button("Breaks free").on_hover_text("It turns on its caller, and is yours to run").clicked() {
                    w.break_free_called(by);
                }
            });
        }
    }
    let e = &w.campaign.encounter;
    let here = e.combatants.iter().filter(|c| c.summoned.as_ref().is_some_and(|s| s.by == by)).count();
    let coming: Vec<u32> = e.arriving.iter().filter(|a| a.summoned.by == by).map(|a| a.rounds).collect();
    if here > 0 || !coming.is_empty() {
        ui.horizontal_wrapped(|ui| {
            let mut text = format!("It called {here}");
            for n in &coming {
                text.push_str(&format!(" · more in {n} round{}", if *n == 1 { "" } else { "s" }));
            }
            ui.label(theme::muted(text).small());
            if ui.small_button("Send them away").on_hover_text("They leave the fight and the map").clicked() {
                w.dismiss_summoned(by);
            }
        });
    }
}

/// Its spell slots, a pip each: click to spend one by hand, or give it back.
pub fn slots(ui: &mut egui::Ui, w: &mut World, by: &str) {
    let list = w.creature_slots(by);
    if list.is_empty() {
        return;
    }
    ui.horizontal_wrapped(|ui| {
        ui.label(theme::muted("Spell slots").small()).on_hover_text("Casting spends them; a long rest brings them back");
        for (level, left, max) in list {
            ui.label(egui::RichText::new(format!("{level}:")).small());
            for i in 0..max {
                let full = i < left;
                let tip = if full { "Click to mark it spent" } else { "Click to give it back" };
                if ui.add(egui::Button::new(if full { "●" } else { "○" }).small().frame(false)).on_hover_text(format!("Level {level}. {tip}")).clicked() {
                    let spent = max - left;
                    w.set_slots_spent(by, level, if full { spent + 1 } else { spent.saturating_sub(1) });
                }
            }
        }
    });
}

/// One with nobody to pick and nothing to aim: used at once.
fn at_a_click(w: &mut World, by: &str, d: &Deed, way: &Way) -> bool {
    let Way::Act(id, _) = way else { return false };
    if !w.spell_for(by, id).is_some_and(|s| at_once(&s)) {
        return false;
    }
    let (who, id, way) = (by.to_string(), d.id.clone(), way.clone());
    crate::manual::start(w, "deed", plain(&d.name).to_string(), move |w| w.creature_act(&who, &id, &way, &[], None, Default::default()).map(|r| r.text));
    true
}

/// The buttons. An action to aim, or to pick targets for, comes back.
pub fn rows(ui: &mut egui::Ui, w: &mut World, st: &mut DeedState, by: &str) -> Option<(Deed, Way)> {
    // (its lair's own turn is shown above)
    let acting = w.lair_acting() == Some(by);
    if !acting {
        settle(st, by);
    }
    home(ui, w, by);
    let deeds: Vec<Deed> = w.deeds_of(by).into_iter().filter(|d| !(acting && d.list == List::Lair)).collect();
    // (limited attacks are among the attacks; their uses are listed here)
    let used: Vec<(String, u32)> = w.campaign.encounter.find(by).map(|c| c.uses.iter().filter(|(k, n)| *k != LEGENDARY && **n > 0 && !k.starts_with(dnd_core::creature_slots::PREFIX) && !k.starts_with("pain ")).map(|(k, n)| (k.clone(), *n)).collect()).unwrap_or_default();
    if deeds.is_empty() && used.is_empty() {
        return None;
    }
    let mut pick = None;
    let mut last = None;
    ui.add_space(4.0);
    for d in &deeds {
        if last != Some(d.list) {
            last = Some(d.list);
            heading(ui, w, by, d.list);
        }
        if let Some(way) = deed_row(ui, w, st, by, d) {
            pick = Some((d.clone(), way));
        }
    }
    if !used.is_empty() {
        ui.horizontal_wrapped(|ui| {
            ui.label(theme::muted("Used:").small());
            for (name, n) in &used {
                let times = if *n > 1 { format!(" ×{n}") } else { String::new() };
                if ui.small_button(format!("{}{times}  ↺", plain(name))).on_hover_text("Give one use back").clicked() {
                    w.mark_deed(by, name, n - 1);
                }
            }
        });
    }
    let rests = w.lair_turn(by).is_some() && w.lair(by).is_some_and(|l| l.repeat == dnd_core::creature_lairs::Repeat::Rest);
    if rests || deeds.iter().any(|d| d.limit != Limit::None) || !used.is_empty() {
        ui.horizontal(|ui| {
            ui.label(theme::muted("It rested:").small());
            if ui.small_button("Short").on_hover_text("Actions that come back after a short or long rest, and those that recharge").clicked() {
                w.creature_rest(by, false);
            }
            if ui.small_button("Long").on_hover_text("Every use back, Legendary Resistance too").clicked() {
                w.creature_rest(by, true);
            }
        });
    }
    if !acting {
        note(ui, st, by);
    }
    let (d, way) = pick?;
    st.note = None;
    if let Way::Perception = way {
        let (who, id) = (by.to_string(), d.id.clone());
        crate::manual::start(w, "deed", plain(&d.name).to_string(), move |w| w.creature_act(&who, &id, &Way::Perception, &[], None, Default::default()).map(|r| r.text));
        return None;
    }
    if at_a_click(w, by, &d, &way) {
        return None;
    }
    Some((d, way))
}

fn heading(ui: &mut egui::Ui, w: &mut World, by: &str, list: List) {
    let name = match list {
        List::Actions => "Actions",
        List::Bonus => "Bonus actions",
        List::Reactions => "Reactions",
        List::Legendary => "Legendary actions",
        List::Lair => "Lair actions",
    };
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new(name).strong());
        if let Some((left, max)) = w.legendary_actions_left(by).filter(|_| list == List::Legendary) {
            // a pip each: click to spend one by hand, or to give it back
            for i in 0..max {
                let full = i < left;
                let tip = if full { "Click to mark it spent" } else { "Click to give it back" };
                if ui.add(egui::Button::new(if full { "●" } else { "○" }).frame(false)).on_hover_text(tip).clicked() {
                    let spent = max - left;
                    w.mark_deed(by, LEGENDARY, if full { spent + 1 } else { spent.saturating_sub(1) });
                }
            }
            ui.label(theme::muted(format!("{left} left")).small()).on_hover_text("Back at the start of its turn. One at a time, at the end of another creature's turn");
        }
    });
}

fn deed_row(ui: &mut egui::Ui, w: &mut World, st: &mut DeedState, by: &str, d: &Deed) -> Option<Way> {
    let ready = w.deed_ready(by, d);
    let state = w.deed_state(by, d);
    let mut pick = None;
    let mut name = plain(&d.name).to_string();
    if d.cost > 1 {
        name.push_str(&format!(" ({})", d.cost));
    }
    let tip = |way: Option<&Way>| {
        let line = match way {
            Some(Way::Act(id, _)) => w.spell_for(by, id).map(|s| brief(&s)).unwrap_or_default(),
            None => "The app counts it; you play out what it does.".into(),
            _ => String::new(),
        };
        format!("{}{}{line}\n\n{}", d.name, if line.is_empty() { "" } else { "\n" }, d.text)
    };
    let label = |way: &Way| match way {
        Way::Act(_, n) | Way::Attack(_, n) => n.clone(),
        Way::Perception => "Perception".to_string(),
    };
    let mut use_it = false;
    let mut which = false;
    let mut shift = false;
    let time = matches!(d.ways.as_slice(), [Way::Act(id, _)] if w.spell_for(by, id).and_then(|s| s.act).is_some_and(|a| a.special == "years"));
    ui.horizontal_wrapped(|ui| {
        let why = ready.clone().err().unwrap_or_default();
        let button = |ui: &mut egui::Ui, text: String, tip: String| ui.add_enabled(ready.is_ok(), egui::Button::new(text)).on_hover_text(&tip).on_disabled_hover_text(format!("{why}\n\n{tip}")).clicked();
        match d.ways.as_slice() {
            [] => use_it = button(ui, name.clone(), tip(None)),
            [one] if time => {
                ui.add(egui::DragValue::new(&mut st.years).range(-10..=10).suffix(" years")).on_hover_text("Forward, or back when below 0");
                shift = button(ui, name.clone(), tip(Some(one)));
            }
            [one] => {
                if button(ui, name.clone(), tip(Some(one))) {
                    pick = Some(one.clone());
                }
            }
            many => {
                ui.label(egui::RichText::new(format!("{name}:")).small()).on_hover_text(&d.text);
                let rolled = st.rolled.as_ref().filter(|(who, id, _)| who == by && *id == d.id).map(|r| r.2.clone()).unwrap_or_default();
                if d.random > 0 {
                    which = button(ui, "🎲 which".into(), format!("Rolls {} of these at random", if d.random == 1 { "one".to_string() } else { d.random.to_string() }));
                }
                for (i, way) in many.iter().enumerate() {
                    let n = rolled.iter().position(|r| *r == i).map(|p| format!("{} · ", p + 1)).unwrap_or_default();
                    if button(ui, format!("{n}{}", label(way)), tip(Some(way))) {
                        pick = Some(way.clone());
                    }
                }
            }
        }
        if !state.is_empty() {
            let back = match d.limit {
                Limit::Recharge(6) if ready.is_err() => " (back on a 6)".to_string(),
                Limit::Recharge(n) if ready.is_err() => format!(" (back on {n}+)"),
                _ => String::new(),
            };
            ui.label(theme::muted(format!("{state}{back}")).small());
        }
    });
    if use_it {
        st.note = Some(match w.use_deed(by, &d.id) {
            Ok(t) => (by.to_string(), t, false),
            Err(e) => (by.to_string(), e, true),
        });
    }
    if shift {
        st.note = Some(match w.shift_years(by, &d.id, st.years) {
            Ok(t) => (by.to_string(), t, false),
            Err(e) => (by.to_string(), e, true),
        });
    }
    if which {
        st.waiting = Some((by.to_string(), d.id.clone()));
        let (who, id) = (by.to_string(), d.id.clone());
        crate::manual::start(w, "deed_which", format!("{}: which", plain(&d.name)), move |w| w.roll_ways(&who, &id).map(|v| v.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(",")));
    }
    pick
}
