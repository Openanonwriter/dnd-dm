//! Homebrew content kept on the device: TOML files in the same format as the
//! DM app's packs (docs/CONTENT_FORMAT.md), added on top of the list the
//! builder works from, so characters can use them away from any DM.

use dnd_core::api::BuilderOptions;
use dnd_core::book_sheet::{BookSheet, SHEET_FOLDER};
use dnd_core::fateweaving::FATE_FOLDER;
use dnd_core::{Kind, Library};
use std::path::{Path, PathBuf};

/// A book's folders that are the DM's business: a homebrew.zip may hold
/// them (an older one may), and the player app has no use for them.
fn for_the_dm(folder: &str) -> bool {
    use dnd_core::{audio, book_maps, encounter_cards, tarot, tokens};
    [book_maps::MAPS_FOLDER, encounter_cards::ENCOUNTER_FOLDER, tarot::TAROT_FOLDER, tokens::TOKENS_FOLDER, audio::AUDIO_FOLDER, dnd_core::library::DM_FOLDER].iter().any(|f| folder.eq_ignore_ascii_case(f))
}

/// Every folder called `name` (`fateweaving`, `sheet`) under `dir`.
fn folders(dir: &Path, name: &str, out: &mut Vec<PathBuf>) {
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    dirs.sort();
    for d in dirs {
        if d.file_name().is_some_and(|n| n.eq_ignore_ascii_case(name)) {
            out.push(d);
        } else {
            folders(&d, name, out);
        }
    }
}

/// Every content `.toml` under `dir`, with the kind its folder gives it (if any).
fn files(dir: &Path, kind: Option<Kind>, out: &mut Vec<(PathBuf, Option<Kind>)>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir).into_iter().flatten().flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let path = e.path();
        let name = e.file_name().to_string_lossy().to_string();
        if name.starts_with('.') || name.starts_with('_') {
            continue;
        }
        if path.is_dir() && (for_the_dm(&name) || name.eq_ignore_ascii_case(FATE_FOLDER) || name.eq_ignore_ascii_case(SHEET_FOLDER)) {
            continue;
        }
        if path.is_dir() {
            files(&path, Kind::from_folder(&name).or(kind), out);
        } else if path.extension().map(|x| x == "toml").unwrap_or(false) && name != "pack.toml" && name != "rules.toml" && !dnd_core::library::DM_FILES.contains(&name.as_str()) {
            out.push((path, kind));
        }
    }
}

/// What is in the folder: the names of its files and folders, as the player imported them.
pub fn list(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| !n.starts_with('.')).collect();
    names.sort();
    names
}

/// Changes whenever a file in the folder is added, removed or rewritten.
pub fn stamp(dir: &Path) -> u64 {
    let mut all = Vec::new();
    files(dir, None, &mut all);
    let mut others = Vec::new();
    folders(dir, FATE_FOLDER, &mut others);
    folders(dir, SHEET_FOLDER, &mut others);
    for f in others.iter().filter_map(|d| std::fs::read_dir(d).ok()).flat_map(|r| r.flatten()) {
        all.push((f.path(), None));
    }
    let mut h: u64 = 0xcbf29ce484222325;
    let mut eat = |bytes: &[u8]| {
        for b in bytes {
            h ^= *b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
    };
    for (path, _) in all {
        eat(path.to_string_lossy().as_bytes());
        if let Ok(m) = std::fs::metadata(&path) {
            eat(&m.len().to_le_bytes());
            let t = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as u64).unwrap_or(0);
            eat(&t.to_le_bytes());
        }
    }
    h
}

/// A file outside the content folders with no `kind` key: its kind, when it
/// holds a list named after one (`[[spells]]`, `[[items]]`...).
fn guess_kind(path: &Path) -> Option<Kind> {
    let table: toml::Table = toml::from_str(&std::fs::read_to_string(path).ok()?).ok()?;
    if table.contains_key("kind") {
        return None;
    }
    Kind::ALL.into_iter().find(|k| table.get(k.folder()).map(|v| v.is_array()).unwrap_or(false))
}

