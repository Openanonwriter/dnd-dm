//! Features that act like spells: a feature's `effect` (save, DC, damage,
//! healing, area, conditions, buffs, timers) is cast as a spell that costs
//! no slot, through the same code as any spell, so its area goes on the map,
//! players are asked for their saves and what it leaves ends on its own.
//! The feature's Use button casts it as the spell `feature:<its name>`.
//! Dice stay the player's, as for any roll.

use crate::expr::Env;
use crate::model::Spell;
use crate::play::{ActionResult, ItemPay, RollMode};
use crate::sheet::{FeatureLine, Sheet};
use crate::spellfx::Aim;
use crate::World;

/// The start of a feature's spell id: `feature:Dreadful Glare`.
pub const PREFIX: &str = "feature:";

/// The spell id a feature is cast as.
pub fn spell_id(feature: &str) -> String {
    format!("{PREFIX}{feature}")
}

/// The feature a spell id names, if it names one.
pub fn feature_of(id: &str) -> Option<&str> {
    id.strip_prefix(PREFIX)
}

/// Whether a word is dice (`2d6`, `d8`, `4d6kh3`) rather than a name.
fn is_dice(word: &str) -> bool {
    let w = word.to_ascii_lowercase();
    let Some((n, rest)) = w.split_once('d') else { return false };
    n.chars().all(|c| c.is_ascii_digit()) && rest.chars().next().is_some_and(|c| c.is_ascii_digit())
}

/// A formula with the sheet's variables put in as numbers, the dice and
/// `mod` left as they are: `"2d6 + wis_mod"` → `"2d6 + 3"`. A name the
/// sheet doesn't have stays, for the roll to complain about.
pub fn fill(formula: &str, env: &Env) -> String {
    let mut out = String::new();
    let mut word = String::new();
    let flush = |word: &mut String, out: &mut String| {
        if word.is_empty() {
            return;
        }
        let starts_name = word.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_');
        match env.get(word.as_str()).filter(|_| starts_name && !is_dice(word) && word != "mod") {
            Some(v) => out.push_str(&format!("{}", v.round() as i64)),
            None => out.push_str(word),
        }
        word.clear();
    };
    for c in formula.chars() {
        if c.is_ascii_alphanumeric() || c == '_' || c == '.' {
            word.push(c);
        } else {
            flush(&mut word, &mut out);
            out.push(c);
        }
    }
    flush(&mut word, &mut out);
    out
}

/// How long using it takes, in a spell's words, from the feature's
/// `action`.
fn casting_time(action: &str) -> &'static str {
    match action {
        "bonus_action" => "1 bonus action",
        "reaction" => "1 reaction",
        "free" => "no action",
        _ => "1 action",
    }
}

/// The spell a feature with an `effect` is cast as. With the character's
/// variables, its formulas are worked out; without, they stay as written.
pub fn as_spell(f: &FeatureLine, env: Option<&Env>) -> Option<Spell> {
    Some(effect_spell(&f.name, &f.description, &f.action, f.effect.as_ref()?, env))
}

/// The spell an effect is cast as, for a feature or a creature's trait of
/// this name.
pub fn effect_spell(name: &str, description: &str, action: &str, e: &crate::model::FeatureEffect, env: Option<&Env>) -> Spell {
    let put = |s: &str| match env {
        Some(env) if !s.is_empty() => fill(s, env),
        _ => s.to_string(),
    };
    let range = if !e.range.trim().is_empty() {
        e.range.clone()
    } else if e.targets == "self" || e.area.is_some() {
        "Self".into()
    } else {
        "Touch".into()
    };
    Spell {
        id: spell_id(name),
        name: name.to_string(),
        // a 1st-level spell: no cantrip that grows with the level, no slot above it
        level: 1,
        casting_time: casting_time(action).into(),
        range,
        duration: if e.duration.trim().is_empty() { "Instantaneous".into() } else { e.duration.clone() },
        concentration: e.concentration,
        description: description.to_string(),
        area: e.area.clone(),
        damage: put(&e.damage),
        damage_type: e.damage_type.clone(),
        save: e.save.clone(),
        attack: !e.attack.trim().is_empty(),
        save_half: e.save_half,
        heal: put(&e.heal),
        condition: e.condition.clone(),
        repeat_save: e.repeat_save,
        modifiers: e.modifiers.clone(),
        mark: put(&e.mark),
        temp_hp: put(&e.temp_hp),
        animation: e.animation.clone(),
        ..Default::default()
    }
}

