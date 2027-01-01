//! The map as this player's character sees it. Drag your own token to walk
//! (the server checks the way is clear), tap a door next to you to open it,
//! drag anywhere else to look around, pinch or scroll to zoom.

use crate::app::PlayerApp;
use crate::client::Cmd;
use crate::theme;
use dnd_core::view::MapView;
use dnd_mapview::aim::Aiming;
use dnd_mapview::{Anim, Camera, DrawOpts};

#[derive(Default)]
pub struct MapUi {
    /// A spell being put on the map before it is cast.
    pub aiming: Option<Aiming>,
    /// The drag under way moves that spell, not the view.
    pub aim_drag: bool,
    /// Our spell that stays on the map, to be put where the next tap is.
    pub moving_spell: Option<u64>,
    pub cam: Camera,
    pub anim: Anim,
    /// Own token in hand: id and where it is held (top-left, in squares).
    pub held: Option<(String, (f32, f32))>,
    /// Map we last centred on our own token for (None = not yet).
    pub centred: Option<String>,
    pub last_walk: String,
    /// The creature we called that a tap walks, out of a fight.
    pub leads: Option<String>,
    /// Squares our character can still walk to this turn, and what they
    /// were worked out for.
    pub reach_cells: Vec<(i32, i32)>,
    pub reach_key: String,
    /// The map's picture: the one asked for, its bytes as they came, then
    /// ready to draw (by its name).
    pub picture_asked: String,
    pub picture_bytes: Option<(String, Vec<u8>)>,
    pub picture: Option<(String, egui::TextureHandle)>,
}

/// Squares the token can walk to with `feet` of movement, going round
/// walls, rock and closed doors (worked out from what the player may see).
fn reachable(view: &MapView, me: &dnd_core::view::TokenView, feet: u32) -> Vec<(i32, i32)> {
    use dnd_core::grid::Pos;
    use dnd_core::model::tile;
    let n = (feet / view.feet_per_square.max(1)) as i32;
    if n <= 0 {
        return Vec::new();
    }
    let mut m = dnd_core::model::MapState::new("", view.width, view.height);
    m.cells = view.cells.clone();
    m.walls = view.walls.clone();
    m.feet_per_square = view.feet_per_square;
    // webs, mud and thorns slow them
    let walk = dnd_core::vision::Walk { slow: view.slow.iter().copied().collect(), blocked: view.blocked.iter().copied().collect(), crowded: view.crowded.iter().copied().collect(), rule: view.distance_rule };
    let mine = |x: i32, y: i32| dnd_core::grid::footprint(Pos::new(x, y), me.size.max(1));
    let mut out = Vec::new();
    for y in me.y - n..=me.y + n {
        for x in me.x - n..=me.x + n {
            if (x, y) == (me.x, me.y) || view.seen_at(x, y) == 0 || matches!(view.tile(x, y), tile::ROCK | tile::UNKNOWN) {
                continue;
            }
            // no stopping in another creature's space
            let here = mine(x, y);
            if view.tokens.iter().any(|t| t.id != me.id && !t.down && dnd_core::grid::footprint(Pos::new(t.x, t.y), t.size.max(1)).iter().any(|p| here.contains(p))) {
                continue;
            }
            if dnd_core::vision::find_path_walk(&m, Pos::new(me.x, me.y), Pos::new(x, y), me.size.max(1), n as u32, &walk).is_some() {
                out.push((x, y));
            }
        }
    }
    out
}

fn turn_strip(app: &PlayerApp, ui: &mut egui::Ui) {
    let Some(enc) = &app.encounter else { return };
    if enc.combatants.is_empty() {
        return;
    }
    egui::ScrollArea::horizontal().id_salt("turns").show(ui, |ui| {
        ui.horizontal(|ui| {
            if enc.active {
                ui.label(theme::accent(format!("Round {}", enc.round)));
            }
            for c in &enc.combatants {
                let mut text = egui::RichText::new(if enc.active { format!("{} {}", c.initiative, c.name) } else { c.name.clone() }).small();
                text = if c.is_current { text.color(egui::Color32::BLACK).strong() } else { text.color(if c.is_pc { theme::PC_BLUE } else { theme::TEXT }) };
                let frame = egui::Frame::new().fill(if c.is_current { theme::ORANGE } else { theme::CARD }).corner_radius(theme::R_CTRL).inner_margin(egui::Margin::symmetric(8, 4));
                frame.show(ui, |ui| {
                    ui.label(text);
                    if let (Some(hp), Some(max)) = (c.hp, c.hp_max) {
                        ui.label(egui::RichText::new(format!("{hp}/{max}")).small().color(if c.is_current { egui::Color32::BLACK } else { theme::MUTED }));
                    }
                });
            }
        });
    });
}

