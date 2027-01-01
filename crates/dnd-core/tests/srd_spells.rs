//! Spells the SRD gives rules the plain "damage, save, attack" fields don't
//! cover: darts aimed one by one, a pool of hit points, how many creatures
//! and which kinds, rituals.

use dnd_core::model::*;
use dnd_core::play::RollMode;
use dnd_core::World;
use std::path::PathBuf;

fn world() -> World {
    let mut w = World::new(vec![PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content")]);
    // the fights here are about other rules: no one carries a pouch or a focus
    w.campaign.settings.spell_components = false;
    for (id, class, level, spells) in [
        ("wiz", "wizard", 9, vec!["magic_missile", "sleep", "scorching_ray", "hold_person", "fire_bolt", "detect_magic", "comprehend_languages", "vampiric_touch"]),
        ("cle", "cleric", 11, vec!["cure_wounds", "bless", "flame_strike", "detect_magic", "harm"]),
        ("sor", "sorcerer", 9, vec!["detect_magic", "magic_missile", "fire_bolt"]),
        ("wlk", "warlock", 5, vec!["eldritch_blast"]),
    ] {
        let mut ch = Character::new(id, id);
        ch.species = "human".into();
        ch.classes = vec![ClassLevel { class: class.into(), level, ..Default::default() }];
        ch.base_abilities = Abilities { str: 10, dex: 10, con: 14, int: 16, wis: 16, cha: 16 };
        ch.hp.current = 30;
        ch.spells.known = spells.iter().map(|s| s.to_string()).collect();
        ch.spells.prepared = spells.iter().filter(|s| **s != "comprehend_languages").map(|s| s.to_string()).collect();
        w.campaign.characters.push(ch);
        let c = w.combatant_from_character(id).unwrap();
        w.campaign.encounter.combatants.push(c);
    }
    for kind in ["ogre", "ogre", "ogre", "goblin", "goblin", "skeleton", "wolf", "fire_elemental"] {
        let c = w.combatant_from_creature(kind, None).unwrap();
        w.campaign.encounter.combatants.push(c);
    }
    for c in &mut w.campaign.encounter.combatants {
        c.visible = true;
    }
    w
}

fn ids(w: &World, name: &str) -> Vec<String> {
    w.campaign.encounter.combatants.iter().filter(|c| c.name.starts_with(name)).map(|c| c.id.clone()).collect()
}

fn hp(w: &World, id: &str) -> i32 {
    w.campaign.encounter.find(id).unwrap().hp
}

fn has(w: &World, id: &str, cond: &str) -> bool {
    w.campaign.encounter.find(id).unwrap().conditions.iter().any(|c| c == cond)
}

#[test]
fn magic_missile_has_three_darts_to_share() {
    let mut w = world();
    let ogres = ids(&w, "Ogre");
    let before: i32 = ogres.iter().map(|o| hp(&w, o)).sum();
    // three ogres: one dart each, 1d4 + 1 apiece (each die a 4)
    w.with_dice(&[4, 4, 4], |w| w.pc_cast("wiz", "magic_missile", 1, &ogres, RollMode::Normal)).unwrap().unwrap();
    assert_eq!(before - ogres.iter().map(|o| hp(&w, o)).sum::<i32>(), 15);
    // one ogre: all three
    let was = hp(&w, &ogres[0]);
    w.with_dice(&[1, 1, 1], |w| w.pc_cast("wiz", "magic_missile", 1, &ogres[..1], RollMode::Normal)).unwrap().unwrap();
    assert_eq!(was - hp(&w, &ogres[0]), 6);
    // a 2nd-level slot: four darts, and no more targets than that
    let all: Vec<String> = w.campaign.encounter.combatants.iter().filter(|c| !matches!(c.kind, CombatantKind::Pc { .. })).map(|c| c.id.clone()).collect();
    assert!(w.pc_cast("wiz", "magic_missile", 2, &all[..5], RollMode::Normal).unwrap_err().contains("makes 4"));
}

#[test]
fn eldritch_blast_and_scorching_ray_are_separate_attacks() {
    let mut w = world();
    let ogres = ids(&w, "Ogre");
    // a 5th-level warlock: two beams of 1d10, not one of 2d10
    let r = w.pc_cast("wlk", "eldritch_blast", 0, &ogres[..2], RollMode::Normal).unwrap();
    assert_eq!(r.text.matches("spell attack").count(), 2, "{}", r.text);
    assert!(w.pc_cast("wlk", "eldritch_blast", 0, &ogres, RollMode::Normal).is_err(), "two beams can't reach three");
    let r = w.pc_cast("wiz", "scorching_ray", 2, &ogres[..1], RollMode::Normal).unwrap();
    assert_eq!(r.text.matches("spell attack").count(), 3, "{}", r.text);
}

#[test]
fn sleep_takes_the_weakest_first_and_hurts_no_one() {
    let mut w = world();
    let goblins = ids(&w, "Goblin");
    let skeleton = ids(&w, "Skeleton");
    let ogres = ids(&w, "Ogre");
    let mut all = goblins.clone();
    all.extend(skeleton.clone());
    all.push(ogres[0].clone());
    let before: Vec<i32> = all.iter().map(|t| hp(&w, t)).collect();
    // a 3rd-level slot: 9d8, at least 9 and most often enough for both goblins (7 each);
    // the skeleton can't sleep and the ogre has too many hit points
    let r = w.pc_cast("wiz", "sleep", 3, &all, RollMode::Normal).unwrap();
    assert_eq!(all.iter().map(|t| hp(&w, t)).collect::<Vec<_>>(), before, "no damage: {}", r.text);
    let pool: i32 = r.text.split(" hit points of creatures").next().unwrap().rsplit(' ').next().unwrap().parse().unwrap();
    let asleep = goblins.iter().filter(|g| has(&w, g, "unconscious")).count() as i32;
    assert_eq!(asleep, (pool / 7).min(2), "{}", r.text);
    assert!(asleep >= 1);
    assert!(!has(&w, &skeleton[0], "unconscious") && !has(&w, &ogres[0], "unconscious"));
    // damage wakes a sleeper
    w.deal_damage(&goblins[0], 1, "fire");
    assert!(!has(&w, &goblins[0], "unconscious"));
}

#[test]
fn spells_count_their_targets_and_know_their_kinds() {
    let mut w = world();
    let goblins = ids(&w, "Goblin");
    let wolf = ids(&w, "Wolf");
    // Hold Person: one humanoid with a 2nd-level slot, two with a 3rd
    assert!(w.pc_cast("wiz", "hold_person", 2, &goblins, RollMode::Normal).unwrap_err().contains("1 creature"));
    assert!(w.pc_cast("wiz", "hold_person", 3, &goblins, RollMode::Normal).is_ok());
    let r = w.pc_cast("wiz", "hold_person", 2, &wolf, RollMode::Normal).unwrap();
    assert!(r.text.contains("only works on humanoid") && !has(&w, &wolf[0], "paralyzed"), "{}", r.text);
    // Bless: three with a 1st-level slot
    let four: Vec<String> = ["wiz", "cle", "sor", "wlk"].iter().map(|s| s.to_string()).collect();
    assert!(w.pc_cast("cle", "bless", 1, &four, RollMode::Normal).is_err());
    assert!(w.pc_cast("cle", "bless", 2, &four, RollMode::Normal).is_ok());
    // Cure Wounds does nothing for the undead
    let skeleton = ids(&w, "Skeleton");
    w.deal_damage(&skeleton[0], 5, "fire");
    let was = hp(&w, &skeleton[0]);
    w.pc_cast("cle", "cure_wounds", 1, &skeleton, RollMode::Normal).unwrap();
    assert_eq!(hp(&w, &skeleton[0]), was);
    // a spell kept on the caster still reaches the one it is used on
    let ogres = ids(&w, "Ogre");
    assert!(w.pc_cast("wiz", "vampiric_touch", 3, &ogres[..1], RollMode::Normal).is_ok());
}

#[test]
fn rituals_are_for_the_classes_that_cast_them() {
    let mut w = world();
    // a wizard reads one from the spellbook, prepared or not
    w.pc_cast("wiz", "comprehend_languages", 0, &[], RollMode::Normal).unwrap();
    // a cleric needs it prepared
    assert!(w.pc_cast("cle", "detect_magic", 0, &[], RollMode::Normal).is_ok());
    w.campaign.character_mut("cle").unwrap().spells.prepared.retain(|s| s != "detect_magic");
    assert!(w.pc_cast("cle", "detect_magic", 0, &[], RollMode::Normal).unwrap_err().contains("not prepared"));
    // a sorcerer has no ritual casting
    assert!(w.pc_cast("sor", "detect_magic", 0, &[], RollMode::Normal).unwrap_err().contains("rituals"));
    assert!(w.pc_cast("sor", "detect_magic", 1, &[], RollMode::Normal).is_ok());
}

#[test]
fn two_kinds_of_damage_each_meet_their_own_resistance() {
    let mut w = world();
    let el = ids(&w, "Fire Elemental");
    let was = hp(&w, &el[0]);
    // immune to fire: only the radiant half lands
    let (lost, _) = w.deal_damage(&el[0], 20, "fire and radiant");
    assert_eq!((lost, was - hp(&w, &el[0])), (10, 10));
    // Harm never takes the last hit point
    let goblins = ids(&w, "Goblin");
    w.pc_cast("cle", "harm", 6, &goblins[..1], RollMode::Normal).unwrap();
    assert_eq!(hp(&w, &goblins[0]), 1);
}

/// A turn in a fight: one action, one bonus action, and an action out of
/// turn is a readied one that uses the reaction.
#[test]
fn a_turn_has_one_action_and_one_bonus_action() {
    let mut w = world();
    let mut ch = Character::new("ftr", "ftr");
    ch.species = "human".into();
    ch.classes = vec![ClassLevel { class: "fighter".into(), level: 5, ..Default::default() }];
    ch.base_abilities = Abilities { str: 16, dex: 12, con: 14, int: 10, wis: 10, cha: 10 };
    ch.hp.current = 40;
    ch.inventory = vec![InventoryItem { item: "longsword".into(), qty: 1, equipped: true, ..Default::default() }];
    w.campaign.characters.push(ch);
    let mut c = w.combatant_from_character("ftr").unwrap();
    c.visible = true;
    w.campaign.encounter.combatants.push(c);
    let ogres = ids(&w, "Ogre");
    let turn_of = |w: &mut World, id: &str| {
        w.campaign.encounter.turn = w.campaign.encounter.combatants.iter().position(|c| c.id == id).unwrap();
        w.campaign.encounter.turn = (w.campaign.encounter.turn + w.campaign.encounter.combatants.len() - 1) % w.campaign.encounter.combatants.len();
        w.next_turn();
    };
    w.campaign.encounter.active = true;

    // the wizard: one spell with an action, then no second, no Dash, no Dodge
    turn_of(&mut w, "wiz");
    w.pc_cast("wiz", "fire_bolt", 0, &ogres[..1], RollMode::Normal).unwrap();
    assert!(w.pc_cast("wiz", "fire_bolt", 0, &ogres[..1], RollMode::Normal).unwrap_err().contains("used your action"));
    assert!(w.dash("wiz").unwrap_err().contains("used your action"));
    assert!(w.pc_dodge("wiz").unwrap_err().contains("used your action"));
    assert!(w.rest("wiz", false).unwrap_err().contains("fight"));
    // on the cleric's turn the wizard's spell is a readied one: the reaction, once
    turn_of(&mut w, "cle");
    assert!(w.pc_cast("wiz", "fire_bolt", 0, &ogres[..1], RollMode::Normal).unwrap_err().contains("Ready"), "nothing readied");
    // she readies on her own turn (her action), and lets it go on the cleric's
    turn_of(&mut w, "wiz");
    w.pc_ready("wiz").unwrap();
    assert!(w.dash("wiz").is_err(), "Ready took the action");
    turn_of(&mut w, "cle");
    let r = w.pc_cast("wiz", "fire_bolt", 0, &ogres[..1], RollMode::Normal).unwrap();
    assert!(r.text.contains("readied"), "{}", r.text);
    let wiz = w.campaign.encounter.combatants.iter().find(|c| c.name == w.campaign.character("wiz").unwrap().name).unwrap().id.clone();
    assert!(w.reaction_check(&wiz).unwrap_err().contains("no reaction left"));
    assert!(w.pc_cast("wiz", "fire_bolt", 0, &ogres[..1], RollMode::Normal).is_err(), "one readied action");
    // a reaction spell needs the reaction too
    assert!(w.pc_cast("wiz", "shield", 1, &[], RollMode::Normal).is_err());
    // a new turn of her own: the action is back
    turn_of(&mut w, "wiz");
    assert!(w.dash("wiz").is_ok());

    // the fighter: two attacks with Extra Attack and no third; Action Surge gives two more
    turn_of(&mut w, "ftr");
    let sword = w.sheet("ftr").unwrap().attacks.iter().position(|a| a.name.contains("Longsword")).unwrap();
    w.pc_attack("ftr", sword, &ogres[0], RollMode::Normal).unwrap();
    w.pc_attack("ftr", sword, &ogres[0], RollMode::Normal).unwrap();
    assert!(w.pc_attack("ftr", sword, &ogres[0], RollMode::Normal).unwrap_err().contains("no attacks left"));
    assert!(w.pc_dodge("ftr").unwrap_err().contains("used your action"));
    w.use_feature("ftr", "Action Surge", "", 0, "").unwrap();
    w.pc_attack("ftr", sword, &ogres[0], RollMode::Normal).unwrap();
    w.pc_attack("ftr", sword, &ogres[0], RollMode::Normal).unwrap();
    assert!(w.pc_attack("ftr", sword, &ogres[0], RollMode::Normal).is_err());
    // Second Wind is a bonus action: once
    w.campaign.character_mut("ftr").unwrap().hp.current = 5;
    w.sync_combatant_from_pc("ftr");
    w.use_feature("ftr", "Second Wind", "", 0, "").unwrap();

    // with the setting off nothing is counted
    w.campaign.settings.count_actions = false;
    assert!(w.pc_attack("ftr", sword, &ogres[0], RollMode::Normal).is_ok());
}
