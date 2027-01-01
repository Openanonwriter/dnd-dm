//! What the map means in a fight: cover between an attacker and its target,
//! opportunity attacks when a creature leaves an enemy's reach, and the
//! Dodge and Disengage actions.

use crate::grid::Pos;
use crate::model::{Combatant, CombatantKind, Seg};
use crate::play::{ActionResult, AttackOpts, RollMode};
use crate::range::Reach;
use crate::vision::segments_cross;
use crate::World;
use serde::{Deserialize, Serialize};

/// How much of a target something stands in front of.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Cover {
    #[default]
    None,
    /// +2 to AC and Dexterity saves.
    Half,
    /// +5 to AC and Dexterity saves.
    ThreeQuarters,
    /// It can't be targeted.
    Total,
}

impl Cover {
    pub fn bonus(self) -> i32 {
        match self {
            Cover::Half => 2,
            Cover::ThreeQuarters => 5,
            _ => 0,
        }
    }

    /// "half cover", for the log.
    pub fn name(self) -> &'static str {
        match self {
            Cover::None => "no cover",
            Cover::Half => "half cover",
            Cover::ThreeQuarters => "three-quarters cover",
            Cover::Total => "total cover",
        }
    }

    /// "½", for a button.
    pub fn short(self) -> &'static str {
        match self {
            Cover::None => "",
            Cover::Half => "½ cover",
            Cover::ThreeQuarters => "¾ cover",
            Cover::Total => "total cover",
        }
    }
}

/// Props solid enough to hide behind.
pub const SOLID_PROPS: [&str; 11] = ["barrel", "crate", "table", "chest", "pillar", "statue", "altar", "boulder", "tree", "bookshelf", "well"];

/// A creature leaving an enemy's reach: the enemy may use its reaction to
/// attack. It lapses when the next turn starts.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Opportunity {
    pub id: u64,
    /// The combatant who may attack, and the one leaving.
    pub by: String,
    pub against: String,
    #[serde(default)]
    pub by_name: String,
    #[serde(default)]
    pub against_name: String,
    /// Where the one leaving was as it left: the attack is made there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<Pos>,
}

/// What a player's phone needs to know for a fight beyond the map: the
/// opportunity attacks they may take, the cover of each target, and what
/// they have used this round.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Tactics {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub opportunities: Vec<Opportunity>,
    /// Target combatant id and its cover from them ("½ cover").
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cover: Vec<(String, String)>,
    #[serde(default)]
    pub reaction_used: bool,
    #[serde(default)]
    pub disengaged: bool,
    /// Their last attack missed this one, and Stroke of Luck could make it hit.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub luck: String,
    /// Their last attack rolled a 1 at this one, and Lucky lets them roll again.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub lucky: String,
    /// The hit they just took, and the reactions that may lessen it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hit: Option<crate::passives::Hit>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hit_reactions: Vec<String>,
    /// Who grapples them (a name), and whom they hold (names).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub grappled_by: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub holding: Vec<String>,
    /// Their light shines one way only (a bullseye lantern): they can turn it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cone_light: bool,
    /// Surprised: no move, action or reaction until their first turn ends.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub surprised: bool,
    /// Hidden from these (names), after the Hide action.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hidden_from: Vec<String>,
    /// A spell being cast that they could counter.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub counter: Option<crate::counter::CounterOffer>,
    /// How they move now (climb, swim, squeeze, fly; empty: walking), and whether they could fly.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub move_mode: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub can_fly: bool,
    /// Looking away from every gaze.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub averting: bool,
    /// Witch Sight: who within 30 feet is not what they seem.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub true_forms: Vec<String>,
    /// The slots they could spend on Dispel Magic at a spell's area.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dispel: Vec<u32>,
    /// Their mount's name, and the feet it can still move this turn.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub riding: String,
    #[serde(default)]
    pub mount_left: u32,
    /// Alchemist's fire burns on them.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub burning: bool,
    /// Rounds of air left while holding their breath or suffocating.
    #[serde(default)]
    pub breath: u32,
}

