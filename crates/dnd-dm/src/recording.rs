//! A session's sound, kept to be turned into text: in the campaign's own
//! folder under the app's `recordings/`, `session_<n>/` holds it in pieces of
//! a minute (`0001.wav`, …:
//! 16 000 samples a second, one channel, 16 bits), from the microphone or
//! from a file brought in. A crash loses at most the minute being recorded.
//! What it says is written to `session_<n>.txt` beside it, a line for
//! every half minute or so, `[h:mm:ss] what was said`; how far that has got
//! is kept in the recording's `state.toml`, so it goes on where it stopped.
//! Neither ever leaves the DM's computer.

use crate::speech::{self, Resampler, RATE};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;

/// Samples in a piece: a minute.
pub const PIECE: usize = RATE * 60;

pub fn recording_dir(save: &Path, session: u32) -> PathBuf {
    save.join(format!("session_{session}"))
}

pub fn transcript_path(save: &Path, session: u32) -> PathBuf {
    save.join(format!("session_{session}.txt"))
}

/// A session is deleted: its recording and transcript go too.
pub fn forget(save: &Path, session: u32) -> Result<(), String> {
    let (dir, text) = (recording_dir(save, session), transcript_path(save, session));
    let gone = |r: std::io::Result<()>| r.or_else(|e| if e.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(e) }).map_err(|e| format!("can't delete the session's recording: {e}"));
    gone(std::fs::remove_dir_all(dir)).and(gone(std::fs::remove_file(text)))
}

/// The pieces of a recording, in order, and how long each is (samples).
#[derive(Debug, Clone, Default)]
pub struct Pieces {
    files: Vec<(PathBuf, usize)>,
}

impl Pieces {
    pub fn open(dir: &Path) -> Self {
        let mut files: Vec<(PathBuf, usize)> = std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "wav") && p.file_stem().is_some_and(|s| s.to_string_lossy().chars().all(|c| c.is_ascii_digit())))
            .filter_map(|p| Some((p.clone(), hound::WavReader::open(&p).ok()?.duration() as usize)))
            .collect();
        files.sort();
        Self { files }
    }
    /// How long it all is.
    pub fn samples(&self) -> usize {
        self.files.iter().map(|f| f.1).sum()
    }
    /// Bytes on the disk.
    pub fn size(&self) -> u64 {
        self.files.iter().filter_map(|f| std::fs::metadata(&f.0).ok()).map(|m| m.len()).sum()
    }
    /// The samples from `a` to `b`, across pieces.
    pub fn read(&self, a: usize, b: usize) -> Vec<f32> {
        let mut out = Vec::with_capacity(b.saturating_sub(a));
        let mut start = 0;
        for (path, len) in &self.files {
            let end = start + len;
            if end > a && start < b {
                if let Ok(mut r) = hound::WavReader::open(path) {
                    let from = a.saturating_sub(start);
                    let _ = r.seek(from as u32);
                    let want = b.min(end) - (start + from);
                    out.extend(r.samples::<i16>().take(want).map(|s| f32::from(s.unwrap_or(0)) / 32768.0));
                }
            }
            start = end;
            if start >= b {
                break;
            }
        }
        out
    }
}

/// Save a piece after the last one there, whole or not at all.
pub fn write_piece(dir: &Path, samples: &[f32]) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("can't make {}: {e}", dir.display()))?;
    let last = std::fs::read_dir(dir).into_iter().flatten().flatten().filter_map(|e| e.path().file_stem()?.to_str()?.parse::<u32>().ok()).max().unwrap_or(0);
    let to = dir.join(format!("{:04}.wav", last + 1));
    let tmp = dir.join("piece.tmp");
    let spec = hound::WavSpec { channels: 1, sample_rate: RATE as u32, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let written = (|| -> Result<(), hound::Error> {
        let mut w = hound::WavWriter::create(&tmp, spec)?;
        for s in samples {
            w.write_sample((s.clamp(-1.0, 1.0) * 32767.0) as i16)?;
        }
        w.finalize()
    })()
    .map_err(|e| e.to_string())
    .and_then(|_| std::fs::rename(&tmp, &to).map_err(|e| e.to_string()));
    if written.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    written.map_err(|e| format!("can't save the recording: {e}"))
}