/// A creature's variables for its traits' formulas: its scores, their
/// modifiers and its proficiency bonus by challenge rating.
pub fn creature_env(cr: &crate::model::Creature) -> Env {
    let mut env = Env::new();
    for k in ["str", "dex", "con", "int", "wis", "cha"] {
        env.set(k, cr.abilities.get(k).unwrap_or(10) as f64);
        env.set(format!("{k}_mod"), cr.abilities.modifier(k) as f64);
    }
    let pb = 2 + (crate::model::parse_cr(&cr.cr).max(1.0) as i64 - 1) / 4;
    env.set("pb", pb as f64).set("proficiency_bonus", pb as f64);
    env
}

/// A creature's traits that act like spells, as spell ids.
pub fn creature_features(cr: &crate::model::Creature) -> Vec<String> {
    cr.traits.iter().filter(|t| t.effect.is_some()).map(|t| spell_id(&t.name)).collect()
}

/// What it does, in a line: "Wisdom save · frightened · 30 ft sphere · 1 minute".
pub fn describe(e: &crate::model::FeatureEffect) -> String {
    let mut out = Vec::new();
    let when = match e.when.as_str() {
        "on_hit" => match e.weapon.as_str() {
            "melee" => "on a melee weapon hit",
            "ranged" => "on a ranged weapon hit",
            _ => "on a weapon hit",
        },
        "hit_taken" => "when you are hit (reaction)",
        "turn_start" => "at the start of your turn",
        "turn_end" => "at the end of your turn",
        "drop_foe" => "when you drop a foe to 0",
        "on_save" => match e.made {
            Some(true) => "when you make a save",
            Some(false) => "when you fail a save",
            None => "after a save",
        },
        "aura" => "always, around you",
        _ => "",
    };
    if !when.is_empty() {
        out.push(if e.once_per_turn { format!("{when}, once a turn") } else { when.to_string() });
    }
    let ability = |k: &str| match k {
        "str" => "Strength",
        "dex" => "Dexterity",
        "con" => "Constitution",
        "int" => "Intelligence",
        "wis" => "Wisdom",
        "cha" => "Charisma",
        _ => "",
    };
    if !e.attack.is_empty() {
        out.push("attack roll".to_string());
    }
    if !ability(&e.save).is_empty() {
        out.push(format!("{} save", ability(&e.save)));
    }
    if !e.damage.is_empty() {
        out.push(format!("{} {}", e.damage, e.damage_type).trim().to_string() + if e.save_half { " (half on a save)" } else { "" });
    }
    if !e.heal.is_empty() {
        out.push(format!("heals {}", e.heal));
    }
    if !e.temp_hp.is_empty() {
        out.push(format!("{} temporary hit points", e.temp_hp));
    }
    if !e.condition.is_empty() {
        out.push(e.condition.clone());
    }
    if !e.modifiers.is_empty() {
        out.push(e.modifiers.iter().map(|m| match m.op { crate::model::ModOp::Add => format!("+{} {}", m.value, m.target), _ => format!("{} {} {}", m.target, format!("{:?}", m.op).to_lowercase(), m.value).trim().to_string() }).collect::<Vec<_>>().join(", "));
    }
    if let Some(a) = &e.area {
        out.push(format!("{} ft {}", a.size, a.shape));
    } else if !e.range.is_empty() {
        out.push(e.range.clone());
    }
    if !e.duration.is_empty() && !e.duration.eq_ignore_ascii_case("instantaneous") {
        out.push(e.duration.clone());
    }
    out.retain(|s| !s.is_empty());
    out.join(" · ")
}

