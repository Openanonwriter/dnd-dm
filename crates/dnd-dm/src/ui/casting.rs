//! "Cast a spell" on the Map screen: the selected token casts. A creature
//! offers the spells of its stat block (and any other by searching), a player
//! character its own, with its slots. A spell with an area is put on the map,
//! any other at the tokens clicked.

use crate::ui::theme;
use dnd_core::creature_actions::{brief, plain, Deed, Way};
use dnd_core::model::*;
use dnd_core::play::{self, RollMode};
use dnd_core::spellfx;
use dnd_core::view::MapView;
use dnd_core::World;
use dnd_mapview::aim::Aiming;
use eframe::egui;

/// A spell the DM is about to cast for a token.
#[derive(Debug, Clone, Default)]
pub struct Casting {
    /// The caster's token.
    pub by: String,
    pub search: String,
    pub spell: String,
    pub slot: u32,
    pub dc: i32,
    pub attack: i32,
    pub mode: RollMode,
    /// The spells the caster has, by id.
    own: Vec<String>,
    /// It is put on the map (a spell with an area, its caster standing there).
    pub aiming: Option<Aiming>,
    /// Who it is cast at, for a spell without an area.
    pub targets: Vec<String>,
    /// A creature's action instead of a spell (what it counts as, by id, and
    /// how it is done).
    pub act: Option<(String, Way)>,
    /// Targets are ticked in a list, not clicked on the map.
    pub from_list: bool,
    /// A sorcerer's Metamagic for this casting.
    pub opts: dnd_core::class_options::CastOpts,
    /// Cast from an item the character carries: the item, the charges
    /// spent, and its power when it isn't one of the library's spells.
    pub item: String,
    pub charges: u32,
    pub power: Option<Spell>,
}

impl Casting {
    pub fn new(w: &World, by: &str) -> Self {
        let mut c = Casting { by: by.to_string(), dc: 13, attack: 5, ..Default::default() };
        match w.campaign.encounter.find(by).map(|c| c.kind.clone()) {
            Some(CombatantKind::Pc { id }) => {
                if let (Some(ch), Some(s)) = (w.campaign.character(&id), w.sheet(&id)) {
                    c.own = play::spells_available(&w.library, ch, &s);
                    c.own.extend(dnd_core::feature_effects::usable(&s).map(|f| dnd_core::feature_effects::spell_id(&f.name)));
                }
            }
            Some(CombatantKind::Creature { template }) => {
                if let Some(cr) = w.library.creatures.get(&template) {
                    let m = spellfx::creature_magic(cr, &w.library);
                    (c.dc, c.attack, c.own) = (m.dc, m.attack, m.spells);
                    c.own.extend(dnd_core::feature_effects::creature_features(cr));
                }
            }
            _ => {}
        }
        let key = |id: &String| w.spell_for(by, id).map(|s| (dnd_core::feature_effects::feature_of(id).is_none(), s.level, s.name.clone()));
        c.own.retain(|id| key(id).is_some());
        c.own.sort_by_key(key);
        c
    }

    /// A spell or power of an item a character carries, ready to aim (on the
    /// map when the caster stands there and it has a place; else by a list).
    pub fn for_item(w: &World, view: &MapView, by: &str, item: &str, cast: &dnd_core::sheet::ItemCast, charges: u32) -> Self {
        let mut c = Casting { by: by.to_string(), spell: cast.spell.clone(), slot: cast.level, item: item.to_string(), charges, power: cast.power.as_deref().cloned(), ..Default::default() };
        let Some(sp) = c.spell(w) else { return c };
        if w.stand(by).is_some() && spellfx::aimed(&sp) {
            c.aiming = Some(Aiming::new(&sp, c.slot.max(sp.level), by, view, None));
        } else {
            c.from_list = true;
        }
        c
    }

