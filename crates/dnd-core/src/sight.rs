//! What fog, magical darkness and the dark do to sight (2014 rules): who can
//! see whom, and what that changes. Thick fog and magical darkness come from
//! the areas spells and actions leave on the map, read from their text; a
//! creature's senses from its stat block, a character's from the sheet.
//! `Settings::sight_matters` turns all of it off.

use crate::creature_actions::{number, tidy};
use crate::grid::{self, Pos};
use crate::model::{Combatant, CombatantKind, Spell};
use crate::spellfx::Lasting;
use crate::vision::{self, Eye, Grid};
use crate::World;

/// Lightly obscured: patchy fog, a swarm.
pub const LIGHT: u8 = 1;
/// Magical darkness: only truesight, or eyes it doesn't impede.
pub const DARK: u8 = 2;
/// Thick fog, smoke, ink: nobody's eyes.
pub const THICK: u8 = 3;

/// How an area hides what is in it; 0 when it doesn't.
pub fn murk_of(spell: &Spell) -> u8 {
    let t = tidy(&spell.description);
    // (squares or corridors to choose, a creature wrapped in it)
    if ["any number of 5-foot squares", "corridors", "obscured to others"].iter().any(|w| t.contains(w)) {
        return 0;
    }
    if t.contains("heavily obscured") {
        THICK
    } else if t.contains("can illuminate the area") || (t.contains("magical darkness") && ["darkness spreads", "darkness extends", "with magical darkness"].iter().any(|w| t.contains(w))) {
        DARK
    } else if t.contains("lightly obscured") {
        LIGHT
    } else {
        0
    }
}

/// Bright light it fills its area with, and how much farther dim light goes.
fn shines(spell: &Spell) -> Option<(u32, u32)> {
    let t = tidy(&spell.description);
    let size = spell.area.as_ref()?.size;
    let more = t.split_once("sheds dim light for an additional ").and_then(|(_, r)| number(r))?;
    t.contains("bright light").then_some((size, size + more))
}

/// How a lit object's light is kept among a spell's rules on who carries it.
pub const GLOW: &str = "sheds light ";

/// A spell that makes what it touches shine (Light): bright, and to the end of the dim.
pub fn glow_of(spell: &Spell) -> Option<(u32, u32)> {
    if spell.area.is_some() || spell.act.is_some() {
        return None;
    }
    let t = tidy(&spell.description);
    let (_, r) = t.split_once("sheds bright light in a ")?;
    let bright = number(r)?;
    let more = r.split_once("dim light for an additional ").and_then(|(_, r)| number(r)).unwrap_or(0);
    Some((bright, bright + more))
}

/// Wind takes it apart: fog, gas, smoke.

fn is_gas(spell: &Spell) -> bool {
    let t = tidy(&spell.description);
    !t.contains("disperses gas") && ["disperses it", "disperses the fog", "disperses the cloud", "disperse it"].iter().any(|w| t.contains(w))
}

/// Blows fog and gas away where it is.
fn is_wind(spell: &Spell) -> bool {
    let t = tidy(&spell.description);
    t.contains("disperses gas") || t.contains("automatically disperse fog")
}

/// How many of its maker's turns a cloud lasts in the day's wind; None when
/// that wind does nothing to it. One turn where its text gives no time.
fn blown_after(spell: &Spell, wind: &str) -> Option<u32> {
    if !is_gas(spell) {
        return None;
    }
    let t = tidy(&spell.description);
    let any = t.starts_with("wind disperses") || t.contains(". wind disperses");
    let after = |kind: &str| t.split_once(kind).map(|(_, r)| r.split(". ").next().and_then(|s| s.split_once(" after ")).and_then(|(_, n)| number(n)).unwrap_or(1));
    match wind {
        "light" => any.then_some(1),
        "moderate" if any => Some(1),
        "moderate" => after("moderate wind").or_else(|| t.contains("wind of moderate").then_some(1)),
        "strong" => Some(after("strong wind").unwrap_or(1)),
        _ => None,
    }
}

/// A storm that changes as it goes ("Round 5-10. Gusts and freezing rain"):
/// its text for the round it is in. None for one that is always the same.
pub(crate) fn this_round(spell: &Spell, l: &Lasting) -> Option<String> {
    let part = |line: &str| {
        let (n, text) = line.trim().strip_prefix("Round ")?.split_once(". ")?;
        let (from, to) = n.split_once(['-', '\u{2013}']).unwrap_or((n, n));
        Some((from.trim().parse::<u32>().ok()?, to.trim().parse::<u32>().ok()?, text.to_string()))
    };
    let (parts, intro): (Vec<&str>, Vec<&str>) = spell.description.lines().partition(|l| part(l).is_some());
    if parts.is_empty() {
        return None;
    }
    let now = (crate::spellfx::rounds(spell)? + 1).saturating_sub(l.rounds_left?);
    let mut text = intro.join("\n");
    for (from, to, words) in parts.iter().filter_map(|p| part(p)) {
        if (from..=to).contains(&now) {
            text.push_str(&words);
        }
    }
    Some(text)
}

/// The cloud a creature leaves when it dies, by the creature's id.
pub const DEATH: &str = "death:";

pub(crate) fn death_cloud(c: &crate::model::Creature) -> Option<Spell> {
    let f = c.traits.iter().find(|f| {
        let t = tidy(&f.description);
        t.contains(" dies") && t.contains("-foot") && t.contains("radius") && t.contains("obscured")
    })?;
    let t = tidy(&f.description);
    let size = t.split_once("-foot radius").or_else(|| t.split_once("-foot-radius")).and_then(|(a, _)| a.rsplit(' ').next()).and_then(number)?;
    Some(Spell {
        id: format!("{DEATH}{}", c.id),
        name: f.name.clone(),
        level: 1,
        range: "5 feet".into(),
        duration: crate::creature_actions::time_in(&t).unwrap_or("1 minute".into()),
        area: Some(crate::model::Area { shape: "sphere".into(), size, width: None }),
        stays: Some(true),
        description: f.description.clone(),
        ..Default::default()
    })
}

