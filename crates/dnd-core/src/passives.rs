//! Class and species features that work on their own in play: Evasion,
//! the paladin's auras, Uncanny Dodge and Deflect Missiles after a hit,
//! Relentless Rage, extra damage once a turn (Divine Strike, Colossus
//! Slayer), Open Hand Technique, Dark One's Blessing, the Life domain's
//! healing, Survivor, Lucky, Reliable Talent and Elusive. A character's
//! dice are still their player's to roll; a creature's are rolled here.

use serde::{Deserialize, Serialize};

use crate::model::{CombatantKind, SpellOn};
use crate::play::ActionResult;
use crate::model::LikeWith;
use crate::sheet::{FeatureLine, Sheet};
use crate::World;

/// The features the app puts into play by name, which a homebrew feature
/// can work like (`works_like = "Evasion"`): the Use buttons, what works on
/// its own in play, Metamagic and the invocations that change a spell.
pub const BUILT_INS: &[&str] = &[
    "Action Surge", "Arcane Recovery", "Aura of Courage", "Aura of Devotion", "Aura of Protection", "Bardic Inspiration", "Beast Spells", "Blessed Healer",
    "Channel Divinity: Sacred Weapon", "Channel Divinity: Turn the Unholy", "Channel Divinity: Turn Undead", "Cleansing Touch", "Colossus Slayer", "Cutting Words",
    "Dark One's Blessing", "Deflect Missiles", "Disciple of Life", "Divine Intervention", "Divine Strike", "Elusive", "Empowered Evocation", "Evasion", "Favored Enemy", "Fiendish Resilience",
    "Font of Magic", "Jack of All Trades", "Ki", "Lay on Hands", "Lucky", "Magic Resistance", "Mindless Rage", "Natural Explorer", "Natural Recovery",
    "Open Hand Technique", "Potent Cantrip", "Purity of Body", "Relentless Rage", "Reliable Talent", "Remarkable Athlete", "Second Wind", "Slow Fall", "Song of Rest",
    "Stunning Strike", "Supreme Healing", "Survivor", "Uncanny Dodge", "Wholeness of Body", "Wild Shape",
    "Agonizing Blast", "Eldritch Spear", "Repelling Blast",
    // (see `class_features`)
    "Stillness of Mind", "Divine Sense", "Eldritch Master", "Empty Body", "Dragon Wings", "Hide in Plain Sight", "One with Shadows", "Frenzy", "Holy Nimbus", "Countercharm", "Tranquility",
    "Dark One's Own Luck", "Peerless Skill", "Quivering Palm", "Intimidating Presence", "Stand Against the Tide", "Draconic Presence", "Primeval Awareness", "Channel Divinity: Preserve Life",
    "Retaliation", "Giant Killer", "Horde Breaker", "Volley", "Whirlwind Attack", "Escape the Horde", "Multiattack Defense", "Protection", "Purity of Spirit", "Feral Senses", "Foe Slayer", "Pact of the Blade", "Pact of the Chain", "Thirsting Blade", "Lifedrinker", "Gaze of Two Minds", "Voice of the Chain Master", "Witch Sight",
    "Nature's Sanctuary", "Superior Inspiration", "Perfect Self", "Indomitable Might", "Vanish", "Land's Stride", "Fast Hands", "Use Magic Device", "Thief's Reflexes", "Overchannel",
    "Hurl Through Hell", "Halfling Nimbleness", "Naturally Stealthy", "Blindsense", "Timeless Body", "Chains of Carceri", "Visions of Distant Realms",
    "Careful Spell", "Distant Spell", "Empowered Spell", "Extended Spell", "Heightened Spell", "Quickened Spell", "Subtle Spell", "Twinned Spell",
];

/// Whether a line is this feature: by its name, as a pick ("Hunter's Prey:
/// Colossus Slayer"), or by working like it.
fn is(f: &FeatureLine, feature: &str) -> bool {
    f.name == feature || f.name.strip_suffix(feature).is_some_and(|p| p.ends_with(": ")) || f.works_like == feature
}

