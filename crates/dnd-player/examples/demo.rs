//! The player app against a little game running inside this same program:
//! a wizard and a fighter in a cellar with two goblins, the fight already on.
//! Nothing is opened to the network (the server listens on 127.0.0.1 only).
//!
//! ```text
//! cargo run --release -p dnd-player --example demo
//! ```
//! `DND_PLAYER_TAB` = stats, combat, spells, items, notes, map, dice opens
//! on that tab; `DND_PLAYER_SHOT=<file.bmp>` saves a picture and exits;
//! `DND_PLAYER_DEMO_FATE=<folder>` gives Thia a Thread of Fate from a
//! book's `fateweaving/` folder; `DND_PLAYER_DEMO_PACK=<folder>` adds a book's
//! extras and tokens; `DND_PLAYER_DEMO_HEIGHT` sets the window height.

#[path = "shared/cellar.rs"]
mod cellar;
use cellar::{world, DEVICE};
use std::sync::{Arc, RwLock};

fn main() -> eframe::Result {
    let mut w = world();
    // `DND_PLAYER_DEMO_FATE=<a book's fateweaving folder>`: Thia follows its
    // first thread, two stages along
    if let Some(dir) = std::env::var_os("DND_PLAYER_DEMO_FATE").map(std::path::PathBuf::from) {
        w.library.fateweaving.load_folder(&dir, "");
        let first = w.library.fateweaving.threads.first().map(|t| t.id.clone()).unwrap_or_default();
        let stages: Vec<String> = w.library.fateweaving.stages.iter().take(2).map(|s| s.id.clone()).collect();
        if let Some(c) = w.campaign.character_mut("thia") {
            c.fate = Some(dnd_core::fateweaving::Fate { thread: first, done: stages, personalization: "My grandmother's lullaby.".into(), bless: true, ..Default::default() });
        }
    }
    // `DND_PLAYER_DEMO_PACK=<a book's folder>`: its extras join the game
    if let Some(dir) = std::env::var_os("DND_PLAYER_DEMO_PACK").map(std::path::PathBuf::from) {
        let pack = dnd_core::Library::load_packs(&[dir]);
        for (id, x) in &pack.extras {
            let source = pack.source_of(dnd_core::Kind::Extra, id).cloned();
            w.library.insert(dnd_core::Entry::Extra(x.clone()), source);
        }
        // and its tokens, for the creatures on the map
        w.library.tokens.extend(pack.tokens.clone());
    }
    let world = Arc::new(RwLock::new(w));
    let server = dnd_server::start_local(world.clone(), 0).expect("server");
    let data_dir = std::env::temp_dir().join(format!("dnd-player-demo-{}", std::process::id()));
    let store = dnd_player::store::Store::new(data_dir.clone());
    store.save_config(&dnd_player::store::Config {
        server_url: format!("http://127.0.0.1:{}", server.addr.port()),
        player_name: "Demo player".into(),
        device_id: DEVICE.into(),
        character_id: "thia".into(),
        ..Default::default()
    });
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([430.0, std::env::var("DND_PLAYER_DEMO_HEIGHT").ok().and_then(|h| h.parse().ok()).unwrap_or(880.0)]).with_title("dnd-player demo"),
        ..Default::default()
    };
    let r = eframe::run_native("dnd-player demo", options, Box::new(move |cc| Ok(Box::new(dnd_player::PlayerApp::new(cc, data_dir)))));
    drop(server);
    r
}
