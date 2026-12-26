//! A trap or hazard on the map (a prop with `trap` set): right-click it with
//! Move for its window: what it is, who notices it, and springing it on the
//! tokens near it. Characters walking up to a hidden one get a quiet note to
//! the DM with their passive Perception against its DC.

use crate::ui::map::MapViewState;
use crate::ui::theme;
use dnd_core::model::CombatantKind;
use dnd_core::rng::Rng;
use dnd_core::traps::{self, Sprung, Trap};
use dnd_core::World;
use eframe::egui;
use std::collections::BTreeSet;

/// How near a character comes before the DM hears whether they notice.
pub const NOTICE_REACH: i32 = 2;

/// A trap's window on the map.
pub struct TrapOpen {
    /// The prop, and the trap it was (to tell when the prop has gone).
    pub prop: usize,
    pub trap: String,
    /// Who it goes off on (combatant ids).
    pub targets: BTreeSet<String>,
    /// The save each target's player was asked for, by its place in the hits.
    pub asked: Vec<Option<u64>>,
    pub sprung: Option<Sprung>,
    /// What the DM settled for each target: hurt (hit or failed), and
    /// whether it has been applied.
    pub settled: Vec<(Option<bool>, bool)>,
    /// The element of a complex trap that goes off.
    pub element: Option<usize>,
}

impl TrapOpen {
    pub fn new(w: &World, prop: usize) -> Option<Self> {
        let p = w.campaign.map.props.get(prop)?;
        if p.trap.is_empty() {
            return None;
        }
        // those on it or next to it
        let targets = w.campaign.encounter.combatants.iter().filter(|c| c.pos.map(|pos| traps::squares((p.x, p.y), pos) <= 1).unwrap_or(false)).map(|c| c.id.clone()).collect();
        Some(Self { prop, trap: p.trap.clone(), targets, asked: Vec::new(), sprung: None, settled: Vec::new(), element: None })
    }
}

pub fn window(st: &mut MapViewState, w: &mut World, ctx: &egui::Context, status: &mut Option<(String, bool)>) {
    let Some(mut open) = st.trap_open.take() else { return };
    let Some(prop) = w.campaign.map.props.get(open.prop).cloned().filter(|p| p.trap == open.trap) else { return };
    let Some(trap) = w.trap(&prop.trap).cloned() else {
        *status = Some((format!("There is no trap \"{}\" in the library or the campaign any more.", prop.trap), true));
        return;
    };
    let mut keep = true;
    let mut remove = false;
    egui::Window::new(format!("{}  ·  {}", trap.name, if trap.kind.is_empty() { "trap" } else { trap.kind.as_str() }))
        .id(egui::Id::new("trap_window"))
        .open(&mut keep)
        .collapsible(false)
        .default_width(380.0)
        .default_pos(ctx.screen_rect().center() - egui::vec2(190.0, 220.0))
        .show(ctx, |ui| {
            crate::ui::dm_traps::card(ui, &trap, true);
            ui.horizontal(|ui| {
                let p = &mut w.campaign.map.props[open.prop];
                ui.checkbox(&mut p.hidden, "Hidden from players");
                ui.checkbox(&mut p.spent, "Disarmed or used up");
                if ui.small_button("Remove").on_hover_text("Take it off the map").clicked() {
                    remove = true;
                }
            });
            ui.separator();
            // who notices
            let near = w.who_notices(&prop, 3);
            if trap.spot_dc > 0 {
                ui.label(egui::RichText::new(format!("Who notices it (passive Perception against DC {})", trap.spot_dc)).strong());
                if near.is_empty() {
                    ui.label(theme::muted("No character is within 3 squares."));
                }
                for (name, passive, sees) in &near {
                    ui.label(format!("{} {name}: {passive}", if *sees { "✔" } else { "✖" }));
                }
                ui.separator();
            }
            // a complex trap springs one element at a time
            let mut one = trap.clone();
            if trap.is_complex() {
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new("Element").strong());
                    for (i, e) in trap.elements.iter().enumerate().filter(|(_, e)| e.attack.is_some() || !e.save.is_empty() || !e.damage.is_empty()) {
                        if ui.selectable_label(open.element == Some(i), &e.name).clicked() && open.element != Some(i) {
                            open.element = Some(i);
                            open.sprung = None;
                            open.settled.clear();
                            open.asked.clear();
                        }
                    }
                });
                match open.element.and_then(|i| trap.element_trap(i)) {
                    Some(t) => one = t,
                    None => {
                        ui.label(theme::muted("Pick the element that goes off."));
                        return;
                    }
                }
            }
            if !one.can_spring() {
                ui.label(theme::muted("Nothing to roll: it does what its description says."));
                return;
            }
            spring_section(ui, &mut open, &one, w);
        });
    if remove {
        w.campaign.map.props.remove(open.prop);
        return;
    }
    if keep {
        st.trap_open = Some(open);
    }
}

