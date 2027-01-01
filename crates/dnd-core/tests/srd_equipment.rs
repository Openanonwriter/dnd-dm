//! Equipment rules the audit found broken: attunement, what stacks, armor
//! and Stealth, the net, magic ammunition, and what items say they cast.

use dnd_core::model::*;
use dnd_core::World;
use std::path::PathBuf;

fn world() -> World {
    let mut w = World::new(vec![PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content")]);
    let mut ch = Character::new("ann", "Ann");
    ch.species = "human".into();
    ch.classes = vec![ClassLevel { class: "fighter".into(), level: 5, ..Default::default() }];
    ch.base_abilities = Abilities { str: 16, dex: 14, con: 14, int: 10, wis: 10, cha: 10 };
    ch.hp.current = 40;
    w.campaign.characters.push(ch);
    w
}

fn give(w: &mut World, item: &str, base: &str, attuned: bool) {
    w.campaign.character_mut("ann").unwrap().inventory.push(InventoryItem { item: item.into(), base: base.into(), qty: 1, equipped: true, attuned, ..Default::default() });
}

fn clear(w: &mut World) {
    w.campaign.character_mut("ann").unwrap().inventory.clear();
}

fn attack(w: &World, name: &str) -> dnd_core::sheet::AttackLine {
    w.sheet("ann").unwrap().attacks.iter().find(|a| a.name.contains(name)).cloned().unwrap_or_else(|| panic!("no {name}"))
}

#[test]
fn attunement_and_what_stacks() {
    let mut w = world();
    // a Holy Avenger is a plain longsword until attuned
    give(&mut w, "longsword", "", false);
    let plain = attack(&w, "Longsword").bonus;
    clear(&mut w);
    give(&mut w, "holy_avenger", "longsword", false);
    assert_eq!(attack(&w, "Holy Avenger").bonus, plain);
    w.campaign.character_mut("ann").unwrap().inventory[0].attuned = true;
    assert_eq!(attack(&w, "Holy Avenger").bonus, plain + 3);

    // one shield at a time; three Rings of Protection are +1
    clear(&mut w);
    give(&mut w, "chain_mail", "", false);
    assert_eq!(w.sheet("ann").unwrap().ac, 16);
    give(&mut w, "shield", "", false);
    give(&mut w, "shield", "", false);
    assert_eq!(w.sheet("ann").unwrap().ac, 18);
    for _ in 0..3 {
        give(&mut w, "ring_of_protection", "", true);
    }
    let s = w.sheet("ann").unwrap();
    assert_eq!(s.ac, 19);
    assert!(s.warnings.iter().any(|x| x.contains("Ring of Protection")), "{:?}", s.warnings);
}

#[test]
fn armor_and_stealth() {
    let mut w = world();
    let stealthy = |w: &World| !w.sheet("ann").unwrap().edges.iter().any(|e| e.target == "skill.stealth" && !e.advantage);
    assert!(stealthy(&w));
    give(&mut w, "chain_mail", "", false);
    assert!(!stealthy(&w), "chain mail: disadvantage on Stealth");
    // mithral: no disadvantage, no Strength requirement
    clear(&mut w);
    w.campaign.character_mut("ann").unwrap().base_abilities.str = 8;
    give(&mut w, "plate", "", false);
    let slow = w.sheet("ann").unwrap().speed;
    clear(&mut w);
    give(&mut w, "mithral_armor", "plate", false);
    let s = w.sheet("ann").unwrap();
    assert!(stealthy(&w) && s.ac == 18 && s.speed == slow + 10, "ac {} speed {} (plate {slow})", s.ac, s.speed);
    // the variant: the armor table's Strength column is ignored
    clear(&mut w);
    give(&mut w, "plate", "", false);
    w.campaign.settings.variant_encumbrance = true;
    assert!(w.sheet("ann").unwrap().speed >= slow, "no armor penalty on top of the variant's own");
    let s = w.sheet("ann").unwrap();
    assert!(!s.notes.get("speed").is_some_and(|n| n.iter().any(|x| x.contains("armor Strength"))), "{:?}", s.notes.get("speed"));
}

#[test]
fn the_net_and_magic_ammunition() {
    let mut w = world();
    give(&mut w, "net", "", false);
    let net = attack(&w, "Net");
    // Dexterity (+2) and proficiency (+3); no damage
    assert_eq!((net.bonus, net.damage.as_str()), (5, "0"));
    let c = w.combatant_from_character("ann").unwrap();
    w.campaign.encounter.combatants.push(c);
    let goblin = w.combatant_from_creature("goblin", None).unwrap();
    let gid = goblin.id.clone();
    w.campaign.encounter.combatants.push(goblin);
    for c in &mut w.campaign.encounter.combatants {
        c.visible = true;
    }
    let at = w.sheet("ann").unwrap().attacks.iter().position(|a| a.name.contains("Net")).unwrap();
    let r = w.with_dice(&[19], |w| w.pc_attack("ann", at, &gid, dnd_core::play::RollMode::Normal)).unwrap().unwrap();
    assert!(w.campaign.encounter.find(&gid).unwrap().conditions.iter().any(|c| c == "restrained"), "{}", r.text);

    // +1 arrows in hand: +1 to hit and damage, magical, and they are shot first
    clear(&mut w);
    give(&mut w, "longbow", "", false);
    give(&mut w, "arrows_20", "", false);
    let bow = attack(&w, "Longbow");
    give(&mut w, "ammunition_plus_1", "arrows_20", false);
    let magic = attack(&w, "Longbow");
    assert_eq!(magic.bonus, bow.bonus + 1);
    assert!(magic.magical && !bow.magical && magic.damage.ends_with("+ 3"), "{}", magic.damage);
    let at = w.sheet("ann").unwrap().attacks.iter().position(|a| a.name.contains("Longbow")).unwrap();
    w.pc_attack("ann", at, &gid, dnd_core::play::RollMode::Normal).unwrap();
    assert!(!w.campaign.character("ann").unwrap().inventory.iter().any(|i| i.item == "ammunition_plus_1"), "the magic arrow is gone");
    assert_eq!(attack(&w, "Longbow").bonus, bow.bonus);
}

#[test]
fn items_cast_what_their_words_say() {
    let w = world();
    let lib = &w.library;
    let reads = |id: &str| dnd_core::item_magic::understood(lib, lib.items.get(id).unwrap()).join(" | ");
    let ball = reads("crystal_ball");
    assert!(ball.contains("Scrying") && !ball.contains("Detect Thoughts") && !ball.contains("Suggestion"), "{ball}");
    assert!(reads("crystal_ball_of_mind_reading").contains("Detect Thoughts"));
    let orb = reads("orb_of_dragonkind");
    assert!(orb.contains("Cure Wounds") && !orb.contains("Disintegrate") && !orb.contains("Magic Weapon") && !orb.contains("Suggestion"), "{orb}");
    assert!(!reads("staff_of_the_python").contains("uses it up"));
    for (id, max) in [("staff_of_charming", 10), ("ring_of_three_wishes", 3), ("luck_blade", 3), ("nine_lives_stealer", 9)] {
        assert_eq!(dnd_core::item_use::charges_of(lib, lib.items.get(id).unwrap()).map(|c| c.max), Some(max), "{id}");
    }
    // a starting bow comes with arrows to shoot
    for class in ["fighter", "ranger", "rogue"] {
        let c = lib.classes.get(class).unwrap();
        assert!(c.starting_equipment.iter().any(|l| l.contains("arrows_20")), "{class}");
    }
    {
        let lines = dnd_core::builder::gear_lines(lib.classes.get("ranger").unwrap(), None);
        let (inv, _) = dnd_core::builder::starting_gear(&lines, &[], &dnd_core::builder::item_names(lib));
        assert!(inv.iter().any(|i| i.item == "arrows_20"), "{inv:?}");
    }
}
