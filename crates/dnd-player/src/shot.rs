//! Development aid: with `DND_PLAYER_SHOT=<file.bmp>` set, the app saves a
//! picture of its own window a moment after starting and then closes. Used
//! to check the interface where the screen cannot be captured.


#[derive(Default)]
pub struct Shot {
    path: Option<String>,
    frames: u32,
    asked: bool,
}

impl Shot {
    pub fn from_env() -> Self {
        Self { path: std::env::var("DND_PLAYER_SHOT").ok().filter(|p| !p.is_empty()), frames: 0, asked: false }
    }

    pub fn tick(&mut self, ctx: &egui::Context, spell_age: Option<f32>) {
        let Some(path) = self.path.clone() else { return };
        self.frames += 1;
        ctx.request_repaint();
        // `DND_PLAYER_SHOT_SPELL=0.6`: that long into the first spell on the map
        let now = match std::env::var("DND_PLAYER_SHOT_SPELL").ok().and_then(|v| v.parse::<f32>().ok()) {
            Some(at) => !self.asked && spell_age.is_some_and(|a| a >= at),
            None => self.frames == 150,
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