    /// A creature's action, ready to aim. One "of its choice" leaves out
    /// the other creatures until they are ticked.
    pub fn for_act(w: &World, view: &MapView, by: &str, deed: &Deed, way: Way) -> Self {
        let mut c = Casting { by: by.to_string(), act: Some((deed.id.clone(), way)), ..Default::default() };
        let Some(sp) = c.spell(w) else { return c };
        c.from_list = w.stand(by).is_none();
        let friends: Vec<String> = w.campaign.encounter.combatants.iter().filter(|x| x.id != by && matches!(x.kind, CombatantKind::Creature { .. })).map(|x| x.id.clone()).collect();
        let choice = sp.act.as_ref().is_some_and(|a| a.choice);
        if c.from_list {
            return c;
        }
        if spellfx::area_of(&sp).is_some() {
            let mut a = Aiming::new(&sp, sp.level, by, view, None);
            if choice {
                a.spared = friends;
            }
            c.aiming = Some(a);
        } else if let Some(area) = &sp.area {
            // farther than the map shows: everyone near enough
            let me = w.campaign.encounter.find(by);
            let near = |x: &Combatant| me.and_then(|m| dnd_core::grid::combatant_distance_ft(m, x, &w.library.rules, w.campaign.settings.distance_rule)).is_some_and(|ft| ft <= area.size as i32);
            c.targets = w.campaign.encounter.combatants.iter().filter(|x| x.id != by && !x.is_down() && near(x) && !(choice && friends.contains(&x.id))).map(|x| x.id.clone()).collect();
        }
        c
    }

    /// What is being cast: the spell chosen, or the action as one.
    pub fn spell(&self, w: &World) -> Option<Spell> {
        match &self.act {
            // a throw of what it holds: nothing to roll until it lands
            Some((_, Way::Act(_, name))) if name == dnd_core::swallow::FLING => Some(Spell { name: name.clone(), range: "Special".into(), description: "One creature it is grappling is thrown in a random direction and lands prone.".into(), level: 1, ..Default::default() }),
            Some((_, Way::Act(id, _))) => w.spell_for(&self.by, id),
            Some((_, Way::Attack(i, name))) => {
                let CombatantKind::Creature { template } = &w.campaign.encounter.find(&self.by)?.kind else { return None };
                let f = w.library.creatures.get(template)?.actions.get(*i)?;
                let k = f.attack.as_ref()?;
                Some(Spell { name: name.clone(), range: k.reach.clone(), damage: k.damage.clone(), damage_type: k.damage_type.clone(), description: f.description.clone(), attack: true, level: 1, ..Default::default() })
            }
            Some((_, Way::Perception)) => None,
            None if !self.item.is_empty() => self.power.clone().or_else(|| w.library.spells.get(&self.spell).cloned()),
            None => w.spell_for(&self.by, &self.spell),
        }
    }

    /// "casts Fireball", "uses Fire Breath".
    pub fn verb(&self) -> &'static str {
        if self.act.is_some() { "uses" } else { "casts" }
    }

    /// Choose the spell; `view` is the map to aim it on.
    pub fn choose(&mut self, w: &World, view: &MapView, id: &str) {
        let Some(sp) = w.spell_for(&self.by, id) else { return };
        let sp = &sp;
        self.spell = id.to_string();
        self.slot = sp.level;
        self.opts = Default::default();
        self.targets.clear();
        let on_map = w.stand(&self.by).is_some();
        self.aiming = (on_map && spellfx::aimed(sp)).then(|| Aiming::new(sp, sp.level, &self.by, view, None));
    }

    /// Cast it. Nothing happens to the caster's slots when it can't be.
    pub fn cast(&mut self, w: &mut World, view: &MapView) -> Result<String, String> {
        let sp = self.spell(w).ok_or("choose a spell first")?;
        let (targets, aim) = match &mut self.aiming {
            Some(a) => {
                a.slot = self.slot.max(sp.level);
                (a.targets(view, &sp), Some(a.aim))
            }
            None => (self.targets.clone(), None),
        };
        if let Some((deed, way)) = &self.act {
            return w.creature_act(&self.by, deed, way, &targets, aim.as_ref(), self.mode).map(|r| r.text);
        }
        let pc = match w.campaign.encounter.find(&self.by).map(|c| &c.kind) {
            Some(CombatantKind::Pc { id }) => Some(id.clone()),
            _ => None,
        };
        let r = match pc {
            Some(id) if !self.item.is_empty() => w.pc_item_cast_with(&id, &self.item, &self.spell, self.charges, &targets, aim.as_ref(), self.mode, None),
            Some(id) => w.pc_cast_with(&id, &self.spell, self.slot, &targets, aim.as_ref(), self.mode, &self.opts),
            None => w.creature_cast(&self.by, &self.spell, self.slot, &targets, aim.as_ref(), self.mode, self.dc, self.attack),
        }?;
        Ok(r.text)
    }
}

