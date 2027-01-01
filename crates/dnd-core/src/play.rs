//! Things that happen at the table: rolls everyone sees, attacks and spells
//! against a target, turns, rests, death saves, choosing spells. Every one
//! of them is decided here, on the DM's machine, and told to the table
//! through [`Campaign::say`], so no app has to be trusted with the dice.

use crate::expr::{self, Env};
use crate::library::Library;
use crate::model::*;
use crate::scenes::Moment;
use crate::range::{InRange, Reach};
use crate::sheet::{Sheet, SpellcastingBlock};
use crate::spellfx::{self, Aim, Placed};
use crate::World;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RollMode {
    #[default]
    Normal,
    Advantage,
    Disadvantage,
}

/// What an action came to, in words for the table and in numbers.
/// What a player picks for one attack: Sneak Attack (on unless held
/// back), a slot for Divine Smite (0: none), Reckless Attack.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AttackOpts {
    #[serde(default = "yes")]
    pub sneak: bool,
    #[serde(default)]
    pub smite: u32,
    #[serde(default)]
    pub reckless: bool,
    /// An opportunity attack (its offer's id): it spends their reaction.
    #[serde(default)]
    pub opportunity: u64,
    /// Stunning Strike on a melee hit: 1 ki, a Constitution save.
    #[serde(default)]
    pub stun: bool,
    /// Add their Bardic Inspiration die to the roll.
    #[serde(default)]
    pub inspire: bool,
    /// Stroke of Luck: it hits, without a roll. Never from a phone.
    #[serde(skip)]
    pub sure_hit: bool,
    /// Divine Strike, Colossus Slayer: their extra damage on a hit, once a turn.
    #[serde(default = "yes")]
    pub strike: bool,
    /// Open Hand Technique on a Flurry of Blows hit.
    #[serde(default)]
    pub open_hand: OpenHand,
    /// Lucky: the same attack rolled again. Never from a phone.
    #[serde(skip)]
    pub again: bool,
    /// What the weapon's magic adds, picked: the number of its strike,
    /// from 1 (0: none), and the charges for it.
    #[serde(default)]
    pub item_strike: u32,
    #[serde(default)]
    pub item_charges: u32,
    /// An attack a feature gives besides those of the Attack action.
    #[serde(default)]
    pub how: AttackHow,
    /// Quivering Palm on an unarmed strike's hit: 3 ki.
    #[serde(default)]
    pub quiver: bool,
    /// Hurl Through Hell on a hit.
    #[serde(default)]
    pub hurl: bool,
    /// A melee attack that takes a creature to 0 hit points knocks it out
    /// instead of killing it: unconscious and stable.
    #[serde(default)]
    pub knock_out: bool,
}

impl Default for AttackOpts {
    fn default() -> Self {
        Self { sneak: true, smite: 0, reckless: false, opportunity: 0, stun: false, inspire: false, sure_hit: false, strike: true, open_hand: OpenHand::No, again: false, item_strike: 0, item_charges: 0, how: AttackHow::Normal, quiver: false, hurl: false, knock_out: false }
    }
}

/// An attack a feature gives besides those of the Attack action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AttackHow {
    #[default]
    Normal,
    /// A frenzied barbarian's melee weapon attack, as a bonus action.
    Frenzy,
    /// Retaliation: a melee weapon attack on who just hurt them, with their reaction.
    Retaliation,
    /// Giant Killer: on a Large or larger creature within 5 feet that just
    /// attacked them, with their reaction.
    GiantKiller,
    /// Horde Breaker: once a turn, the same weapon on another creature
    /// within 5 feet of the first.
    HordeBreaker,
    /// Volley: the action, a ranged attack on each creature within 10 feet of a point.
    Volley,
    /// Whirlwind Attack: the action, a melee attack on each creature within 5 feet.
    Whirlwind,
}

impl AttackOpts {
    /// The attack is sent: what was picked for it alone is picked again
    /// for the next (a Volley or Whirlwind goes on to its other targets).
    pub fn riders_spent(&mut self) {
        self.quiver = false;
        self.hurl = false;
        if !matches!(self.how, AttackHow::Volley | AttackHow::Whirlwind) {
            self.how = AttackHow::Normal;
        }
    }
}

impl AttackHow {
    pub fn label(self) -> &'static str {
        match self {
            AttackHow::Normal => "Attack",
            AttackHow::Frenzy => "Frenzy (bonus action)",
            AttackHow::Retaliation => "Retaliation (reaction)",
            AttackHow::GiantKiller => "Giant Killer (reaction)",
            AttackHow::HordeBreaker => "Horde Breaker",
            AttackHow::Volley => "Volley",
            AttackHow::Whirlwind => "Whirlwind Attack",
        }
    }

    /// What it is, for a tooltip.
    pub fn tip(self) -> &'static str {
        match self {
            AttackHow::Normal => "One of the attacks of the Attack action",
            AttackHow::Frenzy => "In a frenzy: one melee weapon attack as a bonus action on each of your turns",
            AttackHow::Retaliation => "Your reaction: a melee weapon attack on a creature within 5 feet that just damaged you",
            AttackHow::GiantKiller => "Your reaction: an attack on a Large or larger creature within 5 feet that just attacked you",
            AttackHow::HordeBreaker => "Once a turn: the same weapon on another creature within 5 feet of the one you just attacked",
            AttackHow::Volley => "Your action: a ranged attack on each creature within 10 feet of a point. Attack each target in turn",
            AttackHow::Whirlwind => "Your action: a melee attack on each creature within 5 feet of you. Attack each target in turn",
        }
    }

    /// The feature that gives it.
    pub fn feature(self) -> &'static str {
        match self {
            AttackHow::Normal => "",
            AttackHow::Frenzy => "Frenzy",
            AttackHow::Retaliation => "Retaliation",
            AttackHow::GiantKiller => "Giant Killer",
            AttackHow::HordeBreaker => "Horde Breaker",
            AttackHow::Volley => "Volley",
            AttackHow::Whirlwind => "Whirlwind Attack",
        }
    }
}

fn yes() -> bool {
    true
}

/// Open Hand Technique, on a Flurry of Blows hit: knock the target prone
/// (a Dexterity save), push it 15 feet (a Strength save), or take away its
/// reactions.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OpenHand {
    #[default]
    No,
    Prone,
    Push,
    Reactions,
}

/// What rides on one attack besides its damage: the critical range, more
/// dice on a critical hit, Sneak Attack if it applies.
#[derive(Debug, Clone, Default)]
pub(crate) struct Riders {
    crit_range: u32,
    crit_extra: u32,
    sneak: Option<crate::sheet::ExtraDamage>,
    /// Stroke of Luck: a hit without a roll.
    sure_hit: bool,
    /// A bonus kept for a roll that would miss without it, and what it is
    /// (Foe Slayer): spent on the roll, it isn't added to the damage.
    rescue: (i32, String),
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ActionResult {
    pub text: String,
    #[serde(default)]
    pub hit: Option<bool>,
    #[serde(default)]
    pub total: i64,
    #[serde(default)]
    pub damage: i32,
}

/// What a combatant shrugs off of one kind of damage.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Defended {
    pub immune: bool,
    pub resists: bool,
    pub vulnerable: bool,
    /// Ones that hold only now and then ("Starry Form"): the DM's call.
    pub maybe: Vec<String>,
}

/// Whether a character's resistance with a "when" holds: `None` when the
/// table can't tell ("while holding it" it can; "Starry Form" it can't).
/// "7 (2d6) piercing damage, or 3 (1d6) piercing damage if the swarm has half
/// of its hit points or fewer": the lesser dice.
fn swarm_damage(text: &str) -> Option<String> {
    let low = text.to_lowercase();
    let end = low.find("if the swarm has half")?;
    let part = &low[low[..end].rfind(", or ")?..end];
    let (open, close) = (part.find('(')?, part.find(')')?);
    Some(part[open + 1..close].trim().to_string())
}

/// Where a Mystic Arcanum spell's one casting is counted, in a character's `uses`.
pub fn arcanum_key(spell: &str) -> String {
    format!("Mystic Arcanum: {spell}")
}

pub fn defense_holds(when: &str, magical: bool, raging: bool) -> Option<bool> {
    let mut all = true;
    for part in when.split(',').map(|p| p.trim().to_lowercase()).filter(|p| !p.is_empty()) {
        let ok = if part.contains("nonmagical") {
            !magical
        } else if part.contains("rag") {
            raging
        } else if ["curse", "holding", "carrying", "while it has", "heavy armor", "aura", "wearing", "attuned"].iter().any(|k| part.contains(k)) {
            // what the item or feature already needs before it counts
            true
        } else {
            return None;
        };
        all &= ok;
    }
    Some(all)
}

/// The highest every `NdS` of a formula can roll, added up ("2d6 + 1d4 + 3" -> 16).
pub fn max_dice(formula: &str) -> i32 {
    let mut total = 0;
    let b: Vec<char> = formula.chars().collect();
    let mut i = 0;
    while i < b.len() {
        let start = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        let in_word = start > 0 && (b[start - 1].is_alphanumeric() || b[start - 1] == '_' || b[start - 1] == '.');
        if !in_word && i + 1 < b.len() && (b[i] == 'd' || b[i] == 'D') && b[i + 1].is_ascii_digit() {
            let n: i32 = if i > start { b[start..i].iter().collect::<String>().parse().unwrap_or(1) } else { 1 };
            i += 1;
            let s0 = i;
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
            total += n * b[s0..i].iter().collect::<String>().parse::<i32>().unwrap_or(0);
        } else if i == start {
            i += 1;
        }
    }
    total
}

/// The die of a formula's first dice term: 12 for "1d12 + 6" or "2d6r2 + 3".
fn weapon_die(formula: &str) -> Option<i32> {
    let t = formula.split(|c: char| c == '+' || c == '-' || c.is_whitespace()).find(|t| t.contains('d'))?;
    let (_, s) = t.split_once('d')?;
    s.chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().ok()
}

/// A critical hit's damage: every die rolled twice (the 2014 rule), or with
/// `max_extra` (a house rule) rolled once with the extra dice at their highest.
pub fn crit_dice(formula: &str, max_extra: bool) -> String {
    match (max_extra, max_dice(formula)) {
        (true, m) if m > 0 => format!("{formula} + {m}"),
        (true, _) => formula.to_string(),
        (false, _) => mul_dice(formula, 2),
    }
}

