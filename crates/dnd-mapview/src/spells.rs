//! Spells going off on the map: bolts that fly, blasts that fill their
//! squares, cones and lines that sweep out, a glow on who is healed. All of
//! it is drawn here, coloured by the spell's look. A spell with a picture
//! shows it too: a tall one is its card, held up by the caster; any other is
//! used as the bolt or the blast. Nothing flashes: light only swells and fades.

use crate::{alpha, hash01, Anim, Camera, DrawOpts};
use dnd_core::grid::Pos;
use dnd_core::model::{DistanceRule, MapState, Spell};
use dnd_core::spellfx::{self, EffectHit, SpellEffect};
use egui::{pos2, vec2, Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke, TextureId, Vec2};
use std::collections::HashSet;

/// A spell's picture as the app loaded it: texture and size in pixels.
pub type Picture = (TextureId, Vec2);

/// How long a spell waits to be looked at (another tab is open), and for its
/// picture to arrive.
const WAIT: f64 = 8.0;
const PICTURE_WAIT: f64 = 1.2;
/// A card is up this long before the spell goes off, and in all.
const CARD_LEAD: f32 = 0.7;
const CARD_TIME: f32 = 2.2;

/// A spell being played.
#[derive(Debug, Clone)]
pub(crate) struct Playing {
    fx: SpellEffect,
    got: f64,
    start: Option<f64>,
    /// Its picture, settled when it starts.
    pic: Option<Picture>,
}

impl Anim {
    /// Seconds into the spell that is playing (for taking its picture).
    pub fn spell_age(&self, time: f64) -> Option<f32> {
        let staying = self.staying.iter().filter_map(|s| s.age(time));
        self.spells.iter().filter_map(|s| s.start).map(|s| (time - s) as f32).chain(staying).reduce(f32::max)
    }

    /// Note spells that went off since last time. `draw` does it too; an app
    /// calls it as they arrive, so they keep until the map is looked at.
    pub fn take_spells(&mut self, effects: &[SpellEffect], time: f64) {
        for e in effects.iter().filter(|e| e.seq > self.last_spell) {
            self.spells.push(Playing { fx: e.clone(), got: time, start: None, pic: None });
        }
        self.last_spell = effects.iter().map(|e| e.seq).max().unwrap_or(0).max(self.last_spell);
    }

    /// The spells waiting to play that have a picture, by id.
    pub fn spell_pictures_wanted(&self) -> Vec<String> {
        let mut v: Vec<String> = self.spells.iter().filter(|p| p.fx.picture).map(|p| p.fx.spell.clone()).collect();
        v.sort();
        v.dedup();
        v
    }
}

// ---- colours ---------------------------------------------------------------

#[derive(Clone, Copy)]
pub(crate) struct Look {
    /// Hottest, main and darkest colour.
    core: Color32,
    pub(crate) main: Color32,
    deep: Color32,
    /// It gives light (drawn over what is under it as light is); else it
    /// covers it, like smoke.
    light: bool,
    pub(crate) bits: Bits,
}

/// What drifts about in it.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Bits {
    Sparks,
    Flakes,
    Arcs,
    Bubbles,
    Smoke,
    Rays,
    Pluses,
    Shards,
    Leaves,
    Rings,
}

