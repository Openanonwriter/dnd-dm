//! What a spell or an action leaves on a creature beyond its conditions and
//! numbers: it can't regain hit points, it stands in an antimagic field, it
//! is tethered to another creature, it is on another plane. Each is a word in
//! [`SpellOn::rules`], read from the text of what put it there. Here too:
//! breaking free with an action, ground that slows, and casting where it hurts.

use crate::asks::AskEffect;
use crate::creature_actions::{number, tidy};
use crate::expr::{self, Env};
use crate::grid::{self, Pos};
use crate::model::{Combatant, Item, Spell, SpellOn, ABILITY_KEYS};
use crate::play::ActionResult;
use crate::World;

/// It can't regain hit points.
pub const NO_HEALING: &str = "no healing";
/// Only magic heals it: not rests, nor hit dice.
pub const ONLY_MAGIC_HEALS: &str = "only magic heals";
/// `weak to lightning`: vulnerable to that damage.
pub const WEAK: &str = "weak to ";
/// `cord:con`: whoever put it there shares its damage, on a failed save.
pub const CORD: &str = "cord:";
/// Magic does nothing in its space.
pub const ANTIMAGIC: &str = "antimagic";
/// `pain:con:4:1d6:necrotic`: casting a spell of that level or lower takes a
/// save, or hurts for so much a level and is wasted.
pub const PAIN: &str = "pain:";
/// Advantage on saves against being turned.
pub const TURNING: &str = "resists turning";
/// `senses:120`: it knows where the living are.
pub const SENSES: &str = "senses:";
/// On another plane: off the map until it ends.
pub const AWAY: &str = "away";
/// It believes in an illusion that can hurt it.
pub const ILLUSION: &str = "illusion";
/// Difficult terrain doesn't slow it.
pub const FREE_MOVE: &str = "free movement";

/// Heavily obscured to everyone else.
pub const VEILED: &str = "veiled";
/// `truesight:120`
pub const TRUESIGHT: &str = "truesight:";

const PAID: &str = "pain borne";
const WARNED: &str = "pain warned";
const BLIND_WARNED: &str = "pain sight";

/// What a spell's own text leaves on whoever it takes hold of. (An action's
/// are read with the rest of it: [`crate::creature_actions::Act::leaves`].)
pub fn rules_of(spell: &Spell) -> Vec<String> {
    if let Some(a) = &spell.act {
        return a.leaves.clone();
    }
    let t = tidy(&spell.description);
    let mut out = Vec::new();
    out.extend(crate::shapes::rule_of(spell));
    if t.contains("it can't regain hit points") && (spell.attack || !spell.save.is_empty()) {
        out.push(NO_HEALING.to_string());
    }
    if t.contains("movement is unaffected by difficult terrain") {
        out.push(FREE_MOVE.to_string());
    }
    if t.contains("heavily obscured to others") {
        out.push(VEILED.to_string());
    }
    if let Some(n) = t.split_once("has truesight").and_then(|(_, r)| r.split(|c: char| !c.is_ascii_digit()).find(|n| !n.is_empty())) {
        out.push(format!("{TRUESIGHT}{n}"));
    }
    if spell.school.eq_ignore_ascii_case("illusion") && spell.save == "int" && spell.area.is_none() && free_of(&spell.description).is_some_and(|(by, _)| by.contains("investigation")) {
        out.push(ILLUSION.to_string());
    }
    out
}

/// The check that ends it, made with an action: `check:str`,
/// `skill:athletics|skill:acrobatics`, `contest:cha` (against whoever did
/// it). And its DC; 0 for the save DC of what did it.
pub fn free_of(text: &str) -> Option<(String, i32)> {
    let t = tidy(text);
    if !["action to", "takes an action", "take an action", "escaping requires"].iter().any(|w| t.contains(w)) {
        return None;
    }
    let dc_before = |i: usize| t[..i].trim_end().rsplit_once("dc ").and_then(|(_, n)| n.parse::<i32>().ok());
    let own = "check against your spell save dc";
    if let Some(i) = t.find("strength (athletics) or dexterity (acrobatics) check") {
        return Some(("skill:athletics|skill:acrobatics".into(), dc_before(i).unwrap_or(0)));
    }
    if t.contains(&format!("(investigation) {own}")) && ["action to examine", "action to inspect"].iter().any(|w| t.contains(w)) {
        return Some(("skill:investigation".into(), 0));
    }
    if t.contains(&format!("strength or dexterity {own}")) || t.contains("strength or dexterity check (its choice) against your spell save dc") {
        return Some(("check:str|check:dex".into(), 0));
    }
    for key in ABILITY_KEYS {
        let name = crate::sheet::ability_name(key).to_lowercase();
        if t.contains(&format!("{name} check contested by")) {
            return Some((format!("contest:{key}"), 0));
        }
        let word = format!("{name} check");
        for (i, _) in t.match_indices(&word) {
            if let Some(dc) = dc_before(i) {
                return Some((format!("check:{key}"), dc));
            }
        }
        if t.contains(&format!("{name} {own}")) {
            return Some((format!("check:{key}"), 0));
        }
    }
    None
}

/// How many feet of movement a foot on this area's ground costs; 0 when it
/// doesn't slow.
pub fn slows(spell: &Spell) -> u32 {
    let t = tidy(&spell.description);
    // (an illusion that can look like it, a storm that gets there in the end)
    if ["can turn clear ground", "round 5", "into ordinary terrain"].iter().any(|w| t.contains(w)) {
        return 0;
    }
    if t.contains("spend 4 feet of movement") {
        4
    } else if t.contains("difficult terrain") || t.contains("costs 2 feet of movement") {
        2
    } else {
        0
    }
}

/// An item as it is where magic does nothing: no bonus, no powers.
pub fn plain_item(item: &Item) -> Item {
    let mut it = item.clone();
    if !it.rarity.trim().is_empty() || it.bonus != 0 {
        it.bonus = 0;
        it.modifiers.clear();
        it.rarity.clear();
        if let Some(w) = &mut it.weapon {
            w.bonus = 0;
        }
        if let Some(a) = &mut it.armor {
            a.bonus = 0;
        }
    }
    it
}

/// One of its rules that starts so, without that start.
fn rule<'a>(e: &'a SpellOn, start: &str) -> Option<&'a str> {
    e.rules.iter().find_map(|r| r.strip_prefix(start))
}

impl SpellOn {
    pub fn has_rule(&self, rule: &str) -> bool {
        self.rules.iter().any(|r| r == rule)
    }

