//! A book's tarot deck: cards load from `tarot/`, never as content; a card
//! drawn for a character in a Fated Tarot Reading shows on their sheet with
//! the reader's words but not the reward; players can't give themselves one.

use dnd_core::model::*;
use dnd_core::{derive, Library};
use std::path::PathBuf;

fn content_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content")
}

fn library_with_deck(tag: &str) -> (Library, PathBuf) {
    let dir = std::env::temp_dir().join(format!("dnd_tarot_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("tarot/cards")).unwrap();
    std::fs::write(dir.join("pack.toml"), "name = \"Moon Book\"\nsetting = \"Crooked Moon\"\n").unwrap();
    std::fs::write(dir.join("tarot/cards/major_00.jpg"), b"picture").unwrap();
    std::fs::write(
        dir.join("tarot/deck.toml"),
        r#"name = "Moon Tarot"
[[suits]]
name = "Cups"
description = "Vessels."
[[cards]]
id = "the_fool"
name = "The Fool"
arcana = "major"
number = 0
figure = "The Wanderer"
image = "cards/major_00.jpg"
meaning = "New beginnings."
upright = "Say yes."
reversed = "Be careful."
fated_roll = 17
fated_reading = "Ah, the Fool!"
fated_reward = "If The Fool is drawn, a tin flute turns up by the road."
fated_item = "tin_flute"
[[cards]]
id = "ace_of_cups"
name = "Ace of Cups"
arcana = "minor"
suit = "Cups"
number = 1
upright = "New love."
reversed = "Spilled."
"#,
    )
    .unwrap();
    let lib = Library::load_packs(&[content_dir(), dir.clone()]);
    (lib, dir)
}

fn fighter(id: &str) -> Character {
    let mut ch = Character::new(id, "Vex");
    ch.species = "human".into();
    ch.classes = vec![ClassLevel { class: "fighter".into(), level: 1, ..Default::default() }];
    ch.base_abilities = Abilities { str: 15, dex: 13, con: 14, int: 10, wis: 12, cha: 8 };
    ch
}

#[test]
fn a_fated_card_shows_on_the_sheet_without_its_reward() {
    let (lib, dir) = library_with_deck("sheet");
    assert!(lib.warnings.is_empty(), "{:#?}", lib.warnings);
    let deck = &lib.tarot;
    assert_eq!((deck.name.as_str(), deck.book.as_str(), deck.cards.len()), ("Moon Tarot", "Moon Book", 2));
    assert_eq!(deck.card("the_fool").unwrap().image_path.as_deref(), Some(dir.join("tarot").join("cards/major_00.jpg").as_path()));
    assert_eq!(deck.fated_roll(17).unwrap().id, "the_fool");
    assert_eq!(deck.majors().count(), 1);
    assert_eq!(lib.count(Kind::Item) > 0, true, "the deck is not content: nothing else changes");

    let mut ch = fighter("vex");
    ch.fated_tarot.push("the_fool".into());
    let sheet = derive(&ch, &lib);
    assert!(sheet.warnings.is_empty(), "{:?}", sheet.warnings);
    let line = sheet.features.iter().find(|f| f.name == "Fated Tarot: The Fool").expect("on the sheet");
    assert_eq!(line.source, "Fated Tarot Reading");
    assert!(line.description.contains("The Wanderer") && line.description.contains("Ah, the Fool!"), "{}", line.description);
    assert!(!line.description.contains("Whistle"), "the reward is the DM's: {}", line.description);

    ch.fated_tarot.push("gone".into());
    assert!(derive(&ch, &lib).warnings.iter().any(|w| w.contains("unknown tarot card 'gone'")));
    let back: Character = toml::from_str(&toml::to_string(&ch).unwrap()).unwrap();
    assert_eq!(back.fated_tarot, ch.fated_tarot, "kept when saved");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_player_upload_cannot_give_itself_a_fated_card() {
    let (lib, dir) = library_with_deck("upload");
    let mut up = fighter("");
    up.ability_method = "standard_array".into();
    up.fated_tarot = vec!["the_fool".into()];
    let cx = dnd_core::builder::UploadContext { start_level: 1, ..Default::default() };
    let ch = dnd_core::builder::prepare_player_character(&lib, &Campaign::default(), "Sam", &up, &cx).expect("a valid upload");
    assert!(ch.fated_tarot.is_empty(), "only the DM draws a fated card");
    let _ = std::fs::remove_dir_all(dir);
}
