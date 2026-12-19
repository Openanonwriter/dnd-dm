//! Pictures for content and setting entries: a file dropped on the window
//! is copied beside the entry's own file (made smaller when it is big) and
//! the entry is set to use it. Nothing here deletes a picture: removing one
//! only clears the entry's field, so a book's own art is never lost.

use eframe::egui;
use std::path::{Path, PathBuf};

/// The longest side a copied picture keeps.
pub const MAX_SIDE: u32 = 1200;

/// Which picture a dropped file goes to.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Slot {
    /// The entry's own picture.
    #[default]
    Main,
    /// A new picture for another form (creatures).
    NewAlt,
    /// One entry of an extra (its place in the list).
    ExtraEntry(usize),
}

/// What a content form needs to show and set pictures.
pub struct PicCtx<'a> {
    /// The folder the entry's pictures are in.
    pub dir: Option<PathBuf>,
    pub textures: &'a mut crate::ui::tarot::Textures,
    pub slot: &'a mut Slot,
}

impl PicCtx<'_> {
    /// A small picture of `file` (as written in the entry), if there is one.
    pub fn thumb(&mut self, ui: &mut egui::Ui, file: &str, size: f32) {
        if file.is_empty() {
            return;
        }
        let Some(dir) = &self.dir else { return };
        match self.textures.get(ui.ctx(), &dir.join(file)) {
            Some(tex) => {
                let s = tex.size_vec2();
                let fit = (size / s.x).min(size / s.y);
                ui.add(egui::Image::new(&tex).fit_to_exact_size(s * fit).corner_radius(4.0));
            }
            None => {
                ui.colored_label(crate::ui::theme::BAD, format!("no file {file}"));
            }
        }
    }
}

/// A picture file dropped on the window this frame, if any.
pub fn dropped(ctx: &egui::Context) -> Option<PathBuf> {
    ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).find(|p| is_picture(p)))
}

pub fn is_picture(p: &Path) -> bool {
    p.extension().map(|e| matches!(e.to_string_lossy().to_lowercase().as_str(), "png" | "jpg" | "jpeg" | "webp")).unwrap_or(false)
}

/// Copy a picture into `dir` as `<stem>.png` or `<stem>.jpg` (a free name:
/// `<stem>_2.jpg` when taken), at most [`MAX_SIDE`] across. PNG when it
/// has see-through parts, else JPEG. Returns the new file's name.
pub fn import(from: &Path, dir: &Path, stem: &str) -> Result<String, String> {
    let img = image::open(from).map_err(|e| format!("can't read {}: {e}", from.display()))?;
    let img = if img.width().max(img.height()) > MAX_SIDE { img.resize(MAX_SIDE, MAX_SIDE, image::imageops::FilterType::Lanczos3) } else { img };
    let rgba = img.to_rgba8();
    let clear = rgba.pixels().filter(|p| p.0[3] < 250).count();
    let png = clear * 50 > rgba.pixels().len();
    let ext = if png { "png" } else { "jpg" };
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let stem = if stem.trim().is_empty() { "picture".to_string() } else { stem.to_string() };
    let mut name = format!("{stem}.{ext}");
    let mut n = 2;
    while dir.join(&name).exists() {
        name = format!("{stem}_{n}.{ext}");
        n += 1;
    }
    let to = dir.join(&name);
    let r = if png {
        rgba.save_with_format(&to, image::ImageFormat::Png)
    } else {
        let rgb = image::DynamicImage::ImageRgba8(rgba).to_rgb8();
        std::fs::File::create(&to)
            .map_err(image::ImageError::IoError)
            .and_then(|f| image::codecs::jpeg::JpegEncoder::new_with_quality(std::io::BufWriter::new(f), 85).encode_image(&rgb))
    };
    r.map_err(|e| format!("can't write {}: {e}", to.display()))?;
    Ok(name)
}

/// The longest side a map's picture keeps: phones can draw this much.
pub const MAP_MAX_SIDE: u32 = 4096;

/// Pixels a square is taken to be when a map is made from a picture.
pub const PIXELS_PER_SQUARE: u32 = 70;

/// A free file name in `dir` for `<stem>.<ext>`: `<stem>_2.<ext>` when taken.
pub fn free_name(dir: &Path, stem: &str, ext: &str) -> String {
    let stem = stem.trim().trim_start_matches(['.', '_']);
    let stem = if stem.is_empty() { "picture" } else { stem };
    let mut name = format!("{stem}.{ext}");
    let mut n = 2;
    while dir.join(&name).exists() {
        name = format!("{stem}_{n}.{ext}");
        n += 1;
    }
    name
}

