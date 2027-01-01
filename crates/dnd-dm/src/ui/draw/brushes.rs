//! The map maker's brush library: packs (`.abr` files) turned into pictures in
//! `homebrew/brushes/<pack>/`, and those pictures coloured for the screen.
//!
//! A brush picture is a PNG in grey and see-through: dark where the ink is,
//! white inside the drawing, clear around it. So other programs show it right
//! too, and the app can give the ink and what is behind it any colour.

use dnd_core::drawing::Rgb;
use eframe::egui;
use image::{GrayAlphaImage, GrayImage, Luma, LumaA};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, sync_channel, Receiver, Sender};
use std::sync::{Arc, Mutex};

/// The longest side a brush's picture keeps. Packs come much bigger, but a
/// stamp is seldom this wide on a map.
const KEEP: u32 = 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entry {
    pub file: String,
    pub name: String,
    pub w: u32,
    pub h: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Pack {
    #[serde(skip)]
    pub folder: String,
    pub name: String,
    #[serde(default)]
    pub brushes: Vec<Entry>,
}

/// One brush of the library, as stamps name it.
#[derive(Debug, Clone)]
pub struct Found {
    pub id: String,
    pub name: String,
    pub pack: usize,
    /// Its sides, the longer one being 1.
    pub shape: egui::Vec2,
}

#[derive(Default)]
pub struct Library {
    pub packs: Vec<Pack>,
    pub all: Vec<Found>,
    by_id: HashMap<String, usize>,
}

impl Library {
    pub fn load(dir: &Path) -> Self {
        let mut packs: Vec<Pack> = std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let folder = e.file_name().to_string_lossy().to_string();
                let text = std::fs::read_to_string(e.path().join("pack.toml")).ok().filter(|_| !folder.starts_with('.'))?;
                Some(Pack { folder, ..toml::from_str(&text).ok()? })
            })
            .collect();
        packs.sort_by_key(|p| p.name.to_lowercase());
        let mut all = Vec::new();
        for (i, p) in packs.iter().enumerate() {
            for b in &p.brushes {
                let long = b.w.max(b.h).max(1) as f32;
                all.push(Found { id: format!("{}/{}", p.folder, b.file), name: b.name.clone(), pack: i, shape: egui::vec2(b.w as f32 / long, b.h as f32 / long) });
            }
        }
        let by_id = all.iter().enumerate().map(|(i, f)| (f.id.clone(), i)).collect();
        Self { packs, all, by_id }
    }

    pub fn get(&self, id: &str) -> Option<&Found> {
        self.by_id.get(id).map(|i| &self.all[*i])
    }
}

/// Where a stamp's picture is. Nothing outside the brushes folder is read.
pub fn file_of(dir: &Path, id: &str) -> Option<PathBuf> {
    let (pack, file) = id.split_once('/')?;
    let plain = |s: &str| !s.is_empty() && !s.starts_with('.') && !s.contains(['/', '\\', ':']);
    (plain(pack) && plain(file)).then(|| dir.join(pack).join(format!("{file}.png")))
}

/// Make a library picture from a brush's ink: the empty margin off, made
/// smaller, and the inside of the drawing found.
fn prepare(b: dnd_core::abr::Brush) -> Option<GrayAlphaImage> {
    let (w, h) = (b.w, b.h);
    let inked = |v: &u8| *v > 12;
    let rows: Vec<bool> = b.ink.chunks(w).map(|r| r.iter().any(inked)).collect();
    let (y0, y1) = (rows.iter().position(|r| *r)?, rows.iter().rposition(|r| *r)?);
    let mut x0 = w;
    let mut x1 = 0;
    for r in b.ink.chunks(w) {
        if let (Some(a), Some(z)) = (r.iter().position(inked), r.iter().rposition(inked)) {
            (x0, x1) = (x0.min(a), x1.max(z));
        }
    }
    let ink = GrayImage::from_raw(w as u32, h as u32, b.ink)?;
    let ink = image::imageops::crop_imm(&ink, x0 as u32, y0 as u32, (x1 - x0 + 1) as u32, (y1 - y0 + 1) as u32).to_image();
    let (w, h) = ink.dimensions();
    let long = w.max(h);
    let ink = if long > KEEP {
        let s = |v: u32| ((v as f32 * KEEP as f32 / long as f32).round() as u32).max(1);
        image::imageops::resize(&ink, s(w), s(h), image::imageops::FilterType::Triangle)
    } else {
        ink
    };
    let body = body(&ink);
    Some(GrayAlphaImage::from_fn(ink.width(), ink.height(), |x, y| {
        let i = ink.get_pixel(x, y).0[0];
        let b = body.get_pixel(x, y).0[0] as u32;
        LumaA([255 - i, (i as u32 + b * (255 - i as u32) / 255) as u8])
    }))
}

