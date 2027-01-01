//! Items in play: using one up (a potion drunk, a healer's kit), an item's
//! charges and the spells they cast, ammunition shot and found again, and
//! the variant encumbrance rule. The player rolls every die: these run
//! inside the server's `with_dice` like an attack does.

use crate::library::Library;
use crate::model::{Character, ChargeSpell, Charges, InventoryItem, Item, OnUse, Spell, SpellOn};
use crate::play::{ActionResult, ItemPay, RollMode};
use crate::sheet::{Edge, ItemCast, Sheet};
use crate::spellfx::Aim;
use crate::World;

/// What using this item does: its own `on_use`, or for any other
/// consumable nothing the app does (it is used up, the DM has its words).
/// Explosives have their own button.
pub fn on_use_of(item: &Item) -> Option<OnUse> {
    if item.explosive.is_some() {
        return None;
    }
    if let Some(u) = &item.on_use {
        return Some(u.clone());
    }
    (item.kind == "consumable").then(OnUse::default)
}

pub(crate) fn is_potion(item: &Item) -> bool {
    let n = item.name.to_lowercase();
    ["potion", "philter", "elixir", "antitoxin"].iter().any(|w| n.contains(w))
}

/// The button's word: "Drink" for a potion, else "Use", unless it says.
pub fn verb(item: &Item, u: &OnUse) -> String {
    if !u.verb.trim().is_empty() {
        return u.verb.trim().to_string();
    }
    if is_potion(item) { "Drink" } else { "Use" }.to_string()
}

/// It may be used on a creature within 5 feet: it says so, or it is a
/// potion (given to another, who drinks it).
pub fn on_others(item: &Item, u: &OnUse) -> bool {
    u.others || is_potion(item)
}

// ------------------------------------------------------------------ charges

/// An item's charges: its `charges`, or else read from its words, the
/// SRD's way ("This wand has 7 charges", "regains 1d6 + 1 expended charges
/// daily at dawn", "roll a d20. On a 1, ... destroyed", "(save DC 15)",
/// the spells it names with what each costs).
pub fn charges_of(lib: &Library, item: &Item) -> Option<Charges> {
    if let Some(c) = &item.charges {
        // `max = 0`: none, whatever its words say (a figurine's are another's)
        return Some(c.clone()).filter(|c| c.max > 0);
    }
    let text = item.description.to_lowercase();
    let max = charge_count(&text)?;
    let mut c = Charges { max, ..Default::default() };
    if let Some(at) = ["regains ", "regain "].iter().find_map(|w| text.find(w).map(|i| i + w.len())) {
        let rest = &text[at..];
        if let Some(end) = rest.find(" expended charge") {
            let f = rest[..end].trim();
            c.regain = if f == "all" { "all".into() } else { f.to_string() };
        }
    }
    c.destroy = text.contains("last charge, roll a d20. on a 1");
    c.dc = number_after(&text, "save dc of ").or_else(|| number_after(&text, "save dc ")).unwrap_or(0) as i32;
    let upcast = text.contains("for each additional charge");
    // the spells it names; a shorter name inside a longer one ("cure wounds" in
    // "mass cure wounds") counts too when it stands on its own as well
    let mut names: Vec<String> = crate::item_power::spells_named(lib, &item.description).into_iter().map(|(n, _)| n).collect();
    let mut rest = text.clone();
    for n in &names {
        rest = rest.replace(&n.to_lowercase(), " ");
    }
    for s in lib.spells.values().filter(|s| !s.hidden && s.name.contains(' ')) {
        let n = s.name.to_lowercase();
        if !names.iter().any(|x| x.eq_ignore_ascii_case(&s.name)) && names.iter().any(|x| x.to_lowercase().contains(&n)) && rest.contains(&n) {
            names.push(s.name.clone());
        }
    }
    // and any named with a cost right after it, in a list ("fireball (3 charges)")
    for s in lib.spells.values().filter(|s| !s.hidden && s.name.len() > 2) {
        let n = s.name.to_lowercase();
        let costed = text.match_indices(&n).any(|(i, _)| {
            let before = text[..i].chars().next_back().is_some_and(|c| c.is_alphanumeric());
            let after = text[i + n.len()..].trim_start();
            // ("invulnerability" at the end of "globe of invulnerability")
            let longer = names.iter().any(|x| x.len() > n.len() && text[..i + n.len()].ends_with(&x.to_lowercase()));
            !before && !longer && after.starts_with('(') && after.split(')').next().is_some_and(|x| x.contains("charge"))
        });
        if costed && !names.iter().any(|x| x.eq_ignore_ascii_case(&s.name)) {
            names.push(s.name.clone());
        }
    }
    // only the ones it casts: named in words about casting or charges, and not
    // cast on its holder ("a disintegrate spell ... is sufficient to destroy an orb",
    // "the orb casts suggestion on you")
    let said: Vec<&str> = text.split(['.', '\n']).collect();
    names.retain(|n| {
        let n = n.to_lowercase();
        said.iter().filter(|s| s.contains(&n)).any(|s| (s.contains("cast") || s.contains("charge")) && !s.contains(&format!("casts {n} on you")))
    });
    for name in names {
        let Some(sp) = lib.spells.values().find(|s| s.name.eq_ignore_ascii_case(&name)) else { continue };
        let mut cs = ChargeSpell { spell: sp.id.clone(), cost: 1, upcast, ..Default::default() };
        // the mention with a cost after it ("cure wounds" both alone and in "mass cure wounds")
        let lower = name.to_lowercase();
        let spots: Vec<usize> = text.match_indices(&lower).map(|(i, _)| i).filter(|i| !text[..*i].ends_with(|c: char| c.is_alphanumeric()) && !text[*i + lower.len()..].starts_with(|c: char| c.is_alphanumeric())).collect();
        let at = spots.iter().copied().find(|i| text[i + lower.len()..].trim_start().starts_with('(')).or(spots.first().copied());
        let Some(at) = at else { continue };
        // its sentence: "expend 2 of the ring's charges to cast dominate monster",
        // "cast ... without using any charges", "... at will"
        let start = text[..at].rfind(['.', '\n']).map(|i| i + 1).unwrap_or(0);
        let end = text[at..].find(['.', '\n']).map(|i| at + i).unwrap_or(text.len());
        let sentence = &text[start..end];
        if sentence.contains("without using any charges") || sentence.contains("at will") {
            cs.at_will = true;
            cs.upcast = false;
        } else if let Some(n) = number_after(sentence, "expend ") {
            cs.cost = n.max(1);
        }
        // "cure wounds (1 charge per spell level, up to 4th)", "fireball (3 charges)",
        // "fireball (7th-level version, 7 charges)"
        let after = text[at + lower.len()..].trim_start();
        if let Some(inside) = after.strip_prefix('(').and_then(|r| r.split(')').next()) {
            if inside.contains("per spell level") {
                cs.per_level = true;
                cs.upcast = false;
                cs.max_level = number_after(inside, "up to ").unwrap_or(0);
            } else if let Some(n) = number_before(inside, " charge") {
                cs.cost = n;
                cs.upcast = false;
                cs.at_will = false;
            }
            if let Some(l) = ["th-level", "st-level", "nd-level", "rd-level"].iter().find_map(|k| number_before(inside, k)) {
                cs.level = l;
            }
        }
        c.spells.push(cs);
    }
    Some(c).filter(|c| c.max > 0)
}

