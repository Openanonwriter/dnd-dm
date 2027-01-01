//! Wire types shared by the server and the player apps. Everything is plain
//! serde so the JSON is stable and documented in `docs/API.md`.

use crate::grid::Pos;
use crate::model::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Info {
    pub app: String,
    pub version: String,
    pub campaign: String,
    pub revision: u64,
    pub join_code_required: bool,
    pub characters: usize,
    pub encounter_active: bool,
    #[serde(default)]
    pub packs: Vec<String>,
    /// A session is running: players can no longer upload new characters.
    #[serde(default)]
    pub game_live: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Listed {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct CharListed {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub player: String,
    #[serde(default)]
    pub level: u32,
    #[serde(default)]
    pub class_line: String,
    /// The DM has locked its build.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub locked: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct PlayerCombatant {
    pub id: String,
    pub name: String,
    pub is_pc: bool,
    pub initiative: i32,
    pub hp: Option<i32>,
    pub hp_max: Option<i32>,
    pub ac: Option<i32>,
    #[serde(default)]
    pub size: String,
    pub pos: Option<Pos>,
    #[serde(default)]
    pub conditions: Vec<String>,
    pub is_current: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct PlayerEncounter {
    pub name: String,
    pub active: bool,
    pub round: u32,
    #[serde(default)]
    pub map: MapState,
    #[serde(default)]
    pub combatants: Vec<PlayerCombatant>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct RollReq {
    pub formula: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct RollResp {
    pub formula: String,
    pub total: i64,
    pub rolls: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct ErrorBody {
    pub error: String,
}

/// A player walking their own token to a square.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct MapMoveReq {
    pub device_id: String,
    pub x: i32,
    pub y: i32,
    /// A creature they called, in place of their own token.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub token: String,
}

/// A player opening or closing the door nearest to a point (in squares).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct MapDoorReq {
    pub device_id: String,
    pub x: f32,
    pub y: f32,
}

/// The map after a player's move, and how far they walked.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct MapMoved {
    pub feet: u32,
    pub map: crate::view::MapView,
}

/// A player app introducing itself (also its heartbeat).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct RegisterReq {
    pub device_id: String,
    pub name: String,
}

/// A player app asking to play a character (only when the DM allows picking).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct ClaimReq {
    pub device_id: String,
    pub character: String,
}

/// The server's answer to a registration: who you are and what you play.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Seat {
    pub device_id: String,
    pub name: String,
    /// Assigned character id, if any.
    #[serde(default)]
    pub character: Option<String>,
    #[serde(default)]
    pub character_name: String,
    /// True when the DM lets players pick their own character.
    #[serde(default)]
    pub can_choose: bool,
    /// True when this device may build and upload its own character now
    /// (no session running and nothing assigned yet).
    #[serde(default)]
    pub can_create: bool,
    /// True while the DM is running a session.
    #[serde(default)]
    pub game_live: bool,
    /// The assigned character is one this device's player built, so they
    /// may rebuild it between sessions.
    #[serde(default)]
    pub made_character: bool,
    /// Ability scores the server rolled for this device (empty = not yet).
    #[serde(default)]
    pub rolled: Vec<i32>,
    /// Level that player-made characters start at.
    #[serde(default)]
    pub start_level: u32,
    /// The DM lets this device pick options its character doesn't qualify
    /// for (campaign-wide, or for the assigned character).
    #[serde(default)]
    pub allow_rule_breaks: bool,
    /// The DM keeps to themself how death saves go.
    #[serde(default)]
    pub hide_death_saves: bool,
    /// The DM lets players roll their own dice at the table: requests may
    /// carry `dice` (see [`DiceAsk`]).
    #[serde(default)]
    pub own_dice: bool,
    /// Every character that belongs to this player in this campaign (built
    /// by them or made for them by the DM); between sessions they may switch
    /// to any of these with `/api/player/claim`.
    #[serde(default)]
    pub mine: Vec<CharListed>,
    /// The mark of the photo the DM has of the assigned character
    /// (`portraits::mark`), "" for none. Absent: this server takes no photos.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<String>,
    /// Ids in `mine` this player built themselves (they may rebuild those).
    #[serde(default)]
    pub made: Vec<String>,
}

