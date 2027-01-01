//! Creatures that call others to the fight: what comes, how many, whether it
//! works and for how long is read from the action's own text. The app rolls
//! for it, puts them beside the spot the DM picks, and gives each its own
//! initiative; they leave when their time is up or their summoner falls.

use crate::creature_actions::{damage_in, Act, number, plain, tidy, time_in};
use crate::expr::{self, Env};
use crate::grid::{self, Pos};
use crate::library::Library;
use crate::model::{Area, Character, CombatantKind, Creature, Spell};
use crate::play::ActionResult;
use crate::spellfx::Aim;
use crate::World;
use serde::{Deserialize, Serialize};

/// One thing an action can bring ("a 40 percent chance of summoning 1d4 mudlings").
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Summon {
    pub creature: String,
    /// How many: dice, or a number.
    pub count: String,
    /// Out of 100.
    pub chance: u32,
    /// Within so many feet of the summoner; 0 when it doesn't say.
    pub within: u32,
    /// How long they stay; None until something ends it.
    pub rounds: Option<u32>,
    /// They come after so many rounds (dice); empty, at once.
    pub after: String,
    /// Only while the summoner concentrates.
    pub concentration: bool,
    /// Damage the summoner takes when it fails (dice, type).
    pub harm: Option<(String, String)>,
    /// They act right after their summoner, on its initiative.
    pub same_turn: bool,
    /// Calling again sends the ones before away.
    pub replaces: bool,
    /// How they differ from the usual ones, for the DM.
    pub note: String,
}

/// Whose a summoned creature is, and how long it stays.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Summoned {
    pub by: String,
    /// Counted at the start of the summoner's turn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rounds_left: Option<u32>,
    /// What its summoner must keep concentrating on.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub while_on: String,
    /// The character whose player runs it; empty: a monster's.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub pc: String,
    /// The DM runs it for them now.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub dm_runs: bool,
    /// The spell or item, for a player's.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub from: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_attack: bool,
    /// It needs an order, a bonus action, given within so many feet (0: any).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub orders: Option<u32>,
    /// It has one: whom it was set on, or empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<String>,
    /// When concentration is lost it turns on its caller.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub breaks_free: bool,
    /// Any damage ends it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub fragile: bool,
    /// It acts right after its caller.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub same_turn: bool,
    /// Those called together share an initiative.
    #[serde(default)]
    pub group: u64,
    /// Kept on the character's sheet, under this number.
    #[serde(default)]
    pub kept: u64,
    /// It came along to another map, and has no place there yet.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub follows: bool,
}

/// Creatures on their way.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Arrival {
    pub creature: String,
    pub count: u32,
    #[serde(default)]
    pub same_turn: bool,
    /// Rounds until they come, counted at the start of the summoner's turn.
    pub rounds: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<Pos>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    pub summoned: Summoned,
}

/// "ogres", "swarms of bats", "wolves": the id of the creature.
pub(crate) fn named(words: &str, lib: &Library) -> Option<String> {
    let words = words.trim();
    let one = |w: &str| {
        let mut v = vec![w.to_string()];
        v.extend(w.strip_suffix("ves").map(|w| format!("{w}f")));
        v.extend(w.strip_suffix("es").map(str::to_string));
        v.extend(w.strip_suffix('s').map(str::to_string));
        v
    };
    let tries: Vec<String> = match words.split_once(" of ") {
        Some((head, tail)) => one(head).into_iter().map(|h| format!("{h} of {tail}")).collect(),
        None => one(words),
    };
    tries.into_iter().map(|t| Character::slug(&t)).find(|id| lib.creatures.contains_key(id))
}

const CALLS: [&str; 5] = ["summoning ", "summons ", "summon ", "calls ", "call "];

