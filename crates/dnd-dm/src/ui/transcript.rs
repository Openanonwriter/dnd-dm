//! A session recorded and turned into text: the Record button in the top
//! bar, the Transcript on each session of the Campaign notes, bringing in a
//! recording made elsewhere, and getting the speech model. The work goes on
//! in the background, whatever screen is open (`tick`).

use crate::app::DmApp;
use crate::prefs::Prefs;
use crate::recording::{self, Import, Job, Pieces, Writer};
use crate::speech::{self, MODELS, RATE};
use crate::ui::theme;
use dnd_core::World;
use eframe::egui;
use rodio::cpal::{self, traits::{DeviceTrait, HostTrait, StreamTrait}, FromSample, Sample, SampleFormat, SizedSample};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};

/// How often (seconds) recordings are looked over for some to turn into text
/// (at once when one is stopped or brought in).
const EVERY: f64 = 20.0;

#[derive(Default)]
pub struct Transcripts {
    recorder: Option<Recorder>,
    import: Option<Import>,
    job: Option<Job>,
    download: Option<Download>,
    /// The session a recording dropped on the window goes to.
    waiting: Option<u32>,
    /// Turning into text is put off for now.
    pub hold: bool,
    /// Sessions whose text failed, not tried again until asked.
    failed: HashSet<(PathBuf, u32)>,
    looked: Option<f64>,
    error: String,
    /// The transcript on screen: whose it is, and its text.
    open: Option<(PathBuf, u32)>,
    text: String,
    search: String,
    selected: String,
    deleting: bool,
    /// What the open session's recording holds: samples, bytes, still to do.
    holds: (usize, u64, usize),
    microphones: Option<Vec<String>>,
}

/// The microphone, on its way into a session's recording.
struct Recorder {
    mic: Mic,
    writer: Writer,
    save: PathBuf,
    session: u32,
    paused: bool,
    /// How loud it is now, 0 to 1.
    level: f32,
}

fn input<T>(device: &cpal::Device, config: cpal::StreamConfig, tx: Sender<Result<Vec<f32>, String>>) -> Result<cpal::Stream, String>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let bad = tx.clone();
    device
        .build_input_stream(
            config,
            move |data: &[T], _: &_| {
                let _ = tx.send(Ok(data.iter().map(|s| f32::from_sample(*s)).collect()));
            },
            move |e| {
                let _ = bad.send(Err(e.to_string()));
            },
            None,
        )
        .map_err(|e| e.to_string())
}

pub fn microphones() -> Vec<String> {
    cpal::default_host().input_devices().map(|d| d.map(|d| d.to_string()).collect()).unwrap_or_default()
}

/// An open microphone: what it hears comes out of `rx`, channels side by
/// side, until this is dropped.
pub struct Mic {
    _stream: cpal::Stream,
    pub rx: Receiver<Result<Vec<f32>, String>>,
    pub channels: u16,
    pub rate: u32,
}

impl Mic {
    /// The one by that name, or the computer's usual one.
    pub fn open(microphone: &str) -> Result<Self, String> {
        let host = cpal::default_host();
        let named = (!microphone.is_empty()).then(|| host.input_devices().ok()?.find(|d| d.to_string() == microphone)).flatten();
        let device = named.or_else(|| host.default_input_device()).ok_or("no microphone found")?;
        let config = device.default_input_config().map_err(|e| format!("the microphone can't be used: {e}"))?;
        let (tx, rx) = channel();
        let stream = match config.sample_format() {
            SampleFormat::F32 => input::<f32>(&device, config.config(), tx),
            SampleFormat::I16 => input::<i16>(&device, config.config(), tx),
            SampleFormat::U16 => input::<u16>(&device, config.config(), tx),
            SampleFormat::I32 => input::<i32>(&device, config.config(), tx),
            f => Err(format!("the microphone gives sound as {f}, which the app can't read")),
        }?;
        stream.play().map_err(|e| format!("the microphone won't start: {e}"))?;
        Ok(Self { _stream: stream, rx, channels: config.channels(), rate: config.sample_rate() })
    }
}

impl Recorder {
    fn start(save: &Path, session: u32, microphone: &str) -> Result<Self, String> {
        let mic = Mic::open(microphone)?;
        let writer = Writer::new(&recording::recording_dir(save, session), mic.channels, mic.rate);
        Ok(Self { mic, writer, save: save.to_path_buf(), session, paused: false, level: 0.0 })
    }

