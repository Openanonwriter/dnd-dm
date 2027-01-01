//! Content entries laid out to be read, the same in both apps: short facts
//! with an orange label, then the text.

use dnd_core::model::Spell;
use egui::{text::LayoutJob, Color32, Label, TextFormat, TextStyle, Ui};

const LABEL: Color32 = Color32::from_rgb(255, 149, 10);

/// A paragraph; nothing when it is empty.
pub fn para(ui: &mut Ui, text: &str) {
    if !text.trim().is_empty() {
        ui.add(Label::new(text).wrap());
        ui.add_space(4.0);
    }
}

/// One wrapped line: the label in the accent colour, then the value. Nothing
/// when the value is empty.
pub fn fact(ui: &mut Ui, label: &str, value: &str) {
    if value.trim().is_empty() {
        return;
    }
    let font = TextStyle::Small.resolve(ui.style());
    let mut job = LayoutJob::default();
    job.append(&format!("{label}: "), 0.0, TextFormat { font_id: font.clone(), color: LABEL, ..Default::default() });
    job.append(value, 0.0, TextFormat { font_id: font, color: ui.visuals().text_color(), ..Default::default() });
    ui.add(Label::new(job).wrap());
}

/// "Concentration, up to 1 minute", whether the text says so or only the mark.
fn duration(s: &Spell) -> String {
    if s.concentration && !s.duration.to_lowercase().contains("concentration") {
        format!("concentration, {}", s.duration)
    } else {
        s.duration.clone()
    }
}

/// All of a spell under its name; `classes` is who can learn it.
pub fn spell(ui: &mut Ui, s: &Spell, classes: &str) {
    fact(ui, "Casting time", &s.casting_time);
    fact(ui, "Range", &s.range);
    fact(ui, "Components", &s.components);
    fact(ui, "Duration", &duration(s));
    fact(ui, "Classes", classes);
    para(ui, &s.description);
    fact(ui, "At higher levels", &s.higher_levels);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn concentration_is_said_once() {
        let s = |d: &str, c| duration(&Spell { duration: d.into(), concentration: c, ..Default::default() });
        assert_eq!(s("Concentration, up to 1 minute", true), "Concentration, up to 1 minute");
        assert_eq!(s("up to 1 minute", true), "concentration, up to 1 minute");
        assert_eq!(s("1 hour", false), "1 hour");
    }
}
