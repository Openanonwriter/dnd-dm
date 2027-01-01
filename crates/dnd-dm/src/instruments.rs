//! The SRD's musical instruments, to play by hand on the Soundboard. The app
//! makes their sound itself: plucked and struck strings from a string model
//! (Karplus-Strong), winds and the bow from their overtones, the drum from
//! short bursts, all of it in a little room echo.

use std::f32::consts::TAU;
use crate::tunes::{Recording, Tune, LONGEST};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Instant;

/// Samples a second.
pub const RATE: u32 = 48_000;
const SR: f32 = RATE as f32;
/// The most notes ringing at once; the oldest give way.
const MOST: usize = 32;
/// The bagpipes' low A, a little above today's concert B flat.
const PIPES_A: f32 = 470.0;
/// The bagpipes' drones among an instrument's notes.
pub const DRONES: usize = usize::MAX;

/// How an instrument sounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sound {
    Bagpipes,
    Drum,
    Dulcimer,
    Flute,
    Horn,
    Lute,
    Lyre,
    PanFlute,
    Shawm,
    Viol,
}

/// The notes an instrument has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Notes {
    /// Every half step from one MIDI note to another, laid out like a piano.
    Keys(i32, i32),
    /// These MIDI notes and no others.
    Strings(&'static [i32]),
    /// A tube with no holes: the 2nd to 12th overtones of a low D.
    Overtones,
    Pipes,
    Strokes,
}

pub struct Instrument {
    /// As in the content's items.
    pub id: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    pub sound: Sound,
    pub notes: Notes,
    /// How many notes at once.
    pub many: usize,
}

/// One button to play.
#[derive(Debug, Clone, PartialEq)]
pub struct Note {
    pub name: String,
    pub freq: f32,
    /// For a piano's keys.
    pub midi: Option<i32>,
}

/// By the SRD's list. The ranges are those of a common size of each.
pub const ALL: [Instrument; 10] = [
    Instrument { id: "bagpipes", name: "Bagpipes", about: "Nine notes in the pipes' own tuning, under their pipers' names. A note holds while pressed, one at a time.", sound: Sound::Bagpipes, notes: Notes::Pipes, many: 1 },
    Instrument { id: "drum", name: "Drum", about: "No notes, but four strokes. The roll goes on while pressed.", sound: Sound::Drum, notes: Notes::Strokes, many: 4 },
    Instrument { id: "dulcimer", name: "Dulcimer", about: "Strings struck with small hammers, three octaves. Notes ring on after you let go.", sound: Sound::Dulcimer, notes: Notes::Keys(50, 86), many: 10 },
    Instrument { id: "flute", name: "Flute", about: "A wooden flute in D. A note holds while pressed, one at a time.", sound: Sound::Flute, notes: Notes::Keys(62, 93), many: 1 },
    Instrument { id: "horn", name: "Horn", about: "A horn without valves has only its natural notes, some a little off from other instruments'. One at a time.", sound: Sound::Horn, notes: Notes::Overtones, many: 1 },
    Instrument { id: "lute", name: "Lute", about: "Six courses of strings from a low G, with twelve frets. Play chords; notes ring on after you let go.", sound: Sound::Lute, notes: Notes::Keys(43, 79), many: 6 },
    Instrument { id: "lyre", name: "Lyre", about: "Seven strings, a note each. Play chords; notes ring on after you let go.", sound: Sound::Lyre, notes: Notes::Strings(&[60, 62, 64, 65, 67, 69, 71]), many: 7 },
    Instrument { id: "pan_flute", name: "Pan flute", about: "Three octaves of pipes, breathy and high. The notes between the pipes come from tilting them. One at a time.", sound: Sound::PanFlute, notes: Notes::Keys(67, 103), many: 1 },
    Instrument { id: "shawm", name: "Shawm", about: "A loud reed, the oboe's forebear. A note holds while pressed, one at a time.", sound: Sound::Shawm, notes: Notes::Keys(62, 83), many: 1 },
    Instrument { id: "viol", name: "Viol", about: "Bowed, the bass size, as high as its frets go. A note holds while pressed, two at a time.", sound: Sound::Viol, notes: Notes::Keys(38, 69), many: 2 },
];

pub fn by_id(id: &str) -> Option<&'static Instrument> {
    ALL.iter().find(|i| i.id == id)
}

/// "C#4": middle C is C4.
pub fn note_name(midi: i32) -> String {
    const NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
    format!("{}{}", NAMES[midi.rem_euclid(12) as usize], midi.div_euclid(12) - 1)
}

