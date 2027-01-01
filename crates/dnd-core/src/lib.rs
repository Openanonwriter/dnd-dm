//! # dnd-core
//!
//! Rules engine and data model for the dnd-dm suite. Everything a human can
//! author lives in TOML (see `docs/CONTENT_FORMAT.md`); this crate loads it,
//! derives character sheets, rolls dice, measures distances on a grid and
//! saves whole game states.
//!
//! The crate is UI-free so the same code backs the Windows DM app, the LAN
//! server and (later) the Android player app.

pub mod abr;
pub mod api;
pub mod asks;
pub mod messages;
pub mod campaign_files;
pub mod journal;
pub mod builder;
pub mod action_economy;
pub mod classic_sheet;
pub mod export;
pub mod creature_actions;
pub mod creature_book;
pub mod creature_lairs;
pub mod creature_links;
pub mod creature_ties;
pub mod creature_list;
pub mod creature_lore;
pub mod creature_numbers;
pub mod creature_slots;
pub mod creature_summons;
pub mod calling;
pub mod companions;
pub mod creature_templates;
pub mod creature_traits;
pub mod describe;
pub mod difficulty;
pub mod drawing;
pub mod expr;
pub mod glossary;
pub mod grid;
pub mod levelup;
pub mod scenes;
pub mod library;
pub mod lingering;
pub mod sight;
pub mod wikilinks;
pub mod works_with;
pub mod mapgen;
pub mod model;
pub mod play;
pub mod range;
pub mod requirements;
pub mod rng;
pub mod save;
pub mod sessions;
pub mod setting;
pub mod sheet;
pub mod spell_list;
pub mod spellfx;
pub mod spell_effects;
pub mod tactics;
pub mod feature_effects;
pub mod feature_review;
pub mod features;
pub mod item_use;
pub mod class_features;
pub mod counter;
pub mod scrolls;
pub mod wilds;
pub mod class_options;
pub mod shapes;
pub mod wild_shape;
pub mod areas;
pub mod components;
pub mod conditions;
pub mod grapple;
pub mod creature_riders;
pub mod swallow;
pub mod rage;
pub mod turn_budget;
pub mod unseen;
pub mod pacts;
pub mod passives;
pub mod table_map;
pub mod tarot;
pub mod treasure;
pub mod traps;
pub mod weather;
pub mod downtime;
pub mod item_magic;
pub mod item_power;
pub mod higher_start;
pub mod loyalty;
pub mod sidekicks;
pub mod xp_box;
pub mod guide;
pub mod own_guides;
pub mod modules;
pub mod sidekick_play;
pub mod optional_rules;
pub mod tools;
pub mod triggers;
pub mod rule_book;
pub mod attunement;
pub mod odds;
pub mod book_maps;
pub mod book_sheet;
pub mod encounter_cards;
pub mod fateweaving;
pub mod find;
pub mod paint;
pub mod portraits;
pub mod stl;
pub mod tokens;
pub mod audio;
pub mod soundboard;
pub mod view;
pub mod voices;
pub mod vision;

pub use library::Library;
pub use model::*;
pub use rng::Rng;
pub use sheet::{derive, Sheet};

/// The attribution statement Wizards of the Coast asks for, word for word
/// from the legal page of the SRD 5.1. The base pack (`content/`) uses
/// material from it alone, so anything that ships it shows this, and no other
/// attribution to Wizards. `content/pack.toml` carries the same text (a test
/// keeps them equal).
pub const SRD_ATTRIBUTION: &str = "This work includes material taken from the System Reference Document 5.1 (“SRD 5.1”) by Wizards of the Coast LLC and available at https://dnd.wizards.com/resources/systems-reference-document. The SRD 5.1 is licensed under the Creative Commons Attribution 4.0 International License available at https://creativecommons.org/licenses/by/4.0/legalcode.";