/// Steps to the nearest marked pixel, in thirds of a pixel.
fn steps(marked: &[bool], w: usize) -> Vec<i32> {
    let h = marked.len() / w;
    let mut d: Vec<i32> = marked.iter().map(|m| if *m { 0 } else { 1 << 20 }).collect();
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let mut v = d[i];
            if x > 0 {
                v = v.min(d[i - 1] + 3);
            }
            if y > 0 {
                v = v.min(d[i - w] + 3);
                if x > 0 {
                    v = v.min(d[i - w - 1] + 4);
                }
                if x + 1 < w {
                    v = v.min(d[i - w + 1] + 4);
                }
            }
            d[i] = v;
        }
    }
    for y in (0..h).rev() {
        for x in (0..w).rev() {
            let i = y * w + x;
            let mut v = d[i];
            if x + 1 < w {
                v = v.min(d[i + 1] + 3);
            }
            if y + 1 < h {
                v = v.min(d[i + w] + 3);
                if x > 0 {
                    v = v.min(d[i + w - 1] + 4);
                }
                if x + 1 < w {
                    v = v.min(d[i + w + 1] + 4);
                }
            }
            d[i] = v;
        }
    }
    d
}

/// The inside of a line drawing: what can't be reached from around it, with
/// small gaps in the lines taken as closed.
fn body(ink: &GrayImage) -> GrayImage {
    /// The size it is worked out at, and the gap closed at that size.
    const SMALL: u32 = 256;
    const GAP: i32 = 7 * 3;
    const PAD: usize = 12;
    let (iw, ih) = ink.dimensions();
    let k = (iw.max(ih) as f32 / SMALL as f32).max(1.0);
    let (w, h) = ((iw as f32 / k).ceil() as usize + PAD * 2, (ih as f32 / k).ceil() as usize + PAD * 2);
    let mut solid = vec![false; w * h];
    for (x, y, p) in ink.enumerate_pixels() {
        if p.0[0] > 96 {
            solid[((y as f32 / k) as usize + PAD) * w + (x as f32 / k) as usize + PAD] = true;
        }
    }
    let near = steps(&solid, w);
    let mut out = vec![false; w * h];
    let mut todo = vec![0usize];
    out[0] = true;
    while let Some(i) = todo.pop() {
        let (x, y) = (i % w, i / w);
        let mut go = |j: usize| {
            if !out[j] && near[j] > GAP {
                out[j] = true;
                todo.push(j);
            }
        };
        if x > 0 {
            go(i - 1);
        }
        if x + 1 < w {
            go(i + 1);
        }
        if y > 0 {
            go(i - w);
        }
        if y + 1 < h {
            go(i + w);
        }
    }
    let from_out = steps(&out, w);
    // read between the small pixels, for a soft edge
    GrayImage::from_fn(iw, ih, |x, y| {
        let (fx, fy) = ((x as f32 + 0.5) / k - 0.5 + PAD as f32, (y as f32 + 0.5) / k - 0.5 + PAD as f32);
        let (x0, y0) = (fx as usize, fy as usize);
        let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
        let at = |x: usize, y: usize| from_out[y.min(h - 1) * w + x.min(w - 1)].min(GAP * 4) as f32;
        let v = (at(x0, y0) * (1.0 - tx) + at(x0 + 1, y0) * tx) * (1.0 - ty) + (at(x0, y0 + 1) * (1.0 - tx) + at(x0 + 1, y0 + 1) * tx) * ty;
        Luma([(((v - GAP as f32) / 3.0).clamp(0.0, 1.0) * 255.0) as u8])
    })
}

/// How a pack is called: its file's name without what shops put after it.
fn pack_name(file: &Path) -> String {
    let stem = file.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let name = stem.trim_end_matches("(F)").replace('_', " ").trim().to_string();
    if name.is_empty() {
        "Brushes".into()
    } else {
        name
    }
}

