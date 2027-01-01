//! Changing a recorded voice. The pitch is followed through the recording,
//! which is cut into grains a period or so long and laid out again closer or
//! further apart (higher, lower) and each stretched or squeezed (a bigger or
//! smaller throat); so the words keep their pace. Whispering puts breath
//! through the shapes the mouth made. The rest are plain effects.

use dnd_core::voices::{Like, Voice};
use std::f32::consts::{PI, TAU};
use std::path::Path;

/// The longest line, in seconds.
pub const LONGEST: f32 = 180.0;
/// How loud every line is made, so none has to be turned up.
const LOUD: f32 = 0.12;

/// Something said: one channel.
#[derive(Debug, Clone, PartialEq)]
pub struct Take {
    pub rate: u32,
    pub samples: Vec<f32>,
}

impl Take {
    pub fn seconds(&self) -> f32 {
        self.samples.len() as f32 / self.rate as f32
    }

    /// From the microphone: rumble taken out, the silence before and after
    /// cut off, at an even loudness. None when nothing was said.
    pub fn heard(rate: u32, mut s: Vec<f32>) -> Option<Take> {
        high_pass(&mut s, rate, 70.0);
        let step = rate as usize / 50;
        let levels: Vec<f32> = s.chunks(step.max(1)).map(rms).collect();
        let top = levels.iter().cloned().fold(0.0, f32::max);
        if top < 0.003 {
            return None;
        }
        let said = |l: &f32| *l > top * 0.06;
        let (a, b) = (levels.iter().position(said)?, levels.iter().rposition(said)?);
        // a breath of room either side
        let (a, b) = (a.saturating_sub(6) * step, ((b + 13) * step).min(s.len()));
        let mut samples = s[a..b].to_vec();
        let edge = (rate as usize / 100).min(samples.len() / 2).max(1);
        let n = samples.len();
        for i in 0..edge {
            let g = i as f32 / edge as f32;
            samples[i] *= g;
            samples[n - 1 - i] *= g;
        }
        even(&mut samples, rate);
        Some(Take { rate, samples })
    }

    pub fn read(path: &Path) -> Result<Take, String> {
        let bad = |e: hound::Error| format!("can't read {}: {e}", path.display());
        let mut r = hound::WavReader::open(path).map_err(bad)?;
        let spec = r.spec();
        if spec.channels != 1 || spec.sample_format != hound::SampleFormat::Int || spec.bits_per_sample != 16 || !(8000..=192_000).contains(&spec.sample_rate) {
            return Err(format!("{} isn't one of the app's own recordings", path.display()));
        }
        let samples = r.samples::<i16>().map(|s| s.map(|s| s as f32 / 32768.0)).collect::<Result<_, _>>().map_err(bad)?;
        Ok(Take { rate: spec.sample_rate, samples })
    }