/// Everything the DM app and the server share: loaded content plus the
/// current campaign.
#[derive(Debug, Default)]
pub struct World {
    pub library: Library,
    pub campaign: Campaign,
    /// The setting the campaign is played in, if any (`Campaign::setting`).
    pub setting: Option<setting::Setting>,
    pub content_dirs: Vec<std::path::PathBuf>,
    pub rng: Rng,
    /// Incremented on every change so clients can poll cheaply.
    pub revision: u64,
    /// When each player device last talked to the server (not saved).
    pub presence: std::collections::HashMap<String, std::time::Instant>,
    /// The characters in the shared roster that aren't in this campaign
    /// (`save::load_roster`), by name. The DM app shows and edits them; the
    /// server and the players only see the campaign's own.
    pub roster: Vec<Character>,
    /// A picture the DM is showing the players (not saved).
    pub shown: Option<Shown>,
    /// The campaign's save folder, where pictures dropped on the Map screen
    /// are kept (`maps/pictures/`), when the app knows it (not saved).
    pub save_dir: Option<std::path::PathBuf>,
    /// Where the characters' photos are kept, when the app knows it (not
    /// saved; see [`portraits`]).
    pub portraits_dir: Option<std::path::PathBuf>,
    /// The folder the settings are in, when the app knows it (not saved):
    /// pictures shared with players come from it.
    pub settings_dir: Option<std::path::PathBuf>,
    /// The DM's guides that belong to no campaign (each saved in a folder of
    /// its own), and the folder they are in (see [`own_guides`]).
    pub guides: Vec<own_guides::OwnGuide>,
    pub guides_dir: Option<std::path::PathBuf>,
    /// The folder of the guide in hand, while it isn't the campaign's.
    pub guide_folder: Option<std::path::PathBuf>,
    /// A setting other than the open one, read for a guide that is for it.
    pub other_setting: Option<(String, Option<setting::Setting>)>,
    /// The spells that just went off, for the apps to animate (not saved;
    /// see [`spellfx`]).
    pub effects: Vec<spellfx::Shot>,
    /// The damage being dealt is a critical hit's (Undead Fortitude).
    pub crit_now: bool,
    /// The weapon striking now is silvered or adamantine ("silvered", "adamantine"; empty: neither).
    pub metal_now: String,
    /// What is dealing damage now is a spell.
    pub spell_now: bool,
    /// The attack being made is an opportunity attack (Escape the Horde).
    pub opportunity_now: bool,
    /// Who is dealing damage now is of good alignment (a rakshasa's weakness).
    pub good_now: bool,
    /// A spell being cast that may still be countered (see [`counter`]).
    pub held_cast: Option<counter::HeldCast>,
    /// 0: a casting may be held; 1: it goes through; 2: it was countered.
    pub cast_gate: u8,
    /// The spell cast last and the slot it was cast with: what it leaves
    /// on creatures remembers that level (Dispel Magic).
    pub cast_level: (String, u32),
}

/// A picture the DM shows the table: an NPC's portrait, a handout.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Shown {
    /// Goes up with every picture shown, so a player's app knows a new one.
    pub seq: u64,
    pub title: String,
    pub path: std::path::PathBuf,
}

/// What happens to the current encounter when a future one takes its place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Now {
    /// It is put away with the future ones.
    Shelve,
    /// The new one is added to it.
    Join,
    /// It is thrown away.
    Clear,
}

impl World {
    /// The file of a map's picture, if it has one that can be found.
    pub fn map_picture(&self, map: &crate::model::MapState) -> Option<std::path::PathBuf> {
        self.picture_file(&map.image)
    }

    /// The file a map's `image` names: a picture in the campaign's `maps/`
    /// folder (`pictures/cellar.jpg`, as the Map screen copies them), a
    /// full path, or the file name of a book map's picture.
    pub fn picture_file(&self, image: &str) -> Option<std::path::PathBuf> {
        let rel = std::path::Path::new(image);
        if !image.trim().is_empty() && rel.is_relative() && rel.components().all(|c| matches!(c, std::path::Component::Normal(_))) {
            if let Some(p) = self.save_dir.as_ref().map(|d| d.join("maps").join(rel)).filter(|p| p.is_file()) {
                return Some(p);
            }
        }
        book_maps::resolve(image, &self.library.maps)
    }

