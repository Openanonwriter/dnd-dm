//! Spell scrolls, and the verbal, somatic and material components of a
//! spell (Silence stops the first; full hands the other two).

use crate::model::{Character, InventoryItem, Item, Spell};
use crate::play::{ActionResult, ItemPay, RollMode};
use crate::sheet::Sheet;
use crate::spellfx::Aim;
use crate::{Library, World};

pub const SILENCE: &str = "silence";

/// Is this item a spell scroll?
pub fn is_scroll(item: &Item) -> bool {
    item.id.starts_with("spell_scroll") || item.name.to_lowercase().starts_with("spell scroll")
}

/// The spell written on a scroll: the one named in the stack's own name or
/// notes ("Scroll of Fireball"). The longest name that fits wins.
pub fn scroll_spell<'a>(lib: &'a Library, inv: &InventoryItem, item: &Item) -> Option<&'a Spell> {
    if !is_scroll(item) {
        return None;
    }
    let text = format!("{} {}", inv.name, inv.notes).to_lowercase();
    lib.spells.values().filter(|s| !s.hidden && !s.name.is_empty() && text.contains(&s.name.to_lowercase())).max_by_key(|s| s.name.len())
}

/// A scroll's save DC and attack bonus, by its spell's level.
pub fn scroll_numbers(level: u32) -> (i32, i32) {
    match level {
        0..=2 => (13, 5),
        3 | 4 => (15, 7),
        5 | 6 => (17, 9),
        7 | 8 => (18, 10),
        _ => (19, 11),
    }
}

/// The highest level of spell a character can cast with their slots.
pub fn highest_slot(sheet: &Sheet) -> u32 {
    let own = sheet.spell_slots.iter().rposition(|n| *n > 0).map(|i| i as u32 + 1).unwrap_or(0);
    own.max(sheet.pact_slots.map(|(_, l)| l).unwrap_or(0))
}

fn has_part(spell: &Spell, part: char) -> bool {
    spell.components.split('(').next().unwrap_or("").split(',').any(|p| p.trim().eq_ignore_ascii_case(&part.to_string()))
}

/// What a caster holds and carries, for a spell's components.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Hands {
    /// Hands taken up by a weapon or a shield.
    pub full: u32,
    pub shield: bool,
    /// A component pouch or a spellcasting focus is carried.
    pub focus: bool,
    /// A focus is in hand already: a staff or wand held, a holy symbol on the shield.
    pub focus_held: bool,
}

fn is_focus(id: &str, name: &str, kind: &str) -> bool {
    let t = format!("{id} {name}").to_lowercase();
    const INSTRUMENTS: [&str; 10] = ["bagpipes", "drum", "dulcimer", "flute", "lute", "lyre", "horn", "pan flute", "shawm", "viol"];
    t.contains("component pouch") || t.contains("component_pouch") || t.contains("focus") || t.contains("holy symbol") || t.contains("holy_symbol") || kind.to_lowercase().contains("instrument") || INSTRUMENTS.iter().any(|i| t.contains(i))
}

pub fn hands_of(lib: &Library, ch: &Character) -> Hands {
    let mut h = Hands::default();
    let mut holy = false;
    for i in &ch.inventory {
        let item = if i.custom { None } else { lib.item_for(i) };
        let (id, name, kind) = match &item {
            Some(it) => (it.id.clone(), if i.name.is_empty() { it.name.clone() } else { i.name.clone() }, it.kind.clone()),
            None => (i.item.clone(), i.name.clone(), String::new()),
        };
        let focus = is_focus(&id, &name, &kind);
        h.focus |= focus;
        holy |= format!("{id} {name}").to_lowercase().contains("holy");
        if !i.equipped {
            continue;
        }
        if let Some(it) = &item {
            if it.kind == "shield" || it.armor.as_ref().is_some_and(|a| a.category == "shield") {
                h.shield = true;
                h.full += 1;
            } else if it.weapon.is_some() {
                h.full += 1;
                // a staff that is also a focus
                h.focus_held |= focus;
            } else if focus {
                h.focus_held = true;
            }
        }
    }
    // a holy symbol can be borne on a shield
    h.focus_held |= holy && h.shield;
    h
}

impl World {
    /// Is a combatant inside a Silence, or gagged?
    pub fn silenced(&self, combatant: &str) -> bool {
        let Some(c) = self.campaign.encounter.find(combatant) else { return false };
        if c.conditions.iter().any(|x| x.eq_ignore_ascii_case("silenced") || x.eq_ignore_ascii_case("gagged")) {
            return true;
        }
        let feet = crate::grid::combatant_footprint(c, &self.library.rules);
        self.campaign.map.lasting.iter().filter(|l| l.spell == SILENCE).filter_map(|l| self.lasting_area(l)).any(|p| feet.iter().any(|q| p.cells.contains(q)))
    }

