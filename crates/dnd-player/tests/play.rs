//! A whole evening in small: a player builds a wizard with spells, casts at
//! a goblin, rolls where the table sees it, learns, rests and ends a turn,
//! all through the real server with the real content pack.

use dnd_core::model::*;
use dnd_core::play::{ActionResult, RollMode};
use dnd_core::World;
use dnd_player::client::{Client, Cmd, Evt};
use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

fn wait_for<T>(c: &Client, what: &str, mut f: impl FnMut(Evt) -> Option<T>) -> T {
    let end = Instant::now() + Duration::from_secs(10);
    while Instant::now() < end {
        if let Ok(e) = c.rx.recv_timeout(Duration::from_millis(200)) {
            if let Some(v) = f(e) {
                return v;
            }
        }
    }
    panic!("timed out waiting for {what}");
}

fn action(c: &Client) -> Result<ActionResult, String> {
    wait_for(c, "action result", |e| match e {
        Evt::Action(r) => Some(r),
        _ => None,
    })
}

#[test]
fn a_wizard_plays_a_session() {
    let content = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../content"));
    let mut w = World::new(vec![content]);
    // the session below acts whoever's turn it is (dnd-core's tests/srd_spells.rs covers the counting)
    w.campaign.settings.count_actions = false;
    assert!(w.library.spells.len() > 60, "spell list loaded: {}", w.library.spells.len());
    w.rng = dnd_core::Rng::seeded(11);
    let world = Arc::new(RwLock::new(w));
    let server = dnd_server::start_local(world.clone(), 0).unwrap();
    let url = format!("http://127.0.0.1:{}", server.addr.port());

    let mira = Client::spawn(egui::Context::default());
    mira.tx.send(Cmd::Connect { url, code: String::new(), device_id: "device-mira-0001".into(), name: "Mira".into() }).unwrap();
    let options = wait_for(&mira, "builder options", |e| match e {
        Evt::Builder(o) => Some(*o),
        _ => None,
    });
    assert!(options.spells.iter().any(|s| s.id == "mage_armor"), "the builder is sent the spells");

    // ---- build: three cantrips, six spells in the book, some prepared
    let mut c = Character::new("", "Mira");
    c.species = "elf".into();
    c.classes = vec![ClassLevel { class: "wizard".into(), level: 1, ..Default::default() }];
    c.ability_method = "standard_array".into();
    for (k, v) in [("int", 15), ("dex", 14), ("con", 13), ("wis", 12), ("cha", 10), ("str", 8)] {
        c.base_abilities.set(k, v);
    }
    let book = ["magic_missile", "shield", "mage_armor", "sleep", "burning_hands", "detect_magic"];
    c.spells.known = ["fire_bolt", "light", "mage_hand"].iter().chain(book.iter()).map(|s| s.to_string()).collect();
    c.spells.prepared = vec!["magic_missile".into(), "shield".into(), "sleep".into(), "cure_wounds".into()];
    let mut greedy = c.clone();
    greedy.spells.known.push("fireball".into());
    mira.tx.send(Cmd::Create { character: Box::new(greedy), gear: vec![], weapons: vec![], add: false, replace: None }).unwrap();
    let refused = wait_for(&mira, "refusal", |e| match e {
        Evt::CreateFailed(why) => Some(why),
        _ => None,
    });
    assert!(refused.contains("Fireball"), "a level 1 wizard cannot take fireball: {refused}");
    mira.tx.send(Cmd::Create { character: Box::new(c), gear: vec![], weapons: vec![], add: false, replace: None }).unwrap();
    let id = wait_for(&mira, "created", |e| match e {
        Evt::Created(seat) => seat.character,
        _ => None,
    });
    {
        let w = world.read().unwrap();
        let ch = w.campaign.character(&id).unwrap();
        assert_eq!(ch.spells.known.len(), 9);
        assert_eq!(ch.spells.prepared, vec!["magic_missile".to_string(), "shield".into(), "sleep".into()], "cure wounds is no wizard spell");
    }

    // ---- a goblin walks in
    {
        let mut w = world.write().unwrap();
        let pc = w.combatant_from_character(&id).unwrap();
        w.campaign.encounter.combatants.push(pc);
        let mut g = w.combatant_from_creature("goblin", None).unwrap();
        g.visible = true;
        w.campaign.encounter.combatants.push(g);
        w.touch();
    }
    mira.tx.send(Cmd::LoadCharacter(id.clone())).unwrap();

    mira.tx.send(Cmd::Cast { spell: "fireball".into(), slot: 3, targets: vec!["goblin".into()], mode: RollMode::Normal, aim: None, item: String::new(), opts: Default::default() }).unwrap();
    assert!(action(&mira).is_err(), "not a spell she knows");
    mira.tx.send(Cmd::Cast { spell: "burning_hands".into(), slot: 1, targets: vec!["goblin".into()], mode: RollMode::Normal, aim: None, item: String::new(), opts: Default::default() }).unwrap();
    assert!(action(&mira).unwrap_err().contains("not prepared"));

    mira.tx.send(Cmd::Cast { spell: "magic_missile".into(), slot: 1, targets: vec!["goblin".into()], mode: RollMode::Normal, aim: None, item: String::new(), opts: Default::default() }).unwrap();
    let r = action(&mira).unwrap();
    assert!(r.text.contains("Magic Missile") && r.damage >= 6, "{r:?}");
    {
        let w = world.read().unwrap();
        assert_eq!(w.campaign.encounter.find("goblin").unwrap().hp, (7 - r.damage).max(0));
        assert_eq!(w.campaign.character(&id).unwrap().spells.slots_used[0], 1);
        let said = w.campaign.table.last().unwrap();
        assert_eq!(said.who, "Mira");
        assert!(said.text.contains("Goblin"));
    }
    // cantrips cost nothing and are rolled against armor class
    mira.tx.send(Cmd::Cast { spell: "fire_bolt".into(), slot: 0, targets: vec!["goblin".into()], mode: RollMode::Advantage, aim: None, item: String::new(), opts: Default::default() }).unwrap();
    assert!(action(&mira).unwrap().text.contains("spell attack"));

    // ---- a roll the whole table sees
    mira.tx.send(Cmd::Roll { formula: "1d20 + 5".into(), label: "Arcana".into(), mode: RollMode::Normal, key: String::new() }).unwrap();
    let r = action(&mira).unwrap();
    assert!((6..=25).contains(&r.total), "{r:?}");
    let table = wait_for(&mira, "table", |e| match e {
        Evt::Table(t) if t.iter().any(|x| x.text.contains("Arcana")) => Some(t),
        _ => None,
    });
    assert!(table.iter().any(|x| x.kind == "spell"));

    // ---- the patch a phone sends never changes which spells are known
    let mut patch = dnd_core::api::PlayerPatch::default();
    patch.spells = Some(SpellState { known: vec!["fireball".into()], prepared: vec!["magic_missile".into()], slots_used: vec![1], ..Default::default() });
    mira.tx.send(Cmd::Patch { id: id.clone(), patch }).unwrap();
    wait_for(&mira, "patched", |e| match e {
        Evt::Patched(c) => Some(c),
        _ => None,
    });
    assert_eq!(world.read().unwrap().campaign.character(&id).unwrap().spells.known.len(), 9);

    // ---- between games she may swap a spell; during one, only add
    let mut known = world.read().unwrap().campaign.character(&id).unwrap().spells.known.clone();
    known.retain(|k| k != "detect_magic");
    known.push("grease".into());
    mira.tx.send(Cmd::ChooseSpells(known.clone())).unwrap();
    let c = wait_for(&mira, "spells chosen", |e| match e {
        Evt::SpellsChosen(c) => Some(c),
        _ => None,
    });
    assert!(c.spells.known.contains(&"grease".to_string()) && !c.spells.known.contains(&"detect_magic".to_string()));
    world.write().unwrap().campaign.settings.game_live = true;
    known.retain(|k| k != "grease");
    mira.tx.send(Cmd::ChooseSpells(known)).unwrap();
    assert!(action(&mira).unwrap_err().contains("add"));

    // ---- rest, then a fight with turns
    mira.tx.send(Cmd::Do { action: "long_rest".into(), arg: String::new() }).unwrap();
    action(&mira).unwrap();
    assert!(world.read().unwrap().campaign.character(&id).unwrap().spells.slots_used.iter().all(|u| *u == 0));
    {
        let mut w = world.write().unwrap();
        for c in &mut w.campaign.encounter.combatants {
            c.initiative = if matches!(c.kind, CombatantKind::Pc { .. }) { 20 } else { 3 };
            c.hp = c.hp_max;
        }
        w.start_encounter();
    }
    mira.tx.send(Cmd::Do { action: "end_turn".into(), arg: String::new() }).unwrap();
    action(&mira).unwrap();
    mira.tx.send(Cmd::Do { action: "end_turn".into(), arg: String::new() }).unwrap();
    assert!(action(&mira).unwrap_err().contains("not your turn"));
    {
        let mut w = world.write().unwrap();
        assert_eq!(w.campaign.encounter.current().unwrap().id, "goblin");
        // the goblin answers: the DM's attack lands on her sheet too
        let before = w.campaign.character(&id).unwrap().hp.current;
        let mut hit = false;
        for _ in 0..12 {
            let r = w.creature_attack("goblin", 0, &id, RollMode::Advantage).unwrap();
            if r.hit == Some(true) {
                hit = true;
                break;
            }
        }
        assert!(hit);
        assert!(w.campaign.character(&id).unwrap().hp.current < before);
    }
    // ---- a spell put on the map: refused out of range with nothing spent,
    // then cast, and the app is told to play it
    let (near, far) = {
        let mut w = world.write().unwrap();
        w.campaign.map = MapState::new("Field", 60, 12);
        w.campaign.encounter.find_mut(&id).unwrap().visible = true;
        w.campaign.encounter.find_mut(&id).unwrap().pos = Some(dnd_core::grid::Pos::new(2, 5));
        w.campaign.encounter.find_mut("goblin").unwrap().pos = Some(dnd_core::grid::Pos::new(10, 5));
        let ch = w.campaign.character_mut(&id).unwrap();
        ch.hp.current = 8;
        // back up by the DM's hand, so awake again
        ch.conditions.retain(|c| c != "unconscious" && c != "prone");
        ch.spells.prepared.push("sleep".into());
        w.sync_combatant_from_pc(&id);
        w.campaign.encounter.find_mut("goblin").unwrap().hp = 7;
        w.touch();
        let at = |x| Some(dnd_core::spellfx::Aim { x, y: 5, angle: 0.0, way: 0 });
        (at(10), at(50))
    };
    let used = || world.read().unwrap().campaign.character(&id).unwrap().spells.slots_used.first().copied().unwrap_or(0);
    let before = used();
    let sleep = |aim, targets| Cmd::Cast { spell: "sleep".into(), slot: 1, targets, mode: RollMode::Normal, aim, item: String::new(), opts: Default::default() };
    mira.tx.send(sleep(far, vec![])).unwrap();
    let why = action(&mira).unwrap_err();
    assert!(why.contains("ft away"), "{why}");
    assert_eq!(used(), before);
    mira.tx.send(sleep(near, vec!["goblin".into()])).unwrap();
    action(&mira).unwrap();
    assert_eq!(used(), before + 1);
    let fx = wait_for(&mira, "the spell on the map", |e| match e {
        Evt::Map(m) => m.effects.last().cloned(),
        _ => None,
    });
    assert_eq!((fx.spell.as_str(), fx.hits.len(), fx.from.is_some()), ("sleep", 1, true));
    assert!(fx.cells.len() > 40);
    // ---- one that stays: there until she ends it, and nobody's to move
    {
        let mut w = world.write().unwrap();
        let ch = w.campaign.character_mut(&id).unwrap();
        ch.spells.prepared.push("fog_cloud".into());
        ch.spells.known.push("fog_cloud".into());
        ch.spells.slots_used.clear();
        w.campaign.encounter.end();
        w.touch();
    }
    mira.tx.send(Cmd::Cast { spell: "fog_cloud".into(), slot: 1, targets: vec![], mode: RollMode::Normal, aim: near, item: String::new(), opts: Default::default() }).unwrap();
    action(&mira).unwrap();
    let fog = wait_for(&mira, "the fog on the map", |e| match e {
        Evt::Map(m) => m.lasting.first().cloned(),
        _ => None,
    });
    assert_eq!((fog.name.as_str(), fog.look.as_str(), fog.mine, fog.moves, fog.rounds_left), ("Fog Cloud", "mist", true, false, Some(600)));
    mira.tx.send(Cmd::Do { action: "move_spell".into(), arg: format!("{},5,5", fog.id) }).unwrap();
    assert!(action(&mira).unwrap_err().contains("can't be moved"));
    mira.tx.send(Cmd::Do { action: "end_spell".into(), arg: "what".into() }).unwrap();
    assert!(action(&mira).is_err());
    mira.tx.send(Cmd::Do { action: "end_spell".into(), arg: fog.id.to_string() }).unwrap();
    action(&mira).unwrap();
    assert!(world.read().unwrap().campaign.map.lasting.is_empty());
    assert!(!world.read().unwrap().campaign.character(&id).unwrap().conditions.iter().any(|c| c == "concentrating"));
    // ---- one that isn't on the map (bless), dropped on the goblin's turn
    {
        let mut w = world.write().unwrap();
        let c = w.campaign.encounter.find_mut(&id).unwrap();
        c.concentrating_on = "Bless".into();
        c.conditions.push("concentrating".into());
        w.campaign.character_mut(&id).unwrap().conditions.push("concentrating".into());
        for c in &mut w.campaign.encounter.combatants {
            c.hp = c.hp_max;
            c.initiative = if matches!(c.kind, CombatantKind::Pc { .. }) { 3 } else { 20 };
        }
        w.start_encounter();
        w.touch();
        assert_eq!(w.campaign.encounter.current().unwrap().id, "goblin");
    }
    let held = wait_for(&mira, "what she concentrates on", |e| match e {
        Evt::Map(m) => m.concentrating.clone(),
        _ => None,
    });
    assert_eq!(held, "Bless");
    let drop_it = || Cmd::Do { action: "drop_concentration".into(), arg: String::new() };
    mira.tx.send(drop_it()).unwrap();
    action(&mira).unwrap();
    {
        let w = world.read().unwrap();
        assert!(w.concentrating().is_empty());
        assert!(!w.campaign.character(&id).unwrap().conditions.iter().any(|c| c == "concentrating"));
        assert_eq!(w.campaign.encounter.current().unwrap().id, "goblin", "still the goblin's turn");
        assert!(w.campaign.table.iter().any(|t| t.text == "Bless ends"));
    }
    mira.tx.send(drop_it()).unwrap();
    assert!(action(&mira).unwrap_err().contains("isn't concentrating"));
    mira.tx.send(Cmd::Shutdown).unwrap();
    drop(server);
}

