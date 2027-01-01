//! Spells on the map: where an area lands, who is in it, and what each app
//! is told so it can play the spell's animation. The drawing itself is in
//! `dnd-mapview`.

use crate::grid::{self, Pos};
use crate::model::*;
use crate::range::Reach;
use crate::vision;
use crate::World;
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

/// Where a spell with an area is put.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Aim {
    /// The square it is centred on (not used by one that starts at its caster).
    pub x: i32,
    pub y: i32,
    /// Which way a cone or a line points, in radians (0 = east, a quarter
    /// turn = south, down the map).
    #[serde(default)]
    pub angle: f32,
    /// Which of its effects, for a spell with a choice of them (see [`ways`]).
    #[serde(default)]
    pub way: u8,
}

/// Whoever casts: the top-left square and the side length in squares.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Stand {
    pub pos: Pos,
    pub side: u32,
}

impl Stand {
    pub fn centre(&self) -> (f32, f32) {
        let half = self.side.max(1) as f32 / 2.0;
        (self.pos.x as f32 + half, self.pos.y as f32 + half)
    }
}

/// An area put on the map.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Placed {
    pub cells: Vec<Pos>,
    /// The point it spreads from, in squares.
    pub origin: (f32, f32),
}

/// The widest area worth putting on a map, in feet. Bigger ones (a mile of
/// changed weather) are cast without.
const WIDEST: u32 = 360;

/// The area of a spell that can be put on the map.
pub fn area_of(spell: &Spell) -> Option<&Area> {
    spell.area.as_ref().filter(|a| a.size > 0 && a.size <= WIDEST)
}

/// It is put on the map before it is cast.
pub fn aimed(spell: &Spell) -> bool {
    area_of(spell).is_some() || !ways(spell).is_empty()
}

/// The effects a spell offers ("you create either fireworks or smoke"), each
/// with its own area: name and text. Empty for every other spell.
pub fn ways(spell: &Spell) -> Vec<(String, String)> {
    let mut lines = spell.description.lines().filter(|l| !l.trim().is_empty());
    let intro = crate::creature_actions::tidy(lines.next().unwrap_or(""));
    let Some((_, offers)) = intro.split_once("either ") else { return Vec::new() };
    let list: Vec<(String, String)> = lines.filter_map(|l| l.split_once(". ")).filter(|(n, _)| offers.contains(&n.trim().to_lowercase())).map(|(n, t)| (n.trim().to_string(), t.trim().to_string())).collect();
    if list.len() > 1 && list.iter().all(|(_, t)| spread(t).is_some()) { list } else { Vec::new() }
}

/// "In a 20-foot radius", "each creature within 10 feet of the target".
fn spread(text: &str) -> Option<u32> {
    use crate::creature_actions::{number, tidy};
    let t = tidy(text);
    let radius = ["-foot radius", "-foot-radius"].iter().find_map(|w| t.split_once(w)).and_then(|(a, _)| a.rsplit(' ').next()).and_then(number);
    radius.or_else(|| t.split_once("each creature within ").and_then(|(_, r)| number(r)))
}

/// The spell as it is aimed: the effect chosen, at the size its slot gives it.
pub fn as_aimed(spell: &Spell, aim: &Aim, slot: u32) -> Spell {
    let list = ways(spell);
    let Some((_, text)) = list.get(aim.way as usize).or(list.first()) else { return grown(spell.clone(), slot) };
    let t = crate::creature_actions::tidy(text);
    let mut s = Spell { description: text.clone(), ..spell.clone() };
    s.area = spread(text).map(|size| Area { shape: "sphere".into(), size, width: None });
    if let Some(a) = ["strength", "dexterity", "constitution", "intelligence", "wisdom", "charisma"].iter().find(|a| t.contains(&format!("{a} saving throw"))) {
        s.save = a[..3].into();
        let mut on = Vec::new();
        crate::creature_actions::conditions_in(&t, &mut on);
        s.condition = on.join(", ");
    }
    s.duration = if t.contains("your next turn") { "1 round".into() } else { crate::creature_actions::time_in(&t).unwrap_or(s.duration) };
    s.stays = Some(crate::sight::murk_of(&s) > 0);
    s
}

/// The spell with the size its slot gives it ("the radius of the fog increases
/// by 20 feet for each slot level above 1st").
fn grown(mut spell: Spell, slot: u32) -> Spell {
    let t = crate::creature_actions::tidy(&spell.higher_levels);
    let more = ["radius of the ", "the cube ", "size of the cube "].iter().find_map(|w| t.split_once(w)).and_then(|(_, r)| r.split_once("increases by ")).filter(|(_, r)| r.contains("for each slot level above")).and_then(|(_, r)| crate::creature_actions::number(r).filter(|n| r.trim_start_matches(|c: char| c.is_ascii_digit()).starts_with(" feet") && *n > 0));
    if let (Some(n), Some(a)) = (more, spell.area.as_mut()) {
        if slot > spell.level {
            a.size = (a.size + n * (slot - spell.level)).min(WIDEST);
            // (once is enough)
            spell.higher_levels.clear();
        }
    }
    spell
}

/// It starts at its caster ("Self", "Self (15-foot cone)", any cone).
pub fn starts_at_caster(spell: &Spell) -> bool {
    spell.range.trim().to_lowercase().starts_with("self") || spell.area.as_ref().is_some_and(|a| a.shape == "cone")
}

/// It is turned rather than only moved: cones, lines, and a cube in front
/// of its caster.
pub fn turns(spell: &Spell) -> bool {
    spell.area.as_ref().is_some_and(|a| matches!(a.shape.as_str(), "cone" | "line") || (a.shape == "cube" && starts_at_caster(spell)))
}

/// The caster says who in the area it affects ("creatures of your choice").
pub fn picks_targets(spell: &Spell) -> bool {
    let d = spell.description.to_lowercase();
    ["of your choice", "you choose", "that you designate"].iter().any(|w| d.contains(w))
}

/// A blessing on those its caster picks around them, who can be one of them:
/// nothing in it is rolled against anyone.
fn holds_its_caster(spell: &Spell) -> bool {
    picks_targets(spell) && !spell.attack && spell.save.is_empty() && spell.damage.is_empty()
}

/// It does something to the creatures in its area that the app rolls.
pub fn touches_creatures(spell: &Spell) -> bool {
    !spell.save.is_empty() || !spell.damage.is_empty() || !spell.heal.is_empty() || spell.attack
}

/// How far from its caster a spell's area can be put.
pub fn aim_reach(spell: &Spell, percent: u32) -> Reach {
    Reach::parse(&spell.range).scaled(if percent == 0 { 100 } else { percent })
}

/// Feet from the caster to the square a spell is aimed at.
/// A spell aimed at a grid intersection, not a square: a sphere or a
/// cylinder put at a point.
pub fn at_corner(spell: &Spell) -> bool {
    !starts_at_caster(spell) && area_of(spell).is_some_and(|a| !matches!(a.shape.as_str(), "cube" | "cone" | "line"))
}

/// Feet from the caster to where a spell is aimed: to the square, or for
/// one put at a corner of the grid, to the nearest square touching it.
pub fn aim_distance(spell: &Spell, caster: Stand, aim: &Aim, feet_per_square: u32, rule: DistanceRule) -> u32 {
    let at: Vec<Pos> = if at_corner(spell) { vec![Pos::new(aim.x, aim.y), Pos::new(aim.x - 1, aim.y), Pos::new(aim.x, aim.y - 1), Pos::new(aim.x - 1, aim.y - 1)] } else { vec![Pos::new(aim.x, aim.y)] };
    (grid::footprint_distance(&grid::footprint(caster.pos, caster.side), &at, rule) * feet_per_square as f64).floor().max(0.0) as u32
}

/// Squares along a line through `at` whichever way it points, from `span.0`
/// to `span.1` squares along it and `width` squares wide.
fn line(at: Pos, dir: (f64, f64), span: (f64, f64), width: f64) -> Vec<Pos> {
    let half = (width / 2.0).max(0.5);
    let r = (span.0.abs().max(span.1.abs()) + half).ceil() as i32 + 1;
    let mut v = Vec::new();
    for y in -r..=r {
        for x in -r..=r {
            let along = x as f64 * dir.0 + y as f64 * dir.1;
            let across = x as f64 * dir.1 - y as f64 * dir.0;
            // a hair's breadth, so a line straight along the squares doesn't waver
            if along > span.0 - 0.01 && along <= span.1 - 0.01 && across > 0.01 - half && across <= half + 0.01 {
                v.push(Pos::new(at.x + x, at.y + y));
            }
        }
    }
    v
}