    /// Written beside and then moved into place, so a file there is whole.
    pub fn write(&self, path: &Path) -> Result<(), String> {
        let tmp = path.with_extension("part");
        let spec = hound::WavSpec { channels: 1, sample_rate: self.rate, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
        let done = (|| -> Result<(), hound::Error> {
            let mut w = hound::WavWriter::create(&tmp, spec)?;
            for s in &self.samples {
                w.write_sample((s.clamp(-1.0, 1.0) * 32767.0) as i16)?;
            }
            w.finalize()
        })()
        .map_err(|e| e.to_string())
        .and_then(|()| std::fs::rename(&tmp, path).map_err(|e| e.to_string()));
        if done.is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
        done.map_err(|e| format!("can't save {}: {e}", path.display()))
    }
}

fn rms(s: &[f32]) -> f32 {
    (s.iter().map(|v| v * v).sum::<f32>() / s.len().max(1) as f32).sqrt()
}

fn high_pass(s: &mut [f32], rate: u32, hz: f32) {
    let k = (-TAU * hz / rate as f32).exp();
    for _ in 0..2 {
        let (mut last, mut out) = (0.0, 0.0);
        for v in s.iter_mut() {
            out = k * (out + *v - last);
            last = *v;
            *v = out;
        }
    }
}

/// Bring what is said (not the gaps) to the same loudness, peaks rounded off.
fn even(s: &mut [f32], rate: u32) {
    let levels: Vec<f32> = s.chunks(rate as usize / 50).map(rms).collect();
    let top = levels.iter().cloned().fold(0.0, f32::max);
    let said: Vec<f32> = levels.into_iter().filter(|l| *l > top * 0.15).collect();
    let g = LOUD / rms(&said).max(1e-5);
    for v in s.iter_mut() {
        let x = *v * g;
        *v = if x.abs() < 0.6 { x } else { x.signum() * (0.6 + 0.35 * ((x.abs() - 0.6) / 0.35).tanh()) };
    }
}

/// The same numbers every time, so a line made again is the same.
struct Dice(u32);

impl Dice {
    /// -1 to 1.
    fn roll(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0
    }
}

// ------------------------------------------------------------ following it

/// Steps the pitch is looked at in, a second.
const LOOKS: usize = 100;

/// The length of a period, in samples, at each look; none where there is no
/// voice (breath, "s", silence).
fn periods(t: &Take) -> Vec<Option<f32>> {
    // enough to find a pitch by, and quicker
    let by = (t.rate / 11_000).max(1) as usize;
    let s: Vec<f32> = t.samples.chunks(by).map(|c| c.iter().sum::<f32>() / c.len() as f32).collect();
    let rate = t.rate as f32 / by as f32;
    let (least, most) = ((rate / 480.0) as usize, (rate / 62.0) as usize);
    let width = (rate * 0.026) as usize;
    let top = s.chunks(width).map(rms).fold(0.0, f32::max);
    let looks = t.samples.len() * LOOKS / t.rate as usize + 1;
    let mut out: Vec<Option<f32>> = Vec::with_capacity(looks);
    let mut alike = vec![0.0f32; most + 2];
    for i in 0..looks {
        let mid = (i as f32 / LOOKS as f32 * rate) as usize;
        let from = mid.saturating_sub((width + most) / 2);
        if from + width + most + 2 > s.len() || rms(&s[from..from + width]) < top * 0.05 {
            out.push(None);
            continue;
        }
        let a = &s[from..from + width];
        let ea: f32 = a.iter().map(|v| v * v).sum();
        for (lag, r) in alike.iter_mut().enumerate().skip(least - 1) {
            let b = &s[from + lag..from + lag + width];
            let (mut ab, mut eb) = (0.0, 0.0);
            for (x, y) in a.iter().zip(b) {
                ab += x * y;
                eb += y * y;
            }
            *r = ab / (ea * eb).sqrt().max(1e-9);
        }
        let best = alike[least..=most].iter().cloned().fold(0.0, f32::max);
        // the first that is nearly as good: later ones are two periods, three…
        let found = (least..=most).find(|&l| alike[l] > best * 0.88 && alike[l] >= alike[l - 1] && alike[l] >= alike[l + 1]);
        out.push(found.filter(|_| best > 0.55).map(|l| {
            let (p, q, r) = (alike[l - 1], alike[l], alike[l + 1]);
            let bend = p - 2.0 * q + r;
            let off = if bend < -1e-6 { 0.5 * (p - r) / bend } else { 0.0 };
            (l as f32 + off) * by as f32
        }));
    }
    // one look on its own is a mistake
    (0..out.len())
        .map(|i| {
            let near = &out[i.saturating_sub(2)..(i + 3).min(out.len())];
            let mut v: Vec<f32> = near.iter().flatten().copied().collect();
            v.sort_by(f32::total_cmp);
            (out[i].is_some() && v.len() >= 2 || v.len() >= 4).then(|| v[v.len() / 2])
        })
        .collect()
}

/// A place to cut a grain from: where, how long its period is, and whether
/// it has a voice.
#[derive(Clone, Copy)]
struct Mark {
    at: usize,
    period: f32,
    voiced: bool,
}

fn marks(t: &Take, periods: &[Option<f32>]) -> Vec<Mark> {
    let s = &t.samples;
    let breath = t.rate as f32 * 0.006;
    let look = |at: usize| periods.get(at * LOOKS / t.rate as usize).copied().flatten();
    let mut out: Vec<Mark> = Vec::new();
    let mut at = 0usize;
    while at < s.len() {
        let Some(p) = look(at) else {
            out.push(Mark { at, period: breath, voiced: false });
            at += breath as usize;
            continue;
        };
        let was = out.last().copied().filter(|m| m.voiced);
        let here = match was {
            // the first of a voiced stretch: on its strongest beat
            None => (at..(at + p as usize).min(s.len())).max_by(|a, b| s[*a].abs().total_cmp(&s[*b].abs())).unwrap_or(at),
            // then where it looks most like the last
            Some(m) => {
                let (half, slack) = ((p * 0.6) as usize, (p * 0.12) as usize);
                let lo = at.saturating_sub(slack).max(half).max(m.at + 1);
                let mut best = (f32::MIN, at);
                if m.at >= half {
                    for c in lo..=at + slack {
                        if c + half >= s.len() {
                            break;
                        }
                        let like: f32 = (0..half * 2).step_by(3).map(|k| s[m.at - half + k] * s[c - half + k]).sum();
                        if like > best.0 {
                            best = (like, c);
                        }
                    }
                }
                best.1
            }
        };
        out.push(Mark { at: here, period: p, voiced: true });
        at = here + p as usize;
    }
    out
}

/// Lay the grains out again. `shift` is how much higher (2 is an octave),
/// `reach` how much higher the mouth's own shapes are (below 1: bigger).
fn speak(t: &Take, marks: &[Mark], v: &Voice, shift: f32, reach: f32, dice: &mut Dice) -> Vec<f32> {
    let s = &t.samples;
    let mut out = vec![0.0f32; s.len()];
    let part = |x: i8| x as f32 / 100.0;
    let (growl, tremble, flat) = (part(v.growl), part(v.tremble), part(v.flat));
    let mut voiced: Vec<f32> = marks.iter().filter(|m| m.voiced).map(|m| m.period).collect();
    voiced.sort_by(f32::total_cmp);
    let usual = voiced.get(voiced.len() / 2).copied().unwrap_or(1.0);
    let (mut to, mut i, mut n) = (0.0f32, 0usize, 0u32);
    let mut wander = 0.0f32;
    while (to as usize) < s.len() && !marks.is_empty() {
        while i + 1 < marks.len() && marks[i + 1].at.abs_diff(to as usize) <= marks[i].at.abs_diff(to as usize) {
            i += 1;
        }
        let m = marks[i];
        let secs = to / t.rate as f32;
        wander = wander * 0.9 + dice.roll() * 0.1;
        let shake = tremble * ((TAU * 5.6 * secs).sin() * 0.7 + wander * 1.5);
        let (gap, reach, mut loud) = if m.voiced {
            let period = m.period.powf(1.0 - flat) * usual.powf(flat);
            let bend = (shake * 1.3 / 12.0).exp2();
            let rough = 1.0 + growl * 0.07 * dice.roll();
            let throb = if n % 2 == 1 { 1.0 - growl * 0.55 } else { 1.0 };
            (period / (shift * bend) * rough, reach, throb)
        } else {
            // "s" and "t" need to stay what they are
            (m.period, reach.sqrt(), 1.0)
        };
        loud *= 1.0 - tremble * 0.25 * (1.0 + (TAU * 5.6 * secs + 1.0).sin());
        let half = m.period / reach;
        loud *= (gap / half).sqrt();
        let h = half as isize;
        for k in -h..=h {
            let o = to as isize + k;
            let from = m.at as f32 + k as f32 * reach;
            if o < 0 || o as usize >= out.len() || from < 0.0 || from as usize + 1 >= s.len() {
                continue;
            }
            let (j, f) = (from as usize, from.fract());
            let w = 0.5 + 0.5 * (PI * k as f32 / half).cos();
            out[o as usize] += (s[j] * (1.0 - f) + s[j + 1] * f) * w * loud;
        }
        to += gap.max(8.0);
        n += 1;
    }
    out
}

// ------------------------------------------------------------- the effects

/// Breath through the shapes the mouth made (linear prediction).
fn whispered(s: &[f32], rate: u32, dice: &mut Dice) -> Vec<f32> {
    let order = (rate as usize / 1000 + 2).min(50);
    let width = rate as usize * 24 / 1000;
    let hop = width / 2;
    let mut out = vec![0.0f32; s.len() + width];
    let hann: Vec<f32> = (0..width).map(|i| 0.5 - 0.5 * (TAU * i as f32 / width as f32).cos()).collect();
    let mut at = 0;
    while at < s.len() {
        let get = |i: usize| s.get(at + i).copied().unwrap_or(0.0);
        let level = rms(&s[at..(at + width).min(s.len())]);
        let x: Vec<f32> = (0..width).map(|i| (get(i) - 0.95 * if at + i > 0 { s.get(at + i - 1).copied().unwrap_or(0.0) } else { 0.0 }) * hann[i]).collect();
        let r: Vec<f64> = (0..=order).map(|l| x[l..].iter().zip(&x).map(|(a, b)| *a as f64 * *b as f64).sum()).collect();
        if r[0] > 1e-9 {
            let a = predictor(&r);
            // it takes a moment for the shapes to sound
            let warm = width / 2;
            let mut y = vec![0.0f64; warm + width];
            for i in 0..y.len() {
                let mut v = dice.roll() as f64;
                for (k, c) in a.iter().enumerate().take(i) {
                    v -= c * y[i - 1 - k];
                }
                y[i] = v;
            }
            let y: Vec<f32> = y[warm..].iter().map(|v| *v as f32).collect();
            let g = level / rms(&y).max(1e-9);
            for i in 0..width {
                out[at + i] += y[i] * hann[i] * g;
            }
        }
        at += hop;
    }
    out.truncate(s.len());
    out
}

/// Levinson and Durbin's way from how alike a sound is to itself to the
/// filter that makes it.
fn predictor(r: &[f64]) -> Vec<f64> {
    let order = r.len() - 1;
    let mut a = vec![0.0f64; order];
    let mut err = r[0] * 1.0005;
    for i in 0..order {
        let mut k = r[i + 1];
        for j in 0..i {
            k += a[j] * r[i - j];
        }
        k = -k / err;
        let was = a.clone();
        a[i] = k;
        for j in 0..i {
            a[j] = was[j] + k * was[i - 1 - j];
        }
        err *= 1.0 - k * k;
        if err <= 0.0 {
            break;
        }
    }
    a
}

/// What went in `n` samples ago, `back` of it going round again.
struct Loop {
    held: Vec<f32>,
    at: usize,
    back: f32,
    dull: f32,
}

impl Loop {
    fn new(secs: f32, rate: u32, back: f32) -> Self {
        Self { held: vec![0.0; ((secs * rate as f32) as usize).max(1)], at: 0, back, dull: 0.0 }
    }
    fn next(&mut self, x: f32, soft: f32) -> f32 {
        let y = self.held[self.at];
        self.dull = y * (1.0 - soft) + self.dull * soft;
        self.held[self.at] = x + self.dull * self.back;
        self.at = (self.at + 1) % self.held.len();
        y
    }
}

fn metal(s: &mut [f32], rate: u32, much: f32) {
    let mut rings = [Loop::new(0.0043, rate, 0.72), Loop::new(0.0061, rate, 0.68), Loop::new(0.0097, rate, 0.6)];
    for (i, v) in s.iter_mut().enumerate() {
        let buzz = (TAU * 70.0 * i as f32 / rate as f32).sin();
        let ring: f32 = rings.iter_mut().map(|l| l.next(*v, 0.15)).sum();
        *v = *v * (1.0 - 0.5 * much) + (ring * 0.3 + *v * buzz * 0.5) * much;
    }
}

fn hall(s: &mut Vec<f32>, rate: u32, much: f32) {
    s.extend(std::iter::repeat_n(0.0, (rate as f32 * (0.4 + 2.2 * much)) as usize));
    let back = 0.70 + 0.19 * much;
    let mut walls = [0.0437, 0.0411, 0.0371, 0.0297].map(|d| Loop::new(d * (1.0 + 0.6 * much), rate, back));
    let mut spread = [Loop::new(0.0051, rate, 0.0), Loop::new(0.0017, rate, 0.0)];
    let n = s.len();
    let end = rate as usize / 5;
    for (i, v) in s.iter_mut().enumerate() {
        let mut wet: f32 = walls.iter_mut().map(|l| l.next(*v, 0.3)).sum::<f32>() * 0.25;
        for a in &mut spread {
            // passes every pitch alike, only smeared
            let held = a.held[a.at];
            let put = wet + held * 0.6;
            a.held[a.at] = put;
            a.at = (a.at + 1) % a.held.len();
            wet = held - put * 0.6;
        }
        *v = (*v + wet * much * 0.9) * ((n - i) as f32 / end as f32).min(1.0);
    }
}

/// The middle pitch of what is said, in Hz; none when there is hardly any
/// voice in it (a whisper). The start of a long take is enough.
pub fn middle_pitch(t: &Take) -> Option<f32> {
    let n = t.samples.len().min(t.rate as usize * 12);
    let start = Take { rate: t.rate, samples: t.samples[..n].to_vec() };
    let mut p: Vec<f32> = periods(&start).into_iter().flatten().collect();
    p.sort_by(f32::total_cmp);
    (p.len() >= LOOKS / 5).then(|| t.rate as f32 / p[p.len() / 2])
}

/// `t` said in the voice `v`.
pub fn change(t: &Take, v: &Voice) -> Take {
    let mut v = v.within();
    if v.like != Like::Recorded && v.lift.is_none() {
        v.lift = Some(v.like.lift_for(middle_pitch(t)));
    }
    let v = v.worked_out();
    if v == Voice::default() {
        return t.clone();
    }
    let part = |x: i8| x as f32 / 100.0;
    let mut dice = Dice(0x2f6e_2b1);
    let moved = Voice { whisper: 0, metal: 0, echo: 0, ..v } != Voice::default();
    let mut s = t.samples.clone();
    if moved {
        let marks = marks(t, &periods(t));
        let (shift, reach) = ((v.pitch as f32 / 12.0).exp2(), (-v.size as f32 / 100.0).exp2());
        s = speak(t, &marks, &v, shift, reach, &mut dice);
        if v.double > 0 {
            let under = speak(t, &marks, &Voice { flat: v.flat.max(30), ..v }, shift * 0.5, reach * 0.84, &mut dice);
            let late = t.rate as usize * 14 / 1000;
            for i in late..s.len() {
                s[i] += under[i - late] * part(v.double);
            }
        }
    }
    if v.growl > 0 {
        let g = part(v.growl);
        even(&mut s, t.rate);
        for x in s.iter_mut() {
            *x = *x * (1.0 - g * 0.6) + (*x * (1.0 + 7.0 * g)).tanh() * g * 0.3;
        }
    }
    if v.whisper > 0 {
        let w = part(v.whisper);
        let breath = whispered(&s, t.rate, &mut dice);
        for (x, y) in s.iter_mut().zip(breath) {
            *x = *x * (1.0 - w) + y * w * 1.2;
        }
    }
    if v.metal > 0 {
        metal(&mut s, t.rate, part(v.metal));
    }
    high_pass(&mut s, t.rate, 40.0);
    even(&mut s, t.rate);
    if v.echo > 0 {
        hall(&mut s, t.rate, part(v.echo));
        for x in s.iter_mut() {
            *x = x.clamp(-0.98, 0.98);
        }
    }
    Take { rate: t.rate, samples: s }
}


#[cfg(test)]
pub mod tests {
    use super::*;
    use dnd_core::voices::READY;

