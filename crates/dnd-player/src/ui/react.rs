//! A chance at an opportunity attack: a card over the sheet with the
//! player's melee attacks and "Let it go". Taking it spends their reaction.

use crate::app::{PlayerApp, Screen};
use crate::client::Cmd;
use crate::theme;
use dnd_core::play::{AttackOpts, RollMode};

/// The card, when a creature is leaving the character's reach.
pub fn card(app: &mut PlayerApp, ctx: &egui::Context) {
    // a roll the DM asked for comes first
    if !app.online || app.character.is_none() || app.viewing_local.is_some() || app.screen != Screen::Sheet || app.own.asking().is_some() || app.ui_state.asks.first().is_some() {
        return;
    }
    let Some(o) = app.tactics.opportunities.iter().find(|o| !app.let_go.contains(&o.id)).cloned() else { return };
    let melee: Vec<(usize, String)> = app.sheet.as_ref().map(|s| s.attacks.iter().enumerate().filter(|(_, a)| a.reach.melee > 0 && !a.offhand).map(|(i, a)| (i, format!("⚔ {} {}", a.name, if a.bonus >= 0 { format!("+{}", a.bonus) } else { a.bonus.to_string() }))).collect()).unwrap_or_default();
    let (mut take, mut pass) = (None, false);
    let width = (ctx.screen_rect().width() - 32.0).min(360.0);
    egui::Window::new("Opportunity attack").id(egui::Id::new("opportunity")).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).fixed_size([width, 0.0]).show(ctx, |ui| {
        ui.vertical_centered(|ui| {
            ui.add_space(4.0);
            ui.add(egui::Label::new(egui::RichText::new(format!("{} is leaving your reach", o.against_name)).size(20.0).strong().color(theme::ORANGE)).wrap());
            ui.add(egui::Label::new(theme::muted("Use your reaction to make one melee attack before it goes?")).wrap());
            ui.add_space(8.0);
            let wide = ui.available_width();
            for (i, label) in &melee {
                if ui.add_sized([wide, 44.0], theme::primary(label)).clicked() {
                    take = Some(*i);
                }
            }
            if melee.is_empty() {
                ui.label(theme::muted("You have no melee attack."));
            }
            pass = ui.add_sized([wide, theme::H_CTRL], egui::Button::new("Let it go")).clicked();
        });
    });
    if let Some(attack) = take {
        app.let_go.push(o.id);
        let opts = AttackOpts { opportunity: o.id, sneak: app.attack_opts.sneak, ..Default::default() };
        app.act(Cmd::Attack { attack, target: o.against.clone(), mode: RollMode::Normal, opts });
    } else if pass {
        app.let_go.push(o.id);
        app.act(Cmd::Do { action: "let_go".into(), arg: o.id.to_string() });
    }
}

/// A spell being cast that the character could counter: a card with the
/// slots they could spend, and "Let it go".
pub fn counter_card(app: &mut PlayerApp, ctx: &egui::Context) {
    if !app.online || app.character.is_none() || app.viewing_local.is_some() || app.screen != Screen::Sheet || app.own.asking().is_some() {
        return;
    }
    let Some(o) = app.tactics.counter.clone() else { return };
    let (mut take, mut pass) = (None, false);
    let width = (ctx.screen_rect().width() - 32.0).min(360.0);
    egui::Window::new("Counterspell").id(egui::Id::new("counterspell")).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).fixed_size([width, 0.0]).show(ctx, |ui| {
        ui.vertical_centered(|ui| {
            ui.add_space(4.0);
            ui.add(egui::Label::new(egui::RichText::new(format!("{} is casting {}", o.caster, o.spell)).size(20.0).strong().color(theme::ORANGE)).wrap());
            ui.add(egui::Label::new(theme::muted("Use your reaction and a spell slot to stop it? A slot of the spell's level or higher always works. A lower one takes a spellcasting ability check against DC 10 + the spell's level.")).wrap());
            ui.add_space(8.0);
            let wide = ui.available_width();
            for slot in &o.slots {
                if ui.add_sized([wide, 44.0], theme::primary(&format!("Counterspell: level {slot} slot"))).clicked() {
                    take = Some(*slot);
                }
            }
            pass = ui.add_sized([wide, theme::H_CTRL], egui::Button::new("Let it go")).clicked();
        });
    });
    if let Some(slot) = take {
        app.tactics.counter = None;
        app.act(Cmd::Do { action: "counterspell".into(), arg: slot.to_string() });
    } else if pass {
        app.tactics.counter = None;
        app.act(Cmd::Do { action: "let_spell".into(), arg: String::new() });
    }
}