/// Is it one of a piano's black keys?
pub fn is_black(midi: i32) -> bool {
    matches!(midi.rem_euclid(12), 1 | 3 | 6 | 8 | 10)
}

pub fn pitch(midi: i32) -> f32 {
    440.0 * 2f32.powf((midi - 69) as f32 / 12.0)
}

impl Instrument {
    pub fn buttons(&self) -> Vec<Note> {
        let of = |m: i32| Note { name: note_name(m), freq: pitch(m), midi: Some(m) };
        let bare = |name: &str, freq: f32| Note { name: name.into(), freq, midi: None };
        match self.notes {
            Notes::Keys(low, high) => (low..=high).map(of).collect(),
            Notes::Strings(list) => list.iter().map(|m| Note { midi: None, ..of(*m) }).collect(),
            Notes::Overtones => ["D3", "A3", "D4", "F#4", "A4", "C5", "D5", "E5", "F#5", "G#5", "A5"].iter().zip(2..).map(|(n, k)| bare(n, pitch(38) * k as f32)).collect(),
            Notes::Pipes => [("Low G", 7.0 / 8.0), ("Low A", 1.0), ("B", 9.0 / 8.0), ("C", 5.0 / 4.0), ("D", 4.0 / 3.0), ("E", 3.0 / 2.0), ("F", 5.0 / 3.0), ("High G", 7.0 / 4.0), ("High A", 2.0)]
                .iter()
                .map(|(n, r)| bare(n, PIPES_A * r))
                .collect(),
            Notes::Strokes => ["Low", "High", "Rim", "Roll"].iter().map(|n| bare(n, 0.0)).collect(),
        }
    }

    /// Do its notes ring on when let go?
    #[cfg(test)]
    pub fn rings(&self) -> bool {
        matches!(self.sound, Sound::Dulcimer | Sound::Lute | Sound::Lyre)
    }
}

// ------------------------------------------------------------------ voices

/// Noise, the same each time for the same seed.
struct Hiss(u32);

impl Hiss {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0
    }
}

/// A string: a delay as long as one swing, its sound going round and
/// losing its brightness.
struct Str {
    line: Vec<f32>,
    at: usize,
    last: f32,
    /// How much of the sample before is mixed in.
    soft: f32,
    /// What is left after each round.
    keep: f32,
    /// The part of the swing shorter than a sample (an all-pass).
    all: f32,
    all_in: f32,
    all_out: f32,
}

impl Str {
    /// `bright` 0 to 1; `ring` the seconds until it is a thousandth as loud.
    fn new(freq: f32, bright: f32, soft: f32, ring: f32, seed: u32) -> Self {
        let period = SR / freq;
        let n = (period - soft - 0.1).floor().max(2.0);
        let part = period - soft - n;
        let len = n as usize;
        let mut hiss = Hiss(seed | 1);
        let mut low = 0.0;
        // two rounds of the filter, so its start doesn't show
        let burst: Vec<f32> = (0..len * 2).map(|_| { low += (hiss.next() - low) * bright; low }).skip(len).collect();
        // struck a sixth of the way along
        let hit = (len / 6).max(1);
        let mut line: Vec<f32> = (0..len).map(|i| burst[i] - burst[(i + len - hit) % len]).collect();
        let mean = line.iter().sum::<f32>() / len as f32;
        let loud = (line.iter().map(|v| (v - mean) * (v - mean)).sum::<f32>() / len as f32).sqrt().max(1e-6);
        line.iter_mut().for_each(|v| *v = (*v - mean) / loud);
        Self { line, at: 0, last: 0.0, soft, keep: 10f32.powf(-3.0 / (freq * ring)), all: (1.0 - part) / (1.0 + part), all_in: 0.0, all_out: 0.0 }
    }

    fn next(&mut self) -> f32 {
        let out = self.line[self.at];
        let y = self.keep * ((1.0 - self.soft) * out + self.soft * self.last);
        self.last = out;
        let z = self.all * y + self.all_in - self.all * self.all_out;
        (self.all_in, self.all_out) = (y, z);
        self.line[self.at] = z;
        self.at = (self.at + 1) % self.line.len();
        out
    }
}

const TABLE: usize = 2048;