/// A segment between two points crosses this square (shrunk a little, so
/// that grazing a corner doesn't count).
fn crosses_square(a: (f32, f32), b: (f32, f32), p: Pos) -> bool {
    let (x0, y0, x1, y1) = (p.x as f32 + 0.1, p.y as f32 + 0.1, p.x as f32 + 0.9, p.y as f32 + 0.9);
    let inside = |q: (f32, f32)| q.0 > x0 && q.0 < x1 && q.1 > y0 && q.1 < y1;
    if inside(a) || inside(b) {
        return true;
    }
    let edges = [((x0, y0), (x1, y0)), ((x1, y0), (x1, y1)), ((x1, y1), (x0, y1)), ((x0, y1), (x0, y0))];
    edges.iter().any(|(q, q2)| segments_cross(a, b, *q, *q2))
}

/// The corners of a space of `side` squares at `p`, a little inside so a
/// wall along its edge doesn't block every line.
fn corners(p: Pos, side: i32) -> [(f32, f32); 4] {
    let (x0, y0) = (p.x as f32 + 0.05, p.y as f32 + 0.05);
    let (x1, y1) = (p.x as f32 + side as f32 - 0.05, p.y as f32 + side as f32 - 0.05);
    [(x0, y0), (x1, y0), (x0, y1), (x1, y1)]
}

/// Cover from walls along lines from `from` (points to choose the best
/// of) to the four corners of a target's space: one or two lines blocked
/// is half cover, three is three-quarters, all four total. Windows give
/// three-quarters at most.
fn wall_cover(from: &[(f32, f32)], to: [(f32, f32); 4], solid: &[Seg], windows: &[Seg]) -> Cover {
    let blocked = |a: (f32, f32), b: (f32, f32), segs: &[Seg]| segs.iter().any(|s| segments_cross(a, b, s.a, s.b));
    from.iter()
        .map(|a| {
            let hard = to.iter().filter(|b| blocked(*a, **b, solid)).count();
            let any = to.iter().filter(|b| blocked(*a, **b, solid) || blocked(*a, **b, windows)).count();
            match (hard, any) {
                (4, _) => Cover::Total,
                (_, 3) | (_, 4) => Cover::ThreeQuarters,
                (_, 1) | (_, 2) => Cover::Half,
                _ => Cover::None,
            }
        })
        .min()
        .unwrap_or_default()
}

impl World {
    /// The map counts in a fight here: tokens on a map with squares, and
    /// ranges enforced.
    fn map_counts(&self, a: &Combatant, t: &Combatant) -> bool {
        let map = &self.campaign.map;
        self.campaign.settings.enforce_range && map.width > 0 && !map.cells.is_empty() && a.pos.is_some() && t.pos.is_some()
    }

    fn side_of(&self, c: &Combatant) -> i32 {
        self.library.rules.size_squares(&c.size).max(1) as i32
    }

    /// The cover `target` has from `attacker`: walls and windows by the
    /// corner lines, and half cover from a creature or a solid prop in
    /// the way. `None` without tokens on a map.
    pub fn cover_between(&self, attacker: &str, target: &str) -> Cover {
        let e = &self.campaign.encounter;
        let (Some(a), Some(t)) = (e.find(attacker), e.find(target)) else { return Cover::None };
        if attacker == target || !self.map_counts(a, t) {
            return Cover::None;
        }
        let (ap, tp) = (a.pos.unwrap(), t.pos.unwrap());
        let (sa, st) = (self.side_of(a), self.side_of(t));
        let from: Vec<(f32, f32)> = crate::grid::footprint(ap, sa as u32).into_iter().flat_map(|p| corners(p, 1)).collect();
        let mut cover = self.walls_between(&from, corners(tp, st));
        if cover < Cover::Half {
            let centre = |p: Pos, s: i32| (p.x as f32 + s as f32 / 2.0, p.y as f32 + s as f32 / 2.0);
            if self.something_between(centre(ap, sa), centre(tp, st), &[attacker, target]) {
                cover = Cover::Half;
            }
        }
        cover
    }

    /// The cover a creature has from a point (where a spell bursts).
    pub fn cover_from_point(&self, point: (f32, f32), target: &str) -> Cover {
        let Some(t) = self.campaign.encounter.find(target) else { return Cover::None };
        let map = &self.campaign.map;
        if !self.campaign.settings.enforce_range || map.width == 0 || map.cells.is_empty() {
            return Cover::None;
        }
        let Some(tp) = t.pos else { return Cover::None };
        let st = self.side_of(t);
        let mut cover = self.walls_between(&[point], corners(tp, st));
        if cover == Cover::Total {
            // the area itself already stops at walls; whatever it reached isn't hidden
            cover = Cover::ThreeQuarters;
        }
        let centre = (tp.x as f32 + st as f32 / 2.0, tp.y as f32 + st as f32 / 2.0);
        if cover < Cover::Half && self.something_between(point, centre, &[target]) {
            cover = Cover::Half;
        }
        cover
    }