pub(crate) fn look(name: &str) -> Look {
    let c = Color32::from_rgb;
    let l = |core, main, deep, light, bits| Look { core, main, deep, light, bits };
    match name {
        "fire" => l(c(255, 236, 170), c(255, 128, 26), c(150, 26, 8), true, Bits::Sparks),
        "cold" => l(c(240, 252, 255), c(120, 200, 255), c(36, 84, 170), true, Bits::Flakes),
        "lightning" => l(c(244, 248, 255), c(120, 160, 255), c(52, 48, 170), true, Bits::Arcs),
        "thunder" => l(c(236, 240, 255), c(150, 160, 200), c(70, 76, 120), true, Bits::Rings),
        "acid" => l(c(240, 255, 150), c(150, 220, 30), c(50, 96, 10), false, Bits::Bubbles),
        "poison" => l(c(200, 240, 120), c(96, 160, 50), c(34, 70, 26), false, Bits::Bubbles),
        "radiant" => l(c(255, 252, 226), c(255, 214, 92), c(170, 110, 20), true, Bits::Rays),
        "necrotic" => l(c(170, 120, 190), c(84, 34, 104), c(20, 8, 28), false, Bits::Smoke),
        "psychic" => l(c(255, 220, 250), c(226, 90, 200), c(96, 24, 110), true, Bits::Rings),
        "force" => l(c(240, 232, 255), c(160, 120, 255), c(70, 40, 160), true, Bits::Sparks),
        "steel" => l(c(250, 250, 250), c(176, 180, 190), c(80, 82, 92), false, Bits::Shards),
        "healing" => l(c(240, 255, 220), c(110, 230, 140), c(24, 110, 60), true, Bits::Pluses),
        "ward" => l(c(236, 246, 255), c(120, 190, 240), c(40, 84, 150), true, Bits::Rings),
        "charm" => l(c(255, 232, 244), c(255, 130, 180), c(140, 40, 90), true, Bits::Sparks),
        "illusion" => l(c(240, 224, 255), c(170, 110, 230), c(60, 50, 140), true, Bits::Smoke),
        "nature" => l(c(220, 240, 150), c(96, 164, 60), c(34, 78, 28), false, Bits::Leaves),
        "mist" => l(c(236, 240, 244), c(190, 198, 206), c(120, 128, 138), false, Bits::Smoke),
        "web" => l(c(255, 255, 255), c(222, 224, 226), c(150, 152, 158), false, Bits::Smoke),
        "dark" => l(c(62, 54, 84), c(24, 20, 36), c(4, 3, 8), false, Bits::Smoke),
        "water" => l(c(226, 246, 255), c(64, 140, 214), c(16, 58, 120), false, Bits::Bubbles),
        "wind" => l(c(255, 255, 255), c(196, 216, 226), c(120, 146, 162), false, Bits::Smoke),
        "stone" => l(c(206, 200, 190), c(142, 134, 124), c(70, 64, 58), false, Bits::Shards),
        _ => l(c(230, 246, 255), c(90, 200, 220), c(24, 80, 120), true, Bits::Sparks),
    }
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let m = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t) as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

impl Look {
    /// The colour at `heat` (0 = edge, 1 = heart) covering `a` of what is under it.
    pub(crate) fn at(&self, heat: f32, a: f32) -> Color32 {
        let c = if heat < 0.5 { mix(self.deep, self.main, heat * 2.0) } else { mix(self.main, self.core, heat * 2.0 - 1.0) };
        self.ink(c, a)
    }
    /// Light adds to what is under it and still hides a little of it.
    fn ink(&self, c: Color32, a: f32) -> Color32 {
        let a = a.clamp(0.0, 1.0);
        let c = alpha(c, a);
        if self.light {
            Color32::from_rgba_premultiplied(c.r(), c.g(), c.b(), (a * 150.0) as u8)
        } else {
            c
        }
    }
}

// ---- shapes ----------------------------------------------------------------

pub(crate) fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Soft noise, 0 to 1.
pub(crate) fn noise(x: f32, y: f32, salt: u32) -> f32 {
    let (ix, iy) = (x.floor(), y.floor());
    let (fx, fy) = (smooth(x - ix), smooth(y - iy));
    let h = |dx: i32, dy: i32| hash01(ix as i32 + dx, iy as i32 + dy, salt);
    let top = h(0, 0) + (h(1, 0) - h(0, 0)) * fx;
    let low = h(0, 1) + (h(1, 1) - h(0, 1)) * fx;
    top + (low - top) * fy
}

/// A round glow, fading to nothing at its rim.
pub(crate) fn glow(p: &Painter, c: Pos2, r: f32, colour: Color32) {
    if r < 0.5 {
        return;
    }
    let mut m = Mesh::default();
    m.colored_vertex(c, colour);
    let n = 24u32;
    for i in 0..=n {
        let a = i as f32 / n as f32 * std::f32::consts::TAU;
        m.colored_vertex(c + vec2(a.cos(), a.sin()) * r, Color32::TRANSPARENT);
        if i > 0 {
            m.add_triangle(0, i, i + 1);
        }
    }
    p.add(Shape::mesh(m));
}

/// A line of forked light from `a` to `b`; `salt` picks its course.
fn arc(p: &Painter, a: Pos2, b: Pos2, width: f32, l: &Look, strength: f32, salt: u32) {
    let d = b - a;
    let len = d.length();
    if len < 2.0 {
        return;
    }
    let side = vec2(-d.y, d.x) / len;
    let n = ((len / (width * 5.0)) as usize).clamp(3, 24);
    let pts: Vec<Pos2> = (0..=n)
        .map(|i| {
            let t = i as f32 / n as f32;
            let off = if i == 0 || i == n { 0.0 } else { (hash01(i as i32, salt as i32, 11) - 0.5) * (len * 0.14).min(width * 9.0) };
            a + d * t + side * off
        })
        .collect();
    p.add(Shape::line(pts.clone(), Stroke::new(width * 3.0, l.ink(l.main, strength * 0.35))));
    p.add(Shape::line(pts, Stroke::new(width, l.ink(l.core, strength))));
}