    /// Something like a voice: a buzz at `hz` through a mouth's two shapes,
    /// then an "s", said `times` over.
    pub fn vowel(hz: f32, shapes: [f32; 2], times: usize) -> Take {
        let rate = 48_000u32;
        let mut dice = Dice(77);
        let mut s = vec![0.0f32; rate as usize / 4];
        for _ in 0..times {
            let mut st = [[0.0f32; 2]; 2];
            let mut phase = 0.0f32;
            for i in 0..rate as usize * 6 / 10 {
                phase += hz * (1.0 + 0.04 * (i as f32 / 9000.0).sin()) / rate as f32;
                let mut x = 0.0;
                if phase >= 1.0 {
                    phase -= 1.0;
                    x = 1.0;
                }
                let mut y = 0.0;
                for (f, h) in shapes.iter().zip(st.iter_mut()) {
                    let r = (-PI * 90.0 / rate as f32).exp();
                    let v = x + 2.0 * r * (TAU * f / rate as f32).cos() * h[0] - r * r * h[1];
                    *h = [v, h[0]];
                    y += v * (TAU * f / rate as f32).sin();
                }
                s.push(y * 0.4);
            }
            let mut last = 0.0;
            for _ in 0..rate as usize * 15 / 100 {
                let n = dice.roll();
                s.push((n - last) * 0.05);
                last = n;
            }
            s.extend(vec![0.0; rate as usize / 10]);
        }
        Take::heard(rate, s).unwrap()
    }

