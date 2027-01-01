//! A character's build is locked once a game starts with it: from then on its
//! player changes the story, the photo and what play uses up (hit points,
//! spell slots, coins spent), and the DM the rest. The DM can unlock a build,
//! or give a level, which the player then takes in their app ([`apply`]).

use crate::builder::{self, a_or_an};
use crate::model::*;
use crate::play::ActionResult;
use crate::requirements::{self, Area};
use crate::{Library, World};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// What a player picks when taking a level. Only what is new: nothing the
/// character already has is changed.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct LevelPick {
    /// The class the level goes to: one the character has, or a new one.
    pub class: String,
    /// The subclass, when this level is the one it is chosen at.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subclass: Option<String>,
    /// The ability improvement or feat, when this level gives one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub advancement: Option<Advancement>,
    /// Picks added to features that offer some: feature name -> ids.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub choices: BTreeMap<String, Vec<String>>,
    /// Skills added to the character's expertise.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub expertise: Vec<String>,
    /// Skills and tools a new class gives when multiclassing into it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skills: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tools: Vec<String>,
    /// Let the server roll the hit die; otherwise the average.
    #[serde(default)]
    pub roll: bool,
}

/// `/api/player/level_up`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct LevelUpReq {
    pub device_id: String,
    pub pick: LevelPick,
}

/// The class a level would go to and that class's level afterwards.
fn target<'a>(lib: &'a Library, old: &Character, pick: &LevelPick) -> Option<(&'a Class, u32)> {
    let class = lib.classes.get(&pick.class)?;
    Some((class, old.class_level(&class.id) + 1))
}

/// Whether the level the pick takes brings an ability improvement (or feat).
pub fn improvement_due(lib: &Library, old: &Character, pick: &LevelPick) -> bool {
    target(lib, old, pick).is_some_and(|(c, at)| {
        let first = old.classes.first().is_some_and(|x| x.class == c.id);
        c.asi_levels.contains(&at) && !old.advancements.iter().any(|a| a.level == at && (a.class == c.id || (first && a.class.is_empty())))
    })
}

/// The subclasses to choose from at the level the pick takes (empty: none to choose).
pub fn subclasses_due<'a>(lib: &'a Library, old: &Character, pick: &LevelPick) -> Vec<&'a Subclass> {
    let Some((c, at)) = target(lib, old, pick) else { return Vec::new() };
    if old.classes.iter().any(|x| x.class == c.id && x.subclass.is_some()) {
        return Vec::new();
    }
    builder::subclass_options(c, at, lib.subclasses.values())
}

