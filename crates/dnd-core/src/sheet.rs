//! Character sheet derivation: turns a [`Character`] plus the [`Library`]
//! into every number on a 5e sheet, with a trace of where each bonus came
//! from so the DM can see *why* a value is what it is.

use crate::expr::{self, Env, Mode};
use crate::library::Library;
use crate::model::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct SaveLine {
    pub key: String,
    pub name: String,
    pub bonus: i32,
    pub proficient: bool,
    pub notes: Vec<String>,
    /// Dice that go with the roll (Bless: `1d4`, Bane: `-1d4`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub dice: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct SkillLine {
    pub key: String,
    pub name: String,
    pub ability: String,
    pub bonus: i32,
    pub proficient: bool,
    pub expertise: bool,
    /// Proficient before any expertise: the skills expertise may be picked from.
    #[serde(default)]
    pub trained: bool,
    pub notes: Vec<String>,
}

/// An explosive the character carries.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct ExplosiveLine {
    pub item: String,
    pub name: String,
    pub qty: u32,
    pub explosive: crate::model::Explosive,
    /// Carried without the player knowing (left out of what they see).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct AttackLine {
    pub name: String,
    pub bonus: i32,
    pub damage: String,
    pub damage_type: String,
    pub range: String,
    pub properties: Vec<String>,
    pub notes: Vec<String>,
    /// The same range in numbers, after every modifier (`attack.reach` in
    /// feet, `attack.range` in percent); this is what the table enforces.
    #[serde(default)]
    pub reach: crate::range::Reach,
    /// A weapon with the reload property: shots left, and how many it holds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shots: Option<(u32, u32)>,
    /// A weapon with the burst fire property.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub burst_fire: Option<crate::model::BurstFire>,
    /// Dice that features add to its damage, each rolled with its own type
    /// ("1d8" radiant from Improved Divine Smite); doubled on a critical hit.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extra_damage: Vec<ExtraDamage>,
    /// Dice that features add to its attack roll ("1d4").
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub attack_dice: String,
    /// A magic weapon: resistance to nonmagical attacks doesn't count.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub magical: bool,
    /// A warlock's pact weapon (Thirsting Blade, Lifedrinker).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pact: bool,
    /// The lowest natural roll that is a critical hit (`crit.range`); 0 means 20.
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub crit_range: u32,
    /// More of the weapon's damage dice on a critical hit (`crit.extra_dice`, melee).
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub crit_extra: u32,
    /// A finesse or ranged weapon: Sneak Attack can ride on it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub sneak: bool,
    /// A melee attack made with Strength (Rage, Reckless Attack).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub strength: bool,
    /// What its damage has from being a melee attack with Strength (Rage):
    /// taken off again when the weapon is thrown.
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub strength_damage: i32,
    /// "silvered" or "adamantine": from the weapon's name ("Silvered Longsword").
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub metal: String,
    /// The light weapon in the other hand: a bonus action.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub offhand: bool,
    /// The ammunition property: pieces of it carried (none left: it can't
    /// shoot), and the word for them ("arrow").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ammo: Option<u32>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub ammo_word: String,
    /// Why its attack rolls have disadvantage whatever the target (armor
    /// without proficiency, a heavy weapon in small hands, too much to carry).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub disadvantage: Vec<String>,
    /// The item it is made with, what its magic adds to a hit, and the
    /// charges it has left for that (see [`crate::item_magic`]).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub item: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub strikes: Vec<crate::item_magic::Strike>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item_charges: Option<u32>,
    /// Why it can't be used as things are ("needs two hands: a shield is
    /// in one"); empty: it can.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub no_hands: String,
}

fn is_zero_i32(n: &i32) -> bool {
    *n == 0
}

fn is_zero_u32(n: &u32) -> bool {
    *n == 0
}

/// Extra damage dice on an attack, from a feature.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct ExtraDamage {
    pub dice: String,
    /// Empty: the weapon's own type.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub damage_type: String,
    pub source: String,
    /// Only on a 20 on the d20 (a magic weapon's).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub on_20: bool,
}

/// Advantage or disadvantage a feature gives on a roll.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Edge {
    /// What it is on: `save.dex`, `save.all`, `skill.stealth`, `initiative`.
    pub target: String,
    /// Advantage; otherwise disadvantage.
    pub advantage: bool,
    /// Only when this holds, in the content's words ("vs. poison"); empty: always.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub when: String,
    pub source: String,
}

/// A damage type the character resists, is immune or vulnerable to.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Defense {
    /// `resistance`, `immunity` or `vulnerability`.
    pub kind: String,
    /// `fire`, or `all`, or `spells`.
    pub damage: String,
    /// Only when this holds ("while raging", "nonmagical damage"); empty: always.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub when: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct SpellcastingBlock {
    pub class: String,
    pub class_name: String,
    pub ability: String,
    pub attack_bonus: i32,
    pub save_dc: i32,
    pub prepared_max: Option<i32>,
    pub cantrips_known: u32,
    pub spells_known: Option<u32>,
    pub progression: String,
    /// How many spells of 1st level or higher the character may have chosen
    /// (known casters and spellbooks). None = prepares from the whole class list.
    #[serde(default)]
    pub spell_limit: Option<u32>,
    /// Highest spell level this class can cast now.
    #[serde(default)]
    pub max_spell_level: u32,
    /// Extra spell lists this block may draw from besides its class: the
    /// subclass id (warlock patron spells) and the class's `spell_lists`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lists: Vec<String>,
    #[serde(default)]
    pub ability_mod: i32,
}

/// Spells a feat or trait lets the character cast with an ability of its
/// own (Fey Touched with the ability its +1 went to, a tiefling's
/// Charisma): the numbers to cast them with.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct GrantedCasting {
    /// The feat or trait line, e.g. "Fey Touched" or "Rewarded: Magic Initiate (Wizard)".
    pub source: String,
    pub ability: String,
    pub ability_mod: i32,
    pub attack_bonus: i32,
    pub save_dc: i32,
    pub spells: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct FeatureLine {
    pub name: String,
    pub source: String,
    pub level: u32,
    pub description: String,
    /// The short version for printouts; empty when there is none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub summary: String,
    pub uses: Option<i64>,
    pub recharge: String,
    /// For a feature that offers a choice: the feat tag of its options,
    /// how many to pick, and the feat ids picked so far.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub options: String,
    #[serde(default)]
    pub picks: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub chosen: Vec<String>,
    /// For a feature that offers spells to pick: which ones it allows.
    /// `picks` and `chosen` then count spells (ids) instead of feats.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spell_choice: Option<SpellChoice>,
    /// Spells this feature grants outright.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub spells: Vec<String>,
    /// What using it costs in a fight: "action", "bonus_action", "reaction", "free" or "passive" (empty: not a combat feature).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub action: String,
    /// The built-in feature it works like, and its own numbers for it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub works_like: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub works_like_with: Option<crate::model::LikeWith>,
    /// What using it does, as a spell would, and whose uses it spends.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effect: Option<Box<crate::model::FeatureEffect>>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub uses_from: String,
}


impl FeatureLine {
    /// The text for a printout: the short version, or the description.
    pub fn short(&self) -> &str {
        if self.summary.trim().is_empty() {
            &self.description
        } else {
            &self.summary
        }
    }

    /// A choice whose picks are made: each pick has its own line ("Fortune's
    /// Favor: Skilled"), so lists of features leave this one out.
    pub fn answered_choice(&self) -> bool {
        !self.options.is_empty() && !self.chosen.is_empty()
    }
}
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct InventoryLine {
    pub item: String,
    pub name: String,
    pub qty: u32,
    pub weight: f64,
    pub equipped: bool,
    pub attuned: bool,
    pub kind: String,
    pub notes: String,
    pub hidden: bool,
    pub dm_notes: String,
    /// Needs attunement to work, and who may attune ("a dwarf"; empty: anyone).
    #[serde(default)]
    pub needs_attunement: bool,
    #[serde(default)]
    pub attunement_by: String,
    /// Cursed (the item, or the DM's mark); players see it once it is known.
    #[serde(default)]
    pub cursed: bool,
    #[serde(default)]
    pub curse_known: bool,
    /// The item's description, only for one that is the DM's alone (see
    /// [`crate::Library::dm_only`]): the player app has no copy of it otherwise.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// Its button, when it can be used up ("Drink", "Use"); empty: none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub use_verb: String,
    /// It works on a creature within 5 feet too.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub use_on_others: bool,
    /// Charges (or a kit's uses) left in the one in hand, and how many it holds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub charges: Option<(u32, u32)>,
    /// Ammunition: pieces left in the stack.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ammo: Option<u32>,
    /// Spells its charges cast.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub casts: Vec<ItemCast>,
    /// A dawn has come: its charges are owed, for the player to roll.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub dawn: bool,
    /// What comes back each dawn ("1d6 + 1", "all").
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub regain: String,
    /// It can be switched on and off (a flaming blade, a torch), and is on.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub switch: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub lit: bool,
}

/// A spell an item's charges cast.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct ItemCast {
    pub spell: String,
    pub name: String,
    /// The level it is cast at for the fewest charges, and those charges.
    pub level: u32,
    pub cost: u32,
    /// The most charges it can take (more raise its level); equal to `cost`: no more.
    pub most: u32,
    /// Its save DC; 0: the wielder's own.
    #[serde(default)]
    pub dc: i32,
    /// Used, until it comes back; how often it can be, in words.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub used: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub limit: String,
    /// What it does, in a line.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub what: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub bonus: bool,
    /// It calls creatures: which ones comes from the server.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub calls: bool,
    /// A power of its own, not one of the library's spells: what to aim.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub power: Option<Box<crate::model::Spell>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Proficiencies {
    pub armor: Vec<String>,
    pub weapons: Vec<String>,
    pub tools: Vec<String>,
    pub languages: Vec<String>,
}

/// One modifier after evaluation, kept for the "why" panel.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct ModifierTrace {
    pub target: String,
    pub op: String,
    pub value: String,
    pub resolved: Option<f64>,
    pub source: String,
    pub applied: bool,
    pub reason: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Sheet {
    pub character_id: String,
    pub name: String,
    pub player: String,
    pub species: String,
    pub background: String,
    pub class_line: String,
    pub level: u32,
    pub xp: u32,
    pub next_level_xp: Option<u32>,
    pub alignment: String,
    pub abilities: Abilities,
    pub ability_mods: BTreeMap<String, i32>,
    /// The highest each ability can be raised to by the character's own
    /// species, feats, features and improvements: [`ABILITY_MAX`], plus any
    /// `ability_max.<key>` modifiers (Primal Champion's 24). The DM's own
    /// modifiers, magic items and a base score the DM set higher go past it.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub ability_max: BTreeMap<String, i32>,
    /// Each ability as the character's own bonuses would make it with no
    /// maximum: above [`Sheet::ability_max`] means points are going to waste.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub ability_uncapped: BTreeMap<String, i32>,
    pub proficiency_bonus: i32,
    pub saves: Vec<SaveLine>,
    pub skills: Vec<SkillLine>,
    pub passive_perception: i32,
    pub passive_investigation: i32,
    pub passive_insight: i32,
    pub ac: i32,
    pub ac_breakdown: String,
    pub hp_max: i32,
    pub hp_current: i32,
    pub hp_temp: i32,
    pub hit_dice: BTreeMap<String, u32>,
    pub hit_dice_used: BTreeMap<String, u32>,
    pub initiative: i32,
    pub speed: i32,
    pub speeds: BTreeMap<String, i32>,
    pub darkvision: i32,
    pub size: String,
    pub attacks: Vec<AttackLine>,
    /// Explosives carried: bombs, grenades, kegs of powder.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub explosives: Vec<ExplosiveLine>,
    pub spellcasting: Vec<SpellcastingBlock>,
    /// Spells from feats and traits cast with their own ability.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub granted_casting: Vec<GrantedCasting>,
    /// Damage types the character resists, is immune or vulnerable to,
    /// from `resistance.<type>`, `immunity.<type>` and `vulnerability.<type>`
    /// grants ("Fire", "Bludgeoning (while raging)").
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub damage_resistances: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub damage_immunities: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub damage_vulnerabilities: Vec<String>,
    pub spell_slots: Vec<u32>,
    pub spell_slots_used: Vec<u32>,
    pub pact_slots: Option<(u32, u32)>,
    pub features: Vec<FeatureLine>,
    pub proficiencies: Proficiencies,
    pub inventory: Vec<InventoryLine>,
    pub total_weight: f64,
    pub carrying_capacity: i32,
    /// Armor worn without proficiency in it: disadvantage on Strength and
    /// Dexterity checks, saves and attacks, and no spellcasting.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub armor_untrained: Vec<String>,
    /// Too much to carry, in words ("over 150 lb: speed 5 ft"); empty: fine.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub encumbrance: String,
    /// Ammunition shot since it was last recovered, by item id.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub ammo_spent: BTreeMap<String, u32>,
    pub conditions: Vec<String>,
    /// Spells on the character now, with who cast them and how long they last.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub spell_effects: Vec<crate::model::SpellOn>,
    pub exhaustion: u32,
    pub inspiration: bool,
    pub death_saves: DeathSaves,
    pub currency: Currency,
    pub spells_known: Vec<String>,
    pub spells_prepared: Vec<String>,
    /// Spells granted by features and feats (domain spells, racial magic):
    /// always prepared and never counted against the limits.
    #[serde(default)]
    pub spells_granted: Vec<String>,
    /// Spells a feature lets them cast at will, with no slot (Armor of
    /// Shadows: mage armor).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub at_will: Vec<String>,
    /// A warlock's Mystic Arcanum spells: each once between long rests, with no slot.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub arcanum: Vec<String>,
    /// Ability check bonuses a feature adds to (Jack of All Trades,
    /// Remarkable Athlete), by ability; the others are the modifier.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub checks: BTreeMap<String, i32>,
    /// A druid in a beast's shape: which, and for how long (see
    /// [`crate::wild_shape`]). The numbers above are already the beast's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beast_form: Option<crate::wild_shape::BeastForm>,
    /// The beasts this druid's Wild Shape can take, lowest challenge first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub beast_shapes: Vec<crate::wild_shape::BeastChoice>,
    /// How many skills the character may pick for expertise (rogue, bard).
    #[serde(default)]
    pub expertise_picks: u32,
    /// Sneak Attack's d6s (`attack.sneak_dice`), once a turn; 0 without it.
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub sneak_dice: u32,
    /// Attacks in one Attack action (`attack.count`, Extra Attack).
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub attacks_per_action: u32,
    /// The same with the pact weapon (Thirsting Blade); 1 when no more.
    #[serde(default)]
    pub pact_attacks: u32,
    /// Divine Smite: a slot spent on a melee hit for radiant damage (`attack.smite`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub smite: bool,
    /// Reckless Attack (`attack.reckless`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub reckless: bool,
    /// Spell ranges in percent of what the spell says (target `spell.range`,
    /// e.g. a feat that doubles them sets 200).
    #[serde(default)]
    pub spell_range_pct: u32,
    /// Targets the engine does not know; homebrew can read them.
    pub other: BTreeMap<String, f64>,
    /// Advantage and disadvantage from features, for the rolls themselves:
    /// the table works out which apply ([`Edge::when`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub edges: Vec<Edge>,
    /// Resistances, immunities and vulnerabilities, for dealing damage.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub defenses: Vec<Defense>,
    /// Advantage / disadvantage / notes keyed by target.
    pub notes: BTreeMap<String, Vec<String>>,
    pub warnings: Vec<String>,
    pub trace: Vec<ModifierTrace>,
    pub env: BTreeMap<String, f64>,
}

