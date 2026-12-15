//! A book's own decks, tables and lists: they load from an `extras/`
//! folder, roll and draw, and reach players only when not DM only, without
//! their DM notes, and only while their book is on.

use dnd_core::model::{Entry, ExtraMode, Kind};
use dnd_core::Library;

#[test]
fn a_books_extras_load_roll_and_stay_with_their_book() {
    let dir = std::env::temp_dir().join(format!("dnd_extras_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let book = dir.join("Optional").join("moth_book");
    std::fs::create_dir_all(book.join("extras")).unwrap();
    std::fs::write(book.join("pack.toml"), "name = \"Moth Book\"\noptional = true\n").unwrap();
    std::fs::write(
        book.join("extras").join("madness.toml"),
        r#"
id = "madness"
name = "Madness Table"
mode = "table"
picture = "madness.png"

[[rows]]
name = "Whispers"
roll = "1-3"
text = "You hear the moths."
dm_notes = "The moths are real."

[[rows]]
name = "Laughter"
roll = "4–6"
picture = "madness_laughter.jpg"
"#,
    )
    .unwrap();
    std::fs::write(book.join("extras").join("secrets.toml"), "id = \"secrets\"\nname = \"Secrets\"\nhidden = true\n[[rows]]\nname = \"The queen\"\n").unwrap();
    let lib = Library::load_packs(&[dir.clone()]);
    assert!(lib.warnings.is_empty(), "{:?}", lib.warnings);
    let x = &lib.extras["madness"];
    assert_eq!((x.mode, x.table_die().as_str()), (ExtraMode::Table, "1d6"));
    assert_eq!(x.entry_for_roll(2), Some(0));
    assert_eq!(x.entry_for_roll(5), Some(1), "an en dash range works too");
    assert_eq!(x.entry_for_roll(7), None);
    assert_eq!(lib.get(Kind::Extra, "madness").map(|e| e.picture().to_string()), Some("madness.png".into()));
    assert_eq!(Kind::from_folder("extras"), Some(Kind::Extra));
    assert!(dnd_core::describe::describe(&lib, Kind::Extra, "madness").unwrap().contains("1-3. Whispers"));

    let o = dnd_core::builder::builder_options(&lib, 1);
    assert_eq!(o.extras.len(), 1, "a DM-only extra stays with the DM");
    assert!(o.extras[0].entries.iter().all(|e| e.dm_notes.is_empty()), "DM notes never reach players");
    assert_eq!(o.optional_book(Kind::Extra, "madness"), "Moth Book");
    assert!(o.with_books(&[]).extras.is_empty(), "hidden until the book is on");
    assert_eq!(o.with_books(&["Moth Book".into()]).extras.len(), 1);
    assert!(dnd_core::builder::library_from_options(&o).extras.contains_key("madness"));

    // a new extra written from the starter file reads back
    let t = dnd_core::library::template(Kind::Extra, "omens", "Omens");
    let Entry::Extra(new) = dnd_core::library::parse_entry(Kind::Extra, &t).unwrap() else { panic!() };
    assert!(new.hidden && new.entries.len() == 2);
    let _ = std::fs::remove_dir_all(dir);
}
