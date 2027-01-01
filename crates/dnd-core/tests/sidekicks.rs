//! Sidekicks, with made-up classes: made from a weak creature, leveled with
//! the party, run by a player or the DM, and their features in a fight.

use dnd_core::companions::CompanionReq;
use dnd_core::grid::Pos;
use dnd_core::model::*;
use dnd_core::play::{ActionResult, RollMode};
use dnd_core::sidekicks::SidekickRules;
use dnd_core::World;
use std::path::PathBuf;

const CLASSES: &str = r#"
max_cr = "1/2"

[[classes]]
id = "pal"
name = "Pal"
speaks = true
proficiency = [2, 2, 2, 3, 3, 4]
increases = [2]
features = [
  { level = 1, name = "Training", saves = ["dex", "cha"], skills = 2 },
  { level = 1, name = "Lend a Hand", does = "quick_help" },
  { level = 2, name = "Nimble", does = "quick_moves" },
  { level = 3, name = "Sharp", expertise = 1 },
  { level = 3, name = "Slippery", does = "evasion" },
  { level = 4, name = "Team Blow", does = "strike", dice = "2d6", range = 30 },
  { level = 5, name = "Cheer", does = "inspire", dice = "1d6" },
  { level = 6, name = "Steady", does = "reliable" },
]

[[classes]]
id = "bruiser"
name = "Bruiser"
proficiency = [2, 2, 2, 3, 3, 4]
increases = [2]
features = [
  { level = 1, name = "Way", options = [
    { name = "Fierce", does = "to_hit", amount = 2 },
    { name = "Shield", does = "guard", range = 5 },
  ] },
  { level = 2, name = "Breather", does = "second_wind", dice = "1d10", uses = 1 },
  { level = 3, name = "Keen", does = "critical", amount = 19 },
  { level = 4, name = "Again", does = "extra_attack", amount = 1 },
  { level = 4, name = "Quick", does = "ready" },
  { level = 5, name = "Tough Hide", does = "armor", amount = 1 },
  { level = 5, name = "Stubborn", does = "reroll_save", uses = 1, per = "day" },
  { level = 6, name = "Breather", does = "second_wind", dice = "1d10", uses = 2 },
]

[[classes]]
id = "sparky"
name = "Sparky"
speaks = true
proficiency = [2, 2, 2, 3, 3, 4]
features = [
  { level = 2, name = "Hot Sparks", does = "cantrip_damage" },
  { level = 3, name = "Favorite", does = "school_damage" },
  { level = 4, name = "Calm", does = "focus" },
]
casting = { cantrips = [1, 1, 1, 2, 2, 2], spells = [1, 2, 2, 3, 3, 3], slots = ["2", "2", "3", "3/1", "4/2", "4/3"], roles = [
  { id = "smart", name = "Smart", lists = ["wizard"], ability = "int" },
  { id = "kind", name = "Kind", lists = ["cleric", "druid"], ability = "wis" },
] }
"#;

