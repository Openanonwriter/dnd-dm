//! Wild Shape (2014 SRD druid): the druid takes the shape of a beast. Its
//! sheet and token take the beast's AC, hit points, speeds, senses,
//! Strength, Dexterity and Constitution and attacks; the druid keeps their
//! mind, their proficiencies (with the better bonus) and their features.
//! The druid's own hit points wait aside: when the beast's run out, the
//! druid comes back and the damage left over carries on.

use crate::library::Library;
use crate::model::{Character, Creature, Kind};
use crate::range::Reach;
use crate::sheet::{AttackLine, FeatureLine, Sheet};
use crate::World;
use serde::{Deserialize, Serialize};

/// A druid in a beast's shape, kept on the character.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct WildShape {
    /// The creature it took the shape of, by id.
    pub beast: String,
    pub name: String,
    /// The beast's hit point maximum.
    pub hp_max: i32,
    /// The druid's own hit points when they changed, to go back to.
    pub own_hp: i32,
    /// Hours left in the shape; rests count them down.
    pub hours_left: u32,
    /// The spell that gave the shape; empty for Wild Shape itself.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub spell: String,
    /// Everything about them is the creature's: none of their own training.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub full: bool,
    /// But the mind is their own (Intelligence, Wisdom, Charisma).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub mind: bool,
}

/// What the sheet says about a beast shape the druid is in.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct BeastForm {
    pub id: String,
    pub name: String,
    pub hours_left: u32,
    /// Beast Spells (18th level): spells can still be cast.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub can_cast: bool,
    /// The spell that gave it; empty for Wild Shape.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub spell: String,
}

/// A beast the druid's Wild Shape can take.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct BeastChoice {
    pub id: String,
    pub name: String,
    pub cr: String,
    /// The optional book it comes from, or "": the phone hides it while
    /// that book is off.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub book: String,
}

/// The highest challenge rating, and whether flying and swimming beasts
/// are allowed, at this druid level (the Beast Shapes table); `None`
/// before 2nd level.
pub fn limits(druid_level: u32) -> Option<(f64, bool, bool)> {
    Some(match druid_level {
        8.. => (1.0, true, true),
        4.. => (0.5, false, true),
        2.. => (0.25, false, false),
        _ => return None,
    })
}

/// Can a druid of this level take this creature's shape?
pub fn fits(c: &Creature, druid_level: u32) -> bool {
    let Some((cr, fly, swim)) = limits(druid_level) else { return false };
    !c.hidden && c.kind.trim().eq_ignore_ascii_case("beast") && crate::features::cr_number(&c.cr) <= cr && (fly || c.speed.get("fly").is_none_or(|v| *v == 0)) && (swim || c.speed.get("swim").is_none_or(|v| *v == 0))
}

/// The beasts a druid of this level can become, lowest challenge first.
pub fn choices(lib: &Library, druid_level: u32) -> Vec<BeastChoice> {
    let mut v: Vec<&Creature> = lib.creatures.values().filter(|c| fits(c, druid_level)).collect();
    v.sort_by(|a, b| crate::features::cr_number(&a.cr).total_cmp(&crate::features::cr_number(&b.cr)).then_with(|| a.name.cmp(&b.name)));
    v.into_iter().map(|c| BeastChoice { id: c.id.clone(), name: c.name.clone(), cr: c.cr.clone(), book: lib.optional.get(&(Kind::Creature, c.id.clone())).cloned().unwrap_or_default() }).collect()
}

/// Hours a druid of this level stays in a shape: half the level, at least 1.
pub fn hours(druid_level: u32) -> u32 {
    (druid_level / 2).max(1)
}

/// A creature's darkvision in feet, from its senses ("darkvision 60 ft.").
fn darkvision_of(c: &Creature) -> i32 {
    c.senses.iter().find_map(|s| s.to_lowercase().strip_prefix("darkvision").and_then(|r| r.trim().split(' ').next().and_then(|n| n.parse().ok()))).unwrap_or(0)
}

