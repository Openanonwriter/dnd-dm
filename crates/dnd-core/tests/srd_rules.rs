//! Rules that were left to the DM: Counterspell, Dispel Magic, Feather
//! Fall, spell scrolls, components and Silence, thrown flasks, ways of
//! moving, fights underwater, breath, food and water, Search, mounts,
//! gazes and shapechangers.

use dnd_core::model::*;
use dnd_core::play::RollMode;
use dnd_core::range::Reach;
use dnd_core::World;
use std::path::PathBuf;

fn world() -> World {
    World::new(vec![PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content")])
}

fn hero(w: &mut World, id: &str, class: &str, level: u32) {
    let mut ch = Character::new(id, id);
    ch.species = "human".into();
    ch.classes = vec![ClassLevel { class: class.to_string(), level, ..Default::default() }];
    ch.base_abilities = Abilities { str: 16, dex: 14, con: 14, int: 16, wis: 14, cha: 10 };
    ch.hp.current = 60;
    ch.inventory.push(InventoryItem { item: "component_pouch".into(), qty: 1, ..Default::default() });
    w.campaign.characters.push(ch);
}

fn carry(w: &mut World, id: &str, item: &str, qty: u32, equipped: bool) {
    w.campaign.character_mut(id).unwrap().inventory.push(InventoryItem { item: item.into(), qty, equipped, ..Default::default() });
}

fn spells(w: &mut World, id: &str, list: &[&str]) {
    let ch = w.campaign.character_mut(id).unwrap();
    ch.spells.known = list.iter().map(|s| s.to_string()).collect();
    ch.spells.prepared = ch.spells.known.clone();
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
    w.campaign.encounter.round = 1;
    w.campaign.encounter.turn = 0;
    out
}

fn again(w: &mut World) {
    for c in &mut w.campaign.encounter.combatants {
        c.action_used = false;
        c.bonus_used = false;
        c.reaction_used = false;
        c.cast_bonus = false;
        c.cast_other = false;
        c.attacks_made = 0;
        if !matches!(c.kind, CombatantKind::Pc { .. }) {
            c.hp_max = c.hp_max.max(500);
            c.hp = c.hp_max;
            c.uses.clear();
        }
    }
}

fn slots_used(w: &World, id: &str, level: usize) -> u32 {
    w.campaign.character(id).unwrap().spells.slots_used.get(level - 1).copied().unwrap_or(0)
}

fn has_effect(w: &World, combatant: &str, spell: &str) -> bool {
    w.effects_on(combatant).iter().any(|e| e.spell == spell)
}

#[test]
fn a_spell_waits_to_be_countered() {
    let mut w = world();
    hero(&mut w, "wiz", "wizard", 9);
    spells(&mut w, "wiz", &["counterspell", "fireball"]);
    let foes = fight(&mut w, &["wiz"], &["mage"]);
    let (me, mage) = (w.pc_combatant("wiz").unwrap(), foes[0].clone());
    // the mage's fireball is held for the wizard's answer
    let hp = w.campaign.character("wiz").unwrap().hp.current;
    let r = w.creature_cast(&mage, "fireball", 3, &[me.clone()], None, RollMode::Normal, 14, 6).unwrap();
    assert!(r.text.contains("begins to cast"), "{}", r.text);
    let offer = w.counter_offer("wiz").expect("an offer");
    assert_eq!(offer.spell, "Fireball");
    assert!(offer.slots.contains(&3) && !offer.slots.contains(&2));
    let r = w.pc_counterspell("wiz", 3).unwrap();
    assert!(r.text.contains("the spell fails"), "{}", r.text);
    assert!(w.held_cast.is_none());
    assert_eq!(w.campaign.character("wiz").unwrap().hp.current, hp, "nothing landed");
    assert_eq!(slots_used(&w, "wiz", 3), 1);
    assert!(w.campaign.encounter.find(&me).unwrap().reaction_used);
    assert!(w.creature_slots(&mage).iter().any(|(l, left, all)| *l == 3 && left + 1 == *all), "the mage's slot is spent all the same");

    // the wizard's own fireball, countered by the mage: slot and action gone
    again(&mut w);
    let r = w.pc_cast("wiz", "fireball", 3, &[mage.clone()], RollMode::Normal).unwrap();
    assert!(r.text.contains("begins to cast"), "{}", r.text);
    assert_eq!(slots_used(&w, "wiz", 3), 1, "nothing spent while it waits");
    let hp = w.campaign.encounter.find(&mage).unwrap().hp;
    let r = w.creature_counterspell(&mage, 3).unwrap();
    assert!(r.text.contains("the spell fails"), "{}", r.text);
    assert_eq!(slots_used(&w, "wiz", 3), 2);
    assert_eq!(w.campaign.encounter.find(&mage).unwrap().hp, hp);
    assert!(w.campaign.encounter.find(&me).unwrap().action_used);

    // let go, it lands
    again(&mut w);
    w.pc_cast("wiz", "fireball", 3, &[mage.clone()], RollMode::Normal).unwrap();
    w.pass_cast(&mage);
    assert!(w.held_cast.is_none());
    assert!(w.campaign.encounter.find(&mage).unwrap().hp < 500, "the fireball went off");
    assert_eq!(slots_used(&w, "wiz", 3), 3);

    // a higher slot than the counter: an ability check, which may fail
    again(&mut w);
    let mut failed = false;
    for _ in 0..40 {
        again(&mut w);
        w.campaign.character_mut("wiz").unwrap().spells.slots_used.clear();
        w.creature_cast(&mage, "cone_of_cold", 5, &[me.clone()], None, RollMode::Normal, 14, 6).unwrap();
        let r = w.pc_counterspell("wiz", 3).unwrap();
        assert!(r.text.contains("DC 15"), "{}", r.text);
        assert!(w.held_cast.is_none(), "the only one who could has answered");
        failed |= r.text.contains("goes on");
        w.campaign.character_mut("wiz").unwrap().hp.current = 60;
        w.sync_combatant_from_pc("wiz");
    }
    assert!(failed, "a +3 check against DC 15 fails sometimes");
    // the turn moving on lets a waiting spell through
    again(&mut w);
    w.creature_cast(&mage, "fireball", 3, &[me.clone()], None, RollMode::Normal, 14, 6).unwrap();
    assert!(w.held_cast.is_some());
    w.next_turn();
    assert!(w.held_cast.is_none());
}

#[test]
fn dispel_magic_ends_spells_and_feather_fall_stops_a_fall() {
    let mut w = world();
    hero(&mut w, "wiz", "wizard", 9);
    spells(&mut w, "wiz", &["dispel_magic", "feather_fall"]);
    let foes = fight(&mut w, &["wiz"], &["ogre"]);
    let me = w.pc_combatant("wiz").unwrap();
    w.put_effect(&foes[0], SpellOn { spell: "bless".into(), name: "Bless".into(), ..Default::default() });
    w.put_effect(&foes[0], SpellOn { spell: "item:oil_flask".into(), name: "Oil".into(), ..Default::default() });
    let r = w.pc_cast("wiz", "dispel_magic", 3, &[foes[0].clone()], RollMode::Normal).unwrap();
    assert!(r.text.contains("Bless on") && r.text.contains("ends"), "{}", r.text);
    assert!(!has_effect(&w, &foes[0], "bless"));
    assert!(has_effect(&w, &foes[0], "item:oil_flask"), "only spells are dispelled");

    again(&mut w);
    let r = w.pc_cast("wiz", "feather_fall", 1, &[me.clone()], RollMode::Normal).unwrap();
    assert!(r.text.contains("land on their feet"), "{}", r.text);
    let hp = w.campaign.encounter.find(&me).unwrap().hp;
    let line = w.fall(&me, 80).unwrap();
    assert!(line.contains("Feather Fall"), "{line}");
    assert_eq!(w.campaign.encounter.find(&me).unwrap().hp, hp);
    // the next fall hurts
    let line = w.fall(&me, 30).unwrap();
    assert!(line.contains("3d6"), "{line}");
}

#[test]
fn a_scroll_is_read_once_by_one_whose_class_has_the_spell() {
    let mut w = world();
    hero(&mut w, "wiz", "wizard", 1);
    hero(&mut w, "fig", "fighter", 5);
    let foes = fight(&mut w, &["wiz", "fig"], &["ogre"]);
    let scroll = |w: &mut World, id: &str| w.campaign.character_mut(id).unwrap().inventory.push(InventoryItem { item: "spell_scroll_3rd".into(), name: "Scroll of Fireball".into(), qty: 1, ..Default::default() });
    scroll(&mut w, "fig");
    w.campaign.encounter.turn = 1;
    let e = w.pc_item_cast("fig", "spell_scroll_3rd", "fireball", 0, &foes, None, RollMode::Normal).unwrap_err();
    assert!(e.contains("unintelligible"), "{e}");
    w.campaign.encounter.turn = 0;
    // on the sheet as something the item casts
    scroll(&mut w, "wiz");
    let s = w.sheet("wiz").unwrap();
    assert!(s.inventory.iter().any(|l| l.casts.iter().any(|c| c.spell == "fireball" && c.dc == 15)), "the scroll's spell and its DC");
    // a 3rd-level spell for a 1st-level wizard: a check, DC 13
    let (mut cast, mut faded) = (false, false);
    for _ in 0..60 {
        again(&mut w);
        if !w.campaign.character("wiz").unwrap().inventory.iter().any(|i| i.item == "spell_scroll_3rd" && i.qty > 0) {
            scroll(&mut w, "wiz");
        }
        let r = w.pc_item_cast("wiz", "spell_scroll_3rd", "fireball", 0, &foes, None, RollMode::Normal).unwrap();
        cast |= r.text.contains("casts Fireball");
        faded |= r.text.contains("fades from the scroll");
        assert!(!w.campaign.character("wiz").unwrap().inventory.iter().any(|i| i.item == "spell_scroll_3rd" && i.qty > 0), "read, it is gone: {}", r.text);
        assert_eq!(slots_used(&w, "wiz", 1), 0);
    }
    assert!(cast && faded, "DC 13 with +3: both happen");
}

#[test]
fn a_spell_needs_its_components() {
    let mut w = world();
    hero(&mut w, "cle", "cleric", 5);
    hero(&mut w, "wiz", "wizard", 5);
    spells(&mut w, "cle", &["cure_wounds", "bless", "silence"]);
    spells(&mut w, "wiz", &["sleep", "magic_missile", "thunderwave"]);
    w.campaign.character_mut("wiz").unwrap().inventory.clear();
    carry(&mut w, "cle", "mace", 1, true);
    carry(&mut w, "cle", "shield", 1, true);
    let foes = fight(&mut w, &["cle", "wiz"], &["ogre"]);
    let (cle, wiz) = (w.pc_combatant("cle").unwrap(), w.pc_combatant("wiz").unwrap());
    assert!(w.campaign.settings.spell_components, "on unless the table turns it off");
    // both hands full: no gestures
    let e = w.pc_cast("cle", "cure_wounds", 1, &[cle.clone()], RollMode::Normal).unwrap_err();
    assert!(e.contains("both hands are full"), "{e}");
    // a holy symbol on the shield does for a spell with a material component
    assert!(w.pc_cast("cle", "bless", 1, &[cle.clone()], RollMode::Normal).unwrap_err().contains("both hands"));
    carry(&mut w, "cle", "holy_symbol", 1, false);
    w.pc_cast("cle", "bless", 1, &[cle.clone()], RollMode::Normal).unwrap();
    // no pouch, no focus: no material component
    w.campaign.encounter.turn = 1;
    let e = w.pc_cast("wiz", "sleep", 1, &foes, RollMode::Normal).unwrap_err();
    assert!(e.contains("component pouch"), "{e}");
    w.pc_cast("wiz", "magic_missile", 1, &foes, RollMode::Normal).unwrap();
    // the rule off: only Silence still matters
    w.campaign.settings.spell_components = false;
    again(&mut w);
    w.pc_cast("wiz", "sleep", 1, &foes, RollMode::Normal).unwrap();
    again(&mut w);
    w.mark_silenced(&wiz, true);
    let e = w.pc_cast("wiz", "magic_missile", 1, &foes, RollMode::Normal).unwrap_err();
    assert!(e.contains("verbal"), "{e}");
    // no thunder gets in either
    let c = w.campaign.encounter.find(&wiz).unwrap().clone();
    assert!(w.defenses(&c, "thunder", true).immune);
    assert!(!w.defenses(&c, "fire", true).immune);
}

#[test]
fn flasks_are_thrown() {
    let mut w = world();
    hero(&mut w, "fig", "fighter", 5);
    for i in dnd_core::wilds::THROWN {
        carry(&mut w, "fig", i, 200, false);
    }
    let foes = fight(&mut w, &["fig"], &["ogre", "zombie"]);
    let (ogre, zombie) = (foes[0].clone(), foes[1].clone());
    let throw = |w: &mut World, item: &str, at: &str| -> String {
        for _ in 0..200 {
            again(w);
            let r = w.pc_throw("fig", item, at, RollMode::Advantage).unwrap();
            if r.hit == Some(true) {
                return r.text;
            }
        }
        panic!("never hit with {item}");
    };
    let t = throw(&mut w, "acid_vial", &ogre);
    assert!(t.contains("acid"), "{t}");
    assert!(w.campaign.encounter.find(&ogre).unwrap().hp < 500);
    assert!(w.campaign.character("fig").unwrap().inventory.iter().any(|i| i.item == "acid_vial" && i.qty < 200), "used up");
    // an action each
    again(&mut w);
    w.pc_throw("fig", "acid_vial", &ogre, RollMode::Normal).unwrap();
    assert!(w.pc_throw("fig", "acid_vial", &ogre, RollMode::Normal).is_err());
    // holy water: only fiends and undead
    let t = throw(&mut w, "holy_water", &zombie);
    assert!(t.contains("radiant"), "{t}");
    let t = throw(&mut w, "holy_water", &ogre);
    assert!(t.contains("only gets wet"), "{t}");
    // oil, then fire: 5 more
    throw(&mut w, "oil_flask", &ogre);
    assert!(has_effect(&w, &ogre, dnd_core::wilds::OIL));
    let (lost, _) = w.deal_damage(&ogre, 4, "fire");
    assert_eq!(lost, 9);
    let (lost, _) = w.deal_damage(&ogre, 4, "fire");
    assert_eq!(lost, 4, "it burns once");
    // alchemist's fire: at the start of each of its turns, until put out
    throw(&mut w, "alchemists_fire", &ogre);
    assert!(has_effect(&w, &ogre, dnd_core::wilds::FIRE));
    let hp = w.campaign.encounter.find(&ogre).unwrap().hp;
    w.next_turn();
    assert!(w.campaign.encounter.find(&ogre).unwrap().hp < hp, "it burns as its turn starts");
    for _ in 0..60 {
        again(&mut w);
        if w.douse(&ogre).unwrap().hit == Some(true) {
            break;
        }
    }
    assert!(!has_effect(&w, &ogre, dnd_core::wilds::FIRE));
}

#[test]
fn climbing_swimming_and_fighting_underwater() {
    let mut w = world();
    hero(&mut w, "fig", "fighter", 5);
    let foes = fight(&mut w, &["fig"], &["ogre", "giant_eagle"]);
    let me = w.pc_combatant("fig").unwrap();
    assert_eq!(dnd_core::wilds::jumps(&w.sheet("fig").unwrap()), (17, 6));
    assert!(!w.slow_mode_of(&me));
    w.set_move_mode(&me, "climb").unwrap();
    assert!(w.slow_mode_of(&me), "no climbing speed: each foot costs one more");
    w.set_move_mode(&me, "squeeze").unwrap();
    let melee = Reach { melee: 5, ..Default::default() };
    assert!(w.engage(&me, &foes[0], &melee, "Longsword", true, RollMode::Normal).unwrap().1.contains("squeezing"));
    assert!(w.set_move_mode(&me, "fly").unwrap_err().contains("no flying speed"));
    w.set_move_mode(&foes[1], "fly").unwrap();
    assert_eq!(w.speed_of(&foes[1]), 80);
    w.set_move_mode(&me, "walk").unwrap();
    // underwater
    w.campaign.encounter.underwater = true;
    assert!(w.engage(&me, &foes[0], &melee, "Longsword", true, RollMode::Normal).unwrap().1.contains("underwater"));
    assert!(!w.engage(&me, &foes[0], &melee, "Shortsword", true, RollMode::Normal).unwrap().1.contains("underwater"));
    let bow = Reach { normal: 150, long: 600, ..Default::default() };
    assert!(w.engage(&me, &foes[0], &bow, "Longbow", true, RollMode::Normal).unwrap().1.contains("underwater"));
    assert!(!w.engage(&me, &foes[0], &bow, "Light Crossbow", true, RollMode::Normal).unwrap().1.contains("underwater"));
    let c = w.campaign.encounter.find(&foes[0]).unwrap().clone();
    assert!(w.defenses(&c, "fire", false).resists);
}

#[test]
fn air_food_and_water_run_out() {
    let mut w = world();
    hero(&mut w, "fig", "fighter", 5);
    fight(&mut w, &["fig"], &["ogre"]);
    let me = w.pc_combatant("fig").unwrap();
    let line = w.hold_breath(&me).unwrap();
    assert!(line.contains("30 rounds"), "{line}");
    let line = w.start_choking(&me).unwrap();
    assert!(line.contains("2 rounds"), "{line}");
    let mut turns = 0;
    while w.campaign.encounter.find(&me).unwrap().hp > 0 && turns < 12 {
        w.next_turn();
        turns += 1;
    }
    assert_eq!(w.campaign.encounter.find(&me).unwrap().hp, 0, "out of air after their Constitution modifier in rounds");
    assert!(turns >= 4, "two rounds of grace, then down at the start of the next: {turns}");
    w.breathe(&me).unwrap();
    assert!(!w.campaign.encounter.find(&me).unwrap().conditions.iter().any(|c| c == dnd_core::wilds::CHOKING));

    // thirst: a level of exhaustion, two for one already tired
    w.day_of_fare("fig", "full", "none").unwrap();
    assert_eq!(w.campaign.character("fig").unwrap().exhaustion, 1);
    w.day_of_fare("fig", "full", "none").unwrap();
    assert_eq!(w.campaign.character("fig").unwrap().exhaustion, 3);
    // hunger: 3 + Constitution modifier days, then a level a day
    w.campaign.character_mut("fig").unwrap().exhaustion = 0;
    for _ in 0..5 {
        w.day_of_fare("fig", "none", "full").unwrap();
    }
    assert_eq!(w.campaign.character("fig").unwrap().exhaustion, 0);
    w.day_of_fare("fig", "none", "full").unwrap();
    assert_eq!(w.campaign.character("fig").unwrap().exhaustion, 1);
    w.day_of_fare("fig", "full", "full").unwrap();
    assert_eq!(w.campaign.character("fig").unwrap().unfed, 0);
}

#[test]
fn searching_finds_the_hidden() {
    let mut w = world();
    hero(&mut w, "fig", "fighter", 5);
    let foes = fight(&mut w, &["fig"], &["goblin"]);
    let me = w.pc_combatant("fig").unwrap();
    let g = w.campaign.encounter.find_mut(&foes[0]).unwrap();
    g.hidden_from = vec![me.clone()];
    g.stealth = 8;
    let mut found = false;
    for _ in 0..40 {
        again(&mut w);
        let r = w.pc_search("fig").unwrap();
        assert!(w.campaign.encounter.find(&me).unwrap().action_used, "the Search action");
        if r.text.contains("finds Goblin") {
            found = true;
            break;
        }
    }
    assert!(found);
    assert!(w.campaign.encounter.find(&foes[0]).unwrap().hidden_from.is_empty());
}

#[test]
fn a_rider_moves_at_their_mounts_speed() {
    let mut w = world();
    hero(&mut w, "fig", "fighter", 5);
    let foes = fight(&mut w, &["fig"], &["warhorse", "goblin"]);
    let (me, horse) = (w.pc_combatant("fig").unwrap(), foes[0].clone());
    assert!(w.mount(&me, &foes[1]).unwrap_err().contains("too small"));
    w.mount(&me, &horse).unwrap();
    let c = w.campaign.encounter.find(&me).unwrap();
    assert_eq!(c.riding, horse);
    assert_eq!(c.moved, 15, "half their speed to get on");
    assert_eq!(w.mount_budget(&horse), 60);
    w.mount_acts(&me, "dash").unwrap();
    assert_eq!(w.mount_budget(&horse), 120);
    assert!(w.mount_acts(&me, "dodge").is_err(), "one action a turn");
    // the horse goes down: the rider lands on their feet with a reaction, prone without
    w.add_condition(&horse, "prone");
    let c = w.campaign.encounter.find(&me).unwrap();
    assert!(c.riding.is_empty() && c.reaction_used && !c.conditions.iter().any(|x| x == "prone"));
    w.mark_prone(&horse, false);
    again(&mut w);
    w.campaign.encounter.find_mut(&me).unwrap().moved = 0;
    w.mount(&me, &horse).unwrap();
    w.campaign.encounter.find_mut(&me).unwrap().reaction_used = true;
    w.add_condition(&horse, "prone");
    let c = w.campaign.encounter.find(&me).unwrap();
    assert!(c.riding.is_empty() && c.conditions.iter().any(|x| x == "prone"));
}

#[test]
fn a_gaze_can_be_looked_away_from_and_a_shapechanger_keeps_to_its_form() {
    let mut w = world();
    hero(&mut w, "fig", "fighter", 5);
    let foes = fight(&mut w, &["fig"], &["basilisk", "werewolf"]);
    let me = w.pc_combatant("fig").unwrap();
    // the fighter's turn comes round: the basilisk's gaze asks for a save
    w.next_turn();
    w.next_turn();
    w.next_turn();
    assert_eq!(w.campaign.encounter.current().unwrap().id, me);
    assert!(w.campaign.asks.iter().any(|a| a.effect.as_ref().is_some_and(|e| e.source.contains("Petrifying Gaze"))), "a save is asked: {:?}", w.campaign.asks.len());
    w.campaign.asks.clear();
    w.set_averting(&me, true).unwrap();
    w.next_turn();
    w.next_turn();
    w.next_turn();
    assert!(w.campaign.asks.is_empty(), "eyes averted: no save");
    let melee = Reach { melee: 5, ..Default::default() };
    assert!(w.engage(&me, &foes[0], &melee, "Longsword", true, RollMode::Normal).unwrap().1.contains("eyes averted"));

    // the werewolf as a man has no bite
    let cr = w.library.creatures.get("werewolf").unwrap().clone();
    let forms = dnd_core::wilds::forms_of(&cr);
    assert!(forms.contains(&"humanoid".to_string()) && forms.contains(&"wolf".to_string()), "{forms:?}");
    let bite = cr.actions.iter().position(|a| a.name.starts_with("Bite")).unwrap();
    w.set_form(&foes[1], "humanoid").unwrap();
    let e = w.creature_attack(&foes[1], bite, &me, RollMode::Normal).unwrap_err();
    assert!(e.contains("humanoid form"), "{e}");
    w.set_form(&foes[1], "wolf").unwrap();
    w.creature_attack(&foes[1], bite, &me, RollMode::Normal).unwrap();
}

#[test]
fn a_ridden_mount_has_no_turn_of_its_own_unless_it_acts_alone() {
    let mut w = world();
    hero(&mut w, "fig", "fighter", 5);
    let foes = fight(&mut w, &["fig"], &["warhorse", "goblin"]);
    let (me, horse, goblin) = (w.pc_combatant("fig").unwrap(), foes[0].clone(), foes[1].clone());
    w.mount(&me, &horse).unwrap();
    w.next_turn();
    assert_eq!(w.campaign.encounter.current().unwrap().id, goblin, "the horse's turn is its rider's");
    // an independent mount keeps its turn, and isn't steered
    w.set_own_mind(&horse, true).unwrap();
    w.next_turn();
    assert_eq!(w.campaign.encounter.current().unwrap().id, me);
    assert!(w.mount_acts(&me, "dash").unwrap_err().contains("on its own"));
    w.next_turn();
    assert_eq!(w.campaign.encounter.current().unwrap().id, horse);
}

#[test]
fn a_form_has_its_own_armor_and_speed_and_a_flier_knocked_prone_falls() {
    assert_eq!(dnd_core::wilds::form_ac("10 in humanoid form, 11 (natural armor) in bear and hybrid form", "hybrid"), Some(11));
    assert_eq!(dnd_core::wilds::form_ac("10 in humanoid form, 11 (natural armor) in bear and hybrid form", "humanoid"), Some(10));
    assert_eq!(dnd_core::wilds::form_speeds("40 ft., climb 30 ft. in bear or hybrid form", "bear"), vec![("walk".to_string(), 40), ("climb".to_string(), 30)]);
    assert!(dnd_core::wilds::form_speeds("40 ft. in wolf form", "humanoid").is_empty());
    let mut w = world();
    let foes = fight(&mut w, &[], &["werewolf", "giant_eagle"]);
    let (wolf, eagle) = (foes[0].clone(), foes[1].clone());
    assert_eq!((w.campaign.encounter.find(&wolf).unwrap().ac, w.speed_of(&wolf)), (11, 30));
    let line = w.set_form(&wolf, "wolf").unwrap();
    assert!(line.contains("AC 12"), "{line}");
    assert_eq!((w.campaign.encounter.find(&wolf).unwrap().ac, w.speed_of(&wolf)), (12, 40));
    w.set_form(&wolf, "humanoid").unwrap();
    assert_eq!((w.campaign.encounter.find(&wolf).unwrap().ac, w.speed_of(&wolf)), (11, 30));
    // knocked prone in the air
    w.set_move_mode(&eagle, "fly").unwrap();
    w.add_condition(&eagle, "prone");
    assert!(w.campaign.encounter.find(&eagle).unwrap().move_mode.is_empty(), "it is no longer flying");
    assert!(w.campaign.log.iter().any(|l| l.text.contains("knocked prone in the air")));
}

#[test]
fn dispel_magic_goes_by_the_slot_and_ends_an_area() {
    let mut w = world();
    hero(&mut w, "wiz", "wizard", 9);
    hero(&mut w, "cle", "cleric", 9);
    spells(&mut w, "wiz", &["dispel_magic", "counterspell"]);
    spells(&mut w, "cle", &["bless"]);
    let foes = fight(&mut w, &["cle", "wiz"], &["mage"]);
    let cle = w.pc_combatant("cle").unwrap();
    // a spell on someone remembers the slot it was cast with
    // (out of the fight, so the mage has no Counterspell to answer with)
    w.campaign.encounter.active = false;
    w.pc_cast("cle", "bless", 3, &[cle.clone()], RollMode::Normal).unwrap();
    w.campaign.encounter.active = true;
    assert_eq!(w.effects_on(&cle).iter().find(|e| e.spell == "bless").map(|e| e.level), Some(3));
    // a cloud on the map, cast with a 1st-level slot: a 3rd-level slot ends it
    w.campaign.encounter.turn = 1;
    w.campaign.map.lasting.push(dnd_core::spellfx::Lasting { id: 7, spell: "fog_cloud".into(), name: "Fog Cloud".into(), by: foes[0].clone(), slot: 1, ..Default::default() });
    assert_eq!(w.tactics_for("wiz").dispel.first(), Some(&3));
    let r = w.pc_dispel_area("wiz", 7, 3).unwrap();
    assert!(r.text.contains("it ends"), "{}", r.text);
    assert!(w.campaign.map.lasting.is_empty());
    assert_eq!(slots_used(&w, "wiz", 3), 1);
    assert!(w.pc_dispel_area("wiz", 7, 3).is_err(), "it has ended, and the action is spent");
    // one cast with a 9th-level slot takes the check
    again(&mut w);
    w.campaign.map.lasting.push(dnd_core::spellfx::Lasting { id: 8, spell: "fog_cloud".into(), name: "Fog Cloud".into(), by: foes[0].clone(), slot: 9, ..Default::default() });
    let r = w.pc_dispel_area("wiz", 8, 3).unwrap();
    assert!(r.text.contains("DC 19"), "{}", r.text);
    assert_eq!(w.campaign.map.lasting.is_empty(), r.hit == Some(true));

    // Counterspell: the card names the spell unless the table says otherwise
    again(&mut w);
    let wiz = w.pc_combatant("wiz").unwrap();
    w.creature_cast(&foes[0], "fireball", 3, &[wiz], None, RollMode::Normal, 14, 6).unwrap();
    assert_eq!(w.counter_offer("wiz").unwrap().spell, "Fireball");
    w.campaign.settings.counter_names_spell = false;
    assert_eq!(w.counter_offer("wiz").unwrap().spell, "a spell");
    w.pc_pass_cast("wiz");

    // Use an Object: the action
    again(&mut w);
    w.pc_use_object("wiz").unwrap();
    assert!(w.pc_use_object("wiz").is_err());
}

#[test]
fn a_medusa_petrifies_at_once_and_a_ranger_strides_through_magic_plants() {
    let mut w = world();
    hero(&mut w, "ran", "ranger", 8);
    let foes = fight(&mut w, &["ran"], &["medusa", "basilisk"]);
    let me = w.pc_combatant("ran").unwrap();
    w.next_turn();
    w.next_turn();
    w.next_turn();
    assert_eq!(w.campaign.encounter.current().unwrap().id, me);
    let gaze = |w: &World, who: &str| w.campaign.asks.iter().filter_map(|a| a.effect.clone()).find(|e| e.spell_on.as_ref().is_some_and(|h| h.by == who)).expect("a gaze to save against");
    let (medusa, basilisk) = (gaze(&w, &foes[0]), gaze(&w, &foes[1]));
    assert!(medusa.by5 && !basilisk.by5, "only the medusa's says 'by 5 or more'");
    w.campaign.asks.clear();
    // missed by 4: restrained; by 5: stone
    let line = w.save_lands(&me, &dnd_core::asks::AskEffect { missed_by: 4, ..medusa.clone() }, false, "fails");
    assert!(!line.contains("petrified"), "{line}");
    let stone = |w: &World| w.campaign.character("ran").unwrap().conditions.iter().any(|c| c == "petrified");
    assert!(!stone(&w));
    let line = w.save_lands(&me, &dnd_core::asks::AskEffect { missed_by: 5, ..medusa }, false, "fails");
    assert!(line.contains("failed by 5 or more") && stone(&w), "{line}");

    // Land's Stride: advantage against plants made by magic; squeezing: disadvantage on Dexterity saves
    let call = |roll: &'static str, text: &'static str| dnd_core::odds::Call { roll, known: true, magic: true, text, ..Default::default() };
    hero(&mut w, "fig", "fighter", 8);
    let c = w.combatant_from_character("fig").unwrap();
    let fig = c.id.clone();
    w.campaign.encounter.combatants.push(c);
    w.mark_prone(&me, false);
    w.campaign.character_mut("ran").unwrap().conditions.clear();
    w.campaign.character_mut("ran").unwrap().spell_effects.clear();
    w.campaign.encounter.find_mut(&me).unwrap().conditions.clear();
    let weeds = "Grasping weeds and vines sprout from the ground";
    assert_eq!(w.combatant_odds(&me, &call("save:str", weeds)).mode, RollMode::Advantage);
    assert_eq!(w.combatant_odds(&fig, &call("save:str", weeds)).mode, RollMode::Normal);
    assert_eq!(w.combatant_odds(&me, &call("save:str", "A wave of thunderous force")).mode, RollMode::Normal);
    w.set_move_mode(&fig, "squeeze").unwrap();
    assert_eq!(w.combatant_odds(&fig, &call("save:dex", "")).mode, RollMode::Disadvantage);
}
