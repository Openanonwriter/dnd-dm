//! Sound kept with content, setting entries, campaigns and maps: music,
//! ambience, a creature's roar. Each is a [`Track`] naming a file beside
//! what it belongs to (a content entry's own folder, a setting's or a
//! campaign's `audio/` folder). The DM app plays them; players' apps don't.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The folder of a setting or a campaign that holds its sound files.
pub const AUDIO_FOLDER: &str = "audio";

/// The sound files a track may be.
pub const AUDIO_EXTENSIONS: [&str; 4] = ["mp3", "ogg", "wav", "flac"];

/// One sound file and how to play it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Track {
    /// The file, relative to where it is kept ("storm.ogg").
    pub file: String,
    /// What the DM calls it; the file's name when empty.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// Starts again when it ends (music, ambience).
    #[serde(default, rename = "loop", skip_serializing_if = "std::ops::Not::not")]
    pub looped: bool,
    /// How loud, in percent.
    #[serde(default = "full", skip_serializing_if = "is_full")]
    pub volume: u8,
}

fn full() -> u8 {
    100
}

fn is_full(v: &u8) -> bool {
    *v == 100
}

impl Default for Track {
    fn default() -> Self {
        Track { file: String::new(), name: String::new(), looped: false, volume: 100 }
    }
}

impl Track {
    /// A track for `file`, named after it.
    pub fn new(file: &str) -> Self {
        Track { file: file.to_string(), ..Default::default() }
    }

    /// The name to show: its own, else the file's without its extension,
    /// `_` and `-` read as spaces.
    pub fn title(&self) -> String {
        if !self.name.trim().is_empty() {
            return self.name.trim().to_string();
        }
        Path::new(&self.file).file_stem().map(|s| s.to_string_lossy().replace(['_', '-'], " ").trim().to_string()).unwrap_or_default()
    }
}

/// Is this a sound file a track can be?
pub fn is_audio(path: &Path) -> bool {
    path.extension().map(|e| e.to_string_lossy().to_lowercase()).map(|e| AUDIO_EXTENSIONS.contains(&e.as_str())).unwrap_or(false)
}

/// The file a track in `dir` names, when it is a plain name inside `dir`
/// (no `..`, no full path) and is there.
pub fn track_path(dir: &Path, track: &Track) -> Option<PathBuf> {
    let rel = Path::new(&track.file);
    if track.file.trim().is_empty() || !rel.components().all(|c| matches!(c, std::path::Component::Normal(_))) {
        return None;
    }
    Some(dir.join(rel)).filter(|p| p.is_file())
}

/// Copy a sound file into `dir` as it is, under a free name (`storm_2.ogg`
/// when `storm.ogg` is taken). Returns the new file's name.
pub fn add_audio(from: &Path, dir: &Path) -> Result<String, String> {
    if !is_audio(from) {
        return Err(format!("{} isn't an MP3, OGG, WAV or FLAC file", from.display()));
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("can't make {}: {e}", dir.display()))?;
    let stem = from.file_stem().map(|s| s.to_string_lossy().trim().trim_start_matches(['.', '_']).to_string()).unwrap_or_default();
    let stem = if stem.is_empty() { "sound".to_string() } else { stem };
    let ext = from.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let mut name = format!("{stem}.{ext}");
    let mut n = 2;
    while dir.join(&name).exists() {
        name = format!("{stem}_{n}.{ext}");
        n += 1;
    }
    std::fs::copy(from, dir.join(&name)).map_err(|e| format!("can't copy {}: {e}", from.display()))?;
    Ok(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tracks_are_named_saved_and_copied_without_writing_over() {
        let t = Track::new("storm_at-the_mill.ogg");
        assert_eq!(t.title(), "storm at the mill");
        assert_eq!(Track { name: "Storm".into(), ..t.clone() }.title(), "Storm");
        assert_eq!(toml::to_string(&t).unwrap().trim(), "file = \"storm_at-the_mill.ogg\"", "plain values are left out");
        let looped: Track = toml::from_str("file = \"rain.mp3\"\nloop = true\nvolume = 40\n").unwrap();
        assert_eq!((looped.looped, looped.volume), (true, 40));
        assert_eq!(toml::from_str::<Track>("file = \"a.wav\"").unwrap().volume, 100);

        let dir = std::env::temp_dir().join(format!("dnd_audio_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let rain = dir.join("Rain.MP3");
        std::fs::write(&rain, b"mp3 bytes").unwrap();
        let to = dir.join("setting").join(AUDIO_FOLDER);
        assert_eq!(add_audio(&rain, &to).unwrap(), "Rain.mp3");
        assert_eq!(add_audio(&rain, &to).unwrap(), "Rain_2.mp3", "the first one stays");
        assert_eq!(std::fs::read(to.join("Rain.mp3")).unwrap(), b"mp3 bytes");
        assert!(add_audio(&dir.join("notes.txt"), &to).is_err());
        assert_eq!(track_path(&to, &Track::new("Rain.mp3")), Some(to.join("Rain.mp3")));
        assert_eq!(track_path(&to, &Track::new("gone.mp3")), None);
        std::fs::write(dir.join("secret.ogg"), b"x").unwrap();
        assert_eq!(track_path(&to, &Track::new("../../secret.ogg")), None, "nothing outside its folder");
        assert!(is_audio(Path::new("a.FLAC")) && !is_audio(Path::new("a.png")));
        let _ = std::fs::remove_dir_all(dir);
    }
}