/// How the character moves, their jumps, eyes averted and breath held:
/// at any time, not only on their turn.
fn standing(app: &mut PlayerApp, ui: &mut egui::Ui) {
    if !app.online || app.my_token().is_none() {
        return;
    }
    let mut todo: Option<(&str, String)> = None;
    ui.horizontal_wrapped(|ui| {
        let mut mode = if app.tactics.move_mode.is_empty() { "walk".to_string() } else { app.tactics.move_mode.clone() };
        let was = mode.clone();
        egui::ComboBox::from_id_salt("move_how")
            .selected_text(format!("Moving: {mode}"))
            .show_ui(ui, |ui| {
                for m in dnd_core::wilds::MODES {
                    if m != "fly" || app.tactics.can_fly {
                        ui.selectable_value(&mut mode, m.to_string(), m);
                    }
                }
            })
            .response
            .on_hover_text("Climbing or swimming without a speed for it costs 1 more for each foot. So does squeezing through a space one size too small, with disadvantage on your attacks and advantage on attacks against you. Jump: your next move is one long jump, over difficult terrain and the fallen, no farther than your jump distance; landing on difficult terrain takes a DC 10 Acrobatics check or you fall prone");
        if mode != was {
            todo = Some(("move_mode", mode));
        }
        if let Some(s) = &app.sheet {
            let (long, high) = dnd_core::wilds::jumps(s);
            ui.label(theme::muted(format!("Jump: {long} ft long, {high} ft high")).small()).on_hover_text("With a 10-foot run; half as far from a standing start. Each foot jumped costs a foot of movement");
        }
        let mut avert = app.tactics.averting;
        if ui.checkbox(&mut avert, "Avert eyes").on_hover_text("Look away from every gaze (a basilisk's, a medusa's): no save at the start of your turn, but you can't see that creature, so your attacks at it have disadvantage and its attacks at you advantage").changed() {
            todo = Some(("avert", if avert { "on" } else { "off" }.to_string()));
        }
        if app.tactics.breath > 0 {
            ui.label(theme::muted(format!("{} rounds of air", app.tactics.breath)).small());
            if ui.small_button("Breathe").clicked() {
                todo = Some(("breathe", String::new()));
            }
        } else if ui.small_button("Hold breath").on_hover_text("1 + your Constitution modifier minutes (30 seconds at least). After that you suffocate: your Constitution modifier in rounds, then 0 hit points").clicked() {
            todo = Some(("hold_breath", String::new()));
        }
    });
    // Witch Sight: who nearby is not what they seem
    for line in &app.tactics.true_forms {
        ui.label(egui::RichText::new(format!("Witch Sight: {line}")).small().color(theme::ORANGE));
    }
    if let Some((a, arg)) = todo {
        app.act(Cmd::Do { action: a.into(), arg });
    }
}

/// Which way a bullseye lantern points: a turn of the wrist, at any time.
fn facing(app: &mut PlayerApp, ui: &mut egui::Ui) {
    if !app.online || !app.tactics.cone_light {
        return;
    }
    let mut way = None;
    ui.horizontal_wrapped(|ui| {
        ui.label(theme::muted("Point the lantern").small());
        for (key, arrow) in [("nw", "↖"), ("n", "↑"), ("ne", "↗"), ("w", "←"), ("e", "→"), ("sw", "↙"), ("s", "↓"), ("se", "↘")] {
            if ui.small_button(arrow).on_hover_text("Your bullseye lantern shines this way on the map (up is the top of the map). It also turns when you step or attack").clicked() {
                way = Some(key);
            }
        }
    });
    if let Some(w) = way {
        app.act(Cmd::Do { action: "face".into(), arg: w.into() });
    }
}

