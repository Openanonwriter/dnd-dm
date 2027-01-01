//! What the DM shares, asks for and is told stays between them and one player.

use dnd_core::api::{PlayerPatch, RegisterReq};
use dnd_core::asks::{AskReq, AskView, Asking};
use dnd_core::campaign_files::Knows;
use dnd_core::journal::JournalInfo;
use dnd_core::setting::{Alias, Entity, Setting};
use dnd_core::{Character, TableEntry, World};
use std::sync::{Arc, RwLock};

const SAM: &str = "device-sam-0001";
const KIM: &str = "device-kim-0001";

#[test]
fn each_player_gets_only_their_own() {
    let dir = std::env::temp_dir().join(format!("dnd-player-shared-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("reach/pictures")).unwrap();
    std::fs::write(dir.join("reach/pictures/npc_hag.png"), b"picture").unwrap();
    let mut w = World::new(Vec::new());
    w.settings_dir = Some(dir.clone());
    w.campaign.setting = "reach".into();
    for (id, name) in [("bo", "Bo"), ("al", "Al")] {
        w.campaign.characters.push(Character::new(id, name));
    }
    let hag = Entity { id: "npc_hag".into(), kind: "npc".into(), name: "The Hag".into(), dm_notes: "Weak to salt.".into(), image: "pictures/npc_hag.png".into(), aliases: vec![Alias { id: "a1".into(), name: "Old Marta".into(), told: "Sells herbs.".into(), ..Default::default() }], ..Default::default() };
    let file = w.campaign.add_entry(&hag);
    let mut s = Setting::new("Reach");
    s.entities.push(hag);
    w.setting = Some(s);
    w.campaign.files[0].knows = Knows::Alias("a1".into());
    let world = Arc::new(RwLock::new(w));
    let server = dnd_server::start_local(world.clone(), 0).unwrap();
    let url = format!("http://127.0.0.1:{}", server.addr.port());
    for (dev, name, ch) in [(SAM, "Sam", "bo"), (KIM, "Kim", "al")] {
        ureq::post(&format!("{url}/api/player/register")).send_json(RegisterReq { device_id: dev.into(), name: name.into() }).unwrap();
        world.write().unwrap().campaign.assign_device(dev, Some(ch));
    }
    let get = |path: &str, dev: &str| ureq::get(&format!("{url}{path}")).set("X-Device-Id", dev).call().map(|r| r.into_string().unwrap()).unwrap_or_default();

    // an alias for Sam, with its picture
    world.write().unwrap().share_file(&file, Some(vec!["bo".into()]), true).unwrap();
    let raw = get("/api/player/journal", SAM);
    assert!(raw.contains("Old Marta") && !raw.to_lowercase().contains("hag") && !raw.contains("salt"), "{raw}");
    let info: JournalInfo = serde_json::from_str(&raw).unwrap();
    let picture = format!("/api/player/given/{}/picture", info.given[0].id);
    assert_eq!((get(&picture, SAM).as_str(), get(&picture, KIM).as_str(), get(&picture, "nobody").as_str()), ("picture", "", ""));
    let kims: JournalInfo = serde_json::from_str(&get("/api/player/journal", KIM)).unwrap();
    assert!(kims.given.is_empty() && get("/api/player/journal", "nobody").is_empty());

    // what Sam writes is for Sam and the DM
    let mut c: Character = serde_json::from_str(&get("/api/player/characters/bo", SAM)).unwrap();
    let was = c.clone();
    c.notes = "My own secret.".into();
    c.journal.write_on(&info.given[0], "I don't trust her.");
    ureq::request("PATCH", &format!("{url}/api/player/characters/bo")).set("X-Device-Id", SAM).send_json(PlayerPatch::diff(&was, &c)).unwrap();
    assert!(get("/api/player/characters/bo", SAM).contains("trust her"));
    for path in ["/api/player/characters/bo", "/api/characters/bo"] {
        let theirs = get(path, KIM);
        assert!(theirs.contains("\"Bo\"") && !theirs.contains("trust her") && !theirs.contains("own secret"), "{theirs}");
    }
    assert_eq!(world.read().unwrap().campaign.character("bo").unwrap().journal.on(&info.given[0].id), "I don't trust her.");
    assert!(world.read().unwrap().setting.as_ref().unwrap().entities[0].campaign_notes.is_empty(), "and goes nowhere else");

    // a roll asked of Sam alone
    world.write().unwrap().ask_for_roll(&["bo".to_string()], &Asking { roll: "save:dex".into(), dc: Some(15), ..Default::default() });
    let asks: Vec<AskView> = serde_json::from_str(&get("/api/player/asks", SAM)).unwrap();
    assert!(asks.len() == 1 && asks[0].dc.is_none() && get("/api/player/asks", KIM) == "[]");
    let roll = |dev: &str| match ureq::post(&format!("{url}/api/player/asks")).send_json(AskReq { device_id: dev.into(), id: asks[0].id, dice: None, mode: None, ..Default::default() }) {
        Ok(r) => r.status(),
        Err(ureq::Error::Status(c, _)) => c,
        Err(e) => panic!("{e}"),
    };
    assert_eq!((roll(KIM), roll(SAM), roll(SAM)), (409, 200, 409));
    let table: Vec<TableEntry> = serde_json::from_str(&get("/api/player/table", KIM)).unwrap();
    assert!(table.iter().any(|e| e.who == "Bo" && e.text.contains("Dexterity save")) && table.iter().all(|e| !e.text.contains("DC") && e.dm_text.is_empty()));
    let _ = std::fs::remove_dir_all(&dir);
}
