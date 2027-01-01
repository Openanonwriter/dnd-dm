//! Class rules the audit found broken: what two classes share, a barbarian's
//! rage, a monk's fists, a warlock's arcanum.

use dnd_core::model::*;
use dnd_core::play::RollMode;
use dnd_core::World;
use std::path::PathBuf;

fn world() -> World {
    World::new(vec![PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content")])
}

fn hero(w: &mut World, id: &str, classes: &[(&str, u32, Option<&str>)]) {
    let mut ch = Character::new(id, id);
    ch.species = "human".into();
    ch.classes = classes.iter().map(|(c, l, s)| ClassLevel { class: c.to_string(), level: *l, subclass: s.map(str::to_string), ..Default::default() }).collect();
    ch.base_abilities = Abilities { str: 16, dex: 14, con: 14, int: 10, wis: 14, cha: 16 };
    ch.hp.current = 40;
    w.campaign.characters.push(ch);
}

fn wear(w: &mut World, id: &str, items: &[&str]) {
    let ch = w.campaign.character_mut(id).unwrap();
    for i in items {
        ch.inventory.push(InventoryItem { item: i.to_string(), qty: 1, equipped: true, ..Default::default() });
    }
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

#[test]
fn two_classes_share_what_the_rules_say_they_share() {
    let mut w = world();
    // subclass spells come at the class's own pace
    hero(&mut w, "lw", &[("cleric", 1, Some("life_domain")), ("wizard", 9, None)]);
    let s = w.sheet("lw").unwrap();
    assert!(s.spells_granted.contains(&"bless".to_string()));
    assert!(!s.spells_granted.contains(&"raise_dead".to_string()) && !s.spells_granted.contains(&"spiritual_weapon".to_string()), "{:?}", s.spells_granted);
    hero(&mut w, "l9", &[("cleric", 9, Some("life_domain"))]);
    assert!(w.sheet("l9").unwrap().spells_granted.contains(&"raise_dead".to_string()));

    // one Fighting Style list for a fighter / paladin: Defense is +1, once
    hero(&mut w, "fp", &[("fighter", 1, None), ("paladin", 2, None)]);
    wear(&mut w, "fp", &["chain_mail"]);
    let plain = w.sheet("fp").unwrap().ac;
    w.campaign.character_mut("fp").unwrap().choices.insert("Fighting Style".into(), vec!["style_defense".into()]);
    let s = w.sheet("fp").unwrap();
    assert_eq!(s.ac, plain + 1);
    let styles: Vec<_> = s.features.iter().filter(|f| f.name == "Fighting Style").collect();
    assert_eq!((styles.len(), styles[0].picks, styles[1].picks), (2, 2, 0), "two picks, in one list");
    w.campaign.character_mut("fp").unwrap().choices.insert("Fighting Style".into(), vec!["style_defense".into(), "style_dueling".into()]);
    let s = w.sheet("fp").unwrap();
    assert_eq!(s.ac, plain + 1);
    assert!(s.warnings.iter().all(|x| !x.contains("Fighting Style")), "{:?}", s.warnings);

    // Channel Divinity: the same uses whichever class came first
    hero(&mut w, "cp", &[("cleric", 6, Some("life_domain")), ("paladin", 3, Some("devotion"))]);
    hero(&mut w, "pc", &[("paladin", 3, Some("devotion")), ("cleric", 6, Some("life_domain"))]);
    for id in ["cp", "pc"] {
        let s = w.sheet(id).unwrap();
        assert_eq!(s.features.iter().find(|f| f.name == "Channel Divinity").and_then(|f| f.uses), Some(2), "{id}");
    }

    // Unarmored Defense isn't gained twice: a barbarian first keeps Constitution
    hero(&mut w, "bm", &[("barbarian", 1, None), ("monk", 1, None)]);
    w.campaign.character_mut("bm").unwrap().base_abilities = Abilities { str: 10, dex: 14, con: 12, int: 10, wis: 18, cha: 10 };
    assert_eq!(w.sheet("bm").unwrap().ac, 10 + 2 + 1, "Constitution, not the monk's Wisdom");

    // Remarkable Athlete: half proficiency (rounded up) on initiative
    hero(&mut w, "ch", &[("fighter", 7, Some("champion"))]);
    assert_eq!(w.sheet("ch").unwrap().initiative, 2 + 2);
}

#[test]
fn rage_follows_its_rules() {
    let mut w = world();
    hero(&mut w, "bar", &[("barbarian", 5, None), ("cleric", 1, None)]);
    w.campaign.character_mut("bar").unwrap().spells.known = vec!["sacred_flame".into()];
    // not raging: no error on the sheet
    assert!(w.sheet("bar").unwrap().warnings.iter().all(|x| !x.contains("raging")), "{:?}", w.sheet("bar").unwrap().warnings);
    wear(&mut w, "bar", &["javelin"]);
    let ogres = fight(&mut w, &["bar"], &["ogre"]);
    let rage = |w: &mut World| w.campaign.character_mut("bar").unwrap().conditions.push("raging".into());
    let raging = |w: &World| w.campaign.character("bar").unwrap().conditions.iter().any(|c| c == "raging");
    let me = w.pc_combatant("bar").unwrap();
    w.campaign.encounter.find_mut(&me).unwrap().concentrating_on = "Bless".into();
    rage(&mut w);
    w.touch();
    // rage damage on the javelin in the hand
    let s = w.sheet("bar").unwrap();
    let jav = s.attacks.iter().position(|a| a.name.contains("Javelin")).unwrap();
    assert!(s.attacks[jav].damage.ends_with("+ 5") && s.attacks[jav].strength_damage == 2, "{:?}", s.attacks[jav].damage);
    // starting a rage ends concentration
    let me = w.pc_combatant("bar").unwrap();
    assert!(w.campaign.encounter.find(&me).unwrap().concentrating_on.is_empty(), "the rage ended it");
    // no spells while raging
    assert!(w.pc_cast("bar", "sacred_flame", 0, &ogres, RollMode::Normal).unwrap_err().contains("raging"));
    // resistance to weapons while raging
    assert_eq!(w.deal_damage("bar", 10, "slashing").0, 5);
    // hurt this round: the rage goes on past the turn's end
    w.next_turn();
    w.next_turn();
    assert!(raging(&w));
    // a round with no attack and no damage: it ends with their turn
    w.next_turn();
    w.next_turn();
    assert!(!raging(&w), "nothing fed it");
    // in heavy armor it gives no resistance
    rage(&mut w);
    wear(&mut w, "bar", &["plate"]);
    assert_eq!(w.deal_damage("bar", 10, "slashing").0, 10);
    // knocked out: it ends
    w.deal_damage("bar", 200, "fire");
    assert!(!raging(&w));
}

#[test]
fn ki_fists_are_magical_and_an_arcanum_needs_no_slot() {
    let mut w = world();
    hero(&mut w, "m5", &[("monk", 5, None)]);
    hero(&mut w, "m6", &[("monk", 6, None)]);
    let fist = |w: &World, id: &str| w.sheet(id).unwrap().attacks.iter().find(|a| a.name == "Unarmed Strike").unwrap().magical;
    assert!(!fist(&w, "m5") && fist(&w, "m6"));

    hero(&mut w, "wl", &[("warlock", 11, None)]);
    let spell = w.library.spells.values().find(|s| s.level == 6 && s.classes.iter().any(|c| c == "warlock")).unwrap().id.clone();
    w.campaign.character_mut("wl").unwrap().choices.insert("Mystic Arcanum".into(), vec![spell.clone()]);
    assert_eq!(w.sheet("wl").unwrap().arcanum, vec![spell.clone()]);
    let r = w.pc_cast("wl", &spell, 0, &[], RollMode::Normal);
    assert!(r.as_ref().is_ok_and(|r| r.text.contains("Mystic Arcanum")), "{r:?}");
    assert!(w.pc_cast("wl", &spell, 0, &[], RollMode::Normal).unwrap_err().contains("long rest"));
    w.rest("wl", true).unwrap();
    assert!(w.pc_cast("wl", &spell, 0, &[], RollMode::Normal).is_ok());
}
