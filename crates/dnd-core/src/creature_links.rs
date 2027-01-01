//! Finding the names of creatures in a text, to make links of them: in a
//! creature's lore and in the DM's notes. Nothing is marked in the text, so
//! a new book's creatures are found in old lore as well.

use crate::library::Library;
use crate::model::{Creature, Kind};
use crate::wikilinks::{Piece, Target};
use std::collections::{BTreeMap, HashMap};
use std::ops::Range;

/// Names that are everyday words too. They are links only where they are
/// surely a creature's: in a list or a table, or after a number ("4 guards").
const EVERYDAY: &[&str] = &[
    // what people do
    "abjurer", "archer", "artillerist", "assassin", "barbarian", "bard", "bodyguard", "brigand", "brute", "captain", "cavalier", "champion", "commoner", "conjurer", "diviner", "druid", "duelist", "enchanter", "evoker", "ferryman", "fighter",
    "gladiator", "guard", "hammerer", "hunter", "illusionist", "inquisitor", "knight", "mage", "marshal", "mastermind", "monk", "necromancer", "noble", "paladin", "priest", "ranger", "rogue", "scout", "seer", "sergeant", "skirmisher", "slayer",
    "sniper", "soldier", "spy", "survivor", "thug", "tinker", "transmuter", "trapper", "veteran", "warlord", "warrior",
    // animals of a farm or a saying
    "bull", "camel", "cat", "cow", "deer", "dog", "goat", "horse", "mule", "ox", "pony", "ram", "seal",
    // the rest
    "ballista", "boggle", "cannon", "choker", "devourer", "drone", "galley", "gouger", "howler", "inspired", "keelboat", "longship", "manes", "mangonel", "mimic", "nightmare", "phantom", "piercer", "rowboat", "shadow", "shrieker", "shrouded", "skulk", "spectator", "trebuchet",
    "warship",
];

/// A creature's name in a text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// Where, in bytes.
    pub range: Range<usize>,
    /// The creatures of that name, by id: several when books share it.
    pub ids: Vec<String>,
}

#[derive(Debug)]
struct Form {
    words: Vec<String>,
    /// Its place in `Names::creatures`.
    of: usize,
    everyday: bool,
}

/// The names of a library's creatures, ready to look for (see
/// [`Library::creature_names`]).
#[derive(Debug, Default)]
pub struct Names {
    /// The ids behind each name.
    creatures: Vec<Vec<String>>,
    /// The names and their plurals by first word, the longest first.
    forms: HashMap<String, Vec<Form>>,
    /// Every name as written, in small letters, even "Newt, Elder".
    exact: HashMap<String, Vec<String>>,
    /// The variants of a creature, by id (see [`Names::variants`]).
    variants: HashMap<String, Vec<String>>,
}

/// Names found in a text, by the ids behind them, and how often.
pub(crate) type Counted = BTreeMap<Vec<String>, usize>;

/// The words of a text, in small letters, and where they are. Hyphens and
/// apostrophes inside a word are part of it.
fn words(text: &str) -> Vec<(Range<usize>, String)> {
    let mut out = Vec::new();
    let mut start = None;
    for (i, c) in text.char_indices().chain([(text.len(), ' ')]) {
        if c.is_alphanumeric() || matches!(c, '-' | '\'' | '’') {
            start.get_or_insert(i);
        } else if let Some(s) = start.take() {
            let mark = |c| matches!(c, '-' | '\'' | '’');
            let w = text[s..i].trim_end_matches(mark);
            let cut = w.trim_start_matches(mark);
            if !cut.is_empty() {
                let from = s + w.len() - cut.len();
                out.push((from..from + cut.len(), cut.to_lowercase().replace('’', "'")));
            }
        }
    }
    out
}

fn plurals(w: &str) -> Vec<String> {
    let mut v = Vec::new();
    let cut = |n: usize| &w[..w.len() - n];
    if w.ends_with('y') && !["ay", "ey", "oy", "uy"].iter().any(|e| w.ends_with(e)) {
        v.push(format!("{}ies", cut(1)));
    } else if ["s", "x", "z", "ch", "sh"].iter().any(|e| w.ends_with(e)) {
        v.push(format!("{w}es"));
    } else {
        v.push(format!("{w}s"));
    }
    if w.ends_with('f') && !w.ends_with("ff") {
        v.push(format!("{}ves", cut(1)));
    } else if w.ends_with("fe") {
        v.push(format!("{}ves", cut(2)));
    } else if w.ends_with("man") {
        v.push(format!("{}men", cut(3)));
    } else if w == "ox" {
        v.push("oxen".into());
    }
    v
}

