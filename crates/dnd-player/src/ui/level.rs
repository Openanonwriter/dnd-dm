//! A character whose build the DM has locked: the Edit screen (story and
//! picture can be changed, the build only read), and taking a level the DM
//! gave: the message about it and the screen that picks what it brings.

use crate::app::{PlayerApp, Screen, Tab};
use crate::client::Cmd;
use crate::theme;
use crate::ui::create::{chips, dropdown};
use dnd_core::levelup::{self, LevelPick};
use dnd_core::{builder, Advancement, Character, Kind, Library, ABILITY_KEYS};

/// What the level-up screen remembers while it is open.
#[derive(Default)]
pub struct LevelUi {
    pick: LevelPick,
    /// The level the player has had the message about (character, level).
    told: Option<(String, u32)>,
    /// On its way to the DM; the answer closes the screen.
    pub sent: bool,
}

fn top_bar(app: &mut PlayerApp, ctx: &egui::Context, title: &str) {
    let (inset_top, _) = crate::system_insets(ctx);
    egui::TopBottomPanel::top("level_top").frame(egui::Frame::new().fill(theme::BG).inner_margin(egui::Margin { left: 12, right: 12, top: 12 + inset_top as i8, bottom: 12 })).show(ctx, |ui| {
        ui.horizontal(|ui| {
            if ui.button("‹").clicked() {
                app.screen = Screen::Sheet;
            }
            ui.add(egui::Label::new(egui::RichText::new(title).heading().color(theme::ORANGE)).truncate());
        });
        if !app.status.is_empty() && app.status_at.elapsed().as_secs() < 8 {
            ui.colored_label(if app.status_error { theme::BAD } else { theme::GOOD }, &app.status);
        }
    });
}

fn page(ctx: &egui::Context, add: impl FnOnce(&mut egui::Ui)) {
    let (_, inset_bottom) = crate::system_insets(ctx);
    egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::PANEL).inner_margin(egui::Margin { left: 14, right: 0, top: 10, bottom: 14 + inset_bottom as i8 })).show(ctx, |ui| {
        // DND_PLAYER_SCROLL=<points> starts scrolled down (screenshots)
        let mut area = egui::ScrollArea::vertical().auto_shrink([false, false]);
        if let Some(y) = std::env::var("DND_PLAYER_SCROLL").ok().and_then(|v| v.parse::<f32>().ok()) {
            area = area.vertical_scroll_offset(y);
        }
        theme::page_scroll(ui, area, 14, add);
    });
}

// ------------------------------------------------------------------ Edit, locked

pub fn locked_edit(app: &mut PlayerApp, ctx: &egui::Context) {
    let name = app.character.as_ref().map(|c| c.name.clone()).unwrap_or_default();
    top_bar(app, ctx, &format!("Edit {name}"));
    page(ctx, |ui| {
        let (Some(s), Some(ch)) = (app.sheet.clone(), app.character.clone()) else {
            ui.label(theme::muted("Fetching your sheet from the DM…"));
            return;
        };
        theme::card_hi().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(egui::RichText::new(if ch.locked { "🔒 Your build is locked" } else { "The DM made this character" }).strong().size(17.0));
            ui.label(theme::muted("You can change your picture and your story here. The rest is at the bottom to read; if something in it is wrong, ask your DM to unlock it."));
        });
        crate::ui::sheet::persona_fields(app, ui);

        theme::section(ui, "Your build 🔒");
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.disable();
            ui.spacing_mut().interact_size.y = 20.0;
            let mut row = |what: &str, v: String| {
                if !v.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(theme::muted(what));
                        ui.label(v);
                    });
                }
            };
            row("Name", s.name.clone());
            row("Race", s.species.clone());
            row("Class", s.class_line.clone());
            row("Level", s.level.to_string());
            row("Background", s.background.clone());
            row("Scores", ABILITY_KEYS.iter().map(|k| format!("{} {}", k.to_uppercase(), s.abilities.get(k).unwrap_or(10))).collect::<Vec<_>>().join(" · "));
            row("Most hit points", s.hp_max.to_string());
            row("Skills", s.skills.iter().filter(|x| x.proficient).map(|x| if x.expertise { format!("{} (expertise)", x.name) } else { x.name.clone() }).collect::<Vec<_>>().join(", "));
            row("Languages", s.proficiencies.languages.join(", "));
            row("Tools", s.proficiencies.tools.join(", "));
            row("Features", s.features.iter().filter(|f| !f.answered_choice()).map(|f| f.name.clone()).collect::<Vec<_>>().join(", "));
        });
        ui.add_space(20.0);
    });
}

