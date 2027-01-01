//! Development aid: with `DND_DM_SHOT=<file.bmp>` set, the app saves a
//! picture of its own window a moment after starting and then closes. Used
//! to check the interface where the screen cannot be captured.
//! `DND_DM_SHOT_SIZE`, `DND_DM_VIEW`, `DND_DM_SELECT` and `DND_DM_CAMPAIGN`
//! choose the window size, tab, selected combatant and campaign folder;
//! `DND_DM_TREASURE=<challenge>` rolls a hoard twice on the DM Tools page;
//! `DND_DM_TOOLS=traps` opens Traps & hazards there (`DND_DM_SELECT` a trap),
//! `DND_DM_TOOLS=downtime` the Downtime (`DND_DM_DOWNTIME=<activity>` resolves one); `DND_DM_TOOLS=weather` the Weather (`DND_DM_WEATHER=<°F>`: a stormy day).
//! `DND_DM_TRAP=<trap id>` puts a hidden trap beside the first token on the
//! Map screen and opens its window.
//! `DND_DM_TAROT_TAB=deck` opens the tarot deck page (`encounters`: the
//! encounter cards, with `DND_DM_SELECT` the card open) and `DND_DM_TAROT_DRAW=n`
//! draws n cards (and a curse) on the tarot page.
//! `DND_DM_SHOT_POINTER=x,y` puts the mouse pointer there (in points), so
//! what only shows on hover, like the floating scroll bars, is in the picture.
//! With `DND_DM_SHOT_CLICK=1` it is clicked too, and then each place of
//! `DND_DM_SHOT_THEN=x,y;x,y`.
//! `DND_DM_TABLE=1` draws the Table map over the window (it has one of its
//! own otherwise, which can't take its picture).
//! `DND_DM_CAST=<spell id>` has the selected combatant aim that spell on the
//! Map screen; with `DND_DM_SHOT_SPELL=<seconds>` it is cast, and the picture
//! taken that long into its animation.

use eframe::egui;

/// `DND_DM_SHOT_SIZE=900x600` opens the window at that size (in points)
/// instead of the default, to check the layout in a small window.
pub fn size_from_env() -> Option<[f32; 2]> {
    let v = std::env::var("DND_DM_SHOT_SIZE").ok()?;
    let (w, h) = v.split_once('x')?;
    Some([w.trim().parse().ok()?, h.trim().parse().ok()?])
}

#[derive(Default)]
pub struct Shot {
    path: Option<String>,
    frames: u32,
    asked: bool,
    pointer: Option<egui::Pos2>,
    /// `DND_DM_SHOT_THEN=x,y;x,y`: places clicked after that, one by one.
    then: Vec<egui::Pos2>,
}

/// Frames between one click and the next.
const STEP: u32 = 12;

fn place(v: &str) -> Option<egui::Pos2> {
    let (x, y) = v.split_once(',')?;
    Some(egui::pos2(x.trim().parse().ok()?, y.trim().parse().ok()?))
}

impl Shot {
    pub fn from_env() -> Self {
        let path = std::env::var("DND_DM_SHOT").ok().filter(|p| !p.is_empty());
        let var = |name: &str| path.as_ref().and_then(|_| std::env::var(name).ok());
        let pointer = var("DND_DM_SHOT_POINTER").and_then(|v| place(&v));
        let then = var("DND_DM_SHOT_THEN").map(|v| v.split(';').filter_map(place).collect()).unwrap_or_default();
        Self { path, frames: 0, asked: false, pointer, then }
    }