/// What an action's text says it can bring; empty for any other action.
pub fn read(c: &Creature, text: &str, lib: &Library) -> Vec<Summon> {
    let t = tidy(text);
    let verbs = ["summon", " calls ", " call ", "animates "];
    // (a corpse that rises tomorrow is no part of the fight)
    if !verbs.iter().any(|v| t.contains(v)) || t.contains("corpse") {
        return Vec::new();
    }
    let base = Summon {
        within: t.match_indices("within ").find_map(|(i, w)| number(&t[i + w.len()..])).unwrap_or(0),
        rounds: time_in(&t).or_else(|| t.split("up to ").skip(1).chain(t.split("vanishes after ").skip(1)).find_map(|r| time_in(&format!("for {r}")))).and_then(|d| crate::spellfx::rounds(&Spell { duration: d, ..Default::default() })),
        after: t.split_once("arrive in ").and_then(|(_, r)| r.split_whitespace().next()).filter(|d| d.starts_with(|c: char| c.is_ascii_digit())).unwrap_or("").to_string(),
        concentration: t.contains("maintains concentration"),
        same_turn: t.contains("on the same initiative count"),
        replaces: ["uses this action again", "uses this bonus action again"].iter().any(|w| t.contains(w)),
        chance: 100,
        ..Default::default()
    };
    let mut out: Vec<Summon> = Vec::new();
    // "one or two trees ... the same statistics as a treant, except ..."
    for lead in ["same statistics as a ", "same statistics as an ", "statistics like those of a ", "statistics like those of an "] {
        let Some((_, rest)) = t.split_once(lead) else { continue };
        let Some(id) = rest.split([',', '.']).next().and_then(|w| named(w, lib)) else { continue };
        let note = t.split(". ").find(|s| s.contains(lead)).map(|s| s.trim_end_matches('.').to_string()).unwrap_or_default();
        let most = if t.contains("one or two") || t.contains("up to two") { 2 } else { 1 };
        return (1..=most).map(|n| Summon { creature: id.clone(), count: n.to_string(), note: note.clone(), ..base.clone() }).collect();
    }
    for s in t.split(". ") {
        if s.contains("fails") {
            if let Some(d) = damage_in(s).into_iter().next() {
                out.iter_mut().for_each(|o| o.harm = Some(d.clone()));
            }
            continue;
        }
        if s.contains("can't summon") || !CALLS.iter().any(|v| s.contains(v)) {
            continue;
        }
        for part in s.split(", or attempts to ") {
            let chance = part.split_once(" percent").and_then(|(h, _)| h.rsplit(' ').next()).and_then(|n| n.parse().ok()).unwrap_or(100);
            // (what is named before the verb is the summoner)
            let Some(from) = CALLS.iter().filter_map(|v| part.find(v).map(|i| i + v.len())).min() else { continue };
            let words: Vec<&str> = part[from..].split_whitespace().collect();
            let mut i = 0;
            while i < words.len() {
                let q = words[i];
                let dice = q.split_once('d').is_some_and(|(a, b)| number(a).is_some() && number(b).is_some());
                let few = [("one", "1"), ("a", "1"), ("an", "1"), ("two", "2"), ("three", "3"), ("four", "4"), ("five", "5"), ("six", "6")];
                let count = if dice { q } else { few.iter().find(|(w, _)| *w == q).map_or("", |x| x.1) };
                i += 1;
                if count.is_empty() {
                    continue;
                }
                // the longest name that is a creature
                let rest: Vec<&str> = words[i..].iter().take(4).copied().collect();
                let clean = |n: usize| rest[..n.min(rest.len())].join(" ").trim_end_matches([',', '.', ';']).to_string();
                let found = (1..=rest.len()).rev().find_map(|n| {
                    let w = clean(n);
                    // not across a comma
                    (!w.contains(',')).then(|| named(&w, lib)).flatten().map(|id| (n, id))
                });
                // "three hounds (use the wolf stat block)"
                let block = || part.split_once("(use the ").and_then(|(_, r)| r.split_once(" stat block")).and_then(|(n, _)| named(n, lib));
                let (n, id) = match found {
                    Some(x) => x,
                    None if block().is_some() => match block() {
                        Some(id) => (words.len() - i, id),
                        None => continue,
                    },
                    None if part.contains("of its kind") && dice => (1, c.id.clone()),
                    None => continue,
                };
                let add = |id: String| Summon { creature: id, count: count.into(), chance, ..base.clone() };
                out.push(add(id));
                // "swarms of bats or rats"
                if let (Some((head, _)), Some(&"or"), Some(other)) = (clean(n).split_once(" of "), words.get(i + n), words.get(i + n + 1)) {
                    out.extend(named(&format!("{head} of {}", other.trim_end_matches([',', '.'])), lib).map(add));
                }
                i += n;
            }
        }
    }
    let mut seen: Vec<Summon> = Vec::new();
    out.retain(|s| {
        let new = !seen.contains(s);
        seen.push(s.clone());
        new
    });
    out
}