/// The sheet's line for this feature, by name or by working like it.
pub fn line<'a>(sheet: &'a Sheet, feature: &str) -> Option<&'a FeatureLine> {
    // a feat and its own feature may share a name: the one that does something first
    let exact = || sheet.features.iter().filter(|f| f.name == feature);
    exact().find(|f| f.uses.is_some() || f.effect.is_some() || !f.uses_from.is_empty()).or_else(|| exact().next()).or_else(|| sheet.features.iter().find(|f| is(f, feature)))
}

/// Whether a sheet has this feature, or picked it as an option
/// ("Hunter's Prey: Colossus Slayer"), or has one that works like it.
pub fn has(sheet: &Sheet, feature: &str) -> bool {
    sheet.features.iter().any(|f| is(f, feature))
}

/// The built-in a feature of the sheet's works as: what it works like, or
/// its own name.
pub fn like(sheet: &Sheet, name: &str) -> String {
    match sheet.features.iter().find(|f| f.name == name) {
        Some(f) if !f.works_like.is_empty() => f.works_like.clone(),
        // an option picked under its feature ("Pact Boon: Pact of the Blade") is the built-in it names
        _ => match name.split_once(": ") {
            Some((_, option)) if !BUILT_INS.contains(&name) && BUILT_INS.contains(&option) => option.to_string(),
            _ => name.to_string(),
        },
    }
}

/// The numbers of its own a feature that works like `feature` has, if any.
pub fn with(sheet: &Sheet, feature: &str) -> LikeWith {
    line(sheet, feature).and_then(|f| f.works_like_with.clone()).unwrap_or_default()
}

/// The class level a built-in goes by: `class`'s, or that of the class
/// named in the `works_like_with` of the feature working like it.
pub fn level_for(ch: &crate::model::Character, sheet: &Sheet, feature: &str, class: &str) -> u32 {
    let w = with(sheet, feature);
    ch.class_level(if w.class.is_empty() { class } else { &w.class })
}

/// A die's sides from `"d8"` or `"1d8"`; `default` when it says none.
pub fn sides(dice: &str, default: u32) -> u32 {
    dice.trim().split_once('d').and_then(|(_, s)| s.trim().parse().ok()).filter(|n| *n > 0).unwrap_or(default)
}

/// The halfling's Lucky, not the feat of the same name.
fn lucky(sheet: &Sheet) -> bool {
    sheet.features.iter().any(|f| (f.name == "Lucky" || f.works_like == "Lucky") && f.source != "Feat")
}

/// Can't act: an aura goes quiet, Evasion and Elusive too.
fn incapacitated(conditions: &[String]) -> bool {
    conditions.iter().any(|x| matches!(x.as_str(), "incapacitated" | "paralyzed" | "petrified" | "stunned" | "unconscious"))
}

/// A hit a character just took, that a reaction may lessen.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Hit {
    /// Who hit them.
    pub by: String,
    /// The hit points it took.
    pub damage: i32,
    /// A ranged weapon attack (Deflect Missiles).
    pub ranged: bool,
    /// The attack roll's total and the AC it beat (Cutting Words).
    #[serde(default)]
    pub total: i32,
    #[serde(default)]
    pub ac: i32,
    /// The combatant hit, and their name (Cutting Words is for anyone near).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub target: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub on: String,
    /// The combatant who hit.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub attacker: String,
}

/// What reaches a character from the paladins near them.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Aura {
    /// Added to their saves: another paladin's Aura of Protection.
    pub protection: i32,
    /// Who it is from.
    pub from: Vec<String>,
    /// Can't be frightened (Aura of Courage).
    pub courage: bool,
    /// Can't be charmed (Aura of Devotion).
    pub devotion: bool,
}