/// The number just before `tail` in `text` ("7 charges": 7).
fn number_before(text: &str, tail: &str) -> Option<u32> {
    let at = text.find(tail)?;
    let digits: String = text[..at].chars().rev().take_while(|c| c.is_ascii_digit()).collect::<Vec<_>>().into_iter().rev().collect();
    digits.parse().ok()
}

/// "has 7 charges", "starts with 36 charges".
fn charge_count(text: &str) -> Option<u32> {
    let words: Vec<&str> = text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    // "has 7 charges", "1 of its 3 charges"
    if let Some(n) = words.windows(3).find(|w| matches!(w[0], "has" | "have" | "with" | "its") && w[2] == "charges").and_then(|w| w[1].parse().ok()) {
        return Some(n);
    }
    // "has 1d4 - 1 charges": the most it can have (the DM rolls, and sets what is left)
    let at = text.find(" charges")?;
    let lead = text[..at].rsplit("has ").next()?;
    let mut parts = lead.split_whitespace();
    let (n, sides) = parts.next()?.split_once('d')?;
    let most = n.parse::<i64>().ok()? * sides.parse::<i64>().ok()?;
    let more = match (parts.next(), parts.next().and_then(|x| x.parse::<i64>().ok()), parts.next()) {
        (None, _, _) => 0,
        (Some("+"), Some(k), None) => k,
        (Some("-"), Some(k), None) => -k,
        _ => return None,
    };
    u32::try_from(most + more).ok().filter(|n| *n > 0)
}

/// The number right after `lead` in `text`.
fn number_after(text: &str, lead: &str) -> Option<u32> {
    let at = text.find(lead)?;
    let digits: String = text[at + lead.len()..].chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().ok()
}

/// What casting `spell` from it with `charges` comes to: the level it is
/// cast at, and the charges it takes (more than it can take: the most).
pub fn cast_cost(cs: &ChargeSpell, spell: &Spell, charges: u32) -> Result<(u32, u32), String> {
    let top = if cs.max_level > 0 { cs.max_level } else { 9 };
    let own = if cs.level > 0 { cs.level.max(spell.level) } else { spell.level };
    if cs.at_will {
        return Ok((own, 0));
    }
    if cs.per_level {
        let level = charges.max(spell.level.max(1));
        if level > top {
            return Err(format!("{} goes up to level {top} from it", spell.name));
        }
        return Ok((level, level));
    }
    let cost = cs.cost.max(1);
    if cs.upcast {
        let n = charges.max(cost).min(cost + top.saturating_sub(own));
        return Ok((own + (n - cost), n));
    }
    Ok((own, cost))
}

fn item_cast(lib: &Library, c: &Charges, cs: &ChargeSpell) -> Option<ItemCast> {
    let sp = lib.spells.get(&cs.spell).filter(|s| !s.hidden)?;
    let top = if cs.max_level > 0 { cs.max_level } else { 9 };
    let (level, cost) = cast_cost(cs, sp, 0).ok()?;
    let most = if cs.at_will {
        0
    } else if cs.per_level {
        top.min(c.max)
    } else if cs.upcast {
        (cost + top.saturating_sub(level)).min(c.max)
    } else {
        cost
    };
    Some(ItemCast { spell: sp.id.clone(), name: sp.name.clone(), level, cost, most: most.max(cost), dc: c.dc, ..Default::default() })
}

// ------------------------------------------------------------------ ammunition

/// What a weapon with the ammunition property shoots, as a word in the
/// ammunition's name: its `ammo`, else by the weapon. None: it shoots
/// nothing, or nothing the app can count.
pub fn ammo_word(item: &Item) -> Option<String> {
    let w = item.weapon.as_ref()?;
    // a bow that makes its own arrows never runs out
    if !w.properties.iter().any(|p| p.eq_ignore_ascii_case("ammunition")) || ["it produces its own", "requires no ammunition"].iter().any(|x| item.description.to_lowercase().contains(x)) {
        return None;
    }
    if !w.ammo.trim().is_empty() {
        return Some(w.ammo.trim().to_lowercase());
    }
    let id = format!("{} {}", item.id, item.name).to_lowercase();
    let word = if id.contains("crossbow") {
        "bolt"
    } else if id.contains("blowgun") {
        "needle"
    } else if id.contains("sling") {
        "bullet"
    } else if id.contains("bow") {
        "arrow"
    } else {
        return None;
    };
    Some(word.into())
}