// ------------------------------------------------------------------ the message

/// The level the character would reach, when the DM has given one.
fn next_level(app: &PlayerApp) -> Option<(String, u32)> {
    let c = app.character.as_ref().filter(|c| c.level_ups > 0 && app.viewing_local.is_none())?;
    Some((c.id.clone(), c.total_level() + 1))
}

fn open(app: &mut PlayerApp) {
    app.ui_state.level.pick = LevelPick::default();
    app.ui_state.level.sent = false;
    app.screen = Screen::LevelUp;
}

/// The line at the top of the sheet while a level waits to be taken.
pub fn banner(app: &mut PlayerApp, ui: &mut egui::Ui) {
    let Some((_, level)) = next_level(app).filter(|_| app.online) else { return };
    egui::Frame::new().fill(theme::ORANGE_FAINT).stroke(egui::Stroke::new(1.0_f32, theme::ORANGE)).corner_radius(theme::R_CTRL).inner_margin(egui::Margin::symmetric(10, 6)).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(format!("You can reach level {level}")).strong().size(16.0).color(theme::ORANGE));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add(theme::primary("⬆ Level up")).clicked() {
                    open(app);
                }
            });
        });
    });
}

/// The DM pressed Level Up: said once per level, over the sheet.
pub fn message(app: &mut PlayerApp, ctx: &egui::Context) {
    // DND_PLAYER_SCREEN=edit / level opens that screen once the sheet is there (screenshots)
    if app.screen == Screen::Sheet && app.sheet.is_some() && app.online {
        match std::env::var("DND_PLAYER_SCREEN").as_deref() {
            Ok("edit") => app.edit_character(),
            Ok("level") if next_level(app).is_some() => app.screen = Screen::LevelUp,
            _ => {}
        }
    }
    let Some(next) = next_level(app).filter(|n| app.online && app.screen == Screen::Sheet && app.ui_state.level.told.as_ref() != Some(n)) else { return };
    let name = app.character.as_ref().map(|c| c.name.clone()).unwrap_or_default();
    let mut go = None;
    let r = egui::Modal::new(egui::Id::new("level_up_message")).show(ctx, |ui| {
        ui.set_width((ctx.screen_rect().width() - 48.0).clamp(240.0, 380.0));
        ui.vertical_centered(|ui| {
            ui.label(egui::RichText::new("⬆ Level up!").strong().size(26.0).color(theme::ORANGE));
            ui.add_space(4.0);
            ui.label(egui::RichText::new(format!("{name} can reach level {}.", next.1)).size(17.0));
            ui.label(theme::muted("Choose what the new level brings. Nothing else about your character changes."));
            ui.add_space(10.0);
            let wide = ui.available_width();
            if ui.add_sized([wide, 46.0], theme::primary("Level up now")).clicked() {
                go = Some(true);
            }
            ui.add_space(4.0);
            if ui.add_sized([wide, 40.0], egui::Button::new("Later")).clicked() {
                go = Some(false);
            }
        });
    });
    if go.is_some() || r.should_close() {
        app.ui_state.level.told = Some(next);
    }
    if go == Some(true) {
        open(app);
    }
}