    /// The STL of a combatant's model: its character's own, or the one its
    /// kind of creature has (beside the creature's file). None without one.
    pub fn model_of(&self, c: &crate::model::Combatant) -> Option<std::path::PathBuf> {
        self.model3d_of(c).map(|(p, _)| p)
    }

    /// The same, with how the model is stood up and turned.
    pub fn model3d_of(&self, c: &crate::model::Combatant) -> Option<(std::path::PathBuf, crate::model::Model3d)> {
        use crate::model::CombatantKind;
        match &c.kind {
            CombatantKind::Pc { id } => {
                let ch = self.campaign.character(id)?;
                Some((self.model_path(ch)?, ch.model.clone()))
            }
            CombatantKind::Creature { template } => {
                let cr = self.library.creatures.get(template)?;
                Some((cr.model.path(self.library.source_of(Kind::Creature, template)?.parent()?)?, cr.model.clone()))
            }
            CombatantKind::Custom => None,
        }
    }

    /// The models of everything standing on the map, once each, while the
    /// campaign shows models as tokens: for the DM app to make their facing
    /// pictures.
    pub fn models_on_map(&self) -> Vec<(std::path::PathBuf, crate::model::Model3d)> {
        if !self.campaign.settings.model_tokens {
            return Vec::new();
        }
        let mut out: Vec<(std::path::PathBuf, crate::model::Model3d)> = Vec::new();
        for c in self.campaign.encounter.combatants.iter().filter(|c| c.pos.is_some()) {
            if let Some(m) = self.model3d_of(c).filter(|m| !out.iter().any(|o| o.0 == m.0)) {
                out.push(m);
            }
        }
        out
    }

    /// The facing pictures of the token `id` (a combatant's id) on the map.
    pub fn facings_of_token(&self, id: &str) -> Option<std::path::PathBuf> {
        self.facings_of(self.campaign.encounter.combatants.iter().find(|c| c.id == id)?)
    }

    /// The facing pictures a combatant stands on the map as, once the DM app
    /// has made them and while the campaign shows models as tokens.
    pub fn facings_of(&self, c: &crate::model::Combatant) -> Option<std::path::PathBuf> {
        if !self.campaign.settings.model_tokens {
            return None;
        }
        let p = paint::facings_for(&self.model_of(c)?);
        p.is_file().then_some(p)
    }

    /// The token picture a combatant is drawn with: the DM's choice, else the
    /// one matching its creature or name in the campaign's token style (the
    /// other kind when that is all there is). None: a drawn figure.
    pub fn token_of(&self, c: &crate::model::Combatant) -> Option<&tokens::Token> {
        use crate::model::{CombatantKind, TokenStyle};
        match &c.token {
            Some(id) if id.is_empty() => return None,
            Some(id) => return self.library.tokens.get(id),
            None => {}
        }
        let kind = match self.campaign.settings.token_style {
            TokenStyle::Figures => return None,
            TokenStyle::Circle => tokens::TokenKind::Circle,
            TokenStyle::TopDown => tokens::TokenKind::TopDown,
        };
        let mut keys = Vec::new();
        match &c.kind {
            CombatantKind::Creature { template } => {
                keys.push(template.clone());
                if let Some(cr) = self.library.creatures.get(template) {
                    keys.push(cr.name.clone());
                }
            }
            CombatantKind::Pc { id } => {
                if let Some(ch) = self.campaign.character(id) {
                    keys.push(ch.name.clone());
                }
            }
            CombatantKind::Custom => {}
        }
        keys.push(c.name.clone());
        // "Bat Hound 2": the second of them
        let unnumbered = c.name.trim_end_matches(|ch: char| ch.is_ascii_digit() || ch == ' ' || ch == '#').to_string();
        keys.push(unnumbered);
        tokens::find(self.library.tokens.values(), &keys, kind)
    }

    /// Show the players a picture (or stop, with None).
    pub fn show_picture(&mut self, picture: Option<(String, std::path::PathBuf)>) {
        let seq = self.shown.as_ref().map(|s| s.seq).unwrap_or(0) + 1;
        self.shown = picture.map(|(title, path)| Shown { seq, title, path });
        self.touch();
    }
}

/// A device counts as connected if it checked in this recently.
pub const PRESENCE_WINDOW: std::time::Duration = std::time::Duration::from_secs(45);

