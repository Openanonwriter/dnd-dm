//! A tarot card drawn for a character over the wire: the player app gets
//! its picture, and no other card of the deck.

use dnd_core::model::*;
use dnd_core::tarot::{DeckFile, TarotCard};
use dnd_core::World;
use dnd_player::client::{Client, Cmd, Evt};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

fn picture(c: &Client, id: &str) -> Vec<u8> {
    c.tx.send(Cmd::TarotPicture(id.into())).unwrap();
    let end = Instant::now() + Duration::from_secs(10);
    while Instant::now() < end {
        if let Ok(Evt::TarotPicture { id: got, bytes }) = c.rx.recv_timeout(Duration::from_millis(200)) {
            if got == id {
                return bytes;
            }
        }
    }
    panic!("timed out waiting for the picture of {id}");
}

#[test]
fn a_player_gets_the_picture_of_their_fated_card_only() {
    let dir = std::env::temp_dir().join(format!("dnd_tarot_wire_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("fool.jpg"), b"the fool's picture").unwrap();
    std::fs::write(dir.join("moon.jpg"), b"the moon's picture").unwrap();
    let card = |id: &str, image: &str| TarotCard { id: id.into(), name: id.into(), arcana: "major".into(), image: image.into(), ..Default::default() };
    let mut w = World::default();
    w.library.tarot.add(DeckFile { cards: vec![card("the_fool", "fool.jpg"), card("the_moon", "moon.jpg")], ..Default::default() }, &dir, "Book");
    let mut ann = Character::new("ann", "Ann");
    ann.fated_tarot.push("the_fool".into());
    w.campaign.characters.push(ann);
    let world = Arc::new(RwLock::new(w));
    let server = dnd_server::start_local(world.clone(), 0).unwrap();
    let url = format!("http://127.0.0.1:{}", server.addr.port());

    let c = Client::spawn(egui::Context::default());
    c.tx.send(Cmd::Connect { url: url.clone(), code: String::new(), device_id: "device-ann-0001".into(), name: "Ann".into() }).unwrap();
    assert_eq!(picture(&c, "the_fool"), b"the fool's picture");
    assert!(picture(&c, "the_moon").is_empty(), "a card nobody drew stays the DM's");
    assert!(picture(&c, "nothing").is_empty());
    let resp = ureq::get(&format!("{url}/api/player/tarot/the_fool")).call().unwrap();
    assert_eq!(resp.content_type(), "image/jpeg");
    let _ = std::fs::remove_dir_all(dir);
}