// ------------------------------------------------------------------ taking the level

/// Two points spent, or a feat: an improvement that can be sent.
fn whole(a: &Advancement) -> bool {
    a.feat.is_some() || a.ability_increases.values().sum::<i32>() == 2
}

/// The character as the picks so far make it. Picks for a choice that is no
/// longer there (another feat was chosen) are dropped from `pick`.
fn preview(lib: &Library, old: &Character, pick: &mut LevelPick, free: bool) -> (Option<Character>, Option<String>) {
    let mut p = pick.clone();
    p.advancement = p.advancement.filter(whole);
    let wanted = std::mem::take(&mut p.choices);
    let expertise = std::mem::take(&mut p.expertise);
    let mut best = match levelup::apply(lib, old, &p, None, free) {
        Ok(c) => c,
        Err(e) => {
            let bare = LevelPick { class: p.class.clone(), ..Default::default() };
            return (levelup::apply(lib, old, &bare, None, free).ok(), Some(e));
        }
    };
    let mut why = None;
    for _ in 0..6 {
        let there = dnd_core::derive(&best, lib);
        let more: Vec<_> = wanted.iter().filter(|(k, _)| !p.choices.contains_key(*k) && there.features.iter().any(|f| f.picks > 0 && f.name == **k)).map(|(k, v)| (k.clone(), v.clone())).collect();
        if more.is_empty() || why.is_some() {
            break;
        }
        for (k, v) in more {
            p.choices.insert(k.clone(), v);
            match levelup::apply(lib, old, &p, None, free) {
                Ok(c) => best = c,
                Err(e) => {
                    p.choices.remove(&k);
                    why = Some(e);
                }
            }
        }
    }
    let trained = dnd_core::derive(&best, lib);
    p.expertise = expertise.into_iter().filter(|k| trained.skills.iter().any(|s| s.trained && s.key == *k)).collect();
    match levelup::apply(lib, old, &p, None, free) {
        Ok(c) => best = c,
        Err(e) => why = Some(e),
    }
    if why.is_none() {
        pick.choices = p.choices;
        pick.expertise = p.expertise;
    }
    (Some(best), why)
}

/// Tick or untick `id` among at most `max` picks (with one pick, another tap swaps it).
fn toggle(list: &mut Vec<String>, id: &str, max: usize) {
    if list.iter().any(|x| x == id) {
        list.retain(|x| x != id);
    } else if list.len() < max {
        list.push(id.to_string());
    } else if max == 1 {
        *list = vec![id.to_string()];
    }
}

pub fn show(app: &mut PlayerApp, ctx: &egui::Context) {
    let Some((_, level)) = next_level(app) else {
        app.screen = Screen::Sheet;
        return;
    };
    top_bar(app, ctx, &format!("Level up to {level}"));
    page(ctx, |ui| match (app.content_lib.take(), app.builder_lib.take()) {
        (Some(lib), Some(shown)) => {
            if let Some(old) = app.character.clone() {
                form(app, ui, &lib, &shown, &old, level);
            }
            app.content_lib = Some(lib);
            app.builder_lib = Some(shown);
        }
        (a, b) => {
            app.content_lib = a;
            app.builder_lib = b;
            ui.label(theme::muted("Fetching the rules from the DM…"));
        }
    });
}

/// One thing a feature offers: id, name, description, why it can't be taken.
type Offer = (String, String, String, Option<String>);