impl Summon {
    /// "1d4 Mudling", for a button.
    pub fn label(&self, lib: &Library) -> String {
        let name = lib.creatures.get(&self.creature).map_or(self.creature.as_str(), |c| c.name.as_str());
        format!("{} {name}", self.count)
    }

    /// The spot they appear by, as a spell to aim on the map.
    pub(crate) fn spell(&self, id: &str, lib: &Library) -> Spell {
        let act = Act { calls: self.brief(), ..Default::default() };
        Spell {
            id: id.into(),
            name: format!("Summon {}", self.label(lib)),
            level: 1,
            casting_time: "1 action".into(),
            range: if self.within > 0 { format!("{} feet", self.within) } else { "Special".into() },
            duration: "Instantaneous".into(),
            description: self.note.clone(),
            area: Some(Area { shape: "sphere".into(), size: 5, width: None }),
            stays: Some(false),
            act: Some(Box::new(act)),
            ..Default::default()
        }
    }

    /// "50% chance · 1 minute · within 60 ft".
    pub fn brief(&self) -> String {
        let mut out = Vec::new();
        if self.chance < 100 {
            out.push(format!("{}% chance", self.chance));
        }
        if !self.after.is_empty() {
            out.push(format!("in {} rounds", self.after));
        }
        if let Some(r) = self.rounds {
            out.push(format!("stays {}", crate::spellfx::time_left(r)));
        }
        if self.concentration {
            out.push("while it concentrates".into());
        }
        if self.within > 0 {
            out.push(format!("within {} ft", self.within));
        }
        out.join(" · ")
    }
}

/// Not in the fight, or a creature at 0 hit points.
fn fallen(c: Option<&crate::model::Combatant>) -> bool {
    c.is_none_or(|c| matches!(c.kind, CombatantKind::Creature { .. }) && c.hp_max > 0 && c.hp <= 0)
}

impl World {
    /// The character whose player runs this creature.
    pub fn run_by(&self, cid: &str) -> Option<String> {
        let s = self.campaign.encounter.find(cid)?.summoned.as_ref()?;
        (!s.pc.is_empty() && !s.dm_runs).then(|| s.pc.clone())
    }

