//! The Campaign Guide: the DM's own book of a campaign. Its pages are in one
//! list, each as deep in the table of contents as its `depth` says, and their
//! text is plain, with a few marks ([`blocks`]) and things from the app put in
//! by what they are ([`Thing`]), so the book always shows them as they are now.
//!
//! Kept in the save's `guide/guide.toml`, with its pictures in
//! `guide/pictures/`. Only the DM has it: it is never sent to players.

use crate::model::{CombatantKind, Encounter, Kind, MapState};
use crate::World;
use serde::{Deserialize, Serialize};
use std::ops::Range;
use std::path::PathBuf;

/// The folder in a campaign's save, and the pictures' in it.
pub const FOLDER: &str = "guide";
pub const PICTURES: &str = "pictures";
/// The deepest a page goes: a chapter is 0.
pub const DEEPEST: u8 = 3;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Guide {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub title: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub subtitle: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub author: String,
    /// The cover's picture, a file in `pictures/`.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub cover: String,
    /// The setting it is for, by id, in a guide that is no campaign's
    /// (`crate::own_guides`); empty: none.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub setting: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pages: Vec<Page>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Page {
    pub id: String,
    pub title: String,
    #[serde(skip_serializing_if = "is_zero")]
    pub depth: u8,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub text: String,
}

fn is_zero(n: &u8) -> bool {
    *n == 0
}

/// Where a page goes in the table of contents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Move {
    Up,
    Down,
    /// Under the page before it.
    In,
    /// Beside the page it is under.
    Out,
}

impl Guide {
    pub fn is_empty(&self) -> bool {
        *self == Guide::default()
    }

    pub fn page(&self, id: &str) -> Option<&Page> {
        self.pages.iter().find(|p| p.id == id)
    }

    /// The page of a title, for `[[links]]`.
    pub fn titled(&self, title: &str) -> Option<&Page> {
        let t = title.trim().to_lowercase();
        self.pages.iter().find(|p| !t.is_empty() && p.title.trim().to_lowercase() == t)
    }

    /// Fix what a file written by hand may get wrong: ids missing or twice,
    /// and a page deeper than one step under the page before it.
    pub fn normalize(&mut self) {
        let mut seen = std::collections::HashSet::new();
        for i in 0..self.pages.len() {
            // a link names a module's page as `module/page`
            self.pages[i].id = self.pages[i].id.replace('/', "_");
            if self.pages[i].id.trim().is_empty() || !seen.insert(self.pages[i].id.clone()) {
                self.pages[i].id = self.new_id();
                seen.insert(self.pages[i].id.clone());
            }
            let most = if i == 0 { 0 } else { (self.pages[i - 1].depth + 1).min(DEEPEST) };
            self.pages[i].depth = self.pages[i].depth.min(most);
        }
    }

    fn new_id(&self) -> String {
        (1..).map(|n| format!("p{n}")).find(|id| self.page(id).is_none()).unwrap_or_default()
    }

    /// The page at `i` with everything under it.
    pub fn family(&self, i: usize) -> Range<usize> {
        let depth = self.pages[i].depth;
        let n = self.pages[i + 1..].iter().take_while(|p| p.depth > depth).count();
        i..i + 1 + n
    }

    /// The page the one at `i` is under.
    pub fn parent(&self, i: usize) -> Option<usize> {
        (0..i).rev().find(|j| self.pages[*j].depth < self.pages[i].depth)
    }

    /// A new chapter, at the end.
    pub fn add_chapter(&mut self, title: &str) -> String {
        self.insert(self.pages.len(), title, 0)
    }

    /// A new page, last of those under the page `id`; beside it when it is
    /// as deep as a page can be.
    pub fn add_under(&mut self, id: &str, title: &str) -> Option<String> {
        let i = self.pages.iter().position(|p| p.id == id)?;
        let depth = (self.pages[i].depth + 1).min(DEEPEST);
        Some(self.insert(self.family(i).end, title, depth))
    }

    fn insert(&mut self, at: usize, title: &str, depth: u8) -> String {
        let id = self.new_id();
        self.pages.insert(at, Page { id: id.clone(), title: title.trim().into(), depth, text: String::new() });
        id
    }

    /// Take out a page and everything under it.
    pub fn remove(&mut self, id: &str) {
        if let Some(i) = self.pages.iter().position(|p| p.id == id) {
            self.pages.drain(self.family(i));
        }
    }