/// Dash, Dodge and Disengage, on the player's turn.
pub fn actions(app: &mut PlayerApp, ui: &mut egui::Ui) {
    facing(app, ui);
    standing(app, ui);
    if !app.online || !app.my_turn() {
        return;
    }
    if app.tactics.surprised {
        ui.label(egui::RichText::new("Surprised: no move, action or reaction this turn").color(theme::ORANGE));
    }
    let mut todo = None;
    ui.horizontal_wrapped(|ui| {
        for (action, label, tip) in [
            ("dash", "Dash", "Use your action to move twice as far this turn"),
            ("dodge", "Dodge", "Use your action: until your next turn, attacks against you have disadvantage and you have advantage on Dexterity saves"),
            ("disengage", "Disengage", "Use your action: moving away provokes no opportunity attacks this turn"),
            ("ready", "Ready", "Use your action to hold one: say what sets it off, then attack or cast on someone else's turn with your reaction, before your next turn"),
            ("hide", "Hide", "Use your action: roll Stealth against each enemy's passive Perception. Only out of their clear sight: behind good cover, in darkness, or invisible. Attacking or casting ends it"),
            ("search", "Search", "Use your action: roll Wisdom (Perception) against the Stealth of every enemy hidden from you"),
            ("use_object", "Use an object", "Use your action on a thing with no button of its own: a lever, a stuck door, a second object this turn. Say what you do with it. A thief with Fast Hands may spend a bonus action instead"),
        ] {
            let on = action == "disengage" && app.tactics.disengaged;
            if ui.add_enabled(!on, egui::Button::new(label)).on_hover_text(tip).on_disabled_hover_text("You have disengaged this turn").clicked() {
                todo = Some(action);
            }
        }
        if app.tactics.reaction_used {
            ui.label(theme::muted("reaction used").small());
        }
        if !app.tactics.hidden_from.is_empty() {
            ui.label(theme::muted(format!("hidden from {}", app.tactics.hidden_from.join(", "))).small());
        }
        // the attack that just missed: Stroke of Luck makes it a hit
        if !app.tactics.luck.is_empty() && ui.add(theme::primary(&format!("Stroke of Luck: hit {}", app.tactics.luck))).on_hover_text("Your last attack missed: it hits instead (once a short or long rest)").clicked() {
            todo = Some("luck");
        }
        // a 1 on the d20: a halfling rolls it again
        if !app.tactics.lucky.is_empty() && ui.add(theme::primary(&format!("Lucky: roll again at {}", app.tactics.lucky))).on_hover_text("You rolled a 1: roll the attack again, and use the new roll").clicked() {
            todo = Some("lucky");
        }
    });
    // standing up, Grapple and Shove on the chosen target, escaping, letting go
    let has = |k: &str| app.character.as_ref().is_some_and(|c| c.conditions.iter().any(|x| x == k));
    let (prone, grappled) = (has("prone"), has("grappled"));
    let target = app.targets.first().and_then(|t| app.encounter.as_ref().and_then(|e| e.combatants.iter().find(|c| &c.id == t)).map(|c| (c.id.clone(), c.name.clone())));
    let mut with: Option<(&str, String)> = None;
    ui.horizontal_wrapped(|ui| {
        if prone && ui.add(theme::primary("Stand up")).on_hover_text("Costs half your speed. While prone, moving is crawling: every foot costs two").clicked() {
            with = Some(("stand_up", String::new()));
        }
        if let Some((id, name)) = &target {
            let tip = "One of your attacks: your Athletics against its Athletics or Acrobatics. A creature within 5 feet, no more than one size larger";
            if ui.button(format!("Grapple {name}")).on_hover_text(format!("{tip}. Won: it is grappled (speed 0); you can drag it at half speed")).clicked() {
                with = Some(("grapple", id.clone()));
            }
            if ui.button("Shove: prone").on_hover_text(format!("{tip}. Won: it is knocked prone")).clicked() {
                with = Some(("shove_prone", id.clone()));
            }
            if ui.button("Shove: away").on_hover_text(format!("{tip}. Won: it is pushed 5 feet away")).clicked() {
                with = Some(("shove_push", id.clone()));
            }
        }
        if grappled {
            let by = if app.tactics.grappled_by.is_empty() { String::new() } else { format!(" from {}", app.tactics.grappled_by) };
            if ui.add(theme::primary(&format!("Escape{by}"))).on_hover_text("Your action: your Athletics or Acrobatics (the better) against their Athletics").clicked() {
                with = Some(("escape", String::new()));
            }
        }
        if !app.tactics.holding.is_empty() && ui.button(format!("Let go of {}", app.tactics.holding.join(", "))).clicked() {
            with = Some(("release", String::new()));
        }
        // a mount: on, off, and its one action
        if app.tactics.riding.is_empty() {
            if let Some((id, name)) = &target {
                if ui.button(format!("Mount {name}")).on_hover_text("A willing creature within 5 feet, at least one size larger: half your speed. It then moves on your turn (move your own token) and can only Dash, Disengage or Dodge").clicked() {
                    with = Some(("mount", id.clone()));
                }
            }
        } else {
            ui.label(theme::muted(format!("on {}: {} ft left", app.tactics.riding, app.tactics.mount_left)).small());
            for (a, label) in [("mount_dash", "Mount: Dash"), ("mount_disengage", "Mount: Disengage"), ("mount_dodge", "Mount: Dodge")] {
                if ui.small_button(label).on_hover_text("Your mount's one action this turn").clicked() {
                    with = Some((a, String::new()));
                }
            }
            if ui.button("Dismount").on_hover_text("Half your speed").clicked() {
                with = Some(("mount", String::new()));
            }
        }
        if app.tactics.burning && ui.add(theme::primary("Put out the flames")).on_hover_text("Your action: a DC 10 Dexterity check ends the alchemist's fire").clicked() {
            with = Some(("douse", String::new()));
        }
    });
    if let Some(a) = todo {
        app.act(Cmd::Do { action: a.into(), arg: String::new() });
    } else if let Some((a, arg)) = with {
        app.act(Cmd::Do { action: a.into(), arg });
    }
}

