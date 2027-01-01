//! Creatures the character calls: picking which ones a spell or an item
//! brings and where they appear, and running them (hit points, attacks,
//! orders) once they are there.

use crate::app::{PlayerApp, Screen, Tab};
use crate::client::Cmd;
use crate::theme;
use dnd_core::calling::{CallPick, CallView};
use dnd_core::companions::{CompanionReq, CompanionView};
use dnd_core::play::RollMode;

/// A spell or item power that calls something, being decided.
#[derive(Debug, Clone, Default)]
pub struct Calling {
    pub key: String,
    pub slot: u32,
    pub item: String,
    pub name: String,
    pub targets: Vec<String>,
    /// None: still asking the DM's app.
    pub view: Option<CallView>,
    pub offer: usize,
    pub picks: Vec<String>,
    /// Several kinds together instead of one.
    pub mix: bool,
    pub search: String,
    /// The next tap on the map says where.
    pub spot: bool,
    pub sent: bool,
}

/// Cast something that may call creatures: the DM's app says which.
pub fn ask(app: &mut PlayerApp, key: String, slot: u32, item: String, name: String) {
    let _ = app.client.tx.send(Cmd::Calls { key: key.clone(), slot, targets: app.targets.clone() });
    app.calls = Some(Calling { key, slot, item, name, targets: app.targets.clone(), ..Default::default() });
}

/// The DM's app answered: what comes, or that this calls nothing after all.
pub fn answered(app: &mut PlayerApp, key: &str, view: Option<CallView>) {
    let Some(c) = app.calls.as_mut().filter(|c| c.key == key && c.view.is_none()) else { return };
    match view {
        Some(v) if !v.offers.is_empty() => {
            c.offer = v.offers.iter().position(|o| !o.creatures.is_empty()).unwrap_or(0);
            // one choice alone is picked already
            if v.offers.len() == 1 && v.offers[0].creatures.len() == 1 && v.offers[0].die == 0 {
                c.picks = vec![v.offers[0].creatures[0].id.clone()];
            }
            c.view = Some(v);
        }
        _ => send(app, None),
    }
}

/// Cast it, with what was picked.
pub fn send(app: &mut PlayerApp, at: Option<(i32, i32)>) {
    let Some(mut c) = app.calls.take() else { return };
    let mut opts = if c.item.is_empty() { crate::ui::spells::take_opts(app, &c.key) } else { Default::default() };
    if c.view.is_some() {
        opts.call = Some(CallPick { offer: c.offer, creatures: c.picks.clone(), at });
    }
    let mode = app.mode;
    app.act(Cmd::Cast { spell: c.key.clone(), slot: c.slot, targets: c.targets.clone(), mode, aim: None, item: c.item.clone(), opts });
    c.sent = true;
    c.spot = false;
    app.calls = c.view.is_some().then_some(c);
}

/// How many creatures an offer brings, when that is a number.
fn many(count: &str) -> usize {
    count.trim().parse().unwrap_or(1)
}

