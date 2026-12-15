//! Tokens on the map are drawn with the picture matching them, in the
//! campaign's token style; players get a token's picture only while that
//! token is on their map and in sight.

use dnd_core::model::{Combatant, CombatantKind, TokenStyle};
use dnd_core::view::Viewer;
use dnd_core::World;
use std::sync::{Arc, RwLock};

fn creature(id: &str, name: &str, template: &str, x: i32) -> Combatant {
    Combatant {
        id: id.into(),
        name: name.into(),
        kind: if template.is_empty() { CombatantKind::Custom } else { CombatantKind::Creature { template: template.into() } },
        hp: 10,
        hp_max: 10,
        size: "Medium".into(),
        pos: Some(dnd_core::grid::Pos { x, y: 2 }),
        visible: true,
        ..Default::default()
    }
}

#[test]
fn tokens_find_their_pictures_and_players_get_only_those_in_sight() {
    let dir = std::env::temp_dir().join(format!("dnd_token_pictures_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let book = dir.join("moth_book");
    std::fs::create_dir_all(book.join("tokens").join("circle")).unwrap();
    std::fs::create_dir_all(book.join("tokens").join("top_down")).unwrap();
    std::fs::create_dir_all(book.join("creatures")).unwrap();
    std::fs::write(book.join("creatures").join("bat_hound.toml"), "id = \"bat_hound\"\nname = \"Bat Hound\"\n").unwrap();
    std::fs::write(book.join("tokens").join("circle").join("C_Bat Hound_Medium.webp"), b"round hound").unwrap();
    std::fs::write(book.join("tokens").join("top_down").join("TD_Bat_Hound_medium_monstrosity.webp"), b"hound from above").unwrap();
    std::fs::write(book.join("tokens").join("circle").join("C_Ghost_Medium.webp"), b"ghost").unwrap();
    let mut w = World::default();
    w.library = dnd_core::Library::load_packs(&[book.clone()]);
    assert!(w.library.warnings.is_empty(), "{:?}", w.library.warnings);
    w.campaign.map = dnd_core::model::MapState::new("Field".to_string(), 12, 6);
    let mut hidden = creature("g", "Ghost", "", 8);
    hidden.visible = false;
    let mut chosen = creature("c", "Cultist", "", 6);
    chosen.token = Some("c_ghost_medium".into());
    let mut plain = creature("p", "Bat Hound 3", "bat_hound", 10);
    plain.token = Some(String::new());
    w.campaign.encounter.combatants = vec![creature("h", "Bat Hound 2", "bat_hound", 2), hidden, chosen, plain];

    // circle by default; top-down when the campaign says so; chosen and
    // figure tokens stay as the DM set them
    let pic = |w: &World, id: &str| w.map_view(&Viewer::Dm).tokens.iter().find(|t| t.id == id).map(|t| (t.picture.clone(), t.top_down)).unwrap();
    assert_eq!(pic(&w, "h"), ("c_bat_hound_medium".to_string(), false));
    assert_eq!(pic(&w, "g"), ("c_ghost_medium".to_string(), false), "matched by its name");
    assert_eq!(pic(&w, "c"), ("c_ghost_medium".to_string(), false), "chosen by the DM");
    assert_eq!(pic(&w, "p"), (String::new(), false), "a drawn figure, chosen");
    w.campaign.settings.token_style = TokenStyle::TopDown;
    assert_eq!(pic(&w, "h"), ("td_bat_hound_medium_monstrosity".to_string(), true));
    assert_eq!(pic(&w, "g"), ("c_ghost_medium".to_string(), false), "only a circle one: that one");
    w.campaign.settings.token_style = TokenStyle::Figures;
    assert_eq!(pic(&w, "h"), (String::new(), false));
    assert_eq!(pic(&w, "c"), ("c_ghost_medium".to_string(), false), "a chosen token stays");
    w.campaign.settings.token_style = TokenStyle::Circle;

    // the server: a token in sight, yes; a hidden one's, or one not on the map, no
    w.campaign.encounter.combatants.retain(|c| c.id != "c");
    let server = dnd_server::start_local(Arc::new(RwLock::new(w)), 0).unwrap();
    let url = format!("http://127.0.0.1:{}/api/player/token", server.addr.port());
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
    assert_eq!(get("c_bat_hound_medium"), Ok(b"round hound".to_vec()));
    assert_eq!(get("c_ghost_medium"), Err(404), "the ghost is hidden from players");
    assert_eq!(get("td_bat_hound_medium_monstrosity"), Err(404), "not the picture any token uses");
    assert_eq!(get("nothing"), Err(404));
    let _ = std::fs::remove_dir_all(dir);
}
