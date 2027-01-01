//! With "Hide death saves from players" on, nothing a player's app can read
//! tells how a dying character is doing.

use dnd_core::api::{DoReq, RegisterReq, Seat};
use dnd_core::{Character, ClassLevel, DeathSaves, World};
use serde_json::Value;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};

const SAM: &str = "device-sam-0001";

#[test]
fn hidden_death_saves_stay_hidden() {
    let mut w = World::new(vec![PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content")]);
    let mut c = Character::new("bo", "Bo");
    c.classes = vec![ClassLevel { class: "fighter".into(), level: 3, ..Default::default() }];
    w.campaign.characters.push(c);
    let mut token = w.combatant_from_character("bo").unwrap();
    token.visible = true;
    token.pos = Some(dnd_core::grid::Pos::new(2, 2));
    w.campaign.encounter.combatants.push(token);
    w.campaign.settings.hide_death_saves = true;
    let world = Arc::new(RwLock::new(w));
    let server = dnd_server::start_local(world.clone(), 0).unwrap();
    let url = format!("http://127.0.0.1:{}", server.addr.port());
    let get = |path: &str| -> Value { ureq::get(&format!("{url}{path}")).set("X-Device-Id", SAM).call().unwrap().into_json().unwrap() };
    let seat: Seat = ureq::post(&format!("{url}/api/player/register")).send_json(RegisterReq { device_id: SAM.into(), name: "Sam".into() }).unwrap().into_json().unwrap();
    assert!(seat.hide_death_saves);
    {
        let mut w = world.write().unwrap();
        w.campaign.assign_device(SAM, Some("bo"));
        w.touch();
    }
    let act = |action: &str| -> (u16, String) {
        match ureq::post(&format!("{url}/api/player/do")).send_json(DoReq { device_id: SAM.into(), action: action.into(), arg: "d10".into(), dice: None }) {
            Ok(r) => (r.status(), r.into_string().unwrap()),
            Err(ureq::Error::Status(c, r)) => (c, r.into_string().unwrap()),
            Err(e) => panic!("{e}"),
        }
    };
    // Bo at 0 hit points in some state, and all a player can find out
    let put = |saves: (u32, u32), conditions: &[&str]| {
        let mut w = world.write().unwrap();
        let c = w.campaign.character_mut("bo").unwrap();
        c.hp.current = 0;
        c.death_saves = DeathSaves { successes: saves.0 as _, failures: saves.1 as _ };
        c.conditions = conditions.iter().map(|s| s.to_string()).collect();
        w.sync_combatant_from_pc("bo");
        w.touch();
    };
    let seen = || {
        let patch: Value = ureq::request("PATCH", &format!("{url}/api/player/characters/bo"))
            .set("X-Device-Id", SAM)
            .send_json(serde_json::json!({ "hp": { "current": 5 }, "death_saves": { "successes": 2, "failures": 0 } }))
            .unwrap()
            .into_json()
            .unwrap();
        vec![
            get("/api/characters/bo"),
            get("/api/player/characters/bo"),
            get("/api/characters/bo/sheet"),
            get("/api/player/characters/bo/sheet"),
            get("/api/encounter"),
            get(&format!("/api/player/map?device={SAM}")),
            patch,
            serde_json::json!([act("short_rest"), act("long_rest"), act("hit_die")]),
        ]
    };
    put((0, 0), &[]);
    let dying = seen();
    assert_eq!(world.read().unwrap().campaign.character("bo").unwrap().hp.current, 0, "no getting up by oneself");
    for (what, saves, conditions) in [("two failures", (1, 2), vec![]), ("stable", (0, 0), vec!["stable"]), ("dead", (0, 3), vec![])] {
        put(saves, &conditions);
        let s = seen();
        for (i, (a, b)) in dying.iter().zip(&s).enumerate() {
            assert_eq!(a, b, "{what}, answer {i}");
        }
        assert_eq!(world.read().unwrap().campaign.character("bo").unwrap().death_saves.failures as i64, saves.1 as i64, "{what}: not the player's to change");
    }

    // rolling says the same each time, also once it is over; the DM reads it all
    for (saves, conditions) in [((0, 0), vec![]), ((0, 0), vec!["stable"]), ((0, 3), vec![])] {
        loop {
            put(saves, &conditions);
            let (code, text) = act("death_save");
            assert_eq!(code, 200);
            if world.read().unwrap().campaign.character("bo").unwrap().hp.current > 0 {
                assert!(saves.1 == 0 && conditions.is_empty(), "a 20 only helps the dying");
                continue;
            }
            assert!(text.contains("Only your DM knows") && text.contains("\"total\":0"), "{text}");
            break;
        }
    }
    let w = world.read().unwrap();
    let last = &w.campaign.table[w.campaign.table.len() - 3..];
    assert!(last[0].dm_text.contains("of 3)") && last[1].dm_text.contains("already stable") && last[2].dm_text.contains("already dead"), "{last:?}");
    assert!(w.campaign.log.iter().any(|l| l.text.contains("already dead")));
    drop(w);
    let table = get("/api/player/table").to_string();
    assert!(table.contains("rolls a death save") && !table.contains("dm_text") && !table.contains("already") && !table.contains("of 3)"), "{table}");

    // the DM marks the token dead: now they know
    put((0, 3), &["dead"]);
    assert_eq!(get("/api/player/characters/bo")["death_saves"]["failures"], 3);
    // back on their feet, and the count starts afresh the next time
    {
        let mut w = world.write().unwrap();
        let c = w.campaign.character_mut("bo").unwrap();
        c.conditions = vec!["stable".into()];
        c.hp.current = 4;
        w.touch();
        let c = w.campaign.character("bo").unwrap();
        assert!(c.death_saves == DeathSaves::default() && c.conditions.is_empty());
        // and with the setting off, players see it all
        w.campaign.settings.hide_death_saves = false;
    }
    put((1, 2), &[]);
    assert_eq!(get("/api/player/characters/bo")["death_saves"]["failures"], 2);
    server.stop();
}