/// The window to pick them in.
pub fn window(app: &mut PlayerApp, ctx: &egui::Context) {
    if app.screen != Screen::Sheet || app.calls.as_ref().is_none_or(|c| c.sent || c.spot || c.view.is_none()) {
        return;
    }
    let on_map = app.my_token().is_some_and(|me| app.map.as_ref().is_some_and(|m| m.tokens.iter().any(|t| t.id == me)));
    let books = app.config.books_on.clone();
    // everyone whose shape it could change
    let there: Vec<(String, String)> = app.encounter.as_ref().map(|e| e.combatants.iter().map(|c| (c.id.clone(), c.name.clone())).collect()).unwrap_or_default();
    let mut whom: Option<String> = None;
    let Some(c) = app.calls.as_mut() else { return };
    let Some(view) = c.view.clone() else { return };
    let (mut go, mut spot, mut cancel) = (false, false, false);
    let size = ctx.screen_rect().size();
    let width = (size.x - 24.0).min(420.0);
    egui::Window::new("Call creatures").id(egui::Id::new("call_creatures")).collapsible(false).resizable(false).title_bar(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).fixed_size([width, 0.0]).show(ctx, |ui| {
        ui.label(egui::RichText::new(&c.name).size(20.0).strong().color(theme::ORANGE));
        if !view.brief.is_empty() {
            ui.add(egui::Label::new(theme::muted(&view.brief).small()).wrap());
        }
        ui.add_space(6.0);
        let mut ready = true;
        if view.no_target {
            ui.label("Who changes shape?");
            egui::ScrollArea::vertical().id_salt("call_whom").max_height(size.y * 0.5).min_scrolled_height(size.y * 0.5).show(ui, |ui| {
                for (id, name) in &there {
                    if ui.add(egui::Button::new(name).min_size(egui::vec2(ui.available_width(), 44.0))).clicked() {
                        whom = Some(id.clone());
                    }
                }
            });
            if there.is_empty() {
                ui.label(theme::muted("It needs a creature on the map."));
            }
            ready = false;
        } else if view.dm_picks {
            ui.add(egui::Label::new(if view.shape { "Your DM picks the shape." } else { "Your DM picks what comes." }).wrap());
        } else {
            for (i, o) in view.offers.iter().enumerate() {
                let label = if o.note.is_empty() { o.label.clone() } else { format!("{} ({})", o.label, o.note) };
                if (view.offers.len() > 1 || !o.note.is_empty()) && ui.radio(c.offer == i, label).clicked() && c.offer != i {
                    c.offer = i;
                    c.picks.clear();
                }
            }
            let offer = view.offers.get(c.offer).cloned().unwrap_or_default();
            // a book's creatures only once that book is on
            let list: Vec<_> = offer.creatures.iter().filter(|b| b.book.is_empty() || books.contains(&b.book)).collect();
            let n = many(&offer.count);
            if offer.die > 0 {
                ui.add(egui::Label::new(theme::muted(format!("A d{} says which one comes.", offer.die))).wrap());
            } else if list.len() > 1 {
                if n > 1 {
                    let was = c.mix;
                    theme::toggle(ui, &mut c.mix, "different kinds together");
                    if was != c.mix {
                        c.picks.clear();
                    }
                }
                ui.add(theme::line_edit(&mut c.search).hint_text("Search").desired_width(f32::INFINITY));
                let find = c.search.trim().to_lowercase();
                // what the choices above and the buttons below leave of the screen
                let list_h = (size.y - (ui.cursor().top() - ui.min_rect().top()) - 260.0).clamp(120.0, 420.0);
                egui::ScrollArea::vertical().id_salt("call_list").max_height(list_h).min_scrolled_height(list_h).auto_shrink([false, true]).show(ui, |ui| {
                    for b in list.iter().filter(|b| find.is_empty() || b.name.to_lowercase().contains(&find)) {
                        let have = c.picks.iter().filter(|p| **p == b.id).count();
                        let name = if b.cr.is_empty() { b.name.clone() } else { format!("{} (CR {})", b.name, b.cr) };
                        if n > 1 && c.mix {
                            ui.horizontal(|ui| {
                                if ui.add_enabled(have > 0, egui::Button::new("−")).clicked() {
                                    if let Some(at) = c.picks.iter().position(|p| *p == b.id) {
                                        c.picks.remove(at);
                                    }
                                }
                                ui.label(egui::RichText::new(have.to_string()).strong());
                                if ui.add_enabled(c.picks.len() < n, egui::Button::new("+")).clicked() {
                                    c.picks.push(b.id.clone());
                                }
                                ui.label(name);
                            });
                        } else if ui.radio(have > 0, name).clicked() {
                            c.picks = vec![b.id.clone()];
                        }
                    }
                    if list.is_empty() {
                        ui.label(theme::muted("No creature this app knows fits."));
                    }
                });
                if n > 1 && c.mix {
                    ui.label(theme::muted(format!("{} of {n} picked", c.picks.len())).small());
                }
                ready = if n > 1 && c.mix { c.picks.len() == n } else { !c.picks.is_empty() };
            } else if list.is_empty() && !offer.creatures.is_empty() {
                ui.label(theme::muted("It comes from a book you haven't turned on."));
                ready = false;
            }
        }
        ui.add_space(8.0);
        let wide = ui.available_width();
        if view.no_target {
            // picking someone goes on by itself
        } else if view.shape {
            if ui.add_enabled(ready, theme::primary("Cast").min_size(egui::vec2(wide, 44.0))).clicked() {
                go = true;
            }
        } else if on_map && ui.add_enabled(ready, theme::primary("Pick the spot on the map").min_size(egui::vec2(wide, 44.0))).clicked() {
            spot = true;
        }
        let here = if on_map { "Right beside me" } else { "Call" };
        if !view.shape && ui.add_enabled(ready, egui::Button::new(here).min_size(egui::vec2(wide, 44.0))).clicked() {
            go = true;
        }
        if ui.add(egui::Button::new("Cancel").min_size(egui::vec2(wide, theme::H_CTRL))).clicked() {
            cancel = true;
        }
    });
    if cancel {
        app.calls = None;
    } else if let Some(id) = whom {
        // ask again, for this one
        c.view = None;
        c.targets = vec![id];
        let cmd = Cmd::Calls { key: c.key.clone(), slot: c.slot, targets: c.targets.clone() };
        let _ = app.client.tx.send(cmd);
    } else if spot {
        c.spot = true;
        app.tab = Tab::Party;
    } else if go {
        send(app, None);
    }
}