/// Every die of a formula at its highest: "2d8 + 3" is 19 (Supreme Healing).
pub fn max_dice(formula: &str) -> String {
    let mut out = String::new();
    let b = formula.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i].is_ascii_digit() || b[i] == b'd' {
            let start = i;
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
            let n: u32 = if i > start { formula[start..i].parse().unwrap_or(1) } else { 1 };
            if i < b.len() && b[i] == b'd' && i + 1 < b.len() && b[i + 1].is_ascii_digit() {
                i += 1;
                let s = i;
                while i < b.len() && b[i].is_ascii_digit() {
                    i += 1;
                }
                let size: u32 = formula[s..i].parse().unwrap_or(0);
                out.push_str(&(n * size).to_string());
            } else if i == start {
                out.push(b[i] as char);
                i += 1;
            } else {
                out.push_str(&formula[start..i]);
            }
        } else {
            out.push(b[i] as char);
            i += 1;
        }
    }
    out
}

impl World {
    /// Whether a character has this feature.
    pub(crate) fn pc_has(&self, character: &str, feature: &str) -> bool {
        self.sheet(character).is_some_and(|s| has(&s, feature))
    }

    /// Whether a combatant has this feature: a character from their sheet, a
    /// creature from its traits (the assassin's Evasion).
    pub(crate) fn combatant_has(&self, combatant: &str, feature: &str) -> bool {
        match self.campaign.encounter.find(combatant).map(|c| &c.kind) {
            Some(CombatantKind::Pc { id }) => self.pc_has(id, feature),
            Some(CombatantKind::Creature { template }) => self.library.creatures.get(template).is_some_and(|cr| cr.traits.iter().any(|t| t.name.eq_ignore_ascii_case(feature) || t.works_like.eq_ignore_ascii_case(feature))),
            _ => false,
        }
    }

    /// Evasion: a Dexterity save for half damage costs nothing when made,
    /// and half when failed. The damage on a failed and a made save.
    pub(crate) fn evade(&self, target: &str, ability: &str, fail: i32, made: i32) -> (i32, i32) {
        let half = fail >= 2 && made == fail / 2;
        let can = self.campaign.encounter.find(target).is_some_and(|c| !incapacitated(&c.conditions));
        if ability == "dex" && half && can && self.combatant_has(target, "Evasion") {
            (fail / 2, 0)
        } else {
            (fail, made)
        }
    }

    /// The paladins' auras that reach a character's token: Aura of
    /// Protection from another paladin (their own is on their sheet), and
    /// Aura of Courage and of Devotion from any, themselves included.
    /// Without places on the map, everyone in the fight is in reach.
    pub fn aura_on(&self, character: &str) -> Aura {
        let mut aura = Aura::default();
        let Some(me) = self.pc_combatant(character) else { return aura };
        for c in &self.campaign.encounter.combatants {
            let CombatantKind::Pc { id } = &c.kind else { continue };
            let Some(ch) = self.campaign.character(id) else { continue };
            if c.hp <= 0 || incapacitated(&c.conditions) || incapacitated(&ch.conditions) {
                continue;
            }
            // their own sheet, without auras (two paladins don't go round and round)
            let s = crate::sheet::derive(ch, &self.library);
            // 10 feet, 30 from 18th level, or the feet of its own
            let near = |name: &str| {
                let w = with(&s, name);
                let reach = if w.range > 0 { w.range as i32 } else if level_for(ch, &s, name, "paladin") >= 18 { 30 } else { 10 };
                has(&s, name) && self.within(&c.id, &me, reach)
            };
            let mut named = false;
            if c.id != me && near("Aura of Protection") {
                aura.protection = aura.protection.max(s.abilities.modifier("cha").max(1));
                named = true;
            }
            if near("Aura of Courage") {
                aura.courage = true;
                named = true;
            }
            if near("Aura of Devotion") {
                aura.devotion = true;
                named = true;
            }
            if named && c.id != me {
                aura.from.push(c.name.clone());
            }
        }
        aura
    }