/// "An area of darkness created by a spell of 3rd level or lower" ends where
/// this one overlaps it: whether that is darkness (or light), and the level.
fn undoes(spell: &Spell) -> Option<(bool, u32)> {
    let t = tidy(&spell.description);
    [("darkness", true), ("light", false)].iter().find_map(|(what, dark)| t.split_once(&format!("overlaps with an area of {what} created by a spell of ")).and_then(|(_, r)| number(r)).map(|n| (*dark, n)))
}

/// "Moves 10 feet away from you at the start of each of your turns". (One
/// whose caster picks the way is theirs to move.)
fn drifts(spell: &Spell) -> Option<u32> {
    let t = tidy(&spell.description);
    let (before, _) = t.split_once(" feet away from you at the start of each of your turns")?;
    before.rsplit(' ').next().and_then(number)
}

/// It is used on a creature its caster can see.
pub fn needs_sight(spell: &Spell) -> bool {
    if spell.area.is_some() {
        return false;
    }
    let t = tidy(&spell.description);
    t.match_indices(" can see").any(|(i, _)| {
        let from = t[..i].char_indices().rev().nth(60).map_or(0, |x| x.0);
        let near = &t[from..i];
        let near = near.rsplit(". ").next().unwrap_or(near);
        ["creature", "humanoid", "beast", "target", "undead", "ally"].iter().any(|w| near.contains(w)) && !["space", "a point", "points", "point of", "spot", "surface"].iter().any(|w| near.contains(w)) && !["that", "which", "who", "creature", "creatures"].contains(&near.rsplit(' ').next().unwrap_or(""))
    })
}

/// The range after a sense's name: "blindsight 60 ft." or "with a range of 10 feet".
fn sense(text: &str, name: &str) -> u32 {
    text.match_indices(name).filter_map(|(i, _)| {
        let rest = &text[i + name.len()..];
        let end = rest.find('.').unwrap_or(rest.len()).min(rest.len());
        rest[..end].split(|c: char| !c.is_ascii_digit()).find(|n| !n.is_empty()).and_then(|n| n.parse().ok())
    }).max().unwrap_or(0)
}

/// Straight line from `a` to `b` through thick fog or magical darkness that
/// these eyes don't get through?
pub(crate) fn murky(murk: &Grid<u8>, e: &Eye, b: (f32, f32), fps: f32) -> Option<&'static str> {
    let (dx, dy) = (b.0 - e.at.0, b.1 - e.at.1);
    let d = dx.hypot(dy);
    let steps = (d * 3.0).ceil().max(1.0) as i32;
    let through = if e.sees_in_magic { e.darkvision.max(e.truesight) } else { e.truesight } as f32 / fps;
    (0..=steps).find_map(|i| {
        let k = i as f32 / steps as f32;
        match murk.get((e.at.0 + dx * k).floor() as i32, (e.at.1 + dy * k).floor() as i32) {
            THICK => Some("fog in the way"),
            DARK if d * k > through + 0.01 => Some("magical darkness"),
            _ => None,
        }
    })
}

fn map_of<'a>(e: &'a crate::model::Encounter, id: &str) -> Option<&'a Combatant> {
    e.find(id).filter(|c| c.pos.is_some())
}

fn middle(p: Pos) -> (f32, f32) {
    (p.x as f32 + 0.5, p.y as f32 + 0.5)
}

impl World {
    /// What hides things on each square. `but`: areas that don't hinder this one.
    pub(crate) fn murk(&self, but: Option<&str>) -> Grid<u8> {
        let map = &self.campaign.map;
        let mut g = Grid::<u8>::new(map.width, map.height);
        if !self.campaign.settings.sight_matters {
            return g;
        }
        for l in &map.lasting {
            let Some(sp) = self.spell_laid(l) else { continue };
            let n = murk_of(&sp);
            if n == 0 || (but == Some(l.by.as_str()) && tidy(&sp.description).contains("to creatures other than")) {
                continue;
            }
            let mut cells = self.lasting_area(l).map(|a| a.cells).unwrap_or_default();
            // what spreads from its maker hides them too
            if l.follows {
                cells.extend(map_of(&self.campaign.encounter, &l.by).map(|c| grid::combatant_footprint(c, &self.library.rules)).unwrap_or_default());
            }
            for c in cells {
                if g.get(c.x, c.y) < n {
                    g.set(c.x, c.y, n);
                }
            }
        }
        g
    }

    /// Whether this area hides what is in it (and is itself plain to see).
    pub(crate) fn hides(&self, spell: &Spell) -> bool {
        self.campaign.settings.sight_matters && murk_of(spell) > 0
    }

    /// Spells that shine on the map: where, bright feet, dim feet.
    pub(crate) fn shining(&self) -> Vec<((f32, f32), u32, u32)> {
        let list = self.campaign.map.lasting.iter().filter_map(|l| {
            let (bright, dim) = shines(&self.spell_laid(l)?)?;
            Some((self.lasting_area(l)?.origin, bright, dim))
        });
        list.collect()
    }