    /// Where the page at `i` and those under it would go: before what is at
    /// that place now, and how deep.
    fn place(&self, i: usize, how: Move) -> Option<(usize, u8)> {
        let depth = self.pages[i].depth;
        let end = self.family(i).end;
        let before = |i: usize| (0..i).rev().take_while(|j| self.pages[*j].depth >= self.pages[i].depth).find(|j| self.pages[*j].depth == self.pages[i].depth);
        match how {
            // past the page before it, or to the end of the chapter before
            Move::Up => before(i).or_else(|| self.parent(i).filter(|p| before(*p).is_some())).map(|j| (j, depth)),
            Move::Down => {
                let next = self.pages.get(end)?;
                if next.depth == depth {
                    Some((self.family(end).end, depth))
                } else {
                    (next.depth + 1 == depth).then_some((end + 1, depth))
                }
            }
            Move::In => {
                let deepest = self.pages[i..end].iter().map(|p| p.depth).max()?;
                (before(i).is_some() && deepest < DEEPEST).then_some((i, depth + 1))
            }
            Move::Out => self.parent(i).map(|p| (self.family(p).end, depth - 1)),
        }
    }

    pub fn can_move(&self, id: &str, how: Move) -> bool {
        self.pages.iter().position(|p| p.id == id).is_some_and(|i| self.place(i, how).is_some())
    }

    pub fn shift(&mut self, id: &str, how: Move) {
        let Some(i) = self.pages.iter().position(|p| p.id == id) else { return };
        let Some((to, depth)) = self.place(i, how) else { return };
        let family = self.family(i);
        let (n, was) = (family.len(), self.pages[i].depth);
        let mut moved: Vec<Page> = self.pages.drain(family.clone()).collect();
        for p in &mut moved {
            p.depth = p.depth - was + depth;
        }
        let to = if to >= family.end { to - n } else { to };
        self.pages.splice(to..to, moved);
    }

    /// The pages with every one of these words in their title or text, and
    /// for a page found by its text, the line it is in.
    pub fn search(&self, words: &str) -> Vec<(String, String)> {
        let words: Vec<String> = words.to_lowercase().split_whitespace().map(String::from).collect();
        if words.is_empty() {
            return Vec::new();
        }
        let mut titles = Vec::new();
        let mut texts = Vec::new();
        for p in &self.pages {
            let title = p.title.to_lowercase();
            if words.iter().all(|w| title.contains(w)) {
                titles.push((p.id.clone(), String::new()));
                continue;
            }
            let text = crate::wikilinks::plain(&p.text);
            let low = text.to_lowercase();
            if words.iter().all(|w| title.contains(w) || low.contains(w)) {
                let line = text.lines().find(|l| words.iter().any(|w| l.to_lowercase().contains(w))).unwrap_or_default().trim();
                let mut shown: String = line.chars().take(120).collect();
                if shown.len() < line.len() {
                    shown.push('…');
                }
                texts.push((p.id.clone(), shown));
            }
        }
        titles.extend(texts);
        titles
    }
}

// ---------------------------------------------------------------- the text

/// Something of the app's in a page, on a line of its own:
/// `{{creature:ogre}}`, `{{picture:mill.jpg|The old mill}}`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Thing {
    pub what: What,
    pub id: String,
    /// Words under it, for a picture or a map.
    pub caption: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum What {
    Content(Kind),
    /// The setting itself: its description.
    Setting,
    /// An entry of the setting.
    Entry,
    /// An entry only the campaign has.
    File,
    /// One of the campaign's maps.
    Map,
    /// One of the setting's.
    WorldMap,
    /// A map of a book, by `<book>/<id>`.
    BookMap,
    /// Creatures to fight: `ogre x2, wolf` (`crate::modules::counted`).
    Fight,
    /// Treasure to find: `2d6 gp, potion_of_healing` (`crate::modules::treasure_of`).
    Treasure,
    /// XP for something: how much, and in the caption what for.
    Xp,
    /// A prepared encounter, by its name.
    Encounter,
    /// A file in the guide's `pictures/`.
    Picture,
}

impl What {
    pub fn key(self) -> &'static str {
        match self {
            What::Content(Kind::Species) => "race",
            What::Content(Kind::Class) => "class",
            What::Content(Kind::Subclass) => "subclass",
            What::Content(Kind::Background) => "background",
            What::Content(Kind::Item) => "item",
            What::Content(Kind::Feat) => "feat",
            What::Content(Kind::Spell) => "spell",
            What::Content(Kind::Creature) => "creature",
            What::Content(Kind::SettingFeature) => "setting_feature",
            What::Content(Kind::Extra) => "extra",
            What::Setting => "setting",
            What::Entry => "entry",
            What::File => "file",
            What::Map => "map",
            What::WorldMap => "world_map",
            What::BookMap => "book_map",
            What::Fight => "fight",
            What::Treasure => "treasure",
            What::Xp => "xp",
            What::Encounter => "encounter",
            What::Picture => "picture",
        }
    }

    pub fn named(key: &str) -> Option<What> {
        [What::Setting, What::Entry, What::File, What::Map, What::WorldMap, What::BookMap, What::Fight, What::Treasure, What::Xp, What::Encounter, What::Picture].into_iter().chain(Kind::ALL.into_iter().map(What::Content)).find(|w| w.key() == key)
    }
}