/// "arrow", "arrows".
pub fn plural(word: &str, n: u32) -> String {
    if n == 1 || word.is_empty() || word.ends_with('s') {
        word.to_string()
    } else {
        format!("{word}s")
    }
}

/// Pieces in one of it: "Arrows (20)" or `arrows_20` hold 20.
pub fn bundle(item: &Item) -> u32 {
    let from_id = item.id.rsplit('_').next().and_then(|n| n.parse::<u32>().ok());
    let from_name = item.name.rsplit('(').next().and_then(|r| r.split(')').next()).and_then(|n| n.trim().parse::<u32>().ok());
    from_id.or(from_name).filter(|n| *n > 0).unwrap_or(1)
}

/// This stack is ammunition of that word.
fn shoots(lib: &Library, inv: &InventoryItem, word: &str) -> bool {
    if inv.custom || inv.qty == 0 || inv.hidden {
        return false;
    }
    let Some(item) = lib.items.get(&inv.item) else { return false };
    if item.kind != "ammunition" {
        return false;
    }
    let has = |s: &str| s.to_lowercase().contains(word);
    has(&item.id) || has(&item.name) || (!inv.base.is_empty() && has(&inv.base))
}

/// Pieces left in a stack of ammunition.
fn pieces(lib: &Library, inv: &InventoryItem) -> u32 {
    let b = lib.items.get(&inv.item).map(bundle).unwrap_or(1);
    (inv.qty * b).saturating_sub(inv.spent)
}

/// The bonus of the magic ammunition this weapon shoots next: a stack in
/// hand (equipped) of *Ammunition, +1* and the like. 0 with none.
pub fn magic_ammo(lib: &Library, ch: &Character, weapon: &Item) -> i32 {
    let Some(word) = ammo_word(weapon) else { return 0 };
    ch.inventory.iter().filter(|i| i.equipped && shoots(lib, i, &word) && pieces(lib, i) > 0).filter_map(|i| lib.items.get(&i.item)).map(|i| i.bonus).find(|b| *b > 0).unwrap_or(0)
}

/// Pieces of this ammunition a character carries.
pub fn ammo_left(lib: &Library, ch: &Character, word: &str) -> u32 {
    ch.inventory.iter().filter(|i| shoots(lib, i, word)).map(|i| pieces(lib, i)).sum()
}

/// What a stack shows besides its name: its button, charges, ammunition
/// and the spells it casts.
#[derive(Debug, Clone, Default)]
pub struct LineExtras {
    pub use_verb: String,
    pub use_on_others: bool,
    pub charges: Option<(u32, u32)>,
    pub ammo: Option<u32>,
    pub casts: Vec<ItemCast>,
    pub regain: String,
    pub switch: bool,
    pub lit: bool,
}

pub fn line_extras(lib: &Library, inv: &InventoryItem) -> LineExtras {
    let mut x = LineExtras::default();
    if inv.custom {
        return x;
    }
    let Some(item) = lib.item_for(inv) else { return x };
    // one that needs attunement does nothing until attuned: no charges, no spells
    if item.requires_attunement && !inv.attuned {
        return x;
    }
    if let Some(u) = on_use_of(&item) {
        x.use_verb = verb(&item, &u);
        x.use_on_others = on_others(&item, &u);
        if u.uses > 1 {
            x.charges = Some((u.uses.saturating_sub(inv.spent), u.uses));
        }
    }
    if let Some(c) = charges_of(lib, &item) {
        x.charges = Some((c.max.saturating_sub(inv.spent), c.max));
        x.casts = c.spells.iter().filter_map(|cs| item_cast(lib, &c, cs)).collect();
        x.regain = c.regain.clone();
    }
    if crate::wilds::THROWN.contains(&item.id.as_str()) {
        x.use_verb = "Throw".into();
        x.use_on_others = true;
    }
    // a spell scroll: its one spell
    if let Some(sp) = crate::scrolls::scroll_spell(lib, inv, &item) {
        let (dc, _) = crate::scrolls::scroll_numbers(sp.level);
        x.casts.push(ItemCast { spell: sp.id.clone(), name: sp.name.clone(), level: sp.level, cost: 0, most: 0, dc, limit: "the scroll is used up".into(), ..Default::default() });
    }
    // its powers, and spells it casts without charges
    let more = crate::item_magic::casts(lib, &item, inv);
    if !more.is_empty() && item.on_use.is_none() {
        x.use_verb.clear();
    }
    x.casts.extend(more);
    x.switch = crate::item_magic::switch_of(&item).is_some();
    x.lit = crate::item_magic::is_lit(&item, inv);
    if item.kind == "ammunition" {
        x.ammo = Some(pieces(lib, inv));
    }
    x
}

// ------------------------------------------------------------------ encumbrance

/// The SRD's variant encumbrance, on a sheet: past 5 times Strength in
/// pounds 10 feet slower; past 10 times, 20 feet slower and disadvantage
/// on Strength, Dexterity and Constitution checks, saves and attacks.
pub fn variant_encumbrance(s: &mut Sheet) {
    if !s.encumbrance.is_empty() {
        return;
    }
    // with this variant the armor table's Strength column is ignored
    const ARMOR: &str = "-10 ft: armor Strength requirement not met";
    if s.notes.get("speed").is_some_and(|n| n.iter().any(|x| x == ARMOR)) {
        s.speed += 10;
        for v in s.speeds.values_mut() {
            *v += 10;
        }
        if let Some(n) = s.notes.get_mut("speed") {
            n.retain(|x| x != ARMOR);
        }
    }
    let strength = s.abilities.str as f64;
    let (slower, heavy) = if s.total_weight > 10.0 * strength {
        (20, true)
    } else if s.total_weight > 5.0 * strength {
        (10, false)
    } else {
        return;
    };
    let limit = if heavy { 10 } else { 5 } * s.abilities.str;
    s.speed = (s.speed - slower).max(0);
    for v in s.speeds.values_mut() {
        *v = (*v - slower).max(0);
    }
    s.notes.entry("speed".into()).or_default().push(format!("-{slower} ft: carrying more than {limit} lb"));
    if heavy {
        s.encumbrance = format!("heavily encumbered (over {limit} lb): speed -{slower} ft, disadvantage on Str, Dex and Con checks, saves and attacks");
        for a in ["str", "dex", "con"] {
            for t in [format!("check.{a}"), format!("save.{a}")] {
                s.edges.push(Edge { target: t, advantage: false, when: String::new(), source: "Heavily encumbered".into() });
            }
        }
        for at in &mut s.attacks {
            at.disadvantage.push("heavily encumbered".into());
            at.notes.push("disadvantage: heavily encumbered".into());
        }
    } else {
        s.encumbrance = format!("encumbered (over {limit} lb): speed -{slower} ft");
    }
}

