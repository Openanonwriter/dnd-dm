//! Creatures a player's character called: they fight on the party's side,
//! their player runs them, and they go when their time is up. Those that
//! stay (a familiar, a steed, raised undead) are kept on the character
//! between fights. What a spell or item calls is read by [`crate::calling`].

use crate::asks::AskEffect;
use crate::calling::{self, CallPick, CallView, Calling, Numbers, Offer, What};
use crate::creature_actions::{Deed, Limit, Way};
use crate::creature_summons::Summoned;
use crate::expr::{self, Env};
use crate::grid::{self, Pos};
use crate::model::{Combatant, CombatantKind, Creature, Kind, Spell};
use crate::play::{ActionResult, RollMode};
use crate::sidekicks::KEPT;
use crate::spellfx::Aim;
use crate::World;
use serde::{Deserialize, Serialize};

fn is_false(b: &bool) -> bool {
    !*b
}

/// A creature that stays with a character, kept on their sheet.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Companion {
    pub id: u64,
    pub creature: String,
    pub name: String,
    pub hp: i32,
    pub hp_max: i32,
    /// The spell or item, and its id.
    #[serde(default)]
    pub from: String,
    #[serde(default)]
    pub key: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub no_attack: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub orders: Option<u32>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub same_turn: bool,
    /// Long rests until control over it lapses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub days: Option<u32>,
    /// Sent away, or left behind: it doesn't come along.
    #[serde(default, skip_serializing_if = "is_false")]
    pub away: bool,
    /// On the map (or in the fight) with its character now.
    #[serde(default, skip_serializing_if = "is_false")]
    pub out: bool,
}

/// Something called that the DM picks the creatures for.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PendingCall {
    pub id: u64,
    pub character: String,
    /// The spell's id, or the item's and its power's place.
    pub key: String,
    #[serde(default)]
    pub slot: u32,
    #[serde(default)]
    pub dc: i32,
    #[serde(default)]
    pub attack: i32,
    #[serde(default)]
    pub at: Option<Pos>,
}

/// What comes, once the player's (or DM's) pick is checked.
#[derive(Debug, Clone)]
pub(crate) struct Plan {
    from: String,
    key: String,
    calling: Calling,
    offer: Offer,
    picks: Vec<String>,
    at: Option<Pos>,
}

/// What a cast does about creatures.
#[derive(Debug, Clone)]
pub(crate) enum Call {
    Planned(Box<Plan>),
    /// The DM picks.
    Waits(PendingCall),
}

/// An attack on a companion's card.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CompanionAttack {
    /// Its place among the creature's actions.
    pub index: usize,
    pub name: String,
    pub line: String,
    #[serde(default)]
    pub melee: bool,
}

/// Something else it can do, with the spell each way of it is played as.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CompanionDeed {
    pub id: String,
    pub name: String,
    pub text: String,
    pub ways: Vec<CompanionWay>,
    /// Why it can't be used now.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub not_now: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CompanionWay {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spell: Option<Box<Spell>>,
}

/// A called creature as its player's phone shows it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CompanionView {
    /// Its combatant, when it is there; and its place on the sheet, when it stays.
    pub id: String,
    #[serde(default)]
    pub kept: u64,
    pub name: String,
    pub creature: String,
    pub from: String,
    pub hp: i32,
    pub hp_max: i32,
    #[serde(default)]
    pub temp_hp: i32,
    pub ac: i32,
    pub speed: String,
    #[serde(default)]
    pub conditions: Vec<String>,
    #[serde(default)]
    pub attacks: Vec<CompanionAttack>,
    #[serde(default)]
    pub deeds: Vec<CompanionDeed>,
    /// Its traits, senses and what the app leaves to the table.
    #[serde(default)]
    pub traits: Vec<(String, String)>,
    /// "can't attack", "obeys until your next long rest".
    #[serde(default)]
    pub limits: Vec<String>,
    /// Its turn now.
    #[serde(default)]
    pub turn: bool,
    /// Whether it has an order (None: it needs none).
    #[serde(default)]
    pub ordered: Option<bool>,
    #[serde(default)]
    pub move_left: Option<u32>,
    #[serde(default)]
    pub attacks_made: u32,
    #[serde(default)]
    pub away: bool,
    /// The DM runs it now.
    #[serde(default)]
    pub dm_runs: bool,
    #[serde(default)]
    pub opportunities: Vec<crate::tactics::Opportunity>,
    /// A sidekick: its class, its checks and spells, and what it can do.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sidekick: Option<Box<crate::sidekick_play::SidekickView>>,
}

/// What a player has a companion do.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CompanionReq {
    pub device_id: String,
    /// The combatant; for `out` and `away`, `kept` instead.
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub kept: u64,
    /// attack, act, order, dash, dodge, disengage, hide, stand_up, escape,
    /// opportunity, end_turn, dismiss, away, out; for a sidekick `cast` (the
    /// spell in `deed`, the slot in `index`) and `sidekick` (its move, or a
    /// check, in `deed`)
    pub action: String,
    /// The attack, or the way of a deed, by its place.
    #[serde(default)]
    pub index: usize,
    #[serde(default)]
    pub deed: String,
    #[serde(default)]
    pub targets: Vec<String>,
    #[serde(default)]
    pub mode: RollMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aim: Option<Aim>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dice: Option<Vec<u32>>,
}

/// The rolls asked about a creature itself (not of a caster about it).
fn its_own(e: &AskEffect) -> bool {
    !["area", "cord", "pain", "massive", "relentless", "concentration", "shake_off"].contains(&e.kind.as_str())
}

impl World {
    /// Whose player makes a combatant's rolls: a character's own, or the one
    /// who called it.
    pub(crate) fn roller(&self, cid: &str) -> Option<String> {
        self.pc_of(cid).or_else(|| self.run_by(cid))
    }

    /// The called creature a roll is about, when its player rolls for it.
    pub(crate) fn asked_creature(&self, character: &str, e: Option<&AskEffect>) -> Option<String> {
        let e = e.filter(|e| its_own(e))?;
        let s = self.campaign.encounter.find(&e.combatant)?.summoned.as_ref()?;
        (s.pc == character).then(|| e.combatant.clone())
    }