    /// Its rules in words.
    pub(crate) fn rule_words(&self) -> Vec<String> {
        let words = |r: &String| {
            Some(match r.as_str() {
                NO_HEALING => "can't regain hit points".into(),
                ONLY_MAGIC_HEALS => "regains hit points only by magic".into(),
                ANTIMAGIC => "magic does nothing in its space".into(),
                TURNING => "advantage on saves against being turned".into(),
                AWAY => "on another plane".into(),
                FREE_MOVE => "not slowed by difficult terrain".into(),
                VEILED => "hard to see: heavily obscured to others".into(),
                r if r.starts_with(TRUESIGHT) => format!("truesight {} feet", &r[TRUESIGHT.len()..]),
                r if r.starts_with(WEAK) => format!("vulnerable to {} damage", &r[WEAK.len()..]),
                r if r.starts_with(CORD) => format!("shares the damage {} takes, on a failed {} save", if self.by_name.is_empty() { "its caster" } else { &self.by_name }, crate::sheet::ability_name(&r[CORD.len()..])),
                r if r.starts_with(SENSES) => format!("knows where the living are within {} feet", &r[SENSES.len()..]),
                r if r.starts_with(PAIN) => format!("spells of level {} or lower hurt to cast here", r.split(':').nth(2).unwrap_or("4")),
                _ => return None,
            })
        };
        self.rules.iter().filter_map(words).collect()
    }

    /// "Strength check", "Athletics or Acrobatics": what breaks it.
    pub fn free_words(&self) -> String {
        let one = |k: &str| match k.split_once(':') {
            Some(("skill", s)) => crate::sheet::norm(s).split('_').map(|w| w[..1].to_uppercase() + &w[1..]).collect::<Vec<_>>().join(" "),
            Some((_, a)) => crate::sheet::ability_name(a).to_string(),
            None => String::new(),
        };
        self.free_by.split('|').map(one).collect::<Vec<_>>().join(" or ")
    }
}

impl World {
    /// The effect with this rule on a combatant.
    pub(crate) fn under(&self, combatant: &str, rule: &str) -> Option<SpellOn> {
        self.effects_on(combatant).into_iter().find(|e| e.has_rule(rule))
    }

    /// It stands where magic does nothing.
    pub fn no_magic(&self, combatant: &str) -> bool {
        self.under(combatant, ANTIMAGIC).is_some()
    }

    /// It is on another plane.
    pub fn is_away(&self, combatant: &str) -> bool {
        self.under(combatant, AWAY).is_some()
    }

    /// These two aren't on the same plane: why nothing gets from one to the other.
    pub(crate) fn apart(&self, a: &str, b: &str) -> Result<(), String> {
        let (x, y) = (self.under(a, AWAY), self.under(b, AWAY));
        match (&x, &y) {
            _ if a == b => Ok(()),
            // the same shift took both
            (Some(x), Some(y)) if (&x.by, &x.spell) == (&y.by, &y.spell) => Ok(()),
            (None, None) => Ok(()),
            _ => Err(format!("{} is on another plane", self.who_is(if y.is_some() { b } else { a }))),
        }
    }

    /// What keeps it from regaining hit points, if anything does. `magic`:
    /// a spell's or potion's healing, not a rest's.
    pub fn cant_heal(&self, target: &str, magic: bool) -> Option<String> {
        let list = if self.campaign.encounter.find(target).is_some() { self.effects_on(target) } else { self.campaign.character(target).map(|c| c.spell_effects.clone()).unwrap_or_default() };
        list.into_iter().find(|e| e.has_rule(NO_HEALING) || (!magic && e.has_rule(ONLY_MAGIC_HEALS))).map(|e| e.name)
    }

    /// Vulnerable to that damage for now.
    pub(crate) fn weak_to(&self, combatant: &str, damage_type: &str) -> bool {
        self.effects_on(combatant).iter().any(|e| e.rules.iter().any(|r| r.strip_prefix(WEAK) == Some(damage_type)))
    }

    /// The living creatures it knows the place of, and how far each is.
    pub fn senses(&self, combatant: &str) -> Vec<(String, i32)> {
        let Some(feet) = self.effects_on(combatant).iter().find_map(|e| rule(e, SENSES).and_then(|n| n.parse::<i32>().ok())) else { return Vec::new() };
        let e = &self.campaign.encounter;
        let Some(me) = e.find(combatant) else { return Vec::new() };
        let living = |c: &Combatant| c.id != combatant && c.trap.is_empty() && c.hp > 0 && !["undead", "construct"].iter().any(|k| self.kind_of(&c.id).contains(k));
        let mut out: Vec<(String, i32)> = e.combatants.iter().filter(|c| living(c)).filter_map(|c| grid::combatant_distance_ft(me, c, &self.library.rules, self.campaign.settings.distance_rule).filter(|d| *d <= feet).map(|d| (c.name.clone(), d))).collect();
        out.sort_by_key(|x| x.1);
        out
    }

    // ---- ground

    /// The areas on the map that slow whoever walks through them: their
    /// squares, what a foot costs there, and whom they leave alone.
    fn slow_areas(&self) -> Vec<(Vec<Pos>, u32, Vec<String>)> {
        let list = self.campaign.map.lasting.iter().filter_map(|l| {
            let sp = self.spell_laid(l)?;
            let n = slows(&sp);
            // "to creatures other than the..."
            let t = tidy(&sp.description);
            let but = if t.contains("terrain for your enemies") {
                let side = self.campaign.encounter.find(&l.by).map(crate::optional_rules::side);
                self.campaign.encounter.combatants.iter().filter(|c| Some(crate::optional_rules::side(c)) == side).map(|c| c.id.clone()).collect()
            } else if t.contains("creatures other than the") || t.contains("creatures other than you") {
                vec![l.by.clone()]
            } else {
                Vec::new()
            };
            (n > 0).then(|| self.lasting_area(l)).flatten().map(|a| (a.cells, n, but))
        });
        list.collect()
    }

    /// What a foot on these squares costs a combatant, where it is more than one.
    pub(crate) fn slow_squares(&self, combatant: &str) -> Vec<(Pos, u32)> {
        let mut out: Vec<(Pos, u32)> = self.slow_ground(combatant).into_iter().collect();
        out.sort_by_key(|(p, _)| (p.y, p.x));
        out
    }

    /// The same, to look squares up in.
    pub(crate) fn slow_ground(&self, combatant: &str) -> std::collections::HashMap<Pos, u32> {
        let mut out = std::collections::HashMap::new();
        if self.under(combatant, FREE_MOVE).is_some() {
            return out;
        }
        for (cells, n, but) in self.slow_areas() {
            if !but.iter().any(|b| b == combatant) {
                for p in cells {
                    let at = out.entry(p).or_insert(n);
                    *at = n.max(*at);
                }
            }
        }
        out
    }