// ------------------------------------------------------------------ at the table

impl World {
    /// The stack of an item a character can use: in their pack, not the DM's secret.
    pub(crate) fn stack_of(&self, character: &str, item: &str) -> Result<(usize, InventoryItem, Item), String> {
        let ch = self.campaign.character(character).ok_or("no such character")?;
        let at = ch.inventory.iter().position(|i| i.item == item && !i.custom && i.qty > 0 && !i.hidden).ok_or("you don't carry that")?;
        let inv = ch.inventory[at].clone();
        let it = self.library.item_for(&inv).map(|c| c.into_owned()).ok_or("that item isn't in the library")?;
        Ok((at, inv, it))
    }

    /// One fewer of a stack; with uses in each (a healer's kit), one use fewer.
    pub(crate) fn use_up(&mut self, character: &str, item: &str, uses: u32) {
        let Some(ch) = self.campaign.character_mut(character) else { return };
        let Some(at) = ch.inventory.iter().position(|i| i.item == item && !i.custom && i.qty > 0) else { return };
        let inv = &mut ch.inventory[at];
        inv.spent += 1;
        if inv.spent >= uses.max(1) {
            inv.spent = 0;
            inv.qty -= 1;
            if inv.qty == 0 {
                ch.inventory.remove(at);
            }
        }
    }

    /// A formula rolled by whoever uses the item (their own dice when
    /// they roll them), with what it is for.
    fn item_roll(&mut self, formula: &str, about: String) -> Result<i32, String> {
        self.rng.about(about);
        let r = crate::expr::roll(formula, &crate::expr::Env::new(), &mut self.rng).map_err(|e| e.to_string())?;
        Ok(r.int().max(0) as i32)
    }

    /// How long it lasts, in rounds: "1 hour", or "1d4 hours" with the dice rolled.
    fn lasting(&mut self, duration: &str, about: &str) -> Result<Option<u32>, String> {
        let d = duration.trim();
        if d.is_empty() {
            return Ok(None);
        }
        let (first, rest) = d.split_once(' ').unwrap_or((d, ""));
        let said = if first.contains('d') && first.chars().any(|c| c.is_ascii_digit()) {
            let n = self.item_roll(first, format!("{about}: how long it lasts"))?;
            format!("{n} {rest}")
        } else {
            d.to_string()
        };
        Ok(crate::spellfx::rounds(&Spell { duration: said, ..Default::default() }))
    }

    /// Something lasting on a creature: put on its token in a fight, on
    /// the character out of one. A note for the log (", invisible").
    pub(crate) fn hold_on(&mut self, target: &str, e: SpellOn) -> String {
        if self.campaign.encounter.find(target).is_some() {
            return self.put_effect(target, e);
        }
        let id = self.next_effect_id();
        let Some(ch) = self.campaign.character_mut(target) else { return String::new() };
        ch.spell_effects.retain(|x| x.spell != e.spell);
        let mut added = Vec::new();
        for k in &e.conditions {
            if !ch.conditions.contains(k) {
                ch.conditions.push(k.clone());
                added.push(k.clone());
            }
        }
        ch.spell_effects.push(SpellOn { id, ..e });
        if added.is_empty() {
            String::new()
        } else {
            format!(", {}", added.join(", "))
        }
    }

    /// A creature at 0 hit points made stable; a line, or why not.
    fn stabilize(&mut self, target: &str) -> Result<String, String> {
        let name = self.who_is(target);
        if let Some(pc) = self.pc_of(target) {
            return self.stabilize_pc(&pc, &name);
        }
        if let Some(c) = self.campaign.encounter.find(target).cloned() {
            if c.hp > 0 {
                return Err(format!("{name} isn't dying"));
            }
            if c.is_dead() || c.conditions.iter().any(|x| x == "stable") {
                return Err(format!("{name} is past helping"));
            }
            if let Some(c) = self.campaign.encounter.find_mut(target) {
                c.conditions.push("stable".into());
            }
            return Ok(format!("{name} is stable"));
        }
        self.stabilize_pc(target, &name)
    }

    /// [`Self::stabilize`] for a character, by their id.
    fn stabilize_pc(&mut self, target: &str, name: &str) -> Result<String, String> {
        let ch = self.campaign.character(target).ok_or("no such creature")?;
        if ch.hp.current > 0 {
            return Err(format!("{name} isn't dying"));
        }
        if ch.is_dead() || ch.conditions.iter().any(|x| x == "stable") {
            return Err(format!("{name} is already {}", if ch.is_dead() { "dead" } else { "stable" }));
        }
        let cid = self.pc_combatant(target);
        if let Some(ch) = self.campaign.character_mut(target) {
            ch.conditions.push("stable".into());
            ch.death_saves = Default::default();
        }
        if let Some(c) = cid.and_then(|cid| self.campaign.encounter.find_mut(&cid)) {
            if !c.conditions.iter().any(|x| x == "stable") {
                c.conditions.push("stable".into());
            }
        }
        Ok(format!("{name} is stable"))
    }