/// `lib` has everything (the character may use a book that is off),
/// `shown` only what this player has turned on: that is what is offered.
fn form(app: &mut PlayerApp, ui: &mut egui::Ui, lib: &Library, shown: &Library, old: &Character, level: u32) {
    let free = old.allow_rule_breaks || app.seat.as_ref().is_some_and(|s| s.allow_rule_breaks);
    let mut pick = app.ui_state.level.pick.clone();
    let was = dnd_core::derive(old, lib);
    let class_name = |id: &str| lib.classes.get(id).map(|c| c.name.clone()).unwrap_or_else(|| id.to_string());
    if pick.class.is_empty() {
        pick.class = old.classes.first().map(|c| c.class.clone()).unwrap_or_default();
    }

    // ---- which class the level goes to
    theme::section(ui, "Class");
    let mut list: Vec<(String, String)> = old.classes.iter().map(|c| (c.class.clone(), format!("{} {}", class_name(&c.class), c.level + 1))).collect();
    if old.classes.len() < 2 {
        let meets = |c: &dnd_core::Class| free || builder::multiclass_failure(c, &was.abilities).is_none();
        let mine = old.classes.iter().filter_map(|c| lib.classes.get(&c.class)).all(meets);
        list.extend(shown.classes.values().filter(|c| mine && !c.hidden && !old.classes.iter().any(|o| o.class == c.id) && meets(c)).map(|c| (c.id.clone(), format!("{} 1", c.name))));
    }
    if list.len() > old.classes.len() {
        ui.label(theme::muted("Stay with your class, or start a second one your scores allow.").small());
    }
    let mut class = pick.class.clone();
    if chips(ui, &mut class, &list) {
        pick = LevelPick { class, ..Default::default() };
    }
    let (new, mut why) = preview(lib, old, &mut pick, free);
    let (Some(new), Some(class)) = (new, lib.classes.get(&pick.class)) else {
        ui.colored_label(theme::BAD, why.unwrap_or_else(|| "this class isn't on this device".into()));
        app.ui_state.level.pick = pick;
        return;
    };
    let worked_out = pick.clone();
    let now = dnd_core::derive(&new, lib);
    let at = new.class_level(&class.id);

    // ---- what the level brings by itself
    let fresh: Vec<_> = now.features.iter().filter(|f| !was.features.iter().any(|o| o.name == f.name && o.source == f.source)).collect();
    if !fresh.is_empty() {
        theme::section(ui, "New at this level");
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            for f in fresh {
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!("• {}", f.name));
                    dnd_mapview::help::text(ui, &f.description);
                });
            }
        });
    }

    // ---- hit points
    theme::section_help(ui, "Hit points", "hit_points");
    let die = class.hit_die.max(1);
    let mut how = if pick.roll { "roll" } else { "average" }.to_string();
    if chips(ui, &mut how, &[("average".into(), format!("Average (+{})", now.hp_max - was.hp_max)), ("roll".into(), format!("Roll the d{die}"))]) {
        pick.roll = how == "roll";
    }
    if pick.roll {
        ui.label(theme::muted(format!("The DM's app rolls when you level up, so everyone can trust it. It never counts as less than {}.", builder::hit_die_average(die))).small());
    }

    // ---- subclass
    let subs = levelup::subclasses_due(lib, old, &pick);
    if !subs.is_empty() {
        theme::section_help(ui, if class.subclass_label.is_empty() { "Subclass" } else { &class.subclass_label }, "subclass");
        // a class from a book that is off brings its own subclasses
        let own = !shown.classes.contains_key(&class.id);
        let list: Vec<(String, String)> = subs.iter().filter(|s| own || shown.subclasses.contains_key(&s.id)).map(|s| (s.id.clone(), s.name.clone())).collect();
        let mut sub = pick.subclass.clone().unwrap_or_default();
        if chips(ui, &mut sub, &list) {
            pick.subclass = Some(sub.clone());
        }
        if let Some(s) = subs.iter().find(|s| s.id == sub) {
            ui.label(theme::muted(&s.description).small());
        }
    }

    improvement(app, ui, lib, shown, old, &was, &mut pick);

    // ---- a new class's own skills and tools
    let (skills, tools) = levelup::new_class_picks(lib, old, &pick);
    if skills.0 > 0 {
        theme::section(ui, &format!("Skills: choose {}", skills.0));
        ui.horizontal_wrapped(|ui| {
            for s in was.skills.iter().filter(|s| skills.1.contains(&s.key) && !s.proficient) {
                if theme::chip(ui, pick.skills.contains(&s.key), egui::RichText::new(&s.name).size(15.0)).clicked() {
                    toggle(&mut pick.skills, &s.key, skills.0);
                }
            }
        });
    }
    if !tools.is_empty() {
        theme::section(ui, "Tools");
        // filled in order: each slot once the one before it is
        for (i, slot) in tools.iter().enumerate().take(pick.tools.len() + 1) {
            let have = |t: &String| was.proficiencies.tools.contains(t) || old.tool_proficiencies.contains(t) || pick.tools.iter().enumerate().any(|(j, x)| j != i && x == t);
            let list: Vec<(String, String, Option<String>)> = slot.options.iter().filter(|t| !have(t)).map(|t| (t.clone(), t.clone(), None)).collect();
            let cur = pick.tools.get(i).cloned().unwrap_or_default();
            if let Some(t) = dropdown(ui, ("level_tool", i), &cur, &format!("Choose {}…", slot.label), &list, &|_| String::new()) {
                if i < pick.tools.len() {
                    pick.tools[i] = t;
                } else {
                    pick.tools.push(t);
                }
            }
        }
    }

    // ---- features that offer a pick: what was picked before stays
    // choices with nothing (more) this player could pick can't hold the level up
    let mut stuck: Vec<String> = Vec::new();
    for f in now.features.iter().filter(|f| f.picks > 0) {
        let before = old.choices.get(&f.name).map(|v| v.len()).unwrap_or(0);
        let room = (builder::pick_limit(&now.features, &new.choices, f).0 as usize).saturating_sub(before);
        if room == 0 {
            continue;
        }
        let mut mine = pick.choices.get(&f.name).cloned().unwrap_or_default();
        let options = offers(lib, shown, old, &new, &now, f, &mine, free);
        if options.iter().filter(|o| o.3.is_none()).count() < room {
            stuck.push(f.name.clone());
        }
        if options.is_empty() {
            continue;
        }
        choice(app, ui, f, &options, &mut mine, room);
        if mine.is_empty() {
            pick.choices.remove(&f.name);
        } else {
            pick.choices.insert(f.name.clone(), mine);
        }
    }

    // ---- expertise
    let more = (now.expertise_picks as usize).saturating_sub(old.expertise.len());
    if more > 0 {
        theme::section_help(ui, &format!("Expertise: choose {more}"), "expertise");
        ui.horizontal_wrapped(|ui| {
            for s in now.skills.iter().filter(|s| s.trained && !old.expertise.contains(&s.key)) {
                if theme::chip(ui, pick.expertise.contains(&s.key), egui::RichText::new(&s.name).size(15.0)).clicked() {
                    toggle(&mut pick.expertise, &s.key, more);
                }
            }
        });
    }

    // ---- done
    ui.add_space(14.0);
    if !now.spellcasting.is_empty() {
        ui.label(theme::muted("New spells: choose them on the Spells tab after you level up.").small());
    }
    ui.label(theme::muted(format!("{} {at} · once you level up, these picks are locked too.", class.name)).small());
    let mut open = levelup::still_open(lib, old, &new, &pick);
    open.retain(|o| !stuck.iter().any(|s| o.starts_with(&format!("{s} ("))));
    if pick.advancement.as_ref().is_some_and(|a| !whole(a)) {
        open.push("the second ability point".into());
    }
    if !open.is_empty() {
        ui.label(egui::RichText::new(format!("Still to choose: {}", open.join(", "))).color(theme::ORANGE));
        why = None;
    } else if let Some(w) = &why {
        ui.colored_label(theme::BAD, w);
    }
    // a tap this very frame isn't in what is shown yet
    let settled = pick == worked_out;
    let ready = open.is_empty() && why.is_none() && settled && app.online && !app.ui_state.level.sent;
    let wide = ui.available_width();
    if ui.add_enabled_ui(ready, |ui| ui.add_sized([wide, 52.0], theme::primary(&format!("⬆ Level up to {level}")))).inner.clicked() {
        app.ui_state.level.sent = true;
        app.act(Cmd::LevelUp(Box::new(pick.clone())));
    }
    if !app.online {
        ui.label(theme::muted("Connect to the DM to level up.").small());
    }
    ui.add_space(20.0);
    if !settled {
        ui.ctx().request_repaint();
    }
    app.ui_state.level.pick = pick;
}