/// A player asking the server to roll their ability scores.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct RollAbilitiesReq {
    pub device_id: String,
}

/// A player uploading a character they built. Only the choices are used
/// (see `builder::prepare_player_character`); the rest is ignored.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct CreateReq {
    pub device_id: String,
    pub character: Character,
    /// Which option of each starting-equipment line to take (0 = first).
    #[serde(default)]
    pub gear: Vec<usize>,
    /// The weapon picked for each "a martial weapon" in that equipment, in
    /// order (blank = not picked). Older apps send none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub weapons: Vec<String>,
    /// Keep the player's other characters: add this one as a new character
    /// (or, with `replace`, update that one). Without it the upload replaces
    /// the character this device made, as older apps expect.
    #[serde(default)]
    pub add: bool,
    /// With `add`: id of one of the player's own characters to replace.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replace: Option<String>,
}

/// What a player may build a character from.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct BuilderOptions {
    #[serde(default)]
    pub species: Vec<Species>,
    #[serde(default)]
    pub classes: Vec<Class>,
    #[serde(default)]
    pub subclasses: Vec<Subclass>,
    #[serde(default)]
    pub backgrounds: Vec<Background>,
    #[serde(default)]
    pub feats: Vec<Feat>,
    /// Visible items, id -> name (to recognise starting equipment).
    #[serde(default)]
    pub items: BTreeMap<String, String>,
    #[serde(default)]
    pub rules: Rules,
    /// Level that player-made characters start at.
    #[serde(default)]
    pub start_level: u32,
    /// Spells players may see, for choosing a caster's spells.
    #[serde(default)]
    pub spells: Vec<Spell>,
    /// Visible items in full, so the player app can explain them.
    #[serde(default)]
    pub item_entries: Vec<Item>,
    /// The setting of each setting-specific entry ("Spelljammer"...), keyed
    /// "species:giff", "feats:strixhaven_initiate" (the kind's folder name,
    /// then the id). The apps group these after the general options.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub settings: BTreeMap<String, String>,
    /// The optional book of each entry from one (a pack with `optional =
    /// true`), keyed like `settings`. The player app leaves these out until
    /// the player turns their book on.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub optional: BTreeMap<String, String>,
    /// Books' own decks, tables and lists players may read (not DM only),
    /// without their DM notes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extras: Vec<crate::model::Extra>,
    /// Homebrew conditions, with the book each comes from (see
    /// [`crate::conditions`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub conditions: Vec<crate::conditions::Condition>,
    /// The Threads of Fate as players may see them: no touchpoints, no
    /// placements (see [`crate::fateweaving`]).
    #[serde(default, skip_serializing_if = "crate::fateweaving::Fateweaving::is_empty")]
    pub fateweaving: crate::fateweaving::Fateweaving,
    /// The optional book the Threads of Fate come from, or "" when they
    /// aren't from one. Like the book's entries, they stay out until the
    /// player turns it on.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub fateweaving_book: String,
    /// Optional books that add features to classes ([`crate::model::Feature::added_by`]):
    /// those features stay out until the player turns their book on.
    #[serde(default, skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    pub added_books: std::collections::BTreeSet<String>,
    /// Threads of Fate characters in the campaign already follow (filled
    /// by the server, which also refuses them).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fateweaving_taken: Vec<String>,
    /// Lifestyles, for the player's sheet (see [`crate::downtime`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lifestyles: Vec<crate::downtime::Lifestyle>,
    /// What starting above 1st level brings in this campaign, by level (see
    /// [`crate::higher_start`]; filled by the server).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub start_treasure: Vec<crate::higher_start::Row>,
    /// Books off until a campaign turns them on that this campaign turned
    /// on, by name: the phone's own copies of the others stay hidden.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub campaign_books_on: Vec<String>,
}