// ------------------------------------------------------------------ internals

/// The highest an ability score goes from the character's own species,
/// feats, features and improvements (the DM can go past it).
pub const ABILITY_MAX: i32 = 20;

#[derive(Debug, Clone)]
struct Pending {
    m: Modifier,
    source: String,
    /// From the DM or a magic item: not held to the ability maximum.
    past_max: bool,
}

#[derive(Debug, Clone)]
struct Resolved {
    op: ModOp,
    /// The modifier's note: for dice on damage, their damage type.
    kind: String,
    value: f64,
    source: String,
    text: String,
    past_max: bool,
}

struct Engine<'a> {
    lib: &'a Library,
    ch: &'a Character,
    env: Env,
    mods: Vec<Pending>,
    resolved: BTreeMap<String, Vec<Resolved>>,
    features: Vec<(String, Feature)>,
    /// Spells cast with a feat's or trait's own ability: (line, ability key, spells).
    casting: Vec<(String, String, Vec<String>)>,
    /// The group of `casting` that granted spells go to now.
    cast_into: Option<usize>,
    /// The highest spell level the class being gathered could cast alone:
    /// its always-prepared spells (domain, oath, circle) come at that pace.
    spell_cap: Option<u32>,
    sheet: Sheet,
}

/// Where a magic item is worn, when only one thing fits there.
fn worn_place(name: &str) -> Option<&'static str> {
    let n = name.to_lowercase();
    let first = n.split([' ', ',']).next().unwrap_or_default();
    Some(match first {
        "boots" | "slippers" => "place:feet",
        "gloves" | "gauntlets" => "place:hands",
        "bracers" => "place:arms",
        "cloak" | "cape" | "mantle" => "place:shoulders",
        "helm" | "hat" | "circlet" | "headband" | "cap" => "place:head",
        "belt" => "place:waist",
        "goggles" | "eyes" => "place:eyes",
        _ => return None,
    })
}

/// The highest spell level a class casts by itself at this class level
/// (a paladin 5: 2nd; a warlock 5: 3rd).
fn own_max_spell_level(rules: &crate::model::Rules, progression: &str, lvl: u32) -> u32 {
    let own = match progression {
        "full" => lvl,
        "half" if lvl >= 2 => lvl.div_ceil(2),
        "half_up" => lvl.div_ceil(2),
        "third" if lvl >= 3 => lvl.div_ceil(3),
        "pact" => return rules.pact_slots.get((lvl.max(1) as usize - 1).min(rules.pact_slots.len().saturating_sub(1))).map(|p| p.1).unwrap_or(0),
        _ => 0,
    };
    rules.full_caster_slots(own).iter().rposition(|n| *n > 0).map(|i| i as u32 + 1).unwrap_or(0)
}

fn apply_ops(base: f64, list: &[Resolved]) -> f64 {

    let mut v = base;
    for r in list.iter().filter(|r| r.op == ModOp::Set) {
        v = r.value;
    }
    for r in list.iter().filter(|r| r.op == ModOp::Add) {
        v += r.value;
    }
    for r in list.iter().filter(|r| r.op == ModOp::Mul) {
        v *= r.value;
    }
    for r in list.iter().filter(|r| r.op == ModOp::Max) {
        v = v.max(r.value);
    }
    for r in list.iter().filter(|r| r.op == ModOp::Min) {
        v = v.min(r.value);
    }
    v
}

/// The die size of a single-die damage roll: 6 for "1d6", None for "2d6" or "5".
fn die_size(damage: &str) -> Option<i32> {
    damage.trim().strip_prefix("1d")?.parse().ok()
}

pub(crate) fn norm(s: &str) -> String {
    s.trim().to_lowercase().replace([' ', '-'], "_")
}

impl<'a> Engine<'a> {
    fn num(&self, target: &str, base: i32) -> i32 {
        match self.resolved.get(target) {
            Some(list) => apply_ops(base as f64, list).round() as i32,
            None => base,
        }
    }
    fn has_grant(&self, target: &str) -> bool {
        self.resolved.get(target).map(|l| l.iter().any(|r| r.op == ModOp::Grant)).unwrap_or(false)
    }
    fn has_expertise(&self, target: &str) -> bool {
        self.resolved.get(target).map(|l| l.iter().any(|r| r.op == ModOp::Expertise)).unwrap_or(false)
    }
    fn notes_for(&self, target: &str) -> Vec<String> {
        self.sheet.notes.get(target).cloned().unwrap_or_default()
    }
    fn granted(&self, prefix: &str) -> Vec<String> {
        self.resolved
            .iter()
            .filter(|(k, l)| k.starts_with(prefix) && l.iter().any(|r| r.op == ModOp::Grant))
            .map(|(k, _)| k[prefix.len()..].to_string())
            .collect()
    }

    /// The dice added to these targets, to roll with them ("1d4 - 1d4").
    fn dice_on(&self, keys: &[&str]) -> String {
        let dice: Vec<String> = keys.iter().flat_map(|k| self.resolved.get(*k).into_iter().flatten()).filter(|r| !r.text.is_empty() && r.op == ModOp::Add).map(|r| r.text.clone()).collect();
        crate::spell_effects::join_dice(&dice)
    }

    fn push_mods(&mut self, mods: &[Modifier], source: &str) {
        self.push_mods_as(mods, source, false);
    }

    fn push_mods_as(&mut self, mods: &[Modifier], source: &str, past_max: bool) {
        for m in mods {
            let src = if m.source.is_empty() { source.to_string() } else { m.source.clone() };
            self.mods.push(Pending { m: m.clone(), source: src, past_max });
        }
    }

    fn grant_spells(&mut self, spells: &[String]) {
        for s in spells {
            if !self.sheet.spells_granted.contains(s) {
                self.sheet.spells_granted.push(s.clone());
            }
            if let Some((_, _, list)) = self.cast_into.and_then(|i| self.casting.get_mut(i)) {
                if !list.contains(s) {
                    list.push(s.clone());
                }
            }
        }
    }

    /// The ability a feat's or feature's spells are cast with: its own key,
    /// or for `"choice"` the ability picked under the features named in
    /// `picks_of`. Empty when it has none.
    fn casting_ability(&self, own: &str, picks_of: &[&str]) -> String {
        let raw = own.trim();
        let own = norm(own);
        // `as:<feat>`: whatever that feat casts with (Adept of the Black Robes
        // uses Initiate of High Sorcery's)
        if let Some(other) = own.strip_prefix("as:") {
            return match self.lib.feats.get(other.trim()).filter(|f| !f.spellcasting_ability.starts_with("as:")) {
                Some(f) => {
                    let names: Vec<&str> = f.features.iter().map(|x| x.name.as_str()).collect();
                    self.casting_ability(&f.spellcasting_ability, &names)
                }
                None => String::new(),
            };
        }
        // `choice:<feature>`: the ability picked under another feature (a
        // fairy's 3rd-level spell uses the pick of its Fairy Magic)
        let named = raw.strip_prefix("choice:").map(|n| n.trim().to_string());
        let named_list: Vec<&str> = named.iter().map(|n| n.as_str()).collect();
        let picks_of: &[&str] = if named.is_some() { &named_list } else { picks_of };
        if own != "choice" && named.is_none() {
            return own;
        }
        for name in picks_of {
            for id in self.ch.choices.get(*name).map(|v| v.as_slice()).unwrap_or(&[]) {
                let Some(feat) = self.lib.feats.get(id) else { continue };
                for k in ABILITY_KEYS {
                    if feat.tags.iter().any(|t| *t == format!("ability_{k}") || *t == format!("casting_{k}")) {
                        return k.to_string();
                    }
                }
            }
        }
        String::new()
    }

    /// Spells granted from here on go to a casting group of their own (line,
    /// ability); returns the group they went to before, to put back.
    fn cast_as(&mut self, line: &str, ability: String) -> Option<usize> {
        let before = self.cast_into;
        if !ability.is_empty() {
            self.casting.push((line.to_string(), ability, Vec::new()));
            self.cast_into = Some(self.casting.len() - 1);
        }
        before
    }

    /// The damage types granted under `prefix` (`resistance.`), named for the
    /// sheet: "Fire", "All damage", or "Bludgeoning (while raging)" when every
    /// grant of it holds only sometimes.
    fn damage_kinds(&self, prefix: &str) -> Vec<String> {
        let mut out = Vec::new();
        for (k, list) in self.resolved.iter().filter(|(k, _)| k.starts_with(prefix)) {
            let grants: Vec<&Resolved> = list.iter().filter(|r| r.op == ModOp::Grant).collect();
            if grants.is_empty() {
                continue;
            }
            let name = match &k[prefix.len()..] {
                "all" => "All damage".to_string(),
                "spells" => "Damage from spells".to_string(),
                t => titlecase(&t.replace('_', " ")),
            };
            if grants.iter().any(|r| r.text.trim().is_empty()) {
                out.push(name);
            } else {
                let mut notes: Vec<&str> = grants.iter().map(|r| r.text.trim()).collect();
                notes.dedup();
                out.push(format!("{name} ({})", notes.join("; ")));
            }
        }
        // the ones that always hold first, then the ones with a "when"
        out.sort_by_key(|n| n.contains('('));
        out
    }

    fn push_feature(&mut self, f: &Feature, source: &str) {
        self.push_feature_at(f, source, 0);
    }

    /// A feat the character has, as a line named `line` from `source`
    /// ("Feat", or the background or race whose feature gave it): its
    /// modifiers and spells, then the picks it asks for (its own features).
    fn push_feat(&mut self, feat: &Feat, line: String, source: &str, level: u32, depth: u32) {
        let names: Vec<&str> = feat.features.iter().map(|f| f.name.as_str()).collect();
        let ability = self.casting_ability(&feat.spellcasting_ability, &names);
        let before = self.cast_as(&line, ability);
        self.push_mods(&feat.modifiers, &line);
        self.grant_spells(&feat.spells);
        self.features.push((source.to_string(), Feature { name: line, level, description: feat.description.clone(), summary: feat.summary.clone(), action: feat.action.clone(), works_like: feat.works_like.clone(), works_like_with: feat.works_like_with.clone(), ..Default::default() }));
        // an option that offered itself again would never end
        if depth < 4 {
            for sub in &feat.features {
                let sub = Feature { level, ..sub.clone() };
                self.push_feature_at(&sub, source, depth + 1);
            }
        }
        self.cast_into = before;
    }

    fn push_feature_at(&mut self, f: &Feature, source: &str, depth: u32) {
        let ability = self.casting_ability(&f.spellcasting_ability, &[f.name.as_str()]);
        let before = self.cast_as(&f.name, ability);
        self.push_feature_body(f, source, depth);
        self.cast_into = before;
    }

    fn push_feature_body(&mut self, f: &Feature, source: &str, depth: u32) {
        let ch = self.ch;
        let lib = self.lib;
        // Unarmored Defense from a second class isn't gained again
        let again = f.name == "Unarmored Defense" && self.features.iter().any(|(_, x)| x.name == f.name);
        if !again {
            self.push_mods(&f.modifiers, &format!("{source}: {}", f.name));
        }
        // a class's own spells come when that class could cast them (a Life
        // cleric 1 / wizard 9 has no Raise Dead)
        let cap = self.spell_cap;
        let spells: Vec<String> = f.spells.iter().filter(|id| cap.is_none_or(|c| lib.spells.get(*id).is_none_or(|s| s.level <= c))).cloned().collect();
        self.grant_spells(&spells);
        // the same choice from two classes (Fighting Style) is one list of
        // picks: the first of them brings every pick, once
        let repeat = !f.options.is_empty() && self.features.iter().any(|(_, x)| x.name == f.name && !x.options.is_empty());
        self.features.push((source.to_string(), f.clone()));
        if repeat {
            return;
        }
        if let Some(sc) = &f.spell_choice {
            // spells the player picked for it ("one wizard cantrip of your choice")
            let picked: Vec<String> = ch.choices.get(&f.name).cloned().unwrap_or_default();
            for id in &picked {
                match lib.spells.get(id) {
                    Some(sp) if sc.allows(sp) => self.grant_spells(std::slice::from_ref(id)),
                    _ => self.sheet.warnings.push(format!("{}: '{id}' is not {}", f.name, sc.describe())),
                }
            }
        }
        if f.options.is_empty() {
            return;
        }
        // the picks for a choice: feats carrying the option tag
        for id in ch.choices.get(&f.name).map(|v| v.as_slice()).unwrap_or(&[]) {
            match lib.feats.get(id) {
                Some(feat) if crate::builder::option_allows(&f.options, feat) => {
                    self.push_feat(feat, format!("{}: {}", f.name, feat.name), source, f.level, depth);
                }
                _ => self.sheet.warnings.push(format!("{}: '{id}' is not one of its options", f.name)),
            }
        }
    }

