//! The Spells list on the Content screen: one row for each spell across the
//! large space, under headings when sorted. Clicking a row opens the spell
//! under it to read, as the player app's Browse does.

use crate::ui::theme;
use dnd_core::model::Spell;
use dnd_core::spell_list::SpellFact;
use eframe::egui;
use std::collections::BTreeSet;

const ROW: f32 = 30.0;
const GAP: f32 = 10.0;

/// The columns and the least width of each. The ones that don't fit are left
/// out, from the right; the opened spell still says it all.
const COLUMNS: [(&str, f32); 8] = [("Name", 150.0), ("Level", 54.0), ("School", 100.0), ("Casting time", 100.0), ("Range", 100.0), ("Duration", 110.0), ("Components", 84.0), ("Also", 140.0)];

/// Where the list is scrolled to when it is drawn next.
#[derive(Default, Clone, Copy, PartialEq, Debug)]
pub enum Scroll {
    /// Where it was.
    #[default]
    Stay,
    /// To the top: the list is a different one now.
    Top,
    /// Where it was, and on to the spell last edited if it isn't in view there.
    ToLast,
}

pub struct Row {
    pub id: String,
    /// The heading it goes under ("" for none).
    pub group: String,
    pub homebrew: bool,
    cells: [String; 8],
}

impl Row {
    pub fn new(s: &Spell, group: String, homebrew: bool) -> Self {
        let short = |f: SpellFact| f.groups(s).join(" or ");
        let also: Vec<&str> = [(s.concentration, "Concentration"), (s.ritual, "Ritual")].into_iter().filter(|(on, _)| *on).map(|(_, t)| t).collect();
        let level = if s.level == 0 { "Cantrip".to_string() } else { s.level.to_string() };
        Row {
            id: s.id.clone(),
            group,
            homebrew,
            cells: [s.name.clone(), level, short(SpellFact::School), short(SpellFact::CastingTime), s.range.clone(), short(SpellFact::Duration), short(SpellFact::Components), also.join(", ")],
        }
    }

}

/// The widths of the columns that fit, the room left over shared out.
fn widths(room: f32) -> Vec<f32> {
    let mut used = 0.0;
    let mut v: Vec<f32> = COLUMNS
        .iter()
        .map_while(|(_, w)| {
            used += w + GAP;
            (used <= room || used == w + GAP).then_some(*w)
        })
        .collect();
    let spare = (room - v.iter().map(|w| w + GAP).sum::<f32>()).max(0.0) / v.len() as f32;
    v.iter_mut().for_each(|w| *w += spare);
    v
}

/// One text in a cell, cut short with "…" when it is too long.
fn cell(ui: &egui::Ui, rect: egui::Rect, text: &str, size: f32, color: egui::Color32) {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), egui::FontId::proportional(size), color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(rect.width());
    let g = ui.painter().layout_job(job);
    ui.painter().galley(egui::pos2(rect.left(), rect.center().y - g.size().y / 2.0), g, color);
}

/// The cells of a row across `rect`, left to right.
fn cells(rect: egui::Rect, widths: &[f32]) -> impl Iterator<Item = egui::Rect> + '_ {
    let mut x = rect.left() + GAP / 2.0;
    widths.iter().map(move |w| {
        let r = egui::Rect::from_min_size(egui::pos2(x, rect.top()), egui::vec2(*w, rect.height()));
        x += w + GAP;
        r
    })
}

