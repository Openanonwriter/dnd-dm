//! Tunes played on the Soundboard's instruments, kept as the notes that were
//! played (`.tune` files, TOML) and played again by the instrument itself.

use crate::decode::Blocks;
use crate::instruments::{by_id, Instrument, Mix, Say, Voice, DRONES, RATE};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Sender};
use std::time::{Duration, Instant};

/// A tune's file, by its extension.
pub const EXTENSION: &str = "tune";
/// The bagpipes' drones, among a tune's notes.
const DRONES_NAME: &str = "Drones";
/// Recording stops by itself after this long, in seconds.
pub const LONGEST: f32 = 600.0;
/// Samples made between two looks at what is due.
const STEP: usize = 32;

#[derive(Debug, Clone, PartialEq)]
pub struct Played {
    /// Seconds from the tune's start, and how long it was held.
    pub at: f32,
    pub held: f32,
    /// The button's name: "C4", "Low G", "Roll".
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Tune {
    pub instrument: String,
    pub notes: Vec<Played>,
}

/// As it is kept: each note is `"<at> <held> <name>"`.
#[derive(Serialize, Deserialize)]
struct Kept {
    instrument: String,
    #[serde(default)]
    notes: Vec<String>,
}

impl Tune {
    pub fn read(text: &str) -> Result<Self, String> {
        let k: Kept = toml::from_str(text).map_err(|e| e.to_string())?;
        let mut notes = Vec::new();
        for n in &k.notes {
            let mut parts = n.splitn(3, ' ');
            let mut time = || parts.next().and_then(|p| p.parse::<f32>().ok()).filter(|t| (0.0..=LONGEST).contains(t));
            let (Some(at), Some(held)) = (time(), time()) else { return Err(format!("\"{n}\" isn't a note: write \"<seconds> <seconds held> <note>\"")) };
            notes.push(Played { at, held, note: parts.next().unwrap_or_default().trim().to_string() });
        }
        let t = Tune { instrument: k.instrument, notes };
        let ins = by_id(&t.instrument).ok_or_else(|| format!("no instrument \"{}\"", t.instrument))?;
        match t.notes.iter().find(|n| button(ins, &n.note).is_none()) {
            Some(n) => Err(format!("the {} has no note \"{}\"", ins.name.to_lowercase(), n.note)),
            None => Ok(t),
        }
    }

    pub fn written(&self) -> String {
        let mut out = format!("instrument = \"{}\"\n# seconds from the start, seconds held, note\nnotes = [\n", self.instrument);
        for n in &self.notes {
            out += &format!("    \"{:.3} {:.3} {}\",\n", n.at, n.held, n.note);
        }
        out + "]\n"
    }

    /// Seconds from its first note to where its last is let go.
    pub fn length(&self) -> f32 {
        self.notes.iter().map(|n| n.at + n.held).fold(0.0, f32::max)
    }

    /// Write it into `dir` under a name of its own; what the file is called.
    pub fn save(&self, dir: &Path, name: &str) -> Result<String, String> {
        std::fs::create_dir_all(dir).map_err(|e| format!("can't make {}: {e}", dir.display()))?;
        let stem: String = name.chars().map(|c| if c.is_alphanumeric() || " '-_".contains(c) { c } else { '-' }).take(60).collect();
        let stem = stem.trim().trim_start_matches('_');
        let stem = if stem.is_empty() { "tune" } else { stem };
        for n in 1.. {
            let file = if n == 1 { format!("{stem}.{EXTENSION}") } else { format!("{stem} {n}.{EXTENSION}") };
            // never over another
            match std::fs::File::create_new(dir.join(&file)) {
                Ok(mut f) => return std::io::Write::write_all(&mut f, self.written().as_bytes()).map(|()| file).map_err(|e| e.to_string()),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(e) => return Err(format!("can't write {}: {e}", dir.join(&file).display())),
            }
        }
        unreachable!()
    }
}

pub fn is_tune(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case(EXTENSION))
}

/// Which of an instrument's buttons a note is.
fn button(ins: &Instrument, note: &str) -> Option<usize> {
    if note == DRONES_NAME && ins.id == "bagpipes" {
        return Some(DRONES);
    }
    ins.buttons().iter().position(|b| b.name == note)
}

// --------------------------------------------------------------- recording

