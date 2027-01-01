//! The rules to read: list extras tagged as rules (the SRD's in the app's
//! content, a book's in its pack), in chapters, split into headings,
//! paragraphs, lists and asides for reading, and searched by their words.
//!
//! A rule is an [`Extra`] in `list` mode whose `tags` hold `"rules"` (or
//! `"srd_rules"`) and the key of its chapter. Its `description` comes first,
//! then its rows: each a named part. Inside the text, a short line on its
//! own (no full stop) is a heading, `* ` starts a list item and ` > ` an
//! aside.

use crate::model::{Extra, ExtraMode};
use crate::Library;

/// The chapters rules are read in: (tag, name).
pub const CHAPTERS: [(&str, &str); 6] = [
    ("characters", "Characters"),
    ("equipment", "Equipment"),
    ("playing", "Playing the game"),
    ("combat", "Combat"),
    ("spellcasting", "Spellcasting"),
    ("running", "Running the game"),
];

/// Where a rule with no chapter tag goes.
pub const OTHER: (&str, &str) = ("other", "More rules");

/// The groups of the DM Tools' guides: (tag, name). One with none of these
/// goes under [`OTHER`].
pub const GUIDES: [(&str, &str); 4] = [("npcs", "NPCs and creatures"), ("places", "Places and dangers"), ("puzzle", "Puzzles"), ("treasure", "Treasure")];

/// Whether a rule is read on DM Tools, Guides instead of with the other
/// rules (its `tags` hold `"dm_tools"`).
pub fn is_guide(x: &Extra) -> bool {
    is_rule(x) && x.tags.iter().any(|t| t == "dm_tools")
}

/// The guides among these extras, in the groups of [`GUIDES`], each by name.
pub fn guides<'a>(extras: impl IntoIterator<Item = &'a Extra>) -> Vec<(&'static str, Vec<&'a Extra>)> {
    let mut out: Vec<(&'static str, Vec<&Extra>)> = GUIDES.iter().chain(std::iter::once(&OTHER)).map(|(_, name)| (*name, Vec::new())).collect();
    for x in extras.into_iter().filter(|x| is_guide(x)) {
        out[GUIDES.iter().position(|(k, _)| x.tags.iter().any(|t| t == k)).unwrap_or(GUIDES.len())].1.push(x);
    }
    for (_, v) in &mut out {
        v.sort_by_key(|x| x.name.to_lowercase());
    }
    out.retain(|(_, v)| !v.is_empty());
    out
}

/// Whether an extra is a rule to read.
pub fn is_rule(x: &Extra) -> bool {
    x.mode == ExtraMode::List && x.tags.iter().any(|t| t == "rules" || t == "srd_rules")
}

/// A rule's chapter tag (older tags read as the chapter they became).
pub fn chapter(x: &Extra) -> &'static str {
    for t in &x.tags {
        let t = match t.as_str() {
            "character_advancement" => "characters",
            "gameplay_mechanics" => "playing",
            other => other,
        };
        if let Some((k, _)) = CHAPTERS.iter().find(|(k, _)| *k == t) {
            return k;
        }
    }
    OTHER.0
}

/// A chapter's name by its tag.
pub fn chapter_name(key: &str) -> &'static str {
    CHAPTERS.iter().chain(std::iter::once(&OTHER)).find(|(k, _)| *k == key).map(|c| c.1).unwrap_or(OTHER.1)
}

/// The library's rules, chapter by chapter in order, each chapter's by name.
/// With `dm` false, the DM's own (hidden) are left out.
pub fn chapters(lib: &Library, dm: bool) -> Vec<(&'static str, Vec<&Extra>)> {
    group(lib.extras.values(), dm)
}

/// Rules among these extras (the player app's list), in chapters as [`chapters`].
pub fn group<'a>(extras: impl IntoIterator<Item = &'a Extra>, dm: bool) -> Vec<(&'static str, Vec<&'a Extra>)> {
    let mut out: Vec<(&'static str, Vec<&Extra>)> = CHAPTERS.iter().chain(std::iter::once(&OTHER)).map(|(k, _)| (*k, Vec::new())).collect();
    for x in extras.into_iter().filter(|x| is_rule(x) && (dm || !x.hidden)) {
        let c = chapter(x);
        if let Some(slot) = out.iter_mut().find(|(k, _)| *k == c) {
            slot.1.push(x);
        }
    }
    for (_, v) in &mut out {
        v.sort_by_key(|x| x.name.to_lowercase());
    }
    out.retain(|(_, v)| !v.is_empty());
    out
}

/// How rules are counted on a tab: those there are, and the other extras.
pub fn count(lib: &Library) -> (usize, usize) {
    let rules = lib.extras.values().filter(|x| is_rule(x)).count();
    (rules, lib.extras.len() - rules)
}

/// One piece of a rule's text.
#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    /// A part's name (a row), or a heading inside the text.
    Part(String),
    Heading(String),
    /// A paragraph; its lead ("Escaping a Grapple.") shown strong, if it has one.
    Para { lead: String, text: String },
    Item(String),
    Aside(String),
}

