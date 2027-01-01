//! Magic items in play, with made-up ones: powers aimed on the map, spells
//! without charges, weapons that hit harder, and the light they shed.

use dnd_core::grid::Pos;
use dnd_core::item_magic::{powers, strikes, switch_of, understood};
use dnd_core::model::*;
use dnd_core::play::{ActionResult, AttackOpts, RollMode};
use dnd_core::spellfx::Aim;
use dnd_core::World;
use std::path::PathBuf;

fn made(id: &str, name: &str, base: &str, text: &str) -> Item {
    Item { id: id.into(), name: name.into(), kind: if base.is_empty() { "wondrous" } else { "weapon" }.into(), rarity: "rare".into(), base: base.into(), description: text.into(), ..Default::default() }
}

fn items() -> Vec<Item> {
    vec![
        made("gale_pipe", "Gale Pipe", "", "Wondrous item, rare\n\nYou can use an action to blow the pipe, which lets out a howling gust in a 30-foot cone. Each creature in the cone must make a DC 14 Constitution saving throw. On a failed save, a creature takes 4d6 cold damage and is deafened for 1 minute. On a successful save, a creature takes half as much damage and isn't deafened. The pipe can't be used again until the next dawn."),
        made("moth_brooch", "Moth Brooch", "", "Wondrous item, rare\n\nWhile wearing this brooch, you can use an action to cast the web spell (save DC 13) from it. Once used, the brooch can't be used this way again until 3 days have passed.\n\nYou can also cast the light spell from it at will."),
        made("thorn_rod", "Thorn Rod", "", "Rod, rare\n\nThis rod has 5 charges, and it regains 1d4 expended charges daily at dawn. You can use an action to expend 1 to 3 of its charges to attack one creature you can see within 60 feet of you. A thorn flies out and makes its attack roll with a +6 bonus. On a hit, for each charge you spend, the target takes 1d10 piercing damage."),
        made("veil_pin", "Veil Pin", "", "Wondrous item, rare\n\nYou can use an action to turn invisible for 1 minute. The pin can't be used again until the next dawn."),
        made("humming_bowl", "Humming Bowl", "", "Wondrous item, rare\n\nYou can use an action to strike the bowl and learn which way the nearest river lies. The bowl can't be used again until the next dawn."),
        made("emberbrand", "Emberbrand", "longsword", "Weapon (longsword), rare\n\nYou can use a bonus action to speak this sword's command word, wreathing it in flame. These flames shed bright light in a 20-foot radius and dim light for an additional 20 feet. While the sword is burning, it deals an extra 1d6 fire damage to any target it hits."),
        made("wyrmbane", "Wyrmbane", "longsword", "Weapon (longsword), rare\n\nWhen you hit a giant with this weapon, the giant takes an extra 2d6 damage of the weapon's type and must succeed on a DC 30 Strength saving throw or fall prone.\n\nWhen you roll a 20 on an attack roll made with this weapon, the target takes an extra 3d6 necrotic damage, provided that the target isn't a construct."),
        made("storm_staff", "Storm Staff", "quarterstaff", "Staff, rare\n\nThe staff has 6 charges. When you hit with a melee attack using it, you can expend up to 2 of its charges. For each charge you expend, the target takes an extra 1d8 lightning damage. The staff regains 1d6 expended charges daily at dawn.\n\nJolt. When you hit with a melee attack using the staff, you can force the target to make a DC 30 Constitution saving throw. On a failure, the target is stunned for 1 minute. This property can't be used again until the next dawn."),
        made("asp_knife", "Asp Knife", "dagger", "Weapon (dagger), rare\n\nYou can use an action to cause green venom to coat the blade. The venom remains for 1 minute or until an attack using this weapon hits a creature. That creature must succeed on a DC 30 Constitution saving throw or take 2d10 poison damage and become poisoned for 1 minute. The knife can't be used this way again until the next dawn."),
    ]
}

