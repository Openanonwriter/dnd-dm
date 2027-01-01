//! Links written in a setting's text, as in Obsidian: `[[House Holt]]` in an
//! entry's description or DM notes (or an event's description) links to the
//! entry of that name; `[[House Holt|the Holts]]` shows other words, and
//! `[[House Holt#History]]` names a part of it (the part is kept, not used).
//! A link that names no entry but reads as a date of the setting's calendar,
//! `[[30 Deepdark 1038]]`, is a date: it shows on the timeline.

use crate::setting::{Calendar, GameDate, Setting};
use std::ops::Range;

/// One `[[…]]` in a text.
#[derive(Debug, Clone, PartialEq)]
pub struct WikiLink {
    /// What it links to: the name before any `#` or `|`.
    pub target: String,
    /// The `#part`, if any (without the `#`).
    pub part: String,
    /// The `|words` it shows instead, if any.
    pub alias: String,
    /// Where the whole `[[…]]` is, in bytes.
    pub range: Range<usize>,
}

impl WikiLink {
    /// The words a reader sees.
    pub fn shown(&self) -> &str {
        if self.alias.is_empty() {
            &self.target
        } else {
            &self.alias
        }
    }
}

/// Every `[[…]]` in a text, in order. One left open, empty or spanning a line
/// break is plain text.
pub fn wikilinks(text: &str) -> Vec<WikiLink> {
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(a) = text[i..].find("[[") {
        let start = i + a;
        let inner_start = start + 2;
        let Some(b) = text[inner_start..].find("]]") else { break };
        let inner = &text[inner_start..inner_start + b];
        if inner.contains("[[") || inner.contains('\n') {
            i = inner_start;
            continue;
        }
        let end = inner_start + b + 2;
        let (left, alias) = inner.split_once('|').unwrap_or((inner, ""));
        let (target, part) = left.split_once('#').unwrap_or((left, ""));
        if !target.trim().is_empty() {
            out.push(WikiLink { target: target.trim().to_string(), part: part.trim().to_string(), alias: alias.trim().to_string(), range: start..end });
        }
        i = end;
    }
    out
}

/// The text as a reader sees it: each link replaced by the words it shows.
pub fn plain(text: &str) -> String {
    let mut out = String::new();
    let mut at = 0;
    for l in wikilinks(text) {
        out.push_str(&text[at..l.range.start]);
        out.push_str(l.shown());
        at = l.range.end;
    }
    out.push_str(&text[at..]);
    out
}

/// What a link leads to.
#[derive(Debug, Clone, PartialEq)]
pub enum Target {
    /// An entry, by id.
    Entity(String),
    /// A day of the setting's calendar.
    Date(GameDate),
    /// A sound track, by its name: `[[audio:Storm at the Mill]]`.
    Audio(String),
    /// One of the campaign's own files, by id (`campaign_files::pieces`).
    File(String),
    /// A page of the campaign's guide, by id.
    Page(String),
    /// Creatures of that name, by id, and what to say of them (`creature_links::link`).
    Creature { ids: Vec<String>, about: String },
    /// Nothing (yet): no entry has that name.
    Missing,
}

/// A text cut into what to show: plain words and links.
#[derive(Debug, Clone, PartialEq)]
pub enum Piece {
    Text(String),
    Link { shown: String, target: Target, raw: String },
}

/// Where a link was written.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Source {
    /// An entry, by id.
    Entity(String),
    /// A timeline event, by id.
    Event(String),
    /// A campaign's notes on a session: the campaign's key and the number.
    Session(String, u32),
}

/// A link to something, with the sentence it was written in.
#[derive(Debug, Clone, PartialEq)]
pub struct Mention {
    pub from: Source,
    pub snippet: String,
}

/// A date written in a text, with the sentence around it.
#[derive(Debug, Clone, PartialEq)]
pub struct DateMention {
    pub date: GameDate,
    pub from: Source,
    pub snippet: String,
}

/// The sentence around `range` in `text`, as a reader sees it.
fn snippet(text: &str, range: Range<usize>) -> String {
    let stops = |c: char| matches!(c, '.' | '!' | '?' | '\n');
    let start = text[..range.start].rfind(stops).map(|i| i + 1).unwrap_or(0);
    let end = text[range.end..].find(stops).map(|i| range.end + i + 1).unwrap_or(text.len());
    let s = plain(text[start..end].trim());
    if s.chars().count() > 160 {
        format!("{}…", s.chars().take(160).collect::<String>().trim_end())
    } else {
        s
    }
}