impl World {
    pub fn new(content_dirs: Vec<std::path::PathBuf>) -> Self {
        let library = Library::load_packs(&content_dirs);
        Self { library, campaign: Campaign::new("New Campaign"), setting: None, content_dirs, rng: Rng::from_time(), revision: 1, metal_now: String::new(), spell_now: false, opportunity_now: false, good_now: false, presence: Default::default(), roster: Vec::new(), shown: None, save_dir: None, portraits_dir: None, settings_dir: None, guides: Vec::new(), guides_dir: None, guide_folder: None, other_setting: None, effects: Vec::new(), crit_now: false, held_cast: None, cast_gate: 0, cast_level: (String::new(), 0) }
    }

    /// Note that a player device is alive right now.
    pub fn seen(&mut self, device_id: &str) {
        self.presence.insert(device_id.to_string(), std::time::Instant::now());
    }

    pub fn device_online(&self, device_id: &str) -> bool {
        self.presence.get(device_id).map(|t| t.elapsed() < PRESENCE_WINDOW).unwrap_or(false)
    }

    pub fn reload_content(&mut self) {
        self.library = Library::load_packs(&self.content_dirs);
        self.know_called();
        self.rebuild_sidekicks();
        self.touch();
    }

    pub fn touch(&mut self) {
        self.settle_death_saves();
        self.settle_shapes();
        self.settle_grapples();
        self.settle_swallowed();
        self.settle_desk();
        self.settle_spells();
        self.settle_auras();
        self.settle_conditions();
        self.settle_effects();
        self.settle_sidekicks();
        self.settle_companions();
        self.revision += 1;
    }

    pub fn sheet(&self, character_id: &str) -> Option<Sheet> {
        self.character_anywhere(character_id).map(|c| {
            let mut s = derive(c, &self.library);
            // the variant encumbrance rule is the campaign's to turn on
            if self.campaign.settings.variant_encumbrance {
                crate::item_use::variant_encumbrance(&mut s);
            }
            s
        })
    }

    /// A character of the campaign, or else of the roster.
    pub fn character_anywhere(&self, id: &str) -> Option<&Character> {
        self.campaign.character(id).or_else(|| self.roster.iter().find(|c| c.id == id))
    }

    pub fn character_anywhere_mut(&mut self, id: &str) -> Option<&mut Character> {
        match self.campaign.characters.iter().position(|c| c.id == id) {
            Some(i) => self.campaign.characters.get_mut(i),
            None => self.roster.iter_mut().find(|c| c.id == id),
        }
    }

    /// An id for a new character that no character in the campaign or the
    /// roster has: the name's slug, or it with `_2`, `_3`…
    pub fn unique_character_id(&self, name: &str) -> String {
        let base = Character::slug(name);
        let mut id = base.clone();
        let mut n = 2;
        while self.character_anywhere(&id).is_some() {
            id = format!("{base}_{n}");
            n += 1;
        }
        id
    }

    /// Bring a roster character into the campaign. False if it isn't in the roster.
    pub fn join_campaign(&mut self, id: &str) -> bool {
        let Some(i) = self.roster.iter().position(|c| c.id == id) else { return false };
        let ch = self.roster.remove(i);
        self.campaign.log(format!("{} joined the campaign", ch.name));
        self.campaign.characters.push(ch);
        // joining a game that is running: locked like the others
        if self.campaign.settings.game_live {
            if let Some(c) = self.campaign.character_mut(id) {
                c.locked = true;
                c.played = true;
            }
        }
        self.touch();
        true
    }

    /// Take a character out of the campaign; it stays in the roster.
    pub fn leave_campaign(&mut self, id: &str) -> bool {
        let Some(i) = self.campaign.characters.iter().position(|c| c.id == id) else { return false };
        let ch = self.campaign.characters.remove(i);
        for d in self.campaign.devices.iter_mut().filter(|d| d.character == id) {
            d.character.clear();
        }
        self.campaign.log(format!("{} left the campaign", ch.name));
        self.roster.push(ch);
        self.roster.sort_by_key(|c| c.name.to_lowercase());
        self.touch();
        true
    }

