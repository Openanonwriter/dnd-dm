//! The Campaign Guide laid out as a book, for the DM to print or read: a
//! cover, the contents, and its pages in two columns. The PDF itself is
//! written by `pdf.rs`; the parchment and ornaments are drawn here.

use crate::pdf::{Bookmark, Color, Font, Pdf};
use crate::ui::setting::type_label;
use dnd_core::expr::fmt_bonus;
use dnd_core::guide::{self, Block, Guide, Thing, What};
use dnd_core::model::{ability_mod, ordinal_level, CombatantKind, Creature, Encounter, Kind, MapState};
use dnd_core::{modules, wikilinks, World};
use std::collections::HashMap;
use std::path::PathBuf;

const PW: f32 = 612.0;
const PH: f32 = 792.0;
const SIDE: f32 = 50.0;
const TOP: f32 = 54.0;
const BOTTOM: f32 = 726.0;
const GAP: f32 = 22.0;
const COL: f32 = (PW - 2.0 * SIDE - GAP) / 2.0;
const WIDE: f32 = PW - 2.0 * SIDE;

const REG: usize = 0;
const ITAL: usize = 1;
const BOLD: usize = 2;
const BOTH: usize = 3;
const TITLE: usize = 4;
/// For letters the others don't have.
const OTHER: usize = 5;

const FONTS: [&[u8]; 6] = [
    include_bytes!("../assets/fonts/CrimsonText-Regular.ttf"),
    include_bytes!("../assets/fonts/CrimsonText-Italic.ttf"),
    include_bytes!("../assets/fonts/CrimsonText-Bold.ttf"),
    include_bytes!("../assets/fonts/CrimsonText-BoldItalic.ttf"),
    include_bytes!("../assets/fonts/MarcellusSC-Regular.ttf"),
    include_bytes!("../../dnd-mapview/assets/fonts/AdwaitaSans-Regular.ttf"),
];

const INK: Color = [0.13, 0.10, 0.08];
const RED: Color = [0.42, 0.09, 0.08];
const GOLD: Color = [0.72, 0.53, 0.22];
const PALE: Color = [0.93, 0.80, 0.52];
const COVER: Color = [0.31, 0.07, 0.06];
const SHADE: Color = [0.905, 0.850, 0.735];
const BOX: Color = [0.985, 0.955, 0.880];
const GREEN: Color = [0.855, 0.875, 0.790];
const GREEN_EDGE: Color = [0.30, 0.38, 0.28];

const SIZE: f32 = 10.5;
const LEAD: f32 = 12.2;

#[derive(Clone)]
struct Seg {
    font: usize,
    size: f32,
    color: Color,
    text: String,
    /// The page of the guide it leads to.
    to: Option<usize>,
}

enum Op {
    Text(f32, f32, Seg),
    Line([f32; 2], [f32; 2], Color, f32),
    Rect([f32; 4], Color),
    /// A line thick at the left, thin at the right.
    Taper(f32, f32, f32, Color),
    Frame([f32; 4], Color, f32),
    Img(usize, [f32; 4]),
    Dots(f32, f32, f32),
}

#[derive(Clone, Copy, PartialEq)]
enum Kindof {
    Read,
    Side,
    Stat,
}

#[derive(Default)]
struct Row {
    h: f32,
    ops: Vec<Op>,
    /// Stays with the row after it.
    keep: bool,
    /// Only room: gone at the top of a column.
    air: bool,
    /// The box it is in.
    boxed: Option<(usize, Kindof)>,
    /// A page of the guide starts here.
    starts: Option<usize>,
    /// Across both columns.
    span: bool,
    new_page: bool,
}

struct Book<'a> {
    pdf: Pdf,
    w: &'a World,
    folder: Option<PathBuf>,
    boxes: usize,
    /// White, to save ink; else on this picture of old paper.
    plain: bool,
    paper: usize,
    /// The guide's pages, by the names links have for them.
    names: Vec<(String, usize)>,
    /// Links drawn: on which page, where, and to which page of the guide.
    links: Vec<(usize, [f32; 4], usize)>,
    /// Pictures used: which, on which page of the guide, and their file.
    pics: Vec<(usize, String, PathBuf)>,
    /// The title of the page being laid out.
    now: String,
    /// What a page names that isn't there: the page, and the line.
    missing: Vec<(String, String)>,
}

fn seg(font: usize, size: f32, color: Color, text: impl Into<String>) -> Seg {
    Seg { font, size, color, text: text.into(), to: None }
}

/// Quotes that open and close, and money kept on one line.
fn curly(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut last = ' ';
    for c in text.chars() {
        let opens = last.is_whitespace() || matches!(last, '(' | '[' | '\u{2014}' | '\u{201c}');
        out.push(match c {
            '"' if opens => '\u{201c}',
            '"' => '\u{201d}',
            '\'' if opens => '\u{2018}',
            '\'' => '\u{2019}',
            c => c,
        });
        // stars around bold words aren't there to read
        if c != '*' {
            last = c;
        }
    }
    for unit in ["gp", "sp", "cp", "ep", "pp", "ft.", "XP"] {
        for d in '0'..='9' {
            out = out.replace(&format!("{d} {unit}"), &format!("{d}\u{a0}{unit}"));
        }
    }
    out
}

/// 18000 as 18,000.
fn commas(n: u32) -> String {
    let t = n.to_string();
    t.chars().enumerate().flat_map(|(i, c)| (i > 0 && (t.len() - i).is_multiple_of(3)).then_some(',').into_iter().chain([c])).collect()
}

fn air(h: f32) -> Row {
    Row { h, air: true, ..Default::default() }
}

