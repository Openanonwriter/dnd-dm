//! Spells that stay on the map: drifting fog, a web's strands, flames that
//! keep burning. Drawn under the tokens, with a line around the squares they
//! cover, so it is plain who stands in them. They move slowly; with spell
//! animations off they are drawn standing still.

use crate::spells::{bit, glow, look, noise, smooth, Bits, Look, Stage};
use crate::{hash01, Anim, Camera};
use dnd_core::grid::Pos;
use dnd_core::spellfx::LastingView;
use egui::{pos2, vec2, Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke};
use std::collections::HashSet;

/// One that stays, and since when it is there and since when it is over.
#[derive(Debug, Clone)]
pub(crate) struct Staying {
    v: LastingView,
    since: f64,
    gone: Option<f64>,
}

impl Staying {
    /// Seconds since it was cast, for one cast while the map was open.
    pub(crate) fn age(&self, time: f64) -> Option<f32> {
        (self.since != f64::MIN).then_some((time - self.since + COMES_AFTER) as f32)
    }
}

/// How long after it is cast it starts to show (the blast fills its squares
/// first), and how long it takes to come and to go.
const COMES_AFTER: f64 = 0.7;
const COMES: f64 = 0.9;
const GOES: f64 = 0.7;

/// How it lies there: how much of the floor it covers, how uneven that is,
/// how hot it looks and how fast it moves (squares a second).
struct Body {
    cover: f32,
    uneven: f32,
    heat: (f32, f32),
    drift: (f32, f32),
}

fn body(name: &str) -> Body {
    let b = |cover, uneven, heat, drift| Body { cover, uneven, heat, drift };
    match name {
        "fire" => b(0.95, 0.75, (-0.45, 1.05), (0.1, 1.5)),
        "mist" => b(0.78, 0.35, (0.35, 0.65), (0.22, 0.08)),
        "poison" => b(0.62, 0.45, (0.15, 0.7), (0.2, 0.12)),
        "necrotic" => b(0.62, 0.45, (0.0, 0.6), (0.15, 0.2)),
        "dark" => b(0.9, 0.12, (0.0, 0.5), (0.1, 0.06)),
        "acid" => b(0.6, 0.3, (0.2, 0.6), (0.1, 0.05)),
        "water" => b(0.66, 0.25, (0.15, 0.6), (0.35, 0.15)),
        "stone" => b(0.0, 0.0, (0.0, 0.0), (0.0, 0.0)),
        "web" => b(0.2, 0.4, (0.3, 0.5), (0.0, 0.0)),
        "nature" => b(0.3, 0.4, (0.0, 0.6), (0.0, 0.0)),
        "steel" => b(0.14, 0.5, (0.2, 0.6), (0.6, 0.3)),
        "wind" => b(0.18, 0.6, (0.2, 0.7), (1.2, 0.5)),
        _ => b(0.24, 0.55, (0.1, 0.6), (0.18, 0.2)),
    }
}

