//! "Cast a spell" on the Map screen: the selected token casts. A creature
//! offers the spells of its stat block (and any other by searching), a player
//! character its own, with its slots. A spell with an area is put on the map,
//! any other at the tokens clicked.

use crate::ui::theme;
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

    /// Choose the spell; `view` is the map to aim it on.
    pub fn choose(&mut self, w: &World, view: &MapView, id: &str) {
        let Some(sp) = w.spell_for(&self.by, id) else { return };
        let sp = &sp;
        self.spell = id.to_string();
        self.slot = sp.level;
        self.targets.clear();
        let on_map = w.stand(&self.by).is_some();
        self.aiming = (on_map && spellfx::area_of(sp).is_some()).then(|| Aiming::new(sp, sp.level, &self.by, view, None));
    }

    /// Cast it. Nothing happens to the caster's slots when it can't be.
    pub fn cast(&mut self, w: &mut World, view: &MapView) -> Result<String, String> {
        let sp = w.spell_for(&self.by, &self.spell).ok_or("choose a spell first")?;
        let (targets, aim) = match &mut self.aiming {
            Some(a) => (a.targets(view, &sp), Some(a.aim)),
            None => (self.targets.clone(), None),
        };
        let pc = match w.campaign.encounter.find(&self.by).map(|c| &c.kind) {
            Some(CombatantKind::Pc { id }) => Some(id.clone()),
            _ => None,
        };
        let r = match pc {
            Some(id) => w.pc_cast_at(&id, &self.spell, self.slot, &targets, aim.as_ref(), self.mode),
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
    let chosen = w.spell_for(&c.by, &c.spell);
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
        if ui.small_button("change").clicked() {
            c.spell.clear();
            c.aiming = None;
        }
    });
    let mut facts = vec![sp.range.clone()];
    if !sp.save.is_empty() {
        facts.push(format!("{} save", sp.save.to_uppercase()));
    }
    if !sp.damage.is_empty() {
        facts.push(format!("{} {}", sp.damage, sp.damage_type));
    }
    ui.label(theme::muted(facts.join(" · ")).small());
    if sp.level > 0 {
        ui.horizontal(|ui| {
            ui.label(if pc { "Slot level" } else { "At level" });
            ui.add(egui::DragValue::new(&mut c.slot).range(sp.level..=9));
        })
        .response
        .on_hover_text(if pc { "Spends one of the character's slots" } else { "Creatures' slots aren't counted: keep track of what it has left" });
    }
    if !pc && (sp.attack || !sp.save.is_empty()) {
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
    if sp.attack {
        ui.horizontal_wrapped(|ui| {
            for (m, name) in [(RollMode::Normal, "Normal"), (RollMode::Advantage, "Advantage"), (RollMode::Disadvantage, "Disadv.")] {
                if theme::chip(ui, c.mode == m, name).clicked() {
                    c.mode = m;
                }
            }
        });
    }
    if let Some(a) = &mut c.aiming {
        let how = match (spellfx::starts_at_caster(&sp), spellfx::turns(&sp)) {
            (true, false) => "It spreads from its caster.",
            (true, true) => "Click or drag on the map to turn it.",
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
    } else {
        ui.label(theme::muted("Click tokens on the map to pick who it is cast at.").small());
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
    ui.horizontal(|ui| {
        if ui.add(theme::primary("Cast")).clicked() {
            ask = Ask::Cast;
        }
        if ui.button("Cancel").clicked() {
            ask = Ask::Close;
        }
    });
    ask
}

#[cfg(test)]
mod tests {
    use super::*;
    use dnd_core::view::Viewer;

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
