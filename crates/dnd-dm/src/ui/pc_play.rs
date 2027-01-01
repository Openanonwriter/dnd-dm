//! What a player's character can do besides a plain attack, in the DM's
//! tracker: the options that ride on an attack (Sneak Attack, Divine Smite,
//! Reckless Attack...), the Use buttons of their limited features, and the
//! items they carry that are used, cast from, switched on or thrown. The
//! same things the player's app offers, for a DM who runs the character.

use crate::ui::encounter::EncounterState;
use crate::ui::theme;
use dnd_core::features::{font_cost, pool_of, use_choices, use_kind_on, use_pool, UseKind};
use dnd_core::play::{AttackOpts, OpenHand};
use dnd_core::sheet::Sheet;
use dnd_core::World;
use eframe::egui;

/// Where the pick of a weapon's own magic is kept until the attack.
fn strike_key(who: &str, attack: &str) -> egui::Id {
    egui::Id::new(("dm_item_strike", who.to_string(), attack.to_string()))
}

/// The options for the attack about to be made, with what was picked of the
/// weapon's own magic. What is picked for one attack is cleared by it.
pub fn opts_for(ctx: &egui::Context, st: &mut EncounterState, who: &str, attack: &str) -> AttackOpts {
    let (item_strike, item_charges): (u32, u32) = ctx.data(|d| d.get_temp(strike_key(who, attack))).unwrap_or_default();
    ctx.data_mut(|d| d.remove::<(u32, u32)>(strike_key(who, attack)));
    let opts = AttackOpts { item_strike, item_charges, ..st.pc_opts };
    let mut next = st.pc_opts;
    next.riders_spent();
    st.pc_opts = AttackOpts { sneak: next.sneak, strike: next.strike, how: next.how, knock_out: next.knock_out, ..Default::default() };
    opts
}

