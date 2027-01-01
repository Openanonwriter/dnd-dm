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
//! extras, spells and tokens; `DND_PLAYER_DEMO_HEIGHT` sets the window height;
//! `DND_PLAYER_DEMO_CAST=<spell id>` has Thia cast that spell again and again
//! (`DND_PLAYER_SHOT_SPELL=0.6` takes the picture that many seconds into it),
//! `DND_PLAYER_AIM=<spell id>` starts aiming one.
//! `DND_PLAYER_DEMO_SAVE=1` has a charm spell wait on Thia's save;
//! `DND_PLAYER_DEMO_FOCUS=1` hits her while she concentrates on Web.
//! `DND_PLAYER_DEMO_SPELLS=1` puts Bless and Mage Armor on her.
//! `DND_PLAYER_DEMO_STRIKES=1` gives her Sneak Attack, Divine Smite and
//! Reckless Attack, for the picks above her attacks.
//! `DND_PLAYER_DEMO_FEATURES=1` gives her fighter and monk levels and a
//! Bardic Inspiration die from Borin, for the Use buttons.
//! `DND_PLAYER_DEMO_OPPORTUNITY=1` has goblin 1 leave her reach: an
//! opportunity attack is offered.
//! `DND_PLAYER_DEMO_HIT=1` gives her rogue levels and has goblin 1 hit
//! her: Uncanny Dodge is offered.
//! `DND_PLAYER_DEMO_ITEMS=1` fills her pack: potions, a healer's kit, a wand
//! with charges spent and owed at dawn, a longbow and arrows.
//! `DND_PLAYER_DEMO_MAGIC=1` gives her magic items with powers and flames;
//! `DND_PLAYER_DEMO_CALLED=1` gives her Conjure Animals and Polymorph, and two dire
//! wolves of hers, one with its turn (`DND_PLAYER_CALL=conjure_animals:3` opens the
//! pick of what comes); `DND_PLAYER_DEMO_METAMAGIC=1` gives her sorcerer levels with Careful, Heightened
//! and Twinned Spell (aim a spell with `DND_PLAYER_AIM` to see them).
//! `DND_PLAYER_DEMO_SIDEKICK=1` has a sidekick of a made-up class along, on its
//! turn (`=down`: at 0 hit points).
//! `DND_PLAYER_DEMO_WILDSHAPE=1` makes her a 4th-level druid in the shape of a wolf.
//! `DND_PLAYER_DEMO_GRAPPLE=1` puts her prone, grappled by goblin 1 beside her
//! (pick it with `DND_PLAYER_TARGET=goblin_1` to see Grapple and Shove).
//! `DND_PLAYER_DEMO_UNSEEN=1` has her hidden from goblin 1 and surprised, and
//! goblin 2 invisible (gone from her map and list).
//! `DND_PLAYER_DEMO_COMPONENTS=1` gives her only Identify and Chromatic Orb, and a
//! pearl worth 100 gp (no diamond).
//! `DND_PLAYER_DEMO_LEGACY=fighter` makes her a tiefling fighter whose traits cast
//! spells with no slot (any other value: still a wizard).
//! `DND_PLAYER_DEMO_LIKE=1` gives her a made-up feat whose Iron Breath works
//! like Second Wind (a d6 plus her wizard level), with its own Use button.
//! `DND_PLAYER_DEMO_EFFECT=1` gives her a made-up feature that acts like a
//! spell: a Wisdom save or frightened, in a 30-foot sphere.
//! `DND_PLAYER_DEMO_TRIGGER=1` gives her made-up features that go off on their
//! own: extra thunder on a hit, and a d4 of healing at the start of her turn,
//! ready to use.
//! `DND_PLAYER_DEMO_AREA=1` asks her for her Moonbeam's damage: goblin 1 started
//! its turn in it.
//! `DND_PLAYER_DEMO_MODELS=<folder>` stands Thia and the goblins on the map
//! as painted models: `models/thia.stl` and a book's `creatures/goblin.toml`
//! with its model, there.