    /// Open squares within `reach` feet of a wall or rock, and within `far`
    /// feet of `from` (0: anywhere).
    pub(crate) fn by_the_walls(&self, from: crate::spellfx::Stand, far: u32, reach: u32) -> Vec<Pos> {
        let map = &self.campaign.map;
        let fps = map.feet_per_square.max(1);
        let (n, far) = ((reach / fps) as i32, far as f64 / fps as f64);
        let me = grid::footprint(from.pos, from.side.max(1));
        let walls: Vec<_> = map.walls.iter().filter(|w| w.blocks_move()).collect();
        let near = |p: Pos| {
            let c = (p.x as f32 + 0.5, p.y as f32 + 0.5);
            let to_wall = |w: &crate::model::Wall| {
                let (dx, dy) = (w.x2 - w.x1, w.y2 - w.y1);
                let len = dx * dx + dy * dy;
                let t = if len <= 0.0 { 0.0 } else { (((c.0 - w.x1) * dx + (c.1 - w.y1) * dy) / len).clamp(0.0, 1.0) };
                (c.0 - w.x1 - t * dx).hypot(c.1 - w.y1 - t * dy)
            };
            walls.iter().any(|w| to_wall(w) <= n as f32) || (-n..=n).any(|dy| (-n..=n).any(|dx| map.in_bounds(p.x + dx, p.y + dy) && map.solid(p.x + dx, p.y + dy)))
        };
        let rule = self.campaign.settings.distance_rule;
        (0..map.height as i32).flat_map(|y| (0..map.width as i32).map(move |x| Pos::new(x, y))).filter(|p| !map.solid(p.x, p.y) && near(*p) && (far <= 0.0 || grid::footprint_distance(&me, &[*p], rule) <= far)).collect()
    }

    // ---- breaking free

    /// Roll one of several checks, the one it is best at: total and words.
    fn best_check(&mut self, cid: &str, by: &str, why: &str) -> (i64, String) {
        let bonus = |w: &World, key: &str| -> (String, i32) {
            if let Some(x) = w.pc_of(cid).and_then(|pc| w.roll_line(&pc, key)) {
                return x;
            }
            match key.split_once(':') {
                Some(("skill", s)) => {
                    let n = match w.creature_of(cid) {
                        Some(c) => c.skills.get(s).copied().unwrap_or_else(|| c.abilities.modifier(w.library.rules.skills.iter().find(|x| x.key == s).map(|x| x.ability.as_str()).unwrap_or("str"))),
                        None => 0,
                    };
                    (format!("{} check", s[..1].to_uppercase() + &s[1..]), n)
                }
                Some((_, a)) => (format!("{} check", crate::sheet::ability_name(a)), w.creature_of(cid).map_or(0, |c| c.abilities.modifier(a))),
                None => (String::new(), 0),
            }
        };
        let keys: Vec<String> = by.split('|').map(|k| k.replace("contest:", "check:")).collect();
        let (key, (label, n)) = keys.iter().map(|k| (k.clone(), bonus(self, k))).max_by_key(|(_, (_, n))| *n).unwrap_or_default();
        let o = self.combatant_odds(cid, &crate::odds::Call { roll: &key, known: true, ..Default::default() });
        let name = self.who_is(cid);
        self.rng.about(format!("{why}: {name}'s {label}"));
        let (d, text) = self.dice_of(cid, |w| w.d20_mode(o.mode));
        let total = i64::from(d + n);
        (total, format!("{name}'s {label} {text} {} = {total}", expr::fmt_bonus(i64::from(n))))
    }

    /// Use an action to end what holds it: an effect that says how.
    pub fn break_free(&mut self, cid: &str, effect: u64) -> Result<ActionResult, String> {
        let e = self.effects_on(cid).into_iter().find(|e| e.id == effect && !e.free_by.is_empty()).ok_or("nothing to break free of")?;
        self.can_act(cid)?;
        let (total, line) = self.best_check(cid, &e.free_by, &format!("Free of {}", e.name));
        let name = self.who_is(cid);
        let mut text = format!("tries to get free of {}: {line}", e.name);
        let free = if e.free_by.starts_with("contest:") {
            // (what holds a character isn't its player's to roll for)
            let held = self.pc_of(cid).is_some().then(|| self.rng.set_aside());
            let (theirs, words) = self.best_check(&e.by, &e.free_by, &e.name);
            if let Some(h) = held {
                self.rng.take_up(h);
            }
            text.push_str(&format!(" against {words}"));
            total > theirs
        } else {
            total >= i64::from(e.free_dc)
        };
        text.push_str(if free { " · free" } else { " · still held" });
        self.campaign.say(&name, text.clone(), "attack");
        if free {
            self.end_effect(effect, &format!("{name} got free"));
        }
        self.touch();
        Ok(ActionResult { text, total, hit: Some(free), ..Default::default() })
    }

    /// A player's character does, on their turn.
    pub fn pc_break_free(&mut self, character: &str, effect: u64) -> Result<ActionResult, String> {
        let cid = self.my_turn_if_fighting(character)?.ok_or("you are not in the fight")?;
        self.break_free(&cid, effect)
    }

    /// The illusion it believes in hurts it (the DM judges when): 1d6 psychic.
    pub fn illusion_hurts(&mut self, cid: &str, effect: u64) -> Result<String, String> {
        let e = self.effects_on(cid).into_iter().find(|e| e.id == effect && e.has_rule(ILLUSION)).ok_or("no illusion there")?;
        let name = self.who_is(cid);
        self.rng.about(format!("{}: damage to {name}", e.name));
        let n = expr::roll("1d6", &Env::new(), &mut self.rng).map(|r| r.int() as i32).unwrap_or(0);
        let (lost, note) = self.deal_damage_as(cid, n, "psychic", true);
        let line = format!("{} hurts {name}: {lost} psychic{note}", e.name);
        self.campaign.say("", line.clone(), "spell");
        self.touch();
        Ok(line)
    }

    // ---- other planes

    /// Everyone this creature took to another plane comes back, itself too.
    pub fn come_back(&mut self, by: &str) {
        for id in self.all_effects().into_iter().filter(|(_, e)| e.by == by && e.has_rule(AWAY)).map(|(_, e)| e.id).collect::<Vec<_>>() {
            self.end_effect(id, "back from another plane");
        }
        self.touch();
    }

    /// How many this creature has on another plane.
    pub fn sent_away(&self, by: &str) -> usize {
        self.all_effects().iter().filter(|(_, e)| e.by == by && e.has_rule(AWAY)).count()
    }

    /// An effect starts: who goes to another plane leaves the map, and an
    /// antimagic field sets aside the magic already on its bearer.
    pub(crate) fn effect_starts(&mut self, combatant: &str, e: &mut SpellOn) {
        self.shape_starts(combatant, e);
        if e.has_rule(AWAY) {
            e.from = self.campaign.encounter.find_mut(combatant).and_then(|c| c.pos.take());
        }
        if e.has_rule(ANTIMAGIC) {
            let magic = |w: &World, x: &SpellOn| !x.plain && !x.has_rule(AWAY) && x.spell != e.spell && (w.library.spells.contains_key(&x.spell) || x.spell.starts_with(crate::creature_actions::PREFIX));
            let ids: Vec<u64> = self.effects_on(combatant).iter().filter(|x| magic(self, x)).map(|x| x.id).collect();
            let set_aside: Vec<SpellOn> = ids.into_iter().filter_map(|id| self.end_effect_quietly(id)).map(|x| x.1).collect();
            e.aside = set_aside;
            e.aside_for = e.rounds_left.unwrap_or(0);
        }
    }