/// Ann and Bo, both of this level, an ogre five squares off, and a scamp who
/// could be a sidekick.
fn table(level: u32) -> World {
    let mut w = World::new(vec![PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content")]);
    // these try many things in one turn, and out of turn (tests/srd_spells.rs covers the counting)
    w.campaign.settings.count_actions = false;
    w.library.sidekicks = SidekickRules::parse(CLASSES).unwrap();
    let mut scamp = Creature { id: "scamp".into(), name: "Scamp".into(), size: "small".into(), kind: "humanoid".into(), ac: 13, ac_note: "leather armor".into(), hp: 9, hp_formula: "2d6 + 2".into(), cr: "1/4".into(), languages: vec!["Common".into()], senses: vec!["passive Perception 10".into()], abilities: Abilities { str: 8, dex: 14, con: 12, int: 14, wis: 10, cha: 12 }, ..Default::default() };
    scamp.actions.push(Feature { name: "Poker".into(), description: "Melee Weapon Attack: +4 to hit, reach 5 ft., one target. Hit: 4 (1d4 + 2) piercing damage, and the target must make a DC 11 Constitution saving throw.".into(), attack: Some(Attack { to_hit: 4, reach: "reach 5 ft., one target".into(), damage: "1d4 + 2".into(), damage_type: "piercing".into(), ..Default::default() }), ..Default::default() });
    let mut beast = scamp.clone();
    (beast.id, beast.name, beast.languages) = ("mutt".into(), "Mutt".into(), vec!["understands Common but can't speak".into()]);
    let mut big = scamp.clone();
    (big.id, big.cr) = ("big".into(), "1".into());
    for c in [scamp, beast, big] {
        w.library.creatures.insert(c.id.clone(), c);
    }
    for (id, x) in [("ann", 5), ("bo", 4)] {
        let mut ch = Character::new(id, if id == "ann" { "Ann" } else { "Bo" });
        ch.species = "human".into();
        ch.classes = vec![ClassLevel { class: "fighter".into(), level, ..Default::default() }];
        ch.base_abilities = Abilities { str: 16, dex: 12, con: 14, int: 10, wis: 10, cha: 10 };
        ch.hp.current = 20;
        w.campaign.characters.push(ch);
        let mut c = w.combatant_from_character(id).unwrap();
        c.pos = Some(Pos { x, y: 5 });
        c.visible = true;
        w.campaign.encounter.combatants.push(c);
    }
    let mut ogre = w.combatant_from_creature("ogre", None).unwrap();
    ogre.id = "ogre".into();
    ogre.pos = Some(Pos { x: 10, y: 5 });
    ogre.visible = true;
    w.campaign.encounter.combatants.push(ogre);
    w.campaign.settings.players_apply_damage = true;
    w.touch();
    w
}

fn pick(w: &mut World, id: u64, what: &str, picks: &[&str]) {
    let key = w.sidekick_choices(id).into_iter().map(|c| c.key).find(|k| k.contains(what)).unwrap_or_else(|| panic!("no choice {what}"));
    w.pick_sidekick(id, &key, picks.iter().map(|s| s.to_string()).collect()).unwrap();
}

fn me(w: &World, id: u64) -> Combatant {
    w.campaign.encounter.find(&w.sidekick_there(id).expect("in the scene")).unwrap().clone()
}

fn creature(w: &World, id: u64) -> Creature {
    w.library.creatures[&w.sidekick(id).unwrap().creature()].clone()
}

/// The fight is on, and it is this one's turn; everyone stands close.
fn turn_of(w: &mut World, cid: &str) {
    if !w.campaign.encounter.active {
        for (i, c) in w.campaign.encounter.combatants.iter_mut().enumerate() {
            c.initiative = 20 - i as i32;
        }
        w.start_encounter();
    }
    while w.campaign.encounter.current().unwrap().id != cid {
        w.next_turn();
    }
}

fn stand(w: &mut World, cid: &str, x: i32, y: i32) {
    w.campaign.encounter.find_mut(cid).unwrap().pos = Some(Pos { x, y });
}

fn do_it(w: &mut World, id: u64, action: &str, target: &str) -> Result<ActionResult, String> {
    w.sidekick_do(id, action, Some(target).filter(|t| !t.is_empty()), RollMode::Normal)
}

#[test]
fn the_rules_file_says_what_is_wrong() {
    let bad = |from: &str, to: &str| SidekickRules::parse(&CLASSES.replacen(from, to, 1)).unwrap_err().to_string();
    assert!(bad("quick_help", "juggle").contains("juggle"));
    assert!(bad("2d6", "two dice").contains("two dice"));
    assert!(bad(r#"["2", "2", "3", "3/1", "4/2", "4/3"]"#, r#"["2"]"#).contains("6 levels"));
}

#[test]
fn a_creature_becomes_one_and_keeps_its_old_self() {
    let mut w = table(3);
    assert!(w.new_sidekick("big", "", "pal", "ann", false).unwrap_err().contains("1/2"));
    assert!(w.new_sidekick("mutt", "", "pal", "ann", false).unwrap_err().contains("speak"));
    assert!(w.new_sidekick("mutt", "", "bruiser", "ann", false).is_ok(), "a beast can brawl");
    let list = w.sidekick_creatures("pal");
    assert!(list.iter().any(|c| c.0 == "scamp") && !list.iter().any(|c| c.0 == "mutt" || c.0 == "ogre" || c.0.starts_with("sidekick_")));
    let before = w.library.creatures["scamp"].clone();
    let id = w.new_sidekick("scamp", "Kip", "pal", "ann", false).unwrap();
    assert_eq!((w.sidekick(id).unwrap().level, before == w.library.creatures["scamp"]), (3, true));
    // what is left to choose, and what each choice does
    let left = |w: &World| w.sidekick_choices(id).iter().map(|c| c.left()).sum::<usize>();
    // (nothing to be an expert in before it has a skill)
    assert_eq!(left(&w), 1 + 2 + 2);
    pick(&mut w, id, "save", &["dex"]);
    pick(&mut w, id, "training:1:skills", &["stealth", "perception"]);
    pick(&mut w, id, "expertise", &["stealth"]);
    pick(&mut w, id, "increase:2", &["dex", "dex"]);
    assert_eq!(left(&w), 0);
    let c = creature(&w, id);
    assert_eq!((c.abilities.dex, c.saves["dex"], c.skills["stealth"], c.skills["perception"]), (16, 5, 7, 2));
    assert_eq!((c.ac, c.senses[0].as_str()), (14, "passive Perception 12"));
    let a = c.actions[0].attack.clone().unwrap();
    assert_eq!((a.to_hit, a.damage.as_str()), (5, "1d4 + 3"));
    assert!(c.actions[0].description.contains("+5 to hit") && c.actions[0].description.contains("5 (1d4 + 3)") && c.actions[0].description.contains("DC 11 "), "{}", c.actions[0].description);
    // a wrong pick is refused
    let key = w.sidekick_choices(id)[0].key.clone();
    assert!(w.pick_sidekick(id, &key, vec!["str".into()]).is_err() && w.pick_sidekick(id, &key, vec!["dex".into(), "cha".into()]).is_err());
    // it is there beside Ann, and saved with the campaign
    assert_eq!(me(&w, id).name, "Kip");
    let text = toml::to_string(&w.campaign).unwrap();
    let back: Campaign = toml::from_str(&text).unwrap();
    assert_eq!(back.sidekicks, w.campaign.sidekicks);
    // a sword and mail change its numbers
    w.arm_sidekick(id, "chain_mail", true).unwrap();
    w.arm_sidekick(id, "longsword", true).unwrap();
    let c = creature(&w, id);
    assert_eq!(c.ac, 16);
    assert!(c.actions.iter().any(|a| a.name == "Longsword" && a.attack.as_ref().unwrap().to_hit == 1));
    assert_eq!(me(&w, id).ac, 16);
    w.dismiss_sidekick(id).unwrap();
    assert!(w.sidekick_there(id).is_none() && w.campaign.character("ann").unwrap().companions.len() == 1);
    assert!(!w.library.creatures.contains_key(&format!("sidekick_{id}")));
}

#[test]
fn it_levels_with_the_party_and_its_player_rolls_the_hit_dice() {
    let mut w = table(3);
    let id = w.new_sidekick("scamp", "Kip", "pal", "ann", false).unwrap();
    // two levels past the first: two Hit Dice, Ann's player's to roll
    assert_eq!(me(&w, id).hp_max, 9);
    let ask = w.asks_for("ann").into_iter().find(|a| a.damage == "2d6").expect("asked");
    assert!(ask.label.contains("Kip") && ask.reason.contains("Constitution"));
    w.rng.script(vec![4, 1]);
    let r = w.answer_ask("ann", ask.id).unwrap();
    assert!(r.text.contains("from 9 to 16"), "{}", r.text);
    assert_eq!((me(&w, id).hp, me(&w, id).hp_max, w.asks_for("ann").len()), (16, 16, 0));
    assert_eq!(w.sidekick_ready(id), None);
    // one of two goes up: the average doesn't yet
    w.campaign.character_mut("ann").unwrap().classes[0].level = 4;
    w.touch();
    assert_eq!((w.party_level(), w.sidekick_ready(id)), (Some(3), None));
    w.campaign.character_mut("bo").unwrap().classes[0].level = 4;
    w.touch();
    assert_eq!(w.sidekick_ready(id), Some(4));
    let told = |w: &World| w.campaign.log.iter().filter(|l| l.text.contains("Kip can gain a level")).count();
    w.touch();
    assert_eq!(told(&w), 1, "told once");
    // level 4: a better proficiency bonus, in its attacks and its DCs
    w.level_sidekick(id).unwrap();
    let c = creature(&w, id);
    assert_eq!(c.actions[0].attack.as_ref().unwrap().to_hit, 5);
    assert!(c.actions[0].description.contains("DC 12 "));
    // run by the DM, its Hit Die is the DM's
    assert_eq!(w.asks_for("ann").len(), 1);
    w.hand_sidekick(id, "ann", true).unwrap();
    assert!(w.asks_for("ann").is_empty());
    w.rng.script(vec![6]);
    w.roll_sidekick_hp(id).unwrap();
    assert_eq!(me(&w, id).hp_max, 23);
    w.unlevel_sidekick(id).unwrap();
    assert_eq!((w.sidekick(id).unwrap().level, me(&w, id).hp_max, me(&w, id).hp), (3, 16, 16));
}

#[test]
fn it_goes_from_player_to_player_and_keeps_how_it_is() {
    let mut w = table(2);
    let id = w.new_sidekick("scamp", "Kip", "bruiser", "ann", false).unwrap();
    pick(&mut w, id, "option", &["fierce"]);
    let ask = w.asks_for("ann")[0].id;
    w.rng.script(vec![5]);
    w.answer_ask("ann", ask).unwrap();
    let cid = w.sidekick_there(id).unwrap();
    w.deal_damage(&cid, 6, "slashing");
    w.touch();
    assert_eq!(w.companions_of("ann").len(), 1);
    let v = w.companions_of("ann").remove(0);
    let s = v.sidekick.clone().unwrap();
    assert_eq!((s.class.as_str(), s.level, v.hp, v.dm_runs), ("Bruiser", 2, 9, false));
    // to Bo, in the middle of the scene
    w.hand_sidekick(id, "bo", false).unwrap();
    assert_eq!((w.companions_of("ann").len(), w.companions_of("bo").len()), (0, 1));
    assert_eq!((w.sidekick_there(id), me(&w, id).hp), (Some(cid), 9));
    // the breather is used, then it leaves with Bo and comes back the same
    w.rng.script(vec![1]);
    let r = w.companion_do("bo", &CompanionReq { kept: v.kept, action: "sidekick".into(), deed: "second_wind".into(), ..Default::default() }).unwrap();
    assert!(r.text.contains("regains 3"), "{}", r.text);
    let bo = w.pc_combatant("bo").unwrap();
    w.leave_fight(&bo);
    w.tidy_fight();
    assert!(w.sidekick_there(id).is_none());
    let back = w.combatant_from_character("bo").unwrap();
    w.campaign.encounter.combatants.push(back);
    w.touch();
    assert_eq!((me(&w, id).hp, me(&w, id).uses.get("Breather")), (12, Some(&1)));
    assert!(do_it(&mut w, id, "second_wind", "").unwrap_err().contains("after a rest"));
    // a Hit Die, a short rest and a long one, with Bo
    w.rng.script(vec![2]);
    assert!(do_it(&mut w, id, "hit_die", "").unwrap().text.contains("regains 3"));
    w.rest("bo", false).unwrap();
    assert!(me(&w, id).uses.is_empty() && w.sidekick(id).unwrap().dice_used == 1);
    w.deal_damage(&w.sidekick_there(id).unwrap(), 5, "fire");
    w.rest("bo", true).unwrap();
    assert_eq!((me(&w, id).hp, w.sidekick(id).unwrap().dice_used), (15, 0));
    // left behind, and only the DM ends it
    w.companion_do("bo", &CompanionReq { kept: v.kept, action: "away".into(), ..Default::default() }).unwrap();
    assert!(w.sidekick_there(id).is_none() && w.sidekick(id).unwrap().away);
    assert!(w.companion_do("bo", &CompanionReq { kept: v.kept, action: "dismiss".into(), ..Default::default() }).is_err());
    w.sidekick_away(id, false).unwrap();
    assert!(w.sidekick_there(id).is_some());
    // the DM runs it: Bo's player can't
    let cid = w.sidekick_there(id).unwrap();
    w.break_free_called(&cid);
    assert!(w.sidekick(id).is_some() && w.sidekick_there(id).is_some(), "not lost by a click");
    w.take_over(&cid, true);
    assert!(w.sidekick(id).unwrap().dm_runs);
    assert!(w.companion_do("bo", &CompanionReq { kept: v.kept, action: "sidekick".into(), deed: "second_wind".into(), ..Default::default() }).unwrap_err().contains("your DM runs"));
}

#[test]
fn it_makes_death_saves_and_counts_in_the_party() {
    let mut w = table(2);
    w.library.difficulty = Some(dnd_core::difficulty::test_table());
    let easy = |w: &World| w.encounter_difficulty().0;
    let before = easy(&w);
    let id = w.new_sidekick("scamp", "Kip", "bruiser", "ann", true).unwrap();
    assert_eq!(w.party_levels(), vec![2, 2, 2]);
    assert_eq!((before.adjusted, easy(&w).adjusted), (675, 450), "three to share the fight, not two");
    assert_eq!((before.share, easy(&w).share), (225, 225), "it takes none of the XP");
    let cid = w.sidekick_there(id).unwrap();
    turn_of(&mut w, &cid);
    w.deal_damage(&cid, 30, "cold");
    w.touch();
    let has = |w: &World, x: &str| w.campaign.encounter.find(&cid).unwrap().conditions.iter().any(|c| c == x);
    assert!(has(&w, "unconscious") && has(&w, "prone"));
    w.next_turn();
    turn_of(&mut w, &cid);
    let moves: Vec<String> = w.sidekick_moves(id).into_iter().map(|m| m.action).collect();
    assert_eq!(moves, ["death_save"]);
    for (d, words) in [(12, "1 of 3"), (4, "1 of 3"), (18, "2 of 3"), (10, "stable")] {
        w.rng.script(vec![d]);
        assert!(do_it(&mut w, id, "death_save", "").unwrap().text.contains(words));
    }
    assert!(has(&w, "stable") && do_it(&mut w, id, "death_save", "").is_err());
    // healed: awake, still prone, and the count starts afresh
    w.heal(&cid, 3);
    w.touch();
    assert!(!has(&w, "unconscious") && !has(&w, "stable") && has(&w, "prone"));
    w.deal_damage(&cid, 30, "cold");
    w.touch();
    w.rng.script(vec![1]);
    do_it(&mut w, id, "death_save", "").unwrap();
    w.rng.script(vec![3]);
    assert!(do_it(&mut w, id, "death_save", "").unwrap().text.contains("dies"));
    assert!(w.sidekick_dead(id) && w.heal(&cid, 5) == 0);
    // its turn is passed over now, and it is still there
    w.next_turn();
    for _ in 0..4 {
        assert_ne!(w.campaign.encounter.current().unwrap().id, cid);
        w.next_turn();
    }
    w.revive_sidekick(id, 1);
    assert!(!w.sidekick_dead(id) && me(&w, id).hp == 1);
    // hidden death saves: only the DM knows
    w.campaign.settings.hide_death_saves = true;
    w.deal_damage(&cid, 30, "cold");
    w.touch();
    w.rng.script(vec![11]);
    assert!(do_it(&mut w, id, "death_save", "").unwrap().text.contains("Only your DM"));
    assert_eq!(w.companions_of("ann")[0].sidekick.as_ref().unwrap().deaths, None);
    // a 20: up with 1 hit point
    w.rng.script(vec![20]);
    do_it(&mut w, id, "death_save", "").unwrap();
    assert_eq!(me(&w, id).hp, 1);
}

#[test]
fn it_helps_the_others_and_moves_as_a_bonus_action() {
    let mut w = table(5);
    let id = w.new_sidekick("scamp", "Kip", "pal", "ann", true).unwrap();
    let cid = w.sidekick_there(id).unwrap();
    stand(&mut w, &cid, 6, 5);
    stand(&mut w, "ogre", 7, 4);
    turn_of(&mut w, &cid);
    let e = |w: &World, c: &str| w.campaign.encounter.find(c).unwrap().clone();
    // helping: the die on the roll or on the damage
    let moves: Vec<String> = w.sidekick_moves(id).into_iter().map(|m| m.action).collect();
    assert!(["help", "help+damage", "quick_help", "quick_help+damage", "quick_dash", "quick_disengage", "quick_hide"].iter().all(|a| moves.iter().any(|m| m == a)), "{moves:?}");
    do_it(&mut w, id, "quick_help", "ogre").unwrap();
    assert!(do_it(&mut w, id, "quick_dash", "").unwrap_err().contains("bonus action"));
    // its own next hit on it this turn is harder, once
    w.rng.script(vec![15, 2, 7]);
    let r = w.creature_attack(&cid, 0, "ogre", RollMode::Normal).unwrap();
    assert!(r.text.contains("Team Blow") && r.damage == 4 + 7 && !r.text.contains("help from"), "{}", r.text);
    w.rng.script(vec![15, 2]);
    assert!(!w.creature_attack(&cid, 0, "ogre", RollMode::Normal).unwrap().text.contains("Team Blow"));
    // Bo attacks with advantage and the die, and then the help is gone
    let bo = w.pc_combatant("bo").unwrap();
    stand(&mut w, &bo, 7, 6);
    w.rng.script(vec![3, 12, 4, 1]);
    let r = w.pc_attack("bo", 0, "ogre", RollMode::Normal).unwrap();
    assert!(r.text.contains("advantage: help from Kip") && r.text.contains("1d6 (4)"), "{}", r.text);
    assert!(e(&w, "ogre").helps.is_empty());
    // the die on the damage instead
    do_it(&mut w, id, "help+damage", "ogre").unwrap();
    w.campaign.encounter.find_mut("ogre").unwrap().hp = 59;
    w.rng.script(vec![19, 3, 1, 5]);
    let r = w.pc_attack("bo", 0, "ogre", RollMode::Normal).unwrap();
    assert!(r.text.contains("5 ") && r.text.contains("(help from Kip)"), "{}", r.text);
    // on a check: advantage and the die for the next one
    do_it(&mut w, id, "help", &bo).unwrap();
    w.ask_for_roll(&["bo".into()], &dnd_core::asks::Asking { roll: "check:str".into(), ..Default::default() });
    let ask = w.asks_for("bo").pop().unwrap();
    assert_eq!((ask.mode, ask.dice.as_str()), (RollMode::Advantage, "1d6"));
    w.rng.script(vec![2, 9, 6]);
    assert_eq!(w.answer_ask("bo", ask.id).unwrap().total, 9 + 3 + 6);
    assert!(e(&w, &bo).helps.is_empty());
    // unused help is over when its turn comes again
    do_it(&mut w, id, "help", "ogre").unwrap();
    w.next_turn();
    turn_of(&mut w, &cid);
    assert!(e(&w, "ogre").helps.is_empty());
    // a dash as an action and another as a bonus action
    let walk = w.move_budget(&cid).unwrap();
    w.campaign.encounter.find_mut(&cid).unwrap().dashed = true;
    do_it(&mut w, id, "quick_dash", "").unwrap();
    assert_eq!(w.move_budget(&cid), Some(walk * 3));
}

#[test]
fn a_low_roll_counts_as_ten_and_evasion_works() {
    let mut w = table(6);
    let id = w.new_sidekick("scamp", "Kip", "pal", "ann", true).unwrap();
    pick(&mut w, id, "training:1:skills", &["stealth", "history"]);
    w.rng.script(vec![2]);
    let r = do_it(&mut w, id, "skill:stealth", "").unwrap();
    assert!(r.total == 10 + 2 + 4 && r.text.contains("Steady"), "{}", r.text);
    w.rng.script(vec![2]);
    assert_eq!(do_it(&mut w, id, "skill:arcana", "").unwrap().total, 4, "only what it is trained in");
    // an untrained skill goes by its own ability
    assert_eq!(w.sidekick_bonus(id, "skill:persuasion").unwrap(), ("Persuasion check".into(), 1));
    let cid = w.sidekick_there(id).unwrap();
    let before = me(&w, id).hp;
    w.rng.script(vec![48, 20]);
    w.creature_cast("ogre", "fireball", 3, &[cid], None, RollMode::Normal, 13, 5).unwrap();
    assert_eq!(me(&w, id).hp, before, "made: nothing at all");
}

#[test]
fn a_bruiser_hits_harder_guards_and_saves_again() {
    let mut w = table(5);
    let id = w.new_sidekick("mutt", "Rex", "bruiser", "ann", true).unwrap();
    pick(&mut w, id, "option", &["fierce"]);
    let c = creature(&w, id);
    // 2 (its bonus with Dexterity) + 3 proficiency + 2
    assert_eq!((c.actions[0].attack.as_ref().unwrap().to_hit, c.ac), (7, 14));
    w.rng.script(vec![6, 6, 6, 6]);
    w.roll_sidekick_hp(id).unwrap();
    let cid = w.sidekick_there(id).unwrap();
    let call = dnd_core::odds::Call { roll: "initiative", ..Default::default() };
    assert_eq!(w.combatant_odds(&cid, &call).mode, RollMode::Advantage);
    stand(&mut w, &cid, 6, 5);
    stand(&mut w, "ogre", 7, 4);
    turn_of(&mut w, &cid);
    // a 19 is a critical hit, and there are two attacks
    w.rng.script(vec![19, 1, 1]);
    let r = w.creature_attack(&cid, 0, "ogre", RollMode::Normal).unwrap();
    assert!(r.text.contains("CRITICAL") && r.text.contains("(attack 1 of 2)"), "{}", r.text);
    // a failed save can be rolled again, once a day, and it is as if it never failed
    let hp = me(&w, id).hp;
    w.rng.script(vec![8, 2]);
    w.creature_cast("ogre", "fireball", 3, &[cid.clone()], None, RollMode::Normal, 13, 5).unwrap();
    assert_eq!(me(&w, id).hp, hp - 8);
    w.rng.script(vec![18]);
    let t = w.reroll_save(&cid).unwrap();
    assert!(t.contains("this time"), "{t}");
    assert_eq!(me(&w, id).hp, hp - 4);
    w.rng.script(vec![8, 2]);
    w.creature_cast("ogre", "fireball", 3, &[cid.clone()], None, RollMode::Normal, 40, 5).unwrap();
    assert!(me(&w, id).legendary_offer.is_none(), "used up");
    // the other way: it gets between the ogre and Ann, once a round
    pick(&mut w, id, "option", &["shield"]);
    assert_eq!(creature(&w, id).actions[0].attack.as_ref().unwrap().to_hit, 5);
    let ann = w.pc_combatant("ann").unwrap();
    stand(&mut w, &ann, 6, 3);
    turn_of(&mut w, "ogre");
    let mut swing = |w: &mut World, at: &str| {
        w.rng.script(vec![2, 2, 2, 2, 2]);
        w.creature_attack("ogre", 0, at, RollMode::Normal).unwrap().text
    };
    assert!(!swing(&mut w, &cid).contains("defends"), "not for itself");
    do_it(&mut w, id, "guard", "").ok();
    w.sidekick_guards(id, false).unwrap();
    assert!(!swing(&mut w, &ann).contains("defends"));
    w.sidekick_guards(id, true).unwrap();
    assert!(swing(&mut w, &ann).contains("disadvantage: Rex defends"));
    assert!(!swing(&mut w, &ann).contains("defends"), "its reaction is used");
}

#[test]
fn its_player_rolls_the_failed_save_again() {
    let mut w = table(5);
    let id = w.new_sidekick("mutt", "Rex", "bruiser", "ann", false).unwrap();
    let ask = w.asks_for("ann")[0].id;
    w.rng.script(vec![3, 3, 3, 3]);
    w.answer_ask("ann", ask).unwrap();
    let cid = w.sidekick_there(id).unwrap();
    let hp = me(&w, id).hp;
    w.rng.script(vec![8]);
    w.creature_cast("ogre", "fireball", 3, &[cid], None, RollMode::Normal, 13, 5).unwrap();
    let ask = w.asks_for("ann").pop().unwrap();
    w.rng.script(vec![2]);
    w.answer_ask("ann", ask.id).unwrap();
    let ask = w.asks_for("ann").pop().unwrap();
    assert_eq!((ask.failed_with, ask.chance.clone()), (Some(4), vec!["Stubborn".to_string()]));
    w.rng.script(vec![17]);
    w.second_chance("ann", ask.id, "Stubborn").unwrap();
    assert_eq!((me(&w, id).hp, w.asks_for("ann").len()), (hp - 4, 0));
}

#[test]
fn a_caster_casts_for_its_player() {
    let mut w = table(4);
    let id = w.new_sidekick("scamp", "Kip", "sparky", "ann", false).unwrap();
    let ask = w.asks_for("ann")[0].id;
    w.rng.script(vec![3, 3, 3]);
    w.answer_ask("ann", ask).unwrap();
    pick(&mut w, id, "role", &["smart"]);
    let options = |w: &World, k: &str| w.sidekick_choices(id).into_iter().find(|c| c.key == k).unwrap();
    assert!(options(&w, "spells").options.iter().all(|o| ["1", "2"].iter().any(|l| o.1.ends_with(&format!("({l})")))), "only levels it has slots for");
    assert_eq!((options(&w, "cantrips").count, options(&w, "spells").count), (2, 3));
    pick(&mut w, id, "cantrips", &["fire_bolt", "light"]);
    pick(&mut w, id, "spells", &["magic_missile", "burning_hands", "blur"]);
    pick(&mut w, id, "school", &["evocation"]);
    let c = creature(&w, id);
    let m = dnd_core::spellfx::creature_magic(&c, &w.library);
    assert_eq!((m.dc, m.attack), (13, 5));
    let v = w.companions_of("ann").remove(0).sidekick.unwrap();
    assert_eq!((v.slots, v.spells.len()), (vec![(1, 3, 3), (2, 1, 1)], 5));
    let cid = w.sidekick_there(id).unwrap();
    let cast = |w: &mut World, spell: &str, slot: usize, target: &str| w.companion_do("ann", &CompanionReq { id: cid.clone(), action: "cast".into(), deed: spell.into(), index: slot, targets: vec![target.into()], ..Default::default() });
    // its cantrip adds its casting modifier; a slot spell of its school too
    w.rng.script(vec![15, 6]);
    let r = cast(&mut w, "fire_bolt", 0, "ogre").unwrap();
    assert_eq!(r.damage, 6 + 2, "{}", r.text);
    stand(&mut w, "ogre", 6, 6);
    w.rng.script(vec![3, 1]);
    let r = cast(&mut w, "burning_hands", 1, "ogre").unwrap();
    assert_eq!(r.damage, 3 + 2, "{}", r.text);
    assert_eq!(w.companions_of("ann")[0].sidekick.as_ref().unwrap().slots, vec![(1, 2, 3), (2, 1, 1)]);
    assert!(cast(&mut w, "fireball", 3, "ogre").is_err(), "not one it knows");
    // damage doesn't break its concentration
    w.companion_do("ann", &CompanionReq { id: cid.clone(), action: "cast".into(), deed: "blur".into(), index: 2, ..Default::default() }).unwrap();
    w.deal_damage(&cid, 3, "cold");
    w.touch();
    assert_eq!(me(&w, id).concentrating_on, "Blur");
    assert!(w.asks_for("ann").is_empty());
    assert!(cast(&mut w, "magic_missile", 2, "ogre").unwrap_err().contains("no level 2 slot"));
}