    /// Why a character can't have this condition now, if they can't:
    /// Purity of Body, Mindless Rage, the paladins' auras.
    pub(crate) fn pc_immune_to(&self, character: &str, condition: &str) -> Option<String> {
        let s = self.sheet(character)?;
        let raging = self.campaign.character(character).is_some_and(|c| c.conditions.iter().any(|x| x == "raging"))
            || self.pc_combatant(character).and_then(|c| self.campaign.encounter.find(&c)).is_some_and(|c| c.conditions.iter().any(|x| x == "raging"));
        match condition {
            "poisoned" if has(&s, "Purity of Body") => Some("Purity of Body".into()),
            "charmed" | "frightened" if raging && has(&s, "Mindless Rage") => Some("Mindless Rage".into()),
            "frightened" if self.aura_on(character).courage => Some("Aura of Courage".into()),
            "charmed" if self.aura_on(character).devotion => Some("Aura of Devotion".into()),
            _ => None,
        }
    }

    /// Elusive: no attack has advantage against them while they can act.
    pub(crate) fn elusive(&self, target: &str) -> bool {
        self.campaign.encounter.find(target).is_some_and(|c| !incapacitated(&c.conditions)) && self.pc_of(target).is_some_and(|id| self.pc_has(&id, "Elusive"))
    }

    /// The damage a character's attack adds once a turn on a hit, if it is
    /// theirs to add now: Divine Strike, Colossus Slayer (on a creature
    /// already hurt). With the names, to mark as used on a hit.
    pub(crate) fn once_a_turn(&self, character: &str, sheet: &Sheet, me: Option<&str>, target: &str, weapon_type: &str) -> Vec<crate::sheet::ExtraDamage> {
        let used: Vec<String> = me.and_then(|m| self.campaign.encounter.find(m)).map(|c| c.struck.clone()).unwrap_or_default();
        let mut out = Vec::new();
        if let Some(f) = line(sheet, "Divine Strike").filter(|f| !used.contains(&f.name)) {
            let w = with(sheet, "Divine Strike");
            let lvl = self.campaign.character(character).map(|c| level_for(c, sheet, "Divine Strike", "cleric")).unwrap_or(0);
            let words = format!("{} {}", f.summary, f.description).to_lowercase();
            let kind = if !w.damage_type.is_empty() {
                w.damage_type.clone()
            } else {
                ["radiant", "necrotic", "fire", "cold", "lightning", "thunder", "poison", "psychic", "force"].into_iter().find(|k| words.contains(k)).map(String::from).unwrap_or_else(|| weapon_type.to_string())
            };
            let dice = if !w.dice.is_empty() { w.dice.clone() } else if lvl >= 14 { "2d8".into() } else { "1d8".into() };
            out.push(crate::sheet::ExtraDamage { dice, damage_type: kind, source: f.name.clone(), on_20: false });
        }
        let hurt = self.campaign.encounter.find(target).is_some_and(|c| c.hp < c.hp_max);
        if let Some(f) = line(sheet, "Colossus Slayer").filter(|f| hurt && !used.contains(&f.name)) {
            let w = with(sheet, "Colossus Slayer");
            let dice = if w.dice.is_empty() { "1d8".to_string() } else { w.dice.clone() };
            out.push(crate::sheet::ExtraDamage { dice, damage_type: w.damage_type.clone(), source: f.name.clone(), on_20: false });
        }
        // Foe Slayer: their Wisdom modifier, once a turn, against a favored enemy
        let wis = sheet.abilities.modifier("wis");
        if let Some(f) = line(sheet, "Foe Slayer").filter(|f| wis > 0 && !used.contains(&f.name) && self.favored_enemy(sheet, target)) {
            out.push(crate::sheet::ExtraDamage { dice: wis.to_string(), damage_type: String::new(), source: f.name.clone(), on_20: false });
        }
        out
    }

