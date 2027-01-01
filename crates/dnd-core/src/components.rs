//! Costly material components: a spell's "a diamond worth at least 300 gp,
//! which the spell consumes", read from its components line. A character
//! casting it needs that much of the thing in their inventory (a component
//! pouch or focus doesn't stand in for it); a spell that consumes it uses
//! it up. Only the first priced thing is checked, and not one priced
//! "each" or "per" something: those are left to the table.

use crate::model::{Character, InventoryItem, Spell};
use crate::Library;

/// What a spell's costly component is.
#[derive(Debug, Clone, PartialEq)]
pub struct Costly {
    /// The words of its material component, as the spell has them.
    pub text: String,
    /// Words an item's name may have to count ("diamond", "dust").
    pub words: Vec<String>,
    /// Its value, in gold pieces.
    pub gp: u32,
    pub consumed: bool,
}

const SKIP: &[&str] = &[
    "a", "an", "the", "of", "and", "or", "small", "tiny", "bit", "pinch", "sprinkle", "sprinkling", "measure", "set", "pair", "rare", "specially", "marked", "similar", "worth", "at", "least", "with", "made", "from", "materials", "some",
    "other", "one", "burning", "total", "value", "powder", "powdered", "crushed", "composed", "that", "costs", "for", "each", "is", "miniature", "exquisite", "life-size", "special", "component", "sacrificial", "ornately", "carved", "precious",
    "infused", "gems", "plus",
];

/// A number of gold pieces in a text: "(300 gp)", "1,000 gp". Silver and
/// copper count for their share.
pub fn coins_in(text: &str) -> Option<f64> {
    let words: Vec<&str> = text.split_whitespace().collect();
    for (i, w) in words.iter().enumerate().skip(1) {
        let coin = w.trim_matches(|c: char| !c.is_ascii_alphabetic()).to_ascii_lowercase();
        let per = match coin.as_str() {
            "gp" => 1.0,
            "sp" => 0.1,
            "cp" => 0.01,
            "pp" => 10.0,
            "ep" => 0.5,
            _ => continue,
        };
        let n: String = words[i - 1].chars().filter(|c| c.is_ascii_digit() || *c == '.').collect();
        if let Ok(n) = n.parse::<f64>() {
            return Some(n * per);
        }
    }
    None
}

fn singular(w: &str) -> String {
    let w = w.to_ascii_lowercase();
    w.strip_suffix("es").filter(|s| s.ends_with("ss") || s.ends_with('x') || s.ends_with("sh")).map(str::to_string).or_else(|| w.strip_suffix('s').filter(|s| s.len() > 2 && !s.ends_with('s')).map(str::to_string)).unwrap_or(w)
}

/// The costly component of a spell, if it has one the app can check.
pub fn costly(spell: &Spell) -> Option<Costly> {
    let c = &spell.components;
    let start = c.find("M (")? + 3;
    let m = c[start..].strip_suffix(')').unwrap_or(&c[start..]).to_string();
    let lower = m.to_ascii_lowercase();
    // the first price, and the words that name what it is
    let gp_at = lower.find(" gp")?;
    let gp = coins_in(&lower[..gp_at + 3])? as u32;
    if gp == 0 {
        return None;
    }
    let after = &lower[gp_at + 3..];
    if after.trim_start().starts_with("each") || after.contains(" per ") || after.contains("for each") {
        return None;
    }
    let name_part = if let Some(of) = after.trim_start().strip_prefix("worth of ") {
        of.split([',', ';']).next().unwrap_or("").to_string()
    } else if let Some(w) = lower[..gp_at].rfind("worth").or_else(|| lower[..gp_at].rfind("costs")) {
        let before = &lower[..w];
        let from = before.rfind([',', ';', '(']).map(|i| i + 1).unwrap_or(0);
        before[from..].to_string()
    } else {
        // "one 150 gp black onyx stone"
        after.split([',', ';']).next().unwrap_or("").to_string()
    };
    let words: Vec<String> = name_part.split(|c: char| c.is_whitespace() || c == '-').map(|w| w.trim_matches(|c: char| !c.is_ascii_alphabetic())).filter(|w| w.len() > 2 && !SKIP.contains(w)).map(singular).collect();
    if words.is_empty() {
        return None;
    }
    Some(Costly { text: m, words, gp, consumed: lower.contains("consume") })
}

/// An inventory item's name, as the player sees it.
fn item_name(it: &InventoryItem, lib: &Library) -> String {
    if !it.name.is_empty() {
        it.name.clone()
    } else {
        lib.items.get(&it.item).map(|i| i.name.clone()).unwrap_or_else(|| it.item.clone())
    }
}

/// What one of these is worth: a price in its name or notes ("Diamond
/// (300 gp)"), or its price in the book.
fn worth(it: &InventoryItem, lib: &Library) -> f64 {
    coins_in(&item_name(it, lib)).or_else(|| coins_in(&it.notes)).or_else(|| lib.items.get(&it.item).and_then(|i| coins_in(&i.cost))).unwrap_or(0.0)
}