/// Ann, with all of them in hand, and two creatures beside her.
fn table() -> (World, String, String) {
    let mut w = World::new(vec![PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content")]);
    let mut ch = Character::new("ann", "Ann");
    ch.species = "human".into();
    ch.classes = vec![ClassLevel { class: "fighter".into(), level: 5, ..Default::default() }];
    ch.base_abilities = Abilities { str: 16, dex: 14, con: 14, int: 10, wis: 10, cha: 10 };
    ch.hp.current = 40;
    for it in items() {
        ch.inventory.push(InventoryItem { item: it.id.clone(), qty: 1, equipped: true, ..Default::default() });
        w.library.items.insert(it.id.clone(), it);
    }
    w.campaign.characters.push(ch);
    w.campaign.settings.players_apply_damage = true;
    let ann = w.combatant_from_character("ann").unwrap();
    let ann_id = ann.id.clone();
    w.campaign.encounter.combatants.push(ann);
    for (n, (id, x)) in [("ogre", 5), ("goblin", 6)].into_iter().enumerate() {
        let mut c = w.combatant_from_creature(id, None).unwrap();
        c.id = id.into();
        c.pos = Some(Pos { x: 6, y: x });
        (c.hp, c.hp_max) = (200 + n as i32, 201);
        c.visible = true;
        w.campaign.encounter.combatants.push(c);
    }
    w.campaign.encounter.combatants[0].pos = Some(Pos { x: 5, y: 5 });
    (w, ann_id, "ogre".into())
}

/// Every die the player is asked for: this on a d20, that on the others.
fn go(w: &mut World, d20: u32, other: u32, act: impl Fn(&mut World) -> Result<ActionResult, String>) -> (ActionResult, usize) {
    let mut dice = Vec::new();
    loop {
        match w.with_player_dice("ann", &dice, &act) {
            Ok(r) => return (r.unwrap(), dice.len()),
            Err(ask) => dice.push(if ask.sides == 20 { d20 } else { other }),
        }
    }
}

fn button(w: &World, item: &str, n: usize) -> dnd_core::sheet::ItemCast {
    w.sheet("ann").unwrap().inventory.into_iter().find(|i| i.item == item).unwrap().casts[n].clone()
}

fn hit(w: &mut World, item: &str, d20: u32, opts: AttackOpts, target: &str) -> (ActionResult, usize) {
    let i = w.sheet("ann").unwrap().attacks.iter().position(|a| a.item == item).unwrap();
    go(w, d20, 1, |w| w.pc_attack_with("ann", i, target, RollMode::Normal, opts))
}

#[test]
fn powers_are_read_from_the_words() {
    let (w, ..) = table();
    let lib = &w.library;
    let p = powers(lib, &lib.items["gale_pipe"]);
    assert_eq!(p.len(), 1);
    let sp = &p[0].spell;
    assert_eq!((sp.save.as_str(), p[0].dc, sp.damage.as_str(), sp.damage_type.as_str(), sp.save_half, sp.condition.as_str(), p[0].wait), ("con", 14, "4d6", "cold", true, "deafened", 1));
    assert_eq!(sp.area.as_ref().map(|a| (a.shape.as_str(), a.size)), Some(("cone", 30)));
    let p = powers(lib, &lib.items["moth_brooch"]);
    assert_eq!(p.iter().map(|p| (p.spell.id.as_str(), p.dc, p.wait)).collect::<Vec<_>>(), vec![("web", 13, 3), ("light", 0, 0)]);
    let p = powers(lib, &lib.items["thorn_rod"]);
    assert_eq!((p[0].cost, p[0].most, p[0].spell.attack, p[0].spell.range.as_str()), (1, 3, true, "60 feet"));
    assert!(powers(lib, &lib.items["humming_bowl"])[0].told, "counted, for the DM to tell");
    assert!(powers(lib, &lib.items["wyrmbane"]).is_empty());
    // what a plain rope says is nobody's power
    assert!(understood(lib, &made("cord", "Cord", "", "A creature can use an action to make a DC 15 Strength check to snap it.")).is_empty());
}

#[test]
fn weapons_say_what_they_add() {
    let (w, ..) = table();
    let get = |id: &str| strikes(&w.library.items[id]);
    let s = get("emberbrand");
    assert!(s.len() == 1 && s[0].lit && !s[0].once && s[0].dice == "1d6" && s[0].damage_type == "fire");
    assert_eq!(switch_of(&w.library.items["emberbrand"]).unwrap().light, Some((20, 40)));
    let s = get("wyrmbane");
    assert_eq!((s[0].dice.as_str(), s[0].against.clone(), s[0].save.is_some()), ("2d6", vec!["giant".to_string()], true));
    assert!(s[1].on_20 && s[1].not == ["construct"] && s[1].damage_type == "necrotic");
    let s = get("storm_staff");
    assert_eq!((s.len(), s[0].cost, s[0].most, s[0].chosen), (2, 1, 2, true));
    assert_eq!((s[1].name.as_str(), s[1].wait, s[1].chosen), ("Jolt", 1, true));
    let s = get("asp_knife");
    assert!(s.len() == 1 && s[0].once && s[0].lit && s[0].dice.is_empty());
}

#[test]
fn a_blast_is_aimed_once_a_day() {
    let (mut w, ..) = table();
    // the goblin two squares out and one across: inside a cone that points east
    w.campaign.encounter.find_mut("goblin").unwrap().pos = Some(Pos { x: 7, y: 6 });
    let b = button(&w, "gale_pipe", 0);
    assert!(b.power.is_some() && !b.used);
    let aim = Aim { x: 5, y: 5, angle: 0.0, way: 0 };
    let targets = ["ogre".to_string(), "goblin".to_string()];
    let use_it = |w: &mut World| w.pc_item_cast("ann", "gale_pipe", &b.spell, 0, &targets, Some(&aim), RollMode::Normal);
    let (r, dice) = go(&mut w, 10, 4, use_it);
    assert_eq!(dice, 1, "the player rolls the damage, and nobody's save");
    assert!(r.text.contains("uses Gale Pipe") && r.text.contains("Constitution save"), "{}", r.text);
    for (id, max) in [("ogre", 200), ("goblin", 201)] {
        let lost = max - w.campaign.encounter.find(id).unwrap().hp;
        assert!(lost == 4 || lost == 2, "{id} lost {lost}");
    }
    let b2 = button(&w, "gale_pipe", 0);
    assert!(b2.used && b2.limit.contains("dawn"));
    assert!(use_it(&mut w).unwrap_err().contains("next dawn"));
    w.rest("ann", true).unwrap();
    assert!(!button(&w, "gale_pipe", 0).used);
}

#[test]
fn spells_without_charges_and_days_to_wait() {
    let (mut w, ..) = table();
    let aim = Aim { x: 12, y: 5, angle: 0.0, way: 0 };
    let web = |w: &mut World| w.pc_item_cast("ann", "moth_brooch", "web", 0, &[], Some(&aim), RollMode::Normal);
    let (r, _) = go(&mut w, 10, 1, web);
    assert!(r.text.contains("casts Web from Moth Brooch") && r.text.contains("again in 3 days"), "{}", r.text);
    assert!(web(&mut w).is_err());
    for left in [true, true, false] {
        w.rest("ann", true).unwrap();
        assert_eq!(button(&w, "moth_brooch", 0).used, left);
    }
    // at will: as often as they like
    for _ in 0..2 {
        go(&mut w, 10, 1, |w| w.pc_item_cast("ann", "moth_brooch", "light", 0, &[], None, RollMode::Normal));
    }
}

#[test]
fn charges_make_the_thorn_bigger() {
    let (mut w, _, ogre) = table();
    let id = button(&w, "thorn_rod", 0).spell;
    let shoot = |n: u32| {
        let (id, ogre) = (id.clone(), ogre.clone());
        move |w: &mut World| w.pc_item_cast("ann", "thorn_rod", &id, n, std::slice::from_ref(&ogre), None, RollMode::Normal)
    };
    let (r, dice) = go(&mut w, 15, 4, shoot(3));
    assert_eq!(dice, 3, "two d20 (the ogre is right beside her) and 3d10 together");
    assert!(r.text.contains("2 of 5 charges left"), "{}", r.text);
    assert_eq!(w.campaign.encounter.find("ogre").unwrap().hp, 196);
    assert!(shoot(3)(&mut w).unwrap_err().contains("2 charges left"));
    assert!(w.pc_item_cast("ann", "thorn_rod", &id, 1, &[], None, RollMode::Normal).unwrap_err().contains("target"));
}

#[test]
fn powers_for_the_wearer_and_ones_the_dm_tells() {
    let (mut w, ann, _) = table();
    let pin = button(&w, "veil_pin", 0).spell;
    w.pc_item_cast("ann", "veil_pin", &pin, 0, &[], None, RollMode::Normal).unwrap();
    assert!(w.campaign.encounter.find(&ann).unwrap().conditions.iter().any(|c| c == "invisible"));
    let bowl = button(&w, "humming_bowl", 0);
    assert!(bowl.what.contains("your DM tells"));
    let r = w.pc_item_cast("ann", "humming_bowl", &bowl.spell, 0, &[], None, RollMode::Normal).unwrap();
    assert!(r.text.contains("your DM tells what it does"), "{}", r.text);
    assert!(button(&w, "humming_bowl", 0).used);
}

#[test]
fn a_burning_blade_is_switched_on_and_lights_the_map() {
    let (mut w, ann, ogre) = table();
    let (r, _) = hit(&mut w, "emberbrand", 15, AttackOpts::default(), &ogre);
    assert!(!r.text.contains("fire"), "{}", r.text);
    w.pc_item_switch("ann", "emberbrand").unwrap();
    let light = |w: &World| w.map_view(&dnd_core::view::Viewer::Dm).tokens.iter().find(|t| t.id == "ann" || t.id == ann).unwrap().light;
    assert_eq!(light(&w), 20);
    let (r, dice) = hit(&mut w, "emberbrand", 15, AttackOpts::default(), &ogre);
    assert!(dice == 3 && r.text.contains("1 fire (Emberbrand)"), "{dice} {}", r.text);
    // put away, it goes out
    let inv = |w: &mut World, on: bool| w.campaign.character_mut("ann").unwrap().inventory.iter_mut().find(|i| i.item == "emberbrand").unwrap().equipped = on;
    inv(&mut w, false);
    assert_eq!(light(&w), 0);
    inv(&mut w, true);
    w.pc_item_switch("ann", "emberbrand").unwrap();
    assert_eq!(light(&w), 0);
}

#[test]
fn more_against_some_creatures_and_on_a_20() {
    let (mut w, _, ogre) = table();
    let (r, _) = hit(&mut w, "wyrmbane", 15, AttackOpts::default(), &ogre);
    assert!(r.text.contains("2 slashing (Wyrmbane)"), "{}", r.text);
    assert!(w.campaign.encounter.find("ogre").unwrap().conditions.iter().any(|c| c == "prone"), "{}", r.text);
    let (r, _) = hit(&mut w, "wyrmbane", 15, AttackOpts::default(), "goblin");
    assert!(!r.text.contains("(Wyrmbane)"), "a goblin is no giant: {}", r.text);
    let (r, _) = hit(&mut w, "wyrmbane", 20, AttackOpts::default(), "goblin");
    assert!(r.text.contains("necrotic (Wyrmbane)"), "{}", r.text);
}

#[test]
fn a_staffs_charges_are_picked_and_spent_on_a_hit() {
    let (mut w, _, ogre) = table();
    let spent = |w: &World| w.campaign.character("ann").unwrap().inventory.iter().find(|i| i.item == "storm_staff").unwrap().spent;
    let two = AttackOpts { item_strike: 1, item_charges: 2, ..Default::default() };
    let (r, _) = hit(&mut w, "storm_staff", 1, two, &ogre);
    assert!(r.hit == Some(false) && spent(&w) == 0, "nothing on a miss");
    let (r, _) = hit(&mut w, "storm_staff", 15, two, &ogre);
    assert!(r.text.contains("2 lightning (Storm Staff)") && r.text.contains("4 of 6 charges left"), "{}", r.text);
    let (r, _) = hit(&mut w, "storm_staff", 15, AttackOpts::default(), &ogre);
    assert!(!r.text.contains("lightning"), "only when picked: {}", r.text);
    // the save, once a day
    let jolt = AttackOpts { item_strike: 2, ..Default::default() };
    hit(&mut w, "storm_staff", 15, jolt, &ogre);
    assert!(w.campaign.encounter.find("ogre").unwrap().conditions.iter().any(|c| c == "stunned"));
    let i = w.sheet("ann").unwrap().attacks.iter().position(|a| a.item == "storm_staff").unwrap();
    assert!(w.pc_attack_with("ann", i, &ogre, RollMode::Normal, jolt).unwrap_err().contains("next dawn"));
}

#[test]
fn venom_waits_for_a_hit() {
    let (mut w, _, ogre) = table();
    let coat = button(&w, "asp_knife", 0).spell;
    w.pc_item_cast("ann", "asp_knife", &coat, 0, &[], None, RollMode::Normal).unwrap();
    let (r, _) = hit(&mut w, "asp_knife", 1, AttackOpts::default(), &ogre);
    assert_eq!(r.hit, Some(false));
    let (r, _) = hit(&mut w, "asp_knife", 15, AttackOpts::default(), &ogre);
    assert!(w.campaign.encounter.find("ogre").unwrap().conditions.iter().any(|c| c == "poisoned"), "{}", r.text);
    let (r, _) = hit(&mut w, "asp_knife", 15, AttackOpts::default(), &ogre);
    assert!(!r.text.contains("Asp Knife: "), "the venom is gone: {}", r.text);
}

#[test]
fn the_srds_own_items_are_read() {
    let w = World::new(vec![PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content")]);
    let says = |id: &str| understood(&w.library, &w.library.items[id]).join("\n");
    for (id, words) in [
        ("horn_of_blasting", "Constitution save, DC 15 · 5d6 thunder, half on a made save · deafened · 1 minute · 30 ft cone"),
        ("flame_tongue", "+2d6 fire while switched on"),
        ("flame_tongue", "bright light 40 ft, dim to 80 ft"),
        ("dragon_slayer", "+3d6 against a dragon"),
        ("staff_of_thunder_and_lightning", "9d6 lightning, half on a made save · 120 ft line · once a day"),
        ("cape_of_the_mountebank", "Casts Dimension Door: once a day"),
        ("ring_of_the_ram", "+7 to hit · 2d10 force · pushed 5 ft · 1 to 3 charges"),
        ("necklace_of_fireballs", "Casts Fireball: 1 charge, DC 15"),
        ("dwarven_thrower", "+1d8 (2d8 against a giant) when thrown or shot"),
    ] {
        assert!(says(id).contains(words), "{id}: {}", says(id));
    }
}

/// A sigil that is woken to cast, made-up items carrying one, and what
/// their words change about the spell.
#[test]
fn a_sigil_is_woken_to_cast_once_a_day() {
    let (mut w, ann, _) = table();
    w.campaign.encounter.find_mut(&ann).unwrap().visible = true;
    let woken = "Once the sigil has been invoked, it can't be invoked again until the next dawn.";
    for it in [
        made("hush_bell", "Hush Bell", "", &format!("Wondrous item, rare\n\nWaking the Sigil. As an action, you can invoke the bell's sigil to cast the bless spell with it; the spell has a duration of 10 minutes and doesn't require concentration. {woken}")),
        made("tin_crown", "Tin Crown", "", &format!("Wondrous item, rare\n\nWaking the Sigil. As an action, you can invoke the crown's sigil to take a feathery form. The form lasts for 1 minute. While in it, you have a flying speed of 40 feet and resistance to fire and cold damage. {woken}")),
        made("oak_wand", "Oak Wand", "", "Wand, rare\n\nYou can use an action to expend 1 of its 3 charges to cast bless from it."),
    ] {
        w.campaign.characters[0].inventory.push(InventoryItem { item: it.id.clone(), qty: 1, equipped: true, ..Default::default() });
        w.library.items.insert(it.id.clone(), it);
    }
    let p = powers(&w.library, &w.library.items["hush_bell"]);
    assert_eq!((p.len(), p[0].spell.id.as_str(), p[0].wait, p[0].spell.concentration, p[0].spell.duration.as_str()), (1, "bless", 1, false, "10 minutes"));
    let me = [ann.clone()];
    go(&mut w, 10, 1, |w| w.pc_item_cast("ann", "hush_bell", "bless", 0, &me, None, RollMode::Normal));
    let c = w.campaign.encounter.find(&ann).unwrap();
    assert!(c.concentrating_on.is_empty() && !c.conditions.iter().any(|x| x == "concentrating"));
    assert_eq!(w.effects_on(&ann)[0].rounds_left, Some(100));
    assert!(button(&w, "hush_bell", 0).used);
    // the form, and what it shrugs off
    let form = button(&w, "tin_crown", 0);
    assert!(form.what.contains("resistance to fire") && form.what.contains("resistance to cold") && !form.what.contains("acid"), "{}", form.what);
    // charges it can't count never make it free
    assert!(powers(&w.library, &w.library.items["oak_wand"]).iter().all(|p| p.spell.id != "bless"));
    // and with charges written beside it, the words still hold
    let mut lamp = made("two_lamp", "Two Lamp", "", "Wondrous item, rare\n\nAs an action, you can use the lamp to cast bless or bane. The spell doesn't require concentration. Once used, it can't be used again until the next dawn.");
    lamp.charges = Some(Charges { max: 1, regain: "all".into(), spells: ["bless", "bane"].map(|s| ChargeSpell { spell: s.into(), cost: 1, ..Default::default() }).to_vec(), ..Default::default() });
    assert!(powers(&w.library, &lamp).is_empty(), "its charge casts them");
    w.campaign.characters[0].inventory.push(InventoryItem { item: lamp.id.clone(), qty: 1, equipped: true, ..Default::default() });
    w.library.items.insert(lamp.id.clone(), lamp);
    go(&mut w, 10, 1, |w| w.pc_item_cast("ann", "two_lamp", "bless", 1, &me, None, RollMode::Normal));
    assert!(w.campaign.encounter.find(&ann).unwrap().concentrating_on.is_empty());
    assert!(w.pc_item_cast("ann", "two_lamp", "bane", 1, &["ogre".to_string()], None, RollMode::Normal).is_err(), "one or the other");
}

/// Charges written for an item stay with it whatever it is made from, and
/// "equal to your walking speed" is the wearer's own.
#[test]
fn a_chosen_base_keeps_the_charges_and_walking_speed_counts() {
    let (mut w, ..) = table();
    let mut spade = made("elder_spade", "Elder Spade", "greataxe", "Weapon (greataxe), rare\n\nAs an action, you can use the spade to cast old man's mole. Once this property is used, it can't be used again until the next dawn.");
    spade.charges = Some(Charges { max: 1, regain: "all".into(), spells: vec![ChargeSpell { spell: "bless".into(), cost: 1, ..Default::default() }], ..Default::default() });
    spade.modifiers = vec![Modifier { target: "speed.burrow".into(), op: ModOp::Max, value: "walk_speed".into(), ..Default::default() }];
    w.campaign.characters[0].inventory.push(InventoryItem { item: spade.id.clone(), qty: 1, equipped: true, base: "greataxe".into(), ..Default::default() });
    w.library.items.insert(spade.id.clone(), spade);
    let s = w.sheet("ann").unwrap();
    let line = s.inventory.iter().find(|i| i.item == "elder_spade").unwrap();
    assert_eq!(line.charges, Some((1, 1)));
    assert_eq!(line.casts.iter().map(|c| c.spell.as_str()).collect::<Vec<_>>(), ["bless"], "and no second button for the same thing");
    assert_eq!(s.speeds.get("burrow"), Some(&30), "{:?}", s.warnings);
}

#[test]
fn more_ways_to_hit() {
    let lash = made("nettle_lash", "Nettle Lash", "whip", "Weapon (whip), rare\n\nYou gain a +1 bonus to attack and damage rolls made with this weapon, and on a hit, the whip deals an extra 1d6 poison damage. The first time you hit any creature with the whip on your turn, the creature must succeed on a DC 12 Strength saving throw or be restrained by nettles until the start of your next turn.");
    let s = strikes(&lash);
    assert_eq!((s.len(), s[0].dice.as_str(), s[0].damage_type.as_str(), s[0].chosen), (2, "1d6", "poison", false));
    let burr = made("burr_flail", "Burr Flail", "flail", "Weapon (flail), rare\n\nA creature hit by this weapon takes an extra 1d4 acid damage.");
    let b = strikes(&burr);
    assert_eq!((b.len(), b[0].dice.as_str(), b[0].damage_type.as_str(), b[0].chosen, b[0].against.is_empty()), (1, "1d4", "acid", false, true));
    let sp = s[1].save.as_ref().unwrap();
    assert!(s[1].chosen && sp.condition == "restrained" && sp.duration == "1 round" && !sp.act.as_ref().unwrap().my_turn, "it ends as the next turn starts");
    // the wielder chooses the type: the dice, and no type
    let (w, ..) = table();
    let hat = made("motley_hat", "Motley Hat", "", "Wondrous item, rare\n\nAs a bonus action, you can throw a spark at a creature you can see within 60 feet of you. The target must make a DC 14 Dexterity saving throw. On a failed save, the creature takes 3d6 acid, cold, or fire damage (your choice). On a successful save, the creature takes half as much damage.");
    let p = powers(&w.library, &hat);
    assert_eq!((p[0].spell.damage.as_str(), p[0].spell.damage_type.as_str(), p[0].spell.save_half, p[0].dc), ("3d6", "", true, 14));
    // the spell its written charge casts is no second button
    let mut lens = made("moth_lens", "Moth Lens", "", "Wondrous item, rare\n\nAs an action, you can look at a footprint through the lens. Make a DC 12 Wisdom (Survival) check. On a success, you can immediately use the lens to cast bless on whoever left it. This property can't be used again until the next dawn.");
    assert_eq!(powers(&w.library, &lens).iter().map(|p| p.spell.id.as_str()).collect::<Vec<_>>(), ["bless"], "read as a spell");
    lens.charges = toml::from_str::<Item>("id = \"x\"\nname = \"x\"\ncharges = { max = 1, regain = \"all\", spells = [{ spell = \"bless\", cost = 1 }] }").unwrap().charges;
    assert!(powers(&w.library, &lens).is_empty());
    // a bow that makes its own arrows has none to count
    let mut bow = w.library.items["longbow"].clone();
    assert!(dnd_core::item_use::ammo_word(&bow).is_some());
    bow.description = "If you load no ammunition in the weapon, it produces its own.".into();
    assert!(dnd_core::item_use::ammo_word(&bow).is_none());
}

#[test]
fn lists_tables_and_properties_by_name() {
    let (w, ..) = table();
    let names = |i: &Item| powers(&w.library, i).iter().map(|p| (p.spell.name.clone(), p.dc, p.wait)).collect::<Vec<_>>();
    // one-word names count in a list of spells, each once a day
    let fork = made("tuning_fork", "Tuning Fork", "", "Wondrous item, rare\n\n- While holding the fork, you can use an action to cast one of the following spells from it (save DC 14): bless, fear, light, or web. Once a spell has been cast using the fork, that spell can't be cast from the fork again until the next dawn.");
    let mut n = names(&fork);
    n.sort();
    assert_eq!(n, [("Bless", 14, 1), ("Fear", 14, 1), ("Light", 14, 1), ("Web", 14, 1)].map(|(a, b, c)| (a.to_string(), b, c)));
    let cup = made("tin_cup", "Tin Cup", "", "Wondrous item, rare\n\nYou can cast the bless spell using the cup. Once you do so, you can't do so again until the next dawn.");
    assert_eq!(names(&cup), [("Bless".to_string(), 0, 1)]);
    // the SRD's staff: free ones stay free ("light" isn't the start of "lightning")
    let staff = dnd_core::item_use::charges_of(&w.library, &w.library.items["staff_of_the_magi"]).unwrap();
    assert!(["light", "enlarge_reduce", "mage_hand"].iter().all(|s| staff.spells.iter().any(|x| x.spell == *s && x.at_will)), "{:?}", staff.spells);
    // spells named in a line after the one that lets them be cast
    let orb = made("moss_orb", "Moss Orb", "", "Wondrous item, rare\n\nWhile holding the orb, you can use it to cast certain spells. Once the item is used to cast a given spell, it can't be used to cast that spell again until the next dawn.\n\nGrown. Bless, Moira's magic missile.");
    assert_eq!(names(&orb), [("Bless".to_string(), 0, 1), ("Magic Missile".to_string(), 0, 1)]);
    // a save for each kind of damage, in a table
    let bell = made("gust_bell", "Gust Bell", "", "Wondrous item, rare\n\n- You can use your action to ring out a blast. Pick a damage type from the table. Each creature in the area must make a DC 14 saving throw, the type of which is specified in the table. A creature takes 3d6 damage on a failed save, or half as much damage on a successful one.\n\nWhen you ring one type, you can't use that type again until the next dawn.\n\n- Acid: 5 ft. wide, 40 ft. long line, Dexterity\n- Cold: 20 ft. cone, Constitution");
    let p = powers(&w.library, &bell);
    let got: Vec<_> = p.iter().map(|p| (p.spell.damage_type.as_str(), p.spell.save.as_str(), p.spell.area.as_ref().map(|a| (a.shape.as_str(), a.size)), p.dc, p.wait)).collect();
    assert_eq!(got, [("acid", "dex", Some(("line", 40)), 14, 1), ("cold", "con", Some(("cone", 20)), 14, 1)]);
    // a form that lasts is used once a day; what it lets you do isn't
    let belt = made("cinder_belt", "Cinder Belt", "", "Wondrous item, rare\n\nYou can use an action to become an Ember Form for 1 minute, gaining the following:\n\n- As a bonus action, you can choose one creature you can see within 30 feet of you. The target must make a DC 14 Dexterity saving throw, taking 2d6 fire damage on a failed save.\n\nOnce you use the belt's Ember Form property, that property can't be used again until the next dawn.");
    assert_eq!(names(&belt), [("Ember Form".to_string(), 0, 1), ("Cinder Belt".to_string(), 14, 0)]);
    // a reaction paid with a charge
    let wand = made("spite_wand", "Spite Wand", "", "Rod, uncommon\n\nThe rod has 3 charges and regains all its expended charges daily at dawn.\n\nWhen a creature you can see within 60 feet of you damages you, you can use your reaction to expend 1 of the rod's charges to force the creature to make a DC 12 Dexterity saving throw. The creature takes 2d8 cold damage on a failed save, or half as much damage on a successful one.");
    let p = powers(&w.library, &wand);
    assert_eq!((p.len(), p[0].spell.casting_time.as_str(), p[0].cost, p[0].spell.damage.as_str()), (1, "1 reaction", 1, "2d8"));
    // who the extra is for, and who it isn't
    let axe = made("moss_axe", "Moss Axe", "greataxe", "Weapon (greataxe), rare\n\nThe axe deals an extra 1d6 cold damage to creatures that aren't oozes or plants. A giant hit by the weapon takes an extra 1d8 cold damage.");
    let s = strikes(&axe);
    assert_eq!((s.len(), s[0].dice.as_str(), s[0].not.len(), s[0].against.is_empty()), (2, "1d6", 2, true));
    assert_eq!((s[1].dice.as_str(), s[1].against.clone()), ("1d8", vec!["giant".to_string()]));
    // only some of a kind: the player says when
    let pick = made("bog_pick", "Bog Pick", "war_pick", "Weapon (war pick), rare\n\nThe weapon is magic. It deals an extra 2d4 fire damage to swamp giants.");
    let s = strikes(&pick);
    assert_eq!((s.len(), s[0].chosen, s[0].against.clone()), (1, true, vec!["giant".to_string()]));
}


#[test]
fn a_mark_used_once_is_gone_and_a_token_says_what_it_becomes() {
    let (mut w, _, ogre) = table();
    // one charge for any of its spells, with a DC, an attack and a modifier of its own
    let mut mark = made("brass_mark", "Brass Mark", "", "Wondrous item, rare\n\nWhen you press the mark, you can cast the bless or guiding bolt spell. It vanishes after you press it.");
    let of = |s: &str, level| ChargeSpell { spell: s.into(), cost: 1, level, ..Default::default() };
    mark.charges = Some(Charges { max: 1, dc: 14, attack: 9, ability_mod: 3, vanish: true, spells: vec![of("bless", 2), of("guiding_bolt", 3)], ..Default::default() });
    w.library.items.insert(mark.id.clone(), mark);
    w.campaign.character_mut("ann").unwrap().inventory.push(InventoryItem { item: "brass_mark".into(), qty: 1, ..Default::default() });
    assert_eq!(button(&w, "brass_mark", 1).level, 3);
    // (each formula rolls 4) 2 on the d20 and +9 meet the ogre's AC of 11
    let before = w.campaign.encounter.combatants[1].hp;
    let (r, _) = go(&mut w, 2, 4, |w| w.pc_item_cast("ann", "brass_mark", "guiding_bolt", 0, std::slice::from_ref(&ogre), None, RollMode::Normal));
    assert!(r.text.contains("used up"), "{}", r.text);
    assert_eq!(w.campaign.encounter.combatants[1].hp, before - 8, "{}", r.text);
    assert!(!w.campaign.character("ann").unwrap().inventory.iter().any(|i| i.item == "brass_mark"));
    // what it turns into is named beside words the app can't tell it from
    let mut key = made("clay_key", "Clay Key", "", "Wondrous item, rare\n\nWhen you use an action to place the key on the ground within 5 feet of you, it transforms into a creature, a horned thing of clay, for up to 2 hours. When it is a key again, it can't transform again until 36 hours have passed.");
    assert!(dnd_core::calling::of_item(&key, &w.library).is_empty());
    key.calls = vec!["goat".into()];
    let c = dnd_core::calling::of_item(&key, &w.library);
    assert_eq!((c.len(), c[0].wait, c[0].calling.rounds, c[0].calling.offers[0].what.clone()), (1, 2, Some(1200), dnd_core::calling::What::These(vec!["goat".into()])));
}
