//! Reading sound files: WAV and FLAC through rodio's own decoders, MP3
//! (nanomp3) and Ogg Vorbis (lewton) through [`Stream`] here. Every library
//! used is under a permissive license; rodio's default decoder, symphonia,
//! is MPL-2.0, so it is left out (see deny.toml).

use rodio::{ChannelCount, Sample, SampleRate, Source};
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The sound in the file at `path`, over and over when `looped`, and how
/// long once through is, when that can be told. What the file holds counts,
/// not what it is called.
pub fn open(path: &Path, looped: bool) -> Result<(Box<dyn Source + Send>, Option<Duration>), String> {
    if crate::tunes::is_tune(path) {
        return tune(&crate::tunes::open(&path.to_path_buf())?, looped);
    }
    let file = || File::open(path).map(BufReader::new).map_err(|e| format!("can't open {}: {e}", path.display()));
    let mut magic = [0u8; 4];
    let _ = file()?.read_exact(&mut magic);
    match &magic {
        b"RIFF" | b"fLaC" => {
            let bad = |e| format!("can't play it ({e})");
            let once = rodio::Decoder::new(file()?).map_err(bad)?;
            let length = once.total_duration();
            Ok(if looped { (Box::new(rodio::Decoder::new_looped(file()?).map_err(bad)?), length) } else { (Box::new(once), length) })
        }
        b"OggS" => {
            let ogg = Ogg::open(path)?;
            let (channels, rate) = (ogg.reader.ident_hdr.audio_channels as u16, ogg.reader.ident_hdr.audio_sample_rate);
            let length = ogg_samples(&mut file()?).and_then(|n| duration(n, rate));
            Ok((Box::new(Stream::new(Box::new(ogg), channels, rate, looped)?), length))
        }
        _ => {
            let data = std::fs::read(path).map_err(|e| format!("can't open {}: {e}", path.display()))?;
            let (mp3, channels, rate) = Mp3::new(data).ok_or("can't play it (not a sound file the app knows)")?;
            let length = duration(mp3.samples, rate);
            Ok((Box::new(Stream::new(Box::new(mp3), channels, rate, looped)?), length))
        }
    }
}

/// A tune as a sound, made as it plays.
pub fn tune(t: &crate::tunes::Tune, looped: bool) -> Result<(Box<dyn Source + Send>, Option<Duration>), String> {
    let p = crate::tunes::Performance::new(t, looped)?;
    let length = p.duration();
    Ok((Box::new(Stream::new(Box::new(p), 2, crate::instruments::RATE, looped)?), Some(length)))
}

/// A recorded line as a sound.
pub fn take(t: &crate::voice::Take) -> Result<(Box<dyn Source + Send>, Option<Duration>), String> {
    struct Whole(Vec<Sample>);
    impl Blocks for Whole {
        fn next(&mut self, out: &mut Vec<Sample>) -> bool {
            out.append(&mut self.0);
            !out.is_empty()
        }
        fn restart(&mut self) -> bool {
            false
        }
    }
    Ok((Box::new(Stream::new(Box::new(Whole(t.samples.clone())), 1, t.rate, false)?), duration(t.samples.len() as u64, t.rate)))
}

fn duration(samples: u64, rate: u32) -> Option<Duration> {
    (samples > 0 && rate > 0).then(|| Duration::from_secs_f64(samples as f64 / rate as f64))
}

/// A file decoded a block at a time.
pub trait Blocks: Send {
    /// Add the next block's samples (channels interleaved) to `out`; false at the end.
    fn next(&mut self, out: &mut Vec<Sample>) -> bool;
    /// Go back to the start; false when that can't be done.
    fn restart(&mut self) -> bool;
}

/// Blocks as a rodio source.
struct Stream {
    blocks: Box<dyn Blocks>,
    channels: ChannelCount,
    rate: SampleRate,
    looped: bool,
    buf: Vec<Sample>,
    at: usize,
    /// Any sound since the start, so a file without any doesn't loop for ever.
    heard: bool,
}

impl Stream {
    fn new(blocks: Box<dyn Blocks>, channels: u16, rate: u32, looped: bool) -> Result<Self, String> {
        let (Some(channels), Some(rate)) = (ChannelCount::new(channels), SampleRate::new(rate)) else {
            return Err("can't play it (the file is damaged)".into());
        };
        Ok(Stream { blocks, channels, rate, looped, buf: Vec::new(), at: 0, heard: false })
    }
}

impl Iterator for Stream {
    type Item = Sample;

