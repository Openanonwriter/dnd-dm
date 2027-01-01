//! The Web Graph: how entries connect, drawn as dots and lines to pan and
//! zoom. The DM's draws the setting, a player's their own notes.

use crate::links::{type_label, FILE_TYPES};
use crate::look as theme;
use dnd_core::setting::{Setting, Visibility};

/// An entry of the web.
pub struct Node {
    pub id: String,
    pub name: String,
    pub kind: String,
    /// Marked as the DM's alone.
    pub locked: bool,
    /// What the pointer over it says.
    pub about: String,
}

/// What is connected, by id, with a word for each connection.
pub struct Web {
    pub nodes: Vec<Node>,
    pub links: Vec<(String, String, String)>,
    /// Entries in the same event, with its title.
    pub event_links: Vec<(String, String, String)>,
}

impl Web {
    pub fn of(s: &Setting) -> Self {
        let nodes = s.entities.iter().map(|e| Node { id: e.id.clone(), name: e.name.clone(), kind: e.kind.clone(), locked: e.visibility == Visibility::Dm, about: e.description.clone() }).collect();
        let mut event_links: Vec<(String, String, String)> = Vec::new();
        for ev in &s.timeline {
            for (a, x) in ev.entities.iter().enumerate() {
                for y in &ev.entities[a + 1..] {
                    if x != y && s.entity(x).is_some() && s.entity(y).is_some() {
                        event_links.push((x.clone(), y.clone(), ev.title.clone()));
                    }
                }
            }
        }
        let mut links = s.connections();
        links.extend(s.text_connections().into_iter().map(|(a, b)| (a, b, String::new())));
        Self { nodes, links, event_links }
    }
}

/// The Web Graph's layout: where each entry sits (in graph units, around
/// 0,0), how much it may still move, the entry being dragged, and filters.
#[derive(Default)]
pub struct Graph {
    pos: std::collections::HashMap<String, egui::Vec2>,
    /// The layout settles as this cools; a change heats it up again.
    heat: f32,
    dragging: Option<String>,
    /// The entries last laid out, to notice new or removed ones.
    laid_out: Vec<String>,
    /// The type shown (empty = every type).
    kind: String,
    /// Entries in the same timeline event are drawn as connected too.
    with_events: bool,
    /// Where the DM has panned and zoomed to; `None` fits the whole web.
    view: Option<GraphView>,
}

/// What part of the web is on the canvas.
#[derive(Clone, Copy, Debug, PartialEq)]
struct GraphView {
    /// The graph point in the middle of the canvas.
    mid: egui::Vec2,
    /// Points on the screen for each graph unit.
    scale: f32,
}

impl GraphView {
    /// As much zoom as shows everything from `lo` to `hi`.
    fn fit(lo: egui::Vec2, hi: egui::Vec2, canvas: egui::Vec2) -> Self {
        let span = (hi - lo).max(egui::vec2(1.0, 1.0));
        // room for the names around the edge
        let room = (canvas - egui::vec2(160.0, 90.0)).max(egui::vec2(50.0, 50.0));
        Self { mid: (lo + hi) / 2.0, scale: (room.x / span.x).min(room.y / span.y).clamp(0.01, 1.6) }
    }
    /// Zoom by `by`, keeping the graph point `at` (from the canvas's middle,
    /// on the screen) where it is.
    fn zoom(self, by: f32, at: egui::Vec2) -> Self {
        let scale = (self.scale * by).clamp(0.01, 8.0);
        Self { mid: self.mid + at / self.scale - at / scale, scale }
    }
    /// Move the web by `by` on the screen.
    fn pan(self, by: egui::Vec2) -> Self {
        Self { mid: self.mid - by / self.scale, ..self }
    }
}

/// A colour for each type of entry.
fn type_color(t: &str) -> egui::Color32 {
    match t {
        "npc" => theme::ORANGE,
        "location" => theme::GOOD,
        "faction" => theme::PC_BLUE,
        "organization" => theme::CONDITION,
        "item" => egui::Color32::from_rgb(255, 214, 10),
        "note" => theme::MUTED,
        other => {
            const MORE: [egui::Color32; 4] = [egui::Color32::from_rgb(255, 105, 180), egui::Color32::from_rgb(100, 210, 255), egui::Color32::from_rgb(172, 142, 104), egui::Color32::from_rgb(48, 209, 160)];
            MORE[other.bytes().map(usize::from).sum::<usize>() % MORE.len()]
        }
    }
}

