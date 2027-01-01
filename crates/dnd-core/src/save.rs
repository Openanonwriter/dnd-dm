//! Saving and loading campaigns. A save is a folder:
//! ```text
//! saves/<campaign>/campaign.toml
//! saves/<campaign>/characters/<id>.toml
//! saves/<campaign>/maps/<id>.toml        (every map but the one in play,
//!                                         which is in campaign.toml)
//! ```
//! Everything is TOML so it can be edited by hand or kept in git.

use crate::model::{Campaign, Character, MapState};
use crate::setting::Setting;
use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

/// `<dir>/<id>.toml`, refusing an id that would leave `dir` (a separator,
/// `..`, a drive letter). Ids are made by `Character::slug` and the like, but
/// a save file or an API call could still carry anything.
fn id_file(dir: &Path, id: &str) -> Result<PathBuf> {
    let bad = id.is_empty() || id == "." || id == ".." || id.chars().any(|c| matches!(c, '/' | '\\' | ':' | '\0') || c.is_control());
    if bad {
        anyhow::bail!("not saving '{id}': that id cannot be a file name");
    }
    Ok(dir.join(format!("{id}.toml")))
}

pub fn save_character(ch: &Character, path: &Path) -> Result<()> {
    let text = toml::to_string_pretty(ch)?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, text).with_context(|| format!("writing {}", path.display()))?;
    Ok(())
}

pub fn load_character(path: &Path) -> Result<Character> {
    let text = std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    let mut ch: Character = toml::from_str(&text).with_context(|| format!("parsing {}", path.display()))?;
    if ch.id.is_empty() {
        ch.id = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    }
    Ok(ch)
}

/// Save the whole campaign into `dir`, its characters in its own
/// `characters/` folder (replacing the files there), as saves were before
/// the roster. The DM app uses `save_campaign_with_roster`.
pub fn save_campaign(camp: &mut Campaign, dir: &Path) -> Result<()> {
    camp.roster = None;
    write_campaign_and_maps(camp, dir)?;
    let chars_dir = dir.join("characters");
    std::fs::create_dir_all(&chars_dir)?;
    // remove characters that no longer exist
    if let Ok(rd) = std::fs::read_dir(&chars_dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.extension().map(|x| x == "toml").unwrap_or(false) {
                let stem = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                if !camp.characters.iter().any(|c| c.id == stem) {
                    let _ = std::fs::remove_file(&p);
                }
            }
        }
    }
    for ch in &camp.characters {
        save_character(ch, &id_file(&chars_dir, &ch.id)?)?;
    }
    Ok(())
}

/// `campaign.toml` and the maps: everything of a save but its characters.
fn write_campaign_and_maps(camp: &mut Campaign, dir: &Path) -> Result<()> {
    std::fs::create_dir_all(dir)?;
    camp.saved = chrono::Local::now().to_rfc3339();
    let text = toml::to_string_pretty(&*camp)?;
    std::fs::write(dir.join("campaign.toml"), text)?;
    let maps_dir = dir.join("maps");
    if !camp.maps.is_empty() || maps_dir.is_dir() {
        std::fs::create_dir_all(&maps_dir)?;
        if let Ok(rd) = std::fs::read_dir(&maps_dir) {
            for e in rd.flatten() {
                let p = e.path();
                let stem = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                if p.extension().map(|x| x == "toml").unwrap_or(false) && !camp.maps.iter().any(|m| m.id == stem) {
                    let _ = std::fs::remove_file(&p);
                }
            }
        }
        for m in &camp.maps {
            save_map(m, &id_file(&maps_dir, &m.id)?)?;
        }
    }
    save_guide(&camp.guide, &dir.join(crate::guide::FOLDER))
}

/// Write the guides that belong to no campaign, each in its folder.
pub fn save_guides(guides: &[crate::own_guides::OwnGuide]) -> Result<()> {
    guides.iter().try_for_each(|g| save_guide(&g.guide, &g.dir))
}