/// The books' own character sheets in `dir`, each with the optional book it
/// goes with ("" for one that isn't optional), and what could not be read.
pub fn sheets(dir: &Path) -> (Vec<BookSheet>, Vec<String>) {
    let mut found = Vec::new();
    folders(dir, SHEET_FOLDER, &mut found);
    let (mut out, mut warnings) = (Vec::new(), Vec::new());
    if found.is_empty() {
        return (out, warnings);
    }
    let mut lib = Library::new();
    lib.settings_from_folder(dir);
    for f in found {
        let (s, w) = dnd_core::book_sheet::load_folder(&f, &lib.optional_book_at(&f));
        out.extend(s);
        warnings.extend(w);
    }
    let prefix = format!("{}{}", dir.display(), std::path::MAIN_SEPARATOR);
    (out, warnings.iter().map(|w| w.replace(&prefix, "")).collect())
}

/// `base` with the homebrew in `dir` added (an entry with the id of a base
/// entry replaces it), and what could not be read.
pub fn merge(base: &BuilderOptions, dir: &Path) -> (BuilderOptions, Vec<String>) {
    let mut all = Vec::new();
    files(dir, None, &mut all);
    let mut fates = Vec::new();
    folders(dir, FATE_FOLDER, &mut fates);
    if all.is_empty() && fates.is_empty() {
        return (base.clone(), Vec::new());
    }
    let mut lib: Library = dnd_core::builder::library_from_options(base);
    let known = lib.warnings.len();
    let short = |p: &Path| p.strip_prefix(dir).unwrap_or(p).display().to_string();
    for (path, kind) in &all {
        let kind = kind.or_else(|| guess_kind(path));
        if let Err(e) = lib.load_file(path, kind) {
            lib.warnings.push(format!("{}: {e:#}", short(path)));
        }
    }
    // the setting each pack.toml gives its files (homebrew/STRIX/pack.toml...)
    lib.settings_from_folder(dir);
    // the Threads of Fate: the DM's, then the books' here
    lib.fateweaving = base.fateweaving.clone();
    for f in &fates {
        let book = lib.optional_book_at(f);
        // their symbols stay behind when a pack is zipped: not worth a word
        let bad = lib.fateweaving.load_folder(f, &book).into_iter().filter(|w| !w.contains("no symbol at"));
        lib.warnings.extend(bad);
    }
    lib.link_class_lists();
    let prefix = format!("{}{}", dir.display(), std::path::MAIN_SEPARATOR);
    let warnings = lib.warnings[known..].iter().map(|w| w.replace(&prefix, "")).collect();
    let mut o = dnd_core::builder::builder_options(&lib, base.start_level.max(1));
    // what the DM's app gave, that a book here doesn't
    o.start_treasure = base.start_treasure.clone();
    o.campaign_books_on = base.campaign_books_on.clone();
    // a book here that is off until the campaign turns it on, and it hasn't
    let waiting: Vec<String> = lib.packs.iter().filter(|p| p.campaign_off && !base.campaign_books_on.iter().any(|b| *b == p.name.trim())).map(|p| p.id.clone()).collect();
    if !waiting.is_empty() {
        o = o.keeping(|k, id| lib.excluded_pack(k, id, &waiting).is_none());
    }
    if !base.fateweaving.is_empty() {
        // the DM says which book they go with, and who has which
        o.fateweaving_book = base.fateweaving_book.clone();
        o.fateweaving_taken = base.fateweaving_taken.clone();
    }
    (o, warnings)
}

/// A file the app reads: content, or a page picture of a book's character sheet.
fn wanted(file: &Path) -> bool {
    let ext = file.extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
    let in_sheet = file.parent().and_then(|p| p.file_name()).is_some_and(|n| n.eq_ignore_ascii_case(SHEET_FOLDER));
    ext == "toml" || (in_sheet && ["png", "jpg", "jpeg", "webp"].contains(&ext.as_str()))
}