    /// The label, bonus and dice of a creature's roll.
    pub(crate) fn creature_line(&self, cid: &str, roll: &str) -> Option<(String, i32, String)> {
        let c = self.campaign.encounter.find(cid)?;
        let CombatantKind::Creature { template } = &c.kind else { return None };
        let cr = self.library.creatures.get(template)?;
        if roll == "initiative" {
            return Some((format!("{}: initiative", c.name), cr.abilities.modifier("dex"), String::new()));
        }
        let (what, key) = roll.split_once(':')?;
        let name = |k: &str| crate::sheet::ability_name(k);
        Some(match what {
            "save" => (format!("{}: {} save", c.name, name(key)), self.save_bonus(cid, key), crate::spell_effects::creature_dice(c, &[&format!("save.{key}"), "save.all"])),
            "check" => (format!("{}: {} check", c.name, name(key)), cr.abilities.modifier(key), String::new()),
            "skill" => {
                let mut w = key.replace('_', " ");
                w[..1].make_ascii_uppercase();
                (format!("{}: {w} check", c.name), self.creature_skill(cr, key), String::new())
            }
            _ => return None,
        })
    }

    /// Creatures made from a spell's own text go in the library again after
    /// it was read (or another campaign opened).
    pub(crate) fn know_called(&mut self) {
        for c in &self.campaign.called {
            if self.library.creatures.get(&c.id) != Some(c) {
                self.library.creatures.insert(c.id.clone(), c.clone());
            }
        }
    }

    pub(crate) fn make_known(&mut self, c: &Creature) {
        self.campaign.called.retain(|x| x.id != c.id);
        self.campaign.called.push(c.clone());
        self.know_called();
    }

    // -------------------------------------------------------------- calling

    /// What a spell or item calls when this character uses it, by its key.
    fn calling_for(&self, key: &str, slot: u32, by: &Numbers) -> Option<(String, Calling)> {
        if let Some(rest) = key.strip_prefix(crate::item_magic::PREFIX) {
            let (item, n) = rest.rsplit_once(":c")?;
            let it = self.library.items.get(item)?;
            let c = calling::of_item(it, &self.library).into_iter().nth(n.parse().ok()?)?;
            return Some((it.name.clone(), c.calling));
        }
        let sp = self.library.spells.get(key)?;
        Some((sp.name.clone(), calling::of_spell(sp, slot.max(sp.level), by, &self.library)?))
    }

    /// The creatures an offer allows at this table: none from a book that
    /// is off.
    fn allowed(&self, what: &What) -> Vec<crate::wild_shape::BeastChoice> {
        let mut v = calling::choices(what, &self.library);
        let off = self.library.off_packs(&self.campaign.settings);
        v.retain(|c| self.library.excluded_pack(Kind::Creature, &c.id, &off).is_none());
        v
    }

    /// The numbers a character casts this spell with.
    fn numbers_of(&self, character: &str, spell: &Spell) -> Numbers {
        let Some(s) = self.sheet(character) else { return Numbers::default() };
        let b = crate::play::casting_block(&self.library, &s, spell).or_else(|| s.spellcasting.first().cloned());
        b.map_or(Numbers { dc: 8 + s.proficiency_bonus, attack: s.proficiency_bonus }, |b| Numbers { dc: b.save_dc, attack: b.attack_bonus })
    }

    /// What this spell or item (its power's id) would bring, to pick from.
    pub fn call_view(&self, character: &str, key: &str, slot: u32) -> Option<CallView> {
        let by = self.library.spells.get(key).map(|s| self.numbers_of(character, s)).unwrap_or_default();
        let (_, c) = self.calling_for(key, slot, &by)?;
        let mut v = c.view(&self.library);
        for (o, x) in v.offers.iter_mut().zip(&c.offers) {
            o.creatures = self.allowed(&x.what);
        }
        v.dm_picks = c.dm_runs || self.campaign.settings.dm_picks_called;
        Some(v)
    }

    /// Before anything is paid: does this call something, and is the pick
    /// one its text allows?
    pub(crate) fn plan_call(&self, character: &str, key: &str, slot: u32, by: Numbers, pick: Option<&CallPick>) -> Result<Option<Call>, String> {
        let Some((from, calling)) = self.calling_for(key, slot, &by) else { return Ok(None) };
        let me = self.pc_combatant(character);
        if me.is_none() && !calling.kept {
            return Ok(None); // nowhere to bring them: the DM tells what comes
        }
        let at = pick.and_then(|p| p.at).map(|(x, y)| Pos::new(x, y));
        if let (Some(at), Some(stand), true) = (at, me.as_deref().and_then(|m| self.stand(m)), calling.within > 0 && self.campaign.settings.enforce_range) {
            let far = grid::footprint_distance(&grid::footprint(stand.pos, stand.side), &[at], self.campaign.settings.distance_rule) * self.campaign.map.feet_per_square as f64;
            if far > calling.within as f64 {
                return Err(format!("that is {far:.0} feet away: they appear within {} feet", calling.within));
            }
        }
        let Some(pick) = pick.filter(|_| !calling.dm_runs && !self.campaign.settings.dm_picks_called) else {
            return Ok(Some(Call::Waits(PendingCall { id: 0, character: character.into(), key: key.into(), slot, dc: by.dc, attack: by.attack, at })));
        };
        self.checked(from, key, calling, pick, at).map(|p| Some(Call::Planned(Box::new(p))))
    }

    fn checked(&self, from: String, key: &str, calling: Calling, pick: &CallPick, at: Option<Pos>) -> Result<Plan, String> {
        let offer = calling.offers.get(pick.offer).cloned().ok_or("pick what comes first")?;
        let list = self.allowed(&offer.what);
        let picks = match &offer.what {
            What::Keep(_) | What::Table(..) => Vec::new(),
            _ if pick.creatures.is_empty() && list.len() == 1 => vec![list[0].id.clone()],
            _ => pick.creatures.clone(),
        };
        if !matches!(offer.what, What::Keep(_) | What::Table(..)) {
            if picks.is_empty() {
                return Err(format!("{from}: pick which creature comes"));
            }
            if let Some(bad) = picks.iter().find(|p| !list.iter().any(|c| c.id == **p)) {
                let name = self.library.creatures.get(bad).map_or(bad.clone(), |c| c.name.clone());
                return Err(format!("{from} can't call a {name}"));
            }
            if picks.len() > 1 && offer.count.parse::<usize>().is_ok_and(|n| n != picks.len()) {
                return Err(format!("{from}: pick {} creatures, or one kind for all of them", offer.count));
            }
        }
        Ok(Plan { from, key: key.into(), calling, offer, picks, at })
    }