    /// The middle pitch, in Hz.
    fn pitch(t: &Take) -> f32 {
        let mut p: Vec<f32> = periods(t).into_iter().flatten().collect();
        assert!(!p.is_empty(), "no voice in it");
        p.sort_by(f32::total_cmp);
        t.rate as f32 / p[p.len() / 2]
    }

    /// How much of it there is around a frequency.
    fn at(t: &Take, hz: f32) -> f32 {
        let mut sum = 0.0;
        for c in t.samples.chunks(2400) {
            for d in -8..=8 {
                let f = hz + d as f32 * 12.0;
                let (mut a, mut b) = (0.0f32, 0.0f32);
                for (i, v) in c.iter().enumerate() {
                    let p = TAU * f * i as f32 / t.rate as f32;
                    a += v * p.cos();
                    b += v * p.sin();
                }
                sum += a * a + b * b;
            }
        }
        sum
    }

    #[test]
    fn higher_and_lower_at_the_same_pace() {
        for hz in [95.0, 190.0] {
            let t = vowel(hz, [600.0, 1500.0], 2);
            assert!((pitch(&t) / hz - 1.0).abs() < 0.05, "{} for {hz}", pitch(&t));
            for by in [-7i8, -3, 5, 10] {
                let c = change(&t, &Voice { pitch: by, ..Default::default() });
                let want = hz * (by as f32 / 12.0).exp2();
                assert!((pitch(&c) / want - 1.0).abs() < 0.06, "{hz} by {by}: {} not {want}", pitch(&c));
                assert_eq!(c.samples.len(), t.samples.len());
            }
        }
    }

