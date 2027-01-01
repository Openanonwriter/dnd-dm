//! A player character as *input*: the choices a player made. Everything
//! derived (modifiers, AC, saves...) is computed by `sheet::derive` and never
//! stored, so editing this file by hand can't leave stale numbers behind.

use super::{Abilities, Modifier};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A spell's hold on a creature: the conditions and numbers it brings,
/// for as long as it lasts. It ends when its time runs out, when its
/// caster stops concentrating, when a repeated save succeeds, or by hand.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct SpellOn {
    pub id: u64,
    /// The spell's id and name.
    pub spell: String,
    pub name: String,
    /// Its caster's combatant, and character for a player's (the same one
    /// from fight to fight).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub by: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub by_pc: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub by_name: String,
    /// It ends with its caster's concentration.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub concentration: bool,
    /// Rounds left, counted at the start of its caster's turn; unset, it
    /// lasts until it is ended.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rounds_left: Option<u32>,
    /// Conditions it brought, taken away with it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub conditions: Vec<String>,
    /// What it does to the numbers, as a feature's modifiers do.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub modifiers: Vec<Modifier>,
    /// Saved against again at the end of each of its turns (`wis`), at this DC.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub repeat_save: String,
    #[serde(default)]
    pub dc: i32,
    /// What failing that repeated save costs ("4d10 psychic": Phantasmal Killer).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub repeat_damage: String,
    /// Its caster's weapon hits on this creature deal this much more
    /// (Hunter's Mark).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub mark: String,
    /// The level of the slot it was cast with (Dispel Magic goes by it).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub level: u32,
    /// It ends at the end of its caster's turn when its rounds run out,
    /// not at the start (Stunning Strike: until the end of the monk's next turn).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub until_turn_end: bool,
    /// Any damage ends it (Turn Undead).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ends_on_damage: bool,
    /// It ends with this many more of its own bearer's turns, not its
    /// caster's ("until the end of the target's next turn").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own_turns: Option<u32>,
    /// Its rounds are counted on this one's turn (a lair's, initiative 20),
    /// not its caster's.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub clock: String,
    /// A creature's action, not magic: Magic Resistance is no help.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub plain: bool,
    /// Once it ends, its bearer is immune to this (an action of one creature).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub then_immune: String,
    /// What a failed repeat of its save brings instead (petrified, after
    /// restrained), for good.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub worse: String,
    /// What it does beyond conditions and numbers (see [`crate::lingering`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<String>,
    /// The check that ends it, made with an action (`check:str`), and its DC.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub free_by: String,
    #[serde(default, skip_serializing_if = "is_none_i")]
    pub free_dc: i32,
    /// That DC from its lair's next turn on (mud that hardens).
    #[serde(default, skip_serializing_if = "is_none_i")]
    pub later_dc: i32,
    /// Where its bearer stood, when it took them off the map.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<crate::grid::Pos>,
    /// Magic an antimagic field set aside, and the rounds it had then.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub aside: Vec<SpellOn>,
    #[serde(default, skip_serializing_if = "is_none_u")]
    pub aside_for: u32,
}

fn is_none_i(n: &i32) -> bool {
    *n == 0
}

fn is_none_u(n: &u32) -> bool {
    *n == 0
}

impl SpellOn {
    /// "Bless (Thia) · 9 rounds", for a list of what is on someone.
    pub fn describe(&self) -> String {
        let mut s = self.name.clone();
        if !self.by_name.is_empty() {
            s.push_str(&format!(" ({})", self.by_name));
        }
        if let Some(n) = self.rounds_left {
            s.push_str(&format!(" · {}", crate::spellfx::time_left(n)));
        }
        s
    }