/// `old` one level higher, with what was picked. Refuses anything the
/// character may not have (`free`: the DM lets this player break the rules);
/// what is still to be picked is not an error, see [`still_open`]. `roll` is
/// the hit die's result, `None` for the average.
pub fn apply(lib: &Library, old: &Character, pick: &LevelPick, roll: Option<u32>, free: bool) -> Result<Character, String> {
    if old.classes.iter().all(|c| c.class.is_empty()) {
        return Err("this character has no class yet: ask your DM".into());
    }
    if old.total_level() >= 20 {
        return Err("a character can't go past 20th level".into());
    }
    let has = old.classes.iter().position(|c| c.class == pick.class);
    let class = lib.classes.get(&pick.class).filter(|c| !c.hidden || has.is_some()).ok_or("pick the class to level up in")?;
    let before = crate::sheet::derive(old, lib);
    let mut ch = old.clone();

    let i = match has {
        Some(i) => i,
        None => {
            if !free {
                let mine = old.classes.iter().filter_map(|c| lib.classes.get(&c.class));
                if let Some(why) = mine.chain([class]).find_map(|c| builder::multiclass_failure(c, &before.abilities)) {
                    return Err(why);
                }
            }
            ch.classes.push(ClassLevel { class: class.id.clone(), ..Default::default() });
            ch.classes.len() - 1
        }
    };
    let cl = &mut ch.classes[i];
    cl.level += 1;
    let at = cl.level;
    // hit points: an empty list means the average at every level
    let (die, average) = (class.hit_die.max(1), builder::hit_die_average(class.hit_die.max(1)));
    if roll.is_some() || !cl.hp_rolls.is_empty() {
        cl.hp_rolls.resize(at as usize - 1, average);
        if i == 0 {
            if let Some(first) = cl.hp_rolls.first_mut() {
                *first = die;
            }
        }
        cl.hp_rolls.push(roll.unwrap_or(average).clamp(average, die));
    }

    let subs = subclasses_due(lib, old, pick);
    if let Some(want) = pick.subclass.as_ref().filter(|s| !s.is_empty()) {
        let s = subs.iter().find(|s| s.id == *want).ok_or_else(|| format!("{} has no such subclass to choose now", class.name))?;
        ch.classes[i].subclass = Some(s.id.clone());
    }

    if let Some(a) = &pick.advancement {
        if !improvement_due(lib, old, pick) {
            return Err(format!("no improvement is due at {} level {at}", class.name));
        }
        let adv = builder::improvement(lib, a, at, if i == 0 { "" } else { &class.id })?;
        if let Some(f) = adv.feat.as_ref().filter(|f| ch.advancements.iter().any(|x| x.feat.as_ref() == Some(f))) {
            let again = lib.feats.get(f).is_some_and(|x| x.description.to_lowercase().contains("more than once") || x.description.to_lowercase().contains("multiple times"));
            if !again {
                return Err(format!("you have '{}' already: a feat can be taken only once", lib.feats.get(f).map_or(f.as_str(), |x| x.name.as_str())));
            }
        }
        ch.advancements.push(adv);
    }

    // a new class gives some skills and tools of its own
    if !pick.skills.is_empty() || !pick.tools.is_empty() {
        let (skills, tools) = new_class_picks(lib, old, pick);
        if pick.skills.len() > skills.0 || pick.tools.len() > tools.len() {
            return Err("too many skills or tools for this level".into());
        }
        for s in &pick.skills {
            if !skills.1.contains(s) || before.skills.iter().any(|x| x.key == *s && x.proficient) || ch.skill_proficiencies.contains(s) {
                return Err(format!("the skill '{s}' can't be chosen here"));
            }
            ch.skill_proficiencies.push(s.clone());
        }
        for (slot, t) in tools.iter().zip(&pick.tools) {
            if !slot.options.contains(t) || ch.tool_proficiencies.contains(t) || before.proficiencies.tools.contains(t) {
                return Err(format!("the tool '{t}' can't be chosen here"));
            }
            ch.tool_proficiencies.push(t.clone());
        }
    }

    // a pick can bring choices of its own, so look again until none are left
    let mut left: BTreeMap<String, Vec<String>> = pick.choices.iter().filter(|(_, v)| !v.is_empty()).map(|(k, v)| (k.clone(), v.clone())).collect();
    while !left.is_empty() {
        let sheet = crate::sheet::derive(&ch, lib);
        let Some(f) = sheet.features.iter().find(|f| f.picks > 0 && left.contains_key(&f.name)) else { break };
        let add = left.remove(&f.name).unwrap_or_default();
        let blocked = builder::blocked_options(lib, &sheet.features, &ch.choices, f);
        let mut all = ch.choices.get(&f.name).cloned().unwrap_or_default();
        for id in add {
            let ok = match &f.spell_choice {
                Some(sc) if f.options.is_empty() => lib.spells.get(&id).is_some_and(|s| !s.hidden && sc.allows(s)),
                _ => lib.feats.get(&id).is_some_and(|x| !x.hidden && builder::option_allows(&f.options, x)),
            };
            if !ok || blocked.contains(&id) || all.contains(&id) {
                return Err(format!("{}: '{id}' can't be chosen", f.name));
            }
            all.push(id);
        }
        let mut choices = ch.choices.clone();
        choices.insert(f.name.clone(), all.clone());
        let limit = builder::pick_limit(&sheet.features, &choices, f).0;
        if all.len() as u32 > limit {
            return Err(format!("{}: pick at most {limit}", f.name));
        }
        ch.choices.insert(f.name.clone(), all);
    }
    if let Some(name) = left.keys().next() {
        return Err(format!("{name} has nothing to choose at this level"));
    }

    if !pick.expertise.is_empty() {
        let sheet = crate::sheet::derive(&ch, lib);
        for k in &pick.expertise {
            if ch.expertise.contains(k) || !sheet.skills.iter().any(|s| s.key == *k && s.trained) {
                return Err(format!("expertise in '{k}' needs proficiency in that skill"));
            }
            ch.expertise.push(k.clone());
        }
        if ch.expertise.len() as u32 > sheet.expertise_picks {
            return Err(format!("you may pick {} skill(s) for expertise", sheet.expertise_picks));
        }
    }

    // rules it already broke are the DM's doing; new ones are refused
    if !free {
        // (without the numbers: "13 spells known; can have 8" is the same one at the next level)
        let plain = |m: &str| m.chars().filter(|c| !c.is_ascii_digit()).collect::<String>();
        let had: Vec<String> = requirements::check(lib, old).iter().map(|p| plain(&p.message)).collect();
        let new = requirements::check(lib, &ch).into_iter().find(|p| matches!(p.area, Area::Choice | Area::Feat | Area::Spell) && !had.contains(&plain(&p.message)));
        if let Some(p) = new {
            return Err(format!("{} (ask your DM to allow it)", p.message));
        }
    }

    ch.xp = ch.xp.max(lib.rules.xp_thresholds.get(ch.total_level() as usize - 1).copied().unwrap_or(0));
    // the new hit points are there at once, for someone on their feet
    if ch.hp.current > 0 {
        ch.hp.current += (crate::sheet::derive(&ch, lib).hp_max - before.hp_max).max(0);
    }
    ch.level_ups = ch.level_ups.saturating_sub(1);
    Ok(ch)
}

