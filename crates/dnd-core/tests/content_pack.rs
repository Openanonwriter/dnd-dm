//! Loads the real `content/` pack shipped with the repo and builds a few
//! characters from it, so a broken TOML file fails CI instead of a session.

use dnd_core::model::*;
use dnd_core::{derive, Library};
use std::path::PathBuf;

fn content_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content")
}

/// A world from the base pack where actions aren't counted: these tests try
/// many things in one turn (tests/srd_spells.rs covers the counting).
fn free_world() -> dnd_core::World {
    let mut w = dnd_core::World::new(vec![content_dir()]);
    // the fights here are about other rules: no one carries a pouch or a focus
    w.campaign.settings.spell_components = false;
    w.campaign.settings.count_actions = false;
    w
}

#[test]
fn base_pack_loads_without_warnings() {
    let lib = Library::load_packs(&[content_dir()]);
    assert!(lib.warnings.is_empty(), "{:#?}", lib.warnings);
    // the pack carries Wizards' attribution statements word for word, the same text the apps show
    assert_eq!(lib.packs[0].license.trim(), dnd_core::SRD_ATTRIBUTION);
    // the SRD only: anything from other books belongs in a homebrew pack
    assert!(lib.species.len() >= 9);
    assert_eq!(lib.classes.len(), 12);
    assert!(lib.subclasses.len() >= 12);
    assert!(lib.items.len() >= 590);
    assert_eq!(lib.spells.len(), 319, "the SRD 5.1 spells and no others");
    assert!(lib.creatures.len() >= 322);
    assert_eq!(lib.rules.skills.len(), 18);
}

#[test]
fn starting_equipment_comes_equipped() {
    let lib = Library::load_packs(&[content_dir()]);
    let camp = Campaign::new("T");
    let mut up = Character::new("", "Bran");
    up.species = "human".into();
    up.classes = vec![ClassLevel { class: "fighter".into(), level: 1, ..Default::default() }];
    up.base_abilities = Abilities { str: 15, dex: 14, con: 13, int: 12, wis: 10, cha: 8 };
    up.ability_method = "standard_array".into();
    up.skill_proficiencies = vec!["athletics".into(), "perception".into()];
    // the first option of every line: chain mail, a martial weapon + shield, a light crossbow, a dungeoneer's pack
    let cx = dnd_core::builder::UploadContext { start_level: 1, gear: &[0, 0, 0, 0], ..Default::default() };
    let ch = dnd_core::builder::prepare_player_character(&lib, &camp, "Sam", &up, &cx).unwrap();
    let on = |id: &str| ch.inventory.iter().find(|i| i.item == id).map(|i| i.equipped);
    assert_eq!(on("chain_mail"), Some(true));
    assert_eq!(on("shield"), Some(true));
    assert_eq!(on("light_crossbow"), Some(true));
    assert_eq!(on("dungeoneers_pack").or(on("dungeoneer_s_pack")).unwrap_or(false), false, "{:?}", ch.inventory);
    let s = derive(&ch, &lib);
    assert_eq!(s.ac, 18, "chain mail 16 + shield 2");
    assert!(s.attacks.iter().any(|a| a.name == "Light Crossbow"), "{:?}", s.attacks.iter().map(|a| &a.name).collect::<Vec<_>>());
}

#[test]
fn heavy_armor_never_slows_a_dwarf() {
    let lib = Library::load_packs(&[content_dir()]);
    let speed = |species: &str, str: i32| {
        let mut ch = Character::new("a", "A");
        ch.species = species.into();
        ch.base_abilities.str = str;
        ch.inventory = vec![InventoryItem { item: "plate".into(), qty: 1, equipped: true, ..Default::default() }];
        let s = derive(&ch, &lib);
        assert!(s.other.is_empty() && s.ac == 18, "{:?}, AC {}", s.other, s.ac);
        (s.speed, s.notes.contains_key("speed"))
    };
    assert_eq!(speed("dwarf", 8), (25, false), "too weak for plate, and no slower");
    assert_eq!(speed("elf", 8), (20, true), "anyone else loses 10 feet");
    assert_eq!(speed("elf", 15), (30, false), "unless they are strong enough");
}

#[test]
fn a_character_exports_as_a_5e_sheet_a_cheat_sheet_and_a_stat_block() {
    let lib = Library::load_packs(&[content_dir()]);
    let mut ch = Character::new("vex", "Vex");
    ch.species = "elf".into();
    ch.classes = vec![ClassLevel { class: "wizard".into(), subclass: Some("evocation".into()), level: 3, ..Default::default() }];
    ch.base_abilities = Abilities { str: 10, dex: 14, con: 13, int: 15, wis: 12, cha: 8 };
    ch.spells.known = vec!["fire_bolt".into(), "magic_missile".into(), "shield".into()];
    ch.spells.prepared = vec!["magic_missile".into()];
    ch.inventory = vec![InventoryItem { item: "dagger".into(), qty: 1, equipped: true, ..Default::default() }];
    let s = derive(&ch, &lib);
    let sheet = dnd_core::classic_sheet::classic_sheet_html(&s, Some(&ch), None, &lib);
    let cheat = dnd_core::classic_sheet::classic_sheet_with_cheat_sheet_html(&s, Some(&ch), None, &lib);
    let block = dnd_core::export::stat_block_html(&s, &lib);
    // the cheat sheet is the sheet and more: features and spells in full
    assert!(cheat.len() > sheet.len() && cheat.contains("cheat sheet") && cheat.contains("1st level spells"));
    assert!(cheat.contains(&lib.spells["magic_missile"].description[..40]), "a spell's description");
    // the stat block reads like a monster's
    for part in ["Armor Class", "Hit Points", "Saving Throws", "Senses", "passive Perception", "Spellcasting.", "Cantrips (at will)", "1st level (", "<h3>Actions</h3>", "Melee or Ranged Weapon Attack:", "to hit, reach 5 ft."] {
        assert!(block.contains(part), "missing {part:?}");
    }
    assert!(block.contains("(3d6"), "hit points with their dice: {}", &block[block.find("Hit Points").unwrap()..][..80]);
    assert!(block.contains("<body><div class=\"block\">"), "a short stat block keeps the full size");
    if let Ok(dir) = std::env::var("DND_EXPORT_SAMPLES") {
        let dir = std::path::PathBuf::from(dir);
        std::fs::write(dir.join("sheet.html"), &sheet).unwrap();
        std::fs::write(dir.join("cheat.html"), &cheat).unwrap();
        std::fs::write(dir.join("stat_block.html"), &block).unwrap();
    }
}

#[test]
fn a_player_can_multiclass_by_the_srd_rules() {
    use dnd_core::builder::{multiclass_failure, prepare_player_character, UploadContext};
    let lib = Library::load_packs(&[content_dir()]);
    let camp = Campaign::new("T");
    let base = |classes: Vec<ClassLevel>, scores: Abilities, skills: &[&str]| {
        let mut up = Character::new("", "Vex");
        up.species = "human".into(); // +1 to every score
        up.classes = classes;
        up.base_abilities = scores;
        up.ability_method = "standard_array".into();
        up.skill_proficiencies = skills.iter().map(|s| s.to_string()).collect();
        up
    };
    let cl = |class: &str, level: u32, sub: Option<&str>| ClassLevel { class: class.into(), level, subclass: sub.map(String::from), ..Default::default() };
    let fighter_rogue = |skills: &[&str]| base(vec![cl("fighter", 3, Some("champion")), cl("rogue", 2, None)], Abilities { str: 15, dex: 14, con: 13, int: 12, wis: 10, cha: 8 }, skills);
    let cx = UploadContext { start_level: 1, ..Default::default() };

    // Fighter 3 / Rogue 2: the levels add up, each class keeps its own
    let ch = prepare_player_character(&lib, &camp, "Sam", &fighter_rogue(&["athletics", "perception", "stealth"]), &cx).unwrap();
    assert_eq!(ch.classes.iter().map(|c| (c.class.as_str(), c.level)).collect::<Vec<_>>(), vec![("fighter", 3), ("rogue", 2)]);
    let s = derive(&ch, &lib);
    assert_eq!(s.level, 5);
    // hit points: d10 whole, two fighter averages (6), two rogue averages (5); Con 14 (+2) each level
    assert_eq!(s.hp_max, (10 + 2) + 2 * (6 + 2) + 2 * (5 + 2));
    // the rogue adds only light armor and thieves' tools; saving throws stay the fighter's
    assert!(s.proficiencies.tools.iter().any(|t| t.contains("thieves")), "{:?}", s.proficiencies.tools);
    assert!(s.saves.iter().filter(|x| x.proficient).map(|x| x.key.as_str()).eq(["str", "con"]));
    // skills: two from the fighter, one from the rogue; not two from the rogue
    assert!(prepare_player_character(&lib, &camp, "Sam", &fighter_rogue(&["athletics", "stealth", "deception"]), &cx).is_err(), "the rogue gives one skill");

    // Wizard 1 / Fighter 1: multiclassing into fighter gives no heavy armor
    let wf = base(vec![cl("wizard", 1, None), cl("fighter", 1, None)], Abilities { str: 13, dex: 14, con: 13, int: 15, wis: 10, cha: 8 }, &["arcana", "history"]);
    let ch = prepare_player_character(&lib, &camp, "Sam", &wf, &cx).unwrap();
    let armor = derive(&ch, &lib).proficiencies.armor;
    assert!(armor.contains(&"medium".to_string()) && armor.contains(&"shields".to_string()) && !armor.contains(&"heavy".to_string()), "{armor:?}");

    // prerequisites: both classes' (a fighter with Int 9 can't take wizard levels)
    let low = base(vec![cl("fighter", 1, None), cl("wizard", 1, None)], Abilities { str: 15, dex: 14, con: 13, int: 8, wis: 10, cha: 12 }, &["athletics", "perception"]);
    let err = prepare_player_character(&lib, &camp, "Sam", &low, &cx).unwrap_err();
    assert!(err.contains("Wizard needs Intelligence 13"), "{err}");
    assert!(multiclass_failure(&lib.classes["monk"], &Abilities { str: 10, dex: 13, con: 10, int: 10, wis: 12, cha: 10 }).is_some(), "monk needs Dex and Wis");
    assert!(multiclass_failure(&lib.classes["fighter"], &Abilities { str: 9, dex: 13, con: 10, int: 10, wis: 10, cha: 10 }).is_none(), "fighter needs Str or Dex");
    // the DM may let the rules be broken
    let mut lenient = Campaign::new("T");
    lenient.settings.allow_rule_breaks = true;
    assert!(prepare_player_character(&lib, &lenient, "Sam", &low, &cx).is_ok());

    // improvements come from each class at its own levels: Fighter 4 and Rogue 4 both have one
    let mut eight = base(vec![cl("fighter", 4, Some("champion")), cl("rogue", 4, Some("thief"))], Abilities { str: 15, dex: 14, con: 13, int: 12, wis: 10, cha: 8 }, &["athletics", "perception", "stealth"]);
    let plus = |k: &str| [(k.to_string(), 2)].into_iter().collect();
    eight.advancements = vec![
        Advancement { level: 4, ability_increases: plus("str"), ..Default::default() },
        Advancement { level: 4, class: "rogue".into(), ability_increases: plus("dex"), ..Default::default() },
    ];
    let ch = prepare_player_character(&lib, &camp, "Sam", &eight, &cx).unwrap();
    assert_eq!(ch.advancements.len(), 2);
    assert_eq!(derive(&ch, &lib).abilities.dex, 14 + 1 + 2);
    // a second class's hit points: from the average up, its 1st level too
    let mut rolled = fighter_rogue(&["athletics", "perception", "stealth"]);
    rolled.classes[1].hp_rolls = vec![8, 3];
    let ch = prepare_player_character(&lib, &camp, "Sam", &rolled, &cx).unwrap();
    assert_eq!(ch.classes[1].hp_rolls, vec![8, 5], "a 3 on a d8 counts as the average");
}

#[test]
fn the_player_picks_the_weapon_for_a_martial_weapon() {
    use dnd_core::builder::{prepare_player_character, weapon_slots, gear_lines, item_names, UploadContext};
    let lib = Library::load_packs(&[content_dir()]);
    let camp = Campaign::new("T");
    let mut up = Character::new("", "Bran");
    up.species = "human".into();
    up.classes = vec![ClassLevel { class: "fighter".into(), level: 1, ..Default::default() }];
    up.base_abilities = Abilities { str: 15, dex: 14, con: 13, int: 12, wis: 10, cha: 8 };
    up.ability_method = "standard_array".into();
    up.skill_proficiencies = vec!["athletics".into(), "perception".into()];
    let fighter = &lib.classes["fighter"];
    // "martial weapon + shield": one slot, a martial weapon
    let slots = weapon_slots(&gear_lines(fighter, None), &[0, 0, 0, 0], &item_names(&lib));
    assert_eq!(slots.len(), 1, "{slots:?}");
    assert_eq!(slots[0].describe(), "a martial weapon");
    let longsword = vec!["longsword".to_string()];
    let cx = UploadContext { start_level: 1, gear: &[0, 0, 0, 0], weapons: &longsword, ..Default::default() };
    let ch = prepare_player_character(&lib, &camp, "Sam", &up, &cx).unwrap();
    assert!(ch.inventory.iter().any(|i| i.item == "longsword" && i.equipped && !i.custom), "{:?}", ch.inventory);
    assert!(!ch.inventory.iter().any(|i| i.custom && i.item.contains("weapon")), "the words are gone: {:?}", ch.inventory);
    assert!(derive(&ch, &lib).attacks.iter().any(|a| a.name == "Longsword"));
    // a dagger is a simple weapon: refused for this slot
    let dagger = vec!["dagger".to_string()];
    assert!(prepare_player_character(&lib, &camp, "Sam", &up, &UploadContext { weapons: &dagger, ..cx.clone() }).is_err());
    // nothing picked: the words stay, as before
    assert!(prepare_player_character(&lib, &camp, "Sam", &up, &UploadContext { weapons: &[], ..cx.clone() }).unwrap().inventory.iter().any(|i| i.custom && i.item.contains("weapon")));
    // "two martial weapons": two slots, two weapons
    let two = vec!["battleaxe".to_string(), "warhammer".to_string()];
    let cx2 = UploadContext { start_level: 1, gear: &[0, 1, 0, 0], weapons: &two, ..Default::default() };
    assert_eq!(weapon_slots(&gear_lines(fighter, None), &[0, 1, 0, 0], &item_names(&lib)).len(), 2);
    let ch = prepare_player_character(&lib, &camp, "Sam", &up, &cx2).unwrap();
    assert!(["battleaxe", "warhammer"].iter().all(|id| ch.inventory.iter().any(|i| i.item == *id && i.equipped)), "{:?}", ch.inventory);
}

#[test]
fn fight_costs_are_spelled_right_and_reach_the_sheet() {
    let lib = Library::load_packs(&[content_dir()]);
    let ok = |a: &str| ["", "action", "bonus_action", "reaction", "free", "passive"].contains(&a);
    let features = lib.classes.values().flat_map(|c| c.features.iter()).chain(lib.subclasses.values().flat_map(|s| s.features.iter())).chain(lib.species.values().flat_map(|s| s.traits.iter()));
    for f in features {
        assert!(ok(&f.action), "{}: action = '{}'", f.name, f.action);
    }
    for f in lib.feats.values() {
        assert!(ok(&f.action), "{}: action = '{}'", f.name, f.action);
    }
    // a 2nd-level rogue: Cunning Action is a bonus action; Uncanny Dodge (5th) not yet
    let mut ch = Character::new("r", "R");
    ch.classes = vec![ClassLevel { class: "rogue".into(), level: 2, ..Default::default() }];
    let s = derive(&ch, &lib);
    assert_eq!(s.features.iter().find(|f| f.name == "Cunning Action").map(|f| f.action.as_str()), Some("bonus_action"));
    assert!(!s.features.iter().any(|f| f.name == "Uncanny Dodge"));
    // used without an action, but still on the Combat tab
    assert_eq!(s.features.iter().find(|f| f.name == "Sneak Attack").map(|f| f.action.as_str()), Some("free"));
    // always at work in a fight: a half-orc's Savage Attacks
    let mut ho = Character::new("h", "H");
    ho.species = "half_orc".into();
    ho.classes = vec![ClassLevel { class: "fighter".into(), level: 1, ..Default::default() }];
    let s2 = derive(&ho, &lib);
    assert_eq!(s2.features.iter().find(|f| f.name == "Savage Attacks").map(|f| f.action.as_str()), Some("passive"));
    // a picked option keeps its cost: a fighter's Protection style is a reaction
    let mut ft = Character::new("f", "F");
    ft.classes = vec![ClassLevel { class: "fighter".into(), level: 1, ..Default::default() }];
    let protection = lib.feats.values().find(|f| f.name == "Protection").unwrap();
    let style = lib.classes["fighter"].features.iter().find(|f| f.options == protection.tags.iter().find(|t| *t != "option").cloned().unwrap_or_default()).unwrap();
    ft.choices.insert(style.name.clone(), vec![protection.id.clone()]);
    let s = derive(&ft, &lib);
    assert!(s.features.iter().any(|f| f.name.ends_with("Protection") && f.action == "reaction"), "{:?}", s.features.iter().map(|f| (&f.name, &f.action)).collect::<Vec<_>>());
}

#[test]
fn every_class_has_a_subclass_and_every_reference_resolves() {
    let lib = Library::load_packs(&[content_dir()]);
    for c in lib.classes.values() {
        assert!(lib.subclasses.values().any(|s| s.class == c.id), "{} has no subclass", c.id);
        for f in &c.features {
            assert!(f.level >= 1 && f.level <= 20, "{}: {}", c.id, f.name);
        }
    }
    let mut features: Vec<(String, &Feature)> = Vec::new();
    for c in lib.classes.values() {
        features.extend(c.features.iter().map(|f| (c.id.clone(), f)));
    }
    for s in lib.subclasses.values() {
        assert!(lib.classes.contains_key(&s.class), "{}: unknown class {}", s.id, s.class);
        features.extend(s.features.iter().map(|f| (s.id.clone(), f)));
    }
    for s in lib.species.values() {
        features.extend(s.traits.iter().map(|f| (s.id.clone(), f)));
    }
    for (owner, f) in &features {
        for sp in &f.spells {
            assert!(lib.spells.contains_key(sp), "{owner}: {} grants unknown spell {sp}", f.name);
        }
        if !f.options.is_empty() {
            assert!(!dnd_core::builder::feature_options(&lib, &f.options).is_empty(), "{owner}: {} has no '{}' options", f.name, f.options);
            if let Some(list) = f.options.strip_prefix("feat:") {
                for id in list.split(',').map(str::trim) {
                    assert!(lib.feats.contains_key(id), "{owner}: {} offers unknown option {id}", f.name);
                }
            }
        }
    }
    for feat in lib.feats.values() {
        for sp in &feat.spells {
            assert!(lib.spells.contains_key(sp), "feat {} grants unknown spell {sp}", feat.id);
        }
    }
    // every spell sits on at least one class list, and every list id is a class or subclass
    for s in lib.spells.values() {
        assert!(!s.classes.is_empty(), "{} is on no class list", s.id);
        for c in &s.classes {
            assert!(lib.classes.contains_key(c) || lib.subclasses.contains_key(c), "{}: unknown list {c}", s.id);
        }
    }
}

#[test]
fn choices_and_granted_spells_work_on_real_characters() {
    let lib = Library::load_packs(&[content_dir()]);

    // half-elf: picked +1s and skills apply; too many picks warn
    let mut ch = Character::new("h", "H");
    ch.species = "half_elf".into();
    ch.classes = vec![ClassLevel { class: "bard".into(), level: 1, ..Default::default() }];
    ch.choices.insert("Ability Score Increase".into(), vec!["ability_plus_dex".into(), "ability_plus_con".into()]);
    ch.choices.insert("Skill Versatility".into(), vec!["skill_stealth".into(), "skill_arcana".into()]);
    let s = derive(&ch, &lib);
    assert!(s.warnings.is_empty(), "{:?}", s.warnings);
    assert_eq!((s.abilities.cha, s.abilities.dex, s.abilities.con, s.abilities.str), (12, 11, 11, 10));
    assert!(s.skills.iter().find(|k| k.key == "stealth").unwrap().proficient);
    let line = s.features.iter().find(|f| f.name == "Ability Score Increase").unwrap();
    assert_eq!((line.options.as_str(), line.picks, line.chosen.len()), ("ability_plus_one", 2, 2));
    ch.choices.get_mut("Skill Versatility").unwrap().push("skill_history".into());
    assert!(derive(&ch, &lib).warnings.iter().any(|w| w.contains("Skill Versatility")));

    // life cleric 5: domain spells up to 3rd level are granted and castable without preparing
    let mut cl = Character::new("c", "C");
    cl.species = "human".into();
    cl.classes = vec![ClassLevel { class: "cleric".into(), subclass: Some("life_domain".into()), level: 5, ..Default::default() }];
    let s = derive(&cl, &lib);
    assert!(s.spells_granted.contains(&"revivify".to_string()));
    let avail = dnd_core::play::spells_available(&lib, &cl, &s);
    assert!(avail.contains(&"revivify".to_string()) && !avail.contains(&"death_ward".to_string()));

    // fiend warlock: patron spells are on its list to learn, plain warlocks can't
    let mut wl = Character::new("w", "W");
    wl.classes = vec![ClassLevel { class: "warlock".into(), subclass: Some("fiend".into()), level: 1, ..Default::default() }];
    assert!(dnd_core::play::choose_spells(&lib, &mut wl, &["burning_hands".into()], false, false).is_ok());
    wl.classes[0].subclass = None;
    wl.spells.known.clear();
    assert!(dnd_core::play::choose_spells(&lib, &mut wl, &["burning_hands".into()], false, false).is_err());

    // tiefling: racial spells unlock by character level
    let mut tf = Character::new("t", "T");
    tf.species = "tiefling".into();
    tf.classes = vec![ClassLevel { class: "fighter".into(), level: 3, ..Default::default() }];
    let s = derive(&tf, &lib);
    assert!(s.spells_granted.contains(&"hellish_rebuke".to_string()) && !s.spells_granted.contains(&"darkness".to_string()));

    // high elf: picks one wizard cantrip, granted like racial magic
    let mut el = Character::new("e", "E");
    el.species = "elf".into();
    el.classes = vec![ClassLevel { class: "fighter".into(), level: 1, ..Default::default() }];
    let s = derive(&el, &lib);
    let line = s.features.iter().find(|f| f.name == "Cantrip").unwrap();
    assert_eq!((line.picks, line.spell_choice.as_ref().map(|c| c.list.as_str())), (1, Some("wizard")));
    el.choices.insert("Cantrip".into(), vec!["fire_bolt".into()]);
    let s = derive(&el, &lib);
    assert!(s.spells_granted.contains(&"fire_bolt".to_string()) && s.warnings.is_empty(), "{:?}", s.warnings);
    // skills that come without a class pick, with where they come from
    el.background = "acolyte".into();
    let s = derive(&el, &lib);
    let given = dnd_core::builder::granted_skills(&lib, &el, &s);
    let keys: Vec<&str> = given.iter().map(|(k, _)| k.as_str()).collect();
    assert_eq!(keys, vec!["insight", "religion", "perception"], "{given:?}");
    assert_eq!(given[0].1, "Acolyte");
    assert!(given[2].1.starts_with("Elf (High)"), "{given:?}");
    let mut ho = Character::new("h", "H");
    ho.species = "half_orc".into();
    let s = derive(&ho, &lib);
    assert!(dnd_core::builder::granted_skills(&lib, &ho, &s).iter().any(|(k, _)| k == "intimidation"));
    el.background.clear();
    // not a wizard cantrip: not granted, and flagged
    el.choices.insert("Cantrip".into(), vec!["guidance".into()]);
    let s = derive(&el, &lib);
    assert!(!s.spells_granted.contains(&"guidance".to_string()) && !s.warnings.is_empty());

    // monk unarmored defense + movement, barbarian unarmored defense
    let mut mk = Character::new("m", "M");
    mk.classes = vec![ClassLevel { class: "monk".into(), level: 6, ..Default::default() }];
    mk.base_abilities = Abilities { str: 10, dex: 16, con: 12, int: 10, wis: 16, cha: 8 };
    let s = derive(&mk, &lib);
    assert_eq!(s.ac, 16);
    assert_eq!(s.speed, 45);
}

#[test]
fn dwarf_fighter_sheet() {
    let lib = Library::load_packs(&[content_dir()]);
    let mut ch = Character::new("bruenor", "Bruenor");
    ch.species = "dwarf".into();
    ch.background = "acolyte".into();
    ch.classes = vec![ClassLevel { class: "fighter".into(), subclass: Some("champion".into()), level: 4, ..Default::default() }];
    ch.choices.insert("Fighting Style".into(), vec!["style_defense".into()]);
    ch.base_abilities = Abilities { str: 16, dex: 12, con: 14, int: 8, wis: 10, cha: 10 };
    ch.skill_proficiencies = vec!["perception".into(), "survival".into()];
    ch.advancements = vec![Advancement { level: 4, ability_increases: [("str".to_string(), 2)].into_iter().collect(), feat: None, ..Default::default() }];
    ch.inventory = vec![
        InventoryItem { item: "chain_mail".into(), equipped: true, qty: 1, ..Default::default() },
        InventoryItem { item: "shield".into(), equipped: true, qty: 1, ..Default::default() },
        InventoryItem { item: "longsword".into(), equipped: true, qty: 1, ..Default::default() },
        InventoryItem { item: "handaxe".into(), equipped: true, qty: 2, ..Default::default() },
        InventoryItem { item: "ring_of_protection".into(), equipped: true, attuned: true, qty: 1, ..Default::default() },
    ];
    let s = derive(&ch, &lib);
    assert!(s.warnings.is_empty(), "{:?}", s.warnings);
    assert_eq!(s.abilities.str, 18); // 16 + 2 ASI
    assert_eq!(s.abilities.con, 16); // dwarf +2
    assert_eq!(s.abilities.wis, 11); // hill dwarf +1
    assert_eq!(s.proficiency_bonus, 2);
    // chain mail 16 + shield 2 + Defense 1 + ring 1
    assert_eq!(s.ac, 20);
    // L1 10+3, L2..4 (6+3)*3 = 40, + Dwarven Toughness 4 = 44
    assert_eq!(s.hp_max, 44);
    assert_eq!(s.speed, 25);
    let sword = s.attacks.iter().find(|a| a.name == "Longsword").unwrap();
    assert_eq!(sword.bonus, 6); // +4 str +2 pb
    assert_eq!(sword.damage, "1d8 + 4");
    let str_save = s.saves.iter().find(|x| x.key == "str").unwrap();
    assert_eq!(str_save.bonus, 7); // +4 +2 prof +1 ring
    assert!(str_save.proficient);
    let insight = s.skills.iter().find(|x| x.key == "insight").unwrap();
    assert!(insight.proficient); // from the acolyte background
    assert_eq!(insight.bonus, 2); // wis 11 -> +0, +2 prof
    assert!(s.features.iter().any(|f| f.name == "Improved Critical"));
    assert!(s.features.iter().any(|f| f.name == "Action Surge" && f.uses == Some(1)));
    assert!(s.proficiencies.weapons.contains(&"martial".to_string()));
    assert!(s.proficiencies.languages.contains(&"Dwarvish".to_string()));
}

#[test]
fn elf_wizard_spellcasting() {
    let lib = Library::load_packs(&[content_dir()]);
    let mut ch = Character::new("aria", "Aria");
    ch.species = "elf".into();
    ch.background = "acolyte".into();
    ch.classes = vec![ClassLevel { class: "wizard".into(), subclass: Some("evocation".into()), level: 5, ..Default::default() }];
    ch.base_abilities = Abilities { str: 8, dex: 14, con: 13, int: 16, wis: 12, cha: 10 };
    ch.inventory = vec![InventoryItem { item: "dagger".into(), equipped: true, qty: 1, ..Default::default() }];
    let s = derive(&ch, &lib);
    assert!(s.warnings.is_empty(), "{:?}", s.warnings);
    assert_eq!(s.abilities.int, 17);
    assert_eq!(s.proficiency_bonus, 3);
    let sc = &s.spellcasting[0];
    assert_eq!(sc.attack_bonus, 6);
    assert_eq!(sc.save_dc, 14);
    assert_eq!(sc.prepared_max, Some(8)); // 3 + 5
    assert_eq!(sc.cantrips_known, 4);
    assert_eq!(s.spell_slots, vec![4, 3, 2, 0, 0, 0, 0, 0, 0]);
    // dex 16 -> +3; dagger finesse uses dex; proficient via class list
    let dagger = s.attacks.iter().find(|a| a.name == "Dagger").unwrap();
    assert_eq!(dagger.bonus, 6);
    // HP: 6+1 + (4+1)*4 = 27
    assert_eq!(s.hp_max, 27);
    assert_eq!(s.ac, 13);
    let perception = s.skills.iter().find(|x| x.key == "perception").unwrap();
    assert!(perception.proficient); // Keen Senses grant
    assert_eq!(s.darkvision, 60);
    assert!(s.features.iter().any(|f| f.name == "Sculpt Spells"));
}

#[test]
fn creatures_become_combatants() {
    let mut world = free_world();
    let c = world.combatant_from_creature("ogre", None).unwrap();
    assert_eq!(c.hp, 59);
    assert_eq!(c.ac, 11);
    assert_eq!(c.size, "Large");
    world.campaign.encounter.combatants.push(c);
    let c2 = world.combatant_from_creature("ogre", None).unwrap();
    assert_eq!(c2.id, "ogre_2");
    let html = dnd_core::export::creature_html(world.library.creatures.get("giant_spider").unwrap());
    assert!(html.contains("Spider Climb"));
}