/// A feature effect's save DC, attack bonus and the modifier `mod` stands
/// for, from its formulas and the sheet: the spell save DC, the
/// proficiency bonus plus that modifier, and the casting ability, where
/// it gives none.
pub(crate) fn numbers(sheet: &Sheet, env: &Env, e: &crate::model::FeatureEffect, feature: &str) -> Result<(i32, i32, i32), String> {
    let block = sheet.spellcasting.first();
    let ability_mod = if e.ability.is_empty() { block.map(|b| b.ability_mod).unwrap_or(0) } else { sheet.abilities.modifier(&e.ability) };
    let number = |formula: &str, what: &str| -> Result<Option<i32>, String> {
        if formula.trim().is_empty() {
            return Ok(None);
        }
        crate::expr::eval_int(formula, env).map(|n| Some(n as i32)).map_err(|err| format!("{feature}: its {what} \"{formula}\" doesn't work out: {err}"))
    };
    let dc = number(&e.dc, "DC")?.or(block.map(|b| b.save_dc)).unwrap_or(8 + sheet.proficiency_bonus + ability_mod);
    let attack = number(&e.attack, "attack")?.unwrap_or(sheet.proficiency_bonus + ability_mod);
    Ok((dc, attack, ability_mod))
}

/// Whether a formula rolls dice.
pub(crate) fn rolls_dice(formula: &str) -> bool {
    formula.split(|c: char| !c.is_ascii_alphanumeric()).any(is_dice)
}

/// The features of a sheet that can be used as a spell.
pub fn usable(sheet: &Sheet) -> impl Iterator<Item = &FeatureLine> {
    sheet.features.iter().filter(|f| f.effect.is_some())
}

impl World {
    /// A spell by its id as this combatant would cast it: one of the
    /// library's, or one of its own features or traits that acts like a spell.
    pub fn spell_for(&self, combatant: &str, id: &str) -> Option<Spell> {
        if let Some(s) = self.library.spells.get(id) {
            return Some(s.clone());
        }
        if id.starts_with(crate::creature_lairs::PREFIX) {
            return self.lair_spell(id);
        }
        if id.starts_with(crate::creature_actions::PREFIX) {
            if let Some(s) = self.summon_of(combatant, id) {
                return Some(s.spell(id, &self.library));
            }
            let crate::model::CombatantKind::Creature { template } = &self.campaign.encounter.find(combatant)?.kind else { return None };
            return crate::creature_actions::act_spell(self.library.creatures.get(template)?, id);
        }
        let name = feature_of(id)?;
        match &self.campaign.encounter.find(combatant)?.kind {
            crate::model::CombatantKind::Pc { id: pc } => {
                let ch = self.campaign.character(pc)?;
                let s = self.sheet(pc)?;
                let line = usable(&s).find(|f| f.name == name)?;
                as_spell(line, Some(&crate::requirements::env(ch, &s)))
            }
            crate::model::CombatantKind::Creature { template } => {
                let cr = self.library.creatures.get(template)?;
                let t = cr.traits.iter().find(|t| t.name == name)?;
                Some(effect_spell(&t.name, &t.description, &t.action, t.effect.as_ref()?, Some(&creature_env(cr))))
            }
            _ => None,
        }
    }

    /// A spell by its id: one of the library's, or a feature's (`feature:`)
    /// as the character who has it would use it.
    /// What was laid on the map, a creature's own action included.
    pub fn spell_laid(&self, l: &crate::spellfx::Lasting) -> Option<Spell> {
        let sp = self.spell_of(&l.spell).or_else(|| self.spell_for(&l.by, &l.spell))?;
        let mut sp = crate::spellfx::as_aimed(&sp, &l.aim, l.slot);
        // one that changes by the round does only what this round's words say
        if let Some(text) = crate::sight::this_round(&sp, l) {
            sp.description = text;
        }
        Some(sp)
    }