/// The skills (how many, from which) and tools to choose when the pick's
/// level is the first in a new class; nothing otherwise.
pub fn new_class_picks(lib: &Library, old: &Character, pick: &LevelPick) -> ((usize, Vec<String>), Vec<builder::ToolSlot>) {
    match lib.classes.get(&pick.class) {
        Some(c) if !old.classes.iter().any(|x| x.class == c.id) => (builder::class_skill_picks(c, false, &lib.rules), builder::tool_grants_with(&lib.rules, None, None, &[c], None).1),
        _ => ((0, Vec::new()), Vec::new()),
    }
}

/// What is still to be picked for this level. `new` is [`apply`]'s answer.
pub fn still_open(lib: &Library, old: &Character, new: &Character, pick: &LevelPick) -> Vec<String> {
    let mut out = Vec::new();
    let Some((class, _)) = target(lib, old, pick) else { return vec!["a class".into()] };
    if !subclasses_due(lib, old, pick).is_empty() && pick.subclass.as_deref().unwrap_or("").is_empty() {
        out.push(a_or_an(if class.subclass_label.is_empty() { "subclass" } else { &class.subclass_label }));
    }
    if improvement_due(lib, old, pick) && pick.advancement.is_none() {
        out.push("an ability improvement or feat".into());
    }
    let (skills, tools) = new_class_picks(lib, old, pick);
    let sheet = crate::sheet::derive(new, lib);
    let free_skills = skills.1.iter().filter(|s| !sheet.skills.iter().any(|x| x.key == **s && x.proficient)).count();
    let n = skills.0.saturating_sub(pick.skills.len()).min(free_skills);
    if n > 0 {
        out.push(format!("{n} skill(s)"));
    }
    if tools.len() > pick.tools.len() {
        out.push(format!("{} tool(s)", tools.len() - pick.tools.len()));
    }
    for f in sheet.features.iter().filter(|f| f.picks > 0) {
        let (_, need) = builder::pick_limit(&sheet.features, &new.choices, f);
        if need > 0 {
            out.push(format!("{} ({need} more)", f.name));
        }
    }
    let n = (sheet.expertise_picks as usize).min(sheet.skills.iter().filter(|s| s.trained).count()).saturating_sub(new.expertise.len());
    if n > 0 {
        out.push(format!("{n} expertise skill(s)"));
    }
    out
}

/// A build corrected after the DM unlocked it: what the character has been
/// through stays (items, coins, wounds, spent slots), as does everything the
/// DM gave it. A build that names a higher level is refused.
pub fn keep_history(lib: &Library, ch: &mut Character, old: &Character) -> Result<(), String> {
    if ch.total_level() > old.total_level() {
        return Err(format!("{} is level {}: your DM gives the next one", old.name, old.total_level()));
    }
    ch.id = old.id.clone();
    ch.player = old.player.clone();
    ch.inventory = old.inventory.clone();
    ch.currency = old.currency.clone();
    ch.death_saves = old.death_saves.clone();
    ch.conditions = old.conditions.clone();
    ch.exhaustion = old.exhaustion;
    ch.inspiration = old.inspiration;
    ch.uses = old.uses.clone();
    ch.custom = old.custom.clone();
    ch.feats = old.feats.clone();
    ch.spells.slots_used = old.spells.slots_used.clone();
    ch.spells.pact_slots_used = old.spells.pact_slots_used;
    ch.xp = old.xp;
    ch.played = true;
    ch.level_ups = old.level_ups;
    ch.dm_notes = old.dm_notes.clone();
    ch.death_scenes = old.death_scenes.clone();
    ch.consequences = old.consequences.clone();
    ch.modifiers = old.modifiers.clone();
    ch.setting_features = old.setting_features.clone();
    // picks made for what the DM gave
    for f in crate::sheet::derive(ch, lib).features.iter().filter(|f| f.picks > 0) {
        if let Some(p) = old.choices.get(&f.name) {
            ch.choices.entry(f.name.clone()).or_insert_with(|| p.clone());
        }
    }
    // unhurt stays unhurt; wounds stay as deep as they were
    let was = crate::sheet::derive(old, lib).hp_max;
    ch.hp = old.hp.clone();
    let now = crate::sheet::derive(ch, lib).hp_max;
    ch.hp.current = if old.hp.current >= was { now } else { old.hp.current.min(now) };
    Ok(())
}