    /// They come (after the spell is cast and its concentration set). A line
    /// for the table.
    pub(crate) fn bring_called(&mut self, character: &str, call: Call) -> String {
        let p = match call {
            Call::Planned(p) => *p,
            Call::Waits(mut c) => {
                c.id = self.campaign.calls.iter().map(|x| x.id).max().unwrap_or(0) + 1;
                self.campaign.calls.push(c);
                return "your DM picks what comes".into();
            }
        };
        let Some(who) = self.campaign.character(character).map(|c| c.name.clone()) else { return String::new() };
        if let What::Keep(n) = p.offer.what {
            let mut kept = 0;
            if let Some(ch) = self.campaign.character_mut(character) {
                // those closest to breaking free first
                let mut list: Vec<&mut Companion> = ch.companions.iter_mut().filter(|c| c.key == p.key && c.days.is_some()).collect();
                list.sort_by_key(|c| c.days);
                for c in list.into_iter().take(n as usize) {
                    c.days = Some(1);
                    kept += 1;
                }
            }
            return if kept == 0 { "there is nothing under its control to keep".into() } else { format!("keeps control of {kept} for another day") };
        }
        let roll = |w: &mut World, dice: &str, about: String| {
            w.rng.about(about);
            expr::roll(dice, &Env::new(), &mut w.rng).map(|r| r.int().max(1) as u32).unwrap_or(1)
        };
        let count = p.offer.count.parse().unwrap_or(0);
        let count = if count > 0 { count } else { roll(self, &p.offer.count, format!("{}: how many come", p.from)) };
        let mut ids: Vec<String> = Vec::new();
        for i in 0..count as usize {
            ids.push(match &p.offer.what {
                What::Table(die, rows) => {
                    let n = roll(self, &format!("1d{die}"), format!("{}: which creature comes", p.from));
                    match rows.iter().find(|r| (r.0..=r.1).contains(&n)) {
                        Some(r) => r.2.clone(),
                        None => continue,
                    }
                }
                _ => p.picks.get(i).or(p.picks.first()).cloned().unwrap_or_default(),
            });
        }
        if let What::Made(list) = &p.offer.what {
            for c in list.iter().filter(|c| ids.contains(&c.id)) {
                self.make_known(c);
            }
        }
        let me = self.pc_combatant(character);
        // the ones called before go when the same is cast again
        if p.calling.concentration {
            if let Some(m) = me.as_deref() {
                let before: Vec<String> = self.campaign.encounter.combatants.iter().filter(|c| c.summoned.as_ref().is_some_and(|s| s.by == m && s.while_on == p.from)).map(|c| c.id.clone()).collect();
                for id in before {
                    self.leaves(&id, "others are called");
                }
            }
        }
        if p.calling.single {
            for id in self.kept_from(character, &p.key) {
                self.forget_companion(character, id, "another takes its place");
            }
        }
        let group = self.campaign.encounter.combatants.iter().filter_map(|c| c.summoned.as_ref()).map(|s| s.group).max().unwrap_or(0) + 1;
        let first = who.split_whitespace().next().unwrap_or(&who).to_string();
        let mut names: Vec<String> = Vec::new();
        let mut came: Vec<String> = Vec::new();
        for id in &ids {
            let Some(cr) = self.library.creatures.get(id).cloned() else { continue };
            let name = self.called_name(character, &format!("{first}'s {}", cr.name), ids.len() > 1);
            names.push(cr.name.clone());
            if p.calling.kept {
                let n = self.campaign.character(character).map_or(0, |c| c.companions.iter().map(|x| x.id).filter(|n| *n < KEPT).max().unwrap_or(0)) + 1;
                let c = Companion { id: n, creature: id.clone(), name, hp: cr.hp, hp_max: cr.hp, from: p.from.clone(), key: p.key.clone(), no_attack: p.calling.no_attack, orders: p.calling.orders, same_turn: p.calling.same_turn, days: p.calling.daily.then_some(1), away: false, out: me.is_some() };
                if let Some(ch) = self.campaign.character_mut(character) {
                    ch.companions.push(c.clone());
                }
                if let Some(m) = me.as_deref() {
                    came.extend(self.companion_comes(character, m, &c, p.at, group));
                }
                continue;
            }
            let Some(m) = me.clone() else { continue };
            let s = Summoned {
                by: m,
                rounds_left: p.calling.rounds,
                while_on: if p.calling.concentration { p.from.clone() } else { String::new() },
                pc: character.into(),
                dm_runs: p.calling.dm_runs,
                from: p.from.clone(),
                no_attack: p.calling.no_attack,
                orders: p.calling.orders,
                breaks_free: p.calling.breaks_free,
                fragile: p.calling.fragile,
                same_turn: p.calling.same_turn,
                group,
                ..Default::default()
            };
            came.extend(self.stand_up_called(id, &name, s, p.at, p.offer.note.clone()));
        }
        self.group_initiative(character, &came);
        let mut said: Vec<(String, u32)> = Vec::new();
        for n in names {
            match said.iter_mut().find(|(x, _)| *x == n) {
                Some(x) => x.1 += 1,
                None => said.push((n, 1)),
            }
        }
        if !p.offer.note.is_empty() {
            self.campaign.log(format!("{}: {}", p.from, p.offer.note));
        }
        format!("calls {}", said.iter().map(|(n, k)| if *k > 1 { format!("{k} × {n}") } else { n.clone() }).collect::<Vec<_>>().join(", "))
    }

    /// "Ann's Wolf", or "Ann's Wolf 2" beside another.
    fn called_name(&self, character: &str, base: &str, many: bool) -> String {
        let taken = |n: &str| self.campaign.encounter.combatants.iter().any(|c| c.name == n) || self.campaign.character(character).is_some_and(|c| c.companions.iter().any(|x| x.name == n));
        if !many && !taken(base) {
            return base.to_string();
        }
        (1..).map(|n| format!("{base} {n}")).find(|n| !taken(n)).unwrap_or_default()
    }

    /// Put one in the scene beside its caller (or the spot picked).
    fn stand_up_called(&mut self, creature: &str, name: &str, s: Summoned, at: Option<Pos>, note: String) -> Option<String> {
        let me = self.campaign.encounter.find(&s.by).cloned()?;
        let mut c = self.combatant_from_creature(creature, Some(name))?;
        let now = self.campaign.encounter.current().filter(|_| self.campaign.encounter.active).map(|c| c.id.clone());
        c.visible = me.visible;
        c.notes = note;
        c.pos = at.or(me.pos).filter(|_| me.pos.is_some()).and_then(|at| self.free_near(at, self.library.rules.size_squares(&c.size)));
        if s.dm_runs && self.campaign.encounter.active && !s.same_turn {
            self.rng.about(format!("{name}: initiative"));
            let ready = s.kept > KEPT && self.sidekick(s.kept - KEPT).and_then(|k| Some(self.library.sidekicks.class(&k.class)?.powers(k))).is_some_and(|p| p.iter().any(|p| p.does == "ready"));
            let mode = if ready { RollMode::Advantage } else { RollMode::Normal };
            c.initiative = self.aside(|w| w.d20_mode(mode).0) + self.library.creatures.get(creature).map_or(0, |x| x.abilities.modifier("dex"));
        }
        c.summoned = Some(Box::new(s));
        let id = c.id.clone();
        self.campaign.encounter.combatants.push(c);
        self.campaign.encounter.resort(now.as_deref());
        Some(id)
    }

