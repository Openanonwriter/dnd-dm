//! Character photos. A player picks one in their app, which sends it to the
//! DM's server; it is kept beside the characters (`characters/portraits/`),
//! so it goes wherever the character goes. The character remembers the file
//! (`Character::portrait`), named by its id and what is in it, so a new photo
//! is always a new file.

use crate::model::Character;
use crate::World;
use std::path::{Path, PathBuf};

/// The folder in the characters folder that holds the photos.
pub const FOLDER: &str = "portraits";

/// The longest side a photo may have, and the biggest file. The player app
/// makes them smaller than this before it sends them.
pub const MAX_SIDE: u32 = 1024;
pub const MAX_BYTES: usize = 5 * 1024 * 1024;

/// A short mark of a file's contents, the same in both apps: tells whether
/// the DM has the photo a player has.
pub fn mark(bytes: &[u8]) -> String {
    let h = bytes.iter().fold(0xcbf29ce484222325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x100000001b3));
    format!("{h:016x}")
}

/// Is this a PNG no bigger than a character photo may be? Only its start is
/// looked at; nothing here decodes it.
pub fn check(bytes: &[u8]) -> Result<(), String> {
    if bytes.len() > MAX_BYTES {
        return Err("that picture is too big".into());
    }
    if bytes.len() < 33 || !bytes.starts_with(b"\x89PNG\r\n\x1a\n") || &bytes[12..16] != b"IHDR" {
        return Err("a character picture must be a PNG".into());
    }
    let n = |i: usize| u32::from_be_bytes([bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]);
    let side = 1..=MAX_SIDE;
    if !side.contains(&n(16)) || !side.contains(&n(20)) {
        return Err(format!("a character picture may be at most {MAX_SIDE} pixels a side"));
    }
    Ok(())
}

impl World {
    /// The file of a character's photo, when it has one and it is there.
    pub fn portrait_path(&self, ch: &Character) -> Option<PathBuf> {
        let name = Path::new(&ch.portrait);
        // a file name and nothing else: never out of the folder
        if ch.portrait.is_empty() || name.file_name() != Some(name.as_os_str()) || ch.portrait.contains([':', '/', '\\']) {
            return None;
        }
        Some(self.portraits_dir.as_ref()?.join(name)).filter(|p| p.is_file())
    }

    /// The [`mark`] of the photo a character has here, or "".
    pub fn portrait_mark(&self, ch: &Character) -> String {
        self.portrait_path(ch).and_then(|p| p.file_stem()?.to_str()?.rsplit('_').next().map(str::to_string)).unwrap_or_default()
    }

    /// Give a character this photo (a PNG), in place of the one it had.
    pub fn set_portrait(&mut self, id: &str, bytes: &[u8]) -> Result<(), String> {
        check(bytes)?;
        let ch = self.character_anywhere(id).ok_or("no such character")?;
        let dir = self.portraits_dir.clone().ok_or("this DM app keeps no character pictures")?;
        let name = format!("{id}_{}.png", mark(bytes));
        let old = self.portrait_path(ch);
        let to = dir.join(&name);
        std::fs::create_dir_all(&dir).map_err(|e| format!("can't make {}: {e}", dir.display()))?;
        let tmp = to.with_extension("tmp");
        std::fs::write(&tmp, bytes).and_then(|_| std::fs::rename(&tmp, &to)).map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            format!("can't save the picture: {e}")
        })?;
        if let Some(old) = old.filter(|o| *o != to) {
            let _ = std::fs::remove_file(old);
        }
        if let Some(ch) = self.character_anywhere_mut(id) {
            ch.portrait = name;
        }
        self.touch();
        Ok(())
    }

    /// Take a character's photo away, its file too.
    pub fn clear_portrait(&mut self, id: &str) {
        let Some(ch) = self.character_anywhere(id) else { return };
        if let Some(p) = self.portrait_path(ch) {
            let _ = std::fs::remove_file(p);
        }
        if let Some(ch) = self.character_anywhere_mut(id) {
            if !ch.portrait.is_empty() {
                ch.portrait.clear();
                self.touch();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(w: u32, h: u32, tail: &[u8]) -> Vec<u8> {
        let mut b = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        b.extend(w.to_be_bytes());
        b.extend(h.to_be_bytes());
        b.extend([8, 6, 0, 0, 0, 0, 0, 0, 0]);
        b.extend(tail);
        b
    }

    #[test]
    fn a_photo_is_kept_with_its_character_and_replaced_whole() {
        let dir = std::env::temp_dir().join(format!("dnd_portraits_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut w = World::new(Vec::new());
        w.campaign.characters.push(Character::new("thia", "Thia"));
        assert!(w.set_portrait("thia", &png(10, 10, b"a")).is_err(), "nowhere to keep it");
        w.portraits_dir = Some(dir.clone());
        let a = png(768, 512, b"a");
        w.set_portrait("thia", &a).unwrap();
        let first = w.portrait_path(w.campaign.character("thia").unwrap()).unwrap();
        assert_eq!(std::fs::read(&first).unwrap(), a);
        assert_eq!(w.portrait_mark(w.campaign.character("thia").unwrap()), mark(&a));
        w.set_portrait("thia", &a).unwrap();
        assert!(first.is_file(), "the same photo again is still there");
        w.set_portrait("thia", &png(768, 512, b"b")).unwrap();
        assert!(!first.exists(), "the old one is gone");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        assert!(w.set_portrait("nobody", &a).is_err());
        assert!(w.set_portrait("thia", b"GIF89a").is_err());
        assert!(w.set_portrait("thia", &png(60000, 60000, b"")).is_err());
        // a character file saying something else never leads out of the folder
        let mut odd = Character::new("x", "X");
        for name in ["../thia.toml", "..", "a/b.png", "a\\b.png", "C:x.png", "missing.png"] {
            odd.portrait = name.into();
            assert_eq!(w.portrait_path(&odd), None, "{name}");
        }
        w.clear_portrait("thia");
        assert_eq!(w.campaign.character("thia").unwrap().portrait, "");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
        let _ = std::fs::remove_dir_all(dir);
    }
}