impl BuilderOptions {
    /// The setting an entry belongs to, or "" for general content.
    pub fn setting(&self, kind: crate::model::Kind, id: &str) -> &str {
        self.settings.get(&format!("{}:{id}", kind.folder())).map(String::as_str).unwrap_or("")
    }

    /// The optional book an entry comes from, or "" when it isn't from one.
    pub fn optional_book(&self, kind: crate::model::Kind, id: &str) -> &str {
        self.optional.get(&format!("{}:{id}", kind.folder())).map(String::as_str).unwrap_or("")
    }

    /// Every optional book these options have entries from, by name.
    pub fn optional_books(&self) -> std::collections::BTreeSet<String> {
        self.optional.values().chain(std::iter::once(&self.fateweaving_book).filter(|b| !b.is_empty())).chain(self.added_books.iter()).chain(self.conditions.iter().map(|c| &c.book).filter(|b| !b.is_empty())).cloned().collect()
    }

    /// These options with only the entries `keep` keeps.
    pub fn keeping(&self, keep: impl Fn(crate::model::Kind, &str) -> bool) -> BuilderOptions {
        use crate::model::Kind;
        let mut o = self.clone();
        o.species.retain(|x| keep(Kind::Species, &x.id));
        o.classes.retain(|x| keep(Kind::Class, &x.id));
        o.subclasses.retain(|x| keep(Kind::Subclass, &x.id));
        o.backgrounds.retain(|x| keep(Kind::Background, &x.id));
        o.feats.retain(|x| keep(Kind::Feat, &x.id));
        o.spells.retain(|x| keep(Kind::Spell, &x.id));
        o.item_entries.retain(|x| keep(Kind::Item, &x.id));
        o.items.retain(|id, _| keep(Kind::Item, id));
        o.extras.retain(|x| keep(Kind::Extra, &x.id));
        o
    }

    /// These options without the entries of the optional books not in `on`.
    /// A class's spell list, a feature's picks and the starting gear only
    /// ever name what is left, so nothing from a book that is off shows.
    pub fn with_books(&self, on: &[String]) -> BuilderOptions {
        use crate::model::Kind;
        let keep = |kind: Kind, id: &str| {
            let b = self.optional_book(kind, id);
            b.is_empty() || on.iter().any(|o| o == b)
        };
        let mut o = self.keeping(keep);
        for c in &mut o.classes {
            c.features.retain(|f| f.added_by.is_empty() || !self.added_books.contains(&f.added_by) || on.contains(&f.added_by));
        }
        o.conditions.retain(|c| c.book.is_empty() || on.contains(&c.book));
        // the Threads of Fate go with their book
        if !self.fateweaving_book.is_empty() && !on.iter().any(|b| *b == self.fateweaving_book) {
            o.fateweaving = Default::default();
        }
        o
    }
}

/// A player asking for something to be rolled where the whole table sees it.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct TableRollReq {
    pub device_id: String,
    pub formula: String,
    /// A roll from the sheet (`skill:stealth`, `save:con`): the server works
    /// out its bonus, and `formula` is not used.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub key: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub mode: crate::play::RollMode,
    /// The player's own dice, in order (see [`DiceAsk`]); none: the DM's app rolls.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dice: Option<Vec<u32>>,
}

/// The answer when a player rolling their own dice (requests with `dice`)
/// has a die still to roll: nothing was done; send the request again with
/// that die's number added to `dice`. Sent with status 428.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DiceAsk {
    pub error: String,
    pub ask: crate::rng::Ask,
}

/// A player attacking a combatant with one of the attacks on their sheet.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct AttackReq {
    pub device_id: String,
    /// Index into the sheet's attacks.
    pub attack: usize,
    pub target: String,
    #[serde(default)]
    pub mode: crate::play::RollMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dice: Option<Vec<u32>>,
    /// Sneak Attack, Divine Smite, Reckless Attack.
    #[serde(default)]
    pub opts: crate::play::AttackOpts,
}