    /// Take in what has been heard since the last time.
    fn take(&mut self) -> Result<(), String> {
        while let Ok(block) = self.mic.rx.try_recv() {
            let block = block?;
            let peak = block.iter().fold(0.0f32, |m, s| m.max(s.abs()));
            self.level = (self.level * 0.8).max(peak);
            if !self.paused {
                self.writer.push(&block)?;
            }
        }
        Ok(())
    }

    fn finish(mut self) -> Result<(), String> {
        let last = self.take();
        self.writer.finish().and(last)
    }
}

/// A speech model on its way, fetched with the computer's own `curl`.
struct Download {
    dir: PathBuf,
    megabytes: usize,
    child: Arc<Mutex<Option<std::process::Child>>>,
    cancelled: Arc<AtomicBool>,
    finished: Arc<AtomicBool>,
    error: Arc<Mutex<String>>,
    bytes: Arc<AtomicUsize>,
}

fn curl(url: &str, to: &Path) -> std::io::Result<std::process::Child> {
    let mut c = std::process::Command::new("curl");
    c.args(["-L", "--fail", "-s", "-S", "-o"]).arg(to).arg(url);
    c.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // no console window flashing up
        c.creation_flags(0x0800_0000);
    }
    c.spawn()
}

impl Download {
    fn start(name: &str, dir: &Path, megabytes: usize, ctx: &egui::Context) -> Self {
        let job = Self { dir: dir.to_path_buf(), megabytes, child: Arc::default(), cancelled: Arc::default(), finished: Arc::default(), error: Arc::default(), bytes: Arc::default() };
        let (dir, name, ctx) = (job.dir.clone(), name.to_string(), ctx.clone());
        let (child, cancelled, finished, error, bytes) = (job.child.clone(), job.cancelled.clone(), job.finished.clone(), job.error.clone(), job.bytes.clone());
        std::thread::spawn(move || {
            let run = || -> Result<(), String> {
                std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
                let mut before = 0;
                for f in speech::FILES {
                    let to = dir.join(f);
                    let part = dir.join(format!("{f}.part"));
                    if !to.is_file() {
                        *child.lock().unwrap() = Some(curl(&speech::model_url(&name, f), &part).map_err(|e| format!("curl isn't on this computer ({e})"))?);
                        let status = loop {
                            if let Some(s) = child.lock().unwrap().as_mut().map(|c| c.try_wait()).transpose().map_err(|e| e.to_string())?.flatten() {
                                break s;
                            }
                            bytes.store(before + std::fs::metadata(&part).map(|m| m.len() as usize).unwrap_or(0), Ordering::Relaxed);
                            std::thread::sleep(std::time::Duration::from_millis(200));
                            ctx.request_repaint();
                        };
                        if cancelled.load(Ordering::Relaxed) {
                            let _ = std::fs::remove_file(&part);
                            return Ok(());
                        }
                        if !status.success() {
                            let _ = std::fs::remove_file(&part);
                            return Err("the download stopped. Is the computer online? Try again, or fetch the files yourself".into());
                        }
                        std::fs::rename(&part, &to).map_err(|e| e.to_string())?;
                    }
                    before += std::fs::metadata(&to).map(|m| m.len() as usize).unwrap_or(0);
                    bytes.store(before, Ordering::Relaxed);
                }
                Ok(())
            };
            if let Err(e) = run() {
                *error.lock().unwrap() = e;
            }
            finished.store(true, Ordering::Relaxed);
            ctx.request_repaint();
        });
        job
    }

    fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
        if let Some(c) = self.child.lock().unwrap().as_mut() {
            let _ = c.kill();
        }
    }
}

fn model_name(prefs: &Prefs) -> &'static str {
    MODELS.iter().map(|m| m.0).find(|m| *m == prefs.speech_model).unwrap_or(speech::DEFAULT_MODEL)
}

fn model_dir(prefs: &Prefs, root: &Path) -> PathBuf {
    root.join("speech").join(model_name(prefs))
}

