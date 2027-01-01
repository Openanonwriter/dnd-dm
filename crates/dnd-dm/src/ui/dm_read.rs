//! What the DM Tools pages with a list and an explanation share: the two
//! columns, and a book's table laid out to be read.

use crate::ui::theme;
use eframe::egui;

const LIST: f32 = 270.0;

/// A list on the left and what is picked in it on the right, each scrolled by
/// itself. In a narrow window the list gives up some room.
pub fn columns<S>(ui: &mut egui::Ui, salt: &str, state: &mut S, list: impl FnOnce(&mut egui::Ui, &mut S), entry: impl FnOnce(&mut egui::Ui, &mut S)) {
    let wide = LIST.min(ui.available_width() * 0.36);
    theme::list_and_entry(ui, wide, |cols| {
        egui::ScrollArea::vertical().id_salt((salt, "list")).auto_shrink([false, false]).show(&mut cols[0], |ui| list(ui, state));
        theme::edge_scroll(&mut cols[1], egui::ScrollArea::vertical().id_salt((salt, "entry")).auto_shrink([false, false]), |ui| {
            // lines of text are easier to read when they aren't as wide as the window
            ui.set_max_width(ui.available_width().min(900.0));
            ui.with_layout(egui::Layout::top_down(egui::Align::LEFT), |ui| entry(ui, state));
        });
    });
}

/// A line of the list. True when clicked.
pub fn pick(ui: &mut egui::Ui, on: bool, text: impl Into<egui::WidgetText>) -> bool {
    ui.add(egui::SelectableLabel::new(on, text)).clicked()
}

/// A label and what it says; nothing when that is empty.
pub fn row(ui: &mut egui::Ui, label: &str, text: &str) {
    if !text.trim().is_empty() {
        ui.scope(|ui| {
            ui.spacing_mut().interact_size.y = 18.0;
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.horizontal_wrapped(|ui| {
                ui.label(theme::accent(label).strong());
                ui.label(text);
            });
        });
    }
}

/// "1–40", "41 or more": the totals a line of a table is for.
pub fn totals((from, to): (i32, i32)) -> String {
    match (from <= -999, to >= 999) {
        (true, true) => "Any".into(),
        (true, _) => format!("{to} or less"),
        (_, true) => format!("{from} or more"),
        _ if from == to => from.to_string(),
        _ => format!("{from}–{to}"),
    }
}

/// A table of two columns. Nothing when it has no lines.
pub fn table(ui: &mut egui::Ui, title: &str, lines: &[(String, String)]) {
    if lines.is_empty() {
        return;
    }
    theme::section(ui, title);
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        for (n, (what, text)) in lines.iter().enumerate() {
            if n > 0 {
                ui.separator();
            }
            ui.horizontal_top(|ui| {
                let (rect, _) = ui.allocate_exact_size(egui::vec2(96.0, 20.0), egui::Sense::hover());
                ui.put(rect, egui::Label::new(theme::accent(what)).truncate().halign(egui::Align::LEFT));
                ui.add(egui::Label::new(text).wrap());
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn totals_are_said_in_words_at_the_ends() {
        assert_eq!([(1, 40), (41, 999), (-999, 5), (7, 7)].map(totals), ["1–40", "41 or more", "5 or less", "7"]);
    }
}