/// Write a guide in its folder, when there is anything in it. A file there that can't be
/// read is kept under another name first, so nothing the DM wrote is lost.
fn save_guide(guide: &crate::guide::Guide, folder: &Path) -> Result<()> {
    let path = folder.join("guide.toml");
    if path.exists() {
        if load_guide(&path).is_err() {
            let kept = (1..).map(|n| folder.join(format!("guide-unread-{n}.toml"))).find(|p| !p.exists()).context("no free name")?;
            std::fs::rename(&path, &kept).with_context(|| format!("renaming {}", path.display()))?;
        }
    } else if guide.is_empty() {
        return Ok(());
    }
    write_if_changed(&path, &toml::to_string_pretty(guide)?)
}

fn load_guide(path: &Path) -> Result<crate::guide::Guide> {
    let text = std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    let mut g: crate::guide::Guide = toml::from_str(&text).with_context(|| format!("parsing {}", path.display()))?;
    g.normalize();
    Ok(g)
}

pub fn save_map(map: &MapState, path: &Path) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, toml::to_string_pretty(map)?).with_context(|| format!("writing {}", path.display()))?;
    Ok(())
}

pub fn load_map(path: &Path) -> Result<MapState> {
    let text = std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    let mut m: MapState = toml::from_str(&text).with_context(|| format!("parsing {}", path.display()))?;
    m.id = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    m.normalize();
    Ok(m)
}

pub fn load_campaign(dir: &Path) -> Result<Campaign> {
    let text = std::fs::read_to_string(dir.join("campaign.toml")).with_context(|| format!("reading {}", dir.display()))?;
    let mut camp: Campaign = toml::from_str(&text).context("parsing campaign.toml")?;
    let chars_dir = dir.join("characters");
    // a save that uses the shared roster keeps no characters of its own
    if camp.roster.is_none() && chars_dir.is_dir() {
        let mut paths: Vec<PathBuf> = std::fs::read_dir(&chars_dir)?
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().map(|x| x == "toml").unwrap_or(false))
            .collect();
        paths.sort();
        for p in paths {
            match load_character(&p) {
                Ok(ch) => camp.characters.push(ch),
                Err(e) => camp.log(format!("failed to load {}: {e:#}", p.display())),
            }
        }
    }
    camp.notes_to_session();
    camp.map.normalize();
    let maps_dir = dir.join("maps");
    if maps_dir.is_dir() {
        let mut paths: Vec<PathBuf> = std::fs::read_dir(&maps_dir)?.flatten().map(|e| e.path()).filter(|p| p.extension().map(|x| x == "toml").unwrap_or(false)).collect();
        paths.sort();
        for p in paths {
            match load_map(&p) {
                Ok(m) if m.id != camp.map.id => camp.maps.push(m),
                Ok(_) => {}
                Err(e) => camp.log(format!("failed to load {}: {e:#}", p.display())),
            }
        }
    }
    let guide = dir.join(crate::guide::FOLDER).join("guide.toml");
    if guide.exists() {
        match load_guide(&guide) {
            Ok(g) => camp.guide = g,
            Err(e) => camp.log(format!("the campaign guide can't be read, and is kept as it is: {e:#}")),
        }
    }
    if camp.map.id.is_empty() {
        camp.map.id = camp.unique_map_id(&camp.map.name.clone());
    }
    Ok(camp)
}

// ---------------------------------------------------------------- the roster
//
// Every character is saved once, in a roster folder beside `saves/`
// (`characters/<id>.toml`), whether or not a campaign uses it. A campaign
// lists the ones it uses (`Campaign::roster`); a character in two campaigns
// is the same character in both.

/// Where a roster character is saved.
pub fn roster_path(roster_dir: &Path, id: &str) -> PathBuf {
    roster_dir.join(format!("{id}.toml"))
}

/// Every character in the roster folder, by name. A file that doesn't
/// load is left out (and left alone).
pub fn load_roster(roster_dir: &Path) -> Vec<Character> {
    let Ok(rd) = std::fs::read_dir(roster_dir) else { return Vec::new() };
    let mut chars: Vec<Character> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().map(|x| x == "toml").unwrap_or(false)).filter_map(|p| load_character(&p).ok()).collect();
    chars.sort_by_key(|c| c.name.to_lowercase());
    chars
}

/// Write characters into the roster folder. A file that already says the
/// same is not written again.
pub fn save_roster(chars: &[Character], roster_dir: &Path) -> Result<()> {
    std::fs::create_dir_all(roster_dir)?;
    for ch in chars {
        let text = toml::to_string_pretty(ch)?;
        let path = roster_path(roster_dir, &ch.id);
        if std::fs::read_to_string(&path).ok().as_deref() != Some(text.as_str()) {
            std::fs::write(&path, text).with_context(|| format!("writing {}", path.display()))?;
        }
    }
    Ok(())
}

