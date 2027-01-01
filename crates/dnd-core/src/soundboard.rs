//! The DM's soundboard: one board for every campaign, kept in the home
//! folder (`soundboard/soundboard.toml`, its own files in
//! `soundboard/audio/`). Pads are sorted into sections the DM makes; a pad
//! plays a file of the board's own, a setting's, the campaign's, or any
//! other file the app knows (by its full path).

use std::collections::BTreeMap;
use crate::audio::Track;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The board's folder in the home folder.
pub const BOARD_FOLDER: &str = "soundboard";
/// Its file, in that folder.
pub const BOARD_FILE: &str = "soundboard.toml";

/// Colours a pad can be, by name (drawn by the app).
pub const PAD_COLOURS: [&str; 8] = ["grey", "red", "orange", "yellow", "green", "teal", "blue", "purple"];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Board {
    /// How loud everything on the board plays, in percent.
    #[serde(default = "full", skip_serializing_if = "is_full")]
    pub master: u8,
    /// How loud each instrument plays, in percent, where it was changed.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub instruments: BTreeMap<String, u8>,
    #[serde(default, rename = "section")]
    pub sections: Vec<Section>,
    /// Voices kept by name, to say a line in (NPCs keep their own).
    #[serde(default, rename = "voice", skip_serializing_if = "Vec::is_empty")]
    pub voices: Vec<crate::voices::NamedVoice>,
}

impl Default for Board {
    /// A new board: a section each for music, ambience and effects.
    fn default() -> Self {
        let section = |name: &str, one_at_a_time: bool| Section { name: name.into(), one_at_a_time, pads: Vec::new() };
        Self { master: 100, instruments: BTreeMap::new(), sections: vec![section("Music", true), section("Ambience", false), section("Effects", false)], voices: Vec::new() }
    }
}

fn full() -> u8 {
    100
}
fn is_full(v: &u8) -> bool {
    *v == 100
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Section {
    pub name: String,
    /// Starting a pad here fades out the one already playing here (music).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub one_at_a_time: bool,
    #[serde(default, rename = "pad")]
    pub pads: Vec<Pad>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Pad {
    /// Its file, name, loop and volume.
    #[serde(flatten)]
    pub track: Track,
    /// Where its file is: "" (the board's folder), `"setting:<id>"` (that
    /// setting's folder), "campaign" (the open campaign's folder) or "path"
    /// (`file` is a full path).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub from: String,
    /// One of [`PAD_COLOURS`]; "" is grey.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub colour: String,
}

/// Where the files a pad may point at are.
pub struct Places<'a> {
    pub board_dir: &'a Path,
    pub settings_dir: &'a Path,
    /// The open campaign's save folder, if it has one.
    pub campaign_dir: Option<&'a Path>,
}

impl Pad {
    /// A pad for a file kept in the board's own folder.
    pub fn own(file: &str) -> Self {
        Self { track: Track::new(file), ..Default::default() }
    }

    /// The pad's file, if it is there.
    pub fn path(&self, at: &Places) -> Option<PathBuf> {
        match self.from.as_str() {
            "" => crate::audio::track_path(at.board_dir, &self.track),
            "campaign" => at.campaign_dir.and_then(|d| crate::audio::track_path(d, &self.track)),
            "path" => Some(PathBuf::from(&self.track.file)).filter(|p| p.is_file()),
            from => {
                let id = from.strip_prefix("setting:")?;
                if id.is_empty() || id.contains(['/', '\\', ':']) || id == ".." {
                    return None;
                }
                crate::audio::track_path(&at.settings_dir.join(id), &self.track)
            }
        }
    }

    /// Why the pad can't play, said for the DM.
    pub fn missing(&self, at: &Places) -> String {
        match self.from.as_str() {
            "campaign" if at.campaign_dir.is_none() => "Its file is in a campaign's folder: open that campaign".into(),
            "campaign" => format!("No file {} in this campaign's folder", self.track.file),
            f if f.starts_with("setting:") => format!("No file {} in the setting {}", self.track.file, &f[8..]),
            _ => format!("No file {}", self.track.file),
        }
    }
}

impl Board {
    /// The board saved in `dir`, or a new one if there is none (or it can't
    /// be read, with why).
    pub fn load(dir: &Path) -> (Board, Option<String>) {
        match std::fs::read_to_string(dir.join(BOARD_FILE)) {
            Ok(text) => match toml::from_str(&text) {
                Ok(b) => (b, None),
                Err(e) => (Board::default(), Some(format!("{}: {e}", dir.join(BOARD_FILE).display()))),
            },
            Err(_) => (Board::default(), None),
        }
    }

    pub fn save(&self, dir: &Path) -> Result<(), String> {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let text = toml::to_string(self).map_err(|e| e.to_string())?;
        std::fs::write(dir.join(BOARD_FILE), text).map_err(|e| e.to_string())
    }

    /// Every pad in board order, with its section and place in it.
    pub fn pads(&self) -> impl Iterator<Item = (usize, usize, &Pad)> {
        self.sections.iter().enumerate().flat_map(|(s, sec)| sec.pads.iter().enumerate().map(move |(i, p)| (s, i, p)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn board_round_trips_and_finds_files() {
        let tmp = std::env::temp_dir().join(format!("dnd-board-{}", std::process::id()));
        let board_dir = tmp.join(BOARD_FOLDER);
        let settings = tmp.join("campaigns");
        std::fs::create_dir_all(board_dir.join("audio")).unwrap();
        std::fs::create_dir_all(settings.join("moth").join("audio")).unwrap();
        std::fs::write(board_dir.join("audio").join("door.wav"), b"x").unwrap();
        std::fs::write(settings.join("moth").join("audio").join("bells.ogg"), b"x").unwrap();

        let mut b = Board::default();
        b.instruments.insert("lute".into(), 70);
        b.sections[2].pads.push(Pad { colour: "red".into(), ..Pad::own("audio/door.wav") });
        b.sections[0].pads.push(Pad { from: "setting:moth".into(), ..Pad::own("audio/bells.ogg") });
        b.sections[0].pads.push(Pad { from: "campaign".into(), ..Pad::own("audio/gone.ogg") });
        b.save(&board_dir).unwrap();
        let (back, err) = Board::load(&board_dir);
        assert!(err.is_none());
        assert_eq!(back, b);

        let at = Places { board_dir: &board_dir, settings_dir: &settings, campaign_dir: None };
        assert!(back.sections[2].pads[0].path(&at).is_some());
        assert!(back.sections[0].pads[0].path(&at).is_some(), "a setting's file plays whichever setting is open");
        assert!(back.sections[0].pads[1].path(&at).is_none());
        assert!(back.sections[0].pads[1].missing(&at).contains("open that campaign"));
        let sneaky = Pad { from: "setting:..".into(), ..Pad::own("audio/bells.ogg") };
        assert!(sneaky.path(&at).is_none());
        assert_eq!(back.pads().count(), 3);
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn a_new_board_has_three_sections() {
        let b = Board::default();
        assert_eq!(b.sections.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["Music", "Ambience", "Effects"]);
        assert!(b.sections[0].one_at_a_time);
        let (missing, err) = Board::load(Path::new("no/such/folder"));
        assert_eq!(missing, b);
        assert!(err.is_none());
    }
}