/// One swing of a note made of overtones, as loud as the others.
fn table(freq: f32, amp: impl Fn(f32) -> f32) -> Vec<f32> {
    let mut t = vec![0.0; TABLE];
    for n in 1..=40 {
        let n = n as f32;
        if freq * n > SR * 0.42 {
            break;
        }
        let a = amp(n);
        if a > 1e-4 {
            // starts spread out, so the swing has no spike
            let from = n * n * 0.7;
            t.iter_mut().enumerate().for_each(|(i, v)| *v += a * (TAU * n * i as f32 / TABLE as f32 + from).sin());
        }
    }
    let loud = (t.iter().map(|v| v * v).sum::<f32>() / TABLE as f32).sqrt().max(1e-6);
    t.iter_mut().for_each(|v| *v /= loud);
    t
}

/// A hump of loudness round a pitch, as a body or bore gives.
fn hump(freq: f32, centre: f32, wide: f32) -> f32 {
    let x = (freq / centre).ln() / wide;
    (-x * x).exp()
}

/// A held note: blown, reeded or bowed.
struct Held {
    soft: Vec<f32>,
    bright: Vec<f32>,
    phase: f32,
    step: f32,
    env: f32,
    /// Seconds to swell and to die away.
    swell: f32,
    fall: f32,
    /// How bright it gets.
    shine: f32,
    /// Wavering: how far (a part of the pitch) and how fast.
    waver: (f32, f32),
    /// Breath or bow noise: at the start, and after.
    breath: (f32, f32),
    low: f32,
    hiss: Hiss,
}

impl Held {
    fn next(&mut self, t: f32, held: bool) -> f32 {
        let (to, time) = if held { (1.0, self.swell) } else { (0.0, self.fall) };
        self.env += (to - self.env) * (1.0 - (-3.0 / (time * SR)).exp());
        // the wavering comes in as the note is held
        let waver = if self.waver.0 > 0.0 { ((t - 0.25) * 2.5).clamp(0.0, 1.0) * self.waver.0 * (TAU * self.waver.1 * t).sin() } else { 0.0 };
        self.phase = (self.phase + self.step * (1.0 + waver)).fract();
        let x = self.phase * TABLE as f32;
        let (i, part) = (x as usize % TABLE, x.fract());
        let read = |w: &[f32]| w[i] + (w[(i + 1) % TABLE] - w[i]) * part;
        let shine = self.shine * self.env * self.env;
        let tone = read(&self.soft) * (1.0 - shine) + read(&self.bright) * shine;
        self.low += (self.hiss.next() - self.low) * 0.25;
        let breath = self.breath.1 + (self.breath.0 - self.breath.1) * (-t * 14.0).exp();
        (tone + self.low * breath) * self.env
    }
}

/// A drum stroke, `t` seconds after it.
fn stroke(kind: usize, t: f32, hiss: f32) -> f32 {
    // a skin's tone falls as it settles: the swings so far
    let skin = |f: f32, up: f32, die: f32| (TAU * (f * t + up / 30.0 * (1.0 - (-30.0 * t).exp()))).sin() * (-die * t).exp();
    match kind {
        0 => skin(78.0, 55.0, 6.5) * 1.2 + 0.35 * skin(124.0, 40.0, 12.0) + hiss * 0.35 * (-70.0 * t).exp(),
        1 => skin(175.0, 80.0, 11.0) + 0.4 * skin(278.0, 60.0, 17.0) + hiss * 0.5 * (-55.0 * t).exp(),
        _ => 0.6 * (TAU * 830.0 * t).sin() * (-48.0 * t).exp() + 0.45 * (TAU * 1310.0 * t).sin() * (-60.0 * t).exp() + hiss * 0.5 * (-110.0 * t).exp(),
    }
}

enum Make {
    /// A pair of strings, a hair apart in pitch.
    Strings(Str, Option<Str>),
    Held(Vec<Held>),
    Stroke(usize),
    /// Its strokes so far: how long ago and how hard.
    Roll(Vec<(f32, f32)>),
}

/// One note sounding.
pub struct Voice {
    /// The button it is of.
    of: usize,
    make: Make,
    gain: f32,
    /// Seconds it lasts by itself.
    lasts: f32,
    age: u32,
    held: bool,
    /// Cut short: how much is left.
    hushed: Option<f32>,
    let_go_at: Option<u32>,
    hiss: Hiss,
}

