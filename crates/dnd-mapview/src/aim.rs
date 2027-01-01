//! Putting a spell's area on the map before it is cast, the same in both
//! apps: point at a square (or which way), see who it catches, cast.

use crate::Camera;
use dnd_core::model::{MapState, Spell};
use dnd_core::spellfx::{self, Aim, Placed, Stand};
use dnd_core::view::{MapView, TokenView};
use egui::{Color32, Painter, Rect, Stroke};

/// A spell about to be cast.
#[derive(Debug, Clone, Default)]
pub struct Aiming {
    pub spell: String,
    pub slot: u32,
    /// The level it is cast at, when `slot` counts something else (charges).
    pub level: Option<u32>,
    /// The caster's token.
    pub by: String,
    pub aim: Aim,
    /// Sent off: waiting to hear whether it was cast.
    pub sent: bool,
    /// Aimed at a grid intersection (a sphere), not a square.
    corner: bool,
    /// Turned by hand: it keeps that angle wherever it goes.
    turned: bool,
    /// Creatures in it that the caster leaves out.
    pub spared: Vec<String>,
    /// Where it lands, and what that was worked out for.
    placed: Option<Placed>,
    key: Vec<i64>,
}

fn stand(t: &TokenView) -> Stand {
    Stand { pos: dnd_core::grid::Pos::new(t.x, t.y), side: t.size.max(1) }
}

impl Aiming {
    /// Start at `target` when there is one, else a little way from the caster.
    pub fn new(spell: &Spell, slot: u32, by: &str, view: &MapView, target: Option<&str>) -> Self {
        let mut a = Aiming { spell: spell.id.clone(), slot, by: by.to_string(), corner: spellfx::at_corner(spell), ..Default::default() };
        let at = |id: &str| view.tokens.iter().find(|t| t.id == id);
        if let Some(me) = at(by) {
            // the target, else the nearest on the other side, else three squares ahead
            let foe = |t: &TokenView| (t.kind == "pc") != (me.kind == "pc");
            let near = || view.tokens.iter().filter(|t| t.id != me.id && !t.down && foe(t)).min_by_key(|t| (t.x - me.x).abs().max((t.y - me.y).abs()));
            match target.filter(|t| *t != by).and_then(at).or_else(near) {
                Some(t) => a.point(view, t.x as f32 + 0.5, t.y as f32 + 0.5),
                None => a.point(view, me.x as f32 + 3.5, me.y as f32 + 0.5),
            }
        }
        a
    }

    /// The spell as it is aimed: the effect chosen, the size of its slot.
    pub fn cast(&self, spell: &Spell) -> Spell {
        spellfx::as_aimed(spell, &self.aim, self.level.unwrap_or(self.slot))
    }

    /// Aim at a point on the map (in squares): the area is centred there, and
    /// one that starts at the caster turns that way.
    pub fn point(&mut self, view: &MapView, x: f32, y: f32) {
        // a sphere's point is the nearest corner of the grid
        (self.aim.x, self.aim.y) = if self.corner { (x.round() as i32, y.round() as i32) } else { (x.floor() as i32, y.floor() as i32) };
        self.face(view);
    }

    fn face(&mut self, view: &MapView) {
        if let Some(me) = view.tokens.iter().find(|t| t.id == self.by) {
            let (cx, cy) = stand(me).centre();
            let half = if self.corner { 0.0 } else { 0.5 };
            let (dx, dy) = (self.aim.x as f32 + half - cx, self.aim.y as f32 + half - cy);
            if dx.abs() + dy.abs() > 0.1 && !self.turned {
                self.aim.angle = dy.atan2(dx);
            }
        }
    }

    /// Turn a wall about its middle.
    pub fn turn(&mut self, degrees: f32) {
        self.turned = true;
        self.aim.angle += degrees.to_radians();
    }

    /// The squares it covers, worked out again when something moved.
    pub fn placed(&mut self, view: &MapView, spell: &Spell) -> Option<&Placed> {
        let me = stand(view.tokens.iter().find(|t| t.id == self.by)?);
        let a = &self.aim;
        let key = vec![a.x as i64, a.y as i64, a.angle.to_bits() as i64, me.pos.x as i64, me.pos.y as i64, a.way as i64, self.slot as i64, view.walls.iter().filter(|w| w.open).count() as i64, view.walls.len() as i64];
        if self.key != key {
            let mut m = MapState::new("", view.width, view.height);
            m.cells = view.cells.clone();
            m.walls = view.walls.clone();
            m.feet_per_square = view.feet_per_square;
            self.placed = spellfx::place(&self.cast(spell), me, a, &m, view.distance_rule);
            self.key = key;
        }
        self.placed.as_ref()
    }

    /// The creatures standing in it, as (id, name).
    pub fn caught(&mut self, view: &MapView, spell: &Spell) -> Vec<(String, String)> {
        let Some(p) = self.placed(view, spell) else { return Vec::new() };
        let cells: std::collections::HashSet<_> = p.cells.iter().copied().collect();
        view.tokens.iter().filter(|t| dnd_core::grid::footprint(dnd_core::grid::Pos::new(t.x, t.y), t.size).iter().any(|c| cells.contains(c))).map(|t| (t.id.clone(), t.name.clone())).collect()
    }

    /// Who it is rolled against: everyone caught who isn't spared.
    pub fn targets(&mut self, view: &MapView, spell: &Spell) -> Vec<String> {
        if !spellfx::touches_creatures(&self.cast(spell)) {
            return Vec::new();
        }
        let spared = self.spared.clone();
        self.caught(view, spell).into_iter().map(|(id, _)| id).filter(|id| !spared.contains(id)).collect()
    }