/// The squares a spell covers. It stays off solid rock (and what
/// a player has never seen), and walls stop it
/// unless it "spreads around corners"; its caster is left out of what starts
/// at them.
pub fn place(spell: &Spell, caster: Stand, aim: &Aim, map: &MapState, rule: DistanceRule) -> Option<Placed> {
    let a = area_of(spell)?;
    let fps = map.feet_per_square.max(1);
    let squares = (a.size / fps).max(1) as i32;
    let own = starts_at_caster(spell);
    let dir = (aim.angle.cos() as f64, aim.angle.sin() as f64);
    let (cx, cy) = caster.centre();
    // the caster's square nearest to where it points
    let half = caster.side.max(1) as f32 / 2.0 - 0.5;
    let muzzle = Pos::new((cx + aim.angle.cos() * half).floor() as i32, (cy + aim.angle.sin() * half).floor() as i32);
    let at = Pos::new(aim.x, aim.y);
    let mut origin = if own { (cx, cy) } else { (aim.x as f32 + 0.5, aim.y as f32 + 0.5) };
    let mut cells = match a.shape.as_str() {
        "cube" if own => {
            // a face of it against the caster
            let reach = caster.side.max(1) as f32 / 2.0 + squares as f32 / 2.0;
            // straight ahead along the nearer axis, so it touches the caster
            let (dx, dy) = (aim.angle.cos(), aim.angle.sin());
            let m = dx.abs().max(dy.abs()).max(1e-3);
            let corner = |c: f32, d: f32| (c + d / m * reach - squares as f32 / 2.0).round() as i32;
            grid::footprint(Pos::new(corner(cx, dx), corner(cy, dy)), squares as u32)
        }
        "cube" => {
            let corner = Pos::new(aim.x - (squares - 1) / 2, aim.y - (squares - 1) / 2);
            origin = (corner.x as f32 + squares as f32 / 2.0, corner.y as f32 + squares as f32 / 2.0);
            grid::footprint(corner, squares as u32)
        }
        "cone" => grid::cells_in_cone(muzzle, dir, a.size, fps),
        // from the square after the caster's own
        "line" if own => line(muzzle, dir, (0.5, squares as f64 + 0.5), a.width.unwrap_or(5) as f64 / fps as f64),
        // a wall: half to each side of the point
        "line" => line(at, dir, (-squares as f64 / 2.0, squares as f64 / 2.0), a.width.unwrap_or(5) as f64 / fps as f64),
        _ if own => grid::footprint(caster.pos, caster.side).into_iter().flat_map(|p| grid::cells_in_sphere(p, a.size, fps, rule)).collect(),
        // a point in space is a grid intersection (the top-left corner of the
        // square aimed at): 20 feet each way is 40 feet across
        _ => {
            // a hair towards the caster, so a wall through the point shields its far side
            let (dx, dy) = (cx - aim.x as f32, cy - aim.y as f32);
            let m = (dx * dx + dy * dy).sqrt().max(1e-3);
            origin = (aim.x as f32 + dx / m * 0.05, aim.y as f32 + dy / m * 0.05);
            grid::cells_in_sphere_at_corner(at, a.size, fps, rule)
        }
    };

    cells.sort();
    cells.dedup();
    if own && !holds_its_caster(spell) {
        let me = grid::footprint(caster.pos, caster.side);
        cells.retain(|c| !me.contains(c));
    }
    cells.retain(|c| !matches!(map.tile(c.x, c.y), tile::ROCK | tile::UNKNOWN));
    let segs = vision::nearby(&map.sight_blockers(), origin, squares as f32 * 1.5 + caster.side as f32);
    let centre = |c: &Pos| (c.x as f32 + 0.5, c.y as f32 + 0.5);
    let direct: Vec<Pos> = cells.iter().copied().filter(|c| vision::los(origin, centre(c), &segs)).collect();
    if spell.description.to_lowercase().contains("around corners") {
        // it flows on from what it reaches, square to square, but not through a wall
        let all: std::collections::HashSet<Pos> = cells.iter().copied().collect();
        let mut reached: std::collections::HashSet<Pos> = direct.iter().copied().collect();
        let mut queue: std::collections::VecDeque<Pos> = direct.into_iter().collect();
        while let Some(p) = queue.pop_front() {
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let n = Pos::new(p.x + dx, p.y + dy);
                if all.contains(&n) && !reached.contains(&n) && vision::los(centre(&p), centre(&n), &segs) {
                    reached.insert(n);
                    queue.push_back(n);
                }
            }
        }
        cells.retain(|c| reached.contains(c));
    } else {
        cells = direct;
    }
    Some(Placed { cells, origin })
}

// ---- what the apps are told -------------------------------------------------

/// The looks an animation can have (the drawing knows each).
pub const LOOKS: [&str; 23] = [
    "fire", "cold", "lightning", "thunder", "acid", "poison", "radiant", "necrotic", "psychic", "force", "steel", "healing", "ward", "charm", "illusion", "nature", "mist", "arcane", "web", "dark", "water", "wind",
    "stone",
];

/// What a spell looks like: what it says itself (`animation`), else darkness,
/// its damage, healing, what it is made of, its school.
pub fn look_of(spell: &Spell) -> &'static str {
    if let Some(l) = LOOKS.iter().find(|l| **l == spell.animation.trim().to_lowercase()) {
        return l;
    }
    let name = spell.name.to_lowercase();
    if name.contains("darkness") {
        return "dark";
    }
    let dt = spell.damage_type.to_lowercase();
    let named = LOOKS[..10].iter().filter_map(|l| dt.find(l).map(|i| (i, *l))).min();
    if let Some((_, l)) = named {
        return l;
    }
    let called = |list: &[&str]| name.split(|c: char| !c.is_alphabetic()).any(|w| list.contains(&w));
    for (l, list) in [
        ("web", &["web", "webs"][..]),
        ("cold", &["sleet", "snow", "ice", "blizzard", "frost"]),
        ("water", &["water", "watery", "tide", "tidal", "wave", "maelstrom"]),
        ("wind", &["wind", "winds", "gust", "gale", "whirlwind"]),
        ("stone", &["stone", "rock", "earth", "earthquake", "earthen"]),
        ("nature", &["thorn", "thorns", "vine", "vines", "spike", "insect"]),
        ("dark", &["tentacles", "shadow", "shadows"]),
    ] {
        if called(list) {
            return l;
        }
    }
    if ["bludgeoning", "piercing", "slashing"].iter().any(|d| dt.contains(d)) {
        return "steel";
    }
    if !spell.heal.is_empty() || !spell.revive.is_empty() {
        return "healing";
    }
    let words = format!("{} {}", spell.name, spell.description).to_lowercase();
    if ["fog", "mist", "cloud", "smoke"].iter().any(|w| words.contains(w)) {
        return "mist";
    }
    if ["plants", "vines", "thorns", "weeds", "webs"].iter().any(|w| words.contains(w)) {
        return "nature";
    }
    match spell.school.to_lowercase().as_str() {
        "abjuration" => "ward",
        "enchantment" => "charm",
        "illusion" => "illusion",
        "necromancy" => "necrotic",
        "transmutation" => "nature",
        "evocation" => "force",
        _ => "arcane",
    }
}

/// A creature a spell was aimed at.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct EffectHit {
    /// Its middle, in squares, and how many squares wide it is.
    pub x: f32,
    pub y: f32,
    pub size: f32,
    /// It missed (or was saved against): a bolt goes wide.
    #[serde(default)]
    pub missed: bool,
}