/// Take a character out of the roster for good (every campaign loses it).
pub fn delete_roster_character(roster_dir: &Path, id: &str) -> Result<()> {
    let path = roster_path(roster_dir, id);
    if path.exists() {
        std::fs::remove_file(&path).with_context(|| format!("deleting {}", path.display()))?;
    }
    Ok(())
}

/// Save the campaign into `dir` and its characters into the roster folder.
/// A save from before the roster moves its characters there the first time;
/// one whose id a different roster character has already gets a new id.
/// Its old `characters/` folder is kept, renamed `characters-before-roster/`.
pub fn save_campaign_with_roster(camp: &mut Campaign, dir: &Path, roster_dir: &Path) -> Result<()> {
    if camp.roster.is_none() {
        let ids: Vec<String> = camp.characters.iter().map(|c| c.id.clone()).collect();
        for id in ids {
            let Some(ch) = camp.character(&id) else { continue };
            let text = toml::to_string_pretty(ch)?;
            let path = roster_path(roster_dir, &id);
            if path.exists() && std::fs::read_to_string(&path).ok().as_deref() != Some(text.as_str()) {
                let mut n = 2;
                let mut new = format!("{id}_{n}");
                while roster_path(roster_dir, &new).exists() || camp.character(&new).is_some() {
                    n += 1;
                    new = format!("{id}_{n}");
                }
                camp.rename_character(&id, &new);
                camp.log(format!("character '{id}' is '{new}' in the roster (another character there has its id)"));
            }
        }
    }
    camp.roster = Some(camp.characters.iter().map(|c| c.id.clone()).collect());
    save_roster(&camp.characters, roster_dir)?;
    write_campaign_and_maps(camp, dir)?;
    let old = dir.join("characters");
    let kept = dir.join("characters-before-roster");
    if old.is_dir() && !kept.exists() {
        std::fs::rename(&old, &kept).with_context(|| format!("renaming {}", old.display()))?;
    }
    Ok(())
}

/// Move an old save's characters into the roster (as
/// `save_campaign_with_roster` does), keeping when it was last saved.
/// False when the save uses the roster already.
pub fn move_to_roster(dir: &Path, roster_dir: &Path) -> Result<bool> {
    let mut camp = load_campaign(dir)?;
    if camp.roster.is_some() {
        return Ok(false);
    }
    let saved = camp.saved.clone();
    save_campaign_with_roster(&mut camp, dir, roster_dir)?;
    camp.saved = saved;
    std::fs::write(dir.join("campaign.toml"), toml::to_string_pretty(&camp)?)?;
    Ok(true)
}

/// Load a campaign with its characters, from the roster folder (or, for a
/// save from before the roster, from its own folder).
pub fn load_campaign_with_roster(dir: &Path, roster_dir: &Path) -> Result<Campaign> {
    let mut camp = load_campaign(dir)?;
    if let Some(ids) = camp.roster.clone() {
        for id in ids {
            match load_character(&roster_path(roster_dir, &id)) {
                Ok(ch) => camp.characters.push(ch),
                Err(e) => camp.log(format!("character '{id}' is not in the roster any more: {e:#}")),
            }
        }
    }
    Ok(camp)
}

/// Campaign folders under `saves_dir`, newest first.
pub fn list_campaigns(saves_dir: &Path) -> Vec<(String, PathBuf, String)> {
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir(saves_dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.join("campaign.toml").is_file() {
                let name = p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                let saved = std::fs::read_to_string(p.join("campaign.toml"))
                    .ok()
                    .and_then(|t| toml::from_str::<Campaign>(&t).ok())
                    .map(|c| c.saved)
                    .unwrap_or_default();
                out.push((name, p, saved));
            }
        }
    }
    out.sort_by(|a, b| b.2.cmp(&a.2));
    out
}

// ---- settings ------------------------------------------------------------