    /// Use up an item a character carries (drink a potion, use a healer's
    /// kit): on themselves, or on `target` (a combatant, or a character out
    /// of a fight) within 5 feet when the item allows. In a fight, only on
    /// their turn. The player rolls its dice.
    pub fn pc_use_item(&mut self, character: &str, item: &str, target: &str) -> Result<ActionResult, String> {
        // a flask that is thrown: an attack at whoever was picked
        if crate::wilds::THROWN.contains(&item) {
            if target.trim().is_empty() || target == character {
                return Err("pick who to throw it at (a creature within 20 feet)".into());
            }
            return self.pc_throw(character, item, target, crate::play::RollMode::Normal);
        }
        // drinking a potion, using an item: an action in a fight
        match self.pc_combatant(character) {
            Some(cid) => {
                // Fast Hands: a thief's bonus action will do
                let cost = self.budget_object(&cid, character);
                self.costing(&cid, cost, |w| w.pc_use_item_now(character, item, target))
            }
            None => self.pc_use_item_now(character, item, target),
        }
    }

    fn pc_use_item_now(&mut self, character: &str, item: &str, target: &str) -> Result<ActionResult, String> {
        let (_, inv, it) = self.stack_of(character, item)?;
        let u = on_use_of(&it).ok_or_else(|| format!("{} isn't used up like that", it.name))?;
        let ch = self.campaign.character(character).ok_or("no such character")?.clone();
        if ch.is_dead() || ch.hp.current <= 0 {
            return Err(format!("{} is down", ch.name));
        }
        if it.requires_attunement && !inv.attuned {
            return Err(format!("attune to {} first", it.name));
        }
        let me = self.my_turn_if_fighting(character)?;
        if !it.rarity.trim().is_empty() && me.as_deref().is_some_and(|m| self.no_magic(m)) {
            return Err(format!("you are in an antimagic field: {} does nothing here", it.name));
        }
        let mut target = if target.is_empty() || target == character { me.clone().unwrap_or_else(|| character.to_string()) } else { target.to_string() };
        if let Some(cid) = self.pc_combatant(&target) {
            target = cid;
        }
        let mine = me.as_deref() == Some(target.as_str()) || target == character;
        if !mine {
            if !on_others(&it, &u) && !u.stabilize {
                return Err(format!("{} is for yourself", it.name));
            }
            if self.campaign.encounter.find(&target).is_none() && self.campaign.character(&target).is_none() {
                return Err("no such creature".into());
            }
            if let Some(m) = &me {
                if !self.within(m, &target, 5) {
                    return Err(format!("{} is out of reach: within 5 feet", self.who_is(&target)));
                }
            }
        }
        let tname = self.who_is(&target);
        let pc_target = self.pc_of(&target).or_else(|| self.campaign.character(&target).map(|c| c.id.clone()));
        // the stabilizing comes first: no use spent on someone who isn't dying
        let mut parts: Vec<String> = Vec::new();
        if u.stabilize {
            parts.push(self.stabilize(&target)?);
        }
        let about = it.name.clone();
        let mut total = 0;
        if !u.heal.trim().is_empty() {
            let n = self.item_roll(&u.heal, format!("{about}: hit points"))?;
            total = n as i64;
            let got = self.heal_someone(&target, n);
            parts.push(format!("{tname} regains {got} hit points ({n})"));
        }
        if !u.temp_hp.trim().is_empty() {
            let n = self.item_roll(&u.temp_hp, format!("{about}: temporary hit points"))?;
            let took = if self.campaign.encounter.find(&target).is_some() {
                self.gain_temp_hp(&target, n)
            } else {
                match self.campaign.character_mut(&target) {
                    Some(c) if c.hp.temp < n => {
                        c.hp.temp = n;
                        true
                    }
                    _ => false,
                }
            };
            parts.push(if took { format!("{n} temporary hit points") } else { format!("{n} temporary hit points (no more than {tname} has)") });
        }
        let mut damage = 0;
        if !u.damage.trim().is_empty() {
            let n = self.item_roll(&u.damage, format!("{about}: damage"))?;
            damage = n;
            if self.campaign.encounter.find(&target).is_some() {
                let (lost, note) = self.deal_damage(&target, n, &u.damage_type);
                parts.push(format!("{tname} takes {lost} {}{note}", u.damage_type));
            } else {
                let c = self.campaign.character_mut(&target).ok_or("no such creature")?;
                let soak = c.hp.temp.min(n);
                c.hp.temp -= soak;
                c.hp.current -= n - soak;
                parts.push(format!("{tname} takes {n} {}", u.damage_type));
                // out of a beast's shape when its hit points run out
                if let Some(c) = self.campaign.character_mut(&target).filter(|c| c.wild_shape.is_some() && c.hp.current <= 0) {
                    let over = -c.hp.current;
                    c.hp.current = 0;
                    let line = self.shape_breaks(&target, "", over);
                    parts.push(line.trim_start_matches(" · ").to_string());
                }
            }
        }
        let rounds = self.lasting(&u.duration, &about)?;
        // what lasts: its numbers, its conditions, and a spell's (Bless)
        let mut hold = SpellOn {
            spell: format!("item:{}", it.id),
            name: it.name.clone(),
            by: self.campaign.encounter.find(&target).map(|c| c.id.clone()).unwrap_or_default(),
            by_pc: pc_target.clone().unwrap_or_default(),
            rounds_left: rounds,
            modifiers: u.modifiers.iter().map(|m| crate::model::Modifier { source: it.name.clone(), ..m.clone() }).collect(),
            ..Default::default()
        };
        if let Some(sp) = self.library.spells.get(&u.spell).cloned() {
            if let Some(h) = crate::spell_effects::hold_of(&sp, sp.level, 0) {
                hold.modifiers.extend(h.modifiers.into_iter().map(|m| crate::model::Modifier { source: it.name.clone(), ..m }));
                hold.conditions.extend(h.conditions);
            }
        }
        let conditions: Vec<String> = u.condition.split(',').map(|c| c.trim().to_lowercase()).filter(|c| !c.is_empty()).collect();
        if u.save.trim().is_empty() {
            hold.conditions.extend(conditions);
            if !hold.modifiers.is_empty() || !hold.conditions.is_empty() {
                let note = self.hold_on(&target, hold);
                parts.push(format!("{} on {tname}{}", it.name, note.replacen(", ", ": ", 1)));
            }
        } else {
            // a save: what fails lands, and is saved against again
            hold.conditions = conditions;
            hold.repeat_save = if u.repeat_save { u.save.trim().to_lowercase() } else { String::new() };
            hold.dc = u.dc;
            if self.campaign.encounter.find(&target).is_some() {
                let (_, line) = self.feature_save_with(&target, u.save.trim(), u.dc, &it.name, Some(hold), "");
                parts.push(line);
            } else {
                parts.push(format!("{tname} makes a DC {} {} saving throw (your DM asks for it)", u.dc, crate::sheet::ability_name(u.save.trim())));
            }
        }
        if !u.cures.trim().is_empty() {
            let gone: Vec<String> = u.cures.split(',').map(|c| c.trim().to_lowercase()).filter(|c| !c.is_empty()).collect();
            if let Some(c) = self.campaign.encounter.find_mut(&target) {
                c.conditions.retain(|x| !gone.contains(x));
            }
            if let Some(c) = pc_target.as_deref().and_then(|pc| self.campaign.character_mut(pc)) {
                c.conditions.retain(|x| !gone.contains(x));
            }
            parts.push(format!("{tname} is no longer {}", gone.join(" or ")));
        }
        if !u.note.trim().is_empty() {
            parts.push(u.note.trim().to_string());
        }
        let quiet = parts.is_empty();
        self.use_up(character, item, u.uses);
        let verb = verb(&it, &u).to_lowercase();
        let mut text = if mine { format!("{verb}s {}", it.name) } else { format!("uses {} on {tname}", it.name) };
        if verb == "drink" && !mine {
            text = format!("gives {} to {tname}", it.name);
        }
        if !parts.is_empty() {
            text.push_str(": ");
            text.push_str(&parts.join(" · "));
        }
        if quiet {
            // nothing the app does: the DM has its words
            text.push_str(" (your DM tells what it does)");
            let words = crate::describe::describe(&self.library, crate::Kind::Item, &it.id).unwrap_or_default();
            self.campaign.say_both(&ch.name, text.clone(), format!("{} {text}\n{words}", ch.name), "item");
        } else {
            self.campaign.say(&ch.name, text.clone(), "item");
        }
        self.sync_combatant_from_pc(character);
        if let Some(pc) = &pc_target {
            self.sync_combatant_from_pc(pc);
        }
        self.touch();
        Ok(ActionResult { text, total, damage, ..Default::default() })
    }

