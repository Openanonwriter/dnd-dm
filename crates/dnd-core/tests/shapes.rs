//! Spells that give another shape: the SRD's Polymorph, Animal Shapes and
//! Shapechange on characters and creatures, and how the shape goes again.

use dnd_core::calling::CallPick;
use dnd_core::class_options::CastOpts;
use dnd_core::grid::Pos;
use dnd_core::model::*;
use dnd_core::play::{ActionResult, RollMode};
use dnd_core::World;
use std::path::PathBuf;

fn table() -> (World, String, String) {
    let mut w = World::new(vec![PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content")]);
    // the fights here are about other rules: no one carries a pouch or a focus
    w.campaign.settings.spell_components = false;
    let known: Vec<String> = ["polymorph", "animal_shapes", "shapechange", "bless"].map(String::from).to_vec();
    for id in &known {
        w.library.spells.get_mut(id).unwrap().classes = vec!["wizard".into()];
    }
    let mut ids = Vec::new();
    for (id, class, level, hp) in [("ann", "wizard", 17, 70), ("bo", "fighter", 5, 40)] {
        let mut ch = Character::new(id, if id == "ann" { "Ann" } else { "Bo" });
        ch.species = "human".into();
        ch.classes = vec![ClassLevel { class: class.into(), level, ..Default::default() }];
        ch.base_abilities = Abilities { str: 14, dex: 14, con: 14, int: 18, wis: 12, cha: 10 };
        ch.hp.current = hp;
        ch.spells.known = known.clone();
        ch.spells.prepared = known.clone();
        w.campaign.characters.push(ch);
        ids.push(w.combatant_from_character(id).unwrap());
    }
    w.campaign.settings.players_apply_damage = true;
    w.campaign.settings.costly_components = false;
    let mut ogre = w.combatant_from_creature("ogre", None).unwrap();
    ogre.id = "ogre".into();
    ids.push(ogre);
    let (ann, bo) = (ids[0].id.clone(), ids[1].id.clone());
    for (n, mut c) in ids.into_iter().enumerate() {
        c.pos = Some(Pos { x: 5 + 2 * n as i32, y: 5 });
        c.visible = true;
        w.campaign.encounter.combatants.push(c);
    }
    w.touch();
    (w, ann, bo)
}

fn cast(w: &mut World, spell: &str, slot: u32, targets: &[&str], shapes: &[&str]) -> Result<ActionResult, String> {
    let call = (!shapes.is_empty()).then(|| CallPick { creatures: shapes.iter().map(|s| s.to_string()).collect(), ..Default::default() });
    let targets: Vec<String> = targets.iter().map(|t| t.to_string()).collect();
    w.pc_cast_with("ann", spell, slot, &targets, None, RollMode::Normal, &CastOpts { call, ..Default::default() })
}

#[test]
fn a_friend_is_a_bear_until_its_hit_points_run_out() {
    let (mut w, ann, bo) = table();
    let v = w.shape_view("ann", "polymorph", std::slice::from_ref(&bo)).unwrap();
    assert!(v.shape && v.offers[0].creatures.iter().any(|c| c.id == "brown_bear"));
    assert!(!v.offers[0].creatures.iter().any(|c| c.id == "tyrannosaurus_rex" || c.id == "ogre"), "level 5 at most, and beasts alone");
    assert!(w.shape_view("ann", "polymorph", &[]).unwrap().no_target);
    assert!(cast(&mut w, "polymorph", 4, &[&bo], &["ogre"]).is_err());
    assert!(cast(&mut w, "polymorph", 4, &[], &["brown_bear"]).is_err());
    assert_eq!(w.campaign.character("ann").unwrap().spells.slots_used.iter().sum::<u32>(), 0);
    cast(&mut w, "polymorph", 4, &[&bo], &["brown_bear"]).unwrap();
    assert!(w.campaign.asks.is_empty(), "he is willing: no save");
    let s = w.sheet("bo").unwrap();
    assert_eq!((s.hp_current, s.hp_max, s.ac, s.abilities.int, s.abilities.str), (34, 34, 11, 2, 19));
    assert!(s.features.iter().any(|f| f.name == "Keen Smell") && !s.features.iter().any(|f| f.name.contains("Second Wind")));
    assert!(s.attacks.iter().any(|a| a.name.contains("Claws")));
    assert_eq!(w.campaign.encounter.find(&bo).unwrap().size, "Large");
    // 34 and 6 more: the bear falls, Bo has 34 of his 40, the spell is off him
    w.deal_damage(&bo, 40, "slashing");
    w.touch();
    assert_eq!(w.sheet("bo").unwrap().hp_current, 34);
    assert!(w.effects_on(&bo).is_empty() && w.sheet("bo").unwrap().beast_form.is_none());
    // and again, until Ann stops concentrating
    cast(&mut w, "polymorph", 4, &[&bo], &["wolf"]).unwrap();
    assert_eq!(w.sheet("bo").unwrap().hp_current, 11);
    w.end_concentration(&ann).unwrap();
    w.touch();
    let s = w.sheet("bo").unwrap();
    assert_eq!((s.hp_current, s.beast_form.is_none(), s.abilities.int), (34, true, 19));
}

#[test]
fn a_foe_saves_or_is_a_frog() {
    let (mut w, ann, _) = table();
    let mut frog = false;
    let mut kept = false;
    // (the ogre saves on a natural 20 only: enough tries that luck is no matter)
    for _ in 0..600 {
        cast(&mut w, "polymorph", 4, &["ogre"], &["frog"]).unwrap();
        let c = w.campaign.encounter.find("ogre").unwrap().clone();
        w.campaign.character_mut("ann").unwrap().spells.slots_used.clear();
        match &c.was {
            Some(was) => {
                frog = true;
                assert_eq!((c.hp, was.hp, was.template.as_str(), c.size.as_str()), (1, 59, "ogre", "Tiny"));
                assert!(matches!(&c.kind, CombatantKind::Creature { template } if template == "frog"));
                // 1 kills the frog; the other 9 hurt the ogre
                w.deal_damage("ogre", 10, "fire");
                w.touch();
                let c = w.campaign.encounter.find_mut("ogre").unwrap();
                assert_eq!((c.hp, c.hp_max, c.ac, c.was.is_none(), c.size.as_str()), (50, 59, 11, true, "Large"));
                c.hp = 59;
                assert!(w.effects_on("ogre").is_empty());
            }
            None => {
                kept = true;
                assert_eq!(c.hp, 59);
            }
        }
        if frog && kept {
            break;
        }
    }
    assert!(frog && kept, "saves are rolled: frog {frog}, kept {kept}, log {:?}", w.campaign.log.iter().rev().take(6).collect::<Vec<_>>());
    let _ = ann;
}

#[test]
fn a_shapechanger_stays_what_it_is() {
    let (mut w, ..) = table();
    let mut c = w.combatant_from_creature("doppelganger", None).unwrap();
    c.id = "dop".into();
    c.pos = Some(Pos { x: 8, y: 8 });
    c.visible = true;
    w.campaign.encounter.combatants.push(c);
    let r = cast(&mut w, "polymorph", 4, &["dop"], &["frog"]).unwrap();
    assert!(r.text.contains("shapechanger"), "{}", r.text);
    assert!(w.campaign.encounter.find("dop").unwrap().was.is_none());
}

#[test]
fn animal_shapes_keep_the_mind_and_each_has_its_own() {
    let (mut w, ann, bo) = table();
    let v = w.shape_view("ann", "animal_shapes", std::slice::from_ref(&bo)).unwrap();
    assert!(!v.offers[0].creatures.iter().any(|c| c.id == "elephant"), "Huge");
    cast(&mut w, "animal_shapes", 8, &[&ann, &bo], &["owl", "brown_bear"]).unwrap();
    let (a, b) = (w.sheet("ann").unwrap(), w.sheet("bo").unwrap());
    assert_eq!((a.beast_form.unwrap().name, b.beast_form.unwrap().name), ("Owl".to_string(), "Brown Bear".to_string()));
    assert_eq!((b.abilities.int, b.abilities.str), (19, 19));
    // a brown bear's own Strength save; no training of a fighter's
    assert_eq!(b.saves.iter().find(|s| s.key == "str").unwrap().bonus, 4);
    // an action later both are wolves: the same slot
    cast(&mut w, "animal_shapes", 8, &[&ann, &bo], &["wolf"]).unwrap();
    assert_eq!(w.sheet("ann").unwrap().beast_form.unwrap().name, "Wolf");
    assert_eq!(w.campaign.character("ann").unwrap().spells.slots_used.iter().sum::<u32>(), 1);
    assert_eq!(w.effects_on(&bo).len(), 1);
    assert!(cast(&mut w, "bless", 1, &[&bo], &[]).is_err(), "no spells as a wolf");
}

#[test]
fn a_new_self_can_be_nearly_anything() {
    let (mut w, ..) = table();
    let v = w.shape_view("ann", "shapechange", &[]).unwrap();
    let has = |id: &str| v.offers[0].creatures.iter().any(|c| c.id == id);
    assert!(has("adult_red_dragon") && !has("skeleton") && !v.no_target);
    cast(&mut w, "shapechange", 9, &[], &["adult_red_dragon"]).unwrap();
    let s = w.sheet("ann").unwrap();
    assert_eq!((s.beast_form.unwrap().id.as_str(), s.abilities.int), ("adult_red_dragon", 19));
    // hurt, then another form: no healthier than the dragon was; and back
    let me = w.campaign.encounter.combatants[0].id.clone();
    w.deal_damage(&me, 226, "cold");
    assert_eq!(w.sheet("ann").unwrap().hp_current, 30);
    cast(&mut w, "shapechange", 9, &[], &["brown_bear"]).unwrap();
    assert_eq!(w.sheet("ann").unwrap().hp_current, 30);
    assert_eq!(w.campaign.character("ann").unwrap().spells.slots_used.iter().sum::<u32>(), 1);
    w.end_concentration(&me).unwrap();
    w.touch();
    assert_eq!(w.sheet("ann").unwrap().hp_current, 70);
}

#[test]
fn the_dm_picks_when_nobody_did() {
    let (mut w, _, bo) = table();
    cast(&mut w, "polymorph", 4, &[&bo], &[]).unwrap();
    assert!(w.sheet("bo").unwrap().beast_form.is_none());
    let wait = w.shapes_waiting();
    assert!(wait.len() == 1 && wait[0].1.contains("Bo") && !wait[0].2.is_empty());
    w.set_shape(wait[0].0, "cat").unwrap();
    assert_eq!(w.sheet("bo").unwrap().hp_max, 2);
    assert!(w.shapes_waiting().is_empty());
}