/// A tune being recorded, from its first note.
pub struct Recording {
    ins: &'static Instrument,
    names: Vec<String>,
    from: Option<Instant>,
    notes: Vec<Played>,
    /// Notes still held: the button, and which of `notes`.
    held: Vec<(usize, usize)>,
}

impl Recording {
    pub fn new(ins: &'static Instrument) -> Self {
        Self { ins, names: ins.buttons().into_iter().map(|b| b.name).collect(), from: None, notes: Vec::new(), held: Vec::new() }
    }

    /// Seconds so far.
    pub fn time(&self, now: Instant) -> f32 {
        self.from.map_or(0.0, |f| now.saturating_duration_since(f).as_secs_f32())
    }

    pub fn count(&self) -> usize {
        self.notes.len()
    }

    pub fn start(&mut self, of: usize, now: Instant) {
        self.stop(of, now);
        self.from.get_or_insert(now);
        let note = if of == DRONES { DRONES_NAME.to_string() } else { self.names.get(of).cloned().unwrap_or_default() };
        self.held.push((of, self.notes.len()));
        self.notes.push(Played { at: self.time(now), held: 0.0, note });
    }

    pub fn stop(&mut self, of: usize, now: Instant) {
        let t = self.time(now);
        let notes = &mut self.notes;
        self.held.retain(|(b, n)| {
            if *b == of {
                notes[*n].held = t - notes[*n].at;
            }
            *b != of
        });
    }

    /// The tune, what is still held let go now; none when nothing was played.
    pub fn done(mut self, now: Instant) -> Option<Tune> {
        while let Some((of, _)) = self.held.first().copied() {
            self.stop(of, now);
        }
        (!self.notes.is_empty()).then(|| Tune { instrument: self.ins.id.into(), notes: self.notes })
    }
}

// ----------------------------------------------------------------- playing

/// A tune playing: its notes given to the instrument as they come due.
pub struct Performance {
    ins: &'static Instrument,
    /// When (in samples), which button, and down or up.
    todo: Vec<(usize, usize, bool)>,
    next: usize,
    at: usize,
    length: usize,
    looped: bool,
    /// How long nothing has sounded, after the end.
    quiet: usize,
    seed: u32,
    say: Sender<Say>,
    mix: Mix,
}

impl Performance {
    pub fn new(tune: &Tune, looped: bool) -> Result<Self, String> {
        let ins = by_id(&tune.instrument).ok_or_else(|| format!("no instrument \"{}\"", tune.instrument))?;
        let when = |t: f32| (t * RATE as f32) as usize;
        let mut todo = Vec::new();
        for n in &tune.notes {
            let of = button(ins, &n.note).ok_or_else(|| format!("no note \"{}\"", n.note))?;
            todo.push((when(n.at), of, true));
            // long enough to be a note
            todo.push((when(n.at + n.held.max(0.03)), of, false));
        }
        if todo.is_empty() {
            return Err("there are no notes in it".into());
        }
        // up before down, for a note struck again
        todo.sort_by_key(|t| (t.0, t.2));
        let (say, hear) = channel();
        let length = todo.iter().map(|t| t.0).max().unwrap_or(0) + 1;
        Ok(Self { ins, todo, next: 0, at: 0, length, looped, quiet: 0, seed: 1, say, mix: Mix::new(hear) })
    }

    /// Once through, with a moment for the last notes to die away.
    pub fn duration(&self) -> Duration {
        Duration::from_secs_f32(self.length as f32 / RATE as f32 + if self.looped { 0.0 } else { 1.0 })
    }
}

impl Blocks for Performance {
    fn next(&mut self, out: &mut Vec<rodio::Sample>) -> bool {
        let over = self.at >= self.length;
        if over && (self.looped || self.quiet > RATE as usize / 2 || self.at > self.length + RATE as usize * 12) {
            return false;
        }
        while let Some((_, of, down)) = self.todo.get(self.next).filter(|t| t.0 < self.at + STEP).copied() {
            let s = if down {
                self.seed = self.seed.wrapping_add(1);
                Voice::new(self.ins, of, self.seed).map(|v| Say::Play(Box::new(v)))
            } else {
                Some(Say::LetGo(of))
            };
            if let Some(s) = s {
                let _ = self.say.send(s);
            }
            self.next += 1;
        }
        let from = out.len();
        out.extend(self.mix.by_ref().take(STEP * 2));
        let still = out[from..].iter().all(|v| v.abs() < 0.001);
        self.quiet = if over && still { self.quiet + STEP } else { 0 };
        self.at += STEP;
        true
    }