/// The items that count for it, most valuable first: (index, each worth).
fn matching(ch: &Character, lib: &Library, c: &Costly) -> Vec<(usize, f64)> {
    let mut v: Vec<(usize, f64)> = ch
        .inventory
        .iter()
        .enumerate()
        .filter(|(_, it)| it.qty > 0)
        .filter(|(_, it)| {
            let name: Vec<String> = item_name(it, lib).split(|c: char| !c.is_ascii_alphabetic()).filter(|w| !w.is_empty()).map(singular).collect();
            c.words.iter().any(|w| name.contains(w))
        })
        .map(|(i, it)| (i, worth(it, lib)))
        .filter(|(_, w)| *w > 0.0)
        .collect();
    v.sort_by(|a, b| b.1.total_cmp(&a.1));
    v
}

/// What the character carries of it, in gold pieces.
pub fn carried(ch: &Character, lib: &Library, c: &Costly) -> f64 {
    matching(ch, lib, c).iter().map(|(i, w)| w * ch.inventory[*i].qty as f64).sum()
}

/// What would be used up: (index, how many), most valuable first, until
/// the value is reached. None when they don't carry enough.
pub fn plan(ch: &Character, lib: &Library, c: &Costly) -> Option<Vec<(usize, u32)>> {
    let mut need = c.gp as f64;
    let mut take = vec![];
    for (i, w) in matching(ch, lib, c) {
        if need <= 0.0 {
            break;
        }
        let n = ((need / w).ceil() as u32).min(ch.inventory[i].qty);
        need -= w * n as f64;
        take.push((i, n));
    }
    (need <= 0.0).then_some(take)
}

/// For the spell card: "needs a diamond worth at least 300 gp, used up",
/// and whether they carry it.
pub fn need_line(ch: &Character, lib: &Library, spell: &Spell) -> Option<(String, bool)> {
    let c = costly(spell)?;
    let have = plan(ch, lib, &c).is_some();
    Some((format!("Needs {}{} · {}", c.text, if c.consumed && !c.text.contains("consume") { " (used up)" } else { "" }, if have { "you have it" } else { "you don't have it" }), have))
}

impl crate::World {
    /// A character's costly component for this spell: an error when they
    /// don't carry it; what to use up when the spell consumes it.
    pub(crate) fn component_check(&self, character: &str, spell: &Spell) -> Result<Option<Vec<(usize, u32)>>, String> {
        if !self.campaign.settings.costly_components {
            return Ok(None);
        }
        let Some(c) = costly(spell) else { return Ok(None) };
        let ch = self.campaign.character(character).ok_or("no such character")?;
        match plan(ch, &self.library, &c) {
            Some(take) => Ok(c.consumed.then_some(take)),
            None => Err(format!("{} needs {}: you carry {} gp of it", spell.name, c.text, carried(ch, &self.library, &c) as u32)),
        }
    }

    /// Use up a costly component. A line for the table.
    pub(crate) fn use_component(&mut self, character: &str, take: &[(usize, u32)]) -> String {
        let lib = &self.library;
        let Some(ch) = self.campaign.characters.iter_mut().find(|c| c.id == character) else { return String::new() };
        let mut gone = vec![];
        for (i, n) in take {
            if let Some(it) = ch.inventory.get_mut(*i) {
                it.qty = it.qty.saturating_sub(*n);
                gone.push(format!("{}{}", if *n > 1 { format!("{n} × ") } else { String::new() }, item_name(it, lib)));
            }
        }
        ch.inventory.retain(|it| it.qty > 0);
        if gone.is_empty() {
            String::new()
        } else {
            format!("used up: {}", gone.join(", "))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spell(c: &str) -> Spell {
        Spell { components: c.into(), ..Default::default() }
    }

    #[test]
    fn prices_and_names_come_from_the_components() {
        let c = costly(&spell("V, S, M (a diamond worth at least 300 gp, which the spell consumes)")).unwrap();
        assert_eq!((c.gp, c.consumed, c.words.clone()), (300, true, vec!["diamond".to_string()]));
        let c = costly(&spell("V, S, M (10 gp worth of charcoal, incense and herbs, consumed by fire in a brass brazier)")).unwrap();
        assert_eq!((c.gp, c.consumed), (10, true));
        assert!(c.words.contains(&"charcoal".to_string()));
        let c = costly(&spell("V, S, M (a pearl worth at least 100 gp and an owl feather)")).unwrap();
        assert_eq!((c.gp, c.consumed, c.words), (100, false, vec!["pearl".to_string()]));
        let c = costly(&spell("V, S, M (diamonds worth 1,000 gp, which the spell consumes)")).unwrap();
        assert_eq!((c.gp, c.words), (1000, vec!["diamond".to_string()]));
        let c = costly(&spell("V, S, M (gold dust worth at least 25 gp, which the spell consumes)")).unwrap();
        assert!(c.words.contains(&"dust".to_string()) && c.words.contains(&"gold".to_string()));
        // priced each, or none at all: left to the table
        assert!(costly(&spell("V, S, M (a pair of platinum rings worth at least 50 gp each, which you and the target must wear)")).is_none());
        assert!(costly(&spell("V, S, M (a bit of bat fur)")).is_none());
        assert_eq!(coins_in("Gemstone (1,000 gp)"), Some(1000.0));
        assert_eq!(coins_in("5 sp"), Some(0.5));
    }
}