/// One spell going off, for the apps to animate.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SpellEffect {
    /// Goes up with every spell, also across restarts: an app plays each once.
    pub seq: u64,
    pub spell: String,
    /// One of [`LOOKS`].
    pub look: String,
    /// Where its caster stands, in squares, when the viewer can see them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<(f32, f32)>,
    /// It is at its target without flying there: touch, healing, a blessing.
    #[serde(default)]
    pub touch: bool,
    #[serde(default)]
    pub hits: Vec<EffectHit>,
    /// The squares of its area the viewer can see, and where it spreads from.
    #[serde(default)]
    pub cells: Vec<Pos>,
    #[serde(default)]
    pub origin: (f32, f32),
    /// The spell has a picture (`/api/player/picture/spells/{id}`).
    #[serde(default)]
    pub picture: bool,
}

/// An effect with what decides who sees it (not saved).
#[derive(Debug, Clone)]
pub struct Shot {
    at: Instant,
    map: String,
    by: Option<String>,
    targets: Vec<String>,
    from_caster: bool,
    effect: SpellEffect,
}

/// How long an app may take to ask before it has missed an effect.
pub const FRESH: Duration = Duration::from_secs(8);

impl World {
    /// Where a combatant stands, if it is on the map.
    pub fn stand(&self, id: &str) -> Option<Stand> {
        let c = self.campaign.encounter.find(id)?;
        Some(Stand { pos: c.pos?, side: self.library.rules.size_squares(&c.size).max(1) })
    }

    /// A spell went off: tell the apps. `hits` are the creatures it was
    /// rolled against and whether it took hold.
    pub(crate) fn show_spell(&mut self, by: Option<&str>, spell: &Spell, placed: Option<Placed>, hits: &[(String, bool)]) {
        let from = by.and_then(|b| self.stand(b)).map(|s| s.centre());
        let hit_list: Vec<(String, EffectHit)> = hits
            .iter()
            .filter_map(|(id, hit)| {
                let s = self.stand(id)?;
                let (x, y) = s.centre();
                Some((id.clone(), EffectHit { x, y, size: s.side as f32, missed: !hit }))
            })
            .collect();
        if from.is_none() && hit_list.is_empty() && placed.is_none() {
            return; // not played on the map
        }
        let now_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
        let last = self.effects.last().map(|s| s.effect.seq).unwrap_or(0);
        let harmful = spell.attack || !spell.damage.is_empty() || !spell.save.is_empty();
        let placed = placed.unwrap_or_default();
        self.effects.retain(|s| s.at.elapsed() < FRESH);
        self.effects.push(Shot {
            at: Instant::now(),
            map: self.campaign.map.id.clone(),
            by: by.map(str::to_string),
            targets: hit_list.iter().map(|(id, _)| id.clone()).collect(),
            from_caster: starts_at_caster(spell),
            effect: SpellEffect {
                seq: now_ms.max(last + 1),
                spell: spell.id.clone(),
                look: look_of(spell).to_string(),
                from,
                touch: !harmful || Reach::parse(&spell.range).melee > 0,
                hits: hit_list.into_iter().map(|(_, h)| h).collect(),
                cells: placed.cells,
                origin: placed.origin,
                picture: !spell.picture.is_empty(),
            },
        });
    }

    /// The spells that just went off, as far as this viewer sees them:
    /// `sees` a token, `sees_cell` a square.
    pub(crate) fn effects_for(&self, dm: bool, sees: impl Fn(&str) -> bool, sees_cell: impl Fn(Pos) -> bool) -> Vec<SpellEffect> {
        let fresh = self.effects.iter().filter(|s| s.at.elapsed() < FRESH && s.map == self.campaign.map.id);
        fresh
            .filter_map(|s| {
                let mut e = s.effect.clone();
                if dm {
                    return Some(e);
                }
                let caster = s.by.as_deref().is_some_and(&sees);
                e.hits = e.hits.into_iter().zip(&s.targets).filter(|(_, id)| sees(id)).map(|(h, _)| h).collect();
                e.cells.retain(|c| sees_cell(*c));
                if !caster {
                    e.from = None;
                    e.picture = false;
                    // a cone points straight back at who cast it
                    if s.from_caster && !e.cells.is_empty() {
                        let n = e.cells.len() as f32;
                        e.origin = (e.cells.iter().map(|c| c.x as f32 + 0.5).sum::<f32>() / n, e.cells.iter().map(|c| c.y as f32 + 0.5).sum::<f32>() / n);
                    }
                }
                (e.from.is_some() || !e.hits.is_empty() || !e.cells.is_empty()).then_some(e)
            })
            .collect()
    }
}

// ---- spells that stay -------------------------------------------------------

/// The area of a spell that stays on the map. Its squares aren't kept: they
/// are worked out from where it was put, so a door opened lets it through.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Lasting {
    pub id: u64,
    /// The spell's id and name.
    pub spell: String,
    pub name: String,
    /// Its caster's combatant.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub by: String,
    /// It ends with its caster's concentration.
    #[serde(default)]
    pub concentration: bool,
    /// Rounds left, counted at the start of its caster's turn; unset, it
    /// stays until it is ended.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rounds_left: Option<u32>,
    /// Its rounds are counted on this one's turn (a lair's, initiative 20).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub clock: String,
    /// It starts at its caster and goes where they go.
    #[serde(default)]
    pub follows: bool,
    pub aim: Aim,
    /// Where its caster stood when last seen on the map.
    #[serde(default)]
    pub stand: Stand,
    /// The slot it was cast with, its save DC and its caster's ability
    /// modifier: what it does to whoever is caught in it later.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub slot: u32,
    #[serde(default, skip_serializing_if = "is_zero_i")]
    pub dc: i32,
    #[serde(default, skip_serializing_if = "is_zero_i")]
    pub ability_mod: i32,
    /// Combatants it leaves alone (Spirit Guardians: the party its caster
    /// could see).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub spared: Vec<String>,
    /// Combatants it has hurt this turn: once a turn each.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub struck: Vec<String>,
    /// It goes at the end of its caster's turn, not the start.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub until_turn_end: bool,
    /// Squares a wind has cleared of it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cleared: Vec<Pos>,
    /// Turns the day's wind has blown on it.
    #[serde(default, skip_serializing_if = "no_turns")]
    pub blown: u32,
}

fn no_turns(n: &u32) -> bool {
    *n == 0
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

fn is_zero_i(n: &i32) -> bool {
    *n == 0
}

/// A spell that stays, as a viewer sees it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LastingView {
    pub id: u64,
    /// Empty when the viewer can't see who cast it, or isn't to know.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub spell: String,
    /// One of [`LOOKS`].
    pub look: String,
    pub cells: Vec<Pos>,
    pub origin: (f32, f32),
    /// For its caster and the DM.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rounds_left: Option<u32>,
    /// The viewer cast it (the DM: always), so they can end it.
    #[serde(default)]
    pub mine: bool,
    /// They can put it somewhere else, or turn it.
    #[serde(default)]
    pub moves: bool,
}

/// How many rounds (of 6 seconds) a spell lasts: `None` when it doesn't say
/// in minutes ("until dispelled").
pub fn rounds(spell: &Spell) -> Option<u32> {
    let d = spell.duration.to_lowercase();
    let mut words = d.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).peekable();
    while let Some(w) = words.next() {
        let (Ok(n), Some(unit)) = (w.parse::<u32>(), words.peek()) else { continue };
        let each = [("round", 1), ("minute", 10), ("hour", 600), ("day", 14400)].iter().find(|(u, _)| unit.starts_with(u));
        if let Some((_, k)) = each {
            return Some(n.saturating_mul(*k));
        }
    }
    None
}

/// "7 rounds", "42 rounds (5 min)", "about 2 h".
pub fn time_left(rounds: u32) -> String {
    match rounds {
        1 => "1 round".into(),
        0..=10 => format!("{rounds} rounds"),
        11..=599 => format!("{rounds} rounds ({} min)", rounds.div_ceil(10)),
        _ => format!("about {} h", (rounds + 300) / 600),
    }
}