/// The pictures of the spells going off, from this app's own spell list (so
/// a book that isn't turned on shows none of its art).
fn spell_pictures(app: &mut PlayerApp, ctx: &egui::Context) -> std::collections::HashMap<String, Option<dnd_mapview::spells::Picture>> {
    let mut out = std::collections::HashMap::new();
    for id in app.map_ui.anim.spell_pictures_wanted() {
        let known = app.builder_lib.as_ref().and_then(|l| l.spells.get(&id)).is_some_and(|s| !s.picture.is_empty() && !s.hidden);
        if !known {
            out.insert(id, None);
            continue;
        }
        let ask = Cmd::EntryPicture { kind: "spells".into(), id: id.clone(), entry: None };
        if let Some(tex) = crate::ui::sheet::picture(app, ctx, &crate::client::picture_key("spells", &id, None), || ask) {
            out.insert(id, Some((tex.id(), tex.size_vec2())));
        }
    }
    out
}

/// The spell a sidekick is aiming, when it isn't an action of a creature's.
fn spell_of(deed: &str) -> Option<&str> {
    deed.strip_prefix(crate::ui::calls::CAST)
}

/// Under the map while a spell is being aimed: who it catches, and Cast.
fn aim_bar(app: &mut PlayerApp, ui: &mut egui::Ui, view: &MapView, spell: &dnd_core::Spell, mut aiming: Aiming) {
    use dnd_core::spellfx;
    let ways = spellfx::ways(spell);
    let spell = &aiming.cast(spell);
    let sculpts = spell.school.eq_ignore_ascii_case("evocation") && app.sheet.as_ref().is_some_and(|s| s.features.iter().any(|f| f.name == "Sculpt Spells"));
    let picks = sculpts || spellfx::picks_targets(spell);
    // Sculpt Spells spares 1 + the spell's level
    let sculpt_most = sculpts.then_some(1 + spell.level as usize);
    let far = aiming.out_of_reach(view, spell, app.sheet.as_ref().map(|s| s.spell_range_pct).unwrap_or(100));
    let caught = if spellfx::touches_creatures(spell) { aiming.caught(view, spell) } else { Vec::new() };
    let targets = aiming.targets(view, spell);
    let (mut cast, mut cancel) = (false, false);
    ui.horizontal(|ui| {
        ui.spacing_mut().button_padding = egui::vec2(12.0, 8.0);
        let feature = dnd_core::feature_effects::feature_of(&spell.id).is_some() || spell.id.starts_with(dnd_core::item_magic::PREFIX) || app.deed_aim.as_ref().is_some_and(|d| spell_of(&d.1).is_none());
        if ui.add_enabled(!aiming.sent, theme::primary(if feature { "Use" } else { "Cast" })).clicked() {
            cast = true;
        }
        if ui.button("Cancel").clicked() {
            cancel = true;
        }
        if spellfx::turns(spell) && !spellfx::starts_at_caster(spell) {
            if ui.button("⟲").on_hover_text("Turn it left").clicked() {
                aiming.turn(-15.0);
            }
            if ui.button("⟳").on_hover_text("Turn it right").clicked() {
                aiming.turn(15.0);
            }
        }
        for (i, (name, _)) in ways.iter().enumerate() {
            if ui.selectable_label(aiming.aim.way as usize == i, name).clicked() {
                aiming.aim.way = i as u8;
            }
        }
        ui.label(theme::accent(&spell.name));
    });
    let how = if spellfx::starts_at_caster(spell) && !spellfx::turns(spell) {
        "It spreads from you."
    } else if spellfx::starts_at_caster(spell) {
        "Tap the map, or drag the orange squares, to turn it."
    } else {
        "Tap the map, or drag the orange squares, to move it."
    };
    egui::ScrollArea::horizontal().id_salt("caught").show(ui, |ui| {
        ui.horizontal(|ui| {
            if let Some(far) = &far {
                ui.label(egui::RichText::new(format!("Too far: {far}")).color(theme::BAD).small());
            }
            if caught.is_empty() {
                let none = if spellfx::touches_creatures(spell) { "Nobody you can see is in it. " } else { "" };
                ui.label(theme::muted(format!("{none}{how}")).small());
                return;
            }
            ui.label(theme::muted("Catches").small());
            for (id, name) in &caught {
                if picks {
                    // the caster says who it spares
                    let mut on = targets.contains(id);
                    let full = sculpt_most.is_some_and(|m| aiming.spared.len() >= m);
                    if ui.add_enabled(!on || !full, egui::Checkbox::new(&mut on, name)).on_disabled_hover_text("Sculpt Spells spares no more").changed() {
                        if on {
                            aiming.spared.retain(|s| s != id);
                        } else {
                            aiming.spared.push(id.clone());
                        }
                    }
                } else {
                    ui.label(egui::RichText::new(name).strong());
                }
            }
            ui.label(theme::muted(how).small());
        });
    });
    if let Some(m) = sculpt_most.filter(|_| !caught.is_empty()) {
        ui.label(theme::muted(format!("Sculpt Spells: untick up to {m} to spare them")).small());
    }
    if let Some(s) = app.sheet.clone().filter(|_| app.deed_aim.is_none() && dnd_core::feature_effects::feature_of(&spell.id).is_none() && !spell.id.starts_with(dnd_core::item_magic::PREFIX)) {
        crate::ui::spells::metamagic_row(app, ui, &s, spell, Some(&caught));
    }
    if cast {
        let targets = aiming.targets(view, spell);
        let cmd = if let Some((id, deed, index)) = app.deed_aim.clone() {
            Cmd::Companion(Box::new(dnd_core::companions::CompanionReq { id, action: if spell_of(&deed).is_some() { "cast" } else { "act" }.into(), deed: spell_of(&deed).map(String::from).unwrap_or(deed), index, targets, mode: app.mode, aim: Some(aiming.aim), ..Default::default() }))
        } else {
            let opts = crate::ui::spells::take_opts(app, &spell.id);
            Cmd::Cast { spell: spell.id.clone(), slot: aiming.slot, targets, mode: app.mode, aim: Some(aiming.aim), item: app.cast_item.clone(), opts }
        };
        aiming.sent = app.online;
        app.act(cmd);
    }
    app.map_ui.aiming = (!cancel).then_some(aiming);
    if cancel {
        app.deed_aim = None;
    }
}