    #[test]
    fn male_and_female_go_to_where_such_voices_are() {
        // a low voice, a middling one and a high one
        for (hz, shapes) in [(100.0, [600.0, 1500.0]), (150.0, [650.0, 1600.0]), (215.0, [700.0, 1750.0])] {
            let t = vowel(hz, shapes, 2);
            let (m, f) = ([Like::Male, Like::Female]).map(|like| pitch(&change(&t, &Voice { like, ..Default::default() }))).into();
            assert!((80.0..130.0).contains(&m) && (185.0..235.0).contains(&f), "{hz}: {m} and {f}");
        }
        // the mouth goes along
        let t = vowel(110.0, [700.0, 1600.0], 2);
        let f = change(&t, &Voice { like: Like::Female, ..Default::default() });
        let up = (11.0f32 * 2.5 / 100.0).exp2();
        assert!(at(&f, 1600.0 * up) > at(&f, 1600.0) * 1.3);
        // what was measured is kept to, however the next line is said
        let kept = Voice { like: Like::Female, lift: Some(5), ..Default::default() };
        let high = pitch(&change(&vowel(140.0, [700.0, 1600.0], 2), &kept));
        assert!((high / (140.0 * (5.0f32 / 12.0).exp2()) - 1.0).abs() < 0.06, "{high}");
        assert!(middle_pitch(&change(&t, &Voice { whisper: 100, ..Default::default() })).is_none_or(|p| p.is_finite()));
    }