/// Its area stays on the map: the spell says so (`stays`), or it has an area,
/// lasts, and its text is about being in the place rather than about
/// whoever was there when it was cast.
pub fn stays(spell: &Spell) -> bool {
    if area_of(spell).is_none() {
        return false;
    }
    if let Some(s) = spell.stays {
        return s;
    }
    if hail(spell) {
        return true;
    }
    let time = spell.duration.to_lowercase();
    if time.trim().is_empty() || time.contains("instant") || time.contains("round") || time.contains("trigger") {
        return false;
    }
    let (shape, own) = (spell.area.as_ref().map(|a| a.shape.as_str()).unwrap_or(""), starts_at_caster(spell));
    if shape == "cone" || (shape == "line" && own) {
        // breathed or shot out once, or again each turn
        return false;
    }
    let text = spell.description.to_lowercase();
    let says = |list: &[&str]| list.iter().any(|w| text.contains(w));
    let place = says(&["enters", "enter the", "starts its turn", "start its turn", "starting its turn", "difficult terrain", "obscured", "entirely inside", "while in the", "while inside", "within the area", "in the area for the first time", "moves with you", "centered on you"]);
    // charms and curses on creatures ask for a save once and leave the place alone
    let on_creatures = matches!(spell.school.to_lowercase().as_str(), "enchantment" | "illusion") || says(&["creatures of your choice in a", "each creature in a", "each object in a"]);
    // something its caster throws each turn (Melf's meteors)
    let thrown = own && !spell.damage.is_empty();
    place || !(on_creatures || thrown)
}

/// Over at once, but the ground stays hard going until the end of its
/// caster's next turn (Ice Storm).
fn hail(spell: &Spell) -> bool {
    spell.act.is_none() && spell.description.to_lowercase().contains("difficult terrain until the end of your next turn")
}

/// Its caster can put it somewhere else later (Moonbeam), or turn it (Gust
/// of Wind).
pub fn moves(spell: &Spell) -> bool {
    if starts_at_caster(spell) {
        return turns(spell);
    }
    let text = spell.description.to_lowercase();
    ["you can move", "action to move", "to move the", "can move it", "move it up to", "away from you at the start", "directly away from you"].iter().any(|w| text.contains(w))
}

impl World {
    /// Combatants wherever they are: here, or waiting on another map.
    pub(crate) fn anyone(&self, id: &str) -> Option<&Combatant> {
        let c = &self.campaign;
        c.encounter.find(id).or_else(|| c.map.parked.iter().chain(c.maps.iter().flat_map(|m| &m.parked)).find(|x| x.id == id))
    }

    /// Its caster still holds it.
    fn held(&self, l: &Lasting, waiting: &[Combatant]) -> bool {
        if !l.concentration {
            return true;
        }
        let Some(c) = waiting.iter().find(|c| c.id == l.by).or_else(|| self.anyone(&l.by)) else { return false };
        // a player's character: marked so on the map and on its sheet
        let on = |list: &[String]| list.iter().any(|x| x == "concentrating");
        let marked = match &c.kind {
            CombatantKind::Pc { id } => on(&c.conditions) && self.campaign.character(id).is_none_or(|ch| on(&ch.conditions)),
            _ => true,
        };
        c.concentrating_on == l.name && marked && !out_cold(c)
    }

    /// Its area now.
    pub(crate) fn lasting_area(&self, l: &Lasting) -> Option<Placed> {
        let spell = &self.spell_laid(l)?;
        let stand = self.stand(&l.by).unwrap_or(l.stand);
        let mut placed = place(spell, stand, &l.aim, &self.campaign.map, self.campaign.settings.distance_rule)?;
        if !l.cleared.is_empty() {
            placed.cells.retain(|c| !l.cleared.contains(c));
        }
        // along the walls, not all the way there
        Some(match spell.act.as_ref().and_then(|a| a.walls) {
            Some((far, reach)) => Placed { cells: self.by_the_walls(stand, far, reach), ..placed },
            None => placed,
        })
    }

    /// A spell was cast: end what its caster held before, and leave its area
    /// on the map when it stays.
    pub(crate) fn lay_spell(&mut self, by: Option<&str>, spell: &Spell, aim: Option<&Aim>, cast: (u32, i32, i32)) {
        if let Some(b) = by.filter(|_| spell.concentration) {
            let maps = std::iter::once(&mut self.campaign.map).chain(self.campaign.maps.iter_mut());
            maps.for_each(|m| m.lasting.retain(|l| !(l.concentration && l.by == b)));
        }
        let (Some(aim), Some(by)) = (aim, by) else { return };
        let Some(stand) = self.stand(by).filter(|_| stays(spell)) else { return };
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
        let last = std::iter::once(&self.campaign.map).chain(&self.campaign.maps).flat_map(|m| &m.lasting).map(|l| l.id).max().unwrap_or(0);
        let spared = self.spared_by(by, spell);
        let id = now.max(last + 1);
        self.campaign.map.lasting.push(Lasting {
            id,
            spell: spell.id.clone(),
            name: spell.name.clone(),
            by: by.to_string(),
            concentration: spell.concentration,
            rounds_left: rounds(spell).or(hail(spell).then_some(1)),
            until_turn_end: hail(spell) || spell.act.as_ref().is_some_and(|a| a.here && a.my_turn),
            clock: self.clock_of(by, spell),
            follows: starts_at_caster(spell),
            aim: *aim,
            stand,
            slot: cast.0,
            dc: cast.1,
            ability_mod: cast.2,
            spared,
            struck: Vec::new(),
            cleared: Vec::new(),
            blown: 0,
        });
        self.areas_meet(id);
    }

    /// Take away the spells nobody holds any more. Runs with every change.
    pub(crate) fn settle_spells(&mut self) {
        // someone at 0 hit points can't concentrate
        let lost: Vec<String> = self.campaign.encounter.combatants.iter().filter(|c| out_cold(c) && !c.concentrating_on.is_empty()).map(|c| c.id.clone()).collect();
        for id in lost {
            self.drop_concentration(&id);
        }
        // nor can a raging barbarian: starting a rage ends it
        let raging: Vec<(String, String)> = self
            .campaign
            .encounter
            .combatants
            .iter()
            .filter(|c| !c.concentrating_on.is_empty() || c.conditions.iter().any(|x| x == "concentrating"))
            .filter(|c| matches!(&c.kind, CombatantKind::Pc { id } if self.is_raging(id)))
            .map(|c| (c.id.clone(), c.name.clone()))
            .collect();
        for (id, name) in raging {
            self.drop_concentration(&id);
            self.campaign.log(format!("{name} rages: their concentration ends"));
        }
        // (out of a fight too)
        for ch in self.campaign.characters.iter_mut().filter(|c| c.conditions.iter().any(|x| x == "raging")) {
            ch.conditions.retain(|x| x != "concentrating");
        }
        // nor can someone incapacitated: it ends, and the log says why
        let held: Vec<(String, String)> = self
            .campaign
            .encounter
            .combatants
            .iter()
            .filter(|c| !c.concentrating_on.is_empty() || c.conditions.iter().any(|x| x == "concentrating"))
            .filter_map(|c| {
                let pc = match &c.kind {
                    CombatantKind::Pc { id } => self.campaign.character(id).map(|ch| ch.conditions.clone()).unwrap_or_default(),
                    _ => Vec::new(),
                };
                INCAPACITATING.iter().find(|k| c.conditions.iter().chain(&pc).any(|x| x.eq_ignore_ascii_case(k))).map(|k| (c.id.clone(), k.to_string()))
            })
            .collect();
        for (id, why) in held {
            self.lose_concentration(&id, &why);
        }
        self.death_clouds();
        let stands: Vec<(String, Stand)> = self.campaign.map.lasting.iter().filter_map(|l| Some((l.by.clone(), self.stand(&l.by)?))).collect();
        for l in &mut self.campaign.map.lasting {
            if let Some((_, s)) = stands.iter().find(|(b, _)| *b == l.by) {
                l.stand = *s;
            }
        }
        let gone: Vec<Lasting> = self.campaign.map.lasting.iter().filter(|l| !self.held(l, &[])).cloned().collect();
        for l in &gone {
            self.campaign.map.lasting.retain(|x| x.id != l.id);
            self.say_ended(l);
        }
        for i in 0..self.campaign.maps.len() {
            let m = &self.campaign.maps[i];
            if !m.lasting.is_empty() {
                let keep: Vec<Lasting> = m.lasting.iter().filter(|l| self.held(l, &m.parked)).cloned().collect();
                self.campaign.maps[i].lasting = keep;
            }
        }
    }

    fn say_ended(&mut self, l: &Lasting) {
        self.say_over(&l.by, &l.name);
    }