impl Voice {
    pub fn new(ins: &Instrument, of: usize, seed: u32) -> Option<Self> {
        let seed = seed.wrapping_mul(2_654_435_761) | 1;
        let long = f32::INFINITY;
        let held = |f: f32, soft: &dyn Fn(f32) -> f32, bright: &dyn Fn(f32) -> f32, shine, swell, fall, waver, breath| Held {
            soft: table(f, soft),
            bright: table(f, bright),
            phase: 0.0,
            step: f / SR,
            env: 0.0,
            swell,
            fall,
            shine,
            waver,
            breath,
            low: 0.0,
            hiss: Hiss(seed),
        };
        let (make, gain, lasts) = if of == DRONES {
            if ins.sound != Sound::Bagpipes {
                return None;
            }
            let reed = |n: f32| n.powf(-0.9);
            let drone = |f: f32| held(f, &reed, &reed, 0.0, 0.25, 0.2, (0.0, 0.0), (0.0, 0.0));
            (Make::Held(vec![drone(PIPES_A / 4.0), drone(PIPES_A / 2.0), drone(PIPES_A / 2.0 * 1.0009)]), 0.045, long)
        } else {
            let f = ins.buttons().get(of)?.freq;
            let list = |a: &'static [f32]| move |n: f32| a.get(n as usize - 1).copied().unwrap_or(0.0);
            // low strings ring longest
            let ring = |at_c4: f32| at_c4 * (261.6 / f).powf(0.45);
            match ins.sound {
                Sound::Lute => (Make::Strings(Str::new(f, 0.45, 0.32, ring(2.6), seed), Some(Str::new(f * 1.0012, 0.4, 0.32, ring(2.3), seed ^ 0x5bd1))), 0.1, ring(2.8)),
                Sound::Lyre => (Make::Strings(Str::new(f, 0.28, 0.42, ring(3.2), seed), None), 0.16, ring(3.4)),
                Sound::Dulcimer => (Make::Strings(Str::new(f, 0.8, 0.12, ring(4.5), seed), Some(Str::new(f * 1.0016, 0.8, 0.12, ring(4.0), seed ^ 0x5bd1))), 0.1, ring(4.8)),
                Sound::Flute => (Make::Held(vec![held(f, &list(&[1.0, 0.22, 0.07, 0.02]), &list(&[1.0, 0.45, 0.2, 0.08, 0.04, 0.02]), 0.7, 0.07, 0.07, (0.0035, 5.0), (0.5, 0.09))]), 0.13, long),
                Sound::PanFlute => (Make::Held(vec![held(f, &list(&[1.0, 0.03, 0.16, 0.01, 0.04]), &list(&[1.0, 0.05, 0.25, 0.02, 0.08]), 0.6, 0.04, 0.09, (0.003, 4.6), (2.2, 0.22))]), 0.11, long),
                Sound::Horn => (Make::Held(vec![held(f, &|n| n.powf(-2.0), &|n| n.powf(-0.7) * (0.25 + hump(f * n, 620.0, 0.9)), 0.8, 0.1, 0.1, (0.0, 0.0), (0.12, 0.0))]), 0.14, long),
                Sound::Shawm => {
                    let reed = |n: f32| 0.06 / n + hump(f * n, 1150.0, 0.55) + 0.45 * hump(f * n, 2900.0, 0.4);
                    (Make::Held(vec![held(f, &reed, &reed, 0.0, 0.03, 0.05, (0.002, 5.4), (0.1, 0.01))]), 0.12, long)
                }
                Sound::Viol => {
                    let body = |n: f32| (0.3 + hump(f * n, 260.0, 0.5) + 0.7 * hump(f * n, 640.0, 0.45) + 0.4 * hump(f * n, 1500.0, 0.4)) / n;
                    (Make::Held(vec![held(f, &|n| body(n) / n.sqrt(), &body, 0.85, 0.16, 0.16, (0.004, 5.2), (0.5, 0.06))]), 0.12, long)
                }
                Sound::Bagpipes => {
                    let reed = |n: f32| n.powf(-0.5) * (0.25 + hump(f * n, 1500.0, 0.8));
                    (Make::Held(vec![held(f, &reed, &reed, 0.0, 0.012, 0.015, (0.0, 0.0), (0.0, 0.0))]), 0.1, long)
                }
                Sound::Drum if of == 3 => (Make::Roll(Vec::new()), 0.3, long),
                Sound::Drum => (Make::Stroke(of), 0.42, [1.1, 0.7, 0.2][of]),
            }
        };
        Some(Self { of, make, gain, lasts, age: 0, held: true, hushed: None, let_go_at: None, hiss: Hiss(seed ^ 0x9e37) })
    }

    fn let_go(&mut self) {
        if self.held {
            self.held = false;
            self.let_go_at = Some(self.age);
        }
    }

    fn hush(&mut self) {
        self.hushed.get_or_insert(1.0);
    }