/// One small drifting bit. `life` runs 0 to 1.
pub(crate) fn bit(p: &Painter, c: Pos2, s: f32, l: &Look, life: f32, salt: i32, strength: f32) {
    let r = |n: u32| hash01(salt, n as i32, 77);
    let fade = (1.0 - life).min(life * 5.0).clamp(0.0, 1.0) * strength;
    let up = life * s;
    match l.bits {
        Bits::Sparks => {
            let at = c + vec2((r(1) - 0.5) * s * 0.4 * life, -up * (0.4 + r(2) * 0.7));
            p.circle_filled(at, (s * (0.04 + 0.05 * r(3)) * (1.0 - life * 0.6)).max(0.8), l.at(1.0 - life * 0.7, fade));
        }
        Bits::Flakes => {
            let at = c + vec2((life * 5.0 + r(1) * 6.0).sin() * s * 0.12, up * 0.35);
            let (k, turn) = (s * (0.07 + 0.06 * r(2)), r(3) * 3.0 + life * 2.0);
            for i in 0..3 {
                let a = turn + i as f32 * std::f32::consts::PI / 3.0;
                let v = vec2(a.cos(), a.sin()) * k;
                p.line_segment([at - v, at + v], Stroke::new((s * 0.02).max(1.0), l.at(1.0, fade)));
            }
        }
        Bits::Arcs => {
            // a short fork, its course changed a few times as it lives
            let a = r(1) * std::f32::consts::TAU;
            let v = vec2(a.cos(), a.sin()) * s * (0.4 + 0.5 * r(2));
            arc(p, c - v * 0.5, c + v * 0.5, (s * 0.025).max(0.8), l, fade, (salt as u32).wrapping_add((life * 4.0) as u32));
        }
        Bits::Bubbles => {
            let at = c + vec2((life * 4.0 + r(1) * 6.0).sin() * s * 0.08, -up * 0.5);
            let k = s * (0.05 + 0.09 * r(2)) * (0.5 + life * 0.6);
            p.circle_filled(at, k, l.at(0.6, fade * 0.35));
            p.circle_stroke(at, k, Stroke::new((s * 0.02).max(0.8), l.at(0.9, fade)));
        }
        Bits::Smoke => {
            let at = c + vec2((r(1) - 0.5) * s * 0.8 * life, -up * (0.2 + r(2) * 0.4));
            glow(p, at, s * (0.35 + 0.5 * life), l.at(0.2 + 0.6 * r(3), fade * 0.5));
        }
        Bits::Rays => {
            let h = s * (0.5 + 0.6 * r(1)) * smooth(life * 2.5);
            let w = s * 0.05;
            let mut m = Mesh::default();
            let col = l.at(0.8, fade * 0.8);
            for (v, c2) in [(c + vec2(-w, 0.0), col), (c + vec2(w, 0.0), col), (c + vec2(w * 1.6, -h), Color32::TRANSPARENT), (c + vec2(-w * 1.6, -h), Color32::TRANSPARENT)] {
                m.colored_vertex(v, c2);
            }
            m.add_triangle(0, 1, 2);
            m.add_triangle(0, 2, 3);
            p.add(Shape::mesh(m));
        }
        Bits::Pluses => {
            let at = c + vec2(0.0, -up * 0.8);
            let k = s * (0.06 + 0.06 * r(2));
            let st = Stroke::new((k * 0.6).max(1.2), l.at(0.85, fade));
            p.line_segment([at - vec2(k, 0.0), at + vec2(k, 0.0)], st);
            p.line_segment([at - vec2(0.0, k), at + vec2(0.0, k)], st);
        }
        Bits::Shards => {
            let a = r(1) * std::f32::consts::TAU;
            let dir = vec2(a.cos(), a.sin());
            let at = c + dir * s * 0.5 * life;
            p.line_segment([at, at + dir * s * 0.22], Stroke::new((s * 0.05).max(1.0), l.at(0.9, fade)));
        }
        Bits::Leaves => {
            let a = r(1) * 6.0 + life * 4.0;
            let at = c + vec2(a.cos(), a.sin()) * s * 0.35 * life;
            let (f, g) = (vec2(a.cos(), a.sin()) * s * 0.12, vec2(-a.sin(), a.cos()) * s * 0.05);
            p.add(Shape::convex_polygon(vec![at - f, at + g, at + f, at - g], l.at(0.3 + 0.5 * r(2), fade), Stroke::NONE));
        }
        Bits::Rings => {
            p.circle_stroke(c, s * (0.1 + 0.5 * life), Stroke::new((s * 0.03).max(1.0), l.at(0.8, fade * 0.6)));
        }
    }
}