/// Under the map while its place is picked.
pub fn spot_bar(app: &mut PlayerApp, ui: &mut egui::Ui) {
    let within = app.calls.as_ref().and_then(|c| c.view.as_ref()).map(|v| v.brief.split(" · ").next().unwrap_or("").to_string()).filter(|b| b.starts_with("within"));
    ui.horizontal(|ui| {
        ui.spacing_mut().button_padding = egui::vec2(12.0, 8.0);
        if ui.button("Beside me").clicked() {
            send(app, None);
        }
        if ui.button("Cancel").clicked() {
            app.calls = None;
        }
        ui.add(egui::Label::new(theme::accent(format!("Tap where they appear{}", within.map(|w| format!(" ({w})")).unwrap_or_default()))).wrap());
    });
}

/// Before the spell's id in `deed_aim`, when a sidekick casts it.
pub const CAST: &str = "cast:";

/// What a sidekick has besides: its class's features, its spells, its checks.
fn sidekick(app: &mut PlayerApp, ui: &mut egui::Ui, c: &CompanionView, s: &dnd_core::sidekick_play::SidekickView, todo: &mut Option<CompanionReq>) {
    let fighting = app.encounter.as_ref().is_some_and(|e| e.active);
    let target = app.targets.first().filter(|t| **t != c.id).cloned();
    let named = target.as_ref().and_then(|t| app.encounter.as_ref()?.combatants.iter().find(|x| x.id == *t)).map(|x| x.name.clone());
    let own = |deed: &str| CompanionReq { id: c.id.clone(), kept: c.kept, action: "sidekick".into(), deed: deed.into(), mode: app.mode, ..Default::default() };
    if let Some(d) = &s.deaths {
        ui.label(theme::accent(format!("Death saves: {} of 3 passed, {} of 3 failed", d.successes, d.failures)));
    }
    ui.horizontal_wrapped(|ui| {
        for m in &s.moves {
            let label = match (&named, m.target) {
                (Some(n), true) => format!("{} ({n})", m.label),
                _ => m.label.clone(),
            };
            let why = if m.not_now.is_empty() { "Pick a target first" } else { &m.not_now };
            if ui.add_enabled(m.not_now.is_empty() && (!m.target || target.is_some()), egui::Button::new(label)).on_hover_text(&m.text).on_disabled_hover_text(why).clicked() {
                *todo = Some(CompanionReq { targets: target.iter().filter(|_| m.target).cloned().collect(), ..own(&m.action) });
            }
        }
    });
    if c.hp <= 0 {
        return;
    }
    if !s.spells.is_empty() && !c.id.is_empty() {
        let slots: Vec<String> = s.slots.iter().map(|(l, left, all)| format!("level {l}: {left}/{all}")).collect();
        egui::CollapsingHeader::new("Spells").id_salt(("sidekick_spells", c.kept, &c.id)).show(ui, |ui| {
            ui.add(egui::Label::new(theme::muted(format!("Slots: {}", slots.join(" · "))).small()).wrap());
            for sp in &s.spells {
                ui.horizontal_wrapped(|ui| {
                    ui.label(&sp.name).on_hover_text(&sp.description);
                    if sp.concentration {
                        ui.label(theme::muted("concentration").small());
                    }
                    // one button for each slot it can go in
                    let ways: Vec<(u32, bool)> = if sp.level == 0 { vec![(0, true)] } else { s.slots.iter().filter(|x| x.0 >= sp.level).map(|x| (x.0, x.1 > 0)).collect() };
                    for (slot, left) in ways {
                        let label = if slot == 0 { "Cast".to_string() } else { format!("Level {slot}") };
                        if !ui.add_enabled(left && (c.turn || !fighting), theme::primary(&label)).on_disabled_hover_text(if left { "On its turn" } else { "No slot left" }).clicked() {
                            continue;
                        }
                        let map = app.map.as_ref().filter(|m| dnd_core::spellfx::aimed(sp) && m.tokens.iter().any(|t| t.id == c.id));
                        if let Some(map) = map {
                            app.map_ui.aiming = Some(dnd_mapview::aim::Aiming::new(sp, slot, &c.id, map, app.targets.first().map(String::as_str)));
                            app.deed_aim = Some((c.id.clone(), format!("{CAST}{}", sp.id), slot as usize));
                            app.tab = Tab::Party;
                        } else {
                            *todo = Some(CompanionReq { id: c.id.clone(), action: "cast".into(), deed: sp.id.clone(), index: slot as usize, targets: app.targets.clone(), mode: app.mode, ..Default::default() });
                        }
                    }
                });
            }
        });
    }
    egui::CollapsingHeader::new("Checks and saves").id_salt(("sidekick_checks", c.kept, &c.id)).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            for (key, label, bonus) in &s.checks {
                if ui.button(format!("{label} {bonus:+}")).clicked() {
                    *todo = Some(own(key));
                }
            }
        });
    });
}