    /// Dark One's Blessing: temporary hit points for dropping a hostile
    /// creature to 0. `downed` are the creatures that just went down.
    pub(crate) fn dark_ones_blessing(&mut self, character: &str, downed: &[String]) -> String {
        let Some(me) = self.pc_combatant(character) else { return String::new() };
        let Some(s) = self.sheet(character) else { return String::new() };
        if !has(&s, "Dark One's Blessing") || !downed.iter().any(|d| self.pc_of(d).is_none()) {
            return String::new();
        }
        let lvl = self.campaign.character(character).map(|c| c.class_level("warlock")).unwrap_or(0) as i32;
        let n = (s.abilities.modifier("cha") + lvl).max(1);
        if self.gain_temp_hp(&me, n) {
            format!(" · Dark One's Blessing: {n} temporary hit points")
        } else {
            String::new()
        }
    }

    /// Which of these combatants are up now (to see who went down after).
    pub(crate) fn up_now(&self, ids: &[String]) -> Vec<String> {
        ids.iter().filter(|t| self.campaign.encounter.find(t).is_some_and(|c| c.hp > 0)).cloned().collect()
    }

    /// Of those up before, the ones down now.
    pub(crate) fn went_down(&self, up: &[String]) -> Vec<String> {
        up.iter().filter(|t| self.campaign.encounter.find(t).is_some_and(|c| c.hp <= 0)).cloned().collect()
    }

    /// Open Hand Technique on a Flurry of Blows hit: `prone` (a Dexterity
    /// save), `push` (a Strength save, 15 feet) or `reactions` (none until
    /// the monk's next turn).
    pub(crate) fn open_hand(&mut self, character: &str, sheet: &Sheet, target: &str, how: crate::play::OpenHand) -> String {
        use crate::play::OpenHand;
        let dc = 8 + sheet.proficiency_bonus + sheet.abilities.modifier("wis");
        match how {
            OpenHand::Prone => {
                let (_, line) = self.feature_save_with(target, "dex", dc, "Open Hand Technique", None, "prone");
                format!(" · Open Hand Technique: {line}")
            }
            OpenHand::Push => {
                let (made, line) = self.feature_save_with(target, "str", dc, "Open Hand Technique", None, "");
                let pushed = if made == Some(false) { " and is pushed up to 15 feet away (move the token)" } else { "" };
                format!(" · Open Hand Technique: {line}{pushed}")
            }
            OpenHand::Reactions => {
                let name = self.who_is(target);
                let me = self.pc_combatant(character).unwrap_or_default();
                let hold = SpellOn { spell: "open_hand_technique".into(), name: "Open Hand Technique".into(), by: me, by_pc: character.into(), by_name: sheet.name.clone(), rounds_left: Some(1), until_turn_end: true, mark: "no reactions".into(), ..Default::default() };
                let note = self.put_effect(target, hold);
                if let Some(c) = self.campaign.encounter.find_mut(target) {
                    c.reaction_used = true;
                }
                format!(" · Open Hand Technique: {name} can't take reactions until the end of {}'s next turn{note}", sheet.name)
            }
            OpenHand::No => String::new(),
        }
    }

    /// Survivor, at the start of a champion's turn: 5 + Constitution
    /// modifier back with half their hit points or fewer (and above 0).
    pub(crate) fn survivor(&mut self, combatant: &str) {
        let Some(id) = self.pc_of(combatant) else { return };
        let Some(c) = self.campaign.encounter.find(combatant) else { return };
        if c.hp <= 0 || c.hp * 2 > c.hp_max {
            return;
        }
        let Some(s) = self.sheet(&id).filter(|s| has(s, "Survivor")) else { return };
        let n = 5 + s.abilities.modifier("con");
        let got = self.heal(combatant, n);
        if got > 0 {
            self.campaign.say(&s.name, format!("Survivor: regains {got} hit points"), "roll");
        }
    }

