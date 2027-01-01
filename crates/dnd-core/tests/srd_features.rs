//! Class, subclass and species features that were only text: the attacks
//! a feature gives, what rides on a hit, the new Use buttons, and what
//! works on its own.

use dnd_core::class_options::CastOpts;
use dnd_core::model::*;
use dnd_core::play::{AttackHow, AttackOpts, RollMode};
use dnd_core::World;
use std::path::PathBuf;

fn world() -> World {
    let mut w = World::new(vec![PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content")]);
    // the fights here are about other rules: no one carries a pouch or a focus
    w.campaign.settings.spell_components = false;
    w
}

fn hero(w: &mut World, id: &str, classes: &[(&str, u32, Option<&str>)]) {
    let mut ch = Character::new(id, id);
    ch.species = "human".into();
    ch.classes = classes.iter().map(|(c, l, s)| ClassLevel { class: c.to_string(), level: *l, subclass: s.map(str::to_string), ..Default::default() }).collect();
    ch.base_abilities = Abilities { str: 16, dex: 14, con: 14, int: 10, wis: 14, cha: 16 };
    ch.hp.current = 40;
    w.campaign.characters.push(ch);
}

fn wear(w: &mut World, id: &str, items: &[&str]) {
    let ch = w.campaign.character_mut(id).unwrap();
    for i in items {
        ch.inventory.push(InventoryItem { item: i.to_string(), qty: 1, equipped: true, ..Default::default() });
    }
}

fn pick(w: &mut World, id: &str, feature: &str, options: &[&str]) {
    w.campaign.character_mut(id).unwrap().choices.insert(feature.into(), options.iter().map(|o| o.to_string()).collect());
}

fn fight(w: &mut World, pcs: &[&str], creatures: &[&str]) -> Vec<String> {
    for p in pcs {
        let c = w.combatant_from_character(p).unwrap();
        w.campaign.encounter.combatants.push(c);
    }
    let mut out = Vec::new();
    for k in creatures {
        let c = w.combatant_from_creature(k, None).unwrap();
        out.push(c.id.clone());
        w.campaign.encounter.combatants.push(c);
    }
    for c in &mut w.campaign.encounter.combatants {
        c.visible = true;
    }
    w.campaign.encounter.active = true;
    w.campaign.encounter.round = 1;
    w.campaign.encounter.turn = 0;
    out
}

/// A new turn's worth of actions for this combatant, and plenty of hit points for its foes.
fn again(w: &mut World, cid: &str) {
    for c in &mut w.campaign.encounter.combatants {
        if c.id == cid {
            c.action_used = false;
            c.bonus_used = false;
            c.reaction_used = false;
            c.attacks_made = 0;
            c.struck.clear();
            c.horde_used = false;
            c.sweep.clear();
            c.swept.clear();
        } else if !matches!(c.kind, CombatantKind::Pc { .. }) {
            c.hp_max = c.hp_max.max(500);
            c.hp = c.hp_max;
        }
    }
}

fn attack_named(w: &World, id: &str, name: &str) -> usize {
    let s = w.sheet(id).unwrap();
    s.attacks.iter().position(|a| a.name.contains(name)).unwrap_or_else(|| panic!("no {name} among {:?}", s.attacks.iter().map(|a| &a.name).collect::<Vec<_>>()))
}

/// Attack until one hits (a fresh turn each time); the hit's text.
fn hit(w: &mut World, id: &str, attack: usize, target: &str, opts: AttackOpts) -> String {
    let me = w.pc_combatant(id).unwrap();
    for _ in 0..200 {
        again(w, &me);
        let r = w.pc_attack_with(id, attack, target, RollMode::Advantage, opts).unwrap();
        if r.hit == Some(true) {
            return r.text;
        }
    }
    panic!("never hit");
}

fn has_effect(w: &World, combatant: &str, spell: &str) -> bool {
    w.effects_on(combatant).iter().any(|e| e.spell == spell)
}

#[test]
fn a_frenzy_gives_a_bonus_attack_and_ends_in_exhaustion() {
    let mut w = world();
    hero(&mut w, "bar", &[("barbarian", 14, Some("berserker"))]);
    wear(&mut w, "bar", &["greataxe"]);
    let ogres = fight(&mut w, &["bar"], &["ogre"]);
    let me = w.pc_combatant("bar").unwrap();
    let axe = attack_named(&w, "bar", "Greataxe");
    let frenzy = AttackOpts { how: AttackHow::Frenzy, ..Default::default() };
    assert!(w.use_feature("bar", "Frenzy", "", 0, "").unwrap_err().contains("rage first"));
    assert!(w.pc_attack_with("bar", axe, &ogres[0], RollMode::Normal, frenzy).unwrap_err().contains("frenzy"));
    w.campaign.character_mut("bar").unwrap().conditions.push("raging".into());
    w.use_feature("bar", "Frenzy", "", 0, "").unwrap();
    again(&mut w, &me);
    // the Attack action's two, then the bonus one
    w.pc_attack("bar", axe, &ogres[0], RollMode::Normal).unwrap();
    w.pc_attack("bar", axe, &ogres[0], RollMode::Normal).unwrap();
    assert!(w.pc_attack("bar", axe, &ogres[0], RollMode::Normal).is_err(), "two attacks in the action");
    let r = w.pc_attack_with("bar", axe, &ogres[0], RollMode::Normal, frenzy).unwrap();
    assert!(r.text.contains("Frenzy"), "{}", r.text);
    assert!(w.campaign.encounter.find(&me).unwrap().bonus_used);
    assert!(w.pc_attack_with("bar", axe, &ogres[0], RollMode::Normal, frenzy).unwrap_err().contains("bonus action"));

    // Retaliation: a reaction, on the one who just hurt them
    let retaliate = AttackOpts { how: AttackHow::Retaliation, ..Default::default() };
    assert!(w.pc_attack_with("bar", axe, &ogres[0], RollMode::Normal, retaliate).unwrap_err().contains("Retaliation"));
    w.campaign.encounter.turn = 1;
    let mut hurt = false;
    for _ in 0..200 {
        if w.creature_attack(&ogres[0], 0, &me, RollMode::Advantage).unwrap().hit == Some(true) {
            hurt = true;
            break;
        }
    }
    assert!(hurt);
    w.campaign.character_mut("bar").unwrap().hp.current = 40;
    w.sync_combatant_from_pc("bar");
    let r = w.pc_attack_with("bar", axe, &ogres[0], RollMode::Normal, retaliate).unwrap();
    assert!(r.text.contains("Retaliation") && w.campaign.encounter.find(&me).unwrap().reaction_used, "{}", r.text);

    // the rage over: a level of exhaustion
    assert_eq!(w.campaign.character("bar").unwrap().exhaustion, 0);
    for _ in 0..6 {
        if w.campaign.character("bar").unwrap().exhaustion == 0 {
            w.next_turn();
        }
    }
    assert_eq!(w.campaign.character("bar").unwrap().exhaustion, 1, "the rage ran out, unfed");
    assert!(!w.campaign.character("bar").unwrap().conditions.iter().any(|c| c == "frenzied"));
}

#[test]
fn a_hunter_gets_the_attacks_and_defenses_they_picked() {
    let mut w = world();
    hero(&mut w, "hun", &[("ranger", 20, Some("hunter"))]);
    wear(&mut w, "hun", &["longsword", "longbow", "arrows_20"]);
    pick(&mut w, "hun", "Hunter's Prey", &["hunter_horde_breaker"]);
    pick(&mut w, "hun", "Defensive Tactics", &["hunter_multiattack_defense"]);
    pick(&mut w, "hun", "Multiattack", &["hunter_volley"]);
    pick(&mut w, "hun", "Favored Enemy", &["favored_enemy_giants"]);
    let foes = fight(&mut w, &["hun"], &["ogre", "ogre"]);
    let me = w.pc_combatant("hun").unwrap();
    let sword = attack_named(&w, "hun", "Longsword");
    let bow = attack_named(&w, "hun", "Longbow");
    let horde = AttackOpts { how: AttackHow::HordeBreaker, ..Default::default() };
    again(&mut w, &me);
    assert!(w.pc_attack_with("hun", sword, &foes[1], RollMode::Normal, horde).unwrap_err().contains("follows"));
    w.pc_attack("hun", sword, &foes[0], RollMode::Normal).unwrap();
    w.pc_attack("hun", sword, &foes[0], RollMode::Normal).unwrap();
    assert!(w.pc_attack_with("hun", sword, &foes[0], RollMode::Normal, horde).unwrap_err().contains("different"));
    let r = w.pc_attack_with("hun", sword, &foes[1], RollMode::Normal, horde).unwrap();
    assert!(r.text.contains("Horde Breaker"), "{}", r.text);
    assert!(w.pc_attack_with("hun", sword, &foes[1], RollMode::Normal, horde).unwrap_err().contains("once"));

    // Volley: the action, one ranged attack on each
    again(&mut w, &me);
    let volley = AttackOpts { how: AttackHow::Volley, ..Default::default() };
    assert!(w.pc_attack_with("hun", sword, &foes[0], RollMode::Normal, volley).unwrap_err().contains("ranged"));
    w.pc_attack_with("hun", bow, &foes[0], RollMode::Normal, volley).unwrap();
    w.pc_attack_with("hun", bow, &foes[1], RollMode::Normal, volley).unwrap();
    assert!(w.pc_attack_with("hun", bow, &foes[0], RollMode::Normal, volley).unwrap_err().contains("each creature"));
    assert!(w.pc_attack("hun", bow, &foes[0], RollMode::Normal).is_err(), "the action is spent");
    // and none without the feature
    let whirl = AttackOpts { how: AttackHow::Whirlwind, ..Default::default() };
    assert!(w.pc_attack_with("hun", sword, &foes[0], RollMode::Normal, whirl).unwrap_err().contains("doesn't have"));

    // Foe Slayer: their Wisdom modifier on a favored enemy, once a turn
    let text = hit(&mut w, "hun", sword, &foes[0], AttackOpts::default());
    assert!(text.contains("Foe Slayer"), "{text}");

    // Multiattack Defense: +4 AC against the one that already hit them this turn
    w.campaign.encounter.turn = 1;
    let mut seen = false;
    for _ in 0..200 {
        let before = w.campaign.encounter.find(&me).unwrap().struck_by.clone();
        let r = w.creature_attack(&foes[0], 0, &me, RollMode::Advantage).unwrap();
        assert_eq!(r.text.contains("Multiattack Defense"), before == foes[0], "{}", r.text);
        if r.text.contains("Multiattack Defense") {
            seen = true;
            break;
        }
        w.campaign.character_mut("hun").unwrap().hp.current = 100;
        w.sync_combatant_from_pc("hun");
    }
    assert!(seen);
    // a new turn: it starts over
    w.next_turn();
    assert!(w.campaign.encounter.find(&me).unwrap().struck_by.is_empty());

    // Giant Killer: a reaction against a Large creature that attacked them
    hero(&mut w, "gk", &[("ranger", 3, Some("hunter"))]);
    wear(&mut w, "gk", &["longsword"]);
    pick(&mut w, "gk", "Hunter's Prey", &["hunter_giant_killer"]);
    let c = w.combatant_from_character("gk").unwrap();
    w.campaign.encounter.combatants.push(c);
    let gk = w.pc_combatant("gk").unwrap();
    let sword = attack_named(&w, "gk", "Longsword");
    let killer = AttackOpts { how: AttackHow::GiantKiller, ..Default::default() };
    w.campaign.encounter.turn = 1;
    assert!(w.pc_attack_with("gk", sword, &foes[0], RollMode::Normal, killer).unwrap_err().contains("just attacked"));
    w.creature_attack(&foes[0], 0, &gk, RollMode::Normal).unwrap();
    w.campaign.character_mut("gk").unwrap().hp.current = 40;
    w.sync_combatant_from_pc("gk");
    let r = w.pc_attack_with("gk", sword, &foes[0], RollMode::Normal, killer).unwrap();
    assert!(r.text.contains("Giant Killer") && w.campaign.encounter.find(&gk).unwrap().reaction_used, "{}", r.text);
}

#[test]
fn a_monk_empties_their_body_and_sets_a_quivering_palm() {
    let mut w = world();
    hero(&mut w, "mo", &[("monk", 18, Some("open_hand"))]);
    let ogres = fight(&mut w, &["mo"], &["ogre"]);
    let me = w.pc_combatant("mo").unwrap();
    let ki = w.uses_left("mo", "Ki");
    // Stillness of Mind
    assert!(w.use_feature("mo", "Stillness of Mind", "", 0, "").is_err(), "nothing to end");
    w.add_condition(&me, "frightened");
    w.use_feature("mo", "Stillness of Mind", "", 0, "").unwrap();
    assert!(!w.campaign.encounter.find(&me).unwrap().conditions.iter().any(|c| c == "frightened"));
    // Empty Body: 4 ki, invisible, resistance to all but force
    again(&mut w, &me);
    w.use_feature("mo", "Empty Body", "", 0, "").unwrap();
    assert_eq!(w.uses_left("mo", "Ki"), ki - 4);
    assert!(w.campaign.encounter.find(&me).unwrap().conditions.iter().any(|c| c == "invisible"));
    assert_eq!(w.deal_damage(&me, 10, "fire").0, 5);
    assert_eq!(w.deal_damage(&me, 10, "force").0, 10);
    // Tranquility: a ward that ends when they attack
    again(&mut w, &me);
    w.use_feature("mo", "Tranquility", "", 0, "").unwrap();
    assert!(has_effect(&w, &me, "tranquility"));
    // Quivering Palm: 3 ki on an unarmed hit, ended later with an action
    let fist = attack_named(&w, "mo", "Unarmed Strike");
    let before = w.uses_left("mo", "Ki");
    let text = hit(&mut w, "mo", fist, &ogres[0], AttackOpts { quiver: true, ..Default::default() });
    assert!(text.contains("Quivering Palm"), "{text}");
    assert!(!has_effect(&w, &me, "tranquility"), "attacking ended the ward");
    assert!(has_effect(&w, &ogres[0], "quivering_palm"));
    assert!(w.uses_left("mo", "Ki") <= before - 3);
    again(&mut w, &me);
    let hp = w.campaign.encounter.find(&ogres[0]).unwrap().hp;
    let r = w.use_feature("mo", "Quivering Palm", &ogres[0], 0, "").unwrap();
    assert!(!has_effect(&w, &ogres[0], "quivering_palm"));
    assert!(w.campaign.encounter.find(&ogres[0]).unwrap().hp < hp, "{}", r.text);
    assert!(w.use_feature("mo", "Quivering Palm", &ogres[0], 0, "").is_err(), "the vibrations are gone");
}

#[test]
fn a_paladin_shines_and_is_warded() {
    let mut w = world();
    hero(&mut w, "pal", &[("paladin", 20, Some("devotion"))]);
    let foes = fight(&mut w, &["pal"], &["ogre", "ghoul"]);
    let me = w.pc_combatant("pal").unwrap();
    // Divine Sense spends a use and names what is near
    let left = w.uses_left("pal", "Divine Sense");
    let r = w.use_feature("pal", "Divine Sense", "", 0, "").unwrap();
    assert!(r.text.contains("1 undead"), "{}", r.text);
    assert_eq!(w.uses_left("pal", "Divine Sense"), left - 1);
    // Holy Nimbus: 10 radiant to an enemy that starts its turn in the light
    again(&mut w, &me);
    w.use_feature("pal", "Holy Nimbus", "", 0, "").unwrap();
    assert_eq!(w.uses_left("pal", "Holy Nimbus"), 0);
    let hp = w.campaign.encounter.find(&foes[0]).unwrap().hp;
    w.next_turn();
    assert_eq!(w.campaign.encounter.find(&foes[0]).unwrap().hp, hp - 10);
    // Purity of Spirit: undead attack them with disadvantage
    let r = w.creature_attack(&foes[1], 0, &me, RollMode::Normal).unwrap();
    assert!(r.text.contains("Purity of Spirit"), "{}", r.text);
    let r = w.creature_attack(&foes[0], 0, &me, RollMode::Normal).unwrap();
    assert!(!r.text.contains("Purity of Spirit"), "{}", r.text);
    // Divine Health
    assert!(w.sheet("pal").unwrap().features.iter().any(|f| f.name == "Divine Health"));
}

#[test]
fn a_sorcerer_grows_wings_and_a_wizard_overchannels() {
    let mut w = world();
    hero(&mut w, "sor", &[("sorcerer", 18, Some("draconic"))]);
    hero(&mut w, "wiz", &[("wizard", 14, Some("evocation"))]);
    w.campaign.character_mut("wiz").unwrap().spells.known = vec!["fireball".into(), "fire_bolt".into()];
    w.campaign.character_mut("wiz").unwrap().spells.prepared = vec!["fireball".into()];
    let foes = fight(&mut w, &["sor", "wiz"], &["ogre"]);
    let sor = w.pc_combatant("sor").unwrap();
    w.use_feature("sor", "Dragon Wings", "", 0, "").unwrap();
    assert!(has_effect(&w, &sor, "dragon_wings"));
    again(&mut w, &sor);
    w.use_feature("sor", "Dragon Wings", "", 0, "").unwrap();
    assert!(!has_effect(&w, &sor, "dragon_wings"), "used again, it ends");
    // Draconic Presence: 5 sorcery points
    again(&mut w, &sor);
    let points = w.uses_left("sor", "Font of Magic");
    let r = w.use_feature("sor", "Draconic Presence", "", 0, "fear").unwrap();
    assert_eq!(w.uses_left("sor", "Font of Magic"), points - 5);
    assert!(r.text.contains("fear"), "{}", r.text);

    // Overchannel: the highest damage; the second time it hurts
    w.campaign.encounter.turn = 1;
    let wiz = w.pc_combatant("wiz").unwrap();
    let over = CastOpts { overchannel: true, ..Default::default() };
    assert!(w.pc_cast_with("wiz", "fire_bolt", 0, &foes, None, RollMode::Normal, &over).unwrap_err().contains("1st to 5th"));
    again(&mut w, &wiz);
    let hp = w.campaign.encounter.find(&foes[0]).unwrap().hp;
    let r = w.pc_cast_with("wiz", "fireball", 3, &foes, None, RollMode::Normal, &over).unwrap();
    assert!(r.text.contains("Overchannel"), "{}", r.text);
    let lost = hp - w.campaign.encounter.find(&foes[0]).unwrap().hp;
    assert!(lost == 48 || lost == 24, "8d6 at its highest, or half on a save: {lost} ({})", r.text);
    assert_eq!(w.uses_left("wiz", "Overchannel"), 0);
    again(&mut w, &wiz);
    let mine = w.campaign.character("wiz").unwrap().hp.current;
    let r = w.pc_cast_with("wiz", "fireball", 3, &foes, None, RollMode::Normal, &over).unwrap();
    assert!(r.text.contains("necrotic") && w.campaign.character("wiz").unwrap().hp.current < mine, "{}", r.text);
}

#[test]
fn a_warlock_hurls_through_hell_and_casts_with_invocations() {
    let mut w = world();
    hero(&mut w, "wl", &[("warlock", 14, Some("fiend"))]);
    wear(&mut w, "wl", &["longsword", "mace"]);
    // the longsword is bonded as the pact weapon
    w.campaign.character_mut("wl").unwrap().inventory[0].notes = "pact weapon".into();
    pick(&mut w, "wl", "Pact Boon", &["pact_blade"]);
    pick(&mut w, "wl", "Eldritch Invocations", &["inv_thief_of_five_fates", "inv_thirsting_blade", "inv_lifedrinker", "inv_visions_of_distant_realms"]);
    let s = w.sheet("wl").unwrap();
    assert!(s.warnings.iter().all(|x| !x.contains("Invocation")), "{:?}", s.warnings);
    assert_eq!((s.attacks_per_action, s.pact_attacks), (1, 2), "Thirsting Blade: twice with the pact weapon only");
    assert!(s.at_will.contains(&"arcane_eye".to_string()));
    let sword = &s.attacks[s.attacks.iter().position(|a| a.name.contains("Longsword")).unwrap()];
    assert_eq!(sword.damage, "1d8 + 3");
    assert!(sword.pact && sword.magical);
    assert!(sword.extra_damage.iter().any(|x| x.source == "Lifedrinker" && x.dice == "3" && x.damage_type == "necrotic"), "{:?}", sword.extra_damage);
    let mace = &s.attacks[s.attacks.iter().position(|a| a.name.contains("Mace")).unwrap()];
    assert!(!mace.pact && mace.extra_damage.iter().all(|x| x.source != "Lifedrinker"), "Lifedrinker is the pact weapon's");
    let foes = fight(&mut w, &["wl"], &["ogre"]);
    let me = w.pc_combatant("wl").unwrap();
    // an invocation's spell: a use of its own and a warlock slot
    let feature = "Thief of Five Fates: Bane".to_string();
    assert_eq!(w.uses_left("wl", &feature), 1);
    let cast = CastOpts { feature: feature.clone(), ..Default::default() };
    let r = w.pc_cast_with("wl", "bane", 0, &foes, None, RollMode::Normal, &cast).unwrap();
    assert!(r.text.contains("warlock slot"), "{}", r.text);
    assert_eq!((w.uses_left("wl", &feature), w.campaign.character("wl").unwrap().spells.pact_slots_used), (0, 1));
    again(&mut w, &me);
    assert!(w.pc_cast_with("wl", "bane", 0, &foes, None, RollMode::Normal, &cast).is_err());
    // Hurl Through Hell on a hit, once between long rests
    let i = attack_named(&w, "wl", "Longsword");
    let text = hit(&mut w, "wl", i, &foes[0], AttackOpts { hurl: true, ..Default::default() });
    assert!(text.contains("Hurl Through Hell") && text.contains("psychic"), "{text}");
    assert_eq!(w.uses_left("wl", "Hurl Through Hell"), 0);
    assert!(has_effect(&w, &foes[0], "hurl_through_hell"));
    // Dark One's Own Luck: a d10, on anyone's turn
    w.campaign.encounter.turn = 1;
    let r = w.use_feature("wl", "Dark One's Own Luck", "", 0, "").unwrap();
    assert!(r.text.contains("1d10"), "{}", r.text);
    assert!(w.use_feature("wl", "Dark One's Own Luck", "", 0, "").is_err());
    // Eldritch Master: the slots back, out of a fight
    hero(&mut w, "em", &[("warlock", 20, Some("fiend"))]);
    w.campaign.character_mut("em").unwrap().spells.pact_slots_used = 4;
    w.use_feature("em", "Eldritch Master", "", 0, "").unwrap();
    assert_eq!(w.campaign.character("em").unwrap().spells.pact_slots_used, 0);
    assert!(w.use_feature("em", "Eldritch Master", "", 0, "").is_err());
}

#[test]
fn a_thief_takes_two_turns_and_has_fast_hands() {
    let mut w = world();
    hero(&mut w, "th", &[("rogue", 17, Some("thief"))]);
    wear(&mut w, "th", &["potion_of_healing"]);
    let s = w.sheet("th").unwrap();
    assert_eq!(s.speeds.get("climb").copied(), Some(s.speed), "Second-Story Work: {:?}", s.speeds);
    assert!(s.proficiencies.languages.iter().any(|l| l.to_lowercase().contains("thieves")), "{:?}", s.proficiencies.languages);
    let foes = fight(&mut w, &["th"], &["ogre"]);
    let me = w.pc_combatant("th").unwrap();
    w.campaign.encounter.find_mut(&me).unwrap().initiative = 20;
    w.campaign.encounter.find_mut(&foes[0]).unwrap().initiative = 5;
    // Fast Hands: an object with the bonus action when the action is gone
    w.campaign.encounter.find_mut(&me).unwrap().action_used = true;
    w.campaign.character_mut("th").unwrap().hp.current = 10;
    w.sync_combatant_from_pc("th");
    w.pc_use_item("th", "potion_of_healing", "").unwrap();
    assert!(w.campaign.encounter.find(&me).unwrap().bonus_used);
    // Thief's Reflexes: a second turn in the first round
    w.next_turn();
    let now = w.campaign.encounter.current().unwrap();
    assert_eq!(now.id, me, "their second turn");
    assert!(!now.action_used && !now.bonus_used && w.campaign.encounter.round == 1);
    w.next_turn();
    assert_eq!(w.campaign.encounter.current().unwrap().id, foes[0]);
    w.next_turn();
    assert_eq!((w.campaign.encounter.current().unwrap().id.clone(), w.campaign.encounter.round), (me.clone(), 2));
    w.next_turn();
    assert_eq!(w.campaign.encounter.current().unwrap().id, foes[0], "only in the first round");
}

#[test]
fn a_dragonborn_breathes_what_their_ancestry_gives() {
    let mut w = world();
    hero(&mut w, "dr", &[("fighter", 6, None)]);
    w.campaign.character_mut("dr").unwrap().species = "dragonborn".into();
    let none = w.sheet("dr").unwrap();
    assert!(none.features.iter().find(|f| f.name == "Breath Weapon").unwrap().effect.is_none(), "no ancestry picked yet");
    pick(&mut w, "dr", "Draconic Ancestry", &["ancestry_red"]);
    let s = w.sheet("dr").unwrap();
    let e = s.features.iter().find(|f| f.name == "Breath Weapon").unwrap().effect.clone().expect("an effect to use");
    assert_eq!((e.damage.as_str(), e.damage_type.as_str(), e.save.as_str(), e.save_half), ("3d6", "fire", "dex", true));
    assert_eq!(e.area.as_ref().map(|a| (a.shape.as_str(), a.size)), Some(("cone", 15)));
    pick(&mut w, "dr", "Draconic Ancestry", &["ancestry_blue"]);
    let s = w.sheet("dr").unwrap();
    let e = s.features.iter().find(|f| f.name == "Breath Weapon").unwrap().effect.clone().unwrap();
    assert_eq!((e.damage_type.as_str(), e.area.as_ref().map(|a| (a.shape.as_str(), a.size, a.width))), ("lightning", Some(("line", 30, Some(5)))));
    // used in a fight: the save DC is 8 + Constitution modifier + proficiency bonus
    let foes = fight(&mut w, &["dr"], &["ogre"]);
    let r = w.use_feature_effect("dr", "Breath Weapon", &foes, None, RollMode::Normal).unwrap();
    assert!(r.text.contains("lightning") && r.text.contains("Dexterity save"), "{}", r.text);
    assert_eq!(w.uses_left("dr", "Breath Weapon"), 0);
}

#[test]
fn bards_clerics_and_barbarians_do_what_their_features_say() {
    let mut w = world();
    hero(&mut w, "bd", &[("bard", 20, Some("lore"))]);
    hero(&mut w, "cl", &[("cleric", 6, Some("life_domain"))]);
    hero(&mut w, "bb", &[("barbarian", 18, None)]);
    fight(&mut w, &["bd", "cl", "bb"], &["ogre"]);
    let bard = w.pc_combatant("bd").unwrap();
    let cleric = w.pc_combatant("cl").unwrap();
    let barb = w.pc_combatant("bb").unwrap();
    // Countercharm: advantage on saves against being frightened or charmed
    let call = dnd_core::odds::Call { roll: "save:wis", known: true, text: "frightened", ..Default::default() };
    assert_eq!(w.combatant_odds(&cleric, &call).mode, RollMode::Normal);
    w.use_feature("bd", "Countercharm", "", 0, "").unwrap();
    assert_eq!(w.combatant_odds(&cleric, &call).mode, RollMode::Advantage);
    let other = dnd_core::odds::Call { roll: "save:wis", known: true, text: "poisoned", ..Default::default() };
    assert_eq!(w.combatant_odds(&cleric, &other).mode, RollMode::Normal);
    // Peerless Skill: one of their own inspiration dice
    let left = w.uses_left("bd", "Bardic Inspiration");
    let r = w.use_feature("bd", "Peerless Skill", "", 0, "").unwrap();
    assert!(r.text.contains("1d12") && w.uses_left("bd", "Bardic Inspiration") == left - 1, "{}", r.text);
    // Superior Inspiration: one back when initiative is rolled with none
    let key = dnd_core::features::pool_of(&w.sheet("bd").unwrap(), "Bardic Inspiration").unwrap();
    w.campaign.character_mut("bd").unwrap().uses.insert(key.0, key.1);
    assert_eq!(w.uses_left("bd", "Bardic Inspiration"), 0);
    w.roll_initiative(false);
    for a in w.campaign.asks.clone() {
        let _ = w.answer_ask_with(&a.character, a.id, None, false);
    }
    assert_eq!(w.uses_left("bd", "Bardic Inspiration"), 1);

    // Preserve Life: 5 a cleric level, shared, no one above half their hit points
    w.campaign.encounter.turn = w.campaign.encounter.combatants.iter().position(|c| c.id == cleric).unwrap();
    again(&mut w, &cleric);
    for id in ["bd", "bb"] {
        w.campaign.character_mut(id).unwrap().hp.current = 1;
        w.sync_combatant_from_pc(id);
    }
    assert!(w.use_feature("cl", "Channel Divinity: Preserve Life", "", 0, &format!("{bard}=20,{barb}=20")).unwrap_err().contains("30"));
    let half = w.campaign.encounter.find(&bard).unwrap().hp_max / 2;
    let uses = w.uses_left("cl", "Channel Divinity");
    w.use_feature("cl", "Channel Divinity: Preserve Life", "", 0, &format!("{bard}=25,{barb}=5")).unwrap();
    assert_eq!(w.campaign.encounter.find(&bard).unwrap().hp, (1 + 25).min(half));
    assert_eq!(w.campaign.encounter.find(&barb).unwrap().hp, 6);
    assert_eq!(w.uses_left("cl", "Channel Divinity"), uses - 1);

    // Indomitable Might: a Strength check is never under the Strength score
    for _ in 0..20 {
        let r = w.sheet_roll("bb", "check:str", "Strength", RollMode::Normal).unwrap();
        assert!(r.total >= 16, "{}", r.text);
    }
}

#[test]
fn protection_and_natures_sanctuary_answer_an_attack() {
    let mut w = world();
    hero(&mut w, "fi", &[("fighter", 1, None)]);
    hero(&mut w, "fr", &[("wizard", 1, None)]);
    hero(&mut w, "dru", &[("druid", 14, Some("land"))]);
    pick(&mut w, "fi", "Fighting Style", &["style_protection"]);
    wear(&mut w, "fi", &["shield"]);
    let foes = fight(&mut w, &["fi", "fr", "dru"], &["ogre", "wolf"]);
    let fighter = w.pc_combatant("fi").unwrap();
    let friend = w.pc_combatant("fr").unwrap();
    let druid = w.pc_combatant("dru").unwrap();
    w.campaign.encounter.turn = 3;
    // the fighter's reaction: disadvantage on the attack against the one beside them
    let r = w.creature_attack(&foes[0], 0, &friend, RollMode::Normal).unwrap();
    assert!(r.text.contains("protects"), "{}", r.text);
    assert!(w.campaign.encounter.find(&fighter).unwrap().reaction_used);
    w.campaign.character_mut("fr").unwrap().hp.current = 40;
    w.sync_combatant_from_pc("fr");
    let r = w.creature_attack(&foes[0], 0, &friend, RollMode::Normal).unwrap();
    assert!(!r.text.contains("protects"), "the reaction is spent: {}", r.text);
    // not for an attack on themself
    w.campaign.encounter.find_mut(&fighter).unwrap().reaction_used = false;
    let r = w.creature_attack(&foes[0], 0, &fighter, RollMode::Normal).unwrap();
    assert!(!r.text.contains("protects"), "{}", r.text);

    // a beast attacking the druid: a Wisdom save, or it must pick another target
    let mut stopped = false;
    let mut passed = false;
    for _ in 0..300 {
        w.campaign.encounter.find_mut(&druid).unwrap().sanctuary_passed.clear();
        let r = w.creature_attack(&foes[1], 0, &druid, RollMode::Normal).unwrap();
        if r.text.contains("Nature's Sanctuary") {
            assert_eq!(r.hit, Some(false));
            stopped = true;
        } else {
            assert!(w.campaign.encounter.find(&druid).unwrap().sanctuary_passed.contains(&foes[1]));
            passed = true;
        }
        w.campaign.character_mut("dru").unwrap().hp.current = 40;
        w.sync_combatant_from_pc("dru");
        if stopped && passed {
            break;
        }
    }
    assert!(stopped && passed);
    // an ogre is neither beast nor plant
    let r = w.creature_attack(&foes[0], 0, &druid, RollMode::Normal).unwrap();
    assert!(!r.text.contains("Nature's Sanctuary"));
}

#[test]
fn nimble_halflings_and_striding_rangers_cross_the_map() {
    let mut w = world();
    hero(&mut w, "hal", &[("rogue", 1, None)]);
    w.campaign.character_mut("hal").unwrap().species = "halfling".into();
    hero(&mut w, "hum", &[("rogue", 1, None)]);
    hero(&mut w, "ran", &[("ranger", 8, None)]);
    let foes = fight(&mut w, &["hal", "hum", "ran"], &["orc", "goblin"]);
    let at = dnd_core::grid::Pos::new(3, 3);
    w.campaign.encounter.find_mut(&foes[0]).unwrap().pos = Some(at);
    let body = dnd_core::grid::Pos::new(6, 6);
    let dead = w.campaign.encounter.find_mut(&foes[1]).unwrap();
    dead.pos = Some(body);
    dead.hp = 0;
    let (hal, hum, ran) = (w.pc_combatant("hal").unwrap(), w.pc_combatant("hum").unwrap(), w.pc_combatant("ran").unwrap());
    // a Medium orc: in a human's way, not in a halfling's
    assert!(w.walk_of(&hum).blocked.contains(&at));
    let walk = w.walk_of(&hal);
    assert!(!walk.blocked.contains(&at) && walk.crowded.contains(&at));
    // a body is difficult terrain, but not for one with Land's Stride
    assert!(w.walk_of(&hum).crowded.contains(&body));
    assert!(!w.walk_of(&ran).crowded.contains(&body));
}

#[test]
fn a_firearm_option_belongs_to_its_weapons_pack() {
    let dir = std::env::temp_dir().join(format!("dnd_firearm_pack_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("items")).unwrap();
    std::fs::write(dir.join("pack.toml"), "name = \"Test Firearms\"\ncampaign_off = true\n").unwrap();
    std::fs::write(dir.join("items/guns.toml"), "[[items]]\nid = \"test_boomstick\"\nname = \"Boomstick\"\nkind = \"weapon\"\nweapon = { damage = \"1d10\", damage_type = \"piercing\", category = \"martial\", kind = \"ranged\", properties = [\"ammunition\"], range = \"30/90\" }\n").unwrap();
    let w = World::new(vec![PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content"), dir.clone()]);
    let lib = &w.library;
    assert!(lib.feats.contains_key("weapon_test_boomstick"), "the weapon is offered as a proficiency");
    assert_eq!(lib.pack_of(Kind::Feat, "weapon_test_boomstick").map(|p| p.name.as_str()), Some("Test Firearms"));
    let off = lib.off_packs(&w.campaign.settings);
    assert!(lib.excluded_pack(Kind::Feat, "weapon_test_boomstick", &off).is_some(), "hidden while its pack is off");
    assert!(lib.excluded_pack(Kind::Feat, "weapon_longbow", &off).is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_crossbow_loads_once_an_action_and_a_blow_can_knock_out() {
    let mut w = world();
    hero(&mut w, "fi", &[("fighter", 5, None)]);
    wear(&mut w, "fi", &["light_crossbow", "crossbow_bolts_20", "longsword"]);
    let foes = fight(&mut w, &["fi"], &["goblin"]);
    let me = w.pc_combatant("fi").unwrap();
    let bow = attack_named(&w, "fi", "Crossbow");
    let sword = attack_named(&w, "fi", "Longsword");
    again(&mut w, &me);
    // Extra Attack gives two attacks, the loading weapon one shot
    w.pc_attack("fi", bow, &foes[0], RollMode::Normal).unwrap();
    assert!(w.pc_attack("fi", bow, &foes[0], RollMode::Normal).unwrap_err().contains("load"));
    w.pc_attack("fi", sword, &foes[0], RollMode::Normal).unwrap();
    // a new turn: loaded again
    w.next_turn();
    w.next_turn();
    again(&mut w, &me);
    w.pc_attack("fi", bow, &foes[0], RollMode::Normal).unwrap();
    // knocked out, not killed: only with a melee attack
    let ko = AttackOpts { knock_out: true, ..Default::default() };
    again(&mut w, &me);
    w.campaign.encounter.find_mut(&me).unwrap().fired.clear();
    assert!(w.pc_attack_with("fi", bow, &foes[0], RollMode::Normal, ko).unwrap_err().contains("melee"));
    let mut text = String::new();
    for _ in 0..200 {
        again(&mut w, &me);
        w.campaign.encounter.find_mut(&foes[0]).unwrap().hp = 1;
        let r = w.pc_attack_with("fi", sword, &foes[0], RollMode::Advantage, ko).unwrap();
        if r.hit == Some(true) {
            text = r.text;
            break;
        }
    }
    assert!(text.contains("knocked out"), "{text}");
    let g = w.campaign.encounter.find(&foes[0]).unwrap();
    assert!(g.hp <= 0 && !g.is_dead() && g.conditions.iter().any(|c| c == "stable") && g.conditions.iter().any(|c| c == "unconscious"));
}

#[test]
fn a_pact_weapon_is_conjured_and_strikes_twice() {
    let mut w = world();
    hero(&mut w, "wl", &[("warlock", 15, Some("fiend"))]);
    hero(&mut w, "pal", &[("fighter", 3, None)]);
    wear(&mut w, "wl", &["mace"]);
    pick(&mut w, "wl", "Pact Boon", &["pact_blade"]);
    pick(&mut w, "wl", "Eldritch Invocations", &["inv_thirsting_blade", "inv_gaze_of_two_minds", "inv_witch_sight"]);
    let foes = fight(&mut w, &["wl", "pal"], &["werewolf"]);
    let (me, pal) = (w.pc_combatant("wl").unwrap(), w.pc_combatant("pal").unwrap());
    // Pact of the Blade: the action, and a weapon in the form picked
    assert!(w.use_feature("wl", "Pact Boon: Pact of the Blade", "", 0, "longbow").is_err(), "a melee weapon");
    let r = w.use_feature("wl", "Pact Boon: Pact of the Blade", "", 0, "glaive").unwrap();
    assert!(r.text.contains("pact glaive"), "{}", r.text);
    assert!(w.campaign.encounter.find(&me).unwrap().action_used);
    let s = w.sheet("wl").unwrap();
    let glaive = attack_named(&w, "wl", "glaive");
    assert!(s.attacks[glaive].pact && s.attacks[glaive].magical && s.attacks[glaive].notes.iter().all(|n| n != "not proficient"));
    // twice with it, once with anything else
    again(&mut w, &me);
    let mace = attack_named(&w, "wl", "Mace");
    w.pc_attack("wl", glaive, &foes[0], RollMode::Normal).unwrap();
    assert!(w.pc_attack("wl", mace, &foes[0], RollMode::Normal).unwrap_err().contains("no attacks left"));
    w.pc_attack("wl", glaive, &foes[0], RollMode::Normal).unwrap();
    assert!(w.pc_attack("wl", glaive, &foes[0], RollMode::Normal).is_err());
    // another form: the first is gone; and it can be sent away
    again(&mut w, &me);
    w.use_feature("wl", "Pact Boon: Pact of the Blade", "", 0, "whip").unwrap();
    let names: Vec<String> = w.sheet("wl").unwrap().attacks.iter().map(|a| a.name.clone()).collect();
    assert!(names.iter().any(|n| n.contains("whip")) && names.iter().all(|n| !n.contains("glaive")), "{names:?}");
    again(&mut w, &me);
    w.use_feature("wl", "Pact Boon: Pact of the Blade", "", 0, "dismiss").unwrap();
    assert!(w.sheet("wl").unwrap().attacks.iter().all(|a| !a.pact));

    // it appears in an empty hand
    wear(&mut w, "wl", &["shield"]);
    again(&mut w, &me);
    assert!(w.use_feature("wl", "Pact Boon: Pact of the Blade", "", 0, "rapier").unwrap_err().contains("empty hand"));

    // Witch Sight: the werewolf is seen for what it is
    let seen = w.true_forms("wl");
    assert!(seen.iter().any(|l| l.contains("shapechanger")), "{seen:?}");
    assert!(w.true_forms("pal").is_empty());

    // Gaze of Two Minds: through a friend's senses, blind and deaf to their own
    again(&mut w, &me);
    w.use_feature("wl", "Eldritch Invocations: Gaze of Two Minds", &pal, 0, "").unwrap();
    assert!(has_effect(&w, &me, "borrowed_eyes"));
    assert!(w.campaign.character("wl").unwrap().conditions.iter().any(|c| c == "blinded"));
}
