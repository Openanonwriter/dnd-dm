//! Content-pack entries: species, classes, subclasses, backgrounds, items,
//! feats, spells and creatures. Each lives in its own TOML file.

use super::{Abilities, Attack, Feature, Modifier};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Which content table a file belongs to. Determined from the folder it is
/// in (`content/species/*.toml`) or from an explicit `kind = "..."` key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Species,
    Class,
    Subclass,
    Background,
    Item,
    Feat,
    Spell,
    Creature,
    /// A setting's own rules for characters (a dark bargain, a chaotic
    /// curse): see [`SettingFeature`].
    SettingFeature,
    /// A book's own deck, table or list: see [`Extra`].
    Extra,
}

impl Kind {
    pub const ALL: [Kind; 10] =
        [Kind::Species, Kind::Class, Kind::Subclass, Kind::Background, Kind::Item, Kind::Feat, Kind::Spell, Kind::Creature, Kind::SettingFeature, Kind::Extra];

    pub fn folder(self) -> &'static str {
        match self {
            Kind::Species => "species",
            Kind::Class => "classes",
            Kind::Subclass => "subclasses",
            Kind::Background => "backgrounds",
            Kind::Item => "items",
            Kind::Feat => "feats",
            Kind::Spell => "spells",
            Kind::Creature => "creatures",
            Kind::SettingFeature => "setting_features",
            Kind::Extra => "extras",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Kind::Species => "Races",
            Kind::Class => "Classes",
            Kind::Subclass => "Subclasses",
            Kind::Background => "Backgrounds",
            Kind::Item => "Items",
            Kind::Feat => "Feats",
            Kind::Spell => "Spells",
            Kind::Creature => "Creatures",
            Kind::SettingFeature => "Setting Features",
            Kind::Extra => "Extras",
        }
    }
    pub fn from_folder(name: &str) -> Option<Kind> {
        let n = name.to_lowercase();
        Kind::ALL.iter().copied().find(|k| k.folder() == n || n == format!("{:?}", k).to_lowercase() || n.replace('_', "") == format!("{:?}", k).to_lowercase())
    }
}

// ------------------------------------------------------------------ species

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Species {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "medium")]
    pub size: String,
    #[serde(default = "thirty")]
    pub speed: u32,
    /// Extra movement modes, e.g. `fly = 30`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub speeds: BTreeMap<String, u32>,
    #[serde(default)]
    pub darkvision: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub languages: Vec<String>,
    /// Languages of the player's choice this race adds ("one extra language").
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub language_choices: u32,
    /// Tools this race is proficient with; "one of smith's tools, brewer's supplies or mason's tools" is a choice.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tool_proficiencies: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub traits: Vec<Feature>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub modifiers: Vec<Modifier>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    /// Hidden from player apps (DM-only content).
    #[serde(default, skip_serializing_if = "is_false")]
    pub hidden: bool,
    /// A picture of it (a book's art), a file beside its own file. The
    /// DM app's Content screen shows it and can show it to the players.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub picture: String,
    /// Sound kept beside the entry's file (music, a roar), played in the DM app.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub audio: Vec<crate::audio::Track>,
}

fn medium() -> String {
    "Medium".into()
}
fn thirty() -> u32 {
    30
}

// ------------------------------------------------------------------ classes

/// The proficiencies a class gives a character who multiclasses into it.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct MulticlassGrant {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub armor: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub weapons: Vec<String>,
    /// Read like the class's own tool lines ("one musical instrument of your choice").
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tools: Vec<String>,
    /// Skills to choose, from the class's own skill list.
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub skills: u32,
}