/// One thing a player gives back on their sheet by hand ([`World::pc_mark`]),
/// done to the character: the server's copy, or the one a phone keeps while
/// it is away from the DM. Says what was done.
pub fn mark(ch: &mut Character, hp_max: i32, action: &str, arg: &str) -> Result<String, String> {
    let number = || arg.trim().parse::<i32>().ok().filter(|n| *n > 0).map(|n| n.min(9999));
    match action {
        "heal" => {
            let n = number().ok_or("how many hit points?")?;
            let before = ch.hp.current;
            ch.hp.current = (before + n).min(hp_max.max(before));
            if ch.hp.current == before {
                return Err("no hit points regained".into());
            }
            ch.death_saves = Default::default();
            if before <= 0 {
                ch.conditions.retain(|c| c != "unconscious");
            }
            Ok(format!("regained {} hit points", ch.hp.current - before))
        }
        // they don't add up: the higher is kept (and may pass the hit point maximum)
        "temp_hp" => {
            let n = number().ok_or("how many temporary hit points?")?;
            if n <= ch.hp.temp {
                return Err(format!("you have {} temporary hit points already: they don't add up", ch.hp.temp));
            }
            ch.hp.temp = n;
            Ok(format!("{n} temporary hit points"))
        }
        "slot_back" if arg.trim() == "pact" => {
            ch.spells.pact_slots_used = ch.spells.pact_slots_used.checked_sub(1).ok_or("no pact slot is spent")?;
            Ok("a pact slot back".into())
        }
        "slot_back" => {
            let level = arg.trim().parse::<usize>().ok().filter(|l| (1..=9).contains(l)).ok_or("which slot?")?;
            let used = ch.spells.slots_used.get_mut(level - 1).filter(|n| **n > 0).ok_or("no slot of that level is spent")?;
            *used -= 1;
            Ok(format!("a level {level} spell slot back"))
        }
        "use_back" => {
            let name = arg.trim();
            let used = ch.uses.get_mut(name).filter(|n| **n > 0).ok_or("no use of that is spent")?;
            *used -= 1;
            if *used == 0 {
                ch.uses.remove(name);
            }
            Ok(format!("a use of {name} back"))
        }
        _ => Err(format!("unknown action '{action}'")),
    }
}

/// What a player changed on their own sheet, for the DM's log.
fn told(lib: &Library, old: &Character, new: &Character) -> Vec<String> {
    let mut out = Vec::new();
    let mut num = |what: &str, a: i64, b: i64| {
        if a != b {
            out.push(format!("{what} {a} → {b}"));
        }
    };
    num("HP", old.hp.current as i64, new.hp.current as i64);
    num("temporary HP", old.hp.temp as i64, new.hp.temp as i64);
    let (a, b) = (&old.currency, &new.currency);
    for (what, a, b) in [("cp", a.cp, b.cp), ("sp", a.sp, b.sp), ("ep", a.ep, b.ep), ("gp", a.gp, b.gp), ("pp", a.pp, b.pp)] {
        num(what, a as i64, b as i64);
    }
    let count = |c: &Character| {
        let mut m: BTreeMap<String, i64> = BTreeMap::new();
        for i in &c.inventory {
            let name = lib.item_for(i).filter(|_| !i.custom).map(|x| x.name.clone()).unwrap_or_else(|| if i.name.is_empty() { i.item.clone() } else { i.name.clone() });
            *m.entry(name).or_default() += i.qty as i64;
        }
        m
    };
    let (a, b) = (count(old), count(new));
    let names: std::collections::BTreeSet<&String> = a.keys().chain(b.keys()).collect();
    for n in names {
        num(n, a.get(n).copied().unwrap_or(0), b.get(n).copied().unwrap_or(0));
    }
    let slots = |c: &Character| c.spells.slots_used.iter().sum::<u32>() + c.spells.pact_slots_used;
    num("spell slots spent", slots(old) as i64, slots(new) as i64);
    if old.inspiration != new.inspiration {
        out.push(if new.inspiration { "inspiration taken".into() } else { "inspiration spent".into() });
    }
    out
}