    /// Note a hit on a character, for Uncanny Dodge or Deflect Missiles, and
    /// for a bard near enough to use Cutting Words.
    pub(crate) fn note_hit(&mut self, target: &str, attacker: Option<&str>, hit: Hit) {
        // a creature hit: its homebrew traits that answer a hit
        if self.pc_of(target).is_none() && hit.damage > 0 {
            let by: Vec<String> = attacker.map(str::to_string).into_iter().collect();
            let line = self.creature_fires(target, "hit_taken", Some(!hit.ranged), &by);
            if !line.is_empty() {
                let name = self.who_is(target);
                self.campaign.say(&name, line.trim_start_matches(" · ").to_string(), "feature");
            }
            return;
        }
        if self.pc_of(target).is_none() || hit.damage <= 0 {
            return;
        }
        let on = self.who_is(target);
        let hit = Hit { target: target.into(), on, attacker: attacker.unwrap_or_default().into(), ..hit };
        if let Some(c) = self.campaign.encounter.find_mut(target) {
            c.last_hit = Some(hit.clone());
        }
        // a creature's attack roll on someone: Cutting Words may answer it
        let by_creature = attacker.and_then(|a| self.campaign.encounter.find(a)).is_some_and(|c| !c.with_party());
        self.campaign.encounter.last_attack = if by_creature && hit.total > 0 { Some(hit) } else { None };
    }

    /// The hit a bard could answer with Cutting Words: a creature's attack
    /// roll that hit someone, by an attacker within 60 feet the bard can see,
    /// while the bard has a Bardic Inspiration left and their reaction.
    fn cutting_words_on(&self, character: &str, me: &crate::model::Combatant, sheet: &Sheet) -> Option<Hit> {
        let hit = self.campaign.encounter.last_attack.clone()?;
        if !has(sheet, "Cutting Words") || self.uses_left(character, "Bardic Inspiration") == 0 || me.hp <= 0 {
            return None;
        }
        let a = self.campaign.encounter.find(&hit.attacker)?;
        if !a.visible {
            return None;
        }
        let rule = self.campaign.settings.distance_rule;
        let near = match (me.pos, a.pos) {
            (Some(_), Some(_)) => crate::grid::combatant_distance_ft(me, a, &self.library.rules, rule).is_some_and(|d| d <= 60),
            _ => true,
        };
        near.then_some(hit)
    }

    /// The reactions a character could take against the hit they just
    /// took: "Uncanny Dodge", "Deflect Missiles".
    pub fn hit_reactions(&self, character: &str) -> (Option<Hit>, Vec<String>) {
        let Some(cid) = self.pc_combatant(character) else { return (None, Vec::new()) };
        let Some(c) = self.campaign.encounter.find(&cid) else { return (None, Vec::new()) };
        if c.reaction_used || (c.hp > 0 && incapacitated(&c.conditions)) {
            return (None, Vec::new());
        }
        let Some(s) = self.sheet(character) else { return (None, Vec::new()) };
        let mut out = Vec::new();
        if let Some(hit) = c.last_hit.clone() {
            if has(&s, "Uncanny Dodge") {
                out.push("Uncanny Dodge".to_string());
            }
            if hit.ranged && has(&s, "Deflect Missiles") {
                out.push("Deflect Missiles".to_string());
            }
            if self.cutting_words_on(character, c, &s).is_some_and(|h| h.target == hit.target) {
                out.push("Cutting Words".to_string());
            }
            // homebrew reactions to a hit (`when = "hit_taken"`)
            out.extend(self.hit_taken_options(character, &s, hit.ranged));
            if !out.is_empty() {
                return (Some(hit), out);
            }
        }
        // someone else hit near the bard
        match self.cutting_words_on(character, c, &s) {
            Some(hit) => (Some(hit), vec!["Cutting Words".to_string()]),
            None => (None, Vec::new()),
        }
    }

