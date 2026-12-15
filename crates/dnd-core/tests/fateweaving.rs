//! A book's Threads of Fate load with its packs, reach players without
//! their touchpoints, and stay out while the player has the book off.

use dnd_core::Library;

#[test]
fn a_books_threads_of_fate_stay_with_their_book() {
    let dir = std::env::temp_dir().join(format!("dnd_fateweaving_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let book = dir.join("Optional").join("moth_book");
    std::fs::create_dir_all(book.join("fateweaving").join("symbols")).unwrap();
    std::fs::write(book.join("pack.toml"), "name = \"Moth Book\"\noptional = true\n").unwrap();
    std::fs::write(book.join("fateweaving").join("symbols").join("lantern.png"), b"png").unwrap();
    std::fs::write(
        book.join("fateweaving").join("threads.toml"),
        r#"
name = "Fateweaving"
[[stages]]
id = "incitement"
name = "Incitement"
placement = "On the road (chapter 1)."
reward = "inspiration"

[[stages]]
id = "confrontation"
name = "Confrontation"
reward = "ability_increase"

[[threads]]
name = "Thread of the Lantern"
symbol = "symbols/lantern.png"
goal = "Find the light."

[[threads.touchpoints]]
stage = "incitement"
page = "page 3"
text = "The lantern gutters."
"#,
    )
    .unwrap();
    let lib = Library::load_packs(&[dir.clone()]);
    assert!(lib.warnings.is_empty(), "{:?}", lib.warnings);
    let fw = &lib.fateweaving;
    assert_eq!(fw.book, "Moth Book");
    let t = fw.thread("thread_of_the_lantern").expect("an id made from the name");
    assert!(t.symbol_path.as_ref().unwrap().is_file());
    assert_eq!(t.touchpoint("incitement").unwrap().page, "page 3");

    let o = dnd_core::builder::builder_options(&lib, 1);
    assert_eq!(o.fateweaving_book, "Moth Book");
    let seen = o.fateweaving.thread("thread_of_the_lantern").unwrap();
    assert!(seen.touchpoints.is_empty(), "the touchpoints stay with the DM");
    assert!(o.fateweaving.stages.iter().all(|s| s.placement.is_empty()));
    assert!(!toml::to_string(&o).unwrap().contains("gutters"));
    assert!(o.optional_books().contains("Moth Book"));
    assert!(o.with_books(&[]).fateweaving.is_empty(), "hidden until the book is on");
    assert!(!o.with_books(&["Moth Book".into()]).fateweaving.is_empty());

    // the Confrontation's +2 may take the score past 20, up to 24
    let mut ch = dnd_core::model::Character::new("ann", "Ann");
    ch.base_abilities.str = 20;
    ch.fate = Some(dnd_core::fateweaving::Fate { thread: t.id.clone(), ability: "str".into(), ..Default::default() });
    let sheet = dnd_core::sheet::derive(&ch, &lib);
    assert_eq!(sheet.abilities.str, 22);
    let _ = std::fs::remove_dir_all(dir);
}