    pub(crate) fn summon(&mut self, by: &str, action: &str, s: &Summon, aim: Option<&Aim>) -> Result<ActionResult, String> {
        self.can_act(by)?;
        let me = self.campaign.encounter.find(by).cloned().ok_or("no such combatant")?;
        if me.summoned.is_some() {
            return Err(format!("{} was summoned itself, and can't summon others", me.name));
        }
        let at = aim.map(|a| Pos::new(a.x, a.y));
        if let (Some(at), Some(stand), true) = (at, self.stand(by), s.within > 0 && self.campaign.settings.enforce_range) {
            let far = grid::footprint_distance(&grid::footprint(stand.pos, stand.side), &[at], self.campaign.settings.distance_rule) * self.campaign.map.feet_per_square as f64;
            if far > s.within as f64 {
                return Err(format!("that is {far:.0} feet away: they appear within {} feet", s.within));
            }
        }
        let who = if me.visible { me.name.clone() } else { "Something unseen".to_string() };
        let name = self.library.creatures.get(&s.creature).map(|c| c.name.clone()).ok_or("the library has no such creature")?;
        let action = plain(action).to_string();
        if s.chance < 100 {
            self.rng.about(format!("{}: {action} works on {} or less", me.name, s.chance));
            let d = expr::roll("1d100", &Env::new(), &mut self.rng).map(|r| r.int()).unwrap_or(100);
            let works = d <= s.chance as i64;
            self.campaign.log(format!("{}: {action} {} (rolled {d}, needs {} or less)", me.name, if works { "works" } else { "fails" }, s.chance));
            if !works {
                let mut text = "calls for help, and nothing comes".to_string();
                if let Some((dice, kind)) = &s.harm {
                    self.rng.about(format!("{}: damage from the failed {action}", me.name));
                    let n = expr::roll(dice, &Env::new(), &mut self.rng).map(|r| r.int() as i32).unwrap_or(0);
                    let (lost, note) = self.deal_damage(by, n, kind);
                    text.push_str(&format!(" · it takes {lost} {kind}{note}"));
                }
                self.campaign.say(&who, text.clone(), "spell");
                self.touch();
                return Ok(ActionResult { text, hit: Some(false), total: d, damage: 0 });
            }
        }
        let roll = |w: &mut World, dice: &str, about: String| {
            w.rng.about(about);
            expr::roll(dice, &Env::new(), &mut w.rng).map(|r| r.int().max(1) as u32).unwrap_or(1)
        };
        let count = if s.count.contains('d') { roll(self, &s.count, format!("{}: how many come ({name})", me.name)) } else { s.count.parse().unwrap_or(1) };
        if s.concentration {
            let _ = self.end_concentration(by);
            if let Some(c) = self.campaign.encounter.find_mut(by) {
                c.concentrating_on = action.clone();
            }
        }
        if s.replaces {
            let before: Vec<String> = self.campaign.encounter.combatants.iter().filter(|c| c.summoned.as_ref().is_some_and(|x| x.by == by) && matches!(&c.kind, CombatantKind::Creature { template } if *template == s.creature)).map(|c| c.id.clone()).collect();
            for id in before {
                self.leaves(&id, "others are called");
            }
        }
        let summoned = Summoned { by: by.into(), rounds_left: s.rounds, while_on: if s.concentration { action } else { String::new() }, ..Default::default() };
        let coming = Arrival { creature: s.creature.clone(), count, same_turn: s.same_turn, rounds: 0, at, note: s.note.clone(), summoned };
        let text = if s.after.is_empty() {
            self.arrive(&coming);
            format!("summons {count} × {name}")
        } else {
            let rounds = roll(self, &s.after, format!("{}: rounds until they come", me.name));
            self.campaign.encounter.arriving.push(Arrival { rounds, ..coming });
            self.campaign.log(format!("{}: {count} × {name} will come in {rounds} round{}", me.name, if rounds == 1 { "" } else { "s" }));
            "calls for help".to_string()
        };
        self.campaign.say(&who, text.clone(), "spell");
        self.touch();
        Ok(ActionResult { text, hit: Some(true), total: count as i64, damage: 0 })
    }