/// Its squares, as it lies there. `strength` runs 0 to 1 as it comes and goes.
pub(crate) fn paint(s: &Stage, name: &str, cells: &[Pos], origin: (f32, f32), strength: f32, time: f64) {
    if strength <= 0.0 || cells.is_empty() {
        return;
    }
    let z = s.cam.zoom;
    let time = (time % 3600.0) as f32;
    let set: HashSet<(i32, i32)> = cells.iter().map(|c| (c.x, c.y)).collect();
    let (x0, y0) = s.cam.to_cell(s.rect, s.rect.min);
    let (x1, y1) = s.cam.to_cell(s.rect, s.rect.max);
    let shown: Vec<&Pos> = cells.iter().filter(|c| c.x >= x0 && c.x <= x1 && c.y >= y0 && c.y <= y1).collect();
    let b = body(name);
    if b.cover > 0.0 {
        let n = if z >= 22.0 && shown.len() <= 120 { 3 } else if shown.len() <= 400 { 2 } else { 1 };
        let mut m = Mesh::default();
        s.quads(&shown, n, |x, y| {
            let inside = [(-0.2, -0.2), (0.2, -0.2), (-0.2, 0.2), (0.2, 0.2)].iter().filter(|(dx, dy)| set.contains(&((x + dx).floor() as i32, (y + dy).floor() as i32))).count() as f32 / 4.0;
            let (dx, dy) = (time * b.drift.0, time * b.drift.1);
            let churn = noise(x * 0.9 - dx, y * 0.9 + dy, 13) * 0.6 + noise(x * 2.3 + dx * 1.3, y * 2.3 + dy * 2.0, 29) * 0.4;
            let a = b.cover * (1.0 - b.uneven + b.uneven * churn) * inside * strength;
            (pos2(0.0, 0.0), s.look.at((b.heat.0 + (b.heat.1 - b.heat.0) * churn).clamp(0.0, 1.0), a))
        }, &mut m);
        for v in &mut m.vertices {
            v.uv = egui::epaint::WHITE_UV;
        }
        s.p.add(Shape::mesh(m));
    }
    // what it is made of
    let many = shown.len() > 260;
    match name {
        "web" => strands(s, &shown, &set, strength, (z * 0.022).max(0.8), |h| s.look.at(0.8 + 0.2 * h, 0.75 * strength)),
        "nature" => {
            strands(s, &shown, &set, strength, (z * 0.06).max(1.2), |h| s.look.at(0.15 + 0.3 * h, 0.85 * strength));
            for c in shown.iter().filter(|_| !many) {
                for k in 0..3 {
                    let h = |n: u32| hash01(c.x * 7 + k, c.y, 200 + n);
                    let sway = (time * 0.8 + h(4) * 6.0).sin() * 0.12;
                    let (a, at) = (h(1) * std::f32::consts::TAU + sway, s.pos((c.x as f32 + h(2), c.y as f32 + h(3))));
                    let (f, g) = (vec2(a.cos(), a.sin()) * z * 0.14, vec2(-a.sin(), a.cos()) * z * 0.06);
                    s.p.add(Shape::convex_polygon(vec![at - f, at + g, at + f, at - g], s.look.at(0.3 + 0.45 * h(5), 0.9 * strength), Stroke::NONE));
                }
            }
        }
        "stone" => {
            for c in &shown {
                let at = s.pos((c.x as f32, c.y as f32));
                let h = hash01(c.x, c.y, 51);
                let r = Rect::from_min_size(at, vec2(z, z)).shrink(z * 0.03);
                s.p.rect_filled(r, z * 0.12, s.look.at(0.3 + 0.3 * h, 0.92 * strength));
                let q = |n: u32| pos2(r.left() + r.width() * (0.15 + 0.7 * hash01(c.x, c.y, 60 + n)), r.top() + r.height() * (0.15 + 0.7 * hash01(c.x, c.y, 70 + n)));
                s.p.add(Shape::line(vec![q(1), q(2), q(3)], Stroke::new((z * 0.03).max(0.8), s.look.at(0.05, 0.6 * strength))));
                s.p.line_segment([r.left_top() + vec2(z * 0.1, z * 0.03), r.right_top() + vec2(-z * 0.1, z * 0.03)], Stroke::new((z * 0.05).max(1.0), s.look.at(0.85, 0.5 * strength)));
            }
        }
        "water" => {
            for c in shown.iter().filter(|c| !many || (c.x + c.y) % 3 == 0) {
                // short crests, each rolling a little and fading
                let h = hash01(c.x, c.y, 81);
                let u = (time * 0.35 + h).fract();
                let (x, y) = (c.x as f32 + u * 0.7, c.y as f32 + 0.2 + 0.6 * hash01(c.x, c.y, 82));
                let pts: Vec<Pos2> = (0..5).map(|i| s.pos((x + i as f32 * 0.09, y + (i as f32 * 1.6 + time * 2.0).sin() * 0.035))).collect();
                s.p.add(Shape::line(pts, Stroke::new((z * 0.03).max(0.8), s.look.at(0.95, (u * (1.0 - u)) * 3.2 * strength))));
            }
        }
        "wind" => {
            let round = set.contains(&(origin.0.floor() as i32, origin.1.floor() as i32)) || around(cells, origin);
            for c in shown.iter().filter(|c| !many || (c.x + c.y) % 3 == 0) {
                let (x, y) = (c.x as f32 + hash01(c.x, c.y, 91), c.y as f32 + hash01(c.x, c.y, 92));
                let d = vec2(x - origin.0, y - origin.1).normalized();
                let d = if round { vec2(-d.y, d.x) } else { d };
                let u = (time * 1.1 + hash01(c.x, c.y, 93)).fract();
                let at = vec2(x, y) + d * (u - 0.5) * 1.4;
                if set.contains(&(at.x.floor() as i32, at.y.floor() as i32)) {
                    let (from, to) = (at - d * 0.35, at + d * 0.35);
                    s.p.line_segment([s.pos((from.x, from.y)), s.pos((to.x, to.y))], Stroke::new((z * 0.035).max(1.0), s.look.at(0.95, (u * (1.0 - u)) * 3.4 * strength)));
                }
            }
        }
        "steel" => {
            for c in shown.iter().filter(|c| !many || (c.x + c.y) % 3 == 0) {
                for k in 0..2 {
                    let h = |n: u32| hash01(c.x * 5 + k, c.y, 300 + n);
                    let a = time * (1.6 + h(1)) * if h(2) > 0.5 { 1.0 } else { -1.0 } + h(3) * std::f32::consts::TAU;
                    let at = s.pos((c.x as f32 + 0.5 + (h(4) - 0.5) * 0.6, c.y as f32 + 0.5 + (h(5) - 0.5) * 0.6));
                    let (f, g) = (vec2(a.cos(), a.sin()) * z * 0.22, vec2(-a.sin(), a.cos()) * z * 0.035);
                    s.p.add(Shape::convex_polygon(vec![at - f, at + g, at + f, at - g], s.look.at(0.5 + 0.4 * h(6), 0.9 * strength), Stroke::NONE));
                }
            }
        }
        _ => {
            // sparks, bubbles, wisps: each square's come round again and again
            let every = (shown.len() / 60).max(1);
            let pace = if matches!(s.look.bits, Bits::Smoke | Bits::Rings) { 0.22 } else { 0.5 };
            for c in shown.iter().step_by(every) {
                let turn = time * pace + hash01(c.x, c.y, 41) * 9.0;
                let salt = c.x * 31 + c.y * 57 + turn as i32 * 101;
                let at = (c.x as f32 + hash01(salt, 1, 42), c.y as f32 + hash01(salt, 2, 43));
                bit(s.p, s.pos(at), z, &s.look, turn.fract(), salt, 0.85 * strength);
            }
            if name == "fire" && !many {
                for c in &shown {
                    let flick = 0.5 + 0.5 * noise(time * 2.2 + c.x as f32 * 3.1, c.y as f32 * 2.7, 47);
                    let at = s.pos((c.x as f32 + 0.5, c.y as f32 + 0.5));
                    glow(s.p, at, z * (0.45 + 0.2 * flick), s.look.at(0.62, 0.32 * flick * strength));
                }
            }
        }
    }
    // the edge of its squares
    let edge = Stroke::new((z * 0.045).clamp(1.0, 3.0), alpha_over(&s.look, 0.75 * strength));
    for c in &shown {
        let (x, y) = (c.x as f32, c.y as f32);
        for (dx, dy, a, b) in [(0, -1, (x, y), (x + 1.0, y)), (0, 1, (x, y + 1.0), (x + 1.0, y + 1.0)), (-1, 0, (x, y), (x, y + 1.0)), (1, 0, (x + 1.0, y), (x + 1.0, y + 1.0))] {
            if !set.contains(&(c.x + dx, c.y + dy)) {
                s.p.line_segment([s.pos(a), s.pos(b)], edge);
            }
        }
    }
}

