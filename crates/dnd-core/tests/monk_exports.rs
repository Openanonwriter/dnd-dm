//! A level 20 elf monk (Way of the Open Hand): the character with the most
//! features in the base pack, used to check the exports with a full page.
//! Set DND_EXPORT_SAMPLES to a folder to write the pages there.

use dnd_core::model::*;
use dnd_core::{derive, Library};
use std::collections::BTreeMap;
use std::path::PathBuf;

fn content_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content")
}

fn asi(level: u32, ups: &[(&str, i32)]) -> Advancement {
    Advancement { level, class: String::new(), ability_increases: ups.iter().map(|(k, v)| (k.to_string(), *v)).collect::<BTreeMap<_, _>>(), feat: None }
}

#[test]
fn level_20_elf_monk_exports() {
    let lib = Library::load_packs(&[content_dir()]);
    let mut ch = Character::new("lirael", "Lirael Moonwhisper");
    ch.species = "elf".into();
    ch.background = "acolyte".into();
    ch.alignment = "Lawful Neutral".into();
    ch.classes = vec![ClassLevel { class: "monk".into(), subclass: Some("open_hand".into()), level: 20, ..Default::default() }];
    ch.base_abilities = Abilities { str: 8, dex: 15, con: 13, int: 10, wis: 15, cha: 8 };
    ch.ability_method = "point_buy".into();
    ch.advancements = vec![
        asi(4, &[("dex", 2)]),
        asi(8, &[("dex", 1), ("wis", 1)]),
        asi(12, &[("wis", 2)]),
        asi(16, &[("wis", 2)]),
        Advancement { level: 19, feat: Some("skilled".into()), ..asi(19, &[]) },
    ];
    ch.choices.insert("Skilled".into(), vec!["skill_arcana".into(), "skill_nature".into(), "skill_survival".into()]);
    ch.skill_proficiencies = vec!["acrobatics".into(), "stealth".into()];
    ch.languages = vec!["Sylvan".into()];
    ch.choices.insert("Cantrip".into(), vec!["fire_bolt".into()]);
    ch.inventory = vec![
        InventoryItem { item: "quarterstaff".into(), qty: 1, equipped: true, ..Default::default() },
        InventoryItem { item: "dart".into(), qty: 10, equipped: true, ..Default::default() },
    ];
    ch.personality = "I am calm in a storm and speak only when it matters.".into();
    ch.ideals = "Discipline. The body is a temple; the mind its keeper.".into();
    ch.bonds = "The monastery that raised me burned. I will find who lit the fire.".into();
    ch.flaws = "I trust stillness more than people.".into();
    ch.appearance = "Silver hair in a long braid, grey robes, bare feet, a tattooed crescent on each palm.".into();
    ch.backstory = "Left at the gate of the Monastery of the Quiet Moon as a child, Lirael spent two centuries learning the Open Hand. When the monastery burned she walked out of the ashes with nothing but her staff and a name: the Ember Court.".into();
    let s = derive(&ch, &lib);
    ch.hp.current = s.hp_max;
    let s = derive(&ch, &lib);
    // Martial Arts: Dex and the d10 for a monk weapon and an unarmed strike
    let attack = |name: &str| s.attacks.iter().find(|a| a.name == name).map(|a| (a.bonus, a.damage.clone())).unwrap();
    assert_eq!(attack("Quarterstaff"), (11, "1d10 + 5".to_string()));
    assert_eq!(attack("Unarmed Strike"), (11, "1d10 + 5".to_string()));
    assert_eq!(attack("Dart"), (11, "1d4 + 5".to_string()), "a ranged weapon isn't a monk weapon");
    // Empty Body's resistance lasts only while it's up: not a standing one
    assert!(s.damage_resistances.is_empty(), "{:?}", s.damage_resistances);
    // in armor, no Martial Arts
    let mut armored = ch.clone();
    armored.inventory.push(InventoryItem { item: "leather_armor".into(), qty: 1, equipped: true, ..Default::default() });
    let a = derive(&armored, &lib);
    let staff = a.attacks.iter().find(|x| x.name == "Quarterstaff").unwrap();
    assert_eq!((staff.bonus, staff.damage.as_str()), (5, "1d6 - 1"));
    let sheet = dnd_core::classic_sheet::classic_sheet_html(&s, Some(&ch), None, &lib);
    let block = dnd_core::export::stat_block_html(&s, &lib);
    let economy = dnd_core::action_economy::action_economy_html(&s, &lib);
    assert!(sheet.contains("Perfect Self") && block.contains("Lirael") && economy.contains("Lirael"));
    // a long stat block prints smaller, to fit on one page
    assert!(block.contains("<body class=\"s11\">"), "{}", &block[block.find("<body").unwrap()..][..30]);
    // a pick shows its name, not its id
    assert!(sheet.contains("<b>Cantrip</b>: Fire Bolt"), "the elf's cantrip by name");
    if let Ok(dir) = std::env::var("DND_EXPORT_SAMPLES") {
        let dir = PathBuf::from(dir);
        std::fs::write(dir.join("monk_sheet.html"), &sheet).unwrap();
        std::fs::write(dir.join("monk_stat_block.html"), &block).unwrap();
        std::fs::write(dir.join("monk_action_economy.html"), &economy).unwrap();
    }
}

