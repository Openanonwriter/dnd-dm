//! The timeline drawn as a line: events where they fall in time, to pan and
//! zoom like the Web Graph.

use crate::look as theme;
use dnd_core::setting::{Calendar, GameDate};

/// Something on the line.
pub struct Item {
    /// The day it is on (`Calendar::ordinal`).
    pub day: i64,
    pub title: String,
    /// What the pointer over it says.
    pub about: String,
    pub color: egui::Color32,
    /// Drawn as a ring: notes and dates, not events.
    pub ring: bool,
}

/// What part of the line is on the screen. Days reach far enough back that
/// `f32` would round them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    /// The day in the middle.
    mid: f64,
    /// Points for each day.
    scale: f64,
}

const MOST: f64 = 60.0;

impl View {
    /// Everything from day `lo` to `hi` in `width` points.
    fn fit(lo: i64, hi: i64, width: f32) -> Self {
        let room = f64::from(width - 240.0).max(80.0);
        // the names run to the right of their days, so the line sits a little left
        let scale = (room / (hi - lo).max(1) as f64).min(MOST / 2.0);
        Self { mid: (lo + hi) as f64 / 2.0 + 60.0 / scale, scale }
    }
    /// Zoom by `by` around a point `at` from the middle.
    fn zoom(self, by: f32, at: f32) -> Self {
        let scale = (self.scale * f64::from(by)).clamp(1e-5, MOST);
        Self { mid: self.mid + f64::from(at) / self.scale - f64::from(at) / scale, scale }
    }
    fn pan(self, by: f32) -> Self {
        Self { mid: self.mid - f64::from(by) / self.scale, ..self }
    }
    /// A day in the middle, as near as it was.
    fn onto(self, day: i64) -> Self {
        Self { mid: day as f64, ..self }
    }
    /// How far from the middle a day is.
    fn x(&self, day: i64) -> f32 {
        ((day as f64 - self.mid) * self.scale) as f32
    }
}

/// The marks under the line between two days: the day, what it says, and
/// whether a year (or, between days, a month) starts there.
fn ticks(cal: &Calendar, lo: i64, hi: i64, scale: f64) -> Vec<(i64, String, bool)> {
    let year = |y: i64| {
        let (era, n) = cal.era_year(y);
        match era {
            Some(e) => format!("{n} {}", if e.abbr.is_empty() { &e.name } else { &e.abbr }),
            None => n.to_string(),
        }
    };
    let first_month = cal.months.first().map(|m| m.id.as_str()).unwrap_or_default();
    let month = |d: &GameDate| {
        let name = cal.month(&d.month).map(|m| m.name.clone()).unwrap_or_default();
        if d.month == first_month { format!("{name} {}", year(d.year)) } else { name }
    };
    let len = cal.year_length() as f64;
    let mut out = Vec::new();
    if scale >= 24.0 {
        for n in lo..=hi {
            let d = cal.from_ordinal(n);
            out.push((n, if d.day == 1 { month(&d) } else { d.day.to_string() }, d.day == 1));
        }
    } else if len * scale / cal.months.len().max(1) as f64 >= 60.0 {
        let mut d = GameDate { day: 1, ..cal.from_ordinal(lo) };
        loop {
            let n = cal.ordinal(&d);
            if n > hi {
                break;
            }
            out.push((n, month(&d), d.month == first_month));
            d = cal.add_months(&d, 1);
        }
    } else {
        // every 1, 2, 5, 10, 20, 50… years, as they fit
        let mut step = 1_i64;
        let mut k = 0;
        while (step as f64) * len * scale < 80.0 && k < 40 {
            step = if k % 3 == 1 { step / 2 * 5 } else { step * 2 };
            k += 1;
        }
        let mut y = cal.from_ordinal(lo).year.div_euclid(step) * step;
        while cal.ordinal(&cal.first_day(y)) <= hi {
            out.push((cal.ordinal(&cal.first_day(y)), year(y), true));
            y += step;
        }
    }
    out
}