    /// And ends: back on the map, the magic back at work (its time went by).
    pub(crate) fn effect_ended(&mut self, combatant: &str, e: &SpellOn) {
        self.shape_ends(combatant, e);
        if let Some(at) = e.from.filter(|_| e.has_rule(AWAY)) {
            let side = self.campaign.encounter.find(combatant).map_or(1, |c| self.library.rules.size_squares(&c.size));
            let to = self.free_near(at, side).unwrap_or(at);
            if let Some(c) = self.campaign.encounter.find_mut(combatant).filter(|c| c.pos.is_none()) {
                c.pos = Some(to);
            }
            self.update_explored();
        }
        let gone = e.aside_for.saturating_sub(e.rounds_left.unwrap_or(0));
        for mut x in e.aside.clone() {
            if let Some(n) = &mut x.rounds_left {
                *n = n.saturating_sub(gone);
                if *n == 0 {
                    continue;
                }
            }
            if self.effect_held(&x) {
                self.put_effect(combatant, x);
            }
        }
    }

    /// The lair's turn begins: mud that hardens by then holds faster.
    pub(crate) fn hardens(&mut self, clock: &str) {
        let c = &mut self.campaign;
        let mut said = Vec::new();
        for e in c.characters.iter_mut().flat_map(|x| x.spell_effects.iter_mut()).chain(c.encounter.combatants.iter_mut().flat_map(|x| x.spell_effects.iter_mut())).filter(|e| e.clock == clock && e.later_dc > 0) {
            e.free_dc = std::mem::take(&mut e.later_dc);
            said.push(format!("{} hardens: DC {} to get free", e.name, e.free_dc));
        }
        said.dedup();
        for s in said {
            self.campaign.say("", s, "spell");
        }
    }

    // ---- the cord

    /// Someone is tethered to `hurt`: they save, or take half of what it was
    /// about to. None when nobody is; else what to say in place of the hit.
    pub(crate) fn cord_takes(&mut self, hurt: &str, amount: i32, damage_type: &str) -> Option<String> {
        let e = &self.campaign.encounter;
        let ids: Vec<String> = e.combatants.iter().filter(|c| c.id != hurt && c.hp > 0).map(|c| c.id.clone()).collect();
        let (who, on, save) = ids.into_iter().find_map(|id| self.effects_on(&id).into_iter().find(|e| e.by == hurt).and_then(|e| rule(&e, CORD).map(|s| (id.clone(), e.clone(), s.to_string()))))?;
        let effect = AskEffect { combatant: who.clone(), source: on.name.clone(), kind: "cord".into(), by: hurt.into(), fail_damage: amount, damage_type: damage_type.into(), ..Default::default() };
        let roll = format!("save:{save}");
        let call = crate::odds::Call { roll: &roll, known: true, magic: true, ..Default::default() };
        let (name, me) = (self.who_is(&who), self.who_is(hurt));
        let word = crate::sheet::ability_name(&save);
        if let Some(pc) = self.pc_of(&who) {
            if self.ask_for(&pc, &roll, Some(on.dc), &call, effect.clone()).is_some() {
                return Some(format!(" · {amount} to {me} waits on {name}'s DC {} {word} save ({})", on.dc, on.name));
            }
        }
        let o = self.combatant_odds(&who, &call);
        let made = o.auto_fail.is_none() && {
            let bonus = self.save_bonus(&who, &save);
            self.rng.about(format!("{}: {name}'s {word} save", on.name));
            self.dice_of(&who, |w| w.d20_mode(o.mode)).0 + bonus >= on.dc
        };
        Some(format!(" · {}", self.cord_answered(&effect, made)))
    }

    /// The tethered one's save is in: the damage lands, whole or shared.
    pub(crate) fn cord_answered(&mut self, e: &AskEffect, made: bool) -> String {
        let (name, me) = (self.who_is(&e.combatant), self.who_is(&e.by));
        let own = if made { e.fail_damage } else { e.fail_damage / 2 };
        let (lost, note) = self.settled_damage(&e.by, own, &e.damage_type);
        let mut line = format!("{}: {name} {} the save, {me} takes {lost}{note}", e.source, if made { "makes" } else { "fails" });
        if !made {
            let (n, note) = self.deal_damage_as(&e.combatant, e.fail_damage - own, &e.damage_type, true);
            line.push_str(&format!(", {name} takes {n}{note}"));
        }
        line
    }

    // ---- casting where it hurts

    /// Casting hurts here: the save it takes, if this caster is touched by it.
    fn pain_for(&self, caster: &str, level: u32) -> Option<(SpellOn, String, String, String)> {
        if !self.campaign.encounter.active || self.kind_of(caster).contains("undead") || self.is_away(caster) {
            return None;
        }
        let e = self.all_effects().into_iter().map(|x| x.1).find(|e| rule(e, PAIN).is_some())?;
        let r = rule(&e, PAIN)?.to_string();
        let mut p = r.split(':').map(str::to_string);
        let (save, most, die, kind) = (p.next()?, p.next()?.parse::<u32>().ok()?, p.next()?, p.next()?);
        (level <= most).then_some((e, save, die, kind))
    }

    pub(crate) fn uses_flag(&mut self, caster: &str, key: &str, on: bool) -> bool {
        let Some(c) = self.campaign.encounter.find_mut(caster) else { return false };
        if on { c.uses.insert(key.into(), 1).is_some() } else { c.uses.remove(key).is_some() }
    }

    /// Before a character's spell: when casting hurts here, their player is
    /// asked for the save first, and may choose something else instead. Made,
    /// the next casting goes through. `paid`: the item (and its charges).
    pub(crate) fn pain_gate(&mut self, caster: &str, spell: &Spell, slot: u32, paid: &str) -> Option<ActionResult> {
        let level = slot.max(spell.level);
        let (e, save, die, kind) = self.pain_for(caster, level)?;
        if self.uses_flag(caster, PAID, false) {
            return None;
        }
        let pc = self.pc_of(caster)?;
        let waits = |a: &crate::asks::RollAsk| a.total.is_none() && a.effect.as_ref().is_some_and(|x| x.kind == "pain" && x.combatant == caster);
        self.campaign.asks.retain(|a| !waits(a));
        let dice = if level > 0 { crate::play::mul_dice(&die, level) } else { String::new() };
        let effect = AskEffect { combatant: caster.into(), source: e.name.clone(), kind: "pain".into(), dice, damage_type: kind.clone(), ends: u64::from(slot), choice: paid.into(), ..Default::default() };
        let roll = format!("save:{save}");
        let id = self.ask_for(&pc, &roll, Some(e.dc), &crate::odds::Call { roll: &roll, known: true, magic: true, ..Default::default() }, effect)?;
        let warn = format!("Casting {} here hurts. Roll to push through, or do something else. A failed save: {die} {kind} damage for each level, and the spell is wasted.", spell.name);
        if let Some(a) = self.campaign.asks.iter_mut().find(|a| a.id == id) {
            a.reason = warn.clone();
        }
        Some(ActionResult { text: format!("{warn} Once you make the save, cast it again."), ..Default::default() })
    }