    pub fn spell_of(&self, id: &str) -> Option<Spell> {
        if let Some(s) = self.library.spells.get(id) {
            return Some(s.clone());
        }
        if id.starts_with(crate::creature_lairs::PREFIX) {
            return self.lair_spell(id);
        }
        if let Some(c) = id.strip_prefix(crate::sight::DEATH) {
            return crate::sight::death_cloud(self.library.creatures.get(c)?);
        }
        let name = feature_of(id)?;
        self.campaign.characters.iter().find_map(|ch| {
            let s = self.sheet(&ch.id)?;
            let line = usable(&s).find(|f| f.name == name)?;
            as_spell(line, Some(&crate::requirements::env(ch, &s)))
        })
    }

    /// A creature trait's own DC and attack bonus, from its formulas (the
    /// ones it leaves out: None for both, the DM's numbers stand).
    pub(crate) fn trait_numbers(&self, c: &crate::model::Combatant, id: &str) -> Option<(i32, i32)> {
        let name = feature_of(id)?;
        let crate::model::CombatantKind::Creature { template } = &c.kind else { return None };
        let cr = self.library.creatures.get(template)?;
        let e = cr.traits.iter().find(|t| t.name == name)?.effect.as_ref()?;
        let env = creature_env(cr);
        let n = |f: &str| crate::expr::eval_int(f, &env).ok().map(|n| n as i32);
        if e.dc.trim().is_empty() && e.attack.trim().is_empty() {
            return None;
        }
        let pb = env.get("pb").unwrap_or(2.0) as i32;
        let best = ["str", "dex", "int", "wis", "cha"].iter().map(|k| cr.abilities.modifier(k)).max().unwrap_or(0);
        Some((n(&e.dc).unwrap_or(8 + pb + best), n(&e.attack).unwrap_or(pb + best)))
    }

    /// Use a feature that acts like a spell: one of its uses (or of the
    /// feature it draws on), and it is cast. `targets` and `aim` as for a
    /// spell.
    pub fn use_feature_effect(&mut self, character: &str, feature: &str, targets: &[String], aim: Option<&Aim>, mode: RollMode) -> Result<ActionResult, String> {
        let sheet = self.sheet(character).ok_or("no such character")?;
        let ch = self.campaign.character(character).ok_or("no such character")?.clone();
        let line = usable(&sheet).find(|f| f.name == feature).ok_or_else(|| format!("{feature} has nothing the app can do: mark its uses by hand"))?;
        let e = line.effect.clone().unwrap_or_default();
        if ch.is_dead() || ch.hp.current <= 0 {
            return Err(format!("{} is down", ch.name));
        }
        let pool = crate::features::pool_of(&sheet, feature);
        if let Some((name, _)) = &pool {
            if self.uses_left(character, feature) == 0 {
                return Err(format!("no {name} left until you rest"));
            }
        }
        let env = crate::requirements::env(&ch, &sheet);
        let spell = as_spell(line, Some(&env)).ok_or("no such feature")?;
        let (dc, attack, ability_mod) = numbers(&sheet, &env, &e, feature)?;
        // one for themself lands on them
        let own: Vec<String> = self.pc_combatant(character).into_iter().collect();
        let targets: &[String] = if targets.is_empty() && (e.targets == "self" || (spell.range.eq_ignore_ascii_case("self") && spell.area.is_none())) { &own } else { targets };
        let by = ItemPay { dc, attack, ability_mod, free: true, feature: true, ..Default::default() };
        let r = self.cast_spell(character, &sheet, &ch, &spell, 0, targets, aim, mode, &by)?;
        if pool.is_some() {
            self.spend_use(character, feature, 1);
            self.touch();
        }
        // one that was waiting to be used
        if let Some(c) = self.campaign.character_mut(character) {
            c.ready.retain(|x| x != feature);
        }
        Ok(r)
    }
}