/// Sound on its way into pieces: any number of channels at any rate in.
pub struct Writer {
    dir: PathBuf,
    channels: usize,
    resampler: Resampler,
    buf: Vec<f32>,
    mono: Vec<f32>,
    /// Samples written so far (at 16 000 a second), kept or not yet.
    pub taken: usize,
}

impl Writer {
    pub fn new(dir: &Path, channels: u16, rate: u32) -> Self {
        Self { dir: dir.to_path_buf(), channels: usize::from(channels.max(1)), resampler: Resampler::new(rate, RATE as u32), buf: Vec::new(), mono: Vec::new(), taken: 0 }
    }
    /// Take in samples, channels side by side; a piece is saved every minute.
    pub fn push(&mut self, interleaved: &[f32]) -> Result<(), String> {
        self.mono.clear();
        self.mono.extend(interleaved.chunks(self.channels).map(|c| c.iter().sum::<f32>() / c.len() as f32));
        let before = self.buf.len();
        self.resampler.push(&self.mono, &mut self.buf);
        self.taken += self.buf.len() - before;
        if self.buf.len() >= PIECE {
            let rest = self.buf.split_off(PIECE);
            write_piece(&self.dir, &self.buf)?;
            self.buf = rest;
        }
        Ok(())
    }
    /// Save what is left.
    pub fn finish(&mut self) -> Result<(), String> {
        if self.buf.is_empty() {
            return Ok(());
        }
        let all = std::mem::take(&mut self.buf);
        write_piece(&self.dir, &all)
    }
}

/// How far the text has got.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct State {
    /// Samples turned into text.
    pub done: usize,
    /// The last thing said, to carry on from.
    #[serde(default)]
    pub before: String,
}

impl State {
    pub fn load(dir: &Path) -> Self {
        std::fs::read_to_string(dir.join("state.toml")).ok().and_then(|t| toml::from_str(&t).ok()).unwrap_or_default()
    }
    pub fn save(&self, dir: &Path) -> Result<(), String> {
        let tmp = dir.join("state.tmp");
        std::fs::write(&tmp, toml::to_string(self).unwrap_or_default()).and_then(|_| std::fs::rename(&tmp, dir.join("state.toml"))).map_err(|e| format!("can't save how far the text has got: {e}"))
    }
}

/// How much of a recording is still to be turned into text (samples).
pub fn left(save: &Path, session: u32) -> usize {
    let dir = recording_dir(save, session);
    Pieces::open(&dir).samples().saturating_sub(State::load(&dir).done)
}

/// A recording being turned into text, on a thread of its own.
pub struct Job {
    pub session: u32,
    pub save: PathBuf,
    /// Samples done, and of how many.
    pub done: Arc<AtomicUsize>,
    pub total: Arc<AtomicUsize>,
    pub stop: Arc<AtomicBool>,
    pub finished: Arc<AtomicBool>,
    pub error: Arc<std::sync::Mutex<String>>,
}

impl Job {
    /// Start turning a session's recording into text with the model in
    /// `model`, the names to spell right in `names`.
    pub fn start(save: &Path, session: u32, model: &Path, names: Vec<String>, wake: impl Fn() + Send + 'static) -> Self {
        let job = Self {
            session,
            save: save.to_path_buf(),
            done: Arc::default(),
            total: Arc::default(),
            stop: Arc::default(),
            finished: Arc::default(),
            error: Arc::default(),
        };
        let (done, total, stop, finished, error) = (job.done.clone(), job.total.clone(), job.stop.clone(), job.finished.clone(), job.error.clone());
        let (save, model) = (save.to_path_buf(), model.to_path_buf());
        std::thread::spawn(move || {
            if let Err(e) = transcribe(&save, session, &model, &names, &done, &total, &stop, &wake) {
                *error.lock().unwrap() = e;
            }
            finished.store(true, Ordering::Relaxed);
            wake();
        });
        job
    }
}