    /// Gather every modifier & feature from the character's choices.
    fn gather(&mut self) {
        let ch = self.ch;
        let lib = self.lib;
        if let Some(sp) = lib.species.get(&ch.species) {
            self.push_mods(&sp.modifiers, &sp.name);
            // species traits can unlock at a character level (tiefling magic)
            for t in sp.traits.iter().filter(|t| t.level <= ch.total_level()) {
                self.push_feature(t, &sp.name);
            }
        } else if !ch.species.is_empty() {
            self.sheet.warnings.push(format!("unknown race '{}'", ch.species));
        }
        if let Some(bg) = lib.backgrounds.get(&ch.background) {
            self.push_mods(&bg.modifiers, &bg.name);
            if let Some(f) = bg.skill_pick() {
                self.push_feature(&f, &bg.name);
            }
            if let Some(f) = bg.tool_pick() {
                self.push_feature(&f, &bg.name);
            }
            if let Some(f) = &bg.feature {
                self.push_feature(f, &bg.name);
            }
        } else if !ch.background.is_empty() {
            self.sheet.warnings.push(format!("unknown background '{}'", ch.background));
        }
        for cl in &ch.classes {
            match lib.classes.get(&cl.class) {
                Some(class) => {
                    self.spell_cap = class.spellcasting.as_ref().map(|sc| own_max_spell_level(&lib.rules, &sc.progression, cl.level));
                    self.push_mods(&class.modifiers, &class.name);
                    for f in class.features.iter().filter(|f| f.level <= cl.level) {
                        self.push_feature(f, &class.name);
                    }
                    if let Some(sub_id) = &cl.subclass {
                        match lib.subclasses.get(sub_id) {
                            Some(sub) => {
                                self.push_mods(&sub.modifiers, &sub.name);
                                for f in sub.features.iter().filter(|f| f.level <= cl.level) {
                                    self.push_feature(f, &sub.name);
                                }
                            }
                            None => self.sheet.warnings.push(format!("unknown subclass '{sub_id}'")),
                        }
                    }
                }
                None => self.sheet.warnings.push(format!("unknown class '{}'", cl.class)),
            }
            self.spell_cap = None;
        }
        for feat_id in ch.all_feats() {
            match lib.feats.get(&feat_id) {
                Some(feat) => {
                    // a feat taken at an improvement is from that level
                    let level = ch.advancements.iter().find(|a| a.feat.as_deref() == Some(feat_id.as_str())).map(|a| a.level).unwrap_or(1);
                    self.push_feat(feat, feat.name.clone(), "Feat", level, 0);
                }
                None => self.sheet.warnings.push(format!("unknown feat '{feat_id}'")),
            }
        }
        // what the setting brings (a dark bargain, a curse): like a feat,
        // listed under its category
        for id in &ch.setting_features {
            match lib.setting_features.get(id) {
                Some(sf) => self.push_feat(&sf.as_feat(), sf.name.clone(), sf.category_label(), 1, 0),
                None => self.sheet.warnings.push(format!("unknown setting feature '{id}'")),
            }
        }
        // cards drawn for the character in a Fated Tarot Reading: the card
        // and what the reader said (the reward it leads to stays the DM's)
        for id in &ch.fated_tarot {
            match lib.tarot.card(id) {
                Some(c) => {
                    let said = if c.fated_reading.is_empty() { &c.upright } else { &c.fated_reading };
                    let mut description = String::new();
                    if !c.figure.is_empty() {
                        description.push_str(&format!("{} ({}). ", c.name, c.figure));
                    }
                    description.push_str(said);
                    self.sheet.features.push(FeatureLine { name: format!("Fated Tarot: {}", c.name), source: "Fated Tarot Reading".into(), level: 1, description, ..Default::default() });
                }
                None => self.sheet.warnings.push(format!("unknown tarot card '{id}'")),
            }
        }
        // what a second chance at life cost
        for c in &ch.consequences {
            self.sheet.features.push(FeatureLine { name: "2nd chance".into(), source: "Consequence".into(), level: 1, description: c.clone(), ..Default::default() });
        }
        // a Thread of Fate's Confrontation: +2 to one ability, which may go up to 24
        if let Some(k) = ch.fate.as_ref().map(|f| norm(&f.ability)).filter(|k| !k.is_empty()) {
            let source = "Thread of Fate: Confrontation".to_string();
            self.mods.push(Pending { m: Modifier::new(format!("ability.{k}"), ModOp::Add, "2"), source: source.clone(), past_max: false });
            self.mods.push(Pending { m: Modifier::new(format!("ability_max.{k}"), ModOp::Max, crate::fateweaving::FATE_ABILITY_MAX.to_string()), source, past_max: false });
        }
        for adv in &ch.advancements {
            for (k, v) in &adv.ability_increases {
                self.mods.push(Pending {
                    m: Modifier::new(format!("ability.{}", norm(k)), ModOp::Add, v.to_string()),
                    source: format!("Level {} ASI", adv.level),
                    past_max: false,
                });
            }
        }
        // the same magic item twice works once (three Rings of Protection are +1),
        // and so does a second thing worn in the same place (two pairs of boots)
        let mut working: Vec<String> = Vec::new();
        for inv in &ch.inventory {
            if !inv.equipped || inv.custom {
                continue;
            }
            if let Some(item) = crate::lingering::worn(lib, ch, inv) {
                if item.requires_attunement && !inv.attuned {
                    continue;
                }
                if !item.modifiers.is_empty() || !item.rarity.trim().is_empty() {
                    let place = worn_place(&item.name);
                    if working.contains(&item.id) || place.is_some_and(|p| working.iter().any(|w| w == p)) {
                        self.sheet.warnings.push(format!("{}: {} already worn, so this one does nothing", item.name, if working.contains(&item.id) { "one is".to_string() } else { format!("something on the {} is", place.unwrap_or_default().trim_start_matches("place:")) }));
                        continue;
                    }
                    working.push(item.id.clone());
                    working.extend(place.map(str::to_string));
                }
                // magic items (a Belt of Giant Strength) go past the maximum
                self.push_mods_as(&item.modifiers, &item.name, true);
            }
        }
        // and so does whatever the DM gives by hand
        self.push_mods_as(&ch.modifiers, "Custom", true);
        // spells on the character now: Bless, Mage Armor, Haste
        for e in &ch.spell_effects {
            self.push_mods_as(&e.modifiers, &e.name, true);
        }
    }

    /// Evaluate every pending modifier whose target starts with `prefix`
    /// (or all, if empty) against the current env.
    fn resolve(&mut self, prefix: &str) {
        let level = self.ch.total_level();
        let pending = std::mem::take(&mut self.mods);
        let mut keep = Vec::new();
        for p in pending {
            let target = norm(&p.m.target);
            if !prefix.is_empty() && !target.starts_with(prefix) {
                keep.push(p);
                continue;
            }
            let mut trace = ModifierTrace {
                target: target.clone(),
                op: format!("{:?}", p.m.op).to_lowercase(),
                value: p.m.value.clone(),
                resolved: None,
                source: p.source.clone(),
                applied: false,
                reason: String::new(),
            };
            if p.m.min_level > level {
                trace.reason = format!("needs level {}", p.m.min_level);
                self.sheet.trace.push(trace);
                continue;
            }
            match expr::eval_cond(&p.m.condition, &self.env) {
                Ok(true) => {}
                Ok(false) => {
                    trace.reason = format!("condition false: {}", p.m.condition);
                    self.sheet.trace.push(trace);
                    continue;
                }
                Err(e) => {
                    trace.reason = format!("condition error: {e}");
                    self.sheet.warnings.push(format!("{}: {}", p.source, trace.reason));
                    self.sheet.trace.push(trace);
                    continue;
                }
            }
            match p.m.op {
                ModOp::Grant | ModOp::Expertise => {
                    self.resolved.entry(target.clone()).or_default().push(Resolved {
                        op: p.m.op,
                        kind: String::new(),
                        value: 0.0,
                        source: p.source.clone(),
                        past_max: p.past_max,
                        // a grant's note: when it holds ("while raging")
                        text: p.m.note.clone(),
                    });
                    trace.applied = true;
                }
                ModOp::Advantage | ModOp::Disadvantage | ModOp::Note => {
                    let label = match p.m.op {
                        ModOp::Advantage => "advantage",
                        ModOp::Disadvantage => "disadvantage",
                        _ => "note",
                    };
                    let text = if p.m.note.is_empty() && p.m.value.is_empty() {
                        format!("{label} ({})", p.source)
                    } else if p.m.op == ModOp::Note {
                        format!("{} ({})", if p.m.note.is_empty() { &p.m.value } else { &p.m.note }, p.source)
                    } else {
                        format!("{label}: {} ({})", if p.m.note.is_empty() { &p.m.value } else { &p.m.note }, p.source)
                    };
                    if p.m.op != ModOp::Note {
                        self.sheet.edges.push(Edge { target: target.clone(), advantage: p.m.op == ModOp::Advantage, when: p.m.note.trim().to_string(), source: p.source.clone() });
                    }
                    self.sheet.notes.entry(target.clone()).or_default().push(text);
                    trace.applied = true;
                }
                _ => {
                    let value_src = if p.m.value.trim().is_empty() { "0" } else { p.m.value.as_str() };
                    match expr::eval(value_src, &self.env, Mode::Average, None) {
                        Ok(r) => {
                            trace.resolved = Some(r.value);
                            trace.applied = true;
                            let text = if r.rolls.is_empty() { String::new() } else { value_src.to_string() };
                            // dice are rolled where they're used (damage, an attack roll),
                            // never averaged into a number; elsewhere they can't count
                            let dice = !text.is_empty() && p.m.op == ModOp::Add;
                            if dice && !(target.starts_with("damage.") || target.starts_with("attack.")) {
                                self.sheet.warnings.push(format!("{} -> {}: dice ({value_src}) can only be rolled on damage or an attack roll; it counts 0 here", p.source, target));
                            }
                            self.resolved.entry(target.clone()).or_default().push(Resolved {
                                op: p.m.op,
                                kind: p.m.note.clone(),
                                value: if dice { 0.0 } else { r.value },
                                source: p.source.clone(),
                                past_max: p.past_max,
                                text,
                            });
                        }
                        Err(e) => {
                            trace.reason = format!("value error: {e}");
                            self.sheet.warnings.push(format!("{} -> {}: {}", p.source, target, trace.reason));
                        }
                    }
                }
            }
            if !p.m.note.is_empty() && matches!(p.m.op, ModOp::Add | ModOp::Set | ModOp::Max | ModOp::Min | ModOp::Mul) {
                self.sheet.notes.entry(target.clone()).or_default().push(format!("{} ({})", p.m.note, p.source));
            }
            self.sheet.trace.push(trace);
        }
        self.mods = keep;
    }