    #[test]
    fn size_moves_the_mouth_not_the_pitch() {
        let t = vowel(120.0, [700.0, 1600.0], 2);
        let big = change(&t, &Voice { size: 50, ..Default::default() });
        assert!((pitch(&big) / 120.0 - 1.0).abs() < 0.05, "{}", pitch(&big));
        let f = (-0.5f32).exp2();
        assert!(at(&t, 1600.0) > at(&t, 1600.0 * f) * 2.0);
        assert!(at(&big, 1600.0 * f) > at(&big, 1600.0) * 2.0, "the second shape came down");
    }

    #[test]
    fn a_whisper_has_no_note_but_the_same_mouth() {
        let t = vowel(120.0, [700.0, 1600.0], 2);
        let w = change(&t, &Voice { whisper: 100, ..Default::default() });
        let share = |t: &Take| periods(t).iter().filter(|p| p.is_some()).count() as f32 / periods(t).len() as f32;
        assert!(share(&t) > 0.6 && share(&w) < share(&t) / 3.0, "{} then {}", share(&t), share(&w));
        assert!(at(&w, 1600.0) > at(&w, 2600.0) * 1.5);
    }

    #[test]
    fn one_note_is_one_note() {
        let t = vowel(120.0, [700.0, 1600.0], 3);
        let sway = |t: &Take| { let p: Vec<f32> = periods(t).into_iter().flatten().collect(); let m = p.iter().sum::<f32>() / p.len() as f32; (p.iter().map(|v| (v / m - 1.0).powi(2)).sum::<f32>() / p.len() as f32).sqrt() };
        let c = change(&t, &Voice { flat: 100, ..Default::default() });
        assert!(sway(&c) < sway(&t) * 0.6, "{} then {}", sway(&t), sway(&c));
    }