    /// The app's own dice, also in the middle of a player's roll.
    fn aside<R>(&mut self, roll: impl FnOnce(&mut World) -> R) -> R {
        if self.rng.player().is_none() {
            return roll(self);
        }
        let held = self.rng.set_aside();
        let out = roll(self);
        self.rng.take_up(held);
        out
    }

    /// Called in the middle of a fight: one initiative for all of them,
    /// their player's to roll.
    fn group_initiative(&mut self, character: &str, ids: &[String]) {
        if !self.campaign.encounter.active {
            return;
        }
        let Some(first) = ids.iter().find(|id| self.campaign.encounter.find(id).is_some_and(|c| c.summoned.as_ref().is_some_and(|s| !s.same_turn && !s.dm_runs))) else { return };
        self.ask_called_initiative(character, &first.clone());
    }

    /// Ask a player for the initiative of what they called. With the optional
    /// initiative score nobody rolls.
    pub(crate) fn ask_called_initiative(&mut self, character: &str, cid: &str) {
        if let Some(s) = self.initiative_score().cloned() {
            let bonus = self.creature_line(cid, "initiative").map_or(0, |x| x.1);
            self.called_initiative(cid, s.base + bonus);
            return;
        }
        self.campaign.asks.retain(|a| !(a.total.is_none() && a.effect.as_ref().is_some_and(|e| e.kind == "initiative" && e.combatant == cid)));
        let effect = AskEffect { combatant: cid.into(), source: "Initiative".into(), kind: "initiative".into(), ..Default::default() };
        self.ask_for(character, "initiative", None, &crate::odds::Call { roll: "initiative", ..Default::default() }, effect);
    }

    /// The initiative rolled for one counts for all called with it.
    pub(crate) fn called_initiative(&mut self, cid: &str, total: i32) {
        let e = &mut self.campaign.encounter;
        let now = e.current().filter(|_| e.active).map(|c| c.id.clone());
        let group = e.find(cid).and_then(|c| c.summoned.as_ref()).map(|s| (s.pc.clone(), s.group)).filter(|g| !g.0.is_empty());
        for c in e.combatants.iter_mut() {
            if c.id == cid || (group.is_some() && c.summoned.as_ref().map(|s| (s.pc.clone(), s.group)) == group) {
                c.initiative = total;
            }
        }
        e.resort(now.as_deref());
        // Superior Inspiration, Perfect Self: something back when they have none
        if let Some(pc) = self.pc_of(cid) {
            self.initiative_refills(&pc);
        }
    }

    // ---------------------------------------------------- what the DM picks

    /// What the DM can pick for something called.
    pub fn pending_view(&self, id: u64) -> Option<(String, CallView)> {
        let c = self.campaign.calls.iter().find(|c| c.id == id)?;
        let (from, x) = self.calling_for(&c.key, c.slot, &Numbers { dc: c.dc, attack: c.attack })?;
        let mut v = x.view(&self.library);
        for (o, y) in v.offers.iter_mut().zip(&x.offers) {
            o.creatures = self.allowed(&y.what);
        }
        let who = self.campaign.character(&c.character).map(|c| c.name.clone()).unwrap_or_default();
        Some((format!("{who}: {from}"), v))
    }

    /// The DM picks what a player's spell or item brings.
    pub fn answer_call(&mut self, id: u64, pick: &CallPick) -> Result<String, String> {
        let c = self.campaign.calls.iter().find(|c| c.id == id).cloned().ok_or("that was answered")?;
        let (from, x) = self.calling_for(&c.key, c.slot, &Numbers { dc: c.dc, attack: c.attack }).ok_or("the app can't read what it calls any more")?;
        let plan = self.checked(from.clone(), &c.key, x, pick, c.at)?;
        self.campaign.calls.retain(|x| x.id != id);
        let line = self.bring_called(&c.character, Call::Planned(Box::new(plan)));
        let who = self.campaign.character(&c.character).map(|c| c.name.clone()).unwrap_or_default();
        self.campaign.say(&who, format!("{from} {line}"), "spell");
        self.touch();
        Ok(line)
    }

    pub fn drop_call(&mut self, id: u64) {
        self.campaign.calls.retain(|x| x.id != id);
        self.touch();
    }

    // ----------------------------------------------- those that stay

    fn kept_from(&self, character: &str, key: &str) -> Vec<u64> {
        self.campaign.character(character).map(|c| c.companions.iter().filter(|x| x.key == key).map(|x| x.id).collect()).unwrap_or_default()
    }

    /// Its combatant, when it is in the scene.
    fn companion_there(&self, character: &str, kept: u64) -> Option<String> {
        self.campaign.encounter.combatants.iter().find(|c| c.summoned.as_ref().is_some_and(|s| s.kept == kept && kept > 0 && s.pc == character)).map(|c| c.id.clone())
    }

    fn companion_comes(&mut self, character: &str, me: &str, c: &Companion, at: Option<Pos>, group: u64) -> Option<String> {
        let s = Summoned { by: me.into(), pc: character.into(), from: c.from.clone(), no_attack: c.no_attack, orders: c.orders, same_turn: c.same_turn, group, kept: c.id, ..Default::default() };
        let id = self.stand_up_called(&c.creature, &c.name, s, at, String::new())?;
        if let Some(x) = self.campaign.encounter.find_mut(&id) {
            (x.hp, x.hp_max) = (c.hp.max(1), c.hp_max.max(1));
        }
        self.sidekick_comes(c.id, &id);
        Some(id)
    }

    /// It is gone for good.
    pub(crate) fn forget_companion(&mut self, character: &str, kept: u64, why: &str) {
        if let Some(id) = self.companion_there(character, kept) {
            self.leaves(&id, why);
        }
        if let Some(ch) = self.campaign.character_mut(character) {
            ch.companions.retain(|c| c.id != kept);
        }
    }

