//! The Soundboard's Instruments tab: the SRD's instruments, with a labelled
//! button for each note, played with the mouse, fingers or the keyboard.

use crate::audio::AudioPlayer;
use crate::instruments::{by_id, is_black, note_name, Instrument, Note, Notes, ALL};
use crate::ui::theme;
use crate::tunes::{Played, Tune};
use eframe::egui::{self, Align2, Color32, FontId, Key, Rect};
use std::collections::BTreeMap;

/// The computer's keys laid out like a piano's, from a C: two rows, the
/// upper going on where the lower ends.
const PIANO: [Key; 29] = [
    Key::Z, Key::S, Key::X, Key::D, Key::C, Key::V, Key::G, Key::B, Key::H, Key::N, Key::J, Key::M, Key::Q, Key::Num2, Key::W, Key::Num3, Key::E, Key::R, Key::Num5, Key::T, Key::Num6, Key::Y, Key::Num7, Key::U, Key::I, Key::Num9,
    Key::O, Key::Num0, Key::P,
];
/// And in a row, for instruments with a few notes.
const ROW: [Key; 11] = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8, Key::Num9, Key::Num0, Key::Minus];

const IVORY: Color32 = Color32::from_rgb(232, 228, 218);
const EBONY: Color32 = Color32::from_rgb(24, 23, 22);

#[derive(Default)]
pub struct PlayState {
    /// The instrument in hand.
    which: String,
    /// The note the lower row of keys starts at, a C; for each instrument.
    from: BTreeMap<&'static str, i32>,
    /// The mouse went down on a note, and is still down.
    mouse: bool,
    /// Fingers that went down on a note.
    fingers: BTreeMap<(egui::TouchDeviceId, egui::TouchId), egui::Pos2>,
    fresh: Option<Fresh>,
}

/// A tune recorded and not kept yet, and how it will be.
struct Fresh {
    tune: Tune,
    name: String,
    section: usize,
    looped: bool,
}

impl PlayState {
    /// A tune that couldn't be kept, to try again.
    pub fn give_back(&mut self, k: NewPad) {
        self.fresh = Some(Fresh { tune: k.tune, name: k.name, section: k.section, looped: k.looped });
    }
}

/// A tune to keep as a pad, in the board's section of that number.
pub struct NewPad {
    pub tune: Tune,
    pub name: String,
    pub section: usize,
    pub looped: bool,
}

/// "1:05".
fn clock(secs: f32) -> String {
    format!("{}:{:02}", secs as u32 / 60, secs as u32 % 60)
}

/// The notes the keyboard reaches from a C.
fn reaches(ins: &Instrument, from: i32) -> usize {
    let Notes::Keys(low, high) = ins.notes else { return 0 };
    (low.max(from)..=high.min(from + PIANO.len() as i32 - 1)).count()
}

/// Where the keyboard starts: the C it reaches the most notes from.
fn first_c(ins: &Instrument) -> i32 {
    (1..10).map(|o| o * 12).rev().max_by_key(|c| reaches(ins, *c)).unwrap_or(60)
}

/// The computer key of a note.
fn key_of(note: &Note, i: usize, from: i32) -> Option<Key> {
    match note.midi {
        Some(m) => PIANO.get(usize::try_from(m - from).ok()?).copied(),
        None => ROW.get(i).copied(),
    }
}

/// Each note's button in the space for them. Black keys lie over the white.
fn places(notes: &[Note], area: Rect) -> Vec<Rect> {
    let black = |n: &Note| n.midi.is_some_and(is_black);
    let whites = notes.iter().filter(|n| !black(n)).count().max(1);
    let wide = area.width() / whites as f32;
    let gap = if notes.iter().any(|n| n.midi.is_some()) { 1.0 } else { 5.0 };
    let mut x = area.left();
    notes
        .iter()
        .map(|n| {
            if black(n) {
                let w = wide * 0.66;
                Rect::from_min_size(egui::pos2((x - w / 2.0).clamp(area.left(), area.right() - w), area.top()), egui::vec2(w, area.height() * 0.6))
            } else {
                x += wide;
                Rect::from_min_max(egui::pos2(x - wide + gap, area.top()), egui::pos2(x - gap, area.bottom()))
            }
        })
        .collect()
}

