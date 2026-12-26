//! Speech into text, on this computer: OpenAI's Whisper model (MIT), run by
//! Candle (Hugging Face's engine, in Rust). Sound comes in at 16 000 samples
//! a second, one channel; it is taken up to half a minute at a time, cut
//! where it is quiet so no word is split, and each piece becomes a line.

use candle_core::{Device, IndexOp, Module, Tensor, D};
use candle_nn::ops::softmax;
use candle_nn::{LayerNorm, Linear, VarBuilder};
use candle_transformers::models::whisper::{self as w, audio, model::{AudioEncoder, Whisper}, Config};
use std::path::Path;
use tokenizers::Tokenizer;

/// Samples a second.
pub const RATE: usize = w::SAMPLE_RATE;

/// The models that can be used, smallest first: name (a folder under the
/// app's `speech/`), what it is called, what it is like, megabytes.
pub const MODELS: [(&str, &str, &str, usize); 2] = [("base.en", "Base", "The middle size, the default: 290 MB", 293), ("small.en", "Small", "Fewer mistakes, about three times slower: 970 MB", 970)];
pub const DEFAULT_MODEL: &str = "base.en";
/// The files a model is made of, from `huggingface.co/openai/whisper-<name>`.
pub const FILES: [&str; 3] = ["config.json", "tokenizer.json", "model.safetensors"];

pub fn model_url(name: &str, file: &str) -> String {
    format!("https://huggingface.co/openai/whisper-{name}/resolve/main/{file}")
}

/// Is a model there to use?
pub fn has_model(dir: &Path) -> bool {
    FILES.iter().all(|f| dir.join(f).is_file())
}

/// The filters that turn sound's frequencies into the 80 (or 128) bands
/// Whisper hears, as Whisper's own are made (librosa's, Slaney style).
pub fn mel_filters(n_mels: usize) -> Vec<f32> {
    let n_fft = w::N_FFT;
    let bins = n_fft / 2 + 1;
    let sr = RATE as f64;
    let (f_sp, min_log_hz) = (200.0 / 3.0, 1000.0);
    let min_log_mel = min_log_hz / f_sp;
    let step = 6.4f64.ln() / 27.0;
    let to_mel = |f: f64| if f < min_log_hz { f / f_sp } else { min_log_mel + (f / min_log_hz).ln() / step };
    let to_hz = |m: f64| if m < min_log_mel { m * f_sp } else { min_log_hz * ((m - min_log_mel) * step).exp() };
    let top = to_mel(sr / 2.0);
    let points: Vec<f64> = (0..n_mels + 2).map(|i| to_hz(top * i as f64 / (n_mels + 1) as f64)).collect();
    let mut out = vec![0f32; n_mels * bins];
    for m in 0..n_mels {
        let (lo, mid, hi) = (points[m], points[m + 1], points[m + 2]);
        let norm = 2.0 / (hi - lo);
        for k in 0..bins {
            let f = k as f64 * sr / n_fft as f64;
            let v = ((f - lo) / (mid - lo)).min((hi - f) / (hi - mid)).max(0.0);
            out[m * bins + k] = (v * norm) as f32;
        }
    }
    out
}

/// How loud a stretch of sound is (root mean square).
fn loudness(s: &[f32]) -> f32 {
    if s.is_empty() {
        return 0.0;
    }
    (s.iter().map(|x| x * x).sum::<f32>() / s.len() as f32).sqrt()
}

/// Where the piece starting at `at` ends: half a minute on, or the quietest
/// moment in its last ten seconds, so a word isn't cut in two. `len` is all
/// there is; `more` says more may still come (a recording going on).
pub fn cut(samples: impl Fn(usize, usize) -> Vec<f32>, at: usize, len: usize, more: bool) -> Option<usize> {
    let most = w::N_SAMPLES;
    if at + most > len {
        // the end: all of it, once nothing more can come
        return (!more && at < len).then_some(len);
    }
    let from = at + most - RATE * 10;
    let s = samples(from, at + most);
    let frame = RATE * 3 / 10;
    let quietest = (0..(s.len() - frame) / (frame / 3)).map(|i| i * (frame / 3)).min_by(|a, b| loudness(&s[*a..*a + frame]).total_cmp(&loudness(&s[*b..*b + frame]))).unwrap_or(0);
    Some(from + quietest + frame / 2)
}