#[path = "shared/cellar.rs"]
mod cellar;
use cellar::{world, DEVICE};
use std::sync::{Arc, RwLock};

fn main() -> eframe::Result {
    let mut w = world();
    w.effects.clear(); // the history it comes with has been seen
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
        for (id, s) in &pack.spells {
            let source = pack.source_of(dnd_core::Kind::Spell, id).cloned();
            w.library.insert(dnd_core::Entry::Spell(s.clone()), source);
        }
        // and its tokens, for the creatures on the map
        w.library.tokens.extend(pack.tokens.clone());
    }
    if let Some(dir) = std::env::var_os("DND_PLAYER_DEMO_MODELS").map(std::path::PathBuf::from) {
        let pack = dnd_core::Library::load_packs(std::slice::from_ref(&dir));
        for (id, c) in &pack.creatures {
            let source = pack.source_of(dnd_core::Kind::Creature, id).cloned();
            w.library.insert(dnd_core::Entry::Creature(c.clone()), source);
        }
        w.portraits_dir = Some(dir.join("portraits"));
        w.campaign.character_mut("thia").unwrap().model = dnd_core::model::Model3d { file: "thia.stl".into(), ..Default::default() };
        // their pictures, as the DM app makes them
        for (stl, m) in w.models_on_map() {
            let painted = dnd_core::paint::Painted::open(&stl).expect("a model");
            let img = dnd_mapview::model3d::facings(&painted, m.tip, m.turn, 256);
            let bytes: Vec<u8> = img.pixels.iter().flat_map(|p| p.to_srgba_unmultiplied()).collect();
            image::RgbaImage::from_raw(img.size[0] as u32, img.size[1] as u32, bytes).unwrap().save(dnd_core::paint::facings_for(&stl)).unwrap();
        }
    }
    // `DND_PLAYER_DEMO_SIDEKICK=1`: a commoner who came along
    if let Ok(what) = std::env::var("DND_PLAYER_DEMO_SIDEKICK") {
        let class = r#"
            max_cr = "1/2"
            [[classes]]
            id = "torchbearer"
            name = "Torchbearer"
            proficiency = [2, 2, 2, 2, 3, 3, 3, 3]
            features = [
                { level = 1, name = "Quick Hands", text = "Help as a bonus action.", does = "quick_help" },
                { level = 1, name = "Rally", text = "A made-up second breath.", does = "second_wind", dice = "1d6", uses = 1 },
            ]
            casting = { cantrips = [2, 2, 2, 2, 2, 2, 2, 2], spells = [2, 2, 2, 2, 2, 2, 2, 2], slots = ["2", "2", "2", "3", "3/1", "3/1", "3/1", "3/1"], roles = [{ id = "hedge", name = "Hedge mage", lists = ["wizard"], ability = "int" }] }
        "#;
        w.library.sidekicks = dnd_core::sidekicks::SidekickRules::parse(class).unwrap();
        let id = w.new_sidekick("commoner", "Wren", "torchbearer", "thia", true).unwrap();
        for (key, picks) in [("role", vec!["hedge"]), ("cantrips", vec!["fire_bolt", "light"]), ("spells", vec!["burning_hands", "magic_missile"])] {
            w.pick_sidekick(id, key, picks.into_iter().map(String::from).collect()).unwrap();
        }
        let _ = w.roll_sidekick_hp(id);
        w.hand_sidekick(id, "thia", false).unwrap();
        let cid = w.sidekick_there(id).unwrap();
        w.deal_damage(&cid, if what == "down" { 99 } else { 3 }, "cold");
        w.touch();
        for _ in 0..12 {
            if w.campaign.encounter.current().is_some_and(|c| c.id == cid) {
                break;
            }
            w.next_turn();
        }
    }
    // `DND_PLAYER_DEMO_COMPONENTS=1`: costly components on her spell cards
    if std::env::var_os("DND_PLAYER_DEMO_COMPONENTS").is_some() {
        let t = w.campaign.character_mut("thia").unwrap();
        // only these two, so their cards are in the picture
        t.spells.known = vec!["identify".into(), "arcane_lock".into()];
        t.spells.prepared = t.spells.known.clone();
        t.inventory.push(dnd_core::model::InventoryItem { item: "Pearl (100 gp)".into(), name: "Pearl (100 gp)".into(), qty: 1, custom: true, ..Default::default() });
    }
    // `DND_PLAYER_DEMO_LEGACY`: a trait's spell, with its No slot button
    if let Ok(what) = std::env::var("DND_PLAYER_DEMO_LEGACY") {
        let t = w.campaign.character_mut("thia").unwrap();
        t.species = "tiefling".into();
        if what == "fighter" {
            t.classes[0].class = "fighter".into();
            t.classes[0].subclass = Default::default();
            t.spells = Default::default();
        } else {
            t.spells.known = vec!["shield".into()];
        }
    }
    // `DND_PLAYER_DEMO_LIKE=1`: a homebrew feature that works like a built-in one
    if std::env::var_os("DND_PLAYER_DEMO_LIKE").is_some() {
        use dnd_core::model::{Entry, Feat, Feature, LikeWith};
        let breath = Feature { name: "Iron Breath".into(), description: "A made-up breath that steadies you.".into(), uses: "1".into(), recharge: "short_rest".into(), action: "bonus_action".into(), works_like: "Second Wind".into(), works_like_with: Some(LikeWith { class: "wizard".into(), dice: "1d6".into(), ..Default::default() }), ..Default::default() };
        w.library.insert(Entry::Feat(Feat { id: "made_up_gift".into(), name: "Made-up Gift".into(), features: vec![breath], ..Default::default() }), None);
        let t = w.campaign.character_mut("thia").unwrap();
        t.feats.push("made_up_gift".into());
        t.hp.current = (t.hp.current - 4).max(1);
    }
    // `DND_PLAYER_DEMO_EFFECT=1`: a homebrew feature that acts like a spell
    if std::env::var_os("DND_PLAYER_DEMO_EFFECT").is_some() {
        use dnd_core::model::{Area, Entry, Feat, Feature, FeatureEffect};
        let effect = FeatureEffect { area: Some(Area { shape: "sphere".into(), size: 30, width: None }), save: "wis".into(), dc: "8 + pb + int_mod".into(), condition: "frightened".into(), duration: "1 minute".into(), repeat_save: true, ..Default::default() };
        let glare = Feature { name: "Made-up Glare".into(), description: "A made-up glare that unsettles those around you.".into(), uses: "1".into(), recharge: "short_rest".into(), action: "action".into(), effect: Some(Box::new(effect)), ..Default::default() };
        w.library.insert(Entry::Feat(Feat { id: "made_up_glare".into(), name: "Made-up Gaze".into(), features: vec![glare], ..Default::default() }), None);
        w.campaign.character_mut("thia").unwrap().feats.push("made_up_glare".into());
    }
    // `DND_PLAYER_DEMO_TRIGGER=1`: homebrew features that go off on their own
    if std::env::var_os("DND_PLAYER_DEMO_TRIGGER").is_some() {
        use dnd_core::model::{Entry, Feat, Feature, FeatureEffect};
        let thunder = Feature { name: "Made-up Thunder".into(), action: "passive".into(), effect: Some(Box::new(FeatureEffect { when: "on_hit".into(), weapon: "melee".into(), once_per_turn: true, damage: "1d6".into(), damage_type: "thunder".into(), ..Default::default() })), ..Default::default() };
        let rally = Feature { name: "Made-up Rally".into(), description: "A made-up second wind at the start of your turn.".into(), action: "free".into(), effect: Some(Box::new(FeatureEffect { when: "turn_start".into(), targets: "self".into(), heal: "1d4".into(), ..Default::default() })), ..Default::default() };
        w.library.insert(Entry::Feat(Feat { id: "made_up_knack".into(), name: "Made-up Knack".into(), features: vec![thunder, rally], ..Default::default() }), None);
        let t = w.campaign.character_mut("thia").unwrap();
        t.feats.push("made_up_knack".into());
        t.ready.push("Made-up Rally".into());
        t.hp.current = (t.hp.current - 4).max(1);
    }
    // `DND_PLAYER_DEMO_LEVEL=<level>`: the DM has locked Thia at that level and gives her the next
    if let Some(l) = std::env::var("DND_PLAYER_DEMO_LEVEL").ok().and_then(|l| l.parse().ok()) {
        w.campaign.character_mut("thia").unwrap().classes[0].level = l;
        w.set_game_live(true);
        let _ = w.offer_level("thia", true);
    }
    // `DND_PLAYER_DEMO_DOWN=1`: Thia is at 0 hit points, and the DM hides death saves
    // DND_PLAYER_DEMO_DICE=manual: the player rolls their own dice, and the DM allows it
    let own_dice = std::env::var("DND_PLAYER_DEMO_DICE").ok();
    if own_dice.is_some() {
        w.campaign.settings.players_roll_own_dice = true;
    }
    if std::env::var("DND_PLAYER_DEMO_DOWN").is_ok() {
        w.campaign.settings.hide_death_saves = true;
        w.campaign.character_mut("thia").unwrap().hp.current = 0;
        w.sync_combatant_from_pc("thia");
        let _ = w.death_save("thia");
    }
    // `DND_PLAYER_DEMO_LETTER=scene|offer`: what the DM sent Thia's player alone
    if let Ok(what) = std::env::var("DND_PLAYER_DEMO_LETTER") {
        let c = w.campaign.character_mut("thia").unwrap();
        c.hp.current = 0;
        if what == "offer" {
            c.death_saves.failures = 3;
            let offer = dnd_core::scenes::SecondChance { text: "The river is cold and very quiet. A ferryman holds out a hand.\n\n\"Not yet,\" he says. \"But nothing crosses back for free.\"".into(), price: "You no longer cast a reflection, and the ferryman knows your name.".into(), secret: false, hp: 1 };
            let _ = w.offer_second_chance("thia", offer);
        } else {
            w.campaign.settings.death_scenes_ask = false;
            let text = "The shouting fades. You smell bread, and rain on warm stone.\n\nSomeone who should not be here is calling you in for supper.";
            w.campaign.settings.death_scenes = dnd_core::scenes::Moment::ALL.iter().map(|m| (m.key().to_string(), text.to_string())).collect();
            let _ = w.death_save("thia");
        }
    }
    // `DND_PLAYER_DEMO_NOTES=1`: the DM shared an innkeeper and an inn, and
    // Thia has notes of her own. `=new`: she hasn't been told of them yet
    let notes = std::env::var("DND_PLAYER_DEMO_NOTES").ok();
    if notes.is_some() {
        w.campaign.date = Some(dnd_core::setting::Calendar::default().first_day(12));
        for (kind, name, text) in [("npc", "Marta Quill", "Keeps [[The Salt Lantern]]. Laughs easily, and never about the cellar."), ("location", "The Salt Lantern", "A harbour inn with a green door. Its cellar was bricked up in [[4 January 12]].")] {
            let id = w.campaign.new_file(kind, name);
            let f = w.campaign.files.iter_mut().find(|f| f.id == id).unwrap();
            f.description = text.into();
            f.knows = dnd_core::campaign_files::Knows::Truth;
            w.share_file(&id, None, false).expect("shared");
        }
        let given = w.journal_info("thia").given;
        let c = w.campaign.character_mut("thia").unwrap();
        c.notes = "Ask [[Marta Quill]] who bricked up the cellar.\nOwe Borin 5 gp.".into();
        c.journal.write_on(&given[0], "She went pale when Borin said \"goblins\". Knows [[Old Tam]]?");
        for (kind, name, text) in [("npc", "Old Tam", "Sells rope on the quay. Saw lights on [[2 January 12]]."), ("item", "Brass key", "Found under the third step. Fits nothing in [[The Salt Lantern]] so far."), ("note", "The cellar job", "[[Marta Quill]] pays 50 gp when the noises stop. Ask [[The Harbourmaster]] for the plans.")] {
            let id = c.journal.add_entry(kind, name);
            c.journal.entries.iter_mut().find(|e| e.id == id).unwrap().text = text.into();
        }
        let day = dnd_core::setting::Calendar::default().first_day(12);
        let id = c.journal.add_event(day, "We met at the inn");
        c.journal.events.iter_mut().find(|e| e.id == id).unwrap().text = "[[Marta Quill]] bought the first round.".into();
    }
    // `DND_PLAYER_DEMO_ASK=save:dex`: the DM asks Thia for that roll
    if let Ok(roll) = std::env::var("DND_PLAYER_DEMO_ASK") {
        w.ask_for_roll(&["thia".into()], &dnd_core::asks::Asking { roll, dc: Some(14), show_dc: true, mode: dnd_core::play::RollMode::Advantage, reason: "The floor gives way under you.".into() });
    }
    // `DND_PLAYER_DEMO_SAVE=1`: a goblin's charm waits on Thia's Wisdom save
    if std::env::var_os("DND_PLAYER_DEMO_SAVE").is_some() {
        if let Some(cid) = w.pc_combatant("thia") {
            let call = dnd_core::odds::Call { roll: "save:wis", known: true, magic: true, text: "The target is charmed by you.", ..Default::default() };
            let effect = dnd_core::asks::AskEffect { combatant: cid, source: "Charm Person".into(), kind: "save".into(), ..Default::default() };
            w.ask_for("thia", "save:wis", Some(13), &call, effect);
        }
    }
    // `DND_PLAYER_DEMO_STRIKES=1`: Thia picks up a few levels of rogue,
    // paladin and barbarian, so every pick that rides on an attack shows
    if std::env::var_os("DND_PLAYER_DEMO_STRIKES").is_some() {
        let c = w.campaign.character_mut("thia").unwrap();
        for (class, level) in [("rogue", 3), ("paladin", 2), ("barbarian", 2)] {
            c.classes.push(dnd_core::model::ClassLevel { class: class.into(), level, ..Default::default() });
        }
    }
    // `DND_PLAYER_DEMO_SPELLS=1`: Borin holds Bless on Thia, and she wears
    // her own Mage Armor
    if std::env::var_os("DND_PLAYER_DEMO_SPELLS").is_some() {
        if let (Some(cid), Some(by)) = (w.pc_combatant("thia"), w.pc_combatant("borin")) {
            for (id, caster, pc, name) in [("bless", by.clone(), "borin", "Borin"), ("mage_armor", cid.clone(), "thia", "Thia")] {
                let spell = w.library.spells.get(id).cloned().unwrap();
                let mut hold = dnd_core::spell_effects::hold_of(&spell, 1, 13).unwrap();
                (hold.by, hold.by_pc, hold.by_name) = (caster, pc.into(), name.into());
                w.put_effect(&cid, hold);
            }
            w.campaign.character_mut("borin").unwrap().conditions.push("concentrating".into());
            w.campaign.encounter.find_mut(&by).unwrap().concentrating_on = "Bless".into();
        }
    }
    // `DND_PLAYER_DEMO_FEATURES=1`: Second Wind, Action Surge, Ki
    if std::env::var_os("DND_PLAYER_DEMO_FEATURES").is_some() {
        let c = w.campaign.character_mut("thia").unwrap();
        for (class, level) in [("fighter", 2), ("monk", 5)] {
            c.classes.push(dnd_core::model::ClassLevel { class: class.into(), level, ..Default::default() });
        }
        c.inspired = Some(dnd_core::model::Inspired { die: "d8".into(), from: "Borin".into() });
        c.uses.insert("Ki".into(), 1);
    }
    // `DND_PLAYER_DEMO_HIT=1`: a goblin's scimitar hits Thia, a rogue
    if std::env::var_os("DND_PLAYER_DEMO_HIT").is_some() {
        w.campaign.character_mut("thia").unwrap().classes.push(dnd_core::model::ClassLevel { class: "rogue".into(), level: 5, ..Default::default() });
        if let Some(cid) = w.pc_combatant("thia") {
            w.deal_damage(&cid, 6, "slashing");
            if let Some(c) = w.campaign.encounter.find_mut(&cid) {
                c.last_hit = Some(dnd_core::passives::Hit { by: "Goblin 1".into(), damage: 6, ranged: false, ..Default::default() });
            }
        }
    }
    // `DND_PLAYER_DEMO_ITEMS=1`: a pack of things to use
    if std::env::var_os("DND_PLAYER_DEMO_ITEMS").is_some() {
        if let Some(c) = w.campaign.character_mut("thia") {
            let it = |id: &str, qty: u32| dnd_core::model::InventoryItem { item: id.into(), qty, ..Default::default() };
            c.inventory.retain(|i| !matches!(i.item.as_str(), "potion_of_healing" | "healers_kit"));
            c.inventory.insert(0, dnd_core::model::InventoryItem { spent: 4, dawn: true, ..it("wand_of_magic_missiles", 1) });
            c.inventory.insert(1, dnd_core::model::InventoryItem { spent: 7, ..it("arrows_20", 2) });
            c.inventory.insert(2, dnd_core::model::InventoryItem { spent: 3, ..it("healers_kit", 1) });
            c.inventory.insert(3, it("potion_of_healing", 2));
            c.inventory.insert(4, dnd_core::model::InventoryItem { equipped: true, ..it("longbow", 1) });
            c.inventory.insert(5, it("potion_of_heroism", 1));
            c.ammo_spent.insert("arrows_20".into(), 7);
        }
    }
    // `DND_PLAYER_DEMO_MAGIC=1`: magic items with powers, charges and flames
    if std::env::var_os("DND_PLAYER_DEMO_MAGIC").is_some() {
        if let Some(c) = w.campaign.character_mut("thia") {
            let it = |id: &str| dnd_core::model::InventoryItem { item: id.into(), qty: 1, equipped: true, attuned: true, ..Default::default() };
            c.inventory.insert(0, it("horn_of_blasting"));
            c.inventory.insert(1, it("circlet_of_blasting"));
            c.inventory.insert(2, dnd_core::model::InventoryItem { base: "longsword".into(), lit: true, ..it("flame_tongue") });
            c.inventory.insert(3, it("staff_of_striking"));
        }
    }
    // `DND_PLAYER_DEMO_CALLED=1`: two dire wolves she called
    if std::env::var_os("DND_PLAYER_DEMO_CALLED").is_some() {
        for id in ["conjure_animals", "polymorph"] {
            if let Some(s) = w.library.spells.get_mut(id) {
                s.classes = vec!["wizard".into()];
            }
        }
        if let Some(c) = w.campaign.character_mut("thia") {
            c.classes[0].level = 9;
            c.spells.known.extend(["conjure_animals".to_string(), "polymorph".into()]);
            c.spells.prepared.extend(["conjure_animals".to_string(), "polymorph".into()]);
        }
        w.touch();
        let view = w.call_view("thia", "conjure_animals", 3);
        let offer = view.and_then(|v| v.offers.iter().position(|o| o.count == "2")).unwrap_or(0);
        let call = dnd_core::calling::CallPick { offer, creatures: vec!["dire_wolf".into()], at: None };
        let r = w.pc_cast_with("thia", "conjure_animals", 3, &[], None, dnd_core::play::RollMode::Normal, &dnd_core::class_options::CastOpts { call: Some(call), ..Default::default() });
        if let Err(e) = r {
            eprintln!("{e}");
        }
        w.campaign.asks.clear();
        if let Some(i) = w.campaign.encounter.combatants.iter().position(|c| c.summoned.is_some()) {
            w.campaign.encounter.turn = i;
        }
    }
    // `DND_PLAYER_DEMO_METAMAGIC=1`: three sorcerer levels and their Metamagic
    if std::env::var_os("DND_PLAYER_DEMO_METAMAGIC").is_some() {
        if let Some(c) = w.campaign.character_mut("thia") {
            c.classes.push(dnd_core::model::ClassLevel { class: "sorcerer".into(), subclass: Some("draconic_bloodline".into()), level: 3, ..Default::default() });
            c.choices.insert("Metamagic".into(), vec!["meta_careful".into(), "meta_heightened".into(), "meta_twinned".into()]);
        }
    }
    // `DND_PLAYER_DEMO_GRAPPLE=1`: prone, and goblin 1 holds her
    if std::env::var_os("DND_PLAYER_DEMO_UNSEEN").is_some() {
        if let Some(cid) = w.pc_combatant("thia") {
            if let Some(c) = w.campaign.encounter.find_mut(&cid) {
                c.hidden_from = vec!["goblin_1".into()];
                c.surprised = true;
            }
        }
        if let Some(g) = w.campaign.encounter.find_mut("goblin_2") {
            g.conditions.push("invisible".into());
        }
    }
    if std::env::var_os("DND_PLAYER_DEMO_GRAPPLE").is_some() {
        if let (Some(cid), Some(gi)) = (w.pc_combatant("thia"), w.campaign.encounter.combatants.iter().position(|c| c.id == "goblin_1")) {
            let at = w.campaign.encounter.find(&cid).and_then(|c| c.pos).unwrap();
            w.campaign.encounter.combatants[gi].pos = Some(dnd_core::grid::Pos::new(at.x + 1, at.y));
            if let Some(ch) = w.campaign.character_mut("thia") {
                ch.conditions.extend(["prone".to_string(), "grappled".to_string()]);
            }
            w.sync_combatant_from_pc("thia");
            if let Some(c) = w.campaign.encounter.find_mut(&cid) {
                c.grappled_by = "goblin_1".into();
            }
        }
    }
    // `DND_PLAYER_DEMO_AREA=1`: her Moonbeam caught goblin 1
    if std::env::var_os("DND_PLAYER_DEMO_AREA").is_some() {
        let effect = dnd_core::asks::AskEffect { combatant: "goblin_1".into(), source: "Moonbeam".into(), kind: "area".into(), damage_type: "radiant".into(), apply: true, magical: true, save: "con".into(), dc: 13, half: true, dice: "2d10".into(), ..Default::default() };
        let id = w.campaign.asks.iter().map(|a| a.id).max().unwrap_or(0) + 1;
        w.campaign.asks.push(dnd_core::asks::RollAsk { id, character: "thia".into(), roll: "damage:2d10".into(), label: "Moonbeam damage".into(), reason: "Goblin 1 starts its turn in Moonbeam: roll the damage".into(), effect: Some(effect), ..Default::default() });
    }
    // `DND_PLAYER_DEMO_WILDSHAPE=1`: a druid, and a wolf for now
    if std::env::var_os("DND_PLAYER_DEMO_WILDSHAPE").is_some() {
        if let Some(c) = w.campaign.character_mut("thia") {
            c.classes = vec![dnd_core::model::ClassLevel { class: "druid".into(), level: 4, ..Default::default() }];
        }
        let active = w.campaign.encounter.active;
        w.campaign.encounter.active = false;
        if let Err(e) = w.use_feature("thia", "Wild Shape", "", 0, "wolf") {
            eprintln!("demo wild shape: {e}");
        }
        w.campaign.encounter.active = active;
    }
    // `DND_PLAYER_DEMO_OPPORTUNITY=1`: goblin 1 runs from beside Thia
    if std::env::var_os("DND_PLAYER_DEMO_OPPORTUNITY").is_some() {
        if let (Some(cid), Some(gi)) = (w.pc_combatant("thia"), w.campaign.encounter.combatants.iter().position(|c| c.id == "goblin_1")) {
            let at = w.campaign.encounter.find(&cid).and_then(|c| c.pos).unwrap();
            w.campaign.encounter.combatants[gi].pos = Some(dnd_core::grid::Pos::new(at.x + 1, at.y));
            w.campaign.encounter.turn = gi;
            let away = dnd_core::grid::Pos::new(at.x + 4, at.y);
            if let Err(e) = w.move_token("goblin_1", away, false, 0) {
                eprintln!("demo opportunity: {e}");
            }
        }
    }
    // `DND_PLAYER_DEMO_FOCUS=1`: a goblin hits Thia while she holds Web
    if std::env::var_os("DND_PLAYER_DEMO_FOCUS").is_some() {
        if let Some(cid) = w.pc_combatant("thia") {
            let c = w.campaign.encounter.find_mut(&cid).unwrap();
            c.concentrating_on = "Web".into();
            c.conditions.push("concentrating".into());
            w.deal_damage(&cid, 6, "slashing");
        }
    }
    // `DND_PLAYER_DEMO_MESSAGES=1`: Thia's player and the DM have written,
    // and Borin whispered; `=whisper`: Thia whispers, and is asked to roll
    if let Ok(what) = std::env::var("DND_PLAYER_DEMO_MESSAGES") {
        use dnd_core::messages::WhisperTo;
        w.send_message("thia", false, "Can Thia read the runes on the door while the others keep watch?").unwrap();
        w.send_message("thia", true, "She can. Roll Arcana when you get there; the runes are older than the mill.").unwrap();
        for (to, text, die) in [(WhisperTo::Npc { name: "the innkeeper".into() }, "How much for the back room?", 9), (WhisperTo::Characters { ids: vec!["thia".into()] }, "I don't trust the innkeeper. Keep your hand on your dagger.", 15)] {
            let ask = w.whisper("borin", to, text).unwrap();
            w.with_dice(&[die], |w| w.answer_ask("borin", ask)).unwrap().unwrap();
        }
        w.send_message("thia", true, "The innkeeper smiles a little too long at Borin.").unwrap();
        if what == "whisper" {
            w.read_messages("thia", false);
            w.whisper("thia", WhisperTo::Characters { ids: vec!["borin".into()] }, "Agreed. Let's leave before dawn.").unwrap();
        }
    }
    let files_seen = match notes.as_deref() {
        Some("1") => w.journal_info("thia").given.iter().map(|g| (format!("thia/{}", g.id), g.seq)).collect(),
        _ => Default::default(),
    };
    let world = Arc::new(RwLock::new(w));
    let server = dnd_server::start_local(world.clone(), 0).expect("server");
    // `DND_PLAYER_DEMO_CAST=<spell id>`: Thia casts it at the goblins, over and over
    if let Ok(spell) = std::env::var("DND_PLAYER_DEMO_CAST") {
        let world = world.clone();
        let mut wait = 1;
        std::thread::spawn(move || loop {
            std::thread::sleep(std::time::Duration::from_secs(wait));
            wait = 3;
            let mut w = world.write().unwrap();
            let aim = w.campaign.encounter.find("goblin_1").and_then(|c| c.pos).map(|p| dnd_core::spellfx::Aim { x: p.x, y: p.y, angle: 0.0, way: 0 });
            let area = w.library.spells.get(&spell).is_some_and(|s| dnd_core::spellfx::area_of(s).is_some());
            if !w.campaign.map.lasting.is_empty() || !w.concentrating().is_empty() {
                continue; // it stays: once is enough
            }
            if w.library.spells.get(&spell).is_some_and(|s| s.concentration) {
                w.campaign.character_mut("thia").unwrap().conditions.push("concentrating".into());
                w.sync_combatant_from_pc("thia");
            }
            // a touch or a cure is for herself
            let who = if w.library.spells.get(&spell).is_some_and(|s| !s.heal.is_empty()) { "thia" } else { "goblin_1" };
            let at = if area { Vec::new() } else { vec![who.to_string()] };
            if let Err(e) = w.creature_cast("thia", &spell, 9, &at, aim.as_ref(), Default::default(), 15, 7) {
                eprintln!("{e}");
            }
        });
    }
    let data_dir = std::env::temp_dir().join(format!("dnd-player-demo-{}", std::process::id()));
    let store = dnd_player::store::Store::new(data_dir.clone());
    store.save_config(&dnd_player::store::Config {
        server_url: format!("http://127.0.0.1:{}", server.addr.port()),
        player_name: "Demo player".into(),
        device_id: DEVICE.into(),
        character_id: "thia".into(),
        dice_source: match own_dice.as_deref() {
            Some(_) => dnd_player::owndice::Source::Manual,
            None => Default::default(),
        },
        files_seen,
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
