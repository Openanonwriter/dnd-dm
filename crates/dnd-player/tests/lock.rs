//! Once a game starts, a character's build is the DM's: what a player's app
//! (or anything pretending to be one) sends is kept to what players may change.

use dnd_core::api::{CreateReq, RegisterReq, Seat};
use dnd_core::levelup::{LevelPick, LevelUpReq};
use dnd_core::{Abilities, Character, ClassLevel, World};
use std::path::PathBuf;
use std::sync::{Arc, RwLock};

const SAM: &str = "device-sam-0001";

fn status(r: Result<ureq::Response, ureq::Error>) -> u16 {
    match r {
        Ok(r) => r.status(),
        Err(ureq::Error::Status(c, _)) => c,
        Err(e) => panic!("{e}"),
    }
}

#[test]
fn a_build_is_locked_by_the_game_and_unlocked_by_the_dm() {
    let content = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let world = Arc::new(RwLock::new(World::new(vec![content])));
    let server = dnd_server::start_local(world.clone(), 0).unwrap();
    let url = format!("http://127.0.0.1:{}", server.addr.port());
    let post = |path: &str, body: serde_json::Value| ureq::post(&format!("{url}/api/player/{path}")).send_json(body);
    post("register", serde_json::to_value(RegisterReq { device_id: SAM.into(), name: "Sam".into() }).unwrap()).unwrap();

    let mut c = Character::new("", "Borin");
    c.species = "dwarf".into();
    c.background = "acolyte".into();
    c.classes = vec![ClassLevel { class: "fighter".into(), level: 1, ..Default::default() }];
    c.base_abilities = Abilities { str: 15, dex: 12, con: 14, int: 8, wis: 13, cha: 10 };
    c.ability_method = "standard_array".into();
    c.skill_proficiencies = vec!["perception".into(), "survival".into()];
    let send = |c: &Character, replace: Option<&str>| post("characters", serde_json::to_value(CreateReq { device_id: SAM.into(), character: c.clone(), add: true, replace: replace.map(String::from), ..Default::default() }).unwrap());
    let seat: Seat = send(&c, None).unwrap().into_json().unwrap();
    let id = seat.character.unwrap();
    assert!(!seat.mine[0].locked);
    // before the game the player fixes what they like
    c.base_abilities.str = 14;
    assert_eq!(status(send(&c, Some(&id))), 201);

    world.write().unwrap().set_game_live(true);
    let gold = world.read().unwrap().campaign.character(&id).unwrap().currency.gp;
    c.base_abilities.str = 20;
    assert_eq!(status(send(&c, Some(&id))), 403);
    let patch = |body: serde_json::Value| -> Character { ureq::request("PATCH", &format!("{url}/api/player/characters/{id}")).set("X-Device-Id", SAM).send_json(body).unwrap().into_json().unwrap() };
    let got = patch(serde_json::json!({
        "base_abilities": { "str": 20 }, "classes": [], "xp": 99999, "locked": false, "level_ups": 5,
        "hp": { "current": 400, "max_override": 400 }, "currency": { "gp": gold + 500 },
        "inventory": [{ "item": "vorpal_sword", "qty": 1 }], "backstory": "A long road."
    }));
    assert_eq!((got.base_abilities.str, got.hp.max_override, got.currency.gp, got.locked, got.level_ups), (14, None, gold, true, 0));
    assert!(got.hp.current < 20 && got.inventory.is_empty() && got.backstory == "A long road.");

    // still locked when the game is over
    world.write().unwrap().set_game_live(false);
    assert_eq!(status(send(&c, Some(&id))), 403);

    // the DM unlocks it, mid-game: the build changes, what happened stays, no level is taken along
    {
        let mut w = world.write().unwrap();
        w.set_game_live(true);
        w.lock_build(&id, false);
        w.campaign.character_mut(&id).unwrap().hp.current = 3;
    }
    c.base_abilities.str = 13;
    c.classes[0].level = 5;
    c.classes[0].subclass = Some("champion".into());
    assert_eq!(status(send(&c, Some(&id))), 409);
    c.classes[0].level = 1;
    c.name = "Borin the Bold".into();
    assert_eq!(status(send(&c, Some(&id))), 201);
    {
        let w = world.read().unwrap();
        let b = w.campaign.character(&id).expect("the same id, so its token is still its own");
        assert_eq!((b.name.as_str(), b.base_abilities.str, b.hp.current, b.currency.gp, b.played), ("Borin the Bold", 13, 3, gold, true));
        assert_eq!(w.campaign.characters.len(), 1);
    }

    // a level: only when the DM gives one, and only once
    let pick = serde_json::to_value(LevelUpReq { device_id: SAM.into(), pick: LevelPick { class: "fighter".into(), ..Default::default() } }).unwrap();
    assert_eq!(status(post("level_up", pick.clone())), 409);
    world.write().unwrap().offer_level(&id, true).unwrap();
    assert_eq!(status(post("level_up", pick.clone())), 200);
    assert_eq!(status(post("level_up", pick)), 409);
    assert_eq!(world.read().unwrap().campaign.character(&id).unwrap().total_level(), 2);
    server.stop();
}

/// Spells beyond the usual number are the DM's doing: they don't hold up a level.
#[test]
fn extra_spells_from_the_dm_dont_stop_a_level() {
    let w = World::new(vec![PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content")]);
    let mut c = Character::new("mira", "Mira");
    c.classes = vec![ClassLevel { class: "wizard".into(), level: 1, ..Default::default() }];
    c.base_abilities = Abilities { str: 8, dex: 14, con: 13, int: 15, wis: 12, cha: 10 };
    c.spells.known = w.library.spells.values().filter(|s| (1..=2).contains(&s.level) && s.classes.iter().any(|k| k == "wizard")).take(14).map(|s| s.id.clone()).collect();
    assert!(c.spells.known.len() == 14 && !dnd_core::requirements::check(&w.library, &c).is_empty());
    let pick = LevelPick { class: "wizard".into(), ..Default::default() };
    assert_eq!(dnd_core::levelup::apply(&w.library, &c, &pick, None, false).map(|c| c.total_level()), Ok(2));
}