/// The spell we concentrate on, when it isn't one that is on the map.
fn held_elsewhere(view: &MapView) -> Option<&str> {
    view.concentrating.as_deref().filter(|s| s.is_empty() || !view.lasting.iter().any(|l| l.mine && l.name == *s))
}

/// The spells that stay on the map: which, and to move or end our own; and
/// whatever else we concentrate on.
fn lasting_bar(app: &mut PlayerApp, ui: &mut egui::Ui, view: &MapView) {
    let mut todo: Option<Cmd> = None;
    egui::ScrollArea::horizontal().id_salt("lasting").show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().button_padding = egui::vec2(10.0, 8.0);
            for (i, l) in view.lasting.iter().enumerate() {
                if i > 0 {
                    ui.separator();
                }
                // one from a book that isn't turned on here goes without its name
                let known = !l.name.is_empty() && (l.mine || app.builder_lib.as_ref().is_some_and(|b| b.spells.contains_key(&l.spell)));
                ui.label(egui::RichText::new(if known { l.name.as_str() } else { "A spell" }).small().strong());
                if let Some(n) = l.rounds_left {
                    ui.label(theme::muted(dnd_core::spellfx::time_left(n)).small());
                }
                if l.mine && l.moves {
                    let moving = app.map_ui.moving_spell == Some(l.id);
                    if ui.button(if moving { "Tap the map" } else { "Move" }).clicked() {
                        app.map_ui.moving_spell = (!moving).then_some(l.id);
                    }
                }
                if l.mine && ui.button("End").clicked() {
                    todo = Some(Cmd::Do { action: "end_spell".into(), arg: l.id.to_string() });
                }
                // someone else's: Dispel Magic, with a slot
                if !l.mine && !app.tactics.dispel.is_empty() {
                    let slots = app.tactics.dispel.clone();
                    ui.menu_button("Dispel", |ui| {
                        for slot in slots {
                            if ui.button(format!("Level {slot} slot")).clicked() {
                                todo = Some(Cmd::Do { action: "dispel_area".into(), arg: format!("{},{slot}", l.id) });
                                ui.close_menu();
                            }
                        }
                    })
                    .response
                    .on_hover_text("Dispel Magic, your action: a slot as high as the one it was cast with ends it. A lower one takes a spellcasting ability check against DC 10 + that level");
                }
            }
            // one that isn't on the map, like bless
            if let Some(spell) = held_elsewhere(view) {
                if !view.lasting.is_empty() {
                    ui.separator();
                }
                ui.label(egui::RichText::new(if spell.is_empty() { "Concentrating" } else { spell }).small().strong());
                if ui.button("Drop concentration").clicked() {
                    todo = Some(Cmd::Do { action: "drop_concentration".into(), arg: String::new() });
                }
            }
        });
    });
    if let Some(cmd) = todo {
        app.act(cmd);
    }
}