impl Thing {
    pub fn new(what: What, id: &str) -> Self {
        Self { what, id: id.into(), caption: String::new() }
    }

    /// A line that is one, as written in a page.
    pub fn parse(line: &str) -> Option<Self> {
        let inner = line.trim().strip_prefix("{{")?.strip_suffix("}}")?;
        let (key, rest) = inner.split_once(':')?;
        let (id, caption) = rest.split_once('|').unwrap_or((rest, ""));
        let id = id.trim();
        (!id.is_empty()).then(|| Some(Self { what: What::named(key.trim())?, id: id.into(), caption: caption.trim().into() }))?
    }

    pub fn written(&self) -> String {
        if self.caption.is_empty() {
            format!("{{{{{}:{}}}}}", self.what.key(), self.id)
        } else {
            format!("{{{{{}:{}|{}}}}}", self.what.key(), self.id, self.caption)
        }
    }
}

/// A piece of a page.
#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    /// `# ` big, `## ` smaller, `### ` smallest.
    Heading(u8, String),
    /// Lines of text; a line break in it is one on the page.
    Para(String),
    /// `* ` or `- `, or numbered: `1. `.
    Item { number: String, text: String },
    /// `> `: boxed text to read to the players.
    ReadAloud(Vec<Block>),
    /// `! `: a box for the DM.
    Sidebar(Vec<Block>),
    /// `| a | b |`: the first row is its head.
    Table(Vec<Vec<String>>),
    Thing(Thing),
    /// `===`: a new page starts here in the PDF.
    PageBreak,
}

#[derive(PartialEq, Clone, Copy)]
enum Line {
    Text,
    Read,
    Side,
    Row,
    Other,
}

fn line_of(l: &str) -> Line {
    let boxed = |m: char| l == m.to_string() || l.starts_with(&format!("{m} "));
    if boxed('>') {
        Line::Read
    } else if boxed('!') {
        Line::Side
    } else if l.len() > 1 && l.starts_with('|') {
        Line::Row
    } else if l.is_empty() || l == "===" || heading(l).is_some() || item(l).is_some() || Thing::parse(l).is_some() {
        Line::Other
    } else {
        Line::Text
    }
}

fn heading(l: &str) -> Option<(u8, &str)> {
    let n = l.chars().take_while(|c| *c == '#').count();
    let t = l[n..].strip_prefix(' ')?.trim();
    ((1..=3).contains(&n) && !t.is_empty()).then_some((n as u8, t))
}

fn item(l: &str) -> Option<(&str, &str)> {
    if let Some(t) = l.strip_prefix("* ").or_else(|| l.strip_prefix("- ")) {
        return Some(("", t.trim()));
    }
    let (n, t) = l.split_once(". ")?;
    ((1..=3).contains(&n.len()) && n.chars().all(|c| c.is_ascii_digit())).then_some((n, t.trim()))
}

/// The cells of a row. A `|` inside a `[[link|its words]]` doesn't end one.
fn cells(row: &str) -> Vec<String> {
    let row = row.trim();
    let row = row.strip_prefix('|').unwrap_or(row);
    let row = row.strip_suffix('|').unwrap_or(row);
    let mut out = vec![String::new()];
    let mut link = false;
    let mut chars = row.chars().peekable();
    while let Some(c) = chars.next() {
        match (c, chars.peek()) {
            ('[', Some('[')) => link = true,
            (']', Some(']')) => link = false,
            _ => {}
        }
        if c == '|' && !link {
            out.push(String::new());
        } else if let Some(cell) = out.last_mut() {
            cell.push(c);
        }
    }
    out.into_iter().map(|c| c.trim().to_string()).collect()
}