/// The beast's attacks as the druid's.
fn beast_attacks(b: &Creature) -> Vec<AttackLine> {
    b.actions
        .iter()
        .filter_map(|f| {
            let a = f.attack.as_ref()?;
            let reach = Reach::parse(&a.reach);
            Some(AttackLine {
                name: format!("{} ({})", f.name, b.name),
                bonus: a.to_hit,
                damage: a.damage.replace(' ', ""),
                damage_type: a.damage_type.clone(),
                range: reach.describe(),
                reach,
                extra_damage: a.extra_dice().into_iter().map(|(dice, damage_type)| crate::sheet::ExtraDamage { dice, damage_type, source: b.name.clone(), on_20: false }).collect(),
                notes: if a.extra.is_empty() { vec![format!("beast form: {}", b.name)] } else { vec![a.extra.clone()] },
                ..Default::default()
            })
        })
        .collect()
}

/// Make a druid's sheet the beast's where Wild Shape says so, and list the
/// shapes they could take.
pub fn shape_sheet(s: &mut Sheet, ch: &Character, lib: &Library) {
    let druid = crate::passives::level_for(ch, s, "Wild Shape", "druid");
    if crate::passives::has(s, "Wild Shape") {
        s.beast_shapes = choices(lib, druid);
    }
    let Some(ws) = &ch.wild_shape else { return };
    let Some(b) = lib.creatures.get(&ws.beast) else {
        s.warnings.push(format!("Wild Shape: no creature \"{}\" in the content", ws.beast));
        return;
    };
    let old = s.abilities;
    let delta = |k: &str| b.abilities.modifier(k) - old.modifier(k);
    let body: &[&str] = if ws.full && !ws.mind { &["str", "dex", "con", "int", "wis", "cha"] } else { &["str", "dex", "con"] };
    for &k in body {
        s.abilities.set(k, b.abilities.get(k).unwrap_or(10));
        s.ability_mods.insert(k.to_string(), b.abilities.modifier(k));
    }
    // saves and skills: the beast's body, the druid's training; the better bonus
    for line in s.saves.iter_mut() {
        if body.contains(&line.key.as_str()) {
            line.bonus += delta(&line.key);
        }
        if let Some(&own) = b.saves.get(&line.key) {
            line.bonus = line.bonus.max(own);
        }
    }
    let perception_before = s.skills.iter().find(|x| x.key == "perception").map(|x| x.bonus);
    for line in s.skills.iter_mut() {
        if body.contains(&line.ability.as_str()) {
            line.bonus += delta(&line.ability);
        }
        if let Some(&own) = b.skills.get(&line.key) {
            line.bonus = line.bonus.max(own);
        }
    }
    if let (Some(a), Some(after)) = (perception_before, s.skills.iter().find(|x| x.key == "perception").map(|x| x.bonus)) {
        s.passive_perception += after - a;
    }
    for (k, v) in s.checks.iter_mut() {
        if body.contains(&k.as_str()) {
            *v += delta(k);
        }
    }
    s.initiative += delta("dex");
    if ws.full {
        // nothing of their own training: the creature's numbers alone
        for line in s.saves.iter_mut() {
            line.bonus = if body.contains(&line.key.as_str()) { b.save_bonus(&line.key) } else { old.modifier(&line.key).max(b.saves.get(&line.key).copied().unwrap_or(i32::MIN)) };
        }
        for line in s.skills.iter_mut() {
            line.bonus = b.skills.get(&line.key).copied().unwrap_or_else(|| s.abilities.modifier(&line.ability));
        }
        for (k, v) in s.checks.iter_mut() {
            *v = s.abilities.modifier(k);
        }
        s.initiative = b.abilities.modifier("dex");
        let skill = |s: &Sheet, k: &str| 10 + s.skills.iter().find(|x| x.key == k).map_or(0, |x| x.bonus);
        (s.passive_perception, s.passive_investigation, s.passive_insight) = (skill(s, "perception"), skill(s, "investigation"), skill(s, "insight"));
        s.features.clear();
        s.damage_resistances.clear();
        s.damage_immunities.clear();
        s.damage_vulnerabilities.clear();
    }
    s.ac = b.ac;
    s.ac_breakdown = format!("{} in beast form{}", b.name, if b.ac_note.is_empty() { String::new() } else { format!(" ({})", b.ac_note) });
    s.hp_max = ws.hp_max.max(1);
    s.hp_current = ch.hp.current.min(s.hp_max);
    s.speeds = b.speed.iter().filter(|(_, v)| **v > 0).map(|(k, v)| (k.clone(), *v as i32)).collect();
    s.speed = s.speeds.get("walk").copied().unwrap_or(0);
    s.darkvision = darkvision_of(b);
    s.size = b.size.clone();
    s.attacks = beast_attacks(b);
    s.explosives.clear();
    s.attacks_per_action = 1;
    for (list, add) in [(&mut s.damage_resistances, &b.damage_resistances), (&mut s.damage_immunities, &b.damage_immunities), (&mut s.damage_vulnerabilities, &b.damage_vulnerabilities)] {
        for d in add {
            if !list.contains(d) {
                list.push(d.clone());
            }
        }
    }
    // what the beast can do on its own (Keen Smell, Pack Tactics)
    for t in &b.traits {
        s.features.push(FeatureLine { name: t.name.clone(), source: format!("Beast form: {}", b.name), description: t.description.clone(), ..Default::default() });
    }
    s.beast_form = Some(BeastForm { id: b.id.clone(), name: b.name.clone(), hours_left: ws.hours_left, can_cast: if ws.spell.is_empty() { crate::passives::has(s, "Beast Spells") } else { !ws.full }, spell: ws.spell.clone() });
}

