//! A drawing made into one picture, the same as the screen shows it.

use super::brushes::{file_of, tinted};
use ab_glyph::{Font, ScaleFont};
use dnd_core::drawing::{self, Area, Drawing, Item, Label, Line, Paper, Point, Rgb, Stamp};
use image::{GrayAlphaImage, RgbImage};
use std::collections::HashMap;
use std::path::Path;

/// The side of the parchment pattern, which repeats without a seam.
pub const TILE: usize = 1024;

/// The parchment pattern: how much darker each pixel is, 0 to 255.
pub fn tile() -> Vec<u8> {
    let hash = |x: usize, y: usize, s: u32| {
        let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77) ^ s.wrapping_mul(0xC2B2_AE3D);
        h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
        h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
        ((h ^ (h >> 15)) & 0xFFFF) as f32 / 65535.0
    };
    let mut out = vec![0.0f32; TILE * TILE];
    for (seed, cells, strength) in [(1, 5, 0.40), (2, 11, 0.28), (3, 31, 0.16), (4, 120, 0.08), (5, 512, 0.08)] {
        let k = cells as f32 / TILE as f32;
        for (i, v) in out.iter_mut().enumerate() {
            let (fx, fy) = ((i % TILE) as f32 * k, (i / TILE) as f32 * k);
            let (x, y) = (fx as usize, fy as usize);
            let ease = |t: f32| t * t * (3.0 - 2.0 * t);
            let (tx, ty) = (ease(fx.fract()), ease(fy.fract()));
            let at = |x: usize, y: usize| hash(x % cells, y % cells, seed);
            *v += strength * ((at(x, y) * (1.0 - tx) + at(x + 1, y) * tx) * (1.0 - ty) + (at(x, y + 1) * (1.0 - tx) + at(x + 1, y + 1) * tx) * ty);
        }
    }
    out.iter().map(|v| ((v - 0.3).clamp(0.0, 1.0) * 34.0) as u8).collect()
}

/// A small picture with colours already multiplied by how solid they are.
struct Soft {
    w: usize,
    h: usize,
    px: Vec<[f32; 4]>,
}

impl Soft {
    fn at(&self, x: i32, y: i32) -> [f32; 4] {
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 {
            return [0.0; 4];
        }
        self.px[y as usize * self.w + x as usize]
    }

    /// The colour between pixels.
    fn sample(&self, x: f32, y: f32) -> [f32; 4] {
        let (x, y) = (x - 0.5, y - 0.5);
        let (x0, y0) = (x.floor(), y.floor());
        let (tx, ty) = (x - x0, y - y0);
        let (x0, y0) = (x0 as i32, y0 as i32);
        let (a, b, c, d) = (self.at(x0, y0), self.at(x0 + 1, y0), self.at(x0, y0 + 1), self.at(x0 + 1, y0 + 1));
        std::array::from_fn(|k| (a[k] * (1.0 - tx) + b[k] * tx) * (1.0 - ty) + (c[k] * (1.0 - tx) + d[k] * tx) * ty)
    }

    /// Half the size.
    fn half(&self) -> Soft {
        let (w, h) = (self.w.div_ceil(2), self.h.div_ceil(2));
        let px = (0..w * h)
            .map(|i| {
                let (x, y) = ((i % w * 2) as i32, (i / w * 2) as i32);
                let edge = |x: i32, y: i32| self.at(x.min(self.w as i32 - 1), y.min(self.h as i32 - 1));
                let (a, b, c, d) = (edge(x, y), edge(x + 1, y), edge(x, y + 1), edge(x + 1, y + 1));
                std::array::from_fn(|k| (a[k] + b[k] + c[k] + d[k]) / 4.0)
            })
            .collect();
        Soft { w, h, px }
    }
}

fn blend(p: &mut image::Rgb<u8>, c: [f32; 4]) {
    for k in 0..3 {
        p.0[k] = (c[k] + p.0[k] as f32 * (1.0 - c[3])).round().clamp(0.0, 255.0) as u8;
    }
}

/// Lay a small picture on the big one: its middle at `at`, `w` × `h` there,
/// turned `turn` degrees clockwise.
fn lay(out: &mut RgbImage, s: &Soft, at: Point, (w, h): (f32, f32), turn: f32, flip: bool) {
    let (sin, cos) = turn.to_radians().sin_cos();
    let (rx, ry) = ((w * cos.abs() + h * sin.abs()) / 2.0 + 1.0, (w * sin.abs() + h * cos.abs()) / 2.0 + 1.0);
    let (x0, x1) = ((at[0] - rx).floor().max(0.0) as u32, (at[0] + rx).ceil().clamp(0.0, out.width() as f32) as u32);
    let (y0, y1) = ((at[1] - ry).floor().max(0.0) as u32, (at[1] + ry).ceil().clamp(0.0, out.height() as f32) as u32);
    for y in y0..y1 {
        for x in x0..x1 {
            let (dx, dy) = (x as f32 + 0.5 - at[0], y as f32 + 0.5 - at[1]);
            let (mut u, v) = ((dx * cos + dy * sin) / w + 0.5, (dy * cos - dx * sin) / h + 0.5);
            if flip {
                u = 1.0 - u;
            }
            let c = s.sample(u * s.w as f32, v * s.h as f32);
            if c[3] > 0.0 {
                blend(out.get_pixel_mut(x, y), c);
            }
        }
    }
}