    /// They come: near the spot, each with its own initiative.
    fn arrive(&mut self, a: &Arrival) {
        let now = self.campaign.encounter.current().map(|c| c.id.clone());
        let Some(me) = self.campaign.encounter.find(&a.summoned.by).cloned() else { return };
        for n in 1..=a.count {
            let Some(mut c) = self.combatant_from_creature(&a.creature, None) else { return };
            if a.count > 1 {
                c.name = format!("{} {n}", c.name);
                let taken = |w: &World, name: &str| w.campaign.encounter.combatants.iter().any(|x| x.name == name);
                let base = c.name.rsplit_once(' ').map(|x| x.0.to_string()).unwrap_or_default();
                let free = (n..).find(|k| !taken(self, &format!("{base} {k}")));
                c.name = format!("{base} {}", free.unwrap_or(n));
            }
            c.visible = me.visible;
            c.notes = a.note.clone();
            c.summoned = Some(Box::new(a.summoned.clone()));
            c.pos = a.at.or(me.pos).and_then(|at| self.free_near(at, self.library.rules.size_squares(&c.size)));
            let bonus = self.library.creatures.get(&a.creature).map(|x| x.abilities.modifier("dex")).unwrap_or(0);
            if a.same_turn {
                c.initiative = me.initiative;
                let e = &mut self.campaign.encounter;
                let i = e.combatants.iter().position(|x| x.id == me.id).map_or(e.combatants.len(), |i| i + n as usize);
                e.combatants.insert(i.min(e.combatants.len()), c);
                continue;
            }
            if self.campaign.encounter.active {
                self.rng.about(format!("{}: initiative", c.name));
                c.initiative = self.d20_mode(Default::default()).0 + bonus;
                self.campaign.log(format!("{} joins the fight on initiative {}", c.name, c.initiative));
            }
            self.campaign.encounter.combatants.push(c);
        }
        if a.same_turn {
            // they stand right behind it: only the turn is found again
            let e = &mut self.campaign.encounter;
            if let Some(i) = now.and_then(|id| e.combatants.iter().position(|c| c.id == id)) {
                e.turn = i;
            }
        } else if self.campaign.encounter.active {
            self.campaign.encounter.resort(now.as_deref());
        }
    }

    /// The nearest place to `at` with room for a token of that side.
    pub(crate) fn free_near(&self, at: Pos, side: u32) -> Option<Pos> {
        let side = side.max(1);
        let map = &self.campaign.map;
        let rules = &self.library.rules;
        let taken: Vec<Pos> = self.campaign.encounter.combatants.iter().filter(|c| !c.is_down()).filter_map(|c| c.pos.map(|p| grid::footprint(p, rules.size_squares(&c.size)))).flatten().collect();
        let fits = |p: Pos| grid::footprint(p, side).iter().all(|q| q.x >= 0 && q.y >= 0 && q.x < map.width as i32 && q.y < map.height as i32 && !map.solid(q.x, q.y) && !taken.contains(q));
        (0..=20i32).find_map(|r| {
            let ring = (-r..=r).flat_map(|dy| (-r..=r).map(move |dx| (dx, dy))).filter(|(dx, dy)| dx.abs().max(dy.abs()) == r);
            let mut spots: Vec<(i32, i32)> = ring.collect();
            spots.sort_by_key(|(dx, dy)| dx * dx + dy * dy);
            // (same side of the walls)
            spots.into_iter().map(|(dx, dy)| Pos::new(at.x + dx, at.y + dy)).find(|p| fits(*p) && (r == 0 || crate::vision::find_path(map, at, *p, 1, 24).is_some()))
        })
    }

    /// The start of a summoner's turn: a round less for what it called, and
    /// those on their way come nearer.
    pub(crate) fn summon_rounds(&mut self, by: &str) {
        let mut over = Vec::new();
        for c in &mut self.campaign.encounter.combatants {
            let Some(n) = c.summoned.as_mut().filter(|s| s.by == by).and_then(|s| s.rounds_left.as_mut()) else { continue };
            *n = n.saturating_sub(1);
            if *n == 0 {
                over.push(c.id.clone());
            }
        }
        for id in over {
            self.leaves(&id, "its time is up");
        }
        let waiting = std::mem::take(&mut self.campaign.encounter.arriving);
        for mut a in waiting {
            if a.summoned.by == by {
                a.rounds = a.rounds.saturating_sub(1);
                if a.rounds == 0 {
                    self.arrive(&a);
                    let name = self.library.creatures.get(&a.creature).map(|c| c.name.clone()).unwrap_or_default();
                    let seen = self.campaign.encounter.find(by).is_some_and(|c| c.visible);
                    let line = format!("{} × {name} arrive", a.count);
                    if seen { self.campaign.say("", line, "spell") } else { self.campaign.log(line) };
                    continue;
                }
            }
            self.campaign.encounter.arriving.push(a);
        }
    }