/// The lines of a transcript added to its file.
fn append(path: &Path, line: &str) -> Result<(), String> {
    use std::io::Write;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(path).map_err(|e| format!("can't write the transcript: {e}"))?;
    writeln!(f, "{line}").map_err(|e| format!("can't write the transcript: {e}"))
}

#[allow(clippy::too_many_arguments)]
fn transcribe(save: &Path, session: u32, model: &Path, names: &[String], done: &AtomicUsize, total: &AtomicUsize, stop: &AtomicBool, wake: &dyn Fn()) -> Result<(), String> {
    let dir = recording_dir(save, session);
    let mut state = State::load(&dir);
    let pieces = Pieces::open(&dir);
    total.store(pieces.samples(), Ordering::Relaxed);
    done.store(state.done, Ordering::Relaxed);
    if state.done >= pieces.samples() {
        return Ok(());
    }
    let mut engine = speech::Engine::load(model)?;
    let out = transcript_path(save, session);
    while let Some(end) = speech::cut(|a, b| pieces.read(a, b), state.done, pieces.samples(), false) {
        if stop.load(Ordering::Relaxed) {
            break;
        }
        let pcm = pieces.read(state.done, end);
        // the names first, then the last few words said
        let before: Vec<&str> = state.before.split_whitespace().collect();
        let tail = before[before.len().saturating_sub(40)..].join(" ");
        let names = &names[..names.len().min(30)];
        let text = engine.text(&pcm, &speech::prompt(names, &tail))?;
        // stopped meanwhile (its session may be deleted): this piece is done again
        if stop.load(Ordering::Relaxed) {
            break;
        }
        if let Some(text) = text {
            append(&out, &format!("[{}] {text}", speech::clock(state.done)))?;
            state.before = text;
        }
        state.done = end;
        state.save(&dir)?;
        done.store(end, Ordering::Relaxed);
        wake();
    }
    Ok(())
}

/// A sound file being brought into a session's recording.
pub struct Import {
    pub session: u32,
    pub name: String,
    /// Seconds read, and of about how many (0: not known).
    pub done: Arc<AtomicUsize>,
    pub total: usize,
    pub finished: Arc<AtomicBool>,
    pub error: Arc<std::sync::Mutex<String>>,
}

