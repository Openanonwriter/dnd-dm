//! A book's encounter cards load with the packs, and a setting entry keeps
//! its picture.

use dnd_core::Library;

#[test]
fn a_books_encounter_cards_load() {
    let dir = std::env::temp_dir().join(format!("dnd_encounter_cards_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let book = dir.join("Optional").join("moth_book");
    std::fs::create_dir_all(book.join("encounter_cards")).unwrap();
    std::fs::write(book.join("pack.toml"), "name = \"Moth Book\"\n").unwrap();
    std::fs::write(
        book.join("encounter_cards").join("deck.toml"),
        r#"
name = "Road Encounters"
description = "Draw one when the party travels."

[[cards]]
name = "Moths at the Lamp"
difficulty = "Easy"
setup = "A cloud of moths circles a lantern."
foes = [{ level = 1, name = "Wolf", creature = "wolf", count = "party" }]
items = ["moth_lantern"]
"#,
    )
    .unwrap();
    std::fs::write(book.join("encounter_cards").join("broken.toml"), "cards = 3").unwrap();
    let lib = Library::load_packs(&[dir.clone()]);
    let d = &lib.encounter_cards;
    assert_eq!(d.name, "Road Encounters");
    assert_eq!(d.book, "Moth Book");
    let c = d.card("moths_at_the_lamp").expect("the card, its id made from the name");
    assert_eq!(c.foes_for(9)[0].count, "party");
    assert!(lib.warnings.iter().any(|w| w.contains("broken.toml")), "a bad file warns: {:?}", lib.warnings);
    assert!(lib.creatures.is_empty(), "the cards aren't content of a kind");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_setting_entry_keeps_its_picture() {
    let e: dnd_core::setting::Entity = toml::from_str("id = \"npc-alda\"\ntype = \"npc\"\nname = \"Alda\"\nimage = \"pictures/npc-alda.jpg\"\n").unwrap();
    assert_eq!(e.image, "pictures/npc-alda.jpg");
    assert!(toml::to_string(&e).unwrap().contains("image = \"pictures/npc-alda.jpg\""));
    let none: dnd_core::setting::Entity = toml::from_str("id = \"a\"\ntype = \"npc\"\nname = \"A\"\n").unwrap();
    assert!(!toml::to_string(&none).unwrap().contains("image"));
}