    /// Tell the table that this one's spell is over; only the DM when its
    /// caster or the spell itself is hidden from the players.
    fn say_over(&mut self, by: &str, spell: &str) {
        let who = self.anyone(by).map(|c| (c.name.clone(), c.visible));
        let known = self.library.spells.values().any(|s| s.name == spell && !s.hidden);
        match who {
            Some((name, true)) if known => self.campaign.say(&name, format!("{spell} ends"), "spell"),
            _ => self.campaign.log(format!("{spell} ends")),
        }
    }

    /// Who is concentrating, and on what: combatant id, name, spell (empty
    /// when only the condition is set).
    pub fn concentrating(&self) -> Vec<(String, String, String)> {
        let on = |list: &[String]| list.iter().any(|x| x == "concentrating");
        let holds = |c: &&Combatant| match &c.kind {
            CombatantKind::Pc { id } => on(&c.conditions) && self.campaign.character(id).is_none_or(|ch| on(&ch.conditions)),
            _ => !c.concentrating_on.is_empty() || on(&c.conditions),
        };
        self.campaign.encounter.combatants.iter().filter(holds).map(|c| (c.id.clone(), c.name.clone(), c.concentrating_on.clone())).collect()
    }

    /// The same for a player's character by its id, in a fight or not.
    pub fn pc_end_concentration(&mut self, character_id: &str) -> Result<String, String> {
        if let Some(c) = self.pc_combatant(character_id) {
            return self.end_concentration(&c);
        }
        let ch = self.campaign.character_mut(character_id).ok_or("no such character")?;
        if !ch.conditions.iter().any(|x| x == "concentrating") {
            return Err(format!("{} isn't concentrating", ch.name));
        }
        ch.conditions.retain(|x| x != "concentrating");
        let text = format!("{} stops concentrating", ch.name);
        self.campaign.log(text.clone());
        self.touch();
        Ok(text)
    }

    /// This combatant stops concentrating, at any time, also when it isn't
    /// their turn. What they held ends, on the map or not.
    pub fn end_concentration(&mut self, id: &str) -> Result<String, String> {
        let c = self.campaign.encounter.find(id).ok_or("no such combatant")?;
        let (who, spell) = (c.name.clone(), c.concentrating_on.clone());
        if spell.is_empty() && !c.conditions.iter().any(|x| x == "concentrating") {
            return Err(format!("{who} isn't concentrating"));
        }
        // one on the map is told of when it is taken away
        let told = self.campaign.map.lasting.iter().any(|l| l.concentration && l.by == id);
        self.drop_concentration(id);
        match spell.as_str() {
            _ if told => {}
            "" => self.campaign.log(format!("{who} stops concentrating")),
            s => self.say_over(id, s),
        }
        self.touch();
        Ok(if spell.is_empty() { format!("{who} stops concentrating") } else { format!("{spell} ends") })
    }

    /// A combatant loses concentration for a reason ("stunned", "failed
    /// its save"): the spell ends, and the log says why.
    pub fn lose_concentration(&mut self, id: &str, why: &str) -> String {
        let line = self.lose_concentration_quietly(id, why);
        if !line.is_empty() {
            self.campaign.log(line.clone());
        }
        line
    }

    /// [`Self::lose_concentration`], leaving the log line to the caller.
    pub(crate) fn lose_concentration_quietly(&mut self, id: &str, why: &str) -> String {
        let Some(c) = self.campaign.encounter.find(id) else { return String::new() };
        let (who, spell) = (c.name.clone(), c.concentrating_on.clone());
        let line = if spell.is_empty() { format!("{who} stops concentrating ({why})") } else { format!("{who} stops concentrating on {spell} ({why})") };
        let had = self.campaign.map.lasting.iter().any(|l| l.concentration && l.by == id);
        self.drop_concentration(id);
        if !spell.is_empty() && !had {
            self.say_over(id, &spell);
        }
        line
    }

    /// Damage to a concentrating combatant: a Constitution save against DC
    /// 10 or half the damage, whichever is higher. A character's goes to
    /// their player; a creature's is rolled, and a failure ends the spell.
    /// A note for the damage line.
    pub fn check_concentration(&mut self, id: &str, amount: i32) -> Option<String> {
        let c = self.campaign.encounter.find(id)?.clone();
        if amount <= 0 || out_cold(&c) || (c.concentrating_on.is_empty() && !c.conditions.iter().any(|x| x == "concentrating")) {
            return None;
        }
        if self.power_at(id, "focus").is_some() {
            return None;
        }
        let dc = (amount / 2).max(10);
        let spell = if c.concentrating_on.is_empty() { "a spell".to_string() } else { c.concentrating_on.clone() };
        let call = crate::odds::Call { roll: "save:con", known: true, text: "concentration", ..Default::default() };
        if let CombatantKind::Pc { id: pc } = &c.kind {
            let effect = crate::asks::AskEffect { combatant: id.into(), source: format!("Concentration ({spell})"), kind: "concentration".into(), ..Default::default() };
            if self.ask_for(pc, "save:con", Some(dc), &call, effect).is_some() {
                return Some(format!(" · a DC {dc} concentration save, asked of their player"));
            }
        }
        let o = self.combatant_odds(id, &call);
        let bonus = self.save_bonus(id, "con");
        self.rng.about(format!("{}: concentration save", c.name));
        let (d, dtext) = self.dice_of(id, |w| w.d20_mode(o.mode));
        let total = d + bonus;
        if total >= dc {
            Some(format!(" · concentration save {dtext} {} = {total} against DC {dc}: holds", crate::expr::fmt_bonus(bonus as i64)))
        } else {
            self.lose_concentration(id, &format!("failed a DC {dc} save with {total}"));
            Some(format!(" · concentration save {total} against DC {dc}: {spell} ends"))
        }
    }

    fn drop_concentration(&mut self, id: &str) {
        let mut pc = None;
        if let Some(c) = self.campaign.encounter.find_mut(id) {
            c.concentrating_on.clear();
            c.conditions.retain(|x| x != "concentrating");
            if let CombatantKind::Pc { id } = &c.kind {
                pc = Some(id.clone());
            }
        }
        if let Some(ch) = pc.and_then(|id| self.campaign.character_mut(&id)) {
            ch.conditions.retain(|x| x != "concentrating");
        }
    }

    /// End a spell that stays on the map, and its caster's concentration
    /// with it. `by`: only when this combatant cast it.
    pub fn end_spell(&mut self, id: u64, by: Option<&str>) -> Result<String, String> {
        let l = self.campaign.map.lasting.iter().find(|l| l.id == id).cloned().ok_or("that spell has ended already")?;
        if by.is_some_and(|b| b != l.by) {
            return Err("that isn't your spell".into());
        }
        self.campaign.map.lasting.retain(|x| x.id != id);
        if l.concentration {
            self.drop_concentration(&l.by);
        }
        self.say_ended(&l);
        self.touch();
        Ok(format!("{} ends", l.name))
    }

    /// Put a spell that stays somewhere else, or turn one that starts at its
    /// caster that way. `by`: a player does it, on their turn, with a spell
    /// of theirs that can be moved.
    pub fn move_spell(&mut self, id: u64, to: (f32, f32), by: Option<&str>) -> Result<String, String> {
        let l = self.campaign.map.lasting.iter().find(|l| l.id == id).cloned().ok_or("that spell has ended")?;
        let spell = self.spell_laid(&l).ok_or("no such spell")?;
        if let Some(b) = by {
            if b != l.by {
                return Err("that isn't your spell".into());
            }
            if !moves(&spell) {
                return Err(format!("{} can't be moved", l.name));
            }
            self.can_act(b)?;
        }
        let mut aim = l.aim;
        if l.follows {
            if !turns(&spell) {
                return Err(format!("{} goes where its caster goes", l.name));
            }
            let (cx, cy) = self.stand(&l.by).unwrap_or(l.stand).centre();
            aim.angle = (to.1 - cy).atan2(to.0 - cx);
        } else {
            (aim.x, aim.y) = (to.0.floor() as i32, to.1.floor() as i32);
            if !self.campaign.map.in_bounds(aim.x, aim.y) {
                return Err("that is off the map".into());
            }
        }
        if let Some(x) = self.campaign.map.lasting.iter_mut().find(|x| x.id == id) {
            x.aim = aim;
            x.cleared.clear();
        }
        self.areas_meet(id);
        self.touch();
        Ok(format!("{} moves", l.name))
    }