    /// Its summoner sends them away.
    pub fn dismiss_summoned(&mut self, by: &str) {
        let ids: Vec<String> = self.campaign.encounter.combatants.iter().filter(|c| c.summoned.as_ref().is_some_and(|s| s.by == by)).map(|c| c.id.clone()).collect();
        for id in ids {
            self.leaves(&id, "dismissed");
        }
        self.campaign.encounter.arriving.retain(|a| a.summoned.by != by);
        self.touch();
    }

    pub(crate) fn leaves(&mut self, id: &str, why: &str) {
        let Some(c) = self.campaign.encounter.find(id).cloned() else { return };
        self.leave_fight(id);
        // one that stayed with its character is gone for good at 0 hit points
        if let Some(s) = c.summoned.as_ref().filter(|s| s.kept > 0 && s.kept < crate::sidekicks::KEPT && c.hp <= 0) {
            if let Some(ch) = self.campaign.character_mut(&s.pc) {
                ch.companions.retain(|x| x.id != s.kept);
            }
        }
        let line = format!("{} is gone ({why})", c.name);
        if c.visible { self.campaign.say("", line, "spell") } else { self.campaign.log(line) };
    }

    /// Take a combatant out; when it was its turn, the next one's starts.
    pub fn leave_fight(&mut self, id: &str) {
        let e = &mut self.campaign.encounter;
        let now = e.active && e.current().is_some_and(|c| c.id == id);
        let last = e.turn + 1 == e.combatants.len();
        e.remove(id);
        if now && !e.combatants.is_empty() {
            if last {
                e.round += 1;
            }
            self.fresh_turn();
            self.announce_turn();
        }
    }

    /// Something in the fight belongs to someone who fell or left.
    pub fn fight_untidy(&self) -> bool {
        let e = &self.campaign.encounter;
        let gone = |id: &str| fallen(e.find(id));
        e.combatants.iter().any(|c| !self.called_ends(c).is_empty() || c.lair_of().is_some_and(gone) || c.summoned.as_ref().is_some_and(|s| gone(&s.by) || (!s.while_on.is_empty() && e.find(&s.by).is_some_and(|b| b.concentrating_on != s.while_on))))
            || e.arriving.iter().any(|a| gone(&a.summoned.by))
            || self.campaign.map.lasting.iter().any(|l| !l.clock.is_empty() && gone(&l.by))
    }

    /// What goes with someone who fell or left: those it summoned, its lair's
    /// turn, and what its lair left on the map.
    pub fn tidy_fight(&mut self) {
        let e = &self.campaign.encounter;
        let gone = |id: &str| fallen(e.find(id));
        let mut out: Vec<(String, &str)> = Vec::new();
        for c in &e.combatants {
            let why = self.called_ends(c);
            if !why.is_empty() {
                out.push((c.id.clone(), why));
            } else if let Some(s) = &c.summoned {
                if gone(&s.by) {
                    out.push((c.id.clone(), "its summoner fell"));
                } else if !s.while_on.is_empty() && e.find(&s.by).is_some_and(|b| b.concentrating_on != s.while_on) {
                    out.push((c.id.clone(), "its summoner lost concentration"));
                }
            }
        }
        let lairs: Vec<String> = e.combatants.iter().filter(|c| c.lair_of().is_some_and(gone)).map(|c| c.id.clone()).collect();
        let holds: Vec<u64> = self.all_effects().into_iter().filter(|(_, x)| !x.clock.is_empty() && gone(&x.by)).map(|(_, x)| x.id).collect();
        let areas: Vec<u64> = self.campaign.map.lasting.iter().filter(|l| !l.clock.is_empty() && !l.spell.starts_with(crate::sight::DEATH) && gone(&l.by)).map(|l| l.id).collect();
        let coming: Vec<String> = e.arriving.iter().map(|a| a.summoned.by.clone()).filter(|b| gone(b)).collect();
        if out.is_empty() && lairs.is_empty() && areas.is_empty() && holds.is_empty() && coming.is_empty() {
            return;
        }
        for (id, why) in out {
            if why == "free" { self.goes_free(&id) } else { self.leaves(&id, why) }
        }
        self.lair_clears((areas, holds));
        for id in lairs {
            self.leave_fight(&id);
        }
        self.campaign.encounter.arriving.retain(|a| !coming.contains(&a.summoned.by));
        self.touch();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Campaign, Entry, Feature, MapState};