    fn next(&mut self) -> f32 {
        let t = self.age as f32 / SR;
        self.age += 1;
        let held = self.held;
        let v = match &mut self.make {
            Make::Strings(a, b) => a.next() + b.as_mut().map_or(0.0, |b| b.next()),
            Make::Held(list) => list.iter_mut().map(|h| h.next(t, held)).sum(),
            Make::Stroke(k) => stroke(*k, t, self.hiss.next()),
            Make::Roll(hits) => {
                // about eighteen strokes a second, no two quite alike
                if held && hits.last().is_none_or(|h| h.0 > 0.05 + 0.012 * h.1) {
                    let n = self.hiss.next();
                    hits.push((0.0, 0.75 + 0.25 * n));
                    if hits.len() > 6 {
                        hits.remove(0);
                    }
                }
                let h = self.hiss.next();
                hits.iter_mut().map(|hit| { let v = stroke(1, hit.0, h) * hit.1; hit.0 += 1.0 / SR; v }).sum()
            }
        };
        let left = match &mut self.hushed {
            Some(left) => {
                *left = (*left - 1.0 / (0.02 * SR)).max(0.0);
                *left
            }
            None => 1.0,
        };
        v * self.gain * left
    }

    fn done(&self) -> bool {
        self.hushed.is_some_and(|l| l <= 0.0)
            || self.age as f32 / SR > self.lasts
            || self.let_go_at.is_some_and(|at| match self.make {
                Make::Held(_) => self.age - at > (SR * 0.6) as u32,
                Make::Roll(_) => self.age - at > (SR * 0.7) as u32,
                _ => false,
            })
    }
}

// -------------------------------------------------------------- the player

pub enum Say {
    Play(Box<Voice>),
    LetGo(usize),
    LetAllGo,
    Hush,
    Loud(f32),
}

/// A small room: echoes going round, and spread out.
struct Room {
    combs: [(Vec<f32>, usize, f32); 4],
    spread: [(Vec<f32>, usize); 2],
}

impl Room {
    fn new(wider: usize) -> Self {
        let line = |n: usize| (vec![0.0; n + wider], 0, 0.0);
        Self { combs: [line(1687), line(1601), line(2053), line(2251)], spread: [(vec![0.0; 605 + wider], 0), (vec![0.0; 480 + wider], 0)] }
    }

    fn next(&mut self, x: f32) -> f32 {
        let mut out = 0.0;
        for (line, at, low) in &mut self.combs {
            let y = line[*at];
            *low += (y - *low) * 0.6;
            line[*at] = x + *low * 0.76;
            *at = (*at + 1) % line.len();
            out += y;
        }
        for (line, at) in &mut self.spread {
            let y = line[*at];
            line[*at] = out + y * 0.5;
            out = y - out;
            *at = (*at + 1) % line.len();
        }
        out * 0.25
    }
}

/// Everything played by hand, mixed: left and right in turn.
pub struct Mix {
    hear: Receiver<Say>,
    voices: Vec<Voice>,
    rooms: [Room; 2],
    loud: f32,
    to_loud: f32,
    count: u32,
    right: Option<f32>,
}

impl Mix {
    pub fn new(hear: Receiver<Say>) -> Self {
        Self { hear, voices: Vec::new(), rooms: [Room::new(0), Room::new(37)], loud: 1.0, to_loud: 1.0, count: 0, right: None }
    }

    fn listen(&mut self) {
        while let Ok(say) = self.hear.try_recv() {
            match say {
                Say::Play(v) => {
                    // a string can only sound once
                    self.voices.iter_mut().filter(|o| o.of == v.of).for_each(Voice::hush);
                    let on = self.voices.iter().filter(|o| o.hushed.is_none()).count();
                    if on >= MOST {
                        if let Some(o) = self.voices.iter_mut().find(|o| o.hushed.is_none() && o.of != DRONES) {
                            o.hush();
                        }
                    }
                    self.voices.push(*v);
                }
                Say::LetGo(of) => self.voices.iter_mut().filter(|o| o.of == of).for_each(Voice::let_go),
                Say::LetAllGo => self.voices.iter_mut().for_each(Voice::let_go),
                Say::Hush => self.voices.iter_mut().for_each(Voice::hush),
                Say::Loud(l) => self.to_loud = l,
            }
        }
    }
}