/// What the panel asks for.
#[derive(PartialEq)]
pub enum Ask {
    Nothing,
    Cast,
    Close,
}

/// The panel under the selected token.
/// A book's rule on laying areas of effect out on a grid (Xanathar's), named in
/// the aiming hint when it is loaded and its book is on.
const GRID_RULE: &str = "xge_areas_on_a_grid";

pub fn panel(c: &mut Casting, w: &World, view: &MapView, ui: &mut egui::Ui) -> Ask {
    let mut ask = Ask::Nothing;
    let pc = matches!(w.campaign.encounter.find(&c.by).map(|c| &c.kind), Some(CombatantKind::Pc { .. }));
    let chosen = c.spell(w);
    let Some(sp) = chosen else {
        // ---- which spell
        ui.add(theme::line_edit(&mut c.search).desired_width(f32::INFINITY).hint_text(if pc || !c.own.is_empty() { "find a spell" } else { "find any spell" }));
        let q = c.search.trim().to_lowercase();
        let mut list: Vec<Spell> = c.own.iter().filter_map(|id| w.spell_for(&c.by, id)).filter(|s| s.name.to_lowercase().contains(&q)).collect();
        if !pc && !q.is_empty() {
            let mut rest: Vec<Spell> = w.library.spells.values().filter(|s| !c.own.contains(&s.id) && s.name.to_lowercase().contains(&q)).cloned().collect();
            rest.sort_by(|a, b| a.name.cmp(&b.name));
            list.extend(rest.into_iter().take(40));
        }
        if list.is_empty() {
            ui.label(theme::muted(if !q.is_empty() { "No spell by that name." } else if pc { "This character has no spells." } else { "Its stat block names no spells. Type to find any." }).small());
        } else if !pc && q.is_empty() {
            ui.label(theme::muted("From its stat block. Type to find any other.").small());
        }
        let mut pick = None;
        egui::ScrollArea::vertical().id_salt("cast_list").max_height(180.0).show(ui, |ui| {
            for s in list {
                let level = if dnd_core::feature_effects::feature_of(&s.id).is_some() { "feature".to_string() } else if s.level == 0 { "cantrip".to_string() } else { format!("level {}", s.level) };
                let label = egui::RichText::new(format!("{}  ·  {level}", s.name)).small();
                if ui.add(egui::Button::new(label).wrap_mode(egui::TextWrapMode::Truncate).min_size(egui::vec2(ui.available_width(), 0.0))).clicked() {
                    pick = Some(s.id.clone());
                }
            }
        });
        if let Some(id) = pick {
            c.choose(w, view, &id);
        }
        if ui.button("Cancel").clicked() {
            ask = Ask::Close;
        }
        return ask;
    };

    // ---- how, and at whom
    ui.horizontal_wrapped(|ui| {
        ui.label(theme::accent(&sp.name));
        if c.act.is_none() && c.item.is_empty() && ui.small_button("change").clicked() {
            c.spell.clear();
            c.aiming = None;
        }
    });
    let own = sp.act.as_ref().is_some_and(|a| a.own);
    if c.act.is_some() {
        // what the app does, and all it says: the rest is the DM's
        if sp.act.is_some() {
            ui.label(theme::muted(brief(&sp)).small());
        }
        let about = c.act.as_ref().and_then(|(id, _)| w.deeds_of(&c.by).into_iter().find(|d| d.id == *id));
        egui::CollapsingHeader::new(egui::RichText::new("Its text").small()).id_salt("act_text").default_open(sp.act.is_some()).show(ui, |ui| {
            egui::ScrollArea::vertical().id_salt("act_text_scroll").max_height(130.0).show(ui, |ui| {
                ui.label(egui::RichText::new(&sp.description).small()).on_hover_text(about.map(|d| plain(&d.name).to_string()).unwrap_or_default());
            });
        });
    }
    let mut facts = vec![sp.range.clone()];
    if !sp.save.is_empty() {
        facts.push(format!("{} save", sp.save.to_uppercase()));
    }
    if !sp.damage.is_empty() {
        facts.push(format!("{} {}", sp.damage, sp.damage_type));
    }
    if sp.act.is_none() {
        ui.label(theme::muted(facts.join(" · ")).small());
    }
    if !c.item.is_empty() {
        let name = w.library.items.get(&c.item).map(|i| i.name.clone()).unwrap_or_else(|| c.item.clone());
        ui.label(theme::muted(if c.charges > 0 { format!("From {name}: {} charge{}", c.charges, if c.charges == 1 { "" } else { "s" }) } else { format!("From {name}") }).small());
    } else if sp.level > 0 && c.act.is_none() {
        ui.horizontal(|ui| {
            ui.label(if pc { "Slot level" } else { "At level" });
            ui.add(egui::DragValue::new(&mut c.slot).range(sp.level..=9));
        })
        .response
        .on_hover_text(if pc { "Spends one of the character's slots" } else { "Spends one of its slots, when its stat block gives any" });
        if let Some((_, left, max)) = w.creature_slots(&c.by).into_iter().find(|x| !pc && x.0 == c.slot) {
            ui.label(theme::muted(format!("{left} of {max} slots of that level left")).small());
        }
    }
    if !pc && c.act.is_none() && (sp.attack || !sp.save.is_empty()) {
        ui.horizontal(|ui| {
            if !sp.save.is_empty() {
                ui.label("Save DC");
                ui.add(egui::DragValue::new(&mut c.dc).range(1..=40));
            }
            if sp.attack {
                ui.label("To hit");
                let plus = if c.attack >= 0 { "+" } else { "" };
                ui.add(egui::DragValue::new(&mut c.attack).range(-5..=30).prefix(plus));
            }
        });
    }
    if sp.attack || sp.act.as_ref().is_some_and(|a| a.to_hit.is_some()) {
        ui.horizontal_wrapped(|ui| {
            for (m, name) in [(RollMode::Normal, "Normal"), (RollMode::Advantage, "Advantage"), (RollMode::Disadvantage, "Disadv.")] {
                if theme::chip(ui, c.mode == m, name).clicked() {
                    c.mode = m;
                }
            }
        });
    }
    if let Some(a) = &mut c.aiming {
        a.slot = c.slot.max(sp.level);
        let ways = spellfx::ways(&sp);
        if !ways.is_empty() {
            ui.horizontal_wrapped(|ui| {
                for (i, (name, text)) in ways.iter().enumerate() {
                    if theme::chip(ui, a.aim.way as usize == i, name).on_hover_text(text).clicked() {
                        a.aim.way = i as u8;
                    }
                }
            });
        }
        let sp = a.cast(&sp);
        let how = match (spellfx::starts_at_caster(&sp), spellfx::turns(&sp)) {
            (true, false) => "It spreads from its caster.",
            (true, true) => "Click or drag on the map to turn it.",
            _ if sp.act.as_ref().is_some_and(|a| !a.calls.is_empty()) => "Click the map where they appear: each takes the nearest free place.",
            _ => "Click or drag on the map to put it somewhere.",
        };
        let r = ui.label(theme::muted(how).small());
        // how the map lays it out; and a book's way at a table, when its rule is on
        let mut tip = "On the map an area covers whole squares: a creature is in it when any square of its space is.".to_string();
        if let Some(x) = w.library.extras.get(GRID_RULE).filter(|x| w.library.excluded_pack(dnd_core::Kind::Extra, &x.id, &w.campaign.settings.excluded_packs).is_none()) {
            let book = dnd_core::rule_book::book(&w.library, x).map(|(n, _)| format!(" ({n})")).unwrap_or_default();
            tip.push_str(&format!("\n\nTo lay it out on a table with miniatures, see the Rules tab: {}{book}.", x.name));
        }
        r.on_hover_text(tip);
        if spellfx::turns(&sp) && !spellfx::starts_at_caster(&sp) {
            ui.horizontal(|ui| {
                for (icon, d) in [("⟲", -15.0), ("⟳", 15.0)] {
                    if ui.button(icon).on_hover_text("Turn it").clicked() {
                        a.turn(d);
                    }
                }
            });
        }
        if let Some(far) = a.out_of_reach(view, &sp, 100).filter(|_| w.campaign.settings.enforce_range && !pc) {
            ui.label(egui::RichText::new(format!("Too far: {far}")).small().color(theme::BAD));
        }
        if spellfx::touches_creatures(&sp) {
            let caught = a.caught(view, &sp);
            if caught.is_empty() {
                ui.label(theme::muted("Nobody is in it.").small());
            }
            for (id, name) in caught {
                let mut on = !a.spared.contains(&id);
                if ui.checkbox(&mut on, name).on_hover_text("Untick to leave them out of it").changed() {
                    if on {
                        a.spared.retain(|s| *s != id);
                    } else {
                        a.spared.push(id);
                    }
                }
            }
        }
    } else if sp.act.as_ref().is_some_and(|a| !a.calls.is_empty()) {
        ui.label(theme::muted("They join the fight; put them on the map yourself.").small());
    } else if own {
        ui.label(theme::muted("On itself.").small());
    } else if c.from_list {
        ui.label(theme::muted("Tick who it is used on.").small());
        for x in w.campaign.encounter.combatants.iter().filter(|x| x.id != c.by && x.lair_of().is_none() && !x.is_dead()) {
            let mut on = c.targets.contains(&x.id);
            if ui.checkbox(&mut on, &x.name).changed() {
                if on {
                    c.targets.push(x.id.clone());
                } else {
                    c.targets.retain(|t| *t != x.id);
                }
            }
        }
    } else {
        ui.label(theme::muted(format!("Click tokens on the map to pick who it is {} at.", if c.act.is_some() { "used" } else { "cast" })).small());
        c.targets.retain(|t| w.campaign.encounter.find(t).is_some());
        let mut drop = None;
        for t in &c.targets {
            if let Some(x) = w.campaign.encounter.find(t) {
                if ui.small_button(format!("◎ {}  ✖", x.name)).clicked() {
                    drop = Some(t.clone());
                }
            }
        }
        if let Some(d) = drop {
            c.targets.retain(|t| *t != d);
        }
    }
    if pc && c.act.is_none() && c.item.is_empty() {
        let caught: Vec<(String, String)> = match &mut c.aiming {
            Some(a) => a.caught(view, &sp),
            None => c.targets.iter().filter_map(|t| w.campaign.encounter.find(t).map(|x| (x.id.clone(), x.name.clone()))).collect(),
        };
        metamagic_row(c, w, ui, &sp, &caught);
    }
    ui.horizontal(|ui| {
        if ui.add(theme::primary(if c.act.is_some() { "Use" } else { "Cast" })).clicked() {
            ask = Ask::Cast;
        }
        if ui.button("Cancel").clicked() {
            ask = Ask::Close;
        }
    });
    ask
}