impl MulticlassGrant {
    pub fn is_empty(&self) -> bool {
        self.armor.is_empty() && self.weapons.is_empty() && self.tools.is_empty() && self.skills == 0
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct SkillChoice {
    #[serde(default)]
    pub count: u32,
    /// Skill keys to choose from; empty means "any".
    #[serde(default)]
    pub from: Vec<String>,
}

/// A pick of tools: how many, and from which (tool names, as in the rules'
/// tools list; empty means any tool).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct ToolChoice {
    #[serde(default)]
    pub count: u32,
    #[serde(default)]
    pub from: Vec<String>,
}

impl ToolChoice {
    pub fn is_none(&self) -> bool {
        self.count == 0
    }
}

/// The id of the option feat that gives proficiency with a tool:
/// "Navigator's tools" is `tool_navigators_tools`.
pub fn tool_option_id(name: &str) -> String {
    let key: String = name.trim().to_lowercase().replace([' ', '-'], "_");
    format!("tool_{}", key.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').collect::<String>())
}

impl SkillChoice {
    pub fn is_none(&self) -> bool {
        self.count == 0
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Spellcasting {
    /// Spellcasting ability key: int / wis / cha.
    pub ability: String,
    /// `full`, `half`, `third`, `pact` (warlock), or `none`.
    #[serde(default = "full")]
    pub progression: String,
    /// Formula for prepared spells, e.g. "max(1, wis_mod + class.cleric.level)".
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub prepared: String,
    /// Cantrips known by class level (index 0 = level 1). Missing = 0.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cantrips_known: Vec<u32>,
    /// Spells known by class level for "known" casters (bard, sorcerer...).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub spells_known: Vec<u32>,
    #[serde(default)]
    pub ritual_casting: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub focus: String,
    /// Which spell list ids this class may pick from (defaults to its own id).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub spell_lists: Vec<String>,
    /// Spell ids on this class's own list, for spells whose `classes` don't
    /// name it (a homebrew class bringing its list without changing the base
    /// pack's spells). `Library::link_class_lists` adds the class to them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub list: Vec<String>,
    /// Spellbook casters (wizard): spells in the book at 1st level, and how
    /// many more are added at each level after. 0 = no spellbook.
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub spellbook_start: u32,
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub spellbook_per_level: u32,
}

fn is_zero_u32(v: &u32) -> bool {
    *v == 0
}

fn full() -> String {
    "full".into()
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Class {
    pub id: String,
    pub name: String,
    /// A picture of it, a file beside its own file (see [`Entry::pictures`]).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub picture: String,
    /// Sound kept beside the entry's file (music, a roar), played in the DM app.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub audio: Vec<crate::audio::Track>,
    #[serde(default)]
    pub description: String,
    #[serde(default = "eight")]
    pub hit_die: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub primary_abilities: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub saving_throws: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub armor_proficiencies: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub weapon_proficiencies: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tool_proficiencies: Vec<String>,
    #[serde(default)]
    pub skill_choices: SkillChoice,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub starting_equipment: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub features: Vec<Feature>,
    #[serde(default = "three")]
    pub subclass_level: u32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub subclass_label: String,
    #[serde(default = "default_asi")]
    pub asi_levels: Vec<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spellcasting: Option<Spellcasting>,
    /// What a character gets when this is not their first class
    /// (multiclassing): fewer proficiencies than the class gives at 1st level.
    #[serde(default, skip_serializing_if = "MulticlassGrant::is_empty")]
    pub multiclass: MulticlassGrant,
    /// Multiclass prerequisite, e.g. "Strength 13 or Dexterity 13" or
    /// "Dexterity 13 and Wisdom 13"; checked against the character's scores.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub multiclass_prerequisite: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub modifiers: Vec<Modifier>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    /// Hidden from player apps (DM-only content).
    #[serde(default, skip_serializing_if = "is_false")]
    pub hidden: bool,
}

fn eight() -> u32 {
    8
}
fn three() -> u32 {
    3
}
fn default_asi() -> Vec<u32> {
    vec![4, 8, 12, 16, 19]
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Subclass {
    pub id: String,
    pub name: String,
    /// Parent class id.
    pub class: String,
    #[serde(default)]
    pub description: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub features: Vec<Feature>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spellcasting: Option<Spellcasting>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub modifiers: Vec<Modifier>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    /// Hidden from player apps (DM-only content).
    #[serde(default, skip_serializing_if = "is_false")]
    pub hidden: bool,
    /// A picture of it (a book's art), a file beside its own file. The
    /// DM app's Content screen shows it and can show it to the players.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub picture: String,
    /// Sound kept beside the entry's file (music, a roar), played in the DM app.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub audio: Vec<crate::audio::Track>,
}

// ------------------------------------------------------------------ backgrounds

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Background {
    pub id: String,
    pub name: String,
    /// A picture of it, a file beside its own file (see [`Entry::pictures`]).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub picture: String,
    /// Sound kept beside the entry's file (music, a roar), played in the DM app.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub audio: Vec<crate::audio::Track>,
    #[serde(default)]
    pub description: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skill_proficiencies: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tool_proficiencies: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub languages: Vec<String>,
    #[serde(default)]
    pub language_choices: u32,
    /// Skills the player picks on top of `skill_proficiencies` ("Stealth, and
    /// one other from Arcana, History, Religion, Nature"): how many, and
    /// from which (none listed means any skill). Offered as a pick named
    /// by [`Background::skill_pick`].
    #[serde(default, skip_serializing_if = "SkillChoice::is_none")]
    pub skill_choices: SkillChoice,
    /// Tools the player picks on top of `tool_proficiencies` ("one tool of
    /// your choice"): how many, and from which tool names (none listed means
    /// any tool). Offered as a pick named by [`Background::tool_pick`].
    #[serde(default, skip_serializing_if = "ToolChoice::is_none")]
    pub tool_choices: ToolChoice,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feature: Option<Feature>,
    /// Other versions of this background (a spy instead of a criminal...).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub variants: Vec<Feature>,
    /// Suggested characteristics: tables of ideas a player can pick from or
    /// roll on (personality traits, ideals, bonds, flaws, a specialty).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub suggestions: Vec<SuggestionTable>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub starting_equipment: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub modifiers: Vec<Modifier>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    /// Hidden from player apps (DM-only content).
    #[serde(default, skip_serializing_if = "is_false")]
    pub hidden: bool,
}

impl Background {
    /// The pick its `skill_choices` offer, as a feature choosing from the
    /// `skill_<key>` options (the half-elf's skill feats). Its picks are
    /// stored in `Character.choices` under the feature's name, `"<Name> Skill"`.
    pub fn skill_pick(&self) -> Option<Feature> {
        if self.skill_choices.is_none() {
            return None;
        }
        let from = &self.skill_choices.from;
        let options = if from.is_empty() { "skill_choice".to_string() } else { format!("feat:{}", from.iter().map(|k| format!("skill_{}", k.trim())).collect::<Vec<_>>().join(",")) };
        let n = self.skill_choices.count;
        let what = if n == 1 { "one skill".to_string() } else { format!("{n} skills") };
        Some(Feature { name: format!("{} Skill", self.name), level: 1, description: format!("Choose {what} to be proficient in."), options, choose: n.to_string(), ..Default::default() })
    }

    /// The pick its `tool_choices` offer, choosing from the `tool_<name>`
    /// options the library makes from the rules' tools. Its picks are stored
    /// in `Character.choices` under `"<Name> Tool"`.
    pub fn tool_pick(&self) -> Option<Feature> {
        if self.tool_choices.is_none() {
            return None;
        }
        let from = &self.tool_choices.from;
        let options = if from.is_empty() { "tool_choice".to_string() } else { format!("feat:{}", from.iter().map(|t| tool_option_id(t)).collect::<Vec<_>>().join(",")) };
        let n = self.tool_choices.count;
        let what = if n == 1 { "one tool".to_string() } else { format!("{n} tools") };
        Some(Feature { name: format!("{} Tool", self.name), level: 1, description: format!("Choose {what} to be proficient with."), options, choose: n.to_string(), ..Default::default() })
    }
}

/// One table of suggested characteristics on a background.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct SuggestionTable {
    /// "Personality trait", "Ideal", "Criminal specialty"...
    pub name: String,
    /// The character field a pick goes into: personality, ideals, bonds,
    /// flaws, backstory or notes.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub fills: String,
    /// How many to pick (personality traits are usually 2). Default 1.
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub pick: u32,
    pub options: Vec<String>,
}

// ------------------------------------------------------------------ items

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Weapon {
    /// e.g. "1d8"
    pub damage: String,
    #[serde(default)]
    pub damage_type: String,
    /// `simple` or `martial`
    #[serde(default = "simple")]
    pub category: String,
    /// `melee` or `ranged`
    #[serde(default = "melee")]
    pub kind: String,
    /// finesse, light, heavy, two_handed, versatile, thrown, reach, loading, ammunition...
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub properties: Vec<String>,
    /// Two-handed damage for versatile weapons, e.g. "1d10".
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub versatile: String,
    /// "80/320" for ranged/thrown.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub range: String,
    /// Magic bonus to attack and damage.
    #[serde(default)]
    pub bonus: i32,
    /// The reload property: shots it can fire before it must be reloaded
    /// (an action or a bonus action). 0: none.
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub reload: u32,
    /// The burst fire property: a spray over an area instead of one attack.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub burst_fire: Option<BurstFire>,
    /// A proficiency of its own ("firearms"), needed instead of its
    /// category's: proficiency in martial weapons doesn't cover it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub proficiency: String,
    /// The ammunition property: a word in the name of what it shoots
    /// ("arrow"). Unset, it goes by the weapon (a bow shoots arrows, a
    /// crossbow bolts, a sling bullets, a blowgun needles).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub ammo: String,
}

/// What using up an item does: a potion drunk, a kit's use, an ointment.
/// See [`crate::item_use`].
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct OnUse {
    /// The button's word ("Drink", "Apply"); unset, "Drink" for a potion,
    /// else "Use".
    #[serde(skip_serializing_if = "String::is_empty")]
    pub verb: String,
    /// Hit points regained (a formula the player rolls).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub heal: String,
    /// Temporary hit points, for as long as `duration`.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub temp_hp: String,
    /// Damage taken, and its type (a Potion of Poison).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub damage: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub damage_type: String,
    /// A saving throw ("con") at this DC: on a failure `condition` comes.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub save: String,
    #[serde(skip_serializing_if = "is_zero_i32")]
    pub dc: i32,
    /// Conditions it brings for its `duration` ("invisible"), or on a failed save.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub condition: String,
    /// The save is made again at the end of each turn, and ends it.
    #[serde(skip_serializing_if = "is_false")]
    pub repeat_save: bool,
    /// How long it lasts ("1 hour", "1d4 hours": the player rolls the dice).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub duration: String,
    /// A spell whose numbers and conditions it gives, without concentration
    /// (Bless for a Potion of Heroism).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub spell: String,
    /// What it does to the numbers while it lasts.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub modifiers: Vec<Modifier>,
    /// Stabilizes a creature at 0 hit points (a healer's kit).
    #[serde(skip_serializing_if = "is_false")]
    pub stabilize: bool,
    /// Conditions it ends ("poisoned").
    #[serde(skip_serializing_if = "String::is_empty")]
    pub cures: String,
    /// Uses in each one before it is used up (a healer's kit: 10); 0 or 1: one.
    #[serde(skip_serializing_if = "is_zero_u32")]
    pub uses: u32,
    /// It can be used on, or given to, a creature within 5 feet.
    #[serde(skip_serializing_if = "is_false")]
    pub others: bool,
    /// Anything else, in words, for the DM.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub note: String,
}

/// An item's charges: how many, how they come back, and the spells they
/// cast. Left out, they are read from the item's own words; see
/// [`crate::item_use::charges_of`].
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Charges {
    pub max: u32,
    /// Regained each dawn: a formula ("1d6 + 1"), or "all".
    #[serde(skip_serializing_if = "String::is_empty")]
    pub regain: String,
    /// Spending the last one: a d20, and on a 1 the item is destroyed.
    #[serde(skip_serializing_if = "is_false")]
    pub destroy: bool,
    /// The save DC of spells cast from it; 0: the wielder's own.
    #[serde(skip_serializing_if = "is_zero_i32")]
    pub dc: i32,
    /// With a `dc`, the bonus of attacks with those spells; 0: the DC less 8.
    #[serde(skip_serializing_if = "is_zero_i32")]
    pub attack: i32,
    /// The spellcasting ability modifier for them; 0: the wielder's own.
    #[serde(skip_serializing_if = "is_zero_i32")]
    pub ability_mod: i32,
    /// Spending the last one, the item is gone.
    #[serde(skip_serializing_if = "is_false")]
    pub vanish: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub spells: Vec<ChargeSpell>,
}

/// A spell cast from an item's charges.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ChargeSpell {
    pub spell: String,
    /// Charges it takes at its own level (default 1).
    #[serde(skip_serializing_if = "is_zero_u32")]
    pub cost: u32,
    /// One charge per spell level (Cure Wounds from a Staff of Healing).
    #[serde(skip_serializing_if = "is_false")]
    pub per_level: bool,
    /// Each charge past `cost` casts it a level higher (a Wand of Fireballs).
    #[serde(skip_serializing_if = "is_false")]
    pub upcast: bool,
    /// The highest level it is cast at from the item; 0: 9th.
    #[serde(skip_serializing_if = "is_zero_u32")]
    pub max_level: u32,
    /// The level it is cast at ("the 7th-level version"); 0: its own.
    #[serde(skip_serializing_if = "is_zero_u32")]
    pub level: u32,
    /// Cast without spending any charges.
    #[serde(skip_serializing_if = "is_false")]
    pub at_will: bool,
}

/// What an explosive does where it goes off.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Explosive {
    /// How far it can be thrown, in feet (0: it goes off where it is).
    pub range: u32,
    /// Each creature within this many feet of where it goes off.
    pub radius: u32,
    /// Their saving throw ("dex") and its DC; none: no save.
    pub save: String,
    pub dc: i32,
    pub damage: String,
    pub damage_type: String,
    /// A successful save halves the damage (else it avoids it).
    pub save_half: bool,
    /// Anything else, in words (a smoke cloud, longer fuses).
    pub note: String,
}

/// Burst fire: every creature in a cube of `cube` feet within normal range
/// makes a saving throw or takes the weapon's damage; it uses `shots`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct BurstFire {
    #[serde(default)]
    pub cube: u32,
    #[serde(default = "dex_key")]
    pub save: String,
    #[serde(default)]
    pub dc: i32,
    #[serde(default)]
    pub shots: u32,
}

fn dex_key() -> String {
    "dex".into()
}

fn simple() -> String {
    "simple".into()
}
fn melee() -> String {
    "melee".into()
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Armor {
    pub base_ac: i32,
    /// `light`, `medium`, `heavy`, `shield`
    #[serde(default)]
    pub category: String,
    /// Max Dex bonus added. Omit for unlimited (light). 2 for medium, 0 for heavy.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dex_cap: Option<i32>,
    #[serde(default)]
    pub strength_requirement: i32,
    #[serde(default)]
    pub stealth_disadvantage: bool,
    #[serde(default)]
    pub bonus: i32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Item {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// weapon, armor, shield, gear, consumable, wondrous, tool, ammunition...
    #[serde(default = "gear")]
    pub kind: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub cost: String,
    #[serde(default)]
    pub weight: f64,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub rarity: String,
    #[serde(default)]
    pub requires_attunement: bool,
    /// Who may attune to it ("a dwarf", "a spellcaster", "a cleric, druid, or
    /// paladin"). Left out, it is read from the description's
    /// "(requires attunement by ...)"; see [`Item::attuned_by`].
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub attunement_by: String,
    /// Attuning to it curses you: you cannot end the attunement, or put it
    /// down, until the curse is removed. A description with a paragraph that
    /// starts "Curse." (the SRD's way) is cursed without it; see
    /// [`Item::is_cursed`].
    #[serde(default, skip_serializing_if = "is_false")]
    pub cursed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weapon: Option<Weapon>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub armor: Option<Armor>,
    /// A magic item made from any mundane weapon or armor of a kind
    /// (Flame Tongue: "sword"): what it may be made from. The DM picks
    /// one when giving it; see [`Item::fits_base`] for the words.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub base: String,
    /// Added to the base's attack and damage (a weapon) or AC (armor).
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub bonus: i32,
    /// Modifiers applied while the item is equipped (and attuned, if required).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub modifiers: Vec<Modifier>,
    /// Something you throw or light (a bomb, a grenade, a keg of powder):
    /// an action on the sheet that uses one up.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub explosive: Option<Explosive>,
    /// What using one up does (a potion, a healer's kit). A consumable
    /// without it is still used up, and its words go to the DM.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_use: Option<OnUse>,
    /// Its charges, when its words don't say them right.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub charges: Option<Charges>,
    /// The creatures it becomes or calls (ids), when its words don't say it
    /// so the app can tell; how long and how often still come from them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub calls: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    /// Hidden from player apps (DM-only content).
    #[serde(default, skip_serializing_if = "is_false")]
    pub hidden: bool,
    /// A picture of it (a book's art), a file beside its own file. The
    /// DM app's Content screen shows it and can show it to the players.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub picture: String,
    /// Sound kept beside the entry's file (music, a roar), played in the DM app.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub audio: Vec<crate::audio::Track>,
}


fn gear() -> String {
    "gear".into()
}

fn is_zero_i32(v: &i32) -> bool {
    *v == 0
}

/// The mundane swords and axes, by id, for a magic item's `base`.
const SWORDS: [&str; 5] = ["greatsword", "longsword", "rapier", "scimitar", "shortsword"];
const AXES: [&str; 3] = ["battleaxe", "greataxe", "handaxe"];

impl Item {
    /// Cursed: marked so, or a "Curse." paragraph in its description.
    pub fn is_cursed(&self) -> bool {
        self.cursed || self.description.split('\n').any(|l| l.trim_start().starts_with("Curse."))
    }

    /// Who may attune to it, or empty for anyone: the field, or the
    /// description's "(requires attunement by a dwarf)".
    pub fn attuned_by(&self) -> String {
        if !self.attunement_by.trim().is_empty() {
            return self.attunement_by.trim().to_string();
        }
        let Some(at) = self.description.find("requires attunement by ") else { return String::new() };
        let rest = &self.description[at + "requires attunement by ".len()..];
        rest[..rest.find([')', '\n']).unwrap_or(rest.len())].trim().to_string()
    }

    /// A mundane weapon, armor, shield or ammunition a magic item can be made from.
    pub fn is_mundane(&self) -> bool {
        self.base.is_empty() && matches!(self.rarity.as_str(), "" | "common") && self.bonus == 0
    }

    /// Whether `other` fits this magic item's `base`: alternatives split by
    /// commas, and in one alternative every word must hold. Words: `weapon`,
    /// `sword`, `axe`, `armor` (not shields), `shield`, `ammunition`, an armor
    /// category, `melee`/`ranged`, a damage type, or an item id; `-word`
    /// rules one out.
    pub fn fits_base(&self, other: &Item) -> bool {
        if self.base.trim().is_empty() || !other.is_mundane() || other.id == self.id {
            return false;
        }
        self.base.split(',').map(str::trim).filter(|a| !a.is_empty()).any(|alt| alt.split_whitespace().all(|w| match w.strip_prefix('-') {
            Some(not) => !base_word(not, other),
            None => base_word(w, other),
        }))
    }
}

fn base_word(w: &str, it: &Item) -> bool {
    let weapon = it.weapon.as_ref();
    let armor = it.armor.as_ref();
    match w {
        "weapon" => weapon.is_some(),
        "sword" => SWORDS.contains(&it.id.as_str()),
        "axe" => AXES.contains(&it.id.as_str()),
        "armor" => armor.is_some_and(|a| a.category != "shield"),
        "shield" => armor.is_some_and(|a| a.category == "shield"),
        "ammunition" => it.kind == "ammunition",
        "light" | "medium" | "heavy" => armor.is_some_and(|a| a.category == w),
        "melee" | "ranged" => weapon.is_some_and(|x| x.kind == w),
        "slashing" | "piercing" | "bludgeoning" => weapon.is_some_and(|x| x.damage_type == w),
        id => it.id == id,
    }
}

// ------------------------------------------------------------------ feats

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Feat {
    pub id: String,
    pub name: String,
    /// A picture of it, a file beside its own file (see [`Entry::pictures`]).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub picture: String,
    /// Sound kept beside the entry's file (music, a roar), played in the DM app.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub audio: Vec<crate::audio::Track>,
    #[serde(default)]
    pub description: String,
    /// A short version of the description for printouts.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub summary: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub prerequisite: String,
    /// The prerequisite as a formula the app can check, e.g.
    /// `"class.warlock.level >= 5 && feat.pact_blade"`. Besides the usual
    /// variables it can use `feat.<id>`, `spell.<id>` (known or granted),
    /// `species.<id>`, `background.<id>` and `subclass.<id>`, which are 1
    /// when the character has that and 0 otherwise.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub requires: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub modifiers: Vec<Modifier>,
    /// Spell ids granted while the character has this feat or option
    /// (always prepared, not counted against limits).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub spells: Vec<String>,
    /// What using it costs in a fight (`"action"`, `"bonus_action"`,
    /// `"reaction"`, `"free"`, `"passive"`), as for a feature.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub action: String,
    /// A built-in feature it works like, and its own numbers, as for a
    /// feature ([`Feature::works_like`]).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub works_like: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub works_like_with: Option<crate::model::LikeWith>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    /// Hidden from player apps (DM-only content).
    #[serde(default, skip_serializing_if = "is_false")]
    pub hidden: bool,
    /// What the feat asks the player to choose, as features of its own:
    /// `[[features]]` with `options`, `spell_choice` or `expertise`, e.g.
    /// Skilled's `options = "skill_choice,tool_choice"`, `choose = "3"`. They
    /// apply wherever the feat is taken, and so do the features of an option
    /// picked through them (Magic Initiate's class, then that class's spells).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub features: Vec<Feature>,
    /// The ability the feat's spells are cast with, as for a feature: a key
    /// (`"int"`), or `"choice"` for the ability picked under its features
    /// (Fey Touched's +1, Strixhaven Initiate's `casting_choice`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub spellcasting_ability: String,
}

// ------------------------------------------------------------------ spells

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Area {
    /// sphere, cube, cone, line, cylinder
    pub shape: String,
    /// Radius / side / length in feet.
    pub size: u32,
    /// Width for lines (default 5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Spell {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub level: u32,
    #[serde(default)]
    pub school: String,
    #[serde(default)]
    pub casting_time: String,
    #[serde(default)]
    pub range: String,
    #[serde(default)]
    pub components: String,
    #[serde(default)]
    pub duration: String,
    #[serde(default)]
    pub concentration: bool,
    #[serde(default)]
    pub ritual: bool,
    #[serde(default)]
    pub description: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub higher_levels: String,
    /// Class ids whose list contains this spell.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub classes: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub area: Option<Area>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub damage: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub damage_type: String,
    /// Saving throw ability, if any.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub save: String,
    #[serde(default)]
    pub attack: bool,
    /// With `save`: a successful save halves the damage instead of avoiding it.
    #[serde(default, skip_serializing_if = "is_false")]
    pub save_half: bool,
    /// Extra damage or healing per slot level above the spell's own, e.g. "1d6".
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub upcast: String,
    /// Healing formula; `mod` is the caster's spellcasting modifier.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub heal: String,
    /// Brings a dead target back to life with this many hit points
    /// (a formula, or "max" for all of them): revivify, raise dead...
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub revive: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    /// Hidden from player apps (DM-only content).
    #[serde(default, skip_serializing_if = "is_false")]
    pub hidden: bool,
    /// A picture of the spell, such as a book's spell card: a file beside
    /// the spell's own file. The DM app's Content screen shows it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub picture: String,
    /// Sound kept beside the entry's file (music, a roar), played in the DM app.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub audio: Vec<crate::audio::Track>,
    /// How it looks on the map (one of [`crate::spellfx::LOOKS`]), when its
    /// damage, name and school don't say it right.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub animation: String,
    /// Whether its area stays on the map for its duration; unset, the app
    /// goes by its text (see [`crate::spellfx::stays`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stays: Option<bool>,
    /// Conditions it brings (`"paralyzed"`, `"prone, incapacitated"`): on a
    /// failed save, or on each target when there is no save.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub condition: String,
    /// The target saves again at the end of each of its turns, and is free
    /// of it on a success.
    #[serde(default, skip_serializing_if = "is_false")]
    pub repeat_save: bool,
    /// What it does to its targets' numbers while it lasts, as a feature's
    /// modifiers do; `slot` is the slot level it was cast with.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub modifiers: Vec<Modifier>,
    /// Dice its caster's weapon hits add against its target (Hunter's Mark).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub mark: String,
    /// The most creatures it can be aimed at, when it has no area (a
    /// formula; `slot` counts: Hold Person's "1 + (slot - 2)"). Empty: any number.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub targets: String,
    /// The only kinds of creature it works on ("humanoid"); empty: all.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub only: Vec<String>,
    /// Kinds of creature it does nothing to ("undead", "construct").
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub except: Vec<String>,
    /// How many darts, rays or beams it makes, each aimed on its own and
    /// each doing `damage` (a formula; `slot` and `cantrip` count: Magic
    /// Missile's "3 + (slot - 1)", Eldritch Blast's "cantrip"). A target
    /// named twice takes two.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub darts: String,
    /// Hit points of creatures it affects, weakest first, instead of damage
    /// (Sleep's "5d8"; `upcast` adds to it).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub pool: String,
    /// It only works on a creature with this many hit points or fewer, and
    /// then with no save at first (Power Word Stun's 150).
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub max_hp: i32,
    /// Its damage can't take a target below this many hit points (Harm's 1).
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub leaves: i32,
    /// A made save still takes all the damage: the save is against the
    /// rest of what it does (Feeblemind).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub save_keeps_damage: bool,
    /// A hit takes the target's reaction until the start of its next turn (Shocking Grasp).
    #[serde(default, skip_serializing_if = "is_false")]
    pub no_reactions: bool,
    /// Temporary hit points for each target (a formula; `slot` counts).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub temp_hp: String,
    /// A spell the rules treat by name that this one counts as (one of
    /// [`Spell::LIKE`]), as [`Feature::works_like`] does for a feature.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub works_like: String,
    /// What a creature's action has that a spell doesn't, when this is one
    /// (see [`crate::creature_actions`]). Never kept.
    #[serde(skip)]
    pub act: Option<Box<crate::creature_actions::Act>>,
}

impl Spell {
    /// The spells other features name: Eldritch Blast's invocations.
    pub const LIKE: &[&str] = &["Eldritch Blast"];

    /// Whether this is that spell, or works like it.
    pub fn is_like(&self, name: &str) -> bool {
        self.works_like.eq_ignore_ascii_case(name) || self.id == name.to_lowercase().replace(' ', "_")
    }

    /// Healing written as damage of the type "healing" is healing.
    pub fn tidy(&mut self) {
        if self.damage_type.eq_ignore_ascii_case("healing") {
            let was = std::mem::take(&mut self.damage);
            self.damage_type.clear();
            if self.heal.trim().is_empty() {
                self.heal = was;
            }
        }
    }
}

// ------------------------------------------------------------------ creatures

/// A 3D model (see [`crate::stl`]) and how it is set up.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Model3d {
    pub file: String,
    /// Quarter turns that stand it up, for a file made lying down.
    #[serde(default, skip_serializing_if = "no_turns")]
    pub tip: u8,
    /// Quarter turns that bring its front to the front.
    #[serde(default, skip_serializing_if = "no_turns")]
    pub turn: u8,
}

fn no_turns(n: &u8) -> bool {
    *n == 0
}

impl Model3d {
    pub fn is_none(&self) -> bool {
        self.file.is_empty()
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Creature {
    pub id: String,
    pub name: String,
    #[serde(default = "medium")]
    pub size: String,
    /// humanoid, beast, undead...
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub alignment: String,
    #[serde(default = "ten_i")]
    pub ac: i32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub ac_note: String,
    #[serde(default)]
    pub hp: i32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub hp_formula: String,
    #[serde(default = "walk30")]
    pub speed: BTreeMap<String, u32>,
    /// What the stat block says beside its speeds ("hover", "40 ft. in wolf
    /// form") and its skills ("Stealth +6 in dim light or darkness").
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub speed_note: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub skills_note: String,
    #[serde(default)]
    pub abilities: Abilities,
    /// Explicit save bonuses (only proficient ones need listing).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub saves: BTreeMap<String, i32>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub skills: BTreeMap<String, i32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub damage_vulnerabilities: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub damage_resistances: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub damage_immunities: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub condition_immunities: Vec<String>,
    /// Damage under this does nothing (a hit of at least this does it all).
    /// Only for vehicles, buildings and siege weapons: see [`Creature::damage_threshold`].
    #[serde(default, skip_serializing_if = "is_zero_u32", rename = "damage_threshold")]
    pub threshold: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub senses: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub languages: Vec<String>,
    /// "1/4", "1/2", "3" ...
    #[serde(default)]
    pub cr: String,
    #[serde(default)]
    pub xp: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub traits: Vec<Feature>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub actions: Vec<Feature>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bonus_actions: Vec<Feature>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reactions: Vec<Feature>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub legendary_actions: Vec<Feature>,
    /// What goes above the legendary actions: how many it can take, and when.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub legendary_text: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub spells: Vec<String>,
    #[serde(default)]
    pub description: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    /// Its lair, when it can be fought at home. Players' apps never get it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lair: Option<crate::creature_lairs::Lair>,
    /// Its history and lore, written by the DM: the server never sends it to a
    /// player (see [`crate::creature_lore`] for its marks, and a book's lore).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub lore: String,
    /// The creatures it was made from with a template: their lore is about it too.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub made_from: Vec<String>,
    /// The templates put on it (see [`crate::creature_templates`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub templates: Vec<String>,
    /// Hidden from player apps (DM-only content).
    #[serde(default, skip_serializing_if = "is_false")]
    pub hidden: bool,
    /// A picture of it (a book's art), a file beside its own file. The
    /// DM app's Content screen shows it and can show it to the players.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub picture: String,
    /// Sound kept beside the entry's file (music, a roar), played in the DM app.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub audio: Vec<crate::audio::Track>,
    /// More pictures of it (another form, a variant), beside its file.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub alt_pictures: Vec<String>,
    /// A 3D model of it, an STL file beside its own file.
    #[serde(default, skip_serializing_if = "Model3d::is_none")]
    pub model: Model3d,
}

fn ten_i() -> i32 {
    10
}
fn walk30() -> BTreeMap<String, u32> {
    let mut m = BTreeMap::new();
    m.insert("walk".to_string(), 30);
    m
}

impl Creature {
    /// Kinds that can have a damage threshold.
    pub const THRESHOLD_KINDS: [&str; 3] = ["vehicle", "building", "siege"];
    /// Its damage threshold: 0 unless it is a vehicle, a building or a siege weapon.
    pub fn damage_threshold(&self) -> u32 {
        if Self::THRESHOLD_KINDS.iter().any(|k| self.kind.to_lowercase().split(|c: char| !c.is_alphabetic()).any(|w| w == *k)) {
            self.threshold
        } else {
            0
        }
    }
    pub fn proficiency_bonus(&self) -> i32 {
        let cr = parse_cr(&self.cr);
        match cr {
            c if c < 5.0 => 2,
            c if c < 9.0 => 3,
            c if c < 13.0 => 4,
            c if c < 17.0 => 5,
            c if c < 21.0 => 6,
            c if c < 25.0 => 7,
            c if c < 29.0 => 8,
            _ => 9,
        }
    }
    pub fn save_bonus(&self, ability: &str) -> i32 {
        self.saves.get(ability).copied().unwrap_or_else(|| self.abilities.modifier(ability))
    }
    pub fn first_attack(&self) -> Option<(&Feature, &Attack)> {
        self.actions.iter().find_map(|a| a.attack.as_ref().map(|atk| (a, atk)))
    }
}

// ------------------------------------------------------------------ setting features

/// A setting's own rules for characters that fit no other kind: a dark
/// bargain, a curse, a tarot card's blessing, a mark
/// of fate. The DM gives one to a character (`Character.setting_features`),
/// and it then works like a feat: its modifiers, spells and picks apply, and
/// it shows on the sheet under its category.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct SettingFeature {
    pub id: String,
    pub name: String,
    /// A picture of it, a file beside its own file (see [`Entry::pictures`]).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub picture: String,
    /// Sound kept beside the entry's file (music, a roar), played in the DM app.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub audio: Vec<crate::audio::Track>,
    /// What sort of feature it is, as the book names it: "Dark Bargain",
    /// "Chaotic Curse", "Tarot Card"... Features are grouped by it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub category: String,
    #[serde(default)]
    pub description: String,
    /// What it takes to get one, as text ("Strike a bargain with a Fey Lord").
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub prerequisite: String,
    /// The price or drawback, kept apart from what it gives (a bargain's
    /// cost, a curse's way to be lifted).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub cost: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub modifiers: Vec<Modifier>,
    /// Spell ids granted while the character has it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub spells: Vec<String>,
    /// What using it costs in a fight, as for a feature.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub action: String,
    /// The ability its spells are cast with, as for a feat.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub spellcasting_ability: String,
    /// What it gives, as features of its own: picks (`options`,
    /// `spell_choice`), limited uses, attacks. They apply like a feat's.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub features: Vec<Feature>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    /// Hidden from player apps until the DM gives it (a secret curse).
    #[serde(default, skip_serializing_if = "is_false")]
    pub hidden: bool,
}

impl SettingFeature {
    /// The category to show it under: its own, or "Setting Feature".
    pub fn category_label(&self) -> &str {
        if self.category.trim().is_empty() {
            "Setting Feature"
        } else {
            self.category.trim()
        }
    }

    /// The feat it works as on a sheet: the same modifiers, spells and
    /// picks, with its cost after its description.
    pub fn as_feat(&self) -> Feat {
        let mut description = self.description.clone();
        if !self.cost.trim().is_empty() {
            if !description.is_empty() {
                description.push_str("\n\n");
            }
            description.push_str("Cost: ");
            description.push_str(self.cost.trim());
        }
        Feat {
            id: self.id.clone(),
            name: self.name.clone(),
            description,
            prerequisite: self.prerequisite.clone(),
            modifiers: self.modifiers.clone(),
            spells: self.spells.clone(),
            action: self.action.clone(),
            tags: self.tags.clone(),
            hidden: self.hidden,
            features: self.features.clone(),
            spellcasting_ability: self.spellcasting_ability.clone(),
            ..Default::default()
        }
    }
}

/// "1/4" -> 0.25, "3" -> 3.0
pub fn parse_cr(s: &str) -> f64 {
    let s = s.trim();
    if let Some((a, b)) = s.split_once('/') {
        let a: f64 = a.trim().parse().unwrap_or(0.0);
        let b: f64 = b.trim().parse().unwrap_or(1.0);
        if b != 0.0 {
            return a / b;
        }
    }
    s.parse().unwrap_or(0.0)
}

// ------------------------------------------------------------------ extras

/// How an [`Extra`] is used at the table.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ExtraMode {
    /// Entries to read and pick from.
    #[default]
    List,
    /// Draw one at random; drawn ones stay out until shuffled back.
    Deck,
    /// Roll a die; each entry covers a range of rolls.
    Table,
}

impl ExtraMode {
    pub const ALL: [ExtraMode; 3] = [ExtraMode::List, ExtraMode::Deck, ExtraMode::Table];
    pub fn label(self) -> &'static str {
        match self {
            ExtraMode::List => "List",
            ExtraMode::Deck => "Deck",
            ExtraMode::Table => "Table",
        }
    }
}

/// A book's own deck, table or list: a madness table, rumours, an omens
/// deck. Anything a book has that the app has no special place for.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Extra {
    pub id: String,
    pub name: String,
    /// What it is and how it is used.
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub mode: ExtraMode,
    /// For a table: the dice rolled ("1d20", "2d6"). Left empty, a die as
    /// big as the highest roll an entry covers.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub die: String,
    /// Written `[[rows]]` in its file: a file with `entries` holds several
    /// entries of a kind.
    #[serde(default, rename = "rows")]
    pub entries: Vec<ExtraEntry>,
    /// A picture of it, a file beside its own file.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub picture: String,
    /// Sound kept beside the entry's file (music, a roar), played in the DM app.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub audio: Vec<crate::audio::Track>,
    /// DM only. Otherwise players can read it.
    #[serde(default, skip_serializing_if = "is_false")]
    pub hidden: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
}

/// One card, row or item of an [`Extra`].
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct ExtraEntry {
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub text: String,
    /// For a table: the rolls it covers, "4" or "1-3".
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub roll: String,
    /// A picture of it, a file beside the extra's file.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub picture: String,
    /// For the DM only; never sent to players.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub dm_notes: String,
}

impl ExtraEntry {
    /// The rolls it covers: "4" is 4 to 4, "1-3" (or "1–3") 1 to 3.
    pub fn rolls(&self) -> Option<(u32, u32)> {
        let r = self.roll.trim().replace(['–', '—'], "-");
        match r.split_once('-') {
            Some((a, b)) => {
                let (a, b): (u32, u32) = (a.trim().parse().ok()?, b.trim().parse().ok()?);
                Some((a.min(b), a.max(b)))
            }
            None => r.parse().ok().map(|v| (v, v)),
        }
    }
}

impl Extra {
    /// The dice a table is rolled with.
    pub fn table_die(&self) -> String {
        if !self.die.trim().is_empty() {
            return self.die.trim().to_string();
        }
        let top = self.entries.iter().filter_map(|e| e.rolls()).map(|(_, b)| b).max().unwrap_or(self.entries.len().max(1) as u32);
        format!("1d{top}")
    }
    /// The entry a roll lands on.
    pub fn entry_for_roll(&self, roll: u32) -> Option<usize> {
        self.entries.iter().position(|e| e.rolls().map(|(a, b)| roll >= a && roll <= b).unwrap_or(false))
    }
    /// What players may read: no DM notes.
    pub fn for_players(&self) -> Extra {
        let mut x = self.clone();
        for e in &mut x.entries {
            e.dm_notes.clear();
        }
        x
    }
}

/// Any content entry, for generic listing and JSON API output.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Entry {
    Species(Species),
    Class(Class),
    Subclass(Subclass),
    Background(Background),
    Item(Item),
    Feat(Feat),
    Spell(Spell),
    Creature(Creature),
    SettingFeature(SettingFeature),
    Extra(Extra),
}

