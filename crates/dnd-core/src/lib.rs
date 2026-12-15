//! # dnd-core
//!
//! Rules engine and data model for the dnd-dm suite. Everything a human can
//! author lives in TOML (see `docs/CONTENT_FORMAT.md`); this crate loads it,
//! derives character sheets, rolls dice, measures distances on a grid and
//! saves whole game states.
//!
//! The crate is UI-free so the same code backs the Windows DM app, the LAN
//! server and (later) the Android player app.

pub mod api;
pub mod builder;
pub mod action_economy;
pub mod classic_sheet;
pub mod export;
pub mod describe;
pub mod expr;
pub mod glossary;
pub mod grid;
pub mod library;
pub mod wikilinks;
pub mod mapgen;
pub mod model;
pub mod play;
pub mod range;
pub mod requirements;
pub mod rng;
pub mod save;
pub mod setting;
pub mod sheet;
pub mod tarot;
pub mod book_maps;
pub mod encounter_cards;
pub mod fateweaving;
pub mod tokens;
pub mod audio;
pub mod soundboard;
pub mod view;
pub mod vision;

pub use library::Library;
pub use model::*;
pub use rng::Rng;
pub use sheet::{derive, Sheet};

/// The attribution statements Wizards of the Coast asks for, word for word
/// from the legal page of each SRD document. The base pack (`content/`) uses
/// material from both, so anything that ships it shows both, and no other
/// attribution to Wizards. `content/pack.toml` carries the same text (a test
/// keeps them equal).
pub const SRD_ATTRIBUTION: &str = "This work includes material taken from the System Reference Document 5.1 (“SRD 5.1”) by Wizards of the Coast LLC and available at https://dnd.wizards.com/resources/systems-reference-document. The SRD 5.1 is licensed under the Creative Commons Attribution 4.0 International License available at https://creativecommons.org/licenses/by/4.0/legalcode.

This work includes material from the System Reference Document 5.2.1 (“SRD 5.2.1”) by Wizards of the Coast LLC, available at https://www.dndbeyond.com/srd. The SRD 5.2.1 is licensed under the Creative Commons Attribution 4.0 International License, available at https://creativecommons.org/licenses/by/4.0/legalcode.";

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
}

/// A picture the DM shows the table: an NPC's portrait, a handout.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Shown {
    /// Goes up with every picture shown, so a player's app knows a new one.
    pub seq: u64,
    pub title: String,
    pub path: std::path::PathBuf,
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
        Self { library, campaign: Campaign::new("New Campaign"), setting: None, content_dirs, rng: Rng::from_time(), revision: 1, presence: Default::default(), roster: Vec::new(), shown: None, save_dir: None }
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
        self.touch();
    }

    pub fn touch(&mut self) {
        self.revision += 1;
    }

    pub fn sheet(&self, character_id: &str) -> Option<Sheet> {
        self.character_anywhere(character_id).map(|c| derive(c, &self.library))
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
        let c = self.library.creatures.get(template)?.clone();
        let name = label.map(|s| s.to_string()).unwrap_or_else(|| c.name.clone());
        let id = self.campaign.encounter.unique_id(&name);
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
            ..Default::default()
        })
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

    /// Roll a formula with the world RNG.
    pub fn roll(&mut self, formula: &str) -> Result<expr::EvalResult, expr::ExprError> {
        expr::roll(formula, &expr::Env::new(), &mut self.rng)
    }

    /// Roll initiative for every combatant that is at 0.
    pub fn roll_initiative(&mut self, only_zero: bool) {
        let mut rolls = Vec::new();
        for c in &self.campaign.encounter.combatants {
            if only_zero && c.initiative != 0 {
                continue;
            }
            let bonus = match &c.kind {
                CombatantKind::Pc { id } => self.sheet(id).map(|s| s.initiative).unwrap_or(0),
                CombatantKind::Creature { template } => {
                    self.library.creatures.get(template).map(|cr| cr.abilities.modifier("dex")).unwrap_or(0)
                }
                CombatantKind::Custom => 0,
            };
            rolls.push((c.id.clone(), bonus));
        }
        for (id, bonus) in rolls {
            let d = self.rng.roll_die(20) as i32;
            if let Some(c) = self.campaign.encounter.find_mut(&id) {
                c.initiative = d + bonus;
            }
            self.campaign.log(format!("{id} rolls initiative: {d} {} = {}", expr::fmt_bonus(bonus as i64), d + bonus));
        }
        self.campaign.encounter.sort_by_initiative();
        self.touch();
    }
}