/// A player casting a spell. `slot` 0 = cantrip, or a ritual without a slot.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct CastReq {
    pub device_id: String,
    pub spell: String,
    #[serde(default)]
    pub slot: u32,
    /// Cast from this item's charges (its id); then `slot` is the charges to spend.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub item: String,
    #[serde(default)]
    pub targets: Vec<String>,
    #[serde(default)]
    pub mode: crate::play::RollMode,
    /// Where a spell with an area is put on the map.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aim: Option<crate::spellfx::Aim>,
    /// Metamagic, and who Careful Spell shields.
    #[serde(default, flatten)]
    pub opts: crate::class_options::CastOpts,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dice: Option<Vec<u32>>,
}

/// A player choosing which spells their character knows.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct SpellsReq {
    pub device_id: String,
    pub known: Vec<String>,
}

/// A player uses a limited feature of theirs (see `crate::features`).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct UseReq {
    pub device_id: String,
    pub feature: String,
    /// On whom (a combatant id, or a character id out of a fight).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub target: String,
    /// How many (Lay on Hands' points).
    #[serde(default)]
    pub amount: u32,
    /// Which way (Ki: `flurry`; Font of Magic: `points:2`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub choice: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dice: Option<Vec<u32>>,
}

/// Small things a player does for their own character: `end_turn`,
/// `short_rest`, `long_rest`, `hit_die` (with `arg` = "d8"), `death_save`,
/// `dash`, `drop_concentration`, `end_spell` (`arg` = a lasting spell's id)
/// and `move_spell` (`arg` = "id,x,y" in squares).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct DoReq {
    pub device_id: String,
    pub action: String,
    #[serde(default)]
    pub arg: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dice: Option<Vec<u32>>,
}

/// One row of the DM's device list.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct DeviceListed {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub character: Option<String>,
    pub online: bool,
    #[serde(default)]
    pub last_seen: String,
}

/// What a player is allowed to change on their own sheet. Everything else
/// (build, modifiers, hidden items, DM notes) stays with the DM.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct PlayerPatch {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hp: Option<HitPoints>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub death_saves: Option<DeathSaves>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spells: Option<SpellState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conditions: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exhaustion: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inspiration: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub currency: Option<Currency>,
    /// Visible inventory only; hidden items are preserved server-side.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inventory: Option<Vec<InventoryItem>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub journal: Option<crate::journal::Journal>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub appearance: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub personality: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ideals: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bonds: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flaws: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backstory: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom: Option<BTreeMap<String, String>>,
    /// Uses spent of limited features.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uses: Option<BTreeMap<String, u32>>,
    /// Their Thread of Fate: pick one, answer its questions, spend a Twist.
    /// Applied by the server, which knows which threads are taken.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fate: Option<crate::fateweaving::FatePatch>,
}

impl PlayerPatch {
    /// Everything a player may edit, taken from a (player-view) character.
    pub fn from_character(c: &Character) -> Self {
        Self {
            hp: Some(c.hp.clone()),
            death_saves: Some(c.death_saves.clone()),
            spells: Some(c.spells.clone()),
            conditions: Some(c.conditions.clone()),
            exhaustion: Some(c.exhaustion),
            inspiration: Some(c.inspiration),
            uses: Some(c.uses.clone()),
            currency: Some(c.currency.clone()),
            inventory: Some(c.inventory.iter().filter(|i| !i.hidden).cloned().collect()),
            notes: Some(c.notes.clone()),
            journal: Some(c.journal.clone()),
            appearance: Some(c.appearance.clone()),
            personality: Some(c.personality.clone()),
            ideals: Some(c.ideals.clone()),
            bonds: Some(c.bonds.clone()),
            flaws: Some(c.flaws.clone()),
            backstory: Some(c.backstory.clone()),
            player: Some(c.player.clone()),
            custom: Some(c.custom.clone()),
            // fate goes as what changed (see `diff`): the server checks it
            fate: None,
        }
    }
}