/// The names a transcript should spell right: the party first, then the
/// campaign's files, who is in the fight, and the setting's entries.
pub fn names(w: &World) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let characters = w.campaign.characters.iter().map(|c| c.name.clone());
    let files = w.campaign.files.iter().map(|f| f.name.clone());
    // "Goblin 2" is a goblin
    let fight = w.campaign.encounter.combatants.iter().map(|c| c.name.trim_end_matches(|c: char| c.is_ascii_digit() || c == ' ').to_string());
    let setting = w.setting.iter().flat_map(|s| s.link_names()).map(|(_, n)| n);
    for n in characters.chain(files).chain(fight).chain(setting) {
        let n = n.trim().to_string();
        if !n.is_empty() && !out.iter().any(|o| o.eq_ignore_ascii_case(&n)) {
            out.push(n);
        }
        if out.len() >= 30 {
            break;
        }
    }
    out
}

/// Where a campaign's recordings are, by its `recordings` name.
pub fn home(root: &Path, name: &str) -> PathBuf {
    // from a file that could say anything: a plain name, never a path
    root.join("recordings").join(dnd_core::Character::slug(name))
}

/// The same, given a name of its own the first time something is recorded.
pub fn new_home(w: &mut World, root: &Path) -> PathBuf {
    if dnd_core::Character::slug(&w.campaign.recordings).is_empty() {
        let slug = dnd_core::Character::slug(&w.campaign.name);
        let slug = if slug.is_empty() { "campaign".to_string() } else { slug };
        let free = |n: &String| !home(root, n).exists();
        w.campaign.recordings = std::iter::once(slug.clone()).chain((2..).map(|i| format!("{slug}_{i}"))).find(free).unwrap_or(slug);
        w.touch();
    }
    home(root, &w.campaign.recordings)
}

impl Transcripts {

    fn stop(&mut self) {
        if let Some(r) = self.recorder.take() {
            if let Err(e) = r.finish() {
                self.error = e;
            }
            self.looked = None;
            self.open = None;
        }
    }

    /// Keep what has been recorded, and stop the rest where it is.
    pub fn close(&mut self) {
        self.stop();
        if let Some(j) = &self.job {
            j.stop.store(true, Ordering::Relaxed);
        }
        if let Some(d) = &self.download {
            d.cancel();
        }
    }

    /// A session is deleted, and what was recorded of it.
    pub fn forget(&mut self, save: &Path, session: u32) {
        if self.recorder.as_ref().is_some_and(|r| r.save == save && r.session == session) {
            self.recorder = None;
        }
        if let Some(j) = self.job.as_ref().filter(|j| j.save == save && j.session == session) {
            j.stop.store(true, Ordering::Relaxed);
        }
        if let Err(e) = recording::forget(save, session) {
            self.error = e;
        }
        self.open = None;
    }

    /// Is a file being brought into this session? (It can't be deleted then.)
    pub fn importing(&self, session: u32) -> bool {
        self.import.as_ref().is_some_and(|i| i.session == session)
    }

    pub fn wants_drop(&self) -> bool {
        self.waiting.is_some()
    }

    /// A recording dropped on the window, for the session that asked for one.
    pub fn take_drop(&mut self, file: &Path, w: &mut World, root: &Path, ctx: &egui::Context) {
        let Some(session) = self.waiting.take() else { return };
        let ctx = ctx.clone();
        match Import::start(file, &new_home(w, root), session, move || ctx.request_repaint()) {
            Ok(i) => {
                self.import = Some(i);
                self.error.clear();
            }
            Err(e) => self.error = format!("{e}. MP3, Ogg Vorbis, WAV and FLAC files can be brought in."),
        }
    }
}