/// Is there anyone talking at all? (Whisper makes up words for silence.)
pub fn has_speech(s: &[f32]) -> bool {
    s.chunks(RATE / 10).any(|c| loudness(c) > 0.01)
}

/// A time as `h:mm:ss`.
pub fn clock(samples: usize) -> String {
    let s = samples / RATE;
    format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

/// The same sound at another rate, one channel: each new sample is the
/// average of what it covers (a plain low-pass, enough for speech).
pub struct Resampler {
    from: f64,
    to: f64,
    /// Where the next sample out begins, in samples in (of those not yet taken).
    next: f64,
    held: Vec<f32>,
}

impl Resampler {
    pub fn new(from: u32, to: u32) -> Self {
        Self { from: f64::from(from.max(1)), to: f64::from(to.max(1)), next: 0.0, held: Vec::new() }
    }
    /// Take in one channel's samples and give out those ready.
    pub fn push(&mut self, input: &[f32], out: &mut Vec<f32>) {
        self.held.extend_from_slice(input);
        let step = self.from / self.to;
        let mut used = 0usize;
        loop {
            let (a, b) = (self.next, self.next + step);
            if b.ceil() as usize > self.held.len() {
                break;
            }
            let (lo, hi) = (a.floor() as usize, (b.ceil() as usize).max(a.floor() as usize + 1));
            let s = &self.held[lo..hi];
            out.push(s.iter().sum::<f32>() / s.len() as f32);
            self.next = b;
            used = lo;
        }
        // keep only what is still needed
        self.held.drain(..used);
        self.next -= used as f64;
    }
}

/// The words of a model's prompt: the names it should spell right, then the
/// last thing said, as Whisper takes them before what it hears.
pub fn prompt(names: &[String], before: &str) -> String {
    let mut p = String::new();
    if !names.is_empty() {
        p.push_str(&names.join(", "));
        p.push_str(". ");
    }
    p.push_str(before.trim());
    p
}

/// One attention of the decoder. It remembers what it has seen, so each new
/// word costs only itself and not everything before it again.
struct Attention {
    q: Linear,
    k: Linear,
    v: Linear,
    out: Linear,
    heads: usize,
    seen: Option<(Tensor, Tensor)>,
}

impl Attention {
    fn load(size: usize, heads: usize, vb: VarBuilder) -> candle_core::Result<Self> {
        Ok(Self {
            q: candle_nn::linear(size, size, vb.pp("q_proj"))?,
            k: candle_nn::linear_no_bias(size, size, vb.pp("k_proj"))?,
            v: candle_nn::linear(size, size, vb.pp("v_proj"))?,
            out: candle_nn::linear(size, size, vb.pp("out_proj"))?,
            heads,
            seen: None,
        })
    }
    fn split(&self, x: &Tensor) -> candle_core::Result<Tensor> {
        let (b, n, d) = x.dims3()?;
        x.reshape((b, n, self.heads, d / self.heads))?.transpose(1, 2)?.contiguous()
    }
    /// `other`: what is attended to, when it isn't `x` itself (the sound).
    fn forward(&mut self, x: &Tensor, other: Option<&Tensor>) -> candle_core::Result<Tensor> {
        let (b, n, d) = x.dims3()?;
        let q = self.split(&self.q.forward(x)?)?;
        let (k, v) = match (&self.seen, other) {
            // the sound doesn't change while its words are written
            (Some((k, v)), Some(_)) => (k.clone(), v.clone()),
            (None, Some(o)) => (self.split(&self.k.forward(o)?)?, self.split(&self.v.forward(o)?)?),
            (seen, None) => {
                let (k, v) = (self.split(&self.k.forward(x)?)?, self.split(&self.v.forward(x)?)?);
                match seen {
                    Some((k0, v0)) => (Tensor::cat(&[k0, &k], 2)?, Tensor::cat(&[v0, &v], 2)?),
                    None => (k, v),
                }
            }
        };
        let mut scores = (q.matmul(&k.transpose(2, 3)?)? / ((d / self.heads) as f64).sqrt())?;
        if other.is_none() && n > 1 {
            // a word can't look ahead at those after it
            let all = k.dim(2)?;
            let past = all - n;
            let mask: Vec<f32> = (0..n).flat_map(|i| (0..all).map(move |j| if j > past + i { f32::NEG_INFINITY } else { 0.0 })).collect();
            scores = scores.broadcast_add(&Tensor::from_vec(mask, (n, all), x.device())?)?;
        }
        self.seen = Some((k, v.clone()));
        let out = softmax(&scores, D::Minus1)?.matmul(&v)?.transpose(1, 2)?.contiguous()?.reshape((b, n, d))?;
        self.out.forward(&out)
    }
}

struct Layer {
    words: Attention,
    words_ln: LayerNorm,
    sound: Attention,
    sound_ln: LayerNorm,
    fc1: Linear,
    fc2: Linear,
    ln: LayerNorm,
}

/// The half of Whisper that writes the words (the other half listens).
struct Decoder {
    tokens: candle_nn::Embedding,
    positions: Tensor,
    layers: Vec<Layer>,
    ln: LayerNorm,
    at: usize,
}

impl Decoder {
    fn load(vb: VarBuilder, c: &Config) -> candle_core::Result<Self> {
        let (size, heads) = (c.d_model, c.decoder_attention_heads);
        let ln = |vb: VarBuilder| candle_nn::layer_norm(size, 1e-5, vb);
        let layers = (0..c.decoder_layers)
            .map(|i| {
                let vb = vb.pp(format!("layers.{i}"));
                let wide = size * 4;
                Ok(Layer {
                    words: Attention::load(size, heads, vb.pp("self_attn"))?,
                    words_ln: ln(vb.pp("self_attn_layer_norm"))?,
                    sound: Attention::load(size, heads, vb.pp("encoder_attn"))?,
                    sound_ln: ln(vb.pp("encoder_attn_layer_norm"))?,
                    fc1: candle_nn::linear(size, wide, vb.pp("fc1"))?,
                    fc2: candle_nn::linear(wide, size, vb.pp("fc2"))?,
                    ln: ln(vb.pp("final_layer_norm"))?,
                })
            })
            .collect::<candle_core::Result<Vec<_>>>()?;
        Ok(Self {
            tokens: candle_nn::embedding(c.vocab_size, size, vb.pp("embed_tokens"))?,
            positions: vb.get((c.max_target_positions, size), "embed_positions.weight")?,
            layers,
            ln: ln(vb.pp("layer_norm"))?,
            at: 0,
        })
    }
    /// Begin on new sound.
    fn reset(&mut self) {
        self.at = 0;
        for l in &mut self.layers {
            (l.words.seen, l.sound.seen) = (None, None);
        }
    }
    /// Take in the next tokens; what it makes of each.
    fn forward(&mut self, tokens: &[u32], sound: &Tensor) -> candle_core::Result<Tensor> {
        let ids = Tensor::new(tokens, sound.device())?.unsqueeze(0)?;
        let mut x = self.tokens.forward(&ids)?.broadcast_add(&self.positions.narrow(0, self.at, tokens.len())?)?;
        for l in &mut self.layers {
            x = (&x + l.words.forward(&l.words_ln.forward(&x)?, None)?)?;
            x = (&x + l.sound.forward(&l.sound_ln.forward(&x)?, Some(sound))?)?;
            x = (&x + l.fc2.forward(&l.fc1.forward(&l.ln.forward(&x)?)?.gelu()?)?)?;
        }
        self.at += tokens.len();
        self.ln.forward(&x)
    }
    /// How likely each token is next, after `x` (one of what `forward` gave).
    fn scores(&self, x: &Tensor) -> candle_core::Result<Tensor> {
        x.unsqueeze(0)?.matmul(&self.tokens.embeddings().t()?)?.squeeze(0)
    }
}

/// A Whisper model, ready.
pub struct Engine {
    listen: AudioEncoder,
    write: Decoder,
    config: Config,
    tok: Tokenizer,
    filters: Vec<f32>,
    sot: u32,
    eot: u32,
    no_timestamps: u32,
    prev: u32,
    no_speech: Option<u32>,
    /// Added to the scores: nothing but words (and the end) can be written.
    suppress: Tensor,
    /// The same, at the first word: not a blank or the end straight away.
    suppress_first: Tensor,
    device: Device,
}

fn e(err: impl std::fmt::Display) -> String {
    err.to_string()
}

impl Engine {
    pub fn load(dir: &Path) -> Result<Self, String> {
        let device = Device::Cpu;
        let config: Config = serde_json::from_str(&std::fs::read_to_string(dir.join("config.json")).map_err(e)?).map_err(e)?;
        let tok = Tokenizer::from_file(dir.join("tokenizer.json")).map_err(e)?;
        // SAFETY: the model file is only read; it is the DM's own copy, not changed while open
        let vb = unsafe { candle_nn::VarBuilder::from_mmaped_safetensors(&[dir.join("model.safetensors")], w::DTYPE, &device).map_err(e)? };
        let id = |t: &str| tok.token_to_id(t).ok_or(format!("the model has no {t}"));
        let (sot, eot, no_timestamps) = (id(w::SOT_TOKEN)?, id(w::EOT_TOKEN)?, id(w::NO_TIMESTAMPS_TOKEN)?);
        let prev = id("<|startofprev|>")?;
        let no_speech = w::NO_SPEECH_TOKENS.iter().find_map(|t| tok.token_to_id(t));
        let vocab = config.vocab_size;
        let blocked = |i: usize, first: bool| (i as u32 > eot) || config.suppress_tokens.contains(&(i as u32)) || (first && (i == 220 || i as u32 == eot));
        let mask = |first: bool| Tensor::new((0..vocab).map(|i| if blocked(i, first) { f32::NEG_INFINITY } else { 0.0 }).collect::<Vec<f32>>().as_slice(), &device);
        let (suppress, suppress_first) = (mask(false).map_err(e)?, mask(true).map_err(e)?);
        let filters = mel_filters(config.num_mel_bins);
        // its listening half; the writing half is `Decoder` here
        let listen = Whisper::load(&vb, Config { decoder_layers: 0, ..config.clone() }).map_err(e)?.encoder;
        let write = Decoder::load(vb.pp("model.decoder"), &config).map_err(e)?;
        Ok(Self { listen, write, config, tok, filters, sot, eot, no_timestamps, prev, no_speech, suppress, suppress_first, device })
    }

    /// What is said in `pcm` (at most half a minute), helped by `prompt`.
    /// None when nothing is.
    pub fn text(&mut self, pcm: &[f32], prompt: &str) -> Result<Option<String>, String> {
        if !has_speech(pcm) {
            return Ok(None);
        }
        let cfg = &self.config;
        let n_mels = cfg.num_mel_bins;
        let mel = audio::pcm_to_mel(cfg, pcm, &self.filters);
        let frames = mel.len() / n_mels;
        let mel = Tensor::from_vec(mel, (1, n_mels, frames), &self.device).map_err(e)?.narrow(2, 0, w::N_FRAMES.min(frames)).map_err(e)?;
        let heard = self.listen.forward(&mel, true).map_err(e)?;
        let mut start: Vec<u32> = Vec::new();
        if !prompt.trim().is_empty() {
            let ids = self.tok.encode(format!(" {}", prompt.trim()), false).map_err(e)?.get_ids().to_vec();
            let keep = ids.len().saturating_sub(cfg.max_target_positions / 2 - 1);
            start.push(self.prev);
            start.extend(&ids[keep..]);
        }
        let sot_at = start.len();
        start.extend([self.sot, self.no_timestamps]);
        for temperature in [0.0, 0.3, 0.6] {
            let (said, no_speech, logprob) = self.decode(&heard, &start, sot_at, temperature)?;
            let text = self.tok.decode(&said, true).map_err(e)?.trim().to_string();
            if no_speech > w::NO_SPEECH_THRESHOLD && logprob < w::LOGPROB_THRESHOLD {
                return Ok(None);
            }
            if !repeats(&said) || temperature > 0.5 {
                return Ok((!text.is_empty()).then_some(text));
            }
        }
        Ok(None)
    }

    /// The words, how sure it was there was no speech, and how sure of the words.
    fn decode(&mut self, heard: &Tensor, start: &[u32], sot_at: usize, temperature: f64) -> Result<(Vec<u32>, f64, f64), String> {
        let most = self.config.max_target_positions;
        let mut tokens = start.to_vec();
        self.write.reset();
        let (mut no_speech, mut sum, mut seed) = (0.0, 0.0, 0x9e37_79b9_7f4a_7c15u64);
        for i in 0..most / 2 {
            // all of the start at once, then a word at a time
            let new = if i == 0 { tokens.len() } else { 1 };
            let ys = self.write.forward(&tokens[tokens.len() - new..], heard).and_then(|y| y.i(0)).map_err(e)?;
            if i == 0 {
                if let Some(ns) = self.no_speech {
                    let at_sot = ys.i(sot_at).and_then(|y| self.write.scores(&y)).map_err(e)?;
                    no_speech = f64::from(softmax(&at_sot, 0).and_then(|p| p.i(ns as usize)).and_then(|p| p.to_scalar::<f32>()).map_err(e)?);
                }
            }
            let logits = ys.i(new - 1).and_then(|y| self.write.scores(&y)).map_err(e)?;
            let logits = (&logits + if i == 0 { &self.suppress_first } else { &self.suppress }).map_err(e)?;
            let probs: Vec<f32> = softmax(&logits, D::Minus1).and_then(|p| p.to_vec1()).map_err(e)?;
            let next = if temperature <= 0.0 {
                probs.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).map(|(i, _)| i as u32).unwrap_or(self.eot)
            } else {
                let tempered: Vec<f64> = probs.iter().map(|p| f64::from(*p).max(1e-30).powf(1.0 / temperature)).collect();
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                let mut r = (seed >> 11) as f64 / (1u64 << 53) as f64 * tempered.iter().sum::<f64>();
                tempered.iter().position(|p| {
                    r -= p;
                    r <= 0.0
                }).unwrap_or(self.eot as usize) as u32
            };
            if next == self.eot || tokens.len() >= most - 1 {
                break;
            }
            sum += f64::from(probs[next as usize]).max(1e-30).ln();
            tokens.push(next);
        }
        let said = tokens[start.len()..].to_vec();
        let logprob = if said.is_empty() { 0.0 } else { sum / said.len() as f64 };
        Ok((said, no_speech, logprob))
    }
}