/// A homebrew pack with one class: a half caster that rounds up (casts from
/// 1st level) and names its own spell list, the way a homebrew artificer does.
fn homebrew_tinker_pack() -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("dnd-core-test-tinker-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("classes")).unwrap();
    std::fs::write(
        dir.join("classes/tinker.toml"),
        r#"id = "tinker"
name = "Tinker"
hit_die = 8
primary_abilities = ["int"]
saving_throws = ["con", "int"]
subclass_level = 3
description = "A homebrew half caster for the tests."

[spellcasting]
ability = "int"
progression = "half_up"
prepared = "max(1, int_mod + floor(class.tinker.level / 2))"
cantrips_known = [2, 2, 2, 2, 2, 2, 2, 2, 2, 3]
list = ["mending", "cure_wounds", "fly"]
"#,
    )
    .unwrap();
    dir
}

#[test]
fn homebrew_half_caster_rounds_up_and_brings_its_own_list() {
    let pack = homebrew_tinker_pack();
    let lib = Library::load_packs(&[content_dir(), pack.clone()]);
    assert!(lib.warnings.is_empty(), "{:?}", lib.warnings);
    let mut ch = Character::new("a", "A");
    ch.species = "dwarf".into();
    ch.base_abilities = Abilities { str: 10, dex: 14, con: 14, int: 16, wis: 10, cha: 8 };
    for (lvl, slots) in [(1u32, vec![2, 0, 0]), (3, vec![3, 0, 0]), (5, vec![4, 2, 0]), (9, vec![4, 3, 2])] {
        ch.classes = vec![ClassLevel { class: "tinker".into(), level: lvl, ..Default::default() }];
        let s = derive(&ch, &lib);
        assert!(s.warnings.is_empty(), "{:?}", s.warnings);
        assert_eq!(&s.spell_slots[..3], &slots[..], "level {lvl}");
    }
    let s = derive(&ch, &lib);
    assert_eq!(s.spellcasting[0].prepared_max, Some(3 + 4)); // int 16 -> +3, half of 9 = 4
    // the class's `list` puts it on those spells' lists, and nowhere else
    let list: Vec<&str> = lib.spells_for_class("tinker").iter().map(|s| s.id.as_str()).collect();
    assert_eq!(list.len(), 3, "{list:?}");
    for id in ["mending", "cure_wounds", "fly"] {
        assert!(list.contains(&id), "{id} missing from {list:?}");
    }
    assert!(lib.spells["cure_wounds"].classes.contains(&"cleric".to_string()), "the spell keeps its own lists");
    assert!(dnd_core::play::spells_available(&lib, &ch, &s).contains(&"cure_wounds".to_string()));
    // the base pack on its own never names the homebrew class
    let base = Library::load_packs(&[content_dir()]);
    assert!(!base.spells["cure_wounds"].classes.contains(&"tinker".to_string()));
    let _ = std::fs::remove_dir_all(pack);
}