impl World {
    /// Start or end the game. Starting one locks the build of every
    /// character in the campaign.
    pub fn set_game_live(&mut self, live: bool) {
        self.campaign.settings.game_live = live;
        if live {
            for c in &mut self.campaign.characters {
                c.locked = true;
                c.played = true;
            }
        }
        self.campaign.log(if live { "game started: characters are locked, and the DM assigns them" } else { "game ended: players may make characters again" });
        self.touch();
    }

    /// Lock a character's build, or let its player change it until it is
    /// locked again (by hand or by the next game).
    pub fn lock_build(&mut self, id: &str, lock: bool) {
        let Some(c) = self.campaign.character_mut(id) else { return };
        c.locked = lock;
        c.played = true;
        let text = format!("{}'s build is {}", c.name, if lock { "locked" } else { "unlocked: its player can change it" });
        self.campaign.log(text);
        self.touch();
    }

    /// Give a character a level (its player is told, and takes it in their
    /// app), or take back the ones not taken yet.
    pub fn offer_level(&mut self, id: &str, give: bool) -> Result<(), String> {
        let c = self.campaign.character_mut(id).ok_or("no such character")?;
        if give && c.total_level() + c.level_ups >= 20 {
            return Err(format!("{} can't go past 20th level", c.name));
        }
        // training to gain levels: the level waits for the training
        if give && self.campaign.settings.train_to_level && self.start_level_training(id) {
            self.touch();
            return Ok(());
        }
        let c = self.campaign.character_mut(id).ok_or("no such character")?;
        if !give {
            c.projects.retain(|p| p.kind != "level");
        }
        c.level_ups = if give { c.level_ups + 1 } else { 0 };
        let text = if give { format!("{} can level up to level {}", c.name, c.total_level() + c.level_ups) } else { format!("{}'s level up was taken back", c.name) };
        self.campaign.log(text);
        self.touch();
        Ok(())
    }

    /// A player takes a level the DM gave. The hit die is rolled here.
    pub fn pc_level_up(&mut self, id: &str, pick: &LevelPick) -> Result<ActionResult, String> {
        let old = self.campaign.character(id).ok_or("no such character")?.clone();
        if old.level_ups == 0 {
            return Err("your DM hasn't given you a level to take".into());
        }
        // an improvement not taken now would be lost
        if improvement_due(&self.library, &old, pick) && pick.advancement.is_none() {
            return Err("this level brings an ability score improvement: choose it (or a feat) with the level".into());
        }
        let die = self.library.classes.get(&pick.class).map(|c| c.hit_die).unwrap_or(8);
        let roll = pick.roll.then(|| builder::roll_level_hit_points(die, &mut self.rng));
        let new = apply(&self.library, &old, pick, roll, requirements::may_break_rules(&self.campaign, &old))?;
        let (was, now) = (crate::sheet::derive(&old, &self.library), crate::sheet::derive(&new, &self.library));
        let rolled = roll.map(|r| format!(", a {r} on the d{die}")).unwrap_or_default();
        let text = format!("reaches level {} ({}): {} more hit points{rolled}", new.total_level(), now.class_line, now.hp_max - was.hp_max);
        let open = still_open(&self.library, &old, &new, pick);
        let name = new.name.clone();
        if let Some(c) = self.campaign.character_mut(id) {
            *c = new;
        }
        self.sync_combatant_from_pc(id);
        self.campaign.say(&name, text.clone(), "rest");
        if !open.is_empty() {
            self.campaign.log(format!("{name} still has to choose: {}", open.join(", ")));
        }
        self.touch();
        Ok(ActionResult { text: format!("{name} {text}"), ..Default::default() })
    }

