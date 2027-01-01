//! Attunement and curses. A character is attuned to at most three items.
//! A cursed item (`Item::is_cursed`, or one the DM cursed by hand) curses
//! whoever attunes to it: they learn of the curse, and they cannot end the
//! attunement, put the item down or throw it away until the DM removes the
//! curse. The DM's app may go past the limit (a house rule); a player's
//! changes are held to these rules by [`hold`].

use crate::model::{Character, InventoryItem};
use crate::Library;

/// The most items a character can be attuned to at once.
pub const LIMIT: usize = 3;

/// This item, as carried, is cursed: the library's item, or the DM's mark.
pub fn is_cursed(lib: &Library, inv: &InventoryItem) -> bool {
    inv.cursed || (!inv.custom && lib.item_for(inv).is_some_and(|i| i.is_cursed()))
}

/// The item needs attunement to work.
pub fn needs_attunement(lib: &Library, inv: &InventoryItem) -> bool {
    !inv.custom && lib.item_for(inv).is_some_and(|i| i.requires_attunement)
}

/// How many items the character is attuned to.
pub fn attuned(ch: &Character) -> usize {
    ch.inventory.iter().filter(|i| i.attuned).count()
}

/// The cursed item holds on to its owner: attuned to it and cursed.
pub fn bound(lib: &Library, inv: &InventoryItem) -> bool {
    inv.attuned && is_cursed(lib, inv)
}

/// Whether the character is one who may attune to an item limited to some
/// ("a dwarf", "a spellcaster", "a cleric, druid, or paladin", "a creature
/// of good alignment"). None when the words name nothing the app knows.
/// `casts`: the character has spellcasting.
pub fn fits(lib: &Library, ch: &Character, by: &str, casts: bool) -> Option<bool> {
    let by = by.to_lowercase();
    if by.trim().is_empty() {
        return Some(true);
    }
    let mut known = false;
    let mut fits = false;
    let alignment = ch.alignment.to_lowercase();
    let species = lib.species.get(&ch.species).map(|s| s.name.to_lowercase()).unwrap_or_default();
    let own_species = format!("{} {}", ch.species.to_lowercase().replace('_', " "), species);
    for word in by.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()) {
        if matches!(word, "a" | "an" | "or" | "and" | "creature" | "of" | "alignment" | "by") {
            continue;
        }
        if word == "spellcaster" {
            known = true;
            fits |= casts;
        } else if matches!(word, "good" | "evil" | "lawful" | "chaotic" | "neutral") {
            known = true;
            fits |= alignment.contains(word);
        } else if lib.classes.iter().any(|(id, c)| id == word || c.name.to_lowercase() == word) {
            known = true;
            fits |= ch.classes.iter().any(|cl| cl.class == word || lib.classes.get(&cl.class).is_some_and(|c| c.name.to_lowercase() == word));
        } else if lib.species.iter().any(|(id, s)| id.split('_').any(|n| n == word) || s.name.to_lowercase().split(' ').any(|n| n == word)) {
            known = true;
            fits |= own_species.split(' ').any(|n| n == word);
        }
    }
    known.then_some(fits)
}

/// An item's description without its curse (for a player who doesn't know
/// of it yet): the paragraph that starts "Curse." is left out.
pub fn without_curse(text: &str) -> String {
    let paragraphs: Vec<&str> = text.split("\n\n").filter(|p| !p.trim_start().starts_with("Curse.")).collect();
    paragraphs.join("\n\n")
}

/// Each new item's place in the old inventory: the one in the same place,
/// or the next like it not yet taken.
fn pairs(old: &[InventoryItem], new: &[InventoryItem]) -> Vec<Option<usize>> {
    let mut used = vec![false; old.len()];
    new.iter()
        .enumerate()
        .map(|(i, n)| {
            let same = |o: &InventoryItem| o.item == n.item && o.custom == n.custom && o.name == n.name;
            let at = if old.get(i).is_some_and(|o| !used[i] && same(o)) { Some(i) } else { (0..old.len()).find(|&j| !used[j] && same(&old[j])) };
            if let Some(j) = at {
                used[j] = true;
            }
            at
        })
        .collect()
}