    fn run(mut self) -> Sheet {
        let ch = self.ch;
        let lib = self.lib;
        let rules = &lib.rules;
        let level = ch.total_level();

        // ---- identity
        self.sheet.character_id = ch.id.clone();
        self.sheet.name = ch.name.clone();
        self.sheet.player = ch.player.clone();
        self.sheet.alignment = ch.alignment.clone();
        self.sheet.level = level;
        self.sheet.xp = ch.xp;
        self.sheet.next_level_xp = rules.xp_thresholds.get(level as usize).copied();
        self.sheet.species = lib.species.get(&ch.species).map(|s| s.name.clone()).unwrap_or_else(|| ch.species.clone());
        self.sheet.background =
            lib.backgrounds.get(&ch.background).map(|s| s.name.clone()).unwrap_or_else(|| ch.background.clone());
        self.sheet.class_line = ch
            .classes
            .iter()
            .map(|c| {
                let cname = lib.classes.get(&c.class).map(|k| k.name.clone()).unwrap_or_else(|| c.class.clone());
                match c.subclass.as_ref().and_then(|s| lib.subclasses.get(s)) {
                    Some(sub) => format!("{} ({}) {}", cname, sub.name, c.level),
                    None => format!("{} {}", cname, c.level),
                }
            })
            .collect::<Vec<_>>()
            .join(" / ");
        self.sheet.size = lib.species.get(&ch.species).map(|s| s.size.clone()).unwrap_or_else(|| "Medium".into());

        // ---- base env
        self.env.set("level", level as f64);
        self.env.set("xp", ch.xp as f64);
        for cl in &ch.classes {
            self.env.set(format!("class.{}.level", cl.class), ch.class_level(&cl.class) as f64);
        }
        for k in ABILITY_KEYS {
            let s = ch.base_abilities.get(k).unwrap_or(10);
            self.env.set(k, s as f64);
            self.env.set(format!("{k}_mod"), ability_mod(s) as f64);
        }
        let pb_base = rules.proficiency_bonus(level);
        self.env.set("pb", pb_base as f64);
        self.env.set("proficiency_bonus", pb_base as f64);
        // `chose.<id>` for each option picked, for conditions that depend on a
        // pick (a dragonborn resists their ancestry's damage)
        for ids in ch.choices.values() {
            for id in ids {
                self.env.set(format!("chose.{}", norm(id)), 1.0);
            }
        }

        self.gather();

        // ---- abilities (first pass: only ability.* modifiers, conditions may use base scores)
        self.resolve("ability.");
        self.resolve("ability_max.");
        let mut abilities = ch.base_abilities;
        for k in ABILITY_KEYS {
            let base = ch.base_abilities.get(k).unwrap_or(10);
            // the character's own bonuses stop at the maximum (a base score
            // the DM set higher stands); the DM's and magic items' go on top
            let max = self.num(&format!("ability_max.{k}"), ABILITY_MAX).max(base);
            let list = self.resolved.get(&format!("ability.{k}")).cloned().unwrap_or_default();
            let (past, own): (Vec<Resolved>, Vec<Resolved>) = list.into_iter().partition(|r| r.past_max);
            let uncapped = apply_ops(base as f64, &own).round() as i32;
            // an item's "+2, to a maximum of 20": it never lowers a higher score
            let cap_of = |r: &Resolved| (r.op == ModOp::Add).then(|| r.kind.to_lowercase().split("to a maximum of ").nth(1).and_then(|n| n.split(|c: char| !c.is_ascii_digit()).next()?.parse::<i32>().ok())).flatten();
            let (capped, past): (Vec<Resolved>, Vec<Resolved>) = past.into_iter().partition(|r| cap_of(r).is_some());
            let mut v = apply_ops(uncapped.min(max) as f64, &past).round() as i32;
            for r in &capped {
                v = v.max((v + r.value.round() as i32).min(cap_of(r).unwrap_or(v)));
            }
            self.sheet.ability_max.insert(k.to_string(), max);
            self.sheet.ability_uncapped.insert(k.to_string(), uncapped);
            abilities.set(k, v);
            self.env.set(k, v as f64);
            self.env.set(format!("{k}_mod"), ability_mod(v) as f64);
            self.sheet.ability_mods.insert(k.to_string(), ability_mod(v));
        }
        self.sheet.abilities = abilities;

        // ---- proficiency bonus
        self.resolve("proficiency_bonus");
        let pb = self.num("proficiency_bonus", pb_base);
        self.env.set("pb", pb as f64);
        self.env.set("proficiency_bonus", pb as f64);
        self.sheet.proficiency_bonus = pb;

        // ---- equipment facts, so conditions can say `armored`, `shield`, `armor_heavy`
        let mut armored = 0.0;
        let mut has_shield = 0.0;
        let mut armor_cat = String::new();
        for inv in ch.inventory.iter().filter(|i| i.equipped && !i.custom) {
            if let Some(item) = lib.item_for(inv) {
                if let Some(a) = &item.armor {
                    if a.category == "shield" || item.kind == "shield" {
                        has_shield = 1.0;
                    } else {
                        armored = 1.0;
                        armor_cat = norm(&a.category);
                    }
                }
            }
        }
        // the character's conditions, for modifiers that hold only in one ("raging")
        // one a feature asks about is 0 when they don't have it, not unknown
        self.env.set("raging", 0.0);
        for c in &ch.conditions {
            self.env.set(norm(c), 1.0);
        }
        self.env.set("armored", armored);
        self.env.set("shield", has_shield);
        for cat in ["light", "medium", "heavy"] {
            self.env.set(format!("armor_{cat}"), if armor_cat == cat { 1.0 } else { 0.0 });
        }

        // ---- everything else
        // "a flying speed equal to your walking speed" (a potion): the walking one before anything changes it
        self.env.set("walk_speed", self.lib.species.get(&self.ch.species).map_or(30.0, |s| s.speed as f64));
        self.resolve("");

        // ---- proficiencies
        let first_class = ch.classes.first().and_then(|c| lib.classes.get(&c.class));
        let mut save_prof: BTreeSet<String> = first_class.map(|c| c.saving_throws.iter().map(|s| norm(s)).collect()).unwrap_or_default();
        let base_saves = save_prof.clone();
        save_prof.extend(self.granted("proficiency.save."));
        let mut skill_prof: BTreeSet<String> = ch.skill_proficiencies.iter().map(|s| norm(s)).collect();
        if let Some(bg) = lib.backgrounds.get(&ch.background) {
            skill_prof.extend(bg.skill_proficiencies.iter().map(|s| norm(s)));
        }
        let base_skills = skill_prof.clone();
        skill_prof.extend(self.granted("proficiency.skill."));
        let mut expertise: BTreeSet<String> = ch.expertise.iter().map(|s| norm(s)).collect();
        for s in rules.skills.iter() {
            if self.has_expertise(&format!("skill.{}", s.key)) {
                expertise.insert(s.key.clone());
            }
        }
        let mut armor: BTreeSet<String> = BTreeSet::new();
        let mut weapons: BTreeSet<String> = BTreeSet::new();
        let mut tools: BTreeSet<String> = ch.tool_proficiencies.iter().filter(|s| !s.trim().is_empty()).map(|s| norm(s)).collect();
        // tools given outright; "one musical instrument" and the like are the player's picks above
        let given = |lines: &[String]| -> Vec<String> {
            lines.iter().filter_map(|l| match crate::builder::read_tool_line(rules, l) {
                crate::builder::ToolLine::Fixed(t) => Some(norm(&t)),
                _ => None,
            }).collect()
        };
        let mut languages: BTreeSet<String> = ch.languages.iter().filter(|l| !l.trim().is_empty()).cloned().collect();
        // the first class gives all its proficiencies; a class taken later
        // (multiclassing) only what multiclassing into it gives
        for (i, cl) in ch.classes.iter().enumerate() {
            if let Some(c) = lib.classes.get(&cl.class) {
                if i == 0 {
                    armor.extend(c.armor_proficiencies.iter().map(|s| norm(s)));
                    weapons.extend(c.weapon_proficiencies.iter().map(|s| norm(s)));
                    tools.extend(given(&c.tool_proficiencies));
                } else {
                    armor.extend(c.multiclass.armor.iter().map(|s| norm(s)));
                    weapons.extend(c.multiclass.weapons.iter().map(|s| norm(s)));
                    tools.extend(given(&c.multiclass.tools));
                }
            }
        }
        if let Some(bg) = lib.backgrounds.get(&ch.background) {
            tools.extend(given(&bg.tool_proficiencies));
            languages.extend(bg.languages.iter().cloned());
        }
        if let Some(sp) = lib.species.get(&ch.species) {
            languages.extend(sp.languages.iter().cloned());
            tools.extend(given(&sp.tool_proficiencies));
        }
        armor.extend(self.granted("proficiency.armor."));
        weapons.extend(self.granted("proficiency.weapon."));
        tools.extend(self.granted("proficiency.tool."));
        // "deep_speech" is the rules' "Deep Speech"
        languages.extend(self.granted("proficiency.language.").into_iter().map(|l| rules.languages.iter().find(|x| norm(x) == l).cloned().unwrap_or_else(|| titlecase(&l.replace('_', " ")))));
        self.sheet.proficiencies = Proficiencies {
            armor: armor.iter().cloned().collect(),
            weapons: weapons.iter().cloned().collect(),
            tools: tools.iter().cloned().collect(),
            languages: languages.iter().cloned().collect(),
        };

        // ---- damage resistances, immunities and vulnerabilities
        self.sheet.damage_resistances = self.damage_kinds("resistance.");
        self.sheet.damage_immunities = self.damage_kinds("immunity.");
        self.sheet.damage_vulnerabilities = self.damage_kinds("vulnerability.");
        // Fiendish Resilience: the damage type picked at the last rest
        if self.features.iter().any(|(_, f)| f.name == "Fiendish Resilience" || f.works_like == "Fiendish Resilience") {
            if let Some(t) = self.ch.choices.get("Fiendish Resilience").and_then(|v| v.first()).cloned() {
                if !self.sheet.damage_resistances.contains(&t) {
                    self.sheet.damage_resistances.push(t.clone());
                }
                self.sheet.defenses.push(Defense { kind: "resistance".into(), damage: t, when: "Fiendish Resilience".into() });
            }
        }
        for kind in ["resistance", "immunity", "vulnerability"] {
            let prefix = format!("{kind}.");
            for (k, list) in self.resolved.iter().filter(|(k, _)| k.starts_with(&prefix)) {
                for r in list.iter().filter(|r| r.op == ModOp::Grant) {
                    self.sheet.defenses.push(Defense { kind: kind.into(), damage: k[prefix.len()..].to_string(), when: r.text.trim().to_string() });
                }
            }
        }

        // ---- saves
        let save_all = self.num("save.all", 0);
        for k in ABILITY_KEYS {
            let proficient = save_prof.contains(k);
            let base = abilities.modifier(k) + if proficient { pb } else { 0 } + save_all;
            let bonus = self.num(&format!("save.{k}"), base);
            let mut notes = self.notes_for(&format!("save.{k}"));
            notes.extend(self.notes_for("save.all"));
            let dice = self.dice_on(&[&format!("save.{k}"), "save.all"]);
            self.sheet.saves.push(SaveLine { key: k.to_string(), name: ability_name(k).to_string(), bonus, proficient, notes, dice });
            self.env.set(format!("save.{k}"), bonus as f64);
        }

        // ---- skills
        let skill_all = self.num("skill.all", 0);
        // half proficiency on checks without it: Jack of All Trades (rounded
        // down, any check), Remarkable Athlete (rounded up, Str, Dex, Con)
        let jack = self.features.iter().any(|(_, f)| f.name == "Jack of All Trades" || f.works_like == "Jack of All Trades");
        let athlete = self.features.iter().any(|(_, f)| f.name == "Remarkable Athlete" || f.works_like == "Remarkable Athlete");
        let half = |ability: &str| {
            let mut h = if jack { pb / 2 } else { 0 };
            if athlete && matches!(ability, "str" | "dex" | "con") {
                h = h.max((pb + 1) / 2);
            }
            h
        };
        for k in ["str", "dex", "con", "int", "wis", "cha"] {
            if half(k) > 0 {
                self.sheet.checks.insert(k.to_string(), abilities.modifier(k) + half(k));
            }
        }
        for s in &rules.skills {
            let proficient = skill_prof.contains(&s.key);
            let exp = expertise.contains(&s.key);
            let prof_bonus = if exp { pb * 2 } else if proficient { pb } else { half(&s.ability) };
            let base = abilities.modifier(&s.ability) + prof_bonus + skill_all;
            let bonus = self.num(&format!("skill.{}", s.key), base);
            let mut notes = self.notes_for(&format!("skill.{}", s.key));
            notes.extend(self.notes_for("skill.all"));
            self.sheet.skills.push(SkillLine {
                key: s.key.clone(),
                name: s.name.clone(),
                ability: s.ability.clone(),
                bonus,
                proficient: proficient || exp,
                expertise: exp,
                trained: proficient,
                notes,
            });
            self.env.set(format!("skill.{}", s.key), bonus as f64);
        }
        let skill_bonus = |sheet: &Sheet, key: &str| sheet.skills.iter().find(|s| s.key == key).map(|s| s.bonus).unwrap_or(0);
        self.sheet.passive_perception = self.num("passive.perception", 10 + skill_bonus(&self.sheet, "perception"));
        self.sheet.passive_investigation = self.num("passive.investigation", 10 + skill_bonus(&self.sheet, "investigation"));
        self.sheet.passive_insight = self.num("passive.insight", 10 + skill_bonus(&self.sheet, "insight"));

        // ---- armor class
        let dex_mod = abilities.modifier("dex");
        let mut candidates: Vec<(String, i32)> = vec![("Unarmored (10 + Dex)".into(), 10 + dex_mod)];
        let mut shield = 0;
        let mut shield_name = String::new();
        let mut untrained: Vec<String> = Vec::new();
        let mut heavy_penalty = false;
        for inv in ch.inventory.iter().filter(|i| i.equipped && !i.custom) {
            if let Some(item) = crate::lingering::worn(lib, ch, inv) {
                if let Some(a) = &item.armor {
                    // worn without proficiency: disadvantage, and no spells
                    let shield_kind = a.category == "shield" || item.kind == "shield";
                    let cat = if shield_kind { "shield".to_string() } else { norm(&a.category) };
                    let trained = cat.is_empty() || armor.contains(&cat) || armor.contains(&format!("{cat}s")) || armor.contains(&format!("{cat}_armor")) || armor.contains("all_armor") || armor.contains(&norm(&item.id));
                    if !trained {
                        untrained.push(item.name.clone());
                    }
                    if a.category == "shield" || item.kind == "shield" {
                        // one shield at a time: the better of two
                        if a.base_ac + a.bonus > shield {
                            shield = a.base_ac + a.bonus;
                            shield_name = item.name.clone();
                        }
                    } else {
                        let dex_part = match a.dex_cap {
                            Some(cap) => dex_mod.min(cap),
                            None => dex_mod,
                        };
                        candidates.push((item.name.clone(), a.base_ac + dex_part + a.bonus));
                        if a.strength_requirement > 0 && abilities.str < a.strength_requirement {
                            heavy_penalty = true;
                        }
                        if a.stealth_disadvantage {
                            self.sheet
                                .notes
                                .entry("skill.stealth".into())
                                .or_default()
                                .push(format!("disadvantage ({})", item.name));
                            if let Some(s) = self.sheet.skills.iter_mut().find(|s| s.key == "stealth") {
                                s.notes.push(format!("disadvantage ({})", item.name));
                            }
                            self.sheet.edges.push(Edge { target: "skill.stealth".into(), advantage: false, when: String::new(), source: item.name.to_string() });
                        }
                    }
                }
            }
        }
        if let Some(list) = self.resolved.get("ac.base") {
            for r in list {
                candidates.push((r.source.clone(), r.value.round() as i32));
            }
        }
        for name in &untrained {
            for t in ["check.str", "check.dex", "save.str", "save.dex"] {
                self.sheet.edges.push(Edge { target: t.into(), advantage: false, when: String::new(), source: format!("{name} (not proficient)") });
            }
        }
        self.sheet.armor_untrained = untrained;
        let (best_name, best) = candidates.iter().max_by_key(|(_, v)| *v).cloned().unwrap();
        let ac = self.num("ac", best + shield);
        let mut breakdown = format!("{best_name} {best}");
        if shield != 0 {
            breakdown.push_str(&format!(" + {shield_name} {shield}"));
        }
        if let Some(list) = self.resolved.get("ac") {
            for r in list {
                breakdown.push_str(&format!(" {} {} ({})", op_sym(r.op), r.value, r.source));
            }
        }
        self.sheet.ac = ac;
        self.sheet.ac_breakdown = breakdown;
        self.env.set("ac", ac as f64);

        // ---- hit points & hit dice
        let con_mod = abilities.modifier("con");
        let mut hp = 0i32;
        let mut first = true;
        for cl in &ch.classes {
            let die = lib.classes.get(&cl.class).map(|c| c.hit_die).unwrap_or(8) as i32;
            *self.sheet.hit_dice.entry(format!("d{die}")).or_default() += cl.level;
            for lvl in 0..cl.level as usize {
                let roll = if first {
                    first = false;
                    die
                } else if let Some(r) = cl.hp_rolls.get(lvl).filter(|r| **r > 0) {
                    *r as i32
                } else if rules.hp_mode == "roll" && !cl.hp_rolls.is_empty() {
                    die / 2 + 1
                } else {
                    die / 2 + 1
                };
                hp += (roll + con_mod).max(1);
            }
        }
        let per_level = self.num("hp.per_level", 0);
        hp += per_level * level as i32;
        hp = self.num("hp.max", hp);
        if let Some(o) = ch.hp.max_override {
            hp = o;
        }
        // a life drain, until a long rest
        if ch.hp.max_lost > 0 {
            hp = (hp - ch.hp.max_lost).max(0);
            self.sheet.notes.entry("hp.max".into()).or_default().push(format!("-{}: drained until a long rest", ch.hp.max_lost));
        }
        // exhaustion 4: hit point maximum halved
        if ch.exhaustion >= 4 {
            hp /= 2;
            self.sheet.notes.entry("hp.max".into()).or_default().push(format!("halved: exhaustion {}", ch.exhaustion));
        }
        self.sheet.hp_max = hp.max(1);
        self.sheet.hp_current = ch.hp.current.min(self.sheet.hp_max);
        self.sheet.hp_temp = ch.hp.temp;
        self.sheet.hit_dice_used = ch.hp.hit_dice_used.clone();
        self.env.set("hp.max", hp as f64);

        // ---- initiative, speed, senses
        // Remarkable Athlete: half proficiency, rounded up, on initiative too
        // (not on top of Jack of All Trades, which a modifier adds)
        let athlete_init = if self.features.iter().any(|(_, f)| f.name == "Remarkable Athlete" || f.works_like == "Remarkable Athlete") {
            (pb + 1) / 2 - if self.features.iter().any(|(_, f)| f.name == "Jack of All Trades") { pb / 2 } else { 0 }
        } else {
            0
        };
        self.sheet.initiative = self.num("initiative", dex_mod + athlete_init);
        let species = lib.species.get(&ch.species);
        let base_speed = species.map(|s| s.speed as i32).unwrap_or(30);
        let mut speed = self.num("speed", base_speed);
        // too weak for the armor: 10 feet slower, except a dwarf or anyone else it never slows
        if heavy_penalty && !self.has_grant("armor.full_speed") {
            speed -= 10;
            self.sheet.notes.entry("speed".into()).or_default().push("-10 ft: armor Strength requirement not met".into());
        }
        // exhaustion 2: speed halved; 5: speed 0
        let tired = |s: i32| match ch.exhaustion {
            0 | 1 => s,
            2..=4 => s / 2,
            _ => 0,
        };
        if ch.exhaustion >= 2 {
            self.sheet.notes.entry("speed".into()).or_default().push(format!("{}: exhaustion {}", if ch.exhaustion >= 5 { "0" } else { "halved" }, ch.exhaustion));
        }
        self.sheet.speed = tired(speed.max(0));
        self.sheet.speeds.insert("walk".into(), self.sheet.speed);
        if let Some(sp) = species {
            for (mode, v) in &sp.speeds {
                let val = tired(self.num(&format!("speed.{}", norm(mode)), *v as i32));
                self.sheet.speeds.insert(mode.clone(), val);
            }
        }
        for (k, list) in &self.resolved {
            if let Some(mode) = k.strip_prefix("speed.") {
                if !self.sheet.speeds.contains_key(mode) {
                    self.sheet.speeds.insert(mode.to_string(), apply_ops(0.0, list).round() as i32);
                }
            }
        }
        self.sheet.darkvision = self.num("darkvision", species.map(|s| s.darkvision as i32).unwrap_or(0));

        // ---- spellcasting
        self.spellcasting(pb);

        // ---- attacks
        self.attacks(pb, &weapons);
        for inv in self.ch_inventory_explosives() {
            self.sheet.explosives.push(inv);
        }
        self.sheet.spell_range_pct = self.num("spell.range", 100).max(0) as u32;
        self.sheet.sneak_dice = self.num("attack.sneak_dice", 0).max(0) as u32;
        self.sheet.attacks_per_action = self.num("attack.count", 1).max(1) as u32;
        self.sheet.pact_attacks = self.num("attack.count_pact", 1).max(1) as u32;
        self.sheet.smite = self.has_grant("attack.smite");
        self.sheet.reckless = self.has_grant("attack.reckless");

        // ---- features
        let feats = std::mem::take(&mut self.features);
        for (source, f) in feats {
            if !f.expertise.trim().is_empty() {
                match expr::eval_int(&f.expertise, &self.env) {
                    Ok(v) => self.sheet.expertise_picks += v.max(0) as u32,
                    Err(e) => self.sheet.warnings.push(format!("{}: expertise formula: {e}", f.name)),
                }
            }
            let uses = if f.uses.trim().is_empty() {
                None
            } else {
                match expr::eval_int(&f.uses, &self.env) {
                    Ok(v) => Some(v),
                    Err(e) => {
                        self.sheet.warnings.push(format!("{}: uses formula: {e}", f.name));
                        None
                    }
                }
            };
            let (picks, chosen) = if let Some(sc) = f.spell_choice.as_ref().filter(|_| f.options.is_empty()) {
                let chosen = ch.choices.get(&f.name).cloned().unwrap_or_default();
                if chosen.len() as u32 > sc.count {
                    self.sheet.warnings.push(format!("{}: {} picked, {} allowed", f.name, chosen.len(), sc.count));
                }
                (sc.count, chosen)
            } else if f.options.is_empty() {
                (0, Vec::new())
            } else {
                // "if you already have it, choose instead": only with it from elsewhere
                let had_already = || {
                    let key = norm(&f.if_already);
                    let own = format!("{source}: {}", f.name);
                    let elsewhere = self.resolved.get(&format!("proficiency.{key}")).is_some_and(|l| l.iter().any(|r| r.op == ModOp::Grant && r.source != own));
                    elsewhere || key.strip_prefix("save.").is_some_and(|k| base_saves.contains(k)) || key.strip_prefix("skill.").is_some_and(|k| base_skills.contains(k))
                };
                let n = if !f.if_already.trim().is_empty() && !had_already() {
                    0
                } else if f.choose.trim().is_empty() {
                    1
                } else {
                    match expr::eval_int(&f.choose, &self.env) {
                        Ok(v) => v.max(0) as u32,
                        Err(e) => {
                            self.sheet.warnings.push(format!("{}: choose formula: {e}", f.name));
                            1
                        }
                    }
                };
                let chosen = ch.choices.get(&f.name).cloned().unwrap_or_default();
                if chosen.len() as u32 > n {
                    self.sheet.warnings.push(format!("{}: {} picked, {n} allowed", f.name, chosen.len()));
                }
                (n, chosen)
            };
            self.sheet.features.push(FeatureLine {
                name: f.name.clone(),
                source,
                level: f.level,
                description: f.description.clone(),
                summary: f.summary.clone(),
                uses,
                recharge: f.recharge.clone(),
                options: f.options.clone(),
                picks,
                chosen,
                spell_choice: f.spell_choice.clone(),
                spells: f.spells.clone(),
                action: f.action.clone(),
                works_like: f.works_like.clone(),
                works_like_with: f.works_like_with.clone(),
                effect: f.effect.clone(),
                uses_from: f.uses_from.clone(),
            });
        }

        // a dragonborn's breath: its shape, save and damage come with the ancestry picked
        let ancestry = self.sheet.features.iter().filter(|f| f.options == "draconic_ancestry" && f.source.to_lowercase().contains("dragonborn")).flat_map(|f| f.chosen.first().cloned()).next().and_then(|id| self.lib.feats.get(&id));
        let breath = ancestry.and_then(|a| crate::class_features::breath_effect(&a.description, self.ch.total_level()));
        if let (Some(e), Some(f)) = (breath, self.sheet.features.iter_mut().find(|f| f.name == "Breath Weapon" && f.effect.is_none())) {
            f.effect = Some(Box::new(e));
        }

        // the same feature from two classes
        let names: Vec<String> = self.sheet.features.iter().map(|f| f.name.clone()).collect();
        for (i, name) in names.iter().enumerate() {
            if names[..i].contains(name) {
                continue;
            }
            let same: Vec<usize> = (i..names.len()).filter(|j| names[*j] == *name).collect();
            if same.len() < 2 {
                continue;
            }
            // limited uses: the most any of them gives, whichever class came first
            // (Channel Divinity for a cleric 6 / paladin 3 is twice)
            if let Some(most) = same.iter().filter_map(|j| self.sheet.features[*j].uses).max() {
                for j in &same {
                    if self.sheet.features[*j].uses.is_some() {
                        self.sheet.features[*j].uses = Some(most);
                    }
                }
            }
            // a choice: one list, with as many picks as they give together
            if same.iter().all(|j| !self.sheet.features[*j].options.is_empty()) {
                let total: u32 = same.iter().map(|j| self.sheet.features[*j].picks).sum();
                let picked = self.sheet.features[i].chosen.len() as u32;
                self.sheet.features[i].picks = total;
                for j in &same[1..] {
                    self.sheet.features[*j].picks = 0;
                    self.sheet.features[*j].chosen.clear();
                }
                self.sheet.warnings.retain(|w| !(w.starts_with(&format!("{name}: ")) && w.ends_with(" allowed")));
                if picked > total {
                    self.sheet.warnings.push(format!("{name}: {picked} picked, {total} allowed"));
                }
            }
        }

        // invocations that cast a spell at will
        self.sheet.at_will = crate::class_options::at_will_spells(&self.sheet);
        self.sheet.arcanum = self.sheet.features.iter().filter(|f| f.name.starts_with("Mystic Arcanum") && f.spell_choice.is_some()).flat_map(|f| f.chosen.clone()).collect();

        // ---- inventory
        let mut total = 0.0;
        for inv in &ch.inventory {
            let (name, weight, kind) = match lib.item_for(inv) {
                Some(item) if !inv.custom => (
                    if inv.name.is_empty() { item.name.clone() } else { inv.name.clone() },
                    item.weight,
                    item.kind.clone(),
                ),
                _ => (if inv.name.is_empty() { inv.item.clone() } else { inv.name.clone() }, 0.0, "custom".into()),
            };
            total += weight * inv.qty as f64;
            let x = crate::item_use::line_extras(lib, inv);
            self.sheet.inventory.push(InventoryLine {
                use_verb: x.use_verb,
                use_on_others: x.use_on_others,
                charges: x.charges,
                ammo: x.ammo,
                casts: x.casts,
                dawn: inv.dawn,
                regain: x.regain,
                switch: x.switch,
                lit: x.lit,
                item: inv.item.clone(),
                name,
                qty: inv.qty,
                weight,
                equipped: inv.equipped,
                attuned: inv.attuned,
                kind,
                notes: inv.notes.clone(),
                hidden: inv.hidden,
                dm_notes: inv.dm_notes.clone(),
                needs_attunement: crate::attunement::needs_attunement(lib, inv),
                attunement_by: if inv.custom { String::new() } else { lib.item_for(inv).map(|i| i.attuned_by()).unwrap_or_default() },
                cursed: crate::attunement::is_cursed(lib, inv),
                curse_known: inv.curse_known,
                description: if !inv.custom && lib.dm_only(crate::Kind::Item, &inv.item) { crate::describe::describe(lib, crate::Kind::Item, &inv.item).unwrap_or_default() } else { String::new() },
            });
        }
        let coins = ch.currency.cp + ch.currency.sp + ch.currency.ep + ch.currency.gp + ch.currency.pp;
        total += coins as f64 / 50.0;
        self.sheet.total_weight = (total * 10.0).round() / 10.0;
        self.sheet.carrying_capacity = self.num("carrying_capacity", abilities.str * 15);
        // too much to carry: only dragged along, at 5 feet
        if self.sheet.total_weight > self.sheet.carrying_capacity as f64 && self.sheet.carrying_capacity > 0 {
            self.sheet.encumbrance = format!("over {} lb: speed 5 ft", self.sheet.carrying_capacity);
            self.sheet.speed = self.sheet.speed.min(5);
            for v in self.sheet.speeds.values_mut() {
                *v = (*v).min(5);
            }
            self.sheet.notes.entry("speed".into()).or_default().push(format!("5 ft: carrying more than {} lb", self.sheet.carrying_capacity));
        }
        self.sheet.ammo_spent = ch.ammo_spent.clone();

        // ---- state passthrough
        self.sheet.conditions = ch.conditions.clone();
        self.sheet.spell_effects = ch.spell_effects.clone();
        self.sheet.exhaustion = ch.exhaustion;
        self.sheet.inspiration = ch.inspiration;
        self.sheet.death_saves = ch.death_saves.clone();
        self.sheet.currency = ch.currency.clone();
        self.sheet.spells_known = ch.spells.known.clone();
        self.sheet.spells_prepared = ch.spells.prepared.clone();

        // ---- unknown targets
        let known_prefixes = [
            "ability.", "ability_max.", "save.", "skill.", "passive.", "ac", "hp.", "initiative", "speed", "darkvision", "attack.",
            "damage.", "spell.", "proficiency", "carrying_capacity", "resistance.", "immunity.", "vulnerability.", "armor.", "crit.",
        ];
        for (k, list) in &self.resolved {
            if !known_prefixes.iter().any(|p| k.starts_with(p)) {
                self.sheet.other.insert(k.clone(), apply_ops(0.0, list));
            }
        }

        self.sheet.env = self.env.vars.iter().map(|(k, v)| (k.clone(), *v)).collect();
        // a spell that works like another counts as it for what asks for it
        for id in self.ch.spells.known.iter().chain(&self.sheet.spells_granted) {
            let Some(like) = self.lib.spells.get(id).map(|s| s.works_like.trim()).filter(|l| !l.is_empty()) else { continue };
            self.sheet.env.insert(format!("spell.{}", like.to_lowercase().replace(' ', "_")), 1.0);
        }
        self.sheet
    }