/// The note at a point, black keys first.
fn hit(notes: &[Note], rects: &[Rect], at: egui::Pos2) -> Option<usize> {
    let black = |i: &usize| notes[*i].midi.is_some_and(is_black);
    let on = |i: &usize| rects[*i].contains(at);
    (0..notes.len()).filter(black).find(on).or_else(|| (0..notes.len()).filter(|i| !black(i)).find(on))
}

pub fn show(ui: &mut egui::Ui, st: &mut PlayState, volumes: &mut BTreeMap<String, u8>, master: u8, sections: &[String], audio: &mut AudioPlayer) -> Option<NewPad> {
    if by_id(&st.which).is_none() {
        // picture-taking: DND_DM_INSTRUMENT names the one to show, "lute+tune"
        // with a tune just recorded
        let asked = std::env::var("DND_DM_INSTRUMENT").ok().filter(|_| std::env::var("DND_DM_SHOT").is_ok());
        let asked = asked.unwrap_or_else(|| "lute".into());
        let (which, tune) = asked.split_once('+').map_or((asked.as_str(), false), |(w, _)| (w, true));
        st.which = which.into();
        if let Some(ins) = by_id(which).filter(|_| tune) {
            let notes = ins.buttons().iter().take(8).enumerate().map(|(i, n)| Played { at: i as f32, held: 0.9, note: n.name.clone() }).collect();
            st.fresh = Some(Fresh { tune: Tune { instrument: which.into(), notes }, name: String::new(), section: 0, looped: false });
        }
    }
    ui.horizontal_wrapped(|ui| {
        for i in &ALL {
            theme::choice(ui, &mut st.which, i.id.to_string(), i.name);
        }
    });
    let ins = by_id(&st.which)?;
    let notes = ins.buttons();
    let piano = matches!(ins.notes, Notes::Keys(..));
    let mut trouble = None;
    ui.add_space(6.0);
    ui.label(ins.about);
    ui.add_space(4.0);

    let from = st.from.entry(ins.id).or_insert_with(|| first_c(ins));
    let mut volume = volumes.get(ins.id).copied().unwrap_or(100);
    ui.horizontal(|ui| {
        ui.label("Volume");
        let mut v = volume as u32;
        if ui.add(egui::Slider::new(&mut v, 0..=200).suffix("%")).on_hover_text(format!("How loud the {} plays", ins.name.to_lowercase())).changed() {
            volume = v as u8;
            if v == 100 { volumes.remove(ins.id) } else { volumes.insert(ins.id.into(), volume) };
        }
        if ins.id == "bagpipes" {
            ui.add_space(12.0);
            let mut on = audio.band.drones();
            if ui.checkbox(&mut on, "Drones").on_hover_text("The three pipes that hum under the tune, until you turn them off").changed() {
                trouble = audio.band.set_drones(ins, on).err();
            }
        }
        if piano {
            ui.add_space(12.0);
            let (down, up) = (reaches(ins, *from - 12) > 0, reaches(ins, *from + 12) > 0);
            let free = !ui.ctx().wants_keyboard_input();
            let arrow = |k: Key| free && ui.input(|i| i.key_pressed(k));
            let (left, right) = (arrow(Key::ArrowLeft), arrow(Key::ArrowRight));
            if ui.add_enabled(down, egui::Button::new("◀")).on_hover_text("An octave down for the keyboard (left arrow)").clicked() || (down && left) {
                *from -= 12;
            }
            ui.label(format!("Keyboard from {}", note_name(*from)));
            if ui.add_enabled(up, egui::Button::new("▶")).on_hover_text("An octave up for the keyboard (right arrow)").clicked() || (up && right) {
                *from += 12;
            }
        }
    });
    let from = *from;
    ui.add_space(8.0);

    // the notes
    let size = if piano { egui::vec2(ui.available_width(), 230.0) } else { egui::vec2(ui.available_width().min(notes.len() as f32 * 130.0), 120.0) };
    let (area, resp) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());
    let rects = places(&notes, area);

    // what is down: each with whether it was pressed just now
    let mut down: Vec<(usize, bool)> = Vec::new();
    let mut add = |i: Option<usize>, again: bool| {
        if let Some(i) = i {
            match down.iter_mut().find(|d| d.0 == i) {
                Some(d) => d.1 |= again,
                None => down.push((i, again)),
            }
        }
    };
    let over = resp.contains_pointer();
    let typing = ui.ctx().wants_keyboard_input();
    ui.input(|i| {
        for e in &i.events {
            match e {
                egui::Event::Touch { device_id, id, phase, pos, .. } => match phase {
                    egui::TouchPhase::Start if area.contains(*pos) => {
                        st.fingers.insert((*device_id, *id), *pos);
                        add(hit(&notes, &rects, *pos), true);
                    }
                    egui::TouchPhase::Move => {
                        if let Some(p) = st.fingers.get_mut(&(*device_id, *id)) {
                            *p = *pos;
                        }
                    }
                    egui::TouchPhase::Start => {}
                    egui::TouchPhase::End | egui::TouchPhase::Cancel => {
                        st.fingers.remove(&(*device_id, *id));
                    }
                },
                // a quick click can be over before the frame is drawn
                egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: true, .. } if over && area.contains(*pos) => {
                    st.mouse = true;
                    add(hit(&notes, &rects, *pos), true);
                }
                egui::Event::Key { key, pressed: true, repeat: false, modifiers, .. } if !typing && !modifiers.any() => {
                    add((0..notes.len()).find(|n| key_of(&notes[*n], *n, from) == Some(*key)), true);
                }
                _ => {}
            }
        }
        st.mouse &= i.pointer.primary_down();
        if st.mouse {
            // sliding along plays each note it comes to
            add(i.pointer.latest_pos().and_then(|p| hit(&notes, &rects, p)), false);
        }
        for p in st.fingers.values() {
            add(hit(&notes, &rects, *p), false);
        }
        if !typing && !i.modifiers.ctrl && !i.modifiers.alt && !i.modifiers.command {
            for (n, note) in notes.iter().enumerate() {
                if key_of(note, n, from).is_some_and(|k| i.key_down(k)) {
                    add(Some(n), false);
                }
            }
        }
    });
    let loud = volume as f32 / 100.0 * master.min(200) as f32 / 100.0;
    if let Err(e) = audio.band.play(ins, &down, loud) {
        trouble = Some(e);
    }
    if let Some(e) = trouble {
        audio.error = format!("{}: {e}", ins.name);
    }

    // white keys, then the black ones over them
    let on = audio.band.on();
    let hover = resp.hover_pos().and_then(|p| hit(&notes, &rects, p));
    let painter = ui.painter_at(area);
    for black in [false, true] {
        for (n, (note, r)) in notes.iter().zip(&rects).enumerate() {
            if note.midi.is_some_and(is_black) != black {
                continue;
            }
            let lit = on.contains(&n);
            let (fill, ink, faint) = match (piano, black) {
                _ if lit => (theme::ORANGE, EBONY, EBONY),
                (true, false) => (IVORY, EBONY, Color32::from_gray(105)),
                (true, true) => (EBONY, IVORY, Color32::from_gray(165)),
                _ => (theme::CARD_HI, theme::TEXT, theme::MUTED),
            };
            let fill = if hover == Some(n) && !lit { fill.lerp_to_gamma(theme::ORANGE, 0.22) } else { fill };
            let round = if piano { egui::CornerRadius { sw: 5, se: 5, ..Default::default() } } else { egui::CornerRadius::same(10) };
            painter.rect(*r, round, fill, egui::Stroke::new(1.0_f32, if piano { EBONY } else { theme::EDGE }), egui::StrokeKind::Inside);
            let key = key_of(note, n, from).map(|k| k.symbol_or_name());
            if piano {
                let big = (r.width() * if black { 0.5 } else { 0.42 }).clamp(9.0, 16.0);
                painter.text(r.center_bottom() - egui::vec2(0.0, 8.0), Align2::CENTER_BOTTOM, &note.name, FontId::proportional(big), ink);
                if let Some(k) = key {
                    painter.text(r.center_bottom() - egui::vec2(0.0, 14.0 + big), Align2::CENTER_BOTTOM, k, FontId::proportional((big - 2.0).max(9.0)), faint);
                }
            } else {
                painter.text(r.center() - egui::vec2(0.0, 6.0), Align2::CENTER_CENTER, &note.name, FontId::proportional(20.0), ink);
                if let Some(k) = key {
                    painter.text(r.center_bottom() - egui::vec2(0.0, 10.0), Align2::CENTER_BOTTOM, k, FontId::proportional(12.0), faint);
                }
            }
        }
    }
    ui.add_space(8.0);
    ui.label(theme::muted("Click or touch a note, slide along them, or press the key shown on it. Each button is named for its note: C4 is middle C, and # is a sharp.").small());
    if !down.is_empty() {
        ui.ctx().request_repaint();
    }
    if let Some(tune) = audio.band.take_recorded() {
        st.fresh = Some(Fresh { tune, name: String::new(), section: 0, looped: false });
    }
    recorder(ui, st, ins, sections, audio)
}