/// A page's text cut into what to draw.
pub fn blocks(text: &str) -> Vec<Block> {
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let kind = line_of(lines[i]);
        if kind == Line::Other {
            let l = lines[i];
            if l == "===" {
                out.push(Block::PageBreak);
            } else if let Some((n, t)) = heading(l) {
                out.push(Block::Heading(n, t.into()));
            } else if let Some((n, t)) = item(l) {
                out.push(Block::Item { number: n.into(), text: t.into() });
            } else if let Some(t) = Thing::parse(l) {
                out.push(Block::Thing(t));
            }
            i += 1;
            continue;
        }
        let n = lines[i..].iter().take_while(|l| line_of(l) == kind).count();
        let run = &lines[i..i + n];
        i += n;
        // what is in a box is text of its own, but a box in it is not drawn
        let inside = || blocks(&run.iter().map(|l| l[1..].trim()).collect::<Vec<_>>().join("\n"));
        out.push(match kind {
            Line::Read => Block::ReadAloud(inside()),
            Line::Side => Block::Sidebar(inside()),
            Line::Row => {
                let rule = |r: &Vec<String>| r.iter().all(|c| !c.is_empty() && c.chars().all(|c| matches!(c, '-' | ':')));
                let mut rows: Vec<Vec<String>> = run.iter().map(|l| cells(l)).filter(|r| !rule(r)).collect();
                let wide = rows.iter().map(Vec::len).max().unwrap_or(0);
                rows.iter_mut().for_each(|r| r.resize(wide, String::new()));
                if rows.is_empty() {
                    continue;
                }
                Block::Table(rows)
            }
            _ => Block::Para(run.join("\n")),
        });
    }
    out
}

/// How words are drawn.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Mark {
    pub bold: bool,
    pub italic: bool,
}

/// Text cut at its `**bold**`, `*italic*` and `***bold italic***` words. A star that isn't one of
/// a pair, or has a space inside it, is a star.
pub fn marks(text: &str) -> Vec<(String, Mark)> {
    fn cut(text: &str, mark: Mark, out: &mut Vec<(String, Mark)>) {
        let mut from = 0;
        let mut at = 0;
        while let Some(p) = text[at..].find('*') {
            let open = at + p;
            let rest = &text[open..];
            let star = if rest.starts_with("***") {
                "***"
            } else if rest.starts_with("**") {
                "**"
            } else {
                "*"
            };
            let start = open + star.len();
            let word = |c: Option<char>| c.is_some_and(|c| !c.is_whitespace() && c != '*');
            let close = word(text[start..].chars().next())
                .then(|| {
                    let mut look = start;
                    while let Some(q) = text[look..].find(star) {
                        let c = look + q;
                        // a lone star isn't half of a pair
                        let run = text[c..].chars().take_while(|c| *c == '*').count();
                        if (star != "*" || run != 2) && word(text[..c].chars().next_back()) {
                            return Some(c);
                        }
                        look = c + run;
                    }
                    None
                })
                .flatten();
            match close {
                Some(c) => {
                    if open > from {
                        out.push((text[from..open].into(), mark));
                    }
                    let inner = Mark { bold: mark.bold || star != "*", italic: mark.italic || star != "**" };
                    cut(&text[start..c], inner, out);
                    from = c + star.len();
                    at = from;
                }
                None => at = start,
            }
        }
        if from < text.len() {
            out.push((text[from..].into(), mark));
        }
    }
    let mut out = Vec::new();
    cut(text, Mark::default(), &mut out);
    out
}

// --------------------------------------------------------- writing buttons

/// The whole lines a range is in.
fn whole_lines(text: &str, at: &Range<usize>) -> Range<usize> {
    let start = text[..at.start].rfind('\n').map_or(0, |i| i + 1);
    let end = text[at.end..].find('\n').map_or(text.len(), |i| at.end + i);
    start..end
}

/// Put a mark (`# `, `* `, `> `) before the lines selected, or take it off
/// when they all have it. Returns what is selected after.
pub fn mark_lines(text: &mut String, at: Range<usize>, mark: &str) -> Range<usize> {
    let r = whole_lines(text, &at);
    let lines: Vec<&str> = text[r.clone()].split('\n').collect();
    let bare = |l: &str| ["### ", "## ", "# ", "* ", "> ", "! "].iter().find_map(|m| l.strip_prefix(m).map(String::from)).unwrap_or_else(|| l.to_string());
    let all = lines.iter().all(|l| l.starts_with(mark) || l.is_empty()) && lines.iter().any(|l| l.starts_with(mark));
    let new = lines.iter().map(|l| if all { bare(l) } else { format!("{mark}{}", bare(l)) }).collect::<Vec<_>>().join("\n");
    text.replace_range(r.clone(), &new);
    let end = r.start + new.len();
    if at.is_empty() { end..end } else { r.start..end }
}

/// Put stars around the words selected.
pub fn mark_words(text: &mut String, at: Range<usize>, star: &str) -> Range<usize> {
    let picked = text[at.clone()].trim().to_string();
    let lead = text[at.clone()].len() - text[at.clone()].trim_start().len();
    let start = at.start + lead;
    text.replace_range(start..start + picked.len(), &format!("{star}{picked}{star}"));
    let a = start + star.len();
    a..a + picked.len()
}