    fn walls_between(&self, from: &[(f32, f32)], to: [(f32, f32); 4]) -> Cover {
        let map = &self.campaign.map;
        let solid = map.sight_blockers();
        let windows: Vec<Seg> = map.walls.iter().filter(|w| w.blocks_move() && !w.blocks_sight()).map(|w| Seg { a: (w.x1, w.y1), b: (w.x2, w.y2) }).collect();
        wall_cover(from, to, &solid, &windows)
    }

    /// A creature (standing) or a solid prop on the line between two points.
    fn something_between(&self, a: (f32, f32), b: (f32, f32), not: &[&str]) -> bool {
        let rules = &self.library.rules;
        let creature = self.campaign.encounter.combatants.iter().filter(|c| !not.contains(&c.id.as_str()) && c.hp > 0 && c.trap.is_empty()).any(|c| crate::grid::combatant_footprint(c, rules).into_iter().any(|p| crosses_square(a, b, p)));
        let prop = self.campaign.map.props.iter().filter(|p| SOLID_PROPS.contains(&p.kind.as_str())).any(|p| crosses_square(a, b, Pos::new(p.x.floor() as i32, p.y.floor() as i32)));
        creature || prop
    }

    // ---- reach and opportunity attacks ------------------------------------

    /// How far a combatant's melee attacks reach, in feet; 0 with none.
    pub fn melee_reach(&self, c: &Combatant) -> u32 {
        match &c.kind {
            CombatantKind::Pc { id } => self.sheet(id).map(|s| s.attacks.iter().map(|a| a.reach.melee).max().unwrap_or(5)).unwrap_or(5),
            CombatantKind::Creature { template } => self.library.creatures.get(template).map(|cr| cr.actions.iter().filter_map(|a| a.attack.as_ref()).map(|a| Reach::parse(&a.reach).melee).max().unwrap_or(0)).unwrap_or(0),
            CombatantKind::Custom => 5,
        }
    }

    /// `mover` went along these squares (where it started first): each
    /// enemy whose reach it left may make an opportunity attack. Only on
    /// the mover's own turn (being pushed provokes nothing).
    pub(crate) fn offer_opportunities(&mut self, mover: &str, path: &[Pos]) {
        let e = &self.campaign.encounter;
        if !e.active || !self.campaign.settings.opportunity_attacks || path.len() < 2 || e.current().is_none_or(|c| c.id != mover && c.riding != mover) {
            return;
        }
        let Some(m) = e.find(mover).cloned() else { return };
        let has = |c: &Combatant, k: &str| c.conditions.iter().any(|x| x.eq_ignore_ascii_case(k));
        if m.disengaged || (!self.campaign.settings.sight_matters && has(&m, "invisible") && !has(&m, "outlined")) {
            return;
        }
        let rules = &self.library.rules;
        let rule = self.campaign.settings.distance_rule;
        let mut offers = Vec::new();
        for o in e.combatants.iter().filter(|o| o.id != m.id && o.pos.is_some() && !o.reaction_used) {
            if crate::optional_rules::side(o) == crate::optional_rules::side(&m) || crate::optional_rules::out_of_it(o) || e.opportunities.iter().any(|x| x.by == o.id && x.against == m.id) {
                continue;
            }
            let reach = self.melee_reach(o) as i32;
            if reach == 0 {
                continue;
            }
            let near = |p: Pos| {
                let mut at = m.clone();
                at.pos = Some(p);
                crate::grid::combatant_distance_ft(o, &at, rules, rule).is_some_and(|d| d <= reach)
            };
            // only against someone it sees as it leaves
            let sees = |p: Pos| {
                let mut at = m.clone();
                at.pos = Some(p);
                !self.campaign.settings.sight_matters || self.cant_see_at(o, &at).is_none()
            };
            if let Some(w) = path.windows(2).find(|w| near(w[0]) && !near(w[1])).filter(|w| sees(w[0])) {
                offers.push((o.id.clone(), o.name.clone(), w[0]));
            }
        }
        for (by, by_name, at) in offers {
            let id = self.campaign.encounter.opportunities.iter().map(|x| x.id).max().unwrap_or(0) + 1;
            self.campaign.log(format!("{by_name} may make an opportunity attack as {} leaves its reach", m.name));
            self.campaign.encounter.opportunities.push(Opportunity { id, by, against: m.id.clone(), by_name, against_name: m.name.clone(), at: Some(at) });
        }
    }