/// Draw the list, with the spells in `open` opened under their rows by
/// `body`; returns the one whose Edit button was clicked. `last` is the one
/// edited before, for [`Scroll::ToLast`].
pub fn show(ui: &mut egui::Ui, rows: &[Row], open: &mut BTreeSet<String>, last: Option<&str>, scroll: &mut Scroll, mut body: impl FnMut(&mut egui::Ui, &str)) -> Option<String> {
    let widths = widths(ui.available_width());
    let (head, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 24.0), egui::Sense::hover());
    for (r, (name, _)) in cells(head, &widths).zip(COLUMNS) {
        cell(ui, r, if name == "Also" { "" } else { name }, 12.0, theme::MUTED);
    }
    ui.separator();
    if rows.is_empty() {
        ui.label(theme::muted("Nothing matches."));
        return None;
    }
    let go = std::mem::take(scroll);
    let mut area = egui::ScrollArea::vertical().id_salt("spell_table");
    if go == Scroll::Top {
        area = area.vertical_scroll_offset(0.0);
    }
    let mut edit = None;
    theme::edge_scroll(ui, area, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let mut under = "";
        for (i, row) in rows.iter().enumerate() {
            if row.group != under {
                under = &row.group;
                ui.add_space(10.0);
                ui.label(theme::accent(under).strong());
                ui.add_space(4.0);
            }
            // the opened spell's card goes behind its row, once its height is known
            let behind = ui.painter().add(egui::Shape::Noop);
            let (rect, r) = ui.allocate_exact_size(egui::vec2(ui.available_width(), ROW), egui::Sense::click());
            if last == Some(row.id.as_str()) && go == Scroll::ToLast && !ui.clip_rect().contains_rect(rect) {
                ui.scroll_to_rect_animation(rect, Some(egui::Align::Center), egui::style::ScrollAnimation::none());
            }
            if r.clicked() && !open.remove(&row.id) {
                open.insert(row.id.clone());
            }
            let opened = open.contains(&row.id);
            if opened {
                let card = egui::Frame::new().inner_margin(egui::Margin { left: 22, right: 10, top: 4, bottom: 10 }).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    let full = ui.available_rect_before_wrap();
                    let button = egui::vec2(76.0, theme::H_CTRL);
                    ui.scope(|ui| {
                        // beside the Edit button, which stays at the top of a long spell
                        ui.set_width(full.width() - button.x - GAP);
                        // its column may not have fitted (concentration is in the duration)
                        if widths.len() < COLUMNS.len() && row.cells[7].contains("Ritual") {
                            ui.label(theme::muted("Ritual").small());
                        }
                        body(ui, &row.id);
                    });
                    let at = egui::Rect::from_min_size(egui::pos2(full.right() - button.x, full.top()), button);
                    if ui.put(at, egui::Button::new("✏ Edit")).on_hover_text("Change this spell").clicked() {
                        edit = Some(row.id.clone());
                    }
                });
                let all = rect.union(card.response.rect);
                ui.painter().set(behind, egui::Shape::rect_filled(all, theme::R_CARD, theme::CARD));
                ui.painter().rect_stroke(all, theme::R_CARD, egui::Stroke::new(1.0_f32, theme::ORANGE_DIM), egui::StrokeKind::Inside);
                if r.clicked() {
                    // just opened low in the list: up into view, its name first
                    let tall = all.height() > ui.clip_rect().height();
                    ui.scroll_to_rect(all, tall.then_some(egui::Align::Min));
                }
                ui.add_space(6.0);
            }
            if !ui.is_rect_visible(rect) {
                continue;
            }
            r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &row.cells[0]));
            let fill = if r.hovered() || r.has_focus() {
                Some(theme::FILL_HOVER)
            } else {
                (i % 2 == 1 && !opened).then(|| ui.visuals().faint_bg_color)
            };
            if let Some(f) = fill {
                ui.painter().rect_filled(rect, if opened { theme::R_CARD } else { 4.0 }, f);
            }
            for (n, (mut at, text)) in cells(rect, &widths).zip(&row.cells).enumerate() {
                if n == 0 {
                    cell(ui, at, if opened { "–" } else { "+" }, 14.0, theme::ORANGE);
                    at.min.x += 16.0;
                }
                if n == 0 && row.homebrew {
                    let mark = egui::Rect::from_min_max(egui::pos2(at.right() - 12.0, at.top()), at.max);
                    cell(ui, mark, "⏺", 10.0, theme::ORANGE);
                    at.max.x -= 16.0;
                }
                cell(ui, at, text, 14.0, if n == 0 { theme::TEXT } else { theme::MUTED });
            }
            let r = r.on_hover_cursor(egui::CursorIcon::PointingHand);
            if row.homebrew {
                r.on_hover_text("homebrew");
            }
        }
    });
    edit
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The list in a window of its own, 900 by 500.
    struct Table {
        ctx: egui::Context,
        time: f64,
        rows: Vec<Row>,
        open: BTreeSet<String>,
        scroll: Scroll,
        last: Option<String>,
    }

    impl Table {
        fn new(n: usize) -> Self {
            let row = |i| Row::new(&Spell { id: format!("s{i}"), name: format!("Spell {i}"), ..Default::default() }, String::new(), false);
            Table { ctx: Default::default(), time: 0.0, rows: (0..n).map(row).collect(), open: Default::default(), scroll: Scroll::Stay, last: None }
        }

        /// One frame of the list, or of something else in its place. Returns
        /// the spell to edit.
        fn frame(&mut self, list: bool, events: Vec<egui::Event>) -> Option<String> {
            self.time += 0.1;
            let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 500.0))), time: Some(self.time), events, ..Default::default() };
            let mut out = None;
            let _ = self.ctx.clone().run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    if list {
                        out = show(ui, &self.rows, &mut self.open, self.last.as_deref(), &mut self.scroll, |ui, id| {
                            ui.label(format!("{id}\n\n\n\nits text"));
                        });
                    } else {
                        ui.label("the form");
                    }
                });
            });
            out
        }

        fn settle(&mut self) {
            for _ in 0..20 {
                self.frame(true, vec![]);
            }
        }

        fn click(&mut self, x: f32, y: f32) -> Option<String> {
            let pos = egui::pos2(x, y);
            let button = |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
            self.frame(true, vec![egui::Event::PointerMoved(pos)]);
            self.frame(true, vec![button(true)]);
            self.frame(true, vec![button(false)])
        }

        /// The number of the spell on the row at this height: clicked open,
        /// then closed again.
        fn at(&mut self, y: f32) -> i32 {
            let before = self.open.clone();
            self.click(100.0, y);
            let id = self.open.symmetric_difference(&before).next().unwrap()[1..].parse().unwrap();
            self.click(100.0, y);
            assert_eq!(self.open, before, "a second click closes it");
            id
        }
    }

    #[test]
    fn a_clicked_spell_opens_in_the_list_and_edit_is_on_it() {
        let mut t = Table::new(300);
        assert_eq!(t.click(100.0, 200.0), None);
        assert_eq!(t.open.len(), 1);
        let id = t.open.first().unwrap().clone();
        // Edit: right under the row (191 to 221), at its right end
        assert_eq!(t.click(850.0, 238.0), Some(id.clone()));
        assert!(t.open.contains(&id), "it stays open, to come back to");
    }

    #[test]
    fn going_back_shows_the_list_where_it_was() {
        let mut t = Table::new(300);
        let top = t.at(250.0);
        t.frame(true, vec![egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: egui::vec2(0.0, -3000.0), modifiers: Default::default() }]);
        t.settle();
        let seen = t.at(250.0);
        assert_ne!(seen, top, "the list scrolled");
        for _ in 0..5 {
            t.frame(false, vec![]);
        }
        t.scroll = Scroll::ToLast;
        t.last = Some(format!("s{seen}"));
        t.settle();
        assert_eq!(t.scroll, Scroll::Stay);
        assert_eq!(t.at(250.0), seen, "the same spell is in the same place");
        // a spell edited from elsewhere is brought into view
        t.scroll = Scroll::ToLast;
        t.last = Some("s290".into());
        t.settle();
        let near = t.at(250.0);
        assert!((near - 290).abs() < 12, "{near}");
        // another filter starts from the top
        t.scroll = Scroll::Top;
        t.settle();
        assert_eq!(t.at(250.0), top);
    }

    #[test]
    fn columns_fill_the_room_and_drop_out_when_narrow() {
        for (room, n) in [(1200.0, 8), (850.0, 7), (430.0, 3), (100.0, 1)] {
            let w = widths(room);
            assert_eq!(w.len(), n, "{room}");
            if room > 200.0 {
                assert!((w.iter().map(|w| w + GAP).sum::<f32>() - room).abs() < 0.1);
            }
        }
    }
}
