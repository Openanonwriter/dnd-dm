//! Painted models as tokens: the DM app draws each model on the map once in
//! every way it can face (`paint::facings_for`), on a thread of its own, and
//! again whenever the model or its paint changes. The map, here and in the
//! players' apps, shows those pictures; the model itself never leaves.

use crate::app::DmApp;
use eframe::egui;
use dnd_core::model::Model3d;
use dnd_core::paint::{facings_for, facings_stale, Painted};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};

/// Pixels a side of each facing picture.
pub const CELL: usize = 256;
/// How many models are drawn at once.
const AT_ONCE: usize = 2;
/// How often (seconds) the map is looked over for models to draw.
const EVERY: f64 = 2.0;

type Done = (PathBuf, Result<(), String>);

pub struct Models {
    busy: HashSet<PathBuf>,
    /// Those that couldn't be drawn, not tried again until they change.
    failed: HashMap<PathBuf, Option<std::time::SystemTime>>,
    tx: Sender<Done>,
    rx: Receiver<Done>,
    looked: Option<f64>,
    /// The facing pictures loaded for the map, by key (`TokenView::model`).
    loaded: HashMap<String, Option<egui::TextureHandle>>,
}

impl Default for Models {
    fn default() -> Self {
        let (tx, rx) = channel();
        Self { busy: HashSet::new(), failed: HashMap::new(), tx, rx, looked: None, loaded: HashMap::new() }
    }
}

impl Models {
    /// Is a model being drawn?
    pub fn busy(&self) -> bool {
        !self.busy.is_empty()
    }

    /// The facing pictures `key` names, from `file`, loaded once.
    pub fn texture(&mut self, ctx: &egui::Context, key: &str, file: impl FnOnce() -> Option<PathBuf>) -> Option<egui::TextureId> {
        if let Some(t) = self.loaded.get(key) {
            return t.as_ref().map(|t| t.id());
        }
        let tex = file().and_then(|f| image::open(&f).ok()).map(|img| {
            let rgba = img.to_rgba8();
            let pixels = egui::ColorImage::from_rgba_unmultiplied([rgba.width() as usize, rgba.height() as usize], rgba.as_raw());
            ctx.load_texture(format!("model {key}"), pixels, egui::TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..egui::TextureOptions::LINEAR })
        });
        // a key is the pictures as they were made: an older one isn't wanted again
        if self.loaded.len() > 200 {
            self.loaded.clear();
        }
        self.loaded.insert(key.to_string(), tex.clone());
        tex.map(|t| t.id())
    }
}

fn changed(stl: &Path) -> Option<std::time::SystemTime> {
    let when = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    [when(stl), when(&dnd_core::paint::path_for(stl))].into_iter().flatten().max()
}

/// Draw a model's facing pictures and save them beside it, whole or not at all.
pub fn make(stl: &Path, model: &Model3d) -> Result<(), String> {
    let painted = Painted::open(stl)?;
    let img = dnd_mapview::model3d::facings(&painted, model.tip, model.turn, CELL);
    let mut bytes = Vec::with_capacity(img.pixels.len() * 4);
    for p in &img.pixels {
        bytes.extend(p.to_srgba_unmultiplied());
    }
    let rgba = image::RgbaImage::from_raw(img.size[0] as u32, img.size[1] as u32, bytes).ok_or("the pictures came out the wrong size")?;
    let to = facings_for(stl);
    let tmp = to.with_extension("tmp.png");
    let saved = rgba.save_with_format(&tmp, image::ImageFormat::Png).map_err(|e| e.to_string()).and_then(|_| std::fs::rename(&tmp, &to).map_err(|e| e.to_string()));
    if saved.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    saved.map_err(|e| format!("can't save the model's token pictures: {e}"))
}

/// Pick up the models drawn, and start on any on the map that need it.
pub fn tick(app: &mut DmApp, ctx: &egui::Context) {
    let now = ctx.input(|i| i.time);
    let m = &mut app.map.models;
    let mut done = false;
    while let Ok((stl, result)) = m.rx.try_recv() {
        m.busy.remove(&stl);
        done = true;
        if let Err(e) = result {
            eprintln!("{}: {e}", stl.display());
            m.failed.insert(stl.clone(), changed(&stl));
        }
    }
    if done {
        // the map shows them, and the players' apps are told
        app.world.write().unwrap().revision += 1;
        ctx.request_repaint();
    }
    if m.looked.is_some_and(|t| now - t < EVERY) {
        return;
    }
    m.looked = Some(now);
    let wanted = app.world.read().unwrap().models_on_map();
    for (stl, model) in wanted {
        if m.busy.len() >= AT_ONCE {
            break;
        }
        if m.busy.contains(&stl) || m.failed.get(&stl).is_some_and(|t| *t == changed(&stl)) || !facings_stale(&stl) {
            continue;
        }
        m.busy.insert(stl.clone());
        let tx = m.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = make(&stl, &model);
            let _ = tx.send((stl, result));
            ctx.request_repaint();
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_models_pictures_are_made_once_and_again_after_painting() {
        let dir = std::env::temp_dir().join(format!("dnd_facings_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // a box 1 × 1 × 3, standing
        let at = |i: usize| -> [f32; 3] { [(i & 1) as f32, (i >> 1 & 1) as f32, (i >> 2 & 1) as f32 * 3.0] };
        let faces = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
        let mesh = dnd_core::stl::Mesh { tris: faces.iter().flat_map(|f| [[at(f[0]), at(f[1]), at(f[2])], [at(f[0]), at(f[2]), at(f[3])]]).collect() };
        let stl = dir.join("box.stl");
        Painted::new(&mesh).save(&stl).unwrap();
        std::fs::write(&stl, b"").unwrap(); // the paint file holds the model
        assert!(facings_stale(&stl));
        make(&stl, &Model3d::default()).unwrap();
        assert!(!facings_stale(&stl));
        let img = image::open(facings_for(&stl)).unwrap();
        assert_eq!((img.width(), img.height()), (CELL as u32 * 4, CELL as u32 * 4));
        assert!(img.to_rgba8().pixels().any(|p| p[3] == 255), "the model shows");
        assert!(!dir.join("box.facings.tmp.png").exists());
        // painting it again makes them out of date
        std::thread::sleep(std::time::Duration::from_millis(20));
        let mut p = Painted::open(&stl).unwrap();
        p.colors[0] = [200, 0, 0];
        p.save(&stl).unwrap();
        assert!(facings_stale(&stl));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