/// Once a frame, whatever is on screen.
pub fn tick(app: &mut DmApp, ctx: &egui::Context) {
    let t = &mut app.transcript;
    if let Some(r) = &mut t.recorder {
        ctx.request_repaint_after(std::time::Duration::from_millis(200));
        if let Err(e) = r.take() {
            t.stop();
            t.error = format!("The recording stopped: {e}. What was recorded is kept.");
        }
    }
    if t.import.as_ref().is_some_and(|i| i.finished.load(Ordering::Relaxed)) {
        if let Some(i) = t.import.take() {
            t.error = i.error.lock().unwrap().clone();
            t.looked = None;
            t.open = None;
        }
    }
    if t.job.as_ref().is_some_and(|j| j.finished.load(Ordering::Relaxed)) {
        if let Some(j) = t.job.take() {
            let e = j.error.lock().unwrap().clone();
            if !e.is_empty() {
                t.failed.insert((j.save.clone(), j.session));
                t.error = format!("The recording couldn't be turned into text: {e}");
            }
            t.open = None;
            t.looked = None;
        }
    }
    if t.download.as_ref().is_some_and(|d| d.finished.load(Ordering::Relaxed)) {
        if let Some(d) = t.download.take() {
            t.error = d.error.lock().unwrap().clone();
            t.looked = None;
        }
    }
    let now = ctx.input(|i| i.time);
    if t.job.is_some() || t.import.is_some() || t.hold || app.no_save || t.looked.is_some_and(|l| now - l < EVERY) {
        return;
    }
    t.looked = Some(now);
    let model = model_dir(&app.prefs, &app.paths.root);
    if !speech::has_model(&model) {
        return;
    }
    let save = home(&app.paths.root, &app.world.read().unwrap().campaign.recordings);
    if app.no_campaign || save.ends_with("recordings") || !save.is_dir() {
        return;
    }
    let t = &mut app.transcript;
    let recording_now = t.recorder.as_ref().map(|r| (r.save.clone(), r.session));
    let (sessions, names) = {
        let w = app.world.read().unwrap();
        (w.campaign.sessions.iter().map(|s| s.number).collect::<Vec<_>>(), names(&w))
    };
    for n in sessions {
        let key = (save.clone(), n);
        if Some(&key) == recording_now.as_ref() || t.failed.contains(&key) || recording::left(&save, n) == 0 {
            continue;
        }
        let ctx = ctx.clone();
        t.job = Some(Job::start(&save, n, &model, names, move || ctx.request_repaint()));
        break;
    }
}

/// The Record button of the top bar, or how the recording goes.
pub fn top_bar(app: &mut DmApp, ui: &mut egui::Ui) {
    let t = &mut app.transcript;
    // it goes on, whatever campaign is opened meanwhile
    if let Some(r) = &mut t.recorder {
        let time = speech::clock(r.writer.taken);
        let red = if r.paused { theme::MUTED } else { theme::BAD };
        let loud = r.level.clamp(0.0, 1.0);
        ui.label(egui::RichText::new(format!("⏺ {time}")).color(red).strong()).on_hover_text(if loud < 0.02 && !r.paused { "Recording, but the microphone hears nothing. Is it the right one? Campaign, Notes, the session's Transcript" } else { "Recording this session. The sound stays on this computer" });
        if ui.button(if r.paused { "▶" } else { "⏸" }).on_hover_text(if r.paused { "Go on recording" } else { "Pause: a break, or talk that isn't the game" }).clicked() {
            r.paused = !r.paused;
        }
        if ui.button("⏹ Stop").on_hover_text("Stop recording. It is then turned into text").clicked() {
            t.stop();
        }
        return;
    }
    if app.no_campaign {
        return;
    }
    // both at once would mix their pieces
    let free = t.import.is_none();
    if ui.add_enabled(free, egui::Button::new(egui::RichText::new("⏺ Record").color(theme::BAD))).on_disabled_hover_text("A recording is being brought in. Wait for it to finish").on_hover_text("Record the session with the microphone, to be turned into text on this computer. It goes with the current session of the Campaign notes").clicked() {
        let (save, session) = {
            let mut w = app.world.write().unwrap();
            let save = new_home(&mut w, &app.paths.root);
            let session = match w.campaign.current_session() {
                Some(n) => n,
                None => {
                    let n = w.campaign.new_session(None);
                    w.touch();
                    n
                }
            };
            (save, session)
        };
        match Recorder::start(&save, session, &app.prefs.microphone) {
            Ok(r) => {
                t.recorder = Some(r);
                t.error.clear();
            }
            Err(e) => {
                t.error = format!("Can't record: {e}");
                app.set_status(format!("Can't record: {e}"), true);
            }
        }
    }
}

/// A line of a transcript without its time.
fn bare(line: &str) -> &str {
    line.strip_prefix('[').and_then(|l| l.split_once("] ")).filter(|(t, _)| t.chars().all(|c| c.is_ascii_digit() || c == ':')).map(|(_, l)| l).unwrap_or(line)
}

