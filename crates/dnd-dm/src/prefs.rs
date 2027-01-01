//! The DM app's own view choices, kept in `view.toml` beside its config:
//! things the DM switches inside the app that should stay switched.

use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Prefs {
    /// The Characters screen's "Not in this campaign" list folded away.
    #[serde(default)]
    pub hide_other_characters: bool,
    /// The Map screen's list of maps folded away.
    #[serde(default)]
    pub hide_map_list: bool,
    /// The DM rolls their own dice and types the numbers in (Manual).
    #[serde(default)]
    pub manual_dice: bool,
    /// The microphone sessions are recorded with ("" : the computer's usual one).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub microphone: String,
    /// The speech model recordings are turned into text with ("" : the default).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub speech_model: String,
    /// The Table map: the map in its own window, for a screen at the table.
    #[serde(default)]
    pub table_map: TableMapPrefs,
}

/// What the table map looks at.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum TableView {
    /// Whose turn it is, or who moved.
    #[default]
    Follow,
    /// Where it was put.
    Free,
    /// The same, and touch can't change it.
    Still,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct TableMapPrefs {
    /// Players move their characters and open doors on it.
    pub touch: bool,
    pub full_screen: bool,
    pub view: TableView,
    /// Quarter turns clockwise.
    pub turn: u8,
    /// A square is an inch across, for miniatures.
    pub real_size: bool,
    /// Screen dots to an inch, set against a ruler.
    pub inch: f32,
    /// Where its window was: left, top, width, height.
    pub place: Option<[f32; 4]>,
}

impl Default for TableMapPrefs {
    fn default() -> Self {
        Self { touch: true, full_screen: false, view: TableView::Follow, turn: 0, real_size: false, inch: 96.0, place: None }
    }
}

const FILE: &str = "view.toml";

impl Prefs {
    pub fn load(root: &Path) -> Prefs {
        std::fs::read_to_string(root.join(FILE)).ok().and_then(|t| toml::from_str(&t).ok()).unwrap_or_default()
    }

    pub fn save(&self, root: &Path) {
        let text = toml::to_string_pretty(self).unwrap_or_default();
        let _ = std::fs::write(root.join(FILE), format!("# How the DM app shows things. Changed from inside the app.\n{text}"));
    }
}