/// "Newt, Elder" and "Newt (Elder)" as "Newt" and "Elder".
fn variant_of(name: &str) -> Option<(&str, &str)> {
    let name = name.trim();
    let (base, what) = match name.strip_suffix(')') {
        Some(n) => n.split_once(" (")?,
        None => name.split_once(", ")?,
    };
    (!base.trim().is_empty() && !what.trim().is_empty() && !what.contains([',', '(', ')'])).then_some((base.trim(), what.trim()))
}

/// A name as it is looked up.
pub(crate) fn key(name: &str) -> String {
    name.trim().to_lowercase().replace('’', "'")
}

/// Is this line of a list or a table?
pub fn is_list(line: &str) -> bool {
    let l = line.trim_start();
    let after = l.trim_start_matches(|c: char| c.is_ascii_digit());
    ["- ", "* ", "• "].iter().any(|m| l.starts_with(m)) || l.contains(['\t', '|']) || (after.len() < l.len() && after.starts_with(['.', ')', '-', '–']))
}

/// "4", or dice: "2d4".
fn is_number(w: &str) -> bool {
    w.starts_with(|c: char| c.is_ascii_digit()) && w.chars().all(|c| c.is_ascii_digit() || c == 'd')
}

impl Names {
    pub fn new(lib: &Library) -> Self {
        let mut names = Names::default();
        // one called by a spell is a copy of its book's
        let sourced = |c: &Creature| lib.source_of(Kind::Creature, &c.id).is_some();
        let mut groups: HashMap<String, Vec<&Creature>> = HashMap::new();
        for c in lib.creatures.values() {
            groups.entry(key(&c.name)).or_default().push(c);
        }
        for g in groups.values_mut().filter(|g| g.iter().any(|c| sourced(c))) {
            g.retain(|c| sourced(c));
        }
        let of = |t: &str| words(t).into_iter().map(|(_, w)| w).collect::<Vec<String>>();
        let mut by_name: HashMap<Vec<String>, Vec<&Creature>> = HashMap::new();
        // as a sentence has them: "an elder newt". They give way to a creature
        // that has the name itself
        let mut turned: HashMap<Vec<String>, Vec<&Creature>> = HashMap::new();
        // those of one name but for what comes after it
        let mut family: HashMap<Vec<String>, Vec<&Creature>> = HashMap::new();
        for g in groups.values() {
            let name = g[0].name.trim();
            match variant_of(name) {
                Some((base, what)) => {
                    family.entry(of(base)).or_default().extend(g);
                    if what.split_whitespace().count() <= 3 && !what.contains(|c: char| c.is_ascii_digit()) {
                        turned.entry(of(&format!("{what} {base}"))).or_default().extend(g);
                    }
                    // only its book after the name: "Mud Beast (Tales of Mud)"
                    if name.ends_with(')') && !groups.contains_key(&key(base)) {
                        turned.entry(of(base)).or_default().extend(g);
                    }
                }
                None => {
                    family.entry(of(name)).or_default().extend(g);
                    if !name.contains([',', '(', '/', ':']) && name.chars().count() >= 3 {
                        by_name.entry(of(name)).or_default().extend(g);
                    }
                }
            }
        }
        for (w, g) in turned {
            by_name.entry(w).or_insert(g);
        }
        for g in family.values().filter(|g| g.len() > 1) {
            for c in g {
                let others = g.iter().filter(|o| key(&o.name) != key(&c.name)).map(|o| o.id.clone());
                names.variants.entry(c.id.clone()).or_default().extend(others);
            }
        }
        // and those made from another, or from the same one
        for c in lib.creatures.values().filter(|c| !c.made_from.is_empty()) {
            let kin = lib.creatures.values().filter(|o| c.made_from.contains(&o.id) || o.made_from.iter().any(|m| c.made_from.contains(m)));
            for o in kin.filter(|o| o.id != c.id) {
                names.variants.entry(c.id.clone()).or_default().push(o.id.clone());
                names.variants.entry(o.id.clone()).or_default().push(c.id.clone());
            }
        }
        for v in names.variants.values_mut() {
            v.sort_by_key(|id| (lib.creatures.get(id).map(|c| key(&c.name)), id.clone()));
            v.dedup();
        }
        names.variants.retain(|_, v| !v.is_empty());
        names.exact = groups.into_iter().map(|(n, g)| (n, g.iter().map(|c| c.id.clone()).collect())).collect();
        let mut all: Vec<_> = by_name.into_iter().filter(|(w, _)| !w.is_empty()).collect();
        all.sort_by(|a, b| a.0.cmp(&b.0));
        for (words, mut group) in all {
            group.sort_by(|a, b| a.id.cmp(&b.id));
            let of = names.creatures.len();
            names.creatures.push(group.iter().map(|c| c.id.clone()).collect());
            let everyday = words.len() == 1 && EVERYDAY.contains(&words[0].as_str());
            let mut forms = vec![words.clone()];
            // "dire wolves", and "swarms of rats"
            let mut plural = vec![words.len() - 1];
            plural.extend(words.iter().position(|w| w == "of").filter(|i| *i > 0).map(|i| i - 1));
            for at in plural {
                for p in plurals(&words[at]) {
                    let mut f = words.clone();
                    f[at] = p;
                    forms.push(f);
                }
            }
            for words in forms {
                names.forms.entry(words[0].clone()).or_default().push(Form { words, of, everyday });
            }
        }
        for f in names.forms.values_mut() {
            f.sort_by_key(|f| std::cmp::Reverse(f.words.len()));
        }
        names
    }