    /// What a player gives back on their own sheet by hand (a potion someone
    /// poured, a slot ticked by mistake): `heal` and `temp_hp` with a number,
    /// `slot_back` with a level or "pact", `use_back` with a feature's name.
    /// Kept to what the sheet allows, and told to the DM.
    pub fn pc_mark(&mut self, id: &str, action: &str, arg: &str) -> Result<ActionResult, String> {
        let old = self.campaign.character(id).ok_or("no such character")?.clone();
        if old.is_dead() {
            return Err("your character has died: talk to your DM".into());
        }
        let in_fight = self.pc_combatant(id);
        let text = if let ("heal", Some(cid)) = (action, &in_fight) {
            if self.hides_death_saves(id) && old.hp.current <= 0 {
                return Err("you are at 0 hit points: ask your DM".into());
            }
            let n: i32 = arg.trim().parse().ok().filter(|n| *n > 0).ok_or("how many hit points?")?;
            match self.heal(cid, n.min(9999)) {
                0 => return Err("no hit points regained".into()),
                got => format!("regained {got} hit points"),
            }
        } else {
            if action == "heal" && self.hides_death_saves(id) && old.hp.current <= 0 {
                return Err("you are at 0 hit points: ask your DM".into());
            }
            let hp_max = crate::sheet::derive(&old, &self.library).hp_max;
            let mut ch = old.clone();
            let text = mark(&mut ch, hp_max, action, arg)?;
            if let Some(c) = self.campaign.character_mut(id) {
                *c = ch;
            }
            self.sync_combatant_from_pc(id);
            text
        };
        self.campaign.log(format!("{}'s player marked on the sheet: {text}", old.name));
        self.touch();
        Ok(ActionResult { text: format!("{} {text}", old.name), ..Default::default() })
    }