    /// What it does, in words: "+2 AC; advantage on Dexterity saves; paralyzed".
    pub fn summary(&self) -> String {
        use super::ModOp;
        let word = |t: &str| -> String {
            match t {
                "ac" | "ac.base" => "AC".into(),
                "attack.all" => "attack rolls".into(),
                "attack.melee" => "melee attack rolls".into(),
                "attack.ranged" => "ranged attack rolls".into(),
                "damage.all" => "weapon damage".into(),
                "damage.melee" => "melee weapon damage".into(),
                "damage.ranged" => "ranged weapon damage".into(),
                "save.all" => "saving throws".into(),
                "check.all" => "ability checks".into(),
                "skill.all" => "ability checks".into(),
                "hp.max" => "hit point maximum".into(),
                "speed" => "speed".into(),
                _ => match t.split_once('.') {
                    Some(("save", k)) => format!("{} saves", crate::sheet::ability_name(k)),
                    Some(("speed", k)) => format!("{k} speed"),
                    Some(("check", k)) => format!("{} checks", crate::sheet::ability_name(k)),
                    Some(("skill", k)) => k.replace('_', " "),
                    Some(("resistance", k)) => format!("resistance to {k} damage"),
                    Some(("immunity", k)) => format!("immunity to {k} damage"),
                    _ => t.replace(['.', '_'], " "),
                },
            }
        };
        let mut out: Vec<String> = self
            .modifiers
            .iter()
            .map(|m| {
                let words = [("str_mod", "Strength modifier"), ("dex_mod", "Dexterity modifier"), ("con_mod", "Constitution modifier"), ("int_mod", "Intelligence modifier"), ("wis_mod", "Wisdom modifier"), ("cha_mod", "Charisma modifier")].iter().fold(m.value.trim().to_string(), |s, (k, w)| s.replace(k, w));
                let v = words.as_str();
                let when = if m.note.trim().is_empty() { String::new() } else { format!(" ({})", m.note.trim()) };
                match m.op {
                    ModOp::Add if v.starts_with('-') => format!("{v} {}{when}", word(&m.target)),
                    ModOp::Add => format!("+{v} {}{when}", word(&m.target)),
                    ModOp::Max => format!("{} at least {v}{when}", word(&m.target)),
                    ModOp::Min => format!("{} at most {v}{when}", word(&m.target)),
                    ModOp::Mul if v == "2" => format!("{} doubled{when}", word(&m.target)),
                    ModOp::Mul if v == "0.5" => format!("{} halved{when}", word(&m.target)),
                    ModOp::Mul => format!("{} ×{v}{when}", word(&m.target)),
                    ModOp::Set => format!("{} {v}{when}", word(&m.target)),
                    ModOp::Grant => format!("{}{when}", word(&m.target)),
                    ModOp::Advantage => format!("advantage on {}{when}", word(&m.target)),
                    ModOp::Disadvantage => format!("disadvantage on {}{when}", word(&m.target)),
                    _ => format!("{}{when}", m.note.trim()),
                }
            })
            .collect();
        out.extend(self.conditions.iter().cloned());
        out.extend(self.rule_words());
        if !self.mark.is_empty() {
            out.push(format!("+{} damage from the caster's weapon hits", self.mark));
        }
        if !self.repeat_save.is_empty() {
            out.push(format!("a DC {} {} save at the end of each turn ends it", self.dc, crate::sheet::ability_name(&self.repeat_save)));
        }
        out.join("; ")
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct ClassLevel {
    pub class: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subclass: Option<String>,
    #[serde(default = "one")]
    pub level: u32,
    /// Hit-point rolls per level (used when `hp_mode = "roll"`). Index 0 = this class's 1st level.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hp_rolls: Vec<u32>,
}

fn is_zero_i32(v: &i32) -> bool {
    *v == 0
}

fn one() -> u32 {
    1
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct InventoryItem {
    /// Item id from the content library, or free text if `custom = true`.
    pub item: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    #[serde(default = "one")]
    pub qty: u32,
    #[serde(default)]
    pub equipped: bool,
    #[serde(default)]
    pub attuned: bool,
    #[serde(default)]
    pub custom: bool,
    /// For a magic item made from any weapon or armor of a kind (Flame
    /// Tongue): the id of the one it is (a longsword).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub base: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub notes: String,
    /// Fog of war for loot: the player app does not see this item at all.
    #[serde(default, skip_serializing_if = "is_false")]
    pub hidden: bool,
    /// Never sent to players (true nature of an unidentified item, curses...).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub dm_notes: String,
    /// The DM has cursed this one (on top of an item cursed in the library);
    /// see `crate::attunement`. Players see it once the curse is known.
    #[serde(default, skip_serializing_if = "is_false")]
    pub cursed: bool,
    /// The curse is known to the player: they attuned to it, or the DM told
    /// them. Until then their app leaves out the item's "Curse." paragraph.
    #[serde(default, skip_serializing_if = "is_false")]
    pub curse_known: bool,
    /// Used out of the stack: charges spent (a wand), uses of the one in
    /// hand (a healer's kit), or pieces shot from the bundle in hand
    /// (arrows). See [`crate::item_use`].
    #[serde(default, skip_serializing_if = "is_zero")]
    pub spent: u32,
    /// A dawn has come (a long rest) and its charges are owed: the
    /// player rolls what comes back.
    #[serde(default, skip_serializing_if = "is_false")]
    pub dawn: bool,
    /// Its powers used, and the dawns until each comes back (see
    /// [`crate::item_magic`]).
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub used: std::collections::BTreeMap<String, u32>,
    /// Switched on: a blade aflame or readied, a torch burning.
    #[serde(default, skip_serializing_if = "is_false")]
    pub lit: bool,
}

fn is_false(b: &bool) -> bool {
    !*b
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct HitPoints {
    #[serde(default)]
    pub current: i32,
    #[serde(default)]
    pub temp: i32,
    /// If set, replaces the computed maximum (DM override).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_override: Option<i32>,
    /// Taken off the maximum until a long rest (a wight's life drain).
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub max_lost: i32,
    /// Hit dice spent since the last long rest, by die size ("d8" -> 2).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub hit_dice_used: BTreeMap<String, u32>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct DeathSaves {
    #[serde(default)]
    pub successes: u32,
    #[serde(default)]
    pub failures: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Currency {
    #[serde(default)]
    pub cp: u32,
    #[serde(default)]
    pub sp: u32,
    #[serde(default)]
    pub ep: u32,
    #[serde(default)]
    pub gp: u32,
    #[serde(default)]
    pub pp: u32,
}

impl Currency {
    /// What all the coins are worth, in copper.
    pub fn in_copper(&self) -> u64 {
        self.cp as u64 + self.sp as u64 * 10 + self.ep as u64 * 50 + self.gp as u64 * 100 + self.pp as u64 * 1000
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct SpellState {
    /// Known / in spellbook.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub known: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub prepared: Vec<String>,
    /// Slots expended, index 0 = 1st level.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub slots_used: Vec<u32>,
    #[serde(default)]
    pub pact_slots_used: u32,
    /// Slots made from sorcery points (Font of Magic), by level, index 0 =
    /// 1st: on top of the usual ones until a long rest.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extra_slots: Vec<u32>,
}

/// Ability score increase or feat taken at an ASI level.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Advancement {
    /// The class level it comes at.
    pub level: u32,
    /// Which class it belongs to (a multiclassed character gets improvements
    /// from each). Empty: the first class.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub class: String,
    /// e.g. { str = 2 } or { str = 1, con = 1 }
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub ability_increases: BTreeMap<String, i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feat: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Character {
    /// Stable id (file name). Lower-case, no spaces. Defaults to a slug of the name.
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub player: String,
    /// The file of the character's photo in the characters' `portraits/`
    /// folder, sent by the player's app (see [`crate::portraits`]).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub portrait: String,
    /// The 3D model the DM gave it, in the characters' `models/` folder.
    #[serde(default, skip_serializing_if = "crate::model::Model3d::is_none")]
    pub model: crate::model::Model3d,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub species: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub background: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub classes: Vec<ClassLevel>,
    #[serde(default)]
    pub base_abilities: Abilities,
    /// point_buy, standard_array, rolled, manual
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub ability_method: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub advancements: Vec<Advancement>,
    /// Skill keys chosen from class / background options.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skill_proficiencies: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub expertise: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tool_proficiencies: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub languages: Vec<String>,
    /// Extra feats not tied to an advancement (e.g. variant human).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub feats: Vec<String>,
    /// Setting features the DM gave (a dark bargain struck, a curse caught):
    /// ids of [`crate::model::SettingFeature`]s. They work like feats.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub setting_features: Vec<String>,
    /// Tarot cards the DM drew for this character in a Fated Tarot Reading:
    /// card ids of the library's deck (see [`crate::tarot`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fated_tarot: Vec<String>,
    /// The Thread of Fate the character follows, and how far along it
    /// (see [`crate::fateweaving`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fate: Option<crate::fateweaving::Fate>,
    /// This character's player may pick options the character doesn't
    /// qualify for (set by the DM; the campaign setting opens it to all).
    #[serde(default, skip_serializing_if = "is_false")]
    pub allow_rule_breaks: bool,
    /// The build (race, class, scores, level...) is the DM's to change: set
    /// when a game starts, until the DM unlocks it (see [`crate::levelup`]).
    #[serde(default, skip_serializing_if = "is_false")]
    pub locked: bool,
    /// It has been locked before: from then on its player can spend coins
    /// and items but not add any, and a rebuild keeps what happened to it.
    #[serde(default, skip_serializing_if = "is_false")]
    pub played: bool,
    /// Levels the DM gave that the player has not taken yet.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub level_ups: u32,
    /// Picks for features that offer options (Fighting Style, Eldritch
    /// Invocations, Draconic Ancestry...): feature name -> feat ids.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub choices: BTreeMap<String, Vec<String>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inventory: Vec<InventoryItem>,
    #[serde(default)]
    pub hp: HitPoints,
    #[serde(default)]
    pub death_saves: DeathSaves,
    #[serde(default)]
    pub spells: SpellState,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub conditions: Vec<String>,
    /// Spells on the character now (Bless, Mage Armor, Hold Person): their
    /// numbers count on the sheet while they last.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub spell_effects: Vec<SpellOn>,
    #[serde(default)]
    pub exhaustion: u32,
    /// Days without enough food, in halves (see [`crate::wilds`]).
    #[serde(default)]
    pub unfed: u32,
    #[serde(default)]
    pub inspiration: bool,
    /// Human-assigned modifiers: "+1 to AC from the DM", house rules, blessings.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub modifiers: Vec<Modifier>,
    #[serde(default)]
    pub currency: Currency,
    #[serde(default)]
    pub xp: u32,
    /// Gold pieces rolled for starting above 1st level (kept, so a rebuild
    /// doesn't roll again; see `crate::higher_start`).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub start_gold: u32,
    /// How the character lives between adventures (a lifestyle id, see
    /// `crate::downtime`): paid for the days of downtime.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub lifestyle: String,
    /// Long work between adventures: crafting, training, a stronghold.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub projects: Vec<crate::downtime::Project>,
    /// Creatures that stay with them: a familiar, a steed, raised undead.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub companions: Vec<crate::companions::Companion>,
    /// Renown with organizations (an optional campaign rule).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub renown: BTreeMap<String, u32>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub alignment: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub appearance: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub personality: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub ideals: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub bonds: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub flaws: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub backstory: String,
    /// What the player picked from their background's lists that aren't a
    /// personality, ideal, bond or flaw, by list name: `"Criminal specialty"
    /// = "Burglar"`. Kept apart from the backstory, so writing one never
    /// erases the other.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub background_picks: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub notes: String,
    /// The player's entries and timeline (see [`crate::journal`]).
    #[serde(default, skip_serializing_if = "crate::journal::Journal::is_empty")]
    pub journal: crate::journal::Journal,
    /// DM-only notes, stripped from player views.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub dm_notes: String,
    /// What this character's player reads when a death save goes a certain
    /// way (see [`crate::scenes`]). DM-only until sent.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub death_scenes: crate::scenes::DeathScenes,
    /// The prices paid for second chances at life: shown on the sheet.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub consequences: Vec<String>,
    /// Anything else a table wants to track.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub custom: BTreeMap<String, String>,
    /// Features set off this turn that wait for the player to use them
    /// (see [`crate::triggers`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ready: Vec<String>,
    /// A Bardic Inspiration die they hold, to add to one roll.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inspired: Option<Inspired>,
    /// Uses spent of limited features, by feature name (cleared by rests).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub uses: BTreeMap<String, u32>,
    /// Shots fired since a weapon with the reload property was last
    /// reloaded, by the attack's name (rests don't reload it).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub shots_used: BTreeMap<String, u32>,
    /// Ammunition shot since it was last recovered, by item id: half of it
    /// can be found again after the fight.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub ammo_spent: BTreeMap<String, u32>,
    /// Long rests until Divine Intervention may be tried again (7 after it
    /// worked, 1 after it didn't).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub divine_wait: u32,
    /// A bard's Song of Rest has added its die to this one's hit dice
    /// since the last rest.
    #[serde(default, skip_serializing_if = "is_false")]
    pub song_heard: bool,
    /// A druid in a beast's shape (Wild Shape): which, and the hit points
    /// to go back to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wild_shape: Option<crate::wild_shape::WildShape>,
}

impl Character {
    pub fn new(id: impl Into<String>, name: impl Into<String>) -> Self {
        Self { id: id.into(), name: name.into(), ..Default::default() }
    }
    /// Dead: at 0 hit points with three failed death saves, or marked dead by
    /// the DM, or at the sixth level of exhaustion. Only magic
    /// (revivify, raise dead...) or the DM brings a dead character back.
    pub fn is_dead(&self) -> bool {
        self.exhaustion >= 6 || (self.hp.current <= 0 && (self.death_saves.failures >= 3 || self.conditions.iter().any(|c| c == super::DEAD)))
    }
    pub fn total_level(&self) -> u32 {
        self.classes.iter().map(|c| c.level).sum::<u32>().max(1)
    }
    pub fn class_level(&self, class_id: &str) -> u32 {
        self.classes.iter().filter(|c| c.class == class_id).map(|c| c.level).sum()
    }
    pub fn all_feats(&self) -> Vec<String> {
        let mut v = self.feats.clone();
        // the feat a Thread of Fate's Climax gave
        if let Some(f) = self.fate.as_ref().filter(|f| !f.feat.is_empty()) {
            v.push(f.feat.clone());
        }
        for a in &self.advancements {
            if let Some(f) = &a.feat {
                v.push(f.clone());
            }
        }
        v
    }
    /// Copy with everything the player must not see removed.
    pub fn player_view(&self) -> Character {
        let mut c = self.clone();
        c.dm_notes.clear();
        c.death_scenes.clear();
        c.inventory.retain(|i| !i.hidden);
        for i in &mut c.inventory {
            i.dm_notes.clear();
            i.cursed &= i.curse_known;
        }
        c
    }
    /// Make a filesystem-safe id from a display name.
    pub fn slug(name: &str) -> String {
        let mut s: String = name
            .trim()
            .to_lowercase()
            .chars()
            .map(|c| if c.is_alphanumeric() { c } else { '_' })
            .collect();
        while s.contains("__") {
            s = s.replace("__", "_");
        }
        s.trim_matches('_').to_string()
    }
}

/// The nine alignments, row by row: lawful / neutral / chaotic across,
/// good / neutral / evil down.
pub const ALIGNMENTS: [&str; 9] = ["Lawful Good", "Neutral Good", "Chaotic Good", "Lawful Neutral", "Neutral", "Chaotic Neutral", "Lawful Evil", "Neutral Evil", "Chaotic Evil"];

/// Which of the nine alignments a typed one is ("chaotic good", "LG",
/// "true neutral"), if any.
pub fn alignment_of(text: &str) -> Option<&'static str> {
    let t = text.trim().to_lowercase().replace(['-', '_'], " ");
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    let short = ["lg", "ng", "cg", "ln", "n", "cn", "le", "ne", "ce"];
    ALIGNMENTS.iter().zip(short).find(|(a, s)| a.to_lowercase() == t || *s == t).map(|(a, _)| *a).or_else(|| matches!(t.as_str(), "true neutral" | "neutral neutral" | "tn").then_some("Neutral"))
}

#[cfg(test)]
mod alignment_tests {
    use super::*;

    #[test]
    fn typed_alignments_are_recognised() {
        assert_eq!(alignment_of(" chaotic  good "), Some("Chaotic Good"));
        assert_eq!(alignment_of("LE"), Some("Lawful Evil"));
        assert_eq!(alignment_of("True Neutral"), Some("Neutral"));
        assert_eq!(alignment_of("lawful-neutral"), Some("Lawful Neutral"));
        assert_eq!(alignment_of("grumpy"), None);
        assert_eq!(alignment_of(""), None);
    }
}

/// A Bardic Inspiration die given to a character: added to one attack,
/// check or save of theirs, then gone.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Inspired {
    /// `d6`
    pub die: String,
    /// Who gave it.
    pub from: String,
}