    /// A creature takes its opportunity attack with one of its stat block's
    /// attacks (for the DM).
    pub fn take_opportunity(&mut self, id: u64, action: usize) -> Result<ActionResult, String> {
        let o = self.campaign.encounter.opportunities.iter().find(|x| x.id == id).cloned().ok_or("that chance has passed")?;
        self.reaction_check(&o.by)?;
        let mut r = self.as_it_left(&o, |w| w.creature_attack(&o.by, action, &o.against, RollMode::Normal))?;
        self.spend_reaction(&o.by);
        self.campaign.encounter.opportunities.retain(|x| x.id != id);
        r.text = format!("opportunity attack · {}", r.text);
        self.touch();
        Ok(r)
    }

    /// The one who could attack lets the chance go.
    pub fn let_opportunity_go(&mut self, id: u64) {
        self.campaign.encounter.opportunities.retain(|x| x.id != id);
        self.touch();
    }

    /// The offers a player's character has now.
    pub fn opportunities_for(&self, character: &str) -> Vec<Opportunity> {
        let Some(cid) = self.pc_combatant(character) else { return Vec::new() };
        // not against one they can't see (invisible, hidden): that would give it away
        let viewer = crate::view::Viewer::Character(character.to_string());
        self.campaign.encounter.opportunities.iter().filter(|o| o.by == cid).filter(|o| self.campaign.encounter.find(&o.against).is_none_or(|m| !self.unseen_by(m, &viewer))).cloned().collect()
    }

    /// A player takes an opportunity attack with one of their attacks.
    pub fn pc_opportunity(&mut self, character: &str, id: u64, attack: usize) -> Result<ActionResult, String> {
        let o = self.opportunities_for(character).into_iter().find(|x| x.id == id).ok_or("that chance has passed")?;
        self.pc_attack_with(character, attack, &o.against, RollMode::Normal, AttackOpts { opportunity: id, ..Default::default() })
    }

    /// Run an opportunity attack with the one leaving put back where it
    /// was as it left reach (the attack comes just before it goes).
    pub(crate) fn as_it_left<T>(&mut self, o: &Opportunity, f: impl FnOnce(&mut World) -> T) -> T {
        let now = self.campaign.encounter.find(&o.against).and_then(|c| c.pos);
        if let (Some(at), Some(c)) = (o.at, self.campaign.encounter.find_mut(&o.against)) {
            c.pos = Some(at);
        }
        self.opportunity_now = true;
        let r = f(self);
        self.opportunity_now = false;
        if let Some(c) = self.campaign.encounter.find_mut(&o.against) {
            c.pos = now;
        }
        r
    }

    pub(crate) fn spend_reaction(&mut self, combatant: &str) {
        if let Some(c) = self.campaign.encounter.find_mut(combatant) {
            c.reaction_used = true;
        }
        self.campaign.encounter.opportunities.retain(|x| x.by != combatant);
    }

    // ---- Dodge and Disengage ---------------------------------------------

    /// The Dodge action, for anyone (the DM's tracker): until its next turn,
    /// attacks against it have disadvantage and its Dexterity saves advantage.
    pub fn take_dodge(&mut self, combatant: &str) -> Result<String, String> {
        self.can_act(combatant)?;
        let name = self.campaign.encounter.find(combatant).map(|c| c.name.clone()).ok_or("no such combatant")?;
        self.add_condition(combatant, "dodging");
        self.campaign.say(&name, "takes the Dodge action", "turn");
        self.touch();
        Ok(format!("{name} dodges"))
    }

    /// The Disengage action: its movement provokes no opportunity attacks
    /// for the rest of the turn.
    pub fn take_disengage(&mut self, combatant: &str) -> Result<String, String> {
        self.can_act(combatant)?;
        let c = self.campaign.encounter.find_mut(combatant).ok_or("no such combatant")?;
        c.disengaged = true;
        let name = c.name.clone();
        self.campaign.say(&name, "takes the Disengage action", "turn");
        self.touch();
        Ok(format!("{name} disengages"))
    }

    pub(crate) fn my_turn(&self, character: &str) -> Result<String, String> {
        let cid = self.pc_combatant(character).ok_or("you are not in the fight")?;
        if !self.campaign.encounter.active || self.campaign.encounter.current().is_none_or(|c| c.id != cid) {
            return Err("it is not your turn".into());
        }
        Ok(cid)
    }