    /// Cast a spell from an item's charges (a Wand of Fireballs): `charges`
    /// to spend (more raise the level where the item allows; fewer than it
    /// takes count as the least). The item's DC, else the wielder's own.
    /// Spending the last charge of one that can be destroyed rolls its d20.
    #[allow(clippy::too_many_arguments)]
    pub fn pc_item_cast(&mut self, character: &str, item: &str, spell: &str, charges: u32, targets: &[String], aim: Option<&Aim>, mode: RollMode) -> Result<ActionResult, String> {
        self.pc_item_cast_with(character, item, spell, charges, targets, aim, mode, None)
    }

    /// [`Self::pc_item_cast`], with the creatures picked for one that calls some.
    #[allow(clippy::too_many_arguments)]
    pub fn pc_item_cast_with(&mut self, character: &str, item: &str, spell: &str, charges: u32, targets: &[String], aim: Option<&Aim>, mode: RollMode, call: Option<&crate::calling::CallPick>) -> Result<ActionResult, String> {
        let (_, inv, it) = self.stack_of(character, item)?;
        // a spell scroll: read, and gone
        if crate::scrolls::scroll_spell(&self.library, &inv, &it).is_some_and(|s| s.id == spell) {
            return self.pc_read_scroll(character, item, targets, aim, mode);
        }
        // one for the wielder alone: whoever was picked for something else doesn't count
        let own = self.library.spells.get(spell).is_some_and(|s| s.area.is_none() && s.range.trim().to_lowercase().starts_with("self"));
        let targets: &[String] = if own { &[] } else { targets };
        let c = charges_of(&self.library, &it).unwrap_or_default();
        if !c.spells.iter().any(|s| s.spell == spell) {
            return self.pc_item_power(character, &inv, &it, spell, charges, targets, aim, mode, call);
        }
        if it.requires_attunement && !inv.attuned {
            return Err(format!("attune to {} first", it.name));
        }
        let cs = c.spells.iter().find(|s| s.spell == spell).cloned().ok_or_else(|| format!("{} doesn't cast that", it.name))?;
        let mut sp = self.library.spells.get(spell).filter(|s| !s.hidden).cloned().ok_or("no such spell")?;
        crate::item_magic::cast_as_told(&mut sp, &it.description.to_lowercase());
        let (level, cost) = cast_cost(&cs, &sp, charges)?;
        let left = c.max.saturating_sub(inv.spent);
        if left < cost {
            return Err(format!("{} has {left} {} left; that takes {cost}", it.name, if left == 1 { "charge" } else { "charges" }));
        }
        let sheet = self.sheet(character).ok_or("no such character")?;
        let ch = self.campaign.character(character).ok_or("no such character")?.clone();
        let block = crate::play::casting_block(&self.library, &sheet, &sp).or_else(|| sheet.spellcasting.first().cloned());
        let name = if inv.name.is_empty() { it.name.clone() } else { inv.name.clone() };
        let mut by = match (c.dc, &block) {
            (dc, b) if dc > 0 => ItemPay { item: name.clone(), dc, attack: if c.attack != 0 { c.attack } else { dc - 8 }, ability_mod: if c.ability_mod != 0 { c.ability_mod } else { b.as_ref().map(|b| b.ability_mod).unwrap_or(0) }, ..Default::default() },
            (_, Some(b)) => ItemPay { item: name.clone(), dc: b.save_dc, attack: b.attack_bonus, ability_mod: b.ability_mod, ..Default::default() },
            (_, None) => ItemPay { item: name.clone(), dc: 8 + sheet.proficiency_bonus, attack: sheet.proficiency_bonus, ability_mod: 0, ..Default::default() },
        };
        by.opts.call = call.cloned();
        if let Some(me) = self.pc_combatant(character).filter(|m| !self.no_magic(m)) {
            if let Some(r) = self.pain_gate(&me, &sp, level, &format!("{item}|{cost}")) {
                self.touch();
                return Ok(r);
            }
        }
        let mut r = self.cast_spell(character, &sheet, &ch, &sp, level, targets, aim, mode, &by)?;
        if let Some(i) = self.campaign.character_mut(character).and_then(|ch| ch.inventory.iter_mut().find(|i| i.item == item && !i.custom && i.qty > 0)) {
            i.spent += cost;
        }
        let now = left - cost;
        let mut line = format!("{name}: {now} of {} charges left", c.max);
        if now == 0 && cost > 0 && c.destroy {
            line = self.last_charge(character, item, &name);
        }
        if now == 0 && cost > 0 && c.vanish {
            self.used_up(character, item);
            line = format!("{name}: used up");
        }
        self.campaign.say(&ch.name, line.clone(), "item");
        r.text.push_str(&format!(" · {line}"));
        self.touch();
        Ok(r)
    }