/// Stuck saying the same thing over and over?
fn repeats(t: &[u32]) -> bool {
    (1..=8).any(|n| t.len() >= n * 5 && (1..5).all(|k| t[t.len() - n..] == t[t.len() - n * (k + 1)..t.len() - n * k]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_are_whispers_own() {
        let f = mel_filters(80);
        assert_eq!(f.len(), 80 * 201);
        // each band peaks between its neighbours and is never below nothing
        assert!(f.iter().all(|v| *v >= 0.0));
        for m in 0..80 {
            assert!(f[m * 201..(m + 1) * 201].iter().any(|v| *v > 0.0), "band {m} hears something");
        }
        // as librosa makes them: the first band, from 0 to about 64 Hz, over bin 1 (40 Hz)
        assert!((f[1] - 0.0247).abs() < 0.001, "{}", f[1]);
        assert_eq!(f[0], 0.0);
    }

    #[test]
    fn cuts_fall_where_it_is_quiet_and_reach_the_end() {
        // talking everywhere but a quiet moment 26 seconds in
        let all: Vec<f32> = (0..RATE * 70).map(|i| if (RATE * 26..RATE * 26 + RATE / 2).contains(&i) { 0.0 } else { ((i as f32) * 0.05).sin() * 0.3 }).collect();
        let get = |a: usize, b: usize| all[a..b].to_vec();
        let c = cut(get, 0, all.len(), false).unwrap();
        assert!((RATE * 26..RATE * 26 + RATE / 2).contains(&c), "{c}");
        let c2 = cut(|a, b| all[a..b].to_vec(), c, all.len(), false).unwrap();
        assert!(c2 > c && c2 <= c + RATE * 30);
        let c3 = cut(|a, b| all[a..b].to_vec(), c2, all.len(), false).unwrap();
        assert_eq!(c3, all.len(), "the last piece reaches the end");
        // while recording, the end waits for more
        assert_eq!(cut(|a, b| all[a..b].to_vec(), c2, all.len(), true), None);
        assert_eq!(cut(|a, b| all[a..b].to_vec(), all.len(), all.len(), false), None);
    }

    #[test]
    fn silence_isnt_speech_and_times_read_well() {
        assert!(!has_speech(&vec![0.0; RATE]));
        assert!(!has_speech(&vec![0.002; RATE]));
        assert!(has_speech(&(0..RATE).map(|i| (i as f32 * 0.1).sin() * 0.2).collect::<Vec<_>>()));
        assert_eq!(clock(RATE * 3735), "1:02:15");
        assert_eq!(clock(0), "0:00:00");
    }

    #[test]
    fn sound_is_brought_to_the_rate_whisper_hears() {
        for from in [48_000u32, 44_100, 16_000, 8_000] {
            let mut r = Resampler::new(from, 16_000);
            let mut out = Vec::new();
            // a second of a steady tone, in uneven blocks
            let tone: Vec<f32> = (0..from as usize).map(|i| (i as f32 / from as f32 * 440.0 * std::f32::consts::TAU).sin() * 0.5).collect();
            for block in tone.chunks(997) {
                r.push(block, &mut out);
            }
            assert!((15_990..=16_000).contains(&out.len()), "{from}: {}", out.len());
            let level = loudness(&out);
            assert!(level > 0.3 && level < 0.37, "{from}: the tone keeps its loudness: {level}");
        }
    }

    #[test]
    fn being_stuck_is_seen() {
        assert!(repeats(&[1, 2, 3, 1, 2, 3, 1, 2, 3, 1, 2, 3, 1, 2, 3]));
        assert!(repeats(&[7; 9]));
        assert!(!repeats(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 10]));
        assert!(!repeats(&[]));
    }

    #[test]
    fn the_prompt_names_first() {
        assert_eq!(prompt(&["Thia".into(), "Borin".into()], " we went in "), "Thia, Borin. we went in");
        assert_eq!(prompt(&[], "hello"), "hello");
    }

    /// With a real model and a recording (set `DND_TEST_WHISPER` to the
    /// model's folder and `DND_TEST_SPEECH` to a 16 kHz mono WAV):
    /// `cargo test --release -p dnd-dm -- --ignored real_speech --nocapture`.
    #[test]
    #[ignore]
    fn real_speech() {
        let model = std::env::var_os("DND_TEST_WHISPER").expect("DND_TEST_WHISPER");
        let wav = std::env::var_os("DND_TEST_SPEECH").expect("DND_TEST_SPEECH");
        let pcm: Vec<f32> = hound::WavReader::open(wav).unwrap().samples::<i16>().map(|s| f32::from(s.unwrap()) / 32768.0).collect();
        let started = std::time::Instant::now();
        let mut engine = Engine::load(Path::new(&model)).unwrap();
        println!("loaded in {:?}", started.elapsed());
        let (mut at, mut before) = (0, String::new());
        let names: Vec<String> = std::env::var("DND_TEST_NAMES").unwrap_or_default().split(',').filter(|s| !s.is_empty()).map(String::from).collect();
        while let Some(end) = cut(|a, b| pcm[a..b].to_vec(), at, pcm.len(), false) {
            let t = std::time::Instant::now();
            let text = engine.text(&pcm[at..end], &prompt(&names, &before)).unwrap();
            println!("[{}] {:?}  ({:.1}s for {:.1}s)", clock(at), text, t.elapsed().as_secs_f32(), (end - at) as f32 / RATE as f32);
            before = text.unwrap_or_default();
            at = end;
        }
        println!("all in {:?} for {}", started.elapsed(), clock(pcm.len()));
    }
}