    /// Why it can't be put there: too far. `percent` stretches the range
    /// (100 for none).
    pub fn out_of_reach(&self, view: &MapView, spell: &Spell, percent: u32) -> Option<String> {
        if spellfx::starts_at_caster(spell) {
            return None;
        }
        let me = view.tokens.iter().find(|t| t.id == self.by)?;
        let d = spellfx::aim_distance(spell, stand(me), &self.aim, view.feet_per_square, view.distance_rule);
        let reach = spellfx::aim_reach(spell, percent);
        reach.judge(d).is_none().then(|| format!("{d} ft away; it reaches {}", reach.describe()))
    }

    /// Draw it over the map: its squares, its middle, and a line to its caster.
    pub fn draw(&mut self, p: &Painter, rect: Rect, cam: &Camera, view: &MapView, spell: &Spell, ok: bool) {
        let Some(me) = view.tokens.iter().find(|t| t.id == self.by).map(|t| stand(t).centre()) else { return };
        let Some(placed) = self.placed(view, spell) else { return };
        let p = p.with_clip_rect(rect);
        let colour = if ok { Color32::from_rgb(255, 170, 50) } else { Color32::from_rgb(235, 70, 60) };
        let cells: std::collections::HashSet<_> = placed.cells.iter().map(|c| (c.x, c.y)).collect();
        for &(x, y) in &cells {
            let r = Rect::from_min_max(cam.to_screen(rect, x as f32, y as f32), cam.to_screen(rect, x as f32 + 1.0, y as f32 + 1.0));
            if !r.intersects(rect) {
                continue;
            }
            p.rect_filled(r, 0.0, crate::alpha(colour, 0.24));
            // an outline round the whole of it
            let st = Stroke::new(2.0_f32, colour);
            for (dx, dy, a, b) in [(0, -1, r.left_top(), r.right_top()), (0, 1, r.left_bottom(), r.right_bottom()), (-1, 0, r.left_top(), r.left_bottom()), (1, 0, r.right_top(), r.right_bottom())] {
                if !cells.contains(&(x + dx, y + dy)) {
                    p.line_segment([a, b], st);
                }
            }
        }
        if !spellfx::starts_at_caster(spell) {
            let (a, b) = (cam.to_screen(rect, me.0, me.1), cam.to_screen(rect, placed.origin.0, placed.origin.1));
            p.extend(egui::Shape::dashed_line(&[a, b], Stroke::new(1.5_f32, colour), 7.0, 6.0));
            p.circle_stroke(b, 5.0, Stroke::new(2.0_f32, colour));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dnd_core::model::Area;

    #[test]
    fn it_catches_who_stands_in_it() {
        let tok = |id: &str, x: i32, y: i32| TokenView { id: id.into(), name: id.into(), x, y, size: 1, kind: if id == "me" { "pc" } else { "creature" }.into(), ..Default::default() };
        let view = MapView { width: 40, height: 20, feet_per_square: 5, tokens: vec![tok("me", 2, 5), tok("rat", 12, 5), tok("ogre", 14, 6), tok("far", 30, 5)], cells: vec![".".repeat(40); 20], ..Default::default() };
        let mut ball = Spell { id: "b".into(), range: "60 feet".into(), save: "dex".into(), damage: "1d6".into(), area: Some(Area { shape: "sphere".into(), size: 10, width: None }), ..Default::default() };
        // it starts on the nearest creature
        let mut a = Aiming::new(&ball, 1, "me", &view, None);
        // (a sphere: the corner of its square nearest its middle)
        assert_eq!((a.aim.x, a.aim.y), (13, 6));
        assert_eq!(a.targets(&view, &ball), ["rat", "ogre"]);
        assert_eq!(a.out_of_reach(&view, &ball, 100), None);
        a.spared.push("ogre".into());
        assert_eq!(a.targets(&view, &ball), ["rat"]);
        a.point(&view, 30.5, 5.5);
        assert!(a.out_of_reach(&view, &ball, 100).unwrap().contains("140 ft"));
        // fog does nothing to them that is rolled
        (ball.save, ball.damage) = (String::new(), String::new());
        assert!(a.targets(&view, &ball).is_empty() && a.caught(&view, &ball).len() == 1);
        // a cone turns to the point
        let cone = Spell { range: "Self (15-foot cone)".into(), save: "dex".into(), area: Some(Area { shape: "cone".into(), size: 15, width: None }), ..Default::default() };
        // a higher slot shows as large as it will be, and only once
        let wide = Spell { higher_levels: "The radius of the sphere increases by 10 feet for each slot level above 1st.".into(), level: 1, ..ball.clone() };
        let size = |slot: u32| Aiming::new(&wide, slot, "me", &view, None).placed(&view, &wide).unwrap().cells.len();
        assert!(size(1) < size(2));
        let mut b = Aiming::new(&wide, 2, "me", &view, None);
        let grown = b.cast(&wide);
        assert_eq!(b.placed(&view, &grown).unwrap().cells.len(), size(2));
        let mut c = Aiming::new(&cone, 1, "me", &view, Some("rat"));
        assert!(c.aim.angle.abs() < 0.01);
        c.point(&view, 2.5, 12.5);
        assert!(c.placed(&view, &cone).unwrap().cells.contains(&dnd_core::grid::Pos::new(2, 7)));
    }
}