/// An ability raised, or a feat, when the level brings one.
fn improvement(app: &PlayerApp, ui: &mut egui::Ui, lib: &Library, shown: &Library, old: &Character, was: &dnd_core::Sheet, pick: &mut LevelPick) {
    if !levelup::improvement_due(lib, old, pick) {
        return;
    }
    theme::section(ui, "Improvement");
    let mut adv = pick.advancement.clone().unwrap_or_default();
    let mut kind = if adv.feat.is_some() { "feat" } else { "abilities" }.to_string();
    let feats: Vec<&dnd_core::Feat> = shown.feats.values().filter(|f| !f.hidden && !builder::is_option_feat(f)).collect();
    if chips(ui, &mut kind, &[("abilities".into(), "Raise abilities".into()), ("feat".into(), "Take a feat".into())]) {
        adv = Advancement { feat: feats.first().filter(|_| kind == "feat").map(|f| f.id.clone()), ..Default::default() };
    }
    if let Some(id) = adv.feat.clone() {
        let env = dnd_core::requirements::env(old, was);
        let list: Vec<(String, String, Option<String>)> = feats.iter().map(|f| (f.id.clone(), f.name.clone(), dnd_core::requirements::feat_failure(&env, f))).collect();
        if let Some(t) = dropdown(ui, "level_feat", &id, "Choose a feat…", &list, &|id| setting(app, Kind::Feat, id)) {
            adv.feat = Some(t);
        }
        if let Some(f) = adv.feat.as_ref().and_then(|id| shown.feats.get(id)) {
            if !f.prerequisite.is_empty() {
                ui.label(theme::accent(format!("needs: {}", f.prerequisite)).small());
            }
            ui.label(theme::muted(&f.description).small());
        }
    } else {
        let spent: i32 = adv.ability_increases.values().sum();
        ui.label(theme::muted(format!("Raise one ability by 2, or two by 1. {spent} of 2 points used.")).small());
        ui.horizontal_wrapped(|ui| {
            for k in ABILITY_KEYS {
                let n = adv.ability_increases.get(k).copied().unwrap_or(0);
                let score = was.abilities.get(k).unwrap_or(10);
                let room = was.ability_max.get(k).copied().unwrap_or(dnd_core::sheet::ABILITY_MAX) - score - n;
                let text = format!("{} {}", k.to_uppercase(), score + n);
                if ui.add_enabled(n > 0 || (spent < 2 && room > 0), egui::Button::new(egui::RichText::new(text).size(15.0)).selected(n > 0).min_size(egui::vec2(72.0, 40.0))).clicked() {
                    // tap adds a point; with none left (or the score full) it takes them back
                    if spent < 2 && room > 0 {
                        adv.ability_increases.insert(k.to_string(), n + 1);
                    } else {
                        adv.ability_increases.remove(k);
                    }
                }
            }
        });
    }
    pick.advancement = (adv != Advancement::default()).then_some(adv);
}