/// Draw it: a dot for each entry, a line for each connection (and, if asked,
/// for entries in the same event). The layout settles by itself; drag a dot
/// to move it. Scrolling or pinching zooms, and dragging the empty canvas
/// pans. `touch` makes it fit a phone. Returns the entry clicked.
pub fn show(ui: &mut egui::Ui, g: &mut Graph, web: &Web, touch: bool) -> Option<String> {
    let nodes = &web.nodes;
    let mut types: Vec<String> = FILE_TYPES.iter().map(|(t, _)| t.to_string()).filter(|t| nodes.iter().any(|n| n.kind == *t)).collect();
    for n in nodes {
        if !n.kind.is_empty() && !types.contains(&n.kind) {
            types.push(n.kind.clone());
        }
    }
    let mut reshuffle = false;
    let mut zoom_by = 1.0_f32;
    let kind_before = g.kind.clone();
    ui.horizontal_wrapped(|ui| {
        ui.label("Show");
        let shown = if g.kind.is_empty() { "Every type".to_string() } else { type_label(&g.kind) };
        egui::ComboBox::from_id_salt("graph_kind").selected_text(shown).show_ui(ui, |ui| {
            ui.selectable_value(&mut g.kind, String::new(), "Every type");
            for t in &types {
                ui.selectable_value(&mut g.kind, t.clone(), type_label(t));
            }
        });
        if ui.checkbox(&mut g.with_events, "Entries in the same event are connected").changed() {
            g.heat = g.heat.max(20.0);
        }
        reshuffle = ui.button("⟳ Lay out again").clicked();
        if ui.button(" − ").on_hover_text("Zoom out (or scroll down over the web)").clicked() {
            zoom_by = 1.0 / 1.25;
        }
        if ui.button(" + ").on_hover_text("Zoom in (or scroll up over the web)").clicked() {
            zoom_by = 1.25;
        }
        if ui.add_enabled(g.view.is_some(), egui::Button::new("Fit")).on_hover_text("Show the whole web").clicked() {
            g.view = None;
        }
        // the legend
        for t in &types {
            ui.label(egui::RichText::new("●").color(type_color(t)));
            ui.label(theme::muted(type_label(t)));
        }
    });
    ui.label(theme::muted(if touch { "Pinch to zoom, drag to move around, tap a dot to open it." } else { "Scroll to zoom, drag the background to move around, drag a dot to move it, click one to open it." }));
    if reshuffle || g.kind != kind_before {
        g.view = None;
    }
    let shown: Vec<&Node> = nodes.iter().filter(|n| g.kind.is_empty() || n.kind == g.kind).collect();
    if shown.is_empty() {
        ui.add_space(8.0);
        ui.label(theme::muted(if nodes.is_empty() { if touch { "No entries yet. Make some under Files, and link them with [[a name]]." } else { "No entries yet. Make some on the Files tab, then connect them there." } } else { "No entries of that type." }));
        return None;
    }
    let visible = |id: &str| shown.iter().any(|n| n.id == id);
    let mut edges: Vec<(String, String, String, bool)> = web.links.iter().filter(|(a, b, _)| visible(a) && visible(b)).map(|(a, b, l)| (a.clone(), b.clone(), l.clone(), false)).collect();
    if g.with_events {
        edges.extend(web.event_links.iter().filter(|(a, b, _)| visible(a) && visible(b)).map(|(a, b, l)| (a.clone(), b.clone(), l.clone(), true)));
    }

    // new or removed entries: place the new ones on a ring and settle again
    let ids: Vec<String> = shown.iter().map(|n| n.id.clone()).collect();
    if ids != g.laid_out || reshuffle {
        if reshuffle {
            g.pos.clear();
        }
        let count = ids.len().max(1) as f32;
        for (k, id) in ids.iter().enumerate() {
            g.pos.entry(id.clone()).or_insert_with(|| {
                let a = k as f32 / count * std::f32::consts::TAU;
                egui::vec2(a.cos(), a.sin()) * (60.0 + 18.0 * count)
            });
        }
        g.pos.retain(|id, _| ids.contains(id));
        g.laid_out = ids.clone();
        g.heat = 40.0;
    }

    // settle: entries push each other apart, connections pull together
    if g.heat > 0.3 {
        for _ in 0..4 {
            let k = 120.0_f32;
            let mut push: std::collections::HashMap<&str, egui::Vec2> = ids.iter().map(|id| (id.as_str(), egui::Vec2::ZERO)).collect();
            for (a, ia) in ids.iter().enumerate() {
                for ib in &ids[a + 1..] {
                    let d = g.pos[ia] - g.pos[ib];
                    let len = d.length().max(1.0);
                    let f = d / len * (k * k / len);
                    *push.get_mut(ia.as_str()).unwrap() += f;
                    *push.get_mut(ib.as_str()).unwrap() -= f;
                }
            }
            for (a, b, _, from_event) in &edges {
                let d = g.pos[a] - g.pos[b];
                let len = d.length().max(1.0);
                let f = d / len * (len * len / k) * if *from_event { 0.5 } else { 1.0 };
                *push.get_mut(a.as_str()).unwrap() -= f;
                *push.get_mut(b.as_str()).unwrap() += f;
            }
            for id in &ids {
                if g.dragging.as_deref() == Some(id.as_str()) {
                    continue;
                }
                let p = g.pos[id];
                let f = push[id.as_str()] - p * 0.05;
                let step = f.length().min(g.heat);
                if step > 0.0 {
                    *g.pos.get_mut(id).unwrap() += f.normalized() * step;
                }
            }
            g.heat *= 0.96;
        }
        ui.ctx().request_repaint();
    }

    let height = if touch { crate::look::room_left(ui) } else { (ui.available_height() - 8.0).max(420.0) };
    let (resp, painter) = ui.allocate_painter(egui::vec2(ui.available_width(), height), egui::Sense::click_and_drag());
    let rect = resp.rect;
    painter.rect_filled(rect, theme::R_CARD, theme::CARD);
    let (mut lo, mut hi) = (egui::vec2(f32::MAX, f32::MAX), egui::vec2(f32::MIN, f32::MIN));
    for id in &ids {
        lo = lo.min(g.pos[id]);
        hi = hi.max(g.pos[id]);
    }
    // the whole web, or where the DM has panned and zoomed to
    let mut view = g.view.unwrap_or_else(|| GraphView::fit(lo, hi, rect.size()));
    let drawn = view;
    let mut at = egui::Vec2::ZERO;
    if let Some(p) = resp.hover_pos().or(resp.interact_pointer_pos()) {
        let (scroll, pinch) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
        if scroll != 0.0 || pinch != 1.0 {
            zoom_by *= (scroll * 0.004).exp() * pinch;
            at = p - rect.center();
            // the page under it stays put
            ui.input_mut(|i| i.smooth_scroll_delta = egui::Vec2::ZERO);
        }
    }
    if zoom_by != 1.0 {
        view = view.zoom(zoom_by, at);
    }
    if resp.dragged() && !resp.drag_started() && g.dragging.is_none() {
        view = view.pan(resp.drag_delta());
    }
    if view != drawn {
        g.view = Some(view);
    }
    let GraphView { mid, scale } = view;
    let to_screen = |p: egui::Vec2| rect.center() + (p - mid) * scale;
    let to_graph = |p: egui::Pos2| (p - rect.center()) / scale + mid;
    // zoomed far out the dots shrink, so they don't cover each other
    #[allow(non_snake_case)]
    let R = (26.0 * scale).clamp(5.0, 13.0);

    // the entry under the pointer
    // a finger that lifted is nowhere, but its tap was somewhere
    let pointer = resp.hover_pos().or(resp.interact_pointer_pos());
    let reach = if touch { R + 14.0 } else { R + 4.0 };
    let near = |p: egui::Pos2| ids.iter().map(|id| (to_screen(g.pos[id]).distance(p), id)).filter(|(d, _)| *d <= reach).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, id)| id.clone());
    let hovered: Option<String> = pointer.and_then(near);
    if resp.drag_started() {
        // the dot the press was on: the pointer has moved a little since
        let pressed = ui.input(|i| i.pointer.press_origin()).and_then(near);
        g.dragging = pressed;
        if g.dragging.is_some() {
            // the view holds still while a dot is moved
            g.view = Some(view);
        }
    }
    if let (Some(id), Some(p)) = (g.dragging.clone(), resp.interact_pointer_pos()) {
        if resp.dragged() {
            g.pos.insert(id, to_graph(p));
            g.heat = g.heat.max(6.0);
        }
    }
    if resp.drag_stopped() {
        g.dragging = None;
    }
    let focus = g.dragging.clone().or(hovered.clone());

    // the connections, then the entries over them
    let font = egui::FontId::proportional(12.0);
    for (a, b, label, from_event) in &edges {
        let (pa, pb) = (to_screen(g.pos[a]), to_screen(g.pos[b]));
        let lit = focus.as_deref().map(|f| f == a || f == b).unwrap_or(false);
        let color = if lit { theme::TEXT } else if *from_event { theme::LINE } else { theme::EDGE };
        if *from_event {
            painter.extend(egui::Shape::dashed_line(&[pa, pb], egui::Stroke::new(1.0_f32, color), 6.0, 4.0));
        } else {
            painter.line_segment([pa, pb], egui::Stroke::new(if lit { 2.0_f32 } else { 1.5 }, color));
            // an arrowhead where it arrives
            let dir = (pb - pa).normalized();
            let tip = pb - dir * (R + 2.0);
            let side = egui::vec2(-dir.y, dir.x) * 4.5;
            painter.add(egui::Shape::convex_polygon(vec![tip, tip - dir * 9.0 + side, tip - dir * 9.0 - side], color, egui::Stroke::NONE));
        }
        if !label.is_empty() && (lit || !*from_event) {
            painter.text(pa + (pb - pa) / 2.0, egui::Align2::CENTER_CENTER, label, font.clone(), if lit { theme::TEXT } else { theme::MUTED });
        }
    }
    for n in &shown {
        let p = to_screen(g.pos[&n.id]);
        let lit = focus.as_deref() == Some(n.id.as_str());
        painter.circle(p, if lit { R + 3.0 } else { R }, type_color(&n.kind), egui::Stroke::new(if lit { 2.5_f32 } else { 1.0 }, theme::BG));
        let name = if n.locked { format!("{} 🔒", n.name) } else { n.name.clone() };
        painter.text(p + egui::vec2(0.0, R + 4.0), egui::Align2::CENTER_TOP, name, egui::FontId::proportional(13.0), theme::TEXT);
    }
    if let Some(id) = &hovered {
        if g.dragging.is_none() && !touch {
            if let Some(n) = shown.iter().find(|n| n.id == *id) {
                let about: String = n.about.chars().take(160).collect();
                let text = if about.is_empty() { format!("{} · {}\nClick to open", n.name, type_label(&n.kind)) } else { format!("{} · {}\n{about}\nClick to open", n.name, type_label(&n.kind)) };
                resp.clone().on_hover_text(text);
            }
        }
    }
    hovered.filter(|_| resp.clicked())
}

#[cfg(test)]
mod graph_tests {
    use super::GraphView;
    use egui::vec2;

    #[test]
    fn zooming_keeps_what_is_under_the_pointer_and_panning_follows_it() {
        let v = GraphView { mid: vec2(30.0, -10.0), scale: 0.5 };
        let at = vec2(120.0, 80.0);
        let under = |v: &GraphView| v.mid + at / v.scale;
        for by in [1.25, 0.8, 3.0] {
            let z = v.zoom(by, at);
            assert!((under(&z) - under(&v)).length() < 0.01, "{z:?}");
            assert!((z.scale - 0.5 * by).abs() < 0.001);
        }
        let p = v.pan(vec2(10.0, 0.0));
        assert!((p.mid - vec2(10.0, -10.0)).length() < 0.01);
        // a web far bigger than the canvas still fits whole
        let f = GraphView::fit(vec2(-9000.0, -4000.0), vec2(9000.0, 4000.0), vec2(1000.0, 600.0));
        assert!(18000.0 * f.scale <= 1000.0 && 8000.0 * f.scale <= 600.0, "{f:?}");
        // and zoom stops at either end
        assert!(f.zoom(1e9, at).scale <= 8.0 && f.zoom(1e-9, at).scale > 0.0);
    }
}