impl Book<'_> {
    /// With other fonts for letters its own don't have. Letters no font has
    /// (emoji) are left out.
    fn lettered(&self, segs: &[Seg]) -> Vec<Seg> {
        let mut out: Vec<Seg> = Vec::new();
        for s in segs {
            if s.text.chars().all(|c| c.is_whitespace() || self.pdf.fonts[s.font].has(c)) {
                out.push(s.clone());
                continue;
            }
            let mut font = usize::MAX;
            for c in s.text.chars() {
                let Some(f) = [s.font, REG, OTHER].into_iter().find(|f| c.is_whitespace() || self.pdf.fonts[*f].has(c)) else { continue };
                if f != font {
                    out.push(Seg { font: f, text: String::new(), ..s.clone() });
                    font = f;
                }
                out.last_mut().unwrap().text.push(c);
            }
        }
        out
    }

    /// Lines of words, each piece with its place.
    fn wrap(&mut self, segs: &[Seg], width: impl Fn(usize) -> (f32, f32)) -> Vec<Vec<(f32, Seg)>> {
        let segs = &self.lettered(segs);
        let mut lines: Vec<Vec<(f32, Seg)>> = vec![Vec::new()];
        let mut x = 0.0; // where the line's words end
        let mut word: Vec<(f32, Seg)> = Vec::new();
        let mut space: Option<(f32, usize, f32)> = None; // before the word
        let end = |book: &mut Self, word: &mut Vec<(f32, Seg)>, space: &mut Option<(f32, usize, f32)>, x: &mut f32, lines: &mut Vec<Vec<(f32, Seg)>>| {
            if word.is_empty() {
                return;
            }
            let w: f32 = word.iter().map(|p| p.0).sum();
            let (left, room) = width(lines.len() - 1);
            let empty = lines.last().unwrap().is_empty();
            let gap = space.map_or(0.0, |s| s.0);
            if !empty && *x + gap + w > room {
                lines.push(Vec::new());
                *x = 0.0;
            } else if !empty {
                *x += gap;
            }
            let fresh = lines.last().unwrap().is_empty();
            let left = if fresh { width(lines.len() - 1).0 } else { left };
            for (i, (pw, s)) in std::mem::take(word).into_iter().enumerate() {
                let line = lines.last_mut().unwrap();
                match line.last_mut() {
                    Some((_, l)) if i == 0 && space.is_some_and(|sp| sp.1 == l.font && sp.2 == l.size) && l.font == s.font && l.size == s.size && l.color == s.color && l.to == s.to => {
                        l.text.push(' ');
                        l.text.push_str(&s.text);
                    }
                    _ => line.push((left + *x, s)),
                }
                *x += pw;
            }
            *space = None;
            let _ = book;
        };
        for s in segs {
            let mut piece = String::new();
            for c in s.text.chars().chain(['\0']) {
                if c == '\0' || c == ' ' || c == '\n' || c == '\t' {
                    if !piece.is_empty() {
                        let t = std::mem::take(&mut piece);
                        word.push((self.pdf.fonts[s.font].width(&t, s.size), Seg { text: t, ..s.clone() }));
                    }
                    if c == '\0' {
                        continue;
                    }
                    end(self, &mut word, &mut space, &mut x, &mut lines);
                    if c == '\n' {
                        lines.push(Vec::new());
                        x = 0.0;
                        space = None;
                    } else if space.is_none() {
                        space = Some((self.pdf.fonts[s.font].width(" ", s.size), s.font, s.size));
                    }
                } else {
                    // a web address or the like can't be longer than its line
                    if piece.chars().count() >= 32 {
                        let t = std::mem::take(&mut piece);
                        word.push((self.pdf.fonts[s.font].width(&t, s.size), Seg { text: t, ..s.clone() }));
                        end(self, &mut word, &mut space, &mut x, &mut lines);
                    }
                    piece.push(c);
                }
            }
        }
        end(self, &mut word, &mut space, &mut x, &mut lines);
        lines
    }

    /// Rows of text in a width.
    fn lines(&mut self, segs: &[Seg], left: f32, width: f32, lead: f32) -> Vec<Row> {
        let lines = self.wrap(segs, |_| (left, width));
        let n = lines.len();
        let mut rows: Vec<Row> = lines.into_iter().map(|l| Row { h: lead, ops: l.into_iter().map(|(x, s)| Op::Text(x, lead * 0.78, s)).collect(), ..Default::default() }).collect();
        // no line alone at the top or foot of a column
        if n > 2 {
            rows[0].keep = true;
            rows[n - 2].keep = true;
        } else if n == 2 {
            rows[0].keep = true;
        }
        rows
    }

    fn styled(&self, text: &str, size: f32, color: Color, base: usize) -> Vec<Seg> {
        guide::marks(&curly(text)).into_iter().flat_map(|(t, m)| {
            let font = match (m.bold || base == BOLD || base == BOTH, m.italic || base == ITAL || base == BOTH) {
                (true, true) => BOTH,
                (true, false) => BOLD,
                (false, true) => ITAL,
                _ => base,
            };
            let mut out = Vec::new();
            let mut at = 0;
            for l in wikilinks::wikilinks(&t) {
                out.push(seg(font, size, color, &t[at..l.range.start]));
                at = l.range.end;
                let name = l.target.strip_prefix("page:").unwrap_or(&l.target).trim();
                let to = self.names.iter().find(|n| n.0 == name.to_lowercase()).map(|n| n.1);
                let shown = if l.alias.is_empty() && l.target.starts_with("page:") { name.rsplit('/').next().unwrap_or(name) } else { l.shown() };
                out.push(Seg { to, ..seg(font, size, if to.is_some() { RED } else { color }, shown) });
            }
            out.push(seg(font, size, color, &t[at..]));
            out.into_iter().filter(|s| !s.text.is_empty()).collect::<Vec<_>>()
        }).collect()
    }

    /// Words in small capitals.
    fn caps(text: &str, size: f32, color: Color) -> Vec<Seg> {
        let mut out: Vec<Seg> = Vec::new();
        for c in curly(text).chars() {
            let small = c.is_lowercase();
            let s = if small { size * 0.8 } else { size };
            // a space goes with the letters before it
            let s = if c == ' ' { out.last().map_or(s, |l| l.size) } else { s };
            let up: String = c.to_uppercase().collect();
            match out.last_mut() {
                Some(l) if l.size == s => l.text.push_str(&up),
                _ => out.push(seg(TITLE, s, color, up)),
            }
        }
        out
    }

    fn heading(&mut self, level: u8, text: &str, width: f32) -> Vec<Row> {
        let text = wikilinks::plain(text);
        let (size, above) = match level { 0 => (18.0, 12.0), 1 => (15.0, 10.0), 2 => (13.0, 8.0), _ => (11.0, 6.0) };
        let segs = if level < 3 { Self::caps(&text, size, RED) } else { vec![seg(BOLD, size, RED, text)] };
        let mut rows = vec![air(above)];
        rows.extend(self.lines(&segs, 0.0, width, size * 1.12));
        if level <= 1 {
            rows.push(Row { h: 5.0, ops: vec![Op::Line([0.0, 1.0], [width, 1.0], GOLD, 0.9)], ..Default::default() });
        } else {
            rows.push(Row { h: 1.5, ..Default::default() });
        }
        rows.iter_mut().for_each(|r| r.keep = true);
        rows
    }

    /// Put rows in a box.
    fn boxed(&mut self, mut rows: Vec<Row>, kind: Kindof, pad: f32) -> Vec<Row> {
        self.boxes += 1;
        let id = self.boxes;
        while rows.first().is_some_and(|r| r.air) {
            rows.remove(0);
        }
        while rows.last().is_some_and(|r| r.air) {
            rows.pop();
        }
        for r in &mut rows {
            for op in &mut r.ops {
                match op {
                    Op::Text(x, ..) | Op::Taper(x, ..) | Op::Dots(x, ..) => *x += pad,
                    Op::Line(a, b, ..) => (a[0], b[0]) = (a[0] + pad, b[0] + pad),
                    Op::Rect(q, _) | Op::Frame(q, ..) | Op::Img(_, q) => q[0] += pad,
                }
            }
        }
        if let Some(l) = rows.last_mut() {
            l.keep = true;
        }
        rows.insert(0, Row { h: 7.0, keep: true, ..Default::default() });
        rows.push(Row { h: 7.0, ..Default::default() });
        rows.iter_mut().for_each(|r| r.boxed = Some((id, kind)));
        rows.insert(0, air(6.0));
        rows.push(air(7.0));
        rows
    }

    fn blocks(&mut self, blocks: &[Block], width: f32, mut drop_cap: bool) -> Vec<Row> {
        let mut out: Vec<Row> = Vec::new();
        let mut after_para = false;
        for b in blocks {
            let para = matches!(b, Block::Para(_));
            match b {
                Block::Heading(n, t) => out.extend(self.heading(*n, t, width)),
                Block::Para(t) if std::mem::take(&mut drop_cap) => out.extend(self.first_para(t, width)),
                Block::Para(t) => {
                    if after_para {
                        out.push(air(4.0));
                    }
                    out.extend(self.lines(&self.styled(t, SIZE, INK, REG), 0.0, width, LEAD));
                }
                Block::Item { number, text } => {
                    let sign = if number.is_empty() { "•".to_string() } else { format!("{number}.") };
                    let left = (self.pdf.fonts[BOLD].width(&sign, SIZE) + 6.5).max(14.0);
                    let mut rows = self.lines(&self.styled(text, SIZE, INK, REG), left, width - left, LEAD);
                    rows[0].ops.push(Op::Text(3.0, LEAD * 0.78, seg(BOLD, SIZE, RED, sign)));
                    out.push(air(2.0));
                    out.extend(rows);
                }
                Block::ReadAloud(inside) => {
                    let rows = self.blocks(inside, width - 24.0, false);
                    out.extend(self.boxed(rows, Kindof::Read, 12.0));
                }
                Block::Sidebar(inside) => {
                    let rows = self.blocks(inside, width - 22.0, false);
                    out.extend(self.boxed(rows, Kindof::Side, 11.0));
                }
                Block::Table(rows) => out.extend(self.table(rows, width)),
                Block::Thing(t) => {
                    out.push(air(5.0));
                    out.extend(self.thing(t, width));
                    out.push(air(5.0));
                }
                Block::PageBreak => out.push(Row { new_page: true, ..Default::default() }),
            }
            after_para = para;
        }
        out
    }

    /// The first words of a chapter, with a big letter.
    fn first_para(&mut self, text: &str, width: f32) -> Vec<Row> {
        let mut segs = self.styled(text, SIZE, INK, REG);
        let Some(first) = segs.first().and_then(|s| s.text.chars().next()).filter(|c| c.is_alphabetic()) else { return self.lines(&segs, 0.0, width, LEAD) };
        segs[0].text.remove(0);
        let big = 47.0;
        let in_by = self.pdf.fonts[TITLE].width(&first.to_uppercase().to_string(), big) + 5.0;
        let lines = self.wrap(&segs, |n| if n < 3 { (in_by, width - in_by) } else { (0.0, width) });
        let mut rows: Vec<Row> = lines.into_iter().map(|l| Row { h: LEAD, ops: l.into_iter().map(|(x, s)| Op::Text(x, LEAD * 0.78, s)).collect(), ..Default::default() }).collect();
        while rows.len() < 3 {
            rows.push(Row { h: LEAD, ..Default::default() });
        }
        rows[0].keep = true;
        rows[1].keep = true;
        rows[0].ops.insert(0, Op::Text(0.0, LEAD * 2.78, seg(TITLE, big, RED, first.to_uppercase().to_string())));
        rows
    }

    fn table(&mut self, rows: &[Vec<String>], width: f32) -> Vec<Row> {
        let n = rows.first().map_or(1, Vec::len).max(1);
        let most: Vec<f32> = (0..n).map(|c| rows.iter().filter_map(|r| r.get(c)).map(|t| wikilinks::plain(t).chars().count()).max().unwrap_or(0).clamp(5, 34) as f32).collect();
        let all: f32 = most.iter().sum();
        let (pad, room) = (5.0, width);
        let mut out = vec![air(6.0)];
        for (i, row) in rows.iter().enumerate() {
            let mut one = Row { h: 0.0, keep: i == 0 || i + 2 == rows.len(), ..Default::default() };
            let mut x = 0.0;
            for (c, share) in most.iter().enumerate() {
                let w = room * share / all;
                let segs = self.styled(row.get(c).map_or("", |t| t), SIZE - 0.4, if i == 0 { RED } else { INK }, if i == 0 { BOLD } else { REG });
                let mut y = 2.5;
                for l in self.wrap(&segs, |_| (x + pad, w - pad * 1.6)) {
                    one.ops.extend(l.into_iter().map(|(x, s)| Op::Text(x, y + 8.9, s)));
                    y += LEAD - 0.7;
                }
                one.h = one.h.max(y + 2.5);
                x += w;
            }
            if i % 2 == 1 {
                let shade = if self.plain { [0.93; 3] } else { SHADE };
                one.ops.insert(0, Op::Rect([0.0, 0.0, width, one.h], shade));
            }
            if i == 0 {
                one.ops.push(Op::Line([0.0, one.h], [width, one.h], RED, 0.8));
            }
            out.push(one);
        }
        out.push(Row { h: 1.0, ops: vec![Op::Line([0.0, 0.0], [width, 0.0], GOLD, 0.8)], ..Default::default() });
        out.push(air(7.0));
        out
    }

    fn named(&mut self, name: &str, sub: &str, width: f32) -> Vec<Row> {
        let mut r = self.lines(&Self::caps(name, 13.0, RED), 0.0, width, 14.5);
        if !sub.is_empty() {
            r.extend(self.lines(&[seg(ITAL, SIZE - 0.4, INK, sub)], 0.0, width, 11.5));
        }
        r.iter_mut().for_each(|r| r.keep = true);
        r
    }

    fn fact(&mut self, label: &str, text: &str, width: f32) -> Vec<Row> {
        self.lines(&[seg(BOLD, SIZE - 0.3, RED, format!("{label} ")), seg(REG, SIZE - 0.3, RED, text)], 0.0, width, 11.8)
    }

    fn long(&mut self, text: &str, width: f32) -> Vec<Row> {
        // descriptions are written like pages, but not all their marks mean the same
        let b: Vec<Block> = guide::blocks(text).into_iter().filter(|b| !matches!(b, Block::Thing(_) | Block::PageBreak)).map(|b| match b {
            // smaller than the page's own headings
            Block::Heading(_, t) => Block::Heading(3, t),
            b => b,
        }).collect();
        self.blocks(&b, width, false)
    }

    fn creature(&mut self, c: &Creature, width: f32) -> Vec<Row> {
        let w = width - 18.0;
        let taper = || Row { h: 7.0, ops: vec![Op::Taper(0.0, 2.5, w, RED)], ..Default::default() };
        let small = SIZE - 0.3;
        let kind: Vec<&str> = [c.size.as_str(), c.kind.as_str()].into_iter().filter(|s| !s.is_empty()).collect();
        let mut r = self.named(&c.name, &format!("{}{}", kind.join(" "), if c.alignment.is_empty() { String::new() } else { format!(", {}", c.alignment) }), w);
        r.push(taper());
        let note = |n: &str| if n.is_empty() { String::new() } else { format!(" ({n})") };
        r.extend(self.fact("Armor Class", &format!("{}{}", c.ac, note(&c.ac_note)), w));
        r.extend(self.fact("Hit Points", &format!("{}{}", c.hp, note(&c.hp_formula)), w));
        let mut speed: Vec<String> = c.speed.get("walk").map(|v| format!("{v} ft.")).into_iter().collect();
        speed.extend(c.speed.iter().filter(|(k, _)| *k != "walk").map(|(k, v)| format!("{k} {v} ft.")));
        r.extend(self.fact("Speed", &format!("{}{}", speed.join(", "), note(&c.speed_note)), w));
        r.push(taper());
        let (mut heads, mut nums) = (Row { h: 11.0, keep: true, ..Default::default() }, Row { h: 13.0, ..Default::default() });
        for (i, (k, v)) in c.abilities.iter().enumerate() {
            let mid = w / 6.0 * (i as f32 + 0.5);
            let (a, b) = (k.to_uppercase(), format!("{v} ({})", fmt_bonus(ability_mod(v) as i64)));
            let (wa, wb) = (self.pdf.fonts[BOLD].width(&a, small), self.pdf.fonts[REG].width(&b, small));
            heads.ops.push(Op::Text(mid - wa / 2.0, 9.0, seg(BOLD, small, RED, a)));
            nums.ops.push(Op::Text(mid - wb / 2.0, 9.0, seg(REG, small, RED, b)));
        }
        r.extend([heads, nums, taper()]);
        let cap = |k: &str| k.split(['_', ' ']).filter(|p| !p.is_empty()).map(|p| p.chars().take(1).flat_map(char::to_uppercase).chain(p.chars().skip(1)).collect::<String>()).collect::<Vec<_>>().join(" ");
        let list = |m: &std::collections::BTreeMap<String, i32>| m.iter().map(|(k, v)| format!("{} {}", cap(k), fmt_bonus(*v as i64))).collect::<Vec<_>>().join(", ");
        for (label, text) in [
            ("Saving Throws", ["str", "dex", "con", "int", "wis", "cha"].iter().filter_map(|k| Some(format!("{} {}", cap(k), fmt_bonus(*c.saves.get(*k)? as i64)))).collect::<Vec<_>>().join(", ")),
            ("Skills", list(&c.skills)),
            ("Damage Vulnerabilities", c.damage_vulnerabilities.join(", ")),
            ("Damage Resistances", c.damage_resistances.join(", ")),
            ("Damage Immunities", c.damage_immunities.join(", ")),
            ("Condition Immunities", c.condition_immunities.join(", ")),
            ("Senses", c.senses.join(", ")),
            ("Languages", c.languages.join(", ")),
            ("Challenge", format!("{} ({} XP)", c.cr, commas(c.xp))),
        ] {
            if !text.is_empty() {
                r.extend(self.fact(label, &text, w));
            }
        }
        r.push(taper());
        for (title, all) in [("", &c.traits), ("Actions", &c.actions), ("Bonus Actions", &c.bonus_actions), ("Reactions", &c.reactions), ("Legendary Actions", &c.legendary_actions)] {
            if all.is_empty() {
                continue;
            }
            if !title.is_empty() {
                let mut h = self.lines(&Self::caps(title, 12.0, RED), 0.0, w, 13.5);
                h.push(Row { h: 4.0, ops: vec![Op::Line([0.0, 0.5], [w, 0.5], RED, 0.6)], ..Default::default() });
                h.iter_mut().for_each(|r| r.keep = true);
                r.push(air(3.0));
                r.extend(h);
            }
            if title == "Legendary Actions" && !c.legendary_text.is_empty() {
                r.extend(self.lines(&self.styled(&c.legendary_text, small, INK, REG), 0.0, w, 11.8));
                r.push(air(3.0));
            }
            for f in all {
                let mut s = vec![seg(BOTH, small, INK, format!("{}. ", f.name.trim_end_matches('.')))];
                // as stat blocks set their attacks
                let mut text = f.description.clone();
                let kinds = ["Melee or Ranged Weapon Attack:", "Melee Weapon Attack:", "Ranged Weapon Attack:", "Melee Spell Attack:", "Ranged Spell Attack:"];
                for t in kinds.into_iter().find(|t| text.contains(t)).into_iter().chain(["Hit:"]) {
                    if !text.contains(&format!("*{t}")) {
                        text = text.replacen(t, &format!("*{t}*"), 1);
                    }
                }
                s.extend(self.styled(&text, small, INK, REG));
                r.extend(self.lines(&s, 0.0, w, 11.8));
                r.push(air(3.5));
            }
        }
        self.boxed(r, Kindof::Stat, 9.0)
    }

    /// A picture with its words; a map (`big`) as wide as the page.
    fn picture(&mut self, path: &std::path::Path, caption: &str, width: f32, big: bool) -> Option<Vec<Row>> {
        let (iw, ih) = image::ImageReader::open(path).ok()?.with_guessed_format().ok()?.into_dimensions().ok()?;
        let span = width == COL && (big || iw as f32 >= ih as f32 * 1.25 && iw >= 900);
        let width = if span { WIDE } else { width };
        let (w, h) = (iw.max(1) as f32, ih.max(1) as f32);
        // 200 dots to an inch, as wide as it is on the page
        let id = self.pdf.file(path, (iw, ih), (width / 72.0 * 200.0) as u32);
        self.pics.push((id, self.now.clone(), path.to_path_buf()));
        let (w, h) = { let k = (width / w).min(if big { 600.0 } else { 430.0 } / h); (w * k, h * k) };
        let x = (width - w) / 2.0;
        let mut r = vec![Row { h: h + 4.0, span, keep: !caption.is_empty(), ops: vec![Op::Img(id, [x, 0.0, w, h]), Op::Frame([x, 0.0, w, h], GOLD, 1.2)], ..Default::default() }];
        r.extend(self.caption(caption, width, span));
        Some(r)
    }

    fn caption(&mut self, caption: &str, width: f32, span: bool) -> Vec<Row> {
        if caption.trim().is_empty() {
            return Vec::new();
        }
        let mut c = self.lines(&self.styled(caption, SIZE - 0.4, INK, ITAL), 0.0, width, 11.8);
        for r in &mut c {
            r.span = span;
            let end = r.ops.iter().filter_map(|o| if let Op::Text(x, _, s) = o { Some(x + self.pdf.fonts[s.font].width(&s.text, s.size)) } else { None }).fold(0.0, f32::max);
            r.ops.iter_mut().for_each(|o| if let Op::Text(x, ..) = o { *x += (width - end) / 2.0 });
        }
        c
    }

    /// A map without a picture, drawn from its squares.
    fn map(&mut self, m: &MapState, caption: &str) -> Vec<Row> {
        let k = (WIDE / m.width as f32).min(400.0 / m.height as f32);
        let (w, h) = (m.width as f32 * k, m.height as f32 * k);
        let x0 = (WIDE - w) / 2.0;
        let mut ops = vec![Op::Rect([x0, 0.0, w, h], [0.44, 0.38, 0.32])];
        for y in 0..m.height as i32 {
            let mut x = 0;
            while x < m.width as i32 {
                let t = m.tile(x, y);
                let mut n = 1;
                while x + n < m.width as i32 && m.tile(x + n, y) == t {
                    n += 1;
                }
                let c = match t { '#' => None, ',' => Some([0.78, 0.83, 0.62]), '~' => Some([0.62, 0.76, 0.82]), '%' => Some([0.88, 0.52, 0.32]), ':' | '=' => Some([0.84, 0.74, 0.58]), _ => Some([0.96, 0.92, 0.82]) };
                if let Some(c) = c {
                    ops.push(Op::Rect([x0 + x as f32 * k, y as f32 * k, n as f32 * k, k], c));
                }
                x += n;
            }
        }
        let grid = [0.72, 0.65, 0.54];
        for y in 0..m.height as i32 {
            for x in 0..m.width as i32 {
                if m.solid(x, y) {
                    continue;
                }
                let (px, py) = (x0 + x as f32 * k, y as f32 * k);
                for (dx, dy, a, b) in [(-1, 0, [px, py], [px, py + k]), (1, 0, [px + k, py], [px + k, py + k]), (0, -1, [px, py], [px + k, py]), (0, 1, [px, py + k], [px + k, py + k])] {
                    if m.solid(x + dx, y + dy) {
                        ops.push(Op::Line(a, b, INK, 1.3));
                    } else if dx + dy > 0 {
                        ops.push(Op::Line(a, b, grid, 0.3));
                    }
                }
            }
        }
        for wall in &m.walls {
            let at = |x: f32, y: f32| [x0 + x * k, y * k];
            ops.push(Op::Line(at(wall.x1, wall.y1), at(wall.x2, wall.y2), if wall.is_door() { GOLD } else { INK }, if wall.is_door() { 3.0 } else { 1.6 }));
        }
        ops.push(Op::Frame([x0, 0.0, w, h], INK, 1.2));
        let mut r = vec![Row { h: h + 4.0, span: true, keep: true, ops, ..Default::default() }];
        r.extend(self.caption(caption, WIDE, true));
        r
    }

    /// The name of something that isn't in a box, unless its page has it.
    fn name_line(&mut self, name: &str, sub: &str, width: f32) -> Vec<Row> {
        if name.trim().to_lowercase() != self.now.trim().to_lowercase() {
            return self.named(name, sub, width);
        }
        let mut r = if sub.is_empty() { Vec::new() } else { self.lines(&[seg(ITAL, SIZE - 0.4, INK, sub)], 0.0, width, 12.5) };
        r.iter_mut().for_each(|r| r.keep = true);
        r
    }

    /// An entry of the setting or the campaign, with all the DM knows of it.
    #[allow(clippy::too_many_arguments)]
    fn entry(&mut self, name: &str, kind: &str, pic: Option<PathBuf>, about: &str, notes: &str, found: &str, block: &str, width: f32) -> Vec<Row> {
        let mut r = self.name_line(name, &type_label(kind), width);
        if let Some(p) = pic {
            r.push(air(3.0));
            r.extend(self.picture(&p, "", width, false).unwrap_or_default());
            r.push(air(4.0));
        }
        r.extend(self.long(about, width));
        if !notes.trim().is_empty() {
            let mut n = self.heading(3, "DM notes", width - 22.0);
            n.extend(self.long(notes, width - 22.0));
            r.extend(self.boxed(n, Kindof::Side, 11.0));
        }
        if !found.trim().is_empty() {
            r.extend(self.heading(3, "In this campaign", width));
            r.extend(self.long(found, width));
        }
        if let Some(c) = self.w.library.creatures.get(block) {
            r.push(air(5.0));
            r.extend(self.creature(c, width));
        }
        r
    }

    fn encounter(&mut self, name: &str, e: &Encounter, width: f32) -> Vec<Row> {
        let mut foes: Vec<(String, u32)> = Vec::new();
        for c in &e.combatants {
            let n = match &c.kind {
                CombatantKind::Pc { .. } => continue,
                CombatantKind::Creature { template } => self.w.library.creatures.get(template).map_or(&c.name, |b| &b.name),
                CombatantKind::Custom => &c.name,
            };
            match foes.iter_mut().find(|f| f.0 == *n) {
                Some(f) => f.1 += 1,
                None => foes.push((n.clone(), 1)),
            }
        }
        let foes: Vec<String> = foes.into_iter().map(|(n, c)| format!("{c} × {n}")).collect();
        let text = [foes.join(", "), e.notes.trim().to_string()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n\n");
        self.simple_box(name, "Encounter", &text, width)
    }

    fn simple_box(&mut self, name: &str, what: &str, text: &str, width: f32) -> Vec<Row> {
        let mut r = self.named(name, what, width - 22.0);
        r.extend(self.long(text, width - 22.0));
        self.boxed(r, Kindof::Side, 11.0)
    }

    fn thing(&mut self, t: &Thing, width: f32) -> Vec<Row> {
        let w = self.w;
        let lib = &w.library;
        let setting = w.setting.as_ref();
        let setting_pic = |image: &str| Some(w.settings_dir.as_ref()?.join(&setting?.id).join(image)).filter(|p| !image.is_empty() && p.is_file());
        let title = |n: &str| if t.caption.is_empty() { n.to_string() } else { t.caption.clone() };
        let done = match t.what {
            What::Content(Kind::Creature) => lib.creatures.get(&t.id).map(|c| self.creature(c, width)),
            What::Content(Kind::Spell) => lib.spells.get(&t.id).map(|s| {
                let kind = if s.level == 0 { format!("{} cantrip", s.school) } else { format!("{} {}", ordinal_level(s.level), s.school.to_lowercase()) };
                let mut r = self.name_line(&s.name, &kind, width);
                for (l, v) in [("Casting Time:", &s.casting_time), ("Range:", &s.range), ("Components:", &s.components), ("Duration:", &s.duration)] {
                    r.extend(self.lines(&[seg(BOLD, SIZE, INK, format!("{l} ")), seg(REG, SIZE, INK, v)], 0.0, width, LEAD));
                }
                r.push(air(3.0));
                r.extend(self.long(&s.description, width));
                if !s.higher_levels.is_empty() {
                    r.push(air(3.0));
                    let mut v = vec![seg(BOTH, SIZE, INK, "At Higher Levels. ")];
                    v.extend(self.styled(&s.higher_levels, SIZE, INK, REG));
                    r.extend(self.lines(&v, 0.0, width, LEAD));
                }
                r
            }),
            What::Content(kind) => w.thing_name(t).map(|name| {
                let mut r = self.name_line(&name, "", width);
                r.extend(self.long(&dnd_core::describe::describe(lib, kind, &t.id).unwrap_or_default(), width));
                r
            }),
            What::Setting => setting.filter(|s| s.id == t.id).map(|s| self.long(&s.description, width)),
            What::Entry => setting.and_then(|s| s.entity(&t.id)).map(|e| {
                let found = w.campaign.file_on(&e.id).map(|f| f.findings.clone()).unwrap_or_default();
                self.entry(&e.name, &e.kind, setting_pic(&e.image), &e.description, &e.dm_notes, &found, &e.statblock, width)
            }),
            What::File => w.campaign.file(&t.id).map(|f| self.entry(&f.name, &f.kind, None, &f.description, "", &f.findings, &f.statblock, width)),
            What::Encounter => w.future_named(&t.id).map(|e| self.encounter(&title(&e.name), e, width)),
            What::WorldMap => setting.and_then(|s| s.maps.iter().find(|m| m.id == t.id)).and_then(|m| self.picture(&setting_pic(&m.image)?, &title(&m.name), width, true)),
            What::BookMap => w.book_map(&t.id).map(|m| {
                let name = title(&m.map.name);
                m.image_path.as_ref().and_then(|p| self.picture(p, &name, width, true)).unwrap_or_else(|| self.map(&m.map, &name))
            }),
            What::Fight => {
                let v: Vec<String> = modules::counted(&t.id).into_iter().map(|(id, n)| format!("{n} × {}", lib.creatures.get(&id).map_or(id, |c| c.name.clone()))).collect();
                Some(self.simple_box(&title("A fight"), "Encounter", &v.join(", "), width))
            }
            What::Treasure => Some(self.simple_box(&title("Treasure"), "Treasure", &modules::treasure_words(&t.id, lib).join(", "), width)),
            What::Xp => Some(self.lines(&[seg(BOLD, SIZE, RED, format!("{} XP. ", t.id)), seg(REG, SIZE, INK, t.caption.clone())], 0.0, width, LEAD)),
            What::Picture => std::path::Path::new(&t.id).file_name().and_then(|n| Some(self.folder.as_ref()?.join(n))).and_then(|p| self.picture(&p, &t.caption, width, false)),
            What::Map => w.map_by_id(&t.id).map(|m| {
                let name = title(&m.name);
                w.map_picture(m).and_then(|p| self.picture(&p, &name, width, true)).unwrap_or_else(|| self.map(m, &name))
            }),
        };
        done.unwrap_or_else(|| {
            self.missing.push((self.now.clone(), t.written()));
            Vec::new()
        })
    }

    // ---- pages

    fn sheet(&mut self) -> usize {
        self.pdf.pages.push(Default::default());
        let p = self.pdf.pages.len() - 1;
        if !self.plain {
            self.pdf.picture(p, self.paper, [0.0, 0.0, PW, PH]);
        }
        p
    }

    fn diamond(&mut self, p: usize, x: f32, y: f32, r: f32, c: Color) {
        self.pdf.shape(p, [x - r, y], &[&[[x, y - r]], &[[x + r, y]], &[[x, y + r]]], c);
    }

    /// A line that thins out both ways from a diamond.
    fn rule(&mut self, p: usize, mid: f32, y: f32, half: f32, c: Color) {
        for d in [-1.0, 1.0] {
            self.pdf.shape(p, [mid + d * 9.0, y - 1.1], &[&[[mid + d * half, y]], &[[mid + d * 9.0, y + 1.1]]], c);
        }
        self.diamond(p, mid, y, 4.0, c);
        for d in [-1.0, 1.0] {
            self.diamond(p, mid + d * 9.0, y, 1.8, c);
        }
    }

    fn footer(&mut self, p: usize, n: usize, chapter: &str) {
        let y = 752.0;
        let mid = PW / 2.0;
        for d in [-1.0f32, 1.0] {
            self.pdf.shape(p, [mid + d * 20.0, y - 1.0], &[&[[mid + d * (PW / 2.0 - SIDE), y]], &[[mid + d * 20.0, y + 1.0]]], GOLD);
            self.diamond(p, mid + d * 17.0, y, 2.2, GOLD);
        }
        let t = n.to_string();
        let w = self.pdf.fonts[TITLE].width(&t, 11.0);
        self.pdf.text(p, TITLE, 11.0, RED, mid - w / 2.0, y + 3.8, &t);
        let segs = Self::caps(chapter, 8.0, RED);
        let w: f32 = segs.iter().map(|s| self.pdf.fonts[s.font].width(&s.text, s.size)).sum();
        self.run(p, &segs, if n.is_multiple_of(2) { SIDE } else { PW - SIDE - w }, y + 13.0);
    }

    fn run(&mut self, p: usize, segs: &[Seg], mut x: f32, y: f32) {
        for s in &self.lettered(segs) {
            self.pdf.text(p, s.font, s.size, s.color, x, y, &s.text);
            x += self.pdf.fonts[s.font].width(&s.text, s.size);
        }
    }

    fn centered(&mut self, p: usize, segs: &[Seg], y: f32) {
        let segs = &self.lettered(segs);
        let w: f32 = segs.iter().map(|s| self.pdf.fonts[s.font].width(&s.text, s.size)).sum();
        self.run(p, segs, (PW - w) / 2.0, y);
    }

    /// The box a row is in: its first row, the one after its last, and its height.
    fn box_of(rows: &[Row], i: usize) -> Option<(usize, usize, f32)> {
        let id = rows.get(i)?.boxed?.0;
        let same = |r: &Row| r.boxed.is_some_and(|b| b.0 == id);
        let s = i - rows[..i].iter().rev().take_while(|r| same(r)).count();
        let e = i + rows[i..].iter().take_while(|r| same(r)).count();
        Some((s, e, rows[s..e].iter().map(|r| r.h).sum()))
    }

    /// The rows from `from` that fit in a height.
    fn fit(rows: &[Row], from: usize, height: f32) -> usize {
        let mut i = from;
        while i < rows.len() && rows[i].air {
            i += 1;
        }
        let first = i;
        let mut h = 0.0;
        while i < rows.len() && h + if rows[i].air { 0.0 } else { rows[i].h } <= height {
            h += rows[i].h;
            i += 1;
        }
        if i < rows.len() {
            // a box stays whole when a column can hold it, and a longer one
            // isn't begun at the foot of a column
            if let Some((s, _, tall)) = Self::box_of(rows, i).filter(|b| b.0 < i) {
                let whole = tall <= BOTTOM - TOP;
                let begun: f32 = rows[s..i].iter().map(|r| r.h).sum();
                if s > first && (whole || begun < 220.0) {
                    i = s;
                } else if s <= first && whole && height < BOTTOM - TOP - 1.0 {
                    return from;
                }
            }
            let full = i;
            // the space between a heading and what it is for counts for nothing
            loop {
                let k = i - rows[first..i].iter().rev().take_while(|r| r.air).count();
                if k <= first || !rows[k - 1].keep {
                    break;
                }
                i = k - 1;
            }
            if i <= first {
                // a whole column may hold it
                if height < BOTTOM - TOP - 1.0 {
                    return from;
                }
                i = full.max(first + 1);
            }
        }
        i
    }

    fn draw(&mut self, p: usize, rows: &[Row], x: f32, y0: f32, width: f32, places: &mut HashMap<usize, (usize, f32)>) -> f32 {
        let skip = rows.iter().take_while(|r| r.air).count();
        // starts are kept on air rows too
        for r in &rows[..skip] {
            if let Some(s) = r.starts {
                places.insert(s, (p, y0));
            }
        }
        let rows = &rows[skip..];
        // a box that goes on from another column has room at its top
        let y0 = if rows.first().is_some_and(|r| r.boxed.is_some() && !r.ops.is_empty()) { y0 + 6.0 } else { y0 };
        let mut y = y0;
        let mut i = 0;
        while i < rows.len() {
            if let Some((id, kind)) = rows[i].boxed {
                if i == 0 || rows[i - 1].boxed != rows[i].boxed {
                    let mine: Vec<&Row> = rows[i..].iter().take_while(|r| r.boxed.is_some_and(|b| b.0 == id)).collect();
                    let h: f32 = mine.iter().map(|r| r.h).sum();
                    // some room where it goes on from, or to, another column
                    let room = |r: &Row| if r.ops.is_empty() { 0.0 } else { 6.0 };
                    let (a, z) = (room(mine[0]), room(mine[mine.len() - 1]));
                    self.panel(p, kind, [x, y - a, width, h + a + z]);
                }
            }
            y += rows[i].h;
            i += 1;
        }
        let mut y = y0;
        for r in rows {
            if let Some(s) = r.starts {
                places.insert(s, (p, y));
            }
            for op in &r.ops {
                match op {
                    Op::Text(dx, dy, s) => {
                        self.pdf.text(p, s.font, s.size, s.color, x + dx, y + dy, &s.text);
                        if let Some(to) = s.to {
                            let w = self.pdf.fonts[s.font].width(&s.text, s.size);
                            self.links.push((p, [x + dx, y + dy - s.size * 0.8, w, s.size * 1.1], to));
                        }
                    }
                    Op::Line(a, b, c, t) => self.pdf.line(p, [x + a[0], y + a[1]], [x + b[0], y + b[1]], *c, *t),
                    Op::Rect(q, c) => self.pdf.rect(p, [x + q[0], y + q[1], q[2], q[3]], *c),
                    Op::Frame(q, c, t) => self.pdf.frame(p, [x + q[0], y + q[1], q[2], q[3]], *c, *t),
                    Op::Img(id, q) => self.pdf.picture(p, *id, [x + q[0], y + q[1], q[2], q[3]]),
                    Op::Taper(dx, dy, w, c) => self.pdf.shape(p, [x + dx, y + dy], &[&[[x + dx + w, y + dy + 1.0]], &[[x + dx, y + dy + 2.0]]], *c),
                    Op::Dots(a, b, dy) => {
                        let mut d = *a;
                        while d < *b {
                            self.pdf.text(p, REG, 8.0, GOLD, x + d, y + dy, ".");
                            d += 4.0;
                        }
                    }
                }
            }
            y += r.h;
        }
        y
    }

    fn panel(&mut self, p: usize, kind: Kindof, [x, y, w, h]: [f32; 4]) {
        let white = self.plain;
        let fill = |c: Color| if white { [1.0; 3] } else { c };
        if !white && kind != Kindof::Read {
            self.pdf.rect(p, [x + 1.5, y + 2.0, w, h], [0.80, 0.73, 0.60]);
        }
        match kind {
            Kindof::Read => {
                self.pdf.rect(p, [x, y, w, h], fill(GREEN));
                for dx in [0.0, w] {
                    self.pdf.line(p, [x + dx, y], [x + dx, y + h], GREEN_EDGE, 1.0);
                    for dy in [0.0, h] {
                        self.diamond(p, x + dx, y + dy, 2.8, GREEN_EDGE);
                    }
                }
            }
            Kindof::Side => {
                self.pdf.rect(p, [x, y, w, h], fill(SHADE));
                self.pdf.line(p, [x, y], [x + w, y], RED, 1.6);
                self.pdf.line(p, [x, y + h], [x + w, y + h], RED, 1.6);
            }
            Kindof::Stat => {
                self.pdf.rect(p, [x, y, w, h], fill(BOX));
                if white {
                    self.pdf.frame(p, [x, y, w, h], GOLD, 0.5);
                }
                for dy in [0.0, h] {
                    self.pdf.rect(p, [x - 2.0, y + dy - 1.8, w + 4.0, 3.6], GOLD);
                    self.pdf.frame(p, [x - 2.0, y + dy - 1.8, w + 4.0, 3.6], INK, 0.4);
                }
            }
        }
    }

    /// A heading over a picture as wide as the page is as wide too.
    fn widen(rows: &mut [Row]) {
        for i in (1..rows.len()).rev() {
            if !rows[i].span || rows[i - 1].span {
                continue;
            }
            let mut at = i;
            while at > 0 && !rows[at - 1].span && rows[at - 1].boxed.is_none() && (rows[at - 1].keep || rows[at - 1].air) {
                at -= 1;
            }
            for r in &mut rows[at..i] {
                r.span = true;
                r.keep = true;
                for op in &mut r.ops {
                    if let Op::Line(a, b, ..) = op {
                        if a[0] == 0.0 && (b[0] - COL).abs() < 0.1 {
                            b[0] = WIDE;
                        }
                    }
                }
            }
        }
    }

    /// Make the pictures in rows smaller, about their middle.
    fn shrink(rows: &mut [Row], k: f32) {
        for r in rows {
            if !r.ops.iter().any(|o| matches!(o, Op::Img(..))) {
                continue;
            }
            r.h = (r.h - 4.0) * k + 4.0;
            for op in &mut r.ops {
                if let Op::Img(_, q) | Op::Frame(q, ..) = op {
                    *q = [q[0] + q[2] * (1.0 - k) / 2.0, q[1] * k, q[2] * k, q[3] * k];
                }
            }
        }
    }

    /// Lay rows over pages in two columns, from a height on a page.
    fn flow(&mut self, rows: &mut [Row], mut p: usize, mut y: f32, chapter: &str, places: &mut HashMap<usize, (usize, f32)>) {
        let mut at = 0;
        let page = |b: &mut Self| {
            let p = b.sheet();
            b.footer(p, p + 1, chapter);
            p
        };
        while at < rows.len() {
            if rows[at].new_page {
                at += 1;
                if at < rows.len() && y > TOP + 1.0 {
                    (p, y) = (page(self), TOP);
                }
                continue;
            }
            if rows[at].span {
                // one picture with its heading and its words
                let mut end = at + 1;
                while end < rows.len() && rows[end].span && rows[end - 1].keep {
                    end += 1;
                }
                let h: f32 = rows[at..end].iter().map(|r| r.h).sum();
                if y > TOP {
                    y += 8.0;
                }
                let pic: f32 = rows[at..end].iter().filter(|r| r.ops.iter().any(|o| matches!(o, Op::Img(..)))).map(|r| r.h - 4.0).sum();
                let over = y + h - BOTTOM;
                // a little smaller, rather than leave half a page empty
                if over > 0.0 && pic > 0.0 && (pic - over) / pic >= 0.62 {
                    Self::shrink(&mut rows[at..end], (pic - over) / pic - 0.002);
                } else if over > 0.0 && y > TOP {
                    (p, y) = (page(self), TOP);
                    let h: f32 = rows[at..end].iter().map(|r| r.h).sum();
                    if y + h > BOTTOM && pic > 0.0 {
                        Self::shrink(&mut rows[at..end], ((pic - (y + h - BOTTOM)) / pic).max(0.2));
                    }
                }
                y = self.draw(p, &rows[at..end], SIDE, y, WIDE, places) + 8.0;
                at = end;
                continue;
            }
            let end = at + rows[at..].iter().take_while(|r| !r.span && !r.new_page).count();
            let part = &rows[at..end];
            if BOTTOM - y < 70.0 {
                (p, y) = (page(self), TOP);
            }
            let mut from = 0;
            loop {
                let room = BOTTOM - y;
                let a = Self::fit(part, from, room);
                let b = Self::fit(part, a, room);
                let last = b >= part.len();
                // the last of it ends level
                let (a, b) = if last {
                    let mut h = part[from..].iter().map(|r| r.h).sum::<f32>() / 2.0;
                    loop {
                        let a = Self::fit(part, from, h.min(room));
                        // no heading alone at the foot of the first
                        let split = a > 0 && a < part.len() && part[a - 1].keep;
                        if h >= room || a > from && Self::fit(part, a, h) >= part.len() && !split {
                            break (a, part.len());
                        }
                        h += 3.0;
                    }
                } else {
                    (a, b)
                };
                let y1 = self.draw(p, &part[from..a], SIDE, y, COL, places);
                let y2 = self.draw(p, &part[a..b], SIDE + COL + GAP, y, COL, places);
                from = b;
                if from >= part.len() {
                    y = y1.max(y2);
                    break;
                }
                (p, y) = (page(self), TOP);
            }
            at = end;
        }
    }

    fn cover(&mut self, g: &Guide) {
        self.pdf.pages.push(Default::default());
        let p = self.pdf.pages.len() - 1;
        let pale = if self.plain { RED } else { PALE };
        if !self.plain {
            self.pdf.rect(p, [0.0, 0.0, PW, PH], [0.23, 0.05, 0.05]);
            self.pdf.rect(p, [26.0, 26.0, PW - 52.0, PH - 52.0], COVER);
        }
        for (i, t) in [(26.0, 2.2), (32.0, 0.7)] {
            self.pdf.frame(p, [i, i, PW - 2.0 * i, PH - 2.0 * i], GOLD, t);
        }
        for (cx, sx) in [(32.0, 1.0), (PW - 32.0, -1.0)] {
            for (cy, sy) in [(32.0, 1.0), (PH - 32.0, -1.0)] {
                let q = |x: f32, y: f32| [cx + sx * x, cy + sy * y];
                for flip in [false, true] {
                    let q = |x: f32, y: f32| if flip { q(y, x) } else { q(x, y) };
                    self.pdf.shape(p, q(6.0, 6.0), &[&[q(30.0, 2.0), q(62.0, 10.0), q(74.0, 34.0)], &[q(60.0, 20.0), q(36.0, 14.0), q(6.0, 6.0)]], GOLD);
                    self.pdf.shape(p, q(30.0, 9.0), &[&[q(44.0, 20.0), q(44.0, 34.0), q(34.0, 38.0)], &[q(38.0, 30.0), q(38.0, 20.0), q(30.0, 9.0)]], GOLD);
                }
                let c = q(16.0, 16.0);
                self.diamond(p, c[0], c[1], 5.0, pale);
            }
        }
        // the title, as big as fits
        let title = title_of(self.w);
        let mut size = 50.0;
        let lines = loop {
            let l = self.wrap(&Self::caps(title, size, pale), |_| (0.0, 440.0));
            if l.len() <= 3 && l.iter().all(|l| l.last().is_none_or(|(x, s)| x + self.pdf.fonts[s.font].width(&s.text, s.size) <= 445.0)) || size < 22.0 {
                break l;
            }
            size -= 2.0;
        };
        // even lines, not one word alone on the last
        let mut even = 440.0;
        let mut lines = lines;
        while even > 120.0 {
            even -= 8.0;
            let l = self.wrap(&Self::caps(title, size, pale), |_| (0.0, even));
            if l.len() > lines.len() || l.iter().any(|l| l.last().is_some_and(|(x, s)| x + self.pdf.fonts[s.font].width(&s.text, s.size) > even)) {
                break;
            }
            lines = l;
        }
        let mut y = 150.0;
        for l in lines {
            let w = l.last().map_or(0.0, |(x, s)| x + self.pdf.fonts[s.font].width(&s.text, s.size));
            for (x, s) in l {
                if !self.plain {
                    self.pdf.text(p, s.font, s.size, [0.12, 0.02, 0.02], (PW - w) / 2.0 + x + 1.5, y + 2.0, &s.text);
                }
                self.pdf.text(p, s.font, s.size, s.color, (PW - w) / 2.0 + x, y, &s.text);
            }
            y += size * 1.1;
        }
        self.rule(p, PW / 2.0, y - size * 0.6, 190.0, GOLD);
        if !g.subtitle.is_empty() {
            self.centered(p, &[seg(ITAL, 15.0, pale, curly(&g.subtitle))], y - size * 0.6 + 26.0);
        }
        let art = self.folder.as_ref().filter(|_| !g.cover.is_empty()).and_then(|f| image::open(f.join(&g.cover)).ok());
        if art.is_none() && !g.cover.is_empty() {
            self.missing.push(("Cover".into(), g.cover.clone()));
        }
        let mid = [PW / 2.0, 470.0];
        match art {
            Some(img) => {
                let (id, w, h) = self.pdf.image(&img, 1800, 88);
                let k = (440.0 / w).min(330.0 / h);
                let r = [mid[0] - w * k / 2.0, mid[1] - h * k / 2.0, w * k, h * k];
                self.pdf.picture(p, id, r);
                self.pdf.frame(p, r, GOLD, 2.0);
                self.pdf.frame(p, [r[0] - 5.0, r[1] - 5.0, r[2] + 10.0, r[3] + 10.0], GOLD, 0.7);
            }
            None => self.star(p, mid, 125.0),
        }
        if !g.author.is_empty() {
            self.centered(p, &Self::caps(&g.author, 14.0, pale), 706.0);
        }
    }

    /// A compass star, our own.
    fn star(&mut self, p: usize, [x, y]: [f32; 2], r: f32) {
        let at = |a: f32, r: f32| [x + r * a.to_radians().sin(), y - r * a.to_radians().cos()];
        let ring = |b: &mut Self, r: f32, c: Color| {
            let k = r * 0.5523;
            b.pdf.shape(p, [x, y - r], &[&[[x + k, y - r], [x + r, y - k], [x + r, y]], &[[x + r, y + k], [x + k, y + r], [x, y + r]], &[[x - k, y + r], [x - r, y + k], [x - r, y]], &[[x - r, y - k], [x - k, y - r], [x, y - r]]], c);
        };
        let deep = if self.plain { [1.0; 3] } else { COVER };
        ring(self, r * 0.80, GOLD);
        ring(self, r * 0.775, deep);
        ring(self, r * 0.72, GOLD);
        ring(self, r * 0.712, deep);
        for i in 0..16 {
            let q = at(i as f32 * 22.5, r * 0.745);
            self.diamond(p, q[0], q[1], if i % 2 == 0 { 0.0 } else { 2.4 }, PALE);
        }
        for (turn, len, wide) in [(45.0, 0.66, 0.17), (0.0, 1.0, 0.20)] {
            for i in 0..4 {
                let a = turn + i as f32 * 90.0;
                self.pdf.shape(p, [x, y], &[&[at(a - 45.0, r * wide)], &[at(a, r * len)]], PALE);
                self.pdf.shape(p, [x, y], &[&[at(a + 45.0, r * wide)], &[at(a, r * len)]], [0.55, 0.37, 0.13]);
            }
        }
        ring(self, r * 0.075, PALE);
        ring(self, r * 0.045, deep);
    }
}