/// Read a pack and put its brushes in the library folder `dir`. It only
/// appears there once all of it is in. Returns the pack's name and how many
/// brushes it has.
pub fn import(file: &Path, dir: &Path, progress: &(dyn Fn(f32) + Sync)) -> Result<(String, usize), String> {
    let name = pack_name(file);
    let slug = dnd_core::Character::slug(&name);
    let slug = if slug.is_empty() { "brushes".to_string() } else { slug };
    let to = dir.join(&slug);
    if to.exists() {
        return Err(format!("{name} is already in the library"));
    }
    let bytes = std::fs::read(file).map_err(|e| format!("can't read {}: {e}", file.display()))?;
    let part = dir.join(format!(".{slug}.{}", std::process::id()));
    std::fs::create_dir_all(&part).map_err(|e| format!("can't make {}: {e}", part.display()))?;
    let workers = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(2).div_ceil(2).clamp(1, 6);
    // a few at a time: they are big before they are made smaller
    let (tx, rx) = sync_channel::<(usize, dnd_core::abr::Brush)>(2);
    let rx = Mutex::new(rx);
    let made: Mutex<Vec<(usize, Entry)>> = Mutex::new(Vec::new());
    let failed: Mutex<Option<String>> = Mutex::new(None);
    let read = std::thread::scope(|s| {
        for _ in 0..workers {
            s.spawn(|| loop {
                let got = rx.lock().unwrap().recv();
                let Ok((i, b)) = got else { break };
                let name = b.name.clone();
                let Some(img) = prepare(b) else { continue };
                let slug: String = dnd_core::Character::slug(&name).chars().take(40).collect();
                let file = format!("{:03}_{slug}", i + 1);
                match img.save(part.join(format!("{file}.png"))) {
                    Ok(()) => made.lock().unwrap().push((i, Entry { file, name, w: img.width(), h: img.height() })),
                    Err(e) => *failed.lock().unwrap() = Some(format!("can't write the brush '{name}': {e}")),
                }
            });
        }
        let mut i = 0;
        let r = dnd_core::abr::read(&bytes, |b, at| {
            let _ = tx.send((i, b));
            i += 1;
            progress(at);
        });
        drop(tx);
        r
    });
    let mut made = made.into_inner().unwrap();
    made.sort_by_key(|m| m.0);
    let done = match (read, failed.into_inner().unwrap()) {
        (Err(e), _) => Err(format!("{}: {e:#}", file.file_name().unwrap_or_default().to_string_lossy())),
        (_, Some(e)) => Err(e),
        _ if made.is_empty() => Err(format!("{name} has no brushes with anything on them")),
        _ => {
            let n = made.len();
            let pack = Pack { folder: String::new(), name: name.clone(), brushes: made.into_iter().map(|m| m.1).collect() };
            toml::to_string(&pack)
                .map_err(|e| e.to_string())
                .and_then(|t| std::fs::write(part.join("pack.toml"), t).map_err(|e| e.to_string()))
                .and_then(|_| std::fs::rename(&part, &to).map_err(|e| e.to_string()))
                .map(|_| (name, n))
        }
    };
    if done.is_err() {
        // only what this import wrote
        let _ = std::fs::remove_dir_all(&part);
    }
    done
}

/// Write a pack's brushes as see-through pictures other drawing programs can
/// open: black ink, nothing behind it. Returns the folder.
pub fn export_pack(pack: &Pack, dir: &Path, exports: &Path, progress: &dyn Fn(f32)) -> Result<PathBuf, String> {
    let clean = |s: &str| -> String { s.chars().map(|c| if c.is_alphanumeric() || " -_".contains(c) { c } else { '_' }).collect::<String>().trim().to_string() };
    let to = exports.join("brushes").join(clean(&pack.name));
    std::fs::create_dir_all(&to).map_err(|e| format!("can't make {}: {e}", to.display()))?;
    for (i, b) in pack.brushes.iter().enumerate() {
        progress(i as f32 / pack.brushes.len() as f32);
        let from = dir.join(&pack.folder).join(format!("{}.png", b.file));
        let img = image::open(&from).map_err(|e| format!("can't read {}: {e}", from.display()))?.to_luma_alpha8();
        let ink = GrayAlphaImage::from_fn(img.width(), img.height(), |x, y| LumaA([0, 255 - img.get_pixel(x, y).0[0]]));
        let path = to.join(format!("{:03} {}.png", i + 1, clean(&b.name)));
        ink.save(&path).map_err(|e| format!("can't write {}: {e}", path.display()))?;
    }
    Ok(to)
}