    /// The turn just came to `current()`: a round less for the spells it
    /// cast (`back`: the turn is being taken back, so a round more). Those
    /// of casters no longer here go by the round.
    pub(crate) fn spell_rounds(&mut self, back: bool) {
        if !self.campaign.encounter.active {
            return;
        }
        let Some(now) = self.campaign.encounter.current().map(|c| c.id.clone()) else { return };
        let first = self.campaign.encounter.turn == 0;
        let here: Vec<String> = self.campaign.encounter.combatants.iter().map(|c| c.id.clone()).collect();
        let due = |l: &Lasting| {
            let clock = if l.clock.is_empty() { &l.by } else { &l.clock };
            *clock == now || (first && !here.contains(clock))
        };
        let theirs: Vec<u64> = self.campaign.map.lasting.iter().filter(|l| due(l)).map(|l| l.id).collect();
        self.age_spells(due, if back { -1 } else { 1 });
        self.clouds_move(&theirs, back);
        self.effect_rounds(back);
    }

    /// A rest is an hour or eight gone by for what the character has cast.
    pub(crate) fn spells_after_rest(&mut self, character_id: &str, long: bool) {
        if let Some(by) = self.pc_combatant(character_id) {
            self.age_spells(|l| l.by == by, if long { 4800 } else { 600 });
        }
        let pc = character_id.to_string();
        self.age_effects(move |_, e| e.by_pc == pc, if long { 4800 } else { 600 });
    }

    fn age_spells(&mut self, due: impl Fn(&Lasting) -> bool, rounds: i64) {
        let mut over = Vec::new();
        for l in self.campaign.map.lasting.iter_mut().filter(|l| due(l)) {
            if let Some(n) = &mut l.rounds_left {
                *n = (*n as i64 - rounds).clamp(0, u32::MAX as i64) as u32;
                if *n == 0 && !l.until_turn_end {
                    over.push(l.clone());
                }
            }
        }
        for l in over {
            self.campaign.map.lasting.retain(|x| x.id != l.id);
            if l.concentration {
                self.drop_concentration(&l.by);
            }
            self.say_ended(&l);
        }
    }

    /// The spells that stay, as far as this viewer sees them; `me` is the
    /// viewer's own combatant.
    pub(crate) fn lasting_for(&self, dm: bool, me: Option<&str>, sees: impl Fn(&str) -> bool, sees_cell: impl Fn(Pos, bool) -> bool) -> Vec<LastingView> {
        let list = self.campaign.map.lasting.iter().filter(|l| self.held(l, &[]));
        list.filter_map(|l| {
            let spell = &self.spell_laid(l)?;
            let mut a = self.lasting_area(l)?;
            let (mine, caster) = (dm || me == Some(l.by.as_str()), dm || sees(&l.by));
            if !dm {
                // what surrounds a hidden creature would give it away
                if l.follows && !mine && !self.campaign.encounter.find(&l.by).is_some_and(|c| c.visible) {
                    return None;
                }
                // (fog is seen, though nothing in it is)
                let fog = self.hides(spell);
                a.cells.retain(|c| sees_cell(*c, fog));
                if !caster && l.follows && !a.cells.is_empty() {
                    let n = a.cells.len() as f32;
                    a.origin = (a.cells.iter().map(|c| c.x as f32 + 0.5).sum::<f32>() / n, a.cells.iter().map(|c| c.y as f32 + 0.5).sum::<f32>() / n);
                }
            }
            let known = mine || (caster && !spell.hidden);
            (mine || !a.cells.is_empty()).then(|| LastingView {
                id: l.id,
                name: if known { l.name.clone() } else { String::new() },
                spell: if known { l.spell.clone() } else { String::new() },
                look: look_of(spell).to_string(),
                cells: a.cells,
                origin: a.origin,
                rounds_left: l.rounds_left.filter(|_| mine),
                mine,
                moves: mine && if dm { !l.follows || turns(spell) } else { moves(spell) },
            })
        })
        .collect()
    }
}

/// Down or dead: holds nothing.
/// Conditions no one can concentrate through.
pub const INCAPACITATING: [&str; 5] = ["incapacitated", "paralyzed", "petrified", "stunned", "unconscious"];

fn out_cold(c: &Combatant) -> bool {
    c.is_dead() || (c.hp_max > 0 && c.hp <= 0)
}

/// What a creature casts with.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CreatureMagic {
    pub dc: i32,
    pub attack: i32,
    /// The spells its stat block lists, by id.
    pub spells: Vec<String>,
}