/// Old paper: blotches, fibers, and darker edges.
fn paper() -> image::DynamicImage {
    let (w, h) = (612u32, 792u32);
    let hash = |x: i32, y: i32, s: u32| {
        let mut n = (x as u32).wrapping_mul(374761393) ^ (y as u32).wrapping_mul(668265263) ^ s.wrapping_mul(2246822519);
        n = (n ^ (n >> 13)).wrapping_mul(1274126177);
        ((n ^ (n >> 16)) & 0xffff) as f32 / 65535.0
    };
    let noise = |x: f32, y: f32, s: u32| {
        let (ix, iy) = (x.floor(), y.floor());
        let e = |t: f32| t * t * (3.0 - 2.0 * t);
        let (fx, fy) = (e(x - ix), e(y - iy));
        let c = |a: i32, b: i32| hash(ix as i32 + a, iy as i32 + b, s);
        (c(0, 0) * (1.0 - fx) + c(1, 0) * fx) * (1.0 - fy) + (c(0, 1) * (1.0 - fx) + c(1, 1) * fx) * fy
    };
    image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(w, h, |x, y| {
        let (fx, fy) = (x as f32, y as f32);
        let n = noise(fx / 170.0, fy / 170.0, 1) * 0.5 + noise(fx / 60.0, fy / 60.0, 2) * 0.3 + noise(fx / 18.0, fy / 18.0, 3) * 0.2 - 0.5;
        let edge = (fx.min(w as f32 - fx).min(fy.min(h as f32 - fy)) + 12.0 * noise(fx / 70.0, fy / 70.0, 4)).max(0.0);
        let dark = (-edge / 22.0).exp() * 0.15;
        let grain = (hash(x as i32, y as i32, 5) - 0.5) * 0.012;
        let v = 1.0 + n * 0.085 + grain - dark;
        let px = |c: f32, warm: f32| (c * v - warm * dark * 60.0).clamp(0.0, 255.0) as u8;
        image::Rgb([px(243.0, 0.0), px(233.0, 0.35), px(210.0, 0.9)])
    }))
}