    /// A combatant's eyes and other senses.
    pub(crate) fn eye_of(&self, c: &Combatant) -> Option<Eye> {
        let p = c.pos?;
        let half = self.library.rules.size_squares(&c.size).max(1) as f32 / 2.0;
        let mut e = Eye { at: (p.x as f32 + half, p.y as f32 + half), darkvision: c.darkvision, ..Default::default() };
        match &c.kind {
            CombatantKind::Creature { template } => {
                if let Some(cr) = self.library.creatures.get(template) {
                    for s in cr.senses.iter().map(|s| s.to_lowercase()) {
                        e.darkvision = e.darkvision.max(sense(&s, "darkvision"));
                        e.blindsight = e.blindsight.max(sense(&s, "blindsight")).max(sense(&s, "tremorsense"));
                        e.truesight = e.truesight.max(sense(&s, "truesight"));
                        e.only_blindsight |= s.contains("blind beyond");
                    }
                    e.sees_in_magic = cr.traits.iter().any(|t| tidy(&t.description).contains("magical darkness doesn't impede"));
                }
            }
            CombatantKind::Pc { id } => {
                for f in self.sheet(id).map(|s| s.features).unwrap_or_default() {
                    let t = tidy(&f.description);
                    if t.contains("you have blindsight") {
                        e.blindsight = e.blindsight.max(sense(&t, "blindsight"));
                    }
                    if t.contains("you have truesight") {
                        e.truesight = e.truesight.max(sense(&t, "truesight"));
                    }
                    if t.contains("both magical and nonmagical") {
                        e.sees_in_magic = true;
                        e.darkvision = e.darkvision.max(sense(&t, "nonmagical"));
                    }
                }
            }
            CombatantKind::Custom => {}
        }
        for r in self.effects_on(&c.id).iter().flat_map(|e| &e.rules) {
            if let Some(n) = r.strip_prefix(crate::lingering::TRUESIGHT).and_then(|n| n.parse().ok()) {
                e.truesight = e.truesight.max(n);
            }
        }
        Some(e)
    }

    /// Feet between two, when both are on the map.
    fn apart_by(&self, a: &Combatant, b: &Combatant) -> Option<f32> {
        grid::combatant_distance_ft(a, b, &self.library.rules, self.campaign.settings.distance_rule).map(|d| d as f32)
    }

    /// It perceives the other without eyes (blindsight, tremorsense).
    fn feels(&self, o: &Combatant, t: &Combatant) -> bool {
        self.campaign.settings.sight_matters && self.eye_of(o).zip(self.apart_by(o, t)).is_some_and(|(e, d)| e.blindsight > 0 && d <= e.blindsight as f32)
    }