fn copy_tree(src: &Path, dst: &Path) -> std::io::Result<usize> {
    if src.is_dir() {
        std::fs::create_dir_all(dst)?;
        let mut n = 0;
        for e in std::fs::read_dir(src)?.flatten() {
            n += copy_tree(&e.path(), &dst.join(e.file_name()))?;
        }
        Ok(n)
    } else if wanted(src) {
        std::fs::copy(src, dst)?;
        Ok(1)
    } else {
        Ok(0)
    }
}

/// Copy a `.toml` file, or a folder of them, into the homebrew folder.
/// Returns how many files came in.
pub fn import(dir: &Path, src: &Path) -> std::io::Result<usize> {
    let Some(name) = src.file_name() else { return Ok(0) };
    std::fs::create_dir_all(dir)?;
    copy_tree(src, &dir.join(name))
}

/// Remove one imported file or folder (a name from [`list`]).
pub fn remove(dir: &Path, name: &str) {
    if name.is_empty() || name.contains(['/', '\\']) || name.starts_with('.') {
        return;
    }
    let path = dir.join(name);
    if path.is_dir() {
        let _ = std::fs::remove_dir_all(path);
    } else {
        let _ = std::fs::remove_file(path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn homebrew_files_join_the_builder() {
        let dir = std::env::temp_dir().join(format!("dnd-player-homebrew-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("species")).unwrap();
        // in a content folder; loose with a kind; loose with a list; and one that is not content
        std::fs::write(dir.join("species/moonfolk.toml"), "id = \"moonfolk\"\nname = \"Moonfolk\"\n").unwrap();
        std::fs::write(dir.join("starborn.toml"), "kind = \"species\"\nid = \"starborn\"\nname = \"Starborn\"\n").unwrap();
        std::fs::write(dir.join("more.toml"), "[[backgrounds]]\nid = \"stargazer\"\nname = \"Stargazer\"\n").unwrap();
        std::fs::write(dir.join("notes.toml"), "hello = 1\n").unwrap();

        let base = BuilderOptions { start_level: 1, ..Default::default() };
        let (merged, warnings) = merge(&base, &dir);
        let species: Vec<&str> = merged.species.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(species, vec!["moonfolk", "starborn"]);
        assert_eq!(merged.backgrounds.len(), 1);
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(warnings[0].starts_with("notes.toml"), "{warnings:?}");

        let before = stamp(&dir);
        remove(&dir, "starborn.toml");
        assert_ne!(before, stamp(&dir));
        assert_eq!(merge(&base, &dir).0.species.len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_book_folder_on_the_phone_keeps_its_setting() {
        let dir = std::env::temp_dir().join(format!("dnd-player-setting-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("homebrew/STRIX/backgrounds")).unwrap();
        // as an imported homebrew.zip lands: a book folder with its pack.toml, and a loose file
        std::fs::write(dir.join("homebrew/STRIX/pack.toml"), "name = \"Strixhaven\"\nsetting = \"Strixhaven\"\n").unwrap();
        std::fs::write(dir.join("homebrew/STRIX/backgrounds/student.toml"), "id = \"student\"\nname = \"Student\"\n").unwrap();
        std::fs::write(dir.join("homebrew/farmer.toml"), "kind = \"background\"\nid = \"farmer\"\nname = \"Farmer\"\n").unwrap();
        let base = BuilderOptions { start_level: 1, ..Default::default() };
        let (merged, _) = merge(&base, &dir);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(merged.setting(Kind::Background, "student"), "Strixhaven");
        assert_eq!(merged.setting(Kind::Background, "farmer"), "");
    }

    #[test]
    fn a_books_threads_of_fate_come_with_it_and_its_maps_dont() {
        let dir = std::env::temp_dir().join(format!("dnd-player-fates-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let write = |f: &str, text: &str| {
            let p = dir.join("homebrew/KICK").join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        };
        write("pack.toml", "name = \"Kickstarter Book\"\noptional = true\n");
        write("fateweaving/threads.toml", "[[stages]]\nid = \"call\"\nname = \"Call\"\n[[threads]]\nid = \"moon\"\nname = \"Moon\"\nsymbol = \"symbols/moon.png\"\n");
        write("maps/cave.toml", "name = \"Cave\"\nwidth = 4\n");
        write("encounter_cards/deck.toml", "name = \"Deck\"\n");
        write("tarot/deck.toml", "name = \"Tarot\"\n");
        // the DM's tables and dm/ folder, from an older zip: not read at all
        write("treasure.toml", "not = [valid\n");
        write("tool_uses.toml", "not = [valid\n");
        write("dm/items/secret.toml", "id = \"secret_cup\"\nname = \"Secret cup\"\n");
        let base = BuilderOptions { start_level: 1, ..Default::default() };
        let (merged, warnings) = merge(&base, &dir);
        assert!(warnings.is_empty(), "{warnings:?}");
        assert!(!merged.items.contains_key("secret_cup"));
        assert!(merged.fateweaving.thread("moon").is_some());
        assert_eq!(merged.fateweaving_book, "Kickstarter Book");
        assert!(merged.with_books(&[]).fateweaving.is_empty(), "not until the book is turned on");
        assert!(!merged.with_books(&["Kickstarter Book".into()]).fateweaving.is_empty());
        // the DM's threads survive homebrew that has none, and stay with their book
        let _ = std::fs::remove_dir_all(dir.join("homebrew/KICK/fateweaving"));
        write("feats/glow.toml", "id = \"glow\"\nname = \"Glow\"\n");
        let from_dm = BuilderOptions { fateweaving_taken: vec!["moon".into()], ..merged };
        let (again, _) = merge(&from_dm, &dir);
        let _ = std::fs::remove_dir_all(&dir);
        assert!(again.fateweaving.thread("moon").is_some());
        assert_eq!((again.fateweaving_book.as_str(), again.fateweaving_taken.len()), ("Kickstarter Book", 1));
    }

    #[test]
    fn a_books_character_sheet_comes_with_its_pages() {
        let at = std::env::temp_dir().join(format!("dnd-player-sheet-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&at);
        let (from, dir) = (at.join("KICK"), at.join("homebrew"));
        std::fs::create_dir_all(from.join("sheet")).unwrap();
        std::fs::write(from.join("pack.toml"), "name = \"Kickstarter Book\"\noptional = true\n").unwrap();
        std::fs::write(from.join("cover.png"), "not needed").unwrap();
        std::fs::write(from.join("sheet/page1.png"), "a picture").unwrap();
        std::fs::write(from.join("sheet/sheet.toml"), "name = \"Kick sheet\"\n[[pages]]\npicture = \"page1.png\"\nboxes = [{ show = \"name\", at = [0, 0, 9, 9] }]\n").unwrap();
        assert_eq!(import(&dir, &from).unwrap(), 3, "its pages come too, other pictures don't");
        let before = stamp(&dir);
        let (sheets, warnings) = sheets(&dir);
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!((sheets.len(), sheets[0].name.as_str(), sheets[0].book.as_str()), (1, "Kick sheet", "Kickstarter Book"));
        // it isn't read as content
        assert!(merge(&BuilderOptions::default(), &dir).1.is_empty());
        std::fs::remove_file(dir.join("KICK/sheet/page1.png")).unwrap();
        assert_ne!(before, stamp(&dir));
        let _ = std::fs::remove_dir_all(&at);
    }

    #[test]
    fn an_optional_book_on_the_phone_stays_optional() {
        let dir = std::env::temp_dir().join(format!("dnd-player-optional-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("homebrew/KICK/feats")).unwrap();
        std::fs::write(dir.join("homebrew/KICK/pack.toml"), "name = \"Kickstarter Book\"\noptional = true\n").unwrap();
        std::fs::write(dir.join("homebrew/KICK/feats/glow.toml"), "id = \"glow\"\nname = \"Glow\"\n").unwrap();
        let base = BuilderOptions { start_level: 1, ..Default::default() };
        let (merged, _) = merge(&base, &dir);
        assert_eq!(merged.optional_book(Kind::Feat, "glow"), "Kickstarter Book");
        // the same book from the DM, then the phone's own copy of it: still optional
        let (again, _) = merge(&merged, &dir);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(again.optional_book(Kind::Feat, "glow"), "Kickstarter Book");
        assert!(!again.with_books(&[]).feats.iter().any(|f| f.id == "glow"));
    }
}