/// How much of each pixel of a part of the picture is covered.
struct Mask {
    x: i32,
    y: i32,
    w: usize,
    h: usize,
    px: Vec<f32>,
}

impl Mask {
    /// A mask over the points and `edge` around them, kept to the picture.
    fn over<'a>(points: impl Iterator<Item = &'a Point>, edge: f32, out: &RgbImage) -> Option<Mask> {
        let (mut a, mut b) = ([f32::MAX; 2], [f32::MIN; 2]);
        for p in points {
            a = [a[0].min(p[0]), a[1].min(p[1])];
            b = [b[0].max(p[0]), b[1].max(p[1])];
        }
        let lo = |v: f32| (v - edge - 1.0).floor().max(0.0) as i32;
        let hi = |v: f32, side: u32| (v + edge + 1.0).ceil().min(side as f32) as i32;
        let (x, y) = (lo(a[0]), lo(a[1]));
        let (w, h) = (hi(b[0], out.width()) - x, hi(b[1], out.height()) - y);
        (w > 0 && h > 0).then(|| Mask { x, y, w: w as usize, h: h as usize, px: vec![0.0; (w * h) as usize] })
    }

    /// A piece of line, `ra` thick (half) where it starts and `rb` where it ends.
    fn segment(&mut self, a: Point, b: Point, ra: f32, rb: f32) {
        let r = ra.max(rb) + 1.0;
        let span = |lo: f32, hi: f32, from: i32, n: usize| ((lo - r) as i32 - from).clamp(0, n as i32) as usize..((hi + r).ceil() as i32 - from).clamp(0, n as i32) as usize;
        let d = [b[0] - a[0], b[1] - a[1]];
        let len = d[0] * d[0] + d[1] * d[1];
        for y in span(a[1].min(b[1]), a[1].max(b[1]), self.y, self.h) {
            for x in span(a[0].min(b[0]), a[0].max(b[0]), self.x, self.w) {
                let p = [x as f32 + self.x as f32 + 0.5, y as f32 + self.y as f32 + 0.5];
                let t = if len > 0.0 { (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / len).clamp(0.0, 1.0) } else { 0.0 };
                let off = (p[0] - a[0] - d[0] * t).hypot(p[1] - a[1] - d[1] * t);
                let v = (ra + (rb - ra) * t - off + 0.5).clamp(0.0, 1.0);
                let m = &mut self.px[y * self.w + x];
                *m = m.max(v);
            }
        }
    }

    fn fill(&mut self, shape: &[Point]) {
        const ROWS: usize = 4;
        for y in 0..self.h {
            for k in 0..ROWS {
                let row = self.y as f32 + y as f32 + (k as f32 + 0.5) / ROWS as f32;
                for (a, b) in drawing::spans(shape, row) {
                    let (a, b) = ((a - self.x as f32).clamp(0.0, self.w as f32), (b - self.x as f32).clamp(0.0, self.w as f32));
                    for x in a as usize..(b.ceil() as usize).min(self.w) {
                        let cover = (b.min(x as f32 + 1.0) - a.max(x as f32)).clamp(0.0, 1.0);
                        self.px[y * self.w + x] += cover / ROWS as f32;
                    }
                }
            }
        }
    }

    fn lay(&self, out: &mut RgbImage, color: Rgb) {
        for (i, v) in self.px.iter().enumerate().filter(|(_, v)| **v > 0.0) {
            let (x, y) = ((i % self.w) as u32 + self.x as u32, (i / self.w) as u32 + self.y as u32);
            let v = v.min(1.0);
            blend(out.get_pixel_mut(x, y), [color[0] as f32 * v, color[1] as f32 * v, color[2] as f32 * v, v]);
        }
    }
}

fn line(out: &mut RgbImage, l: &Line) {
    let Some(mut m) = Mask::over(l.points.iter(), l.width, out) else { return };
    for p in drawing::pieces(l) {
        if let [(a, w)] = p[..] {
            m.segment(a, a, w / 2.0, w / 2.0);
        }
        for s in p.windows(2) {
            m.segment(s[0].0, s[1].0, s[0].1 / 2.0, s[1].1 / 2.0);
        }
    }
    m.lay(out, l.color);
}