fn act(app: &mut PlayerApp, id: &str, action: &str) {
    app.act(Cmd::Companion(Box::new(CompanionReq { id: id.into(), action: action.into(), ..Default::default() })));
}

/// The creature of ours whose turn it is.
pub fn on_turn(app: &PlayerApp) -> Option<CompanionView> {
    app.companions.iter().find(|c| c.turn && !c.dm_runs).cloned()
}

/// Its attacks on whoever is picked, and what else it can do now.
fn buttons(app: &mut PlayerApp, ui: &mut egui::Ui, c: &CompanionView) {
    let fighting = app.encounter.as_ref().is_some_and(|e| e.active);
    let told = c.ordered != Some(false);
    let can = !c.id.is_empty() && !c.dm_runs && (c.turn || !fighting) && (c.sidekick.is_none() || c.hp > 0);
    let target = app.targets.first().and_then(|t| app.encounter.as_ref()?.combatants.iter().find(|x| x.id == *t && x.id != c.id)).map(|t| (t.id.clone(), t.name.clone()));
    let mut todo: Option<CompanionReq> = None;
    let req = |action: &str| CompanionReq { id: c.id.clone(), action: action.into(), ..Default::default() };
    // a sidekick at 0 hit points only makes its death saves
    let down = c.sidekick.is_some() && c.hp <= 0;
    if !down && !c.limits.iter().any(|l| l == "can't attack") {
        for a in &c.attacks {
            ui.horizontal_wrapped(|ui| {
                let label = match &target {
                    Some((_, n)) => format!("⚔ {} at {n}", a.name),
                    None => format!("⚔ {}", a.name),
                };
                if ui.add_enabled(can && told && target.is_some(), theme::primary(&label)).on_disabled_hover_text(if target.is_none() { "Pick a target first" } else if told { "On its turn" } else { "It has no order" }).clicked() {
                    todo = Some(CompanionReq { index: a.index, targets: target.iter().map(|t| t.0.clone()).collect(), mode: app.mode, ..req("attack") });
                }
                ui.label(theme::muted(&a.line).small());
            });
        }
    }
    for d in c.deeds.iter().filter(|_| !down) {
        ui.horizontal_wrapped(|ui| {
            for (n, w) in d.ways.iter().enumerate() {
                let label = if w.name.is_empty() || w.name == d.name { d.name.clone() } else { format!("{}: {}", d.name, w.name) };
                if ui.add_enabled(can && told && d.not_now.is_empty(), egui::Button::new(label)).on_hover_text(&d.text).on_disabled_hover_text(if d.not_now.is_empty() { "On its turn" } else { &d.not_now }).clicked() {
                    let on_map = app.map.as_ref().filter(|m| m.tokens.iter().any(|t| t.id == c.id));
                    match (w.spell.as_deref().filter(|s| dnd_core::spellfx::aimed(s)), on_map) {
                        // aimed on the map first, from where it stands
                        (Some(sp), Some(map)) => {
                            app.map_ui.aiming = Some(dnd_mapview::aim::Aiming::new(sp, 0, &c.id, map, app.targets.first().map(String::as_str)));
                            app.deed_aim = Some((c.id.clone(), d.id.clone(), n));
                            app.tab = Tab::Party;
                        }
                        _ => todo = Some(CompanionReq { deed: d.id.clone(), index: n, targets: app.targets.clone(), mode: app.mode, ..req("act") }),
                    }
                }
            }
        });
    }
    if c.turn {
        ui.horizontal_wrapped(|ui| {
            let all = [("dash", "Dash", told), ("dodge", "Dodge", true), ("disengage", "Disengage", told), ("hide", "Hide", told)];
            for (action, label, on) in all.into_iter().filter(|_| !down) {
                if ui.add_enabled(on, egui::Button::new(label)).clicked() {
                    todo = Some(req(action));
                }
            }
            if !down && c.conditions.iter().any(|x| x == "prone") && ui.button("Stand up").clicked() {
                todo = Some(req("stand_up"));
            }
            if !down && c.conditions.iter().any(|x| x == "grappled") && ui.button("Escape").clicked() {
                todo = Some(req("escape"));
            }
            if ui.add(theme::primary("End its turn")).clicked() {
                todo = Some(req("end_turn"));
            }
        });
    }
    if let Some(s) = c.sidekick.as_ref().filter(|_| !c.dm_runs) {
        sidekick(app, ui, c, s, &mut todo);
    }
    if let Some(r) = todo {
        app.act(Cmd::Companion(Box::new(r)));
    }
}