/// A picture `side` wide around `c`, turned so its right side points along `angle`.
fn sprite(p: &Painter, pic: Picture, c: Pos2, side: f32, angle: f32, a: f32) {
    let h = vec2(side, side * pic.1.y / pic.1.x.max(1.0)) / 2.0;
    let (sin, cos) = angle.sin_cos();
    let mut m = Mesh::with_texture(pic.0);
    for (x, y, u, v) in [(-h.x, -h.y, 0.0, 0.0), (h.x, -h.y, 1.0, 0.0), (h.x, h.y, 1.0, 1.0), (-h.x, h.y, 0.0, 1.0)] {
        m.vertices.push(egui::epaint::Vertex { pos: c + vec2(x * cos - y * sin, x * sin + y * cos), uv: pos2(u, v), color: Color32::from_white_alpha((a.clamp(0.0, 1.0) * 255.0) as u8) });
    }
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(Shape::mesh(m));
}

// ---- one spell -------------------------------------------------------------

pub(crate) struct Stage<'a> {
    pub(crate) p: &'a Painter,
    pub(crate) rect: Rect,
    pub(crate) cam: &'a Camera,
    pub(crate) look: Look,
    /// Used as the bolt or the blast.
    pub(crate) art: Option<Picture>,
    pub(crate) salt: i32,
}