impl PlayerPatch {
    /// Only what the player changed between two copies of their character,
    /// so a slow phone never writes back something the DM changed meanwhile.
    pub fn diff(old: &Character, new: &Character) -> Self {
        let was = Self::from_character(old);
        let all = Self::from_character(new);
        macro_rules! changed {
            ($($f:ident),*) => { Self { $($f: if all.$f != was.$f { all.$f } else { None }),* } };
        }
        let mut p = changed!(hp, death_saves, spells, conditions, exhaustion, inspiration, currency, inventory, notes, journal, appearance, personality, ideals, bonds, flaws, backstory, player, custom, uses, fate);
        p.fate = fate_diff(old.fate.as_ref(), new.fate.as_ref());
        p
    }
}

impl Character {
    /// Apply a player's changes, keeping everything DM-owned intact.
    pub fn apply_player_patch(&mut self, p: PlayerPatch) {
        // a dead character stays dead until magic or the DM brings it back
        let dead = self.is_dead();
        if let Some(mut v) = p.hp {
            if dead {
                v.current = self.hp.current;
            }
            // the maximum is worked out, or the DM's; a life drain is the server's
            v.max_override = self.hp.max_override;
            v.max_lost = self.hp.max_lost;
            self.hp = v;
        }
        if let Some(v) = p.death_saves {
            if !dead {
                self.death_saves = v;
            }
        }
        if let Some(mut v) = p.spells {
            // which spells a character knows is decided by `play::choose_spells`
            v.known = std::mem::take(&mut self.spells.known);
            // slots made from sorcery points are made by the server (Font of Magic)
            v.extra_slots = std::mem::take(&mut self.spells.extra_slots);
            self.spells = v;
        }
        if let Some(v) = p.uses {
            // spending a use of Rage starts one
            let raged = v.iter().any(|(k, n)| k.eq_ignore_ascii_case("rage") && *n > self.uses.get(k).copied().unwrap_or(0));
            if raged && !self.conditions.iter().any(|c| c == "raging") {
                self.conditions.push("raging".into());
            }
            self.uses = v;
        }
        // conditions and exhaustion are the DM's to set (and the server's,
        // e.g. concentrating): what a player's app sends for them is ignored
        let _ = (p.conditions, p.exhaustion);
        // once it has been in a game, the player spends and the DM gives
        if let Some(v) = p.inspiration.filter(|v| !*v || !self.played) {
            self.inspiration = v;
        }
        if let Some(v) = p.currency {
            // coins may be changed into others of the same worth
            if !self.played || v.in_copper() <= self.currency.in_copper() {
                self.currency = v;
            }
        }
        if let Some(sent) = p.inventory {
            // each item sent back is one the character has: the one in the same place, or the next like it
            let old_visible: Vec<&InventoryItem> = self.inventory.iter().filter(|i| !i.hidden).collect();
            let mut used = vec![false; old_visible.len()];
            let mut visible = Vec::new();
            for (i, mut item) in sent.into_iter().enumerate() {
                let same = |o: &InventoryItem| o.item == item.item && o.custom == item.custom && o.name == item.name;
                let at = if old_visible.get(i).is_some_and(|o| !used[i] && same(o)) { Some(i) } else { (0..old_visible.len()).find(|&j| !used[j] && same(old_visible[j])) };
                item.hidden = false;
                item.dm_notes.clear();
                (item.cursed, item.curse_known) = (false, false);
                if let Some(j) = at {
                    used[j] = true;
                    item.dm_notes = old_visible[j].dm_notes.clone();
                    // the curse is the DM's (and attuning's: `attunement::hold`)
                    (item.cursed, item.curse_known) = (old_visible[j].cursed, old_visible[j].curse_known);
                    if self.played {
                        item.qty = item.qty.min(old_visible[j].qty);
                    }
                } else if self.played || !item.custom {
                    // new things come from the DM; before the first game a player may note their own
                    continue;
                }
                visible.push(item);
            }
            let hidden: Vec<InventoryItem> = self.inventory.iter().filter(|i| i.hidden).cloned().collect();
            visible.extend(hidden);
            self.inventory = visible;
        }
        if let Some(v) = p.notes {
            self.notes = v;
        }
        if let Some(v) = p.journal {
            self.journal.take(v);
        }
        if let Some(v) = p.appearance {
            self.appearance = v;
        }
        if let Some(v) = p.personality {
            self.personality = v;
        }
        if let Some(v) = p.ideals {
            self.ideals = v;
        }
        if let Some(v) = p.bonds {
            self.bonds = v;
        }
        if let Some(v) = p.flaws {
            self.flaws = v;
        }
        if let Some(v) = p.backstory {
            self.backstory = v;
        }
        if let Some(v) = p.player {
            self.player = v;
        }
        if let Some(v) = p.custom {
            self.custom = v;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conditions_stay_with_the_dm() {
        let mut c = Character::new("a", "A");
        c.conditions = vec!["poisoned".into()];
        c.exhaustion = 1;
        let mut view = c.player_view();
        view.conditions = vec!["invisible".into()];
        view.exhaustion = 0;
        view.hp.current = 4;
        c.apply_player_patch(PlayerPatch::diff(&c.player_view(), &view));
        assert_eq!(c.hp.current, 4, "the rest of the patch still applies");
        assert_eq!(c.conditions, vec!["poisoned".to_string()]);
        assert_eq!(c.exhaustion, 1);
    }

    #[test]
    fn patch_keeps_hidden_items_and_dm_notes() {
        let mut c = Character::new("a", "A");
        c.inventory = vec![
            InventoryItem { item: "dagger".into(), qty: 1, dm_notes: "nicked".into(), ..Default::default() },
            InventoryItem { item: "ring".into(), qty: 1, hidden: true, ..Default::default() },
        ];
        c.dm_notes = "secret".into();
        let mut view = c.player_view();
        assert_eq!(view.inventory.len(), 1);
        view.inventory[0].qty = 3;
        view.inventory.push(InventoryItem { item: "torch".into(), qty: 2, hidden: true, ..Default::default() }); // player tries to add a hidden item
        view.hp.current = 5;
        let patch = PlayerPatch::from_character(&view);
        c.apply_player_patch(patch);
        assert_eq!(c.hp.current, 5);
        assert_eq!(c.dm_notes, "secret");
        assert_eq!(c.inventory.len(), 2, "{:?}", c.inventory); // dagger + ring; the torch was hidden so filtered out of the patch
        assert_eq!(c.inventory[0].qty, 3);
        assert_eq!(c.inventory[0].dm_notes, "nicked");
        assert!(c.inventory[1].hidden);
    }
}

/// A picture the DM is showing the table (`/api/player/shown`); its bytes
/// are at `/api/player/shown/picture`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct ShownInfo {
    pub seq: u64,
    pub title: String,
}

/// What a player changed of their Thread of Fate: a thread picked, their
/// answer, a Twist spent. Anything else of it is the DM's.
fn fate_diff(old: Option<&crate::fateweaving::Fate>, new: Option<&crate::fateweaving::Fate>) -> Option<crate::fateweaving::FatePatch> {
    let new = new?;
    let old_thread = old.map(|f| f.thread.as_str()).unwrap_or("");
    let p = crate::fateweaving::FatePatch {
        thread: (old_thread.is_empty() && !new.thread.is_empty()).then(|| new.thread.clone()),
        personalization: (old.map(|f| f.personalization.as_str()).unwrap_or("") != new.personalization).then(|| new.personalization.clone()),
        spend_twist: new.twists < old.map(|f| f.twists).unwrap_or(0),
    };
    (p != Default::default()).then_some(p)
}