/// On the Combat tab: every creature the character called.
pub fn cards(app: &mut PlayerApp, ui: &mut egui::Ui) {
    if !app.online || app.companions.is_empty() {
        return;
    }
    theme::section(ui, "Your creatures");
    let list = app.companions.clone();
    // one order for all of them, on the character's own turn
    if app.my_turn() && list.iter().any(|c| c.ordered == Some(false)) && ui.add(theme::primary("Command them (bonus action)")).on_hover_text("They do as you say on their next turn, and go on with it until what they fight is down").clicked() {
        act(app, "", "order");
    }
    for c in &list {
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new(&c.name).strong().size(17.0));
                if c.turn {
                    ui.label(egui::RichText::new("its turn").color(theme::ORANGE));
                }
                if let Some(s) = &c.sidekick {
                    ui.label(theme::muted(format!("{} {}", s.class, s.level)));
                }
                if c.dm_runs {
                    ui.label(theme::muted("your DM runs it"));
                }
            });
            let temp = if c.temp_hp > 0 { format!(" +{}", c.temp_hp) } else { String::new() };
            let left = c.move_left.filter(|_| c.turn).map(|n| format!(" · {n} ft to move")).unwrap_or_default();
            ui.add(egui::Label::new(format!("{}/{}{temp} hit points · AC {} · {}{left}", c.hp, c.hp_max, c.ac, c.speed)).wrap());
            if !c.conditions.is_empty() {
                ui.label(egui::RichText::new(c.conditions.join(", ")).color(theme::ORANGE).small());
            }
            let mut said = c.limits.clone();
            if c.ordered == Some(true) {
                said.push("has its order".into());
            }
            if c.away {
                said.push("sent away".into());
            }
            if !said.is_empty() {
                ui.add(egui::Label::new(theme::muted(said.join(" · ")).small()).wrap());
            }
            if !c.id.is_empty() || (c.sidekick.is_some() && !c.away) {
                buttons(app, ui, c);
            }
            egui::CollapsingHeader::new("What it can do").id_salt(("companion", &c.id, c.kept)).show(ui, |ui| {
                for a in c.attacks.iter().filter(|_| c.id.is_empty()) {
                    ui.add(egui::Label::new(format!("{}: {}", a.name, a.line)).wrap());
                }
                for (n, t) in &c.traits {
                    ui.add(egui::Label::new(egui::RichText::new(format!("{n}. {t}")).small()).wrap());
                }
            });
            ui.horizontal_wrapped(|ui| {
                if c.kept > 0 {
                    let (action, label) = if c.id.is_empty() { ("out", "Bring it along") } else { ("away", "Send it away") };
                    if (c.away || !c.id.is_empty()) && ui.button(label).clicked() {
                        app.act(Cmd::Companion(Box::new(CompanionReq { kept: c.kept, action: action.into(), ..Default::default() })));
                    }
                }
                if c.dm_runs || c.sidekick.is_some() {
                    return;
                }
                // for good: asked twice
                let key = egui::Id::new(("dismiss", &c.id, c.kept));
                let sure = ui.data(|d| d.get_temp::<f64>(key)).is_some_and(|t| ui.input(|i| i.time) - t < 4.0);
                if ui.button(if sure { "Tap again: it is gone for good" } else { "Dismiss" }).clicked() {
                    if sure {
                        app.act(Cmd::Companion(Box::new(CompanionReq { id: c.id.clone(), kept: c.kept, action: "dismiss".into(), ..Default::default() })));
                        ui.data_mut(|d| d.remove::<f64>(key));
                    } else {
                        ui.data_mut(|d| d.insert_temp(key, ui.input(|i| i.time)));
                    }
                }
            });
        });
    }
}