/// A brush pixel in its colours: ink over what is behind it, the colour
/// already multiplied by how solid it is.
pub fn tinted(p: &LumaA<u8>, ink: Rgb, behind: Option<Rgb>) -> [f32; 4] {
    let (i, a) = (1.0 - p.0[0] as f32 / 255.0, p.0[1] as f32 / 255.0);
    let b = if behind.is_some() { (a - i).max(0.0) } else { 0.0 };
    let back = behind.unwrap_or([0; 3]);
    let c = |k: usize| ink[k] as f32 * i + back[k] as f32 * b;
    [c(0), c(1), c(2), i + b]
}

/// A brush in its colours, at one of a few sizes.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Look {
    pub brush: String,
    pub ink: Rgb,
    pub behind: Option<Rgb>,
    pub side: u32,
}

const SIDES: [u32; 3] = [128, 512, 1024];
/// How much picture memory the stamps may take before those not on screen
/// are let go.
const ROOM: usize = 400 << 20;

struct Held {
    tex: Option<egui::TextureHandle>,
    seen: u64,
    bytes: usize,
}

/// Stamps ready to draw, read and coloured on other threads.
pub struct Stamps {
    held: HashMap<Look, Held>,
    ask: Sender<Look>,
    got: Receiver<(Look, Option<egui::ColorImage>)>,
    waiting: usize,
    frame: u64,
}

impl Stamps {
    pub fn new(dir: PathBuf, ctx: egui::Context) -> Self {
        let (ask, jobs) = channel::<Look>();
        let (done, got) = channel();
        let jobs = Arc::new(Mutex::new(jobs));
        for _ in 0..3 {
            let (jobs, done, dir, ctx) = (jobs.clone(), done.clone(), dir.clone(), ctx.clone());
            std::thread::spawn(move || loop {
                let job = jobs.lock().unwrap().recv();
                let Ok(look) = job else { break };
                let img = file_of(&dir, &look.brush).and_then(|f| image::open(f).ok()).map(|i| {
                    let i = if i.width().max(i.height()) > look.side { i.thumbnail(look.side, look.side) } else { i };
                    let i = i.to_luma_alpha8();
                    let pixels = i
                        .pixels()
                        .map(|p| {
                            let c = tinted(p, look.ink, look.behind);
                            egui::Color32::from_rgba_premultiplied(c[0] as u8, c[1] as u8, c[2] as u8, (c[3] * 255.0) as u8)
                        })
                        .collect();
                    egui::ColorImage { size: [i.width() as usize, i.height() as usize], pixels }
                });
                if done.send((look, img)).is_err() {
                    break;
                }
                ctx.request_repaint();
            });
        }
        Self { held: HashMap::new(), ask, got, waiting: 0, frame: 0 }
    }