// ------------------------------------------------------------------ suggesting from the text

pub(crate) const ABILITIES: [(&str, &str); 6] = [("str", "strength"), ("dex", "dexterity"), ("con", "constitution"), ("int", "intelligence"), ("wis", "wisdom"), ("cha", "charisma")];

const CONDITIONS: [&str; 14] = ["blinded", "charmed", "deafened", "frightened", "grappled", "incapacitated", "invisible", "paralyzed", "petrified", "poisoned", "prone", "restrained", "stunned", "unconscious"];

/// The number written just before `at` in `t` ("30" in "30-foot cone").
fn number_before(t: &str, at: usize) -> Option<u32> {
    let head = &t[..at];
    let digits: String = head.chars().rev().take_while(|c| c.is_ascii_digit()).collect::<Vec<_>>().into_iter().rev().collect();
    digits.parse().ok()
}

/// The first number written after `from` in `t`, before the next full stop.
fn number_after(t: &str, from: usize) -> Option<u32> {
    let rest = &t[from..];
    let rest = &rest[..rest.find('.').unwrap_or(rest.len())];
    let start = rest.find(|c: char| c.is_ascii_digit())?;
    rest[start..].chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().ok()
}

/// "your wisdom modifier" → "wis_mod", "your proficiency bonus" → "pb",
/// "your cleric level" → "class.cleric.level", in an amount of the text.
fn formula_of(words: &str) -> String {
    let mut s = words.trim().trim_end_matches(',').to_string();
    for (k, name) in ABILITIES {
        s = s.replace(&format!("your {name} modifier"), &format!("{k}_mod"));
    }
    s = s.replace("your proficiency bonus", "pb");
    // "your <class> level"
    while let Some(i) = s.find("your ") {
        let rest = &s[i + 5..];
        let Some(end) = rest.find(" level") else { break };
        let class = rest[..end].trim().replace(' ', "_");
        if class.is_empty() || class.contains(|c: char| !c.is_ascii_alphabetic() && c != '_') {
            break;
        }
        s = format!("{}class.{class}.level{}", &s[..i], &rest[end + 6..]);
    }
    s
}

/// Whether a word is dice or a number.
fn amount_word(w: &str) -> bool {
    !w.is_empty() && (is_dice(w) || w.chars().all(|c| c.is_ascii_digit()))
}

/// The amount just before `at` ("2d6 + your wisdom modifier" before " fire
/// damage"): from the dice or number it starts with, as a formula.
fn amount_before(t: &str, at: usize) -> Option<String> {
    let head = &t[..at];
    let window_start = head.char_indices().rev().nth(60).map(|(i, _)| i).unwrap_or(0);
    let window = &head[window_start..];
    let words: Vec<&str> = window.split_whitespace().collect();
    let start = words.iter().rposition(|w| amount_word(w.trim_matches(|c: char| c == '(' || c == ')')))?;
    // back to the first amount of a sum ("1d8 + 2d6")
    let mut first = start;
    while first >= 2 && words[first - 1] == "+" && amount_word(words[first - 2]) {
        first -= 2;
    }
    let phrase = words[first..].join(" ");
    Some(formula_of(phrase.trim_matches(|c: char| c == '(' || c == ')')))
}