fn area(out: &mut RgbImage, a: &Area) {
    if a.points.len() < 3 {
        return;
    }
    if let Some(mut m) = Mask::over(a.points.iter(), 0.0, out) {
        m.fill(&a.points);
        m.lay(out, a.fill);
    }
    if a.width > 0.0 {
        let mut points = a.points.clone();
        points.push(a.points[0]);
        line(out, &Line { points, width: a.width, color: a.color, dash: Default::default() });
    }
}

/// The light edge around a name's letters, for its size.
pub fn edge_width(size: f32) -> f32 {
    (size * 0.07).max(1.0)
}

fn label(out: &mut RgbImage, l: &Label, paper: Rgb) {
    let Ok(font) = ab_glyph::FontRef::try_from_slice(dnd_mapview::face::FACE) else { return };
    // egui counts a font's size the same way: by its em
    let Some(em) = font.units_per_em() else { return };
    let font = font.as_scaled(l.size * font.height_unscaled() / em);
    let mut x = 0.0;
    let mut glyphs = Vec::new();
    let mut last = None;
    for c in l.text.chars() {
        let id = font.glyph_id(c);
        if let Some(p) = last {
            x += font.kern(p, id);
        }
        glyphs.push(id.with_scale_and_position(font.scale(), ab_glyph::point(x, font.ascent())));
        x += font.h_advance(id);
        last = Some(id);
    }
    let edge = if l.edge { edge_width(l.size) } else { 0.0 };
    let pad = edge.ceil() as usize + 2;
    let (w, h) = (x.ceil() as usize + pad * 2, (font.height() + font.line_gap()).ceil() as usize + pad * 2);
    if x < 1.0 || w > 20_000 || h > 5_000 {
        return;
    }
    let mut ink = vec![0.0f32; w * h];
    for g in glyphs {
        if let Some(o) = font.outline_glyph(g) {
            let b = o.px_bounds();
            o.draw(|gx, gy, v| {
                let (px, py) = (b.min.x as i32 + gx as i32 + pad as i32, b.min.y as i32 + gy as i32 + pad as i32);
                if px >= 0 && py >= 0 && (px as usize) < w && (py as usize) < h {
                    let m = &mut ink[py as usize * w + px as usize];
                    *m = (*m + v).min(1.0);
                }
            });
        }
    }
    let mut around = vec![0.0f32; if edge > 0.0 { w * h } else { 0 }];
    if edge > 0.0 {
        let r = edge.ceil() as i32;
        let near: Vec<(i32, i32, f32)> = (-r..=r).flat_map(|y| (-r..=r).map(move |x| (x, y))).map(|(x, y)| (x, y, (edge - (x as f32).hypot(y as f32) + 1.0).clamp(0.0, 1.0))).filter(|n| n.2 > 0.0).collect();
        for (i, v) in ink.iter().enumerate().filter(|(_, v)| **v > 0.0) {
            for (dx, dy, k) in &near {
                let (x, y) = ((i % w) as i32 + dx, (i / w) as i32 + dy);
                if x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h {
                    let m = &mut around[y as usize * w + x as usize];
                    *m = m.max(v * k);
                }
            }
        }
    }
    let px = ink
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let e = around.get(i).copied().unwrap_or(0.0) * (1.0 - v);
            let c = |k: usize| l.color[k] as f32 * v + paper[k] as f32 * e;
            [c(0), c(1), c(2), v + e]
        })
        .collect();
    let s = Soft { w, h, px };
    // whole pixels when it isn't turned, so the letters stay sharp
    let snap = |at: f32, side: usize| if l.turn == 0.0 { (at - side as f32 / 2.0).round() + side as f32 / 2.0 } else { at };
    lay(out, &s, [snap(l.x, w), snap(l.y, h)], (w as f32, h as f32), l.turn, false);
}

/// Brush pictures read while drawing.
#[derive(Default)]
struct Brushes {
    read: HashMap<String, Option<GrayAlphaImage>>,
    /// Coloured, full size first and then each half of the one before.
    ready: HashMap<(String, Rgb, Option<Rgb>), Vec<Soft>>,
}

fn stamp(out: &mut RgbImage, b: &mut Brushes, dir: &Path, s: &Stamp, behind: Option<Rgb>) {
    let Some(img) = b.read.entry(s.brush.clone()).or_insert_with(|| Some(image::open(file_of(dir, &s.brush)?).ok()?.to_luma_alpha8())) else { return };
    let long = img.width().max(img.height()) as f32;
    let (w, h) = (img.width() as f32 / long * s.size, img.height() as f32 / long * s.size);
    if w < 0.5 || h < 0.5 {
        return;
    }
    // a map with very many brushes starts over rather than fill the memory
    if b.ready.len() > 60 {
        b.ready.clear();
    }
    let sizes = b.ready.entry((s.brush.clone(), s.ink, behind)).or_insert_with(|| vec![Soft { w: img.width() as usize, h: img.height() as usize, px: img.pixels().map(|p| tinted(p, s.ink, behind)).collect() }]);
    let mut k = 0;
    while long / 2f32.powi(k as i32 + 1) >= s.size {
        k += 1;
        if sizes.len() <= k {
            let next = sizes[k - 1].half();
            sizes.push(next);
        }
    }
    lay(out, &sizes[k], [s.x, s.y], (w, h), s.turn, s.flip);
}

