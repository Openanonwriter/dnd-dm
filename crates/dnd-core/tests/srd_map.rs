//! Map rules the audit found broken: other creatures' spaces, diagonals,
//! the shapes of areas, walls, and light sources.

use dnd_core::grid::{self, Pos};
use dnd_core::model::*;
use dnd_core::spellfx::{place, Aim, Stand};
use dnd_core::World;
use std::path::PathBuf;

fn world(rows: &[&str]) -> World {
    let mut w = World::new(vec![PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content")]);
    // the fights here are about other rules: no one carries a pouch or a focus
    w.campaign.settings.spell_components = false;
    let mut m = MapState::new("Hall", rows[0].len() as u32, rows.len() as u32);
    m.cells = rows.iter().map(|r| r.to_string()).collect();
    w.campaign.map = m;
    for (id, name) in [("ann", "Ann"), ("bob", "Bob")] {
        let mut ch = Character::new(id, name);
        ch.species = "human".into();
        ch.classes = vec![ClassLevel { class: "wizard".into(), level: 5, ..Default::default() }];
        ch.hp.current = 20;
        w.campaign.characters.push(ch);
    }
    w
}

fn put(w: &mut World, mut c: Combatant, at: (i32, i32)) -> String {
    c.pos = Some(Pos::new(at.0, at.1));
    c.visible = true;
    let id = c.id.clone();
    w.campaign.encounter.combatants.push(c);
    id
}

#[test]
fn other_creatures_are_in_the_way() {
    let mut w = world(&["##########", "#........#", "##########"]);
    let ann = w.combatant_from_character("ann").unwrap();
    let ann = put(&mut w, ann, (1, 1));
    let goblin = w.combatant_from_creature("goblin", None).unwrap();
    let goblin = put(&mut w, goblin, (3, 1));
    // an enemy near her size: no way through
    assert!(w.move_token(&ann, Pos::new(5, 1), true, 12).is_err());
    w.campaign.encounter.combatants.retain(|c| c.id != goblin);
    // an ally: through, as difficult terrain, but no stopping there
    let bob = w.combatant_from_character("bob").unwrap();
    put(&mut w, bob, (3, 1));
    let stop = w.move_token(&ann, Pos::new(3, 1), true, 12);
    assert!(stop.as_ref().is_err_and(|e| e.contains("another creature's space")), "{stop:?}");
    assert_eq!(w.move_token(&ann, Pos::new(5, 1), true, 12), Ok(25), "four squares, one of them an ally's");
    // an ogre's whole space counts, not only its corner
    let ogre = w.combatant_from_creature("ogre", None).unwrap();
    let mut w = world(&["........", "........", "........", "........"]);
    let ann = w.combatant_from_character("ann").unwrap();
    let ann = put(&mut w, ann, (0, 0));
    put(&mut w, ogre, (4, 1));
    assert!(w.move_token(&ann, Pos::new(5, 2), true, 12).is_err(), "inside a Large creature's space");
}

#[test]
fn diagonals_cost_what_the_table_says() {
    let rows = ["........"; 8];
    let mut w = world(&rows);
    let ann = w.combatant_from_character("ann").unwrap();
    let ann = put(&mut w, ann, (1, 1));
    assert_eq!(w.move_token(&ann, Pos::new(5, 5), true, 12), Ok(20));
    w.campaign.settings.distance_rule = DistanceRule::Alternating;
    assert_eq!(w.move_token(&ann, Pos::new(1, 1), true, 12), Ok(30), "every second diagonal counts double");
    assert!(w.move_token(&ann, Pos::new(5, 5), true, 5).is_err(), "25 feet isn't enough");
    w.campaign.settings.distance_rule = DistanceRule::Euclidean;
    assert_eq!(w.move_token(&ann, Pos::new(5, 5), true, 12), Ok(30), "one and a half squares each");
    // the player's view measures the same way
    let bob = w.combatant_from_character("bob").unwrap();
    let bob = put(&mut w, bob, (1, 1));
    w.campaign.settings.distance_rule = DistanceRule::Alternating;
    assert_eq!(w.map_view(&dnd_core::view::Viewer::Dm).distance_ft(&ann, &bob), Some(30));
}

#[test]
fn areas_have_their_size_and_stop_at_walls() {
    // a 15-foot cone: 1, 3 and 3 squares
    assert_eq!(grid::cells_in_cone(Pos::new(0, 0), (1.0, 0.0), 15, 5).len(), 7);

    // Fireball spreads around corners, but a wall with no gap stops it
    let mut w = world(&["...............", "...............", "...............", "...............", "...............", "...............", "..............."]);
    w.campaign.map.walls.push(Wall { x1: 7.0, y1: 0.0, x2: 7.0, y2: 7.0, ..Default::default() });
    let fireball = w.library.spells.get("fireball").unwrap().clone();
    let stand = Stand { pos: Pos::new(0, 3), side: 1 };
    let aim = Aim { x: 5, y: 3, ..Default::default() };
    let all = place(&fireball, stand, &aim, &w.campaign.map, DistanceRule::Chebyshev).unwrap();
    assert!(!all.cells.is_empty() && all.cells.iter().all(|c| c.x < 7), "nothing beyond the wall: {:?}", all.cells.iter().filter(|c| c.x >= 7).count());
    // with a gap in it, the fire goes through and round
    w.campaign.map.walls[0].y2 = 3.0;
    let all = place(&fireball, stand, &aim, &w.campaign.map, DistanceRule::Chebyshev).unwrap();
    assert!(all.cells.contains(&Pos::new(8, 0)), "round the corner");
}

#[test]
fn lanterns_and_the_light_cantrip_shine() {
    let mut w = world(&["........", "........"]);
    let ch = w.campaign.character_mut("ann").unwrap();
    ch.inventory.push(InventoryItem { item: "bullseye_lantern".into(), qty: 1, lit: true, ..Default::default() });
    let ch = w.campaign.character("ann").unwrap();
    assert_eq!(dnd_core::item_magic::light_of(&w.library, ch), Some((60, 120)));
    assert_eq!(dnd_core::sight::glow_of(w.library.spells.get("light").unwrap()), Some((20, 40)));
    assert_eq!(dnd_core::sight::glow_of(w.library.spells.get("fireball").unwrap()), None);
    // cast with no one named, the caster carries it
    w.campaign.character_mut("bob").unwrap().spells.known.push("light".into());
    let bob = w.combatant_from_character("bob").unwrap();
    let bob = put(&mut w, bob, (1, 0));
    let r = w.pc_cast("bob", "light", 0, &[], dnd_core::play::RollMode::Normal).unwrap();
    assert!(r.text.contains("bright for 20 ft"), "{}", r.text);
    assert!(w.effects_on(&bob).iter().any(|e| e.rules.iter().any(|r| r == "sheds light 20 40")));
}

#[test]
fn a_sphere_is_put_at_a_corner_of_the_grid() {
    let rows = ["...................."; 20];
    let w = world(&rows);
    let fireball = w.library.spells.get("fireball").unwrap().clone();
    assert!(dnd_core::spellfx::at_corner(&fireball));
    let p = place(&fireball, Stand { pos: Pos::new(0, 10), side: 1 }, &Aim { x: 10, y: 10, ..Default::default() }, &w.campaign.map, DistanceRule::Chebyshev).unwrap();
    let (lo, hi) = (p.cells.iter().map(|c| c.x).min().unwrap(), p.cells.iter().map(|c| c.x).max().unwrap());
    assert_eq!((p.cells.len(), lo, hi), (64, 6, 13), "40 feet across, 20 each way from the corner");
}

#[test]
fn the_dead_are_stepped_over_and_a_push_into_a_wall_hurts() {
    let mut w = world(&["##########", "#........#", "##########"]);
    let ann = w.combatant_from_character("ann").unwrap();
    let ann = put(&mut w, ann, (1, 1));
    let mut goblin = w.combatant_from_creature("goblin", None).unwrap();
    goblin.hp = 0;
    let goblin = put(&mut w, goblin, (3, 1));
    // a dead goblin: difficult terrain, and she may stop on it
    assert_eq!(w.move_token(&ann, Pos::new(4, 1), true, 12), Ok(20));
    assert_eq!(w.move_token(&ann, Pos::new(3, 1), true, 12), Ok(10));
    // the house rule: pushed into a wall, 1d6; into a creature, both take it
    w.campaign.encounter.combatants.retain(|c| c.id != goblin);
    let mut w = world(&["#######", "#.....#", "#.....#", "#######"]);
    let ann = w.combatant_from_character("ann").unwrap();
    let ann = put(&mut w, ann, (3, 1));
    let bob = w.combatant_from_character("bob").unwrap();
    let bob = put(&mut w, bob, (4, 1));
    let hp_of = |w: &World, id: &str| w.campaign.encounter.find(id).unwrap().hp;
    let before = hp_of(&w, &bob);
    // off: she just stays put against the wall
    w.campaign.settings.push_collisions = false;
    w.move_token(&bob, Pos::new(5, 1), false, 0).unwrap();
    assert_eq!(w.with_dice(&[4], |w| w.push_test(&ann, &bob, 5)).unwrap(), 0);
    assert_eq!(hp_of(&w, &bob), before);
    w.campaign.settings.push_collisions = true;
    assert_eq!(w.with_dice(&[4], |w| w.push_test(&ann, &bob, 5)).unwrap(), 0);
    assert_eq!(before - hp_of(&w, &bob), 4, "1d6 against the wall");
    // into a creature: both
    w.move_token(&bob, Pos::new(4, 1), false, 0).unwrap();
    let goblin = w.combatant_from_creature("goblin", None).unwrap();
    let goblin = put(&mut w, goblin, (5, 1));
    let (b, g) = (hp_of(&w, &bob), hp_of(&w, &goblin));
    assert_eq!(w.with_dice(&[3], |w| w.push_test(&ann, &bob, 5)).unwrap(), 0);
    assert_eq!((b - hp_of(&w, &bob), g - hp_of(&w, &goblin)), (3, 3), "both take it");
}

#[test]
fn a_bullseye_lantern_shines_the_way_its_holder_faces() {
    let rows = ["...................."; 9];
    let mut w = world(&rows);
    w.campaign.map.darkness = 1.0;
    w.campaign.character_mut("ann").unwrap().inventory.push(InventoryItem { item: "bullseye_lantern".into(), qty: 1, lit: true, ..Default::default() });
    let ann = w.combatant_from_character("ann").unwrap();
    let ann = put(&mut w, ann, (8, 4));
    // she steps east: lit ahead, dark behind
    w.move_token(&ann, Pos::new(9, 4), true, 12).unwrap();
    let v = w.map_view(&dnd_core::view::Viewer::Dm);
    let lit = |x: usize, y: usize| v.light[y].as_bytes()[x] - b'0';
    assert_eq!((lit(14, 4), lit(4, 4)), (2, 0));
    assert_eq!(lit(9, 0), 0, "nor straight to her side");
}

#[test]
fn a_jump_clears_the_fallen_and_is_as_long_as_strength_allows() {
    let mut w = world(&["############", "#..........#", "############"]);
    w.campaign.settings.players_move_tokens = true;
    let ann = w.combatant_from_character("ann").unwrap();
    let ann = put(&mut w, ann, (1, 1));
    let mut goblin = w.combatant_from_creature("goblin", None).unwrap();
    goblin.hp = 0;
    put(&mut w, goblin, (4, 1));
    w.campaign.encounter.active = true;
    w.campaign.encounter.turn = 0;
    // Strength 11 (a human): 11 feet with a run, 5 from a standing start
    assert_eq!(w.jump_feet(&ann), 5);
    assert_eq!(w.player_walk(&ann, Pos::new(3, 1)), Ok(10));
    assert_eq!(w.jump_feet(&ann), 11);
    w.set_move_mode(&ann, "jump").unwrap();
    assert!(w.player_walk(&ann, Pos::new(6, 1)).is_err(), "15 feet is too far to jump");
    // over the dead goblin at no extra cost; then on her feet, walking again
    assert_eq!(w.player_walk(&ann, Pos::new(5, 1)), Ok(10));
    let c = w.campaign.encounter.find(&ann).unwrap();
    assert_eq!((c.moved, c.move_mode.as_str()), (20, ""));
}