/// Rows for names `widths` wide that start at `xs` (sorted): the first of
/// `rows` free there, or `None` when every row is taken.
fn lanes(xs: &[f32], widths: &[f32], rows: usize) -> Vec<Option<usize>> {
    let mut ends = vec![f32::NEG_INFINITY; rows];
    xs.iter()
        .zip(widths)
        .map(|(x, w)| {
            let row = ends.iter().position(|e| *e <= *x)?;
            ends[row] = x + w + 8.0;
            Some(row)
        })
        .collect()
}

/// The Today button over a list of events: where it is put, and floating in
/// the corner once the list is scrolled past it. True when pressed.
pub fn today_button(ui: &mut egui::Ui) -> bool {
    let tip = "Go back to today";
    let r = ui.button("Today").on_hover_text(tip);
    let mut pressed = r.clicked();
    if !ui.clip_rect().intersects(r.rect) {
        let corner = ui.clip_rect().right_bottom() - egui::vec2(28.0, 20.0);
        egui::Area::new(ui.id().with("float_today")).order(egui::Order::Foreground).pivot(egui::Align2::RIGHT_BOTTOM).fixed_pos(corner).show(ui.ctx(), |ui| {
            pressed |= ui.add(egui::Button::new(egui::RichText::new("Today").color(egui::Color32::BLACK)).fill(theme::ORANGE)).on_hover_text(tip).clicked();
        });
    }
    pressed
}

/// Draw the line; `today` is marked. Returns the item clicked.
pub fn show(ui: &mut egui::Ui, view: &mut Option<View>, items: &[Item], cal: &Calendar, today: Option<i64>) -> Option<usize> {
    show_in(ui, view, items, cal, today, false)
}