/// What a feature has to offer that the character hasn't picked before.
#[allow(clippy::too_many_arguments)]
fn offers(lib: &Library, shown: &Library, old: &Character, new: &Character, now: &dnd_core::Sheet, f: &dnd_core::sheet::FeatureLine, mine: &[String], free: bool) -> Vec<Offer> {
    let earlier = |id: &String| old.choices.get(&f.name).is_some_and(|v| v.contains(id));
    if let Some(sc) = f.spell_choice.as_ref().filter(|_| f.options.is_empty()) {
        return builder::spell_choice_options(shown, sc)
            .into_iter()
            .filter(|s| !earlier(&s.id))
            .map(|s| {
                let have = !mine.contains(&s.id) && (now.spells_granted.contains(&s.id) || old.spells.known.contains(&s.id));
                (s.id.clone(), s.name.clone(), s.description.clone(), have.then(|| "You already have this spell".to_string()))
            })
            .collect();
    }
    let env = dnd_core::requirements::env(new, now);
    let all = builder::feature_options(shown, &f.options);
    let have = builder::already_have(lib, new, &f.name, &all);
    let blocked = builder::blocked_options(lib, &now.features, &new.choices, f);
    all.iter()
        .filter(|o| !earlier(&o.id))
        .map(|o| {
            let no = if have.contains(&o.id) && !mine.contains(&o.id) {
                Some("You already have this".to_string())
            } else if blocked.contains(&o.id) {
                Some("The other increase raises it already".into())
            } else {
                dnd_core::requirements::feat_failure(&env, o).filter(|_| !free)
            };
            (o.id.clone(), o.name.clone(), o.description.clone(), no)
        })
        .collect()
}