    /// The components a spell needs that its caster can't give now.
    pub(crate) fn component_bar(&self, character: &str, me: Option<&str>, sheet: &Sheet, spell: &Spell) -> Result<(), String> {
        if has_part(spell, 'V') && me.is_some_and(|m| self.silenced(m)) {
            return Err(format!("no sound can be made here: {} has a verbal component", spell.name));
        }
        if !self.campaign.settings.spell_components {
            return Ok(());
        }
        let Some(ch) = self.campaign.character(character) else { return Ok(()) };
        let (s, m) = (has_part(spell, 'S'), has_part(spell, 'M'));
        if !s && !m {
            return Ok(());
        }
        let h = hands_of(&self.library, ch);
        let war_caster = crate::passives::has(sheet, "War Caster");
        let costly = crate::components::costly(spell).is_some();
        if m && !costly && !h.focus {
            return Err(format!("{} has a material component: carry a component pouch or a spellcasting focus", spell.name));
        }
        if h.full >= 2 && !(m && h.focus_held) && !(war_caster && !m) {
            let what = if m { "its material component" } else { "its gestures" };
            return Err(format!("both hands are full: {} needs a free hand for {what}", spell.name));
        }
        Ok(())
    }

    /// Read a spell scroll: its spell is cast with the scroll's own DC and
    /// attack bonus, no slot and no components, and the scroll is gone. A
    /// spell of a higher level than the reader can cast takes an ability
    /// check (DC 10 + its level), and a failure wastes the scroll.
    #[allow(clippy::too_many_arguments)]
    pub fn pc_read_scroll(&mut self, character: &str, item: &str, targets: &[String], aim: Option<&Aim>, mode: RollMode) -> Result<ActionResult, String> {
        let (_, inv, it) = self.stack_of(character, item)?;
        let sp = scroll_spell(&self.library, &inv, &it).cloned().ok_or("which spell is on this scroll? Write its name in the scroll's notes")?;
        let sheet = self.sheet(character).ok_or("no such character")?;
        let ch = self.campaign.character(character).ok_or("no such character")?.clone();
        let any_list = crate::passives::has(&sheet, "Use Magic Device");
        let block = sheet.spellcasting.iter().find(|b| sp.classes.iter().any(|c| c.eq_ignore_ascii_case(&b.class))).cloned();
        if block.is_none() && !any_list {
            return Err(format!("the scroll is unintelligible: {} isn't on your class's spell list", sp.name));
        }
        let ability_mod = block.as_ref().or(sheet.spellcasting.first()).map(|b| b.ability_mod).unwrap_or(0);
        let name = if inv.name.is_empty() { format!("{} ({})", it.name, sp.name) } else { inv.name.clone() };
        if let Some(me) = self.pc_combatant(character) {
            self.can_act(&me)?;
            if let Some(c) = crate::turn_budget::Cost::of(&sp.casting_time) {
                self.budget_check(&me, c)?;
            }
        }
        if sp.level > highest_slot(&sheet) && sp.level > 0 {
            let dc = 10 + sp.level as i32;
            self.rng.about(format!("{}: reading {name} (spellcasting ability check, DC {dc})", ch.name));
            let (d, shown) = self.d20(RollMode::Normal);
            let total = d + ability_mod;
            if total < dc {
                self.use_up(character, item, 1);
                let text = format!("reads {name}: ability check {shown} + {ability_mod} = {total} against DC {dc}: the spell fades from the scroll");
                if let (Some(me), Some(c)) = (self.pc_combatant(character), crate::turn_budget::Cost::of(&sp.casting_time)) {
                    self.budget_spend(&me, c);
                }
                self.campaign.say(&ch.name, text.clone(), "item");
                self.touch();
                return Ok(ActionResult { text, total: total as i64, ..Default::default() });
            }
        }
        let (dc, attack) = scroll_numbers(sp.level);
        let by = ItemPay { item: name.clone(), dc, attack, ability_mod, ..Default::default() };
        let mut r = self.cast_spell(character, &sheet, &ch, &sp, sp.level, targets, aim, mode, &by)?;
        self.use_up(character, item, 1);
        r.text.push_str(&format!(" · {name}: used up"));
        self.touch();
        Ok(r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn components_are_read_from_the_line() {
        let sp = |c: &str| Spell { components: c.into(), ..Default::default() };
        assert!(has_part(&sp("V, S, M (a bit of fleece)"), 'M'));
        assert!(!has_part(&sp("V, S"), 'M'));
        assert!(!has_part(&sp("S, M (a silver mirror)"), 'V'));
        assert_eq!(scroll_numbers(3), (15, 7));
        assert_eq!(scroll_numbers(9), (19, 11));
    }
}