    fn spellcasting(&mut self, pb: i32) {
        let ch = self.ch;
        let lib = self.lib;
        let rules = &lib.rules;
        let single_class = ch.classes.len() == 1;
        let mut caster_level = 0u32;
        let mut pact_level = 0u32;
        for cl in &ch.classes {
            let class = match lib.classes.get(&cl.class) {
                Some(c) => c,
                None => continue,
            };
            let sub = cl.subclass.as_ref().and_then(|s| lib.subclasses.get(s));
            let sc = class.spellcasting.as_ref().or(sub.and_then(|s| s.spellcasting.as_ref()));
            let sc = match sc {
                Some(s) => s,
                None => continue,
            };
            let lvl = cl.level;
            // caster level as if this were the only class: what it can learn
            let own_level = match sc.progression.as_str() {
                "full" => lvl,
                "half" if lvl >= 2 => lvl.div_ceil(2),
                // artificer: half caster that rounds up, with spells from 1st level
                "half_up" => lvl.div_ceil(2),
                "third" if lvl >= 3 => lvl.div_ceil(3),
                _ => 0,
            };
            let mut max_spell_level = rules.full_caster_slots(own_level).iter().rposition(|n| *n > 0).map(|i| i as u32 + 1).unwrap_or(0);
            match sc.progression.as_str() {
                "full" => caster_level += lvl,
                "half_up" => caster_level += lvl.div_ceil(2),
                "half" => {
                    caster_level += if single_class {
                        if lvl < 2 { 0 } else { lvl.div_ceil(2) }
                    } else {
                        lvl / 2
                    }
                }
                "third" => {
                    caster_level += if single_class {
                        if lvl < 3 { 0 } else { lvl.div_ceil(3) }
                    } else {
                        lvl / 3
                    }
                }
                "pact" => {
                    pact_level += lvl;
                    let idx = (lvl.max(1) as usize - 1).min(rules.pact_slots.len().saturating_sub(1));
                    max_spell_level = rules.pact_slots.get(idx).map(|p| p.1).unwrap_or(0);
                }
                _ => {}
            }
            let abil = norm(&sc.ability);
            let amod = self.sheet.abilities.modifier(&abil);
            let attack = self.num("spell.attack", pb + amod);
            let dc = self.num("spell.dc", 8 + pb + amod);
            let prepared_max = if sc.prepared.trim().is_empty() {
                None
            } else {
                match expr::eval_int(&sc.prepared, &self.env) {
                    Ok(v) => Some(v as i32),
                    Err(e) => {
                        self.sheet.warnings.push(format!("{}: prepared formula: {e}", class.name));
                        None
                    }
                }
            };
            let idx = (lvl.max(1) - 1) as usize;
            let cantrips = sc.cantrips_known.get(idx).copied().unwrap_or(0);
            let known = sc.spells_known.get(idx).copied();
            let spell_limit = if !sc.spells_known.is_empty() {
                Some(known.unwrap_or(0))
            } else if sc.spellbook_start > 0 {
                Some(sc.spellbook_start + sc.spellbook_per_level * (lvl.max(1) - 1))
            } else {
                None
            };
            self.sheet.spellcasting.push(SpellcastingBlock {
                class: class.id.clone(),
                class_name: class.name.clone(),
                ability: abil,
                attack_bonus: attack,
                save_dc: dc,
                prepared_max,
                cantrips_known: cantrips,
                spells_known: known,
                progression: sc.progression.clone(),
                spell_limit,
                max_spell_level,
                ability_mod: amod,
                lists: {
                    let mut l = sc.spell_lists.clone();
                    if let Some(s) = sub {
                        l.push(s.id.clone());
                        if let Some(ssc) = &s.spellcasting {
                            l.extend(ssc.spell_lists.iter().cloned());
                        }
                    }
                    l
                },
            });
        }
        self.sheet.spell_slots = rules.full_caster_slots(caster_level);
        // slots made with sorcery points, until a long rest
        for (i, n) in ch.spells.extra_slots.iter().enumerate().filter(|(_, n)| **n > 0) {
            if self.sheet.spell_slots.len() <= i {
                self.sheet.spell_slots.resize(i + 1, 0);
            }
            self.sheet.spell_slots[i] += n;
        }
        let mut used = ch.spells.slots_used.clone();
        used.resize(9, 0);
        self.sheet.spell_slots_used = used;
        if pact_level > 0 {
            let idx = (pact_level as usize - 1).min(rules.pact_slots.len().saturating_sub(1));
            self.sheet.pact_slots = rules.pact_slots.get(idx).copied();
        }
        self.env.set("caster_level", caster_level as f64);
        // spells from feats and traits, cast with their own ability
        for (source, ability, spells) in std::mem::take(&mut self.casting) {
            if spells.is_empty() {
                continue;
            }
            let amod = self.sheet.abilities.modifier(&ability);
            self.sheet.granted_casting.push(GrantedCasting {
                source,
                attack_bonus: self.num("spell.attack", pb + amod),
                save_dc: self.num("spell.dc", 8 + pb + amod),
                ability,
                ability_mod: amod,
                spells,
            });
        }
    }