    /// Switch to another campaign. The old one's characters go back to the
    /// roster; the new one's characters that are already in memory (perhaps
    /// changed since they were saved) are taken from there.
    pub fn replace_campaign(&mut self, new: Campaign) {
        let old = std::mem::replace(&mut self.campaign, new);
        let mut pool = old.characters;
        pool.append(&mut self.roster);
        if self.campaign.roster.is_some() {
            for ch in self.campaign.characters.iter_mut() {
                if let Some(i) = pool.iter().position(|p| p.id == ch.id) {
                    *ch = pool.remove(i);
                }
            }
        }
        pool.retain(|p| self.campaign.character(&p.id).is_none());
        pool.sort_by_key(|c| c.name.to_lowercase());
        self.roster = pool;
        self.touch();
    }

    /// Fill the roster from the roster folder: every character there that
    /// isn't in the campaign.
    pub fn set_roster(&mut self, all: Vec<Character>) {
        self.roster = all.into_iter().filter(|c| self.campaign.character(&c.id).is_none()).collect();
    }

    /// Build a combatant for a library creature.
    pub fn combatant_from_creature(&mut self, template: &str, label: Option<&str>) -> Option<Combatant> {
        self.creature_for(&self.campaign.encounter, template, label)
    }

    /// The same, for any encounter (one prepared for later).
    pub fn creature_for(&self, encounter: &Encounter, template: &str, label: Option<&str>) -> Option<Combatant> {
        let c = self.library.creatures.get(template)?;
        let name = label.map(|s| s.to_string()).unwrap_or_else(|| c.name.clone());
        let id = encounter.unique_id(&name);
        let hp = if c.hp > 0 { c.hp } else if !c.hp_formula.is_empty() {
            expr::eval(&c.hp_formula, &expr::Env::new(), expr::Mode::Average, None).map(|r| r.int() as i32).unwrap_or(1)
        } else {
            1
        };
        Some(Combatant {
            id,
            name,
            kind: CombatantKind::Creature { template: template.to_string() },
            hp,
            hp_max: hp,
            ac: c.ac,
            size: c.size.clone(),
            initiative: 0,
            damage_threshold: c.damage_threshold(),
            conditions: if creature_traits::always_invisible(c) { vec!["invisible".into()] } else { Vec::new() },
            ..Default::default()
        })
    }

    /// Put some of a library creature in an encounter, numbered when there
    /// are several ("Goblin 1", "Goblin 2").
    pub fn add_creatures(&self, encounter: &mut Encounter, template: &str, count: u32) {
        for _ in 0..count {
            let Some(mut c) = self.creature_for(encounter, template, None) else { return };
            if count > 1 {
                let n = c.id.rsplit('_').next().filter(|s| s.parse::<u32>().is_ok()).unwrap_or("1").to_string();
                c.name = format!("{} {n}", c.name);
            }
            encounter.combatants.push(c);
        }
    }

    /// Put every player character that isn't in the current encounter in it.
    pub fn add_party(&mut self) {
        let ids: Vec<String> = self.campaign.characters.iter().map(|c| c.id.clone()).collect();
        for id in ids {
            let already = self.campaign.encounter.combatants.iter().any(|c| matches!(&c.kind, CombatantKind::Pc { id: x } if *x == id));
            if !already {
                if let Some(c) = self.combatant_from_character(&id) {
                    self.campaign.encounter.combatants.push(c);
                }
            }
        }
    }

    /// Put the current encounter away with the future ones, and leave the
    /// current one empty. Player characters aren't kept in it: they change
    /// before it comes back. Nor are places on the map.
    pub fn shelve_encounter(&mut self) {
        let mut e = std::mem::take(&mut self.campaign.encounter);
        e.end();
        e.combatants.retain(|c| !matches!(c.kind, CombatantKind::Pc { .. }));
        for c in e.combatants.iter_mut() {
            c.pos = None;
            c.initiative = 0;
        }
        if !e.combatants.is_empty() || !e.name.is_empty() || !e.notes.is_empty() {
            self.campaign.future.push(e);
        }
        self.touch();
    }