    fn act(name: &str, text: &str) -> Feature {
        Feature { name: name.into(), description: text.into(), ..Default::default() }
    }

    fn library() -> Library {
        let mut l = Library::default();
        let c = |id: &str, name: &str| Creature { id: id.into(), name: name.into(), kind: "fiend".into(), size: "medium".into(), hp: 30, ..Default::default() };
        l.insert(Entry::Creature(Creature {
            actions: vec![
                act("Call Kin (1/Day)", "The caller chooses what to summon and attempts a magical summoning. A caller has a 40 percent chance of summoning 1d4 mudlings, two ash wolves, or one caller. A summoned creature appears in an unoccupied space within 30 feet of its summoner. It remains for 1 minute, until it or its summoner dies."),
                act("Howl", "The caller calls 2d4 swarms of gnats or mudlings. They arrive in 1d4 rounds and remain for 1 hour."),
                act("Pack (1/Day)", "The caller summons three hunting beasts (use the Ash Wolf stat block) within 10 feet. They take their turn on the same initiative count. They vanish when it uses this action again."),
                act("Plead", "The caller attempts to summon a mudling with a 30 percent chance of success. If the attempt fails, the caller takes 5 (1d10) psychic damage."),
            ],
            ..c("caller", "Caller")
        }), None);
        for (id, name) in [("mudling", "Mudling"), ("ash_wolf", "Ash Wolf"), ("swarm_of_gnats", "Swarm of Gnats")] {
            l.insert(Entry::Creature(c(id, name)), None);
        }
        l
    }

    fn world(dice: &[u32]) -> (World, String) {
        let mut w = World { library: library(), campaign: Campaign { map: MapState::new("Field", 30, 30), ..Default::default() }, ..Default::default() };
        w.rng.script(dice.to_vec());
        for (k, x, i) in [("caller", 10, 15), ("mudling", 20, 10)] {
            let mut c = w.combatant_from_creature(k, None).unwrap();
            (c.pos, c.initiative, c.visible) = (Some(Pos::new(x, 10)), i, true);
            w.campaign.encounter.combatants.push(c);
        }
        w.start_encounter();
        let id = w.campaign.encounter.combatants[0].id.clone();
        (w, id)
    }

    fn call(w: &mut World, by: &str, name: &str, which: usize, at: (i32, i32)) -> Result<ActionResult, String> {
        let d = w.deeds_of(by).into_iter().find(|d| d.name.starts_with(name)).unwrap();
        let way = d.ways[which].clone();
        w.creature_act(by, &d.id, &way, &[], Some(&Aim { x: at.0, y: at.1, angle: 0.0, way: 0 }), Default::default())
    }

    fn count(w: &World) -> usize {
        w.campaign.encounter.combatants.iter().filter(|c| c.summoned.is_some()).count()
    }