/// The whole drawing as a picture. `progress` hears how far it is, 0 to 1.
pub fn render(d: &Drawing, brushes: &Path, progress: &dyn Fn(f32)) -> RgbImage {
    let mut out = RgbImage::from_pixel(d.width, d.height, image::Rgb(d.color));
    let mut b = Brushes::default();
    for (i, item) in d.items.iter().enumerate() {
        progress(i as f32 / d.items.len() as f32);
        match item {
            Item::Stamp(s) => stamp(&mut out, &mut b, brushes, s, d.ground(i)),
            Item::Line(l) => line(&mut out, l),
            Item::Area(a) => area(&mut out, a),
            Item::Label(l) => label(&mut out, l, d.ground(i).unwrap_or(d.color)),
        }
    }
    if d.paper == Paper::Parchment {
        let t = tile();
        for (x, y, p) in out.enumerate_pixels_mut() {
            let k = 255 - t[(y as usize % TILE) * TILE + x as usize % TILE] as u32;
            p.0 = p.0.map(|v| (v as u32 * k / 255) as u8);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use dnd_core::drawing::{Behind, Dash, INK};

    #[test]
    fn a_drawing_becomes_a_picture() {
        let dir = std::env::temp_dir().join(format!("dnd_render_{}", std::process::id()));
        std::fs::create_dir_all(dir.join("p")).unwrap();
        // a white square with a black frame, its left quarter black
        GrayAlphaImage::from_fn(400, 400, |x, y| image::LumaA([if x < 100 || y < 20 || x >= 380 || y >= 380 { 0 } else { 255 }, 255])).save(dir.join("p").join("box.png")).unwrap();
        let mut d = Drawing::new("t", 400, 300, Paper::Plain, [200, 180, 150]);
        let land = [100, 150, 80];
        let st = |x: f32, flip, behind| Item::Stamp(Stamp { brush: "p/box".into(), x, y: 100.0, size: 80.0, turn: 0.0, flip, ink: INK, behind, patch: 0 });
        d.items = vec![
            Item::Area(Area { points: vec![[0.0, 0.0], [200.0, 0.0], [200.0, 200.0], [0.0, 200.0]], fill: land, width: 4.0, color: [255, 0, 0] }),
            st(100.0, false, Behind::Ground),
            st(300.0, true, Behind::Ground),
            Item::Line(Line { points: vec![[20.0, 250.0], [380.0, 250.0]], width: 10.0, color: [0, 0, 255], dash: Dash::Solid }),
            Item::Label(Label { text: "HHHH".into(), x: 300.0, y: 180.0, size: 40.0, turn: 0.0, color: [255, 0, 255], edge: false }),
            Item::Stamp(Stamp { brush: "p/gone".into(), x: 10.0, y: 10.0, size: 80.0, turn: 3.0, flip: false, ink: INK, behind: Behind::Ground, patch: 0 }),
        ];
        let p = render(&d, &dir, &|_| {});
        let at = |x, y| p.get_pixel(x, y).0;
        assert_eq!(at(20, 150), land);
        assert_eq!(at(390, 20), d.color);
        assert_eq!(at(200, 50), [255, 0, 0], "the outline");
        assert_eq!((at(70, 100), at(110, 100)), (INK, land), "ink on the left, land behind");
        assert_eq!((at(330, 100), at(290, 100)), (INK, d.color), "turned over, paper behind");
        assert_eq!((at(200, 250), at(200, 257)), ([0, 0, 255], d.color));
        // the name: in its place, in its colour, about as wide as it should be
        let xs: Vec<u32> = p.enumerate_pixels().filter(|(_, _, c)| c.0 == [255, 0, 255]).map(|(x, _, _)| x).collect();
        let (a, b) = (*xs.iter().min().unwrap(), *xs.iter().max().unwrap());
        assert!((a + b).abs_diff(600) < 8 && (90..140).contains(&(b - a)), "{a} {b}");
        d.paper = Paper::Parchment;
        let q = render(&d, &dir, &|_| {});
        assert!(q.get_pixel(390, 20).0[0] <= 200 && q.get_pixel(390, 20).0[0] > 140);
        let _ = std::fs::remove_dir_all(dir);
    }
}
