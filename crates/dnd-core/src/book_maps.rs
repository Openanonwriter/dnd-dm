//! Battle maps a book brings, ready to copy onto a campaign's map shelf.
//!
//! A pack's `maps/` folder holds one `.toml` file per map, written like a map
//! the Maps screen saves (`name`, `chapter`, `width`, `height`, `image`…),
//! with its picture beside it:
//!
//! ```toml
//! name = "Passenger Car"
//! chapter = "10. The Ghostlight Express"
//! width = 24
//! height = 7
//! image = "passenger_car.jpg"
//! ```
//!
//! The picture fills the map, `width` × `height` squares; the app draws its
//! grid, walls, fog and tokens over it.

use crate::model::MapState;
use std::path::{Path, PathBuf};

pub const MAPS_FOLDER: &str = "maps";

#[derive(Debug, Clone, PartialEq)]
pub struct BookMap {
    /// The map, its id from the file name.
    pub map: MapState,
    /// The book it came from, by name.
    pub book: String,
    /// The picture's file, when it is there.
    pub image_path: Option<PathBuf>,
}

/// The maps in a book's `maps/` folder, and a warning for each file that
/// can't be read.
pub fn load_folder(dir: &Path, book: &str) -> (Vec<BookMap>, Vec<String>) {
    let (mut maps, mut warnings) = (Vec::new(), Vec::new());
    let Ok(rd) = std::fs::read_dir(dir) else { return (maps, warnings) };
    let mut files: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().map(|x| x == "toml").unwrap_or(false)).collect();
    files.sort();
    for f in files {
        match std::fs::read_to_string(&f).map_err(|e| e.to_string()).and_then(|t| toml::from_str::<MapState>(&t).map_err(|e| e.to_string())) {
            Ok(mut map) => {
                map.id = f.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                let image_path = if map.image.is_empty() { None } else { Some(dir.join(&map.image)) };
                match &image_path {
                    Some(p) if !p.is_file() => warnings.push(format!("{}: no picture {}", f.display(), p.display())),
                    _ => {}
                }
                maps.push(BookMap { map, book: book.to_string(), image_path: image_path.filter(|p| p.is_file()) });
            }
            Err(e) => warnings.push(format!("{}: {e}", f.display())),
        }
    }
    (maps, warnings)
}

/// Where a map's picture is: a path as written (absolute, or from the
/// working folder), or the file name of a book map's picture.
pub fn resolve(image: &str, book_maps: &[BookMap]) -> Option<PathBuf> {
    if image.trim().is_empty() {
        return None;
    }
    let p = PathBuf::from(image);
    if p.is_file() {
        return Some(p);
    }
    let name = p.file_name()?.to_string_lossy().to_string();
    book_maps.iter().filter_map(|m| m.image_path.as_ref()).find(|ip| ip.file_name().map(|n| n.to_string_lossy() == name).unwrap_or(false)).cloned()
}