impl World {
    /// Wild Shape: take a beast's shape (`beast` its id), or change back
    /// (`beast` "revert"). Called from the feature's Use button.
    pub(crate) fn wild_shape_use(&mut self, character: &str, beast: &str) -> Result<String, String> {
        let ch = self.campaign.character(character).ok_or("no such character")?;
        if beast == "revert" || beast.is_empty() {
            if ch.wild_shape.is_none() {
                return Err(format!("{} isn't in a beast's shape", ch.name));
            }
            return Ok(self.revert_shape(character, "").unwrap_or_default());
        }
        let druid = match self.sheet(character) { Some(s) => crate::passives::level_for(ch, &s, "Wild Shape", "druid"), None => ch.class_level("druid") };
        let b = self.library.creatures.get(beast).cloned().ok_or("no such beast")?;
        if !fits(&b, druid) {
            let (cr, fly, swim) = limits(druid).ok_or("Wild Shape starts at 2nd druid level")?;
            let cr = if cr < 1.0 { format!("1/{}", (1.0 / cr).round()) } else { format!("{cr}") };
            let no = match (fly, swim) {
                (false, false) => ", and no flying or swimming speed",
                (false, true) => ", and no flying speed",
                _ => "",
            };
            return Err(format!("at druid level {druid} Wild Shape takes a beast of challenge {cr} or lower{no}"));
        }
        // Archdruid: as often as they like
        let unlimited = druid >= 20;
        if !unlimited && self.uses_left(character, "Wild Shape") == 0 {
            return Err("no Wild Shape left: it comes back with a short or long rest".into());
        }
        if ch.wild_shape.as_ref().is_some_and(|w| !w.spell.is_empty()) {
            return Err("a spell has you in another shape".into());
        }
        // a new shape from an old one: the druid's own hit points stay the ones to go back to
        let own_hp = ch.wild_shape.as_ref().map(|w| w.own_hp).unwrap_or(ch.hp.current);
        let hours = hours(druid);
        if !unlimited {
            self.spend_use(character, "Wild Shape", 1);
        }
        if let Some(c) = self.campaign.character_mut(character) {
            c.wild_shape = Some(WildShape { beast: b.id.clone(), name: b.name.clone(), hp_max: b.hp, own_hp, hours_left: hours, ..Default::default() });
            c.hp.current = b.hp;
        }
        self.sync_combatant_from_pc(character);
        let name = self.who_is(character);
        self.campaign.log(format!("{name} is in Wild Shape as a {} (AC {}, {} hit points; their own {own_hp} wait)", b.name, b.ac, b.hp));
        Ok(format!("takes the shape of a {} ({} hit points, up to {hours} hour{})", b.name, b.hp, if hours == 1 { "" } else { "s" }))
    }