    /// Those that stay go where their character goes, and their hit points
    /// are kept on the sheet. Runs with every change.
    pub(crate) fn settle_companions(&mut self) {
        self.know_called();
        // left by a move to another map: beside their caller again
        let astray: Vec<(String, Pos, u32)> = self.campaign.encounter.combatants.iter().filter(|c| c.pos.is_none()).filter_map(|c| {
            let s = c.summoned.as_ref().filter(|s| s.follows)?;
            Some((c.id.clone(), self.campaign.encounter.find(&s.by)?.pos?, self.library.rules.size_squares(&c.size)))
        }).collect();
        for (id, at, side) in astray {
            let p = self.free_near(at, side);
            if let Some(c) = self.campaign.encounter.find_mut(&id) {
                c.pos = p;
                if let Some(s) = c.summoned.as_mut() {
                    s.follows = false;
                }
            }
        }
        let with: Vec<String> = self.campaign.characters.iter().filter(|c| !c.companions.is_empty()).map(|c| c.id.clone()).collect();
        for who in with {
            let me = self.pc_combatant(&who);
            let list = self.campaign.character(&who).map(|c| c.companions.clone()).unwrap_or_default();
            for mut c in list {
                let before = c.clone();
                let there = self.companion_there(&who, c.id);
                let mut comes = false;
                match (there.as_deref().and_then(|id| self.campaign.encounter.find(id)), &me) {
                    (Some(x), _) => {
                        (c.hp, c.hp_max, c.out, c.away) = (x.hp, x.hp_max, true, false);
                        c.name = x.name.clone();
                    }
                    (None, None) => c.out = false,
                    // the DM took it out while its character is there
                    (None, Some(_)) if c.out => (c.out, c.away) = (false, true),
                    (None, Some(_)) if !c.away => {
                        c.out = true;
                        comes = true;
                    }
                    _ => {}
                }
                if c != before {
                    if let Some(x) = self.campaign.character_mut(&who).and_then(|ch| ch.companions.iter_mut().find(|x| x.id == c.id)) {
                        *x = c.clone();
                    }
                }
                if let (true, Some(m)) = (comes, &me) {
                    let came: Vec<String> = self.companion_comes(&who, m, &c, None, 1_000_000 + c.id).into_iter().collect();
                    self.group_initiative(&who, &came);
                }
            }
        }
        // a roll for one that is gone is no longer waited for
        let e = &self.campaign.encounter;
        self.campaign.asks.retain(|a| a.total.is_some() || a.effect.as_ref().is_none_or(|x| x.combatant.is_empty() || !its_own(x) || x.kind == "sneak" || e.find(&x.combatant).is_some() || self.campaign.characters.iter().any(|c| c.id == x.combatant)));
    }

    /// What a rest does for them: hit points back after a long one, hours
    /// gone by, and control that lapses after a day.
    pub(crate) fn companions_rest(&mut self, character: &str, long: bool) {
        self.sidekicks_rest(character, long);
        let pass = if long { 4800 } else { 600 };
        let mut over = Vec::new();
        for c in self.campaign.encounter.combatants.iter_mut() {
            let Some(s) = c.summoned.as_mut().filter(|s| s.pc == character) else { continue };
            if let Some(n) = s.rounds_left.as_mut() {
                *n = n.saturating_sub(pass);
                if *n == 0 {
                    over.push(c.id.clone());
                    continue;
                }
            }
            if long && c.hp > 0 {
                c.hp = c.hp_max;
                c.uses.clear();
            }
        }
        for id in over {
            self.leaves(&id, "its time is up");
        }
        if !long {
            return;
        }
        let mut lapsed = Vec::new();
        if let Some(ch) = self.campaign.character_mut(character) {
            for c in ch.companions.iter_mut().filter(|c| c.id < KEPT) {
                c.hp = c.hp_max;
                match c.days.as_mut() {
                    Some(0) => lapsed.push(c.clone()),
                    Some(n) => *n -= 1,
                    None => {}
                }
            }
            ch.companions.retain(|c| !lapsed.iter().any(|x| x.id == c.id));
        }
        for c in lapsed {
            self.campaign.say("", format!("{} no longer obeys", c.name), "spell");
            let there = self.companion_there(character, c.id);
            match there {
                Some(id) => self.goes_free(&id),
                None => self.campaign.log(format!("{} ({}) is on its own now, wherever it was left", c.name, c.from)),
            }
        }
    }

    // ----------------------------------------------------- when it ends

