//! Playing sound in the DM app: tracks kept with content, setting entries,
//! the campaign and its maps, and the soundboard's pads. Several can play
//! at once (music with rain under it); each can be paused, stopped or faded
//! out from the top bar.

use dnd_core::audio::Track;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// How long a fade out takes.
pub const FADE: Duration = Duration::from_millis(2500);

/// Where a tune not kept yet is said to be.
pub const LISTENING: &str = "(the tune you recorded)";

/// One track playing (or paused).
pub struct Playing {
    pub title: String,
    pub path: PathBuf,
    pub looped: bool,
    /// Started from a soundboard section that plays one at a time.
    pub group: Option<String>,
    /// How long it is, when the file says.
    pub length: Option<Duration>,
    player: rodio::Player,
    volume: f32,
    /// Fading out since then.
    fade: Option<Instant>,
}

impl Playing {
    pub fn paused(&self) -> bool {
        self.player.is_paused()
    }
    pub fn fading(&self) -> bool {
        self.fade.is_some()
    }
    /// How far through it is, 0 to 1 (round again for a loop), when its
    /// length is known.
    pub fn progress(&self) -> Option<f32> {
        let len = self.length.filter(|l| !l.is_zero())?.as_secs_f32();
        let pos = self.player.get_pos().as_secs_f32();
        Some(if self.looped { (pos % len) / len } else { (pos / len).min(1.0) })
    }
}

/// The sound device, opened the first time something plays, and what is
/// playing on it.
pub struct AudioPlayer {
    device: Option<rodio::MixerDeviceSink>,
    pub playing: Vec<Playing>,
    /// An `[[audio:Name]]` link clicked this frame, to find and play.
    pub pending: Option<String>,
    /// Why the last track couldn't play.
    pub error: String,
    /// The soundboard's master volume, 0 to 2, over everything.
    master: f32,
    /// The instruments played by hand.
    pub band: crate::instruments::Band,
}

impl Default for AudioPlayer {
    fn default() -> Self {
        Self { device: None, playing: Vec::new(), pending: None, error: String::new(), master: 1.0, band: Default::default() }
    }
}

impl AudioPlayer {
    /// Play `track`, kept at `path`; if it is already playing, stop it.
    pub fn toggle(&mut self, path: &Path, track: &Track) {
        self.toggle_in(path, track, None);
    }

    /// The same, for a soundboard pad: with a `group`, whatever else of
    /// that group is playing fades out as it starts.
    pub fn toggle_in(&mut self, path: &Path, track: &Track, group: Option<&str>) {
        if let Some(i) = self.playing.iter().position(|p| p.path == path) {
            self.stop(i);
            return;
        }
        self.error.clear();
        if let Some(g) = group {
            for i in 0..self.playing.len() {
                if self.playing[i].group.as_deref() == Some(g) {
                    self.fade_out(i);
                }
            }
        }
        if let Err(e) = self.play(path, track, group) {
            self.error = format!("{}: {e}", track.title());
        }
    }

    /// Listen to a tune that isn't kept yet, or stop it.
    pub fn toggle_tune(&mut self, tune: &crate::tunes::Tune, looped: bool) {
        let at = Path::new(LISTENING);
        if let Some(i) = self.playing.iter().position(|p| p.path == at) {
            return self.stop(i);
        }
        self.error.clear();
        let track = Track { name: "The tune you recorded".into(), looped, ..Track::new("") };
        if let Err(e) = crate::decode::tune(tune, looped).and_then(|s| self.start(s, at, &track, None)) {
            self.error = e;
        }
    }

    /// Listen to a line that isn't kept yet, from its start.
    pub fn listen_to(&mut self, t: &crate::voice::Take) {
        self.stop_listening();
        self.error.clear();
        let track = Track { name: "The line you recorded".into(), ..Track::new("") };
        if let Err(e) = crate::decode::take(t).and_then(|s| self.start(s, Path::new(LISTENING), &track, None)) {
            self.error = e;
        }
    }

    pub fn stop_listening(&mut self) {
        self.stop_path(Path::new(LISTENING));
    }

    /// Stop what plays from the file at `path`, if it does.
    pub fn stop_path(&mut self, path: &Path) {
        if let Some(i) = self.playing.iter().position(|p| p.path == path) {
            self.stop(i);
        }
    }

    fn play(&mut self, path: &Path, track: &Track, group: Option<&str>) -> Result<(), String> {
        let sound = crate::decode::open(path, track.looped)?;
        self.start(sound, path, track, group)
    }

    fn start(&mut self, (sound, length): (Box<dyn rodio::Source + Send>, Option<Duration>), path: &Path, track: &Track, group: Option<&str>) -> Result<(), String> {
        if self.device.is_none() {
            let mut d = rodio::DeviceSinkBuilder::open_default_sink().map_err(|e| format!("no sound device ({e})"))?;
            d.log_on_drop(false);
            self.device = Some(d);
        }
        let device = self.device.as_ref().unwrap();
        let player = rodio::Player::connect_new(device.mixer());
        player.append(sound);
        let volume = track.volume.min(200) as f32 / 100.0;
        player.set_volume((volume * self.master) as _);
        self.playing.push(Playing { title: track.title(), path: path.to_path_buf(), looped: track.looped, group: group.map(str::to_string), length, player, volume, fade: None });
        Ok(())
    }

    /// Is the file at `path` playing (or paused)?
    pub fn is_playing(&self, path: &Path) -> bool {
        self.playing.iter().any(|p| p.path == path)
    }

    /// What is playing from the file at `path`.
    pub fn find(&self, path: &Path) -> Option<&Playing> {
        self.playing.iter().find(|p| p.path == path)
    }

    /// Set the master volume (percent), for what plays now and next.
    pub fn set_master(&mut self, percent: u8) {
        let m = percent.min(200) as f32 / 100.0;
        if (m - self.master).abs() < f32::EPSILON {
            return;
        }
        self.master = m;
        for p in &self.playing {
            if p.fade.is_none() {
                p.player.set_volume((p.volume * m) as _);
            }
        }
    }

    pub fn pause_or_resume(&mut self, i: usize) {
        if let Some(p) = self.playing.get(i) {
            if p.player.is_paused() {
                p.player.play();
            } else {
                p.player.pause();
            }
        }
    }

    pub fn stop(&mut self, i: usize) {
        if i < self.playing.len() {
            self.playing.remove(i).player.stop();
        }
    }

    pub fn fade_out(&mut self, i: usize) {
        if let Some(p) = self.playing.get_mut(i) {
            p.fade.get_or_insert_with(Instant::now);
            p.player.play();
        }
    }

    pub fn fade_all(&mut self) {
        self.band.let_all_go();
        for i in 0..self.playing.len() {
            self.fade_out(i);
        }
    }

    pub fn stop_all(&mut self) {
        self.band.hush();
        for p in self.playing.drain(..) {
            p.player.stop();
        }
    }

    /// Turn fades down and forget tracks that ended. True while anything
    /// is fading, so the screen keeps redrawing.
    pub fn tick(&mut self) -> bool {
        let mut fading = self.band.tick();
        let master = self.master;
        self.playing.retain(|p| {
            if let Some(t) = p.fade {
                let left = 1.0 - t.elapsed().as_secs_f32() / FADE.as_secs_f32();
                if left <= 0.0 {
                    p.player.stop();
                    return false;
                }
                p.player.set_volume((p.volume * master * left) as _);
                fading = true;
            }
            !p.player.empty()
        });
        fading
    }
}