    /// A player's changes to their own sheet: kept to what they may change
    /// ([`Character::apply_player_patch`]) and what the sheet allows, with a
    /// line in the DM's log.
    pub fn player_patch(&mut self, id: &str, patch: crate::api::PlayerPatch) -> Result<Character, String> {
        let old = self.campaign.character(id).ok_or("no such character")?.clone();
        let mut ch = old.clone();
        // how it stands with a dying character is the DM's to say: changes to
        // it are neither taken nor refused in a way that tells
        let patch = match self.hides_death_saves(id) {
            true => crate::api::PlayerPatch { death_saves: None, ..patch },
            false => patch,
        };
        ch.apply_player_patch(patch);
        let held = crate::attunement::hold(&self.library, &old, &mut ch);
        if self.hides_death_saves(id) && old.hp.current <= 0 {
            ch.hp.current = old.hp.current;
        }
        let sheet = crate::sheet::derive(&ch, &self.library);
        // what is spent stays spent: hit points, slots, hit dice and uses come
        // back by a rest, the DM, or the player's own hand in `pc_mark`
        ch.hp.current = ch.hp.current.min(old.hp.current);
        ch.hp.temp = ch.hp.temp.min(old.hp.temp);
        // a death save marked stays marked: healing, or the DM, clears them
        ch.death_saves.successes = ch.death_saves.successes.max(old.death_saves.successes);
        ch.death_saves.failures = ch.death_saves.failures.max(old.death_saves.failures);
        for (die, n) in &old.hp.hit_dice_used {
            let now = ch.hp.hit_dice_used.entry(die.clone()).or_default();
            *now = (*now).max(*n);
        }
        if ch.spells.slots_used.len() < old.spells.slots_used.len() {
            ch.spells.slots_used.resize(old.spells.slots_used.len(), 0);
        }
        for (now, was) in ch.spells.slots_used.iter_mut().zip(&old.spells.slots_used) {
            *now = (*now).max(*was);
        }
        ch.spells.pact_slots_used = ch.spells.pact_slots_used.max(old.spells.pact_slots_used);
        for (name, n) in &old.uses {
            let now = ch.uses.entry(name.clone()).or_default();
            *now = (*now).max(*n);
        }
        if ch.spells.prepared != old.spells.prepared {
            let can = crate::play::spells_available(&self.library, &ch, &sheet);
            ch.spells.prepared.retain(|p| can.contains(p) || old.spells.prepared.contains(p));
            // no more leveled spells than they can prepare: the newest go first
            let room: i32 = sheet.spellcasting.iter().filter_map(|b| b.prepared_max).sum();
            let leveled = |p: &String| self.library.spells.get(p).is_some_and(|s| s.level > 0);
            let mut over = ch.spells.prepared.iter().filter(|p| leveled(p)).count() as i32 - room.max(old.spells.prepared.iter().filter(|p| leveled(p)).count() as i32);
            while over > 0 {
                let Some(at) = ch.spells.prepared.iter().rposition(|p| leveled(p) && !old.spells.prepared.contains(p)) else { break };
                ch.spells.prepared.remove(at);
                over -= 1;
            }
        }
        // damage they marked themselves: a concentration save, as for any other
        let lost = (old.hp.current + old.hp.temp) - (ch.hp.current + ch.hp.temp);
        let changes = told(&self.library, &old, &ch);
        for line in held {
            self.campaign.log(line);
        }
        if !changes.is_empty() {
            self.campaign.log(format!("{}'s player changed the sheet: {}", ch.name, changes.join(", ")));
        }
        let view = self.player_character(&ch);
        if let Some(c) = self.campaign.character_mut(id) {
            *c = ch;
        }
        self.sync_combatant_from_pc(id);
        if lost > 0 {
            if let Some(cid) = self.pc_combatant(id) {
                if let Some(note) = self.check_concentration(&cid, lost) {
                    self.campaign.log(format!("{} took {lost} damage{note}", self.who_is(&cid)));
                }
            }
        }
        self.touch();
        Ok(view)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::PlayerPatch;

    fn world() -> World {
        let mut w = World::new(Vec::new());
        let feature = |name: &str, level: u32| Feature { name: name.into(), level, ..Default::default() };
        let mut style = feature("Fighting Style", 2);
        style.options = "style".into();
        w.library.insert(Entry::Class(Class { id: "fighter".into(), name: "Fighter".into(), hit_die: 10, subclass_level: 3, asi_levels: vec![4], features: vec![style], multiclass_prerequisite: "Strength 13".into(), ..Default::default() }), None);
        w.library.insert(Entry::Class(Class { id: "wizard".into(), name: "Wizard".into(), hit_die: 6, multiclass_prerequisite: "Intelligence 13".into(), ..Default::default() }), None);
        w.library.insert(Entry::Subclass(Subclass { id: "champion".into(), name: "Champion".into(), class: "fighter".into(), ..Default::default() }), None);
        for id in ["archery", "defense"] {
            w.library.insert(Entry::Feat(Feat { id: id.into(), name: id.into(), tags: vec!["option".into(), "style".into()], ..Default::default() }), None);
        }
        w.library.insert(Entry::Item(Item { id: "potion".into(), name: "Potion of Healing".into(), ..Default::default() }), None);
        let mut bo = Character::new("bo", "Bo");
        bo.classes = vec![ClassLevel { class: "fighter".into(), level: 1, ..Default::default() }];
        bo.base_abilities = Abilities { str: 15, con: 14, int: 8, ..Default::default() };
        bo.hp.current = 12;
        bo.currency.gp = 10;
        bo.inventory = vec![InventoryItem { item: "potion".into(), qty: 2, dm_notes: "sour".into(), ..Default::default() }];
        w.campaign.characters.push(bo);
        w
    }

    fn pick(class: &str) -> LevelPick {
        LevelPick { class: class.into(), ..Default::default() }
    }

    #[test]
    fn a_level_is_the_dms_to_give_and_the_players_to_take() {
        let mut w = world();
        w.set_game_live(true);
        assert!(w.pc_level_up("bo", &pick("fighter")).unwrap_err().contains("hasn't given"));
        w.offer_level("bo", true).unwrap();
        let mut p = pick("fighter");
        let old = w.campaign.character("bo").unwrap().clone();
        let new = apply(&w.library, &old, &p, None, false).unwrap();
        assert_eq!(still_open(&w.library, &old, &new, &p), vec!["Fighting Style (1 more)"]);
        // no going beyond what the level gives
        p.choices.insert("Fighting Style".into(), vec!["archery".into(), "defense".into()]);
        assert!(w.pc_level_up("bo", &p).is_err());
        p.choices.insert("Fighting Style".into(), vec!["archery".into()]);
        let r = w.pc_level_up("bo", &p).unwrap();
        assert!(r.text.contains("level 2") && r.text.contains("8 more hit points"), "{}", r.text);
        let bo = w.campaign.character("bo").unwrap();
        assert_eq!((bo.total_level(), bo.hp.current, bo.level_ups, bo.locked), (2, 20, 0, true));
        assert_eq!(bo.choices["Fighting Style"], vec!["archery"]);
        assert!(w.pc_level_up("bo", &pick("fighter")).is_err(), "one level only");

        // level 3 brings the subclass, level 4 an improvement; the server rolls the die
        for _ in 0..2 {
            w.offer_level("bo", true).unwrap();
        }
        let bad = LevelPick { advancement: Some(Advancement { ability_increases: [("str".to_string(), 2)].into(), ..Default::default() }), ..pick("fighter") };
        assert!(w.pc_level_up("bo", &bad).is_err(), "no improvement at level 3");
        w.pc_level_up("bo", &LevelPick { subclass: Some("champion".into()), roll: true, ..pick("fighter") }).unwrap();
        w.pc_level_up("bo", &bad).unwrap();
        let bo = w.campaign.character("bo").unwrap();
        assert_eq!(bo.classes[0].subclass.as_deref(), Some("champion"));
        assert_eq!(bo.classes[0].hp_rolls.len(), 4);
        assert!((6..=10).contains(&bo.classes[0].hp_rolls[2]));
        assert_eq!(w.sheet("bo").unwrap().abilities.str, 17);
        // a second class needs its scores
        w.offer_level("bo", true).unwrap();
        assert!(w.pc_level_up("bo", &pick("wizard")).is_err(), "Intelligence 8");
        w.campaign.character_mut("bo").unwrap().base_abilities.int = 13;
        w.pc_level_up("bo", &pick("wizard")).unwrap();
        assert_eq!(w.campaign.character("bo").unwrap().class_level("wizard"), 1);
        // taken back
        w.offer_level("bo", true).unwrap();
        w.offer_level("bo", false).unwrap();
        assert_eq!(w.campaign.character("bo").unwrap().level_ups, 0);
    }

    #[test]
    fn a_player_spends_and_the_dm_gives() {
        let mut w = world();
        let send = |w: &mut World, f: &dyn Fn(&mut Character)| {
            let old = w.campaign.character("bo").unwrap().player_view();
            let mut new = old.clone();
            f(&mut new);
            w.player_patch("bo", PlayerPatch::diff(&old, &new)).unwrap()
        };
        // before any game: coins are theirs to write, a made-up magic item or maximum never
        let c = send(&mut w, &|c| {
            c.currency.gp = 15;
            c.hp.max_override = Some(500);
            c.hp.current = 500;
            c.inventory.push(InventoryItem { item: "vorpal_sword".into(), qty: 1, equipped: true, ..Default::default() });
            c.inventory.push(InventoryItem { item: "goblin ear".into(), qty: 1, custom: true, ..Default::default() });
        });
        assert_eq!((c.currency.gp, c.hp.current, c.hp.max_override), (15, 12, None));
        assert_eq!(c.inventory.iter().map(|i| i.item.as_str()).collect::<Vec<_>>(), vec!["potion", "goblin ear"]);

        w.set_game_live(true);
        let c = send(&mut w, &|c| {
            c.currency.gp = 500;
            c.inspiration = true;
            c.inventory[0].qty = 9;
            c.inventory[0].equipped = true;
            c.inventory.push(InventoryItem { item: "ear".into(), qty: 1, custom: true, ..Default::default() });
            c.hp.current = 4;
            c.backstory = "A farm.".into();
        });
        assert_eq!((c.currency.gp, c.inspiration, c.inventory[0].qty, c.inventory.len()), (15, false, 2, 2));
        assert!(c.inventory[0].equipped && c.backstory == "A farm.");
        assert!(w.campaign.log.last().unwrap().text.contains("HP 12 → 4"));
        // spending, and changing a gold piece into silver
        let c = send(&mut w, &|c| {
            c.currency.gp = 13;
            c.currency.sp = 10;
            c.inventory.remove(1);
            c.inventory[0].qty = 1;
        });
        assert_eq!((c.currency.gp, c.currency.sp, c.inventory.len(), c.inventory[0].qty), (13, 10, 1, 1));
        assert_eq!(w.campaign.character("bo").unwrap().inventory[0].dm_notes, "sour");
        assert!(w.campaign.log.last().unwrap().text.contains("Potion of Healing 2 → 1"), "{:?}", w.campaign.log.last());
    }

    #[test]
    fn an_unlocked_build_keeps_what_happened() {
        let mut w = world();
        w.set_game_live(true);
        w.lock_build("bo", false);
        let old = w.campaign.character("bo").unwrap().clone();
        assert!(!old.locked && old.played);
        let mut ch = old.clone();
        ch.id = "bob".into();
        ch.base_abilities.con = 16;
        ch.currency.gp = 999;
        ch.inventory.clear();
        ch.played = false;
        keep_history(&w.library, &mut ch, &old).unwrap();
        assert_eq!((ch.id.as_str(), ch.currency.gp, ch.inventory.len(), ch.hp.current, ch.played), ("bo", 10, 1, 13, true));
        ch.classes[0].level = 2;
        assert!(keep_history(&w.library, &mut ch, &old).is_err());
        w.set_game_live(true);
        assert!(w.campaign.character("bo").unwrap().locked, "locked again by the next game");
    }
}