/// Copy a map's picture into `dir` under a free name: as it is, or made
/// smaller when a side is over [`MAP_MAX_SIDE`]. Returns the new file's name
/// and the picture's size in pixels.
pub fn import_map(from: &Path, dir: &Path) -> Result<(String, u32, u32), String> {
    if !is_picture(from) {
        return Err(format!("{} isn't a PNG, JPEG or WebP picture", from.display()));
    }
    let (w, h) = image::image_dimensions(from).map_err(|e| format!("can't read {}: {e}", from.display()))?;
    std::fs::create_dir_all(dir).map_err(|e| format!("can't make {}: {e}", dir.display()))?;
    let stem = from.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let ext = from.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    if w.max(h) <= MAP_MAX_SIDE {
        let name = free_name(dir, &stem, &ext);
        std::fs::copy(from, dir.join(&name)).map_err(|e| format!("can't copy {}: {e}", from.display()))?;
        return Ok((name, w, h));
    }
    let img = image::open(from).map_err(|e| format!("can't read {}: {e}", from.display()))?;
    let img = img.resize(MAP_MAX_SIDE, MAP_MAX_SIDE, image::imageops::FilterType::Lanczos3);
    let (png, ext) = if ext == "png" { (true, "png") } else { (false, "jpg") };
    let name = free_name(dir, &stem, ext);
    let to = dir.join(&name);
    let r = if png {
        img.save_with_format(&to, image::ImageFormat::Png)
    } else {
        std::fs::File::create(&to)
            .map_err(image::ImageError::IoError)
            .and_then(|f| image::codecs::jpeg::JpegEncoder::new_with_quality(std::io::BufWriter::new(f), 90).encode_image(&img.to_rgb8()))
    };
    r.map_err(|e| format!("can't write {}: {e}", to.display()))?;
    Ok((name, img.width(), img.height()))
}

/// The map size in squares a picture of `w` × `h` pixels is taken to be.
pub fn squares_for(w: u32, h: u32) -> (u32, u32) {
    let sq = |p: u32| ((p as f32 / PIXELS_PER_SQUARE as f32).round() as u32).clamp(4, 200);
    (sq(w), sq(h))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_map_picture_is_kept_as_it_is_unless_too_big() {
        let dir = std::env::temp_dir().join(format!("dnd_map_pictures_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let cellar = dir.join("Cellar.jpg");
        image::RgbImage::from_pixel(700, 490, image::Rgb([90, 80, 70])).save(&cellar).unwrap();
        let bytes = std::fs::read(&cellar).unwrap();
        let to = dir.join("campaign").join("maps").join("pictures");
        let (name, w, h) = import_map(&cellar, &to).unwrap();
        assert_eq!((name.as_str(), w, h), ("Cellar.jpg", 700, 490));
        assert_eq!(std::fs::read(to.join("Cellar.jpg")).unwrap(), bytes, "copied as it is");
        assert_eq!(import_map(&cellar, &to).unwrap().0, "Cellar_2.jpg", "the first one stays");
        assert_eq!(squares_for(w, h), (10, 7));
        assert_eq!(squares_for(100, 30_000), (4, 200), "kept in the sizes a map can be");
        let huge = dir.join("World.png");
        image::RgbaImage::from_pixel(5000, 2500, image::Rgba([1, 2, 3, 255])).save(&huge).unwrap();
        assert_eq!(import_map(&huge, &to).unwrap(), ("World.png".to_string(), 4096, 2048));
        assert!(import_map(&dir.join("notes.txt"), &to).is_err());
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[cfg(test)]
mod import_tests {
    use super::*;

    #[test]
    fn a_dropped_picture_is_copied_small_and_never_over_another() {
        let dir = std::env::temp_dir().join(format!("dnd_pictures_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let big = dir.join("big.png");
        image::RgbaImage::from_pixel(2400, 1200, image::Rgba([10, 20, 30, 255])).save(&big).unwrap();
        let book = dir.join("book");
        assert_eq!(import(&big, &book, "wolf").unwrap(), "wolf.jpg", "no see-through parts: JPEG");
        assert_eq!(import(&big, &book, "wolf").unwrap(), "wolf_2.jpg", "the first one stays");
        let small = image::open(book.join("wolf.jpg")).unwrap();
        assert_eq!((small.width(), small.height()), (1200, 600));
        let clear = dir.join("clear.png");
        image::RgbaImage::from_pixel(10, 10, image::Rgba([0, 0, 0, 0])).save(&clear).unwrap();
        assert_eq!(import(&clear, &book, "ghost").unwrap(), "ghost.png");
        assert!(is_picture(Path::new("a.WEBP")) && !is_picture(Path::new("a.txt")));
        let _ = std::fs::remove_dir_all(dir);
    }
}