/// Put text on lines of its own after the line the cursor is on.
pub fn put_in(text: &mut String, at: usize, what: &str) -> Range<usize> {
    let line = whole_lines(text, &(at..at));
    let empty = text[line.clone()].trim().is_empty();
    let before = if text[..line.end].trim().is_empty() || empty { "" } else { "\n\n" };
    let rest = &text[line.end..];
    let after = if rest.trim().is_empty() || rest.starts_with('\n') { "\n" } else { "\n\n" };
    text.insert_str(line.end, &format!("{before}{what}{after}"));
    let end = line.end + before.len() + what.len() + after.len();
    end..end
}

// ------------------------------------------------------ things in the world

impl World {
    /// The campaign's map of an id: the one in play or on the shelf.
    pub fn map_by_id(&self, id: &str) -> Option<&MapState> {
        std::iter::once(&self.campaign.map).chain(&self.campaign.maps).find(|m| m.id == id)
    }

    /// A prepared encounter by its name.
    pub fn future_named(&self, name: &str) -> Option<&Encounter> {
        self.campaign.future.iter().find(|e| e.name.trim() == name.trim())
    }

    /// The file of a picture of the guide.
    pub fn guide_picture(&self, file: &str) -> Option<PathBuf> {
        let name = std::path::Path::new(file).file_name()?;
        self.pictures_of_guide().map(|d| d.join(name)).filter(|p| p.is_file())
    }

    /// The folder the pictures of the guide in hand are in.
    pub fn pictures_of_guide(&self) -> Option<PathBuf> {
        let dir = self.guide_folder.clone().or_else(|| self.save_dir.as_ref().map(|d| d.join(FOLDER)))?;
        Some(dir.join(PICTURES))
    }

    /// What a thing in the guide is called; none when it isn't there.
    pub fn thing_name(&self, t: &Thing) -> Option<String> {
        let id = t.id.as_str();
        let setting = self.setting.as_ref();
        let or = |n: &str| if n.trim().is_empty() { "No name".to_string() } else { n.trim().to_string() };
        match t.what {
            What::Content(k) => self.library.get(k, id).map(|e| or(e.name())),
            What::Setting => setting.filter(|s| s.id == id).map(|s| or(&s.name)),
            What::Entry => setting.and_then(|s| s.entity(id)).map(|e| or(&e.name)),
            What::File => self.campaign.file(id).map(|f| or(&f.name)),
            What::Map => self.map_by_id(id).map(|m| or(&m.name)),
            What::WorldMap => setting.and_then(|s| s.maps.iter().find(|m| m.id == id)).map(|m| or(&m.name)),
            What::Encounter => self.future_named(id).map(|e| or(&e.name)),
            What::Picture => self.guide_picture(id).map(|_| id.to_string()),
            What::BookMap => self.book_map(id).map(|m| or(&m.map.name)),
            What::Fight | What::Treasure | What::Xp => Some(if t.caption.is_empty() { match t.what { What::Fight => "A fight", What::Treasure => "Treasure", _ => "XP" }.into() } else { t.caption.clone() }),
        }
    }

    /// The things of a kind to pick from, by name: their id, their name and
    /// which book they are of.
    pub fn guide_things(&self, what: What) -> Vec<(String, String, String)> {
        let plain = |v: Vec<(String, String)>| v.into_iter().map(|(id, n)| (id, n, String::new())).collect::<Vec<_>>();
        let setting = self.setting.as_ref();
        let mut v = match what {
            What::Content(k) => self.library.list(k).into_iter().map(|(id, n)| {
                let book = self.library.pack_of(k, &id).map(|p| p.name.clone()).unwrap_or_default();
                (id, n, book)
            }).collect(),
            What::Setting => plain(setting.map(|s| (s.id.clone(), s.name.clone())).into_iter().collect()),
            What::Entry => setting.map(|s| s.entities.iter().map(|e| (e.id.clone(), e.name.clone(), e.kind.clone())).collect()).unwrap_or_default(),
            What::File => self.own_files().map(|f| (f.id.clone(), f.name.clone(), f.kind.clone())).collect(),
            What::Map => plain(self.guide_maps().map(|m| (m.id.clone(), m.name.clone())).collect()),
            What::WorldMap => plain(setting.map(|s| s.maps.iter().map(|m| (m.id.clone(), m.name.clone())).collect()).unwrap_or_default()),
            What::BookMap => self.library.maps.iter().map(|m| (format!("{}/{}", m.book, m.map.id), m.map.name.clone(), m.book.clone())).collect(),
            What::Fight | What::Treasure | What::Xp => Vec::new(),
            What::Encounter => plain(self.campaign.future.iter().filter(|e| !e.name.trim().is_empty()).map(|e| (e.name.trim().to_string(), e.name.trim().to_string())).collect()),
            What::Picture => {
                let files = self.pictures_of_guide().and_then(|d| std::fs::read_dir(d).ok()).into_iter().flatten().flatten();
                plain(files.filter(|e| e.path().is_file()).map(|e| e.file_name().to_string_lossy().to_string()).map(|n| (n.clone(), n)).collect())
            }
        };
        v.sort_by_key(|(_, n, _)| n.to_lowercase());
        v
    }

