//! Data model. Everything here is plain `serde` data so it round-trips to and
//! from human-editable TOML files (content packs, characters, saved games).

pub mod character;
pub mod content;
pub mod map;
pub mod modifier;
pub mod rules;
pub mod state;

pub use character::*;
pub use content::*;
pub use map::*;
pub use modifier::*;
pub use rules::*;
pub use state::*;

use serde::{Deserialize, Serialize};

/// The six ability scores. Keys are always lower-case 3-letter codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Abilities {
    #[serde(default = "ten")]
    pub str: i32,
    #[serde(default = "ten")]
    pub dex: i32,
    #[serde(default = "ten")]
    pub con: i32,
    #[serde(default = "ten")]
    pub int: i32,
    #[serde(default = "ten")]
    pub wis: i32,
    #[serde(default = "ten")]
    pub cha: i32,
}

fn ten() -> i32 {
    10
}

pub const ABILITY_KEYS: [&str; 6] = ["str", "dex", "con", "int", "wis", "cha"];

impl Default for Abilities {
    fn default() -> Self {
        Self { str: 10, dex: 10, con: 10, int: 10, wis: 10, cha: 10 }
    }
}

impl Abilities {
    pub fn get(&self, key: &str) -> Option<i32> {
        Some(match key {
            "str" => self.str,
            "dex" => self.dex,
            "con" => self.con,
            "int" => self.int,
            "wis" => self.wis,
            "cha" => self.cha,
            _ => return None,
        })
    }
    pub fn get_mut(&mut self, key: &str) -> Option<&mut i32> {
        Some(match key {
            "str" => &mut self.str,
            "dex" => &mut self.dex,
            "con" => &mut self.con,
            "int" => &mut self.int,
            "wis" => &mut self.wis,
            "cha" => &mut self.cha,
            _ => return None,
        })
    }
    pub fn set(&mut self, key: &str, v: i32) {
        if let Some(slot) = self.get_mut(key) {
            *slot = v;
        }
    }
    /// Standard 5e modifier: floor((score - 10) / 2).
    pub fn modifier(&self, key: &str) -> i32 {
        self.get(key).map(ability_mod).unwrap_or(0)
    }
    pub fn iter(&self) -> impl Iterator<Item = (&'static str, i32)> + '_ {
        ABILITY_KEYS.iter().map(move |k| (*k, self.get(k).unwrap()))
    }
}

pub fn ability_mod(score: i32) -> i32 {
    ((score - 10) as f64 / 2.0).floor() as i32
}

/// A named, levelled chunk of rules text with optional attached modifiers.
/// Used for species traits, class features, background features, feats and
/// creature traits/actions alike.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Feature {
    pub name: String,
    #[serde(default = "one")]
    pub level: u32,
    #[serde(default)]
    pub description: String,
    /// A short version of the description for printouts (stat block,
    /// cheat sheet), where the SRD's full text would not fit on a page.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub summary: String,
    /// The book that added this feature to a class from a file of its own
    /// (`add_to = "barbarian"`, see [`crate::library::ClassAddition`]).
    /// Set when the content loads, never written back to the class's file.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub added_by: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub modifiers: Vec<Modifier>,
    /// Limited-use features, e.g. `uses = "1 + floor(level / 4)"`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub uses: String,
    /// `short_rest`, `long_rest`, `dawn`, ... free text.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub recharge: String,
    /// Optional attack block for creature actions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attack: Option<Attack>,
    /// A choice: the feats tagged with this word are the options
    /// (`options = "fighting_style"`). The character's picks are stored in
    /// `Character.choices` under this feature's name.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub options: String,
    /// How many options to pick (formula, default 1), e.g.
    /// `"if(class.warlock.level >= 5, 3, 2)"`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub choose: String,
    /// A proficiency this feature gives (`"skill.persuasion"`, `"save.wis"`)
    /// whose `options` pick is only for a character who already has it from
    /// something else: "if you already have this proficiency, you instead
    /// gain…". Without it elsewhere, the pick is 0.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub if_already: String,
    /// Spell ids this feature grants: always prepared, never counted
    /// against the prepared or known limits (domain spells, racial magic).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub spells: Vec<String>,
    /// Spells the player picks for this feature, e.g. the high elf's
    /// `spell_choice = { count = 1, list = "wizard", level = 0 }`. The picks
    /// are stored in `Character.choices` under this feature's name and are
    /// granted like `spells`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spell_choice: Option<SpellChoice>,
    /// How many skills this feature lets the player pick for expertise
    /// (formula), e.g. the rogue's `"if(class.rogue.level >= 6, 4, 2)"`.
    /// The picks are the character's `expertise`, from skills they are
    /// proficient in.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub expertise: String,
    /// What using it costs in a fight: `"action"`, `"bonus_action"`,
    /// `"reaction"`, `"free"` for one used without an action (Action Surge,
    /// Sneak Attack) or `"passive"` for one always at work in a fight
    /// (Savage Attacks, Evasion). Such features are listed on the player's
    /// Combat tab.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub action: String,
    /// The ability its spells (granted or picked, its own and those of its
    /// picks) are cast with: an ability key (`"cha"`), or `"choice"` for the
    /// ability picked under it (an `ability_<key>` or `casting_<key>` option).
    /// Empty: none of its own.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub spellcasting_ability: String,
    /// A feature the app already puts into play that this one works like
    /// (`"Evasion"`, `"Divine Strike"`, `"Bardic Inspiration"`): a
    /// homebrew feature of any name gets its Use button or what it does on
    /// its own. See [`crate::passives::BUILT_INS`].
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub works_like: String,
    /// Numbers of its own where the built-in it works like has fixed ones.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub works_like_with: Option<LikeWith>,
    /// What using it does, as a spell would: see [`FeatureEffect`]. Its Use
    /// button casts it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effect: Option<Box<FeatureEffect>>,
    /// Another feature whose uses it spends (`"Channel Divinity"`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub uses_from: String,
}