/// Its colour covering what is under it, also for one made of light.
fn alpha_over(l: &Look, a: f32) -> Color32 {
    crate::alpha(l.main, a)
}

/// The point it spreads from is in the middle of its squares.
fn around(cells: &[Pos], origin: (f32, f32)) -> bool {
    let n = cells.len().max(1) as f32;
    let mid = (cells.iter().map(|c| c.x as f32 + 0.5).sum::<f32>() / n, cells.iter().map(|c| c.y as f32 + 0.5).sum::<f32>() / n);
    (mid.0 - origin.0).hypot(mid.1 - origin.1) < 1.0
}

/// A net over the squares: each side of a square has a point its strands go
/// through, so they run on from square to square.
fn strands(s: &Stage, shown: &[&Pos], set: &HashSet<(i32, i32)>, strength: f32, width: f32, colour: impl Fn(f32) -> Color32) {
    if strength <= 0.0 {
        return;
    }
    let top = |x: i32, y: i32| (x as f32 + 0.15 + 0.7 * hash01(x, y, 101), y as f32);
    let left = |x: i32, y: i32| (x as f32, y as f32 + 0.15 + 0.7 * hash01(x, y, 102));
    for c in shown {
        let (x, y) = (c.x, c.y);
        let side = [top(x, y), left(x + 1, y), top(x, y + 1), left(x, y)];
        let hub = (x as f32 + 0.3 + 0.4 * hash01(x, y, 103), y as f32 + 0.3 + 0.4 * hash01(x, y, 104));
        for (i, a) in side.iter().enumerate() {
            let h = hash01(x * 4 + i as i32, y, 105);
            s.p.line_segment([s.pos(hub), s.pos(*a)], Stroke::new(width, colour(h)));
            // a ring around the middle, hanging in a little
            let b = side[(i + 1) % 4];
            for t in [0.45, 0.8] {
                let at = |p: (f32, f32)| (hub.0 + (p.0 - hub.0) * t, hub.1 + (p.1 - hub.1) * t);
                let (p, q) = (at(*a), at(b));
                let m = ((p.0 + q.0) / 2.0 * 0.85 + hub.0 * 0.15, (p.1 + q.1) / 2.0 * 0.85 + hub.1 * 0.15);
                s.p.add(Shape::line(vec![s.pos(p), s.pos(m), s.pos(q)], Stroke::new(width * 0.7, colour(1.0 - h))));
            }
        }
        // long strands to the corners at its edge, holding it up
        if !set.contains(&(x, y - 1)) && !set.contains(&(x - 1, y)) {
            s.p.line_segment([s.pos(hub), s.pos((x as f32, y as f32))], Stroke::new(width * 1.4, colour(1.0)));
        }
    }
}