/// Add what was said to the notes, a line for each, without the times.
fn to_notes(notes: &mut String, said: &str) {
    let said: Vec<&str> = said.lines().map(|l| bare(l.trim())).filter(|l| !l.is_empty()).collect();
    if said.is_empty() {
        return;
    }
    if !notes.is_empty() && !notes.ends_with('\n') {
        notes.push('\n');
    }
    notes.push_str(&said.join("\n"));
    notes.push('\n');
}

/// The Transcript of a session, under its notes.
pub fn section(ui: &mut egui::Ui, t: &mut Transcripts, prefs: &mut Prefs, root: &Path, save: &Path, session: u32, notes: &mut String) {
    let key = (save.to_path_buf(), session);
    if t.open.as_ref() != Some(&key) {
        t.open = Some(key.clone());
        t.text = std::fs::read_to_string(recording::transcript_path(save, session)).unwrap_or_default();
        let dir = recording::recording_dir(save, session);
        let p = Pieces::open(&dir);
        t.holds = (p.samples(), p.size(), recording::left(save, session));
        (t.deleting, t.selected) = (false, String::new());
    }
    let job_here = t.job.as_ref().filter(|j| (j.save.clone(), j.session) == key).map(|j| (j.done.load(Ordering::Relaxed), j.total.load(Ordering::Relaxed).max(1), j.stop.clone()));
    let recording_here = t.recorder.as_ref().is_some_and(|r| (r.save.clone(), r.session) == key);
    let import_here = t.import.as_ref().filter(|i| i.session == session).map(|i| (i.name.clone(), i.done.load(Ordering::Relaxed), i.total));
    // the text grows while it is being written
    if let Some((done, _, _)) = job_here {
        if t.holds.2 != t.holds.0.saturating_sub(done) {
            t.text = std::fs::read_to_string(recording::transcript_path(save, session)).unwrap_or_default();
            t.holds.2 = t.holds.0.saturating_sub(done);
        }
    }
    let model = model_dir(prefs, root);
    let ready = speech::has_model(&model);
    let mut settings_open = false;

    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(theme::accent("Transcript").strong().size(16.0)).on_hover_text("What was said, from a recording. Only you see it: it isn't on any timeline and never goes to the players. It is a text file under the app's recordings/ folder");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if t.waiting == Some(session) {
                    if ui.button("Cancel").clicked() {
                        t.waiting = None;
                    }
                    ui.label(theme::accent("Drop the recording's file on this window"));
                } else if t.import.is_none() && t.recorder.is_none() && ui.button("📥 Import a recording").on_hover_text("A sound file made elsewhere (a phone, another program): MP3, Ogg Vorbis, WAV or FLAC. It is added after what this session has").clicked() {
                    t.waiting = Some(session);
                }
            });
        });
        if let Some((name, done, total)) = &import_here {
            let part = if *total > 0 { *done as f32 / *total as f32 } else { 0.0 };
            ui.add(egui::ProgressBar::new(part).text(format!("Bringing in {name}: {}", speech::clock(done * RATE))));
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(300));
        }
        if recording_here {
            ui.label(theme::accent("⏺ Recording. It is turned into text once you stop."));
        }
        if let Some((done, total, stop)) = &job_here {
            let (done, total) = (*done, *total);
            ui.horizontal(|ui| {
                if ui.button("⏸ Later").on_hover_text("Leave the rest for later, from where it is").clicked() {
                    stop.store(true, Ordering::Relaxed);
                    t.hold = true;
                }
                ui.add(egui::ProgressBar::new(done as f32 / total as f32).text(format!("Turning it into text: {} of {}", speech::clock(done), speech::clock(total))));
            });
        } else if t.holds.2 > 0 && !recording_here && import_here.is_none() {
            let left = speech::clock(t.holds.2);
            if t.hold {
                ui.horizontal(|ui| {
                    if ui.button("▶ Go on").on_hover_text("Turn the rest into text").clicked() {
                        t.hold = false;
                    }
                    ui.label(theme::muted(format!("{left} still to turn into text.")));
                });
            } else if t.failed.contains(&key) {
                if ui.button("↻ Try again").clicked() {
                    t.failed.remove(&key);
                    t.error.clear();
                }
            } else if ready {
                ui.label(theme::muted(format!("{left} waiting to be turned into text.")));
            }
        }
        if !t.error.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(theme::BAD, &t.error);
                if ui.small_button("✖").clicked() {
                    t.error.clear();
                }
            });
        }
        if !ready {
            model_box(ui, t, prefs, root, true);
        }

        // the text, to search, correct and take from
        if t.text.trim().is_empty() {
            if t.holds.0 == 0 && !recording_here && import_here.is_none() {
                ui.label(theme::muted("Nothing yet. Press ⏺ Record at the top while you play, or import a recording."));
            }
        } else {
            ui.horizontal(|ui| {
                ui.add(theme::line_edit(&mut t.search).hint_text("🔍 search what was said").desired_width(240.0));
                if !t.selected.trim().is_empty() && ui.button("➕ Add to notes").on_hover_text("Copy what you selected into this session's notes").clicked() {
                    to_notes(notes, &t.selected);
                }
            });
            let q = t.search.trim().to_lowercase();
            if !q.is_empty() {
                let found: Vec<&str> = t.text.lines().filter(|l| l.to_lowercase().contains(&q)).collect();
                ui.label(theme::muted(if found.len() == 1 { "1 line".to_string() } else { format!("{} lines", found.len()) }));
                egui::ScrollArea::vertical().id_salt("transcript_found").max_height(360.0).show(ui, |ui| {
                    for l in found.iter().take(200) {
                        ui.horizontal_wrapped(|ui| {
                            if ui.small_button("➕").on_hover_text("Add this to the notes").clicked() {
                                to_notes(notes, l);
                            }
                            ui.label(*l);
                        });
                    }
                });
            } else {
                // not while it is being written: a change here would lose lines
                let writable = job_here.is_none();
                egui::ScrollArea::vertical().id_salt("transcript").max_height(360.0).show(ui, |ui| {
                    let before = (!writable).then(|| t.text.clone());
                    let out = egui::TextEdit::multiline(&mut t.text).id_salt(("transcript", session)).desired_width(f32::INFINITY).desired_rows(8).show(ui);
                    if out.response.changed() {
                        match before {
                            None => {
                                let path = recording::transcript_path(save, session);
                                let tmp = path.with_extension("tmp");
                                if let Err(e) = std::fs::create_dir_all(path.parent().unwrap_or(save)).and_then(|_| std::fs::write(&tmp, &t.text)).and_then(|_| std::fs::rename(&tmp, &path)) {
                                    t.error = format!("can't save the transcript: {e}");
                                }
                            }
                            Some(b) => t.text = b,
                        }
                    }
                    // pressing the button takes the pointer out of the text: what was selected is remembered
                    if let Some(r) = out.cursor_range.filter(|_| out.response.has_focus()) {
                        t.selected = r.slice_str(&t.text).to_string();
                    }
                });
                ui.label(theme::muted("Select a part to add it to the notes. Words can be corrected here.").small());
            }
        }

        // the recording itself
        if t.holds.0 > 0 && t.holds.2 == 0 && !recording_here && import_here.is_none() && job_here.is_none() {
            ui.horizontal_wrapped(|ui| {
                let size = format!("{} MB", (t.holds.1 as f64 / 1e6).ceil() as u64);
                if t.deleting {
                    ui.label("Delete the sound? The text stays.");
                    if ui.add(egui::Button::new("Delete the recording").fill(theme::BAD)).clicked() {
                        if let Err(e) = std::fs::remove_dir_all(recording::recording_dir(save, session)) {
                            t.error = format!("can't delete the recording: {e}");
                        }
                        t.open = None;
                    }
                    if ui.button("Keep it").clicked() {
                        t.deleting = false;
                    }
                } else {
                    ui.label(theme::muted(format!("All of it is text. The recording ({}, {size}) is still kept.", speech::clock(t.holds.0))));
                    if ui.small_button("🗑 Delete the recording").clicked() {
                        t.deleting = true;
                    }
                }
            });
        }
        if ready {
            settings_open = egui::CollapsingHeader::new(theme::muted("Microphone and speech model").small()).id_salt("speech_settings").show(ui, |ui| {
                model_box(ui, t, prefs, root, false);
            }).fully_open();
        } else {
            microphone_box(ui, t, prefs, root);
        }
    });
    if ready && !settings_open {
        // one plugged in since is listed the next time it is opened
        t.microphones = None;
    }
}

