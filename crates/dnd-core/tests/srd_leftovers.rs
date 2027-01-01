//! The audit's last open items: a versatile weapon in both hands, hands
//! that are full, rage's Strength, a spell cast with a bonus action,
//! Phantasmal Killer, a net, who may attune, which way a lantern points,
//! and what the table tells players of a creature they can't see.

use dnd_core::model::*;
use dnd_core::play::RollMode;
use dnd_core::World;
use std::path::PathBuf;

fn world() -> World {
    World::new(vec![PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content")])
}

fn hero(w: &mut World, id: &str, class: &str, level: u32, items: &[&str]) {
    let mut ch = Character::new(id, id);
    ch.species = "human".into();
    ch.classes = vec![ClassLevel { class: class.into(), level, ..Default::default() }];
    ch.base_abilities = Abilities { str: 16, dex: 14, con: 14, int: 16, wis: 16, cha: 10 };
    ch.hp.current = 40;
    ch.inventory = items.iter().map(|i| InventoryItem { item: i.to_string(), qty: 1, equipped: true, ..Default::default() }).collect();
    w.campaign.characters.push(ch);
}

fn fight(w: &mut World, pcs: &[&str], creatures: &[&str]) -> Vec<String> {
    for p in pcs {
        let c = w.combatant_from_character(p).unwrap();
        w.campaign.encounter.combatants.push(c);
    }
    let mut out = Vec::new();
    for k in creatures {
        let c = w.combatant_from_creature(k, None).unwrap();
        out.push(c.id.clone());
        w.campaign.encounter.combatants.push(c);
    }
    for c in &mut w.campaign.encounter.combatants {
        c.visible = true;
    }
    w.campaign.encounter.active = true;
    w.campaign.encounter.turn = 0;
    out
}

fn line(w: &World, id: &str, name: &str) -> Option<(usize, dnd_core::sheet::AttackLine)> {
    w.sheet(id).unwrap().attacks.into_iter().enumerate().find(|(_, a)| a.name == name)
}

#[test]
fn a_versatile_weapon_in_both_hands_and_hands_that_are_full() {
    let mut w = world();
    hero(&mut w, "ann", "fighter", 1, &["longsword"]);
    w.campaign.character_mut("ann").unwrap().choices.insert("Fighting Style".into(), vec!["style_great_weapon".into()]);
    // one hand: 1d8; both: 1d10, with Great Weapon Fighting's rerolls
    let (_, one) = line(&w, "ann", "Longsword").unwrap();
    assert!(one.damage.starts_with("1d8 "), "{}", one.damage);
    let (_, two) = line(&w, "ann", "Longsword (two hands)").unwrap();
    assert_eq!(two.damage, "1d10r2 + 3");
    // it comes after the others, so their places stay
    let s = w.sheet("ann").unwrap();
    assert_eq!(s.attacks.last().unwrap().name, "Longsword (two hands)");
    // Dueling is for one hand only
    w.campaign.character_mut("ann").unwrap().choices.insert("Fighting Style".into(), vec!["style_dueling".into()]);
    assert_eq!(line(&w, "ann", "Longsword").unwrap().1.damage, "1d8 + 5");
    assert_eq!(line(&w, "ann", "Longsword (two hands)").unwrap().1.damage, "1d10 + 3");
    // a shield in the other hand: no two-handed swing
    w.campaign.character_mut("ann").unwrap().inventory.push(InventoryItem { item: "shield".into(), qty: 1, equipped: true, ..Default::default() });
    assert!(line(&w, "ann", "Longsword (two hands)").is_none());

    // a greatsword and a shield: the sword can't be swung
    hero(&mut w, "bob", "fighter", 1, &["greatsword", "shield"]);
    let goblins = fight(&mut w, &["bob"], &["goblin"]);
    let (i, g) = line(&w, "bob", "Greatsword").unwrap();
    assert!(!g.no_hands.is_empty());
    assert!(w.pc_attack("bob", i, &goblins[0], RollMode::Normal).unwrap_err().contains("two hands"));
    w.campaign.character_mut("bob").unwrap().inventory.retain(|x| x.item != "shield");
    w.with_dice(&[15, 7], |w| w.pc_attack("bob", i, &goblins[0], RollMode::Normal)).unwrap().unwrap();
}

#[test]
fn rage_gives_advantage_on_strength_unless_in_heavy_armor() {
    let mut w = world();
    hero(&mut w, "bar", "barbarian", 3, &[]);
    let edge = |w: &World, t: &str| w.sheet("bar").unwrap().edges.iter().any(|e| e.target == t && e.advantage);
    assert!(!edge(&w, "check.str"), "not raging");
    w.campaign.character_mut("bar").unwrap().conditions.push("raging".into());
    assert!(edge(&w, "check.str") && edge(&w, "save.str"));
    w.campaign.character_mut("bar").unwrap().inventory.push(InventoryItem { item: "plate".into(), qty: 1, equipped: true, ..Default::default() });
    assert!(!edge(&w, "check.str") && !edge(&w, "save.str"), "heavy armor");
}

#[test]
fn a_bonus_action_spell_leaves_room_for_a_cantrip_only() {
    let mut w = world();
    hero(&mut w, "cle", "cleric", 5, &[]);
    {
        let ch = w.campaign.character_mut("cle").unwrap();
        ch.spells.known = vec!["healing_word".into(), "guiding_bolt".into(), "sacred_flame".into()];
        ch.spells.prepared = ch.spells.known.clone();
    }
    let ogres = fight(&mut w, &["cle"], &["ogre"]);
    let me = w.campaign.encounter.combatants[0].id.clone();
    w.with_dice(&[3], |w| w.pc_cast("cle", "healing_word", 1, &[me.clone()], RollMode::Normal)).unwrap().unwrap();
    let e = w.pc_cast("cle", "guiding_bolt", 1, &ogres, RollMode::Normal).unwrap_err();
    assert!(e.contains("bonus action"), "{e}");
    // a cantrip with a casting time of 1 action is fine
    w.with_dice(&[1, 5], |w| w.pc_cast("cle", "sacred_flame", 0, &ogres, RollMode::Normal)).unwrap().unwrap();

    // the other way round: a leveled spell first, then no bonus-action spell
    let mut w = world();
    hero(&mut w, "cle", "cleric", 5, &[]);
    {
        let ch = w.campaign.character_mut("cle").unwrap();
        ch.spells.known = vec!["healing_word".into(), "guiding_bolt".into()];
        ch.spells.prepared = ch.spells.known.clone();
    }
    let ogres = fight(&mut w, &["cle"], &["ogre"]);
    let me = w.campaign.encounter.combatants[0].id.clone();
    w.with_dice(&[2, 10], |w| w.pc_cast("cle", "guiding_bolt", 1, &ogres, RollMode::Normal)).unwrap().unwrap();
    let e = w.pc_cast("cle", "healing_word", 1, &[me], RollMode::Normal).unwrap_err();
    assert!(e.contains("another spell this turn"), "{e}");
}

#[test]
fn phantasmal_killer_hurts_at_each_failed_save() {
    let mut w = world();
    hero(&mut w, "wiz", "wizard", 9, &[]);
    {
        let ch = w.campaign.character_mut("wiz").unwrap();
        ch.spells.known = vec!["phantasmal_killer".into()];
        ch.spells.prepared = ch.spells.known.clone();
    }
    let ogres = fight(&mut w, &["wiz"], &["ogre"]);
    let hp = |w: &World| w.campaign.encounter.find(&ogres[0]).unwrap().hp;
    let before = hp(&w);
    w.with_dice(&[1], |w| w.pc_cast("wiz", "phantasmal_killer", 4, &ogres, RollMode::Normal)).unwrap().unwrap();
    assert_eq!(hp(&w), before, "nothing at once");
    assert!(w.campaign.encounter.find(&ogres[0]).unwrap().conditions.contains(&"frightened".to_string()));
    // the end of the ogre's turn: a failed save, 4d10 psychic
    w.campaign.encounter.turn = 1;
    w.with_dice(&[1, 22], |w| w.next_turn()).unwrap();
    assert_eq!(hp(&w), before - 22);
    // a made save ends it
    w.campaign.encounter.turn = 1;
    w.with_dice(&[20], |w| w.next_turn()).unwrap();
    assert_eq!(hp(&w), before - 22);
    assert!(!w.campaign.encounter.find(&ogres[0]).unwrap().conditions.contains(&"frightened".to_string()));
}

#[test]
fn a_net_is_the_only_attack_of_its_action_and_can_be_got_out_of() {
    let mut w = world();
    hero(&mut w, "ftr", "fighter", 5, &["net", "longsword"]);
    let goblins = fight(&mut w, &["ftr"], &["goblin"]);
    let (net, _) = line(&w, "ftr", "Net").unwrap();
    let (sword, _) = line(&w, "ftr", "Longsword").unwrap();
    w.with_dice(&[18, 18], |w| w.pc_attack("ftr", net, &goblins[0], RollMode::Normal)).unwrap().unwrap();
    let goblin = w.campaign.encounter.find(&goblins[0]).unwrap().clone();
    assert!(goblin.conditions.contains(&"restrained".to_string()));
    let held = goblin.spell_effects.iter().find(|e| e.name == "Net").expect("the net holds it");
    assert_eq!((held.free_by.as_str(), held.free_dc), ("check:str", 10));
    // no second attack with that action, though a fighter 5 has two
    assert!(w.pc_attack("ftr", sword, &goblins[0], RollMode::Normal).unwrap_err().contains("no attacks left"));
    // the goblin gets out with a Strength check
    let id = held.id;
    w.with_dice(&[19], |w| w.break_free(&goblins[0], id)).unwrap().unwrap();
    assert!(!w.campaign.encounter.find(&goblins[0]).unwrap().conditions.contains(&"restrained".to_string()));
}

#[test]
fn an_item_for_one_class_is_not_attuned_by_another() {
    let mut w = world();
    hero(&mut w, "ftr", "fighter", 5, &["holy_avenger"]);
    hero(&mut w, "pal", "paladin", 5, &["holy_avenger"]);
    for (id, fits) in [("ftr", false), ("pal", true)] {
        let old = w.campaign.character(id).unwrap().clone();
        let mut ch = old.clone();
        ch.inventory[0].attuned = true;
        let notes = dnd_core::attunement::hold(&w.library, &old, &mut ch);
        assert_eq!(ch.inventory[0].attuned, fits, "{id}: {notes:?}");
    }
    // an unattuned item shows no charges and casts nothing
    let inv = InventoryItem { item: "staff_of_charming".into(), qty: 1, equipped: true, ..Default::default() };
    assert!(dnd_core::item_use::line_extras(&w.library, &inv).charges.is_none());
    assert!(dnd_core::item_use::line_extras(&w.library, &InventoryItem { attuned: true, ..inv }).charges.is_some());
}

#[test]
fn a_lantern_is_pointed_by_hand() {
    let mut w = world();
    hero(&mut w, "ann", "fighter", 1, &[]);
    fight(&mut w, &["ann"], &[]);
    let me = w.campaign.encounter.combatants[0].id.clone();
    w.face(&me, "n").unwrap();
    assert!((w.campaign.encounter.find(&me).unwrap().facing + std::f32::consts::FRAC_PI_2).abs() < 0.001);
    w.pc_face("ann", "e").unwrap();
    assert!(w.campaign.encounter.find(&me).unwrap().facing.abs() < 0.001);
    assert!(w.face(&me, "up").is_err());
    assert!(!w.shines_one_way(&me));
    w.campaign.character_mut("ann").unwrap().inventory.push(InventoryItem { item: "bullseye_lantern".into(), qty: 1, lit: true, ..Default::default() });
    assert!(w.shines_one_way(&me));
}

#[test]
fn the_table_does_not_name_a_creature_the_party_cannot_see() {
    let mut w = world();
    hero(&mut w, "ann", "fighter", 1, &[]);
    let goblins = fight(&mut w, &["ann"], &["goblin", "goblin"]);
    w.campaign.settings.hide_invisible = true;
    let name = w.campaign.encounter.find(&goblins[0]).unwrap().name.clone();
    w.campaign.say(&name, "takes its turn", "turn");
    w.campaign.say("", format!("{name} may be struck as it leaves"), "turn");
    let last = |w: &World| w.table_for_players(2);
    assert_eq!(last(&w)[0].who, name);
    w.campaign.encounter.find_mut(&goblins[0]).unwrap().conditions.push("invisible".into());
    let t = last(&w);
    assert_eq!(t[0].who, "Someone unseen");
    assert!(!t[1].text.contains(&name), "{}", t[1].text);
    // and no chance to strike at what they can't see is offered
    let me = w.campaign.encounter.combatants[0].id.clone();
    w.campaign.encounter.opportunities.push(dnd_core::tactics::Opportunity { id: 1, by: me, against: goblins[0].clone(), by_name: "ann".into(), against_name: name, at: None });
    assert!(w.opportunities_for("ann").is_empty());
}

#[test]
fn a_ranger_and_a_wizard_have_their_picks_to_make() {
    let w = world();
    let feature = |class: &str, name: &str| w.library.classes[class].features.iter().find(|f| f.name == name).cloned().unwrap();
    assert_eq!(feature("ranger", "Favored Enemy").options, "favored_enemy");
    assert_eq!(feature("ranger", "Natural Explorer").options, "favored_terrain");
    assert!(feature("wizard", "Signature Spells").spell_choice.is_some());
    assert!(feature("wizard", "Spell Mastery").spell_choice.is_some());
    let tagged = |t: &str| w.library.feats.values().filter(|f| f.tags.iter().any(|x| x == t)).count();
    assert_eq!((tagged("favored_enemy"), tagged("favored_terrain")), (14, 7));
}