/// What rides on the character's next attack.
pub fn attack_options(ui: &mut egui::Ui, w: &World, st: &mut EncounterState, id: &str, s: &Sheet) {
    let inspired = w.campaign.character(id).and_then(|c| c.inspired.clone());
    let stunning = s.features.iter().any(|f| f.name == "Stunning Strike");
    let once: Vec<&str> = ["Divine Strike", "Colossus Slayer"].into_iter().filter(|f| dnd_core::passives::has(s, f)).collect();
    let open_hand = dnd_core::passives::has(s, "Open Hand Technique");
    let o = &mut st.pc_opts;
    let hows = dnd_core::class_features::attack_kinds(s);
    let quiver = dnd_core::passives::has(s, "Quivering Palm");
    let hurl = dnd_core::passives::has(s, "Hurl Through Hell");
    {
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut o.knock_out, "Knock out").on_hover_text("A melee attack that takes a creature to 0 hit points leaves it unconscious and stable instead of dead.");
            if !hows.is_empty() {
                use dnd_core::play::AttackHow;
                egui::ComboBox::from_id_salt(("dm_attack_how", id)).selected_text(o.how.label()).show_ui(ui, |ui| {
                    ui.selectable_value(&mut o.how, AttackHow::Normal, AttackHow::Normal.label());
                    for h in &hows {
                        ui.selectable_value(&mut o.how, *h, h.label()).on_hover_text(h.tip());
                    }
                })
                .response
                .on_hover_text("What the next attack is: one of the Attack action's, or one a feature gives.");
            }
            if quiver {
                ui.checkbox(&mut o.quiver, "Quivering Palm (3 ki)").on_hover_text("On the next unarmed strike that hits: lethal vibrations, ended later with an action (Use Quivering Palm).");
            }
            if hurl {
                ui.checkbox(&mut o.hurl, "Hurl Through Hell").on_hover_text("On the next hit, once between long rests: the creature vanishes until the end of their next turn; 10d10 psychic unless it is a fiend.");
            }
            if s.sneak_dice > 0 {
                ui.checkbox(&mut o.sneak, format!("Sneak Attack {}d6", s.sneak_dice)).on_hover_text("Once a turn, on a hit with a finesse or ranged weapon, with advantage or an ally next to the target. The app checks; untick to hold it back.");
            }
            if s.reckless {
                ui.checkbox(&mut o.reckless, "Reckless").on_hover_text("This turn: advantage on their Strength melee attacks, and attacks against them have advantage until their next turn.");
            }
            if s.smite {
                let left: Vec<u32> = (1..=s.spell_slots.len() as u32).filter(|l| s.spell_slots_used.get(*l as usize - 1).copied().unwrap_or(0) < s.spell_slots[*l as usize - 1]).collect();
                let label = if o.smite == 0 { "No smite".to_string() } else { format!("Smite: level {} slot", o.smite) };
                egui::ComboBox::from_id_salt("dm_smite").selected_text(label).show_ui(ui, |ui| {
                    ui.selectable_value(&mut o.smite, 0, "No smite");
                    for l in left {
                        ui.selectable_value(&mut o.smite, l, format!("Smite: level {l} slot ({}d8)", (1 + l).min(5)));
                    }
                })
                .response
                .on_hover_text("Divine Smite on the next melee hit: the slot is spent only if it hits. +1d8 against undead and fiends.");
            }
            if stunning {
                ui.checkbox(&mut o.stun, "Stunning Strike (1 ki)").on_hover_text("On the next melee weapon hit: 1 ki, and the target makes a Constitution save or is stunned until the end of their next turn.");
            }
            if !once.is_empty() {
                ui.checkbox(&mut o.strike, once.join(" · ")).on_hover_text("Once a turn, its extra damage on the first weapon hit (Colossus Slayer: on a creature already hurt).");
            }
            if open_hand {
                let name = |o: OpenHand| match o {
                    OpenHand::No => "Open Hand: nothing",
                    OpenHand::Prone => "Open Hand: knock prone",
                    OpenHand::Push => "Open Hand: push 15 ft",
                    OpenHand::Reactions => "Open Hand: no reactions",
                };
                egui::ComboBox::from_id_salt("dm_open_hand").selected_text(name(o.open_hand)).show_ui(ui, |ui| {
                    for x in [OpenHand::No, OpenHand::Prone, OpenHand::Push, OpenHand::Reactions] {
                        ui.selectable_value(&mut o.open_hand, x, name(x));
                    }
                })
                .response
                .on_hover_text("On a Flurry of Blows hit: a Dexterity save or prone, a Strength save or pushed 15 feet, or no reactions until the end of their next turn.");
            }
            if let Some(i) = &inspired {
                ui.checkbox(&mut o.inspire, format!("Bardic Inspiration {}", i.die)).on_hover_text(format!("From {}: added to the next attack roll, then gone.", i.from));
            }
        });
    }
    // a weapon's own magic, picked for its next hit
    for a in s.attacks.iter().filter(|a| a.strikes.iter().any(|x| x.chosen)) {
        let key = strike_key(id, &a.name);
        let (mut pick, mut n): (u32, u32) = ui.data(|d| d.get_temp(key)).unwrap_or_default();
        let before = (pick, n);
        ui.horizontal_wrapped(|ui| {
            ui.label(theme::muted(format!("{}:", a.name)).small());
            for (i, x) in a.strikes.iter().enumerate().filter(|(_, x)| x.chosen) {
                let me = i as u32 + 1;
                let mut on = pick == me;
                let price = if x.cost > 0 { format!(" ({} ch.)", if x.most > x.cost { format!("{}\u{2013}{}", x.cost, x.most) } else { x.cost.to_string() }) } else { String::new() };
                let why = if x.cost > 0 { "No charges left for it" } else { "Used: it is back at dawn" };
                if ui.add_enabled(x.ready, egui::Checkbox::new(&mut on, format!("{}{price}", dnd_core::item_magic::say(x)))).on_hover_text("On this weapon's next hit. Nothing is spent on a miss.").on_disabled_hover_text(why).changed() {
                    pick = if on { me } else { 0 };
                    n = x.cost;
                }
                if on && x.most > x.cost {
                    let top = x.most.min(a.item_charges.unwrap_or(x.most)).max(x.cost);
                    ui.add(egui::DragValue::new(&mut n).range(x.cost..=top).suffix(" ch."));
                }
            }
        });
        if (pick, n) != before {
            ui.data_mut(|d| d.insert_temp(key, (pick, n)));
        }
    }
}