    #[test]
    fn what_comes_is_read_from_the_text() {
        let l = library();
        let c = &l.creatures["caller"];
        let of = |i: usize| read(c, &c.actions[i].description, &l).iter().map(|s| format!("{} {} {}%", s.count, s.creature, s.chance)).collect::<Vec<_>>();
        assert_eq!(of(0), ["1d4 mudling 40%", "2 ash_wolf 40%", "1 caller 40%"]);
        assert_eq!(of(2), ["3 ash_wolf 100%"]);
        assert_eq!(of(3), ["1 mudling 30%"]);
        let kin = &read(c, &c.actions[0].description, &l)[0];
        assert_eq!((kin.within, kin.rounds), (30, Some(10)));
        assert_eq!(read(c, &c.actions[1].description, &l)[0].after, "1d4");
        assert!(read(c, "The caller bites.", &l).is_empty());
        assert_eq!(read(c, &c.actions[3].description, &l)[0].harm, Some(("1d10".into(), "psychic".into())));
    }

    #[test]
    fn they_come_and_go_with_their_summoner() {
        // 40 of 100 works; three come; their initiative rolls
        let (mut w, me) = world(&[40, 3, 12, 5, 18]);
        assert!(call(&mut w, &me, "Call Kin", 0, (25, 10)).unwrap_err().contains("30 feet"));
        call(&mut w, &me, "Call Kin", 0, (13, 10)).unwrap();
        assert_eq!(count(&w), 3);
        let e = &w.campaign.encounter;
        assert_eq!(e.current().unwrap().id, me, "the turn stays the summoner's");
        assert!(e.combatants.windows(2).all(|p| p[0].initiative >= p[1].initiative));
        let spots: std::collections::BTreeSet<_> = e.combatants.iter().map(|c| c.pos).collect();
        assert_eq!(spots.len(), e.combatants.len(), "each has a place of its own");
        assert!(call(&mut w, &me, "Call Kin", 0, (13, 10)).is_err(), "once a day");
        w.campaign.encounter.find_mut(&me).unwrap().hp = 0;
        w.tidy_fight();
        assert_eq!(count(&w), 0);
    }

    #[test]
    fn it_can_fail_and_hurt() {
        let (mut w, me) = world(&[31, 6]);
        let r = call(&mut w, &me, "Plead", 0, (12, 10)).unwrap();
        assert_eq!((r.hit, count(&w)), (Some(false), 0));
        assert_eq!(w.campaign.encounter.find(&me).unwrap().hp, 24);
    }

    #[test]
    fn time_runs_out_and_the_summoned_call_nobody() {
        let (mut w, me) = world(&[10, 9]);
        call(&mut w, &me, "Call Kin", 2, (12, 10)).unwrap();
        let kin = w.campaign.encounter.combatants.iter().find(|c| c.summoned.is_some()).unwrap().id.clone();
        assert!(call(&mut w, &kin, "Call Kin", 0, (12, 12)).unwrap_err().contains("summoned itself"));
        for round in 1..=10 {
            assert_eq!(count(&w), 1, "round {round}");
            for _ in 0..3 {
                w.next_turn();
            }
        }
        assert_eq!(count(&w), 0);
        assert_eq!(w.campaign.encounter.current().unwrap().id, me);
    }

    #[test]
    fn late_ones_and_those_that_share_its_turn() {
        // two rounds away; four of them; their initiatives
        let (mut w, me) = world(&[4, 2, 1, 1, 1, 1]);
        call(&mut w, &me, "Howl", 0, (12, 10)).unwrap();
        assert_eq!(count(&w), 0);
        (0..2).for_each(|_| w.next_turn());
        assert_eq!(count(&w), 0);
        (0..2).for_each(|_| w.next_turn());
        assert_eq!(count(&w), 4);

        let (mut w, me) = world(&[]);
        call(&mut w, &me, "Pack", 0, (11, 10)).unwrap();
        let ids = |w: &World| w.campaign.encounter.combatants.iter().map(|c| c.summoned.is_some()).collect::<Vec<_>>();
        assert_eq!(ids(&w), [false, true, true, true, false], "right behind their summoner");
        w.mark_deed(&me, "Pack (1/Day)", 0);
        call(&mut w, &me, "Pack", 0, (11, 10)).unwrap();
        assert_eq!(count(&w), 3, "the ones before went");
        w.dismiss_summoned(&me);
        assert_eq!(count(&w), 0);
    }
}