impl Block {
    /// The words of it, for searching.
    pub fn text(&self) -> String {
        match self {
            Block::Part(t) | Block::Heading(t) | Block::Item(t) | Block::Aside(t) => t.clone(),
            Block::Para { lead, text } => if lead.is_empty() { text.clone() } else { format!("{lead} {text}") },
        }
    }

    /// A heading or a part: something to jump to.
    pub fn is_heading(&self) -> bool {
        matches!(self, Block::Part(_) | Block::Heading(_))
    }
}

/// A rule's text, from its description through each of its parts.
pub fn blocks(x: &Extra) -> Vec<Block> {
    let mut out = split(&x.description);
    for r in &x.entries {
        if !r.name.trim().is_empty() {
            out.push(Block::Part(r.name.trim().to_string()));
        }
        out.extend(split(&r.text));
    }
    out
}

/// Text into blocks: paragraphs split by blank lines.
pub fn split(text: &str) -> Vec<Block> {
    let mut out = Vec::new();
    for para in text.split("\n\n") {
        let lines: Vec<&str> = para.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
        if lines.is_empty() {
            continue;
        }
        // a run of list items, one to a line ("* ", "- ", or numbered "1. ", kept)
        let numbered = |l: &str| l.split_once(". ").is_some_and(|(n, _)| !n.is_empty() && n.len() <= 2 && n.chars().all(|c| c.is_ascii_digit()));
        if lines.iter().all(|l| l.starts_with("* ") || l.starts_with("- ") || numbered(l)) {
            out.extend(lines.iter().map(|l| Block::Item(if numbered(l) { l.to_string() } else { l[2..].trim().to_string() })));
            continue;
        }
        let joined = lines.iter().map(|l| l.trim_start_matches('>').trim()).collect::<Vec<_>>().join(" ");
        if lines[0].starts_with('>') {
            out.push(if looks_like_heading(&joined) { Block::Heading(joined) } else { Block::Aside(joined) });
        } else if looks_like_heading(&joined) {
            out.push(Block::Heading(joined));
        } else {
            let (lead, text) = lead_of(&joined);
            out.push(Block::Para { lead, text });
        }
    }
    out
}

/// A short line with no full stop that starts with a capital: a heading.
fn looks_like_heading(t: &str) -> bool {
    let t = t.trim();
    t.len() <= 48 && !t.is_empty() && t.chars().next().is_some_and(|c| c.is_uppercase()) && !t.ends_with(['.', ':', ',', ';', '!', '?']) && !t.contains(". ")
}

/// "Escaping a Grapple. A grappled creature..." splits at the first full
/// stop when what comes before it is a short title (each word capitalized,
/// small words aside).
fn lead_of(t: &str) -> (String, String) {
    if let Some(i) = t.find(". ") {
        let lead = &t[..i];
        let small = ["a", "an", "and", "the", "of", "or", "to", "in", "on", "for", "with", "into", "out", "by", "at"];
        let words: Vec<&str> = lead.split_whitespace().collect();
        let titled = !words.is_empty() && words.len() <= 6 && words.iter().enumerate().all(|(n, w)| w.chars().next().is_some_and(|c| c.is_uppercase() || !c.is_alphabetic()) || (n > 0 && small.contains(w)));
        if titled {
            return (format!("{lead}."), t[i + 2..].to_string());
        }
    }
    (String::new(), t.to_string())
}

/// A place in the rules that has the words looked for.
#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    pub id: String,
    pub rule: String,
    /// The heading it is under (empty: the rule's start), and the block's place.
    pub under: String,
    pub block: usize,
    /// A little of the text around the words.
    pub snippet: String,
}

/// Search the rules' words: a name or heading that matches comes first,
/// then text. Every word asked for must be in the block (or its heading).
pub fn search(lib: &Library, query: &str, dm: bool) -> Vec<Hit> {
    search_in(lib.extras.values(), query, dm)
}

