//! Setting features: a book's own rules for characters (dark bargains,
//! curses). They load from `setting_features/`, the DM gives them, and they
//! work on the sheet like feats.

use dnd_core::model::*;
use dnd_core::{derive, Library};
use std::path::PathBuf;

fn content_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content")
}

/// The base pack plus a scratch book holding one setting feature.
fn library_with_bargain(tag: &str) -> (Library, PathBuf) {
    let dir = std::env::temp_dir().join(format!("dnd_sf_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("setting_features")).unwrap();
    std::fs::write(dir.join("pack.toml"), "name = \"Moon Book\"\nsetting = \"Crooked Moon\"\n").unwrap();
    std::fs::write(
        dir.join("setting_features/bargain_of_the_eye.toml"),
        r#"id = "bargain_of_the_eye"
name = "Bargain of the Eye"
category = "Dark Bargain"
description = "You see what others cannot."
cost = "Your reflection no longer shows in mirrors."
spells = ["detect_magic"]

[[modifiers]]
target = "save.wis"
op = "add"
value = "2"
"#,
    )
    .unwrap();
    // a token picture: read as a token, never as content
    std::fs::create_dir_all(dir.join("tokens/creatures")).unwrap();
    std::fs::write(dir.join("tokens/creatures/C_Dingpot_Tiny.png"), b"not really a png").unwrap();
    std::fs::write(dir.join("tokens/notes.toml"), "not = \"content\"").unwrap();
    let lib = Library::load_packs(&[content_dir(), dir.clone()]);
    (lib, dir)
}

#[test]
fn a_given_setting_feature_works_like_a_feat() {
    let (lib, dir) = library_with_bargain("sheet");
    assert!(lib.warnings.is_empty(), "{:#?}", lib.warnings);
    let sf = lib.setting_features.get("bargain_of_the_eye").expect("loaded from setting_features/");
    assert_eq!(sf.category_label(), "Dark Bargain");
    assert_eq!(lib.setting_of(Kind::SettingFeature, &sf.id), "Crooked Moon");
    assert_eq!(Kind::from_folder("setting_features"), Some(Kind::SettingFeature));
    assert_eq!(Kind::from_folder("setting_feature"), Some(Kind::SettingFeature));
    let tok = lib.tokens.get("c_dingpot_tiny").expect("the token is listed");
    assert_eq!((tok.group.as_str(), tok.size.as_str()), ("creatures", "Tiny"));
    assert_eq!(lib.tokens.len(), 1, "only pictures are tokens");

    let mut ch = Character::new("vex", "Vex");
    ch.species = "human".into();
    ch.classes = vec![ClassLevel { class: "fighter".into(), level: 1, ..Default::default() }];
    ch.base_abilities = Abilities { str: 15, dex: 13, con: 14, int: 10, wis: 12, cha: 8 };
    let before = derive(&ch, &lib);
    let wis = |s: &dnd_core::Sheet| s.saves.iter().find(|x| x.key == "wis").unwrap().bonus;

    ch.setting_features.push("bargain_of_the_eye".into());
    let after = derive(&ch, &lib);
    assert!(after.warnings.is_empty(), "{:?}", after.warnings);
    assert_eq!(wis(&after), wis(&before) + 2, "its modifier applies");
    assert!(after.spells_granted.iter().any(|s| s == "detect_magic"), "its spell is granted");
    let line = after.features.iter().find(|f| f.name == "Bargain of the Eye").expect("on the sheet");
    assert_eq!(line.source, "Dark Bargain", "listed under its category");
    assert!(line.description.contains("Cost: Your reflection"), "{}", line.description);

    // one the library doesn't have is a warning, not a crash
    ch.setting_features.push("gone".into());
    assert!(derive(&ch, &lib).warnings.iter().any(|w| w.contains("unknown setting feature 'gone'")));

    // it is kept when the character is saved and read back
    let text = toml::to_string(&ch).unwrap();
    let back: Character = toml::from_str(&text).unwrap();
    assert_eq!(back.setting_features, ch.setting_features);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_player_upload_cannot_give_itself_a_setting_feature() {
    let (lib, dir) = library_with_bargain("upload");
    let mut up = Character::new("", "Sly");
    up.species = "human".into();
    up.classes = vec![ClassLevel { class: "rogue".into(), level: 1, ..Default::default() }];
    up.base_abilities = Abilities { str: 8, dex: 15, con: 14, int: 13, wis: 12, cha: 10 };
    up.ability_method = "standard_array".into();
    up.setting_features = vec!["bargain_of_the_eye".into()];
    let camp = Campaign::default();
    let cx = dnd_core::builder::UploadContext { start_level: 1, ..Default::default() };
    let ch = dnd_core::builder::prepare_player_character(&lib, &camp, "Sam", &up, &cx).expect("a valid upload");
    assert!(ch.setting_features.is_empty(), "only the DM gives setting features");
    let _ = std::fs::remove_dir_all(dir);
}