    /// The creatures of exactly this name ("Goblins" too).
    pub fn named(&self, name: &str) -> &[String] {
        if let Some(ids) = self.exact.get(&key(name)) {
            return ids;
        }
        let w: Vec<String> = words(name).into_iter().map(|(_, w)| w).collect();
        let form = w.first().and_then(|f| self.forms.get(f)).and_then(|l| l.iter().find(|f| f.words == w));
        form.map(|f| self.creatures[f.of].as_slice()).unwrap_or_default()
    }

    /// The names in a text, counted.
    pub(crate) fn count(&self, text: &str) -> Counted {
        let mut found = Counted::new();
        for line in text.lines() {
            for f in self.find(line, is_list(line), |_, _| false) {
                *found.entry(f.ids).or_default() += 1;
            }
        }
        found
    }

    /// The names in each piece of the books' lore, in its order. It is a lot
    /// to read, so it is shared out.
    pub(crate) fn in_books(&self, lib: &Library) -> Vec<Counted> {
        let all = lib.creature_lore.as_slice();
        let each = all.len().div_ceil(std::thread::available_parallelism().map_or(1, |n| n.get().min(8))).max(1);
        std::thread::scope(|s| {
            let parts: Vec<_> = all.chunks(each).map(|part| s.spawn(|| part.iter().map(|l| self.count(&l.text)).collect::<Vec<_>>())).collect();
            parts.into_iter().flat_map(|p| p.join().unwrap_or_else(|e| std::panic::resume_unwind(e))).collect()
        })
    }

    /// The words of a name, as they are looked up.
    pub(crate) fn words_of(&self, name: &str) -> Vec<String> {
        words(name).into_iter().map(|(_, w)| w).collect()
    }

    /// The creatures these words name, if they are surely a creature's.
    pub(crate) fn base(&self, w: &[String]) -> &[String] {
        let form = w.first().and_then(|f| self.forms.get(f)).and_then(|l| l.iter().find(|f| !f.everyday && f.words == w));
        form.map(|f| self.creatures[f.of].as_slice()).unwrap_or_default()
    }

    /// The variants of a creature, and what it is one of: the elder newt of a
    /// newt, the newt of an elder one, and those made from it with a template.
    pub fn variants(&self, id: &str) -> &[String] {
        self.variants.get(id).map(Vec::as_slice).unwrap_or_default()
    }

