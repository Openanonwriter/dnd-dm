//! The picture under the map the party is on reaches the players.

use dnd_core::World;
use std::sync::{Arc, RwLock};

#[test]
fn the_maps_picture_reaches_the_players() {
    let dir = std::env::temp_dir().join(format!("dnd_map_picture_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let picture = dir.join("cellar.png");
    std::fs::write(&picture, b"the cellar").unwrap();
    let world = Arc::new(RwLock::new(World::default()));
    let server = dnd_server::start_local(world.clone(), 0).unwrap();
    let url = format!("http://127.0.0.1:{}", server.addr.port());

    // no picture yet
    assert_eq!(ureq::get(&format!("{url}/api/player/map/picture")).call().unwrap_err().into_response().map(|r| r.status()), Some(404));

    world.write().unwrap().campaign.map.image = picture.display().to_string();
    let resp = ureq::get(&format!("{url}/api/player/map/picture")).call().unwrap();
    assert_eq!(resp.content_type(), "image/png");
    let mut bytes = Vec::new();
    std::io::Read::read_to_end(&mut resp.into_reader(), &mut bytes).unwrap();
    assert_eq!(bytes, b"the cellar");
    let _ = std::fs::remove_dir_all(dir);
}