/// [`show`], made to fit a phone with `touch`.
pub fn show_in(ui: &mut egui::Ui, view: &mut Option<View>, items: &[Item], cal: &Calendar, today: Option<i64>, touch: bool) -> Option<usize> {
    let mut by = 1.0_f32;
    let mut to_today = false;
    ui.horizontal_wrapped(|ui| {
        if ui.button(" − ").on_hover_text("Zoom out (or scroll down over the line)").clicked() {
            by = 1.0 / 1.5;
        }
        if ui.button(" + ").on_hover_text("Zoom in (or scroll up over the line)").clicked() {
            by = 1.5;
        }
        if ui.add_enabled(view.is_some(), egui::Button::new("Fit")).on_hover_text("Show all of it").clicked() {
            *view = None;
        }
        if today.is_some() {
            to_today = ui.button("Today").on_hover_text("Go back to today").clicked();
        }
        ui.label(theme::muted(if touch { "Pinch to zoom, drag, tap to open." } else { "Scroll to zoom, drag to move along it, click something to open it." }));
    });
    let height = if touch { crate::look::room_left(ui) } else { (ui.available_height() - 8.0).clamp(340.0, 700.0) };
    let (resp, painter) = ui.allocate_painter(egui::vec2(ui.available_width(), height), egui::Sense::click_and_drag());
    let rect = resp.rect;
    painter.rect_filled(rect, theme::R_CARD, theme::CARD);
    if items.is_empty() {
        painter.text(rect.center(), egui::Align2::CENTER_CENTER, "Nothing with a date to show.", egui::FontId::proportional(14.0), theme::MUTED);
        return None;
    }
    let days = || items.iter().map(|i| i.day).chain(today);
    let (lo, hi) = (days().min().unwrap_or(0), days().max().unwrap_or(0));
    let mut v = view.unwrap_or_else(|| View::fit(lo, hi, rect.width()));
    let drawn = v;
    let mut at = 0.0;
    if let Some(p) = resp.hover_pos().or(resp.interact_pointer_pos()) {
        let (scroll, pinch) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
        if scroll != 0.0 || pinch != 1.0 {
            by *= (scroll * 0.004).exp() * pinch;
            at = p.x - rect.center().x;
            ui.input_mut(|i| i.smooth_scroll_delta = egui::Vec2::ZERO);
        }
    }
    if by != 1.0 {
        v = v.zoom(by, at);
    }
    if resp.dragged() {
        v = v.pan(resp.drag_delta().x);
    }
    if let (true, Some(t)) = (to_today, today) {
        v = v.onto(t);
    }
    if v != drawn {
        *view = Some(v);
    }
    let x = |day: i64| rect.center().x + v.x(day);
    let axis = rect.center().y;
    let half = f64::from(rect.width()) / 2.0 / v.scale;
    let small = egui::FontId::proportional(11.0);

    // the line and its dates
    painter.line_segment([egui::pos2(rect.left(), axis), egui::pos2(rect.right(), axis)], egui::Stroke::new(2.0_f32, theme::LINE));
    let mut free = f32::NEG_INFINITY;
    for (n, text, strong) in ticks(cal, (v.mid - half).floor() as i64, (v.mid + half).ceil() as i64, v.scale) {
        let tx = x(n);
        painter.line_segment([egui::pos2(tx, axis - 4.0), egui::pos2(tx, axis + 4.0)], egui::Stroke::new(if strong { 2.0_f32 } else { 1.0 }, theme::MUTED));
        if tx >= free {
            let r = painter.text(egui::pos2(tx, axis + 7.0), egui::Align2::CENTER_TOP, text, small.clone(), if strong { theme::TEXT } else { theme::MUTED });
            free = r.right() + 12.0 + r.width() / 2.0;
        }
    }
    if let Some(t) = today {
        let tx = x(t);
        painter.extend(egui::Shape::dashed_line(&[egui::pos2(tx, rect.top() + 18.0), egui::pos2(tx, rect.bottom() - 6.0)], egui::Stroke::new(1.5_f32, theme::GOOD), 5.0, 4.0));
        painter.text(egui::pos2(tx, rect.top() + 4.0), egui::Align2::CENTER_TOP, "Today", small.clone(), theme::GOOD);
    }

    // names in rows above and below, placed for all of it so they hold still
    // while it is moved
    let mut order: Vec<usize> = (0..items.len()).collect();
    order.sort_by_key(|&i| items[i].day);
    const ROW: f32 = 26.0;
    let above = ((rect.height() / 2.0 - 44.0) / ROW).floor().max(1.0) as usize;
    let galleys: Vec<_> = order
        .iter()
        .map(|&i| {
            let t = &items[i].title;
            let cut = if t.chars().count() > 34 { format!("{}…", t.chars().take(33).collect::<String>().trim_end()) } else { t.clone() };
            painter.layout_no_wrap(cut, egui::FontId::proportional(13.0), theme::TEXT)
        })
        .collect();
    let xs: Vec<f32> = order.iter().map(|&i| v.x(items[i].day)).collect();
    let widths: Vec<f32> = galleys.iter().map(|g| g.size().x + 14.0).collect();
    let rows = lanes(&xs, &widths, above * 2);
    // above, below, the next above…
    let label = |k: usize| -> Option<egui::Rect> {
        let row = rows[k]?;
        let out = (row / 2) as f32;
        let y = if row % 2 == 0 { axis - 18.0 - ROW * (out + 1.0) } else { axis + 26.0 + ROW * out };
        Some(egui::Rect::from_min_size(egui::pos2(rect.center().x + xs[k], y), egui::vec2(widths[k], ROW - 4.0)))
    };
    let seen: Vec<usize> = (0..order.len()).filter(|&k| label(k).map_or(rect.x_range().contains(rect.center().x + xs[k]), |r| r.intersects(rect))).collect();
    // a finger that lifted is nowhere, but its tap was somewhere
    let pointer = resp.hover_pos().or(resp.interact_pointer_pos());
    let hit = pointer.and_then(|p| {
        seen.iter().copied().find(|&k| label(k).is_some_and(|r| r.contains(p))).or_else(|| {
            let far = |k: usize| egui::pos2(rect.center().x + xs[k], axis).distance(p);
            seen.iter().copied().filter(|&k| far(k) <= 10.0).min_by(|a, b| far(*a).total_cmp(&far(*b)))
        })
    });
    for &k in &seen {
        if let Some(r) = label(k) {
            let end = if r.center().y < axis { r.bottom() } else { r.top() };
            painter.line_segment([egui::pos2(r.left(), axis), egui::pos2(r.left(), end)], egui::Stroke::new(1.0_f32, items[order[k]].color.gamma_multiply(0.6)));
        }
    }
    for &k in &seen {
        let item = &items[order[k]];
        let lit = hit == Some(k);
        if let Some(r) = label(k) {
            painter.rect(r, 4.0, if lit { theme::CARD_HI } else { theme::BG }, egui::Stroke::new(if lit { 2.0_f32 } else { 1.0 }, item.color), egui::StrokeKind::Inside);
            painter.galley(r.min + egui::vec2(7.0, (r.height() - galleys[k].size().y) / 2.0), galleys[k].clone(), theme::TEXT);
        }
        let dot = egui::pos2(rect.center().x + xs[k], axis);
        let size = if lit { 7.0 } else { 5.0 };
        painter.circle(dot, size, if item.ring { theme::CARD } else { item.color }, egui::Stroke::new(2.0_f32, if item.ring { item.color } else { theme::BG }));
    }
    let unnamed = seen.iter().filter(|&&k| rows[k].is_none()).count();
    if unnamed > 0 {
        painter.text(rect.right_bottom() - egui::vec2(8.0, 6.0), egui::Align2::RIGHT_BOTTOM, format!("{unnamed} more without room for a name: zoom in"), small, theme::MUTED);
    }
    if let (Some(k), false) = (hit, resp.dragged() || touch) {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        resp.clone().on_hover_text(&items[order[k]].about);
    }
    hit.filter(|_| resp.clicked()).map(|k| order[k])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zooming_keeps_the_day_under_the_pointer() {
        let v = View::fit(-400_000, 380_000, 900.0);
        let z = v.zoom(3.0, 120.0);
        let day = |v: &View, x: f32| v.mid + f64::from(x) / v.scale;
        assert!((day(&v, 120.0) - day(&z, 120.0)).abs() < 1e-3);
        assert!((v.pan(50.0).x(0) - v.x(0) - 50.0).abs() < 0.1);
        // back to today: in the middle, no nearer or further
        assert_eq!((z.onto(7).x(7), z.onto(7).scale), (0.0, z.scale));
        // both ends are on the screen
        assert!(v.x(-400_000) > -450.0 && v.x(380_000) < 450.0);
        // one day alone
        assert!(View::fit(5, 5, 900.0).scale <= MOST);
    }

    #[test]
    fn today_is_in_reach_wherever_the_list_is() {
        let ctx = egui::Context::default();
        let words = |offset: f32| {
            let mut n = 0;
            for _ in 0..3 {
                let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(600.0, 400.0))), ..Default::default() };
                let out = ctx.run(input, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        egui::ScrollArea::vertical().vertical_scroll_offset(offset).show(ui, |ui| {
                            today_button(ui);
                            ui.allocate_space(egui::vec2(10.0, 3000.0));
                        });
                    });
                });
                let seen = |s: &egui::epaint::ClippedShape| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text() == "Today" && s.clip_rect.intersects(t.visual_bounding_rect()));
                n = out.shapes.iter().filter(|s| seen(s)).count();
            }
            n
        };
        assert_eq!((words(0.0), words(1500.0)), (1, 1));
    }

    #[test]
    fn names_take_the_first_free_row() {
        assert_eq!(lanes(&[0.0, 10.0, 20.0, 120.0], &[80.0, 80.0, 80.0, 80.0], 2), [Some(0), Some(1), None, Some(0)]);
    }

    #[test]
    fn the_marks_fit_the_zoom() {
        let cal = Calendar::default();
        let year = cal.year_length();
        let years: Vec<String> = ticks(&cal, 0, year * 100, 0.02).into_iter().map(|t| t.1).collect();
        assert_eq!(&years[..3], ["0", "20", "40"]);
        assert_eq!(ticks(&cal, 0, year - 1, 3.0).len(), 12);
        let days = ticks(&cal, 30, 33, 30.0);
        assert_eq!(days.iter().map(|t| t.1.as_str()).collect::<Vec<_>>(), ["31", "February", "2", "3"]);
        // far out in a world's history there are still only a few
        assert!(ticks(&cal, -4_000_000, 4_000_000, 1e-4).len() < 20);
    }
}