impl Entry {
    pub fn kind(&self) -> Kind {
        match self {
            Entry::Species(_) => Kind::Species,
            Entry::Class(_) => Kind::Class,
            Entry::Subclass(_) => Kind::Subclass,
            Entry::Background(_) => Kind::Background,
            Entry::Item(_) => Kind::Item,
            Entry::Feat(_) => Kind::Feat,
            Entry::Spell(_) => Kind::Spell,
            Entry::Creature(_) => Kind::Creature,
            Entry::SettingFeature(_) => Kind::SettingFeature,
            Entry::Extra(_) => Kind::Extra,
        }
    }
    pub fn id(&self) -> &str {
        match self {
            Entry::Species(x) => &x.id,
            Entry::Class(x) => &x.id,
            Entry::Subclass(x) => &x.id,
            Entry::Background(x) => &x.id,
            Entry::Item(x) => &x.id,
            Entry::Feat(x) => &x.id,
            Entry::Spell(x) => &x.id,
            Entry::Creature(x) => &x.id,
            Entry::SettingFeature(x) => &x.id,
            Entry::Extra(x) => &x.id,
        }
    }
    pub fn name(&self) -> &str {
        match self {
            Entry::Species(x) => &x.name,
            Entry::Class(x) => &x.name,
            Entry::Subclass(x) => &x.name,
            Entry::Background(x) => &x.name,
            Entry::Item(x) => &x.name,
            Entry::Feat(x) => &x.name,
            Entry::Spell(x) => &x.name,
            Entry::Creature(x) => &x.name,
            Entry::SettingFeature(x) => &x.name,
            Entry::Extra(x) => &x.name,
        }
    }
    /// Its pictures (main one first), as written: files beside its own file.
    pub fn pictures(&self) -> Vec<&str> {
        let more: &[String] = match self {
            Entry::Creature(x) => &x.alt_pictures,
            _ => &[],
        };
        std::iter::once(self.picture()).chain(more.iter().map(String::as_str)).filter(|p| !p.is_empty()).collect()
    }
    /// Its main picture, as written ("" for none).
    pub fn picture(&self) -> &str {
        match self {
            Entry::Species(x) => &x.picture,
            Entry::Class(x) => &x.picture,
            Entry::Subclass(x) => &x.picture,
            Entry::Background(x) => &x.picture,
            Entry::Item(x) => &x.picture,
            Entry::Feat(x) => &x.picture,
            Entry::Spell(x) => &x.picture,
            Entry::Creature(x) => &x.picture,
            Entry::SettingFeature(x) => &x.picture,
            Entry::Extra(x) => &x.picture,
        }
    }
    /// Its sound tracks (files beside the entry's own).
    pub fn audio(&self) -> &[crate::audio::Track] {
        match self {
            Entry::Species(x) => &x.audio,
            Entry::Class(x) => &x.audio,
            Entry::Subclass(x) => &x.audio,
            Entry::Background(x) => &x.audio,
            Entry::Item(x) => &x.audio,
            Entry::Feat(x) => &x.audio,
            Entry::Spell(x) => &x.audio,
            Entry::Creature(x) => &x.audio,
            Entry::SettingFeature(x) => &x.audio,
            Entry::Extra(x) => &x.audio,
        }
    }
    /// Its sound tracks, to change.
    pub fn audio_mut(&mut self) -> &mut Vec<crate::audio::Track> {
        match self {
            Entry::Species(x) => &mut x.audio,
            Entry::Class(x) => &mut x.audio,
            Entry::Subclass(x) => &mut x.audio,
            Entry::Background(x) => &mut x.audio,
            Entry::Item(x) => &mut x.audio,
            Entry::Feat(x) => &mut x.audio,
            Entry::Spell(x) => &mut x.audio,
            Entry::Creature(x) => &mut x.audio,
            Entry::SettingFeature(x) => &mut x.audio,
            Entry::Extra(x) => &mut x.audio,
        }
    }
    /// Its main picture, to change.
    pub fn picture_mut(&mut self) -> &mut String {
        match self {
            Entry::Species(x) => &mut x.picture,
            Entry::Class(x) => &mut x.picture,
            Entry::Subclass(x) => &mut x.picture,
            Entry::Background(x) => &mut x.picture,
            Entry::Item(x) => &mut x.picture,
            Entry::Feat(x) => &mut x.picture,
            Entry::Spell(x) => &mut x.picture,
            Entry::Creature(x) => &mut x.picture,
            Entry::SettingFeature(x) => &mut x.picture,
            Entry::Extra(x) => &mut x.picture,
        }
    }
    pub fn hidden(&self) -> bool {
        match self {
            Entry::Species(x) => x.hidden,
            Entry::Class(x) => x.hidden,
            Entry::Subclass(x) => x.hidden,
            Entry::Background(x) => x.hidden,
            Entry::Item(x) => x.hidden,
            Entry::Feat(x) => x.hidden,
            Entry::Spell(x) => x.hidden,
            Entry::Creature(x) => x.hidden,
            Entry::SettingFeature(x) => x.hidden,
            Entry::Extra(x) => x.hidden,
        }
    }
    pub fn description(&self) -> &str {
        match self {
            Entry::Species(x) => &x.description,
            Entry::Class(x) => &x.description,
            Entry::Subclass(x) => &x.description,
            Entry::Background(x) => &x.description,
            Entry::Item(x) => &x.description,
            Entry::Feat(x) => &x.description,
            Entry::Spell(x) => &x.description,
            Entry::Creature(x) => &x.description,
            Entry::SettingFeature(x) => &x.description,
            Entry::Extra(x) => &x.description,
        }
    }
}

fn is_false(b: &bool) -> bool {
    !*b
}