/// Whether `text[at..at+len]` stands alone as a word.
fn whole_word(text: &str, at: usize, len: usize) -> bool {
    let before = text[..at].chars().next_back().map(|c| !c.is_alphanumeric()).unwrap_or(true);
    let after = text[at + len..].chars().next().map(|c| !c.is_alphanumeric()).unwrap_or(true);
    before && after
}

/// Where `name` appears in `text` as a word, outside any `[[…]]`, ignoring
/// case. Only for texts whose lower case is as long as they are.
fn plain_mentions(text: &str, name: &str) -> Vec<usize> {
    let (lower, needle) = (text.to_lowercase(), name.to_lowercase());
    if needle.chars().count() < 3 || lower.len() != text.len() {
        return Vec::new();
    }
    let links = wikilinks(text);
    lower.match_indices(&needle).map(|(i, _)| i).filter(|&i| whole_word(text, i, needle.len()) && !links.iter().any(|l| l.range.contains(&i))).collect()
}

impl Calendar {
    /// Read a date written in words, in this calendar: "30 Deepdark 1038",
    /// "Deepdark 30, 1038", "Moonday, 1 of Thaw, 1 AE" (as dates are shown),
    /// or "1038-12-30" (year, month number, day). A year with an era's name
    /// counts in that era; without one it is the calendar's own year.
    pub fn parse_date(&self, s: &str) -> Option<GameDate> {
        let mut rest = s.to_lowercase();
        // the month, longest name first so "Deep Winter" beats "Winter"
        let mut months: Vec<_> = self.months.iter().collect();
        months.sort_by_key(|m| std::cmp::Reverse(m.name.len()));
        let mut month = None;
        for m in months {
            for word in [m.name.to_lowercase(), m.id.to_lowercase()] {
                if word.is_empty() {
                    continue;
                }
                if let Some(i) = rest.match_indices(&word).map(|(i, _)| i).find(|&i| whole_word(&rest, i, word.len())) {
                    month = Some(m);
                    rest.replace_range(i..i + word.len(), " ");
                    break;
                }
            }
            if month.is_some() {
                break;
            }
        }
        // the era
        let mut eras: Vec<_> = self.eras.iter().collect();
        eras.sort_by_key(|e| std::cmp::Reverse(e.name.len()));
        let mut era = None;
        for e in eras {
            for word in [e.name.to_lowercase(), e.abbr.to_lowercase()] {
                if word.is_empty() {
                    continue;
                }
                if let Some(i) = rest.match_indices(&word).map(|(i, _)| i).find(|&i| whole_word(&rest, i, word.len())) {
                    era = Some(e);
                    rest.replace_range(i..i + word.len(), " ");
                    break;
                }
            }
            if era.is_some() {
                break;
            }
        }
        let weekdays: Vec<String> = self.weekdays.iter().map(|w| w.to_lowercase()).collect();
        let mut nums: Vec<i64> = Vec::new();
        for tok in rest.split(|c: char| c.is_whitespace() || matches!(c, ',' | '/' | '-' | '.')) {
            if tok.is_empty() || matches!(tok, "of" | "the" | "day") || weekdays.iter().any(|w| w == tok) {
                continue;
            }
            let digits = tok.trim_end_matches("st").trim_end_matches("nd").trim_end_matches("rd").trim_end_matches("th");
            match digits.parse::<i64>() {
                Ok(n) => nums.push(n),
                Err(_) => return None, // a word that's no part of a date
            }
        }
        let (month, day, year) = match (month, nums.as_slice()) {
            (Some(m), [a, b]) => {
                let days = m.days.max(1) as i64;
                if *a >= 1 && *a <= days { (m, *a, *b) } else { (m, *b, *a) }
            }
            (None, [y, mo, d]) => (self.months.get(usize::try_from(*mo).ok()?.checked_sub(1)?)?, *d, *y),
            _ => return None,
        };
        if day < 1 || day > month.days.max(1) as i64 {
            return None;
        }
        let year = match era {
            Some(e) if e.counts_backward => e.ends_year.unwrap_or(0) - year + 1,
            Some(e) => e.starts_year.unwrap_or(1) + year - 1,
            None => year,
        };
        Some(GameDate { year, month: month.id.clone(), day: day as u32 })
    }

    /// A date as written in a link: "30 Deepdark 1038", the calendar's own
    /// year, which `parse_date` reads back.
    pub fn link_text(&self, d: &GameDate) -> String {
        let name = self.month(&d.month).map(|m| m.name.clone()).unwrap_or_else(|| d.month.clone());
        format!("{} {name} {}", d.day, d.year)
    }
}