    /// The explosives carried (one line per stack).
    fn ch_inventory_explosives(&self) -> Vec<ExplosiveLine> {
        self.ch
            .inventory
            .iter()
            .filter(|i| !i.custom && i.qty > 0)
            .filter_map(|i| {
                let item = self.lib.item_for(i)?;
                let e = item.explosive.clone()?;
                Some(ExplosiveLine { item: item.id.clone(), name: if i.name.is_empty() { item.name.clone() } else { i.name.clone() }, qty: i.qty, explosive: e, hidden: i.hidden })
            })
            .collect()
    }

    fn attacks(&mut self, pb: i32, weapon_profs: &BTreeSet<String>) {
        let ch = self.ch;
        let lib = self.lib;
        let ab = self.sheet.abilities;
        let str_mod = ab.modifier("str");
        let dex_mod = ab.modifier("dex");
        let atk_all = self.num("attack.all", 0);
        let dmg_all = self.num("damage.all", 0);
        let atk_melee = self.num("attack.melee", 0) + atk_all;
        let atk_ranged = self.num("attack.ranged", 0) + atk_all;
        let dmg_melee = self.num("damage.melee", 0) + dmg_all;
        let dmg_ranged = self.num("damage.ranged", 0) + dmg_all;
        let crit_range = self.num("crit.range", 20).clamp(2, 20) as u32;
        let crit_extra = self.num("crit.extra_dice", 0).max(0) as u32;
        let dmg_strength = self.num("damage.strength", 0);
        let dmg_one_hand = self.num("damage.one_handed", 0);
        let reroll = self.num("damage.reroll", 0).max(0);
        let offhand_mod = self.has_grant("attack.offhand_mod");
        // armor without proficiency, and a heavy weapon in Small hands: disadvantage
        let untrained_dis: Vec<String> = self.sheet.armor_untrained.iter().map(|a| format!("{a} (not proficient)")).collect();
        let small = matches!(norm(&self.sheet.size).as_str(), "small" | "tiny");
        // weapons in hand: one alone may get Dueling; two light ones, an off-hand attack
        // (a bow on the back isn't in a hand: only melee weapons count)
        let one_weapon = ch.inventory.iter().filter(|i| i.equipped && !i.custom).filter_map(|i| lib.item_for(i)).filter(|i| i.weapon.as_ref().is_some_and(|w| w.kind != "ranged")).count() == 1;
        let mut light: Vec<(usize, String, i32)> = Vec::new();
        // a hand on a shield is not a hand on the weapon; a versatile weapon
        // swung with both hands gets a line of its own, after the others
        let shield_up = self.env.get("shield").unwrap_or(0.0) > 0.0;
        let mut both_hands: Vec<AttackLine> = Vec::new();
        // the martial arts die (4, 6, 8, 10), 0 without Martial Arts
        let martial_die = self.num("attack.martial_arts", 0).max(0);
        // dice that features add, rolled with the attack: damage with its type, or the attack roll
        let dice_of = |extra: &BTreeMap<String, Vec<Resolved>>, keys: &[&str]| -> Vec<ExtraDamage> {
            keys.iter()
                .flat_map(|k| extra.get(*k).into_iter().flatten())
                .filter(|r| !r.text.is_empty() && r.op == ModOp::Add)
                .map(|r| ExtraDamage { dice: r.text.clone(), damage_type: if crate::creature_book::DAMAGE_TYPES.contains(&norm(&r.kind).as_str()) { norm(&r.kind) } else { String::new() }, source: r.source.clone(), on_20: false })
                .collect()
        };
        let dmg_text = |extra: &[ExtraDamage]| -> Vec<String> { extra.iter().map(|x| format!("+{}{} ({})", x.dice, if x.damage_type.is_empty() { String::new() } else { format!(" {}", x.damage_type) }, x.source)).collect() };
        let melee_dice = dice_of(&self.resolved, &["damage.melee", "damage.all"]);
        let ranged_dice = dice_of(&self.resolved, &["damage.ranged", "damage.all"]);
        let to_hit_dice = |ranged: bool| dice_of(&self.resolved, &[if ranged { "attack.ranged" } else { "attack.melee" }, "attack.all"]).into_iter().map(|x| x.dice).collect::<Vec<_>>().join(" + ");

        for inv in ch.inventory.iter().filter(|i| i.equipped && !i.custom) {
            let item = match crate::lingering::worn(lib, ch, inv) {
                Some(i) => i,
                None => continue,
            };
            let w = match &item.weapon {
                Some(w) => w,
                None => continue,
            };
            let props: Vec<String> = w.properties.iter().map(|p| norm(p)).collect();
            let ranged = w.kind == "ranged";
            // a pact weapon: proficient with it, and it counts as magical
            let pact_blade = !ranged && crate::pacts::is_pact_weapon(inv);
            let finesse = props.iter().any(|p| p == "finesse");
            let thrown = props.iter().any(|p| p == "thrown");
            // Martial Arts: a monk weapon (a shortsword, or a simple melee weapon
            // that isn't two-handed or heavy) may use Dex and the martial arts die
            let monk_weapon = martial_die > 0
                && (norm(&item.id) == "shortsword"
                    || (norm(&w.category) == "simple" && !ranged && !props.iter().any(|p| p == "two_handed" || p == "heavy")));
            // a ranged weapon uses Dexterity, thrown or not (a net, a dart)
            let abil_mod = if ranged {
                dex_mod
            } else if finesse || monk_weapon {
                str_mod.max(dex_mod)
            } else {
                str_mod
            };
            // a weapon with a proficiency of its own (firearms) needs that one
            let group = if w.proficiency.trim().is_empty() { norm(&w.category) } else { norm(&w.proficiency) };
            let proficient = weapon_profs.contains(&group)
                || weapon_profs.contains(&format!("{group}_weapons"))
                || weapon_profs.contains(&norm(&item.id))
                || weapon_profs.contains(&norm(&item.name))
                || self.has_grant(&format!("proficiency.weapon.{}", norm(&item.id)))
                || self.has_grant(&format!("proficiency.weapon.{group}"))
                || pact_blade;
            let (atk_extra, dmg_extra) = if ranged { (atk_ranged, dmg_ranged) } else { (atk_melee, dmg_melee) };
            // magic ammunition in hand: its bonus to hit and to damage
            let shot = crate::item_use::magic_ammo(lib, ch, &item);
            // a weapon that deals no damage (a net)
            let harmless = matches!(w.damage.trim(), "" | "0");
            let bonus = abil_mod + if proficient { pb } else { 0 } + w.bonus + atk_extra + shot;
            let two_handed = props.iter().any(|p| p == "two_handed");
            let strength = !ranged && abil_mod == str_mod && !(finesse && dex_mod > str_mod) && !(monk_weapon && dex_mod > str_mod);
            let mut flat = if harmless { 0 } else { abil_mod + w.bonus + dmg_extra + shot };
            if strength {
                flat += dmg_strength;
            }
            let flat_two = flat;
            if !ranged && !two_handed && one_weapon {
                flat += dmg_one_hand;
            }
            if harmless {
                flat = 0;
            }
            let mut damage = w.damage.clone();
            // the same weapon in both hands: its larger die, Great Weapon
            // Fighting's rerolls, and no Dueling
            let mut damage_two = String::new();
            if !ranged && !harmless && !two_handed && !w.versatile.trim().is_empty() && one_weapon && !shield_up {
                let mut d = w.versatile.trim().to_string();
                if monk_weapon && die_size(&d).is_some_and(|x| x < martial_die) {
                    d = format!("1d{martial_die}");
                }
                if reroll > 0 && d.chars().all(|c| c.is_ascii_digit() || c == 'd') {
                    d = format!("{d}r{reroll}");
                }
                if flat_two != 0 {
                    d = format!("{d} {} {}", if flat_two > 0 { "+" } else { "-" }, flat_two.abs());
                }
                damage_two = d;
            }
            if monk_weapon && die_size(&damage).is_some_and(|d| d < martial_die) {
                damage = format!("1d{martial_die}");
            }
            // Great Weapon Fighting: a two-handed weapon's 1s and 2s rolled again
            if reroll > 0 && !ranged && two_handed && damage.trim().chars().all(|c| c.is_ascii_digit() || c == 'd') {
                damage = format!("{}r{reroll}", damage.trim());
            }
            if !ranged && props.iter().any(|p| p == "light") {
                light.push((self.sheet.attacks.len(), damage.clone(), flat - if abil_mod > 0 && !offhand_mod { abil_mod } else { 0 }));
            }
            if flat != 0 {
                damage = format!("{damage} {} {}", if flat > 0 { "+" } else { "-" }, flat.abs());
            }
            let mut notes = Vec::new();
            if !proficient {
                notes.push("not proficient".into());
            }
            if !w.versatile.is_empty() {
                notes.push(format!("versatile {}", w.versatile));
            }
            let mut extra_damage = if ranged { ranged_dice.clone() } else { melee_dice.clone() };
            if pact_blade {
                notes.push("pact weapon".into());
                let drink = self.num("damage.pact_weapon", 0);
                if drink > 0 {
                    extra_damage.push(ExtraDamage { dice: drink.to_string(), damage_type: "necrotic".into(), source: "Lifedrinker".into(), on_20: false });
                }
            }
            notes.extend(dmg_text(&extra_damage));
            let strikes = crate::item_magic::on_attack(lib, &item, inv);
            notes.extend(strikes.iter().map(crate::item_magic::say));
            let item_charges = crate::item_use::charges_of(lib, &item).filter(|_| strikes.iter().any(|s| s.cost > 0)).map(|c| c.max.saturating_sub(inv.spent));
            let attack_dice = to_hit_dice(ranged);
            notes.extend(self.notes_for(if ranged { "attack.ranged" } else { "attack.melee" }));
            notes.extend(self.notes_for("attack.all"));
            let mut reach = crate::range::Reach::default();
            if !ranged {
                reach.melee = self.num("attack.reach", if props.iter().any(|p| p == "reach") { 10 } else { 5 }).max(0) as u32;
            }
            if !w.range.is_empty() {
                let r = crate::range::Reach::parse(&format!("range {}", w.range)).scaled(self.num("attack.range", 100).max(0) as u32);
                reach.normal = r.normal;
                reach.long = r.long;
            }
            let name = if inv.name.is_empty() { item.name.clone() } else { inv.name.clone() };
            let shots = (w.reload > 0).then(|| (w.reload.saturating_sub(ch.shots_used.get(&name).copied().unwrap_or(0)), w.reload));
            if let Some((left, _)) = shots {
                notes.push(format!("{left} of {} shots", w.reload));
            }
            // the ammunition property: what it shoots, and how many are left
            let ammo_word = crate::item_use::ammo_word(&item).unwrap_or_default();
            let ammo = (!ammo_word.is_empty()).then(|| crate::item_use::ammo_left(lib, ch, &ammo_word));
            if let Some(n) = ammo {
                notes.push(format!("{n} {}", crate::item_use::plural(&ammo_word, n)));
            }
            if shot > 0 {
                notes.push(format!("+{shot} magic ammunition"));
            }
            let mut disadvantage = untrained_dis.clone();
            if props.iter().any(|p| p == "heavy") && small {
                disadvantage.push(format!("heavy weapon, {} creature", self.sheet.size));
            }
            notes.extend(disadvantage.iter().map(|d| format!("disadvantage: {d}")));
            self.sheet.attacks.push(AttackLine {
                name,
                shots,
                burst_fire: w.burst_fire.clone(),
                bonus,
                damage,
                damage_type: w.damage_type.clone(),
                range: reach.describe(),
                reach,
                properties: w.properties.clone(),
                notes,
                extra_damage,
                attack_dice,
                magical: w.bonus != 0 || !item.rarity.trim().is_empty() || shot > 0 || pact_blade,
                pact: pact_blade,
                crit_range: if crit_range < 20 { crit_range } else { 0 },
                crit_extra: if ranged { 0 } else { crit_extra },
                sneak: finesse || ranged,
                strength,
                strength_damage: if strength && thrown { dmg_strength } else { 0 },
                metal: {
                    let n = format!("{} {}", inv.name, item.name).to_lowercase();
                    if n.contains("silver") { "silvered".into() } else if n.contains("adamantine") { "adamantine".into() } else { String::new() }
                },
                offhand: false,
                ammo,
                ammo_word,
                disadvantage,
                item: inv.item.clone(),
                strikes,
                item_charges,
                no_hands: if two_handed && shield_up { format!("{} needs two hands, and a shield is in one", item.name) } else { String::new() },
            });
            if !damage_two.is_empty() {
                let mut line = self.sheet.attacks.last().cloned().unwrap_or_default();
                line.name = format!("{} (two hands)", line.name);
                line.damage = damage_two;
                line.notes.retain(|n| !n.starts_with("versatile "));
                line.notes.insert(0, "both hands".into());
                both_hands.push(line);
            }
        }
        // two light weapons: the second strikes with a bonus action, without
        // the ability modifier (unless Two-Weapon Fighting)
        if let Some((i, base, flat)) = light.get(1).cloned() {
            let mut line = self.sheet.attacks[i].clone();
            line.name = format!("Off-hand {}", line.name);
            line.damage = if flat == 0 { base } else { format!("{base} {} {}", if flat > 0 { "+" } else { "-" }, flat.abs()) };
            line.offhand = true;
            line.notes.push("bonus action".into());
            self.sheet.attacks.push(line);
        }
        // Unarmed strike is always available: 1 + Str, or with Martial Arts
        // the martial arts die + the better of Str and Dex.
        let unarmed_reach = crate::range::Reach::melee(self.num("attack.reach", 5).max(0) as u32);
        let (unarmed_mod, unarmed_damage) = if martial_die > 0 {
            let m = str_mod.max(dex_mod);
            let flat = m + dmg_melee + if str_mod >= dex_mod { dmg_strength } else { 0 };
            let dice = format!("1d{martial_die}");
            (m, if flat == 0 { dice } else { format!("{dice} {} {}", if flat > 0 { "+" } else { "-" }, flat.abs()) })
        } else {
            (str_mod, (1 + str_mod + dmg_melee + dmg_strength).max(1).to_string())
        };
        self.sheet.attacks.push(AttackLine {
            name: "Unarmed Strike".into(),
            // Ki-Empowered Strikes: magical against resistance and immunity
            magical: self.features.iter().any(|(_, f)| f.name == "Ki-Empowered Strikes" || f.works_like == "Ki-Empowered Strikes"),
            crit_range: if crit_range < 20 { crit_range } else { 0 },
            crit_extra,
            strength: martial_die == 0 || str_mod >= dex_mod,
            extra_damage: melee_dice.clone(),
            attack_dice: to_hit_dice(false),
            bonus: unarmed_mod + pb + atk_melee,
            damage: unarmed_damage,
            damage_type: "bludgeoning".into(),
            range: unarmed_reach.describe(),
            reach: unarmed_reach,
            properties: vec![],
            notes: untrained_dis.iter().map(|d| format!("disadvantage: {d}")).collect(),
            disadvantage: untrained_dis.clone(),
            ..Default::default()
        });
        self.sheet.attacks.extend(both_hands);
    }
}