pub fn show(app: &mut PlayerApp, ui: &mut egui::Ui) {
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
    turn_strip(app, ui);
    let Some(view) = app.map.clone() else {
        ui.add_space(30.0);
        ui.vertical_centered(|ui| ui.label(theme::muted("No map yet. It appears here when the DM puts one on the table.")));
        return;
    };
    let view: MapView = view;
    let my_turn = app.my_turn();
    app.targets.retain(|t| view.tokens.iter().any(|k| &k.id == t));
    let target = app.targets.first().cloned();
    // token pictures, asked of the server once each, ready when they come
    let mut token_pictures = std::collections::HashMap::new();
    for key in view.tokens.iter().map(|t| t.picture.clone()).filter(|k| !k.is_empty()) {
        if token_pictures.contains_key(&key) {
            continue;
        }
        let ask = key.clone();
        if let Some(tex) = crate::ui::sheet::picture(app, ui.ctx(), &format!("{}{key}", crate::client::TOKEN_PREFIX), || crate::client::Cmd::TokenPicture(ask)) {
            token_pictures.insert(key, tex.id());
        }
    }
    // and painted models, as pictures facing every way
    let mut token_models = std::collections::HashMap::new();
    for key in view.tokens.iter().map(|t| t.model.clone()).filter(|k| !k.is_empty()) {
        if token_models.contains_key(&key) {
            continue;
        }
        let ask = key.clone();
        if let Some(tex) = crate::ui::sheet::picture(app, ui.ctx(), &format!("{}{key}", crate::client::MODEL_PREFIX), || crate::client::Cmd::ModelPictures(ask)) {
            token_models.insert(key, tex.id());
        }
    }
    app.map_ui.anim.no_spells = !app.config.spell_animations;
    let spell_pictures = spell_pictures(app, ui.ctx());
    // a spell being aimed, while its caster is on the map
    let mut aiming = app.map_ui.aiming.take().filter(|a| view.tokens.iter().any(|t| t.id == a.by));
    let aim_spell = aiming.as_ref().and_then(|a| app.spell_named(&a.spell));
    if aim_spell.is_none() {
        aiming = None;
    }
    let range_pct = app.sheet.as_ref().map(|s| s.spell_range_pct).unwrap_or(100);
    // room under the map for the Metamagic row (and who Careful Spell shields), and Sculpt Spells' line
    let aim_extra = match (&aim_spell, app.sheet.as_ref()) {
        (Some(sp), Some(s)) => {
            let meta = dnd_core::class_options::known_metamagic(s).iter().any(|k| dnd_core::class_options::metamagic_refusal(k, sp).is_none());
            let picked = app.cast_opts.0 == sp.id && app.cast_opts.1.metamagic.iter().any(|k| k == "careful" || k == "heightened" || k == "empowered");
            let sculpt = sp.school.eq_ignore_ascii_case("evocation") && s.features.iter().any(|f| f.name == "Sculpt Spells");
            (if meta { 52.0 } else { 0.0 }) + (if picked { 36.0 } else { 0.0 }) + (if sculpt { 22.0 } else { 0.0 })
        }
        _ => 0.0,
    };
    // a creature we called: on its turn it acts, and out of a fight a tap on it leads it
    let beast = crate::ui::calls::on_turn(app);
    let spotting = app.calls.as_ref().is_some_and(|c| c.spot);
    let mut spot_at: Option<(i32, i32)> = None;
    let st = &mut app.map_ui;
    st.leads = match &beast {
        Some(b) => Some(b.id.clone()),
        None => st.leads.take().filter(|id| !view.encounter_active && view.tokens.iter().any(|t| t.runs && t.id == *id)),
    };
    let bar = aiming.is_none() && (!view.lasting.is_empty() || held_elsewhere(&view).is_some());
    let hint_h = if aiming.is_some() { 104.0 + aim_extra } else if spotting { 48.0 } else if beast.is_some() { 160.0 } else if my_turn || target.is_some() { 48.0 } else { 22.0 } + if bar { 60.0 } else { 0.0 };
    st.moving_spell = st.moving_spell.filter(|id| bar && view.lasting.iter().any(|l| l.id == *id && l.moves));
    let mut put: Option<Cmd> = None;
    let size = egui::vec2(ui.available_width(), (ui.available_height() - hint_h).max(120.0));
    let (resp, painter) = ui.allocate_painter(size, egui::Sense::click_and_drag());
    let rect = resp.rect;
    let time = ui.input(|i| i.time);
    let me = view.tokens.iter().find(|t| t.kind == "pc" && (t.mine || app.config.character_id == t.id)).or_else(|| view.tokens.iter().find(|t| t.mine));
    let me_pos = me.map(|t| (t.x as f32 + t.size as f32 / 2.0, t.y as f32 + t.size as f32 / 2.0));

    // first look at a map: stand the camera on our own token
    let map_key = format!("{}|{}|{}x{}", view.id, view.name, view.width, view.height);
    if st.centred.as_deref() != Some(map_key.as_str()) && rect.width() > 10.0 {
        st.cam.fit(rect, view.width, view.height);
        if let Some((x, y)) = me_pos {
            st.cam.center = egui::vec2(x, y);
            st.cam.zoom = st.cam.zoom.max((rect.width() / 14.0).clamp(24.0, 64.0));
        }
        // wait for our own token before settling, so we start standing on it
        if me_pos.is_some() || view.tokens.is_empty() {
            st.centred = Some(map_key);
        }
    }
    st.cam.zoom_input(ui, &resp);
    let cam = st.cam;
    let pointer = resp.interact_pointer_pos();
    let at = pointer.map(|p| cam.to_map(rect, p));
    let two_fingers = ui.input(|i| i.multi_touch().is_some());

    if let (Some(a), Some(sp)) = (&mut aiming, &aim_spell) {
        // pointing puts the spell there; dragging its squares moves it along
        if resp.drag_started() && !two_fingers {
            let from = ui.input(|i| i.pointer.press_origin()).map(|p| cam.to_cell(rect, p));
            st.aim_drag = from.is_some_and(|(x, y)| a.placed(&view, sp).is_some_and(|p| p.cells.contains(&dnd_core::grid::Pos::new(x, y))));
        }
        if let Some((fx, fy)) = at.filter(|_| !two_fingers && (resp.clicked() || (resp.dragged() && st.aim_drag))) {
            a.point(&view, fx, fy);
        } else if resp.dragged() && !two_fingers {
            st.cam.pan(resp.drag_delta());
        }
    } else if resp.drag_started() && !two_fingers {
        if let Some((fx, fy)) = at {
            let hit = view.tokens.iter().find(|t| (t.mine || t.runs) && fx >= t.x as f32 && fy >= t.y as f32 && fx < (t.x + t.size as i32) as f32 && fy < (t.y + t.size as i32) as f32);
            st.held = hit.map(|t| (t.id.clone(), (t.x as f32, t.y as f32)));
        }
    }
    if aiming.is_none() && resp.dragged() && !two_fingers {
        match (&mut st.held, at) {
            (Some((id, held)), Some((fx, fy))) => {
                let side = view.tokens.iter().find(|t| &t.id == id).map(|t| t.size).unwrap_or(1) as f32;
                *held = (fx - side / 2.0, fy - side / 2.0);
            }
            _ => st.cam.pan(resp.drag_delta()),
        }
    }
    if resp.drag_stopped() {
        if let Some((id, held)) = st.held.take() {
            let (x, y) = (held.0.round() as i32, held.1.round() as i32);
            if view.tokens.iter().any(|t| t.id == id && (t.x, t.y) != (x, y)) {
                let token = if view.tokens.iter().any(|t| t.id == id && t.runs) { id } else { String::new() };
                let _ = app.client.tx.send(Cmd::MapMove { x, y, token });
            }
        }
    }
    if let (Some((fx, fy)), true) = (at, spotting && resp.clicked()) {
        spot_at = Some((fx.floor() as i32, fy.floor() as i32));
    } else if let (Some(id), true, Some((fx, fy))) = (st.moving_spell, resp.clicked(), at) {
        st.moving_spell = None;
        put = Some(Cmd::Do { action: "move_spell".into(), arg: format!("{id},{fx:.2},{fy:.2}") });
    } else if aiming.is_none() && resp.clicked() {
        if let Some((fx, fy)) = at {
            let door = view.walls.iter().any(|w| w.is_door() && dnd_core::model::point_seg_distance((fx, fy), (w.x1, w.y1), (w.x2, w.y2)) < 0.45);
            let token = view.tokens.iter().find(|t| !t.mine && fx >= t.x as f32 && fy >= t.y as f32 && fx < (t.x + t.size as i32) as f32 && fy < (t.y + t.size as i32) as f32);
            let lead = st.leads.clone();
            if let Some(t) = token.filter(|t| t.runs && !view.encounter_active) {
                // out of a fight: tap one of ours, then where it goes
                st.leads = if lead.as_deref() == Some(&t.id) { None } else { Some(t.id.clone()) };
            } else if let Some(t) = token {
                // tap a creature (or a friend) to aim at it; tap again to let go
                if app.targets.first() == Some(&t.id) {
                    app.targets.clear();
                } else {
                    app.targets = vec![t.id.clone()];
                }
            } else if door {
                let _ = app.client.tx.send(Cmd::MapDoor { x: fx, y: fy });
            } else if let Some(t) = view.tokens.iter().find(|t| t.runs && lead.as_deref() == Some(&t.id)).or(me.filter(|t| t.mine)) {
                // tap a square to walk there
                let (x, y) = (fx.floor() as i32, fy.floor() as i32);
                if (t.x, t.y) != (x, y) && view.seen_at(x, y) > 0 && view.tile(x, y) != dnd_core::model::tile::ROCK {
                    let token = if t.runs { t.id.clone() } else { String::new() };
                    let _ = app.client.tx.send(Cmd::MapMove { x, y, token });
                }
            }
        }
    }

    // in a fight, on our turn: tint the squares we can still walk to
    let walker = match &beast {
        Some(b) => view.tokens.iter().find(|t| t.id == b.id).zip(b.move_left),
        None => me.filter(|t| t.mine).zip(view.move_left),
    };
    let key = format!("{:?}|{:?}|{}|{}", view.slow, walker.map(|(t, left)| (t.id.as_str(), t.x, t.y, left)), view.walls.iter().filter(|w| w.open).count(), view.tokens.len());
    if st.reach_key != key {
        st.reach_cells = walker.map(|(t, left)| reachable(&view, t, left)).unwrap_or_default();
        st.reach_key = key;
    }
    let leads = st.leads.clone();
    let held = st.held.as_ref().map(|(id, at)| (id.as_str(), *at));
    if let Some((name, bytes)) = st.picture_bytes.take() {
        if let Ok(img) = image::load_from_memory(&bytes) {
            let rgba = img.to_rgba8();
            let size = [rgba.width() as usize, rgba.height() as usize];
            let tex = ui.ctx().load_texture(format!("map-{name}"), egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()), egui::TextureOptions::LINEAR);
            st.picture = Some((name, tex));
        }
    }
    let picture = st.picture.as_ref().filter(|(name, _)| !view.picture.is_empty() && *name == view.picture).map(|(_, t)| t.id());
    let opts = DrawOpts { grid: view.grid, selected: target.as_deref().or(leads.as_deref()), held, highlight: &st.reach_cells, highlight_color: Some(egui::Color32::from_rgba_unmultiplied(255, 150, 20, 16)), solid_fog: true, picture, token_pictures: Some(&token_pictures), token_models: Some(&token_models), spell_pictures: Some(&spell_pictures) };
    dnd_mapview::draw(&painter, rect, &cam, &view, &mut st.anim, time, &opts);
    if let (Some(a), Some(sp)) = (&mut aiming, &aim_spell) {
        let ok = a.out_of_reach(&view, sp, range_pct).is_none();
        a.draw(&painter, rect, &cam, &view, sp, ok);
    }

    // "find me" button, top right of the map
    let b = egui::Rect::from_min_size(rect.right_top() + egui::vec2(-46.0, 8.0), egui::vec2(38.0, 38.0));
    // a child ui, so the button does not move where the next widgets go
    let mut over = ui.new_child(egui::UiBuilder::new().max_rect(b));
    let find = over.add_sized(b.size(), egui::Button::new(egui::RichText::new("◎").size(20.0)).fill(theme::CARD)).on_hover_text("Centre on my character");
    if find.clicked() {
        if let Some((x, y)) = me_pos {
            st.cam.center = egui::vec2(x, y);
        } else {
            st.cam.fit(rect, view.width, view.height);
        }
    }

    if let (Some(a), Some(sp)) = (aiming, aim_spell) {
        aim_bar(app, ui, &view, &sp, a);
        return;
    }
    if let Some(cmd) = put {
        app.act(cmd);
    }
    if spotting {
        match spot_at {
            Some(at) => crate::ui::calls::send(app, Some(at)),
            None => crate::ui::calls::spot_bar(app, ui),
        }
        return;
    }
    if bar {
        lasting_bar(app, ui, &view);
    }

    if let Some(b) = &beast {
        crate::ui::calls::turn_bar(app, ui, b);
        return;
    }
    let can_walk = me.map(|t| t.mine).unwrap_or(false);
    let hint = if let Some(t) = view.tokens.iter().find(|t| t.runs && leads.as_deref() == Some(&t.id)) {
        format!("Tap where {} goes; tap it again to walk yourself.", t.name)
    } else if me.is_none() {
        "You are not on the map yet.".to_string()
    } else if !app.map_ui.last_walk.is_empty() {
        app.map_ui.last_walk.clone()
    } else if can_walk {
        "Drag your character or tap a square to walk. Tap a door to open it, a creature to aim at it.".to_string()
    } else if view.encounter_active {
        "Wait for your turn to move.".to_string()
    } else {
        "The DM moves the tokens.".to_string()
    };
    if my_turn || target.is_some() {
        // the action bar: what you can do to the creature you tapped
        let attacks: Vec<(usize, String, dnd_core::range::Reach)> = app.sheet.as_ref().map(|s| s.attacks.iter().enumerate().map(|(i, a)| (i, a.name.clone(), a.reach)).collect()).unwrap_or_default();
        let dist = me.and_then(|m| target.as_ref().and_then(|t| view.distance_ft(&m.id, t)));
        let target_name = target.as_ref().and_then(|t| view.tokens.iter().find(|k| &k.id == t)).map(|t| t.name.clone());
        let mut todo: Option<Cmd> = None;
        let mut clear = false;
        egui::ScrollArea::horizontal().id_salt("actions").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().button_padding = egui::vec2(10.0, 8.0);
                if my_turn && ui.add(theme::primary("End turn")).clicked() {
                    todo = Some(Cmd::Do { action: "end_turn".into(), arg: String::new() });
                }
                if my_turn {
                    if let Some(left) = view.move_left {
                        ui.label(theme::muted(format!("{left} ft to move")).small());
                        for (action, label, tip) in [("dash", "Dash", "Use your action to move twice as far this turn"), ("dodge", "Dodge", "Use your action: attacks against you have disadvantage until your next turn"), ("disengage", "Disengage", "Use your action: moving away provokes no opportunity attacks this turn")] {
                            if ui.add_enabled(!(action == "disengage" && app.tactics.disengaged), egui::Button::new(label)).on_hover_text(tip).clicked() {
                                todo = Some(Cmd::Do { action: action.into(), arg: String::new() });
                            }
                        }
                    }
                }
                if let (Some(t), Some(name)) = (&target, &target_name) {
                    ui.label(theme::accent(match dist {
                        Some(d) => format!("◎ {name} · {d} ft"),
                        None => format!("◎ {name}"),
                    }));
                    for (i, a, reach) in &attacks {
                        // an attack with no numbers (an old cached sheet) is left to the DM's machine
                        let ok = *reach == dnd_core::range::Reach::default() || dist.map(|d| reach.judge(d).is_some()).unwrap_or(true);
                        let long = dist.map(|d| reach.judge(d) == Some(dnd_core::range::InRange::Long)).unwrap_or(false);
                        let label = if long { format!("⚔ {a} (far)") } else { format!("⚔ {a}") };
                        if ui.add_enabled(ok, egui::Button::new(label)).on_disabled_hover_text(format!("Out of range: reaches {}", reach.describe())).clicked() {
                            todo = Some(Cmd::Attack { attack: *i, target: t.clone(), mode: app.mode, opts: crate::ui::sheet::with_strike(ui.ctx(), app.attack_opts, a, true) });
                            app.attack_opts.smite = 0;
                            app.attack_opts.reckless = false;
                            app.attack_opts.stun = false;
                            app.attack_opts.inspire = false;
                            app.attack_opts.open_hand = dnd_core::play::OpenHand::No;
                            app.attack_opts.riders_spent();
                        }
                    }
                    if app.sheet.as_ref().map(|s| !s.spellcasting.is_empty() || !s.spells_granted.is_empty()).unwrap_or(false) && ui.button("✨ Spell").clicked() {
                        app.tab = crate::app::Tab::Spells;
                    }
                    if ui.button("✖").clicked() {
                        clear = true;
                    }
                } else if my_turn {
                    ui.label(theme::muted("Your turn. Tap a creature to aim at it.").small());
                }
            });
        });
        if clear {
            app.targets.clear();
        }
        if let Some(cmd) = todo {
            app.act(cmd);
        }
    } else {
        ui.label(theme::muted(format!("{} · {}", view.name, hint)).small());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dnd_core::model::Area;
    use dnd_core::view::TokenView;

    /// Cast on a spell with an area, tap the map to move it, untick a friend,
    /// cancel: all by tapping, the way a player does it.
    #[test]
    fn a_spell_is_aimed_by_tapping() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let dir = std::env::temp_dir().join(format!("dnd-player-aim-{}", std::process::id()));
        let mut app = PlayerApp::with_context(&ctx, dir.clone());
        let tok = |id: &str, x: i32, kind: &str| TokenView { id: id.into(), name: id.into(), x, y: 5, size: 1, kind: kind.into(), mine: id == "me", ..Default::default() };
        let view = MapView { id: "m".into(), width: 30, height: 12, feet_per_square: 5, cells: vec![".".repeat(30); 12], seen: vec!["2".repeat(30); 12], light: vec!["2".repeat(30); 12], tokens: vec![tok("me", 2, "pc"), tok("pal", 9, "pc"), tok("rat", 12, "creature")], ..Default::default() };
        let spell = dnd_core::Spell { id: "hush".into(), name: "Hush".into(), range: "60 feet".into(), save: "wis".into(), description: "Creatures of your choice fall silent.".into(), area: Some(Area { shape: "sphere".into(), size: 5, width: None }), ..Default::default() };
        let mut lib = dnd_core::Library::default();
        lib.spells.insert("hush".into(), spell.clone());
        app.builder_lib = Some(lib);
        app.online = false;
        app.map_ui.aiming = Some(Aiming::new(&spell, 1, "me", &view, None));
        app.map = Some(view.clone());
        let mut time = 0.0;
        let mut draw = |app: &mut PlayerApp, events: Vec<egui::Event>| {
            time += 0.1;
            let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(420.0, 700.0))), time: Some(time), events, ..Default::default() };
            let out = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| show(app, ui));
            });
            let nodes = out.platform_output.accesskit_update.map(|u| u.nodes).unwrap_or_default();
            nodes.iter().filter_map(|(_, n)| n.label().map(str::to_string).zip(n.bounds()).map(|(l, b)| (l, egui::pos2(((b.x0 + b.x1) / 2.0) as f32, ((b.y0 + b.y1) / 2.0) as f32)))).collect::<Vec<_>>()
        };
        draw(&mut app, vec![]);
        draw(&mut app, vec![]);
        let aimed = |app: &PlayerApp| app.map_ui.aiming.as_ref().map(|a| (a.aim.x, a.aim.y));
        assert_eq!(aimed(&app), Some((13, 6)), "it starts on the nearest foe (a corner of its square)");
        let at = |shown: &[(String, egui::Pos2)], l: &str| shown.iter().find(|(n, _)| n == l).unwrap_or_else(|| panic!("no {l}: {shown:?}")).1;
        let mut tap = |app: &mut PlayerApp, p: egui::Pos2| {
            let b = |pressed| egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
            draw(app, vec![egui::Event::PointerMoved(p), b(true)]);
            draw(app, vec![b(false)]);
            draw(app, vec![])
        };
        let shown = tap(&mut app, egui::pos2(300.0, 250.0));
        let moved = aimed(&app).unwrap();
        assert_ne!(moved, (13, 6), "a tap moves it");
        assert!(at(&shown, "Cast").y > 500.0);
        // on the friend: it is caught, and can be let off
        app.map_ui.aiming.as_mut().unwrap().point(&view, 9.5, 5.5);
        let shown = tap(&mut app, egui::pos2(400.0, 692.0));
        let pal = at(&shown, "pal");
        tap(&mut app, pal);
        assert!(app.map_ui.aiming.as_mut().unwrap().targets(&view, &spell).is_empty());
        let shown = tap(&mut app, egui::pos2(400.0, 692.0));
        tap(&mut app, at(&shown, "Cancel"));
        assert!(app.map_ui.aiming.is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