impl Iterator for Mix {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if let Some(r) = self.right.take() {
            return Some(r);
        }
        if self.count.is_multiple_of(32) {
            self.listen();
            self.voices.retain(|v| !v.done());
        }
        self.count = self.count.wrapping_add(1);
        self.loud += (self.to_loud - self.loud) * 0.002;
        let dry: f32 = self.voices.iter_mut().map(Voice::next).sum();
        let [l, r] = &mut self.rooms;
        // many notes at once are pressed together, not cut off
        let out = |wet: f32| ((dry + wet * 0.2) * self.loud).tanh();
        let (l, r) = (out(l.next(dry)), out(r.next(dry)));
        self.right = Some(r);
        Some(l)
    }
}

impl rodio::Source for Mix {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> rodio::ChannelCount {
        rodio::ChannelCount::new(2).unwrap()
    }
    fn sample_rate(&self) -> rodio::SampleRate {
        rodio::SampleRate::new(RATE).unwrap()
    }
    fn total_duration(&self) -> Option<std::time::Duration> {
        None
    }
}

/// Which buttons are down, and what sounds for it.
#[derive(Default)]
struct Hands {
    /// The oldest first.
    down: Vec<usize>,
    on: Vec<usize>,
}

impl Hands {
    /// The buttons now down, and whether each was pressed just now. Says
    /// which notes stop and which start: with more down than an instrument
    /// can play, the newest sound, and the others come back after.
    fn press(&mut self, now: &[(usize, bool)], many: usize) -> (Vec<usize>, Vec<usize>) {
        self.down.retain(|d| now.iter().any(|(n, again)| n == d && !again));
        for (n, _) in now {
            if !self.down.contains(n) {
                self.down.push(*n);
            }
        }
        let on = self.down[self.down.len().saturating_sub(many)..].to_vec();
        let stop = self.on.iter().filter(|n| !on.contains(n)).copied().collect();
        let start = on.iter().filter(|n| !self.on.contains(n) || now.contains(&(**n, true))).copied().collect();
        self.on = on;
        (stop, start)
    }
}

/// The instruments being played: what the screen tells, and the sound.
#[derive(Default)]
pub struct Band {
    out: Option<(rodio::MixerDeviceSink, Sender<Say>)>,
    hands: Hands,
    /// The instrument in hand.
    which: &'static str,
    drones: bool,
    /// Told what is down since the last frame.
    told: bool,
    loud: f32,
    count: u32,
    rec: Option<Recording>,
    /// The last tune recorded, until it is taken.
    recorded: Option<Tune>,
}

impl Band {
    /// Its own way out: shorter than the one for tracks, so a note comes as
    /// the button goes down.
    fn open(&mut self) -> Result<(), String> {
        if self.out.is_some() {
            return Ok(());
        }
        let build = |short: bool| {
            let b = rodio::DeviceSinkBuilder::from_default_device().map_err(|e| e.to_string())?;
            let b = if short { b.with_buffer_size(rodio::cpal::BufferSize::Fixed(512)) } else { b };
            b.open_stream().map_err(|e| e.to_string())
        };
        let mut sink = build(true).or_else(|_| build(false)).map_err(|e| format!("no sound device ({e})"))?;
        sink.log_on_drop(false);
        let (say, hear) = channel();
        sink.mixer().add(Mix::new(hear));
        let _ = say.send(Say::Loud(self.loud));
        self.out = Some((sink, say));
        Ok(())
    }

    fn say(&self, s: Say) {
        if let Some((_, tx)) = &self.out {
            let _ = tx.send(s);
        }
    }

    fn start(&mut self, ins: &Instrument, of: usize) -> Result<(), String> {
        self.open()?;
        self.count = self.count.wrapping_add(1);
        if let Some(v) = Voice::new(ins, of, self.count) {
            self.say(Say::Play(Box::new(v)));
            if let Some(r) = &mut self.rec {
                r.start(of, Instant::now());
            }
        }
        Ok(())
    }

    /// What is down on an instrument this frame, each with whether it was
    /// pressed just now, and how loud (1 is as it is).
    pub fn play(&mut self, ins: &'static Instrument, now: &[(usize, bool)], loud: f32) -> Result<(), String> {
        self.told = true;
        if self.which != ins.id {
            self.let_all_go();
            self.which = ins.id;
        }
        if loud != self.loud {
            self.loud = loud;
            self.say(Say::Loud(loud));
        }
        let (stop, start) = self.hands.press(now, ins.many);
        for of in stop {
            self.say(Say::LetGo(of));
            if let Some(r) = &mut self.rec {
                r.stop(of, Instant::now());
            }
        }
        for of in start {
            self.start(ins, of)?;
        }
        if self.rec.as_ref().is_some_and(|r| r.time(Instant::now()) > LONGEST) {
            self.stop_recording();
        }
        Ok(())
    }