    /// Make a future encounter the current one. What is there now joins it,
    /// is put away with the future ones, or goes.
    pub fn bring_encounter(&mut self, index: usize, now: Now) {
        if index >= self.campaign.future.len() {
            return;
        }
        let e = self.campaign.future.remove(index);
        self.campaign.log(format!("encounter '{}' is the current one", e.name));
        match now {
            Now::Shelve => {
                self.shelve_encounter();
                self.campaign.encounter = e;
            }
            Now::Clear => self.campaign.encounter = e,
            Now::Join => {
                let to = &mut self.campaign.encounter;
                if to.name.is_empty() {
                    to.name = e.name;
                }
                if !e.notes.is_empty() {
                    to.notes = [to.notes.trim_end(), e.notes.as_str()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n");
                }
                for mut c in e.combatants {
                    // "Goblin 1" beside another Goblin 1 becomes the next free number
                    if to.combatants.iter().any(|x| x.name == c.name) {
                        let base = c.name.trim_end_matches(|ch: char| ch.is_ascii_digit()).trim_end().to_string();
                        c.name = (2..).map(|n| format!("{base} {n}")).find(|n| !to.combatants.iter().any(|x| x.name == *n)).unwrap_or(c.name);
                    }
                    c.id = to.unique_id(&c.id);
                    to.combatants.push(c);
                }
            }
        }
        self.touch();
    }

    /// Build a combatant for a player character using the derived sheet.
    pub fn combatant_from_character(&self, character_id: &str) -> Option<Combatant> {
        let ch = self.campaign.character(character_id)?;
        let s = derive(ch, &self.library);
        Some(Combatant {
            id: self.campaign.encounter.unique_id(&ch.id),
            name: ch.name.clone(),
            kind: CombatantKind::Pc { id: ch.id.clone() },
            hp: s.hp_current,
            hp_max: s.hp_max,
            temp_hp: s.hp_temp,
            ac: s.ac,
            size: s.size.clone(),
            initiative: 0,
            darkvision: s.darkvision.max(0) as u32,
            ..Default::default()
        })
    }

    /// Do `act` with the dice a person rolled by hand (`given`, in order)
    /// instead of rolled here. When it needs a die there is no number for
    /// yet, everything it did is put back and that die is returned.
    pub fn with_dice<R>(&mut self, given: &[u32], act: impl FnOnce(&mut World) -> R) -> Result<R, rng::Ask> {
        self.with_dice_of(None, given, act)
    }

    /// The same with the dice a character's player rolled: they are asked
    /// for their own only, and the monsters' are rolled here.
    pub fn with_player_dice<R>(&mut self, character: &str, given: &[u32], act: impl FnOnce(&mut World) -> R) -> Result<R, rng::Ask> {
        self.with_dice_of(Some(character), given, act)
    }

    fn with_dice_of<R>(&mut self, player: Option<&str>, given: &[u32], act: impl FnOnce(&mut World) -> R) -> Result<R, rng::Ask> {
        let saved = (self.campaign.clone(), self.roster.clone(), self.revision, self.effects.clone());
        let state = self.rng.state();
        self.rng.script(given.to_vec());
        if let Some(p) = player {
            self.rng.script_is_players(p);
        }
        let out = act(self);
        match self.rng.end_script() {
            None => Ok(out),
            Some(ask) => {
                (self.campaign, self.roster, self.revision, self.effects) = saved;
                // what the app rolled in between comes up the same next time
                self.rng.back_to(state);
                Err(ask)
            }
        }
    }

    /// How hard the fight being set up is: the player characters in it
    /// against its creatures, rated when a book's table is loaded. The second number counts the creatures
    /// that couldn't be weighed (typed in by hand, or without XP or CR).
    pub fn encounter_difficulty(&self) -> (difficulty::Assessment, usize) {
        self.difficulty_of(&self.campaign.encounter, &[])
    }

    /// The same for any encounter, with `levels` of characters beside the
    /// ones in it.
    pub fn difficulty_of(&self, encounter: &Encounter, levels: &[u32]) -> (difficulty::Assessment, usize) {
        let mut levels = levels.to_vec();
        let mut xp = Vec::new();
        let mut unknown = 0;
        let at_home = |id: &str| encounter.combatants.iter().any(|c| c.lair_of() == Some(id));
        // a sidekick counts as one of the characters, but takes no XP
        let before = levels.len();
        levels.extend(encounter.combatants.iter().filter_map(|c| self.sidekick(c.summoned.as_ref()?.kept.checked_sub(sidekicks::KEPT)?)).map(|s| s.level.max(1)));
        let sidekicks = levels.len() - before;
        for c in encounter.combatants.iter().filter(|c| c.lair_of().is_none() && (!c.with_party() || matches!(c.kind, CombatantKind::Pc { .. }))) {
            match &c.kind {
                CombatantKind::Pc { id } => levels.push(self.campaign.character(id).map(|ch| ch.total_level()).unwrap_or(1).max(1)),
                CombatantKind::Creature { template } => match self.creature_xp(template, at_home(&c.id)) {
                    Some(x) if x > 0 => xp.push(x),
                    _ => unknown += 1,
                },
                CombatantKind::Custom => unknown += 1,
            }
        }
        let mut a = difficulty::assess(self.library.difficulty.as_ref(), &levels, &xp);
        a.share = a.xp.checked_div((levels.len() - sidekicks) as u32).unwrap_or(0);
        (a, unknown)
    }

    /// Roll a formula with the world RNG.
    pub fn roll(&mut self, formula: &str) -> Result<expr::EvalResult, expr::ExprError> {
        self.rng.about(formula);
        expr::roll(formula, &expr::Env::new(), &mut self.rng)
    }

    /// Roll initiative for every combatant that is at 0.
    pub fn roll_initiative(&mut self, only_zero: bool) {
        self.roll_initiative_but(only_zero, None);
    }

    /// [`Self::roll_initiative`] for everyone but this one. In the middle of
    /// a fight the turn stays with whoever has it.
    pub(crate) fn roll_initiative_but(&mut self, only_zero: bool, but: Option<&str>) {
        let now = self.campaign.encounter.current().filter(|_| self.campaign.encounter.active).map(|c| c.id.clone());
        let mut rolls = Vec::new();
        let mut groups: Vec<(String, u64)> = Vec::new();
        for c in &self.campaign.encounter.combatants {
            // a trap and a lair have their own counts
            if !c.trap.is_empty() || (only_zero && c.initiative != 0) || but == Some(c.id.as_str()) {
                continue;
            }
            // called together, they share one roll; some go with their caller
            if let Some(s) = c.summoned.as_ref().filter(|s| !s.pc.is_empty()) {
                let g = (s.pc.clone(), s.group);
                if s.same_turn || groups.contains(&g) {
                    continue;
                }
                groups.push(g);
            }
            let bonus = match &c.kind {
                CombatantKind::Pc { id } => self.sheet(id).map(|s| s.initiative).unwrap_or(0),
                CombatantKind::Creature { template } => {
                    self.library.creatures.get(template).map(|cr| cr.abilities.modifier("dex")).unwrap_or(0)
                }
                CombatantKind::Custom => 0,
            };
            rolls.push((c.id.clone(), c.name.clone(), bonus));
        }
        // the optional initiative score: no roll
        if let Some(s) = self.initiative_score().cloned() {
            for (id, name, bonus) in rolls {
                self.called_initiative(&id, s.base + bonus);
                self.campaign.log(format!("{name}: {} {} {} = {}", s.name.to_lowercase(), s.base, expr::fmt_bonus(bonus as i64), s.base + bonus));
            }
            self.campaign.encounter.sort_by_initiative();
            self.touch();
            return;
        }
        for (id, name, bonus) in rolls {
            // so is that of what they called
            if let Some(pc) = self.run_by(&id) {
                self.ask_called_initiative(&pc, &id);
                self.campaign.log(format!("{name}: initiative asked of its player"));
                continue;
            }
            // a character's initiative is their player's to roll
            if let Some(pc) = self.pc_of(&id).filter(|pc| self.campaign.character(pc).is_some()) {
                self.campaign.asks.retain(|a| !(a.total.is_none() && a.effect.as_ref().is_some_and(|e| e.kind == "initiative" && e.combatant == id)));
                let effect = crate::asks::AskEffect { combatant: id.clone(), source: "Initiative".into(), kind: "initiative".into(), ..Default::default() };
                if self.ask_for(&pc, "initiative", None, &crate::odds::Call { roll: "initiative", ..Default::default() }, effect).is_some() {
                    self.campaign.log(format!("{name}: initiative asked of their player"));
                    continue;
                }
            }
            let o = self.combatant_odds(&id, &crate::odds::Call { roll: "initiative", ..Default::default() });
            self.rng.about(format!("{name}: initiative"));
            let (d, _) = self.d20_mode(o.mode);
            self.called_initiative(&id, d + bonus);
            self.campaign.log(format!("{id} rolls initiative: {d} {} = {}", expr::fmt_bonus(bonus as i64), d + bonus));
        }
        self.campaign.encounter.resort(now.as_deref());
        self.touch();
    }
}

#[cfg(test)]
mod future_encounter_tests {
    use super::*;