    /// Use a reaction against the hit just taken: Uncanny Dodge halves it,
    /// Deflect Missiles takes 1d10 + Dexterity modifier + monk level off it
    /// (the player rolls the d10). The hit points come back.
    pub fn react_to_hit(&mut self, character: &str, feature: &str) -> Result<ActionResult, String> {
        let (hit, can) = self.hit_reactions(character);
        let hit = hit.ok_or("no hit to react to")?;
        if !can.iter().any(|x| x == feature) {
            return Err(format!("{feature} can't be used against this"));
        }
        if feature == "Cutting Words" {
            return self.cutting_words(character, hit);
        }
        if let Some(line) = self.hit_taken_use(character, feature, &hit.attacker) {
            let name = self.campaign.character(character).map(|c| c.name.clone()).unwrap_or_default();
            if let Some(c) = self.pc_combatant(character).and_then(|m| self.campaign.encounter.find_mut(&m)) {
                c.last_hit = None;
            }
            let text = format!("{name} uses {line}");
            self.campaign.say(&name, text.clone(), "feature");
            self.touch();
            return Ok(ActionResult { text, ..Default::default() });
        }
        let cid = self.pc_combatant(character).ok_or("you are not in the fight")?;
        let s = self.sheet(character).ok_or("no such character")?;
        let back = match feature {
            "Uncanny Dodge" => hit.damage - hit.damage / 2,
            _ => {
                self.rng.about(format!("{}: Deflect Missiles", s.name));
                let d = self.rng.roll_die(sides(&with(&s, "Deflect Missiles").dice, 10)) as i32;
                let lvl = self.campaign.character(character).map(|c| level_for(c, &s, "Deflect Missiles", "monk")).unwrap_or(0) as i32;
                (d + s.abilities.modifier("dex") + lvl).min(hit.damage)
            }
        };
        if let Some(c) = self.campaign.encounter.find_mut(&cid) {
            c.last_hit = None;
        }
        self.spend_reaction(&cid);
        let got = self.heal(&cid, back.max(0));
        let text = match feature {
            "Uncanny Dodge" => format!("{} uses Uncanny Dodge: {}'s hit is halved, {got} hit points back", s.name, hit.by),
            _ if back >= hit.damage => format!("{} uses Deflect Missiles: the missile is caught, no damage ({got} hit points back)", s.name),
            _ => format!("{} uses Deflect Missiles: {back} less damage ({got} hit points back)", s.name),
        };
        self.campaign.say(&s.name, text.clone(), "attack");
        self.touch();
        Ok(ActionResult { text, ..Default::default() })
    }

    /// Cutting Words: the bard rolls a Bardic Inspiration die and takes it
    /// off the attack roll that hit; if that brings it under the AC, the
    /// hit is undone and its hit points come back.
    fn cutting_words(&mut self, character: &str, hit: Hit) -> Result<ActionResult, String> {
        let s = self.sheet(character).ok_or("no such character")?;
        let me = self.pc_combatant(character).ok_or("you are not in the fight")?;
        let lvl = self.campaign.character(character).map(|c| level_for(c, &s, "Cutting Words", "bard")).unwrap_or(0);
        let die = crate::features::inspiration_die(lvl);
        let sides: u32 = die.trim_start_matches('d').parse().unwrap_or(6);
        self.rng.about(format!("{}: Cutting Words ({die})", s.name));
        let d = self.rng.roll_die(sides) as i32;
        self.spend_use(character, "Bardic Inspiration", 1);
        self.spend_reaction(&me);
        self.campaign.encounter.last_attack = None;
        let now = hit.total - d;
        let text = if now < hit.ac {
            if let Some(c) = self.campaign.encounter.find_mut(&hit.target) {
                c.last_hit = None;
            }
            let got = self.heal(&hit.target, hit.damage);
            format!("{} uses Cutting Words: {}'s attack {} - {d} = {now} misses {} (AC {}), {got} hit points back", s.name, hit.by, hit.total, hit.on, hit.ac)
        } else {
            format!("{} uses Cutting Words: {}'s attack {} - {d} = {now} still hits {} (AC {})", s.name, hit.by, hit.total, hit.on, hit.ac)
        };
        self.campaign.say(&s.name, text.clone(), "attack");
        self.touch();
        Ok(ActionResult { text, ..Default::default() })
    }

