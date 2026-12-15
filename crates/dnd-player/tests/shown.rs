//! A picture the DM shows the table (an NPC's portrait) reaches the player
//! app, and stops when the DM stops showing it.

use dnd_core::World;
use dnd_player::client::{Client, Cmd, Evt};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

fn wait<T>(c: &Client, mut f: impl FnMut(Evt) -> Option<T>) -> T {
    let end = Instant::now() + Duration::from_secs(10);
    while Instant::now() < end {
        if let Ok(e) = c.rx.recv_timeout(Duration::from_millis(200)) {
            if let Some(t) = f(e) {
                return t;
            }
        }
    }
    panic!("timed out");
}

#[test]
fn a_shown_portrait_reaches_the_players() {
    let dir = std::env::temp_dir().join(format!("dnd_shown_wire_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let portrait = dir.join("npc-alda.png");
    std::fs::write(&portrait, b"alda's portrait").unwrap();
    let world = Arc::new(RwLock::new(World::default()));
    let server = dnd_server::start_local(world.clone(), 0).unwrap();
    let url = format!("http://127.0.0.1:{}", server.addr.port());

    // nothing shown yet
    let none: Option<dnd_core::api::ShownInfo> = ureq::get(&format!("{url}/api/player/shown")).call().unwrap().into_json().unwrap();
    assert!(none.is_none());
    assert_eq!(ureq::get(&format!("{url}/api/player/shown/picture")).call().unwrap_err().into_response().map(|r| r.status()), Some(404));

    world.write().unwrap().show_picture(Some(("Alda Farnum".into(), portrait.clone())));
    let c = Client::spawn(egui::Context::default());
    c.tx.send(Cmd::Connect { url: url.clone(), code: String::new(), device_id: "device-ann-0001".into(), name: "Ann".into() }).unwrap();
    let info = wait(&c, |e| match e {
        Evt::Shown(Some(s)) => Some(s),
        _ => None,
    });
    assert_eq!(info.title, "Alda Farnum");
    c.tx.send(Cmd::ShownPicture(info.seq)).unwrap();
    let bytes = wait(&c, |e| match e {
        Evt::ShownPicture { seq, bytes } if seq == info.seq => Some(bytes),
        _ => None,
    });
    assert_eq!(bytes, b"alda's portrait");
    let resp = ureq::get(&format!("{url}/api/player/shown/picture")).call().unwrap();
    assert_eq!(resp.content_type(), "image/png");

    // a second picture is a new one; stopping takes it away
    world.write().unwrap().show_picture(Some(("Alda again".into(), portrait)));
    let again: Option<dnd_core::api::ShownInfo> = ureq::get(&format!("{url}/api/player/shown")).call().unwrap().into_json().unwrap();
    assert!(again.unwrap().seq > info.seq);
    // a picture shown without its name gives the players no title
    world.write().unwrap().show_picture(Some((String::new(), dir.join("npc-alda.png"))));
    let nameless: Option<dnd_core::api::ShownInfo> = ureq::get(&format!("{url}/api/player/shown")).call().unwrap().into_json().unwrap();
    assert_eq!(nameless.unwrap().title, "");
    world.write().unwrap().show_picture(None);
    let gone: Option<dnd_core::api::ShownInfo> = ureq::get(&format!("{url}/api/player/shown")).call().unwrap().into_json().unwrap();
    assert!(gone.is_none());
    let _ = std::fs::remove_dir_all(dir);
}