    /// Record from the next note on. Drones already humming are its first.
    pub fn record(&mut self, ins: &'static Instrument) {
        let mut r = Recording::new(ins);
        if self.drones {
            r.start(DRONES, Instant::now());
        }
        self.recorded = None;
        self.rec = Some(r);
    }

    pub fn recording(&self) -> Option<&Recording> {
        self.rec.as_ref()
    }

    /// Stop recording; the tune is there to take.
    pub fn stop_recording(&mut self) {
        if let Some(r) = self.rec.take() {
            self.recorded = r.done(Instant::now());
        }
    }

    pub fn take_recorded(&mut self) -> Option<Tune> {
        self.recorded.take()
    }

    /// The buttons sounding.
    pub fn on(&self) -> &[usize] {
        &self.hands.on
    }

    pub fn drones(&self) -> bool {
        self.drones
    }

    pub fn set_drones(&mut self, ins: &'static Instrument, on: bool) -> Result<(), String> {
        if on == self.drones {
            return Ok(());
        }
        if on {
            self.start(ins, DRONES)?;
        } else {
            self.say(Say::LetGo(DRONES));
            if let Some(r) = &mut self.rec {
                r.stop(DRONES, Instant::now());
            }
        }
        self.drones = on;
        Ok(())
    }

    /// Let everything down go, the drones too. A recording ends there.
    pub fn let_all_go(&mut self) {
        self.stop_recording();
        self.say(Say::LetAllGo);
        self.hands = Hands::default();
        self.drones = false;
    }

    /// Silence, now.
    pub fn hush(&mut self) {
        self.let_all_go();
        self.say(Say::Hush);
    }

    /// Once a frame: off the instruments' screen, what is down is let go.
    /// True while something is down.
    pub fn tick(&mut self) -> bool {
        let busy = self.drones || !self.hands.down.is_empty() || self.rec.is_some();
        if busy && !self.told {
            self.let_all_go();
        }
        self.told = false;
        busy
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A note alone: held for a while, then let go for a while.
    fn sound(ins: &Instrument, of: usize, held: f32, after: f32) -> Vec<f32> {
        let mut v = Voice::new(ins, of, 7).unwrap();
        let mut out: Vec<f32> = (0..(held * SR) as usize).map(|_| v.next()).collect();
        v.let_go();
        out.extend((0..(after * SR) as usize).map(|_| if v.done() { 0.0 } else { v.next() }));
        out
    }

    fn loud(s: &[f32]) -> f32 {
        (s.iter().map(|v| v * v).sum::<f32>() / s.len() as f32).sqrt()
    }

    /// How strong a pitch is in a sound.
    fn strong(s: &[f32], f: f32) -> f32 {
        let (mut a, mut b) = (0.0f64, 0.0f64);
        for (i, v) in s.iter().enumerate() {
            let w = 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / s.len() as f64).cos();
            let x = std::f64::consts::TAU * f as f64 * i as f64 / SR as f64;
            a += *v as f64 * w * x.cos();
            b += *v as f64 * w * x.sin();
        }
        a.hypot(b) as f32
    }

    #[test]
    fn the_srds_ten_and_their_notes() {
        let count = |id: &str| by_id(id).unwrap().buttons().len();
        let counts: Vec<usize> = ALL.iter().map(|i| count(i.id)).collect();
        assert_eq!(counts, [9, 4, 37, 32, 11, 37, 7, 37, 22, 32]);
        let ends = |id: &str| { let b = by_id(id).unwrap().buttons(); format!("{} {}", b[0].name, b.last().unwrap().name) };
        assert_eq!(ends("lute"), "G2 G5");
        assert_eq!(ends("viol"), "D2 A4");
        assert_eq!(ends("shawm"), "D4 B5");
        assert_eq!(ends("bagpipes"), "Low G High A");
        assert_eq!((note_name(60), note_name(61)), ("C4".into(), "C#4".into()));
        // the horn's own notes are near those they are called by
        for n in by_id("horn").unwrap().buttons() {
            let m = (38..90).find(|m| note_name(*m) == n.name).unwrap();
            let cents = 1200.0 * (n.freq / pitch(m)).log2();
            assert!(cents.abs() <= 50.0, "{} is {cents} off", n.name);
        }
    }

