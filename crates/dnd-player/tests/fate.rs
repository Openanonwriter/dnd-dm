//! A player picks a free Thread of Fate, writes their answer and spends a
//! Twist; they can't take another character's thread, start over, or give
//! themselves rewards.

use dnd_core::api::PlayerPatch;
use dnd_core::fateweaving::{Fate, FatePatch};
use dnd_core::model::Character;
use dnd_core::World;
use std::sync::{Arc, RwLock};

fn patch(url: &str, id: &str, p: &PlayerPatch) -> Character {
    ureq::patch(&format!("{url}/api/player/characters/{id}")).send_json(serde_json::to_value(p).unwrap()).unwrap().into_json().unwrap()
}

#[test]
fn players_follow_a_free_thread_and_only_spend_twists() {
    let mut w = World::default();
    w.campaign.settings.players_choose_character = true;
    let mut bea = Character::new("bea", "Bea");
    bea.fate = Some(Fate { thread: "rapture".into(), ..Default::default() });
    w.campaign.characters.push(Character::new("ann", "Ann"));
    w.campaign.characters.push(bea);
    let world = Arc::new(RwLock::new(w));
    let server = dnd_server::start_local(world.clone(), 0).unwrap();
    let url = format!("http://127.0.0.1:{}", server.addr.port());

    let taken: dnd_core::api::BuilderOptions = ureq::get(&format!("{url}/api/player/builder")).call().unwrap().into_json().unwrap();
    assert_eq!(taken.fateweaving_taken, vec!["rapture".to_string()]);

    let fate = |f: FatePatch| PlayerPatch { fate: Some(f), ..Default::default() };
    let ann = patch(&url, "ann", &fate(FatePatch { thread: Some("rapture".into()), ..Default::default() }));
    assert!(ann.fate.is_none(), "Bea follows it");
    let ann = patch(&url, "ann", &fate(FatePatch { thread: Some("kindred".into()), personalization: Some("my sister".into()), ..Default::default() }));
    assert_eq!(ann.fate.as_ref().map(|f| (f.thread.as_str(), f.personalization.as_str())), Some(("kindred", "my sister")));
    let ann = patch(&url, "ann", &fate(FatePatch { thread: Some("slaughter".into()), ..Default::default() }));
    assert_eq!(ann.fate.as_ref().unwrap().thread, "kindred", "a thread, once picked, is the DM's to change");

    // the DM gives a Twist; the player spends it, and only that
    world.write().unwrap().campaign.character_mut("ann").unwrap().fate.as_mut().unwrap().twists = 1;
    let mut before = ann.clone();
    before.fate.as_mut().unwrap().twists = 1;
    let mut after = before.clone();
    {
        let f = after.fate.as_mut().unwrap();
        f.twists = 0;
        f.done.push("climax".into());
        f.feat = "lucky".into();
    }
    let ann = patch(&url, "ann", &PlayerPatch::diff(&before, &after));
    let f = ann.fate.unwrap();
    assert_eq!((f.twists, f.done.len(), f.feat.as_str()), (0, 0, ""));
}

#[test]
fn a_threads_symbol_reaches_the_player_app() {
    let dir = std::env::temp_dir().join(format!("dnd_fate_symbol_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("symbols")).unwrap();
    let png = {
        let mut b = Vec::new();
        image::RgbaImage::from_pixel(4, 4, image::Rgba([200, 30, 30, 255])).write_to(&mut std::io::Cursor::new(&mut b), image::ImageFormat::Png).unwrap();
        b
    };
    std::fs::write(dir.join("symbols").join("kindred.png"), &png).unwrap();
    std::fs::write(dir.join("threads.toml"), "[[threads]]\nid = \"kindred\"\nname = \"Thread of Kindred\"\nsymbol = \"symbols/kindred.png\"\n").unwrap();
    let mut w = World::default();
    w.library.fateweaving.load_folder(&dir, "Moth Book");
    let server = dnd_server::start_local(Arc::new(RwLock::new(w)), 0).unwrap();
    let url = format!("http://127.0.0.1:{}", server.addr.port());
    assert_eq!(ureq::get(&format!("{url}/api/player/fate/nope")).call().unwrap_err().into_response().map(|r| r.status()), Some(404));

    let c = dnd_player::client::Client::spawn(egui::Context::default());
    c.tx.send(dnd_player::client::Cmd::Connect { url, code: String::new(), device_id: "device-ann-0001".into(), name: "Ann".into() }).unwrap();
    c.tx.send(dnd_player::client::Cmd::FateSymbol("kindred".into())).unwrap();
    let end = std::time::Instant::now() + std::time::Duration::from_secs(10);
    loop {
        assert!(std::time::Instant::now() < end, "timed out");
        if let Ok(dnd_player::client::Evt::TarotPicture { id, bytes }) = c.rx.recv_timeout(std::time::Duration::from_millis(200)) {
            if id == "fate:kindred" {
                assert_eq!(bytes, png);
                break;
            }
        }
    }
    let _ = std::fs::remove_dir_all(dir);
}