    /// Entries only the campaign has.
    fn own_files(&self) -> impl Iterator<Item = &crate::campaign_files::CampaignFile> {
        self.campaign.files.iter().filter(|f| self.setting.as_ref().and_then(|s| s.entity(&f.entry)).is_none())
    }

    /// The campaign's maps with something on them.
    fn guide_maps(&self) -> impl Iterator<Item = &MapState> {
        std::iter::once(&self.campaign.map).chain(&self.campaign.maps).filter(|m| !m.id.is_empty() && (!m.image.is_empty() || !m.walls.is_empty() || m.cells.iter().any(|r| r.chars().any(|c| c != '.'))))
    }

    /// Chapters the campaign could fill, each with the pages that aren't in
    /// the guide yet.
    pub fn guide_layout(&self) -> Vec<(String, Vec<Thing>)> {
        let there: std::collections::HashSet<(What, String)> = self.campaign.guide.pages.iter().flat_map(|p| p.text.lines().filter_map(|l| Thing::parse(l.trim_start_matches(['>', '!', ' '])))).map(|t| (t.what, t.id)).collect();
        let mut out: Vec<(String, Vec<Thing>)> = ["The World", "Places", "Factions", "People", "Encounters", "Maps", "Treasures", "Handouts", "Notes"].map(|n| (n.to_string(), Vec::new())).into();
        let mut put = |chapter: &str, what: What, id: &str| {
            if id.trim().is_empty() || there.contains(&(what, id.to_string())) {
                return;
            }
            let i = out.iter().position(|(n, _)| n == chapter).unwrap_or_else(|| {
                out.push((chapter.to_string(), Vec::new()));
                out.len() - 1
            });
            let t = Thing::new(what, id);
            if !out[i].1.contains(&t) {
                out[i].1.push(t);
            }
        };
        let chapter = |kind: &str| -> String {
            match kind {
                "location" => "Places".into(),
                "faction" | "organization" => "Factions".into(),
                "npc" => "People".into(),
                "item" => "Treasures".into(),
                "handout" => "Handouts".into(),
                "note" | "" => "Notes".into(),
                own => crate::creature_list::capital(own),
            }
        };
        let mut beasts: Vec<String> = Vec::new();
        if let Some(s) = &self.setting {
            if !s.description.trim().is_empty() {
                put("The World", What::Setting, &s.id);
            }
            for m in &s.maps {
                put("The World", What::WorldMap, &m.id);
            }
        }
        // entries in the order of their names, as in an index
        let mut entries: Vec<(&str, String, What, &str, &str)> = self.setting.iter().flat_map(|s| &s.entities).map(|e| (e.kind.as_str(), e.name.to_lowercase(), What::Entry, e.id.as_str(), e.statblock.as_str())).collect();
        entries.extend(self.own_files().map(|f| (f.kind.as_str(), f.name.to_lowercase(), What::File, f.id.as_str(), f.statblock.as_str())));
        entries.sort_by(|a, b| a.1.cmp(&b.1));
        for (kind, _, what, id, block) in entries {
            put(&chapter(kind), what, id);
            beasts.push(block.to_string());
        }
        for e in &self.campaign.future {
            put("Encounters", What::Encounter, e.name.trim());
            beasts.extend(e.combatants.iter().filter_map(|c| match &c.kind {
                CombatantKind::Creature { template } => Some(template.clone()),
                _ => None,
            }));
        }
        for m in self.guide_maps() {
            put("Maps", What::Map, &m.id);
        }
        let mut beasts: Vec<(String, String)> = beasts.into_iter().filter_map(|id| Some((self.library.creatures.get(&id)?.name.to_lowercase(), id))).collect();
        beasts.sort();
        for (_, id) in &beasts {
            put("Creatures", What::Content(Kind::Creature), id);
        }
        out.retain(|(_, t)| !t.is_empty());
        out
    }

