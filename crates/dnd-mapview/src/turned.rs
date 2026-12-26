//! Turning a finished picture by quarter turns, for a screen that lies flat
//! or hangs on its side. The map is drawn as ever into a rectangle, then
//! its shapes are turned about the middle; touches are turned back.

use egui::epaint::{ClippedShape, Shape};
use egui::{Pos2, Rect, Vec2};
use std::sync::Arc;

/// A distance turned clockwise by quarter turns.
pub fn turn_vec(v: Vec2, quarters: u8) -> Vec2 {
    match quarters % 4 {
        1 => Vec2::new(-v.y, v.x),
        2 => -v,
        3 => Vec2::new(v.y, -v.x),
        _ => v,
    }
}

pub fn turn_pos(p: Pos2, about: Pos2, quarters: u8) -> Pos2 {
    about + turn_vec(p - about, quarters)
}

/// A point on the turned screen, back where it is in the picture as drawn.
pub fn back(p: Pos2, about: Pos2, quarters: u8) -> Pos2 {
    turn_pos(p, about, 4 - quarters % 4)
}

fn turn_rect(r: Rect, about: Pos2, q: u8) -> Rect {
    Rect::from_two_pos(turn_pos(r.min, about, q), turn_pos(r.max, about, q))
}

/// The rectangle to draw into so that, turned, it fills `screen`.
pub fn canvas(screen: Rect, quarters: u8) -> Rect {
    let size = if quarters % 2 == 1 { screen.size().yx() } else { screen.size() };
    Rect::from_center_size(screen.center(), size)
}

fn turn_shape(s: &mut Shape, about: Pos2, q: u8) {
    let at = |p: &mut Pos2| *p = turn_pos(*p, about, q);
    match s {
        Shape::Noop | Shape::Callback(_) => {}
        Shape::Vec(v) => v.iter_mut().for_each(|s| turn_shape(s, about, q)),
        Shape::Circle(c) => at(&mut c.center),
        Shape::Ellipse(e) => {
            at(&mut e.center);
            if q % 2 == 1 {
                e.radius = e.radius.yx();
            }
        }
        Shape::LineSegment { points, .. } => points.iter_mut().for_each(at),
        Shape::Path(p) => p.points.iter_mut().for_each(at),
        Shape::QuadraticBezier(b) => b.points.iter_mut().for_each(at),
        Shape::CubicBezier(b) => b.points.iter_mut().for_each(at),
        Shape::Mesh(m) => Arc::make_mut(m).vertices.iter_mut().for_each(|v| at(&mut v.pos)),
        Shape::Text(t) => {
            at(&mut t.pos);
            t.angle += q as f32 * std::f32::consts::FRAC_PI_2;
        }
        Shape::Rect(r) => {
            r.rect = turn_rect(r.rect, about, q);
            for _ in 0..q {
                let c = r.corner_radius;
                (r.corner_radius.ne, r.corner_radius.se, r.corner_radius.sw, r.corner_radius.nw) = (c.nw, c.ne, c.se, c.sw);
            }
        }
    }
}

/// Everything painted by `paint` into `rect` of this ui's layer, turned.
pub fn painted(ui: &egui::Ui, screen: Rect, quarters: u8, paint: impl FnOnce(&egui::Painter, Rect)) {
    let q = quarters % 4;
    let layer = ui.layer_id();
    let rect = canvas(screen, q);
    let from = ui.ctx().graphics_mut(|g| g.entry(layer).next_idx().0);
    paint(&egui::Painter::new(ui.ctx().clone(), layer, rect), rect);
    if q == 0 {
        return;
    }
    ui.ctx().graphics_mut(|g| {
        let list = g.entry(layer);
        for i in from..list.next_idx().0 {
            list.mutate_shape(egui::layers::ShapeIdx(i), |s: &mut ClippedShape| {
                s.clip_rect = turn_rect(s.clip_rect, screen.center(), q);
                turn_shape(&mut s.shape, screen.center(), q);
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{pos2, vec2};

    #[test]
    fn a_turned_picture_fills_the_screen_and_touches_turn_back() {
        let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 400.0));
        for q in 0..4 {
            let r = canvas(screen, q);
            assert_eq!(turn_rect(r, screen.center(), q), screen, "{q} quarter turns");
            let p = pos2(123.0, 77.0);
            assert!((back(turn_pos(p, screen.center(), q), screen.center(), q) - p).length() < 0.01);
        }
        // one turn clockwise: the picture's top left corner is at the top right
        let r = canvas(screen, 1);
        assert_eq!(turn_pos(r.min, screen.center(), 1), screen.right_top());
        // and its shapes go with it, corners and words too
        let mut s = Shape::rect_filled(Rect::from_min_size(r.min, vec2(10.0, 20.0)), egui::CornerRadius { nw: 5, ..Default::default() }, egui::Color32::WHITE);
        turn_shape(&mut s, screen.center(), 1);
        let Shape::Rect(s) = s else { panic!() };
        assert_eq!(s.rect, Rect::from_min_max(pos2(780.0, 0.0), pos2(800.0, 10.0)));
        assert_eq!((s.corner_radius.ne, s.corner_radius.nw), (5, 0));
    }
}