    /// Relentless Rage: a raging barbarian who drops to 0 makes a
    /// Constitution save, DC 10 and 5 more each time until they rest; made,
    /// they drop to 1 hit point instead. Their player rolls it.
    pub(crate) fn relentless_rage(&mut self, combatant: &str) -> String {
        let Some(id) = self.pc_of(combatant) else { return String::new() };
        let raging = self.campaign.character(&id).is_some_and(|c| c.conditions.iter().any(|x| x == "raging")) || self.campaign.encounter.find(combatant).is_some_and(|c| c.conditions.iter().any(|x| x == "raging"));
        if !raging || !self.pc_has(&id, "Relentless Rage") {
            return String::new();
        }
        let times = self.campaign.character(&id).and_then(|c| c.uses.get("Relentless Rage").copied()).unwrap_or(0);
        let dc = 10 + 5 * times as i32;
        if let Some(ch) = self.campaign.character_mut(&id) {
            *ch.uses.entry("Relentless Rage".into()).or_insert(0) += 1;
        }
        let call = crate::odds::Call { roll: "save:con", known: true, ..Default::default() };
        let effect = crate::asks::AskEffect { combatant: combatant.into(), source: "Relentless Rage".into(), kind: "relentless".into(), ..Default::default() };
        if self.ask_for(&id, "save:con", Some(dc), &call, effect).is_some() {
            format!(" · Relentless Rage: a DC {dc} Constitution save to drop to 1 hit point instead")
        } else {
            String::new()
        }
    }

    /// A made Relentless Rage save: back up at 1 hit point.
    pub(crate) fn relentless_made(&mut self, combatant: &str) -> String {
        let name = self.who_is(combatant);
        if let Some(c) = self.campaign.encounter.find_mut(combatant) {
            if c.hp > 0 {
                return format!("{name} is already up");
            }
            c.hp = 1;
            c.conditions.retain(|x| x != "unconscious" && x != "prone");
        }
        self.sync_pc_from_combatant(combatant);
        if let Some(ch) = self.pc_of(combatant).and_then(|id| self.campaign.character_mut(&id)) {
            ch.conditions.retain(|x| x != "unconscious" && x != "prone");
            ch.death_saves = Default::default();
        }
        format!("Relentless Rage: {name} drops to 1 hit point instead")
    }

    /// Lucky: their last attack's d20 came up 1; roll it again (the new
    /// roll stands).
    pub fn lucky_attack(&mut self, character: &str) -> Result<ActionResult, String> {
        let cid = self.pc_combatant(character).ok_or("you are not in the fight")?;
        let c = self.campaign.encounter.find(&cid).ok_or("you are not in the fight")?;
        if !c.rolled_one {
            return Err("your last attack didn't roll a 1".into());
        }
        let (attack, target) = c.missed.clone().ok_or("no missed attack to roll again")?;
        if let Some(c) = self.campaign.encounter.find_mut(&cid) {
            c.missed = None;
            c.rolled_one = false;
        }
        let opts = crate::play::AttackOpts { again: true, ..Default::default() };
        let mut r = self.pc_attack_with(character, attack, &target, crate::play::RollMode::Normal, opts)?;
        r.text = format!("Lucky · {}", r.text);
        Ok(r)
    }

    /// Lucky on an attack: the d20 came up 1 for a halfling.
    pub(crate) fn lucky_on(&self, character: &str) -> bool {
        self.sheet(character).is_some_and(|s| lucky(&s))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dice_at_their_highest() {
        assert_eq!(max_dice("2d8 + 3"), "16 + 3");
        assert_eq!(max_dice("d6+1d4"), "6+4");
        assert_eq!(max_dice("4"), "4");
        assert_eq!(max_dice("1d8 + mod"), "8 + mod");
    }
}