    #[test]
    fn every_ready_voice_is_as_loud_never_breaks_and_is_the_same_again() {
        let t = vowel(130.0, [650.0, 1300.0], 1);
        let quiet = Take::heard(t.rate, t.samples.iter().map(|v| v * 0.1).collect()).unwrap();
        for (name, v) in READY {
            let c = change(&t, &v);
            assert!(c.samples.iter().all(|x| x.is_finite() && x.abs() <= 1.0), "{name}");
            let l = rms(&c.samples[..t.samples.len()]);
            assert!((0.05..0.25).contains(&l), "{name} is {l}");
            assert_eq!(c, change(&t, &v), "{name}");
            let q = rms(&change(&quiet, &v).samples[..quiet.samples.len()]);
            assert!((q / l - 1.0).abs() < 0.2, "{name} said quietly: {q} not {l}");
            assert!(c.samples.len() >= t.samples.len() && c.samples.last().unwrap().abs() < 0.02, "{name} ends");
        }
        // the furthest every slider goes, and hardly anything said
        let far = |s: i8| Voice { like: if s > 0 { Like::Female } else { Like::Male }, lift: Some(12 * s), pitch: 12 * s, size: 60 * s, growl: 100, whisper: 50, tremble: 100, flat: 100, double: 100, metal: 100, echo: 100 };
        for x in [&t, &Take { rate: 44_100, samples: vec![0.01; 300] }, &Take { rate: 16_000, samples: vec![] }] {
            for s in [-1, 1] {
                assert!(change(x, &far(s)).samples.iter().all(|v| v.is_finite()));
            }
        }
    }

    #[test]
    fn silence_is_cut_and_nothing_said_is_nothing() {
        let said = vowel(120.0, [700.0, 1600.0], 1);
        let mut s = vec![0.0; 96_000];
        s.extend(&said.samples);
        s.extend(vec![0.0; 96_000]);
        let t = Take::heard(48_000, s).unwrap();
        assert!((t.seconds() - said.seconds()).abs() < 0.4, "{} of {}", t.seconds(), said.seconds());
        assert!(Take::heard(48_000, vec![0.0; 9600]).is_none());
        assert!(Take::heard(48_000, vec![]).is_none());

        let dir = std::env::temp_dir().join(format!("dnd-voice-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("a.wav");
        t.write(&p).unwrap();
        let back = Take::read(&p).unwrap();
        assert!(back.rate == t.rate && back.samples.iter().zip(&t.samples).all(|(a, b)| (a - b).abs() < 1e-3));
        assert!(crate::decode::open(&p, false).is_ok(), "it plays as any sound");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

#[cfg(test)]
mod by_hand {
    /// `cargo test --release -p dnd-dm -- --ignored how_long --nocapture`
    #[test]
    #[ignore]
    fn how_long_a_line_takes() {
        let t = super::tests::vowel(120.0, [700.0, 1600.0], 24);
        for (name, v) in dnd_core::voices::READY {
            let at = std::time::Instant::now();
            super::change(&t, &v);
            println!("{name}: {:.0} s of talk in {:.2} s", t.seconds(), at.elapsed().as_secs_f32());
        }
    }
}