    /// The last charge of one that can be destroyed: its d20. What happened.
    pub(crate) fn last_charge(&mut self, character: &str, item: &str, name: &str) -> String {
        self.rng.about(format!("{name}: its last charge (on a 1 it is destroyed)"));
        let d = self.rng.roll_die(20);
        if d != 1 {
            return format!("{name}: its last charge, and {d} on the d20: it holds");
        }
        self.used_up(character, item);
        format!("{name}: its last charge, and a 1 on the d20: it is destroyed")
    }

    /// One of these is gone.
    fn used_up(&mut self, character: &str, item: &str) {
        if let Some(ch) = self.campaign.character_mut(character) {
            if let Some(at) = ch.inventory.iter().position(|i| i.item == item && !i.custom && i.qty > 0) {
                ch.inventory[at].spent = 0;
                ch.inventory[at].qty -= 1;
                if ch.inventory[at].qty == 0 {
                    ch.inventory.remove(at);
                }
            }
        }
    }

    /// A long rest counts as a dawn: charges that all come back do; those
    /// that come back by a roll are owed, for the player to roll.
    pub(crate) fn dawn_for(&mut self, character: &str) {
        let lib = &self.library;
        let Some(ch) = self.campaign.characters.iter_mut().find(|c| c.id == character) else { return };
        for inv in ch.inventory.iter_mut() {
            // powers used come back a dawn nearer; what burned has gone out
            inv.used.retain(|_, n| {
                *n = n.saturating_sub(1);
                *n > 0
            });
            inv.lit = false;
        }
        for inv in ch.inventory.iter_mut().filter(|i| !i.custom && i.spent > 0) {
            let Some(c) = lib.item_for(inv).and_then(|it| charges_of(lib, &it)) else { continue };
            match c.regain.as_str() {
                "" => {}
                "all" => inv.spent = 0,
                _ => inv.dawn = true,
            }
        }
    }

    /// The charges a dawn brought back to an item, rolled by the player.
    pub fn pc_recharge(&mut self, character: &str, item: &str) -> Result<ActionResult, String> {
        let (_, inv, it) = self.stack_of(character, item)?;
        if !inv.dawn {
            return Err(format!("{} has no charges coming back yet: they do at dawn (a long rest)", it.name));
        }
        let c = charges_of(&self.library, &it).ok_or_else(|| format!("{} has no charges", it.name))?;
        let n = self.item_roll(&c.regain, format!("{}: charges back at dawn", it.name))?;
        let name = self.campaign.character(character).map(|c| c.name.clone()).unwrap_or_default();
        let mut left = 0;
        if let Some(i) = self.campaign.character_mut(character).and_then(|ch| ch.inventory.iter_mut().find(|i| i.item == item && !i.custom && i.qty > 0)) {
            i.spent = i.spent.saturating_sub(n.max(0) as u32);
            i.dawn = false;
            left = c.max.saturating_sub(i.spent);
        }
        let text = format!("{} regains {n} charges at dawn ({left} of {})", it.name, c.max);
        self.campaign.say(&name, text.clone(), "item");
        self.touch();
        Ok(ActionResult { text, total: n as i64, ..Default::default() })
    }

    /// One piece of ammunition shot: from a stack in hand (equipped) first.
    pub(crate) fn spend_ammo(&mut self, character: &str, word: &str) {
        let lib = &self.library;
        let Some(ch) = self.campaign.characters.iter_mut().find(|c| c.id == character) else { return };
        // (magic ammunition in hand goes first: its bonus is on the attack)
        let pick = ch.inventory.iter().position(|i| i.equipped && shoots(lib, i, word) && lib.items.get(&i.item).is_some_and(|x| x.bonus > 0)).or_else(|| ch.inventory.iter().position(|i| i.equipped && shoots(lib, i, word))).or_else(|| ch.inventory.iter().position(|i| shoots(lib, i, word)));
        let Some(at) = pick else { return };
        let b = lib.items.get(&ch.inventory[at].item).map(bundle).unwrap_or(1);
        let id = ch.inventory[at].item.clone();
        let inv = &mut ch.inventory[at];
        inv.spent += 1;
        if inv.spent >= b {
            inv.spent = 0;
            inv.qty -= 1;
            if inv.qty == 0 {
                ch.inventory.remove(at);
            }
        }
        *ch.ammo_spent.entry(id).or_insert(0) += 1;
    }