/// Write `text` to `path` unless the file already says exactly that, so an
/// autosave doesn't touch setting files nobody changed.
fn write_if_changed(path: &Path, text: &str) -> Result<()> {
    if std::fs::read_to_string(path).map(|t| t == text).unwrap_or(false) {
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, text).with_context(|| format!("writing {}", path.display()))
}

#[derive(serde::Serialize, serde::Deserialize, Default)]
struct EntitiesFile {
    #[serde(default)]
    entities: Vec<crate::setting::Entity>,
}

#[derive(serde::Serialize, serde::Deserialize, Default)]
struct TimelineFile {
    #[serde(default)]
    events: Vec<crate::setting::TimelineEvent>,
}

#[derive(serde::Serialize, serde::Deserialize, Default)]
struct CampaignsFile {
    #[serde(default)]
    campaigns: Vec<crate::sessions::CampaignRecord>,
}

/// Save a setting into its folder: `setting.toml`, `entities.toml`,
/// `timeline.toml`, `campaigns.toml` and `maps/<id>.toml`. Map pictures are left alone.
pub fn save_setting(s: &Setting, dir: &Path) -> Result<()> {
    std::fs::create_dir_all(dir)?;
    write_if_changed(&dir.join("setting.toml"), &toml::to_string_pretty(s)?)?;
    let entities = dir.join("entities.toml");
    if !s.entities.is_empty() || entities.is_file() {
        write_if_changed(&entities, &toml::to_string_pretty(&EntitiesFile { entities: s.entities.clone() })?)?;
    }
    let timeline = dir.join("timeline.toml");
    if !s.timeline.is_empty() || timeline.is_file() {
        let mut events = s.timeline.clone();
        events.sort_by_key(|e| s.calendar.ordinal(&e.date));
        write_if_changed(&timeline, &toml::to_string_pretty(&TimelineFile { events })?)?;
    }
    let campaigns = dir.join("campaigns.toml");
    if !s.campaigns.is_empty() || campaigns.is_file() {
        write_if_changed(&campaigns, &toml::to_string_pretty(&CampaignsFile { campaigns: s.campaigns.clone() })?)?;
    }
    let maps_dir = dir.join("maps");
    if !s.maps.is_empty() || maps_dir.is_dir() {
        std::fs::create_dir_all(&maps_dir)?;
        if let Ok(rd) = std::fs::read_dir(&maps_dir) {
            for e in rd.flatten() {
                let p = e.path();
                let stem = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                if p.extension().map(|x| x == "toml").unwrap_or(false) && !s.maps.iter().any(|m| m.id == stem) {
                    let _ = std::fs::remove_file(&p);
                }
            }
        }
        for m in &s.maps {
            write_if_changed(&id_file(&maps_dir, &m.id)?, &toml::to_string_pretty(m)?)?;
        }
    }
    Ok(())
}

pub fn load_setting(dir: &Path) -> Result<Setting> {
    let path = dir.join("setting.toml");
    let text = std::fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
    let mut s: Setting = toml::from_str(&text).with_context(|| format!("parsing {}", path.display()))?;
    s.id = dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let entities = dir.join("entities.toml");
    if entities.is_file() {
        let text = std::fs::read_to_string(&entities)?;
        s.entities = toml::from_str::<EntitiesFile>(&text).with_context(|| format!("parsing {}", entities.display()))?.entities;
    }
    let timeline = dir.join("timeline.toml");
    if timeline.is_file() {
        let text = std::fs::read_to_string(&timeline)?;
        s.timeline = toml::from_str::<TimelineFile>(&text).with_context(|| format!("parsing {}", timeline.display()))?.events;
    }
    let campaigns = dir.join("campaigns.toml");
    if campaigns.is_file() {
        let text = std::fs::read_to_string(&campaigns)?;
        s.campaigns = toml::from_str::<CampaignsFile>(&text).with_context(|| format!("parsing {}", campaigns.display()))?.campaigns;
    }
    let maps_dir = dir.join("maps");
    if maps_dir.is_dir() {
        let mut paths: Vec<PathBuf> = std::fs::read_dir(&maps_dir)?.flatten().map(|e| e.path()).filter(|p| p.extension().map(|x| x == "toml").unwrap_or(false)).collect();
        paths.sort();
        for p in paths {
            let text = std::fs::read_to_string(&p)?;
            let mut m: crate::setting::SettingMap = toml::from_str(&text).with_context(|| format!("parsing {}", p.display()))?;
            m.id = p.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            s.maps.push(m);
        }
    }
    Ok(s)
}