    /// Put these chapters in the guide, a page for each thing. A chapter it
    /// has already gets the new pages at its end. Returns how many pages.
    pub fn guide_fill(&mut self, chapters: &[String]) -> usize {
        let mut n = 0;
        for (chapter, things) in self.guide_layout().into_iter().filter(|(c, _)| chapters.contains(c)) {
            let there = self.campaign.guide.pages.iter().find(|p| p.depth == 0 && p.title.trim().eq_ignore_ascii_case(&chapter)).map(|p| p.id.clone());
            let id = there.unwrap_or_else(|| self.campaign.guide.add_chapter(&chapter));
            for t in things {
                let name = self.thing_name(&t).unwrap_or_default();
                if let Some(new) = self.campaign.guide.add_under(&id, &name) {
                    if let Some(p) = self.campaign.guide.pages.iter_mut().find(|p| p.id == new) {
                        p.text = t.written();
                        n += 1;
                    }
                }
            }
        }
        n
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn book(pages: &[(&str, u8)]) -> Guide {
        let mut g = Guide { pages: pages.iter().map(|(t, d)| Page { title: t.to_string(), depth: *d, ..Default::default() }).collect(), ..Default::default() };
        g.normalize();
        g
    }

    fn shown(g: &Guide) -> String {
        g.pages.iter().map(|p| format!("{}{}", p.title, p.depth)).collect::<Vec<_>>().join(" ")
    }

    fn id(g: &Guide, t: &str) -> String {
        g.pages.iter().find(|p| p.title == t).unwrap().id.clone()
    }

    #[test]
    fn pages_move_with_those_under_them() {
        let start = book(&[("A", 0), ("a", 1), ("b", 1), ("x", 2), ("B", 0), ("c", 1)]);
        let after = |t: &str, m: Move| {
            let mut g = start.clone();
            assert_eq!(g.can_move(&id(&g, t), m), { let was = g.clone(); g.shift(&id(&was, t), m); g != was }, "{t} {m:?}");
            shown(&g)
        };
        let same = shown(&start);
        assert_eq!(after("b", Move::Up), "A0 b1 x2 a1 B0 c1");
        assert_eq!(after("a", Move::Down), "A0 b1 x2 a1 B0 c1");
        assert_eq!(after("A", Move::Down), "B0 c1 A0 a1 b1 x2");
        assert_eq!(after("c", Move::Up), "A0 a1 b1 x2 c1 B0", "into the chapter before");
        assert_eq!(after("b", Move::Down), "A0 a1 B0 b1 x2 c1", "into the next one");
        assert_eq!(after("a", Move::Up), same);
        assert_eq!(after("c", Move::Down), same);
        assert_eq!(after("b", Move::In), "A0 a1 b2 x3 B0 c1");
        assert_eq!(after("a", Move::In), same, "nothing before it to go under");
        assert_eq!(after("a", Move::Out), "A0 b1 x2 a0 B0 c1", "what followed it stays in its chapter");
        assert_eq!(after("A", Move::Out), same);
    }

    #[test]
    fn pages_are_added_and_taken_out() {
        let mut g = book(&[("A", 0), ("a", 1), ("B", 4)]);
        assert_eq!(shown(&g), "A0 a1 B2", "no page is two steps under the one before");
        let a = id(&g, "A");
        let new = g.add_under(&a, " New ").unwrap();
        g.add_chapter("End");
        assert_eq!(shown(&g), "A0 a1 B2 New1 End0");
        let deep = g.add_under(&new, "2").and_then(|i| g.add_under(&i, "3")).and_then(|i| g.add_under(&i, "4")).unwrap();
        assert_eq!(g.page(&deep).unwrap().depth, DEEPEST);
        g.remove(&a);
        assert_eq!(shown(&g), "End0");
        let mut twice = Guide { pages: vec![Page { id: "p1".into(), ..Default::default() }, Page { id: "p1".into(), ..Default::default() }], ..Default::default() };
        twice.normalize();
        assert_ne!(twice.pages[0].id, twice.pages[1].id);
    }

    #[test]
    fn text_is_cut_into_blocks() {
        let b = blocks("# The Mill\nIt creaks.\nStill.\n\n* one\n2. two\n> You hear\n> * a creak\n! # Secret\n! It's Moss.\n| Roll | What |\n|---|:-:|\n| 1 | [[Moss|the miller]] |\n===\n{{creature:ogre}}\n{{nothing:x}}\n#hash");
        let p = |t: &str| Block::Para(t.into());
        assert_eq!(b, [
            Block::Heading(1, "The Mill".into()),
            p("It creaks.\nStill."),
            Block::Item { number: "".into(), text: "one".into() },
            Block::Item { number: "2".into(), text: "two".into() },
            Block::ReadAloud(vec![p("You hear"), Block::Item { number: "".into(), text: "a creak".into() }]),
            Block::Sidebar(vec![Block::Heading(1, "Secret".into()), p("It's Moss.")]),
            Block::Table(vec![vec!["Roll".into(), "What".into()], vec!["1".into(), "[[Moss|the miller]]".into()]]),
            Block::PageBreak,
            Block::Thing(Thing::new(What::Content(Kind::Creature), "ogre")),
            p("{{nothing:x}}\n#hash"),
        ]);
        for w in Kind::ALL.into_iter().map(What::Content) {
            let t = Thing { caption: "words".into(), ..Thing::new(w, "a") };
            assert_eq!(Thing::parse(&t.written()), Some(t));
        }
        for odd in [">", "!", "|", "||", "#", "{{", "{{}}", "{{:}}", "é", "> é", "**", "* "] {
            blocks(odd);
        }
    }

    #[test]
    fn stars_mark_words() {
        let m = |t: &str| marks(t).into_iter().map(|(t, m)| format!("{}{}{t}", if m.bold { "B" } else { "" }, if m.italic { "I" } else { "" })).collect::<Vec<_>>().join("/");
        assert_eq!(m("a **big** and *odd* mill"), "a /Bbig/ and /Iodd/ mill");
        assert_eq!(m("**a *b* c**"), "Ba /BIb/B c");
        assert_eq!(m("*a **b** c*"), "Ia /BIb/I c");
        assert_eq!(m("2 * 3 * 4 and **"), "2 * 3 * 4 and **");
        assert_eq!(m("***é"), "***é");
        assert_eq!(m("***The mill.*** It *creaks*"), "BIThe mill./ It /Icreaks");
        assert_eq!(m("one ***two***, **three**"), "one /BItwo/, /Bthree");
        assert_eq!(m("**[[Holt|the *old* man]]**"), "B[[Holt|the /BIold/B man]]");
    }

    #[test]
    fn the_writing_buttons() {
        let mut t = "one\ntwo\nthree".to_string();
        let r = mark_lines(&mut t, 1..5, "> ");
        assert_eq!(t, "> one\n> two\nthree");
        mark_lines(&mut t, r.clone(), "# ");
        assert_eq!(t, "# one\n# two\nthree", "one mark in place of another");
        mark_lines(&mut t, 0..11, "# ");
        assert_eq!(t, "one\ntwo\nthree");
        let r = mark_words(&mut t, 3..7, "**");
        assert_eq!((t.as_str(), &t[r]), ("one\n**two**\nthree", "two"));
        let mut t = "one\ntwo".to_string();
        let r = put_in(&mut t, 1, "X");
        assert_eq!((t.as_str(), r), ("one\n\nX\n\ntwo", 7..7));
        let mut t = String::new();
        put_in(&mut t, 0, "X");
        assert_eq!(t, "X\n");
    }

    #[test]
    fn search_finds_titles_first() {
        let mut g = book(&[("Inn", 0), ("Mill", 0)]);
        g.pages[0].text = "Quiet.\nThe [[Old Mill|mill]] is near.".into();
        let found = g.search("MILL");
        assert_eq!(found.iter().map(|f| f.1.as_str()).collect::<Vec<_>>(), ["", "The mill is near."]);
        assert_eq!(found[0].0, id(&g, "Mill"));
        assert!(g.search("  ").is_empty());
    }

    #[test]
    fn the_campaign_fills_it_once() {
        let mut lib = crate::Library::default();
        lib.creatures.insert("mud_imp".into(), crate::model::Creature { id: "mud_imp".into(), name: "Mud Imp".into(), ..Default::default() });
        let mut w = {
            let mut w = World::new(Vec::new());
            w.library = lib;
            w
        };
        let npc = w.campaign.new_file("npc", "Moss");
        w.campaign.files[0].statblock = "mud_imp".into();
        w.campaign.new_file("ship", "Heron");
        w.campaign.future.push(Encounter { name: "At the mill".into(), ..Default::default() });
        let names: Vec<String> = w.guide_layout().into_iter().map(|(n, _)| n).collect();
        assert_eq!(names, ["People", "Encounters", "Ship", "Creatures"]);
        assert_eq!(w.guide_fill(&names[..2]), 2);
        assert_eq!(shown(&w.campaign.guide), "People0 Moss1 Encounters0 At the mill1");
        assert_eq!(w.campaign.guide.pages[1].text, format!("{{{{file:{npc}}}}}"));
        assert_eq!(w.guide_fill(&names[..2]), 0, "it is there already");
        w.campaign.new_file("npc", "Reed");
        assert_eq!(w.guide_fill(&names[..1]), 1);
        assert_eq!(shown(&w.campaign.guide), "People0 Moss1 Reed1 Encounters0 At the mill1");
        assert_eq!(w.thing_name(&Thing::new(What::Content(Kind::Creature), "mud_imp")).as_deref(), Some("Mud Imp"));
        assert_eq!(w.thing_name(&Thing::new(What::Map, "gone")), None);
    }
}
