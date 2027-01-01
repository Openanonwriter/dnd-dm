//! Maps drawn in the DM app: stamps, lines, filled areas and names on paper,
//! each kept apart so it can be changed later. A drawing is a TOML file in
//! `homebrew/drawings/`; its stamps are pictures in `homebrew/brushes/`.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The folder of a content pack that holds drawings.
pub const DRAWINGS_FOLDER: &str = "drawings";
/// The folder of a content pack that holds brush pictures, a folder a pack.
pub const BRUSHES_FOLDER: &str = "brushes";

/// The longest side a drawing can have: phones can show this much.
pub const MAX_SIDE: u32 = 4096;
const MIN_SIDE: u32 = 200;

pub type Rgb = [u8; 3];
pub type Point = [f32; 2];

pub const INK: Rgb = [38, 30, 24];

/// A colour written `"rrggbb"`.
mod hex {
    use super::Rgb;
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn write(c: &Rgb) -> String {
        format!("{:02x}{:02x}{:02x}", c[0], c[1], c[2])
    }

    pub fn parse(s: &str) -> Option<Rgb> {
        let s = s.trim_start_matches('#');
        let n = u32::from_str_radix(s, 16).ok().filter(|_| s.len() == 6)?;
        Some([(n >> 16) as u8, (n >> 8) as u8, n as u8])
    }

    pub fn serialize<S: Serializer>(c: &Rgb, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&write(c))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Rgb, D::Error> {
        let t = String::deserialize(d)?;
        parse(&t).ok_or_else(|| serde::de::Error::custom(format!("'{t}' is not a colour like 'a0522d'")))
    }
}

/// What is behind the lines of a stamp.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Behind {
    /// What it stands on: the filled area under it, or the paper.
    #[default]
    Ground,
    /// Nothing: what is under it shows through.
    Nothing,
    Color(Rgb),
}

impl Serialize for Behind {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            Behind::Ground => s.serialize_str("ground"),
            Behind::Nothing => s.serialize_str("nothing"),
            Behind::Color(c) => s.serialize_str(&hex::write(c)),
        }
    }
}