/// One thing pressed in the rows below.
enum Todo {
    /// A feature used: its name, on whom, how many, which way.
    Use(String, String, u32, String),
    /// A sheet action by its key (`use_back`, `heal`...) and its argument.
    Mark(&'static str, String),
    /// The small actions of the player's app, by key and argument.
    Do(&'static str, String),
    /// A feature that acts like a spell, or an item's spell: opened in the cast panel.
    Cast(crate::ui::casting::Casting),
}

/// The character's features with something to press, their items to use,
/// and the small actions only a character has.
pub fn rows(ui: &mut egui::Ui, w: &mut World, st: &mut EncounterState, id: &str, by: &str) {
    if let Some(out) = crate::manual::finished("pc_play") {
        st.last_result = out.unwrap_or_else(|e| e);
    }
    let (Some(s), Some(ch)) = (w.sheet(id), w.campaign.character(id).cloned()) else { return };
    let me = ch.name.clone();
    // the target picked for the attack is who a feature or an item is used on
    let chosen: Option<(String, String)> = w.campaign.encounter.find(&st.target).map(|c| (c.id.clone(), c.name.clone()));
    let other = chosen.clone().filter(|(_, n)| *n != me);
    let mut todo: Option<Todo> = None;

    // ---- the small actions of a turn
    ui.horizontal_wrapped(|ui| {
        if ui.button("Ready").on_hover_text("Their action: held for a trigger, then taken with their reaction").clicked() {
            todo = Some(Todo::Do("ready", String::new()));
        }
        let (hit, can) = w.hit_reactions(id);
        if hit.is_some() {
            for (name, key) in [("Deflect Missiles", "deflect"), ("Uncanny Dodge", "uncanny"), ("Cutting Words", "cutting_words")] {
                if can.iter().any(|c| c == name) && ui.button(name).on_hover_text("Their reaction to the hit they just took").clicked() {
                    todo = Some(Todo::Do(key, String::new()));
                }
            }
        }
        if dnd_core::passives::has(&s, "Stroke of Luck") && w.uses_left(id, "Stroke of Luck") > 0 && ui.button("Stroke of Luck").on_hover_text("Their last attack that missed hits instead").clicked() {
            todo = Some(Todo::Do("luck", String::new()));
        }
        if dnd_core::passives::has(&s, "Lucky") && ui.button("Lucky: reroll the attack").on_hover_text("A halfling's 1 on the attack roll, rolled again").clicked() {
            todo = Some(Todo::Do("lucky", String::new()));
        }
        for (i, a) in s.attacks.iter().enumerate() {
            if a.properties.iter().any(|p| p == "reload") && ui.button(format!("Reload {}", a.name)).clicked() {
                todo = Some(Todo::Do("reload", i.to_string()));
            }
            if a.properties.iter().any(|p| p == "burst_fire") && ui.button(format!("Burst fire: {}", a.name)).on_hover_text("A 10-foot cube within its normal range: a Dexterity save or its damage").clicked() {
                todo = Some(Todo::Do("burst_fire", i.to_string()));
            }
        }
        if !w.campaign.encounter.active && ui.button("Recover ammunition").on_hover_text("After a fight: half of what was shot, rounded down").clicked() {
            todo = Some(Todo::Do("recover_ammo", String::new()));
        }
    });

    // ---- features with uses or a Use button
    let limited: Vec<&dnd_core::sheet::FeatureLine> = s.features.iter().filter(|f| f.uses.is_some_and(|u| u > 0) || f.effect.is_some() || use_kind_on(&s, &f.name).is_some() || matches!(dnd_core::passives::like(&s, &f.name).as_str(), "Divine Intervention" | "Fiendish Resilience" | "Wild Shape")).collect();
    if !limited.is_empty() {
        egui::CollapsingHeader::new(egui::RichText::new("Features to use").strong()).id_salt(("pc_features", id)).default_open(true).show(ui, |ui| {
            for f in limited {
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new(&f.name).strong()).on_hover_text(f.short());
                    if let Some(max) = f.uses.filter(|u| *u > 0) {
                        let left = w.uses_left(id, &f.name);
                        ui.label(theme::muted(format!("{left}/{max}{}", if f.recharge.is_empty() { String::new() } else { format!(" · back after a {}", f.recharge.replace('_', " ")) })).small());
                        if left < max as u32 && ui.small_button("+1 back").on_hover_text("Give one use back").clicked() {
                            todo = Some(Todo::Mark("use_back", f.name.clone()));
                        }
                    }
                    if let Some(t) = feature_buttons(ui, w, &s, &ch, id, by, &f.name, &chosen, &other) {
                        todo = Some(t);
                    }
                });
            }
        });
    }

    // ---- spell slots given back by hand, as on the player's sheet
    let spent: Vec<u32> = (1..=s.spell_slots.len() as u32).filter(|l| s.spell_slots_used.get(*l as usize - 1).copied().unwrap_or(0) > 0).collect();
    if !spent.is_empty() {
        ui.horizontal_wrapped(|ui| {
            ui.label(theme::muted("Give a slot back:").small());
            for l in spent {
                if ui.small_button(format!("level {l}")).clicked() {
                    todo = Some(Todo::Mark("slot_back", l.to_string()));
                }
            }
        });
    }

    // ---- items: used up, cast from, switched on, thrown
    let items: Vec<&dnd_core::sheet::InventoryLine> = s.inventory.iter().filter(|l| l.qty > 0 && (!l.use_verb.is_empty() || !l.casts.is_empty() || l.dawn || l.switch)).collect();
    let bombs: Vec<&dnd_core::sheet::ExplosiveLine> = s.explosives.iter().filter(|e| e.qty > 0).collect();
    if !items.is_empty() || !bombs.is_empty() {
        egui::CollapsingHeader::new(egui::RichText::new("Items to use").strong()).id_salt(("pc_items", id)).default_open(true).show(ui, |ui| {
            for l in items {
                ui.horizontal_wrapped(|ui| {
                    let mut facts = vec![format!("×{}", l.qty)];
                    if let Some((left, max)) = l.charges {
                        facts.push(format!("{left}/{max} charges"));
                    }
                    ui.label(egui::RichText::new(&l.name).strong());
                    ui.label(theme::muted(facts.join(" · ")).small());
                    if !l.use_verb.is_empty() {
                        if ui.button(&l.use_verb).on_hover_text("An action in a fight. Uses one up").clicked() {
                            todo = Some(Todo::Do("use_item", l.item.clone()));
                        }
                        if l.use_on_others {
                            if let Some((tid, name)) = &other {
                                if ui.button(format!("{} on {name}", if l.use_verb == "Drink" { "Give" } else { &l.use_verb })).on_hover_text("Someone within 5 feet").clicked() {
                                    todo = Some(Todo::Do("use_item", format!("{},{tid}", l.item)));
                                }
                            }
                        }
                    }
                    let left = l.charges.map(|c| c.0).unwrap_or(0);
                    for c in &l.casts {
                        let key = egui::Id::new(("dm_item_charges", id, &l.item, &c.spell));
                        let mut n: u32 = ui.data(|d| d.get_temp(key)).unwrap_or(c.cost).clamp(c.cost, c.most.max(c.cost));
                        if c.most > c.cost {
                            ui.add(egui::DragValue::new(&mut n).range(c.cost..=c.most).suffix(" ch."));
                            ui.data_mut(|d| d.insert_temp(key, n));
                        }
                        let label = match &c.power {
                            Some(_) if c.name == l.name => "Use its power".to_string(),
                            Some(_) => c.name.clone(),
                            None => format!("Cast {}", c.name),
                        };
                        let why = if c.used { c.limit.clone() } else { "Not enough charges".into() };
                        let say: Vec<&str> = [c.what.as_str(), c.limit.as_str()].into_iter().filter(|x| !x.is_empty()).collect();
                        if ui.add_enabled(left >= n && !c.used, egui::Button::new(label)).on_hover_text(format!("{}{}", if c.bonus { "A bonus action. " } else { "An action. " }, say.join(" · "))).on_disabled_hover_text(why).clicked() {
                            let view = w.map_view(&dnd_core::view::Viewer::Dm);
                            todo = Some(Todo::Cast(crate::ui::casting::Casting::for_item(w, &view, by, &l.item, c, n)));
                        }
                    }
                    if l.switch {
                        let hold = l.lit || l.equipped || l.kind != "weapon";
                        if ui.add_enabled(hold, egui::Button::new(if l.lit { "Switch off" } else { "Switch on" })).on_hover_text("Its flames or its light").on_disabled_hover_text("They must take it in hand first").clicked() {
                            todo = Some(Todo::Do("item_switch", l.item.clone()));
                        }
                    }
                    if l.dawn && ui.button(format!("Dawn: roll {} charges back", l.regain)).clicked() {
                        todo = Some(Todo::Do("recharge", l.item.clone()));
                    }
                });
            }
            for e in bombs {
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new(&e.name).strong());
                    ui.label(theme::muted(format!("×{}", e.qty)).small());
                    if ui.button(if e.explosive.range > 0 { "Throw" } else { "Set off" }).on_hover_text("An action. Uses one up; the damage is rolled here").clicked() {
                        todo = Some(Todo::Do("explode", e.item.clone()));
                    }
                });
            }
        });
    }

    let (cid, name) = (id.to_string(), me);
    match todo {
        None => {}
        Some(Todo::Cast(c)) => {
            st.selected = Some(by.to_string());
            if c.from_list {
                st.act = Some(c);
            } else {
                st.to_map = Some(c);
            }
        }
        Some(Todo::Mark(action, arg)) => {
            if let Err(e) = w.pc_mark(id, action, &arg) {
                st.last_result = e;
            }
        }
        Some(Todo::Use(feature, target, amount, choice)) => {
            let what = format!("{name}: {feature}");
            crate::manual::start(w, "pc_play", what, move |w| w.use_feature(&cid, &feature, &target, amount, &choice).map(|r| r.text));
        }
        Some(Todo::Do(action, arg)) => {
            let what = format!("{name}: {}", action.replace('_', " "));
            crate::manual::start(w, "pc_play", what, move |w| {
                let text = |r: Result<String, String>| r.map(|t| dnd_core::play::ActionResult { text: t, ..Default::default() });
                match action {
                    "ready" => text(w.pc_ready(&cid)),
                    "deflect" => w.react_to_hit(&cid, "Deflect Missiles"),
                    "uncanny" => w.react_to_hit(&cid, "Uncanny Dodge"),
                    "cutting_words" => w.react_to_hit(&cid, "Cutting Words"),
                    "luck" => w.stroke_of_luck(&cid),
                    "lucky" => w.lucky_attack(&cid),
                    "resilience" => w.pc_fiendish_resilience(&cid, &arg),
                    "reload" => arg.parse().map_err(|_| "which weapon?".to_string()).and_then(|n| w.pc_reload(&cid, n)),
                    "burst_fire" => arg.parse().map_err(|_| "which weapon?".to_string()).and_then(|n| w.pc_burst(&cid, n)),
                    "recover_ammo" => w.pc_recover_ammo(&cid),
                    "use_item" => {
                        let (item, target) = arg.split_once(',').unwrap_or((arg.as_str(), ""));
                        w.pc_use_item(&cid, item, target)
                    }
                    "counterspell" => w.pc_counterspell(&cid, arg.parse().unwrap_or(3)),
                    "item_switch" => w.pc_item_switch(&cid, &arg),
                    "recharge" => w.pc_recharge(&cid, &arg),
                    "explode" => w.pc_explode(&cid, &arg),
                    _ => Err(format!("unknown action '{action}'")),
                }
                .map(|r| r.text)
            });
        }
    }
    if let Some(out) = crate::manual::finished("pc_play") {
        st.last_result = out.unwrap_or_else(|e| e);
    }
}

