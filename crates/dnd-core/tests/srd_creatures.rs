//! Creature rules the audit found broken: what a hit brings with it, innate
//! spells a day, a troll at 0, silvered weapons, swarms.

use dnd_core::model::*;
use dnd_core::play::RollMode;
use dnd_core::World;
use std::path::PathBuf;

/// Ann the rogue (no feature that takes back a failed save) and the creatures named, all in sight, no map.
fn world(creatures: &[&str]) -> (World, Vec<String>) {
    let mut w = World::new(vec![PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content")]);
    w.campaign.settings.players_roll_own_dice = false;
    let mut ch = Character::new("ann", "Ann");
    ch.species = "human".into();
    ch.classes = vec![ClassLevel { class: "rogue".into(), level: 10, ..Default::default() }];
    ch.base_abilities = Abilities { str: 16, dex: 14, con: 14, int: 10, wis: 10, cha: 10 };
    ch.hp.current = 80;
    w.campaign.characters.push(ch);
    let c = w.combatant_from_character("ann").unwrap();
    w.campaign.encounter.combatants.push(c);
    let mut ids = Vec::new();
    for k in creatures {
        let c = w.combatant_from_creature(k, None).unwrap();
        ids.push(c.id.clone());
        w.campaign.encounter.combatants.push(c);
    }
    for c in &mut w.campaign.encounter.combatants {
        c.visible = true;
    }
    (w, ids)
}

fn action(w: &World, creature: &str, name: &str) -> usize {
    w.library.creatures.get(creature).unwrap().actions.iter().position(|a| a.name.starts_with(name)).unwrap()
}

fn ann(w: &World) -> Combatant {
    let id = w.pc_combatant("ann").unwrap();
    w.campaign.encounter.find(&id).unwrap().clone()
}

/// Ann rolls a 1 on the save she was just asked for.
fn fail_after(w: &mut World, said: &str) -> String {
    let id = w.campaign.asks.iter().rev().find(|a| a.character == "ann" && a.total.is_none()).map(|a| a.id).unwrap_or_else(|| panic!("no save asked for after: {said}"));
    w.with_dice(&[1], |w| w.answer_ask("ann", id)).unwrap().unwrap().text
}

#[test]
fn a_hit_brings_its_save_its_grapple_and_its_drain() {
    // a giant spider's bite: a Constitution save against 2d8 poison
    let (mut w, ids) = world(&["giant_spider", "crocodile", "wight", "ghoul"]);
    let me = ann(&w).id;
    let hp = ann(&w).hp;
    let bite = action(&w, "giant_spider", "Bite");
    // 19 to hit, 1d8 piercing (4), the save a 1, 2d8 poison (5, 5)
    let r = w.with_dice(&[19, 4, 1, 5, 5], |w| w.creature_attack(&ids[0], bite, &me, RollMode::Normal)).unwrap().unwrap();
    assert!(r.text.contains("Constitution save"), "{}", r.text);
    let said = fail_after(&mut w, &r.text);
    assert!(hp - ann(&w).hp > 4 + 3, "the poison landed too: {} / {said}", r.text);

    // a crocodile's bite: grappled and restrained, escape DC 12
    let bite = action(&w, "crocodile", "Bite");
    let r = w.with_dice(&[19, 4], |w| w.creature_attack(&ids[1], bite, &me, RollMode::Normal)).unwrap().unwrap();
    let a = ann(&w);
    assert!(a.conditions.iter().any(|c| c == "grappled") && a.conditions.iter().any(|c| c == "restrained") && a.escape_dc == 12 && a.grappled_by == ids[1], "{}", r.text);
    // a second bite doesn't grapple twice; escaping is a check against the DC
    let r = w.with_dice(&[20], |w| w.escape_grapple(&me)).unwrap().unwrap();
    assert!(r.text.contains("escape DC 12") && r.hit == Some(true), "{}", r.text);
    let a = ann(&w);
    assert!(!a.conditions.iter().any(|c| c == "grappled" || c == "restrained") && a.escape_dc == 0);

    // a wight's Life Drain: a failed save lowers the hit point maximum, until a long rest
    let max = ann(&w).hp_max;
    let drain = action(&w, "wight", "Life Drain");
    let r = w.with_dice(&[19, 19, 3], |w| w.creature_attack(&ids[2], drain, &me, RollMode::Normal)).unwrap().unwrap();
    let said = fail_after(&mut w, &r.text);
    let lost = max - ann(&w).hp_max;
    let r = dnd_core::play::ActionResult { text: format!("{} / {said}", r.text), ..Default::default() };
    assert!(lost > 0 && w.campaign.character("ann").unwrap().hp.max_lost == lost, "{}", r.text);
    w.rest("ann", true).unwrap();
    assert_eq!(w.sheet("ann").unwrap().hp_max, max);

    // a ghoul's claws: paralyzed on a failed save
    let c = w.combatant_from_character("ann").unwrap();
    let _ = c;
    let claws = action(&w, "ghoul", "Claws");
    let r = w.with_dice(&[19, 3, 3, 1], |w| w.creature_attack(&ids[3], claws, &me, RollMode::Normal)).unwrap().unwrap();
    let said = fail_after(&mut w, &r.text);
    assert!(ann(&w).conditions.iter().any(|c| c == "paralyzed"), "{} / {said}", r.text);
}

#[test]
fn innate_spells_are_counted() {
    let (mut w, ids) = world(&["glabrezu"]);
    let lib = &w.library;
    let g = lib.creatures.get("glabrezu").unwrap();
    let spell = |id: &str| lib.spells.get(id).unwrap();
    assert_eq!(dnd_core::creature_slots::per_day(g, spell("power_word_stun")), Some(1));
    assert_eq!(dnd_core::creature_slots::per_day(g, spell("darkness")), None, "at will");
    let me = ann(&w).id;
    w.creature_cast(&ids[0], "power_word_stun", 8, &[me.clone()], None, RollMode::Normal, 16, 8).unwrap();
    let again = w.creature_cast(&ids[0], "power_word_stun", 8, &[me], None, RollMode::Normal, 16, 8);
    assert!(again.as_ref().is_err_and(|e| e.contains("no more until it rests")), "{again:?}");
    w.creature_rest(&ids[0], true);
    assert!(w.innate_left(&ids[0], "power_word_stun"));
}

#[test]
fn a_troll_gets_up_unless_fire_stopped_it() {
    let (mut w, ids) = world(&["troll", "troll"]);
    w.campaign.encounter.active = true;
    w.campaign.encounter.turn = 0;
    w.deal_damage(&ids[0], 500, "slashing");
    w.deal_damage(&ids[1], 500, "fire");
    let hp = |w: &World, id: &str| w.campaign.encounter.find(id).unwrap().hp;
    assert_eq!((hp(&w, &ids[0]), hp(&w, &ids[1])), (0, 0));
    w.next_turn();
    assert_eq!(w.campaign.encounter.current().unwrap().id, ids[0], "its turn isn't skipped");
    assert_eq!(hp(&w, &ids[0]), 10, "it regenerates from 0");
    w.next_turn();
    let burnt = w.campaign.encounter.find(&ids[1]).unwrap();
    assert!(burnt.hp == 0 && burnt.is_dead(), "fire stopped it: dead");
}

#[test]
fn silver_swarms_and_odd_defenses() {
    let (mut w, ids) = world(&["werewolf", "swarm_of_rats", "rakshasa"]);
    // a plain sword does nothing to a werewolf; a silvered one does
    let ch = w.campaign.character_mut("ann").unwrap();
    ch.inventory.push(InventoryItem { item: "longsword".into(), qty: 1, equipped: true, ..Default::default() });
    let wolf = |w: &World| w.campaign.encounter.find(&ids[0]).unwrap().hp;
    let before = wolf(&w);
    w.with_dice(&[19, 5], |w| w.pc_attack("ann", 0, &ids[0], RollMode::Normal)).unwrap().unwrap();
    assert_eq!(wolf(&w), before, "immune to a plain weapon");
    w.campaign.character_mut("ann").unwrap().inventory[0].name = "Silvered Longsword".into();
    assert_eq!(w.sheet("ann").unwrap().attacks[0].metal, "silvered");
    w.with_dice(&[19, 5], |w| w.pc_attack("ann", 0, &ids[0], RollMode::Normal)).unwrap().unwrap();
    assert!(wolf(&w) < before, "silver gets through");

    // a swarm at half its hit points bites for 1d6, not 2d6
    let me = ann(&w).id;
    let hp_max = w.campaign.encounter.find(&ids[1]).unwrap().hp_max;
    w.campaign.encounter.find_mut(&ids[1]).unwrap().hp = hp_max / 2;
    let hp = ann(&w).hp;
    w.with_dice(&[19, 6, 6], |w| w.creature_attack(&ids[1], 0, &me, RollMode::Normal)).unwrap().unwrap();
    assert_eq!(hp - ann(&w).hp, 6, "one die");

    // a rakshasa isn't vulnerable to a plain piercing weapon
    let r = w.campaign.encounter.find(&ids[2]).unwrap().clone();
    assert!(!w.defenses(&r, "piercing", false).vulnerable);
}

/// Use a creature's action by name, the first of its ways, on one target.
fn act(w: &mut World, by: &str, name: &str, way: usize, target: &str, dice: &[u32]) -> Result<dnd_core::play::ActionResult, String> {
    let d = w.deeds_of(by).into_iter().find(|d| d.name.starts_with(name)).unwrap_or_else(|| panic!("no {name} to use"));
    let way = d.ways.get(way).cloned().unwrap_or_else(|| panic!("{name} has no such way: {:?}", d.ways));
    w.with_dice(dice, |w| w.creature_act(by, &d.id, &way, &[target.to_string()], None, RollMode::Normal)).unwrap()
}

#[test]
fn swallowed_whole_and_out_again() {
    let (mut w, ids) = world(&["giant_toad", "goblin"]);
    let me = w.pc_combatant("ann").unwrap();
    let toad = ids[0].clone();
    // only what it is grappling
    assert!(act(&mut w, &toad, "Swallow", 0, &me, &[19, 4, 4]).unwrap_err().contains("grappling"));
    let bite = action(&w, "giant_toad", "Bite");
    w.with_dice(&[19, 4, 4], |w| w.creature_attack(&toad, bite, &me, RollMode::Normal)).unwrap().unwrap();
    assert_eq!(ann(&w).grappled_by, toad);
    let r = act(&mut w, &toad, "Swallow", 0, &me, &[19, 19, 4, 4]).unwrap();
    let a = ann(&w);
    assert!(a.swallowed_by == toad && a.grappled_by.is_empty() && a.conditions.iter().any(|c| c == "blinded") && a.conditions.iter().any(|c| c == "restrained"), "{}", r.text);
    // one at a time; nothing from outside reaches her, and she reaches only the toad
    w.campaign.encounter.find_mut(&ids[1]).unwrap().grappled_by = toad.clone();
    assert!(act(&mut w, &toad, "Swallow", 0, &ids[1], &[19, 4, 4]).unwrap_err().contains("already"));
    let e = w.creature_attack(&ids[1], 0, &me, RollMode::Normal).unwrap_err();
    assert!(e.contains("total cover"), "{e}");
    w.campaign.character_mut("ann").unwrap().inventory.push(InventoryItem { item: "shortsword".into(), qty: 1, equipped: true, ..Default::default() });
    assert!(w.pc_attack("ann", 0, &ids[1], RollMode::Normal).unwrap_err().contains("inside"));
    w.with_dice(&[15, 3, 3, 3, 3, 3, 3], |w| w.pc_attack("ann", 0, &toad, RollMode::Normal)).unwrap().unwrap();
    // acid at the start of the toad's turn
    let hp = ann(&w).hp;
    w.with_dice(&[6], |w| w.swallow_turn_test(&toad)).unwrap();
    assert_eq!(hp - ann(&w).hp, 6, "3d6 acid: {:?}", w.campaign.table.iter().rev().take(3).map(|t| t.text.clone()).collect::<Vec<_>>());
    // the toad dies: out of it, prone
    w.deal_damage(&toad, 500, "fire");
    w.swallow_turn_end_test(&me);
    let a = ann(&w);
    assert!(a.swallowed_by.is_empty() && a.conditions.iter().any(|c| c == "prone") && !a.conditions.iter().any(|c| c == "restrained"), "{:?}", a.conditions);
}

#[test]
fn a_worms_bite_a_chuuls_tentacles_a_roar_and_a_fling() {
    let (mut w, ids) = world(&["purple_worm", "chuul", "androsphinx", "kraken"]);
    let me = w.pc_combatant("ann").unwrap();
    // the purple worm's bite: a Dexterity save or swallowed
    let bite = action(&w, "purple_worm", "Bite");
    let r = w.with_dice(&[19, 1, 1, 1], |w| w.creature_attack(&ids[0], bite, &me, RollMode::Normal)).unwrap().unwrap();
    let said = fail_after(&mut w, &r.text);
    assert_eq!(ann(&w).swallowed_by, ids[0], "{said}");
    // 30 damage from inside on her turn: the worm saves or brings her up
    w.campaign.encounter.find_mut(&me).unwrap().swallower_hp += 30;
    w.with_dice(&[1], |w| w.swallow_turn_end_test(&me)).unwrap();
    let a = ann(&w);
    assert!(a.swallowed_by.is_empty() && a.conditions.iter().any(|c| c == "prone"), "{:?}", a.conditions);

    // a chuul's Tentacles: only on one it is grappling
    assert!(act(&mut w, &ids[1], "Tentacles", 0, &me, &[]).unwrap_err().contains("grappling"));
    w.campaign.encounter.find_mut(&me).unwrap().grappled_by = ids[1].clone();
    let r = act(&mut w, &ids[1], "Tentacles", 0, &me, &[]).unwrap();
    let said = fail_after(&mut w, &r.text);
    assert!(ann(&w).conditions.iter().any(|c| c == "paralyzed"), "{said}");
    w.campaign.encounter.find_mut(&me).unwrap().grappled_by.clear();

    // an androsphinx's roars come in their order, and the third is read
    let roar = w.deeds_of(&ids[2]).into_iter().find(|d| d.name.starts_with("Roar")).unwrap();
    assert_eq!(roar.ways.len(), 3, "{:?}", roar.ways);
    let e = w.creature_act(&ids[2], &roar.id, &roar.ways[2], &[me.clone()], None, RollMode::Normal).unwrap_err();
    assert!(e.contains("First Roar"), "{e}");

    // a kraken's Fling: what it is grappling, thrown and prone
    assert!(act(&mut w, &ids[3], "Fling", 0, &me, &[3]).unwrap_err().contains("grappling"));
    w.campaign.encounter.find_mut(&me).unwrap().grappled_by = ids[3].clone();
    let r = act(&mut w, &ids[3], "Fling", 0, &me, &[3]).unwrap();
    assert!(r.text.contains("thrown") && ann(&w).grappled_by.is_empty() && ann(&w).conditions.iter().any(|c| c == "prone"), "{}", r.text);
}

#[test]
fn a_rakshasa_fears_a_good_creatures_magic_point() {
    let (mut w, ids) = world(&["rakshasa"]);
    let r = w.campaign.encounter.find(&ids[0]).unwrap().clone();
    w.good_now = false;
    assert!(!w.defenses(&r, "piercing", true).vulnerable, "a magic point in no good hand");
    w.good_now = true;
    assert!(w.defenses(&r, "piercing", true).vulnerable);
}