    /// During a picture-taking run, the pointer stays where `DND_DM_SHOT_POINTER`
    /// says, whatever the real mouse does.
    pub fn pointer(&self, raw_input: &mut egui::RawInput) {
        if let (Some(_), Some(p)) = (&self.path, self.pointer) {
            raw_input.events.retain(|e| !matches!(e, egui::Event::PointerMoved(_) | egui::Event::PointerGone));
            // late enough for a web graph to have settled, with frames left to show the result
            const PRESS: u32 = 32;
            const RELEASE: u32 = 36;
            let round = (self.frames.saturating_sub(PRESS) / STEP) as usize;
            if let Some(&p) = round.checked_sub(1).and_then(|i| self.then.get(i.min(self.then.len().max(1) - 1))) {
                raw_input.events.push(egui::Event::PointerMoved(p));
                let at = self.frames - PRESS - round as u32 * STEP;
                if round <= self.then.len() && (at == 4 || at == 8) {
                    raw_input.events.push(egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed: at == 4, modifiers: Default::default() });
                }
                return;
            }
            let env = |name: &str| std::env::var(name).ok();
            // DND_DM_SHOT_DRAG=x,y: and drags by that much while the button is down
            let drag = env("DND_DM_SHOT_DRAG").and_then(|v| v.split_once(',').and_then(|(x, y)| Some(egui::vec2(x.trim().parse().ok()?, y.trim().parse().ok()?))));
            let moved = (self.frames.saturating_sub(PRESS) as f32 / (RELEASE - PRESS) as f32).min(1.0);
            let p = p + drag.unwrap_or_default() * moved;
            raw_input.events.push(egui::Event::PointerMoved(p));
            // DND_DM_SHOT_CLICK=1: and clicks there once
            if (self.frames == PRESS || self.frames == RELEASE) && (drag.is_some() || env("DND_DM_SHOT_CLICK").is_some()) {
                raw_input.events.push(egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed: self.frames == PRESS, modifiers: Default::default() });
            }
            // DND_DM_SHOT_SCROLL=<points>: and turns the wheel there
            if let Some(y) = env("DND_DM_SHOT_SCROLL").and_then(|v| v.parse::<f32>().ok()).filter(|_| self.frames == PRESS) {
                raw_input.events.push(egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: egui::vec2(0.0, y), modifiers: Default::default() });
            }
        }
    }

    pub fn tick(&mut self, ctx: &egui::Context, spell_age: Option<f32>) {
        let Some(path) = self.path.clone() else { return };
        self.frames += 1;
        // `DND_DM_SHOT_ZOOM=1.5` mimics Windows display scaling
        if self.frames == 1 {
            if let Some(z) = std::env::var("DND_DM_SHOT_ZOOM").ok().and_then(|v| v.parse::<f32>().ok()) {
                ctx.set_zoom_factor(z);
            }
        }
        ctx.request_repaint();
        // `DND_DM_SHOT_SPELL=0.6`: that long into the first spell on the map
        let now = match std::env::var("DND_DM_SHOT_SPELL").ok().and_then(|v| v.parse::<f32>().ok()) {
            Some(at) => !self.asked && spell_age.is_some_and(|a| a >= at),
            None => self.frames == 45 + self.then.len() as u32 * STEP,
        };
        if now {
            self.asked = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
        }
        let image = ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });
        if let Some(img) = image {
            let (w, h) = (img.size[0], img.size[1]);
            let row = (w * 3 + 3) / 4 * 4;
            let mut out = Vec::with_capacity(54 + row * h);
            out.extend_from_slice(b"BM");
            out.extend_from_slice(&((54 + row * h) as u32).to_le_bytes());
            out.extend_from_slice(&[0; 4]);
            out.extend_from_slice(&54u32.to_le_bytes());
            out.extend_from_slice(&40u32.to_le_bytes());
            out.extend_from_slice(&(w as i32).to_le_bytes());
            out.extend_from_slice(&(h as i32).to_le_bytes());
            out.extend_from_slice(&1u16.to_le_bytes());
            out.extend_from_slice(&24u16.to_le_bytes());
            out.extend_from_slice(&[0; 24]);
            for y in (0..h).rev() {
                for x in 0..w {
                    let c = img.pixels[y * w + x];
                    out.extend_from_slice(&[c.b(), c.g(), c.r()]);
                }
                out.extend(std::iter::repeat(0).take(row - w * 3));
            }
            let _ = std::fs::write(&path, out);
            self.path = None;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}