/// What a feature's description says it does, as a guess for the DM to
/// check: a save and its DC, an area or a range, damage and its type,
/// healing, temporary hit points, conditions, how long it lasts. Only what
/// the text says plainly; the rest stays empty.
pub fn suggest(text: &str) -> crate::model::FeatureEffect {
    let t = text.to_lowercase().replace(['\u{2019}', '\u{2018}'], "'").replace('\n', " ");
    let mut e = crate::model::FeatureEffect::default();
    // the save, and its DC
    if let Some((k, _)) = ABILITIES.iter().find(|(_, name)| t.contains(&format!("{name} saving throw"))) {
        e.save = k.to_string();
    }
    if let Some(i) = t.find("8 + your proficiency bonus + your ") {
        let rest = &t[i + "8 + your proficiency bonus + your ".len()..];
        if let Some((k, _)) = ABILITIES.iter().find(|(_, name)| rest.starts_with(name)) {
            e.dc = format!("8 + pb + {k}_mod");
        }
    }
    for w in ["the dc for this saving throw equals ", "the saving throw dc equals ", "the save dc equals ", "the dc equals "] {
        if let (Some(i), true) = (t.find(w), e.dc.is_empty()) {
            let from = &t[i + w.len()..];
            let stop = from.find(['.', ';', ',']).unwrap_or(from.len());
            e.dc = formula_of(&from[..stop]);
        }
    }
    // an area, or a range
    for shape in ["cone", "cube", "line", "sphere", "cylinder", "radius"] {
        if let Some(i) = t.find(&format!("-foot {shape}")).or_else(|| t.find(&format!(" foot {shape}"))) {
            if let Some(n) = number_before(&t, i) {
                let shape = if shape == "radius" { "sphere" } else { shape };
                e.area = Some(crate::model::Area { shape: shape.into(), size: n, width: None });
                break;
            }
        }
    }
    let many = ["each creature", "creatures of your choice", "each hostile", "each enemy", "any number of creatures", "each ally", "each friendly"].iter().any(|w| t.contains(w));
    if let Some(i) = t.find("within ") {
        if let (Some(n), true) = (number_after(&t, i), t[i..].starts_with("within ") && t[i..].contains(" feet")) {
            if many && e.area.is_none() {
                e.area = Some(crate::model::Area { shape: "sphere".into(), size: n, width: None });
            } else if !many {
                e.range = format!("{n} feet");
            }
        }
    }
    if e.area.is_some() {
        e.range = "Self".into();
        e.targets = "area".into();
    } else if e.range.is_empty() && (t.contains("you touch") || t.contains("touch a ") || t.contains("touch one ")) {
        e.range = "Touch".into();
    }
    // damage: the first mention with an amount, before it ("2d6 fire
    // damage") or after it ("damage equal to your wisdom modifier")
    for (i, _) in t.match_indices(" damage") {
        let head = &t[..i];
        let last = head.split_whitespace().last().unwrap_or("").trim_start_matches('(');
        let typed = crate::class_options::DAMAGE_TYPES.contains(&last);
        let at = if typed { i - last.len() - 1 } else { i };
        let after = &t[i + " damage".len()..];
        // "damage equal to", "damage to it equal to", "damage equals": a few words on, same clause
        let clause = &after[..after.find(['.', ';']).unwrap_or(after.len())];
        let equal = ["equal to ", "equals "].iter().find_map(|w| clause.find(w).filter(|&j| clause[..j].split_whitespace().count() <= 4).map(|j| &clause[j + w.len()..]));
        let amount = match equal {
            Some(from) => {
                let stop = from.find(['.', ';', ',']).unwrap_or(from.len());
                let f = formula_of(&from[..stop]);
                (f.contains("_mod") || f.contains("pb") || f.contains(".level") || f.split_whitespace().next().is_some_and(amount_word)).then_some(f)
            }
            None => amount_before(&t, at).filter(|a| !a.contains("feet") && !a.contains("foot") && a.split_whitespace().count() <= 7),
        };
        if let Some(a) = amount {
            e.damage = a;
            if typed {
                e.damage_type = last.to_string();
            }
            break;
        }
    }
    e.save_half = t.contains("half as much damage");
    // healing and temporary hit points
    if let Some(i) = t.find(" temporary hit points") {
        if let Some(a) = amount_before(&t, i) {
            e.temp_hp = a;
        } else if let Some(j) = t[i..].find("equal to ") {
            let from = &t[i + j + 9..];
            let stop = from.find(['.', ';']).unwrap_or(from.len());
            e.temp_hp = formula_of(&from[..stop]);
        }
    }
    for at in ["regains ", "regain "] {
        if let Some(i) = t.find(at) {
            let rest = &t[i + at.len()..];
            if let Some(end) = rest.find(" hit points") {
                let amount = &rest[..end];
                if amount.split_whitespace().next().is_some_and(amount_word) {
                    e.heal = formula_of(amount);
                } else if let Some(j) = rest[end..].find("equal to ") {
                    let from = &rest[end + j + 9..];
                    let stop = from.find(['.', ';']).unwrap_or(from.len());
                    let stop = from[..stop].find(" and ").unwrap_or(stop);
                    e.heal = formula_of(&from[..stop]);
                }
                break;
            }
        }
    }
    // conditions it brings
    let mut brings = Vec::new();
    for c in CONDITIONS {
        if [" be ", " is ", " becomes ", " knocked ", " are "].iter().any(|w| t.contains(&format!("{w}{c}"))) {
            brings.push(c);
        }
    }
    e.condition = brings.join(", ");
    // how long
    if let Some(i) = t.find(" for 1 minute").or_else(|| t.find(" for one minute")) {
        let _ = i;
        e.duration = "1 minute".into();
    } else if let Some(i) = t.find(" for ") {
        let rest = &t[i + 5..];
        let mut w = rest.split_whitespace();
        if let (Some(n), Some(unit)) = (w.next(), w.next()) {
            let unit = unit.trim_end_matches(|c: char| !c.is_ascii_alphabetic());
            if n.chars().all(|c| c.is_ascii_digit()) && ["round", "rounds", "minute", "minutes", "hour", "hours"].contains(&unit) {
                e.duration = format!("{n} {unit}");
            }
        }
    }
    if e.duration.is_empty() && t.contains("until the end of your next turn") {
        e.duration = "1 round".into();
    }
    e.repeat_save = t.contains("repeat the saving throw");
    e.concentration = t.contains("concentrat");
    // what sets it off
    let has = |w: &[&str]| w.iter().any(|x| t.contains(x));
    e.when = if has(&["when a creature hits you", "when you are hit", "when an attacker", "when you take damage"]) {
        "hit_taken"
    } else if has(&["when you hit a creature", "when you hit with", "hit a creature with a weapon", "when you hit a target", "when you damage a creature", "after you deal damage to a creature", "when you hit"]) {
        "on_hit"
    } else if has(&["reduce a creature to 0 hit points", "reduce a hostile creature to 0", "drop a creature to 0"]) {
        "drop_foe"
    } else if has(&["at the start of each of your turns", "at the start of your turn"]) {
        "turn_start"
    } else if has(&["at the end of each of your turns", "at the end of your turn"]) {
        "turn_end"
    } else if has(&["when you succeed on a saving throw", "when you fail a saving throw", "after you make a saving throw"]) {
        "on_save"
    } else {
        ""
    }
    .to_string();
    if e.when == "on_save" {
        e.made = if t.contains("succeed on a saving throw") { Some(true) } else if t.contains("fail a saving throw") { Some(false) } else { None };
    }
    if e.when == "on_hit" {
        e.weapon = if t.contains("melee weapon") { "melee".into() } else if t.contains("ranged weapon") { "ranged".into() } else { String::new() };
    }
    e.once_per_turn = has(&["once per turn", "once on each of your turns", "once each turn"]);
    e.reaction = e.when != "hit_taken" && t.contains("your reaction");
    e
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formulas_take_the_sheets_numbers() {
        let mut env = Env::new();
        env.set("wis_mod", 3.0).set("pb", 2.0).set("class.cleric.level", 5.0);
        assert_eq!(fill("2d6 + wis_mod", &env), "2d6 + 3");
        assert_eq!(fill("1d8 + mod", &env), "1d8 + mod");
        assert_eq!(fill("class.cleric.level * 2", &env), "5 * 2");
        assert_eq!(fill("d10 + pb", &env), "d10 + 2");
        assert_eq!(fill("4d6kh3", &env), "4d6kh3");
    }

    #[test]
    fn the_text_suggests_what_it_does() {
        // made-up features, in the plain way rules are written
        let e = suggest("As an action, each creature of your choice within 30 feet of you must make a Wisdom saving throw (DC equals 8 + your proficiency bonus + your Wisdom modifier). On a failed save, it takes 2d6 + your Wisdom modifier psychic damage and is frightened of you for 1 minute, or half as much damage on a successful one. It can repeat the saving throw at the end of each of its turns.");
        assert_eq!(e.save, "wis");
        assert_eq!(e.dc, "8 + pb + wis_mod");
        assert_eq!(e.area.as_ref().map(|a| (a.shape.as_str(), a.size)), Some(("sphere", 30)));
        assert_eq!((e.range.as_str(), e.targets.as_str()), ("Self", "area"));
        assert_eq!((e.damage.as_str(), e.damage_type.as_str()), ("2d6 + wis_mod", "psychic"));
        assert!(e.save_half && e.repeat_save);
        assert_eq!(e.condition, "frightened");
        assert_eq!(e.duration, "1 minute");

        let e = suggest("You touch a creature, and it regains 1d8 + your cleric level hit points.");
        assert_eq!((e.range.as_str(), e.heal.as_str()), ("Touch", "1d8 + class.cleric.level"));
        let e = suggest("You exhale a 15-foot cone. Each creature in it makes a Dexterity saving throw, taking 3d6 cold damage.");
        assert_eq!(e.area.as_ref().map(|a| (a.shape.as_str(), a.size)), Some(("cone", 15)));
        assert_eq!((e.save.as_str(), e.damage.as_str(), e.damage_type.as_str()), ("dex", "3d6", "cold"));
        let e = suggest("You gain temporary hit points equal to your proficiency bonus + your Constitution modifier.");
        assert_eq!(e.temp_hp, "pb + con_mod");
        let e = suggest("One creature you can see within 60 feet of you must succeed on a Charisma saving throw or be charmed until the end of your next turn.");
        assert_eq!((e.range.as_str(), e.save.as_str(), e.condition.as_str(), e.duration.as_str()), ("60 feet", "cha", "charmed", "1 round"));
        let e = suggest("Once on each of your turns when you hit a creature with a melee weapon, it takes an extra 1d6 thunder damage.");
        assert_eq!((e.when.as_str(), e.weapon.as_str(), e.once_per_turn), ("on_hit", "melee", true));
        assert_eq!((e.damage.as_str(), e.damage_type.as_str()), ("1d6", "thunder"));
        let e = suggest("When a creature hits you with an attack, you can use your reaction to gain 5 temporary hit points.");
        assert_eq!((e.when.as_str(), e.temp_hp.as_str()), ("hit_taken", "5"));
        let e = suggest("When you damage a creature with a weapon, it takes extra cold damage equal to your wisdom modifier.");
        assert_eq!((e.when.as_str(), e.damage.as_str(), e.damage_type.as_str()), ("on_hit", "wis_mod", "cold"));
        let e = suggest("Each creature within 30 feet must make a constitution saving throw. The DC for this saving throw equals 8 + your proficiency bonus + your charisma modifier. On a failure it takes 3d6 damage.");
        assert_eq!((e.save.as_str(), e.dc.as_str(), e.damage.as_str()), ("con", "8 + pb + cha_mod", "3d6"));
        let e = suggest("When a creature hits you, you can use your reaction to deal fire damage to it equal to your strength modifier.");
        assert_eq!((e.when.as_str(), e.damage.as_str(), e.damage_type.as_str()), ("hit_taken", "str_mod", "fire"));
    }
}