    /// Round again, the last notes still ringing.
    fn restart(&mut self) -> bool {
        (self.next, self.at, self.quiet) = (0, 0, 0);
        true
    }
}

/// The tune in a file.
pub fn open(path: &PathBuf) -> Result<Tune, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("can't open {}: {e}", path.display()))?;
    Tune::read(&text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tune(instrument: &str, notes: &[(f32, f32, &str)]) -> Tune {
        Tune { instrument: instrument.into(), notes: notes.iter().map(|(at, held, note)| Played { at: *at, held: *held, note: note.to_string() }).collect() }
    }

    #[test]
    fn a_recording_is_what_was_played() {
        let start = Instant::now();
        let t = |ms: u64| start + Duration::from_millis(ms);
        let ins = by_id("bagpipes").unwrap();
        let mut r = Recording::new(ins);
        // it starts at the first note, however long that took
        r.start(DRONES, t(5000));
        r.start(0, t(5500));
        r.stop(0, t(5750));
        r.start(8, t(5750));
        // struck again without being let go
        r.start(8, t(6000));
        let got = r.done(t(6500)).unwrap();
        assert_eq!(got, tune("bagpipes", &[(0.0, 1.5, "Drones"), (0.5, 0.25, "Low G"), (0.75, 0.25, "High A"), (1.0, 0.5, "High A")]));
        assert_eq!(got.length(), 1.5);
        assert_eq!(Tune::read(&got.written()).unwrap(), got);
        assert!(Recording::new(ins).done(t(1)).is_none());
    }

    #[test]
    fn what_cant_be_a_tune_says_why() {
        assert!(Tune::read("instrument = \"kazoo\"").unwrap_err().contains("kazoo"));
        assert!(Tune::read("instrument = \"lyre\"\nnotes = [\"0 1 C#4\"]").unwrap_err().contains("C#4"));
        assert!(Tune::read("instrument = \"lyre\"\nnotes = [\"C4\"]").is_err());
        assert!(Tune::read("instrument = \"lyre\"\nnotes = [\"0 nan C4\"]").is_err());
        assert!(Performance::new(&tune("lyre", &[]), false).is_err());
    }

    #[test]
    fn it_plays_in_time_and_ends() {
        let mut p = Performance::new(&tune("flute", &[(0.0, 0.2, "D4"), (0.6, 0.2, "A4")]), false).unwrap();
        let mut out = Vec::new();
        while p.next(&mut out) {}
        let loud = |a: f32, b: f32| { let s = &out[(a * RATE as f32) as usize * 2..(b * RATE as f32) as usize * 2]; (s.iter().map(|v| v * v).sum::<f32>() / s.len() as f32).sqrt() };
        assert!(loud(0.1, 0.2) > 0.05 && loud(0.7, 0.8) > 0.05);
        assert!(loud(0.5, 0.6) < loud(0.1, 0.2) / 5.0, "silent between them");
        let secs = out.len() as f32 / 2.0 / RATE as f32;
        assert!((1.2..5.0).contains(&secs), "{secs}");

        // over and over, it is exactly as long as the tune
        let mut p = Performance::new(&tune("lute", &[(0.0, 0.5, "G3"), (0.5, 0.5, "D4")]), true).unwrap();
        let mut out = Vec::new();
        while p.next(&mut out) {}
        assert!((out.len() as f32 / 2.0 / RATE as f32 - 1.0).abs() < 0.002);
        assert!(p.restart() && p.next(&mut out));
        assert!(out[out.len() - 64..].iter().any(|v| v.abs() > 0.001), "the last note rings into the next time round");
    }

    #[test]
    fn a_tune_never_goes_over_another() {
        let dir = std::env::temp_dir().join(format!("dnd-tunes-{}", std::process::id()));
        let t = tune("drum", &[(0.0, 0.1, "Low"), (0.5, 0.5, "Roll")]);
        assert_eq!(t.save(&dir, "The Mill: a/b").unwrap(), "The Mill- a-b.tune");
        assert_eq!(t.save(&dir, "The Mill: a/b").unwrap(), "The Mill- a-b 2.tune");
        assert_eq!(t.save(&dir, " .. ").unwrap(), "--.tune");
        assert!(is_tune(&dir.join("--.tune")));
        assert_eq!(open(&dir.join("The Mill- a-b.tune")).unwrap(), t);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