/// A guide made into a PDF.
pub struct Made {
    pub pdf: Vec<u8>,
    pub pages: usize,
    /// What its pages name that isn't there: the page, and the line.
    pub missing: Vec<(String, String)>,
}

/// The campaign's guide as a PDF, `plain` on white paper.
pub fn make(w: &World, plain: bool) -> Result<Made, String> {
    let mut b = lay_out(w, plain)?;
    for id in b.pdf.load() {
        b.missing.extend(b.pics.iter().filter(|p| p.0 == id).map(|p| (p.1.clone(), p.2.display().to_string())));
    }
    Ok(Made { pdf: b.pdf.finish(title_of(w)), pages: b.pdf.pages.len(), missing: b.missing })
}

/// The guide's title, or the campaign's.
fn title_of(w: &World) -> &str {
    [w.campaign.guide.title.trim(), w.campaign.name.trim()].into_iter().find(|t| !t.is_empty()).unwrap_or("Campaign Guide")
}

fn lay_out(w: &World, plain: bool) -> Result<Book<'_>, String> {
    let g = &w.campaign.guide;
    let fonts = FONTS.iter().map(|f| Font::new(f)).collect::<Result<Vec<_>, _>>()?;
    let mut names = Vec::new();
    for (i, p) in g.pages.iter().enumerate() {
        let name = |t: &str| curly(t.trim()).to_lowercase();
        names.push((name(&p.title), i));
        if let Some(up) = g.parent(i) {
            names.push((format!("{}/{}", name(&g.pages[up].title), name(&p.title)), i));
        }
    }
    let mut b = Book { pdf: Pdf::new(PW, PH, fonts), w, folder: w.module_pictures(modules::OWN), boxes: 0, plain, paper: 0, names, links: Vec::new(), pics: Vec::new(), now: String::new(), missing: Vec::new() };
    if !plain {
        b.pdf.back = [244.0, 235.0, 214.0];
        b.paper = b.pdf.image(&paper(), 2000, 80).0;
    }
    b.cover(g);
    // the contents are drawn last, when the pages are known, but their number of pages is known now
    let titled: Vec<usize> = (0..g.pages.len()).filter(|i| !g.pages[*i].title.trim().is_empty()).collect();
    let mut toc: Vec<Row> = Vec::new();
    for &i in &titled {
        let pg = &g.pages[i];
        let left = pg.depth as f32 * 11.0;
        let segs = if pg.depth == 0 { Book::caps(&pg.title, 12.0, RED) } else { vec![seg(if pg.depth == 1 { REG } else { ITAL }, SIZE, INK, curly(&pg.title))] };
        let lead = if pg.depth == 0 { 16.0 } else { 12.6 };
        if pg.depth == 0 {
            toc.push(air(7.0));
        }
        let mut rows = b.lines(&segs, left, COL - left - 30.0, lead);
        let l = rows.last_mut().unwrap();
        let end = l.ops.iter().filter_map(|o| if let Op::Text(x, _, s) = o { Some(x + b.pdf.fonts[s.font].width(&s.text, s.size)) } else { None }).fold(0.0, f32::max);
        l.ops.push(Op::Dots(((end + 5.0) / 4.0).ceil() * 4.0, COL - 22.0, lead * 0.78));
        l.starts = Some(i);
        if pg.depth == 0 {
            rows.iter_mut().for_each(|r| r.keep = true);
        }
        toc.extend(rows);
    }
    let toc_top = 118.0;
    let mut toc_pages = Vec::new();
    let (mut at, mut y) = (0, toc_top);
    while at < toc.len() {
        let a = Book::fit(&toc, at, BOTTOM - y);
        let c = Book::fit(&toc, a, BOTTOM - y);
        let p = b.sheet();
        b.footer(p, p + 1, "Contents");
        toc_pages.push((p, at, a, c, y));
        (at, y) = (c, TOP);
    }
    let mut places: HashMap<usize, (usize, f32)> = HashMap::new();
    // chapters
    let mut i = 0;
    while i < g.pages.len() {
        let family = g.family(i);
        let title = g.pages[i].title.trim();
        b.now = title.to_string();
        let p = b.sheet();
        b.footer(p, p + 1, title);
        places.insert(i, (p, 0.0));
        let mut size = 34.0;
        while size > 18.0 && Book::caps(title, size, RED).iter().map(|s| b.pdf.fonts[s.font].width(&s.text, s.size)).sum::<f32>() > WIDE {
            size -= 1.0;
        }
        let top = 92.0;
        b.centered(p, &Book::caps(title, size, RED), top);
        b.rule(p, PW / 2.0, top + 17.0, WIDE / 2.0, GOLD);
        let mut rows = b.blocks(&guide::blocks(&g.pages[i].text), COL, true);
        for (j, pg) in g.pages.iter().enumerate().take(family.end).skip(family.start + 1) {
            b.now = pg.title.clone();
            let mut h = b.heading(pg.depth.saturating_sub(1), &pg.title, COL);
            if let Some(r) = h.first_mut() {
                r.starts = Some(j);
            }
            rows.extend(h);
            rows.extend(b.blocks(&guide::blocks(&pg.text), COL, false));
        }
        Book::widen(&mut rows);
        b.flow(&mut rows, p, top + 38.0, title, &mut places);
        i = family.end.max(i + 1);
    }
    // the contents, now that the pages are known
    let mut none = HashMap::new();
    for (n, (p, from, a, c, y)) in toc_pages.into_iter().enumerate() {
        if n == 0 {
            b.centered(p, &Book::caps("Contents", 30.0, RED), 84.0);
            b.rule(p, PW / 2.0, 98.0, WIDE / 2.0, GOLD);
        }
        for (x, part) in [(SIDE, from..a), (SIDE + COL + GAP, a..c)] {
            let part = &toc[part];
            b.draw(p, part, x, y, COL, &mut none);
            let mut ry = y;
            for r in part.iter().skip_while(|r| r.air) {
                if let Some((s, (to, ty))) = r.starts.and_then(|s| Some((s, *places.get(&s)?))) {
                    let t = (to + 1).to_string();
                    let w = b.pdf.fonts[BOLD].width(&t, SIZE);
                    b.pdf.text(p, BOLD, SIZE, if g.pages[s].depth == 0 { RED } else { INK }, x + COL - w, ry + r.h * 0.78, &t);
                    b.pdf.link(p, [x, ry, COL, r.h], to, ty);
                }
                ry += r.h;
            }
        }
    }
    for (p, at, to) in std::mem::take(&mut b.links) {
        if let Some((page, y)) = places.get(&to) {
            b.pdf.link(p, at, *page, *y);
        }
    }
    for &i in &titled {
        if let Some((page, y)) = places.get(&i) {
            b.pdf.bookmarks.push(Bookmark { title: g.pages[i].title.clone(), depth: g.pages[i].depth, page: *page, y: *y });
        }
    }
    Ok(b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use dnd_core::guide::Page;

    fn world(text: &str) -> World {
        let mut w = World::new(Vec::new());
        w.library = Default::default();
        let mut c = Creature { id: "mud_imp".into(), name: "Mud Imp".into(), size: "Small".into(), kind: "fiend".into(), hp: 9, xp: 1800, ..Default::default() };
        c.actions.push(dnd_core::model::Feature { name: "Slap".into(), description: "Melee or Ranged Weapon Attack: +3 to hit. Hit: 4 damage.".into(), ..Default::default() });
        w.library.creatures.insert(c.id.clone(), c);
        let page = |id: &str, title: &str, depth: u8, text: &str| Page { id: id.into(), title: title.into(), depth, text: text.into() };
        w.campaign.guide.pages = vec![page("a", "The Mill", 0, "\"Hello,\" says Moss. See [[page:Down Below]] and [[nowhere]]."), page("b", "Down Below", 1, text), page("c", "The End", 0, "")];
        w
    }

    fn boxes(rows: &[Row]) -> usize {
        rows.iter().filter_map(|r| r.boxed.map(|b| b.0)).collect::<std::collections::HashSet<_>>().len()
    }

    #[test]
    fn the_file_holds_together() {
        let w = world("> Read this.\n\n{{creature:mud_imp}}\n{{creature:nobody}}\n{{fight:mud_imp x2|Ambush}}\n===\n| a | b |\n|---|---|\n| 1 | two |\n");
        for plain in [false, true] {
            let m = make(&w, plain).unwrap();
            assert_eq!(m.missing, [("Down Below".to_string(), "{{creature:nobody}}".to_string())]);
            assert_eq!(m.pages, 5, "cover, contents, two for the first chapter, one for the last");
            // every object is where the list at the end says
            let text: String = m.pdf.iter().map(|b| if b.is_ascii() { *b as char } else { '?' }).collect();
            let from: usize = text.rsplit("startxref\n").next().unwrap().lines().next().unwrap().parse().unwrap();
            let list: Vec<&str> = text[from..].lines().skip(3).take_while(|l| l.ends_with("n ")).collect();
            assert!(list.len() > 30);
            for (i, l) in list.iter().enumerate() {
                let at: usize = l[..10].parse().unwrap();
                assert!(text[at..].starts_with(&format!("{} 0 obj", i + 1)), "object {}", i + 1);
            }
            assert_eq!(text.matches("/Type/Page/").count(), 5);
            // three in the contents, one in the text; and three bookmarks
            assert_eq!(text.matches("/Subtype/Link").count(), 4);
            assert_eq!(text.matches("/Title<").count(), 1 + 3);
            // white paper has no picture
            assert_eq!(text.contains("/DCTDecode"), !plain);
        }
    }

    #[test]
    fn links_lead_to_their_page() {
        let w = world("===\nHere.");
        let b = lay_out(&w, true).unwrap();
        let title: Vec<(&str, usize, u8)> = b.pdf.bookmarks.iter().map(|m| (m.title.as_str(), m.page, m.depth)).collect();
        assert_eq!(title, [("The Mill", 2, 0), ("Down Below", 2, 1), ("The End", 4, 0)]);
    }

    #[test]
    fn a_box_stays_whole_when_a_column_can_hold_it() {
        let w = world("");
        let mut b = lay_out(&w, true).unwrap();
        let filler = |n: usize| (0..n).map(|_| Row { h: 12.0, ..Default::default() }).collect::<Vec<_>>();
        let mut rows = filler(45);
        rows.extend(b.boxed(filler(20), Kindof::Stat, 9.0));
        let full = BOTTOM - TOP;
        assert_eq!(Book::fit(&rows, 0, full), 46, "it waits for the next column");
        assert_eq!(boxes(&rows[..46]), 0);
        // so does a tall picture, with its heading and the space between
        let mut rows = filler(20);
        rows.push(Row { h: 20.0, keep: true, ..Default::default() });
        rows.push(Row { h: 6.0, air: true, ..Default::default() });
        rows.push(Row { h: 400.0, ..Default::default() });
        assert_eq!(Book::fit(&rows, 0, 500.0), 20);
        assert_eq!(Book::fit(&rows, 20, 300.0), 20, "not in what is left of a page");
        assert_eq!(Book::fit(&rows, 20, full), 23);
        // one that no column holds is cut
        let tall = b.boxed(filler(90), Kindof::Stat, 9.0);
        let cut = Book::fit(&tall, 0, full);
        assert!(cut > 40 && cut < tall.len());
    }

    #[test]
    fn long_books_and_odd_letters_end() {
        let mut w = world("");
        let long = "The wheel turns. ".repeat(3000);
        w.campaign.guide.pages[1].text = format!("{long}\n\n{}\n\n🎲 Ω Привет → ok", "x".repeat(400));
        w.campaign.guide.pages[2].title = "A Very Long Name for a Chapter That Goes On and On and On".into();
        let m = make(&w, true).unwrap();
        assert!(m.pages > 6 && m.missing.is_empty());
    }

    #[test]
    fn pictures_are_read_once_and_keep_their_heading() {
        let dir = std::env::temp_dir().join(format!("dnd-dm-guide-pdf-{}", std::process::id()));
        let pics = dir.join("guide/pictures");
        std::fs::create_dir_all(&pics).unwrap();
        image::RgbImage::from_pixel(1600, 1000, image::Rgb([9, 90, 9])).save(pics.join("mill.png")).unwrap();
        // begins like a picture, and stops
        let half: Vec<u8> = std::fs::read(pics.join("mill.png")).unwrap().into_iter().take(60).collect();
        std::fs::write(pics.join("half.png"), half).unwrap();
        let mut w = world(&format!("{}\n\n## The Wheel\n{{{{picture:mill.png}}}}\n{{{{picture:mill.png|Again}}}}\n{{{{picture:half.png}}}}\n{{{{picture:none.png}}}}", "The wheel turns. ".repeat(150)));
        w.save_dir = Some(dir.clone());
        w.campaign.guide.cover = "none.png".into();
        let m = make(&w, true).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        let text = String::from_utf8_lossy(&m.pdf);
        assert_eq!(text.matches("/DCTDecode").count(), 2, "the mill once, and the broken one");
        assert!(text.contains("/Width 1422/Height 889"), "as many dots as print needs");
        let left: Vec<&str> = m.missing.iter().map(|m| m.0.as_str()).collect();
        assert_eq!(left, ["Cover", "Down Below", "Down Below"]);
        assert!(m.missing[1].1.contains("none.png") && m.missing[2].1.contains("half.png"));
    }

    #[test]
    fn a_heading_goes_with_the_wide_picture_under_it() {
        let w = world("");
        let mut b = lay_out(&w, true).unwrap();
        let mut rows = b.blocks(&guide::blocks("Words before it.\n\n# The Wheel"), COL, false);
        let words = rows.iter().take_while(|r| !r.air).count();
        rows.push(Row { h: 304.0, span: true, ops: vec![Op::Img(0, [0.0, 0.0, 400.0, 300.0])], ..Default::default() });
        Book::widen(&mut rows);
        assert!(rows[..words].iter().all(|r| !r.span) && rows[words..].iter().all(|r| r.span));
        Book::shrink(&mut rows, 0.5);
        let last = rows.last().unwrap();
        assert_eq!(last.h, 154.0);
        assert!(matches!(last.ops[0], Op::Img(0, [100.0, _, 200.0, 150.0])));
    }

    #[test]
    fn letters_are_set_as_in_a_book() {
        assert_eq!(curly("\"Hi,\" said **Moss**'s ('old') hat. *'Oh'*"), "“Hi,” said **Moss**’s (‘old’) hat. *‘Oh’*");
        assert_eq!(curly("25 gp"), "25\u{a0}gp");
        assert_eq!((commas(50), commas(1800), commas(1234567)), ("50".into(), "1,800".into(), "1,234,567".into()));
    }

    #[test]
    fn a_cut_down_font_still_reads() {
        for f in FONTS {
            let mut f = Font::new(f).unwrap();
            f.width("é", 10.0);
            let mut pdf = Pdf::new(100.0, 100.0, vec![f]);
            pdf.pages.push(Default::default());
            pdf.text(0, 0, 10.0, INK, 0.0, 0.0, "Aé");
            assert_eq!(pdf.fonts[0].letters(), 2);
            let small = pdf.fonts[0].subset();
            assert!(small.len() < 200_000);
            let face = ttf_parser::Face::parse(&small, 0).unwrap();
            assert!(face.number_of_glyphs() > 100);
        }
    }
}