/// Read a creature's spellcasting from its stat block ("spell save DC 17",
/// "+9 to hit with spell attacks", the spells it names); what it doesn't
/// say is worked out from its best mental ability.
pub fn creature_magic(cr: &Creature, lib: &crate::Library) -> CreatureMagic {
    let best = ["int", "wis", "cha"].iter().map(|a| cr.abilities.modifier(a)).max().unwrap_or(0);
    let text: Vec<String> = [&cr.traits, &cr.actions, &cr.bonus_actions, &cr.reactions, &cr.legendary_actions]
        .into_iter()
        .flatten()
        .map(|f| format!("{}. {}", f.name, f.description))
        .filter(|t| {
            let l = t.to_lowercase();
            l.contains("spellcasting") || l.contains("casts ") || l.contains("spell save dc")
        })
        .collect();
    let all = text.join("\n");
    let low = all.to_lowercase();
    let number_after = |word: &str| low.find(word).and_then(|i| low[i + word.len()..].trim_start().split(|c: char| !c.is_ascii_digit()).next().and_then(|n| n.parse::<i32>().ok()));
    let dc = number_after("spell save dc").unwrap_or(8 + cr.proficiency_bonus() + best);
    let attack = low.find("to hit with spell attack").and_then(|i| low[..i].rfind('+').and_then(|p| low[p + 1..i].trim().parse::<i32>().ok())).unwrap_or(dc - 8);
    let mut spells = cr.spells.clone();
    let word = |c: Option<char>| c.is_some_and(|c| c.is_alphabetic());
    for s in lib.spells.values() {
        // names as the block writes them, capitalised or (2014) in lower case
        let named = [(all.as_str(), s.name.clone()), (low.as_str(), s.name.to_lowercase())].iter().enumerate().any(|(i, (t, n))| {
            // lower-case common words ("light", "shield") only count in a list
            t.match_indices(n.as_str()).any(|(at, _)| {
                let (before, after) = (t[..at].chars().next_back(), t[at + n.len()..].chars().next());
                !word(before) && !word(after) && (i == 0 || (t[..at].trim_end().ends_with([',', ':']) && matches!(after, None | Some(',' | '\n' | '.' | ' ' | ';'))))
            })
        });
        if named && !spells.contains(&s.id) {
            spells.push(s.id.clone());
        }
    }
    CreatureMagic { dc, attack, spells }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spell(range: &str, shape: &str, size: u32) -> Spell {
        Spell { range: range.into(), area: Some(Area { shape: shape.into(), size, width: None }), ..Default::default() }
    }
    const ME: Stand = Stand { pos: Pos::new(10, 10), side: 1 };
    fn cells(s: &Spell, aim: Aim, walls: &[Wall]) -> Vec<Pos> {
        let mut m = MapState::new("", 60, 60);
        m.walls = walls.to_vec();
        place(s, ME, &aim, &m, DistanceRule::Chebyshev).unwrap().cells
    }

    #[test]
    fn a_blessing_around_its_caster_can_have_them_in_it() {
        let mut s = spell("Self", "sphere", 10);
        s.description = "Creatures of your choice in that radius glow.".into();
        assert!(cells(&s, Aim::default(), &[]).contains(&ME.pos));
        // not one that hurts, nor one that takes everybody
        s.save = "wis".into();
        assert!(!cells(&s, Aim::default(), &[]).contains(&ME.pos));
        assert!(!cells(&spell("Self", "sphere", 10), Aim::default(), &[]).contains(&ME.pos));
    }

    #[test]
    fn areas_land_where_they_are_aimed() {
        // a 20 ft sphere: 4 squares each way from the corner it is put at
        let ball = cells(&spell("150 feet", "sphere", 20), Aim { x: 30, y: 10, angle: 0.0, way: 0 }, &[]);
        assert_eq!(ball.len(), 64);
        assert!(ball.contains(&Pos::new(26, 6)) && !ball.contains(&Pos::new(25, 10)));
        // a 15 ft cube 3 squares wide around the square pointed at
        let cube = cells(&spell("60 feet", "cube", 15), Aim { x: 5, y: 5, angle: 0.0, way: 0 }, &[]);
        assert_eq!((cube.len(), cube[0], cube[8]), (9, Pos::new(4, 4), Pos::new(6, 6)));
        // one from its caster stands against them
        let wave = cells(&spell("Self (15-foot cube)", "cube", 15), Aim { angle: std::f32::consts::FRAC_PI_2, ..Default::default() }, &[]);
        assert_eq!((wave.len(), wave[0], wave[8]), (9, Pos::new(9, 11), Pos::new(11, 13)));
        // a 30 ft line to the west: 6 squares, the caster's own not among them
        let line = cells(&spell("Self (30-foot line)", "line", 30), Aim { angle: std::f32::consts::PI, ..Default::default() }, &[]);
        assert_eq!(line, (4..10).map(|x| Pos::new(x, 10)).collect::<Vec<_>>());
        // at any angle it stays one square wide, without gaps
        for step in 0..24 {
            let l = cells(&spell("Self (30-foot line)", "line", 30), Aim { angle: step as f32 * 0.26, ..Default::default() }, &[]);
            assert!((4..=8).contains(&l.len()), "{step}: {l:?}");
        }
        // a cone widens
        let cone = cells(&spell("Self (15-foot cone)", "cone", 15), Aim::default(), &[]);
        assert!(cone.contains(&Pos::new(11, 10)) && cone.contains(&Pos::new(13, 11)) && !cone.contains(&Pos::new(10, 10)) && !cone.contains(&Pos::new(9, 10)));
        // a wall lies across its point
        let wall = cells(&spell("120 feet", "line", 60), Aim { x: 20, y: 20, angle: 0.0, way: 0 }, &[]);
        assert!(wall.contains(&Pos::new(15, 20)) && wall.contains(&Pos::new(25, 20)) && wall.iter().all(|c| c.y == 20), "{wall:?}");
    }

    #[test]
    fn walls_stop_an_area_that_doesnt_go_round_corners() {
        let wall = [Wall { x1: 32.0, y1: 0.0, x2: 32.0, y2: 40.0, ..Default::default() }];
        let mut s = spell("150 feet", "sphere", 20);
        assert!(cells(&s, Aim { x: 30, y: 10, angle: 0.0, way: 0 }, &wall).iter().all(|c| c.x < 32));
        // one that spreads goes round the end of a wall, not through one with no gap
        s.description = "The fire spreads around corners.".into();
        assert!(cells(&s, Aim { x: 30, y: 10, angle: 0.0, way: 0 }, &wall).iter().all(|c| c.x < 32));
        let short = [Wall { x1: 32.0, y1: 0.0, x2: 32.0, y2: 10.0, ..Default::default() }];
        assert!(cells(&s, Aim { x: 30, y: 10, angle: 0.0, way: 0 }, &short).iter().any(|c| c.x >= 32 && c.y < 9));
    }

    #[test]
    fn a_spell_looks_like_its_damage_then_its_school() {
        let s = |dt: &str, school: &str| look_of(&Spell { damage_type: dt.into(), school: school.into(), ..Default::default() });
        assert_eq!(s("fire", "evocation"), "fire");
        assert_eq!(s("lightning or thunder", ""), "lightning");
        assert_eq!(s("bludgeoning and cold", ""), "cold");
        assert_eq!(s("piercing", ""), "steel");
        assert_eq!(s("", "abjuration"), "ward");
        assert_eq!(look_of(&Spell { heal: "1d8".into(), school: "evocation".into(), ..Default::default() }), "healing");
    }

    #[test]
    fn the_text_says_what_stays() {
        let s = |range: &str, shape: &str, duration: &str, school: &str, text: &str| Spell { duration: duration.into(), school: school.into(), description: text.into(), ..spell(range, shape, 20) };
        let minute = "Concentration, up to 1 minute";
        let fog = s("120 feet", "sphere", "Concentration, up to 1 hour", "conjuration", "You create a 20-foot-radius sphere of fog.");
        assert!(stays(&fog) && !moves(&fog));
        assert_eq!((rounds(&fog), look_of(&fog)), (Some(600), "mist"));
        assert!(!stays(&s("150 feet", "sphere", "Instantaneous", "evocation", "")));
        assert!(!stays(&s("Self (20-foot cone)", "cone", minute, "illusion", "")));
        assert!(!stays(&s("90 feet", "sphere", minute, "enchantment", "Each creature must succeed on a save or be confused.")));
        assert!(stays(&s("60 feet", "sphere", "10 minutes", "enchantment", "A creature that enters the area can't lie.")));
        assert!(!stays(&s("Touch", "sphere", "Until dispelled or triggered", "abjuration", "")));
        assert_eq!(rounds(&s("Touch", "sphere", "Until dispelled", "abjuration", "")), None);
        let beam = s("120 feet", "cylinder", minute, "evocation", "You can use an action to move the beam up to 60 feet.");
        assert!(stays(&beam) && moves(&beam));
        // what the spell says itself comes first
        let own = Spell { stays: Some(false), animation: "Web".into(), ..fog.clone() };
        assert_eq!((stays(&own), look_of(&own)), (false, "web"));
        assert!(!stays(&Spell { area: None, stays: Some(true), ..fog }));
    }

    /// A mage (held by the DM), a player's wizard and a rat on a field.
    fn table() -> World {
        let mut w = World::default();
        w.campaign.map = MapState::new("Field", 40, 30);
        w.campaign.map.id = "field".into();
        let add = |w: &mut World, id: &str, range: &str, size: u32, text: &str| {
            let s = Spell { id: id.into(), name: id.into(), concentration: true, duration: "Concentration, up to 1 minute".into(), school: "conjuration".into(), description: text.into(), ..spell(range, "sphere", size) };
            w.library.spells.insert(id.into(), s);
        };
        add(&mut w, "fog", "120 feet", 10, "");
        add(&mut w, "halo", "Self (10-foot radius)", 10, "");
        add(&mut w, "beam", "120 feet", 5, "You can use an action to move the beam.");
        w.campaign.characters.push(Character { id: "wiz".into(), name: "Wiz".into(), conditions: vec!["concentrating".into()], ..Default::default() });
        for (id, x) in [("mage", 5), ("wiz", 8), ("rat", 12)] {
            let kind = if id == "wiz" { CombatantKind::Pc { id: "wiz".into() } } else { CombatantKind::Custom };
            let conditions = if id == "wiz" { vec!["concentrating".into()] } else { vec![] };
            w.campaign.encounter.combatants.push(Combatant { id: id.into(), name: id.into(), kind, conditions, hp: 10, hp_max: 10, visible: true, pos: Some(Pos::new(x, 10)), ..Default::default() });
        }
        w
    }
    fn lay(w: &mut World, by: &str, id: &str, x: i32) {
        let s = w.library.spells[id].clone();
        w.campaign.encounter.find_mut(by).unwrap().concentrating_on = s.name.clone();
        w.lay_spell(Some(by), &s, Some(&Aim { x, y: 10, angle: 0.0, way: 0 }), (0, 0, 0));
        w.touch();
    }

    #[test]
    fn a_spell_stays_while_its_caster_holds_it() {
        let mut w = table();
        let dm = |w: &World| w.map_view(&crate::view::Viewer::Dm).lasting;
        lay(&mut w, "mage", "fog", 20);
        assert_eq!(dm(&w)[0].cells.len(), 16);
        // saved with the map
        let text = toml::to_string(&w.campaign.map).unwrap();
        assert_eq!(toml::from_str::<MapState>(&text).unwrap().lasting, w.campaign.map.lasting);
        // another spell held instead: the first ends, and this one goes with its caster
        lay(&mut w, "mage", "halo", 0);
        assert_eq!(dm(&w).iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), ["halo"]);
        let before = dm(&w)[0].cells[0];
        w.move_token("mage", Pos::new(15, 10), false, 0).unwrap();
        assert_eq!(dm(&w)[0].cells[0], Pos::new(before.x + 10, before.y));
        // the DM is asked to clear nothing: at 0 hit points it is gone
        w.campaign.encounter.find_mut("mage").unwrap().hp = 0;
        w.touch();
        assert!(w.campaign.map.lasting.is_empty());
        assert!(w.campaign.encounter.find("mage").unwrap().concentrating_on.is_empty());
        assert!(w.campaign.table.iter().any(|t| t.text == "halo ends"));
        // a player's, dropped by the condition
        lay(&mut w, "wiz", "fog", 20);
        assert_eq!(dm(&w).len(), 1);
        w.campaign.encounter.find_mut("wiz").unwrap().conditions.clear();
        w.touch();
        assert!(w.campaign.map.lasting.is_empty());
        // or unticked on the character's sheet
        w.campaign.encounter.find_mut("wiz").unwrap().conditions.push("concentrating".into());
        lay(&mut w, "wiz", "fog", 20);
        assert_eq!(dm(&w).len(), 1);
        w.campaign.character_mut("wiz").unwrap().conditions.clear();
        assert!(dm(&w).is_empty());
        w.touch();
        assert!(w.campaign.map.lasting.is_empty());
    }

    #[test]
    fn a_spell_runs_out_at_its_casters_turn() {
        let mut w = table();
        w.campaign.encounter.active = true;
        w.campaign.encounter.round = 1;
        lay(&mut w, "mage", "fog", 20);
        let left = |w: &World| w.campaign.map.lasting.first().and_then(|l| l.rounds_left);
        assert_eq!(left(&w), Some(10));
        (0..3).for_each(|_| w.next_turn());
        assert_eq!(left(&w), Some(9));
        w.prev_turn();
        assert_eq!(left(&w), Some(10), "a turn taken back");
        w.next_turn();
        (0..26).for_each(|_| w.next_turn());
        assert_eq!(left(&w), Some(1));
        w.next_turn();
        assert_eq!(left(&w), None);
        assert!(w.campaign.encounter.find("mage").unwrap().concentrating_on.is_empty());
    }

    #[test]
    fn concentration_is_dropped_at_any_time() {
        let mut w = table();
        w.campaign.encounter.active = true;
        w.campaign.encounter.round = 1;
        let ended = |w: &World, what: &str| w.campaign.table.iter().filter(|t| t.text == what).count();
        // one on the map, on someone else's turn
        lay(&mut w, "wiz", "fog", 20);
        assert_ne!(w.campaign.encounter.current().unwrap().id, "wiz");
        assert_eq!(w.concentrating(), [("wiz".to_string(), "wiz".to_string(), "fog".to_string())]);
        w.end_concentration("wiz").unwrap();
        assert!(w.campaign.map.lasting.is_empty() && w.concentrating().is_empty());
        assert!(w.campaign.character("wiz").unwrap().conditions.is_empty());
        assert_eq!(ended(&w, "fog ends"), 1, "told once");
        assert!(w.end_concentration("wiz").is_err());
        // one that was never on the map; the other's spell is left alone
        w.campaign.character_mut("wiz").unwrap().conditions.push("concentrating".into());
        w.campaign.encounter.find_mut("wiz").unwrap().conditions.push("concentrating".into());
        lay(&mut w, "wiz", "halo", 0);
        w.campaign.encounter.find_mut("mage").unwrap().concentrating_on = "beam".into();
        w.end_concentration("mage").unwrap();
        assert_eq!(ended(&w, "beam ends"), 1);
        // one whose caster is hidden isn't told to the players
        w.campaign.encounter.find_mut("rat").unwrap().visible = false;
        w.campaign.encounter.find_mut("rat").unwrap().concentrating_on = "beam".into();
        w.end_concentration("rat").unwrap();
        assert_eq!(ended(&w, "beam ends"), 1);
        assert_eq!(w.campaign.map.lasting.len(), 1);
    }

    #[test]
    fn its_caster_moves_and_ends_it() {
        let mut w = table();
        lay(&mut w, "wiz", "beam", 20);
        let id = w.campaign.map.lasting[0].id;
        let me = crate::view::Viewer::Character("wiz".into());
        let seen = w.map_view(&me).lasting;
        assert!(seen[0].mine && seen[0].moves && seen[0].rounds_left == Some(10));
        assert!(w.move_spell(id, (3.5, 4.5), Some("mage")).is_err());
        w.move_spell(id, (3.5, 4.5), Some("wiz")).unwrap();
        assert!(w.map_view(&me).lasting[0].cells.contains(&Pos::new(3, 4)));
        assert!(w.move_spell(id, (-3.0, 4.5), None).is_err());
        assert!(w.end_spell(id, Some("mage")).is_err());
        w.end_spell(id, Some("wiz")).unwrap();
        assert!(w.map_view(&me).lasting.is_empty());
        assert!(w.campaign.character("wiz").unwrap().conditions.is_empty(), "nothing left to hold");
        // fog can't be moved by a player; the DM can move anything
        w.campaign.character_mut("wiz").unwrap().conditions.push("concentrating".into());
        w.campaign.encounter.find_mut("wiz").unwrap().conditions.push("concentrating".into());
        lay(&mut w, "wiz", "fog", 20);
        let id = w.campaign.map.lasting[0].id;
        assert!(w.move_spell(id, (9.0, 9.0), Some("wiz")).is_err());
        assert!(w.move_spell(id, (9.0, 9.0), None).is_ok());
    }

    #[test]
    fn what_players_are_told_of_a_spell_that_stays() {
        let mut w = table();
        lay(&mut w, "mage", "fog", 20);
        let me = crate::view::Viewer::Character("wiz".into());
        let l = w.map_view(&me).lasting;
        assert!(!l[0].mine && l[0].rounds_left.is_none() && l[0].name == "fog");
        // a hidden caster: the fog is there, not whose or what
        w.campaign.encounter.find_mut("mage").unwrap().visible = false;
        let l = w.map_view(&me).lasting;
        assert!(l[0].name.is_empty() && l[0].spell.is_empty() && l[0].cells.len() == 16);
        // and what surrounds it would give it away
        lay(&mut w, "mage", "halo", 0);
        assert!(w.map_view(&me).lasting.is_empty());
        assert_eq!(w.map_view(&crate::view::Viewer::Dm).lasting.len(), 1);
    }

    #[test]
    fn spells_on_another_map_wait_there() {
        let mut w = table();
        w.campaign.maps.push(MapState { id: "cave".into(), ..MapState::new("Cave", 20, 20) });
        lay(&mut w, "mage", "fog", 20);
        lay(&mut w, "wiz", "halo", 0);
        w.campaign.switch_map("cave", |_| 1);
        w.touch();
        assert_eq!(w.campaign.map.lasting.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), ["halo"], "goes along with its caster");
        let field = |w: &World| w.campaign.maps.iter().find(|m| m.id == "field").unwrap().lasting.len();
        assert_eq!(field(&w), 1, "the mage stayed behind, holding its fog");
        w.campaign.switch_map("field", |_| 1);
        w.touch();
        assert_eq!(w.map_view(&crate::view::Viewer::Dm).lasting.len(), 2);
        // whoever held it is gone
        w.campaign.encounter.remove("mage");
        w.touch();
        assert_eq!(w.campaign.map.lasting.len(), 1);
    }

    #[test]
    fn a_stat_block_says_what_a_creature_casts() {
        let mut lib = crate::Library::default();
        for (id, name) in [("hold_person", "Hold Person"), ("light", "Light"), ("fireball", "Fireball")] {
            lib.spells.insert(id.into(), Spell { id: id.into(), name: name.into(), ..Default::default() });
        }
        let cr = Creature { actions: vec![Feature { name: "Spellcasting".into(), description: "It casts one of these, needing no light to see (spell save DC 17, +9 to hit with spell attacks):\nAt will: Hold Person".into(), ..Default::default() }], ..Default::default() };
        assert_eq!(creature_magic(&cr, &lib), CreatureMagic { dc: 17, attack: 9, spells: vec!["hold_person".into()] });
        let old = Creature { traits: vec![Feature { name: "Spellcasting".into(), description: "Cantrips (at will): light, mage hand\n3rd level: fireball".into(), ..Default::default() }], ..Default::default() };
        assert_eq!(creature_magic(&old, &lib).spells.len(), 2);
    }
}