impl Import {
    pub fn start(file: &Path, save: &Path, session: u32, wake: impl Fn() + Send + 'static) -> Result<Self, String> {
        let (source, length) = crate::decode::open(file, false)?;
        let job = Self {
            session,
            name: file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            done: Arc::default(),
            total: length.map(|d| d.as_secs() as usize).unwrap_or(0),
            finished: Arc::default(),
            error: Arc::default(),
        };
        let (done, finished, error) = (job.done.clone(), job.finished.clone(), job.error.clone());
        let dir = recording_dir(save, session);
        std::thread::spawn(move || {
            use rodio::Source;
            let mut w = Writer::new(&dir, source.channels().get(), source.sample_rate().get());
            let mut block = Vec::with_capacity(1 << 16);
            let mut result = Ok(());
            let mut source = source;
            loop {
                block.clear();
                block.extend(source.by_ref().take(1 << 16));
                if block.is_empty() {
                    break;
                }
                result = w.push(&block);
                if result.is_err() {
                    break;
                }
                done.store(w.taken / RATE, Ordering::Relaxed);
            }
            if let Err(e) = result.and_then(|_| w.finish()) {
                *error.lock().unwrap() = e;
            }
            finished.store(true, Ordering::Relaxed);
            wake();
        });
        Ok(job)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("dnd_rec_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn pieces_are_saved_each_minute_and_read_across() {
        let d = dir("pieces");
        // two and a half minutes of stereo at 48 000, a sample's number as its sound
        let mut w = Writer::new(&d, 2, 48_000);
        let total = 48_000 * 150;
        for block in (0..total).collect::<Vec<usize>>().chunks(4800) {
            let stereo: Vec<f32> = block.iter().flat_map(|i| [(*i % 1000) as f32 / 2000.0, (*i % 1000) as f32 / 2000.0]).collect();
            w.push(&stereo).unwrap();
        }
        let p = Pieces::open(&d);
        assert_eq!(p.files.len(), 2, "a piece for each whole minute so far");
        assert_eq!(p.samples(), PIECE * 2);
        w.finish().unwrap();
        let p = Pieces::open(&d);
        assert_eq!(p.files.len(), 3);
        assert!((p.samples() as i64 - (RATE * 150) as i64).abs() <= 1, "{}", p.samples());
        // reading across where one piece ends and the next begins
        let across = p.read(PIECE - 10, PIECE + 10);
        assert_eq!(across.len(), 20);
        assert!(across.iter().all(|s| (0.0..0.5).contains(s)));
        assert_eq!(p.read(p.samples() - 5, p.samples() + 100).len(), 5);
        assert!(!d.join("piece.tmp").exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn how_far_it_got_is_kept() {
        let d = dir("state");
        std::fs::create_dir_all(&d).unwrap();
        assert_eq!(State::load(&d), State::default());
        let s = State { done: 12345, before: "the cellar \"door\"".into() };
        s.save(&d).unwrap();
        assert_eq!(State::load(&d), s);
        write_piece(&d, &vec![0.1; RATE * 2]).unwrap();
        assert_eq!(left(d.parent().unwrap(), 0), 0, "another folder");
        let save = dir("save");
        let rec = recording_dir(&save, 4);
        write_piece(&rec, &vec![0.1; RATE * 2]).unwrap();
        assert_eq!(left(&save, 4), RATE * 2);
        State { done: RATE, before: String::new() }.save(&rec).unwrap();
        assert_eq!(left(&save, 4), RATE);
        // a quiet recording is done with nothing written, and never loads a model
        State::default().save(&rec).unwrap();
        let (done, total, stop) = (AtomicUsize::new(0), AtomicUsize::new(0), AtomicBool::new(false));
        let quiet = recording_dir(&save, 5);
        write_piece(&quiet, &vec![0.0; RATE * 3]).unwrap();
        State { done: RATE * 3, before: String::new() }.save(&quiet).unwrap();
        transcribe(&save, 5, Path::new("no model here"), &[], &done, &total, &stop, &|| ()).unwrap();
        assert_eq!(total.load(Ordering::Relaxed), RATE * 3);
        assert!(!transcript_path(&save, 5).exists());
        // a deleted session leaves nothing, and the others alone
        std::fs::write(transcript_path(&save, 5), "[0:00:00] hello").unwrap();
        forget(&save, 5).unwrap();
        forget(&save, 5).unwrap();
        assert!(!quiet.exists() && !transcript_path(&save, 5).exists() && rec.exists());
        let _ = std::fs::remove_dir_all(&d);
        let _ = std::fs::remove_dir_all(&save);
    }

    #[test]
    fn a_sound_file_is_brought_in() {
        let save = dir("import");
        std::fs::create_dir_all(&save).unwrap();
        let file = save.join("talk.wav");
        let spec = hound::WavSpec { channels: 2, sample_rate: 44_100, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
        let mut w = hound::WavWriter::create(&file, spec).unwrap();
        for i in 0..44_100 * 75 {
            let s = ((i as f32 * 0.03).sin() * 8000.0) as i16;
            w.write_sample(s).unwrap();
            w.write_sample(s).unwrap();
        }
        w.finalize().unwrap();
        let job = Import::start(&file, &save, 2, || ()).unwrap();
        assert_eq!(job.total, 75);
        while !job.finished.load(Ordering::Relaxed) {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert_eq!(*job.error.lock().unwrap(), "");
        let p = Pieces::open(&recording_dir(&save, 2));
        assert_eq!(p.files.len(), 2);
        assert!((p.samples() as i64 - (RATE * 75) as i64).abs() <= 2, "{}", p.samples());
        assert!(Import::start(&save.join("missing.mp3"), &save, 2, || ()).is_err());
        let _ = std::fs::remove_dir_all(&save);
    }
}