/// Under the notes: record what is played, listen to it and keep it.
fn recorder(ui: &mut egui::Ui, st: &mut PlayState, ins: &'static Instrument, sections: &[String], audio: &mut AudioPlayer) -> Option<NewPad> {
    let mut keep = false;
    let mut drop = false;
    let mut record = false;
    ui.add_space(10.0);
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        if let Some(r) = audio.band.recording() {
            let (secs, count) = (r.time(std::time::Instant::now()), r.count());
            ui.horizontal(|ui| {
                if ui.button(egui::RichText::new("⏹ Stop recording").color(theme::BAD)).clicked() {
                    audio.band.stop_recording();
                }
                ui.label(if count == 0 { "Ready. It starts with your first note.".to_string() } else { format!("{} · {count} note{}", clock(secs), if count == 1 { "" } else { "s" }) });
            });
            return;
        }
        let Some(f) = &mut st.fresh else {
            ui.horizontal(|ui| {
                record = ui.button("⏺ Record a tune").on_hover_text("What you play next, to keep as a pad").clicked();
                ui.label(theme::muted(format!("Records the {} as you play it. Changing instruments or leaving this tab stops the recording.", ins.name.to_lowercase())).small());
            });
            return;
        };
        let what = by_id(&f.tune.instrument).map_or("", |i| i.name).to_lowercase();
        ui.label(egui::RichText::new(format!("Your {what} tune: {}, {} note{}", clock(f.tune.length().ceil()), f.tune.notes.len(), if f.tune.notes.len() == 1 { "" } else { "s" })).strong());
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            let on = audio.is_playing(std::path::Path::new(crate::audio::LISTENING));
            if ui.button(if on { "⏹ Stop" } else { "▶ Listen" }).clicked() {
                audio.toggle_tune(&f.tune, f.looped);
            }
            ui.add(theme::line_edit(&mut f.name).hint_text("Name it").desired_width(200.0));
            if let Some(shown) = sections.get(f.section).or(sections.first()) {
                egui::ComboBox::from_id_salt("tune_section").selected_text(shown).show_ui(ui, |ui| {
                    for (i, s) in sections.iter().enumerate() {
                        ui.selectable_value(&mut f.section, i, s);
                    }
                });
            }
            ui.checkbox(&mut f.looped, "Loop").on_hover_text("Play it over and over");
            keep = ui.add_enabled(!f.name.trim().is_empty(), theme::primary("Keep as a pad")).on_disabled_hover_text("Give it a name first").clicked();
            record = ui.button("⏺ Record again").on_hover_text("This tune is lost, if you haven't kept it").clicked();
            drop = ui.button("Throw away").clicked();
        });
    });
    if keep || drop || record {
        audio.stop_listening();
    }
    if record {
        audio.band.record(ins);
    }
    if drop || record {
        st.fresh = None;
    }
    if !keep {
        return None;
    }
    st.fresh.take().map(|f| NewPad { name: f.name.trim().to_string(), section: f.section, looped: f.looped, tune: f.tune })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_button_for_each_note() {
        let area = Rect::from_min_size(egui::pos2(10.0, 20.0), egui::vec2(900.0, 200.0));
        for ins in &ALL {
            let notes = ins.buttons();
            let rects = places(&notes, area);
            for (n, r) in rects.iter().enumerate() {
                assert!(area.expand(0.1).contains_rect(*r) && r.width() > 12.0, "{} {n}", ins.name);
                // its foot is its own
                let foot = egui::pos2(r.center().x, r.bottom() - 3.0);
                assert_eq!(hit(&notes, &rects, foot), Some(n), "{} {}", ins.name, notes[n].name);
            }
        }
    }

    /// Mouse, keys and recording on the screen itself. Opens the computer's
    /// sound, silently, so it is run by hand.
    #[test]
    #[ignore]
    fn played_and_recorded_on_the_screen() {
        use egui::{Event, Modifiers, PointerButton, Pos2};
        let ctx = egui::Context::default();
        let (mut st, mut audio, mut volumes) = (PlayState::default(), AudioPlayer::default(), BTreeMap::new());
        let area = Rect::from_min_size(Pos2::ZERO, egui::vec2(1200.0, 800.0));
        let mut frame = |events: Vec<Event>, st: &mut PlayState, audio: &mut AudioPlayer| {
            audio.tick();
            let input = egui::RawInput { screen_rect: Some(area), events, ..Default::default() };
            let out = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    show(ui, st, &mut volumes, 0, &["Music".to_string()], audio);
                });
            });
            std::thread::sleep(std::time::Duration::from_millis(20));
            // where each word is drawn
            out.shapes.iter().filter_map(|s| if let egui::Shape::Text(t) = &s.shape { Some((t.galley.text().to_string(), t.visual_bounding_rect().center())) } else { None }).collect::<Vec<_>>()
        };
        frame(vec![], &mut st, &mut audio);
        let words = frame(vec![], &mut st, &mut audio);
        let at = |w: &str| words.iter().find(|x| x.0 == w).unwrap_or_else(|| panic!("no {w}")).1;
        let button = |pos: Pos2, pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        let key = |key, pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE };

        let rec = at("⏺ Record a tune");
        frame(vec![Event::PointerMoved(rec)], &mut st, &mut audio);
        frame(vec![button(rec, true)], &mut st, &mut audio);
        frame(vec![button(rec, false)], &mut st, &mut audio);
        assert!(audio.band.recording().is_some());

        // press G3, slide to A3, let go
        let (g, a) = (at("G3"), at("A3"));
        frame(vec![Event::PointerMoved(g)], &mut st, &mut audio);
        frame(vec![button(g, true)], &mut st, &mut audio);
        assert_eq!(audio.band.on().len(), 1);
        frame(vec![Event::PointerMoved(a)], &mut st, &mut audio);
        frame(vec![button(a, false)], &mut st, &mut audio);
        // a black key, clicked and let go within one frame
        let sharp = at("C#4");
        frame(vec![Event::PointerMoved(sharp)], &mut st, &mut audio);
        frame(vec![button(sharp, true), button(sharp, false)], &mut st, &mut audio);
        frame(vec![], &mut st, &mut audio);
        assert!(audio.band.on().is_empty());
        // a chord on the keyboard: Q and E are C4 and E4
        frame(vec![key(Key::Q, true), key(Key::E, true)], &mut st, &mut audio);
        frame(vec![], &mut st, &mut audio);
        assert_eq!(audio.band.on().len(), 2);
        frame(vec![key(Key::Q, false), key(Key::E, false)], &mut st, &mut audio);
        assert!(audio.band.on().is_empty());

        // another instrument in hand ends the recording
        let flute = at("Flute");
        frame(vec![Event::PointerMoved(flute)], &mut st, &mut audio);
        frame(vec![button(flute, true)], &mut st, &mut audio);
        frame(vec![button(flute, false)], &mut st, &mut audio);
        frame(vec![], &mut st, &mut audio);
        let f = st.fresh.as_ref().expect("a tune");
        let names: Vec<&str> = f.tune.notes.iter().map(|n| n.note.as_str()).collect();
        assert_eq!((f.tune.instrument.as_str(), names), ("lute", vec!["G3", "A3", "C#4", "C4", "E4"]));
        assert!(f.tune.notes.iter().all(|n| n.held > 0.0));
    }

    #[test]
    fn the_keyboard_reaches_the_notes() {
        let ins = by_id("lute").unwrap();
        let notes = ins.buttons();
        let from = first_c(ins);
        assert_eq!((note_name(from).as_str(), reaches(ins, from)), ("C3", 29));
        let c4 = notes.iter().position(|n| n.name == "C4").unwrap();
        assert_eq!(key_of(&notes[c4], c4, from), Some(Key::Q));
        assert_eq!(key_of(&notes[0], 0, from), None);
        assert_eq!(key_of(&notes[0], 0, from - 12), Some(Key::B), "an octave down");
        for ins in ALL.iter().filter(|i| !matches!(i.notes, Notes::Keys(..))) {
            assert!(ins.buttons().iter().enumerate().all(|(i, n)| key_of(n, i, 60).is_some()), "{}", ins.name);
        }
    }
}