    fn next(&mut self) -> Option<Sample> {
        loop {
            if let Some(&s) = self.buf.get(self.at) {
                self.at += 1;
                self.heard = true;
                return Some(s);
            }
            self.buf.clear();
            self.at = 0;
            if !self.blocks.next(&mut self.buf) {
                if !self.looped || !self.heard || !self.blocks.restart() {
                    return None;
                }
                self.heard = false;
            }
        }
    }
}

impl Source for Stream {
    /// Channels and rate stay the same throughout.
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> ChannelCount {
        self.channels
    }
    fn sample_rate(&self) -> SampleRate {
        self.rate
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

// ---- Ogg Vorbis ------------------------------------------------------------

type OggReader = lewton::inside_ogg::OggStreamReader<BufReader<File>>;

struct Ogg {
    path: PathBuf,
    reader: OggReader,
}

impl Ogg {
    fn open(path: &Path) -> Result<Self, String> {
        let file = File::open(path).map_err(|e| format!("can't open {}: {e}", path.display()))?;
        let reader = OggReader::new(BufReader::new(file)).map_err(|e| format!("can't play it ({e})"))?;
        Ok(Ogg { path: path.to_path_buf(), reader })
    }
}

impl Blocks for Ogg {
    fn next(&mut self, out: &mut Vec<Sample>) -> bool {
        use lewton::{samples::InterleavedSamples, VorbisError};
        match self.reader.read_dec_packet_generic::<InterleavedSamples<f32>>() {
            Ok(Some(block)) => {
                out.extend(block.samples);
                true
            }
            // a damaged packet is skipped
            Err(VorbisError::BadAudio(_)) => true,
            _ => false,
        }
    }
    fn restart(&mut self) -> bool {
        Ogg::open(&self.path).map(|o| *self = o).is_ok()
    }
}

/// How many samples (per channel) an Ogg file holds: its last page says.
fn ogg_samples(file: &mut (impl Read + Seek)) -> Option<u64> {
    let len = file.seek(SeekFrom::End(0)).ok()?;
    // a page is at most 65307 bytes, so one starts in here
    file.seek(SeekFrom::Start(len.saturating_sub(66_000))).ok()?;
    let mut tail = Vec::new();
    file.read_to_end(&mut tail).ok()?;
    let at = tail.windows(4).rposition(|w| w == b"OggS")?;
    let n = u64::from_le_bytes(tail.get(at + 6..at + 14)?.try_into().ok()?);
    // all ones: no packet ends on that page
    (n != u64::MAX).then_some(n)
}

// ---- MP3 -------------------------------------------------------------------

struct Mp3 {
    data: Vec<u8>,
    /// Where the first frame of sound starts (after tags).
    start: usize,
    at: usize,
    decoder: Box<nanomp3::Decoder>,
    channels: usize,
    rate: u32,
    /// Samples per channel: the silence the encoder put first, and all that
    /// are sound after it. Leaving the silence out lets a loop join up.
    skip: u64,
    samples: u64,
    /// Samples decoded since the start, the skipped ones included.
    done: u64,
}

/// What the four bytes a Layer III frame starts with say.
#[derive(Clone, Copy)]
struct Head {
    bytes: usize,
    samples: u64,
    channels: u16,
    rate: u32,
    /// Where an encoder's tag would be, from the start of the frame.
    tag: usize,
}

fn head(b: &[u8]) -> Option<Head> {
    let b = b.get(..4)?;
    if b[0] != 0xFF || b[1] & 0xE0 != 0xE0 || (b[1] >> 1) & 3 != 1 {
        return None; // no sync, or not Layer III
    }
    // 3: MPEG 1, 2: MPEG 2, 0: MPEG 2.5
    let version = (b[1] >> 3) & 3;
    let mpeg1 = version == 3;
    let kbps = match (mpeg1, (b[2] >> 4) as usize) {
        (_, 0 | 15) => return None,
        (true, i) => [32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320][i - 1],
        (false, i) => [8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160][i - 1],
    };
    let base = *[44_100, 48_000, 32_000].get(((b[2] >> 2) & 3) as usize)?;
    let rate = match version {
        3 => base,
        2 => base / 2,
        0 => base / 4,
        _ => return None,
    };
    let samples: usize = if mpeg1 { 1152 } else { 576 };
    let channels = if b[3] >> 6 == 3 { 1 } else { 2 };
    let side = match (mpeg1, channels) {
        (true, 2) => 32,
        (false, 1) => 9,
        _ => 17,
    };
    let crc = if b[1] & 1 == 0 { 2 } else { 0 };
    Some(Head { bytes: samples / 8 * kbps * 1000 / rate as usize + ((b[2] >> 1) & 1) as usize, samples: samples as u64, channels, rate, tag: 4 + crc + side })
}

/// The first frame at or after `at`: one that another follows, or that ends the file.
fn first_frame(data: &[u8], at: usize) -> Option<(usize, Head)> {
    (at..data.len().saturating_sub(3)).find_map(|i| {
        let h = head(&data[i..])?;
        let next = i + h.bytes;
        (next == data.len() || data.get(next..).and_then(head).is_some_and(|n| n.rate == h.rate)).then_some((i, h))
    })
}

/// The encoder's tag in a first frame that is only that: how many frames of
/// sound follow (0 when it doesn't say), and the silence put before and
/// after it, in samples.
fn encoder_tag(frame: &[u8], h: &Head) -> Option<(u64, u64, u64)> {
    let t = frame.get(h.tag..)?;
    if !t.starts_with(b"Xing") && !t.starts_with(b"Info") {
        return None;
    }
    let word = |at: usize| t.get(at..at + 4).map(|b| u32::from_be_bytes(b.try_into().unwrap()));
    let flags = word(4)?;
    let frames = if flags & 1 != 0 { word(8)? as u64 } else { 0 };
    let lame = 8 + [4, 4, 100, 4].iter().enumerate().filter(|(i, _)| flags & (1 << i) != 0).map(|(_, n)| n).sum::<usize>();
    let (before, after) = match t.get(lame..lame + 24) {
        Some(l) if l.starts_with(b"LAME") || l.starts_with(b"Lav") => ((l[21] as u64) << 4 | (l[22] >> 4) as u64, ((l[22] & 15) as u64) << 8 | l[23] as u64),
        _ => (0, 0),
    };
    Some((frames, before, after))
}

impl Mp3 {
    /// The file, its channels and its sample rate; None when it isn't MP3.
    fn new(data: Vec<u8>) -> Option<(Self, u16, u32)> {
        // an ID3 tag (title, cover picture) comes first, its length in 7-bit bytes
        let id3 = match data.get(..10) {
            Some(t) if t.starts_with(b"ID3") => 10 + t[6..10].iter().fold(0usize, |n, b| n << 7 | (b & 127) as usize),
            _ => 0,
        };
        let (mut start, h) = first_frame(&data, id3).or_else(|| first_frame(&data, 0))?;
        let tag = encoder_tag(&data[start..(start + h.bytes).min(data.len())], &h);
        if tag.is_some() {
            start += h.bytes;
        }
        let (mut frames, before, after) = tag.unwrap_or((0, 0, 0));
        if frames == 0 {
            // nothing says how many: count them
            let mut at = start;
            while at + 4 <= data.len() {
                match head(&data[at..]) {
                    Some(f) if f.rate == h.rate => {
                        frames += 1;
                        at += f.bytes;
                    }
                    _ => at += 1,
                }
            }
        }
        // a decoder adds 529 samples of its own before the encoder's
        let skip = if before > 0 { before + 529 } else { 0 };
        let samples = (frames * h.samples).saturating_sub(before + after);
        let mp3 = Mp3 { data, start, at: start, decoder: Box::default(), channels: h.channels as usize, rate: h.rate, skip, samples, done: 0 };
        Some((mp3, h.channels, h.rate))
    }
}

impl Blocks for Mp3 {
    fn next(&mut self, out: &mut Vec<Sample>) -> bool {
        // the decoder looks a few frames ahead, no further than this
        let rest = &self.data[self.at..(self.at + (1 << 16)).min(self.data.len())];
        let mut pcm = [0f32; nanomp3::MAX_SAMPLES_PER_FRAME];
        let (used, info) = self.decoder.decode(rest, &mut pcm);
        self.at = (self.at + used).min(self.data.len());
        let Some(info) = info.filter(|i| i.sample_rate == self.rate) else { return used > 0 };
        let end = if self.skip > 0 { self.skip + self.samples } else { u64::MAX };
        for frame in pcm[..info.samples_produced * info.channels.num() as usize].chunks_exact(info.channels.num() as usize) {
            if (self.skip..end).contains(&self.done) {
                match (self.channels, frame) {
                    (1, [l, r]) => out.push((l + r) / 2.0),
                    (2, [m]) => out.extend([*m, *m]),
                    _ => out.extend(frame),
                }
            }
            self.done += 1;
        }
        self.done < end || !out.is_empty()
    }
    fn restart(&mut self) -> bool {
        self.at = self.start;
        self.done = 0;
        *self.decoder = nanomp3::Decoder::new();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: usize = 417; // 128 kbps at 44.1 kHz

    /// Silent MPEG 1 Layer III stereo frames.
    fn silent_mp3(frames: usize) -> Vec<u8> {
        let mut f = vec![0u8; FRAME];
        f[..4].copy_from_slice(&[0xFF, 0xFB, 0x90, 0x00]);
        f.repeat(frames)
    }

    /// The same behind an ID3 tag and an encoder's tag that says `before`
    /// and `after` samples are padding.
    fn tagged_mp3(frames: usize, before: u32, after: u32) -> Vec<u8> {
        let mut info = silent_mp3(1);
        info[36..40].copy_from_slice(b"Info");
        info[43] = 1;
        info[44..48].copy_from_slice(&(frames as u32).to_be_bytes());
        info[48..52].copy_from_slice(b"LAME");
        info[69..72].copy_from_slice(&(before << 12 | after).to_be_bytes()[1..]);
        let mut all = b"ID3\x04\0\0\0\0\x01\x00".to_vec();
        all.extend([0xFF; 128]);
        all.extend(info);
        all.extend(silent_mp3(frames));
        all
    }

    fn file(name: &str, bytes: &[u8]) -> PathBuf {
        let p = std::env::temp_dir().join(format!("dnd-dm-decode-{}-{name}", std::process::id()));
        std::fs::write(&p, bytes).unwrap();
        p
    }

    #[test]
    fn an_mp3_plays_for_as_long_as_it_says() {
        let p = file("plain.mp3", &silent_mp3(100));
        let (s, length) = open(&p, false).unwrap();
        assert_eq!((s.channels().get(), s.sample_rate().get()), (2, 44_100));
        assert_eq!(length, duration(100 * 1152, 44_100));
        assert_eq!(s.count(), 100 * 1152 * 2);
        std::fs::remove_file(p).unwrap();
    }

    #[test]
    fn the_padding_of_an_mp3_is_left_out_so_it_loops_cleanly() {
        let p = file("tagged.mp3", &tagged_mp3(100, 576, 1000));
        let (s, length) = open(&p, false).unwrap();
        let samples = 100 * 1152 - 576 - 1000;
        assert_eq!(length, duration(samples, 44_100));
        assert_eq!(s.count() as u64, samples * 2);
        // round and round
        assert_eq!(open(&p, true).unwrap().0.take(1_000_000).count(), 1_000_000);
        std::fs::remove_file(p).unwrap();
    }

    #[test]
    fn a_wav_plays_whatever_it_is_called() {
        // mono, 8 kHz, 16 bit, 800 samples
        let mut wav = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0\x40\x1f\0\0\x80\x3e\0\0\x02\0\x10\0data".to_vec();
        wav[4..8].copy_from_slice(&(36u32 + 1600).to_le_bytes());
        wav.extend(1600u32.to_le_bytes());
        wav.extend([0u8; 1600]);
        let p = file("really_a_wav.mp3", &wav);
        let (s, length) = open(&p, false).unwrap();
        assert_eq!(length, Some(Duration::from_millis(100)));
        assert_eq!(s.count(), 800);
        assert_eq!(open(&p, true).unwrap().0.take(5000).count(), 5000);
        std::fs::remove_file(p).unwrap();
    }

    #[test]
    fn the_last_page_of_an_ogg_says_how_long_it_is() {
        let mut page = b"OggS\0\x04".to_vec();
        page.extend(88_200u64.to_le_bytes());
        page.extend([0; 13]);
        let mut all = vec![7u8; 100_000];
        all.extend(page);
        assert_eq!(ogg_samples(&mut std::io::Cursor::new(all)), Some(88_200));
    }

    #[test]
    fn what_isnt_sound_is_refused() {
        for (name, bytes) in [("empty.mp3", &b""[..]), ("text.mp3", b"Not a sound at all, only words."), ("bad.ogg", b"OggS and then nothing"), ("bad.flac", b"fLaC and then nothing"), ("bad.wav", b"RIFF and then nothing")] {
            let p = file(name, bytes);
            assert!(open(&p, false).is_err(), "{name}");
            std::fs::remove_file(p).unwrap();
        }
    }

    /// Plays real files through: DND_DM_TEST_SOUNDS names a folder of them.
    /// cargo test -p dnd-dm real_files -- --ignored --nocapture
    #[test]
    #[ignore = "needs a folder of sound files"]
    fn real_files() {
        let dir = std::env::var("DND_DM_TEST_SOUNDS").expect("DND_DM_TEST_SOUNDS");
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            match open(&e.path(), false) {
                Ok((s, length)) => {
                    let per_second = s.channels().get() as f64 * s.sample_rate().get() as f64;
                    let (mut n, mut loudest) = (0u64, 0f32);
                    s.for_each(|v| {
                        n += 1;
                        loudest = loudest.max(v.abs());
                    });
                    println!("{:?}: says {length:?}, played {:.3} s, loudest {loudest:.3}", e.file_name(), n as f64 / per_second);
                    assert!(n > 0);
                }
                Err(e2) => println!("{:?}: {e2}", e.file_name()),
            }
        }
    }
}