impl Setting {
    /// The entry a link's name means: the one with that name (ignoring case),
    /// or that alias, or that id.
    pub fn entity_named(&self, name: &str) -> Option<&crate::setting::Entity> {
        let n = name.trim().to_lowercase();
        self.entities
            .iter()
            .find(|e| e.name.trim().to_lowercase() == n)
            .or_else(|| self.entities.iter().find(|e| !n.is_empty() && e.aliases.iter().any(|a| a.name.trim().to_lowercase() == n)))
            .or_else(|| self.entities.iter().find(|e| e.id == name.trim()))
    }

    /// Every name a link can use, with its entry's id: the entries' names
    /// first, then their aliases.
    pub fn link_names(&self) -> Vec<(String, String)> {
        let names = self.entities.iter().map(|e| (e.id.clone(), e.name.clone()));
        names.chain(self.entities.iter().flat_map(|e| e.aliases.iter().filter(|a| !a.name.trim().is_empty()).map(|a| (e.id.clone(), a.name.clone())))).collect()
    }

    /// What a link leads to: an entry first, then a date.
    pub fn link_target(&self, target: &str) -> Target {
        if let Some(name) = audio_link(target) {
            return Target::Audio(name.to_string());
        }
        if let Some(e) = self.entity_named(target) {
            return Target::Entity(e.id.clone());
        }
        match self.calendar.parse_date(target) {
            Some(d) => Target::Date(d),
            None => Target::Missing,
        }
    }

    /// A text cut into plain words and links, for showing.
    pub fn pieces(&self, text: &str) -> Vec<Piece> {
        let mut out = Vec::new();
        let mut at = 0;
        for l in wikilinks(text) {
            if l.range.start > at {
                out.push(Piece::Text(text[at..l.range.start].to_string()));
            }
            out.push(Piece::Link { shown: l.shown().to_string(), target: self.link_target(&l.target), raw: text[l.range.clone()].to_string() });
            at = l.range.end;
        }
        if at < text.len() {
            out.push(Piece::Text(text[at..].to_string()));
        }
        out
    }

    /// Every text that may hold links, with where it was written.
    fn texts(&self) -> Vec<(Source, &str)> {
        let mut v: Vec<(Source, &str)> = Vec::new();
        for e in &self.entities {
            v.push((Source::Entity(e.id.clone()), e.description.as_str()));
            v.push((Source::Entity(e.id.clone()), e.dm_notes.as_str()));
            for a in &e.aliases {
                v.push((Source::Entity(e.id.clone()), a.description.as_str()));
                v.push((Source::Entity(e.id.clone()), a.told.as_str()));
            }
        }
        for ev in &self.timeline {
            v.push((Source::Event(ev.id.clone()), ev.description.as_str()));
        }
        for c in &self.campaigns {
            for n in &c.sessions {
                v.push((Source::Session(c.id.clone(), n.number), n.notes.as_str()));
            }
        }
        v
    }