    /// Their save is in.
    pub(crate) fn pain_answered(&mut self, e: &AskEffect, made: bool) -> String {
        let name = self.who_is(&e.combatant);
        if made {
            self.uses_flag(&e.combatant, PAID, true);
            return format!("{name} bears the pain: the spell can be cast");
        }
        // the spell is wasted, and what it was cast with
        if let Some(pc) = self.pc_of(&e.combatant) {
            if let Some((item, n)) = e.choice.rsplit_once('|') {
                if let (Some(i), Ok(n)) = (self.campaign.character_mut(&pc).and_then(|ch| ch.inventory.iter_mut().find(|i| i.item == item && !i.custom && i.qty > 0)), n.parse::<u32>()) {
                    i.spent += n;
                }
            } else if let (Some(s), true) = (self.sheet(&pc), e.ends > 0 && e.choice.is_empty()) {
                self.spend_slot(&pc, &s, e.ends as u32);
            }
        }
        format!("the pain is too much for {name}, and the spell is wasted{}", self.pain_hurts(e, true))
    }

    /// `lair`: the lair's dice, not those of the player whose save it was.
    fn pain_hurts(&mut self, e: &AskEffect, lair: bool) -> String {
        if e.dice.is_empty() {
            return String::new();
        }
        let name = self.who_is(&e.combatant);
        self.rng.about(format!("{}: damage to {name}", e.source));
        let roll = |rng: &mut crate::rng::Rng| expr::roll(&e.dice, &Env::new(), rng).map(|r| r.int() as i32).unwrap_or(0);
        let n = if lair { self.rng.aside(roll) } else { roll(&mut self.rng) };
        let (lost, note) = self.deal_damage_as(&e.combatant, n, &e.damage_type, true);
        format!(": {lost} {}{note}", e.damage_type)
    }

    /// The same for a creature the DM casts for: warned the first time, its
    /// save rolled the second. What to say when the spell is wasted.
    pub(crate) fn pain_gate_creature(&mut self, caster: &str, spell: &Spell, slot: u32) -> Result<Option<String>, String> {
        let level = slot.max(spell.level);
        let Some((e, save, die, kind)) = self.pain_for(caster, level) else { return Ok(None) };
        let name = self.who_is(caster);
        if !self.uses_flag(caster, WARNED, false) {
            self.uses_flag(caster, WARNED, true);
            return Err(format!("{}: casting here takes a DC {} {} save, or {die} {kind} a level and the spell is wasted. Cast again to go on.", e.name, e.dc, crate::sheet::ability_name(&save)));
        }
        let roll = format!("save:{save}");
        let o = self.combatant_odds(caster, &crate::odds::Call { roll: &roll, known: true, magic: true, ..Default::default() });
        let bonus = self.save_bonus(caster, &save);
        self.rng.about(format!("{}: {name}'s save", e.name));
        let total = self.d20_mode(o.mode).0 + bonus;
        if o.auto_fail.is_none() && total >= e.dc {
            self.campaign.log(format!("{name} bears the pain of casting ({total})"));
            return Ok(None);
        }
        let effect = AskEffect { combatant: caster.into(), source: e.name, dice: if level > 0 { crate::play::mul_dice(&die, level) } else { String::new() }, damage_type: kind, ..Default::default() };
        let hurt = self.pain_hurts(&effect, false);
        Ok(Some(format!("tries to cast {}: the pain is too much ({total}), and the spell is wasted{hurt}", spell.name)))
    }

    /// The DM's creature uses something on a creature it can't see: refused
    /// the first time, gone through with the second.
    pub(crate) fn sight_gate(&mut self, caster: &str, spell: &Spell, targets: &[String]) -> Result<(), String> {
        if !self.campaign.settings.sight_matters || !crate::sight::needs_sight(spell) {
            return Ok(());
        }
        let Some((t, why)) = targets.iter().find_map(|t| self.cant_see(caster, t).map(|w| (t.clone(), w))) else { return Ok(()) };
        if self.uses_flag(caster, BLIND_WARNED, false) {
            return Ok(());
        }
        self.uses_flag(caster, BLIND_WARNED, true);
        Err(format!("{} can't see {} ({why}), and {} needs that. Use it again to do it anyway.", self.who_is(caster), self.who_is(&t), spell.name))
    }

    /// Their turn is over: what waited on a choice lapses.
    pub(crate) fn pain_lapses(&mut self, combatant: &str) {
        self.uses_flag(combatant, PAID, false);
        self.uses_flag(combatant, WARNED, false);
        self.uses_flag(combatant, BLIND_WARNED, false);
        self.campaign.asks.retain(|a| !(a.total.is_none() && a.effect.as_ref().is_some_and(|x| x.kind == "pain" && x.combatant == combatant)));
    }

    // ---- hits that stop healing

    /// An attack whose hit also asks for a save, or the target can't regain
    /// hit points (a mummy's rot): that save. A line for the log.
    pub(crate) fn hit_stops_healing(&mut self, attacker: &str, target: &str, name: &str, text: &str) -> String {
        let t = tidy(text);
        // (a disease that comes on later is the DM's)
        if !t.contains("can't regain hit points") || t.contains("no effect for") {
            return String::new();
        }
        let Some((ability, dc, end)) = crate::creature_actions::save_in(&t) else { return String::new() };
        if t.contains("if the target is a humanoid") && !(self.pc_of(target).is_some() || self.kind_of(target).contains("humanoid")) {
            return String::new();
        }
        let fails = t[end..].split(". ").next().unwrap_or("");
        let mut conditions = Vec::new();
        crate::creature_actions::conditions_in(fails, &mut conditions);
        let rule = if t.contains("except by magical means") { ONLY_MAGIC_HEALS } else { NO_HEALING };
        let hold = SpellOn {
            spell: format!("{}{}", crate::creature_actions::PREFIX, crate::model::Character::slug(name)),
            name: crate::creature_actions::plain(name).to_string(),
            by: attacker.into(),
            by_name: self.who_is(attacker),
            rounds_left: crate::creature_actions::time_in(fails).and_then(|d| crate::spellfx::rounds(&Spell { duration: d, ..Default::default() })),
            conditions,
            rules: vec![rule.into()],
            repeat_save: if t.contains("repeat the saving throw at the end of each of its turns") { ability.into() } else { String::new() },
            dc,
            plain: !t.contains("magic") && !t.contains("curse"),
            ..Default::default()
        };
        // (still under it: nothing more comes of another hit)
        if self.effects_on(target).iter().any(|e| e.spell == hold.spell) {
            return String::new();
        }
        let (_, line) = self.feature_save(target, ability, dc, crate::creature_actions::plain(name), Some(hold));
        format!(" · {line}")
    }

    /// A combatant's feet are in the water.
    pub(crate) fn in_water(&self, combatant: &str) -> bool {
        use crate::model::tile;
        let map = &self.campaign.map;
        let Some(c) = self.campaign.encounter.find(combatant) else { return true };
        if !map.cells.iter().any(|r| r.contains(tile::WATER)) {
            // no water drawn on this map: the DM says who is in it
            return true;
        }
        grid::combatant_footprint(c, &self.library.rules).iter().any(|p| map.tile(p.x, p.y) == tile::WATER)
    }
}