/// Under the map on the turn of a creature of ours.
pub fn turn_bar(app: &mut PlayerApp, ui: &mut egui::Ui, c: &CompanionView) {
    ui.label(theme::accent(format!("{}'s turn · {}/{} hit points{}", c.name, c.hp, c.hp_max, c.move_left.map(|n| format!(" · {n} ft to move")).unwrap_or_default())));
    if c.ordered == Some(false) {
        ui.label(theme::muted("No order: it only defends itself.").small());
    }
    egui::ScrollArea::vertical().id_salt("companion_bar").max_height(120.0).show(ui, |ui| buttons(app, ui, c));
}

/// An enemy leaves the reach of a creature of ours: its reaction.
pub fn opportunity(app: &mut PlayerApp, ctx: &egui::Context) {
    if !app.online || app.screen != Screen::Sheet || app.own.asking().is_some() || !app.tactics.opportunities.is_empty() || app.ui_state.asks.first().is_some() {
        return;
    }
    let Some((c, o)) = app.companions.iter().find_map(|c| c.opportunities.iter().find(|o| !app.let_go.contains(&o.id)).map(|o| (c.clone(), o.clone()))) else { return };
    let mut r: Option<CompanionReq> = None;
    let width = (ctx.screen_rect().width() - 32.0).min(360.0);
    egui::Window::new("Its opportunity attack").id(egui::Id::new("companion_opportunity")).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).fixed_size([width, 0.0]).show(ctx, |ui| {
        ui.add(egui::Label::new(egui::RichText::new(format!("{} is leaving the reach of {}", o.against_name, c.name)).size(20.0).strong().color(theme::ORANGE)).wrap());
        ui.add_space(8.0);
        let wide = ui.available_width();
        for a in c.attacks.iter().filter(|a| a.melee) {
            if ui.add_sized([wide, 44.0], theme::primary(&format!("⚔ {}", a.name))).clicked() {
                r = Some(CompanionReq { id: c.id.clone(), action: "opportunity".into(), index: a.index, mode: RollMode::Normal, ..Default::default() });
            }
        }
        if ui.add_sized([wide, theme::H_CTRL], egui::Button::new("Let it go")).clicked() {
            r = Some(CompanionReq { id: c.id.clone(), action: "let_go".into(), ..Default::default() });
        }
    });
    if let Some(r) = r {
        app.let_go.push(o.id);
        app.act(Cmd::Companion(Box::new(r)));
    }
}
