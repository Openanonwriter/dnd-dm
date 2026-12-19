//! The shared roster of characters: every character saved once, in a folder
//! beside the saves, whether or not a campaign uses it.

use dnd_core::{save, Campaign, Character, World};
use std::path::PathBuf;

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("dnd-roster-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

#[test]
fn an_old_save_moves_its_characters_into_the_roster() {
    let root = temp("move");
    let (saves, roster) = (root.join("saves"), root.join("characters"));

    // a save from before the roster, with its characters in its own folder
    let mut camp = Campaign::new("Old Game");
    camp.characters.push(Character::new("borin", "Borin"));
    camp.characters.push(Character::new("mist", "Mist"));
    camp.register_device("phone", "Pat");
    assert!(camp.assign_device("phone", Some("borin")));
    save::save_campaign(&mut camp, &saves.join("old")).unwrap();

    // the roster already has a different Borin
    save::save_roster(&[Character::new("borin", "Borin the Other")], &roster).unwrap();

    let mut camp = save::load_campaign_with_roster(&saves.join("old"), &roster).unwrap();
    assert_eq!(camp.characters.len(), 2, "an old save still loads its own characters");
    save::save_campaign_with_roster(&mut camp, &saves.join("old"), &roster).unwrap();

    // ours got a new id, and the phone that plays it follows
    assert_eq!(camp.roster.as_deref(), Some(&["borin_2".to_string(), "mist".to_string()][..]));
    assert_eq!(camp.device("phone").unwrap().character, "borin_2");
    assert!(saves.join("old/characters-before-roster").is_dir(), "the old folder is kept, renamed");
    assert!(!saves.join("old/characters").exists());
    let names: Vec<String> = save::load_roster(&roster).into_iter().map(|c| c.name).collect();
    assert_eq!(names, ["Borin", "Borin the Other", "Mist"]);

    let again = save::load_campaign_with_roster(&saves.join("old"), &roster).unwrap();
    let ids: Vec<&str> = again.characters.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(ids, ["borin_2", "mist"]);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_character_in_two_campaigns_is_one_character() {
    let root = temp("shared");
    let (saves, roster) = (root.join("saves"), root.join("characters"));
    let mut world = World::default();
    world.set_roster(vec![Character::new("thia", "Thia")]);

    // campaign A takes Thia and she levels up there
    world.replace_campaign(Campaign::new("A"));
    assert!(world.join_campaign("thia"));
    world.campaign.character_mut("thia").unwrap().xp = 900;
    save::save_campaign_with_roster(&mut world.campaign, &saves.join("a"), &roster).unwrap();

    // campaign B takes her too and sees the same Thia
    world.replace_campaign(Campaign::new("B"));
    assert!(world.campaign.characters.is_empty() && world.roster.len() == 1, "Thia went back to the roster");
    assert!(world.join_campaign("thia"));
    assert_eq!(world.campaign.character("thia").unwrap().xp, 900);
    world.campaign.character_mut("thia").unwrap().xp = 2700;
    save::save_campaign_with_roster(&mut world.campaign, &saves.join("b"), &roster).unwrap();

    // loading A again: her file says what B did
    let a = save::load_campaign_with_roster(&saves.join("a"), &roster).unwrap();
    assert_eq!(a.character("thia").unwrap().xp, 2700);

    // switching back keeps the copy in memory, which may be newer than its file
    world.campaign.character_mut("thia").unwrap().hp.current = 3;
    world.replace_campaign(a);
    assert_eq!(world.campaign.character("thia").unwrap().hp.current, 3);
    assert!(world.roster.is_empty());

    // leaving the campaign keeps her in the roster
    assert!(world.leave_campaign("thia"));
    assert_eq!(world.roster.len(), 1);
    assert_eq!(world.unique_character_id("Thia"), "thia_2");
    let _ = std::fs::remove_dir_all(&root);
}