/// What a feature that works like a built-in one does differently: the
/// class whose level counts, its dice, its range and its damage type.
/// Anything left out keeps the built-in's own.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct LikeWith {
    /// The class whose level the built-in goes by (a bard's level for
    /// Bardic Inspiration's die): `"my_class"`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub class: String,
    /// Dice instead of the built-in's (`"1d6"`, `"d8"`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub dice: String,
    /// Feet instead of the built-in's reach (an aura's 10 ft).
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub range: u32,
    /// A damage type instead of the built-in's.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub damage_type: String,
}

fn is_zero_u32(n: &u32) -> bool {
    *n == 0
}

impl Feature {
    /// True when the description already gives the attack in words, as the
    /// SRD's stat blocks do ("Melee Weapon Attack: +4 to hit, reach 5 ft.…"),
    /// so a stat block shows the description and not the numbers again.
    pub fn states_its_attack(&self) -> bool {
        self.attack.is_some() && self.description.contains(" to hit")
    }
}

/// A pick of spells a feature offers: how many, from which class's list
/// (empty means any list; `"cleric,wizard"` either) and of which spell level
/// (0 is a cantrip), optionally only of some schools (`"divination,enchantment"`),
/// only rituals, only spells that need an attack roll, or only the spells
/// named in `from`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct SpellChoice {
    #[serde(default = "one")]
    pub count: u32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub list: String,
    #[serde(default)]
    pub level: u32,
    /// Any level from cantrips up to `level` ("two spells of a level you can
    /// cast"), not only that one.
    #[serde(default, skip_serializing_if = "is_false")]
    pub up_to: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub school: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub ritual: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub attack: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub from: Vec<String>,
}

fn is_false(b: &bool) -> bool {
    !*b
}

/// "a, b or c"
fn or_words(words: &[&str]) -> String {
    match words {
        [] => String::new(),
        [one] => one.to_string(),
        [rest @ .., last] => format!("{} or {last}", rest.join(", ")),
    }
}

fn comma_list(s: &str) -> Vec<&str> {
    s.split(',').map(str::trim).filter(|x| !x.is_empty()).collect()
}

impl SpellChoice {
    /// "one wizard cantrip", "2 1st-level divination or enchantment spells",
    /// "one cantrip that needs an attack roll".
    pub fn describe(&self) -> String {
        let mut words: Vec<String> = Vec::new();
        if self.level > 0 {
            words.push(ordinal_level(self.level));
        }
        let schools = comma_list(&self.school);
        if !schools.is_empty() {
            words.push(or_words(&schools));
        }
        if self.ritual {
            words.push("ritual".into());
        }
        let lists = comma_list(&self.list);
        if !lists.is_empty() {
            words.push(or_words(&lists));
        }
        if self.up_to && self.level > 0 {
            words.retain(|w| *w != ordinal_level(self.level));
        }
        let noun = if self.level == 0 { "cantrip" } else { "spell" };
        words.push(if self.count == 1 { noun.to_string() } else { format!("{noun}s") });
        let mut out = format!("{} {}", if self.count == 1 { "one".to_string() } else { self.count.to_string() }, words.join(" "));
        if self.attack {
            out.push_str(if self.count == 1 { " that needs an attack roll" } else { " that need an attack roll" });
        }
        if self.up_to && self.level > 0 {
            out.push_str(&format!(" of {} or lower", ordinal_level(self.level).replace("-level", " level")));
        }
        if !self.from.is_empty() {
            out.push_str(" from a short list");
        }
        out
    }

    /// Whether a spell is one this choice allows.
    pub fn allows(&self, spell: &Spell) -> bool {
        let lists = comma_list(&self.list);
        let schools = comma_list(&self.school);
        !spell.hidden
            && (spell.level == self.level || (self.up_to && spell.level < self.level))
            && (lists.is_empty() || spell.classes.iter().any(|c| lists.contains(&c.as_str())))
            && (schools.is_empty() || schools.iter().any(|s| s.eq_ignore_ascii_case(&spell.school)))
            && (!self.ritual || spell.ritual)
            && (!self.attack || spell.attack)
            && (self.from.is_empty() || self.from.contains(&spell.id))
    }
}