/// Setting folders under `dir` as (id, name), by name.
pub fn list_settings(dir: &Path) -> Vec<(String, String)> {
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            let file = p.join("setting.toml");
            if file.is_file() {
                let id = p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                let name = std::fs::read_to_string(&file).ok().and_then(|t| toml::from_str::<Setting>(&t).ok()).map(|s| s.name).filter(|n| !n.is_empty()).unwrap_or_else(|| id.clone());
                out.push((id, name));
            }
        }
    }
    out.sort_by_key(|a| a.1.to_lowercase());
    out
}

/// Copy a setting folder, pictures and all, to `to` (which must not exist).
pub fn copy_setting(from: &Path, to: &Path) -> Result<()> {
    if to.exists() {
        anyhow::bail!("{} already exists", to.display());
    }
    fn copy(from: &Path, to: &Path) -> Result<()> {
        std::fs::create_dir_all(to)?;
        for e in std::fs::read_dir(from)?.flatten() {
            let p = e.path();
            let dest = to.join(e.file_name());
            if p.is_dir() {
                copy(&p, &dest)?;
            } else {
                std::fs::copy(&p, &dest).with_context(|| format!("copying {}", p.display()))?;
            }
        }
        Ok(())
    }
    copy(from, to)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;

    #[test]
    fn the_guide_is_kept_and_never_written_over_unread() {
        let dir = std::env::temp_dir().join(format!("dnd-dm-guide-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut camp = Campaign::new("Mud");
        save_campaign(&mut camp, &dir).unwrap();
        assert!(!dir.join("guide").exists(), "no guide, no folder");
        let id = camp.guide.add_chapter("The Mill");
        camp.guide.pages[0].text = "It \"creaks\".\n\n> Aloud \\ here".into();
        save_campaign(&mut camp, &dir).unwrap();
        assert_eq!(load_campaign(&dir).unwrap().guide, camp.guide);
        camp.guide.remove(&id);
        save_campaign(&mut camp, &dir).unwrap();
        assert!(load_campaign(&dir).unwrap().guide.is_empty(), "the last page can go");
        let file = dir.join("guide").join("guide.toml");
        std::fs::write(&file, "title = oops").unwrap();
        let mut again = load_campaign(&dir).unwrap();
        save_campaign(&mut again, &dir).unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("guide").join("guide-unread-1.toml")).unwrap(), "title = oops");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn an_id_that_would_leave_the_save_folder_is_not_written() {
        let dir = std::env::temp_dir().join(format!("dnd-dm-test-escape-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let camp_dir = dir.join("camp");
        for bad in ["../escaped", "../../escaped", "/tmp/escaped", "a/b", "a\\b", "c:escaped", "..", ""] {
            let mut camp = Campaign::new("Test");
            camp.characters.push(Character::new(bad, "Bad"));
            assert!(save_campaign(&mut camp, &camp_dir).is_err(), "{bad:?}");
        }
        assert!(!dir.join("escaped.toml").exists() && !camp_dir.join("escaped.toml").exists());
        assert_eq!(id_file(&camp_dir, "thia_moonwhisper").unwrap(), camp_dir.join("thia_moonwhisper.toml"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn roundtrip() {
        let dir = std::env::temp_dir().join(format!("dnd-dm-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut camp = Campaign::new("Test");
        let mut ch = Character::new("ann", "Ann");
        ch.classes.push(ClassLevel { class: "wizard".into(), level: 2, ..Default::default() });
        ch.modifiers.push(Modifier::new("ac", ModOp::Add, "1"));
        camp.characters.push(ch);
        camp.encounter.combatants.push(Combatant { id: "gob".into(), name: "Goblin".into(), hp: 7, hp_max: 7, pos: Some(crate::grid::Pos::new(1, 2)), ..Default::default() });
        camp.log("hello");
        // two maps: the party is in the cellar, the goblin waits there when they leave
        camp.map.name = "Cellar".into();
        camp.map.set_tile(0, 0, tile::ROCK);
        camp.encounter.combatants.push(Combatant { id: "ann".into(), name: "Ann".into(), kind: CombatantKind::Pc { id: "ann".into() }, pos: Some(crate::grid::Pos::new(3, 3)), ..Default::default() });
        let mut woods = MapState::new("Dark Woods", 12, 10);
        woods.start = Some(crate::grid::Pos::new(2, 2));
        let woods_id = camp.add_map(woods);
        assert_eq!(woods_id, "dark_woods");
        save_campaign(&mut camp, &dir).unwrap();
        assert!(dir.join("maps/dark_woods.toml").is_file());
        let mut loaded = load_campaign(&dir).unwrap();
        assert_eq!(loaded.map.id, "cellar");
        assert_eq!(loaded.maps.len(), 1);
        assert!(loaded.switch_map("dark_woods", |_| 1));
        assert_eq!(loaded.map.name, "Dark Woods");
        assert_eq!(loaded.encounter.combatants.len(), 1, "only the player character travels");
        assert_eq!(loaded.encounter.combatants[0].pos, Some(crate::grid::Pos::new(2, 2)));
        assert_eq!(loaded.maps[0].parked.len(), 1, "the goblin stays in the cellar");
        save_campaign(&mut loaded, &dir).unwrap();
        assert!(dir.join("maps/cellar.toml").is_file() && !dir.join("maps/dark_woods.toml").exists());
        let mut loaded = load_campaign(&dir).unwrap();
        assert!(loaded.switch_map("cellar", |_| 1));
        assert!(loaded.map.solid(0, 0));
        assert_eq!(loaded.name, "Test");
        assert_eq!(loaded.characters.len(), 1);
        assert_eq!(loaded.characters[0].classes[0].level, 2);
        assert_eq!(loaded.encounter.find("gob").unwrap().pos, Some(crate::grid::Pos::new(1, 2)));
        assert!(loaded.log.iter().any(|l| l.text == "hello"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_setting_round_trips_through_its_folder() {
        use crate::setting::*;
        let root = std::env::temp_dir().join(format!("dnd-dm-setting-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let dir = root.join("ashen-reach");
        let mut s = Setting::new("The Ashen Reach");
        s.terms.session = "Chapter".into();
        s.entities.push(Entity { id: "npc-varra".into(), kind: "npc".into(), name: "Captain Varra Holt".into(), visibility: Visibility::Lore, ..Default::default() });
        let late = s.calendar.first_day(1042);
        let early = s.calendar.first_day(1);
        s.timeline.push(TimelineEvent { id: "late".into(), title: "Late".into(), date: late, kind: "planned".into(), visibility: Visibility::Dm, campaign: "webb".into(), session: None, entities: vec![], description: String::new(), audio: Vec::new() });
        s.timeline.push(TimelineEvent { id: "early".into(), title: "Early".into(), date: early, kind: "history".into(), visibility: Visibility::Lore, campaign: String::new(), session: None, entities: vec![], description: String::new(), audio: Vec::new() });
        s.maps.push(SettingMap { id: "reach".into(), name: "The Reach".into(), image: "maps/reach.png".into(), ..Default::default() });
        s.campaigns.push(crate::sessions::CampaignRecord { id: "webb".into(), name: "Webb".into(), sessions: vec![crate::sessions::SessionRecord { number: 1, notes: "Two\nlines.".into(), date: Some(s.calendar.first_day(2)), ..Default::default() }] });
        save_setting(&s, &dir).unwrap();
        std::fs::write(dir.join("maps/reach.png"), b"picture").unwrap();
        let loaded = load_setting(&dir).unwrap();
        assert_eq!(loaded.id, "ashen-reach");
        assert_eq!(loaded.terms.session, "Chapter");
        assert_eq!(loaded.entities, s.entities);
        assert_eq!(loaded.campaigns, s.campaigns);
        assert_eq!(loaded.timeline.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), ["early", "late"], "saved in date order");
        assert_eq!(loaded.maps[0].id, "reach");
        assert_eq!(list_settings(&root), vec![("ashen-reach".to_string(), "The Ashen Reach".to_string())]);
        copy_setting(&dir, &root.join("ashen-reach-2")).unwrap();
        assert!(root.join("ashen-reach-2/maps/reach.png").is_file());
        assert!(copy_setting(&dir, &root.join("ashen-reach-2")).is_err());
        let _ = std::fs::remove_dir_all(&root);
    }
}