pub fn microphone_box(ui: &mut egui::Ui, t: &mut Transcripts, prefs: &mut Prefs, root: &Path) {
    ui.horizontal(|ui| {
        ui.label("Microphone");
        let shown = if prefs.microphone.is_empty() { "The computer's usual one".to_string() } else { prefs.microphone.clone() };
        let list = t.microphones.get_or_insert_with(microphones);
        let mut pick = None;
        egui::ComboBox::from_id_salt("microphone").width(280.0).selected_text(shown).show_ui(ui, |ui| {
            if ui.selectable_label(prefs.microphone.is_empty(), "The computer's usual one").clicked() {
                pick = Some(String::new());
            }
            for m in list.iter() {
                if ui.selectable_label(prefs.microphone == *m, m).clicked() {
                    pick = Some(m.clone());
                }
            }
        });
        if let Some(p) = pick {
            prefs.microphone = p;
            prefs.save(root);
        }
    });
}

/// The speech model: which size, and getting it.
fn model_box(ui: &mut egui::Ui, t: &mut Transcripts, prefs: &mut Prefs, root: &Path, wanted: bool) {
    if !wanted {
        microphone_box(ui, t, prefs, root);
    }
    let name = model_name(prefs);
    let dir = model_dir(prefs, root);
    ui.horizontal_wrapped(|ui| {
        ui.label("Speech model");
        for (id, label, about, _) in MODELS {
            if ui.selectable_label(name == id, label).on_hover_text(about).clicked() && name != id {
                prefs.speech_model = if id == speech::DEFAULT_MODEL { String::new() } else { id.to_string() };
                prefs.save(root);
                t.looked = None;
            }
        }
        if let Some(d) = &t.download {
            let mb = d.bytes.load(Ordering::Relaxed) / 1_000_000;
            ui.add(egui::ProgressBar::new((mb as f32 / d.megabytes as f32).min(1.0)).desired_width(260.0).text(format!("{mb} of {} MB", d.megabytes)));
            if ui.button("Cancel").clicked() {
                d.cancel();
            }
        } else if !speech::has_model(&dir) {
            let mb = MODELS.iter().find(|m| m.0 == name).map(|m| m.3).unwrap_or(0);
            if ui.add(theme::primary(&format!("Get the speech model ({mb} MB)"))).on_hover_text("Fetched once from huggingface.co (OpenAI's Whisper). After that nothing of what is said ever leaves this computer").clicked() {
                t.error.clear();
                t.download = Some(Download::start(name, &dir, mb, ui.ctx()));
            }
        } else {
            ui.label(theme::muted("ready"));
        }
    });
    if wanted && t.download.is_none() {
        ui.label(theme::muted(format!("Recording works without it. To turn it into text the app needs the speech model once. Or put its files yourself ({}) from huggingface.co/openai/whisper-{name} in {}", speech::FILES.join(", "), dir.display())).small());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_said_goes_to_the_notes_without_times() {
        let mut notes = "They went down.".to_string();
        to_notes(&mut notes, "[0:01:20] Borin found a key.\n[1:02:15] We rest.\n");
        assert_eq!(notes, "They went down.\nBorin found a key.\nWe rest.\n");
        to_notes(&mut notes, "  \n");
        assert_eq!(notes, "They went down.\nBorin found a key.\nWe rest.\n");
        // a part of a line, and brackets that aren't a time
        to_notes(&mut notes, "[a secret] door");
        assert!(notes.ends_with("We rest.\n[a secret] door\n"));
        assert_eq!(bare("[0:00:05] hello"), "hello");
        assert_eq!(bare("[Vane] hello"), "[Vane] hello");
    }

    /// Are there microphones, and can they be read? Records nothing.
    /// `cargo test -p dnd-dm -- --ignored microphones_here --nocapture`
    #[test]
    #[ignore]
    fn microphones_here() {
        println!("{:?}", microphones());
        let d = cpal::default_host().default_input_device().expect("a microphone");
        println!("usual: {d}, {:?}", d.default_input_config());
    }

    /// Fetches the smallest of a model's files (online), and says so when
    /// one can't be had.
    #[test]
    #[ignore]
    fn the_model_is_fetched() {
        let dir = std::env::temp_dir().join(format!("dnd_model_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for f in &speech::FILES[1..] {
            std::fs::write(dir.join(f), b"here already").unwrap();
        }
        let ctx = egui::Context::default();
        let wait = |d: &Download| while !d.finished.load(Ordering::Relaxed) {
            std::thread::sleep(std::time::Duration::from_millis(50));
        };
        let d = Download::start("base.en", &dir, 1, &ctx);
        wait(&d);
        assert_eq!(*d.error.lock().unwrap(), "");
        assert!(speech::has_model(&dir));
        assert!(std::fs::read_to_string(dir.join("config.json")).unwrap().contains("d_model"));
        std::fs::remove_file(dir.join("config.json")).unwrap();
        let d = Download::start("no-such-model", &dir, 1, &ctx);
        wait(&d);
        assert!(d.error.lock().unwrap().contains("download stopped"));
        assert!(!speech::has_model(&dir) && !dir.join("config.json.part").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// With a real model (`DND_TEST_WHISPER`, its folder) and a sound file
    /// (`DND_TEST_SPEECH`): from the file to the transcript.
    #[test]
    #[ignore]
    fn a_file_becomes_a_transcript() {
        let model = PathBuf::from(std::env::var_os("DND_TEST_WHISPER").expect("DND_TEST_WHISPER"));
        let file = PathBuf::from(std::env::var_os("DND_TEST_SPEECH").expect("DND_TEST_SPEECH"));
        let save = std::env::temp_dir().join(format!("dnd_transcript_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&save);
        let wait = |f: &AtomicBool| while !f.load(Ordering::Relaxed) {
            std::thread::sleep(std::time::Duration::from_millis(50));
        };
        let i = Import::start(&file, &save, 3, || ()).unwrap();
        wait(&i.finished);
        // stopped after its first piece, it goes on from there
        let j = Job::start(&save, 3, &model, vec!["Thia".into(), "Borin".into()], || ());
        while j.done.load(Ordering::Relaxed) == 0 {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        j.stop.store(true, Ordering::Relaxed);
        wait(&j.finished);
        assert!(recording::left(&save, 3) > 0);
        let j = Job::start(&save, 3, &model, vec!["Thia".into(), "Borin".into()], || ());
        wait(&j.finished);
        assert_eq!(*j.error.lock().unwrap(), "");
        assert_eq!(recording::left(&save, 3), 0);
        let text = std::fs::read_to_string(recording::transcript_path(&save, 3)).unwrap();
        println!("{text}");
        assert!(text.starts_with("[0:00:00] ") && text.lines().count() >= 2);
        let _ = std::fs::remove_dir_all(&save);
    }

    #[test]
    fn a_campaigns_recordings_stay_when_it_is_renamed() {
        let root = std::env::temp_dir().join(format!("dnd_rec_home_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let mut w = World::default();
        w.campaign.name = "The Sunless Cellar".into();
        let a = new_home(&mut w, &root);
        assert_eq!(a, root.join("recordings").join("the_sunless_cellar"));
        std::fs::create_dir_all(&a).unwrap();
        w.campaign.name = "Something Else".into();
        assert_eq!(new_home(&mut w, &root), a);
        // another campaign that once had that name gets its own
        let mut b = World::default();
        b.campaign.name = "The Sunless Cellar".into();
        assert_eq!(new_home(&mut b, &root), root.join("recordings").join("the_sunless_cellar_2"));
        // a name in a file never leads out of the folder
        assert_eq!(home(&root, "../../x").parent(), Some(root.join("recordings").as_path()));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_names_that_matter_come_first_and_once() {
        let mut w = World::default();
        for n in ["Thia", "Borin"] {
            w.campaign.characters.push(dnd_core::Character { id: n.to_lowercase(), name: n.into(), ..Default::default() });
        }
        for n in ["Goblin 1", "Goblin 2", "Thia"] {
            w.campaign.encounter.combatants.push(dnd_core::model::Combatant { id: n.to_lowercase(), name: n.into(), ..Default::default() });
        }
        assert_eq!(names(&w), vec!["Thia", "Borin", "Goblin"]);
        for i in 0..50 {
            w.campaign.characters.push(dnd_core::Character { id: format!("c{i}"), name: format!("Name{i}x"), ..Default::default() });
        }
        assert_eq!(names(&w).len(), 30, "only as many as the model can keep in mind");
    }
}