    /// The entries an entry's text links to, each once, in order.
    pub fn text_links(&self, id: &str) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for (from, text) in self.texts() {
            if from != Source::Entity(id.to_string()) {
                continue;
            }
            for l in wikilinks(text) {
                if let Target::Entity(to) = self.link_target(&l.target) {
                    if to != id && !out.contains(&to) {
                        out.push(to);
                    }
                }
            }
        }
        out
    }

    /// The links written in entries' text, as (from, to): each pair once,
    /// leaving out pairs a connection (`links`) already joins.
    pub fn text_connections(&self) -> Vec<(String, String)> {
        let explicit = self.connections();
        let mut out = Vec::new();
        for e in &self.entities {
            for to in self.text_links(&e.id) {
                if !explicit.iter().any(|(a, b, _)| *a == e.id && *b == to) {
                    out.push((e.id.clone(), to));
                }
            }
        }
        out
    }

    /// The entries and events whose text links to an entry, with the sentence.
    pub fn backlinks(&self, id: &str) -> Vec<Mention> {
        let mut out = Vec::new();
        for (from, text) in self.texts() {
            if from == Source::Entity(id.to_string()) {
                continue;
            }
            for l in wikilinks(text) {
                if self.link_target(&l.target) == Target::Entity(id.to_string()) {
                    out.push(Mention { from: from.clone(), snippet: snippet(text, l.range) });
                }
            }
        }
        out
    }

    /// Entries and events whose text says an entry's name without linking it.
    pub fn unlinked_mentions(&self, id: &str) -> Vec<Mention> {
        let Some(e) = self.entity(id) else { return Vec::new() };
        let mut out: Vec<Mention> = Vec::new();
        for (from, text) in self.texts() {
            // notes are written in their campaign, so no link can be made here
            if from == Source::Entity(id.to_string()) || matches!(from, Source::Session(..)) {
                continue;
            }
            for name in std::iter::once(&e.name).chain(e.aliases.iter().map(|a| &a.name)) {
                for at in plain_mentions(text, name) {
                    if !out.iter().any(|m| m.from == from) {
                        out.push(Mention { from: from.clone(), snippet: snippet(text, at..at + name.len()) });
                    }
                }
            }
        }
        out
    }

    /// Turn the first unlinked mention of an entry in `from`'s text into a
    /// link. False when there was none.
    pub fn link_mention(&mut self, from: &Source, id: &str) -> bool {
        let Some(names) = self.entity(id).map(|e| std::iter::once(e.name.clone()).chain(e.aliases.iter().map(|a| a.name.clone())).collect::<Vec<_>>()) else { return false };
        let texts: Vec<&mut String> = match from {
            Source::Entity(f) => match self.entities.iter_mut().find(|e| e.id == *f) {
                Some(e) => [&mut e.description, &mut e.dm_notes].into_iter().chain(e.aliases.iter_mut().flat_map(|a| [&mut a.description, &mut a.told])).collect(),
                None => return false,
            },
            Source::Event(f) => match self.timeline.iter_mut().find(|ev| ev.id == *f) {
                Some(ev) => vec![&mut ev.description],
                None => return false,
            },
            Source::Session(..) => return false,
        };
        for t in texts {
            for name in &names {
                if let Some(&at) = plain_mentions(t, name).first() {
                    let said = t[at..at + name.len()].to_string();
                    let link = if said == *name { format!("[[{name}]]") } else { format!("[[{name}|{said}]]") };
                    t.replace_range(at..at + name.len(), &link);
                    return true;
                }
            }
        }
        false
    }

    /// An entry was renamed: every link to the old name now says the new one
    /// (keeping its `#part` and `|words`).
    pub fn rename_links(&mut self, old: &str, new: &str) {
        let fix = |t: &mut String| rename_in(t, old, new);
        for e in &mut self.entities {
            fix(&mut e.description);
            fix(&mut e.dm_notes);
            for a in &mut e.aliases {
                fix(&mut a.description);
                fix(&mut a.told);
            }
            for n in &mut e.campaign_notes {
                fix(&mut n.text);
            }
        }
        for ev in &mut self.timeline {
            fix(&mut ev.description);
        }
    }

    /// The dates written as links in entries' and events' text, by date.
    pub fn date_mentions(&self) -> Vec<DateMention> {
        let mut out = Vec::new();
        for (from, text) in self.texts() {
            for l in wikilinks(text) {
                if let Target::Date(date) = self.link_target(&l.target) {
                    out.push(DateMention { date, from: from.clone(), snippet: snippet(text, l.range) });
                }
            }
        }
        out.sort_by_key(|m| self.calendar.ordinal(&m.date));
        out
    }

    /// The dates an entry's text mentions.
    pub fn dates_of(&self, id: &str) -> Vec<DateMention> {
        self.date_mentions().into_iter().filter(|m| m.from == Source::Entity(id.to_string())).collect()
    }
}

/// Make every link to `old` in a text say `new` (keeping its `#part` and
/// `|words`).
pub fn rename_in(t: &mut String, old: &str, new: &str) {
    let (old_l, new) = (old.trim().to_lowercase(), new.trim());
    if old_l.is_empty() || new.is_empty() || old_l == new.to_lowercase() {
        return;
    }
    let links = wikilinks(t);
    for l in links.iter().rev() {
        if l.target.to_lowercase() == old_l {
            let mut s = format!("[[{new}");
            if !l.part.is_empty() {
                s.push('#');
                s.push_str(&l.part);
            }
            if !l.alias.is_empty() {
                s.push('|');
                s.push_str(&l.alias);
            }
            s.push_str("]]");
            t.replace_range(l.range.clone(), &s);
        }
    }
}

/// The track a link names when it is written `[[audio:Storm]]` ("Storm"),
/// upper or lower case.
pub fn audio_link(target: &str) -> Option<&str> {
    let t = target.trim();
    t.get(..6).filter(|p| p.eq_ignore_ascii_case("audio:")).map(|_| t[6..].trim()).filter(|n| !n.is_empty())
}