/// A player rolling their own dice at the table (the DM allows it): each die
/// is asked for in turn and nothing happens until the last is in.
#[test]
fn a_player_rolls_their_own_dice() {
    let content = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../content"));
    let mut w = World::new(vec![content]);
    let mut c = Character::new("kas", "Kas");
    c.species = "human".into();
    c.classes = vec![ClassLevel { class: "fighter".into(), level: 1, ..Default::default() }];
    c.player = "Kas".into();
    w.campaign.characters.push(c);
    let world = Arc::new(RwLock::new(w));
    let server = dnd_server::start_local(world.clone(), 0).unwrap();
    let url = format!("http://127.0.0.1:{}", server.addr.port());
    let kas = Client::spawn(egui::Context::default());
    kas.tx.send(Cmd::Connect { url, code: String::new(), device_id: "device-kas-00001".into(), name: "Kas".into() }).unwrap();
    {
        let mut w = world.write().unwrap();
        w.campaign.settings.players_choose_character = true;
    }
    kas.tx.send(Cmd::Claim("kas".into())).unwrap();
    let seat = wait_for(&kas, "seat", |e| match e {
        Evt::Seat { seat, .. } if seat.character.is_some() => Some(seat),
        _ => None,
    });
    assert!(!seat.own_dice, "off unless the DM allows it");
    let roll = || Cmd::Roll { formula: "1d20 + 3".into(), label: "Athletics".into(), mode: RollMode::Advantage, key: String::new() };
    kas.tx.send(Cmd::Own { cmd: Box::new(roll()), dice: vec![] }).unwrap();
    assert!(action(&kas).unwrap_err().contains("your DM rolls"), "refused while the DM rolls");

    world.write().unwrap().campaign.settings.players_roll_own_dice = true;
    let ask = |dice: Vec<u32>| {
        kas.tx.send(Cmd::Own { cmd: Box::new(roll()), dice }).unwrap();
        wait_for(&kas, "an answer", |e| match e {
            Evt::DieAsk { ask, dice, .. } => Some(Err((ask, dice))),
            Evt::Action(r) => Some(Ok(r)),
            _ => None,
        })
    };
    let (first, given) = ask(vec![]).unwrap_err();
    assert_eq!((first.dice(), given.len()), ("d20".to_string(), 0), "advantage: one d20 at a time");
    let (_, given) = ask(vec![4]).unwrap_err();
    assert_eq!(given, vec![4]);
    assert!(world.read().unwrap().campaign.table.is_empty(), "nothing at the table yet");
    let r = ask(vec![4, 17]).unwrap().unwrap();
    assert_eq!(r.total, 20, "the higher die, 17, plus 3: {}", r.text);
    assert_eq!(world.read().unwrap().campaign.table.len(), 1);

    // a roll the DM asks for comes by itself, and is made with the same dice
    kas.tx.send(Cmd::LoadCharacter("kas".into())).unwrap();
    wait_for(&kas, "no asks yet", |e| matches!(e, Evt::Asks(a) if a.is_empty()).then_some(()));
    let asking = dnd_core::asks::Asking { roll: "save:dex".into(), dc: Some(5), ..Default::default() };
    world.write().unwrap().ask_for_roll(&["kas".into()], &asking);
    let ask = wait_for(&kas, "the DM's ask", |e| match e {
        Evt::Asks(a) => a.into_iter().next(),
        _ => None,
    });
    assert_eq!((ask.label.as_str(), ask.dc), ("Dexterity save", None));
    for (dice, done) in [(vec![], false), (vec![12], true)] {
        kas.tx.send(Cmd::Own { cmd: Box::new(Cmd::Asked(ask.id, None)), dice }).unwrap();
        let total = wait_for(&kas, "an answer", |e| match e {
            Evt::DieAsk { .. } => Some(None),
            Evt::Action(r) => Some(Some(r.unwrap().total)),
            _ => None,
        });
        assert_eq!(total, done.then_some(i64::from(12 + ask.bonus)));
        assert_eq!(world.read().unwrap().campaign.asks[0].passed(), done.then_some(true));
    }
}
