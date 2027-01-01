//! How a recorded voice is changed: the settings kept with an NPC (or on the
//! Soundboard), so every line made later sounds like the same person. The
//! sound itself is worked out in the DM app (`voice.rs`).

use serde::{Deserialize, Serialize};

/// Whether the speaker is to sound like a man or a woman.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Like {
    #[default]
    Recorded,
    Male,
    Female,
}

impl Like {
    fn is_recorded(&self) -> bool {
        *self == Like::Recorded
    }

    /// How far to move a voice whose middle pitch is `hz` (none: it couldn't
    /// be told), in semitones. Only ever towards it: a deep voice made male
    /// stays as it is.
    pub fn lift_for(self, hz: Option<f32>) -> i8 {
        let to = |want: f32, else_: f32| hz.map_or(else_, |hz| 12.0 * (want / hz).log2());
        match self {
            Like::Recorded => 0,
            Like::Male => to(112.0, -8.0).clamp(-12.0, 0.0).round() as i8,
            Like::Female => to(205.0, 8.0).clamp(0.0, 12.0).round() as i8,
        }
    }
}

fn is_zero(v: &i8) -> bool {
    *v == 0
}

/// All zero is the voice as recorded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Voice {
    /// Male, female, or as it was recorded.
    #[serde(skip_serializing_if = "Like::is_recorded")]
    pub like: Like,
    /// How far `like` moves whoever records it, in semitones: measured once
    /// and kept, so every line moves alike. None: not measured yet.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lift: Option<i8>,
    /// Higher or lower, in semitones: -12 to 12.
    #[serde(skip_serializing_if = "is_zero")]
    pub pitch: i8,
    /// How big the speaker sounds: -60 (tiny) to 60 (huge).
    #[serde(skip_serializing_if = "is_zero")]
    pub size: i8,
    /// The rest go from 0 to 100. Rough, as from the throat.
    #[serde(skip_serializing_if = "is_zero")]
    pub growl: i8,
    /// Breath in place of voice.
    #[serde(skip_serializing_if = "is_zero")]
    pub whisper: i8,
    /// An unsteady, old or ghostly voice.
    #[serde(skip_serializing_if = "is_zero")]
    pub tremble: i8,
    /// Every word on one note.
    #[serde(skip_serializing_if = "is_zero")]
    pub flat: i8,
    /// A second, deeper voice speaking along.
    #[serde(skip_serializing_if = "is_zero")]
    pub double: i8,
    /// The ring of a metal throat.
    #[serde(skip_serializing_if = "is_zero")]
    pub metal: i8,
    /// A great hall around it.
    #[serde(skip_serializing_if = "is_zero")]
    pub echo: i8,
}

impl Voice {
    /// Every setting within its range, whatever a file says.
    pub fn within(self) -> Voice {
        let v = |x: i8| x.clamp(0, 100);
        Voice {
            like: self.like,
            lift: self.lift.filter(|_| self.like != Like::Recorded).map(|l| l.clamp(-12, 12)),
            pitch: self.pitch.clamp(-12, 12),
            size: self.size.clamp(-60, 60),
            growl: v(self.growl),
            whisper: v(self.whisper),
            tremble: v(self.tremble),
            flat: v(self.flat),
            double: v(self.double),
            metal: v(self.metal),
            echo: v(self.echo),
        }
    }
}

impl Voice {
    /// The same voice without male or female.
    pub fn as_recorded(self) -> Voice {
        Voice { like: Like::Recorded, lift: None, ..self }
    }

    /// Male or female put into the pitch and the size: a higher voice comes
    /// from a smaller throat.
    pub fn worked_out(self) -> Voice {
        let lift = self.lift.unwrap_or(0);
        Voice { pitch: self.pitch + lift, size: (self.size - lift * 5 / 2).clamp(-60, 60), ..self.as_recorded() }
    }
}

/// A voice kept under a name on the Soundboard, for anyone.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct NamedVoice {
    pub name: String,
    #[serde(default)]
    pub voice: Voice,
}

const PLAIN: Voice = Voice { like: Like::Recorded, lift: None, pitch: 0, size: 0, growl: 0, whisper: 0, tremble: 0, flat: 0, double: 0, metal: 0, echo: 0 };

/// Voices to start from.
pub const READY: [(&str, Voice); 11] = [
    ("Your own", PLAIN),
    ("Giant", Voice { pitch: -6, size: 42, growl: 10, echo: 10, ..PLAIN }),
    ("Goblin", Voice { pitch: 6, size: -30, growl: 30, ..PLAIN }),
    ("Pixie", Voice { pitch: 10, size: -45, echo: 12, ..PLAIN }),
    ("Old crone", Voice { pitch: 3, size: -12, growl: 25, whisper: 25, tremble: 60, ..PLAIN }),
    ("Orc", Voice { pitch: -4, size: 22, growl: 55, ..PLAIN }),
    ("Demon", Voice { pitch: -5, size: 25, growl: 50, double: 70, echo: 25, ..PLAIN }),
    ("Dragon", Voice { pitch: -8, size: 55, growl: 40, double: 30, echo: 45, ..PLAIN }),
    ("Ghost", Voice { pitch: 1, whisper: 55, tremble: 35, echo: 80, ..PLAIN }),
    ("Undead whisper", Voice { pitch: -3, size: 12, growl: 20, whisper: 90, flat: 40, echo: 20, ..PLAIN }),
    ("Construct", Voice { pitch: -3, size: 10, flat: 95, metal: 70, ..PLAIN }),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_voice_moves_only_as_far_as_it_has_to() {
        assert_eq!((Like::Female.lift_for(Some(115.0)), Like::Male.lift_for(Some(205.0))), (10, -10));
        assert_eq!((Like::Female.lift_for(Some(230.0)), Like::Male.lift_for(Some(95.0))), (0, 0), "there already");
        assert_eq!((Like::Female.lift_for(Some(70.0)), Like::Recorded.lift_for(Some(70.0))), (12, 0));
        assert_eq!((Like::Female.lift_for(None), Like::Male.lift_for(None)), (8, -8));
    }

    #[test]
    fn only_what_is_changed_is_written_and_nothing_goes_out_of_range() {
        let v = Voice { pitch: -5, echo: 20, ..Default::default() };
        let text = toml::to_string(&v).unwrap();
        assert_eq!(text, "pitch = -5\necho = 20\n");
        assert_eq!(toml::from_str::<Voice>(&text).unwrap(), v);
        let wild: Voice = toml::from_str("pitch = 90\nsize = -100\ngrowl = -4\necho = 120").unwrap();
        assert_eq!(wild.within(), Voice { pitch: 12, size: -60, echo: 100, ..Default::default() });
        // male or female goes with any of them
        let orc = Voice { like: Like::Female, lift: Some(8), ..READY[5].1 };
        let text = toml::to_string(&orc).unwrap();
        assert!(text.starts_with("like = \"female\"\nlift = 8\n"), "{text}");
        assert_eq!(toml::from_str::<Voice>(&text).unwrap().within(), orc);
        assert_eq!(orc.worked_out(), Voice { pitch: 4, size: 2, ..READY[5].1 });
        assert_eq!(orc.as_recorded(), READY[5].1);
        for (name, v) in READY {
            assert_eq!(v.within(), v, "{name}");
        }
    }
}