/// Search among these extras, as [`search`].
pub fn search_in<'a>(extras: impl IntoIterator<Item = &'a Extra>, query: &str, dm: bool) -> Vec<Hit> {
    let words: Vec<String> = query.to_lowercase().split_whitespace().map(String::from).collect();
    if words.is_empty() {
        return Vec::new();
    }
    let has = |t: &str| {
        let t = t.to_lowercase();
        words.iter().all(|w| t.contains(w.as_str()))
    };
    let mut named = Vec::new();
    let mut texts = Vec::new();
    for (_, rules) in group(extras, dm) {
        for x in rules {
            if has(&x.name) {
                named.push(Hit { id: x.id.clone(), rule: x.name.clone(), under: String::new(), block: 0, snippet: String::new() });
            }
            let mut under = String::new();
            for (i, b) in blocks(x).iter().enumerate() {
                if b.is_heading() {
                    under = b.text();
                    if has(&under) {
                        named.push(Hit { id: x.id.clone(), rule: x.name.clone(), under: under.clone(), block: i, snippet: String::new() });
                    }
                    continue;
                }
                let t = b.text();
                // one place for each part: the first paragraph in it with the words,
                // unless its name or heading was already found
                let found = |l: &Hit| l.id == x.id && l.under == under;
                if has(&t) && !texts.last().is_some_and(found) && !named.iter().any(found) {
                    texts.push(Hit { id: x.id.clone(), rule: x.name.clone(), under: under.clone(), block: i, snippet: snippet(&t, &words[0]) });
                }
            }
        }
    }
    named.extend(texts);
    named
}

/// About 120 characters of `text` around the first `word`.
fn snippet(text: &str, word: &str) -> String {
    let low = text.to_lowercase();
    let at = low.find(word).unwrap_or(0);
    let mut start = at.saturating_sub(50);
    while !text.is_char_boundary(start) {
        start -= 1;
    }
    let mut end = (at + 70).min(text.len());
    while !text.is_char_boundary(end) {
        end += 1;
    }
    format!("{}{}{}", if start > 0 { "…" } else { "" }, text[start..end].trim(), if end < text.len() { "…" } else { "" })
}

/// A condition's rule ("Grappled", "prone", "exhaustion 2"): its text, from
/// the rules' Conditions. None when there is no such part.
pub fn condition(lib: &Library, name: &str) -> Option<String> {
    let want = name.trim().trim_end_matches(|c: char| c.is_ascii_digit() || c == ' ').to_lowercase();
    let x = lib.extras.values().filter(|x| is_rule(x)).find(|x| x.name.eq_ignore_ascii_case("conditions"))?;
    let r = x.entries.iter().find(|r| r.name.to_lowercase() == want)?;
    Some(r.text.trim().to_string())
}

/// The book a rule comes from (its pack's name and short name, as
/// ("Xanathar's Guide to Everything", "XGE")); none for the SRD's own.
pub fn book(lib: &Library, x: &Extra) -> Option<(String, String)> {
    if x.tags.iter().any(|t| t == "srd_rules") {
        return None;
    }
    let p = lib.pack_of(crate::Kind::Extra, &x.id)?;
    let short = p.id.rsplit('/').next().unwrap_or(&p.id).to_string();
    Some((p.name.clone(), short))
}