    /// Back to the druid's own shape, with the hit points they had. A line
    /// for the table, or `None` when they weren't in one.
    pub fn revert_shape(&mut self, character: &str, why: &str) -> Option<String> {
        let c = self.campaign.character_mut(character)?;
        let ws = c.wild_shape.take()?;
        c.hp.current = ws.own_hp;
        let name = c.name.clone();
        self.sync_combatant_from_pc(character);
        // a spell's shape takes the spell with it
        if let Some(cid) = self.pc_combatant(character).filter(|_| !ws.spell.is_empty()) {
            self.shape_effect_over(&cid);
        }
        self.touch();
        let why = if why.is_empty() { String::new() } else { format!(" ({why})") };
        Some(format!("{name} changes back from a {}{why}", ws.name))
    }

    /// The beast's hit points ran out: the druid's shape comes back and
    /// `over` damage carries on to it. The line for the table.
    pub fn shape_breaks(&mut self, character: &str, combatant: &str, over: i32) -> String {
        let mut line = self.revert_shape(character, "the beast's hit points ran out").map(|l| format!(" · {l}")).unwrap_or_default();
        if over > 0 {
            if let Some(cm) = self.campaign.encounter.find_mut(combatant) {
                let lost = cm.damage(over);
                line.push_str(&format!(", and the other {lost} damage carries over"));
            } else if let Some(c) = self.campaign.character_mut(character) {
                let soak = c.hp.temp.min(over);
                c.hp.temp -= soak;
                c.hp.current = (c.hp.current - (over - soak)).max(0);
                line.push_str(&format!(", and the other {over} damage carries over"));
            }
        }
        line
    }

    /// Out of the shape when the druid can't keep it: unconscious or dead.
    /// Runs with every change.
    pub(crate) fn settle_shapes(&mut self) {
        let falling: Vec<String> = self.campaign.characters.iter().filter(|c| c.wild_shape.as_ref().is_some_and(|w| w.spell.is_empty()) && (c.is_dead() || c.conditions.iter().any(|x| x == "unconscious"))).map(|c| c.id.clone()).collect();
        for id in falling {
            if let Some(l) = self.revert_shape(&id, "unconscious") {
                self.campaign.log(l);
            }
        }
    }

    /// A rest passes hours in a beast's shape: a short rest one, a long one
    /// eight. The line when the shape ended.
    pub(crate) fn rest_in_shape(&mut self, character: &str, long: bool) -> Option<String> {
        let c = self.campaign.character_mut(character)?;
        let ws = c.wild_shape.as_mut().filter(|w| w.spell.is_empty())?;
        let pass = if long { 8 } else { 1 };
        if ws.hours_left > pass {
            ws.hours_left -= pass;
            return None;
        }
        self.revert_shape(character, "its hours ran out")
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn limits_follow_the_table() {
        assert_eq!(super::limits(1), None);
        assert_eq!(super::limits(2), Some((0.25, false, false)));
        assert_eq!(super::limits(5), Some((0.5, false, true)));
        assert_eq!(super::limits(8), Some((1.0, true, true)));
        assert_eq!(super::hours(2), 1);
        assert_eq!(super::hours(9), 4);
    }
}