/// Every spell that stays, under the tokens. `fresh`: the map was just
/// opened, so they are there already.
pub(crate) fn draw_all(p: &Painter, rect: Rect, cam: &Camera, list: &[LastingView], anim: &mut Anim, time: f64, fresh: bool) {
    for v in list {
        match anim.staying.iter_mut().find(|s| s.v.id == v.id) {
            Some(s) => (s.v, s.gone) = (v.clone(), None),
            None => {
                let since = if fresh || anim.no_spells { f64::MIN } else { time + COMES_AFTER };
                anim.staying.push(Staying { v: v.clone(), since, gone: None });
            }
        }
    }
    let still = anim.no_spells;
    anim.staying.retain_mut(|s| {
        if s.gone.is_none() && !list.iter().any(|v| v.id == s.v.id) {
            s.gone = Some(time);
        }
        let left = s.gone.map(|g| 1.0 - (time - g) / GOES).unwrap_or(1.0);
        if left <= 0.0 || (still && s.gone.is_some()) {
            return false;
        }
        let come = if s.since == f64::MIN { 1.0 } else { ((time - s.since) / COMES) as f32 };
        let stage = Stage { p, rect, cam, look: look(&s.v.look), art: None, salt: (s.v.id % 9973) as i32 };
        paint(&stage, &s.v.look, &s.v.cells, s.v.origin, smooth(come) * smooth(left as f32), if still { 0.0 } else { time });
        true
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_stays_is_there_until_it_is_over() {
        let ctx = egui::Context::default();
        let _ = ctx.run(Default::default(), |ctx| {
            let p = ctx.layer_painter(egui::LayerId::background());
            let rect = Rect::from_min_size(Pos2::ZERO, vec2(600.0, 400.0));
            let cells: Vec<Pos> = (5..9).flat_map(|x| (2..6).map(move |y| Pos::new(x, y))).collect();
            for (i, look) in dnd_core::spellfx::LOOKS.iter().enumerate() {
                for off in [false, true] {
                    let v = LastingView { id: i as u64 + 1, look: look.to_string(), cells: cells.clone(), origin: (7.0, 4.0), ..Default::default() };
                    let mut anim = Anim { no_spells: off, ..Default::default() };
                    for t in 0..40 {
                        draw_all(&p, rect, &Camera::default(), std::slice::from_ref(&v), &mut anim, 10.0 + t as f64 * 0.1, false);
                        assert_eq!(anim.staying.len(), 1);
                    }
                    for t in 0..10 {
                        draw_all(&p, rect, &Camera::default(), &[], &mut anim, 14.0 + t as f64 * 0.1, false);
                    }
                    assert!(anim.staying.is_empty(), "{look} never goes");
                }
            }
        });
    }
}