fn op_sym(op: ModOp) -> &'static str {
    match op {
        ModOp::Add => "+",
        ModOp::Set => "=",
        ModOp::Max => "max",
        ModOp::Min => "min",
        ModOp::Mul => "×",
        _ => "",
    }
}

pub fn ability_name(k: &str) -> &'static str {
    match k {
        "str" => "Strength",
        "dex" => "Dexterity",
        "con" => "Constitution",
        "int" => "Intelligence",
        "wis" => "Wisdom",
        "cha" => "Charisma",
        _ => "?",
    }
}

fn titlecase(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

impl Sheet {
    /// The sheet as the player app may see it: hidden items, DM notes and
    /// the internal trace are removed. Numbers are unchanged (a hidden magic
    /// ring still protects its wearer; the player just doesn't know why).
    pub fn player_view(&self) -> Sheet {
        let mut s = self.clone();
        s.inventory.retain(|i| !i.hidden);
        s.explosives.retain(|e| !e.hidden);
        for i in &mut s.inventory {
            i.dm_notes.clear();
            i.cursed &= i.curse_known;
        }
        s.trace.clear();
        s.env.clear();
        s.warnings.clear();
        s
    }
}

/// Derive the full sheet for a character.
pub fn derive(ch: &Character, lib: &Library) -> Sheet {
    let engine = Engine {
        lib,
        ch,
        env: Env::new(),
        mods: Vec::new(),
        resolved: BTreeMap::new(),
        features: Vec::new(),
        casting: Vec::new(),
        cast_into: None,
        spell_cap: None,
        sheet: Sheet::default(),
    };
    let mut s = engine.run();
    crate::wild_shape::shape_sheet(&mut s, ch, lib);
    crate::class_options::ranger_notes(&mut s);
    s
}

/// Suggested starting HP (full first hit die + Con) for a fresh character.
pub fn starting_hp(ch: &Character, lib: &Library) -> i32 {
    derive(ch, lib).hp_max
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lib() -> Library {
        let mut lib = Library::new();
        lib.insert(
            Entry::Species(Species {
                id: "dwarf".into(),
                name: "Dwarf".into(),
                speed: 25,
                darkvision: 60,
                modifiers: vec![Modifier::new("ability.con", ModOp::Add, "2")],
                traits: vec![Feature {
                    name: "Dwarven Resilience".into(),
                    description: "Advantage on saves vs poison".into(),
                    modifiers: vec![Modifier { target: "save.con".into(), op: ModOp::Advantage, note: "vs. poison".into(), ..Default::default() }],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            None,
        );
        lib.insert(
            Entry::Class(Class {
                id: "fighter".into(),
                name: "Fighter".into(),
                hit_die: 10,
                saving_throws: vec!["str".into(), "con".into()],
                armor_proficiencies: vec!["heavy".into()],
                weapon_proficiencies: vec!["simple".into(), "martial".into()],
                features: vec![Feature {
                    name: "Fighting Style: Defense".into(),
                    level: 1,
                    modifiers: vec![Modifier { target: "ac".into(), op: ModOp::Add, value: "1".into(), condition: "armored".into(), ..Default::default() }],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            None,
        );
        lib.insert(
            Entry::Item(Item {
                id: "chain_mail".into(),
                name: "Chain Mail".into(),
                kind: "armor".into(),
                weight: 55.0,
                armor: Some(Armor { base_ac: 16, category: "heavy".into(), dex_cap: Some(0), strength_requirement: 13, stealth_disadvantage: true, bonus: 0 }),
                ..Default::default()
            }),
            None,
        );
        lib.insert(
            Entry::Item(Item {
                id: "longsword".into(),
                name: "Longsword".into(),
                kind: "weapon".into(),
                weight: 3.0,
                weapon: Some(Weapon { damage: "1d8".into(), damage_type: "slashing".into(), category: "martial".into(), kind: "melee".into(), versatile: "1d10".into(), ..Default::default() }),
                ..Default::default()
            }),
            None,
        );
        lib.insert(
            Entry::Feat(Feat {
                id: "tough".into(),
                name: "Tough".into(),
                modifiers: vec![Modifier::new("hp.max", ModOp::Add, "2 * level")],
                ..Default::default()
            }),
            None,
        );
        lib
    }

    fn fighter() -> Character {
        let mut ch = Character::new("bruenor", "Bruenor");
        ch.species = "dwarf".into();
        ch.classes = vec![ClassLevel { class: "fighter".into(), level: 3, ..Default::default() }];
        ch.base_abilities = Abilities { str: 16, dex: 12, con: 14, int: 8, wis: 10, cha: 10 };
        ch.skill_proficiencies = vec!["athletics".into()];
        ch.inventory = vec![
            InventoryItem { item: "chain_mail".into(), equipped: true, qty: 1, ..Default::default() },
            InventoryItem { item: "longsword".into(), equipped: true, qty: 1, ..Default::default() },
        ];
        ch.feats = vec!["tough".into()];
        ch
    }

    #[test]
    fn a_pick_only_if_you_already_have_it() {
        // "you gain proficiency in Athletics; if you already have it, choose another skill"
        let mut lib = lib();
        lib.insert(Entry::Feat(Feat { id: "skill_arcana".into(), name: "Arcana".into(), tags: vec!["option".into(), "skill_choice".into()], modifiers: vec![Modifier::new("proficiency.skill.arcana", ModOp::Grant, "")], ..Default::default() }), None);
        let envoy = Feature {
            name: "Envoy".into(),
            modifiers: vec![Modifier::new("proficiency.skill.athletics", ModOp::Grant, "")],
            options: "feat:skill_arcana".into(),
            if_already: "skill.athletics".into(),
            ..Default::default()
        };
        lib.species.get_mut("dwarf").unwrap().traits.push(envoy);
        let picks = |ch: &Character| derive(ch, &lib).features.iter().find(|f| f.name == "Envoy").unwrap().picks;
        let mut ch = fighter();
        assert_eq!(picks(&ch), 1); // Athletics from the class already
        ch.skill_proficiencies.clear();
        assert_eq!(picks(&ch), 0); // only this feature gives it
        ch.modifiers = vec![Modifier::new("proficiency.skill.athletics", ModOp::Grant, "").with_source("Skilled (DM)")];
        assert_eq!(picks(&ch), 1);
    }

    #[test]
    fn derives_core_numbers() {
        let lib = lib();
        let s = derive(&fighter(), &lib);
        assert!(s.warnings.is_empty(), "{:?}", s.warnings);
        assert_eq!(s.abilities.con, 16); // 14 + 2 dwarf
        assert_eq!(s.proficiency_bonus, 2);
        assert_eq!(s.ac, 17); // chain mail 16 (no dex) + Defense +1 (condition true because armored)
        // HP: L1 10+3, L2 6+3, L3 6+3 = 31, + Tough 6 = 37
        assert_eq!(s.hp_max, 37);
        assert_eq!(s.speed, 25);
        let athletics = s.skills.iter().find(|k| k.key == "athletics").unwrap();
        assert_eq!(athletics.bonus, 5); // +3 str +2 pb
        assert!(athletics.proficient);
        let stealth = s.skills.iter().find(|k| k.key == "stealth").unwrap();
        assert!(stealth.notes.iter().any(|n| n.contains("disadvantage")));
        let con_save = s.saves.iter().find(|k| k.key == "con").unwrap();
        assert_eq!(con_save.bonus, 5);
        assert!(con_save.notes.iter().any(|n| n.contains("poison")));
        let sword = s.attacks.iter().find(|a| a.name == "Longsword").unwrap();
        assert_eq!(sword.bonus, 5);
        assert_eq!(sword.damage, "1d8 + 3");
        assert_eq!(s.hit_dice.get("d10"), Some(&3));
        assert_eq!(s.passive_perception, 10);
    }

    #[test]
    fn custom_modifiers_and_overrides() {
        let lib = lib();
        let mut ch = fighter();
        ch.modifiers.push(Modifier::new("ac", ModOp::Add, "2").with_source("Ring of Protection (DM)"));
        ch.modifiers.push(Modifier::new("skill.all", ModOp::Add, "1"));
        ch.modifiers.push(Modifier::new("homebrew.luck", ModOp::Add, "3"));
        ch.hp.max_override = Some(50);
        let s = derive(&ch, &lib);
        assert_eq!(s.ac, 19);
        assert_eq!(s.hp_max, 50);
        assert_eq!(s.skills.iter().find(|k| k.key == "athletics").unwrap().bonus, 6);
        assert_eq!(s.other.get("homebrew.luck"), Some(&3.0));
        assert!(s.ac_breakdown.contains("Ring of Protection"));
    }

    #[test]
    fn abilities_stop_at_20_unless_a_feature_or_the_dm_says_otherwise() {
        let lib = lib();
        let asi = |level: u32, k: &str| Advancement { level, ability_increases: [(k.to_string(), 2)].into_iter().collect(), ..Default::default() };
        let mut ch = fighter();
        ch.base_abilities.con = 17; // 19 with the dwarf's +2
        ch.advancements = vec![asi(4, "con"), asi(6, "con")];
        let s = derive(&ch, &lib);
        assert_eq!((s.abilities.con, s.ability_max["con"], s.ability_uncapped["con"]), (20, 20, 23), "species and improvements stop at 20");

        // Primal Champion: +4 and a maximum of 24
        ch.modifiers.clear();
        let mut champ = ch.clone();
        champ.base_abilities.str = 20;
        let mut lib2 = lib.clone();
        lib2.insert(
            Entry::Feat(Feat {
                id: "champion".into(),
                name: "Primal Champion".into(),
                modifiers: vec![Modifier::new("ability.str", ModOp::Add, "4"), Modifier::new("ability_max.str", ModOp::Add, "4")],
                ..Default::default()
            }),
            None,
        );
        champ.feats.push("champion".into());
        let s = derive(&champ, &lib2);
        assert_eq!((s.abilities.str, s.ability_max["str"]), (24, 24));
        assert!(s.other.is_empty(), "ability_max is a known target: {:?}", s.other);

        // the DM's own modifier and a base score the DM typed go past it
        let mut dm = ch.clone();
        dm.modifiers.push(Modifier::new("ability.con", ModOp::Add, "2").with_source("Blessing (DM)"));
        dm.base_abilities.str = 23;
        let s = derive(&dm, &lib);
        assert_eq!(s.abilities.con, 22, "20, then the DM's +2");
        assert_eq!(s.abilities.str, 23, "a base score the DM set stands");
    }

    #[test]
    fn unknown_refs_warn_not_panic() {
        let lib = lib();
        let mut ch = fighter();
        ch.species = "dragonborn".into();
        ch.feats.push("nope".into());
        let s = derive(&ch, &lib);
        assert_eq!(s.warnings.len(), 2);
        assert_eq!(s.abilities.con, 14);
    }

    #[test]
    fn a_background_or_race_can_give_a_feat_listed_by_where_it_came_from() {
        let mut lib = lib();
        let feat = |id: &str, name: &str, tags: Vec<String>| Entry::Feat(Feat { id: id.into(), name: name.into(), tags, modifiers: vec![Modifier::new("ac", ModOp::Add, "1")], ..Default::default() });
        lib.insert(feat("skilled", "Skilled", vec![]), None);
        lib.insert(feat("lucky", "Lucky", vec![]), None);
        lib.insert(feat("alert", "Alert", vec![]), None);
        lib.insert(feat("style_defense", "Defense", vec!["fighting_style".into(), "option".into()]), None);
        let pick = |name: &str, options: &str| Feature { name: name.into(), level: 1, options: options.into(), choose: "1".into(), ..Default::default() };
        lib.insert(Entry::Background(Background { id: "rewarded".into(), name: "Rewarded".into(), feature: Some(pick("Fortune's Favor", "feat:lucky, skilled")), ..Default::default() }), None);
        let mut dwarf = lib.species["dwarf"].clone();
        dwarf.traits.push(pick("Dwarf", crate::builder::ANY_FEAT));
        lib.insert(Entry::Species(dwarf), None);

        // the background offers only its own feats; the race any feat but class options
        let names = |o: &str| crate::builder::feature_options(&lib, o).iter().map(|f| f.name.clone()).collect::<Vec<_>>();
        assert_eq!(names("feat:lucky, skilled"), ["Lucky", "Skilled"]);
        assert!(names("feat").contains(&"Alert".to_string()) && !names("feat").contains(&"Defense".to_string()));

        let mut ch = fighter();
        ch.background = "rewarded".into();
        ch.choices.insert("Fortune's Favor".into(), vec!["skilled".into()]);
        ch.choices.insert("Dwarf".into(), vec!["alert".into()]);
        let s = derive(&ch, &lib);
        assert!(s.warnings.is_empty(), "{:?}", s.warnings);
        let line = |n: &str| s.features.iter().find(|f| f.name == n).unwrap_or_else(|| panic!("no {n}: {:?}", s.features.iter().map(|f| &f.name).collect::<Vec<_>>()));
        assert_eq!(line("Fortune's Favor: Skilled").source, "Rewarded");
        assert_eq!(line("Dwarf: Alert").source, "Dwarf");
        assert!(line("Fortune's Favor").answered_choice(), "the choice itself drops out of lists once picked");
        // the feats' modifiers apply
        let without = derive(&fighter(), &lib).ac;
        assert_eq!(s.ac, without + 2);

        // a feat the background doesn't offer is refused
        ch.choices.insert("Fortune's Favor".into(), vec!["alert".into()]);
        assert!(derive(&ch, &lib).warnings.iter().any(|w| w.contains("not one of its options")));
    }

    #[test]
    fn a_feat_asks_for_its_own_picks_wherever_it_comes_from() {
        let mut lib = lib();
        lib.rules.tools = vec![crate::model::Tool { name: "Thieves' Tools".into(), group: "other".into() }];
        lib.rules.languages = vec!["Deep Speech".into()];
        lib.insert(Entry::Feat(Feat { id: "skill_arcana".into(), name: "Arcana".into(), tags: vec!["option".into(), "skill_choice".into()], modifiers: vec![Modifier::new("proficiency.skill.arcana", ModOp::Grant, "")], ..Default::default() }), None);
        lib.insert(Entry::Spell(Spell { id: "fire_bolt".into(), name: "Fire Bolt".into(), level: 0, classes: vec!["wizard".into()], ..Default::default() }), None);
        lib.insert(Entry::Spell(Spell { id: "sleep".into(), name: "Sleep".into(), level: 1, school: "enchantment".into(), classes: vec!["wizard".into()], ..Default::default() }), None);
        let pick = |name: &str, options: &str, n: &str| Feature { name: name.into(), options: options.into(), choose: n.into(), ..Default::default() };
        // Skilled: three skills or tools; Athlete: +1 Str or Dex; Magic Initiate: a class, then its spells
        lib.insert(Entry::Feat(Feat { id: "skilled".into(), name: "Skilled".into(), features: vec![pick("Skilled", "skill_choice,tool_choice,language_choice", "3")], ..Default::default() }), None);
        lib.insert(Entry::Feat(Feat { id: "athlete".into(), name: "Athlete".into(), features: vec![pick("Athlete", "ability_str,ability_dex", "1")], ..Default::default() }), None);
        let spells = |name: &str, level: u32| Feature { name: name.into(), spell_choice: Some(SpellChoice { count: 1, level, list: "wizard".into(), ..Default::default() }), ..Default::default() };
        lib.insert(Entry::Feat(Feat { id: "magic_initiate".into(), name: "Magic Initiate".into(), features: vec![pick("Magic Initiate", "mi_class", "1")], ..Default::default() }), None);
        lib.insert(Entry::Feat(Feat { id: "mi_wizard".into(), name: "Wizard".into(), tags: vec!["option".into(), "mi_class".into()], features: vec![spells("MI cantrip", 0), spells("MI spell", 1)], ..Default::default() }), None);
        lib.insert(Entry::Background(Background { id: "rewarded".into(), name: "Rewarded".into(), feature: Some(pick("Fortune's Favor", "feat:skilled,magic_initiate", "1")), ..Default::default() }), None);
        lib.link_class_lists();
        // the app makes the tool, language and +1 options from the rules
        assert!(lib.feats.contains_key("tool_thieves_tools") && lib.feats.contains_key("language_deep_speech") && lib.feats.contains_key("ability_increase_dex"));

        let mut ch = fighter();
        ch.background = "rewarded".into();
        ch.advancements.push(crate::model::Advancement { level: 4, feat: Some("athlete".into()), ..Default::default() });
        ch.choices.insert("Fortune's Favor".into(), vec!["skilled".into()]);
        ch.choices.insert("Skilled".into(), vec!["skill_arcana".into(), "tool_thieves_tools".into(), "language_deep_speech".into()]);
        ch.choices.insert("Athlete".into(), vec!["ability_increase_dex".into()]);
        let s = derive(&ch, &lib);
        assert!(s.warnings.is_empty(), "{:?}", s.warnings);
        let names: Vec<&str> = s.features.iter().filter(|f| !f.answered_choice()).map(|f| f.name.as_str()).collect();
        for want in ["Fortune's Favor: Skilled", "Skilled: Arcana", "Skilled: Thieves' Tools", "Skilled: Deep Speech", "Athlete", "Athlete: +1 Dexterity"] {
            assert!(names.contains(&want), "no {want}: {names:?}");
        }
        // the background's feat and its picks sit with the background (its builder tab)
        assert!(s.features.iter().filter(|f| f.name.starts_with("Skilled")).all(|f| f.source == "Rewarded"));
        assert!(s.skills.iter().any(|k| k.key == "arcana" && k.trained));
        // the class skill list shows it as already had, from the feat
        assert!(crate::builder::granted_skills(&lib, &ch, &s).contains(&("arcana".to_string(), "Skilled".to_string())), "{:?}", crate::builder::granted_skills(&lib, &ch, &s));
        assert!(s.proficiencies.tools.iter().any(|t| t.contains("thieves")));
        assert!(s.proficiencies.languages.contains(&"Deep Speech".to_string()));
        assert_eq!(s.abilities.dex, derive(&fighter(), &lib).abilities.dex + 1);

        // a pick that brings picks: Magic Initiate's class, then its spells
        ch.choices.insert("Fortune's Favor".into(), vec!["magic_initiate".into()]);
        ch.choices.insert("Magic Initiate".into(), vec!["mi_wizard".into()]);
        ch.choices.insert("MI cantrip".into(), vec!["fire_bolt".into()]);
        ch.choices.insert("MI spell".into(), vec!["sleep".into()]);
        let s = derive(&ch, &lib);
        assert!(s.warnings.iter().all(|w| !w.contains("MI")), "{:?}", s.warnings);
        assert!(s.spells_granted.contains(&"fire_bolt".into()) && s.spells_granted.contains(&"sleep".into()));
        ch.choices.insert("MI spell".into(), vec!["fire_bolt".into()]);
        assert!(derive(&ch, &lib).warnings.iter().any(|w| w.contains("MI spell")), "a cantrip is not a 1st-level spell");

        // spell picks can ask for a school
        let sc = SpellChoice { count: 1, level: 1, school: "divination,enchantment".into(), ..Default::default() };
        assert!(sc.allows(&lib.spells["sleep"]));
        assert_eq!(sc.describe(), "one 1st-level divination or enchantment spell");
    }

    #[test]
    fn feat_spells_cast_with_the_feats_own_ability_and_resistances_reach_the_sheet() {
        let mut lib = lib();
        lib.insert(Entry::Spell(Spell { id: "misty_step".into(), name: "Misty Step".into(), level: 2, ..Default::default() }), None);
        lib.insert(Entry::Spell(Spell { id: "sleep".into(), name: "Sleep".into(), level: 1, school: "enchantment".into(), ..Default::default() }), None);
        // Fey Touched: +1 Int/Wis/Cha, and that ability casts its spells
        lib.insert(Entry::Feat(Feat {
            id: "fey_touched".into(),
            name: "Fey Touched".into(),
            spells: vec!["misty_step".into()],
            spellcasting_ability: "choice".into(),
            features: vec![
                Feature { name: "Fey Touched".into(), options: "ability_int,ability_wis,ability_cha".into(), choose: "1".into(), ..Default::default() },
                Feature { name: "Fey Touched spell".into(), spell_choice: Some(SpellChoice { count: 1, level: 1, school: "enchantment".into(), ..Default::default() }), ..Default::default() },
            ],
            ..Default::default()
        }), None);
        lib.insert(Entry::Feat(Feat { id: "ancestry_red".into(), name: "Red".into(), tags: vec!["option".into(), "ancestry".into()], ..Default::default() }), None);
        lib.insert(Entry::Feat(Feat { id: "ancestry_white".into(), name: "White".into(), tags: vec!["option".into(), "ancestry".into()], ..Default::default() }), None);
        lib.link_class_lists();
        let mut ch = fighter();
        ch.feats.push("fey_touched".into());
        ch.choices.insert("Fey Touched".into(), vec!["ability_increase_int".into()]);
        ch.choices.insert("Fey Touched spell".into(), vec!["sleep".into()]);
        ch.choices.insert("Ancestry".into(), vec!["ancestry_red".into()]);
        ch.modifiers = vec![
            Modifier { target: "resistance.fire".into(), op: ModOp::Grant, condition: "chose.ancestry_red".into(), ..Default::default() },
            Modifier { target: "resistance.cold".into(), op: ModOp::Grant, condition: "chose.ancestry_white".into(), ..Default::default() },
            Modifier { target: "resistance.slashing".into(), op: ModOp::Grant, note: "while raging".into(), ..Default::default() },
            Modifier { target: "immunity.poison".into(), op: ModOp::Grant, ..Default::default() },
        ];
        let s = derive(&ch, &lib);
        assert!(s.warnings.is_empty(), "{:?}", s.warnings);
        // Int 8 + 1 = 9 (-1): DC 8 + 2 - 1, attack +1
        let g = s.granted_casting.iter().find(|g| g.source == "Fey Touched").expect("a casting line");
        assert_eq!((g.ability.as_str(), g.save_dc, g.attack_bonus), ("int", 9, 1));
        assert_eq!(g.spells, vec!["misty_step".to_string(), "sleep".to_string()]);
        // the picked ancestry's resistance only, and a note when it holds
        assert_eq!(s.damage_resistances, vec!["Fire".to_string(), "Slashing (while raging)".to_string()]);
        assert_eq!(s.damage_immunities, vec!["Poison".to_string()]);
        // a skill pick never offers a skill the character has from elsewhere
        lib.insert(Entry::Feat(Feat { id: "skill_athletics".into(), name: "Athletics".into(), tags: vec!["option".into(), "skill_choice".into()], modifiers: vec![Modifier::new("proficiency.skill.athletics", ModOp::Grant, "")], ..Default::default() }), None);
        lib.insert(Entry::Feat(Feat { id: "skill_arcana".into(), name: "Arcana".into(), tags: vec!["option".into(), "skill_choice".into()], modifiers: vec![Modifier::new("proficiency.skill.arcana", ModOp::Grant, "")], ..Default::default() }), None);
        let opts = crate::builder::feature_options(&lib, "skill_choice");
        assert_eq!(crate::builder::already_have(&lib, &ch, "Skilled", &opts), vec!["skill_athletics".to_string()]);
        // ...but its own pick doesn't count against it
        ch.choices.insert("Skilled".into(), vec!["skill_arcana".into()]);
        assert_eq!(crate::builder::already_have(&lib, &ch, "Skilled", &opts), vec!["skill_athletics".to_string()]);
        ch.choices.remove("Skilled");

        // no pick yet: no casting line, the spells are still the character's
        ch.choices.remove("Fey Touched");
        let s = derive(&ch, &lib);
        assert!(s.granted_casting.is_empty() && s.spells_granted.contains(&"misty_step".to_string()));
    }
}