impl Stage<'_> {
    pub(crate) fn pos(&self, at: (f32, f32)) -> Pos2 {
        self.cam.to_screen(self.rect, at.0, at.1)
    }

    /// Flying from `a` to `b`, `t` from 0 to 1.
    fn bolt(&self, a: (f32, f32), b: (f32, f32), t: f32, small: bool) {
        let (pa, pb) = (self.pos(a), self.pos(b));
        let s = self.cam.zoom;
        let d = pb - pa;
        let angle = d.y.atan2(d.x);
        if self.art.is_none() && self.look.bits == Bits::Arcs && !small {
            // lightning doesn't fly: it is there, then gone
            arc(self.p, pa, pa + d * smooth(t * 4.0), (s * 0.06).max(1.5), &self.look, 1.0 - t * 0.5, self.salt as u32 + (t * 5.0) as u32);
            return;
        }
        let head = pa + d * t;
        if let Some(pic) = self.art {
            sprite(self.p, pic, head, s * 1.2, angle, 1.0);
            return;
        }
        let k = if small { 0.6 } else { 1.0 };
        // a tail of fading light behind the head
        for i in (0..10).rev() {
            let back = t - i as f32 * 0.035;
            if back > 0.0 {
                let f = 1.0 - i as f32 / 10.0;
                let wob = vec2(-d.y, d.x).normalized() * (back * 30.0 + self.salt as f32).sin() * s * 0.04;
                glow(self.p, pa + d * back + wob, s * (0.14 + 0.26 * f) * k, self.look.at(f, 0.75 * f));
            }
        }
        self.p.circle_filled(head, (s * 0.12 * k).max(2.0), self.look.at(1.0, 1.0));
    }

    /// It lands on a creature, `t` from 0 to 1.
    fn impact(&self, h: &EffectHit, t: f32) {
        let s = self.cam.zoom;
        let c = self.pos((h.x, h.y));
        let r = s * h.size.max(1.0);
        let fade = 1.0 - smooth(t);
        if let Some(pic) = self.art {
            sprite(self.p, pic, c, r * (1.2 + 0.6 * smooth(t)), 0.0, fade);
        }
        glow(self.p, c, r * (0.5 + 0.6 * smooth(t * 2.0)), self.look.at(0.75, fade * 0.8));
        self.p.circle_stroke(c, r * (0.3 + 0.6 * smooth(t)), Stroke::new((s * 0.06).max(1.0), self.look.at(0.9, fade * 0.8)));
        for i in 0..10 {
            let a = (i as f32 + hash01(i, self.salt, 5)) / 10.0 * std::f32::consts::TAU;
            let off = vec2(a.cos(), a.sin()) * r * (0.15 + 0.45 * smooth(t * 1.5));
            bit(self.p, c + off, s, &self.look, t, self.salt + i, 1.0);
        }
    }

    /// A glow on a creature that nothing flew to: healing, a blessing.
    fn bless(&self, h: &EffectHit, t: f32) {
        let s = self.cam.zoom;
        let c = self.pos((h.x, h.y));
        let r = s * h.size.max(1.0) / 2.0;
        let a = (1.0 - smooth((t - 0.6) / 0.4)) * smooth(t * 5.0);
        if let Some(pic) = self.art {
            sprite(self.p, pic, c, r * 2.4, 0.0, a);
        }
        glow(self.p, c, r * 1.7, self.look.at(0.6, a * 0.6));
        for k in 0..2 {
            // rings that rise about them
            let u = (t * 1.4 + k as f32 * 0.5).fract();
            self.p.circle_stroke(c + vec2(0.0, (0.5 - u) * r * 0.8), r * (1.15 - u * 0.25), Stroke::new((s * 0.04).max(1.0), self.look.at(0.8, a * (1.0 - u))));
        }
        for i in 0..8 {
            let u = t * 1.3 - i as f32 * 0.06;
            if (0.0..1.0).contains(&u) {
                let off = vec2((hash01(i, self.salt, 1) - 0.5) * 2.0, (hash01(i, self.salt, 2) - 0.3) * 1.2) * r;
                bit(self.p, c + off, s, &self.look, u, self.salt + i, a);
            }
        }
    }

    /// An area filling from where it starts, `t` from 0 to 1.
    fn fill(&self, cells: &[Pos], origin: (f32, f32), t: f32, time: f64) {
        let s = self.cam.zoom;
        let set: HashSet<(i32, i32)> = cells.iter().map(|c| (c.x, c.y)).collect();
        let far = cells.iter().map(|c| (c.x as f32 + 0.5 - origin.0).hypot(c.y as f32 + 0.5 - origin.1)).fold(0.0, f32::max) + 1.0;
        let front = far * smooth(t / 0.4) * 1.15;
        let fade = 1.0 - smooth((t - 0.55) / 0.45);
        let (x0, y0) = self.cam.to_cell(self.rect, self.rect.min);
        let (x1, y1) = self.cam.to_cell(self.rect, self.rect.max);
        let shown: Vec<&Pos> = cells.iter().filter(|c| c.x >= x0 && c.x <= x1 && c.y >= y0 && c.y <= y1).collect();
        // how much of it is at a point: in its squares (soft at the rim) and reached
        let there = |x: f32, y: f32| -> f32 {
            let inside = [(-0.22, -0.22), (0.22, -0.22), (-0.22, 0.22), (0.22, 0.22)].iter().filter(|(dx, dy)| set.contains(&((x + dx).floor() as i32, (y + dy).floor() as i32))).count() as f32 / 4.0;
            inside * smooth((front - (x - origin.0).hypot(y - origin.1)) / 0.9)
        };
        if let Some(pic) = self.art {
            // the picture laid over the whole area, seen where the area is
            let (lx, hx) = (cells.iter().map(|c| c.x).min().unwrap_or(0) as f32, cells.iter().map(|c| c.x).max().unwrap_or(0) as f32 + 1.0);
            let (ly, hy) = (cells.iter().map(|c| c.y).min().unwrap_or(0) as f32, cells.iter().map(|c| c.y).max().unwrap_or(0) as f32 + 1.0);
            // a burst keeps its shape where walls or sight cut part of it off
            let burst = set.contains(&(origin.0.floor() as i32, origin.1.floor() as i32));
            let (lx, hx, ly, hy) = if burst { (origin.0 - far, origin.0 + far, origin.1 - far, origin.1 + far) } else { (lx, hx, ly, hy) };
            let mut m = Mesh::with_texture(pic.0);
            self.quads(&shown, 2, |x, y| {
                let a = there(x, y) * fade;
                (pos2((x - lx) / (hx - lx), (y - ly) / (hy - ly)), Color32::from_white_alpha((a * 235.0) as u8))
            }, &mut m);
            self.p.add(Shape::mesh(m));
        } else {
            let n = if s >= 22.0 && shown.len() <= 150 { 3 } else if shown.len() <= 500 { 2 } else { 1 };
            let time = time as f32;
            let mut m = Mesh::default();
            self.quads(&shown, n, |x, y| {
                let d = (x - origin.0).hypot(y - origin.1);
                let churn = noise(x * 1.7 + time * 0.9, y * 1.7 - time * 1.6, 3) * 0.6 + noise(x * 3.9 - time * 1.4, y * 3.9 - time * 2.2, 9) * 0.4;
                let edge = (1.0 - ((front - d) / 1.6).abs()).max(0.0); // hottest where it is spreading
                let heat = (churn * 0.95 + edge * 0.5 - t * 0.35 + (1.0 - d / far) * 0.2).clamp(0.0, 1.0);
                (pos2(0.0, 0.0), self.look.at(heat, there(x, y) * fade * (0.5 + 0.45 * churn)))
            }, &mut m);
            for v in &mut m.vertices {
                v.uv = egui::epaint::WHITE_UV;
            }
            self.p.add(Shape::mesh(m));
        }
        // bits here and there, each from when the front reaches it
        let every = (shown.len() / 70).max(1);
        for (i, c) in shown.iter().enumerate().filter(|(i, _)| i % every == 0) {
            let salt = self.salt.wrapping_add(c.x * 31 + c.y * 57);
            let (jx, jy) = (hash01(c.x, c.y, 21), hash01(c.x, c.y, 22));
            let at = (c.x as f32 + jx, c.y as f32 + jy);
            let born = 0.4 * ((at.0 - origin.0).hypot(at.1 - origin.1) / far) + 0.25 * hash01(i as i32, salt, 4);
            let life = (t - born) / 0.45;
            if (0.0..1.0).contains(&life) {
                bit(self.p, self.pos(at), s, &self.look, life, salt, fade);
            }
        }
        if self.look.bits == Bits::Arcs && self.art.is_none() {
            // a few long forks from where it started
            for i in 0..3 {
                let c = cells[(hash01(i, self.salt, 31) * (cells.len() - 1) as f32) as usize];
                let to = (c.x as f32 + 0.5, c.y as f32 + 0.5);
                if (to.0 - origin.0).hypot(to.1 - origin.1) < front {
                    arc(self.p, self.pos(origin), self.pos(to), (s * 0.045).max(1.2), &self.look, fade * 0.9, self.salt as u32 + i as u32 * 7 + (t * 6.0) as u32);
                }
            }
        }
    }

    /// Each square cut `n` × `n`, every corner coloured by `f(x, y)` (in squares).
    pub(crate) fn quads(&self, cells: &[&Pos], n: u32, f: impl Fn(f32, f32) -> (Pos2, Color32), m: &mut Mesh) {
        let k = 1.0 / n as f32;
        for c in cells {
            for j in 0..n {
                for i in 0..n {
                    let (x, y) = (c.x as f32 + i as f32 * k, c.y as f32 + j as f32 * k);
                    let base = m.vertices.len() as u32;
                    for (px, py) in [(x, y), (x + k, y), (x + k, y + k), (x, y + k)] {
                        let (uv, color) = f(px, py);
                        m.vertices.push(egui::epaint::Vertex { pos: self.pos((px, py)), uv, color });
                    }
                    m.add_triangle(base, base + 1, base + 2);
                    m.add_triangle(base, base + 2, base + 3);
                }
            }
        }
    }

    /// The spell's card, held up over its caster.
    fn card(&self, pic: Picture, at: (f32, f32), t: f32) {
        let h = (self.rect.height() * 0.6).clamp(120.0, 420.0);
        let w = h * pic.1.x / pic.1.y.max(1.0);
        let open = smooth(t / 0.3); // turns over as it comes up
        let a = smooth(t / 0.15) * (1.0 - smooth((t - CARD_TIME + 0.4) / 0.4));
        let c = self.pos(at) + vec2(0.0, -h / 2.0 - self.cam.zoom * 0.7);
        let room = self.rect.shrink(6.0);
        let c = pos2(c.x.clamp(room.left() + w / 2.0, (room.right() - w / 2.0).max(room.left() + w / 2.0)), c.y.clamp(room.top() + h / 2.0, (room.bottom() - h / 2.0).max(room.top() + h / 2.0)));
        let r = Rect::from_center_size(c, vec2(w * open.max(0.02), h));
        self.p.rect_filled(r.translate(vec2(3.0, 4.0)), 4.0, Color32::from_black_alpha((a * 110.0) as u8));
        self.p.image(pic.0, r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::from_white_alpha((a * 255.0) as u8));
        self.p.rect_stroke(r, 2.0, Stroke::new(1.5_f32, self.look.at(0.8, a)), egui::StrokeKind::Outside);
    }
}