/// A level 20 hill dwarf cleric (Life Domain) with Wisdom 20, five cantrips
/// and 25 prepared spells: the longest spell list a stat block gets.
#[test]
fn level_20_cleric_exports() {
    let lib = Library::load_packs(&[content_dir()]);
    let (s, ch) = level_20_cleric(&lib, "life_domain", &[]);
    write_cleric_exports(&s, &ch, &lib, "cleric");
}

/// The same cleric in the Arcana Domain, from the homebrew/SCAG folder kept
/// beside the repo (not in git: skipped where it's missing, as on GitHub).
#[test]
fn level_20_arcana_cleric_exports() {
    let homebrew = content_dir().join("../homebrew");
    let lib = Library::load_packs(&[content_dir(), homebrew]);
    if !lib.subclasses.contains_key("arcana_domain") {
        eprintln!("no homebrew Arcana Domain here: skipped");
        return;
    }
    // Arcane Initiate's two wizard cantrips, Arcane Mastery's 6th to 9th level wizard spells
    let wizard = |level: u32, n: usize| -> Vec<String> {
        lib.spells.values().filter(|sp| sp.level == level && sp.classes.iter().any(|c| c == "wizard")).take(n).map(|sp| sp.id.clone()).collect()
    };
    let picks = [
        ("Arcane Initiate", wizard(0, 2)),
        ("Arcane Mastery (6th level)", wizard(6, 1)),
        ("Arcane Mastery (7th level)", wizard(7, 1)),
        ("Arcane Mastery (8th level)", wizard(8, 1)),
        ("Arcane Mastery (9th level)", wizard(9, 1)),
    ];
    let (s, ch) = level_20_cleric(&lib, "arcana_domain", &picks);
    write_cleric_exports(&s, &ch, &lib, "arcana_cleric");
}

fn level_20_cleric(lib: &Library, domain: &str, picks: &[(&str, Vec<String>)]) -> (dnd_core::Sheet, Character) {
    let mut ch = Character::new("brother_aldric", "Brother Aldric");
    ch.species = "dwarf".into();
    ch.background = "acolyte".into();
    ch.alignment = "Lawful Good".into();
    ch.classes = vec![ClassLevel { class: "cleric".into(), subclass: Some(domain.into()), level: 20, ..Default::default() }];
    for (feature, ids) in picks {
        ch.choices.insert(feature.to_string(), ids.clone());
    }
    // hill dwarf: +2 Con, +1 Wis
    ch.base_abilities = Abilities { str: 14, dex: 10, con: 14, int: 8, wis: 15, cha: 12 };
    ch.ability_method = "point_buy".into();
    ch.advancements = vec![
        asi(4, &[("wis", 2)]),
        asi(8, &[("wis", 2)]),
        asi(12, &[("con", 2)]),
        asi(16, &[("str", 2)]),
        asi(19, &[("con", 2)]),
    ];
    ch.skill_proficiencies = vec!["medicine".into(), "persuasion".into()];
    // the first cleric spells of each level, alphabetically: 5 cantrips and
    // 25 prepared (Wis +5 + level 20) spread over the nine levels
    let cleric = |level: u32, n: usize| -> Vec<String> {
        lib.spells.values().filter(|sp| sp.level == level && sp.classes.iter().any(|c| c == "cleric")).take(n).map(|sp| sp.id.clone()).collect()
    };
    ch.spells.known = cleric(0, 5);
    ch.spells.prepared = [(1, 4), (2, 3), (3, 4), (4, 3), (5, 3), (6, 2), (7, 2), (8, 2), (9, 2)].iter().flat_map(|&(l, n)| cleric(l, n)).collect();
    assert_eq!((ch.spells.known.len(), ch.spells.prepared.len()), (5, 25), "enough cleric spells in the pack");
    ch.inventory = vec![
        InventoryItem { item: "mace".into(), qty: 1, equipped: true, ..Default::default() },
        InventoryItem { item: "chain_mail".into(), qty: 1, equipped: true, ..Default::default() },
        InventoryItem { item: "shield".into(), qty: 1, equipped: true, ..Default::default() },
        InventoryItem { item: "light_crossbow".into(), qty: 1, equipped: true, ..Default::default() },
    ];
    ch.personality = "I quote the hymns of Moradin for every occasion, fitting or not.".into();
    ch.ideals = "Charity. I always try to help those in need, whatever it costs me.".into();
    ch.bonds = "The temple of the Deep Forge is my home, and its people my family.".into();
    ch.flaws = "I am slow to forgive anyone who harms a child of the clan.".into();
    let s = derive(&ch, lib);
    ch.hp.current = s.hp_max;
    let s = derive(&ch, lib);
    assert_eq!(s.abilities.wis, 20);
    (s, ch)
}