/// Multiply the number of dice in every `NdS` of a formula ("1d8 + 3" x2 ->
/// "2d8 + 3"): critical hits, cantrips growing with level, bigger slots.
pub fn mul_dice(formula: &str, k: u32) -> String {
    let b: Vec<char> = formula.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < b.len() {
        let start = i;
        let mut j = i;
        while j < b.len() && b[j].is_ascii_digit() {
            j += 1;
        }
        let in_word = start > 0 && (b[start - 1].is_alphanumeric() || b[start - 1] == '_' || b[start - 1] == '.');
        let is_die = !in_word && j + 1 < b.len() && (b[j] == 'd' || b[j] == 'D') && b[j + 1].is_ascii_digit();
        if is_die {
            let n: u32 = if j > start { b[start..j].iter().collect::<String>().parse().unwrap_or(1) } else { 1 };
            out.push_str(&(n * k).to_string());
            out.push('d');
            i = j + 1;
            while i < b.len() && b[i].is_ascii_digit() {
                out.push(b[i]);
                i += 1;
            }
        } else if j > start {
            out.extend(&b[start..j]);
            i = j;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    out
}

/// What a character's spell is cast with: their own numbers, or an item's
/// (`item` names it; its charges pay instead of a slot).
#[derive(Debug, Clone, Default)]
pub(crate) struct ItemPay {
    pub item: String,
    pub dc: i32,
    pub attack: i32,
    pub ability_mod: i32,
    /// An invocation's spell cast at will: no slot.
    pub free: bool,
    /// The feature whose use pays for it instead of a slot (Infernal Legacy).
    pub granted: Option<crate::class_options::GrantedCast>,
    /// A feature used, not a spell cast (see [`crate::feature_effects`]):
    /// no slot, and none of the caster's spellcasting features apply.
    pub feature: bool,
    /// Metamagic and who it shields.
    pub opts: crate::class_options::CastOpts,
}

/// Who casts a spell, as far as its dice go.
#[derive(Default)]
struct Caster {
    combatant: Option<String>,
    /// The character casting it (their features: Potent Cantrip, Disciple of Life).
    pc: Option<String>,
    /// Where its area bursts from, when put on the map (cover on Dexterity saves).
    origin: Option<(f32, f32)>,
    dc: i32,
    attack: i32,
    ability_mod: i32,
    level: u32,
    /// Careful Spell: these make their save whatever they roll.
    protect: Vec<String>,
    /// Heightened Spell: this one has disadvantage on its save.
    heighten: String,
    /// Extended Spell: what it leaves lasts twice as long.
    extend: bool,
    /// A feature used as a spell: none of the caster's spellcasting features.
    feature: bool,
    /// Empowered Spell: damage dice the player may roll again.
    empower: i32,
    /// The shape each target takes, for a spell that gives one.
    shapes: Vec<String>,
    /// Added to its damage, and to its healing (a sidekick's features).
    more: (i32, i32),
    /// Overchannel: the damage dice at their highest.
    max_damage: bool,
}

/// What came of a spell.
struct Resolved {
    parts: Vec<String>,
    damage: i32,
    any_hit: Option<bool>,
    /// Each target, and whether the spell took hold.
    hits: Vec<(String, bool)>,
    /// What it leaves on whom, put once its caster's concentration is settled.
    holds: Vec<(String, crate::model::SpellOn)>,
}

/// How far a spell reaches for this caster: its own range, stretched by
/// what the sheet says, and far enough to catch the edge of its area.
pub fn spell_reach(spell: &Spell, percent: u32) -> Reach {
    let mut r = Reach::parse(&spell.range);
    let from_self = spell.range.trim().to_lowercase().starts_with("self");
    if from_self {
        if let (true, Some(a)) = (r.self_only, &spell.area) {
            r = Reach { normal: a.size, long: a.size, ..Default::default() };
        } else if r.self_only && (spell.attack || !spell.save.trim().is_empty()) {
            // it stays on the caster and is used on someone: "within 60
            // feet of you", or a touch (Vampiric Touch)
            let d = spell.description.to_lowercase();
            let feet = d.find("within ").and_then(|i| d[i + 7..].split(' ').next().and_then(|n| n.parse::<u32>().ok()).filter(|_| d[i..].starts_with("within ") && d[i..].contains("feet")));
            r = match feet {
                Some(n) => Reach { normal: n, long: n, ..Default::default() },
                None => Reach { melee: 5, ..Default::default() },
            };
        }
        return r;

    }
    r = r.scaled(if percent == 0 { 100 } else { percent });
    match &spell.area {
        Some(a) => r.widened(a.size),
        None => r,
    }
}

/// A count a spell gives as a formula of its slot ("1 + (slot - 2)") or of
/// its caster's level (`cantrip`: 1, then 2, 3 and 4 at levels 5, 11 and 17).
pub fn spell_count(formula: &str, spell: &Spell, slot: u32, level: u32) -> Option<u32> {
    if formula.trim().is_empty() {
        return None;
    }
    let mut env = Env::new();
    env.set("slot", slot.max(spell.level) as f64);
    env.set("level", level as f64);
    env.set("cantrip", cantrip_dice(level) as f64);
    expr::eval_int(formula, &env).ok().map(|n| n.max(1) as u32)
}

/// Whether a spell does anything to this kind of creature ("" is a character: a humanoid).
pub fn spell_affects(spell: &Spell, kind: &str) -> bool {
    let kind = if kind.trim().is_empty() { "humanoid" } else { kind };
    let is = |k: &String| kind.to_lowercase().contains(&k.to_lowercase());
    (spell.only.is_empty() || spell.only.iter().any(is)) && !spell.except.iter().any(is)
}

/// Bring a dead (or dying) character back with `hp` hit points.
pub fn revive(ch: &mut Character, hp: i32) {
    ch.hp.current = hp.max(1);
    ch.death_saves = Default::default();
    ch.conditions.retain(|c| c != "stable" && c != "unconscious" && c != "dead");
}

/// How many times a cantrip's dice are rolled at this character level.
pub fn cantrip_dice(level: u32) -> u32 {
    1 + (level >= 5) as u32 + (level >= 11) as u32 + (level >= 17) as u32
}

/// True when the spell is on the list of this class (by id or shared list).
pub fn on_class_list(lib: &Library, class: &str, spell: &Spell) -> bool {
    if spell.classes.iter().any(|c| c == class) {
        return true;
    }
    let lists = lib.classes.get(class).and_then(|c| c.spellcasting.as_ref()).map(|s| s.spell_lists.clone()).unwrap_or_default();
    spell.classes.iter().any(|c| lists.contains(c))
}

/// True when the spell is on one of the lists this spellcasting block draws
/// from: its class (and that class's `spell_lists`) or its subclass, so a
/// patron's expanded spells name the subclass id in `classes`.
pub fn on_list(lib: &Library, block: &SpellcastingBlock, spell: &Spell) -> bool {
    on_class_list(lib, &block.class, spell) || spell.classes.iter().any(|c| block.lists.contains(c))
}

/// The spellcasting block a character would cast this spell with.
pub fn casting_block(lib: &Library, sheet: &Sheet, spell: &Spell) -> Option<SpellcastingBlock> {
    // a spell from a feat or trait with an ability of its own (Fey Touched) casts with that
    if let Some(g) = sheet.granted_casting.iter().find(|g| g.spells.contains(&spell.id)) {
        return Some(SpellcastingBlock {
            class_name: g.source.clone(),
            ability: g.ability.clone(),
            attack_bonus: g.attack_bonus,
            save_dc: g.save_dc,
            ability_mod: g.ability_mod,
            ..Default::default()
        });
    }
    sheet.spellcasting.iter().find(|b| on_list(lib, b, spell)).or(sheet.spellcasting.first()).cloned()
}

/// Spells a character could add to the ones they know, and how many picks
/// are left: (cantrips left, spells left, ids to choose from). A class that
/// prepares from its whole list (cleric) only ever picks cantrips.
pub fn spell_picks(lib: &Library, ch: &Character, sheet: &Sheet) -> (u32, u32, Vec<String>) {
    let known_cantrips = ch.spells.known.iter().filter(|id| lib.spells.get(*id).map(|s| s.level == 0).unwrap_or(false)).count() as u32;
    let known_spells = ch.spells.known.len() as u32 - known_cantrips;
    let cantrip_max: u32 = sheet.spellcasting.iter().map(|b| b.cantrips_known).sum();
    let spell_max: u32 = sheet.spellcasting.iter().filter_map(|b| b.spell_limit).sum();
    let cantrips_left = cantrip_max.saturating_sub(known_cantrips);
    let spells_left = spell_max.saturating_sub(known_spells);
    let mut options = Vec::new();
    for s in lib.spells.values().filter(|s| !s.hidden && !ch.spells.known.contains(&s.id) && !sheet.spells_granted.contains(&s.id)) {
        let ok = sheet.spellcasting.iter().any(|b| on_list(lib, b, s) && if s.level == 0 { cantrips_left > 0 } else { b.spell_limit.is_some() && spells_left > 0 && s.level <= b.max_spell_level });
        if ok {
            options.push(s.id.clone());
        }
    }
    (cantrips_left, spells_left, options)
}

/// Spells a character may prepare or cast: the ones they know, the ones
/// their features grant (up to the highest level they can cast), plus the
/// whole class list for classes that prepare from it.
pub fn spells_available(lib: &Library, ch: &Character, sheet: &Sheet) -> Vec<String> {
    let mut v = ch.spells.known.clone();
    // an invocation's spells, cast at will
    for id in &sheet.at_will {
        if lib.spells.get(id).is_some_and(|s| !s.hidden) && !v.contains(id) {
            v.push(id.clone());
        }
    }
    let top = sheet.spellcasting.iter().map(|b| b.max_spell_level).max();
    for id in &sheet.spells_granted {
        // one a feature casts with its own uses is theirs whatever slots they have
        let ok = lib.spells.get(id).map(|s| !s.hidden && (s.level == 0 || top.map(|t| s.level <= t).unwrap_or(true) || !crate::class_options::granted_casts(sheet, s).is_empty())).unwrap_or(false);
        if ok && !v.contains(id) {
            v.push(id.clone());
        }
    }
    for s in lib.spells.values().filter(|s| !s.hidden && s.level > 0) {
        if sheet.spellcasting.iter().any(|b| b.spell_limit.is_none() && s.level <= b.max_spell_level && on_list(lib, b, s)) && !v.contains(&s.id) {
            v.push(s.id.clone());
        }
    }
    v
}

/// Set the spells a character knows to `wanted`, if the rules allow it.
/// Spells the DM already gave stay legal; with `add_only` (a game is
/// running) nothing may be dropped. With `free` (the DM allows rule
/// breaks) any visible spell may be picked and the counts aren't checked.
pub fn choose_spells(lib: &Library, ch: &mut Character, wanted: &[String], add_only: bool, free: bool) -> Result<(), String> {
    let sheet = crate::sheet::derive(ch, lib);
    if sheet.spellcasting.is_empty() {
        return if wanted.is_empty() { Ok(()) } else { Err("this character does not cast spells".into()) };
    }
    let mut list: Vec<String> = Vec::new();
    let (mut cantrips, mut leveled) = (0u32, 0u32);
    for id in wanted {
        if list.contains(id) {
            continue;
        }
        let spell = lib.spells.get(id).filter(|s| !s.hidden).ok_or_else(|| format!("unknown spell '{id}'"))?;
        if !ch.spells.known.contains(id) && !free {
            let ok = sheet.spellcasting.iter().any(|b| on_list(lib, b, spell) && (spell.level == 0 || (b.spell_limit.is_some() && spell.level <= b.max_spell_level)));
            if !ok {
                return Err(format!("{} is not a spell this character can learn yet", spell.name));
            }
        }
        if spell.level == 0 {
            cantrips += 1;
        } else {
            leveled += 1;
        }
        list.push(id.clone());
    }
    let had_cantrips = ch.spells.known.iter().filter(|id| lib.spells.get(*id).map(|s| s.level == 0).unwrap_or(false)).count() as u32;
    let had_leveled = ch.spells.known.len() as u32 - had_cantrips;
    let cantrip_max: u32 = sheet.spellcasting.iter().map(|b| b.cantrips_known).sum();
    let spell_max: u32 = sheet.spellcasting.iter().filter_map(|b| b.spell_limit).sum();
    if cantrips > cantrip_max.max(had_cantrips) && !free {
        return Err(format!("too many cantrips: this character knows {cantrip_max}"));
    }
    if leveled > spell_max.max(had_leveled) && !free {
        return Err(format!("too many spells: this character can have {spell_max}"));
    }
    if add_only && ch.spells.known.iter().any(|k| !list.contains(k)) {
        return Err("during a game you can add spells but not swap them".into());
    }
    ch.spells.known = list;
    let available = spells_available(lib, ch, &sheet);
    ch.spells.prepared.retain(|p| available.contains(p));
    Ok(())
}

impl World {
    pub(crate) fn d20_mode(&mut self, mode: RollMode) -> (i32, String) {
        self.d20(mode)
    }

    /// Dice that are this one's: a monster's are the app's to roll, even in
    /// the middle of a player's own.
    pub(crate) fn dice_of<R>(&mut self, cid: &str, roll: impl FnOnce(&mut World) -> R) -> R {
        let theirs = self.rng.player().is_none_or(|who| self.pc_of(cid).is_some() || self.run_by(cid).as_deref() == Some(who));
        if theirs {
            return roll(self);
        }
        let held = self.rng.set_aside();
        let out = roll(self);
        self.rng.take_up(held);
        out
    }

    pub(crate) fn d20(&mut self, mode: RollMode) -> (i32, String) {
        let a = self.rng.roll_die(20) as i32;
        match mode {
            RollMode::Normal => (a, a.to_string()),
            RollMode::Advantage => {
                let b = self.rng.roll_die(20) as i32;
                (a.max(b), format!("{} (advantage: {a}, {b})", a.max(b)))
            }
            RollMode::Disadvantage => {
                let b = self.rng.roll_die(20) as i32;
                (a.min(b), format!("{} (disadvantage: {a}, {b})", a.min(b)))
            }
        }
    }

    /// The character a combatant stands for.
    pub fn pc_of(&self, combatant_id: &str) -> Option<String> {
        match &self.campaign.encounter.find(combatant_id)?.kind {
            CombatantKind::Pc { id } => Some(id.clone()),
            _ => None,
        }
    }

    /// The combatant that stands for this character in the encounter.
    pub fn pc_combatant(&self, character_id: &str) -> Option<String> {
        self.campaign.encounter.combatants.iter().find(|c| matches!(&c.kind, CombatantKind::Pc { id } if id == character_id)).map(|c| c.id.clone())
    }

    /// Copy a character's hit points and conditions onto its token.
    pub fn sync_combatant_from_pc(&mut self, character_id: &str) {
        let Some(s) = self.sheet(character_id) else { return };
        let Some(cid) = self.pc_combatant(character_id) else { return };
        let conditions = self.campaign.character(character_id).map(|c| c.conditions.clone()).unwrap_or_default();
        if let Some(c) = self.campaign.encounter.find_mut(&cid) {
            c.hp = s.hp_current;
            c.hp_max = s.hp_max;
            c.temp_hp = s.hp_temp;
            c.ac = s.ac;
            c.conditions = conditions;
            c.size = s.size.clone();
            c.darkvision = s.darkvision.max(0) as u32;
        }
    }

    /// Copy a token's hit points back to the character sheet it stands for.
    pub fn sync_pc_from_combatant(&mut self, combatant_id: &str) {
        let Some(c) = self.campaign.encounter.find(combatant_id).cloned() else { return };
        if let CombatantKind::Pc { id } = &c.kind {
            if let Some(ch) = self.campaign.character_mut(id) {
                ch.hp.current = c.hp;
                ch.hp.temp = c.temp_hp;
            }
        }
    }

    pub fn save_bonus(&self, combatant_id: &str, ability: &str) -> i32 {
        let Some(c) = self.campaign.encounter.find(combatant_id) else { return 0 };
        match &c.kind {
            CombatantKind::Pc { id } => self.sheet(id).and_then(|s| s.saves.iter().find(|x| x.key == ability).map(|x| x.bonus)).unwrap_or(0) + self.aura_on(id).protection,
            CombatantKind::Creature { template } => self.library.creatures.get(template).map(|cr| cr.save_bonus(ability)).unwrap_or(0) + self.creature_save_extra(c, ability),
            CombatantKind::Custom => 0,
        }
    }

    /// Take hit points off a combatant, minding what its kind shrugs off.
    /// Returns the hit points lost and a note for the table.
    pub fn deal_damage(&mut self, target: &str, amount: i32, damage_type: &str) -> (i32, String) {
        self.deal_damage_as(target, amount, damage_type, false)
    }

    /// [`Self::deal_damage`], saying whether the damage is magical (a
    /// spell's): resistance to nonmagical damage doesn't count against it.
    pub fn deal_damage_as(&mut self, target: &str, amount: i32, damage_type: &str, magical: bool) -> (i32, String) {
        // "fire and radiant": half of each, so each meets its own resistance
        let kinds: Vec<&str> = damage_type.split(" and ").map(str::trim).filter(|k| !k.is_empty()).collect();
        if kinds.len() == 2 {
            let parts = [(amount - amount / 2, kinds[0].to_string()), (amount / 2, kinds[1].to_string())];
            let (lost, notes, after) = self.deal_hit(target, &parts, magical);
            let said: Vec<String> = notes.iter().zip(&parts).filter(|(n, _)| !n.is_empty()).map(|(n, p)| format!(" ({} {}:{})", p.0, p.1, n.trim_start_matches(" (").trim_end_matches(')')).replace(":", ": ")).collect();
            return (lost, said.concat() + &after);
        }
        let (lost, notes, after) = self.deal_hit(target, &[(amount, damage_type.to_string())], magical);
        (lost, notes.concat() + &after)

    }

    /// One hit of several kinds of damage ("piercing plus fire"): each kind
    /// meets the target's resistances, then all of it lands at once, so it
    /// is one concentration save and one drop to 0. Returns the hit points
    /// lost, a note for each kind, and what came of the hit.
    pub(crate) fn deal_hit(&mut self, target: &str, parts: &[(i32, String)], magical: bool) -> (i32, Vec<String>, String) {
        self.deal_hit_as(target, parts, magical, false)
    }

    /// Damage already weighed against what the target resists.
    pub fn settled_damage(&mut self, target: &str, amount: i32, damage_type: &str) -> (i32, String) {
        let (lost, _, after) = self.deal_hit_as(target, &[(amount, damage_type.to_string())], true, true);
        (lost, after)
    }

    fn deal_hit_as(&mut self, target: &str, parts: &[(i32, String)], magical: bool, settled: bool) -> (i32, Vec<String>, String) {
        let Some(c) = self.campaign.encounter.find(target).cloned() else { return (0, vec![String::new(); parts.len()], String::new()) };
        let mut kinds: Vec<(i32, String)> = Vec::new();
        let mut notes = Vec::new();
        // oil on them: 5 more fire damage the first time fire hurts
        let oil = self.oiled(target).filter(|_| parts.iter().any(|(n, t)| *n > 0 && t.trim().eq_ignore_ascii_case("fire")));
        if let Some(id) = oil {
            self.end_effect_quietly(id);
            self.campaign.say("", format!("the oil on {} catches: 5 more fire damage", c.name), "turn");
        }
        let mut burned = oil.is_none();
        for (n, damage_type) in parts {
            let dt = damage_type.trim().to_lowercase();
            let mut amount = (*n).max(0);
            if !burned && dt == "fire" && amount > 0 {
                amount += 5;
                burned = true;
            }
            let mut note = String::new();
            let d = if settled { Defended::default() } else { self.defenses(&c, &dt, magical) };
            if d.immune {
                amount = 0;
                note = " (immune)".into();
            } else if d.resists && d.vulnerable {
                // resistance first, then vulnerability: 25 is halved to 12, then doubled to 24
                amount = amount / 2 * 2;
                note = " (resisted, then vulnerable: halved, then doubled)".into();
            } else if d.resists {
                amount /= 2;
                note = " (resisted, halved)".into();
            } else if d.vulnerable {
                amount *= 2;
                note = " (vulnerable, doubled)".into();
            }
            if !d.maybe.is_empty() && amount > 0 {
                note.push_str(&format!(" · the DM decides whether it resists: {}", d.maybe.join(", ")));
            }
            notes.push(note);
            kinds.push((amount, dt));
        }
        let mut amount: i32 = kinds.iter().map(|k| k.0).sum();
        // what it was hurt by; radiant counts if any of the hit was
        let hurt: Vec<String> = kinds.into_iter().filter(|k| k.0 > 0).map(|k| k.1).collect();
        let dt = hurt.iter().find(|k| *k == "radiant").or(hurt.first()).cloned().unwrap_or_default();
        // someone tethered to it may take half of this in its place
        if amount > 0 && c.hp > 0 && !settled {
            if let Some(line) = self.cord_takes(target, amount, &dt) {
                return (0, notes, line);
            }
        }
        let mut note = String::new();
        let mut lost = 0;
        let mut down = false;
        let mut over = 0;
        let mut was_up = true;
        if let Some(cm) = self.campaign.encounter.find_mut(target) {
            was_up = cm.hp > 0;
            if cm.superficial(amount) {
                note.push_str(&format!(" (under its damage threshold {}: no damage)", cm.damage_threshold));
            }
            over = amount - amount.min(cm.temp_hp) - cm.hp.max(0);
            lost = cm.damage(amount);
            down = was_up && cm.hp <= 0;
        }
        // Wild Shape: the beast's hit points ran out; the druid comes back
        // and what is left over carries on to them
        let mut c = c;
        let taken = amount;
        if let (true, CombatantKind::Pc { id }) = (down, &c.kind) {
            let id = id.clone();
            if self.campaign.character(&id).is_some_and(|ch| ch.wild_shape.is_some()) {
                note.push_str(&self.shape_breaks(&id, target, 0));
                c = self.campaign.encounter.find(target).cloned().unwrap_or(c);
                amount = over.max(0);
                if let Some(cm) = self.campaign.encounter.find_mut(target) {
                    let n = cm.damage(amount);
                    if n > 0 {
                        note.push_str(&format!(", and the other {n} damage carries over"));
                    }
                    down = cm.hp <= 0;
                }
            }
        }
        // the same for a creature a spell gave another shape
        if down && c.was.is_some() {
            if let Some(l) = self.creature_shape_breaks(target, over.max(0)) {
                note.push_str(&l);
                c = self.campaign.encounter.find(target).cloned().unwrap_or(c);
                down = c.hp <= 0;
            }
        }
        // Relentless Endurance: down to 1 hit point instead, once a long rest
        if let (true, CombatantKind::Pc { id }) = (down, &c.kind) {
            let outright = amount - c.hp.max(0) >= c.hp_max;
            if !outright && self.uses_left(id, "Relentless Endurance") > 0 {
                self.spend_use(id, "Relentless Endurance", 1);
                if let Some(cm) = self.campaign.encounter.find_mut(target) {
                    cm.hp = 1;
                }
                down = false;
                note.push_str(&format!(" · Relentless Endurance: {} drops to 1 hit point instead", c.name));
            }
            // Relentless Rage: a save, their player's to roll
            if down && !outright {
                let line = self.relentless_rage(target);
                note.push_str(&line);
            }
        }
        // Undead Fortitude: a save to stay at 1 hit point
        if let (true, CombatantKind::Creature { .. }) = (down, &c.kind) {
            let line = self.undead_fortitude(target, amount, &dt);
            note.push_str(&line);
            down = self.campaign.encounter.find(target).is_some_and(|x| x.hp <= 0);
        }
        for k in hurt.iter().filter(|_| taken > 0) {
            self.note_hurt(target, k);
        }
        if taken > 0 {
            self.hurt_ends(target);
        }
        if let Some(cm) = self.campaign.encounter.find_mut(target) {
            // hurt again while stable: dying again
            if amount > 0 {
                cm.conditions.retain(|c| c != "stable");
            }
        }
        self.sync_pc_from_combatant(target);
        if let (CombatantKind::Pc { id }, true) = (&c.kind, amount > 0) {
            if let Some(ch) = self.campaign.character_mut(id) {
                ch.conditions.retain(|c| c != "stable");
            }
        }
        // hurt: a rage goes on
        if amount > 0 {
            self.rage_fed(target);
        }
        if down {
            // a character at 0 hit points falls unconscious, and prone
            if let CombatantKind::Pc { id } = &c.kind {
                for cond in ["unconscious", "prone"] {
                    self.add_condition(target, cond);
                    if let Some(ch) = self.campaign.character_mut(id) {
                        if !ch.conditions.iter().any(|x| x == cond) {
                            ch.conditions.push(cond.into());
                        }
                    }
                }
            }
            self.sidekick_falls(target);
            note.push_str(&format!(" · {} is down!", c.name));
            // (Relentless Rage may keep them up: then it ends with their turn if they stay down)
            if let CombatantKind::Pc { id } = &c.kind {
                if !self.pc_has(id, "Relentless Rage") {
                    self.end_rage(id, "unconscious");
                }
            }
        }
        // a character hurt at 0 hit points fails a death save (two on a
        // critical hit); damage that goes past 0 by their hit point maximum
        // or more kills outright
        if let (CombatantKind::Pc { id }, true) = (&c.kind, amount > 0 && (down || !was_up)) {
            let past = amount - c.temp_hp.max(0) - c.hp.max(0);
            let outright = c.hp_max > 0 && past >= c.hp_max;
            let hide = self.hides_death_saves(id);
            let fails = if self.crit_now { 2 } else { 1 };
            let mut died = false;
            if let Some(ch) = self.campaign.character_mut(id).filter(|ch| !ch.is_dead()) {
                if outright {
                    ch.death_saves.failures = 3;
                    died = true;
                    note.push_str(&format!(" · {past} damage past 0, their hit point maximum or more: {} dies outright", c.name));
                } else if !was_up {
                    ch.death_saves.failures = (ch.death_saves.failures + fails).min(3);
                    died = ch.death_saves.failures >= 3;
                    if !hide {
                        let n = ch.death_saves.failures;
                        note.push_str(&match (died, fails) {
                            (true, _) => format!(" · hurt at 0 hit points: a failed death save, the third. {} dies.", c.name),
                            (false, 2) => format!(" · a critical hit at 0 hit points: two failed death saves ({n} of 3)"),
                            _ => format!(" · hurt at 0 hit points: a failed death save ({n} of 3)"),
                        });
                    }
                }
            }
            if died {
                let id = id.clone();
                self.sync_combatant_from_pc(&id);
                self.play_death_scene(&id, Moment::Dead);
            }
        }
        // concentration: a save for each hit
        if let Some(n) = self.check_concentration(target, taken) {
            note.push_str(&n);
        }
        // the optional massive damage rule: a save owed
        if self.check_massive_damage(target, amount).is_some() {
            note.push_str(" · massive damage: it owes a save");
        }
        (lost, notes, note)
    }

    /// Give hit points back to a combatant (never above its maximum).
    pub fn heal(&mut self, target: &str, amount: i32) -> i32 {
        let mut got = 0;
        // ordinary healing does nothing for the dead
        if let Some(CombatantKind::Pc { id }) = self.campaign.encounter.find(target).map(|c| c.kind.clone()) {
            if self.campaign.character(&id).map(|c| c.is_dead()).unwrap_or(false) {
                return 0;
            }
        }
        if self.sidekick_id(target).is_some_and(|n| self.sidekick_dead(n)) {
            return 0;
        }
        if amount > 0 {
            if let Some(why) = self.cant_heal(target, true) {
                self.campaign.log(format!("{} can't regain hit points ({why})", self.who_is(target)));
                return 0;
            }
        }
        if let Some(cm) = self.campaign.encounter.find_mut(target) {
            let before = cm.hp;
            cm.hp = (cm.hp + amount.max(0)).min(cm.hp_max.max(cm.hp));
            got = cm.hp - before;
        }
        let woke = got > 0 && self.campaign.encounter.find(target).is_some_and(|c| c.hp == got);
        self.sync_pc_from_combatant(target);
        if woke {
            self.sidekick_wakes(target);
        }
        if let Some(CombatantKind::Pc { id }) = self.campaign.encounter.find(target).map(|c| c.kind.clone()) {
            if got > 0 {
                if let Some(ch) = self.campaign.character_mut(&id) {
                    ch.death_saves = Default::default();
                    // healed from 0: awake again, though prone until they stand
                    if woke {
                        ch.conditions.retain(|x| x != "unconscious");
                    }
                }
                if woke {
                    if let Some(cm) = self.campaign.encounter.find_mut(target) {
                        cm.conditions.retain(|x| x != "unconscious");
                    }
                }
            }
        }
        got
    }

    /// Give a combatant a condition, unless its kind can't have it (a
    /// creature's condition immunities). Whether it has it now.
    pub fn add_condition(&mut self, combatant: &str, condition: &str) -> bool {
        let cond = condition.trim().to_lowercase();
        let Some(c) = self.campaign.encounter.find(combatant) else { return false };
        if let CombatantKind::Creature { template } = &c.kind {
            if self.library.creatures.get(template).is_some_and(|cr| cr.condition_immunities.iter().any(|x| x.trim().eq_ignore_ascii_case(&cond))) {
                return false;
            }
        }
        let pc = self.pc_of(combatant);
        // Purity of Body, Mindless Rage, a paladin's aura
        if pc.as_deref().is_some_and(|id| self.pc_immune_to(id, &cond).is_some()) {
            return false;
        }
        let fell = cond == "prone" && !c.conditions.iter().any(|x| x == "prone");
        if let Some(c) = self.campaign.encounter.find_mut(combatant) {
            if !c.conditions.contains(&cond) {
                c.conditions.push(cond.clone());
            }
            // falling unconscious, a creature drops prone
            if cond == "unconscious" && !c.conditions.iter().any(|x| x == "prone") {
                c.conditions.push("prone".into());
            }
        }
        if let Some(ch) = pc.and_then(|id| self.campaign.character_mut(&id)) {
            if cond == "unconscious" && !ch.conditions.iter().any(|x| x == "prone") {
                ch.conditions.push("prone".into());
            }
            if !ch.conditions.contains(&cond) {
                ch.conditions.push(cond);
            }
        }
        // a mount that goes down, a rider knocked over
        if fell {
            self.went_prone(combatant);
        }
        true
    }

    /// What a combatant shrugs off of this damage: a creature from its
    /// stat block, a character from their sheet. Petrified resists it all.
    pub fn defenses(&self, c: &crate::model::Combatant, dt: &str, magical: bool) -> Defended {
        let mut d = Defended::default();
        if dt.is_empty() {
            return d;
        }
        let petrified = c.conditions.iter().any(|x| x.eq_ignore_ascii_case("petrified"));
        match &c.kind {
            CombatantKind::Creature { template } => {
                if let Some(cr) = self.library.creatures.get(template) {
                    // "bludgeoning, piercing, and slashing from nonmagical attacks"
                    let metal = self.metal_now.as_str();
                    let has = |list: &Vec<String>| list.iter().any(|x| {
                        let x = x.trim().to_lowercase().replace("non magical", "nonmagical");
                        // "damage from spells" (an archmage)
                        if x == "damage from spells" {
                            return magical && metal.is_empty() && self.spell_now;
                        }
                        // "piercing from magic weapons wielded by good creatures" (a rakshasa)
                        if x.contains("from magic weapons") {
                            return x.contains(dt) && magical && !self.spell_now && (self.good_now || !x.contains("good creatures"));
                        }
                        // a silvered or adamantine weapon gets past what names it
                        let past = (!metal.is_empty() && x.contains(metal.trim_end_matches("ed"))) || (metal == "silvered" && x.contains("nonsilver"));
                        x == dt || (x.contains(dt) && (!x.contains("nonmagical") || !magical) && !past)
                    });
                    d.immune = has(&cr.damage_immunities);
                    d.resists = has(&cr.damage_resistances);
                    d.vulnerable = has(&cr.damage_vulnerabilities);
                    match self.shadow_resists(c, dt) {
                        Some(true) => d.resists = true,
                        Some(false) => {}
                        None => d.maybe.push("resistance in dim light or darkness".into()),
                    }
                }
            }
            CombatantKind::Pc { id } => {
                let raging = c.conditions.iter().chain(self.campaign.character(id).map(|ch| ch.conditions.iter()).into_iter().flatten()).any(|x| x == "raging");
                if let Some(s) = self.sheet(id) {
                    // in heavy armor a rage gives nothing
                    let raging = raging && s.env.get("armor_heavy").copied().unwrap_or(0.0) == 0.0;
                    for x in s.defenses.iter().filter(|x| x.damage == dt || x.damage == "all" || (x.damage == "spells" && magical)) {
                        match defense_holds(&x.when, magical, raging) {
                            Some(true) => match x.kind.as_str() {
                                "immunity" => d.immune = true,
                                "vulnerability" => d.vulnerable = true,
                                _ => d.resists = true,
                            },
                            Some(false) => {}
                            None => d.maybe.push(format!("{} {} ({})", x.kind, x.damage, x.when)),
                        }
                    }
                }
            }
            CombatantKind::Custom => {}
        }
        d.resists |= petrified;
        d.vulnerable |= self.weak_to(&c.id, dt);
        self.rule_defenses(c, dt, &mut d);
        d
    }

    fn target_name(&self, id: &str) -> Result<(String, i32), String> {
        let c = self.campaign.encounter.find(id).ok_or("that target is not in the encounter")?;
        Ok((c.name.clone(), self.armor_class(c)))
    }

    /// A combatant that is out cold or held cannot attack or cast.
    pub(crate) fn can_act(&self, cid: &str) -> Result<(), String> {
        let Some(c) = self.campaign.encounter.find(cid) else { return Ok(()) };
        if c.hp <= 0 && c.hp_max > 0 {
            return Err(format!("{} is down", c.name));
        }
        if c.surprised {
            return Err(format!("{} is surprised: no move, action or reaction until its first turn ends", c.name));
        }
        for bad in ["incapacitated", "paralyzed", "petrified", "stunned", "unconscious"] {
            if c.conditions.iter().any(|x| x.eq_ignore_ascii_case(bad)) {
                return Err(format!("{} is {bad} and cannot act", c.name));
            }
        }
        Ok(())
    }

    /// Walking speed of a combatant in feet, as things stand right now.
    pub fn speed_of(&self, cid: &str) -> u32 {
        let Some(c) = self.campaign.encounter.find(cid) else { return 30 };
        for held in ["grappled", "restrained", "paralyzed", "petrified", "stunned", "unconscious"] {
            if c.conditions.iter().any(|x| x.eq_ignore_ascii_case(held)) {
                return 0;
            }
        }
        // exhaustion 5: speed 0
        if let CombatantKind::Pc { id } = &c.kind {
            if self.campaign.character(id).is_some_and(|ch| ch.exhaustion >= 5) {
                return 0;
            }
        }
        match &c.kind {
            // a sheet with no species yet has no speed: walk like anyone else
            CombatantKind::Pc { id } => self.homebrew_speed(cid, self.sheet(id).map(|s| s.speeds.get(c.move_mode.as_str()).copied().filter(|v| *v > 0 && !c.move_mode.is_empty()).unwrap_or(s.speed).max(0) as u32).filter(|s| *s > 0).unwrap_or(30)),
            // a creature that only flies or swims moves at its best speed
            CombatantKind::Creature { template } => {
                let base = self.library.creatures.get(template).and_then(|cr| cr.speed.get(c.move_mode.as_str()).copied().filter(|s| *s > 0 && !c.move_mode.is_empty()).or(cr.speed.get("walk").copied().filter(|s| *s > 0).or(cr.speed.values().copied().max()))).filter(|s| *s > 0).unwrap_or(30);
                self.homebrew_speed(cid, self.creature_speed(c, self.form_speed(c).unwrap_or(base)))
            }
            CombatantKind::Custom => 30,
        }
    }

    /// Feet a combatant can still walk this turn; None when it is not its
    /// turn in a fight (no budget applies).
    pub fn move_budget(&self, cid: &str) -> Option<u32> {
        let e = &self.campaign.encounter;
        if !e.active {
            return None;
        }
        let c = e.current().filter(|c| c.id == cid)?;
        if c.surprised {
            return Some(0);
        }
        Some((self.speed_of(cid) * if !c.dashed { 1 } else if c.struck.iter().any(|s| s == crate::sidekick_play::DASHED_TWICE) { 3 } else { 2 }).saturating_sub(c.moved))
    }

    /// A player walks their own token: on their turn in a fight, as far as
    /// the movement they have left; a good stretch at a time otherwise.
    pub fn player_walk(&mut self, cid: &str, to: crate::grid::Pos) -> Result<u32, String> {
        if !self.campaign.settings.players_move_tokens {
            return Err("the DM moves the tokens in this game".into());
        }
        // mounted: their mount carries them
        let riding = self.campaign.encounter.find(cid).map(|c| c.riding.clone()).unwrap_or_default();
        if !riding.is_empty() {
            return self.ride(cid, &riding, to);
        }
        let fps = self.campaign.map.feet_per_square.max(1);
        let in_fight = self.campaign.encounter.active;
        let enforce = self.campaign.settings.enforce_range;
        let budget = if in_fight {
            if self.campaign.encounter.current().map(|c| c.id != cid).unwrap_or(true) {
                return Err("wait for your turn".into());
            }
            if enforce {
                self.move_budget(cid).unwrap_or(0)
            } else {
                self.speed_of(cid).max(fps)
            }
        } else {
            match self.campaign.settings.player_move_limit {
                0 => self.speed_of(cid) * 4,
                n => n,
            }
        };
        if budget < fps {
            return Err(if self.speed_of(cid) == 0 { "you cannot move right now".to_string() } else { "no movement left this turn (Dash gives more)".to_string() });
        }
        // a jump: no farther than they can leap
        let jumping = self.campaign.encounter.find(cid).is_some_and(|c| c.move_mode == "jump");
        let budget = if jumping {
            let leap = self.jump_feet(cid);
            if leap < fps {
                return Err(format!("you can jump only {leap} ft: not a whole square (a 10-foot run first doubles it)"));
            }
            budget.min(leap)
        } else {
            budget
        };
        // crawling, or dragging someone held: each foot costs more
        let cost = self.move_cost(cid);
        let feet = self.move_token(cid, to, true, budget / fps / cost).map_err(|e| if in_fight && e.contains("cannot get there") { format!("too far or blocked: you have {budget} ft of movement left") } else { e })?;
        if in_fight {
            if let Some(c) = self.campaign.encounter.find_mut(cid) {
                c.moved += feet * cost;
            }
        }
        if jumping {
            self.landed(cid);
        }
        Ok(feet)
    }

    /// The Dash action: twice the movement this turn.
    pub fn dash(&mut self, character_id: &str) -> Result<(), String> {
        let cid = self.pc_combatant(character_id).ok_or("you are not in the fight")?;
        if !self.campaign.encounter.active || self.campaign.encounter.current().map(|c| c.id != cid).unwrap_or(true) {
            return Err("it is not your turn".into());
        }
        self.can_act(&cid)?;
        let cost = self.budget_either(&cid, character_id)?;
        let counted = self.counts_actions(&cid);
        let c = self.campaign.encounter.find_mut(&cid).unwrap();
        if c.dashed {
            // a second Dash with what is left (a rogue's Cunning Action): three times the speed
            if !counted || c.struck.iter().any(|s| s == crate::sidekick_play::DASHED_TWICE) {
                return Err("you already dashed this turn".into());
            }
            c.struck.push(crate::sidekick_play::DASHED_TWICE.into());
        }
        c.dashed = true;
        self.budget_spend(&cid, cost);
        let c = self.campaign.encounter.find_mut(&cid).unwrap();
        let name = c.name.clone();
        self.campaign.say(&name, "dashes", "turn");
        self.touch();
        Ok(())
    }

    pub(crate) fn fresh_turn(&mut self) {
        // a chance at an opportunity attack lapses with the turn
        self.campaign.encounter.opportunities.clear();
        // and so does a reaction to a hit
        self.campaign.encounter.last_attack = None;
        for c in &mut self.campaign.encounter.combatants {
            c.last_hit = None;
            // once a turn, anyone's turn: an opportunity attack may sneak again
            c.sneak_used = false;
            // Multiattack Defense counts the hits of one turn
            c.struck_by.clear();
        }
        let turn = self.campaign.encounter.turn;
        if let Some(c) = self.campaign.encounter.combatants.get_mut(turn) {
            c.moved = 0;
            c.dashed = false;
            c.action_used = false;
            c.bonus_used = false;
            c.cast_bonus = false;
            c.cast_other = false;
            c.readied = false;
            c.death_saved = false;
            c.attacks_made = 0;
            // surprised: no reaction until this turn ends
            c.reaction_used = c.surprised;
            c.disengaged = false;
            c.surged = false;
            c.flurry_left = 0;
            c.missed = None;
            c.rolled_one = false;
            c.struck.clear();
            c.horde_used = false;
            c.fired.clear();
            c.sweep.clear();
            c.swept.clear();
            c.last_target.clear();
            c.attacked_by.clear();
            c.missed_by = None;
            // Dodge lasts until the start of their next turn
            c.conditions.retain(|x| x != "dodging");
            // Reckless Attack lasts until the start of their next turn
            c.conditions.retain(|x| x != "reckless");
            if let CombatantKind::Pc { id } = c.kind.clone() {
                if let Some(ch) = self.campaign.character_mut(&id) {
                    ch.conditions.retain(|x| x != "reckless");
                    ch.conditions.retain(|x| x != "dodging");
                }
            }
        }
        // a new turn: each spell area may catch each creature once more
        for l in &mut self.campaign.map.lasting {
            l.struck.clear();
        }
        // Survivor: hit points back at the start of a champion's turn
        if let Some(id) = self.campaign.encounter.combatants.get(turn).map(|c| c.id.clone()) {
            self.helps_end(&id);
            self.survivor(&id);
            self.regenerate(&id);
            self.swallow_turn_start(&id);
            self.recharge_rolls(&id);
            self.lair_begins(&id);
            self.hardens(&id);
            self.condition_turn_start(&id);
            if let Some(c) = self.campaign.encounter.find_mut(&id) {
                c.legendary_offer = None;
            }
            self.holy_nimbus_turn(&id);
            self.rules_turn_start(&id);
            self.turn_triggers(&id, "turn_start");
            // a spell area that acts at the start of a turn (Moonbeam)
            self.areas_at_turn(&id, true);
            self.summon_rounds(&id);
        }
    }

    /// Can `attacker` reach `target` with this, and how does the d20 go?
    /// Checks distance (reach, normal and long range), walls in the way,
    /// an enemy next to a ranged attacker, and the conditions on both.
    /// Returns the roll mode to use, a note for the table, and whether a
    /// hit is an automatic critical. Without positions on the map only the
    /// conditions count.
    pub fn engage(&self, attacker: &str, target: &str, reach: &Reach, what: &str, is_attack: bool, mode: RollMode) -> Result<(RollMode, String, bool), String> {
        self.can_act(attacker)?;
        self.apart(attacker, target)?;
        let e = &self.campaign.encounter;
        let (Some(a), Some(t)) = (e.find(attacker), e.find(target)) else { return Ok((mode, String::new(), false)) };
        let rules = &self.library.rules;
        let rule = self.campaign.settings.distance_rule;
        let own = attacker == target;
        let dist = if own { Some(0) } else { crate::grid::combatant_distance_ft(a, t, rules, rule) };
        let has = |c: &Combatant, k: &str| c.conditions.iter().any(|x| x.eq_ignore_ascii_case(k));
        let (mut adv, mut dis): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
        let mut melee = reach.melee > 0 && reach.normal == 0;
        if let (Some(d), true, false) = (dist, self.campaign.settings.enforce_range, own) {
            if reach.self_only {
                return Err(format!("{what} only affects {}", a.name));
            }
            match reach.judge(d.max(0) as u32) {
                // a touch spell the familiar delivers
                None if self.touch_bearer(attacker, target, if what == "spell attack" && reach.normal == 0 { "" } else { what }).is_some() => melee = true,
                None => return Err(format!("{} is {d} ft away; {what} reaches {}", t.name, reach.describe())),
                Some(InRange::Melee) => melee = true,
                Some(InRange::Ranged) => melee = false,
                Some(InRange::Long) => {
                    melee = false;
                    if is_attack {
                        dis.push("long range".into());
                    }
                }
            }
            let map = &self.campaign.map;
            let centre = |c: &Combatant| c.pos.map(|p| (p.x as f32 + rules.size_squares(&c.size).max(1) as f32 / 2.0, p.y as f32 + rules.size_squares(&c.size).max(1) as f32 / 2.0));
            if map.width > 0 && !map.cells.is_empty() {
                if let (Some(_), Some(_)) = (centre(a), centre(t)) {
                    // total cover: nothing of it can be reached
                    if self.cover_between(attacker, target) == crate::tactics::Cover::Total {
                        return Err(format!("there is no clear line from {} to {}", a.name, t.name));
                    }
                }
            }
            if is_attack && !melee {
                let pc = |c: &Combatant| c.with_party();
                let crowded = e.combatants.iter().any(|o| {
                    o.id != a.id && o.hp > 0 && o.visible && pc(o) != pc(a) && !["incapacitated", "unconscious", "paralyzed", "stunned", "petrified", "blinded"].iter().any(|k| has(o, k)) && crate::grid::combatant_distance_ft(a, o, rules, rule).map(|x| x <= 5).unwrap_or(false)
                });
                if crowded {
                    dis.push("an enemy within 5 ft".into());
                }
            }
        }
        let mut auto_crit = false;
        if is_attack && !own {
            let close = dist.map(|d| d <= 5).unwrap_or(melee);
            for k in ["blinded", "poisoned", "frightened", "restrained", "prone"] {
                // (frightened: only while what frightens it is in its sight)
                if has(a, k) && !(k == "blinded" && self.senses_past(a, t, k)) && !(k == "frightened" && !self.fear_in_sight(attacker)) {
                    dis.push(k.to_string());
                }
            }
            // exhaustion 3: disadvantage on attack rolls
            if let Some(ex) = self.pc_of(attacker).and_then(|pc| self.campaign.character(&pc).map(|c| c.exhaustion)).filter(|e| *e >= 3) {
                dis.push(format!("exhaustion {ex}"));
            }
            // Faerie Fire: an outlined creature can't hide in plain sight
            if has(a, "invisible") && !has(a, "outlined") && !self.senses_past(t, a, "invisible") {
                adv.push("unseen attacker".into());
            } else if a.hidden_from.iter().any(|x| x == target) {
                adv.push("attacker hidden".into());
            } else if let Some(why) = self.dimmed_between(t, a).filter(|_| !has(t, "blinded")) {
                adv.push(format!("attacker unseen: {why}"));
            }
            for k in ["blinded", "paralyzed", "petrified", "restrained", "stunned", "unconscious"] {
                if has(t, k) && !(k == "blinded" && self.senses_past(t, a, k)) {
                    adv.push(format!("target {k}"));
                }
            }
            if has(t, "reckless") {
                adv.push("target attacking recklessly".into());
            }
            if has(t, "invisible") && !has(t, "outlined") && !self.senses_past(a, t, "invisible") {
                dis.push("target invisible".into());
            } else if t.hidden_from.iter().any(|x| x == attacker) {
                dis.push("target hidden".into());
            } else if let Some(why) = self.dimmed_between(a, t).filter(|_| !has(a, "blinded")) {
                dis.push(format!("target unseen: {why}"));
            }
            if has(t, "outlined") {
                adv.push("target outlined".into());
            }
            // someone's Help, and a sidekick's in the way of the attack
            if let Some((who, _)) = self.help_against(a, t).filter(|_| is_attack) {
                adv.push(format!("help from {who}"));
            }
            if let Some((_, who)) = self.guard_against(a, t).filter(|_| is_attack && dis.is_empty() && mode != RollMode::Disadvantage) {
                dis.push(format!("{who} defends"));
            }
            // the flanking rule, when the campaign uses it
            if melee && self.flank_gives(attacker, target).0 {
                adv.push("flanking".into());
            }
            // homebrew conditions on either
            let (more_adv, more_dis) = self.homebrew_attack(attacker, target);
            adv.extend(more_adv);
            dis.extend(more_dis);
            // creature traits: Pack Tactics, Sunlight Sensitivity
            if self.pack_tactics(attacker, target) {
                adv.push("Pack Tactics".into());
            }
            if self.sunlit(attacker) {
                dis.push("Sunlight Sensitivity".into());
            }
            // class features: Feral Senses, Purity of Spirit, Escape the Horde
            self.feature_modes(a, t, &mut adv, &mut dis);
            // squeezing, a gaze looked away from, a fight underwater
            self.rule_modes(a, t, what, melee, dist, reach, &mut adv, &mut dis)?;
            // the Protection fighting style of a shield-bearer beside the target
            if let Some((_, who)) = self.protector(a, t).filter(|_| dis.is_empty() && mode != RollMode::Disadvantage) {
                dis.push(format!("{who} protects"));
            }
            // Dodge: if it can see the attacker, and can move and act
            let unseen = self.cant_see_at(t, a).is_some();
            if has(t, "dodging") && !unseen && !["incapacitated", "paralyzed", "petrified", "stunned", "unconscious", "grappled", "restrained"].iter().any(|k| has(t, k)) {
                dis.push("target dodging".into());
            }
            if has(t, "prone") {
                if close {
                    adv.push("target prone".into());
                } else {
                    dis.push("target prone, at a distance".into());
                }
            }
            auto_crit = close && (has(t, "paralyzed") || has(t, "unconscious"));
        }
        let mut note = String::new();
        // Elusive: no attack roll has advantage against them
        let mut mode = mode;
        if is_attack && !own && (!adv.is_empty() || mode == RollMode::Advantage) && self.elusive(target) {
            adv.clear();
            if mode == RollMode::Advantage {
                mode = RollMode::Normal;
            }
            note.push_str(" (Elusive: no advantage)");
        }
        if !adv.is_empty() {
            note.push_str(&format!(" (advantage: {})", adv.join(", ")));
        }
        if !dis.is_empty() {
            note.push_str(&format!(" (disadvantage: {})", dis.join(", ")));
        }
        let up = !adv.is_empty() || mode == RollMode::Advantage;
        let down = !dis.is_empty() || mode == RollMode::Disadvantage;
        let mode = match (up, down) {
            (true, false) => RollMode::Advantage,
            (false, true) => RollMode::Disadvantage,
            _ => RollMode::Normal,
        };
        Ok((mode, note, auto_crit))
    }

    /// One attack roll against a combatant's armor class, damage included,
    /// with dice features add to the attack roll
    /// (`attack_dice`) and to its damage, each of its own type (`extra`).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn resolve_attack_with(&mut self, attacker: Option<&str>, reach: &Reach, what: &str, bonus: i32, attack_dice: &str, damage: &str, damage_type: &str, extra: &[crate::sheet::ExtraDamage], magical: bool, more: &Riders, target: &str, mode: RollMode, env: &Env, apply: bool) -> Result<(ActionResult, bool, bool), String> {
        // charmed: not against the charmer
        if let Some(a) = attacker {
            self.charm_allows(a, target)?;
            self.swallow_allows(a, target)?;
        }
        let r = self.resolve_attack_inner(attacker, reach, what, bonus, attack_dice, damage, damage_type, extra, magical, more, target, mode, env, apply)?;
        // an attack gives away where a hidden attacker is
        if let Some(a) = attacker {
            self.reveal(a);
        }
        Ok(r)
    }

    #[allow(clippy::too_many_arguments)]
    fn resolve_attack_inner(&mut self, attacker: Option<&str>, reach: &Reach, what: &str, bonus: i32, attack_dice: &str, damage: &str, damage_type: &str, extra: &[crate::sheet::ExtraDamage], magical: bool, more: &Riders, target: &str, mode: RollMode, env: &Env, apply: bool) -> Result<(ActionResult, bool, bool), String> {
        // a creature's spells: Bless on its attack roll, Enlarge on its damage
        let spelled = attacker.map(|a| self.attack_dice_of(a, reach.melee > 0)).unwrap_or_default();
        let attack_dice = &crate::spell_effects::join_dice(&[attack_dice.to_string(), spelled]);
        let mut extra = extra.to_vec();
        if let Some(c) = attacker.and_then(|a| self.campaign.encounter.find(a)).filter(|c| !matches!(c.kind, CombatantKind::Pc { .. })) {
            extra.extend(crate::spell_effects::creature_damage(c, &["damage.all", if reach.melee > 0 { "damage.melee" } else { "damage.ranged" }]));
        }
        // Help against the target, spent on this attack; and a sidekick's reaction
        let pair = attacker.and_then(|a| Some((self.campaign.encounter.find(a)?.clone(), self.campaign.encounter.find(target)?.clone())));
        let help = pair.as_ref().and_then(|(a, t)| self.help_against(a, t));
        let guard = pair.as_ref().and_then(|(a, t)| self.guard_against(a, t));
        let protector = pair.as_ref().and_then(|(a, t)| self.protector(a, t));
        let helped = help.as_ref().filter(|h| !h.1.dice.is_empty() && !h.1.on_damage).map(|h| h.1.dice.clone()).unwrap_or_default();
        let attack_dice = &crate::spell_effects::join_dice(&[attack_dice.clone(), helped]);
        if let Some((who, h)) = help.as_ref().filter(|h| !h.1.dice.is_empty() && h.1.on_damage) {
            extra.push(crate::sheet::ExtraDamage { dice: h.dice.clone(), damage_type: String::new(), source: format!("help from {who}"), on_20: false });
        }
        let (tname, ac) = self.target_name(target)?;
        // cover: +2 or +5 to its AC
        let cover = attacker.map(|a| self.cover_between(a, target)).unwrap_or_default();
        if cover == crate::tactics::Cover::Total {
            return Err(format!("{tname} has total cover"));
        }
        let ac = ac + cover.bonus();
        let mut cover_note = if cover.bonus() > 0 { format!(" ({tname} has {}: +{} AC)", cover.name(), cover.bonus()) } else { String::new() };
        // Multiattack Defense: +4 against the rest of its attacks this turn
        let defense = self.multiattack_defense(attacker, target);
        let ac = ac + defense;
        if defense > 0 {
            cover_note.push_str(&format!(" (Multiattack Defense: +{defense} AC)"));
        }
        let (mode, note, auto_crit) = match attacker {
            Some(a) => self.engage(a, target, reach, what, true, mode)?,
            None => (mode, String::new(), false),
        };
        if let Some((_, h)) = &help {
            self.help_used(target, h);
        }
        if let Some((by, _)) = guard.filter(|(_, who)| note.contains(&format!("{who} defends"))) {
            if let Some(c) = self.campaign.encounter.find_mut(&by) {
                c.reaction_used = true;
            }
        }
        if let Some((by, _)) = protector.filter(|(_, who)| note.contains(&format!("{who} protects"))) {
            self.spend_reaction(&by);
        }
        self.rng.about(format!("{what} against {tname}: attack roll"));
        let (d, dtext) = if more.sure_hit { (0, "Stroke of Luck".to_string()) } else { self.d20(mode) };
        // dice a feature adds to the roll (bless)
        let (plus, more_text) = if attack_dice.trim().is_empty() {
            (0, String::new())
        } else {
            let r = expr::roll(attack_dice, env, &mut self.rng).map_err(|e| format!("attack dice '{attack_dice}': {e}"))?;
            (r.int() as i32, format!(" + {attack_dice} ({})", r.int()))
        };
        // a bonus from flanking, when the book's rule gives one
        let flank = match attacker {
            Some(a) if reach.melee > 0 => self.flank_gives(a, target).1,
            _ => 0,
        };
        let bonus = bonus + flank;
        let total = d + bonus + plus;
        // Improved Critical: a natural 19 (or lower) is a critical hit too
        let crit_at = if (2..20).contains(&more.crit_range) { more.crit_range as i32 } else { 20 };
        let hit = more.sure_hit || d >= crit_at || (d != 1 && total >= ac);
        // a bonus kept for this: it turns the miss into a hit
        let rescued = !hit && d != 1 && more.rescue.0 > 0 && total + more.rescue.0 >= ac;
        let (total, hit) = if rescued { (total + more.rescue.0, true) } else { (total, hit) };
        if rescued {
            extra.retain(|x| x.source != more.rescue.1);
            cover_note.push_str(&format!(" (+{} {} on the roll)", more.rescue.0, more.rescue.1));
        }
        let crit = d >= crit_at || (hit && auto_crit);
        // Sneak Attack: advantage, or an ally beside the target, and no disadvantage
        let sneak = more.sneak.clone().filter(|_| hit && mode != RollMode::Disadvantage && (mode == RollMode::Advantage || attacker.is_some_and(|a| self.ally_beside(a, target))));
        let sneaked = sneak.is_some();
        let extra: Vec<crate::sheet::ExtraDamage> = extra.into_iter().chain(sneak).collect();
        let mut text = format!("{what} at {tname}: {dtext} {}{more_text} = {total}{note}{cover_note}{}", expr::fmt_bonus(bonus as i64), if flank > 0 { format!(" (flanking: +{flank})") } else { String::new() });
        let mut taken = 0;
        let mut dealt = 0;
        if hit {
            let max_extra = self.campaign.settings.crit_max_dice;
            let mut formula = if crit { crit_dice(damage, max_extra) } else { damage.to_string() };
            // Brutal Critical, Savage Attacks: more of the weapon's dice
            if let (true, Some(size)) = (crit && more.crit_extra > 0, weapon_die(damage)) {
                let n = more.crit_extra as i32;
                formula = if max_extra { format!("{formula} + {}", n * size) } else { format!("{formula} + {n}d{size}") };
            }
            self.rng.about(format!("{what} against {tname}: damage{}", if !crit { "" } else if max_extra { " (a critical hit: the extra dice at their highest)" } else { " (a critical hit: dice doubled)" }));
            let amount = if formula.trim().is_empty() { 0 } else { expr::roll(&formula, env, &mut self.rng).map_err(|e| format!("damage '{formula}': {e}"))?.int().max(0) as i32 };
            text.push_str(if crit { " · CRITICAL HIT" } else { " · hit" });
            // every kind of damage of the hit: how much, its type, where it is from
            let mut parts: Vec<(i32, String, String)> = Vec::new();
            if amount > 0 {
                parts.push((amount, damage_type.to_string(), String::new()));
            }
            // extra dice from features, each of its own type
            for x in extra.iter().filter(|x| !x.on_20 || d == 20) {
                let f = if crit { crit_dice(&x.dice, max_extra) } else { x.dice.clone() };
                let kind = if x.damage_type.is_empty() { damage_type } else { x.damage_type.as_str() };
                self.rng.about(if x.source.is_empty() { format!("{what} against {tname}: {} {kind}", x.dice) } else { format!("{what} against {tname}: {} ({})", x.dice, x.source) });
                let n = expr::roll(&f, env, &mut self.rng).map_err(|e| format!("damage '{f}': {e}"))?.int().max(0) as i32;
                if n > 0 {
                    parts.push((n, kind.to_string(), x.source.clone()));
                }
            }
            let (notes, after) = if apply && !parts.is_empty() {
                let kinds: Vec<(i32, String)> = parts.iter().map(|p| (p.0, p.1.clone())).collect();
                self.crit_now = crit;
                let (lost, notes, after) = self.deal_hit(target, &kinds, magical);
                self.crit_now = false;
                taken += lost;
                (notes, after)
            } else {
                (vec![String::new(); parts.len()], String::new())
            };
            for (i, ((n, kind, source), note)) in parts.iter().zip(&notes).enumerate() {
                let joint = if i == 0 && amount > 0 { "for" } else { "+" };
                let mut about: Vec<&str> = if source.is_empty() { vec![] } else { vec![source] };
                if !apply {
                    about.push("the DM applies it");
                }
                let about = if about.is_empty() { String::new() } else { format!(" ({})", about.join(", ")) };
                text.push_str(&format!(" {joint} {n} {kind}{about}{note}"));
                dealt += n;
            }
            text.push_str(&after);
        } else {
            text.push_str(if d == 1 { " · critical miss" } else { " · miss" });
        }
        // a character hit may lessen it with a reaction (Uncanny Dodge, Deflect Missiles)
        if hit && apply && taken > 0 {
            let by = attacker.and_then(|a| self.campaign.encounter.find(a)).map(|c| c.name.clone()).unwrap_or_default();
            let ranged = reach.melee == 0 && !what.contains("spell");
            self.note_hit(target, attacker, crate::passives::Hit { by, damage: taken, ranged, total, ac, ..Default::default() });
        }
        Ok((ActionResult { text, hit: Some(hit), total: total as i64, damage: dealt }, crit, sneaked))
    }

    /// Another creature on the attacker's side within 5 feet of the target,
    /// able to act (Sneak Attack).
    fn ally_beside(&self, attacker: &str, target: &str) -> bool {
        let e = &self.campaign.encounter;
        let (Some(a), Some(t)) = (e.find(attacker), e.find(target)) else { return false };
        let rule = self.campaign.settings.distance_rule;
        e.combatants.iter().filter(|c| c.id != a.id && c.id != t.id && crate::optional_rules::side(c) == crate::optional_rules::side(a) && !crate::optional_rules::out_of_it(c)).any(|c| crate::grid::combatant_distance_ft(c, t, &self.library.rules, rule).is_some_and(|d| d <= 5))
    }

    /// A formula rolled where everyone sees it.
    pub fn table_roll(&mut self, who: &str, formula: &str, label: &str, mode: RollMode) -> Result<ActionResult, String> {
        self.table_roll_d20(who, formula, label, mode).map(|(r, _)| r)
    }

    /// [`Self::table_roll`], with the d20 it kept (Lucky, Reliable Talent).
    pub(crate) fn table_roll_d20(&mut self, who: &str, formula: &str, label: &str, mode: RollMode) -> Result<(ActionResult, Option<u32>), String> {
        let f = match mode {
            RollMode::Normal => formula.to_string(),
            RollMode::Advantage => formula.replacen("1d20", "2d20kh1", 1),
            RollMode::Disadvantage => formula.replacen("1d20", "2d20kl1", 1),
        };
        self.rng.about(if label.is_empty() { f.clone() } else { label.to_string() });
        let r = expr::roll(&f, &Env::new(), &mut self.rng).map_err(|e| e.to_string())?;
        let dice: Vec<String> = r.rolls.iter().map(|d| d.to_string()).collect();
        let mut text = if label.is_empty() { format!("{f} = {}", r.int()) } else { format!("{label}: {f} = {}", r.int()) };
        if !dice.is_empty() {
            text.push_str(&format!("  [{}]", dice.join(", ")));
        }
        self.campaign.say(who, text.clone(), "roll");
        self.touch();
        let d20 = r.rolls.iter().find(|d| d.sides == 20).and_then(|d| d.kept.first().copied());
        Ok((ActionResult { text, hit: None, total: r.int(), damage: 0 }, d20))
    }

    /// A player character attacks with one of the attacks on its sheet.
    pub fn pc_attack(&mut self, character_id: &str, attack: usize, target: &str, mode: RollMode) -> Result<ActionResult, String> {
        self.pc_attack_with(character_id, attack, target, mode, AttackOpts::default())
    }

    /// [`Self::pc_attack`], with what the player picked: Sneak Attack,
    /// Divine Smite, Reckless Attack.
    pub fn pc_attack_with(&mut self, character_id: &str, attack: usize, target: &str, mode: RollMode, opts: AttackOpts) -> Result<ActionResult, String> {
        // an opportunity attack is made as the other was leaving
        if opts.opportunity > 0 {
            let o = self.campaign.encounter.opportunities.iter().find(|x| x.id == opts.opportunity).cloned().ok_or("that chance has passed")?;
            return self.as_it_left(&o, |w| w.pc_attack_now(character_id, attack, target, mode, opts));
        }
        self.pc_attack_now(character_id, attack, target, mode, opts)
    }

    fn pc_attack_now(&mut self, character_id: &str, attack: usize, target: &str, mode: RollMode, opts: AttackOpts) -> Result<ActionResult, String> {
        let sheet = self.sheet(character_id).ok_or("no such character")?;
        let a = sheet.attacks.get(attack).ok_or("no such attack")?.clone();
        if !self.campaign.encounter.find(target).map(|c| c.visible).unwrap_or(false) {
            return Err("you cannot see that target".into());
        }
        let apply = self.campaign.settings.players_apply_damage;
        let me = self.pc_combatant(character_id);
        let reach = if a.reach == Reach::default() { Reach::parse(&a.range) } else { a.reach };
        // Thirsting Blade: twice with the pact weapon
        let per_action = if a.pact { sheet.attacks_per_action.max(sheet.pact_attacks) } else { sheet.attacks_per_action }.max(1);
        if a.shots.is_some_and(|(left, _)| left == 0) {
            return Err(format!("{} is out of shots: reload it first", a.name));
        }
        if a.ammo == Some(0) {
            return Err(format!("{} has no {} left to shoot", a.name, crate::item_use::plural(&a.ammo_word, 2)));
        }
        if !a.no_hands.is_empty() {
            return Err(a.no_hands.clone());
        }
        let melee = reach.melee > 0;
        if let Some(m) = me.as_deref() {
            self.rage_fed(m);
        }
        self.metal_now = a.metal.clone();
        self.good_now = self.campaign.character(character_id).is_some_and(|c| c.alignment.to_lowercase().contains("good"));
        // they turn to what they strike at
        if let Some(m) = me.as_deref() {
            self.face_toward(m, target);
        }
        self.spell_now = false;
        // thrown at range it is a ranged attack: no rage damage
        let a = if a.strength_damage != 0 && !melee { crate::sheet::AttackLine { damage: format!("{} - {}", a.damage, a.strength_damage), ..a } } else { a };
        let mut mode = mode;
        // armor without proficiency, a heavy weapon in small hands, too much to carry
        if !a.disadvantage.is_empty() {
            mode = crate::odds::combine(&[mode, RollMode::Disadvantage]);
        }
        // an opportunity attack: a melee attack on the one leaving, with their reaction
        if opts.opportunity > 0 {
            let o = self.campaign.encounter.opportunities.iter().find(|x| x.id == opts.opportunity).cloned().ok_or("that chance has passed")?;
            if me.as_deref() != Some(o.by.as_str()) || o.against != target {
                return Err("that chance isn't yours".into());
            }
            if !melee {
                return Err("an opportunity attack is a melee attack".into());
            }
        }
        // a loading weapon: one shot with each action, however many attacks it has
        let loading = a.properties.iter().any(|p| p.eq_ignore_ascii_case("loading")) && !opts.again && !opts.sure_hit;
        if loading && me.as_deref().and_then(|m| self.campaign.encounter.find(m)).is_some_and(|c| self.campaign.encounter.active && c.fired.contains(&a.name)) {
            return Err(format!("{} takes time to load: one shot with each action", a.name));
        }
        // a lance: disadvantage against a target within 5 feet
        if a.item == "lance" {
            let near = me.as_deref().and_then(|m| Some((self.campaign.encounter.find(m)?, self.campaign.encounter.find(target)?))).and_then(|(x, y)| crate::grid::combatant_distance_ft(x, y, &self.library.rules, self.campaign.settings.distance_rule)).is_some_and(|d| d <= 5);
            if near {
                mode = crate::odds::combine(&[mode, RollMode::Disadvantage]);
            }
        }
        if opts.knock_out && !melee {
            return Err("only a melee attack can knock a creature out".into());
        }
        // an attack a feature gives: Frenzy, Retaliation, Horde Breaker, Volley...
        let how = opts.how;
        if how != AttackHow::Normal {
            self.feature_attack_check(&sheet, me.as_deref(), &a, target, melee, how)?;
        }
        if opts.quiver && !crate::passives::has(&sheet, "Quivering Palm") {
            return Err(format!("{} doesn't have Quivering Palm", sheet.name));
        }
        if opts.hurl && !crate::passives::has(&sheet, "Hurl Through Hell") {
            return Err(format!("{} doesn't have Hurl Through Hell", sheet.name));
        }
        // a warded attacker (Sanctuary, Tranquility) gives the ward up
        if let Some(m) = me.as_deref() {
            self.ward_ends(m);
        }
        let mut extra = a.extra_damage.clone();
        let strikes = self.strikes_on(me.as_deref(), &a, target, melee, &opts)?;
        extra.extend(Self::strike_dice(&strikes));
        // Reckless Attack: picked for the turn, it lasts until their next one
        if let (true, true, Some(me)) = (opts.reckless, sheet.reckless, me.as_deref()) {
            self.add_condition(me, "reckless");
        }
        let reckless = me.as_deref().and_then(|m| self.campaign.encounter.find(m)).is_some_and(|c| c.conditions.iter().any(|x| x == "reckless"));
        if reckless && a.strength && melee {
            mode = crate::odds::combine(&[mode, RollMode::Advantage]);
        }
        // Divine Smite: the slot is spent only on a hit
        let smite = opts.smite.min(9);
        if smite > 0 {
            if !sheet.smite {
                return Err(format!("{} can't smite", sheet.name));
            }
            if !melee {
                return Err("Divine Smite is for melee weapon attacks".into());
            }
            if !self.slot_free(character_id, &sheet, smite) {
                return Err(format!("no level {smite} spell slot left to smite with"));
            }
            let fiend = self.campaign.encounter.find(target).and_then(|c| match &c.kind {
                CombatantKind::Creature { template } => self.library.creatures.get(template).map(|cr| cr.kind.to_lowercase()),
                _ => None,
            });
            let more = u32::from(fiend.is_some_and(|k| k.contains("undead") || k.contains("fiend")));
            extra.push(crate::sheet::ExtraDamage { dice: format!("{}d8", (1 + smite).min(5) + more), damage_type: "radiant".into(), source: format!("Divine Smite, level {smite} slot"), on_20: false });
        }
        // Hunter's Mark: the caster's hits on its target
        if let Some(m) = me.as_deref() {
            extra.extend(self.marks_on(target, m));
        }
        // Divine Strike, Colossus Slayer: once a turn, on a hit
        let mut once = if opts.strike { self.once_a_turn(character_id, &sheet, me.as_deref(), target, &a.damage_type) } else { Vec::new() };
        // homebrew features set off by a hit (`when = "on_hit"`), held back with the same choice
        if opts.strike {
            once.extend(self.hit_extras(character_id, &sheet, reach.melee > 0));
        }
        extra.extend(once.iter().cloned());
        let flurry = me.as_deref().and_then(|m| self.campaign.encounter.find(m)).is_some_and(|c| c.flurry_left > 0) && a.name.eq_ignore_ascii_case("Unarmed Strike") && opts.opportunity == 0 && !opts.sure_hit && !opts.again;
        // what it costs this turn: the Attack action for the first of its
        // attacks, a bonus action for the off hand
        let mut pay = None;
        if let (Some(m), true) = (me.as_deref().filter(|m| self.counts_actions(m)), how != AttackHow::Normal && !opts.sure_hit && !opts.again) {
            let first = self.campaign.encounter.find(m).is_some_and(|c| c.sweep.is_empty());
            let cost = match how {
                AttackHow::Frenzy => Some(crate::turn_budget::Cost::Bonus),
                AttackHow::Volley | AttackHow::Whirlwind if first => Some(crate::turn_budget::Cost::Action),
                _ => None,
            };
            if let Some(cost) = cost {
                self.budget_check(m, cost)?;
                pay = Some(cost);
            }
        }
        if let (Some(m), true) = (me.as_deref().filter(|m| self.counts_actions(m)), how == AttackHow::Normal && opts.opportunity == 0 && !opts.sure_hit && !opts.again && !flurry) {
            let made = self.campaign.encounter.find(m).map_or(0, |c| c.attacks_made);
            if a.offhand {
                if made == 0 {
                    return Err("an off-hand attack follows the Attack action: attack with your main hand first".into());
                }
                self.budget_check(m, crate::turn_budget::Cost::Bonus)?;
                pay = Some(crate::turn_budget::Cost::Bonus);
            } else if made == 0 {
                self.budget_check(m, crate::turn_budget::Cost::Action)?;
                pay = Some(crate::turn_budget::Cost::Action);
            } else if made >= per_action {
                let n = per_action;
                return Err(format!("no attacks left this turn: the Attack action gives you {n}{}", if sheet.pact_attacks > n { " (one more with your pact weapon)" } else { "" }));
            } else if a.item == "net" {
                return Err("a net is the only attack of its action: you have already attacked".into());
            }
        }
        let up = self.up_now(&[target.to_string()]);
        // Sneak Attack: once a turn, with a finesse or ranged weapon
        let used = me.as_deref().and_then(|m| self.campaign.encounter.find(m)).is_some_and(|c| c.sneak_used);
        let sneak = (opts.sneak && sheet.sneak_dice > 0 && a.sneak && !used).then(|| crate::sheet::ExtraDamage { dice: format!("{}d6", sheet.sneak_dice), damage_type: String::new(), source: "Sneak Attack".into(), on_20: false });
        // Foe Slayer: on the attack roll when that turns a miss into a hit, on the damage otherwise
        let rescue = once.iter().find(|x| crate::passives::like(&sheet, &x.source) == "Foe Slayer").map(|x| (x.dice.parse::<i32>().unwrap_or(0), x.source.clone())).unwrap_or_default();
        let riders = Riders { crit_range: a.crit_range, crit_extra: a.crit_extra, sneak, sure_hit: opts.sure_hit, rescue };
        // Bardic Inspiration: their die on the roll, then it's gone
        let inspired = if opts.inspire && !opts.sure_hit { self.campaign.character(character_id).and_then(|c| c.inspired.clone()) } else { None };
        let attack_dice = match &inspired {
            Some(i) if a.attack_dice.trim().is_empty() => format!("1{}", i.die),
            Some(i) => crate::spell_effects::join_dice(&[a.attack_dice.clone(), format!("1{}", i.die)]),
            None => a.attack_dice.clone(),
        };
        let (mut r, crit, sneaked) = self.resolve_attack_with(me.as_deref(), &reach, &a.name, a.bonus, &attack_dice, &a.damage, &a.damage_type, &extra, a.magical, &riders, target, mode, &Env::new(), apply)?;
        // one arrow (bolt, bullet, needle) fewer; a roll again (Lucky) shoots no other
        if a.ammo.is_some() && !opts.again {
            self.spend_ammo(character_id, &a.ammo_word);
        }
        if !strikes.is_empty() {
            let more = self.strikes_land(character_id, &sheet, me.clone(), &a, &strikes, target, r.hit == Some(true), crit)?;
            r.text.push_str(&more);
        }
        if smite > 0 && r.hit == Some(true) {
            self.spend_slot(character_id, &sheet, smite);
        }
        if r.hit == Some(true) {
            if let Some(c) = me.as_deref().and_then(|m| self.campaign.encounter.find_mut(m)) {
                c.struck.extend(once.iter().map(|x| x.source.clone()));
            }
            let more = self.after_hit(character_id, &sheet, target, reach.melee > 0, &once);
            r.text.push_str(&more);
            // a net: a Large or smaller creature is restrained until freed
            if a.item == "net" {
                let size = self.campaign.encounter.find(target).map(|c| c.size.clone()).unwrap_or_default();
                if crate::grapple::size_rank(&size) <= crate::grapple::size_rank("Large") {
                    // a DC 10 Strength check, as an action, gets out of it
                    let hold = SpellOn { spell: "net".into(), name: "Net".into(), by: me.clone().unwrap_or_default(), by_pc: character_id.into(), by_name: sheet.name.clone(), conditions: vec!["restrained".into()], free_by: "check:str".into(), free_dc: 10, plain: true, ..Default::default() };
                    self.put_effect(target, hold);
                    r.text.push_str(" · restrained by the net (a DC 10 Strength check as an action frees it; so does 5 slashing damage to the net, AC 10)");
                } else {
                    r.text.push_str(" · too big for a net");
                }
            }
            // Quivering Palm, Hurl Through Hell
            let more = self.hit_riders_more(character_id, &sheet, me.as_deref(), &a, target, &opts);
            r.text.push_str(&more);
            // Open Hand Technique: on a Flurry of Blows hit
            if flurry && opts.open_hand != OpenHand::No && crate::passives::has(&sheet, "Open Hand Technique") {
                let line = self.open_hand(character_id, &sheet, target, opts.open_hand);
                r.text.push_str(&line);
            }
        }
        let down = self.went_down(&up);
        if loading {
            if let Some(c) = me.as_deref().and_then(|m| self.campaign.encounter.find_mut(m)) {
                c.fired.push(a.name.clone());
            }
        }
        // knocked out, not killed
        if opts.knock_out && down.iter().any(|d| d == target) {
            let name = self.who_is(target);
            if let Some(c) = self.campaign.encounter.find_mut(target) {
                c.set_dead(false);
                for k in ["unconscious", "stable"] {
                    if !c.conditions.iter().any(|x| x == k) {
                        c.conditions.push(k.into());
                    }
                }
            }
            r.text.push_str(&format!(" · {name} is knocked out, not killed: unconscious and stable"));
        }
        let blessed = self.dark_ones_blessing(character_id, &down);
        r.text.push_str(&blessed);
        let dropped = self.drop_triggers(character_id, &down);
        r.text.push_str(&dropped);
        // Lucky: a 1 on the d20 may be rolled again
        let one = r.hit == Some(false) && r.text.contains("critical miss") && !opts.again && self.lucky_on(character_id);
        if let (Some(i), Some(c)) = (&inspired, self.campaign.character_mut(character_id)) {
            c.inspired = None;
            r.text.push_str(&format!(" (with {}'s Bardic Inspiration)", i.from));
        }
        // Stunning Strike: 1 ki on a melee weapon hit, a Constitution save
        if opts.stun && melee && r.hit == Some(true) && crate::passives::has(&sheet, "Stunning Strike") {
            if self.uses_left(character_id, "Ki") == 0 {
                r.text.push_str(" · no ki left for Stunning Strike");
            } else {
                self.spend_use(character_id, "Ki", 1);
                let dc = 8 + sheet.proficiency_bonus + sheet.abilities.modifier("wis");
                let hold = SpellOn { spell: "stunning_strike".into(), name: "Stunning Strike".into(), by: me.clone().unwrap_or_default(), by_pc: character_id.into(), by_name: sheet.name.clone(), rounds_left: Some(1), until_turn_end: true, conditions: vec!["stunned".into()], ..Default::default() };
                let (_, line) = self.feature_save(target, "con", dc, "Stunning Strike", Some(hold));
                r.text.push_str(&format!(" · Stunning Strike (1 ki): {line}"));
            }
        }
        if opts.opportunity > 0 {
            if let Some(m) = me.as_deref() {
                self.spend_reaction(m);
            }
            r.text = format!("opportunity attack · {}", r.text);
        }
        if let Some(c) = me.as_deref().and_then(|m| self.campaign.encounter.find_mut(m)) {
            c.sneak_used |= sneaked;
            // a missed attack Stroke of Luck may turn into a hit
            c.missed = if r.hit == Some(false) { Some((attack, target.to_string())) } else { None };
            c.rolled_one = one;
            if flurry {
                c.flurry_left -= 1;
                r.text.push_str(&format!(" (Flurry of Blows {} of 2)", 2 - c.flurry_left));
            } else if how == AttackHow::Normal && !a.offhand && opts.opportunity == 0 && !opts.sure_hit && !opts.again {
                c.attacks_made += 1;
                // a net is the only attack of its action
                if a.item == "net" {
                    c.attacks_made = c.attacks_made.max(sheet.attacks_per_action.max(1));
                }
                if per_action > 1 {
                    r.text.push_str(&format!(" (attack {} of {})", c.attacks_made, per_action));
                }
            }
        }
        if let (Some(m), false) = (me.as_deref(), opts.sure_hit || opts.again || opts.opportunity > 0) {
            let more = self.feature_attack_made(&sheet, m, target, how);
            r.text.push_str(&more);
        }
        if let (Some(m), Some(cost)) = (me.as_deref(), pay) {
            r.text.push_str(self.budget_spend(m, cost));
        }
        if let Some((left, max)) = a.shots {
            self.use_shots(character_id, &a.name, 1);
            r.text.push_str(&format!(" ({} of {max} shots left)", left - 1));
        }
        self.campaign.say(&sheet.name, r.text.clone(), "attack");
        self.touch();
        Ok(r)
    }

    /// A spell slot of this level the character still has (or a pact slot).
    pub(crate) fn slot_free(&self, character_id: &str, sheet: &Sheet, level: u32) -> bool {
        let Some(ch) = self.campaign.character(character_id) else { return false };
        let i = level as usize - 1;
        ch.spells.slots_used.get(i).copied().unwrap_or(0) < sheet.spell_slots.get(i).copied().unwrap_or(0) || sheet.pact_slots.is_some_and(|(n, l)| l == level && ch.spells.pact_slots_used < n)
    }

    pub(crate) fn spend_slot(&mut self, character_id: &str, sheet: &Sheet, level: u32) {
        let i = level as usize - 1;
        let have = sheet.spell_slots.get(i).copied().unwrap_or(0);
        if let Some(c) = self.campaign.character_mut(character_id) {
            if c.spells.slots_used.get(i).copied().unwrap_or(0) < have {
                c.spells.slots_used.resize(9, 0);
                c.spells.slots_used[i] += 1;
            } else {
                c.spells.pact_slots_used += 1;
            }
        }
    }

    fn use_shots(&mut self, character_id: &str, attack: &str, n: u32) {
        if let Some(ch) = self.campaign.character_mut(character_id) {
            *ch.shots_used.entry(attack.to_string()).or_default() += n;
        }
    }

    /// Reload a weapon with the reload property (an action or a bonus action).
    pub fn pc_reload(&mut self, character_id: &str, attack: usize) -> Result<ActionResult, String> {
        let sheet = self.sheet(character_id).ok_or("no such character")?;
        let a = sheet.attacks.get(attack).ok_or("no such attack")?.clone();
        let (_, max) = a.shots.ok_or_else(|| format!("{} doesn't need reloading", a.name))?;
        if let Some(ch) = self.campaign.character_mut(character_id) {
            ch.shots_used.remove(&a.name);
        }
        let text = format!("{} reloads {} ({max} shots)", sheet.name, a.name);
        self.campaign.say(&sheet.name, text.clone(), "attack");
        self.touch();
        Ok(ActionResult { text, ..Default::default() })
    }

    /// Throw or light an explosive the character carries (by item id): it
    /// is used up, its damage rolled once; each creature in the area makes
    /// its save (the DM applies it).
    pub fn pc_explode(&mut self, character_id: &str, item: &str) -> Result<ActionResult, String> {
        let sheet = self.sheet(character_id).ok_or("no such character")?;
        let e = sheet.explosives.iter().find(|e| e.item == item && !e.hidden).cloned().ok_or("you don't carry that")?;
        let x = &e.explosive;
        let mut dmg = 0;
        let mut total = 0;
        if !x.damage.trim().is_empty() {
            let r = self.roll(&x.damage).map_err(|err| err.to_string())?;
            dmg = r.int().max(0) as i32;
            total = r.int();
        }
        // one fewer
        if let Some(ch) = self.campaign.character_mut(character_id) {
            if let Some(at) = ch.inventory.iter().position(|i| i.item == item && !i.custom && i.qty > 0) {
                ch.inventory[at].qty -= 1;
                if ch.inventory[at].qty == 0 {
                    ch.inventory.remove(at);
                }
            }
        }
        let how = if x.range > 0 { format!("throws {} (up to {} feet)", e.name, x.range) } else { format!("sets off {}", e.name) };
        let mut text = format!("{} {how}", sheet.name);
        if x.radius > 0 {
            text.push_str(&format!(": each creature within {} feet of it", x.radius));
            if !x.save.is_empty() && dmg > 0 {
                text.push_str(&format!(" makes a DC {} {} saving throw, taking {dmg} {} damage on a failure{}", x.dc, x.save.to_uppercase(), x.damage_type, if x.save_half { ", half on a success" } else { "" }));
            } else if dmg > 0 {
                text.push_str(&format!(" takes {dmg} {} damage", x.damage_type));
            }
        }
        if !x.note.is_empty() {
            text.push_str(&format!(". {}", x.note));
        }
        self.campaign.say(&sheet.name, text.clone(), "attack");
        self.touch();
        Ok(ActionResult { text, damage: dmg, total, ..Default::default() })
    }

    /// Burst fire: spray an area instead of one attack. The damage is rolled
    /// once; each creature in the area makes its save (the DM applies it).
    pub fn pc_burst(&mut self, character_id: &str, attack: usize) -> Result<ActionResult, String> {
        let sheet = self.sheet(character_id).ok_or("no such character")?;
        let a = sheet.attacks.get(attack).ok_or("no such attack")?.clone();
        let b = a.burst_fire.clone().ok_or_else(|| format!("{} has no burst fire", a.name))?;
        if let Some((left, _)) = a.shots {
            if left < b.shots {
                return Err(format!("burst fire needs {} shots; {} has {left}: reload it first", b.shots, a.name));
            }
        }
        let r = self.roll(&a.damage).map_err(|e| e.to_string())?;
        let dmg = r.int().max(0) as i32;
        self.use_shots(character_id, &a.name, b.shots);
        let save = b.save.to_uppercase();
        let mut text = format!("{} sprays a {}-foot cube with {}: each creature in it makes a DC {} {save} saving throw or takes {dmg} {} damage", sheet.name, b.cube, a.name, b.dc, a.damage_type);
        if let Some((left, max)) = a.shots {
            text.push_str(&format!(" ({} of {max} shots left)", left - b.shots));
        }
        self.campaign.say(&sheet.name, text.clone(), "attack");
        self.touch();
        Ok(ActionResult { text, damage: dmg, total: r.int(), ..Default::default() })
    }

    /// A creature in the encounter uses one of its attack actions.
    pub fn creature_attack(&mut self, attacker: &str, action: usize, target: &str, mode: RollMode) -> Result<ActionResult, String> {
        let c = self.campaign.encounter.find(attacker).ok_or("no such combatant")?.clone();
        let CombatantKind::Creature { template } = &c.kind else { return Err("only creatures have stat-block attacks".into()) };
        let cr = self.library.creatures.get(template).ok_or("creature not in the library")?;
        let act = cr.actions.get(action).ok_or("no such action")?.clone();
        self.form_bars(attacker, &act.name)?;
        if self.action_left(attacker, &act.name) == Some(0) {
            return Err(format!("{} is used up for now", crate::creature_actions::plain(&act.name)));
        }
        let atk = act.attack.clone().ok_or("that action is not an attack")?;
        let good = cr.alignment.to_lowercase().contains("good");
        // Sanctuary, Tranquility, Nature's Sanctuary: a save, or the attack is lost
        if let Some(line) = self.ward_stops(attacker, target) {
            let who = if c.visible { c.name.clone() } else { "Something unseen".to_string() };
            let text = format!("{} at {}: {line}", act.name, self.who_is(target));
            self.campaign.say(&who, text.clone(), "attack");
            self.touch();
            return Ok(ActionResult { text, hit: Some(false), ..Default::default() });
        }
        self.metal_now.clear();
        self.spell_now = false;
        self.good_now = good;
        // Magic Weapons: its weapon attacks are magical; Charge: more on a hit after a run
        let magical = (self.creature_trait(attacker, "Magic Weapons").is_some() || self.creature_trait(attacker, "Angelic Weapons").is_some()) && !self.no_magic(attacker) && !self.no_magic(target);
        let charge = self.charge_for(attacker, &act.name).filter(|(n, _)| !c.struck.contains(n));
        // "plus 2d6 fire" of the attack itself; more of its own type is the same damage
        let mut damage = atk.damage.clone();
        // a swarm at half its hit points or fewer deals the lesser damage its words give
        if c.hp * 2 <= c.hp_max {
            if let Some(less) = swarm_damage(&act.description) {
                damage = less;
            }
        }
        let mut extra: Vec<crate::sheet::ExtraDamage> = Vec::new();
        for (dice, kind) in atk.extra_dice() {
            if kind.eq_ignore_ascii_case(atk.damage_type.trim()) && !damage.trim().is_empty() {
                damage = format!("{damage} + {dice}");
            } else {
                extra.push(crate::sheet::ExtraDamage { dice, damage_type: kind, source: String::new(), on_20: false });
            }
        }
        extra.extend(charge.iter().filter(|(_, ch)| !ch.damage.is_empty()).map(|(n, ch)| crate::sheet::ExtraDamage { dice: ch.damage.clone(), damage_type: if ch.damage_type.is_empty() { atk.damage_type.clone() } else { ch.damage_type.clone() }, source: n.clone(), on_20: false }));
        // a sidekick: more on the one it helped against, critical hits on less than a 20
        let strike = self.sidekick_strikes(&c, target);
        extra.extend(strike.iter().map(|p| crate::sheet::ExtraDamage { dice: p.dice.clone(), damage_type: atk.damage_type.clone(), source: p.name.clone(), on_20: false }));
        let riders = Riders { crit_range: self.power_at(attacker, "critical").map_or(0, |p| p.amount.max(0) as u32), ..Default::default() };
        let up_before = self.campaign.encounter.find(target).is_some_and(|t| t.hp > 0);
        let (mut r, _, _) = self.resolve_attack_with(Some(attacker), &Reach::parse(&atk.reach), &act.name, atk.to_hit, "", &damage, &atk.damage_type, &extra, magical, &riders, target, mode, &Env::new(), self.run_by(attacker).is_none() || self.campaign.settings.players_apply_damage)?;
        if self.sidekick_id(attacker).is_some() {
            if r.hit == Some(true) && strike.is_some() {
                self.sidekick_struck(attacker);
            }
            let mine = self.campaign.encounter.active && self.campaign.encounter.current().is_some_and(|x| x.id == attacker);
            if let Some(cm) = self.campaign.encounter.find_mut(attacker).filter(|_| mine) {
                cm.attacks_made += 1;
                let (n, most) = (cm.attacks_made, 1 + self.power_at(attacker, "extra_attack").map_or(0, |p| p.amount));
                if most > 1 {
                    r.text.push_str(&format!(" (attack {n} of {most})"));
                }
            }
        }
        if let Some(hit) = r.hit {
            self.note_attack_on(attacker, action, target, hit, Reach::parse(&atk.reach).melee > 0);
        }
        // its homebrew traits set off by the hit, or by dropping the target
        if r.hit == Some(true) {
            let more = self.creature_fires(attacker, "on_hit", Some(Reach::parse(&atk.reach).melee > 0), &[target.to_string()]);
            r.text.push_str(&more);
            let more = self.hit_stops_healing(attacker, target, &act.name, &act.description);
            r.text.push_str(&more);
            // a save against its poison, a grapple, a life drain
            let more = self.hit_rider(attacker, action, &act, target, &r, mode);
            r.text.push_str(&more);
        }
        if up_before && self.campaign.encounter.find(target).is_some_and(|t| t.hp <= 0) {
            let more = self.creature_fires(attacker, "drop_foe", None, &[target.to_string()]);
            r.text.push_str(&more);
        }
        if let (Some((name, ch)), Some(true)) = (&charge, r.hit) {
            if let Some(cm) = self.campaign.encounter.find_mut(attacker) {
                cm.struck.push(name.clone());
            }
            r.text.push_str(&format!(" · {name}"));
            if ch.dc > 0 && !ch.save.is_empty() {
                let (_, line) = self.feature_save_with(target, &ch.save, ch.dc, name, None, &ch.condition);
                r.text.push_str(&format!(" · {line}"));
            }
        }
        if crate::creature_actions::limit_of(&act.name) != crate::creature_actions::Limit::None {
            self.spend(attacker, &act.name, 1);
        }
        let who = if c.visible { c.name.clone() } else { "Something unseen".to_string() };
        self.campaign.say(&who, r.text.clone(), "attack");
        self.touch();
        Ok(r)
    }

    /// A player character casts a spell. `slot` is the slot level spent
    /// (0 for a cantrip, or for a ritual cast without a slot).
    pub fn pc_cast(&mut self, character_id: &str, spell_id: &str, slot: u32, targets: &[String], mode: RollMode) -> Result<ActionResult, String> {
        self.pc_cast_at(character_id, spell_id, slot, targets, None, mode)
    }

    /// The same for a spell with an area put on the map: `targets` are the
    /// creatures in it that are affected.
    pub fn pc_cast_at(&mut self, character_id: &str, spell_id: &str, slot: u32, targets: &[String], aim: Option<&Aim>, mode: RollMode) -> Result<ActionResult, String> {
        self.pc_cast_with(character_id, spell_id, slot, targets, aim, mode, &crate::class_options::CastOpts::default())
    }

    /// The same with Metamagic (see [`crate::class_options::CastOpts`]). A
    /// spell an invocation casts at will is cast with `slot` 0.
    #[allow(clippy::too_many_arguments)]
    pub fn pc_cast_with(&mut self, character_id: &str, spell_id: &str, slot: u32, targets: &[String], aim: Option<&Aim>, mode: RollMode, opts: &crate::class_options::CastOpts) -> Result<ActionResult, String> {
        // a feature that acts like a spell
        if let Some(feature) = crate::feature_effects::feature_of(spell_id) {
            return self.use_feature_effect(character_id, feature, targets, aim, mode);
        }
        let sheet = self.sheet(character_id).ok_or("no such character")?;
        let ch = self.campaign.character(character_id).ok_or("no such character")?.clone();
        let spell = self.library.spells.get(spell_id).filter(|s| !s.hidden).ok_or("no such spell")?.clone();
        // Counterspell, cast at the spell that is waiting
        if spell.id == crate::counter::COUNTERSPELL && self.counter_offer(character_id).is_some() {
            return self.pc_counterspell(character_id, slot);
        }
        if self.is_raging(character_id) {
            return Err("you can't cast spells while raging".into());
        }
        // a shape spell still held: a new form, for an action
        if let Some(done) = self.change_form(character_id, &spell, targets, opts.call.as_ref()) {
            return done.map(|text| ActionResult { text, ..Default::default() });
        }
        // an invocation's spell at will: no slot, whatever else they know
        if slot == 0 && spell.level > 0 && sheet.at_will.contains(&spell.id) {
            let block = casting_block(&self.library, &sheet, &spell).or_else(|| sheet.spellcasting.first().cloned());
            let (dc, attack, ability_mod) = block.map(|b| (b.save_dc, b.attack_bonus, b.ability_mod)).unwrap_or((8 + sheet.proficiency_bonus, sheet.proficiency_bonus, 0));
            let by = ItemPay { dc, attack, ability_mod, free: true, opts: opts.clone(), ..Default::default() };
            // Chains of Carceri: a celestial, fiend or elemental, each one once until a long rest
            let chains = spell.id == "hold_monster" && crate::passives::has(&sheet, "Chains of Carceri");
            if chains {
                for t in targets {
                    let kind = self.kind_of(t).to_lowercase();
                    if !["celestial", "fiend", "elemental"].iter().any(|k| kind.contains(k)) {
                        return Err(format!("Chains of Carceri holds only a celestial, a fiend or an elemental: {} is none of them", self.who_is(t)));
                    }
                    if ch.uses.get(&format!("Chains of Carceri: {t}")).copied().unwrap_or(0) > 0 {
                        return Err(format!("Chains of Carceri has been used on {}: not again until you finish a long rest", self.who_is(t)));
                    }
                }
            }
            let r = self.cast_spell(character_id, &sheet, &ch, &spell, slot, targets, aim, mode, &by)?;
            if chains {
                if let Some(c) = self.campaign.character_mut(character_id) {
                    for t in targets {
                        c.uses.insert(format!("Chains of Carceri: {t}"), 1);
                    }
                }
            }
            return Ok(r);
        }
        // a Mystic Arcanum: once between long rests, with no slot
        if sheet.arcanum.contains(&spell.id) && (slot == 0 || slot == spell.level) && !(spell.ritual && slot == 0 && sheet.spell_slots.get(spell.level as usize - 1).copied().unwrap_or(0) > 0) {
            let key = arcanum_key(&spell.id);
            if ch.uses.get(&key).copied().unwrap_or(0) > 0 {
                return Err(format!("{} is cast: your arcanum comes back after a long rest", spell.name));
            }
            let block = casting_block(&self.library, &sheet, &spell).or_else(|| sheet.spellcasting.first().cloned());
            let (dc, attack, ability_mod) = block.map(|b| (b.save_dc, b.attack_bonus, b.ability_mod)).unwrap_or((8 + sheet.proficiency_bonus, sheet.proficiency_bonus, 0));
            let by = ItemPay { dc, attack, ability_mod, free: true, opts: opts.clone(), ..Default::default() };
            let mut r = self.cast_spell(character_id, &sheet, &ch, &spell, spell.level, targets, aim, mode, &by)?;
            if let Some(c) = self.campaign.character_mut(character_id) {
                c.uses.insert(key, 1);
            }
            r.text.push_str(" (Mystic Arcanum: no slot)");
            return Ok(r);
        }
        // a feature's spell: one of its uses pays, not a slot
        if !opts.feature.is_empty() {
            let by = crate::class_options::granted_casts(&sheet, &spell).into_iter().find(|g| g.feature == opts.feature).ok_or_else(|| format!("{} doesn't cast {} that way", opts.feature, spell.name))?;
            if self.uses_left(character_id, &by.feature) == 0 {
                return Err(format!("no {} left until you rest", by.feature));
            }
            let own = sheet.granted_casting.iter().find(|g| g.source == by.feature).map(|g| (g.save_dc, g.attack_bonus, g.ability_mod));
            let (dc, attack, ability_mod) = own.or_else(|| casting_block(&self.library, &sheet, &spell).map(|b| (b.save_dc, b.attack_bonus, b.ability_mod))).unwrap_or((8 + sheet.proficiency_bonus, sheet.proficiency_bonus, 0));
            // an invocation's spell: one of their warlock slots as well, at its level
            let pact = by.pact_slot;
            let slot = if pact {
                let (n, level) = sheet.pact_slots.ok_or("that takes a warlock spell slot")?;
                if ch.spells.pact_slots_used >= n {
                    return Err("no warlock spell slot left".into());
                }
                level.max(spell.level)
            } else {
                by.level
            };
            let by = ItemPay { dc, attack, ability_mod, granted: Some(by), opts: opts.clone(), ..Default::default() };
            let mut r = self.cast_spell(character_id, &sheet, &ch, &spell, slot, targets, aim, mode, &by)?;
            if pact {
                if let Some(c) = self.campaign.character_mut(character_id) {
                    c.spells.pact_slots_used += 1;
                }
                r.text.push_str(&format!(" (a level {slot} warlock slot)"));
                self.touch();
            }
            return Ok(r);
        }
        let block = casting_block(&self.library, &sheet, &spell).ok_or("this character does not cast spells")?;
        let granted = sheet.spells_granted.contains(&spell.id);
        let known = ch.spells.known.contains(&spell.id) || granted;
        if spell.level == 0 {
            if !known {
                return Err(format!("{} does not know {}", ch.name, spell.name));
            }
        } else {
            if !spells_available(&self.library, &ch, &sheet).contains(&spell.id) {
                return Err(format!("{} does not know {}", ch.name, spell.name));
            }
            // a ritual without a slot: only a class that casts rituals, and
            // only a spellbook lets one be cast unprepared
            let casting = self.library.classes.get(&block.class).and_then(|c| c.spellcasting.clone());
            let as_ritual = spell.ritual && slot == 0;
            if as_ritual && !casting.as_ref().is_some_and(|s| s.ritual_casting) && !crate::passives::has(&sheet, "Ritual Caster") && !crate::passives::has(&sheet, "Book of Ancient Secrets") {
                return Err(format!("a {} can't cast spells as rituals: pick a spell slot", block.class_name.to_lowercase()));
            }
            let from_book = as_ritual && casting.as_ref().is_some_and(|s| s.spellbook_start > 0);
            if block.prepared_max.is_some() && !granted && !ch.spells.prepared.contains(&spell.id) && !from_book {
                return Err(format!("{} is not prepared", spell.name));
            }
        }
        let by = ItemPay { item: String::new(), dc: block.save_dc, attack: block.attack_bonus, ability_mod: block.ability_mod, opts: opts.clone(), ..Default::default() };
        self.cast_spell(character_id, &sheet, &ch, &spell, slot, targets, aim, mode, &by)
    }

    /// Cast a spell the checks have let through: from a slot (or as a
    /// cantrip or ritual) when `by.item` is empty, else from that item,
    /// whose charges the caller spends.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn cast_spell(&mut self, character_id: &str, sheet: &crate::sheet::Sheet, ch: &Character, spell: &Spell, slot: u32, targets: &[String], aim: Option<&Aim>, mode: RollMode, by_item: &ItemPay) -> Result<ActionResult, String> {
        let asked = spell.clone();
        let (mut sheet, ch, mut spell) = (sheet.clone(), ch.clone(), spell.clone());
        let from_item = !by_item.item.is_empty();
        let opts = &by_item.opts;
        let meta = |k: &str| opts.metamagic.iter().any(|x| x == k);
        // Wild Shape: no spells in a beast's shape, until Beast Spells
        if let Some(f) = sheet.beast_form.as_ref().filter(|f| !f.can_cast && !by_item.feature) {
            return Err(format!("you can't cast spells as a {}: change back first", f.name));
        }
        // Eldritch Spear: eldritch blast reaches 300 feet
        if spell.is_like("Eldritch Blast") && crate::passives::has(&sheet, "Eldritch Spear") {
            spell.range = crate::class_options::SPEAR_RANGE.into();
        }
        // Distant Spell: twice the range, or 30 feet for a touch
        if meta("distant") {
            if spell.range.trim().to_lowercase().starts_with("touch") {
                spell.range = "30 feet".into();
            } else {
                sheet.spell_range_pct = if sheet.spell_range_pct == 0 { 200 } else { sheet.spell_range_pct * 2 };
            }
        }
        // armor they aren't trained in: no spells at all
        if let Some(a) = sheet.armor_untrained.first().filter(|_| !by_item.feature) {
            return Err(format!("{} can't cast spells in {a}: not proficient with it", ch.name));
        }
        let me = self.pc_combatant(character_id);
        // its components: a voice that carries, a free hand, a pouch or a focus
        if !from_item && !by_item.feature {
            self.component_bar(character_id, me.as_deref(), &sheet, &spell)?;
        }
        let reach = spell_reach(&spell, sheet.spell_range_pct);
        if let Some(a) = &me {
            self.can_act(a)?;
        }
        if let Some(a) = aim {
            spell = spellfx::as_aimed(&spell, a, slot);
        }
        let placed = self.aim_spell(me.as_deref(), &spell, sheet.spell_range_pct, aim, targets)?;
        // everyone in sight in its area is in it, whatever the phone listed:
        // only a spell of the caster's choice, or Sculpt Spells, leaves any out
        let mut everyone: Vec<String> = targets.to_vec();
        if let Some(p) = placed.as_ref().filter(|_| spellfx::touches_creatures(&spell) && !spellfx::picks_targets(&spell)) {
            let rules = &self.library.rules;
            let missed: Vec<String> = self.campaign.encounter.combatants.iter().filter(|c| c.visible && !everyone.contains(&c.id)).filter(|c| crate::grid::combatant_footprint(c, rules).iter().any(|q| p.cells.contains(q))).map(|c| c.id.clone()).collect();
            let sculpts = spell.school.eq_ignore_ascii_case("evocation") && sheet.features.iter().any(|f| f.name == "Sculpt Spells");
            if sculpts && missed.len() <= 1 + spell.level as usize {
                // spared
            } else if sculpts {
                return Err(format!("Sculpt Spells spares {} creatures at most; {} in the area were left out", 1 + spell.level, missed.len()));
            } else {
                everyone.extend(missed);
            }
        }
        let targets = &everyone[..];
        // magic does nothing in an antimagic field
        let mut shielded = Vec::new();
        if !by_item.feature || by_item.free && spell.id.starts_with(crate::item_magic::PREFIX) {
            if me.as_deref().is_some_and(|m| self.no_magic(m)) {
                return Err("you are in an antimagic field: magic does nothing here".into());
            }
            shielded = targets.iter().filter(|t| self.no_magic(t)).cloned().collect();
            if let (Some(t), None) = (shielded.first(), &placed) {
                return Err(format!("{} is in an antimagic field: the spell would do nothing", self.who_is(t)));
            }
        }
        let outside: Vec<String> = targets.iter().filter(|t| !shielded.contains(t)).cloned().collect();
        let targets = &outside[..];
        for t in targets {
            if let Some(a) = &me {
                self.apart(a, t)?;
                if self.campaign.settings.sight_matters && placed.is_none() && crate::sight::needs_sight(&spell) {
                    if let Some(why) = self.cant_see(a, t) {
                        return Err(format!("you can't see {} ({why}), and {} needs that", self.who_is(t), spell.name));
                    }
                }
            }
            if !self.campaign.encounter.find(t).map(|c| c.visible).unwrap_or(false) {
                return Err("you cannot see one of those targets".into());
            }
            if let Some(a) = me.as_deref().filter(|_| harmful(&spell)) {
                self.charm_allows(a, t)?;
            }
            // out of range or behind a wall: say so before a slot is spent
            if let (Some(a), None) = (&me, &placed) {
                self.engage(a, t, &reach, &spell.name, spell.attack, mode)?;
            }
        }
        // a reaction (Shield): one a round
        let reaction = spell.casting_time.to_lowercase().contains("reaction");
        if let (true, Some(m)) = (reaction && self.campaign.encounter.active, me.as_deref()) {
            self.reaction_check(m)?;
        }
        let points = self.metamagic_check(character_id, &sheet, &spell, slot, targets, opts)?;
        if opts.overchannel {
            self.overchannel_check(&sheet, &spell, slot)?;
        }
        // its casting time: an action or a bonus action of this turn (Quickened Spell: a bonus action)
        let cost = if by_item.feature { None } else if meta("quickened") { Some(crate::turn_budget::Cost::Bonus) } else { crate::turn_budget::Cost::of(&spell.casting_time) };
        if let (Some(m), Some(c)) = (me.as_deref(), cost) {
            self.budget_check(m, c)?;
        }
        // a spell cast with a bonus action: the only other spell that turn
        // is a cantrip with a casting time of 1 action
        let quick = cost == Some(crate::turn_budget::Cost::Bonus);
        let plain_cantrip = spell.level == 0 && cost == Some(crate::turn_budget::Cost::Action);
        let mine = me.as_deref().filter(|m| !from_item && !by_item.feature && self.counts_actions(m) && self.campaign.encounter.current().is_some_and(|c| c.id == *m)).map(str::to_string);
        if let Some(c) = mine.as_deref().and_then(|m| self.campaign.encounter.find(m)) {
            if quick && c.cast_other {
                return Err(format!("{} takes a bonus action, and you have cast another spell this turn: only a cantrip with a casting time of 1 action goes with it", spell.name));
            }
            if !quick && c.cast_bonus && !plain_cantrip {
                return Err("you cast a spell with a bonus action this turn: the only other spell is a cantrip with a casting time of 1 action".into());
            }
        }
        if placed.is_none() {
            let level = ch.total_level();
            if let Some(n) = spell_count(&spell.darts, &spell, slot, level) {
                if targets.len() as u32 > n {
                    return Err(format!("{} makes {n} at this level: aim at most that many (name a target twice to give it two)", spell.name));
                }
            } else if let Some(n) = spell_count(&spell.targets, &spell, slot, level) {
                let n = if meta("twinned") { n + 1 } else { n };
                let mut picked: Vec<&String> = targets.iter().collect();
                picked.sort();
                picked.dedup();
                if picked.len() as u32 > n {
                    return Err(format!("{} can be aimed at {n} creature{} with this slot, not {}", spell.name, if n == 1 { "" } else { "s" }, picked.len()));
                }
            }
        }
        // a costly material component: in their inventory, or no spell
        let component = if from_item || by_item.free || by_item.granted.as_ref().is_some_and(|g| g.no_materials) { None } else { self.component_check(character_id, &spell)? };
        // a lair where casting hurts: their save comes first (an item's, before its charges)
        if let (Some(m), true) = (me.as_deref(), !from_item && !by_item.feature) {
            if let Some(r) = self.pain_gate(m, &spell, if by_item.free { 0 } else { slot }, "") {
                self.touch();
                return Ok(r);
            }
        }
        // creatures it calls: which ones, before anything is spent
        let mut call = if by_item.feature { None } else { self.plan_call(character_id, &spell.id, slot, crate::calling::Numbers { dc: by_item.dc, attack: by_item.attack }, opts.call.as_ref())? };
        let shapes = if by_item.feature { Vec::new() } else { self.plan_shape(&spell, ch.total_level(), targets, opts.call.as_ref())? };
        // someone could counter it: it waits for their answer
        if let (Some(m), false) = (me.as_deref(), by_item.feature) {
            let args = crate::counter::HeldArgs::Pc { character: character_id.to_string(), spell: Box::new(asked.clone()), slot, targets: targets.to_vec(), aim: aim.cloned(), mode, by: Box::new(by_item.clone()) };
            if let Some(r) = self.hold_cast(m, &spell, slot, args) {
                return Ok(r);
            }
        }
        // ---- pay for it
        let mut how = String::new();
        if from_item {
            how = if slot > spell.level { format!(" from {} at level {slot}", by_item.item) } else { format!(" from {}", by_item.item) };
        } else if by_item.feature {
            how = String::new();
        } else if by_item.free {
            how = " at will".into();
        } else if let Some(g) = &by_item.granted {
            self.spend_use(character_id, &g.feature, 1);
            how = format!(" with {}", g.feature);
        } else if spell.level > 0 {
            if slot == 0 {
                if !spell.ritual {
                    return Err("pick a spell slot".into());
                }
                how = " as a ritual".into();
            } else {
                if slot < spell.level || slot > 9 {
                    return Err(format!("{} needs a slot of level {} or higher", spell.name, spell.level));
                }
                let i = slot as usize - 1;
                let have = sheet.spell_slots.get(i).copied().unwrap_or(0);
                let used = ch.spells.slots_used.get(i).copied().unwrap_or(0);
                let pact = sheet.pact_slots.filter(|(n, l)| *l == slot && ch.spells.pact_slots_used < *n);
                let c = self.campaign.character_mut(character_id).unwrap();
                if used < have {
                    c.spells.slots_used.resize(9, 0);
                    c.spells.slots_used[i] += 1;
                } else if pact.is_some() {
                    c.spells.pact_slots_used += 1;
                } else {
                    return Err(format!("no level {slot} spell slot left"));
                }
                if slot > spell.level {
                    how = format!(" with a level {slot} slot");
                }
            }
        }
        if let (true, Some(m)) = (reaction && self.campaign.encounter.active, me.as_deref()) {
            self.spend_reaction(m);
        }
        if let (Some(m), Some(c)) = (me.as_deref(), cost) {
            how.push_str(self.budget_spend(m, c));
        }
        if let Some(c) = mine.as_deref().and_then(|m| self.campaign.encounter.find_mut(m)) {
            c.cast_bonus |= quick;
            c.cast_other |= !quick && !plain_cantrip;
        }
        let by = Caster { pc: Some(character_id.to_string()), origin: placed.as_ref().map(|p| p.origin), combatant: me.clone(), dc: by_item.dc, attack: by_item.attack, ability_mod: by_item.ability_mod, level: ch.total_level(), feature: by_item.feature, ..Default::default() };
        // Metamagic: its sorcery points, and what it does to the spell
        if !opts.metamagic.is_empty() {
            self.spend_use(character_id, "Font of Magic", points);
            let names: Vec<&str> = opts.metamagic.iter().filter_map(|k| crate::class_options::metamagic_name(k)).collect();
            how.push_str(&format!(" ({}, {points} sorcery point{})", names.join(" + "), if points == 1 { "" } else { "s" }));
        }
        if opts.overchannel {
            let more = self.overchannel_pay(character_id, &sheet, slot.max(spell.level));
            how.push_str(&more);
        }
        // countered: paid for, and nothing happens
        if self.cast_gate == 2 {
            let text = format!("casts {}{how}: countered, it does nothing", spell.name);
            self.campaign.say(&ch.name, text.clone(), "spell");
            self.touch();
            return Ok(ActionResult { text, ..Default::default() });
        }
        let by = Caster { max_damage: opts.overchannel, ..by };
        let heighten = if meta("heightened") { if opts.heighten.is_empty() { targets.first().cloned().unwrap_or_default() } else { opts.heighten.clone() } } else { String::new() };
        let by = Caster { protect: if meta("careful") { opts.protect.clone() } else { Vec::new() }, heighten, extend: meta("extended"), empower: if meta("empowered") { sheet.abilities.modifier("cha").max(1) } else { 0 }, shapes, ..by };
        let apply = self.campaign.settings.players_apply_damage;
        let up = self.up_now(targets);
        let slot = if by_item.free { spell.level } else { slot };
        // an area that acts later (Moonbeam) catches no one as it is cast
        let later = placed.is_some() && spell.act.is_none() && self.campaign.settings.spell_areas_hurt && crate::areas::hurts(&spell) && !crate::areas::acts_on_cast(&spell);
        let targets: &[String] = if later { &[] } else { targets };
        let mut r = self.resolve_spell(&by, &spell, slot, targets, &reach, placed.is_some(), mode, apply)?;
        r.parts.extend(self.cast_extras(me.as_deref(), &ch.name, by.ability_mod, &spell, slot, targets));
        if let Some(line) = me.as_deref().and_then(|m| self.touch_delivered(m, &spell, targets)) {
            r.parts.push(line);
        }
        for t in &shielded {
            r.parts.push(format!("{} is in an antimagic field: nothing happens to them", self.who_is(t)));
        }
        if let Some(take) = &component {
            let used = self.use_component(character_id, take);
            if !used.is_empty() {
                r.parts.push(used);
            }
        }
        // casting gives away where a hidden caster is
        if let Some(a) = &me {
            self.reveal(a);
        }
        // Dark One's Blessing: a foe it dropped
        let down = self.went_down(&up);
        let blessed = self.dark_ones_blessing(character_id, &down);
        if !blessed.is_empty() {
            r.parts.push(blessed.trim_start_matches(" · ").to_string());
        }
        let dropped = self.drop_triggers(character_id, &down);
        if !dropped.is_empty() {
            r.parts.push(dropped.trim_start_matches(" · ").to_string());
        }
        // someone unseen in it: the player isn't told, the DM's log is
        if let Some(p) = placed.as_ref().filter(|_| spellfx::touches_creatures(&spell)) {
            let unseen: Vec<String> = self.campaign.encounter.combatants.iter().filter(|c| !c.visible && !targets.contains(&c.id)).filter(|c| crate::grid::combatant_footprint(c, &self.library.rules).iter().any(|q| p.cells.contains(q))).map(|c| c.name.clone()).collect();
            if !unseen.is_empty() {
                self.campaign.log(format!("{} was cast over {}, hidden from the players: roll that yourself if it should count.", spell.name, unseen.join(", ")));
            }
        }
        let on_map = placed.is_some();
        self.show_spell(me.as_deref(), &spell, placed, &r.hits);

        if spell.concentration {
            if let Some(c) = self.campaign.character_mut(character_id) {
                if !c.conditions.iter().any(|x| x == "concentrating") {
                    c.conditions.push("concentrating".into());
                }
            }
            if let Some(cid) = self.pc_combatant(character_id) {
                if let Some(cm) = self.campaign.encounter.find_mut(&cid) {
                    cm.concentrating_on = spell.name.clone();
                }
            }
            self.sync_combatant_from_pc(character_id);
        }
        if spell.concentration {
            if let Some(m) = me.as_deref() {
                self.let_go_of_others(m);
            }
        }
        let landed = self.put_holds(&r.holds);
        if !landed.is_empty() {
            r.parts.push(landed);
        }
        self.lay_spell(me.as_deref(), &spell, aim.filter(|_| on_map), (slot, by.dc, by.ability_mod));
        if let Some(c) = call.take() {
            r.parts.push(self.bring_called(character_id, c));
        }
        let mut text = format!("{} {}{how}", if by_item.feature { "uses" } else { "casts" }, spell.name);
        if !r.parts.is_empty() {
            text.push_str(" · ");
            text.push_str(&r.parts.join(" · "));
        }
        self.campaign.say(&ch.name, text.clone(), "spell");
        self.touch();
        Ok(ActionResult { text, hit: r.any_hit, total: 0, damage: r.damage })
    }

    /// A creature's trait set off on its own (see [`crate::triggers`]),
    /// resolved as a spell from it, with its own DC and attack. Lines for the log.
    pub(crate) fn resolve_creature_feature(&mut self, combatant: &str, spell: &Spell, targets: &[String]) -> Result<Vec<String>, String> {
        let c = self.campaign.encounter.find(combatant).cloned().ok_or("no such combatant")?;
        let cr = match &c.kind {
            CombatantKind::Creature { template } => self.library.creatures.get(template).cloned(),
            _ => None,
        };
        let pb = cr.as_ref().map(|cr| 2 + (crate::model::parse_cr(&cr.cr) as i32 - 1).max(0) / 4).unwrap_or(2);
        let best = cr.as_ref().map(|cr| ["str", "dex", "int", "wis", "cha"].iter().map(|k| cr.abilities.modifier(k)).max().unwrap_or(0)).unwrap_or(0);
        let id = crate::feature_effects::spell_id(&spell.name);
        let (dc, attack) = self.trait_numbers(&c, &id).unwrap_or((8 + pb + best, pb + best));
        let level = cr.as_ref().map(|cr| crate::model::parse_cr(&cr.cr) as u32).unwrap_or(1).max(1);
        let by = Caster { combatant: Some(combatant.to_string()), dc, attack, ability_mod: best, level, feature: true, ..Default::default() };
        let reach = spell_reach(spell, 100);
        let mut r = self.resolve_spell(&by, spell, spell.level, targets, &reach, false, RollMode::Normal, true)?;
        let landed = self.put_holds(&r.holds);
        if !landed.is_empty() {
            r.parts.push(landed);
        }
        Ok(r.parts)
    }

    /// A feature set off on its own (see [`crate::triggers`]): its effect
    /// resolved as a spell from `pc` (their combatant `me`), with none of the
    /// checks of casting. What it did, for the log, and whether anyone took
    /// damage.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn resolve_feature(&mut self, pc: &str, me: Option<String>, spell: &Spell, targets: &[String], dc: i32, attack: i32, ability_mod: i32) -> Result<Vec<String>, String> {
        let level = self.campaign.character(pc).map(|c| c.total_level()).unwrap_or(1);
        let by = Caster { pc: Some(pc.to_string()), combatant: me, dc, attack, ability_mod, level, feature: true, ..Default::default() };
        let reach = spell_reach(spell, 100);
        let apply = self.campaign.settings.players_apply_damage;
        let mut r = self.resolve_spell(&by, spell, spell.level, targets, &reach, false, RollMode::Normal, apply)?;
        let landed = self.put_holds(&r.holds);
        if !landed.is_empty() {
            r.parts.push(landed);
        }
        Ok(r.parts)
    }

    /// Put what a spell leaves on each of them; a line for the log ("on
    /// Goblin: paralyzed").
    fn put_holds(&mut self, holds: &[(String, crate::model::SpellOn)]) -> String {
        let mut said = Vec::new();
        for (t, h) in holds {
            let name = self.campaign.encounter.find(t).map(|c| c.name.clone()).unwrap_or_default();
            let note = self.put_effect(t, h.clone());
            said.push(format!("{} on {name}{}", h.name, note.replacen(", ", ": ", 1)));
        }
        said.join(" · ")
    }

    /// Temporary hit points for a combatant: they don't add up, the better
    /// stays. Whether these were taken.
    pub fn gain_temp_hp(&mut self, combatant: &str, n: i32) -> bool {
        let Some(c) = self.campaign.encounter.find_mut(combatant) else { return false };
        if n <= c.temp_hp {
            return false;
        }
        c.temp_hp = n;
        self.sync_pc_from_combatant(combatant);
        true
    }

    /// Put an aimed spell on the map: where it lands, if it was aimed and
    /// its caster is there. Refuses a point out of range or out of sight, and
    /// a target outside the area.
    fn aim_spell(&self, caster: Option<&str>, spell: &Spell, range_pct: u32, aim: Option<&Aim>, targets: &[String]) -> Result<Option<Placed>, String> {
        let (Some(aim), Some(stand)) = (aim, caster.and_then(|c| self.stand(c))) else { return Ok(None) };
        let map = &self.campaign.map;
        let rule = self.campaign.settings.distance_rule;
        let walls = map.sight_blockers();
        let Some(placed) = spellfx::place(spell, stand, aim, map, rule) else { return Ok(None) };
        if self.campaign.settings.enforce_range && !spellfx::starts_at_caster(spell) {
            let reach = spellfx::aim_reach(spell, range_pct);
            let d = spellfx::aim_distance(spell, stand, aim, map.feet_per_square, rule);
            if reach.judge(d).is_none() {
                return Err(format!("that is {d} ft away; {} reaches {}", spell.name, reach.describe()));
            }
            if !crate::vision::los(stand.centre(), (aim.x as f32 + 0.5, aim.y as f32 + 0.5), &walls) {
                return Err("there is no clear line to that spot".into());
            }
        }
        for t in targets {
            let Some(c) = self.campaign.encounter.find(t) else { return Err("no such target".into()) };
            if !crate::grid::combatant_footprint(c, &self.library.rules).iter().any(|p| placed.cells.contains(p)) {
                return Err(format!("{} is not in the spell's area", c.name));
            }
        }
        Ok(Some(placed))
    }

    /// A creature (or anyone else who isn't a player character) casts a
    /// spell, for the DM. A slot goes when its stat block counts them (see
    /// [`crate::creature_slots`]). `dc` and `attack` are its spell save DC and spell attack bonus
    /// (see [`spellfx::creature_magic`]).
    #[allow(clippy::too_many_arguments)]
    pub fn creature_cast(&mut self, caster: &str, spell_id: &str, slot: u32, targets: &[String], aim: Option<&Aim>, mode: RollMode, dc: i32, attack: i32) -> Result<ActionResult, String> {
        let c = self.campaign.encounter.find(caster).ok_or("no such combatant")?.clone();
        let mut spell = self.spell_for(caster, spell_id).ok_or("no such spell")?;
        if let Some(a) = aim {
            spell = spellfx::as_aimed(&spell, a, slot);
        }
        // a trait that acts like a spell: its own DC and attack, when it gives them
        let (dc, attack) = self.trait_numbers(&c, spell_id).unwrap_or((dc, attack));
        self.can_act(caster)?;
        let mut reach = spell_reach(&spell, 100);
        let magic = spell.act.as_ref().is_none_or(|a| a.magic) && crate::feature_effects::feature_of(spell_id).is_none();
        if magic && !spell_id.starts_with(crate::creature_lairs::PREFIX) && self.no_magic(caster) {
            return Err(format!("{} is in an antimagic field: magic does nothing there", c.name));
        }
        let placed = self.aim_spell(Some(caster), &spell, 100, aim, targets)?;
        let shielded: Vec<String> = targets.iter().filter(|t| magic && self.no_magic(t)).cloned().collect();
        if !targets.is_empty() && shielded.len() == targets.len() && placed.is_none() {
            return Err(format!("{} is in an antimagic field: magic does nothing there", self.who_is(&shielded[0])));
        }
        let outside: Vec<String> = targets.iter().filter(|t| !shielded.contains(t)).cloned().collect();
        let targets = &outside[..];
        for t in targets {
            self.apart(caster, t)?;
        }
        if placed.is_none() && !spell.act.as_ref().is_some_and(|a| a.everyone) {
            self.sight_gate(caster, &spell, targets)?;
        }
        // the slot it takes, and a lair where casting hurts
        let paid = self.slot_for(caster, &spell, slot.clamp(spell.level, 9))?;
        // an innate spell cast so many times a day
        let innate = self.innate_for(caster, &spell)?;
        // an area around the creature, its targets picked by hand
        if let (Some(_), None, true, Some(a)) = (&spell.act, &placed, reach.self_only, &spell.area) {
            reach = Reach::parse(&format!("{} feet", a.size));
        }
        if harmful(&spell) {
            for t in targets {
                self.charm_allows(caster, t)?;
            }
        }
        if placed.is_none() && !spell.act.as_ref().is_some_and(|a| a.everyone) {
            // (an action's attack roll was made, and its range checked, before its save)
            for t in targets.iter().filter(|_| !(spell.act.as_ref().is_some_and(|a| a.to_hit.is_some()) && !spell.attack)) {
                self.engage(caster, t, &reach, &spell.name, spell.attack, mode)?;
            }
        }
        if spell.act.is_none() && magic && !spell_id.starts_with(crate::creature_lairs::PREFIX) {
            if self.cast_gate == 2 {
                if let Some(l) = paid {
                    self.spend_creature_slot(caster, l);
                }
                if let Some(key) = &innate {
                    self.spend(caster, key, 1);
                }
                let text = format!("casts {}: countered, it does nothing", spell.name);
                let who = if c.visible { c.name.clone() } else { "Something unseen".to_string() };
                self.campaign.say(&who, text.clone(), "spell");
                self.touch();
                return Ok(ActionResult { text, ..Default::default() });
            }
            let args = crate::counter::HeldArgs::Creature { spell: spell_id.to_string(), slot, targets: targets.to_vec(), aim: aim.cloned(), mode, dc, attack };
            if let Some(r) = self.hold_cast(caster, &spell, slot.clamp(spell.level, 9), args) {
                return Ok(r);
            }
        }
        if spell.act.is_none() && magic {
            if let Some(text) = self.pain_gate_creature(caster, &spell, slot)? {
                if let Some(l) = paid {
                    self.spend_creature_slot(caster, l);
                }
                let who = if c.visible { c.name.clone() } else { "Something unseen".to_string() };
                self.campaign.say(&who, text.clone(), "spell");
                self.touch();
                return Ok(ActionResult { text, ..Default::default() });
            }
        }
        let cr = match &c.kind {
            CombatantKind::Creature { template } => self.library.creatures.get(template),
            _ => None,
        };
        let by = Caster {
            combatant: Some(caster.to_string()),
            pc: None,
            origin: placed.as_ref().map(|p| p.origin),
            dc,
            attack,
            ability_mod: cr.map(|cr| ["int", "wis", "cha"].iter().map(|a| cr.abilities.modifier(a)).max().unwrap_or(0)).unwrap_or(0),
            // a cantrip grows with the challenge rating, as with a level
            level: self.sidekick_at(caster).map(|s| s.level).or(cr.map(|cr| crate::model::parse_cr(&cr.cr) as u32)).unwrap_or(1).max(1),
            more: self.sidekick_spell_more(caster, &spell, if spell.level == 0 { 0 } else { slot }),
            ..Default::default()
        };
        let slot = if spell.level == 0 { 0 } else { slot.clamp(spell.level, 9) };
        let later = placed.is_some() && (spell.act.is_none() || crate::spellfx::stays(&spell)) && self.campaign.settings.spell_areas_hurt && crate::areas::hurts(&spell) && !crate::areas::acts_on_cast(&spell);
        let targets: &[String] = if later { &[] } else { targets };
        let mut r = self.resolve_spell(&by, &spell, slot, targets, &reach, placed.is_some(), mode, self.sidekick_id(caster).is_none() || self.run_by(caster).is_none() || self.campaign.settings.players_apply_damage)?;
        r.parts.extend(self.cast_extras(Some(caster), &c.name, by.ability_mod, &spell, slot, targets));
        if let Some(l) = paid {
            self.spend_creature_slot(caster, l);
        }
        if let Some(key) = &innate {
            self.spend(caster, key, 1);
        }
        for t in &shielded {
            r.parts.push(format!("{} is in an antimagic field: nothing happens to them", self.who_is(t)));
        }
        self.reveal(caster);
        let on_map = placed.is_some();
        self.show_spell(Some(caster), &spell, placed, &r.hits);
        if spell.concentration {
            if let Some(cm) = self.campaign.encounter.find_mut(caster) {
                cm.concentrating_on = spell.name.clone();
            }
        }
        if spell.concentration {
            self.let_go_of_others(caster);
        }
        let landed = self.put_holds(&r.holds);
        if !landed.is_empty() {
            r.parts.push(landed);
        }
        self.lay_spell(Some(caster), &spell, aim.filter(|_| on_map), (slot, by.dc, by.ability_mod));
        let mut text = format!("{} {}", if spell_id.starts_with(crate::creature_lairs::PREFIX) { "lair action:" } else if spell.act.is_some() { "uses" } else { "casts" }, spell.name);
        if slot > spell.level {
            text.push_str(&format!(" at level {slot}"));
        }
        if !r.parts.is_empty() {
            text.push_str(" · ");
            text.push_str(&r.parts.join(" · "));
        }
        let who = if c.visible { c.name.clone() } else { "Something unseen".to_string() };
        // what only its side can notice stays with the DM, and that it is a lair's too
        if spell.act.as_ref().is_some_and(|a| a.everyone) {
            self.campaign.log(format!("{who}: {text}"));
        } else if let Some(told) = text.strip_prefix(crate::creature_lairs::SAID) {
            self.campaign.say_both(&who, told.to_string(), text.clone(), "spell");
        } else {
            self.campaign.say(&who, text.clone(), "spell");
        }
        self.touch();
        Ok(ActionResult { text, hit: r.any_hit, total: 0, damage: r.damage })
    }

    /// The dice of a spell, whoever casts it. `aimed`: its area was put on
    /// the map, so who can be reached is already settled.
    #[allow(clippy::too_many_arguments)]
    fn resolve_spell(&mut self, by: &Caster, spell: &Spell, slot: u32, targets: &[String], reach: &Reach, aimed: bool, mode: RollMode, apply: bool) -> Result<Resolved, String> {
        self.metal_now.clear();
        self.spell_now = spell.act.is_none();
        let mut env = Env::new();
        env.set("mod", by.ability_mod as f64);
        env.set("slot", slot as f64);
        env.set("level", by.level as f64);
        env.set("cantrip", cantrip_dice(by.level) as f64);
        // darts, rays, beams: each its own, each with the spell's plain dice
        let darts = spell_count(&spell.darts, spell, slot, by.level);
        let grow = |base: &str| -> String {
            if base.trim().is_empty() {
                return String::new();
            }
            if darts.is_some() {
                return base.to_string();
            }
            if spell.level == 0 {
                return mul_dice(base, cantrip_dice(by.level));
            }
            if slot > spell.level && !spell.upcast.trim().is_empty() {
                return format!("{base} + {}", mul_dice(&spell.upcast, slot - spell.level));
            }
            base.to_string()
        };
        let damage = grow(&spell.damage);
        let healing = grow(&spell.heal);
        let caster_sheet = by.pc.as_deref().filter(|_| !by.feature).and_then(|p| self.sheet(p));
        let feat = |f: &str| caster_sheet.as_ref().is_some_and(|s| crate::passives::has(s, f));
        // Empowered Evocation: their Intelligence modifier on an evocation's damage
        let empowered = if feat("Empowered Evocation") && spell.school.eq_ignore_ascii_case("evocation") { caster_sheet.as_ref().map(|s| s.abilities.modifier("int")).unwrap_or(0) } else { 0 };
        let damage = if empowered > 0 && !damage.is_empty() { format!("{damage} + {empowered}") } else { damage };
        // a sidekick's casting modifier
        let damage = if by.more.0 > 0 && !damage.is_empty() { format!("{damage} + {}", by.more.0) } else { damage };
        let healing = if by.more.1 > 0 && !healing.is_empty() { format!("{healing} + {}", by.more.1) } else { healing };
        // Agonizing Blast: their Charisma modifier on each beam of eldritch blast
        let agonizing = if feat("Agonizing Blast") && spell.is_like("Eldritch Blast") { caster_sheet.as_ref().map(|s| s.abilities.modifier("cha")).unwrap_or(0) * if darts.is_some() { 1 } else { cantrip_dice(by.level) as i32 } } else { 0 };
        let damage = if agonizing != 0 && !damage.is_empty() { format!("{damage} + {agonizing}") } else { damage };
        let repel = feat("Repelling Blast") && spell.is_like("Eldritch Blast");
        // Overchannel: the highest the dice can show
        let damage = if by.max_damage && !damage.is_empty() { crate::passives::max_dice(&damage) } else { damage };
        // Empowered Spell: the player rolls the damage, rolls some dice again, and gives the total
        let damage_about = if by.empower > 0 { format!("{}: damage (Empowered Spell: roll up to {} of the dice again)", spell.name, by.empower) } else { format!("{}: damage", spell.name) };
        // Supreme Healing: the healing dice at their highest, nothing to roll
        let healing = if feat("Supreme Healing") && !healing.is_empty() { crate::passives::max_dice(&healing) } else { healing };
        // Disciple of Life: 2 + the spell's level more from a healing spell
        let disciple = if feat("Disciple of Life") && spell.level > 0 { 2 + slot.max(spell.level) as i32 } else { 0 };
        let blessed_healer = feat("Blessed Healer") && spell.level > 0;
        let potent = feat("Potent Cantrip") && spell.level == 0;
        let mut hold = crate::spell_effects::hold_of(spell, slot, by.dc);
        if let Some(h) = hold.as_mut() {
            // Extended Spell: twice as long, up to 24 hours
            if by.extend {
                h.rounds_left = h.rounds_left.map(|r| (r * 2).min(14_400));
            }
            h.rules.extend(by.shapes.iter().cloned());
            // asleep from Sleep: damage wakes them
            h.ends_on_damage |= !spell.pool.trim().is_empty();
            h.by = by.combatant.clone().unwrap_or_default();
            h.clock = self.clock_of(&h.by, spell);
            if spell.act.as_ref().is_some_and(|a| a.immunity) {
                h.then_immune = crate::creature_actions::immunity_key(&h.by, &spell.name);
            }
            h.by_pc = by.combatant.as_deref().and_then(|c| self.pc_of(c)).unwrap_or_default();
            h.by_name = by.combatant.as_deref().and_then(|c| self.campaign.encounter.find(c)).map(|c| c.name.clone()).unwrap_or_default();
        }
        let mut failed: Vec<(String, crate::model::SpellOn)> = Vec::new();
        // a spell on its caster alone (Shield, False Life) needs no target picked
        let own = [by.combatant.clone().unwrap_or_default()];
        let targets: &[String] = if targets.is_empty() && by.combatant.is_some() && spell.range.trim().to_lowercase().starts_with("self") && spell.area.is_none() && (hold.is_some() || !spell.temp_hp.trim().is_empty()) { &own } else { targets };
        let mut parts: Vec<String> = Vec::new();
        // the kinds of creature it does nothing to
        let mut kept: Vec<String> = Vec::new();
        for t in targets {
            if spell_affects(spell, &self.kind_of(t)) {
                kept.push(t.clone());
            } else if !kept.contains(t) {
                let what = if spell.only.is_empty() { format!("it does nothing to {}", spell.except.join(" or ")) } else { format!("it only works on {}", spell.only.join(" or ")) };
                parts.push(format!("{}: nothing happens ({what})", self.who_is(t)));
            }
        }
        // fewer picked than there are darts: the rest go round the same ones
        if let (Some(n), false) = (darts, kept.is_empty()) {
            let picked = kept.clone();
            while (kept.len() as u32) < n {
                kept.push(picked[kept.len() % picked.len()].clone());
            }
        }
        let targets: &[String] = &kept;
        let mut total_damage = 0;
        let mut any_hit = None;
        let mut hits: Vec<(String, bool)> = Vec::new();
        // an area was measured from where it was put, not from its caster
        let attacker = by.combatant.as_deref().filter(|_| !aimed);

        if !spell.pool.trim().is_empty() {
            // Sleep: so many hit points of creatures, the weakest first
            let dice = if slot > spell.level && !spell.upcast.trim().is_empty() { format!("{} + {}", spell.pool, mul_dice(&spell.upcast, slot - spell.level)) } else { spell.pool.clone() };
            self.rng.about(format!("{}: hit points of creatures", spell.name));
            let mut left = expr::roll(&dice, &env, &mut self.rng).map_err(|e| format!("'{dice}': {e}"))?.int().max(0) as i32;
            parts.push(format!("{left} hit points of creatures"));
            let mut there: Vec<(i32, String)> = targets.iter().filter_map(|t| self.campaign.encounter.find(t).map(|c| (c.hp, t.clone()))).collect();
            there.sort();
            for (hp, t) in there {
                let (tname, _) = self.target_name(&t)?;
                let c = self.campaign.encounter.find(&t).cloned().unwrap_or_default();
                let immune = match &c.kind {
                    CombatantKind::Creature { template } => self.library.creatures.get(template).is_some_and(|cr| cr.kind.to_lowercase().contains("undead") || cr.condition_immunities.iter().any(|x| ["charmed", "unconscious"].contains(&x.trim().to_lowercase().as_str()))),
                    CombatantKind::Pc { id } => self.sheet(id).is_some_and(|s| crate::passives::has(&s, "Fey Ancestry")),
                    _ => false,
                };
                if hp <= 0 || c.conditions.iter().any(|x| x == "unconscious") {
                    continue;
                }
                if immune {
                    hits.push((t.clone(), false));
                    parts.push(format!("{tname} can't be put to sleep"));
                    continue;
                }
                if hp > left {
                    hits.push((t.clone(), false));
                    continue;
                }
                left -= hp;
                hits.push((t.clone(), true));
                any_hit = Some(true);
                if hold.is_none() {
                    parts.push(format!("{tname} ({hp} hit points) is affected"));
                }
            }
            if !hits.iter().any(|h| h.1) {
                parts.push("no one is affected".into());
            }
        } else if spell.max_hp > 0 {
            // Power Word Stun: no save at first, only under so many hit points
            for t in targets {
                let (tname, _) = self.target_name(t)?;
                let hp = self.campaign.encounter.find(t).map_or(0, |c| c.hp);
                if hp <= spell.max_hp {
                    any_hit = Some(true);
                    hits.push((t.clone(), true));
                    if let Some(h) = &hold {
                        failed.push((t.clone(), h.clone()));
                    }
                } else {
                    hits.push((t.clone(), false));
                    parts.push(format!("{tname} has more than {} hit points: nothing happens", spell.max_hp));
                }
            }
        } else if !spell.revive.is_empty() {
            // revivify, raise dead...: only a dead character comes back
            if targets.is_empty() {
                parts.push("pick the dead creature as the target".into());
            }
            for t in targets {
                let (tname, _) = self.target_name(t)?;
                let pc = match self.campaign.encounter.find(t).map(|c| c.kind.clone()) {
                    Some(CombatantKind::Pc { id }) => Some(id),
                    _ => None,
                };
                if let Some(n) = self.sidekick_id(t).filter(|n| apply && self.sidekick_dead(*n)) {
                    let max = self.campaign.encounter.find(t).map_or(1, |c| c.hp_max).max(1);
                    let hp = if spell.revive.trim() == "max" { max } else {
                        self.rng.about(format!("{}: hit points on coming back", spell.name));
                        expr::roll(&spell.revive, &env, &mut self.rng).map_err(|e| format!("revive '{}': {e}", spell.revive))?.int().clamp(1, max as i64) as i32
                    };
                    self.revive_sidekick(n, hp);
                    parts.push(format!("{tname} returns to life with {hp} hit point{}", if hp == 1 { "" } else { "s" }));
                    continue;
                }
                let Some(id) = pc.filter(|id| self.campaign.character(id).map(|c| c.is_dead()).unwrap_or(false)) else {
                    parts.push(format!("{tname} isn't dead, so nothing happens"));
                    continue;
                };
                if !apply {
                    parts.push(format!("{tname} can come back to life (the DM applies it)"));
                    continue;
                }
                let max = self.sheet(&id).map(|s| s.hp_max).unwrap_or(1).max(1);
                let hp = if spell.revive.trim() == "max" {
                    max
                } else {
                    {
                        self.rng.about(format!("{}: hit points on coming back", spell.name));
                        expr::roll(&spell.revive, &env, &mut self.rng)
                    }.map_err(|e| format!("revive '{}': {e}", spell.revive))?.int().clamp(1, max as i64) as i32
                };
                revive(self.campaign.character_mut(&id).unwrap(), hp);
                self.sync_combatant_from_pc(&id);
                parts.push(format!("{tname} returns to life with {hp} hit point{}", if hp == 1 { "" } else { "s" }));
            }
        } else if !healing.is_empty() {
            self.rng.about(format!("{}: healing", spell.name));
            let amount = expr::roll(&healing, &env, &mut self.rng).map_err(|e| format!("healing '{healing}': {e}"))?.int().max(0) as i32;
            let amount = amount + disciple;
            if targets.is_empty() {
                parts.push(format!("heals {amount}"));
            }
            for t in targets {
                let (tname, _) = self.target_name(t)?;
                if apply {
                    let got = self.heal(t, amount);
                    parts.push(match self.cant_heal(t, true) {
                        Some(why) => format!("{tname} can't regain hit points ({why})"),
                        None => format!("{tname} regains {got} hit points"),
                    });
                } else {
                    parts.push(format!("{tname} regains {amount} hit points (the DM applies it)"));
                }
            }
            // Blessed Healer: healing someone else heals them too
            if let (true, true, Some(me)) = (blessed_healer, apply, by.combatant.clone()) {
                if targets.iter().any(|t| *t != me) {
                    let n = 2 + slot.max(spell.level) as i32;
                    let got = self.heal(&me, n);
                    if got > 0 {
                        parts.push(format!("Blessed Healer: {got} hit points back"));
                    }
                }
            }
        } else if spell.attack {
            if targets.is_empty() {
                self.rng.about(format!("{}: spell attack", spell.name));
                let (d, dtext) = self.d20(mode);
                let mut line = format!("spell attack {dtext} {} = {}", expr::fmt_bonus(by.attack as i64), d + by.attack);
                if !damage.is_empty() {
                    self.rng.about(damage_about.clone());
                    let amount = expr::roll(&damage, &env, &mut self.rng).map_err(|e| format!("damage '{damage}': {e}"))?.int();
                    line.push_str(&format!(" · {amount} {} on a hit", spell.damage_type));
                }
                parts.push(line);
            }
            for t in targets {
                let r = self.resolve_attack_with(attacker, reach, if spell.act.is_some() { &spell.name } else { "spell attack" }, by.attack, "", &damage, &spell.damage_type, &[], true, &Riders::default(), t, mode, &env, apply)?.0;
                // Repelling Blast: a hit pushes it up to 10 feet away
                let mut r = r;
                if let (true, Some(true), Some(me)) = (repel, r.hit, by.combatant.as_deref()) {
                    let moved = self.push_away(me, t, crate::class_options::REPEL_FEET);
                    if moved > 0 {
                        r.text.push_str(&format!(" · Repelling Blast pushes it {moved} ft"));
                    }
                }
                // Shocking Grasp: a hit takes its reaction until its next turn
                if spell.no_reactions && r.hit == Some(true) {
                    self.spend_reaction(t);
                    r.text.push_str(" · it can't take reactions until the start of its next turn");
                }
                total_damage += r.damage;
                any_hit = Some(any_hit.unwrap_or(false) || r.hit.unwrap_or(false));
                hits.push((t.clone(), r.hit.unwrap_or(false)));
                parts.push(r.text);
            }
        } else if !spell.save.is_empty() {
            let ability = spell.save.trim().to_lowercase();
            self.rng.about(damage_about.clone());
            let amount = if damage.is_empty() { 0 } else { expr::roll(&damage, &env, &mut self.rng).map_err(|e| format!("damage '{damage}': {e}"))?.int().max(0) as i32 };
            let save_name = crate::sheet::ability_name(&ability);
            if targets.is_empty() {
                parts.push(if amount > 0 { format!("{save_name} save DC {} · {amount} {}", by.dc, spell.damage_type) } else { format!("{save_name} save DC {}", by.dc) });
            }
            // a creature's action: more damage, a push, damage on a made save
            let act = spell.act.as_deref().cloned();
            let mut also = Vec::new();
            let mut made_damage = None;
            for (dice, kind) in act.iter().flat_map(|a| &a.also) {
                self.rng.about(format!("{}: {kind} damage", spell.name));
                also.push((expr::roll(dice, &env, &mut self.rng).map_err(|e| format!("damage '{dice}': {e}"))?.int().max(0) as i32, kind.clone()));
            }
            if let Some((dice, kind)) = act.as_ref().and_then(|a| a.made.as_ref()) {
                self.rng.about(format!("{}: damage on a made save", spell.name));
                made_damage = Some((expr::roll(dice, &env, &mut self.rng).map_err(|e| format!("damage '{dice}': {e}"))?.int().max(0) as i32, kind.clone()));
            }
            let roll = format!("save:{ability}");
            let call = crate::odds::Call { roll: &roll, known: true, magic: act.as_ref().is_none_or(|a| a.magic), damage_type: &spell.damage_type, text: &spell.description };
            for t in targets {
                let (tname, _) = self.target_name(t)?;
                let effect = crate::asks::AskEffect {
                    combatant: t.clone(),
                    source: spell.name.clone(),
                    kind: "save".into(),
                    fail_damage: amount,
                    save_damage: if spell.save_keeps_damage { amount } else if spell.save_half || potent { amount / 2 } else { 0 },
                    damage_type: spell.damage_type.clone(),
                    apply,
                    magical: true,
                    spell_on: hold.clone(),
                    ..Default::default()
                };
                // cover from where it bursts: +2 or +5 to a Dexterity save
                let cover = by.origin.filter(|_| ability == "dex").map(|p| self.cover_from_point(p, t)).unwrap_or_default();
                let effect = crate::asks::AskEffect { cover: cover.bonus(), ..effect };
                // Evasion: none on a made Dexterity save, half on a failed one
                let (fail_damage, save_damage) = self.evade(t, &ability, effect.fail_damage, effect.save_damage);
                // Harm: never below so many hit points
                let most = if spell.leaves > 0 { (self.campaign.encounter.find(t).map_or(0, |c| c.hp) - spell.leaves).max(0) } else { i32::MAX };
                let (fail_damage, save_damage) = (fail_damage.min(most), save_damage.min(most));
                let mut effect = crate::asks::AskEffect { fail_damage, save_damage, ..effect };
                if let Some(a) = &act {
                    effect.by = by.combatant.clone().unwrap_or_default();
                    effect.also = also.iter().map(|(n, k)| (self.evade(t, &ability, *n, if spell.save_half { n / 2 } else { 0 }), k.clone())).map(|((f, m), k)| (f, m, k)).collect();
                    if let Some((n, kind)) = &made_damage {
                        (effect.save_damage, effect.made_type) = (*n, kind.clone());
                    }
                    (effect.drops, effect.push, effect.push_made) = (a.drops, a.push, a.push_made);
                    if a.prone {
                        effect.condition = "prone".into();
                    }
                    if !a.years.is_empty() {
                        self.rng.about(format!("{}: years for {tname}", spell.name));
                        let n = expr::roll(&a.years, &env, &mut self.rng).map(|r| r.int()).unwrap_or(1);
                        effect.fail_note = format!("{n} year{} older or younger, as the creature chooses (never younger than 1)", if n == 1 { "" } else { "s" });
                    }
                    if a.immunity {
                        effect.then_immune = crate::creature_actions::immunity_key(&effect.by, &spell.name);
                    }
                }
                // Careful Spell: this one makes the save, whatever it rolls
                if by.protect.contains(t) {
                    let effect = crate::asks::AskEffect { spell_on: None, ..effect };
                    let line = self.save_lands(t, &effect, true, &format!("{tname} makes the {save_name} save (Careful Spell)"));
                    total_damage += effect.save_damage;
                    any_hit = Some(any_hit.unwrap_or(false));
                    hits.push((t.clone(), false));
                    parts.push(line);
                    continue;
                }
                // a new shape: their own side is willing, a shapechanger never changes
                let shapes = crate::shapes::read(spell).is_some();
                if shapes && self.is_shapechanger(t) {
                    any_hit = Some(any_hit.unwrap_or(false));
                    hits.push((t.clone(), false));
                    parts.push(format!("{tname} is a shapechanger: nothing happens"));
                    continue;
                }
                if let (true, Some(h)) = (self.lets_shape(by.combatant.as_deref(), t, spell), &hold) {
                    failed.push((t.clone(), h.clone()));
                    any_hit = Some(true);
                    hits.push((t.clone(), true));
                    continue;
                }
                // Heightened Spell: disadvantage on this save
                let heightened = !by.heighten.is_empty() && by.heighten == *t;
                let mut o = self.combatant_odds(t, &call);
                if heightened {
                    o = o.with(RollMode::Disadvantage);
                    o.why.push("disadvantage: Heightened Spell".into());
                }
                // a character's save is their player's to roll: it lands when they do
                if let (Some(pc), None) = (self.roller(t), &o.auto_fail) {
                    if let Some(n) = self.ask_for(&pc, &roll, Some(by.dc), &call, effect.clone()) {
                        if heightened {
                            if let Some(a) = self.campaign.asks.iter_mut().find(|a| a.id == n) {
                                a.mode = crate::odds::combine(&[a.mode, RollMode::Disadvantage]);
                                a.why.push("disadvantage: Heightened Spell".into());
                            }
                        }
                        parts.push(format!("{tname}: a DC {} {save_name} save, waiting for their roll", by.dc));
                        any_hit = Some(true);
                        hits.push((t.clone(), true));
                        continue;
                    }
                }
                let (saved, total) = match &o.auto_fail {
                    Some(_) => (false, 0),
                    None => {
                        let bonus = self.save_bonus(t, &ability);
                        self.rng.about(format!("{}: {tname}'s {save_name} save", spell.name));
                        let (d, _) = self.dice_of(t, |w| w.d20(o.mode));
                        // Bless, Bane on a creature
                        let dice = self.campaign.encounter.find(t).map(|c| crate::spell_effects::creature_dice(c, &[&format!("save.{ability}"), "save.all"])).unwrap_or_default();
                        let more = if dice.is_empty() { 0 } else { self.dice_of(t, |w| expr::roll(&dice, &Env::new(), &mut w.rng).map(|r| r.int() as i32).unwrap_or(0)) };
                        let more = more + cover.bonus();
                        (d + bonus + more >= by.dc, d + bonus + more)
                    }
                };
                let covered = if cover.bonus() > 0 { format!(", {} +{}", cover.name(), cover.bonus()) } else { String::new() };
                let how = match &o.auto_fail {
                    Some(why) => format!("fails the {save_name} save ({why})"),
                    None if o.why.is_empty() => format!("{} the {save_name} save ({total}{covered})", if saved { "makes" } else { "fails" }),
                    None => format!("{} the {save_name} save ({total}; {}{covered})", if saved { "makes" } else { "fails" }, o.why.join(", ")),
                };
                // the hold is put once the caster's concentration is settled
                if let (false, Some(h)) = (saved, &hold) {
                    failed.push((t.clone(), h.clone()));
                }
                let effect = crate::asks::AskEffect { spell_on: None, ..effect };
                // Legendary Resistance: the DM may turn it into a success
                let offered = !saved && self.offer_legendary(t, &effect, hold.as_ref().map(|h| h.spell.as_str()).unwrap_or(""));
                let again = !saved && o.auto_fail.is_none() && self.offer_reroll(t, &effect, hold.as_ref().map(|h| h.spell.as_str()).unwrap_or(""), &ability, by.dc);
                let mut line = self.save_lands(t, &effect, saved, &format!("{tname} {how}"));
                if again {
                    line.push_str(" · it can roll the save again");
                }
                if offered {
                    line.push_str(" · Legendary Resistance can make it a success (the DM chooses)");
                }
                if self.pc_of(t).is_none() {
                    let caster = by.combatant.clone().unwrap_or_default();
                    line.push_str(&self.creature_save_fires(t, saved, &caster));
                }
                total_damage += if saved { effect.save_damage } else { effect.fail_damage };
                any_hit = Some(any_hit.unwrap_or(false) || !saved);
                hits.push((t.clone(), !saved));
                parts.push(line);
            }
        } else if !damage.is_empty() {
            self.rng.about(damage_about.clone());
            let mut amount = expr::roll(&damage, &env, &mut self.rng).map_err(|e| format!("damage '{damage}': {e}"))?.int().max(0) as i32;
            if targets.is_empty() {
                parts.push(format!("{amount} {}", spell.damage_type));
            }
            for (i, t) in targets.iter().enumerate() {
                let (tname, _) = self.target_name(t)?;
                // each dart has its own dice
                if darts.is_some() && i > 0 {
                    self.rng.about(damage_about.clone());
                    amount = expr::roll(&damage, &env, &mut self.rng).map_err(|e| format!("damage '{damage}': {e}"))?.int().max(0) as i32;
                }
                if apply {
                    let (_, note) = self.deal_damage(t, amount, &spell.damage_type);
                    parts.push(format!("{tname} takes {amount} {}{note}", spell.damage_type));
                } else {
                    parts.push(format!("{tname} takes {amount} {} (the DM applies it)", spell.damage_type));
                }
                total_damage += amount;
            }
        } else if !targets.is_empty() {
            let names: Vec<String> = targets.iter().filter_map(|t| self.campaign.encounter.find(t).map(|c| c.name.clone())).collect();
            parts.push(format!("on {}", names.join(", ")));
        }

        // healed, hurt without a roll, blessed: it takes hold on everyone
        if hits.is_empty() {
            hits = targets.iter().map(|t| (t.clone(), true)).collect();
        }
        // what it leaves on them: on a failed save (above), or on each one it
        // reached (a hit, a blessing)
        let mut holds = Vec::new();
        if let Some(hold) = hold.filter(|_| spell.save.trim().is_empty()) {
            for (t, took) in &hits {
                if *took {
                    holds.push((t.clone(), hold.clone()));
                }
            }
        }
        holds.extend(failed);
        // False Life: temporary hit points
        if !spell.temp_hp.trim().is_empty() {
            for (t, took) in hits.iter().filter(|(_, took)| *took) {
                let _ = took;
                self.rng.about(format!("{}: temporary hit points", spell.name));
                let n = expr::roll(&spell.temp_hp, &env, &mut self.rng).map_err(|e| format!("temporary hit points '{}': {e}", spell.temp_hp))?.int().max(0) as i32;
                let (tname, _) = self.target_name(t)?;
                if self.gain_temp_hp(t, n) {
                    parts.push(format!("{tname} has {n} temporary hit points"));
                } else {
                    parts.push(format!("{tname} keeps the temporary hit points they have ({n} is no more)"));
                }
            }
        }
        // Light: what it touches shines, with whoever carries it (the caster, with no one named)
        if let (Some((bright, dim)), true) = (crate::sight::glow_of(spell), apply) {
            if let Some(on) = targets.first().cloned().or_else(|| by.combatant.clone()) {
                let e = crate::model::SpellOn { spell: spell.id.clone(), name: spell.name.clone(), by: by.combatant.clone().unwrap_or_default(), rounds_left: crate::spellfx::rounds(spell), rules: vec![format!("{}{bright} {dim}", crate::sight::GLOW)], ..Default::default() };
                self.put_effect(&on, e);
                parts.push(format!("{} carries its light: bright for {bright} ft, dim to {dim} ft", self.who_is(&on)));
            }
        }
        Ok(Resolved { parts, damage: total_damage, any_hit, hits, holds })
    }

    /// Say whose turn it is now.
    pub fn announce_turn(&mut self) {
        let e = &self.campaign.encounter;
        if !e.active {
            return;
        }
        let who = match e.current() {
            Some(c) if c.visible => c.name.clone(),
            _ => "the DM".to_string(),
        };
        let round = e.round;
        self.campaign.say("", format!("Round {round} · {who}'s turn"), "turn");
    }

    /// Start the fight: sort by initiative, round 1.
    pub fn start_encounter(&mut self) {
        self.campaign.encounter.start();
        self.fresh_lairs();
        self.fresh_turn();
        self.campaign.say("", "Roll for initiative! The fight begins.", "turn");
        self.announce_turn();
        self.touch();
    }

    /// Move to the next combatant that can still act.
    pub fn next_turn(&mut self) {
        // a spell still waiting to be countered goes through
        if self.held_cast.is_some() {
            self.release_cast(false);
        }
        self.tidy_fight();
        // the end of this one's turn: a save against what holds it
        if let Some(now) = self.campaign.encounter.current().filter(|_| self.campaign.encounter.active).map(|c| c.id.clone()) {
            self.repeat_saves(&now);
            self.swallow_turn_end(&now);
            self.order_ends(&now);
            self.turn_end_effects(&now);
            self.turn_triggers(&now, "turn_end");
            self.condition_turn_end(&now);
            self.rage_turn_end(&now);
            // a spell area that acts at the end of a turn (Wall of Fire)
            self.areas_at_turn(&now, false);
            if let Some(c) = self.campaign.encounter.find_mut(&now).filter(|c| c.surprised) {
                c.surprised = false;
                c.reaction_used = false;
            }
        }
        let n = self.campaign.encounter.combatants.len();
        // Thief's Reflexes: a second turn in the first round, at their initiative less 10
        if let Some(next) = self.campaign.encounter.resume.take() {
            // that turn is over: the round goes on from where it was
            self.campaign.encounter.turn = next.clamp(1, n.max(1)) - 1;
        } else if let Some(thief) = self.second_turn_due() {
            let e = &mut self.campaign.encounter;
            e.resume = Some(e.turn + 1);
            e.turn = thief;
            e.combatants[thief].second_turn = true;
            self.fresh_turn();
            let name = self.campaign.encounter.combatants[thief].name.clone();
            self.campaign.say(&name, "takes a second turn this round (Thief's Reflexes)", "turn");
            self.announce_turn();
            self.touch();
            return;
        }
        for _ in 0..n.max(1) {
            self.campaign.encounter.next_turn();
            self.spell_rounds(false);
            // the dead creatures are skipped; a dying character still rolls death saves
            let skip = self.campaign.encounter.current().map(|c| (c.is_down() && !matches!(c.kind, CombatantKind::Pc { .. }) && !self.sidekick_dying(&c.id) && !self.regenerates_from_zero(&c.id)) || self.lair_rests(c)).unwrap_or(false);
            if !skip {
                break;
            }
        }
        self.fresh_turn();
        self.announce_turn();
        self.touch();
        self.skip_ridden();
    }

    /// Back to the turn before, for one ended by mistake.
    pub fn prev_turn(&mut self) {
        self.spell_rounds(true);
        self.campaign.encounter.prev_turn();
        self.touch();
    }

    /// A player says their turn is over.
    pub fn end_turn(&mut self, character_id: &str) -> Result<(), String> {
        if !self.campaign.encounter.active {
            return Err("no fight is running".into());
        }
        let now = self.campaign.encounter.current();
        let mine = matches!(now.map(|c| &c.kind), Some(CombatantKind::Pc { id }) if id == character_id);
        if !mine && now.and_then(|c| self.run_by(&c.id)).as_deref() != Some(character_id) {
            return Err("it is not your turn".into());
        }
        self.next_turn();
        Ok(())
    }

    /// A short or long rest for one character.
    pub fn rest(&mut self, character_id: &str, long: bool) -> Result<(), String> {
        if self.campaign.encounter.active && self.pc_combatant(character_id).is_some() {
            return Err("no resting in the middle of a fight: end the fight first".into());
        }
        // hours in a beast's shape go by first: a long rest heals the shape they end in
        if self.campaign.character(character_id).is_some_and(|c| !c.is_dead() && (!long || c.hp.current > 0)) {
            if let Some(l) = self.rest_in_shape(character_id, long) {
                self.campaign.log(l);
            }
        }
        let sheet = self.sheet(character_id).ok_or("no such character")?;
        // what stops healing for longer than the rest (a mummy's rot)
        let hours = if long { 4800 } else { 600 };
        let sick = self.campaign.character(character_id).is_some_and(|c| c.spell_effects.iter().any(|e| e.rounds_left.is_none_or(|n| n > hours) && (e.has_rule(crate::lingering::NO_HEALING) || e.has_rule(crate::lingering::ONLY_MAGIC_HEALS))));
        let ch = self.campaign.character_mut(character_id).ok_or("no such character")?;
        if ch.is_dead() {
            return Err(format!("{} is dead. Resting won't bring them back; that takes magic such as revivify or raise dead.", ch.name));
        }
        if long && ch.hp.current <= 0 {
            return Err(format!("{} needs at least 1 hit point to benefit from a long rest.", ch.name));
        }
        if long {
            if !sick {
                ch.hp.current = sheet.hp_max;
            }
            ch.hp.temp = 0;
            ch.spells.slots_used.clear();
            ch.spells.pact_slots_used = 0;
            ch.death_saves = Default::default();
            ch.spells.extra_slots.clear();
            ch.uses.clear();
            ch.hp.max_lost = 0;
            ch.exhaustion = ch.exhaustion.saturating_sub(1);
            ch.divine_wait = ch.divine_wait.saturating_sub(1);
            ch.conditions.retain(|c| c != "concentrating" && c != "unconscious");
            // half of all hit dice come back, the biggest pool first
            let mut back = (sheet.level / 2).max(1);
            for (_, used) in ch.hp.hit_dice_used.iter_mut().rev() {
                let n = back.min(*used);
                *used -= n;
                back -= n;
            }
        } else {
            ch.spells.pact_slots_used = 0;
            let mut short: Vec<String> = sheet.features.iter().filter(|f| f.recharge.replace(' ', "_").to_lowercase().contains("short")).map(|f| f.name.clone()).collect();
            // Font of Inspiration: Bardic Inspiration comes back on a short rest too
            if sheet.features.iter().any(|f| f.name == "Font of Inspiration") {
                short.push("Bardic Inspiration".into());
            }
            ch.uses.retain(|k, _| !short.contains(k));
            // Sorcerous Restoration: 4 sorcery points back
            if sheet.features.iter().any(|f| f.name == "Sorcerous Restoration") {
                if let Some(n) = ch.uses.get_mut("Font of Magic") {
                    *n = n.saturating_sub(4);
                }
            }
            // Relentless Rage starts again at DC 10 after any rest
            ch.uses.remove("Relentless Rage");
        }
        // a rage lasts a minute: no rest keeps it (a frenzy leaves its exhaustion)
        ch.conditions.retain(|c| c != "raging");
        if ch.conditions.iter().any(|c| c == "frenzied") {
            ch.conditions.retain(|c| c != "frenzied");
            ch.exhaustion = (ch.exhaustion + 1).min(6);
        }
        // nor a Bardic Inspiration die (ten minutes)
        ch.inspired = None;
        // a new rest, a new Song of Rest
        ch.song_heard = false;
        let name = ch.name.clone();
        self.spells_after_rest(character_id, long);
        // a long rest counts as a dawn: charges come back
        if long {
            self.dawn_for(character_id);
        }
        self.companions_rest(character_id, long);
        self.sync_combatant_from_pc(character_id);
        // a rest variant says how long it took
        let took = self.rest_variant().map(|v| if long { v.long.clone() } else { v.short.clone() }).filter(|t| !t.is_empty()).map(|t| format!(" ({t})")).unwrap_or_default();
        self.campaign.say(&name, if long { format!("finishes a long rest{took}") } else { format!("takes a short rest{took}") }, "rest");
        self.touch();
        Ok(())
    }

    /// Spend one hit die during a short rest: roll it, add Constitution.
    pub fn spend_hit_die(&mut self, character_id: &str, die: &str) -> Result<ActionResult, String> {
        if self.campaign.encounter.active && self.pc_combatant(character_id).is_some() {
            return Err("hit dice are spent in a short rest, not in the middle of a fight".into());
        }
        if let Some(why) = self.cant_heal(&self.pc_combatant(character_id).unwrap_or_else(|| character_id.to_string()), false) {
            return Err(format!("you can't regain hit points this way ({why})"));
        }
        let sheet = self.sheet(character_id).ok_or("no such character")?;
        let have = sheet.hit_dice.get(die).copied().ok_or("no such hit die")?;
        let sides: u32 = die.trim_start_matches('d').parse().map_err(|_| "no such hit die")?;
        self.rng.about(format!("{}: hit die", sheet.name));
        let roll = self.rng.roll_die(sides) as i32;
        let con = sheet.abilities.modifier("con");
        // a bard's Song of Rest: its die once a rest, on top of the hit dice
        let heard = self.campaign.character(character_id).is_some_and(|c| c.song_heard);
        let song = if heard || self.campaign.encounter.active { None } else { self.song_of_rest() };
        let sung = match &song {
            Some((bard, die)) => {
                self.rng.about(format!("{}: Song of Rest from {bard} ({die})", sheet.name));
                self.rng.roll_die(die.trim_start_matches('d').parse().unwrap_or(6)) as i32
            }
            None => 0,
        };
        let ch = self.campaign.character_mut(character_id).ok_or("no such character")?;
        if ch.is_dead() {
            return Err(format!("{} is dead and can't spend hit dice", ch.name));
        }
        // dying: no rest to spend them in. Stable at 0, they come to with the hit points
        if ch.hp.current <= 0 && !ch.conditions.iter().any(|c| c == "stable") {
            return Err(format!("{} is dying and can't spend hit dice", ch.name));
        }
        let used = ch.hp.hit_dice_used.entry(die.to_string()).or_insert(0);
        if *used >= have {
            return Err(format!("no {die} hit dice left"));
        }
        *used += 1;
        if song.is_some() {
            ch.song_heard = true;
        }
        let gain = (roll + con).max(0) + sung;
        let before = ch.hp.current;
        ch.hp.current = (ch.hp.current + gain).min(sheet.hp_max);
        let got = ch.hp.current - before;
        if before <= 0 && got > 0 {
            revive(ch, got);
        }
        let name = ch.name.clone();
        let sang = song.as_ref().map(|(bard, _)| format!(" + {sung} ({bard}'s Song of Rest)")).unwrap_or_default();
        let text = format!("spends a hit die: {roll} {}{sang} = {gain}, regains {got} hit points", expr::fmt_bonus(con as i64));
        self.sync_combatant_from_pc(character_id);
        self.campaign.say(&name, text.clone(), "rest");
        self.touch();
        Ok(ActionResult { text, hit: None, total: gain as i64, damage: 0 })
    }

    /// A dying character's death saving throw.
    pub fn death_save(&mut self, character_id: &str) -> Result<ActionResult, String> {
        // one a turn, at the start of theirs, while a fight is on
        if self.campaign.encounter.active {
            if let Some(c) = self.pc_combatant(character_id).and_then(|cid| self.campaign.encounter.find(&cid)) {
                if self.campaign.encounter.current().is_some_and(|now| now.id != c.id) {
                    return Err("a death save is rolled at the start of your own turn".into());
                }
                if c.death_saved && self.campaign.character(character_id).is_some_and(|ch| ch.hp.current <= 0 && !ch.is_dead()) {
                    return Err("you have rolled this turn's death save".into());
                }
            }
        }
        let who = self.campaign.character(character_id).map(|c| c.name.clone()).unwrap_or_default();
        self.rng.about(format!("{who}: death save"));
        let d = self.rng.roll_die(20) as i32;
        let hide = self.hides_death_saves(character_id);
        let ch = self.campaign.character_mut(character_id).ok_or("no such character")?;
        if ch.hp.current > 0 {
            return Err("only a character at 0 hit points rolls death saves".into());
        }
        // refusing the roll would give it away, so it just changes nothing
        let over = if ch.is_dead() { "is already dead" } else { "is already stable" };
        if hide && (ch.is_dead() || ch.conditions.iter().any(|c| c == "stable")) {
            let name = ch.name.clone();
            return Ok(self.secret_death_save(&name, format!("death save: no effect, {name} {over}")));
        }
        if ch.is_dead() {
            return Err(format!("{} has already died", ch.name));
        }
        if ch.conditions.iter().any(|c| c == "stable") {
            return Err(format!("{} is stable and rolls no more death saves", ch.name));
        }
        let mut text = format!("death save: {d}");
        let at;
        if d == 20 {
            at = Moment::Twenty;
            ch.hp.current = 1;
            ch.death_saves = Default::default();
            ch.conditions.retain(|c| c != "unconscious" && c != "stable");
            text.push_str(" · awake again with 1 hit point!");
        } else if d >= 10 {
            ch.death_saves.successes += 1;
            at = if ch.death_saves.successes >= 3 { Moment::Stable } else { Moment::Success(ch.death_saves.successes) };
            if ch.death_saves.successes >= 3 {
                ch.death_saves = Default::default();
                if !ch.conditions.iter().any(|c| c == "stable") {
                    ch.conditions.push("stable".into());
                }
                text.push_str(" · success, and now stable");
            } else {
                text.push_str(&format!(" · success ({} of 3)", ch.death_saves.successes));
            }
        } else {
            ch.death_saves.failures += if d == 1 { 2 } else { 1 };
            at = if ch.death_saves.failures >= 3 { Moment::Dead } else { Moment::Failure(ch.death_saves.failures) };
            if ch.death_saves.failures >= 3 {
                ch.death_saves.failures = 3;
                text.push_str(" · failure. They die.");
            } else {
                text.push_str(&format!(" · failure ({} of 3)", ch.death_saves.failures));
            }
        }
        let name = ch.name.clone();
        self.sync_combatant_from_pc(character_id);
        if let Some(c) = self.pc_combatant(character_id).and_then(|cid| self.campaign.encounter.find_mut(&cid)) {
            c.death_saved = true;
            if d == 20 {
                c.conditions.retain(|x| x != "unconscious" && x != "stable");
            }
        }
        // back on their feet is there for all to see
        if hide && d != 20 {
            let r = self.secret_death_save(&name, text);
            self.play_death_scene(character_id, at);
            self.touch();
            return Ok(r);
        }
        self.campaign.say(&name, text.clone(), "roll");
        self.play_death_scene(character_id, at);
        self.touch();
        Ok(ActionResult { text, hit: Some(d >= 10), total: d as i64, damage: 0 })
    }

    /// A death save the players only hear was rolled; `full` is for the DM.
    fn secret_death_save(&mut self, name: &str, full: String) -> ActionResult {
        self.campaign.say_both(name, "rolls a death save".into(), full, "roll");
        self.touch();
        ActionResult { text: "Death save rolled. Only your DM knows how it went.".into(), ..Default::default() }
    }

    /// The player of this character isn't told how its death saves go (until
    /// the DM marks it dead).
    pub fn hides_death_saves(&self, character_id: &str) -> bool {
        self.campaign.settings.hide_death_saves && self.campaign.character(character_id).is_some_and(|c| !c.conditions.iter().any(|x| x == DEAD))
    }

    /// The conditions of someone, as players may know them.
    pub fn player_conditions(&self, conditions: &[String]) -> Vec<String> {
        conditions.iter().filter(|c| !self.campaign.settings.hide_death_saves || *c != "stable").cloned().collect()
    }

    /// A character as its player may see it.
    pub fn player_character(&self, ch: &Character) -> Character {
        let mut c = ch.player_view();
        if self.hides_death_saves(&c.id) {
            c.death_saves = Default::default();
            c.conditions = self.player_conditions(&c.conditions);
        }
        c
    }

    /// A character's sheet as its player may see it.
    pub fn player_sheet(&self, character_id: &str) -> Option<crate::sheet::Sheet> {
        let mut s = self.sheet(character_id)?.player_view();
        if self.hides_death_saves(character_id) {
            s.death_saves = Default::default();
            s.conditions = self.player_conditions(&s.conditions);
        }
        Some(s)
    }

    /// Whoever has hit points again is done with death saves, however they
    /// got them: the next time they go down the count starts afresh.
    pub(crate) fn settle_death_saves(&mut self) {
        for c in self.campaign.characters.iter_mut().filter(|c| c.hp.current > 0) {
            c.death_saves = Default::default();
            c.conditions.retain(|x| x != "stable");
        }
        for c in self.campaign.encounter.combatants.iter_mut().filter(|c| c.hp > 0) {
            c.conditions.retain(|x| x != "stable");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dice_multiply() {
        assert_eq!(mul_dice("1d8 + 3", 2), "2d8 + 3");
        assert_eq!(mul_dice("d10", 3), "3d10");
        assert_eq!(mul_dice("2d6 + 1d4 + mod", 2), "4d6 + 2d4 + mod");
        assert_eq!(mul_dice("8d6", 1), "8d6");
        assert_eq!(max_dice("2d6 + 1d4 + 3"), 16);
        assert_eq!(max_dice("d10 + str_mod"), 10);
        assert_eq!(crit_dice("1d8 + 3", true), "1d8 + 3 + 8");
        assert_eq!(crit_dice("1d8 + 3", false), "2d8 + 3");
        assert_eq!(crit_dice("5", true), "5");
        assert_eq!(cantrip_dice(1), 1);
        assert_eq!(cantrip_dice(5), 2);
        assert_eq!(cantrip_dice(17), 4);
    }

    fn world() -> World {
        let mut w = World::default();
        w.rng = crate::Rng::seeded(7);
        w.library.insert(
            Entry::Class(Class {
                id: "wizard".into(),
                name: "Wizard".into(),
                hit_die: 6,
                spellcasting: Some(Spellcasting { ability: "int".into(), progression: "full".into(), prepared: "max(1, int_mod + class.wizard.level)".into(), cantrips_known: vec![3; 20], spellbook_start: 6, spellbook_per_level: 2, ..Default::default() }),
                ..Default::default()
            }),
            None,
        );
        w.library.insert(Entry::Class(Class { id: "cleric".into(), name: "Cleric".into(), hit_die: 8, spellcasting: Some(Spellcasting { ability: "wis".into(), progression: "full".into(), prepared: "max(1, wis_mod + class.cleric.level)".into(), cantrips_known: vec![3; 20], ..Default::default() }), ..Default::default() }), None);
        let spell = |id: &str, level: u32, class: &str| Spell { id: id.into(), name: id.into(), level, classes: vec![class.into()], ..Default::default() };
        w.library.insert(Entry::Spell(Spell { attack: true, damage: "1d10".into(), damage_type: "fire".into(), ..spell("fire_bolt", 0, "wizard") }), None);
        w.library.insert(Entry::Spell(Spell { damage: "3d4 + 3".into(), damage_type: "force".into(), upcast: "1d4 + 1".into(), ..spell("magic_missile", 1, "wizard") }), None);
        w.library.insert(Entry::Spell(Spell { save: "dex".into(), save_half: true, damage: "8d6".into(), damage_type: "fire".into(), upcast: "1d6".into(), ..spell("fireball", 3, "wizard") }), None);
        w.library.insert(Entry::Spell(Spell { heal: "1d8 + mod".into(), upcast: "1d8".into(), ..spell("cure_wounds", 1, "cleric") }), None);
        w.library.insert(Entry::Spell(spell("bless", 1, "cleric")), None);
        w.library.insert(Entry::Creature(Creature { id: "troll".into(), name: "Troll".into(), ac: 5, hp: 60, damage_resistances: vec!["force".into()], actions: vec![Feature { name: "Claw".into(), attack: Some(Attack { to_hit: 30, damage: "2d6 + 4".into(), damage_type: "slashing".into(), ..Default::default() }), ..Default::default() }], ..Default::default() }), None);
        let mut wiz = Character::new("wiz", "Wiz");
        wiz.classes = vec![ClassLevel { class: "wizard".into(), level: 5, ..Default::default() }];
        wiz.base_abilities.set("int", 16);
        wiz.hp.current = 20;
        let mut cle = Character::new("cle", "Cle");
        cle.classes = vec![ClassLevel { class: "cleric".into(), level: 1, ..Default::default() }];
        cle.base_abilities.set("wis", 16);
        cle.hp.current = 3;
        w.campaign.characters = vec![wiz, cle];
        for id in ["wiz", "cle"] {
            let c = w.combatant_from_character(id).unwrap();
            w.campaign.encounter.combatants.push(c);
        }
        let mut t = w.combatant_from_creature("troll", None).unwrap();
        t.visible = true;
        w.campaign.encounter.combatants.push(t);
        for c in &mut w.campaign.encounter.combatants {
            c.visible = true;
        }
        w
    }

    #[test]
    fn range_walls_conditions_and_movement() {
        use crate::grid::Pos;
        let mut w = world();
        let mut m = MapState::new("Hall", 30, 3);
        m.cells = vec![".".repeat(30); 3];
        w.campaign.map = m;
        let put = |w: &mut World, id: &str, x: i32| w.campaign.encounter.find_mut(id).unwrap().pos = Some(Pos::new(x, 1));
        put(&mut w, "wiz", 1);
        put(&mut w, "troll", 2);
        put(&mut w, "cle", 28);
        // fists reach the troll next to her, and nothing further
        assert!(w.pc_attack("wiz", 0, "troll", RollMode::Normal).is_ok());
        put(&mut w, "troll", 8);
        let no = w.pc_attack("wiz", 0, "troll", RollMode::Normal).unwrap_err();
        assert!(no.contains("35 ft away") && no.contains("5 ft"), "{no}");
        // a thrown dagger: fine at 20, disadvantage to 60, impossible beyond
        let dagger = Reach::parse("reach 5 ft. or range 20/60 ft.");
        let (mode, note, _) = w.engage("wiz", "troll", &dagger, "Dagger", true, RollMode::Normal).unwrap();
        assert_eq!(mode, RollMode::Disadvantage);
        assert!(note.contains("long range"), "{note}");
        let (mode, _, _) = w.engage("wiz", "troll", &dagger, "Dagger", true, RollMode::Advantage).unwrap();
        assert_eq!(mode, RollMode::Normal, "advantage and disadvantage cancel");
        put(&mut w, "troll", 20);
        assert!(w.engage("wiz", "troll", &dagger, "Dagger", true, RollMode::Normal).is_err());
        // a bow with an enemy in her face
        let bow = Reach::parse("range 80/320 ft.");
        put(&mut w, "troll", 2);
        let (mode, note, _) = w.engage("wiz", "troll", &bow, "Longbow", true, RollMode::Normal).unwrap();
        assert_eq!(mode, RollMode::Disadvantage);
        assert!(note.contains("enemy within 5 ft"), "{note}");
        // conditions: a restrained target is easier, a prone one far away harder
        put(&mut w, "troll", 8);
        w.campaign.encounter.find_mut("troll").unwrap().conditions = vec!["restrained".into()];
        assert_eq!(w.engage("wiz", "troll", &bow, "Longbow", true, RollMode::Normal).unwrap().0, RollMode::Advantage);
        w.campaign.encounter.find_mut("troll").unwrap().conditions = vec!["prone".into()];
        assert_eq!(w.engage("wiz", "troll", &bow, "Longbow", true, RollMode::Normal).unwrap().0, RollMode::Disadvantage);
        put(&mut w, "troll", 2);
        w.campaign.encounter.find_mut("troll").unwrap().conditions = vec!["paralyzed".into()];
        let (mode, _, crit) = w.engage("wiz", "troll", &Reach::melee(5), "Fist", true, RollMode::Normal).unwrap();
        assert!(mode == RollMode::Advantage && crit, "a hit on a paralyzed creature next to you is a critical");
        w.campaign.encounter.find_mut("troll").unwrap().conditions.clear();
        // a wall between them stops arrows and spells alike
        put(&mut w, "troll", 8);
        w.campaign.map.walls.push(Wall { x1: 5.0, y1: 0.0, x2: 5.0, y2: 3.0, ..Default::default() });
        assert!(w.engage("wiz", "troll", &bow, "Longbow", true, RollMode::Normal).unwrap_err().contains("no clear line"));
        w.campaign.map.walls.clear();
        // spells: touch needs to be next to the friend, and no slot is lost finding out
        w.campaign.character_mut("cle").unwrap().spells.prepared = vec!["cure_wounds".into()];
        w.library.spells.get_mut("cure_wounds").unwrap().range = "Touch".into();
        assert!(w.pc_cast("cle", "cure_wounds", 1, &["wiz".into()], RollMode::Normal).unwrap_err().contains("ft away"));
        assert!(w.campaign.character("cle").unwrap().spells.slots_used.iter().all(|u| *u == 0));
        assert_eq!(spell_reach(&Spell { range: "150 feet".into(), area: Some(Area { shape: "sphere".into(), size: 20, width: None }), ..Default::default() }, 100).long, 170);
        assert_eq!(spell_reach(&Spell { range: "120 feet".into(), ..Default::default() }, 200).normal, 240);
        // someone who cannot act cannot attack
        w.campaign.encounter.find_mut("wiz").unwrap().conditions = vec!["stunned".into()];
        assert!(w.pc_attack("wiz", 0, "troll", RollMode::Normal).unwrap_err().contains("stunned"));
        w.campaign.encounter.find_mut("wiz").unwrap().conditions.clear();
        // turning the rule off hands it back to the DM
        w.campaign.settings.enforce_range = false;
        assert!(w.pc_attack("wiz", 0, "troll", RollMode::Normal).is_ok());
        w.campaign.settings.enforce_range = true;

        // ---- movement: speed per turn, twice with a dash, none while held
        for c in &mut w.campaign.encounter.combatants {
            c.initiative = if c.id == "wiz" { 20 } else { 1 };
        }
        w.start_encounter();
        let speed = w.move_budget("wiz").unwrap();
        assert!(speed >= 25, "{speed}");
        assert!(w.move_budget("troll").is_none(), "not the troll's turn");
        assert!(w.player_walk("troll", Pos::new(9, 1)).is_err());
        let far = 1 + (speed / 5) as i32 + 1;
        assert!(w.player_walk("wiz", Pos::new(far, 0)).unwrap_err().contains("movement left"));
        assert_eq!(w.player_walk("wiz", Pos::new(far - 1, 0)).unwrap(), speed);
        assert_eq!(w.move_budget("wiz"), Some(0));
        assert!(w.player_walk("wiz", Pos::new(far, 0)).is_err());
        w.dash("wiz").unwrap();
        assert_eq!(w.move_budget("wiz"), Some(speed));
        assert!(w.dash("wiz").is_err());
        w.campaign.encounter.find_mut("wiz").unwrap().conditions = vec!["grappled".into()];
        assert_eq!(w.move_budget("wiz"), Some(0));
        w.next_turn();
        assert_eq!(w.campaign.encounter.find("wiz").unwrap().dashed, true, "kept until her next turn starts");
    }

    #[test]
    fn choosing_spells_follows_the_class() {
        let mut w = world();
        let lib = std::mem::take(&mut w.library);
        let wiz = w.campaign.character_mut("wiz").unwrap();
        assert!(choose_spells(&lib, wiz, &["cure_wounds".into()], false, false).is_err(), "not a wizard spell");
        choose_spells(&lib, wiz, &["fire_bolt".into(), "magic_missile".into(), "fireball".into()], false, false).unwrap();
        assert!(choose_spells(&lib, wiz, &["fire_bolt".into()], true, false).is_err(), "no dropping spells mid-game");
        let cle = w.campaign.character_mut("cle").unwrap();
        assert!(choose_spells(&lib, cle, &["bless".into()], false, false).is_err(), "a cleric prepares, it does not learn");
        let sheet = crate::sheet::derive(cle, &lib);
        assert!(spells_available(&lib, cle, &sheet).contains(&"bless".to_string()));
        assert!(!spells_available(&lib, cle, &sheet).contains(&"fireball".to_string()));
    }

    #[test]
    fn casting_spends_slots_and_hurts() {
        let mut w = world();
        let lib = std::mem::take(&mut w.library);
        choose_spells(&lib, w.campaign.character_mut("wiz").unwrap(), &["fire_bolt".into(), "magic_missile".into(), "fireball".into()], false, false).unwrap();
        w.library = lib;
        assert!(w.pc_cast("wiz", "magic_missile", 1, &["troll".into()], RollMode::Normal).is_err(), "not prepared yet");
        w.campaign.character_mut("wiz").unwrap().spells.prepared = vec!["magic_missile".into(), "fireball".into()];
        let r = w.pc_cast("wiz", "magic_missile", 2, &["troll".into()], RollMode::Normal).unwrap();
        // 4d4 + 4 force, halved by the troll's resistance
        assert!((8..=20).contains(&r.damage), "{r:?}");
        assert!(r.text.contains("resisted"), "{}", r.text);
        let troll_hp = w.campaign.encounter.find("troll").unwrap().hp;
        assert_eq!(troll_hp, 60 - r.damage / 2);
        assert_eq!(w.campaign.character("wiz").unwrap().spells.slots_used[1], 1);
        let r = w.pc_cast("wiz", "fireball", 3, &["troll".into(), "cle".into()], RollMode::Normal).unwrap();
        assert!(r.text.contains("save"), "{}", r.text);
        assert!(w.pc_cast("wiz", "fireball", 4, &[], RollMode::Normal).is_err(), "a level 5 wizard has no level 4 slot");
        // one that needs a creature they can see: refused in the dark, no slot spent
        let sp = Spell { description: "A dart hits a creature that you can see within range.".into(), ..w.library.spells["magic_missile"].clone() };
        w.library.insert(Entry::Spell(sp), None);
        w.campaign.map.darkness = 1.0;
        for (id, x) in [("wiz", 3), ("troll", 5)] {
            w.campaign.encounter.find_mut(id).unwrap().pos = Some(crate::grid::Pos::new(x, 3));
        }
        let e = w.pc_cast("wiz", "magic_missile", 1, &["troll".into()], RollMode::Normal).unwrap_err();
        assert!(e.contains("you can't see") && e.contains("darkness"), "{e}");
        assert_eq!(w.campaign.character("wiz").unwrap().spells.slots_used[0], 0);
        w.campaign.settings.sight_matters = false;
        assert!(w.pc_cast("wiz", "magic_missile", 1, &["troll".into()], RollMode::Normal).is_ok());
        w.campaign.map.darkness = 0.0;
        // cantrip: two dice at level 5, AC 5 is hard to miss
        let r = w.pc_cast("wiz", "fire_bolt", 0, &["troll".into()], RollMode::Advantage).unwrap();
        assert!(r.text.contains("advantage"));
        assert_eq!(w.campaign.table.last().unwrap().who, "Wiz");
    }

    /// Dice typed in by hand (the DM app's Manual): an attack asks for its d20,
    /// then, on a hit, for its damage dice, each saying what it is for.
    #[test]
    fn an_attack_with_dice_typed_in() {
        let mut w = world();
        w.rng.script(vec![12]);
        w.creature_attack("troll", 0, "cle", RollMode::Normal).unwrap();
        let ask = w.rng.end_script().expect("the damage is still to roll");
        assert_eq!((ask.dice(), ask.about.as_str()), ("2d6".to_string(), "Claw against Cle: damage"));
        let mut w = world();
        w.rng.script(vec![12, 9]);
        let r = w.creature_attack("troll", 0, "cle", RollMode::Normal).unwrap();
        assert!(w.rng.end_script().is_none(), "every die typed in");
        assert_eq!((r.total, r.damage), (42, 13), "12 + 30 to hit; 9 + 4 damage");
        // a fireball: its 8d6 as one total, then each target's save
        let mut w = world();
        let lib = std::mem::take(&mut w.library);
        choose_spells(&lib, w.campaign.character_mut("wiz").unwrap(), &["fireball".into()], false, false).unwrap();
        w.library = lib;
        w.campaign.character_mut("wiz").unwrap().spells.prepared = vec!["fireball".into()];
        w.rng.script(vec![30]);
        w.pc_cast("wiz", "fireball", 3, &["troll".into()], RollMode::Normal).unwrap();
        let ask = w.rng.end_script().unwrap();
        assert_eq!((ask.dice(), ask.about.as_str()), ("d20".to_string(), "fireball: Troll's Dexterity save"));
    }

    #[test]
    fn attacks_heal_rest_and_turns() {
        let mut w = world();
        let r = w.creature_attack("troll", 0, "cle", RollMode::Normal).unwrap();
        assert_eq!(r.hit, Some(true));
        assert_eq!(w.campaign.character("cle").unwrap().hp.current, 0, "the sheet follows the token");
        w.campaign.character_mut("cle").unwrap().spells.prepared = vec!["cure_wounds".into()];
        assert!(w.pc_cast("cle", "cure_wounds", 1, &["cle".into()], RollMode::Normal).unwrap_err().contains("down"), "no casting at 0 hit points");
        w.heal("cle", 1);
        w.pc_cast("cle", "cure_wounds", 1, &["cle".into()], RollMode::Normal).unwrap();
        assert!(w.campaign.character("cle").unwrap().hp.current > 0);
        w.rest("cle", true).unwrap();
        let cle = w.campaign.character("cle").unwrap();
        assert!(cle.spells.slots_used.iter().all(|u| *u == 0));
        assert_eq!(cle.hp.current, w.sheet("cle").unwrap().hp_max);

        w.start_encounter();
        let first = w.campaign.encounter.current().unwrap().clone();
        let other = if matches!(&first.kind, CombatantKind::Pc { id } if id == "wiz") { "cle" } else { "wiz" };
        assert!(w.end_turn(other).is_err() || !matches!(first.kind, CombatantKind::Pc { .. }));
        w.next_turn();
        assert!(w.campaign.table.iter().any(|e| e.kind == "turn"));
    }

    #[test]
    fn a_spell_is_put_on_the_map_and_shown_to_who_can_see_it() {
        let mut w = world();
        w.campaign.map = MapState::new("Field", 80, 40);
        w.campaign.settings.enforce_range = true;
        let ball = w.library.spells.get_mut("fireball").unwrap();
        ball.range = "150 feet".into();
        ball.area = Some(Area { shape: "sphere".into(), size: 20, width: None });
        w.library.spells.get_mut("fire_bolt").unwrap().range = "120 feet".into();
        let ch = w.campaign.character_mut("wiz").unwrap();
        ch.spells.prepared = vec!["fireball".into()];
        ch.spells.known = vec!["fireball".into(), "fire_bolt".into()];
        let (wiz, troll) = (crate::grid::Pos::new(5, 5), crate::grid::Pos::new(15, 5));
        w.campaign.encounter.find_mut("wiz").unwrap().pos = Some(wiz);
        w.campaign.encounter.find_mut("troll").unwrap().pos = Some(troll);
        let slots = |w: &World| w.campaign.character("wiz").unwrap().spells.slots_used.get(2).copied().unwrap_or(0);
        // too far: nothing is spent
        let far = Aim { x: wiz.x + 60, y: wiz.y, angle: 0.0, way: 0 };
        assert!(w.pc_cast_at("wiz", "fireball", 3, &[], Some(&far), RollMode::Normal).unwrap_err().contains("ft away"));
        // someone outside the area can't be caught in it
        let off = Aim { x: troll.x + 8, y: troll.y, angle: 0.0, way: 0 };
        assert!(w.pc_cast_at("wiz", "fireball", 3, &["troll".into()], Some(&off), RollMode::Normal).unwrap_err().contains("not in the spell's area"));
        assert_eq!(slots(&w), 0);
        let on = Aim { x: troll.x, y: troll.y, angle: 0.0, way: 0 };
        w.pc_cast_at("wiz", "fireball", 3, &["troll".into()], Some(&on), RollMode::Normal).unwrap();
        assert_eq!(slots(&w), 1);
        let dm = w.map_view(&crate::view::Viewer::Dm).effects;
        assert_eq!(dm.len(), 1);
        assert_eq!((dm[0].spell.as_str(), dm[0].look.as_str(), dm[0].hits.len()), ("fireball", "fire", 1));
        assert!(dm[0].from.is_some() && dm[0].cells.contains(&troll));
        // a creature the players can't see casts: they see the blast, not where it came from
        w.campaign.encounter.find_mut("troll").unwrap().visible = false;
        let r = w.creature_cast("troll", "fireball", 3, &["wiz".into()], Some(&Aim { x: wiz.x, y: wiz.y, angle: 0.0, way: 0 }), RollMode::Normal, 15, 7).unwrap();
        assert!(r.text.contains("Dexterity save"), "{}", r.text);
        assert_eq!(w.campaign.table.last().unwrap().who, "Something unseen");
        let seen = w.map_view(&crate::view::Viewer::Character("wiz".into())).effects;
        assert_eq!(seen.len(), 2);
        assert!(seen[1].seq > seen[0].seq);
        assert!(seen[1].from.is_none() && !seen[1].picture && seen[1].hits.len() == 1);
        assert!(seen[0].hits.is_empty(), "the troll is hidden now");
        // a blast over the hidden troll is the DM's to know about
        w.campaign.character_mut("wiz").unwrap().hp.current = 20;
        w.sync_combatant_from_pc("wiz");
        w.pc_cast_at("wiz", "fireball", 3, &[], Some(&on), RollMode::Normal).unwrap();
        assert!(w.campaign.log.iter().any(|l| l.text.contains("cast over")));
        assert!(!w.campaign.table.iter().any(|l| l.text.contains("cast over")));
    }

    #[test]
    fn a_characters_save_waits_for_their_player() {
        let mut w = world();
        let hp = |w: &World, id: &str| w.campaign.encounter.find(id).unwrap().hp;
        let (wiz, troll) = (hp(&w, "wiz"), hp(&w, "troll"));
        let r = w.creature_cast("troll", "fireball", 3, &["wiz".into(), "troll".into()], None, RollMode::Normal, 15, 7).unwrap();
        assert!(r.text.contains("Wiz: a DC 15 Dexterity save, waiting for their roll"), "{}", r.text);
        assert_eq!(hp(&w, "wiz"), wiz, "nothing lands before the player rolls");
        assert!(hp(&w, "troll") < troll, "a creature's save is rolled at once");
        let ask = w.asks_for("wiz")[0].clone();
        assert_eq!((ask.source.as_str(), ask.dc, ask.label.as_str()), ("fireball", Some(15), "Dexterity save"));
        assert_eq!(w.waiting_rolls().len(), 1);
        let half = w.campaign.asks[0].effect.as_ref().unwrap().save_damage;
        // a 20 makes it: half the damage, then
        let r = w.with_dice(&[20], |w| w.answer_ask("wiz", ask.id)).unwrap().unwrap();
        assert!(r.text.contains("fireball: Wiz makes the save"), "{}", r.text);
        assert_eq!(hp(&w, "wiz"), (wiz - half).max(0));
        assert!(w.waiting_rolls().is_empty());
        // paralyzed: no roll to ask for, it fails
        w.campaign.encounter.find_mut("cle").unwrap().conditions.push("paralyzed".into());
        let r = w.creature_cast("troll", "fireball", 3, &["cle".into()], None, RollMode::Normal, 15, 7).unwrap();
        assert!(r.text.contains("Cle fails the Dexterity save (paralyzed)") && w.asks_for("cle").is_empty(), "{}", r.text);
    }

    #[test]
    fn initiative_is_asked_of_the_players() {
        let mut w = world();
        w.roll_initiative(false);
        let troll = w.campaign.encounter.find("troll").unwrap().initiative;
        assert!(troll != 0, "the troll is rolled");
        let ask = w.asks_for("wiz")[0].clone();
        assert_eq!(ask.label, "Initiative");
        w.with_dice(&[17], |w| w.answer_ask("wiz", ask.id)).unwrap().unwrap();
        let bonus = w.sheet("wiz").unwrap().initiative;
        assert_eq!(w.campaign.encounter.find("wiz").unwrap().initiative, 17 + bonus);
    }

    #[test]
    fn a_characters_resistances_count_and_raging_turns_some_on() {
        let mut w = world();
        let grant = |t: &str, note: &str| crate::model::Modifier { target: t.into(), op: crate::model::ModOp::Grant, note: note.into(), ..Default::default() };
        w.campaign.character_mut("wiz").unwrap().modifiers = vec![grant("resistance.fire", ""), grant("resistance.slashing", "while raging"), grant("resistance.cold", "Starry Form")];
        assert_eq!(w.deal_damage("wiz", 6, "fire").0, 3);
        assert_eq!(w.deal_damage("wiz", 4, "slashing").0, 4, "not raging");
        w.campaign.character_mut("wiz").unwrap().conditions.push("raging".into());
        assert_eq!(w.deal_damage("wiz", 4, "slashing").0, 2);
        let (lost, note) = w.deal_damage("wiz", 2, "cold");
        assert!(lost == 2 && note.contains("the DM decides"), "{note}");
        // a short rest ends a rage
        w.rest("wiz", false).unwrap();
        assert!(!w.campaign.character("wiz").unwrap().conditions.contains(&"raging".to_string()));
    }

    #[test]
    fn down_at_zero_and_worn_out_by_exhaustion() {
        let mut w = world();
        let hp = w.campaign.encounter.find("cle").unwrap().hp;
        w.deal_damage("cle", hp, "fire");
        let has = |w: &World, c: &str| w.campaign.character("cle").unwrap().conditions.iter().any(|x| x == c);
        assert!(has(&w, "unconscious") && has(&w, "prone"));
        w.heal("cle", 2);
        assert!(!has(&w, "unconscious") && has(&w, "prone"), "awake, still on the floor");
        let base = w.sheet("wiz").unwrap();
        w.campaign.character_mut("wiz").unwrap().exhaustion = 2;
        assert_eq!(w.sheet("wiz").unwrap().speed, base.speed / 2);
        w.campaign.character_mut("wiz").unwrap().exhaustion = 4;
        assert_eq!(w.sheet("wiz").unwrap().hp_max, base.hp_max / 2);
        w.campaign.character_mut("wiz").unwrap().exhaustion = 5;
        assert_eq!(w.sheet("wiz").unwrap().speed, 0);
        w.campaign.character_mut("wiz").unwrap().exhaustion = 6;
        assert!(w.campaign.character("wiz").unwrap().is_dead());
    }

    #[test]
    fn dying_follows_the_rules() {
        let fails = |w: &World| w.campaign.character("cle").unwrap().death_saves.failures;
        let has = |w: &World, c: &str| w.campaign.character("cle").unwrap().conditions.iter().any(|x| x == c);
        let down = || {
            let mut w = world();
            let hp = w.campaign.encounter.find("cle").unwrap().hp;
            w.deal_damage("cle", hp, "fire");
            w
        };
        // hurt at 0: one failed save, two on a critical hit, dead at three
        let mut w = down();
        assert_eq!(fails(&w), 0);
        w.deal_damage("cle", 1, "fire");
        assert_eq!(fails(&w), 1);
        w.crit_now = true;
        w.deal_damage("cle", 1, "fire");
        w.crit_now = false;
        assert_eq!(fails(&w), 3);
        assert!(w.campaign.character("cle").unwrap().is_dead());
        assert_eq!(w.heal("cle", 5), 0, "healing does nothing for the dead");
        // damage past 0 of the hit point maximum or more kills outright
        let mut w = world();
        let c = w.campaign.encounter.find("cle").unwrap().clone();
        w.deal_damage("cle", c.hp + c.hp_max - 1, "fire");
        assert!(!w.campaign.character("cle").unwrap().is_dead(), "one short of it");
        let mut w = world();
        w.deal_damage("cle", c.hp + c.hp_max, "fire");
        assert!(w.campaign.character("cle").unwrap().is_dead());
        let mut w = down();
        w.deal_damage("cle", c.hp_max, "fire");
        assert!(w.campaign.character("cle").unwrap().is_dead(), "and the same when already at 0");
        // stable: no more death saves, and a hit die brings them round
        let mut w = down();
        w.campaign.character_mut("cle").unwrap().conditions.push("stable".into());
        assert!(w.death_save("cle").unwrap_err().contains("stable"));
        assert!(w.spend_hit_die("cle", "d8").is_ok());
        assert!(w.campaign.character("cle").unwrap().hp.current > 0 && !has(&w, "unconscious") && !has(&w, "stable"));
        // dying: no hit dice
        let mut w = down();
        assert!(w.spend_hit_die("cle", "d8").unwrap_err().contains("dying"));
        // one death save a turn, on their own turn
        w.campaign.encounter.active = true;
        w.campaign.encounter.turn = 0;
        assert!(w.death_save("cle").unwrap_err().contains("your own turn"));
        w.campaign.encounter.turn = 1;
        assert!(w.death_save("cle").is_ok());
        if w.campaign.character("cle").unwrap().hp.current == 0 && !w.campaign.character("cle").unwrap().is_dead() {
            assert!(w.death_save("cle").unwrap_err().contains("this turn"));
        }
        // a 20 wakes them
        for seed in 0..400 {
            let mut w = down();
            w.rng = crate::Rng::seeded(seed);
            if w.death_save("cle").unwrap().total == 20 {
                assert_eq!(w.campaign.character("cle").unwrap().hp.current, 1);
                assert!(!has(&w, "unconscious") && has(&w, "prone"), "awake, still on the floor");
                assert!(!w.campaign.encounter.find("cle").unwrap().conditions.iter().any(|x| x == "unconscious"));
                return;
            }
        }
        panic!("no 20 rolled");
    }

    #[test]
    fn damage_calls_for_a_concentration_save() {
        let mut w = world();
        let hold = |w: &mut World, id: &str, spell: &str| {
            let c = w.campaign.encounter.find_mut(id).unwrap();
            c.concentrating_on = spell.into();
            c.conditions.push("concentrating".into());
        };
        hold(&mut w, "troll", "Fog Cloud");
        hold(&mut w, "wiz", "Hold Person");
        hold(&mut w, "cle", "Bless");
        // a creature's is rolled at once: 24 damage, DC 12, and an 11 fails
        let (_, note) = w.with_dice(&[11], |w| w.deal_damage("troll", 24, "fire")).unwrap();
        assert!(note.contains("11 against DC 12: Fog Cloud ends"), "{note}");
        assert!(w.campaign.encounter.find("troll").unwrap().concentrating_on.is_empty());
        // a character's goes to their player, one save for each hit
        let (_, note) = w.deal_damage("wiz", 4, "fire");
        assert!(note.contains("a DC 10 concentration save, asked of their player"), "{note}");
        w.deal_damage("wiz", 3, "cold");
        let asks = w.asks_for("wiz");
        assert_eq!((asks.len(), asks[0].source.as_str()), (2, "Concentration (Hold Person)"));
        let r = w.with_dice(&[20], |w| w.answer_ask("wiz", asks[0].id)).unwrap().unwrap();
        assert!(r.text.contains("keeps concentrating") && w.campaign.encounter.find("wiz").unwrap().concentrating_on == "Hold Person", "{}", r.text);
        let r = w.with_dice(&[1], |w| w.answer_ask("wiz", asks[1].id)).unwrap().unwrap();
        assert!(r.text.contains("Wiz stops concentrating on Hold Person (failed the save"), "{}", r.text);
        assert!(w.campaign.encounter.find("wiz").unwrap().concentrating_on.is_empty());
        // stunned, the cleric can't hold Bless
        w.campaign.encounter.find_mut("cle").unwrap().conditions.push("stunned".into());
        w.touch();
        assert!(w.campaign.encounter.find("cle").unwrap().concentrating_on.is_empty());
        assert!(w.campaign.log.iter().any(|l| l.text == "Cle stops concentrating on Bless (stunned)"));
    }

    #[test]
    fn a_house_rule_maxes_a_critical_hits_extra_dice() {
        let mut w = world();
        w.campaign.character_mut("wiz").unwrap().hp.current = 40;
        w.sync_combatant_from_pc("wiz");
        // a 20, then the claw's 2d6 rolled once (a total of 7), + 4, + 12 for the extra dice
        w.campaign.settings.crit_max_dice = true;
        let r = w.with_dice(&[20, 7], |w| w.creature_attack("troll", 0, "wiz", RollMode::Normal)).unwrap().unwrap();
        assert_eq!(r.damage, 23, "{}", r.text);
        // the 2014 rule: 4d6 rolled (a total of 4)
        w.campaign.settings.crit_max_dice = false;
        let r = w.with_dice(&[20, 4], |w| w.creature_attack("troll", 0, "wiz", RollMode::Normal)).unwrap().unwrap();
        assert_eq!(r.damage, 8, "{}", r.text);
    }

    #[test]
    fn a_features_dice_roll_with_the_hit() {
        let mut w = world();
        w.campaign.character_mut("wiz").unwrap().modifiers = vec![crate::model::Modifier { target: "damage.melee".into(), op: crate::model::ModOp::Add, value: "1d8".into(), note: "radiant".into(), ..Default::default() }];
        let s = w.sheet("wiz").unwrap();
        let fist = s.attacks.iter().find(|a| a.name == "Unarmed Strike").unwrap();
        assert_eq!(fist.extra_damage.len(), 1);
        let hp = w.campaign.encounter.find("troll").unwrap().hp;
        // an attack roll of 19 hits AC 5; the fist 1, the 1d8 a 6
        let r = w.with_dice(&[19, 6], |w| w.pc_attack("wiz", s.attacks.len() - 1, "troll", RollMode::Normal)).unwrap().unwrap();
        assert!(r.text.contains("+ 6 radiant"), "{}", r.text);
        assert_eq!(w.campaign.encounter.find("troll").unwrap().hp, hp - r.damage);
    }
}

#[cfg(test)]
mod firearm_tests {
    use super::*;

    /// A made-up weapon that holds 3 shots and sprays 2 at a time, and a
    /// made-up explosive.
    fn armed() -> World {
        let mut w = World::default();
        w.rng = crate::Rng::seeded(3);
        let burst = BurstFire { cube: 5, save: "con".into(), dc: 9, shots: 2 };
        let gun = Weapon { damage: "1d4".into(), damage_type: "fire".into(), category: "martial".into(), kind: "ranged".into(), range: "20/40".into(), reload: 3, burst_fire: Some(burst), proficiency: "Odd Guns".into(), ..Default::default() };
        w.library.insert(Entry::Item(Item { id: "zapper".into(), name: "Zapper".into(), kind: "weapon".into(), weapon: Some(gun), ..Default::default() }), None);
        let boom = Explosive { range: 15, radius: 5, save: "dex".into(), dc: 8, damage: "2".into(), damage_type: "thunder".into(), save_half: true, ..Default::default() };
        w.library.insert(Entry::Item(Item { id: "popper".into(), name: "Popper".into(), kind: "consumable".into(), explosive: Some(boom), ..Default::default() }), None);
        w.library.insert(Entry::Creature(Creature { id: "dummy".into(), name: "Dummy".into(), ac: 1, hp: 50, ..Default::default() }), None);
        let mut ch = Character::new("ann", "Ann");
        ch.hp.current = 10;
        ch.inventory = vec![InventoryItem { item: "zapper".into(), qty: 1, equipped: true, ..Default::default() }, InventoryItem { item: "popper".into(), qty: 2, ..Default::default() }];
        w.campaign.characters = vec![ch];
        let mut t = w.combatant_from_creature("dummy", None).unwrap();
        t.visible = true;
        w.campaign.encounter.combatants.push(t);
        w
    }

    #[test]
    fn shots_run_out_and_reload() {
        let mut w = armed();
        let a = w.sheet("ann").unwrap().attacks[0].clone();
        assert_eq!(a.shots, Some((3, 3)));
        // its own proficiency: martial weapons isn't it
        assert!(a.notes.iter().any(|n| n == "not proficient"), "{:?}", a.notes);
        for _ in 0..3 {
            w.pc_attack("ann", 0, "dummy", RollMode::Normal).unwrap();
        }
        let out = w.pc_attack("ann", 0, "dummy", RollMode::Normal).unwrap_err();
        assert!(out.contains("reload"), "{out}");
        assert!(w.pc_burst("ann", 0).is_err());
        w.pc_reload("ann", 0).unwrap();
        assert_eq!(w.sheet("ann").unwrap().attacks[0].shots, Some((3, 3)));
        let b = w.pc_burst("ann", 0).unwrap();
        assert!(b.text.contains("5-foot cube") && b.text.contains("DC 9 CON"), "{}", b.text);
        assert_eq!(w.sheet("ann").unwrap().attacks[0].shots, Some((1, 3)));
        // given the proficiency, it is proficient
        w.campaign.characters[0].modifiers.push(Modifier { target: "proficiency.weapon.odd_guns".into(), op: ModOp::Grant, value: "1".into(), ..Default::default() });
        assert!(!w.sheet("ann").unwrap().attacks[0].notes.iter().any(|n| n == "not proficient"));
    }

    #[test]
    fn explosives_are_used_up() {
        let mut w = armed();
        assert_eq!(w.sheet("ann").unwrap().explosives[0].qty, 2);
        let r = w.pc_explode("ann", "popper").unwrap();
        assert!(r.text.contains("up to 15 feet") && r.text.contains("DC 8 DEX") && r.text.contains("half on a success"), "{}", r.text);
        assert_eq!(r.damage, 2);
        w.pc_explode("ann", "popper").unwrap();
        assert!(w.sheet("ann").unwrap().explosives.is_empty());
        assert!(w.pc_explode("ann", "popper").is_err());
    }

    #[test]
    fn damage_threshold_is_for_vehicles_buildings_and_siege_weapons() {
        let mut w = armed();
        for (id, kind) in [("cart", "vehicle"), ("wall", "building"), ("sling", "siege weapon"), ("ogre", "giant")] {
            w.library.insert(Entry::Creature(Creature { id: id.into(), name: id.into(), kind: kind.into(), hp: 40, threshold: 7, ..Default::default() }), None);
        }
        assert_eq!(w.library.creatures["cart"].damage_threshold(), 7);
        assert_eq!(w.library.creatures["wall"].damage_threshold(), 7);
        assert_eq!(w.library.creatures["sling"].damage_threshold(), 7);
        assert_eq!(w.library.creatures["ogre"].damage_threshold(), 0);
        let mut cart = w.combatant_from_creature("cart", None).unwrap();
        assert_eq!(cart.damage(6), 0);
        assert_eq!(cart.hp, 40);
        assert_eq!(cart.damage(7), 7);
        let mut ogre = w.combatant_from_creature("ogre", None).unwrap();
        assert_eq!(ogre.damage(6), 6);
    }
}

/// A spell that hurts or works against its target: an attack, a save or damage.
fn harmful(spell: &Spell) -> bool {
    spell.attack || !spell.save.is_empty() || !spell.damage.is_empty()
}