    /// The names in a line, the longest where one is inside another. `skip`
    /// is told a name's ids and the words found, and leaves it out.
    pub fn find(&self, line: &str, list: bool, skip: impl Fn(&[String], &str) -> bool) -> Vec<Found> {
        let w = words(line);
        let mut out = Vec::new();
        let mut i = 0;
        while i < w.len() {
            // "the goblin's camp"
            let own = |n: usize| w[n].1.strip_suffix("'s");
            let starts = [Some(w[i].1.as_str()), own(i)];
            let forms = starts.into_iter().flatten().filter_map(|s| self.forms.get(s)).flatten();
            let hit = forms
                .filter_map(|f| {
                    let last = i + f.words.len() - 1;
                    let whole = last < w.len()
                        && w[i..last].iter().zip(&f.words).all(|((_, a), b)| a == b)
                        && (i..last).all(|n| line[w[n].0.end..w[n + 1].0.start].trim().is_empty());
                    let word = f.words.last()?;
                    let cut = if !whole {
                        return None;
                    } else if w[last].1 == *word {
                        0
                    } else if own(last) == Some(word) {
                        // the mark is one of two characters, of one byte or three
                        line[w[last].0.clone()].char_indices().rev().nth(1).map(|(at, _)| w[last].0.len() - at)?
                    } else {
                        return None;
                    };
                    Some((f, last, w[last].0.end - cut))
                })
                .max_by_key(|(f, ..)| f.words.len());
            let Some((f, last, end)) = hit else {
                i += 1;
                continue;
            };
            let sure = !f.everyday || list || i.checked_sub(1).is_some_and(|b| is_number(&w[b].1));
            let range = w[i].0.start..end;
            let ids = &self.creatures[f.of];
            if sure && !skip(ids, &line[range.clone()]) {
                out.push(Found { range, ids: ids.clone() });
            }
            i = last + 1;
        }
        out
    }
}

/// Creatures whose names have all the words typed, those that start with them
/// first. Two of one name are both there.
pub fn search<'a>(lib: &'a Library, typed: &str, most: usize) -> Vec<&'a Creature> {
    let typed = key(typed);
    if typed.is_empty() {
        return Vec::new();
    }
    let mut v: Vec<(String, &Creature)> = lib.creatures.values().map(|c| (key(&c.name), c)).filter(|(n, _)| typed.split_whitespace().all(|t| n.contains(t))).collect();
    v.sort_by(|a, b| (!a.0.starts_with(&typed), &a.0, &a.1.id).cmp(&(!b.0.starts_with(&typed), &b.0, &b.1.id)));
    v.into_iter().take(most).map(|(_, c)| c).collect()
}

/// Of creatures with one name, those of the book the text is from, when it
/// has one; else all of them. A book's own can have more after the name:
/// "Newt" in the Book of Mud is its "Newt (Mud)".
pub fn of_book(lib: &Library, ids: &[String], book: &str) -> Vec<String> {
    if book.is_empty() {
        return ids.to_vec();
    }
    let same: Vec<String> = ids.iter().filter(|id| book_of(lib, id) == book).cloned().collect();
    if !same.is_empty() {
        return same;
    }
    let Some(named) = ids.first().and_then(|id| lib.creatures.get(id)).map(|c| key(&c.name)) else { return ids.to_vec() };
    let is_its = |id: &&String| {
        let name = lib.creatures.get(*id).map(|c| c.name.trim()).unwrap_or_default();
        name.ends_with(')') && variant_of(name).is_some_and(|(base, _)| key(base) == named) && book_of(lib, id) == book
    };
    let mut its = lib.creature_names().variants(&ids[0]).iter().filter(is_its);
    match (its.next(), its.next()) {
        (Some(one), None) => vec![one.clone()],
        _ => ids.to_vec(),
    }
}

/// The name of the book a creature is from ("" when it has none).
pub fn book_of<'a>(lib: &'a Library, id: &str) -> &'a str {
    lib.pack_of(Kind::Creature, id).map(|p| p.name.as_str()).unwrap_or_default()
}

/// A creature in a few words: "Dire Wolf: Large beast, CR 1, the book".
pub fn about(lib: &Library, id: &str) -> String {
    let Some(c) = lib.creatures.get(id) else { return id.to_string() };
    let kind = crate::creature_list::capital(format!("{} {}", c.size, c.kind).trim());
    let cr = if c.cr.trim().is_empty() { String::new() } else { format!("CR {}", c.cr.trim()) };
    let facts: Vec<&str> = [kind.as_str(), cr.as_str(), book_of(lib, id)].into_iter().filter(|t| !t.is_empty()).collect();
    if facts.is_empty() {
        c.name.clone()
    } else {
        format!("{}: {}", c.name, facts.join(", "))
    }
}