/// A sorcerer's Metamagic for this spell, as the player's app offers it:
/// the options that fit, their cost in sorcery points, who Careful Spell
/// shields and who Heightened Spell is for.
fn metamagic_row(c: &mut Casting, w: &World, ui: &mut egui::Ui, spell: &Spell, targets: &[(String, String)]) {
    use dnd_core::class_options::{known_metamagic, metamagic_cost, metamagic_name, metamagic_refusal};
    let Some(CombatantKind::Pc { id }) = w.campaign.encounter.find(&c.by).map(|x| x.kind.clone()) else { return };
    let Some(s) = w.sheet(&id) else { return };
    // Overchannel: an evoker's wizard spell at its highest damage
    if c.item.is_empty() && dnd_core::class_features::overchannel_fits(&s, spell) {
        let free = w.uses_left(&id, "Overchannel") > 0;
        ui.checkbox(&mut c.opts.overchannel, if free { "Overchannel" } else { "Overchannel (it will hurt them)" }).on_hover_text("The spell deals its highest damage. Free once between long rests; after that, 2d12 necrotic for each level of the spell, and 1d12 more for each level every time.");
    } else {
        c.opts.overchannel = false;
    }
    let known: Vec<&str> = known_metamagic(&s).into_iter().filter(|k| metamagic_refusal(k, spell).is_none()).collect();
    if known.is_empty() {
        c.opts.metamagic.clear();
        return;
    }
    let left = w.uses_left(&id, "Font of Magic");
    let opts = &mut c.opts;
    let mut spent: u32 = opts.metamagic.iter().map(|k| metamagic_cost(k, spell, spell.level)).sum();
    ui.horizontal_wrapped(|ui| {
        ui.label(theme::muted("Metamagic").small());
        for k in &known {
            let cost = metamagic_cost(k, spell, spell.level);
            let mut on = opts.metamagic.iter().any(|x| x == k);
            let name = metamagic_name(k).unwrap_or(k).trim_end_matches(" Spell");
            let r = ui.add_enabled(on || spent + cost <= left, egui::Button::new(format!("{name} {cost}")).selected(on));
            if r.on_hover_text(format!("{} sorcery point{}", cost, if cost == 1 { "" } else { "s" })).clicked() {
                on = !on;
                if on {
                    // one option a spell; Empowered Spell goes with another
                    if *k != "empowered" {
                        opts.metamagic.retain(|x| x == "empowered");
                    }
                    opts.metamagic.push(k.to_string());
                } else {
                    opts.metamagic.retain(|x| x != k);
                }
                spent = opts.metamagic.iter().map(|k| metamagic_cost(k, spell, spell.level)).sum();
            }
        }
        ui.label(theme::muted(format!("{left} left")).small()).on_hover_text("Sorcery points left");
    });
    if !opts.metamagic.iter().any(|x| x == "careful") {
        opts.protect.clear();
    } else {
        let most = s.abilities.modifier("cha").max(1) as usize;
        ui.horizontal_wrapped(|ui| {
            ui.label(theme::muted(format!("Careful: shield up to {most}")).small());
            if targets.is_empty() {
                ui.label(theme::muted("(pick the targets first)").small());
            }
            for (id, name) in targets {
                let mut on = opts.protect.contains(id);
                if ui.add_enabled(on || opts.protect.len() < most, egui::Checkbox::new(&mut on, name)).changed() {
                    if on {
                        opts.protect.push(id.clone());
                    } else {
                        opts.protect.retain(|p| p != id);
                    }
                }
            }
        });
    }
    if opts.metamagic.iter().any(|x| x == "heightened") && targets.len() > 1 {
        ui.horizontal_wrapped(|ui| {
            ui.label(theme::muted("Heightened: disadvantage for").small());
            for (id, name) in targets {
                ui.radio_value(&mut opts.heighten, id.clone(), name);
            }
        });
    } else {
        opts.heighten.clear();
    }
    if opts.metamagic.iter().any(|x| x == "empowered") {
        ui.label(theme::muted(format!("Empowered: roll up to {} of the damage dice again (Manual dice: before you type the total).", s.abilities.modifier("cha").max(1))).small());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dnd_core::view::Viewer;

    #[test]
    fn a_creature_breathes_from_the_map() {
        let mut w = World::default();
        w.campaign.map = MapState::new("Field", 30, 20);
        let breath = Feature { name: "Ember Breath (Recharge 5-6)".into(), description: "The drake exhales embers in a 30-foot cone. Each creature in that area must make a DC 15 Dexterity saving throw, taking 21 (6d6) fire damage on a failed save.".into(), ..Default::default() };
        w.library.insert(Entry::Creature(Creature { id: "drake".into(), name: "Drake".into(), hp: 60, actions: vec![breath], ..Default::default() }), None);
        for x in [2, 5] {
            let mut c = w.combatant_from_creature("drake", None).unwrap();
            (c.pos, c.visible) = (Some(dnd_core::grid::Pos::new(x, 5)), true);
            w.campaign.encounter.combatants.push(c);
        }
        let by = w.campaign.encounter.combatants[0].id.clone();
        let view = w.map_view(&Viewer::Dm);
        let d = w.deeds_of(&by).remove(0);
        let mut c = Casting::for_act(&w, &view, &by, &d, d.ways[0].clone());
        c.aiming.as_mut().unwrap().point(&view, 6.5, 5.5);
        assert!(c.cast(&mut w, &view).unwrap().starts_with("uses Ember Breath"));
        assert!(c.cast(&mut w, &view).is_err(), "it is used up");
        // off the map: a list to tick
        w.campaign.encounter.combatants[0].pos = None;
        assert!(Casting::for_act(&w, &view, &by, &d, d.ways[0].clone()).from_list);
    }

    #[test]
    fn a_creature_casts_from_the_map() {
        let mut w = World::default();
        w.campaign.map = MapState::new("Field", 30, 20);
        let spell = |id: &str| Spell { id: id.into(), name: id.into(), range: "60 feet".into(), save: "dex".into(), damage: "1d6".into(), damage_type: "fire".into(), level: 1, ..Default::default() };
        w.library.insert(Entry::Spell(Spell { area: Some(Area { shape: "sphere".into(), size: 10, width: None }), ..spell("burst") }), None);
        w.library.insert(Entry::Spell(spell("dart")), None);
        w.library.insert(Entry::Creature(Creature { id: "mage".into(), name: "Mage".into(), hp: 20, spells: vec!["burst".into(), "gone".into()], ..Default::default() }), None);
        for x in [2, 8] {
            let mut c = w.combatant_from_creature("mage", None).unwrap();
            c.pos = Some(dnd_core::grid::Pos::new(x, 5));
            c.visible = true;
            w.campaign.encounter.combatants.push(c);
        }
        let ids: Vec<String> = w.campaign.encounter.combatants.iter().map(|c| c.id.clone()).collect();
        let view = w.map_view(&Viewer::Dm);
        let mut c = Casting::new(&w, &ids[0]);
        assert_eq!(c.own, ["burst"]);
        // an area: put on the other one
        c.choose(&w, &view, "burst");
        c.aiming.as_mut().unwrap().point(&view, 8.5, 5.5);
        assert!(c.cast(&mut w, &view).unwrap().contains("burst"));
        // none: at whoever was clicked
        c.choose(&w, &view, "dart");
        assert!(c.aiming.is_none());
        c.targets = vec![ids[1].clone()];
        c.cast(&mut w, &view).unwrap();
        let fx = w.map_view(&Viewer::Dm).effects;
        assert_eq!(fx.iter().map(|e| (e.hits.len(), e.cells.is_empty())).collect::<Vec<_>>(), [(1, false), (1, true)]);
    }
}