    fn world() -> World {
        let mut w = World::new(vec![std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content")]);
        w.campaign.characters.push(Character { id: "thia".into(), name: "Thia".into(), ..Default::default() });
        let mut e = Encounter { name: "Ambush".into(), notes: "At the ford.".into(), ..Default::default() };
        w.add_creatures(&mut e, "goblin", 3);
        w.campaign.future.push(e);
        w
    }
    fn names(e: &Encounter) -> Vec<&str> {
        e.combatants.iter().map(|c| c.name.as_str()).collect()
    }

    #[test]
    fn a_prepared_encounter_becomes_the_current_one() {
        let mut w = world();
        w.library.difficulty = Some(difficulty::test_table());
        assert_eq!(names(&w.campaign.future[0]), ["Goblin 1", "Goblin 2", "Goblin 3"]);
        assert!(w.campaign.encounter.combatants.is_empty());
        // weighed against a party that isn't in it
        assert!(w.difficulty_of(&w.campaign.future[0], &[1, 1, 1, 1]).0.rating > Some(difficulty::Rating::Trivial));
        w.bring_encounter(0, Now::Clear);
        assert!(w.campaign.future.is_empty());
        assert_eq!((w.campaign.encounter.name.as_str(), w.campaign.encounter.combatants.len()), ("Ambush", 3));
        // put away again, without the party that joined it
        w.add_party();
        w.add_party();
        assert_eq!(w.campaign.encounter.combatants.len(), 4);
        w.start_encounter();
        w.shelve_encounter();
        assert!(w.campaign.encounter.combatants.is_empty() && !w.campaign.encounter.active);
        assert_eq!((names(&w.campaign.future[0]).len(), w.campaign.future[0].active), (3, false));
    }

    #[test]
    fn one_can_join_the_fight_or_swap_with_it() {
        let mut w = world();
        let mut now = Encounter { name: "Camp".into(), ..Default::default() };
        w.add_creatures(&mut now, "goblin", 2);
        w.campaign.encounter = now;
        let mut swapped = World::new(Vec::new());
        swapped.campaign = w.campaign.clone();
        w.bring_encounter(0, Now::Join);
        assert_eq!(names(&w.campaign.encounter), ["Goblin 1", "Goblin 2", "Goblin 3", "Goblin 4", "Goblin 5"]);
        let mut ids: Vec<_> = w.campaign.encounter.combatants.iter().map(|c| c.id.clone()).collect();
        ids.dedup();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), 5);
        assert_eq!((w.campaign.encounter.name.as_str(), w.campaign.encounter.notes.as_str()), ("Camp", "At the ford."));
        swapped.bring_encounter(0, Now::Shelve);
        assert_eq!((swapped.campaign.encounter.name.as_str(), swapped.campaign.future[0].name.as_str()), ("Ambush", "Camp"));
    }

    #[test]
    fn future_encounters_are_saved_with_the_campaign() {
        let w = world();
        let text = toml::to_string(&w.campaign).unwrap();
        let back: Campaign = toml::from_str(&text).unwrap();
        assert_eq!(back.future, w.campaign.future);
    }
}