/// Hold a player's changes to the rules: no more than [`LIMIT`] attuned
/// (unless the DM let them have more already), and a cursed item stays
/// attuned, carried and held. Attuning to a cursed item makes its curse
/// known. What was held back or found out, for the log.
pub fn hold(lib: &Library, old: &Character, ch: &mut Character) -> Vec<String> {
    let mut notes = Vec::new();
    let name = |lib: &Library, i: &InventoryItem| if !i.name.is_empty() || i.custom { if i.name.is_empty() { i.item.clone() } else { i.name.clone() } } else { lib.item_for(i).map(|x| x.name.clone()).unwrap_or_else(|| i.item.clone()) };
    let at = pairs(&old.inventory, &ch.inventory);
    // the curse holds on
    for (n, o) in at.iter().enumerate() {
        let Some(o) = *o else { continue };
        let before = &old.inventory[o];
        if bound(lib, before) {
            let item = &mut ch.inventory[n];
            if !item.attuned || (before.equipped && !item.equipped) || item.qty < before.qty {
                notes.push(format!("{} can't let go of the cursed {}", ch.name, name(lib, before)));
            }
            item.attuned = true;
            item.equipped |= before.equipped;
            item.qty = item.qty.max(before.qty);
        }
    }
    for (o, before) in old.inventory.iter().enumerate() {
        if bound(lib, before) && !at.contains(&Some(o)) {
            notes.push(format!("{} can't let go of the cursed {}", ch.name, name(lib, before)));
            ch.inventory.push(before.clone());
        }
    }
    // three at most (or as many as the DM allowed)
    let allowed = LIMIT.max(attuned(old));
    let mut over = attuned(ch).saturating_sub(allowed);
    let at = pairs(&old.inventory, &ch.inventory);
    for n in (0..ch.inventory.len()).rev() {
        if over == 0 {
            break;
        }
        let was = at[n].map(|o| old.inventory[o].attuned).unwrap_or(false);
        if ch.inventory[n].attuned && !was {
            ch.inventory[n].attuned = false;
            over -= 1;
            notes.push(format!("{} is attuned to {LIMIT} items already: not to {}", ch.name, name(lib, &ch.inventory[n])));
        }
    }
    // an item only some may attune to ("by a cleric", "by a dwarf")
    // (Use Magic Device: a thief ignores what an item asks of its user)
    let (casts, any) = {
        let s = crate::sheet::derive(ch, lib);
        (!s.spellcasting.is_empty(), crate::passives::has(&s, "Use Magic Device"))
    };
    let at = pairs(&old.inventory, &ch.inventory);
    for n in 0..ch.inventory.len() {
        let was = at[n].map(|o| old.inventory[o].attuned).unwrap_or(false);
        if !ch.inventory[n].attuned || was || ch.inventory[n].custom {
            continue;
        }
        let Some(by) = lib.item_for(&ch.inventory[n]).map(|i| i.attuned_by()) else { continue };
        if !any && fits(lib, ch, &by, casts) == Some(false) {
            ch.inventory[n].attuned = false;
            notes.push(format!("{} can't attune to {}: it takes {by}", ch.name, name(lib, &ch.inventory[n])));
        }
    }
    // attuning reveals a curse
    for item in &mut ch.inventory {
        if item.attuned && !item.curse_known && is_cursed(lib, item) {
            item.curse_known = true;
            notes.push(format!("{} attuned to {} and is cursed", ch.name, name(lib, item)));
        }
    }
    notes
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Class, Item, Species};

    fn lib() -> Library {
        let mut lib = Library::default();
        let item = |id: &str, desc: &str| Item { id: id.into(), name: id.replace('_', " "), description: desc.into(), requires_attunement: true, rarity: "rare".into(), ..Default::default() };
        lib.items.insert("glum_ring".into(), item("glum_ring", "Ring, rare (requires attunement)\n\nYou feel glum.\n\nCurse. You can't take it off."));
        for id in ["ring_a", "ring_b", "ring_c", "ring_d"] {
            lib.items.insert(id.into(), item(id, "Ring, rare (requires attunement by a cleric or paladin)"));
        }
        lib.classes.insert("cleric".into(), Class { id: "cleric".into(), name: "Cleric".into(), ..Default::default() });
        lib.classes.insert("paladin".into(), Class { id: "paladin".into(), name: "Paladin".into(), ..Default::default() });
        lib.species.insert("hill_dwarf".into(), Species { id: "hill_dwarf".into(), name: "Hill Dwarf".into(), ..Default::default() });
        lib
    }

    fn carry(id: &str, attuned: bool) -> InventoryItem {
        InventoryItem { item: id.into(), qty: 1, attuned, equipped: attuned, ..Default::default() }
    }

    #[test]
    fn who_may_attune_is_read_from_the_description() {
        let lib = lib();
        let ring = &lib.items["ring_a"];
        assert_eq!(ring.attuned_by(), "a cleric or paladin");
        assert!(lib.items["glum_ring"].is_cursed() && !ring.is_cursed());
        let mut ch = Character::new("a", "A");
        assert_eq!(fits(&lib, &ch, "a cleric or paladin", false), Some(false));
        ch.classes.push(crate::model::ClassLevel { class: "paladin".into(), ..Default::default() });
        assert_eq!(fits(&lib, &ch, "a cleric or paladin", false), Some(true));
        assert_eq!(fits(&lib, &ch, "a spellcaster", true), Some(true));
        ch.species = "hill_dwarf".into();
        assert_eq!(fits(&lib, &ch, "a dwarf", false), Some(true));
        ch.alignment = "Lawful Good".into();
        assert_eq!(fits(&lib, &ch, "a creature of evil alignment", false), Some(false));
        assert_eq!(fits(&lib, &ch, "a bugbear-friend", false), None, "words it doesn't know");
        assert_eq!(fits(&lib, &ch, "a creature with the same alignment as the sword", false), None);
    }

    #[test]
    fn three_at_most_unless_the_dm_allowed_more() {
        let lib = lib();
        let mut old = Character::new("a", "A");
        old.classes.push(crate::model::ClassLevel { class: "paladin".into(), ..Default::default() });
        old.inventory = vec![carry("ring_a", true), carry("ring_b", true), carry("ring_c", true), carry("ring_d", false)];
        let mut ch = old.clone();
        ch.inventory[3].attuned = true;
        let notes = hold(&lib, &old, &mut ch);
        assert!(!ch.inventory[3].attuned && notes.len() == 1, "{notes:?}");
        // swapping one for another is fine
        let mut ch = old.clone();
        ch.inventory[0].attuned = false;
        ch.inventory[3].attuned = true;
        assert!(hold(&lib, &old, &mut ch).is_empty());
        assert_eq!(attuned(&ch), 3);
        // the DM gave a fourth: it stays
        let mut four = old.clone();
        four.inventory[3].attuned = true;
        let mut ch = four.clone();
        assert!(hold(&lib, &four, &mut ch).is_empty());
        assert_eq!(attuned(&ch), 4);
    }

    #[test]
    fn a_cursed_item_holds_on_and_its_curse_shows_when_attuned() {
        let lib = lib();
        let mut old = Character::new("a", "A");
        old.inventory = vec![carry("glum_ring", false)];
        // attuning finds the curse out
        let mut ch = old.clone();
        ch.inventory[0].attuned = true;
        ch.inventory[0].equipped = true;
        hold(&lib, &old, &mut ch);
        assert!(ch.inventory[0].curse_known);
        // and then it can't be ended, taken off or thrown away
        let old = ch.clone();
        let mut ch = old.clone();
        ch.inventory[0].attuned = false;
        ch.inventory[0].equipped = false;
        let notes = hold(&lib, &old, &mut ch);
        assert!(ch.inventory[0].attuned && ch.inventory[0].equipped && !notes.is_empty());
        let mut ch = old.clone();
        ch.inventory.clear();
        hold(&lib, &old, &mut ch);
        assert_eq!(ch.inventory.len(), 1);
        // the DM curses a plain one by hand
        let mut plain = carry("ring_a", true);
        assert!(!is_cursed(&lib, &plain));
        plain.cursed = true;
        assert!(bound(&lib, &plain));
    }

    #[test]
    fn a_player_s_changes_are_held_to_the_rules() {
        let mut w = crate::World::new(Vec::new());
        w.library = lib();
        let mut ch = Character::new("bo", "Bo");
        ch.inventory = vec![carry("ring_a", true), carry("ring_b", true), carry("ring_c", true), carry("glum_ring", false)];
        w.campaign.characters.push(ch);
        let mut view = w.player_character(w.campaign.character("bo").unwrap());
        view.inventory[3].attuned = true;
        let back = w.player_patch("bo", crate::api::PlayerPatch::from_character(&view)).unwrap();
        assert!(!back.inventory[3].attuned && !back.inventory[3].curse_known, "a fourth is refused");
        assert!(w.campaign.log.iter().any(|l| l.text.contains("attuned to 3 items already")));
        view.inventory[0].attuned = false;
        let back = w.player_patch("bo", crate::api::PlayerPatch::from_character(&view)).unwrap();
        assert!(back.inventory[3].attuned && back.inventory[3].curse_known, "in its place, and cursed");
    }

    #[test]
    fn the_curse_paragraph_is_left_out_until_known() {
        let text = &lib().items["glum_ring"].description;
        let shown = without_curse(text);
        assert!(shown.contains("You feel glum.") && !shown.contains("Curse."));
        let mut ch = Character::new("a", "A");
        ch.inventory = vec![InventoryItem { cursed: true, ..carry("ring_a", false) }];
        assert!(!ch.player_view().inventory[0].cursed, "the DM's curse is a secret");
        ch.inventory[0].curse_known = true;
        assert!(ch.player_view().inventory[0].cursed);
    }
}