/// Pick `room` of a feature's options.
fn choice(app: &mut PlayerApp, ui: &mut egui::Ui, f: &dnd_core::sheet::FeatureLine, options: &[Offer], mine: &mut Vec<String>, room: usize) {
    theme::section(ui, &format!("{}: choose {room}", f.name));
    if !f.description.is_empty() {
        ui.label(theme::muted(&f.description).small());
    }
    if options.len() > 12 {
        // a long list: one drop-down per pick
        for i in 0..room.min(mine.len() + 1) {
            let list: Vec<(String, String, Option<String>)> = options.iter().filter(|o| mine.iter().position(|m| *m == o.0).is_none_or(|j| j == i)).map(|o| (o.0.clone(), o.1.clone(), o.3.clone())).collect();
            let cur = mine.get(i).cloned().unwrap_or_default();
            let kind = if f.options.is_empty() { Kind::Spell } else { Kind::Feat };
            if let Some(t) = dropdown(ui, ("level_choice", &f.name, i), &cur, "Choose…", &list, &|id| setting(app, kind, id)) {
                match list.iter().find(|o| o.0 == t).and_then(|o| o.2.clone()) {
                    Some(no) => app.set_status(no, true),
                    None if i < mine.len() => mine[i] = t,
                    None => mine.push(t),
                }
            }
        }
    } else {
        ui.horizontal_wrapped(|ui| {
            for (id, name, _, no) in options {
                let r = theme::chip(ui, mine.contains(id), egui::RichText::new(name).size(15.0));
                if no.is_some() {
                    theme::red_outline(ui, r.rect);
                }
                if r.clicked() {
                    match no {
                        Some(no) => app.set_status(no.clone(), true),
                        None => toggle(mine, id, room),
                    }
                }
            }
        });
    }
    for o in options.iter().filter(|o| mine.contains(&o.0)) {
        ui.label(theme::muted(format!("{}: {}", o.1, o.2)).small());
    }
}

fn setting(app: &PlayerApp, kind: Kind, id: &str) -> String {
    app.builder.as_ref().map(|o| o.setting(kind, id).to_string()).unwrap_or_default()
}

/// The DM's app answered: back to the sheet with the new level, or (refused)
/// stay and say why.
pub fn answered(app: &mut PlayerApp, ok: bool) {
    if std::mem::take(&mut app.ui_state.level.sent) && ok {
        app.ui_state.level.pick = LevelPick::default();
        app.screen = Screen::Sheet;
        app.tab = Tab::Stats;
    }
}