    /// A player dodges, on their turn.
    pub fn pc_dodge(&mut self, character: &str) -> Result<String, String> {
        let cid = self.my_turn(character)?;
        self.costing(&cid.clone(), crate::turn_budget::Cost::Action, |w| w.take_dodge(&cid))
    }

    /// A player disengages, on their turn.
    pub fn pc_disengage(&mut self, character: &str) -> Result<String, String> {
        let cid = self.my_turn(character)?;
        let cost = self.budget_either(&cid, character)?;
        self.costing(&cid.clone(), cost, |w| w.take_disengage(&cid))
    }

    /// What a player's phone is told for the fight.
    pub fn tactics_for(&self, character: &str) -> Tactics {
        let Some(cid) = self.pc_combatant(character) else { return Tactics::default() };
        let me = self.campaign.encounter.find(&cid);
        let cover = self
            .campaign
            .encounter
            .combatants
            .iter()
            .filter(|c| c.id != cid && !self.unseen_by(c, &crate::view::Viewer::Character(character.to_string())))
            .filter_map(|c| {
                let k = self.cover_between(&cid, &c.id);
                (k != Cover::None).then(|| (c.id.clone(), k.short().to_string()))
            })
            .collect();
        let luck = me.and_then(|c| c.missed.as_ref()).filter(|_| self.uses_left(character, "Stroke of Luck") > 0).map(|(_, t)| self.campaign.encounter.find(t).map(|c| c.name.clone()).unwrap_or_default()).unwrap_or_default();
        let lucky = me.filter(|c| c.rolled_one).and_then(|c| c.missed.as_ref()).map(|(_, t)| self.campaign.encounter.find(t).map(|c| c.name.clone()).unwrap_or_default()).unwrap_or_default();
        let (hit, hit_reactions) = self.hit_reactions(character);
        let grappled_by = me.map(|c| c.grappled_by.clone()).filter(|g| !g.is_empty()).map(|g| self.who_is(&g)).unwrap_or_default();
        let holding = self.holding(&cid).iter().map(|h| self.who_is(h)).collect();
        let hidden_from = me.map(|c| c.hidden_from.iter().map(|h| self.who_is(h)).collect()).unwrap_or_default();
        let riding = me.map(|c| c.riding.clone()).unwrap_or_default();
        Tactics {
            move_mode: me.map(|c| c.move_mode.clone()).unwrap_or_default(),
            can_fly: self.speed_in(&cid, "fly") > 0,
            averting: me.is_some_and(|c| c.averting),
            true_forms: self.true_forms(character),
            dispel: if self.campaign.map.lasting.is_empty() { Vec::new() } else { self.dispel_slots(character) },
            mount_left: if riding.is_empty() { 0 } else { self.mount_budget(&riding) },
            riding: if riding.is_empty() { String::new() } else { self.who_is(&riding) },
            burning: self.effects_on(&cid).iter().any(|e| e.spell == crate::wilds::FIRE),
            breath: me.map(|c| c.breath).unwrap_or(0),
            counter: self.counter_offer(character), opportunities: self.opportunities_for(character), cover, reaction_used: me.is_some_and(|c| c.reaction_used), disengaged: me.is_some_and(|c| c.disengaged), luck, lucky, hit, hit_reactions, grappled_by, holding, surprised: me.is_some_and(|c| c.surprised), hidden_from, cone_light: me.is_some_and(|c| self.shines_one_way(&c.id)) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walls_give_cover_by_corner_lines() {
        let wall = |x1: f32, y1: f32, x2: f32, y2: f32| Seg { a: (x1, y1), b: (x2, y2) };
        let from = corners(Pos::new(0, 0), 1).to_vec();
        let to = corners(Pos::new(4, 0), 1);
        assert_eq!(wall_cover(&from, to, &[], &[]), Cover::None);
        // a low wall across half the target's side
        assert_eq!(wall_cover(&from, to, &[wall(3.0, 0.5, 3.0, 1.0)], &[]), Cover::Half);
        // a wall all the way across
        assert_eq!(wall_cover(&from, to, &[wall(3.0, -1.0, 3.0, 2.0)], &[]), Cover::Total);
        // a window across: three-quarters at most
        assert_eq!(wall_cover(&from, to, &[], &[wall(3.0, -1.0, 3.0, 2.0)]), Cover::ThreeQuarters);
    }
}