/// What a link to these says when pointed at.
pub fn hint(lib: &Library, ids: &[String]) -> String {
    match ids {
        [one] => about(lib, one),
        _ => format!("{} creatures have this name. Click to pick one", ids.len()),
    }
}

/// A text of the DM's, already cut at its `[[links]]`, with the names of
/// creatures made links too. A `[[name]]` that no entry has can be a
/// creature's. `taken` are the names of entries: they are never a creature's.
pub fn link(lib: &Library, pieces: Vec<Piece>, taken: &[(String, String)]) -> Vec<Piece> {
    let names = lib.creature_names();
    let taken: std::collections::HashSet<String> = taken.iter().map(|(_, n)| n.trim().to_lowercase()).collect();
    let target = |ids: &[String]| Target::Creature { ids: ids.to_vec(), about: hint(lib, ids) };
    let mut out = Vec::new();
    // is the line that the piece before ended in one of a list?
    let mut list = None;
    for p in pieces {
        match p {
            Piece::Link { shown, target: Target::Missing, raw } => {
                list.get_or_insert(false);
                let name = crate::wikilinks::wikilinks(&raw).first().map(|l| l.target.clone()).unwrap_or_default();
                let ids = names.named(&name);
                out.push(Piece::Link { shown, target: if ids.is_empty() { Target::Missing } else { target(ids) }, raw });
            }
            Piece::Text(t) => {
                for (n, line) in t.split_inclusive('\n').enumerate() {
                    let on = if n == 0 { *list.get_or_insert(is_list(line)) } else { is_list(line) };
                    list = (!line.ends_with('\n')).then_some(on);
                    let mut at = 0;
                    for f in names.find(line, on, |_, words| taken.contains(&words.to_lowercase())) {
                        if f.range.start > at {
                            out.push(Piece::Text(line[at..f.range.start].to_string()));
                        }
                        let words = &line[f.range.clone()];
                        out.push(Piece::Link { shown: words.to_string(), target: target(&f.ids), raw: words.to_string() });
                        at = f.range.end;
                    }
                    if at < line.len() {
                        out.push(Piece::Text(line[at..].to_string()));
                    }
                }
            }
            link => {
                list.get_or_insert(false);
                out.push(link);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Entry;

    fn lib(list: &[(&str, &str)]) -> Library {
        let mut l = Library::default();
        for (id, name) in list {
            l.insert(Entry::Creature(Creature { id: id.to_string(), name: name.to_string(), size: "Large".into(), kind: "beast".into(), cr: "2".into(), ..Default::default() }), None);
        }
        l
    }

    fn found(l: &Library, line: &str) -> Vec<String> {
        l.creature_names().find(line, is_list(line), |_, _| false).into_iter().map(|f| line[f.range].to_string()).collect()
    }

    #[test]
    fn names_plurals_and_the_longest_are_found() {
        let l = lib(&[("mudling", "Mudling"), ("mud_king", "Mudling King"), ("bog_wolf", "Bog Wolf"), ("swarm", "Swarm of Newts"), ("reedfolk", "Reed-Folk"), ("maw", "K'zak"), ("moth", "Moth Lady")]);
        assert_eq!(found(&l, "The Mudling King, his mudlings and two bog wolves."), ["Mudling King", "mudlings", "bog wolves"]);
        assert_eq!(found(&l, "Swarms of newts eat a mudling’s food, and the mudling's bed."), ["Swarms of newts", "mudling", "mudling"]);
        assert_eq!(found(&l, "K'zak and K’zak's reed-folk; two moth ladies"), ["K'zak", "K’zak", "reed-folk", "moth ladies"]);
        // not across a stop, nor inside another word
        assert!(found(&l, "In the bog. Wolf tracks, mudlingkind, mudling-like").is_empty());
        assert!(found(&l, "").is_empty());
        assert_eq!(l.creature_names().named("bog wolves"), ["bog_wolf"]);
        assert!(l.creature_names().named("wolf").is_empty());
    }

    #[test]
    fn everyday_words_need_a_list_or_a_number() {
        let l = lib(&[("guard", "Guard"), ("royal", "Royal Guard")]);
        assert!(found(&l, "They guard it, and the guards sleep.").is_empty());
        assert_eq!(found(&l, "The gate has 4 guards, and 2d4 guards inside."), ["guards", "guards"]);
        assert_eq!(found(&l, "- a guard"), ["guard"]);
        assert_eq!(found(&l, "01–05 a guard"), ["guard"]);
        assert_eq!(found(&l, "3. guard"), ["guard"]);
        assert_eq!(found(&l, "A royal guard waits."), ["royal guard"]);
    }

    #[test]
    fn a_name_two_have_leads_to_both_and_new_ones_are_found() {
        let mut l = lib(&[("newt_a", "Fire Newt"), ("newt_b", "Fire Newt")]);
        assert_eq!(l.creature_names().find("a fire newt", false, |_, _| false)[0].ids, ["newt_a", "newt_b"]);
        assert_eq!(of_book(&l, &["newt_a".into(), "newt_b".into()], "Newts").len(), 2, "neither is from it");
        assert_eq!(about(&l, "newt_a"), "Fire Newt: Large beast, CR 2");
        l.insert(Entry::Creature(Creature { id: "ice".into(), name: "Ice Newt".into(), ..Default::default() }), None);
        assert_eq!(found(&l, "ice newts"), ["ice newts"]);
    }

    #[test]
    fn variants_are_found_and_keep_together() {
        let mut l = lib(&[("newt", "Newt"), ("elder", "Newt, Elder"), ("armed", "Newt (Armed)"), ("beast", "Mud Beast (Tales of Mud)"), ("toad", "Toad, Giant"), ("gt", "Giant Toad"), ("old", "Lone Frog, Old")]);
        assert_eq!(found(&l, "An elder newt, armed newts and a mud beast."), ["elder newt", "armed newts", "mud beast"]);
        assert_eq!(l.creature_names().named("elder newt"), ["elder"]);
        assert_eq!(l.creature_names().named("Newt, Elder"), ["elder"]);
        assert_eq!(l.creature_names().named("newt (armed)"), ["armed"]);
        assert_eq!(l.creature_names().named("giant toad"), ["gt"], "the one with the name itself");
        assert_eq!(l.creature_names().variants("newt"), ["armed", "elder"]);
        assert_eq!(l.creature_names().variants("elder"), ["newt", "armed"]);
        assert!(l.creature_names().variants("old").is_empty());
        let c = Creature { id: "king".into(), name: "Newt King".into(), made_from: vec!["newt".into()], ..Default::default() };
        l.insert(Entry::Creature(c), None);
        assert_eq!(l.creature_names().variants("king"), ["newt"]);
        assert_eq!(l.creature_names().variants("newt"), ["armed", "king", "elder"]);
        let s: Vec<&str> = search(&l, "newt", 3).iter().map(|c| c.name.as_str()).collect();
        assert_eq!(s, ["Newt", "Newt (Armed)", "Newt King"]);
        assert_eq!(search(&l, "eld new", 9).len(), 1);
        assert!(search(&l, " ", 9).is_empty());
    }

    #[test]
    fn notes_get_links_but_not_for_their_own_entries() {
        let l = lib(&[("mudling", "Mudling"), ("raven", "Old Raven"), ("guard", "Guard")]);
        let missing = |n: &str| Piece::Link { shown: n.into(), target: Target::Missing, raw: format!("[[{n}]]") };
        let pieces = vec![Piece::Text("- ".into()), missing("Guard"), Piece::Text(" and a guard\nOld Raven leads mudlings, not guards. ".into()), missing("Nobody")];
        let out = link(&l, pieces, &[("npc".into(), "Old Raven".into())]);
        let links: Vec<(&str, bool)> = out.iter().filter_map(|p| if let Piece::Link { shown, target, .. } = p { Some((shown.as_str(), matches!(target, Target::Creature { .. }))) } else { None }).collect();
        assert_eq!(links, [("Guard", true), ("guard", true), ("mudlings", true), ("Nobody", false)]);
        let text: String = out.iter().map(|p| match p { Piece::Text(t) => t.as_str(), Piece::Link { shown, .. } => shown }).collect();
        assert_eq!(text, "- Guard and a guard\nOld Raven leads mudlings, not guards. Nobody");
    }
}