/// A tall picture is a spell card, with its rules on it.
fn is_card(pic: Picture) -> bool {
    pic.1.y > pic.1.x * 1.2
}

/// Draws one spell `t` seconds in; false when it is over.
fn play(p: &Painter, rect: Rect, cam: &Camera, fx: &SpellEffect, pic: Option<Picture>, t: f32, time: f64) -> bool {
    let card = pic.filter(|q| is_card(*q)).zip(fx.from);
    let s = Stage { p, rect, cam, look: look(&fx.look), art: pic.filter(|q| !is_card(*q)), salt: (fx.seq % 9973) as i32 };
    let mut going = false;
    let u = t - if card.is_some() { CARD_LEAD } else { 0.0 };
    if u >= 0.0 {
        let flight = |a: (f32, f32), b: (f32, f32)| ((b.0 - a.0).hypot(b.1 - a.1) / 26.0).clamp(0.18, 0.7);
        if !fx.cells.is_empty() {
            // a streak to where it bursts, unless it starts at its caster
            let fly = fx.from.filter(|a| (a.0 - fx.origin.0).hypot(a.1 - fx.origin.1) > 1.2).map(|a| (a, flight(a, fx.origin)));
            let lead = fly.map(|f| f.1).unwrap_or(0.0);
            if let Some((a, dur)) = fly.filter(|f| u < f.1) {
                s.bolt(a, fx.origin, u / dur, true);
            }
            let k = (u - lead) / 1.6;
            if (0.0..1.0).contains(&k) {
                s.fill(&fx.cells, fx.origin, k, time);
            }
            going |= k < 1.0;
        } else if fx.hits.is_empty() {
            // on nobody in particular: a glow on who cast it
            if let Some(a) = fx.from {
                s.bless(&EffectHit { x: a.0, y: a.1, size: 1.0, missed: false }, (u / 1.3).min(1.0));
                going |= u < 1.3;
            }
        }
        for (i, h) in fx.hits.iter().enumerate().filter(|_| fx.cells.is_empty()) {
            let u = u - i as f32 * 0.12;
            if u < 0.0 {
                going = true;
                continue;
            }
            if fx.touch {
                s.bless(h, (u / 1.3).min(1.0));
                going |= u < 1.3;
                continue;
            }
            let Some(a) = fx.from else {
                // nobody saw where it came from
                if !h.missed {
                    s.impact(h, (u / 0.7).min(1.0));
                }
                going |= u < 0.7;
                continue;
            };
            // a miss goes by, a little to the side
            let d = (h.x - a.0, h.y - a.1);
            let len = d.0.hypot(d.1).max(0.1);
            let to = if h.missed {
                let wide = h.size * 0.5 + 0.35;
                (h.x + d.0 / len * 1.2 - d.1 / len * wide, h.y + d.1 / len * 1.2 + d.0 / len * wide)
            } else {
                (h.x, h.y)
            };
            let dur = flight(a, to);
            if u < dur {
                s.bolt(a, to, u / dur, false);
                going = true;
            } else if !h.missed && u < dur + 0.7 {
                s.impact(h, (u - dur) / 0.7);
                going = true;
            }
        }
    } else {
        going = true;
    }
    if let Some((pic, at)) = card.filter(|_| t < CARD_TIME) {
        s.card(pic, at, t);
        going = true;
    }
    going
}

