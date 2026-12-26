//! A player's conversation with the DM, and whispers, over the network.

use dnd_core::asks::{AskReq, AskView};
use dnd_core::messages::{Kind, MessageReq, MessagesView, WhisperReq, WhisperTo};
use dnd_core::{Character, World};
use std::sync::{Arc, RwLock};

fn status(r: Result<ureq::Response, ureq::Error>) -> u16 {
    match r {
        Ok(r) => r.status(),
        Err(ureq::Error::Status(c, _)) => c,
        Err(e) => panic!("{e}"),
    }
}

#[test]
fn messages_and_whispers_reach_only_whom_they_should() {
    let mut world = World::new(Vec::new());
    for (id, name, wis) in [("thia", "Thia", 10), ("borin", "Borin", 10), ("al", "Al", 20)] {
        let mut c = Character::new(id, name);
        c.base_abilities.wis = wis;
        world.campaign.characters.push(c);
    }
    world.campaign.settings.players_roll_own_dice = true;
    for (dev, name, ch) in [("device-sam-0001", "Sam", "thia"), ("device-kim-0002", "Kim", "borin"), ("device-lee-0003", "Lee", "al")] {
        world.campaign.register_device(dev, name);
        world.campaign.assign_device(dev, Some(ch));
    }
    let world = Arc::new(RwLock::new(world));
    let server = dnd_server::start_local(world.clone(), 0).unwrap();
    let base = format!("http://127.0.0.1:{}", server.addr.port());
    let get = |dev: &str| -> MessagesView { ureq::get(&format!("{base}/api/player/messages")).set("X-Device-Id", dev).call().unwrap().into_json().unwrap() };

    // a message to the DM, and the answer
    let req = MessageReq { device_id: "device-sam-0001".into(), text: "Can I pick the lock?".into(), read: false };
    let v: MessagesView = ureq::post(&format!("{base}/api/player/messages")).send_json(&req).unwrap().into_json().unwrap();
    assert_eq!((v.messages.len(), v.party.len(), v.whispers), (1, 2, true));
    assert_eq!(world.read().unwrap().unread_by_dm("thia"), 1);
    world.write().unwrap().send_message("thia", true, "Roll for it.").unwrap();
    assert_eq!(get("device-sam-0001").unread(), 1);
    assert!(get("device-kim-0002").messages.is_empty(), "someone else's");
    let read = MessageReq { device_id: "device-sam-0001".into(), read: true, ..Default::default() };
    let v: MessagesView = ureq::post(&format!("{base}/api/player/messages")).send_json(&read).unwrap().into_json().unwrap();
    assert_eq!(v.unread(), 0);
    // writing as someone else's device isn't possible
    let fake = MessageReq { device_id: "device-nobody-09".into(), text: "hi".into(), read: false };
    assert_ne!(status(ureq::post(&format!("{base}/api/player/messages")).send_json(&fake)), 200);

    // a whisper: nothing is heard until it is rolled for
    let wreq = WhisperReq { device_id: "device-sam-0001".into(), to: WhisperTo::Characters { ids: vec!["borin".into()] }, text: "The mill, at dawn.".into(), cancel: None };
    let ask: u64 = ureq::post(&format!("{base}/api/player/whisper")).send_json(&wreq).unwrap().into_json().unwrap();
    let asks: Vec<AskView> = ureq::get(&format!("{base}/api/player/asks")).set("X-Device-Id", "device-sam-0001").call().unwrap().into_json().unwrap();
    assert!(asks.len() == 1 && asks[0].whisper && asks[0].id == ask);
    assert!(get("device-kim-0002").messages.is_empty());
    // rolled with the player's own die: 10
    let roll = AskReq { device_id: "device-sam-0001".into(), id: ask, dice: Some(vec![10]), mode: None, ..Default::default() };
    assert_eq!(status(ureq::post(&format!("{base}/api/player/asks")).send_json(&roll)), 200);
    let borin = get("device-kim-0002");
    assert_eq!((borin.messages[0].kind, borin.messages[0].text.as_str()), (Kind::Whisper, "The mill, at dawn."));
    // Al (passive Perception 15) beats a 10 by 5
    assert_eq!(get("device-lee-0003").messages[0].kind, Kind::Whisper);
    // and the table never saw the roll
    let table: Vec<dnd_core::TableEntry> = ureq::get(&format!("{base}/api/player/table")).call().unwrap().into_json().unwrap();
    assert!(table.iter().all(|e| !e.text.contains("Stealth") && !e.text.contains("mill")));

    // one taken back before the roll
    let ask: u64 = ureq::post(&format!("{base}/api/player/whisper")).send_json(&WhisperReq { to: WhisperTo::Party, ..wreq.clone() }).unwrap().into_json().unwrap();
    let back = WhisperReq { device_id: "device-sam-0001".into(), cancel: Some(ask), ..Default::default() };
    assert_eq!(status(ureq::post(&format!("{base}/api/player/whisper")).send_json(&back)), 200);
    assert_eq!(status(ureq::post(&format!("{base}/api/player/whisper")).send_json(&back)), 409);
    assert_eq!(world.read().unwrap().campaign.post.whispers.len(), 1);
}
