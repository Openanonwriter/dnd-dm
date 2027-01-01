//! What a player's own app may and may not do to their character.

use dnd_core::api::PlayerPatch;
use dnd_core::model::*;
use dnd_core::play::RollMode;
use dnd_core::World;
use std::path::PathBuf;

fn world(class: &str, level: u32) -> World {
    let mut w = World::new(vec![PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content")]);
    w.campaign.settings.players_roll_own_dice = false;
    let mut ch = Character::new("ann", "Ann");
    ch.species = "human".into();
    ch.classes = vec![ClassLevel { class: class.into(), level, ..Default::default() }];
    ch.base_abilities = Abilities { str: 10, dex: 14, con: 14, int: 16, wis: 12, cha: 16 };
    ch.hp.current = 20;
    ch.played = true;
    w.campaign.characters.push(ch);
    w
}

#[test]
fn a_patch_makes_no_slots_and_no_temporary_hit_points() {
    let mut w = world("wizard", 5);
    let old = w.campaign.character("ann").unwrap().clone();
    let mut new = old.clone();
    new.spells.extra_slots = vec![0, 0, 0, 0, 0, 0, 0, 0, 3];
    new.hp.temp = 500;
    new.hp.max_lost = -50;
    // every wizard spell of 1st level, prepared
    new.spells.known = w.library.spells.values().filter(|s| s.level == 1 && s.classes.iter().any(|c| c == "wizard")).map(|s| s.id.clone()).collect();
    w.campaign.character_mut("ann").unwrap().spells.known = new.spells.known.clone();
    new.spells.prepared = new.spells.known.clone();
    let old = w.campaign.character("ann").unwrap().clone();
    w.player_patch("ann", PlayerPatch::diff(&old, &new)).unwrap();
    let ch = w.campaign.character("ann").unwrap();
    let sheet = w.sheet("ann").unwrap();
    assert!(ch.spells.extra_slots.is_empty() && ch.hp.max_lost == 0);
    assert_eq!(ch.hp.temp, 0, "temporary hit points are marked with `pc_mark`");
    let room: i32 = sheet.spellcasting.iter().filter_map(|b| b.prepared_max).sum();
    assert!(room > 0 && ch.spells.prepared.len() as i32 == room, "{} prepared, room for {room}", ch.spells.prepared.len());
}

#[test]
fn damage_they_mark_themselves_asks_for_the_concentration_save() {
    let mut w = world("wizard", 5);
    let c = w.combatant_from_character("ann").unwrap();
    let cid = c.id.clone();
    w.campaign.encounter.combatants.push(c);
    w.campaign.encounter.find_mut(&cid).unwrap().concentrating_on = "Fly".into();
    let old = w.campaign.character("ann").unwrap().clone();
    let mut new = old.clone();
    new.hp.current -= 8;
    w.player_patch("ann", PlayerPatch::diff(&old, &new)).unwrap();
    assert!(w.campaign.asks.iter().any(|a| a.character == "ann" && a.roll == "save:con"), "{:?}", w.campaign.asks);
}

#[test]
fn a_tapped_roll_has_what_an_asked_roll_has() {
    // a bard's Jack of All Trades on a skill they aren't trained in
    let mut w = world("bard", 2);
    let r = w.with_dice(&[10], |w| w.sheet_roll("ann", "skill:athletics", "Athletics", RollMode::Normal)).unwrap().unwrap();
    assert_eq!(r.total, 10 + 1, "half proficiency: {}", r.text);
    // a rogue's Reliable Talent
    let mut w = world("rogue", 11);
    w.campaign.character_mut("ann").unwrap().skill_proficiencies.push("stealth".into());
    let bonus = w.sheet("ann").unwrap().skills.iter().find(|s| s.key == "stealth").unwrap().bonus;
    let r = w.with_dice(&[3], |w| w.sheet_roll("ann", "skill:stealth", "Stealth", RollMode::Normal)).unwrap().unwrap();
    assert_eq!(r.total, 10 + bonus as i64, "{}", r.text);
}

#[test]
fn a_level_with_an_improvement_is_not_taken_without_it() {
    let mut w = world("fighter", 3);
    w.campaign.character_mut("ann").unwrap().level_ups = 1;
    let pick = dnd_core::levelup::LevelPick { class: "fighter".into(), ..Default::default() };
    let e = w.pc_level_up("ann", &pick).unwrap_err();
    assert!(e.contains("ability score improvement"), "{e}");
    let adv = Advancement { ability_increases: [("str".to_string(), 2)].into(), ..Default::default() };
    w.pc_level_up("ann", &dnd_core::levelup::LevelPick { advancement: Some(adv), ..pick }).unwrap();
    assert_eq!(w.campaign.character("ann").unwrap().total_level(), 4);
}

#[test]
fn what_is_spent_comes_back_only_by_the_servers_hand() {
    let mut w = world("wizard", 5);
    {
        let ch = w.campaign.character_mut("ann").unwrap();
        ch.hp.current = 9;
        ch.spells.slots_used = vec![2, 1];
        ch.hp.hit_dice_used.insert("d6".into(), 2);
        ch.uses.insert("Arcane Recovery".into(), 1);
    }
    // a sheet update that un-spends it all: nothing of it is taken, spending still is
    let old = w.campaign.character("ann").unwrap().clone();
    let mut new = old.clone();
    new.hp.current = 20;
    new.spells.slots_used = vec![0, 0, 1];
    new.hp.hit_dice_used.clear();
    new.uses.clear();
    w.player_patch("ann", PlayerPatch::diff(&old, &new)).unwrap();
    let ch = w.campaign.character("ann").unwrap();
    assert_eq!((ch.hp.current, &ch.spells.slots_used[..3], ch.hp.hit_dice_used["d6"], ch.uses["Arcane Recovery"]), (9, &[2, 1, 1][..], 2, 1));

    // given back by hand, one at a time, and the DM is told
    w.pc_mark("ann", "slot_back", "1").unwrap();
    w.pc_mark("ann", "use_back", "Arcane Recovery").unwrap();
    assert!(w.pc_mark("ann", "use_back", "Arcane Recovery").is_err(), "none is spent");
    assert!(w.pc_mark("ann", "slot_back", "4").is_err());
    let max = w.sheet("ann").unwrap().hp_max;
    w.pc_mark("ann", "heal", "500").unwrap();
    let ch = w.campaign.character("ann").unwrap();
    assert_eq!((ch.hp.current, ch.spells.slots_used[0], ch.uses.get("Arcane Recovery")), (max, 1, None));
    assert!(w.campaign.log.last().unwrap().text.contains("Ann's player marked on the sheet: regained"), "{:?}", w.campaign.log.last());

    // temporary hit points sit on top of the maximum, and don't add up
    w.pc_mark("ann", "temp_hp", &(max + 10).to_string()).unwrap();
    assert_eq!(w.campaign.character("ann").unwrap().hp.temp, max + 10);
    assert!(w.pc_mark("ann", "temp_hp", "5").unwrap_err().contains("don't add up"));

    // in a fight the healing goes the way any healing does
    let c = w.combatant_from_character("ann").unwrap();
    let cid = c.id.clone();
    w.campaign.encounter.combatants.push(c);
    // through the temporary hit points and 6 more
    w.deal_damage(&cid, max + 16, "fire");
    let before = w.campaign.character("ann").unwrap().hp.current;
    w.pc_mark("ann", "heal", "3").unwrap();
    assert_eq!(w.campaign.character("ann").unwrap().hp.current, before + 3);
    assert_eq!(w.campaign.encounter.find(&cid).unwrap().hp, before + 3);
}

#[test]
fn a_death_save_marked_stays_marked() {
    let mut w = world("wizard", 5);
    {
        let ch = w.campaign.character_mut("ann").unwrap();
        ch.hp.current = 0;
        ch.death_saves.failures = 2;
        ch.death_saves.successes = 1;
    }
    let old = w.campaign.character("ann").unwrap().clone();
    let mut new = old.clone();
    new.death_saves = Default::default();
    w.player_patch("ann", PlayerPatch::diff(&old, &new)).unwrap();
    let ch = w.campaign.character("ann").unwrap();
    assert_eq!((ch.death_saves.failures, ch.death_saves.successes), (2, 1));
}