/// The Use controls of one feature, as on the player's sheet.
#[allow(clippy::too_many_arguments)]
fn feature_buttons(ui: &mut egui::Ui, w: &World, s: &Sheet, ch: &dnd_core::Character, id: &str, by: &str, feature: &str, chosen: &Option<(String, String)>, other: &Option<(String, String)>) -> Option<Todo> {
    let mut todo = None;
    let plain = |target: &str, amount: u32, choice: &str| Some(Todo::Use(feature.to_string(), target.to_string(), amount, choice.to_string()));
    // one that acts like a spell: through the cast panel, aimed as a spell is
    if let Some(line) = s.features.iter().find(|f| f.name == feature && f.effect.is_some()) {
        let effect = line.effect.clone()?;
        let ready = ch.ready.iter().any(|x| x == feature);
        if !effect.when.is_empty() && !ready {
            ui.label(theme::muted(dnd_core::feature_effects::describe(&effect)).small());
            return None;
        }
        let some = pool_of(s, feature).is_none_or(|(pool, max)| max > ch.uses.get(&pool).copied().unwrap_or(0));
        if ui.add_enabled(some, egui::Button::new(if ready { "Use (ready now)" } else { "Use" })).on_hover_text(dnd_core::feature_effects::describe(&effect)).on_disabled_hover_text("None left until they rest").clicked() {
            let view = w.map_view(&dnd_core::view::Viewer::Dm);
            let mut c = crate::ui::casting::Casting::new(w, by);
            c.choose(w, &view, &dnd_core::feature_effects::spell_id(feature));
            c.from_list = c.aiming.is_none();
            if let Some((t, _)) = chosen {
                c.targets = vec![t.clone()];
            }
            return Some(Todo::Cast(c));
        }
        return None;
    }
    match dnd_core::passives::like(s, feature).as_str() {
        "Divine Intervention" => {
            let wait = ch.divine_wait;
            if ui.add_enabled(wait == 0, egui::Button::new("Call on their deity (d100)")).on_disabled_hover_text(format!("Again after {wait} long rest{}", if wait == 1 { "" } else { "s" })).clicked() {
                return plain("", 0, "");
            }
            return None;
        }
        "Fiendish Resilience" => {
            let now = ch.choices.get("Fiendish Resilience").and_then(|v| v.first()).cloned().unwrap_or_default();
            let mut pick = now.clone();
            egui::ComboBox::from_id_salt(("dm_fiendish", id)).selected_text(if now.is_empty() { "resistance: pick one".to_string() } else { format!("resistance to {now}") }).show_ui(ui, |ui| {
                for t in dnd_core::class_options::DAMAGE_TYPES {
                    ui.selectable_value(&mut pick, t.to_string(), t);
                }
            });
            return (pick != now).then(|| Todo::Do("resilience", pick));
        }
        "Wild Shape" => {
            let unlimited = ch.class_level("druid") >= 20;
            let left = pool_of(s, feature).map(|(pool, max)| max.saturating_sub(ch.uses.get(&pool).copied().unwrap_or(0))).unwrap_or(0);
            if s.beast_shapes.is_empty() {
                return None;
            }
            let key = egui::Id::new(("dm_wild_shape", id));
            let mut pick: String = ui.data_mut(|d| d.get_temp::<String>(key)).filter(|p| s.beast_shapes.iter().any(|b| &b.id == p)).unwrap_or_else(|| s.beast_shapes[0].id.clone());
            let shown = s.beast_shapes.iter().find(|b| b.id == pick).map(|b| format!("{} (CR {})", b.name, b.cr)).unwrap_or_default();
            egui::ComboBox::from_id_salt(("dm_wild_shape_pick", id)).selected_text(shown).height(320.0).show_ui(ui, |ui| {
                for b in &s.beast_shapes {
                    ui.selectable_value(&mut pick, b.id.clone(), format!("{} (CR {})", b.name, b.cr));
                }
            });
            if ui.add_enabled(unlimited || left > 0, egui::Button::new("Take this shape")).on_hover_text("An action").on_disabled_hover_text("None left until they rest").clicked() {
                todo = plain("", 0, &pick);
            }
            if s.beast_form.is_some() && ui.button("Change back").on_hover_text("A bonus action").clicked() {
                todo = plain("", 0, "revert");
            }
            ui.data_mut(|d| d.insert_temp(key, pick));
            return todo;
        }
        _ => {}
    }
    let kind = use_kind_on(s, feature)?;
    let (pool, max, cost) = use_pool(s, feature)?;
    let left = if cost == 0 { u32::MAX } else { max.saturating_sub(ch.uses.get(&pool).copied().unwrap_or(0)) };
    let some = left >= cost.max(1) || cost == 0;
    let like = dnd_core::passives::like(s, feature);
    match kind {
        UseKind::Shape => {}
        UseKind::Choice if use_choices(&like).len() > 6 => {
            ui.add_enabled_ui(some, |ui| {
                ui.menu_button(format!("{feature}…"), |ui| {
                    egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                        for (choice, label) in use_choices(&like) {
                            if ui.button(label).clicked() {
                                todo = plain("", 0, &choice);
                                ui.close_menu();
                            }
                        }
                    });
                });
            });
        }
        UseKind::Choice => {
            for (choice, label) in use_choices(&like) {
                let free = like != "Primeval Awareness" || choice.parse::<usize>().is_ok_and(|l| s.spell_slots_used.get(l - 1).copied().unwrap_or(0) < s.spell_slots.get(l - 1).copied().unwrap_or(0));
                if free && ui.add_enabled(some, egui::Button::new(label)).on_disabled_hover_text("Not enough left").clicked() {
                    todo = plain("", 0, &choice);
                }
            }
        }
        UseKind::Share => {
            let most = 5 * ch.class_level("cleric");
            let (tid, name) = chosen.clone().unwrap_or_default();
            let who = if name.is_empty() || name == ch.name { "themselves".to_string() } else { name };
            let key = egui::Id::new(("dm_share", id));
            let mut n: u32 = ui.data_mut(|d| *d.get_temp_mut_or(key, most));
            ui.add(egui::DragValue::new(&mut n).range(1..=most.max(1)).suffix(" hp"));
            ui.data_mut(|d| d.insert_temp(key, n));
            if ui.add_enabled(some, egui::Button::new(format!("Restore to {who}"))).on_hover_text(format!("{most} hit points in all, no one above half their hit points. Shared among several: give each their part by hand, or use this once and adjust the others.")).clicked() {
                todo = plain("", 0, &format!("{tid}={}", n.min(most)));
            }
        }
        UseKind::Plain => {
            if ui.add_enabled(some, egui::Button::new("Use")).on_disabled_hover_text("None left until they rest").clicked() {
                todo = plain("", 0, "");
            }
        }
        UseKind::Ally => {
            let label = match other {
                Some((_, n)) if like == "Bardic Inspiration" => format!("Give to {n}"),
                Some((_, n)) => format!("Use on {n}"),
                None => "Pick the attack's target first".to_string(),
            };
            if ui.add_enabled(some && other.is_some(), egui::Button::new(label)).clicked() {
                todo = other.as_ref().and_then(|(t, _)| plain(t, 0, ""));
            }
        }
        UseKind::Pool => {
            let (tid, name) = chosen.clone().unwrap_or_default();
            let who = if name.is_empty() || name == ch.name { "themselves".to_string() } else { name };
            let key = egui::Id::new(("dm_lay_on_hands", id));
            let mut n: u32 = ui.data_mut(|d| *d.get_temp_mut_or(key, 5u32));
            ui.add(egui::DragValue::new(&mut n).range(1..=left.max(1)).suffix(" points"));
            ui.data_mut(|d| d.insert_temp(key, n));
            if ui.add_enabled(some, egui::Button::new(format!("Heal {who}"))).clicked() {
                todo = plain(&tid, n.min(left), "");
            }
            if ui.add_enabled(left >= 5, egui::Button::new("Cure poison (5)")).on_hover_text("Ends the poisoned condition").clicked() {
                todo = plain(&tid, 0, "cure");
            }
        }
        UseKind::Ki => {
            for (choice, label, tip) in [
                ("flurry", "Flurry of Blows", "After the Attack action: two unarmed strikes as a bonus action"),
                ("patient", "Patient Defense", "Dodge as a bonus action"),
                ("dash", "Step: Dash", "Dash as a bonus action"),
                ("disengage", "Step: Disengage", "Disengage as a bonus action"),
            ] {
                if ui.add_enabled(some, egui::Button::new(label)).on_hover_text(format!("1 ki: {tip}")).clicked() {
                    todo = plain("", 0, choice);
                }
            }
        }
        UseKind::Cleanse => match other {
            Some((tid, name)) => {
                if ui.add_enabled(some, egui::Button::new(format!("End a spell on {name}"))).clicked() {
                    todo = plain(tid, 0, "");
                }
            }
            None => {
                for e in ch.spell_effects.iter().filter(|e| !e.spell.is_empty()) {
                    if ui.add_enabled(some, egui::Button::new(format!("End {}", e.name))).clicked() {
                        todo = plain("", 0, &e.id.to_string());
                    }
                }
            }
        },
        UseKind::Recover => {
            let class = if feature == "Arcane Recovery" { "wizard" } else { "druid" };
            let most = ch.class_level(class).div_ceil(2);
            let key = egui::Id::new(("dm_recover", id));
            let mut picked: Vec<u32> = ui.data_mut(|d| d.get_temp::<Vec<u32>>(key)).unwrap_or_default();
            for l in 1..=5u32 {
                let n = s.spell_slots_used.get(l as usize - 1).copied().unwrap_or(0);
                let have = picked.iter().filter(|p| **p == l).count() as u32;
                if n > 0 && ui.add_enabled(have < n && picked.iter().sum::<u32>() + l <= most, egui::Button::new(format!("+ level {l}"))).clicked() {
                    picked.push(l);
                }
            }
            if !picked.is_empty() {
                ui.label(format!("{} of {most} levels", picked.iter().sum::<u32>()));
                if ui.add_enabled(some, egui::Button::new("Recover")).clicked() {
                    todo = plain("", 0, &picked.iter().map(|l| l.to_string()).collect::<Vec<_>>().join(","));
                    picked.clear();
                }
                if ui.small_button("Clear").clicked() {
                    picked.clear();
                }
            }
            ui.data_mut(|d| d.insert_temp(key, picked));
        }
        UseKind::Font => {
            ui.label(theme::muted("Slot → points").small());
            for l in 1..=s.spell_slots.len() as u32 {
                let free = s.spell_slots_used.get(l as usize - 1).copied().unwrap_or(0) < s.spell_slots[l as usize - 1];
                if free && ui.add_enabled(left < max, egui::Button::new(format!("level {l}"))).on_hover_text(format!("A level {l} slot for {l} sorcery points")).clicked() {
                    todo = plain("", 0, &format!("points:{l}"));
                }
            }
            ui.label(theme::muted("Points → slot").small());
            for l in 1..=5u32 {
                let cost = font_cost(l).unwrap_or(99);
                if ui.add_enabled(left >= cost, egui::Button::new(format!("level {l} ({cost})"))).on_hover_text("A bonus action; the slot lasts until a long rest").clicked() {
                    todo = plain("", 0, &format!("slot:{l}"));
                }
            }
        }
    }
    todo
}