    /// After a fight: half the ammunition shot is found again (a minute's search).
    pub fn pc_recover_ammo(&mut self, character: &str) -> Result<ActionResult, String> {
        if self.campaign.encounter.active && self.pc_combatant(character).is_some() {
            return Err("after the fight: there's no time to look now".into());
        }
        let ch = self.campaign.character(character).ok_or("no such character")?;
        if ch.ammo_spent.is_empty() {
            return Err("no ammunition to look for".into());
        }
        let name = ch.name.clone();
        let spent = ch.ammo_spent.clone();
        let lib = &self.library;
        let mut found = Vec::new();
        let ch = self.campaign.characters.iter_mut().find(|c| c.id == character).ok_or("no such character")?;
        for (id, n) in &spent {
            let back = n / 2;
            let item = lib.items.get(id);
            let b = item.map(bundle).unwrap_or(1);
            let what = item.map(|i| i.name.clone()).unwrap_or_else(|| id.clone());
            found.push(format!("{back} of {n} from {what}"));
            if back == 0 {
                continue;
            }
            match ch.inventory.iter_mut().find(|i| i.item == *id && !i.custom) {
                Some(inv) => {
                    let total = (inv.qty * b).saturating_sub(inv.spent) + back;
                    inv.qty = total.div_ceil(b);
                    inv.spent = inv.qty * b - total;
                }
                None => {
                    let qty = back.div_ceil(b);
                    ch.inventory.push(InventoryItem { item: id.clone(), qty, spent: qty * b - back, ..Default::default() });
                }
            }
        }
        ch.ammo_spent.clear();
        let text = format!("looks over the field for ammunition: {}", found.join(", "));
        self.campaign.say(&name, text.clone(), "item");
        self.touch();
        Ok(ActionResult { text, ..Default::default() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wand() -> Item {
        Item {
            id: "wand_of_sparks".into(),
            name: "Wand of Sparks".into(),
            kind: "wondrous".into(),
            description: "This wand has 5 charges. While holding it, you can use an action to expend 1 or more of its charges to cast the zap spell (save DC 12) from it. You can increase the spell slot level by one for each additional charge you expend.\n\nThe wand regains 1d4 + 1 expended charges daily at dawn. If you expend the wand's last charge, roll a d20. On a 1, the wand crumbles into ashes and is destroyed.".into(),
            ..Default::default()
        }
    }

    #[test]
    fn charges_are_read_from_the_words() {
        let mut lib = Library::default();
        lib.spells.insert("zap".into(), Spell { id: "zap".into(), name: "Zap".into(), level: 2, ..Default::default() });
        let c = charges_of(&lib, &wand()).unwrap();
        assert_eq!((c.max, c.regain.as_str(), c.destroy, c.dc), (5, "1d4 + 1", true, 12));
        assert_eq!(c.spells.len(), 1);
        assert!(c.spells[0].upcast);
        let sp = lib.spells["zap"].clone();
        assert_eq!(cast_cost(&c.spells[0], &sp, 1).unwrap(), (2, 1));
        assert_eq!(cast_cost(&c.spells[0], &sp, 3).unwrap(), (4, 3));
        // a staff's list: one at a cost, one by the level
        let staff = Item { description: "This staff has 9 charges. You can use an action to expend 1 or more of its charges to cast one of the following spells from it: mend (1 charge per spell level, up to 3rd) or zap (4 charges).".into(), ..Default::default() };
        lib.spells.insert("mend".into(), Spell { id: "mend".into(), name: "Mend".into(), level: 1, ..Default::default() });
        let c = charges_of(&lib, &staff).unwrap();
        let mend = c.spells.iter().find(|s| s.spell == "mend").unwrap();
        assert!(mend.per_level && mend.max_level == 3);
        assert_eq!(c.spells.iter().find(|s| s.spell == "zap").unwrap().cost, 4);
        assert_eq!(cast_cost(mend, &lib.spells["mend"], 2).unwrap(), (2, 2));
        assert!(cast_cost(mend, &lib.spells["mend"], 4).is_err());
    }

    #[test]
    fn bundles_and_ammunition_words() {
        let arrows = Item { id: "arrows_20".into(), name: "Arrows (20)".into(), kind: "ammunition".into(), ..Default::default() };
        assert_eq!(bundle(&arrows), 20);
        let bow = Item { id: "longbow".into(), name: "Longbow".into(), weapon: Some(crate::model::Weapon { kind: "ranged".into(), properties: vec!["ammunition".into()], ..Default::default() }), ..Default::default() };
        assert_eq!(ammo_word(&bow).as_deref(), Some("arrow"));
        let xbow = Item { id: "crossbow_light".into(), name: "Crossbow, light".into(), ..bow.clone() };
        assert_eq!(ammo_word(&xbow).as_deref(), Some("bolt"));
        assert_eq!(plural("arrow", 2), "arrows");
    }

    #[test]
    fn heavy_loads_slow_and_hinder() {
        let mut s = Sheet { total_weight: 160.0, speed: 30, ..Default::default() };
        s.abilities.str = 15;
        s.speeds.insert("walk".into(), 30);
        variant_encumbrance(&mut s);
        assert_eq!(s.speed, 10);
        assert!(s.edges.iter().any(|e| e.target == "save.con" && !e.advantage));
        let mut s = Sheet { total_weight: 80.0, speed: 30, ..Default::default() };
        s.abilities.str = 15;
        variant_encumbrance(&mut s);
        assert_eq!(s.speed, 20);
        assert!(s.edges.is_empty());
    }
}