    /// Why the light, the fog or the dark keeps `o` from seeing `t` (walls
    /// are cover's business). None when it can, or without a map.
    fn dimmed(&self, o: &Combatant, t: &Combatant) -> Option<&'static str> {
        let map = &self.campaign.map;
        if !self.campaign.settings.sight_matters || o.id == t.id || map.width == 0 {
            return None;
        }
        let e = self.eye_of(o)?;
        let d = self.apart_by(o, t)?;
        if e.blindsight > 0 && d <= e.blindsight as f32 {
            return None;
        }
        if e.only_blindsight {
            return Some("beyond its senses");
        }
        if self.under(&t.id, crate::lingering::VEILED).is_some() {
            return Some("wrapped in shadow");
        }
        let murk = self.murk(Some(&o.id));
        let fps = map.feet_per_square.max(1) as f32;
        let cells = grid::combatant_footprint(t, &self.library.rules);
        let clear: Vec<&Pos> = cells.iter().filter(|p| murky(&murk, &e, middle(**p), fps).is_none()).collect();
        if clear.is_empty() {
            return cells.first().and_then(|p| murky(&murk, &e, middle(*p), fps));
        }
        if map.darkness < 0.67 || d <= e.darkvision.max(e.truesight) as f32 {
            return None;
        }
        let light = self.lights();
        clear.iter().all(|p| light.get(p.x, p.y) == 0).then_some("darkness")
    }

    /// Why one combatant can't see another; None when it can.
    pub fn cant_see(&self, observer: &str, target: &str) -> Option<&'static str> {
        let e = &self.campaign.encounter;
        let (o, t) = (e.find(observer)?, e.find(target)?);
        self.cant_see_at(o, t)
    }

    /// The same, wherever they are given to be.
    pub(crate) fn cant_see_at(&self, o: &Combatant, t: &Combatant) -> Option<&'static str> {
        let has = |c: &Combatant, k: &str| c.conditions.iter().any(|x| x.eq_ignore_ascii_case(k));
        if o.id == t.id || self.feels(o, t) {
            return None;
        }
        if has(o, "blinded") {
            return Some("blinded");
        }
        if has(t, "invisible") && !has(t, "outlined") && !self.sees_invisible(o, t) {
            return Some("invisible");
        }
        if t.hidden_from.contains(&o.id) {
            return Some("hidden");
        }
        self.dimmed(o, t)
    }

    /// Truesight that reaches.
    fn sees_invisible(&self, o: &Combatant, t: &Combatant) -> bool {
        (self.campaign.settings.sight_matters && self.eye_of(o).zip(self.apart_by(o, t)).is_some_and(|(e, d)| e.truesight > 0 && d <= e.truesight as f32)) || self.witch_sees(o, t)
    }

    /// Witch Sight: within 30 feet, one made invisible by illusion or
    /// transmutation magic is seen.
    fn witch_sees(&self, o: &Combatant, t: &Combatant) -> bool {
        let CombatantKind::Pc { id } = &o.kind else { return false };
        self.spell_hides(t) && self.apart_by(o, t).is_none_or(|d| d <= 30.0) && self.pc_has(id, "Witch Sight")
    }

    /// Blinded or not, invisible or not: another sense finds it all the same.
    pub(crate) fn senses_past(&self, o: &Combatant, t: &Combatant, condition: &str) -> bool {
        self.feels(o, t) || (condition == "invisible" && self.sees_invisible(o, t))
    }

    /// What dims attack rolls between two, besides conditions: why the first
    /// can't see the second.
    pub(crate) fn dimmed_between(&self, o: &Combatant, t: &Combatant) -> Option<&'static str> {
        self.dimmed(o, t)
    }

    /// Lightly obscured to `o`: dim light, darkness its darkvision sees into,
    /// patchy fog. Perception by sight is at a disadvantage.
    fn hazy(&self, o: &Combatant, t: &Combatant) -> bool {
        let map = &self.campaign.map;
        if !self.campaign.settings.sight_matters || map.width == 0 || self.feels(o, t) {
            return false;
        }
        let Some(p) = t.pos else { return false };
        let light = if map.darkness < 0.34 { 2 } else { self.lights().get(p.x, p.y) };
        light < 2 || self.murk(Some(&o.id)).get(p.x, p.y) == LIGHT
    }

    /// Off a passive Perception against someone hiding there.
    pub(crate) fn haze_on(&self, observer: &str, hider: &str) -> i32 {
        let e = &self.campaign.encounter;
        let (Some(o), Some(t)) = (e.find(observer), e.find(hider)) else { return 0 };
        // (keen ears don't need the light)
        if self.creature_trait(observer, "Keen Hearing").is_none() && self.hazy(o, t) { 5 } else { 0 }
    }

    /// What to say about a Perception check made where it stands.
    pub(crate) fn haze_words(&self, observer: &str) -> Option<String> {
        let o = self.campaign.encounter.find(observer)?;
        let e = self.eye_of(o)?;
        let murk = self.murk(Some(&o.id)).get(e.at.0.floor() as i32, e.at.1.floor() as i32);
        if murk >= DARK {
            return Some("fails if it relies on sight (can't see out of here)".into());
        }
        let light = if self.campaign.map.darkness < 0.34 { 2 } else { self.lights().get(e.at.0.floor() as i32, e.at.1.floor() as i32) };
        self.hazy(o, o).then(|| match light {
            0 if e.darkvision == 0 && e.truesight == 0 => "fails if it relies on sight (darkness)".to_string(),
            0 => "disadvantage if it relies on sight (darkness, by darkvision)".to_string(),
            1 => "disadvantage if it relies on sight (dim light)".to_string(),
            _ => "disadvantage if it relies on sight (patchy fog)".to_string(),
        })
    }

    // ---- what clears it

    fn level_of(l: &Lasting, spell: &Spell) -> u32 {
        l.slot.max(spell.level)
    }

    /// An area was put somewhere: light and darkness that end each other, and
    /// wind that takes fog apart.
    pub(crate) fn areas_meet(&mut self, id: u64) {
        if !self.campaign.settings.sight_matters {
            return;
        }
        let all: Vec<(Lasting, Spell, Vec<Pos>)> = self.campaign.map.lasting.iter().filter_map(|l| Some((l.clone(), self.spell_laid(l)?, self.lasting_area(l)?.cells))).collect();
        let Some(new) = all.iter().find(|x| x.0.id == id) else { return };
        let ends = |a: &(Lasting, Spell, Vec<Pos>), b: &(Lasting, Spell, Vec<Pos>)| {
            let Some((dark, most)) = undoes(&a.1) else { return false };
            let kind = if dark { murk_of(&b.1) == DARK } else { shines(&b.1).is_some() };
            kind && Self::level_of(&b.0, &b.1) <= most && a.2.iter().any(|c| b.2.contains(c))
        };
        for old in all.iter().filter(|x| x.0.id != id) {
            if ends(new, old) {
                let _ = self.end_spell(old.0.id, None);
            } else if ends(old, new) {
                let _ = self.end_spell(id, None);
                return;
            }
        }
        self.wind_clears();
    }

    /// Fog and gas in the line of a strong wind are gone, for good.
    pub(crate) fn wind_clears(&mut self) {
        if !self.campaign.settings.sight_matters {
            return;
        }
        let (mut winds, mut gas) = (Vec::new(), Vec::new());
        for l in &self.campaign.map.lasting {
            let Some(sp) = self.spell_laid(l) else { continue };
            let wind = is_wind(&sp);
            if wind || is_gas(&sp) {
                let cells = self.lasting_area(l).map(|a| a.cells).unwrap_or_default();
                if wind { winds.extend(cells) } else { gas.push((l.id, cells)) }
            }
        }
        if winds.is_empty() {
            return;
        }
        for (id, cells) in gas {
            let blown: Vec<Pos> = cells.iter().filter(|c| winds.contains(c)).copied().collect();
            if blown.len() == cells.len() {
                let _ = self.end_spell(id, None);
            } else if let Some(l) = self.campaign.map.lasting.iter_mut().find(|l| l.id == id) {
                l.cleared.extend(blown);
            }
        }
    }

    /// Creatures that just died and leave a cloud where they fell.
    pub(crate) fn death_clouds(&mut self) {
        const LEFT: &str = "death cloud";
        if !self.campaign.encounter.active {
            return;
        }
        // (one brought back can do it again)
        for c in self.campaign.encounter.combatants.iter_mut().filter(|c| c.hp > 0) {
            c.uses.remove(LEFT);
        }
        let dead: Vec<(String, Spell, Pos)> = self.campaign.encounter.combatants.iter().filter(|c| c.hp <= 0 && c.hp_max > 0 && !c.uses.contains_key(LEFT)).filter_map(|c| {
            let CombatantKind::Creature { template } = &c.kind else { return None };
            Some((c.id.clone(), death_cloud(self.library.creatures.get(template)?)?, c.pos?))
        }).collect();
        for (id, sp, p) in dead {
            self.uses_flag(&id, LEFT, true);
            self.lay_spell(Some(&id), &sp, Some(&crate::spellfx::Aim { x: p.x, y: p.y, ..Default::default() }), (1, 0, 0));
            // no one's turn: it goes by the round
            if let Some(l) = self.campaign.map.lasting.last_mut().filter(|l| l.spell == sp.id) {
                l.clock = LEFT.into();
            }
            self.campaign.log(format!("{} leaves a cloud behind ({})", self.who_is(&id), sp.name));
        }
    }

    /// A round has gone by for these areas: a cloud rolls on (`back`: the turn
    /// is taken back), and the day's wind blows on fog under open sky.
    pub(crate) fn clouds_move(&mut self, theirs: &[u64], back: bool) {
        if !self.campaign.settings.sight_matters {
            return;
        }
        let map = &self.campaign.map;
        let fps = map.feet_per_square.max(1) as f32;
        let wind = self.campaign.weather.as_ref().filter(|_| map.open_air).map(|w| w.wind.clone()).unwrap_or_default();
        let (mut moved, mut blown) = (Vec::new(), Vec::new());
        for l in map.lasting.iter().filter(|l| theirs.contains(&l.id)) {
            let Some(sp) = self.spell_laid(l) else { continue };
            if let Some(n) = blown_after(&sp, &wind) {
                blown.push((l.id, n));
            }
            let (Some(feet), Some(stand)) = (drifts(&sp), self.stand(&l.by)) else { continue };
            let (cx, cy) = stand.centre();
            let (dx, dy) = (l.aim.x as f32 + 0.5 - cx, l.aim.y as f32 + 0.5 - cy);
            let d = dx.hypot(dy);
            let (dx, dy) = if d < 0.1 { (l.aim.angle.cos(), l.aim.angle.sin()) } else { (dx / d, dy / d) };
            let n = feet as f32 / fps * if back { -1.0 } else { 1.0 };
            let to = ((l.aim.x as f32 + dx * n).round() as i32, (l.aim.y as f32 + dy * n).round() as i32);
            moved.push((l.id, l.name.clone(), to, map.in_bounds(to.0, to.1)));
        }
        for (id, name, to, here) in moved {
            if !here {
                self.campaign.log(format!("{name} would roll off the map: end it when it is gone"));
                continue;
            }
            if let Some(l) = self.campaign.map.lasting.iter_mut().find(|l| l.id == id) {
                (l.aim.x, l.aim.y) = to;
                // (the gaps the wind made close as it rolls)
                l.cleared.clear();
            }
        }
        for (id, n) in blown {
            let Some(l) = self.campaign.map.lasting.iter_mut().find(|l| l.id == id) else { continue };
            l.blown = if back { l.blown.saturating_sub(1) } else { l.blown + 1 };
            if l.blown >= n && !back {
                let _ = self.end_spell(id, None);
            }
        }
        self.wind_clears();
    }

    /// Light on every square.
    fn lights(&self) -> Grid<u8> {
        self.lights_and_sight().1
    }

    /// What these eyes see, walls or not (a map without fog of war): only
    /// what fog and magical darkness hide is missing.
    pub(crate) fn behind_murk(&self, eyes: &[Eye], murk: &Grid<u8>) -> Grid<bool> {
        let map = &self.campaign.map;
        let fps = map.feet_per_square.max(1) as f32;
        let mut g = Grid::<bool>::new(map.width, map.height);
        if murk.data.iter().all(|m| *m < DARK) {
            return g;
        }
        // nobody of the party is here: what is in it is hidden all the same
        if eyes.is_empty() {
            for (h, m) in g.data.iter_mut().zip(&murk.data) {
                *h = *m >= DARK;
            }
            return g;
        }
        for y in 0..g.height {
            for x in 0..g.width {
                let seen = eyes.iter().any(|e| vision::sees_through(e, (x as f32 + 0.5, y as f32 + 0.5), murk, fps));
                g.set(x, y, !seen);
            }
        }
        g
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Area, Campaign, Character, Creature, Entry, Feature, FogMode, HitPoints, MapState};
    use crate::play::RollMode;
    use crate::spellfx::Aim;
    use crate::view::Viewer;

    /// Ann at 5,10 and Bo at 7,10; a brute at 15,10 and a bat (blindsight)
    /// at 17,10, on an open map.
    fn world() -> World {
        let mut w = World { campaign: Campaign { map: MapState::new("Moor", 40, 30), ..Default::default() }, ..Default::default() };
        let c = |id: &str, senses: &[&str]| Creature { id: id.into(), name: id.into(), size: "medium".into(), hp: 40, senses: senses.iter().map(|s| s.to_string()).collect(), actions: vec![Feature { name: "Fist".into(), attack: Some(crate::model::Attack { to_hit: 5, damage: "1d4".into(), damage_type: "bludgeoning".into(), reach: "reach 5 ft., one target".into(), ..Default::default() }), ..Default::default() }], ..Default::default() };
        let fiend = Creature { traits: vec![Feature { name: "Night Eyes".into(), description: "Magical darkness doesn't impede the fiend's darkvision.".into(), ..Default::default() }], ..c("fiend", &["darkvision 120 ft."]) };
        for x in [c("brute", &["passive Perception 12"]), c("bat", &["blindsight 60 ft."]), fiend] {
            w.library.insert(Entry::Creature(x), None);
        }
        let ball = |id: &str, name: &str, level: u32, size: u32, text: &str| Spell { id: id.into(), name: name.into(), level, range: "300 feet".into(), duration: "1 hour".into(), casting_time: "1 action".into(), area: Some(Area { shape: "sphere".into(), size, width: None }), description: text.into(), ..Default::default() };
        for s in [
            ball("fog", "Fog", 1, 10, "The sphere spreads around corners, and its area is heavily obscured. It lasts until a wind of moderate or greater speed disperses it."),
            ball("rolling", "Rolling Fog", 5, 10, "Its area is heavily obscured until a strong wind disperses the fog. The fog moves 10 feet away from you at the start of each of your turns."),
            ball("dark", "Dark", 2, 10, "Magical darkness spreads from a point. If any of this spell's area overlaps with an area of light created by a spell of 2nd level or lower, the spell that created the light is dispelled."),
            ball("sun", "Sun", 3, 10, "The sphere is bright light and sheds dim light for an additional 10 feet. If any of this spell's area overlaps with an area of darkness created by a spell of 3rd level or lower, the spell that created the darkness is dispelled."),
            Spell { stays: Some(true), area: Some(Area { shape: "line".into(), size: 60, width: Some(10) }), range: "Self".into(), ..ball("gale", "Gale", 2, 60, "A line of strong wind blows for the spell's duration. It disperses gas or vapor.") },
            Spell { area: None, save: "wis".into(), ..ball("scold", "Scold", 1, 0, "You scold a creature that you can see within range. It must succeed on a Wisdom saving throw.") },
        ] {
            w.library.insert(Entry::Spell(s), None);
        }
        for (id, name) in [("ann", "Ann"), ("bo", "Bo")] {
            w.campaign.characters.push(Character { id: id.into(), name: name.into(), hp: HitPoints { current: 40, max_override: Some(40), ..Default::default() }, ..Default::default() });
            let c = w.combatant_from_character(id).unwrap();
            w.campaign.encounter.combatants.push(c);
        }
        for id in ["brute", "bat", "fiend"] {
            let c = w.combatant_from_creature(id, None).unwrap();
            w.campaign.encounter.combatants.push(c);
        }
        for (c, x) in w.campaign.encounter.combatants.iter_mut().zip([5, 7, 15, 17, 30]) {
            (c.pos, c.visible, c.initiative) = (Some(Pos::new(x, 10)), true, 30 - x);
        }
        w
    }

    fn put(w: &mut World, spell: &str, by: &str, x: i32) {
        let sp = w.library.spells[spell].clone();
        // (the corner one square on: the area reaches as far that way as it did)
        w.lay_spell(Some(by), &sp, Some(&Aim { x: x + 1, y: 10, angle: 0.0, way: 0 }), (sp.level, 13, 3));
    }

    fn names(w: &World, who: &str) -> Vec<String> {
        w.map_view(&Viewer::Character(who.into())).tokens.into_iter().filter(|t| t.kind != "pc").map(|t| t.name).collect()
    }

    #[test]
    fn fog_hides_what_is_in_it_and_behind_it() {
        let mut w = world();
        assert_eq!(names(&w, "ann").len(), 3);
        put(&mut w, "fog", "brute", 15);
        assert!(names(&w, "ann").is_empty(), "two in the fog, one behind it");
        assert_eq!((w.cant_see("ann", "brute"), w.cant_see("ann", "bo")), (Some("fog in the way"), None));
        assert_eq!(w.cant_see("brute", "ann"), Some("fog in the way"), "nor out of it");
        assert_eq!(w.cant_see("bat", "ann"), None, "it doesn't need its eyes");
        assert_eq!(w.map_view(&Viewer::Dm).tokens.len(), 5);
        // the fog itself is on the player's map
        let v = w.map_view(&Viewer::Character("ann".into()));
        assert!(v.lasting.iter().any(|l| l.cells.len() > 15));
        // a bigger one from a higher slot
        let sp = Spell { id: "wide".into(), higher_levels: "When you cast this spell using a spell slot of 2nd level or higher, the radius of the fog increases by 10 feet for each slot level above 1st.".into(), ..w.library.spells["fog"].clone() };
        w.library.insert(Entry::Spell(sp.clone()), None);
        let mut wide = w.campaign.map.lasting[0].clone();
        (wide.spell, wide.slot) = ("wide".into(), 2);
        assert!(w.lasting_area(&wide).unwrap().cells.len() > w.lasting_area(&w.campaign.map.lasting[0]).unwrap().cells.len());
        // the same with fog of war
        w.campaign.map.fog = FogMode::Vision;
        assert!(names(&w, "ann").is_empty());
        w.campaign.settings.sight_matters = false;
        assert_eq!((names(&w, "ann").len(), w.cant_see("ann", "brute")), (3, None));
    }

    #[test]
    fn magical_darkness_and_those_it_does_not_stop() {
        let mut w = world();
        put(&mut w, "dark", "brute", 15);
        assert_eq!(w.cant_see("ann", "brute"), Some("magical darkness"));
        w.campaign.encounter.find_mut("ann").unwrap().darkvision = 120;
        assert!(w.cant_see("ann", "brute").is_some(), "darkvision is no help");
        assert_eq!(w.cant_see("fiend", "brute"), None);
        w.campaign.map.lasting.clear();
        put(&mut w, "fog", "brute", 15);
        assert!(w.cant_see("fiend", "brute").is_some(), "but fog is fog");
    }

    #[test]
    fn attacks_by_and_at_the_unseen() {
        let mut w = world();
        let near = |w: &mut World, x: i32| w.campaign.encounter.find_mut("brute").unwrap().pos = Some(Pos::new(x, 10));
        near(&mut w, 8);
        w.start_encounter();
        let hit = |w: &mut World, by: &str| w.creature_attack(by, 0, "bo", RollMode::Normal).unwrap().text;
        w.campaign.map.darkness = 1.0;
        w.campaign.encounter.find_mut("bo").unwrap().darkvision = 60;
        let t = hit(&mut w, "brute");
        assert!(t.contains("disadvantage: target unseen: darkness") && !t.contains("(advantage"), "{t}");
        // neither sees the other: they cancel out
        w.campaign.encounter.find_mut("bo").unwrap().darkvision = 0;
        let t = hit(&mut w, "brute");
        assert!(t.contains("advantage: attacker unseen") && t.contains("disadvantage: target unseen"), "{t}");
        // a torch settles it
        w.campaign.encounter.find_mut("bo").unwrap().light = 20;
        let t = hit(&mut w, "brute");
        assert!(!t.contains("unseen"), "{t}");
        // the bat finds even the invisible
        w.campaign.encounter.find_mut("bat").unwrap().pos = Some(Pos::new(7, 11));
        w.campaign.encounter.find_mut("bo").unwrap().conditions.push("invisible".into());
        assert!(!hit(&mut w, "bat").contains("invisible") && hit(&mut w, "brute").contains("target invisible"));
    }

    #[test]
    fn opportunities_and_spells_need_eyes() {
        let mut w = world();
        w.campaign.encounter.find_mut("brute").unwrap().pos = Some(Pos::new(6, 10));
        w.start_encounter();
        while w.campaign.encounter.current().unwrap().id != "ann" {
            w.next_turn();
        }
        w.campaign.map.darkness = 1.0;
        w.move_token("ann", Pos::new(3, 10), true, 6).unwrap();
        assert!(w.campaign.encounter.opportunities.is_empty(), "the brute can't see her go");
        w.campaign.map.darkness = 0.0;
        w.move_token("ann", Pos::new(5, 10), false, 0).unwrap();
        w.move_token("ann", Pos::new(3, 10), true, 6).unwrap();
        assert_eq!(w.campaign.encounter.opportunities.len(), 1);
        // a creature's spell: asked twice
        put(&mut w, "fog", "bat", 7);
        let mut cast = |by: &str| w.creature_cast(by, "scold", 1, &["bo".into()], None, RollMode::Normal, 13, 5);
        assert!(cast("brute").unwrap_err().contains("can't see Bo (fog in the way)"));
        assert!(cast("brute").is_ok());
        assert!(needs_sight(&w.library.spells["scold"]) && !needs_sight(&w.library.spells["fog"]));
    }

    #[test]
    fn hiding_in_dim_light_is_easier() {
        let mut w = world();
        assert_eq!(w.haze_on("brute", "ann"), 0);
        w.campaign.map.darkness = 0.5;
        assert_eq!((w.haze_on("brute", "ann"), w.haze_on("bat", "bo")), (5, 0));
        assert!(w.haze_words("ann").unwrap().contains("dim light"));
        let odds = w.character_odds("ann", &crate::odds::Call { roll: "skill:perception", ..Default::default() });
        assert_eq!((odds.mode, odds.maybe.len()), (RollMode::Normal, 1), "the player judges whether it relies on sight");
    }

    #[test]
    fn light_and_dark_end_each_other() {
        let mut w = world();
        let on = |w: &World| w.campaign.map.lasting.iter().map(|l| l.spell.clone()).collect::<Vec<_>>();
        put(&mut w, "dark", "brute", 15);
        put(&mut w, "sun", "ann", 16);
        assert_eq!(on(&w), ["sun"]);
        // too weak to put it out, and put out itself
        put(&mut w, "dark", "brute", 15);
        assert_eq!(on(&w), ["sun"]);
        // it lights a dark map
        w.campaign.map.darkness = 1.0;
        assert_eq!((w.cant_see("ann", "brute"), w.cant_see("ann", "fiend")), (None, Some("darkness")));
        put(&mut w, "dark", "brute", 30);
        assert_eq!(on(&w), ["sun", "dark"], "far apart they leave each other be");
    }

    #[test]
    fn wind_and_rolling_fog() {
        let mut w = world();
        put(&mut w, "fog", "brute", 12);
        let size = |w: &World| w.lasting_area(&w.campaign.map.lasting[0]).unwrap().cells.len();
        let before = size(&w);
        put(&mut w, "gale", "ann", 0);
        assert!(size(&w) < before && w.cant_see("ann", "brute").is_none(), "a lane is blown free");
        let gale = w.campaign.map.lasting[1].id;
        w.end_spell(gale, None).unwrap();
        assert!(size(&w) < before, "and stays so");
        // under open sky the day's wind clears it in a round
        w.start_encounter();
        w.campaign.weather = Some(crate::weather::Weather { wind: "strong".into(), ..Default::default() });
        let round = |w: &mut World| (0..w.campaign.encounter.combatants.len()).for_each(|_| { w.next_turn(); });
        round(&mut w);
        assert_eq!(w.campaign.map.lasting.len(), 1, "no wind indoors");
        w.campaign.map.open_air = true;
        round(&mut w);
        assert!(w.campaign.map.lasting.is_empty());
        // it rolls away from its caster
        w.campaign.weather = None;
        put(&mut w, "rolling", "ann", 10);
        round(&mut w);
        assert_eq!((w.campaign.map.lasting[0].aim.x, w.campaign.map.lasting[0].aim.y), (13, 10));
    }

    #[test]
    fn each_wind_in_its_time() {
        let gas = |t: &str| Spell { description: t.into(), ..Default::default() };
        let slow = gas("A moderate wind (at least 10 miles per hour) disperses the cloud after 4 rounds. A strong wind (at least 20 miles per hour) disperses it after 1 round.");
        assert_eq!(["none", "light", "moderate", "strong"].map(|w| blown_after(&slow, w)), [None, None, Some(4), Some(1)]);
        let any = gas("Thick smoke. Wind disperses the cloud, which otherwise lasts for 1 minute.");
        assert_eq!(blown_after(&any, "light"), Some(1));
        let hard = gas("It lasts until a strong wind disperses it.");
        assert_eq!(["moderate", "strong"].map(|w| blown_after(&hard, w)), [None, Some(1)]);
        assert_eq!(blown_after(&gas("A wall of stone."), "strong"), None);
        // four of its caster's turns
        let mut w = world();
        let sp = Spell { description: format!("Its area is heavily obscured. {}", slow.description), id: "slow".into(), ..w.library.spells["fog"].clone() };
        w.library.insert(Entry::Spell(sp), None);
        put(&mut w, "slow", "brute", 15);
        w.start_encounter();
        w.campaign.map.open_air = true;
        w.campaign.weather = Some(crate::weather::Weather { wind: "moderate".into(), ..Default::default() });
        let mut turns = 0;
        while !w.campaign.map.lasting.is_empty() && turns < 60 {
            w.next_turn();
            turns += u32::from(w.campaign.encounter.current().unwrap().id == "brute");
        }
        assert_eq!(turns, 4);
    }

    #[test]
    fn a_storm_hides_only_when_it_says() {
        let mut w = world();
        let text = "A cloud forms.\n\nRound 2. Rain falls.\n\nRound 3-10. The area becomes difficult terrain and is heavily obscured. Gusts automatically disperse fog in the area.";
        w.library.insert(Entry::Spell(Spell { id: "storm".into(), name: "Storm".into(), level: 9, range: "Sight".into(), duration: "1 minute".into(), area: Some(Area { shape: "sphere".into(), size: 360, width: None }), description: text.into(), ..Default::default() }), None);
        w.start_encounter();
        put(&mut w, "fog", "bat", 35);
        put(&mut w, "storm", "brute", 15);
        let on = |w: &mut World| {
            while { w.next_turn(); w.campaign.encounter.current().unwrap().id != "brute" } {}
            (w.cant_see("ann", "brute").is_some(), w.campaign.map.lasting.len())
        };
        // (cast on the brute's turn: the next is round 2)
        assert_eq!(w.cant_see("ann", "brute"), None);
        assert_eq!((on(&mut w), on(&mut w)), ((false, 2), (true, 1)), "and it blows the fog away");
        assert!(!w.slow_squares("ann").is_empty());
    }

    #[test]
    fn sparks_or_smoke() {
        let mut w = world();
        let text = "Pick a fire. You put it out and make either sparks or smoke.\nSparks. Each creature within 10 feet of the target must succeed on a Constitution saving throw or become blinded until the end of your next turn.\nSmoke. Smoke spreads in a 20-foot radius, moving around corners. The area is heavily obscured. It lasts for 1 minute or until a strong wind disperses it.";
        let sp = Spell { id: "puffs".into(), name: "Puffs".into(), level: 2, range: "60 feet".into(), duration: "Instantaneous".into(), description: text.into(), ..Default::default() };
        w.library.insert(Entry::Spell(sp.clone()), None);
        assert!(crate::spellfx::aimed(&sp) && !crate::spellfx::aimed(&w.library.spells["scold"]));
        w.campaign.settings.enforce_range = false;
        let aim = |way: u8| Aim { x: 16, y: 10, angle: 0.0, way };
        let r = w.creature_cast("brute", "puffs", 2, &["bat".into()], Some(&aim(0)), RollMode::Normal, 30, 5).unwrap();
        assert!(r.text.contains("save") && w.campaign.map.lasting.is_empty(), "{}", r.text);
        assert!(w.campaign.encounter.find("bat").unwrap().conditions.iter().any(|c| c == "blinded"));
        w.creature_cast("brute", "puffs", 2, &[], Some(&aim(1)), RollMode::Normal, 30, 5).unwrap();
        assert_eq!((w.campaign.map.lasting[0].rounds_left, w.cant_see("ann", "brute")), (Some(10), Some("fog in the way")));
    }

    #[test]
    fn a_cloud_where_it_died() {
        let mut w = world();
        let text = "When the puffer dies, it leaves behind smoke that fills a 5-foot-radius sphere centered on its space. The sphere is heavily obscured. Wind disperses the cloud, which otherwise lasts for 1 minute.";
        w.library.insert(Entry::Creature(Creature { id: "puffer".into(), name: "Puffer".into(), size: "small".into(), hp: 9, traits: vec![Feature { name: "Last Puff".into(), description: text.into(), ..Default::default() }], ..Default::default() }), None);
        let mut c = w.combatant_from_creature("puffer", None).unwrap();
        (c.pos, c.visible) = (Some(Pos::new(16, 10)), true);
        w.campaign.encounter.combatants.push(c);
        w.start_encounter();
        w.deal_damage("puffer", 50, "fire");
        w.touch();
        assert_eq!((w.campaign.map.lasting.len(), w.cant_see("ann", "brute").is_some()), (1, true));
        // once only; it stays when the body is taken off, and goes in a minute
        w.touch();
        w.campaign.encounter.combatants.retain(|c| c.id != "puffer");
        w.touch();
        assert_eq!((w.campaign.map.lasting.len(), w.cant_see("ann", "brute").is_some()), (1, true));
        let n = w.campaign.encounter.combatants.len();
        (0..n * 9).for_each(|_| w.next_turn());
        assert_eq!(w.campaign.map.lasting.len(), 1);
        (0..n * 2).for_each(|_| w.next_turn());
        assert!(w.campaign.map.lasting.is_empty());
    }

    #[test]
    fn fog_hides_with_none_of_the_party_there() {
        let mut w = world();
        w.campaign.encounter.combatants.retain(|c| !matches!(c.kind, CombatantKind::Pc { .. }));
        put(&mut w, "fog", "brute", 15);
        let v = w.map_view(&Viewer::Party);
        assert_eq!(v.tokens.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["fiend"], "only the one outside it");
        assert!(!v.lasting.is_empty());
    }

    #[test]
    fn clouds_of_its_own() {
        let mut w = world();
        let text = "A 10-foot-radius cloud of spores extends all around the puffer. The area is heavily obscured to creatures other than the puffer for 1 minute.";
        w.library.insert(Entry::Creature(Creature { id: "puffer".into(), name: "Puffer".into(), size: "medium".into(), hp: 9, actions: vec![Feature { name: "Puff (1/Day)".into(), description: text.into(), ..Default::default() }], ..Default::default() }), None);
        let mut c = w.combatant_from_creature("puffer", None).unwrap();
        (c.pos, c.visible) = (Some(Pos::new(12, 10)), true);
        w.campaign.encounter.combatants.push(c);
        let d = w.deeds_of("puffer").remove(0);
        w.creature_act("puffer", &d.id, &d.ways[0].clone(), &[], None, RollMode::Normal).unwrap();
        assert_eq!(w.campaign.map.lasting[0].rounds_left, Some(10));
        assert_eq!((w.cant_see("ann", "puffer").is_some(), w.cant_see("puffer", "ann")), (true, None));
    }
}