    /// Take in what the other threads finished; once a frame.
    pub fn tick(&mut self, ctx: &egui::Context) {
        self.frame += 1;
        while let Ok((look, img)) = self.got.try_recv() {
            self.waiting = self.waiting.saturating_sub(1);
            let Some(h) = self.held.get_mut(&look) else { continue };
            if let Some(img) = img {
                h.bytes = img.pixels.len() * 4 * 4 / 3;
                h.tex = Some(ctx.load_texture(&look.brush, img, egui::TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..egui::TextureOptions::LINEAR }));
            }
        }
        let mut total: usize = self.held.values().map(|h| h.bytes).sum();
        if total > ROOM {
            let mut old: Vec<(u64, usize, Look)> = self.held.iter().filter(|(_, h)| h.tex.is_some() && h.seen + 2 < self.frame).map(|(k, h)| (h.seen, h.bytes, k.clone())).collect();
            old.sort_by_key(|o| o.0);
            for (_, bytes, k) in old {
                if total <= ROOM * 3 / 4 {
                    break;
                }
                total -= bytes;
                self.held.remove(&k);
            }
        }
    }

    pub fn loading(&self) -> bool {
        self.waiting > 0
    }

    /// The picture of a brush for about `pixels` on the screen; another size
    /// of it while that one is being read.
    pub fn get(&mut self, brush: &str, ink: Rgb, behind: Option<Rgb>, pixels: f32) -> Option<egui::TextureId> {
        let side = *SIDES.iter().find(|s| **s as f32 >= pixels * 0.9).unwrap_or(&SIDES[2]);
        let mut look = Look { brush: brush.to_string(), ink, behind, side };
        let frame = self.frame;
        let (ask, waiting) = (&self.ask, &mut self.waiting);
        let h = self.held.entry(look.clone()).or_insert_with(|| {
            let _ = ask.send(look.clone());
            *waiting += 1;
            Held { tex: None, seen: frame, bytes: 0 }
        });
        h.seen = frame;
        if let Some(t) = &h.tex {
            return Some(t.id());
        }
        SIDES.iter().find_map(|s| {
            look.side = *s;
            let h = self.held.get_mut(&look)?;
            h.seen = frame;
            h.tex.as_ref().map(|t| t.id())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A ring of ink, `gap` of it left open, in a wide empty margin.
    fn ring(gap: bool) -> dnd_core::abr::Brush {
        let (w, h) = (1200usize, 1000usize);
        let ink = (0..w * h)
            .map(|i| {
                let (x, y) = ((i % w) as f32 - 600.0, (i / w) as f32 - 500.0);
                let on = (x.hypot(y) - 300.0).abs() < 6.0 && !(gap && x > 0.0 && y.abs() < 12.0);
                if on { 255 } else { 0 }
            })
            .collect();
        dnd_core::abr::Brush { name: "Ring".into(), w, h, ink }
    }

    #[test]
    fn the_inside_of_a_drawing_is_filled_and_the_margin_is_cut() {
        for gap in [false, true] {
            let i = prepare(ring(gap)).unwrap();
            assert!((606..=613).contains(&i.width()) && (606..=613).contains(&i.height()), "{:?}", i.dimensions());
            let m = i.width() / 2;
            assert_eq!(i.get_pixel(m, m).0, [255, 255], "white inside");
            assert_eq!(i.get_pixel(4, 4).0[1], 0, "clear around");
            assert_eq!(i.get_pixel(m, 5).0, [0, 255], "the line");
        }
        assert!(prepare(dnd_core::abr::Brush { name: String::new(), w: 4, h: 4, ink: vec![0; 16] }).is_none());
    }

    #[test]
    fn a_stamp_is_coloured_and_stays_in_its_folder() {
        let (ink, land) = ([40, 20, 10], [100, 200, 50]);
        assert_eq!(tinted(&LumaA([0, 255]), ink, Some(land)), [40.0, 20.0, 10.0, 1.0]);
        assert_eq!(tinted(&LumaA([255, 255]), ink, Some(land)), [100.0, 200.0, 50.0, 1.0]);
        assert_eq!(tinted(&LumaA([255, 255]), ink, None)[3], 0.0);
        let d = Path::new("brushes");
        assert!(file_of(d, "coasts/001_island").is_some());
        for bad in ["../secret", "coasts/../../x", "coasts/..\\x", "island", "c:/x", "/x"] {
            assert!(file_of(d, bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn a_pack_is_put_in_the_library_once() {
        let dir = std::env::temp_dir().join(format!("dnd_brushes_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // an old-style pack: one 3×2 brush of even ink
        let mut body = vec![0u8; 15];
        for v in [0i32, 0, 2, 3] {
            body.extend(v.to_be_bytes());
        }
        body.extend([0, 8, 0]);
        body.extend([255; 6]);
        let mut f = vec![0, 1, 0, 1, 0, 2];
        f.extend((body.len() as u32).to_be_bytes());
        f.extend(&body);
        let file = dir.join("Sea_Caves(F).abr");
        std::fs::write(&file, f).unwrap();
        let lib = dir.join("brushes");
        assert_eq!(import(&file, &lib, &|_| {}).unwrap(), ("Sea Caves".to_string(), 1));
        assert!(import(&file, &lib, &|_| {}).is_err(), "already there");
        let l = Library::load(&lib);
        assert_eq!((l.packs.len(), l.all.len()), (1, 1));
        let b = &l.all[0];
        assert!(file_of(&lib, &b.id).unwrap().is_file() && l.get(&b.id).is_some());
        let out = export_pack(&l.packs[0], &lib, &dir.join("exports"), &|_| {}).unwrap();
        let p = image::open(std::fs::read_dir(out).unwrap().next().unwrap().unwrap().path()).unwrap().to_luma_alpha8();
        assert_eq!(p.get_pixel(1, 1).0, [0, 255]);
        // a file that isn't a pack leaves nothing behind
        let junk = dir.join("junk.abr");
        std::fs::write(&junk, b"hello there").unwrap();
        assert!(import(&junk, &lib, &|_| {}).is_err());
        assert_eq!(std::fs::read_dir(&lib).unwrap().count(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }
}