/// "1st-level", "2nd-level", ...
pub fn ordinal_level(n: u32) -> String {
    let suffix = match (n % 10, n % 100) {
        (1, x) if x != 11 => "st",
        (2, x) if x != 12 => "nd",
        (3, x) if x != 13 => "rd",
        _ => "th",
    };
    format!("{n}{suffix}-level")
}

fn one() -> u32 {
    1
}

/// Attack line for creature actions / weapon templates.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Attack {
    #[serde(default)]
    pub to_hit: i32,
    /// e.g. "reach 5 ft." or "range 80/320 ft."
    #[serde(default)]
    pub reach: String,
    /// Dice formula, e.g. "1d6 + 2".
    #[serde(default)]
    pub damage: String,
    #[serde(default)]
    pub damage_type: String,
    /// More damage on every hit, of a type of its own: "plus 2d6 fire". It is
    /// rolled with the hit; anything else written here is only a note.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub extra: String,
}

impl Attack {
    /// The dice and type of each part of [`Attack::extra`] that says just
    /// that ("plus 2d6 fire", "7 (2d6) fire damage"). One with words of its
    /// own ("plus 2d6 poison if it is asleep") is left to the DM.
    pub fn extra_dice(&self) -> Vec<(String, String)> {
        let text = self.extra.trim().trim_end_matches('.').to_lowercase();
        let text = text.strip_prefix("plus ").unwrap_or(&text);
        let part = |p: &str| {
            let p = p.trim().trim_end_matches(',').trim_end_matches(" damage").trim();
            let (dice, kind) = p.rsplit_once(' ')?;
            let dice = match dice.split_once('(') {
                Some((avg, d)) if avg.trim().chars().all(|c| c.is_ascii_digit()) => d.trim().strip_suffix(')')?,
                Some(_) => return None,
                None => dice.trim(),
            };
            let formula = dice.starts_with(|c: char| c.is_ascii_digit()) && dice.chars().all(|c| c.is_ascii_digit() || matches!(c, 'd' | '+' | '-' | ' '));
            (formula && crate::class_options::DAMAGE_TYPES.contains(&kind)).then(|| (dice.to_string(), kind.to_string()))
        };
        text.split(" plus ").flat_map(|p| p.split(" and ")).filter_map(part).collect()
    }
}

/// What a feature does when used, in a spell's own words (see
/// [`crate::feature_effects`]): its Use button casts it as a spell that
/// costs no slot. Formulas may use the sheet's variables (`pb`, `wis_mod`,
/// `class.cleric.level`).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct FeatureEffect {
    /// Who it is for: `"self"`, `"ally"`, `"creature"` or `"area"` (left
    /// out: from its range and area).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub targets: String,
    /// "Self", "Touch", "30 feet".
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub range: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub area: Option<Area>,
    /// The ability of its saving throw (`"wis"`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub save: String,
    /// The save's DC, a formula (`"8 + pb + wis_mod"`); left out: the
    /// character's spell save DC.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub dc: String,
    /// An attack roll's bonus, a formula (`"pb + str_mod"`); left out: no
    /// attack roll.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub attack: String,
    /// The ability whose modifier `mod` is in `heal` and `damage`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub ability: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub damage: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub damage_type: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub save_half: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub heal: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub temp_hp: String,
    /// Conditions it brings ("frightened").
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub condition: String,
    /// "1 minute", "Instantaneous".
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub duration: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub repeat_save: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub concentration: bool,
    /// Its targets' numbers while it lasts, as a spell's.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub modifiers: Vec<Modifier>,
    /// The user's weapon hits on its target add this (`"1d6"`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub mark: String,
    /// Its look on the map, when not the automatic one (see spells).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub animation: String,
    // ---- triggers (see [`crate::triggers`])
    /// What sets it off on its own, instead of a Use button only:
    /// `"on_hit"`, `"hit_taken"`, `"turn_start"`, `"turn_end"`,
    /// `"drop_foe"`, `"on_save"` or `"aura"`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub when: String,
    /// `on_hit` and `hit_taken`: `"melee"` or `"ranged"` only (left out: any).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub weapon: String,
    /// At most once on each turn.
    #[serde(default, skip_serializing_if = "is_false")]
    pub once_per_turn: bool,
    /// It takes the reaction (always for `hit_taken`).
    #[serde(default, skip_serializing_if = "is_false")]
    pub reaction: bool,
    /// The player chooses to use it: it is offered, not done on its own.
    #[serde(default, skip_serializing_if = "is_false")]
    pub ask: bool,
    /// `on_save`: only on a made save (`true`) or a failed one (`false`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub made: Option<bool>,
    /// Only while this formula holds (`"raging"`, `"hp.max > 10"`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub only_if: String,
}