#[test]
fn a_class_list_naming_a_missing_spell_is_reported() {
    let dir = std::env::temp_dir().join(format!("dnd-core-test-badlist-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("classes")).unwrap();
    std::fs::write(
        dir.join("classes/odd.toml"),
        "id = \"odd\"\nname = \"Odd\"\nhit_die = 6\n\n[spellcasting]\nability = \"cha\"\nlist = [\"no_such_spell\"]\n",
    )
    .unwrap();
    let lib = Library::load_packs(&[content_dir(), dir.clone()]);
    assert!(lib.warnings.iter().any(|w| w.contains("no_such_spell")), "{:?}", lib.warnings);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn everything_a_player_can_pick_explains_itself() {
    let lib = Library::load_packs(&[content_dir()]);
    for kind in [Kind::Species, Kind::Class, Kind::Subclass, Kind::Background, Kind::Feat, Kind::Item, Kind::Spell] {
        for (id, name) in lib.list(kind) {
            let text = dnd_core::describe::describe(&lib, kind, &id).unwrap_or_default();
            assert!(text.len() > 15, "{kind:?} {name} has no real explanation: {text:?}");
        }
    }
    for b in lib.backgrounds.values() {
        let fills: Vec<&str> = b.suggestions.iter().map(|t| t.fills.as_str()).collect();
        for want in ["personality", "ideals", "bonds", "flaws"] {
            assert!(fills.contains(&want), "{} has no {want} suggestions", b.id);
        }
        for t in &b.suggestions {
            assert!(dnd_core::builder::suggestion_field_label(&t.fills) != "", "{}: bad fills {}", b.id, t.fills);
            assert!(t.options.len() >= 6, "{}: {} has only {} options", b.id, t.name, t.options.len());
        }
    }
    // picking a suggestion fills the field; picking it again takes it out
    let mut ch = Character::new("x", "X");
    dnd_core::builder::toggle_suggestion(&mut ch, "ideals", "Tradition. Keep the rites. (Lawful)");
    dnd_core::builder::toggle_suggestion(&mut ch, "ideals", "Mercy. Help. (Good)");
    assert_eq!(ch.ideals.lines().count(), 2);
    dnd_core::builder::toggle_suggestion(&mut ch, "ideals", "Tradition. Keep the rites. (Lawful)");
    assert_eq!(ch.ideals, "Mercy. Help. (Good)");
}

#[test]
fn rule_checks_flag_what_a_character_does_not_qualify_for() {
    use dnd_core::requirements::{check, Area};
    let lib = Library::load_packs(&[content_dir()]);
    let mut ch = Character::new("w", "W");
    ch.species = "tiefling".into();
    ch.base_abilities = Abilities { str: 8, dex: 14, con: 13, int: 10, wis: 12, cha: 15 };
    ch.classes = vec![ClassLevel { class: "warlock".into(), subclass: Some("fiend".into()), level: 3, ..Default::default() }];
    ch.choices.insert("Eldritch Invocations".into(), vec!["inv_thirsting_blade".into()]);
    ch.choices.insert("Pact Boon".into(), vec!["pact_blade".into()]);
    let p = check(&lib, &ch);
    assert!(p.iter().any(|x| x.area == Area::Choice && x.key == "inv_thirsting_blade" && x.message.contains("5th level")), "{p:#?}");
    ch.classes[0].level = 5;
    assert!(!check(&lib, &ch).iter().any(|x| x.key == "inv_thirsting_blade"), "qualifies at 5 with the blade pact");

    // a subclass too early, a spell too high, and a multiclass without the scores
    let mut f = Character::new("f", "F");
    f.base_abilities = Abilities { str: 15, dex: 10, con: 14, int: 8, wis: 10, cha: 10 };
    f.classes = vec![ClassLevel { class: "fighter".into(), subclass: Some("champion".into()), level: 1, ..Default::default() }];
    assert!(check(&lib, &f).iter().any(|x| x.area == Area::Subclass));
    f.classes.push(ClassLevel { class: "wizard".into(), level: 1, ..Default::default() });
    f.spells.known = vec!["fireball".into()];
    let p = check(&lib, &f);
    assert!(p.iter().any(|x| x.area == Area::Class && x.key == "wizard"), "{p:#?}");
    assert!(p.iter().any(|x| x.area == Area::Spell && x.key == "fireball"), "{p:#?}");

    // spells: locked for the player unless the DM allows rule breaks
    let mut wiz = Character::new("z", "Z");
    wiz.classes = vec![ClassLevel { class: "wizard".into(), level: 1, ..Default::default() }];
    assert!(dnd_core::play::choose_spells(&lib, &mut wiz, &["fireball".into()], false, false).is_err());
    assert!(dnd_core::play::choose_spells(&lib, &mut wiz, &["fireball".into()], false, true).is_ok());
}

#[test]
fn players_cannot_upload_rule_breaks_unless_the_dm_allows() {
    use dnd_core::builder::{prepare_player_character, UploadContext};
    let lib = Library::load_packs(&[content_dir()]);
    let mut camp = Campaign::new("T");
    let mut up = Character::new("", "Hexblade");
    up.species = "human".into();
    up.ability_method = "standard_array".into();
    up.base_abilities = Abilities { str: 10, dex: 13, con: 14, int: 8, wis: 12, cha: 15 };
    up.classes = vec![ClassLevel { class: "warlock".into(), subclass: Some("fiend".into()), level: 5, ..Default::default() }];
    up.choices.insert("Eldritch Invocations".into(), vec!["inv_thirsting_blade".into()]);
    up.choices.insert("Pact Boon".into(), vec!["pact_chain".into()]);
    let cx = UploadContext { start_level: 5, ..Default::default() };
    let e = prepare_player_character(&lib, &camp, "Sam", &up, &cx).unwrap_err();
    assert!(e.contains("Thirsting Blade") && e.contains("DM"), "{e}");
    camp.settings.allow_rule_breaks = true;
    let ch = prepare_player_character(&lib, &camp, "Sam", &up, &cx).unwrap();
    assert_eq!(ch.choices.get("Eldritch Invocations"), Some(&vec!["inv_thirsting_blade".to_string()]));
}

#[test]
fn the_dead_stay_dead_until_magic_brings_them_back() {
    let mut w = free_world();
    for (id, class) in [("ash", "cleric"), ("bo", "fighter")] {
        let mut ch = Character::new(id, id);
        ch.species = "human".into();
        ch.base_abilities = Abilities { str: 14, dex: 10, con: 14, int: 10, wis: 16, cha: 10 };
        ch.classes = vec![ClassLevel { class: class.into(), level: 5, ..Default::default() }];
        ch.hp.current = 30;
        w.campaign.characters.push(ch);
        let mut c = w.combatant_from_character(id).unwrap();
        c.visible = true;
        w.campaign.encounter.combatants.push(c);
    }
    // bo goes down and fails three death saves
    {
        let bo = w.campaign.character_mut("bo").unwrap();
        bo.hp.current = 0;
        bo.death_saves.failures = 3;
    }
    w.sync_combatant_from_pc("bo");
    assert!(w.campaign.character("bo").unwrap().is_dead());
    assert!(w.rest("bo", true).unwrap_err().contains("dead"));
    assert!(w.rest("bo", false).unwrap_err().contains("dead"));
    assert!(w.spend_hit_die("bo", "d10").is_err());
    assert!(w.death_save("bo").is_err());
    let token = w.pc_combatant("bo").unwrap();
    assert_eq!(w.heal(&token, 10), 0, "healing does nothing for the dead");
    // a player's own sheet can't heal them either
    let mut patch = dnd_core::api::PlayerPatch::default();
    patch.hp = Some(HitPoints { current: 20, ..Default::default() });
    patch.death_saves = Some(DeathSaves::default());
    w.campaign.character_mut("bo").unwrap().apply_player_patch(patch);
    assert!(w.campaign.character("bo").unwrap().is_dead());
    // at 0 HP but alive: no long rest either
    w.campaign.character_mut("ash").unwrap().hp.current = 0;
    assert!(w.rest("ash", true).unwrap_err().contains("at least 1 hit point"));
    w.campaign.character_mut("ash").unwrap().hp.current = 30;
    // revivify brings bo back with 1 hit point
    w.campaign.character_mut("ash").unwrap().spells.prepared = vec!["revivify".into()];
    // not without a diamond worth 300 gp: two 150 gp ones will do, and are used up
    let err = w.pc_cast("ash", "revivify", 3, std::slice::from_ref(&token), dnd_core::play::RollMode::Normal).unwrap_err();
    assert!(err.contains("diamond") && err.contains("300 gp"), "{err}");
    let gems = |name: &str, qty: u32| InventoryItem { item: name.into(), name: name.into(), qty, custom: true, ..Default::default() };
    w.campaign.character_mut("ash").unwrap().inventory.extend([gems("Diamond (150 gp)", 3), gems("Ruby (500 gp)", 1)]);
    assert_eq!(dnd_core::components::need_line(w.campaign.character("ash").unwrap(), &w.library, &w.library.spells["revivify"].clone()).map(|l| l.1), Some(true));
    let r = w.pc_cast("ash", "revivify", 3, &[token.clone()], dnd_core::play::RollMode::Normal).unwrap();
    assert!(r.text.contains("returns to life"), "{}", r.text);
    assert!(r.text.contains("used up: 2 × Diamond (150 gp)"), "{}", r.text);
    let inv = &w.campaign.character("ash").unwrap().inventory;
    assert!(inv.iter().any(|i| i.name == "Diamond (150 gp)" && i.qty == 1) && inv.iter().any(|i| i.name == "Ruby (500 gp)"));
    let bo = w.campaign.character("bo").unwrap();
    assert!(!bo.is_dead() && bo.hp.current == 1);
    assert!(w.rest("bo", true).is_ok(), "alive again, so resting works");
}

#[test]
fn a_campaign_can_leave_out_a_pack_inside_a_pack() {
    // homebrew/ with a book inside it that has its own pack.toml
    let root = std::env::temp_dir().join(format!("dnd-packs-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let hb = root.join("homebrew");
    std::fs::create_dir_all(hb.join("BOOK/feats")).unwrap();
    std::fs::create_dir_all(hb.join("feats")).unwrap();
    std::fs::write(hb.join("pack.toml"), "name = \"Homebrew\"\n").unwrap();
    std::fs::write(hb.join("BOOK/pack.toml"), "name = \"A Book\"\n").unwrap();
    std::fs::write(hb.join("BOOK/creature_lore.toml"), "[[lore]]\ntitle = \"Mudfolk\"\ncreatures = [\"mudling\"]\ntext = \"They rose.\"\n").unwrap();
    std::fs::write(hb.join("works_with.toml"), "pairs = [[\"mudling\", \"newt\"]]\n\n[removed]\nmudling = [\"toad\"]\n").unwrap();
    std::fs::write(hb.join("BOOK/feats/lucky_star.toml"), "id = \"lucky_star\"\nname = \"Lucky Star\"\ndescription = \"x\"\n").unwrap();
    std::fs::write(hb.join("feats/own_feat.toml"), "id = \"own_feat\"\nname = \"Own Feat\"\ndescription = \"x\"\n").unwrap();
    let lib = Library::load_packs(&[content_dir(), hb.clone()]);
    let _ = std::fs::remove_dir_all(&root);

    let ids: Vec<&str> = lib.packs.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, ["content", "homebrew", "homebrew/BOOK"]);
    assert!(lib.packs[2].nested && !lib.packs[1].nested);
    assert!(lib.creature_lore.iter().any(|l| l.title == "Mudfolk" && l.book == "A Book"));
    // who works with whom is the DM's, and never goes to players
    assert!(lib.works_with.with("newt").eq(["mudling"]) && lib.works_with.is_removed("mudling", "toad"));
    assert!(dnd_core::library::DM_FILES.contains(&dnd_core::works_with::FILE));
    assert_eq!(lib.pack_of(Kind::Feat, "lucky_star").map(|p| p.name.as_str()), Some("A Book"));
    assert_eq!(lib.pack_of(Kind::Feat, "own_feat").map(|p| p.id.as_str()), Some("homebrew"));

    let mut ch = Character::new("a", "A");
    ch.species = "human".into();
    ch.feats = vec!["lucky_star".into(), "own_feat".into()];
    let flag = |off: &[&str]| dnd_core::requirements::from_excluded_packs(&lib, &ch, &off.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    assert!(flag(&[]).is_empty());
    assert_eq!(flag(&["homebrew/BOOK"]), ["Feat: Lucky Star (A Book)"]);
    // leaving out the outer pack leaves out the book inside it too
    assert_eq!(flag(&["homebrew"]).len(), 2);
    assert_eq!(flag(&["content"]), [format!("Race: Human ({})", lib.packs[0].name)]);
}

#[test]
fn a_packs_setting_reaches_the_player_app_with_its_entries() {
    let root = std::env::temp_dir().join(format!("dnd-settings-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let hb = root.join("homebrew");
    std::fs::create_dir_all(hb.join("SPACE/species")).unwrap();
    std::fs::create_dir_all(hb.join("SPACE/feats")).unwrap();
    std::fs::write(hb.join("SPACE/pack.toml"), "name = \"Space book\"\nsetting = \"Spelljammer\"\n").unwrap();
    std::fs::write(hb.join("SPACE/species/giff.toml"), "id = \"giff\"\nname = \"Giff\"\n").unwrap();
    std::fs::write(hb.join("SPACE/feats/secret.toml"), "id = \"secret\"\nname = \"Secret\"\nhidden = true\n").unwrap();
    let lib = Library::load_packs(&[content_dir(), hb.clone()]);
    let _ = std::fs::remove_dir_all(&root);

    assert_eq!(lib.setting_of(Kind::Species, "giff"), "Spelljammer");
    assert_eq!(lib.setting_of(Kind::Species, "human"), "");
    let opts = dnd_core::builder::builder_options(&lib, 1);
    assert_eq!(opts.setting(Kind::Species, "giff"), "Spelljammer");
    // a hidden entry's id never goes to players
    assert!(!opts.settings.keys().any(|k| k.contains("secret")), "{:?}", opts.settings);
    // the phone rebuilds a library from the options it was sent, settings and all
    let back = dnd_core::builder::library_from_options(&opts);
    assert_eq!(back.setting_of(Kind::Species, "giff"), "Spelljammer");
}

#[test]
fn an_optional_book_stays_out_of_the_builder_until_it_is_turned_on() {
    let root = std::env::temp_dir().join(format!("dnd-optional-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let hb = root.join("homebrew");
    // a Kickstarter book in a folder of optional books: the folder's pack.toml says optional
    std::fs::create_dir_all(hb.join("Optional/KICK/species")).unwrap();
    std::fs::create_dir_all(hb.join("Optional/KICK/feats")).unwrap();
    std::fs::write(hb.join("Optional/pack.toml"), "name = \"Optional\"\noptional = true\n").unwrap();
    std::fs::write(hb.join("Optional/KICK/pack.toml"), "name = \"Kickstarter Book\"\n").unwrap();
    std::fs::write(hb.join("Optional/KICK/species/moth.toml"), "id = \"mothfolk\"\nname = \"Mothfolk\"\n").unwrap();
    std::fs::write(hb.join("Optional/KICK/feats/glow.toml"), "id = \"glow\"\nname = \"Glow\"\n").unwrap();
    // a book that replaces a base entry by id keeps the replacement in, or both would be gone
    std::fs::write(hb.join("Optional/KICK/species/human.toml"), "id = \"human\"\nname = \"Human (Kickstarter)\"\n").unwrap();
    let lib = Library::load_packs(&[content_dir(), hb.clone()]);
    let _ = std::fs::remove_dir_all(&root);

    assert_eq!(lib.optional_book(Kind::Species, "mothfolk"), "Kickstarter Book");
    assert_eq!(lib.optional_book(Kind::Feat, "glow"), "Kickstarter Book");
    assert_eq!(lib.optional_book(Kind::Species, "human"), "", "a replacement is never left out");
    assert_eq!(lib.optional_book(Kind::Species, "elf"), "");

    let opts = dnd_core::builder::builder_options(&lib, 1);
    assert_eq!(opts.optional_books().into_iter().collect::<Vec<_>>(), ["Kickstarter Book"]);
    let has = |o: &dnd_core::api::BuilderOptions, id: &str| o.species.iter().any(|s| s.id == id);
    // off: gone from what the builder offers; the rest stays
    let off = opts.with_books(&[]);
    assert!(!has(&off, "mothfolk") && !off.feats.iter().any(|f| f.id == "glow"));
    assert!(has(&off, "human") && has(&off, "elf"));
    // on: there
    let on = opts.with_books(&["Kickstarter Book".to_string()]);
    assert!(has(&on, "mothfolk") && on.feats.iter().any(|f| f.id == "glow"));
    // the phone rebuilds a library from the options it was sent, books and all
    let back = dnd_core::builder::library_from_options(&opts);
    assert_eq!(back.optional_book(Kind::Species, "mothfolk"), "Kickstarter Book");
}

#[test]
fn a_book_adds_features_to_a_class_without_copying_it() {
    let root = std::env::temp_dir().join(format!("dnd-addto-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let hb = root.join("homebrew");
    std::fs::create_dir_all(hb.join("TCE/classes")).unwrap();
    std::fs::create_dir_all(hb.join("Optional/MOTH/classes")).unwrap();
    std::fs::write(hb.join("TCE/pack.toml"), "name = \"Tasha's\"\n").unwrap();
    std::fs::write(hb.join("TCE/classes/barbarian.toml"), "add_to = \"barbarian\"\nspell_list = [\"shield\"]\n\n[[features]]\nname = \"Instinctive Pounce (Optional)\"\nlevel = 7\ndescription = \"Move when you rage.\"\n").unwrap();
    std::fs::write(hb.join("TCE/classes/nobody.toml"), "add_to = \"nobody\"\n\n[[features]]\nname = \"Lost\"\n").unwrap();
    std::fs::write(hb.join("Optional/pack.toml"), "name = \"Optional\"\noptional = true\n").unwrap();
    std::fs::write(hb.join("Optional/MOTH/pack.toml"), "name = \"Moth Book\"\n").unwrap();
    std::fs::write(hb.join("Optional/MOTH/classes/barbarian.toml"), "add_to = \"barbarian\"\n\n[[features]]\nname = \"Moth Rage\"\nlevel = 3\n").unwrap();
    let mut lib = Library::load_packs(&[content_dir(), hb.clone()]);
    let base = Library::load_packs(&[content_dir()]);

    // the built-in class, its SRD text and all, with the books' features on the end
    let names = |c: &Class| c.features.iter().map(|f| f.name.clone()).collect::<Vec<_>>();
    let barb = lib.classes.get("barbarian").unwrap().clone();
    let plain = base.classes.get("barbarian").unwrap();
    assert_eq!(barb.features[..plain.features.len()], plain.features[..]);
    assert_eq!(names(&barb)[plain.features.len()..], ["Moth Rage", "Instinctive Pounce (Optional)"]);
    assert_eq!(barb.features.last().unwrap().added_by, "Tasha's");
    assert_eq!(barb.hit_die, 12);
    assert!(lib.spells["shield"].classes.contains(&"barbarian".to_string()), "spell_list links the spell");
    assert!(lib.warnings.iter().any(|w| w.contains("no class \"nobody\"")), "{:?}", lib.warnings);

    // a class loaded again keeps them once; saving it writes only its own
    let saved = root.join("saved");
    lib.save_entry(&Entry::Class(barb.clone()), &saved).unwrap();
    assert_eq!(names(lib.classes.get("barbarian").unwrap()), names(&barb));
    let text = std::fs::read_to_string(saved.join("classes/barbarian.toml")).unwrap();
    assert!(!text.contains("Pounce") && !text.contains("added_by") && text.contains("Rage"), "{text}");

    // the phone: an optional book's features wait for the book; others always show
    let opts = dnd_core::builder::builder_options(&lib, 1);
    assert!(opts.optional_books().contains("Moth Book"));
    let barb_of = |o: &dnd_core::api::BuilderOptions| names(o.classes.iter().find(|c| c.id == "barbarian").unwrap());
    let off = barb_of(&opts.with_books(&[]));
    assert!(!off.contains(&"Moth Rage".to_string()) && off.contains(&"Instinctive Pounce (Optional)".to_string()));
    assert!(barb_of(&opts.with_books(&["Moth Book".to_string()])).contains(&"Moth Rage".to_string()));
    // and rebuilds a library from what it was sent: same features, once, same books
    let back = dnd_core::builder::library_from_options(&opts);
    assert_eq!(names(back.classes.get("barbarian").unwrap()), names(&barb));
    let again = dnd_core::builder::builder_options(&back, 1);
    assert!(again.optional_books().contains("Moth Book"));
    assert_eq!(barb_of(&again.with_books(&[])), off);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_background_skill_pick_is_offered_checked_and_granted() {
    let mut lib = Library::load_packs(&[content_dir()]);
    let mut bg = lib.backgrounds.get("acolyte").unwrap().clone();
    bg.id = "stalker".into();
    bg.name = "Stalker".into();
    bg.skill_proficiencies = vec!["stealth".into()];
    bg.skill_choices = SkillChoice { count: 1, from: vec!["arcana".into(), "history".into(), "religion".into(), "nature".into()] };
    lib.insert(Entry::Background(bg), None);

    let camp = Campaign::new("T");
    let mut up = Character::new("", "Bran");
    up.species = "human".into();
    up.background = "stalker".into();
    up.classes = vec![ClassLevel { class: "fighter".into(), level: 1, ..Default::default() }];
    up.base_abilities = Abilities { str: 15, dex: 14, con: 13, int: 12, wis: 10, cha: 8 };
    up.ability_method = "standard_array".into();
    up.skill_proficiencies = vec!["athletics".into(), "perception".into()];
    let cx = dnd_core::builder::UploadContext { start_level: 1, ..Default::default() };

    // the pick shows on the sheet, offering only the four skills
    let ch = dnd_core::builder::prepare_player_character(&lib, &camp, "Sam", &up, &cx).unwrap();
    let s = derive(&ch, &lib);
    let line = s.features.iter().find(|f| f.name == "Stalker Skill").expect("the skill pick");
    let offered: Vec<String> = dnd_core::builder::feature_options(&lib, &line.options).iter().map(|f| f.id.clone()).collect();
    assert_eq!(offered, ["skill_arcana", "skill_history", "skill_nature", "skill_religion"]);

    // a skill off the list is dropped, one on it is kept and trained
    up.choices.insert("Stalker Skill".into(), vec!["skill_acrobatics".into()]);
    let r = dnd_core::builder::prepare_player_character(&lib, &camp, "Sam", &up, &cx);
    assert!(r.map(|ch| ch.choices.get("Stalker Skill").map_or(true, |v| v.is_empty())).unwrap_or(true));
    up.choices.insert("Stalker Skill".into(), vec!["skill_history".into()]);
    let ch = dnd_core::builder::prepare_player_character(&lib, &camp, "Sam", &up, &cx).unwrap();
    let s = derive(&ch, &lib);
    assert!(s.warnings.is_empty(), "{:?}", s.warnings);
    for k in ["stealth", "history", "athletics", "perception"] {
        assert!(s.skills.iter().any(|x| x.key == k && x.trained), "{k}");
    }
    assert!(!s.skills.iter().any(|x| x.key == "arcana" && x.trained));
}

#[test]
fn a_background_tool_pick_is_offered_and_granted() {
    let mut lib = Library::load_packs(&[content_dir()]);
    let mut bg = lib.backgrounds.get("acolyte").unwrap().clone();
    bg.id = "dweller".into();
    bg.name = "Dweller".into();
    bg.tool_choices = ToolChoice { count: 1, from: vec![] };
    lib.insert(Entry::Background(bg.clone()), None);

    let mut ch = Character::new("x", "X");
    ch.species = "human".into();
    ch.background = "dweller".into();
    ch.classes = vec![ClassLevel { class: "fighter".into(), level: 1, ..Default::default() }];
    let s = derive(&ch, &lib);
    let line = s.features.iter().find(|f| f.name == "Dweller Tool").expect("the tool pick");
    // any tool of the rules
    assert_eq!(dnd_core::builder::feature_options(&lib, &line.options).len(), lib.rules.tools.len());
    ch.choices.insert("Dweller Tool".into(), vec!["tool_navigators_tools".into()]);
    let s = derive(&ch, &lib);
    assert!(s.warnings.is_empty(), "{:?}", s.warnings);
    assert!(s.proficiencies.tools.iter().any(|t| t.to_lowercase().contains("navigator")), "{:?}", s.proficiencies.tools);

    // a list of tools offers only those
    bg.tool_choices.from = vec!["Herbalism kit".into(), "Navigator's tools".into()];
    lib.insert(Entry::Background(bg), None);
    let s = derive(&ch, &lib);
    let line = s.features.iter().find(|f| f.name == "Dweller Tool").unwrap();
    let ids: Vec<String> = dnd_core::builder::feature_options(&lib, &line.options).iter().map(|f| f.id.clone()).collect();
    assert_eq!(ids, ["tool_herbalism_kit", "tool_navigators_tools"]);
}

#[test]
fn magical_secrets_offers_any_list_up_to_the_level_it_names() {
    let lib = Library::load_packs(&[content_dir()]);
    let mut ch = Character::new("x", "X");
    ch.species = "human".into();
    ch.classes = vec![ClassLevel { class: "bard".into(), subclass: Some("lore".into()), level: 18, ..Default::default() }];
    let s = derive(&ch, &lib);
    let picks: Vec<&dnd_core::sheet::FeatureLine> = s.features.iter().filter(|f| f.name.contains("Magical Secrets")).collect();
    assert_eq!(picks.len(), 4, "10th, 14th, 18th and the College of Lore's");
    let secrets = picks.iter().find(|f| f.name == "Magical Secrets").unwrap().spell_choice.clone().unwrap();
    assert_eq!(secrets.describe(), "2 spells of 5th level or lower");
    let offered = dnd_core::builder::spell_choice_options(&lib, &secrets);
    assert!(offered.iter().any(|sp| sp.level == 0) && offered.iter().any(|sp| sp.level == 5));
    assert!(offered.iter().all(|sp| sp.level <= 5));
    assert!(offered.iter().any(|sp| sp.id == "fireball"), "from any class's list");
    // a warlock's arcana: one pick per spell level
    ch.classes = vec![ClassLevel { class: "warlock".into(), level: 17, ..Default::default() }];
    let s = derive(&ch, &lib);
    let levels: Vec<u32> = s.features.iter().filter(|f| f.name.starts_with("Mystic Arcanum")).filter_map(|f| f.spell_choice.as_ref().map(|c| c.level)).collect();
    assert_eq!(levels, [6, 7, 8, 9]);
}

/// The rules' multiclassing table, class by class: taking a 1st level in a
/// class as a later class gives only these proficiencies, and the first
/// class's saving throws stay the only ones.
#[test]
fn multiclassing_into_each_class_gives_only_what_the_rules_say() {
    let lib = Library::load_packs(&[content_dir()]);
    const LMS: &[&str] = &["light", "medium", "shields"];
    const SM: &[&str] = &["martial", "simple"];
    // class, armor, weapons, tools given, tool picks, skill picks, prerequisite
    let table: &[(&str, &[&str], &[&str], &[&str], usize, usize, &str)] = &[
        ("barbarian", &["shields"], SM, &[], 0, 0, "Strength 13"),
        ("bard", &["light"], &[], &[], 1, 1, "Charisma 13"),
        ("cleric", LMS, &[], &[], 0, 0, "Wisdom 13"),
        ("druid", LMS, &[], &[], 0, 0, "Wisdom 13"),
        ("fighter", LMS, SM, &[], 0, 0, "Strength 13 or Dexterity 13"),
        ("monk", &[], &["shortsword", "simple"], &[], 0, 0, "Dexterity 13 and Wisdom 13"),
        ("paladin", LMS, SM, &[], 0, 0, "Strength 13 and Charisma 13"),
        ("ranger", LMS, SM, &[], 0, 1, "Dexterity 13 and Wisdom 13"),
        ("rogue", &["light"], &[], &["thieves'_tools"], 0, 1, "Dexterity 13"),
        ("sorcerer", &[], &[], &[], 0, 0, "Charisma 13"),
        ("warlock", &["light"], &["simple"], &[], 0, 0, "Charisma 13"),
        ("wizard", &[], &[], &[], 0, 0, "Intelligence 13"),
    ];
    assert_eq!(table.len(), lib.classes.len(), "every class is in the table");
    let lower = |v: &[String]| -> std::collections::BTreeSet<String> { v.iter().map(|s| s.to_lowercase()).collect() };
    for (id, armor, weapons, tools, tool_picks, skills, prereq) in table {
        let class = lib.classes.get(*id).unwrap_or_else(|| panic!("no class {id}"));
        let first_id = if *id == "wizard" { "sorcerer" } else { "wizard" };
        let mut ch = Character::new("x", "X");
        ch.species = "human".into();
        ch.classes = vec![ClassLevel { class: first_id.into(), level: 1, ..Default::default() }];
        let alone = derive(&ch, &lib);
        ch.classes.push(ClassLevel { class: id.to_string(), level: 1, ..Default::default() });
        let both = derive(&ch, &lib);
        let added = |a: &[String], b: &[String]| -> Vec<String> { lower(b).difference(&lower(a)).cloned().collect() };
        assert_eq!(added(&alone.proficiencies.armor, &both.proficiencies.armor), *armor, "{id}: armor");
        assert_eq!(added(&alone.proficiencies.weapons, &both.proficiencies.weapons), *weapons, "{id}: weapons");
        assert_eq!(added(&alone.proficiencies.tools, &both.proficiencies.tools), *tools, "{id}: tools");
        let first = lib.classes.get(first_id).unwrap();
        let (_, slots) = dnd_core::builder::tool_grants_with(&lib.rules, None, Some(first), &[class], None);
        assert_eq!(slots.iter().filter(|s| s.from == class.name).count(), *tool_picks, "{id}: tool picks");
        assert_eq!(dnd_core::builder::class_skill_picks(class, false, &lib.rules).0, *skills, "{id}: skill picks");
        assert_eq!(class.multiclass_prerequisite, *prereq, "{id}: prerequisite");
        let saves = |s: &dnd_core::sheet::Sheet| -> Vec<String> { s.saves.iter().filter(|x| x.proficient).map(|x| x.key.clone()).collect() };
        assert_eq!(saves(&both), saves(&alone), "{id}: only the first class's saving throws");
        // a later class's 1st level: the hit die's average, not the whole die
        let con = both.abilities.modifier("con");
        assert_eq!(both.hp_max - alone.hp_max, dnd_core::builder::hit_die_average(class.hit_die) as i32 + con, "{id}: hit points");
        // no class feature of 1st level hands out a proficiency pick of its own
        for f in class.features.iter().filter(|f| f.level == 1) {
            // (a favored enemy's language is the feature's own, whoever takes it)
            if f.name == "Favored Enemy Language" {
                continue;
            }
            assert!(!f.options.contains("tool_") && !f.options.contains("skill_") && !f.options.contains("language_"), "{id}: {} gives proficiencies to every multiclass", f.name);
        }
    }

    // the bard's three instruments are for a 1st-level bard; a third class gets its own one too
    let bard = lib.classes.get("bard").unwrap();
    let (wizard, fighter) = (lib.classes.get("wizard").unwrap(), lib.classes.get("fighter").unwrap());
    assert_eq!(dnd_core::builder::tool_grants(&lib.rules, None, Some(bard), None).1.len(), 3);
    let (_, slots) = dnd_core::builder::tool_grants_with(&lib.rules, None, Some(wizard), &[fighter, bard], None);
    assert_eq!(slots.len(), 1);
    assert_eq!(slots[0].options.len(), 10, "one musical instrument");
}

/// Spell slots of a multiclassed caster: full casters count every level,
/// paladins and rangers half (rounded down), warlocks keep their own pact
/// slots apart.
#[test]
fn a_multiclassed_caster_shares_one_table_of_slots() {
    let lib = Library::load_packs(&[content_dir()]);
    let slots = |classes: &[(&str, Option<&str>, u32)]| -> Vec<u32> {
        let mut ch = Character::new("x", "X");
        ch.species = "human".into();
        ch.classes = classes.iter().map(|(c, s, l)| ClassLevel { class: c.to_string(), subclass: s.map(|s| s.to_string()), level: *l, ..Default::default() }).collect();
        derive(&ch, &lib).spell_slots.into_iter().filter(|n| *n > 0).collect()
    };
    assert_eq!(slots(&[("paladin", None, 2), ("sorcerer", None, 3)]), [4, 3], "1 + 3: a 4th-level caster");
    assert_eq!(slots(&[("ranger", None, 1), ("wizard", None, 1)]), [2], "a 1st-level ranger adds nothing");
    assert_eq!(slots(&[("paladin", None, 5), ("ranger", None, 5)]), [4, 3], "2 + 2");
    assert_eq!(slots(&[("warlock", None, 2), ("sorcerer", None, 1)]), [2], "pact slots stay apart");
}

#[test]
fn every_srd_monster_is_there_in_the_srds_words() {
    let lib = Library::load_packs(&[content_dir()]);
    // 317 stat blocks, 5 variants, and the Avatar of Death (Deck of Many Things)
    assert_eq!(lib.creatures.len(), 323);
    // the creatures the app had keep their ids, so saved encounters still find them
    for id in ["goblin", "wolf", "bandit", "skeleton", "zombie", "orc", "hobgoblin", "giant_spider", "ogre", "owlbear", "kobold", "giant_rat", "cultist", "gnoll", "bugbear", "ghoul", "dire_wolf", "brown_bear", "bandit_captain", "mimic", "gelatinous_cube", "minotaur", "wight", "red_dragon_wyrmling", "troll"] {
        assert!(lib.creatures.contains_key(id), "{id}");
    }
    let dragon = &lib.creatures["adult_red_dragon"];
    assert_eq!((dragon.ac, dragon.hp, dragon.cr.as_str(), dragon.xp), (19, 256, "17", 18000));
    assert_eq!(dragon.speed.get("fly"), Some(&80));
    assert!(dragon.legendary_text.contains("3 legendary actions") && dragon.legendary_actions.len() == 3);
    let bite = dragon.actions.iter().find(|a| a.name == "Bite").unwrap();
    let atk = bite.attack.as_ref().unwrap();
    assert_eq!((atk.to_hit, atk.reach.as_str(), atk.damage.as_str(), atk.damage_type.as_str(), atk.extra.as_str()), (14, "reach 10 ft., one target", "2d10 + 8", "piercing", "plus 2d6 fire"));
    assert!(bite.description.starts_with("Melee Weapon Attack: +14 to hit"), "the SRD's own words");
    // the stat block gives each attack once: the SRD's words, not the numbers again
    let html = dnd_core::export::creature_html(dragon);
    assert_eq!(html.matches("+14 to hit").count(), 3, "bite, claw and tail");
    // gaps in one source filled from the other, and its slips fixed
    assert!(lib.creatures["wight"].damage_resistances.iter().any(|r| r.contains("silvered")));
    assert_eq!(lib.creatures["chain_devil"].cr, "8");
    assert_eq!(lib.creatures["giant_elk"].ac, 14);
    // spellcasters know their spells by the app's ids
    let lich = &lib.creatures["lich"];
    assert!(lich.spells.iter().all(|s| lib.spells.contains_key(s)) && lich.spells.contains(&"power_word_kill".to_string()));
}

#[test]
fn the_srd_rules_are_there_to_read() {
    let lib = Library::load_packs(&[content_dir()]);
    let rules: Vec<&Extra> = lib.extras.values().filter(|e| e.tags.iter().any(|t| t == "srd_rules")).collect();
    assert!(rules.len() >= 50, "{} rules extras", rules.len());
    for id in ["srd_mounted_combat", "srd_underwater_combat", "srd_attacking", "srd_environment", "srd_movement", "srd_between_adventures", "srd_madness", "srd_pantheons", "srd_magic_items", "srd_coins"] {
        assert!(lib.extras.contains_key(id), "{id}");
    }
    // every rule to read is in a chapter, and the chapters are the SRD's
    use dnd_core::rule_book;
    let chapters = rule_book::chapters(&lib, true);
    assert!(chapters.iter().all(|(k, _)| *k != rule_book::OTHER.0), "a rule with no chapter");
    assert_eq!(chapters.len(), rule_book::CHAPTERS.len());
    let combat = &chapters.iter().find(|c| c.0 == "combat").unwrap().1;
    assert!(combat.iter().any(|x| x.id == "srd_movement_and_position" && x.entries.iter().any(|r| r.name == "Being Prone")));
    assert!(rule_book::blocks(&lib.extras["srd_combat_sequence"]).contains(&rule_book::Block::Item("4. Take turns. Each participant in the battle takes a turn in initiative order.".into())));
    assert!(rule_book::search(&lib, "squeeze", true).iter().any(|h| h.id == "srd_movement_and_position"));
    for c in ["Grappled", "prone", "Exhaustion"] {
        assert!(rule_book::condition(&lib, c).is_some(), "{c}");
    }
    let shove = &lib.extras["srd_attacking"].entries;
    assert!(shove.iter().any(|r| r.name == "Melee Attacks" && r.text.contains("Shoving a Creature") && r.text.contains("Two-Weapon Fighting")));
    // a dice table rolls: every d100 result has its row
    let madness = &lib.extras["srd_short_term_madness"];
    assert_eq!((madness.mode, madness.die.as_str()), (ExtraMode::Table, "1d100"));
    assert!((1..=100).all(|r| madness.entry_for_roll(r).is_some()));
    // the DM's own chapters stay with the DM; the players' rules they can read
    assert!(lib.extras["srd_madness"].hidden && lib.extras["srd_madness"].entries.len() == 3);
    assert!(!lib.extras["srd_mounted_combat"].hidden);
    // nothing from the web page that isn't the SRD's text
    for e in &rules {
        for t in std::iter::once(&e.description).chain(e.entries.iter().map(|r| &r.text)) {
            assert!(!t.contains("srd:") && !t.contains("Sage Advice") && !t.contains("](") && !t.contains("&emsp;"), "{}", e.id);
        }
    }
}

#[test]
fn every_srd_tool_and_magic_base_is_there() {
    let lib = Library::load_packs(&[content_dir()]);
    // each tool a character can be proficient with in the SRD is an item too
    let names: Vec<String> = lib.items.values().map(|i| i.name.to_lowercase()).collect();
    for t in lib.rules.tools.iter().filter(|t| !t.name.contains("Dragon") && !t.name.starts_with("Vehicles")) {
        assert!(names.contains(&t.name.to_lowercase()), "no item for {}", t.name);
    }
    // every magic item made from a weapon or armor has something to be made from
    for m in lib.items.values().filter(|i| !i.base.is_empty()) {
        assert!(!lib.base_options(m).is_empty(), "{} fits nothing: {}", m.id, m.base);
    }
    let swords: Vec<&str> = lib.base_options(&lib.items["flame_tongue"]).iter().map(|i| i.id.as_str()).collect();
    assert_eq!(swords, ["greatsword", "longsword", "rapier", "scimitar", "shortsword"]);
    let vorpal: Vec<&str> = lib.base_options(&lib.items["vorpal_sword"]).iter().map(|i| i.id.as_str()).collect();
    assert_eq!(vorpal, ["greatsword", "longsword", "scimitar"]);
}

#[test]
fn a_magic_weapon_and_armor_use_what_they_are_made_from() {
    let lib = Library::load_packs(&[content_dir()]);
    let mut ch = Character::new("", "Bran");
    ch.species = "human".into();
    ch.classes = vec![ClassLevel { class: "fighter".into(), level: 1, ..Default::default() }];
    ch.base_abilities = Abilities { str: 16, dex: 10, con: 14, int: 10, wis: 10, cha: 10 };
    let plain = derive(&ch, &lib);
    ch.inventory = vec![
        InventoryItem { item: "weapon_plus_2".into(), base: "rapier".into(), equipped: true, qty: 1, ..Default::default() },
        // only scale mail fits, so nothing has to be picked
        InventoryItem { item: "red_dragon_scale_mail".into(), equipped: true, attuned: true, qty: 1, ..Default::default() },
    ];
    let s = derive(&ch, &lib);
    let rapier = s.attacks.iter().find(|a| a.name.contains("Rapier")).expect("the rapier attack");
    assert_eq!(rapier.name, "Weapon, +2 (Rapier)");
    assert!(rapier.damage.contains("1d8"), "{}", rapier.damage);
    // scale mail 14 + Dex 0 (cap 2) + 1
    assert_eq!(s.ac, 15, "{} before", plain.ac);
    assert!(s.inventory.iter().any(|l| l.name == "Red Dragon Scale Mail" && l.weight == 45.0));
}

#[test]
fn a_book_off_until_a_campaign_turns_it_on() {
    let root = std::env::temp_dir().join(format!("dnd-waiting-{}", std::process::id()));
    let hb = root.join("homebrew");
    std::fs::create_dir_all(hb.join("LATER/feats")).unwrap();
    std::fs::write(hb.join("LATER/pack.toml"), "name = \"Later Book\"\ncampaign_off = true\n").unwrap();
    std::fs::write(hb.join("LATER/feats/late_feat.toml"), "id = \"late_feat\"\nname = \"Late Feat\"\ndescription = \"x\"\n").unwrap();
    let lib = Library::load_packs(&[content_dir(), hb.clone()]);
    let _ = std::fs::remove_dir_all(&root);

    let mut s = dnd_core::model::CampaignSettings::default();
    assert_eq!(lib.waiting_packs(&s), ["homebrew/LATER"]);
    assert!(lib.kept_from_players(Kind::Feat, "late_feat", &s));
    assert!(lib.off_packs(&s).contains(&"homebrew/LATER".to_string()));
    let o = dnd_core::builder::builder_options(&lib, 1);
    let shown = o.keeping(|k, id| lib.excluded_pack(k, id, &lib.waiting_packs(&s)).is_none());
    assert!(o.feats.iter().any(|f| f.id == "late_feat") && !shown.feats.iter().any(|f| f.id == "late_feat"));
    // turned on for this campaign
    s.included_packs.push("homebrew/LATER".into());
    assert!(lib.waiting_packs(&s).is_empty());
    assert!(!lib.kept_from_players(Kind::Feat, "late_feat", &s));
}

#[test]
fn a_books_dm_folder_stays_with_the_dm() {
    let root = std::env::temp_dir().join(format!("dnd-dm-only-{}", std::process::id()));
    let hb = root.join("homebrew");
    std::fs::create_dir_all(hb.join("KIT/dm/items")).unwrap();
    std::fs::create_dir_all(hb.join("KIT/items")).unwrap();
    std::fs::write(hb.join("KIT/pack.toml"), "name = \"Kit Book\"\n").unwrap();
    std::fs::write(hb.join("KIT/dm/items/glow_cup.toml"), "id = \"glow_cup\"\nname = \"Glow cup\"\ncategory = \"wondrous\"\nrarity = \"common\"\ndescription = \"It glows.\"\n").unwrap();
    std::fs::write(hb.join("KIT/items/plain_cup.toml"), "id = \"plain_cup\"\nname = \"Plain cup\"\ncategory = \"gear\"\ndescription = \"A cup.\"\n").unwrap();
    let lib = Library::load_packs(&[content_dir(), hb.clone()]);
    let _ = std::fs::remove_dir_all(&root);
    assert!(lib.warnings.is_empty(), "{:?}", lib.warnings);
    assert!(lib.items.contains_key("glow_cup"), "the DM has it");
    assert!(lib.dm_only(Kind::Item, "glow_cup") && !lib.dm_only(Kind::Item, "plain_cup"));
    let o = dnd_core::builder::builder_options(&lib, 1);
    assert!(!o.items.contains_key("glow_cup") && o.items.contains_key("plain_cup"));
    assert!(!o.item_entries.iter().any(|i| i.id == "glow_cup"));
    // given to a character, its words go with the sheet
    let mut ch = dnd_core::model::Character::default();
    ch.inventory.push(dnd_core::model::InventoryItem { item: "glow_cup".into(), qty: 1, ..Default::default() });
    ch.inventory.push(dnd_core::model::InventoryItem { item: "plain_cup".into(), qty: 1, ..Default::default() });
    let s = dnd_core::sheet::derive(&ch, &lib);
    assert!(s.inventory[0].description.contains("It glows."), "{:?}", s.inventory[0]);
    assert!(s.inventory[1].description.is_empty());
}

#[test]
fn the_zip_scripts_leave_out_every_dm_table() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for script in ["build-homebrew.ps1", "build-homebrew.sh"] {
        let text = std::fs::read_to_string(root.join(script)).unwrap().replace("\\.", ".");
        for f in dnd_core::library::DM_FILES {
            assert!(text.contains(f), "{script} should leave out {f}");
        }
        assert!(text.contains("fateweaving|dm)"), "{script} should leave out dm/ folders");
        assert!(text.contains("pack.toml") && text.contains("^private"), "{script} should leave out private packs");
    }
    let linux = std::fs::read_to_string(root.join("build-linux.sh")).unwrap();
    assert!(linux.contains("^private"), "build-linux.sh should leave out private packs");
}

#[test]
fn feature_dice_are_rolled_and_bracers_need_bare_arms() {
    let lib = Library::load_packs(&[content_dir()]);
    let mut ch = Character::new("pal", "Pal");
    ch.species = "human".into();
    ch.classes = vec![ClassLevel { class: "paladin".into(), level: 11, ..Default::default() }];
    ch.base_abilities = Abilities { str: 16, dex: 10, con: 14, int: 8, wis: 10, cha: 14 };
    ch.inventory = vec![InventoryItem { item: "longsword".into(), qty: 1, equipped: true, ..Default::default() }];
    let s = derive(&ch, &lib);
    let sword = s.attacks.iter().find(|a| a.name == "Longsword").unwrap();
    // Improved Divine Smite: 1d8 radiant rolled with each hit, not a flat +5 on the sword
    assert_eq!(sword.damage, "1d8 + 3", "{:?}", sword);
    assert_eq!(sword.extra_damage.iter().map(|x| (x.dice.as_str(), x.damage_type.as_str())).collect::<Vec<_>>(), [("1d8", "radiant")]);
    assert!(s.warnings.is_empty(), "{:?}", s.warnings);

    // Bracers of Defense: +2 AC with no armor and no shield only
    let ac = |gear: &[&str]| {
        let mut ch = Character::new("m", "M");
        ch.base_abilities.dex = 14;
        ch.inventory = gear.iter().map(|g| InventoryItem { item: g.to_string(), qty: 1, equipped: true, attuned: true, ..Default::default() }).collect();
        derive(&ch, &lib).ac
    };
    assert_eq!(ac(&["bracers_of_defense"]), 14);
    assert_eq!(ac(&["bracers_of_defense", "leather_armor"]), 13, "leather 11 + 2, no bracers");
    assert_eq!(ac(&["bracers_of_defense", "shield"]), 14, "10 + 2 + shield 2, no bracers");
}

#[test]
fn a_dwarf_shrugs_off_poison_and_a_paralyzed_one_fails_dexterity() {
    let lib = Library::load_packs(&[content_dir()]);
    let mut w = dnd_core::World::new(Vec::new());
    w.library = lib;
    let mut ch = Character::new("bo", "Bo");
    ch.species = "dwarf".into();
    ch.base_abilities = Abilities { str: 12, dex: 10, con: 14, int: 10, wis: 10, cha: 10 };
    ch.classes = vec![ClassLevel { class: "fighter".into(), level: 1, ..Default::default() }];
    w.campaign.characters.push(ch);
    let mut c = w.combatant_from_character("bo").unwrap();
    c.hp = 12;
    let cid = c.id.clone();
    w.campaign.encounter.combatants.push(c);
    // Dwarven Resilience: poison damage halved, and a poison save has advantage
    assert_eq!(w.deal_damage(&cid, 6, "poison").0, 3);
    let poison = dnd_core::odds::Call { roll: "save:con", known: true, damage_type: "poison", ..Default::default() };
    let o = w.combatant_odds(&cid, &poison);
    assert_eq!(o.mode, dnd_core::play::RollMode::Advantage, "{o:?}");
    assert!(o.why[0].contains("Dwarven Resilience"), "{o:?}");
    w.campaign.encounter.find_mut(&cid).unwrap().conditions.push("paralyzed".into());
    let dex = dnd_core::odds::Call { roll: "save:dex", known: true, ..Default::default() };
    assert_eq!(w.combatant_odds(&cid, &dex).auto_fail.as_deref(), Some("paralyzed"));
}

#[test]
fn a_rogue_sneaks_a_barbarian_rages_a_paladin_smites_and_a_champion_crits_on_19() {
    use dnd_core::play::{AttackOpts, RollMode};
    let lib = Library::load_packs(&[content_dir()]);
    let mut w = dnd_core::World::new(Vec::new());
    w.library = lib;
    let pc = |id: &str, class: &str, level: u32, sub: Option<&str>, weapon: &str| {
        let mut ch = Character::new(id, id);
        ch.species = "human".into();
        ch.classes = vec![ClassLevel { class: class.into(), subclass: sub.map(String::from), level, ..Default::default() }];
        ch.base_abilities = Abilities { str: 16, dex: 16, con: 14, int: 10, wis: 10, cha: 14 };
        ch.inventory = vec![InventoryItem { item: weapon.into(), qty: 1, equipped: true, ..Default::default() }];
        ch.hp.current = 40;
        ch
    };
    w.campaign.characters = vec![pc("rog", "rogue", 5, None, "rapier"), pc("bar", "barbarian", 9, None, "greataxe"), pc("pal", "paladin", 5, None, "longsword"), pc("cha", "fighter", 3, Some("champion"), "longsword")];
    let mut m = MapState::new("Hall", 10, 5);
    m.cells = vec![".".repeat(10); 5];
    w.campaign.map = m;
    for (id, x, y) in [("rog", 1, 1), ("bar", 3, 1), ("pal", 2, 2), ("cha", 1, 2)] {
        let mut c = w.combatant_from_character(id).unwrap();
        c.pos = Some(dnd_core::grid::Pos::new(x, y));
        w.campaign.encounter.combatants.push(c);
    }
    let mut g = w.combatant_from_creature("goblin", None).unwrap();
    (g.pos, g.hp, g.visible) = (Some(dnd_core::grid::Pos::new(2, 1)), 200, true);
    let gob = g.id.clone();
    w.campaign.encounter.combatants.push(g);
    let attack = |w: &dnd_core::World, id: &str, name: &str| w.sheet(id).unwrap().attacks.iter().position(|a| a.name == name).unwrap();

    // Sneak Attack: 3d6 at 5th level, the barbarian beside the goblin; once a turn
    let s = w.sheet("rog").unwrap();
    assert_eq!(s.sneak_dice, 3);
    let i = attack(&w, "rog", "Rapier");
    let r = w.with_dice(&[15, 5, 10], |w| w.pc_attack("rog", i, &gob, RollMode::Normal)).unwrap().unwrap();
    assert!(r.text.contains("10 piercing (Sneak Attack)"), "{}", r.text);
    assert_eq!(r.damage, 5 + 3 + 10);
    let r = w.with_dice(&[15, 5], |w| w.pc_attack("rog", i, &gob, RollMode::Normal)).unwrap().unwrap();
    assert!(!r.text.contains("Sneak"), "once a turn: {}", r.text);

    // Rage: +3 at 9th level with Strength, only while raging; Brutal Critical: one more die
    let axe = |w: &dnd_core::World| w.sheet("bar").unwrap().attacks.iter().find(|a| a.name == "Greataxe").cloned().unwrap();
    assert_eq!((axe(&w).damage.as_str(), axe(&w).crit_extra), ("1d12 + 3", 1));
    w.campaign.character_mut("bar").unwrap().conditions.push("raging".into());
    assert_eq!(axe(&w).damage, "1d12 + 6");
    assert_eq!(w.sheet("bar").unwrap().attacks_per_action, 2);

    // Divine Smite: the slot goes only on a hit
    let i = attack(&w, "pal", "Longsword");
    let used = |w: &dnd_core::World| w.campaign.character("pal").unwrap().spells.slots_used.first().copied().unwrap_or(0);
    let smite = AttackOpts { smite: 1, ..Default::default() };
    w.with_dice(&[2], |w| w.pc_attack_with("pal", i, &gob, RollMode::Normal, smite)).unwrap().unwrap();
    assert_eq!(used(&w), 0, "a miss spends nothing");
    let r = w.with_dice(&[15, 5, 7], |w| w.pc_attack_with("pal", i, &gob, RollMode::Normal, smite)).unwrap().unwrap();
    assert!(r.text.contains("7 radiant (Divine Smite, level 1 slot)") && r.text.contains("(attack 2 of 2)"), "{}", r.text);
    assert_eq!(used(&w), 1);

    // Improved Critical: a 19 is a critical hit (the longsword's dice doubled: 2d8 as one total)
    assert_eq!(w.sheet("cha").unwrap().attacks.iter().find(|a| a.name == "Longsword").unwrap().crit_range, 19);
    let i = attack(&w, "cha", "Longsword");
    let r = w.with_dice(&[19, 9], |w| w.pc_attack("cha", i, &gob, RollMode::Normal)).unwrap().unwrap();
    assert!(r.text.contains("CRITICAL HIT"), "{}", r.text);

    // Reckless Attack: advantage on the greataxe, and the goblin gets it back
    let i = attack(&w, "bar", "Greataxe");
    let reckless = AttackOpts { reckless: true, ..Default::default() };
    let r = w.with_dice(&[2, 18, 6], |w| w.pc_attack_with("bar", i, &gob, RollMode::Normal, reckless)).unwrap().unwrap();
    assert_eq!(r.hit, Some(true), "{}", r.text);
    let bar = w.campaign.encounter.combatants.iter().find(|c| c.name == "bar").unwrap().id.clone();
    let (mode, why, _) = w.engage(&gob, &bar, &dnd_core::range::Reach::melee(5), "Scimitar", true, RollMode::Normal).unwrap();
    assert_eq!(mode, RollMode::Advantage, "{why}");
    // Brutal Critical: one more d12 on a critical hit (still reckless: two d20s);
    // the player rolls the doubled 2d12, then the Brutal d12
    let r = w.with_dice(&[20, 1, 20, 10], |w| w.pc_attack("bar", i, &gob, RollMode::Normal)).unwrap().unwrap();
    assert_eq!(r.damage, 20 + 6 + 10, "{}", r.text);

    // two light weapons: an off-hand line without the ability modifier
    let mut tw = Character::new("tw", "tw");
    tw.species = "human".into();
    tw.classes = vec![ClassLevel { class: "fighter".into(), level: 1, ..Default::default() }];
    tw.base_abilities = Abilities { str: 16, dex: 10, con: 14, int: 10, wis: 10, cha: 10 };
    tw.inventory = vec![InventoryItem { item: "shortsword".into(), qty: 1, equipped: true, ..Default::default() }, InventoryItem { item: "handaxe".into(), qty: 1, equipped: true, ..Default::default() }];
    let s = dnd_core::sheet::derive(&tw, &w.library);
    let off = s.attacks.iter().find(|a| a.offhand).expect("an off-hand line");
    assert_eq!((off.name.as_str(), off.damage.as_str()), ("Off-hand Handaxe", "1d6"));
}

#[test]
fn hold_person_holds_bless_blesses_and_spells_end_on_time() {
    use dnd_core::play::RollMode;
    let mut w = free_world();
    let pc = |id: &str, class: &str, level: u32, weapon: &str| {
        let mut ch = Character::new(id, id);
        ch.species = "human".into();
        ch.classes = vec![ClassLevel { class: class.into(), level, ..Default::default() }];
        ch.base_abilities = Abilities { str: 14, dex: 14, con: 14, int: 10, wis: 16, cha: 10 };
        ch.inventory = vec![InventoryItem { item: weapon.into(), qty: 1, equipped: true, ..Default::default() }];
        ch.hp.current = 40;
        ch
    };
    w.campaign.characters = vec![pc("ash", "cleric", 5, "mace"), pc("bo", "fighter", 5, "longsword"), pc("wren", "ranger", 2, "longsword")];
    w.campaign.character_mut("ash").unwrap().spells.prepared = vec!["hold_person".into(), "bless".into(), "shield_of_faith".into()];
    w.campaign.character_mut("wren").unwrap().spells.known = vec!["hunters_mark".into()];
    for id in ["ash", "bo", "wren"] {
        let mut c = w.combatant_from_character(id).unwrap();
        c.visible = true;
        w.campaign.encounter.combatants.push(c);
    }
    let mut g = w.combatant_from_creature("goblin", None).unwrap();
    (g.visible, g.hp, g.hp_max) = (true, 100, 100);
    let gob = g.id.clone();
    w.campaign.encounter.combatants.push(g);
    let has = |w: &dnd_core::World, id: &str, k: &str| w.campaign.encounter.find(id).unwrap().conditions.iter().any(|x| x == k);
    let bo = w.pc_combatant("bo").unwrap();

    // Hold Person: a failed Wisdom save (2 - 1 against DC 14) paralyzes the goblin
    let r = w.with_dice(&[2], |w| w.pc_cast("ash", "hold_person", 2, std::slice::from_ref(&gob), RollMode::Normal)).unwrap().unwrap();
    assert!(has(&w, &gob, "paralyzed"), "{}", r.text);
    assert_eq!(w.effects_on(&gob).len(), 1);
    // at the end of its turn it saves again, and 19 frees it
    w.campaign.encounter.active = true;
    w.campaign.encounter.turn = w.campaign.encounter.combatants.iter().position(|c| c.id == gob).unwrap();
    w.with_dice(&[19], |w| w.next_turn()).unwrap();
    assert!(!has(&w, &gob, "paralyzed") && w.effects_on(&gob).is_empty());

    // held again; then Bless, another concentration spell, lets it go
    w.with_dice(&[2], |w| w.pc_cast("ash", "hold_person", 2, std::slice::from_ref(&gob), RollMode::Normal)).unwrap().unwrap();
    assert!(has(&w, &gob, "paralyzed"));
    // Hold Person cast again at another goblin: the first one goes free
    let mut g2 = w.combatant_from_creature("goblin", None).unwrap();
    (g2.visible, g2.hp, g2.hp_max) = (true, 100, 100);
    let gob2 = g2.id.clone();
    w.campaign.encounter.combatants.push(g2);
    w.with_dice(&[2], |w| w.pc_cast("ash", "hold_person", 3, std::slice::from_ref(&gob2), RollMode::Normal)).unwrap().unwrap();
    assert!(has(&w, &gob2, "paralyzed") && !has(&w, &gob, "paralyzed"), "only the newest casting is held");
    assert!(w.effects_on(&gob).is_empty());
    w.with_dice(&[2], |w| w.pc_cast("ash", "hold_person", 2, std::slice::from_ref(&gob), RollMode::Normal)).unwrap().unwrap();
    assert!(has(&w, &gob, "paralyzed") && !has(&w, &gob2, "paralyzed"));
    w.pc_cast("ash", "bless", 1, std::slice::from_ref(&bo), RollMode::Normal).unwrap();
    assert!(!has(&w, &gob, "paralyzed"), "concentrating on Bless now");
    let s = w.sheet("bo").unwrap();
    assert_eq!(s.attacks.iter().find(|a| a.name == "Longsword").unwrap().attack_dice, "1d4");
    assert_eq!(s.saves.iter().find(|x| x.key == "wis").unwrap().dice, "1d4");

    // Shield of Faith: +2 AC for 10 minutes, then it ends
    let ac = w.sheet("bo").unwrap().ac;
    w.pc_cast("ash", "shield_of_faith", 1, std::slice::from_ref(&bo), RollMode::Normal).unwrap();
    assert_eq!(w.sheet("bo").unwrap().ac, ac + 2);
    assert_eq!(w.campaign.encounter.find(&bo).unwrap().ac, ac + 2, "the token knows too");
    assert!(w.sheet("bo").unwrap().attacks.iter().all(|a| a.attack_dice.is_empty()), "Bless ended with it");
    w.campaign.encounter.active = false;
    w.rest("ash", false).unwrap();
    assert_eq!(w.sheet("bo").unwrap().ac, ac, "an hour went by");

    // Hunter's Mark: 1d6 more on the ranger's hits on its target only
    w.with_dice(&[], |w| w.pc_cast("wren", "hunters_mark", 1, std::slice::from_ref(&gob), RollMode::Normal)).unwrap().unwrap();
    let i = w.sheet("wren").unwrap().attacks.iter().position(|a| a.name == "Longsword").unwrap();
    let r = w.with_dice(&[15, 5, 4], |w| w.pc_attack("wren", i, &gob, RollMode::Normal)).unwrap().unwrap();
    assert!(r.text.contains("4 slashing (Hunter's Mark)"), "{}", r.text);
    let i = w.sheet("bo").unwrap().attacks.iter().position(|a| a.name == "Longsword").unwrap();
    let r = w.with_dice(&[15, 5], |w| w.pc_attack("bo", i, &gob, RollMode::Normal)).unwrap().unwrap();
    assert!(!r.text.contains("Hunter"), "{}", r.text);

    // a character held: their player rolls the save, then again at the end of their turn
    let ash = w.pc_combatant("ash").unwrap();
    w.creature_cast(&gob, "hold_person", 2, std::slice::from_ref(&ash), None, RollMode::Normal, 13, 5).unwrap();
    let ask = w.asks_for("ash")[0].id;
    w.with_dice(&[3], |w| w.answer_ask("ash", ask)).unwrap().unwrap();
    assert!(w.campaign.character("ash").unwrap().conditions.iter().any(|x| x == "paralyzed"));
    assert_eq!(w.sheet("ash").unwrap().spell_effects[0].name, "Hold Person");
    w.campaign.encounter.active = true;
    w.campaign.encounter.turn = w.campaign.encounter.combatants.iter().position(|c| c.id == ash).unwrap();
    w.next_turn();
    let again = w.asks_for("ash");
    assert!(again[0].source.contains("Hold Person"), "{:?}", again);
    w.with_dice(&[18], |w| w.answer_ask("ash", again[0].id)).unwrap().unwrap();
    assert!(!w.campaign.character("ash").unwrap().conditions.iter().any(|x| x == "paralyzed"));
    assert!(w.campaign.character("ash").unwrap().spell_effects.is_empty());
}

#[test]
fn cover_opportunity_attacks_dodge_and_disengage_on_the_map() {
    use dnd_core::grid::Pos;
    use dnd_core::play::RollMode;
    let mut w = free_world();
    let mut m = MapState::new("Yard", 12, 6);
    m.cells = vec![".".repeat(12); 6];
    w.campaign.map = m;
    w.campaign.settings.enforce_range = true;
    let mut ch = Character::new("thia", "Thia");
    ch.species = "human".into();
    ch.classes = vec![ClassLevel { class: "fighter".into(), level: 3, ..Default::default() }];
    ch.base_abilities = Abilities { str: 16, dex: 14, con: 14, int: 10, wis: 10, cha: 10 };
    ch.inventory = vec![InventoryItem { item: "longsword".into(), qty: 1, equipped: true, ..Default::default() }];
    ch.hp.current = 40;
    w.campaign.characters.push(ch);
    let mut t = w.combatant_from_character("thia").unwrap();
    (t.pos, t.visible, t.initiative) = (Some(Pos::new(2, 2)), true, 20);
    let thia = t.id.clone();
    w.campaign.encounter.combatants.push(t);
    let mut gobs = Vec::new();
    for (i, at) in [Pos::new(3, 2), Pos::new(9, 2)].into_iter().enumerate() {
        let mut g = w.combatant_from_creature("goblin", Some(&format!("Goblin {}", i + 1))).unwrap();
        (g.pos, g.visible, g.hp, g.hp_max, g.initiative) = (Some(at), true, 100, 100, 10 - i as i32);
        gobs.push(g.id.clone());
        w.campaign.encounter.combatants.push(g);
    }
    let (g1, g2) = (gobs[0].clone(), gobs[1].clone());
    w.campaign.encounter.active = true;
    w.campaign.encounter.turn = 0;
    let scimitar = w.library.creatures["goblin"].actions.iter().position(|a| a.name == "Scimitar").unwrap();
    let sword = w.sheet("thia").unwrap().attacks.iter().position(|a| a.name == "Longsword").unwrap();

    // Thia walks away from Goblin 1: it may attack her as she goes
    w.move_token(&thia, Pos::new(0, 2), true, 6).unwrap();
    let offers = w.campaign.encounter.opportunities.clone();
    assert_eq!(offers.len(), 1);
    assert_eq!(offers[0].by, g1);
    let r = w.with_dice(&[15, 4], |w| w.take_opportunity(offers[0].id, scimitar)).unwrap().unwrap();
    assert!(r.text.starts_with("opportunity attack"), "{}", r.text);
    assert!(w.campaign.encounter.find(&g1).unwrap().reaction_used);
    // back beside it: with its reaction spent, leaving again offers nothing
    w.move_token(&thia, Pos::new(2, 2), false, 0).unwrap();
    w.move_token(&thia, Pos::new(0, 2), true, 6).unwrap();
    assert!(w.campaign.encounter.opportunities.is_empty(), "one reaction a round");
    // with its reaction back, Disengage lets her go
    w.campaign.encounter.find_mut(&g1).unwrap().reaction_used = false;
    w.move_token(&thia, Pos::new(2, 2), false, 0).unwrap();
    w.pc_disengage("thia").unwrap();
    w.move_token(&thia, Pos::new(0, 2), true, 6).unwrap();
    assert!(w.campaign.encounter.opportunities.is_empty(), "disengaged");

    // Goblin 1's turn: it runs from Thia, and she may attack it
    w.move_token(&thia, Pos::new(2, 2), false, 0).unwrap();
    w.next_turn();
    assert_eq!(w.campaign.encounter.current().unwrap().id, g1);
    assert!(!w.campaign.encounter.find(&g1).unwrap().reaction_used, "back at the start of its turn");
    w.move_token(&g1, Pos::new(5, 2), true, 6).unwrap();
    let mine = w.opportunities_for("thia");
    assert_eq!(mine.len(), 1);
    let r = w.with_dice(&[15, 5], |w| w.pc_opportunity("thia", mine[0].id, sword)).unwrap().unwrap();
    assert!(r.text.starts_with("opportunity attack"), "{}", r.text);
    assert!(w.campaign.encounter.find(&thia).unwrap().reaction_used);
    assert!(w.opportunities_for("thia").is_empty());

    // cover: a low wall gives half, a wall all across total; a goblin in the way half
    w.campaign.encounter.find_mut(&g1).unwrap().pos = Some(Pos::new(0, 0));
    assert_eq!(w.cover_between(&thia, &g2), dnd_core::tactics::Cover::None);
    w.campaign.map.walls.push(Wall { x1: 6.0, y1: 2.5, x2: 6.0, y2: 3.0, ..Default::default() });
    assert_eq!(w.cover_between(&thia, &g2), dnd_core::tactics::Cover::Half);
    w.campaign.map.walls[0] = Wall { x1: 6.0, y1: 0.0, x2: 6.0, y2: 6.0, ..Default::default() };
    assert_eq!(w.cover_between(&thia, &g2), dnd_core::tactics::Cover::Total);
    w.campaign.map.walls.clear();
    w.campaign.encounter.find_mut(&g1).unwrap().pos = Some(Pos::new(6, 2));
    assert_eq!(w.cover_between(&thia, &g2), dnd_core::tactics::Cover::Half, "a creature in the way");
    assert_eq!(w.tactics_for("thia").cover, vec![(g2.clone(), "½ cover".to_string())]);
    // a goblin's shortbow at Thia behind a low wall: +2 AC, said in the log
    w.campaign.map.walls.push(Wall { x1: 3.0, y1: 2.5, x2: 3.0, y2: 3.0, ..Default::default() });
    w.campaign.encounter.find_mut(&g1).unwrap().pos = Some(Pos::new(0, 0));
    let bow = w.library.creatures["goblin"].actions.iter().position(|a| a.name == "Shortbow").unwrap();
    let r = w.with_dice(&[10, 3], |w| w.creature_attack(&g2, bow, &thia, RollMode::Normal)).unwrap().unwrap();
    assert!(r.text.contains("has half cover: +2 AC"), "{}", r.text);

    // Dodge: attacks against it at disadvantage, its Dexterity saves at advantage
    w.campaign.map.walls.clear();
    w.take_dodge(&g2).unwrap();
    let (mode, why, _) = w.engage(&thia, &g2, &dnd_core::range::Reach::parse("80/320 ft."), "Arrow", true, RollMode::Normal).unwrap();
    assert_eq!(mode, RollMode::Disadvantage, "{why}");
    let o = w.combatant_odds(&g2, &dnd_core::odds::Call { roll: "save:dex", ..Default::default() });
    assert_eq!(o.mode, RollMode::Advantage);
    // until its own turn starts
    w.campaign.encounter.turn = w.campaign.encounter.combatants.iter().position(|c| c.id == g1).unwrap();
    w.next_turn();
    assert!(!w.campaign.encounter.find(&g2).unwrap().conditions.iter().any(|x| x == "dodging"));
}

#[test]
fn feature_uses_heal_surge_ki_inspire_turn_cure_recover_and_luck() {
    use dnd_core::play::{AttackOpts, RollMode};
    let mut w = free_world();
    let add = |w: &mut dnd_core::World, id: &str, species: &str, class: &str, level: u32, hp: i32| {
        let mut ch = Character::new(id, id);
        ch.species = species.into();
        ch.classes = vec![ClassLevel { class: class.into(), level, ..Default::default() }];
        ch.base_abilities = Abilities { str: 14, dex: 16, con: 14, int: 16, wis: 16, cha: 16 };
        ch.hp.current = hp;
        w.campaign.characters.push(ch);
        let mut c = w.combatant_from_character(id).unwrap();
        c.visible = true;
        let cid = c.id.clone();
        w.campaign.encounter.combatants.push(c);
        cid
    };
    let fig = add(&mut w, "fig", "human", "fighter", 3, 1);
    let monk = add(&mut w, "monk", "human", "monk", 5, 30);
    let bard = add(&mut w, "bard", "human", "bard", 5, 30);
    let cle = add(&mut w, "cle", "human", "cleric", 5, 30);
    let pal = add(&mut w, "pal", "human", "paladin", 2, 20);
    let orc = add(&mut w, "orc", "half_orc", "fighter", 9, 5);
    let mut foes = Vec::new();
    for (t, name) in [("goblin", "Goblin"), ("zombie", "Zombie"), ("ghoul", "Ghoul")] {
        let mut g = w.combatant_from_creature(t, Some(name)).unwrap();
        (g.visible, g.hp, g.hp_max) = (true, 50, 50);
        foes.push(g.id.clone());
        w.campaign.encounter.combatants.push(g);
    }
    let (gob, zom, ghoul) = (foes[0].clone(), foes[1].clone(), foes[2].clone());
    w.campaign.encounter.active = true;
    let turn_of = |w: &mut dnd_core::World, id: &str| w.campaign.encounter.turn = w.campaign.encounter.combatants.iter().position(|c| c.id == id).unwrap();

    // Second Wind: the player's d10 plus the fighter level, once a rest
    turn_of(&mut w, &fig);
    let r = w.with_dice(&[7], |w| w.use_feature("fig", "Second Wind", "", 0, "")).unwrap().unwrap();
    assert!(r.text.contains("7 + 3 = 10"), "{}", r.text);
    assert_eq!(w.campaign.character("fig").unwrap().hp.current, 11);
    assert!(w.use_feature("fig", "Second Wind", "", 0, "").is_err(), "used up");
    // Action Surge: the attacks start over, once a turn
    w.campaign.encounter.find_mut(&fig).unwrap().attacks_made = 1;
    w.use_feature("fig", "Action Surge", "", 0, "").unwrap();
    assert_eq!(w.campaign.encounter.find(&fig).unwrap().attacks_made, 0);
    // not on someone else's turn
    assert!(w.use_feature("monk", "Ki", "", 0, "patient").is_err());

    // Ki: Flurry of Blows after the Attack action; Stunning Strike on a hit
    turn_of(&mut w, &monk);
    assert!(w.use_feature("monk", "Ki", "", 0, "flurry").is_err(), "only after attacking");
    w.campaign.encounter.find_mut(&monk).unwrap().attacks_made = 1;
    w.use_feature("monk", "Ki", "", 0, "flurry").unwrap();
    let fist = w.sheet("monk").unwrap().attacks.iter().position(|a| a.name == "Unarmed Strike").unwrap();
    let opts = AttackOpts { stun: true, ..Default::default() };
    let r = w.with_dice(&[15, 3, 1], |w| w.pc_attack_with("monk", fist, &gob, RollMode::Normal, opts)).unwrap().unwrap();
    assert!(r.text.contains("Stunning Strike") && r.text.contains("Flurry of Blows 1 of 2"), "{}", r.text);
    assert!(w.campaign.encounter.find(&gob).unwrap().conditions.iter().any(|c| c == "stunned"));
    assert_eq!(w.uses_left("monk", "Ki"), 3);
    // stunned until the end of the monk's next turn
    for _ in 0..w.campaign.encounter.combatants.len() {
        w.next_turn();
    }
    assert_eq!(w.campaign.encounter.current().unwrap().id, monk);
    assert!(w.campaign.encounter.find(&gob).unwrap().conditions.iter().any(|c| c == "stunned"));
    w.next_turn();
    assert!(!w.campaign.encounter.find(&gob).unwrap().conditions.iter().any(|c| c == "stunned"));

    // Bardic Inspiration: a d8 at 5th level, added to the next attack
    turn_of(&mut w, &bard);
    w.use_feature("bard", "Bardic Inspiration", &fig, 0, "").unwrap();
    assert_eq!(w.campaign.character("fig").unwrap().inspired.as_ref().unwrap().die, "d8");
    assert!(w.use_feature("bard", "Bardic Inspiration", &bard, 0, "").is_err(), "not to themself");
    turn_of(&mut w, &fig);
    let sword = 0;
    let r = w.with_dice(&[10, 5, 4], |w| w.pc_attack_with("fig", sword, &gob, RollMode::Normal, AttackOpts { inspire: true, ..Default::default() })).unwrap().unwrap();
    assert!(r.text.contains("Bardic Inspiration"), "{}", r.text);
    assert!(w.campaign.character("fig").unwrap().inspired.is_none());

    // Turn Undead: the zombie (CR 1/4) is destroyed, the ghoul turned until hurt
    turn_of(&mut w, &cle);
    let r = w.with_dice(&[2, 3], |w| w.use_feature("cle", "Channel Divinity: Turn Undead", "", 0, "")).unwrap().unwrap();
    assert!(r.text.contains("Zombie is destroyed"), "{}", r.text);
    assert_eq!(w.campaign.encounter.find(&zom).unwrap().hp, 0);
    assert!(w.campaign.encounter.find(&ghoul).unwrap().conditions.iter().any(|c| c == "turned"));
    assert!(w.campaign.encounter.find(&gob).unwrap().conditions.iter().all(|c| c != "turned"), "not undead");
    w.deal_damage_as(&ghoul, 3, "fire", false);
    assert!(w.campaign.encounter.find(&ghoul).unwrap().conditions.iter().all(|c| c != "turned"));

    // Lay on Hands: points from the pool on someone, or 5 to end poison
    turn_of(&mut w, &pal);
    w.use_feature("pal", "Lay on Hands", &fig, 4, "").unwrap();
    assert_eq!(w.campaign.character("fig").unwrap().hp.current, 15);
    w.add_condition(&fig, "poisoned");
    w.use_feature("pal", "Lay on Hands", &fig, 0, "cure").unwrap();
    assert!(w.campaign.character("fig").unwrap().conditions.iter().all(|c| c != "poisoned"));
    assert_eq!(w.uses_left("pal", "Lay on Hands"), 1);
    assert!(w.use_feature("pal", "Lay on Hands", &ghoul, 1, "").is_err(), "not on undead");

    // Relentless Endurance: down to 1 instead of 0, once
    w.deal_damage_as(&orc, 8, "slashing", false);
    assert_eq!(w.campaign.encounter.find(&orc).unwrap().hp, 1);
    w.deal_damage_as(&orc, 3, "slashing", false);
    assert_eq!(w.campaign.encounter.find(&orc).unwrap().hp, 0);

    // Indomitable: a failed save rolled again, the new roll standing
    let effect = dnd_core::asks::AskEffect { combatant: fig.clone(), source: "Trap".into(), kind: "save".into(), ..Default::default() };
    w.campaign.characters.iter_mut().find(|c| c.id == "fig").unwrap().classes[0].level = 9;
    let call = dnd_core::odds::Call { roll: "save:con", ..Default::default() };
    let ask = w.ask_for("fig", "save:con", Some(15), &call, effect).unwrap();
    let r = w.with_dice(&[2], |w| w.answer_ask("fig", ask)).unwrap().unwrap();
    assert!(r.text.contains("Indomitable may change it"), "{}", r.text);
    assert_eq!(w.asks_for("fig")[0].chance, vec!["Indomitable".to_string()]);
    let r = w.with_dice(&[18], |w| w.second_chance("fig", ask, "Indomitable")).unwrap().unwrap();
    assert!(r.total >= 15, "{}", r.text);
    assert!(w.asks_for("fig").is_empty());

    // out of the fight: Arcane Recovery brings back slots up to half the wizard level
    w.campaign.encounter.active = false;
    let mut wiz = Character::new("wiz", "Wiz");
    wiz.species = "human".into();
    wiz.classes = vec![ClassLevel { class: "wizard".into(), level: 4, ..Default::default() }];
    wiz.hp.current = 20;
    wiz.spells.slots_used = vec![2, 1];
    w.campaign.characters.push(wiz);
    assert!(w.use_feature("wiz", "Arcane Recovery", "", 0, "2,1").is_err(), "3 levels is too many at 4th");
    w.use_feature("wiz", "Arcane Recovery", "", 0, "2").unwrap();
    assert_eq!(w.campaign.character("wiz").unwrap().spells.slots_used[1], 0);
    // Font of Magic: points into a slot, kept until a long rest
    let mut sor = Character::new("sor", "Sor");
    sor.species = "human".into();
    sor.classes = vec![ClassLevel { class: "sorcerer".into(), level: 3, ..Default::default() }];
    sor.hp.current = 20;
    w.campaign.characters.push(sor);
    let before = w.sheet("sor").unwrap().spell_slots[0];
    w.use_feature("sor", "Font of Magic", "", 0, "slot:1").unwrap();
    assert_eq!(w.sheet("sor").unwrap().spell_slots[0], before + 1);
    assert_eq!(w.uses_left("sor", "Font of Magic"), 1);
    w.use_feature("sor", "Font of Magic", "", 0, "points:1").unwrap();
    assert_eq!(w.uses_left("sor", "Font of Magic"), 2);
}

#[test]
fn stroke_of_luck_cleansing_touch_and_sacred_weapon() {
    use dnd_core::play::{AttackOpts, RollMode};
    let mut w = free_world();
    let add = |w: &mut dnd_core::World, id: &str, class: &str, sub: Option<&str>, level: u32| {
        let mut ch = Character::new(id, id);
        ch.species = "human".into();
        ch.classes = vec![ClassLevel { class: class.into(), subclass: sub.map(String::from), level, ..Default::default() }];
        ch.base_abilities = Abilities { str: 16, dex: 16, con: 14, int: 10, wis: 10, cha: 16 };
        ch.hp.current = 60;
        w.campaign.characters.push(ch);
        let mut c = w.combatant_from_character(id).unwrap();
        c.visible = true;
        let cid = c.id.clone();
        w.campaign.encounter.combatants.push(c);
        cid
    };
    let rog = add(&mut w, "rog", "rogue", None, 20);
    let pal = add(&mut w, "pal", "paladin", Some("devotion"), 14);
    let mut g = w.combatant_from_creature("goblin", Some("Goblin")).unwrap();
    (g.visible, g.hp, g.hp_max) = (true, 80, 80);
    let gob = g.id.clone();
    w.campaign.encounter.combatants.push(g);
    w.campaign.encounter.active = true;

    // Stroke of Luck: the miss becomes a hit
    w.campaign.encounter.turn = 0;
    let dagger = w.sheet("rog").unwrap().attacks.iter().position(|a| a.name == "Unarmed Strike").unwrap();
    let r = w.with_dice(&[2], |w| w.pc_attack_with("rog", dagger, &gob, RollMode::Normal, AttackOpts { sneak: false, ..Default::default() })).unwrap().unwrap();
    assert_eq!(r.hit, Some(false));
    assert_eq!(w.tactics_for("rog").luck, "Goblin");
    let r = w.with_dice(&[3], |w| w.stroke_of_luck("rog")).unwrap().unwrap();
    assert_eq!(r.hit, Some(true), "{}", r.text);
    assert_eq!(w.uses_left("rog", "Stroke of Luck"), 0);
    assert!(w.tactics_for("rog").luck.is_empty());

    // Sacred Weapon: +Cha to attack rolls for a minute
    w.campaign.encounter.turn = 1;
    let before = w.sheet("pal").unwrap().attacks[0].bonus;
    w.use_feature("pal", "Channel Divinity: Sacred Weapon", "", 0, "").unwrap();
    assert_eq!(w.sheet("pal").unwrap().attacks[0].bonus, before + 3);
    // Cleansing Touch ends a spell on someone touched
    let spell = w.library.spells.get("bane").cloned().unwrap();
    let mut hold = dnd_core::spell_effects::hold_of(&spell, 1, 13).unwrap();
    hold.by_name = "Cultist".into();
    w.put_effect(&rog, hold);
    assert_eq!(w.effects_on(&rog).len(), 1);
    w.use_feature("pal", "Cleansing Touch", &rog, 0, "").unwrap();
    assert!(w.effects_on(&rog).is_empty());
    assert!(w.use_feature("pal", "Cleansing Touch", &pal, 0, "").is_err(), "Sacred Weapon isn't a spell");
}

#[test]
fn automatic_class_and_species_features() {
    use dnd_core::play::{AttackOpts, OpenHand, RollMode};
    let mut w = free_world();
    let add = |w: &mut dnd_core::World, id: &str, species: &str, class: &str, sub: Option<&str>, level: u32, hp: i32| {
        let mut ch = Character::new(id, id);
        ch.species = species.into();
        ch.classes = vec![ClassLevel { class: class.into(), level, subclass: sub.map(String::from), ..Default::default() }];
        ch.base_abilities = Abilities { str: 14, dex: 16, con: 14, int: 16, wis: 16, cha: 16 };
        ch.hp.current = hp;
        w.campaign.characters.push(ch);
        let mut c = w.combatant_from_character(id).unwrap();
        c.visible = true;
        let cid = c.id.clone();
        w.campaign.encounter.combatants.push(c);
        cid
    };
    let rog = add(&mut w, "rog", "halfling", "rogue", None, 11, 40);
    w.campaign.character_mut("rog").unwrap().skill_proficiencies = vec!["insight".into()];
    let pal = add(&mut w, "pal", "human", "paladin", None, 10, 60);
    let barb = add(&mut w, "barb", "human", "barbarian", Some("berserker"), 11, 5);
    let monk = add(&mut w, "monk", "human", "monk", Some("open_hand"), 6, 40);
    let cle = add(&mut w, "cle", "human", "cleric", Some("life_domain"), 8, 20);
    let _wiz = add(&mut w, "wiz", "human", "wizard", Some("evocation"), 10, 40);
    let wlk = add(&mut w, "wlk", "human", "warlock", Some("fiend"), 1, 10);
    let champ = add(&mut w, "champ", "human", "fighter", Some("champion"), 18, 10);
    let elu = add(&mut w, "elu", "human", "rogue", None, 18, 60);
    for (id, spells) in [("wiz", vec!["acid_splash", "fireball"]), ("cle", vec!["cure_wounds"])] {
        let ch = w.campaign.character_mut(id).unwrap();
        ch.spells.known = spells.iter().map(|s| s.to_string()).collect();
        ch.spells.prepared = ch.spells.known.clone();
    }
    let mut foes = Vec::new();
    for _ in 0..2 {
        let mut g = w.combatant_from_creature("goblin", None).unwrap();
        (g.visible, g.hp, g.hp_max) = (true, 50, 50);
        foes.push(g.id.clone());
        w.campaign.encounter.combatants.push(g);
    }
    let (gob, gob2) = (foes[0].clone(), foes[1].clone());
    w.campaign.encounter.active = true;
    let hp = |w: &dnd_core::World, id: &str| w.campaign.encounter.find(id).unwrap().hp;
    let has = |w: &dnd_core::World, id: &str, k: &str| w.campaign.encounter.find(id).unwrap().conditions.iter().any(|x| x == k);

    // Aura of Protection: the paladin's Charisma on everyone else's saves, not twice on their own
    let wis = |w: &dnd_core::World, id: &str| w.sheet(id).unwrap().saves.iter().find(|x| x.key == "wis").unwrap().bonus;
    assert_eq!(w.roll_line("rog", "save:wis").unwrap().1, wis(&w, "rog") + 3);
    assert_eq!(w.roll_line("pal", "save:wis").unwrap().1, wis(&w, "pal"));
    // Aura of Courage: no one near is frightened; Mindless Rage: no charm while raging
    assert!(!w.add_condition(&rog, "frightened"));
    w.add_condition(&barb, "raging");
    assert!(!w.add_condition(&barb, "charmed"));
    assert!(w.add_condition(&rog, "charmed"));
    // a paladin knocked out gives nothing
    w.add_condition(&pal, "unconscious");
    assert_eq!(w.roll_line("rog", "save:wis").unwrap().1, wis(&w, "rog"));
    assert!(w.add_condition(&rog, "frightened"));
    w.campaign.encounter.find_mut(&pal).unwrap().conditions.clear();
    w.campaign.encounter.find_mut(&rog).unwrap().conditions.clear();
    w.campaign.character_mut("rog").unwrap().conditions.clear();

    // Potent Cantrip: a made save against acid splash still takes half
    let r = w.with_dice(&[4, 4, 20], |w| w.pc_cast("wiz", "acid_splash", 0, std::slice::from_ref(&gob), RollMode::Normal)).unwrap().unwrap();
    assert_eq!(hp(&w, &gob), 46, "{}", r.text);
    // Empowered Evocation: + Intelligence on fireball; Evasion on the rogue's save
    let r = w.with_dice(&[1, 1, 1, 1, 1, 1, 1, 1, 2], |w| w.pc_cast("wiz", "fireball", 3, &[gob.clone(), rog.clone()], RollMode::Normal)).unwrap().unwrap();
    assert_eq!(hp(&w, &gob), 46 - 11, "{}", r.text);
    let ask = w.campaign.asks.iter().find(|a| a.character == "rog").cloned().unwrap();
    let e = ask.effect.as_ref().unwrap();
    assert_eq!((e.fail_damage, e.save_damage), (5, 0));
    let before = hp(&w, &rog);
    w.with_dice(&[15], |w| w.answer_ask("rog", ask.id)).unwrap().unwrap();
    assert_eq!(hp(&w, &rog), before, "a made save takes nothing");

    // Lucky: a 1 on the d20 may be rolled again; Reliable Talent: a trained skill counts 9 or lower as 10
    let ask = |w: &mut dnd_core::World, roll: &str| {
        w.ask_for_roll(&["rog".to_string()], &dnd_core::asks::Asking { roll: roll.into(), ..Default::default() });
        w.campaign.asks.iter().rev().find(|a| a.character == "rog" && a.total.is_none()).unwrap().id
    };
    let id = ask(&mut w, "check:str");
    w.with_dice(&[1], |w| w.answer_ask("rog", id)).unwrap().unwrap();
    assert_eq!(w.asks_for("rog").iter().find(|a| a.id == id).unwrap().chance, vec!["Lucky".to_string()]);
    let r = w.with_dice(&[12], |w| w.second_chance("rog", id, "Lucky")).unwrap().unwrap();
    assert!(r.text.contains("12"), "{}", r.text);
    assert!(w.asks_for("rog").iter().all(|a| a.id != id));
    let id = ask(&mut w, "skill:insight");
    let r = w.with_dice(&[3], |w| w.answer_ask("rog", id)).unwrap().unwrap();
    assert!(r.text.contains("Reliable Talent"), "{}", r.text);

    // Uncanny Dodge: half of a hit back, with the reaction
    let before = hp(&w, &rog);
    w.with_dice(&[19, 4], |w| w.creature_attack(&gob, 0, &rog, RollMode::Normal)).unwrap().unwrap();
    let took = before - hp(&w, &rog);
    assert!(took > 0);
    assert_eq!(w.tactics_for("rog").hit_reactions, vec!["Uncanny Dodge".to_string()]);
    w.react_to_hit("rog", "Uncanny Dodge").unwrap();
    assert_eq!(hp(&w, &rog), before - took / 2);
    assert!(w.tactics_for("rog").hit.is_none());
    // Deflect Missiles: 1d10 + Dexterity + monk level off an arrow
    let before = hp(&w, &monk);
    w.with_dice(&[19, 5], |w| w.creature_attack(&gob, 1, &monk, RollMode::Normal)).unwrap().unwrap();
    assert!(hp(&w, &monk) < before);
    assert_eq!(w.tactics_for("monk").hit_reactions, vec!["Deflect Missiles".to_string()]);
    let r = w.with_dice(&[5], |w| w.react_to_hit("monk", "Deflect Missiles")).unwrap().unwrap();
    assert!(r.text.contains("caught"), "{}", r.text);
    assert_eq!(hp(&w, &monk), before);

    // Relentless Rage: a DC 10 save at 0 while raging, then DC 15
    w.deal_damage_as(&barb, 10, "fire", false);
    let a = w.campaign.asks.iter().rev().find(|a| a.character == "barb").cloned().unwrap();
    assert_eq!(a.dc, Some(10));
    w.with_dice(&[15], |w| w.answer_ask("barb", a.id)).unwrap().unwrap();
    assert_eq!(hp(&w, &barb), 1);
    assert!(!has(&w, &barb, "unconscious"));
    w.deal_damage_as(&barb, 10, "fire", false);
    assert_eq!(w.campaign.asks.iter().rev().find(|a| a.character == "barb" && a.total.is_none()).unwrap().dc, Some(15));

    // Divine Strike: once a turn, on the cleric's first hit
    let fist = |w: &dnd_core::World, id: &str| w.sheet(id).unwrap().attacks.iter().position(|a| a.name == "Unarmed Strike").unwrap();
    let f = fist(&w, "cle");
    let r = w.with_dice(&[18, 5], |w| w.pc_attack_with("cle", f, &gob2, RollMode::Normal, AttackOpts::default())).unwrap().unwrap();
    assert!(r.text.contains("Divine Strike"), "{}", r.text);
    let r = w.with_dice(&[18], |w| w.pc_attack_with("cle", f, &gob2, RollMode::Normal, AttackOpts::default())).unwrap().unwrap();
    assert!(!r.text.contains("Divine Strike"), "{}", r.text);
    // Disciple of Life and Blessed Healer: cure wounds heals 2 + 1 more, and the cleric 3
    let (rog_hp, cle_hp) = (hp(&w, &rog), hp(&w, &cle));
    w.with_dice(&[4], |w| w.pc_cast("cle", "cure_wounds", 1, std::slice::from_ref(&rog), RollMode::Normal)).unwrap().unwrap();
    assert_eq!(hp(&w, &rog), rog_hp + 4 + 3 + 3);
    assert_eq!(hp(&w, &cle), cle_hp + 3);

    // Open Hand Technique: a Flurry of Blows hit knocks the goblin prone on a failed save
    let pos = w.campaign.encounter.combatants.iter().position(|c| c.id == monk).unwrap();
    w.campaign.encounter.turn = pos;
    w.campaign.encounter.find_mut(&monk).unwrap().attacks_made = 1;
    w.use_feature("monk", "Ki", "", 0, "flurry").unwrap();
    let f = fist(&w, "monk");
    let r = w.with_dice(&[18, 3, 1], |w| w.pc_attack_with("monk", f, &gob2, RollMode::Normal, AttackOpts { open_hand: OpenHand::Prone, ..Default::default() })).unwrap().unwrap();
    assert!(r.text.contains("Open Hand Technique"), "{}", r.text);
    assert!(has(&w, &gob2, "prone"));

    // Dark One's Blessing: dropping a foe gives temporary hit points
    w.campaign.encounter.find_mut(&gob).unwrap().hp = 1;
    let f = fist(&w, "wlk");
    w.with_dice(&[18], |w| w.pc_attack_with("wlk", f, &gob, RollMode::Normal, AttackOpts::default())).unwrap().unwrap();
    assert_eq!(w.campaign.encounter.find(&wlk).unwrap().temp_hp, 3 + 1);

    // Lucky on an attack: a 1 may be rolled again
    let f = fist(&w, "rog");
    w.with_dice(&[1, 1], |w| w.pc_attack_with("rog", f, &gob2, RollMode::Normal, AttackOpts { sneak: false, ..Default::default() })).unwrap().unwrap();
    assert!(!w.tactics_for("rog").lucky.is_empty());
    let r = w.with_dice(&[15, 15], |w| w.lucky_attack("rog")).unwrap().unwrap();
    assert!(r.text.starts_with("Lucky"), "{}", r.text);
    assert!(w.lucky_attack("rog").is_err(), "once");

    // Elusive: no advantage against them
    w.campaign.encounter.find_mut(&gob2).unwrap().conditions.clear();
    let (mode, note, _) = w.engage(&gob2, &elu, &dnd_core::range::Reach::default(), "Scimitar", true, RollMode::Advantage).unwrap();
    assert_eq!(mode, RollMode::Normal, "{note}");
    let (mode, _, _) = w.engage(&gob2, &rog, &dnd_core::range::Reach::default(), "Scimitar", true, RollMode::Advantage).unwrap();
    assert_eq!(mode, RollMode::Advantage, "not before 18th level");

    // Survivor: hit points back at the start of the champion's turn
    let pos = w.campaign.encounter.combatants.iter().position(|c| c.id == champ).unwrap();
    w.campaign.encounter.turn = pos - 1;
    let before = hp(&w, &champ);
    w.next_turn();
    assert_eq!(hp(&w, &champ), before + 5 + 2);
}

#[test]
fn items_in_play() {
    use dnd_core::item_use::charges_of;
    use dnd_core::play::RollMode;
    let mut w = free_world();
    let item = |w: &dnd_core::World, id: &str| w.library.items.get(id).unwrap().clone();

    // charges read from the SRD's own words
    let c = charges_of(&w.library, &item(&w, "wand_of_magic_missiles")).unwrap();
    assert_eq!((c.max, c.regain.as_str(), c.destroy), (7, "1d6 + 1", true));
    assert!(c.spells.len() == 1 && c.spells[0].spell == "magic_missile" && c.spells[0].upcast);
    let c = charges_of(&w.library, &item(&w, "wand_of_fireballs")).unwrap();
    assert_eq!((c.dc, c.spells[0].spell.as_str()), (15, "fireball"));
    let c = charges_of(&w.library, &item(&w, "staff_of_healing")).unwrap();
    assert_eq!((c.max, c.regain.as_str()), (10, "1d6 + 4"));
    let cure = c.spells.iter().find(|s| s.spell == "cure_wounds").unwrap();
    assert!(cure.per_level && cure.max_level == 4);
    assert_eq!(c.spells.iter().find(|s| s.spell == "lesser_restoration").unwrap().cost, 2);
    assert_eq!(c.spells.iter().find(|s| s.spell == "mass_cure_wounds").unwrap().cost, 5);
    let c = charges_of(&w.library, &item(&w, "staff_of_fire")).unwrap();
    assert_eq!(c.spells.iter().find(|s| s.spell == "fireball").unwrap().cost, 3);
    assert_eq!(c.spells.iter().find(|s| s.spell == "wall_of_fire").unwrap().cost, 4);

    let add = |w: &mut dnd_core::World, id: &str, species: &str, class: &str, level: u32, str: i32, gear: &[(&str, u32, bool)]| {
        let mut ch = Character::new(id, id);
        ch.species = species.into();
        ch.classes = vec![ClassLevel { class: class.into(), level, ..Default::default() }];
        ch.base_abilities = Abilities { str, dex: 14, con: 14, int: 14, wis: 14, cha: 14 };
        ch.hp.current = 5;
        ch.inventory = gear.iter().map(|(i, q, e)| InventoryItem { item: i.to_string(), qty: *q, equipped: *e, ..Default::default() }).collect();
        w.campaign.characters.push(ch);
    };
    add(&mut w, "ann", "human", "fighter", 5, 14, &[("potion_of_healing", 2, false), ("potion_of_heroism", 1, false), ("potion_of_fire_resistance", 1, false), ("potion_of_hill_giant_strength", 1, false), ("potion_of_clairvoyance", 1, false)]);
    let qty = |w: &dnd_core::World, ch: &str, id: &str| w.campaign.character(ch).unwrap().inventory.iter().find(|i| i.item == id).map(|i| i.qty).unwrap_or(0);

    // out of a fight: drunk, rolled by the player, one fewer
    let r = w.with_dice(&[7], |w| w.pc_use_item("ann", "potion_of_healing", "")).unwrap().unwrap();
    assert!(r.text.contains("drinks Potion of Healing"), "{}", r.text);
    assert_eq!(w.campaign.character("ann").unwrap().hp.current, 5 + 7 + 2);
    assert_eq!(qty(&w, "ann", "potion_of_healing"), 1);
    // Heroism: 10 temporary hit points and Bless for an hour, no concentration
    w.with_dice(&[], |w| w.pc_use_item("ann", "potion_of_heroism", "")).unwrap().unwrap();
    let s = w.sheet("ann").unwrap();
    assert_eq!(s.hp_temp, 10);
    assert!(s.attacks[0].attack_dice.contains("1d4"), "{:?}", s.attacks[0]);
    let e = s.spell_effects.iter().find(|e| e.name == "Potion of Heroism").unwrap();
    assert_eq!((e.rounds_left, e.concentration), (Some(600), false));
    assert_eq!(qty(&w, "ann", "potion_of_heroism"), 0);
    // resistance and a giant's Strength, for an hour
    w.pc_use_item("ann", "potion_of_fire_resistance", "").unwrap();
    w.pc_use_item("ann", "potion_of_hill_giant_strength", "").unwrap();
    let s = w.sheet("ann").unwrap();
    assert!(s.damage_resistances.iter().any(|r| r.eq_ignore_ascii_case("fire")), "{:?}", s.damage_resistances);
    assert_eq!(s.abilities.str, 21);
    // nothing the app does: still drunk, and the DM is told
    let r = w.pc_use_item("ann", "potion_of_clairvoyance", "").unwrap();
    assert!(r.text.contains("your DM tells"), "{}", r.text);
    // a long rest (a dawn) and the hour is long gone
    w.rest("ann", true).unwrap();
    assert!(w.sheet("ann").unwrap().spell_effects.is_empty());

    // ---- a fight
    add(&mut w, "bo", "human", "fighter", 5, 14, &[("healers_kit", 1, false), ("potion_of_poison", 1, false), ("wand_of_magic_missiles", 1, false), ("longbow", 1, true), ("arrows_20", 1, false)]);
    add(&mut w, "cy", "human", "fighter", 5, 14, &[]);
    w.campaign.character_mut("bo").unwrap().hp.current = 30;
    let mut ids = Vec::new();
    for id in ["bo", "cy"] {
        let mut c = w.combatant_from_character(id).unwrap();
        c.visible = true;
        ids.push(c.id.clone());
        w.campaign.encounter.combatants.push(c);
    }
    let mut g = w.combatant_from_creature("goblin", None).unwrap();
    (g.visible, g.hp, g.hp_max) = (true, 50, 50);
    let gob = g.id.clone();
    w.campaign.encounter.combatants.push(g);
    w.campaign.encounter.active = true;
    w.campaign.encounter.turn = 0;
    let (bo, cy) = (ids[0].clone(), ids[1].clone());
    // a healer's kit stabilizes the dying, a use at a time
    w.campaign.character_mut("cy").unwrap().hp.current = 0;
    w.sync_combatant_from_pc("cy");
    assert!(w.pc_use_item("bo", "healers_kit", &bo).is_err(), "bo isn't dying");
    let r = w.pc_use_item("bo", "healers_kit", &cy).unwrap();
    assert!(r.text.contains("is stable"), "{}", r.text);
    assert!(w.campaign.character("cy").unwrap().conditions.iter().any(|c| c == "stable"));
    let kit = w.sheet("bo").unwrap().inventory.into_iter().find(|i| i.item == "healers_kit").unwrap();
    assert_eq!((kit.qty, kit.charges), (1, Some((9, 10))));
    // only on your own turn
    assert!(w.pc_use_item("cy", "healers_kit", "").is_err());
    // a Potion of Poison: the damage, then a save the player is asked for
    let r = w.with_dice(&[6], |w| w.pc_use_item("bo", "potion_of_poison", "")).unwrap().unwrap();
    assert!(r.text.contains("takes 6 poison") && r.text.contains("waiting for their roll"), "{}", r.text);

    // a wand: the spell through the usual casting, its charges spent
    let cast = |w: &mut dnd_core::World, charges: u32, last: u32| {
        let mut dice = vec![2];
        loop {
            let mut d = dice.clone();
            match w.with_dice(&d, |w| w.pc_item_cast("bo", "wand_of_magic_missiles", "magic_missile", charges, std::slice::from_ref(&gob), None, RollMode::Normal)) {
                Ok(r) => return r.unwrap(),
                Err(ask) if ask.sides == 20 => {
                    d.push(last);
                    return w.with_dice(&d, |w| w.pc_item_cast("bo", "wand_of_magic_missiles", "magic_missile", charges, std::slice::from_ref(&gob), None, RollMode::Normal)).unwrap().unwrap();
                }
                Err(_) => dice.push(2),
            }
        }
    };
    let r = cast(&mut w, 2, 1);
    assert!(r.text.contains("from Wand of Magic Missiles at level 2") && r.text.contains("5 of 7 charges left"), "{}", r.text);
    // the last charge: a d20, and on a 1 it crumbles
    w.campaign.character_mut("bo").unwrap().inventory.iter_mut().find(|i| i.item == "wand_of_magic_missiles").unwrap().spent = 6;
    let r = cast(&mut w, 1, 1);
    assert!(r.text.contains("it is destroyed"), "{}", r.text);
    assert_eq!(qty(&w, "bo", "wand_of_magic_missiles"), 0);

    // arrows: one a shot, none left none shot
    let bow = w.sheet("bo").unwrap().attacks.iter().position(|a| a.name == "Longbow").unwrap();
    assert_eq!(w.sheet("bo").unwrap().attacks[bow].ammo, Some(20));
    w.with_dice(&[10, 3], |w| w.pc_attack("bo", bow, &gob, RollMode::Normal)).unwrap().unwrap();
    assert_eq!(w.sheet("bo").unwrap().attacks[bow].ammo, Some(19));
    w.campaign.character_mut("bo").unwrap().inventory.iter_mut().find(|i| i.item == "arrows_20").unwrap().spent = 19;
    w.with_dice(&[10, 3], |w| w.pc_attack("bo", bow, &gob, RollMode::Normal)).unwrap().unwrap();
    assert_eq!(qty(&w, "bo", "arrows_20"), 0);
    let err = w.pc_attack("bo", bow, &gob, RollMode::Normal).unwrap_err();
    assert!(err.contains("no arrows"), "{err}");
    assert!(w.pc_recover_ammo("bo").is_err(), "not during the fight");
    w.campaign.encounter.active = false;
    w.pc_recover_ammo("bo").unwrap();
    let arrows = w.sheet("bo").unwrap().inventory.into_iter().find(|i| i.item == "arrows_20").unwrap();
    assert_eq!(arrows.ammo, Some(1), "2 shot here, 1 found");
    w.campaign.encounter.combatants.clear();

    // dawn: the player rolls what comes back
    add(&mut w, "di", "human", "wizard", 5, 10, &[("wand_of_magic_missiles", 1, false)]);
    w.campaign.character_mut("di").unwrap().inventory[0].spent = 5;
    assert!(w.pc_recharge("di", "wand_of_magic_missiles").is_err(), "no dawn yet");
    w.campaign.character_mut("di").unwrap().hp.current = 20;
    w.rest("di", true).unwrap();
    let r = w.with_dice(&[3], |w| w.pc_recharge("di", "wand_of_magic_missiles")).unwrap().unwrap();
    assert!(r.text.contains("regains 4 charges"), "{}", r.text);
    assert_eq!(w.campaign.character("di").unwrap().inventory[0].spent, 1);

    // armor without proficiency: disadvantage on Str and Dex, and no spells
    w.campaign.character_mut("di").unwrap().inventory.push(InventoryItem { item: "chain_mail".into(), qty: 1, equipped: true, ..Default::default() });
    w.campaign.character_mut("di").unwrap().spells.known = vec!["fire_bolt".into()];
    let s = w.sheet("di").unwrap();
    assert_eq!(s.armor_untrained, vec!["Chain Mail".to_string()]);
    assert!(s.attacks.iter().all(|a| !a.disadvantage.is_empty()));
    let call = |roll| dnd_core::odds::Call { roll, ..Default::default() };
    assert_eq!(w.character_odds("di", &call("save:dex")).mode, RollMode::Disadvantage);
    assert_eq!(w.character_odds("di", &call("skill:athletics")).mode, RollMode::Disadvantage);
    assert_eq!(w.character_odds("di", &call("save:wis")).mode, RollMode::Normal);
    let err = w.pc_cast("di", "fire_bolt", 0, &[], RollMode::Normal).unwrap_err();
    assert!(err.contains("not proficient"), "{err}");

    // a heavy weapon in a halfling's hands
    add(&mut w, "el", "halfling", "fighter", 1, 14, &[("greatsword", 1, true)]);
    let s = w.sheet("el").unwrap();
    assert!(s.attacks.iter().find(|a| a.name == "Greatsword").unwrap().disadvantage.iter().any(|d| d.contains("heavy")));

    // too much to carry: 5 feet; the variant rule slows sooner
    add(&mut w, "fi", "human", "fighter", 1, 8, &[("chain_mail", 3, false)]);
    let s = w.sheet("fi").unwrap();
    assert!(s.total_weight > 120.0);
    assert_eq!((s.speed, s.encumbrance.is_empty()), (5, false));
    add(&mut w, "gu", "human", "fighter", 1, 9, &[("chain_mail", 1, false)]);
    assert_eq!(w.sheet("gu").unwrap().speed, 30);
    w.campaign.settings.variant_encumbrance = true;
    let s = w.sheet("gu").unwrap();
    assert_eq!(s.speed, 20, "55 lb is over 5 × 10 (9, and 1 from being human)");
    assert!(s.edges.is_empty() || s.edges.iter().all(|e| e.source != "Heavily encumbered"));
}

#[test]
fn metamagic_invocations_cutting_words_and_more() {
    use dnd_core::class_options::CastOpts;
    use dnd_core::play::RollMode;
    let mut w = free_world();
    let add = |w: &mut dnd_core::World, id: &str, class: &str, sub: Option<&str>, level: u32, choice: Option<(&str, &[&str])>| {
        let mut ch = Character::new(id, id);
        ch.species = "human".into();
        ch.classes = vec![ClassLevel { class: class.into(), level, subclass: sub.map(String::from), ..Default::default() }];
        ch.base_abilities = Abilities { str: 14, dex: 14, con: 14, int: 14, wis: 14, cha: 16 };
        ch.hp.current = 40;
        if let Some((feature, picks)) = choice {
            ch.choices.insert(feature.into(), picks.iter().map(|p| p.to_string()).collect());
        }
        w.campaign.characters.push(ch);
    };
    let hp = |w: &dnd_core::World, id: &str| w.campaign.encounter.find(id).unwrap().hp;
    add(&mut w, "sor", "sorcerer", Some("draconic_bloodline"), 17, Some(("Metamagic", &["meta_careful", "meta_twinned", "meta_heightened", "meta_extended"])));
    add(&mut w, "wlk", "warlock", Some("fiend"), 10, Some(("Eldritch Invocations", &["inv_agonizing_blast", "inv_repelling_blast", "inv_armor_of_shadows"])));
    add(&mut w, "brd", "bard", Some("lore"), 5, None);
    add(&mut w, "ftr", "fighter", Some("champion"), 7, None);
    add(&mut w, "cle", "cleric", None, 10, None);
    for (id, spells) in [("sor", vec!["fireball", "hold_person", "fire_bolt"]), ("wlk", vec!["eldritch_blast"])] {
        let ch = w.campaign.character_mut(id).unwrap();
        ch.spells.known = spells.iter().map(|s| s.to_string()).collect();
    }

    // Remarkable Athlete: half proficiency, rounded up, on Strength, Dexterity and Constitution checks
    let s = w.sheet("ftr").unwrap();
    let skill = |s: &dnd_core::sheet::Sheet, k: &str| s.skills.iter().find(|x| x.key == k).unwrap().bonus;
    assert_eq!((skill(&s, "stealth"), skill(&s, "arcana")), (2 + 2, 2));
    assert_eq!(w.roll_line("ftr", "check:con").unwrap().1, 2 + 2);
    // Jack of All Trades: half, rounded down, on any check without proficiency
    let s = w.sheet("brd").unwrap();
    assert_eq!(skill(&s, "nature"), 2 + 1);
    // Song of Rest: the bard's die once a rest, on top of a hit die
    w.campaign.character_mut("ftr").unwrap().hp.current = 10;
    let r = w.with_dice(&[5, 4], |w| w.spend_hit_die("ftr", "d10")).unwrap().unwrap();
    assert!(r.text.contains("Song of Rest"), "{}", r.text);
    assert_eq!(w.campaign.character("ftr").unwrap().hp.current, 10 + 5 + 2 + 4);
    let r = w.with_dice(&[5], |w| w.spend_hit_die("ftr", "d10")).unwrap().unwrap();
    assert!(!r.text.contains("Song of Rest"), "{}", r.text);
    // an invocation's spell at will: no slot
    let r = w.pc_cast("wlk", "mage_armor", 0, &[], RollMode::Normal).unwrap();
    assert!(r.text.contains("at will"), "{}", r.text);
    assert_eq!(w.campaign.character("wlk").unwrap().spells.pact_slots_used, 0);
    assert!(w.sheet("wlk").unwrap().at_will.contains(&"mage_armor".to_string()));
    // Fiendish Resilience: a damage type picked after a rest
    w.pc_fiendish_resilience("wlk", "fire").unwrap();
    assert!(w.sheet("wlk").unwrap().damage_resistances.contains(&"fire".to_string()));
    assert!(w.pc_fiendish_resilience("wlk", "magic").is_err());
    // Divine Intervention: a d100 at or under the cleric level, then 7 days
    let r = w.with_dice(&[5], |w| w.use_feature("cle", "Divine Intervention", "", 0, "")).unwrap().unwrap();
    assert!(r.text.contains("intervenes"), "{}", r.text);
    assert!(w.use_feature("cle", "Divine Intervention", "", 0, "").is_err());
    w.rest("cle", true).unwrap();
    assert_eq!(w.campaign.character("cle").unwrap().divine_wait, 6);

    // ---- a fight, on a map
    w.campaign.map = MapState::new("Field", 20, 20);
    let mut ids = std::collections::BTreeMap::new();
    for (i, id) in ["sor", "wlk", "brd", "ftr"].iter().enumerate() {
        let mut c = w.combatant_from_character(id).unwrap();
        c.visible = true;
        c.pos = Some(dnd_core::grid::Pos::new(2, 2 + i as i32 * 2));
        ids.insert(*id, c.id.clone());
        w.campaign.encounter.combatants.push(c);
    }
    let mut foes = Vec::new();
    for i in 0..3 {
        let mut g = w.combatant_from_creature("goblin", None).unwrap();
        (g.visible, g.hp, g.hp_max) = (true, 50, 50);
        g.pos = Some(dnd_core::grid::Pos::new(4, 2 + i * 2));
        foes.push(g.id.clone());
        w.campaign.encounter.combatants.push(g);
    }
    w.campaign.encounter.active = true;
    w.campaign.encounter.turn = 0;
    let ftr = ids["ftr"].clone();
    let points = |w: &dnd_core::World| w.uses_left("sor", "Font of Magic");
    assert_eq!(points(&w), 17);
    let opts = |m: &[&str], protect: &[&String]| CastOpts { metamagic: m.iter().map(|s| s.to_string()).collect(), protect: protect.iter().map(|s| s.to_string()).collect(), ..Default::default() };

    // Careful Spell: the fighter makes the save and takes half; one point
    let before = hp(&w, &ftr);
    let r = w.with_dice(&[24, 1], |w| w.pc_cast_with("sor", "fireball", 3, &[foes[0].clone(), ftr.clone()], None, RollMode::Normal, &opts(&["careful"], &[&ftr]))).unwrap().unwrap();
    assert!(r.text.contains("Careful Spell"), "{}", r.text);
    assert_eq!(hp(&w, &ftr), before - 12, "{}", r.text);
    assert!(w.campaign.asks.iter().all(|a| a.character != "ftr"), "no save asked of the shielded");
    assert_eq!(points(&w), 16);
    // not one of its targets, too many options, an option it doesn't know
    assert!(w.pc_cast_with("sor", "fireball", 3, std::slice::from_ref(&foes[0]), None, RollMode::Normal, &opts(&["careful"], &[&ftr])).is_err());
    assert!(w.pc_cast_with("sor", "hold_person", 2, std::slice::from_ref(&foes[0]), None, RollMode::Normal, &opts(&["twinned", "extended"], &[])).is_err());
    assert!(w.pc_cast_with("sor", "hold_person", 2, std::slice::from_ref(&foes[0]), None, RollMode::Normal, &opts(&["quickened"], &[])).is_err());
    assert!(w.pc_cast_with("sor", "fire_bolt", 0, std::slice::from_ref(&foes[0]), None, RollMode::Normal, &opts(&["heightened"], &[])).is_err(), "fire bolt has no save");
    // Twinned Spell: two targets for its level in points
    let r = w.with_dice(&[1, 1], |w| w.pc_cast_with("sor", "hold_person", 2, &[foes[0].clone(), foes[1].clone()], None, RollMode::Normal, &opts(&["twinned"], &[]))).unwrap().unwrap();
    assert!(r.text.contains("Twinned Spell, 2 sorcery points"), "{}", r.text);
    assert_eq!(points(&w), 14);
    assert!(w.pc_cast_with("sor", "hold_person", 2, &foes, None, RollMode::Normal, &opts(&["twinned"], &[])).is_err());
    // Extended Spell: a minute becomes two
    w.with_dice(&[1], |w| w.pc_cast_with("sor", "hold_person", 2, std::slice::from_ref(&foes[2]), None, RollMode::Normal, &opts(&["extended"], &[]))).unwrap().unwrap();
    let held = w.campaign.encounter.find(&foes[2]).unwrap().spell_effects.iter().find(|e| e.name == "Hold Person").cloned().unwrap();
    assert_eq!(held.rounds_left, Some(20));
    // Heightened Spell: disadvantage on the save, three points
    let r = w.with_dice(&[18, 2], |w| w.pc_cast_with("sor", "hold_person", 2, std::slice::from_ref(&foes[1]), None, RollMode::Normal, &opts(&["heightened"], &[]))).unwrap().unwrap();
    assert!(r.text.contains("fails") && r.text.contains("Heightened"), "{}", r.text);
    assert_eq!(points(&w), 10);

    // Agonizing Blast: + Charisma on each beam; Repelling Blast pushes 10 feet
    // (the goblin is held: advantage). A 10th-level warlock has two beams: the second misses
    w.campaign.encounter.turn = 1;
    let r = w.with_dice(&[15, 3, 7, 1, 1], |w| w.pc_cast("wlk", "eldritch_blast", 0, std::slice::from_ref(&foes[1]), RollMode::Normal)).unwrap().unwrap();
    assert!(r.text.contains("Repelling Blast pushes it 10 ft"), "{}", r.text);
    assert_eq!(w.campaign.encounter.find(&foes[1]).unwrap().pos, Some(dnd_core::grid::Pos::new(6, 4)));
    assert!(r.text.contains(&format!("hit for {} force", 7 + 3)), "{}", r.text);

    // Cutting Words: the bard takes a d8 off the goblin's attack on the fighter
    w.campaign.encounter.turn = 4;
    w.campaign.encounter.find_mut(&foes[0]).unwrap().conditions.clear();
    w.campaign.encounter.find_mut(&foes[0]).unwrap().pos = Some(dnd_core::grid::Pos::new(3, 8));
    let before = hp(&w, &ftr);
    w.with_dice(&[9, 4], |w| w.creature_attack(&foes[0], 0, &ftr, RollMode::Normal)).unwrap().unwrap();
    assert!(hp(&w, &ftr) < before);
    assert_eq!(w.tactics_for("brd").hit_reactions, vec!["Cutting Words".to_string()]);
    let r = w.with_dice(&[8], |w| w.react_to_hit("brd", "Cutting Words")).unwrap().unwrap();
    assert!(r.text.contains("misses"), "{}", r.text);
    assert_eq!(hp(&w, &ftr), before);
    assert_eq!(w.uses_left("brd", "Bardic Inspiration"), 2);
    assert!(w.tactics_for("brd").hit_reactions.is_empty(), "the reaction is spent");
}

#[test]
fn wild_shape_takes_a_beast_and_gives_it_back() {
    use dnd_core::play::RollMode;
    let mut w = free_world();
    let pc = |id: &str, class: &str, level: u32| {
        let mut ch = Character::new(id, id);
        ch.species = "human".into();
        ch.classes = vec![ClassLevel { class: class.into(), level, ..Default::default() }];
        ch.base_abilities = Abilities { str: 8, dex: 12, con: 14, int: 10, wis: 16, cha: 10 };
        ch.hp.current = 30;
        ch
    };
    w.campaign.characters = vec![pc("dru", "druid", 4), pc("mon", "monk", 4), pc("rng", "ranger", 1)];
    w.campaign.character_mut("dru").unwrap().spells.known = vec!["produce_flame".into()];
    for id in ["dru", "mon"] {
        let mut c = w.combatant_from_character(id).unwrap();
        c.visible = true;
        w.campaign.encounter.combatants.push(c);
    }
    let mut g = w.combatant_from_creature("goblin", None).unwrap();
    (g.visible, g.hp, g.hp_max) = (true, 50, 50);
    let gob = g.id.clone();
    w.campaign.encounter.combatants.push(g);
    let me = w.pc_combatant("dru").unwrap();

    // the beasts a 4th-level druid can take: challenge 1/2 or lower, nothing that flies
    let s = w.sheet("dru").unwrap();
    assert!(s.beast_shapes.iter().any(|b| b.id == "wolf") && s.beast_shapes.iter().any(|b| b.id == "crocodile"));
    assert!(!s.beast_shapes.iter().any(|b| b.id == "giant_eagle" || b.id == "brown_bear"));
    let err = w.use_feature("dru", "Wild Shape", "", 0, "giant_eagle").unwrap_err();
    assert!(err.contains("1/2") && err.contains("flying"), "{err}");
    let (own_ac, wis) = (s.ac, s.abilities.wis);

    // a wolf: its AC, hit points, speed, body and bite; the druid's mind
    let r = w.use_feature("dru", "Wild Shape", "", 0, "wolf").unwrap();
    assert!(r.text.contains("Wolf"), "{}", r.text);
    let s = w.sheet("dru").unwrap();
    assert_eq!((s.ac, s.hp_max, s.hp_current, s.speed), (13, 11, 11, 40));
    assert_eq!((s.abilities.str, s.abilities.wis), (12, wis));
    assert!(s.attacks.len() == 1 && s.attacks[0].name.starts_with("Bite") && s.attacks[0].bonus == 4);
    assert!(s.skills.iter().find(|x| x.key == "stealth").unwrap().bonus >= 4, "the wolf's Stealth is better");
    assert!(s.features.iter().any(|f| f.name == "Pack Tactics"));
    assert_eq!(s.beast_form.as_ref().unwrap().hours_left, 2);
    assert_ne!(s.ac, own_ac);
    let tok = w.campaign.encounter.find(&me).unwrap();
    assert_eq!((tok.hp, tok.ac), (11, 13), "the token is the wolf too");
    assert_eq!(w.uses_left("dru", "Wild Shape"), 1);
    // no spells as a wolf
    let err = w.pc_cast("dru", "produce_flame", 0, std::slice::from_ref(&gob), RollMode::Normal).unwrap_err();
    assert!(err.contains("change back"), "{err}");

    // 15 damage: the wolf's 11 run out, the druid is back and takes the other 4
    let (_, note) = w.deal_damage(&me, 15, "slashing");
    assert!(note.contains("changes back") && note.contains("other 4"), "{note}");
    let ch = w.campaign.character("dru").unwrap();
    assert!(ch.wild_shape.is_none());
    assert_eq!(ch.hp.current, 26);
    assert_eq!(w.campaign.encounter.find(&me).unwrap().hp, 26);
    assert!(!ch.conditions.iter().any(|c| c == "unconscious"));
    assert_eq!(w.sheet("dru").unwrap().ac, own_ac);

    w.rest("dru", false).unwrap();
    // again, and the second use; then none left
    w.use_feature("dru", "Wild Shape", "", 0, "wolf").unwrap();
    w.use_feature("dru", "Wild Shape", "", 0, "crocodile").unwrap();
    assert_eq!(w.campaign.character("dru").unwrap().wild_shape.as_ref().unwrap().own_hp, 26, "their own hit points stay the ones to go back to");
    assert!(w.use_feature("dru", "Wild Shape", "", 0, "wolf").is_err());
    // a short rest is an hour of the two, and brings the uses back
    w.rest("dru", false).unwrap();
    let ch = w.campaign.character("dru").unwrap();
    assert_eq!(ch.wild_shape.as_ref().unwrap().hours_left, 1);
    assert_eq!(w.uses_left("dru", "Wild Shape"), 2);
    // changing back by choice: their own hit points
    w.use_feature("dru", "Wild Shape", "", 0, "revert").unwrap();
    assert_eq!(w.campaign.character("dru").unwrap().hp.current, 26);
    // knocked out in a shape: out of it
    w.use_feature("dru", "Wild Shape", "", 0, "wolf").unwrap();
    w.campaign.character_mut("dru").unwrap().conditions.push("unconscious".into());
    w.touch();
    assert!(w.campaign.character("dru").unwrap().wild_shape.is_none());
    w.campaign.character_mut("dru").unwrap().conditions.clear();
    // a long rest outlasts the shape: back, then fully rested
    w.use_feature("dru", "Wild Shape", "", 0, "wolf").unwrap();
    w.rest("dru", true).unwrap();
    let ch = w.campaign.character("dru").unwrap();
    assert!(ch.wild_shape.is_none());
    assert_eq!(ch.hp.current, w.sheet("dru").unwrap().hp_max);

    // a fall: 1d6 a 10 feet, then prone; Slow Fall takes off 5 x monk level
    let line = w.with_dice(&[3, 4], |w| w.fall(&gob, 20)).unwrap().unwrap();
    assert!(line.contains("takes 7") && line.contains("prone"), "{line}");
    assert!(w.campaign.encounter.find(&gob).unwrap().conditions.iter().any(|c| c == "prone"));
    let monk = w.pc_combatant("mon").unwrap();
    let line = w.with_dice(&[6, 6, 6], |w| w.fall(&monk, 30)).unwrap().unwrap();
    assert!(line.contains("Slow Fall takes off 20") && line.contains("takes 0") && !line.contains("prone"), "{line}");

    // a ranger's Favored Enemy and Natural Explorer show on their rolls
    let s = w.sheet("rng").unwrap();
    assert!(s.skills.iter().find(|x| x.key == "survival").unwrap().notes.iter().any(|n| n.contains("Favored Enemy")));
}

#[test]
fn spell_areas_hurt_who_starts_a_turn_or_walks_in() {
    use dnd_core::grid::Pos;
    use dnd_core::play::RollMode;
    use dnd_core::spellfx::Aim;
    let mut w = free_world();
    for (id, class, level) in [("cle", "cleric", 5), ("ftr", "fighter", 5), ("bo", "fighter", 5), ("hid", "fighter", 5)] {
        let mut ch = Character::new(id, id);
        ch.species = "human".into();
        ch.classes = vec![ClassLevel { class: class.into(), level, ..Default::default() }];
        ch.base_abilities = Abilities { str: 14, dex: 10, con: 10, int: 10, wis: 16, cha: 10 };
        ch.hp.current = 40;
        w.campaign.characters.push(ch);
    }
    w.campaign.character_mut("cle").unwrap().spells.prepared = vec!["spirit_guardians".into()];
    w.campaign.map = MapState::new("Field", 30, 20);
    // a wall between the cleric and "hid"
    w.campaign.map.walls.push(Wall { x1: 9.0, y1: 0.0, x2: 9.0, y2: 20.0, ..Default::default() });
    let mut at = std::collections::BTreeMap::new();
    for (id, x, y) in [("cle", 5, 5), ("ftr", 6, 5), ("bo", 6, 6), ("hid", 10, 5)] {
        let mut c = w.combatant_from_character(id).unwrap();
        (c.visible, c.pos) = (true, Some(Pos::new(x, y)));
        at.insert(id, c.id.clone());
        w.campaign.encounter.combatants.push(c);
    }
    let mut gobs = Vec::new();
    for (x, y) in [(7, 5), (20, 2), (24, 2)] {
        let mut g = w.combatant_from_creature("goblin", None).unwrap();
        (g.visible, g.hp, g.hp_max, g.pos) = (true, 50, 50, Some(Pos::new(x, y)));
        gobs.push(g.id.clone());
        w.campaign.encounter.combatants.push(g);
    }
    // bo can't be seen: invisible
    w.campaign.encounter.find_mut(&at["bo"]).unwrap().conditions.push("invisible".into());
    // turn order: the cleric, the goblin beside them, the fighter, bo
    let order = [at["cle"].clone(), gobs[0].clone(), at["ftr"].clone(), at["bo"].clone(), at["hid"].clone(), gobs[1].clone(), gobs[2].clone()];
    w.campaign.encounter.combatants.sort_by_key(|c| order.iter().position(|o| *o == c.id).unwrap());
    w.campaign.encounter.active = true;
    w.campaign.encounter.turn = 0;
    let hp = |w: &dnd_core::World, id: &str| w.campaign.encounter.find(id).unwrap().hp;

    // Spirit Guardians: the party the cleric can see is spared; nothing happens as it is cast
    w.pc_cast_at("cle", "spirit_guardians", 3, &[], Some(&Aim { x: 5, y: 5, angle: 0.0, way: 0 }), RollMode::Normal).unwrap();
    assert_eq!(hp(&w, &gobs[0]), 50, "it acts when a turn starts there, not as it is cast");
    let l = w.campaign.map.lasting.iter().find(|l| l.spell == "spirit_guardians").unwrap().clone();
    assert!(l.spared.contains(&at["ftr"]), "seen: spared");
    assert!(!l.spared.contains(&at["bo"]), "invisible: not seen");
    assert!(!l.spared.contains(&at["hid"]), "behind the wall: not seen");
    assert_eq!((l.slot, l.dc), (3, 14));

    // the goblin starts its turn inside: the cleric's player rolls 3d8, the goblin's save is rolled here
    w.next_turn();
    let ask = w.asks_for("cle");
    assert_eq!(ask.len(), 1, "{:?}", ask);
    assert_eq!(ask[0].damage, "3d8");
    let r = w.with_dice(&[12, 1], |w| w.answer_ask("cle", ask[0].id)).unwrap().unwrap();
    assert!(r.text.contains("12"), "{}", r.text);
    assert_eq!(hp(&w, &gobs[0]), 38, "a failed Wisdom save: all 12");
    assert!(w.asks_for("cle").is_empty());
    // the fighter's turn: spared; bo's: hurt, and bo's own save is asked
    w.next_turn();
    assert!(w.asks_for("cle").is_empty(), "the fighter was spared");
    let bo_hp = hp(&w, &at["bo"]);
    w.next_turn();
    let ask = w.asks_for("cle");
    assert_eq!(ask.len(), 1);
    w.with_dice(&[6], |w| w.answer_ask("cle", ask[0].id)).unwrap().unwrap();
    let save = w.asks_for("bo");
    assert!(save.len() == 1 && save[0].label.contains("Wisdom"), "{:?}", save);
    w.with_dice(&[20], |w| w.answer_ask("bo", save[0].id)).unwrap().unwrap();
    assert_eq!(hp(&w, &at["bo"]), bo_hp - 3, "made: half of 6");

    // Moonbeam from a goblin: walking in costs the fighter 2d10 (the DM's app rolls it), their save is theirs
    let ftr_hp = hp(&w, &at["ftr"]);
    w.campaign.encounter.turn = 5;
    w.creature_cast(&gobs[1], "moonbeam", 2, &[], Some(&Aim { x: 14, y: 12, angle: 0.0, way: 0 }), RollMode::Normal, 12, 4).unwrap();
    w.campaign.encounter.find_mut(&at["ftr"]).unwrap().pos = Some(Pos::new(11, 12));
    w.with_dice(&[10], |w| w.move_token(&at["ftr"], Pos::new(14, 12), true, 6)).unwrap().unwrap();
    let save = w.asks_for("ftr");
    assert!(save.len() == 1 && save[0].label.contains("Constitution"), "{:?}", save);
    w.with_dice(&[1], |w| w.answer_ask("ftr", save[0].id)).unwrap().unwrap();
    assert_eq!(hp(&w, &at["ftr"]), ftr_hp - 10);
    // out and in again on the same turn: once a turn
    w.move_token(&at["ftr"], Pos::new(11, 12), true, 6).unwrap();
    w.move_token(&at["ftr"], Pos::new(14, 12), true, 6).unwrap();
    assert!(w.asks_for("ftr").is_empty());

    // Spike Growth: 2d4 for every 5 feet moved inside it, no save
    w.creature_cast(&gobs[2], "spike_growth", 2, &[], Some(&Aim { x: 20, y: 15, angle: 0.0, way: 0 }), RollMode::Normal, 12, 4).unwrap();
    w.campaign.encounter.find_mut(&at["hid"]).unwrap().pos = Some(Pos::new(19, 15));
    let before = hp(&w, &at["hid"]);
    w.with_dice(&[2, 2], |w| w.move_token(&at["hid"], Pos::new(21, 15), true, 6)).unwrap().unwrap();
    assert_eq!(hp(&w, &at["hid"]), before - 4, "two squares inside: 2d4 twice");

    // the DM can turn it off
    w.campaign.settings.spell_areas_hurt = false;
    let before = hp(&w, &at["hid"]);
    w.move_token(&at["hid"], Pos::new(19, 15), true, 6).unwrap();
    assert_eq!(hp(&w, &at["hid"]), before);
}

#[test]
fn grapple_shove_escape_stand_up_and_fear() {
    use dnd_core::grid::Pos;
    let mut w = free_world();
    let mut ch = Character::new("ftr", "Ftr");
    ch.species = "human".into();
    ch.classes = vec![ClassLevel { class: "fighter".into(), level: 5, ..Default::default() }];
    ch.base_abilities = Abilities { str: 16, dex: 12, con: 14, int: 10, wis: 10, cha: 10 };
    ch.hp.current = 40;
    w.campaign.characters.push(ch);
    w.campaign.map = MapState::new("Field", 20, 20);
    let mut c = w.combatant_from_character("ftr").unwrap();
    (c.visible, c.pos) = (true, Some(Pos::new(5, 5)));
    let ftr = c.id.clone();
    w.campaign.encounter.combatants.push(c);
    let mut g = w.combatant_from_creature("goblin", None).unwrap();
    (g.visible, g.hp, g.hp_max, g.pos) = (true, 30, 30, Some(Pos::new(6, 5)));
    let gob = g.id.clone();
    w.campaign.encounter.combatants.push(g);
    let mut h = w.combatant_from_creature("hill_giant", None).unwrap();
    (h.visible, h.pos) = (true, Some(Pos::new(2, 4)));
    let giant = h.id.clone();
    w.campaign.encounter.combatants.push(h);
    w.campaign.encounter.active = true;
    w.campaign.encounter.turn = 0;
    let has = |w: &dnd_core::World, id: &str, k: &str| w.campaign.encounter.find(id).unwrap().conditions.iter().any(|x| x == k);
    let at = |w: &dnd_core::World, id: &str| w.campaign.encounter.find(id).unwrap().pos.unwrap();

    // a Huge giant is too big for a Medium fighter
    let err = w.pc_grapple("ftr", &giant, "grapple").unwrap_err();
    assert!(err.contains("too big"), "{err}");
    // Athletics 15 + 3 against the goblin's Acrobatics 5 + 2: grappled, speed 0
    let r = w.with_dice(&[15, 5], |w| w.pc_grapple("ftr", &gob, "grapple")).unwrap().unwrap();
    assert!(r.text.contains("grappled"), "{}", r.text);
    assert!(has(&w, &gob, "grappled") && w.speed_of(&gob) == 0);
    assert_eq!(w.campaign.encounter.find(&gob).unwrap().grappled_by, ftr);
    assert_eq!(w.tactics_for("ftr").holding, vec!["Goblin".to_string()]);
    // dragging it: every foot costs two, and it comes along
    w.player_walk(&ftr, Pos::new(5, 7)).unwrap();
    assert_eq!(at(&w, &gob), Pos::new(6, 7));
    assert_eq!(w.campaign.encounter.find(&ftr).unwrap().moved, 20);
    // letting go
    w.pc_release("ftr").unwrap();
    assert!(!has(&w, &gob, "grappled"));
    // Shove: prone, then away
    w.with_dice(&[15, 5], |w| w.pc_grapple("ftr", &gob, "prone")).unwrap().unwrap();
    assert!(has(&w, &gob, "prone"));
    w.with_dice(&[15, 5], |w| w.pc_grapple("ftr", &gob, "push")).unwrap().unwrap();
    assert_eq!(at(&w, &gob), Pos::new(7, 7));
    // a tie leaves it standing where it was
    let r = w.with_dice(&[4, 5], |w| w.pc_grapple("ftr", &gob, "push")).unwrap().unwrap();
    assert!(r.text.contains("resists") && at(&w, &gob) == Pos::new(7, 7), "{}", r.text);

    // the goblin's turn: standing up costs half its speed
    w.campaign.encounter.turn = 1;
    w.campaign.encounter.find_mut(&gob).unwrap().moved = 0;
    w.stand_up(&gob).unwrap();
    assert!(!has(&w, &gob, "prone"));
    assert_eq!(w.campaign.encounter.find(&gob).unwrap().moved, 15);
    // grappled again, it tries to escape: the fighter's player rolls Athletics against its 18 + 2
    w.campaign.encounter.find_mut(&gob).unwrap().pos = Some(Pos::new(6, 7));
    w.campaign.encounter.turn = 0;
    w.with_dice(&[15, 5], |w| w.pc_grapple("ftr", &gob, "grapple")).unwrap().unwrap();
    w.campaign.encounter.turn = 1;
    w.with_dice(&[18], |w| w.escape_grapple(&gob)).unwrap().unwrap();
    let ask = w.asks_for("ftr");
    assert!(ask.len() == 1 && ask[0].label.contains("Athletics"), "{:?}", ask);
    w.with_dice(&[1], |w| w.answer_ask("ftr", ask[0].id)).unwrap().unwrap();
    assert!(!has(&w, &gob, "grappled"), "4 against 20: free");
    // the goblin shoves the fighter: the fighter's player answers with their Athletics
    w.with_dice(&[12], |w| w.grapple(&gob, &ftr, "prone")).unwrap().unwrap();
    let ask = w.asks_for("ftr");
    assert_eq!(ask.len(), 1);
    w.with_dice(&[2], |w| w.answer_ask("ftr", ask[0].id)).unwrap().unwrap();
    assert!(has(&w, &ftr, "prone"));
    assert!(w.campaign.character("ftr").unwrap().conditions.iter().any(|c| c == "prone"));

    // the fighter's turn: crawling costs double
    w.campaign.encounter.turn = 0;
    w.campaign.encounter.find_mut(&ftr).unwrap().moved = 0;
    w.player_walk(&ftr, Pos::new(4, 7)).unwrap();
    assert_eq!(w.campaign.encounter.find(&ftr).unwrap().moved, 10);
    w.pc_stand_up("ftr").unwrap();
    assert!(!has(&w, &ftr, "prone"));
    assert_eq!(w.campaign.encounter.find(&ftr).unwrap().moved, 10 + 15);

    // a grapple ends when the grappler can't act
    w.campaign.encounter.find_mut(&gob).unwrap().pos = Some(Pos::new(5, 7));
    w.with_dice(&[15, 5], |w| w.pc_grapple("ftr", &gob, "grapple")).unwrap().unwrap();
    assert!(has(&w, &gob, "grappled"));
    w.campaign.character_mut("ftr").unwrap().conditions.push("stunned".into());
    w.sync_combatant_from_pc("ftr");
    w.touch();
    assert!(!has(&w, &gob, "grappled"));
    w.campaign.character_mut("ftr").unwrap().conditions.clear();
    w.sync_combatant_from_pc("ftr");

    // frightened of the goblin: no step closer to it
    let fear = SpellOn { spell: "fear".into(), name: "Fear".into(), by: gob.clone(), conditions: vec!["frightened".into()], ..Default::default() };
    w.put_effect(&ftr, fear);
    w.campaign.encounter.find_mut(&ftr).unwrap().moved = 0;
    w.campaign.encounter.find_mut(&ftr).unwrap().pos = Some(Pos::new(2, 7));
    let err = w.player_walk(&ftr, Pos::new(3, 7)).unwrap_err();
    assert!(err.contains("frightened"), "{err}");
    assert_eq!(w.player_walk(&ftr, Pos::new(1, 7)), Ok(5));
}

#[test]
fn invisible_hide_surprise_and_charmed() {
    use dnd_core::play::RollMode;
    use dnd_core::grid::Pos;
    use dnd_core::view::Viewer;
    let mut w = free_world();
    for (id, name) in [("ftr", "Ftr"), ("wiz", "Wiz")] {
        let mut ch = Character::new(id, name);
        ch.species = "human".into();
        ch.classes = vec![ClassLevel { class: "fighter".into(), level: 3, ..Default::default() }];
        ch.base_abilities = Abilities { str: 14, dex: 12, con: 14, int: 10, wis: 10, cha: 10 };
        ch.hp.current = 30;
        w.campaign.characters.push(ch);
    }
    w.campaign.map = MapState::new("Field", 20, 20);
    let mut ids = vec![];
    for (id, at) in [("ftr", Pos::new(5, 5)), ("wiz", Pos::new(5, 7))] {
        let mut c = w.combatant_from_character(id).unwrap();
        (c.visible, c.pos) = (true, Some(at));
        ids.push(c.id.clone());
        w.campaign.encounter.combatants.push(c);
    }
    let (ftr, wiz) = (ids[0].clone(), ids[1].clone());
    let mut g = w.combatant_from_creature("goblin", None).unwrap();
    (g.visible, g.pos, g.hp, g.hp_max) = (true, Some(Pos::new(6, 5)), 30, 30);
    let gob = g.id.clone();
    w.campaign.encounter.combatants.push(g);
    let sees = |w: &dnd_core::World, viewer: Viewer, id: &str| w.map_view(&viewer).tokens.iter().any(|t| t.id == id);
    let ftr_eyes = || Viewer::Character("ftr".into());

    // invisible: on no player's map but its own, unless the DM turns that off
    w.campaign.encounter.find_mut(&gob).unwrap().conditions.push("invisible".into());
    assert!(!sees(&w, ftr_eyes(), &gob) && sees(&w, Viewer::Dm, &gob));
    w.campaign.settings.hide_invisible = false;
    assert!(sees(&w, ftr_eyes(), &gob));
    w.campaign.settings.hide_invisible = true;
    w.campaign.encounter.find_mut(&gob).unwrap().conditions.clear();
    w.campaign.encounter.find_mut(&wiz).unwrap().conditions.push("invisible".into());
    assert!(sees(&w, Viewer::Character("wiz".into()), &wiz));
    assert!(!sees(&w, ftr_eyes(), &wiz));
    w.campaign.encounter.find_mut(&wiz).unwrap().conditions.clear();

    // Hide: not in plain sight
    w.campaign.encounter.active = true;
    w.campaign.encounter.turn = 0;
    let err = w.pc_hide("ftr").unwrap_err();
    assert!(err.contains("can see you clearly"), "{err}");
    // invisible, it may: Stealth 15 + 1 against the goblin's passive Perception 9
    w.campaign.encounter.find_mut(&ftr).unwrap().conditions.push("invisible".into());
    w.with_dice(&[15], |w| w.pc_hide("ftr")).unwrap().unwrap();
    w.campaign.encounter.find_mut(&ftr).unwrap().conditions.clear();
    assert_eq!(w.campaign.encounter.find(&ftr).unwrap().hidden_from, vec![gob.clone()]);
    assert_eq!(w.tactics_for("ftr").hidden_from, vec!["Goblin".to_string()]);
    // the goblin swings at it with disadvantage; the fighter strikes with advantage, and is found
    let r = w.with_dice(&[18, 2, 3], |w| w.creature_attack(&gob, 0, &ftr, RollMode::Normal)).unwrap().unwrap();
    assert!(r.text.contains("target hidden"), "{}", r.text);
    let r = w.with_dice(&[2, 18, 3, 3], |w| w.pc_attack("ftr", 0, &gob, RollMode::Normal)).unwrap().unwrap();
    assert!(r.text.contains("attacker hidden"), "{}", r.text);
    assert!(w.campaign.encounter.find(&ftr).unwrap().hidden_from.is_empty());
    // the goblin hides (its Stealth +6, rolled here) and leaves the players' maps
    w.campaign.encounter.find_mut(&gob).unwrap().conditions.push("invisible".into());
    w.with_dice(&[10], |w| w.hide(&gob)).unwrap().unwrap();
    w.campaign.encounter.find_mut(&gob).unwrap().conditions.clear();
    assert!(!sees(&w, ftr_eyes(), &gob) && !sees(&w, Viewer::Character("wiz".into()), &gob));
    w.reveal(&gob);
    assert!(sees(&w, ftr_eyes(), &gob));
    w.campaign.encounter.end();

    // surprise: the goblin sneaks (10 + 6) past passive Perception 10
    w.with_dice(&[10], |w| w.sneak_up(false)).unwrap().unwrap();
    assert!(w.campaign.encounter.find(&ftr).unwrap().surprised && w.campaign.encounter.find(&wiz).unwrap().surprised);
    assert!(w.campaign.encounter.find(&ftr).unwrap().reaction_used);
    w.campaign.encounter.active = true;
    w.campaign.encounter.turn = 0;
    let err = w.pc_dodge("ftr").unwrap_err();
    assert!(err.contains("surprised"), "{err}");
    assert_eq!(w.move_budget(&ftr), Some(0));
    assert!(w.tactics_for("ftr").surprised);
    w.next_turn();
    let f = w.campaign.encounter.find(&ftr).unwrap();
    assert!(!f.surprised && !f.reaction_used);
    w.campaign.encounter.end();
    // the party sneaks: each player rolls; one noisy fighter gives them away
    w.sneak_up(true).unwrap();
    for (pc, d) in [("ftr", 1), ("wiz", 19)] {
        let ask = w.asks_for(pc);
        assert!(ask.len() == 1 && ask[0].label.contains("Stealth"), "{:?}", ask);
        w.with_dice(&[d], |w| w.answer_ask(pc, ask[0].id)).unwrap().unwrap();
    }
    assert!(!w.campaign.encounter.find(&gob).unwrap().surprised);

    // charmed by the fighter: the goblin can't attack it
    w.campaign.encounter.active = true;
    let charm = SpellOn { spell: "charm_person".into(), name: "Charm Person".into(), by: ftr.clone(), conditions: vec!["charmed".into()], ..Default::default() };
    w.put_effect(&gob, charm);
    let err = w.with_dice(&[10, 3], |w| w.creature_attack(&gob, 0, &ftr, RollMode::Normal)).unwrap().unwrap_err();
    assert!(err.contains("charmed"), "{err}");
    w.campaign.encounter.find_mut(&wiz).unwrap().pos = Some(Pos::new(6, 6));
    assert!(w.with_dice(&[10, 3], |w| w.creature_attack(&gob, 0, &wiz, RollMode::Normal)).unwrap().is_ok());
}

#[test]
fn flanking_changes_the_melee_roll() {
    use dnd_core::grid::Pos;
    use dnd_core::play::RollMode;
    let mut w = free_world();
    for id in ["ftr", "wiz"] {
        let mut ch = Character::new(id, id);
        ch.species = "human".into();
        ch.classes = vec![ClassLevel { class: "fighter".into(), level: 3, ..Default::default() }];
        ch.base_abilities = Abilities { str: 14, dex: 12, con: 14, int: 10, wis: 10, cha: 10 };
        ch.hp.current = 30;
        w.campaign.characters.push(ch);
    }
    w.campaign.map = MapState::new("Field", 20, 20);
    let mut ids = vec![];
    for (id, at) in [("ftr", Pos::new(4, 5)), ("wiz", Pos::new(9, 5))] {
        let mut c = w.combatant_from_character(id).unwrap();
        (c.visible, c.pos) = (true, Some(at));
        ids.push(c.id.clone());
        w.campaign.encounter.combatants.push(c);
    }
    let mut g = w.combatant_from_creature("goblin", None).unwrap();
    (g.visible, g.pos, g.hp, g.hp_max) = (true, Some(Pos::new(5, 5)), 30, 30);
    let gob = g.id.clone();
    w.campaign.encounter.combatants.push(g);
    w.campaign.encounter.active = true;
    // a made-up rule line, as a book file would give it
    w.library.optional_rules.flanking = Some(dnd_core::optional_rules::Flanking { name: "Pincers".into(), gives: "advantage, and +1 to the roll".into(), ..Default::default() });
    w.campaign.settings.flanking = true;
    // alone beside it: nothing
    let r = w.with_dice(&[10, 3], |w| w.pc_attack("ftr", 0, &gob, RollMode::Normal)).unwrap().unwrap();
    assert!(!r.text.contains("flanking"), "{}", r.text);
    // the other side taken: advantage and the bonus
    w.campaign.encounter.find_mut(&ids[1]).unwrap().pos = Some(Pos::new(6, 5));
    let r = w.with_dice(&[2, 10, 3], |w| w.pc_attack("ftr", 0, &gob, RollMode::Normal)).unwrap().unwrap();
    assert!(r.text.contains("flanking") && r.text.contains("(flanking: +1)"), "{}", r.text);
    // the rule off: nothing
    w.campaign.settings.flanking = false;
    let r = w.with_dice(&[10, 3], |w| w.pc_attack("ftr", 0, &gob, RollMode::Normal)).unwrap().unwrap();
    assert!(!r.text.contains("flanking"), "{}", r.text);
}

#[test]
fn homebrew_features_work_like_built_in_ones() {
    use dnd_core::play::{AttackOpts, RollMode};
    // a made-up feat whose features work like the app's own, with numbers of their own
    let gift: Feat = toml::from_str(
        r#"
        id = "made_up_gift"
        name = "Made-up Gift"
        [[features]]
        name = "Iron Breath"
        uses = "1"
        recharge = "short_rest"
        action = "bonus_action"
        works_like = "Second Wind"
        works_like_with = { class = "wizard", dice = "1d6" }
        [[features]]
        name = "Glow Strike"
        action = "free"
        works_like = "Divine Strike"
        works_like_with = { dice = "1d4", damage_type = "cold" }
        "#,
    )
    .unwrap();
    let mut w = free_world();
    w.library.insert(Entry::Feat(gift), None);
    // a creature trait of another name that works like Evasion
    w.library.creatures.get_mut("goblin").unwrap().traits.push(Feature { name: "Slip Away".into(), works_like: "Evasion".into(), ..Default::default() });
    let mut ch = Character::new("wiz", "wiz");
    ch.species = "human".into();
    ch.classes = vec![ClassLevel { class: "wizard".into(), level: 5, ..Default::default() }];
    ch.base_abilities = Abilities { str: 14, dex: 14, con: 14, int: 16, wis: 10, cha: 10 };
    ch.feats = vec!["made_up_gift".into()];
    ch.spells.known = vec!["fireball".into()];
    ch.spells.prepared = ch.spells.known.clone();
    ch.hp.current = 5;
    w.campaign.characters.push(ch);
    let mut c = w.combatant_from_character("wiz").unwrap();
    c.visible = true;
    let wiz = c.id.clone();
    w.campaign.encounter.combatants.push(c);
    let mut g = w.combatant_from_creature("goblin", None).unwrap();
    (g.visible, g.hp, g.hp_max) = (true, 50, 50);
    let gob = g.id.clone();
    w.campaign.encounter.combatants.push(g);
    w.campaign.encounter.active = true;
    w.campaign.encounter.turn = 0;
    let hp = |w: &dnd_core::World, id: &str| w.campaign.encounter.find(id).unwrap().hp;

    let s = w.sheet("wiz").unwrap();
    assert!(dnd_core::passives::has(&s, "Divine Strike"));
    assert!(!dnd_core::passives::has(&s, "Evasion"));
    assert_eq!(dnd_core::features::use_kind_on(&s, "Iron Breath"), Some(dnd_core::features::UseKind::Plain));
    assert_eq!(dnd_core::features::pool_of(&s, "Iron Breath"), Some(("Iron Breath".to_string(), 1)));

    // like Second Wind: the player's die (a d6 here) plus the wizard level, from its own uses
    let r = w.with_dice(&[4], |w| w.use_feature("wiz", "Iron Breath", "", 0, "")).unwrap().unwrap();
    assert!(r.text.contains("uses Iron Breath: 4 + 5 = 9"), "{}", r.text);
    assert_eq!(w.campaign.character("wiz").unwrap().hp.current, 14);
    assert!(w.use_feature("wiz", "Iron Breath", "", 0, "").is_err(), "used up");
    assert!(w.use_feature("wiz", "Second Wind", "", 0, "").is_err(), "the built-in's name is not the wizard's");

    // like Divine Strike: its own dice and type, once a turn
    let fist = w.sheet("wiz").unwrap().attacks.iter().position(|a| a.name == "Unarmed Strike").unwrap();
    let r = w.with_dice(&[18, 3], |w| w.pc_attack_with("wiz", fist, &gob, RollMode::Normal, AttackOpts::default())).unwrap().unwrap();
    assert!(r.text.contains("Glow Strike") && r.text.contains("cold"), "{}", r.text);
    let r = w.with_dice(&[18], |w| w.pc_attack_with("wiz", fist, &gob, RollMode::Normal, AttackOpts::default())).unwrap().unwrap();
    assert!(!r.text.contains("Glow Strike"), "{}", r.text);

    // like Evasion, on a creature: a made Dexterity save against fireball takes nothing
    let before = hp(&w, &gob);
    let r = w.with_dice(&[8, 20], |w| w.pc_cast("wiz", "fireball", 3, std::slice::from_ref(&gob), RollMode::Normal)).unwrap().unwrap();
    assert_eq!(hp(&w, &gob), before, "{}", r.text);
    let _ = wiz;
}

#[test]
fn features_act_like_spells() {
    use dnd_core::play::RollMode;
    // made-up features: a frightening glare from a pool of uses, a healing touch
    let gift: Feat = toml::from_str(
        r#"
        id = "made_up_gaze"
        name = "Made-up Gaze"
        [[features]]
        name = "Made-up Pool"
        uses = "2"
        recharge = "long_rest"
        [[features]]
        name = "Made-up Glare"
        action = "action"
        uses_from = "Made-up Pool"
        effect = { area = { shape = "sphere", size = 30 }, save = "wis", dc = "8 + pb + wis_mod", condition = "frightened", duration = "1 minute", repeat_save = true }
        [[features]]
        name = "Made-up Mend"
        action = "bonus_action"
        uses = "1"
        effect = { range = "Touch", heal = "1d6 + pb" }
        "#,
    )
    .unwrap();
    let mut w = free_world();
    w.library.insert(Entry::Feat(gift), None);
    let roar: Feature = toml::from_str(r#"
        name = "Made-up Roar"
        action = "action"
        effect = { range = "30 feet", save = "wis", dc = "8 + pb + cha_mod", condition = "frightened", duration = "1 round" }
    "#).unwrap();
    w.library.creatures.get_mut("goblin").unwrap().traits.push(roar);
    let mut ch = Character::new("wiz", "wiz");
    ch.species = "human".into();
    ch.classes = vec![ClassLevel { class: "wizard".into(), level: 5, ..Default::default() }];
    ch.base_abilities = Abilities { str: 10, dex: 14, con: 14, int: 16, wis: 16, cha: 10 };
    ch.feats = vec!["made_up_gaze".into()];
    ch.hp.current = 5;
    w.campaign.characters.push(ch);
    let mut c = w.combatant_from_character("wiz").unwrap();
    c.visible = true;
    let wiz = c.id.clone();
    w.campaign.encounter.combatants.push(c);
    let mut foes = Vec::new();
    for _ in 0..2 {
        let mut g = w.combatant_from_creature("goblin", None).unwrap();
        (g.visible, g.hp, g.hp_max) = (true, 30, 30);
        foes.push(g.id.clone());
        w.campaign.encounter.combatants.push(g);
    }
    w.campaign.encounter.active = true;
    w.campaign.encounter.turn = 0;
    let scared = |w: &dnd_core::World, id: &str| w.campaign.encounter.find(id).unwrap().conditions.iter().any(|x| x == "frightened");

    let s = w.sheet("wiz").unwrap();
    assert_eq!(dnd_core::feature_effects::usable(&s).count(), 2);
    assert!(w.spell_of("feature:Made-up Glare").is_some_and(|sp| sp.save == "wis" && sp.level == 1));
    // DC 8 + 3 + 3 = 14: the goblin (Wisdom -1) fails on 12, makes it on 15
    let r = w.with_dice(&[12], |w| w.pc_cast("wiz", "feature:Made-up Glare", 0, std::slice::from_ref(&foes[0]), RollMode::Normal)).unwrap().unwrap();
    assert!(r.text.starts_with("uses Made-up Glare"), "{}", r.text);
    assert!(scared(&w, &foes[0]), "{}", r.text);
    assert_eq!(w.uses_left("wiz", "Made-up Glare"), 1, "the pool's use is spent");
    let r = w.with_dice(&[15], |w| w.pc_cast("wiz", "feature:Made-up Glare", 0, std::slice::from_ref(&foes[1]), RollMode::Normal)).unwrap().unwrap();
    assert!(!scared(&w, &foes[1]), "{}", r.text);
    assert_eq!(w.uses_left("wiz", "Made-up Pool"), 0);
    assert!(w.pc_cast("wiz", "feature:Made-up Glare", 0, std::slice::from_ref(&foes[1]), RollMode::Normal).unwrap_err().contains("Made-up Pool"));

    // the healing touch: the player's d6 plus the proficiency bonus
    w.with_dice(&[4], |w| w.pc_cast("wiz", "feature:Made-up Mend", 0, std::slice::from_ref(&wiz), RollMode::Normal)).unwrap().unwrap();
    assert_eq!(w.campaign.character("wiz").unwrap().hp.current, 12);

    // a creature's trait: its own DC from its numbers (8 + 2 + Charisma -1), the player's save
    w.campaign.encounter.turn = 1;
    w.creature_cast(&foes[0], "feature:Made-up Roar", 0, std::slice::from_ref(&wiz), None, RollMode::Normal, 0, 0).unwrap();
    let ask = w.campaign.asks.iter().rev().find(|a| a.character == "wiz").unwrap();
    assert_eq!(ask.dc, Some(9));
}

#[test]
fn features_go_off_on_their_own() {
    use dnd_core::play::{AttackOpts, RollMode};
    // made-up features, one for each way a feature can go off on its own
    let gift: Feat = toml::from_str(
        r#"
        id = "made_up_knack"
        name = "Made-up Knack"
        [[features]]
        name = "Made-up Thunder"
        effect = { when = "on_hit", weapon = "melee", once_per_turn = true, damage = "1d6", damage_type = "thunder" }
        [[features]]
        name = "Made-up Trip"
        effect = { when = "on_hit", once_per_turn = true, save = "str", dc = "8 + pb + str_mod", condition = "prone" }
        [[features]]
        name = "Made-up Brace"
        effect = { when = "hit_taken", targets = "self", temp_hp = "3" }
        [[features]]
        name = "Made-up Breath"
        effect = { when = "turn_start", targets = "self", temp_hp = "5" }
        [[features]]
        name = "Made-up Rally"
        action = "free"
        effect = { when = "turn_start", targets = "self", heal = "1d4" }
        [[features]]
        name = "Made-up Glee"
        effect = { when = "drop_foe", targets = "self", heal = "pb" }
        [[features]]
        name = "Made-up Resolve"
        effect = { when = "on_save", made = true, targets = "self", heal = "1" }
        [[features]]
        name = "Made-up Ward"
        effect = { when = "aura", area = { shape = "sphere", size = 10 }, modifiers = [{ target = "ac", op = "add", value = "1" }] }
        "#,
    )
    .unwrap();
    let mut w = free_world();
    w.library.insert(Entry::Feat(gift), None);
    let mut ch = Character::new("fig", "fig");
    ch.species = "human".into();
    ch.classes = vec![ClassLevel { class: "fighter".into(), level: 5, ..Default::default() }];
    ch.base_abilities = Abilities { str: 16, dex: 12, con: 14, int: 10, wis: 10, cha: 10 };
    ch.feats = vec!["made_up_knack".into()];
    ch.hp.current = 10;
    w.campaign.characters.push(ch);
    let mut c = w.combatant_from_character("fig").unwrap();
    c.visible = true;
    let fig = c.id.clone();
    w.campaign.encounter.combatants.push(c);
    let mut foes = Vec::new();
    for _ in 0..2 {
        let mut g = w.combatant_from_creature("goblin", None).unwrap();
        (g.visible, g.hp, g.hp_max) = (true, 30, 30);
        foes.push(g.id.clone());
        w.campaign.encounter.combatants.push(g);
    }
    w.campaign.encounter.active = true;
    w.campaign.encounter.turn = 0;
    w.touch();
    let combatant = |w: &dnd_core::World, id: &str| w.campaign.encounter.find(id).unwrap().clone();
    let ac_base = w.sheet("fig").unwrap().ac;

    // an aura: +1 AC on them (and allies near), while the fight is on
    assert!(w.effects_on(&fig).iter().any(|e| e.name == "Made-up Ward"));
    w.campaign.encounter.active = false;
    w.touch();
    assert!(w.effects_on(&fig).is_empty(), "the aura ends with the fight");
    w.campaign.encounter.active = true;
    w.touch();
    assert_eq!(w.sheet("fig").unwrap().ac, ac_base, "the sheet's AC was worked out with the aura on");

    // on a hit: the extra thunder (the player's d6), and the trip's save (the goblin's, rolled: a 1)
    let fist = w.sheet("fig").unwrap().attacks.iter().position(|a| a.name == "Unarmed Strike").unwrap();
    let r = w.with_dice(&[18, 4, 1], |w| w.pc_attack_with("fig", fist, &foes[0], RollMode::Normal, AttackOpts::default())).unwrap().unwrap();
    assert!(r.text.contains("Made-up Thunder") && r.text.contains("Made-up Trip"), "{}", r.text);
    assert!(combatant(&w, &foes[0]).conditions.contains(&"prone".to_string()), "{}", r.text);
    // once a turn
    let r = w.with_dice(&[18, 18], |w| w.pc_attack_with("fig", fist, &foes[0], RollMode::Normal, AttackOpts::default())).unwrap().unwrap();
    assert!(!r.text.contains("Made-up Thunder") && !r.text.contains("Made-up Trip"), "{}", r.text);

    // dropping a foe: hit points back (the proficiency bonus, 3)
    w.campaign.encounter.find_mut(&foes[1]).unwrap().hp = 1;
    w.campaign.encounter.find_mut(&fig).unwrap().struck.clear();
    let before = w.campaign.character("fig").unwrap().hp.current;
    let r = w.with_dice(&[18, 1, 20], |w| w.pc_attack_with("fig", fist, &foes[1], RollMode::Normal, AttackOpts::default())).unwrap().unwrap();
    assert!(r.text.contains("Made-up Glee"), "{}", r.text);
    assert_eq!(w.campaign.character("fig").unwrap().hp.current, before + 3);

    // hit: a reaction to take, with no roll
    w.campaign.encounter.turn = 1;
    w.with_dice(&[19, 19, 2], |w| w.creature_attack(&foes[0], 0, &fig, RollMode::Normal)).unwrap().unwrap();
    assert!(w.tactics_for("fig").hit_reactions.contains(&"Made-up Brace".to_string()));
    let r = w.react_to_hit("fig", "Made-up Brace").unwrap();
    assert!(r.text.contains("Made-up Brace"), "{}", r.text);
    assert_eq!(combatant(&w, &fig).temp_hp, 3);
    assert!(combatant(&w, &fig).reaction_used);

    // the start of their turn: 5 temporary hit points on their own; the d4 waits for the player
    w.campaign.encounter.turn = 2;
    w.next_turn();
    assert_eq!(w.campaign.encounter.current().unwrap().id, fig);
    assert_eq!(combatant(&w, &fig).temp_hp, 5);
    assert_eq!(w.campaign.character("fig").unwrap().ready, vec!["Made-up Rally".to_string()]);
    let before = w.campaign.character("fig").unwrap().hp.current;
    w.with_dice(&[3], |w| w.pc_cast("fig", "feature:Made-up Rally", 0, &[], RollMode::Normal)).unwrap().unwrap();
    assert_eq!(w.campaign.character("fig").unwrap().hp.current, before + 3);
    assert!(w.campaign.character("fig").unwrap().ready.is_empty());

    // a made save: a hit point back
    let before = w.campaign.character("fig").unwrap().hp.current;
    w.ask_for_roll(&["fig".to_string()], &dnd_core::asks::Asking { roll: "save:con".into(), dc: Some(10), ..Default::default() });
    let id = w.campaign.asks.iter().rev().find(|a| a.character == "fig").unwrap().id;
    let r = w.with_dice(&[15], |w| w.answer_ask("fig", id)).unwrap().unwrap();
    assert!(r.text.contains("Made-up Resolve"), "{}", r.text);
    assert_eq!(w.campaign.character("fig").unwrap().hp.current, before + 1);
}

/// A made-up creature with these traits (TOML `[[traits]]` tables) and one
/// melee attack, +5 to hit for 1d6 + 2 of `damage_type`.
fn made_up_beast(id: &str, more: &str) -> dnd_core::model::Creature {
    let text = format!(
        r#"
id = "{id}"
name = "Made-up {id}"
size = "Medium"
kind = "beast"
ac = 10
hp = 30
cr = "2"
[abilities]
str = 14
dex = 10
con = 14
int = 3
wis = 10
cha = 5
[[actions]]
name = "Horn"
attack = {{ to_hit = 5, reach = "reach 5 ft., one target", damage = "1d6 + 2", damage_type = "piercing" }}
{more}
"#
    );
    toml::from_str(&text).unwrap()
}

#[test]
fn creature_traits_act_in_a_fight() {
    use dnd_core::grid::Pos;
    use dnd_core::play::RollMode;
    let mut w = free_world();
    let beasts = [
        made_up_beast("pack", "[[traits]]\nname = \"Pack Tactics\"\ndescription = \"Made-up text.\""),
        made_up_beast("pal", ""),
        made_up_beast("mole", "[[traits]]\nname = \"Sunlight Sensitivity\"\ndescription = \"Made-up text.\""),
        made_up_beast("ram", "[[traits]]\nname = \"Charge\"\ndescription = \"If the ram moves at least 20 feet straight toward a target and then hits it with a horn attack on the same turn, the target takes an extra 2 (1d4) piercing damage. If the target is a creature, it must succeed on a DC 12 Strength saving throw or be knocked prone.\"\n[[traits]]\nname = \"Magic Weapons\"\ndescription = \"Made-up text.\""),
        made_up_beast("wall", "damage_resistances = [\"bludgeoning, piercing, and slashing from nonmagical attacks\"]"),
        made_up_beast("troll", "[[traits]]\nname = \"Regeneration\"\ndescription = \"The troll regains 5 hit points at the start of its turn. If the troll takes fire damage, this trait doesn't function at the start of the troll's next turn.\""),
        made_up_beast("shambler", "[[traits]]\nname = \"Undead Fortitude\"\ndescription = \"Made-up text.\""),
        made_up_beast("boss", "[[traits]]\nname = \"Legendary Resistance (2/Day)\"\ndescription = \"Made-up text.\""),
        made_up_beast("wisp", "[[traits]]\nname = \"Made-up Glow\"\neffect = { when = \"turn_start\", targets = \"self\", heal = \"2\" }\n[[traits]]\nname = \"Made-up Sting\"\neffect = { when = \"on_hit\", save = \"con\", dc = \"11\", condition = \"poisoned\" }"),
    ];
    // the damage_resistances line belongs before the tables
    let mut wall = made_up_beast("wall", "");
    wall.damage_resistances = vec!["bludgeoning, piercing, and slashing from nonmagical attacks".into()];
    for b in beasts.into_iter().filter(|b| b.id != "wall").chain([wall]) {
        w.library.insert(Entry::Creature(b), None);
    }
    let gift: Feat = toml::from_str(
        r#"
        id = "made_up_stare_feat"
        name = "Made-up Stare Feat"
        [[features]]
        name = "Made-up Stare"
        action = "action"
        effect = { targets = "creature", range = "60 feet", save = "wis", dc = "15", damage = "2d6", damage_type = "psychic" }
        "#,
    )
    .unwrap();
    w.library.insert(Entry::Feat(gift), None);
    let mut ch = Character::new("fig", "fig");
    ch.species = "human".into();
    ch.classes = vec![ClassLevel { class: "fighter".into(), level: 5, ..Default::default() }];
    ch.base_abilities = Abilities { str: 16, dex: 12, con: 14, int: 10, wis: 10, cha: 10 };
    ch.feats = vec!["made_up_stare_feat".into()];
    w.campaign.characters.push(ch);
    let mut c = w.combatant_from_character("fig").unwrap();
    (c.visible, c.pos) = (true, Some(Pos::new(5, 5)));
    let fig = c.id.clone();
    w.campaign.encounter.combatants.push(c);
    let mut id = std::collections::HashMap::new();
    for (k, x, y) in [("pack", 4, 5), ("pal", 6, 5), ("mole", 12, 12), ("ram", 20, 20), ("wall", 21, 20), ("troll", 30, 30), ("shambler", 32, 30), ("boss", 5, 9), ("wisp", 22, 20)] {
        let mut b = w.combatant_from_creature(k, None).unwrap();
        (b.visible, b.pos) = (true, Some(Pos::new(x, y)));
        id.insert(k, b.id.clone());
        w.campaign.encounter.combatants.push(b);
    }
    w.campaign.encounter.active = true;
    w.campaign.encounter.turn = 0;
    w.campaign.map.width = 40;
    w.campaign.map.height = 40;
    w.touch();
    let hp = |w: &dnd_core::World, k: &str| w.campaign.encounter.find(k).unwrap().hp;

    // Pack Tactics: an ally beside the target, two d20s
    let r = w.with_dice(&[3, 15, 4], |w| w.creature_attack(&id["pack"], 0, &fig, RollMode::Normal)).unwrap().unwrap();
    assert!(r.text.contains("Pack Tactics"), "{}", r.text);
    w.campaign.encounter.find_mut(&id["pal"]).unwrap().pos = Some(Pos::new(15, 15));
    let r = w.with_dice(&[15, 4], |w| w.creature_attack(&id["pack"], 0, &fig, RollMode::Normal)).unwrap().unwrap();
    assert!(!r.text.contains("Pack Tactics"), "no ally near: {}", r.text);

    // Sunlight Sensitivity: in daylight, disadvantage; in the dark, none
    w.campaign.encounter.find_mut(&id["mole"]).unwrap().pos = Some(Pos::new(5, 4));
    let r = w.with_dice(&[15, 3], |w| w.creature_attack(&id["mole"], 0, &fig, RollMode::Normal)).unwrap().unwrap();
    assert!(r.text.contains("Sunlight Sensitivity"), "{}", r.text);
    w.campaign.map.darkness = 1.0;
    let r = w.with_dice(&[15, 3], |w| w.creature_attack(&id["mole"], 0, &fig, RollMode::Normal)).unwrap().unwrap();
    assert!(!r.text.contains("Sunlight Sensitivity"), "{}", r.text);

    // Charge after a run, with Magic Weapons through resistance to nonmagical attacks:
    // 4 + 2 piercing, the extra 3, and the wall's save (a 2) fails: prone
    w.campaign.encounter.find_mut(&id["ram"]).unwrap().moved = 25;
    let before = hp(&w, &id["wall"]);
    let r = w.with_dice(&[15, 4, 3, 2], |w| w.creature_attack(&id["ram"], 0, &id["wall"], RollMode::Normal)).unwrap().unwrap();
    assert!(r.text.contains("Charge"), "{}", r.text);
    assert_eq!(hp(&w, &id["wall"]), before - 9, "{}", r.text);
    assert!(w.campaign.encounter.find(&id["wall"]).unwrap().conditions.contains(&"prone".to_string()), "{}", r.text);
    // once a turn
    let r = w.with_dice(&[15, 15, 4], |w| w.creature_attack(&id["ram"], 0, &id["wall"], RollMode::Normal)).unwrap().unwrap();
    assert!(!r.text.contains("Charge"), "{}", r.text);

    // Undead Fortitude: dropped to 0 by 6, a DC 11 save; a 20 keeps it up
    w.deal_damage(&id["shambler"], 25, "slashing");
    let (_, note) = w.with_dice(&[20], |w| w.deal_damage(&id["shambler"], 6, "slashing")).unwrap();
    assert!(note.contains("DC 11"), "{note}");
    assert!(note.contains("Undead Fortitude") && hp(&w, &id["shambler"]) == 1, "{note}");
    let (_, note) = w.deal_damage(&id["shambler"], 30, "radiant");
    assert!(note.contains("no save") && hp(&w, &id["shambler"]) <= 0, "{note}");

    // Regeneration at the start of its turn, but not after fire
    w.deal_damage(&id["troll"], 10, "slashing");
    let troll_at = w.campaign.encounter.combatants.iter().position(|c| c.id == id["troll"]).unwrap();
    w.campaign.encounter.turn = troll_at - 1;
    w.next_turn();
    assert_eq!(hp(&w, &id["troll"]), 25);
    w.deal_damage(&id["troll"], 10, "fire");
    w.campaign.encounter.turn = troll_at - 1;
    w.next_turn();
    assert_eq!(hp(&w, &id["troll"]), 15, "fire stops it");

    // a homebrew trait at the start of its turn (no dice): 2 back
    w.deal_damage(&id["wisp"], 5, "slashing");
    let wisp_at = w.campaign.encounter.combatants.iter().position(|c| c.id == id["wisp"]).unwrap();
    w.campaign.encounter.turn = wisp_at - 1;
    w.next_turn();
    assert_eq!(hp(&w, &id["wisp"]), 27);
    // and on its hit: the target's save (a 3) fails, poisoned
    let r = w.with_dice(&[15, 15, 4, 3], |w| w.creature_attack(&id["wisp"], 0, &id["wall"], RollMode::Normal)).unwrap().unwrap();
    assert!(r.text.contains("Made-up Sting"), "{}", r.text);
    assert!(w.campaign.encounter.find(&id["wall"]).unwrap().conditions.contains(&"poisoned".to_string()), "{}", r.text);

    // Legendary Resistance: the boss fails the stare's save (2d6 = 8, then a 2), the DM turns it into a success
    // the fighter began at 0 hit points and was hit there: back from the dead first
    dnd_core::play::revive(w.campaign.character_mut("fig").unwrap(), 1);
    w.sync_combatant_from_pc("fig");
    w.heal(&fig, 100);
    w.campaign.encounter.turn = 0;
    let before = hp(&w, &id["boss"]);
    let r = w.with_dice(&[8, 2], |w| w.pc_cast("fig", "feature:Made-up Stare", 0, &[id["boss"].clone()], RollMode::Normal)).unwrap().unwrap();
    assert!(r.text.contains("Legendary Resistance"), "{}", r.text);
    assert_eq!(hp(&w, &id["boss"]), before - 8);
    assert_eq!(w.legendary_left(&id["boss"]), Some((2, 2)));
    w.legendary_succeed(&id["boss"]).unwrap();
    assert_eq!(hp(&w, &id["boss"]), before, "a made save takes no damage");
    assert_eq!(w.legendary_left(&id["boss"]), Some((1, 2)));
    assert!(w.legendary_succeed(&id["boss"]).is_err(), "nothing left to change");
}

#[test]
fn homebrew_conditions_have_rules_of_their_own() {
    use dnd_core::grid::Pos;
    use dnd_core::play::RollMode;
    let root = std::env::temp_dir().join(format!("dnd-core-conditions-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("conditions.toml"),
        r#"
[[conditions]]
name = "Made-up Daze"
description = "A made-up haze."
includes = ["incapacitated"]
saves = { dex = "fail", wis = "disadvantage" }

[[conditions]]
name = "Made-up Gloom"
attacks = "disadvantage"
attacked = "advantage"
checks = "disadvantage"
speed = "half"
modifiers = [{ target = "ac", op = "add", value = "-2" }]

[[conditions]]
name = "Made-up Rot"
turn_start_damage = "1d4 necrotic"
turn_end_save = { ability = "con", dc = 12 }
"#,
    )
    .unwrap();
    let mut w = dnd_core::World::new(vec![content_dir(), root.clone()]);
    // the fights here are about other rules: no one carries a pouch or a focus
    w.campaign.settings.spell_components = false;
    assert!(w.library.rules.conditions.contains(&"made-up gloom".to_string()), "in the condition lists");
    let mut ch = Character::new("fig", "fig");
    ch.species = "human".into();
    ch.classes = vec![ClassLevel { class: "fighter".into(), level: 5, ..Default::default() }];
    ch.base_abilities = Abilities { str: 16, dex: 12, con: 14, int: 10, wis: 10, cha: 10 };
    w.campaign.characters.push(ch);
    let mut c = w.combatant_from_character("fig").unwrap();
    (c.visible, c.pos) = (true, Some(Pos::new(5, 5)));
    let fig = c.id.clone();
    w.campaign.encounter.combatants.push(c);
    let mut g = w.combatant_from_creature("goblin", None).unwrap();
    (g.visible, g.pos, g.hp, g.hp_max) = (true, Some(Pos::new(6, 5)), 30, 30);
    let gob = g.id.clone();
    w.campaign.encounter.combatants.push(g);
    w.campaign.encounter.active = true;
    w.campaign.encounter.turn = 0;
    w.touch();
    let conds = |w: &dnd_core::World, id: &str| w.campaign.encounter.find(id).unwrap().conditions.clone();

    // Daze carries incapacitated, fails Dexterity saves, and takes it off when it ends
    w.add_condition(&gob, "made-up daze");
    w.touch();
    assert!(conds(&w, &gob).contains(&"incapacitated".to_string()));
    let call = dnd_core::odds::Call { roll: "save:dex", ..Default::default() };
    assert!(w.combatant_odds(&gob, &call).auto_fail.is_some());
    let call = dnd_core::odds::Call { roll: "save:wis", ..Default::default() };
    assert_eq!(w.combatant_odds(&gob, &call).mode, RollMode::Disadvantage);
    assert!(w.creature_attack(&gob, 0, &fig, RollMode::Normal).is_err(), "incapacitated: it can't act");
    w.campaign.encounter.find_mut(&gob).unwrap().conditions.retain(|x| x != "made-up daze");
    w.touch();
    assert!(!conds(&w, &gob).contains(&"incapacitated".to_string()), "gone with it");

    // Gloom: half speed, -2 AC, disadvantage on its attacks and checks, advantage against it
    let speed = w.speed_of(&fig);
    let ac = w.sheet("fig").unwrap().ac;
    w.add_condition(&fig, "made-up gloom");
    w.touch();
    assert_eq!(w.speed_of(&fig), speed / 2);
    assert_eq!(w.sheet("fig").unwrap().ac, ac - 2);
    let call = dnd_core::odds::Call { roll: "skill:athletics", ..Default::default() };
    assert_eq!(w.combatant_odds(&fig, &call).mode, RollMode::Disadvantage);
    let r = w.with_dice(&[15, 15, 3], |w| w.creature_attack(&gob, 0, &fig, RollMode::Normal)).unwrap().unwrap();
    assert!(r.text.contains("target made-up gloom"), "{}", r.text);
    let hint = dnd_core::rule_book::condition_hint(&w.library, "Made-up Gloom");
    assert!(hint.contains("half speed"), "{hint}");

    // Rot on the goblin: its damage at the start of its turn, rolled here, and a save at its end
    w.add_condition(&gob, "made-up rot");
    w.campaign.encounter.turn = 0;
    let before = w.campaign.encounter.find(&gob).unwrap().hp;
    let gob_at = w.campaign.encounter.combatants.iter().position(|c| c.id == gob).unwrap();
    assert_eq!(gob_at, 1);
    w.with_dice(&[3], |w| w.next_turn()).unwrap();
    assert_eq!(w.campaign.encounter.find(&gob).unwrap().hp, before - 3);
    // its save at the end of its turn: a 20, so it ends (the fighter's own turn comes next)
    w.with_dice(&[20], |w| w.next_turn()).unwrap();
    assert!(!conds(&w, &gob).contains(&"made-up rot".to_string()));

    // on the fighter: their player rolls the damage and the save
    w.add_condition(&fig, "made-up rot");
    w.campaign.encounter.turn = 1;
    w.with_dice(&[1], |w| w.next_turn()).ok();
    let ask = w.campaign.asks.iter().rev().find(|a| a.character == "fig").unwrap().clone();
    assert!(ask.roll.starts_with("damage:1d4"), "{}", ask.roll);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn new_entries_of_every_kind_play() {
    use dnd_core::play::RollMode;
    let mut w = free_world();
    let like = |name: &str, like: &str| Feature { name: name.into(), level: 1, works_like: like.into(), uses: "1".into(), recharge: "short_rest".into(), action: "bonus_action".into(), ..Default::default() };
    let made_up = || vec![like("Made-up Wind", "Second Wind"), like("Made-up Dodge", "Evasion")];

    // a race, class, subclass, background and feat of their own, each with a feature like a built-in one
    let mut sp = w.library.species["human"].clone();
    (sp.id, sp.traits) = ("made_folk".into(), made_up());
    w.library.insert(Entry::Species(sp), None);
    let mut cl = w.library.classes["wizard"].clone();
    cl.id = "made_class".into();
    cl.features.extend(made_up());
    w.library.insert(Entry::Class(cl), None);
    let mut sub = w.library.subclasses.values().find(|s| s.class == "wizard").unwrap().clone();
    (sub.id, sub.features) = ("made_sub".into(), made_up());
    w.library.insert(Entry::Subclass(sub), None);
    let mut bg = w.library.backgrounds["acolyte"].clone();
    bg.id = "made_past".into();
    bg.feature = Some(like("Made-up Wind", "Second Wind"));
    w.library.insert(Entry::Background(bg), None);
    w.library.insert(Entry::Feat(Feat { id: "made_feat".into(), name: "Made-up Feat".into(), features: made_up(), ..Default::default() }), None);
    for kind in ["species", "class", "subclass", "background", "feat"] {
        let mut ch = Character::new(kind, kind);
        ch.species = if kind == "species" { "made_folk" } else { "human" }.into();
        ch.background = if kind == "background" { "made_past" } else { "acolyte" }.into();
        ch.classes = vec![ClassLevel { class: if kind == "class" { "made_class" } else { "wizard" }.into(), level: 5, subclass: (kind == "subclass").then(|| "made_sub".into()), ..Default::default() }];
        ch.base_abilities = Abilities { str: 10, dex: 10, con: 14, int: 16, wis: 10, cha: 10 };
        if kind == "feat" {
            ch.feats = vec!["made_feat".into()];
        }
        ch.hp.current = 1;
        w.campaign.characters.push(ch);
        let s = w.sheet(kind).unwrap();
        assert!(kind == "background" || dnd_core::passives::has(&s, "Evasion"), "{kind}");
        let r = w.with_dice(&[4], |w| w.use_feature(kind, "Made-up Wind", "", 0, "")).unwrap().unwrap();
        assert!(r.text.contains("regains"), "{kind}: {}", r.text);
        assert_eq!(w.campaign.character(kind).unwrap().hp.current, 5, "{kind}");
    }

    // spells of their own: one like Eldritch Blast, one that frightens, one that wards, one that heals
    let spell = |id: &str, name: &str, level: u32| Spell { id: id.into(), name: name.into(), level, school: "evocation".into(), casting_time: "1 action".into(), range: "60 feet".into(), duration: "1 minute".into(), classes: vec!["warlock".into()], ..Default::default() };
    let bolt = Spell { attack: true, damage: "1d8".into(), damage_type: "cold".into(), works_like: "Eldritch Blast".into(), duration: "Instantaneous".into(), ..spell("made_bolt", "Made-up Bolt", 0) };
    let dread = Spell { save: "wis".into(), save_half: true, damage: "2d6".into(), damage_type: "psychic".into(), upcast: "1d6".into(), condition: "frightened".into(), repeat_save: true, ..spell("made_dread", "Made-up Dread", 1) };
    let ward = Spell { temp_hp: "5".into(), modifiers: vec![Modifier { target: "ac".into(), op: dnd_core::model::ModOp::Add, value: "2".into(), ..Default::default() }], ..spell("made_ward", "Made-up Ward", 1) };
    // healing written as a damage type heals
    let mend = Spell { damage: "1d8 + mod".into(), damage_type: "healing".into(), duration: "Instantaneous".into(), ..spell("made_mend", "Made-up Mend", 1) };
    for s in [bolt, dread, ward, mend] {
        w.library.insert(Entry::Spell(s), None);
    }
    let mut ch = Character::new("wlk", "wlk");
    ch.species = "human".into();
    ch.classes = vec![ClassLevel { class: "warlock".into(), level: 5, ..Default::default() }];
    ch.base_abilities = Abilities { str: 10, dex: 10, con: 14, int: 10, wis: 10, cha: 15 };
    ch.hp.current = 10;
    ch.spells.known = ["made_bolt", "made_dread", "made_ward", "made_mend"].map(String::from).to_vec();
    let agonizing = w.library.feats["inv_agonizing_blast"].clone();
    // the invocations ask for eldritch blast: the new spell counts
    let ok = |w: &dnd_core::World, ch: &Character| dnd_core::requirements::feat_failure(&dnd_core::requirements::env(ch, &dnd_core::sheet::derive(ch, &w.library)), &agonizing).is_none();
    assert!(ok(&w, &ch));
    let without = Character { spells: Default::default(), ..ch.clone() };
    assert!(!ok(&w, &without));
    ch.choices.insert("Eldritch Invocations".into(), vec!["inv_agonizing_blast".into(), "inv_repelling_blast".into()]);
    w.campaign.characters.push(ch);
    w.campaign.map = MapState::new("Field", 20, 20);
    let mut c = w.combatant_from_character("wlk").unwrap();
    c.visible = true;
    let wlk = c.id.clone();
    w.campaign.encounter.combatants.push(c);
    let mut g = w.combatant_from_creature("goblin", None).unwrap();
    (g.visible, g.hp, g.hp_max) = (true, 60, 60);
    let gob = g.id.clone();
    w.campaign.encounter.combatants.push(g);
    w.campaign.encounter.find_mut(&wlk).unwrap().pos = Some(dnd_core::grid::Pos::new(2, 5));
    w.campaign.encounter.find_mut(&gob).unwrap().pos = Some(dnd_core::grid::Pos::new(6, 5));
    w.campaign.encounter.active = true;
    let on = |w: &dnd_core::World, id: &str| w.campaign.encounter.find(id).unwrap().clone();
    let fresh = |w: &mut dnd_core::World| {
        w.campaign.encounter.turn = 0;
    };

    // the invocations work on the new spell: +3 Charisma on each of two beams
    let r = w.with_dice(&[15, 3], |w| w.pc_cast("wlk", "made_bolt", 0, std::slice::from_ref(&gob), RollMode::Normal)).unwrap().unwrap();
    assert!(r.text.contains("Repelling Blast pushes it 10 ft"), "{}", r.text);
    assert_eq!(on(&w, &gob).pos, Some(dnd_core::grid::Pos::new(8, 5)));
    assert_eq!(on(&w, &gob).hp, 60 - (3 + 2 * 3), "{}", r.text);
    // a failed save: the damage, 2d6 more from the higher slot, and the condition
    fresh(&mut w);
    let r = w.with_dice(&[5, 3, 1], |w| w.pc_cast("wlk", "made_dread", 3, std::slice::from_ref(&gob), RollMode::Normal)).unwrap().unwrap();
    assert!(on(&w, &gob).conditions.iter().any(|c| c == "frightened"), "{}", r.text);
    assert_eq!(on(&w, &gob).hp, 51 - 8, "{}", r.text);
    // on the caster: temporary hit points, and Armor Class on the sheet while it lasts
    fresh(&mut w);
    let ac = w.sheet("wlk").unwrap().ac;
    w.pc_cast("wlk", "made_ward", 3, std::slice::from_ref(&wlk), RollMode::Normal).unwrap();
    assert_eq!(w.sheet("wlk").unwrap().ac, ac + 2);
    assert_eq!(w.campaign.character("wlk").unwrap().hp.temp, 5);
    // and healing heals
    w.campaign.character_mut("wlk").unwrap().spells.slots_used.clear();
    w.campaign.character_mut("wlk").unwrap().spells.pact_slots_used = 0;
    fresh(&mut w);
    let r = w.with_dice(&[4], |w| w.pc_cast("wlk", "made_mend", 3, std::slice::from_ref(&wlk), RollMode::Normal)).unwrap().unwrap();
    assert_eq!(w.campaign.character("wlk").unwrap().hp.current, 17, "{}", r.text);
}

/// "plus 2d6 fire" on a creature's attack: rolled with every hit, of its own
/// type, and all of the hit lands at once.
#[test]
fn a_creatures_extra_damage_is_rolled_on_a_hit() {
    use dnd_core::grid::Pos;
    use dnd_core::play::RollMode;
    let mut w = free_world();
    let mut biter = made_up_beast("biter", "");
    biter.actions[0].attack = Some(Attack { to_hit: 5, reach: "reach 5 ft.".into(), damage: "1d6 + 2".into(), damage_type: "piercing".into(), extra: "plus 2d6 fire".into() });
    let mut wall = made_up_beast("wall", "");
    wall.damage_resistances = vec!["fire".into()];
    for b in [biter, wall, made_up_beast("post", "")] {
        w.library.insert(Entry::Creature(b), None);
    }
    let mut id = std::collections::HashMap::new();
    for (k, x) in [("biter", 5), ("wall", 6), ("post", 4)] {
        let mut b = w.combatant_from_creature(k, None).unwrap();
        (b.visible, b.pos, b.hp, b.hp_max, b.ac) = (true, Some(Pos::new(x, 5)), 100, 100, 10);
        id.insert(k, b.id.clone());
        w.campaign.encounter.combatants.push(b);
    }
    w.campaign.encounter.active = true;
    w.touch();
    let bite = |w: &mut dnd_core::World, dice: &[u32], at: &str| {
        let before = w.campaign.encounter.find(at).unwrap().hp;
        let r = w.with_dice(dice, |w| w.creature_attack(&id["biter"], 0, at, RollMode::Normal)).unwrap().unwrap();
        (before - w.campaign.encounter.find(at).unwrap().hp, r)
    };
    // 4 + 2 piercing, 8 fire
    let (lost, r) = bite(&mut w, &[15, 4, 8], &id["post"]);
    assert_eq!((lost, r.damage), (14, 14), "{}", r.text);
    assert!(r.text.contains("for 6 piercing + 8 fire"), "{}", r.text);
    // half the fire against resistance to it, and all of the bite
    let (lost, r) = bite(&mut w, &[15, 4, 8], &id["wall"]);
    assert_eq!(lost, 10, "{}", r.text);
    // nothing on a miss
    assert_eq!(bite(&mut w, &[2], &id["post"]).0, 0);
    // a critical hit doubles both; the house rule maxes the extra dice
    let (lost, r) = bite(&mut w, &[20, 3, 18], &id["post"]);
    assert_eq!(lost, (3 + 2) + 18, "{}", r.text);
    w.campaign.settings.crit_max_dice = true;
    let (lost, r) = bite(&mut w, &[20, 1, 5], &id["post"]);
    assert_eq!(lost, (1 + 6 + 2) + (5 + 12), "{}", r.text);
    w.campaign.settings.crit_max_dice = false;
    // one hit, one concentration save, for all of it: 8 + 12 is DC 10
    w.campaign.encounter.find_mut(&id["post"]).unwrap().concentrating_on = "a made-up spell".into();
    let (_, r) = bite(&mut w, &[15, 6, 12, 19], &id["post"]);
    assert_eq!(r.text.matches("concentration save").count(), 1, "{}", r.text);
}

/// What an attack's `extra` may say, and that the built-in creatures' extras
/// all say something the app rolls.
#[test]
fn extra_damage_is_read_from_its_words() {
    let read = |t: &str| Attack { extra: t.into(), ..Default::default() }.extra_dice();
    let one = |d: &str, k: &str| vec![(d.to_string(), k.to_string())];
    assert_eq!(read("plus 2d6 fire"), one("2d6", "fire"));
    assert_eq!(read("plus 2d10 + 6 slashing"), one("2d10 + 6", "slashing"));
    assert_eq!(read("Plus 7 (2d6) fire damage."), one("2d6", "fire"));
    assert_eq!(read("plus 1d6 cold plus 1d4 acid"), [one("1d6", "cold"), one("1d4", "acid")].concat());
    for note in ["", "the target is grappled", "plus 2d6 poison if it is asleep", "plus 1d6 made-up"] {
        assert!(read(note).is_empty(), "{note}");
    }
    let w = free_world();
    for c in w.library.creatures.values() {
        for f in c.actions.iter().chain(&c.reactions).chain(&c.legendary_actions) {
            let Some(a) = &f.attack else { continue };
            assert!(a.extra.is_empty() || !a.extra_dice().is_empty(), "{} {}: {}", c.name, f.name, a.extra);
            // "… damage, or … with two hands, plus 3 (1d6) fire damage"
            let hit = f.description.split_once("Hit:").map(|h| h.1.split(". ").next().unwrap_or("")).unwrap_or("");
            let more = hit.split("plus ").skip(1).any(|p| p.starts_with(|c: char| c.is_ascii_digit()) && p.contains(" damage"));
            assert!(!more || !a.extra.is_empty(), "{} {}: the extra damage is only in its text", c.name, f.name);
        }
    }
}

/// A pack's templates carry its book's name, what it adds to another pack's
/// creatures shows on them and is never saved with them.
#[test]
fn templates_and_additions_come_from_a_pack() {
    let hb = std::env::temp_dir().join(format!("dnd_templates_{}", std::process::id()));
    std::fs::create_dir_all(hb.join("BOOK/creatures")).unwrap();
    std::fs::write(hb.join("BOOK/pack.toml"), "name = \"A Book\"\nprivate = true\n").unwrap();
    std::fs::write(
        hb.join("BOOK/creature_templates.toml"),
        "[[template]]\nid = \"husk\"\nname = \"Husk\"\npage = 3\ncalled = \"{name} Husk\"\nchange = { kind = \"undead\" }\n[[addition]]\ncreatures = [\"goblin\", \"nobody\"]\n[[addition.actions]]\nname = \"Made-up Whistle\"\ndescription = \"It whistles.\"\n",
    )
    .unwrap();
    let mut lib = Library::load_packs(&[content_dir(), hb.clone()]);
    let _ = std::fs::remove_dir_all(&hb);
    assert!(lib.warnings.is_empty(), "{:?}", lib.warnings);
    let whistles = |c: &Creature| c.actions.iter().filter(|a| a.name == "Made-up Whistle").count();
    let goblin = lib.creatures["goblin"].clone();
    assert_eq!(whistles(&goblin), 1);
    assert_eq!(goblin.actions.last().unwrap().added_by, "A Book");
    assert!(!dnd_core::library::entry_to_toml(&Entry::Creature(goblin.clone())).unwrap().contains("Whistle"), "it stays in the book's file");
    // edited and put back: still there, once
    lib.insert(Entry::Creature(goblin.clone()), None);
    assert_eq!(whistles(&lib.creatures["goblin"]), 1);
    let t = lib.creature_templates.iter().find(|t| t.name.contains("Husk")).expect("the book's template");
    let made = dnd_core::creature_templates::apply(t, &goblin, &lib, &Default::default());
    assert_eq!((made.name.as_str(), made.kind.as_str(), made.description.as_str()), ("Goblin Husk", "undead", "Goblin with the Husk template (A Book, page 3)."));
    assert!(dnd_core::library::entry_to_toml(&Entry::Creature(made)).unwrap().contains("Whistle"), "its own now");
}

/// A second book can add to a lair, whichever book is read first.
#[test]
fn a_book_adds_to_the_lair_another_gave() {
    let hb = std::env::temp_dir().join(format!("dnd_more_lair_{}", std::process::id()));
    let act = |n: &str| format!("[[addition.lair.actions]]\nname = \"{n}\"\ndescription = \"It shakes.\"\n");
    for (dir, more, names) in [("A", "more = true\n", ["Third", "First"]), ("B", "repeat = \"not_twice\"\n", ["First", "Second"])] {
        std::fs::create_dir_all(hb.join(dir)).unwrap();
        std::fs::write(hb.join(dir).join("pack.toml"), format!("name = \"Book {dir}\"\n")).unwrap();
        std::fs::write(hb.join(dir).join("creature_templates.toml"), format!("[[addition]]\ncreatures = [\"goblin\"]\n[addition.lair]\n{more}{}{}", act(names[0]), act(names[1]))).unwrap();
    }
    let mut lib = Library::load_packs(&[content_dir(), hb.clone()]);
    let _ = std::fs::remove_dir_all(&hb);
    assert!(lib.warnings.is_empty(), "{:?}", lib.warnings);
    let names = |c: &Creature| c.lair.as_ref().map(|l| l.actions.iter().map(|a| a.name.clone()).collect::<Vec<_>>()).unwrap_or_default();
    let mut goblin = lib.creatures["goblin"].clone();
    assert_eq!(names(&goblin), ["First", "Second", "Third"]);
    assert_eq!(goblin.lair.as_ref().unwrap().repeat, dnd_core::creature_lairs::Repeat::NotTwice);
    // a creature's own lair is added to as well, and its file keeps only its own
    let l = goblin.lair.as_mut().unwrap();
    l.added_by.clear();
    l.actions.truncate(1);
    lib.insert(Entry::Creature(goblin), None);
    let goblin = lib.creatures["goblin"].clone();
    assert_eq!(names(&goblin), ["First", "Third"]);
    let file = dnd_core::library::entry_to_toml(&Entry::Creature(goblin)).unwrap();
    assert!(file.contains("First") && !file.contains("Third") && !file.contains("more"), "{file}");
}

/// Resistance in the dark goes by the map's light where the creature stands,
/// and one whose trait says it is invisible starts so.
#[test]
fn shadow_and_invisible_traits_in_a_fight() {
    use dnd_core::grid::Pos;
    let mut w = free_world();
    let gloom = made_up_beast("gloom", "[[traits]]\nname = \"Made-up Gloom\"\ndescription = \"While in dim light or darkness, the gloom has resistance to damage that isn't force or radiant.\"\nworks_like = \"Resistance in Dim Light\"");
    let sly = made_up_beast("sly", "[[traits]]\nname = \"Invisibility\"\ndescription = \"It turns invisible until it attacks.\"");
    for b in [gloom, sly] {
        w.library.insert(Entry::Creature(b), None);
    }
    assert_eq!(w.combatant_from_creature("invisible_stalker", None).unwrap().conditions, ["invisible"]);
    for seen in ["gloom", "sly", "goblin", "imp"] {
        assert!(w.combatant_from_creature(seen, None).unwrap().conditions.is_empty(), "{seen}");
    }
    let mut c = w.combatant_from_creature("gloom", None).unwrap();
    (c.pos, c.hp, c.hp_max) = (Some(Pos::new(3, 3)), 500, 500);
    let id = c.id.clone();
    w.campaign.encounter.combatants.push(c);
    (w.campaign.map.width, w.campaign.map.height) = (20, 20);
    let mut hit = |dark: f32, light: u32, kind: &str| {
        w.campaign.map.darkness = dark;
        w.campaign.encounter.find_mut(&id).unwrap().light = light;
        w.deal_damage_as(&id, 10, kind, true).0
    };
    assert_eq!(hit(0.0, 0, "fire"), 10, "daylight");
    assert_eq!(hit(0.5, 0, "fire"), 5, "dim light");
    assert_eq!(hit(1.0, 0, "slashing"), 5, "the dark");
    assert_eq!(hit(1.0, 0, "radiant"), 10, "not that kind");
    assert_eq!(hit(1.0, 20, "fire"), 10, "a torch beside it");
    // no map: the DM is told
    w.campaign.map.width = 0;
    let (lost, note) = w.deal_damage_as(&id, 10, "fire", true);
    assert!(lost == 10 && note.contains("the DM decides"), "{note}");
}

/// A spell a trait gives so many times a day is cast with the trait's use,
/// whether the character has spell slots or not.
#[test]
fn a_traits_spell_is_cast_with_its_own_use() {
    use dnd_core::class_options::{granted_casts, CastOpts};
    use dnd_core::play::RollMode;
    let mut w = free_world();
    w.campaign = Campaign::new("t");
    w.campaign.settings.players_apply_damage = true;
    let mut ch = Character::new("ann", "Ann");
    ch.species = "tiefling".into();
    ch.classes = vec![ClassLevel { class: "fighter".into(), level: 5, ..Default::default() }];
    ch.hp.current = 30;
    w.campaign.characters.push(ch);
    let me = w.combatant_from_character("ann").unwrap();
    w.campaign.encounter.combatants.push(me);
    let mut ogre = w.combatant_from_creature("ogre", None).unwrap();
    ogre.id = "ogre".into();
    ogre.visible = true;
    w.campaign.encounter.combatants.push(ogre);
    let rebuke = w.library.spells["hellish_rebuke"].clone();
    let way = granted_casts(&w.sheet("ann").unwrap(), &rebuke);
    assert_eq!((way.len(), way[0].level), (1, 2), "{way:?}");
    let by = |f: &str| CastOpts { feature: f.into(), ..Default::default() };
    let foe = ["ogre".to_string()];
    let trait_name = way[0].feature.clone();
    // no slots: only the trait pays
    assert!(w.pc_cast("ann", "hellish_rebuke", 1, &foe, RollMode::Normal).unwrap_err().contains("slot"));
    let e = w.pc_cast_with("ann", "hellish_rebuke", 1, &foe, None, RollMode::Normal, &by("Infernal Legacy: Darkness")).unwrap_err();
    assert!(e.contains("that way"), "{e}");
    let r = w.pc_cast_with("ann", "hellish_rebuke", 0, &foe, None, RollMode::Normal, &by(&trait_name)).unwrap();
    assert!(r.text.contains(&trait_name) && !r.text.contains("slot"), "{}", r.text);
    assert_eq!(w.uses_left("ann", &trait_name), 0);
    let e = w.pc_cast_with("ann", "hellish_rebuke", 0, &foe, None, RollMode::Normal, &by(&trait_name)).unwrap_err();
    assert!(e.contains("until you rest"), "{e}");
    w.rest("ann", true).unwrap();
    assert_eq!(w.uses_left("ann", &trait_name), 1);
    // a caster with slots keeps them
    w.campaign.characters[0].classes = vec![ClassLevel { class: "wizard".into(), level: 5, ..Default::default() }];
    w.pc_cast_with("ann", "hellish_rebuke", 0, &foe, None, RollMode::Normal, &by(&trait_name)).unwrap();
    assert!(w.campaign.characters[0].spells.slots_used.iter().all(|n| *n == 0));
    w.pc_cast("ann", "hellish_rebuke", 1, &foe, RollMode::Normal).unwrap();
    assert_eq!(w.campaign.characters[0].spells.slots_used[0], 1);
}

/// The base pack has the SRD's tools and no rating for fights; a book brings
/// its own of both.
#[test]
fn a_book_adds_tools_and_the_table_that_rates_fights() {
    let root = std::env::temp_dir().join(format!("dnd-booktools-{}", std::process::id()));
    let hb = root.join("homebrew");
    std::fs::create_dir_all(hb.join("BOOK")).unwrap();
    std::fs::write(hb.join("BOOK/pack.toml"), "name = \"Book\"\n[[tools]]\nname = \"Chess set\"\ngroup = \"gaming\"\n[[tools]]\nname = \"dice set\"\ngroup = \"gaming\"\n").unwrap();
    std::fs::write(hb.join("BOOK/encounter_difficulty.toml"), "thresholds = [[10, 20, 30, 40]]\nmultipliers = [0.5, 1.0, 2.0]\nupto = [1]\n").unwrap();
    let base = Library::load_packs(&[content_dir()]);
    let lib = Library::load_packs(&[content_dir(), hb.clone()]);
    let _ = std::fs::remove_dir_all(&root);

    let gaming = |l: &Library| l.rules.tools.iter().filter(|t| t.group == "gaming").map(|t| t.name.clone()).collect::<Vec<_>>();
    assert_eq!(gaming(&base), ["Dice set", "Playing card set"], "the SRD's gaming sets");
    assert_eq!(gaming(&lib), ["Dice set", "Playing card set", "Chess set"], "one added, the one already there not doubled");
    assert!(lib.feats.contains_key(&dnd_core::model::tool_option_id("Chess set")), "and it can be picked");
    assert!(lib.warnings.is_empty(), "{:?}", lib.warnings);

    assert!(base.difficulty.is_none(), "the SRD has no table for rating a fight");
    let a = dnd_core::difficulty::assess(lib.difficulty.as_ref(), &[1, 1], &[15, 15]);
    assert_eq!((a.thresholds, a.adjusted, a.rating), ([20, 40, 60, 80], 60, Some(dnd_core::difficulty::Rating::Hard)));
    for id in ["skilled", "land_underdark"] {
        assert!(!base.feats.contains_key(id), "{id} is not in the SRD 5.1");
    }
    for id in ["chromatic_orb", "ray_of_sickness"] {
        assert!(!base.spells.contains_key(id), "{id} is not in the SRD 5.1");
    }
}