    #[test]
    fn every_note_is_heard_in_tune() {
        for ins in ALL.iter().filter(|i| i.sound != Sound::Drum) {
            let all = ins.buttons();
            for of in (0..all.len()).step_by(5).chain([all.len() - 1]) {
                let s = sound(ins, of, 0.7, 0.0);
                let (f, tail) = (all[of].freq, &s[(0.1 * SR) as usize..]);
                let best = (-12..=12).map(|c| c as f32 * 5.0).max_by(|a, b| strong(tail, f * 2f32.powf(a / 1200.0)).total_cmp(&strong(tail, f * 2f32.powf(b / 1200.0)))).unwrap();
                assert!(best.abs() <= 10.0, "{} {} is {best} cents off", ins.name, all[of].name);
            }
        }
    }

    #[test]
    fn none_drowns_out_another() {
        for ins in &ALL {
            for of in 0..ins.buttons().len() {
                let s = sound(ins, of, 0.3, 0.0);
                assert!(s.iter().all(|v| v.is_finite() && v.abs() < 1.0), "{} {of}", ins.name);
                let l = loud(&s);
                assert!((0.03..0.3).contains(&l), "{} {of} is {l} loud", ins.name);
            }
        }
    }

    #[test]
    fn strings_ring_on_and_breath_stops() {
        let after = |id: &str| {
            let s = sound(by_id(id).unwrap(), 4, 0.3, 0.6);
            loud(&s[(0.6 * SR) as usize..(0.7 * SR) as usize]) / loud(&s[..(0.3 * SR) as usize])
        };
        for i in ALL.iter().filter(|i| i.sound != Sound::Drum) {
            let left = after(i.id);
            assert_eq!(left > 0.1, i.rings(), "{} has {left} left", i.name);
        }
        let mut v = Voice::new(by_id("lute").unwrap(), 0, 1).unwrap();
        v.hush();
        (0..(0.03 * SR) as usize).for_each(|_| { v.next(); });
        assert!(v.done());
    }

    #[test]
    fn hands_on_the_keys() {
        let mut h = Hands::default();
        assert_eq!(h.press(&[(3, true)], 1), (vec![], vec![3]));
        assert_eq!(h.press(&[(3, false)], 1), (vec![], vec![]));
        // a breath is one note: the newest, and the older comes back
        assert_eq!(h.press(&[(3, false), (5, true)], 1), (vec![3], vec![5]));
        assert_eq!(h.press(&[(3, false)], 1), (vec![5], vec![3]));
        // let go and pressed again between two frames
        assert_eq!(h.press(&[(3, true)], 1), (vec![], vec![3]));
        assert_eq!(h.press(&[], 1), (vec![3], vec![]));
        assert_eq!(h.press(&[(1, true), (2, true), (4, true)], 6), (vec![], vec![1, 2, 4]));
    }

    /// Opens the computer's own sound, silently, so it is run by hand.
    #[test]
    #[ignore]
    fn the_sound_device_opens() {
        let mut band = Band::default();
        let lute = by_id("lute").unwrap();
        band.play(lute, &[(0, true), (9, true)], 0.0).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(300));
        assert_eq!(band.on(), [0, 9]);
        assert!(band.tick());
        assert!(band.tick(), "nothing told: let go");
        assert!(!band.tick());

        // a full hand of strings has to be made far faster than it is heard
        let (say, hear) = channel();
        for of in 0..MOST {
            say.send(Say::Play(Box::new(Voice::new(lute, of, of as u32).unwrap()))).unwrap();
        }
        let from = std::time::Instant::now();
        let n = Mix::new(hear).take(RATE as usize * 2).filter(|v| v.is_finite()).count();
        println!("{n} samples: {} times as fast as heard", 1.0 / from.elapsed().as_secs_f32());
    }

    #[test]
    fn the_mix_plays_and_falls_silent() {
        let (say, hear) = channel();
        let mut mix = Mix::new(hear);
        let lute = by_id("lute").unwrap();
        for (i, of) in [5, 9, 12, 17, 21].into_iter().enumerate() {
            say.send(Say::Play(Box::new(Voice::new(lute, of, i as u32).unwrap()))).unwrap();
        }
        let s: Vec<f32> = mix.by_ref().take(RATE as usize).collect();
        assert!(loud(&s) > 0.05 && s.iter().all(|v| v.abs() < 1.0));
        say.send(Say::Hush).unwrap();
        mix.by_ref().take(RATE as usize * 4).for_each(drop);
        assert!(mix.voices.is_empty());
        assert!(loud(&mix.take(4800).collect::<Vec<_>>()) < 0.001, "the echo dies away");
    }
}
