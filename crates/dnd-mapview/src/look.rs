//! The colours both apps share, for what they draw alike.

use egui::Color32;

pub const ORANGE: Color32 = Color32::from_rgb(255, 149, 10);
pub const BG: Color32 = Color32::from_rgb(0, 0, 0);
pub const CARD: Color32 = Color32::from_rgb(28, 28, 30);
pub const CARD_HI: Color32 = Color32::from_rgb(44, 44, 46);
pub const LINE: Color32 = Color32::from_rgb(56, 56, 58);
pub const EDGE: Color32 = Color32::from_rgb(72, 72, 76);
pub const TEXT: Color32 = Color32::from_rgb(245, 245, 247);
pub const MUTED: Color32 = Color32::from_rgb(152, 152, 159);
pub const GOOD: Color32 = Color32::from_rgb(50, 215, 75);
pub const PC_BLUE: Color32 = Color32::from_rgb(100, 170, 255);
pub const CONDITION: Color32 = Color32::from_rgb(200, 140, 255);
pub const R_CARD: f32 = 12.0;

pub fn muted(text: impl Into<String>) -> egui::RichText {
    egui::RichText::new(text).color(MUTED)
}

pub fn card() -> egui::Frame {
    egui::Frame::new().fill(CARD).corner_radius(R_CARD).inner_margin(10.0)
}

/// The height left on the screen for a canvas on a page that scrolls, with
/// a little of the page to scroll by.
pub fn room_left(ui: &egui::Ui) -> f32 {
    (ui.clip_rect().bottom() - ui.cursor().top() - 10.0).clamp(250.0, 900.0)
}