    /// Why a called creature goes or turns now: "" for it stays.
    pub(crate) fn called_ends(&self, c: &Combatant) -> &'static str {
        let Some(s) = c.summoned.as_ref().filter(|s| !s.pc.is_empty()) else { return "" };
        if c.hp <= 0 && c.hp_max > 0 && s.kept < KEPT {
            return "it drops to 0 hit points";
        }
        if s.fragile && c.hp < c.hp_max {
            return "it took damage";
        }
        let Some(by) = self.campaign.encounter.find(&s.by) else { return "it leaves with its caller" };
        if !s.while_on.is_empty() && by.concentrating_on != s.while_on {
            return if s.breaks_free { "free" } else { "concentration ended" };
        }
        ""
    }

    /// Out of its caller's hands: hostile, and the DM's to run.
    pub(crate) fn goes_free(&mut self, id: &str) {
        let Some(c) = self.campaign.encounter.find_mut(id) else { return };
        let name = c.name.clone();
        if let Some(s) = c.summoned.as_mut() {
            s.pc.clear();
            s.while_on.clear();
            s.breaks_free = false;
            s.orders = None;
            s.order = None;
            s.no_attack = false;
            s.kept = 0;
            s.by = id.to_string();
        }
        self.campaign.asks.retain(|a| a.total.is_some() || a.effect.as_ref().is_none_or(|e| e.combatant != id));
        self.campaign.say("", format!("{name} breaks free, and is hostile now"), "spell");
    }

    /// The DM says a called creature turns on its caller.
    pub fn break_free_called(&mut self, id: &str) {
        let kept = self.campaign.encounter.find(id).and_then(|c| c.summoned.as_ref()).filter(|s| s.kept > 0).map(|s| (s.pc.clone(), s.kept));
        if let Some((pc, kept)) = kept {
            // a sidekick only leaves by hand, on its own page
            if kept > KEPT {
                return;
            }
            if let Some(ch) = self.campaign.character_mut(&pc) {
                ch.companions.retain(|c| c.id != kept);
            }
        }
        self.goes_free(id);
        self.touch();
    }

    /// The DM runs a player's creature, or gives it back.
    pub fn take_over(&mut self, id: &str, dm: bool) {
        if let Some(s) = self.campaign.encounter.find_mut(id).and_then(|c| c.summoned.as_mut()) {
            s.dm_runs = dm;
        }
        if let Some(n) = self.sidekick_id(id) {
            if let Some(s) = self.campaign.sidekicks.iter_mut().find(|s| s.id == n) {
                s.dm_runs = dm;
            }
        }
        self.touch();
    }

    // ------------------------------------------------- the player runs it

    fn my_companion(&self, character: &str, cid: &str) -> Result<Combatant, String> {
        let c = self.campaign.encounter.find(cid).ok_or("it is gone")?;
        let s = c.summoned.as_ref().filter(|s| s.pc == character).ok_or("that isn't yours")?;
        if s.dm_runs {
            return Err(format!("your DM runs {} now", c.name));
        }
        Ok(c.clone())
    }

    /// It can act: its turn in a fight, and with an order if it needs one.
    fn may_act(&self, character: &str, cid: &str, unordered: bool) -> Result<Combatant, String> {
        let c = self.my_companion(character, cid)?;
        let e = &self.campaign.encounter;
        if e.active {
            if e.current().is_none_or(|x| x.id != cid) {
                return Err(format!("wait for {}'s turn", c.name));
            }
            if !unordered && c.summoned.as_ref().is_some_and(|s| s.orders.is_some() && s.order.is_none()) {
                return Err(format!("{} has no order: without one it only defends itself (command it with a bonus action on your turn)", c.name));
            }
        }
        self.can_act(cid)?;
        Ok(c)
    }

    /// A player walks a creature of theirs.
    pub fn companion_walk(&mut self, character: &str, cid: &str, to: Pos) -> Result<u32, String> {
        self.may_act(character, cid, false)?;
        self.player_walk(cid, to)
    }

    /// The orders last for its next turn, or until what it was set on is down.
    pub(crate) fn order_ends(&mut self, cid: &str) {
        let Some(on) = self.campaign.encounter.find(cid).and_then(|c| c.summoned.as_ref()).and_then(|s| s.order.clone()) else { return };
        if self.campaign.encounter.find(&on).is_none_or(|t| t.hp <= 0) {
            if let Some(s) = self.campaign.encounter.find_mut(cid).and_then(|c| c.summoned.as_mut()) {
                s.order = None;
            }
        }
    }

    fn give_orders(&mut self, character: &str) -> Result<ActionResult, String> {
        let me = self.my_turn_if_fighting(character)?.ok_or("you are not in the fight")?;
        let mut told = Vec::new();
        let ids: Vec<(String, String, u32)> = self.campaign.encounter.combatants.iter().filter(|c| c.hp > 0).filter_map(|c| c.summoned.as_ref().filter(|s| s.pc == character && !s.dm_runs).and_then(|s| Some((c.id.clone(), c.name.clone(), s.orders?)))).collect();
        if ids.is_empty() {
            return Err("nothing you called needs an order".into());
        }
        for (id, name, feet) in ids {
            if feet > 0 && self.campaign.settings.enforce_range && !self.within(&me, &id, feet as i32) {
                continue;
            }
            if let Some(s) = self.campaign.encounter.find_mut(&id).and_then(|c| c.summoned.as_mut()) {
                s.order = Some(String::new());
                told.push(name);
            }
        }
        if told.is_empty() {
            return Err("they are too far away to hear your order".into());
        }
        let text = format!("commands {} (bonus action)", told.join(", "));
        self.campaign.say(&self.who_is(&me), text.clone(), "turn");
        self.touch();
        Ok(ActionResult { text, ..Default::default() })
    }

    /// Everything a player does with a creature they called, but for walking it.
    pub fn companion_do(&mut self, character: &str, r: &CompanionReq) -> Result<ActionResult, String> {
        let done = |text: String| Ok(ActionResult { text, ..Default::default() });
        let id = r.id.as_str();
        let sidekick = if r.kept > KEPT { Some(r.kept - KEPT) } else { self.sidekick_id(id) };
        match r.action.as_str() {
            // a sidekick's own: its moves, its checks, its spells
            "sidekick" => {
                let n = sidekick.ok_or("it can't do that")?;
                let s = self.sidekick(n).filter(|s| s.friend == character).ok_or("that isn't yours")?;
                if s.dm_runs {
                    return Err(format!("your DM runs {} now", s.name));
                }
                if let Some(t) = r.targets.first() {
                    self.can_see_target(character, t)?;
                }
                self.sidekick_do(n, &r.deed, r.targets.first().map(String::as_str), r.mode)
            }
            "cast" => {
                self.may_act(character, id, false)?;
                sidekick.ok_or("it can't cast that way")?;
                for t in &r.targets {
                    self.can_see_target(character, t)?;
                }
                self.sidekick_casts(id, &r.deed, r.index as u32, &r.targets, r.aim.as_ref(), r.mode)
            }
            "dismiss" if sidekick.is_some() => Err("a sidekick stays until your DM says it leaves".into()),
            "order" => self.give_orders(character),
            "attack" => {
                let target = r.targets.first().ok_or("pick a target first")?;
                if let Some(done) = self.familiar_strikes(character, id, r.index, target, r.mode) {
                    return done;
                }
                let c = self.may_act(character, id, false)?;
                self.companion_attacks(&c, r.index, target, r.mode)
            }
            "opportunity" => {
                let c = self.my_companion(character, id)?;
                let o = self.campaign.encounter.opportunities.iter().find(|o| o.by == id).cloned().ok_or("that chance has passed")?;
                if c.summoned.as_ref().is_some_and(|s| s.no_attack) {
                    return Err(format!("{} can't attack", c.name));
                }
                self.take_opportunity(o.id, r.index)
            }
            "let_go" => {
                self.my_companion(character, id)?;
                self.campaign.encounter.opportunities.retain(|o| o.by != id);
                self.touch();
                done("let it go".into())
            }
            "act" => {
                let c = self.may_act(character, id, false)?;
                let d = self.deeds_of(id).into_iter().find(|d| d.id == r.deed).ok_or("it can't do that")?;
                let way = d.ways.get(r.index).cloned().ok_or("it can't do that")?;
                let harm = matches!(way, Way::Attack(..)) || matches!(&way, Way::Act(s, _) if self.spell_for(id, s).is_some_and(|s| s.attack || !s.damage.is_empty()));
                if harm && c.summoned.as_ref().is_some_and(|s| s.no_attack) {
                    return Err(format!("{} can't attack", c.name));
                }
                for t in &r.targets {
                    self.can_see_target(character, t)?;
                }
                if let (Some(t), Some(s)) = (r.targets.first(), self.campaign.encounter.find_mut(id).and_then(|c| c.summoned.as_mut())) {
                    s.order = s.order.is_some().then(|| t.clone());
                }
                self.creature_act(id, &r.deed, &way, &r.targets, r.aim.as_ref(), r.mode)
            }
            "dash" => {
                let c = self.may_act(character, id, false)?;
                if !self.campaign.encounter.active || c.dashed {
                    return Err(if c.dashed { "it already dashed this turn".into() } else { "no fight is running".to_string() });
                }
                if let Some(x) = self.campaign.encounter.find_mut(id) {
                    x.dashed = true;
                }
                self.campaign.say(&c.name, "dashes", "turn");
                self.touch();
                done(format!("{} dashes", c.name))
            }
            // it defends itself without being told
            "dodge" => {
                self.may_act(character, id, true)?;
                self.take_dodge(id).and_then(done)
            }
            "disengage" => {
                self.may_act(character, id, false)?;
                self.take_disengage(id).and_then(done)
            }
            "stand_up" => {
                self.may_act(character, id, true)?;
                self.stand_up(id).and_then(done)
            }
            "hide" => {
                self.may_act(character, id, false)?;
                self.hide(id)
            }
            "escape" => {
                self.may_act(character, id, true)?;
                self.escape_grapple(id)
            }
            "end_turn" => {
                self.my_companion(character, id)?;
                if !self.campaign.encounter.active || self.campaign.encounter.current().is_none_or(|c| c.id != id) {
                    return Err("it is not its turn".into());
                }
                self.next_turn();
                done("turn ended".into())
            }
            "dismiss" if r.kept > 0 => {
                let c = self.kept(character, r.kept)?;
                self.forget_companion(character, r.kept, "dismissed");
                self.touch();
                done(format!("{} is dismissed", c.name))
            }
            "dismiss" => {
                let c = self.my_companion(character, id)?;
                let s = c.summoned.as_ref().ok_or("that isn't yours")?;
                if s.kept > 0 {
                    self.forget_companion(character, s.kept, "dismissed");
                } else {
                    self.leaves(id, "dismissed");
                }
                self.touch();
                done(format!("{} is dismissed", c.name))
            }
            "away" => {
                let c = self.kept(character, r.kept)?;
                self.my_turn_if_fighting(character)?;
                if let Some(x) = self.campaign.character_mut(character).and_then(|ch| ch.companions.iter_mut().find(|x| x.id == r.kept)) {
                    (x.away, x.out) = (true, false);
                }
                if let Some(cid) = self.companion_there(character, r.kept) {
                    self.leaves(&cid, "sent away");
                }
                self.touch();
                done(format!("{} is sent away", c.name))
            }
            "out" => {
                let c = self.kept(character, r.kept)?;
                self.my_turn_if_fighting(character)?;
                if let Some(x) = self.campaign.character_mut(character).and_then(|ch| ch.companions.iter_mut().find(|x| x.id == r.kept)) {
                    x.away = false;
                }
                self.touch();
                let there = self.companion_there(character, r.kept).is_some();
                done(if there { format!("{} is back", c.name) } else { format!("{} comes along", c.name) })
            }
            _ => Err("no such action".into()),
        }
    }

    fn kept(&self, character: &str, kept: u64) -> Result<Companion, String> {
        self.campaign.character(character).and_then(|c| c.companions.iter().find(|x| x.id == kept)).cloned().ok_or_else(|| "it is gone".into())
    }

    fn can_see_target(&self, character: &str, target: &str) -> Result<(), String> {
        let t = self.campaign.encounter.find(target).ok_or("no such target")?;
        if self.unseen_by(t, &crate::view::Viewer::Character(character.into())) { Err("you cannot see that target".into()) } else { Ok(()) }
    }

    /// Is this a familiar whose master has Pact of the Chain? It attacks
    /// with its reaction, in place of one of its master's attacks.
    fn chain_familiar(&self, character: &str, c: &Combatant) -> bool {
        c.summoned.as_ref().is_some_and(|s| s.no_attack && s.pc == character && s.from.to_lowercase().contains("familiar")) && self.pc_has(character, "Pact of the Chain")
    }

    /// Pact of the Chain: on the warlock's turn, one of the attacks of
    /// their Attack action is the familiar's, made with its reaction.
    /// None when this isn't that.
    fn familiar_strikes(&mut self, character: &str, id: &str, index: usize, target: &str, mode: RollMode) -> Option<Result<ActionResult, String>> {
        let c = self.my_companion(character, id).ok()?;
        if !self.chain_familiar(character, &c) {
            return None;
        }
        let me = self.pc_combatant(character)?;
        Some((|| {
            let e = &self.campaign.encounter;
            if !e.active || e.current().is_none_or(|x| x.id != me) {
                return Err(format!("{} attacks on your turn, in place of one of your own attacks", c.name));
            }
            if c.reaction_used {
                return Err(format!("{} has used its reaction", c.name));
            }
            self.can_act(id)?;
            let sheet = self.sheet(character).ok_or("no such character")?;
            let made = self.campaign.encounter.find(&me).map_or(0, |x| x.attacks_made);
            let counts = self.counts_actions(&me);
            if counts && made == 0 {
                self.budget_check(&me, crate::turn_budget::Cost::Action)?;
            } else if counts && made >= sheet.attacks_per_action.max(sheet.pact_attacks).max(1) {
                return Err("no attacks left this turn to give to your familiar".into());
            }
            let mut r = self.creature_attack(id, index, target, mode)?;
            if counts && made == 0 {
                self.budget_spend(&me, crate::turn_budget::Cost::Action);
            }
            if let Some(x) = self.campaign.encounter.find_mut(&me) {
                x.attacks_made += 1;
            }
            self.spend_reaction(id);
            r.text.push_str(&format!(" (its reaction, in place of one of {}'s attacks)", sheet.name));
            self.touch();
            Ok(r)
        })())
    }

    fn companion_attacks(&mut self, c: &Combatant, index: usize, target: &str, mode: RollMode) -> Result<ActionResult, String> {
        let s = c.summoned.as_ref().ok_or("that isn't yours")?;
        if s.no_attack {
            return Err(format!("{} can't attack", c.name));
        }
        self.can_see_target(&s.pc, target)?;
        let r = self.creature_attack(&c.id, index, target, mode)?;
        if let Some(x) = self.campaign.encounter.find_mut(&c.id) {
            x.attacks_made += u32::from(!x.summoned.as_ref().is_some_and(|s| s.kept > KEPT));
            if let Some(s) = x.summoned.as_mut().filter(|s| s.order.is_some()) {
                s.order = Some(target.to_string());
            }
        }
        self.touch();
        Ok(r)
    }

    // --------------------------------------------------------- the card

    fn companion_card(&self, creature: &str) -> CompanionView {
        let Some(cr) = self.library.creatures.get(creature) else { return CompanionView { creature: creature.into(), ..Default::default() } };
        let attacks = cr.actions.iter().enumerate().filter_map(|(index, f)| {
            let a = f.attack.as_ref()?;
            let extra = if a.extra.is_empty() { String::new() } else { format!(" {}", a.extra) };
            Some(CompanionAttack { index, name: f.name.clone(), line: format!("{} to hit · {} {}{extra} · {}", expr::fmt_bonus(a.to_hit as i64), a.damage, a.damage_type, a.reach), melee: crate::range::Reach::parse(&a.reach).melee > 0 })
        }).collect();
        let mut traits: Vec<(String, String)> = Vec::new();
        for (name, list) in [("Senses", &cr.senses), ("Languages", &cr.languages), ("Resists", &cr.damage_resistances), ("Immune to", &cr.damage_immunities)] {
            let l: Vec<&str> = list.iter().map(String::as_str).filter(|x| !x.is_empty()).collect();
            if !l.is_empty() {
                traits.push((name.into(), l.join(", ")));
            }
        }
        traits.extend(cr.traits.iter().chain(cr.actions.iter().filter(|f| f.name.eq_ignore_ascii_case("Multiattack"))).chain(&cr.reactions).map(|f| (f.name.clone(), f.description.clone())));
        CompanionView {
            creature: cr.name.clone(),
            ac: cr.ac,
            speed: cr.speed.iter().filter(|(_, n)| **n > 0).map(|(k, n)| if k == "walk" { format!("{n} ft") } else { format!("{k} {n} ft") }).collect::<Vec<_>>().join(", "),
            attacks,
            traits,
            ..Default::default()
        }
    }

    fn companion_deed(&self, cid: &str, d: &Deed) -> CompanionDeed {
        let ways = d.ways.iter().map(|w| match w {
            Way::Act(id, name) => CompanionWay { name: name.clone(), spell: self.spell_for(cid, id).map(Box::new) },
            Way::Attack(_, name) => CompanionWay { name: name.clone(), spell: None },
            Way::Perception => CompanionWay { name: "Perception".into(), spell: None },
        }).collect();
        CompanionDeed { id: d.id.clone(), name: d.name.clone(), text: d.text.clone(), ways, not_now: if d.limit == Limit::None { String::new() } else { self.deed_ready(cid, d).err().unwrap_or_default() } }
    }

    /// The creatures a character called, for their player's phone.
    pub fn companions_of(&self, character: &str) -> Vec<CompanionView> {
        let Some(ch) = self.campaign.character(character) else { return Vec::new() };
        let e = &self.campaign.encounter;
        let mut out = Vec::new();
        for c in e.combatants.iter() {
            let (Some(s), CombatantKind::Creature { template }) = (c.summoned.as_ref().filter(|s| s.pc == character), &c.kind) else { continue };
            let turn = e.active && e.current().is_some_and(|x| x.id == c.id);
            let sidekick = self.sidekick_id(&c.id);
            let days = ch.companions.iter().find(|x| x.id == s.kept && s.kept > 0).and_then(|x| x.days);
            let mut limits = Vec::new();
            if s.no_attack && self.chain_familiar(character, c) {
                limits.push("attacks with its reaction, in place of one of your attacks".to_string());
            } else if s.no_attack {
                limits.push("can't attack".to_string());
            }
            limits.extend(days.map(|n| if n == 0 { "cast it again before your next long rest ends, or it stops obeying".to_string() } else { "obeys for a day".into() }));
            limits.extend(s.rounds_left.map(|n| format!("stays {}", crate::spellfx::time_left(n))));
            if !s.while_on.is_empty() {
                limits.push(format!("while you concentrate on {}", s.while_on));
            }
            if s.breaks_free {
                limits.push("turns on you if you lose concentration".into());
            }
            if s.fragile {
                limits.push("any damage ends it".into());
            }
            if let Some(feet) = s.orders {
                limits.push(if feet > 0 { format!("a bonus action within {feet} ft to command") } else { "a bonus action to command".into() });
            }
            out.push(CompanionView {
                id: c.id.clone(),
                kept: s.kept,
                name: c.name.clone(),
                from: s.from.clone(),
                hp: c.hp,
                hp_max: c.hp_max,
                temp_hp: c.temp_hp,
                ac: c.ac,
                conditions: if sidekick.is_some() { self.player_conditions(&c.conditions) } else { c.conditions.clone() },
                sidekick: sidekick.and_then(|n| self.sidekick_card(n)).map(Box::new),
                deeds: self.deeds_of(&c.id).iter().filter(|d| d.list != crate::creature_actions::List::Legendary && !d.ways.is_empty()).map(|d| self.companion_deed(&c.id, d)).collect(),
                limits,
                turn,
                ordered: s.orders.filter(|_| e.active).map(|_| s.order.is_some()),
                move_left: self.move_budget(&c.id),
                attacks_made: c.attacks_made,
                dm_runs: s.dm_runs,
                opportunities: e.opportunities.iter().filter(|o| o.by == c.id && !s.no_attack && !s.dm_runs).cloned().collect(),
                ..self.companion_card(template)
            });
        }
        let here: Vec<u64> = out.iter().map(|o: &CompanionView| o.kept).collect();
        for c in ch.companions.iter().filter(|c| !here.contains(&c.id)) {
            out.push(CompanionView { kept: c.id, name: c.name.clone(), from: c.from.clone(), hp: c.hp, hp_max: c.hp_max, away: c.away, sidekick: c.id.checked_sub(KEPT).and_then(|n| self.sidekick_card(n)).map(Box::new), dm_runs: c.id.checked_sub(KEPT).and_then(|n| self.sidekick(n)).is_some_and(|s| s.dm_runs), limits: c.days.map(|n| if n == 0 { "cast it again before your next long rest ends, or it stops obeying".to_string() } else { "obeys for a day".into() }).into_iter().collect(), ..self.companion_card(&c.creature) });
        }
        out
    }
}