fn spring_section(ui: &mut egui::Ui, open: &mut TrapOpen, trap: &Trap, w: &mut World) {
    let prop = &w.campaign.map.props[open.prop];
    let (px, py) = (prop.x, prop.y);
    let mut near: Vec<(String, String, i32)> = w.campaign.encounter.combatants.iter().filter_map(|c| c.pos.map(|p| (c.id.clone(), c.name.clone(), traps::squares((px, py), p)))).collect();
    near.sort_by_key(|n| n.2);
    match &open.sprung {
        None => {
            ui.label(egui::RichText::new("Spring it on").strong());
            if near.is_empty() {
                ui.label(theme::muted("No tokens on the map."));
            }
            egui::ScrollArea::vertical().max_height(160.0).show(ui, |ui| {
                for (id, name, d) in &near {
                    let mut on = open.targets.contains(id);
                    if ui.checkbox(&mut on, format!("{name}  ({} ft)", d * w.campaign.map.feet_per_square as i32)).changed() {
                        if on {
                            open.targets.insert(id.clone());
                        } else {
                            open.targets.remove(id);
                        }
                    }
                }
            });
            if !trap.save.is_empty() && trap.attack.is_none() {
                ui.label(theme::muted("Characters' saves go to their players; each one's damage lands when they roll.")).on_hover_text("Creatures' saves are rolled here");
            }
            if ui.add_enabled(!open.targets.is_empty(), theme::primary("💥 Spring it")).clicked() {
                let targets: Vec<String> = open.targets.iter().cloned().collect();
                let s = w.spring_trap(trap, &targets, &mut Rng::from_time());
                open.settled = s.hits.iter().map(|h| (h.hurt, false)).collect();
                open.asked = w.ask_trap_saves(trap, &s);
                let names: Vec<&str> = s.hits.iter().map(|h| h.name.as_str()).collect();
                w.campaign.log(format!("{} goes off on {}", trap.name, names.join(", ")));
                open.sprung = Some(s);
            }
        }
        Some(s) => {
            let s = s.clone();
            if !trap.damage.is_empty() {
                let dice: Vec<String> = s.dice.iter().map(|d| d.to_string()).collect();
                ui.label(egui::RichText::new(format!("Damage {} = {}  ({})", trap.damage, s.damage, dice.join(" + "))).strong());
            }
            // a player's roll settles their own: the damage has landed already
            for (i, asked) in open.asked.iter().enumerate() {
                let Some(id) = asked else { continue };
                // one taken back is the DM's to settle by hand
                if let Some(a) = w.campaign.asks.iter().find(|a| a.id == *id && a.total.is_some()) {
                    open.settled[i] = (a.passed().map(|p| !p), true);
                }
            }
            for (i, h) in s.hits.iter().enumerate() {
                let (hurt, done) = open.settled[i];
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new(&h.name).strong());
                    match (h.roll, trap.attack.is_some()) {
                        (Some((d, total)), true) => ui.label(format!("attack {d} → {total} against AC {}", h.against)),
                        (Some((d, total)), false) if h.against > 0 => ui.label(format!("save {d} → {total} against DC {}", h.against)),
                        (None, _) if h.against > 0 && hurt.is_none() => ui.label(theme::muted(format!("⏳ waiting for their save against DC {}", h.against))),
                        (None, _) if h.against > 0 && h.character.is_some() && open.asked.get(i).is_some_and(|a| a.is_none()) => ui.label(theme::muted("fails the save outright")),
                        _ => ui.label(""),
                    };
                    if done {
                        ui.label(theme::muted("done"));
                        return;
                    }
                    let (yes, no) = if trap.attack.is_some() { ("Hit", "Missed") } else if trap.save.is_empty() { ("Hurt", "Spared") } else { ("Failed", "Saved") };
                    if ui.selectable_label(hurt == Some(true), yes).clicked() {
                        open.settled[i].0 = Some(true);
                    }
                    if ui.selectable_label(hurt == Some(false), no).clicked() {
                        open.settled[i].0 = Some(false);
                    }
                    if let Some(hurt) = hurt {
                        let amount = s.damage_for_hit(trap, h, hurt);
                        if ui.button(format!("Apply ({amount})")).clicked() {
                            let line = w.trap_hurts(trap, &s, h, hurt);
                            w.campaign.log(line);
                            open.settled[i].1 = true;
                        }
                    }
                });
            }
            ui.horizontal(|ui| {
                let ready = open.settled.iter().any(|(h, d)| h.is_some() && !d);
                if ui.add_enabled(ready, egui::Button::new("Apply to all decided")).clicked() {
                    for (i, h) in s.hits.iter().enumerate() {
                        if let (Some(hurt), false) = open.settled[i] {
                            let line = w.trap_hurts(trap, &s, h, hurt);
                            w.campaign.log(line);
                            open.settled[i].1 = true;
                        }
                    }
                }
                if ui.button("Again").on_hover_text("Spring it again: pick the targets").clicked() {
                    open.sprung = None;
                    open.settled.clear();
                    open.asked.clear();
                }
            });
        }
    }
}

/// Characters walking up to a hidden trap: a quiet note to the DM with
/// who notices it. Once per character and trap until they walk away.
pub fn notice(st: &mut MapViewState, w: &World, status: &mut Option<(String, bool)>) {
    let mut lines = Vec::new();
    let mut now = BTreeSet::new();
    for (i, p) in w.campaign.map.props.iter().enumerate() {
        if p.trap.is_empty() || p.spent || !p.hidden {
            continue;
        }
        let Some(t) = w.trap(&p.trap) else { continue };
        if t.spot_dc <= 0 {
            continue;
        }
        let mut seen = Vec::new();
        for c in &w.campaign.encounter.combatants {
            let (Some(pos), CombatantKind::Pc { id }) = (c.pos, &c.kind) else { continue };
            if traps::squares((p.x, p.y), pos) > NOTICE_REACH {
                continue;
            }
            let key = (i, c.id.clone());
            now.insert(key.clone());
            if st.trap_near.contains(&key) {
                continue;
            }
            let passive = w.sheet(id).map(|s| s.passive_perception).unwrap_or(10);
            seen.push(format!("{} ({passive}) {}", c.name, if passive >= t.spot_dc { "notices it" } else { "doesn't" }));
        }
        if !seen.is_empty() {
            lines.push(format!("{} (DC {}): {}", t.name, t.spot_dc, seen.join(", ")));
        }
    }
    st.trap_near = now;
    if !lines.is_empty() {
        *status = Some((lines.join(" · "), false));
    }
}