/// A spell playing over and over on a small piece of floor, for the spell
/// editor: cast from the left, and left lying when it stays.
pub fn preview(painter: &Painter, rect: Rect, spell: &Spell, time: f64) {
    const W: i32 = 13;
    const H: i32 = 7;
    let p = painter.with_clip_rect(rect);
    let cam = Camera { center: vec2(W as f32 / 2.0, H as f32 / 2.0), zoom: (rect.width() / W as f32).min(rect.height() / H as f32), ..Default::default() };
    p.rect_filled(rect, 4.0, Color32::from_rgb(58, 56, 54));
    for x in -20..W + 20 {
        for y in -2..H + 2 {
            let r = Rect::from_min_size(cam.to_screen(rect, x as f32, y as f32), Vec2::splat(cam.zoom)).shrink(0.5);
            p.rect_filled(r, 0.0, Color32::from_gray(66 + (hash01(x, y, 3) * 10.0) as u8));
        }
    }
    // an area small enough to fit
    let mut s = spell.clone();
    if let Some(a) = &mut s.area {
        a.size = a.size.min(match a.shape.as_str() {
            "line" if !spellfx::starts_at_caster(spell) => 30,
            "line" | "cone" => 40,
            "cube" => 25,
            _ => 15,
        });
    }
    let own = spellfx::starts_at_caster(&s);
    let caster = Pos::new(if own && !spellfx::turns(&s) { W / 2 } else { 1 }, H / 2);
    let stand = spellfx::Stand { pos: caster, side: 1 };
    let aim = spellfx::Aim { x: 8, y: H / 2, angle: if own { 0.0 } else { std::f32::consts::FRAC_PI_2 }, way: 0 };
    let placed = spellfx::place(&s, stand, &aim, &MapState::new("", W as u32, H as u32), DistanceRule::Chebyshev).unwrap_or_default();
    let harmful = s.attack || !s.damage.is_empty() || !s.save.is_empty();
    let foe = (10.5, H as f32 / 2.0);
    let lasts = spellfx::stays(&s);
    let turn = if lasts { 7.0 } else { 3.2 };
    let t = (time % turn) as f32;
    let look_name = spellfx::look_of(&s);
    let fx = SpellEffect {
        seq: (time / turn) as u64 + 1,
        look: look_name.into(),
        from: Some(stand.centre()),
        touch: !harmful || s.range.trim().eq_ignore_ascii_case("touch"),
        hits: if placed.cells.is_empty() { vec![EffectHit { x: foe.0, y: foe.1, size: 1.0, missed: false }] } else { Vec::new() },
        cells: placed.cells.clone(),
        origin: placed.origin,
        ..Default::default()
    };
    if lasts {
        let there = smooth((t - 0.9) / 0.9) * (1.0 - smooth((t - turn as f32 + 0.7) / 0.6));
        let stage = Stage { p: &p, rect, cam: &cam, look: look(look_name), art: None, salt: 7 };
        crate::lasting::paint(&stage, look_name, &placed.cells, placed.origin, there, time);
    }
    for (at, c) in [(stand.centre(), Color32::from_rgb(90, 150, 230)), (foe, Color32::from_rgb(200, 80, 70))] {
        let c0 = cam.to_screen(rect, at.0, at.1);
        p.circle_filled(c0, cam.zoom * 0.36, c);
        p.circle_stroke(c0, cam.zoom * 0.36, Stroke::new(1.5_f32, Color32::from_gray(20)));
    }
    play(&p, rect, &cam, &fx, None, t, time);
}