/// The number after a word ("increases to 20").
pub(crate) fn after(t: &str, what: &str) -> Option<i32> {
    t.split_once(what).and_then(|(_, r)| number(r)).map(|n| n as i32)
}

/// An item a character wears or wields, as it works where they stand.
pub(crate) fn worn<'a>(lib: &'a crate::Library, ch: &crate::model::Character, inv: &crate::model::InventoryItem) -> Option<std::borrow::Cow<'a, Item>> {
    let it = lib.item_for(inv)?;
    let field = ch.spell_effects.iter().any(|e| e.has_rule(ANTIMAGIC));
    // one that needs attunement is a plain thing until attuned (a Holy Avenger is a longsword)
    let unattuned = it.requires_attunement && !inv.attuned;
    Some(if field || unattuned { std::borrow::Cow::Owned(plain_item(&it)) } else { it })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::creature_actions::Way;
    use crate::creature_lairs::Lair;
    use crate::model::{Area, Campaign, Character, ClassLevel, CombatantKind, Creature, Entry, Feature, HitPoints, InventoryItem, MapState};
    use crate::play::RollMode;
    use crate::spellfx::Aim;

    fn text(name: &str, text: &str) -> Feature {
        Feature { name: name.into(), description: text.into(), ..Default::default() }
    }

    /// A hag queen at home on 12, a ghoul-like husk on 9 and Ann on 5, in a
    /// cave with a wall down its middle and a pool.
    fn world() -> (World, String, String, String) {
        let mut w = World { campaign: Campaign { map: MapState::new("Cave", 40, 40), ..Default::default() }, ..Default::default() };
        let queen = Creature {
            id: "queen".into(),
            name: "Queen".into(),
            kind: "fey".into(),
            size: "medium".into(),
            hp: 90,
            cr: "5".into(),
            lair: Some(Lair {
                more_legendary: Some(0),
                actions: vec![
                    text("Mire", "A 10-foot-square area of ground within 120 feet of the queen turns into mud. Each creature there must succeed on a DC 15 Dexterity saving throw or become restrained. A creature can take an action to attempt a DC 15 Strength check, freeing itself on a success. Moving 1 foot in the mud costs 2 feet of movement. On initiative count 20 on the next round, the mud hardens, and the DC to get free increases to 20."),
                    text("Roots", "Walls within 60 feet of the queen sprout roots until initiative count 20 on the round after next. Each creature of the queen's choice that starts its turn within 10 feet of such a wall must succeed on a DC 15 Dexterity saving throw or be grappled. Escaping requires a successful DC 15 Strength (Athletics) or Dexterity (Acrobatics) check."),
                    text("Storm Water", "Creatures in the water within 60 feet of the queen have vulnerability to lightning damage until initiative count 20 on the next round."),
                    text("Link", "The queen links herself to one creature within 60 feet of her until initiative count 20 on the next round. Whenever the queen takes damage, the target must make a DC 15 Constitution saving throw. On a failed save, the queen takes half the damage (rounded down), and the target takes the rest."),
                    text("Vision", "The queen casts daydream on any number of creatures within 60 feet of her. While maintaining concentration on it, the queen can't take other lair actions. A target that succeeds on the save, or for whom the spell ends, is immune to it for 24 hours."),
                    text("Hush", "The queen targets one creature within 60 feet of her. An antimagic field fills its space until initiative count 20 on the next round."),
                    text("Thorny Words", "Until initiative count 20 on the next round, any creature that tries to cast a spell of 4th level or lower in the lair must make a DC 15 Constitution saving throw. On a failed save, it takes 1d6 necrotic damage per level of the spell, and the spell is wasted."),
                    text("Elsewhere", "The queen shifts itself and up to seven other creatures to another plane."),
                    text("Long Night", "Everything in the lair moves up to 10 years forward or backward."),
                    text("Wither", "The queen targets any number of creatures within 60 feet of her. No target can regain hit points until initiative count 20 on the next round."),
                ],
                ..Default::default()
            }),
            ..Default::default()
        };
        let husk = Creature {
            id: "husk".into(),
            name: "Husk".into(),
            kind: "undead".into(),
            size: "medium".into(),
            hp: 40,
            actions: vec![Feature { name: "Claw".into(), description: "Melee Weapon Attack: +5 to hit, reach 5 ft., one target. Hit: 5 (1d4 + 3) slashing damage. The target must succeed on a DC 12 Constitution saving throw or be cursed. The cursed target can't regain hit points.".into(), attack: Some(crate::model::Attack { to_hit: 5, damage: "1d4 + 3".into(), reach: "reach 5 ft., one target".into(), damage_type: "slashing".into(), ..Default::default() }), ..Default::default() }],
            ..Default::default()
        };
        w.library.insert(Entry::Creature(queen), None);
        w.library.insert(Entry::Creature(husk), None);
        let spell = |id: &str, level: u32| Spell { id: id.into(), name: id.into(), level, range: "60 feet".into(), duration: "Instantaneous".into(), casting_time: "1 action".into(), ..Default::default() };
        w.library.insert(Entry::Spell(Spell { duration: "1 hour".into(), area: Some(Area { shape: "cube".into(), size: 20, width: None }), description: "Sticky threads fill a 20-foot cube. The threads are difficult terrain.".into(), ..spell("threads", 1) }), None);
        w.library.insert(Entry::Spell(Spell { duration: "1 minute".into(), modifiers: vec![crate::model::Modifier { target: "ac".into(), value: "2".into(), ..Default::default() }], ..spell("shell", 1) }), None);
        w.library.insert(Entry::Spell(Spell { duration: "Concentration, up to 1 minute".into(), concentration: true, school: "illusion".into(), save: "int".into(), description: "The target must make an Intelligence saving throw or believe in a waking dream. It can use its action to examine it with an Intelligence (Investigation) check against your spell save DC, and the spell ends on a success.".into(), ..spell("daydream", 2) }), None);
        w.campaign.characters.push(Character { id: "ann".into(), name: "Ann".into(), hp: HitPoints { current: 40, max_override: Some(80), ..Default::default() }, classes: vec![ClassLevel { class: "mage".into(), level: 5, ..Default::default() }], ..Default::default() });
        for (k, x, i) in [("queen", 10, 12), ("husk", 14, 9), ("husk", 16, 5)] {
            let mut c = w.combatant_from_creature(k, None).unwrap();
            (c.pos, c.initiative, c.visible) = (Some(Pos::new(x, 10)), i, true);
            w.campaign.encounter.combatants.push(c);
        }
        let c = w.campaign.encounter.combatants.last_mut().unwrap();
        (c.id, c.name, c.kind) = ("ann-token".into(), "Ann".into(), CombatantKind::Pc { id: "ann".into() });
        let (me, husk) = (w.campaign.encounter.combatants[0].id.clone(), w.campaign.encounter.combatants[1].id.clone());
        w.sync_combatant_from_pc("ann");
        w.set_in_lair(&me, true);
        w.start_encounter();
        to(&mut w, "lair");
        (w, me, husk, "ann-token".into())
    }

    fn to(w: &mut World, who: &str) {
        for _ in 0..12 {
            w.next_turn();
            let now = w.campaign.encounter.current().unwrap();
            if now.id == who || (who == "lair" && now.lair_of().is_some()) {
                return;
            }
        }
        panic!("{who} never has a turn");
    }

    fn act(w: &mut World, me: &str, name: &str, on: &[&str], at: Option<(i32, i32)>) -> Result<String, String> {
        let d = w.deeds_of(me).into_iter().find(|d| d.name == name).expect("an effect");
        let on: Vec<String> = on.iter().map(|s| s.to_string()).collect();
        let Some(way @ Way::Act(..)) = d.ways.first().cloned() else { panic!("{name} isn't read") };
        w.creature_act(me, &d.id, &way, &on, at.map(|(x, y)| Aim { x, y, angle: 0.0, way: 0 }).as_ref(), Default::default()).map(|r| r.text)
    }

    /// Ann's player rolls what she is asked for: this on the d20.
    fn roll(w: &mut World, dice: &[u32]) -> String {
        let id = w.campaign.asks.iter().find(|a| a.total.is_none()).expect("a roll asked for").id;
        w.rng.script(dice.to_vec());
        let r = w.answer_ask("ann", id).unwrap().text;
        w.rng.end_script();
        r
    }

    #[test]
    fn slow_ground_and_mud_that_sets() {
        let (mut w, me, _, ann) = world();
        act(&mut w, &me, "Mire", &[&ann], Some((16, 10))).unwrap();
        roll(&mut w, &[2]);
        let held = |w: &World| w.effects_on("ann-token").into_iter().find(|e| !e.free_by.is_empty());
        let e = held(&w).expect("stuck in it");
        assert_eq!((e.free_dc, e.free_words().as_str()), (15, "Strength"));
        assert!(w.pc_break_free("ann", e.id).is_err(), "not her turn");
        to(&mut w, &ann);
        w.rng.script(vec![14]);
        assert_eq!(w.pc_break_free("ann", e.id).unwrap().hit, Some(false));
        w.rng.end_script();
        to(&mut w, "lair");
        assert_eq!(held(&w).unwrap().free_dc, 20, "it hardened");
        to(&mut w, &ann);
        w.rng.script(vec![20]);
        assert_eq!(w.pc_break_free("ann", e.id).unwrap().hit, Some(true));
        w.rng.end_script();
        assert!(held(&w).is_none() && !w.campaign.encounter.find(&ann).unwrap().conditions.iter().any(|c| c == "restrained"));
        // the mud is still there, and slow to cross
        let from = w.campaign.encounter.find(&ann).unwrap().pos.unwrap();
        let slow = w.slow_ground(&ann);
        assert!(!slow.is_empty() && slow.values().all(|n| *n == 2));
        let there = *slow.keys().find(|p| p.x == from.x && **p != from && (p.y - from.y).abs() == 1).unwrap();
        assert_eq!(w.move_token(&ann, there, true, 6).unwrap(), 10);
        assert_eq!(w.map_view(&crate::view::Viewer::Character("ann".into())).slow.len(), slow.len(), "her map shows it");
        // the DM's own hand isn't slowed
        assert_eq!(w.move_token(&ann, Pos::new(30, 30), false, 0).unwrap(), 0);
    }

    #[test]
    fn roots_by_the_walls() {
        let (mut w, me, husk, ann) = world();
        w.campaign.map.walls.push(crate::model::Wall { x1: 18.0, y1: 0.0, x2: 18.0, y2: 40.0, ..Default::default() });
        act(&mut w, &me, "Roots", &[], None).unwrap();
        w.campaign.encounter.find_mut(&husk).unwrap().pos = Some(Pos::new(17, 12));
        to(&mut w, &husk);
        assert!(w.effects_on(&husk).is_empty(), "the queen's own side is left alone");
        to(&mut w, &ann);
        roll(&mut w, &[3]);
        let has = |w: &World| w.campaign.encounter.find("ann-token").unwrap().conditions.iter().any(|c| c == "grappled");
        assert!(has(&w));
        // the Escape button she knows
        w.rng.script(vec![16]);
        assert_eq!(w.pc_escape("ann").unwrap().hit, Some(true));
        w.rng.end_script();
        assert!(!has(&w));
        // far from any wall nothing happens; and it all ends two rounds on
        w.campaign.encounter.find_mut(&ann).unwrap().pos = Some(Pos::new(8, 20));
        to(&mut w, &ann);
        assert!(w.waiting_rolls().is_empty());
        to(&mut w, "lair");
        assert!(w.campaign.map.lasting.is_empty());
    }

    #[test]
    fn lightning_in_the_water() {
        let (mut w, me, husk, ann) = world();
        w.campaign.map.set_tile(14, 10, crate::model::tile::WATER);
        let r = act(&mut w, &me, "Storm Water", &[&husk, &ann], Some((10, 10)));
        assert!(r.is_ok(), "{r:?}");
        assert!(w.effects_on(&ann).is_empty(), "on dry land");
        assert_eq!(w.deal_damage_as(&husk, 5, "lightning", true).0, 10);
        assert_eq!(w.deal_damage_as(&husk, 5, "fire", true).0, 5);
        to(&mut w, "lair");
        assert_eq!(w.deal_damage_as(&husk, 5, "lightning", true).0, 5);
    }

    #[test]
    fn a_link_shares_the_damage() {
        let (mut w, me, husk, ann) = world();
        let hp = |w: &World, id: &str| w.campaign.encounter.find(id).unwrap().hp;
        act(&mut w, &me, "Link", &[&ann], None).unwrap();
        w.deal_damage_as(&me, 11, "fire", true);
        assert_eq!((hp(&w, &me), hp(&w, &ann)), (90, 40), "it waits on her save");
        roll(&mut w, &[2]);
        assert_eq!((hp(&w, &me), hp(&w, &ann)), (85, 34));
        w.deal_damage_as(&me, 11, "fire", true);
        roll(&mut w, &[19]);
        assert_eq!((hp(&w, &me), hp(&w, &ann)), (74, 34));
        // the DM clears the ask: the queen takes it all
        w.deal_damage_as(&me, 4, "fire", true);
        let id = w.campaign.asks.iter().find(|a| a.total.is_none()).unwrap().id;
        w.drop_ask(id);
        assert_eq!((hp(&w, &me), w.waiting_rolls().len()), (70, 0));
        // a creature's save is rolled at once
        to(&mut w, "lair");
        act(&mut w, &me, "Link", &[&husk], None).unwrap();
        w.rng.script(vec![1]);
        w.deal_damage_as(&me, 10, "fire", true);
        w.rng.end_script();
        assert_eq!((hp(&w, &me), hp(&w, &husk)), (65, 35));
    }

    #[test]
    fn casting_through_the_pain() {
        let (mut w, me, _, ann) = world();
        w.campaign.character_mut("ann").unwrap().spells.known.push("shell".into());
        act(&mut w, &me, "Thorny Words", &[], None).unwrap();
        let sp = w.library.spells["shell"].clone();
        to(&mut w, &ann);
        let r = w.pain_gate(&ann, &sp, 2, "").expect("a warning first");
        assert!(r.text.contains("Roll to push through"), "{}", r.text);
        // she thinks better of it, and the roll lapses with her turn
        to(&mut w, &me);
        assert!(w.waiting_rolls().is_empty());
        to(&mut w, "lair");
        act(&mut w, &me, "Thorny Words", &[], None).unwrap();
        to(&mut w, &ann);
        w.pain_gate(&ann, &sp, 2, "").unwrap();
        let line = roll(&mut w, &[1]);
        assert!(line.contains("wasted"), "{line}");
        let lost = 40 - w.campaign.encounter.find(&ann).unwrap().hp;
        assert!((2..=12).contains(&lost), "2d6 at 2nd level: {lost}");
        w.pain_gate(&ann, &sp, 2, "").unwrap();
        roll(&mut w, &[18]);
        assert!(w.pain_gate(&ann, &sp, 2, "").is_none(), "made: it can be cast");
        assert!(w.pain_gate(&ann, &sp, 5, "").is_none(), "5th level is free of it");
        // the DM's creatures: warned, then rolled
        assert!(w.pain_gate_creature(&me, &sp, 1).unwrap_err().contains("DC 15"));
        w.rng.script(vec![2, 3]);
        assert!(w.pain_gate_creature(&me, &sp, 1).unwrap().unwrap().contains("wasted"));
        w.rng.end_script();
    }

    #[test]
    fn where_magic_does_nothing() {
        let (mut w, me, _, ann) = world();
        w.library.insert(Entry::Item(Item { id: "ring".into(), name: "Ring".into(), rarity: "rare".into(), modifiers: vec![crate::model::Modifier { target: "ac".into(), value: "1".into(), ..Default::default() }], ..Default::default() }), None);
        w.campaign.character_mut("ann").unwrap().inventory.push(InventoryItem { item: "ring".into(), qty: 1, equipped: true, ..Default::default() });
        let ac = |w: &World| w.sheet("ann").unwrap().ac;
        let plain = ac(&w) - 1;
        w.creature_cast(&me, "shell", 1, std::slice::from_ref(&ann), None, RollMode::Normal, 13, 5).unwrap();
        assert_eq!(ac(&w), plain + 3);
        act(&mut w, &me, "Hush", &[&ann], None).unwrap();
        assert_eq!(ac(&w), plain, "neither ring nor spell");
        assert!(w.creature_cast(&me, "shell", 1, std::slice::from_ref(&ann), None, RollMode::Normal, 13, 5).unwrap_err().contains("antimagic"));
        to(&mut w, "lair");
        assert_eq!(ac(&w), plain + 3, "both work again");
        assert_eq!(w.effects_on(&ann)[0].rounds_left, Some(9), "the spell's time went by");
    }

    #[test]
    fn a_dream_to_see_through() {
        let (mut w, me, husk, ann) = world();
        act(&mut w, &me, "Vision", &[&ann, &husk], None).unwrap();
        assert!(!w.campaign.table.iter().any(|t| t.text.contains("lair action")), "the players aren't told");
        roll(&mut w, &[1]);
        for id in w.effects_on(&husk).iter().map(|e| e.id).collect::<Vec<_>>() {
            w.end_effect(id, "");
        }
        let e = w.effects_on(&ann).into_iter().find(|e| e.has_rule(ILLUSION)).expect("she believes it");
        let before = w.campaign.encounter.find(&ann).unwrap().hp;
        w.illusion_hurts(&ann, e.id).unwrap();
        assert!(w.campaign.encounter.find(&ann).unwrap().hp < before);
        to(&mut w, "lair");
        assert!(act(&mut w, &me, "Wither", &[&ann], None).unwrap_err().contains("concentrating"));
        to(&mut w, &ann);
        w.rng.script(vec![20]);
        assert_eq!(w.pc_break_free("ann", e.id).unwrap().hit, Some(true));
        w.rng.end_script();
        to(&mut w, "lair");
        assert!(act(&mut w, &me, "Vision", &[&ann], None).unwrap_err().contains("immune"));
        act(&mut w, &me, "Wither", &[&ann], None).unwrap();
    }

    #[test]
    fn to_another_plane_and_back() {
        let (mut w, me, husk, ann) = world();
        act(&mut w, &me, "Elsewhere", &[&ann], None).unwrap();
        assert_eq!(w.sent_away(&me), 2);
        assert!(w.campaign.encounter.find(&ann).unwrap().pos.is_none());
        to(&mut w, &husk);
        assert!(w.creature_attack(&husk, 0, &ann, RollMode::Normal).unwrap_err().contains("another plane"));
        while w.campaign.encounter.current().unwrap().lair_of().is_none() && w.campaign.encounter.round < 4 {
            w.next_turn();
        }
        assert_eq!(w.lair_acting(), None, "passed over");
        let mire = w.deeds_of(&me).into_iter().find(|d| d.name == "Mire").unwrap();
        assert!(w.deed_ready(&me, &mire).is_err(), "no lair actions from there");
        w.come_back(&me);
        assert_eq!((w.sent_away(&me), w.campaign.encounter.find(&ann).unwrap().pos), (0, Some(Pos::new(16, 10))));
    }

    #[test]
    fn years_and_more_legendary_actions() {
        let (mut w, me, ..) = world();
        w.campaign.date = Some(crate::setting::GameDate { year: 1490, month: "1".into(), day: 1 });
        let id = w.deeds_of(&me).into_iter().find(|d| d.name == "Long Night").unwrap().id;
        assert!(w.shift_years(&me, &id, 11).is_err());
        w.shift_years(&me, &id, -7).unwrap();
        assert_eq!(w.campaign.date.as_ref().unwrap().year, 1483);
        assert_eq!(w.more_legendary(&me), Some(0));
        w.set_more_legendary(&me, 2);
        to(&mut w, "lair");
        assert_eq!(w.more_legendary(&me), Some(2), "kept from round to round");
    }

    #[test]
    fn nothing_heals_them() {
        let (mut w, me, husk, ann) = world();
        act(&mut w, &me, "Wither", &[&ann], None).unwrap();
        assert_eq!(w.heal(&ann, 9), 0);
        to(&mut w, "lair");
        assert_eq!(w.heal(&ann, 9), 9);
        // a hit that does the same, until its curse ends
        w.campaign.encounter.find_mut(&ann).unwrap().pos = Some(Pos::new(15, 10));
        to(&mut w, &husk);
        w.rng.script(vec![19]);
        w.creature_attack(&husk, 0, &ann, RollMode::Normal).unwrap();
        w.rng.end_script();
        roll(&mut w, &[2]);
        assert_eq!(w.cant_heal(&ann, true).as_deref(), Some("Claw"));
        let hp = w.campaign.character("ann").unwrap().hp.current;
        assert_eq!(w.heal(&ann, 9), 0);
        // a rest comes after the fight
        w.campaign.encounter.active = false;
        w.rest("ann", true).unwrap();
        assert_eq!(w.campaign.character("ann").unwrap().hp.current, hp, "nor does a night's sleep");
    }
}