/// What to show on hovering a condition: its SRD rule (its list as bullets),
/// else the glossary's plain words. Empty when neither knows it.
pub fn condition_hint(lib: &Library, name: &str) -> String {
    // a homebrew condition: its own text, and what it does
    if let Some(c) = lib.condition_rules.get(&name.trim().to_lowercase()) {
        let rules = c.rules_line();
        return [c.description.trim(), rules.as_str()].iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join("\n");
    }
    match condition(lib, name) {
        Some(t) => t.lines().map(|l| match l.trim().strip_prefix("* ") { Some(rest) => format!("• {rest}"), None => l.trim().to_string() }).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n"),
        None => crate::glossary::explain(name).unwrap_or("").to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::ExtraEntry;

    fn rule(id: &str, name: &str, tags: &[&str], text: &str, rows: &[(&str, &str)]) -> Extra {
        Extra {
            id: id.into(),
            name: name.into(),
            description: text.into(),
            mode: ExtraMode::List,
            tags: tags.iter().map(|t| t.to_string()).collect(),
            entries: rows.iter().map(|(n, t)| ExtraEntry { name: n.to_string(), text: t.to_string(), ..Default::default() }).collect(),
            ..Default::default()
        }
    }

    #[test]
    fn rules_are_read_in_chapters_and_parts() {
        let mut lib = Library::default();
        let kites = rule("kites", "Kites", &["rules", "playing"], "Kites fly.\n\nStrings\n\nA string holds a kite.\n\nCutting a String. A cut string lets it go.", &[("Gusts", "* A gust lifts it.\n* A lull drops it.")]);
        lib.extras.insert("kites".into(), kites);
        lib.extras.insert("old".into(), rule("old", "Old", &["srd_rules", "gameplay_mechanics"], "Old words.", &[]));
        let mut secret = rule("secret", "Secret", &["rules", "running"], "Only the DM.", &[]);
        secret.hidden = true;
        lib.extras.insert("secret".into(), secret);
        lib.extras.insert("deck".into(), Extra { id: "deck".into(), name: "Deck".into(), mode: ExtraMode::Deck, tags: vec!["rules".into()], ..Default::default() });
        let ch = chapters(&lib, true);
        assert_eq!(ch.iter().map(|c| (c.0, c.1.len())).collect::<Vec<_>>(), vec![("playing", 2), ("running", 1)], "an old tag reads as its chapter, a deck isn't a rule");
        assert_eq!(chapters(&lib, false).len(), 1, "the DM's own stay with the DM");
        assert_eq!(count(&lib), (3, 1));
        let b = blocks(&lib.extras["kites"]);
        assert_eq!(b[1], Block::Heading("Strings".into()));
        assert_eq!(b[3], Block::Para { lead: "Cutting a String.".into(), text: "A cut string lets it go.".into() });
        assert_eq!(b[4], Block::Part("Gusts".into()));
        assert_eq!(b[5], Block::Item("A gust lifts it.".into()));
        assert_eq!(split("1. Wind.\n2. Lift."), vec![Block::Item("1. Wind.".into()), Block::Item("2. Lift.".into())], "numbered steps keep their numbers");
        // a heading's name first, then the text under it
        let hits = search(&lib, "string", true);
        assert_eq!((hits[0].under.as_str(), hits[0].snippet.as_str()), ("Strings", ""));
        assert_eq!(hits.len(), 1, "a part whose heading is found isn't found again by its text");
        assert_eq!(search(&lib, "lull", true)[0].under, "Gusts");
        assert!(search(&lib, "only dm", false).is_empty());
    }

    #[test]
    fn a_guide_is_read_on_dm_tools() {
        let mut lib = Library::default();
        for (id, tags) in [("kites", &["rules", "playing"][..]), ("knot", &["rules", "dm_tools", "puzzle"]), ("wind", &["rules", "dm_tools"]), ("list", &["dm_tools"])] {
            lib.extras.insert(id.into(), rule(id, id, tags, "Words.", &[]));
        }
        let g = guides(lib.extras.values());
        assert_eq!(g.iter().map(|(n, v)| (*n, v[0].id.as_str(), v.len())).collect::<Vec<_>>(), vec![("Puzzles", "knot", 1), (OTHER.1, "wind", 1)], "only rules, grouped by tag");
        assert!(!is_guide(&lib.extras["kites"]));
    }

    #[test]
    fn a_condition_has_its_rule() {
        let mut lib = Library::default();
        lib.extras.insert("c".into(), rule("c", "Conditions", &["rules", "running"], "", &[("Tangled", "* A tangled kite can't fly.")]));
        assert_eq!(condition(&lib, "tangled").as_deref(), Some("* A tangled kite can't fly."));
        assert_eq!(condition(&lib, "Tangled 2").as_deref(), Some("* A tangled kite can't fly."));
        assert!(condition(&lib, "soaked").is_none());
    }

    #[test]
    fn a_books_rule_says_its_book() {
        let dir = std::env::temp_dir().join(format!("rule_book_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("KITE/extras")).unwrap();
        std::fs::write(dir.join("KITE/pack.toml"), "name = \"The Kite Book\"\n").unwrap();
        std::fs::write(dir.join("KITE/extras/kite_rules.toml"), "[[extras]]\nid = \"knots\"\nname = \"Knots\"\ndescription = \"A knot holds.\"\nmode = \"list\"\nhidden = false\ntags = [\"rules\", \"playing\"]\n").unwrap();
        let mut lib = Library::load_packs(std::slice::from_ref(&dir));
        lib.extras.insert("srd".into(), rule("srd", "Srd", &["srd_rules", "playing"], "", &[]));
        assert_eq!(book(&lib, &lib.extras["knots"]), Some(("The Kite Book".to_string(), "KITE".to_string())));
        assert_eq!(book(&lib, &lib.extras["srd"]), None, "the SRD's own say no book");
        assert_eq!(chapters(&lib, false)[0].1.len(), 2, "beside the SRD's, in the same chapter");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
