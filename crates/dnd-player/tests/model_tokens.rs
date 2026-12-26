//! A creature or character with a painted 3D model stands on the map as it:
//! the map names the model's facing pictures once the DM app has made them,
//! and players get those pictures (never the model) only for a token in sight.

use dnd_core::model::{Combatant, CombatantKind};
use dnd_core::view::Viewer;
use dnd_core::World;
use std::sync::{Arc, RwLock};

fn creature(id: &str, template: &str, x: i32, visible: bool) -> Combatant {
    Combatant {
        id: id.into(),
        name: id.into(),
        kind: CombatantKind::Creature { template: template.into() },
        hp: 10,
        hp_max: 10,
        size: "Medium".into(),
        pos: Some(dnd_core::grid::Pos { x, y: 2 }),
        visible,
        ..Default::default()
    }
}

#[test]
fn models_stand_on_the_map_and_players_get_only_their_pictures() {
    let dir = std::env::temp_dir().join(format!("dnd_model_tokens_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let book = dir.join("moth_book");
    let cr = book.join("creatures");
    std::fs::create_dir_all(&cr).unwrap();
    std::fs::write(cr.join("hound.toml"), "id = \"hound\"\nname = \"Hound\"\n[model]\nfile = \"hound.stl\"\ntip = 1\n").unwrap();
    std::fs::write(cr.join("ghost.toml"), "id = \"ghost\"\nname = \"Ghost\"\n[model]\nfile = \"ghost.stl\"\n").unwrap();
    std::fs::write(cr.join("rat.toml"), "id = \"rat\"\nname = \"Rat\"\n").unwrap();
    for m in ["hound", "ghost"] {
        std::fs::write(cr.join(format!("{m}.stl")), b"solid model").unwrap();
    }
    let mut w = World { library: dnd_core::Library::load_packs(std::slice::from_ref(&book)), ..Default::default() };
    assert!(w.library.warnings.is_empty(), "{:?}", w.library.warnings);
    w.campaign.map = dnd_core::model::MapState::new("Field".to_string(), 12, 6);
    w.campaign.encounter.combatants = vec![creature("h1", "hound", 2, true), creature("h2", "hound", 4, true), creature("g", "ghost", 6, false), creature("r", "rat", 8, true)];

    // the DM app is asked to make pictures of each model on the map, once
    let wanted: Vec<_> = w.models_on_map().into_iter().map(|(p, m)| (p.file_name().unwrap().to_string_lossy().into_owned(), m.tip)).collect();
    assert_eq!(wanted, vec![("hound.stl".to_string(), 1), ("ghost.stl".to_string(), 0)]);

    // until they are made, the tokens are as before
    let key = |w: &World, id: &str| w.map_view(&Viewer::Dm).tokens.iter().find(|t| t.id == id).unwrap().model.clone();
    assert_eq!(key(&w, "h1"), "");
    std::fs::write(cr.join("hound.facings.png"), b"hound every way").unwrap();
    std::fs::write(cr.join("ghost.facings.png"), b"ghost every way").unwrap();
    let hound = key(&w, "h1");
    assert!(!hound.is_empty());
    assert_eq!(key(&w, "h2"), hound, "the same model, the same pictures");
    assert_ne!(key(&w, "g"), hound);
    assert_eq!(key(&w, "r"), "", "no model");

    // made again (painted since), they are named anew so apps fetch them again
    std::thread::sleep(std::time::Duration::from_millis(30));
    std::fs::write(cr.join("hound.facings.png"), b"hound every way").unwrap();
    let hound2 = key(&w, "h1");
    assert_ne!(hound2, hound);

    // the DM's switch turns them off, for everyone
    w.campaign.settings.model_tokens = false;
    assert_eq!(key(&w, "h1"), "");
    assert!(w.models_on_map().is_empty());
    w.campaign.settings.model_tokens = true;
    let ghost = key(&w, "g");

    let server = dnd_server::start_local(Arc::new(RwLock::new(w)), 0).unwrap();
    let url = format!("http://127.0.0.1:{}/api/player/model", server.addr.port());
    let get = |key: &str| -> Result<Vec<u8>, u16> {
        match ureq::get(&format!("{url}/{key}")).call() {
            Ok(r) => {
                let mut b = Vec::new();
                std::io::Read::read_to_end(&mut r.into_reader(), &mut b).unwrap();
                Ok(b)
            }
            Err(e) => Err(e.into_response().map(|r| r.status()).unwrap_or(0)),
        }
    };
    assert_eq!(get(&hound2), Ok(b"hound every way".to_vec()));
    assert_eq!(get(&hound), Err(404), "pictures as they were before");
    assert_eq!(get(&ghost), Err(404), "the ghost is hidden from players");
    assert_eq!(get("hound.stl"), Err(404), "never the model");
    assert_eq!(get("nothing"), Err(404));
    let _ = std::fs::remove_dir_all(dir);
}