impl<'de> Deserialize<'de> for Behind {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let t = String::deserialize(d)?;
        Ok(match t.as_str() {
            "ground" => Behind::Ground,
            "nothing" => Behind::Nothing,
            c => Behind::Color(hex::parse(c).ok_or_else(|| serde::de::Error::custom(format!("'{c}' is not 'ground', 'nothing' or a colour")))?),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Paper {
    /// One even colour.
    Plain,
    /// Mottled like old parchment.
    #[default]
    Parchment,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Dash {
    #[default]
    Solid,
    Dashed,
    Dotted,
    /// Thin where it starts, full width where it ends: a river.
    River,
}

fn is_false(b: &bool) -> bool {
    !*b
}
fn is_zero(v: &f32) -> bool {
    *v == 0.0
}
fn is_zero_u(v: &u32) -> bool {
    *v == 0
}
fn ink() -> Rgb {
    INK
}

/// A brush put down once.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Stamp {
    /// `pack/file` in the brushes folder, without `.png`.
    pub brush: String,
    /// Its middle, in the drawing's pixels.
    pub x: f32,
    pub y: f32,
    /// Its longer side, in the drawing's pixels.
    pub size: f32,
    /// Degrees clockwise.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub turn: f32,
    #[serde(default, skip_serializing_if = "is_false")]
    pub flip: bool,
    #[serde(default = "ink", with = "hex")]
    pub ink: Rgb,
    #[serde(default)]
    pub behind: Behind,
    /// Stamps scattered in one go share a number (0: placed alone).
    #[serde(default, skip_serializing_if = "is_zero_u")]
    pub patch: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Line {
    pub points: Vec<Point>,
    pub width: f32,
    #[serde(default = "ink", with = "hex")]
    pub color: Rgb,
    #[serde(default)]
    pub dash: Dash,
}

/// A shape filled with a colour, with an outline (width 0: none).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Area {
    pub points: Vec<Point>,
    #[serde(with = "hex")]
    pub fill: Rgb,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub width: f32,
    #[serde(default = "ink", with = "hex")]
    pub color: Rgb,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Label {
    pub text: String,
    /// The middle of the words.
    pub x: f32,
    pub y: f32,
    pub size: f32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub turn: f32,
    #[serde(default = "ink", with = "hex")]
    pub color: Rgb,
    /// A light edge around the letters, so they read over a busy picture.
    #[serde(default)]
    pub edge: bool,
}

/// One thing on a drawing. Later ones are on top.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Item {
    Stamp(Stamp),
    Line(Line),
    Area(Area),
    Label(Label),
}

impl Item {
    pub fn shift(&mut self, dx: f32, dy: f32) {
        match self {
            Item::Stamp(s) => (s.x, s.y) = (s.x + dx, s.y + dy),
            Item::Label(l) => (l.x, l.y) = (l.x + dx, l.y + dy),
            Item::Line(Line { points, .. }) | Item::Area(Area { points, .. }) => points.iter_mut().for_each(|p| *p = [p[0] + dx, p[1] + dy]),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Drawing {
    /// The file name; not stored in the file.
    #[serde(skip)]
    pub id: String,
    pub name: String,
    pub width: u32,
    pub height: u32,
    #[serde(default)]
    pub paper: Paper,
    #[serde(with = "hex")]
    pub color: Rgb,
    /// Pictures made from it, by the full path: sending it again replaces
    /// these and no others.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sent: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<Item>,
}

impl Drawing {
    pub fn new(name: &str, width: u32, height: u32, paper: Paper, color: Rgb) -> Self {
        Self { id: String::new(), name: name.into(), width: width.clamp(MIN_SIDE, MAX_SIDE), height: height.clamp(MIN_SIDE, MAX_SIDE), paper, color, sent: Vec::new(), items: Vec::new() }
    }

    pub fn load(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
        let mut d: Drawing = toml::from_str(&text).with_context(|| format!("parsing {}", path.display()))?;
        d.id = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        d.width = d.width.clamp(MIN_SIDE, MAX_SIDE);
        d.height = d.height.clamp(MIN_SIDE, MAX_SIDE);
        Ok(d)
    }

    /// Write it to `dir` under its id. A first save takes a free name made
    /// from the drawing's. The old file is only replaced once the new one is
    /// whole.
    pub fn save(&mut self, dir: &Path) -> Result<PathBuf> {
        std::fs::create_dir_all(dir).with_context(|| format!("making {}", dir.display()))?;
        if self.id.is_empty() {
            let slug = crate::Character::slug(&self.name);
            let stem = if slug.is_empty() { "map".to_string() } else { slug };
            let mut id = stem.clone();
            let mut n = 2;
            while dir.join(format!("{id}.toml")).exists() {
                id = format!("{stem}_{n}");
                n += 1;
            }
            self.id = id;
        }
        let path = dir.join(format!("{}.toml", self.id));
        let part = dir.join(format!("{}.toml.part", self.id));
        std::fs::write(&part, toml::to_string(self)?).with_context(|| format!("writing {}", part.display()))?;
        std::fs::rename(&part, &path).with_context(|| format!("writing {}", path.display()))?;
        Ok(path)
    }

    /// The filled area on top at `p`, of the first `below` items.
    pub fn area_at(&self, p: Point, below: usize) -> Option<usize> {
        self.items[..below.min(self.items.len())].iter().rposition(|i| matches!(i, Item::Area(a) if inside(&a.points, p)))
    }

    /// The colour of the ground at `p`: that area's, or the paper's.
    pub fn ground_at(&self, p: Point, below: usize) -> Rgb {
        match self.area_at(p, below).map(|i| &self.items[i]) {
            Some(Item::Area(a)) => a.fill,
            _ => self.color,
        }
    }

    /// What the item at `item` in the list has behind its lines: a stamp's
    /// inside, the edge around a name.
    pub fn ground(&self, item: usize) -> Option<Rgb> {
        match self.items.get(item)? {
            Item::Stamp(s) => match s.behind {
                Behind::Nothing => None,
                Behind::Color(c) => Some(c),
                Behind::Ground => Some(self.ground_at([s.x, s.y], item)),
            },
            Item::Label(l) if l.edge => Some(self.ground_at([l.x, l.y], item)),
            _ => None,
        }
    }
}

/// The drawings in a folder: (id, name), by name.
pub fn list(dir: &Path) -> Vec<(String, String)> {
    let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut out: Vec<(String, String)> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "toml"))
        .filter_map(|p| {
            let id = p.file_stem()?.to_string_lossy().to_string();
            let name = Drawing::load(&p).map(|d| d.name).ok().filter(|n| !n.trim().is_empty());
            Some((id.clone(), name.unwrap_or(id)))
        })
        .collect();
    out.sort_by_key(|(_, n)| n.to_lowercase());
    out
}

pub fn dist(a: Point, b: Point) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// How far `p` is from the piece of line `a`–`b`.
pub fn from_segment(p: Point, a: Point, b: Point) -> f32 {
    let d = [b[0] - a[0], b[1] - a[1]];
    let len = d[0] * d[0] + d[1] * d[1];
    let t = if len > 0.0 { (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / len).clamp(0.0, 1.0) } else { 0.0 };
    dist(p, [a[0] + d[0] * t, a[1] + d[1] * t])
}

/// The sides of a closed shape that cross the row `y`: the corner above or
/// below, and which way round (1 going down the page, -1 up).
fn sides(shape: &[Point], y: f32) -> impl Iterator<Item = (Point, Point, i32)> + '_ {
    shape.iter().enumerate().filter_map(move |(i, a)| {
        let b = shape[(i + 1) % shape.len()];
        ((a[1] <= y) != (b[1] <= y)).then(|| (*a, b, if b[1] > a[1] { 1 } else { -1 }))
    })
}

fn x_at(a: Point, b: Point, y: f32) -> f32 {
    a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0])
}

/// Whether `p` is inside the closed shape (however often it crosses itself).
pub fn inside(shape: &[Point], p: Point) -> bool {
    sides(shape, p[1]).filter(|(a, b, _)| x_at(*a, *b, p[1]) > p[0]).map(|s| s.2).sum::<i32>() != 0
}

/// Where the row `y` is inside the shape: from x to x, left to right.
pub fn spans(shape: &[Point], y: f32) -> Vec<(f32, f32)> {
    let mut hits: Vec<(f32, i32)> = sides(shape, y).map(|(a, b, w)| (x_at(a, b, y), w)).collect();
    hits.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out = Vec::new();
    let (mut wind, mut from) = (0, 0.0);
    for (x, w) in hits {
        if wind == 0 {
            from = x;
        }
        wind += w;
        if wind == 0 && x > from {
            out.push((from, x));
        }
    }
    out
}

/// The shape cut into strips with level tops and bottoms, corners in order
/// (top left, top right, bottom right, bottom left), to fill it with
/// triangles whatever its outline does.
pub fn strips(shape: &[Point]) -> Vec<[Point; 4]> {
    let mut ys: Vec<f32> = shape.iter().map(|p| p[1]).collect();
    ys.sort_by(f32::total_cmp);
    ys.dedup_by(|a, b| (*a - *b).abs() < 0.01);
    let mut out = Vec::new();
    for w in ys.windows(2) {
        let (y0, y1) = (w[0], w[1]);
        let mid = (y0 + y1) / 2.0;
        let mut cut: Vec<(f32, f32, f32, i32)> = sides(shape, mid).map(|(a, b, w)| (x_at(a, b, mid), x_at(a, b, y0), x_at(a, b, y1), w)).collect();
        cut.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut wind = 0;
        let mut from = (0.0, 0.0);
        for (_, top, bottom, w) in cut {
            if wind == 0 {
                from = (top, bottom);
            }
            wind += w;
            if wind == 0 {
                out.push([[from.0, y0], [top.max(from.0), y0], [bottom.max(from.1), y1], [from.1, y1]]);
            }
        }
    }
    out
}

/// A hand-drawn line made even: the shake taken out, then only the points
/// that matter kept. `closed` joins the end to the start.
pub fn smooth(points: &[Point], closed: bool, keep: f32) -> Vec<Point> {
    if points.len() < 3 {
        return points.to_vec();
    }
    // points at even steps, so slow and fast strokes are treated alike
    let step = (keep * 3.0).max(1.0);
    let mut even = vec![points[0]];
    let mut left = step;
    for w in points.windows(2) {
        let len = dist(w[0], w[1]);
        let mut at = left;
        while at <= len {
            let t = at / len;
            even.push([w[0][0] + (w[1][0] - w[0][0]) * t, w[0][1] + (w[1][1] - w[0][1]) * t]);
            at += step;
        }
        left = at - len;
    }
    let last = points[points.len() - 1];
    if !closed && dist(even[even.len() - 1], last) > 0.01 {
        even.push(last);
    }
    let n = even.len();
    if n < 4 {
        return points.to_vec();
    }
    let mut round = even.clone();
    for (i, p) in round.iter_mut().enumerate() {
        if !closed && (i == 0 || i == n - 1) {
            continue;
        }
        let (mut sum, mut weight) = ([0.0, 0.0], 0.0);
        for (d, w) in [(-2i32, 1.0), (-1, 2.0), (0, 3.0), (1, 2.0), (2, 1.0)] {
            let j = i as i32 + d;
            let q = even[if closed { j.rem_euclid(n as i32) } else { j.clamp(0, n as i32 - 1) } as usize];
            sum = [sum[0] + q[0] * w, sum[1] + q[1] * w];
            weight += w;
        }
        *p = [sum[0] / weight, sum[1] / weight];
    }
    let mut out = Vec::new();
    thin(&round, keep * 0.35, &mut out);
    out.push(round[n - 1]);
    for p in &mut out {
        *p = [(p[0] * 10.0).round() / 10.0, (p[1] * 10.0).round() / 10.0];
    }
    out
}

/// Keep the points further than `off` from the straight line between those
/// already kept. Leaves out the last one.
fn thin(p: &[Point], off: f32, out: &mut Vec<Point>) {
    let (a, b) = (p[0], p[p.len() - 1]);
    let far = p.iter().enumerate().skip(1).take(p.len().saturating_sub(2)).map(|(i, q)| (i, from_segment(*q, a, b))).max_by(|x, y| x.1.total_cmp(&y.1));
    match far {
        Some((i, d)) if d > off => {
            thin(&p[..=i], off, out);
            thin(&p[i..], off, out);
        }
        _ => out.push(a),
    }
}

/// How much of a river's width is at a point this far along it (0 to 1).
fn river(along: f32) -> f32 {
    0.15 + 0.85 * along.clamp(0.0, 1.0)
}

/// A line as the pieces to draw: the points of each, with the width there.
/// Dots are pieces of one point.
pub fn pieces(l: &Line) -> Vec<Vec<(Point, f32)>> {
    let w = l.width;
    let length: f32 = l.points.windows(2).map(|s| dist(s[0], s[1])).sum();
    if l.points.len() < 2 || length < 0.01 {
        return l.points.first().map(|p| vec![vec![(*p, w)]]).unwrap_or_default();
    }
    let (on, off) = match l.dash {
        Dash::Solid => return vec![l.points.iter().map(|p| (*p, w)).collect()],
        Dash::River => {
            let mut at = 0.0;
            let mut out = vec![(l.points[0], w * river(0.0))];
            for s in l.points.windows(2) {
                at += dist(s[0], s[1]);
                out.push((s[1], w * river(at / length)));
            }
            return vec![out];
        }
        Dash::Dashed => (w * 3.0, (w * 2.5).max(1.0)),
        Dash::Dotted => (0.0, (w * 2.2).max(1.0)),
    };
    let mut out = Vec::new();
    // the dash being drawn, and how far to the next change
    let mut dash: Vec<(Point, f32)> = vec![(l.points[0], w)];
    let (mut drawing, mut left) = (true, on);
    for s in l.points.windows(2) {
        let len = dist(s[0], s[1]);
        let mut at = 0.0;
        while len - at >= left {
            at += left;
            let t = if len > 0.0 { at / len } else { 0.0 };
            let p = [s[0][0] + (s[1][0] - s[0][0]) * t, s[0][1] + (s[1][1] - s[0][1]) * t];
            if drawing {
                if on > 0.0 {
                    dash.push((p, w));
                }
                out.push(std::mem::take(&mut dash));
                left = off;
            } else {
                dash = vec![(p, w)];
                left = on;
            }
            drawing = !drawing;
        }
        left -= len - at;
        if drawing {
            dash.push((s[1], w));
        }
    }
    if drawing && dash.len() > 1 && dash[0].0 != dash[dash.len() - 1].0 {
        out.push(dash);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(x: f32, y: f32, s: f32) -> Vec<Point> {
        vec![[x, y], [x + s, y], [x + s, y + s], [x, y + s]]
    }

    #[test]
    fn a_drawing_comes_back_as_it_was_saved() {
        let dir = std::env::temp_dir().join(format!("dnd_drawings_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let stamp = |x: f32, behind| Item::Stamp(Stamp { brush: "coasts/island".into(), x, y: 50.0, size: 300.0, turn: 15.0, flip: true, ink: INK, behind, patch: 0 });
        let mut d = Drawing::new("The Broken Coast", 3200, 9999, Paper::Parchment, [235, 219, 182]);
        assert_eq!(d.height, MAX_SIDE);
        d.items = vec![
            Item::Area(Area { points: square(0.0, 0.0, 100.0), fill: [120, 160, 90], width: 3.0, color: INK }),
            stamp(50.0, Behind::Ground),
            stamp(500.0, Behind::Ground),
            stamp(50.0, Behind::Nothing),
            stamp(50.0, Behind::Color([1, 2, 3])),
            Item::Line(Line { points: vec![[0.5, 1.0], [9.0, 4.0]], width: 6.0, color: [60, 110, 150], dash: Dash::River }),
            Item::Label(Label { text: "Saltmarsh \"old town\"".into(), x: 5.0, y: 6.0, size: 60.0, turn: 0.0, color: INK, edge: true }),
        ];
        assert_eq!([1, 2, 3, 4, 5].map(|i| d.ground(i)), [Some([120, 160, 90]), Some([235, 219, 182]), None, Some([1, 2, 3]), None]);
        assert_eq!((d.ground(6), d.area_at([5.0, 6.0], 0)), (Some([120, 160, 90]), None));
        let p = d.save(&dir).unwrap();
        assert_eq!(Drawing::load(&p).unwrap(), d);
        // another of the same name gets a file of its own
        let mut other = Drawing::new("The Broken Coast", 800, 600, Paper::Plain, [255; 3]);
        other.save(&dir).unwrap();
        assert_ne!(other.id, d.id);
        assert_eq!(list(&dir).len(), 2);
        assert_eq!(list(&dir)[0].1, "The Broken Coast");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn shapes_are_filled_whatever_their_outline_does() {
        let u = [[0.0, 0.0], [10.0, 0.0], [10.0, 20.0], [20.0, 20.0], [20.0, 0.0], [30.0, 0.0], [30.0, 30.0], [0.0, 30.0]];
        assert!(inside(&u, [5.0, 5.0]) && !inside(&u, [15.0, 5.0]) && inside(&u, [15.0, 25.0]));
        assert_eq!(spans(&u, 5.0), vec![(0.0, 10.0), (20.0, 30.0)]);
        let area = |s: &[Point]| strips(s).iter().map(|q| ((q[1][0] - q[0][0]) + (q[2][0] - q[3][0])) / 2.0 * (q[2][1] - q[1][1])).sum::<f32>();
        assert!((area(&u) - 700.0).abs() < 0.1);
        assert!((area(&[[0.0, 0.0], [40.0, 0.0], [0.0, 40.0]]) - 800.0).abs() < 0.1);
        // a loop drawn over itself the same way round has no hole
        let twice = [square(0.0, 0.0, 10.0), square(0.0, 0.0, 10.0)].concat();
        assert!((area(&twice) - 100.0).abs() < 0.1 && inside(&twice, [5.0, 5.0]));
        assert!(strips(&[]).is_empty() && !inside(&[], [0.0, 0.0]));
    }

    #[test]
    fn a_shaky_line_is_made_even_and_light() {
        let shaky: Vec<Point> = (0..600).map(|i| [i as f32, if i % 2 == 0 { 0.6 } else { -0.6 }]).collect();
        let s = smooth(&shaky, false, 3.0);
        assert!(s.len() < 12, "{}", s.len());
        assert_eq!((s[0][0], s[s.len() - 1][0]), (0.0, 599.0), "the ends stay");
        let ring: Vec<Point> = (0..400).map(|i| (i as f32 / 400.0 * std::f32::consts::TAU).sin_cos()).map(|(y, x)| [x * 200.0, y * 200.0]).collect();
        let r = smooth(&ring, true, 3.0);
        assert!(r.len() > 12 && r.len() < 80 && r.iter().all(|p| (p[0].hypot(p[1]) - 200.0).abs() < 4.0), "{}", r.len());
    }

    #[test]
    fn dashes_and_rivers() {
        let l = |dash| Line { points: vec![[0.0, 0.0], [50.0, 0.0], [110.0, 0.0]], width: 10.0, color: INK, dash };
        assert_eq!(pieces(&l(Dash::Solid)).len(), 1);
        let d = pieces(&l(Dash::Dashed));
        assert_eq!(d.len(), 2);
        assert_eq!((d[1][0].0, d[1].last().unwrap().0), ([55.0, 0.0], [85.0, 0.0]));
        assert_eq!(pieces(&l(Dash::Dotted)).len(), 6);
        let r = &pieces(&l(Dash::River))[0];
        assert!(r[0].1 < 2.0 && r[2].1 == 10.0);
    }
}
