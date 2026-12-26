//! Scenes and second chances go to one player's app and no other.

use dnd_core::api::RegisterReq;
use dnd_core::scenes::{LetterReq, LetterView, SecondChance};
use dnd_core::{Character, TableEntry, World};
use std::sync::{Arc, RwLock};

const SAM: &str = "device-sam-0001";
const KIM: &str = "device-kim-0001";

#[test]
fn letters_reach_one_player_only() {
    let mut w = World::new(Vec::new());
    for (id, name) in [("bo", "Bo"), ("al", "Al")] {
        w.campaign.characters.push(Character::new(id, name));
    }
    w.campaign.settings.death_scenes_ask = false;
    w.campaign.settings.hide_death_saves = true;
    w.campaign.settings.death_scenes = dnd_core::scenes::Moment::ALL.iter().map(|m| (m.key().to_string(), "A cold hand.".to_string())).collect();
    let world = Arc::new(RwLock::new(w));
    let server = dnd_server::start_local(world.clone(), 0).unwrap();
    let url = format!("http://127.0.0.1:{}", server.addr.port());
    for (dev, name, ch) in [(SAM, "Sam", "bo"), (KIM, "Kim", "al")] {
        ureq::post(&format!("{url}/api/player/register")).send_json(RegisterReq { device_id: dev.into(), name: name.into() }).unwrap();
        world.write().unwrap().campaign.assign_device(dev, Some(ch));
    }
    let letters = |dev: &str| -> Vec<LetterView> { ureq::get(&format!("{url}/api/player/letters")).set("X-Device-Id", dev).call().unwrap().into_json().unwrap() };
    let answer = |dev: &str, id: u64, answer: &str| match ureq::post(&format!("{url}/api/player/letters")).send_json(LetterReq { device_id: dev.into(), id, answer: answer.into() }) {
        Ok(r) => r.status(),
        Err(ureq::Error::Status(c, _)) => c,
        Err(e) => panic!("{e}"),
    };
    let table = || -> Vec<TableEntry> { ureq::get(&format!("{url}/api/player/table")).call().unwrap().into_json().unwrap() };

    // Bo rolls: Sam alone reads it, and the table gets no line about it
    {
        let mut w = world.write().unwrap();
        w.campaign.character_mut("bo").unwrap().hp.current = 0;
        w.death_save("bo").unwrap();
    }
    let l = letters(SAM);
    assert!(l.len() == 1 && l[0].text == "A cold hand." && !l[0].offer);
    assert!(letters(KIM).is_empty() && letters("someone-else").is_empty());
    assert!(table().iter().all(|e| !e.text.is_empty() && e.dm_text.is_empty() && !e.text.contains("cold hand")));
    assert_eq!((answer(KIM, l[0].id, "read"), answer("someone-else", l[0].id, "read")), (409, 403));
    assert_eq!(answer(SAM, l[0].id, "read"), 200);
    assert!(letters(SAM).is_empty());

    // a second chance with a secret price
    {
        let mut w = world.write().unwrap();
        let c = w.campaign.character_mut("bo").unwrap();
        c.hp.current = 0;
        c.death_saves.failures = 3;
        w.offer_second_chance("bo", SecondChance { text: "Come back?".into(), price: "It owns you.".into(), secret: true, hp: 1 }).unwrap();
    }
    let raw = ureq::get(&format!("{url}/api/player/letters")).set("X-Device-Id", SAM).call().unwrap().into_string().unwrap();
    assert!(raw.contains("Come back?") && !raw.contains("owns you"), "{raw}");
    let id = letters(SAM)[0].id;
    assert!(letters(KIM).is_empty());
    assert_eq!(answer(SAM, id, "accept"), 200);
    assert_eq!(world.read().unwrap().campaign.character("bo").unwrap().hp.current, 1);
    assert!(table().iter().all(|e| !e.text.contains("owns you") && !e.text.contains("chance")));
    // answered once
    assert_eq!(answer(SAM, id, "refuse"), 409);
}