/// Every spell going off now, over the tokens.
pub(crate) fn draw_all(p: &Painter, rect: Rect, cam: &Camera, anim: &mut Anim, time: f64, opts: &DrawOpts) {
    if anim.spells.is_empty() {
        return;
    }
    let mut list = std::mem::take(&mut anim.spells);
    if anim.no_spells {
        return;
    }
    list.retain_mut(|s| {
        let pic = opts.spell_pictures.and_then(|m| m.get(&s.fx.spell)).copied();
        let start = match s.start {
            Some(t) => t,
            None if time - s.got > WAIT => return false,
            // its picture is on its way (None: there is none to wait for)
            None if s.fx.picture && opts.spell_pictures.is_some() && pic.is_none() && time - s.got < PICTURE_WAIT => return true,
            None => {
                s.pic = pic.flatten();
                *s.start.insert(time)
            }
        };
        play(p, rect, cam, &s.fx, s.pic, (time - start) as f32, time)
    });
    anim.spells = list;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_look_plays_to_its_end_once() {
        let ctx = egui::Context::default();
        let _ = ctx.run(Default::default(), |ctx| {
            let p = ctx.layer_painter(egui::LayerId::background());
            let rect = Rect::from_min_size(Pos2::ZERO, vec2(600.0, 400.0));
            let cam = Camera::default();
            let hit = |missed| EffectHit { x: 9.5, y: 3.5, size: 1.0, missed };
            let cells: Vec<Pos> = (5..9).flat_map(|x| (2..6).map(move |y| Pos::new(x, y))).collect();
            let pics = [None, Some((TextureId::default(), vec2(100.0, 100.0))), Some((TextureId::default(), vec2(100.0, 170.0)))];
            for look in dnd_core::spellfx::LOOKS {
                for pic in pics {
                    for fx in [
                        SpellEffect { from: Some((1.5, 3.5)), hits: vec![hit(false), hit(true)], ..Default::default() },
                        SpellEffect { from: Some((1.5, 3.5)), hits: vec![hit(false)], touch: true, ..Default::default() },
                        SpellEffect { from: Some((1.5, 3.5)), cells: cells.clone(), origin: (7.0, 4.0), ..Default::default() },
                        SpellEffect { from: None, hits: vec![hit(false)], cells: cells.clone(), origin: (7.0, 4.0), ..Default::default() },
                        SpellEffect { from: None, hits: vec![hit(false)], ..Default::default() },
                    ] {
                        let fx = SpellEffect { look: look.into(), spell: "s".into(), seq: 5, ..fx };
                        let mut anim = Anim::default();
                        let pictures = [("s".to_string(), pic)].into_iter().collect();
                        let opts = DrawOpts { spell_pictures: Some(&pictures), ..Default::default() };
                        anim.take_spells(std::slice::from_ref(&fx), 10.0);
                        for i in 0..150 {
                            // the same view is drawn many times over
                            anim.take_spells(std::slice::from_ref(&fx), 10.0);
                            draw_all(&p, rect, &cam, &mut anim, 10.0 + i as f64 * 0.033, &opts);
                        }
                        assert!(anim.spells.is_empty(), "{look} goes on and on");
                    }
                }
            }
        });
    }

    #[test]
    fn a_spell_waits_for_the_map_but_not_for_ever() {
        let ctx = egui::Context::default();
        let _ = ctx.run(Default::default(), |ctx| {
            let p = ctx.layer_painter(egui::LayerId::background());
            let rect = Rect::from_min_size(Pos2::ZERO, vec2(600.0, 400.0));
            let fx = SpellEffect { look: "fire".into(), seq: 1, from: Some((1.0, 1.0)), ..Default::default() };
            for (late, plays) in [(3.0, true), (20.0, false)] {
                let mut anim = Anim::default();
                anim.take_spells(std::slice::from_ref(&fx), 0.0);
                draw_all(&p, rect, &Camera::default(), &mut anim, late, &DrawOpts::default());
                assert_eq!(!anim.spells.is_empty(), plays);
            }
        });
    }
}