fn write_cleric_exports(s: &dnd_core::Sheet, ch: &Character, lib: &Library, prefix: &str) {
    let sheet = dnd_core::classic_sheet::classic_sheet_html(s, Some(ch), None, lib);
    let block = dnd_core::export::stat_block_html(s, lib);
    let economy = dnd_core::action_economy::action_economy_html(s, lib);
    assert!(block.contains("Brother Aldric") && block.contains("9th level"), "the stat block lists the spells up to 9th level");
    // smaller than the full size, to fit on one page: 13 px for the Life Domain; the
    // Arcana Domain comes from the homebrew folder, whose wording may be longer, so 12 or less
    let sizes: &[&str] = if prefix == "arcana_cleric" { &["s12", "s11", "s10"] } else { &["s13"] };
    assert!(sizes.iter().any(|z| block.contains(&format!("<body class=\"{z}\">"))), "{}", &block[block.find("<body").unwrap()..][..30]);
    if let Ok(dir) = std::env::var("DND_EXPORT_SAMPLES") {
        let dir = PathBuf::from(dir);
        std::fs::write(dir.join(format!("{prefix}_sheet.html")), &sheet).unwrap();
        std::fs::write(dir.join(format!("{prefix}_stat_block.html")), &block).unwrap();
        std::fs::write(dir.join(format!("{prefix}_action_economy.html")), &economy).unwrap();
    }
}

/// Tasha's optional expanded spell lists (homebrew/TCE, beside the repo and
/// not in git: skipped where it's missing): every spell a class's list names
/// exists, and names that class among its classes, which is what the spell
/// cards, the Browse filter and the builder's spell picks go by.
#[test]
fn tashas_expanded_spells_reach_their_classes() {
    let homebrew = content_dir().join("../homebrew");
    if !homebrew.join("TCE/classes").is_dir() {
        eprintln!("no homebrew/TCE here: skipped");
        return;
    }
    let lib = Library::load_packs(&[content_dir(), homebrew]);
    let unknown: Vec<&String> = lib.warnings.iter().filter(|w| w.contains("spell list names unknown spell")).collect();
    assert!(unknown.is_empty(), "{unknown:#?}");
    let mut checked = 0;
    // a class's own list, or one a book adds to the class (`spell_list`)
    let own = lib.classes.values().filter_map(|c| c.spellcasting.as_ref().map(|sc| (c.id.clone(), sc.list.clone())));
    let added = lib.class_additions.iter().map(|a| (a.class.clone(), a.spells.clone()));
    for (class, list) in own.chain(added) {
        for id in &list {
            let spell = &lib.spells[id];
            assert!(spell.classes.contains(&class), "{} isn't on the {class} list: {:?}", spell.name, spell.classes);
            checked += 1;
        }
    }
    eprintln!("{checked} listed spells checked");
    assert!(checked >= 115, "the eight Tasha's lists: {checked}");
}