/// A hit just taken, when a reaction may lessen it: Uncanny Dodge halves
/// it, Deflect Missiles takes 1d10 + Dexterity + monk level off a ranged
/// weapon's (the player rolls the d10); a bard's Cutting Words takes a
/// Bardic Inspiration die off a creature's attack roll on anyone near.
pub fn hit_card(app: &mut PlayerApp, ctx: &egui::Context) {
    if !app.online || app.character.is_none() || app.viewing_local.is_some() || app.screen != Screen::Sheet || app.own.asking().is_some() || app.ui_state.asks.first().is_some() || !app.tactics.opportunities.is_empty() {
        return;
    }
    let Some(hit) = app.tactics.hit.clone() else { return };
    if app.tactics.hit_reactions.is_empty() || app.hit_taken.as_ref() == Some(&hit) {
        return;
    }
    let (mut todo, mut take) = (None, false);
    let width = (ctx.screen_rect().width() - 32.0).min(360.0);
    egui::Window::new("Hit").id(egui::Id::new("hit_reaction")).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).fixed_size([width, 0.0]).show(ctx, |ui| {
        ui.vertical_centered(|ui| {
            ui.add_space(4.0);
            let by = if hit.by.is_empty() { "An attack".to_string() } else { hit.by.clone() };
            let me = app.character.as_ref().map(|c| c.name.clone()).unwrap_or_default();
            let on = if hit.on.is_empty() || hit.on == me { "you".to_string() } else { hit.on.clone() };
            ui.add(egui::Label::new(egui::RichText::new(format!("{by} hits {on} for {}", hit.damage)).size(20.0).strong().color(theme::ORANGE)).wrap());
            if hit.total > 0 {
                ui.add(egui::Label::new(theme::muted(format!("Attack roll {} against AC {}", hit.total, hit.ac))).wrap());
            }
            ui.add(egui::Label::new(theme::muted("Use your reaction?")).wrap());
            ui.add_space(8.0);
            let wide = ui.available_width();
            for r in &app.tactics.hit_reactions {
                let (action, label) = match r.as_str() {
                    "Uncanny Dodge" => ("uncanny", format!("Uncanny Dodge: take {} instead", hit.damage / 2)),
                    "Cutting Words" => ("cutting_words", format!("Cutting Words: roll a Bardic Inspiration die off the {}", hit.total)),
                    _ => ("deflect", "Deflect Missiles: roll 1d10 to lessen it".to_string()),
                };
                if ui.add_sized([wide, 44.0], theme::primary(&label)).clicked() {
                    todo = Some(action);
                }
            }
            take = ui.add_sized([wide, theme::H_CTRL], egui::Button::new(if on == "you" { "Take it" } else { "Let it stand" })).clicked();
        });
    });
    if let Some(a) = todo {
        app.hit_taken = Some(hit);
        app.act(Cmd::Do { action: a.into(), arg: String::new() });
    } else if take {
        app.hit_taken = Some(hit);
    }
}
