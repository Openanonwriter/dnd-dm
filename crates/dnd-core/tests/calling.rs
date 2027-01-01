//! Creatures a player calls, with the SRD's spells and made-up ones: they
//! come where they are put, their player runs them, and they go in time.

use dnd_core::calling::CallPick;
use dnd_core::class_options::CastOpts;
use dnd_core::companions::CompanionReq;
use dnd_core::grid::Pos;
use dnd_core::model::*;
use dnd_core::play::{ActionResult, RollMode};
use dnd_core::view::Viewer;
use dnd_core::World;
use std::path::PathBuf;

/// Ann, a level 13 wizard, an ogre five squares off, and Bo, a fighter.
fn table() -> (World, String) {
    let mut w = World::new(vec![PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content")]);
    // the fights here are about other rules: no one carries a pouch or a focus
    w.campaign.settings.spell_components = false;
    let made = |id: &str, name: &str, level: u32, range: &str, duration: &str, conc: bool, text: &str| Spell { id: id.into(), name: name.into(), level, casting_time: "1 action".into(), range: range.into(), duration: duration.into(), concentration: conc, classes: vec!["wizard".into()], description: text.into(), ..Default::default() };
    let spells = vec![
        made("glass_pony", "Glass Pony", 1, "30 feet", "1 hour", false, "You conjure a pony of glass in an unoccupied space. The creature uses the statistics for a riding horse. The spell ends if the pony takes any damage."),
    ];
    let mut known: Vec<String> = ["conjure_animals", "conjure_elemental", "find_familiar", "animate_dead", "animate_objects", "fireball"].map(String::from).to_vec();
    for s in spells {
        known.push(s.id.clone());
        w.library.spells.insert(s.id.clone(), s);
    }
    for id in &known {
        // all of them a wizard's here
        let s = w.library.spells.get_mut(id).unwrap_or_else(|| panic!("no {id}"));
        s.classes = vec!["wizard".into()];
    }
    let mut ch = Character::new("ann", "Ann");
    ch.species = "human".into();
    ch.classes = vec![ClassLevel { class: "wizard".into(), level: 13, ..Default::default() }];
    ch.base_abilities = Abilities { str: 10, dex: 14, con: 14, int: 18, wis: 10, cha: 10 };
    ch.hp.current = 60;
    ch.spells.known = known.clone();
    ch.spells.prepared = known;
    w.campaign.characters.push(ch);
    let mut bo = Character::new("bo", "Bo");
    bo.species = "human".into();
    bo.classes = vec![ClassLevel { class: "fighter".into(), level: 3, ..Default::default() }];
    bo.hp.current = 20;
    w.campaign.characters.push(bo);
    w.campaign.settings.players_apply_damage = true;
    w.campaign.settings.costly_components = false;
    let ann = w.combatant_from_character("ann").unwrap();
    let id = ann.id.clone();
    let bo = w.combatant_from_character("bo").unwrap();
    let mut ogre = w.combatant_from_creature("ogre", None).unwrap();
    ogre.id = "ogre".into();
    for (mut c, x) in [(ann, 5), (bo, 4), (ogre, 10)] {
        c.pos = Some(Pos { x, y: 5 });
        c.visible = true;
        w.campaign.encounter.combatants.push(c);
    }
    w.touch();
    (w, id)
}

fn go(w: &mut World, d20: u32, other: u32, act: impl Fn(&mut World) -> Result<ActionResult, String>) -> (Result<ActionResult, String>, usize) {
    let mut dice = Vec::new();
    loop {
        match w.with_player_dice("ann", &dice, &act) {
            Ok(r) => return (r, dice.len()),
            Err(ask) => dice.push(if ask.sides == 20 { d20 } else { other }),
        }
    }
}

fn cast(w: &mut World, spell: &str, slot: u32, offer: usize, creatures: &[&str], at: Option<(i32, i32)>) -> Result<ActionResult, String> {
    let call = Some(CallPick { offer, creatures: creatures.iter().map(|s| s.to_string()).collect(), at });
    let opts = CastOpts { call, ..Default::default() };
    go(w, 10, 3, |w| w.pc_cast_with("ann", spell, slot, &[], None, RollMode::Normal, &opts)).0
}

fn called(w: &World) -> Vec<Combatant> {
    w.campaign.encounter.combatants.iter().filter(|c| c.summoned.is_some()).cloned().collect()
}

fn req(id: &str, action: &str, target: &str) -> CompanionReq {
    CompanionReq { id: id.into(), action: action.into(), targets: [target].iter().filter(|t| !t.is_empty()).map(|t| t.to_string()).collect(), ..Default::default() }
}

/// A fight, Ann's turn.
fn fight(w: &mut World) {
    let e = &mut w.campaign.encounter;
    e.active = true;
    for c in e.combatants.iter_mut() {
        c.initiative = match c.name.as_str() {
            "Ann" => 20,
            "Bo" => 5,
            _ => 1,
        };
    }
    e.sort_by_initiative();
    e.turn = 0;
    e.round = 1;
    w.touch();
}

fn turn_of(w: &mut World, id: &str) {
    for _ in 0..20 {
        if w.campaign.encounter.current().is_some_and(|c| c.id == id) {
            return;
        }
        w.next_turn();
    }
    panic!("{id} never has a turn");
}

fn roll_asks(w: &mut World, d20: u32) -> usize {
    let mut n = 0;
    while let Some(id) = w.campaign.asks.iter().find(|a| a.character == "ann" && a.total.is_none()).map(|a| a.id) {
        go(w, d20, 1, |w| w.answer_ask("ann", id)).0.unwrap();
        n += 1;
    }
    n
}

fn slots(w: &World, level: usize) -> u32 {
    w.campaign.character("ann").unwrap().spells.slots_used.get(level - 1).copied().unwrap_or(0)
}

#[test]
fn a_pack_comes_where_it_is_put_and_leaves_with_the_concentration() {
    let (mut w, ann) = table();
    let v = w.call_view("ann", "conjure_animals", 3).unwrap();
    assert_eq!(v.offers.len(), 4);
    assert!(v.offers[3].creatures.iter().any(|c| c.id == "wolf"));
    // what it can't bring costs nothing
    assert!(cast(&mut w, "conjure_animals", 3, 3, &["ogre"], None).is_err());
    assert!(cast(&mut w, "conjure_animals", 3, 0, &[], None).is_err());
    assert_eq!(slots(&w, 3), 0);
    let r = cast(&mut w, "conjure_animals", 3, 3, &["wolf"], Some((8, 8))).unwrap();
    assert!(r.text.contains("calls 8 × Wolf"), "{}", r.text);
    let c = called(&w);
    assert_eq!((c.len(), slots(&w, 3)), (8, 1));
    assert!(c.iter().any(|c| c.pos == Some(Pos { x: 8, y: 8 })));
    let mut spots: Vec<_> = c.iter().map(|c| c.pos.unwrap()).map(|p| (p.x, p.y)).collect();
    spots.sort();
    spots.dedup();
    assert_eq!(spots.len(), 8, "one to a square");
    assert!(c.iter().all(|c| c.with_party() && w.run_by(&c.id).as_deref() == Some("ann")));
    // one falls and is gone; then the spell ends and they all are
    w.deal_damage(&c[0].id, 500, "slashing");
    w.touch();
    w.tidy_fight();
    assert_eq!(called(&w).len(), 7);
    w.end_concentration(&ann).unwrap();
    w.tidy_fight();
    assert!(called(&w).is_empty());
}

#[test]
fn casting_it_again_sends_the_first_away() {
    let (mut w, _) = table();
    cast(&mut w, "conjure_animals", 3, 0, &["giant_boar"], None).unwrap();
    cast(&mut w, "conjure_animals", 3, 0, &["brown_bear"], None).unwrap();
    let c = called(&w);
    assert_eq!(c.len(), 1);
    assert!(c[0].name.contains("Brown Bear"));
}

#[test]
fn one_roll_of_initiative_for_them_all_and_their_player_makes_it() {
    let (mut w, _) = table();
    fight(&mut w);
    cast(&mut w, "conjure_animals", 3, 2, &["black_bear"], None).unwrap();
    assert_eq!(roll_asks(&mut w, 13), 1);
    let c = called(&w);
    assert_eq!(c.len(), 4);
    assert!(c.iter().all(|x| x.initiative == 13), "{:?}", c.iter().map(|x| x.initiative).collect::<Vec<_>>());
    assert_eq!(w.campaign.encounter.current().unwrap().name, "Ann", "still her turn");
    // a new fight with them there: again one roll
    w.roll_initiative(false);
    assert_eq!(w.campaign.asks.iter().filter(|a| a.character == "ann" && a.total.is_none()).count(), 2, "her own and theirs");
}

#[test]
fn their_player_moves_them_and_rolls_for_them() {
    let (mut w, _) = table();
    cast(&mut w, "conjure_animals", 3, 0, &["dire_wolf"], Some((8, 5))).unwrap();
    fight(&mut w);
    let id = called(&w).iter().find(|c| c.pos == Some(Pos { x: 8, y: 5 })).unwrap().id.clone();
    assert!(w.companion_walk("ann", &id, Pos { x: 9, y: 5 }).unwrap_err().contains("turn"));
    turn_of(&mut w, &id);
    assert!(w.companion_walk("bo", &id, Pos { x: 9, y: 5 }).is_err(), "not Bo's to move");
    let v = w.companions_of("ann").into_iter().find(|v| v.id == id).unwrap();
    assert!(v.turn && v.attacks.len() == 1 && v.move_left == Some(50), "{v:?}");
    assert_eq!(w.companion_walk("ann", &id, Pos { x: 8, y: 4 }).unwrap(), 5);
    let map = w.map_view(&Viewer::Character("ann".into()));
    let token = map.tokens.iter().find(|t| t.id == id).unwrap();
    assert!(token.runs && token.ally && token.hp.is_some());
    assert!(!w.map_view(&Viewer::Character("bo".into())).tokens.iter().any(|t| t.runs));
    // her d20, and the total of the bite's dice
    let (r, n) = go(&mut w, 18, 2, |w| w.companion_do("ann", &CompanionReq { index: v.attacks[0].index, ..req(&id, "attack", "ogre") }));
    let r = r.unwrap();
    assert!(r.text.contains("hit"), "its attack lands");
    assert_eq!(n, 2, "{}", r.text);
    // saves: hers to roll too, with the wolf's own numbers
    let ann = w.pc_combatant("ann").unwrap();
    turn_of(&mut w, &ann);
    go(&mut w, 10, 1, |w| w.pc_cast_with("ann", "fireball", 3, &[id.clone(), "ogre".into()], None, RollMode::Normal, &CastOpts::default())).0.unwrap();
    let asks = w.asks_for("ann");
    assert!(asks.iter().any(|a| a.label.contains("Wolf") && a.label.contains("Dexterity save") && a.bonus == 2), "{asks:?}");
    assert!(w.campaign.asks.iter().all(|a| a.effect.as_ref().is_none_or(|e| e.combatant != "ogre")), "the ogre's is the DM's");
}

#[test]
fn a_familiar_stays_and_does_not_attack() {
    let (mut w, ann) = table();
    cast(&mut w, "find_familiar", 1, 0, &["owl"], None).unwrap();
    let c = called(&w);
    assert_eq!(c.len(), 1);
    let id = c[0].id.clone();
    let i = w.companions_of("ann")[0].attacks[0].index;
    assert!(w.companion_do("ann", &CompanionReq { index: i, ..req(&id, "attack", "ogre") }).unwrap_err().contains("can't attack"));
    // another scene without Ann, then with her: it comes along, as hurt as it was
    w.campaign.encounter.find_mut(&id).unwrap().hp_max = 5;
    w.campaign.encounter.find_mut(&id).unwrap().hp = 3;
    w.touch();
    w.campaign.encounter.combatants.clear();
    w.touch();
    assert!(!w.campaign.character("ann").unwrap().companions[0].out);
    let mut me = w.combatant_from_character("ann").unwrap();
    me.pos = Some(Pos { x: 2, y: 2 });
    w.campaign.encounter.combatants.push(me);
    w.touch();
    let c = called(&w);
    assert_eq!((c.len(), c[0].hp), (1, 3));
    // sent away and called back, then a new one takes its place
    let kept = w.campaign.character("ann").unwrap().companions[0].id;
    w.companion_do("ann", &CompanionReq { kept, ..req("", "away", "") }).unwrap();
    assert!(called(&w).is_empty());
    w.companion_do("ann", &CompanionReq { kept, ..req("", "out", "") }).unwrap();
    assert_eq!(called(&w).len(), 1);
    cast(&mut w, "find_familiar", 1, 0, &["cat"], None).unwrap();
    let ch = w.campaign.character("ann").unwrap();
    assert_eq!((ch.companions.len(), called(&w).len()), (1, 1));
    assert_eq!(ch.companions[0].creature, "cat");
    // at 0 hit points it is gone from the sheet too
    let id = called(&w)[0].id.clone();
    w.deal_damage(&id, 100, "fire");
    w.tidy_fight();
    w.touch();
    assert!(called(&w).is_empty() && w.campaign.character("ann").unwrap().companions.is_empty());
    let _ = ann;
}

#[test]
fn the_dead_need_orders_and_stop_obeying() {
    let (mut w, _) = table();
    cast(&mut w, "animate_dead", 3, 0, &[], Some((6, 6))).unwrap();
    let id = called(&w)[0].id.clone();
    fight(&mut w);
    turn_of(&mut w, &id);
    assert!(w.companion_walk("ann", &id, Pos { x: 7, y: 6 }).unwrap_err().contains("order"));
    assert!(w.companion_do("ann", &req(&id, "dodge", "")).is_ok(), "it still defends itself");
    let ann = w.pc_combatant("ann").unwrap();
    turn_of(&mut w, &ann);
    w.companion_do("ann", &req("", "order", "")).unwrap();
    turn_of(&mut w, &id);
    assert!(w.companion_walk("ann", &id, Pos { x: 7, y: 6 }).is_ok());
    let i = w.companions_of("ann")[0].attacks[0].index;
    go(&mut w, 2, 1, |w| w.companion_do("ann", &CompanionReq { index: i, mode: RollMode::Normal, ..req(&id, "attack", "ogre") })).0.ok();
    w.campaign.encounter.active = false;
    // a day later it is due; cast again it stays, and then it doesn't
    w.rest("ann", true).unwrap();
    assert_eq!(w.campaign.character("ann").unwrap().companions[0].days, Some(0));
    cast(&mut w, "animate_dead", 3, 2, &[], None).unwrap();
    assert_eq!(w.campaign.character("ann").unwrap().companions[0].days, Some(1));
    w.rest("ann", true).unwrap();
    w.rest("ann", true).unwrap();
    assert!(w.campaign.character("ann").unwrap().companions.is_empty());
    let c = called(&w);
    assert!(c.len() == 1 && !c[0].with_party() && w.run_by(&c[0].id).is_none(), "it stands there, the DM's now");
}

#[test]
fn an_elemental_breaks_free() {
    let (mut w, ann) = table();
    cast(&mut w, "conjure_elemental", 5, 0, &["fire_elemental"], None).unwrap();
    let id = called(&w)[0].id.clone();
    w.end_concentration(&ann).unwrap();
    w.tidy_fight();
    let c = w.campaign.encounter.find(&id).cloned().unwrap();
    assert!(!c.with_party() && w.run_by(&id).is_none());
    assert!(w.companion_do("ann", &req(&id, "dismiss", "")).is_err());
    // it still goes when its hour is over
    assert!(c.summoned.as_ref().unwrap().rounds_left.is_some());
}

#[test]
fn a_glass_pony_breaks_and_objects_have_their_own_numbers() {
    let (mut w, _) = table();
    cast(&mut w, "glass_pony", 1, 0, &[], None).unwrap();
    let id = called(&w)[0].id.clone();
    w.deal_damage(&id, 1, "slashing");
    w.tidy_fight();
    assert!(called(&w).is_empty());
    let v = w.call_view("ann", "animate_objects", 5).unwrap();
    let one = v.offers.iter().position(|o| o.creatures.iter().any(|c| c.name.contains("Huge"))).unwrap();
    cast(&mut w, "animate_objects", 5, one, &[], None).unwrap();
    let c = called(&w);
    assert_eq!((c.len(), c[0].hp, c[0].ac), (1, 80, 10));
    // made for this campaign: kept with it, offered nowhere else
    let CombatantKind::Creature { template } = &c[0].kind else { panic!() };
    assert!(w.campaign.called.iter().any(|x| x.id == *template));
    let saved = toml::to_string(&w.campaign).unwrap();
    let back: Campaign = toml::from_str(&saved).unwrap();
    assert_eq!(back.called, w.campaign.called);
}

#[test]
fn the_dm_picks_when_the_table_wants_it_and_takes_over() {
    let (mut w, _) = table();
    w.campaign.settings.dm_picks_called = true;
    assert!(w.call_view("ann", "conjure_animals", 3).unwrap().dm_picks);
    let r = cast(&mut w, "conjure_animals", 3, 3, &["wolf"], None).unwrap();
    assert!(r.text.contains("DM picks") && called(&w).is_empty());
    let id = w.campaign.calls[0].id;
    let (_, v) = w.pending_view(id).unwrap();
    assert_eq!(v.offers.len(), 4);
    w.answer_call(id, &CallPick { offer: 0, creatures: vec!["giant_elk".into()], at: None }).unwrap();
    let c = called(&w);
    assert!(c.len() == 1 && w.campaign.calls.is_empty());
    w.take_over(&c[0].id, true);
    assert!(w.companion_do("ann", &req(&c[0].id, "dodge", "")).unwrap_err().contains("DM"));
    assert!(w.campaign.encounter.find(&c[0].id).unwrap().with_party());
    w.take_over(&c[0].id, false);
    assert_eq!(w.run_by(&c[0].id).as_deref(), Some("ann"));
}

#[test]
fn a_bag_and_a_horn_count_their_uses() {
    let (mut w, _) = table();
    let item = |id: &str, name: &str, text: &str| Item { id: id.into(), name: name.into(), kind: "wondrous".into(), rarity: "rare".into(), description: text.into(), ..Default::default() };
    let bag = item("hat_of_beasts", "Hat of Beasts", "Wondrous item, rare\n\nYou can use an action to pull a fuzzy object from the hat and throw it up to 20 feet. When the object lands, it transforms into a creature you determine by rolling a d8 and consulting the table that corresponds to the hat's color. The creature vanishes at the next dawn or when it is reduced to 0 hit points. The creature is friendly to you and your companions, and it acts on your turn. Once three fuzzy objects have been pulled from the hat, the hat can't be used again until the next dawn.\n\nd8: Creature\n1-4: Wolf\n5-8: Black bear");
    let whistle = item("bear_whistle", "Bear Whistle", "Wondrous item, rare\n\nYou can use an action to blow this whistle. In response, 1d4 + 1 black bears appear within 60 feet of you. They return after 1 hour or when they drop to 0 hit points. Once you use the whistle, it can't be used again until 7 days have passed.");
    for it in [bag, whistle] {
        w.campaign.character_mut("ann").unwrap().inventory.push(InventoryItem { item: it.id.clone(), qty: 1, equipped: true, ..Default::default() });
        w.library.items.insert(it.id.clone(), it);
    }
    let button = |w: &World, item: &str| w.sheet("ann").unwrap().inventory.into_iter().find(|i| i.item == item).unwrap().casts.first().cloned();
    let b = button(&w, "hat_of_beasts").expect("the hat has a button");
    assert!(b.calls);
    for n in 1..=3 {
        let (r, dice) = go(&mut w, 10, 2, |w| w.pc_item_cast_with("ann", "hat_of_beasts", &b.spell, 0, &[], None, RollMode::Normal, Some(&CallPick::default())));
        assert!(r.unwrap().text.contains("Wolf"));
        assert_eq!((dice, called(&w).len()), (1, n), "her d8");
    }
    assert!(go(&mut w, 10, 2, |w| w.pc_item_cast_with("ann", "hat_of_beasts", &b.spell, 0, &[], None, RollMode::Normal, Some(&CallPick::default()))).0.is_err());
    let i = w.sheet("ann").unwrap().inventory.into_iter().find(|i| i.item == "bear_whistle").unwrap();
    if let Some(b) = i.casts.first().filter(|b| b.calls) {
        go(&mut w, 10, 2, |w| w.pc_item_cast_with("ann", "bear_whistle", &b.spell, 0, &[], None, RollMode::Normal, Some(&CallPick::default()))).0.unwrap();
        assert_eq!(called(&w).len(), 6, "three more on a 2");
    } else {
        panic!("the whistle has no button: {:?}", i.casts);
    }
    w.rest("ann", true).unwrap();
    assert!(called(&w).is_empty(), "dawn");
    assert!(go(&mut w, 10, 2, |w| w.pc_item_cast_with("ann", "hat_of_beasts", &b.spell, 0, &[], None, RollMode::Normal, Some(&CallPick::default()))).0.is_ok());
}

#[test]
fn a_chain_warlocks_familiar_attacks_in_their_place() {
    let (mut w, ann) = table();
    {
        let ch = w.campaign.character_mut("ann").unwrap();
        ch.classes.push(ClassLevel { class: "warlock".into(), level: 3, ..Default::default() });
        ch.choices.insert("Pact Boon".into(), vec!["pact_chain".into()]);
    }
    cast(&mut w, "find_familiar", 1, 0, &["owl"], None).unwrap();
    let id = called(&w)[0].id.clone();
    let view = w.companions_of("ann");
    assert!(view[0].limits.iter().any(|l| l.contains("in place of one of your attacks")), "{:?}", view[0].limits);
    w.campaign.encounter.find_mut(&id).unwrap().pos = Some(Pos { x: 9, y: 5 });
    let i = view[0].attacks[0].index;
    fight(&mut w);
    // not on its own turn, nor anyone else's: on the warlock's
    w.campaign.encounter.turn = w.campaign.encounter.combatants.iter().position(|c| c.id == "ogre").unwrap();
    assert!(w.companion_do("ann", &CompanionReq { index: i, ..req(&id, "attack", "ogre") }).unwrap_err().contains("on your turn"));
    w.campaign.encounter.turn = w.campaign.encounter.combatants.iter().position(|c| c.id == ann).unwrap();
    for c in &mut w.campaign.encounter.combatants {
        c.action_used = false;
        c.reaction_used = false;
        c.attacks_made = 0;
    }
    let r = w.companion_do("ann", &CompanionReq { index: i, ..req(&id, "attack", "ogre") }).unwrap();
    assert!(r.text.contains("in place of one of Ann's attacks"), "{}", r.text);
    let me = w.campaign.encounter.find(&ann).unwrap();
    assert!(me.action_used && me.attacks_made == 1, "it took her Attack action's one attack");
    assert!(w.campaign.encounter.find(&id).unwrap().reaction_used);
    assert!(w.companion_do("ann", &CompanionReq { index: i, ..req(&id, "attack", "ogre") }).is_err(), "its reaction is spent, and so is her attack");
}

#[test]
fn a_familiar_delivers_a_touch_spell() {
    let (mut w, ann) = table();
    {
        let ch = w.campaign.character_mut("ann").unwrap();
        ch.spells.known.push("shocking_grasp".into());
        ch.spells.prepared.push("shocking_grasp".into());
    }
    cast(&mut w, "find_familiar", 1, 0, &["owl"], None).unwrap();
    let id = called(&w)[0].id.clone();
    fight(&mut w);
    w.campaign.encounter.turn = w.campaign.encounter.combatants.iter().position(|c| c.id == ann).unwrap();
    let fresh = |w: &mut World| {
        for c in &mut w.campaign.encounter.combatants {
            c.action_used = false;
            c.cast_other = false;
            c.cast_bonus = false;
        }
    };
    // the ogre is 25 feet from her: out of reach while the owl is elsewhere
    w.campaign.encounter.find_mut(&id).unwrap().pos = Some(Pos { x: 5, y: 8 });
    fresh(&mut w);
    let grasp = |w: &mut World| go(w, 10, 3, |w| w.pc_cast_with("ann", "shocking_grasp", 0, &["ogre".into()], None, RollMode::Normal, &CastOpts::default())).0;
    assert!(grasp(&mut w).unwrap_err().contains("ft away"));
    // the owl beside the ogre carries it, with its reaction
    w.campaign.encounter.find_mut(&id).unwrap().pos = Some(Pos { x: 9, y: 5 });
    w.campaign.encounter.find_mut(&id).unwrap().reaction_used = false;
    fresh(&mut w);
    let r = grasp(&mut w).unwrap();
    assert!(r.text.contains("delivered by") && r.text.contains("its reaction"), "{}", r.text);
    assert!(w.campaign.encounter.find(&id).unwrap().reaction_used);
    fresh(&mut w);
    assert!(grasp(&mut w).is_err(), "its reaction is spent");
}
